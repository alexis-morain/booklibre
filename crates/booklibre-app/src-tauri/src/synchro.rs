//! La synchro, côté app (S-s6, lot 2) : ce que la fenêtre peut demander, ce
//! qu'elle en voit, et ce que cette machine retient.
//!
//! Tout ce qui décide est dans `booklibre_core::sync`. Ici :
//!
//! - **rien ne part sans un geste.** Ni le lancement ni l'ouverture d'un album
//!   n'appellent le serveur ; [`synchro_etat`] ne lit que la machine ;
//! - **aucun envoi sans accord (Y55).** L'accord est lié au compte : un autre
//!   compte le redemande et repart d'une liste d'albums vide ;
//! - **le jeton ne sort pas du trousseau.** La fenêtre reçoit l'adresse, des
//!   nombres et des codes d'erreur ; un journal reçoit moins encore ;
//! - **un album ouvert peut partir, jamais être remplacé** : l'éditeur en
//!   tient une copie en mémoire et l'écrirait par-dessus ce qui arrive.

use crate::{signet, AppState};
use booklibre_core::relais::Mode;
use booklibre_core::sync::client::{plateforme, Client, Ecriture, Qui, Tete};
use booklibre_core::sync::coffre::Trousseau;
use booklibre_core::sync::moteur::{self, Desaccord, Issue, Progres, Recu, Sens, Suivi};
use booklibre_core::sync::transport::Reseau;
use booklibre_core::sync::{cause, enveloppe, Erreur, SYNC_MODE, SYNC_URL};
use booklibre_core::{chrono, model::Album, portable};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager};

/// Les réglages de la synchro sur cette machine, au dossier de données.
const FICHIER: &str = "synchro-reglages.json";

/// Les conditions que l'écran de connexion montre. Le serveur les compare : il
/// refuse une version qu'il ne connaît plus.
const CONDITIONS: &str = "2026-12-23";
const PAGE_FR: &str = "https://booklibre.app/fr/synchronisation/";
const PAGE_EN: &str = "https://booklibre.app/sync/";

/// Sans synchro pendant ce temps, le serveur efface sa copie.
const JOURS_GARDES: i64 = 180;

const EN_RECEPTION: &str = "refus-ouvrir:reception";

/// Ce que la fenêtre tient ouvert côté Rust.
#[derive(Default)]
pub struct Tenu {
    /// Une synchro à la fois.
    travail: Mutex<()>,
    arret: AtomicBool,
    /// Les désaccords montrés, par `album_id` : le choix de la personne vaut
    /// contre la version qu'elle a vue, pas contre une autre arrivée depuis.
    desaccords: Mutex<BTreeMap<String, Desaccord>>,
    /// Le verrou de [`FICHIER`].
    reglages: Mutex<()>,
    prises: Mutex<Prises>,
}

/// Un album s'ouvre ou se reçoit, jamais les deux : ouvert, l'éditeur en garde
/// une copie, que son prochain enregistrement graverait par-dessus ce qui
/// arrive.
#[derive(Default)]
struct Prises {
    recoit: Option<PathBuf>,
    /// Les ouvertures en cours, du premier octet lu à `AppState::marque`, et
    /// les écritures.
    ouvre: Vec<PathBuf>,
}

/// Une ouverture en cours ; elle se retire en tombant.
pub struct Ouverture<'a>(&'a Tenu, PathBuf);

impl Drop for Ouverture<'_> {
    fn drop(&mut self) {
        let mut p = self.0.prises();
        if let Some(i) = p.ouvre.iter().position(|d| *d == self.1) {
            p.ouvre.remove(i);
        }
    }
}

/// Ce que `Suivi::reserver` a pris se rend en tombant, même sur une panique :
/// sinon l'album ne s'ouvrirait plus.
struct Reservation<'a>(&'a Tenu);

impl Drop for Reservation<'_> {
    fn drop(&mut self) {
        self.0.prises().recoit = None;
    }
}

/// Le même dossier a plusieurs noms : un lien, `/var` et `/private/var`. Celui
/// d'un album à naître se lit par son parent.
fn vrai_dossier(dir: &Path) -> PathBuf {
    dir.canonicalize()
        .or_else(|e| match (dir.parent(), dir.file_name()) {
            (Some(p), Some(n)) => p.canonicalize().map(|p| p.join(n)),
            _ => Err(e),
        })
        .unwrap_or_else(|_| dir.to_path_buf())
}

impl Tenu {
    fn prises(&self) -> std::sync::MutexGuard<'_, Prises> {
        self.prises.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// À tenir le temps d'ouvrir un album, ou de l'écrire. Le refus est un code que
    /// `bridge.ts` met en phrase.
    pub fn ouvrir(&self, dir: &Path) -> Result<Ouverture<'_>, String> {
        let dir = vrai_dossier(dir);
        let mut p = self.prises();
        if p.recoit.as_ref() == Some(&dir) {
            return Err(EN_RECEPTION.into());
        }
        p.ouvre.push(dir.clone());
        drop(p);
        Ok(Ouverture(self, dir))
    }

    /// `Suivi::reserver` : vrai si l'album n'est ni ouvert ni en train de
    /// s'ouvrir, et il ne s'ouvrira plus avant la fin de la
    /// [`Reservation`].
    fn reserver(&self, dir: &Path, ouvert: &Mutex<Option<PathBuf>>) -> bool {
        let dir = vrai_dossier(dir);
        let mut p = self.prises();
        let ouvert = ouvert.lock().unwrap_or_else(|e| e.into_inner());
        if p.ouvre.contains(&dir) || ouvert.as_deref().map(vrai_dossier).as_ref() == Some(&dir) {
            return false;
        }
        p.recoit = Some(dir);
        true
    }

    /// Une synchro à la fois. Une panique passée ne bloque pas les suivantes.
    fn seul(&self) -> Rendu<std::sync::MutexGuard<'_, ()>> {
        match self.travail.try_lock() {
            Ok(g) => Ok(g),
            Err(std::sync::TryLockError::Poisoned(e)) => Ok(e.into_inner()),
            Err(std::sync::TryLockError::WouldBlock) => Err(Refus::simple("deja_en_cours")),
        }
    }

    /// Un geste du client, qui ne remplace aucun album ouvert.
    fn suivre<T>(
        &self,
        ouvert: &Mutex<Option<PathBuf>>,
        dire: &(dyn Fn(Progres) + Sync),
        f: impl FnOnce(&Suivi) -> T,
    ) -> T {
        let _rendue = Reservation(self);
        f(&Suivi {
            dire,
            arret: &self.arret,
            reserver: &|dir| self.reserver(dir, ouvert),
        })
    }
}

