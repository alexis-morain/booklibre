//! La synchro des albums entre les appareils d'une même personne (S-s6).
//!
//! Le client du serveur Booklibre, commun aux trois systèmes et sans écran.
//! Quatre étages, du bas vers le haut :
//!
//! - [`coffre`] : le jeton de connexion, dans le trousseau du système et nulle
//!   part ailleurs ;
//! - [`transport`] : les octets sur le réseau, remplaçable dans les tests ;
//! - [`client`] : les routes du serveur, une fonction chacune ;
//! - [`moteur`] : ce qui part, ce qui arrive, et ce qui se passe quand deux
//!   appareils ont changé le même album.
//!
//! Quatre règles valent partout. Rien ne part sans un accord donné pour ce
//! compte, ni un album pour la première fois sans un geste. Une photo est
//! reconnue à son empreinte SHA-256, revérifiée à l'arrivée. Rien de ce qui
//! vient du serveur ne devient un chemin sans passer par
//! [`crate::confinement`]. Et la synchro ne remplace un album d'ici que s'il
//! n'a pas bougé depuis la version commune, et en garde alors une copie ; sinon
//! le désaccord se rend ([`moteur::Issue::Conflit`]), il ne se tranche pas ici.

pub mod client;
pub mod coffre;
mod disque;
pub mod enveloppe;
pub mod moteur;
pub mod transport;

#[cfg(test)]
mod tests;

use crate::relais::{hote_seul, Mode, RefusHote, SANDBOX_EN_RELEASE};

/// Le serveur d'essai.
pub const SANDBOX: &str = "https://booklibre-sync-sandbox.alexis-c1f.workers.dev";

/// Le serveur d'un build : l'essai en développement ou sous le drapeau
/// sandbox, sinon l'hôte réel s'il a été compilé, sinon aucun.
pub const fn url_pour(
    debug: bool,
    sandbox: bool,
    reel: Option<&'static str>,
) -> Option<&'static str> {
    if debug || sandbox {
        Some(SANDBOX)
    } else {
        reel
    }
}

pub const fn mode_pour(debug: bool, sandbox: bool, reel: Option<&'static str>) -> Option<Mode> {
    match url_pour(debug, sandbox, reel) {
        None => None,
        Some(_) if debug || sandbox => Some(Mode::Sandbox),
        Some(_) => Some(Mode::Reel),
    }
}

/// `BOOKLIBRE_SYNC_REEL` : `https://` et un hôte seul, ou rien.
pub const fn reel_valide(reel: Option<&'static str>) -> Result<Option<&'static str>, &'static str> {
    let Some(url) = reel else {
        return Ok(None);
    };
    match hote_seul(url) {
        Ok(()) => Ok(Some(url)),
        Err(RefusHote::Forme) => Err("BOOKLIBRE_SYNC_REEL : https:// suivi d'un hôte"),
        Err(RefusHote::EtiquetteVide) => Err("BOOKLIBRE_SYNC_REEL : étiquette d'hôte vide"),
        Err(RefusHote::Caractere) => Err("BOOKLIBRE_SYNC_REEL : hôte seul, ni chemin ni port"),
    }
}

const REEL: Option<&str> = match reel_valide(option_env!("BOOKLIBRE_SYNC_REEL")) {
    Ok(r) => {
        assert!(
            !(SANDBOX_EN_RELEASE && r.is_some()),
            "synchro : le sandbox et le réel ne se compilent pas ensemble"
        );
        r
    }
    Err(raison) => panic!("{}", raison),
};

/// Le serveur de ce build. `None` : la synchro n'existe pas, et rien ne doit
/// la montrer. C'est l'état d'une version publiée tant que le serveur réel
/// n'est pas ouvert.
pub const SYNC_URL: Option<&str> = url_pour(cfg!(debug_assertions), SANDBOX_EN_RELEASE, REEL);
pub const SYNC_MODE: Option<Mode> = mode_pour(cfg!(debug_assertions), SANDBOX_EN_RELEASE, REEL);

