//! L'album portable (schéma 7, S-s1) : `album.json` dit **quelles** photos,
//! jamais **où** elles sont.
//!
//! Trois fichiers, trois rôles :
//!
//! - `album.json` porte l'identité : `album_id` (UUID v4) et la table
//!   [`Album::photos`], `src` relatif → SHA-256 de l'original. C'est le seul
//!   des trois qui voyage (copie, synchronisation) ;
//! - `lieu.json`, à côté, dit où sont les photos **sur cette machine** :
//!   `{ "version": 1, "album_id", "racine" }`. Local, jamais synchronisé,
//!   comme `root.bookmark` qu'il côtoie ;
//! - `empreintes.json`, à côté aussi, est un cache jetable : `(src, taille,
//!   mtime)` → SHA-256, pour ne pas relire 300 photos à chaque ouverture.
//!
//! **[`lire`] est la seule porte par laquelle un album s'ouvre**, et la seule
//! qui pose [`Album::root`] : en mémoire, par [`resoudre`]. Tout lecteur qui
//! joint un `src` à `album.root` (le PDF, le prévol, l'audit, la CLI, le
//! serveur MCP, l'app) passe par elle.
//!
//! La résolution, dans cet ordre (Y5) : la racine de `lieu.json`, ou le `root`
//! d'un fichier d'avant le 7, ou un dossier que l'appelant sait (le
//! marque-page du bac à sable) — retenus dès qu'une photo citée y est par son
//! nom ; puis le dossier de l'album et ses trois parents — retenus seulement
//! si une photo y est **par son empreinte**. Sinon rien : les photos sont
//! manquantes, et l'app offre de rechoisir le dossier, vérifié par
//! empreinte ([`juger_dossier_choisi`]).
//!
//! Une photo trouvée par son nom dont l'empreinte a changé (retouchée hors de
//! Booklibre) **devient une photo nouvelle** : sa nouvelle empreinte remplace
//! l'ancienne, et la résolution le dit. Une empreinte vide ou mal formée se
//! recalcule et se dit aussi. Jamais un refus (Y6).

use crate::model::Album;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

/// Le fichier local de l'emplacement des photos, à côté d'`album.json`.
pub const LIEU: &str = "lieu.json";
/// Le cache des empreintes, à côté d'`album.json`. Jetable.
pub const EMPREINTES: &str = "empreintes.json";
/// Les photos dont l'empreinte a été posée ou remplacée sans que personne l'ait
/// dit ([`Changees`]). À côté d'`album.json`, il ne voyage pas.
pub const CHANGEES: &str = "photos-changees.json";
/// Combien de parents du dossier de l'album la résolution essaie.
pub const PARENTS: usize = 3;
/// Combien de photos présentes par leur nom un dossier sondé hache au plus
/// avant d'être déclaré étranger.
const SONDE: usize = 8;

/// Combien de photos attendues un dossier sondé doit montrer par leur nom,
/// parmi les premières, pour mériter qu'on le regarde : un dossier étranger
/// coûte alors seize `stat`, quel que soit le nombre de photos de l'album.
const PREMIERES: usize = 16;

/// Combien de sous-dossiers d'un même niveau la recherche voisine regarde au
/// plus. Un album posé dans un dossier qui en compte des milliers (le dossier
/// temporaire, un disque de sauvegarde) ne doit pas coûter une seconde à
/// chaque lecture : au-delà, « Retrouver le dossier… » est le chemin.
const ENFANTS_MAX: usize = 256;

/// Un UUID v4 neuf, en minuscules : l'identité d'un album.
pub fn nouvel_id() -> String {
    let mut b = [0u8; 16];
    if getrandom::fill(&mut b).is_err() {
        // Sans aléa du système (jamais vu), une identité tirée de l'horloge et
        // du processus reste unique sur cette machine : mieux qu'un album sans
        // identité, que la synchronisation ne saurait pas nommer.
        let t = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or_default();
        b.copy_from_slice(&(t ^ (u128::from(std::process::id()) << 64)).to_be_bytes());
    }
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    let h: String = b.iter().map(|x| format!("{x:02x}")).collect();
    format!(
        "{}-{}-{}-{}-{}",
        &h[0..8],
        &h[8..12],
        &h[12..16],
        &h[16..20],
        &h[20..32]
    )
}

