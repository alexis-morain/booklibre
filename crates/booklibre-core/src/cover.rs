//! The cover, as the printer receives it: one wide sheet, laid flat.
//!
//! Left to right, that is the back cover, the spine, and the front. The
//! interior is a book of double pages; the cover is a single piece of card
//! that wraps around it, so it is its own file with its own geometry and its
//! own bleed.
//!
//! Two things here belong to the printer profile and never to this code. The
//! **spine** exists only when the supplier asks us for it
//! ([`Dos::Calcule`]); Prodigi builds its own and gets a sheet without one.
//! The **bleed** is the profile's, edge by edge, and it is not the interior's:
//! a cover is trimmed on all four sides, so the spine-side value that exists
//! for an interior page has no meaning here.
//!
//! Every measurement below starts at the trim, never at the sheet edge. A
//! title placed 9 mm from the card is not 9 mm from the finished book, and
//! that difference is exactly what the preflight caught on the captions.

#[cfg(test)]
use crate::font;

use crate::model::{Album, Cover};
use crate::pdf::{self, Boxes, PdfWriter, Rect};
use crate::printer::{Fichiers, PrinterProfile, GRAMMAGE_DEFAUT};
use crate::{couleur, meta, print};
use anyhow::{Context, Result};
#[cfg(test)]
use std::fs;
use std::path::{Path, PathBuf};

/// Title size on a 210 mm wide cover, scaled with the format from there.
pub const TITLE_PT_AT_210: f64 = 26.0;
pub const SUBTITLE_PT_AT_210: f64 = 12.0;
pub const BACK_TEXT_PT_AT_210: f64 = 10.5;
const SPINE_PT_AT_210: f64 = 11.0;

/// The title block sits this far in from the trim, as a share of the panel.
/// Same 9 % the cover editor shows, so what is on screen is what prints.
pub const TITLE_INSET: f64 = 0.09;

/// Below this, a spine is a fold and not a surface: nothing is printed on it.
/// Type on a 6 mm spine misses the fold by more than its own height.
pub const SPINE_TEXT_MIN_MM: f64 = 9.0;

/// Line spacing of the back-cover text, in multiples of its size.
const BACK_LEADING: f64 = 1.45;

/// White, for type over a photo, and the hard shadow under it. A blurred
/// halo is a screen effect; on paper it prints as a smudge, so the shadow is
/// one hard offset instead, the same shape the editor now shows.
pub(crate) const PAPER: [f64; 3] = [0.99, 0.97, 0.94];
const SHADOW: [f64; 3] = [0.09, 0.08, 0.06];
const SHADOW_OFFSET: f64 = 0.45;

/// The flat sheet, in millimetres, origin bottom-left of the card.
///
/// `back`, `spine` and `front` are **trim** rectangles: the finished panels,
/// with the bleed already excluded. The sheet around them is what the knife
/// takes off.
#[derive(Debug, Clone)]
pub struct CoverGeometry {
    pub media_w: f64,
    pub media_h: f64,
    /// Bleed actually applied, edge by edge, from the profile.
    pub bleed_ext: f64,
    pub bleed_haut: f64,
    pub bleed_bas: f64,
    pub back: Rect,
    /// Absent when the supplier builds the spine itself.
    pub spine: Option<Rect>,
    pub front: Rect,
    /// Keep-clear distance from the trim, from the profile.
    pub safe: f64,
}

impl CoverGeometry {
    /// The trim rectangle of the whole sheet: `[x0, y0, x1, y1]`.
    pub fn trim(&self) -> [f64; 4] {
        [
            self.bleed_ext,
            self.bleed_bas,
            self.media_w - self.bleed_ext,
            self.media_h - self.bleed_haut,
        ]
    }

    /// Spine width in millimetres, zero when there is none.
    pub fn spine_mm(&self) -> f64 {
        self.spine.as_ref().map_or(0.0, |r| r.w)
    }
}

/// Work out the flat sheet for an album at a supplier.
///
/// The width is the whole point of this function, and the one number the
/// definition of done asks to measure: twice the page, plus the spine the
/// profile computes, plus the bleed on each outer edge.
pub fn geometry(album: &Album, profil: &PrinterProfile) -> CoverGeometry {
    let pages = album.spreads.len() * 2;
    let spine_w = profil.dos_mm(pages, GRAMMAGE_DEFAUT).unwrap_or(0.0);
    let b = &profil.bleed_mm;
    let (ext, haut, bas) = (b.exterieur, b.haut, b.bas);

    let media_w = album.trim_mm.w * 2.0 + spine_w + ext * 2.0;
    let media_h = album.trim_mm.h + haut + bas;
    let panel = |x: f64, w: f64| Rect {
        x,
        y: bas,
        w,
        h: album.trim_mm.h,
    };

    let back = panel(ext, album.trim_mm.w);
    let spine = profil
        .dos_mm(pages, GRAMMAGE_DEFAUT)
        .map(|w| panel(ext + album.trim_mm.w, w));
    let front = panel(ext + album.trim_mm.w + spine_w, album.trim_mm.w);

    CoverGeometry {
        media_w,
        media_h,
        bleed_ext: ext,
        bleed_haut: haut,
        bleed_bas: bas,
        back,
        spine,
        front,
        safe: profil.safe_mm,
    }
}

/// Render the flat cover sheet to `out`, at print resolution.
///
/// The name is the caller's, not ours: the delivery is `album-cover.pdf`
/// (`--cover`), the app's preview `album-cover.apercu.pdf`. Only the first is
/// judged by the preflight, so a function that named its own file would put
/// every preview under the delivery's rules.
///
/// Fails loudly on a missing original, like the interior render: a cover with
/// a hole in it costs a reprint of the whole book.
pub fn render_cover_pdf(
    dir: &Path,
    profil: &'static PrinterProfile,
    out: &Path,
) -> Result<PathBuf> {
    render_cover_pdf_at(dir, profil, out, crate::pdfx::stamp())
}

/// [`render_cover_pdf`] at a pinned instant: the one field of the file that
/// is not a function of the album, split out so byte identity is testable.
fn render_cover_pdf_at(
    dir: &Path,
    profil: &'static PrinterProfile,
    out: &Path,
    stamp: chrono::DateTime<chrono::Local>,
) -> Result<PathBuf> {
    let album: Album = crate::portable::lire(dir)?;

    let g = geometry(&album, profil);
    // An album composed before the cover editor has no cover: its title is
    // the one thing we know, and it is enough for a first sheet.
    let cover = album.cover.clone().unwrap_or(Cover {
        title: album.title.clone(),
        subtitle: String::new(),
        photo: None,
        back_text: String::new(),
        fond: None,
        ..Default::default()
    });

    let mut writer = PdfWriter::with_stamp(&album, dir, stamp);
    let mut content = String::new();
    let mut xobjects = lopdf::dictionary! {};
    let fond = cover.fond_rgb();
    if let Some(rgb) = fond {
        aplat(&mut content, &g, rgb);
    }

    // The photo bleeds off the top, the bottom and the outer edge, and stops
    // dead at the fold: an image running onto the spine is folded in half.
    if let Some(slot) = &cover.photo {
        let root = std::path::PathBuf::from(&album.root);
        anyhow::ensure!(
            root.is_dir(),
            "dossier de photos introuvable : {} (déplacé ou disque absent ?)",
            root.display()
        );
        let src = crate::confinement::dans(&root, &slot.src).context("photo de couverture")?;
        let rect = slot.fenetre(&photo_rect(&g));
        let orientation = meta::read(&src).orientation;
        // The adjustment is keyed by source, so a photo on the cover and on
        // a spread is adjusted once and prints the same on both.
        let asset = print::print_asset(
            &src,
            orientation,
            &rect,
            slot.focal,
            slot.zoom,
            album.reglages.get(&slot.src),
        )
        .with_context(|| format!("photo de couverture : {}", slot.src))?;
        writer.draw_image(&mut content, &mut xobjects, 0, &asset, &rect);
    }

    draw_back_photo(&mut writer, &mut content, &mut xobjects, &album, &g, &cover)?;
    draw_text(
        &mut content,
        &mut writer.ecrivain,
        &g,
        &album,
        &cover,
        encre_sur(fond),
    );

    writer.add_page(
        Boxes {
            media: [g.media_w, g.media_h],
            trim: g.trim(),
        },
        content,
        xobjects,
    );

    crate::print::poser_pdf(writer, out)
}

/// Where the front-cover photo goes: everything to the right of the spine,
/// out to the three edges of the sheet.
pub fn photo_rect(g: &CoverGeometry) -> Rect {
    let x = g.spine.as_ref().map_or(g.front.x, |s| s.x + s.w);
    Rect {
        x,
        y: 0.0,
        w: g.media_w - x,
        h: g.media_h,
    }
}

/// Where the front photograph goes on a single leaf: the whole card. A leaf
/// has no fold to stop it at, so it bleeds on all four sides.
pub fn leaf_photo_rect(g: &CoverGeometry) -> Rect {
    Rect {
        x: 0.0,
        y: 0.0,
        w: g.media_w,
        h: g.media_h,
    }
}

/// The rectangle the front photograph is printed into **at this supplier**,
/// whichever shape the cover takes there.
///
/// One function rather than a `match` at every caller, because the two shapes
/// are not the same surface at all: on a 210 mm book a flat sheet with 3 mm
/// of bleed prints it into 213 × 216 mm, a single leaf into the bare page. Anything
/// that measures the cover — the preflight's resolution rule first of all —
/// reads it here, or it measures a rectangle nobody prints.
pub fn photo_rect_du_profil(album: &Album, profil: &PrinterProfile) -> Rect {
    match profil.fichiers {
        Fichiers::Deux => photo_rect(&geometry(album, profil)),
        Fichiers::Un => leaf_photo_rect(&page_geometry(album, profil, Face::Premiere)),
    }
}

/// Which face of the cover a single leaf carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Face {
    /// Première de couverture: the photo, the title, the subtitle.
    Premiere,
    /// Quatrième de couverture: the dedication, and nothing else.
    Quatrieme,
}

/// The cover as a single leaf, for a supplier that binds one file and reads
/// its first and last page as the cover.
///
/// Not a flat sheet cut in two. A leaf is trimmed on all four sides and has
/// no fold, so there is no spine here and no spine-side edge to protect: the
/// supplier wraps the boards themselves and the width they need is theirs to
/// know, which is exactly why they ask for a single file.
pub fn page_geometry(album: &Album, profil: &PrinterProfile, face: Face) -> CoverGeometry {
    let b = &profil.bleed_mm;
    let (ext, haut, bas) = (b.exterieur, b.haut, b.bas);
    let media_w = album.trim_mm.w + ext * 2.0;
    let media_h = album.trim_mm.h + haut + bas;
    let panel = Rect {
        x: ext,
        y: bas,
        w: album.trim_mm.w,
        h: album.trim_mm.h,
    };
    // The face this leaf does not carry is given no surface at all, so a
    // caller that draws the wrong one draws nothing rather than something in
    // the wrong corner.
    let absent = Rect {
        x: 0.0,
        y: 0.0,
        w: 0.0,
        h: 0.0,
    };
    let (back, front) = match face {
        Face::Premiere => (absent, panel),
        Face::Quatrieme => (panel, absent),
    };

    CoverGeometry {
        media_w,
        media_h,
        bleed_ext: ext,
        bleed_haut: haut,
        bleed_bas: bas,
        back,
        spine: None,
        front,
        safe: profil.safe_mm,
    }
}

/// Draw one cover face as the next page of `writer`.
///
/// The same title, photo and dedication the flat sheet carries, on a leaf
/// instead of a panel. Called by the interior render for the suppliers that
/// take a single file, so that the first page of that file is the front
/// cover and the last is the back.
pub(crate) fn add_cover_page(
    writer: &mut PdfWriter,
    album: &Album,
    profil: &PrinterProfile,
    face: Face,
) -> Result<()> {
    let g = page_geometry(album, profil, face);
    let cover = album.cover.clone().unwrap_or(Cover {
        title: album.title.clone(),
        subtitle: String::new(),
        photo: None,
        back_text: String::new(),
        fond: None,
        ..Default::default()
    });

    let mut content = String::new();
    let mut xobjects = lopdf::dictionary! {};
    let fond = cover.fond_rgb();
    if let Some(rgb) = fond {
        aplat(&mut content, &g, rgb);
    }
    let encre = encre_sur(fond);

    match face {
        Face::Premiere => {
            // On a leaf the photo bleeds on all four sides: there is no fold
            // to stop it at.
            if let Some(slot) = &cover.photo {
                let root = std::path::PathBuf::from(&album.root);
                anyhow::ensure!(
                    root.is_dir(),
                    "dossier de photos introuvable : {} (déplacé ou disque absent ?)",
                    root.display()
                );
                let src =
                    crate::confinement::dans(&root, &slot.src).context("photo de couverture")?;
                let rect = slot.fenetre(&leaf_photo_rect(&g));
                let orientation = meta::read(&src).orientation;
                let asset = print::print_asset(
                    &src,
                    orientation,
                    &rect,
                    slot.focal,
                    slot.zoom,
                    album.reglages.get(&slot.src),
                )
                .with_context(|| format!("photo de couverture : {}", slot.src))?;
                writer.draw_image(&mut content, &mut xobjects, 0, &asset, &rect);
            }
            draw_front(
                &mut content,
                &mut writer.ecrivain,
                &g,
                &leaf_photo_rect(&g),
                album,
                &cover,
                encre,
            );
        }
        Face::Quatrieme => {
            draw_back_photo(writer, &mut content, &mut xobjects, album, &g, &cover)?;
            draw_back(&mut content, &mut writer.ecrivain, &g, album, &cover, encre)
        }
    }

    writer.add_page(
        Boxes {
            media: [g.media_w, g.media_h],
            trim: g.trim(),
        },
        content,
        xobjects,
    );
    Ok(())
}

