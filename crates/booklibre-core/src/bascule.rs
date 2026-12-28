//! La bascule : le même album dans un autre format.
//!
//! Changing the trim size rebuilds half of what an album is — the margins,
//! the cell shapes, the cover sheet, the printed resolution. What it must
//! **not** rebuild is the album: the same spreads, in the same order, holding
//! the same photographs. A bascule that recomposes is a bascule that destroys
//! the work by hand, which is the reproach the project makes of CEWE and of
//! Saal, and the reason wave 3 exists.
//!
//! So this is not a recomposition. [`crate::build::build_album`] with
//! `pinned` rebuilds everything not pinned; the bascule rebuilds nothing. It
//! carries every spread across and re-fits only what stopped fitting.
//!
//! **It decodes no photograph.** The only thing it measures on one is its
//! pixel size (the bilan also measures the free texts, in the album's faces). An album carrying a relevé ([`crate::releve`]) gives
//! it in one file, and that album may hold no photograph at all — which is
//! what makes the bascule verifiable in full in the portable gate, on the
//! three OS. An album composed *from* photographs carries no relevé, and the
//! sizes then come from the originals' own headers: a few bytes per file,
//! never a decode. Either way a bascule answers in a second rather than in
//! the minutes a recomposition costs.
//!
//! Three things can change, and nothing else: `trim_mm`, the `template` of a
//! spread whose photos would betray their new cells, and the box of a free
//! object, which follows the page (`replacer_objet`). Everything the bilan
//! names is something a human would otherwise have discovered too late.

use crate::audit::MIN_EFFECTIVE_PPI;
use crate::cover;
use crate::gabarit;
use crate::model::{Album, Contenu, Objet, Size, Spread};
use crate::pdf::{self, Rect, SpreadGeometry};
use crate::print;
use crate::printer::PrinterProfile;
use anyhow::Result;
use serde::Serialize;
use std::collections::{BTreeSet, HashMap};

/// Pixel sizes of the album's photographs, EXIF orientation applied, keyed by
/// the path a `Slot` carries (relative to the album root). Built from the
/// relevé: see [`tailles_du_releve`].
pub type Tailles = HashMap<String, (u32, u32)>;

/// One photograph the new format pushes under the printable floor. The first
/// section of the bilan, because it is the only damage a hand cannot undo:
/// a template that no longer suits is visible and switchable, a photo short
/// of pixels needs another photograph.
#[derive(Debug, Clone, Serialize)]
pub struct SousResolution {
    /// 1-based, like every index the interface shows.
    pub planche: usize,
    pub src: String,
    pub ppi_avant: f64,
    pub ppi_apres: f64,
}

/// A spread whose template stopped fitting and was given another one.
#[derive(Debug, Clone, Serialize)]
pub struct Repli {
    pub planche: usize,
    pub avant: String,
    pub apres: String,
}

/// A spread whose template stopped fitting and was kept anyway, no template
/// of the same capacity being fit for its photos. Kept rather than shrunk:
/// a smaller template drops photographs, and a photograph lost to a bascule
/// is exactly what this module refuses. A betrayed cell is visible, the
/// linter counts it, and one click changes it.
#[derive(Debug, Clone, Serialize)]
pub struct Inapte {
    pub planche: usize,
    pub gabarit: String,
    /// How far the worst photo is from its cell, ×1 being a perfect match.
    pub trahison: f64,
}

/// What a bascule did, and what it cost. Data, not a sentence: the CLI
/// prints it, the interface renders it, and a test reads it.
#[derive(Debug, Clone, Serialize)]
pub struct Bilan {
    pub trim_avant: Size,
    pub trim_apres: Size,
    pub planches: usize,
    /// Spreads carried across with their template untouched. On a healthy
    /// bascule this is very nearly `planches`.
    pub planches_inchangees: usize,
    /// Photographs the new format pushes under [`MIN_EFFECTIVE_PPI`], having
    /// been above it. The bascule's own damage.
    pub sous_resolution: Vec<SousResolution>,
    /// Photographs already under the floor before the bascule. Not this
    /// operation's doing, and not hidden either.
    pub deja_sous_resolution: usize,
    pub replis: Vec<Repli>,
    pub inaptes: Vec<Inapte>,
    /// Pinned spreads (edited or locked) whose template had to move. A
    /// geometry change happens under everyone; the flag shields from a
    /// recomposition, not from the page changing shape. Named here because
    /// « aucune planche éditée perdue sans être nommée ».
    pub epinglees_touchees: Vec<usize>,
    /// Photographs absent from the relevé: their spreads were carried across
    /// untouched rather than judged on a measurement nobody has.
    pub tailles_manquantes: Vec<String>,
    /// True when the front-cover photograph falls under the floor. The cover
    /// is the largest printed image of the book, so an enlargement hits it
    /// first.
    pub couverture_sous_resolution: Option<SousResolution>,
    /// Les planches où un texte posé à la main tenait dans sa boîte et n'y
    /// tient plus : son corps s'est arrêté au plancher de l'éditeur. Rempli
    /// par [`bascule_dossier`] seule, qui a les polices de l'album.
    pub textes_a_l_etroit: Vec<usize>,
    /// Les planches dont la disposition change et qui avaient des photos
    /// penchées, bordées ou découpées à la main : elles y redeviennent droites.
    pub habits_perdus: Vec<usize>,
}

impl Bilan {
    /// Nothing was rebuilt and nothing was lost.
    pub fn sans_degat(&self) -> bool {
        self.sous_resolution.is_empty()
            && self.inaptes.is_empty()
            && self.couverture_sous_resolution.is_none()
            && self.textes_a_l_etroit.is_empty()
    }
}

/// The photo sizes of a relevé, keyed the way a `Slot` names its photograph.
///
/// Through `Releve::src`, and never through `path` directly: `Releve::lire`
/// recomposes every path from the root the file names, so a fiche read back
/// carries `corse-2013/photo.jpg` where a slot carries `photo.jpg`. Keyed on
/// the raw path the map matches nothing at all, and the bascule then reports
/// every spread as untouched — a no-op that looks exactly like a success, on
/// precisely the albums this path exists to serve.
pub fn tailles_du_releve(releve: &crate::releve::Releve) -> Tailles {
    releve
        .photos
        .iter()
        .map(|p| (releve.src(&p.path), p.orig))
        .collect()
}

