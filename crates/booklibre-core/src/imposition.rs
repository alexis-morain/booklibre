//! Cutting a composed spread into the single pages a binder reads one at a
//! time.
//!
//! The book is composed in spreads and always will be: no image crosses the
//! fold, the editor shows two facing pages, and every geometry in this crate
//! is expressed on a spread's media box. Some suppliers, though, bind one PDF
//! page as one page of the book ([`crate::printer::PrinterProfile::pages_simples`]).
//!
//! **The frame changes at the export, never at the composition.** Nothing
//! here touches [`crate::pdf::geometry`], `album.json`, the editor or a
//! fiche: this module is a translation of a scene that was already built, and
//! that immobility is what the gate proves. An object is translated into the
//! coordinates of its own page on the way out, and nothing else happens to
//! it: a photograph that runs to the fold stops at the fold.

use crate::model::Album;
use crate::pdf::SpreadGeometry;
use crate::printer::PrinterProfile;
use crate::scene::{Object, Role, Scene};

/// Which page of a spread. There is no third value: the fold is hard, and
/// every guard in the project already refuses anything that straddles it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cote {
    Gauche,
    Droite,
}

/// One page of the interior, in the order the file carries them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    /// A page of spread `planche` (0-based).
    Planche(usize, Cote),
    /// The blank verso that closes the block.
    Blanche,
}

/// The sheet one single page prints on, in millimetres, origin bottom-left.
///
/// The trimmed page, plus the bleed the album was composed with on the three
/// outer edges: there is none at the fold.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PageSimple {
    pub media_w: f64,
    pub media_h: f64,
    /// `[x0, y0, x1, y1]`, the finished page inside the sheet.
    pub trim: [f64; 4],
}

/// The faces spread `planche` contributes to the interior, in order.
///
/// **The imposition, in one place.** A naive cut would send the first spread's
/// left page out as page 1 and put the half-title on a verso, against the
/// doctrine of the page itself ([`crate::garde`] sets it on the recto, and
/// [`crate::colophon`] does the same at the other end). So the first spread
/// gives its recto alone — its left half is the page facing the inside of the
/// cover, which nothing composes and nothing prints — and a blank verso closes
/// the block:
///
/// ```text
/// p1    = planche 1, droite      (le faux-titre, recto)
/// p2k   = planche k+1, gauche
/// p2k+1 = planche k+1, droite    pour k = 1..n-1
/// p2n   = blanche                (verso du colophon)
/// ```
///
/// The count still lands on `2n`, every pair composed facing stays facing, and
/// the two pages a book sets on a recto — the half-title and the colophon —
/// come out odd. What the rule needs in exchange is that the left half of the
/// first spread be empty, and the preflight refuses rather than dropping ink
/// in silence.
pub fn faces(planche: usize) -> &'static [Cote] {
    if planche == 0 {
        &[Cote::Droite]
    } else {
        &[Cote::Gauche, Cote::Droite]
    }
}

/// The whole interior, page by page. Built from [`faces`] rather than beside
/// it: two statements of an imposition is one too many.
pub fn ordre(planches: usize) -> Vec<Page> {
    if planches == 0 {
        return Vec::new();
    }
    let mut v = Vec::with_capacity(planches * 2);
    for planche in 0..planches {
        v.extend(faces(planche).iter().map(|c| Page::Planche(planche, *c)));
    }
    v.push(Page::Blanche);
    v
}

/// The sheet a single page prints on.
///
/// The bleed sits on the outer edge — the left of a left page, the right of a
/// right page — so the trim box is not centred on the sheet.
pub fn page_simple(album: &Album, cote: Cote) -> PageSimple {
    let b = album.bleed_mm;
    let (w, h) = (album.trim_mm.w, album.trim_mm.h);
    let x0 = match cote {
        Cote::Gauche => b,
        Cote::Droite => 0.0,
    };
    PageSimple {
        media_w: w + b,
        media_h: h + b * 2.0,
        trim: [x0, b, x0 + w, b + h],
    }
}

/// La feuille telle que ce fournisseur la reçoit : celle de [`page_simple`],
/// ou la page finie seule quand il la veut à la rogne exacte. Lue par
/// l'export et par le prévol, pour qu'ils parlent de la même.
pub fn feuille(album: &Album, profil: &PrinterProfile, cote: Cote) -> PageSimple {
    let f = page_simple(album, cote);
    if !profil.rogne_exacte {
        return f;
    }
    let (w, h) = (album.trim_mm.w, album.trim_mm.h);
    PageSimple {
        media_w: w,
        media_h: h,
        trim: [0.0, 0.0, w, h],
    }
}

/// Which page of the spread an object belongs to.
///
/// By the centre of its box, which is unambiguous because nothing may cross
/// the fold: photographs stop at it by construction, and a free object is
/// stopped by the editor and refused by the preflight.
pub fn cote_de(objet: &Object, g: &SpreadGeometry) -> Cote {
    if objet.rect.x + objet.rect.w / 2.0 < g.media_w / 2.0 {
        Cote::Gauche
    } else {
        Cote::Droite
    }
}