// ---- ce que la machine retient ---------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Reglages {
    /// Le compte, haché. Un autre compte ne reprend rien de ce qui suit.
    #[serde(default)]
    compte: String,
    /// La personne a lu ce qui part et l'a accepté : la version des conditions
    /// qu'elle a lue. Une autre redemande.
    #[serde(default)]
    conditions: Option<String>,
    /// Les albums synchronisés, par `album_id`.
    #[serde(default)]
    albums: BTreeSet<String>,
    /// La dernière synchro que le serveur a notée depuis cette machine.
    #[serde(default)]
    derniere: Option<String>,
    /// iPhone : ne rien transférer hors du Wi-Fi.
    #[serde(default = "vrai")]
    wifi_seulement: bool,
}

fn vrai() -> bool {
    true
}

impl Default for Reglages {
    fn default() -> Self {
        Reglages {
            compte: String::new(),
            conditions: None,
            albums: BTreeSet::new(),
            derniere: None,
            wifi_seulement: true,
        }
    }
}

impl Reglages {
    /// Illisible vaut vide : l'accord se redemande, rien ne part tout seul.
    fn lire(dir: &Path) -> Reglages {
        std::fs::read_to_string(dir.join(FICHIER))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    fn accord(&self) -> bool {
        self.conditions.as_deref() == Some(CONDITIONS)
    }

    /// Ceux de ce compte, ou des neufs. Le choix du réseau est à la machine.
    fn pour(self, compte: &str) -> Reglages {
        if self.compte == compte {
            return self;
        }
        Reglages {
            compte: compte.to_string(),
            wifi_seulement: self.wifi_seulement,
            ..Reglages::default()
        }
    }

    fn ecrire(&self, dir: &Path) -> Result<(), String> {
        let texte = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        crate::commande::ecrire_prive(dir, FICHIER, &texte)
    }
}

// ---- ce que la fenêtre voit ------------------------------------------------------------

/// Un refus : un code que l'écran traduit, et ce qu'il doit nommer.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Refus {
    code: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    n: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    texte: Option<String>,
}

impl Refus {
    fn simple(code: &'static str) -> Self {
        Refus {
            code,
            ..Refus::default()
        }
    }
    fn avec(code: &'static str, texte: String) -> Self {
        Refus {
            texte: Some(texte),
            ..Refus::simple(code)
        }
    }

    /// Inutile de passer à l'album suivant : il rencontrerait le même mur.
    fn arrete_tout(&self) -> bool {
        matches!(
            self.code,
            "hors_ligne"
                | "deconnecte"
                | "suspendu"
                | "trop_de_demandes"
                | "indisponible"
                | "interrompu"
                | "trousseau"
                | "compte_change"
                | "accord"
        )
    }
}

impl From<Erreur> for Refus {
    fn from(e: Erreur) -> Self {
        // `Display` ne nomme ni photo ni texte de l'album.
        booklibre_core::log::line(&e.to_string());
        match e {
            Erreur::HorsLigne(_) => Refus::simple("hors_ligne"),
            Erreur::Deconnecte => Refus::simple("deconnecte"),
            Erreur::CompteChange => Refus::simple("compte_change"),
            Erreur::AccordManquant => Refus::simple("accord"),
            Erreur::CompteSuspendu => Refus::simple("suspendu"),
            Erreur::CodeInvalide => Refus::simple("code_invalide"),
            Erreur::ConditionsAAccepter(_) => Refus::simple("conditions"),
            Erreur::TropDeDemandes => Refus::simple("trop_de_demandes"),
            Erreur::ServeurIndisponible => Refus::simple("indisponible"),
            Erreur::QuotaPlein { .. } => Refus::simple("espace_plein"),
            Erreur::TropDAlbums => Refus::simple("trop_d_albums"),
            Erreur::AlbumTropRecent => Refus::simple("trop_recent"),
            Erreur::PhotosIntrouvables(v) => Refus {
                n: Some(v.len()),
                texte: v.into_iter().next(),
                ..Refus::simple("photos_introuvables")
            },
            Erreur::PhotosRefusees(v) => Refus {
                n: Some(v.len()),
                texte: v.into_iter().next().map(|(nom, _)| nom),
                ..Refus::simple("photos_refusees")
            },
            Erreur::PhotosNonReconnues => Refus::simple("photos_non_reconnues"),
            Erreur::AlbumAncien => Refus::simple("album_ancien"),
            Erreur::DejaEnCours => Refus::simple("deja_en_cours"),
            Erreur::DisquePlein => Refus::simple("disque_plein"),
            Erreur::TexteRefuse(t) => Refus::avec("texte_refuse", t),
            Erreur::OuvertAilleurs => Refus::simple("ouvert"),
            Erreur::ChangePendant => Refus::simple("change_pendant"),
            Erreur::Interrompu => Refus::simple("interrompu"),
            Erreur::Trousseau(d) => Refus::avec("trousseau", d),
            Erreur::Local(d) => Refus::avec("local", d),
            Erreur::AlbumRefuse(_)
            | Erreur::ReponseDangereuse(_)
            | Erreur::DossierOccupe
            | Erreur::Inattendu { .. } => Refus::simple("inattendu"),
        }
    }
}

impl From<String> for Refus {
    fn from(e: String) -> Self {
        // Ces phrases-là nomment des dossiers et des photos.
        booklibre_core::log::line(&Erreur::Local(e.clone()).to_string());
        Refus::avec("local", e)
    }
}

type Rendu<T> = Result<T, Refus>;

/// Un album de cette machine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AlbumIci {
    /// Le nom de son dossier : ce que la fenêtre rend pour le désigner.
    id: String,
    album_id: String,
    titre: String,
    actif: bool,
    derniere: Option<String>,
}

/// L'état lu sur la machine, sans réseau.
#[derive(Debug, Clone, Serialize)]
pub struct Etat {
    email: Option<String>,
    accord: bool,
    albums: Vec<AlbumIci>,
    wifi_seulement: bool,
    /// Le serveur d'essai : ce qu'il garde peut disparaître.
    essai: bool,
}

/// Un album du serveur que cette machine n'a pas.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AlbumDistant {
    album_id: String,
    titre: String,
    appareil: Option<String>,
    date: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AppareilVu {
    nom: String,
    plateforme: String,
    dernier: String,
    courant: bool,
}

/// Le compte vu du serveur.
#[derive(Debug, Clone, Serialize)]
pub struct Compte {
    pris: u64,
    limite: u64,
    appareils: Vec<AppareilVu>,
    /// Sur le serveur et pas ici.
    ailleurs: Vec<AlbumDistant>,
    /// Les albums que le serveur garde, par `album_id`.
    gardes: Vec<String>,
    derniere: Option<String>,
    /// Le jour où le serveur effacera sa copie si rien ne se synchronise. Un
    /// autre appareil a pu repousser cette date : c'est « au plus tôt ».
    efface_le: Option<String>,
}

