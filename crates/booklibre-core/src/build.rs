//! The full album build, from a folder to `album.json` + `album.pdf`.
//! Kept in the library so the CLI and the app run the exact same pipeline.

use crate::pipeline::Photo;
use crate::releve::Releve;
use crate::{analyze, face, layout, meta, model, pdf, pipeline, scan, thumb};
use anyhow::{Context, Result};
use rayon::prelude::*;
use std::fs;
use std::path::{Path, PathBuf};

pub struct BuildOptions {
    /// Album title. Defaults to the folder name when empty.
    pub title: Option<String>,
    /// Target number of spreads for the finished album, pinned ones excluded.
    pub spreads: usize,
    /// Les photos que ces `spreads` planches portaient dans l'album qu'on
    /// recompose : le budget part de là, et le livre garde sa longueur
    /// (`core::recomposition`). `None` à la création, où seul le rythme dit
    /// combien de photos demander.
    pub photos_portees: Option<usize>,
    /// Trim size of a single page, in millimetres. See `format`.
    pub trim: model::Size,
    /// Called with human-readable progress lines.
    pub progress: Box<dyn Fn(&str) + Send + Sync>,
    /// Returns true when the caller wants the build abandoned. Checked
    /// between stages and between photos; a cancelled build writes nothing.
    pub cancel: Box<dyn Fn() -> bool + Send + Sync>,
    /// Spreads a recomposition must preserve verbatim (edited or locked),
    /// each with the capture time it should be re-inserted at. Their photos
    /// are withdrawn from the pipeline so nothing places them twice.
    pub pinned: Vec<(model::Spread, Option<chrono::NaiveDateTime>)>,
    /// Cover carried over on recomposition; a fresh build has none yet.
    pub cover: Option<model::Cover>,
    /// How much the composer puts on a spread. Chosen at the first build and
    /// kept by every recomposition: changing pace halfway through would
    /// rebuild the album around the spreads the user had already pinned.
    pub densite: layout::Densite,
    /// Print the colophon page. On by default, and a recomposition carries
    /// over what the album already said: taking the page away once must not
    /// have to be done again after every recomposition.
    pub colophon: bool,
    /// Print the half-title page at the head of the book. Off by default
    /// since 1.1-d: a new album opens on a photograph, and its facts (days,
    /// towns) stay on the colophon. A recomposition carries over what the
    /// album already said, so an album that has one keeps it.
    pub garde: bool,
    /// Alternative proposals to compose beside the one asked for. Empty is
    /// the plain path: one album, exactly as before.
    pub variantes: Vec<VarianteSpec>,
    /// Adjustments carried over on recomposition, keyed by source like
    /// `Album::reglages`. A field the recomposition does not carry is a
    /// field it destroys in silence — same rule as `densite` and `cover`.
    /// A fresh build has none.
    pub reglages: std::collections::BTreeMap<String, model::Reglage>,
    /// The face the album is set in, carried over on recomposition. Same
    /// rule again, and the file itself needs no carrying: it lives beside
    /// `album.json`, which is where the rebuild writes. A fresh build has
    /// none, and « none » means the face this crate ships.
    pub police: Option<model::Police>,
    /// La face des titres et le nom du thème, reportés comme `police` : un
    /// champ que `BuildOptions` ne porte pas est détruit par la recomposition.
    pub police_titres: Option<model::Police>,
    /// Le corps et la face des légendes : « Grande » pour un livre neuf, ceux
    /// de l'album, recopiés tels quels, à la recomposition.
    pub taille_legendes: model::TailleLegendes,
    pub police_legendes: Option<model::Police>,
    pub theme: Option<String>,
    /// Le jour de la composition, celui que le colophon imprime (« composé
    /// le »). `None` est le cas ordinaire : l'horloge, ou
    /// `SOURCE_DATE_EPOCH` quand il est posé, la même lecture que l'instant
    /// déclaré dans le PDF. Un test qui compare deux compositions le passe
    /// ici plutôt que de toucher à l'environnement du processus.
    pub aujourdhui: Option<chrono::NaiveDate>,
    /// La langue des mots que la composition écrit dans le livre : page de
    /// garde, colophon, lignes de chapitre, sous-titre de la couverture
    /// (`crate::langue`). L'app passe celle de l'interface ; la CLI, le
    /// français par défaut. Elle n'est pas rangée dans l'album : les mots le
    /// sont, en toutes lettres.
    pub langue: crate::langue::Langue,
    /// Ce que la composition écrit sous chaque photo (1.2-b) : demandé à la
    /// création, porté par la recomposition comme `reglages`. `None` est le
    /// défaut, et l'album n'en garde aucune trace.
    pub legendes: Option<model::Legendes>,
    /// Un album de voyage reçoit « date + lieu » sous la première photo de
    /// chaque étape **à sa première composition seulement** (P-s2). Une
    /// recomposition le met à `false` : `legendes: None` y veut dire « Rien »,
    /// et un choix de l'utilisateur n'est jamais remis par la machine.
    pub legendes_de_voyage_par_defaut: bool,
    /// Les cartes d'un album de voyage (P-s5) : la règle à la première
    /// composition, exactement celles de l'album à la recomposition.
    pub cartes: crate::voyage::composition::Cartes,
    /// La page « Le voyage en chiffres » en fin de livre (P-s6) : demandée à la
    /// création, portée par la recomposition (`Album::chiffres`). Sans effet
    /// hors d'un voyage.
    pub chiffres: bool,
    /// Le lien de l'aperçu partageable, que l'album porte : une recomposition
    /// le reporte, sinon elle l'effacerait d'`album.json` alors que le jeton
    /// qui le gère est resté dans les données de l'app.
    pub apercu: Option<model::Apercu>,
    /// Les ouvertures de pays refusées ([`Album::pays_refuses`]).
    pub pays_refuses: Vec<String>,
    /// L'identité de l'album (schéma 7) : `None` à la création, qui en tire
    /// une ; celle de l'album à la recomposition, qui ne la change jamais.
    /// Toutes les propositions d'une même composition portent la même : ce
    /// sont des versions du même album.
    pub album_id: Option<String>,
}

impl Default for BuildOptions {
    fn default() -> Self {
        Self {
            title: None,
            spreads: 48,
            photos_portees: None,
            trim: model::Size { w: 210.0, h: 210.0 },
            progress: Box::new(|_| {}),
            cancel: Box::new(|| false),
            pinned: Vec::new(),
            cover: None,
            densite: layout::Densite::default(),
            colophon: true,
            garde: false,
            variantes: Vec::new(),
            reglages: std::collections::BTreeMap::new(),
            police: None,
            police_titres: None,
            // Un livre neuf part en « Grande » (Alexis, 27/12) : 7 points se lisait
            // trop petit. Un album existant garde la sienne, reportée telle quelle.
            taille_legendes: model::TailleLegendes::Grande,
            police_legendes: None,
            theme: None,
            aujourdhui: None,
            langue: crate::langue::Langue::Fr,
            legendes: None,
            legendes_de_voyage_par_defaut: true,
            cartes: Default::default(),
            chiffres: false,
            apercu: None,
            pays_refuses: Vec::new(),
            album_id: None,
        }
    }
}

/// One alternative proposal to compose beside the one the caller asked for.
///
/// The composer is deterministic and already parameterised: the same analysed
/// photos, another pace and another spread budget, and it produces a visibly
/// different book for the price of some arithmetic. Nothing here touches the
/// composer's own thresholds, only the two numbers it is called with.
#[derive(Debug, Clone)]
pub struct VarianteSpec {
    /// File suffix and handle: `album.<id>.json`. A bare word, no path.
    pub id: String,
    pub nom: String,
    /// The one sentence that says what makes this proposal different.
    pub about: String,
    pub densite: layout::Densite,
    pub spreads: usize,
}

/// A composed proposal, as the creation screen shows it: what it is called,
/// what makes it different, how long it is, and three spreads to look at.
#[derive(Debug, Clone, serde::Serialize)]
pub struct VarianteResume {
    pub id: String,
    pub nom: String,
    pub about: String,
    /// Le rythme de la proposition, par son identifiant : `nom` et `about` de
    /// « autre-rythme » sont ceux du rythme, et l'app les écrit en anglais
    /// depuis lui, pas depuis la phrase française.
    pub densite: &'static str,
    pub planches: usize,
    pub photos: usize,
    /// Sources of one photo from three spreads spread across the book, for
    /// the thumbnails beside the sentence. Never a path: the same relative
    /// source every slot carries.
    pub apercu: Vec<String>,
}

impl VarianteResume {
    fn de(spec: &VarianteSpec, album: &model::Album, photos: usize) -> Self {
        // A quarter, a half and three quarters in: three spreads that say
        // what the book looks like, rather than three from its opening.
        let avec_photo: Vec<&model::Spread> = album
            .spreads
            .iter()
            .filter(|s| !s.slots.is_empty())
            .collect();
        let apercu = [1, 2, 3]
            .iter()
            .filter_map(|q| avec_photo.get(avec_photo.len() * q / 4))
            .filter_map(|s| s.slots.first().map(|sl| sl.src.clone()))
            .collect();
        Self {
            id: spec.id.clone(),
            nom: spec.nom.clone(),
            about: spec.about.clone(),
            densite: spec.densite.id(),
            planches: album.spreads.len(),
            photos,
            apercu,
        }
    }
}

/// What a proposal left out by resolution: how many photos, and the titles
/// of the chapters it emptied.
type Ecart = (usize, Vec<String>);

/// The line the CLI prints, the same sentence as the app's report screen.
pub fn phrase_trop_petites(n: usize) -> String {
    if n == 1 {
        "1 photo trop petite pour être bien imprimée est restée dans la réserve. \
         Vous pouvez la poser quand même."
            .to_string()
    } else {
        format!(
            "{n} photos trop petites pour être bien imprimées sont restées dans la \
             réserve. Vous pouvez les poser quand même."
        )
    }
}

pub fn phrase_chapitre_vide(titre: &str) -> String {
    if titre.is_empty() {
        "Un chapitre n'a gardé aucune photo ; elles sont dans la réserve.".to_string()
    } else {
        format!("Un chapitre n'a gardé aucune photo : {titre}. Elles sont dans la réserve.")
    }
}

pub struct BuildReport {
    pub album: model::Album,
    pub album_json: PathBuf,
    /// The preview PDF, absent when the composition had no thumbnails to
    /// draw it from — a relevé read back from its fiches. An empty path
    /// would read as a file somewhere.
    pub album_pdf: Option<PathBuf>,
    pub photos_scanned: usize,
    pub photos_kept: usize,
    pub chapters: usize,
    /// Photos the composer left in the reserve because no cell prints them
    /// at 250 ppi (1.1-a2). Counted on the proposal asked for.
    pub trop_petites: usize,
    /// Title of each chapter none of whose photos found a cell, empty when
    /// the chapter had none: its photos are in the reserve, no spread is
    /// made up for it.
    pub chapitres_vides: Vec<String>,
    /// The alternatives composed beside the album, empty when none were
    /// asked for. Each is on disk as `album.<id>.json`.
    pub variantes: Vec<VarianteResume>,
    /// Ce que la composition d'un voyage (`voyage.json`) a fait de ses étapes,
    /// de leurs récits et de leurs émojis (P-s2). `None` : un dossier
    /// ordinaire, rien à dire.
    pub voyage: Option<crate::voyage::composition::Bilan>,
}

/// The reading half of a composition: scan, thumbnails, metadata, analysis,
/// faces. The only half that touches a pixel, and so the only one that needs
/// the photographs to be there. Everything it measures is what [`composer`]
/// reads, and it serializes whole: see [`crate::releve`].
pub fn releve(photos_dir: &Path, out: &Path, opts: &BuildOptions) -> Result<Releve> {
    let say = &opts.progress;
    let root = photos_dir
        .canonicalize()
        .with_context(|| format!("photos folder {}", photos_dir.display()))?;
    fs::create_dir_all(out)?;

    let cancelled = || (opts.cancel)();
    let rel = |p: &Path| {
        p.strip_prefix(&root)
            .unwrap_or(p)
            .to_string_lossy()
            .to_string()
    };

    // 1. scan. Photos held by pinned spreads leave the pipeline here: a
    // recomposition must never place them a second time.
    let mut scanned = scan::scan(&root);
    let pinned_srcs: std::collections::HashSet<String> = opts
        .pinned
        .iter()
        .flat_map(|(s, _)| s.slots.iter().map(|sl| sl.src.clone()))
        .collect();
    if !pinned_srcs.is_empty() {
        scanned.images.retain(|p| !pinned_srcs.contains(&rel(p)));
    }
    say(&format!(
        "scan: {} images ({} HEIC skipped, {} RAW skipped, {} unknown skipped)",
        scanned.images.len(),
        scanned.skipped_heic,
        scanned.skipped_raw,
        scanned.skipped_other
    ));
    if scanned.skipped_heic > 0 || scanned.skipped_raw > 0 {
        say("note: this platform has no system decoder for HEIC or RAW; those photos are left out");
    }
    // The folder gave nothing to work with: a named refusal, never an album
    // of zero pages presented as a success. Nothing has been written yet.
    if scanned.images.is_empty() {
        let detail = match (
            scanned.skipped_heic,
            scanned.skipped_raw,
            scanned.skipped_other,
        ) {
            (0, 0, 0) => "le dossier ne contient aucune image (JPEG, PNG, HEIC ou RAW)".to_string(),
            (h, r, o) => format!(
                "aucune image lisible : {h} HEIC et {r} RAW que cette machine ne décode pas, \
                 {o} fichiers dans des formats non pris en charge"
            ),
        };
        anyhow::bail!("aucune photo exploitable : {detail}");
    }

    // A Takeout writes `IMG-edited.jpg` next to `IMG.jpg`: keeping both is
    // the same photograph twice in the book, so the edited version wins and
    // the original leaves here, before anything is measured on it. It is
    // counted and carried by the relevé into `curation.json`: an album that
    // quietly loses a photo is an album that lies.
    let editees;
    (scanned.images, editees) = ecarte_originales_editees(scanned.images);
    if !editees.is_empty() {
        say(&format!(
            "takeout : {} originales écartées, leur version éditée est gardée",
            editees.len()
        ));
    }

    // 2. metadata + thumbnails + analysis, in parallel. The longest phase by
    // far, so it reports counts as it goes: a progress bar with nothing to
    // say for ten seconds is a frozen app to the person watching.
    // A file the decoder refuses is not dropped on the floor: it is kept,
    // with its reason, and lands in the curation report like any other
    // set-aside. An unreadable file the user cannot see is how an album
    // quietly loses photos.
    enum Analysed {
        Photo(Box<Photo>),
        Unreadable(PathBuf, String),
    }
    let cache = thumb::ThumbCache::new(out)?;
    let total = scanned.images.len();
    let done = std::sync::atomic::AtomicUsize::new(0);
    let analysed: Vec<Analysed> = scanned
        .images
        .par_iter()
        .map_init(face::new_detector, |det, path| {
            if cancelled() {
                return None; // drain the queue fast, the check below bails
            }
            let n = done.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
            if n % 20 == 0 || n == total {
                say(&format!("analyze: {n}/{total}"));
            }
            let meta = meta::read(path);
            let img = match cache.get(path, meta.orientation) {
                Ok(i) => i,
                Err(e) => {
                    // File name only: this line travels to the app's
                    // progress panel and to the file log, and a full path
                    // names people and places.
                    let nom = path
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_default();
                    say(&format!("skip {nom}: {e:#}"));
                    return Some(Analysed::Unreadable(path.clone(), format!("{e:#}")));
                }
            };
            let analysis = analyze::analyze(&img);
            let faces = face::face_boxes(det.as_mut(), &img);
            let focal = face::focal_from_boxes(&faces);
            // Original size, oriented. Header read only, no decode. Falls
            // back to the thumbnail size, which understates the pixels and
            // keeps the composer conservative about big cells.
            let orig = crate::heic::oriented_dimensions(path, meta.orientation)
                .unwrap_or((analysis.width, analysis.height));
            Some(Analysed::Photo(Box::new(Photo {
                path: path.clone(),
                meta,
                analysis,
                orig,
                faces,
                focal,
            })))
        })
        .flatten()
        .collect();
    anyhow::ensure!(!cancelled(), "composition annulée");
    let mut photos: Vec<Photo> = Vec::with_capacity(analysed.len());
    let mut unreadable: Vec<(PathBuf, String)> = Vec::new();
    for a in analysed {
        match a {
            Analysed::Photo(p) => photos.push(*p),
            Analysed::Unreadable(p, e) => unreadable.push((p, e)),
        }
    }
    if !unreadable.is_empty() {
        say(&format!(
            "illisibles : {} fichiers refusés par le décodeur",
            unreadable.len()
        ));
    }
    say(&format!("analyze: {} photos", photos.len()));

    // Everything failed to decode: refuse loudly, before any album file
    // exists. The file names are the whole diagnosis, so they are in the
    // message (names only, never full paths).
    if photos.is_empty() {
        let noms: Vec<String> = unreadable
            .iter()
            .take(12)
            .map(|(p, _)| {
                p.file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_default()
            })
            .collect();
        anyhow::bail!(
            "aucune photo exploitable : les {} fichiers image du dossier sont \
             illisibles ou tronqués ({})",
            unreadable.len(),
            noms.join(", ")
        );
    }

    Ok(Releve {
        version: crate::releve::VERSION,
        racine: root,
        skipped_heic: scanned.skipped_heic,
        skipped_raw: scanned.skipped_raw,
        skipped_other: scanned.skipped_other,
        // The decoder's message stops here, on the progress line above:
        // nothing downstream reads it, and it would churn the fiches at
        // every bump of the image crate.
        illisibles: unreadable.into_iter().map(|(p, _)| p).collect(),
        editees,
        photos,
        vignettes: true,
    })
}

/// The `-edited` rule of a Takeout. It only arms when the base photo
/// carries a Takeout sidecar: `mariage-edited.jpg` exists in ordinary
/// folders too, and setting its original aside there would delete a photo
/// for no reason. Returns the kept images and the (originale, éditée)
/// pairs, sorted — the relevé serializes them, and fiches are deterministic.
fn ecarte_originales_editees(images: Vec<PathBuf>) -> (Vec<PathBuf>, Vec<(PathBuf, PathBuf)>) {
    let noms: std::collections::HashSet<&PathBuf> = images.iter().collect();
    let mut ecartees: std::collections::HashMap<PathBuf, PathBuf> =
        std::collections::HashMap::new();
    for p in &images {
        let Some(stem) = p.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        let Some(racine) = stem.strip_suffix("-edited") else {
            continue;
        };
        let ext = p
            .extension()
            .map(|e| format!(".{}", e.to_string_lossy()))
            .unwrap_or_default();
        let base = p.with_file_name(format!("{racine}{ext}"));
        if noms.contains(&base) && meta::takeout_sidecar_exists(&base) {
            ecartees.insert(base, p.clone());
        }
    }
    if ecartees.is_empty() {
        return (images, Vec::new());
    }
    let gardees: Vec<PathBuf> = images
        .into_iter()
        .filter(|p| !ecartees.contains_key(p))
        .collect();
    let mut paires: Vec<(PathBuf, PathBuf)> = ecartees.into_iter().collect();
    paires.sort();
    (gardees, paires)
}

