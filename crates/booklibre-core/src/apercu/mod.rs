//! L'aperçu partageable (A-s2) : les planches d'un album, en images JPEG,
//! derrière un lien que sert le Worker `booklibre-apercu`.
//!
//! **Ce que ce module fait, et seulement cela.** Il parle à l'API de l'aperçu
//! (`POST /v1/previews`, révisions, `PUT` d'images, publication, lecture,
//! suppression) par le trait [`Transport`] de `relais`, qu'un faux remplace en
//! test : aucun test ne touche le réseau. Il refuse tout ce que le Worker
//! refuserait, avant l'envoi ([`jpeg`]), et il ne montre **jamais** une adresse
//! publique que la compilation ne lui a pas donnée ([`url_publique`], A21).
//!
//! **Le jeton de gestion est un [`Secret`]** : `***` en `Debug` et en
//! `Display`. Il part en `Authorization: Bearer`, jamais dans une URL, et il
//! n'entre dans aucune erreur.
//!
//! **L'adresse est compilée**, sur le patron du relais : le sandbox en debug
//! ou avec `BOOKLIBRE_RELAIS_SANDBOX=1`, sinon `BOOKLIBRE_APERCU_REEL` (un hôte
//! seul, jugé à la compilation) ; sans l'un ni l'autre, [`APERCU_URL`] est
//! `None` et l'app n'offre pas le bouton (A24).

pub mod jpeg;

use crate::relais::{hote_seul, Mode, RefusHote, Secret, Transport, SANDBOX_EN_RELEASE};
use serde::Deserialize;
use serde_json::{json, Value};
use std::time::Duration;

/// L'API du sandbox.
const SANDBOX_API: &str = "https://share-api-sandbox.booklibre.app";
/// Le préfixe d'une adresse publique, par mode (A21).
const PAGE_SANDBOX: &str = "https://share-sandbox.booklibre.app/";
const PAGE_REEL: &str = "https://share.booklibre.app/";

/// Le plus d'images qu'un aperçu porte, hors couverture et image sociale.
pub const PLANCHES_MAX: usize = 120;
/// Les points de code d'un titre que le Worker accepte.
pub const TITRE_MAX: usize = 120;

/// L'API de l'aperçu pour ce build : le sandbox en debug ou en release
/// sandbox, sinon l'hôte réel reçu, sinon rien.
pub const fn url_pour(
    debug: bool,
    sandbox: bool,
    reel: Option<&'static str>,
) -> Option<&'static str> {
    if debug || sandbox {
        Some(SANDBOX_API)
    } else {
        reel
    }
}

/// Le mode de l'API compilée : sandbox pour le sandbox, réel pour l'hôte réel.
pub const fn mode_pour(debug: bool, sandbox: bool, reel: Option<&'static str>) -> Option<Mode> {
    match url_pour(debug, sandbox, reel) {
        None => None,
        Some(_) if debug || sandbox => Some(Mode::Sandbox),
        Some(_) => Some(Mode::Reel),
    }
}

/// `BOOKLIBRE_APERCU_REEL` : `https://` et un hôte seul, ou rien. Une adresse
/// refusée arrête le build, comme celle du relais.
pub const fn reel_valide(reel: Option<&'static str>) -> Result<Option<&'static str>, &'static str> {
    let Some(url) = reel else {
        return Ok(None);
    };
    match hote_seul(url) {
        Ok(()) => Ok(Some(url)),
        Err(RefusHote::Forme) => Err("BOOKLIBRE_APERCU_REEL : https:// suivi d'un hôte"),
        Err(RefusHote::EtiquetteVide) => Err("BOOKLIBRE_APERCU_REEL : étiquette vide dans l'hôte"),
        Err(RefusHote::Caractere) => {
            Err("BOOKLIBRE_APERCU_REEL : un hôte seul, sans chemin, port, identifiants ni requête")
        }
    }
}