/// L'une des deux versions d'un désaccord.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Cote {
    appareil: Option<String>,
    date: Option<String>,
    titre: String,
    pages: usize,
    photos: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct DeuxVersions {
    ici: Cote,
    serveur: Cote,
    /// Combien de doubles pages n'ont pas le même contenu.
    differentes: usize,
}

/// Ce qu'un passage a fait d'un album.
#[derive(Debug, Clone, Serialize)]
pub struct Passage {
    id: String,
    album_id: String,
    /// Son dossier, pour l'ouvrir comme un album récent.
    dir: PathBuf,
    titre: String,
    /// `a_jour`, `envoye`, `recu`, `deux_versions`, `retire`, `absent`,
    /// `refus`.
    etat: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    refus: Option<Refus>,
    #[serde(skip_serializing_if = "Option::is_none")]
    versions: Option<DeuxVersions>,
    /// Photos arrivées, photos reçues sous un autre nom, polices que cette
    /// machine n'a pas.
    photos: usize,
    renommees: usize,
    polices: Vec<String>,
    /// Après un choix : l'autre version est gardée 30 jours sur le serveur.
    gardee: Option<bool>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Bilan {
    passages: Vec<Passage>,
    /// Ce qui a arrêté la tournée avant la fin.
    arret: Option<Refus>,
}

/// L'avancement, émis sur `synchro:progres`.
#[derive(Debug, Clone, Serialize)]
struct Avance {
    titre: String,
    envoi: bool,
    photos: usize,
    sur: usize,
}

// ---- les fonctions pures ---------------------------------------------------------------

/// Un nom de dossier tiré d'un titre **venu du serveur** : lettres, chiffres,
/// espace, tiret, soulignement et apostrophe. Ni séparateur, ni `..`, ni nom
/// réservé de Windows, ni nom caché. La fin vient de l'identité de l'album :
/// une réception coupée retrouve son dossier, et deux albums du même titre ont
/// chacun le leur.
fn nom_de_dossier(titre: &str, album_id: &str) -> String {
    let propre: String = titre
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '\'' | '’') {
                c
            } else {
                ' '
            }
        })
        .take(60)
        .collect();
    let mots: Vec<&str> = propre.split_whitespace().collect();
    let base = if mots.is_empty() {
        "Album".to_string()
    } else {
        mots.join(" ")
    };
    let fin: String = album_id
        .chars()
        .filter(char::is_ascii_hexdigit)
        .take(8)
        .collect();
    format!("{base}-{fin}")
}

/// La date d'effacement qui suit une synchro.
fn effacement(derniere: &str) -> Option<String> {
    chrono::DateTime::parse_from_rfc3339(derniere)
        .ok()
        .map(|d| (d + chrono::Duration::days(JOURS_GARDES)).to_rfc3339())
}

fn cote(album: &Album, qui: Qui) -> Cote {
    Cote {
        appareil: qui.device_name,
        date: qui.saved_at,
        titre: album.title.clone(),
        pages: album.spreads.len() * 2,
        photos: enveloppe::montrees(album).len(),
    }
}

/// Les doubles pages qui n'ont pas le même contenu, rang par rang. Une photo
/// se compare par son empreinte : elle a pu changer de nom en arrivant.
fn differentes(a: &Album, b: &Album) -> usize {
    fn contenu(album: &Album) -> Vec<String> {
        album
            .spreads
            .iter()
            .map(|s| {
                let mut v = serde_json::to_value(s).unwrap_or_default();
                par_empreinte(&mut v, album);
                v.to_string()
            })
            .collect()
    }
    fn par_empreinte(v: &mut serde_json::Value, album: &Album) {
        match v {
            serde_json::Value::Object(o) => {
                for (cle, x) in o.iter_mut() {
                    if cle == "src" {
                        if let Some(sha) = x.as_str().and_then(|s| album.photos.get(s)) {
                            *x = sha.clone().into();
                        }
                    } else {
                        par_empreinte(x, album);
                    }
                }
            }
            serde_json::Value::Array(l) => l.iter_mut().for_each(|x| par_empreinte(x, album)),
            _ => {}
        }
    }
    let (a, b) = (contenu(a), contenu(b));
    let communes = a.iter().zip(&b).filter(|(x, y)| x != y).count();
    communes + a.len().abs_diff(b.len())
}

/// Les albums de `base`, le dernier modifié d'abord. Un album illisible n'est
/// pas là : il ne partirait pas.
fn albums_ici(base: &Path) -> Vec<(PathBuf, String, Album)> {
    let mut v: Vec<_> = std::fs::read_dir(base)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .filter_map(|e| {
            let dir = e.path();
            let json = dir.join("album.json");
            let album = portable::lire_fichier(&json).ok()?;
            let quand = json.metadata().and_then(|m| m.modified()).ok()?;
            Some((
                quand,
                dir,
                e.file_name().to_string_lossy().into_owned(),
                album,
            ))
        })
        .collect();
    v.sort_by(|a, b| b.0.cmp(&a.0));
    v.into_iter().map(|(_, d, id, a)| (d, id, a)).collect()
}

fn vide(id: &str, dir: &Path, (album_id, titre): (&str, &str), etat: &'static str) -> Passage {
    Passage {
        id: id.to_string(),
        dir: dir.to_path_buf(),
        album_id: album_id.to_string(),
        titre: titre.to_string(),
        etat,
        refus: None,
        versions: None,
        photos: 0,
        renommees: 0,
        polices: Vec::new(),
        gardee: None,
    }
}

fn recu_dans(p: &mut Passage, r: Recu) {
    p.photos = r.posees.len();
    p.renommees = r.renommees.len();
    p.polices = r.polices_absentes;
}

/// Le nom de cette machine, montré dans la liste des appareils.
fn nom_d_appareil() -> String {
    let brut = {
        #[cfg(target_os = "macos")]
        {
            std::process::Command::new("/usr/sbin/scutil")
                .args(["--get", "ComputerName"])
                .output()
                .ok()
                .filter(|o| o.status.success())
                .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        }
        #[cfg(not(target_os = "macos"))]
        {
            std::env::var("COMPUTERNAME").ok()
        }
    };
    let propre: String = brut
        .unwrap_or_default()
        .chars()
        .filter(|c| !c.is_control())
        .take(60)
        .collect();
    let propre = propre.trim();
    if !propre.is_empty() {
        return propre.to_string();
    }
    match plateforme() {
        "ios" => "iPhone",
        "windows" => "PC",
        _ => "Mac",
    }
    .to_string()
}

// ---- le travail ------------------------------------------------------------------------

/// Tout ce dont un geste a besoin, hors du fil de la fenêtre.
struct Poste<'a> {
    app: &'a AppHandle,
    client: Client<'a>,
    donnees: PathBuf,
    albums: PathBuf,
}