/// How far one page's frame is shifted from the spread's.
fn decalage(cote: Cote, g: &SpreadGeometry) -> f64 {
    match cote {
        Cote::Gauche => 0.0,
        Cote::Droite => -g.media_w / 2.0,
    }
}

/// One page's objects, in the page's own coordinates, paint order kept.
///
/// A copy rather than a view: the emitter draws from a scene and only from a
/// scene, so the cheapest way to keep one drawing loop for both modes is to
/// hand it a scene that is already imposed.
pub fn page(scene: &Scene, cote: Cote, g: &SpreadGeometry) -> Vec<Object> {
    let dx = decalage(cote, g);
    scene
        .objects
        .iter()
        .filter(|o| cote_de(o, g) == cote)
        .map(|o| {
            let mut o = o.clone();
            o.rect.x += dx;
            deplacer(&mut o.role, dx);
            o
        })
        .collect()
}

/// Le pointillé d'une frise pour cette page, et de combien il glisse : rien
/// quand il est sur l'autre (il ne franchit jamais le pli).
pub fn fil<'s>(scene: &'s Scene, cote: Cote, g: &SpreadGeometry) -> (&'s [crate::pdf::Point], f64) {
    let ici = scene
        .fil
        .first()
        .is_some_and(|p| (p.x < g.media_w / 2.0) == (cote == Cote::Gauche));
    (if ici { &scene.fil } else { &[] }, decalage(cote, g))
}

/// Slide an object's anchor with its box.
///
/// An exhaustive match on purpose: the day a role carries a second point, this
/// stops compiling instead of quietly leaving that point in the old frame.
fn deplacer(role: &mut Role, dx: f64) {
    match role {
        Role::PhotoCaption { at, .. }
        | Role::ChapterCaption { at, .. }
        | Role::Text { at, .. }
        | Role::FreeText { at, .. } => at.x += dx,
        Role::Photo { .. }
        | Role::Forme { .. }
        | Role::Ornement { .. }
        | Role::Sticker { .. }
        | Role::Carte { .. } => {}
    }
}

