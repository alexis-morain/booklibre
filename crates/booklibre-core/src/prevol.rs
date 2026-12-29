//! Preflight. The gate between a composed album and a print order.
//!
//! Every check is read against a [`PrinterProfile`], never against a constant:
//! the same album passes at one supplier and fails at the next, and that is
//! the point. A blocking defect stops the export: a print run costs real
//! money and a reprint costs it twice.
//!
//! Every message names **the spread and the cause**, in words, and says what
//! to do about it. A preflight that answers `ERR_RES_LOW` sends the user to a
//! forum instead of to the crop editor.

use crate::export::{Artefact, Manifeste, LIVRAISON_COUVERTURE, LIVRAISON_INTERIEUR};
use crate::model::Album;
use crate::printer::{Certitude, Dos, Espace, Fichiers, PdfX, PrinterProfile, GRAMMAGE_DEFAUT};
use crate::{cover, heic, imposition, meta, pdf, print, scene};
use anyhow::Result;
use rayon::prelude::*;
use serde::Serialize;
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

/// One thing wrong with the file, named the way a human would name it.
#[derive(Debug, Serialize)]
pub struct Defaut {
    /// Rule that fired, for grouping. The human reads `cause`, not this.
    pub regle: &'static str,
    /// A blocking defect stops the export. A warning is worth knowing.
    pub bloquant: bool,
    /// 1-based, as the ruler shows it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub planche: Option<usize>,
    #[serde(rename = "case", skip_serializing_if = "Option::is_none")]
    pub case_idx: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub src: Option<String>,
    pub cause: String,
    /// The gesture that fixes it, in the editor.
    pub remede: String,
    /// La même chose en codes, pour qui écrit dans une autre langue.
    pub phrase: Phrase,
}

/// Ce que disent `cause` et `remede`, en codes et en valeurs.
///
/// Le français du moteur reste la phrase de référence, celle que lisent la
/// ligne de commande et les tests ; l'application en écrit l'anglais depuis
/// ces codes (`moteur.ts`), sans jamais relire une phrase française pour en
/// tirer un nombre. Les valeurs sont **déjà formatées**, à la précision de la
/// phrase française : un nombre arrondi deux fois, une fois par langue, finit
/// par ne pas dire la même chose dans les deux.
#[derive(Debug, Serialize)]
pub struct Phrase {
    pub cause: &'static str,
    pub remede: &'static str,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub valeurs: BTreeMap<&'static str, String>,
}

/// Chaque code de phrase, et les valeurs qu'il lit. La table est la seule
/// liste : [`phrase`] refuse en test un code qu'elle ne porte pas ou une
/// valeur qu'elle n'annonce pas, et `codes::codes_json` la donne à l'app, dont
/// un test exige une phrase anglaise par code et aucun trou sans valeur.
pub const PHRASES: &[(&str, &[&str])] = &[
    ("format_sans_produit", &["imprimeur", "w_mm", "h_mm"]),
    ("format_sans_produit.choisir", &[]),
    ("pagination.multiple", &["pages", "imprimeur", "pas"]),
    ("pagination.bornes", &["pages", "imprimeur", "min", "max"]),
    ("pagination.decocher_colophon", &[]),
    ("pagination.decocher_garde", &[]),
    ("pagination.ajouter", &["planches_min"]),
    ("pagination.ajuster", &["planches_min", "planches_max"]),
    ("imposition.objet", &["imprimeur"]),
    ("imposition.objets", &["imprimeur", "objets"]),
    ("imposition.garde", &[]),
    ("fond_perdu", &["album_mm", "imprimeur", "requis_mm"]),
    ("fond_perdu.recomposer", &[]),
    ("espace", &["imprimeur", "intent"]),
    ("espace.choisir", &[]),
    ("conformite", &["imprimeur"]),
    ("conformite.choisir", &[]),
    ("resolution", &["src", "ppi", "imprimeur", "min_ppi"]),
    ("resolution.case", &[]),
    ("zone_sure", &["marge_mm", "imprimeur", "sure_mm"]),
    ("zone_sure.retirer", &[]),
    ("zone_sure.gabarit", &[]),
    ("legende_coupee", &["depasse_mm"]),
    ("legende_coupee.gabarit", &[]),
    ("legende_reduite", &["corps_pt", "nominal_pt"]),
    ("legende_reduite.raccourcir", &[]),
    ("legende_peu_contrastee", &["n", "ratio"]),
    ("legende_peu_contrastee.fond", &[]),
    ("objet_coupe", &["n", "depasse_mm"]),
    ("objet_coupe.deplacer", &[]),
    ("objet_coupe.raccourcir", &[]),
    ("objet_pli", &["n"]),
    ("objet_pli.glisser", &[]),
    ("carte_vide", &["n"]),
    ("carte_vide.supprimer", &[]),
    ("carte_vide.photos", &["n"]),
    ("carte_vide.un_lieu", &["n"]),
    ("carte_vide.masques", &["n"]),
    ("carte_vide.remettre", &[]),
    ("carte_vide.situer", &[]),
    ("carte_fond", &["n"]),
    ("carte_fond.telecharger", &[]),
    ("carte_fond.sans", &["n"]),
    ("carte_fond.resserrer", &[]),
    ("case_carnet", &["n", "sort_mm"]),
    ("case_carnet.rentrer", &[]),
    ("case_carnet.vide", &["n", "bord_mm"]),
    ("case_carnet.reduire", &[]),
    ("contour_inconnu", &["n", "nom"]),
    ("contour_inconnu.objet", &["n", "nom"]),
    ("contour_inconnu.choisir", &[]),
    ("sticker_inconnu", &["n", "pack", "id"]),
    ("sticker_inconnu.supprimer", &[]),
    (
        "couverture_resolution",
        &["src", "ppi", "w_mm", "h_mm", "imprimeur", "min_ppi"],
    ),
    ("couverture_resolution.choisir", &[]),
    ("couverture_vide.titre", &[]),
    ("couverture_vide.dossier", &[]),
    ("couverture_vide.choisir", &[]),
    ("police_desaccord", &["annoncee", "trouvee"]),
    ("police_desaccord.rechoisir", &[]),
    ("quatrieme_deborde", &["n"]),
    ("quatrieme_deborde.raccourcir", &[]),
    ("quatrieme_zone_sure", &["imprimeur", "sure_mm"]),
    ("quatrieme_zone_sure.reduire", &[]),
    ("quatrieme_codes", &["imprimeur"]),
    ("quatrieme_codes.raccourcir", &[]),
    ("quatrieme_codes_photo", &["imprimeur"]),
    ("quatrieme_codes_photo.degager", &[]),
    (
        "quatrieme_resolution",
        &["src", "ppi", "imprimeur", "min_ppi"],
    ),
    ("quatrieme_resolution.choisir", &[]),
    ("dos_nu", &["dos_mm", "min_mm"]),
    ("dos_nu.ajouter", &[]),
    ("dos", &["dos_mm", "imprimeur"]),
    ("dos.confirmer", &[]),
    ("fichier.illisible", &["fichier", "pourquoi"]),
    ("fichier.page", &["fichier", "n", "imprimeur", "attendues"]),
    ("fichier.pages", &["fichier", "n", "imprimeur", "attendues"]),
    (
        "fichier.taille",
        &[
            "fichier",
            "page",
            "w_mm",
            "h_mm",
            "imprimeur",
            "attendu_w_mm",
            "attendu_h_mm",
        ],
    ),
    (
        "fichier_profil",
        &["fichier", "rendu", "profil", "imprimeur"],
    ),
    (
        "fichier_profil.inconnu",
        &["fichier", "profil", "imprimeur"],
    ),
    ("fichier_perime.album", &["fichier", "avant", "maintenant"]),
    ("fichier_perime.octets", &["fichier", "octets", "rendu"]),
    ("fichier.refaire", &["commande", "profil"]),
];

/// Chaque règle du prévol, sous le nom que porte `Defaut::regle`. La liste
/// est fermée : `check` refuse en debug un défaut d'une règle qu'elle ne porte
/// pas, et `codes::codes_json` la donne à l'app, dont un test exige une
/// destination à l'écran par règle (`envoi.ts::DESTINATIONS`).
pub const REGLES: &[&str] = &[
    "case_carnet",
    "conformite",
    "contour_inconnu",
    "carte_fond",
    "carte_vide",
    "couverture_resolution",
    "couverture_vide",
    "dos",
    "dos_nu",
    "espace",
    "fichier_couverture",
    "fichier_interieur",
    "fichier_perime",
    "fichier_profil",
    "fond_perdu",
    "format_sans_produit",
    "imposition",
    "legende_coupee",
    "legende_peu_contrastee",
    "legende_reduite",
    "objet_coupe",
    "objet_pli",
    "pagination",
    "police_desaccord",
    "quatrieme_codes",
    "quatrieme_codes_photo",
    "quatrieme_deborde",
    "quatrieme_resolution",
    "quatrieme_zone_sure",
    "resolution",
    "sticker_inconnu",
    "zone_sure",
];

/// Les règles que l'imprimeur ne refuse pas et que l'auteur tranche (1.1-c) :
/// une photo sous le plancher imprime, moins nette. Elles avertissent au lieu
/// de bloquer, et leurs pages entrent dans [`PrevolReport::acquittement`].
/// `codes::codes_json` donne la liste à l'app, qui les range à part.
pub const A_VOUS_DE_VOIR: &[&str] = &["couverture_resolution", "resolution"];

/// Lequel des deux fichiers de la livraison porte une page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum QuelFichier {
    Interieur,
    Couverture,
}

/// Une page sous le plancher, telle que l'auteur l'acquitte : la page du
/// livre (planche k : gauche 2k − 2, droite 2k − 1 ; la couverture : 1) et le
/// ppi le plus bas qu'on y trouve. Des entiers, jamais un nom de photo : c'est
/// ce qui voyage au relais avec une commande.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct PageSousSeuil {
    pub fichier: QuelFichier,
    pub page: u32,
    pub ppi: u32,
}

/// Une entrée par page, le ppi le plus bas, arrondi vers le bas et tenu dans
/// `[1, plancher − 1]`, triées. La page 0 — la moitié gauche de la première
/// planche, que personne n'imprime — n'a rien à acquitter.
fn pages_sous_seuil(mesures: Vec<(QuelFichier, u32, f64)>, min_ppi: f64) -> Vec<PageSousSeuil> {
    let plafond = (min_ppi.ceil() as u32).saturating_sub(1).max(1);
    let mut par_page: BTreeMap<(QuelFichier, u32), u32> = BTreeMap::new();
    for (fichier, page, ppi) in mesures {
        if page == 0 {
            continue;
        }
        let ppi = (ppi.floor().max(0.0) as u32).clamp(1, plafond);
        par_page
            .entry((fichier, page))
            .and_modify(|p| *p = (*p).min(ppi))
            .or_insert(ppi);
    }
    par_page
        .into_iter()
        .map(|((fichier, page), ppi)| PageSousSeuil { fichier, page, ppi })
        .collect()
}

/// Les deux notes du rapport. Des textes fixes : l'app les écrit en anglais
/// en les reconnaissant mot pour mot, et `codes::codes_json` les lui donne
/// pour qu'un mot changé ici rougisse là-bas.
pub const NOTE_PDF_X4: &str = "conformité PDF/X-4 déclarée : polices incorporées, OutputIntent \
     sRGB avec profil ICC, XMP et TrimBox vérifiés à chaque export. Le contrôle indépendant \
     disponible est PDF/A-2b (veraPDF), qui couvre le même socle ; le verdict PDF/X-4 lui-même \
     revient au prévol de l'imprimeur.";
pub const NOTE_PHOTOS_INTROUVABLES: &str =
    "dossier de photos introuvable : la résolution effective n'a pas pu être vérifiée";

/// Une phrase, ses valeurs vérifiées contre [`PHRASES`] en test : une valeur
/// oubliée laisserait un trou dans l'anglais, une valeur de trop n'irait nulle
/// part.
fn phrase(
    cause: &'static str,
    remede: &'static str,
    valeurs: Vec<(&'static str, String)>,
) -> Phrase {
    let valeurs: BTreeMap<&'static str, String> = valeurs.into_iter().collect();
    if cfg!(debug_assertions) {
        let mut attendues: Vec<&str> = [cause, remede]
            .iter()
            .flat_map(|code| {
                PHRASES
                    .iter()
                    .find(|(c, _)| c == code)
                    .unwrap_or_else(|| panic!("code de phrase inconnu : {code}"))
                    .1
                    .iter()
                    .copied()
            })
            .collect();
        attendues.sort_unstable();
        attendues.dedup();
        let portees: Vec<&str> = valeurs.keys().copied().collect();
        assert_eq!(portees, attendues, "valeurs de {cause} / {remede}");
    }
    Phrase {
        cause,
        remede,
        valeurs,
    }
}

/// The sheet handed to whoever receives the PDF. Everything a printer asks
/// on the phone, written down once.
#[derive(Debug, Serialize)]
pub struct Fiche {
    pub imprimeur: &'static str,
    pub format_page_mm: [f64; 2],
    pub planches: usize,
    pub pages_interieur: usize,
    /// Pages in the delivered PDF: the interior, plus the two cover leaves
    /// when the supplier binds a single file. This is the number that gets
    /// declared at the order, and Prodigi holds an order whose declared count
    /// disagrees with the file it received.
    pub pages_fichier: usize,
    pub fond_perdu_mm: crate::printer::Bleed,
    pub zone_sure_mm: f64,
    /// The flat cover sheet, in millimetres, when the supplier expects one
    /// from us. Absent when they bind a single file and build their own.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub feuille_couverture_mm: Option<[f64; 2]>,
    pub espace: Espace,
    pub output_intent: &'static str,
    pub conformite: PdfX,
    pub fichiers: Fichiers,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dos_mm: Option<f64>,
    /// L'hypothèse du calcul du dos, dite avec lui seulement : le papier d'un
    /// livre dont l'imprimeur fait la couverture n'est pas connu.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub grammage_g_m2: Option<f64>,
    pub resolution_cible_dpi: f64,
}

#[derive(Debug, Serialize)]
pub struct PrevolReport {
    pub album: String,
    pub profil: &'static str,
    /// False as soon as one blocking defect stands.
    pub ok: bool,
    pub bloquants: usize,
    pub avertissements: usize,
    pub fiche: Fiche,
    /// What the profile itself is still waiting on, copied through so a
    /// provisional number never travels silently.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub reserves: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
    pub defauts: Vec<Defaut>,
    /// Les pages sous le plancher, celles que l'auteur acquitte pour
    /// commander (1.1-c). Absent quand il n'y en a pas.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub acquittement: Vec<PageSousSeuil>,
}

/// Ce qu'un PDF posé à côté d'`album.json` a rendu quand on l'a ouvert.
///
/// Un fichier qu'on n'a pas écrit dans la seconde se lit sans jamais paniquer :
/// tronqué, chiffré ou dont le `MediaBox` n'est pas un tableau de nombres, il
/// rend [`Lecture::Illisible`] avec sa raison, et c'est la règle qui décide
/// quoi en faire. C'est la leçon de l'analyseur SVG de 6.3 s1, appliquée à
/// quelqu'un qui s'apprête à commander.
#[derive(Debug)]
pub enum Lecture {
    /// Les media box de ses pages, en millimètres, dans l'ordre du fichier.
    Pages(Vec<[f64; 2]>),
    /// Le fichier est là et ne se lit pas. La phrase dit pourquoi.
    Illisible(String),
}

/// Un fichier trouvé à côté d'`album.json` : ce qu'il porte, et ce qu'il pèse.
///
/// Les octets sont là pour le manifeste, qui les a notés au rendu : ils
/// attrapent un fichier remplacé depuis, pour le prix d'un `stat`, là où
/// rehacher 95 Mo à chaque prévol ne se justifierait pas.
#[derive(Debug)]
pub struct Pose {
    pub lecture: Lecture,
    pub octets: u64,
}

/// Ce que l'export a posé à côté de l'album : les deux PDF, et le manifeste
/// qui dit d'où ils sortent.
///
/// `None` veut dire absent, et **absent n'est pas un défaut** : la plupart des
/// albums n'ont jamais été exportés, et le prévol tourne dans l'app à tout
/// moment. La règle ne parle que de ce qu'elle trouve.
#[derive(Debug, Default)]
pub struct FichiersPoses {
    pub interieur: Option<Pose>,
    pub couverture: Option<Pose>,
    /// `export.json`, vide quand il n'y en a pas. Voir [`crate::export`] : une
    /// entrée absente ne dit rien du tout, elle ne rend rien suspect.
    pub manifeste: Manifeste,
}

impl FichiersPoses {
    /// Ouvre ce qui est là, à côté d'`album.json`. La lecture du disque vit
    /// ici et jamais dans [`check`], qui reste une fonction de valeurs.
    ///
    /// Les deux noms sont ceux de la **livraison**. Les aperçus posés dans le
    /// même dossier — `album.pdf` et `album-cover.apercu.pdf` — ne se lisent
    /// pas : un aperçu change de profil au gré de qui regarde, et le juger
    /// refuserait un album pour un fichier que personne n'envoie.
    pub fn lire(dir: &Path) -> Self {
        FichiersPoses {
            interieur: lire_pdf(&dir.join(LIVRAISON_INTERIEUR)),
            couverture: lire_pdf(&dir.join(LIVRAISON_COUVERTURE)),
            manifeste: Manifeste::lire(dir),
        }
    }
}

/// Le fichier s'il existe, sa raison s'il ne se lit pas, rien s'il est absent.
fn lire_pdf(path: &Path) -> Option<Pose> {
    if !path.is_file() {
        return None;
    }
    Some(Pose {
        lecture: match media_boxes_mm(path) {
            Ok(pages) => Lecture::Pages(pages),
            Err(pourquoi) => Lecture::Illisible(pourquoi),
        },
        octets: fs::metadata(path).map(|m| m.len()).unwrap_or(0),
    })
}

/// Les media box du fichier, page par page, en millimètres.
fn media_boxes_mm(path: &Path) -> Result<Vec<[f64; 2]>, String> {
    let doc = lopdf::Document::load(path).map_err(|e| e.to_string())?;
    let pages = doc.get_pages();
    if pages.is_empty() {
        return Err("le fichier ne porte aucune page".into());
    }
    let mut v = Vec::with_capacity(pages.len());
    for (n, id) in pages {
        v.push(
            media_box_mm(&doc, id)
                .ok_or_else(|| format!("page {n} : le MediaBox ne se lit pas"))?,
        );
    }
    Ok(v)
}

/// La media box d'une page, largeur et hauteur en millimètres.
///
/// Le `MediaBox` s'hérite du nœud parent : une page qui ne le porte pas prend
/// celui de l'arbre au-dessus d'elle, et refuser là refuserait un fichier
/// parfaitement légitime. La remontée est bornée, un `/Parent` circulaire
/// n'étant pas un cas qu'on peut exclure d'un fichier qu'on n'a pas écrit.
fn media_box_mm(doc: &lopdf::Document, page: lopdf::ObjectId) -> Option<[f64; 2]> {
    const PT_MM: f64 = 25.4 / 72.0;
    let mut courant = page;
    for _ in 0..32 {
        let dict = doc.get_dictionary(courant).ok()?;
        if let Ok(o) = dict.get(b"MediaBox") {
            let a = doc.dereference(o).ok()?.1.as_array().ok()?;
            if a.len() != 4 {
                return None;
            }
            let n = |i: usize| -> Option<f64> {
                Some(f64::from(doc.dereference(&a[i]).ok()?.1.as_float().ok()?))
            };
            return Some([(n(2)? - n(0)?).abs() * PT_MM, (n(3)? - n(1)?).abs() * PT_MM]);
        }
        courant = dict.get(b"Parent").ok()?.as_reference().ok()?;
    }
    None
}

/// Run the preflight over a composed album folder.
pub fn prevol(dir: &Path, profil: &'static PrinterProfile) -> Result<PrevolReport> {
    prevol_dossier(dir, dir, profil)
}

/// Le prévol de l'album seul, sans regarder un seul fichier posé : celui de
/// la fenêtre.
///
/// Les PDF restés à côté d'`album.json` sont ceux d'un export d'avant, peut-être
/// d'un autre format ou d'un autre imprimeur, et personne ne les envoie depuis
/// l'app : elle prépare un dossier neuf et le relit (`prevol_dossier`). Les
/// juger ici refusait un album juste pour un fichier oublié, avec un conseil
/// de ligne de commande dans la fenêtre. La CLI garde [`prevol`] : dans un
/// terminal, ce dossier est celui qu'on envoie.
pub fn prevol_album(dir: &Path, profil: &'static PrinterProfile) -> Result<PrevolReport> {
    juger(dir, &FichiersPoses::default(), profil)
}

/// `album.json` et les tailles de ses originaux.
fn lire_album(dir: &Path) -> Result<(Album, HashMap<String, (u32, u32)>)> {
    let album: Album = crate::portable::lire(dir)?;
    let dims = original_dimensions(&album);
    Ok((album, dims))
}

/// Le même prévol, les fichiers lus dans `fichiers` plutôt qu'à côté
/// d'`album.json`.
///
/// C'est le dossier qu'[`crate::export::preparer`] vient d'écrire hors du
/// dossier de l'album : les PDF, leur `export.json`, la fiche. Le relire
/// ici est ce qui fait mordre `fichier_interieur`, `fichier_couverture`,
/// `fichier_profil` et `fichier_perime` sur les fichiers réellement écrits,
/// et non sur ceux qu'un export d'avant aurait laissés à côté de l'album.
/// L'album, lui, se lit toujours dans `dir` : c'est contre lui qu'on juge.
pub fn prevol_dossier(
    dir: &Path,
    fichiers: &Path,
    profil: &'static PrinterProfile,
) -> Result<PrevolReport> {
    juger(dir, &FichiersPoses::lire(fichiers), profil)
}

/// Le prévol d'un album lu sur le disque, chaque texte dans la face où il
/// s'imprime.
fn juger(
    dir: &Path,
    poses: &FichiersPoses,
    profil: &'static PrinterProfile,
) -> Result<PrevolReport> {
    let (album, dims) = lire_album(dir)?;
    let quatrieme = album.cover.as_ref().and_then(|c| c.back_police.as_ref());
    let livre = face_propre(dir, &album, None);
    let quatrieme = face_propre(dir, &album, quatrieme);
    let planche = face_propre(dir, &album, album.police_planche());
    let legendes = face_propre(dir, &album, album.police_legendes.as_ref());
    let objets = crate::audit::faces_des_objets(dir, &album);
    let faces = Faces {
        livre: &|s, pt| livre.largeur_mm(s, pt),
        quatrieme: &|s, pt| quatrieme.largeur_mm(s, pt),
        planche: &|s, pt| planche.largeur_mm(s, pt),
        legendes: &|s, pt| legendes.largeur_mm(s, pt),
        objet: &|o| objets.get(&o.police_texte()?.fichier).map(|f| &**f),
    };
    let mut r = check_faces(&album, profil, &dims, poses, &faces);
    r.defauts.extend(defauts_de_fond(dir, &album));
    Ok(avec_police(r, defaut_de_police(dir, &album)))
}

/// Une carte qui demande un fond détaillé que le dossier n'a pas (K3) : elle
/// s'imprimera avec le fond simple. Un avertissement, l'export ne casse pas.
/// Posé ici, comme la police : [`check_faces`] ne lit pas le disque.
fn defauts_de_fond(dir: &Path, album: &Album) -> Vec<Defaut> {
    use crate::carte::Refus;
    crate::carte::fonds_refuses(album, dir)
        .into_iter()
        .map(|(planche, objet, refus)| {
            let n = (objet + 1).to_string();
            let (cause, remede, code, code_remede) = match refus {
                Refus::Monde | Refus::Pole => (
                    format!(
                        "la carte n° {n} s'imprimera avec le fond simple : le fond détaillé \
                         n'existe ni pour le monde entier ni près des pôles"
                    ),
                    "resserrez le cadrage de la carte, ou choisissez le fond simple",
                    "carte_fond.sans",
                    "carte_fond.resserrer",
                ),
                Refus::Absent | Refus::TropGrossier | Refus::Illisible => (
                    format!(
                        "la carte n° {n} s'imprimera avec le fond simple : son fond détaillé \
                         n'est pas téléchargé pour ce cadrage"
                    ),
                    "téléchargez-le dans le panneau de la carte, ou choisissez le fond simple",
                    "carte_fond",
                    "carte_fond.telecharger",
                ),
            };
            Defaut {
                regle: "carte_fond",
                bloquant: false,
                planche: Some(planche + 1),
                case_idx: None,
                src: None,
                cause,
                remede: remede.into(),
                phrase: phrase(code, code_remede, vec![("n", n)]),
            }
        })
        .collect()
}

/// La face où un texte s'imprime : la sienne, `police`, si elle existe et que
/// le dossier la porte, celle du livre sinon — le repli de l'émetteur, mot pour
/// mot.
fn face_propre(
    dir: &Path,
    album: &Album,
    police: Option<&crate::model::Police>,
) -> std::borrow::Cow<'static, crate::font::Embarquee> {
    if let Some(p) = police {
        let propre = crate::font::face_objet(dir, p);
        if propre.defaut.is_none() {
            return propre.face;
        }
    }
    crate::font::face_album_fiche(dir, album.police.as_ref()).face
}