impl Poste<'_> {
    fn tenu(&self) -> tauri::State<'_, AppState> {
        self.app.state::<AppState>()
    }

    /// Lit, change et réécrit les réglages du compte connecté.
    fn regler<T>(&self, f: impl FnOnce(&mut Reglages) -> T) -> Rendu<T> {
        let compte = moteur::cle_du_compte(&self.client)?;
        let etat = self.tenu();
        let _tenu = etat
            .synchro
            .reglages
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let avant = Reglages::lire(&self.donnees);
        let mut r = avant.clone().pour(&compte);
        let rendu = f(&mut r);
        if r != avant {
            r.ecrire(&self.donnees)?;
        }
        Ok(rendu)
    }

    fn dossier(&self, id: &str) -> Rendu<PathBuf> {
        Ok(crate::resolve_album_dir(&self.albums, id)?)
    }

    fn accorde(&self) -> Rendu<()> {
        if self.regler(|r| r.accord())? {
            Ok(())
        } else {
            Err(Refus::simple("accord"))
        }
    }

    fn suivre<T>(&self, titre: &str, f: impl FnOnce(&Suivi) -> T) -> T {
        let etat = self.tenu();
        let dire = |p: Progres| {
            let _ = self.app.emit(
                "synchro:progres",
                Avance {
                    titre: titre.to_string(),
                    envoi: p.sens == Sens::Envoi,
                    photos: p.photos,
                    sur: p.sur,
                },
            );
        };
        etat.synchro.suivre(&etat.marque, &dire, f)
    }

    /// Un geste sur un album d'ici, du dossier au bilan.
    fn passer(
        &self,
        id: &str,
        geste: impl FnOnce(&Path, &Suivi) -> Result<(Issue, Option<bool>), Erreur>,
    ) -> Rendu<Passage> {
        let dir = self.dossier(id)?;
        // Sous le bac à sable, l'accès aux photos dure autant que le passage.
        let _acces = signet::ouvrir(&dir);
        let album =
            portable::lire_fichier(&dir.join("album.json")).map_err(|e| format!("{e:#}"))?;
        let mut p = vide(id, &dir, (&album.album_id, &album.title), "refus");
        let (issue, gardee) = match self.suivre(&album.title, |s| geste(&dir, s)) {
            Ok(r) => r,
            Err(e) => {
                p.refus = Some(e.into());
                return Ok(p);
            }
        };
        p.gardee = gardee;
        p.etat = match issue {
            Issue::AJour => "a_jour",
            Issue::Envoye { .. } => "envoye",
            Issue::Recu(r) => {
                noter_les_copies(&dir, &r);
                recu_dans(&mut p, r);
                "recu"
            }
            Issue::SupprimeAilleurs => "retire",
            Issue::AbsentDuServeur | Issue::JamaisEnvoye => "absent",
            Issue::Conflit(d) => {
                match self.deux_versions(&dir, &album, &d) {
                    Ok(v) => p.versions = Some(v),
                    // Sans les deux versions à montrer, pas de choix à faire.
                    Err(e) => {
                        p.refus = Some(e);
                        return Ok(p);
                    }
                }
                let etat = self.tenu();
                etat.synchro
                    .desaccords
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .insert(d.album_id.clone(), d);
                "deux_versions"
            }
        };
        Ok(p)
    }

    fn deux_versions(&self, dir: &Path, ici: &Album, d: &Desaccord) -> Rendu<DeuxVersions> {
        let v = self.client.album(&d.album_id, Some(d.serveur.version))?;
        let la = enveloppe::ouvrir(&v.envelope, &d.album_id)?;
        let date = dir
            .join("album.json")
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .map(|t| chrono::DateTime::<chrono::Local>::from(t).to_rfc3339());
        Ok(DeuxVersions {
            differentes: differentes(ici, &la),
            ici: cote(
                ici,
                Qui {
                    device_name: Some(nom_d_appareil()),
                    platform: None,
                    saved_at: date,
                },
            ),
            serveur: cote(&la, d.serveur.qui.clone()),
        })
    }

    /// Dit au serveur que ce compte vit, et retient la date qu'il rend. Un
    /// échec ne défait pas la synchro qui vient de réussir.
    fn noter_la_vie(&self) {
        if let Ok(Some(date)) = self.client.signaler_vie() {
            let _ = self.regler(|r| r.derniere = Some(date));
        }
    }
}

/// Sur l'iPhone, les photos reçues sont des copies de l'app : supprimer
/// l'album les emportera, et rien de ce que la personne a déposé à côté.
/// L'album est déjà en place : un raté laisse des photos, il n'annule rien.
#[cfg(target_os = "ios")]
fn noter_les_copies(dir: &Path, r: &Recu) {
    if r.posees.is_empty() {
        return;
    }
    let note = portable::racine_declaree(dir)
        .ok_or_else(|| "dossier de photos inconnu".to_string())
        .and_then(|photos| {
            booklibre_core::arrivage::ajouter_copies(&photos, &r.posees).map_err(|e| e.to_string())
        });
    if note.is_err() {
        booklibre_core::log::line("synchro : copies reçues non notées");
    }
}

#[cfg(not(target_os = "ios"))]
fn noter_les_copies(_: &Path, _: &Recu) {}

/// Ce build sait-il synchroniser ? Sans réseau. Faux dans une version publiée
/// tant que le serveur réel n'est pas ouvert, et sous Linux, qui n'a pas de
/// trousseau.
fn offerte() -> bool {
    SYNC_URL.is_some() && !cfg!(target_os = "linux")
}

/// Exécute un geste hors du fil de la fenêtre.
async fn au_travail<T: Send + 'static>(
    app: AppHandle,
    f: impl FnOnce(&Poste) -> Rendu<T> + Send + 'static,
) -> Rendu<T> {
    let (Some(url), Some(mode), true) = (SYNC_URL, SYNC_MODE, offerte()) else {
        return Err(Refus::simple("absente"));
    };
    let donnees = crate::donnees(&app)?;
    let albums = crate::albums_base(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        let reseau = Reseau::new(url);
        let coffre = Trousseau::new(mode);
        // L'accord ne vaut que pour le compte qui l'a donné : le client refuse
        // d'envoyer sous un autre.
        let r = Reglages::lire(&donnees);
        let accord = r.accord().then_some(r.compte);
        f(&Poste {
            app: &app,
            client: Client::new(&reseau, &coffre, mode).avec_accord(accord),
            donnees,
            albums,
        })
    })
    .await
    .map_err(|e| Refus::from(e.to_string()))?
}

/// Comme [`au_travail`], pour ce qui transfère : un à la fois, arrêtable, et
/// sur l'iPhone jamais pendant qu'un dossier de photos peut s'effacer.
async fn au_transfert<T: Send + 'static>(
    app: AppHandle,
    f: impl FnOnce(&Poste) -> Rendu<T> + Send + 'static,
) -> Rendu<T> {
    #[cfg(target_os = "ios")]
    let _composition = crate::arrivage::COMPOSITION.lock().await;
    #[cfg(target_os = "ios")]
    let garde = garde_du_wifi(&app).await?;
    let rendu = au_travail(app, move |p| {
        let etat = p.tenu();
        let _seul = etat.synchro.seul()?;
        etat.synchro.arret.store(false, Ordering::Relaxed);
        f(p)
    })
    .await;
    #[cfg(target_os = "ios")]
    if let Some(g) = garde {
        g.abort();
    }
    rendu
}