/// Une empreinte bien formée : 64 chiffres hexadécimaux minuscules.
pub fn empreinte_valide(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// `lieu.json` : où sont les photos de cet album sur cette machine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lieu {
    pub version: u32,
    pub album_id: String,
    pub racine: String,
}

/// `lieu.json` lu, ou rien (absent, illisible, d'une version inconnue).
pub fn lire_lieu(dir: &Path) -> Option<Lieu> {
    let mut l: Lieu = serde_json::from_str(&fs::read_to_string(dir.join(LIEU)).ok()?).ok()?;
    // Sur l'iPhone, le conteneur a pu changer d'adresse depuis l'écriture.
    l.racine = crate::maison::chemin_actuel(Path::new(&l.racine))
        .to_string_lossy()
        .into_owned();
    (l.version == 1 && !l.racine.is_empty()).then_some(l)
}

/// Écrit `lieu.json` s'il dit autre chose, atomiquement. La racine est rendue
/// absolue : relative, elle dépendrait du dossier courant du processus qui la
/// relit.
pub fn ecrire_lieu(dir: &Path, album_id: &str, racine: &Path) -> Result<()> {
    let racine = std::path::absolute(racine).unwrap_or_else(|_| racine.to_path_buf());
    let lieu = Lieu {
        version: 1,
        album_id: album_id.to_string(),
        racine: racine.to_string_lossy().into_owned(),
    };
    if lire_lieu(dir).as_ref() == Some(&lieu) {
        return Ok(());
    }
    ecrire_atomique(dir, LIEU, &(serde_json::to_string_pretty(&lieu)? + "\n"))
}

/// Ce que [`resoudre`] et la migration ont changé à la table des empreintes.
///
/// `lieu.json` peut désigner n'importe quel dossier, et une racine déclarée se
/// retient sur le seul nom des photos : `IMG_0001.jpg` y prend l'empreinte de ce
/// qui s'y trouve, et l'enregistrement suivant la grave. L'album, lui, n'en
/// souffre pas ; la synchro, si, qui enverrait les photos d'un autre dossier.
/// Elle lit donc ici ce qui a changé, et attend qu'on le lui confirme.
///
/// Rien ici n'est à croire sur parole pour ouvrir la porte : une confirmation
/// porte l'empreinte du fichier, qu'un dossier reçu d'ailleurs ne peut pas
/// deviner.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Changees {
    version: u32,
    /// `src` → l'empreinte d'avant le premier changement, vide s'il n'y en
    /// avait pas.
    #[serde(default)]
    avant: BTreeMap<String, String>,
    /// `src` → l'empreinte que la personne a reconnue.
    #[serde(default)]
    confirmees: BTreeMap<String, String>,
}

/// Un nom de photo tel que la synchro l'écrit, d'un système à l'autre.
fn nom_commun(src: &str) -> String {
    if cfg!(windows) {
        src.replace('\\', "/")
    } else {
        src.to_string()
    }
}

impl Changees {
    /// Vide si le fichier n'existe pas. Présent et illisible, c'est une erreur :
    /// l'appelant ne sait alors plus rien, et ne laisse rien partir.
    pub fn lire(dir: &Path) -> Result<Changees> {
        let texte = match fs::read_to_string(dir.join(CHANGEES)) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(e).context(CHANGEES),
        };
        let c: Changees = serde_json::from_str(&texte).context(CHANGEES)?;
        anyhow::ensure!(c.version == 1, "{CHANGEES} : version inconnue");
        Ok(c)
    }

    fn ecrire(mut self, dir: &Path) -> Result<()> {
        self.version = 1;
        ecrire_atomique(
            dir,
            CHANGEES,
            &(serde_json::to_string_pretty(&self)? + "\n"),
        )
    }

    /// La photo `src`, d'empreinte `sha`, est-elle celle que l'album connaît ?
    /// `ecrite` est ce qu'`album.json` en dit, et ne vaut que si rien n'a changé :
    /// sinon c'est l'empreinte d'avant qui compte.
    pub fn reconnait(&self, src: &str, ecrite: Option<&String>, sha: &str) -> bool {
        self.confirmees.get(src).is_some_and(|s| s == sha)
            || self.avant.get(src).or(ecrite).is_some_and(|s| s == sha)
    }
}

