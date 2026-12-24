//! Desktop shell. The window is a thin viewer over `album.json`: the engine
//! stays in `booklibre-core`, the app only opens albums and serves the
//! thumbnails the book view needs.

#[cfg(target_os = "ios")]
mod accueil;
#[cfg(not(feature = "mas"))]
mod apercu;
#[cfg(target_os = "ios")]
mod arrivage;
mod commande;
mod photos;
// Le pont et le serveur MCP n'existent que sur ordinateur (i2) : sur
// l'iPhone, aucune IA ne lance l'app en serveur.
#[cfg(desktop)]
mod pont;
#[cfg(desktop)]
pub mod serveur_mcp;
mod signet;
#[cfg(test)]
mod store;
mod synchro;

use booklibre_core::model::Album;
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{Emitter, Manager, State};

/// Slot source to cached thumbnail filename, as written in thumbs.json.
type ThumbIndex = BTreeMap<String, String>;

/// The album currently open, with everything needed to resolve its photos.
struct Opened {
    /// Directory holding album.json, thumbs.json and `.cache/thumbs`.
    dir: PathBuf,
    thumbs: ThumbIndex,
}

#[derive(Default)]
struct AppState {
    open: Mutex<Option<Opened>>,
    /// L'accès au dossier de photos de l'album ouvert, sous le bac à sable du
    /// Mac App Store (`signet`). Toujours vide ailleurs. Remplacé à chaque
    /// ouverture, ce qui referme celui de l'album d'avant.
    acces: Mutex<Option<signet::Acces>>,
    /// Raised by the Annuler buttons; the running build or export polls it.
    cancel_build: Arc<AtomicBool>,
    cancel_export: Arc<AtomicBool>,
    /// The faces of this machine as the picker last listed them. Held so the
    /// rank the front end sends back names the same face it was shown.
    polices: Mutex<Vec<booklibre_core::font::Installee>>,
    /// Le dernier dossier que « Préparer » a écrit. Tenu ici pour que
    /// « Montrer le dossier » l'ouvre et que Commander y prenne ses deux
    /// fichiers sans que le front ne porte jamais un chemin : la même
    /// doctrine que `reveal_data_dir`.
    prepare: Mutex<Option<Prepare>>,
    /// L'intention dont les fichiers ne sont pas encore partis : ses deux URL
    /// de dépôt portent une signature, elles ne quittent jamais le moteur.
    envoi: Mutex<Option<EnvoiTenu>>,
    /// Le verrou de `commande.json` : toute lecture-modification-écriture
    /// passe dessous (`commande::modifier`).
    stock: Mutex<()>,
    /// Les intentions dont les fichiers partent en ce moment.
    envois: commande::EnCours,
    /// Les intentions dont l'abandon attend le relais.
    abandons: commande::EnCours,
    /// La publication d'aperçu en cours : le brouillon ouvert et les images
    /// qu'il a reçues. Hors de l'édition App Store, qui n'a pas d'aperçu.
    #[cfg(not(feature = "mas"))]
    apercu: Mutex<Option<apercu::EnCours>>,
    /// Le dossier où cette fenêtre a posé `.booklibre-ouvert` : l'album
    /// ouvert, que le serveur MCP n'écrit pas tant qu'il porte le marqueur.
    marque: Mutex<Option<PathBuf>>,
    /// La synchro : le passage en cours et les choix qu'il attend.
    synchro: synchro::Tenu,
}

/// Passer le marqueur d'album ouvert de l'album tenu à `nouveau` : celui
/// d'avant le perd (sauf si c'est le même), le nouveau le reçoit ; `None`
/// le retire seulement (fermer, quitter). Un échec d'écriture ne ferme rien,
/// il se dit au journal : l'album s'ouvre quand même.
///
/// Sur l'iPhone, rien n'est posé : le marqueur n'existe que pour le serveur
/// MCP, qui n'y tourne pas. L'album tenu reste suivi.
fn changer_de_marqueur(tenu: &mut Option<PathBuf>, nouveau: Option<&Path>) {
    if let Some(ancien) = tenu.take() {
        if Some(ancien.as_path()) != nouveau {
            #[cfg(desktop)]
            pont::retirer(&ancien);
        }
    }
    if let Some(dir) = nouveau {
        // Le marqueur porte le pont vers le serveur MCP (D6).
        #[cfg(desktop)]
        if let Err(e) = pont::poser(dir) {
            booklibre_core::log::line(&format!("marqueur d'album ouvert : {e}"));
        }
        *tenu = Some(dir.to_path_buf());
    }
}

/// La fenêtre est revenue à l'écran de création : l'album n'est plus ouvert.
#[tauri::command]
fn fermer_album(state: State<'_, AppState>) {
    changer_de_marqueur(&mut state.marque.lock().unwrap(), None);
}

/// Le dossier préparé, et ce que la commande en lit.
#[derive(Clone)]
struct Prepare {
    dossier: PathBuf,
    /// Le nom du format de l'album (`carre-21`…), ou ses millimètres.
    format: String,
    /// Le compte de pages déclaré à la commande, lu dans la fiche relue sur
    /// les fichiers.
    pages: u32,
    /// Le prévol relu sur ces fichiers est vert.
    ok: bool,
    /// L'imprimeur a un produit à ces cotes (`Fiche::produit`) : sans lui, le
    /// relais refuserait le format.
    vendu: bool,
    /// `PrinterProfile::commande` ; aucun chez un profil sans codes de
    /// commande. Le relais n'imprime que `relais::PAPIER`.
    papier: Option<&'static str>,
    /// Les pages sous le plancher relues sur ces fichiers (1.1-c) : ce que la
    /// case acquitte, et ce qui part au relais si elle est cochée.
    acquittement: Vec<booklibre_core::prevol::PageSousSeuil>,
}

/// Une intention créée, en attente de ses deux fichiers.
struct EnvoiTenu {
    id: String,
    dossier: PathBuf,
    demande: booklibre_core::relais::Demande,
    televersements: booklibre_core::relais::Televersements,
}

#[derive(Serialize)]
struct OpenedAlbum {
    album: Album,
    dir: String,
    /// Le dossier des photos sur cette machine, tel que l'ouverture l'a
    /// résolu (`booklibre_core::portable`), ou celui qu'on attendait quand
    /// rien ne les porte. `album.root` ne voyage plus (schéma 7) : c'est ce
    /// champ que la fenêtre affiche.
    racine: String,
    /// Les photos citées que la résolution n'a pas trouvées.
    manquantes: usize,
    /// False when the original photo folder has moved: the preview still works
    /// off the thumbnail cache, a full-resolution export would not.
    root_present: bool,
    /// The App Store build only: the photo folder cannot be read until the
    /// person picks it again (no bookmark, or one the system no longer
    /// resolves). Always false in the DMG.
    dossier_a_revoir: bool,
    /// Every source with a cached thumbnail: shown photos plus discarded
    /// ones. The sorting view derives "removed by hand" from what is here
    /// but neither in the album nor in curation.json.
    thumb_srcs: Vec<String>,
    /// Un `voyage.json` lisible à côté des photos : c'est ce qui rend les cases
    /// « Météo » et « Le voyage en chiffres » (P-s3).
    voyage: bool,
}

/// What the composition just did, told in numbers: the front shows it once,
/// when the build ends, before the book opens. The discard detail comes from
/// curation.json, already served; these counts exist nowhere else (the photos
/// left too small sit in it as `hors_budget`, among those of the budget).
#[derive(Serialize)]
struct BuildBilan {
    photos_scanned: usize,
    photos_kept: usize,
    chapters: usize,
    trop_petites: usize,
    chapitres_vides: Vec<String>,
    /// Ce que la composition d'un voyage a fait de ses étapes (P-s3), absent
    /// pour un dossier ordinaire.
    voyage: Option<booklibre_core::voyage::composition::Bilan>,
}

#[derive(Serialize)]
struct BuiltAlbum {
    opened: OpenedAlbum,
    bilan: BuildBilan,
    /// The proposals composed beside the one that is open, each on disk.
    /// The creation screen shows them side by side; picking one swaps it in.
    variantes: Vec<booklibre_core::build::VarianteResume>,
}

/// Read an album folder (or its album.json) into the album and its thumb index.
/// Kept free of Tauri types so it can be tested on a real album folder.
fn load_album(
    path: &Path,
    indiques: &[PathBuf],
) -> Result<
    (
        PathBuf,
        Album,
        ThumbIndex,
        booklibre_core::portable::Resolution,
    ),
    String,
> {
    let dir = dossier_de_l_album(path);

    // Avant la moindre lecture, et donc avant le moindre pixel affiché : un
    // dossier d'avant le schéma 2 porte des `focal` qui ne veulent plus ce
    // qu'ils disent. L'ouvrir sans migrer montrerait un autre recadrage que
    // celui qu'on avait réglé à la main — et un glissement de plus l'écrirait
    // sous le nouveau sens dans un fichier qui se déclare encore ancien, que
    // la migration convertirait alors une seconde fois. C'est le seul vrai
    // danger de ce changement de schéma, et il se ferme ici.
    //
    // L'échec ne bloque pas l'ouverture : la migration ne peut plus échouer
    // faute de vignettes, et si `album.json` est en cause la lecture juste
    // en dessous le dira mieux, avec son chemin. Une exception, et une seule :
    // un album écrit par un build plus récent. Celui-là, l'ouvrir lui ferait
    // perdre ce que cette version ne sait pas relire, et le premier
    // enregistrement le graverait — on refuse, en le disant.
    if let Err(e) = booklibre_core::build::migrate_album_folder(&dir) {
        if e.is::<booklibre_core::build::SchemaTropRecent>() {
            return Err(e.to_string());
        }
    }

    // La porte du moteur : la racine des photos se résout sur cette machine
    // (`lieu.json`, sinon les dossiers voisins, par empreinte ; `indiques`
    // porte le marque-page du bac à sable), `root` n'étant plus écrit.
    let (album, resolution) =
        booklibre_core::portable::lire_resolu(&dir, indiques).map_err(|e| format!("{e:#}"))?;
    // Un fond de couverture gâté à la main se lit « pas de fond » et se
    // signale au journal, ici une fois à l'ouverture ; il ne ferme rien.
    let _ = album.cover.as_ref().map(|c| c.fond_rgb());
    // Idem pour le fond d'une page : « pas de fond », une ligne au journal.
    album.spreads.iter().for_each(|s| s.signaler_fonds());

    let thumbs: ThumbIndex = std::fs::read_to_string(dir.join("thumbs.json"))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    if thumbs.is_empty() {
        return Err(format!(
            "thumbs.json absent ou vide dans {}. Régénérez l'album avec la commande booklibre.",
            dir.display()
        ));
    }
    Ok((dir, album, thumbs, resolution))
}

/// Le dossier d'un album désigné par lui-même ou par son `album.json`.
fn dossier_de_l_album(path: &Path) -> PathBuf {
    if path.is_dir() {
        path.to_path_buf()
    } else {
        path.parent().unwrap_or(Path::new(".")).to_path_buf()
    }
}

fn read_thumb(dir: &Path, thumbs: &ThumbIndex, src: &str) -> Result<Vec<u8>, String> {
    let name = thumbs
        .get(src)
        .ok_or_else(|| format!("{src} absent de thumbs.json"))?;
    // `thumbs.json` is data from a folder people share: a value is a bare
    // file name or the entry is refused, never joined.
    let file = booklibre_core::thumb::chemin(dir, name)
        .ok_or_else(|| format!("{src} : nom de vignette refusé dans thumbs.json ({name})"))?;
    std::fs::read(&file).map_err(|e| format!("vignette {} illisible : {e}", file.display()))
}

/// Open an album from either its folder or its `album.json` directly. A new
/// session starts here: its copy, `album.ouverture.json`, is posed.
#[tauri::command]
fn open_album(path: String, state: State<'_, AppState>) -> Result<OpenedAlbum, String> {
    ouvrir(path, state, true)
}

/// `seance` pose la copie d'ouverture. Faux quand l'album se rouvre au fil
/// de la même séance (recomposition, dossier revu) : la copie reste celle
/// d'avant ces gestes-là.
fn ouvrir(path: String, state: State<'_, AppState>, seance: bool) -> Result<OpenedAlbum, String> {
    // Un album récent de l'iPhone nomme le conteneur d'avant la mise à jour.
    let path = booklibre_core::maison::chemin_actuel(Path::new(&path))
        .to_string_lossy()
        .into_owned();
    // Avant la première lecture, et jusqu'au marqueur : une version qui arrive
    // ne remplace pas l'album que l'éditeur est en train de prendre.
    let _ouverture = state
        .synchro
        .ouvrir(&dossier_de_l_album(Path::new(&path)))?;
    // Sous le bac à sable, l'accès aux photos s'ouvre avant toute lecture, et
    // reste ouvert tant que l'album l'est. Ailleurs, `ouvrir` ne fait rien.
    let acces = signet::ouvrir(&dossier_de_l_album(Path::new(&path)));
    // Un dossier déplacé, le marque-page l'a suivi : la résolution l'essaie
    // après `lieu.json`, sur le nom de ses photos, et `lieu.json` le retient.
    let indiques: Vec<PathBuf> = acces.iter().map(|a| a.chemin.clone()).collect();
    let (dir, album, thumbs, resolution) = load_album(Path::new(&path), &indiques)?;
    // Un album rouvert dont la fiche et `police.ttf` ne s'accordent plus (un ⌘Z
    // enregistré) se répare ici, avant tout rendu.
    reparer_la_police(&dir, &album);
    // Une copie manquée ne ferme pas l'album : « Revenir » le dira.
    if seance {
        if let Err(e) = booklibre_core::build::poser_ouverture(&dir) {
            booklibre_core::log::line(&format!("copie d'ouverture : {e:#}"));
        }
    }
    let root = Path::new(&album.root);
    let root_present = resolution.racine.is_some();
    let dossier_a_revoir =
        cfg!(all(target_os = "macos", feature = "mas")) && !signet::lisible(root);
    *state.acces.lock().unwrap() = acces;
    changer_de_marqueur(&mut state.marque.lock().unwrap(), Some(&dir));
    let thumb_srcs = thumbs.keys().cloned().collect();
    *state.open.lock().unwrap() = Some(Opened {
        dir: dir.clone(),
        thumbs,
    });
    let voyage = matches!(
        booklibre_core::voyage::composition::lecture(Path::new(&album.root)),
        booklibre_core::voyage::composition::Lecture::Voyage(_)
    );
    let racine = album.root.clone();
    Ok(OpenedAlbum {
        album,
        dir: dir.to_string_lossy().to_string(),
        racine,
        manquantes: resolution.manquantes.len(),
        root_present,
        dossier_a_revoir,
        thumb_srcs,
        voyage,
    })
}

/// Le dossier de photos de l'album ouvert, rechoisi par la personne quand
/// rien ne le retrouve (bac à sable, disque renommé, copie ailleurs). Le
/// dossier doit porter les photos de l'album **par leur empreinte**
/// (`portable::juger_dossier_choisi`), pas par son nom ; il est alors retenu
/// dans `lieu.json` et le marque-page est réécrit. L'album se rouvre ensuite,
/// comme depuis les récents.
#[tauri::command]
fn revoir_dossier(chemin: String, state: State<'_, AppState>) -> Result<OpenedAlbum, String> {
    let dir = {
        let guard = state.open.lock().unwrap();
        guard.as_ref().ok_or("aucun album ouvert")?.dir.clone()
    };
    let album = booklibre_core::portable::lire_fichier(&dir.join("album.json"))
        .map_err(|e| format!("{e:#}"))?;
    let prise = state.synchro.ouvrir(&dir)?;
    let choisi = PathBuf::from(&chemin);
    booklibre_core::portable::juger_dossier_choisi(&dir, &album, &choisi)?;
    signet::poser(&dir, &choisi)?;
    let id = if album.album_id.is_empty() {
        booklibre_core::portable::lire_lieu(&dir)
            .map(|l| l.album_id)
            .unwrap_or_default()
    } else {
        album.album_id.clone()
    };
    if !id.is_empty() {
        booklibre_core::portable::ecrire_lieu(&dir, &id, &choisi).map_err(|e| format!("{e:#}"))?;
    } else {
        // Un album d'avant le 7 que l'ouverture n'a pas pu migrer : le
        // dossier choisi y entre par l'écriture, qui le migre.
        let mut a = album;
        a.root = chemin;
        booklibre_core::write_album_json(&dir, &a).map_err(|e| format!("{e:#}"))?;
    }
    drop(prise);
    ouvrir(dir.to_string_lossy().to_string(), state, false)
}

/// The face-anchored focal point of a photo, recomputed on its cached
/// thumbnail. The crop editor's double-click recentres on it: the detector
/// value is not persisted anywhere, and one thumbnail pass costs nothing.
#[tauri::command]
fn detected_focal(src: String, state: State<'_, AppState>) -> Result<[f64; 2], String> {
    let data = {
        let guard = state.open.lock().unwrap();
        let opened = guard.as_ref().ok_or("aucun album ouvert")?;
        read_thumb(&opened.dir, &opened.thumbs, &src)?
    };
    let img = booklibre_core::image::load_from_memory(&data)
        .map_err(|e| format!("vignette illisible : {e}"))?;
    let mut det = booklibre_core::face::new_detector();
    let faces = booklibre_core::face::face_boxes(det.as_mut(), &img);
    Ok(booklibre_core::face::focal_from_boxes(&faces).unwrap_or([0.5, 0.42]))
}

/// The language the interface writes the album's words in, from the code
/// `i18n.ts` stores. Refused rather than read as French when it is anything
/// else: a typo here would print the wrong language on paper, silently.
fn langue_de(code: &str) -> Result<booklibre_core::langue::Langue, String> {
    booklibre_core::langue::Langue::par_code(code)
        .ok_or_else(|| format!("langue inconnue : {code}"))
}

/// The EXIF capture date of a photo, formatted the way chapter captions
/// are. The caption editor proposes it, never imposes it. None when the
/// date is unreliable (screenshots, forwards) or the original is gone.
#[tauri::command]
fn caption_suggestion(
    src: String,
    langue: String,
    state: State<'_, AppState>,
) -> Result<Option<String>, String> {
    let langue = langue_de(&langue)?;
    let dir = {
        let guard = state.open.lock().unwrap();
        guard.as_ref().ok_or("aucun album ouvert")?.dir.clone()
    };
    let root = booklibre_core::portable::racine_declaree(&dir).unwrap_or_default();
    Ok(booklibre_core::legende::date_de(&root, &src, langue))
}

/// Ce que le réglage « sous les photos » écrit sous chaque photo, par src
/// (1.2-b) : celles de l'album vivant et celles que la fenêtre nomme en plus
/// (la réserve), qui peuvent y entrer. Une photo sans entrée n'a rien sous
/// elle. Une lecture d'en-tête par photo, hors du fil principal.
#[tauri::command]
async fn mentions_photos(
    album: Album,
    legendes: booklibre_core::model::Legendes,
    srcs: Vec<String>,
    state: State<'_, AppState>,
) -> Result<BTreeMap<String, String>, String> {
    let album = album_recu(&dossier_ouvert(&state)?, album);
    tauri::async_runtime::spawn_blocking(move || {
        booklibre_core::legende::mentions(&album, &legendes, &srcs)
    })
    .await
    .map_err(|e| e.to_string())
}

/// The trusted date of every placed photo, by source, worded like the
/// suggestion above (`legende::date_de`): what « Dater toutes les
/// légendes » writes. Takes the live album, so a photo placed since the
/// last save is dated too. One EXIF read per photo, off the main thread.
#[tauri::command]
async fn dates_fiables(
    album: Album,
    langue: String,
    state: State<'_, AppState>,
) -> Result<BTreeMap<String, String>, String> {
    let langue = langue_de(&langue)?;
    let album = album_recu(&dossier_ouvert(&state)?, album);
    tauri::async_runtime::spawn_blocking(move || {
        booklibre_core::legende::dates_fiables(&album, langue)
    })
    .await
    .map_err(|e| e.to_string())
}

/// The root the open album names its photos under on this machine: the one
/// the opening resolved and wrote to `lieu.json` (schema 7, `root` is no
/// longer written in `album.json`).
fn racine_des_photos(state: &State<'_, AppState>) -> Result<PathBuf, String> {
    let dir = {
        let guard = state.open.lock().unwrap();
        guard.as_ref().ok_or("aucun album ouvert")?.dir.clone()
    };
    booklibre_core::portable::racine_declaree(&dir)
        .ok_or_else(|| "dossier de photos inconnu sur cette machine".to_string())
}

/// The sheet of one photo: the file, the shot, the place, the relevé's
/// measures when the album carries one. `src` is a bare file name or it is
/// refused; the path is formed here, the front never holds one.
#[tauri::command]
fn photo_fiche(
    src: String,
    state: State<'_, AppState>,
) -> Result<booklibre_core::fiche::FichePhoto, String> {
    let dir = {
        let guard = state.open.lock().unwrap();
        guard.as_ref().ok_or("aucun album ouvert")?.dir.clone()
    };
    let root = racine_des_photos(&state)?;
    booklibre_core::fiche::fiche(&dir, &root, &src).map_err(|e| format!("{e:#}"))
}

/// Show the original in the file manager, selected. The path is canonical
/// and checked against the canonical album root first (`fiche::a_reveler`),
/// then handed to the platform's own opener as one argument: `open -R`,
/// `explorer /select,` through the Windows argument it expects, `xdg-open`
/// on the parent folder elsewhere. Never through a shell, as `open_report_url`.
#[tauri::command]
fn reveler_photo(src: String, state: State<'_, AppState>) -> Result<(), String> {
    let root = racine_des_photos(&state)?;
    let cible = booklibre_core::fiche::a_reveler(&root, &src).map_err(|e| format!("{e:#}"))?;
    reveler(&cible)
}

fn reveler(cible: &Path) -> Result<(), String> {
    // Sous le bac à sable, NSWorkspace : l'API qu'il prévoit, sans processus.
    #[cfg(all(target_os = "macos", feature = "mas"))]
    let run = signet::bureau::reveler(cible);
    #[cfg(all(target_os = "macos", not(feature = "mas")))]
    let run = std::process::Command::new("open")
        .arg("-R")
        .arg(cible)
        .spawn()
        .map(|_| ());
    // explorer wants `/select,<path>` as a single argument, and `std` would
    // wrap a path with a space in quotes around the whole thing, which
    // explorer reads as part of the path. `raw_arg` hands it over verbatim,
    // the path quoted on its own; a Windows path cannot contain a quote.
    #[cfg(target_os = "windows")]
    let run = {
        use std::os::windows::process::CommandExt;
        std::process::Command::new("explorer")
            .raw_arg(format!("/select,\"{}\"", cible.display()))
            .spawn()
            .map(|_| ())
    };
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let run = std::process::Command::new("xdg-open")
        .arg(cible.parent().unwrap_or(cible))
        .spawn()
        .map(|_| ());
    run.map_err(|e| format!("ouverture du gestionnaire de fichiers : {e}"))
}

/// What the quality alert reads of every photo of the open album: original
/// size, sharpness, exposure, and the folder's blur threshold
/// (`qualite::releve_album`). From the relevé when the album carries one,
/// from the thumbnails otherwise — hundreds of them on a big folder, so off
/// the main thread. The app asks once per album.
#[tauri::command]
async fn releve_album(
    state: State<'_, AppState>,
) -> Result<booklibre_core::qualite::ReleveAlbum, String> {
    let dir = {
        let guard = state.open.lock().unwrap();
        guard.as_ref().ok_or("aucun album ouvert")?.dir.clone()
    };
    let root = racine_des_photos(&state)?;
    tauri::async_runtime::spawn_blocking(move || booklibre_core::qualite::releve_album(&dir, &root))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| format!("{e:#}"))
}

