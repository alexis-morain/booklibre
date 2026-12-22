//! Le chemin unique de toute écriture (décision 8), et l'historique.
//!
//! **L'album ouvert dans l'app** ne s'écrit pas ici : le geste part par le pont
//! (`app`), et l'historique est celui de l'app. Ce qui suit vaut pour l'album
//! fermé.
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

use crate::app;
use crate::erreur::Erreur;
use crate::libelles::Libelle;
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

/// Le refus d'écrire le fichier d'un album ouvert dans l'app : ce qui passe
/// par le pont l'a déjà quitté, ceci est le filet (l'app vient de l'ouvrir
/// entre deux lectures du marqueur, ou une app d'avant le pont).
pub fn verifier_libre(dir: &Path) -> Result<(), Erreur> {
    match app::etat(dir) {
        app::Etat::Ferme => Ok(()),
        app::Etat::SansPont(pid) => Err(app::refus_sans_pont(pid)),
        app::Etat::Pont(_) => Err(Erreur::new(
            "album_open_in_app",
            "this album is open in Booklibre: this step cannot run while it is open (or the album \
             was opened just now: try again, edits go through the app).",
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
    let mut album = album_de_valeur(brut)?;
    // La racine des photos sur cette machine (schéma 7) : la même résolution
    // que l'app et la CLI, `booklibre_core::portable`.
    booklibre_core::portable::resoudre(dir, &mut album, &[]);
    Ok(album)
}

/// Un album lu en JSON, du disque ou de l'app, sous la même règle de schéma.
pub fn album_de_valeur(brut: serde_json::Value) -> Result<Album, Erreur> {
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
            Ok(()) => {
                nettoyer_les_restes(dir);
                return Ok(v);
            }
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

/// Combien de temps un fichier provisoire ou un instantané sans entrée peut
/// traîner avant d'être pris pour le reste d'un arrêt.
const AGE_DES_RESTES: Duration = Duration::from_secs(300);

/// Ce qu'un processus tué a laissé dans `.booklibre-mcp/` : des `index.json.*.tmp`
/// jamais renommés, et des instantanés que l'index ne nomme pas (copiés avant
/// l'index, ou que l'effacement n'a pas eu le temps de retirer). Appelé verrou
/// pris : plus personne n'est en train d'écrire, l'âge n'est qu'une précaution.
fn nettoyer_les_restes(dir: &Path) {
    let d = dossier(dir);
    let Ok(lecture) = std::fs::read_dir(&d) else {
        return;
    };
    let index = charger(dir);
    let connus: HashSet<&str> = index
        .undo
        .iter()
        .chain(&index.redo)
        .map(|e| e.file.as_str())
        .collect();
    for e in lecture.flatten() {
        let nom = e.file_name().to_string_lossy().to_string();
        let reste = (nom.starts_with(INDEX) && nom.ends_with(".tmp"))
            || (nom.starts_with("s-") && nom.ends_with(".json") && !connus.contains(nom.as_str()));
        if !reste {
            continue;
        }
        let vieux = e
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok())
            .is_some_and(|age| age > AGE_DES_RESTES);
        if vieux {
            let _ = std::fs::remove_file(e.path());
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
pub fn preparer(dir: &Path, exiger_libre: bool) -> Result<Prepare, Erreur> {
    if exiger_libre {
        verifier_libre(dir)?;
    }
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
///
/// L'album ouvert dans l'app : elle l'écrit d'abord, tel qu'elle le montre
/// (elle l'a migré en l'ouvrant).
pub fn migrer_sur_disque(dir: &Path) -> Result<Option<u32>, Erreur> {
    if let app::Etat::Pont(l) = app::etat(dir) {
        l.enregistrer()?;
        return Ok(None);
    }
    verifier_libre(dir)?;
    Ok(booklibre_core::build::migrate_album_folder(dir)
        .map_err(Erreur::moteur)?
        .map(|m| m.depuis))
}

/// Remet des octets d'`album.json` par un fichier provisoire renommé : jamais
/// un album à moitié écrit.
pub fn remettre(dir: &Path, octets: &[u8]) -> Result<(), Erreur> {
    let tmp = dir.join(format!("album.json.{}.restore.tmp", std::process::id()));
    std::fs::write(&tmp, octets).map_err(|e| es(e, &tmp))?;
    std::fs::rename(&tmp, dir.join("album.json")).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        es(e, &dir.join("album.json"))
    })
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

/// Copie l'`album.json` courant dans un instantané neuf. `id` : l'identifiant
/// d'une entrée qui change de pile (undo, redo) et le garde ; absent, une entrée
/// neuve prend le suivant.
fn copier_courant(
    dir: &Path,
    index: &mut Index,
    tool: &str,
    summary: &str,
    id: Option<u64>,
) -> Result<Entree, Erreur> {
    let d = dossier(dir);
    std::fs::create_dir_all(&d).map_err(|e| es(e, &d))?;
    let id = id.unwrap_or_else(|| {
        index.next += 1;
        index.next
    });
    // L'entrée d'origine garde son fichier jusqu'à ce que l'index ait bougé :
    // le neuf prend un nom libre.
    let mut file = format!("s-{id:06}.json");
    let mut n = 0;
    while d.join(&file).exists() {
        n += 1;
        file = format!("s-{id:06}-{n}.json");
    }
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
/// histoire. Rend l'identifiant de l'instantané. **Les fichiers que l'index ne
/// nomme plus ne sont effacés qu'après l'index** : un arrêt entre les deux
/// laisse des restes, jamais une entrée sans fichier.
pub fn instantane(dir: &Path, tool: &str, summary: &str) -> Result<u64, Erreur> {
    let mut index = charger(dir);
    let e = copier_courant(dir, &mut index, tool, summary, None)?;
    let id = e.id;
    index.undo.push(e);
    let mut a_effacer: Vec<Entree> = index.redo.drain(..).collect();
    while index.undo.len() > GARDER {
        a_effacer.push(index.undo.remove(0));
    }
    sauver(dir, &index)?;
    for e in &a_effacer {
        retirer_fichier(dir, e);
    }
    Ok(id)
}

/// Un instantané qui n'a rien changé s'en va : l'état d'avant vaut celui
/// d'après, et il ne décrit aucun pas.
pub fn retirer_instantane(dir: &Path, id: u64) {
    let mut index = charger(dir);
    if let Some(i) = index.undo.iter().position(|e| e.id == id) {
        let e = index.undo.remove(i);
        if sauver(dir, &index).is_ok() {
            retirer_fichier(dir, &e);
        }
    }
}

/// Ce qu'une retouche rend.
pub struct Retouche<T> {
    pub resultat: T,
    pub change: bool,
    pub id: Option<u64>,
    /// Le schéma d'avant, quand cette écriture a migré l'album.
    pub migre_de: Option<u32>,
    /// L'album avant le geste et après lui, en mémoire : de quoi dire ce qui
    /// change, ou le dessiner, sans l'écrire.
    pub avant: Album,
    pub apres: Album,
    /// Le geste est passé par l'app qui tient l'album ouvert : c'est elle qui
    /// l'a écrit, et son historique qui le garde.
    pub app: bool,
}

/// Combien de fois un geste se refait quand la personne retouche l'album dans
/// l'app entre la lecture et la pose.
const ESSAIS_PAR_L_APP: usize = 8;

/// Le geste par l'app : lire l'album qu'elle montre, l'y appliquer, le lui
/// rendre s'il part encore de la même révision, sinon recommencer.
fn retoucher_par_l_app<T>(
    lien: &app::Lien,
    tool: &str,
    summary: &str,
    libelle: &Libelle,
    a_blanc: bool,
    geste: &mut impl FnMut(&mut Album) -> Result<T, Erreur>,
) -> Result<Retouche<T>, Erreur> {
    for _ in 0..ESSAIS_PAR_L_APP {
        let (revision, avant) = lien.lire()?;
        let mut album = avant.clone();
        let resultat = geste(&mut album)?;
        let change = serde_json::to_value(&album).ok() != serde_json::to_value(&avant).ok();
        if change && !a_blanc {
            match lien.poser(revision, &album, tool, summary, libelle)? {
                app::Pose::Appliquee => {}
                app::Pose::Conflit => continue,
            }
        }
        return Ok(Retouche {
            resultat,
            change,
            id: None,
            migre_de: None,
            avant,
            apres: album,
            app: true,
        });
    }
    Err(Erreur::new(
        "album_busy",
        "the album kept changing in Booklibre while this edit was being applied: try again.",
    ))
}

/// Une retouche : l'album préparé en mémoire, changé par `geste`, puis écrit
/// après son instantané, le tout sous le verrou de l'album. Un geste qui
/// échoue ou qui ne change rien n'écrit rien, migration comprise.
///
/// `a_blanc` : le geste s'applique en mémoire et rien d'autre ne se passe, ni
/// verrou, ni instantané, ni écriture. L'album ouvert dans l'app se lit comme
/// toujours, il se laisse donc essayer.
///
/// L'album ouvert dans l'app passe par elle (`retoucher_par_l_app`) ; à blanc,
/// il se lit chez elle, et sur le disque si elle ne répond pas.
pub fn retoucher<T>(
    dir: &Path,
    tool: &str,
    summary: &str,
    libelle: &Libelle,
    a_blanc: bool,
    mut geste: impl FnMut(&mut Album) -> Result<T, Erreur>,
) -> Result<Retouche<T>, Erreur> {
    match app::etat(dir) {
        app::Etat::Pont(lien) => {
            let r = retoucher_par_l_app(&lien, tool, summary, libelle, a_blanc, &mut geste);
            let muette = matches!(&r, Err(e) if e.code == "app_not_responding");
            if !a_blanc || !muette {
                return r;
            }
        }
        app::Etat::SansPont(pid) if !a_blanc => return Err(app::refus_sans_pont(pid)),
        _ => {}
    }
    let _verrou = if a_blanc {
        None
    } else {
        Some(verrouiller(dir)?)
    };
    let Prepare {
        album: avant,
        migre_de,
    } = preparer(dir, !a_blanc)?;
    let mut album = avant.clone();
    let resultat = geste(&mut album)?;
    let change = serde_json::to_value(&album).ok() != serde_json::to_value(&avant).ok();
    let mut id = None;
    if change && !a_blanc {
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
        avant,
        apres: album,
        app: false,
    })
}

// ---------------------------------------------------------------------------
// annuler, refaire
// ---------------------------------------------------------------------------

/// Une entrée que l'index nomme et dont l'instantané a disparu : sautée, dite.
#[derive(Debug, Clone, Serialize)]
pub struct Ecartee {
    pub id: u64,
    pub tool: String,
    pub summary: String,
    pub reason: String,
}

/// L'album d'un instantané, ou `None` quand le fichier n'existe plus.
fn lire_instantane(dir: &Path, e: &Entree) -> Result<Option<Album>, Erreur> {
    let f = dossier(dir).join(&e.file);
    if !f.is_file() {
        return Ok(None);
    }
    let texte = std::fs::read_to_string(&f).map_err(|x| es(x, &f))?;
    serde_json::from_str(&texte)
        .map(Some)
        .map_err(|x| Erreur::new("album_unreadable", format!("{}: {x}", f.display())))
}

#[derive(Clone, Copy, PartialEq)]
enum Sens {
    Annuler,
    Refaire,
}

/// Ce qu'un `undo` ou un `redo` rend : l'entrée d'origine, avec son id, et celles
/// qu'il a fallu sauter.
pub struct Pas {
    pub entree: Entree,
    pub ecartees: Vec<Ecartee>,
}

fn parcourir(dir: &Path, sens: Sens) -> Result<Pas, Erreur> {
    let _verrou = verrouiller(dir)?;
    verifier_libre(dir)?;
    let mut index = charger(dir);
    let mut ecartees: Vec<Ecartee> = Vec::new();
    loop {
        let pile = if sens == Sens::Annuler {
            &mut index.undo
        } else {
            &mut index.redo
        };
        let Some(derniere) = pile.last().cloned() else {
            let (code, mot) = if sens == Sens::Annuler {
                ("nothing_to_undo", "undo")
            } else {
                ("nothing_to_redo", "redo")
            };
            if ecartees.is_empty() {
                return Err(Erreur::new(
                    code,
                    if sens == Sens::Annuler {
                        "nothing to undo: this album has no history yet (history lists it)."
                    } else {
                        "nothing to redo: redo only follows an undo, and any new edit empties it."
                    },
                ));
            }
            // Les entrées sautées quittent l'historique, et on le dit.
            sauver(dir, &index)?;
            return Err(Erreur::new(
                code,
                format!(
                    "nothing left to {mot}: {} snapshot file(s) of the history were missing and                      their entries were dropped ({}).",
                    ecartees.len(),
                    ecartees
                        .iter()
                        .map(|e| format!("#{} {}", e.id, e.tool))
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
            )
            .avec(serde_json::json!({"skipped": ecartees})));
        };
        let Some(album) = lire_instantane(dir, &derniere)? else {
            pile.pop();
            ecartees.push(Ecartee {
                id: derniere.id,
                tool: derniere.tool.clone(),
                summary: derniere.summary.clone(),
                reason: format!(
                    "snapshot file {} is missing (an earlier crash or a manual deletion): entry dropped",
                    derniere.file
                ),
            });
            continue;
        };
        // L'état courant prend la place de l'entrée, **sous le même id**.
        let pour_l_autre = copier_courant(
            dir,
            &mut index,
            &derniere.tool,
            &derniere.summary,
            Some(derniere.id),
        )?;
        if let Err(e) = enregistrer(dir, &album) {
            retirer_fichier(dir, &pour_l_autre);
            return Err(e);
        }
        let mut a_effacer = vec![derniere.clone()];
        let (de, vers) = if sens == Sens::Annuler {
            (&mut index.undo, &mut index.redo)
        } else {
            (&mut index.redo, &mut index.undo)
        };
        de.pop();
        vers.push(pour_l_autre);
        while vers.len() > GARDER {
            a_effacer.push(vers.remove(0));
        }
        // L'index d'abord, les fichiers ensuite : un arrêt entre les deux laisse
        // des restes (nettoyés au prochain verrou), jamais une entrée sans fichier.
        sauver(dir, &index)?;
        for e in &a_effacer {
            retirer_fichier(dir, e);
        }
        return Ok(Pas {
            entree: derniere,
            ecartees,
        });
    }
}

/// Remet le dernier état d'avant ; l'état courant devient ce que `redo` rend.
pub fn annuler(dir: &Path) -> Result<Pas, Erreur> {
    parcourir(dir, Sens::Annuler)
}

/// Remet l'état que le dernier `undo` avait quitté.
pub fn refaire(dir: &Path) -> Result<Pas, Erreur> {
    parcourir(dir, Sens::Refaire)
}