/// Every photograph's **original** pixel size, for one album folder.
///
/// Original, and never a thumbnail's: the aspect ratio would survive the
/// reduction, but the resolution would not, and a bascule judging 1600 px
/// thumbnails would declare the whole album under the printable floor. The
/// two things this module measures need the same number, so `Tailles` means
/// one thing only.
///
/// Two sources, in order. A relevé answers everything and costs one file —
/// that is the portable path, and an album composed without photographs has
/// nothing else. Otherwise the originals' own headers answer, which is a
/// read of a few bytes per file and never a decode. A photograph neither can
/// account for is simply absent from the map: its spread is then carried
/// across untouched and named in the bilan, rather than judged on a guess.
pub fn tailles_du_dossier(dir: &std::path::Path, album: &Album) -> Result<Tailles> {
    if let Some(releve) = crate::releve::Releve::dans_album(dir)? {
        return Ok(tailles_du_releve(&releve));
    }
    let root = std::path::Path::new(&album.root);
    let mut out = Tailles::new();
    let mut srcs: BTreeSet<&str> = album
        .spreads
        .iter()
        .flat_map(|s| s.slots.iter())
        .map(|s| s.src.as_str())
        .collect();
    if let Some(slot) = album.cover.as_ref().and_then(|c| c.photo.as_ref()) {
        srcs.insert(slot.src.as_str());
    }
    let racine = crate::confinement::Racine::new(root);
    for src in srcs {
        // Two traps, both measured rather than guessed. One:
        // `heic::dimensions` and never `image::image_dimensions`, the former
        // being the project's one dispatch — the direct call silently lost
        // every iPhone photograph, 31 of mauritanie-2019's. Two: the EXIF
        // orientation must be applied, because `Photo::orig` is oriented and
        // a raw header is not — without it every rotated photograph reads
        // landscape when it is portrait, and the two paths disagreed on
        // three sets out of three.
        // A src refused by `confinement` has no size, like a missing file.
        let Ok(p) = racine.chemin(src) else {
            continue;
        };
        if let Ok(taille) = crate::heic::oriented_dimensions(&p, crate::meta::read(&p).orientation)
        {
            out.insert(src.to_string(), taille);
        }
    }
    Ok(out)
}

/// The same album in another format, read from and written back to a folder.
///
/// `album.origin.json` is never touched: it is the reprise's reference, and
/// 3.3 decides the rest. The previous `album.json` survives as `.bak`, like
/// every other save.
pub fn bascule_dossier(
    dir: &std::path::Path,
    trim: Size,
    profil: &PrinterProfile,
    ecrire: bool,
) -> Result<(Album, Bilan)> {
    let album: Album = crate::portable::lire(dir)?;
    let tailles = tailles_du_dossier(dir, &album)?;
    let (apres, mut bilan) = bascule(&album, trim, &tailles, profil);
    bilan.textes_a_l_etroit = textes_a_l_etroit(dir, &album, &apres);
    if ecrire {
        crate::build::write_album_json(dir, &apres)?;
    }
    Ok((apres, bilan))
}

/// Les planches (à partir de 1) où un texte libre déborde après la bascule et
/// ne débordait pas avant, mesuré dans les faces de l'album comme le linter.
fn textes_a_l_etroit(dir: &std::path::Path, avant: &Album, apres: &Album) -> Vec<usize> {
    let livre = crate::font::face_album_fiche(dir, avant.police.as_ref());
    let mesure = |s: &str, pt: f64| livre.face.largeur_mm(s, pt);
    let faces = crate::audit::faces_des_objets(dir, avant);
    let face_objet = |o: &Objet| faces.get(&o.police_texte()?.fichier).map(|f| &**f);
    let deborde = |spread: &Spread, g: &pdf::SpreadGeometry| -> BTreeSet<usize> {
        crate::scene::Scene::of_avec(spread, g, &mesure, &face_objet)
            .objects
            .iter()
            .filter_map(|o| match o.role {
                crate::scene::Role::FreeText {
                    index,
                    overflow,
                    trop_large,
                    ..
                } if overflow || trop_large => Some(index),
                _ => None,
            })
            .collect()
    };
    let (g_avant, g_apres) = (pdf::geometry(avant), pdf::geometry(apres));
    avant
        .spreads
        .iter()
        .zip(&apres.spreads)
        .enumerate()
        .filter(|(_, (av, ap))| !deborde(ap, &g_apres).is_subset(&deborde(av, &g_avant)))
        .map(|(i, _)| i + 1)
        .collect()
}