/// Retient ce qui vient de changer. L'empreinte la plus ancienne reste. Un
/// fichier illisible reste tel quel : il arrête déjà tout envoi.
pub(crate) fn noter_changees<'a>(
    dir: &Path,
    changees: impl Iterator<Item = (&'a String, Option<String>)>,
) {
    let Ok(avant) = Changees::lire(dir) else {
        return;
    };
    let mut c = avant.clone();
    for (src, sha) in changees {
        c.avant
            .entry(nom_commun(src))
            .or_insert_with(|| sha.unwrap_or_default());
    }
    if c != avant {
        if let Err(e) = c.ecrire(dir) {
            crate::log::line(&echec(CHANGEES, &e));
        }
    }
}

/// La personne a vu ces photos (`src` → empreinte) et dit que ce sont bien
/// celles de l'album. Ne vaut que pour ces octets-là.
pub(crate) fn confirmer_changees(
    dir: &Path,
    album: &Album,
    vues: &BTreeMap<String, String>,
) -> Result<()> {
    let mut c = Changees::lire(dir).unwrap_or_else(|_| Changees {
        // On ne sait plus ce qui avait changé : tout ce qui n'est pas confirmé
        // reste à confirmer.
        avant: album
            .photos
            .keys()
            .map(|s| (nom_commun(s), String::new()))
            .collect(),
        ..Changees::default()
    });
    for (src, sha) in vues {
        c.confirmees.insert(nom_commun(src), sha.clone());
    }
    c.ecrire(dir)
}

/// Ces photos viennent du serveur, ou il les a déjà : plus rien à demander.
pub(crate) fn oublier_changees(dir: &Path, photos: &BTreeMap<String, String>) {
    let Ok(avant) = Changees::lire(dir) else {
        return;
    };
    let mut c = avant.clone();
    for src in photos.keys() {
        c.avant.remove(&nom_commun(src));
    }
    if c != avant {
        if let Err(e) = c.ecrire(dir) {
            crate::log::line(&echec(CHANGEES, &e));
        }
    }
}

/// Une écriture ratée, pour le journal : l'erreur porte le chemin, et le dossier
/// d'un album a souvent son titre.
fn echec(fichier: &str, e: &anyhow::Error) -> String {
    format!(
        "{fichier} : écriture ratée{}",
        crate::sync::cause(&format!("{e:#}"))
    )
}

/// Un fichier temporaire **propre à cet appel** (processus, compteur), puis le
/// renommage : deux lecteurs qui résolvent le même album en même temps (deux
/// serveurs MCP, l'app et la CLI) réécrivent `lieu.json` ou le cache sans se
/// voler leur fichier temporaire. Le dernier renommage gagne, et tous deux
/// écrivent la même chose.
pub(crate) fn ecrire_atomique(dir: &Path, nom: &str, contenu: impl AsRef<[u8]>) -> Result<()> {
    static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let cible = dir.join(nom);
    let tmp = dir.join(format!("{nom}.{}-{n}.tmp", std::process::id()));
    let r = fs::write(&tmp, contenu)
        .with_context(|| format!("écriture de {}", tmp.display()))
        .and_then(|()| {
            fs::rename(&tmp, &cible).with_context(|| format!("renommage vers {}", cible.display()))
        });
    if r.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    r
}

/// Les photos qu'on voit dans l'album : cases, couverture, quatrième.
fn photos_montrees(album: &Album) -> BTreeSet<String> {
    let mut s = BTreeSet::new();
    for sl in album.spreads.iter().flat_map(|sp| &sp.slots) {
        s.insert(sl.src.clone());
    }
    if let Some(c) = &album.cover {
        if let Some(p) = &c.photo {
            s.insert(p.src.clone());
        }
        if let Some(q) = &c.back_photo {
            s.insert(q.photo.src.clone());
        }
    }
    s.remove("");
    s
}

/// Toutes les photos que l'album cite : celles qu'il montre, ses réglages, et
/// ce que `curation.json` nomme (la réserve, les vainqueurs).
pub fn photos_citees(dir: &Path, album: &Album) -> BTreeSet<String> {
    let mut s = photos_montrees(album);
    s.extend(album.reglages.keys().cloned());
    let curation: Vec<crate::model::Discard> = fs::read_to_string(dir.join("curation.json"))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    for d in curation {
        s.insert(d.src);
        s.extend(d.kept);
    }
    s.remove("");
    s
}