/// The composing half: curation, chapters, layout, and the files that come
/// out of them. It touches no pixel until its last two steps, the thumbnail
/// index and the preview PDF, which draw the images the analysis worked on —
/// and a relevé read back from its fiches has none. It stops there, and says
/// so.
pub fn composer(releve: Releve, out: &Path, opts: BuildOptions) -> Result<BuildReport> {
    let say = &opts.progress;
    let root = releve.racine.clone();
    // Un `voyage.json` à côté des photos change la façon de découper : une
    // étape est un chapitre (P-s2). Absent, tout ce qui suit est la
    // composition d'avant, à l'octet.
    let (voyage, refus_voyage) = match crate::voyage::composition::lecture(&root) {
        crate::voyage::composition::Lecture::Voyage(v) => (Some(*v), None),
        crate::voyage::composition::Lecture::Refus(r) => (None, Some(r)),
        crate::voyage::composition::Lecture::Absent => (None, None),
    };
    let title = opts
        .title
        .clone()
        .or_else(|| {
            voyage
                .as_ref()
                .map(|v| crate::voyage::composition::sans_emojis(&v.titre).0)
        })
        .unwrap_or_else(|| {
            root.file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| "Album".into())
        });
    fs::create_dir_all(out)?;

    let cancelled = || (opts.cancel)();
    let rel = |p: &Path| {
        p.strip_prefix(&root)
            .unwrap_or(p)
            .to_string_lossy()
            .to_string()
    };

    let vignettes = releve.vignettes;
    let photos_scanned = releve.photos_scannees();
    // An album composed without the photographs carries the relevé it came
    // from: its thumbnails do not exist, so the relevé is the only thing the
    // linter can measure. Written first, because the fiches are this
    // composition's input and not a by-product of it.
    if !vignettes {
        releve.ecrire(&out.join(crate::releve::FICHIER))?;
    }
    let unreadable = releve.illisibles;
    let editees = releve.editees;
    let photos = releve.photos;

    // Capture times, for re-inserting pinned spreads chronologically.
    let times: std::collections::HashMap<String, chrono::NaiveDateTime> = photos
        .iter()
        .map(|p| (rel(&p.path), p.meta.taken))
        .collect();

    // 3. drop junk, dedup bursts and scenes, chapter, cap. Every photo set
    // aside is recorded with its reason: curation.json feeds the sorting view.
    // Face anchors survive into curation.json: a rescued photo is cropped
    // like any other. Keyed by path because the passes only return paths.
    let focals: std::collections::HashMap<PathBuf, [f64; 2]> = photos
        .iter()
        .map(|p| (p.path.clone(), p.focal.unwrap_or_else(model::default_focal)))
        .collect();
    let focal_of = |p: &Path| focals.get(p).copied().unwrap_or_else(model::default_focal);
    let mut discards: Vec<model::Discard> = Vec::new();

    // Unreadable files enter the report first: the sorting view shows the
    // file name without a thumbnail (there is nothing to draw), which is
    // still infinitely better than pretending the file never existed.
    discards.extend(unreadable.iter().map(|p| model::Discard {
        src: rel(p),
        reason: "illisible".into(),
        kept: None,
        focal: model::default_focal(),
    }));

    // Takeout originals whose edited version is in the album. Set aside
    // before analysis, so like the unreadable ones they enter the report
    // with no thumbnail and a default focal — but with their winner named,
    // the way a duplicate names the photo that beat it.
    discards.extend(editees.iter().map(|(originale, editee)| model::Discard {
        src: rel(originale),
        reason: "originale_editee".into(),
        kept: Some(rel(editee)),
        focal: model::default_focal(),
    }));

    // An explicit no comes first: a photo rejected in the user's
    // cataloguing app leaves before anything is compared, whatever else the
    // curation would have called it.
    let (photos, rejected) = pipeline::split_rejected(photos);
    if !rejected.is_empty() {
        say(&format!(
            "notes : {} photos rejetées dans votre logiciel photo, écartées",
            rejected.len()
        ));
    }
    discards.extend(rejected.iter().map(|p| model::Discard {
        src: rel(&p.path),
        reason: "rejetee".into(),
        kept: None,
        focal: focal_of(&p.path),
    }));

    let starred = photos
        .iter()
        .filter(|p| p.meta.rating.is_some_and(|r| r >= 1))
        .count();
    if starred > 0 {
        say(&format!(
            "notes : {starred} photos étoilées, la curation en tient compte"
        ));
    }

    // A small folder gets a smaller curation. The statistical filters
    // (parasite, same-moment, scene windows) are tuned on hundreds of
    // photos; under the threshold they eat the album instead of trimming
    // it, so only the certain rejects apply and the spread budget follows
    // the photos that are actually there.
    // Les photos des planches gardées ont déjà quitté `photos` : elles comptent
    // quand même, sinon presque tout garder ferait d'un grand dossier un petit.
    let gardees: usize = opts.pinned.iter().map(|(s, _)| s.slots.len()).sum();
    let petit = photos.len() + rejected.len() + gardees < pipeline::PETIT_DOSSIER;
    if petit && voyage.is_none() {
        say(&format!(
            "petit dossier ({} photos) : seuls les rejets certains s'appliquent",
            photos.len()
        ));
    }

    // Un voyage se compose d'un seul passage, toutes ses photos placées : ses
    // vignettes n'ont pas d'EXIF, les filtres statistiques ne mesureraient que
    // cela. Les rejets certains (illisible, panorama, définition) restent.
    let petit = petit || voyage.is_some();

    // And a folder where the fingerprint is not the majority's — scanned
    // prints, a Takeout stripped of its sidecars — is not a phone dump with
    // strays in it: the same filter would set the whole archive aside and
    // refuse the album. The rule switches itself off, says so, and the book
    // follows the file dates.
    let sans_empreinte = photos
        .iter()
        .filter(|p| !pipeline::a_une_empreinte(p))
        .count();
    let signal = pipeline::empreinte_est_un_signal(&photos);
    let (photos, junk) = if petit {
        (photos, Vec::new())
    } else if !signal {
        if sans_empreinte > 0 {
            say(&format!(
                "note: empreinte d'appareil absente sur {sans_empreinte} photos sur {} \
                 (ni date EXIF, ni GPS avec modèle) : la majorité, donc rien n'est \
                 écarté pour ça et l'ordre suit les dates de fichier",
                photos.len()
            ));
        }
        (photos, Vec::new())
    } else {
        pipeline::split_junk(photos)
    };
    if !junk.is_empty() {
        say(&format!(
            "junk: {} photos without EXIF date or GPS excluded (screenshots, forwards)",
            junk.len()
        ));
    }
    discards.extend(junk.iter().map(|p| model::Discard {
        src: rel(&p.path),
        reason: "parasite".into(),
        kept: None,
        focal: focal_of(&p.path),
    }));

    let (photos, panos) = pipeline::split_unprintable(photos);
    if !panos.is_empty() {
        say(&format!(
            "panoramas: {} photos trop larges ou trop étroites pour une page",
            panos.len()
        ));
    }
    discards.extend(panos.iter().map(|p| model::Discard {
        src: rel(&p.path),
        reason: "panorama".into(),
        kept: None,
        focal: focal_of(&p.path),
    }));

    // Photos too small to print even in the smallest cell of THIS format
    // (250 ppi floor). A 1 000 px frame holds a mosaic cell at 21 cm and
    // nothing at all at 30 cm: the split depends on the page size.
    let scratch = model::Album::new(&title, &root, opts.trim);
    let g = pdf::geometry(&scratch);
    let min_cell = pdf::slots_for("octo", 8, &g)
        .into_iter()
        .min_by(|a, b| (a.w * a.h).partial_cmp(&(b.w * b.h)).unwrap())
        .expect("octo a des cases");
    let (photos, lowres): (Vec<_>, Vec<_>) = photos.into_iter().partition(|p| {
        crate::print::PRINT_DPI / crate::print::print_scale(&min_cell, p.orig.0, p.orig.1)
            >= crate::audit::MIN_EFFECTIVE_PPI
    });
    if !lowres.is_empty() {
        say(&format!(
            "définition: {} photos trop petites pour ce format",
            lowres.len()
        ));
    }
    discards.extend(lowres.iter().map(|p| model::Discard {
        src: rel(&p.path),
        reason: "definition".into(),
        kept: None,
        focal: focal_of(&p.path),
    }));

    // Le dédoublonnage trie par date de prise de vue : sur un voyage, l'ordre
    // est celui des étapes, et les quasi-jumeaux d'une étape partent à
    // `thin_twins` plus bas.
    let (kept, dups) = if voyage.is_some() {
        (photos, Vec::new())
    } else {
        pipeline::dedup(photos, petit)
    };
    say(&format!("dedup: {} kept", kept.len()));
    discards.extend(dups.iter().map(|(lost, won)| model::Discard {
        src: rel(lost),
        reason: "doublon".into(),
        kept: Some(rel(won)),
        focal: focal_of(lost),
    }));

    // A small folder aims the album at the photos it has, not at the 48
    // spreads the caller asked for: three photos are one spread, not a
    // request the composer chases across five attempts.
    let spreads_target = if petit {
        (kept.len() * 10)
            .div_ceil(opts.densite.photos_per_spread_x10())
            .max(1)
    } else if opts.photos_portees.is_some() {
        // Refaire deux planches d'un livre en rend deux, pas huit.
        opts.spreads
    } else {
        opts.spreads.max(8)
    };
    // A chapter costs a dedicated opening page: too many chapters and the
    // album turns into a procession of solos.
    // Un chapitre rend deux planches au moins : sous douze planches à refaire,
    // quatre chapitres dépasseraient déjà la cible.
    let max_chapters = (spreads_target / 4).clamp((spreads_target / 3).clamp(1, 4), 20);

    // Pour un voyage : une étape, un chapitre, ses photos dans l'ordre de
    // l'étape. `etape_de_chapitre[k]` est le rang de l'étape du chapitre k.
    let mut etape_de_chapitre: Vec<usize> = Vec::new();
    let mut photos_absentes = 0usize;
    let mut hors_etapes: Vec<PathBuf> = Vec::new();
    let (natural, mut base) = if let Some(v) = &voyage {
        let mut par_src: std::collections::HashMap<String, Photo> =
            kept.into_iter().map(|p| (rel(&p.path), p)).collect();
        let epinglees: std::collections::HashSet<&str> = opts
            .pinned
            .iter()
            .flat_map(|(sp, _)| sp.slots.iter().map(|sl| sl.src.as_str()))
            .collect();
        let mut cs = Vec::with_capacity(v.etapes.len());
        for (i, e) in v.etapes.iter().enumerate() {
            let mut ph = Vec::new();
            for f in &e.photos {
                match par_src.remove(&f.fichier) {
                    Some(p) => ph.push(p),
                    // Écartée plus haut (définition, panorama) ou tenue par
                    // une planche épinglée : on la sait ailleurs. Seule une
                    // photo que le dossier n'a pas est absente.
                    None if times.contains_key(&f.fichier)
                        || epinglees.contains(f.fichier.as_str()) => {}
                    None => photos_absentes += 1,
                }
            }
            let debut = e.debut.naive_utc();
            cs.push(pipeline::Chapter {
                photos: ph,
                start: debut,
                end: e.fin.map_or(debut, |f| f.naive_utc()),
            });
            etape_de_chapitre.push(i);
        }
        // Des photos que le dossier a et qu'aucune étape ne nomme : ni
        // posées, ni perdues en silence, elles vont à la réserve.
        hors_etapes = par_src.into_values().map(|p| p.path).collect();
        hors_etapes.sort();
        (cs.len(), cs)
    } else {
        let chapters = pipeline::chapters(kept);
        (
            chapters.len(),
            pipeline::merge_chapters(chapters, max_chapters),
        )
    };
    let twins: Vec<_> = base.iter_mut().flat_map(pipeline::thin_twins).collect();
    // Same-moment capping is a statistical filter: off on small folders,
    // where three frames of one minute may be the whole event.
    let moments: Vec<_> = if petit {
        Vec::new()
    } else {
        base.iter_mut().flat_map(pipeline::cap_moments).collect()
    };
    if !twins.is_empty() || !moments.is_empty() {
        say(&format!(
            "thinning: {} near-identical frames, {} extra frames of the same moment",
            twins.len(),
            moments.len()
        ));
    }
    discards.extend(twins.iter().map(|(lost, won)| model::Discard {
        src: rel(lost),
        reason: "jumeau".into(),
        kept: Some(rel(won)),
        focal: focal_of(lost),
    }));
    discards.extend(moments.iter().map(|(lost, won)| model::Discard {
        src: rel(lost),
        reason: "meme_moment".into(),
        kept: Some(rel(won)),
        focal: focal_of(lost),
    }));

    // 4. compose spreads. How many photos a spread holds depends on their
    // orientation and their scores, so the budget is aimed rather than
    // computed: compose, measure, correct. Composition costs nothing, no
    // image is touched here.
    // On a small folder the correction loop is off with the other
    // statistical filters: chasing a spread target by trimming photos is
    // how three photos become one planche. One pass, every photo placed,
    // and the album is as long as it is.
    //
    // That last paragraph is why the app can propose several albums: the
    // pipeline above is what costs, chaptering and layout are arithmetic on
    // data already in memory. Composing three proposals costs three passes
    // of the cheap half and one pass of the expensive one.
    anyhow::ensure!(!cancelled(), "composition annulée");

    // Le jour du colophon. L'horloge, sauf quand `SOURCE_DATE_EPOCH` est
    // posé : la même lecture que l'instant déclaré dans le PDF, donc un
    // build reproductible l'est jusqu'à la date qu'il imprime.
    let aujourdhui = opts
        .aujourdhui
        .unwrap_or_else(|| crate::pdfx::stamp().date_naive());

    // Ce que la composition d'un voyage utilise (P-s2) : le réglage des
    // mentions, la mesure du texte dans la face de l'album (la même que
    // l'émetteur et le linter), les étapes dont une planche gardée à la main
    // porte déjà le titre, et le bilan de chaque composition.
    let reglage_voyage = opts
        .legendes
        .unwrap_or_else(|| crate::voyage::composition::legendes_par_defaut(opts.langue));
    // Le réglage que l'album portera : celui qu'on a demandé ; sinon, pour un
    // voyage à sa première composition, le défaut ; sinon (« Rien »), aucun.
    let legendes_album = opts.legendes.or_else(|| {
        (voyage.is_some() && opts.legendes_de_voyage_par_defaut).then_some(reglage_voyage)
    });
    let face_voyage =
        crate::font::face_album(out, opts.police.as_ref().map(|p| p.fichier.as_str()));
    let mesure_face = |t: &str, pt: f64| face_voyage.face.largeur_mm(t, pt);
    let deja_ouvertes: std::collections::HashSet<String> = opts
        .pinned
        .iter()
        .filter_map(|(sp, _)| sp.caption.clone())
        .collect();
    let resumes_voyage: std::cell::RefCell<Vec<Vec<crate::voyage::composition::Resume>>> =
        std::cell::RefCell::new(Vec::new());
    // Rang d'une photo dans le livre du voyage : (étape, 0 pour la page de
    // texte, 1 + rang dans l'étape pour une photo). Les planches épinglées
    // retrouvent ainsi leur place par l'ordre du voyage, pas par une date.
    let ordre_voyage: std::collections::HashMap<&str, (usize, usize)> = voyage
        .as_ref()
        .map(|v| {
            v.etapes
                .iter()
                .enumerate()
                .flat_map(|(i, e)| {
                    e.photos
                        .iter()
                        .enumerate()
                        .map(move |(j, p)| (p.fichier.as_str(), (i, j + 1)))
                })
                .collect()
        })
        .unwrap_or_default();
    // Les cartes que cette composition pose : celles de la règle ou de l'album
    // d'avant, moins celles qu'une planche gardée porte déjà (P-s5).
    let plage_de_carte = |o: &model::Objet| o.contenu.plage_de_carte();
    let cartes_a_poser: Vec<crate::voyage::composition::PageDeCarte> = voyage
        .as_ref()
        .map(|v| {
            let deja: std::collections::HashSet<(usize, usize)> = opts
                .pinned
                .iter()
                .flat_map(|(sp, _)| sp.objets.iter())
                .filter_map(plage_de_carte)
                .collect();
            crate::voyage::composition::pages_de_cartes(v, &opts.cartes, &deja)
        })
        .unwrap_or_default();
    let rang_de = |s: &model::Spread| -> Option<(usize, usize)> {
        let v = voyage.as_ref()?;
        // Une planche qui porte le titre d'une étape en est l'ouverture : rang 0
        // de l'étape, même si la photo qu'elle met en tête est la dernière de
        // l'étape (l'ouverture prend la mieux notée).
        let de_titre = s.caption.as_deref().and_then(|c| {
            v.etapes
                .iter()
                .position(|e| crate::voyage::composition::sans_emojis(&e.nom).0 == c)
                .map(|i| (i, 0))
        });
        de_titre
            .or_else(|| {
                s.slots
                    .iter()
                    .filter_map(|sl| ordre_voyage.get(sl.src.as_str()).copied())
                    .min()
            })
            // Une planche qui ne porte qu'une carte s'ouvre devant l'étape où
            // la carte commence.
            .or_else(|| {
                s.objets
                    .iter()
                    .find_map(plage_de_carte)
                    .map(|(debut, _)| (debut, 0))
            })
    };

    let album_id = opts
        .album_id
        .clone()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(crate::portable::nouvel_id);
    let compose_une = |densite: layout::Densite,
                       cible: usize|
     -> (model::Album, Vec<model::Discard>, usize, Ecart) {
        let mut album = model::Album::new(&title, &root, opts.trim);
        album.album_id = album_id.clone();
        album.cover = opts.cover.clone();
        album.densite = densite;
        album.reglages = opts.reglages.clone();
        album.police = opts.police.clone();
        album.police_titres = opts.police_titres.clone();
        album.taille_legendes = opts.taille_legendes;
        album.police_legendes = opts.police_legendes.clone();
        album.theme = opts.theme.clone();

        let total_kept: usize = base.iter().map(|c| c.photos.len()).sum();
        let mut budget = if petit {
            total_kept
        } else {
            opts.photos_portees
                .unwrap_or(cible * densite.photos_per_spread_x10() / 10)
        };
        // Une recomposition vise la longueur d'un livre qui existe : elle la
        // cherche au plus près. L'à-peu-près d'une création, repris comme
        // cible à chaque passage, ferait dériver le livre.
        let (attempts, tolerance, plancher) = match opts.photos_portees {
            _ if petit => (1, 0, 0),
            Some(_) => (20, 0, cible),
            // Never starved below two photos per requested spread: fewer
            // photos never means fewer spreads once chapters run on minimums.
            None => (16, 2, cible * 2),
        };
        // Le budget cherche d'abord ; des chapitres entiers y entrent ou en
        // sortent d'un coup, et il peut rebondir entre un livre trop court et
        // un livre trop long. La cadence prend alors le relais, plus fine.
        let mut essayes = std::collections::HashSet::new();
        let mut meilleur = (usize::MAX, budget, 0);
        let mut affine = false;
        let mut photos_kept = 0;
        let mut cadence = 100usize;
        // Keep the attempt closest to the target: on fragmented sets the
        // spread count can refuse to follow the budget, and the last attempt
        // is then the worst one, not the best.
        let mut best: Option<(usize, Vec<model::Spread>, usize, Ecart)> = None;
        for attempt in 0..attempts {
            let mut trial = base.clone();
            if !petit && cible == 0 {
                // Tout le livre est gardé : rien à composer, le reste attend
                // dans la réserve.
                trial.iter_mut().for_each(|c| c.photos.clear());
            } else if !petit {
                let caps = pipeline::allocate_budget(&trial, budget);
                for (c, cap) in trial.iter_mut().zip(caps) {
                    pipeline::cap_chapter(c, cap);
                }
            }

            let mut composer =
                layout::Composer::avec_densite(&album, densite).a_la_cadence(cadence);
            if petit || voyage.is_some() {
                composer = composer.avec_toutes_les_photos();
            }
            if voyage.is_some() {
                composer = composer.avec_mosaique_de_secours();
            }
            if voyage.is_none() && !petit {
                pipeline::rattacher_les_solitaires(&mut trial, |c| {
                    let faites = composer.clone().compose(c, None, &root);
                    faites.len() == 1 && faites[0].slots.len() == 1
                });
            }
            // Captions are worked out for the run of chapters at once, not one
            // by one: whether a place is worth naming depends on the chapter
            // before it.
            let captions = if voyage.is_some() {
                vec![None; trial.len()]
            } else {
                chapter_captions(&trial, opts.langue)
            };
            let mut spreads: Vec<model::Spread> = Vec::new();
            let mut resumes: Vec<crate::voyage::composition::Resume> = Vec::new();
            // A chapter the composer emptied keeps its title here: no blank
            // spread is made up for it, the report names it (1.1-a2).
            let mut vides: Vec<String> = Vec::new();
            // Le texte d'un voyage attend ses pages : une planche n'a jamais une
            // page blanche, ses deux faces sont du texte ou un texte et des
            // photos (`voyage::composition::Flux`).
            let mut flux = crate::voyage::composition::Flux::default();
            for (k, (c, caption)) in trial.iter().zip(captions).enumerate() {
                let mut titre = caption.clone().unwrap_or_default();
                let faites = if let Some(v) = &voyage {
                    use crate::voyage::composition as vc;
                    let e = &v.etapes[etape_de_chapitre[k]];
                    let (nom, n1) = vc::sans_emojis(&e.nom);
                    let (recit, n2) = match e.recit.as_deref() {
                        Some(r) => {
                            let (t, n) = vc::sans_emojis(r);
                            (Some(t), n)
                        }
                        None => (None, 0),
                    };
                    let mention = legendes_album.and_then(|r| vc::mention(e, &r));
                    let g = *composer.geometrie();
                    let recit = recit
                        .as_deref()
                        .map(str::trim)
                        .filter(|r| !r.is_empty())
                        .map(String::from);
                    let bloc = vc::Bloc {
                        titre: nom.clone(),
                        mention,
                        recit: recit.clone(),
                    };
                    let legende = Some(nom.clone()).filter(|n| !n.is_empty());
                    let rang = resumes.len();
                    let mut sp = Vec::new();
                    // Les cartes qui s'ouvrent à cette étape, avant elle.
                    for page in cartes_a_poser
                        .iter()
                        .filter(|p| p.debut == etape_de_chapitre[k])
                    {
                        flux.carte(&g, &mesure_face, page.clone(), &mut resumes, &mut sp);
                    }
                    let neuf = |placement| {
                        vc::Resume::neuf(
                            &g,
                            &nom,
                            recit.as_deref(),
                            n1 + n2,
                            placement,
                            &mesure_face,
                        )
                    };
                    if deja_ouvertes.contains(&nom) {
                        // Une planche gardée à la main porte le titre : elle est
                        // l'ouverture, les photos restantes se composent à la suite.
                        flux.vider(&g, &mesure_face, &mut resumes, &mut sp);
                        resumes.push(neuf(vc::Placement::PhotosSeules));
                        if !c.photos.is_empty() {
                            sp.extend(composer.compose(c, None, &root));
                        }
                    } else if composer.photos_posables(c, &root) > 0 {
                        let placement = match &recit {
                            None => vc::Placement::PhotosSeules,
                            Some(_)
                                if vc::poids(&g, &bloc, &mesure_face)
                                    <= vc::lignes_pour_etre_court(&g) =>
                            {
                                vc::Placement::ACote
                            }
                            Some(_) => vc::Placement::EnPage,
                        };
                        resumes.push(neuf(placement));
                        if recit.is_some() {
                            flux.ajouter(
                                &g,
                                &mesure_face,
                                bloc,
                                rang,
                                false,
                                &mut resumes,
                                &mut sp,
                            );
                        }
                        flux.ouvrir(
                            &mut composer,
                            &mesure_face,
                            &root,
                            c,
                            legende,
                            &mut resumes,
                            &mut sp,
                        );
                    } else if recit.is_none() {
                        // Ni photo posable ni récit : rien à poser, le bilan le dit.
                        resumes.push(neuf(vc::Placement::Rien));
                    } else {
                        resumes.push(neuf(vc::Placement::PageDeTexte));
                        flux.ajouter(&g, &mesure_face, bloc, rang, true, &mut resumes, &mut sp);
                    }
                    titre = nom;
                    sp
                } else {
                    composer.compose(c, caption, &root)
                };
                if faites.is_empty() && !c.photos.is_empty() {
                    vides.push(titre);
                }
                spreads.extend(faites);
            }
            // Le texte qui attend encore : la dernière planche du livre.
            if voyage.is_some() {
                let g = *composer.geometrie();
                flux.vider(&g, &mesure_face, &mut resumes, &mut spreads);
            }
            // What the spreads show, not what the chapters held: the composer
            // leaves a photo no cell prints in the reserve (1.1-a).
            let kept = spreads.iter().map(|s| s.slots.len()).sum();
            let ecart = (composer.trop_petites.len(), vides);
            if voyage.is_some() {
                resumes_voyage.borrow_mut().push(resumes);
            }

            let got = spreads.len();
            let ecart_planches = got.abs_diff(cible);
            let off = if opts.photos_portees.is_some() {
                ecart_planches
            } else {
                ecart_planches * 100 / cible.max(1)
            };
            if best.as_ref().is_none_or(|(b, ..)| off < *b) {
                best = Some((off, spreads, kept, ecart));
            }
            if off <= tolerance || attempt == attempts - 1 || got == 0 {
                break;
            }
            essayes.insert((budget, cadence));
            if off < meilleur.0 {
                meilleur = (off, budget, got);
            }
            let mut rendu = got;
            if !affine {
                // Aim the next budget at the target, damped so it cannot
                // oscillate.
                let vise = ((budget + budget * cible / got) / 2).max(plancher);
                // Tout le dossier y est et le livre reste court : ses photos
                // s'étalent sur plus de planches.
                let epuise = got < cible && budget >= total_kept;
                if !epuise && attempt < attempts / 2 && !essayes.contains(&(vise, cadence)) {
                    budget = vise;
                    continue;
                }
                affine = true;
                if epuise {
                    budget = total_kept;
                } else {
                    (_, budget, rendu) = meilleur;
                }
            }
            let mut vise = (cadence * rendu / cible.max(1)).clamp(CADENCE_MIN, CADENCE_MAX);
            while essayes.contains(&(budget, vise)) {
                vise = if rendu < cible { vise - 5 } else { vise + 5 };
            }
            if !(CADENCE_MIN..=CADENCE_MAX).contains(&vise) {
                break;
            }
            cadence = vise;
        }
        let mut ecart = (0, Vec::new());
        if let Some((_, spreads, kept, e)) = best {
            album.spreads = spreads;
            photos_kept = kept;
            ecart = e;
        }

        // Re-insert the pinned spreads where their photos belong in time. A
        // pinned spread's own photos are unknown to `times` (withdrawn above),
        // so already-inserted pinned spreads are transparent to the scan and
        // the original order between them holds.
        if !opts.pinned.is_empty() {
            // La plus ancienne photo de la planche, comme l'ancre : la première
            // case d'un montage n'en porte pas la première photo.
            let time_of = |s: &model::Spread| {
                s.slots
                    .iter()
                    .filter_map(|sl| times.get(&sl.src))
                    .min()
                    .copied()
            };
            let mut last_at: Option<usize> = None;
            for (spread, anchor) in &opts.pinned {
                let at = match anchor {
                    // Un voyage range ses planches par l'ordre des étapes :
                    // la date d'un fichier téléchargé ne dit rien du livre.
                    _ if rang_de(spread).is_some() => {
                        let r = rang_de(spread);
                        // Une carte seule passe devant les planches de son étape,
                        // pas derrière.
                        let carte_seule = spread.caption.is_none()
                            && spread.slots.is_empty()
                            && spread.objets.iter().any(|o| plage_de_carte(o).is_some());
                        album
                            .spreads
                            .iter()
                            .position(|s| {
                                rang_de(s).zip(r).is_some_and(|(a, b)| {
                                    if carte_seule {
                                        a >= b
                                    } else {
                                        a > b
                                    }
                                })
                            })
                            .unwrap_or(album.spreads.len())
                    }
                    Some(t) => album
                        .spreads
                        .iter()
                        .position(|s| time_of(s).is_some_and(|st| st > *t))
                        .unwrap_or(album.spreads.len()),
                    // No time at all (a text page opening the album): right
                    // after the previous pinned spread, else at the front.
                    None => last_at.map(|i| i + 1).unwrap_or(0),
                };
                album.spreads.insert(at, spread.clone());
                last_at = Some(at);
            }
        }

        // The colophon page, on by default: the software was called Colophon
        // and did not print one. The facts travel in album.json, the page
        // itself is an ordinary spread at the end of the book, so it counts
        // in the pagination the suppliers sanction without a single special
        // case. The Envoi screen takes it away in one click.
        album.colophon = Some(crate::colophon::faits(
            &base,
            photos_kept,
            photos_scanned,
            aujourdhui,
        ));
        // Les dates et les lieux d'un voyage sont ceux de ses étapes : les
        // vignettes n'ont pas d'EXIF, et la page de garde comme la couverture
        // les lisent ici.
        if let (Some(v), Some(f)) = (&voyage, album.colophon.as_mut()) {
            let jours: Vec<chrono::NaiveDate> = v
                .etapes
                .iter()
                .filter_map(crate::voyage::composition::jour_local)
                .collect();
            f.debut = jours.iter().min().copied();
            f.fin = jours.iter().max().copied();
            let mut lieux: Vec<String> = Vec::new();
            for e in &v.etapes {
                if let Some(l) = crate::voyage::composition::lieu_nomme(e) {
                    let l = crate::voyage::composition::sans_emojis(l).0;
                    if !lieux.contains(&l) {
                        lieux.push(l);
                    }
                }
            }
            lieux.truncate(6);
            f.lieux = lieux;
        }
        // La page « Destinations » (C-s5) : la carte des photos, pleine page,
        // proposée à la première composition d'un album sans voyage quand ses
        // photos placées donnent au moins deux lieux ; reposée par une
        // recomposition seulement si l'album d'avant la portait. Elle ira
        // juste après le faux-titre, posé plus bas.
        let destinations = if voyage.is_none() {
            destinations(&album, &opts.cartes, &opts.pinned, &base)
        } else {
            None
        };
        if let Some(f) = album.colophon.as_mut() {
            let cartes = || {
                album
                    .spreads
                    .iter()
                    .flat_map(|s| s.objets.iter())
                    .chain(destinations.iter().flat_map(|s| s.objets.iter()))
                    .filter_map(|o| match &o.contenu {
                        model::Contenu::Carte { source, reglages } => Some((source, reglages)),
                        _ => None,
                    })
            };
            f.carte = cartes().next().is_some();
            // Les noms d'une carte des photos viennent de GeoNames (CC BY) :
            // le crédit est dû dès qu'une carte en écrit.
            // Le relief d'un fond détaillé aussi : les organismes de tous les
            // relevés de l'album, trop plutôt que pas assez.
            if cartes().any(|(_, r)| r.fond == crate::carte::FondDeCarte::Detaille) {
                f.relief = crate::carte::releve::organismes(out);
            }
            f.noms_de_lieux = cartes().any(|(s, r)| *s == model::SourceCarte::Photos && r.noms);
        }
        if let (true, Some(f)) = (opts.colophon, &album.colophon) {
            album.spreads.push(crate::colophon::spread(
                f,
                opts.trim,
                env!("CARGO_PKG_VERSION"),
                opts.langue,
            ));
        }

        // La page de chiffres (P-s6), avant le colophon, dans un voyage qui la
        // demande. Le réglage est celui de l'album, la planche en est dérivée.
        album.chiffres = false;
        if let (true, Some(v)) = (opts.chiffres, &voyage) {
            album.chiffres = true;
            crate::voyage::chiffres::poser(&mut album, v, opts.langue);
        }

        // And the half-title at the other end, from the same facts: the
        // title, the days, the towns. Inserted after the pinned spreads have
        // found their places, so it opens the book whatever else was kept.
        if let (true, Some(f)) = (opts.garde, &album.colophon) {
            let g = crate::pdf::geometry(&album);
            let titre = crate::cover::titre_du_livre(&album).to_string();
            let garde = crate::garde::spread(&titre, f, crate::garde::place(&g), opts.langue);
            album.spreads.insert(0, garde);
        }
        if let Some(d) = destinations {
            let apres_la_garde = usize::from(
                opts.garde
                    && album
                        .spreads
                        .first()
                        .is_some_and(|s| s.template == crate::garde::TEMPLATE),
            );
            album.spreads.insert(apres_la_garde, d);
        }

        // La page 1 ne porte aucune photo : sans faux-titre, le livre s'ouvre
        // sur une planche vide. Sa gauche est collée dans la couverture chez
        // qui relie page par page, et une photo seule à droite, juste derrière
        // la couverture, n'était pas ce qu'on attend d'un livre. Une première
        // planche déjà sans photo (le faux-titre, une page de texte épinglée)
        // tient ce rôle, et on n'en ajoute pas une seconde.
        //
        // Dans un voyage, la première planche peut être une planche de texte de
        // la composition (des étapes sans photo regroupées) : sa page de gauche
        // porterait du texte que l'imprimeur ne tire pas. Le livre s'ouvre alors
        // sur la planche blanche, comme avec une photo.
        let ouvre_sur_du_texte = voyage.is_some()
            && album
                .spreads
                .first()
                .is_some_and(|s| s.template == "vide" && !s.objets.is_empty());
        if album.spreads.first().is_some_and(|s| !s.slots.is_empty()) || ouvre_sur_du_texte {
            album.spreads.insert(0, crate::model::Spread::vide());
        }

        // La couverture, quand personne n'en a encore choisi. Sans elle,
        // `cover.rs` retombe sur le nom du dossier sans photo : c'est la
        // planche blanche partie à l'impression le 21/09, 0,12 % d'encre.
        // Une photo du livre, le titre de l'album, les dates de la page de
        // garde ; une main la change dans Couverture, et la recomposition
        // porte ensuite la sienne (`opts.cover`).
        let couverture_neuve = album.cover.is_none();
        if album.cover.is_none() {
            let par_src: std::collections::HashMap<String, &Photo> = base
                .iter()
                .flat_map(|c| c.photos.iter())
                .map(|p| (rel(&p.path), p))
                .collect();
            // La surface de la photo sur la couverture de chaque profil,
            // mesurée sur ce livre-ci : le dos dépend du nombre de pages.
            let surfaces: Vec<(crate::pdf::Rect, f64)> = crate::printer::PrinterProfile::tous()
                .iter()
                .map(|p| (crate::cover::photo_rect_du_profil(&album, p), p.min_ppi))
                .collect();
            let imprimable = |(w, h): (u32, u32)| {
                surfaces
                    .iter()
                    .all(|(r, min)| crate::print::effective_ppi(r, w, h, 1.0) >= *min)
            };
            let dans_le_livre: Vec<(&str, f64, (u32, u32), bool)> = album
                .spreads
                .iter()
                .flat_map(|s| s.slots.iter())
                .filter_map(|sl| {
                    par_src.get(&sl.src).map(|p| {
                        (
                            sl.src.as_str(),
                            p.effective_score(),
                            p.orig,
                            imprimable(p.orig),
                        )
                    })
                })
                .collect();
            // La couverture de la source, quand le dossier l'a : celle que le
            // voyageur avait choisie passe avant le choix de la machine.
            let de_la_source = voyage
                .as_ref()
                .and_then(|v| v.couverture.as_deref())
                .filter(|f| par_src.contains_key(*f));
            album.cover = de_la_source
                .or_else(|| photo_de_couverture(&dans_le_livre))
                .map(|src| {
                    let focal = par_src[src].focal.unwrap_or_else(model::default_focal);
                    model::Cover {
                        title: title.clone(),
                        subtitle: album
                            .colophon
                            .as_ref()
                            .and_then(|f| crate::garde::ligne_des_dates(f, opts.langue))
                            .unwrap_or_default(),
                        photo: Some(model::Slot::new(src.to_string(), focal)),
                        back_text: String::new(),
                        fond: None,
                        ..Default::default()
                    }
                });
        }

        // Le thème que l'album nomme et que ce build connaît (T-s2) : les planches
        // que cette composition vient de construire reprennent ses fonds de page,
        // les planches gardées gardent les leurs, et une couverture faite ici
        // prend celui du thème (celle qu'une main a réglée est reportée, intacte).
        // Un nom que ce build ne connaît pas ne fait rien. Le rendu, lui, ne lit
        // jamais `album.theme`.
        if let Some(t) = opts.theme.as_deref().and_then(crate::theme::par_id) {
            album = crate::theme::reposer_fonds(&album, t);
            if let (true, Some(c), Some(f)) =
                (couverture_neuve, album.cover.as_mut(), &t.couverture_fond)
            {
                c.fond = Some(f.clone());
            }
        }

        // Les dates et les lieux sous les photos, sur les planches de cette
        // proposition, épinglées comprises : une mention se dérive de la
        // photo, elle n'est jamais le travail de personne.
        album.legendes = legendes_album;
        album.apercu = opts.apercu.clone();
        album.pays_refuses = opts.pays_refuses.clone();
        crate::legende::poser_mentions(&mut album);

        // Photos that survived curation but not this proposal's own spread
        // budget. Per proposal, because a tighter book sets more of them
        // aside: the sorting view has to tell the truth about the album on
        // screen, not about the one that was not chosen.
        let shown: std::collections::HashSet<String> = album
            .spreads
            .iter()
            .flat_map(|s| s.slots.iter().map(|sl| sl.src.clone()))
            .collect();
        let hors_budget: Vec<model::Discard> = base
            .iter()
            .flat_map(|c| c.photos.iter())
            .filter_map(|photo| {
                let src = rel(&photo.path);
                (!shown.contains(&src)).then(|| model::Discard {
                    src,
                    reason: "hors_budget".into(),
                    kept: None,
                    focal: focal_of(&photo.path),
                })
            })
            .chain(hors_etapes.iter().map(|p| model::Discard {
                src: rel(p),
                reason: "hors_budget".into(),
                kept: None,
                focal: focal_of(p),
            }))
            .collect();

        (album, hors_budget, photos_kept, ecart)
    };

    // The proposal the caller asked for comes first and stays the default;
    // the others are alternatives the creation screen shows beside it. An
    // empty list is the old behaviour, one album, unchanged.
    let specs: Vec<VarianteSpec> = std::iter::once(VarianteSpec {
        id: "demandee".into(),
        nom: "Comme demandé".into(),
        about: String::new(),
        densite: opts.densite,
        spreads: spreads_target,
    })
    .chain(opts.variantes.iter().cloned())
    .collect();

    let mut composees: Vec<(VarianteSpec, model::Album, Vec<model::Discard>, usize)> =
        Vec::with_capacity(specs.len());
    // Only the proposal asked for: the variants' résumés carry no such count.
    let mut ecart: Ecart = (0, Vec::new());
    for spec in specs {
        anyhow::ensure!(!cancelled(), "composition annulée");
        let (album, hors_budget, kept, e) = compose_une(spec.densite, spec.spreads);
        if composees.is_empty() {
            ecart = e;
        } else {
            say(&format!(
                "variante {} : {} planches",
                spec.id,
                album.spreads.len()
            ));
        }
        composees.push((spec, album, hors_budget, kept));
    }
    let (trop_petites, chapitres_vides) = ecart;
    let bilan_voyage = match (&voyage, refus_voyage) {
        (Some(v), _) => {
            let rs = resumes_voyage.borrow();
            let mut b = crate::voyage::composition::Bilan::de(
                &title,
                v.etapes.len(),
                rs.first().map_or(&[][..], |r| &r[..]),
            );
            b.photos_absentes = photos_absentes;
            b.cartes = cartes_a_poser.len();
            b.photos_hors_etapes = hors_etapes.len();
            b.couverture_de_la_source = v.couverture.as_deref().is_some_and(|f| {
                composees[0]
                    .1
                    .cover
                    .as_ref()
                    .and_then(|c| c.photo.as_ref())
                    .is_some_and(|p| p.src == f)
            });
            Some(b)
        }
        (None, Some(r)) => Some(crate::voyage::composition::Bilan {
            refus: Some(r),
            ..Default::default()
        }),
        (None, None) => None,
    };
    if let Some(b) = &bilan_voyage {
        for phrase in b.phrases() {
            say(&phrase);
        }
    }
    // The first proposal is the one asked for, and the album this build
    // opens. It is written under its own name too: the choice screen has to
    // be able to come back to it after showing another.
    let (album, hors_budget, photos_kept) = {
        let (_, a, h, k) = &composees[0];
        (a.clone(), h.clone(), *k)
    };
    if trop_petites > 0 {
        say(&phrase_trop_petites(trop_petites));
    }
    for titre in &chapitres_vides {
        say(&phrase_chapitre_vide(titre));
    }

    say(&format!(
        "chapters: {} (from {natural} natural, {photos_kept} photos kept)",
        base.len()
    ));
    say(&format!(
        "layout: {} spreads for ~{spreads_target} asked, pages de {:.0} × {:.0} mm",
        album.spreads.len(),
        opts.trim.w,
        opts.trim.h
    ));

    // The album came out empty: every photo was set aside. Writing an
    // album.json and a PDF of zero pages here would present a failure as a
    // success, which is the one forbidden outcome. Refuse, with the counts
    // that explain it, and write nothing. Pinned spreads are user work and
    // count as content even without photos (a text page, say).
    if !album.spreads.iter().any(|s| !s.slots.is_empty()) && opts.pinned.is_empty() {
        let mut par_raison: std::collections::BTreeMap<&str, usize> =
            std::collections::BTreeMap::new();
        for d in &discards {
            *par_raison.entry(d.reason.as_str()).or_default() += 1;
        }
        let resume: Vec<String> = par_raison.iter().map(|(r, n)| format!("{n} {r}")).collect();
        anyhow::bail!(
            "aucune photo exploitable : les {photos_scanned} images du dossier \
             ont toutes été écartées ({}) ; aucun album n'a été écrit",
            resume.join(", ")
        );
    }
    // 5. album.json, plus the thumbnail index. Cache filenames hash the
    // absolute path and mtime, which no reader can recompute: without this
    // index an album folder is unreadable on another machine.
    //
    // Curation splits in two here: what every proposal set aside for the same
    // reason (junk, panoramas, definition, duplicates, twins), and what each
    // proposal's own spread budget left out. The sorting view has to tell the
    // truth about the album on screen, not about the one nobody chose.
    let commun = discards.clone();
    discards.extend(hors_budget);
    say(&format!("curation: {} photos set aside", discards.len()));

    // The proposals not chosen, written beside the default one. They cost one
    // JSON file each, the thumbnails being shared, and the alternative to
    // keeping them is recomposing the folder from scratch. The first save
    // takes them away: past a hand edit they stop being an offer and become a
    // stale copy of somebody's work.
    let mut variantes: Vec<VarianteResume> = Vec::new();
    for (i, (spec, autre, hors, kept)) in composees.iter().enumerate() {
        let mut curation = commun.clone();
        curation.extend(hors.iter().cloned());
        fs::write(
            out.join(format!("album.{}.json", spec.id)),
            serde_json::to_string_pretty(autre)?,
        )?;
        fs::write(
            out.join(format!("curation.{}.json", spec.id)),
            serde_json::to_string_pretty(&curation)?,
        )?;
        // The one asked for is the album itself, not an alternative beside it.
        if i > 0 {
            variantes.push(VarianteResume::de(spec, autre, *kept));
        }
    }

    // La curation d'abord : `album.json` (schéma 7) porte l'empreinte de
    // toute photo qu'elle cite, la réserve comprise.
    fs::write(
        out.join("curation.json"),
        serde_json::to_string_pretty(&discards)?,
    )?;
    let album_json = write_album_json(out, &album)?;
    // The composer's proposal, kept aside as the reference `--reprise`
    // measures against. Written once and never rewritten: a recomposition is
    // a new proposal, but by then the album already carries hand corrections,
    // and folding those into the reference would hide what we are measuring.
    let origine = out.join("album.origin.json");
    if !origine.exists() {
        fs::write(&origine, serde_json::to_string_pretty(&album)?)
            .with_context(|| format!("write {}", origine.display()))?;
    }

    // The pixels resume here, and only here. A relevé read back from its
    // fiches stops at this line: it has an album, its proposal, its curation
    // and its variants, and no image to draw them with.
    if !vignettes {
        say(&format!(
            "sans les photos : {} écrit à côté de l'album, ni vignettes, ni \
             thumbs.json, ni PDF, ni couverture",
            crate::releve::FICHIER
        ));
        return Ok(BuildReport {
            chapters: base.len(),
            album,
            album_json,
            album_pdf: None,
            photos_scanned,
            photos_kept,
            trop_petites,
            chapitres_vides,
            variantes,
            voyage: bilan_voyage,
        });
    }
    let cache = thumb::ThumbCache::new(out)?;
    let orphelines = write_thumb_index(&album, &discards, &root, &cache, out)?;
    if orphelines > 0 {
        say(&format!(
            "cache : {orphelines} vignettes orphelines retirées"
        ));
    }

    // 6. render PDF from thumbnails (preview quality in P0)
    anyhow::ensure!(!cancelled(), "composition annulée");
    say("pdf: rendu des planches");
    let mut writer = pdf::PdfWriter::new(&album, out);
    // A pinned spread carries its srcs over from `album.json`: a refused one
    // has no thumbnail, like a missing one.
    let racine = crate::confinement::Racine::new(&root);
    for (i, spread) in album.spreads.iter().enumerate() {
        let assets: Vec<pdf::JpegAsset> = spread
            .slots
            .iter()
            .filter_map(|slot| {
                let src = racine.chemin(&slot.src).ok()?;
                let thumb_path = cache.path_for(&src);
                let data = fs::read(&thumb_path).ok()?;
                // A recomposition of an adjusted album comes through here:
                // the cached thumbnail stays untouched on disk, its copy is
                // adjusted on the way into the preview PDF.
                // Read before an adjustment re-encodes the bytes without it.
                let icc = crate::icc::du_jpeg(&data);
                let (data, w, h) = match album.reglages.get(&slot.src) {
                    Some(r) => crate::reglage::regler_jpeg(&data, r, 92).ok()?,
                    None => {
                        let (w, h) = jpeg_dimensions(&data)?;
                        (data, w, h)
                    }
                };
                Some(pdf::JpegAsset {
                    data,
                    width: w,
                    height: h,
                    focal: slot.focal,
                    zoom: slot.zoom,
                    icc,
                })
            })
            .collect();
        // A spread that cannot be drawn is an error, not a page that
        // silently vanishes from the book. Nothing is saved on the way out.
        anyhow::ensure!(
            assets.len() == spread.slots.len(),
            "planche {} : vignette manquante, le PDF n'a pas été écrit ; \
             recomposez l'album",
            i + 1
        );
        writer.add_spread(spread, &assets)?;
    }
    let album_pdf = out.join("album.pdf");
    writer.save(&album_pdf)?;

    Ok(BuildReport {
        chapters: base.len(),
        album,
        album_json,
        album_pdf: Some(album_pdf),
        photos_scanned,
        photos_kept,
        trop_petites,
        chapitres_vides,
        variantes,
        voyage: bilan_voyage,
    })
}