/// Un build sandbox et une API réelle à la fois : l'un ou l'autre.
pub const fn apercu_unique(sandbox: bool, reel: Option<&'static str>) -> Result<(), &'static str> {
    if sandbox && reel.is_some() {
        Err("BOOKLIBRE_RELAIS_SANDBOX et BOOKLIBRE_APERCU_REEL : l'un ou l'autre")
    } else {
        Ok(())
    }
}

/// L'hôte réel que la compilation a reçu par `BOOKLIBRE_APERCU_REEL`.
pub const REEL: Option<&str> = match reel_valide(option_env!("BOOKLIBRE_APERCU_REEL")) {
    Ok(r) => match apercu_unique(SANDBOX_EN_RELEASE, r) {
        Ok(()) => r,
        Err(raison) => panic!("{}", raison),
    },
    Err(raison) => panic!("{}", raison),
};

/// L'API compilée (A24). Sans elle, ni bouton ni appel.
pub const APERCU_URL: Option<&str> = url_pour(cfg!(debug_assertions), SANDBOX_EN_RELEASE, REEL);

/// Le mode de l'API compilée.
pub const APERCU_MODE: Option<Mode> = mode_pour(cfg!(debug_assertions), SANDBOX_EN_RELEASE, REEL);

// ---- ce que le serveur rend, jugé ----------------------------------------------

fn hex_minuscule(s: &str, n: usize) -> bool {
    s.len() == n && s.bytes().all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f'))
}

/// L'identifiant d'un aperçu : 32 chiffres hexadécimaux. Il entre dans les
/// chemins des appels suivants : une réponse qui n'a pas cette forme est
/// refusée.
pub fn id_valide(id: &str) -> bool {
    hex_minuscule(id, 32)
}

fn jeton_valide(j: &str) -> bool {
    hex_minuscule(j, 64)
}

/// A21 : l'adresse publique d'un aperçu vaut **exactement** le préfixe du mode
/// suivi de 32 chiffres hexadécimaux minuscules, sinon rien n'est montré. Ni
/// autre hôte, ni chemin en plus, ni requête, ni fragment, ni majuscule.
pub fn url_publique(mode: Mode, url: &str) -> bool {
    let prefixe = match mode {
        Mode::Sandbox => PAGE_SANDBOX,
        Mode::Reel => PAGE_REEL,
    };
    url.strip_prefix(prefixe).is_some_and(id_valide)
}

/// Une date d'expiration telle que le serveur l'écrit : ISO 8601 en UTC, à la
/// milliseconde (`2026-12-28T10:00:00.000Z`). Seule la forme est jugée : la
/// fenêtre l'affiche, elle n'en décide rien.
pub fn date_valide(d: &str) -> bool {
    let o = d.as_bytes();
    if o.len() < 20 || o.len() > 30 || !d.ends_with('Z') {
        return false;
    }
    o.iter().enumerate().all(|(i, c)| match i {
        4 | 7 => *c == b'-',
        10 => *c == b'T',
        13 | 16 => *c == b':',
        19 => *c == b'.' || *c == b'Z',
        _ if i == o.len() - 1 => *c == b'Z',
        _ => c.is_ascii_digit() || *c == b'.',
    })
}

// ---- les erreurs ------------------------------------------------------------------

/// Ce qui empêche un geste. Aucune ne recopie le jeton.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Erreur {
    /// Le Worker refuse : son statut, son code `erreur`, et la raison d'un
    /// `jpeg_invalide`.
    Serveur {
        statut: u16,
        code: String,
        raison: Option<String>,
    },
    /// Le réseau, avant tout statut.
    Reseau(String),
    /// Un 2xx que l'app ne sait pas lire, ou dont une valeur n'a pas la forme
    /// du contrat.
    Reponse(String),
    /// L'adresse publique rendue n'est pas celle de ce mode (A21).
    Url,
    /// Une image que l'app refuse d'envoyer (A22).
    Image { nom: String, raison: jpeg::Raison },
    /// Le titre ne se laisse pas écrire pour le Worker.
    Titre,
    /// Un aperçu de plus de [`PLANCHES_MAX`] planches, ou sans planche.
    Planches(usize),
}

impl Erreur {
    /// Le code que la fenêtre met en phrase : une chaîne fermée de lettres, de
    /// chiffres et de `_`. Jamais un texte du serveur.
    pub fn code(&self) -> String {
        match self {
            Erreur::Serveur {
                code,
                raison: Some(r),
                ..
            } if code == "jpeg_invalide" => format!("jpeg_{r}"),
            Erreur::Serveur { code, .. } => code.clone(),
            Erreur::Reseau(_) => "reseau".into(),
            Erreur::Reponse(_) => "reponse".into(),
            Erreur::Url => "url".into(),
            Erreur::Image { raison, .. } => format!("image_{raison}"),
            Erreur::Titre => "titre".into(),
            Erreur::Planches(_) => "planches".into(),
        }
    }
}