/// Templates the spread can switch to, count and orientation both fitting:
/// the engine's one rule (`gabarit::compatibles`). The photos travel as
/// their srcs, live from the editor, so an unsaved edit filters right.
///
/// Each name comes back with its betrayal, because the picker offers one
/// entry per arrangement and applies, inside it, the cell shape these
/// photos fit best. That comparison is a fitness judgement, and the project
/// keeps exactly one of those.
#[tauri::command]
fn gabarits_compatibles(
    srcs: Vec<String>,
    state: State<'_, AppState>,
) -> Result<Vec<(String, f64)>, String> {
    let dir = {
        let guard = state.open.lock().unwrap();
        guard.as_ref().ok_or("aucun album ouvert")?.dir.clone()
    };
    booklibre_core::gabarit::compatibles_srcs(&dir, &srcs)
        .map(|noms| noms.into_iter().map(|(n, t)| (n.to_string(), t)).collect())
        .map_err(|e| format!("{e:#}"))
}

/// La réserve classée pour une planche : les photos qu'aucune planche ne
/// montre, du même jour d'abord, sans les quasi-doublons de la planche,
/// douze au plus (`reserve::reserve_classee`). Avec `cellule` (« Remplacer
/// par… »), celles qui tiennent cette case à 250 ppi d'abord. L'album voyage en argument
/// parce que l'éditeur en tient une version que le disque n'a pas encore.
/// Les vignettes se rouvrent pour mesurer, des centaines sur un gros
/// dossier : hors du fil principal, comme le prévol.
#[tauri::command]
async fn reserve_classee(
    album: Album,
    planche: usize,
    cellule: Option<usize>,
    state: State<'_, AppState>,
) -> Result<booklibre_core::reserve::Reserve, String> {
    let dir = {
        let guard = state.open.lock().unwrap();
        guard.as_ref().ok_or("aucun album ouvert")?.dir.clone()
    };
    let album = album_recu(&dir, album);
    tauri::async_runtime::spawn_blocking(move || {
        booklibre_core::reserve::reserve_classee(&dir, &album, planche, cellule)
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| format!("{e:#}"))
}

/// « Remplir les cases vides » : pour chaque case vide de l'album, la photo
/// de la réserve qui la tient (`reserve::remplir`). Le moteur décide, l'app
/// applique les poses en un pas d'annulation. Même fil et même album vivant
/// que `reserve_classee`.
#[tauri::command]
async fn remplir_cases_vides(
    album: Album,
    state: State<'_, AppState>,
) -> Result<booklibre_core::reserve::Remplissage, String> {
    let dir = {
        let guard = state.open.lock().unwrap();
        guard.as_ref().ok_or("aucun album ouvert")?.dir.clone()
    };
    let album = album_recu(&dir, album);
    tauri::async_runtime::spawn_blocking(move || booklibre_core::reserve::remplir(&dir, &album))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| format!("{e:#}"))
}

/// The caption proposed for a spread whose caption field is empty: the
/// spread's town when it diverges from its chapter, its day when the
/// chapter covers several. Computed in core from the originals' EXIF
/// (`legende::proposition`); None is a full answer, and nothing here ever
/// enters the album without the user's Tab.
#[tauri::command]
fn proposition_legende(
    planche: usize,
    langue: String,
    state: State<'_, AppState>,
) -> Result<Option<String>, String> {
    let langue = langue_de(&langue)?;
    let dir = {
        let guard = state.open.lock().unwrap();
        guard.as_ref().ok_or("aucun album ouvert")?.dir.clone()
    };
    let album = lire_album(&dir)?;
    Ok(booklibre_core::legende::proposition(
        &album, planche, langue,
    ))
}

/// The whole geometry dump for the open album. The editor draws every
/// rectangle, anchor and type constant from this, and declares none of them:
/// the engine's arithmetic is the only copy (`gabarit::catalogue`).
#[tauri::command]
fn geometrie(state: State<'_, AppState>) -> Result<serde_json::Value, String> {
    let dir = {
        let guard = state.open.lock().unwrap();
        guard.as_ref().ok_or("aucun album ouvert")?.dir.clone()
    };
    let album = lire_album(&dir)?;
    Ok(booklibre_core::pdf::dump_geometry(&album))
}

/// The same dump for a bare page format: the creation screen previews the
/// formats before any album exists.
#[tauri::command]
fn geometrie_format(w: f64, h: f64, bleed: f64) -> serde_json::Value {
    let mut album = Album::new(
        "format",
        std::path::Path::new("."),
        booklibre_core::Size { w, h },
    );
    album.bleed_mm = bleed;
    booklibre_core::pdf::dump_geometry(&album)
}

/// The ornament pack, read once and handed over whole: identity, provenance
/// and normalised drawing of every asset.
///
/// **The screen draws from the engine's pack, never from a copy of it.** The
/// format exists so that contributing an ornament is a `pack.toml` entry and
/// a `.svg`, without a line of Rust; a second list on this side would make it
/// a line of TypeScript too, and the two would drift the first time someone
/// forgot one.
#[tauri::command]
fn ornements() -> &'static [booklibre_core::ornement::Ornement] {
    booklibre_core::ornement::pack()
}

/// The compiled stickers (S-s1) the user may see: **the test pack is never
/// handed out** ([`booklibre_core::sticker::exposes`]), though the engine still
/// renders it for its own tests. Like the ornaments, the screen keeps no list.
#[tauri::command]
fn stickers() -> Vec<&'static booklibre_core::sticker::Sticker> {
    booklibre_core::sticker::exposes()
}

/// Every sticker the engine knows (S-s2), **test pack included**. The screen
/// draws with this list so that it agrees with the preflight and the PDF, which
/// resolve the same catalogue (`sticker_inconnu`); the picker offers only
/// [`stickers`]. Never offer this list to the user.
#[tauri::command]
fn stickers_connus() -> &'static [booklibre_core::sticker::Sticker] {
    booklibre_core::sticker::catalogue()
}

/// The compiled themes (T-s1). Like the ornament pack, the screen reads them
/// from the engine and keeps no list of its own.
#[tauri::command]
fn themes() -> &'static [booklibre_core::theme::Theme] {
    booklibre_core::theme::themes()
}

/// The map drawings of the open album, one per source, settings and box
/// width. The screen draws a map from the **same** drawing the PDF does, so a
/// map has one geometry and the preview cannot show a coastline the print
/// does not.
#[tauri::command]
fn cartes(state: State<'_, AppState>) -> Result<Vec<booklibre_core::carte::CarteDessinee>, String> {
    let dir = {
        let guard = state.open.lock().unwrap();
        guard.as_ref().ok_or("aucun album ouvert")?.dir.clone()
    };
    let album = lire_album(&dir)?;
    Ok(booklibre_core::carte::dessins_de_l_album(&album))
}

/// The photos curation set aside, with reasons, from curation.json.
/// Empty when the album predates the export: the sorting view just shows
/// the hand-removed photos then.
#[tauri::command]
fn curation(state: State<'_, AppState>) -> Result<Vec<booklibre_core::model::Discard>, String> {
    let guard = state.open.lock().unwrap();
    let opened = guard.as_ref().ok_or("aucun album ouvert")?;
    let path = opened.dir.join("curation.json");
    if !path.is_file() {
        return Ok(Vec::new());
    }
    let text =
        std::fs::read_to_string(&path).map_err(|e| format!("lecture de curation.json : {e}"))?;
    serde_json::from_str(&text).map_err(|e| format!("curation.json illisible : {e}"))
}

/// Raw JPEG bytes of one slot's thumbnail. Returned as a binary IPC response,
/// so the front end can turn it into a blob URL without a base64 round trip.
#[tauri::command]
fn thumb(src: String, state: State<'_, AppState>) -> Result<tauri::ipc::Response, String> {
    let guard = state.open.lock().unwrap();
    let opened = guard.as_ref().ok_or("aucun album ouvert")?;
    let data = read_thumb(&opened.dir, &opened.thumbs, &src)?;
    Ok(tauri::ipc::Response::new(data))
}

/// Persist the edited album over album.json, atomically: the album is the
/// user's work, a crash mid-write must not cost it. `elaguer` is the closing
/// of the session (⌘S, fermer, ouvrir un autre, quitter); the automatic
/// write never prunes.
/// Remettre en place la face que la fiche de l'album annonce, quand le fichier
/// `police.ttf|otf` porte autre chose et qu'une copie du dossier convient
/// (`font::reparer_la_face`) : après un ⌘Z ou un ⌘⇧Z de thème, avant toute
/// écriture, tout rendu, toute ouverture. Un échec ne ferme rien : le prévol et le
/// rendu disent le désaccord.
fn reparer_la_police(dir: &Path, album: &Album) -> bool {
    match booklibre_core::font::reparer_la_face(dir, album.police.as_ref()) {
        Ok(fait) => {
            if fait {
                booklibre_core::log::line("police du livre remise d'après sa copie");
            }
            fait
        }
        Err(e) => {
            booklibre_core::log::line(&format!("réparation de la police : {e}"));
            false
        }
    }
}

/// La fiche de la face du livre que l'éditeur tient, rendue au dossier avant de
/// la charger : vrai quand le fichier a été remis en place, et alors l'écran
/// relit les octets.
#[tauri::command]
fn reparer_police(
    police: Option<booklibre_core::model::Police>,
    state: State<'_, AppState>,
) -> Result<bool, String> {
    let dir = dossier_ouvert(&state)?;
    match booklibre_core::font::reparer_la_face(&dir, police.as_ref()) {
        Ok(fait) => Ok(fait),
        Err(e) => Err(format!("{e}")),
    }
}

fn enregistrer(dir: &Path, album: &Album, elaguer: bool) -> Result<(), String> {
    reparer_la_police(dir, album);
    booklibre_core::write_album_json(dir, album)
        .map(|_| ())
        .map_err(|e| format!("{e:#}"))?;
    if elaguer {
        // The proposals nobody chose go here: past the session they stop
        // being an offer and become a stale copy of somebody's work.
        booklibre_core::build::oublier_variantes(dir);
        // Et les faces de bloc que plus aucun bloc ne nomme : le dossier porte
        // ce dont l'album enregistré a besoin, rien de ce qu'un bloc effacé a
        // laissé. Jamais pendant la séance : un ⌘Z ramènerait le bloc sans elle.
        booklibre_core::build::elaguer_polices_objet(dir, album);
    }
    Ok(())
}

/// `album.json` du dossier ouvert, par la porte du moteur
/// (`booklibre_core::portable::lire`) : schéma futur refusé, racine des
/// photos résolue sur cette machine (schéma 7, `root` n'est plus écrit).
fn lire_album(dir: &Path) -> Result<Album, String> {
    booklibre_core::portable::lire(dir).map_err(|e| format!("{e:#}"))
}

/// Un album **reçu de la fenêtre** : `root` ne voyage pas (il n'est jamais
/// sérialisé), donc la racine que l'ouverture a résolue, et l'identité du
/// disque si la fenêtre ne la porte pas, se reposent ici avant tout usage.
fn album_recu(dir: &Path, mut album: Album) -> Album {
    booklibre_core::portable::poser_racine_locale(dir, &mut album);
    album
}

fn dossier_ouvert(state: &State<'_, AppState>) -> Result<PathBuf, String> {
    let guard = state.open.lock().unwrap();
    Ok(guard.as_ref().ok_or("aucun album ouvert")?.dir.clone())
}

/// ⌘S and the closing of the album: the write, then the pruning.
#[tauri::command]
fn save_album(album: Album, state: State<'_, AppState>) -> Result<(), String> {
    let dir = dossier_ouvert(&state)?;
    let _prise = state.synchro.ouvrir(&dir)?;
    enregistrer(&dir, &album_recu(&dir, album), true)
}

/// The automatic write (1.1-b): `album.json` alone, nothing pruned.
#[tauri::command]
fn ecrire_album(album: Album, state: State<'_, AppState>) -> Result<(), String> {
    let dir = dossier_ouvert(&state)?;
    let _prise = state.synchro.ouvrir(&dir)?;
    enregistrer(&dir, &album_recu(&dir, album), false)
}

/// L'album tel qu'il s'est ouvert, pour « Revenir à l'ouverture de la séance ».
#[tauri::command]
fn album_ouverture(state: State<'_, AppState>) -> Result<Album, String> {
    let f = dossier_ouvert(&state)?.join(booklibre_core::build::OUVERTURE);
    let text =
        std::fs::read_to_string(&f).map_err(|e| format!("lecture de {} : {e}", f.display()))?;
    serde_json::from_str(&text).map_err(|e| format!("{} illisible : {e}", f.display()))
}

/// One face this machine carries, as the picker shows it.
///
/// No path, and that is deliberate: the front end names a face by its rank
/// in the list it was just handed, exactly as it names a thumbnail by its
/// slot rather than by a file name it could guess. A rank is meaningless to
/// anything but the listing that produced it, and it cannot be a path.
#[derive(Serialize)]
struct PoliceOfferte {
    /// Rank in the list the engine just returned, and the only handle the
    /// front end ever holds on a face.
    rang: usize,
    /// Family alone, for grouping. Empty when the file declares none.
    famille: String,
    /// Family and style joined, as the file declares them.
    nom: String,
    postscript: String,
    /// `None` when the face may be embedded; the engine's refusal code
    /// otherwise, worded by the screen like every other code in this app.
    refus: Option<String>,
    /// Ce que disent les tables de la face, jamais son nom : les boutons gras
    /// et italique d'un bloc cherchent la face de la famille qui le dit.
    gras: bool,
    italique: bool,
}

impl PoliceOfferte {
    fn de(rang: usize, i: &booklibre_core::font::Installee) -> Self {
        PoliceOfferte {
            rang,
            famille: i.face.famille.clone(),
            nom: i.face.nom.clone(),
            postscript: i.face.postscript.clone(),
            refus: i.face.refus.map(str::to_string),
            gras: i.face.gras,
            italique: i.face.italique,
        }
    }
}

/// Si les polices installées pour la personne seule (`~/Library/Fonts`) sont
/// proposées. Pas dans la version App Store : son bac à sable ne les lit pas
/// sans exception temporaire, et le panneau Police le dit.
const POLICES_DE_LA_PERSONNE: bool = !cfg!(feature = "mas");

/// Ce que le sélecteur parcourt, selon la saveur.
fn polices_de_la_machine() -> Vec<booklibre_core::font::Installee> {
    booklibre_core::font::installed_avec(POLICES_DE_LA_PERSONNE)
}

/// Every face installed on this machine, refused ones included.
///
/// The list is kept, because the rank the front end sends back has to mean
/// something: the walk is deterministic (path then index) but it reads the
/// disk, and a face added between the listing and the choice would shift
/// every rank after it.
#[tauri::command]
fn polices_installees(state: State<'_, AppState>) -> Vec<PoliceOfferte> {
    let faces = polices_de_la_machine();
    let offertes = faces
        .iter()
        .enumerate()
        .map(|(rang, i)| PoliceOfferte::de(rang, i))
        .collect();
    *state.polices.lock().unwrap() = faces;
    offertes
}

/// Les faces d'une famille, avec leur rang dans la dernière liste demandée :
/// c'est là que les boutons gras et italique d'un bloc cherchent la face qui
/// le dit. Parcourt la machine d'abord si rien n'a encore été listé, pour
/// qu'un rang rendu ici soit un rang que [`poser_police_objet`] comprend.
#[tauri::command]
fn polices_de_famille(famille: String, state: State<'_, AppState>) -> Vec<PoliceOfferte> {
    let mut polices = state.polices.lock().unwrap();
    if polices.is_empty() {
        *polices = polices_de_la_machine();
    }
    polices
        .iter()
        .enumerate()
        .filter(|(_, i)| i.face.famille == famille)
        .map(|(rang, i)| PoliceOfferte::de(rang, i))
        .collect()
}

/// Les faces d'un thème, **posées** à côté de l'album de `dir` et rendues
/// résolues (T-s2). L'unique effet de bord du thème : le moteur copie les
/// fichiers (`poser_polices`), l'écran applique ou retire par `apply`, donc ⌘Z
/// annule le choix et ⌘S le grave. Les faces que le binaire porte passent
/// d'abord (même album, même PDF partout) ; les installées ne sont lues que si
/// une famille du thème n'est pas embarquée.
fn faces_du_theme(
    dir: &Path,
    theme: &booklibre_core::theme::Theme,
) -> Result<booklibre_core::theme::Faces, String> {
    let installees = if theme_porte_des_familles_installees(theme) {
        polices_de_la_machine()
    } else {
        Vec::new()
    };
    booklibre_core::theme::poser_polices_atomique(dir, theme, &installees)
        .map_err(|e| format!("{e:#}"))
}

/// Les faces d'un thème pour l'album ouvert, rendues pour `appliquer_theme` et
/// `retirer_theme` côté écran. `ecrire` : le moteur les **pose** à côté
/// d'`album.json` (le thème qu'on applique). Sans : il se contente de les
/// décrire, le disque intact (le thème qu'on retire, dont la face ne doit pas
/// écraser `police.ttf`, peut-être choisie par la personne).
#[tauri::command]
fn theme_faces(
    id: String,
    ecrire: bool,
    state: State<'_, AppState>,
) -> Result<booklibre_core::theme::Faces, String> {
    let theme =
        booklibre_core::theme::par_id(&id).ok_or_else(|| format!("thème inconnu : {id}"))?;
    if !ecrire {
        let installees = if theme_porte_des_familles_installees(theme) {
            polices_de_la_machine()
        } else {
            Vec::new()
        };
        return booklibre_core::theme::decrire_polices(theme, &installees)
            .map_err(|e| format!("{e:#}"));
    }
    let dir = {
        let guard = state.open.lock().unwrap();
        guard.as_ref().ok_or("aucun album ouvert")?.dir.clone()
    };
    faces_du_theme(&dir, theme)
}

/// Le thème nomme-t-il une famille que le binaire ne porte pas ? Alors seulement
/// la machine est parcourue.
fn theme_porte_des_familles_installees(theme: &booklibre_core::theme::Theme) -> bool {
    [&theme.police_texte, &theme.police_titres]
        .into_iter()
        .flatten()
        .any(|n| booklibre_core::theme::face_embarquee(n).is_none())
}

/// Les octets d'une face embarquée d'un thème, **sans rien écrire** : c'est ce
/// que l'aperçu d'un choix dessine avant que personne n'ait rien choisi
/// (écrire `police.ttf` pour regarder écraserait la face du livre). `titres` :
/// la face des titres, sinon celle du texte. Rejette quand le thème n'a pas
/// cette face, ou qu'elle n'est pas embarquée : l'aperçu reste alors dans la
/// face du livre.
#[tauri::command]
fn theme_face_octets(id: String, titres: bool) -> Result<tauri::ipc::Response, String> {
    let theme =
        booklibre_core::theme::par_id(&id).ok_or_else(|| format!("thème inconnu : {id}"))?;
    let famille = if titres {
        theme.police_titres.as_deref()
    } else {
        theme.police_texte.as_deref()
    }
    .ok_or("ce thème ne nomme pas cette face")?;
    let octets = booklibre_core::theme::face_embarquee(famille)
        .ok_or("face non embarquée")?
        .to_vec();
    Ok(tauri::ipc::Response::new(octets))
}

/// Copier une face à côté de l'album pour un bloc, et la décrire. Même règle
/// que [`choisir_police`] : le fichier s'écrit ici, la fiche entre dans
/// l'album par l'historique de l'éditeur, donc ⌘Z l'annule et ⌘S
/// l'enregistre. Deux blocs dans une face partagent le fichier, et le
/// redemander n'écrit rien.
#[tauri::command]
fn poser_police_objet(
    rang: usize,
    state: State<'_, AppState>,
) -> Result<booklibre_core::model::Police, String> {
    let installee = {
        let polices = state.polices.lock().unwrap();
        polices
            .get(rang)
            .cloned()
            .ok_or("cette police n'est plus dans la liste : rouvrez le panneau")?
    };
    let dir = {
        let guard = state.open.lock().unwrap();
        guard.as_ref().ok_or("aucun album ouvert")?.dir.clone()
    };
    booklibre_core::build::poser_police_objet(&dir, &installee).map_err(|e| format!("{e:#}"))
}

/// Les octets de la face d'un bloc, tels que l'émetteur les embarque, pour
/// que l'écran mesure et dessine le bloc avec.
///
/// Le nom vient de l'album que tient l'éditeur : il est jugé sur la grammaire
/// avant toute lecture. Un nom hors grammaire est un chemin tapé dans
/// `album.json`, jamais un fichier à ouvrir. Une face partie du dossier rend
/// le code `fichier_absent`, et l'écran dessine alors le bloc dans la face du
/// livre, comme le PDF.
#[tauri::command]
fn police_objet_octets(
    fichier: String,
    state: State<'_, AppState>,
) -> Result<tauri::ipc::Response, String> {
    if !booklibre_core::font::fichier_objet_valide(&fichier) {
        return Err(booklibre_core::font::REFUS_FICHIER_ABSENT.into());
    }
    let dir = {
        let guard = state.open.lock().unwrap();
        guard.as_ref().ok_or("aucun album ouvert")?.dir.clone()
    };
    let octets = booklibre_core::font::lire_a_cote(&dir, &fichier)
        .ok_or_else(|| booklibre_core::font::REFUS_FICHIER_ABSENT.to_string())?;
    Ok(tauri::ipc::Response::new(octets))
}

/// Copy the chosen face into the album's folder and describe it.
///
/// The engine writes the bytes; the front end puts the record in the album
/// through its own edit history, so ⌘Z undoes the choice like a format
/// switch and ⌘S is what commits it. Writing `album.json` here instead
/// would put a change on disk the undo stack knows nothing about.
#[tauri::command]
fn choisir_police(
    rang: usize,
    state: State<'_, AppState>,
) -> Result<booklibre_core::model::Police, String> {
    let source = {
        let polices = state.polices.lock().unwrap();
        let face = polices
            .get(rang)
            .ok_or("cette police n'est plus dans la liste : rouvrez le panneau")?;
        (face.chemin.clone(), face.face.index)
    };
    let dir = {
        let guard = state.open.lock().unwrap();
        guard.as_ref().ok_or("aucun album ouvert")?.dir.clone()
    };
    booklibre_core::build::poser_police(&dir, &source.0, source.1).map_err(|e| format!("{e:#}"))
}

/// What the album is set in, as the screen has to say it.
#[derive(Serialize)]
struct PoliceEtat {
    /// The face named by the album is gone, unreadable, or refused: the book
    /// comes out in the face the engine ships, and this is the one thing the
    /// screen must not keep to itself.
    manquante: bool,
    /// PostScript name of the face that will actually be embedded.
    postscript: String,
    /// Weight of that face, in bytes. Said rather than suffered: a CJK face
    /// pulled out of its collection weighs tens of megabytes, and the album
    /// carries it.
    octets: u64,
}

/// Resolve the album's face the way the emitter will, and say what came out.
///
/// `fichier` is what the album says **in the editor**, not what `album.json`
/// says on disk: a face chosen and not yet saved is the face the screen has
/// to measure with, or the preview would show the old one until ⌘S.
#[tauri::command]
fn police_etat(fichier: Option<String>, state: State<'_, AppState>) -> Result<PoliceEtat, String> {
    let dir = {
        let guard = state.open.lock().unwrap();
        guard.as_ref().ok_or("aucun album ouvert")?.dir.clone()
    };
    let choix = booklibre_core::font::face_album(&dir, fichier.as_deref());
    Ok(PoliceEtat {
        manquante: choix.defaut.is_some(),
        postscript: choix.face.postscript().to_string(),
        octets: choix.face.octets().len() as u64,
    })
}

/// The bytes of the face the emitter will embed, for the browser to measure
/// and draw with.
///
/// Raw bytes over the IPC, like a thumbnail and for the same reason: nothing
/// on the front end ever holds a path it could guess. And the same bytes on
/// both sides is the whole point — the screen must never name an installed
/// font, which would measure a face carrying kerning the PDF does not draw,
/// and would measure nothing at all on a machine that does not have it.
#[tauri::command]
fn police_octets(
    fichier: Option<String>,
    state: State<'_, AppState>,
) -> Result<tauri::ipc::Response, String> {
    let dir = {
        let guard = state.open.lock().unwrap();
        guard.as_ref().ok_or("aucun album ouvert")?.dir.clone()
    };
    let choix = booklibre_core::font::face_album(&dir, fichier.as_deref());
    Ok(tauri::ipc::Response::new(choix.face.octets().to_vec()))
}