/// The whole build, from a folder to `album.json` + `album.pdf`: the two
/// halves in a row, and nothing else. Every caller that has the photographs
/// at hand goes through here.
pub fn build_album(photos_dir: &Path, out: &Path, opts: BuildOptions) -> Result<BuildReport> {
    let releve = releve(photos_dir, out, &opts)?;
    composer(releve, out, opts)
}

/// The proposal shown beside the one the creation screen asked for: the same
/// trip in fewer pages, at the same pace, no composer threshold touched.
pub fn variantes_offertes(densite: layout::Densite, spreads: usize) -> Vec<VarianteSpec> {
    vec![VarianteSpec {
        id: "resserree".into(),
        nom: "Plus court".into(),
        // Says what it does and not what it flatters: a third fewer
        // spreads means a third fewer photographs, and a cheaper book.
        about: "Un tiers de planches en moins, donc moins de photos retenues. \
                    Un livre qui se feuillette d'un trait, et qui coûte moins cher \
                    à imprimer."
            .into(),
        densite,
        // A third shorter, floored so a small album cannot collapse under
        // the eight spreads the composer works from.
        spreads: (spreads * 2 / 3).max(8),
    }]
}

/// Les identifiants des propositions que le composeur écrit, et les seuls
/// noms que l'oubli a le droit de supprimer. `demandee` est celle qui devient
/// l'album, `resserree` l'alternative posée à côté ; `autre-rythme` n'est plus
/// composée, et reste ici pour que ses fichiers d'avant s'effacent aussi.
///
/// Un appelant qui passerait un identifiant hors de cette liste garde son
/// fichier, et c'est le bon sens de l'erreur : une proposition périmée qui
/// traîne coûte un fichier, une sauvegarde effacée coûte une soirée. Un test
/// tient la liste en face de `variantes_offertes`.
pub const IDS_PROPOSITIONS: [&str; 3] = ["demandee", "autre-rythme", "resserree"];

/// Delete the proposals nobody chose. Called at the closing of the album or
/// on ⌘S, never by the automatic write: past the session they stop being an
/// offer and become a stale copy of somebody's work. Missing files are not
/// an error, this runs on every closing.
///
/// **Les noms sont construits, jamais reconnus.** Le prédicat d'avant était
/// syntaxique — tout `album.<x>.json` à deux points sauf `album.origin.json`
/// — donc il emportait la sauvegarde que le projet invite à faire, en
/// annonçant `album.json` réparable à la main : `cp album.json
/// album.sauvegarde.json` avant une édition risquée disparaissait au ⌘S
/// suivant. Une fonction qui ne peut supprimer que des noms qu'elle a écrits
/// elle-même ne peut plus se tromper de fichier.
pub fn oublier_variantes(dir: &Path) -> usize {
    let mut n = 0;
    for id in IDS_PROPOSITIONS {
        for prefixe in ["album", "curation"] {
            let f = dir.join(format!("{prefixe}.{id}.json"));
            if f.exists() && fs::remove_file(&f).is_ok() {
                n += 1;
            }
        }
    }
    n
}

/// La copie de l'album tel qu'il s'est ouvert, que « Revenir à l'ouverture
/// de la séance » relit. Un nom construit, hors d'`IDS_PROPOSITIONS` : aucun
/// élagage ne peut la toucher.
pub const OUVERTURE: &str = "album.ouverture.json";

/// Poser la copie d'ouverture, par-dessus celle de la séance d'avant.
pub fn poser_ouverture(dir: &Path) -> Result<()> {
    fs::copy(dir.join("album.json"), dir.join(OUVERTURE))
        .with_context(|| format!("copie de {OUVERTURE}"))?;
    Ok(())
}

/// Write `album.json` atomically: temp file then rename, so a crash halfway
/// never leaves a truncated album. The album is the user's work, not a cache.
///
/// Schéma 7 : l'identité et les empreintes sont complétées d'abord
/// ([`crate::portable::preparer_ecriture`]), `lieu.json` est posé quand la
/// racine est connue, et `root` ne sort jamais dans le fichier.
pub fn write_album_json(dir: &Path, album: &model::Album) -> Result<PathBuf> {
    let album = &crate::portable::preparer_ecriture(dir, album)?;
    let target = dir.join("album.json");
    let tmp = dir.join("album.json.tmp");
    fs::write(&tmp, serde_json::to_string_pretty(album)?)
        .with_context(|| format!("write {}", tmp.display()))?;
    // One step back, always: the previous version survives as .bak, next to
    // the file and as hand-repairable as it. A save that fails half-way
    // leaves the .bak of the version before, never a torn file. Best
    // effort: a missing or unreadable album.json must not block the save.
    if target.exists() {
        let _ = fs::copy(&target, dir.join("album.json.bak"));
    }
    fs::rename(&tmp, &target).with_context(|| format!("rename onto {}", target.display()))?;
    Ok(target)
}

/// Copy one face of one font file into the album's folder, and describe it.
///
/// The bytes written are [`crate::font::Face::extraire`]'s, never the system
/// file copied across: a `.ttc` of fourteen faces has no business beside an
/// album, a PDF's `FontFile2` carries one face anyway, and the extracted
/// face is what the emitter embeds and what the screen measures — the same
/// bytes on both sides, which is what makes the parity true rather than
/// checked.
///
/// The name is not the original file's, and that is the point: one of the
/// two [`crate::font::POLICE_TTF`] / [`crate::font::POLICE_OTF`], recorded
/// in `album.json`, so nothing ever has to guess and nothing ever has to
/// look a font up by name on the machine that opens the album.
///
/// Written the way `album.json` is: temp file then rename, so a crash
/// halfway never leaves a truncated face beside a book that names it.
pub fn poser_police(dir: &Path, source: &Path, index: u32) -> Result<model::Police> {
    let data = fs::read(source).with_context(|| format!("lecture de {}", source.display()))?;
    poser_police_depuis(dir, &data, index)
}

/// [`poser_police`] pour une face déjà en mémoire (celles des thèmes, que le
/// binaire porte).
pub fn poser_police_depuis(dir: &Path, data: &[u8], index: u32) -> Result<model::Police> {
    let face = crate::font::Face::parse(data, index)
        .map_err(|c| anyhow::anyhow!("police illisible : {c}"))?;
    let (nom_fichier, octets) = crate::font::extraire_pour_album(data, index)
        .map_err(|c| anyhow::anyhow!("police refusée : {c}"))?;

    let target = dir.join(nom_fichier);
    // Avant d'écraser : la face d'avant et la nouvelle gardent chacune une copie
    // nommée par son contenu (`police-<sha12>`). C'est ce qui rend un ⌘Z ou un
    // ⌘⇧Z réparable : la fiche revient, le fichier se remet depuis la copie
    // (`font::reparer_la_face`).
    if let Ok(avant) = fs::read(&target) {
        let _ = crate::font::garder_une_copie(dir, &avant, nom_fichier);
    }
    let _ = crate::font::garder_une_copie(dir, &octets, nom_fichier);
    let tmp = dir.join(format!("{nom_fichier}.tmp"));
    fs::write(&tmp, &octets).with_context(|| format!("write {}", tmp.display()))?;
    fs::rename(&tmp, &target).with_context(|| format!("rename onto {}", target.display()))?;
    // The other of the two names, left behind by an earlier choice of the
    // other kind: `album.json` names one file, so the other is dead weight
    // and a second face beside an album is a question nobody should have.
    let autre = if nom_fichier == crate::font::POLICE_TTF {
        crate::font::POLICE_OTF
    } else {
        crate::font::POLICE_TTF
    };
    let _ = fs::remove_file(dir.join(autre));

    Ok(model::Police {
        fichier: nom_fichier.to_string(),
        postscript: face.postscript,
        nom: face.nom,
    })
}

/// La fiche que [`poser_police_depuis`] rendrait, **sans rien écrire** : le nom
/// de fichier, le nom PostScript et le nom lisible. Ce que l'écran compare pour
/// retirer un thème sans toucher au disque.
pub fn decrire_police_depuis(data: &[u8], index: u32) -> Result<model::Police> {
    let face = crate::font::Face::parse(data, index)
        .map_err(|c| anyhow::anyhow!("police illisible : {c}"))?;
    let (nom_fichier, _) = crate::font::extraire_pour_album(data, index)
        .map_err(|c| anyhow::anyhow!("police refusée : {c}"))?;
    Ok(model::Police {
        fichier: nom_fichier.to_string(),
        postscript: face.postscript,
        nom: face.nom,
    })
}

/// [`decrire_police_depuis`] pour la face d'un bloc ou des titres
/// ([`poser_police_objet_depuis`] sans l'écriture).
pub fn decrire_police_objet(
    extrait: std::result::Result<(String, Vec<u8>), &'static str>,
) -> Result<model::Police> {
    let (nom_fichier, octets) = extrait.map_err(|c| anyhow::anyhow!("police refusée : {c}"))?;
    let face = crate::font::Face::parse(&octets, 0)
        .map_err(|c| anyhow::anyhow!("police illisible : {c}"))?;
    Ok(model::Police {
        fichier: nom_fichier,
        postscript: face.postscript,
        nom: face.nom,
    })
}

/// Copier une face installée à côté de l'album pour un bloc, et la décrire.
///
/// La face du livre a deux noms ; celle d'un bloc en a un par face,
/// [`crate::font::fichier_objet`]. Deux blocs dans la même face partagent
/// donc un fichier, et la choisir de nouveau n'écrit rien. Un fichier de ce
/// nom qui porte **une autre** face (deux noms PostScript réduits au même
/// slug) est refusé, pas écrasé : le bloc qui l'utilise changerait de face
/// sans que personne n'y touche.
///
/// Écrit comme `album.json`, fichier temporaire puis renommage. `album.json`
/// n'est pas touché : la fiche entre dans l'album par l'historique de
/// l'éditeur.
pub fn poser_police_objet(dir: &Path, installee: &crate::font::Installee) -> Result<model::Police> {
    let extrait = crate::font::extraire_pour_objet(installee);
    poser_objet_extrait(dir, extrait)
}

/// [`poser_police_objet`] pour une face déjà en mémoire.
pub fn poser_police_objet_depuis(dir: &Path, data: &[u8], index: u32) -> Result<model::Police> {
    poser_objet_extrait(dir, crate::font::extraire_pour_objet_depuis(data, index))
}

fn poser_objet_extrait(
    dir: &Path,
    extrait: std::result::Result<(String, Vec<u8>), &'static str>,
) -> Result<model::Police> {
    let (nom_fichier, octets) = extrait.map_err(|c| anyhow::anyhow!("police refusée : {c}"))?;
    let face = crate::font::Face::parse(&octets, 0)
        .map_err(|c| anyhow::anyhow!("police illisible : {c}"))?;

    let target = dir.join(&nom_fichier);
    let deja = fs::read(&target)
        .ok()
        .and_then(|d| crate::font::Face::parse(&d, 0).ok());
    match deja {
        Some(f) if f.postscript == face.postscript => {}
        Some(f) => anyhow::bail!(
            "{nom_fichier} porte déjà la face {} : {} ne peut pas s'y poser",
            f.postscript,
            face.postscript
        ),
        None => {
            let tmp = dir.join(format!("{nom_fichier}.tmp"));
            fs::write(&tmp, &octets).with_context(|| format!("write {}", tmp.display()))?;
            fs::rename(&tmp, &target)
                .with_context(|| format!("rename onto {}", target.display()))?;
        }
    }
    Ok(model::Police {
        fichier: nom_fichier,
        postscript: face.postscript,
        nom: face.nom,
    })
}

