//! Les octets de la synchro sur le réseau.
//!
//! Un trait à part de [`crate::relais::Transport`] : la synchro a besoin
//! d'écritures conditionnelles, de suppressions avec corps et de
//! téléchargements en flux, que le relais n'a pas.

use super::coffre::Jeton;
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::Path;
use std::time::Duration;

/// Le corps JSON le plus lourd accepté du serveur : un album de 8 Mo et ce qui
/// l'entoure.
const CORPS_MAX: u64 = 12 * 1024 * 1024;
/// La photo la plus lourde que le serveur range.
pub const PHOTO_MAX: u64 = 100_000_000;
const PAS: u64 = 256 * 1024;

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
}

impl Reseau {
    pub fn new(base: &str) -> Self {
        // Aucune redirection : une réponse 3xx emmènerait le jeton ou une
        // photo vers un hôte que personne n'a validé.
        let commun = || {
            ureq::Agent::config_builder()
                .user_agent(crate::voyage::lien::agent_utilisateur())
                .http_status_as_error(false)
                .max_redirects(0)
                .max_redirects_will_error(false)
                .https_only(true)
        };
        Reseau {
            base: base.trim_end_matches('/').to_string(),
            api: commun()
                .timeout_global(Some(Duration::from_secs(60)))
                .build()
                .into(),
            // Une photo de 100 Mo sur une petite ligne dépasse toute limite
            // globale raisonnable : seuls les silences sont bornés.
            photos: commun()
                .timeout_connect(Some(Duration::from_secs(30)))
                .timeout_recv_response(Some(Duration::from_secs(120)))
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
struct Lecture<'a> {
    fichier: std::fs::File,
    lus: u64,
    dit: u64,
    avance: Avance<'a>,
    arret: &'a std::sync::atomic::AtomicBool,
}

impl Read for Lecture<'_> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let n = self.fichier.read(buf)?;
        self.lus += n as u64;
        if n == 0 || self.lus - self.dit >= PAS {
            self.dit = self.lus;
            if !(self.avance)(self.lus) {
                self.arret.store(true, std::sync::atomic::Ordering::Relaxed);
                return Err(std::io::Error::other("arrêté"));
            }
        }
        Ok(n)
    }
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

    fn deposer(&self, d: &Depot, avance: Avance) -> Result<u16, Panne> {
        let arret = std::sync::atomic::AtomicBool::new(false);
        let fichier = std::fs::File::open(d.fichier).map_err(|e| Panne::Fichier(e.to_string()))?;
        let mut lecture = Lecture {
            fichier,
            lus: 0,
            dit: 0,
            avance,
            arret: &arret,
        };
        let mut r = self.photos.put(d.url);
        for (k, v) in d.entetes {
            r = r.header(k, v);
        }
        let r = r.send(ureq::SendBody::from_reader(&mut lecture));
        if arret.load(std::sync::atomic::Ordering::Relaxed) {
            return Err(Panne::Arret);
        }
        r.map(|r| r.status().as_u16())
            .map_err(|e| Panne::Reseau(sans_url(e, d.url)))
    }

    fn telecharger(&self, url: &str, vers: &Path, max: u64, avance: Avance) -> Result<u16, Panne> {
        let mut r = self
            .photos
            .get(url)
            .call()
            .map_err(|e| Panne::Reseau(sans_url(e, url)))?;
        let statut = r.status().as_u16();
        if statut != 200 {
            return Ok(statut);
        }
        let disque = |e: std::io::Error| Panne::Fichier(e.to_string());
        let mut f = std::fs::File::create(vers).map_err(disque)?;
        let mut corps = r.body_mut().as_reader();
        let mut tampon = vec![0u8; 64 * 1024];
        let (mut lus, mut dit) = (0u64, 0u64);
        loop {
            let n = corps
                .read(&mut tampon)
                .map_err(|e| Panne::Reseau(sans_url(e, url)))?;
            if n == 0 {
                break;
            }
            lus += n as u64;
            if lus > max {
                return Err(Panne::TropLourd);
            }
            f.write_all(&tampon[..n]).map_err(disque)?;
            if lus - dit >= PAS {
                dit = lus;
                if !avance(lus) {
                    return Err(Panne::Arret);
                }
            }
        }
        f.sync_all().map_err(disque)?;
        Ok(statut)
    }
}