/// Le cache `empreintes.json`, propre à la machine : chemin absolu du fichier
/// → (taille, date, SHA-256). Jetable, jamais lu comme une vérité.
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Cache {
    version: u32,
    empreintes: BTreeMap<String, Entree>,
    #[serde(skip)]
    change: bool,
    /// Combien de fichiers ce cache a dû hacher depuis sa lecture.
    #[serde(skip)]
    pub relues: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Entree {
    octets: u64,
    mtime_ns: u64,
    sha256: String,
}

impl Cache {
    /// Le cache du dossier de l'album, vide s'il est absent ou illisible :
    /// il est jetable.
    pub fn lire(dir: &Path) -> Cache {
        fs::read_to_string(dir.join(EMPREINTES))
            .ok()
            .and_then(|t| serde_json::from_str::<Cache>(&t).ok())
            .filter(|c| c.version == 1)
            .unwrap_or(Cache {
                version: 1,
                ..Default::default()
            })
    }

    /// Réécrit le cache s'il a changé. Un échec ne coûte que du temps.
    pub fn ecrire(&mut self, dir: &Path) {
        if !self.change {
            return;
        }
        self.version = 1;
        if let Ok(t) = serde_json::to_string(self) {
            if ecrire_atomique(dir, EMPREINTES, &t).is_ok() {
                self.change = false;
            }
        }
    }

    /// L'empreinte du fichier `chemin` : celle du cache si la taille et la
    /// date n'ont pas bougé, sinon relue. `None` pour
    /// un fichier absent ou illisible.
    pub fn empreinte(&mut self, chemin: &Path) -> Option<String> {
        let m = fs::metadata(chemin).ok().filter(fs::Metadata::is_file)?;
        let octets = m.len();
        let mtime_ns = m
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| u64::try_from(d.as_nanos()).unwrap_or(u64::MAX))
            .unwrap_or(0);
        // Par chemin, pas par `src` : un même `src` se lit dans plusieurs
        // dossiers pendant une recherche, et sonder un voisin aux mêmes noms
        // chasserait l'entrée de la vraie photo, qu'on hacherait à nouveau.
        let cle = chemin.to_string_lossy().into_owned();
        if let Some(e) = self.empreintes.get(&cle) {
            if e.octets == octets && e.mtime_ns == mtime_ns && empreinte_valide(&e.sha256) {
                return Some(e.sha256.clone());
            }
        }
        let sha256 = crate::export::sha256_du_fichier(chemin).ok()?;
        self.relues += 1;
        self.empreintes.insert(
            cle,
            Entree {
                octets,
                mtime_ns,
                sha256: sha256.clone(),
            },
        );
        self.change = true;
        Some(sha256)
    }
}

/// Ce qu'un dossier dit des photos qu'on y attend.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Jugement {
    /// Présentes par leur nom.
    pub presentes: usize,
    /// Présentes **et** à l'empreinte attendue.
    pub trouvees: usize,
    /// Absentes (ou refusées par le confinement).
    pub manquantes: Vec<String>,
    /// Présentes, mais l'empreinte a changé : retouchées hors de Booklibre,
    /// ce sont désormais d'autres photos.
    pub modifiees: Vec<String>,
    /// Présentes sans empreinte attendue (vide ou mal formée) : calculée.
    pub recalculees: Vec<String>,
    /// L'empreinte lue de chaque photo présente.
    pub lues: BTreeMap<String, String>,
}

/// Juge `racine` pour les photos `attendues` (`src` → empreinte connue, ou
/// rien). `limite` arrête le compte à la première photo trouvée par son
/// empreinte quand on ne cherche qu'à savoir si le dossier est le bon.
fn juger(
    attendues: &BTreeMap<String, Option<String>>,
    racine: &Path,
    cache: &mut Cache,
    jusqu_a_une: bool,
) -> Jugement {
    let r = crate::confinement::Racine::new(racine);
    let mut j = Jugement::default();
    // Un dossier sondé qui ne montre aucune des premières photos par son nom
    // n'est pas regardé plus loin.
    if jusqu_a_une
        && !attendues
            .keys()
            .take(PREMIERES)
            .any(|src| r.chemin(src).is_ok_and(|p| p.is_file()))
    {
        j.manquantes = attendues.keys().cloned().collect();
        return j;
    }
    for (src, attendue) in attendues {
        let Some(chemin) = r.chemin(src).ok().filter(|p| p.is_file()) else {
            j.manquantes.push(src.clone());
            continue;
        };
        j.presentes += 1;
        // Un dossier sondé qui n'est pas le bon peut porter les mêmes noms
        // (`IMG_0001.jpg`) : on n'y hache que les premiers, pas tout.
        if jusqu_a_une && j.presentes > SONDE {
            break;
        }
        let Some(lue) = cache.empreinte(&chemin) else {
            j.manquantes.push(src.clone());
            j.presentes -= 1;
            continue;
        };
        match attendue {
            Some(a) if *a == lue => j.trouvees += 1,
            Some(_) => j.modifiees.push(src.clone()),
            None => j.recalculees.push(src.clone()),
        }
        j.lues.insert(src.clone(), lue);
        if jusqu_a_une && j.trouvees > 0 {
            break;
        }
    }
    j
}