/// La première de couverture seule, pour une vignette de l'accueil (i4a).
///
/// Le même dessin que la feuille imprimée ([`draw_front`]), avec la photo prise
/// dans le cache de vignettes : aucun original n'est ouvert, donc dix albums se
/// montrent sans lire dix photos de 12 Mpx, et une photo déplacée ne vide pas
/// la liste. Sans vignette, le fond et le titre restent, dans l'encre d'une
/// couverture sans photo ; ce rendu-là porte un autre nom, pour que la photo
/// revienne dès que sa vignette est là.
///
/// Un fichier par contenu, sous `.cache` : le nom porte
/// [`crate::export::empreinte_album`], une retouche en écrit un autre et retire
/// l'ancien. Rend le chemin du PDF ; la page garde son fond perdu.
pub fn premiere_pdf(dir: &Path, album: &Album) -> Result<PathBuf> {
    let cache = dir.join(".cache");
    let mut cover = album.cover.clone().unwrap_or(Cover {
        title: album.title.clone(),
        ..Default::default()
    });
    let photo = cover
        .photo
        .as_ref()
        .and_then(|slot| crate::build::vignette_de(dir, album, slot));
    let nom = format!(
        "{PREMIERE}{}{}.pdf",
        crate::export::empreinte_album(album).replace(|c: char| !c.is_ascii_alphanumeric(), ""),
        if cover.photo.is_some() && photo.is_none() {
            "-sans-photo"
        } else {
            ""
        }
    );
    let cible = cache.join(&nom);
    if cible.is_file() {
        return Ok(cible);
    }
    let profil = PrinterProfile::par_id("generique").context("profil generique")?;
    let g = page_geometry(album, profil, Face::Premiere);
    let mut writer = PdfWriter::with_stamp(album, dir, crate::pdfx::stamp());
    let mut content = String::new();
    let mut xobjects = lopdf::dictionary! {};
    let fond = cover.fond_rgb();
    if let Some(rgb) = fond {
        aplat(&mut content, &g, rgb);
    }
    match cover.photo.as_ref().zip(photo.as_ref()) {
        Some((slot, asset)) => {
            let rect = slot.fenetre(&leaf_photo_rect(&g));
            writer.draw_image(&mut content, &mut xobjects, 0, asset, &rect)
        }
        None => cover.photo = None,
    }
    draw_front(
        &mut content,
        &mut writer.ecrivain,
        &g,
        &leaf_photo_rect(&g),
        album,
        &cover,
        encre_sur(fond),
    );
    writer.add_page(
        Boxes {
            media: [g.media_w, g.media_h],
            trim: g.trim(),
        },
        content,
        xobjects,
    );
    std::fs::create_dir_all(&cache)?;
    for e in std::fs::read_dir(&cache)?.flatten() {
        if e.file_name().to_string_lossy().starts_with(PREMIERE) {
            let _ = std::fs::remove_file(e.path());
        }
    }
    writer.save(&cible)?;
    Ok(cible)
}

/// Le début du nom des vignettes de couverture, dans `.cache`.
const PREMIERE: &str = "premiere-";

/// Type on the three panels. Sizes scale with the page so a 30 × 30 album
/// does not wear a 21 × 21 album's title.
///
/// The three faces draw separately because they do not always share a sheet:
/// a supplier that binds a single file gets the front and the back as two
/// leaves of the interior, with no spine between them.
fn draw_text(
    content: &mut String,
    ecrivain: &mut pdf::Ecrivain,
    g: &CoverGeometry,
    album: &Album,
    cover: &Cover,
    encre: [f64; 3],
) {
    draw_front(content, ecrivain, g, &photo_rect(g), album, cover, encre);
    draw_spine(content, ecrivain, g, album, cover, encre);
    draw_back(content, ecrivain, g, album, cover, encre);
}

/// The fond: one flat fill of the whole card, bleed included, laid before
/// anything else so the photograph and the type print over it. The front,
/// the spine and the back are one colour because they are one piece of card.
///
/// The rectangle is rounded **up** to the hundredth of a point: rounded to
/// nearest it could stop a few thousandths short of the card's edge, and a
/// hairline of white at the knife is exactly what the bleed is there to
/// prevent.
fn aplat(content: &mut String, g: &CoverGeometry, rgb: [f64; 3]) {
    let pt = |mm: f64| (mm * 72.0 / 25.4 * 100.0).ceil() / 100.0;
    let (r, v, b) = (rgb[0], rgb[1], rgb[2]);
    content.push_str(&format!(
        "q {r} {v} {b} rg 0 0 {:.2} {:.2} re f Q\n",
        pt(g.media_w),
        pt(g.media_h)
    ));
}

/// The ink of the type that sits on the card rather than on the photograph:
/// the book's own ink on a bare sheet, so a cover without a fond is the one
/// this project has always printed, and otherwise whichever of that ink and
/// the paper white reads on the fond ([`couleur::encre_lisible`]).
fn encre_sur(fond: Option<[f64; 3]>) -> [f64; 3] {
    fond.map_or(pdf::TEXT_INK, |f| {
        couleur::encre_lisible(f, pdf::TEXT_INK, PAPER)
    })
}

/// The title the book wears, from the album alone: the cover's when it was
/// given one of its own, the album's name otherwise. The flat sheet reads it
/// through [`cover_title`] with the cover it is rendering; everything else
/// that has to print the book's name (the half-title, [`crate::garde`]) asks
/// here, so a book called « Un été » on its cover is not called something
/// else three pages later.
pub fn titre_du_livre(album: &Album) -> &str {
    match album.cover.as_ref() {
        Some(c) if !c.title.trim().is_empty() => c.title.as_str(),
        _ => album.title.as_str(),
    }
}

/// Le dos que l'imprimeur compose lui-même : un titre, la couleur du dos et
/// celle des lettres, toutes deux `#rrggbb`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DosFourni {
    pub texte: String,
    pub fond: String,
    pub encre: String,
}

