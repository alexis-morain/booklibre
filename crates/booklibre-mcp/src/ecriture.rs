//! Le chemin unique de toute écriture (décision 8), et l'historique.
//!
//! Avant : l'album n'est pas ouvert dans l'app (`ouvert`), il est migré si
//! besoin. Pendant : l'écriture de l'app quand elle n'élague pas
//! (`enregistrer(…, elaguer = false)`) : la face du livre réparée, puis
//! `album.json` écrit à côté et renommé.
//!
//! **L'historique** vit dans `.booklibre-mcp/` : `index.json` (deux piles,
//! annuler et refaire, de vingt entrées au plus) et un instantané d'`album.json`
//! par entrée (`s-<id>.json`). Chaque écriture empile l'état d'avant, avec
//! l'outil qui l'a faite, et **vide la pile de refaire** ; `undo` dépile, pose
//! l'état courant sur la pile de refaire ; `redo` fait l'inverse. L'app ignore
//! ce dossier.

use crate::erreur::Erreur;
use booklibre_core::model::Album;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};

/// Le dossier de l'historique, dans le dossier de l'album.
pub const HISTORIQUE: &str = ".booklibre-mcp";
/// Combien d'instantanés chaque pile garde.
pub const GARDER: usize = 20;
const INDEX: &str = "index.json";

/// Un instantané : l'album tel qu'il était, l'outil qui l'a changé.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Entree {
    pub id: u64,
    /// RFC 3339, heure locale.
    pub at: String,
    pub tool: String,
    pub summary: String,
    /// Le fichier d'instantané, dans `.booklibre-mcp/`.
    pub file: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Index {
    #[serde(default)]
    pub next: u64,
    /// De la plus ancienne à la plus récente : le dernier est celui qu'`undo`
    /// remet.
    #[serde(default)]
    pub undo: Vec<Entree>,
    #[serde(default)]
    pub redo: Vec<Entree>,
}

fn dossier(dir: &Path) -> PathBuf {
    dir.join(HISTORIQUE)
}

fn es(e: impl std::fmt::Display, f: &Path) -> Erreur {
    Erreur::new("io_error", format!("{}: {e}", f.display()))
}

/// Le refus d'un album ouvert dans l'app, en clair.
pub fn verifier_libre(dir: &Path) -> Result<(), Erreur> {
    match booklibre_core::ouvert::ouvert_ailleurs(dir) {
        None => Ok(()),
        Some(m) => Err(Erreur::new(
            "album_open_in_app",
            format!(
                "album open in Booklibre (process {}): close it there (File → Close album), \
                 or work on a copy. Reading is still allowed.",
                m.pid
            ),
        )),
    }
}

/// L'album tel que le disque le porte. Un schéma plus récent que ce build
/// se refuse : le relire lui ferait perdre ce que ce build ne connaît pas.
pub fn lire(dir: &Path) -> Result<Album, Erreur> {
    let f = dir.join("album.json");
    let texte = std::fs::read_to_string(&f).map_err(|e| es(e, &f))?;
    let brut: serde_json::Value = serde_json::from_str(&texte)
        .map_err(|e| Erreur::new("album_unreadable", format!("album.json unreadable: {e}")))?;
    if let Some(v) = brut.get("version").and_then(|v| v.as_u64()) {
        if v > booklibre_core::model::SCHEMA as u64 {
            return Err(Erreur::new(
                "schema_too_new",
                format!(
                    "album.json is schema {v}, this server reads up to {}: update booklibre-mcp",
                    booklibre_core::model::SCHEMA
                ),
            ));
        }
    }
    serde_json::from_value(brut)
        .map_err(|e| Erreur::new("album_unreadable", format!("album.json unreadable: {e}")))
}

// ---------------------------------------------------------------------------
// Le verrou : une écriture à la fois par album
// ---------------------------------------------------------------------------

/// Combien de temps une écriture attend son tour avant de dire que l'album est
/// pris.
const ATTENTE_MAX: Duration = Duration::from_secs(120);
const VERROU: &str = "lock";

/// Les albums dont une écriture est en cours dans ce processus.
static PRIS: Mutex<Option<HashSet<PathBuf>>> = Mutex::new(None);
static LIBERE: Condvar = Condvar::new();