/// « Wi-Fi seulement » : refuse de commencer sans Wi-Fi, et arrête le passage
/// si l'iPhone le quitte en route.
#[cfg(target_os = "ios")]
async fn garde_du_wifi(app: &AppHandle) -> Rendu<Option<tauri::async_runtime::JoinHandle<()>>> {
    if !Reglages::lire(&crate::donnees(app)?).wifi_seulement {
        return Ok(None);
    }
    if !crate::arrivage::en_wifi(app).await? {
        return Err(Refus::simple("pas_en_wifi"));
    }
    let app = app.clone();
    Ok(Some(tauri::async_runtime::spawn(async move {
        loop {
            let _ = tauri::async_runtime::spawn_blocking(|| {
                std::thread::sleep(std::time::Duration::from_secs(3))
            })
            .await;
            if matches!(crate::arrivage::en_wifi(&app).await, Ok(false)) {
                booklibre_core::log::line("synchro : Wi-Fi quitté, passage arrêté");
                synchro_arreter(app.clone());
            }
        }
    })))
}

// ---- les commandes ---------------------------------------------------------------------

#[tauri::command]
pub fn synchro_offerte() -> bool {
    offerte()
}

/// Ce que la machine sait, sans réseau.
#[tauri::command]
pub async fn synchro_etat(app: AppHandle) -> Rendu<Etat> {
    au_travail(app, |p| {
        let session = p.client.session()?;
        let r = match &session {
            Some(_) => p.regler(|r| r.clone())?,
            None => Reglages::lire(&p.donnees).pour(""),
        };
        let albums = albums_ici(&p.albums)
            .into_iter()
            .map(|(dir, id, a)| AlbumIci {
                id,
                actif: r.albums.contains(&a.album_id),
                derniere: session
                    .as_ref()
                    .and_then(|_| moteur::derniere_synchro(&p.client, &dir).ok().flatten()),
                album_id: a.album_id,
                titre: a.title,
            })
            .collect();
        Ok(Etat {
            email: session.map(|s| s.email),
            accord: r.accord(),
            albums,
            wifi_seulement: r.wifi_seulement,
            essai: SYNC_MODE == Some(Mode::Sandbox),
        })
    })
    .await
}

/// Demande un code par e-mail ; rend le défi à présenter avec lui.
#[tauri::command]
pub async fn synchro_code(app: AppHandle, email: String, langue: String) -> Rendu<String> {
    au_travail(app, move |p| {
        Ok(p.client.demander_code(email.trim(), &langue)?)
    })
    .await
}

#[tauri::command]
pub async fn synchro_connecter(
    app: AppHandle,
    email: String,
    defi: String,
    code: String,
    langue: String,
) -> Rendu<()> {
    au_travail(app, move |p| {
        p.client.connecter(
            email.trim(),
            &defi,
            &code,
            &nom_d_appareil(),
            CONDITIONS,
            &langue,
        )?;
        booklibre_core::log::line("synchro : connecté");
        Ok(())
    })
    .await
}

/// Le compte vu du serveur : l'espace, les appareils, les albums absents d'ici.
#[tauri::command]
pub async fn synchro_compte(app: AppHandle) -> Rendu<Compte> {
    au_travail(app, |p| {
        let quota = p.client.quota()?;
        let appareils = p.client.appareils()?;
        let liste = p.client.albums()?;
        let ici: BTreeSet<String> = albums_ici(&p.albums)
            .into_iter()
            .map(|(_, _, a)| a.album_id)
            .collect();
        let derniere = p.regler(|r| r.derniere.clone())?;
        Ok(Compte {
            pris: quota.used_bytes,
            limite: quota.limit_bytes,
            appareils: appareils
                .into_iter()
                .map(|a| AppareilVu {
                    nom: a.device_name,
                    plateforme: a.platform,
                    dernier: a.last_used_at,
                    courant: a.current,
                })
                .collect(),
            gardes: liste.albums.iter().map(|t| t.album_id.clone()).collect(),
            ailleurs: liste
                .albums
                .into_iter()
                .filter(|t| !ici.contains(&t.album_id))
                .map(|t| AlbumDistant {
                    album_id: t.album_id,
                    titre: t.title,
                    appareil: t.qui.device_name,
                    date: t.qui.saved_at,
                })
                .collect(),
            efface_le: derniere.as_deref().and_then(effacement),
            derniere,
        })
    })
    .await
}

/// La personne a lu ce qui part, et l'accepte (Y55).
#[tauri::command]
pub async fn synchro_accorder(app: AppHandle) -> Rendu<()> {
    au_travail(app, |p| {
        p.regler(|r| r.conditions = Some(CONDITIONS.into()))
    })
    .await
}

/// Synchroniser cet album, ou ne plus le faire. Éteindre n'efface rien, ni ici
/// ni sur le serveur.
#[tauri::command]
pub async fn synchro_activer(app: AppHandle, id: String, actif: bool) -> Rendu<()> {
    au_travail(app, move |p| {
        if actif {
            p.accorde()?;
        }
        let dir = p.dossier(&id)?;
        let fichier = dir.join("album.json");
        let mut album = portable::lire_fichier(&fichier).map_err(|e| format!("{e:#}"))?;
        if album.album_id.is_empty() {
            // D'avant le schéma 7 : son identité se pose une fois.
            let etat = p.tenu();
            let _seul = etat.synchro.seul()?;
            let _rendue = Reservation(&etat.synchro);
            if booklibre_core::ouvert::ouvert_ailleurs(&dir).is_some()
                || !etat.synchro.reserver(&dir, &etat.marque)
            {
                return Err(Refus::simple("ouvert"));
            }
            album = portable::lire(&dir).map_err(|e| format!("{e:#}"))?;
            booklibre_core::build::write_album_json(&dir, &album).map_err(|e| format!("{e:#}"))?;
        }
        p.regler(|r| {
            if actif {
                r.albums.insert(album.album_id.clone());
            } else {
                r.albums.remove(&album.album_id);
            }
        })
    })
    .await
}

#[tauri::command]
pub async fn synchro_wifi(app: AppHandle, seulement: bool) -> Rendu<()> {
    au_travail(app, move |p| p.regler(|r| r.wifi_seulement = seulement)).await
}