fn attendues(dir: &Path, album: &Album) -> BTreeMap<String, Option<String>> {
    photos_citees(dir, album)
        .into_iter()
        .map(|src| {
            let a = album
                .photos
                .get(&src)
                .filter(|s| empreinte_valide(s))
                .cloned();
            (src, a)
        })
        .collect()
}

/// D'où vient la racine retenue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    /// `lieu.json`.
    Lieu,
    /// Le `root` d'un fichier d'avant le schéma 7.
    Ancien,
    /// Un dossier que l'appelant sait (le marque-page du bac à sable).
    Indique,
    /// Le dossier de l'album, ou l'un de ses parents.
    Voisin,
    /// Rien ne porte les photos.
    Aucune,
}

/// Ce que la résolution a trouvé, et ce qu'elle doit dire.
#[derive(Debug, Clone)]
pub struct Resolution {
    /// La racine retenue, ou `None` si aucune ne porte les photos.
    pub racine: Option<PathBuf>,
    pub source: Source,
    /// Les photos citées absentes de la racine retenue (toutes, sans racine).
    pub manquantes: Vec<String>,
    /// Retouchées hors de Booklibre : leur empreinte a été remplacée.
    pub modifiees: Vec<String>,
    /// Sans empreinte lisible dans le fichier : calculée.
    pub recalculees: Vec<String>,
}

impl Resolution {
    /// Les phrases que la résolution laisse au journal.
    pub fn avertissements(&self) -> Vec<String> {
        let mut v = Vec::new();
        if self.racine.is_none() && !self.manquantes.is_empty() {
            v.push(format!(
                "dossier de photos introuvable : {} photo(s) manquante(s)",
                self.manquantes.len()
            ));
        } else if !self.manquantes.is_empty() {
            v.push(format!(
                "{} photo(s) manquante(s) dans le dossier de l'album",
                self.manquantes.len()
            ));
        }
        // Des nombres : `src` porte aussi les sous-dossiers.
        if !self.modifiees.is_empty() {
            v.push(format!(
                "{} photo(s) changée(s) sur le disque depuis leur entrée dans l'album : ce sont \
                 désormais d'autres photos, leur empreinte est remplacée",
                self.modifiees.len()
            ));
        }
        if !self.recalculees.is_empty() {
            v.push(format!(
                "{} empreinte(s) absente(s) ou illisible(s) dans album.json : recalculée(s)",
                self.recalculees.len()
            ));
        }
        v
    }
}

/// Les dossiers où chercher les photos d'un album dont `lieu.json` ne dit
/// plus rien : le dossier de l'album, puis ses [`PARENTS`] parents, et à
/// chaque niveau ses sous-dossiers directs (cachés exceptés, triés) — un album
/// déplacé avec son dossier de photos voisin (`projet/album`,
/// `projet/photos`) se retrouve là. Chacun n'est retenu que par empreinte.
fn voisines(dir: &Path) -> Vec<PathBuf> {
    let base = std::path::absolute(dir).unwrap_or_else(|_| dir.to_path_buf());
    let mut out: Vec<PathBuf> = Vec::new();
    let mut d: Option<&Path> = Some(&base);
    for _ in 0..=PARENTS {
        let Some(x) = d else { break };
        if !out.iter().any(|p| p == x) {
            out.push(x.to_path_buf());
        }
        let mut enfants: Vec<PathBuf> = fs::read_dir(x)
            .into_iter()
            .flatten()
            .filter_map(std::result::Result::ok)
            .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
            .filter(|e| !e.file_name().to_string_lossy().starts_with('.'))
            .map(|e| e.path())
            .collect();
        enfants.sort();
        enfants.truncate(ENFANTS_MAX);
        for e in enfants {
            if !out.contains(&e) {
                out.push(e);
            }
        }
        d = x.parent();
    }
    out
}