impl std::fmt::Display for Erreur {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Erreur::Serveur { statut, code, .. } => write!(f, "aperçu : {code} ({statut})"),
            Erreur::Reseau(e) => write!(f, "aperçu injoignable : {e}"),
            Erreur::Reponse(e) => write!(f, "réponse de l'aperçu illisible : {e}"),
            Erreur::Url => write!(f, "l'aperçu rend une adresse refusée"),
            Erreur::Image { nom, raison } => {
                write!(f, "l'image {nom} est refusée avant l'envoi : {raison}")
            }
            Erreur::Titre => write!(f, "le titre n'est pas un titre d'aperçu"),
            Erreur::Planches(n) => write!(f, "{n} planches : de 1 à {PLANCHES_MAX}"),
        }
    }
}

impl std::error::Error for Erreur {}

/// Le `erreur` d'un corps de refus : lettres, chiffres et `_`, 64 au plus.
fn mot_ferme(v: &Value, champ: &str) -> Option<String> {
    v[champ]
        .as_str()
        .filter(|e| {
            !e.is_empty()
                && e.len() <= 64
                && e.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        })
        .map(str::to_string)
}

// ---- le client ----------------------------------------------------------------------

/// Ce que le Worker rend à la création.
#[derive(Debug, Clone)]
pub struct Brouillon {
    pub id: String,
    pub jeton: Secret,
    pub revision: String,
}

/// Un aperçu publié.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Publie {
    pub url: String,
    pub expire_le: String,
}

/// Ce que le Worker dit d'un aperçu, quand on le lui demande.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Etat {
    /// `publie` ou `brouillon`.
    pub etat: String,
    pub url: Option<String>,
    pub expire_le: Option<String>,
    pub planches: u32,
}

/// Combien de fois une image est posée avant d'y renoncer. Une ligne qui
/// coupe de temps en temps ne doit pas coûter un aperçu de cinquante images :
/// mesuré contre le sandbox, 3 coupures de connexion sur 52 envois.
pub const ESSAIS: u32 = 3;

/// L'attente avant la deuxième tentative, doublée à chaque échec, comme
/// `voyage::lien`.
pub const ATTENTE: Duration = Duration::from_secs(2);

/// Le Worker à l'adresse `base`, dans le `mode` du build, et son transport.
pub struct Apercus<'a> {
    pub base: &'a str,
    pub mode: Mode,
    pub transport: &'a dyn Transport,
    /// L'attente avant une nouvelle tentative d'envoi d'image ([`ATTENTE`] en
    /// vrai, zéro dans un test).
    pub attente: Duration,
}

impl<'a> Apercus<'a> {
    pub fn new(base: &'a str, mode: Mode, transport: &'a dyn Transport) -> Self {
        Apercus {
            base,
            mode,
            transport,
            attente: ATTENTE,
        }
    }
}