/// Le défaut **bloquant** d'une face qui n'est plus celle que l'album annonce
/// (T-s2), ou rien. Le prévol d'un dossier le pose en plus de [`check_faces`], qui
/// est pur et ne lit pas le disque.
fn defaut_de_police(dir: &Path, album: &Album) -> Option<Defaut> {
    let (annoncee, trouvee) = crate::font::desaccord_de_la_face(dir, album.police.as_ref())?;
    Some(Defaut {
        regle: "police_desaccord",
        bloquant: true,
        planche: None,
        case_idx: None,
        src: None,
        cause: format!(
            "la police annoncée par l'album (« {annoncee} ») n'est pas celle que le dossier \
             porte (« {trouvee} ») : le livre sortirait dans une autre police que celle choisie"
        ),
        remede: "rechoisissez la police, ou le thème, dans le panneau Police : le fichier \
                 est reposé"
            .into(),
        phrase: phrase(
            "police_desaccord",
            "police_desaccord.rechoisir",
            vec![("annoncee", annoncee), ("trouvee", trouvee)],
        ),
    })
}

/// Ajouter le défaut de police au rapport, bloquant.
fn avec_police(mut r: PrevolReport, d: Option<Defaut>) -> PrevolReport {
    if let Some(d) = d {
        r.defauts.insert(0, d);
        r.bloquants += 1;
        r.ok = false;
    }
    r
}

/// The page the machine writes that the album could do without, named as the
/// Envoi screen names it. Both are ordinary spreads costing two pages like
/// any other, which is exactly why the pagination rule has to know about
/// them: they are the two spreads a user can drop in a single click.
fn page_decochable(album: &Album) -> Option<&'static str> {
    let a = |t: &str| album.spreads.iter().any(|s| s.template == t);
    if a(crate::colophon::TEMPLATE) {
        Some("de colophon")
    } else if a(crate::garde::TEMPLATE) {
        Some("de garde")
    } else {
        None
    }
}

/// Le ppi effectif d'une photo de `dims` pixels dans `rect` (mm), au zoom
/// donné : la formule unique du prévol, partagée avec ceux qui veulent le dire
/// dès l'écriture (le serveur MCP).
pub fn ppi_de(rect: &pdf::Rect, dims: (u32, u32), zoom: f64) -> f64 {
    print::PRINT_DPI / (print::print_scale(rect, dims.0, dims.1) * zoom.max(1.0))
}

/// Le ppi effectif de chaque case photo de la planche `i` (de 0),
/// dans l'ordre des cases ; `None` quand l'original est introuvable.
pub fn ppi_des_cases(album: &Album, i: usize) -> Vec<Option<f64>> {
    let Some(spread) = album.spreads.get(i) else {
        return Vec::new();
    };
    let dims = original_dimensions_de(album, std::iter::once(i));
    let g = pdf::geometry(album);
    let scene = scene::Scene::of(spread, &g);
    let mut v = vec![None; spread.slots.len()];
    for object in &scene.objects {
        let scene::Role::Photo {
            cell, src, zoom, ..
        } = &object.role
        else {
            continue;
        };
        if let (Some(&d), Some(c)) = (dims.get(src), v.get_mut(*cell)) {
            *c = Some(ppi_de(&object.rect, d, *zoom));
        }
    }
    v
}

/// Le ppi effectif de la photo de couverture chez ce fournisseur.
pub fn ppi_de_la_couverture(album: &Album, profil: &'static PrinterProfile) -> Option<f64> {
    let slot = album.cover.as_ref()?.photo.as_ref()?;
    let d = original_dimensions_de(album, std::iter::empty())
        .get(slot.src.as_str())
        .copied()?;
    Some(ppi_de(
        &slot.fenetre(&cover::photo_rect_du_profil(album, profil)),
        d,
        slot.zoom,
    ))
}

/// Les tailles d'originaux des seules planches données et de la couverture.
fn original_dimensions_de(
    album: &Album,
    planches: impl Iterator<Item = usize>,
) -> HashMap<String, (u32, u32)> {
    let mut a = album.clone();
    let gardees: std::collections::HashSet<usize> = planches.collect();
    for (k, s) in a.spreads.iter_mut().enumerate() {
        if !gardees.contains(&k) {
            s.slots.clear();
        }
    }
    original_dimensions(&a)
}

/// Original pixel sizes, EXIF orientation applied, keyed by slot source.
/// Absent entries mean the folder moved: resolution then goes unchecked and
/// the report says so rather than passing quietly.
fn original_dimensions(album: &Album) -> HashMap<String, (u32, u32)> {
    let root = PathBuf::from(&album.root);
    if !root.is_dir() {
        return HashMap::new();
    }
    let mut srcs: Vec<&str> = album
        .spreads
        .iter()
        .flat_map(|s| s.slots.iter().map(|sl| sl.src.as_str()))
        .collect();
    // La photo de couverture est un slot de plus, et pas un slot de planche :
    // elle n'apparaît nulle part dans `spreads`, donc sans cette ligne le
    // prévol de la couverture n'aurait jamais de dimensions à mesurer et se
    // tairait exactement là où il vient d'apprendre à parler.
    if let Some(slot) = album.cover.as_ref().and_then(|c| c.photo.as_ref()) {
        srcs.push(slot.src.as_str());
    }
    // Et la photo de quatrième (1.2-d), pour la même raison.
    if let Some(p) = album.cover.as_ref().and_then(|c| c.back_photo.as_ref()) {
        srcs.push(p.photo.src.as_str());
    }
    srcs.sort_unstable();
    srcs.dedup();
    // Un src refusé (hors du dossier des photos) n'est pas mesuré : il n'a
    // pas de taille ici, et l'export le refusera en le nommant.
    let racine = crate::confinement::Racine::new(&root);
    srcs.par_iter()
        .filter_map(|src| {
            let p = racine.chemin(src).ok()?;
            let m = meta::read(&p);
            let taille = heic::oriente(heic::dimensions(&p).ok()?, m.orientation);
            Some(((*src).to_string(), taille))
        })
        .collect()
}

/// The whole preflight on values already in memory, so the tests need no
/// photo folder.
pub fn check(
    album: &Album,
    profil: &'static PrinterProfile,
    dims: &HashMap<String, (u32, u32)>,
    poses: &FichiersPoses,
) -> PrevolReport {
    let livre = &crate::font::text_width_mm;
    let faces = Faces {
        livre,
        quatrieme: livre,
        planche: livre,
        legendes: livre,
        objet: &scene::sans_face_d_objet,
    };
    check_faces(album, profil, dims, poses, &faces)
}

/// La mesure de chaque texte dans la face où il s'imprime : le livre, la
/// quatrième, les légendes de planche, celles de photo, et la face propre
/// d'un bloc libre (`None` : celle du livre). [`juger`] les lit sur le disque.
struct Faces<'a> {
    livre: &'a dyn Fn(&str, f64) -> f64,
    quatrieme: &'a dyn Fn(&str, f64) -> f64,
    planche: &'a dyn Fn(&str, f64) -> f64,
    legendes: &'a dyn Fn(&str, f64) -> f64,
    objet: &'a dyn Fn(&crate::model::Objet) -> Option<&'a crate::font::Embarquee>,
}

impl Faces<'_> {
    /// La scène d'une planche, telle que l'export la dessine.
    fn scene(&self, spread: &crate::model::Spread, g: &pdf::SpreadGeometry) -> scene::Scene {
        scene::Scene::of_avec_legendes(
            spread,
            g,
            self.livre,
            self.objet,
            Some(self.planche),
            Some(self.legendes),
        )
    }
}