/// Effacer les faces de bloc que plus aucun objet d'aucune planche ne nomme,
/// et dire combien sont parties.
///
/// Appelé après une sauvegarde : le disque porte ce dont l'album enregistré a
/// besoin. **Seuls les noms de la grammaire sont candidats**
/// ([`crate::font::fichier_objet_valide`]) : le `police.ttf` du livre, un
/// `.tmp` laissé par un plantage ou ce qu'une personne a posé dans le dossier
/// ne sont jamais touchés. Un dossier absent n'est pas une erreur, ceci tourne
/// à chaque sauvegarde.
pub fn elaguer_polices_objet(dir: &Path, album: &model::Album) -> usize {
    let nommes: std::collections::BTreeSet<&str> = album
        .spreads
        .iter()
        .flat_map(|s| &s.objets)
        .filter_map(|o| o.police.as_ref().map(|p| p.fichier.as_str()))
        // Les textes de la couverture portent des faces de la même grammaire.
        .chain(
            album
                .cover
                .iter()
                .flat_map(model::Cover::polices)
                .map(|p| p.fichier.as_str()),
        )
        // Et la face des titres (T-s1), de la même grammaire.
        .chain(album.police_titres.iter().map(|p| p.fichier.as_str()))
        .chain(album.police_legendes.iter().map(|p| p.fichier.as_str()))
        .collect();
    let Ok(entrees) = fs::read_dir(dir) else {
        return 0;
    };
    let mut n = 0;
    for e in entrees.filter_map(std::result::Result::ok) {
        let nom = e.file_name().to_string_lossy().into_owned();
        if crate::font::fichier_objet_valide(&nom)
            && !nommes.contains(nom.as_str())
            && fs::remove_file(e.path()).is_ok()
        {
            n += 1;
        }
    }
    n
}

/// An `album.json` written under a schema this build does not know.
///
/// The one refusal in the whole opening path, and the only thing the schema
/// number buys. Serde would read such a file happily — every field it does
/// not know is simply dropped — and the next save would write the loss back
/// to disk. So the version is checked before anything is read, and a file
/// from the future is refused with both numbers in the sentence.
///
/// It is a type rather than a plain message because its two callers have to
/// tell it apart from the other ways a migration can fail: those stay
/// tolerated, so that a broken `album.json` is diagnosed by the read that
/// follows, which knows the path. This one stops everything.
#[derive(Debug, Clone, Copy)]
pub struct SchemaTropRecent {
    /// The schema the file declares.
    pub version: u32,
    /// The highest schema this build knows, [`model::SCHEMA`].
    pub connu: u32,
}

impl std::fmt::Display for SchemaTropRecent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "cet album est écrit dans le schéma {} et cette version de Booklibre ne \
             connaît que le {} : l'ouvrir lui ferait perdre ce qu'elle ne sait pas \
             lire. Mettez Booklibre à jour.",
            self.version, self.connu
        )
    }
}

impl std::error::Error for SchemaTropRecent {}

/// What a migration did, so a bilan can say it instead of staying quiet.

#[derive(Debug, Clone, Copy)]
pub struct Migration {
    /// The schema the folder was written under.
    pub depuis: u32,
    /// Slots the 1 → 2 step converted. Zero for any other step: it is the
    /// only one that converts anything, the rest being stamps.
    pub slots: usize,
    /// Slots whose photo could not be resolved, and whose `focal` was
    /// therefore left as it stood. Approximate, and named as such.
    pub irresolus: usize,
    /// Empreintes que l'étape 6 → 7 a calculées. Zéro pour toute autre étape.
    pub empreintes: usize,
}

/// Refuse un `album.json` (déjà lu en JSON brut) écrit dans un schéma que ce
/// build ne connaît pas, **avant** toute désérialisation. Voir
/// [`SchemaTropRecent`].
pub fn refuser_schema_futur(brut: &serde_json::Value) -> Result<()> {
    if let Some(version) = brut.get("version").and_then(serde_json::Value::as_u64) {
        if version > u64::from(model::SCHEMA) {
            return Err(anyhow::Error::new(SchemaTropRecent {
                version: u32::try_from(version).unwrap_or(u32::MAX),
                connu: model::SCHEMA,
            }));
        }
    }
    Ok(())
}

/// Bring an album folder up to [`model::SCHEMA`], in place, and say what it
/// cost. `Ok(None)` when there was nothing to do, and
/// [`SchemaTropRecent`] when the file comes from a build this one does not
/// know — the one failure its callers must not swallow.
///
/// **The migration is staged, and it has to be.** Each step knows the one
/// version it comes from: 1 → 2 converts the `focal`, 2 → 3 stamps and
/// nothing else. Running the whole thing for any version below `SCHEMA`
/// worked while there was a single step, and became a trap at the second —
/// a schema-2 album would have had its `focal` converted a second time, and
/// a double conversion breaks exactly what a single one repaired.
///
/// **One hook, one write.** The migration rewrites `album.json`, so every
/// later reader — the audit, the print pass, the cover, the bench — sees the
/// current schema without knowing a migration exists. Wiring the conversion
/// into each reader instead would mean six places to keep in step, and the
/// first one forgotten would read a point of the image as a fraction of the
/// room without anything failing.
pub fn migrate_album_in_memory(dir: &Path) -> Result<Option<(model::Album, Migration)>> {
    let json = dir.join("album.json");
    let brut: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(&json).with_context(|| format!("read {}", json.display()))?,
    )
    .context("album.json illisible")?;
    // **`version` se lit avant le reste.** Un fichier venu d'au-dessus est
    // refusé par son nom, même quand il porte une variante que ce build ne sait
    // pas désérialiser : sans cela, l'erreur serait « unknown variant … », que
    // personne ne sait lire (la 1.3.0, qui désérialisait tout d'abord, la
    // donne pour un album à sticker — rien n'y est perdu, le fichier n'est pas
    // réécrit). Et pour ce qui se désérialise, serde le lirait sans broncher
    // en laissant tomber ce qu'il ne connaît pas, et la prochaine sauvegarde
    // écrirait la perte sur le disque.
    refuser_schema_futur(&brut)?;
    let mut album: model::Album = serde_json::from_value(brut).context("album.json illisible")?;
    if album.version == model::SCHEMA {
        return Ok(None);
    }
    let depuis = album.version;

    // Étape 1 → 2 : les `focal`, et elle seule.
    let (slots, irresolus) = if depuis < 2 {
        focal_du_schema_1(dir, &mut album)
    } else {
        (0, 0)
    };

    // Étapes 2 → 3 jusqu'à 5 → 6 : rien à convertir, et c'est toute l'étape.
    // Le schéma 3 ne veut dire qu'une chose, « ce fichier peut porter des
    // objets libres », et les champs qui les portent sont additifs : un album
    // de schéma 2 les lit déjà. Ce qui s'achète ici s'achète chez le build
    // d'à côté, qui ne les connaît pas et qui refusera le fichier au lieu de
    // les jeter. 4, 5 et 6 sont de la même espèce.

    // Étape 6 → 7 (S-s1) : l'identité et les empreintes. `root` reste en
    // mémoire — le fichier ne le portera plus — et c'est
    // [`migrate_album_folder`] qui le recopie dans `lieu.json` avant
    // d'écrire. Les empreintes se lisent sous ce `root` ; une photo absente
    // reste sans, et la prochaine ouverture qui la trouve la calculera.
    let empreintes = if depuis < 7 {
        crate::portable::completer(dir, &mut album)
    } else {
        0
    };

    // Étape 7 → 8 (C-s3b), derrière la sienne : la carte des photos. Une
    // estampille, comme 3 à 6.
    if depuis < SCHEMA_DE_LA_CARTE_DES_PHOTOS {
        etape_de_la_carte_des_photos(&mut album);
    }

    // Étape 8 → 9 (K1) : la carte modifiable. Une estampille aussi.
    if depuis < SCHEMA_DE_LA_CARTE_MODIFIABLE {
        etape_de_la_carte_modifiable(&mut album);
    }

    // Estampiller même quand tout ne s'est pas résolu : ne pas le faire ferait
    // re-migrer au chargement suivant les slots déjà convertis, et une double
    // migration abîme ce qu'une simple réparait.
    album.version = model::SCHEMA;
    Ok(Some((
        album,
        Migration {
            depuis,
            slots,
            irresolus,
            empreintes,
        },
    )))
}

/// Le schéma qui porte la source et les réglages d'une carte (C-s3b). Le 7
/// est celui de l'album portable (S-s1) : cette étape vient après la sienne.
const SCHEMA_DE_LA_CARTE_DES_PHOTOS: u32 = 8;

/// L'étape vers [`SCHEMA_DE_LA_CARTE_DES_PHOTOS`] : **rien à convertir**. Une
/// carte d'avant (`debut`, `fin`) se lit comme une source `Voyage` sans
/// réglage, à l'octet ; ce que la montée achète est le refus nommé d'un build
/// qui ne connaît pas `source` ni `reglages`.
pub fn etape_de_la_carte_des_photos(_album: &mut model::Album) {}

/// Le schéma qui porte les lieux ajoutés, déplacés et habillés d'une carte (K1).
const SCHEMA_DE_LA_CARTE_MODIFIABLE: u32 = 9;

/// L'étape vers [`SCHEMA_DE_LA_CARTE_MODIFIABLE`] : **rien à convertir**, les
/// réglages sont additifs. Ce que la montée achète est le refus nommé d'un
/// build qui jetterait ces lieux et ces notes à la première sauvegarde. Le même
/// numéro couvre le titre de chapitre en grand (O1), l'habit d'une photo et
/// l'aplat uni (pages créatives), publiés avec elle.
pub fn etape_de_la_carte_modifiable(_album: &mut model::Album) {}

/// [`migrate_album_in_memory`], then the file rewritten.
///
/// **`root` est recopié dans `lieu.json` avant d'être retiré** (Y3) : si
/// cette écriture échoue, `album.json` n'est pas touché et l'album reste au
/// schéma d'avant, avec son `root`. L'`album.json` d'avant survit en `.bak`,
/// comme à chaque écriture.
pub fn migrate_album_folder(dir: &Path) -> Result<Option<Migration>> {
    let Some((album, m)) = migrate_album_in_memory(dir)? else {
        return Ok(None);
    };
    if !album.root.is_empty() {
        crate::portable::ecrire_lieu(dir, &album.album_id, Path::new(&album.root))
            .context("lieu.json : la racine des photos n'a pas pu être recopiée")?;
    }
    write_album_json(dir, &album)?;
    Ok(Some(m))
}

/// The 1 → 2 step: every `focal` of the album, converted from a fraction of
/// the leftover room inside its cell into a point of the image. Returns the
/// slots it walked and the ones it could not resolve.
///
/// It is a function of its own because it is a *step*, not the migration: it
/// runs for an album written under schema 1 and for no other, and the day a
/// second conversion arrives it will sit beside this one rather than inside
/// it. The steps of 6.4 taught that the hard way — see
/// [`migrate_album_folder`].
///
/// The aspect ratios come from the cached thumbnails: they are in the folder
/// by construction, `image_dimensions` reads only their header, and their
/// ratio is the original's to within a rounded pixel. A photo with no
/// thumbnail keeps its `focal` and is counted.
fn focal_du_schema_1(dir: &Path, album: &mut model::Album) -> (usize, usize) {
    let (mut slots, mut irresolus) = (0usize, 0usize);
    // Un index de vignettes absent ou illisible ne fait pas échouer la
    // migration : il la rend intégralement irrésolue, et c'est le compteur
    // qui le dit. Refuser d'ouvrir un album parce qu'on n'a pas su le migrer
    // serait punir l'utilisateur d'un changement de schéma qui est le nôtre.
    let thumbs: std::collections::BTreeMap<String, String> =
        fs::read_to_string(dir.join("thumbs.json"))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
    let mut ratios: std::collections::HashMap<String, f64> = std::collections::HashMap::new();
    let mut ratio = |src: &str| -> Option<f64> {
        if let Some(r) = ratios.get(src) {
            return Some(*r);
        }
        let name = thumbs.get(src)?;
        let (w, h) = image::image_dimensions(crate::thumb::chemin(dir, name)?).ok()?;
        if w == 0 || h == 0 {
            return None;
        }
        let r = f64::from(w) / f64::from(h);
        ratios.insert(src.to_string(), r);
        Some(r)
    };

    let g = crate::pdf::geometry(album);
    for spread in &mut album.spreads {
        let rects = crate::pdf::slots_for(&spread.template, spread.slots.len(), &g);
        for (i, slot) in spread.slots.iter_mut().enumerate() {
            slots += 1;
            let (Some(r), Some(rect)) = (ratio(&slot.src), rects.get(i)) else {
                irresolus += 1;
                continue;
            };
            slot.focal = model::point_from_room(rect.w / rect.h, r, slot.focal, slot.zoom);
        }
    }

    // La couverture est un second site : son rect ne vient pas de `slots_for`
    // mais de la géométrie de couverture. Le dos n'y entre pas — `photo_rect`
    // fait `trim.w + fond perdu extérieur` sur `trim.h + haut + bas` — donc
    // seuls les fonds perdus du profil font varier son ratio, de l'ordre du
    // pour cent. N'importe quel profil répond donc au pixel près, et ne pas
    // la migrer du tout serait l'erreur bien plus grosse.
    //
    // Le profil est **nommé**, et c'est le boîtier qui l'a exigé : la feuille
    // d'un imprimeur qui habille du carton est plus grande que le livre sur
    // les quatre bords, donc son rect de couverture n'a plus le ratio d'une
    // couverture souple, et il bougerait de six pour cent au lieu d'un. La
    // conversion doit rendre le même point qu'hier pour un vieil album ; elle
    // se lit donc sur un imprimeur sans carton, et non sur le premier de la
    // liste, qui se trouvait être celui qui en a.
    if let Some(profil) = crate::printer::PrinterProfile::par_id("generique") {
        let cg = crate::cover::geometry(&album, profil);
        let rect = crate::cover::photo_rect(&cg);
        if let Some(slot) = album.cover.as_mut().and_then(|c| c.photo.as_mut()) {
            slots += 1;
            match ratios.get(&slot.src).copied().or_else(|| {
                let name = thumbs.get(&slot.src)?;
                let (w, h) = image::image_dimensions(crate::thumb::chemin(dir, name)?).ok()?;
                (w > 0 && h > 0).then(|| f64::from(w) / f64::from(h))
            }) {
                Some(r) => {
                    slot.focal = model::point_from_room(rect.w / rect.h, r, slot.focal, slot.zoom)
                }
                None => irresolus += 1,
            }
        }
    }

    (slots, irresolus)
}

/// La planche « Destinations » (C-s5) : la carte des photos de l'album, pleine
/// page à droite (la page qui s'ouvre, comme le faux-titre), la gauche blanche.
/// `None` quand la règle n'en pose pas : `cartes` ne la demande pas (une
/// recomposition dont l'album ne la portait plus), une planche gardée la porte
/// déjà, ou ni les photos placées ni l'auteur ne donnent de quoi la dessiner et
/// elle n'a aucun réglage à garder. Les métadonnées sont
/// celles de la composition (`base`), depuis les photos comme depuis les
/// fiches : le dessin, lui, les relira sur le disque.
fn destinations(
    album: &model::Album,
    cartes: &crate::voyage::composition::Cartes,
    pinned: &[(model::Spread, Option<chrono::NaiveDateTime>)],
    base: &[pipeline::Chapter],
) -> Option<model::Spread> {
    let reglages = cartes.des_photos()?;
    let deja = pinned.iter().flat_map(|(s, _)| s.objets.iter()).any(|o| {
        matches!(
            &o.contenu,
            model::Contenu::Carte {
                source: model::SourceCarte::Photos,
                ..
            }
        )
    });
    if deja {
        return None;
    }
    let root = Path::new(&album.root);
    let metas: std::collections::HashMap<String, &crate::meta::PhotoMeta> = base
        .iter()
        .flat_map(|c| c.photos.iter())
        .map(|p| {
            let rel = p.path.strip_prefix(root).unwrap_or(&p.path);
            (rel.to_string_lossy().to_string(), &p.meta)
        })
        .collect();
    let it = crate::carte::itineraire_des_photos(crate::carte::sources_placees(album), |src| {
        metas
            .get(src)
            .and_then(|m| crate::carte::itineraire::PhotoSituee::de(m))
    });
    let dessin = crate::carte::Sources::avec(None, Some(it), None).dessin(
        &model::SourceCarte::Photos,
        &reglages,
        crate::carte::COTE_MM,
    );
    let rapport = match dessin {
        Ok(d) => d.rapport(),
        // Rien à dessiner, mais l'auteur l'a réglée : elle revient, vide comme
        // il l'avait laissée, et le prévol le dit.
        Err(_) if !reglages.est_defaut() => 1.0,
        Err(_) => return None,
    };
    let g = crate::pdf::geometry(album);
    let pb = crate::pdf::page_box(true, &g);
    let w = pb.w.min(pb.h * rapport);
    let h = w / rapport;
    Some(model::Spread {
        objets: vec![model::Objet {
            x: pb.x + (pb.w - w) / 2.0,
            y: pb.y + (pb.h - h) / 2.0,
            w,
            h,
            angle: 0.0,
            contenu: model::Contenu::Carte {
                source: model::SourceCarte::Photos,
                reglages,
            },
            couleur: None,
            police: None,
        }],
        ..model::Spread::vide()
    })
}

/// La photo de couverture que le Composer pose quand personne n'en a choisi :
/// la mieux notée du quartile haut qui soit paysage ou carrée (largeur ≥
/// hauteur, orientation appliquée), parce que le panneau avant est presque
/// carré et qu'une portrait y perd son haut et son bas. Quand le quartile
/// haut n'a que des portraits, la mieux notée d'entre elles : une photo bien
/// notée en portrait vaut mieux qu'une paysage médiocre, et bien mieux
/// qu'une couverture blanche.
///
/// Avant tout cela, le plancher : une photo qui tomberait sous les 250 ppi
/// sur la feuille de couverture d'un des profils ne se propose pas, et le
/// quartile se compte sur celles qui restent. « Jamais de résolution sous
/// 250 ppi » est une décision du projet, et la couverture est la plus
/// grande image du livre. Quand aucune ne passe, la
/// règle s'applique à toutes, et le prévol le dira.
///
/// `photos` porte, pour chaque photo du livre, sa source, sa note, ses
/// dimensions et si elle passe ce plancher. L'ordre est total (la note,
/// puis la source), donc le même relevé rend toujours le même choix, depuis
/// les photos comme depuis les fiches.
pub(crate) fn photo_de_couverture<'a>(
    photos: &[(&'a str, f64, (u32, u32), bool)],
) -> Option<&'a str> {
    let imprimables = photos.iter().any(|p| p.3);
    let mut rang: Vec<&(&str, f64, (u32, u32), bool)> =
        photos.iter().filter(|p| p.3 || !imprimables).collect();
    rang.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(b.0)));
    // Une photo posée deux fois dans le livre ne compte qu'une fois.
    rang.dedup_by(|a, b| a.0 == b.0);
    let haut = &rang[..rang.len().div_ceil(4)];
    haut.iter()
        .find(|(_, _, (w, h), _)| w >= h)
        .or_else(|| haut.first())
        .map(|(src, _, _, _)| *src)
}

/// Re-render `album.pdf` from `album.json` alone, resolving every photo
/// through `thumbs.json`. No scan, no analysis: this is what the editor calls
/// after a change, and it works even when the original folder has moved.
pub fn render_album_pdf(dir: &Path) -> Result<PathBuf> {
    rendre_apercu(dir, crate::pdfx::stamp())
}

/// [`render_album_pdf`] à un instant donné : le PDF est une fonction pure de
/// l'album, de ses vignettes et de cet instant.
fn rendre_apercu(dir: &Path, stamp: chrono::DateTime<chrono::Local>) -> Result<PathBuf> {
    // Avant toute lecture : un dossier d'avant le schéma 2 porte des `focal`
    // qui ne veulent plus ce qu'ils disent, et le rendre sans migrer le
    // recadrerait en silence.
    migrate_album_folder(dir)?;
    let album: model::Album = crate::portable::lire(dir)?;
    let thumbs: std::collections::BTreeMap<String, String> =
        serde_json::from_str(&fs::read_to_string(dir.join("thumbs.json"))?)
            .context("thumbs.json illisible")?;
    // An album of zero pages is not a document, whatever wrote it: refuse
    // to render rather than hand back an empty PDF that looks like one.
    anyhow::ensure!(
        !album.spreads.is_empty(),
        "l'album n'a aucune planche : rien à rendre"
    );

    let mut writer = pdf::PdfWriter::with_stamp(&album, dir, stamp);
    for (i, spread) in album.spreads.iter().enumerate() {
        let assets: Vec<pdf::JpegAsset> = spread
            .slots
            .iter()
            .filter_map(|slot| vignette(dir, &album, &thumbs, slot))
            .collect();
        anyhow::ensure!(
            assets.len() == spread.slots.len(),
            "planche {}: vignette manquante, régénérez l'album avec la commande booklibre",
            i + 1
        );
        writer.add_spread(spread, &assets)?;
    }
    let pdf_path = dir.join("album.pdf");
    writer.save(&pdf_path)?;
    Ok(pdf_path)
}

/// La vignette d'une case, réglée, prête pour le PDF ; `None` si le cache ne
/// l'a pas.
fn vignette(
    dir: &Path,
    album: &model::Album,
    thumbs: &std::collections::BTreeMap<String, String>,
    slot: &model::Slot,
) -> Option<pdf::JpegAsset> {
    let name = thumbs.get(&slot.src)?;
    let data = fs::read(crate::thumb::chemin(dir, name)?).ok()?;
    // The faithful preview and the page turn both read this PDF:
    // an adjusted photo shows adjusted there too, the cache file
    // itself staying pixel-for-pixel what the analysis measured.
    // Read before an adjustment re-encodes the bytes without it.
    let icc = crate::icc::du_jpeg(&data);
    let (data, w, h) = match album.reglages.get(&slot.src) {
        Some(r) => crate::reglage::regler_jpeg(&data, r, 92).ok()?,
        None => {
            let (w, h) = jpeg_dimensions(&data)?;
            (data, w, h)
        }
    };
    Some(pdf::JpegAsset {
        data,
        width: w,
        height: h,
        focal: slot.focal,
        zoom: slot.zoom,
        icc,
    })
}

/// [`vignette`] pour une seule case, l'index lu sur le disque.
pub(crate) fn vignette_de(
    dir: &Path,
    album: &model::Album,
    slot: &model::Slot,
) -> Option<pdf::JpegAsset> {
    let thumbs = serde_json::from_str(&fs::read_to_string(dir.join("thumbs.json")).ok()?).ok()?;
    vignette(dir, album, &thumbs, slot)
}

/// `thumbs.json`: slot source to cached thumbnail filename, relative to
/// `.cache/thumbs`. Written next to album.json so the folder travels whole.
/// Discarded photos are indexed too: the sorting view shows what was set
/// aside, and their thumbnails already exist from the analysis pass.
pub(crate) fn write_thumb_index(
    album: &model::Album,
    discards: &[model::Discard],
    root: &Path,
    cache: &thumb::ThumbCache,
    out: &Path,
) -> Result<usize> {
    let mut index = std::collections::BTreeMap::new();
    let racine = crate::confinement::Racine::new(root);
    let mut add = |src: &str| {
        let Ok(original) = racine.chemin(src) else {
            return;
        };
        let cached = cache.path_for(&original);
        if let Some(name) = cached.file_name() {
            index.insert(src.to_string(), name.to_string_lossy().to_string());
        }
    };
    for spread in &album.spreads {
        for slot in &spread.slots {
            add(&slot.src);
        }
    }
    for d in discards {
        add(&d.src);
    }
    fs::write(
        out.join("thumbs.json"),
        serde_json::to_string_pretty(&index)?,
    )?;
    // The index is the truth of what the album still reads: everything else
    // in the cache is an orphan — a photo touched, renamed or removed since
    // the last composition — and it used to stay forever.
    let gardes: std::collections::BTreeSet<String> = index.into_values().collect();
    cache.elaguer(&gardes)
}

/// The dates of one chapter, read from the photos whose EXIF is trusted.
/// The others fell back to the file's mtime, which is a copy date, not a
/// shooting date: printing it once produced « 6 décembre – 14 juin 2026 »
/// on an album of 2024. A chapter with no trusted date shows none.
pub fn chapter_dates(c: &pipeline::Chapter, langue: crate::langue::Langue) -> Option<String> {
    let mut dates = c
        .photos
        .iter()
        .filter(|p| p.meta.taken_reliable)
        .map(|p| p.meta.taken.date());
    let first = dates.next()?;
    let (s, e) = dates.fold((first, first), |(lo, hi), d| (lo.min(d), hi.max(d)));
    Some(langue.intervalle(s, e))
}

/// The town a chapter was shot in, when its photos agree on one.
pub fn chapter_place(c: &pipeline::Chapter) -> Option<&'static str> {
    let points: Vec<(f64, f64)> = c.photos.iter().filter_map(|p| p.meta.gps).collect();
    crate::places::place_of(&points).map(|city| city.name)
}

/// Jusqu'où la cadence d'un livre s'écarte du rythme demandé pour tenir sa
/// longueur, en centièmes (`Composer::a_la_cadence`).
const CADENCE_MIN: usize = 35;
const CADENCE_MAX: usize = 150;

/// The line printed on each chapter's opening spread: where, then when.
///
/// The place comes from the GPS the cameras wrote, and only when a chapter's
/// photos agree on one town (see [`crate::places`]). Two things keep it
/// quiet. A chapter whose photos disagree, or carry no coordinates at all,
/// shows its dates alone, exactly as before. And a chapter in the same town
/// as the one before it drops the name: a week in Calvi is one place, not
/// eight chapters shouting « Calvi », and repeating it teaches the reader
/// to stop reading the line.
///
/// A chapter may also have nothing worth printing: no trusted date and no
/// agreed town. Its opening spread then carries no line at all, which is
/// the one honest option left, and the linter's missing-caption counter
/// keeps watching the album's first spread.
pub fn chapter_captions(
    chapters: &[pipeline::Chapter],
    langue: crate::langue::Langue,
) -> Vec<Option<String>> {
    let mut out = Vec::with_capacity(chapters.len());
    let mut previous: Option<&str> = None;
    for c in chapters {
        let dates = chapter_dates(c, langue);
        let place = chapter_place(c);
        out.push(match (place, dates) {
            (Some(name), Some(dates)) if previous != Some(name) => Some(format!("{name}, {dates}")),
            (Some(name), None) if previous != Some(name) => Some(name.to_string()),
            (_, dates) => dates,
        });
        // A chapter that named nowhere does not reset the run: crossing an
        // unlocated day and coming back is still the same stay.
        if place.is_some() {
            previous = place;
        }
    }
    out
}