/// Le tour d'écrire dans un album : tenu de la lecture de l'album jusqu'après
/// l'écriture de l'index, relâché à la chute. Deux verrous : un par chemin
/// canonique entre les appels d'un même processus, un verrou de fichier
/// (`.booklibre-mcp/lock`) entre processus.
pub struct Verrou {
    chemin: PathBuf,
    _fichier: std::fs::File,
}

impl Drop for Verrou {
    fn drop(&mut self) {
        if let Ok(mut g) = PRIS.lock() {
            if let Some(p) = g.as_mut() {
                p.remove(&self.chemin);
            }
        }
        LIBERE.notify_all();
    }
}

fn album_pris(dir: &Path) -> Erreur {
    Erreur::new(
        "album_busy",
        format!(
            "another write on {} has been running for over {} s: try again.",
            dir.display(),
            ATTENTE_MAX.as_secs()
        ),
    )
}

/// Attend son tour sur l'album. Un appel qui tient déjà le verrou ne le
/// redemande pas : on passe son [`Verrou`] aux fonctions qui l'exigent.
pub fn verrouiller(dir: &Path) -> Result<Verrou, Erreur> {
    let chemin = dir.canonicalize().unwrap_or_else(|_| dir.to_path_buf());
    let fichier = ouvrir_verrou(dir)?;
    let fin = Instant::now() + ATTENTE_MAX;
    {
        let mut g = PRIS.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            let pris = g.get_or_insert_with(HashSet::new);
            if pris.insert(chemin.clone()) {
                break;
            }
            let reste = fin.saturating_duration_since(Instant::now());
            if reste.is_zero() {
                return Err(album_pris(dir));
            }
            g = LIBERE
                .wait_timeout(g, reste)
                .unwrap_or_else(|e| e.into_inner())
                .0;
        }
    }
    // À partir d'ici le chemin est à nous : toute sortie le rend.
    let v = Verrou {
        chemin,
        _fichier: fichier,
    };
    loop {
        match v._fichier.try_lock() {
            Ok(()) => return Ok(v),
            Err(std::fs::TryLockError::WouldBlock) => {
                if Instant::now() >= fin {
                    return Err(album_pris(dir));
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            Err(std::fs::TryLockError::Error(e)) => return Err(es(e, &dossier(dir).join(VERROU))),
        }
    }
}

fn ouvrir_verrou(dir: &Path) -> Result<std::fs::File, Erreur> {
    let d = dossier(dir);
    std::fs::create_dir_all(&d).map_err(|e| es(e, &d))?;
    let f = d.join(VERROU);
    std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(&f)
        .map_err(|e| es(e, &f))
}

/// L'album prêt à être retouché, en mémoire.
pub struct Prepare {
    pub album: Album,
    /// Le schéma sous lequel le disque l'a écrit, quand il est plus ancien :
    /// la migration n'est écrite que par une écriture qui réussit.
    pub migre_de: Option<u32>,
}

/// Tout ce qui précède une écriture, sauf l'instantané : libre, migré **en
/// mémoire** (rien n'est écrit tant que le geste n'a pas réussi).
pub fn preparer(dir: &Path) -> Result<Prepare, Erreur> {
    verifier_libre(dir)?;
    let album = lire(dir)?;
    match booklibre_core::build::migrate_album_in_memory(dir).map_err(Erreur::moteur)? {
        Some((a, m)) => Ok(Prepare {
            album: a,
            migre_de: Some(m.depuis),
        }),
        None => Ok(Prepare {
            album,
            migre_de: None,
        }),
    }
}

/// Pour ce qui lit l'album sur le disque (l'export, la recomposition) : la
/// migration est écrite, et dite.
pub fn migrer_sur_disque(dir: &Path) -> Result<Option<u32>, Erreur> {
    verifier_libre(dir)?;
    Ok(booklibre_core::build::migrate_album_folder(dir)
        .map_err(Erreur::moteur)?
        .map(|m| m.depuis))
}

/// L'écriture de l'app sans élagage : la face réparée, l'album écrit.
pub fn enregistrer(dir: &Path, album: &Album) -> Result<(), Erreur> {
    if let Err(e) = booklibre_core::font::reparer_la_face(dir, album.police.as_ref()) {
        eprintln!("réparation de la police : {e}");
    }
    booklibre_core::build::write_album_json(dir, album)
        .map(|_| ())
        .map_err(Erreur::moteur)
}

// ---------------------------------------------------------------------------
// L'index
// ---------------------------------------------------------------------------

/// Les instantanés de la première version du serveur (`avant-<horodatage>.json`,
/// sans index) entrent dans la pile d'annulation, pour qu'un album touché avant
/// ne perde pas son historique.
fn heriter_de_la_v1(dir: &Path) -> Index {
    let mut index = Index::default();
    let Ok(lecture) = std::fs::read_dir(dossier(dir)) else {
        return index;
    };
    let mut anciens: Vec<String> = lecture
        .flatten()
        .filter_map(|e| e.file_name().to_str().map(str::to_string))
        .filter(|n| n.starts_with("avant-") && n.ends_with(".json"))
        .collect();
    anciens.sort();
    for n in anciens {
        index.next += 1;
        index.undo.push(Entree {
            id: index.next,
            at: String::new(),
            tool: "earlier version".into(),
            summary: "snapshot from an earlier version of the server".into(),
            file: n,
        });
    }
    index
}

pub fn charger(dir: &Path) -> Index {
    let f = dossier(dir).join(INDEX);
    match std::fs::read_to_string(&f) {
        Ok(t) => serde_json::from_str(&t).unwrap_or_default(),
        Err(_) => heriter_de_la_v1(dir),
    }
}

fn sauver(dir: &Path, index: &Index) -> Result<(), Erreur> {
    let d = dossier(dir);
    std::fs::create_dir_all(&d).map_err(|e| es(e, &d))?;
    let f = d.join(INDEX);
    // Un nom neuf à chaque écriture : même sans verrou, deux écritures ne
    // partagent jamais leur fichier provisoire.
    static N: AtomicU64 = AtomicU64::new(0);
    let tmp = d.join(format!(
        "{INDEX}.{}.{}.tmp",
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::write(
        &tmp,
        serde_json::to_string_pretty(index).unwrap_or_default(),
    )
    .map_err(|e| es(e, &tmp))?;
    std::fs::rename(&tmp, &f).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        es(e, &f)
    })
}

fn maintenant() -> String {
    booklibre_core::chrono::Local::now().to_rfc3339()
}

/// Copie l'`album.json` courant dans un instantané neuf.
fn copier_courant(
    dir: &Path,
    index: &mut Index,
    tool: &str,
    summary: &str,
) -> Result<Entree, Erreur> {
    let d = dossier(dir);
    std::fs::create_dir_all(&d).map_err(|e| es(e, &d))?;
    index.next += 1;
    let id = index.next;
    let file = format!("s-{id:06}.json");
    std::fs::copy(dir.join("album.json"), d.join(&file)).map_err(|e| es(e, &d.join(&file)))?;
    Ok(Entree {
        id,
        at: maintenant(),
        tool: tool.to_string(),
        summary: summary.chars().take(160).collect(),
        file,
    })
}

fn retirer_fichier(dir: &Path, e: &Entree) {
    let _ = std::fs::remove_file(dossier(dir).join(&e.file));
}

/// Pose l'état courant d'`album.json` sur la pile d'annulation, avant une
/// écriture. La pile de refaire est vidée : une écriture neuve est une autre
/// histoire. Rend l'identifiant de l'instantané.
pub fn instantane(dir: &Path, tool: &str, summary: &str) -> Result<u64, Erreur> {
    let mut index = charger(dir);
    let e = copier_courant(dir, &mut index, tool, summary)?;
    let id = e.id;
    index.undo.push(e);
    for r in index.redo.drain(..) {
        retirer_fichier(dir, &r);
    }
    while index.undo.len() > GARDER {
        let vieux = index.undo.remove(0);
        retirer_fichier(dir, &vieux);
    }
    sauver(dir, &index)?;
    Ok(id)
}

/// Un instantané qui n'a rien changé s'en va : l'état d'avant vaut celui
/// d'après, et il ne décrit aucun pas.
pub fn retirer_instantane(dir: &Path, id: u64) {
    let mut index = charger(dir);
    if let Some(i) = index.undo.iter().position(|e| e.id == id) {
        let e = index.undo.remove(i);
        retirer_fichier(dir, &e);
        let _ = sauver(dir, &index);
    }
}

/// Ce qu'une retouche rend.
pub struct Retouche<T> {
    pub resultat: T,
    pub change: bool,
    pub id: Option<u64>,
    /// Le schéma d'avant, quand cette écriture a migré l'album.
    pub migre_de: Option<u32>,
}

/// Une retouche : l'album préparé en mémoire, changé par `geste`, puis écrit
/// après son instantané, le tout sous le verrou de l'album. Un geste qui
/// échoue ou qui ne change rien n'écrit rien, migration comprise.
pub fn retoucher<T>(
    dir: &Path,
    tool: &str,
    summary: &str,
    geste: impl FnOnce(&mut Album) -> Result<T, Erreur>,
) -> Result<Retouche<T>, Erreur> {
    let _verrou = verrouiller(dir)?;
    let Prepare {
        album: avant,
        migre_de,
    } = preparer(dir)?;
    let mut album = avant.clone();
    let resultat = geste(&mut album)?;
    let change = serde_json::to_value(&album).ok() != serde_json::to_value(&avant).ok();
    let mut id = None;
    if change {
        id = Some(instantane(dir, tool, summary)?);
        if let Err(e) = enregistrer(dir, &album) {
            if let Some(i) = id {
                retirer_instantane(dir, i);
            }
            return Err(e);
        }
    }
    Ok(Retouche {
        resultat,
        change,
        id,
        migre_de: if change { migre_de } else { None },
    })
}

// ---------------------------------------------------------------------------
// annuler, refaire
// ---------------------------------------------------------------------------

fn lire_instantane(dir: &Path, e: &Entree) -> Result<Album, Erreur> {
    let f = dossier(dir).join(&e.file);
    let texte = std::fs::read_to_string(&f).map_err(|x| es(x, &f))?;
    serde_json::from_str(&texte)
        .map_err(|x| Erreur::new("album_unreadable", format!("{}: {x}", f.display())))
}

/// Remet le dernier état d'avant ; l'état courant devient ce que `redo` rend.
pub fn annuler(dir: &Path) -> Result<Entree, Erreur> {
    let _verrou = verrouiller(dir)?;
    verifier_libre(dir)?;
    let mut index = charger(dir);
    let Some(derniere) = index.undo.last().cloned() else {
        return Err(Erreur::new(
            "nothing_to_undo",
            "nothing to undo: this album has no history yet (history lists it).",
        ));
    };
    let album = lire_instantane(dir, &derniere)?;
    let pour_refaire = copier_courant(dir, &mut index, &derniere.tool, &derniere.summary)?;
    enregistrer(dir, &album)?;
    index.undo.pop();
    retirer_fichier(dir, &derniere);
    index.redo.push(pour_refaire);
    while index.redo.len() > GARDER {
        let vieux = index.redo.remove(0);
        retirer_fichier(dir, &vieux);
    }
    sauver(dir, &index)?;
    Ok(derniere)
}

/// Remet l'état que le dernier `undo` avait quitté.
pub fn refaire(dir: &Path) -> Result<Entree, Erreur> {
    let _verrou = verrouiller(dir)?;
    verifier_libre(dir)?;
    let mut index = charger(dir);
    let Some(derniere) = index.redo.last().cloned() else {
        return Err(Erreur::new(
            "nothing_to_redo",
            "nothing to redo: redo only follows an undo, and any new edit empties it.",
        ));
    };
    let album = lire_instantane(dir, &derniere)?;
    let pour_annuler = copier_courant(dir, &mut index, &derniere.tool, &derniere.summary)?;
    enregistrer(dir, &album)?;
    index.redo.pop();
    retirer_fichier(dir, &derniere);
    index.undo.push(pour_annuler);
    while index.undo.len() > GARDER {
        let vieux = index.undo.remove(0);
        retirer_fichier(dir, &vieux);
    }
    sauver(dir, &index)?;
    Ok(derniere)
}
