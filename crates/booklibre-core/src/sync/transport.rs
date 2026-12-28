//! Les octets de la synchro sur le réseau.
//!
//! Un trait à part de [`crate::relais::Transport`] : la synchro a besoin
//! d'écritures conditionnelles, de suppressions avec corps et de
//! téléchargements en flux, que le relais n'a pas.

use super::coffre::Jeton;
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};
use ureq::unversioned::resolver::DefaultResolver;
use ureq::unversioned::transport::{
    Buffers, ConnectionDetails, Connector, DefaultConnector, NextTimeout, Transport as Prise,
};

/// Le corps JSON le plus lourd accepté du serveur : un album de 8 Mo et ce qui
/// l'entoure.
const CORPS_MAX: u64 = 12 * 1024 * 1024;
/// La photo la plus lourde que le serveur range.
pub const PHOTO_MAX: u64 = 100_000_000;
/// Un transfert muet aussi longtemps est coupé. `ureq` ne borne qu'une durée
/// totale, qu'une photo lourde sur une petite ligne dépasserait.
const SILENCE: Duration = Duration::from_secs(60);
/// Une photo qui avance passe au moins [`DEBIT_MIN`] octets par [`FENETRE`],
/// 4 ko par seconde. En dessous, un octet de temps en temps tiendrait la synchro
/// pour toujours, et l'adresse signée expire de toute façon.
const FENETRE: Duration = Duration::from_secs(120);
const DEBIT_MIN: u64 = 500_000;
/// Ce que le serveur met au plus à répondre une fois la photo partie.
const REPONSE: Duration = Duration::from_secs(120);
/// Le délai auquel un arrêt demandé est entendu, réseau muet compris.
const BATTEMENT: Duration = Duration::from_millis(250);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Methode {
    Get,
    Post,
    Put,
    Delete,
}

/// La condition d'une écriture d'album.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Condition {
    #[default]
    Aucune,
    /// L'album n'existe pas encore (`If-None-Match: *`).
    Absent,
    /// L'album en est à cette version (`If-Match`).
    Version(u64),
}

#[derive(Clone)]
pub struct Demande<'a> {
    pub methode: Methode,
    /// À partir de `/v1/`.
    pub chemin: String,
    pub jeton: Option<&'a Jeton>,
    pub condition: Condition,
    pub corps: Option<String>,
}

/// Sans le corps : il porte l'album, l'adresse e-mail ou le code.
impl std::fmt::Debug for Demande<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?} {}", self.methode, self.chemin)
    }
}

pub struct Depot<'a> {
    pub url: &'a str,
    pub entetes: &'a BTreeMap<String, String>,
    /// La photo entière, en mémoire : ce qui part est ce qui a été vérifié,
    /// même si le fichier change entre-temps.
    pub contenu: Arc<Vec<u8>>,
}

/// Rend `false` pour arrêter le transfert.
pub type Avance<'a> = &'a (dyn Fn(u64) -> bool + Sync);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Panne {
    Reseau(String),
    Arret,
    /// Le disque, pas le réseau.
    Fichier(String),
    /// Plus d'octets qu'annoncé.
    TropLourd,
}

pub trait Transport: Sync {
    /// `arret` interrompt l'attente, réponse venue ou non.
    fn api(&self, d: &Demande, arret: Option<&AtomicBool>) -> Result<(u16, String), Panne>;
    fn deposer(&self, d: &Depot, avance: Avance) -> Result<u16, Panne>;
    /// Écrit le corps dans `vers` quand le statut est 200. Pas de reprise au
    /// milieu d'une photo : une photo coupée se reprend au début.
    fn telecharger(&self, url: &str, vers: &Path, max: u64, avance: Avance) -> Result<u16, Panne>;
}

/// Le vrai réseau.
pub struct Reseau {
    base: String,
    api: ureq::Agent,
    photos: ureq::Agent,
    silence: Duration,
    reponse: Duration,
    fenetre: Duration,
}

/// Dit d'un transfert qu'il n'avance plus assez.
struct Allure {
    fenetre: Duration,
    debut: Instant,
    alors: u64,
}

impl Allure {
    fn new(fenetre: Duration) -> Self {
        Allure {
            fenetre,
            debut: Instant::now(),
            alors: 0,
        }
    }

    /// `n` : les octets passés depuis le début.
    fn trop_lente(&mut self, n: u64) -> bool {
        if self.debut.elapsed() < self.fenetre {
            return false;
        }
        let lente = n - self.alors < DEBIT_MIN;
        (self.debut, self.alors) = (Instant::now(), n);
        lente
    }
}