/// Trouve le dossier des photos de l'album de `dir` (voir le module), pose
/// [`Album::root`] et met la table des empreintes à jour **en mémoire**.
/// `indiques` sont des dossiers que l'appelant sait (le marque-page). Réécrit
/// `lieu.json` dès qu'une racine est retenue, et le cache s'il a appris.
pub fn resoudre(dir: &Path, album: &mut Album, indiques: &[PathBuf]) -> Resolution {
    let mut cache = Cache::lire(dir);
    let att = attendues(dir, album);
    let lieu = lire_lieu(dir).filter(|l| album.album_id.is_empty() || l.album_id == album.album_id);

    // Les racines que cette machine a déclarées : retenues sur le nom.
    let mut declarees: Vec<(PathBuf, Source)> = Vec::new();
    if let Some(l) = &lieu {
        declarees.push((PathBuf::from(&l.racine), Source::Lieu));
    }
    if !album.root.is_empty() {
        declarees.push((PathBuf::from(&album.root), Source::Ancien));
    }
    declarees.extend(indiques.iter().map(|p| (p.clone(), Source::Indique)));
    let voisines = voisines(dir);

    let mut retenue: Option<(PathBuf, Source, Jugement)> = None;
    if att.is_empty() {
        // Rien à chercher : la racine déclarée si elle existe, sinon aucune.
        if let Some((p, s)) = declarees.iter().find(|(p, _)| p.is_dir()) {
            retenue = Some((p.clone(), *s, Jugement::default()));
        }
    } else {
        for (p, s) in &declarees {
            if !p.is_dir() {
                continue;
            }
            let j = juger(&att, p, &mut cache, false);
            if j.presentes > 0 {
                retenue = Some((p.clone(), *s, j));
                break;
            }
        }
        if retenue.is_none() {
            for p in &voisines {
                if juger(&att, p, &mut cache, true).trouvees > 0 {
                    let j = juger(&att, p, &mut cache, false);
                    retenue = Some((p.clone(), Source::Voisin, j));
                    break;
                }
            }
        }
    }

    let res = match retenue {
        Some((racine, source, j)) => {
            // Sans empreinte et hors des pages, une photo de la réserve n'a rien
            // perdu : la poser sur une page, c'est l'ajouter.
            let montrees = photos_montrees(album);
            noter_changees(
                dir,
                j.modifiees
                    .iter()
                    .chain(&j.recalculees)
                    .filter(|s| montrees.contains(*s) || album.photos.contains_key(*s))
                    .map(|s| (s, att.get(s).cloned().flatten())),
            );
            for (src, sha) in &j.lues {
                album.photos.insert(src.clone(), sha.clone());
            }
            album.root = racine.to_string_lossy().into_owned();
            if !album.album_id.is_empty() {
                if let Err(e) = ecrire_lieu(dir, &album.album_id, &racine) {
                    crate::log::line(&echec(LIEU, &e));
                }
            }
            Resolution {
                racine: Some(racine),
                source,
                manquantes: j.manquantes,
                modifiees: j.modifiees,
                recalculees: j.recalculees,
            }
        }
        None => {
            // Pour l'écran : le dossier qu'on attendait, même absent.
            if album.root.is_empty() {
                if let Some(l) = &lieu {
                    album.root = l.racine.clone();
                }
            }
            Resolution {
                racine: None,
                source: Source::Aucune,
                manquantes: att.keys().cloned().collect(),
                modifiees: Vec::new(),
                recalculees: Vec::new(),
            }
        }
    };
    cache.ecrire(dir);
    for a in res.avertissements() {
        crate::log::line(&a);
    }
    res
}