/// Passe les albums un par un. Ce qui rate sur l'un est son refus à lui ; un mur
/// arrête la tournée, et ce qui est déjà fait reste au bilan.
fn tournee(
    albums: impl Iterator<Item = (PathBuf, String, Album)>,
    mut passer: impl FnMut(&str) -> Rendu<Passage>,
) -> Bilan {
    let mut bilan = Bilan::default();
    for (dir, id, a) in albums {
        let passage = passer(&id).unwrap_or_else(|e| Passage {
            refus: Some(e),
            ..vide(&id, &dir, (&a.album_id, &a.title), "refus")
        });
        bilan.arret = passage.refus.clone().filter(Refus::arrete_tout);
        if bilan.arret.is_some() {
            break;
        }
        bilan.passages.push(passage);
    }
    bilan
}

/// Met d'accord avec le serveur les albums choisis, un par un.
#[tauri::command]
pub async fn synchro_lancer(app: AppHandle) -> Rendu<Bilan> {
    au_transfert(app, |p| {
        p.accorde()?;
        let actifs = p.regler(|r| r.albums.clone())?;
        let choisis = albums_ici(&p.albums)
            .into_iter()
            .filter(|(_, _, a)| actifs.contains(&a.album_id));
        let bilan = tournee(choisis, |id| {
            p.passer(&id, |dir, s| {
                let issue = match p.client.synchroniser(dir, s)? {
                    // Coché sous ce compte (la liste se vide quand il change) :
                    // c'est le geste que le premier envoi attend.
                    Issue::JamaisEnvoye => p.client.renvoyer(dir, s)?,
                    i => i,
                };
                Ok((issue, None))
            })
        });
        if bilan.arret.is_none() {
            p.noter_la_vie();
        }
        Ok(bilan)
    })
    .await
}

/// Garder la version d'ici ou celle du serveur. L'autre est mise de côté.
#[tauri::command]
pub async fn synchro_choisir(app: AppHandle, id: String, ici: bool) -> Rendu<Passage> {
    au_transfert(app, move |p| {
        p.accorde()?;
        let dir = p.dossier(&id)?;
        let album =
            portable::lire_fichier(&dir.join("album.json")).map_err(|e| format!("{e:#}"))?;
        let etat = p.tenu();
        let d = etat
            .synchro
            .desaccords
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(&album.album_id)
            .cloned()
            .ok_or_else(|| Refus::simple("a_revoir"))?;
        let passage = p.passer(&id, |dir, s| {
            let c = if ici {
                p.client.garder_ici(dir, &d, s)?
            } else {
                p.client.garder_serveur(dir, &d, s)?
            };
            Ok((c.issue, Some(c.gardee_sur_serveur)))
        })?;
        // Un refus laisse le choix ouvert ; un nouveau désaccord est déjà noté.
        if !matches!(passage.etat, "refus" | "deux_versions") {
            etat.synchro
                .desaccords
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .remove(&album.album_id);
        }
        Ok(passage)
    })
    .await
}

/// Les photos que l'album ne reconnaît pas, et le dossier d'où elles partiraient.
#[derive(Debug, Clone, Serialize)]
pub struct PhotosAVoir {
    dossier: String,
    /// `src` → l'empreinte montrée, que [`synchro_confirmer`] attend en retour.
    photos: BTreeMap<String, String>,
}

#[tauri::command]
pub async fn synchro_photos(app: AppHandle, id: String) -> Rendu<PhotosAVoir> {
    au_travail(app, move |p| {
        let dir = p.dossier(&id)?;
        let _acces = signet::ouvrir(&dir);
        Ok(PhotosAVoir {
            photos: moteur::photos_a_confirmer(&dir)?,
            dossier: portable::lire(&dir).map_err(|e| format!("{e:#}"))?.root,
        })
    })
    .await
}

/// La photo telle qu'elle est dans ce dossier aujourd'hui, en petit : un nom
/// comme `IMG_0001.jpg` ne dit pas à qui elle est.
#[tauri::command]
pub async fn synchro_photo_vue(
    app: AppHandle,
    id: String,
    src: String,
) -> Rendu<tauri::ipc::Response> {
    au_travail(app, move |p| {
        let dir = p.dossier(&id)?;
        let _acces = signet::ouvrir(&dir);
        let photo = moteur::photo_a_confirmer(&dir, &src)?;
        let cache = booklibre_core::thumb::ThumbCache::new(&dir).map_err(|e| format!("{e:#}"))?;
        cache
            .get(&photo, booklibre_core::meta::read(&photo).orientation)
            .map_err(|e| format!("{e:#}"))?;
        let octets = std::fs::read(cache.path_for(&photo)).map_err(|e| e.to_string())?;
        Ok(tauri::ipc::Response::new(octets))
    })
    .await
}

/// La personne a vu ces photos et les reconnaît. Ne vaut que pour ces octets.
#[tauri::command]
pub async fn synchro_confirmer(
    app: AppHandle,
    id: String,
    vues: BTreeMap<String, String>,
) -> Rendu<()> {
    au_travail(app, move |p| {
        let dir = p.dossier(&id)?;
        let _acces = signet::ouvrir(&dir);
        Ok(moteur::confirmer_photos(&dir, &vues)?)
    })
    .await
}

/// Renvoie un album que le serveur n'a plus.
#[tauri::command]
pub async fn synchro_renvoyer(app: AppHandle, id: String) -> Rendu<Passage> {
    au_transfert(app, move |p| {
        p.accorde()?;
        p.passer(&id, |dir, s| p.client.renvoyer(dir, s).map(|i| (i, None)))
    })
    .await
}

/// Reçoit un album que cette machine n'a pas, avec ses photos.
#[tauri::command]
pub async fn synchro_recevoir(app: AppHandle, album_id: String) -> Rendu<Passage> {
    au_transfert(app, move |p| {
        p.accorde()?;
        let liste = p.client.albums()?;
        let tete: Tete = liste
            .albums
            .into_iter()
            .find(|t| t.album_id == album_id)
            .ok_or_else(|| Refus::simple("a_revoir"))?;
        if albums_ici(&p.albums)
            .iter()
            .any(|(_, _, a)| a.album_id == album_id)
        {
            return Err(Refus::simple("a_revoir"));
        }
        let nom = nom_de_dossier(&tete.title, &album_id);
        let dir = crate::dossier_libre(&p.albums, &nom);
        let photos = dossier_des_photos(p.app, &nom)?;
        let recu = p.suivre(&tete.title, |s| {
            p.client.recevoir(&album_id, &dir, &photos, s)
        });
        let recu = recu?;
        if let Err(e) = signet::poser(&dir, &photos) {
            booklibre_core::log::line(&format!("marque-page non posé{}", cause(&e)));
        }
        noter_les_copies(&dir, &recu);
        // L'album est là : un réglage qui ne s'écrit pas le laisse seulement
        // hors de la synchro, sa ligne le montre.
        if p.regler(|r| r.albums.insert(album_id.clone())).is_err() {
            booklibre_core::log::line("synchro : album reçu, réglage non écrit");
        }
        p.noter_la_vie();
        // L'album est là : ce qui raterait ici ne ferait pas de lui un échec.
        let titre = portable::lire_fichier(&dir.join("album.json")).map_or(tete.title, |a| a.title);
        let id = dir
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let mut passage = vide(&id, &dir, (&album_id, &titre), "recu");
        recu_dans(&mut passage, recu);
        Ok(passage)
    })
    .await
}