impl Reseau {
    pub fn new(base: &str) -> Self {
        Self::avec(base, true, SILENCE, REPONSE)
    }

    /// Le même, qui juge le débit plus tôt.
    #[cfg(test)]
    pub(super) fn fenetre(self, fenetre: Duration) -> Self {
        Reseau { fenetre, ..self }
    }

    /// Un serveur local, sans TLS, et une patience courte.
    #[cfg(test)]
    pub(super) fn d_essai(base: &str, silence: Duration) -> Self {
        Self::avec(base, false, silence, silence)
    }

    fn avec(base: &str, https: bool, silence: Duration, reponse: Duration) -> Self {
        // Aucune redirection : une réponse 3xx emmènerait le jeton ou une
        // photo vers un hôte que personne n'a validé.
        let commun = || {
            ureq::Agent::config_builder()
                .user_agent(crate::voyage::lien::agent_utilisateur())
                .http_status_as_error(false)
                .max_redirects(0)
                .max_redirects_will_error(false)
                .https_only(https)
        };
        Reseau {
            base: base.trim_end_matches('/').to_string(),
            silence,
            reponse,
            fenetre: FENETRE,
            api: commun()
                .timeout_global(Some(reponse.min(Duration::from_secs(60))))
                .build()
                .into(),
            // Pas de limite globale : [`SILENCE`] borne les transferts, et
            // [`Patience`] les fils qu'ils laissent derrière eux.
            photos: ureq::Agent::with_parts(
                commun()
                    .timeout_connect(Some(Duration::from_secs(30)))
                    .timeout_recv_response(Some(reponse))
                    .build(),
                DefaultConnector::default().chain(Patience(reponse)),
                DefaultResolver::default(),
            ),
        }
    }
}

/// La nature d'une panne, dans nos mots : le texte d'origine peut recopier
/// l'adresse signée, qui vaut un droit, ou les noms d'un certificat.
pub(super) fn nature(e: &ureq::Error) -> String {
    match e {
        ureq::Error::Io(e) => return e.kind().to_string(),
        ureq::Error::Timeout(_) => "délai dépassé",
        ureq::Error::HostNotFound => "serveur introuvable",
        ureq::Error::ConnectionFailed => "connexion impossible",
        ureq::Error::Rustls(_) | ureq::Error::Tls(_) => "connexion non sûre",
        ureq::Error::BodyExceedsLimit(_) => "réponse trop longue",
        _ => "échange interrompu",
    }
    .into()
}

/// Borne chaque lecture et chaque écriture de la prise : un fil abandonné
/// devant un serveur muet finit, au lieu de garder sa connexion pour toujours.
/// Le délai vaut pour chacune : un dépôt en enchaîne deux ou trois (le corps
/// qui ne part plus, la réponse, la fermeture) et finit donc en quelques
/// minutes, pas en une fois ce délai. La personne, elle, a repris la main
/// après [`BATTEMENT`].
#[derive(Debug)]
struct Patience(Duration);

#[derive(Debug)]
struct Bornee<T>(T, Duration);

impl<T: Prise> Connector<T> for Patience {
    type Out = Bornee<T>;
    fn connect(
        &self,
        _: &ConnectionDetails,
        dessous: Option<T>,
    ) -> Result<Option<Self::Out>, ureq::Error> {
        Ok(dessous.map(|t| Bornee(t, self.0)))
    }
}

impl<T> Bornee<T> {
    fn borner(&self, t: NextTimeout) -> NextTimeout {
        let borne = self.1.into();
        NextTimeout {
            after: if t.after < borne { t.after } else { borne },
            reason: t.reason,
        }
    }
}

impl<T: Prise> Prise for Bornee<T> {
    fn buffers(&mut self) -> &mut dyn Buffers {
        self.0.buffers()
    }
    fn transmit_output(&mut self, n: usize, t: NextTimeout) -> Result<(), ureq::Error> {
        let t = self.borner(t);
        self.0.transmit_output(n, t)
    }
    fn await_input(&mut self, t: NextTimeout) -> Result<bool, ureq::Error> {
        let t = self.borner(t);
        self.0.await_input(t)
    }
    fn is_open(&mut self) -> bool {
        self.0.is_open()
    }
    fn is_tls(&self) -> bool {
        self.0.is_tls()
    }
}