/// The characters of the album — its title, cover, captions, text pages and
/// free blocks — that the album's face cannot draw, each once. The engine
/// prints them as `?`; the screen used to fall back to another font and show
/// them perfect, which is the one thing it must not do. The album comes from
/// the front, unsaved edits included: a caption typed a second ago has to
/// read on screen the way it will print.
#[tauri::command]
fn police_absents(album: Album, state: State<'_, AppState>) -> Result<Vec<String>, String> {
    let dir = {
        let guard = state.open.lock().unwrap();
        guard.as_ref().ok_or("aucun album ouvert")?.dir.clone()
    };
    let face = booklibre_core::font::face_album_fiche(&dir, album.police.as_ref());
    let mut textes: Vec<(&str, Option<&booklibre_core::model::Police>)> =
        vec![(album.title.as_str(), None)];
    if let Some(c) = &album.cover {
        textes.extend([c.title.as_str(), c.subtitle.as_str()].map(|t| (t, None)));
        // La quatrième dans sa face, quand elle en a une (1.2-d).
        textes.push((c.back_text.as_str(), c.back_police.as_ref()));
    }
    for s in &album.spreads {
        textes.extend(s.caption.as_deref().map(|t| (t, None)));
        textes.extend(s.text.as_deref().map(|t| (t, None)));
        textes.extend(
            s.slots
                .iter()
                .filter_map(|sl| sl.caption.as_deref())
                .map(|t| (t, None)),
        );
        for o in &s.objets {
            if let booklibre_core::model::Contenu::Texte { texte, .. } = &o.contenu {
                textes.push((texte, o.police_texte()));
            }
        }
    }
    // Un bloc qui a sa face s'y vérifie, comme le PDF le dessinera ; celui
    // dont la face est partie retombe sur celle du livre, comme le PDF.
    let mut propres: BTreeMap<String, booklibre_core::font::FaceAlbum> = BTreeMap::new();
    let mut vus: Vec<char> = Vec::new();
    for (t, police) in textes {
        let dans = match police {
            Some(p) => {
                let f = propres
                    .entry(p.fichier.clone())
                    .or_insert_with(|| booklibre_core::font::face_objet(&dir, p));
                if f.defaut.is_none() {
                    &f.face
                } else {
                    &face.face
                }
            }
            None => &face.face,
        };
        for c in dans.absents(t) {
            if !vus.contains(&c) {
                vus.push(c);
            }
        }
    }
    Ok(vus.into_iter().map(String::from).collect())
}

/// The bytes of a face the picker is *offering*, so the screen can set its
/// name in it before anybody chooses it.
///
/// Same extraction as choosing it, and deliberately not the file on disk:
/// what the specimen draws is what the PDF would embed. Nothing is written
/// beside the album — that is what separates looking from choosing.
///
/// `max` is a ceiling in bytes, and a face over it comes back refused
/// rather than shipped: a CJK face pulled out of its collection is tens of
/// megabytes, the picker asks for dozens of specimens, and a list that eats
/// a gigabyte to show its names would be a worse answer than a name drawn
/// in the interface's own face. The screen simply leaves those unset.
#[tauri::command]
fn police_apercu(
    rang: usize,
    max: u64,
    state: State<'_, AppState>,
) -> Result<tauri::ipc::Response, String> {
    let (chemin, index) = {
        let polices = state.polices.lock().unwrap();
        let face = polices
            .get(rang)
            .ok_or("cette police n'est plus dans la liste : rouvrez le panneau")?;
        (face.chemin.clone(), face.face.index)
    };
    let data = std::fs::read(&chemin).map_err(|e| e.to_string())?;
    let (_, octets) = booklibre_core::font::extraire_pour_album(&data, index)?;
    if octets.len() as u64 > max {
        return Err("face trop lourde pour un aperçu".into());
    }
    Ok(tauri::ipc::Response::new(octets))
}

#[derive(Serialize)]
struct FormatPreset {
    name: String,
    w: f64,
    h: f64,
    about: String,
}

/// The page format presets, for the creation screen's picker.
#[tauri::command]
fn list_formats() -> Vec<FormatPreset> {
    booklibre_core::format::FORMATS
        .iter()
        .map(|(name, w, h, about)| FormatPreset {
            name: name.to_string(),
            w: *w,
            h: *h,
            about: about.to_string(),
        })
        .collect()
}

/// The formats the creation screen offers: those Booklibre can have printed
/// (`commande::formats_imprimables`). The others stay with the CLI.
#[tauri::command]
fn formats_imprimables() -> Vec<&'static str> {
    booklibre_core::commande::formats_imprimables()
}

/// The creation screen's survol of a photo folder, before any composition:
/// its photo count and a handful of miniatures the files embed. Never an
/// original decoded, and bounded in time (`survol::BUDGET`).
#[tauri::command]
async fn survol_dossier(dir: String) -> Result<booklibre_core::survol::Survol, String> {
    tauri::async_runtime::spawn_blocking(move || {
        use booklibre_core::survol;
        survol::survol(Path::new(&dir), survol::PLACES, survol::BUDGET)
    })
    .await
    .map_err(|e| e.to_string())
}

/// One album folder per source folder, keyed by its absolute path so two
/// folders sharing a name never collide, inside the app's own data dir.
fn album_out_dir(app: &tauri::AppHandle, photos: &Path) -> Result<PathBuf, String> {
    // The project's own hash, not `DefaultHasher`, whose documentation says
    // the algorithm is not stable across Rust versions: a toolchain bump
    // would have moved every album of every user and orphaned the old ones.
    let empreinte = booklibre_core::export::empreinte(photos.to_string_lossy().as_bytes());
    let name = photos
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "album".into());
    let base = albums_base(app)?;
    Ok(dossier_libre(
        &base,
        &format!(
            "{name}-{:02x}{:02x}{:02x}{:02x}",
            empreinte[0], empreinte[1], empreinte[2], empreinte[3]
        ),
    ))
}

/// Where the app keeps its albums: `<app data>/albums` on a computer,
/// `Documents/Albums` on the iPhone (`booklibre_core::maison`, i2), where the
/// Files app shows them.
fn albums_base(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    #[cfg(mobile)]
    {
        let _ = app;
        booklibre_core::maison::dossiers_des_albums()
            .into_iter()
            .next()
            .ok_or_else(|| "dossier des albums introuvable".to_string())
    }
    #[cfg(desktop)]
    Ok(app
        .path()
        .app_data_dir()
        .map_err(|e| format!("dossier de données introuvable : {e}"))?
        .join("albums"))
}

/// `base/nom` when nothing lives there yet, else the first of `base/nom-2`,
/// `base/nom-3`, … that holds no `album.json`. Composing a folder twice used
/// to resolve the same output folder and write `album.json` over the one
/// that had been edited by hand: a title, a caption, a crop — gone, with
/// `album.json.bak` as the only, one-step, best-effort net. An album is
/// never written where an album already is.
fn dossier_libre(base: &Path, nom: &str) -> PathBuf {
    let occupe = |d: &Path| d.join("album.json").is_file();
    let premier = base.join(nom);
    if !occupe(&premier) {
        return premier;
    }
    (2..)
        .map(|n| base.join(format!("{nom}-{n}")))
        .find(|d| !occupe(d))
        .expect("les entiers ne s'épuisent pas")
}

/// The album already composed from this photo folder, when there is one:
/// the folder of the most recently saved `album.json` whose declared root is
/// this folder (`portable::racine_declaree` : `lieu.json`, or the `root` of an
/// album older than schema 7). Read from the files, never from a hash — the
/// hash changed once and could change again.
fn album_deja_compose(base: &Path, photos: &Path) -> Option<PathBuf> {
    let voulu = std::fs::canonicalize(photos).unwrap_or_else(|_| photos.to_path_buf());
    let mut trouves: Vec<(std::time::SystemTime, PathBuf)> = std::fs::read_dir(base)
        .ok()?
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let dir = e.path();
            let fichier = dir.join("album.json");
            if !fichier.is_file() {
                return None;
            }
            let root = booklibre_core::portable::racine_declaree(&dir)?;
            let root = std::fs::canonicalize(&root).unwrap_or(root);
            (root == voulu).then(|| {
                let quand = std::fs::metadata(&fichier)
                    .and_then(|m| m.modified())
                    .unwrap_or(std::time::UNIX_EPOCH);
                (quand, dir)
            })
        })
        .collect();
    trouves.sort();
    trouves.pop().map(|(_, d)| d)
}

/// The album already composed from `photos_dir`, for the creation screen to
/// offer reopening it before composing a second one beside it.
#[tauri::command]
fn album_existant(photos_dir: String, app: tauri::AppHandle) -> Result<Option<String>, String> {
    let base = albums_base(&app)?;
    Ok(album_deja_compose(&base, Path::new(&photos_dir)).map(|d| d.to_string_lossy().to_string()))
}

/// Build an album from a folder of photos, then open it. Progress lines
/// stream to the front as `build:progress` events; the build itself runs on
/// a blocking thread, it takes seconds. Rebuilding the same folder reuses
/// its thumbnail cache, so a second pass is fast.
#[tauri::command]
async fn build_album_from_folder(
    photos_dir: String,
    format: String,
    spreads: usize,
    densite: String,
    title: Option<String>,
    langue: String,
    legendes: Option<booklibre_core::model::Legendes>,
    // Le thème choisi à la création (T-s2), ou « Sans thème ».
    theme: Option<String>,
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<BuiltAlbum, String> {
    #[cfg(target_os = "ios")]
    let _composition = arrivage::COMPOSITION.lock().await;
    let langue = langue_de(&langue)?;
    let theme = match theme {
        None => None,
        Some(id) => Some(
            booklibre_core::theme::par_id(&id).ok_or_else(|| format!("thème inconnu : {id}"))?,
        ),
    };
    let trim = booklibre_core::format::parse(&format).map_err(|e| e.to_string())?;
    let densite = booklibre_core::layout::Densite::par_id(&densite)
        .ok_or_else(|| format!("densité inconnue : {densite}"))?;
    let photos = PathBuf::from(&photos_dir);
    let racine = photos.clone();
    let out = album_out_dir(&app, &photos)?;
    // Une réception ne choisit pas ce même dossier neuf pendant le calcul.
    let prise = state.synchro.ouvrir(&out)?;
    #[cfg(target_os = "ios")]
    let neuf = !out.exists();
    let title = title
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty());

    let emitter = app.clone();
    let build_out = out.clone();
    state.cancel_build.store(false, Ordering::Relaxed);
    let flag = state.cancel_build.clone();
    let report = tauri::async_runtime::spawn_blocking(move || {
        // Le thème est posé **avant** la première composition : son rythme et ses
        // mots sous les photos comptent dès le premier album, ses faces sont déjà
        // à côté d'`album.json`, et la composition pose ses fonds de page.
        let mut densite = densite;
        let mut legendes = legendes;
        let mut legendes_de_voyage = true;
        let (mut police, mut police_titres, mut nom_du_theme) = (None, None, None);
        if let Some(t) = theme {
            std::fs::create_dir_all(&build_out).map_err(|e| anyhow::anyhow!("{e}"))?;
            let faces = faces_du_theme(&build_out, t).map_err(|e| anyhow::anyhow!(e))?;
            let c = booklibre_core::theme::pour_la_creation(t, legendes, langue);
            densite = c.densite.unwrap_or(densite);
            legendes = c.legendes;
            legendes_de_voyage = c.legendes_de_voyage_par_defaut;
            police = faces.texte;
            police_titres = faces.titres;
            nom_du_theme = Some(t.id.clone());
        }
        booklibre_core::build_album(
            &photos,
            &build_out,
            booklibre_core::BuildOptions {
                title,
                spreads: spreads.clamp(8, 200),
                trim,
                police,
                police_titres,
                theme: nom_du_theme,
                legendes_de_voyage_par_defaut: legendes_de_voyage,
                progress: Box::new(move |line| {
                    booklibre_core::log::line(line);
                    let _ = emitter.emit("build:progress", line);
                }),
                cancel: Box::new(move || flag.load(Ordering::Relaxed)),
                densite,
                // One question, three answers. The analysis is what costs;
                // composing two more proposals from the same photos is
                // arithmetic, and it turns a wait into a choice.
                variantes: booklibre_core::build::variantes_offertes(
                    densite,
                    spreads.clamp(8, 200),
                ),
                // Les mots du livre dans la langue de l'interface qui compose.
                langue,
                // La case « Dates et lieux sous les photos » de la création.
                legendes,
                ..Default::default()
            },
        )
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| {
        booklibre_core::log::line(&format!("composition en échec : {e:#}"));
        // Annulée ou en échec, elle ne laisse rien sur l'iPhone, même arrêtée
        // après l'écriture d'`album.json` : cet album-là n'a été montré à
        // personne. `dossier_libre` garantit qu'aucun album n'était là ; un
        // dossier d'avant garde ce qu'il portait d'autre.
        #[cfg(target_os = "ios")]
        let _ = if neuf {
            std::fs::remove_dir_all(&out)
        } else {
            // `lieu.json` aussi : seul, il ferait croire que ces photos ont un album.
            let _ = std::fs::remove_file(out.join("lieu.json"));
            let _ = std::fs::remove_file(out.join("synchro.json"));
            let _ = std::fs::remove_file(out.join(booklibre_core::portable::CHANGEES));
            std::fs::remove_file(out.join("album.json"))
        };
        format!("{e:#}")
    })?;

    // Le marque-page du dossier choisi, tant que le choix l'ouvre encore :
    // c'est lui qui le rouvrira au prochain lancement, sous le bac à sable.
    // Un refus ne défait pas l'album, il se dira au prochain lancement.
    if let Err(e) = signet::poser(&out, &racine) {
        booklibre_core::log::line(&format!("marque-page : {e}"));
    }
    // Les photos copiées sur l'iPhone ont leur album : plus rien ne les ôte.
    #[cfg(target_os = "ios")]
    booklibre_core::arrivage::adopter(&racine);
    drop(prise);
    let opened = open_album(out.to_string_lossy().to_string(), state)?;
    Ok(BuiltAlbum {
        opened,
        bilan: BuildBilan {
            photos_scanned: report.photos_scanned,
            photos_kept: report.photos_kept,
            chapters: report.chapters,
            trop_petites: report.trop_petites,
            chapitres_vides: report.chapitres_vides,
            voyage: report.voyage,
        },
        variantes: report.variantes,
    })
}

/// Swap in one of the proposals composed beside the album, by its id. The
/// file becomes `album.json` and its own curation becomes `curation.json`;
/// the proposal being replaced stays on disk under its own name, so the
/// choice is reversible until the first save.
///
/// The id is a bare word from a `VarianteSpec`, and it is checked as one:
/// this joins a file name onto the open album's folder.
#[tauri::command]
fn choose_variante(id: String, state: State<'_, AppState>) -> Result<OpenedAlbum, String> {
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return Err(format!("identifiant de variante invalide : {id}"));
    }
    let dir = {
        let guard = state.open.lock().unwrap();
        guard.as_ref().ok_or("aucun album ouvert")?.dir.clone()
    };
    let album = dir.join(format!("album.{id}.json"));
    if !album.is_file() {
        return Err(format!(
            "cette proposition n'est plus sur le disque : elle a été effacée au premier enregistrement"
        ));
    }
    let text = std::fs::read_to_string(&album).map_err(|e| format!("lecture : {e}"))?;
    let parsed: Album =
        serde_json::from_str(&text).map_err(|e| format!("proposition illisible : {e}"))?;
    // Une proposition est écrite sans racine ni empreintes : la racine locale
    // se repose, et l'écriture calcule la table de ses photos.
    let parsed = album_recu(&dir, parsed);
    let prise = state.synchro.ouvrir(&dir)?;
    booklibre_core::write_album_json(&dir, &parsed).map_err(|e| format!("{e:#}"))?;
    // Curation follows the album: a tighter proposal sets more photos aside,
    // and the sorting view must describe the book on screen.
    let curation = dir.join(format!("curation.{id}.json"));
    if curation.is_file() {
        std::fs::copy(&curation, dir.join("curation.json"))
            .map_err(|e| format!("curation : {e}"))?;
    }
    booklibre_core::log::line(&format!("proposition {id} retenue"));
    drop(prise);
    open_album(dir.to_string_lossy().to_string(), state)
}

/// Recompose the open album from its photo folder, preserving every spread
/// edited by hand or locked. Their photos are withdrawn from the pipeline
/// and the spreads re-inserted at their place in time: recomposing is safe.
///
/// `format` and `densite` are the Recomposer panel's two choices, both
/// optional: absent, the album's own are read back from the file, exactly as
/// before the panel existed. A format goes through the bascule first, so the
/// kept spreads fold their templates rather than lose a photo
/// (`core::recomposition`).
#[tauri::command]
async fn recompose_album(
    langue: String,
    format: Option<booklibre_core::Size>,
    densite: Option<String>,
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<OpenedAlbum, String> {
    #[cfg(target_os = "ios")]
    let _composition = arrivage::COMPOSITION.lock().await;
    #[cfg(target_os = "ios")]
    arrivage::echec_de_recomposition(None);
    let langue = langue_de(&langue)?;
    let densite = match densite {
        None => None,
        Some(id) => Some(
            booklibre_core::layout::Densite::par_id(&id)
                .ok_or_else(|| format!("rythme inconnu : {id}"))?,
        ),
    };
    if let Some(f) = &format {
        if !(f.w.is_finite() && f.h.is_finite() && f.w > 0.0 && f.h > 0.0) {
            return Err(format!("format invalide : {} × {}", f.w, f.h));
        }
    }
    let dir = {
        let guard = state.open.lock().unwrap();
        guard.as_ref().ok_or("aucun album ouvert")?.dir.clone()
    };
    // Le calcul dure, et l'album peut se fermer pendant : ce qu'il a lu ne
    // s'écrit pas par-dessus une version reçue entre-temps.
    let prise = state.synchro.ouvrir(&dir)?;

    state.cancel_build.store(false, Ordering::Relaxed);
    let flag = state.cancel_build.clone();
    let emitter = app.clone();
    let build_out = dir.clone();
    let opts = booklibre_core::recomposition::Recomposition {
        format,
        densite,
        langue,
        // Le colophon dit le jour où le livre a été composé, et une
        // recomposition le compose : la date du jour, comme avant.
        aujourdhui: None,
        progress: Box::new(move |line| {
            booklibre_core::log::line(line);
            let _ = emitter.emit("build:progress", line);
        }),
        cancel: Box::new(move || flag.load(Ordering::Relaxed)),
    };
    tauri::async_runtime::spawn_blocking(move || {
        booklibre_core::recomposition::recomposer(&build_out, opts)
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| {
        booklibre_core::log::line(&format!("recomposition en échec : {e:#}"));
        #[cfg(target_os = "ios")]
        arrivage::echec_de_recomposition(Some(format!("{e:#}")));
        format!("{e:#}")
    })?;

    drop(prise);
    ouvrir(dir.to_string_lossy().to_string(), state, false)
}

/// Abandon the composition in flight. The build polls the flag between
/// photos and stages, and a cancelled build writes no album.
#[tauri::command]
fn cancel_build(state: State<'_, AppState>) {
    state.cancel_build.store(true, Ordering::Relaxed);
}

// ---------------------------------------------------------- la photothèque
//
// Cinq commandes, et aucune ne touche au moteur : l'import produit un dossier
// de photographies, que `build_album_from_folder` compose ensuite comme
// n'importe quel autre. Toute la mécanique est dans `photos.rs`.

/// L'état de la photothèque, prêt pour l'écran. Trois états, pas deux.
#[tauri::command]
fn photos_etat() -> photos::Etat {
    photos::etat()
}

/// Demande l'accès, puis rend le nouvel état. Bloque le temps que
/// l'utilisateur réponde à la fenêtre du système, d'où le fil dédié : sans
/// lui, la fenêtre de Booklibre se fige derrière celle de macOS.
#[tauri::command]
async fn photos_demander() -> Result<photos::Etat, String> {
    tauri::async_runtime::spawn_blocking(|| {
        photos::demander();
        photos::etat()
    })
    .await
    .map_err(|e| e.to_string())
}

/// Le dossier d'import proposé pour un album : visible, dans les Images.
#[tauri::command]
fn photos_dossier_propose(nom: String, app: tauri::AppHandle) -> Result<String, String> {
    let maison = maison(&app)?;
    Ok(photos::dossier_propose(&maison, &nom)
        .to_string_lossy()
        .to_string())
}

/// Le dossier personnel où l'import écrit. Sur macOS, celui de la base des
/// comptes et jamais `$HOME`, que le bac à sable du Mac App Store pointe sur
/// le conteneur : `~/Pictures/Booklibre` y serait un dossier que personne ne
/// voit (`booklibre_core::maison`). Ailleurs, ce que Tauri annonce.
fn maison(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    #[cfg(target_os = "macos")]
    {
        let _ = app;
        booklibre_core::maison::vrai_dossier_personnel()
            .ok_or_else(|| "dossier personnel introuvable".to_string())
    }
    #[cfg(not(target_os = "macos"))]
    app.path()
        .home_dir()
        .map_err(|e| format!("dossier personnel introuvable : {e}"))
}

/// The file name the save dialog proposes: the album's title, with what a
/// file system refuses replaced, `album.pdf` for an empty title.
fn nom_de_fichier_pdf(titre: &str) -> String {
    format!("{}.pdf", nom_propre(titre))
}

/// Le dossier que « Préparer » crée dans celui que la personne a choisi :
/// `<Titre> – Cloudprinter`, le titre nettoyé comme pour un nom de PDF. Un
/// dossier à lui, pour que les quatre fichiers ne se mêlent pas à ce que
/// contient déjà Téléchargements, et qu'une seconde préparation remplace la
/// première au lieu de s'empiler à côté.
fn nom_du_dossier_prepare(titre: &str, imprimeur: &str) -> String {
    format!("{} – {imprimeur}", nom_propre(titre))
}

/// Le titre sans ce qu'un système de fichiers refuse, `album` s'il est vide.
fn nom_propre(titre: &str) -> String {
    let propre: String = titre
        .trim()
        .chars()
        .map(|c| {
            if matches!(c, '/' | '\\' | ':') {
                '-'
            } else {
                c
            }
        })
        .collect();
    let propre = propre.trim_matches('-').trim();
    if propre.is_empty() {
        "album".into()
    } else {
        propre.into()
    }
}

/// Whether an import destination is one this app proposes: a direct child
/// of `<maison>/Pictures/Booklibre`, or of `Pictures/Colophon` where albums
/// imported before the rename live, no `..` on the way. The front receives
/// the proposal from `photos_dossier_propose` and hands it back; a folder
/// it made up is refused before a file is created in it.
fn dossier_d_import_valide(maison: &Path, dossier: &Path) -> bool {
    let composants_surs = dossier.components().all(|c| {
        !matches!(
            c,
            std::path::Component::ParentDir | std::path::Component::CurDir
        )
    });
    composants_surs
        && [photos::DOSSIER, photos::DOSSIER_D_AVANT]
            .iter()
            .any(|nom| dossier.parent() == Some(maison.join("Pictures").join(nom).as_path()))
}

/// Importe un album dans un dossier et rend son rapport.
///
/// `reseau` reste faux tant que l'utilisateur n'a pas vu, chiffres en main, ce
/// qu'un téléchargement coûterait : le rapport du premier passage nomme les
/// photographies absentes de ce Mac, et c'est lui qui arme la question.
///
/// L'annulation réutilise `cancel_build` : l'import et la composition sont les
/// deux moitiés du même geste pour l'utilisateur, et le bouton Annuler de
/// l'écran de création est déjà branché là.
#[tauri::command]
async fn photos_importer(
    album: String,
    dossier: String,
    reseau: bool,
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<photos::RapportImport, String> {
    let maison = maison(&app)?;
    if !dossier_d_import_valide(&maison, Path::new(&dossier)) {
        return Err(format!(
            "dossier d'import refusé : {dossier} n'est pas un dossier que Booklibre propose"
        ));
    }
    state.cancel_build.store(false, Ordering::Relaxed);
    let flag = state.cancel_build.clone();
    let emitter = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        photos::importer(
            &album,
            Path::new(&dossier),
            reseau,
            &move |fait, total| {
                let _ = emitter.emit("photos:progres", (fait, total));
            },
            &move || flag.load(Ordering::Relaxed),
        )
    })
    .await
    .map_err(|e| e.to_string())?
}

// ------------------------------------------------------------ le voyage (P-s3)
//
// Comme la photothèque : l'import produit un dossier (photos et `voyage.json`)
// que `build_album_from_folder` compose ensuite. Le lecteur du lien n'existe
// pas dans la version Mac App Store (règle 5.2.2) : ni la commande, ni l'appel,
// ni l'adresse de l'API ne sont compilés, et `mas.sh` le prouve sur le binaire.

/// Coche ou décoche la page « Le voyage en chiffres » d'un album déjà
/// composé, sans rien recomposer (`--page-chiffres`). Rend l'album changé, ou
/// celui qu'on lui a donné quand aucun `voyage.json` n'est à côté des photos.
#[tauri::command]
fn voyage_chiffres(
    album: Album,
    actif: bool,
    langue: String,
    state: State<'_, AppState>,
) -> Result<Album, String> {
    let langue = langue_de(&langue)?;
    let mut album = album_recu(&dossier_ouvert(&state)?, album);
    booklibre_core::voyage::chiffres::regler(&mut album, actif, langue);
    Ok(album)
}

/// Pourquoi un import s'arrête, en un genre stable que l'écran traduit en
/// phrase et en remède, et le message du moteur derrière.
#[cfg(not(feature = "mas"))]
#[derive(Serialize, Debug, PartialEq)]
struct ErreurVoyage {
    genre: &'static str,
    detail: String,
}

#[cfg(not(feature = "mas"))]
impl From<booklibre_core::voyage::lien::Erreur> for ErreurVoyage {
    fn from(e: booklibre_core::voyage::lien::Erreur) -> Self {
        ErreurVoyage {
            genre: e.genre(),
            detail: e.to_string(),
        }
    }
}

/// Ce que l'écran sait d'une adresse collée, sans aucun réseau.
#[cfg(not(feature = "mas"))]
#[derive(Serialize)]
struct LienVoyage {
    id: u64,
    /// Le dossier proposé, comme pour la photothèque.
    dossier: String,
}

#[cfg(not(feature = "mas"))]
#[derive(Serialize, Debug)]
struct RapportVoyage {
    dossier: String,
    titre: String,
    bilan: booklibre_core::voyage::Bilan,
}

/// Valide l'adresse localement et propose le dossier. Rien ne part sur le réseau.
#[cfg(not(feature = "mas"))]
#[tauri::command]
fn voyage_analyser(url: String, app: tauri::AppHandle) -> Result<LienVoyage, ErreurVoyage> {
    let lien = booklibre_core::voyage::lien::analyser_url(&url)?;
    let maison = maison(&app).map_err(|detail| ErreurVoyage {
        genre: "disque",
        detail,
    })?;
    let dossier = photos::dossier_propose(&maison, &format!("Voyage {}", lien.id));
    Ok(LienVoyage {
        id: lien.id,
        dossier: dossier.to_string_lossy().to_string(),
    })
}

/// L'import, sans Tauri : le dossier est celui que l'app propose, puis le
/// lecteur du lien.
#[cfg(not(feature = "mas"))]
fn importer_un_voyage(
    url: &str,
    dossier: &Path,
    maison: &Path,
    transport: &dyn booklibre_core::voyage::lien::Transport,
    reglages: &booklibre_core::voyage::lien::Reglages,
    progres: &dyn Fn(usize, usize),
    annuler: &dyn Fn() -> bool,
) -> Result<RapportVoyage, ErreurVoyage> {
    // L'adresse d'abord : un lien invalide ne dit rien du dossier.
    booklibre_core::voyage::lien::analyser_url(url)?;
    if !dossier_d_import_valide(maison, dossier) {
        return Err(ErreurVoyage {
            genre: "dossier",
            detail: format!(
                "dossier d'import refusé : {} n'est pas un dossier que Booklibre propose",
                dossier.display()
            ),
        });
    }
    let voyage = booklibre_core::voyage::lien::importer_annulable(
        url, dossier, transport, reglages, progres, annuler,
    )?;
    Ok(RapportVoyage {
        dossier: dossier.to_string_lossy().to_string(),
        titre: voyage.titre.clone(),
        bilan: voyage.bilan(),
    })
}

/// Importe un voyage dans `dossier` (celui de `voyage_analyser`). Progression
/// par `voyage:progres` (faites, total), annulation par `cancel_build` : un
/// import repris plus tard ne redemande aucune photo déjà là.
#[cfg(not(feature = "mas"))]
#[tauri::command]
async fn voyage_importer(
    url: String,
    dossier: String,
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<RapportVoyage, ErreurVoyage> {
    let maison = maison(&app).map_err(|detail| ErreurVoyage {
        genre: "disque",
        detail,
    })?;
    state.cancel_build.store(false, Ordering::Relaxed);
    let flag = state.cancel_build.clone();
    let emitter = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        importer_un_voyage(
            &url,
            Path::new(&dossier),
            &maison,
            &booklibre_core::voyage::lien::Reseau::default(),
            &booklibre_core::voyage::lien::Reglages::default(),
            &move |fait, total| {
                let _ = emitter.emit("voyage:progres", (fait, total));
            },
            &move || flag.load(Ordering::Relaxed),
        )
    })
    .await
    .map_err(|e| ErreurVoyage {
        genre: "disque",
        detail: e.to_string(),
    })?
}