/// How many objects sit on the left page of a spread.
///
/// The preflight's question about the first spread, and only about it: that
/// page is the one the imposition does not print.
pub fn objets_a_gauche(scene: &Scene, g: &SpreadGeometry) -> usize {
    scene
        .objects
        .iter()
        .filter(|o| cote_de(o, g) == Cote::Gauche)
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// La rogne exacte ne touche que Peecho : partout ailleurs la feuille est
    /// celle de `page_simple`, débord compris.
    #[test]
    fn la_feuille_ne_perd_son_debord_que_chez_peecho() {
        let a = Album::new(
            "Corse",
            std::path::Path::new("/photos"),
            crate::model::Size { w: 210.0, h: 210.0 },
        );
        for p in PrinterProfile::tous() {
            for cote in [Cote::Gauche, Cote::Droite] {
                let f = feuille(&a, p, cote);
                if p.id == "peecho" {
                    assert_eq!((f.media_w, f.media_h), (210.0, 210.0));
                    assert_eq!(f.trim, [0.0, 0.0, 210.0, 210.0]);
                } else {
                    let s = page_simple(&a, cote);
                    assert_eq!(
                        (f.media_w, f.media_h, f.trim),
                        (s.media_w, s.media_h, s.trim)
                    );
                }
            }
        }
    }
    use crate::model::{Size, Slot, Spread};
    use crate::pdf;

    fn planche(template: &str, photos: usize) -> Spread {
        Spread {
            template: template.into(),
            slots: (0..photos)
                .map(|i| Slot::new(format!("{i}.jpg"), [0.5, 0.5]))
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

    fn album(template: &str, photos: usize) -> Album {
        let mut a = Album::new("t", std::path::Path::new("/p"), Size { w: 210.0, h: 210.0 });
        a.bleed_mm = 3.0;
        a.spreads.push(planche(template, photos));
        a
    }

    /// L'imposition de la décision 3, page par page : le recto seul en tête,
    /// une blanche en queue, le compte qui tombe sur 2n, et les deux pages
    /// composées en regard qui restent en regard.
    #[test]
    fn l_imposition_pose_le_faux_titre_en_page_un() {
        let pages = ordre(48);
        assert_eq!(pages.len(), 96, "48 planches font 96 pages");
        assert_eq!(pages[0], Page::Planche(0, Cote::Droite), "p1 est un recto");
        assert_eq!(pages[1], Page::Planche(1, Cote::Gauche), "p2");
        assert_eq!(pages[2], Page::Planche(1, Cote::Droite), "p3");
        assert_eq!(pages[93], Page::Planche(47, Cote::Gauche), "p94");
        assert_eq!(
            pages[94],
            Page::Planche(47, Cote::Droite),
            "p95, le colophon"
        );
        assert_eq!(pages[95], Page::Blanche, "p96, le verso du colophon");

        // La moitié gauche de la première planche est la seule qui ne
        // s'imprime pas, et c'est la seule.
        assert!(!pages.contains(&Page::Planche(0, Cote::Gauche)));
        for p in 1..48 {
            assert!(
                pages.contains(&Page::Planche(p, Cote::Gauche)),
                "{p} à gauche"
            );
            assert!(
                pages.contains(&Page::Planche(p, Cote::Droite)),
                "{p} à droite"
            );
        }

        // Les deux pages d'une planche restent adjacentes, et dans l'ordre.
        for (i, p) in pages.iter().enumerate() {
            if let Page::Planche(planche, Cote::Gauche) = p {
                assert_eq!(
                    pages[i + 1],
                    Page::Planche(*planche, Cote::Droite),
                    "p{}",
                    i + 1
                );
            }
        }

        // Le faux-titre est en p1 et le colophon en p95 : deux impaires, donc
        // deux rectos, comme dans un livre.
        let recto = |i: usize| (i + 1) % 2 == 1;
        assert!(recto(0) && recto(94));
        assert!(
            ordre(0).is_empty(),
            "un album sans planche n'a pas de blanche"
        );
    }

    /// La feuille d'une page simple : le fond perdu sur les trois bords
    /// extérieurs, rien au pli, qui n'est pas du même côté à gauche et à
    /// droite.
    #[test]
    fn une_page_simple_ne_saigne_pas_au_pli() {
        let a = album("duo", 2);
        let g = page_simple(&a, Cote::Gauche);
        let d = page_simple(&a, Cote::Droite);
        assert_eq!((g.media_w, g.media_h), (213.0, 216.0));
        assert_eq!((d.media_w, d.media_h), (213.0, 216.0));
        assert_eq!(g.trim, [3.0, 3.0, 213.0, 213.0]);
        assert_eq!(d.trim, [0.0, 3.0, 210.0, 213.0]);
    }

    /// La découpe : chaque objet part sur sa page, dans les coordonnées de
    /// cette page, l'ordre de peinture gardé, et l'ancre d'un texte suit sa
    /// boîte.
    #[test]
    fn la_decoupe_range_chaque_objet_dans_sa_page() {
        let mut a = album("duo", 2);
        a.spreads[0].slots[0].caption = Some("Calvi".into());
        a.spreads[0].slots[1].caption = Some("Bonifacio".into());
        let g = pdf::geometry(&a);
        let scene = Scene::of(&a.spreads[0], &g);

        let gauche = page(&scene, Cote::Gauche, &g);
        let droite = page(&scene, Cote::Droite, &g);
        assert_eq!(
            gauche.len() + droite.len(),
            scene.objects.len(),
            "rien ne se perd"
        );
        assert_eq!(gauche.len(), 2, "une photo et sa légende");

        // La page gauche ne bouge pas : son bord extérieur est déjà l'origine.
        let cellule = pdf::page_box(false, &g);
        assert_eq!(gauche[0].rect.x, cellule.x);
        // La page droite est ramenée sur sa propre feuille : le pli, qui était
        // à 213, devient son bord gauche.
        let droite_avant = pdf::page_box(true, &g);
        assert!(
            (droite[0].rect.x - (droite_avant.x - 213.0)).abs() < 1e-9,
            "{:?}",
            droite[0].rect
        );
        let Role::PhotoCaption { at, .. } = &droite[1].role else {
            panic!("une légende")
        };
        assert!(
            (at.x - pdf::MARGE_PLI_MM).abs() < 1e-9,
            "l'ancre suit la boîte : {}",
            at.x
        );

        // Et tout reste dans la feuille de sa page.
        let feuille = page_simple(&a, Cote::Droite);
        for o in droite.iter().chain(gauche.iter()) {
            assert!(
                o.rect.x >= -1e-9 && o.rect.x + o.rect.w <= feuille.media_w + 1e-9,
                "{:?} déborde de la feuille",
                o.rect
            );
        }
    }

    /// La page que l'imposition n'imprime pas doit être vide, et c'est le
    /// prévol qui le refuse. Ici on mesure seulement ce qu'il lit : une page
    /// de garde ne porte rien à gauche, une planche de photos si.
    #[test]
    fn la_moitie_gauche_d_une_page_de_garde_est_vide() {
        let a = album("duo", 2);
        let g = pdf::geometry(&a);
        assert_eq!(
            objets_a_gauche(&Scene::of(&a.spreads[0], &g), &g),
            1,
            "un duo porte une photo à gauche"
        );

        let mut garde = planche(crate::garde::TEMPLATE, 0);
        garde.text = Some("Corse".into());
        assert_eq!(
            objets_a_gauche(&Scene::of(&garde, &g), &g),
            0,
            "le faux-titre est au recto, sa page de gauche est blanche"
        );
    }
}