/// Une photo lue en flux, qui compte et sait s'arrêter.
struct Lecture {
    contenu: Arc<Vec<u8>>,
    lus: Arc<AtomicU64>,
    arret: Arc<AtomicBool>,
}

impl Read for Lecture {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.arret.load(Ordering::Relaxed) {
            return Err(std::io::Error::other("arrêté"));
        }
        let debut = self.lus.load(Ordering::Relaxed) as usize;
        let n = (&self.contenu[debut..]).read(buf)?;
        self.lus.fetch_add(n as u64, Ordering::Relaxed);
        Ok(n)
    }
}

fn muet() -> Panne {
    Panne::Reseau("le réseau ne répond plus".into())
}

fn lent() -> Panne {
    Panne::Reseau("le réseau est trop lent".into())
}

fn demander(
    agent: &ureq::Agent,
    r: ureq::http::request::Builder,
    corps: Option<String>,
) -> Result<(u16, String), Panne> {
    let panne = |e: ureq::Error| Panne::Reseau(nature(&e));
    let mal_formee = |_| Panne::Reseau("demande mal formée".into());
    let mut rep = match corps {
        Some(c) => {
            let r = r
                .header("Content-Type", "application/json")
                .body(c)
                .map_err(mal_formee)?;
            let r = agent
                .configure_request(r)
                .allow_non_standard_methods(true)
                .build();
            agent.run(r).map_err(panne)?
        }
        None => agent.run(r.body(()).map_err(mal_formee)?).map_err(panne)?,
    };
    let statut = rep.status().as_u16();
    let corps = rep
        .body_mut()
        .with_config()
        .limit(CORPS_MAX)
        .read_to_string()
        .map_err(panne)?;
    Ok((statut, corps))
}