/// Si le dossier que la personne vient de choisir porte les photos de
/// l'album : **par empreinte**, pas par nom. Le refus est un code que
/// l'interface traduit, `refus-revoir:manquantes:<n>:<total>` (les photos
/// posées qu'on n'y trouve pas par leur empreinte), et il tombe quand aucune
/// n'y est.
pub fn juger_dossier_choisi(dir: &Path, album: &Album, choisi: &Path) -> Result<(), String> {
    let mut cache = Cache::lire(dir);
    let posees: BTreeSet<String> = album
        .spreads
        .iter()
        .flat_map(|s| s.slots.iter().map(|sl| sl.src.clone()))
        .filter(|s| !s.is_empty())
        .collect();
    let att: BTreeMap<String, Option<String>> = attendues(dir, album)
        .into_iter()
        .filter(|(s, _)| posees.contains(s))
        .collect();
    let j = juger(&att, choisi, &mut cache, false);
    cache.ecrire(dir);
    // Une photo sans empreinte connue compte présente par son nom : il n'y a
    // rien d'autre à comparer (Y6, l'empreinte est facultative à la lecture).
    let bonnes = j.trouvees + j.recalculees.len();
    if att.is_empty() || bonnes > 0 {
        Ok(())
    } else {
        Err(format!(
            "refus-revoir:manquantes:{}:{}",
            att.len() - bonnes,
            att.len()
        ))
    }
}

/// La racine que cette machine a déclarée pour l'album de `dir`, sans rien
/// hacher : celle de `lieu.json`, sinon le `root` d'un `album.json` d'avant
/// le schéma 7. Pour qui cherche un album par son dossier de photos (le
/// serveur MCP), pas pour lire des photos : [`resoudre`] le fait.
pub fn racine_declaree(dir: &Path) -> Option<PathBuf> {
    if let Some(l) = lire_lieu(dir) {
        return Some(PathBuf::from(l.racine));
    }
    let v: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(dir.join("album.json")).ok()?).ok()?;
    let r = v.get("root")?.as_str()?;
    (!r.is_empty()).then(|| crate::maison::chemin_actuel(Path::new(r)))
}

/// Pose [`Album::root`] d'un album **reçu en valeur** (de la fenêtre, du pont)
/// et non lu sur le disque : `root` ne voyage pas, il ne sort jamais du
/// moteur. La racine est celle que l'ouverture a résolue et écrite dans
/// `lieu.json` ; un `root` déjà posé est gardé.
///
/// L'identité aussi : un album reçu sans `album_id` (une fenêtre d'une version
/// qui ne le connaît pas, un objet reconstruit) reprend celle du disque, sans
/// quoi la prochaine écriture en tirerait une neuve et l'album changerait
/// d'identité sans que personne l'ait demandé.
pub fn poser_racine_locale(dir: &Path, album: &mut Album) {
    if album.root.is_empty() {
        if let Some(r) = racine_declaree(dir) {
            album.root = r.to_string_lossy().into_owned();
        }
    }
    if album.album_id.is_empty() {
        let sur_disque = fs::read_to_string(dir.join("album.json"))
            .ok()
            .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
            .and_then(|v| v.get("album_id")?.as_str().map(str::to_string))
            .filter(|s| !s.is_empty());
        if let Some(id) = sur_disque.or_else(|| lire_lieu(dir).map(|l| l.album_id)) {
            album.album_id = id;
        }
    }
}

/// Lit `album.json` de `dir` et le résout : **la** porte d'un album. Refuse
/// un schéma plus récent ([`crate::build::SchemaTropRecent`]) avant de rien
/// désérialiser. Ne migre pas, n'écrit pas `album.json` : un fichier d'avant
/// le 7 se lit avec son `root`.
pub fn lire(dir: &Path) -> Result<Album> {
    Ok(lire_resolu(dir, &[])?.0)
}

/// [`lire`], avec des dossiers indiqués et la résolution rendue.
pub fn lire_resolu(dir: &Path, indiques: &[PathBuf]) -> Result<(Album, Resolution)> {
    let mut album = lire_fichier(&dir.join("album.json"))?;
    let r = resoudre(dir, &mut album, indiques);
    Ok((album, r))
}

/// Un fichier d'album, version lue d'abord, sans résolution : pour un
/// fichier qui n'est pas l'`album.json` d'un dossier (une proposition, la
/// référence de `--reprise`). Son `root` est vide ; [`resoudre`] le pose.
pub fn lire_fichier(json: &Path) -> Result<Album> {
    let brut: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(json).with_context(|| format!("lecture de {}", json.display()))?,
    )
    .context("album.json illisible")?;
    crate::build::refuser_schema_futur(&brut)?;
    serde_json::from_value(brut).context("album.json illisible")
}