/// [`check`], la quatrième mesurée par `mesure` et les légendes de planche par
/// `faces.planche` : dans la face où elles s'impriment, que [`face_propre`] lit
/// sur le disque. La mesure entre
/// en valeur comme `dims`, et `check` reste une fonction de valeurs.
fn check_faces(
    album: &Album,
    profil: &'static PrinterProfile,
    dims: &HashMap<String, (u32, u32)>,
    poses: &FichiersPoses,
    faces: &Faces,
) -> PrevolReport {
    let mut defauts: Vec<Defaut> = Vec::new();
    let mut notes: Vec<String> = Vec::new();
    let g = pdf::geometry(album);
    let pages = album.spreads.len() * 2;
    // What the supplier counts is the file, not the book block. A supplier
    // who binds one file finds the cover in it, two pages the interior does
    // not have, and their bounds are written against that total. Two is also
    // the number that has to be declared at the order, and Prodigi puts an
    // order on hold when it disagrees with the file.
    let pages_fichier = profil.pages_fichier(pages);

    // 0. Le format. Chez qui l'app commande, un format qu'aucun de ses livres
    // n'a ne se relie nulle part. Rien à recadrer, rien à retirer : le seul
    // geste est de changer de format, et il se dit avant tout le reste.
    // Ailleurs on ne sait pas quels livres existent, donc on se tait plutôt
    // que d'inventer un refus.
    let format = crate::format::nom(album.trim_mm);
    if !profil.formats.is_empty() && !profil.formats.contains(&format.as_str()) {
        let (w, h) = (
            format!("{:.0}", album.trim_mm.w),
            format!("{:.0}", album.trim_mm.h),
        );
        defauts.push(Defaut {
            regle: "format_sans_produit",
            bloquant: true,
            planche: None,
            case_idx: None,
            src: None,
            cause: format!(
                "{} n'imprime pas ce format : aucun de ses livres ne mesure {w} × {h} mm",
                profil.nom
            ),
            remede: "choisissez un des formats qu'il imprime dans Format".into(),
            phrase: phrase(
                "format_sans_produit",
                "format_sans_produit.choisir",
                vec![("imprimeur", profil.nom.into()), ("w_mm", w), ("h_mm", h)],
            ),
        });
    }

    // 1. Pagination. A binding folds sheets: an odd count does not exist, and
    // every press has a range it will not leave.
    if !profil.pagination_ok(pages_fichier) {
        let multiple = pages_fichier % profil.pas_pagination != 0;
        let decochable = page_decochable(album).filter(|_| profil.pagination_ok(pages_fichier - 2));
        // Ses bornes comptent la couverture quand il relie un seul fichier ;
        // les planches qu'on conseille, elles, n'en font pas partie.
        let couverture = profil.pages_fichier(0);
        let planches_min = (profil.pages_min - couverture).div_ceil(2);
        let planches_max = (profil.pages_max - couverture) / 2;
        let mut valeurs = vec![
            ("pages", pages_fichier.to_string()),
            ("imprimeur", profil.nom.into()),
        ];
        let code_cause = if multiple {
            valeurs.push(("pas", profil.pas_pagination.to_string()));
            "pagination.multiple"
        } else {
            valeurs.push(("min", profil.pages_min.to_string()));
            valeurs.push(("max", profil.pages_max.to_string()));
            "pagination.bornes"
        };
        let code_remede = match decochable {
            Some("de colophon") => "pagination.decocher_colophon",
            Some(_) => "pagination.decocher_garde",
            None if pages_fichier < profil.pages_min => {
                valeurs.push(("planches_min", planches_min.to_string()));
                "pagination.ajouter"
            }
            None => {
                valeurs.push(("planches_min", planches_min.to_string()));
                valeurs.push(("planches_max", planches_max.to_string()));
                "pagination.ajuster"
            }
        };
        let cause = if multiple {
            format!(
                "le fichier fait {pages_fichier} pages, or {} ne relie que des multiples de {}",
                profil.nom, profil.pas_pagination
            )
        } else {
            format!(
                "le fichier fait {pages_fichier} pages, hors des bornes de {} ({} à {})",
                profil.nom, profil.pages_min, profil.pages_max
            )
        };
        defauts.push(Defaut {
            regle: "pagination",
            bloquant: true,
            planche: None,
            case_idx: None,
            src: None,
            cause,
            // The colophon page is two of those pages, and an album sitting
            // exactly on the upper bound is pushed over by it. Say so where
            // it is read, rather than letting somebody hunt for two pages
            // through a book of a hundred spreads.
            remede: if let Some(page) = decochable {
                format!("décochez la page {page} dans l'écran Envoi : elle vaut deux pages, et sans elle le compte tombe juste")
            } else if pages_fichier < profil.pages_min {
                // Sous le plancher, retirer n'a aucun sens.
                format!(
                    "ajoutez des planches : une planche vaut deux pages, il en faut au moins {planches_min}"
                )
            } else {
                format!(
                    "ajoutez ou retirez des planches : une planche vaut deux pages, il en faut entre {planches_min} et {planches_max}"
                )
            },
            phrase: phrase(code_cause, code_remede, valeurs),
        });
    }

    // 1 bis. The imposition. A supplier who reads one PDF page as one page of
    // the book gets the interior cut in two, and the cut has a price: the left
    // half of the first spread is the page that faces the inside of the cover,
    // and it is not printed. That is what puts the half-title on page one,
    // where a book puts it. It only holds if that half is empty — which it is
    // of a half-title, and is not of a spread of photographs — so a spread
    // carrying something there is refused rather than quietly truncated.
    if profil.pages_simples {
        if let Some(premiere) = album.spreads.first() {
            let objets = imposition::objets_a_gauche(&scene::Scene::of(premiere, &g), &g);
            if objets > 0 {
                defauts.push(Defaut {
                    regle: "imposition",
                    bloquant: true,
                    planche: Some(1),
                    case_idx: None,
                    src: None,
                    cause: format!(
                        "{} relie une page de PDF par page de livre, et la page de gauche de la \
                         première planche ne s'imprime pas : elle porte {objets} objet{} qui \
                         seraient perdus",
                        profil.nom,
                        if objets > 1 { "s" } else { "" }
                    ),
                    remede:
                        "déplacez ce qui est sur la page de gauche, ou ajoutez la page de garde \
                             dans l'écran Envoi : elle se pose en tête et sa page de gauche reste \
                             blanche"
                            .into(),
                    phrase: if objets > 1 {
                        phrase(
                            "imposition.objets",
                            "imposition.garde",
                            vec![
                                ("imprimeur", profil.nom.into()),
                                ("objets", objets.to_string()),
                            ],
                        )
                    } else {
                        phrase(
                            "imposition.objet",
                            "imposition.garde",
                            vec![("imprimeur", profil.nom.into())],
                        )
                    },
                });
            }
        }
    }

    // 2. Bleed. The album carries one value; the profile wants a value per
    // edge. Rendering less than the printer trims puts white on the cut.
    let requis = profil.bleed_mm.max();
    if album.bleed_mm + 1e-9 < requis {
        defauts.push(Defaut {
            regle: "fond_perdu",
            bloquant: true,
            planche: None,
            case_idx: None,
            src: None,
            cause: format!(
                "l'album est composé avec {:.1} mm de fond perdu, {} en demande {:.1}",
                album.bleed_mm, profil.nom, requis
            ),
            remede: "recomposez l'album au fond perdu du profil : le fond perdu est fixé à la composition".into(),
            phrase: phrase(
                "fond_perdu",
                "fond_perdu.recomposer",
                vec![
                    ("album_mm", format!("{:.1}", album.bleed_mm)),
                    ("imprimeur", profil.nom.into()),
                    ("requis_mm", format!("{requis:.1}")),
                ],
            ),
        });
    }

    // 3. Colour space. We render RGB and never convert: a CMYK conversion done
    // blind is worse than no conversion at all, and lcms2 is not in yet.
    if profil.espace == Espace::Fogra39 {
        defauts.push(Defaut {
            regle: "espace",
            bloquant: true,
            planche: None,
            case_idx: None,
            src: None,
            cause: format!(
                "{} imprime en CMJN {} et Booklibre n'exporte qu'en RVB",
                profil.nom,
                profil.espace.output_intent()
            ),
            remede:
                "choisissez un profil qui accepte le RVB, ou demandez à l'imprimeur de convertir"
                    .into(),
            phrase: phrase(
                "espace",
                "espace.choisir",
                vec![
                    ("imprimeur", profil.nom.into()),
                    ("intent", profil.espace.output_intent().into()),
                ],
            ),
        });
    }

    // 4. PDF/X conformance. Read from the renderer rather than restated here,
    // so nobody has to remember this line the day the declaration changes.
    if profil.pdf_x == PdfX::X4 && !pdf::EMITS_PDF_X {
        defauts.push(Defaut {
            regle: "conformite",
            bloquant: true,
            planche: None,
            case_idx: None,
            src: None,
            cause: format!(
                "{} demande du PDF/X-4 et le fichier ne se déclare pas comme tel : les polices \
                 sont incorporées, mais l'OutputIntent et les métadonnées XMP manquent encore",
                profil.nom
            ),
            remede: "choisissez un profil sans conformité PDF/X, ou demandez à l'imprimeur s'il accepte un PDF simple en RVB".into(),
            phrase: phrase("conformite", "conformite.choisir", vec![("imprimeur", profil.nom.into())]),
        });
    } else if profil.pdf_x == PdfX::X4 {
        // The declaration is there and measured, but no free validator
        // certifies PDF/X-4: veraPDF ships PDF/A profiles only. Saying which
        // is which here costs one line and stops the spec sheet from
        // promising a verdict nobody delivered.
        notes.push(NOTE_PDF_X4.into());
    }

    // 5. Resolution, cell by cell. The one defect nobody sees on screen and
    // everybody sees on paper.
    //
    // Since 1.1-c this warns: the printer prints it, less sharp, and the
    // author decides. The pages go into the acquittal list.
    if dims.is_empty() && album.spreads.iter().any(|s| !s.slots.is_empty()) {
        notes.push(NOTE_PHOTOS_INTROUVABLES.into());
    }
    let mut sous_seuil: Vec<(QuelFichier, u32, f64)> = Vec::new();
    for (si, spread) in album.spreads.iter().enumerate() {
        let scene = scene::Scene::of(spread, &g);
        for object in &scene.objects {
            let &scene::Role::Photo {
                cell: ci,
                ref src,
                ref zoom,
                ..
            } = &object.role
            else {
                continue;
            };
            let Some(&(ow, oh)) = dims.get(src) else {
                continue;
            };
            let slot = &spread.slots[ci];
            let ppi = ppi_de(&object.rect, (ow, oh), *zoom);
            if ppi < profil.min_ppi {
                let page = 2 * si
                    + usize::from(imposition::cote_de(object, &g) == imposition::Cote::Droite);
                sous_seuil.push((
                    QuelFichier::Interieur,
                    u32::try_from(page).unwrap_or(u32::MAX),
                    ppi,
                ));
                defauts.push(Defaut {
                    regle: "resolution",
                    bloquant: false,
                    planche: Some(si + 1),
                    case_idx: Some(ci),
                    src: Some(slot.src.clone()),
                    cause: format!(
                        "{} imprimerait à {ppi:.0} ppi dans cette case, {} exige {:.0}",
                        slot.src, profil.nom, profil.min_ppi
                    ),
                    remede: "mettez-la dans une case plus petite, remplacez-la, ou retirez-la"
                        .into(),
                    phrase: phrase(
                        "resolution",
                        "resolution.case",
                        vec![
                            ("src", slot.src.clone()),
                            ("ppi", format!("{ppi:.0}")),
                            ("imprimeur", profil.nom.into()),
                            ("min_ppi", format!("{:.0}", profil.min_ppi)),
                        ],
                    ),
                });
            }
        }
    }

    // 6. Safe zone. Photos bleed on purpose; text must not — and this warns
    // rather than refuses, which is the doctrine already written for the free
    // objects in 6.4: the fold stops, the margin warns. What the guillotine
    // goes through comes back mutilated and is refused; a caption a supplier
    // would rather see further in is a preference, and preferences differ by
    // a factor of two between the four profiles here.
    //
    // It had to change, and the measurement is what changed it. The caption's
    // baseline was `bleed + margin × CAPTION_SAFE`, half the margin of the
    // format: 7,00 mm on a 210 mm page, 9,80 on `carre-29`. Blocking,
    // it made every captioned album fail at Prodigi and at Lulu — 8 spreads of
    // `corse-2013`, on `main`, for a rule nobody could satisfy — and the only
    // way to keep it quiet was a `safe_mm` nobody had read off a
    // specification. A threshold set to silence a rule measures nothing. Soft,
    // the real numbers can be carried, each the supplier's own.
    //
    // A chapter caption now sits 10 mm from the trim (`pdf::caption_marge`),
    // what Peecho and Prodigi ask. What still warns there: the one that came
    // down to the old height to pass under a photo, the one a template puts in
    // its own band, and a photo caption, which follows its cell.
    for (si, spread) in album.spreads.iter().enumerate() {
        // Every caption is measured at its own baseline, read off the scene:
        // the chapter line at its anchor, each photo caption — typed, or the
        // date and place the machine sets under it (1.2-b) — under its own
        // cell. Until 1.2-b a spread that carried photo captions only was
        // measured at the chapter anchor it did not print. What is measured
        // stays the baseline, not the ink around it, and one warning per
        // spread names the closest.
        //
        // Sauf celle dont l'encre passe la coupe : ce n'est plus une
        // préférence, le texte disparaît du livre, et cela bloque comme un
        // bloc libre (`objet_coupe`), une ligne par légende.
        let scene = faces.scene(spread, &g);
        let mut plus_proche: Option<(f64, bool)> = None;
        for o in &scene.objects {
            let (at, cell) = match &o.role {
                scene::Role::PhotoCaption { at, cell, .. } => (at, Some(*cell)),
                scene::Role::ChapterCaption { at, .. } => (at, None),
                _ => continue,
            };
            let encre = scene::distance_to_trim(&o.rect, o.angle, &g);
            if encre < 0.0 {
                let depasse = format!("{:.1}", -encre);
                defauts.push(Defaut {
                    regle: "legende_coupee",
                    bloquant: true,
                    planche: Some(si + 1),
                    case_idx: cell,
                    src: cell.map(|c| spread.slots[c].src.clone()),
                    cause: format!(
                        "la légende dépasse la coupe de {depasse} mm : elle serait coupée, ou \
                         absente du livre"
                    ),
                    remede: "changez de gabarit, ou retirez cette légende".into(),
                    phrase: phrase(
                        "legende_coupee",
                        "legende_coupee.gabarit",
                        vec![("depasse_mm", depasse)],
                    ),
                });
                continue;
            }
            let marge = distance_au_rognage(at.x, at.y, &g, album.bleed_mm);
            if plus_proche.is_none_or(|(m, _)| marge < m) {
                plus_proche = Some((marge, cell.is_some()));
            }
        }
        let Some((marge, de_photo)) = plus_proche else {
            continue;
        };
        if marge + 1e-9 < profil.safe_mm {
            defauts.push(Defaut {
                regle: "zone_sure",
                bloquant: false,
                planche: Some(si + 1),
                case_idx: None,
                src: None,
                cause: format!(
                    "la légende passe à {marge:.1} mm du rognage, {} garde {:.1} mm libres",
                    profil.nom, profil.safe_mm
                ),
                // Raccourcir ne déplace ni l'une ni l'autre. Un autre gabarit
                // déplace la légende d'une photo, avec sa case ; celle de la
                // planche garde presque partout la marge du format.
                remede: if de_photo {
                    "changez de gabarit ou retirez cette légende : c'est la place de sa \
                     photo qui la met là, la raccourcir ne la déplace pas"
                } else {
                    "retirez la légende de cette planche si le risque ne vous convient \
                     pas : sa place vient de la marge du format, la raccourcir n'y change \
                     rien et un autre gabarit presque jamais"
                }
                .into(),
                phrase: phrase(
                    "zone_sure",
                    if de_photo {
                        "zone_sure.gabarit"
                    } else {
                        "zone_sure.retirer"
                    },
                    vec![
                        ("marge_mm", format!("{marge:.1}")),
                        ("imprimeur", profil.nom.into()),
                        ("sure_mm", format!("{:.1}", profil.safe_mm)),
                    ],
                ),
            });
        }
    }

    // 6 bis. Une légende tient sur une ligne. Elle rapetisse pour garder sa
    // marge au pli et à la coupe (`pdf::caption_pose`), et sous 90 % de son
    // corps cela se voit.
    for (si, spread) in album.spreads.iter().enumerate() {
        let scene = faces.scene(spread, &g);
        for o in &scene.objects {
            let (cell, corps, nominal) = match &o.role {
                scene::Role::PhotoCaption { cell, size_pt, .. } => {
                    (Some(*cell), *size_pt, g.legendes.photo_pt())
                }
                scene::Role::ChapterCaption { size_pt, .. } => {
                    (None, *size_pt, g.legendes.planche_pt())
                }
                _ => continue,
            };
            if corps >= nominal * 0.9 {
                continue;
            }
            let (corps, nominal) = (format!("{corps:.1}"), format!("{nominal:.0}"));
            defauts.push(Defaut {
                regle: "legende_reduite",
                bloquant: false,
                planche: Some(si + 1),
                case_idx: cell,
                src: cell.map(|c| spread.slots[c].src.clone()),
                cause: format!(
                    "la légende est trop longue pour sa place : elle s'imprime en {corps} \
                     points au lieu de {nominal}"
                ),
                remede: "raccourcissez cette légende".into(),
                phrase: phrase(
                    "legende_reduite",
                    "legende_reduite.raccourcir",
                    vec![("corps_pt", corps), ("nominal_pt", nominal)],
                ),
            });
        }
    }

    // 6 ter. Légendes et blocs sur un fond de page (F-s1). Un compteur qui
    // avertit et ne décide pas, comme la zone sûre : l'encre par défaut suit
    // le fond (`Fonds::encre`), donc ce qui reste sous 4,5:1 est une couleur
    // que l'auteur a choisie, ou un fond de ton moyen où ni l'encre du livre
    // ni le blanc papier ne tiennent. Le texte posé sur une photo est exclu :
    // il garde son blanc et son ombre, et le fond n'est pas ce qu'il lit.
    // Sans fond sur une page, rien n'est mesuré : le papier blanc est
    // l'affaire de l'encre par défaut, jamais d'un avertissement nouveau.
    for (si, spread) in album.spreads.iter().enumerate() {
        let fonds = crate::pdf::Fonds::planche(spread, &g);
        let scene = scene::Scene::of(spread, &g);
        let photos: Vec<&scene::Object> = scene
            .objects
            .iter()
            .filter(|o| matches!(o.role, scene::Role::Photo { .. }))
            .collect();
        let (mut n, mut pire) = (0usize, f64::INFINITY);
        for o in &scene.objects {
            let milieu = o.rect.x + o.rect.w / 2.0;
            let Some(fond) = fonds.fond_a(milieu) else {
                continue;
            };
            let encre = match &o.role {
                scene::Role::PhotoCaption { .. } | scene::Role::ChapterCaption { .. } => {
                    fonds.encre(crate::pdf::INK, milieu)
                }
                scene::Role::Text { .. } => fonds.encre(crate::pdf::TEXT_INK, milieu),
                scene::Role::FreeText { index, .. } => {
                    if photos
                        .iter()
                        .any(|p| scene::recouvre(&o.rect, o.angle, &p.rect, p.angle))
                    {
                        continue;
                    }
                    spread
                        .objets
                        .get(*index)
                        .and_then(|b| b.rgb())
                        .unwrap_or_else(|| fonds.encre(crate::pdf::TEXT_INK, milieu))
                }
                _ => continue,
            };
            let ratio = crate::couleur::contraste(fond, encre);
            if ratio < crate::couleur::CONTRASTE_MIN {
                n += 1;
                pire = pire.min(ratio);
            }
        }
        if n > 0 {
            defauts.push(Defaut {
                regle: "legende_peu_contrastee",
                bloquant: false,
                planche: Some(si + 1),
                case_idx: None,
                src: None,
                cause: format!(
                    "{} sur le fond de la page : contraste de {pire:.1}:1 au plus bas, \
                     {:.1}:1 attendu",
                    if n > 1 {
                        format!("{n} textes se lisent mal")
                    } else {
                        "un texte se lit mal".to_string()
                    },
                    crate::couleur::CONTRASTE_MIN
                ),
                remede: "changez le fond de la page, ou la couleur du texte".into(),
                phrase: phrase(
                    "legende_peu_contrastee",
                    "legende_peu_contrastee.fond",
                    vec![("n", n.to_string()), ("ratio", format!("{pire:.1}"))],
                ),
            });
        }
    }

    // 6 bis. Free objects. Two refusals and two only: the cut, and the fold.
    // The margin stays soft — a block laid to the bleed on purpose is a
    // choice, the editor said so at the gesture and the linter counts it —
    // but a block the guillotine goes through comes back mutilated, and one
    // across the fold comes back split by the binding. Neither is measured
    // here: `distance_to_trim` and `traverse_le_pli` are the doctrine, and
    // this reads them with the object's own angle.
    //
    // **Whatever fills the object.** A fleuron the cut goes through is a
    // mutilated fleuron; the box is what is measured, and an ornament's box
    // is its ink. A text that runs past its box is measured line by line too.
    for (si, spread) in album.spreads.iter().enumerate() {
        for objet in faces.scene(spread, &g).objects {
            let Some(index) = objet.role.index_libre() else {
                continue;
            };
            let boite = scene::distance_to_trim(&objet.rect, objet.angle, &g);
            let texte = objet.debord_to_trim(&g, &|s, pt| match spread
                .objets
                .get(index)
                .and_then(faces.objet)
            {
                Some(f) => f.largeur_mm(s, pt),
                None => (faces.livre)(s, pt),
            });
            let marge = boite.min(texte);
            if marge < -scene::ARRONDI_MM {
                defauts.push(Defaut {
                    regle: "objet_coupe",
                    bloquant: true,
                    planche: Some(si + 1),
                    case_idx: None,
                    src: None,
                    cause: format!(
                        "l'objet libre n° {} dépasse de {:.1} mm au-delà du rognage : \
                         la coupe passe dedans",
                        index + 1,
                        -marge
                    ),
                    remede: if texte < boite {
                        "raccourcissez le texte du bloc, ou réduisez son corps"
                    } else {
                        "déplacez l'objet vers l'intérieur de la page, ou réduisez-le"
                    }
                    .into(),
                    phrase: phrase(
                        "objet_coupe",
                        if texte < boite {
                            "objet_coupe.raccourcir"
                        } else {
                            "objet_coupe.deplacer"
                        },
                        vec![
                            ("n", (index + 1).to_string()),
                            ("depasse_mm", format!("{:.1}", -marge)),
                        ],
                    ),
                });
            }
            if scene::traverse_le_pli(&objet.rect, objet.angle, &g) {
                defauts.push(Defaut {
                    regle: "objet_pli",
                    bloquant: true,
                    planche: Some(si + 1),
                    case_idx: None,
                    src: None,
                    cause: format!(
                        "l'objet libre n° {} est à cheval sur le pli : la reliure le \
                         coupera en deux",
                        index + 1
                    ),
                    remede: "glissez l'objet d'un seul côté du pli : l'éditeur y bute tout seul"
                        .into(),
                    phrase: phrase(
                        "objet_pli",
                        "objet_pli.glisser",
                        vec![("n", (index + 1).to_string())],
                    ),
                });
            }
        }
    }

    // 6 carnet. Une case inclinée (C-s1) ne touche jamais le fond perdu, le pli
    // ni la marge : le gabarit n'en produit aucune qui le fasse, et la mesure
    // est refaite ici sur ce que la scène porte.
    for (si, spread) in album.spreads.iter().enumerate() {
        defauts.extend(defauts_de_cases(
            si,
            spread,
            &scene::Scene::of(spread, &g),
            &g,
        ));
    }

    // 6 ter. Une carte qui ne dessine rien (P-s5, C-s3b). Sa boîte est mesurée
    // comme celle de n'importe quel objet libre au-dessus (la coupe, le pli) ;
    // ce qui reste à dire est qu'elle est vide. Une carte de voyage : le
    // `voyage.json` a disparu ou ne se lit plus, ou la plage d'étapes n'y tient
    // plus. Une carte des photos : aucune photo placée n'est datée et située,
    // ou toutes tiennent en un seul lieu. L'une ou l'autre : tous ses lieux
    // sont masqués à la main. L'export ne casse pas, la page
    // porterait un rectangle de papier (ou un fond sans épingle), et le dire
    // est le travail d'ici. Un avertissement : l'auteur peut vouloir la page,
    // la supprimer est un geste, la garder aussi.
    {
        let sources = crate::carte::Sources::sans_fonds(album);
        for (si, spread) in album.spreads.iter().enumerate() {
            for (index, objet) in spread.objets.iter().enumerate() {
                let crate::model::Contenu::Carte { source, reglages } = &objet.contenu else {
                    continue;
                };
                let Err(vide) = sources.dessin(source, reglages, objet.w) else {
                    continue;
                };
                use crate::carte::itineraire::Raison;
                let n = (index + 1).to_string();
                let (cause, remede, code, code_remede) = match vide {
                    crate::carte::Vide::Photos(Raison::AucunePhotoGeolocalisee) => (
                        format!(
                            "la carte n° {n} ne dessine rien : aucune photo de l'album \
                             n'est datée et située"
                        ),
                        "ajoutez des lieux dans le panneau de la carte, ou supprimez-la",
                        "carte_vide.photos",
                        "carte_vide.situer",
                    ),
                    crate::carte::Vide::Photos(Raison::UnSeulLieu) => (
                        format!(
                            "la carte n° {n} n'a qu'un lieu : toutes les photos situées \
                             de l'album sont au même endroit"
                        ),
                        "ajoutez des lieux dans le panneau de la carte, ou supprimez-la",
                        "carte_vide.un_lieu",
                        "carte_vide.situer",
                    ),
                    crate::carte::Vide::ToutMasque => (
                        format!("la carte n° {n} ne dessine rien : tous ses lieux sont masqués"),
                        "remettez un lieu dans le panneau de la carte, ou supprimez-la",
                        "carte_vide.masques",
                        "carte_vide.remettre",
                    ),
                    _ => (
                        format!(
                            "la carte n° {n} ne dessine rien : le voyage est introuvable \
                             ou n'a plus ces étapes"
                        ),
                        "supprimez la carte, ou rétablissez voyage.json à côté des photos",
                        "carte_vide",
                        "carte_vide.supprimer",
                    ),
                };
                defauts.push(Defaut {
                    regle: "carte_vide",
                    bloquant: false,
                    planche: Some(si + 1),
                    case_idx: None,
                    src: None,
                    cause,
                    remede: remede.into(),
                    phrase: phrase(code, code_remede, vec![("n", n)]),
                });
            }
        }
    }

    // 6 quater. Un sticker que le catalogue ne porte pas (S-s1) : identifiant
    // faux, pack faux, ou album écrit par un Booklibre plus récent qui en
    // connaît d'autres. Le PDF ne dessine rien à sa place et ne casse pas,
    // et **c'est précisément pour cela que le prévol doit le dire** : le livre
    // imprimé n'aurait pas ce que l'écran annonce. Bloquant, contrairement à la
    // carte vide : une carte sans voyage peut être voulue blanche, un sticker
    // nommé ne l'est jamais.
    for (si, spread) in album.spreads.iter().enumerate() {
        for (index, objet) in spread.objets.iter().enumerate() {
            let crate::model::Contenu::Sticker { pack, id } = &objet.contenu else {
                continue;
            };
            if crate::sticker::par_id(pack, id).is_some() {
                continue;
            }
            defauts.push(Defaut {
                regle: "sticker_inconnu",
                bloquant: true,
                planche: Some(si + 1),
                case_idx: None,
                src: None,
                cause: format!(
                    "le sticker n° {} (« {pack} / {id} ») n'existe pas dans ce Booklibre : \
                     il ne serait pas imprimé",
                    index + 1
                ),
                remede: "supprimez le sticker, ou ouvrez cet album avec un Booklibre plus récent"
                    .into(),
                phrase: phrase(
                    "sticker_inconnu",
                    "sticker_inconnu.supprimer",
                    vec![
                        ("n", (index + 1).to_string()),
                        ("pack", pack.clone()),
                        ("id", id.clone()),
                    ],
                ),
            });
        }
    }

    // 6 quinquies. Une forme que ce Booklibre ne connaît pas. La photo s'imprime
    // entière et le livre reste bon : un avertissement, jamais un blocage.
    for (si, spread) in album.spreads.iter().enumerate() {
        let inconnu = |nom: &Option<String>| {
            nom.clone()
                .filter(|n| crate::contour::Contour::lire(n).is_none())
        };
        let photos = spread.slots.iter().enumerate().filter_map(|(k, s)| {
            let nom = inconnu(&s.habit.as_ref()?.contour)?;
            Some((k, Some((k, s.src.clone())), "contour_inconnu", nom))
        });
        let formes = spread.objets.iter().enumerate().filter_map(|(k, o)| {
            let crate::model::Contenu::Forme { contour } = &o.contenu else {
                return None;
            };
            Some((k, None, "contour_inconnu.objet", inconnu(contour)?))
        });
        for (k, photo, code, nom) in photos.chain(formes) {
            let n = (k + 1).to_string();
            defauts.push(Defaut {
                regle: "contour_inconnu",
                bloquant: false,
                planche: Some(si + 1),
                case_idx: photo.as_ref().map(|(k, _)| *k),
                src: photo.map(|(_, src)| src),
                cause: if code == "contour_inconnu" {
                    format!(
                        "la photo n° {n} demande la forme « {nom} », que ce Booklibre ne \
                         connaît pas : elle s'imprimera entière"
                    )
                } else {
                    format!(
                        "l'objet libre n° {n} demande la forme « {nom} », que ce Booklibre \
                         ne connaît pas : il s'imprimera en rectangle"
                    )
                },
                remede: "choisissez une autre forme, ou ouvrez cet album avec un Booklibre \
                         plus récent"
                    .into(),
                phrase: phrase(
                    code,
                    "contour_inconnu.choisir",
                    vec![("n", n), ("nom", nom)],
                ),
            });
        }
    }

    // 7. La couverture, mesurée sur la feuille que ce fournisseur reçoit.
    //
    // C'est la page que tout le monde regarde, et sa photo est la plus grande
    // image du livre.
    //
    // Le rectangle vient de `cover`, jamais reconstruit ici : une feuille à
    // plat et un feuillet volant ne sont pas la même surface, et le prévol qui
    // choisirait à leur place mesurerait une couverture que personne n'imprime.
    let cg = cover::geometry(album, profil);
    if let Some(slot) = album.cover.as_ref().and_then(|c| c.photo.as_ref()) {
        if let Some(&(ow, oh)) = dims.get(slot.src.as_str()) {
            let rect = slot.fenetre(&cover::photo_rect_du_profil(album, profil));
            let ppi = ppi_de(&rect, (ow, oh), slot.zoom);
            if ppi < profil.min_ppi {
                sous_seuil.push((QuelFichier::Couverture, 1, ppi));
                defauts.push(Defaut {
                    regle: "couverture_resolution",
                    bloquant: false,
                    planche: None,
                    case_idx: None,
                    src: Some(slot.src.clone()),
                    cause: format!(
                        "{} imprimerait à {ppi:.0} ppi sur la couverture de {:.0} × {:.0} mm, \
                         {} exige {:.0}",
                        slot.src, rect.w, rect.h, profil.nom, profil.min_ppi
                    ),
                    remede: "choisissez une photo plus définie pour la couverture".into(),
                    phrase: phrase(
                        "couverture_resolution",
                        "couverture_resolution.choisir",
                        vec![
                            ("src", slot.src.clone()),
                            ("ppi", format!("{ppi:.0}")),
                            ("w_mm", format!("{:.0}", rect.w)),
                            ("h_mm", format!("{:.0}", rect.h)),
                            ("imprimeur", profil.nom.into()),
                            ("min_ppi", format!("{:.0}", profil.min_ppi)),
                        ],
                    ),
                });
            }
        }
    }

    // La couverture vide. Le 21/09 la feuille partie chez l'imprimeur était
    // blanche : `album.json` n'avait pas de clé `cover`, le rendu est retombé
    // sur le nom du dossier sans photo, 0,12 % d'encre, aux cotes exactes et
    // au prévol vert. C'est l'imprimeur qui l'a vu. La règle lit l'album, pas
    // le raster : une couverture sans photo sort blanche, qu'elle ait un
    // titre ou non, et chez qui relie deux fichiers c'est un fichier qu'on
    // envoie. Ailleurs la couverture voyage dans l'intérieur, la même
    // frontière que `fichier_couverture`, sauf chez qui une commande part
    // avec elle.
    if profil.se_prepare() {
        let photo = album.cover.as_ref().and_then(|c| c.photo.as_ref());
        if photo.is_none() {
            let titree = album
                .cover
                .as_ref()
                .is_some_and(|c| !c.title.trim().is_empty());
            defauts.push(Defaut {
                regle: "couverture_vide",
                bloquant: true,
                planche: None,
                case_idx: None,
                src: None,
                cause: if titree {
                    "la couverture n'a pas de photo, elle sortirait blanche avec son seul titre"
                        .into()
                } else {
                    "la couverture n'a pas de photo, elle sortirait blanche avec le nom du dossier"
                        .into()
                },
                remede: "choisissez une photo dans Couverture".into(),
                phrase: phrase(
                    if titree {
                        "couverture_vide.titre"
                    } else {
                        "couverture_vide.dossier"
                    },
                    "couverture_vide.choisir",
                    vec![],
                ),
            });
        }
    }

    // Et le dos, qui est une surface ou n'en est pas une. Sous le plancher de
    // `cover`, le titre n'est pas dessiné du tout — un titre sur un dos de
    // 6 mm rate le pli de plus que sa propre hauteur. Un dos nu est un livre
    // légitime, donc c'est un avertissement ; le taire serait laisser partir
    // une tranche vide sans que personne l'ait choisi.
    // Chez qui fabrique le dos, il se lit dans ses propres relevés.
    let dos = if profil.fichiers == Fichiers::Deux {
        cg.spine.as_ref().map(|s| (s.w, cover::SPINE_TEXT_MIN_MM))
    } else {
        crate::livres::dos_mesure(profil, album.trim_mm)
            .and_then(|d| Some((d.mm(pages_fichier)?, d.titre_min_mm)))
    };
    if let Some((dos_mm, min_mm)) = dos.filter(|(mm, min)| mm < min) {
        defauts.push(Defaut {
            regle: "dos_nu",
            bloquant: false,
            planche: None,
            case_idx: None,
            src: None,
            cause: format!(
                "le dos fait {dos_mm:.1} mm : sous {min_mm:.0} mm il ne porte pas de titre, la \
                 tranche sortira nue"
            ),
            remede: "ajoutez des planches : le dos s'épaissit avec le livre, et le titre s'y pose \
                     tout seul"
                .into(),
            phrase: phrase(
                "dos_nu",
                "dos_nu.ajouter",
                vec![
                    ("dos_mm", format!("{dos_mm:.1}")),
                    ("min_mm", format!("{min_mm:.0}")),
                ],
            ),
        });
    }

    // La quatrième (1.2-d) : sa photo, son texte, dans la page que ce
    // fournisseur reçoit. Le cadre se pose dans la boîte intérieure, donc la
    // photo ne passe jamais le pli ; le texte, lui, peut ne pas tenir — un
    // mot plus large que la page, un texte trop long sous la photo — et ces
    // lignes-là ne s'impriment pas, ou la coupe les mange. Le pli bute, la
    // marge avertit.
    if let Some(c) = &album.cover {
        let panneau = match profil.fichiers {
            Fichiers::Deux => cg.back.clone(),
            Fichiers::Un => cover::page_geometry(album, profil, cover::Face::Quatrieme).back,
        };
        let taille = cover::taille_quatrieme(c, album.trim_mm.w);
        let q = cover::quatrieme(&panneau, profil.safe_mm, c, taille, faces.quatrieme);
        let (dehors, zone) = q.ecarts(&panneau, profil.safe_mm);
        if dehors > 0 {
            defauts.push(Defaut {
                regle: "quatrieme_deborde",
                bloquant: true,
                planche: None,
                case_idx: None,
                src: None,
                cause: format!(
                    "{dehors} ligne(s) de la quatrième ne tiennent pas dans la page : elles \
                     sortent du panneau, montent sur la photo ou ne s'impriment pas"
                ),
                remede: "raccourcissez le texte de la quatrième, ou réduisez sa taille ou celle \
                         de sa photo"
                    .into(),
                phrase: phrase(
                    "quatrieme_deborde",
                    "quatrieme_deborde.raccourcir",
                    vec![("n", dehors.to_string())],
                ),
            });
        }
        if zone > 0 {
            defauts.push(Defaut {
                regle: "quatrieme_zone_sure",
                bloquant: false,
                planche: None,
                case_idx: None,
                src: None,
                cause: format!(
                    "le texte ou la photo de la quatrième entre dans la marge de sécurité de \
                     {:.1} mm que demande {}",
                    profil.safe_mm, profil.nom
                ),
                remede: "réduisez la taille du texte de la quatrième, ou coupez le mot trop long"
                    .into(),
                phrase: phrase(
                    "quatrieme_zone_sure",
                    "quatrieme_zone_sure.reduire",
                    vec![
                        ("imprimeur", profil.nom.into()),
                        ("sure_mm", format!("{:.1}", profil.safe_mm)),
                    ],
                ),
            });
        }
        // Les codes de l'imprimeur s'impriment par-dessus. Un texte qu'ils
        // couvrent est perdu, donc la règle bute ; une photo reste une photo,
        // un coin en moins, et c'est à l'auteur de voir.
        let (texte, photo) = profil
            .codes_quatrieme
            .map_or((false, false), |z| q.sous_les_codes(&panneau, &z));
        if texte {
            defauts.push(Defaut {
                regle: "quatrieme_codes",
                bloquant: true,
                planche: None,
                case_idx: None,
                src: None,
                cause: format!(
                    "le texte de la quatrième passe sous les codes que {} imprime en bas \
                     de page",
                    profil.nom
                ),
                remede: "raccourcissez le texte de la quatrième, ou réduisez sa taille".into(),
                phrase: phrase(
                    "quatrieme_codes",
                    "quatrieme_codes.raccourcir",
                    vec![("imprimeur", profil.nom.into())],
                ),
            });
        }
        if photo {
            defauts.push(Defaut {
                regle: "quatrieme_codes_photo",
                bloquant: false,
                planche: None,
                case_idx: None,
                src: None,
                cause: format!(
                    "{} imprime ses codes en bas de la quatrième, et ils \
                     couvriront un coin de la photo",
                    profil.nom
                ),
                remede: "remontez la photo de la quatrième, ou réduisez-la".into(),
                phrase: phrase(
                    "quatrieme_codes_photo",
                    "quatrieme_codes_photo.degager",
                    vec![("imprimeur", profil.nom.into())],
                ),
            });
        }
        if let (Some(p), Some(cadre)) = (&c.back_photo, &q.photo) {
            if let Some(&(ow, oh)) = dims.get(p.photo.src.as_str()) {
                let ppi =
                    print::PRINT_DPI / (print::print_scale(cadre, ow, oh) * p.photo.zoom.max(1.0));
                if ppi < profil.min_ppi {
                    defauts.push(Defaut {
                        regle: "quatrieme_resolution",
                        bloquant: true,
                        planche: None,
                        case_idx: None,
                        src: Some(p.photo.src.clone()),
                        cause: format!(
                            "{} imprimerait à {ppi:.0} ppi sur la quatrième, {} exige {:.0}",
                            p.photo.src, profil.nom, profil.min_ppi
                        ),
                        remede: "choisissez une photo plus définie pour la quatrième, ou un \
                                 cadre plus petit"
                            .into(),
                        phrase: phrase(
                            "quatrieme_resolution",
                            "quatrieme_resolution.choisir",
                            vec![
                                ("src", p.photo.src.clone()),
                                ("ppi", format!("{ppi:.0}")),
                                ("imprimeur", profil.nom.into()),
                                ("min_ppi", format!("{:.0}", profil.min_ppi)),
                            ],
                        ),
                    });
                }
            }
        }
    }

    // 8. The spine. Not a defect: a number that travels, and must travel with
    // its provenance attached.
    let dos_mm = profil.dos_mm(pages, GRAMMAGE_DEFAUT);
    if let Dos::Calcule {
        certitude: Certitude::Provisoire,
        ..
    } = profil.dos
    {
        if let Some(d) = dos_mm {
            defauts.push(Defaut {
                regle: "dos",
                bloquant: false,
                planche: None,
                case_idx: None,
                src: None,
                cause: format!(
                    "dos calculé à {d:.1} mm avec un coefficient provisoire, non confirmé par {}",
                    profil.nom
                ),
                remede: "confirmez la formule auprès de l'imprimeur avant un tirage, ou mesurez sur le premier album reçu".into(),
                phrase: phrase(
                    "dos",
                    "dos.confirmer",
                    vec![("dos_mm", format!("{d:.1}")), ("imprimeur", profil.nom.into())],
                ),
            });
        }
    }

    // 9. Les fichiers posés à côté d'`album.json`, quand il y en a.
    //
    // Le prévol mesurait l'album contre un profil et n'avait jamais regardé ce
    // qui dormait dans le dossier. Le 08/09 la couverture posée pour la
    // commande était le rendu `generique` — 426 × 216, sans dos — pendant que
    // la fiche annonçait celle d'un autre imprimeur, et le rapport
    // disait `ok: true`. Quarante-quatre octets séparaient les deux, sous le
    // même nom, et ce qui a rattrapé l'erreur est une empreinte notée à la
    // main dans un journal.
    //
    // Absent ne produit rien : la plupart des albums n'ont jamais été
    // exportés. Présent et faux bloque : une feuille au mauvais format part à
    // la presse et revient fausse, et aucune main ne la rattrape après coup.
    // C'est la doctrine de 6.4 telle quelle — ce que la presse imprime bute,
    // ce qu'un fournisseur préfère avertit.
    if let Some(pose) = &poses.interieur {
        let attendues = pages_attendues(album, profil, &g);
        if let Some((cause, remede, phrase)) = confronter(
            &pose.lecture,
            &attendues,
            LIVRAISON_INTERIEUR,
            "--print",
            profil,
        ) {
            defauts.push(Defaut {
                regle: "fichier_interieur",
                bloquant: true,
                planche: None,
                case_idx: None,
                src: None,
                cause,
                remede,
                phrase,
            });
        }
    }
    // La couverture ne se contrôle que chez qui en attend une, c'est-à-dire
    // chez qui relie deux fichiers. Chez les autres elle voyage **dans**
    // l'intérieur, et `album-cover.pdf` n'est qu'un sous-produit que personne
    // n'envoie : refuser dessus refuserait un fichier dont la livraison ne
    // veut pas.
    if profil.fichiers == Fichiers::Deux {
        if let Some(pose) = &poses.couverture {
            let attendues = vec![[cg.media_w, cg.media_h]];
            if let Some((cause, remede, phrase)) = confronter(
                &pose.lecture,
                &attendues,
                LIVRAISON_COUVERTURE,
                "--cover",
                profil,
            ) {
                defauts.push(Defaut {
                    regle: "fichier_couverture",
                    bloquant: true,
                    planche: None,
                    case_idx: None,
                    src: None,
                    cause,
                    remede,
                    phrase,
                });
            }
        }
    }

    // 10. Le manifeste : de quel album ce fichier sort, et pour quel
    // imprimeur.
    //
    // La règle 9 juge une géométrie, et une géométrie ne dit pas tout : un
    // fichier au bon format, au bon compte de pages, rendu avant la dernière
    // légende, passait vert et la presse imprimait le livre d'hier. Une date
    // de fichier ne le rattraperait pas — un `mtime` ne se défend pas —, mais
    // ce que le fichier **dit de sa provenance**, si.
    //
    // Sans entrée au manifeste, silence complet : voir [`crate::export`].
    // C'est ce qui laisse passer tout export antérieur à ce module, à
    // commencer par ceux qui sont déjà vérifiés et prêts à partir.
    let empreinte = crate::export::empreinte_album(album);
    let manifeste = [
        (&poses.interieur, LIVRAISON_INTERIEUR, "--print", true),
        (
            &poses.couverture,
            LIVRAISON_COUVERTURE,
            "--cover",
            profil.fichiers == Fichiers::Deux,
        ),
    ];
    for (pose, fichier, commande, livre) in manifeste {
        // La même frontière que la règle 9, et pour la même raison : chez qui
        // relie un seul fichier, la couverture voyage dans l'intérieur et
        // `album-cover.pdf` est un sous-produit que personne n'envoie.
        if !livre {
            continue;
        }
        // Rien de posé : rien à envoyer, donc rien à refuser, même si le
        // manifeste garde le souvenir d'un rendu.
        let Some(pose) = pose else { continue };
        let Some(note) = poses.manifeste.artefact(fichier) else {
            continue;
        };
        if let Some((regle, cause, remede, phrase)) =
            confronter_manifeste(pose, note, &empreinte, fichier, commande, profil)
        {
            defauts.push(Defaut {
                regle,
                bloquant: true,
                planche: None,
                case_idx: None,
                src: None,
                cause,
                remede,
                phrase,
            });
        }
    }

    if cfg!(debug_assertions) {
        for d in &defauts {
            assert!(
                REGLES.contains(&d.regle),
                "règle absente de REGLES : {}",
                d.regle
            );
            assert!(
                !(d.bloquant && A_VOUS_DE_VOIR.contains(&d.regle)),
                "{} ne bloque pas",
                d.regle
            );
        }
    }
    let bloquants = defauts.iter().filter(|d| d.bloquant).count();
    let avertissements = defauts.len() - bloquants;

    PrevolReport {
        album: album.title.clone(),
        profil: profil.id,
        ok: bloquants == 0,
        bloquants,
        avertissements,
        fiche: Fiche {
            imprimeur: profil.nom,
            format_page_mm: [album.trim_mm.w, album.trim_mm.h],
            planches: album.spreads.len(),
            pages_interieur: pages,
            pages_fichier,
            fond_perdu_mm: profil.bleed_mm,
            zone_sure_mm: profil.safe_mm,
            // La feuille à plat, quand c'est nous qui la livrons. Absente
            // chez qui relie un seul fichier, où la couverture est deux
            // feuillets de l'intérieur et n'a pas de feuille à elle.
            feuille_couverture_mm: (profil.fichiers == Fichiers::Deux)
                .then(|| [cg.media_w, cg.media_h]),
            espace: profil.espace,
            output_intent: profil.espace.output_intent(),
            conformite: profil.pdf_x,
            fichiers: profil.fichiers,
            dos_mm,
            grammage_g_m2: dos_mm.map(|_| GRAMMAGE_DEFAUT),
            resolution_cible_dpi: print::PRINT_DPI,
        },
        reserves: profil.reserves.iter().map(|s| (*s).to_string()).collect(),
        notes,
        defauts,
        acquittement: pages_sous_seuil(sous_seuil, profil.min_ppi),
    }
}