impl Transport for Reseau {
    fn api(&self, d: &Demande, arret: Option<&AtomicBool>) -> Result<(u16, String), Panne> {
        let arrete = || arret.is_some_and(|a| a.load(Ordering::Relaxed));
        if arrete() {
            return Err(Panne::Arret);
        }
        let mut r = ureq::http::Request::builder()
            .method(match d.methode {
                Methode::Get => "GET",
                Methode::Post => "POST",
                Methode::Put => "PUT",
                Methode::Delete => "DELETE",
            })
            .uri(format!("{}{}", self.base, d.chemin));
        if let Some(j) = d.jeton {
            r = r.header("Authorization", j.en_tete());
        }
        r = match d.condition {
            Condition::Aucune => r,
            Condition::Absent => r.header("If-None-Match", "*"),
            Condition::Version(n) => r.header("If-Match", format!("\"{n}\"")),
        };
        let (agent, corps) = (self.api.clone(), d.corps.clone());
        let demander = move || demander(&agent, r, corps);
        if arret.is_none() {
            return demander();
        }
        // À part, pour entendre l'arrêt ; le délai global de l'agent finit le
        // fil abandonné.
        let (dire, entendre) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = dire.send(demander());
        });
        loop {
            match entendre.recv_timeout(BATTEMENT) {
                Ok(r) => return r,
                Err(mpsc::RecvTimeoutError::Disconnected) => return Err(muet()),
                Err(mpsc::RecvTimeoutError::Timeout) if arrete() => return Err(Panne::Arret),
                Err(mpsc::RecvTimeoutError::Timeout) => {}
            }
        }
    }

    // Le réseau tourne à part dans les deux sens : un appel bloqué sur une
    // connexion morte ne rend pas la main, et l'arrêt demandé ne serait jamais
    // entendu. Le fil abandonné n'écrit rien sur le disque, et [`Patience`] le
    // finit.

    fn deposer(&self, d: &Depot, avance: Avance) -> Result<u16, Panne> {
        let octets = d.contenu.len() as u64;
        let lus = Arc::new(AtomicU64::new(0));
        let arret = Arc::new(AtomicBool::new(false));
        let mut lecture = Lecture {
            contenu: d.contenu.clone(),
            lus: lus.clone(),
            arret: arret.clone(),
        };
        let mut r = self.photos.put(d.url);
        for (k, v) in d.entetes {
            r = r.header(k, v);
        }
        let (dire, entendre) = mpsc::channel();
        std::thread::spawn(move || {
            let r = r
                .send(ureq::SendBody::from_reader(&mut lecture))
                .map(|r| r.status().as_u16())
                .map_err(|e| Panne::Reseau(nature(&e)));
            let _ = dire.send(r);
        });
        let (mut dernier, mut depuis) = (0, Instant::now());
        let mut allure = Allure::new(self.fenetre);
        loop {
            match entendre.recv_timeout(BATTEMENT) {
                Ok(r) => return r,
                Err(mpsc::RecvTimeoutError::Disconnected) => return Err(muet()),
                Err(mpsc::RecvTimeoutError::Timeout) => {}
            }
            let n = lus.load(Ordering::Relaxed);
            if n != dernier {
                (dernier, depuis) = (n, Instant::now());
            }
            if !avance(n) {
                arret.store(true, Ordering::Relaxed);
                return Err(Panne::Arret);
            }
            let borne = if n >= octets {
                self.reponse
            } else {
                self.silence
            };
            if depuis.elapsed() > borne {
                arret.store(true, Ordering::Relaxed);
                return Err(muet());
            }
            // Tout parti, c'est la réponse qu'on attend.
            if n < octets && allure.trop_lente(n) {
                arret.store(true, Ordering::Relaxed);
                return Err(lent());
            }
        }
    }

    fn telecharger(&self, url: &str, vers: &Path, max: u64, avance: Avance) -> Result<u16, Panne> {
        enum Morceau {
            Statut(u16),
            Octets(Vec<u8>),
            Fin,
        }
        let demande = self.photos.get(url);
        // Borné : un disque lent retient le réseau, pas la mémoire.
        let (dire, entendre) = mpsc::sync_channel::<Result<Morceau, Panne>>(8);
        std::thread::spawn(move || {
            let mut r = match demande.call() {
                Ok(r) => r,
                Err(e) => {
                    let _ = dire.send(Err(Panne::Reseau(nature(&e))));
                    return;
                }
            };
            let statut = r.status().as_u16();
            if dire.send(Ok(Morceau::Statut(statut))).is_err() || statut != 200 {
                return;
            }
            let mut corps = r.body_mut().as_reader();
            loop {
                let mut tampon = vec![0u8; 64 * 1024];
                let m = match corps.read(&mut tampon) {
                    Ok(0) => Ok(Morceau::Fin),
                    Ok(n) => {
                        tampon.truncate(n);
                        Ok(Morceau::Octets(tampon))
                    }
                    Err(e) => Err(Panne::Reseau(e.kind().to_string())),
                };
                let fini = !matches!(m, Ok(Morceau::Octets(_)));
                if dire.send(m).is_err() || fini {
                    return;
                }
            }
        });
        let disque = |e: std::io::Error| Panne::Fichier(e.to_string());
        let mut f = None;
        let mut lus = 0u64;
        let mut depuis = Instant::now();
        let (mut dit, mut dits) = (Instant::now(), 0);
        let mut allure: Option<Allure> = None;
        loop {
            let m = match entendre.recv_timeout(BATTEMENT) {
                Ok(m) => Some(m?),
                Err(mpsc::RecvTimeoutError::Disconnected) => return Err(muet()),
                Err(mpsc::RecvTimeoutError::Timeout) => None,
            };
            if m.is_some() {
                depuis = Instant::now();
            } else if depuis.elapsed()
                > if f.is_some() {
                    self.silence
                } else {
                    self.reponse
                }
            {
                return Err(muet());
            }
            let fini = matches!(m, Some(Morceau::Fin));
            if !fini && allure.as_mut().is_some_and(|a| a.trop_lente(lus)) {
                return Err(lent());
            }
            // Un réseau rapide passe une photo entière entre deux battements.
            if m.is_none() || dit.elapsed() > BATTEMENT || lus - dits >= 1_000_000 {
                (dit, dits) = (Instant::now(), lus);
                if !avance(lus) {
                    return Err(Panne::Arret);
                }
            }
            match m {
                None => {}
                Some(Morceau::Statut(200)) => {
                    // Neuf à chaque fois : un lien posé sous ce nom ne se suit pas.
                    let _ = std::fs::remove_file(vers);
                    f = Some(std::fs::File::create_new(vers).map_err(disque)?);
                    allure = Some(Allure::new(self.fenetre));
                }
                Some(Morceau::Statut(s)) => return Ok(s),
                Some(Morceau::Octets(o)) => {
                    lus += o.len() as u64;
                    if lus > max {
                        return Err(Panne::TropLourd);
                    }
                    if let Some(f) = &mut f {
                        f.write_all(&o).map_err(disque)?;
                    }
                }
                Some(Morceau::Fin) => {
                    if let Some(f) = &f {
                        f.sync_all().map_err(disque)?;
                    }
                    return Ok(200);
                }
            }
        }
    }
}