impl Apercus<'_> {
    fn url(&self, chemin: &str) -> String {
        format!("{}{chemin}", self.base.trim_end_matches('/'))
    }

    /// Le corps d'un 2xx, ou l'erreur typée de tout autre statut.
    fn verdict(r: Result<(u16, String), String>, jeton: Option<&Secret>) -> Result<String, Erreur> {
        let masque = |t: &str| jeton.map_or(t.to_string(), |s| s.masquer(t));
        let (statut, texte) = r.map_err(|e| Erreur::Reseau(masque(&e)))?;
        if (200..300).contains(&statut) {
            return Ok(texte);
        }
        let v: Value = serde_json::from_str(&texte).unwrap_or(Value::Null);
        Err(Erreur::Serveur {
            statut,
            code: mot_ferme(&v, "erreur").unwrap_or_else(|| "illisible".into()),
            raison: mot_ferme(&v, "raison"),
        })
    }

    fn lire<T: serde::de::DeserializeOwned>(
        texte: &str,
        jeton: Option<&Secret>,
    ) -> Result<T, Erreur> {
        serde_json::from_str(texte).map_err(|e| {
            let m = e.to_string();
            Erreur::Reponse(jeton.map_or(m.clone(), |s| s.masquer(&m)))
        })
    }

    /// `POST /v1/previews` : un brouillon neuf, son identifiant, son jeton.
    pub fn creer(
        &self,
        titre: &str,
        installation: &str,
        planches: usize,
    ) -> Result<Brouillon, Erreur> {
        let titre = titre_valide(titre)?;
        let planches = planches_valides(planches)?;
        #[derive(Deserialize)]
        struct R {
            id: String,
            jeton: String,
            revision: String,
        }
        // Le corps porte le jeton : une erreur de lecture ne le recopie pas.
        let texte = Self::verdict(
            self.transport.post_json(
                &self.url("/v1/previews"),
                None,
                &json!({ "titre": titre, "installation": installation, "planches": planches }),
            ),
            None,
        )?;
        let r: R = serde_json::from_str(&texte).map_err(|_| Erreur::Reponse("création".into()))?;
        if !id_valide(&r.id) || !jeton_valide(&r.jeton) || !id_valide(&r.revision) {
            return Err(Erreur::Reponse("création : identifiant hors forme".into()));
        }
        Ok(Brouillon {
            id: r.id,
            jeton: Secret::new(r.jeton),
            revision: r.revision,
        })
    }

    /// `POST /v1/previews/{id}/revisions` : une mise à jour, au même lien.
    pub fn reviser(
        &self,
        id: &str,
        jeton: &Secret,
        titre: &str,
        planches: usize,
    ) -> Result<String, Erreur> {
        let titre = titre_valide(titre)?;
        let planches = planches_valides(planches)?;
        #[derive(Deserialize)]
        struct R {
            revision: String,
        }
        let texte = Self::verdict(
            self.transport.post_json(
                &self.url(&format!("/v1/previews/{}/revisions", chemin_id(id)?)),
                Some(jeton),
                &json!({ "titre": titre, "planches": planches }),
            ),
            Some(jeton),
        )?;
        let r: R = Self::lire(&texte, Some(jeton))?;
        if !id_valide(&r.revision) {
            return Err(Erreur::Reponse("révision hors forme".into()));
        }
        Ok(r.revision)
    }

    /// `PUT …/images/{nom}` : une image, **nettoyée et validée d'abord**
    /// (A22). `nom` : `couverture`, `social` ou le rang de la planche.
    pub fn televerser(
        &self,
        id: &str,
        jeton: &Secret,
        revision: &str,
        nom: &str,
        jpeg: &[u8],
    ) -> Result<(), Erreur> {
        let propre = jpeg::nettoyer(jpeg, nom == "social").map_err(|raison| Erreur::Image {
            nom: nom.to_string(),
            raison,
        })?;
        if propre.len() > jpeg::IMAGE_MAX {
            return Err(Erreur::Serveur {
                statut: 413,
                code: "image_trop_grosse".into(),
                raison: None,
            });
        }
        if !nom_valide(nom) || !id_valide(revision) {
            return Err(Erreur::Reponse("nom d'image hors forme".into()));
        }
        let url = self.url(&format!(
            "/v1/previews/{}/revisions/{revision}/images/{nom}",
            chemin_id(id)?
        ));
        // Un PUT se rejoue sans risque : le Worker écrit l'objet de ce nom, et
        // le même nom donne le même objet. Trois essais sur une coupure, un 5xx
        // ou un 429 ; jamais sur un 4xx, qui dit que l'image est à revoir.
        let mut attente = self.attente;
        let mut essai = 1;
        loop {
            let issue = self
                .transport
                .put_octets(&url, jeton, "image/jpeg", &propre);
            let a_rejouer = match &issue {
                Err(_) => true,
                Ok((statut, _)) => *statut == 429 || *statut >= 500,
            };
            if !a_rejouer || essai >= ESSAIS {
                return Self::verdict(issue, Some(jeton)).map(|_| ());
            }
            std::thread::sleep(attente);
            attente *= 2;
            essai += 1;
        }
    }

    /// `POST …/publier` : le lien public et son expiration. L'adresse est
    /// jugée (A21) : une adresse que ce mode ne sert pas n'est pas rendue.
    pub fn publier(&self, id: &str, jeton: &Secret, revision: &str) -> Result<Publie, Erreur> {
        #[derive(Deserialize)]
        struct R {
            url: String,
            expire_le: String,
        }
        if !id_valide(revision) {
            return Err(Erreur::Reponse("révision hors forme".into()));
        }
        let texte = Self::verdict(
            self.transport.post_json(
                &self.url(&format!(
                    "/v1/previews/{}/revisions/{revision}/publier",
                    chemin_id(id)?
                )),
                Some(jeton),
                &json!({}),
            ),
            Some(jeton),
        )?;
        let r: R = Self::lire(&texte, Some(jeton))?;
        if !url_publique(self.mode, &r.url) {
            return Err(Erreur::Url);
        }
        if !date_valide(&r.expire_le) {
            return Err(Erreur::Reponse("date d'expiration hors forme".into()));
        }
        Ok(Publie {
            url: r.url,
            expire_le: r.expire_le,
        })
    }

    /// `GET /v1/previews/{id}` : l'état, relu quand le panneau s'ouvre.
    /// Inconnu ou expiré, le Worker rend 404 sans dire lequel.
    pub fn lire_etat(&self, id: &str, jeton: &Secret) -> Result<Etat, Erreur> {
        #[derive(Deserialize)]
        struct R {
            etat: String,
            url: Option<String>,
            expire_le: Option<String>,
            planches: u32,
        }
        let texte = Self::verdict(
            self.transport.get(
                &self.url(&format!("/v1/previews/{}", chemin_id(id)?)),
                Some(jeton),
            ),
            Some(jeton),
        )?;
        let r: R = Self::lire(&texte, Some(jeton))?;
        if r.etat != "publie" && r.etat != "brouillon" {
            return Err(Erreur::Reponse("état inconnu".into()));
        }
        if let Some(u) = &r.url {
            if !url_publique(self.mode, u) {
                return Err(Erreur::Url);
            }
        }
        if r.expire_le.as_deref().is_some_and(|d| !date_valide(d)) {
            return Err(Erreur::Reponse("date d'expiration hors forme".into()));
        }
        Ok(Etat {
            etat: r.etat,
            url: r.url,
            expire_le: r.expire_le,
            planches: r.planches,
        })
    }

    /// `DELETE /v1/previews/{id}` : l'aperçu part de nos serveurs (204).
    pub fn supprimer(&self, id: &str, jeton: &Secret) -> Result<(), Erreur> {
        Self::verdict(
            self.transport.delete(
                &self.url(&format!("/v1/previews/{}", chemin_id(id)?)),
                jeton,
            ),
            Some(jeton),
        )
        .map(|_| ())
    }
}

