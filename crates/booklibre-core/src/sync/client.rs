//! Les routes du serveur, une fonction chacune.
//!
//! Tout 401 vide le trousseau : une session que le serveur ne reconnaît plus
//! n'a rien à faire sur la machine. Les albums, eux, ne bougent pas.

use super::coffre::{self, Coffre, Jeton, Session};
use super::transport::{Condition, Demande, Methode, Panne, Transport};
use super::{bucket, Erreur, Res, HOTE_PHOTOS};
use crate::relais::Mode;
use serde::de::DeserializeOwned;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// Les attentes entre deux essais, quand le réseau ou le serveur flanche.
pub const ATTENTES: &[Duration] = &[Duration::from_secs(2), Duration::from_secs(6)];

pub struct Client<'a> {
    pub(super) transport: &'a dyn Transport,
    pub(super) coffre: &'a dyn Coffre,
    pub(super) mode: Mode,
    /// Comment attendre : les tests n'attendent pas.
    pub(super) dormir: &'a (dyn Fn(Duration) + Sync),
    /// L'arrêt demandé par la personne, pendant une synchro.
    pub(super) arret: Option<&'a AtomicBool>,
    /// La session d'une synchro en cours : la même du début à la fin.
    pub(super) figee: Option<Session>,
    /// Le compte pour lequel la personne a dit oui à l'envoi de ses photos
    /// ([`super::moteur::cle_du_compte`]).
    pub(super) accord: Option<String>,
    /// L'espace libre là où est ce dossier, si le système le dit.
    pub(super) libres: &'a (dyn Fn(&Path) -> Option<u64> + Sync),
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Connexion {
    pub new_account: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Appareil {
    pub device_name: String,
    pub platform: String,
    pub created_at: String,
    pub last_used_at: String,
    pub current: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub struct Quota {
    pub used_bytes: u64,
    pub reserved_bytes: u64,
    pub limit_bytes: u64,
    #[serde(default)]
    pub photos: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Tete {
    pub album_id: String,
    pub title: String,
    pub version: u64,
    #[serde(flatten)]
    pub qui: Qui,
}

/// Quel appareil a écrit une version, et quand.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct Qui {
    #[serde(default)]
    pub device_name: Option<String>,
    #[serde(default)]
    pub platform: Option<String>,
    #[serde(default)]
    pub saved_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Supprime {
    pub album_id: String,
    pub version: u64,
    pub deleted_at: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct Liste {
    pub albums: Vec<Tete>,
    #[serde(default)]
    pub deleted: Vec<Supprime>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Version {
    pub album_id: String,
    pub version: u64,
    pub state: String,
    #[serde(flatten)]
    pub qui: Qui,
    #[serde(default)]
    pub kept_until: Option<String>,
    pub envelope: Value,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Trace {
    pub version: u64,
    pub state: String,
    #[serde(flatten)]
    pub qui: Qui,
    #[serde(default)]
    pub kept_until: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct VersionEnPlace {
    pub version: u64,
    #[serde(flatten)]
    pub qui: Qui,
}

/// Ce que rend une écriture d'album.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ecriture {
    Faite {
        version: u64,
        /// Quand le serveur l'a enregistrée : avec le numéro, ce qui la nomme.
        saved_at: Option<String>,
    },
    /// Un autre appareil est passé avant : la version en place, ou rien si
    /// l'album n'y est plus.
    Conflit(Option<VersionEnPlace>),
    /// Des photos citées que le serveur n'a pas encore : leurs empreintes.
    PhotosManquantes(Vec<String>),
    Introuvable,
}

/// Une photo annoncée, telle que le serveur l'attend.
#[derive(Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "state", rename_all = "lowercase")]
pub enum Place {
    Present {
        sha256: String,
    },
    Upload {
        sha256: String,
        upload_id: String,
        url: String,
        headers: BTreeMap<String, String>,
    },
}

/// Sans l'adresse : signée, elle vaut le droit d'écrire.
impl std::fmt::Debug for Place {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Place::Present { .. } => "Present",
            Place::Upload { .. } => "Upload",
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum Verdict {
    Ready,
    Rejected {
        reason: String,
    },
    NotUploaded,
    Retry,
    Deferred,
    /// Expirée, ou déjà rangée par un envoi précédent.
    Unknown,
}

struct Reponse {
    statut: u16,
    corps: Value,
}

impl Reponse {
    fn code(&self) -> &str {
        self.corps["error"].as_str().unwrap_or("")
    }

    fn lire<T: DeserializeOwned>(self) -> Res<T> {
        let statut = self.statut;
        serde_json::from_value(self.corps).map_err(|_| Erreur::Inattendu {
            statut,
            code: "réponse illisible".into(),
        })
    }

    fn textes(&self, cle: &str) -> Vec<String> {
        self.corps[cle]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|v| v.as_str().map(str::to_string))
            .collect()
    }

    /// L'erreur que dit cette réponse, hors des cas propres à une route.
    fn erreur(&self) -> Erreur {
        let n = |c: &str| self.corps[c].as_u64().unwrap_or(0);
        let t = |c: &str| self.corps[c].as_str().unwrap_or("").to_string();
        match (self.statut, self.code()) {
            (401, _) => Erreur::Deconnecte,
            (403, "account_suspended") => Erreur::CompteSuspendu,
            (400, "invalid_code") => Erreur::CodeInvalide,
            (400, "terms_not_accepted") => Erreur::ConditionsAAccepter(t("terms_version")),
            (400, "unsupported_schema") => Erreur::AlbumTropRecent,
            (400, "album_refused") => Erreur::AlbumRefuse(t("reason")),
            (400, "refs_incomplete") | (413, _) => Erreur::AlbumRefuse(self.code().into()),
            (429, _) => Erreur::TropDeDemandes,
            (507, "quota_exceeded") => Erreur::QuotaPlein {
                disponibles: n("available_bytes"),
                demandes: n("requested_bytes"),
            },
            (507, "album_limit") => Erreur::TropDAlbums,
            (s, _) if s >= 500 => Erreur::ServeurIndisponible,
            (statut, code) => Erreur::Inattendu {
                statut,
                // Un code du serveur, jamais un corps entier dans un journal.
                code: code.chars().take(40).collect(),
            },
        }
    }
}

pub(super) fn panne(p: Panne) -> Erreur {
    match p {
        Panne::Reseau(e) => Erreur::HorsLigne(e),
        Panne::Arret => Erreur::Interrompu,
        Panne::Fichier(e) => Erreur::Local(e),
        Panne::TropLourd => Erreur::ReponseDangereuse("photo trop lourde".into()),
    }
}

impl<'a> Client<'a> {
    pub fn new(transport: &'a dyn Transport, coffre: &'a dyn Coffre, mode: Mode) -> Self {
        Client {
            transport,
            coffre,
            mode,
            dormir: &std::thread::sleep,
            arret: None,
            figee: None,
            accord: None,
            libres: &super::disque::libres,
        }
    }

    /// Avec l'accord gardé du jour où la personne a lu ce qui part. Il ne vaut
    /// que pour le compte `cle` ; sans lui, rien ne part.
    pub fn avec_accord(self, cle: Option<String>) -> Self {
        Client {
            accord: cle,
            ..self
        }
    }

    /// Le client d'une synchro : chaque appel entend `arret`, et tous sont au
    /// nom de la session du moment. Qu'elle change, et tout s'arrête.
    pub(super) fn sous<'b>(&'b self, arret: &'b AtomicBool) -> Res<Client<'b>> {
        Ok(Client {
            figee: Some(self.session()?.ok_or(Erreur::Deconnecte)?),
            accord: self.accord.clone(),
            libres: self.libres,
            transport: self.transport,
            coffre: self.coffre,
            mode: self.mode,
            dormir: self.dormir,
            arret: Some(arret),
        })
    }

    /// La session des appels qui suivent, si elle est toujours celle du
    /// trousseau.
    pub(super) fn session_tenue(&self) -> Res<Session> {
        let la = coffre::session(self.coffre)?.ok_or(Erreur::Deconnecte)?;
        match &self.figee {
            Some(f) if *f != la => Err(Erreur::CompteChange),
            _ => Ok(la),
        }
    }

    /// Attend, par petits pas pour entendre l'arrêt.
    pub(super) fn attendre(&self, mut reste: Duration) {
        while !reste.is_zero() && !self.arret.is_some_and(|a| a.load(Ordering::Relaxed)) {
            let pas = reste.min(Duration::from_millis(250));
            (self.dormir)(pas);
            reste -= pas;
        }
    }

    /// La session de la synchro en cours, sinon celle du trousseau.
    pub fn session(&self) -> Res<Option<Session>> {
        match &self.figee {
            Some(s) => Ok(Some(s.clone())),
            None => coffre::session(self.coffre),
        }
    }

    /// Une demande. `repete` : la rejouer ne change rien, on peut insister.
    fn demander(
        &self,
        methode: Methode,
        chemin: &str,
        jeton: Option<&Jeton>,
        condition: Condition,
        corps: Option<&Value>,
        repete: bool,
    ) -> Res<Reponse> {
        let d = Demande {
            methode,
            chemin: chemin.to_string(),
            jeton,
            condition,
            corps: corps.map(Value::to_string),
        };
        let mut attentes = ATTENTES.iter();
        loop {
            let r = self.transport.api(&d, self.arret);
            let flanche = matches!(&r, Err(Panne::Reseau(_)))
                || matches!(&r, Ok((s, _)) if *s >= 500 && *s != 507);
            if flanche && repete {
                if let Some(t) = attentes.next() {
                    self.attendre(*t);
                    continue;
                }
            }
            let (statut, texte) = r.map_err(panne)?;
            return Ok(Reponse {
                statut,
                corps: serde_json::from_str(&texte).unwrap_or(Value::Null),
            });
        }
    }

    /// Une demande au nom de la personne.
    fn avec_session(
        &self,
        methode: Methode,
        chemin: &str,
        condition: Condition,
        corps: Option<&Value>,
    ) -> Res<Reponse> {
        let s = self.session_tenue()?;
        let r = self.demander(methode, chemin, Some(&s.jeton), condition, corps, true)?;
        if r.statut == 401 {
            self.oublier(&s)?;
            return Err(Erreur::Deconnecte);
        }
        Ok(r)
    }

    /// Vide le trousseau, sauf si une autre connexion y est passée depuis.
    fn oublier(&self, s: &Session) -> Res<()> {
        match coffre::session(self.coffre)? {
            Some(la) if la.jeton != s.jeton => Ok(()),
            _ => self.coffre.vider(),
        }
    }

    // --- Le compte ---

    /// Demande un code par e-mail. Rend le défi à présenter avec lui.
    pub fn demander_code(&self, email: &str, langue: &str) -> Res<String> {
        let corps = json!({ "email": email, "lang": langue });
        // Pas de second essai : chacun enverrait un e-mail.
        let r = self.demander(
            Methode::Post,
            "/v1/auth/start",
            None,
            Condition::Aucune,
            Some(&corps),
            false,
        )?;
        defi(r)
    }

    /// Échange le code contre une session, gardée au trousseau.
    pub fn connecter(
        &self,
        email: &str,
        defi: &str,
        code: &str,
        appareil: &str,
        conditions: &str,
        langue: &str,
    ) -> Res<Connexion> {
        let corps = json!({
            "challenge_id": defi, "code": code, "device_name": appareil,
            "platform": plateforme(), "accept_terms": conditions, "lang": langue,
        });
        // Présenter l'ancien jeton le révoque : une machine, une session.
        let avant = self.session()?;
        let r = self.demander(
            Methode::Post,
            "/v1/auth/verify",
            avant.as_ref().map(|s| &s.jeton),
            Condition::Aucune,
            Some(&corps),
            false,
        )?;
        if r.statut != 200 {
            return Err(r.erreur());
        }
        let jeton = r.corps["token"]
            .as_str()
            .and_then(Jeton::lire)
            .ok_or(Erreur::Inattendu {
                statut: 200,
                code: "jeton illisible".into(),
            })?;
        let s = Session {
            email: email.to_string(),
            jeton,
        };
        if let Err(e) = coffre::garder(self.coffre, &s) {
            // Une session que personne ne pourra plus fermer : la fermer ici.
            let _ = self.demander(
                Methode::Delete,
                "/v1/session",
                Some(&s.jeton),
                Condition::Aucune,
                None,
                true,
            );
            return Err(e);
        }
        r.lire()
    }

    /// Ferme la session de cet appareil. Le trousseau est vidé d'abord, sans
    /// attendre un réseau qui peut se taire ; `false` : le serveur n'a pas pu être prévenu, et la session
    /// s'éteindra d'elle-même.
    pub fn deconnecter(&self) -> Res<bool> {
        let Some(s) = self.session()? else {
            // Rien, ou une entrée illisible : elle part aussi.
            let illisible = self.coffre.lire()?.is_some();
            self.coffre.vider()?;
            return Ok(!illisible);
        };
        let vide = self.oublier(&s);
        let r = self.demander(
            Methode::Delete,
            "/v1/session",
            Some(&s.jeton),
            Condition::Aucune,
            None,
            true,
        );
        vide?;
        Ok(matches!(r, Ok(r) if r.statut < 300 || r.statut == 401))
    }

    /// Ferme toutes les sessions. Sans réponse du serveur, celle-ci reste :
    /// c'est elle qui permet de recommencer.
    pub fn deconnecter_partout(&self) -> Res<()> {
        let s = self.session()?.ok_or(Erreur::Deconnecte)?;
        let r = self.avec_session(Methode::Delete, "/v1/sessions", Condition::Aucune, None)?;
        if r.statut >= 300 {
            return Err(r.erreur());
        }
        self.oublier(&s)
    }

    pub fn appareils(&self) -> Res<Vec<Appareil>> {
        #[derive(Deserialize)]
        struct R {
            sessions: Vec<Appareil>,
        }
        Ok(self.lire::<R>("/v1/sessions")?.sessions)
    }

    pub fn quota(&self) -> Res<Quota> {
        self.lire("/v1/quota")
    }

    /// Dit au serveur que la synchro sert encore ; rend la dernière date.
    pub fn signaler_vie(&self) -> Res<Option<String>> {
        let r = self.avec_session(
            Methode::Post,
            "/v1/sync/touch",
            Condition::Aucune,
            Some(&json!({})),
        )?;
        if r.statut != 200 {
            return Err(r.erreur());
        }
        Ok(r.corps["last_sync_at"].as_str().map(str::to_string))
    }

    /// Demande le code qui confirme la suppression du compte.
    pub fn demander_suppression(&self, langue: &str) -> Res<String> {
        let s = self.session()?.ok_or(Erreur::Deconnecte)?;
        let corps = json!({ "lang": langue });
        let r = self.demander(
            Methode::Post,
            "/v1/account/delete/start",
            Some(&s.jeton),
            Condition::Aucune,
            Some(&corps),
            false,
        )?;
        if r.statut == 401 {
            self.oublier(&s)?;
        }
        defi(r)
    }

    /// Supprime le compte et tout ce que le serveur garde. Les albums de la
    /// machine ne bougent pas.
    pub fn supprimer_compte(&self, defi: &str, code: &str) -> Res<()> {
        let s = self.session()?.ok_or(Erreur::Deconnecte)?;
        let corps = json!({ "challenge_id": defi, "code": code });
        let r = self.demander(
            Methode::Delete,
            "/v1/account",
            Some(&s.jeton),
            Condition::Aucune,
            Some(&corps),
            false,
        )?;
        if r.statut >= 300 {
            if r.statut == 401 {
                self.oublier(&s)?;
            }
            return Err(r.erreur());
        }
        self.oublier(&s)
    }

    // --- Les albums ---

    fn lire<T: DeserializeOwned>(&self, chemin: &str) -> Res<T> {
        let r = self.avec_session(Methode::Get, chemin, Condition::Aucune, None)?;
        if r.statut != 200 {
            return Err(r.erreur());
        }
        r.lire()
    }

    pub fn albums(&self) -> Res<Liste> {
        self.lire("/v1/albums")
    }

    pub fn album(&self, id: &str, version: Option<u64>) -> Res<Version> {
        let suite = version.map(|v| format!("?version={v}")).unwrap_or_default();
        let v: Version = self.lire(&format!("/v1/albums/{}{suite}", id_sur(id)?))?;
        if v.album_id != id || version.is_some_and(|n| n != v.version) {
            return Err(Erreur::ReponseDangereuse("un autre album".into()));
        }
        Ok(v)
    }

    pub fn versions(&self, id: &str) -> Res<Vec<Trace>> {
        #[derive(Deserialize)]
        struct R {
            versions: Vec<Trace>,
        }
        Ok(self
            .lire::<R>(&format!("/v1/albums/{}/versions", id_sur(id)?))?
            .versions)
    }

    pub fn ecrire(&self, id: &str, enveloppe: &Value, condition: Condition) -> Res<Ecriture> {
        let r = self.avec_session(
            Methode::Put,
            &format!("/v1/albums/{}", id_sur(id)?),
            condition,
            Some(enveloppe),
        )?;
        ecriture(r)
    }

    /// Range la version `version` du serveur parmi les écartées. `false` :
    /// elle est encore celle en place.
    pub fn ecarter_version(&self, id: &str, version: u64) -> Res<bool> {
        let r = self.avec_session(
            Methode::Post,
            &format!("/v1/albums/{}/ecarter", id_sur(id)?),
            Condition::Aucune,
            Some(&json!({ "version": version })),
        )?;
        match r.statut {
            200 => Ok(true),
            409 => Ok(false),
            _ => Err(r.erreur()),
        }
    }

    /// Dépose une version de la machine parmi les écartées, sans toucher à
    /// celle en place, qui doit être `en_place`.
    pub fn ecarter_enveloppe(&self, id: &str, enveloppe: &Value, en_place: u64) -> Res<Ecriture> {
        let r = self.avec_session(
            Methode::Post,
            &format!("/v1/albums/{}/ecarter", id_sur(id)?),
            Condition::Version(en_place),
            Some(&json!({ "envelope": enveloppe })),
        )?;
        ecriture(r)
    }

    /// Retire l'album du serveur. Celui de la machine ne bouge pas.
    pub fn supprimer_album(&self, id: &str, version: u64) -> Res<Ecriture> {
        let r = self.avec_session(
            Methode::Delete,
            &format!("/v1/albums/{}", id_sur(id)?),
            Condition::Version(version),
            None,
        )?;
        if r.statut < 300 {
            return Ok(Ecriture::Faite {
                version: r.corps["version"].as_u64().unwrap_or(version),
                saved_at: None,
            });
        }
        ecriture(r)
    }

    // --- Les photos ---

    pub fn annoncer(&self, photos: &[(String, u64)]) -> Res<Vec<Place>> {
        let liste: Vec<Value> = photos
            .iter()
            .map(|(sha, octets)| json!({ "sha256": sha, "size": octets }))
            .collect();
        let r = self.avec_session(
            Methode::Post,
            "/v1/photos/begin",
            Condition::Aucune,
            Some(&json!({ "photos": liste })),
        )?;
        if r.statut != 200 {
            return Err(r.erreur());
        }
        #[derive(Deserialize)]
        struct R {
            photos: Vec<Place>,
        }
        let places = r.lire::<R>()?.photos;
        for p in &places {
            if let Place::Upload { url, .. } = p {
                self.adresse_de_photo(url)?;
            }
        }
        Ok(places)
    }

    pub fn ranger(&self, envois: &[String]) -> Res<BTreeMap<String, Verdict>> {
        let r = self.avec_session(
            Methode::Post,
            "/v1/photos/commit",
            Condition::Aucune,
            Some(&json!({ "upload_ids": envois })),
        )?;
        if r.statut != 200 {
            return Err(r.erreur());
        }
        #[derive(Deserialize)]
        struct Un {
            upload_id: String,
            #[serde(flatten)]
            verdict: Verdict,
        }
        #[derive(Deserialize)]
        struct R {
            results: Vec<Un>,
        }
        Ok(r.lire::<R>()?
            .results
            .into_iter()
            .map(|u| (u.upload_id, u.verdict))
            .collect())
    }

    /// Les adresses de téléchargement, par empreinte. Celles que le serveur
    /// n'a pas n'y sont pas.
    pub fn adresses(&self, empreintes: &[String]) -> Res<BTreeMap<String, String>> {
        let r = self.avec_session(
            Methode::Post,
            "/v1/photos/urls",
            Condition::Aucune,
            Some(&json!({ "sha256": empreintes })),
        )?;
        if r.statut != 200 {
            return Err(r.erreur());
        }
        #[derive(Deserialize)]
        struct Un {
            sha256: String,
            url: String,
        }
        #[derive(Deserialize)]
        struct R {
            urls: Vec<Un>,
        }
        let mut m = BTreeMap::new();
        for u in r.lire::<R>()?.urls {
            self.adresse_de_photo(&u.url)?;
            m.insert(u.sha256, u.url);
        }
        Ok(m)
    }

    /// Une adresse signée ne vise que le bucket de ce mode, dans le compte du
    /// service : n'importe qui ouvre un compte chez le même hébergeur, avec un
    /// bucket du même nom.
    pub(super) fn adresse_de_photo(&self, url: &str) -> Res<()> {
        let bonne = url.strip_prefix("https://").and_then(|r| {
            let (hote, chemin) = r.split_once('/')?;
            let cle = chemin.strip_prefix(bucket(self.mode))?.strip_prefix('/')?;
            let cle = cle.split(['?', '#']).next()?;
            (hote == HOTE_PHOTOS
                && !cle.is_empty()
                && !cle.contains("..")
                && !cle.contains('%')
                && !url.bytes().any(|b| b.is_ascii_control() || b == b' '))
            .then_some(())
        });
        bonne.ok_or_else(|| Erreur::ReponseDangereuse("adresse de photo".into()))
    }
}

fn defi(r: Reponse) -> Res<String> {
    if r.statut != 202 {
        return Err(r.erreur());
    }
    r.corps["challenge_id"]
        .as_str()
        .map(str::to_string)
        .ok_or(Erreur::Inattendu {
            statut: 202,
            code: "défi illisible".into(),
        })
}

fn ecriture(r: Reponse) -> Res<Ecriture> {
    match (r.statut, r.code()) {
        (200 | 201, _) => r.corps["version"]
            .as_u64()
            .map(|version| Ecriture::Faite {
                version,
                saved_at: r.corps["saved_at"].as_str().map(str::to_string),
            })
            .ok_or(Erreur::Inattendu {
                statut: r.statut,
                code: "version illisible".into(),
            }),
        (404, "not_found") => Ok(Ecriture::Introuvable),
        (409, "photos_manquantes") => Ok(Ecriture::PhotosManquantes(r.textes("missing"))),
        (412, _) => Ok(Ecriture::Conflit(
            serde_json::from_value(r.corps["current"].clone()).ok(),
        )),
        _ => Err(r.erreur()),
    }
}

/// Un identifiant d'album qui peut entrer dans une adresse.
fn id_sur(id: &str) -> Res<&str> {
    if id.len() == 36 && id.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-') {
        Ok(id)
    } else {
        Err(Erreur::ReponseDangereuse("identifiant d'album".into()))
    }
}

/// Le nom de ce système pour le serveur.
pub const fn plateforme() -> &'static str {
    if cfg!(target_os = "ios") {
        "ios"
    } else if cfg!(windows) {
        "windows"
    } else {
        "macos"
    }
}