// ------------------------------------------------------ les originaux (P-s8)
//
// Après l'import d'un voyage, les photos sont des vignettes. La personne désigne
// le dossier de ses originaux ; le moteur n'en remplace que ce dont il est sûr
// (`voyage::originaux`), sur place, sans rien effacer. Pas d'adresse réseau ici :
// la commande existe aussi dans la version Mac App Store.

/// Le dossier de photos de l'album ouvert (`album.root`) et celui de l'album.
fn voyage_ouvert(state: &State<'_, AppState>) -> Result<(PathBuf, PathBuf), String> {
    let dir = {
        let guard = state.open.lock().unwrap();
        guard.as_ref().ok_or("aucun album ouvert")?.dir.clone()
    };
    let root = booklibre_core::portable::racine_declaree(&dir)
        .ok_or("album.json sans dossier de photos")?;
    Ok((root, dir))
}

#[derive(Serialize, Debug)]
struct EtatOriginaux {
    /// Un `voyage.json` est à côté des photos de l'album.
    voyage: bool,
    remplacees: usize,
    refus: Vec<booklibre_core::voyage::originaux::Refus>,
    /// Le dernier dossier d'originaux désigné.
    dossier: String,
}

/// Ce qu'un album de voyage sait déjà de ses originaux (`originaux.json`).
#[tauri::command]
fn originaux_etat(state: State<'_, AppState>) -> Result<EtatOriginaux, String> {
    let (root, _) = voyage_ouvert(&state)?;
    let voyage = booklibre_core::voyage::lire(&root).is_ok();
    let c = booklibre_core::voyage::originaux::lire_correspondance(&root);
    Ok(EtatOriginaux {
        voyage,
        remplacees: c.as_ref().map_or(0, |c| c.remplacements.len()),
        dossier: c.as_ref().map(|c| c.dossier.clone()).unwrap_or_default(),
        refus: c.map(|c| c.refus).unwrap_or_default(),
    })
}

/// Relit `thumbs.json` dans l'état : les vignettes en cache ont changé.
fn relire_thumbs(state: &State<'_, AppState>, dir: &Path) {
    let thumbs: ThumbIndex = std::fs::read_to_string(dir.join("thumbs.json"))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    if let Some(o) = state.open.lock().unwrap().as_mut() {
        o.thumbs = thumbs;
    }
}

