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

/// Le corps JSON le plus lourd accepté du serveur : un album de 8 Mo et ce qui
/// l'entoure.
const CORPS_MAX: u64 = 12 * 1024 * 1024;
/// La photo la plus lourde que le serveur range.
pub const PHOTO_MAX: u64 = 100_000_000;
/// Un transfert muet aussi longtemps est coupé. `ureq` ne borne qu'une durée
/// totale, qu'une photo lourde sur une petite ligne dépasserait.
const SILENCE: Duration = Duration::from_secs(60);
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

#[derive(Debug, Clone)]
pub struct Demande<'a> {
    pub methode: Methode,
    /// À partir de `/v1/`.
    pub chemin: String,
    pub jeton: Option<&'a Jeton>,
    pub condition: Condition,
    pub corps: Option<String>,
}

pub struct Depot<'a> {
    pub url: &'a str,
    pub entetes: &'a BTreeMap<String, String>,
    pub fichier: &'a Path,
    pub octets: u64,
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
    fn api(&self, d: &Demande) -> Result<(u16, String), Panne>;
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
}

impl Reseau {
    pub fn new(base: &str) -> Self {
        Self::avec(base, true, SILENCE)
    }

    /// Un serveur local, sans TLS, et une patience courte.
    #[cfg(test)]
    pub(super) fn d_essai(silence: Duration) -> Self {
        Self::avec("http://127.0.0.1", false, silence)
    }

    fn avec(base: &str, https: bool, silence: Duration) -> Self {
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
            api: commun()
                .timeout_global(Some(Duration::from_secs(60)))
                .build()
                .into(),
            // Pas de limite globale : [`SILENCE`] borne les transferts.
            photos: commun()
                .timeout_connect(Some(Duration::from_secs(30)))
                .timeout_recv_response(Some(REPONSE))
                .build()
                .into(),
        }
    }
}

/// Une erreur de transport peut recopier l'adresse signée, qui vaut un droit.
fn sans_url(e: impl std::fmt::Display, url: &str) -> String {
    e.to_string().replace(url, "<adresse signée>")
}

/// Un fichier lu en flux, qui compte et sait s'arrêter.
struct Lecture {
    fichier: std::fs::File,
    lus: Arc<AtomicU64>,
    arret: Arc<AtomicBool>,
}

impl Read for Lecture {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.arret.load(Ordering::Relaxed) {
            return Err(std::io::Error::other("arrêté"));
        }
        let n = self.fichier.read(buf)?;
        self.lus.fetch_add(n as u64, Ordering::Relaxed);
        Ok(n)
    }
}

fn muet() -> Panne {
    Panne::Reseau("le réseau ne répond plus".into())
}

impl Transport for Reseau {
    fn api(&self, d: &Demande) -> Result<(u16, String), Panne> {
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
        // Le jeton est dans un en-tête : une erreur ne le recopie pas, mais
        // elle ne dit que sa nature, par prudence.
        let panne = |e: ureq::Error| Panne::Reseau(e.to_string());
        let mut rep = match &d.corps {
            Some(c) => {
                let r = r
                    .header("Content-Type", "application/json")
                    .body(c.as_str())
                    .map_err(|_| Panne::Reseau("demande mal formée".into()))?;
                let r = self
                    .api
                    .configure_request(r)
                    .allow_non_standard_methods(true)
                    .build();
                self.api.run(r).map_err(panne)?
            }
            None => {
                let r = r
                    .body(())
                    .map_err(|_| Panne::Reseau("demande mal formée".into()))?;
                self.api.run(r).map_err(panne)?
            }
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

    // Le réseau tourne à part dans les deux sens : un appel bloqué sur une
    // connexion morte ne rend pas la main, et l'arrêt demandé ne serait jamais
    // entendu. Le fil abandonné finit seul, sans rien écrire sur le disque.

    fn deposer(&self, d: &Depot, avance: Avance) -> Result<u16, Panne> {
        let fichier = std::fs::File::open(d.fichier).map_err(|e| Panne::Fichier(e.to_string()))?;
        let lus = Arc::new(AtomicU64::new(0));
        let arret = Arc::new(AtomicBool::new(false));
        let mut lecture = Lecture {
            fichier,
            lus: lus.clone(),
            arret: arret.clone(),
        };
        let url = d.url.to_string();
        let mut r = self.photos.put(&url);
        for (k, v) in d.entetes {
            r = r.header(k, v);
        }
        let (dire, entendre) = mpsc::channel();
        std::thread::spawn(move || {
            let r = r
                .send(ureq::SendBody::from_reader(&mut lecture))
                .map(|r| r.status().as_u16())
                .map_err(|e| Panne::Reseau(sans_url(e, &url)));
            let _ = dire.send(r);
        });
        let (mut dernier, mut depuis) = (0, Instant::now());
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
            let borne = if n >= d.octets { REPONSE } else { self.silence };
            if depuis.elapsed() > borne {
                arret.store(true, Ordering::Relaxed);
                return Err(muet());
            }
        }
    }

    fn telecharger(&self, url: &str, vers: &Path, max: u64, avance: Avance) -> Result<u16, Panne> {
        enum Morceau {
            Statut(u16),
            Octets(Vec<u8>),
            Fin,
        }
        let adresse = url.to_string();
        let demande = self.photos.get(url);
        // Borné : un disque lent retient le réseau, pas la mémoire.
        let (dire, entendre) = mpsc::sync_channel::<Result<Morceau, Panne>>(8);
        std::thread::spawn(move || {
            let coupe = |e: &dyn std::fmt::Display| Err(Panne::Reseau(sans_url(e, &adresse)));
            let mut r = match demande.call() {
                Ok(r) => r,
                Err(e) => {
                    let _ = dire.send(coupe(&e));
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
                    Err(e) => coupe(&e),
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
        let mut dit = Instant::now();
        loop {
            let m = match entendre.recv_timeout(BATTEMENT) {
                Ok(m) => Some(m?),
                Err(mpsc::RecvTimeoutError::Disconnected) => return Err(muet()),
                Err(mpsc::RecvTimeoutError::Timeout) => None,
            };
            if m.is_some() {
                depuis = Instant::now();
            } else if depuis.elapsed() > if f.is_some() { self.silence } else { REPONSE } {
                return Err(muet());
            }
            if m.is_none() || dit.elapsed() > BATTEMENT {
                dit = Instant::now();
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