/// Les cases carnet (C-s1) d'une planche qui sortent de leur page : une ligne
/// par case, bloquante. Une case **inclinée ou à bord blanc** ne saigne jamais
/// et ne traverse jamais le pli ; ce que la scène porte est mesuré, boîte
/// tournée bord compris, contre la boîte de contenu de sa page. Les cases
/// droites et sans bord, qui saignent à l'occasion, ne sont pas l'affaire de
/// cette règle.
/// Les cases carnet (C-s1) d'une planche qui ne sont pas ce que leur nom
/// demande ou qui sortent de leur page : une ligne par case, bloquante.
///
/// **Réduite** : quand le bord (ou l'angle) du nom ne laisse pas une fenêtre
/// d'au moins [`crate::gabarit::FENETRE_MIN_MM`], le moteur l'amincit (voire
/// redresse la case) au lieu d'imprimer hors de la page ; l'auteur doit le
/// savoir. **Hors page** : la boîte tournée, bord compris, sort de la boîte de
/// contenu de sa page. Les cases droites et sans bord, qui saignent à
/// l'occasion, ne sont pas l'affaire de cette règle.
fn defauts_de_cases(
    si: usize,
    spread: &crate::model::Spread,
    scene: &scene::Scene,
    g: &pdf::SpreadGeometry,
) -> Vec<Defaut> {
    let carnet = crate::gabarit::spec(&spread.template).and_then(|s| s.carnet);
    scene
        .objects
        .iter()
        .filter_map(|o| {
            let scene::Role::Photo { cell, bord_mm, .. } = o.role else {
                return None;
            };
            // Sous un habit, l'angle et le bord sont ceux que la main a choisis :
            // le nom de la disposition n'a plus rien à exiger.
            let nominal =
                carnet.filter(|_| spread.slots.get(cell).is_some_and(|s| s.habit.is_none()));
            if o.angle == 0.0 && bord_mm == 0.0 && nominal.is_none() {
                return None;
            }
            let reduite = nominal
                .is_some_and(|c| bord_mm < c.bord_mm - 1e-9 || o.angle.abs() < c.angle_deg - 1e-9);
            if reduite {
                return Some(Defaut {
                    regle: "case_carnet",
                    bloquant: true,
                    planche: Some(si + 1),
                    case_idx: Some(cell),
                    src: None,
                    cause: format!(
                        "la photo n° {} de cette planche n'a pas la place de son bord blanc : \
                         il est réduit à {bord_mm:.1} mm pour lui laisser une fenêtre",
                        cell + 1
                    ),
                    remede:
                        "réduisez le bord blanc, ou choisissez une disposition à moins de photos"
                            .into(),
                    phrase: phrase(
                        "case_carnet.vide",
                        "case_carnet.reduire",
                        vec![
                            ("n", (cell + 1).to_string()),
                            ("bord_mm", format!("{bord_mm:.1}")),
                        ],
                    ),
                });
            }
            if o.angle == 0.0 && bord_mm == 0.0 {
                return None;
            }
            let sort = scene::debord_de_page(o, g);
            if sort <= 1e-9 {
                return None;
            }
            Some(Defaut {
                regle: "case_carnet",
                bloquant: true,
                planche: Some(si + 1),
                case_idx: Some(cell),
                src: None,
                cause: format!(
                    "la photo n° {} de cette planche, inclinée avec son bord blanc, sort de sa \
                     page de {sort:.1} mm : la coupe ou la reliure l'atteindrait",
                    cell + 1
                ),
                remede: "rentrez la photo dans la page, ou changez la disposition de la planche"
                    .into(),
                phrase: phrase(
                    "case_carnet",
                    "case_carnet.rentrer",
                    vec![
                        ("n", (cell + 1).to_string()),
                        ("sort_mm", format!("{sort:.1}")),
                    ],
                ),
            })
        })
        .collect()
}

/// Shortest distance from a point on the spread to the trimmed edge, in
/// millimetres. The media is the trim plus the bleed on all four sides.
/// Distance from a point to the guillotine. One implementation of the
/// doctrine, in [`crate::scene::distance_to_trim`], reached here with a
/// rectangle of no extent: what must survive the cut is measured from the
/// cut, and it is measured the same way for everyone.
fn distance_au_rognage(x: f64, y: f64, g: &pdf::SpreadGeometry, bleed: f64) -> f64 {
    debug_assert!(
        (g.bleed - bleed).abs() < 1e-9,
        "deux fonds perdus pour une planche"
    );
    scene::distance_to_trim(
        &pdf::Rect {
            x,
            y,
            w: 0.0,
            h: 0.0,
        },
        0.0,
        g,
    )
}

/// Tolérance de comparaison des cotes, en millimètres. Celle qu'écrivent déjà
/// `cover.rs` et `print.rs` : le binaire rend 490,4811 pour une fiche à
/// 490,48, et comparer strictement refuserait le bon fichier.
const TOLERANCE_MM: f64 = 0.01;

/// Les pages que l'export pose dans `album-print.pdf` pour **ce** profil, dans
/// l'ordre du fichier, chacune par sa media box en millimètres.
///
/// Le compte se calcule ; il ne se lit pas dans `pages_fichier`, qui est le
/// compte **déclaré à la commande**. Les deux se séparent dès que le
/// fournisseur impose nos planches lui-même : Lulu déclare 96 pages pour un
/// fichier qui en porte 48, et brancher la fiche ici rougirait sur un fichier
/// juste.
fn pages_attendues(
    album: &Album,
    profil: &PrinterProfile,
    g: &pdf::SpreadGeometry,
) -> Vec<[f64; 2]> {
    let mut v = Vec::new();
    // Chez qui relie un seul fichier, la première et la quatrième entrent
    // dedans, et ce sont deux feuillets qui n'ont pas la taille d'une page
    // d'intérieur : c'est pourquoi la taille s'attend page par page et non
    // une fois pour tout le fichier.
    let feuillet = |face| {
        let c = cover::page_geometry(album, profil, face);
        [c.media_w, c.media_h]
    };
    if profil.fichiers == Fichiers::Un {
        v.push(feuillet(cover::Face::Premiere));
    }
    if profil.pages_simples {
        let simple = |cote| {
            let p = imposition::feuille(album, profil, cote);
            [p.media_w, p.media_h]
        };
        for i in 0..album.spreads.len() {
            v.extend(imposition::faces(i).iter().map(|c| simple(*c)));
        }
        if !album.spreads.is_empty() {
            v.push(simple(imposition::Cote::Gauche));
        }
    } else {
        v.extend(std::iter::repeat([g.media_w, g.media_h]).take(album.spreads.len()));
    }
    if profil.fichiers == Fichiers::Un {
        v.push(feuillet(cover::Face::Quatrieme));
    }
    v
}

/// Ce qu'il y a à dire d'un fichier posé, ou rien s'il est celui qu'on attend.
///
/// Le compte d'abord, puis la taille de chaque page : toutes ont celle du
/// gabarit, donc une page qui sort du lot est le symptôme qu'on cherche. Une
/// seule est nommée — la première — parce qu'un fichier rendu au mauvais
/// profil les a toutes fausses et qu'une liste de quatre-vingt-seize lignes ne
/// dit rien de plus que la première.
fn confronter(
    lecture: &Lecture,
    attendues: &[[f64; 2]],
    fichier: &str,
    commande: &str,
    profil: &PrinterProfile,
) -> Option<(String, String, Phrase)> {
    let repare = || {
        format!(
            "relancez {commande} --profil {} pour le refaire, ou retirez-le du dossier",
            profil.id
        )
    };
    let refaire = |code, mut valeurs: Vec<(&'static str, String)>| {
        valeurs.push(("fichier", fichier.to_string()));
        valeurs.push(("commande", commande.to_string()));
        valeurs.push(("profil", profil.id.to_string()));
        phrase(code, "fichier.refaire", valeurs)
    };
    let pages = match lecture {
        Lecture::Illisible(pourquoi) => {
            return Some((
                format!("{fichier} est posé à côté de l'album et ne se lit pas : {pourquoi}"),
                repare(),
                refaire("fichier.illisible", vec![("pourquoi", pourquoi.clone())]),
            ))
        }
        Lecture::Pages(pages) => pages,
    };
    if pages.len() != attendues.len() {
        return Some((
            format!(
                "{fichier} porte {} page{}, {} en attend {}",
                pages.len(),
                if pages.len() > 1 { "s" } else { "" },
                profil.nom,
                attendues.len()
            ),
            repare(),
            if pages.len() > 1 {
                refaire(
                    "fichier.pages",
                    vec![
                        ("n", pages.len().to_string()),
                        ("imprimeur", profil.nom.into()),
                        ("attendues", attendues.len().to_string()),
                    ],
                )
            } else {
                refaire(
                    "fichier.page",
                    vec![
                        ("n", pages.len().to_string()),
                        ("imprimeur", profil.nom.into()),
                        ("attendues", attendues.len().to_string()),
                    ],
                )
            },
        ));
    }
    let (i, page) = pages
        .iter()
        .zip(attendues)
        .position(|(p, a)| (p[0] - a[0]).abs() > TOLERANCE_MM || (p[1] - a[1]).abs() > TOLERANCE_MM)
        .map(|i| (i, pages[i]))?;
    let a = attendues[i];
    Some((
        format!(
            "{fichier} : la page {} mesure {:.2} × {:.2} mm, {} en attend une de {:.2} × {:.2}",
            i + 1,
            page[0],
            page[1],
            profil.nom,
            a[0],
            a[1]
        ),
        repare(),
        refaire(
            "fichier.taille",
            vec![
                ("page", (i + 1).to_string()),
                ("w_mm", format!("{:.2}", page[0])),
                ("h_mm", format!("{:.2}", page[1])),
                ("imprimeur", profil.nom.into()),
                ("attendu_w_mm", format!("{:.2}", a[0])),
                ("attendu_h_mm", format!("{:.2}", a[1])),
            ],
        ),
    ))
}