/// Où vont et d'où viennent les photos : le compte du service chez l'hébergeur,
/// juridiction européenne, le même pour l'essai et le réel. Le serveur en signe
/// les adresses avec `R2_ACCOUNT_ID` : changer l'un sans l'autre arrête les
/// photos.
pub const HOTE_PHOTOS: &str = "c1ff7348bd271fe738eea4467e6d4d88.eu.r2.cloudflarestorage.com";

/// Le bucket des photos de ce mode. Une adresse signée qui en vise un autre est
/// refusée : l'essai et le réel ne se mélangent pas.
pub const fn bucket(mode: Mode) -> &'static str {
    match mode {
        Mode::Sandbox => "booklibre-sync-sandbox",
        Mode::Reel => "booklibre-sync-reel",
    }
}

/// Ce qui arrête la synchro. Chaque cas demande autre chose à la personne :
/// c'est ce qui le distingue d'un autre.
#[derive(Clone, PartialEq, Eq)]
pub enum Erreur {
    /// Le réseau n'a pas répondu. Rien n'est perdu, tout se reprend.
    HorsLigne(String),
    /// Le serveur ne reconnaît plus la session, ou il n'y en a pas : le
    /// trousseau est vidé, les albums de la machine ne bougent pas.
    Deconnecte,
    CompteSuspendu,
    /// Une autre connexion a pris la place pendant la synchro : on s'arrête,
    /// l'album d'une personne n'entre pas dans le compte d'une autre.
    CompteChange,
    /// Personne n'a accepté, pour ce compte, que des photos partent.
    AccordManquant,
    CodeInvalide,
    /// Les conditions ont changé : la version à accepter.
    ConditionsAAccepter(String),
    TropDeDemandes,
    ServeurIndisponible,
    QuotaPlein {
        disponibles: u64,
        demandes: u64,
    },
    TropDAlbums,
    /// L'album vient d'une version plus récente de Booklibre.
    AlbumTropRecent,
    /// Des photos de l'album ne sont ni sur la machine ni sur le serveur.
    PhotosIntrouvables(Vec<String>),
    /// Des photos que le serveur refuse, et pourquoi.
    PhotosRefusees(Vec<(String, String)>),
    /// Une photo au moins n'est pas celle que l'album connaissait : retouchée
    /// ailleurs, ou d'un autre dossier. Rien ne part avant que la personne ait
    /// confirmé celles que [`moteur::photos_a_confirmer`] nomme.
    PhotosNonReconnues,
    /// Un album d'une version d'avant : l'ouvrir dans l'app le met à jour.
    AlbumAncien,
    /// Un texte de l'album ressemble à l'adresse d'un fichier de la machine :
    /// le serveur refuserait tout l'album.
    TexteRefuse(String),
    AlbumRefuse(String),
    /// Ce que le serveur a rendu ne peut pas être écrit sans risque.
    ReponseDangereuse(String),
    OuvertAilleurs,
    /// Une autre synchro travaille déjà dans ce dossier.
    DejaEnCours,
    /// Pas assez d'espace libre pour recevoir.
    DisquePlein,
    /// Le dossier d'arrivée porte déjà un autre album.
    DossierOccupe,
    /// L'album a changé sur la machine pendant la réception : rien d'écrit.
    ChangePendant,
    /// Arrêté par la personne.
    Interrompu,
    Trousseau(String),
    Local(String),
    Inattendu {
        statut: u16,
        code: String,
    },
}