/// The same album, in another format.
///
/// `tailles` comes from the relevé; a photograph missing from it leaves its
/// spread untouched and its name in the bilan, never a silent judgement on a
/// measurement nobody has.
pub fn bascule(
    album: &Album,
    trim: Size,
    tailles: &Tailles,
    profil: &PrinterProfile,
) -> (Album, Bilan) {
    let mut apres = album.clone();
    apres.trim_mm = trim;
    // Une taille réglée sur la couverture suit la page, comme celles du format :
    // le titre garde sa place dans la largeur. Jamais bornée ici, `cover` borne
    // à la lecture : un aller-retour rend la taille de départ.
    if let Some(c) = apres.cover.as_mut() {
        let echelle = trim.w / album.trim_mm.w;
        for taille in [
            &mut c.title_taille_pt,
            &mut c.subtitle_taille_pt,
            &mut c.back_taille_pt,
        ] {
            *taille = taille.map(|pt| pt * echelle);
        }
    }

    let g_avant = pdf::geometry(album);
    let g_apres = pdf::geometry(&apres);

    let mut bilan = Bilan {
        trim_avant: album.trim_mm,
        trim_apres: trim,
        planches: album.spreads.len(),
        planches_inchangees: 0,
        sous_resolution: Vec::new(),
        deja_sous_resolution: 0,
        replis: Vec::new(),
        inaptes: Vec::new(),
        epinglees_touchees: Vec::new(),
        tailles_manquantes: Vec::new(),
        couverture_sous_resolution: None,
        textes_a_l_etroit: Vec::new(),
        habits_perdus: Vec::new(),
    };

    let mut manquantes = BTreeSet::new();

    // 1. The templates. Every spread keeps its photographs; only the name of
    //    the layout may move, and only when the new cells would betray them.
    for (i, spread) in apres.spreads.iter_mut().enumerate() {
        let planche = i + 1;
        // A text page, the colophon, a breathing page: no photograph, no
        // cell, nothing a ratio can betray.
        if spread.slots.is_empty() {
            bilan.planches_inchangees += 1;
            continue;
        }

        // In slot order, and only in slot order: `gabarit::trahison` zips
        // these against the spread's rectangles. A spread carrying the same
        // photograph twice is ordinary, so a map lookup is fine — the order
        // it is read back in is not.
        let mut aspects = Vec::with_capacity(spread.slots.len());
        for slot in &spread.slots {
            match tailles.get(&slot.src) {
                Some(&(w, h)) if w > 0 && h > 0 => aspects.push(f64::from(w) / f64::from(h)),
                _ => {
                    manquantes.insert(slot.src.clone());
                }
            }
        }
        if aspects.len() != spread.slots.len() {
            // Judged on nothing, so judged not at all.
            bilan.planches_inchangees += 1;
            continue;
        }

        let courant = gabarit::spec(&spread.template);
        let tient = courant
            .map(|s| gabarit::trahison(s, &aspects, &g_apres) <= crate::audit::ASPECT_BETRAYAL)
            .unwrap_or(false);
        if tient {
            bilan.planches_inchangees += 1;
            continue;
        }

        match replacant(&spread.template, &aspects, &g_apres) {
            Some(choisi) => {
                bilan.replis.push(Repli {
                    planche,
                    avant: spread.template.clone(),
                    apres: choisi.to_string(),
                });
                if spread.pinned() {
                    bilan.epinglees_touchees.push(planche);
                }
                if spread.slots.iter().any(|s| s.habit.is_some()) {
                    bilan.habits_perdus.push(planche);
                }
                spread.template = choisi.to_string();
                spread.photos_pleines();
            }
            None => {
                bilan.inaptes.push(Inapte {
                    planche,
                    gabarit: spread.template.clone(),
                    trahison: courant
                        .map(|s| gabarit::trahison(s, &aspects, &g_apres))
                        .unwrap_or(f64::INFINITY),
                });
            }
        }
    }

    // Les objets libres : aucun gabarit ne les replace, donc la bascule le fait.
    for spread in &mut apres.spreads {
        suivre_la_page(spread, album.trim_mm, trim, album.bleed_mm);
    }

    // 2. The resolution, once the templates have settled: the rectangle a
    //    photograph prints into is the one it ends up in, not the one it
    //    started from.
    for (i, (av, ap)) in album.spreads.iter().zip(&apres.spreads).enumerate() {
        let rects_avant = pdf::cases_de(av, &g_avant);
        let rects_apres = pdf::cases_de(ap, &g_apres);
        for (ci, slot) in ap.slots.iter().enumerate() {
            let (Some(&(w, h)), Some(ra), Some(rb)) = (
                tailles.get(&slot.src),
                rects_avant.get(ci),
                rects_apres.get(ci),
            ) else {
                continue;
            };
            let avant = print::effective_ppi(&ra.rect, w, h, slot.zoom);
            let apres_ppi = print::effective_ppi(&rb.rect, w, h, slot.zoom);
            if apres_ppi < MIN_EFFECTIVE_PPI {
                if avant < MIN_EFFECTIVE_PPI {
                    bilan.deja_sous_resolution += 1;
                } else {
                    bilan.sous_resolution.push(SousResolution {
                        planche: i + 1,
                        src: slot.src.clone(),
                        ppi_avant: avant,
                        ppi_apres: apres_ppi,
                    });
                }
            }
        }
    }

    // 3. The cover. Free to regenerate — its photograph is a `Slot` like any
    //    other and its focal has been ratio-invariant since 3.1 — but it is
    //    the biggest image in the book, so it is the first to run out of
    //    pixels when the format grows.
    if let (Some(c_av), Some(c_ap)) = (album.cover.as_ref(), apres.cover.as_ref()) {
        if let (Some(slot), Some(&(w, h))) = (
            c_ap.photo.as_ref(),
            c_ap.photo.as_ref().and_then(|s| tailles.get(&s.src)),
        ) {
            let _ = c_av;
            let ra = slot.fenetre(&cover::photo_rect(&cover::geometry(album, profil)));
            let rb = slot.fenetre(&cover::photo_rect(&cover::geometry(&apres, profil)));
            let avant = print::effective_ppi(&ra, w, h, slot.zoom);
            let apres_ppi = print::effective_ppi(&rb, w, h, slot.zoom);
            if apres_ppi < MIN_EFFECTIVE_PPI {
                bilan.couverture_sous_resolution = Some(SousResolution {
                    planche: 0,
                    src: slot.src.clone(),
                    ppi_avant: avant,
                    ppi_apres: apres_ppi,
                });
            }
        }
    }

    bilan.tailles_manquantes = manquantes.into_iter().collect();
    (apres, bilan)
}

/// Les bornes du champ de corps de l'éditeur (`CORPS_MIN` et `CORPS_MAX`,
/// `ObjetBloc.tsx`) : la bascule ne pousse aucun bloc au-delà.
const CORPS_MIN_PT: f64 = 5.0;
const CORPS_MAX_PT: f64 = 96.0;

/// Les objets libres d'une planche suivent la page, d'un format à l'autre. Au
/// même format, rien ne bouge, pas même d'un arrondi.
pub(crate) fn suivre_la_page(spread: &mut Spread, avant: Size, apres: Size, fond_perdu: f64) {
    if (avant.w, avant.h) == (apres.w, apres.h) {
        return;
    }
    for objet in &mut spread.objets {
        replacer_objet(objet, avant, apres, fond_perdu);
    }
}

/// Un objet libre suit la page. Son centre garde sa place relative dans la
/// planche rognée, et sa boîte prend **une seule** échelle, la plus petite des
/// deux : rien ne se déforme, l'angle ne bouge pas, et ce qui tenait dans la
/// page (ou d'un côté du pli) y tient encore. Le corps et l'interligne d'un
/// bloc suivent la boîte.
///
/// Au bord exact, l'arrondi est l'affaire des juges ([`crate::scene::ARRONDI_MM`]).
/// Rogner la boîte ici ferait déborder un texte ajusté à sa boîte.
fn replacer_objet(o: &mut Objet, avant: Size, apres: Size, fond_perdu: f64) {
    let (kx, ky) = (apres.w / avant.w, apres.h / avant.h);
    let k = kx.min(ky);
    // Un format absurde, écrit à la main : on ne touche à rien.
    if !(k > 0.0 && kx.is_finite() && ky.is_finite()) {
        return;
    }
    let cx = fond_perdu + (o.x + o.w / 2.0 - fond_perdu) * kx;
    let cy = fond_perdu + (o.y + o.h / 2.0 - fond_perdu) * ky;
    if k != 1.0 {
        o.w *= k;
        o.h *= k;
        if let Contenu::Texte {
            taille_pt,
            interligne_mm,
            ..
        } = &mut o.contenu
        {
            let corps = *taille_pt;
            // Le demi-point du champ, vers le bas : un corps arrondi au-dessus
            // de sa part changerait la coupe des lignes. Un corps déjà hors
            // des bornes n'y est pas ramené, et une boîte qui grandit ne
            // réduit jamais son texte.
            let part = ((corps * k * 2.0 + 1e-9).floor() / 2.0).min(corps.max(CORPS_MAX_PT));
            let plancher = if k > 1.0 {
                corps
            } else {
                corps.min(CORPS_MIN_PT)
            };
            let suivi = part.max(plancher);
            if corps > 0.0 && suivi.is_finite() {
                *taille_pt = suivi;
                if let Some(i) = interligne_mm {
                    *i *= suivi / corps;
                }
            }
        }
    }
    if k != 1.0 || kx != 1.0 {
        o.x = cx - o.w / 2.0;
    }
    if k != 1.0 || ky != 1.0 {
        o.y = cy - o.h / 2.0;
    }
}