/// L'album prêt à écrire : identité posée, table des empreintes complète pour
/// ce qui se lit, réduite à ce qui est cité. Appelé par
/// [`crate::build::write_album_json`] et par rien d'autre.
///
/// La racine est `album.root` si l'appelant la sait, sinon celle de
/// `lieu.json`. Une photo citée sans empreinte et introuvable reste hors de
/// la table, et le journal le dit : refuser d'enregistrer le travail de
/// quelqu'un parce qu'une photo manque serait pire.
///
/// **`lieu.json` s'écrit avant `album.json`, et son échec arrête tout** : un
/// `album.json` écrit sans `root` alors que la racine n'a pas été recopiée
/// perdrait l'emplacement des photos (Y3).
pub fn preparer_ecriture(dir: &Path, album: &Album) -> Result<Album> {
    let mut a = album.clone();
    completer(dir, &mut a);
    noter_ce_que_l_ecriture_efface(dir, &a);
    if !a.root.is_empty() {
        ecrire_lieu(dir, &a.album_id, Path::new(&a.root))
            .context("lieu.json : la racine des photos n'a pas pu être écrite")?;
    }
    Ok(a)
}

/// Ce que l'album du disque savait d'une photo, et que cette écriture remplace ou
/// oublie : [`Changees`] le retient. Une photo retirée garde ainsi son empreinte
/// si elle revient (annuler, choisir une proposition), et ne se redemande que si
/// son fichier a changé. Toute écriture passe par là, celle de l'app, du serveur
/// MCP et des migrations. Une photo que l'album ne montrait ni ne connaissait
/// vient d'y être mise. `curation.json` ne se lit pas : une recomposition l'écrit
/// avant l'album, il parle déjà du neuf.
fn noter_ce_que_l_ecriture_efface(dir: &Path, neuf: &Album) {
    let Ok(avant) = lire_fichier(&dir.join("album.json")) else {
        return;
    };
    let mut sues = photos_montrees(&avant);
    sues.extend(avant.photos.keys().cloned());
    noter_changees(
        dir,
        sues.iter()
            .map(|src| (src, avant.photos.get(src)))
            // Montrée sans empreinte, elle n'a jamais été reconnue : la retirer
            // n'y change rien.
            .filter(|(src, sha)| sha.is_none() || neuf.photos.get(*src) != *sha)
            .map(|(src, sha)| (src, sha.cloned())),
    );
}

/// Pose l'identité et complète la table des empreintes de `a`, en mémoire :
/// les photos citées sans empreinte la reçoivent (lue sous `a.root`, sinon
/// sous la racine de `lieu.json`), celles qui ne sont plus citées sortent.
/// Rend le nombre d'empreintes calculées. N'écrit que le cache.
pub fn completer(dir: &Path, a: &mut Album) -> usize {
    let sans_id = a.album_id.is_empty();
    if sans_id {
        a.album_id = nouvel_id();
    }
    let lieu = lire_lieu(dir).filter(|l| sans_id || l.album_id == a.album_id);
    let racine = if !a.root.is_empty() {
        Some(PathBuf::from(&a.root))
    } else {
        lieu.as_ref().map(|l| PathBuf::from(&l.racine))
    };
    let citees = photos_citees(dir, a);
    a.photos
        .retain(|src, sha| citees.contains(src) && empreinte_valide(sha));
    let manque: Vec<&String> = citees
        .iter()
        .filter(|s| !a.photos.contains_key(*s))
        .collect();
    if manque.is_empty() {
        return 0;
    }
    let mut cache = Cache::lire(dir);
    let r = racine.as_deref().map(crate::confinement::Racine::new);
    let (mut lues, mut perdues) = (0usize, 0usize);
    for src in manque {
        let sha = r
            .as_ref()
            .and_then(|r| r.chemin(src).ok())
            .and_then(|p| cache.empreinte(&p));
        match sha {
            Some(s) => {
                a.photos.insert(src.clone(), s);
                lues += 1;
            }
            None => perdues += 1,
        }
    }
    cache.ecrire(dir);
    if perdues > 0 {
        crate::log::line(&format!(
            "{perdues} photo(s) citée(s) sans empreinte : introuvable(s), écrite(s) sans"
        ));
    }
    lues
}

#[cfg(test)]
pub(crate) mod tests;