impl std::fmt::Display for Erreur {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Erreur::HorsLigne(e) => write!(f, "synchro : pas de réseau ({e})"),
            Erreur::Deconnecte => f.write_str("synchro : déconnecté"),
            Erreur::CompteSuspendu => f.write_str("synchro : compte suspendu"),
            Erreur::CompteChange => f.write_str("synchro : le compte a changé en route"),
            Erreur::AccordManquant => {
                f.write_str("synchro : rien ne part sans l'accord donné pour ce compte")
            }
            Erreur::CodeInvalide => f.write_str("synchro : code faux ou expiré"),
            Erreur::ConditionsAAccepter(_) => write!(f, "synchro : conditions à accepter"),
            Erreur::TropDeDemandes => {
                f.write_str("synchro : trop de demandes, réessayer plus tard")
            }
            Erreur::ServeurIndisponible => f.write_str("synchro : serveur indisponible"),
            Erreur::QuotaPlein {
                disponibles,
                demandes,
            } => write!(
                f,
                "synchro : espace plein ({demandes} octets demandés, {disponibles} libres)"
            ),
            Erreur::TropDAlbums => f.write_str("synchro : trop d'albums sur le serveur"),
            Erreur::AlbumTropRecent => {
                f.write_str("synchro : album d'une version plus récente de Booklibre")
            }
            // Des nombres, jamais les noms : ce texte finit dans un journal.
            Erreur::PhotosIntrouvables(v) => {
                write!(f, "synchro : {} photo(s) introuvable(s)", v.len())
            }
            Erreur::PhotosRefusees(v) => write!(f, "synchro : {} photo(s) refusée(s)", v.len()),
            Erreur::PhotosNonReconnues => f.write_str(
                "synchro : des photos du dossier ne sont pas celles que l'album connaît",
            ),
            Erreur::AlbumAncien => {
                f.write_str("synchro : album d'une version d'avant, à ouvrir d'abord dans l'app")
            }
            Erreur::TexteRefuse(_) => {
                f.write_str("synchro : un texte de l'album ressemble à l'adresse d'un fichier")
            }
            Erreur::AlbumRefuse(r) => {
                write!(f, "synchro : album refusé par le serveur ({})", un_code(r))
            }
            Erreur::ReponseDangereuse(r) => write!(f, "synchro : réponse du serveur refusée ({r})"),
            Erreur::OuvertAilleurs => f.write_str("synchro : album ouvert dans une autre fenêtre"),
            Erreur::DejaEnCours => f.write_str("synchro : déjà en cours dans ce dossier"),
            Erreur::DisquePlein => f.write_str("synchro : plus assez d'espace libre"),
            Erreur::DossierOccupe => f.write_str("synchro : le dossier porte déjà un autre album"),
            Erreur::ChangePendant => {
                f.write_str("synchro : l'album a changé pendant la réception, rien n'est écrit")
            }
            Erreur::Interrompu => f.write_str("synchro : arrêtée"),
            Erreur::Trousseau(e) => write!(f, "synchro : trousseau du système ({e})"),
            Erreur::Local(e) => write!(f, "synchro : erreur sur cette machine{}", cause(e)),
            Erreur::Inattendu { statut, code } => write!(f, "synchro : réponse {statut} {code}"),
        }
    }
}

/// Le même texte que [`Display`](std::fmt::Display) : ni nom de photo, ni texte
/// de l'album, même quand un `{:?}` ou un `unwrap` finit dans un journal.
impl std::fmt::Debug for Erreur {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self}")
    }
}

impl std::error::Error for Erreur {}

/// Un code du serveur, tel quel ; une phrase, qui pourrait recopier l'album, ne
/// va pas au journal.
fn un_code(t: &str) -> &str {
    let code = t.len() <= 40
        && t.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_');
    if code {
        t
    } else {
        "texte libre"
    }
}

/// Ce qu'un journal retient d'une erreur du disque : le numéro du système, et
/// jamais la phrase, qui nomme un dossier, une photo ou un album.
pub fn cause(e: &str) -> String {
    let n: String = e
        .rsplit_once("(os error ")
        .map(|(_, r)| r.chars().take_while(char::is_ascii_digit).collect())
        .unwrap_or_default();
    if n.is_empty() {
        n
    } else {
        format!(" (os error {n})")
    }
}

pub type Res<T> = Result<T, Erreur>;

pub(crate) fn local(e: impl std::fmt::Display) -> Erreur {
    Erreur::Local(e.to_string())
}