/// Minimal JPEG SOF parser: width/height without a full decode.
pub fn jpeg_dimensions(data: &[u8]) -> Option<(u32, u32)> {
    let mut i = 2usize;
    while i + 9 < data.len() {
        if data[i] != 0xFF {
            i += 1;
            continue;
        }
        let marker = data[i + 1];
        if (0xC0..=0xCF).contains(&marker) && marker != 0xC4 && marker != 0xC8 && marker != 0xCC {
            let h = u32::from(data[i + 5]) << 8 | u32::from(data[i + 6]);
            let w = u32::from(data[i + 7]) << 8 | u32::from(data[i + 8]);
            return Some((w, h));
        }
        let len = usize::from(data[i + 2]) << 8 | usize::from(data[i + 3]);
        i += 2 + len;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::langue::Langue;

    /// Le jour et l'instant de tous les tests qui comparent deux rendus, passés
    /// en paramètre. Ils posaient `SOURCE_DATE_EPOCH` dans l'environnement du
    /// processus, sous un verrou, et la date du colophon suivait l'horloge :
    /// deux compositions à cheval sur minuit rendaient deux PDF (vu sur un run
    /// Ubuntu de #56, le 27/09), et une variable de processus posée par un
    /// test se lit dans tous les autres threads.
    fn jour_fixe() -> chrono::NaiveDate {
        chrono::NaiveDate::from_ymd_opt(2023, 11, 14).unwrap()
    }

    fn instant_fixe() -> chrono::DateTime<chrono::Local> {
        use chrono::TimeZone;
        chrono::Local.timestamp_opt(1_700_000_000, 0).unwrap()
    }

    /// L'`album_id` qu'une migration a posé dans `json`, vérifié bien formé.
    fn identite_ecrite(json: &Path) -> String {
        let v: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(json).unwrap()).unwrap();
        let id = v["album_id"].as_str().expect("album_id posé").to_string();
        assert_eq!(id.len(), 36, "{id}");
        id
    }

    fn options_datees() -> BuildOptions {
        BuildOptions {
            aujourdhui: Some(jour_fixe()),
            // Une identité fixe : deux compositions se comparent à l'octet.
            album_id: Some("00000000-0000-4000-8000-000000000000".into()),
            ..Default::default()
        }
    }

    /// `album.pdf` rendu à l'instant fixe, sans toucher à l'environnement.
    fn apercu_fixe(out: &Path) -> Vec<u8> {
        rendre_apercu(out, instant_fixe()).unwrap();
        fs::read(out.join("album.pdf")).unwrap()
    }

    /// La date du colophon vient des options quand on la donne : deux
    /// compositions du même dossier, un même jour donné, rendent le même
    /// `album.json`, quelle que soit l'heure à laquelle elles tournent.
    #[test]
    fn la_date_du_colophon_se_passe_en_parametre() {
        let (photos, out) = dossier_test("jour");
        for i in 0..3 {
            jpeg_imprimable(&photos.join(format!("photo-{i}.jpg")), i);
        }
        let a = build_album(&photos, &out, options_datees()).unwrap().album;
        assert_eq!(a.colophon.as_ref().unwrap().compose_le, jour_fixe());
        // Un livre neuf part en « Grande » ; la recomposition, elle, garde la sienne.
        assert_eq!(a.taille_legendes, model::TailleLegendes::Grande);
        let b = build_album(&photos, &out, options_datees()).unwrap().album;
        assert_eq!(
            serde_json::to_string(&a).unwrap(),
            serde_json::to_string(&b).unwrap(),
            "le même dossier, le même jour : le même album"
        );
    }

    /// Le choix de la photo de couverture, sur des valeurs : la mieux notée
    /// du quartile haut qui soit paysage ou carrée ; une portrait seulement
    /// quand le quartile haut n'en a pas d'autre ; et le même relevé rend
    /// toujours le même choix, égalités comprises.
    #[test]
    fn la_couverture_prend_la_meilleure_paysage_du_quartile_haut() {
        let c = |src: &'static str, score: f64, w: u32, h: u32| (src, score, (w, h), true);
        // Huit photos, quartile haut = les deux meilleures. La meilleure est
        // en portrait, la deuxième en paysage : c'est la deuxième.
        let photos = [
            c("a.jpg", 0.95, 3000, 4000),
            c("b.jpg", 0.90, 4000, 3000),
            c("c.jpg", 0.85, 4000, 4000),
            c("d.jpg", 0.50, 4000, 3000),
            c("e.jpg", 0.40, 4000, 3000),
            c("f.jpg", 0.30, 4000, 3000),
            c("g.jpg", 0.20, 4000, 3000),
            c("h.jpg", 0.10, 4000, 3000),
        ];
        assert_eq!(photo_de_couverture(&photos), Some("b.jpg"));
        // Le carré compte comme paysage : rapport ≥ 1.
        let mut carre = photos;
        carre[1] = c("b.jpg", 0.90, 4000, 4000);
        assert_eq!(photo_de_couverture(&carre), Some("b.jpg"));
        // Le quartile haut tout en portrait : la qualité d'abord, une portrait
        // bien notée plutôt qu'une paysage médiocre.
        let debout = [
            c("a.jpg", 0.95, 3000, 4000),
            c("b.jpg", 0.30, 4000, 3000),
            c("c.jpg", 0.20, 4000, 3000),
            c("d.jpg", 0.10, 4000, 3000),
        ];
        assert_eq!(photo_de_couverture(&debout), Some("a.jpg"));
        // Égalité de note : l'ordre des noms tranche, pas l'ordre d'arrivée.
        let egales = [c("z.jpg", 0.5, 4000, 3000), c("m.jpg", 0.5, 4000, 3000)];
        let inverse = [c("m.jpg", 0.5, 4000, 3000), c("z.jpg", 0.5, 4000, 3000)];
        assert_eq!(photo_de_couverture(&egales), Some("m.jpg"));
        assert_eq!(photo_de_couverture(&inverse), Some("m.jpg"));
        assert_eq!(photo_de_couverture(&[]), None);

        // Le plancher de 250 ppi passe avant tout le reste : une photo trop
        // petite pour la feuille ne se propose pas, même la mieux notée. Le
        // quartile se compte sur celles qui passent.
        let mut petites = photos;
        petites[1].3 = false; // b.jpg, la paysage du quartile haut
        assert_eq!(photo_de_couverture(&petites), Some("c.jpg"));
        // Et quand aucune ne passe, la règle s'applique à toutes : une
        // couverture que le prévol signale vaut mieux qu'une couverture
        // blanche, qu'il bloquerait aussi.
        let aucune = photos.map(|(s, n, d, _)| (s, n, d, false));
        assert_eq!(photo_de_couverture(&aucune), Some("b.jpg"));
    }

    /// Le Composer pose une couverture quand on ne lui en donne pas : une
    /// photo du livre, le titre de l'album, les dates de la page de garde.
    /// C'est la planche blanche du 21/09 qui ne se compose plus. Et une
    /// couverture donnée (la recomposition porte celle de la main) passe
    /// telle quelle.
    #[test]
    fn le_composer_pose_une_couverture_quand_on_ne_lui_en_donne_pas() {
        let (photos, out) = dossier_test("couverture");
        for i in 0..3 {
            jpeg_imprimable(&photos.join(format!("photo-{i}.jpg")), i);
        }
        let album = build_album(&photos, &out, options_datees()).unwrap().album;
        let cover = album.cover.as_ref().expect("une couverture composée");
        assert_eq!(cover.title, album.title);
        let photo = cover.photo.as_ref().expect("une photo sur la couverture");
        assert!(
            album
                .spreads
                .iter()
                .flat_map(|s| &s.slots)
                .any(|sl| sl.src == photo.src),
            "la photo de couverture est une photo du livre : {}",
            photo.src
        );
        let attendu = crate::garde::ligne_des_dates(album.colophon.as_ref().unwrap(), Langue::Fr)
            .unwrap_or_default();
        assert_eq!(cover.subtitle, attendu);
        assert!(cover.back_text.is_empty());

        let main = model::Cover {
            title: "Corse".into(),
            subtitle: "à la main".into(),
            photo: None,
            back_text: "quatrième".into(),
            fond: None,
            ..Default::default()
        };
        let opts = BuildOptions {
            cover: Some(main.clone()),
            ..options_datees()
        };
        let repris = build_album(&photos, &out, opts).unwrap().album;
        assert_eq!(
            serde_json::to_string(&repris.cover).unwrap(),
            serde_json::to_string(&Some(main)).unwrap()
        );
    }

    /// Quatre photos datées et situées par leur `.json` de Takeout : deux à
    /// Calvi le premier jour, deux à Ajaccio le lendemain (deux lieux), ou
    /// toutes à Calvi (`un_lieu`).
    fn photos_situees(photos: &Path, un_lieu: bool) {
        let lieux = [
            (42.567, 8.757),
            (42.568, 8.758),
            (41.919, 8.738),
            (41.92, 8.739),
        ];
        for (i, (lat, lon)) in lieux.iter().enumerate() {
            let p = photos.join(format!("photo-{i}.jpg"));
            jpeg_imprimable(&p, i as u32);
            let (lat, lon) = if un_lieu { lieux[0] } else { (*lat, *lon) };
            let ts = 1_589_112_000 + i as u64 * 43_200;
            fs::write(
                photos.join(format!("photo-{i}.jpg.json")),
                format!(
                    r#"{{"title":"x","photoTakenTime":{{"timestamp":"{ts}"}},"geoData":{{"latitude":{lat},"longitude":{lon},"altitude":0.0}}}}"#
                ),
            )
            .unwrap();
        }
    }

    fn cartes_des_photos(album: &model::Album) -> Vec<usize> {
        album
            .spreads
            .iter()
            .enumerate()
            .filter(|(_, s)| {
                s.objets.iter().any(|o| {
                    matches!(
                        o.contenu,
                        model::Contenu::Carte {
                            source: model::SourceCarte::Photos,
                            ..
                        }
                    )
                })
            })
            .map(|(i, _)| i)
            .collect()
    }

    /// **La page « Destinations » (C-s5).** À la première composition d'un
    /// album sans voyage dont les photos donnent deux lieux, une planche porte
    /// la carte des photos, pleine page à droite, juste après le faux-titre ;
    /// le colophon crédite Natural Earth et GeoNames ; le PDF la dessine et le
    /// prévol ne la dit pas vide.
    #[test]
    fn une_page_destinations_suit_le_faux_titre_quand_les_photos_ont_deux_lieux() {
        let (photos, out) = dossier_test("destinations");
        photos_situees(&photos, false);
        let opts = BuildOptions {
            garde: true,
            ..options_datees()
        };
        let album = build_album(&photos, &out, opts).unwrap().album;
        assert_eq!(album.spreads[0].template, crate::garde::TEMPLATE);
        assert_eq!(cartes_des_photos(&album), vec![1], "après le faux-titre");
        let planche = &album.spreads[1];
        assert!(planche.slots.is_empty() && planche.objets.len() == 1);
        let o = &planche.objets[0];
        let g = crate::pdf::geometry(&album);
        let droite = crate::pdf::page_box(true, &g);
        assert!(o.x >= droite.x - 1e-9 && o.x + o.w <= droite.x + droite.w + 1e-9);
        let f = album.colophon.as_ref().unwrap();
        assert!(f.carte && f.noms_de_lieux);

        // Le dessin relu sur le disque : deux épingles, des noms.
        let dessins = crate::carte::dessins_de_l_album(&album, &out);
        assert_eq!(dessins.len(), 1);
        assert_eq!(dessins[0].largeur_mm, o.w);
        assert!(!dessins[0].dessin.textes.is_empty(), "les noms des lieux");

        let rapport = crate::prevol::prevol_album(
            &out,
            crate::printer::PrinterProfile::par_id("generique").unwrap(),
        )
        .unwrap();
        assert!(
            rapport.defauts.iter().all(|d| d.regle != "carte_vide"),
            "{:?}",
            rapport.defauts
        );
    }

    /// Sans faux-titre, la planche « Destinations » ouvre le livre : sa gauche,
    /// collée dans la couverture chez qui relie page par page, est blanche, et
    /// aucune autre planche vide ne s'ajoute devant elle.
    #[test]
    fn sans_faux_titre_la_page_destinations_ouvre_le_livre() {
        let (photos, out) = dossier_test("destinations-sans-garde");
        photos_situees(&photos, false);
        let album = build_album(&photos, &out, options_datees()).unwrap().album;
        assert_eq!(cartes_des_photos(&album), vec![0]);
    }

    /// Un seul lieu, ou aucune photo située : pas de page, et l'album est
    /// celui d'avant à l'octet (les empreintes de composition ne bougent pas).
    #[test]
    fn un_seul_lieu_ne_pose_aucune_carte() {
        let (photos, out) = dossier_test("destinations-un-lieu");
        photos_situees(&photos, true);
        let album = build_album(&photos, &out, options_datees()).unwrap().album;
        assert!(cartes_des_photos(&album).is_empty());
        assert!(!album.colophon.as_ref().unwrap().carte);
    }

    /// **Une carte supprimée ne revient pas** : la recomposition repose
    /// exactement les cartes de l'album, réglages compris.
    #[test]
    fn la_recomposition_ne_remet_pas_une_carte_des_photos_supprimee() {
        let (photos, out) = dossier_test("destinations-recompose");
        photos_situees(&photos, false);
        let sans = BuildOptions {
            cartes: crate::voyage::composition::Cartes::Seulement(Vec::new()),
            ..options_datees()
        };
        let album = build_album(&photos, &out, sans).unwrap().album;
        assert!(cartes_des_photos(&album).is_empty());

        let reglages = crate::carte::ReglagesCarte {
            palette: crate::carte::Palette::Sepia,
            ..Default::default()
        };
        let avec = BuildOptions {
            cartes: crate::voyage::composition::Cartes::Seulement(vec![(
                model::SourceCarte::Photos,
                reglages.clone(),
            )]),
            ..options_datees()
        };
        let album = build_album(&photos, &out, avec).unwrap().album;
        let i = cartes_des_photos(&album);
        assert_eq!(i.len(), 1);
        assert_eq!(
            album.spreads[i[0]].objets[0].contenu,
            model::Contenu::Carte {
                source: model::SourceCarte::Photos,
                reglages
            }
        );
    }

    /// **Une carte faite des seuls lieux de l'auteur survit à la recomposition**
    /// (K1) : photos sans deux lieux, réglages rendus tels quels. Une carte
    /// réglée qui ne dessine rien (tout masqué, un titre seul) aussi.
    #[test]
    fn la_recomposition_garde_une_carte_de_lieux_ajoutes() {
        let (photos, out) = dossier_test("destinations-ajouts");
        photos_situees(&photos, true);
        let mut deux = crate::carte::ReglagesCarte {
            titre: Some("Notre été".into()),
            ..Default::default()
        };
        let vide = deux.clone();
        for (nom, lat, lon) in [("Corte", 42.306, 9.15), ("Bastia", 42.703, 9.45)] {
            deux.ajouter(nom, crate::carte::Position { lat, lon });
        }
        for reglages in [deux, vide] {
            let opts = BuildOptions {
                cartes: crate::voyage::composition::Cartes::Seulement(vec![(
                    model::SourceCarte::Photos,
                    reglages.clone(),
                )]),
                ..options_datees()
            };
            let album = build_album(&photos, &out, opts).unwrap().album;
            let i = cartes_des_photos(&album);
            assert_eq!(i.len(), 1, "{reglages:?}");
            let o = &album.spreads[i[0]].objets[0];
            assert!(o.w > 0.0 && o.h > 0.0);
            assert_eq!(
                o.contenu,
                model::Contenu::Carte {
                    source: model::SourceCarte::Photos,
                    reglages
                }
            );
        }
    }

    /// A throwaway photos folder and its (not yet created) output folder.
    fn dossier_test(name: &str) -> (PathBuf, PathBuf) {
        let base = std::env::temp_dir().join(format!("booklibre-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let photos = base.join("photos");
        fs::create_dir_all(&photos).unwrap();
        (photos, base.join("out"))
    }

    /// Compose an existing album in a real face of this machine, without a
    /// window: the only way to reproduce by hand what the picker does, and
    /// therefore the harness behind every hand-run proof of this session —
    /// veraPDF on an album set in a system face, the screen/paper parity of
    /// `scripts/police-cdp.mjs`, and the weight the album ends up carrying.
    ///
    /// `BOOKLIBRE_ALBUM=<dossier> BOOKLIBRE_FACE="Helvetica Neue Regular"
    /// cargo test -p booklibre-core --release banc_poser_une_face_du_mac --
    /// --ignored --nocapture`
    #[test]
    #[ignore]
    fn banc_poser_une_face_du_mac() {
        let (Some(dir), Some(voulue)) = (
            std::env::var_os("BOOKLIBRE_ALBUM"),
            std::env::var("BOOKLIBRE_FACE").ok(),
        ) else {
            println!("BOOKLIBRE_ALBUM=<dossier> BOOKLIBRE_FACE=<nom> attendus");
            return;
        };
        let dir = PathBuf::from(dir);
        let faces = crate::font::installed();
        let Some(trouvee) = faces
            .iter()
            .find(|i| i.face.embeddable() && i.face.nom == voulue)
            .or_else(|| {
                faces
                    .iter()
                    .find(|i| i.face.embeddable() && i.face.nom.contains(&voulue))
            })
        else {
            println!("aucune face acceptée ne s'appelle « {voulue} »");
            return;
        };
        let sur_disque = fs::metadata(&trouvee.chemin).map(|m| m.len()).unwrap_or(0);
        let police = poser_police(&dir, &trouvee.chemin, trouvee.face.index)
            .expect("la face se pose à côté de l'album");
        let posee = fs::metadata(dir.join(&police.fichier)).unwrap().len();

        let json = dir.join("album.json");
        let mut album: model::Album =
            serde_json::from_str(&fs::read_to_string(&json).unwrap()).unwrap();
        album.police = Some(police.clone());
        write_album_json(&dir, &album).unwrap();

        println!(
            "{{\n \"face\": {:?},\n \"postscript\": {:?},\n \"source\": {:?},\n \
             \"octets_du_fichier_systeme\": {sur_disque},\n \
             \"octets_poses_dans_l_album\": {posee},\n \
             \"part\": {:.1}\n}}",
            police.nom,
            police.postscript,
            trouvee.chemin.display().to_string(),
            100.0 * posee as f64 / sur_disque.max(1) as f64
        );
    }

    /// A refused build writes no album file at all. The thumbnail cache may
    /// exist (it is a cache), the album must not.

    fn rien_d_ecrit(out: &Path) {
        for f in [
            "album.json",
            "album.origin.json",
            "album.pdf",
            "curation.json",
            "thumbs.json",
        ] {
            assert!(!out.join(f).exists(), "{f} ne devrait pas avoir été écrit");
        }
    }

    /// A tiny but valid JPEG: decodes fine, prints terribly. Banded so two
    /// of them never read as twins.
    fn petit_jpeg(path: &Path, seed: u32) {
        let img = image::RgbImage::from_fn(80, 80, |x, y| {
            if (x / (3 + seed) + y / (2 + seed)) % 2 == 0 {
                image::Rgb([250 - (seed * 40) as u8, (seed * 60) as u8, 30])
            } else {
                image::Rgb([10, 80, 220])
            }
        });
        img.save(path).unwrap();
    }

    /// La migration du schéma 1 vers le 2 : elle lit le ratio dans la
    /// vignette, prend le rect dans le gabarit, convertit, estampille — et
    /// **ne recommence pas**. La double migration est le seul vrai danger
    /// ici : elle abîmerait ce qu'une simple réparait, en silence.
    #[test]
    fn la_migration_convertit_une_fois_et_pas_deux() {
        let (_photos, out) = dossier_test("migration");
        let thumbs = out.join(".cache").join("thumbs");
        fs::create_dir_all(&thumbs).unwrap();
        // Deux vignettes de ratios francs et différents : 1,5 et 0,5.
        image::RgbImage::from_fn(120, 80, |_, _| image::Rgb([120, 40, 200]))
            .save(thumbs.join("ta.jpg"))
            .unwrap();
        image::RgbImage::from_fn(60, 120, |_, _| image::Rgb([20, 180, 90]))
            .save(thumbs.join("tb.jpg"))
            .unwrap();
        fs::write(
            out.join("thumbs.json"),
            r#"{"a.jpg":"ta.jpg","b.jpg":"tb.jpg"}"#,
        )
        .unwrap();
        let avant = [[0.2_f64, 0.8_f64], [0.9, 0.1]];
        // `root` reste un littéral : la migration ne résout aucune photo par
        // lui (les ratios viennent des vignettes), et y écrire `out.display()`
        // produisait sous Windows un `C:\Users\...` dont les antislashs sont
        // des échappements JSON invalides. Le test tombait là, et nulle part
        // ailleurs, sur le seul runner Windows.
        fs::write(
            out.join("album.json"),
            format!(
                r#"{{"version":1,"title":"t","root":".","trim_mm":{{"w":210.0,"h":210.0}},
                    "bleed_mm":3.0,"spreads":[{{"template":"duo","slots":[
                      {{"src":"a.jpg","focal":[{},{}]}},
                      {{"src":"b.jpg","focal":[{},{}]}}]}}]}}"#,
                avant[0][0], avant[0][1], avant[1][0], avant[1][1],
            ),
        )
        .unwrap();

        let m = migrate_album_folder(&out)
            .unwrap()
            .expect("il y avait à migrer");
        assert_eq!(m.depuis, 1);
        assert_eq!(m.slots, 2);
        assert_eq!(m.irresolus, 0, "les deux vignettes étaient là");

        let lu: model::Album =
            serde_json::from_str(&fs::read_to_string(out.join("album.json")).unwrap()).unwrap();
        assert_eq!(lu.version, model::SCHEMA);

        let g = crate::pdf::geometry(&lu);
        let rects = crate::pdf::slots_for("duo", 2, &g);
        for (i, ratio) in [120.0 / 80.0, 60.0 / 120.0].iter().enumerate() {
            let attendu = model::point_from_room(rects[i].w / rects[i].h, *ratio, avant[i], 1.0);
            assert!(
                (lu.spreads[0].slots[i].focal[0] - attendu[0]).abs() < 1e-12
                    && (lu.spreads[0].slots[i].focal[1] - attendu[1]).abs() < 1e-12,
                "slot {i} : {:?} attendu {attendu:?}",
                lu.spreads[0].slots[i].focal
            );
            assert!(
                (lu.spreads[0].slots[i].focal[1] - avant[i][1]).abs() > 1e-6,
                "slot {i} : le focal n'a pas bougé, la migration n'a rien fait"
            );
        }

        // Deuxième passage : plus rien à faire, et surtout rien de touché.
        assert!(migrate_album_folder(&out).unwrap().is_none());
        let relu: model::Album =
            serde_json::from_str(&fs::read_to_string(out.join("album.json")).unwrap()).unwrap();
        for i in 0..2 {
            assert_eq!(
                relu.spreads[0].slots[i].focal, lu.spreads[0].slots[i].focal,
                "slot {i} : migré deux fois"
            );
        }
    }

    /// Le focal de la couverture se convertit sur une feuille **sans
    /// carton**, et il le faut : ce site-là ne lit pas `slots_for` mais la
    /// géométrie de couverture, dont le ratio dépend du profil qu'on lui
    /// donne. Tant que ce profil était « le premier de la liste », le jour où
    /// le premier de la liste a gagné un rempli, un débord et un mors, tout
    /// album de schéma 1 se serait converti autrement qu'il ne se convertissait
    /// la veille — une migration se fait une fois, donc silencieusement et
    /// définitivement.
    ///
    /// La sonde mord : l'écart entre les deux profils est mesuré ici, et il
    /// n'est pas dans le bruit. Si un jour `generique` habillait du carton,
    /// cette assertion tomberait avant que le fichier de quiconque ne bouge.
    #[test]
    fn le_focal_de_la_couverture_se_migre_sur_une_feuille_sans_carton() {
        let (_photos, out) = dossier_test("migration-couverture");
        let thumbs = out.join(".cache").join("thumbs");
        fs::create_dir_all(&thumbs).unwrap();
        image::RgbImage::from_fn(120, 80, |_, _| image::Rgb([120, 40, 200]))
            .save(thumbs.join("ta.jpg"))
            .unwrap();
        fs::write(out.join("thumbs.json"), r#"{"a.jpg":"ta.jpg"}"#).unwrap();
        let avant = [0.2_f64, 0.8_f64];
        fs::write(
            out.join("album.json"),
            format!(
                r#"{{"version":1,"title":"t","root":".","trim_mm":{{"w":210.0,"h":210.0}},
                    "bleed_mm":3.0,"spreads":[],
                    "cover":{{"title":"t","photo":{{"src":"a.jpg","focal":[{},{}]}}}}}}"#,
                avant[0], avant[1],
            ),
        )
        .unwrap();

        let m = migrate_album_folder(&out)
            .unwrap()
            .expect("il y avait à migrer");
        assert_eq!(m.slots, 1, "la couverture est le seul slot");
        assert_eq!(m.irresolus, 0);

        let lu: model::Album =
            serde_json::from_str(&fs::read_to_string(out.join("album.json")).unwrap()).unwrap();
        let focal = lu.cover.as_ref().unwrap().photo.as_ref().unwrap().focal;
        let ratio = 120.0 / 80.0;

        let pour = |id: &str| {
            let p = crate::printer::PrinterProfile::par_id(id).unwrap();
            let r = crate::cover::photo_rect(&crate::cover::geometry(&lu, p));
            model::point_from_room(r.w / r.h, ratio, avant, 1.0)
        };
        let souple = pour("generique");
        let exacte = pour("peecho");
        assert!(
            (focal[0] - souple[0]).abs() < 1e-12 && (focal[1] - souple[1]).abs() < 1e-12,
            "{focal:?} au lieu de {souple:?}"
        );
        let ecart = (souple[0] - exacte[0])
            .abs()
            .max((souple[1] - exacte[1]).abs());
        assert!(
            ecart > 1e-3,
            "les deux profils rendent le même point : la sonde ne mord plus ({souple:?} vs {exacte:?})"
        );
    }

    /// Le piège de la vague 6.4, et la raison pour laquelle la migration est
    /// étagée : monter `SCHEMA` à 3 sans étages ferait re-convertir les
    /// `focal` de tout album de schéma 2 — et le fichier dit lui-même qu'une
    /// double migration abîme ce qu'une simple réparait.
    ///
    /// L'assertion est plus forte qu'une comparaison de `focal` : le fichier
    /// entier doit être celui d'avant, à l'estampille près. Et les vignettes
    /// sont là exprès, sans quoi le test passerait tout seul — la conversion
    /// non étagée n'aurait rien eu à convertir et se serait tue.
    #[test]
    fn un_album_de_schema_2_monte_au_schema_courant_sans_toucher_a_rien() {
        let (_photos, out) = dossier_test("migration-2-vers-3");
        let thumbs = out.join(".cache").join("thumbs");
        fs::create_dir_all(&thumbs).unwrap();
        image::RgbImage::from_fn(120, 80, |_, _| image::Rgb([120, 40, 200]))
            .save(thumbs.join("ta.jpg"))
            .unwrap();
        image::RgbImage::from_fn(60, 120, |_, _| image::Rgb([20, 180, 90]))
            .save(thumbs.join("tb.jpg"))
            .unwrap();
        fs::write(
            out.join("thumbs.json"),
            r#"{"a.jpg":"ta.jpg","b.jpg":"tb.jpg"}"#,
        )
        .unwrap();

        // Un album de schéma 2 qui porte déjà un objet libre : les builds de
        // 6.2 en ont écrit, et ils migrent comme les autres.
        let mut album = model::Album::new("t", Path::new("."), model::Size { w: 210.0, h: 210.0 });
        album.version = 2;
        album.root = ".".into();
        album.spreads.push(model::Spread {
            template: "duo".into(),
            slots: vec![
                model::Slot::new("a.jpg".into(), [0.2, 0.8]),
                model::Slot::new("b.jpg".into(), [0.9, 0.1]),
            ],
            caption: None,
            text: None,
            edited: false,
            locked: false,
            fond_gauche: None,
            fond_droite: None,
            objets: vec![model::Objet {
                couleur: None,
                police: None,
                x: 30.0,
                y: 30.0,
                w: 40.0,
                h: 20.0,
                angle: 12.5,
                contenu: model::Contenu::Texte {
                    texte: "Calvi, au matin".into(),
                    taille_pt: 11.0,
                    interligne_mm: None,
                    alignement: model::Alignement::Centre,
                    chapitre: false,
                },
            }],
        });
        let json = out.join("album.json");
        fs::write(&json, serde_json::to_string_pretty(&album).unwrap()).unwrap();

        let m = migrate_album_folder(&out)
            .unwrap()
            .expect("il y avait à estampiller");
        assert_eq!(m.depuis, 2);
        assert_eq!(
            (m.slots, m.irresolus),
            (0, 0),
            "les étapes 2 → 3 et 3 → 4 ne convertissent rien"
        );

        // Le fichier entier, à l'estampille près.
        album.version = model::SCHEMA;
        // L'étape 6 → 7 tire l'identité (les photos de ces albums n'existent
        // pas : aucune empreinte), et elle seule.
        album.album_id = identite_ecrite(&json);
        assert_eq!(
            fs::read_to_string(&json).unwrap(),
            serde_json::to_string_pretty(&album).unwrap(),
            "les étapes 2 → 3 et 3 → 4 ont touché autre chose que la version"
        );

        // Et les `focal` au bit, dit séparément : c'est l'assertion que le
        // prompt de la session demande, et elle ne doit pas dépendre du
        // sérialiseur.
        let relu: model::Album = serde_json::from_str(&fs::read_to_string(&json).unwrap()).unwrap();
        assert_eq!(relu.version, model::SCHEMA);
        for (i, attendu) in [[0.2_f64, 0.8_f64], [0.9, 0.1]].iter().enumerate() {
            let f = relu.spreads[0].slots[i].focal;
            assert_eq!(
                [f[0].to_bits(), f[1].to_bits()],
                [attendu[0].to_bits(), attendu[1].to_bits()],
                "slot {i} : focal re-converti"
            );
        }
        assert_eq!(
            relu.spreads[0].objets, album.spreads[0].objets,
            "objets intacts"
        );
        assert!(
            migrate_album_folder(&out).unwrap().is_none(),
            "ne re-migre pas"
        );
    }

    /// 3 → 4 (P-s5) : le schéma 4 veut dire « ce fichier peut porter une
    /// carte », et l'étape n'estampille que cela. Même discipline que la
    /// précédente : le fichier **entier** est comparé, à l'estampille près, avec
    /// des vignettes présentes exprès — une migration non étagée qui refaisait
    /// tourner la conversion des `focal` aurait quelque chose à convertir et se
    /// verrait. Une carte et un bloc tourné y sont, intacts.
    #[test]
    fn un_album_de_schema_3_monte_en_4_sans_toucher_a_rien() {
        let (_photos, out) = dossier_test("migration-3-vers-4");
        let thumbs = out.join(".cache").join("thumbs");
        fs::create_dir_all(&thumbs).unwrap();
        image::RgbImage::from_fn(120, 80, |_, _| image::Rgb([120, 40, 200]))
            .save(thumbs.join("ta.jpg"))
            .unwrap();
        fs::write(out.join("thumbs.json"), r#"{"a.jpg":"ta.jpg"}"#).unwrap();

        let mut album = model::Album::new("t", Path::new("."), model::Size { w: 210.0, h: 210.0 });
        album.version = 3;
        album.root = ".".into();
        album.spreads.push(model::Spread {
            template: "solo".into(),
            slots: vec![model::Slot::new("a.jpg".into(), [0.2, 0.8])],
            caption: None,
            text: None,
            edited: true,
            locked: false,
            fond_gauche: None,
            fond_droite: None,
            objets: vec![
                model::Objet {
                    couleur: None,
                    police: None,
                    x: 20.0,
                    y: 30.0,
                    w: 100.0,
                    h: 60.0,
                    angle: -17.5,
                    contenu: model::Contenu::carte_de_voyage(2, 9),
                },
                model::Objet {
                    couleur: Some("#336699".into()),
                    police: None,
                    x: 30.0,
                    y: 30.0,
                    w: 40.0,
                    h: 20.0,
                    angle: 12.5,
                    contenu: model::Contenu::Texte {
                        texte: "Calvi".into(),
                        taille_pt: 11.0,
                        interligne_mm: None,
                        alignement: model::Alignement::Centre,
                        chapitre: false,
                    },
                },
            ],
        });
        let json = out.join("album.json");
        fs::write(&json, serde_json::to_string_pretty(&album).unwrap()).unwrap();

        let m = migrate_album_folder(&out)
            .unwrap()
            .expect("il y avait à estampiller");
        assert_eq!(m.depuis, 3);
        assert_eq!(
            (m.slots, m.irresolus),
            (0, 0),
            "l'étape 3 → 4 ne convertit rien"
        );
        album.version = model::SCHEMA;
        // L'étape 6 → 7 tire l'identité (les photos de ces albums n'existent
        // pas : aucune empreinte), et elle seule.
        album.album_id = identite_ecrite(&json);
        assert_eq!(
            fs::read_to_string(&json).unwrap(),
            serde_json::to_string_pretty(&album).unwrap(),
            "l'étape 3 → 4 a touché autre chose que la version"
        );
        let relu: model::Album = serde_json::from_str(&fs::read_to_string(&json).unwrap()).unwrap();
        assert_eq!(
            relu.spreads[0].slots[0].focal,
            [0.2, 0.8],
            "focal re-converti"
        );
        assert_eq!(
            relu.spreads[0].objets, album.spreads[0].objets,
            "objets intacts"
        );
        assert_eq!(
            relu.spreads[0].objets[0].contenu,
            model::Contenu::carte_de_voyage(2, 9)
        );
        assert!(
            migrate_album_folder(&out).unwrap().is_none(),
            "ne re-migre pas"
        );
    }

    /// 4 → 5, l'étape que S-s1 ajoute : **un stamp, et rien d'autre**. L'album
    /// de schéma 4 porte une carte et un texte (un fichier valide d'avant les
    /// stickers) ; il sort estampillé 5, objets intacts, sans reconversion des
    /// `focal` (ce que la migration non étagée aurait fait). Et un album qui
    /// porte un sticker se relit.
    #[test]
    fn un_album_de_schema_4_monte_en_5_sans_toucher_a_rien() {
        let (_photos, out) = dossier_test("migration-4-vers-5");
        fs::create_dir_all(&out).unwrap();
        let mut album = model::Album::new("t", Path::new("."), model::Size { w: 210.0, h: 210.0 });
        album.version = 4;
        album.root = ".".into();
        album.spreads.push(model::Spread {
            template: "solo".into(),
            slots: vec![model::Slot::new("a.jpg".into(), [0.2, 0.8])],
            caption: None,
            text: None,
            edited: true,
            locked: false,
            fond_gauche: None,
            fond_droite: None,
            objets: vec![model::Objet {
                couleur: None,
                police: None,
                x: 20.0,
                y: 30.0,
                w: 100.0,
                h: 60.0,
                angle: 0.0,
                contenu: model::Contenu::carte_de_voyage(2, 9),
            }],
        });
        let json = out.join("album.json");
        fs::write(&json, serde_json::to_string_pretty(&album).unwrap()).unwrap();

        let m = migrate_album_folder(&out)
            .unwrap()
            .expect("il y avait à estampiller");
        assert_eq!(m.depuis, 4);
        assert_eq!(
            (m.slots, m.irresolus),
            (0, 0),
            "l'étape 4 → 5 ne convertit rien"
        );
        // Depuis C-s1 la marche s'arrête au 6 : les étapes 4 → 5 et 5 → 6 sont
        // deux estampilles, et rien d'autre que la version ne bouge.
        album.version = model::SCHEMA;
        // L'étape 6 → 7 tire l'identité (les photos de ces albums n'existent
        // pas : aucune empreinte), et elle seule.
        album.album_id = identite_ecrite(&json);
        assert_eq!(
            fs::read_to_string(&json).unwrap(),
            serde_json::to_string_pretty(&album).unwrap(),
            "les étapes 4 → 5 → 6 ont touché autre chose que la version"
        );
        assert!(
            migrate_album_folder(&out).unwrap().is_none(),
            "ne re-migre pas"
        );
    }

    /// **Ce que le 5 achète, et ce qu'il n'achète pas.** Un build qui ne connaît
    /// pas `Sticker` échoue à *désérialiser* un album qui en porte un : la
    /// 1.3.0 lit tout avant de lire `version`, donc son erreur est « album.json
    /// illisible : unknown variant `sticker` » et **pas** un refus nommé. Rien
    /// n'est perdu (le fichier n'est pas réécrit), le message est seulement
    /// mauvais. Ce build lit `version` d'abord (voir le test du schéma futur),
    /// donc le refus nommé commence au schéma 6. On prouve ici l'échec du build
    /// d'avant, recréé : un `Contenu` sans la variante.
    #[test]
    fn un_album_qui_porte_un_sticker_est_estampille_5_et_se_relit() {
        let mut album = model::Album::new("t", Path::new("."), model::Size { w: 210.0, h: 210.0 });
        assert_eq!(
            album.version,
            model::SCHEMA,
            "ce build écrit le schéma courant"
        );
        album.spreads.push(model::Spread {
            objets: vec![model::Objet {
                couleur: None,
                police: None,
                x: 20.0,
                y: 30.0,
                w: 40.0,
                h: 35.0,
                angle: 12.5,
                contenu: model::Contenu::Sticker {
                    pack: "test".into(),
                    id: "coeur".into(),
                },
            }],
            ..model::Spread::vide()
        });
        let ecrit = serde_json::to_string_pretty(&album).unwrap();
        assert!(
            ecrit.contains(r#""type": "sticker""#),
            "le tag est dans le fichier : {ecrit}"
        );
        let relu: model::Album = serde_json::from_str(&ecrit).unwrap();
        assert_eq!(relu.spreads[0].objets, album.spreads[0].objets);

        // Le build d'avant : même énumération, moins la variante. Le fichier
        // le fait échouer à la lecture — c'est ce que le 5 remplace par un
        // refus nommé, puisque `version` se lit avant le reste.
        #[derive(serde::Deserialize)]
        #[serde(tag = "type", rename_all = "snake_case")]
        #[allow(dead_code)]
        enum ContenuDAvant {
            Texte {},
            Ornement {},
            Carte {},
        }
        let v: serde_json::Value = serde_json::from_str(&ecrit).unwrap();
        let objet = v["spreads"][0]["objets"][0].clone();
        assert!(serde_json::from_value::<ContenuDAvant>(objet).is_err());
    }

    /// **Ce que le 6 achète (C-s1).** Une case carnet n'est pas stockée : elle
    /// se lit dans le **nom** de sa disposition (`g_1x1c_1x1c_k4w5`). Un build
    /// qui ne connaît pas la grammaire lit ce nom comme un gabarit inconnu et
    /// retombe sur une seule case marginée, sans angle, sans bord et sans la
    /// moitié des photos : un livre faux, en silence. Le 6 remplace cela par
    /// le refus nommé des builds qui lisent `version` d'abord (S-s1 et après),
    /// et un album de schéma 5 se migre en 6 en n'y changeant rien d'autre.
    #[test]
    fn un_album_de_schema_5_se_migre_en_6_sans_toucher_au_carnet() {
        let (_photos, out) = dossier_test("migration-5-vers-6");
        fs::create_dir_all(&out).unwrap();
        let ecrit = r#"{"version":5,"title":"t","root":".","trim_mm":{"w":210.0,"h":210.0},
               "bleed_mm":3.0,"spreads":[{"template":"g_1x1c_1x1c_k4w5","slots":[
                 {"src":"a.jpg","focal":[0.2,0.8]},{"src":"b.jpg","focal":[0.5,0.5]}]}]}"#;
        fs::write(out.join("album.json"), ecrit).unwrap();
        let m = migrate_album_folder(&out)
            .unwrap()
            .expect("5 est sous 6 : il y avait à estampiller");
        assert_eq!((m.depuis, m.slots, m.irresolus), (5, 0, 0));
        let lu: model::Album =
            serde_json::from_str(&fs::read_to_string(out.join("album.json")).unwrap()).unwrap();
        assert_eq!(lu.version, model::SCHEMA);
        assert_eq!(lu.spreads[0].template, "g_1x1c_1x1c_k4w5");
        assert_eq!(lu.spreads[0].slots[0].focal, [0.2, 0.8], "focal intact");
        assert!(migrate_album_folder(&out).unwrap().is_none());
    }

    /// **L'étape de la carte modifiable (K1) est une estampille.** La carte
    /// réglée d'un album en 8 se réécrit comme elle était.
    #[test]
    fn un_album_en_8_n_est_qu_estampille_et_garde_sa_carte() {
        let (_photos, out) = dossier_test("migration-carte-modifiable");
        fs::create_dir_all(&out).unwrap();
        let avant = SCHEMA_DE_LA_CARTE_MODIFIABLE - 1;
        assert_eq!(avant, SCHEMA_DE_LA_CARTE_DES_PHOTOS);
        let reglages = r#"{"forme":"disque","lieux":{"p":{"nom":"Corte"}}}"#;
        let ecrit = format!(
            r#"{{"version":{avant},"title":"t","album_id":"0123456789abcdef0123456789abcdef",
               "trim_mm":{{"w":210.0,"h":210.0}},
               "bleed_mm":3.0,"spreads":[{{"template":"vide","slots":[],"objets":[
                 {{"x":1.0,"y":2.0,"w":3.0,"h":4.0,"type":"carte","source":"photos","reglages":{reglages}}}]}}]}}"#
        );
        fs::write(out.join("album.json"), &ecrit).unwrap();
        let m = migrate_album_folder(&out).unwrap().expect("à estampiller");
        assert_eq!((m.depuis, m.slots, m.empreintes), (avant, 0, 0));
        let relu = fs::read_to_string(out.join("album.json")).unwrap();
        let v: serde_json::Value = serde_json::from_str(&relu).unwrap();
        assert_eq!(v["version"], model::SCHEMA);
        let attendu: serde_json::Value = serde_json::from_str(reglages).unwrap();
        assert_eq!(v["spreads"][0]["objets"][0]["reglages"], attendu);
        assert!(migrate_album_folder(&out).unwrap().is_none());
    }

    /// **L'étape de la carte des photos (C-s3b) est une estampille.** Un album
    /// d'avant elle, qui porte une carte de voyage, monte au schéma courant
    /// sans qu'un octet d'autre ne bouge : la carte se relit `Voyage` sans
    /// réglage et se réécrit comme elle était.
    #[test]
    fn un_album_d_avant_la_carte_des_photos_n_est_qu_estampille() {
        let (_photos, out) = dossier_test("migration-carte-des-photos");
        fs::create_dir_all(&out).unwrap();
        let avant = SCHEMA_DE_LA_CARTE_DES_PHOTOS - 1;
        let ecrit = format!(
            r#"{{"version":{avant},"title":"t","root":".","trim_mm":{{"w":210.0,"h":210.0}},
               "bleed_mm":3.0,"spreads":[{{"template":"vide","slots":[],"objets":[
                 {{"x":1.0,"y":2.0,"w":3.0,"h":4.0,"type":"carte","debut":2,"fin":9}}]}}]}}"#
        );
        fs::write(out.join("album.json"), &ecrit).unwrap();
        let m = migrate_album_folder(&out)
            .unwrap()
            .expect("il y avait à estampiller");
        assert_eq!(avant, 7, "l'étape suit celle de l'album portable");
        assert_eq!((m.depuis, m.slots, m.irresolus), (avant, 0, 0));
        let relu = fs::read_to_string(out.join("album.json")).unwrap();
        let lu: model::Album = serde_json::from_str(&relu).unwrap();
        assert_eq!(lu.version, model::SCHEMA);
        assert_eq!(
            lu.spreads[0].objets[0].contenu,
            model::Contenu::carte_de_voyage(2, 9)
        );
        assert!(
            relu.contains(
                r#""type": "carte",
          "debut": 2,
          "fin": 9
        }"#
            ),
            "la carte s'écrit comme avant : {relu}"
        );
        assert!(migrate_album_folder(&out).unwrap().is_none());

        // Et l'album d'avant que le build d'avant relirait est refusé par son
        // nom s'il vient du schéma qui porte une carte des photos.
        let futur = r#"{"version":99,"title":"t","root":".","trim_mm":{"w":210.0,"h":210.0},
               "bleed_mm":3.0,"spreads":[{"template":"vide","slots":[],"objets":[
                 {"x":1.0,"y":2.0,"w":3.0,"h":4.0,"type":"carte","source":"photos"}]}]}"#;
        fs::write(out.join("album.json"), futur).unwrap();
        assert!(migrate_album_folder(&out)
            .unwrap_err()
            .is::<SchemaTropRecent>());
    }

    /// **Un schéma futur est refusé par son nom, même quand il porte ce que ce
    /// build ne sait pas désérialiser** : une variante de `Contenu` inconnue
    /// (`hologramme`) ne doit pas se lire comme « album.json illisible » —
    /// `version` se lit avant le reste. C'est ce que le 5 n'a pas pu offrir à
    /// la 1.3.0, qui désérialisait tout d'abord ; ce build et les suivants le
    /// font.
    #[test]
    fn un_schema_futur_a_variante_inconnue_est_refuse_par_son_nom() {
        let (_photos, out) = dossier_test("migration-futur-variante");
        fs::create_dir_all(&out).unwrap();
        let json = out.join("album.json");
        let ecrit = r#"{"version":99,"title":"t","root":".","trim_mm":{"w":210.0,"h":210.0},
               "bleed_mm":3.0,"spreads":[{"template":"vide","slots":[],"objets":[
                 {"x":1.0,"y":2.0,"w":3.0,"h":4.0,"type":"hologramme","rayon":7}]}]}"#;
        fs::write(&json, ecrit).unwrap();

        let err = migrate_album_folder(&out).expect_err("un schéma futur doit être refusé");
        assert!(
            err.is::<SchemaTropRecent>(),
            "refus nommé attendu, pas une erreur serde : {err:#}"
        );
        assert!(format!("{err}").contains("99"), "{err}");
        assert_eq!(fs::read_to_string(&json).unwrap(), ecrit, "réécrit");

        // Un fichier qui n'est pas du JSON, ou sans version, reste illisible.
        fs::write(&json, "pas du json").unwrap();
        let err = migrate_album_folder(&out).expect_err("illisible");
        assert!(!err.is::<SchemaTropRecent>());
        assert!(format!("{err:#}").contains("illisible"), "{err:#}");
    }

    /// Un album écrit par un build plus récent est refusé, au lieu d'être
    /// ouvert en perdant en silence ce que ce build ne sait pas lire. C'est
    /// la seule chose que la montée de schéma achète, et c'est ici qu'elle
    /// s'achète : un `>=` laissait passer sans un mot tout ce qui vient
    /// d'au-dessus.
    #[test]
    fn un_album_de_schema_inconnu_est_refuse_et_pas_reecrit() {
        let (_photos, out) = dossier_test("migration-trop-recent");
        fs::create_dir_all(&out).unwrap();
        let json = out.join("album.json");
        let ecrit = format!(
            r#"{{"version":{},"title":"t","root":".","trim_mm":{{"w":210.0,"h":210.0}},
               "bleed_mm":3.0,"spreads":[]}}"#,
            model::SCHEMA + 1
        );
        fs::write(&json, &ecrit).unwrap();

        let err = migrate_album_folder(&out).expect_err("un schéma inconnu doit être refusé");
        assert!(
            err.is::<SchemaTropRecent>(),
            "le refus doit être reconnaissable par ses appelants : {err:#}"
        );
        let msg = format!("{err}");
        assert!(msg.contains(&(model::SCHEMA + 1).to_string()), "{msg}");
        assert!(msg.contains(&model::SCHEMA.to_string()), "{msg}");
        assert_eq!(
            fs::read_to_string(&json).unwrap(),
            ecrit,
            "le fichier a été réécrit"
        );
    }

    /// Une photo sans vignette garde son focal, et se compte. Un album qui
    /// migre à moitié le dit ; il ne se tait pas, et il ne re-migre pas.
    #[test]
    fn une_photo_irresolue_est_comptee_et_lalbum_est_quand_meme_estampille() {
        let (_photos, out) = dossier_test("migration-trou");
        fs::create_dir_all(out.join(".cache").join("thumbs")).unwrap();
        fs::write(out.join("thumbs.json"), r#"{}"#).unwrap();
        // Littéral, pour la même raison que le test au-dessus.
        fs::write(
            out.join("album.json"),
            r#"{"version":1,"title":"t","root":".","trim_mm":{"w":210.0,"h":210.0},
               "bleed_mm":3.0,"spreads":[{"template":"duo","slots":[
                 {"src":"a.jpg","focal":[0.2,0.8]}]}]}"#,
        )
        .unwrap();

        let m = migrate_album_folder(&out)
            .unwrap()
            .expect("il y avait à migrer");
        assert_eq!((m.slots, m.irresolus), (1, 1));
        let lu: model::Album =
            serde_json::from_str(&fs::read_to_string(out.join("album.json")).unwrap()).unwrap();
        assert_eq!(lu.version, model::SCHEMA, "estampillé quand même");
        assert_eq!(lu.spreads[0].slots[0].focal, [0.2, 0.8], "gardé tel quel");
        assert!(
            migrate_album_folder(&out).unwrap().is_none(),
            "ne re-migre pas"
        );
    }

    /// The 16/08 case, first form: an empty folder. The old behaviour was a
    /// 0-spread album.pdf and exit 0; the contract is a named error, a
    /// non-zero exit and no file.
    #[test]
    fn un_dossier_vide_ne_produit_aucun_fichier() {
        let (photos, out) = dossier_test("vide");
        let err = build_album(&photos, &out, BuildOptions::default())
            .err()
            .expect("le build aurait dû refuser");
        let msg = format!("{err:#}");
        assert!(msg.contains("aucune photo exploitable"), "{msg}");
        rien_d_ecrit(&out);
    }

    /// Second form: files with photo extensions the decoder refuses. The
    /// error names the files, because the names are the whole diagnosis.
    #[test]
    fn un_dossier_de_fichiers_corrompus_est_refuse_et_nomme() {
        let (photos, out) = dossier_test("corrompu");
        fs::write(photos.join("cassee-1.jpg"), b"pas un jpeg du tout").unwrap();
        fs::write(photos.join("cassee-2.jpg"), &[0xFF, 0xD8, 0xFF, 0x00]).unwrap();
        let err = build_album(&photos, &out, BuildOptions::default())
            .err()
            .expect("le build aurait dû refuser");
        let msg = format!("{err:#}");
        assert!(msg.contains("aucune photo exploitable"), "{msg}");
        assert!(
            msg.contains("cassee-1.jpg"),
            "les noms font le diagnostic : {msg}"
        );
        rien_d_ecrit(&out);
    }

    /// Third form: a mixed folder whose only readable photo cannot print
    /// (80 px). Everything is set aside, so the build refuses with the
    /// counts, instead of writing an album of zero pages.
    #[test]
    fn un_dossier_mixte_sans_photo_exploitable_est_refuse() {
        let (photos, out) = dossier_test("mixte");
        fs::write(photos.join("cassee.jpg"), b"tronquee").unwrap();
        petit_jpeg(&photos.join("minuscule.jpg"), 1);
        let err = build_album(&photos, &out, BuildOptions::default())
            .err()
            .expect("le build aurait dû refuser");
        let msg = format!("{err:#}");
        assert!(msg.contains("écartées"), "{msg}");
        assert!(
            msg.contains("illisible"),
            "le compte des illisibles manque : {msg}"
        );
        rien_d_ecrit(&out);
    }

    /// A printable JPEG: 2000 px holds even a full page of 21 cm at 260 ppi,
    /// so every template is open to it, and genuinely distinct per seed. The
    /// perceptual hashes see an image as a tiny grid, so the picture IS a
    /// tiny grid: an 8 × 8 board of pseudo-random colour cells. Two boards
    /// from two seeds land ~32 dHash bits apart, beyond every duplicate
    /// threshold including the composer's own 24-bit rule. Anything with
    /// repeated structure (lines, bands) collapses to the same hash.
    /// Files are stamped an hour apart so they are not one burst.
    fn jpeg_imprimable(path: &Path, seed: u32) {
        jpeg_de(path, seed, 2000);
    }

    fn jpeg_de(path: &Path, seed: u32, px: u32) {
        let mut rng = seed.wrapping_mul(2654435761).wrapping_add(97);
        let mut cells = [[0u8; 3]; 64];
        for c in cells.iter_mut() {
            for ch in c.iter_mut() {
                rng = rng.wrapping_mul(1664525).wrapping_add(1013904223);
                *ch = (rng >> 24) as u8;
            }
        }
        let case = px / 8;
        let img = image::RgbImage::from_fn(px, px, |x, y| {
            image::Rgb(cells[((y / case).min(7) * 8 + (x / case).min(7)) as usize])
        });
        img.save(path).unwrap();
        let f = fs::File::options().write(true).open(path).unwrap();
        let t = std::time::SystemTime::UNIX_EPOCH
            + std::time::Duration::from_secs(1_700_000_000 + u64::from(seed) * 3600);
        f.set_modified(t).unwrap();
    }

    /// Le PDF d'impression, sans ce qui n'est pas fonction de l'album :
    /// `/Info`, le flux XMP et `/ID` portent l'instant du rendu.
    fn pdf_sans_instant(path: &Path) -> Vec<(lopdf::ObjectId, String)> {
        let doc = lopdf::Document::load(path).unwrap();
        let info = doc
            .trailer
            .get(b"Info")
            .and_then(lopdf::Object::as_reference)
            .ok();
        let meta = doc.catalog().ok().and_then(|c| {
            c.get(b"Metadata")
                .and_then(lopdf::Object::as_reference)
                .ok()
        });
        doc.objects
            .iter()
            .filter(|(id, _)| Some(**id) != info && Some(**id) != meta)
            .map(|(id, o)| {
                let texte = match o {
                    lopdf::Object::Stream(st) => {
                        let mut dict = st.dict.clone();
                        // Le flux des références croisées porte `/ID`.
                        dict.remove(b"ID");
                        let contenu = if dict.has_type(b"XRef") {
                            Vec::new()
                        } else {
                            st.content.clone()
                        };
                        format!("{dict:?} {}", crate::export::hex_sha256(&contenu))
                    }
                    autre => format!("{autre:?}"),
                };
                (*id, texte)
            })
            .collect()
    }

    /// **Y3 : la migration 6 → 7, comparée sur le fichier entier, avec de
    /// vraies photos.** L'album est composé par ce build, puis ramené à ce
    /// qu'écrivait le schéma 6 (un `root` absolu, ni identité ni table) : sans
    /// photos, l'étape n'aurait rien à hacher et le test passerait seul (le
    /// piège du 05/09). La migration recopie `root` dans `lieu.json` **avant**
    /// de le retirer, hache toute photo citée, la réserve comprise, et ne
    /// touche à rien d'autre. Le PDF d'impression est le même à l'octet, hors
    /// de l'instant du rendu.
    #[test]
    fn un_album_6_migre_en_7_fichier_entier_et_pdf_identique() {
        let (photos, out) = dossier_test("migration-6-vers-7");
        for i in 0..5 {
            jpeg_imprimable(&photos.join(format!("photo-{i}.jpg")), i);
        }
        // Une photo trop petite : elle part en réserve, citée par curation.json.
        jpeg_de(&photos.join("petite.jpg"), 9, 300);
        build_album(&photos, &out, options_datees()).unwrap();
        // Y1 sur une vraie composition : ni `root` ni aucun chemin absolu.
        crate::portable::tests::sans_chemin_absolu(
            &fs::read_to_string(out.join("album.json")).unwrap(),
        );

        // Le dossier tel que le schéma 6 le laissait.
        let mut v6 = crate::portable::lire(&out).unwrap();
        v6.version = 6;
        v6.album_id.clear();
        v6.photos.clear();
        let mut brut = serde_json::to_value(&v6).unwrap();
        brut["root"] = photos.to_string_lossy().into_owned().into();
        let texte_v6 = serde_json::to_string_pretty(&brut).unwrap();
        let json = out.join("album.json");
        fs::write(&json, &texte_v6).unwrap();
        for f in [crate::portable::LIEU, crate::portable::EMPREINTES] {
            let _ = fs::remove_file(out.join(f));
        }
        let curation: Vec<model::Discard> =
            serde_json::from_str(&fs::read_to_string(out.join("curation.json")).unwrap()).unwrap();
        assert!(
            curation.iter().any(|d| d.src == "petite.jpg"),
            "la réserve doit citer une photo, sinon le test ne mord pas sur elle"
        );

        let profil = crate::printer::PrinterProfile::par_id("lulu").unwrap();
        let avant = out.join("avant.pdf");
        crate::print::render_print_pdf(&out, profil, &avant, &|_| {}, &|| false).unwrap();
        assert_eq!(
            fs::read_to_string(&json).unwrap(),
            texte_v6,
            "rendre n'écrit pas"
        );

        let m = migrate_album_folder(&out).unwrap().expect("6 est sous 7");
        assert_eq!(m.depuis, 6);
        assert_eq!(m.slots, 0);
        assert_eq!(m.empreintes, 6, "cinq photos posées et une en réserve");

        // `lieu.json` porte la racine d'avant.
        let lieu = crate::portable::lire_lieu(&out).expect("lieu.json");
        assert_eq!(PathBuf::from(&lieu.racine), photos);
        // Le fichier entier : celui d'avant, estampillé, l'identité posée, la
        // table des empreintes calculée ici, hors du code qui migre.
        let mut attendu = v6.clone();
        attendu.version = model::SCHEMA;
        attendu.album_id = identite_ecrite(&json);
        assert_eq!(lieu.album_id, attendu.album_id);
        let mut srcs: Vec<String> = v6
            .spreads
            .iter()
            .flat_map(|s| s.slots.iter().map(|sl| sl.src.clone()))
            .chain(
                v6.cover
                    .iter()
                    .filter_map(|c| c.photo.as_ref())
                    .map(|p| p.src.clone()),
            )
            .chain(curation.iter().map(|d| d.src.clone()))
            .collect();
        srcs.sort();
        srcs.dedup();
        assert_eq!(srcs.len(), 6);
        for src in srcs {
            let sha = crate::export::sha256_du_fichier(&photos.join(&src)).unwrap();
            attendu.photos.insert(src, sha);
        }
        let ecrit = fs::read_to_string(&json).unwrap();
        assert_eq!(ecrit, serde_json::to_string_pretty(&attendu).unwrap());
        assert!(
            !ecrit.contains(&*photos.to_string_lossy()),
            "root est parti"
        );
        assert_eq!(
            fs::read_to_string(out.join("album.json.bak")).unwrap(),
            texte_v6,
            "l'album d'avant survit en .bak"
        );
        assert!(
            migrate_album_folder(&out).unwrap().is_none(),
            "ne re-migre pas"
        );

        let apres = out.join("apres.pdf");
        crate::print::render_print_pdf(&out, profil, &apres, &|_| {}, &|| false).unwrap();
        assert_eq!(pdf_sans_instant(&avant), pdf_sans_instant(&apres));
    }

    /// **Un album en 6 et un album en 7 s'ouvrent tous les deux, et la
    /// carte des photos y trouve ses lieux** alors que `root` n'est plus dans
    /// `album.json` : l'itinéraire se lit sous la racine que la résolution a
    /// posée. Le 6 passe par les deux étapes (identité, empreintes), le 7 par
    /// la seule estampille. Puis le projet entier déménage, `lieu.json` ne dit
    /// plus rien de vrai, et la carte se dessine encore, à l'identique.
    #[test]
    fn un_6_et_un_7_s_ouvrent_et_leur_carte_des_photos_se_dessine() {
        for depuis in [6_u32, 7] {
            let (photos, out) = dossier_test(&format!("courant-depuis-{depuis}"));
            photos_situees(&photos, false);
            build_album(&photos, &out, options_datees()).unwrap();
            let json = out.join("album.json");

            // L'album tel que ce schéma l'écrivait : sans carte des photos.
            let mut avant = crate::portable::lire(&out).unwrap();
            avant.version = depuis;
            for s in &mut avant.spreads {
                s.objets.clear();
            }
            if depuis == 6 {
                avant.album_id.clear();
                avant.photos.clear();
                let _ = fs::remove_file(out.join(crate::portable::LIEU));
                let _ = fs::remove_file(out.join(crate::portable::EMPREINTES));
            }
            let mut brut = serde_json::to_value(&avant).unwrap();
            if depuis == 6 {
                brut["root"] = photos.to_string_lossy().into_owned().into();
            }
            fs::write(&json, serde_json::to_string_pretty(&brut).unwrap()).unwrap();

            let m = migrate_album_folder(&out).unwrap().expect("à migrer");
            assert_eq!(m.depuis, depuis);
            assert_eq!(m.empreintes, if depuis == 6 { 4 } else { 0 });
            assert!(migrate_album_folder(&out).unwrap().is_none());
            let mut album = crate::portable::lire(&out).unwrap();
            assert_eq!(album.version, model::SCHEMA);
            assert_eq!(album.photos.len(), 4);
            if depuis == 7 {
                assert_eq!(album.album_id, avant.album_id, "l'identité ne bouge pas");
            }

            album.spreads[0].objets.push(model::Objet {
                x: 230.0,
                y: 20.0,
                w: 150.0,
                h: 150.0,
                angle: 0.0,
                contenu: model::Contenu::carte_des_photos(),
                police: None,
                couleur: None,
            });
            write_album_json(&out, &album).unwrap();
            crate::portable::tests::sans_chemin_absolu(&fs::read_to_string(&json).unwrap());
            let dessin = |out: &Path| {
                let d = crate::carte::dessins_de_l_album(&crate::portable::lire(out).unwrap(), out);
                assert_eq!(d.len(), 1, "depuis {depuis} : la carte se dessine");
                assert!(!d[0].dessin.textes.is_empty(), "les noms des lieux");
                serde_json::to_string(&d[0]).unwrap()
            };
            let ici = dessin(&out);

            // Reçu en valeur, comme de la fenêtre (C-s4) : sans racine, le
            // panneau ne verrait aucun lieu ; `poser_racine_locale` la rend.
            let mut recu: model::Album =
                serde_json::from_str(&serde_json::to_string(&album).unwrap()).unwrap();
            assert!(recu.root.is_empty(), "la racine ne voyage pas");
            crate::portable::poser_racine_locale(&out, &mut recu);
            let infos = crate::carte::infos_de_l_album(
                &recu,
                Some(&out),
                &crate::carte::DemandeInfos::de(
                    &model::SourceCarte::Photos,
                    &Default::default(),
                    150.0,
                ),
            );
            assert_eq!(infos.raison, None);
            assert_eq!(infos.lieux.len(), 2, "depuis {depuis} : {:?}", infos.lieux);

            // Le projet déménage, album et photos ensemble.
            let base = photos.parent().unwrap();
            assert_eq!(out.parent(), Some(base));
            let ailleurs = base.with_file_name(format!(
                "{}-ailleurs",
                base.file_name().unwrap().to_string_lossy()
            ));
            let _ = fs::remove_dir_all(&ailleurs);
            fs::rename(base, &ailleurs).unwrap();
            let out = ailleurs.join(out.file_name().unwrap());
            assert_eq!(dessin(&out), ici, "depuis {depuis} : après le déménagement");
            fs::remove_dir_all(&ailleurs).unwrap();
        }
    }

    /// Chantier 6, the 16/08 case: three photos used to lose two to the
    /// « parasite » filter and make a one-spread album. A small folder now
    /// keeps only the certain rejects: the three photos are all in the book.
    #[test]
    fn trois_photos_font_un_petit_album_complet() {
        let (photos, out) = dossier_test("trois");
        for i in 0..3 {
            jpeg_imprimable(&photos.join(format!("photo-{i}.jpg")), i);
        }
        let report = build_album(&photos, &out, BuildOptions::default())
            .expect("trois photos font un album, pas un refus");
        let slots: usize = report.album.spreads.iter().map(|s| s.slots.len()).sum();
        assert_eq!(slots, 3, "les trois photos sont dans l'album");
        // Les planches de photographies : la garde et le colophon sont deux
        // pages de plus, écrites par la machine sur le livre lui-même.
        let planches = planches_photo(&report.album);
        assert!(
            (1..=3).contains(&planches),
            "{planches} planches pour 3 photos"
        );
        assert!(out.join("album.pdf").exists());
    }

    /// Combien de planches portent des photographies, la garde et le
    /// colophon mis à part.
    fn planches_photo(album: &model::Album) -> usize {
        album.spreads.iter().filter(|s| !s.slots.is_empty()).count()
    }

    /// **The face travels with the album, and only when it was chosen.**
    ///
    /// Three things at once, and each one is a defect this session could
    /// have shipped: a recomposition destroys any field `BuildOptions` does
    /// not carry, so the choice has to survive one; the chosen face has to
    /// reach the rendered PDF, or the picker would be decoration; and an
    /// album that chose nothing must come out **byte for byte** what it came
    /// out before this session existed, or every album on every disk changed
    /// the day the picker landed.
    #[test]
    fn la_police_survit_a_la_recomposition_et_change_le_pdf() {
        let (photos, out) = dossier_test("police");
        for i in 0..3 {
            jpeg_imprimable(&photos.join(format!("photo-{i}.jpg")), i);
        }
        build_album(&photos, &out, options_datees()).expect("un album");
        let sans = apercu_fixe(&out);

        // Une vraie face, posée comme l'app la pose : extraite, jamais le
        // fichier système recopié. La face du projet fait l'affaire — ce que
        // le test regarde n'est pas laquelle, c'est que ce soit elle.
        let source =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/SourceSans3-Regular.ttf");
        let police = poser_police(&out, &source, 0).expect("la face se pose");
        assert_eq!(police.fichier, crate::font::POLICE_TTF);
        assert_eq!(police.postscript, crate::font::FONT_NAME);
        assert!(
            out.join(crate::font::POLICE_TTF).is_file(),
            "le fichier vit à côté d'album.json, pas ailleurs"
        );

        // La recomposition la garde : c'est le champ que rien d'autre ne
        // rattraperait, le fichier restant sur le disque sans que l'album le
        // nomme plus.
        let opts = BuildOptions {
            police: Some(police.clone()),
            ..options_datees()
        };
        let repris = build_album(&photos, &out, opts).expect("recomposition");
        assert_eq!(repris.album.police.as_ref(), Some(&police));

        // Et elle atteint le rendu. Les octets diffèrent : la face extraite
        // n'est pas le fichier entier, donc `FontFile2` change — et c'est
        // bien le seul chemin par lequel un choix de police peut compter.
        let avec = apercu_fixe(&out);
        assert_ne!(sans, avec, "la face choisie n'atteint pas le PDF");

        // Le retour en arrière est exact, pas approché : un album qui n'a
        // pas changé de face ne doit pas changer d'un octet.
        let mut album = repris.album.clone();
        album.police = None;
        write_album_json(&out, &album).unwrap();
        assert_eq!(
            sans,
            apercu_fixe(&out),
            "sans police choisie, le PDF d'avant cette session, à l'octet"
        );
    }

    /// The three promises of the adjustments' storage, on a real build.
    /// A recomposition carries the table (dropping the field from
    /// `BuildOptions` makes this fall); the preview render applies it
    /// (neutralising the application in `render_album_pdf` makes this fall);
    /// and two renders of the same adjusted album are byte-identical at a
    /// fixed instant, exactly like the unadjusted ones.
    #[test]
    fn la_recomposition_garde_les_reglages_et_lapercu_les_applique() {
        let (photos, out) = dossier_test("reglages");
        for i in 0..3 {
            jpeg_imprimable(&photos.join(format!("photo-{i}.jpg")), i);
        }
        let report =
            build_album(&photos, &out, options_datees()).expect("trois photos font un album");
        let src = report
            .album
            .spreads
            .iter()
            .flat_map(|s| s.slots.iter())
            .next()
            .expect("au moins une photo")
            .src
            .clone();

        // One clock for every render below: the diffs are about pixels.
        let nu = apercu_fixe(&out);

        // The recomposition path: same folder, the réglage in the options,
        // exactly what `recompose_album` passes.
        let mut opts = options_datees();
        opts.reglages.insert(
            src.clone(),
            model::Reglage {
                expo: 1.0,
                contraste: 0.0,
                nb: false,
            },
        );
        let repris = build_album(&photos, &out, opts).expect("recomposition");
        assert_eq!(
            repris.album.reglages.get(&src),
            Some(&model::Reglage {
                expo: 1.0,
                contraste: 0.0,
                nb: false
            }),
            "la table survit à la recomposition"
        );

        let regle = apercu_fixe(&out);
        assert_ne!(nu, regle, "le réglage doit atteindre l'aperçu rendu");

        let regle_bis = apercu_fixe(&out);
        assert_eq!(
            regle, regle_bis,
            "deux rendus du même album réglé, à l'octet"
        );

        // Take the réglage away and the render is today's again: the
        // identity is the default, not a near miss.
        let mut album = repris.album.clone();
        album.reglages.clear();
        write_album_json(&out, &album).unwrap();
        assert_eq!(nu, apercu_fixe(&out));
    }

    /// Ten photos: the album is sized on the folder, not on the 48 spreads
    /// asked by default. Every photo lands.
    #[test]
    fn dix_photos_font_un_album_proportionne() {
        let (photos, out) = dossier_test("dix");
        for i in 0..10 {
            jpeg_imprimable(&photos.join(format!("photo-{i}.jpg")), i);
        }
        let report =
            build_album(&photos, &out, BuildOptions::default()).expect("dix photos font un album");
        let slots: usize = report.album.spreads.iter().map(|s| s.slots.len()).sum();
        assert_eq!(slots, 10, "les dix photos sont dans l'album");
        let planches = planches_photo(&report.album);
        assert!(
            (2..=6).contains(&planches),
            "{planches} planches pour 10 photos"
        );
        // Le livre s'ouvre sur une page blanche et se ferme sur le colophon.
        assert!(
            report.album.spreads[0].slots.is_empty(),
            "{}",
            report.album.spreads[0].template
        );
        assert_eq!(
            report.album.spreads.last().unwrap().template,
            crate::colophon::TEMPLATE
        );
    }

    /// Un album neuf n'a pas de faux-titre (1.1-d), et sa page 1 ne porte
    /// aucune photo : sa première planche est vide, la moitié gauche — collée
    /// dans la couverture chez qui relie page par page — comme la droite, et
    /// le prévol n'a rien à en dire. Les faits que portait le faux-titre
    /// restent sur le colophon, et la couverture les lit dans les faits.
    ///
    /// Le prévol entier à zéro se mesure sur les jeux de référence : un
    /// dossier synthétique de douze photos n'a ni les 24 pages ni la
    /// définition de couverture d'un vrai livre, et ces deux refus-là ne
    /// disent rien de la première planche.
    #[test]
    fn un_album_neuf_s_ouvre_sur_une_page_blanche_et_le_prevol_est_a_zero() {
        let (photos, out) = dossier_test("sans-garde");
        for i in 0..12 {
            jpeg_imprimable(&photos.join(format!("photo-{i:02}.jpg")), i);
        }
        let report = build_album(&photos, &out, options_datees()).expect("un album");
        let album = &report.album;
        assert!(
            !album
                .spreads
                .iter()
                .any(|s| s.template == crate::garde::TEMPLATE),
            "aucun faux-titre"
        );
        let premiere = &album.spreads[0];
        assert_eq!(premiere.template, "vide", "page 1 sans photo");
        assert!(premiere.slots.is_empty() && premiere.caption.is_none());
        assert!(!album.spreads[1].slots.is_empty(), "les photos suivent");
        let g = crate::pdf::geometry(album);
        assert_eq!(
            crate::imposition::objets_a_gauche(&crate::scene::Scene::of(premiere, &g), &g),
            0,
            "{} porte quelque chose à gauche",
            premiere.template
        );
        assert!(
            album.colophon.is_some(),
            "les faits restent sur le colophon"
        );
        assert_eq!(
            album.spreads.last().unwrap().template,
            crate::colophon::TEMPLATE
        );
        assert_eq!(
            album.cover.as_ref().map(|c| c.subtitle.clone()),
            album
                .colophon
                .as_ref()
                .map(|f| crate::garde::ligne_des_dates(f, Langue::Fr).unwrap_or_default()),
            "la couverture lit ses dates dans les faits, pas sur une planche"
        );

        let cp = crate::printer::relieur();
        let r = crate::prevol::prevol_album(&out, cp).unwrap();
        let propres_au_jeu = ["pagination", "couverture_resolution"];
        let reste: Vec<_> = r
            .defauts
            .iter()
            .filter(|d| d.bloquant && !propres_au_jeu.contains(&d.regle))
            .collect();
        assert!(reste.is_empty(), "prévol : {reste:?}");
        assert!(
            !r.defauts.iter().any(|d| d.regle == "imposition"),
            "{:?}",
            r.defauts
        );
        let _ = fs::remove_dir_all(&out);
    }

    /// Un album qui a son faux-titre le garde à la recomposition : 1.1-d ne
    /// change que les albums neufs.
    #[test]
    fn la_recomposition_reporte_une_garde_existante() {
        let (photos, out) = dossier_test("garde-reportee");
        for i in 0..10 {
            jpeg_imprimable(&photos.join(format!("photo-{i}.jpg")), i);
        }
        let opts = BuildOptions {
            garde: true,
            ..options_datees()
        };
        let avant = build_album(&photos, &out, opts)
            .expect("un album avec garde")
            .album;
        assert_eq!(avant.spreads[0].template, crate::garde::TEMPLATE);

        let r = crate::recomposition::recomposer(
            &out,
            crate::recomposition::Recomposition {
                aujourdhui: Some(jour_fixe()),
                ..Default::default()
            },
        );
        let repris = r.expect("recomposition").album;
        assert_eq!(
            repris.spreads[0].template,
            crate::garde::TEMPLATE,
            "la garde reste"
        );
        let _ = fs::remove_dir_all(&out);
    }

    /// The threshold itself, tested through the refusal messages so it costs
    /// nothing. Tiny photos, a strict majority of them dated by a Takeout
    /// sidecar (so the fingerprint is a signal), the rest EXIF-less: they
    /// all die of « definition » below 25 (the parasite filter is off), and
    /// the undated ones die of « parasite » at 25 (it is back on).
    #[test]
    fn la_bascule_du_petit_dossier_est_a_25_photos() {
        let dossier = |nom: &str, n: u32| {
            let (photos, out) = dossier_test(nom);
            for i in 0..n {
                petit_jpeg(&photos.join(format!("p-{i}.jpg")), i);
                // Treize datées sur vingt-cinq, treize sur vingt-quatre : la
                // majorité stricte des deux côtés du seuil.
                if i < 13 {
                    fs::write(
                        photos.join(format!("p-{i}.jpg.json")),
                        format!(
                            r#"{{"photoTakenTime":{{"timestamp":"{}"}}}}"#,
                            1_600_000_000 + u64::from(i) * 3_600
                        ),
                    )
                    .unwrap();
                }
            }
            (photos, out)
        };
        let (photos, out) = dossier("bascule24", 24);
        let err = build_album(&photos, &out, BuildOptions::default())
            .err()
            .expect("tout est trop petit pour imprimer");
        let msg = format!("{err:#}");
        assert!(msg.contains("definition"), "{msg}");
        assert!(
            !msg.contains("parasite"),
            "à 24, le filtre parasite est coupé : {msg}"
        );

        let (photos, out) = dossier("bascule25", 25);
        let err = build_album(&photos, &out, BuildOptions::default())
            .err()
            .expect("tout est écarté");
        let msg = format!("{err:#}");
        assert!(
            msg.contains("12 parasite"),
            "à 25, le filtre parasite revient : {msg}"
        );
    }

    /// The same twenty-five tiny photos with no date at all: the fingerprint
    /// is nobody's, so the filter that came back at 25 stays off, and the
    /// photos die of « definition » alone. This is the folder of scanned
    /// prints, in miniature: it used to be refused as a mass of parasites.
    #[test]
    fn sans_aucune_empreinte_le_filtre_parasite_ne_s_arme_pas() {
        let (photos, out) = dossier_test("bascule25-nu");
        for i in 0..25 {
            petit_jpeg(&photos.join(format!("p-{i}.jpg")), i);
        }
        let err = build_album(&photos, &out, BuildOptions::default())
            .err()
            .expect("tout est trop petit pour imprimer");
        let msg = format!("{err:#}");
        assert!(msg.contains("definition"), "{msg}");
        assert!(
            !msg.contains("parasite"),
            "sans empreinte majoritaire, rien n'est parasite : {msg}"
        );
    }

    /// Le Takeout de 5.1, en synthétique : des photos sans EXIF dont les
    /// dates vivent dans les sidecars JSON de Google, étalées sur trois
    /// jours. Les dates réparées font trois chapitres et aucun parasite ;
    /// la paire `-edited` garde la version éditée et écarte l'originale,
    /// nommée dans `curation.json` avec son vainqueur. Mordant : rendre la
    /// date de sidecar non fiable fait tout tomber en parasites (le test
    /// d'à côté le montre), inverser la règle `-edited` casse les deux
    /// assertions de la paire.
    #[test]
    fn un_takeout_synthetique_compose_avec_les_dates_reparees() {
        let (photos, out) = dossier_test("takeout");
        for i in 0..30 {
            jpeg_imprimable(&photos.join(format!("photo-{i:02}.jpg")), i);
        }
        // Trois jours, dix photos par jour, une heure d'écart : le fuseau
        // n'existe pas dans un Takeout, ces timestamps sont des epochs UTC.
        for i in 0u64..30 {
            let ts = 1_600_000_000 + (i / 10) * 2 * 86_400 + (i % 10) * 3_600;
            fs::write(
                photos.join(format!("photo-{i:02}.jpg.json")),
                format!(r#"{{"photoTakenTime":{{"timestamp":"{ts}"}}}}"#),
            )
            .unwrap();
        }
        // Google pose la version éditée sans sidecar, à côté de l'originale
        // qui en a un : la date de l'éditée vient du sidecar de sa base.
        jpeg_imprimable(&photos.join("photo-00-edited.jpg"), 60);

        let report = build_album(&photos, &out, BuildOptions::default())
            .expect("un Takeout dézippé est un dossier ordinaire qui compose");
        assert_eq!(report.chapters, 3, "trois jours font trois chapitres");
        let srcs: std::collections::HashSet<String> = report
            .album
            .spreads
            .iter()
            .flat_map(|s| s.slots.iter().map(|sl| sl.src.clone()))
            .collect();
        assert_eq!(
            srcs.len(),
            30,
            "les trente photographies sont dans le livre"
        );
        assert!(
            srcs.contains("photo-00-edited.jpg"),
            "la version éditée gagne"
        );
        assert!(
            !srcs.contains("photo-00.jpg"),
            "l'originale est sortie du livre"
        );

        let curation: Vec<model::Discard> =
            serde_json::from_str(&fs::read_to_string(out.join("curation.json")).unwrap()).unwrap();
        let originale = curation
            .iter()
            .find(|d| d.src == "photo-00.jpg")
            .expect("l'originale écartée est dans curation.json, pas perdue en silence");
        assert_eq!(originale.reason, "originale_editee");
        assert_eq!(originale.kept.as_deref(), Some("photo-00-edited.jpg"));
        assert!(
            curation.iter().all(|d| d.reason != "parasite"),
            "les dates réparées ne laissent aucun parasite"
        );
    }

    /// Trois jours de photos imprimables, puis un quatrième fait seulement de
    /// photos de 960 px, trop justes pour une page : les montages les prennent
    /// toutes, à 250 ppi, et le bilan n'a rien à signaler. Le cas où rien ne
    /// les prend se teste au Composer
    /// (`un_chapitre_de_photos_trop_petites_ne_produit_rien_et_les_compte`).
    #[test]
    fn un_chapitre_de_petites_photos_tient_en_montages() {
        let (photos, out) = dossier_test("chapitre-vide");
        let sidecar = |nom: &str, i: u64| {
            let ts = 1_600_000_000 + (i / 10) * 2 * 86_400 + (i % 10) * 3_600;
            fs::write(
                photos.join(format!("{nom}.json")),
                format!(r#"{{"photoTakenTime":{{"timestamp":"{ts}"}}}}"#),
            )
            .unwrap();
        };
        for i in 0..30u32 {
            let nom = format!("photo-{i:02}.jpg");
            jpeg_imprimable(&photos.join(&nom), i);
            sidecar(&nom, u64::from(i));
        }
        for i in 30..36u32 {
            let nom = format!("petite-{i:02}.jpg");
            jpeg_de(&photos.join(&nom), i, 960);
            sidecar(&nom, u64::from(i));
        }

        let report = build_album(&photos, &out, BuildOptions::default()).unwrap();
        let posees: Vec<String> = report
            .album
            .spreads
            .iter()
            .flat_map(|s| s.slots.iter().map(|sl| sl.src.clone()))
            .collect();
        assert_eq!(
            posees.iter().filter(|s| s.starts_with("petite-")).count(),
            4,
            "{posees:?}"
        );
        // Une photo de 960 px ne tient que dans les petites cases, donc à
        // quatre au moins : les deux dernières vont à la réserve.
        let reserve = fs::read_to_string(out.join("curation.json")).unwrap();
        for i in 30..36u32 {
            let nom = format!("petite-{i:02}.jpg");
            assert!(posees.contains(&nom) != reserve.contains(&nom), "{nom}");
        }
        assert!(report.chapitres_vides.is_empty());
        assert_eq!(
            report.album.colophon.as_ref().unwrap().photos_retenues,
            posees.len()
        );
        assert_eq!(report.photos_kept, posees.len());
    }

    /// Le même dossier sans ses sidecars : aucune date fiable, donc aucune
    /// empreinte majoritaire, donc **le filtre parasite ne s'arme pas** et
    /// les trente photographies font un livre d'un seul chapitre, dans
    /// l'ordre des dates de fichier. C'était, jusqu'ici, un refus total sous
    /// le mot « parasite » — le dossier de tirages scannés d'une famille
    /// tombait exactement là. Le mordant de l'arbitrage 3 tient toujours :
    /// si la date de sidecar cessait d'être fiable, le test au-dessus
    /// perdrait ses trois chapitres.
    #[test]
    fn le_meme_takeout_sans_sidecars_compose_quand_meme() {
        let (photos, out) = dossier_test("takeout-nu");
        for i in 0..30 {
            jpeg_imprimable(&photos.join(format!("photo-{i:02}.jpg")), i);
        }
        let report = build_album(&photos, &out, BuildOptions::default())
            .expect("sans aucune empreinte, le filtre se coupe et le dossier compose");
        assert_eq!(report.chapters, 1, "sans date fiable, un seul chapitre");
        let srcs: std::collections::HashSet<String> = report
            .album
            .spreads
            .iter()
            .flat_map(|s| s.slots.iter().map(|sl| sl.src.clone()))
            .collect();
        assert_eq!(
            srcs.len(),
            30,
            "les trente photographies sont dans le livre"
        );
        let curation: Vec<model::Discard> =
            serde_json::from_str(&fs::read_to_string(out.join("curation.json")).unwrap()).unwrap();
        assert!(
            curation.iter().all(|d| d.reason != "parasite"),
            "rien n'est écarté pour une empreinte que personne n'a"
        );
    }

    /// `mariage-edited.jpg` existe dans les vrais dossiers de gens qui
    /// n'ont jamais vu un Takeout : sans sidecar sur la base, la règle ne
    /// s'arme pas et les deux photos restent des photos comme les autres.
    #[test]
    fn edited_hors_takeout_reste_une_photo_comme_une_autre() {
        let (photos, out) = dossier_test("edited-ordinaire");
        jpeg_imprimable(&photos.join("mariage.jpg"), 0);
        jpeg_imprimable(&photos.join("mariage-edited.jpg"), 1);
        jpeg_imprimable(&photos.join("autre.jpg"), 2);
        let report = build_album(&photos, &out, BuildOptions::default())
            .expect("trois photos font un album");
        let slots: usize = report.album.spreads.iter().map(|s| s.slots.len()).sum();
        assert_eq!(
            slots, 3,
            "aucune photo n'est écartée dans un dossier ordinaire"
        );
        let curation: Vec<model::Discard> =
            serde_json::from_str(&fs::read_to_string(out.join("curation.json")).unwrap()).unwrap();
        assert!(
            curation.iter().all(|d| d.reason != "originale_editee"),
            "la règle -edited ne s'arme jamais hors d'un Takeout"
        );
    }

    /// Every save keeps one step back: album.json.bak carries the previous
    /// version, the atomic rename still rules the file itself, and the very
    /// first write leaves no .bak because there is nothing to keep.
    #[test]
    fn each_save_keeps_the_previous_version_as_bak() {
        let dir = std::env::temp_dir().join(format!("booklibre-bak-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let mut album = crate::model::Album::new(
            "v1",
            Path::new("/photos"),
            crate::model::Size { w: 210.0, h: 210.0 },
        );
        write_album_json(&dir, &album).unwrap();
        assert!(
            !dir.join("album.json.bak").exists(),
            "premier enregistrement, rien à garder"
        );

        album.title = "v2".into();
        write_album_json(&dir, &album).unwrap();
        let bak: crate::model::Album =
            serde_json::from_str(&fs::read_to_string(dir.join("album.json.bak")).unwrap()).unwrap();
        let cur: crate::model::Album =
            serde_json::from_str(&fs::read_to_string(dir.join("album.json")).unwrap()).unwrap();
        assert_eq!(bak.title, "v1");
        assert_eq!(cur.title, "v2");

        let _ = fs::remove_dir_all(&dir);
    }

    /// The promise of 5.3, held on the eight reference RAW files (CC0,
    /// raw.pixls.us, `~/Pictures/booklibre-testsets/raw`, out of the
    /// repository): a RAW folder composes — scan, metadata, thumbnails,
    /// analysis, curation, layout, preview PDF — without one full decode.
    /// Every date must come from the file, never from mtime, the four
    /// containers the exif crate refuses included.
    /// `cargo test -p booklibre-core --release banc_raw_compose -- --ignored --nocapture`
    #[cfg(target_os = "macos")]
    #[test]
    #[ignore]
    fn banc_raw_compose_sans_decodage_plein() {
        let dir = std::path::PathBuf::from(std::env::var("HOME").unwrap())
            .join("Pictures/booklibre-testsets/raw");
        assert!(dir.is_dir(), "{} absent", dir.display());
        let out = std::env::temp_dir().join(format!("booklibre-banc-raw-{}", std::process::id()));
        let _ = fs::remove_dir_all(&out);
        let avant = crate::heic::decodages_pleins();
        let t = std::time::Instant::now();
        let rapport = build_album(
            &dir,
            &out,
            BuildOptions {
                spreads: 4,
                ..Default::default()
            },
        )
        .expect("le dossier RAW compose");
        println!(
            "composé en {} ms : {} photos scannées, {} gardées, {} planches",
            t.elapsed().as_millis(),
            rapport.photos_scanned,
            rapport.photos_kept,
            rapport.album.spreads.len()
        );
        assert_eq!(
            crate::heic::decodages_pleins(),
            avant,
            "la composition a demandé un dématriçage"
        );
        assert_eq!(rapport.photos_scanned, 8);
        for p in fs::read_dir(&dir)
            .unwrap()
            .filter_map(Result::ok)
            .map(|e| e.path())
        {
            if crate::heic::is_raw(&p) {
                let m = meta::read(&p);
                assert!(m.taken_reliable, "date au mtime pour {}", p.display());
                assert!(m.model.is_some(), "modèle absent pour {}", p.display());
            }
        }
        let _ = fs::remove_dir_all(&out);
    }
    /// Le projet annonce `album.json` réparable à la main, donc il invite
    /// exactement le geste qu'il punissait : copier l'album avant une
    /// édition risquée. `album.sauvegarde.json` mourait au ⌘S suivant, le
    /// prédicat étant purement syntaxique.
    #[test]
    fn un_enregistrement_ne_supprime_que_ses_propres_propositions() {
        let d = &std::env::temp_dir().join(format!("booklibre-oubli-{}", std::process::id()));
        let _ = fs::remove_dir_all(d);
        fs::create_dir_all(d).unwrap();
        let poser = |nom: &str| fs::write(d.join(nom), b"{}").unwrap();
        // Ce que le composeur écrit.
        for id in IDS_PROPOSITIONS {
            poser(&format!("album.{id}.json"));
            poser(&format!("curation.{id}.json"));
        }
        // Ce qui n'est pas à lui.
        for nom in [
            "album.json",
            "curation.json",
            "album.origin.json",
            "album.sauvegarde.json",
            OUVERTURE,
            "curation.mienne.json",
            "album.avant-la-bascule.json",
        ] {
            poser(nom);
        }

        let n = oublier_variantes(d);

        assert_eq!(n, 2 * IDS_PROPOSITIONS.len(), "les propositions partent");
        for id in IDS_PROPOSITIONS {
            assert!(
                !d.join(format!("album.{id}.json")).exists(),
                "album.{id}.json"
            );
            assert!(
                !d.join(format!("curation.{id}.json")).exists(),
                "curation.{id}.json"
            );
        }
        for nom in [
            "album.json",
            "curation.json",
            "album.origin.json",
            "album.sauvegarde.json",
            OUVERTURE,
            "curation.mienne.json",
            "album.avant-la-bascule.json",
        ] {
            assert!(d.join(nom).exists(), "{nom} a été supprimé");
        }
        let _ = fs::remove_dir_all(d);
    }

    /// La liste et le composeur doivent dire la même chose : un identifiant
    /// ajouté d'un côté laisserait un fichier orphelin de l'autre.
    #[test]
    fn les_identifiants_des_propositions_sont_ceux_que_le_composeur_ecrit() {
        assert!(
            IDS_PROPOSITIONS.contains(&"demandee"),
            "celle qu'on a demandée"
        );
        for densite in layout::Densite::offertes() {
            for spec in variantes_offertes(*densite, 40) {
                assert!(
                    IDS_PROPOSITIONS.contains(&spec.id.as_str()),
                    "« {} » est écrit par le composeur et absent de la liste",
                    spec.id
                );
            }
        }
    }

    /// Un dossier qui n'existe pas ne coûte ni erreur ni panique : l'oubli
    /// tourne à chaque enregistrement.
    #[test]
    fn oublier_dans_un_dossier_absent_ne_compte_rien() {
        assert_eq!(
            oublier_variantes(&std::env::temp_dir().join("booklibre-nulle-part")),
            0
        );
    }
    /// La copie d'ouverture est celle de la séance qui commence : une
    /// ouverture suivante l'écrase, octet pour octet.
    #[test]
    fn la_copie_d_ouverture_suit_la_derniere_ouverture() {
        let d = &std::env::temp_dir().join(format!("booklibre-ouverture-{}", std::process::id()));
        let _ = fs::remove_dir_all(d);
        fs::create_dir_all(d).unwrap();
        fs::write(d.join("album.json"), b"un").unwrap();
        poser_ouverture(d).unwrap();
        fs::write(d.join("album.json"), b"deux").unwrap();
        poser_ouverture(d).unwrap();
        assert_eq!(fs::read(d.join(OUVERTURE)).unwrap(), b"deux");
        assert!(poser_ouverture(&d.join("absent")).is_err());
        let _ = fs::remove_dir_all(d);
    }

    fn police_d_objet(fichier: &str) -> model::Police {
        model::Police {
            fichier: fichier.into(),
            postscript: "X".into(),
            nom: "X".into(),
        }
    }

    /// L'élagage à la sauvegarde : un fichier d'objet que plus rien ne nomme
    /// part, celui qu'un objet d'une autre planche nomme reste, et ni la
    /// police du livre ni un fichier hors grammaire ne sont jamais touchés.
    #[test]
    fn la_sauvegarde_elague_les_polices_d_objet_orphelines() {
        let dir = std::env::temp_dir().join(format!("booklibre-elagage-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        for f in [
            "objet-Garde-Bold.ttf",
            "objet-Orpheline.otf",
            crate::font::POLICE_TTF,
            "objet-Orpheline.otf.tmp",
            "notes.txt",
            OUVERTURE,
        ] {
            fs::write(dir.join(f), b"x").unwrap();
        }
        let mut album = model::Album::new("t", Path::new("/p"), model::Size { w: 210.0, h: 210.0 });
        let planche = |objets: Vec<model::Objet>| model::Spread {
            template: "texte".into(),
            slots: Vec::new(),
            caption: None,
            text: None,
            edited: false,
            locked: false,
            fond_gauche: None,
            fond_droite: None,
            objets,
        };
        let bloc = model::Objet {
            x: 10.0,
            y: 10.0,
            w: 40.0,
            h: 20.0,
            angle: 0.0,
            contenu: model::Contenu::Texte {
                texte: "Calvi".into(),
                taille_pt: 10.0,
                interligne_mm: None,
                alignement: model::Alignement::Gauche,
                chapitre: false,
            },
            couleur: None,
            police: Some(police_d_objet("objet-Garde-Bold.ttf")),
        };
        album.spreads = vec![planche(Vec::new()), planche(vec![bloc])];

        assert_eq!(elaguer_polices_objet(&dir, &album), 1);
        assert!(
            !dir.join("objet-Orpheline.otf").exists(),
            "l'orpheline part"
        );
        for reste in [
            "objet-Garde-Bold.ttf",
            crate::font::POLICE_TTF,
            "objet-Orpheline.otf.tmp",
            "notes.txt",
            OUVERTURE,
        ] {
            assert!(dir.join(reste).exists(), "{reste} reste");
        }
        // La quatrième nomme la sienne : elle reste, même sans aucun bloc.
        fs::write(dir.join("objet-Quatrieme.ttf"), b"x").unwrap();
        album.cover = Some(model::Cover {
            back_police: Some(police_d_objet("objet-Quatrieme.ttf")),
            ..Default::default()
        });
        album.spreads.clear();
        assert_eq!(
            elaguer_polices_objet(&dir, &album),
            1,
            "plus personne ne la nomme"
        );
        assert!(
            dir.join("objet-Quatrieme.ttf").exists(),
            "celle de la quatrième reste"
        );
        assert!(
            dir.join(crate::font::POLICE_TTF).exists(),
            "le livre n'est jamais touché"
        );
        // Le titre et le sous-titre de la première de même.
        for nom in ["objet-CouvTitre.ttf", "objet-CouvSousTitre.ttf"] {
            fs::write(dir.join(nom), b"x").unwrap();
        }
        let quatrieme = album.cover.clone();
        album.cover = Some(model::Cover {
            title_police: Some(police_d_objet("objet-CouvTitre.ttf")),
            subtitle_police: Some(police_d_objet("objet-CouvSousTitre.ttf")),
            ..quatrieme.clone().unwrap()
        });
        assert_eq!(elaguer_polices_objet(&dir, &album), 0, "les trois restent");
        album.cover = quatrieme;
        assert_eq!(elaguer_polices_objet(&dir, &album), 2, "les deux partent");
        // Et la face des titres (T-s1), de la même grammaire : celui qui la
        // nomme la garde, quand plus personne d'autre ne nomme rien.
        fs::write(dir.join("objet-Titres.ttf"), b"x").unwrap();
        album.cover = None;
        album.police_titres = Some(police_d_objet("objet-Titres.ttf"));
        assert_eq!(
            elaguer_polices_objet(&dir, &album),
            1,
            "seule celle de la quatrième part"
        );
        assert!(
            dir.join("objet-Titres.ttf").exists(),
            "celle des titres reste"
        );
        // Et celle des légendes.
        album.police_legendes = album.police_titres.take();
        assert_eq!(elaguer_polices_objet(&dir, &album), 0);
        album.police_legendes = None;
        assert_eq!(elaguer_polices_objet(&dir, &album), 1);
        assert!(!dir.join("objet-Titres.ttf").exists());
        assert_eq!(elaguer_polices_objet(&dir.join("absent"), &album), 0);
        let _ = fs::remove_dir_all(&dir);
    }

    /// Poser deux fois la même face n'écrit qu'un fichier ; une autre face
    /// dont le nom se réduit au même fichier est refusée, pas écrite par-dessus.
    #[test]
    fn une_police_d_objet_se_pose_une_fois_et_ne_s_ecrase_pas() {
        let dir = std::env::temp_dir().join(format!("booklibre-pose-objet-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("systeme")).unwrap();
        fs::write(dir.join("systeme/source.ttf"), crate::font::FONT_DATA).unwrap();
        let installee = crate::font::installed_in(&[dir.join("systeme")]).remove(0);

        let p = poser_police_objet(&dir, &installee).expect("la face se pose");
        assert_eq!(p.fichier, "objet-SourceSans3-Regular.ttf");
        assert_eq!(p.postscript, crate::font::FONT_NAME);
        let avant = fs::metadata(dir.join(&p.fichier))
            .unwrap()
            .modified()
            .unwrap();
        let encore = poser_police_objet(&dir, &installee).expect("reposée");
        assert_eq!(encore, p);
        assert_eq!(
            fs::metadata(dir.join(&p.fichier))
                .unwrap()
                .modified()
                .unwrap(),
            avant
        );

        // Une autre face dont le nom se réduit au même fichier : la même
        // Source Sans, rebaptisée `SourceSans3_Regular` dans sa table `name`.
        let mut jumelle = crate::font::FONT_DATA.to_vec();
        let remplacer = |d: &mut Vec<u8>, de: &[u8], vers: &[u8]| {
            let mut i = 0;
            while i + de.len() <= d.len() {
                if &d[i..i + de.len()] == de {
                    d[i..i + de.len()].copy_from_slice(vers);
                }
                i += 1;
            }
        };
        let utf16 = |t: &str| {
            t.encode_utf16()
                .flat_map(u16::to_be_bytes)
                .collect::<Vec<u8>>()
        };
        remplacer(&mut jumelle, b"SourceSans3-Regular", b"SourceSans3_Regular");
        remplacer(
            &mut jumelle,
            &utf16("SourceSans3-Regular"),
            &utf16("SourceSans3_Regular"),
        );
        fs::create_dir_all(dir.join("autre")).unwrap();
        fs::write(dir.join("autre/jumelle.ttf"), &jumelle).unwrap();
        let jumelle = crate::font::installed_in(&[dir.join("autre")]).remove(0);
        assert_eq!(jumelle.face.postscript, "SourceSans3_Regular");
        let refus = poser_police_objet(&dir, &jumelle).expect_err("même fichier, autre face");
        assert!(refus.to_string().contains("porte déjà"), "{refus}");
        let reste = fs::read(dir.join(&p.fichier)).unwrap();
        assert_eq!(
            crate::font::Face::parse(&reste, 0).unwrap().postscript,
            crate::font::FONT_NAME
        );

        // Un fichier illisible sous ce nom ne protège rien : on le réécrit.
        fs::write(dir.join(&p.fichier), b"pas une police").unwrap();
        assert!(poser_police_objet(&dir, &installee).is_ok());
        let _ = fs::remove_dir_all(&dir);
    }

    /// La langue des options est celle des mots que la composition écrit
    /// dans le livre : un album composé en anglais a un colophon anglais, et
    /// le défaut reste le français (la CLI, les albums d'avant).
    #[test]
    fn la_composition_ecrit_dans_la_langue_demandee() {
        let (photos, out) = dossier_test("langue");
        for i in 0..3 {
            jpeg_imprimable(&photos.join(format!("photo-{i}.jpg")), i);
        }
        let colophon_de = |album: &model::Album| {
            album
                .spreads
                .iter()
                .find(|s| s.template == crate::colophon::TEMPLATE)
                .and_then(|s| s.text.clone())
                .expect("une page de colophon")
        };
        let en = BuildOptions {
            langue: Langue::En,
            ..options_datees()
        };
        let album = build_album(&photos, &out, en).unwrap().album;
        let t = colophon_de(&album);
        assert!(
            t.contains("Composed on 14 November 2023 with Booklibre"),
            "{t}"
        );
        assert!(t.contains("photographs kept out of"), "{t}");

        let album = build_album(&photos, &out, options_datees()).unwrap().album;
        let t = colophon_de(&album);
        assert!(
            t.contains("Composé le 14 novembre 2023 avec Booklibre"),
            "{t}"
        );
    }

    /// Le réglage « sous les photos » demandé à la création entre dans
    /// l'album et ses mots sur les cases : la photo qui sait sa date et son
    /// lieu les porte, les autres rien (1.2-b). Sans lui, aucun des deux
    /// champs ne s'écrit.
    #[test]
    fn la_composition_pose_les_mentions_demandees() {
        let (photos, out) = dossier_test("mentions");
        for i in 0..3 {
            jpeg_imprimable(&photos.join(format!("photo-{i}.jpg")), i);
        }
        std::fs::write(
            photos.join("photo-0.jpg.json"),
            r#"{"title":"x","photoTakenTime":{"timestamp":"1589112000"},"geoData":{"latitude":42.567,"longitude":8.757,"altitude":0.0}}"#,
        )
        .unwrap();
        let reglage = model::Legendes {
            contenu: model::Mention::DateLieu,
            date: model::FormatDate::Jour,
            langue: Langue::Fr,
            meteo: false,
        };
        let opts = BuildOptions {
            legendes: Some(reglage),
            ..options_datees()
        };
        let album = build_album(&photos, &out, opts).unwrap().album;
        assert_eq!(album.legendes, Some(reglage));
        let mentions: Vec<(String, Option<String>)> = album
            .spreads
            .iter()
            .flat_map(|s| &s.slots)
            .map(|s| (s.src.clone(), s.mention.clone()))
            .collect();
        assert!(
            mentions.contains(&("photo-0.jpg".into(), Some("Calvi, 10 mai 2020".into()))),
            "{mentions:?}"
        );
        assert!(mentions
            .iter()
            .filter(|(s, _)| s != "photo-0.jpg")
            .all(|(_, m)| m.is_none()));
        let ecrit = std::fs::read_to_string(out.join("album.json")).unwrap();
        assert!(ecrit.contains("Calvi, 10 mai 2020"), "le fichier les porte");

        // Une recomposition garde le réglage et repose les mots.
        let repris = crate::recomposition::recomposer(
            &out,
            crate::recomposition::Recomposition {
                aujourdhui: options_datees().aujourdhui,
                ..Default::default()
            },
        )
        .unwrap()
        .album;
        assert_eq!(repris.legendes, Some(reglage));
        assert!(repris
            .spreads
            .iter()
            .flat_map(|s| &s.slots)
            .any(|s| s.mention.as_deref() == Some("Calvi, 10 mai 2020")));

        let sans = build_album(&photos, &out, options_datees()).unwrap().album;
        let ecrit = serde_json::to_string(&sans).unwrap();
        assert!(
            !ecrit.contains("\"mention\"") && !ecrit.contains("\"legendes\""),
            "{ecrit}"
        );
    }

    /// The command line is called `booklibre` since R-s1: a message that
    /// naming the old one sends the user to a command that no longer exists.
    #[test]
    fn les_messages_nomment_la_commande_booklibre() {
        let ancienne = concat!("commande ", "colophon");
        for (nom, source) in [
            ("build.rs", include_str!("build.rs")),
            (
                "lib.rs",
                include_str!("../../booklibre-app/src-tauri/src/lib.rs"),
            ),
            (
                "bridge.ts",
                include_str!("../../booklibre-app/src/bridge.ts"),
            ),
        ] {
            assert!(!source.contains(ancienne), "{nom} nomme encore {ancienne}");
        }
    }
}