/// Le nom d'une image : `couverture`, `social`, ou un rang sans zéro de tête.
fn nom_valide(nom: &str) -> bool {
    nom == "couverture"
        || nom == "social"
        || nom == "0"
        || (!nom.starts_with('0')
            && !nom.is_empty()
            && nom.len() <= 3
            && nom.bytes().all(|c| c.is_ascii_digit()))
}

/// L'identifiant tel qu'il entre dans un chemin : celui que l'app a reçu et
/// gardé, jugé encore une fois (un `apercus.json` se répare à la main).
fn chemin_id(id: &str) -> Result<&str, Erreur> {
    if id_valide(id) {
        Ok(id)
    } else {
        Err(Erreur::Reponse("identifiant hors forme".into()))
    }
}

fn planches_valides(n: usize) -> Result<usize, Erreur> {
    if (1..=PLANCHES_MAX).contains(&n) {
        Ok(n)
    } else {
        Err(Erreur::Planches(n))
    }
}

/// Un titre que le Worker accepte, sauf la forme NFC que la fenêtre établit
/// (`String.normalize`) : le moteur n'a pas de table de normalisation. Ni
/// vide, ni plus de [`TITRE_MAX`] points de code, ni contrôle ni marque de
/// direction.
pub fn titre_valide(t: &str) -> Result<&str, Erreur> {
    let mauvais =
        |c: char| c.is_control() || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}');
    if t.is_empty() || t.chars().count() > TITRE_MAX || t.chars().any(mauvais) {
        Err(Erreur::Titre)
    } else {
        Ok(t)
    }
}

#[cfg(test)]
mod tests;