/// Ce que le manifeste a à dire d'un fichier posé, ou rien s'il est celui
/// qu'on croit.
///
/// Deux bloquants, et deux seulement. `fichier_profil` : ce PDF a été rendu
/// pour un autre imprimeur. `fichier_perime` : il ne sort pas de l'album
/// d'aujourd'hui — soit parce que l'album a changé depuis, soit parce que le
/// fichier lui-même a été remplacé. Ni l'un ni l'autre n'est une préférence de
/// fournisseur : c'est envoyer le mauvais livre, donc les deux butent.
///
/// Le profil d'abord : un fichier rendu ailleurs est faux de toute façon, et
/// son empreinte d'album ne dirait rien de plus.
fn confronter_manifeste(
    pose: &Pose,
    note: &Artefact,
    empreinte: &str,
    fichier: &str,
    commande: &str,
    profil: &PrinterProfile,
) -> Option<(&'static str, String, String, Phrase)> {
    let repare = || {
        format!(
            "relancez {commande} --profil {} pour le refaire, ou retirez-le du dossier",
            profil.id
        )
    };
    let refaire = |code, mut valeurs: Vec<(&'static str, String)>| {
        valeurs.push(("fichier", fichier.to_string()));
        valeurs.push(("commande", commande.to_string()));
        valeurs.push(("profil", profil.id.to_string()));
        phrase(code, "fichier.refaire", valeurs)
    };
    // Un manifeste écrit par une autre version : son profil n'est plus (ou pas
    // encore) un des nôtres, et son identifiant ne dirait rien à personne.
    if PrinterProfile::par_id(&note.profil).is_none() && note.profil != profil.id {
        return Some((
            "fichier_profil",
            format!(
                "{fichier} a été rendu pour un autre imprimeur, et c'est {} ({}) qui attend \
                 le fichier",
                profil.id, profil.nom
            ),
            repare(),
            refaire(
                "fichier_profil.inconnu",
                vec![("imprimeur", profil.nom.into())],
            ),
        ));
    }
    if note.profil != profil.id {
        return Some((
            "fichier_profil",
            format!(
                "{fichier} a été rendu pour le profil {}, et c'est {} ({}) qui attend le \
                 fichier : c'est le livre d'un autre imprimeur",
                note.profil, profil.id, profil.nom
            ),
            repare(),
            refaire(
                "fichier_profil",
                vec![
                    ("rendu", note.profil.clone()),
                    ("imprimeur", profil.nom.into()),
                ],
            ),
        ));
    }
    if note.album != empreinte {
        return Some((
            "fichier_perime",
            format!(
                "{fichier} a été rendu sur une autre version de l'album : empreinte {} au \
                 rendu, {empreinte} aujourd'hui",
                note.album
            ),
            repare(),
            refaire(
                "fichier_perime.album",
                vec![
                    ("avant", note.album.clone()),
                    ("maintenant", empreinte.to_string()),
                ],
            ),
        ));
    }
    if note.octets != pose.octets {
        return Some((
            "fichier_perime",
            format!(
                "{fichier} pèse {} octets, le rendu en avait écrit {} : le fichier a été \
                 remplacé depuis",
                pose.octets, note.octets
            ),
            repare(),
            refaire(
                "fichier_perime.octets",
                vec![
                    ("octets", pose.octets.to_string()),
                    ("rendu", note.octets.to_string()),
                ],
            ),
        ));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Size, Slot, Spread};

    /// **`carte_vide` couvre la carte des photos (C-s3b)** : aucune photo
    /// placée datée et située, ou un seul lieu, chacun sous sa phrase ; deux
    /// lieux, aucun défaut. Un avertissement, jamais un blocage.
    #[test]
    fn carte_vide_nomme_ce_qui_manque_a_une_carte_des_photos() {
        let dir =
            std::env::temp_dir().join(format!("booklibre-prevol-carte-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let situer = |nom: &str, lat: f64, lon: f64, ts: u64| {
            fs::write(dir.join(nom), b"pas un jpeg").unwrap();
            fs::write(
                dir.join(format!("{nom}.json")),
                format!(
                    r#"{{"photoTakenTime":{{"timestamp":"{ts}"}},"geoData":{{"latitude":{lat},"longitude":{lon}}}}}"#
                ),
            )
            .unwrap();
        };
        let mut a = album_de(2, 3.0);
        a.root = dir.to_string_lossy().to_string();
        a.spreads.push(Spread {
            objets: vec![crate::model::Objet {
                x: 230.0,
                y: 20.0,
                w: 150.0,
                h: 100.0,
                angle: 0.0,
                contenu: crate::model::Contenu::carte_des_photos(),
                couleur: None,
                police: None,
            }],
            ..Spread::vide()
        });
        let profil = PrinterProfile::par_id("generique").unwrap();
        let vides = |a: &Album| -> Vec<(&'static str, bool)> {
            check(a, profil, &HashMap::new(), &FichiersPoses::default())
                .defauts
                .into_iter()
                .filter(|d| d.regle == "carte_vide")
                .map(|d| (d.phrase.cause, d.bloquant))
                .collect()
        };

        // Les photos n'existent pas : aucune n'est située.
        assert_eq!(vides(&a), vec![("carte_vide.photos", false)]);
        // Deux photos au même endroit : un seul lieu.
        situer("0.jpg", 42.567, 8.757, 1_589_112_000);
        situer("1.jpg", 42.568, 8.758, 1_589_115_600);
        assert_eq!(vides(&a), vec![("carte_vide.un_lieu", false)]);
        // Ajaccio le lendemain : deux lieux, la carte dessine. Une photo de
        // plus plutôt qu'un sidecar réécrit : `meta` garde les sidecars lus en
        // cache pour la durée du processus.
        situer("2.jpg", 41.919, 8.738, 1_589_198_400);
        a.spreads[1]
            .slots
            .push(Slot::new("2.jpg".into(), [0.5, 0.5]));
        assert_eq!(vides(&a), vec![]);
        // Les deux masqués à la main : ce n'est pas la source qui manque.
        let lieux = crate::carte::itineraire_de_l_album(&a).unwrap().lieux;
        let crate::model::Contenu::Carte { reglages, .. } =
            &mut a.spreads.last_mut().unwrap().objets[0].contenu
        else {
            unreachable!()
        };
        for l in lieux {
            reglages.lieux.entry(l.id).or_default().masque = true;
        }
        assert_eq!(vides(&a), vec![("carte_vide.masques", false)]);
        let _ = fs::remove_dir_all(&dir);
    }

    fn album_de(n: usize, bleed: f64) -> Album {
        let mut a = Album::new("t", Path::new("/p"), Size { w: 210.0, h: 210.0 });
        a.bleed_mm = bleed;
        // Une couverture composée, comme le Composer en pose une depuis
        // K-s1 : sans elle, `couverture_vide` bloquerait tout album de test
        // chez qui relie deux fichiers. Sa photo n'a pas de dimensions dans
        // les relevés des tests, donc sa résolution n'est jamais mesurée ici :
        // les tests de couverture posent la leur.
        a.cover = Some(crate::model::Cover {
            title: "t".into(),
            subtitle: String::new(),
            photo: Some(Slot::new("couverture.jpg".into(), [0.5, 0.5])),
            back_text: String::new(),
            fond: None,
            ..Default::default()
        });
        for i in 0..n {
            a.spreads.push(Spread {
                template: "solo".into(),
                slots: vec![Slot::new(format!("{i}.jpg"), [0.5, 0.5])],
                caption: None,
                text: None,
                edited: false,
                locked: false,
                fond_gauche: None,
                fond_droite: None,
                objets: Vec::new(),
            });
        }
        a
    }

    /// Un format que l'imprimeur commandé ne relie pas se dit au prévol, et
    /// bloque : aucun de ses livres n'a ces cotes, et la commande tomberait
    /// sur un refus du relais. Chez qui l'app ne commande pas, la
    /// règle se tait — leurs produits ne sont pas listés ici, et un silence
    /// vaut mieux qu'un refus inventé.
    #[test]
    fn un_format_sans_produit_bloque_chez_qui_se_commande() {
        let dims: HashMap<String, (u32, u32)> = (0..24)
            .map(|i| (format!("{i}.jpg"), (5000u32, 5000u32)))
            .collect();
        let pe = PrinterProfile::par_id("peecho").unwrap();
        let regle = |a: &Album, p: &'static PrinterProfile| {
            check(a, p, &dims, &FichiersPoses::default())
                .defauts
                .into_iter()
                .filter(|d| d.regle == "format_sans_produit")
                .collect::<Vec<_>>()
        };

        let mut paysage = album_de(12, 3.0);
        paysage.trim_mm = Size { w: 280.0, h: 210.0 };
        let d = regle(&paysage, pe);
        assert_eq!(d.len(), 1, "{d:?}");
        assert!(d[0].bloquant);
        assert_eq!(d[0].planche, None);
        assert!(
            d[0].cause.starts_with("Peecho n'imprime pas ce format"),
            "{}",
            d[0].cause
        );
        assert!(d[0].cause.contains("280 × 210 mm"), "{}", d[0].cause);
        assert_eq!(
            d[0].remede,
            "choisissez un des formats qu'il imprime dans Format"
        );
        assert_eq!(d[0].phrase.cause, "format_sans_produit");
        assert_eq!(d[0].phrase.remede, "format_sans_produit.choisir");
        assert!(!check(&paysage, pe, &dims, &FichiersPoses::default()).ok);

        // Une taille libre n'a pas de produit non plus.
        let mut libre = album_de(12, 3.0);
        libre.trim_mm = Size { w: 211.0, h: 211.0 };
        assert_eq!(regle(&libre, pe).len(), 1);

        // Le carré se commande, et Prodigi ne se commande pas depuis l'app.
        assert!(regle(&album_de(12, 3.0), pe).is_empty());
        let pr = PrinterProfile::par_id("prodigi").unwrap();
        assert!(regle(&paysage, pr).is_empty());
    }

    /// La fenêtre ne juge que l'album. Le 13/10 un 30 × 30 refusait la
    /// commande sur un `album-cover.pdf` resté à côté de l'album d'un export
    /// d'un autre format, avec un conseil de ligne de commande à l'écran. Les
    /// fichiers se jugent là où on les envoie, dans le dossier préparé
    /// (`prevol_dossier`) ; la CLI garde `prevol`, qui les lit à côté.
    #[test]
    fn le_prevol_de_l_album_ne_juge_pas_les_fichiers_d_a_cote() {
        let dir =
            std::env::temp_dir().join(format!("booklibre-prevol-album-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let a = album_de(24, 3.0);
        fs::write(dir.join("album.json"), serde_json::to_string(&a).unwrap()).unwrap();
        // La feuille d'un autre format, sous le nom de la livraison.
        pdf_d_une_page(&dir.join("album-cover.pdf"), 622.2, 306.0);
        let cp = crate::printer::relieur();

        let cli = prevol(&dir, cp).unwrap();
        assert!(
            cli.defauts.iter().any(|d| d.regle == "fichier_couverture"),
            "{:?}",
            cli.defauts
        );

        let app = prevol_album(&dir, cp).unwrap();
        assert!(
            !app.defauts.iter().any(|d| d.regle.starts_with("fichier")),
            "{:?}",
            app.defauts
        );
        let sans_fichiers = |r: &PrevolReport| {
            r.defauts
                .iter()
                .filter(|d| !d.regle.starts_with("fichier"))
                .map(|d| (d.regle, d.cause.clone()))
                .collect::<Vec<_>>()
        };
        assert_eq!(sans_fichiers(&cli), sans_fichiers(&app));

        let _ = fs::remove_dir_all(&dir);
    }

    /// Un fichier posé dont on ne juge que la géométrie : le manifeste des
    /// tests de #33 est vide, donc les octets ne sont confrontés à rien.
    fn pose(pages: Vec<[f64; 2]>) -> Option<Pose> {
        Some(Pose {
            lecture: Lecture::Pages(pages),
            octets: 0,
        })
    }

    /// La page que l'imposition n'imprime pas doit être vide, et c'est ici que
    /// ça se refuse. Une première planche de photos en porte une à gauche : la
    /// découpe la perdrait sans un mot, donc elle est bloquante chez qui relie
    /// page par page, et invisible chez qui impose nos planches lui-même.
    #[test]
    fn une_premiere_planche_qui_porte_a_gauche_est_refusee() {
        let mut a = album_de(12, 3.0);
        let dims: HashMap<String, (u32, u32)> = (0..24)
            .map(|i| (format!("{i}.jpg"), (5000u32, 5000u32)))
            .collect();

        // `solo` pose sa photo au recto : la page de gauche est blanche et
        // rien ne se perd.
        let r = check(
            &a,
            crate::printer::relieur(),
            &dims,
            &FichiersPoses::default(),
        );
        assert!(r.ok, "défauts : {:?}", r.defauts);

        // `duo` en pose une de chaque côté.
        a.spreads[0].template = "duo".into();
        a.spreads[0]
            .slots
            .push(Slot::new("12.jpg".into(), [0.5, 0.5]));
        let r = check(
            &a,
            crate::printer::relieur(),
            &dims,
            &FichiersPoses::default(),
        );
        let refus: Vec<&Defaut> = r
            .defauts
            .iter()
            .filter(|d| d.regle == "imposition")
            .collect();
        assert_eq!(refus.len(), 1, "défauts : {:?}", r.defauts);
        assert!(refus[0].bloquant);
        assert_eq!(refus[0].planche, Some(1));
        assert!(
            refus[0].remede.contains("page de garde"),
            "{}",
            refus[0].remede
        );
        assert!(
            refus[0].remede.starts_with("déplacez"),
            "{}",
            refus[0].remede
        );
        assert!(!r.ok);

        // La même planche ailleurs dans le livre ne gêne personne : c'est la
        // première, et seulement elle, dont la gauche ne s'imprime pas.
        let mut b = album_de(12, 3.0);
        b.spreads[5].template = "duo".into();
        b.spreads[5]
            .slots
            .push(Slot::new("12.jpg".into(), [0.5, 0.5]));
        assert!(
            check(
                &b,
                crate::printer::relieur(),
                &dims,
                &FichiersPoses::default()
            )
            .ok
        );

        // Et chez un imprimeur qui relie des planches, la question ne se pose
        // pas : il n'y a pas de découpe.
        let r = check(
            &a,
            PrinterProfile::par_id("generique").unwrap(),
            &dims,
            &FichiersPoses::default(),
        );
        assert!(
            !r.defauts.iter().any(|d| d.regle == "imposition"),
            "{:?}",
            r.defauts
        );
        assert!(r.ok, "{:?}", r.defauts);
    }

    /// **Une légende trop longue pour sa place rapetisse et se signale, jamais
    /// bloquante.** 107 signes sur un A5 portrait sortaient coupés, sans un mot.
    /// Celle d'une planche se mesure dans la face des titres, où elle s'imprime ;
    /// celle d'une photo loin du pli s'arrête avant la coupe, de la même façon.
    #[test]
    fn une_legende_trop_longue_avertit_sans_bloquer() {
        let longue = "Mercredi 12 juin 2019 : Arashiyama, la montagne aux macaques, \
                      Monkey Park et le grand marché, chez Yamamoto";
        assert_eq!(longue.chars().count(), 107);
        let mut a = album_de(12, 0.0);
        a.trim_mm = Size { w: 148.0, h: 210.0 };
        a.spreads[1].caption = Some(longue.into());
        a.spreads[2].caption = Some("Kyoto, 9 juin 2019".into());
        let trouve = |a: &Album, titres: &dyn Fn(&str, f64) -> f64| {
            let livre = &crate::font::text_width_mm;
            let r = check_faces(
                a,
                PrinterProfile::par_id("peecho").unwrap(),
                &HashMap::new(),
                &FichiersPoses::default(),
                &Faces {
                    livre,
                    quatrieme: livre,
                    planche: titres,
                    legendes: livre,
                    objet: &|_| None,
                },
            );
            r.defauts
                .iter()
                .filter(|d| d.regle.starts_with("legende_"))
                .map(|d| (d.regle, d.planche.unwrap(), d.case_idx, d.bloquant))
                .collect::<Vec<_>>()
        };
        let livre = crate::font::text_width_mm;
        assert_eq!(trouve(&a, &livre), [("legende_reduite", 2, None, false)]);
        // La même mesure dans une face deux fois plus étroite : elle tient.
        assert!(trouve(&a, &|s, pt| livre(s, pt) / 2.0).is_empty());
        // Sous une photo de la page de droite, loin du pli : la coupe.
        a.spreads[1].caption = None;
        a.spreads[1].template = "duo_etroit".into();
        let photo = a.spreads[1].slots[0].clone();
        a.spreads[1].slots = vec![photo.clone(), photo];
        a.spreads[1].slots[1].caption = Some(longue.repeat(2));
        assert_eq!(trouve(&a, &livre), [("legende_reduite", 2, Some(1), false)]);
    }

    /// Les défauts `legende_peu_contrastee` d'un album, par planche.
    fn peu_contrastes(a: &Album) -> (Vec<(usize, bool)>, bool) {
        let dims: HashMap<String, (u32, u32)> = (0..a.spreads.len())
            .map(|i| (format!("{i}.jpg"), (5000u32, 5000u32)))
            .collect();
        let r = check(
            a,
            PrinterProfile::par_id("generique").unwrap(),
            &dims,
            &FichiersPoses::default(),
        );
        let v = r
            .defauts
            .iter()
            .filter(|d| d.regle == "legende_peu_contrastee")
            .map(|d| (d.planche.unwrap(), d.bloquant))
            .collect();
        (v, r.ok)
    }

    /// **Un texte qu'on ne lit pas sur son fond est signalé, jamais bloquant.**
    /// L'encre par défaut suit le fond (noir : blanc papier, crème : l'encre),
    /// donc un fond sombre ou clair ne dit rien ; ce qui reste est une couleur
    /// choisie qui ne se lit pas, ou un ton moyen où ni l'encre ni le papier
    /// ne tiennent 4,5:1. Texte sur photo exclu, page sans fond non mesurée.
    #[test]
    fn un_texte_peu_contraste_sur_son_fond_avertit_sans_bloquer() {
        use crate::model::{Alignement, Contenu, Objet};
        let bloc = |x: f64, couleur: Option<&str>| Objet {
            couleur: couleur.map(str::to_string),
            police: None,
            x,
            y: 60.0,
            w: 40.0,
            h: 20.0,
            angle: 0.0,
            contenu: Contenu::Texte {
                texte: "Calvi".into(),
                taille_pt: 10.0,
                interligne_mm: Some(5.0),
                alignement: Alignement::Gauche,
                chapitre: false,
            },
        };
        let mut a = album_de(4, 3.0);
        for s in &mut a.spreads[1..] {
            s.caption = Some("une légende".into());
        }

        // Sans aucun fond : rien de nouveau, même avec une encre pâle.
        a.spreads[1].objets = vec![bloc(40.0, Some("#f0f0f0"))];
        assert_eq!(peu_contrastes(&a), (vec![], true));
        a.spreads[1].objets.clear();

        // Un fond noir : légende et bloc passent au papier, rien à dire.
        a.spreads[1].fond_gauche = Some("#000000".into());
        a.spreads[1].fond_droite = Some("#000000".into());
        a.spreads[1].objets = vec![bloc(40.0, None), bloc(250.0, None)];
        assert_eq!(peu_contrastes(&a), (vec![], true));

        // Un gris foncé choisi à la main sur du noir : signalé, planche 2,
        // et l'album reste livrable.
        a.spreads[1].objets = vec![bloc(40.0, Some("#202020"))];
        assert_eq!(peu_contrastes(&a), (vec![(2, false)], true));

        // Un ton moyen : ni l'encre ni le papier n'y tiennent, la légende
        // elle-même est signalée.
        a.spreads[1].objets.clear();
        a.spreads[1].fond_gauche = Some("#808080".into());
        a.spreads[1].fond_droite = Some("#808080".into());
        assert_eq!(peu_contrastes(&a), (vec![(2, false)], true));

        // Une seule page à fond moyen : l'autre, blanche, n'est pas mesurée.
        // (Sans légende, pour que seul le bloc parle.)
        // La photo d'un `solo` couvre la page de droite, et ce qu'on y pose est
        // du texte sur photo : on vide la planche pour mesurer le fond.
        a.spreads[1].caption = None;
        a.spreads[1].template = "vide".into();
        a.spreads[1].slots.clear();
        a.spreads[1].fond_gauche = None;
        a.spreads[1].objets = vec![bloc(40.0, Some("#f0f0f0"))];
        assert_eq!(
            peu_contrastes(&a),
            (vec![], true),
            "page de gauche sans fond"
        );
        a.spreads[1].objets = vec![bloc(250.0, Some("#f0f0f0"))];
        assert_eq!(
            peu_contrastes(&a),
            (vec![(2, false)], true),
            "page de droite grise"
        );
    }

    /// Un bloc libre posé sur une photo est du texte sur photo : il garde son
    /// blanc et son ombre, le fond de la page n'est pas ce qu'il lit.
    #[test]
    fn un_texte_sur_une_photo_n_est_pas_mesure_contre_le_fond() {
        use crate::model::{Alignement, Contenu, Objet};
        let mut a = album_de(2, 3.0);
        let g = pdf::geometry(&a);
        let photo = scene::Scene::of(&a.spreads[1], &g)
            .objects
            .iter()
            .find_map(|o| matches!(o.role, scene::Role::Photo { .. }).then_some(o.rect))
            .unwrap();
        let bloc = |x: f64, y: f64| Objet {
            couleur: Some("#202020".into()),
            police: None,
            x,
            y,
            w: 20.0,
            h: 10.0,
            angle: 0.0,
            contenu: Contenu::Texte {
                texte: "Calvi".into(),
                taille_pt: 10.0,
                interligne_mm: Some(5.0),
                alignement: Alignement::Gauche,
                chapitre: false,
            },
        };
        a.spreads[1].fond_gauche = Some("#000000".into());
        a.spreads[1].fond_droite = Some("#000000".into());
        a.spreads[1].objets = vec![bloc(photo.x + 5.0, photo.y + 5.0)];
        assert_eq!(peu_contrastes(&a), (vec![], true), "sur la photo : exclu");
    }

    /// **Un texte qui descend sous la coupe est refusé, même si sa boîte tient
    /// dans la page.** Un récit de 3 300 signes en A5 paysage perdait 79 mots
    /// sans un avertissement. Un débordement qui reste sur le papier passe.
    #[test]
    fn un_texte_libre_qui_sort_du_papier_est_bloquant() {
        use crate::model::{Alignement, Contenu, Objet};

        let mut a = album_de(24, 3.0);
        a.trim_mm = crate::model::Size { w: 210.0, h: 148.0 };
        let g = pdf::geometry(&a);
        let dims: HashMap<String, (u32, u32)> = (0..24)
            .map(|i| (format!("{i}.jpg"), (5000u32, 5000u32)))
            .collect();
        let profil = PrinterProfile::par_id("generique").unwrap();
        let mut coupes = |mots: usize, y: f64, angle: f64| {
            a.spreads[3].objets = vec![Objet {
                couleur: None,
                police: None,
                x: 20.0,
                y,
                w: 80.0,
                h: 30.0,
                angle,
                contenu: Contenu::Texte {
                    texte: "voyage ".repeat(mots),
                    taille_pt: 10.0,
                    interligne_mm: Some(5.0),
                    alignement: Alignement::Gauche,
                    chapitre: false,
                },
            }];
            check(&a, profil, &dims, &FichiersPoses::default())
                .defauts
                .into_iter()
                .filter(|d| d.regle == "objet_coupe")
                .map(|d| (d.planche, d.bloquant))
                .collect::<Vec<_>>()
        };
        let coupe = [(Some(4), true)];
        assert!(coupes(20, 60.0, 0.0).is_empty(), "le texte tient");
        assert!(coupes(80, 60.0, 0.0).is_empty(), "il déborde sur le papier");
        assert_eq!(coupes(400, 60.0, 0.0), coupe, "il sort en bas");
        // Tête en bas, le même texte monte.
        let haut = g.media_h - 40.0;
        assert!(coupes(80, haut, 0.0).is_empty());
        assert_eq!(coupes(80, haut, 180.0), coupe, "il sort en haut");
        // Une boîte à fleur de coupe dont le texte déborde dans la page.
        assert!(coupes(80, g.media_h - g.bleed - 30.0, 0.0).is_empty());
    }

    /// Un objet libre que la coupe traverse, un autre que le pli traverse :
    /// deux bloquants, chacun nommé, et le même album sans eux passe. Ce sont
    /// les deux seules choses que le prévol refuse à un objet libre — la
    /// marge, elle, est molle, et c'est le linter qui la compte.
    #[test]
    fn un_objet_libre_coupe_ou_a_cheval_sur_le_pli_est_bloquant() {
        use crate::model::{Alignement, Contenu, Objet};

        let bloc = |x: f64, y: f64| Objet {
            couleur: None,
            police: None,
            x,
            y,
            w: 40.0,
            h: 20.0,
            angle: 0.0,
            contenu: Contenu::Texte {
                texte: "Calvi".into(),
                taille_pt: 10.0,
                interligne_mm: Some(5.0),
                alignement: Alignement::Gauche,
                chapitre: false,
            },
        };

        let mut a = album_de(24, 3.0);
        let g = pdf::geometry(&a);
        let dims: HashMap<String, (u32, u32)> = (0..24)
            .map(|i| (format!("{i}.jpg"), (5000u32, 5000u32)))
            .collect();
        let profil = PrinterProfile::par_id("generique").unwrap();

        // Bien à l'intérieur d'une page : rien à dire, l'album passe.
        a.spreads[0].objets = vec![bloc(40.0, 60.0)];
        let r = check(&a, profil, &dims, &FichiersPoses::default());
        assert!(r.ok, "défauts : {:?}", r.defauts);

        // Le coin gauche passe sous la coupe.
        a.spreads[0].objets = vec![bloc(g.bleed - 10.0, 60.0)];
        let r = check(&a, profil, &dims, &FichiersPoses::default());
        let coupe: Vec<&Defaut> = r
            .defauts
            .iter()
            .filter(|d| d.regle == "objet_coupe")
            .collect();
        assert_eq!(coupe.len(), 1, "défauts : {:?}", r.defauts);
        assert!(coupe[0].bloquant);
        assert_eq!(coupe[0].planche, Some(1));
        assert!(!r.ok);

        // À cheval sur le pli.
        a.spreads[0].objets = vec![bloc(g.media_w / 2.0 - 20.0, 60.0)];
        let r = check(&a, profil, &dims, &FichiersPoses::default());
        let pli: Vec<&Defaut> = r
            .defauts
            .iter()
            .filter(|d| d.regle == "objet_pli")
            .collect();
        assert_eq!(pli.len(), 1, "défauts : {:?}", r.defauts);
        assert!(pli[0].bloquant);
        assert!(!r.ok);

        // Et l'angle compte : droit il s'arrête 5 mm avant le pli, tourné son
        // coin le passe de 10. C'est la scène qui le dit, pas la boîte.
        let frole = Objet {
            w: 40.0,
            h: 60.0,
            ..bloc(g.media_w / 2.0 - 45.0, 60.0)
        };
        a.spreads[0].objets = vec![frole.clone()];
        let droit = check(&a, profil, &dims, &FichiersPoses::default());
        assert!(droit.ok, "droit il ne touche rien : {:?}", droit.defauts);
        a.spreads[0].objets = vec![Objet {
            angle: 45.0,
            ..frole
        }];
        let r = check(&a, profil, &dims, &FichiersPoses::default());
        assert!(
            r.defauts.iter().any(|d| d.regle == "objet_pli"),
            "le coin tourné passe le pli : {:?}",
            r.defauts
        );
    }

    /// C-s1 : **une case carnet ne touche jamais le fond perdu, le pli ni la
    /// marge** — par construction le gabarit n'en produit aucune qui y touche,
    /// et le prévol le vérifie quand même, sur la boîte tournée bord compris :
    /// un `album.json` se répare à la main. Un carnet bien fait ne dit rien ;
    /// une case que l'on pousse hors de sa page bloque, nommée.
    #[test]
    fn une_case_carnet_hors_de_sa_page_bloque_et_se_nomme() {
        let mut a = album_de(24, 3.0);
        a.spreads[1].template = "g_1x1c_1x1c_k6w8".into();
        let g = pdf::geometry(&a);
        let dims: HashMap<String, (u32, u32)> = (0..24)
            .map(|i| (format!("{i}.jpg"), (5000u32, 5000u32)))
            .collect();
        let profil = PrinterProfile::par_id("generique").unwrap();

        // Un carnet bien fait : rien à dire, ni sur la case ni sur le reste.
        let r = check(&a, profil, &dims, &FichiersPoses::default());
        assert!(
            r.defauts.iter().all(|d| d.regle != "case_carnet"),
            "{:?}",
            r.defauts
        );
        assert!(r.ok, "{:?}", r.defauts);

        // La même scène dont une case a glissé sur le pli : bloquant, nommé.
        let mut scene = scene::Scene::of(&a.spreads[1], &g);
        let photo = scene
            .objects
            .iter_mut()
            .find(|o| matches!(o.role, scene::Role::Photo { .. }))
            .unwrap();
        photo.rect.x = g.media_w / 2.0 - photo.rect.w / 2.0;
        let d = defauts_de_cases(1, &a.spreads[1], &scene, &g);
        assert_eq!(d.len(), 1, "{d:?}");
        assert_eq!(d[0].regle, "case_carnet");
        assert!(d[0].bloquant);
        assert_eq!(d[0].planche, Some(2));
        assert_eq!(d[0].phrase.cause, "case_carnet");
        assert_eq!(d[0].phrase.remede, "case_carnet.rentrer");

        // Un bord trop large pour sa cellule : il est réduit pour garder une
        // fenêtre (le PDF ne sort jamais de la page), et le prévol le dit.
        a.spreads[1].template = "g_4x4l_4x4l_k15w20".into();
        let scene = scene::Scene::of(&a.spreads[1], &g);
        let d = defauts_de_cases(1, &a.spreads[1], &scene, &g);
        assert!(!d.is_empty(), "un bord réduit passe sans un mot");
        assert!(d.iter().all(|d| d.bloquant && d.regle == "case_carnet"));
        assert_eq!(d[0].phrase.cause, "case_carnet.vide");
        assert!(d[0].cause.contains("réduit"), "{}", d[0].cause);
        // Et le carnet qui tient ne dit rien.
        a.spreads[1].template = "g_1x1c_1x1c_k6w8".into();
        let scene = scene::Scene::of(&a.spreads[1], &g);
        assert!(defauts_de_cases(1, &a.spreads[1], &scene, &g).is_empty());

        // Une case droite, même au fond perdu, n'est pas l'affaire de cette règle.
        let droites = album_de(24, 3.0);
        let pleine = scene::Scene::of(&droites.spreads[0], &g);
        assert!(defauts_de_cases(0, &droites.spreads[0], &pleine, &g).is_empty());
    }

    /// Une photo rétrécie s'imprime sur moins de papier avec les mêmes pixels :
    /// deux fois plus petite, elle a deux fois plus de points par pouce.
    #[test]
    fn le_ppi_se_mesure_sur_la_photo_retrecie() {
        let r = pdf::Rect {
            x: 0.0,
            y: 0.0,
            w: 200.0,
            h: 150.0,
        };
        let mut s = crate::model::Slot::new("a.jpg".into(), [0.5, 0.5]);
        let pleine = ppi_de(&s.fenetre(&r), (1600, 1200), 1.0);
        s.cadre = Some([0.0, 0.0, 0.5, 0.5]);
        let petite = ppi_de(&s.fenetre(&r), (1600, 1200), 1.0);
        assert!((petite - 2.0 * pleine).abs() < 1e-9);
    }

    /// Le ppi d'une case carnet se mesure sur sa fenêtre, la case réelle : ni
    /// sur l'enveloppe tournée, ni sur le bord blanc. Même photo, même
    /// recadrage : la boîte de ppi est `rect`.
    #[test]
    fn le_ppi_d_une_case_carnet_se_mesure_sur_sa_fenetre() {
        let mut a = album_de(24, 3.0);
        a.spreads[1].template = "g_1x1c_1x1c_k6w8".into();
        let g = pdf::geometry(&a);
        let scene = scene::Scene::of(&a.spreads[1], &g);
        let photo = scene
            .objects
            .iter()
            .find(|o| matches!(o.role, scene::Role::Photo { .. }))
            .unwrap();
        let fenetre = pdf::slots_for(&a.spreads[1].template, 2, &g)[0];
        assert_eq!(photo.rect.w.to_bits(), fenetre.w.to_bits());
        // La photo la plus petite que le plancher laisse passer à la fenêtre :
        // elle est sous le plancher à la fenêtre, elle le serait à fortiori
        // à l'enveloppe, mais l'inverse est ce que la règle ne doit pas dire.
        let dims: HashMap<String, (u32, u32)> =
            [(a.spreads[1].slots[0].src.clone(), (1200u32, 1200u32))].into();
        let profil = PrinterProfile::par_id("generique").unwrap();
        let r = check(&a, profil, &dims, &FichiersPoses::default());
        let res: Vec<_> = r
            .defauts
            .iter()
            .filter(|d| d.regle == "resolution" && d.planche == Some(2))
            .collect();
        assert_eq!(res.len(), 1, "{:?}", r.defauts);
        let cause = &res[0].cause;
        let attendu = print::PRINT_DPI / print::print_scale(&fenetre, 1200, 1200);
        assert!(
            cause.contains(&format!("{attendu:.0} ppi")),
            "{cause} (attendu {attendu:.0})"
        );
        let enveloppe =
            crate::gabarit::cases(crate::gabarit::spec(&a.spreads[1].template).unwrap(), 2, &g)[0]
                .emprise();
        let a_l_enveloppe = print::PRINT_DPI / print::print_scale(&enveloppe, 1200, 1200);
        assert!(
            (attendu - a_l_enveloppe).abs() > 1.0,
            "la sonde ne distingue pas fenêtre et enveloppe"
        );
    }

    /// Un sticker que le catalogue ne porte pas — identifiant faux, pack faux,
    /// ou album écrit par un Booklibre plus récent — ne dessine rien dans le
    /// PDF : le livre imprimé n'aurait pas ce que l'écran annonce. **Le prévol
    /// le dit, et il bloque.** Un sticker connu ne dit rien.
    #[test]
    fn un_sticker_inconnu_bloque_et_se_nomme() {
        use crate::model::{Contenu, Objet};

        let sticker = |pack: &str, id: &str| Objet {
            couleur: None,
            police: None,
            x: 40.0,
            y: 60.0,
            w: 30.0,
            h: 30.0,
            angle: 0.0,
            contenu: Contenu::Sticker {
                pack: pack.into(),
                id: id.into(),
            },
        };
        let mut a = album_de(24, 3.0);
        let dims: HashMap<String, (u32, u32)> = (0..24)
            .map(|i| (format!("{i}.jpg"), (5000u32, 5000u32)))
            .collect();
        let profil = PrinterProfile::par_id("generique").unwrap();

        a.spreads[1].objets = vec![sticker("test", "coeur")];
        let r = check(&a, profil, &dims, &FichiersPoses::default());
        assert!(r.ok, "un sticker connu ne dit rien : {:?}", r.defauts);

        for (pack, id) in [("test", "celui-la-n-existe-pas"), ("futur", "coeur")] {
            a.spreads[1].objets = vec![sticker(pack, id)];
            let r = check(&a, profil, &dims, &FichiersPoses::default());
            let d: Vec<&Defaut> = r
                .defauts
                .iter()
                .filter(|d| d.regle == "sticker_inconnu")
                .collect();
            assert_eq!(d.len(), 1, "{pack}/{id} : {:?}", r.defauts);
            assert!(
                d[0].bloquant,
                "le livre n'aurait pas ce que l'écran annonce"
            );
            assert!(!r.ok);
            assert_eq!(d[0].planche, Some(2), "il nomme la planche");
            assert!(
                d[0].cause.contains(pack) && d[0].cause.contains(id),
                "il nomme pack et id : {}",
                d[0].cause
            );
            assert!(
                d[0].remede.contains("supprim") && d[0].remede.contains("plus récent"),
                "{}",
                d[0].remede
            );
            let ph = &d[0].phrase;
            assert_eq!(ph.cause, "sticker_inconnu");
            assert_eq!(ph.remede, "sticker_inconnu.supprimer");
        }
    }

    /// Big originals, matching bleed, sane pagination: nothing stops the file,
    /// at the loosest supplier and at the strictest. This is the state the
    /// export has to reach, and the one the whole session was about.
    #[test]
    fn a_clean_album_passes() {
        let a = album_de(24, 3.0);
        let dims: HashMap<String, (u32, u32)> = (0..24)
            .map(|i| (format!("{i}.jpg"), (5000u32, 5000u32)))
            .collect();

        let r = check(
            &a,
            PrinterProfile::par_id("generique").unwrap(),
            &dims,
            &FichiersPoses::default(),
        );
        assert!(r.ok, "défauts : {:?}", r.defauts);
        assert_eq!(r.bloquants, 0);

        let r = check(
            &a,
            crate::printer::relieur(),
            &dims,
            &FichiersPoses::default(),
        );
        assert!(r.ok, "défauts : {:?}", r.defauts);
        assert_eq!(r.bloquants, 0);
        // A spine coefficient the supplier wrote down has nothing to warn
        // about.
        assert_eq!(r.avertissements, 0, "{:?}", r.defauts);
        assert!(r.fiche.dos_mm.unwrap() > 0.0);
        // Le grammage n'est dit qu'avec le dos qu'il a servi à calculer.
        let json = |p: &str| {
            let p = PrinterProfile::par_id(p).unwrap();
            serde_json::to_value(check(&a, p, &dims, &FichiersPoses::default()).fiche).unwrap()
        };
        assert_eq!(json("lulu")["grammage_g_m2"], 150.0);
        assert!(json("peecho").get("grammage_g_m2").is_none());
        // And what the declaration rests on is said, not implied.
        assert!(
            r.notes.iter().any(|n| n.contains("PDF/A-2b")),
            "la note sur la mesure de conformité a disparu : {:?}",
            r.notes
        );
    }

    /// The same album fails or passes depending on the supplier. That is the
    /// whole reason the profile is data.
    #[test]
    fn the_same_album_answers_differently_per_supplier() {
        let a = album_de(12, 0.0); // 24 pages, no bleed
        let dims: HashMap<String, (u32, u32)> = (0..12)
            .map(|i| (format!("{i}.jpg"), (5000u32, 5000u32)))
            .collect();

        // Prodigi generates the bleed itself and takes 24 pages: nothing in
        // the album's own numbers bothers it. The shape of the interior used
        // to, and no longer does — the export cuts the block page by page for
        // whoever binds it that way — so it now passes clean. That is the
        // profile going from unusable to deliverable without a number of its
        // own moving.
        let r = check(
            &a,
            PrinterProfile::par_id("prodigi").unwrap(),
            &dims,
            &FichiersPoses::default(),
        );
        assert!(r.ok, "{:?}", r.defauts);
        assert_eq!(r.bloquants, 0, "{:?}", r.defauts);

        // The binder wants 3 mm of bleed we did not render: blocked.
        let r = check(
            &a,
            crate::printer::relieur(),
            &dims,
            &FichiersPoses::default(),
        );
        assert!(!r.ok);
        assert!(r
            .defauts
            .iter()
            .any(|d| d.regle == "fond_perdu" && d.bloquant));

        // Lulu wants CMYK, which we do not produce, and 32 pages minimum.
        let r = check(
            &a,
            PrinterProfile::par_id("lulu").unwrap(),
            &dims,
            &FichiersPoses::default(),
        );
        assert!(!r.ok);
        assert!(r.defauts.iter().any(|d| d.regle == "espace"));
        assert!(r.defauts.iter().any(|d| d.regle == "pagination"));
    }

    /// A supplier who binds one file counts the cover in it. Eleven spreads
    /// make a 22-page book block and a 24-page file, which is exactly their
    /// minimum: counting the block instead would refuse an album they accept,
    /// and the same two pages the other way round would put a real order on
    /// hold for a count that disagrees with the file.
    #[test]
    fn a_single_file_supplier_counts_its_cover() {
        let dims: HashMap<String, (u32, u32)> = (0..11)
            .map(|i| (format!("{i}.jpg"), (5000u32, 5000u32)))
            .collect();
        let a = album_de(11, 0.0); // 22 pages inside, 24 in the file
        let pr = PrinterProfile::par_id("prodigi").unwrap();
        let r = check(&a, pr, &dims, &FichiersPoses::default());
        assert!(
            !r.defauts.iter().any(|d| d.regle == "pagination"),
            "24 pages de fichier tiennent dans les bornes : {:?}",
            r.defauts
        );

        // The binder takes the cover separately, so 22 stays 22, under its
        // own minimum of 24.
        let r = check(
            &a,
            crate::printer::relieur(),
            &dims,
            &FichiersPoses::default(),
        );
        let d = r.defauts.iter().find(|d| d.regle == "pagination").unwrap();
        assert!(d.cause.contains("22 pages"), "{}", d.cause);
    }

    /// La quatrième (1.2-d) : un texte trop long sous une grande photo ne
    /// s'imprime pas en entier et bloque ; un mot qui entre dans la marge
    /// avertit ; une photo trop petite pour son cadre bloque. La même
    /// quatrième, courte, ne dit rien.
    #[test]
    fn la_quatrieme_se_juge_sur_sa_page() {
        use crate::model::{PhotoQuatrieme, PositionQuatrieme, Slot, TailleQuatrieme};
        let mut dims: HashMap<String, (u32, u32)> = (0..24)
            .map(|i| (format!("{i}.jpg"), (5000u32, 5000u32)))
            .collect();
        dims.insert("couverture.jpg".into(), (6000, 6000));
        dims.insert("dos.jpg".into(), (3000, 3000));
        let cp = crate::printer::relieur();
        let regles_avec =
            |a: &Album, dims: &HashMap<String, (u32, u32)>| -> Vec<(&'static str, bool)> {
                check(a, cp, dims, &FichiersPoses::default())
                    .defauts
                    .into_iter()
                    .filter(|d| d.regle.starts_with("quatrieme_"))
                    .map(|d| (d.regle, d.bloquant))
                    .collect()
            };
        let regles = |a: &Album| regles_avec(a, &dims);
        let mut a = album_de(24, 3.0);
        let c = a.cover.as_mut().unwrap();
        c.back_text = "Pour Marie.".into();
        c.back_photo = Some(PhotoQuatrieme {
            photo: Slot::new("dos.jpg".into(), [0.5, 0.5]),
            position: PositionQuatrieme::Haut,
            taille: TailleQuatrieme::Grande,
        });
        assert!(regles(&a).is_empty(), "{:?}", regles(&a));

        let mut long = a.clone();
        long.cover.as_mut().unwrap().back_text = vec!["une ligne"; 40].join("\n");
        assert_eq!(regles(&long), vec![("quatrieme_deborde", true)]);

        let mut mot = a.clone();
        let c = mot.cover.as_mut().unwrap();
        c.back_photo = None;
        // Dans la bande sûre : plus large que la page moins ses deux marges,
        // plus étroit que la page.
        c.back_text = "M".repeat(75);
        let largeur = crate::font::text_width_mm(&c.back_text, cover::taille_quatrieme(c, 210.0));
        assert!(
            largeur > 210.0 - 2.0 * cp.safe_mm && largeur < 210.0,
            "{largeur}"
        );
        assert_eq!(regles(&mot), vec![("quatrieme_zone_sure", false)]);

        let mut flou = a.clone();
        let mut petites = dims.clone();
        petites.insert("dos.jpg".into(), (800, 800));
        assert_eq!(
            regles_avec(&flou, &petites),
            vec![("quatrieme_resolution", true)]
        );
        // Un cadre plus petit demande moins de pixels.
        flou.cover
            .as_mut()
            .unwrap()
            .back_photo
            .as_mut()
            .unwrap()
            .taille = TailleQuatrieme::Petite;
        petites.insert("dos.jpg".into(), (1200, 1200));
        assert!(
            regles_avec(&flou, &petites).is_empty(),
            "{:?}",
            regles_avec(&flou, &petites)
        );
    }

    /// An odd page count cannot be bound, and the message says so in words.
    #[test]
    fn pagination_is_named_in_words() {
        let mut a = album_de(11, 3.0); // 22 pages, under the minimum of 24
        a.bleed_mm = 3.0;
        let r = check(
            &a,
            crate::printer::relieur(),
            &HashMap::new(),
            &FichiersPoses::default(),
        );
        let d = r.defauts.iter().find(|d| d.regle == "pagination").unwrap();
        assert!(d.cause.contains("22 pages"), "{}", d.cause);
        assert!(!d.cause.contains("ERR"), "aucun code dans le message");
        assert!(!d.remede.is_empty());
    }

    /// The pages the machine writes are two pages like any spread. An album
    /// sitting on the supplier's upper bound is pushed over it by one of
    /// them, and the remedy names the one click that fixes it rather than
    /// sending somebody hunting through a hundred spreads.
    #[test]
    fn the_machine_pages_are_named_when_they_are_the_two_pages_too_many() {
        let dims: HashMap<String, (u32, u32)> = (0..401)
            .map(|i| (format!("{i}.jpg"), (5000u32, 5000u32)))
            .collect();
        let pr = crate::printer::relieur(); // 24 à 800 pages

        // 400 spreads = 800 pages, exactly the bound: nothing to report.
        let a = album_de(400, 3.0);
        let r = check(&a, pr, &dims, &FichiersPoses::default());
        assert!(
            !r.defauts.iter().any(|d| d.regle == "pagination"),
            "{:?}",
            r.defauts
        );

        // The colophon page makes 802, and the remedy says which page to drop.
        let mut avec = a.clone();
        avec.spreads.push(crate::colophon::spread(
            &crate::colophon::Faits {
                photos_retenues: 100,
                photos_scannees: 400,
                debut: None,
                fin: None,
                lieux: Vec::new(),
                appareils: Vec::new(),
                compose_le: chrono::NaiveDate::from_ymd_opt(2026, 8, 17).unwrap(),
                carte: false,
                noms_de_lieux: false,
                relief: Default::default(),
            },
            avec.trim_mm,
            "0.9.0",
            crate::langue::Langue::Fr,
        ));
        let r = check(&avec, pr, &dims, &FichiersPoses::default());
        let d = r.defauts.iter().find(|d| d.regle == "pagination").unwrap();
        assert!(d.cause.contains("802 pages"), "{}", d.cause);
        assert!(d.remede.contains("colophon"), "{}", d.remede);

        // A book without a colophon but with a half-title: the remedy names
        // the page it can actually drop, not the one it does not have.
        let mut garde = a.clone();
        let f = crate::colophon::Faits {
            photos_retenues: 100,
            photos_scannees: 400,
            debut: None,
            fin: None,
            lieux: Vec::new(),
            appareils: Vec::new(),
            compose_le: chrono::NaiveDate::from_ymd_opt(2026, 8, 17).unwrap(),
            carte: false,
            noms_de_lieux: false,
            relief: Default::default(),
        };
        garde.spreads.insert(
            0,
            crate::garde::spread("Corse", &f, 190.0, crate::langue::Langue::Fr),
        );
        let d = check(&garde, pr, &dims, &FichiersPoses::default())
            .defauts
            .into_iter()
            .find(|d| d.regle == "pagination")
            .unwrap();
        assert!(d.remede.contains("de garde"), "{}", d.remede);

        // A count that is wrong for another reason keeps the general remedy.
        let court = album_de(4, 3.0);
        let d = check(&court, pr, &dims, &FichiersPoses::default())
            .defauts
            .into_iter()
            .find(|d| d.regle == "pagination")
            .unwrap();
        assert!(!d.remede.contains("colophon"), "{}", d.remede);
    }

    /// Sous le plancher, retirer n'a aucun sens : le remède ne propose que ce
    /// qui allonge le livre.
    #[test]
    fn sous_le_plancher_le_remede_allonge_le_livre() {
        let pr = crate::printer::relieur();
        let d = check(
            &album_de(11, 3.0),
            pr,
            &HashMap::new(),
            &FichiersPoses::default(),
        )
        .defauts
        .into_iter()
        .find(|d| d.regle == "pagination")
        .expect("22 pages, sous les 24 du relieur");
        assert!(d.bloquant);
        assert!(d.remede.starts_with("ajoutez des planches"), "{}", d.remede);
        assert!(!d.remede.contains("retirez"), "{}", d.remede);
    }

    /// La planche blanche du 21/09 : `album.json` sans clé `cover`, rendue
    /// au nom du dossier, sans photo, 0,12 % d'encre, et c'est l'imprimeur
    /// qui l'a vue. Chez qui relie deux fichiers, la couverture est un
    /// fichier qu'on envoie : sans photo, elle bloque.
    #[test]
    fn une_couverture_sans_photo_bloque_chez_qui_en_attend_une() {
        let cp = crate::printer::relieur();
        let vide = |a: &Album, p: &'static PrinterProfile| -> Vec<Defaut> {
            check(a, p, &HashMap::new(), &FichiersPoses::default())
                .defauts
                .into_iter()
                .filter(|d| d.regle == "couverture_vide")
                .collect()
        };

        // Pas de clé `cover` du tout : le cas du 21/09.
        let mut sans = album_de(12, 3.0);
        sans.cover = None;
        let d = vide(&sans, cp);
        assert_eq!(d.len(), 1, "{d:?}");
        assert!(d[0].bloquant);
        assert_eq!(
            d[0].cause,
            "la couverture n'a pas de photo, elle sortirait blanche avec le nom du dossier"
        );
        assert_eq!(d[0].remede, "choisissez une photo dans Couverture");
        assert!(!check(&sans, cp, &HashMap::new(), &FichiersPoses::default()).ok);

        // Une couverture titrée sans photo sort blanche aussi, avec son
        // titre : la règle mord pareil, la phrase ne ment pas sur le titre.
        let mut titree = album_de(12, 3.0);
        titree.cover.as_mut().unwrap().photo = None;
        titree.cover.as_mut().unwrap().title = "Corse".into();
        let d = vide(&titree, cp);
        assert_eq!(d.len(), 1, "{d:?}");
        assert!(d[0].bloquant);
        assert!(d[0]
            .cause
            .starts_with("la couverture n'a pas de photo, elle sortirait blanche"));
        assert!(!d[0].cause.contains("nom du dossier"), "{}", d[0].cause);

        // Avec une photo, rien.
        assert!(vide(&album_de(12, 3.0), cp).is_empty());

        // Chez qui relie un seul fichier, la règle se tait : la couverture y
        // voyage dans l'intérieur, la même frontière que `fichier_couverture`.
        for id in ["generique", "prodigi"] {
            let p = PrinterProfile::par_id(id).unwrap();
            assert!(vide(&sans, p).is_empty(), "{id}");
        }
        // Lulu relie deux fichiers, comme le relieur.
        assert_eq!(
            vide(&sans, PrinterProfile::par_id("lulu").unwrap()).len(),
            1
        );
    }

    /// A small original in a full-page cell is caught, and the finding names
    /// the spread, the cell and the file.
    #[test]
    fn low_resolution_names_the_spread_and_the_file() {
        let a = album_de(12, 3.0);
        let mut dims: HashMap<String, (u32, u32)> = (0..12)
            .map(|i| (format!("{i}.jpg"), (5000u32, 5000u32)))
            .collect();
        dims.insert("3.jpg".into(), (600, 600)); // far under print need
        let r = check(
            &a,
            crate::printer::relieur(),
            &dims,
            &FichiersPoses::default(),
        );
        let d = r.defauts.iter().find(|d| d.regle == "resolution").unwrap();
        assert_eq!(d.planche, Some(4));
        assert_eq!(d.src.as_deref(), Some("3.jpg"));
        assert!(d.cause.contains("ppi"), "{}", d.cause);
        // Vrai pour la CLI comme pour l'app : retirer marche toujours, même
        // quand aucune case n'est assez petite pour cet original.
        assert_eq!(
            d.remede,
            "mettez-la dans une case plus petite, remplacez-la, ou retirez-la"
        );
        // 1.1-c : à vous de voir, pas un refus de l'imprimeur.
        assert!(!d.bloquant);
        assert!(r.ok, "{:?}", r.defauts);
    }

    /// La résolution ne bloque plus (1.1-c) : l'album passe, et le rapport
    /// nomme les pages du livre en cause, une entrée par page, le ppi le plus
    /// bas, arrondi vers le bas. La planche k porte les pages 2k − 2 (gauche)
    /// et 2k − 1 (droite) ; la moitié gauche de la planche 1 n'a pas de page.
    #[test]
    fn la_resolution_est_a_vous_de_voir_et_nomme_ses_pages() {
        let mut a = album_de(12, 3.0);
        // Planche 4 : photo à droite (solo), page 7. Planche 6 : à gauche,
        // page 10. Planche 1 : à gauche, aucune page.
        a.spreads[5].template = "solo_verso".into();
        a.spreads[0].template = "solo_verso".into();
        // Planche 8 : un duo, une photo par page, 14 et 15.
        a.spreads[7].template = "duo".into();
        a.spreads[7]
            .slots
            .push(Slot::new("7b.jpg".into(), [0.5, 0.5]));
        let mut dims = dims_de(12);
        for src in ["3.jpg", "5.jpg", "0.jpg", "7.jpg", "7b.jpg"] {
            dims.insert(src.into(), (600, 600));
        }
        let cp = crate::printer::relieur();
        let r = check(&a, cp, &dims, &FichiersPoses::default());
        // La seule chose refusée est la photo de la moitié gauche de la
        // planche 1, et pour l'imposition, pas pour sa résolution.
        let refus: Vec<&str> = r
            .defauts
            .iter()
            .filter(|d| d.bloquant)
            .map(|d| d.regle)
            .collect();
        assert_eq!(refus, vec!["imposition"]);
        let res: Vec<&Defaut> = r
            .defauts
            .iter()
            .filter(|d| d.regle == "resolution")
            .collect();
        assert_eq!(res.len(), 5, "la planche 1 se dit aussi : {res:?}");
        assert!(res.iter().all(|d| !d.bloquant));
        let pages: Vec<(QuelFichier, u32)> =
            r.acquittement.iter().map(|p| (p.fichier, p.page)).collect();
        let i = QuelFichier::Interieur;
        assert_eq!(pages, vec![(i, 7), (i, 10), (i, 14), (i, 15)]);
        for p in &r.acquittement {
            assert!(p.ppi >= 1 && p.ppi < 250, "{p:?}");
        }
        // Le ppi est celui du moteur, arrondi vers le bas.
        let d = res
            .iter()
            .find(|d| d.src.as_deref() == Some("3.jpg"))
            .unwrap();
        let entier: u32 = d.phrase.valeurs["ppi"].parse().unwrap();
        let p7 = r.acquittement.iter().find(|p| p.page == 7).unwrap();
        assert!(
            p7.ppi == entier || p7.ppi + 1 == entier,
            "{} / {}",
            p7.ppi,
            entier
        );
    }

    /// Deux photos sur une même page : une seule entrée, la plus basse ; un
    /// ppi arrondi vers le bas et tenu sous le seuil ; la page 0 écartée.
    #[test]
    fn une_page_ne_s_acquitte_qu_une_fois() {
        let i = QuelFichier::Interieur;
        let c = QuelFichier::Couverture;
        let v = pages_sous_seuil(
            vec![
                (c, 1, 120.4),
                (i, 9, 201.9),
                (i, 3, 180.0),
                (i, 9, 187.2),
                (i, 0, 90.0),
                (i, 4, 249.99),
                (i, 5, 0.3),
            ],
            250.0,
        );
        let t: Vec<(QuelFichier, u32, u32)> =
            v.iter().map(|p| (p.fichier, p.page, p.ppi)).collect();
        assert_eq!(
            t,
            vec![
                (i, 3, 180),
                (i, 4, 249),
                (i, 5, 1),
                (i, 9, 187),
                (c, 1, 120)
            ]
        );
    }

    /// La couverture sous le seuil est à vous de voir aussi, en page 1 de son
    /// fichier.
    #[test]
    fn la_couverture_sous_le_seuil_s_acquitte_en_page_un() {
        let a = album_de(24, 3.0);
        let mut dims = dims_de(24);
        dims.insert("couverture.jpg".into(), (1200, 1200));
        let r = check(
            &a,
            crate::printer::relieur(),
            &dims,
            &FichiersPoses::default(),
        );
        let d = r
            .defauts
            .iter()
            .find(|d| d.regle == "couverture_resolution")
            .unwrap();
        assert!(!d.bloquant);
        assert!(r.ok, "{:?}", r.defauts);
        assert_eq!(r.acquittement.len(), 1);
        assert_eq!(
            (r.acquittement[0].fichier, r.acquittement[0].page),
            (QuelFichier::Couverture, 1)
        );
        // Sérialisé : absent quand vide, présent sinon, sans aucun nom de fichier.
        let json = serde_json::to_string(&r.acquittement).unwrap();
        assert!(!json.contains("couverture.jpg"), "{json}");
        let propre = check(
            &a,
            crate::printer::relieur(),
            &dims_de(24),
            &FichiersPoses::default(),
        );
        assert!(!serde_json::to_string(&propre)
            .unwrap()
            .contains("acquittement"));
    }

    /// Ce que l'imprimeur refuse grise toujours, résolution ou pas.
    #[test]
    fn a_vous_de_voir_ne_couvre_que_la_resolution() {
        assert_eq!(A_VOUS_DE_VOIR, &["couverture_resolution", "resolution"]);
        for r in A_VOUS_DE_VOIR {
            assert!(REGLES.contains(r));
        }
        let mut a = album_de(12, 3.0);
        a.trim_mm = Size { w: 280.0, h: 210.0 };
        let mut dims = dims_de(12);
        dims.insert("3.jpg".into(), (600, 600));
        let r = check(
            &a,
            PrinterProfile::par_id("peecho").unwrap(),
            &dims,
            &FichiersPoses::default(),
        );
        assert!(!r.ok, "le format sans produit reste refusé");
    }

    /// Missing photos never turn into a pass: the report says the check did
    /// not run.
    #[test]
    fn unreachable_photos_are_said_out_loud() {
        let a = album_de(12, 3.0);
        let r = check(
            &a,
            crate::printer::relieur(),
            &HashMap::new(),
            &FichiersPoses::default(),
        );
        assert!(r.notes.iter().any(|n| n.contains("résolution")));
    }

    /// A profile demanding PDF/X-4 is blocked while the writer does not
    /// declare it, and a profile that asks for no conformance goes through.
    /// The check follows the renderer, so this test flips on its own the day
    /// the OutputIntent lands.
    #[test]
    fn pdf_x_conformance_blocks_only_the_profiles_that_ask_for_it() {
        let a = album_de(12, 3.0);
        let dims: HashMap<String, (u32, u32)> = (0..12)
            .map(|i| (format!("{i}.jpg"), (5000u32, 5000u32)))
            .collect();

        let r = check(
            &a,
            PrinterProfile::par_id("prodigi").unwrap(),
            &dims,
            &FichiersPoses::default(),
        );
        assert_eq!(
            r.defauts
                .iter()
                .any(|d| d.regle == "conformite" && d.bloquant),
            !crate::pdf::EMITS_PDF_X
        );

        let r = check(
            &a,
            PrinterProfile::par_id("generique").unwrap(),
            &dims,
            &FichiersPoses::default(),
        );
        assert!(!r.defauts.iter().any(|d| d.regle == "conformite"));
    }

    /// The face really is in the file, and its licence really does allow it.
    /// The structural blocker that stood before this session.
    #[test]
    fn the_text_face_is_embeddable() {
        let m = crate::font::metrics().expect("police lisible");
        assert!(m.embeddable());
    }

    /// A bascule must not degrade the preflight, and « green » is not the
    /// bar — corse-2013 is red before any bascule, because two photographs
    /// print at 130 ppi and no format change will ever fix a photograph.
    /// The bar is: same defects, same blockers, and the only field of the
    /// whole fiche that moves is `format_page_mm`. Written as a comparison
    /// of reports, not as a list of expectations copied by hand; only the
    /// ppi inside the wording may follow the cells.
    #[test]
    fn une_bascule_ne_degrade_pas_le_prevol() {
        let a = album_de(24, 3.0);
        let mut dims: HashMap<String, (u32, u32)> = (0..24)
            .map(|i| (format!("{i}.jpg"), (5000u32, 5000u32)))
            .collect();
        // A photograph already under the floor before any bascule.
        dims.insert("3.jpg".into(), (600, 600));
        let profil = crate::printer::relieur();

        let avant = check(&a, profil, &dims, &FichiersPoses::default());
        assert!(
            !avant.defauts.is_empty(),
            "le cas doit avoir quelque chose à dire"
        );

        let (basculee, _) = crate::bascule::bascule(&a, Size { w: 297.0, h: 210.0 }, &dims, profil);
        let apres = check(&basculee, profil, &dims, &FichiersPoses::default());

        // Same defects, matched by what they are and where they are.
        let identite = |r: &PrevolReport| {
            r.defauts
                .iter()
                .map(|d| (d.regle, d.bloquant, d.planche, d.case_idx, d.src.clone()))
                .collect::<Vec<_>>()
        };
        assert_eq!(identite(&avant), identite(&apres));
        assert_eq!(avant.bloquants, apres.bloquants);
        assert_eq!(avant.avertissements, apres.avertissements);
        assert_eq!(avant.ok, apres.ok);
        assert_eq!(avant.notes, apres.notes);

        // The whole fiche, compared as data, with the legitimate moves
        // asserted then masked. There are two, and both follow the page:
        // a bascule changes the page, and the cover sheet is built around
        // it, so a sheet that did **not** move would be the bug.
        let mut fa = serde_json::to_value(&avant.fiche).unwrap();
        let mut fp = serde_json::to_value(&apres.fiche).unwrap();
        for champ in ["format_page_mm", "feuille_couverture_mm"] {
            assert_ne!(fa[champ], fp[champ], "{champ}");
            fa[champ] = serde_json::Value::Null;
            fp[champ] = serde_json::Value::Null;
        }
        assert_eq!(fa, fp);
    }

    /// La zone sûre avertit et ne bloque plus, et c'est la mesure qui l'a
    /// décidé : la ligne de base d'une légende vient de la marge du format,
    /// aucune main ne la déplace, et la règle refusait donc tout album légendé
    /// chez deux fournisseurs sur quatre. Depuis, la légende de planche garde les
    /// 10 mm de Peecho et de Prodigi ; Lulu en demande 12,7. Ce qui bloque est ce que la coupe
    /// traverse ; ce qu'un imprimeur préfère voir plus loin du bord s'écrit et
    /// se lit — les trois chiffres vont du simple au double.
    #[test]
    fn la_zone_sure_avertit_au_lieu_de_bloquer() {
        let mut a = album_de(24, 3.0);
        // Toutes sauf la première, dont la page de gauche porte le faux-titre
        // dans un vrai livre : une légende y tomberait à gauche, et c'est
        // l'imposition qui le refuse, pas la zone sûre.
        for s in &mut a.spreads[1..] {
            s.caption = Some("une légende comme il y en a dans tout album".into());
        }
        let dims: HashMap<String, (u32, u32)> = (0..24)
            .map(|i| (format!("{i}.jpg"), (5000u32, 5000u32)))
            .collect();

        // Lulu garde 12,7 mm, la légende passe à 10 : il le dit, et il livre.
        let r = check(
            &a,
            PrinterProfile::par_id("lulu").unwrap(),
            &dims,
            &FichiersPoses::default(),
        );
        let zs: Vec<&Defaut> = r
            .defauts
            .iter()
            .filter(|d| d.regle == "zone_sure")
            .collect();
        assert_eq!(zs.len(), 23, "une par planche légendée : {:?}", r.defauts);
        assert!(zs.iter().all(|d| !d.bloquant));
        // Lulu ne refuse que l'espace de couleur, qui n'a rien à voir.
        assert!(
            r.defauts.iter().all(|d| !d.bloquant || d.regle == "espace"),
            "un album légendé reste livrable : {:?}",
            r.defauts
        );

        // Et le remède ne promet pas ce qu'il ne peut pas tenir : raccourcir
        // la légende d'une planche ne la déplace pas.
        assert!(!zs[0].remede.contains("raccourcissez"), "{}", zs[0].remede);
        assert!(zs[0].remede.contains("marge du format"), "{}", zs[0].remede);

        // Peecho et Prodigi demandent 10 mm, et la légende tombe exactement
        // dessus ; le relieur, 7. Rien à dire, et rien qui ait été tu.
        for profil in [
            PrinterProfile::par_id("peecho").unwrap(),
            PrinterProfile::par_id("prodigi").unwrap(),
            crate::printer::relieur(),
        ] {
            let r = check(&a, profil, &dims, &FichiersPoses::default());
            assert!(
                !r.defauts.iter().any(|d| d.regle == "zone_sure"),
                "{} : {:?}",
                profil.nom,
                r.defauts
            );
        }
    }

    /// **Une légende imprimée sous la coupe bloque, comme tout texte qui sort du
    /// papier** : sous une pleine page, celle qu'on tape tombe 6,4 mm trop bas et
    /// disparaissait du livre sur un simple avertissement. Entière sur le papier,
    /// même tout près de la coupe, elle avertit seulement.
    #[test]
    fn une_legende_hors_du_papier_est_bloquante() {
        let dims: HashMap<String, (u32, u32)> = (0..24)
            .map(|i| (format!("{i}.jpg"), (5000u32, 5000u32)))
            .collect();
        let trouve_chez = |id: &str, gabarit: &str, photo: Option<&str>, planche: Option<&str>| {
            let mut a = album_de(24, 3.0);
            a.spreads[3].template = gabarit.into();
            a.spreads[3].slots.truncate(1);
            a.spreads[3].slots[0].caption = photo.map(Into::into);
            a.spreads[3].caption = planche.map(Into::into);
            let profil = PrinterProfile::par_id(id).unwrap();
            check(&a, profil, &dims, &FichiersPoses::default())
                .defauts
                .into_iter()
                .filter(|d| ["zone_sure", "legende_coupee"].contains(&d.regle))
                .map(|d| (d.regle, d.bloquant, d.planche, d.case_idx))
                .collect::<Vec<_>>()
        };
        let trouve = |gabarit: &str, photo, planche| trouve_chez("peecho", gabarit, photo, planche);
        let coupee = ("legende_coupee", true, Some(4), Some(0));
        let pres = ("zone_sure", false, Some(4), None);
        assert_eq!(trouve("full1", Some("Calvi"), None), [coupee]);
        assert_eq!(trouve("full1", None, None), []);
        // À 4,6 mm sous sa photo ; à 7 mm pour celle de la planche, descendue
        // sous une photo qui occupe les 10 mm, ou posée dans la bande du gabarit.
        assert_eq!(trouve("g_v_p_b8_verso", Some("Calvi"), None), [pres]);
        assert_eq!(trouve("duo_etroit", None, Some("Calvi")), [pres]);
        assert_eq!(trouve("g_v_p_b8_verso", None, Some("Calvi")), [pres]);
        // La coupée ne tait pas l'autre, et n'est pas dite deux fois.
        let deux = trouve_chez("lulu", "full1", Some("Calvi"), Some("Corse"));
        assert!(deux.contains(&coupee) && deux.contains(&pres), "{deux:?}");
        assert_eq!(deux.len(), 2);
    }

    /// Une légende de photo se mesure à sa propre ligne de base, plus à
    /// l'ancre du chapitre que la planche ne porte pas (1.2-b) : la mention
    /// d'une case, sous la case.
    #[test]
    fn la_zone_sure_mesure_la_legende_de_la_photo_a_sa_place() {
        let mut a = album_de(24, 3.0);
        for s in &mut a.spreads[1..] {
            s.slots[0].mention = Some("Calvi, 27 octobre 2013".into());
        }
        let dims: HashMap<String, (u32, u32)> = (0..24)
            .map(|i| (format!("{i}.jpg"), (5000u32, 5000u32)))
            .collect();
        let g = pdf::geometry(&a);
        let sc = scene::Scene::of(&a.spreads[1], &g);
        let at = sc
            .objects
            .iter()
            .find_map(|o| match &o.role {
                scene::Role::PhotoCaption { at, .. } => Some(*at),
                _ => None,
            })
            .expect("la mention s'imprime sous la case");
        let d = distance_au_rognage(at.x, at.y, &g, a.bleed_mm);
        assert!(
            (d - 7.0).abs() > 0.5,
            "la case n'est pas l'ancre du chapitre : {d}"
        );

        let lulu = PrinterProfile::par_id("lulu").unwrap();
        let r = check(&a, lulu, &dims, &FichiersPoses::default());
        let zs: Vec<&Defaut> = r
            .defauts
            .iter()
            .filter(|d| d.regle == "zone_sure")
            .collect();
        assert_eq!(
            zs.len(),
            usize::from(d < lulu.safe_mm) * 23,
            "{:?}",
            r.defauts
        );
        if let Some(z) = zs.first() {
            assert!(z.cause.contains(&format!("{d:.1} mm")), "{}", z.cause);
            // Celle-là suit sa case : un autre gabarit la déplace, et le dit.
            assert!(z.remede.contains("changez de gabarit"), "{}", z.remede);
        }
        let prodigi = PrinterProfile::par_id("prodigi").unwrap();
        let r = check(&a, prodigi, &dims, &FichiersPoses::default());
        let n = r.defauts.iter().filter(|d| d.regle == "zone_sure").count();
        assert_eq!(n, usize::from(d < prodigi.safe_mm) * 23, "{:?}", r.defauts);
    }

    /// La photo de couverture se mesure sur la surface que ce fournisseur
    /// reçoit, fond perdu compris, et un manque avertit sans bloquer.
    #[test]
    fn la_couverture_se_mesure_sur_la_feuille_du_fournisseur() {
        let mut a = album_de(24, 3.0);
        a.cover = Some(crate::model::Cover {
            title: "t".into(),
            subtitle: String::new(),
            photo: Some(Slot::new("couv.jpg".into(), [0.5, 0.5])),
            back_text: String::new(),
            fond: None,
            ..Default::default()
        });
        let mut dims: HashMap<String, (u32, u32)> = (0..24)
            .map(|i| (format!("{i}.jpg"), (5000u32, 5000u32)))
            .collect();
        dims.insert("couv.jpg".into(), (2200, 2400));
        let cp = crate::printer::relieur();
        let couv = |r: &PrevolReport| -> Option<String> {
            r.defauts
                .iter()
                .find(|d| d.regle == "couverture_resolution")
                .map(|d| d.cause.clone())
        };
        assert!(couv(&check(&a, cp, &dims, &FichiersPoses::default())).is_none());

        // 2000 px : sous les 250 ppi.
        dims.insert("couv.jpg".into(), (2000, 2200));
        let d = couv(&check(&a, cp, &dims, &FichiersPoses::default())).expect("trop peu de pixels");
        assert!(d.contains("213 × 216"), "{d}");
        assert!(check(&a, cp, &dims, &FichiersPoses::default())
            .defauts
            .iter()
            .any(|d| d.regle == "couverture_resolution" && !d.bloquant));

        // Une couverture sans photo ne se mesure pas, et un album sans
        // couverture non plus.
        a.cover.as_mut().unwrap().photo = None;
        assert!(couv(&check(&a, cp, &dims, &FichiersPoses::default())).is_none());
        a.cover = None;
        assert!(couv(&check(&a, cp, &dims, &FichiersPoses::default())).is_none());
    }

    /// Un dos trop mince ne porte pas de titre, et le prévol le dit au lieu de
    /// laisser partir une tranche nue que personne n'a choisie. Ce n'est pas
    /// un défaut du fichier : c'est un livre trop fin, donc un avertissement.
    #[test]
    fn un_dos_trop_mince_sort_nu_et_le_dit() {
        let dims: HashMap<String, (u32, u32)> = (0..24)
            .map(|i| (format!("{i}.jpg"), (5000u32, 5000u32)))
            .collect();
        let cp = crate::printer::relieur();
        let nu = |n: usize| -> Option<Defaut> {
            let mut r = check(&album_de(n, 3.0), cp, &dims, &FichiersPoses::default());
            let i = r.defauts.iter().position(|d| d.regle == "dos_nu")?;
            Some(r.defauts.remove(i))
        };

        // 12 planches : 24 pages, leur minimum, et un dos de 7,62 mm.
        let d = nu(12).expect("un dos de 7,6 mm ne porte rien");
        assert!(!d.bloquant, "un dos nu est un livre légitime");
        assert!(d.cause.contains("7.6"), "{}", d.cause);

        // 24 planches : 9,24 mm, le titre tient.
        assert!(nu(24).is_none());

        // Chez qui fabrique le dos mais en donne l'épaisseur, l'avertissement
        // suit les relevés de son livre : 54 pages chez Peecho en carré 21.
        let pe = PrinterProfile::par_id("peecho").unwrap();
        let nu_pe = |p: &'static PrinterProfile, n: usize| {
            check(&album_de(n, 3.0), p, &dims, &FichiersPoses::default())
                .defauts
                .into_iter()
                .find(|d| d.regle == "dos_nu")
        };
        assert!(nu_pe(pe, 26).is_none(), "54 pages");
        let d = nu_pe(pe, 25).expect("52 pages, 6,76 mm");
        assert!(!d.bloquant && d.cause.contains("6.8"), "{}", d.cause);
        let mut mince = pe.clone();
        mince.dos_mesure = Some(crate::printer::DosMesure {
            points: &[(20, 7.0), (24, 8.0)],
            titre_min_mm: 8.0,
        });
        let mince: &PrinterProfile = Box::leak(Box::new(mince));
        let d = nu_pe(mince, 9).expect("20 pages, 7 mm");
        assert!(!d.bloquant && d.cause.contains("7.0"), "{}", d.cause);
        assert!(nu_pe(mince, 11).is_none());

        // Et la question ne se pose pas chez qui n'en dit rien.
        let r = check(
            &album_de(12, 0.0),
            PrinterProfile::par_id("prodigi").unwrap(),
            &dims,
            &FichiersPoses::default(),
        );
        assert!(
            !r.defauts.iter().any(|d| d.regle == "dos_nu"),
            "{:?}",
            r.defauts
        );
    }

    /// The spec sheet carries what a printer asks on the phone.
    #[test]
    fn the_sheet_answers_the_printers_questions() {
        let a = album_de(24, 3.0);
        let dims: HashMap<String, (u32, u32)> = (0..24)
            .map(|i| (format!("{i}.jpg"), (5000u32, 5000u32)))
            .collect();
        let r = check(
            &a,
            crate::printer::relieur(),
            &dims,
            &FichiersPoses::default(),
        );
        let f = &r.fiche;
        assert_eq!(f.format_page_mm, [210.0, 210.0]);
        assert_eq!(f.pages_interieur, 48);
        assert_eq!(f.fichiers, Fichiers::Deux);
        assert_eq!(f.output_intent, "sRGB IEC61966-2.1");
        assert!(f.dos_mm.is_some());
        // De quelle taille est la feuille de couverture ?
        let dos = f.dos_mm.unwrap();
        assert_eq!(
            f.feuille_couverture_mm,
            Some([210.0 * 2.0 + dos + 3.0 * 2.0, 210.0 + 3.0 * 2.0])
        );
        // Et personne ne la donne à qui fabrique la sienne.
        let r = check(
            &a,
            PrinterProfile::par_id("prodigi").unwrap(),
            &dims,
            &FichiersPoses::default(),
        );
        assert_eq!(r.fiche.feuille_couverture_mm, None);
        // A provisional profile never travels without its reservations.
        assert!(!r.reserves.is_empty());
    }
    /// L'incident du 08/09, rejoué. La couverture posée dans le dossier de
    /// commande était le rendu `generique` — 426 × 216, sans dos, sans rempli
    /// — pendant que la fiche annonçait celle d'un autre imprimeur. Le prévol
    /// disait `ok: true` : il mesurait l'album contre un profil et n'avait
    /// jamais regardé les fichiers posés à côté. Quarante-quatre octets
    /// séparaient la bonne feuille de la mauvaise, sous le même nom.
    #[test]
    fn une_couverture_rendue_pour_un_autre_profil_est_bloquante() {
        let mut a = album_de(48, 3.0);
        // La photo de `album_de` reste : une couverture sans photo bloque
        // depuis K-s1 (`couverture_vide`), et ce test regarde la géométrie.
        a.cover.as_mut().unwrap().title = "Corse".into();
        let dims: HashMap<String, (u32, u32)> = (0..48)
            .map(|i| (format!("{i}.jpg"), (5000u32, 5000u32)))
            .collect();
        let cp = crate::printer::relieur();
        let gen = PrinterProfile::par_id("generique").unwrap();

        // La feuille que `--cover --profil generique` pose : deux panneaux et
        // pas de dos, là où le relieur en attend un.
        let mauvaise = cover::geometry(&a, gen);
        let bonne = cover::geometry(&a, cp);
        assert!(
            (mauvaise.media_w - 426.0).abs() < 0.01,
            "{}",
            mauvaise.media_w
        );
        assert!(
            (mauvaise.media_h - 216.0).abs() < 0.01,
            "{}",
            mauvaise.media_h
        );
        assert!((bonne.media_w - 438.48).abs() < 0.01, "{}", bonne.media_w);
        assert!((bonne.media_h - 216.0).abs() < 0.01, "{}", bonne.media_h);

        let poses = FichiersPoses {
            manifeste: Manifeste::default(),
            interieur: None,
            couverture: pose(vec![[mauvaise.media_w, mauvaise.media_h]]),
        };
        let r = check(&a, cp, &dims, &poses);
        let d: Vec<&Defaut> = r
            .defauts
            .iter()
            .filter(|d| d.regle == "fichier_couverture")
            .collect();
        assert_eq!(d.len(), 1, "défauts : {:?}", r.defauts);
        assert!(d[0].bloquant);
        assert!(!r.ok);
        // Les deux cotes, celle du fichier et celle attendue : sans les deux,
        // personne ne sait laquelle des deux feuilles il tient.
        assert!(d[0].cause.contains("426.00 × 216.00"), "{}", d[0].cause);
        assert!(d[0].cause.contains("438.48 × 216.00"), "{}", d[0].cause);
        // Et le remède nomme la commande qui répare.
        assert!(
            d[0].remede.contains("--cover --profil relieur"),
            "{}",
            d[0].remede
        );

        // La bonne feuille au même endroit : plus rien à dire.
        let poses = FichiersPoses {
            manifeste: Manifeste::default(),
            interieur: None,
            couverture: pose(vec![[bonne.media_w, bonne.media_h]]),
        };
        let r = check(&a, cp, &dims, &poses);
        assert!(r.ok, "défauts : {:?}", r.defauts);
        assert_eq!(r.defauts.len(), 0, "{:?}", r.defauts);

        // Et sans aucun fichier posé, la règle se tait : la plupart des albums
        // n'ont jamais été exportés, et le prévol tourne dans l'app à tout
        // moment. La fiche, elle, est celle d'aujourd'hui.
        let r = check(&a, cp, &dims, &FichiersPoses::default());
        assert!(r.ok, "{:?}", r.defauts);
        assert_eq!(r.defauts.len(), 0, "{:?}", r.defauts);
        assert_eq!(
            r.fiche.feuille_couverture_mm,
            Some([bonne.media_w, bonne.media_h])
        );
    }

    /// Le compte de pages attendu se **calcule**, il ne se lit pas dans
    /// `pages_fichier` : celui-là est le compte déclaré à la commande, qui
    /// vaut 96 chez Lulu pour un fichier de 48 planches doubles. Brancher la
    /// fiche ici rougirait sur un fichier juste.
    #[test]
    fn le_compte_de_pages_attendu_se_calcule_et_non_se_declare() {
        let a = album_de(48, 3.0);
        let dims: HashMap<String, (u32, u32)> = (0..48)
            .map(|i| (format!("{i}.jpg"), (5000u32, 5000u32)))
            .collect();
        let cp = crate::printer::relieur();
        let lu = PrinterProfile::par_id("lulu").unwrap();

        // Une planche double de 426 × 216 : le fichier que Lulu attend.
        let g = pdf::geometry(&a);
        let doubles = FichiersPoses {
            interieur: pose(vec![[g.media_w, g.media_h]; 48]),
            ..Default::default()
        };

        // Chez le relieur, qui coupe page par page, il en faut 96.
        let r = check(&a, cp, &dims, &doubles);
        let d: Vec<&Defaut> = r
            .defauts
            .iter()
            .filter(|d| d.regle == "fichier_interieur")
            .collect();
        assert_eq!(d.len(), 1, "défauts : {:?}", r.defauts);
        assert!(d[0].bloquant);
        assert!(d[0].cause.contains("48 page"), "{}", d[0].cause);
        assert!(d[0].cause.contains("96"), "{}", d[0].cause);
        assert!(
            d[0].remede.contains("--print --profil relieur"),
            "{}",
            d[0].remede
        );

        // Chez Lulu, le même fichier de 48 pages est le bon, alors même que sa
        // fiche en déclare 96 à la commande.
        let r = check(&a, lu, &dims, &doubles);
        assert_eq!(r.fiche.pages_fichier, 96);
        assert!(
            !r.defauts.iter().any(|d| d.regle == "fichier_interieur"),
            "{:?}",
            r.defauts
        );

        // Et le fichier de pages simples est le bon chez le relieur : 96
        // pages de 213 × 216.
        let p = imposition::page_simple(&a, imposition::Cote::Droite);
        assert!((p.media_w - 213.0).abs() < 0.01, "{}", p.media_w);
        let simples = FichiersPoses {
            interieur: pose(vec![[p.media_w, p.media_h]; 96]),
            ..Default::default()
        };
        let r = check(&a, cp, &dims, &simples);
        assert!(
            !r.defauts.iter().any(|d| d.regle == "fichier_interieur"),
            "{:?}",
            r.defauts
        );

        // Une page qui sort du lot est le symptôme qu'on cherche.
        let mut pages = vec![[p.media_w, p.media_h]; 96];
        pages[40] = [g.media_w, g.media_h];
        let r = check(
            &a,
            cp,
            &dims,
            &FichiersPoses {
                interieur: pose(pages),
                ..Default::default()
            },
        );
        let d = r
            .defauts
            .iter()
            .find(|d| d.regle == "fichier_interieur")
            .unwrap();
        assert!(d.bloquant);
        assert!(d.cause.contains("page 41"), "{}", d.cause);
    }

    /// Chez Peecho : ses formats, une couverture à montrer, et rien sous
    /// les codes qu'il imprime en bas de la quatrième.
    #[test]
    fn peecho_garde_ses_codes_et_ses_formats() {
        use crate::model::{PhotoQuatrieme, PositionQuatrieme, Slot, TailleQuatrieme};
        let mut dims: HashMap<String, (u32, u32)> = (0..24)
            .map(|i| (format!("{i}.jpg"), (5000u32, 5000u32)))
            .collect();
        dims.insert("couverture.jpg".into(), (6000, 6000));
        dims.insert("dos.jpg".into(), (6000, 6000));
        let pe = PrinterProfile::par_id("peecho").unwrap();
        let toutes = |a: &Album, p, bloquant| -> Vec<&'static str> {
            check(a, p, &dims, &FichiersPoses::default())
                .defauts
                .into_iter()
                .filter(|d| d.bloquant == bloquant)
                .map(|d| d.regle)
                .collect()
        };
        let regles = |a: &Album, p| toutes(a, p, true);
        let mut a = album_de(24, 3.0);
        let photo = |position| {
            Some(PhotoQuatrieme {
                photo: Slot::new("dos.jpg".into(), [0.5, 0.5]),
                position,
                taille: TailleQuatrieme::Grande,
            })
        };
        a.cover.as_mut().unwrap().back_photo = photo(PositionQuatrieme::Haut);
        assert!(regles(&a, pe).is_empty(), "{:?}", regles(&a, pe));

        let mut bas = a.clone();
        bas.cover.as_mut().unwrap().back_photo = photo(PositionQuatrieme::Bas);
        assert!(regles(&bas, pe).is_empty(), "une photo reste possible");
        assert!(toutes(&bas, pe, false).contains(&"quatrieme_codes_photo"));
        let cp = crate::printer::relieur();
        assert!(!toutes(&bas, cp, false).contains(&"quatrieme_codes_photo"));

        // Le texte par défaut, centré dans la page, reste loin des coins ; un
        // long texte descend dessous, et lui bute.
        let mut texte = album_de(24, 3.0);
        let c = texte.cover.as_mut().unwrap();
        c.back_photo = None;
        c.back_text = "Trois semaines sur le sentier, puis la mer.".into();
        assert!(regles(&texte, pe).is_empty());
        texte.cover.as_mut().unwrap().back_text =
            "Trois semaines sur le sentier, puis la mer. ".repeat(100);
        assert!(regles(&texte, pe).contains(&"quatrieme_codes"));
        assert!(!regles(&texte, cp).contains(&"quatrieme_codes"));

        let mut ferme = a.clone();
        ferme.trim_mm = crate::model::Size { w: 300.0, h: 300.0 };
        let r = check(&ferme, pe, &dims, &FichiersPoses::default());
        assert!(!r.ok, "un format fermé bute");

        let mut nue = a.clone();
        nue.cover = None;
        assert!(regles(&nue, pe).contains(&"couverture_vide"));
    }

    /// La couverture ne se contrôle que chez qui en attend une. Chez un
    /// fournisseur qui relie un seul fichier, elle voyage **dans** l'intérieur
    /// et `album-cover.pdf` n'est qu'un sous-produit que personne n'envoie :
    /// refuser dessus refuserait un fichier dont la livraison ne veut pas.
    #[test]
    fn la_couverture_ne_se_controle_que_chez_qui_en_attend_une() {
        let a = album_de(24, 3.0);
        let dims: HashMap<String, (u32, u32)> = (0..24)
            .map(|i| (format!("{i}.jpg"), (5000u32, 5000u32)))
            .collect();
        let pr = PrinterProfile::par_id("prodigi").unwrap();
        assert_eq!(pr.fichiers, Fichiers::Un);

        let poses = FichiersPoses {
            manifeste: Manifeste::default(),
            interieur: None,
            couverture: pose(vec![[1.0, 1.0], [2.0, 2.0], [3.0, 3.0]]),
            ..Default::default()
        };
        let r = check(&a, pr, &dims, &poses);
        assert!(
            !r.defauts.iter().any(|d| d.regle == "fichier_couverture"),
            "{:?}",
            r.defauts
        );

        // Et l'intérieur de ce fournisseur-là porte ses deux feuillets de
        // couverture : 48 pages de livre et 50 dans le fichier.
        let p = imposition::page_simple(&a, imposition::Cote::Droite);
        let feuillet = cover::page_geometry(&a, pr, cover::Face::Premiere);
        let mut pages = vec![[feuillet.media_w, feuillet.media_h]];
        pages.extend(std::iter::repeat([p.media_w, p.media_h]).take(48));
        pages.push([feuillet.media_w, feuillet.media_h]);
        let r = check(
            &a,
            pr,
            &dims,
            &FichiersPoses {
                interieur: pose(pages),
                ..Default::default()
            },
        );
        assert_eq!(r.fiche.pages_fichier, 50);
        assert!(
            !r.defauts.iter().any(|d| d.regle == "fichier_interieur"),
            "{:?}",
            r.defauts
        );
    }

    /// L'aperçu de la couverture a son propre nom, et le prévol ne le
    /// regarde jamais : un aperçu n'est pas ce qu'on envoie.
    ///
    /// `render_cover_preview` écrivait `album-cover.pdf`, le nom de la
    /// livraison, au profil de l'aperçu. Prévisualiser sous un profil, en
    /// changer, puis préflighter sans re-prévisualiser affichait donc un
    /// bloquant sur un fichier que personne n'avait demandé à exporter.
    ///
    /// La même feuille sous le nom de la livraison bloque, et c'est elle qui
    /// rend ce test mordant : sans elle, un lecteur qui cesserait de lire quoi
    /// que ce soit passerait pour juste.
    #[test]
    fn l_apercu_de_la_couverture_n_est_jamais_juge() {
        let dir =
            std::env::temp_dir().join(format!("booklibre-prevol-apercu-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        // Une feuille d'une géométrie qui n'est celle d'aucun profil.
        let apercu = dir.join("album-cover.apercu.pdf");
        pdf_d_une_page(&apercu, 999.0, 999.0);

        let a = album_de(24, 3.0);
        let dims: HashMap<String, (u32, u32)> = (0..24)
            .map(|i| (format!("{i}.jpg"), (5000u32, 5000u32)))
            .collect();
        let cp = crate::printer::relieur();
        assert_eq!(cp.fichiers, Fichiers::Deux);

        let poses = FichiersPoses::lire(&dir);
        assert!(poses.couverture.is_none(), "{:?}", poses.couverture);
        let r = check(&a, cp, &dims, &poses);
        assert!(
            !r.defauts.iter().any(|d| d.regle == "fichier_couverture"),
            "{:?}",
            r.defauts
        );

        // La même feuille sous le nom de la livraison, et la règle mord.
        fs::rename(&apercu, dir.join("album-cover.pdf")).unwrap();
        let poses = FichiersPoses::lire(&dir);
        assert!(
            matches!(
                &poses.couverture,
                Some(Pose {
                    lecture: Lecture::Pages(_),
                    ..
                })
            ),
            "{:?}",
            poses.couverture
        );
        let r = check(&a, cp, &dims, &poses);
        let d = r
            .defauts
            .iter()
            .find(|d| d.regle == "fichier_couverture")
            .unwrap();
        assert!(d.bloquant);
        assert!(d.cause.contains("999.00"), "{}", d.cause);

        let _ = fs::remove_dir_all(&dir);
    }

    /// Un PDF d'une page, d'une géométrie choisie, écrit sur le disque : de
    /// quoi donner au lecteur du prévol un fichier qu'il lit vraiment.
    fn pdf_d_une_page(path: &Path, w_mm: f64, h_mm: f64) {
        use lopdf::{dictionary, Document, Object};
        const MM_PT: f64 = 72.0 / 25.4;
        let mut doc = Document::with_version("1.6");
        let pages_id = doc.new_object_id();
        let page_id = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "MediaBox" => Object::Array(vec![
                0.0f32.into(),
                0.0f32.into(),
                ((w_mm * MM_PT) as f32).into(),
                ((h_mm * MM_PT) as f32).into(),
            ]),
        });
        doc.objects.insert(
            pages_id,
            Object::Dictionary(dictionary! {
                "Type" => "Pages",
                "Kids" => Object::Array(vec![page_id.into()]),
                "Count" => 1,
            }),
        );
        let catalog = doc.add_object(dictionary! {
            "Type" => "Catalog",
            "Pages" => pages_id,
        });
        doc.trailer.set("Root", catalog);
        doc.save(path).unwrap();
    }

    /// Un intérieur composé pour ce profil-ci, tel que l'export le pose : la
    /// règle de géométrie n'a rien à en dire, et c'est exactement le fichier
    /// sur lequel le manifeste est le seul témoin.
    fn interieur_juste(album: &Album, profil: &'static PrinterProfile) -> Vec<[f64; 2]> {
        pages_attendues(album, profil, &pdf::geometry(album))
    }

    fn note(fichier: &str, profil: &str, album: &str, octets: u64) -> Manifeste {
        Manifeste {
            artefacts: vec![Artefact {
                fichier: fichier.into(),
                profil: profil.into(),
                album: album.into(),
                octets,
                date: "2026-09-08T12:00:00+02:00".into(),
            }],
        }
    }

    fn dims_de(n: usize) -> HashMap<String, (u32, u32)> {
        (0..n)
            .map(|i| (format!("{i}.jpg"), (5000u32, 5000u32)))
            .collect()
    }

    /// Le fichier a la bonne géométrie et sort du mauvais imprimeur.
    ///
    /// C'est le cas que la géométrie ne peut pas voir : deux fournisseurs
    /// peuvent demander la même page, et alors seul le manifeste sait pour
    /// lequel des deux ce PDF a été rendu. Bloquant, parce que ce n'est pas
    /// une préférence de fournisseur — c'est envoyer le mauvais livre.
    #[test]
    fn un_fichier_rendu_pour_un_autre_imprimeur_est_bloquant() {
        let a = album_de(24, 3.0);
        let dims = dims_de(24);
        let cp = crate::printer::relieur();
        let empreinte = crate::export::empreinte_album(&a);

        let poses = FichiersPoses {
            interieur: Some(Pose {
                lecture: Lecture::Pages(interieur_juste(&a, cp)),
                octets: 4242,
            }),
            couverture: None,
            manifeste: note(LIVRAISON_INTERIEUR, "generique", &empreinte, 4242),
        };
        let r = check(&a, cp, &dims, &poses);
        // La géométrie, elle, n'a rien à dire de ce fichier : c'est bien le
        // manifeste, et lui seul, qui parle.
        assert!(
            !r.defauts.iter().any(|d| d.regle == "fichier_interieur"),
            "{:?}",
            r.defauts
        );
        let d: Vec<&Defaut> = r
            .defauts
            .iter()
            .filter(|d| d.regle == "fichier_profil")
            .collect();
        assert_eq!(d.len(), 1, "défauts : {:?}", r.defauts);
        assert!(d[0].bloquant);
        assert!(!r.ok);
        // Les deux noms, sinon personne ne sait lequel des deux refaire.
        assert!(d[0].cause.contains("generique"), "{}", d[0].cause);
        assert!(d[0].cause.contains("relieur"), "{}", d[0].cause);
        assert!(
            d[0].remede.contains("--print --profil relieur"),
            "{}",
            d[0].remede
        );

        // Le manifeste qui dit vrai : plus rien.
        let poses = FichiersPoses {
            interieur: Some(Pose {
                lecture: Lecture::Pages(interieur_juste(&a, cp)),
                octets: 4242,
            }),
            couverture: None,
            manifeste: note(LIVRAISON_INTERIEUR, "relieur", &empreinte, 4242),
        };
        let r = check(&a, cp, &dims, &poses);
        assert!(r.ok, "{:?}", r.defauts);
        assert_eq!(r.defauts.len(), 0, "{:?}", r.defauts);

        // Et sans manifeste, le prévol de #33 ne bouge pas d'un défaut : un
        // export d'avant ce module ne devient pas suspect en vieillissant.
        let poses = FichiersPoses {
            interieur: Some(Pose {
                lecture: Lecture::Pages(interieur_juste(&a, cp)),
                octets: 4242,
            }),
            ..Default::default()
        };
        let r = check(&a, cp, &dims, &poses);
        assert!(r.ok, "{:?}", r.defauts);
        assert_eq!(r.defauts.len(), 0, "{:?}", r.defauts);
    }

    /// L'angle mort que ce module ferme : un fichier **juste de géométrie et
    /// vieux de contenu**. Même format, mêmes pages, la légende d'avant.
    ///
    /// Avant le manifeste, ce fichier-là passait vert et la presse imprimait
    /// le livre d'hier. Aucune règle de géométrie ne pouvait le voir, parce
    /// qu'une légende ne déplace pas un `MediaBox`.
    #[test]
    fn un_fichier_rendu_avant_une_retouche_est_perime() {
        let a = album_de(24, 3.0);
        let dims = dims_de(24);
        let cp = crate::printer::relieur();
        let empreinte = crate::export::empreinte_album(&a);
        let pages = interieur_juste(&a, cp);

        // La légende qu'on vient d'écrire, après le rendu.
        let mut apres = a.clone();
        apres.spreads[3].slots[0].caption = Some("Bonifacio, le matin".into());

        let poses = FichiersPoses {
            interieur: Some(Pose {
                lecture: Lecture::Pages(pages.clone()),
                octets: 4242,
            }),
            couverture: None,
            manifeste: note(LIVRAISON_INTERIEUR, "relieur", &empreinte, 4242),
        };
        let r = check(&apres, cp, &dims, &poses);
        assert!(
            !r.defauts.iter().any(|d| d.regle == "fichier_interieur"),
            "une légende ne déplace aucun MediaBox : {:?}",
            r.defauts
        );
        let d: Vec<&Defaut> = r
            .defauts
            .iter()
            .filter(|d| d.regle == "fichier_perime")
            .collect();
        assert_eq!(d.len(), 1, "défauts : {:?}", r.defauts);
        assert!(d[0].bloquant);
        assert!(!r.ok);
        // Les deux empreintes, celle du rendu et celle d'aujourd'hui.
        assert!(d[0].cause.contains(&empreinte), "{}", d[0].cause);
        assert!(
            d[0].cause.contains(&crate::export::empreinte_album(&apres)),
            "{}",
            d[0].cause
        );
        assert!(
            d[0].remede.contains("--print --profil relieur"),
            "{}",
            d[0].remede
        );

        // Le même album, non retouché : le manifeste dit vrai et se tait.
        let r = check(&a, cp, &dims, &poses);
        assert!(r.ok, "{:?}", r.defauts);

        // Un fichier remplacé depuis le rendu : la taille suffit à le dire, et
        // c'est tout ce que `octets` est là pour attraper.
        let poses = FichiersPoses {
            interieur: Some(Pose {
                lecture: Lecture::Pages(pages),
                octets: 4243,
            }),
            couverture: None,
            manifeste: note(LIVRAISON_INTERIEUR, "relieur", &empreinte, 4242),
        };
        let r = check(&a, cp, &dims, &poses);
        let d = r
            .defauts
            .iter()
            .find(|d| d.regle == "fichier_perime")
            .unwrap();
        assert!(d.bloquant);
        assert!(
            d.cause.contains("4243") && d.cause.contains("4242"),
            "{}",
            d.cause
        );

        // Un manifeste d'une autre version, au profil que celle-ci ne connaît
        // pas : le fichier se refait, et la phrase ne répète pas l'identifiant.
        let poses = FichiersPoses {
            interieur: Some(Pose {
                lecture: Lecture::Pages(interieur_juste(&a, cp)),
                octets: 7,
            }),
            couverture: None,
            manifeste: note(LIVRAISON_INTERIEUR, "imprimeur-parti", &empreinte, 7),
        };
        let r = check(&a, cp, &dims, &poses);
        let d = r
            .defauts
            .iter()
            .find(|d| d.regle == "fichier_profil")
            .unwrap();
        assert!(d.bloquant);
        assert_eq!(d.phrase.cause, "fichier_profil.inconnu");
        assert!(!serde_json::to_string(d)
            .unwrap()
            .contains("imprimeur-parti"));

        // Une entrée au manifeste sans le fichier qu'elle décrit ne dit rien :
        // il n'y a rien à envoyer, donc rien à refuser.
        let poses = FichiersPoses {
            manifeste: note(LIVRAISON_INTERIEUR, "generique", "0", 1),
            ..Default::default()
        };
        let r = check(&a, cp, &dims, &poses);
        assert!(r.ok, "{:?}", r.defauts);
        assert_eq!(r.defauts.len(), 0, "{:?}", r.defauts);
    }

    /// La couverture est jugée là où elle est livrée, et le manifeste suit la
    /// même frontière que la géométrie : chez qui relie un seul fichier,
    /// `album-cover.pdf` est un sous-produit que personne n'envoie.
    #[test]
    fn le_manifeste_de_la_couverture_suit_la_frontiere_de_la_livraison() {
        let a = album_de(24, 3.0);
        let dims = dims_de(24);
        let cp = crate::printer::relieur();
        let pr = PrinterProfile::par_id("prodigi").unwrap();
        let cg = cover::geometry(&a, cp);
        let empreinte = crate::export::empreinte_album(&a);

        let poses = || FichiersPoses {
            interieur: None,
            couverture: Some(Pose {
                lecture: Lecture::Pages(vec![[cg.media_w, cg.media_h]]),
                octets: 7,
            }),
            manifeste: note(LIVRAISON_COUVERTURE, "generique", &empreinte, 7),
        };

        let r = check(&a, cp, &dims, &poses());
        let d = r
            .defauts
            .iter()
            .find(|d| d.regle == "fichier_profil")
            .unwrap();
        assert!(d.bloquant);
        assert!(d.cause.contains(LIVRAISON_COUVERTURE), "{}", d.cause);
        assert!(
            d.remede.contains("--cover --profil relieur"),
            "{}",
            d.remede
        );

        // Chez Prodigi, la couverture voyage dans l'intérieur : ni la
        // géométrie ni le manifeste ne la jugent.
        let r = check(&a, pr, &dims, &poses());
        assert!(
            !r.defauts.iter().any(|d| d.regle == "fichier_profil"),
            "{:?}",
            r.defauts
        );
    }

    /// Un fichier tronqué se dit, et ne panique jamais. C'est la leçon de
    /// l'analyseur SVG de 6.3 s1 : la personne à qui le module doit un message
    /// clair est celle qui s'apprête à commander.
    #[test]
    fn un_fichier_illisible_se_dit_au_lieu_de_paniquer() {
        let dir =
            std::env::temp_dir().join(format!("booklibre-prevol-fichiers-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        // Rien posé : rien lu, et rien à dire.
        let vide = FichiersPoses::lire(&dir);
        assert!(vide.interieur.is_none() && vide.couverture.is_none());

        fs::write(
            dir.join("album-print.pdf"),
            b"%PDF-1.6\n%\xe2\xe3\xcf\xd3\n1 0 obj",
        )
        .unwrap();
        let poses = FichiersPoses::lire(&dir);
        assert!(
            matches!(
                &poses.interieur,
                Some(Pose {
                    lecture: Lecture::Illisible(_),
                    ..
                })
            ),
            "{:?}",
            poses.interieur
        );

        let a = album_de(24, 3.0);
        let dims: HashMap<String, (u32, u32)> = (0..24)
            .map(|i| (format!("{i}.jpg"), (5000u32, 5000u32)))
            .collect();
        let r = check(&a, crate::printer::relieur(), &dims, &poses);
        let d = r
            .defauts
            .iter()
            .find(|d| d.regle == "fichier_interieur")
            .unwrap();
        assert!(d.bloquant);
        assert!(!r.ok);
        assert!(d.cause.contains("ne se lit pas"), "{}", d.cause);

        let _ = fs::remove_dir_all(&dir);
    }
}