/// The template a spread falls back to when its own stops fitting: fit for
/// the photographs, and **of the same capacity**, so not one photograph is
/// dropped. Among those, the closest to what the spread had — same family
/// first (a `duo` prefers `duo_paysage` to a `trio`), then the offered
/// order, which the picker and the dump already agree on.
fn replacant(courant: &str, aspects: &[f64], g: &SpreadGeometry) -> Option<&'static str> {
    let n = aspects.len();
    let famille = courant.trim_end_matches("_verso");
    // Un carnet n'est un remplaçant que pour un carnet : changer de format ne
    // penche jamais une planche que personne n'avait penchée.
    let etait_carnet = gabarit::spec(courant).is_some_and(|s| s.carnet.is_some());
    let mut candidats: Vec<&'static str> = gabarit::compatibles(aspects, g)
        .into_iter()
        .filter(|nom| {
            gabarit::spec(nom)
                .is_some_and(|s| s.capacite == n && (etait_carnet || s.carnet.is_none()))
        })
        .collect();
    // Un carnet qui ne tient plus cherche d'abord un autre carnet.
    if etait_carnet {
        candidats.sort_by_key(|nom| gabarit::spec(nom).is_some_and(|s| s.carnet.is_none()));
    }
    candidats
        .iter()
        .find(|nom| nom.trim_end_matches("_verso").starts_with(famille))
        .or_else(|| candidats.first())
        .copied()
}