/// Où vont les originaux d'un album reçu : là où l'import les met déjà.
fn dossier_des_photos(app: &AppHandle, nom: &str) -> Result<PathBuf, String> {
    #[cfg(target_os = "ios")]
    {
        let _ = app;
        Ok(crate::arrivage::dossiers()?.0.join(nom))
    }
    #[cfg(not(target_os = "ios"))]
    Ok(crate::photos::dossier_propose(&crate::maison(app)?, nom))
}

/// Retire des albums du serveur : un, ou tous (Y55). Ceux de la machine ne
/// bougent pas, et ne repartiront que si la personne les rallume.
#[tauri::command]
pub async fn synchro_retirer(app: AppHandle, album_id: Option<String>) -> Rendu<usize> {
    au_transfert(app, move |p| {
        let Some(id) = album_id else {
            p.regler(|r| r.albums.clear())?;
            return Ok(p.client.tout_retirer()?);
        };
        p.regler(|r| r.albums.remove(&id))?;
        let Some(t) = p
            .client
            .albums()?
            .albums
            .into_iter()
            .find(|t| t.album_id == id)
        else {
            return Ok(0);
        };
        match p.client.supprimer_album(&id, t.version)? {
            Ecriture::Faite { .. } => Ok(1),
            // Un autre appareil vient de l'écrire : à revoir avant.
            _ => Err(Refus::simple("a_revoir")),
        }
    })
    .await
}

#[tauri::command]
pub fn synchro_arreter(app: AppHandle) {
    app.state::<AppState>()
        .synchro
        .arret
        .store(true, Ordering::Relaxed);
}

/// Se déconnecter ici, ou de tous les appareils. Faux : le serveur n'a pas pu
/// être prévenu, et la session s'y éteindra seule.
#[tauri::command]
pub async fn synchro_deconnecter(app: AppHandle, partout: bool) -> Rendu<bool> {
    synchro_arreter(app.clone());
    au_travail(app, move |p| {
        if partout {
            p.client.deconnecter_partout()?;
            return Ok(true);
        }
        Ok(p.client.deconnecter()?)
    })
    .await
}

/// Demande le code qui confirme la suppression du compte (Y24).
#[tauri::command]
pub async fn synchro_suppression_code(app: AppHandle, langue: String) -> Rendu<String> {
    au_travail(app, move |p| Ok(p.client.demander_suppression(&langue)?)).await
}

#[tauri::command]
pub async fn synchro_supprimer_compte(app: AppHandle, defi: String, code: String) -> Rendu<()> {
    synchro_arreter(app.clone());
    au_travail(app, move |p| {
        p.client.supprimer_compte(&defi, &code)?;
        // Un compte refait à la même adresse redemande l'accord.
        let _ = std::fs::remove_file(p.donnees.join(FICHIER));
        booklibre_core::log::line("synchro : compte supprimé");
        Ok(())
    })
    .await
}