/// Remplace les vignettes de l'album ouvert par les photos de `originaux`.
/// Progression par `originaux:progres` (lues, total) ; annulation par
/// `cancel_build`. Le dossier d'originaux est lu, jamais écrit.
#[tauri::command]
async fn originaux_remplacer(
    originaux: String,
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<booklibre_core::voyage::originaux::Rapport, String> {
    let (root, dir) = voyage_ouvert(&state)?;
    state.cancel_build.store(false, Ordering::Relaxed);
    let flag = state.cancel_build.clone();
    let emitter = app.clone();
    let dir_de_l_album = dir.clone();
    let rapport = tauri::async_runtime::spawn_blocking(move || {
        booklibre_core::voyage::originaux::remplacer(
            &root,
            Path::new(&originaux),
            Some(&dir_de_l_album),
            &move |faits, total| {
                let _ = emitter.emit("originaux:progres", (faits, total));
            },
            &move || flag.load(Ordering::Relaxed),
        )
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| format!("{e:#}"))?;
    relire_thumbs(&state, &dir);
    Ok(rapport)
}

/// Rend les vignettes de l'album ouvert (annule `originaux_remplacer`).
#[tauri::command]
async fn originaux_retablir(state: State<'_, AppState>) -> Result<usize, String> {
    let (root, dir) = voyage_ouvert(&state)?;
    let dir2 = dir.clone();
    let n = tauri::async_runtime::spawn_blocking(move || {
        booklibre_core::voyage::originaux::retablir(&root, Some(&dir2))
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| format!("{e:#}"))?;
    relire_thumbs(&state, &dir);
    Ok(n.vignettes_rendues)
}

/// Abandon the print render in flight. The atomic temp + rename in core
/// means no half-written PDF can survive this.
#[tauri::command]
fn cancel_export(state: State<'_, AppState>) {
    state.cancel_export.store(true, Ordering::Relaxed);
}

/// Re-render album.pdf from the saved album.json, off the main thread: fifty
/// spreads of JPEG passthrough take a second or two.
#[tauri::command]
async fn render_pdf(state: State<'_, AppState>) -> Result<String, String> {
    let dir = {
        let guard = state.open.lock().unwrap();
        guard.as_ref().ok_or("aucun album ouvert")?.dir.clone()
    };
    tauri::async_runtime::spawn_blocking(move || booklibre_core::render_album_pdf(&dir))
        .await
        .map_err(|e| e.to_string())?
        .map(|p| p.to_string_lossy().to_string())
        .map_err(|e| format!("{e:#}"))
}

/// Render the print-resolution PDF straight to where the user chose to keep
/// it. Reopens every original at 300 dpi, so this takes minutes, not
/// seconds: progress goes out as `export:progress` events (`render: i/n`).
///
/// The cover follows the profile, never a habit: a supplier who wants two
/// files gets the flat cover sheet written beside the interior, one who
/// builds its own gets nothing extra. Both paths come back so the window can
/// name what it wrote.
///
/// **The destination is asked here, never received from the front.** The
/// save dialog used to live in TypeScript and the command took whatever
/// absolute path came back over IPC: a primitive that writes a file
/// anywhere on the disk, exposed to the webview. The dialog now runs on this
/// side, the front sends a title and a profile, and an empty answer means
/// the person cancelled — the same doctrine `reveal_data_dir` already
/// states: the path is the app's, never one the front sends.
#[tauri::command]
async fn export_pdf(
    app: tauri::AppHandle,
    titre: String,
    profil: String,
    state: State<'_, AppState>,
) -> Result<Vec<String>, String> {
    let dir = {
        let guard = state.open.lock().unwrap();
        guard.as_ref().ok_or("aucun album ouvert")?.dir.clone()
    };
    let profil = printer_profile(&profil)?;
    let nom = nom_de_fichier_pdf(&titre);
    let telechargements = app.path().download_dir().ok();
    let choisi = {
        use tauri_plugin_dialog::DialogExt;
        let app = app.clone();
        tauri::async_runtime::spawn_blocking(move || {
            let mut boite = app
                .dialog()
                .file()
                .set_title("Enregistrer le PDF de l’album")
                .set_file_name(&nom)
                .add_filter("PDF", &["pdf"]);
            if let Some(d) = telechargements {
                boite = boite.set_directory(d);
            }
            boite.blocking_save_file()
        })
        .await
        .map_err(|e| e.to_string())?
    };
    let Some(choisi) = choisi else {
        return Ok(Vec::new());
    };
    let dest = choisi
        .into_path()
        .map_err(|e| format!("destination illisible : {e}"))?
        .to_string_lossy()
        .to_string();
    state.cancel_export.store(false, Ordering::Relaxed);
    let flag = state.cancel_export.clone();
    tauri::async_runtime::spawn_blocking(move || -> Result<Vec<String>, String> {
        let interior = Path::new(&dest);
        booklibre_core::log::line(&format!("export 300 dpi, profil {}", profil.id));
        booklibre_core::render_print_pdf(
            &dir,
            profil,
            interior,
            &|line| {
                let _ = app.emit("export:progress", line);
            },
            &move || flag.load(Ordering::Relaxed),
        )
        .map_err(|e| {
            booklibre_core::log::line(&format!("export en échec : {e:#}"));
            format!("{e:#}")
        })?;
        let mut written = vec![dest.clone()];

        if profil.fichiers == booklibre_core::printer::Fichiers::Deux {
            let _ = app.emit("export:progress", "cover: couverture");
            let stem = interior
                .file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_else(|| "album".into());
            let cover = interior.with_file_name(format!("{stem}-couverture.pdf"));
            // Sous le bac à sable, le dialogue n'a ouvert que le fichier de
            // l'intérieur : la couverture d'à côté serait refusée. Elle a donc
            // son propre dialogue, qui propose le même dossier et le même nom.
            #[cfg(all(target_os = "macos", feature = "mas"))]
            let cover = {
                use tauri_plugin_dialog::DialogExt;
                let mut boite = app
                    .dialog()
                    .file()
                    .set_title("Enregistrer la couverture")
                    .set_file_name(cover.file_name().unwrap_or_default().to_string_lossy())
                    .add_filter("PDF", &["pdf"]);
                if let Some(d) = cover.parent() {
                    boite = boite.set_directory(d);
                }
                match boite.blocking_save_file().map(|c| c.into_path()) {
                    Some(Ok(c)) => c,
                    // L'intérieur est posé ; renoncer à la couverture le dit.
                    Some(Err(e)) => {
                        return Err(format!("couverture : destination illisible : {e}"))
                    }
                    None => {
                        booklibre_core::log::line("couverture : enregistrement abandonné");
                        return Ok(written);
                    }
                }
            };
            booklibre_core::cover::render_cover_pdf(&dir, profil, &cover).map_err(|e| {
                booklibre_core::log::line(&format!("couverture en échec : {e:#}"));
                format!("couverture : {e:#}")
            })?;
            written.push(cover.to_string_lossy().to_string());
        }
        booklibre_core::log::line("export terminé");
        Ok(written)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Ce que « Préparer » rend à la fenêtre : le nom du dossier (jamais son
/// chemin), les fichiers posés et le prévol relu sur eux.
#[derive(Serialize)]
struct Preparation {
    dossier: String,
    fichiers: Vec<String>,
    rapport: booklibre_core::prevol::PrevolReport,
    /// Préparé par « Faire imprimer » : le parcours de commande s'ouvre de
    /// lui-même.
    commande: bool,
}

/// La boîte native qui choisit un dossier, ouverte sur les Téléchargements ;
/// `None` quand on la ferme.
#[cfg(desktop)]
async fn choisir_un_dossier(
    app: &tauri::AppHandle,
    titre: String,
) -> Result<Option<PathBuf>, String> {
    use tauri_plugin_dialog::DialogExt;
    let telechargements = app.path().download_dir().ok();
    let app = app.clone();
    let choisi = tauri::async_runtime::spawn_blocking(move || {
        let mut boite = app.dialog().file().set_title(&titre);
        if let Some(d) = telechargements {
            boite = boite.set_directory(d);
        }
        boite.blocking_pick_folder()
    })
    .await
    .map_err(|e| e.to_string())?;
    choisi
        .map(|c| {
            c.into_path()
                .map_err(|e| format!("dossier illisible : {e}"))
        })
        .transpose()
}

/// Le greffon de dialogue ne choisit pas de dossier sur l'iPhone ; l'export
/// y passera par la feuille de partage (i5).
#[cfg(mobile)]
async fn choisir_un_dossier(
    _app: &tauri::AppHandle,
    _titre: String,
) -> Result<Option<PathBuf>, String> {
    Err("préparer un dossier : pas encore sur l'iPhone".into())
}

/// Prépare le dossier de la commande : la boîte native choisit un dossier,
/// l'app y crée `<Titre> – <Imprimeur>` et y écrit l'intérieur, la
/// couverture, leur `export.json` et `fiche.txt` (`export::preparer`, la
/// même fonction que `--preparer`), puis relit le prévol sur ces fichiers et
/// ouvre le dossier dans le Finder. Vide quand la boîte est fermée.
///
/// Comme `export_pdf`, la destination se demande ici et jamais au front :
/// rien de ce que la fenêtre envoie ne devient un chemin.
#[tauri::command]
async fn preparer_dossier(
    app: tauri::AppHandle,
    titre: String,
    profil: String,
    state: State<'_, AppState>,
) -> Result<Option<Preparation>, String> {
    let dir = {
        let guard = state.open.lock().unwrap();
        guard.as_ref().ok_or("aucun album ouvert")?.dir.clone()
    };
    let profil = printer_profile(&profil)?;
    let nom = nom_du_dossier_prepare(&titre, profil.nom);
    let titre_boite = format!("Où préparer le dossier pour {}", profil.nom);
    let Some(choisi) = choisir_un_dossier(&app, titre_boite).await? else {
        return Ok(None);
    };
    let dest = choisi.join(&nom);
    let p = preparer_dans(&app, &state, dir, profil, dest.clone(), nom, false).await?;
    // Le dossier s'ouvre de lui-même : c'est là que la personne va prendre
    // les deux fichiers pour la commande. Un échec d'ouverture ne défait pas
    // ce qui est écrit.
    let _ = ouvrir_dossier(&dest);
    Ok(Some(p))
}

/// « Faire imprimer » (A1) : le même dossier que `preparer_dossier`, pour
/// Cloudprinter, sans boîte et sans Finder. Il s'écrit dans
/// `<données>/commandes/<Titre> – Cloudprinter`, qui remplace la préparation
/// précédente (`dossier_pour_commande`) ; le chemin reste dans `AppState`,
/// où Commander et « Montrer le dossier » le prennent, et la fenêtre n'en
/// reçoit que le nom.
#[tauri::command]
async fn preparer_pour_commande(
    app: tauri::AppHandle,
    titre: String,
    state: State<'_, AppState>,
) -> Result<Preparation, String> {
    let dir = {
        let guard = state.open.lock().unwrap();
        guard.as_ref().ok_or("aucun album ouvert")?.dir.clone()
    };
    let profil = printer_profile("cloudprinter")?;
    let donnees = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("dossier de données introuvable : {e}"))?;
    let dest = dossier_pour_commande(&donnees, &titre, profil.nom)?;
    let nom = nom_du_dossier_prepare(&titre, profil.nom);
    preparer_dans(&app, &state, dir, profil, dest, nom, true).await
}

/// Où « Faire imprimer » écrit : `<données>/commandes/<nom>`, après avoir
/// vidé `commandes` de toute préparation d'avant. Une seule à la fois, parce
/// qu'une préparation pèse le poids des photographies à 300 dpi et que
/// personne ne vient jamais faire le ménage dans le dossier de données.
/// Le nom ne peut pas sortir de `commandes` : `nom_propre` remplace les
/// séparateurs, et le suffixe de l'imprimeur interdit `.` et `..` ; on le
/// vérifie quand même avant d'effacer quoi que ce soit.
fn dossier_pour_commande(donnees: &Path, titre: &str, imprimeur: &str) -> Result<PathBuf, String> {
    let nom = nom_du_dossier_prepare(titre, imprimeur);
    let mut parts = Path::new(&nom).components();
    if !matches!(
        (parts.next(), parts.next()),
        (Some(std::path::Component::Normal(_)), None)
    ) {
        return Err(format!("nom de dossier refusé : {nom}"));
    }
    let commandes = donnees.join("commandes");
    match std::fs::remove_dir_all(&commandes) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(format!("préparation précédente : {e}")),
    }
    std::fs::create_dir_all(&commandes)
        .map_err(|e| format!("création de {} : {e}", commandes.display()))?;
    Ok(commandes.join(nom))
}

/// Ce que les deux préparations partagent : `export::preparer` dans `dest`,
/// la progression en `export:progress`, puis le dossier retenu dans
/// `AppState` pour Commander et « Montrer le dossier ».
async fn preparer_dans(
    app: &tauri::AppHandle,
    state: &State<'_, AppState>,
    dir: PathBuf,
    profil: &'static booklibre_core::printer::PrinterProfile,
    dest: PathBuf,
    nom: String,
    commande: bool,
) -> Result<Preparation, String> {
    state.cancel_export.store(false, Ordering::Relaxed);
    let flag = state.cancel_export.clone();
    let emetteur = app.clone();
    let ecrit = dest.clone();
    let p = tauri::async_runtime::spawn_blocking(move || {
        booklibre_core::log::line(&format!("préparation du dossier, profil {}", profil.id));
        booklibre_core::export::preparer(
            &dir,
            profil,
            &ecrit,
            &|line| {
                let _ = emetteur.emit("export:progress", line);
            },
            &move || flag.load(Ordering::Relaxed),
        )
        .map_err(|e| {
            booklibre_core::log::line(&format!("préparation en échec : {e:#}"));
            format!("{e:#}")
        })
    })
    .await
    .map_err(|e| e.to_string())??;
    booklibre_core::log::line("dossier préparé");
    let fiche = &p.rapport.fiche;
    *state.prepare.lock().unwrap() = Some(Prepare {
        dossier: dest.clone(),
        format: booklibre_core::format::nom(booklibre_core::model::Size {
            w: fiche.format_page_mm[0],
            h: fiche.format_page_mm[1],
        }),
        pages: u32::try_from(fiche.pages_fichier).unwrap_or(0),
        ok: p.rapport.ok,
        vendu: fiche.produit.is_some(),
        papier: profil.commande.map(|c| c.papier),
        acquittement: p.rapport.acquittement.clone(),
    });
    *state.envoi.lock().unwrap() = None;
    Ok(Preparation {
        dossier: nom,
        fichiers: p.fichiers,
        rapport: p.rapport,
        commande,
    })
}

/// Rouvre le dernier dossier préparé. Le chemin est celui que l'app a écrit,
/// jamais un que la fenêtre envoie.
#[tauri::command]
fn montrer_dossier_prepare(state: State<'_, AppState>) -> Result<(), String> {
    let dest = state
        .prepare
        .lock()
        .unwrap()
        .clone()
        .ok_or("aucun dossier préparé")?;
    ouvrir_dossier(&dest.dossier)
}

/// Ouvre un dossier dans le gestionnaire de fichiers du système.
fn ouvrir_dossier(dir: &Path) -> Result<(), String> {
    #[cfg(all(target_os = "macos", feature = "mas"))]
    let run = signet::bureau::ouvrir_dossier(dir);
    #[cfg(all(target_os = "macos", not(feature = "mas")))]
    let run = std::process::Command::new("open")
        .arg(dir)
        .spawn()
        .map(|_| ());
    #[cfg(target_os = "windows")]
    let run = std::process::Command::new("explorer")
        .arg(dir)
        .spawn()
        .map(|_| ());
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let run = std::process::Command::new("xdg-open")
        .arg(dir)
        .spawn()
        .map(|_| ());
    run.map_err(|e| format!("ouverture du dossier : {e}"))
}

/// The composition paces the creation screen offers, each with the sentence
/// that describes it. From the engine, like the formats beside them.
#[derive(Serialize)]
struct DensitePreset {
    id: &'static str,
    nom: &'static str,
    about: &'static str,
    /// Photos per spread on average, for the estimate the screen shows.
    photos_par_planche: f64,
}

#[tauri::command]
fn list_densities() -> Vec<DensitePreset> {
    booklibre_core::layout::Densite::offertes()
        .iter()
        .copied()
        .map(|d| DensitePreset {
            id: d.id(),
            nom: d.nom(),
            about: d.about(),
            photos_par_planche: d.photos_per_spread_x10() as f64 / 10.0,
        })
        .collect()
}

/// The printer profiles, as data, for the destination screen. Straight from
/// the engine: the window never carries a second copy of a supplier's specs.
#[tauri::command]
fn list_printers() -> &'static [booklibre_core::printer::PrinterProfile] {
    booklibre_core::printer::PrinterProfile::tous()
}

fn printer_profile(id: &str) -> Result<&'static booklibre_core::printer::PrinterProfile, String> {
    booklibre_core::printer::PrinterProfile::par_id(id)
        .ok_or_else(|| format!("profil imprimeur inconnu : {id}"))
}

/// What the report panel cannot know by itself: version, platform, the
/// scrubbed log tail and the audit counters of the open album. Everything is
/// gathered here and shown in full before the user sends anything; nothing
/// leaves the machine from this command.
#[derive(Serialize)]
struct ReportData {
    version: String,
    os: String,
    /// Last log lines, paths already reduced to file names at write time.
    log: String,
    /// None without an album, or when the audit itself fails: the report
    /// says so instead of blocking the channel.
    audit: Option<booklibre_core::audit::AuditReport>,
}

/// Gather the raw material of a problem report. The audit reopens every
/// original to measure resolution, seconds on a big album: off the main
/// thread, like the renders.
#[tauri::command]
async fn report_data(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<ReportData, String> {
    let dir = state.open.lock().unwrap().as_ref().map(|o| o.dir.clone());
    let audit = match dir {
        Some(d) => tauri::async_runtime::spawn_blocking(move || {
            booklibre_core::audit::audit(&d)
                .map_err(|e| {
                    booklibre_core::log::line(&format!("audit du rapport en échec : {e:#}"))
                })
                .ok()
        })
        .await
        .map_err(|e| e.to_string())?,
        None => None,
    };
    Ok(rapport(app.package_info().version.to_string(), audit))
}

/// Le matériau du rapport, hors Tauri pour qu'un test le bâtisse.
fn rapport(version: String, audit: Option<booklibre_core::audit::AuditReport>) -> ReportData {
    ReportData {
        version,
        os: format!("{} ({})", std::env::consts::OS, std::env::consts::ARCH),
        log: booklibre_core::log::extrait(30),
        audit,
    }
}

/// Open the pre-filled issue form in the user's browser. The one URL this
/// can ever open is the repo's issue page: the report channel must not be
/// able to become a generic link-opener.
#[tauri::command]
fn open_report_url(url: String) -> Result<(), String> {
    url_de_rapport(&url)?;
    navigateur(&url)
}

/// La page de confidentialité du site, la seule adresse que ce bouton ouvre.
const CONFIDENTIALITE: &str = "https://booklibre.app/privacy/";

/// « Confidentialité », dans À propos : la page qui dit ce que l'app fait
/// de vos données, c'est-à-dire rien. Une adresse fixe, jamais une que la
/// fenêtre envoie.
#[tauri::command]
fn ouvrir_confidentialite() -> Result<(), String> {
    navigateur(CONFIDENTIALITE)
}

/// Hands a URL its guard has already accepted to the system browser.
fn navigateur(url: &str) -> Result<(), String> {
    #[cfg(all(target_os = "macos", feature = "mas"))]
    let run = signet::bureau::ouvrir_url(url);
    #[cfg(all(target_os = "macos", not(feature = "mas")))]
    let run = std::process::Command::new("open")
        .arg(url)
        .spawn()
        .map(|_| ());
    // Never through `cmd /C start`: cmd reads `&` as a command separator,
    // and `std` only quotes an argument that carries a space or is empty —
    // so an issue URL, which is nothing but `&`-separated parameters, was
    // cut at its first one (the form opened empty on Windows, the whole
    // diagnostic gone) and anything after it would have run. rundll32 takes
    // the URL as one argument and hands it to the default browser, no shell
    // in between.
    #[cfg(target_os = "windows")]
    let run = std::process::Command::new("rundll32")
        .args(["url.dll,FileProtocolHandler", url])
        .spawn()
        .map(|_| ());
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let run = std::process::Command::new("xdg-open")
        .arg(url)
        .spawn()
        .map(|_| ());
    run.map_err(|e| format!("ouverture du navigateur : {e}"))
}

/// The one shape of URL the report channel may open: the repo's issue form,
/// followed by a query string made only of what `URLSearchParams` writes.
/// A closed set rather than a prefix — the prefix let the whole suffix
/// through, and the suffix is exactly what reaches a process spawn.
fn url_de_rapport(url: &str) -> Result<(), String> {
    const BASE: &str = "https://github.com/alexis-morain/booklibre/issues/new";
    let reste = url
        .strip_prefix(BASE)
        .ok_or_else(|| format!("URL hors du dépôt : {url}"))?;
    let requete = match reste {
        "" => return Ok(()),
        r => r
            .strip_prefix('?')
            .ok_or_else(|| format!("URL hors du formulaire : {url}"))?,
    };
    // `URLSearchParams` : lettres, chiffres, `*-._`, `%XX`, `+`, et `&`/`=`
    // entre les paires. Rien d'autre n'a de raison d'être là.
    let permis = |c: char| c.is_ascii_alphanumeric() || "*-._%+&=".contains(c);
    if let Some(c) = requete.chars().find(|c| !permis(*c)) {
        return Err(format!("caractère refusé dans l'URL du rapport : {c:?}"));
    }
    Ok(())
}

// ---- Commander, par le relais (S-s3) ---------------------------------------
//
// Tout appel au relais part d'ici, jamais du webview : la CSP `connect-src`
// reste à `'self'` et `ipc:`. Le secret de chaque intention reste dans
// `commande.json` ; la fenêtre ne reçoit qu'identifiant, mode, état et
// dernier code, plus la grille des prix.

/// Le dossier de données de l'app, où vit `commande.json`.
fn donnees(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_data_dir()
        .map_err(|e| format!("dossier de données introuvable : {e}"))
}

/// L'adresse compilée du relais, ou le refus : un build de release n'en
/// porte aucune sans `BOOKLIBRE_RELAIS_REEL` ni `BOOKLIBRE_RELAIS_SANDBOX` à la
/// compilation.
fn relais_url() -> Result<&'static str, String> {
    booklibre_core::relais::RELAIS_URL.ok_or_else(|| "aucun relais dans ce build".to_string())
}

/// Les pays ouverts à la commande. `None` sans relais compilé : c'est ce qui
/// fait que Commander ne s'affiche pas, sans un appel réseau.
#[tauri::command]
async fn relais_pays() -> Result<Option<Vec<booklibre_core::relais::Pays>>, String> {
    let Some(base) = booklibre_core::relais::RELAIS_URL else {
        return Ok(None);
    };
    tauri::async_runtime::spawn_blocking(move || {
        let reseau = booklibre_core::relais::Reseau::default();
        booklibre_core::relais::Relais {
            base,
            transport: &reseau,
        }
        .pays()
        .map(Some)
        .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// La liste d'attente hors de France : une adresse et un pays que le relais
/// n'ouvre pas encore. Le refus est un mot (`relais::code_d_attente`) que la
/// fenêtre traduit. Dans l'édition App Store aussi, comme Commander (C-s1) ;
/// sans relais compilé, rien ne part.
#[tauri::command]
async fn relais_attente(email: String, pays: String, langue: String) -> Result<(), String> {
    let Some(base) = booklibre_core::relais::RELAIS_URL else {
        return Err("reseau".to_string());
    };
    tauri::async_runtime::spawn_blocking(move || {
        let reseau = booklibre_core::relais::Reseau::default();
        booklibre_core::relais::Relais {
            base,
            transport: &reseau,
        }
        .liste_attente(&email, &pays, &langue)
        .map_err(|e| booklibre_core::relais::code_d_attente(&e).to_string())
    })
    .await
    .map_err(|_| "reseau".to_string())?
}

// ---- Les tarifs, pendant la construction (1.1-f) ---------------------------
//
// Un GET nu vers le Worker des tarifs, parti d'ici comme les appels au relais.
// La fenêtre ne l'appelle qu'après « Par Booklibre » (`impression.ts`) ; la
// version App Store n'a ni la question ni l'appel, et le binaire n'en porte
// pas l'adresse (`mas.sh` le vérifie).

/// Ce build sait-il lire des tarifs ? Sans réseau : c'est ce qui décide si la
/// question « Comment l'imprimer ? » se pose.
#[tauri::command]
fn tarifs_offerts() -> bool {
    #[cfg(feature = "mas")]
    return false;
    #[cfg(not(feature = "mas"))]
    booklibre_core::tarifs::TARIFS_URL.is_some()
}

/// La table des tarifs, ou `None` sans Worker compilé. Une panne, un refus ou
/// un instantané périmé sont des erreurs : la fenêtre n'affiche alors aucun
/// prix.
#[tauri::command]
async fn tarifs_lire() -> Result<Option<booklibre_core::tarifs::Tarifs>, String> {
    #[cfg(feature = "mas")]
    return Ok(None);
    #[cfg(not(feature = "mas"))]
    {
        let Some(base) = booklibre_core::tarifs::TARIFS_URL else {
            return Ok(None);
        };
        tauri::async_runtime::spawn_blocking(move || {
            let maintenant = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_secs() as i64);
            let reseau = booklibre_core::relais::Reseau::default();
            booklibre_core::tarifs::lire(base, &reseau, maintenant)
                .map(Some)
                .map_err(|e| e.to_string())
        })
        .await
        .map_err(|e| e.to_string())?
    }
}

/// Ce que la fenêtre reçoit d'une intention créée : la grille des prix, pas
/// le secret, pas les URL de dépôt.
#[derive(Serialize)]
struct Offre {
    id: String,
    mode: booklibre_core::relais::Mode,
    grille: Vec<booklibre_core::relais::Niveau>,
    expire: String,
}

/// Ouvre une intention pour le dossier préparé : les MD5 et tailles de ses
/// deux fichiers, le pays, puis la grille des prix du relais. L'identifiant
/// et le secret vont dans `commande.json` avant tout autre geste.
///
/// `acquitte` est la case qui nomme les pages sous le plancher (1.1-c) : la
/// fenêtre n'envoie que ce booléen. Les pages viennent du rapport relu sur le
/// dossier préparé, l'heure d'ici ; sans case, des pages sous le plancher
/// refusent la commande avant le réseau.
#[tauri::command]
async fn relais_creer(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    pays: String,
    etat_region: Option<String>,
    acquitte: bool,
) -> Result<Offre, String> {
    use booklibre_core::relais::{
        acquittement_pour, coche_le_maintenant, Demande, Relais, Reseau, SEUIL_PPI,
    };
    let base = relais_url()?;
    let p = state
        .prepare
        .lock()
        .unwrap()
        .clone()
        .ok_or("aucun dossier préparé")?;
    if !p.ok {
        return Err("le contrôle relu sur le dossier préparé n'est pas vert".into());
    }
    if !p.vendu {
        return Err(
            "ce format ne se commande pas : l'imprimeur n'a aucun produit à ses cotes".into(),
        );
    }
    let acquittement =
        acquittement_pour(&p.acquittement, SEUIL_PPI, acquitte, &coche_le_maintenant())
            .map_err(|e| e.to_string())?;
    let dir = donnees(&app)?;
    let dossier = p.dossier.clone();
    let (demande, intention) = tauri::async_runtime::spawn_blocking(move || {
        let mut d =
            Demande::du_dossier(&p.dossier, p.papier, &p.format, p.pages, &pays, etat_region)
                .map_err(|e| e.to_string())?;
        d.acquittement = acquittement;
        let reseau = Reseau::default();
        let i = Relais {
            base,
            transport: &reseau,
        }
        .creer(&d)
        .map_err(|e| e.to_string())?;
        Ok::<_, String>((d, i))
    })
    .await
    .map_err(|e| e.to_string())??;
    let gardee = commande::IntentionGardee {
        id: intention.id.clone(),
        secret: intention.secret.clone(),
        mode: intention.mode,
        date: chrono_jour(),
        etat: "attente_fichiers".into(),
        dernier_code: None,
        niveau: None,
    };
    commande::modifier(&state.stock, &dir, |s| {
        s.intentions.push(gardee);
        Ok(())
    })?;
    commande::journal(commande::Evenement::IntentionCreee);
    *state.envoi.lock().unwrap() = Some(EnvoiTenu {
        id: intention.id.clone(),
        dossier,
        demande,
        televersements: intention.televersements,
    });
    Ok(Offre {
        id: intention.id,
        mode: intention.mode,
        grille: intention.grille,
        expire: intention.expire,
    })
}

/// Le jour local, `AAAA-MM-JJ`.
fn chrono_jour() -> String {
    booklibre_core::chrono::Local::now()
        .format("%Y-%m-%d")
        .to_string()
}

/// Ce que l'écran reçoit pendant l'envoi : le fichier, les octets partis, le
/// total.
#[derive(Clone, Serialize)]
struct Progres {
    fichier: booklibre_core::relais::Quel,
    envoyes: u64,
    total: u64,
}

/// Envoie les deux PDF de l'intention `id` (le gros d'abord, la progression
/// par l'événement `relais:progres`), puis demande au relais de les vérifier
/// et de les figer. Un échec laisse l'intention tenue : on peut réessayer
/// tant que ses URL de dépôt vivent. Un second appel pour la même intention,
/// pendant le premier, rend `envoi_en_cours` sans rien toucher.
#[tauri::command]
async fn relais_envoyer(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> Result<commande::IntentionVue, String> {
    use booklibre_core::relais::{envoyer, Relais, Reseau};
    let base = relais_url()?;
    let dir = donnees(&app)?;
    let Some(_jeton) = state.envois.prendre(&id) else {
        return Err("envoi_en_cours".into());
    };
    let secret = commande::Stock::lire(&dir)?.trouver(&id)?.secret.clone();
    let tenu = {
        let mut g = state.envoi.lock().unwrap();
        match g.take() {
            Some(t) if t.id == id => t,
            autre => {
                *g = autre;
                return Err("aucun envoi en cours pour cette commande".into());
            }
        }
    };
    let emetteur = app.clone();
    let (tenu, issue) = tauri::async_runtime::spawn_blocking(move || {
        let reseau = Reseau::default();
        let issue = envoyer(
            &reseau,
            &tenu.televersements,
            &tenu.dossier,
            &tenu.demande,
            &|fichier, envoyes, total| {
                let _ = emetteur.emit(
                    "relais:progres",
                    Progres {
                        fichier,
                        envoyes,
                        total,
                    },
                );
            },
        )
        .and_then(|()| {
            Relais {
                base,
                transport: &reseau,
            }
            .fichiers(&tenu.id, &secret)
        });
        (tenu, issue)
    })
    .await
    .map_err(|e| e.to_string())?;
    let etat = match issue {
        Ok(etat) => etat,
        Err(e) => {
            commande::journal(commande::Evenement::EnvoiEchoue);
            *state.envoi.lock().unwrap() = Some(tenu);
            return Err(e.to_string());
        }
    };
    commande::journal(commande::Evenement::FichiersEnvoyes);
    commande::modifier(&state.stock, &dir, |s| {
        s.poser(&id, &etat, None);
        vue_de(s, &id)
    })
}

fn vue_de(s: &commande::Stock, id: &str) -> Result<commande::IntentionVue, String> {
    s.vue(booklibre_core::relais::RELAIS_MODE)
        .into_iter()
        .find(|v| v.id == id)
        .ok_or_else(|| "commande inconnue".to_string())
}

/// Garde le niveau d'expédition choisi pour l'intention `id`, dès le choix :
/// la liste rouvre le paiement avec lui.
#[tauri::command]
fn relais_niveau(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    id: String,
    niveau: String,
) -> Result<(), String> {
    commande::modifier(&state.stock, &donnees(&app)?, |s| {
        let i = s
            .intentions
            .iter_mut()
            .find(|i| i.id == id)
            .ok_or("commande inconnue")?;
        i.niveau = Some(niveau);
        Ok(())
    })
}

/// « Abandonner » l'intention `id` : le relais l'abandonne d'abord (il expire
/// chez Stripe toute session ouverte), et l'oubli n'a lieu que sur son 200 ou
/// son 404 (`commande::abandonner`). Rend la liste, ou le code du refus.
#[tauri::command]
async fn relais_oublier(
    app: tauri::AppHandle,
    id: String,
) -> Result<Vec<commande::IntentionVue>, String> {
    use booklibre_core::relais::{Relais, Reseau, RELAIS_MODE};
    let base = relais_url()?;
    let dir = donnees(&app)?;
    let app2 = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let state = app2.state::<AppState>();
        let reseau = Reseau::default();
        let relais = Relais {
            base,
            transport: &reseau,
        };
        commande::abandonner(
            &state.stock,
            &dir,
            &relais,
            RELAIS_MODE,
            &state.envois,
            &state.abandons,
            &id,
        )
        .map_err(|e| e.to_string())?;
        Ok(commande::Stock::lire(&dir)?.vue(RELAIS_MODE))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Ouvre le paiement de l'intention `id` au niveau choisi : le relais crée
/// la session Checkout, et son URL va au navigateur du système, sans passer
/// par la fenêtre, après sa garde (condition 33). Pas de plugin opener.
#[tauri::command]
async fn ouvrir_paiement(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    id: String,
    niveau: String,
) -> Result<(), String> {
    use booklibre_core::relais::{Relais, Reseau};
    let base = relais_url()?;
    let i = commande::modifier(&state.stock, &donnees(&app)?, |s| {
        let i = s
            .intentions
            .iter_mut()
            .find(|i| i.id == id)
            .ok_or("commande inconnue")?;
        i.niveau = Some(niveau.clone());
        Ok(i.clone())
    })?;
    let url = tauri::async_runtime::spawn_blocking(move || {
        let reseau = Reseau::default();
        Relais {
            base,
            transport: &reseau,
        }
        .paiement(&i.id, &i.secret, &niveau)
        .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())??;
    ouvrir_si_paiement(&url, navigateur)
}

/// La garde, puis l'ouverture : rien ne s'ouvre quand l'URL est refusée.
fn ouvrir_si_paiement(
    url: &str,
    ouvrir: impl FnOnce(&str) -> Result<(), String>,
) -> Result<(), String> {
    if let Err(e) = url_de_paiement(url) {
        commande::journal(commande::Evenement::PaiementRefuse);
        return Err(e);
    }
    ouvrir(url)?;
    commande::journal(commande::Evenement::PaiementOuvert);
    Ok(())
}

/// The one shape of URL the payment may open: a Stripe Checkout page, over
/// https, on that exact host, no credentials, no port. A prefix that ends on
/// the slash after the host is what makes `checkout.stripe.com.exemple.fr`,
/// `checkout.stripe.com:8443` and `checkout.stripe.com@ailleurs` all fail.
/// The rest is the closed set of characters a Checkout URL carries, because
/// the whole string reaches a process spawn. The message never quotes the
/// URL: a session URL is a payment page someone else could open.
fn url_de_paiement(url: &str) -> Result<(), String> {
    const BASE: &str = "https://checkout.stripe.com/";
    let reste = url
        .strip_prefix(BASE)
        .ok_or("adresse de paiement hors de Stripe Checkout")?;
    let permis = |c: char| c.is_ascii_alphanumeric() || "-._~/?#&=%+".contains(c);
    if reste.is_empty() || !reste.chars().all(permis) {
        return Err("caractère refusé dans l'adresse de paiement".into());
    }
    Ok(())
}

/// Ce qu'une relecture rend : les intentions, et la première erreur.
#[derive(Serialize)]
struct Relu {
    intentions: Vec<commande::IntentionVue>,
    erreur: Option<String>,
}

/// Relit au relais l'état de l'intention `id`, ou de toutes celles qui
/// peuvent encore bouger, et le garde. À l'ouverture d'Envoi, et toutes les
/// cinq secondes pendant qu'un paiement attend.
#[tauri::command]
async fn relais_relire(app: tauri::AppHandle, id: Option<String>) -> Result<Relu, String> {
    use booklibre_core::relais::{Relais, Reseau, RELAIS_MODE};
    let dir = donnees(&app)?;
    let Some(base) = booklibre_core::relais::RELAIS_URL else {
        return Ok(Relu {
            intentions: vec![],
            erreur: None,
        });
    };
    let app2 = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let state = app2.state::<AppState>();
        let reseau = Reseau::default();
        let relais = Relais {
            base,
            transport: &reseau,
        };
        let erreur = commande::relire(&state.stock, &dir, &relais, RELAIS_MODE, id.as_deref())?;
        Ok(Relu {
            intentions: commande::Stock::lire(&dir)?.vue(RELAIS_MODE),
            erreur,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Annule la commande `id`. Trop tard, l'erreur porte `trop_tard`, que
/// l'écran dit avec sa phrase ; l'état est relu dans tous les cas.
#[tauri::command]
async fn relais_annuler(app: tauri::AppHandle, id: String) -> Result<Relu, String> {
    use booklibre_core::relais::{Relais, Reseau};
    let base = relais_url()?;
    let dir = donnees(&app)?;
    let i = commande::Stock::lire(&dir)?.trouver(&id)?.clone();
    commande::journal(commande::Evenement::Annulee);
    let issue = tauri::async_runtime::spawn_blocking(move || {
        let reseau = Reseau::default();
        Relais {
            base,
            transport: &reseau,
        }
        .annuler(&i.id, &i.secret)
    })
    .await
    .map_err(|e| e.to_string())?;
    let relu = relais_relire(app, Some(id)).await?;
    match issue {
        Ok(_) => Ok(relu),
        Err(e) => Err(e.to_string()),
    }
}

/// What the About screen shows: the version, the licence, and the three
/// assets that travel inside the binary under someone else's terms.
///
/// The GeoNames line is an obligation, not a courtesy: CC BY 4.0 grants the
/// right to redistribute on the sole condition that the source is credited,
/// so an attribution dropped by inattention is a licence violation.
#[derive(Serialize)]
struct AboutData {
    version: String,
    /// Third-party notices, generated from Cargo.lock and package-lock.json
    /// and embedded in the binary. Empty when the file was not generated.
    notices: String,
}

/// The notices, generated at build time by `scripts/notices.sh` from
/// `Cargo.lock` and `package-lock.json`, and embedded here so the About
/// screen works with no network and no files beside the app.
const NOTICES: &str = include_str!("../notices.md");

#[tauri::command]
fn about_data(app: tauri::AppHandle) -> AboutData {
    AboutData {
        version: app.package_info().version.to_string(),
        notices: NOTICES.to_string(),
    }
}

/// Le nom de l'aperçu de l'intérieur, posé à côté d'`album.json`. Sa
/// livraison s'appelle `album-print.pdf` : l'intérieur sépare les deux depuis
/// toujours.
const APERCU_INTERIEUR: &str = "album.pdf";

/// Le nom de l'aperçu de la couverture. La couverture était le seul endroit du
/// projet où l'aperçu écrivait sous le nom de la livraison, et ça se payait
/// deux fois : le prévol refusait une feuille que personne n'avait demandé à
/// exporter, et une couverture d'aperçu pouvait partir à la presse sous le nom
/// de la commande. `album-cover.apercu.pdf` est le style de la maison pour un
/// fichier qualifié, comme `album.origin.json` ou `album.json.bak`. Il vit
/// dans le moteur, que la CLI du harnais (`--cover --apercu`) écrit aussi.
use booklibre_core::export::APERCU_COUVERTURE;

/// Le nom de la livraison de la couverture, celui que `--cover` écrit et que
/// le prévol juge (`prevol::FichiersPoses::lire`). Il n'est nommé ici que pour
/// une raison : interdire à l'aperçu de le reprendre, et le test le tient.
#[cfg(test)]
const LIVRAISON_COUVERTURE: &str = "album-cover.pdf";

/// La traduction des deux mots de l'aperçu fidèle en noms de fichiers.
///
/// **Sa jumelle est dans `crates/booklibre-app/vite.config.ts`**, middleware
/// `/__dev/pdf`, qui refait la même traduction pour le serveur de dev. Les
/// deux se lisent ensemble : une seule qui bougerait ferait mentir l'aperçu du
/// harnais sans qu'aucun test le voie.
///
/// `quoi` est un jeu fermé de deux mots, jamais un chemin : ni cette commande
/// ni son harnais ne doivent pouvoir devenir un lecteur de fichiers pointé sur
/// n'importe quoi du disque.
fn nom_apercu(quoi: &str) -> Option<&'static str> {
    match quoi {
        "album" => Some(APERCU_INTERIEUR),
        "couverture" => Some(APERCU_COUVERTURE),
        _ => None,
    }
}

/// Raw bytes of one of the album's own PDFs, for the faithful preview. The
/// editor draws in the DOM and the press reads a PDF; those two can never be
/// identical by construction, so the preview reads the PDF itself.
#[tauri::command]
fn album_pdf_bytes(
    quoi: String,
    state: State<'_, AppState>,
) -> Result<tauri::ipc::Response, String> {
    let nom = nom_apercu(&quoi).ok_or_else(|| format!("aperçu inconnu : {quoi}"))?;
    let dir = {
        let guard = state.open.lock().unwrap();
        guard.as_ref().ok_or("aucun album ouvert")?.dir.clone()
    };
    let data = std::fs::read(dir.join(nom))
        .map_err(|e| format!("{nom} illisible : {e}. Régénérez l’aperçu."))?;
    Ok(tauri::ipc::Response::new(data))
}

/// Render the flat cover sheet into the album folder, for the faithful
/// preview of the cover. Same renderer the export uses, same profile: what
/// the screen shows is the sheet the supplier would receive.
///
/// Il écrit **l'aperçu** ([`APERCU_COUVERTURE`]), jamais la livraison : un
/// aperçu change de profil au gré de qui regarde, et le prévol ne juge que ce
/// qu'on envoie.
#[tauri::command]
async fn render_cover_preview(
    profil: String,
    state: State<'_, AppState>,
) -> Result<String, String> {
    let dir = {
        let guard = state.open.lock().unwrap();
        guard.as_ref().ok_or("aucun album ouvert")?.dir.clone()
    };
    let profil = printer_profile(&profil)?;
    tauri::async_runtime::spawn_blocking(move || {
        let out = dir.join(APERCU_COUVERTURE);
        booklibre_core::cover::render_cover_pdf(&dir, profil, &out)
    })
    .await
    .map_err(|e| e.to_string())?
    .map(|p| p.to_string_lossy().to_string())
    .map_err(|e| format!("{e:#}"))
}

/// The colophon page, built from the facts the album carries. `Ok(None)` on
/// an album composed before the page existed: it holds no facts, and the
/// Envoi screen offers nothing rather than inventing a page.
///
/// The version printed is the app's own, not the engine crate's: what the
/// reader of a book wants is the name on the About screen.
#[tauri::command]
fn colophon_spread(
    album: Album,
    langue: String,
    app: tauri::AppHandle,
) -> Result<Option<booklibre_core::model::Spread>, String> {
    let langue = langue_de(&langue)?;
    Ok(album.colophon.as_ref().map(|f| {
        booklibre_core::colophon::spread(
            f,
            album.trim_mm,
            booklibre_core::printer::GRAMMAGE_DEFAUT,
            &app.package_info().version.to_string(),
            langue,
        )
    }))
}

/// The half-title page, built from the same facts and from the title the book
/// wears right now, the cover's when it has one of its own. `Ok(None)` on an album composed before the facts
/// existed, like the colophon: nothing is invented after the fact.
///
/// The album travels from the front rather than being reread from disk: the
/// title the page prints is the one on screen, unsaved rename and all.
#[tauri::command]
fn garde_spread(
    album: Album,
    langue: String,
) -> Result<Option<booklibre_core::model::Spread>, String> {
    let langue = langue_de(&langue)?;
    let place = booklibre_core::garde::place(&booklibre_core::pdf::geometry(&album));
    let titre = booklibre_core::cover::titre_du_livre(&album).to_string();
    Ok(album
        .colophon
        .as_ref()
        .map(|f| booklibre_core::garde::spread(&titre, f, place, langue)))
}

/// The composer's own version of one spread, for « rendre à l'automatique ».
/// The lock has a way in and needed a way out: this is it. `Ok(None)` means
/// the spread was inserted by hand, nothing automatic ever proposed it; an
/// `Err` means the album predates `album.origin.json` and the front says so.
///
/// Nothing is written here. The front applies the returned spread through the
/// undo stack like any other edit, so the command is one ⌘Z away from undone.
/// The album travels from the front rather than being reread from disk: the
/// index the user clicked belongs to the album on screen, unsaved edits and
/// all, and matching against a stale file would give back the wrong spread.
#[tauri::command]
fn origin_spread(
    album: Album,
    index: usize,
    state: State<'_, AppState>,
) -> Result<Option<booklibre_core::model::Spread>, String> {
    let dir = {
        let guard = state.open.lock().unwrap();
        guard.as_ref().ok_or("aucun album ouvert")?.dir.clone()
    };
    let origine = booklibre_core::reprise::origine(&dir).map_err(|e| format!("{e:#}"))?;
    Ok(booklibre_core::reprise::spread_origine(
        &origine, &album, index,
    ))
}

/// One album folder as the storage panel shows it. The three weights are
/// separated because they are not equally expensive to lose: the cache
/// rebuilds itself on the next open, the preview PDF re-renders in seconds,
/// `album.json` is the user's work and nothing rebuilds it.
#[derive(Serialize)]
struct AlbumEntry {
    /// Folder name inside `albums`, the only handle the front ever sends back.
    id: String,
    title: String,
    /// Page format in millimetres, as the album carries it.
    format: Option<[f64; 2]>,
    spreads: Option<usize>,
    /// Last modification of the folder, seconds since the epoch.
    modified: Option<u64>,
    bytes_total: u64,
    bytes_thumbs: u64,
    bytes_pdf: u64,
    /// Set when `album.json` could not be read. The row still shows, with its
    /// weight and its deletion button: an unreadable album is precisely the
    /// one a user wants to get rid of.
    probleme: Option<String>,
}

#[derive(Serialize)]
struct StorageReport {
    /// The data directory itself, shown in full: it is the one path the user
    /// may need to type or reveal.
    dir: String,
    /// Everything under it, the log included, so the figure matches `du`.
    total: u64,
    albums: Vec<AlbumEntry>,
}

/// Bytes held by a directory tree. An unreadable entry counts as zero rather
/// than failing the whole walk: a storage panel that shows nothing because of
/// one bad permission would be worse than a figure slightly short.
fn dir_size(dir: &Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    entries
        .flatten()
        .map(|e| match e.file_type() {
            Ok(t) if t.is_dir() => dir_size(&e.path()),
            Ok(t) if t.is_file() => e.metadata().map(|m| m.len()).unwrap_or(0),
            _ => 0,
        })
        .sum()
}

fn albums_dir(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    albums_base(app)
}

fn modified_secs(path: &Path) -> Option<u64> {
    std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()
        .map(|d| d.as_secs())
}

fn album_entry(dir: &Path) -> AlbumEntry {
    let id = dir
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string();
    let bytes_thumbs = dir_size(&dir.join(".cache").join("thumbs"));
    let bytes_pdf = ["album.pdf", "album-print.pdf"]
        .iter()
        .filter_map(|n| std::fs::metadata(dir.join(n)).ok().map(|m| m.len()))
        .sum();
    let mut entry = AlbumEntry {
        title: id.clone(),
        id,
        format: None,
        spreads: None,
        modified: modified_secs(&dir.join("album.json")).or_else(|| modified_secs(dir)),
        bytes_total: dir_size(dir),
        bytes_thumbs,
        bytes_pdf,
        probleme: None,
    };
    match std::fs::read_to_string(dir.join("album.json"))
        .map_err(|e| e.to_string())
        .and_then(|t| serde_json::from_str::<Album>(&t).map_err(|e| e.to_string()))
    {
        Ok(album) => {
            if !album.title.trim().is_empty() {
                entry.title = album.title.clone();
            }
            entry.format = Some([album.trim_mm.w, album.trim_mm.h]);
            entry.spreads = Some(album.spreads.len());
        }
        Err(e) => entry.probleme = Some(format!("album.json illisible : {e}")),
    }
    entry
}

/// Every album the app has composed, heaviest first, with the weight of the
/// data directory as a whole. Nothing here ever looks at a photo folder: the
/// panel accounts for what the app itself wrote, and nothing else.
#[tauri::command]
async fn list_albums(app: tauri::AppHandle) -> Result<StorageReport, String> {
    let data = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("dossier de données introuvable : {e}"))?;
    let albums_root = albums_base(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        let mut albums: Vec<AlbumEntry> = std::fs::read_dir(&albums_root)
            .map(|entries| {
                entries
                    .flatten()
                    .filter(|e| e.file_type().map(|t| t.is_dir()).unwrap_or(false))
                    .map(|e| album_entry(&e.path()))
                    .collect()
            })
            .unwrap_or_default();
        albums.sort_by(|a, b| b.bytes_total.cmp(&a.bytes_total));
        // Sur l'iPhone, les albums vivent hors des données (Documents) :
        // le total les compte aussi.
        let a_part = if albums_root.starts_with(&data) {
            0
        } else {
            dir_size(&albums_root)
        };
        StorageReport {
            dir: data.to_string_lossy().to_string(),
            total: dir_size(&data) + a_part,
            albums,
        }
    })
    .await
    .map_err(|e| e.to_string())
}

/// Resolve an album id against its root, or refuse. Two guards here, the
/// third (the album is not the one open) belongs to the caller: the id is a
/// bare folder name, and the resolved path really is a direct child of
/// `albums`. A photo folder is never reachable from here, which is the guard
/// that matters most: everything below deletes, and the photos are not ours
/// to delete. Free of Tauri types so all of it can be tested on real folders.
fn resolve_album_dir(root: &Path, id: &str) -> Result<PathBuf, String> {
    if id.is_empty()
        || id.starts_with('.')
        || id.contains('/')
        || id.contains('\\')
        || id.contains("..")
        || Path::new(id).components().count() != 1
    {
        return Err(format!("identifiant d’album invalide : {id}"));
    }
    let dir = root.join(id);
    if !dir.is_dir() {
        return Err(format!("album introuvable : {id}"));
    }
    // Canonicalised on both sides: a symlink planted in `albums` must not
    // make the deletion escape the data directory.
    let (root, dir) = (
        root.canonicalize().map_err(|e| e.to_string())?,
        dir.canonicalize().map_err(|e| e.to_string())?,
    );
    if dir.parent() != Some(root.as_path()) {
        return Err(format!("album hors du dossier de données : {id}"));
    }
    Ok(dir)
}

/// Efface un dossier d'album et rend les octets libérés, sauf s'il en contient
/// un autre : la suppression les emporterait tous les deux, et la liste n'en
/// montre qu'un. Le refus est un code que `StockageView.tsx` met en phrase.
fn effacer_dossier_d_album(dir: &Path, id: &str) -> Result<u64, String> {
    match booklibre_core::arrivage::albums_dedans(dir) {
        Ok(0) => {}
        Ok(n) => return Err(format!("refus-supprimer:dedans:{n}")),
        Err(e) => return Err(format!("refus-supprimer:illisible:{e}")),
    }
    let freed = dir_size(dir);
    std::fs::remove_dir_all(dir).map_err(|e| format!("suppression de {id} : {e}"))?;
    Ok(freed)
}

/// Delete one album folder: the composition, its preview PDF and its cache.
/// The photos it was composed from are not touched and cannot be, the folder
/// this removes is the app's own.
#[tauri::command]
async fn delete_album(
    app: tauri::AppHandle,
    id: String,
    state: State<'_, AppState>,
) -> Result<u64, String> {
    // Rien ne s'efface sous une composition en cours.
    #[cfg(target_os = "ios")]
    let _composition = arrivage::COMPOSITION.lock().await;
    let dir = resolve_album_dir(&albums_dir(&app)?, &id)?;
    {
        let guard = state.open.lock().unwrap();
        if let Some(open) = guard.as_ref() {
            let same = open.dir.canonicalize().map(|d| d == dir).unwrap_or(false);
            if same {
                return Err(
                    "Cet album est ouvert. Fermez-le (Fichier → Fermer l’album) avant de le supprimer."
                        .into(),
                );
            }
        }
    }
    let freed = effacer_dossier_d_album(&dir, &id)?;
    booklibre_core::log::line(&format!("album supprimé, {freed} octets libérés"));
    Ok(freed)
}

/// Empty every thumbnail cache, the open album's included: the caches rebuild
/// themselves at the next open, they are the only thing here that does.
#[tauri::command]
async fn purge_thumb_caches(app: tauri::AppHandle) -> Result<u64, String> {
    let root = albums_dir(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        let mut freed = 0u64;
        let Ok(entries) = std::fs::read_dir(&root) else {
            return freed;
        };
        for e in entries.flatten() {
            if !e.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                continue;
            }
            let cache = e.path().join(".cache").join("thumbs");
            if !cache.is_dir() {
                continue;
            }
            let size = dir_size(&cache);
            if std::fs::remove_dir_all(&cache).is_ok() {
                freed += size;
            }
        }
        booklibre_core::log::line(&format!("caches de vignettes purgés, {freed} octets"));
        freed
    })
    .await
    .map_err(|e| e.to_string())
}

/// Show the data directory in the system file manager. The path is the app's
/// own, never one the front sends: like the report channel, this must not be
/// able to become a generic opener.
#[tauri::command]
fn reveal_data_dir(app: tauri::AppHandle) -> Result<(), String> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("dossier de données introuvable : {e}"))?;
    std::fs::create_dir_all(&dir).map_err(|e| format!("création du dossier : {e}"))?;
    ouvrir_dossier(&dir)
}

/// Preflight the album as it stands on disk against one profile. Reads every
/// original's dimensions, so it is seconds on a big album: off the main
/// thread, like the renders.
///
/// L'album seul (`prevol_album`), jamais les PDF restés à côté : la fenêtre
/// n'envoie que le dossier qu'elle prépare, et c'est là qu'ils se jugent
/// (`preparer_dossier`, par `prevol_dossier`).
#[tauri::command]
async fn preflight(
    profil: String,
    state: State<'_, AppState>,
) -> Result<booklibre_core::prevol::PrevolReport, String> {
    let dir = {
        let guard = state.open.lock().unwrap();
        guard.as_ref().ok_or("aucun album ouvert")?.dir.clone()
    };
    let profil = printer_profile(&profil)?;
    tauri::async_runtime::spawn_blocking(move || booklibre_core::prevol::prevol_album(&dir, profil))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| format!("{e:#}"))
}

/// What a bascule would do, without doing it.
#[derive(serde::Serialize)]
struct BasculeApercu {
    album: Album,
    bilan: booklibre_core::bascule::Bilan,
}

/// The same album in another format, proposed and never written.
///
/// The interface applies the returned album through its own edit history, so
/// ⌘Z undoes a format change like any other edit and ⌘S is what commits it.
/// Writing here instead would put a change on disk that the undo stack knows
/// nothing about.
#[tauri::command]
async fn bascule_album(
    w: f64,
    h: f64,
    profil: String,
    state: State<'_, AppState>,
) -> Result<BasculeApercu, String> {
    let dir = {
        let guard = state.open.lock().unwrap();
        guard.as_ref().ok_or("aucun album ouvert")?.dir.clone()
    };
    let profil = printer_profile(&profil)?;
    let trim = booklibre_core::model::Size { w, h };
    tauri::async_runtime::spawn_blocking(move || {
        booklibre_core::bascule::bascule_dossier(&dir, trim, profil, false)
    })
    .await
    .map_err(|e| e.to_string())?
    .map(|(album, bilan)| BasculeApercu { album, bilan })
    .map_err(|e| format!("{e:#}"))
}

// ---- L'aperçu partageable (A-s2) -------------------------------------------
//
// Les planches de l'album en images, derrière un lien. Tout appel au Worker
// part d'ici, sur un geste de la fenêtre, jamais au lancement ni à
// l'ouverture d'un album, et jamais du webview : la CSP `connect-src` ne
// bouge pas. L'identifiant et le jeton de chaque aperçu restent dans
// `apercus.json` (`apercu.rs`) ; la fenêtre ne reçoit qu'une `apercu::Vue`.
// Rien de tout cela n'existe dans l'édition App Store.

/// Ce build sait-il partager un aperçu ? Sans réseau : une adresse compilée.
#[cfg(not(feature = "mas"))]
#[tauri::command]
fn apercu_offert() -> bool {
    booklibre_core::apercu::APERCU_URL.is_some()
}

/// L'adresse, le mode, le dossier de données et la clé de l'album ouvert.
#[cfg(not(feature = "mas"))]
fn apercu_contexte(
    app: &tauri::AppHandle,
) -> Result<(&'static str, booklibre_core::relais::Mode, PathBuf, String), String> {
    let (Some(base), Some(mode)) = (
        booklibre_core::apercu::APERCU_URL,
        booklibre_core::apercu::APERCU_MODE,
    ) else {
        return Err("aucun_apercu".into());
    };
    let dir = app
        .state::<AppState>()
        .open
        .lock()
        .unwrap()
        .as_ref()
        .map(|o| o.dir.clone())
        .ok_or("aucun_album")?;
    Ok((base, mode, donnees(app)?, apercu::cle_d_album(&dir)))
}

/// Relit l'état de l'aperçu de l'album ouvert, quand le panneau d'Envoi
/// s'ouvre. Sans aperçu créé par cette installation, aucun appel.
#[cfg(not(feature = "mas"))]
#[tauri::command]
async fn apercu_etat(app: tauri::AppHandle) -> Result<apercu::Vue, String> {
    let (base, mode, dir, cle) = apercu_contexte(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let reseau = booklibre_core::relais::Reseau::default();
        let api = booklibre_core::apercu::Apercus::new(base, mode, &reseau);
        apercu::etat(&state.stock, &dir, &api, &cle)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Ouvre le brouillon d'un partage ou d'une mise à jour. `titre` est celui
/// de l'album, normalisé par la fenêtre.
#[cfg(not(feature = "mas"))]
#[tauri::command]
async fn apercu_preparer(
    app: tauri::AppHandle,
    titre: String,
    planches: usize,
) -> Result<(), String> {
    let (base, mode, dir, cle) = apercu_contexte(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let reseau = booklibre_core::relais::Reseau::default();
        let api = booklibre_core::apercu::Apercus::new(base, mode, &reseau);
        let en_cours = apercu::preparer(&state.stock, &dir, &api, &cle, &titre, planches)?;
        *state.apercu.lock().unwrap() = Some(en_cours);
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Pose une image du brouillon. Les octets arrivent en corps brut de la
/// requête (pas en tableau de nombres), le nom dans l'en-tête `nom`.
#[cfg(not(feature = "mas"))]
#[tauri::command]
async fn apercu_image(
    app: tauri::AppHandle,
    request: tauri::ipc::Request<'_>,
) -> Result<(), String> {
    let tauri::ipc::InvokeBody::Raw(octets) = request.body() else {
        return Err("image_inconnue".into());
    };
    let octets = octets.clone();
    let nom = request
        .headers()
        .get("nom")
        .and_then(|v| v.to_str().ok())
        .ok_or("image_inconnue")?
        .to_string();
    let (base, mode, dir, _) = apercu_contexte(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let reseau = booklibre_core::relais::Reseau::default();
        let api = booklibre_core::apercu::Apercus::new(base, mode, &reseau);
        let mut g = state.apercu.lock().unwrap();
        let en_cours = g.as_mut().ok_or("aucun_brouillon")?;
        apercu::image(&state.stock, &dir, &api, en_cours, &nom, &octets)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Publie le brouillon : le lien et l'expiration, tels que le serveur les rend.
#[cfg(not(feature = "mas"))]
#[tauri::command]
async fn apercu_publier(app: tauri::AppHandle) -> Result<apercu::Vue, String> {
    let (base, mode, dir, _) = apercu_contexte(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let reseau = booklibre_core::relais::Reseau::default();
        let api = booklibre_core::apercu::Apercus::new(base, mode, &reseau);
        let mut g = state.apercu.lock().unwrap();
        let en_cours = g.as_ref().ok_or("aucun_brouillon")?;
        let v = apercu::publier(&state.stock, &dir, &api, en_cours);
        if v.is_ok() {
            *g = None;
            apercu::journal(apercu::Evenement::Publie);
        } else {
            apercu::journal(apercu::Evenement::Echoue);
        }
        v
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Abandonne le brouillon en cours : il expirera de lui-même chez le serveur.
#[cfg(not(feature = "mas"))]
#[tauri::command]
fn apercu_annuler(state: State<'_, AppState>) {
    *state.apercu.lock().unwrap() = None;
}

/// Supprime l'aperçu de l'album ouvert, chez le serveur d'abord.
#[cfg(not(feature = "mas"))]
#[tauri::command]
async fn apercu_supprimer(app: tauri::AppHandle) -> Result<(), String> {
    let (base, mode, dir, cle) = apercu_contexte(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let reseau = booklibre_core::relais::Reseau::default();
        let api = booklibre_core::apercu::Apercus::new(base, mode, &reseau);
        let r = apercu::supprimer(&state.stock, &dir, &api, &cle);
        if r.is_ok() {
            apercu::journal(apercu::Evenement::Supprime);
        }
        r
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let constructeur = tauri::Builder::default().plugin(tauri_plugin_dialog::init());
    // Quitter et relancer : un geste d'ordinateur. Sur l'iPhone, le système
    // tient la vie de l'app (i2).
    #[cfg(desktop)]
    let constructeur = constructeur.plugin(tauri_plugin_process::init());
    #[cfg(target_os = "ios")]
    let constructeur = constructeur.plugin(booklibre_photos_ios::init());
    constructeur
        .setup(|app| {
            // L'updater, hors de la version App Store : la règle 2.4.5(vii)
            // interdit à une app du Store de se mettre à jour elle-même, et
            // sa capacité n'y est pas chargée non plus (build.rs). Hors de
            // l'iPhone aussi, que seul le Store met à jour.
            #[cfg(all(desktop, not(feature = "mas")))]
            app.handle()
                .plugin(tauri_plugin_updater::Builder::new().build())?;
            app.manage(AppState::default());
            #[cfg(desktop)]
            pont::installer(app.handle().clone());
            // Sur l'iPhone, le dossier des albums existe dès le premier
            // lancement : l'app Fichiers ne montre le dossier d'une app que
            // s'il a quelque chose dedans.
            #[cfg(mobile)]
            if let Ok(albums) = albums_base(app.handle()) {
                let _ = std::fs::create_dir_all(albums);
            }
            // The file log the report channel will quote: errors and long
            // stages, rotating, path-scrubbed. Failing to open it must not
            // stop the app, an unlogged session beats no session.
            if let Ok(dir) = app.path().app_data_dir() {
                if let Err(e) = booklibre_core::log::init(&dir) {
                    eprintln!("log indisponible : {e}");
                } else {
                    booklibre_core::log::line(&format!(
                        "démarrage, version {}",
                        app.package_info().version
                    ));
                }
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            open_album,
            fermer_album,
            synchro::synchro_offerte,
            synchro::synchro_etat,
            synchro::synchro_code,
            synchro::synchro_connecter,
            synchro::synchro_compte,
            synchro::synchro_accorder,
            synchro::synchro_activer,
            synchro::synchro_wifi,
            synchro::synchro_lancer,
            synchro::synchro_choisir,
            synchro::synchro_photos,
            synchro::synchro_photo_vue,
            synchro::synchro_confirmer,
            synchro::synchro_renvoyer,
            synchro::synchro_recevoir,
            synchro::synchro_retirer,
            synchro::synchro_arreter,
            synchro::synchro_deconnecter,
            synchro::synchro_suppression_code,
            synchro::synchro_supprimer_compte,
            synchro::synchro_page,
            #[cfg(desktop)]
            pont::mcp_repondre,
            theme_faces,
            reparer_police,
            theme_face_octets,
            thumb,
            save_album,
            ecrire_album,
            album_ouverture,
            render_pdf,
            export_pdf,
            preparer_dossier,
            preparer_pour_commande,
            montrer_dossier_prepare,
            list_formats,
            formats_imprimables,
            survol_dossier,
            build_album_from_folder,
            recompose_album,
            bascule_album,
            cancel_build,
            cancel_export,
            caption_suggestion,
            dates_fiables,
            mentions_photos,
            photo_fiche,
            reveler_photo,
            releve_album,
            proposition_legende,
            gabarits_compatibles,
            reserve_classee,
            remplir_cases_vides,
            geometrie,
            ornements,
            stickers,
            stickers_connus,
            themes,
            cartes,
            geometrie_format,
            detected_focal,
            curation,
            list_printers,
            preflight,
            list_densities,
            report_data,
            open_report_url,
            ouvrir_confidentialite,
            revoir_dossier,
            relais_pays,
            relais_attente,
            tarifs_offerts,
            tarifs_lire,
            relais_creer,
            relais_envoyer,
            ouvrir_paiement,
            relais_niveau,
            relais_oublier,
            relais_relire,
            relais_annuler,
            #[cfg(not(feature = "mas"))]
            apercu_offert,
            #[cfg(not(feature = "mas"))]
            apercu_etat,
            #[cfg(not(feature = "mas"))]
            apercu_preparer,
            #[cfg(not(feature = "mas"))]
            apercu_image,
            #[cfg(not(feature = "mas"))]
            apercu_publier,
            #[cfg(not(feature = "mas"))]
            apercu_annuler,
            #[cfg(not(feature = "mas"))]
            apercu_supprimer,
            album_existant,
            police_absents,
            polices_de_famille,
            poser_police_objet,
            police_objet_octets,
            origin_spread,
            choose_variante,
            album_pdf_bytes,
            about_data,
            render_cover_preview,
            colophon_spread,
            garde_spread,
            list_albums,
            delete_album,
            purge_thumb_caches,
            polices_installees,
            choisir_police,
            police_etat,
            police_octets,
            police_apercu,
            photos_etat,
            photos_demander,
            photos_dossier_propose,
            photos_importer,
            #[cfg(target_os = "ios")]
            accueil::accueil_lister,
            #[cfg(target_os = "ios")]
            accueil::accueil_premiere,
            #[cfg(target_os = "ios")]
            accueil::accueil_effacement,
            #[cfg(target_os = "ios")]
            accueil::accueil_supprimer,
            #[cfg(target_os = "ios")]
            arrivage::arrivage_choisir,
            #[cfg(target_os = "ios")]
            arrivage::arrivage_reprendre,
            #[cfg(target_os = "ios")]
            arrivage::composition_attendre,
            #[cfg(target_os = "ios")]
            arrivage::arrivage_annuler,
            #[cfg(target_os = "ios")]
            arrivage::barre_etat,
            #[cfg(target_os = "ios")]
            arrivage::orientation,
            #[cfg(target_os = "ios")]
            arrivage::arrivage_abandonner,
            voyage_chiffres,
            originaux_etat,
            originaux_remplacer,
            originaux_retablir,
            #[cfg(not(feature = "mas"))]
            voyage_analyser,
            #[cfg(not(feature = "mas"))]
            voyage_importer,
            #[cfg(desktop)]
            serveur_mcp::mcp_chemin_serveur,
            reveal_data_dir
        ])
        .build(tauri::generate_context!())
        .expect("error while running tauri application")
        // Quitter retire le marqueur de l'album ouvert. Un plantage le laisse,
        // et son PID mort le rend sans effet.
        .run(|app, evenement| {
            if let tauri::RunEvent::Exit = evenement {
                if let Some(state) = app.try_state::<AppState>() {
                    changer_de_marqueur(&mut state.marque.lock().unwrap(), None);
                }
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Albums built by the CLI live outside the repo; the test is a no-op when
    /// they have not been generated yet.
    fn sample() -> Option<PathBuf> {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../../.albums/corse-2013")
            .canonicalize()
            .ok()?;
        dir.join("album.json").is_file().then_some(dir)
    }

    /// Le marqueur d'album ouvert suit l'album : posé à l'ouverture, passé
    /// au suivant, retiré à la fermeture. Le serveur MCP le lit par la même
    /// fonction du moteur (`ouvert::ouvert_ailleurs`).
    #[cfg(desktop)]
    #[test]
    fn le_marqueur_suit_l_album_ouvert() {
        let _v = pont::VERROU_DE_TEST
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let base = std::env::temp_dir().join(format!("booklibre-marque-{}", std::process::id()));
        let (a, b) = (base.join("a"), base.join("b"));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&a).unwrap();
        std::fs::create_dir_all(&b).unwrap();
        let ouvert = |d: &Path| booklibre_core::ouvert::ouvert_ailleurs(d).is_some();
        let mut tenu = None;
        changer_de_marqueur(&mut tenu, Some(&a));
        assert!(ouvert(&a) && !ouvert(&b));
        assert_eq!(
            booklibre_core::ouvert::lire(&a).unwrap().pid,
            std::process::id()
        );
        // Rouvrir le même album le garde marqué.
        changer_de_marqueur(&mut tenu, Some(&a));
        assert!(ouvert(&a));
        // En ouvrir un autre déplace le marqueur.
        changer_de_marqueur(&mut tenu, Some(&b));
        assert!(!ouvert(&a) && ouvert(&b));
        // Fermer, ou quitter, le retire.
        changer_de_marqueur(&mut tenu, None);
        assert!(!ouvert(&a) && !ouvert(&b));
        assert!(!b.join(booklibre_core::ouvert::MARQUEUR).exists());
        assert!(tenu.is_none());
        let _ = std::fs::remove_dir_all(&base);
    }

    /// L'écriture automatique n'écrit que l'album : les propositions et les
    /// faces de bloc restent jusqu'à la fermeture ou au ⌘S, sinon la première
    /// retouche emporterait les variantes et un ⌘Z ramènerait un bloc sans
    /// sa police.
    #[test]
    fn l_ecriture_automatique_ne_supprime_ni_variante_ni_police() {
        let dir = std::env::temp_dir().join(format!("booklibre-ecrire-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let gardes = [
            "album.resserree.json",
            "curation.resserree.json",
            "objet-Orpheline.otf",
        ];
        for f in gardes {
            std::fs::write(dir.join(f), b"{}").unwrap();
        }
        let album = Album::new(
            "t",
            Path::new("/p"),
            booklibre_core::Size { w: 210.0, h: 210.0 },
        );

        enregistrer(&dir, &album, false).unwrap();
        assert!(dir.join("album.json").is_file());
        for f in gardes {
            assert!(dir.join(f).exists(), "{f} a été supprimé");
        }

        enregistrer(&dir, &album, true).unwrap();
        for f in gardes {
            assert!(!dir.join(f).exists(), "{f} reste après ⌘S");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn every_slot_resolves_to_a_readable_thumbnail() {
        let Some(dir) = sample() else { return };
        let (dir, album, thumbs, _) = load_album(&dir, &[]).expect("album lisible");
        assert!(!album.spreads.is_empty());
        for spread in &album.spreads {
            for slot in &spread.slots {
                let data = read_thumb(&dir, &thumbs, &slot.src)
                    .unwrap_or_else(|e| panic!("{}: {e}", slot.src));
                assert_eq!(&data[..2], &[0xFF, 0xD8], "{} n'est pas un JPEG", slot.src);
            }
        }
    }

    /// The whole editing loop below the UI: open, remove a photo, let the
    /// template fall back, save atomically, reopen, find the same album.
    #[test]
    fn edited_album_survives_a_save_and_reopen() {
        let Some(dir) = sample() else { return };
        let (_, mut album, _, _) = load_album(&dir, &[]).expect("album lisible");

        let idx = album
            .spreads
            .iter()
            .position(|s| s.slots.len() >= 2)
            .expect("au moins une planche à deux photos");
        let spread = &mut album.spreads[idx];
        spread.slots.remove(0);
        let (template, cap) =
            booklibre_core::pdf::fallback_template(&spread.template, spread.slots.len())
                .expect("un gabarit de repli existe");
        spread.template = template.clone();
        spread.slots.truncate(cap);

        let tmp = std::env::temp_dir().join(format!("booklibre-save-{}", std::process::id()));
        std::fs::create_dir_all(&tmp).unwrap();
        booklibre_core::write_album_json(&tmp, &album).expect("écriture atomique");
        let reread: Album =
            serde_json::from_str(&std::fs::read_to_string(tmp.join("album.json")).unwrap())
                .expect("album relisible");
        assert_eq!(reread.spreads[idx].template, template);
        assert_eq!(reread.spreads[idx].slots.len(), cap);
        assert!(
            !tmp.join("album.json.tmp").exists(),
            "pas de fichier temporaire orphelin"
        );
        std::fs::remove_dir_all(&tmp).ok();
    }

    /// The editor's PDF button: re-render from album.json + thumbs.json only.
    #[test]
    fn render_pdf_from_saved_album_alone() {
        let Some(dir) = sample() else { return };
        let pdf = booklibre_core::render_album_pdf(&dir).expect("rendu PDF");
        let bytes = std::fs::read(&pdf).unwrap();
        assert_eq!(&bytes[..5], b"%PDF-", "album.pdf n'est pas un PDF");
    }

    /// L'aperçu de la couverture n'écrit jamais sous le nom de la livraison.
    ///
    /// C'était le seul endroit du projet où les deux se confondaient :
    /// l'intérieur sépare déjà `album.pdf` de `album-print.pdf`. Prévisualiser
    /// la couverture sous un profil, en changer, puis préflighter sans
    /// re-prévisualiser affichait un bloquant sur un fichier que personne
    /// n'avait demandé à exporter — et le matin du 08/09 c'est une couverture
    /// `generique` qui est partie pour la commande sous ce nom-là.
    ///
    /// La table jumelle est celle de `vite.config.ts`, middleware
    /// `/__dev/pdf` : les deux mots y sont traduits une seconde fois pour le
    /// serveur de dev, et les deux se relisent ensemble.
    #[test]
    fn l_apercu_de_la_couverture_ne_porte_pas_le_nom_de_la_livraison() {
        assert_eq!(LIVRAISON_COUVERTURE, "album-cover.pdf");
        assert_ne!(APERCU_COUVERTURE, LIVRAISON_COUVERTURE);
        assert_eq!(APERCU_COUVERTURE, "album-cover.apercu.pdf");

        // Le lecteur rend l'aperçu, jamais la livraison.
        assert_eq!(nom_apercu("album"), Some(APERCU_INTERIEUR));
        assert_eq!(nom_apercu("couverture"), Some(APERCU_COUVERTURE));
        assert_eq!(nom_apercu("album-print.pdf"), None);
        assert_eq!(nom_apercu(LIVRAISON_COUVERTURE), None);
        assert_eq!(nom_apercu(""), None);

        // Un jeu fermé de deux mots, jamais un chemin : les deux lecteurs
        // gardent `dir.join(<constante>)` sans séparateur.
        for nom in [APERCU_INTERIEUR, APERCU_COUVERTURE] {
            assert!(!nom.contains('/') && !nom.contains('\\'), "{nom}");
            assert!(!nom.contains(".."), "{nom}");
        }
    }

    /// La confidentialité vit sur le site de Booklibre, à son adresse
    /// anglaise : l'ancienne page de `colophon-site` n'en est plus qu'un renvoi.
    #[test]
    fn la_confidentialite_est_sur_booklibre_app() {
        assert_eq!(CONFIDENTIALITE, "https://booklibre.app/privacy/");
    }

    /// The report channel opens exactly one page: the repo's issue form.
    /// Anything else, scheme included, is refused before any process spawns.
    #[test]
    fn report_url_guard_refuses_anything_but_the_issue_form() {
        assert!(open_report_url("https://example.com/x".into()).is_err());
        assert!(open_report_url(
            "http://github.com/alexis-morain/booklibre/issues/new?template=1-bug.yml".into()
        )
        .is_err());
        assert!(open_report_url("https://github.com/autre/depot/issues/new".into()).is_err());
        // L'ancien dépôt, renommé en booklibre (R-s1) : GitHub y redirige,
        // mais la garde ne nomme qu'une adresse, et c'est la nouvelle.
        assert!(url_de_rapport("https://github.com/alexis-morain/colophon/issues/new").is_err());
    }

    /// The guard is a closed set, not a prefix. What `signaler.ts` writes
    /// passes; a shell metacharacter, a fragment, a space or a quote does
    /// not — whatever the platform does with the URL afterwards.
    #[test]
    fn l_url_du_rapport_est_un_jeu_ferme() {
        assert!(url_de_rapport("https://github.com/alexis-morain/booklibre/issues/new").is_ok());
        assert!(url_de_rapport(
            "https://github.com/alexis-morain/booklibre/issues/new?template=1-bug.yml&title=Rat%C3%A9e+%C2%B7+planche+3&body=x"
        )
        .is_ok());
        for mauvaise in [
            "https://github.com/alexis-morain/booklibre/issues/new?a=1&calc.exe|x",
            "https://github.com/alexis-morain/booklibre/issues/new?a=1 &b=2",
            "https://github.com/alexis-morain/booklibre/issues/new?a=\"1\"",
            "https://github.com/alexis-morain/booklibre/issues/new#frag",
            "https://github.com/alexis-morain/booklibre/issues/new/../../../autre",
            "https://github.com/alexis-morain/booklibre/issues/newer?x=1",
            "https://github.com/alexis-morain/booklibre/issues/new?a=1;b",
        ] {
            assert!(url_de_rapport(mauvaise).is_err(), "{mauvaise} a passé");
        }
    }

    /// Condition 33 : le paiement n'ouvre qu'une page de Stripe Checkout, et
    /// une URL refusée n'ouvre rien du tout. L'opener est un témoin : s'il
    /// est appelé, c'est que la garde a laissé passer.
    #[test]
    fn le_paiement_n_ouvre_que_stripe_checkout() {
        let bonne = "https://checkout.stripe.com/c/pay/cs_test_a1B2c3#fidkdWxOYHwnPyd1blpxYHZxWjA0T2pV%2Fb0pkVGBj";
        let ouverte = std::cell::RefCell::new(None);
        ouvrir_si_paiement(bonne, |u| {
            *ouverte.borrow_mut() = Some(u.to_string());
            Ok(())
        })
        .unwrap();
        assert_eq!(ouverte.into_inner().as_deref(), Some(bonne));
        for mauvaise in [
            "file:///etc/passwd",
            "http://checkout.stripe.com/c/pay/cs_test_a1",
            "https://exemple.fr/c/pay/cs_test_a1",
            "https://checkout.stripe.co/c/pay/cs_test_a1",
            "https://pay.stripe.com/c/pay/cs_test_a1",
            "https://checkout.stripe.com.exemple.fr/c/pay/cs_test_a1",
            "https://checkout.stripe.com:8443/c/pay/cs_test_a1",
            "https://moi:motdepasse@checkout.stripe.com/c/pay/cs_test_a1",
            "https://checkout.stripe.com@exemple.fr/c/pay/cs_test_a1",
            "https://checkout.stripe.com/",
            "https://checkout.stripe.com/c/pay/x\"; rm -rf ~",
            "https://checkout.stripe.com/c/pay/x y",
            "javascript:alert(1)",
            "",
        ] {
            let ouverte = std::cell::Cell::new(false);
            let e = ouvrir_si_paiement(mauvaise, |_| {
                ouverte.set(true);
                Ok(())
            })
            .unwrap_err();
            assert!(!ouverte.get(), "{mauvaise} a été ouverte");
            assert!(
                mauvaise.is_empty() || !e.contains(mauvaise),
                "le refus cite l'URL : {e}"
            );
        }
    }

    /// A `thumbs.json` value that is not a file name is refused before any
    /// read: the album folder is shared data.
    #[test]
    fn une_vignette_hors_du_cache_est_refusee() {
        let mut thumbs = ThumbIndex::default();
        thumbs.insert("photo.jpg".into(), "../../../../etc/passwd".into());
        let err = read_thumb(Path::new("/nulle/part"), &thumbs, "photo.jpg").unwrap_err();
        assert!(err.contains("refusé"), "{err}");
    }

    /// A scratch `albums` root with one album folder inside, plus a decoy
    /// sibling standing in for the photo folder the deletion must never see.
    fn albums_root(tag: &str) -> PathBuf {
        let base =
            std::env::temp_dir().join(format!("booklibre-albums-{tag}-{}", std::process::id()));
        std::fs::remove_dir_all(&base).ok();
        std::fs::create_dir_all(base.join("albums").join("corse-2013-abcd1234")).unwrap();
        std::fs::create_dir_all(base.join("photos-de-la-famille")).unwrap();
        base
    }

    /// Composing the same folder twice never lands on the same output
    /// folder: the first is kept, the second gets a suffix, and only a
    /// folder holding an `album.json` counts as taken.
    #[test]
    fn un_album_ne_s_ecrit_jamais_ou_un_album_est() {
        let base = albums_root("libre").join("albums");
        assert_eq!(
            dossier_libre(&base, "corse-2013-abcd1234"),
            base.join("corse-2013-abcd1234")
        );
        std::fs::write(base.join("corse-2013-abcd1234").join("album.json"), "{}").unwrap();
        assert_eq!(
            dossier_libre(&base, "corse-2013-abcd1234"),
            base.join("corse-2013-abcd1234-2")
        );
        std::fs::create_dir_all(base.join("corse-2013-abcd1234-2")).unwrap();
        std::fs::write(base.join("corse-2013-abcd1234-2").join("album.json"), "{}").unwrap();
        assert_eq!(
            dossier_libre(&base, "corse-2013-abcd1234"),
            base.join("corse-2013-abcd1234-3")
        );
        std::fs::remove_dir_all(base.parent().unwrap()).ok();
    }

    /// The album already composed from a folder is found by the `root` its
    /// `album.json` declares, the most recently saved one first; a folder
    /// nobody composed finds nothing.
    #[test]
    fn l_album_deja_compose_se_retrouve_par_sa_racine() {
        let racine = albums_root("deja");
        let base = racine.join("albums");
        let photos = racine.join("photos-de-la-famille");
        assert!(album_deja_compose(&base, &photos).is_none());
        let ecrit = |nom: &str, root: &Path| {
            let d = base.join(nom);
            std::fs::create_dir_all(&d).unwrap();
            std::fs::write(
                d.join("album.json"),
                format!(r#"{{"root": {:?}, "spreads": []}}"#, root.to_string_lossy()),
            )
            .unwrap();
            d
        };
        ecrit("autre-11111111", &racine.join("ailleurs"));
        let premier = ecrit("photos-de-la-famille-22222222", &photos);
        assert_eq!(album_deja_compose(&base, &photos), Some(premier.clone()));
        std::thread::sleep(std::time::Duration::from_millis(20));
        let second = ecrit("photos-de-la-famille-22222222-2", &photos);
        // En écriture : Windows refuse de dater un fichier ouvert en lecture.
        let f = std::fs::OpenOptions::new()
            .write(true)
            .open(second.join("album.json"))
            .unwrap();
        f.set_modified(std::time::SystemTime::now() + std::time::Duration::from_secs(5))
            .unwrap();
        assert_eq!(album_deja_compose(&base, &photos), Some(second.clone()));
        // Schéma 7 : `album.json` ne nomme plus la racine, `lieu.json` si.
        let troisieme = base.join("photos-de-la-famille-22222222-3");
        std::fs::create_dir_all(&troisieme).unwrap();
        std::fs::write(
            troisieme.join("album.json"),
            r#"{"version":7,"spreads":[]}"#,
        )
        .unwrap();
        booklibre_core::portable::ecrire_lieu(&troisieme, "id", &photos).unwrap();
        let f = std::fs::OpenOptions::new()
            .write(true)
            .open(troisieme.join("album.json"))
            .unwrap();
        f.set_modified(std::time::SystemTime::now() + std::time::Duration::from_secs(10))
            .unwrap();
        assert_eq!(album_deja_compose(&base, &photos), Some(troisieme));
        std::fs::remove_dir_all(&racine).ok();
    }

    /// The import writes only where the app proposes: a child of
    /// `Pictures/Booklibre` (or the pre-rename `Pictures/Colophon`), nothing
    /// above, beside or made up.
    #[test]
    fn l_import_n_ecrit_que_dans_le_dossier_propose() {
        let maison = Path::new("/Users/qui");
        let ok = |p: &str| dossier_d_import_valide(maison, Path::new(p));
        assert!(ok("/Users/qui/Pictures/Booklibre/Corse 2013"));
        // Albums imported before the rename keep their folder.
        assert!(ok("/Users/qui/Pictures/Colophon/Corse 2013"));
        assert!(ok(
            &photos::dossier_propose(maison, "Été/2013").to_string_lossy()
        ));
        // A `.` in the middle is normalised away by `components()` : this is
        // the proposed folder, spelt oddly, and it passes.
        assert!(ok("/Users/qui/Pictures/Booklibre/./x"));
        for mauvais in [
            "/Users/qui/Pictures/Booklibre",
            "/Users/qui/Pictures/Booklibre/a/b",
            "/Users/qui/Pictures/Booklibre/../Documents",
            "/Users/qui/Pictures/Booklibre/x/..",
            "/Users/qui/Pictures/Colophon",
            "/Users/qui/Pictures/Colophon/a/b",
            "/Users/qui/Pictures/Colophon/../Documents",
            "/Users/qui/Pictures/Colophon/x/..",
            "/Users/qui/Documents/x",
            "/tmp/x",
            "",
        ] {
            assert!(!ok(mauvais), "{mauvais:?} a passé");
        }
    }

    /// The proposed PDF name is the title, made safe, never empty.
    #[test]
    fn le_nom_du_pdf_vient_du_titre() {
        assert_eq!(nom_de_fichier_pdf("Corse 2013"), "Corse 2013.pdf");
        assert_eq!(
            nom_de_fichier_pdf(" Été / mer : sable "),
            "Été - mer - sable.pdf"
        );
        assert_eq!(nom_de_fichier_pdf(""), "album.pdf");
        assert_eq!(nom_de_fichier_pdf("///"), "album.pdf");
    }

    /// Le rapport de Signaler ne cite jamais `commande.json` ni `apercus.json`,
    /// même quand de tels fichiers traînent au dossier de données avec une clé
    /// dedans : la garde existe avant que S-s3 n'y remette un secret
    /// d'intention, et elle couvre le jeton d'un aperçu (A19).
    #[test]
    fn le_rapport_ne_cite_jamais_commande_json() {
        let dir =
            std::env::temp_dir().join(format!("booklibre-rapport-commande-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        booklibre_core::log::init(&dir).unwrap();
        let cle = "cle-du-rapport-0123456789zz";
        // La forme de S-s3 : un secret de lecture par intention.
        std::fs::write(
            dir.join("commande.json"),
            format!(r#"{{"intentions":[{{"id":"x","secret":"{cle}","mode":"sandbox","date":"2026-10-09","etat":"commandee"}}]}}"#),
        )
        .unwrap();
        // Et la forme d'A-s2 : un identifiant et un jeton de gestion par aperçu.
        let jeton = "f0e1d2c3b4a5968778695a4b3c2d1e0ff0e1d2c3b4a5968778695a4b3c2d1e0f";
        let id_apercu = "0123456789abcdef0123456789abcdef";
        std::fs::write(
            dir.join("apercus.json"),
            format!(r#"{{"installation":"9b1deb4d-3b7d-4bad-9bdd-2b0d7b3dcb6d","apercus":[{{"id":"{id_apercu}","jeton":"{jeton}","mode":"sandbox","album":"cle"}}]}}"#),
        )
        .unwrap();
        booklibre_core::log::line("le rapport est bâti");
        let r = serde_json::to_string(&rapport("1.0.0".into(), None)).unwrap();
        assert!(
            r.contains("le rapport est bâti"),
            "le journal a bien été lu : {r}"
        );
        for interdit in [
            "commande.json",
            cle,
            "apercus.json",
            jeton,
            id_apercu,
            "9b1deb4d-3b7d-4bad-9bdd-2b0d7b3dcb6d",
        ] {
            assert!(!r.contains(interdit), "{interdit} dans le rapport");
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Le dossier préparé porte le titre et l'imprimeur, nettoyés de la même
    /// façon qu'un nom de PDF : un titre ne crée jamais un sous-dossier.
    #[test]
    fn le_dossier_prepare_porte_le_titre_et_l_imprimeur() {
        assert_eq!(
            nom_du_dossier_prepare("Corse 2013", "Cloudprinter"),
            "Corse 2013 – Cloudprinter"
        );
        assert_eq!(
            nom_du_dossier_prepare(" Été / mer ", "Cloudprinter"),
            "Été - mer – Cloudprinter"
        );
        assert_eq!(
            nom_du_dossier_prepare("", "Cloudprinter"),
            "album – Cloudprinter"
        );
    }

    /// « Faire imprimer » écrit dans `<données>/commandes/<nom>`, et nulle
    /// part ailleurs : quel que soit le titre, la destination est un enfant
    /// direct de `commandes`, et une préparation remplace la précédente,
    /// d'un autre titre comprise, au lieu d'empiler 95 Mo à chaque essai.
    #[test]
    fn la_preparation_pour_commande_reste_dans_le_dossier_de_donnees_et_se_remplace() {
        let donnees =
            std::env::temp_dir().join(format!("booklibre-commandes-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&donnees);
        std::fs::create_dir_all(&donnees).unwrap();
        let commandes = donnees.join("commandes");
        for titre in ["Corse 2013", "..", "../../etc", "/", "a/b\\c:d", "", " . "] {
            let dest = dossier_pour_commande(&donnees, titre, "Cloudprinter").unwrap();
            assert_eq!(
                dest.parent(),
                Some(commandes.as_path()),
                "{titre:?} → {}",
                dest.display()
            );
            assert!(
                matches!(dest.file_name(), Some(n) if n != ".." && n != "."),
                "{titre:?} → {}",
                dest.display()
            );
            assert!(commandes.is_dir(), "{titre:?}");
        }

        // Une préparation d'avant, sous un autre titre, avec ses fichiers.
        let vieille = commandes.join("Mauritanie – Cloudprinter");
        std::fs::create_dir_all(&vieille).unwrap();
        std::fs::write(vieille.join("album-print.pdf"), b"vieux").unwrap();
        let meme = commandes.join("Corse 2013 – Cloudprinter");
        std::fs::create_dir_all(&meme).unwrap();
        std::fs::write(meme.join("album-cover.pdf"), b"vieux").unwrap();
        // Ce qui vit à côté de `commandes` n'est pas à elle.
        std::fs::write(donnees.join("commande.json"), b"{}").unwrap();

        let dest = dossier_pour_commande(&donnees, "Corse 2013", "Cloudprinter").unwrap();
        assert_eq!(dest, meme);
        assert!(!vieille.exists(), "la préparation d'un autre titre reste");
        assert!(
            !meme.join("album-cover.pdf").exists(),
            "un fichier d'avant reste"
        );
        assert_eq!(std::fs::read_dir(&commandes).unwrap().count(), 0);
        assert!(
            donnees.join("commande.json").exists(),
            "commande.json a été touché"
        );
        std::fs::remove_dir_all(&donnees).unwrap();
    }

    /// The id is a folder name, nothing else. Everything that could climb out
    /// of `albums` is refused before a single byte is read.
    #[test]
    fn an_album_id_can_never_be_a_path() {
        let base = albums_root("id");
        let root = base.join("albums");
        for bad in [
            "",
            "..",
            ".",
            ".cache",
            "../photos-de-la-famille",
            "..\\photos-de-la-famille",
            "corse/../..",
            "/etc",
            "sous/dossier",
        ] {
            assert!(
                resolve_album_dir(&root, bad).is_err(),
                "{bad:?} aurait dû être refusé"
            );
        }
        assert!(resolve_album_dir(&root, "corse-2013-abcd1234").is_ok());
        std::fs::remove_dir_all(&base).ok();
    }

    /// The resolved folder must be a direct child of `albums`. A symlink
    /// planted there points at the photo folder: following it would delete
    /// the user's photos, so the guard resolves both sides and compares.
    #[cfg(unix)]
    #[test]
    fn a_symlink_out_of_the_albums_folder_is_refused() {
        let base = albums_root("lien");
        let root = base.join("albums");
        std::os::unix::fs::symlink(base.join("photos-de-la-famille"), root.join("piege")).unwrap();
        let err = resolve_album_dir(&root, "piege").expect_err("le lien doit être refusé");
        assert!(err.contains("hors du dossier de données"), "{err}");
        assert!(base.join("photos-de-la-famille").is_dir());
        std::fs::remove_dir_all(&base).ok();
    }

    /// Le panneau Stockage n'emporte jamais un album rangé dans un autre.
    #[test]
    fn le_stockage_refuse_un_album_qui_en_contient_un_autre() {
        let base = albums_root("imbrique");
        let dessus = base.join("albums/corse-2013-abcd1234");
        std::fs::write(dessus.join("album.json"), "{}").unwrap();
        let dedans = dessus.join("ranges/deux");
        std::fs::create_dir_all(&dedans).unwrap();
        std::fs::write(dedans.join("album.json"), "{}").unwrap();
        assert_eq!(
            effacer_dossier_d_album(&dessus, "corse"),
            Err("refus-supprimer:dedans:1".into())
        );
        assert!(dessus.join("album.json").is_file() && dedans.join("album.json").is_file());
        // Une fois sorti, l'album du dessus s'efface et l'autre reste.
        let sorti = base.join("albums/deux");
        std::fs::rename(&dedans, &sorti).unwrap();
        assert!(effacer_dossier_d_album(&dessus, "corse").is_ok());
        assert!(!dessus.exists() && sorti.join("album.json").is_file());
        std::fs::remove_dir_all(&base).ok();
    }

    /// Un sous-dossier qui se liste sans se laisser lire arrête aussi le
    /// panneau Stockage, et rien ne part.
    #[cfg(unix)]
    #[test]
    fn le_stockage_refuse_un_album_dont_un_sous_dossier_ne_se_lit_pas() {
        use std::os::unix::fs::PermissionsExt;
        let base = albums_root("illisible");
        let dessus = base.join("albums/corse-2013-abcd1234");
        let ferme = dessus.join("ferme");
        std::fs::create_dir_all(&ferme).unwrap();
        for f in ["album.json", "ferme/album.json"] {
            std::fs::write(dessus.join(f), "{}").unwrap();
        }
        std::fs::set_permissions(&ferme, std::fs::Permissions::from_mode(0o444)).unwrap();
        // Root lit tout : rien à prouver sous ce compte.
        let mure = std::fs::metadata(ferme.join("album.json")).is_err();
        let rendu = effacer_dossier_d_album(&dessus, "corse");
        if dessus.exists() {
            std::fs::set_permissions(&ferme, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        if mure {
            let e = rendu.expect_err("le sous-dossier illisible doit arrêter");
            assert!(e.starts_with("refus-supprimer:illisible:"), "{e}");
            assert!(dessus.join("album.json").is_file() && ferme.join("album.json").is_file());
        }
        std::fs::remove_dir_all(&base).ok();
    }

    /// A deletion frees exactly what the panel announced, and the album's
    /// own root folder is the only thing that goes.
    #[test]
    fn deleting_an_album_frees_what_the_entry_announced() {
        let base = albums_root("poids");
        let dir = base.join("albums").join("corse-2013-abcd1234");
        std::fs::create_dir_all(dir.join(".cache").join("thumbs")).unwrap();
        std::fs::write(
            dir.join(".cache").join("thumbs").join("a.jpg"),
            vec![7u8; 4096],
        )
        .unwrap();
        std::fs::write(dir.join("album.pdf"), vec![0u8; 2048]).unwrap();
        std::fs::write(dir.join("album.json"), "pas du json").unwrap();

        let entry = album_entry(&dir);
        assert_eq!(entry.bytes_thumbs, 4096);
        assert_eq!(entry.bytes_pdf, 2048);
        assert_eq!(entry.bytes_total, 4096 + 2048 + 11);
        // An unreadable album.json still yields a row, weight included.
        assert!(entry.probleme.is_some());
        assert_eq!(entry.title, "corse-2013-abcd1234");

        let resolved = resolve_album_dir(&base.join("albums"), &entry.id).unwrap();
        let freed = dir_size(&resolved);
        std::fs::remove_dir_all(&resolved).unwrap();
        assert_eq!(freed, entry.bytes_total);
        assert!(base.join("photos-de-la-famille").is_dir());
        std::fs::remove_dir_all(&base).ok();
    }

    #[test]
    fn album_json_path_works_too() {
        let Some(dir) = sample() else { return };
        let (from_json, _, _, _) =
            load_album(&dir.join("album.json"), &[]).expect("album.json direct");
        assert_eq!(from_json, dir);
    }

    // ---- La saveur Mac App Store -----------------------------------------

    /// Un fichier du crate, fins de ligne ramenées à `\n` : git le rend en
    /// CRLF sur Windows, et le contenu est ce qu'on compare.
    fn fichier(nom: &str) -> String {
        std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(nom))
            .unwrap_or_else(|e| panic!("{nom} : {e}"))
            .replace("\r\n", "\n")
    }

    /// La fusion que fait `tauri build --config` (RFC 7396) : un objet se
    /// fusionne clé à clé, `null` retire la clé, tout le reste remplace.
    fn fusionner(base: &mut serde_json::Value, patch: &serde_json::Value) {
        match (base, patch) {
            (serde_json::Value::Object(b), serde_json::Value::Object(p)) => {
                for (k, v) in p {
                    if v.is_null() {
                        b.remove(k);
                    } else {
                        fusionner(b.entry(k.clone()).or_insert(serde_json::Value::Null), v);
                    }
                }
            }
            (b, p) => *b = p.clone(),
        }
    }

    /// La version App Store ne porte ni le flux des versions ni la clé
    /// publique de l'updater : la configuration fusionnée n'en garde rien, et
    /// la capacité de l'updater vit dans un fichier que sa construction ne
    /// charge pas. Le test vérifie d'abord que la base les porte, sans quoi il
    /// ne mordrait sur rien. `scripts/mas.sh` refait la preuve sur le binaire.
    #[test]
    fn la_saveur_mas_n_embarque_pas_l_updater() {
        let mut conf: serde_json::Value =
            serde_json::from_str(&fichier("tauri.conf.json")).unwrap();
        let cle = conf["plugins"]["updater"]["pubkey"]
            .as_str()
            .unwrap()
            .to_string();
        let flux = "latest.json";
        assert!(conf.to_string().contains(flux) && conf.to_string().contains(&cle));
        let patch: serde_json::Value =
            serde_json::from_str(&fichier("tauri.appstore.conf.json")).unwrap();
        fusionner(&mut conf, &patch);
        let rendu = conf.to_string();
        assert!(
            !rendu.contains(flux),
            "le flux des versions reste dans la saveur mas"
        );
        assert!(
            !rendu.contains(&cle),
            "la clé de l'updater reste dans la saveur mas"
        );
        assert_eq!(
            conf["bundle"]["createUpdaterArtifacts"],
            serde_json::json!(false)
        );
        assert_eq!(conf["bundle"]["targets"], serde_json::json!(["app"]));
        assert_eq!(
            conf["bundle"]["macOS"]["entitlements"],
            "entitlements.mas.plist"
        );

        // Ce que le motif de la saveur mas charge (`default*.json`) ne nomme
        // pas l'updater ; `maj.json`, qui le nomme, n'y répond pas.
        for commune in [
            "capabilities/default.json",
            "capabilities/default-bureau.json",
        ] {
            assert!(
                !fichier(commune).contains("updater"),
                "{commune} nomme l'updater"
            );
        }
        assert!(fichier("capabilities/maj.json").contains("\"updater:default\""));
        assert!(fichier("build.rs").contains("\"./capabilities/default*.json\""));
        assert!(!"maj.json".starts_with("default"));
    }

    /// Xcode 27 rend locale, en release seulement, une entrée `@_cdecl` qui
    /// n'est pas `public` : le Rust ne la trouve plus au lien. Les essais au
    /// simulateur et la CI construisent en debug et ne le voient pas.
    #[test]
    fn les_entrees_swift_du_greffon_sont_publiques() {
        let swift = include_str!("../plugins/photos-ios/ios/Sources/PhotosIos.swift");
        let lignes: Vec<&str> = swift.lines().collect();
        let entrees: Vec<usize> = (0..lignes.len())
            .filter(|&i| lignes[i].trim_start().starts_with("@_cdecl("))
            .collect();
        assert!(!entrees.is_empty(), "plus aucune entrée @_cdecl");
        for i in entrees {
            assert!(
                lignes[i + 1].trim_start().starts_with("public func "),
                "entrée non publique : {}",
                lignes[i + 1]
            );
        }
    }

    /// L'iPhone (i2) n'a ni updater ni plugin process : les capacités qui les
    /// nomment se limitent aux ordinateurs, sinon la construction iOS
    /// chercherait des permissions qu'aucun plugin ne déclare. Celle de
    /// toutes les plates-formes ne nomme ni l'un ni l'autre.
    #[test]
    fn les_capacites_d_ordinateur_ne_vont_pas_sur_l_iphone() {
        let lire = |nom: &str| -> serde_json::Value {
            serde_json::from_str(&fichier(&format!("capabilities/{nom}"))).unwrap()
        };
        let bureau = serde_json::json!(["macOS", "windows", "linux"]);
        for nom in ["maj.json", "default-bureau.json"] {
            assert_eq!(lire(nom)["platforms"], bureau, "{nom}");
        }
        let commune = lire("default.json");
        assert!(commune.get("platforms").is_none());
        let texte = commune["permissions"].to_string();
        assert!(
            !texte.contains("process:") && !texte.contains("updater:"),
            "{texte}"
        );
    }

    /// Le renommage en Booklibre (R-s1) ne touche que le nom visible. Trois
    /// choses en dépendent et ne bougent pas : l'identifiant (le dossier de
    /// données, l'App Store), l'`UpgradeCode` du MSI — Tauri le dérive du
    /// `productName` quand on ne l'épingle pas, et la 1.1 s'installerait alors
    /// **à côté** de la 1.0.1 ; la valeur est celle lue par `msiinfo` dans le
    /// MSI publié de `v1.0.1`, et vaut le UUID v5 de `Colophon.exe.app.x64` —
    /// et l'ordre de l'updater, le site d'abord, GitHub ensuite.
    #[test]
    fn le_renommage_garde_l_identifiant_et_l_upgrade_code() {
        let conf: serde_json::Value = serde_json::from_str(&fichier("tauri.conf.json")).unwrap();
        assert_eq!(conf["productName"], "Booklibre");
        assert_eq!(conf["app"]["windows"][0]["title"], "Booklibre");
        assert_eq!(conf["identifier"], "fr.morain.colophon");
        // Le serveur MCP trouve les albums de l'app par cette constante du
        // moteur : elle doit nommer le même dossier que Tauri.
        assert_eq!(conf["identifier"], booklibre_core::maison::IDENTIFIANT_APP);
        assert_eq!(
            conf["bundle"]["windows"]["wix"]["upgradeCode"],
            "cb2663c5-3aee-5fd5-af7a-926975a728b8"
        );
        assert_eq!(
            conf["plugins"]["updater"]["endpoints"],
            serde_json::json!([
                "https://booklibre.app/latest.json",
                "https://github.com/alexis-morain/booklibre/releases/latest/download/latest.json"
            ])
        );
    }

    /// Les clés d'un plist, dans l'ordre, sans bibliothèque : ces fichiers
    /// sont plats et écrits à la main.
    fn cles(plist: &str) -> Vec<String> {
        plist
            .split("<key>")
            .skip(1)
            .map(|m| m.split("</key>").next().unwrap().to_string())
            .collect()
    }

    /// Exactement les cinq droits de la décision D5, `network.client` que
    /// WebKit exige sous bac à sable (mesuré le 15/10, voir le plist), et les
    /// deux identifiants du profil embarqué : un droit de plus est une
    /// question de plus à la revue.
    #[test]
    fn les_droits_de_la_saveur_mas_sont_ceux_de_la_decision() {
        let mut lus = cles(&fichier("entitlements.mas.plist"));
        lus.sort();
        let mut voulus = vec![
            "com.apple.security.app-sandbox",
            "com.apple.security.files.user-selected.read-write",
            "com.apple.security.files.bookmarks.app-scope",
            "com.apple.security.assets.pictures.read-write",
            "com.apple.security.personal-information.photos-library",
            "com.apple.security.network.client",
            "com.apple.application-identifier",
            "com.apple.developer.team-identifier",
        ];
        voulus.sort();
        assert_eq!(lus, voulus);
        assert!(fichier("entitlements.mas.plist").contains("27VZJ5H6Q9.fr.morain.colophon"));
    }

    /// La phrase de la photothèque est la même dans les deux saveurs, au
    /// caractère près : c'est la seule que la personne lit.
    #[test]
    fn la_phrase_de_la_phototheque_ne_change_pas_de_saveur() {
        let phrase = |p: &str| {
            p.split("<key>NSPhotoLibraryUsageDescription</key>")
                .nth(1)
                .and_then(|r| r.split("</string>").next())
                .map(str::trim)
                .map(str::to_string)
                .unwrap()
        };
        let mas = fichier("Info.mas.plist");
        assert_eq!(phrase(&fichier("Info.macos.plist")), phrase(&mas));
        assert!(mas.contains("<key>ITSAppUsesNonExemptEncryption</key>\n  <false/>"));
        assert!(mas.contains("public.app-category.photography"));
    }

    /// Refus Apple 5.1.1(ii) du 23/11 : la phrase doit dire l'usage et en
    /// donner un exemple, dans la langue de la personne. Une phrase par
    /// langue (InfoPlist.strings), jamais les deux collées ; Info.macos.plist
    /// porte l'anglaise, celle des langues sans traduction.
    #[test]
    fn la_phrase_de_la_phototheque_parle_une_langue_et_donne_un_exemple() {
        let plist = |p: &str| {
            p.split("<key>NSPhotoLibraryUsageDescription</key>")
                .nth(1)
                .and_then(|r| r.split("<string>").nth(1))
                .and_then(|r| r.split("</string>").next())
                .map(str::to_string)
                .unwrap()
        };
        let strings = |p: &str| {
            p.split("\"NSPhotoLibraryUsageDescription\" = \"")
                .nth(1)
                .and_then(|r| r.split("\";").next())
                .map(str::to_string)
                .unwrap()
        };
        let en = strings(&fichier("locales/en.lproj/InfoPlist.strings"));
        let fr = strings(&fichier("locales/fr.lproj/InfoPlist.strings"));
        assert_eq!(
            plist(&fichier("Info.macos.plist")).replace("&apos;", "'"),
            en
        );
        assert!(en.contains("For example"), "{en}");
        assert!(fr.contains("Par exemple"), "{fr}");
        // The example names the folder the import really writes to.
        assert!(en.contains("Pictures/Booklibre/Summer 2026"), "{en}");
        assert!(fr.contains("Images/Booklibre/Été 2026"), "{fr}");
        for p in [&en, &fr] {
            assert!(!p.contains(" — "), "deux langues collées : {p}");
            assert!(!p.contains('"'), "guillemet droit dans un .strings : {p}");
        }
        let conf = fichier("tauri.conf.json");
        for langue in ["en", "fr"] {
            let cle = format!("\"Resources/{langue}.lproj/InfoPlist.strings\": \"locales/{langue}.lproj/InfoPlist.strings\"");
            assert!(conf.contains(&cle), "{cle}");
        }
    }

    /// Les polices de la personne sont proposées par le DMG, pas par la
    /// version App Store. Tourne dans les deux saveurs, et dit l'inverse
    /// selon celle qui est compilée.
    #[test]
    fn les_polices_proposees_suivent_la_saveur() {
        let maison = Path::new("/Users/quelqu-un");
        let dirs = booklibre_core::font::dossiers_de(Some(maison), POLICES_DE_LA_PERSONNE);
        let a_celles_de_la_personne = dirs.iter().any(|d| d.starts_with(maison));
        #[cfg(target_os = "macos")]
        assert_eq!(a_celles_de_la_personne, !cfg!(feature = "mas"), "{dirs:?}");
        #[cfg(not(target_os = "macos"))]
        let _ = a_celles_de_la_personne;
    }

    // ---- le voyage (P-s3) ---------------------------------------------------

    #[cfg(not(feature = "mas"))]
    mod voyage {
        use super::*;
        use booklibre_core::voyage::lien::{Reglages, Reponse, Transport};
        use std::cell::Cell;

        /// Rend toujours le même statut, et compte les demandes.
        struct Statut(u16, Cell<usize>);
        impl Transport for Statut {
            fn get(&self, _url: &str, _plafond: u64) -> Result<Reponse, String> {
                self.1.set(self.1.get() + 1);
                Ok(Reponse {
                    statut: self.0,
                    corps: Vec::new(),
                })
            }
        }

        const LIEN: &str = "https://www.polarsteps.com/quelquun/4242-un-voyage";

        fn sans_attente() -> Reglages {
            Reglages {
                pause: std::time::Duration::ZERO,
                attente: std::time::Duration::ZERO,
                ..Default::default()
            }
        }

        fn maison() -> PathBuf {
            PathBuf::from("/Users/test")
        }

        fn propose() -> PathBuf {
            photos::dossier_propose(&maison(), "Voyage 4242")
        }

        #[test]
        fn un_lien_invalide_ne_touche_ni_le_reseau_ni_le_disque() {
            let t = Statut(200, Cell::new(0));
            let e = importer_un_voyage(
                "https://example.com/x",
                &propose(),
                &maison(),
                &t,
                &sans_attente(),
                &|_, _| {},
                &|| false,
            )
            .unwrap_err();
            assert_eq!(e.genre, "url");
            assert_eq!(t.1.get(), 0);
        }

        #[test]
        fn un_dossier_que_l_app_n_a_pas_propose_est_refuse_avant_le_reseau() {
            let t = Statut(200, Cell::new(0));
            for d in [
                "/Users/test/Documents",
                "/Users/test/Pictures/Booklibre/../x",
                "/etc",
            ] {
                let e = importer_un_voyage(
                    LIEN,
                    Path::new(d),
                    &maison(),
                    &t,
                    &sans_attente(),
                    &|_, _| {},
                    &|| false,
                )
                .unwrap_err();
                assert_eq!(e.genre, "dossier", "{d}");
            }
            assert_eq!(t.1.get(), 0);
        }

        #[test]
        fn un_voyage_prive_se_dit_sans_nouvelle_tentative_et_un_5xx_se_retente() {
            let t = Statut(404, Cell::new(0));
            let e = importer_un_voyage(
                LIEN,
                &propose(),
                &maison(),
                &t,
                &sans_attente(),
                &|_, _| {},
                &|| false,
            )
            .unwrap_err();
            assert_eq!(e.genre, "prive");
            assert!(e.detail.contains("lien de partage"), "{}", e.detail);
            assert_eq!(t.1.get(), 1);
            let t = Statut(503, Cell::new(0));
            let e = importer_un_voyage(
                LIEN,
                &propose(),
                &maison(),
                &t,
                &sans_attente(),
                &|_, _| {},
                &|| false,
            )
            .unwrap_err();
            assert_eq!(e.genre, "indisponible");
            assert_eq!(t.1.get(), 3);
        }
    }
}