/// The rectangle a slot prints into, for callers that need it without
/// rebuilding a geometry. Kept next to the bascule because it is the one
/// question a format change makes everybody ask.
pub fn rect_du_slot(album: &Album, planche: usize, case: usize) -> Option<Rect> {
    let spread = album.spreads.get(planche)?;
    pdf::cases_de(spread, &pdf::geometry(album))
        .get(case)
        .map(|c| c.rect)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Slot;

    fn profil() -> &'static PrinterProfile {
        PrinterProfile::par_id("generique").unwrap()
    }

    fn carre() -> Size {
        Size { w: 210.0, h: 210.0 }
    }

    fn paysage() -> Size {
        Size { w: 280.0, h: 210.0 }
    }

    fn planche(template: &str, srcs: &[&str]) -> Spread {
        Spread {
            template: template.into(),
            slots: srcs
                .iter()
                .map(|s| Slot::new((*s).into(), [0.5, 0.5]))
                .collect(),
            caption: None,
            text: None,
            edited: false,
            locked: false,
            fond_gauche: None,
            fond_droite: None,
            objets: Vec::new(),
        }
    }

    fn album_de(spreads: Vec<Spread>, trim: Size) -> Album {
        let mut a = Album::new("t", std::path::Path::new("/p"), trim);
        a.spreads = spreads;
        a
    }

    /// Photos big enough that resolution never enters the picture, so a test
    /// about templates is only about templates.
    fn tailles(entries: &[(&str, u32, u32)]) -> Tailles {
        entries
            .iter()
            .map(|(s, w, h)| ((*s).to_string(), (*w, *h)))
            .collect()
    }

    fn objet(
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        contenu: crate::model::Contenu,
    ) -> crate::model::Objet {
        crate::model::Objet {
            x,
            y,
            w,
            h,
            angle: 0.0,
            contenu,
            couleur: None,
            police: None,
        }
    }

    fn bloc_de(taille_pt: f64, interligne_mm: Option<f64>) -> crate::model::Contenu {
        crate::model::Contenu::Texte {
            texte: "un mot".into(),
            taille_pt,
            interligne_mm,
            alignement: Default::default(),
            chapitre: false,
        }
    }

    /// Un objet posé à la main suit la page : au 21 × 21 il tient, il tient
    /// donc dans tous les formats, du même côté du pli, sans se déformer.
    /// Avant, une carte de la page de droite sortait de la feuille en A5.
    #[test]
    fn les_objets_libres_suivent_la_page() {
        let mut p = planche("vide", &[]);
        let mut penche = objet(30.0, 40.0, 60.0, 20.0, bloc_de(24.0, Some(12.0)));
        penche.angle = 30.0;
        p.objets = vec![
            objet(
                216.5,
                61.45,
                195.5,
                93.09,
                crate::model::Contenu::carte_des_photos(),
            ),
            penche,
        ];
        let album = album_de(vec![p], carre());
        for f in crate::format::FORMATS {
            let trim = Size { w: f.1, h: f.2 };
            let (apres, _) = bascule(&album, trim, &tailles(&[]), profil());
            let g = pdf::geometry(&apres);
            for (av, ap) in album.spreads[0].objets.iter().zip(&apres.spreads[0].objets) {
                let r = Rect {
                    x: ap.x,
                    y: ap.y,
                    w: ap.w,
                    h: ap.h,
                };
                assert!(
                    crate::scene::distance_to_trim(&r, ap.angle, &g) >= 0.0,
                    "{trim:?} : hors de la page, {ap:?}"
                );
                assert!((ap.w / ap.h - av.w / av.h).abs() < 1e-9, "déformé");
                assert_eq!(ap.angle, av.angle);
                let droite = |x: f64, w: f64, pli: f64| x + w / 2.0 > pli;
                assert_eq!(
                    droite(ap.x, ap.w, g.media_w / 2.0),
                    droite(av.x, av.w, pdf::geometry(&album).media_w / 2.0),
                    "changé de page"
                );
            }
            assert!(
                apres.spreads[0].objets[0].x >= g.media_w / 2.0,
                "{trim:?} : la carte traverse le pli"
            );
        }
    }

    /// Au bord exact du pli et de la coupe, là où l'éditeur bute les objets : un
    /// arrondi n'y est jamais un défaut, dans aucun sens de format, objet droit
    /// ou tourné.
    #[test]
    fn un_objet_colle_au_pli_ou_a_la_coupe_ne_passe_pas_de_l_autre_cote() {
        let formats: Vec<Size> = crate::format::FORMATS
            .iter()
            .map(|f| Size { w: f.1, h: f.2 })
            .collect();
        for &de in &formats {
            let album = album_de(vec![planche("vide", &[])], de);
            let g = pdf::geometry(&album);
            let (b, pli) = (g.bleed, g.media_w / 2.0);
            let (droite, haut) = (g.media_w - b, g.media_h - b);
            let mut objets = Vec::new();
            for (w, h) in [(20.0, 10.0), (33.3, 47.1), (61.7, 13.9)] {
                for x in [b, pli - w, pli, droite - w] {
                    for y in [b, haut - h, 50.0] {
                        for angle in [0.0, 12.0, 45.0, 90.0, 180.0, -33.7] {
                            let mut o = objet(x, y, w, h, bloc_de(12.0, None));
                            o.angle = angle;
                            // Tourné, l'objet se cale par ses coins.
                            let r = Rect { x, y, w, h };
                            let xs = crate::scene::corners(&r, angle).map(|p| p.x);
                            let ys = crate::scene::corners(&r, angle).map(|p| p.y);
                            let min = |v: [f64; 4]| v.into_iter().fold(f64::INFINITY, f64::min);
                            let max = |v: [f64; 4]| v.into_iter().fold(f64::NEG_INFINITY, f64::max);
                            o.x += if x == b || x == pli {
                                x - min(xs)
                            } else {
                                x + w - max(xs)
                            };
                            if y == b {
                                o.y += y - min(ys);
                            } else if y != 50.0 {
                                o.y += y + h - max(ys);
                            }
                            objets.push(o);
                        }
                    }
                }
            }
            for &vers in &formats {
                let ga = SpreadGeometry {
                    media_w: vers.w * 2.0 + b * 2.0,
                    media_h: vers.h + b * 2.0,
                    ..g
                };
                for av in &objets {
                    let mut ap = av.clone();
                    replacer_objet(&mut ap, de, vers, b);
                    let juge = |o: &crate::model::Objet, g: &SpreadGeometry| {
                        let r = Rect {
                            x: o.x,
                            y: o.y,
                            w: o.w,
                            h: o.h,
                        };
                        (
                            crate::scene::distance_to_trim(&r, o.angle, g)
                                >= -crate::scene::ARRONDI_MM,
                            !crate::scene::traverse_le_pli(&r, o.angle, g),
                        )
                    };
                    let (dedans, d_un_cote) = juge(av, &g);
                    let (dedans_ap, d_un_cote_ap) = juge(&ap, &ga);
                    assert!(!dedans || dedans_ap, "coupe, {de:?} {vers:?} : {av:?}");
                    assert!(!d_un_cote || d_un_cote_ap, "pli, {de:?} {vers:?} : {av:?}");
                }
            }
        }
    }

    /// Un fichier retouché à la main ne donne jamais un nombre que JSON ne
    /// sait pas écrire, et une boîte qui grandit ne réduit pas son texte.
    #[test]
    fn un_corps_ou_un_format_absurde_reste_lisible() {
        let a5 = Size { w: 148.0, h: 210.0 };
        let grand = Size { w: 300.0, h: 300.0 };
        let lu = |taille: f64, de: Size, vers: Size| {
            let mut o = objet(30.0, 40.0, 60.0, 20.0, bloc_de(taille, Some(12.0)));
            replacer_objet(&mut o, de, vers, 3.0);
            assert!([o.x, o.y, o.w, o.h].iter().all(|v| v.is_finite()));
            match o.contenu {
                crate::model::Contenu::Texte {
                    taille_pt,
                    interligne_mm,
                    ..
                } => {
                    assert!(taille_pt.is_finite() && interligne_mm.unwrap().is_finite());
                    taille_pt
                }
                _ => unreachable!(),
            }
        };
        assert_eq!(lu(0.0, carre(), a5), 0.0);
        assert_eq!(lu(4.0, carre(), a5), 4.0);
        assert_eq!(lu(1e308, carre(), grand), 1e308);
        assert_eq!(lu(24.0, Size { w: 0.0, h: 210.0 }, a5), 24.0);
        assert_eq!(lu(96.0, carre(), grand), 96.0);
        assert_eq!(lu(5.3, carre(), Size { w: 211.0, h: 211.0 }), 5.3);
    }

    /// Le corps et l'interligne d'un bloc suivent sa boîte, sinon le texte en
    /// déborde. Le corps reste au demi-point du champ, jamais au-dessus de sa
    /// part, et ne descend pas sous le plancher de l'éditeur.
    #[test]
    fn le_corps_d_un_bloc_suit_sa_boite() {
        let mut p = planche("vide", &[]);
        p.objets = vec![
            objet(30.0, 40.0, 60.0, 20.0, bloc_de(24.0, Some(12.0))),
            objet(30.0, 80.0, 60.0, 20.0, bloc_de(6.0, None)),
        ];
        let album = album_de(vec![p], carre());
        let a5 = Size { w: 148.0, h: 210.0 };
        let (apres, _) = bascule(&album, a5, &tailles(&[]), profil());
        let lu = |i: usize| match &apres.spreads[0].objets[i].contenu {
            crate::model::Contenu::Texte {
                taille_pt,
                interligne_mm,
                ..
            } => (*taille_pt, *interligne_mm),
            _ => unreachable!(),
        };
        // 24 × 148/210 = 16,91 : 16,5 au demi-point.
        let (taille, interligne) = lu(0);
        assert_eq!(taille, 16.5);
        assert!((interligne.unwrap() - 12.0 * 16.5 / 24.0).abs() < 1e-9);
        assert_eq!(lu(1), (5.0, None));
    }

    /// Le même format, ou un format plus large à la même hauteur, ne touche
    /// pas à la taille ; le même format ne touche à rien, au bit près.
    #[test]
    fn un_format_qui_ne_reduit_rien_garde_la_taille_des_objets() {
        let mut p = planche("vide", &[]);
        p.objets = vec![objet(33.3, 41.7, 61.1, 20.3, bloc_de(11.3, Some(7.7)))];
        let album = album_de(vec![p], carre());
        let (meme, _) = bascule(&album, carre(), &tailles(&[]), profil());
        assert_eq!(meme.spreads[0].objets, album.spreads[0].objets);
        let (large, _) = bascule(&album, paysage(), &tailles(&[]), profil());
        let (av, ap) = (&album.spreads[0].objets[0], &large.spreads[0].objets[0]);
        assert_eq!((ap.w, ap.h), (av.w, av.h));
        assert_eq!(ap.contenu, av.contenu);
        assert!(ap.x > av.x, "la place suit la largeur de la page");
    }

    /// The promise, and the whole reason the module is not a recomposition:
    /// same spreads, same order, same photographs, same captions, same flags.
    /// C-s2 : un carnet n'est un remplaçant que pour un carnet. Une planche
    /// droite que le format trahit ne devient jamais un carnet, et un carnet
    /// qui ne tient plus cherche d'abord un autre carnet.
    #[test]
    fn un_carnet_ne_remplace_qu_un_carnet() {
        let g = crate::pdf::geometry(&album_de(Vec::new(), carre()));
        // Deux portraits : « duo_paysage » les trahirait, « duo_portrait »
        // les tient, et des carnets de portraits les tiennent aussi.
        let portraits = [0.75, 0.75];
        let droit = replacant("duo_paysage", &portraits, &g).unwrap();
        assert!(!droit.contains("_k"), "{droit}");
        let carnet = replacant("g_1x1l_1x1l_k5w6", &portraits, &g).unwrap();
        assert!(
            carnet.contains("_k5w6") || carnet.contains("_k"),
            "{carnet}"
        );
        assert!(gabarit::spec(carnet).unwrap().carnet.is_some());
    }

    #[test]
    fn la_structure_traverse_intacte() {
        let mut spreads = vec![
            planche("duo", &["a.jpg", "b.jpg"]),
            planche("full1", &["c.jpg"]),
            planche("trio", &["d.jpg", "e.jpg", "f.jpg"]),
        ];
        spreads[1].caption = Some("12 mars".into());
        spreads[2].locked = true;
        let album = album_de(spreads, carre());
        let t = tailles(&[
            ("a.jpg", 4000, 3000),
            ("b.jpg", 4000, 3000),
            ("c.jpg", 4000, 3000),
            ("d.jpg", 3000, 4000),
            ("e.jpg", 4000, 3000),
            ("f.jpg", 4000, 3000),
        ]);

        let (apres, bilan) = bascule(&album, paysage(), &t, profil());

        assert_eq!(apres.trim_mm.w, 280.0);
        assert_eq!(apres.trim_mm.h, 210.0);
        assert_eq!(apres.spreads.len(), album.spreads.len());
        for (av, ap) in album.spreads.iter().zip(&apres.spreads) {
            let srcs_av: Vec<&str> = av.slots.iter().map(|s| s.src.as_str()).collect();
            let srcs_ap: Vec<&str> = ap.slots.iter().map(|s| s.src.as_str()).collect();
            assert_eq!(
                srcs_av, srcs_ap,
                "le jeu de photos d'une planche ne bouge pas"
            );
            assert_eq!(av.caption, ap.caption);
            assert_eq!(av.text, ap.text);
            assert_eq!(av.edited, ap.edited);
            assert_eq!(av.locked, ap.locked);
        }
        assert_eq!(bilan.planches, 3);
        assert!(bilan.tailles_manquantes.is_empty());
    }

    /// The adjustments table crosses the bascule whole: the module clones
    /// the album, so there is nothing to code and this test holds the
    /// nothing. A réglage is a property of the photograph, and the
    /// photograph does not change page shape.
    #[test]
    fn les_reglages_traversent_la_bascule() {
        let mut album = album_de(vec![planche("duo", &["a.jpg", "b.jpg"])], carre());
        album.reglages.insert(
            "a.jpg".into(),
            crate::model::Reglage {
                expo: 0.5,
                contraste: -1.0,
                nb: true,
            },
        );
        let t = tailles(&[("a.jpg", 4000, 3000), ("b.jpg", 4000, 3000)]);
        let (apres, _) = bascule(&album, paysage(), &t, profil());
        assert_eq!(apres.reglages, album.reglages);
    }

    /// And the face, for the same reason and by the same nothing. A format
    /// change re-cuts the lines because the page is another width, never
    /// because the album changed voice: the two properties of the panel are
    /// independent, and this is where that stays true.
    #[test]
    fn la_police_traverse_la_bascule() {
        let mut album = album_de(vec![planche("duo", &["a.jpg", "b.jpg"])], carre());
        album.police = Some(crate::model::Police {
            fichier: crate::font::POLICE_TTF.into(),
            postscript: "HelveticaNeue".into(),
            nom: "Helvetica Neue".into(),
        });
        let t = tailles(&[("a.jpg", 4000, 3000), ("b.jpg", 4000, 3000)]);
        let (apres, _) = bascule(&album, paysage(), &t, profil());
        assert_eq!(apres.police, album.police);
    }

    /// Every focal is untouched. This is 3.1's promise, and the bascule is
    /// its first real user: the crop means the same thing on any page shape,
    /// so there is nothing to convert and nothing to lose.
    #[test]
    fn aucun_recadrage_ne_bouge() {
        let mut p = planche("duo", &["a.jpg", "b.jpg"]);
        p.slots[0].focal = [0.31, 0.72];
        p.slots[0].zoom = 1.9;
        p.slots[1].focal = [0.8, 0.1];
        let album = album_de(vec![p], carre());
        let t = tailles(&[("a.jpg", 4000, 3000), ("b.jpg", 3000, 4000)]);

        let (apres, _) = bascule(&album, paysage(), &t, profil());

        assert_eq!(apres.spreads[0].slots[0].focal, [0.31, 0.72]);
        assert_eq!(apres.spreads[0].slots[0].zoom, 1.9);
        assert_eq!(apres.spreads[0].slots[1].focal, [0.8, 0.1]);
    }

    /// Basculer vers le format courant n'est pas un événement.
    #[test]
    fn basculer_sur_place_ne_change_rien() {
        let album = album_de(vec![planche("duo", &["a.jpg", "b.jpg"])], carre());
        let t = tailles(&[("a.jpg", 4000, 3000), ("b.jpg", 4000, 3000)]);

        let (apres, bilan) = bascule(&album, carre(), &t, profil());

        assert_eq!(apres.spreads[0].template, album.spreads[0].template);
        assert_eq!(bilan.planches_inchangees, bilan.planches);
        assert!(bilan.replis.is_empty());
        assert!(bilan.sous_resolution.is_empty());
        assert!(bilan.sans_degat());
    }

    /// A photograph the relevé does not carry leaves its spread alone and
    /// says so. The alternative — judging it on a guessed ratio — is how a
    /// template gets swapped for no reason at all.
    #[test]
    fn une_photo_sans_fiche_laisse_sa_planche_tranquille() {
        let album = album_de(vec![planche("duo", &["a.jpg", "inconnue.jpg"])], carre());
        let t = tailles(&[("a.jpg", 4000, 3000)]);

        let (apres, bilan) = bascule(&album, paysage(), &t, profil());

        assert_eq!(apres.spreads[0].template, "duo");
        assert_eq!(bilan.tailles_manquantes, vec!["inconnue.jpg".to_string()]);
        assert!(bilan.replis.is_empty());
    }

    /// Never a photograph fewer. Four panoramas in a quad are betrayed ×6 by
    /// their cells on any page shape, and no four-cell template suits them:
    /// the spread keeps the one it has and the bilan names it. Shrinking to a
    /// trio would have dropped a photograph, which is the one thing a bascule
    /// must never do.
    #[test]
    fn jamais_une_photo_de_moins() {
        let album = album_de(
            vec![planche("quad", &["a.jpg", "b.jpg", "c.jpg", "d.jpg"])],
            carre(),
        );
        let t = tailles(&[
            ("a.jpg", 8000, 1000),
            ("b.jpg", 8000, 1000),
            ("c.jpg", 8000, 1000),
            ("d.jpg", 8000, 1000),
        ]);

        let (apres, bilan) = bascule(&album, paysage(), &t, profil());

        assert_eq!(apres.spreads[0].slots.len(), 4, "aucune photo ne disparaît");
        assert_eq!(apres.spreads[0].template, "quad", "le gabarit se garde");
        assert!(bilan.replis.is_empty(), "{:?}", bilan.replis);
        assert_eq!(bilan.inaptes.len(), 1, "{:?}", bilan.inaptes);
        assert_eq!(bilan.inaptes[0].planche, 1);
        assert_eq!(bilan.inaptes[0].gabarit, "quad");
        assert!(
            bilan.inaptes[0].trahison > crate::audit::ASPECT_BETRAYAL,
            "trahison mesurée {} sous le seuil {}",
            bilan.inaptes[0].trahison,
            crate::audit::ASPECT_BETRAYAL
        );
        assert_eq!(bilan.planches_inchangees, 0, "elle a bien été jugée");
        assert!(!bilan.sans_degat());
    }

    /// A pinned spread is re-fitted like any other — the page changed shape
    /// under it — but never in silence. Two portraits in a free-cell `duo`
    /// stop fitting when the page turns landscape, and the fallback is real.
    #[test]
    fn une_planche_epinglee_repliee_est_nommee() {
        let mut p = planche("duo", &["p1.jpg", "p2.jpg"]);
        p.edited = true;
        let album = album_de(vec![p], carre());
        let t = tailles(&[("p1.jpg", 3000, 4000), ("p2.jpg", 3000, 4000)]);

        let (apres, bilan) = bascule(&album, paysage(), &t, profil());

        assert_eq!(apres.spreads[0].template, "duo_portrait");
        assert_eq!(apres.spreads[0].slots.len(), 2);
        assert!(apres.spreads[0].edited, "le drapeau ne se perd pas");
        assert_eq!(bilan.replis.len(), 1);
        assert_eq!(bilan.replis[0].avant, "duo");
        assert_eq!(bilan.replis[0].apres, "duo_portrait");
        assert_eq!(
            bilan.epinglees_touchees,
            vec![1],
            "une planche épinglée touchée se nomme"
        );
    }

    /// Une planche épinglée qu'on n'a pas touchée n'entre pas dans la liste
    /// des touchées — elle serait fausse — mais son gabarit inapte est nommé.
    /// Les deux listes disent deux choses différentes.
    #[test]
    fn une_epinglee_gardee_inapte_est_nommee_ailleurs() {
        let mut p = planche("solo_pano", &["pano.jpg"]);
        p.edited = true;
        let album = album_de(vec![p], carre());
        let t = tailles(&[("pano.jpg", 2000, 6000)]);

        let (apres, bilan) = bascule(&album, paysage(), &t, profil());

        assert_eq!(
            apres.spreads[0].template, "solo_pano",
            "rien ne lui a été fait"
        );
        assert!(
            bilan.epinglees_touchees.is_empty(),
            "on ne déclare pas touché ce qu'on n'a pas touché"
        );
        assert_eq!(bilan.inaptes.len(), 1);
        assert_eq!(bilan.inaptes[0].planche, 1);
    }

    /// The damage a hand cannot undo. Enlarging the page divides the printed
    /// resolution by the same factor, and 250 ppi is a floor the project does
    /// not reopen.
    #[test]
    fn lagrandissement_nomme_ce_quil_fait_tomber_sous_le_plancher() {
        let album = album_de(vec![planche("full1", &["petite.jpg"])], carre());
        // Sized to sit just above the floor on a 210 page: full-bleed on a
        // 210 mm page is 216 mm tall with bleed, so ~2150 px is ~253 ppi.
        let t = tailles(&[("petite.jpg", 2150, 2150)]);

        let (_, sur_place) = bascule(&album, carre(), &t, profil());
        assert!(
            sur_place.sous_resolution.is_empty(),
            "avant la bascule elle tient : {:?}",
            sur_place.sous_resolution
        );

        let (_, grand) = bascule(&album, Size { w: 300.0, h: 300.0 }, &t, profil());
        assert_eq!(
            grand.sous_resolution.len(),
            1,
            "{:?}",
            grand.sous_resolution
        );
        let s = &grand.sous_resolution[0];
        assert_eq!(s.src, "petite.jpg");
        assert!(s.ppi_avant >= MIN_EFFECTIVE_PPI, "{}", s.ppi_avant);
        assert!(s.ppi_apres < MIN_EFFECTIVE_PPI, "{}", s.ppi_apres);
        assert!(!grand.sans_degat());
    }

    /// A photograph already short of pixels is not this bascule's doing, and
    /// is not hidden under it either.
    #[test]
    fn ce_qui_etait_deja_sous_le_plancher_se_compte_a_part() {
        let album = album_de(vec![planche("full1", &["minuscule.jpg"])], carre());
        let t = tailles(&[("minuscule.jpg", 600, 600)]);

        let (_, bilan) = bascule(&album, paysage(), &t, profil());

        assert!(
            bilan.sous_resolution.is_empty(),
            "elle ne traverse rien, elle y était"
        );
        assert_eq!(bilan.deja_sous_resolution, 1);
    }

    /// Round trip: what a bascule did not have to touch, a bascule back
    /// gives back identical.
    #[test]
    fn aller_retour_rend_les_gabarits_intacts() {
        let album = album_de(
            vec![
                planche("duo", &["a.jpg", "b.jpg"]),
                planche("full1", &["c.jpg"]),
            ],
            carre(),
        );
        let t = tailles(&[
            ("a.jpg", 4000, 3000),
            ("b.jpg", 4000, 3000),
            ("c.jpg", 3000, 4000),
        ]);

        let (aller, bilan_aller) = bascule(&album, paysage(), &t, profil());
        let (retour, _) = bascule(&aller, carre(), &t, profil());

        assert_eq!(retour.trim_mm.w, album.trim_mm.w);
        assert_eq!(retour.trim_mm.h, album.trim_mm.h);
        for (i, (av, ap)) in album.spreads.iter().zip(&retour.spreads).enumerate() {
            let replie = bilan_aller.replis.iter().any(|r| r.planche == i + 1);
            if !replie {
                assert_eq!(
                    av.template,
                    ap.template,
                    "planche {} n'a pas été repliée à l'aller",
                    i + 1
                );
            }
            assert_eq!(
                av.slots.iter().map(|s| s.focal).collect::<Vec<_>>(),
                ap.slots.iter().map(|s| s.focal).collect::<Vec<_>>(),
                "les recadrages font l'aller-retour sans bouger"
            );
        }
    }

    /// Les tailles réglées sur la couverture suivent la largeur de la page, et
    /// reviennent ; celles que personne n'a réglées restent absentes.
    #[test]
    fn les_tailles_de_la_couverture_suivent_la_page() {
        let mut album = album_de(vec![planche("full1", &["c.jpg"])], carre());
        let t = tailles(&[("c.jpg", 3000, 4000)]);
        album.cover = Some(crate::model::Cover {
            title_taille_pt: Some(48.0),
            back_taille_pt: Some(12.0),
            ..Default::default()
        });
        let (aller, _) = bascule(&album, paysage(), &t, profil());
        let c = aller.cover.as_ref().unwrap();
        assert!((c.title_taille_pt.unwrap() - 64.0).abs() < 1e-9);
        assert!((c.back_taille_pt.unwrap() - 16.0).abs() < 1e-9);
        assert_eq!(c.subtitle_taille_pt, None);
        let (retour, _) = bascule(&aller, carre(), &t, profil());
        let c = retour.cover.unwrap();
        assert!((c.title_taille_pt.unwrap() - 48.0).abs() < 1e-9);
        assert!((c.back_taille_pt.unwrap() - 12.0).abs() < 1e-9);
    }

    /// A text page has no cell to betray and no pixel to run out of.
    #[test]
    fn une_page_de_texte_traverse_sans_bruit() {
        let mut p = planche("texte", &[]);
        p.text = Some("deux lignes\net une autre".into());
        let album = album_de(vec![p], carre());

        let (apres, bilan) = bascule(&album, paysage(), &Tailles::new(), profil());

        assert_eq!(
            apres.spreads[0].text.as_deref(),
            Some("deux lignes\net une autre")
        );
        assert_eq!(apres.spreads[0].template, "texte");
        assert_eq!(bilan.planches_inchangees, 1);
        assert!(bilan.tailles_manquantes.is_empty());
    }

    /// Le relevé écrit puis relu doit rendre des clés que les slots
    /// reconnaissent. `Releve::lire` recompose chaque chemin depuis la racine
    /// que le fichier nomme, donc une fiche relue porte
    /// `corse-2013/photo.jpg` là où un slot porte `photo.jpg` : indexé sur le
    /// chemin brut, le tableau ne correspond à rien et la bascule déclare
    /// toutes les planches inchangées. Un faux vert parfait, sur exactement
    /// les albums que ce chemin existe pour servir — mesuré sur les trois
    /// jeux avant d'être corrigé.
    #[test]
    fn un_releve_relu_donne_des_cles_que_les_slots_reconnaissent() {
        use crate::analyze::Analysis;
        use crate::meta::PhotoMeta;
        use crate::pipeline::Photo;
        use crate::releve::Releve;

        let dir =
            std::env::temp_dir().join(format!("booklibre-bascule-releve-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let racine = std::path::PathBuf::from("/ailleurs/corse-2013");

        let fiche = |nom: &str, orig: (u32, u32)| Photo {
            path: racine.join(nom),
            meta: PhotoMeta {
                taken: chrono::NaiveDateTime::parse_from_str(
                    "2013-10-27 15:34:11",
                    "%Y-%m-%d %H:%M:%S",
                )
                .unwrap(),
                taken_reliable: true,
                orientation: 1,
                gps: None,
                model: None,
                rating: None,
                make: None,
                lens: None,
                f_number: None,
                exposure_time: None,
                iso: None,
                focal_mm: None,
            },
            analysis: Analysis {
                dhash: 1,
                phash: 2,
                colorsig: [0; 12],
                sharpness: 1.0,
                exposure: 0.5,
                width: 500,
                height: 500,
            },
            orig,
            faces: Vec::new(),
            focal: None,
        };

        let releve = Releve {
            version: crate::releve::VERSION,
            racine: racine.clone(),
            skipped_heic: 0,
            skipped_raw: 0,
            skipped_other: 0,
            illisibles: Vec::new(),
            editees: Vec::new(),
            photos: vec![fiche("p1.jpg", (3000, 4000)), fiche("p2.jpg", (3000, 4000))],
            vignettes: false,
        };
        let chemin = dir.join(crate::releve::FICHIER);
        releve.ecrire(&chemin).unwrap();
        let relu = Releve::lire(&chemin).unwrap();

        let tailles = tailles_du_releve(&relu);
        assert_eq!(
            tailles.get("p1.jpg"),
            Some(&(3000, 4000)),
            "clés relues : {:?}",
            tailles.keys().collect::<Vec<_>>()
        );

        // Et le tableau doit vraiment servir : une planche jugée, pas une
        // planche « inchangée » faute de mesure.
        let album = album_de(vec![planche("duo", &["p1.jpg", "p2.jpg"])], carre());
        let (apres, bilan) = bascule(&album, paysage(), &tailles, profil());
        assert!(
            bilan.tailles_manquantes.is_empty(),
            "manquantes : {:?}",
            bilan.tailles_manquantes
        );
        assert_eq!(apres.spreads[0].template, "duo_portrait");
        assert_eq!(bilan.replis.len(), 1);

        let _ = std::fs::remove_dir_all(&dir);
    }

    /// `album.origin.json` is the reprise's reference and never moves: a
    /// bascule writes `album.json`, and the proposal beside it stays
    /// byte-identical while the album's trim changes. Measured through the
    /// folder path, the one that owns every write. And the reprise, read on
    /// that same folder, withdraws its verdict rather than counting the
    /// machine's folds as hands.
    #[test]
    fn une_bascule_ne_reecrit_jamais_l_origine() {
        let dir =
            std::env::temp_dir().join(format!("booklibre-bascule-origine-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let album = album_de(vec![planche("duo", &["p1.jpg", "p2.jpg"])], carre());
        let json = serde_json::to_string_pretty(&album).unwrap();
        std::fs::write(dir.join("album.json"), &json).unwrap();
        std::fs::write(dir.join("album.origin.json"), &json).unwrap();
        let origine_avant = std::fs::read(dir.join("album.origin.json")).unwrap();

        bascule_dossier(&dir, paysage(), profil(), true).unwrap();

        let relu: Album =
            serde_json::from_str(&std::fs::read_to_string(dir.join("album.json")).unwrap())
                .unwrap();
        assert_eq!((relu.trim_mm.w, relu.trim_mm.h), (paysage().w, paysage().h));
        assert_eq!(
            std::fs::read(dir.join("album.origin.json")).unwrap(),
            origine_avant,
            "le trim de l'origine n'a pas bougé pendant que celui de l'album bouge"
        );

        let r = crate::reprise::reprise(&dir).unwrap();
        assert_eq!(r.verdict, "non mesurable");
        assert!(r.ok);

        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Un texte arrêté au plancher de 5 pt peut dépasser sa boîte rétrécie :
    /// le bilan nomme sa planche avant qu'on applique. Celui qui débordait
    /// déjà n'est pas l'œuvre de la bascule.
    #[test]
    fn le_bilan_nomme_les_textes_qui_ne_tiennent_plus() {
        let dir =
            std::env::temp_dir().join(format!("booklibre-bascule-textes-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let avec = |h: f64, corps: f64| {
            let mut p = planche("vide", &[]);
            p.objets = vec![objet(30.0, 40.0, 60.0, h, bloc_de(corps, None))];
            p
        };
        let album = album_de(
            vec![avec(20.0, 24.0), avec(3.0, 6.0), avec(1.0, 6.0)],
            carre(),
        );
        let json = serde_json::to_string_pretty(&album).unwrap();
        std::fs::write(dir.join("album.json"), &json).unwrap();

        let a5 = Size { w: 148.0, h: 210.0 };
        let (_, bilan) = bascule_dossier(&dir, a5, profil(), false).unwrap();
        assert_eq!(bilan.textes_a_l_etroit, vec![2]);
        assert!(!bilan.sans_degat());
        let (_, bilan) = bascule_dossier(&dir, paysage(), profil(), false).unwrap();
        assert!(bilan.textes_a_l_etroit.is_empty());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