/// La page qui dit ce que le serveur garde. Une adresse fixe, jamais une que
/// la fenêtre envoie.
#[tauri::command]
pub fn synchro_page(app: AppHandle, langue: String) -> Result<(), String> {
    crate::navigateur(&app, if langue == "fr" { PAGE_FR } else { PAGE_EN })
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "3f2a9c1e-7b64-4d0a-9e55-0c1d2e3f4a5b";

    fn dossier(nom: &str) -> PathBuf {
        let d =
            std::env::temp_dir().join(format!("booklibre-synchro-{nom}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// Le titre vient du serveur : quoi qu'il dise, un seul dossier, visible,
    /// et sous celui qu'on lui donne.
    #[test]
    fn un_titre_recu_ne_sort_pas_de_son_dossier() {
        for t in [
            "../../etc",
            "..",
            ".",
            "",
            "/abs",
            "C:\\Windows",
            "a/b",
            "~",
            ".cache",
            "\0",
            "CON",
            "nul.txt",
            "été : l’île",
            "\u{202e}gpj",
            "a\nb",
        ] {
            let n = nom_de_dossier(t, ID);
            let p = Path::new(&n);
            assert_eq!(p.components().count(), 1, "{t:?} → {n:?}");
            assert!(!n.starts_with(['.', ' ', '~']), "{t:?} → {n:?}");
            assert!(!n.contains(['/', '\\', ':', '\0', '\n']) && !n.contains(".."));
            assert!(n.ends_with("-3f2a9c1e"), "{n:?}");
        }
        assert_eq!(
            nom_de_dossier("Japon, juin 2019", ID),
            "Japon juin 2019-3f2a9c1e"
        );
        assert!(nom_de_dossier(&"é".repeat(500), ID).len() < 200);
    }

    /// Un autre compte ne reprend ni l'accord ni les albums du premier.
    #[test]
    fn un_autre_compte_repart_de_rien() {
        let d = dossier("comptes");
        let r = Reglages {
            compte: "a".into(),
            conditions: Some(CONDITIONS.into()),
            albums: [ID.to_string()].into(),
            derniere: Some("2026-12-24T10:00:00Z".into()),
            wifi_seulement: false,
        };
        r.ecrire(&d).unwrap();
        assert_eq!(Reglages::lire(&d).pour("a"), r);
        let b = Reglages::lire(&d).pour("b");
        assert!(!b.accord() && b.albums.is_empty() && b.derniere.is_none());
        assert!(!b.wifi_seulement, "le choix du réseau est à la machine");
        std::fs::write(d.join(FICHIER), "{cassé").unwrap();
        let c = Reglages::lire(&d);
        assert!(!c.accord() && c.wifi_seulement);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// L'accord vaut pour le texte lu : d'autres conditions le redemandent, et
    /// les albums choisis restent.
    #[test]
    fn d_autres_conditions_redemandent_l_accord() {
        let d = dossier("conditions");
        let mut r = Reglages {
            compte: "a".into(),
            conditions: Some(CONDITIONS.into()),
            albums: [ID.to_string()].into(),
            ..Reglages::default()
        };
        assert!(r.accord());
        r.conditions = Some("2026-01-01".into());
        r.ecrire(&d).unwrap();
        let lu = Reglages::lire(&d).pour("a");
        assert!(!lu.accord() && lu.albums.contains(ID));
        // Un oui sans version ne dit pas à quoi.
        std::fs::write(d.join(FICHIER), r#"{"compte":"a","accord":true}"#).unwrap();
        assert!(!Reglages::lire(&d).pour("a").accord());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn la_date_d_effacement_suit_la_derniere_synchro() {
        let d = effacement("2026-12-24T10:00:00Z").unwrap();
        assert!(d.starts_with("2027-06-22"), "{d}");
        assert_eq!(effacement("hier"), None);
    }

    /// Reçu ou ouvert, jamais les deux, quel que soit le nom du dossier.
    #[test]
    fn un_album_se_recoit_ou_s_ouvre() {
        let base = dossier("prises");
        let (d, autre) = (base.join("corse"), base.join("japon"));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::create_dir_all(&autre).unwrap();
        let detour = base.join("japon").join("..").join("corse");
        let (t, marque) = (Tenu::default(), Mutex::new(None));

        // En réception : ni ouverture ni écriture ; les autres albums vivent.
        assert!(t.reserver(&d, &marque) && t.reserver(&d, &marque));
        assert_eq!(t.ouvrir(&detour).err().as_deref(), Some(EN_RECEPTION));
        assert!(t.ouvrir(&autre).is_ok());
        drop(Reservation(&t));
        assert!(t.ouvrir(&d).is_ok());

        // En train de s'ouvrir, puis ouvert : rien ne s'y reçoit.
        let o = t.ouvrir(&detour).unwrap();
        assert!(!t.reserver(&d, &marque) && t.reserver(&autre, &marque));
        *marque.lock().unwrap() = Some(detour);
        drop(o);
        assert!(!t.reserver(&d, &marque));
        *marque.lock().unwrap() = None;
        assert!(t.reserver(&d, &marque));
        // Un dossier à naître se reconnaît sous ses deux noms.
        let neuf = t.ouvrir(&base.join("japon/../neuf")).unwrap();
        assert!(!t.reserver(&base.join("neuf"), &marque));
        drop(neuf);
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Le geste du client réserve pour de vrai, et rend l'album même s'il
    /// panique : sinon il ne s'ouvrirait ni ne se synchroniserait plus.
    #[test]
    fn un_passage_reserve_puis_rend_l_album() {
        let d = dossier("passage");
        let (t, marque) = (Tenu::default(), Mutex::new(Some(d.clone())));
        t.suivre(&marque, &|_| {}, |s| assert!(!(s.reserver)(&d), "ouvert"));
        *marque.lock().unwrap() = None;
        t.suivre(&marque, &|_| {}, |s| {
            assert!((s.reserver)(&d) && t.ouvrir(&d).is_err());
        });
        assert!(t.ouvrir(&d).is_ok());

        let casse = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _seul = t.seul().unwrap();
            t.suivre(&marque, &|_| {}, |s| {
                assert!((s.reserver)(&d));
                panic!("exprès");
            })
        }));
        assert!(casse.is_err() && t.ouvrir(&d).is_ok() && t.seul().is_ok());
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Tout ce qui lit un album pour l'éditeur, ou l'écrit, se déclare avant :
    /// une réception ne passe ni dessous ni entre les deux.
    #[test]
    fn ce_qui_ouvre_ou_ecrit_un_album_se_declare() {
        let source = include_str!("lib.rs").replace("\r\n", "\n");
        let source = source.split("\nmod tests {").next().unwrap();
        let gestes = [
            "load_album(",
            "lire_fichier(",
            "write_album_json(",
            "enregistrer(",
            "recomposition::recomposer(",
            "booklibre_core::build_album(",
        ];
        let mut vus = 0;
        for f in source.split("\n}\n") {
            // L'aide que `save_album` et `ecrire_album` appellent, et la lecture.
            if f.contains("\nfn enregistrer(") || f.contains("\nfn load_album(") {
                continue;
            }
            let Some(geste) = gestes.iter().filter_map(|g| f.find(g)).min() else {
                continue;
            };
            vus += 1;
            let prise = f.find(".ouvrir(&").filter(|_| f.contains("synchro"));
            assert!(prise.is_some_and(|p| p < geste), "sans prise :{f}");
            // Tenue jusqu'au bout, réouverture comprise.
            assert!(!f.contains("drop("), "prise rendue trop tôt :{f}");
            assert!(f.contains("let _prise =") || f.contains("let _ouverture ="));
        }
        assert!(vus >= 7, "{vus} gestes reconnus");
    }

    /// Un album illisible, ouvert ou disparu ne cache pas ce que les autres ont
    /// fait ; un mur arrête, sans rien perdre non plus.
    #[test]
    fn un_album_en_echec_ne_perd_pas_le_bilan() {
        let albums = || {
            ["un", "deux", "trois"].map(|n| {
                let a = Album {
                    album_id: n.into(),
                    title: n.into(),
                    ..serde_json::from_value(serde_json::json!({
                        "version": 8, "title": "", "trim_mm": {"w": 210.0, "h": 210.0},
                        "bleed_mm": 3.0, "spreads": []
                    }))
                    .unwrap()
                };
                (PathBuf::from(n), n.to_string(), a)
            })
        };
        let faire = |code: &'static str| {
            tournee(albums().into_iter(), |id| match id {
                "deux" => Err(Refus::simple(code)),
                _ => Ok(vide(id, Path::new(id), (id, id), "envoye")),
            })
        };
        let b = faire("local");
        let etats: Vec<_> = b.passages.iter().map(|p| (p.id.as_str(), p.etat)).collect();
        assert_eq!(
            etats,
            [("un", "envoye"), ("deux", "refus"), ("trois", "envoye")]
        );
        assert_eq!(b.passages[1].refus.as_ref().unwrap().code, "local");
        assert!(b.passages[1].titre == "deux" && b.arret.is_none());
        let b = faire("hors_ligne");
        assert_eq!((b.passages.len(), b.arret.unwrap().code), (1, "hors_ligne"));
    }

    /// Un mur arrête la tournée ; un album refusé laisse passer le suivant.
    #[test]
    fn ce_qui_arrete_la_tournee() {
        for e in [
            Erreur::HorsLigne("x".into()),
            Erreur::Deconnecte,
            Erreur::Interrompu,
            Erreur::TropDeDemandes,
            Erreur::CompteChange,
            Erreur::AccordManquant,
        ] {
            assert!(Refus::from(e).arrete_tout());
        }
        for e in [
            Erreur::OuvertAilleurs,
            Erreur::PhotosIntrouvables(vec!["a.jpg".into()]),
            Erreur::AlbumAncien,
            Erreur::DisquePlein,
            Erreur::QuotaPlein {
                disponibles: 0,
                demandes: 1,
            },
        ] {
            assert!(!Refus::from(e).arrete_tout());
        }
        let r = Refus::from(Erreur::PhotosRefusees(vec![("a.jpg".into(), "x".into())]));
        assert_eq!(
            (r.code, r.n, r.texte.as_deref()),
            ("photos_refusees", Some(1), Some("a.jpg"))
        );
    }
}