/// Un titre de dos tel qu'il part : en NFC, sans contrôle ni marque de sens
/// d'écriture, espaces repliés, jamais coupé.
pub fn titre_propre(titre: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    let propre: String = titre
        .nfc()
        .map(|c| if c.is_whitespace() { ' ' } else { c })
        .filter(|c| {
            !c.is_control()
                && !matches!(c, '\u{061c}' | '\u{200e}' | '\u{200f}'
                    | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        })
        .collect();
    propre.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Le dos chez qui le fabrique : le titre du livre ([`titre_propre`]), vide
/// quand le dos est trop mince pour le porter. Le fond et l'encre sont ceux de la
/// couverture ; sur un fond moyen où aucune des deux encres du livre ne tient
/// le contraste, le noir ou le blanc, le plus lisible des deux.
pub fn dos_fourni(album: &Album, profil: &PrinterProfile) -> DosFourni {
    let pages = profil.pages_fichier(album.spreads.len() * 2);
    let porte =
        crate::livres::dos_mesure(profil, album.trim_mm).is_none_or(|d| d.porte_titre(pages));
    let (noir, blanc) = ([0.0; 3], [1.0; 3]);
    let choisi = album.cover.as_ref().and_then(Cover::fond_rgb);
    let fond = choisi.unwrap_or(blanc);
    let mut encre = encre_sur(choisi);
    if couleur::contraste(fond, encre) < couleur::CONTRASTE_MIN {
        encre = couleur::encre_lisible(fond, noir, blanc);
    }
    let hex = |c: [f64; 3]| {
        let [r, v, b] = c.map(|x| (x * 255.0).round() as u8);
        format!("#{r:02x}{v:02x}{b:02x}")
    };
    DosFourni {
        texte: if porte {
            titre_propre(titre_du_livre(album))
        } else {
            String::new()
        },
        fond: hex(fond),
        encre: hex(encre),
    }
}

/// The title of the album, whether or not the cover editor has been opened.
fn cover_title<'a>(album: &'a Album, cover: &'a Cover) -> &'a str {
    if cover.title.is_empty() {
        album.title.as_str()
    } else {
        cover.title.as_str()
    }
}

/// Les bornes des tailles de la première, en points d'impression : celles
/// d'`album.json`, réparable à la main, et celles que l'interface offre.
pub const TITLE_TAILLE_MIN_PT: f64 = 10.0;
pub const TITLE_TAILLE_MAX_PT: f64 = 120.0;
pub const SUBTITLE_TAILLE_MIN_PT: f64 = 6.0;
pub const SUBTITLE_TAILLE_MAX_PT: f64 = 60.0;

/// L'écart entre la ligne de base du titre et celle du sous-titre, en
/// multiples de la taille nominale du titre : celui de toute couverture dont
/// aucune taille n'est réglée.
const TITLE_LEADING: f64 = 1.25;
/// Ce qu'une ligne descend sous sa ligne de base, dans la plus basse de nos
/// faces : ce dont la ligne du bas remonte quand elle grossit.
const JAMBAGE: f64 = 0.3;

/// Une ligne qui tient entre les deux retraits garde son corps, une ligne trop
/// large est réduite à cette place. Jamais coupée ni repliée, comme le titre de
/// garde.
fn reduire(pt: f64, trim_w: f64, mesure: impl Fn(f64) -> f64) -> f64 {
    let (large, place) = (mesure(pt), trim_w * (1.0 - 2.0 * TITLE_INSET));
    if large <= place {
        pt
    } else {
        pt * place / large
    }
}

/// Le corps d'une ligne de la première sur une page de `trim_w` de large :
/// `pt_at_210` à l'échelle du format, [`reduire`] si elle déborde ;
/// `album.ts::corpsPremiere` est le miroir.
pub fn corps_premiere(pt_at_210: f64, trim_w: f64, mesure: impl Fn(f64) -> f64) -> f64 {
    reduire(pt_at_210 * (trim_w / 210.0), trim_w, mesure)
}

/// La taille lue, dans ses bornes ; `None` quand elle n'est pas réglée.
fn taille_reglee(lue: Option<f64>, min: f64, max: f64) -> Option<f64> {
    lue.filter(|t| t.is_finite()).map(|t| t.clamp(min, max))
}

/// Les deux lignes de la première : leur corps **imprimé**, réduction faite, et
/// leur ligne de base, dans le repère du panneau reçu.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Premiere {
    pub titre_pt: f64,
    pub titre_y: f64,
    pub sous_titre_pt: f64,
    pub sous_titre_y: f64,
}

/// La mise en place de la première. **La seule** : le PDF la dessine, le dump
/// la porte, et `premiere.ts::premiere` en est le port.
///
/// Sans taille réglée, c'est, expression pour expression, celle de toujours.
/// Avec une taille, l'écart entre les deux lignes suit les deux corps imprimés,
/// en partant de l'écart d'avant : un grand titre ne descend pas sur le
/// sous-titre, un grand sous-titre ne monte pas dans le titre. Et la ligne du
/// bas remonte de ce que ses jambages gagnent, pour ne pas s'approcher de la
/// coupe.
pub fn premiere(
    panneau: &Rect,
    cover: &Cover,
    mesure_titre: impl Fn(f64) -> f64,
    mesure_sous_titre: impl Fn(f64) -> f64,
) -> Premiere {
    let scale = panneau.w / 210.0;
    let (titre_nominal, sous_nominal) = (TITLE_PT_AT_210 * scale, SUBTITLE_PT_AT_210 * scale);
    let titre_regle = taille_reglee(
        cover.title_taille_pt,
        TITLE_TAILLE_MIN_PT,
        TITLE_TAILLE_MAX_PT,
    );
    let sous_regle = taille_reglee(
        cover.subtitle_taille_pt,
        SUBTITLE_TAILLE_MIN_PT,
        SUBTITLE_TAILLE_MAX_PT,
    );
    let titre_pt = reduire(
        titre_regle.unwrap_or(titre_nominal),
        panneau.w,
        mesure_titre,
    );
    let sous_titre_pt = reduire(
        sous_regle.unwrap_or(sous_nominal),
        panneau.w,
        mesure_sous_titre,
    );

    let y = panneau.y + panneau.h * TITLE_INSET;
    let seul = cover.subtitle.is_empty();
    if titre_regle.is_none() && sous_regle.is_none() {
        let titre_y = if seul {
            y
        } else {
            y + titre_nominal * PT_TO_MM * TITLE_LEADING
        };
        return Premiere {
            titre_pt,
            titre_y,
            sous_titre_pt,
            sous_titre_y: y,
        };
    }
    let (bas, nominal) = if seul {
        (titre_pt, titre_nominal)
    } else {
        (sous_titre_pt, sous_nominal)
    };
    let y = y + (bas - nominal).max(0.0) * PT_TO_MM * JAMBAGE;
    // La part du sous-titre est son propre interligne, celle du titre le reste
    // de l'écart nominal : aux tailles du format, les deux font 1,25 titre.
    let part_titre = TITLE_LEADING * (1.0 - SUBTITLE_PT_AT_210 / TITLE_PT_AT_210);
    let titre_y = if seul {
        y
    } else {
        y + (titre_pt * part_titre + sous_titre_pt * TITLE_LEADING) * PT_TO_MM
    };
    Premiere {
        titre_pt,
        titre_y,
        sous_titre_pt,
        sous_titre_y: y,
    }
}

/// Une ligne de la première s'imprime-t-elle sur la photo ? Pleine, la photo
/// passe sous tout le bloc, comme toujours. Rétrécie, il faut que la ligne y
/// tienne en entier : le blanc ombré ne se lirait pas sur le papier.
/// `cadre.ts::surLaPhoto` est le miroir.
pub fn sur_la_photo(
    photo: &crate::model::Slot,
    surface: &Rect,
    x: f64,
    y: f64,
    taille_pt: f64,
    large: f64,
) -> bool {
    if crate::cadre::borner(photo.cadre, surface, 0.0, surface).is_none() {
        return true;
    }
    let f = photo.fenetre(surface);
    let mm = taille_pt * PT_TO_MM;
    x >= f.x
        && x + large <= f.x + f.w
        && y - mm * ENCRE_BAS >= f.y
        && y + mm * ENCRE_HAUT <= f.y + f.h
}

/// Front: title block, bottom left, inside the trim by the same share the
/// editor shows, as [`premiere`] lays it out. `surface` is where a photo at
/// full size prints: a shrunk one may leave a line on the bare card.
fn draw_front(
    content: &mut String,
    ecrivain: &mut pdf::Ecrivain,
    g: &CoverGeometry,
    surface: &Rect,
    album: &Album,
    cover: &Cover,
    encre: [f64; 3],
) {
    let x = g.front.x + g.front.w * TITLE_INSET;
    let title = cover_title(album, cover);
    // Absente, `ressource` rend la face du livre sans rien lire. Résolue
    // seulement si le texte s'imprime, pour qu'une face inutilisée n'entre pas
    // dans le fichier.
    let mut face_de = |texte: &str, police: Option<&crate::model::Police>| {
        if texte.is_empty() {
            1
        } else {
            ecrivain.ressource(police)
        }
    };
    let face_sous_titre = face_de(&cover.subtitle, cover.subtitle_police.as_ref());
    let face = face_de(title, cover.police_du_titre(album));
    let p = premiere(
        &g.front,
        cover,
        |pt| ecrivain.largeur_mm_dans(face, title, pt),
        |pt| ecrivain.largeur_mm_dans(face_sous_titre, &cover.subtitle, pt),
    );
    let sur = |y: f64, pt: f64, large: f64| {
        cover
            .photo
            .as_ref()
            .is_some_and(|p| sur_la_photo(p, surface, x, y, pt, large))
    };
    let over_photo = sur(
        p.sous_titre_y,
        p.sous_titre_pt,
        ecrivain.largeur_mm_dans(face_sous_titre, &cover.subtitle, p.sous_titre_pt),
    );
    plate(
        content,
        ecrivain,
        face_sous_titre,
        x,
        p.sous_titre_y,
        p.sous_titre_pt,
        over_photo,
        encre,
        &cover.subtitle,
    );
    let over_photo = sur(
        p.titre_y,
        p.titre_pt,
        ecrivain.largeur_mm_dans(face, title, p.titre_pt),
    );
    plate(
        content, ecrivain, face, x, p.titre_y, p.titre_pt, over_photo, encre, title,
    );
}

/// Spine: the title along the fold, running bottom to top, centred. Only when
/// there is a surface to print on, and never on a single leaf.
fn draw_spine(
    content: &mut String,
    ecrivain: &mut pdf::Ecrivain,
    g: &CoverGeometry,
    album: &Album,
    cover: &Cover,
    encre: [f64; 3],
) {
    let scale = album.trim_mm.w / 210.0;
    if let Some(spine) = &g.spine {
        if spine.w >= SPINE_TEXT_MIN_MM {
            let title = cover_title(album, cover);
            let size = SPINE_PT_AT_210 * scale;
            let face = if title.is_empty() {
                1
            } else {
                ecrivain.ressource(cover.police_du_titre(album))
            };
            let width = ecrivain.largeur_mm_dans(face, title, size);

            let cx = spine.x + spine.w / 2.0 - size * PT_TO_MM * 0.35;
            let cy = spine.y + (spine.h - width) / 2.0;
            rotated(content, ecrivain, face, cx, cy, size, encre, title);
        }
    }
}

/// The bounds a type size read from `album.json` is held to: the file is
/// repaired by hand, and a 0 pt or a 400 pt quatrième is a typo, not a book.
pub const BACK_TAILLE_MIN_PT: f64 = 6.0;
pub const BACK_TAILLE_MAX_PT: f64 = 48.0;

/// Where a line's ink sits around its baseline, as a share of the type size.
/// A proxy, the same on both sides and for every face: what it decides is
/// whether a line climbs onto the photo or into the safe band, and the
/// margins it is compared with are centimetres, not hairlines.
pub const ENCRE_HAUT: f64 = 0.75;
pub const ENCRE_BAS: f64 = 0.25;

/// The size the quatrième prints at: the one the cover was given, held to
/// its bounds, or the format's own when it was given none — which is the
/// size every quatrième printed at before the field existed.
pub fn taille_quatrieme(cover: &Cover, trim_w: f64) -> f64 {
    taille_reglee(cover.back_taille_pt, BACK_TAILLE_MIN_PT, BACK_TAILLE_MAX_PT)
        .unwrap_or(BACK_TEXT_PT_AT_210 * (trim_w / 210.0))
}

/// The square frame of the back photograph, in the panel's frame.
///
/// The side is a share of the shorter side of the inner box — the panel less
/// [`TITLE_INSET`] on every edge, the inset the front's title keeps — so the
/// frame sits in the page whatever its format, never at the bleed. Centred
/// across; against the top or the bottom of the inner box, or centred.
pub fn cadre_quatrieme(panneau: &Rect, p: &crate::model::PhotoQuatrieme) -> Rect {
    use crate::model::PositionQuatrieme as P;
    let (iw, ih) = (
        panneau.w * (1.0 - 2.0 * TITLE_INSET),
        panneau.h * (1.0 - 2.0 * TITLE_INSET),
    );
    let cote = p.taille.part() * iw.min(ih);
    let bas = panneau.y + panneau.h * TITLE_INSET;
    let y = match p.position {
        P::Haut => bas + ih - cote,
        P::Centre => panneau.y + (panneau.h - cote) / 2.0,
        P::Bas => bas,
    };
    Rect {
        x: panneau.x + (panneau.w - cote) / 2.0,
        y,
        w: cote,
        h: cote,
    }
}

/// One line of the quatrième: its text, its baseline, its measured width.
#[derive(Debug, Clone, PartialEq)]
pub struct LigneQuatrieme {
    pub texte: String,
    pub x: f64,
    pub y: f64,
    pub largeur: f64,
}

/// The back cover laid out: the photo frame, the band the text is centred
/// in, the lines that print, and what did not fit.
#[derive(Debug, Clone)]
pub struct Quatrieme {
    /// Le carré de la photo : ce que le texte évite.
    pub cadre: Option<Rect>,
    /// Ce que la photo en remplit ([`crate::cadre`]) : ce qui s'imprime.
    pub photo: Option<Rect>,
    pub bande: Rect,
    pub lignes: Vec<LigneQuatrieme>,
    pub taille_pt: f64,
    /// Lines with words in them that do not print: they would have fallen
    /// under the floor. Never dropped in silence any more — the preflight
    /// counts them ([`crate::prevol`], `quatrieme_deborde`).
    pub coupees: usize,
    /// A single word wider than the measure, left whole.
    pub trop_large: bool,
}

impl Quatrieme {
    /// How many printed lines leave the panel (the knife or the fold takes
    /// them) or climb out of their band (onto the photo), and how many of the
    /// others, or the frame, enter the safe band of the profile.
    pub fn ecarts(&self, panneau: &Rect, safe: f64) -> (usize, usize) {
        let mm = self.taille_pt * PT_TO_MM;
        let haut_bande = self.bande.y + self.bande.h;
        let (mut dehors, mut zone) = (0, 0);
        for l in &self.lignes {
            if l.texte.is_empty() {
                continue;
            }
            let (x0, x1) = (l.x, l.x + l.largeur);
            let (y0, y1) = (l.y - mm * ENCRE_BAS, l.y + mm * ENCRE_HAUT);
            if x0 < panneau.x || x1 > panneau.x + panneau.w || y1 > haut_bande {
                dehors += 1;
            } else if x0 < panneau.x + safe
                || x1 > panneau.x + panneau.w - safe
                || y0 < panneau.y + safe
                || y1 > panneau.y + panneau.h - safe
            {
                zone += 1;
            }
        }
        if let Some(c) = &self.photo {
            if c.x < panneau.x + safe
                || c.x + c.w > panneau.x + panneau.w - safe
                || c.y < panneau.y + safe
                || c.y + c.h > panneau.y + panneau.h - safe
            {
                zone += 1;
            }
        }
        (dehors + self.coupees, zone)
    }
}

impl Quatrieme {
    /// Ce qui passe sous un des codes que l'imprimeur pose dans les coins du
    /// bas : le texte, puis la photo.
    pub fn sous_les_codes(
        &self,
        panneau: &Rect,
        codes: &crate::printer::CodesQuatrieme,
    ) -> (bool, bool) {
        let mm = self.taille_pt * PT_TO_MM;
        let touche = |x0: f64, x1: f64, y0: f64| {
            let sous = |[w, h]: [f64; 2], gauche: bool| {
                y0 < panneau.y + h
                    && if gauche {
                        x0 < panneau.x + w
                    } else {
                        x1 > panneau.x + panneau.w - w
                    }
            };
            sous(codes.gauche_mm, true) || sous(codes.droite_mm, false)
        };
        (
            self.lignes
                .iter()
                .filter(|l| !l.texte.is_empty())
                .any(|l| touche(l.x, l.x + l.largeur, l.y - mm * ENCRE_BAS)),
            self.photo
                .as_ref()
                .is_some_and(|c| touche(c.x, c.x + c.w, c.y)),
        )
    }
}

/// The quatrième, laid out on its panel. **The one layout**: the PDF draws
/// it, the preflight measures it, the dump carries it, and the editor's port
/// (`album.ts::quatrieme`) is checked against it.
///
/// Without a photo this is, expression for expression, what the back has
/// always printed: the text wrapped to the inner width, centred on the
/// panel, the block centred in its height, and nothing under the safe band.
/// A photo takes the top, the middle or the bottom; the text then takes the
/// band under it (or above it, when the photo sits at the bottom), one
/// leading clear of the frame.
pub fn quatrieme(
    panneau: &Rect,
    safe: f64,
    cover: &Cover,
    taille_pt: f64,
    mesure: &dyn Fn(&str, f64) -> f64,
) -> Quatrieme {
    use crate::model::PositionQuatrieme as P;
    let size = taille_pt;
    let leading = size * PT_TO_MM * BACK_LEADING;
    let cadre = cover
        .back_photo
        .as_ref()
        .map(|p| cadre_quatrieme(panneau, p));
    let bande = match (&cadre, cover.back_photo.as_ref().map(|p| p.position)) {
        (Some(c), Some(P::Bas)) => {
            let y = c.y + c.h + leading;
            Rect {
                x: panneau.x,
                y,
                w: panneau.w,
                h: panneau.y + panneau.h - y,
            }
        }
        (Some(c), _) => Rect {
            x: panneau.x,
            y: panneau.y,
            w: panneau.w,
            h: c.y - leading - panneau.y,
        },
        (None, _) => panneau.clone(),
    };
    let mut q = Quatrieme {
        photo: cadre
            .as_ref()
            .zip(cover.back_photo.as_ref())
            .map(|(c, p)| p.photo.fenetre(c)),
        cadre,
        bande: bande.clone(),
        lignes: Vec::new(),
        taille_pt: size,
        coupees: 0,
        trop_large: false,
    };
    if cover.back_text.is_empty() {
        return q;
    }
    let box_w = panneau.w - 2.0 * (panneau.w * TITLE_INSET);
    let (lines, trop_large) = crate::scene::replier(&cover.back_text, box_w, size, mesure);
    q.trop_large = trop_large;
    // Under the band no line prints: on the bare panel that is the safe band
    // of the profile, under a photo it is the band's own foot.
    let plancher = (panneau.y + safe).max(bande.y);

    let block = lines.len() as f64 * leading;
    let mut y = bande.y + (bande.h + block) / 2.0 - leading;
    for (i, line) in lines.iter().enumerate() {
        if i > 0 && y < plancher {
            q.coupees = lines[i..].iter().filter(|l| !l.is_empty()).count();
            break;
        }
        // Centred on the panel, measured on the real advance widths.
        let largeur = mesure(line, size);
        let x = panneau.x + (panneau.w - largeur) / 2.0;
        q.lignes.push(LigneQuatrieme {
            texte: line.clone(),
            x,
            y,
            largeur,
        });
        y -= leading;
    }
    q
}

/// Back: the quatrième, as [`quatrieme`] lays it out, in its own face when
/// it was given one. The photograph is drawn by the caller, which holds the
/// writer; this only sets the type.
fn draw_back(
    content: &mut String,
    ecrivain: &mut pdf::Ecrivain,
    g: &CoverGeometry,
    album: &Album,
    cover: &Cover,
    encre: [f64; 3],
) {
    if cover.back_text.is_empty() {
        return;
    }
    let face = ecrivain.ressource(cover.back_police.as_ref());
    let size = taille_quatrieme(cover, album.trim_mm.w);
    let q = {
        let e = &*ecrivain;
        quatrieme(&g.back, g.safe, cover, size, &|s, pt| {
            e.largeur_mm_dans(face, s, pt)
        })
    };
    for l in &q.lignes {
        pdf::text_op(content, ecrivain, face, l.x, l.y, size, encre, &l.texte);
    }
}

/// The back photograph, framed in the panel, cropped like any case. Index 1:
/// the front's image is `Im0` on the same page of a flat sheet.
fn draw_back_photo(
    writer: &mut PdfWriter,
    content: &mut String,
    xobjects: &mut lopdf::Dictionary,
    album: &Album,
    g: &CoverGeometry,
    cover: &Cover,
) -> Result<()> {
    let Some(p) = &cover.back_photo else {
        return Ok(());
    };
    let root = std::path::PathBuf::from(&album.root);
    anyhow::ensure!(
        root.is_dir(),
        "dossier de photos introuvable : {} (déplacé ou disque absent ?)",
        root.display()
    );
    let src = crate::confinement::dans(&root, &p.photo.src).context("photo de quatrième")?;
    let rect = p.photo.fenetre(&cadre_quatrieme(&g.back, p));
    let asset = print::print_asset(
        &src,
        meta::read(&src).orientation,
        &rect,
        p.photo.focal,
        p.photo.zoom,
        album.reglages.get(&p.photo.src),
    )
    .with_context(|| format!("photo de quatrième : {}", p.photo.src))?;
    writer.draw_image(content, xobjects, 1, &asset, &rect);
    Ok(())
}

const PT_TO_MM: f64 = 25.4 / 72.0;

/// A line of cover type: white over the photo with one hard shadow under it,
/// plain `encre` on a bare panel. Two draws rather than a blur, because a blur
/// needs transparency and transparency is what a print file argues about.
fn plate(
    content: &mut String,
    ecrivain: &mut pdf::Ecrivain,
    face: usize,
    x: f64,
    y: f64,
    size: f64,
    over_photo: bool,
    encre: [f64; 3],
    s: &str,
) {
    if s.is_empty() {
        return;
    }
    if over_photo {
        pdf::text_op(
            content,
            ecrivain,
            face,
            x + SHADOW_OFFSET,
            y - SHADOW_OFFSET,
            size,
            SHADOW,
            s,
        );
        pdf::text_op(content, ecrivain, face, x, y, size, PAPER, s);
    } else {
        pdf::text_op(content, ecrivain, face, x, y, size, encre, s);
    }
}

/// Text turned a quarter turn anticlockwise, so the spine reads bottom to
/// top. One direction had to be picked and this is the one the cover editor
/// shows; a spine printed the other way up is a reprint, so the two sides
/// agree here and the choice is written down rather than left to a default.
fn rotated(
    content: &mut String,
    ecrivain: &mut pdf::Ecrivain,
    face: usize,
    x: f64,
    y: f64,
    size: f64,
    rgb: [f64; 3],
    s: &str,
) {
    let mut run = String::new();
    pdf::text_op(&mut run, ecrivain, face, 0.0, 0.0, size, rgb, s);
    let mm_to_pt = 72.0 / 25.4;
    content.push_str(&format!(
        "q 0 1 -1 0 {:.2} {:.2} cm\n{run}Q\n",
        x * mm_to_pt,
        y * mm_to_pt
    ));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Size;

    fn album_de(spreads: usize) -> Album {
        let mut a = Album::new(
            "Corse",
            std::path::Path::new("/photos"),
            Size { w: 210.0, h: 210.0 },
        );
        for _ in 0..spreads {
            a.spreads.push(crate::model::Spread {
                template: "solo".into(),
                slots: vec![],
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

    /// La vignette de l'accueil se rend sans l'original, garde le titre du
    /// livre, et ne se refait que si l'album change.
    #[test]
    fn la_premiere_se_rend_sans_l_original_et_suit_l_album() {
        let dir = std::env::temp_dir().join(format!("booklibre-premiere-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let mut a = album_de(2);
        a.cover = Some(Cover {
            title: "Corse".into(),
            fond: Some("#204060".into()),
            photo: Some(crate::model::Slot::new("absente.jpg".into(), [0.5, 0.5])),
            ..Default::default()
        });
        let un = premiere_pdf(&dir, &a).unwrap();
        let octets = fs::read(&un).unwrap();
        let doc = lopdf::Document::load_mem(&octets).unwrap();
        assert_eq!(doc.get_pages().len(), 1);
        assert_eq!(premiere_pdf(&dir, &a).unwrap(), un);
        // Sans la photo, le titre prend l'encre d'une couverture nue, et ce
        // rendu ne se fait pas passer pour celui qui aura la photo.
        assert!(un.to_string_lossy().ends_with("-sans-photo.pdf"));
        let mut nue = a.clone();
        nue.cover.as_mut().unwrap().photo = None;
        let dit = |d: &lopdf::Document| d.get_page_content(d.get_pages()[&1]).unwrap();
        let sans = premiere_pdf(&dir.join("nue"), &nue).unwrap();
        assert!(!sans.to_string_lossy().contains("sans-photo"));
        assert_eq!(dit(&doc), dit(&lopdf::Document::load(&sans).unwrap()));

        a.cover.as_mut().unwrap().title = "Corse, encore".into();
        let deux = premiere_pdf(&dir, &a).unwrap();
        assert_ne!(un, deux);
        assert!(!un.exists(), "l'ancienne vignette s'en va");
        let _ = fs::remove_dir_all(&dir);
    }

    /// Le titre part tel que l'API de l'imprimeur l'accepte : composé, sans
    /// contrôle ni marque de sens, et jamais coupé en silence.
    #[test]
    fn le_dos_fourni_porte_un_titre_propre() {
        let pe = PrinterProfile::par_id("peecho").unwrap();
        let mut a = album_de(26);
        a.title = "  Ete\u{301}\n\u{202e}2013\u{7} ".into();
        let d = dos_fourni(&a, pe);
        assert_eq!(d.texte, "Eté 2013");
        a.title = "é".repeat(80);
        assert_eq!(dos_fourni(&a, pe).texte, a.title);
    }

    /// Le fond et l'encre du dos sont ceux de la couverture, muet compris ;
    /// sur un fond moyen, l'encre passe au noir ou au blanc.
    #[test]
    fn le_dos_fourni_porte_un_fond_et_une_encre_lisible() {
        let pe = PrinterProfile::par_id("peecho").unwrap();
        let sur = |fond: Option<&str>| {
            let mut a = album_de(12);
            a.cover = Some(Cover {
                fond: fond.map(Into::into),
                ..Default::default()
            });
            let d = dos_fourni(&a, pe);
            let c = |s: &str| couleur::parse(s).unwrap();
            assert!(couleur::contraste(c(&d.fond), c(&d.encre)) >= couleur::CONTRASTE_MIN);
            (d.fond, d.encre)
        };
        let paire = |f: &str, e: &str| (f.to_string(), e.to_string());
        assert_eq!(sur(None), paire("#ffffff", "#333029"));
        assert_eq!(sur(Some("#f3ead8")), paire("#f3ead8", "#333029"));
        assert_eq!(sur(Some("#1a1a1a")), paire("#1a1a1a", "#fcf7f0"));
        assert_eq!(sur(Some("#777777")), paire("#777777", "#000000"));
    }

    /// Le carré 21 rigide porte son titre à partir de 54 pages au fichier ;
    /// dessous, et hors des relevés, le dos part muet.
    #[test]
    fn le_dos_fourni_se_tait_quand_il_est_trop_mince() {
        let pe = PrinterProfile::par_id("peecho").unwrap();
        let a = |planches| {
            let mut a = album_de(planches);
            a.title = "Corse".into();
            dos_fourni(&a, pe).texte
        };
        assert_eq!(a(26), "Corse");
        assert_eq!(a(25), "");
        assert_eq!(a(149), "Corse");
        assert_eq!(a(150), "");
    }

    /// The sheet is twice the page, plus the spine, plus the bleed on each
    /// outer edge: the panels sit against the bleed and the spine between
    /// them. Measured against the profile's own numbers rather than against a
    /// constant, so a profile change moves the cover with it.
    #[test]
    fn the_sheet_is_two_pages_plus_the_spine_plus_the_bleed() {
        let a = album_de(48); // 96 pages
        for p in PrinterProfile::tous() {
            let id = p.id;
            let g = geometry(&a, p);
            let spine = p.dos_mm(96, GRAMMAGE_DEFAUT).unwrap_or(0.0);
            let ext = p.bleed_mm.exterieur;
            assert!(
                (g.media_w - (210.0 * 2.0 + spine + ext * 2.0)).abs() < 1e-9,
                "{id}"
            );
            assert!(
                (g.media_h - (210.0 + p.bleed_mm.haut + p.bleed_mm.bas)).abs() < 1e-9,
                "{id}"
            );
            assert!((g.back.x - ext).abs() < 1e-9, "{id}");
            assert!((g.back.y - p.bleed_mm.bas).abs() < 1e-9, "{id}");
            assert!(
                (g.front.x + g.front.w - (g.media_w - ext)).abs() < 1e-9,
                "{id}"
            );
            // And the photograph covers the front, out to the edge.
            let r = photo_rect(&g);
            assert!((r.x - g.front.x).abs() < 1e-9, "{id}");
            assert!((r.w - (g.front.w + ext)).abs() < 1e-9, "{id}");
            assert!((r.h - g.media_h).abs() < 1e-9, "{id}");
        }
    }

    /// A supplier that builds its own spine gets a sheet without one, and the
    /// two panels then meet at the middle of the trim.
    #[test]
    fn a_supplier_that_makes_its_own_spine_gets_none() {
        let a = album_de(40);
        let g = geometry(&a, PrinterProfile::par_id("prodigi").unwrap());
        assert!(g.spine.is_none());
        assert_eq!(g.spine_mm(), 0.0);
        assert!(
            (g.media_w - 210.0 * 2.0).abs() < 1e-9,
            "Prodigi ne demande aucun fond perdu"
        );
        assert!((g.front.x - (g.back.x + g.back.w)).abs() < 1e-9);
    }

    /// The spine grows with the book. A thin album and a fat one do not get
    /// the same sheet, which is the whole reason the width is computed.
    #[test]
    fn the_sheet_grows_with_the_book() {
        let cp = PrinterProfile::par_id("lulu").unwrap();
        let thin = geometry(&album_de(20), cp);
        let fat = geometry(&album_de(90), cp);
        // The extra width is the extra spine, no more and no less: pinning a
        // millimetre count here would only pin the coefficient of the day.
        let attendu =
            cp.dos_mm(180, GRAMMAGE_DEFAUT).unwrap() - cp.dos_mm(40, GRAMMAGE_DEFAUT).unwrap();
        assert!(attendu > 0.0, "un dos qui ne grossit pas ne se calcule pas");
        assert!(
            (fat.media_w - thin.media_w - attendu).abs() < 1e-9,
            "{} vs {}, écart attendu {attendu}",
            fat.media_w,
            thin.media_w
        );
        assert!(
            (fat.media_h - thin.media_h).abs() < 1e-9,
            "la hauteur ne bouge pas"
        );
    }

    /// The photo reaches the outer edges of the sheet and stops at the spine:
    /// one step further would fold a face in half.
    #[test]
    fn the_front_photo_stops_at_the_spine() {
        let a = album_de(48);
        let lulu = PrinterProfile::par_id("lulu").unwrap();
        let g = geometry(&a, lulu);
        let spine = g.spine.as_ref().unwrap();
        let r = photo_rect(&g);
        assert!(
            (r.x - (spine.x + spine.w)).abs() < 1e-9,
            "la photo mord sur le dos"
        );
        assert_eq!(r.y, 0.0);
        assert!(
            (r.x + r.w - g.media_w).abs() < 1e-9,
            "elle atteint le bord extérieur"
        );
        assert!((r.h - g.media_h).abs() < 1e-9, "et le haut comme le bas");
    }

    /// La photographie de couverture n'a pas la même surface chez tout le
    /// monde, et c'est une seule fonction qui le sait. La feuille à plat porte
    /// son fond perdu ; le feuillet volant de qui n'en veut pas est la page
    /// nue. Un prévol qui reconstruirait le rectangle lui-même
    /// mesurerait une couverture que personne n'imprime.
    #[test]
    fn la_photo_de_couverture_a_la_surface_de_son_fournisseur() {
        let a = album_de(24);
        let cp = PrinterProfile::par_id("lulu").unwrap();
        let pr = PrinterProfile::par_id("prodigi").unwrap();

        // Feuille à plat : de la droite du dos au bord de la feuille, sur toute
        // sa hauteur. C'est bien le rectangle que l'émetteur y pose.
        let a_plat = photo_rect_du_profil(&a, cp);
        let attendu = photo_rect(&geometry(&a, cp));
        assert!(
            (a_plat.x - attendu.x).abs() < 1e-9
                && (a_plat.w - attendu.w).abs() < 1e-9
                && (a_plat.h - attendu.h).abs() < 1e-9,
            "{a_plat:?} ≠ {attendu:?}"
        );
        assert!((a_plat.w - 213.0).abs() < 1e-9, "{a_plat:?}");
        assert!((a_plat.h - 216.0).abs() < 1e-9, "{a_plat:?}");

        // Feuillet volant : la page plus son fond perdu, et rien de plus.
        // Prodigi n'en demande aucun, donc c'est la page nue.
        let feuillet = photo_rect_du_profil(&a, pr);
        assert!((feuillet.w - 210.0).abs() < 1e-9, "{feuillet:?}");
        assert!((feuillet.h - 210.0).abs() < 1e-9, "{feuillet:?}");
    }

    /// A thin spine carries no type: the rule is a measurement, not a taste.
    /// The book's name comes from the cover when the cover was given one:
    /// the flat sheet, the leaf and the half-title all print the same string.
    #[test]
    fn the_book_wears_the_covers_title_when_it_has_one() {
        let mut a = album_de(24);
        a.title = "corse-2013".into();
        assert_eq!(titre_du_livre(&a), "corse-2013");
        a.cover = Some(Cover {
            title: "Un été".into(),
            subtitle: String::new(),
            photo: None,
            back_text: String::new(),
            fond: None,
            ..Default::default()
        });
        assert_eq!(titre_du_livre(&a), "Un été");
        // A cover left blank falls back to the album, it never prints nothing.
        a.cover.as_mut().unwrap().title = "   ".into();
        assert_eq!(titre_du_livre(&a), "corse-2013");
    }

    #[test]
    fn a_thin_spine_carries_no_title() {
        let cp = PrinterProfile::par_id("lulu").unwrap();
        // 24 pages: 12 sheets at 0.2, 2.4 mm, under the floor.
        let g = geometry(&album_de(12), cp);
        assert!(g.spine_mm() < SPINE_TEXT_MIN_MM, "{}", g.spine_mm());
        let mut content = String::new();
        let cover = Cover {
            title: "Corse".into(),
            subtitle: String::new(),
            photo: None,
            back_text: String::new(),
            fond: None,
            ..Default::default()
        };
        draw_text(
            &mut content,
            &mut pdf::Ecrivain::incorporee(),
            &g,
            &album_de(12),
            &cover,
            pdf::TEXT_INK,
        );
        // The title is on the front and nowhere else: one occurrence. Under
        // Identity-H a string in the stream is glyph ids, so the title is
        // looked for the way it is written.
        let face = font::Embarquee::incorporee().expect("face ouverte");
        let pose: String = face
            .glyphes("Corse")
            .iter()
            .map(|(gid, _)| format!("{gid:04X}"))
            .collect();
        assert_eq!(
            content.matches(&format!("<{pose}>")).count(),
            1,
            "{content}"
        );
    }

    /// **La face des titres (T-s1)** : le titre de la couverture et celui du
    /// dos passent dans la seconde face du document, pas le sous-titre, et sans
    /// la face rien ne change (`/F1` seule).
    #[test]
    fn le_titre_de_couverture_et_du_dos_suivent_la_face_des_titres() {
        let dir =
            std::env::temp_dir().join(format!("booklibre-cover-titres-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let nom = "objet-BooklibreTest-Regular.ttf";
        std::fs::write(dir.join(nom), font::tests::face_latin1()).unwrap();
        let police = crate::model::Police {
            fichier: nom.into(),
            postscript: "BooklibreTest-Regular".into(),
            nom: "Booklibre Test Regular".into(),
        };
        // 96 pages : un dos assez large pour porter le titre.
        let cp = PrinterProfile::par_id("lulu").unwrap();
        let mut album = album_de(48);
        let g = geometry(&album, cp);
        assert!(g.spine_mm() >= SPINE_TEXT_MIN_MM, "{}", g.spine_mm());
        let cover = Cover {
            title: "Corse".into(),
            subtitle: "Été".into(),
            ..Default::default()
        };
        let rendre = |album: &Album| {
            let mut content = String::new();
            let mut e = pdf::Ecrivain::depuis(font::face_projet(), Some(&dir));
            draw_text(&mut content, &mut e, &g, album, &cover, pdf::TEXT_INK);
            content
        };
        let sans = rendre(&album);
        assert_eq!(sans.matches("/F2 ").count(), 0, "{sans}");
        album.police_titres = Some(police);
        let avec = rendre(&album);
        // Le titre de la face avant et celui du dos : deux emplois de `/F2`.
        // Le sous-titre et le texte de la quatrième restent dans `/F1`.
        assert_eq!(avec.matches("/F2 ").count(), 2, "{avec}");
        assert_eq!(
            avec.matches("/F1 ").count(),
            sans.matches("/F1 ").count() - 2,
            "{avec}"
        );
        // La couverture a sa face à elle : le titre et le dos la prennent, le
        // sous-titre aussi quand c'est la sienne.
        let police = album.police_titres.take();
        let mut propre = cover.clone();
        propre.title_police = police.clone();
        let rendre = |cover: &Cover| {
            let mut content = String::new();
            let mut e = pdf::Ecrivain::depuis(font::face_projet(), Some(&dir));
            draw_text(&mut content, &mut e, &g, &album, cover, pdf::TEXT_INK);
            content
        };
        assert_eq!(rendre(&propre), avec, "la même encre par l'autre clé");
        propre.title_police = None;
        propre.subtitle_police = police;
        assert_eq!(rendre(&propre).matches("/F2 ").count(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// **Le titre et le sous-titre de la première ne sortent jamais du bloc
    /// de titre**, dans tous les formats et toutes les faces ; ceux qui
    /// tenaient gardent leur taille exacte.
    #[test]
    fn le_titre_de_premiere_rapetisse_au_lieu_de_sortir() {
        let ordinaire = "Notre grand voyage au Japon, de Tokyo à Kyoto, un beau printemps";
        let large = "W".repeat(crate::garde::TITRE_MAX);
        assert_eq!(ordinaire.chars().count(), crate::garde::TITRE_MAX);
        let mut faces = vec![font::FONT_DATA.to_vec()];
        for famille in [
            "Cormorant Garamond",
            "EB Garamond",
            "Fraunces",
            "Nunito",
            "Caveat",
            "Work Sans",
        ] {
            faces.push(crate::theme::face_embarquee(famille).unwrap().to_vec());
        }
        let mut fautes = Vec::new();
        for (nom, w, h, _) in crate::format::FORMATS {
            let mut album = album_de(12);
            album.trim_mm = Size { w: *w, h: *h };
            let g = geometry(&album, PrinterProfile::par_id("peecho").unwrap());
            let place = g.front.w * (1.0 - 2.0 * TITLE_INSET);
            for (i, octets) in faces.iter().enumerate() {
                for titre in ["Corse", ordinaire, &large] {
                    let cover = Cover {
                        title: titre.into(),
                        subtitle: titre.into(),
                        ..Default::default()
                    };
                    let face = font::Embarquee::depuis(octets.clone(), 0).unwrap();
                    let mut e = pdf::Ecrivain::depuis(std::borrow::Cow::Owned(face), None);
                    let mut content = String::new();
                    draw_front(
                        &mut content,
                        &mut e,
                        &g,
                        &photo_rect(&g),
                        &album,
                        &cover,
                        pdf::TEXT_INK,
                    );
                    let corps: Vec<f64> = content
                        .lines()
                        .map(|l| l.split(' ').nth(2).unwrap().parse().unwrap())
                        .collect();
                    let nominaux = [SUBTITLE_PT_AT_210, TITLE_PT_AT_210].map(|t| t * (w / 210.0));
                    assert_eq!(corps.len(), 2, "{content}");
                    for (pt, nominal) in corps.into_iter().zip(nominaux) {
                        if e.largeur_mm(titre, nominal) <= place {
                            assert_eq!(pt, nominal, "{nom} face {i} « {titre} »");
                        } else if e.largeur_mm(titre, pt) > place + 1e-6 {
                            fautes.push(format!("{nom} face {i} « {titre} » à {pt} pt"));
                        }
                    }
                }
            }
        }
        assert!(fautes.is_empty(), "{}", fautes.join("\n"));
    }

    /// **Une taille réglée** : bornée, en points imprimés, réduite plutôt que
    /// coupée. Dans tous les formats, aux bornes comme au milieu, le titre et le
    /// sous-titre ne se touchent pas, le bloc reste dans la page et hors de la
    /// marge de l'imprimeur.
    #[test]
    fn une_taille_reglee_ne_fait_rien_se_toucher() {
        let e = pdf::Ecrivain::depuis(font::face_projet(), None);
        let tailles = [
            None,
            Some(1.0),
            Some(18.0),
            Some(48.0),
            Some(90.0),
            Some(400.0),
        ];
        // L'accent d'une capitale, plus haut que `ENCRE_HAUT`.
        let (haut, bas) = (0.95, JAMBAGE);
        for (nom, w, h, _) in crate::format::FORMATS {
            let mut album = album_de(12);
            album.trim_mm = Size { w: *w, h: *h };
            let profil = PrinterProfile::par_id("peecho").unwrap();
            let g = page_geometry(&album, profil, Face::Premiere);
            let place = g.front.w * (1.0 - 2.0 * TITLE_INSET);
            for t in tailles {
                for s in tailles {
                    for sous_titre in ["", "Été"] {
                        let c = Cover {
                            title: "Façade".into(),
                            subtitle: sous_titre.into(),
                            title_taille_pt: t,
                            subtitle_taille_pt: s,
                            ..Default::default()
                        };
                        let lt = |pt: f64| e.largeur_mm(&c.title, pt);
                        let ls = |pt: f64| e.largeur_mm(&c.subtitle, pt);
                        let p = premiere(&g.front, &c, lt, ls);
                        let cas = format!("{nom} {t:?} {s:?} « {sous_titre} » {p:?}");
                        assert!(lt(p.titre_pt) <= place + 1e-6, "{cas}");
                        assert!(ls(p.sous_titre_pt) <= place + 1e-6, "{cas}");
                        if let Some(t) = t {
                            let voulu = t.clamp(TITLE_TAILLE_MIN_PT, TITLE_TAILLE_MAX_PT);
                            assert!(p.titre_pt <= voulu, "{cas}");
                            assert!(p.titre_pt == voulu || lt(voulu) > place, "{cas}");
                        }
                        let mut plus_bas = p.titre_y - p.titre_pt * PT_TO_MM * bas;
                        if !sous_titre.is_empty() {
                            let sommet = p.sous_titre_y + p.sous_titre_pt * PT_TO_MM * haut;
                            assert!(plus_bas > sommet, "{cas}");
                            plus_bas = p.sous_titre_y - p.sous_titre_pt * PT_TO_MM * bas;
                        }
                        assert!(plus_bas > g.front.y + g.safe, "{cas}");
                        let sommet = p.titre_y + p.titre_pt * PT_TO_MM * haut;
                        assert!(sommet < g.front.y + g.front.h - g.safe, "{cas}");
                    }
                }
            }
        }
    }

    /// Les tailles du format, réglées à la main, rendent la mise en place du
    /// format : bouger d'un cran ne fait pas sauter le bloc.
    #[test]
    fn les_tailles_du_format_reglees_ne_bougent_rien() {
        let panneau = Rect {
            x: 3.0,
            y: 3.0,
            w: 297.0,
            h: 210.0,
        };
        let sans = Cover {
            title: "Corse".into(),
            subtitle: "Été".into(),
            ..Default::default()
        };
        let avec = Cover {
            title_taille_pt: Some(TITLE_PT_AT_210 * 297.0 / 210.0),
            subtitle_taille_pt: Some(SUBTITLE_PT_AT_210 * 297.0 / 210.0),
            ..sans.clone()
        };
        let m = |c: &Cover| premiere(&panneau, c, |_| 10.0, |_| 10.0);
        let (a, b) = (m(&sans), m(&avec));
        assert!((a.titre_y - b.titre_y).abs() < 1e-9, "{a:?} {b:?}");
        assert!((a.titre_pt - b.titre_pt).abs() < 1e-9);
        assert_eq!(a.sous_titre_y, b.sous_titre_y);
    }

    /// Les quatre clés ne s'écrivent que réglées, et se relisent.
    #[test]
    fn les_cles_de_la_premiere_sont_additives() {
        let nue = serde_json::to_value(Cover::default()).unwrap();
        assert_eq!(nue, serde_json::json!({"title": ""}));
        let p = serde_json::json!({"fichier": "objet-X.ttf", "postscript": "X", "nom": "X"});
        for (cle, valeur) in [
            ("title_police", p.clone()),
            ("title_taille_pt", serde_json::json!(48.0)),
            ("subtitle_police", p),
            ("subtitle_taille_pt", serde_json::json!(20.0)),
        ] {
            let v = serde_json::json!({"title": "", cle: valeur});
            let c: Cover = serde_json::from_value(v.clone()).unwrap();
            assert!(!c.est_vide(), "{cle}");
            assert_eq!(serde_json::to_value(&c).unwrap(), v);
        }
    }

    /// The quatrième's wrap, through the one [`crate::scene::replier`].
    fn wrap(e: &pdf::Ecrivain, text: &str, width: f64, size: f64) -> Vec<String> {
        crate::scene::replier(text, width, size, &|s, pt| e.largeur_mm(s, pt)).0
    }

    fn photo_q(
        position: crate::model::PositionQuatrieme,
        taille: crate::model::TailleQuatrieme,
    ) -> crate::model::PhotoQuatrieme {
        crate::model::PhotoQuatrieme {
            photo: crate::model::Slot::new("a.jpg".into(), [0.5, 0.5]),
            position,
            taille,
        }
    }

    const PANNEAU: Rect = Rect {
        x: 27.0,
        y: 24.0,
        w: 210.0,
        h: 210.0,
    };
    /// Six points to the character: wide enough to wrap, simple enough to count.
    fn mesure_simple(s: &str, pt: f64) -> f64 {
        s.chars().count() as f64 * pt * 0.2
    }

    /// The nine frames sit inside the inner box, square, centred across, and
    /// each size is its share of the box.
    #[test]
    fn les_neuf_cadres_tiennent_dans_la_boite_interieure() {
        use crate::model::{PositionQuatrieme as P, TailleQuatrieme as T};
        let p = &PANNEAU;
        let marge = p.w * TITLE_INSET;
        for pos in [P::Haut, P::Centre, P::Bas] {
            for t in [T::Petite, T::Moyenne, T::Grande] {
                let c = cadre_quatrieme(p, &photo_q(pos, t));
                assert!((c.w - c.h).abs() < 1e-9, "carré");
                assert!((c.w - t.part() * p.w * (1.0 - 2.0 * TITLE_INSET)).abs() < 1e-9);
                assert!((c.x + c.w / 2.0 - (p.x + p.w / 2.0)).abs() < 1e-9, "centré");
                assert!(c.y >= p.y + marge - 1e-9 && c.y + c.h <= p.y + p.h - marge + 1e-9);
                match pos {
                    P::Haut => assert!((c.y + c.h - (p.y + p.h - marge)).abs() < 1e-9),
                    P::Bas => assert!((c.y - (p.y + marge)).abs() < 1e-9),
                    P::Centre => assert!((c.y + c.h / 2.0 - (p.y + p.h / 2.0)).abs() < 1e-9),
                }
            }
        }
        // Un format en largeur : le côté suit la hauteur, la plus courte.
        let large = Rect {
            x: 0.0,
            y: 0.0,
            w: 280.0,
            h: 210.0,
        };
        let c = cadre_quatrieme(&large, &photo_q(P::Centre, T::Grande));
        assert!((c.w - 2.0 / 3.0 * 210.0 * (1.0 - 2.0 * TITLE_INSET)).abs() < 1e-9);
    }

    /// Le texte prend la bande libre : sous la photo quand elle est en haut ou
    /// au centre, au-dessus quand elle est en bas, une interligne à l'écart.
    #[test]
    fn le_texte_prend_la_bande_que_la_photo_laisse() {
        use crate::model::{PositionQuatrieme as P, TailleQuatrieme as T};
        let mut c = Cover {
            back_text: "Pour Marie.\nEt la suite.".into(),
            ..Default::default()
        };
        for pos in [P::Haut, P::Centre, P::Bas] {
            c.back_photo = Some(photo_q(pos, T::Moyenne));
            let q = quatrieme(&PANNEAU, 7.0, &c, 10.5, &mesure_simple);
            let cadre = q.cadre.clone().unwrap();
            assert_eq!(q.lignes.len(), 2, "{pos:?}");
            assert_eq!(q.coupees, 0);
            let mm = 10.5 * PT_TO_MM;
            for l in &q.lignes {
                if pos == P::Bas {
                    assert!(
                        l.y - mm * ENCRE_BAS > cadre.y + cadre.h,
                        "{pos:?} : au-dessus"
                    );
                } else {
                    assert!(l.y + mm * ENCRE_HAUT < cadre.y, "{pos:?} : dessous");
                }
            }
            assert_eq!(q.ecarts(&PANNEAU, 7.0), (0, 0), "{pos:?}");
        }
    }

    /// Ce qui ne tient pas se compte au lieu de disparaître : un texte trop
    /// long sous une grande photo laisse des lignes non imprimées, et un mot
    /// plus large que la page sort du panneau.
    #[test]
    fn ce_qui_ne_tient_pas_se_compte() {
        use crate::model::{PositionQuatrieme as P, TailleQuatrieme as T};
        let long = vec!["ligne"; 60].join("\n");
        let c = Cover {
            back_text: long,
            back_photo: Some(photo_q(P::Haut, T::Grande)),
            ..Default::default()
        };
        let q = quatrieme(&PANNEAU, 7.0, &c, 10.5, &mesure_simple);
        assert!(q.coupees > 0, "{}", q.lignes.len());
        assert_eq!(q.lignes.len() + q.coupees, 60);
        assert!(q.ecarts(&PANNEAU, 7.0).0 > 0);

        let mot = Cover {
            back_text: "x".repeat(110),
            ..Default::default()
        };
        let q = quatrieme(&PANNEAU, 7.0, &mot, 10.5, &mesure_simple);
        assert!(q.trop_large);
        assert_eq!(q.ecarts(&PANNEAU, 7.0), (1, 0), "plus large que la page");
        // Plus large que la boîte, pas que la page : la marge avertit.
        let mot = Cover {
            back_text: "x".repeat(94),
            ..Default::default()
        };
        let q = quatrieme(&PANNEAU, 7.0, &mot, 10.5, &mesure_simple);
        assert_eq!(q.ecarts(&PANNEAU, 7.0), (0, 1), "dans la bande sûre");
    }

    /// La feuille porte la photo de quatrième dans son cadre, et le texte
    /// dans sa face propre, à sa taille ; le feuillet volant aussi.
    #[test]
    fn la_quatrieme_porte_sa_photo_et_sa_face() {
        use crate::model::{PositionQuatrieme as P, TailleQuatrieme as T};
        let dir = std::env::temp_dir().join(format!("booklibre-quatrieme-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let img = image::RgbImage::from_pixel(1600, 1600, image::Rgb([70, 110, 160]));
        image::DynamicImage::ImageRgb8(img)
            .save_with_format(dir.join("a.jpg"), image::ImageFormat::Jpeg)
            .unwrap();
        fs::write(dir.join("objet-Essai.ttf"), font::FONT_DATA).unwrap();
        let mut album = album_de(24);
        album.root = dir.to_string_lossy().to_string();
        album.cover = Some(Cover {
            title: "Corse".into(),
            photo: Some(crate::model::Slot::new("a.jpg".into(), [0.5, 0.5])),
            back_text: "Pour Marie.".into(),
            back_photo: Some(photo_q(P::Bas, T::Petite)),
            back_police: Some(crate::model::Police {
                fichier: "objet-Essai.ttf".into(),
                postscript: "Essai".into(),
                nom: "Essai".into(),
            }),
            back_taille_pt: Some(14.0),
            ..Default::default()
        });
        crate::build::write_album_json(&dir, &album).unwrap();
        let cp = PrinterProfile::par_id("lulu").unwrap();
        let out = dir.join("album-cover.pdf");
        render_cover_pdf_at(&dir, cp, &out, instant()).expect("rendu");
        let flux = flux_de(&fs::read(&out).unwrap());
        let g = geometry(&album, cp);
        let c = cadre_quatrieme(
            &g.back,
            album.cover.as_ref().unwrap().back_photo.as_ref().unwrap(),
        );
        let pt = |mm: f64| format!("{:.2}", mm * 72.0 / 25.4);
        let attendu = format!("q {} {} {} {} re W n", pt(c.x), pt(c.y), pt(c.w), pt(c.h));
        assert!(flux.contains(&attendu), "cadre {attendu} absent : {flux}");
        assert!(
            flux.contains("/Im1 Do") && flux.contains("/Im0 Do"),
            "{flux}"
        );
        let quatrieme = flux
            .lines()
            .find(|l| l.contains("/F2 "))
            .expect("texte en face 2");
        assert!(quatrieme.contains("/F2 14"), "à sa taille : {quatrieme}");

        let mut w = PdfWriter::new(&album, &dir);
        add_cover_page(
            &mut w,
            &album,
            PrinterProfile::par_id("prodigi").unwrap(),
            Face::Quatrieme,
        )
        .unwrap();
        let feuillet = dir.join("feuillet.pdf");
        w.save(&feuillet).unwrap();
        let flux = flux_de(&fs::read(&feuillet).unwrap());
        assert!(flux.contains("/Im1 Do") && flux.contains("/F2 "), "{flux}");
        let _ = fs::remove_dir_all(&dir);
    }

    /// Les deux photos rétrécies s'impriment dans leur fenêtre, devant comme
    /// derrière ; le texte du dos évite toujours le carré entier.
    #[test]
    fn les_photos_de_couverture_retrecissent_dans_leur_surface() {
        use crate::model::{PositionQuatrieme as P, TailleQuatrieme as T};
        let dir = std::env::temp_dir().join(format!("booklibre-cadre-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(
            1600,
            1600,
            image::Rgb([70, 110, 160]),
        ))
        .save_with_format(dir.join("a.jpg"), image::ImageFormat::Jpeg)
        .unwrap();
        let cadre = Some([0.25, 0.1, 0.5, 0.5]);
        let mut album = album_de(24);
        album.root = dir.to_string_lossy().to_string();
        let mut devant = crate::model::Slot::new("a.jpg".into(), [0.5, 0.5]);
        devant.cadre = cadre;
        let mut derriere = photo_q(P::Bas, T::Moyenne);
        derriere.photo.cadre = cadre;
        let cover = Cover {
            title: "Corse".into(),
            photo: Some(devant.clone()),
            back_text: "Pour Marie.".into(),
            back_photo: Some(derriere.clone()),
            ..Default::default()
        };
        album.cover = Some(cover.clone());
        crate::build::write_album_json(&dir, &album).unwrap();
        let cp = PrinterProfile::par_id("lulu").unwrap();
        let out = dir.join("album-cover.pdf");
        render_cover_pdf_at(&dir, cp, &out, instant()).expect("rendu");
        let flux = flux_de(&fs::read(&out).unwrap());
        let g = geometry(&album, cp);
        let pt = |mm: f64| format!("{:.2}", mm * 72.0 / 25.4);
        let carre = cadre_quatrieme(&g.back, &derriere);
        for c in [
            devant.fenetre(&photo_rect(&g)),
            derriere.photo.fenetre(&carre),
        ] {
            let attendu = format!("q {} {} {} {} re W n", pt(c.x), pt(c.y), pt(c.w), pt(c.h));
            assert!(flux.contains(&attendu), "{attendu} absent : {flux}");
        }
        // Un habit appartient aux planches : la couverture l'ignore.
        let habit = Some(crate::habit::Habit {
            angle: 5.0,
            bord_mm: 3.0,
            contour: Some("arche".into()),
        });
        let c = album.cover.as_mut().unwrap();
        c.photo.as_mut().unwrap().habit = habit.clone();
        c.back_photo.as_mut().unwrap().photo.habit = habit;
        crate::build::write_album_json(&dir, &album).unwrap();
        render_cover_pdf_at(&dir, cp, &out, instant()).expect("rendu");
        assert_eq!(flux, flux_de(&fs::read(&out).unwrap()));
        let lignes = |c: &Cover| {
            quatrieme(&PANNEAU, 7.0, c, 10.5, &mesure_simple)
                .lignes
                .iter()
                .map(|l| (l.x, l.y))
                .collect::<Vec<_>>()
        };
        let mut pleine = cover.clone();
        pleine.back_photo.as_mut().unwrap().photo.cadre = None;
        assert_eq!(lignes(&cover), lignes(&pleine));
        let _ = fs::remove_dir_all(&dir);
    }

    /// Pleine, la photo passe sous tout le bloc de titres. Rétrécie, une ligne
    /// n'est sur elle que si elle y tient en entier.
    #[test]
    fn une_ligne_n_est_sur_la_photo_retrecie_que_si_elle_y_tient() {
        let surface = Rect {
            x: 0.0,
            y: 0.0,
            w: 200.0,
            h: 200.0,
        };
        let mut s = crate::model::Slot::new("a.jpg".into(), [0.5, 0.5]);
        assert!(sur_la_photo(&s, &surface, 14.0, 14.0, 30.0, 500.0));
        // La moitié haute : le bloc de titres, en bas, est sur le papier.
        s.cadre = Some([0.0, 0.0, 1.0, 0.5]);
        assert!(!sur_la_photo(&s, &surface, 14.0, 14.0, 30.0, 60.0));
        // La moitié basse le porte, sauf une ligne qui dépasse à droite.
        s.cadre = Some([0.0, 0.5, 0.5, 0.5]);
        assert!(sur_la_photo(&s, &surface, 14.0, 14.0, 30.0, 60.0));
        assert!(!sur_la_photo(&s, &surface, 14.0, 14.0, 30.0, 90.0));
    }

    /// La taille : celle du format sans champ, la sienne bornée sinon.
    #[test]
    fn la_taille_de_la_quatrieme() {
        let mut c = Cover::default();
        assert!((taille_quatrieme(&c, 210.0) - BACK_TEXT_PT_AT_210).abs() < 1e-12);
        assert!((taille_quatrieme(&c, 300.0) - BACK_TEXT_PT_AT_210 * 300.0 / 210.0).abs() < 1e-12);
        c.back_taille_pt = Some(14.0);
        assert_eq!(taille_quatrieme(&c, 210.0), 14.0);
        c.back_taille_pt = Some(0.0);
        assert_eq!(taille_quatrieme(&c, 210.0), BACK_TAILLE_MIN_PT);
        c.back_taille_pt = Some(400.0);
        assert_eq!(taille_quatrieme(&c, 210.0), BACK_TAILLE_MAX_PT);
        c.back_taille_pt = Some(f64::NAN);
        assert!((taille_quatrieme(&c, 210.0) - BACK_TEXT_PT_AT_210).abs() < 1e-12);
    }

    /// The quatrième wraps on the real widths of the face, inside the panel.
    #[test]
    fn the_back_text_wraps_to_the_panel() {
        let long = "Trois semaines de septembre sur la côte est, entre les calanques et \
                    les villages de l'intérieur, avec un appareil et pas de programme.";
        let lines = wrap(&pdf::Ecrivain::incorporee(), long, 100.0, 10.5);
        assert!(lines.len() > 1, "rien n'a été coupé : {lines:?}");
        for l in &lines {
            assert!(
                font::text_width_mm(l, 10.5) <= 100.0,
                "ligne trop large : {l}"
            );
        }
        // Words survive whole.
        assert_eq!(
            lines.join(" ").split_whitespace().count(),
            long.split_whitespace().count()
        );
    }

    /// Blank lines in the quatrième are kept: a dedication has paragraphs.
    #[test]
    fn the_back_text_keeps_its_paragraphs() {
        let lines = wrap(
            &pdf::Ecrivain::incorporee(),
            "Pour Marie.\n\nEt pour la suite.",
            100.0,
            10.5,
        );
        assert_eq!(lines, vec!["Pour Marie.", "", "Et pour la suite."]);
    }

    /// La photo de couverture et celle de quatrième passent par le même
    /// confinement que les planches : un `src` qui sort du dossier arrête le
    /// rendu, en le nommant.
    #[test]
    fn une_photo_de_couverture_hors_du_dossier_est_refusee() {
        let dir =
            std::env::temp_dir().join(format!("booklibre-cover-evasion-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let photos = dir.join("photos");
        fs::create_dir_all(&photos).unwrap();
        let img = image::RgbImage::from_pixel(2400, 1600, image::Rgb([200, 10, 10]));
        image::DynamicImage::ImageRgb8(img)
            .save_with_format(dir.join("secret.jpg"), image::ImageFormat::Jpeg)
            .unwrap();
        let cp = PrinterProfile::par_id("lulu").unwrap();
        for quatrieme in [false, true] {
            let mut album = album_de(48);
            album.root = photos.to_string_lossy().to_string();
            let slot = crate::model::Slot::new("../secret.jpg".into(), [0.5, 0.42]);
            album.cover = Some(Cover {
                title: "Corse".into(),
                photo: (!quatrieme).then(|| slot.clone()),
                back_photo: quatrieme.then(|| crate::model::PhotoQuatrieme {
                    photo: slot.clone(),
                    position: Default::default(),
                    taille: Default::default(),
                }),
                ..Default::default()
            });
            crate::build::write_album_json(&dir, &album).unwrap();
            let out = dir.join("album-cover.pdf");
            let err = render_cover_pdf(&dir, cp, &out).expect_err("couverture rendue");
            assert!(format!("{err:#}").contains("refusé"), "{err:#}");
            if !quatrieme {
                let mut w = crate::pdf::PdfWriter::new(&album, &dir);
                let err =
                    add_cover_page(&mut w, &album, cp, Face::Premiere).expect_err("feuillet rendu");
                assert!(format!("{err:#}").contains("refusé"), "{err:#}");
            }
        }
        let _ = fs::remove_dir_all(&dir);
    }

    /// The sheet the printer receives is measured in the file it receives,
    /// not in the arithmetic above. Renders a real cover and reads its boxes
    /// back out: the definition of done for this part of the session.
    #[test]
    fn the_rendered_sheet_measures_what_the_geometry_promised() {
        let dir = std::env::temp_dir().join(format!("booklibre-cover-{}", std::process::id()));
        let photos = dir.join("photos");
        fs::create_dir_all(&photos).unwrap();
        let img = image::RgbImage::from_pixel(2400, 1600, image::Rgb([70, 110, 160]));
        image::DynamicImage::ImageRgb8(img)
            .save_with_format(photos.join("a.jpg"), image::ImageFormat::Jpeg)
            .unwrap();

        let mut album = album_de(48);
        album.root = photos.to_string_lossy().to_string();
        album.cover = Some(Cover {
            title: "Corse".into(),
            subtitle: "septembre 2013".into(),
            photo: Some(crate::model::Slot::new("a.jpg".into(), [0.5, 0.42])),
            back_text: "Trois semaines sur la côte est.".into(),
            fond: None,
            ..Default::default()
        });
        crate::build::write_album_json(&dir, &album).unwrap();

        let cp = PrinterProfile::par_id("lulu").unwrap();
        let out = dir.join("album-cover.pdf");
        render_cover_pdf(&dir, cp, &out).expect("rendu de la couverture");

        let g = geometry(&album, cp);
        let doc = lopdf::Document::load(&out).expect("relecture");
        let pages = doc.get_pages();
        assert_eq!(pages.len(), 1, "la couverture est une seule feuille");
        let page = doc
            .get_object(*pages.values().next().unwrap())
            .unwrap()
            .as_dict()
            .unwrap();
        let mm = |k: &[u8]| -> Vec<f64> {
            page.get(k)
                .unwrap()
                .as_array()
                .unwrap()
                .iter()
                .map(|o| f64::from(o.as_float().unwrap()) * 25.4 / 72.0)
                .collect()
        };
        let media = mm(b"MediaBox");
        assert!(
            (media[2] - g.media_w).abs() < 0.01,
            "{media:?} contre {}",
            g.media_w
        );
        assert!(
            (media[3] - g.media_h).abs() < 0.01,
            "{media:?} contre {}",
            g.media_h
        );
        // Two pages, a spine and the bleed on each outer edge: the number a
        // supplier checks against their own template.
        assert!(
            (media[2] - (210.0 * 2.0 + cp.dos_mm(96, GRAMMAGE_DEFAUT).unwrap() + 3.0 * 2.0)).abs()
                < 0.01,
            "{media:?}"
        );
        let trim = mm(b"TrimBox");
        assert!((trim[0] - 3.0).abs() < 0.01, "{trim:?}");
        assert!((media[2] - trim[2] - 3.0).abs() < 0.01, "{trim:?}");

        let _ = fs::remove_dir_all(&dir);
    }

    /// L'empreinte de [`feuille_figee`] sans fond, ses dates et son producteur
    /// neutralisés ([`neutre`]) : elle vaut sous tous les fuseaux et à toutes
    /// les versions.
    const EMPREINTE_SANS_FOND: [u8; 16] = [
        230, 107, 154, 83, 173, 120, 138, 160, 207, 185, 157, 28, 242, 35, 64, 3,
    ];

    /// L'instant figé de [`feuille_figee`].
    fn instant() -> chrono::DateTime<chrono::Local> {
        use chrono::TimeZone;
        chrono::Local
            .with_ymd_and_hms(2026, 10, 18, 11, 0, 0)
            .unwrap()
    }

    /// Les octets d'une feuille dont on a masqué les trois écritures de
    /// l'instant — `/CreationDate` et `/ModDate`, les dates du paquet XMP,
    /// l'`/ID` qui en dérive — et le nom du producteur, qui porte la version :
    /// deux fois en clair dans le XMP, deux fois en UTF-16 dans `/Info`
    /// (`/Producer` et `/Creator`). Sans lui, chaque version du logiciel
    /// changeait l'empreinte (trouvé au passage à la 1.1.0). Elles s'écrivent en heure locale, donc le même
    /// instant donne d'autres chiffres en UTC sur la CI qu'en UTC+2 sur le
    /// Mac ; leur longueur, elle, ne bouge pas, ni rien d'autre du fichier.
    /// Chacune doit être trouvée : un masque qui ne masque rien laisserait
    /// le test redevenir dépendant du fuseau sans le dire.
    fn neutre(octets: &[u8]) -> Vec<u8> {
        let t = instant();
        let id: String = crate::pdfx::fingerprint("Corse", t)
            .iter()
            .map(|b| format!("{b:02X}"))
            .collect();
        let producteur = crate::pdfx::producer();
        let utf16: Vec<u8> = producteur
            .encode_utf16()
            .flat_map(u16::to_be_bytes)
            .collect();
        let mut out = octets.to_vec();
        for (motif, m, attendu) in [
            (crate::pdfx::pdf_date(t), None, 2),
            (crate::pdfx::xmp_date(t), None, 3),
            (id.clone(), None, 2),
            (id.to_lowercase(), None, 0),
            (producteur.clone(), None, 2),
            (format!("{producteur} (UTF-16)"), Some(utf16.as_slice()), 2),
        ] {
            let m = m.unwrap_or(motif.as_bytes());
            let mut n = 0;
            let mut i = 0;
            while i + m.len() <= out.len() {
                if &out[i..i + m.len()] == m {
                    out[i..i + m.len()].fill(b'0');
                    n += 1;
                    i += m.len();
                } else {
                    i += 1;
                }
            }
            if attendu > 0 {
                assert_eq!(n, attendu, "{motif} trouvé {n} fois");
            }
        }
        out
    }

    /// Un album de test sans photo, à couverture complète, posé dans un
    /// dossier à lui, et sa feuille rendue à un instant figé. Sans photo, le
    /// fichier ne dépend que de la face du projet et de l'arithmétique : il
    /// rend les mêmes octets sur les trois OS du gate.
    fn feuille_figee(nom: &str, fond: Option<&str>) -> Vec<u8> {
        let dir = std::env::temp_dir().join(format!("booklibre-fond-{nom}-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let mut album = album_de(48);
        album.root = dir.to_string_lossy().to_string();
        album.cover = Some(Cover {
            title: "Corse".into(),
            subtitle: "septembre 2013".into(),
            photo: None,
            back_text: "Trois semaines sur la côte est.".into(),
            fond: fond.map(str::to_string),
            ..Default::default()
        });
        crate::build::write_album_json(&dir, &album).unwrap();
        let out = dir.join("album-cover.pdf");
        render_cover_pdf_at(
            &dir,
            PrinterProfile::par_id("lulu").unwrap(),
            &out,
            instant(),
        )
        .expect("rendu");
        let octets = fs::read(&out).unwrap();
        let _ = fs::remove_dir_all(&dir);
        octets
    }

    /// Sans fond, la feuille ne bouge pas d'un octet : un
    /// album qui n'a pas choisi de couleur ne doit rien voir changer.
    #[test]
    fn sans_fond_la_feuille_est_celle_d_avant_a_l_octet() {
        let octets = feuille_figee("aucun", None);
        assert_eq!(
            crate::export::empreinte(&neutre(&octets)),
            EMPREINTE_SANS_FOND,
            "{} octets",
            octets.len()
        );
    }

    /// Le flux de contenu de la première page d'un PDF, décompressé.
    fn flux_de(octets: &[u8]) -> String {
        let doc = lopdf::Document::load_mem(octets).expect("relecture");
        let page = *doc.get_pages().values().next().unwrap();
        String::from_utf8_lossy(&doc.get_page_content(page).unwrap()).into_owned()
    }

    /// Les cotes de la MediaBox, en points.
    fn media_pt(octets: &[u8]) -> [f64; 2] {
        let doc = lopdf::Document::load_mem(octets).expect("relecture");
        let page = *doc.get_pages().values().next().unwrap();
        let d = doc.get_object(page).unwrap().as_dict().unwrap();
        let m = d.get(b"MediaBox").unwrap().as_array().unwrap();
        [
            f64::from(m[2].as_float().unwrap()),
            f64::from(m[3].as_float().unwrap()),
        ]
    }

    /// Le fond est un aplat de la feuille entière, fond perdu compris, posé
    /// avant tout le reste : la photo et le texte passent dessus. La règle
    /// est mesurée dans le fichier, pas dans l'arithmétique.
    #[test]
    fn un_fond_couvre_toute_la_feuille_fond_perdu_compris() {
        let octets = feuille_figee("noir", Some("#1a1a1a"));
        let flux = flux_de(&octets);
        let premiere = flux.lines().next().unwrap_or_default();
        let ops: Vec<&str> = premiere.split_whitespace().collect();
        let c = 26.0 / 255.0;
        assert_eq!(&ops[..2], ["q", &c.to_string()], "{premiere}");
        assert_eq!(ops[4], "rg", "{premiere}");
        assert_eq!(
            &ops[5..7],
            ["0", "0"],
            "l'aplat part du coin de la feuille : {premiere}"
        );
        assert_eq!(&ops[9..], ["re", "f", "Q"], "{premiere}");
        let [w, h] = media_pt(&octets);
        let (aw, ah): (f64, f64) = (ops[7].parse().unwrap(), ops[8].parse().unwrap());
        assert!(aw >= w && aw - w < 0.02, "{aw} contre {w}");
        assert!(ah >= h && ah - h < 0.02, "{ah} contre {h}");
        assert_ne!(
            crate::export::empreinte(&neutre(&octets)),
            EMPREINTE_SANS_FOND
        );
    }

    /// Une valeur hors `#rrggbb` est ignorée : la feuille est celle d'un album
    /// sans fond, à l'octet, et l'album s'exporte.
    #[test]
    fn un_fond_illisible_rend_la_feuille_sans_fond() {
        for gate in ["terracotta", "#abc", "#12345g"] {
            let octets = feuille_figee("gate", Some(gate));
            assert_eq!(
                crate::export::empreinte(&neutre(&octets)),
                EMPREINTE_SANS_FOND,
                "{gate}"
            );
        }
    }

    /// Le texte sans photo dessous suit le fond : sur du noir il passe au
    /// blanc papier, sur du crème il garde l'encre. Dos et quatrième compris.
    #[test]
    fn le_texte_prend_l_encre_lisible_sur_le_fond() {
        let encre = |fond: &str| {
            let flux = flux_de(&feuille_figee(&format!("encre-{}", &fond[1..]), Some(fond)));
            let papier = format!("{} {} {} rg", PAPER[0], PAPER[1], PAPER[2]);
            let ink = format!(
                "{} {} {} rg",
                pdf::TEXT_INK[0],
                pdf::TEXT_INK[1],
                pdf::TEXT_INK[2]
            );
            // Une ligne de texte par couleur rencontrée : titre, sous-titre,
            // dos et quatrième, aucune photo dessous.
            let textes: Vec<&str> = flux.lines().filter(|l| l.contains("Tj")).collect();
            assert_eq!(textes.len(), 4, "{flux}");
            (
                textes.iter().filter(|l| l.contains(&papier)).count(),
                textes.iter().filter(|l| l.contains(&ink)).count(),
            )
        };
        assert_eq!(
            encre("#1a1a1a"),
            (4, 0),
            "sur du noir, tout passe au papier"
        );
        assert_eq!(encre("#f3ead8"), (0, 4), "sur du crème, l'encre reste");
    }

    /// Le feuillet volant d'un fournisseur qui relie un seul fichier porte le
    /// même aplat, sur toute la feuille fond perdu compris, sous la photo de
    /// la première comme sous la quatrième.
    #[test]
    fn le_feuillet_porte_le_fond_aussi() {
        let dir =
            std::env::temp_dir().join(format!("booklibre-feuillet-fond-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let img = image::RgbImage::from_pixel(2400, 1600, image::Rgb([70, 110, 160]));
        image::DynamicImage::ImageRgb8(img)
            .save_with_format(dir.join("a.jpg"), image::ImageFormat::Jpeg)
            .unwrap();
        let mut album = album_de(12);
        album.root = dir.to_string_lossy().to_string();
        album.cover = Some(Cover {
            title: "Corse".into(),
            subtitle: String::new(),
            photo: Some(crate::model::Slot::new("a.jpg".into(), [0.5, 0.42])),
            back_text: "Pour Marie.".into(),
            fond: Some("#f3ead8".into()),
            ..Default::default()
        });
        let gen = PrinterProfile::par_id("generique").unwrap();
        for (face, nom) in [(Face::Premiere, "premiere"), (Face::Quatrieme, "quatrieme")] {
            let mut w = PdfWriter::new(&album, &dir);
            add_cover_page(&mut w, &album, gen, face).unwrap();
            let path = dir.join(format!("{nom}.pdf"));
            w.save(&path).unwrap();
            let octets = fs::read(&path).unwrap();
            let flux = flux_de(&octets);
            let premiere = flux.lines().next().unwrap_or_default();
            let ops: Vec<&str> = premiere.split_whitespace().collect();
            assert_eq!(ops.len(), 12, "{nom} : {flux}");
            assert_eq!(ops[0], "q", "{nom} : {premiere}");
            assert_eq!(ops[4], "rg", "{nom} : {premiere}");
            assert_eq!(&ops[5..7], ["0", "0"], "{nom} : {premiere}");
            assert_eq!(&ops[9..], ["re", "f", "Q"], "{nom} : {premiere}");
            let [w, h] = media_pt(&octets);
            let (aw, ah): (f64, f64) = (ops[7].parse().unwrap(), ops[8].parse().unwrap());
            assert!(aw >= w && aw - w < 0.02, "{nom} : {aw} contre {w}");
            assert!(ah >= h && ah - h < 0.02, "{nom} : {ah} contre {h}");
            assert!(w > 210.0 * 72.0 / 25.4, "{nom} : fond perdu compris");
            if face == Face::Premiere {
                assert!(flux.contains(" Do"), "la photo passe sur l'aplat : {flux}");
            }
        }
        let _ = fs::remove_dir_all(&dir);
    }

    /// A leaf is one panel, trimmed on four sides, with no spine and no fold.
    /// The face it does not carry gets no surface, so nothing of the back
    /// cover can land on the front.
    #[test]
    fn a_cover_leaf_is_one_panel_and_no_spine() {
        let a = album_de(24);
        let pr = PrinterProfile::par_id("prodigi").unwrap();

        let devant = page_geometry(&a, pr, Face::Premiere);
        assert!(devant.spine.is_none(), "une feuille volante n'a pas de dos");
        // Prodigi builds the bleed itself: the leaf is the finished page.
        assert!((devant.media_w - 210.0).abs() < 1e-9, "{}", devant.media_w);
        assert!((devant.media_h - 210.0).abs() < 1e-9, "{}", devant.media_h);
        assert!((devant.front.w - 210.0).abs() < 1e-9);
        assert_eq!(
            devant.back.w, 0.0,
            "la quatrième n'est pas sur cette feuille"
        );

        let derriere = page_geometry(&a, pr, Face::Quatrieme);
        assert!((derriere.back.w - 210.0).abs() < 1e-9);
        assert_eq!(
            derriere.front.w, 0.0,
            "la première n'est pas sur cette feuille"
        );

        // A profile that asks for bleed gets it on all four edges, because a
        // leaf is cut on all four: this is not half a flat sheet.
        let gen = PrinterProfile::par_id("generique").unwrap();
        let g = page_geometry(&a, gen, Face::Premiere);
        assert!((g.media_w - (210.0 + 6.0)).abs() < 1e-9, "{}", g.media_w);
        assert!((g.media_h - (210.0 + 6.0)).abs() < 1e-9, "{}", g.media_h);
    }

    /// The one that matters: a supplier who binds a single file must find the
    /// front cover on page one and the back cover on the last page. Sending
    /// the interior alone binds the whole book one page out of place, and the
    /// file is valid, so nothing but this test catches it.
    #[test]
    fn a_single_file_supplier_gets_the_cover_inside_the_interior() {
        // Its own name: `booklibre-print-` is already taken by a print.rs test
        // that removes the folder while this one is still writing into it.
        let dir = std::env::temp_dir().join(format!("booklibre-couv-int-{}", std::process::id()));
        let photos = dir.join("photos");
        fs::create_dir_all(&photos).unwrap();
        let img = image::RgbImage::from_pixel(2400, 1600, image::Rgb([70, 110, 160]));
        image::DynamicImage::ImageRgb8(img)
            .save_with_format(photos.join("a.jpg"), image::ImageFormat::Jpeg)
            .unwrap();

        let mut album = album_de(4);
        album.root = photos.to_string_lossy().to_string();
        for spread in &mut album.spreads {
            spread.slots = vec![crate::model::Slot::new("a.jpg".into(), [0.5, 0.5])];
        }
        album.cover = Some(Cover {
            title: "Corse".into(),
            subtitle: "septembre 2013".into(),
            photo: Some(crate::model::Slot::new("a.jpg".into(), [0.5, 0.42])),
            back_text: "Trois semaines sur la côte est.".into(),
            fond: None,
            ..Default::default()
        });
        crate::build::write_album_json(&dir, &album).unwrap();

        let largeurs = |profil: &'static PrinterProfile, nom: &str| -> Vec<f64> {
            let out = dir.join(format!("album-print-{nom}.pdf"));
            print::render_print_pdf(&dir, profil, &out, &|_| {}, &|| false).expect("rendu");
            let doc = lopdf::Document::load(&out).expect("relecture");
            let pages = doc.get_pages();
            let mut ids: Vec<_> = pages.iter().collect();
            ids.sort_by_key(|(n, _)| **n);
            ids.iter()
                .map(|(_, id)| {
                    let page = doc.get_object(**id).unwrap().as_dict().unwrap();
                    let media = page.get(b"MediaBox").unwrap().as_array().unwrap();
                    f64::from(media[2].as_float().unwrap()) * 25.4 / 72.0
                })
                .collect()
        };

        // Prodigi: the book block between two cover leaves. It binds page by
        // page, so four spreads make eight interior pages — the first spread's
        // recto, then both pages of the other three, then the blank verso —
        // and the file is ten pages long.
        let pr = largeurs(PrinterProfile::par_id("prodigi").unwrap(), "prodigi");
        assert_eq!(
            pr.len(),
            10,
            "8 pages de livre plus les deux couvertures : {pr:?}"
        );
        assert!(
            (pr[0] - 210.0).abs() < 0.01,
            "première de couverture : {pr:?}"
        );
        assert!(
            (pr[9] - 210.0).abs() < 0.01,
            "quatrième de couverture : {pr:?}"
        );
        // A leaf is the trimmed page, an interior page is that page plus the
        // bleed the album carries: they are close in width and the file has
        // to keep them apart, which is what the count above says.
        for (i, w) in pr[1..9].iter().enumerate() {
            assert!((w - 213.0).abs() < 0.01, "page {} : {pr:?}", i + 1);
        }

        // Lulu binds two files, so its interior stays an interior, and it
        // imposes our spreads itself: four sheets of two pages each.
        let lu = largeurs(PrinterProfile::par_id("lulu").unwrap(), "lulu");
        assert_eq!(lu.len(), 4, "quatre planches doubles : {lu:?}");
        assert!(lu.iter().all(|w| (w - 426.0).abs() < 0.01), "{lu:?}");

        let _ = fs::remove_dir_all(&dir);
    }
}
