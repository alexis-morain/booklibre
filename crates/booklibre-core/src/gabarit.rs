//! The template catalogue as data. A template used to be an arm in a match,
//! written twice (`pdf.rs::slots_for` and the editor's TypeScript port); it
//! is now a `Spec`, a set of parameters the generator emits once and one
//! interpreter turns into rectangles. The editor consumes the engine's dump
//! and redeclares nothing: this file is the only place a layout dimension
//! exists.
//!
//! The generator's vocabulary is small on purpose: a page is empty, full
//! bleed, or a grid of cells fitted to a ratio; slots run page by page or
//! row by row; a verso variant is derived, never written, and only exists
//! where the layout is asymmetric, because flipping a symmetric spread
//! changes nothing. New templates are new parameter values, and the linter
//! decides which generated combinations are worth offering
//! (`Densite::offertes` is the model).

use crate::pdf::{fitted, full_page, grid, page_box, Rect, SpreadGeometry};
use anyhow::{Context, Result};
use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;

/// Cell aspect of the margined landscape cells (stacks, quads).
pub const CELL_LANDSCAPE: f64 = 4.0 / 3.0;
/// Cell aspect of the portrait cells (solo, duo_portrait, pairs).
pub const CELL_PORTRAIT: f64 = 0.75;
/// Cell aspect of the panorama cells.
pub const CELL_PANO: f64 = 2.0;
/// Cell aspect of the narrow cells, for 18,5:9-style phone portraits.
pub const CELL_ETROIT: f64 = 0.5;
/// Cell aspect of the square cell, for square-ish photos on non-square
/// pages where no other cell comes close.
pub const CELL_CARRE: f64 = 1.0;

/// What covers one page of a spread.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Page {
    /// Nothing.
    Vide,
    /// One photo, full bleed, margins ignored.
    Pleine,
    /// `cols` × `rangs` cells in the margined box, each centred and fitted
    /// to `ratio`; `None` keeps the raw cell shape (free aspect).
    Grille {
        cols: usize,
        rangs: usize,
        ratio: Option<f64>,
    },
    /// Trois photos de deux tailles qui remplissent la page : la grande tient
    /// un côté, les deux petites se partagent l'autre.
    Montage(Cote),
}

/// Le côté de la page que tient la grande photo d'un [`Page::Montage`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cote {
    Haut,
    Bas,
    Gauche,
    Droite,
}

/// How slot indices run across the two pages.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Ordre {
    /// Left page's cells, then the right page's.
    ParPage,
    /// Row by row across the whole spread (a quad reads l0 r0 l1 r1).
    ParRangee,
}

/// One template: a name, and enough parameters to draw it anywhere.
#[derive(Debug, Clone)]
pub struct Spec {
    pub nom: &'static str,
    pub capacite: usize,
    pub gauche: Page,
    pub droite: Page,
    pub ordre: Ordre,
    /// Signed caption height, in millimetres. Positive reserves a white band
    /// under the frame (the cells lift to clear it, the baseline hangs in
    /// it); negative declares an overlay printed over the photo; zero leaves
    /// the caption to the free-spot hunt in `pdf::caption_anchor`. One
    /// number, and the linter's two caption counters read its sign.
    pub legende: f64,
    /// The band declared by `legende` sits at the top of the pages instead of
    /// under the frame: a text block heads the left page and the cells hang
    /// beneath it. Named `_t<mm>` where the bottom band is `_b<mm>`.
    pub en_tete: bool,
    /// Le carnet (C-s1) : chaque case penche et porte un bord blanc. Nommé
    /// `_k<degrés>w<mm>`. Aucune disposition du catalogue ni des `RETENUS` n'en
    /// porte : seule la famille de C-s2 (`RETENUS_CARNET`, jugée au banc) et un
    /// nom écrit à la main y mènent, et le Composer ne la choisit que si le
    /// thème de l'album la demande.
    pub carnet: Option<Carnet>,
}

/// Ce qui fait d'une disposition un carnet : l'angle de ses cases (alternés,
/// une sur deux dans l'autre sens, dans l'ordre des cases) et le bord blanc
/// qui entoure chaque photo.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Carnet {
    /// Degrés, sens antihoraire, autour du centre de la case. De 1 à
    /// [`CARNET_ANGLE_MAX`] : quelques degrés, jamais une case couchée.
    pub angle_deg: f64,
    /// Largeur du bord blanc, en millimètres, de tous les côtés de la photo.
    pub bord_mm: f64,
    /// La frise (`_fil`) : seule la page de six photos penche, dans l'ordre du
    /// temps, et un pointillé relie ses photos ([`frise`]). L'autre page reste
    /// droite, et peut saigner.
    pub fil: bool,
}

/// Les carnets que le moteur sait dessiner **hors de tout sélecteur** : trois
/// noms qui servent aux tests et à la parité (le dump les décrit à l'éditeur,
/// la fixture de scène les pose). Aucun n'est offert ni retenu : ils sont
/// volontairement hors vocabulaire (angle de 4°, bord de 0 ou de 8 mm, bande de
/// légende), pour que les tests d'extrêmes de C-s1 gardent leur matière. La
/// famille, elle, est dans [`RETENUS_CARNET`].
pub const CARNETS_D_ESSAI: &[&str] = &["g_1x1q_1x1q_k4w5", "g_1x2l_2x1c_b8_k8w6", "g_p_1x1f_k3w0"];

/// Plus loin qu'ici une case n'est plus « un peu de travers ».
pub const CARNET_ANGLE_MAX: f64 = 15.0;
/// Un bord de deux centimètres est déjà un cadre ; au-delà, le nom est refusé.
pub const CARNET_BORD_MAX_MM: f64 = 20.0;

/// Une case telle qu'une disposition la produit : la fenêtre de la photo (la
/// « case réelle », celle dont le ppi se mesure), son angle autour de son
/// centre, et le bord blanc qui l'entoure. Droite et sans bord, c'est le
/// rectangle que `slots` a toujours rendu, au bit.
#[derive(Debug, Clone, Copy)]
pub struct Case {
    pub rect: Rect,
    pub angle: f64,
    pub bord_mm: f64,
}

impl Case {
    /// La boîte qui entoure la case une fois tournée, bord compris : la
    /// place que la case prend sur la page, celle que les légendes évitent.
    pub fn emprise(&self) -> Rect {
        crate::scene::emprise(&self.rect, self.angle, self.bord_mm)
    }
}

impl Spec {
    /// A layout where both pages read the same is its own mirror: flipping
    /// it changes nothing, so no verso variant exists for it.
    pub fn symetrique(&self) -> bool {
        self.gauche == self.droite
    }
}

/// The families the generator emits, recto side (lead on the right page).
/// Order matters: the picker and the dump keep it.
fn familles() -> Vec<Spec> {
    let une = |ratio: Option<f64>| Page::Grille {
        cols: 1,
        rangs: 1,
        ratio,
    };
    // The historic catalogue declares no band and no overlay: its captions
    // keep hunting the free margin spots, exactly as before the sign existed.
    let v = |nom, capacite, gauche, droite, ordre| Spec {
        nom,
        capacite,
        gauche,
        droite,
        ordre,
        legende: 0.0,
        en_tete: false,
        carnet: None,
    };
    use Ordre::*;
    use Page::*;
    vec![
        v("full1", 1, Vide, Pleine, ParPage),
        v("solo", 1, Vide, une(Some(CELL_PORTRAIT)), ParPage),
        v("solo_paysage", 1, Vide, une(Some(CELL_LANDSCAPE)), ParPage),
        v("solo_pano", 1, Vide, une(Some(CELL_PANO)), ParPage),
        v("solo_etroit", 1, Vide, une(Some(CELL_ETROIT)), ParPage),
        v("solo_carre", 1, Vide, une(Some(CELL_CARRE)), ParPage),
        v("duo", 2, une(None), une(None), ParPage),
        v(
            "duo_portrait",
            2,
            une(Some(CELL_PORTRAIT)),
            une(Some(CELL_PORTRAIT)),
            ParPage,
        ),
        v(
            "duo_paysage",
            2,
            une(Some(CELL_LANDSCAPE)),
            une(Some(CELL_LANDSCAPE)),
            ParPage,
        ),
        v(
            "duo_etroit",
            2,
            une(Some(CELL_ETROIT)),
            une(Some(CELL_ETROIT)),
            ParPage,
        ),
        v(
            "duo_pano",
            2,
            une(Some(CELL_PANO)),
            une(Some(CELL_PANO)),
            ParPage,
        ),
        v(
            "trio",
            3,
            Grille {
                cols: 1,
                rangs: 2,
                ratio: Some(CELL_LANDSCAPE),
            },
            Pleine,
            ParPage,
        ),
        v(
            "trio_portrait",
            3,
            Grille {
                cols: 2,
                rangs: 1,
                ratio: Some(CELL_PORTRAIT),
            },
            Pleine,
            ParPage,
        ),
        v(
            "quad",
            4,
            Grille {
                cols: 1,
                rangs: 2,
                ratio: Some(CELL_LANDSCAPE),
            },
            Grille {
                cols: 1,
                rangs: 2,
                ratio: Some(CELL_LANDSCAPE),
            },
            ParRangee,
        ),
        v(
            "quad_portrait",
            4,
            Grille {
                cols: 2,
                rangs: 1,
                ratio: Some(CELL_PORTRAIT),
            },
            Grille {
                cols: 2,
                rangs: 1,
                ratio: Some(CELL_PORTRAIT),
            },
            ParPage,
        ),
        v(
            "quad_etroit",
            4,
            Grille {
                cols: 2,
                rangs: 1,
                ratio: Some(CELL_ETROIT),
            },
            Grille {
                cols: 2,
                rangs: 1,
                ratio: Some(CELL_ETROIT),
            },
            ParPage,
        ),
        v(
            "quad_pano",
            4,
            Grille {
                cols: 1,
                rangs: 2,
                ratio: Some(CELL_PANO),
            },
            Grille {
                cols: 1,
                rangs: 2,
                ratio: Some(CELL_PANO),
            },
            ParRangee,
        ),
        v(
            "six",
            6,
            Grille {
                cols: 2,
                rangs: 2,
                ratio: None,
            },
            Grille {
                cols: 1,
                rangs: 2,
                ratio: Some(CELL_LANDSCAPE),
            },
            ParPage,
        ),
        v(
            "octo",
            8,
            Grille {
                cols: 2,
                rangs: 2,
                ratio: None,
            },
            Grille {
                cols: 2,
                rangs: 2,
                ratio: None,
            },
            ParPage,
        ),
        // Photo-less spreads the editor inserts, and the two book ends. Zero
        // capacity keeps them out of the picker and of count-driven rules.
        v("vide", 0, Vide, Vide, ParPage),
        v("texte", 0, Vide, Vide, ParPage),
        v("colophon", 0, Vide, Vide, ParPage),
        v("garde", 0, Vide, Vide, ParPage),
    ]
}

/// The whole catalogue: every family, its derived verso right behind it
/// when the layout is asymmetric. Built once; the names are leaked so the
/// catalogue keeps the `&'static str` the rest of the engine speaks.
pub fn catalogue() -> &'static [Spec] {
    static CATALOGUE: std::sync::LazyLock<Vec<Spec>> = std::sync::LazyLock::new(|| {
        let mut out = Vec::new();
        for f in familles() {
            let miroir = (!f.symetrique() && f.capacite > 0).then(|| Spec {
                nom: &*Box::leak(format!("{}_verso", f.nom).into_boxed_str()),
                capacite: f.capacite,
                gauche: f.droite,
                droite: f.gauche,
                ordre: f.ordre,
                legende: f.legende,
                en_tete: f.en_tete,
                carnet: f.carnet,
            });
            out.push(f);
            out.extend(miroir);
        }
        out
    });
    &CATALOGUE
}

pub fn spec(nom: &str) -> Option<&'static Spec> {
    if let Some(s) = offerts().iter().find(|s| s.nom == nom) {
        return Some(s);
    }
    // An album.json may carry a generated name the offered list no longer
    // holds (another machine, a later measurement): the name encodes its
    // parameters, so the geometry is still exactly reconstructible. This is
    // the hand-repairable album.json doctrine applied to generated templates.
    spec_generee(nom)
}

// ---------------------------------------------------------------------------
// The parametric generator (1.5). It enumerates the combination space inside
// the vocabulary above; the bench (`banc.rs`) substitutes each candidate into
// the composed reference sets and the linter's counters decide which ones
// exist. A candidate only reaches `RETENUS` measured green on the three sets,
// exactly like a pace reaches `Densite::offertes`.
// ---------------------------------------------------------------------------

/// Canonical caption band of the generated templates, in millimetres.
/// One height, not a continuum: the linter judges combinations, and two
/// bands 1 mm apart are the same combination to every eye.
pub const BANDE_GENEREE: f64 = 8.0;

/// Ratio vocabulary of the generated names: one letter per cell shape.
const RATIOS: [(char, Option<f64>); 6] = [
    ('e', Some(CELL_ETROIT)),
    ('q', Some(CELL_PORTRAIT)),
    ('c', Some(CELL_CARRE)),
    ('l', Some(CELL_LANDSCAPE)),
    ('n', Some(CELL_PANO)),
    ('f', None),
];

/// Capacities the composer's chunker actually produces. A generated template
/// of capacity 5 or 7 would never be emitted on a spread, so its verdict
/// would be hollow by construction: it is not enumerated.
const CAPACITES: [usize; 6] = [1, 2, 3, 4, 6, 8];

fn capacite_page(p: &Page) -> usize {
    match p {
        Page::Vide => 0,
        Page::Pleine => 1,
        Page::Grille { cols, rangs, .. } => cols * rangs,
        Page::Montage(_) => 3,
    }
}

/// The page states the generator combines, in a fixed order (the order is
/// the canonical form: a pair is only emitted with its earlier state on the
/// left, the derived verso covers the mirror).
fn etats_page() -> Vec<Page> {
    let mut v = vec![Page::Vide, Page::Pleine];
    for cols in 1..=4 {
        for rangs in 1..=4 {
            for (_, ratio) in RATIOS {
                v.push(Page::Grille { cols, rangs, ratio });
            }
        }
    }
    v
}

fn code_ratio(ratio: Option<f64>) -> char {
    RATIOS
        .iter()
        .find(|(_, r)| match (r, ratio) {
            (None, None) => true,
            (Some(a), Some(b)) => (a - b).abs() < 1e-12,
            _ => false,
        })
        .map(|(c, _)| *c)
        .expect("un ratio généré vient de RATIOS")
}

fn code_page(p: &Page) -> String {
    match p {
        Page::Vide => "v".into(),
        Page::Pleine => "p".into(),
        Page::Grille { cols, rangs, ratio } => {
            format!("{cols}x{rangs}{}", code_ratio(*ratio))
        }
        Page::Montage(cote) => MONTAGES_PAGE
            .iter()
            .find(|(_, c)| c == cote)
            .map(|(code, _)| (*code).to_string())
            .expect("chaque côté a son code"),
    }
}

/// Les pages à trois photos de deux tailles, par leur code dans un nom.
const MONTAGES_PAGE: [(&str, Cote); 4] = [
    ("mh", Cote::Haut),
    ("mb", Cote::Bas),
    ("mg", Cote::Gauche),
    ("md", Cote::Droite),
];

fn parse_page(code: &str) -> Option<Page> {
    match code {
        "v" => return Some(Page::Vide),
        "p" => return Some(Page::Pleine),
        _ => {}
    }
    if let Some((_, cote)) = MONTAGES_PAGE.iter().find(|(c, _)| *c == code) {
        return Some(Page::Montage(*cote));
    }
    let (dims, ratio) = code.split_at(code.len().checked_sub(1)?);
    let ratio = RATIOS
        .iter()
        .find(|(c, _)| c.to_string() == ratio)
        .map(|(_, r)| *r)?;
    let (cols, rangs) = dims.split_once('x')?;
    let (cols, rangs) = (cols.parse().ok()?, rangs.parse().ok()?);
    if !(1..=9).contains(&cols) || !(1..=9).contains(&rangs) {
        return None;
    }
    Some(Page::Grille { cols, rangs, ratio })
}

/// The generated name encodes the parameters, whole: `g_<gauche>_<droite>`
/// plus `_b<mm>` when a band is declared. The parser below inverts it.
fn nom_genere(gauche: &Page, droite: &Page, legende: f64) -> String {
    let mut nom = format!("g_{}_{}", code_page(gauche), code_page(droite));
    if legende > 0.0 {
        nom.push_str(&format!("_b{}", legende as u32));
    }
    nom
}

/// A `Spec` reconstructed from a generated name, `_verso` included, or None
/// when the name does not speak the generated grammar.
pub fn parse_genere(nom: &str) -> Option<Spec> {
    let base = nom.strip_suffix("_verso");
    let corps = base.unwrap_or(nom);
    let mut parts = corps.split('_');
    if parts.next()? != "g" {
        return None;
    }
    let gauche = parse_page(parts.next()?)?;
    let droite = parse_page(parts.next()?)?;
    let mut suite = parts.next();
    let (legende, en_tete) = match suite {
        Some(b) if !b.starts_with('k') => {
            suite = parts.next();
            match b.strip_prefix('b') {
                Some(mm) => (f64::from(mm.parse::<u32>().ok()?), false),
                None => (f64::from(b.strip_prefix('t')?.parse::<u32>().ok()?), true),
            }
        }
        _ => (0.0, false),
    };
    let mut carnet = match suite {
        None => None,
        Some(k) => Some(parse_carnet(k)?),
    };
    match parts.next() {
        None => {}
        Some("fil") => {
            let six = |p: &Page| matches!(p, Page::Grille { .. }) && capacite_page(p) == 6;
            // Une page de six et une seule : le pointillé ne franchit pas le pli.
            if six(&gauche) == six(&droite) {
                return None;
            }
            carnet.as_mut()?.fil = true;
        }
        Some(_) => return None,
    }
    if parts.next().is_some() {
        return None;
    }
    let capacite = capacite_page(&gauche) + capacite_page(&droite);
    if capacite == 0 {
        return None;
    }
    // A verso name mirrors the pages, exactly like the derived versos of the
    // catalogue; a symmetric layout has no verso to name.
    let (gauche, droite) = if base.is_some() {
        if gauche == droite {
            return None;
        }
        (droite, gauche)
    } else {
        (gauche, droite)
    };
    Some(Spec {
        nom: &*Box::leak(nom.to_string().into_boxed_str()),
        capacite,
        gauche,
        droite,
        ordre: Ordre::ParPage,
        legende,
        en_tete,
        carnet,
    })
}

/// `k<degrés>w<mm>`, deux entiers sans signe : de 1 à [`CARNET_ANGLE_MAX`]
/// degrés, de 0 à [`CARNET_BORD_MAX_MM`] millimètres. Hors de là, le nom est
/// refusé tel qu'il est écrit, jamais ramené dans la fourchette.
fn parse_carnet(k: &str) -> Option<Carnet> {
    let (angle, bord) = k.strip_prefix('k')?.split_once('w')?;
    // Pas de zéro initial : `k04w05` serait un second nom pour `k4w5`, et un
    // nom a une seule écriture.
    let chiffres = |s: &str| {
        !s.is_empty()
            && s.bytes().all(|b| b.is_ascii_digit())
            && (s.len() == 1 || !s.starts_with('0'))
    };
    if !chiffres(angle) || !chiffres(bord) {
        return None;
    }
    let (angle, bord) = (angle.parse::<u32>().ok()?, bord.parse::<u32>().ok()?);
    if !(1..=CARNET_ANGLE_MAX as u32).contains(&angle) || bord > CARNET_BORD_MAX_MM as u32 {
        return None;
    }
    Some(Carnet {
        angle_deg: f64::from(angle),
        bord_mm: f64::from(bord),
        fil: false,
    })
}

/// Every candidate the bench measures, recto side, in a stable order.
///
/// The bounds are deliberate: the vocabulary of `Spec` only, cols and rangs
/// 1..=4, the five cell ratios plus the free cell, capacity in the sizes the
/// chunker produces, caption in {none, one canonical band}. `ParRangee` is
/// not enumerated (it renumbers, it does not move a rectangle) and neither
/// is the overlay (its geometry is its zero twin's, and the linter counts
/// every caption on it as a defect: nothing measurable to offer). A pair is
/// emitted once, canonically ordered; the verso is derived like everywhere
/// else. Combinations parameter-identical to a historical family (either
/// way round) are excluded: those are already offered.
pub fn combinaisons() -> &'static [Spec] {
    static COMBINAISONS: std::sync::LazyLock<Vec<Spec>> = std::sync::LazyLock::new(|| {
        let etats = etats_page();
        let historiques: Vec<(Page, Page)> =
            familles().iter().map(|f| (f.gauche, f.droite)).collect();
        let mut out = Vec::new();
        for i in 0..etats.len() {
            for j in i..etats.len() {
                let (gauche, droite) = (etats[i], etats[j]);
                let capacite = capacite_page(&gauche) + capacite_page(&droite);
                if !CAPACITES.contains(&capacite) {
                    continue;
                }
                for legende in [0.0, BANDE_GENEREE] {
                    let deja = legende == 0.0
                        && historiques.iter().any(|(g, d)| {
                            (*g == gauche && *d == droite) || (*g == droite && *d == gauche)
                        });
                    if deja {
                        continue;
                    }
                    out.push(Spec {
                        nom: &*Box::leak(nom_genere(&gauche, &droite, legende).into_boxed_str()),
                        capacite,
                        gauche,
                        droite,
                        ordre: Ordre::ParPage,
                        legende,
                        en_tete: false,
                        carnet: None,
                    });
                }
            }
        }
        out
    });
    &COMBINAISONS
}

// ---------------------------------------------------------------------------
// La famille carnet (C-s2). Même mécanique que les combinaisons ci-dessus :
// un générateur énumère, le banc juge, `RETENUS_CARNET` colle le verdict.
// ---------------------------------------------------------------------------

/// Les deux styles de la famille, `(angle en degrés, bord en mm)`, du plus
/// doux au plus marqué. Un thème en demande un (`carnet = "k5w6"`), le
/// sélecteur pose le doux. Deux, pas un continuum : deux angles à un degré
/// l'un de l'autre sont le même choix pour l'œil, et chaque style multiplie
/// la liste que le banc doit juger.
pub const CARNET_STYLES: [(u32, u32); 2] = [(3, 5), (5, 6)];

/// Le style que le sélecteur pose quand rien ne le fixe : le plus doux.
pub const CARNET_STYLE_DOUX: (u32, u32) = CARNET_STYLES[0];

/// Les nombres de photos d'une planche carnet : ceux que le Composer coupe,
/// moins un (un carnet seul est une photo penchée sur une page, pas une
/// disposition) et moins huit (huit cases penchées ne se lisent plus).
const CARNET_CAPACITES: [usize; 4] = [2, 3, 4, 6];

/// Le nom d'un style, `k<degrés>w<mm>`.
pub fn nom_style_carnet((angle, bord): (u32, u32)) -> String {
    format!("k{angle}w{bord}")
}

/// Un style lu comme un thème l'écrit (`k5w6`) : seulement l'un des deux de la
/// famille, jamais un angle ou un bord que le banc n'a pas jugé.
pub fn style_carnet(nom: &str) -> Option<(u32, u32)> {
    let k = parse_carnet(nom)?;
    let paire = (k.angle_deg as u32, k.bord_mm as u32);
    CARNET_STYLES.contains(&paire).then_some(paire)
}

/// Les candidats de la famille, recto, dans un ordre stable : deux pages qui
/// portent des photos (jamais une page vide ni pleine : un carnet ne saigne
/// pas), de une à trois cases par page, en portrait, carré ou paysage, deux
/// styles. Une paire est émise une fois, le verso dérivé couvre le miroir.
pub fn carnets_candidats() -> &'static [Spec] {
    static CANDIDATS: std::sync::LazyLock<Vec<Spec>> = std::sync::LazyLock::new(|| {
        let formes = [(1, 1), (1, 2), (2, 1), (1, 3), (3, 1), (2, 2)];
        let ratios = [CELL_PORTRAIT, CELL_CARRE, CELL_LANDSCAPE];
        let etats: Vec<Page> = formes
            .iter()
            .flat_map(|&(cols, rangs)| {
                ratios.iter().map(move |&r| Page::Grille {
                    cols,
                    rangs,
                    ratio: Some(r),
                })
            })
            .collect();
        let mut out = Vec::new();
        for i in 0..etats.len() {
            for j in i..etats.len() {
                let (gauche, droite) = (etats[i], etats[j]);
                let capacite = capacite_page(&gauche) + capacite_page(&droite);
                if !CARNET_CAPACITES.contains(&capacite) {
                    continue;
                }
                for (angle, bord) in CARNET_STYLES {
                    let nom = format!(
                        "g_{}_{}_{}",
                        code_page(&gauche),
                        code_page(&droite),
                        nom_style_carnet((angle, bord))
                    );
                    out.push(Spec {
                        nom: &*Box::leak(nom.into_boxed_str()),
                        capacite,
                        gauche,
                        droite,
                        ordre: Ordre::ParPage,
                        legende: 0.0,
                        en_tete: false,
                        carnet: Some(Carnet {
                            angle_deg: f64::from(angle),
                            bord_mm: f64::from(bord),
                            fil: false,
                        }),
                    });
                }
            }
        }
        out
    });
    &CANDIDATS
}

/// Les carnets mesurés verts au banc (`scripts/banc-gabarits.sh`, clef
/// `verts_carnet`) : le nom est toute la déclaration, comme pour `RETENUS`.
/// Seule liste qui porte des carnets dans `offerts()`.
///
/// Mesuré le 2026-11-30 sur les fiches des trois jeux, six formats, trois
/// propositions (54 albums) : 204 candidats, 70 verts. Aucune disposition de
/// six photos n'est verte : la proposition de Mauritanie et celle de random
/// n'ont aucune planche de six photos où la substituer, et un verdict vide
/// n'est pas un vert (la règle du banc pour tout candidat). Huit candidats
/// à trois cases sur une page sont recalés (`carnet_trop_petit`). Relancer le
/// banc avant de toucher à cette liste.
pub const RETENUS_CARNET: &[&str] = &[
    "g_1x1q_1x1q_k3w5",
    "g_1x1q_1x1q_k5w6",
    "g_1x1q_1x1c_k3w5",
    "g_1x1q_1x1c_k5w6",
    "g_1x1q_1x2q_k3w5",
    "g_1x1q_1x2q_k5w6",
    "g_1x1q_1x2c_k3w5",
    "g_1x1q_1x2c_k5w6",
    "g_1x1q_2x1q_k3w5",
    "g_1x1q_2x1q_k5w6",
    "g_1x1q_2x1c_k3w5",
    "g_1x1q_2x1c_k5w6",
    "g_1x1c_1x1c_k3w5",
    "g_1x1c_1x1c_k5w6",
    "g_1x1c_1x1l_k3w5",
    "g_1x1c_1x1l_k5w6",
    "g_1x1c_1x2q_k3w5",
    "g_1x1c_1x2q_k5w6",
    "g_1x1c_1x2c_k3w5",
    "g_1x1c_1x2c_k5w6",
    "g_1x1c_1x2l_k3w5",
    "g_1x1c_1x2l_k5w6",
    "g_1x1c_2x1q_k3w5",
    "g_1x1c_2x1q_k5w6",
    "g_1x1c_2x1c_k3w5",
    "g_1x1c_2x1c_k5w6",
    "g_1x1c_2x1l_k3w5",
    "g_1x1c_2x1l_k5w6",
    "g_1x1c_1x3c_k3w5",
    "g_1x1c_1x3c_k5w6",
    "g_1x1c_1x3l_k3w5",
    "g_1x1c_1x3l_k5w6",
    "g_1x1c_3x1c_k3w5",
    "g_1x1c_3x1c_k5w6",
    "g_1x1l_1x1l_k3w5",
    "g_1x1l_1x1l_k5w6",
    "g_1x1l_1x2c_k3w5",
    "g_1x1l_1x2c_k5w6",
    "g_1x1l_1x2l_k3w5",
    "g_1x1l_1x2l_k5w6",
    "g_1x1l_2x1c_k3w5",
    "g_1x1l_2x1c_k5w6",
    "g_1x1l_2x1l_k3w5",
    "g_1x1l_2x1l_k5w6",
    "g_1x1l_1x3c_k3w5",
    "g_1x1l_1x3c_k5w6",
    "g_1x1l_1x3l_k3w5",
    "g_1x1l_1x3l_k5w6",
    "g_1x1l_3x1c_k3w5",
    "g_1x1l_3x1c_k5w6",
    "g_1x2c_1x2c_k3w5",
    "g_1x2c_1x2c_k5w6",
    "g_1x2c_1x2l_k3w5",
    "g_1x2c_1x2l_k5w6",
    "g_1x2c_2x1c_k3w5",
    "g_1x2c_2x1c_k5w6",
    "g_1x2c_2x1l_k3w5",
    "g_1x2c_2x1l_k5w6",
    "g_1x2l_1x2l_k3w5",
    "g_1x2l_1x2l_k5w6",
    "g_1x2l_2x1c_k3w5",
    "g_1x2l_2x1c_k5w6",
    "g_1x2l_2x1l_k3w5",
    "g_1x2l_2x1l_k5w6",
    "g_2x1c_2x1c_k3w5",
    "g_2x1c_2x1c_k5w6",
    "g_2x1c_2x1l_k3w5",
    "g_2x1c_2x1l_k5w6",
    "g_2x1l_2x1l_k3w5",
    "g_2x1l_2x1l_k5w6",
];

/// Generated templates measured green on the three reference sets — the
/// bench's verdict, pasted from `scripts/banc-gabarits.sh`. The name is the
/// whole declaration: it encodes the parameters, and `offerts()` interprets
/// it.
///
/// Measured 2026-08-19: 3 sets × 6 formats × 3 proposals (54 albums),
/// 1893 candidates enumerated, 186 green (99 with a caption band),
/// 1455 never assignable, 251 short of a set, 1 refused by a counter
/// (g_p_p, legende_sur_photo). Re-run the bench before touching this list.
pub const RETENUS: &[&str] = &[
    "g_v_p_b8",
    "g_v_1x1q_b8",
    "g_v_1x1c_b8",
    "g_v_1x1l_b8",
    "g_v_1x1n_b8",
    "g_v_1x1f",
    "g_v_1x1f_b8",
    "g_v_1x2q",
    "g_v_1x2q_b8",
    "g_v_1x2c",
    "g_v_1x2c_b8",
    "g_v_1x2l",
    "g_v_1x2l_b8",
    "g_v_1x2f",
    "g_v_1x2f_b8",
    "g_v_1x3q",
    "g_v_1x3q_b8",
    "g_v_1x3c",
    "g_v_1x3c_b8",
    "g_v_1x3l",
    "g_v_1x3l_b8",
    "g_v_1x4c",
    "g_v_1x4c_b8",
    "g_v_1x4l",
    "g_v_1x4l_b8",
    "g_v_2x1q",
    "g_v_2x1q_b8",
    "g_v_2x1c",
    "g_v_2x1c_b8",
    "g_v_2x1l",
    "g_v_2x1l_b8",
    "g_v_2x1f",
    "g_v_2x1f_b8",
    "g_v_2x2c",
    "g_v_2x2c_b8",
    "g_v_2x2l",
    "g_v_2x2l_b8",
    "g_v_2x2f",
    "g_v_2x2f_b8",
    "g_v_3x1q",
    "g_v_3x1q_b8",
    "g_v_3x1c",
    "g_v_3x1c_b8",
    "g_v_3x1l",
    "g_v_3x1l_b8",
    "g_v_4x1c",
    "g_v_4x1c_b8",
    "g_v_4x1l",
    "g_v_4x1l_b8",
    "g_p_p_b8",
    "g_p_1x1q",
    "g_p_1x1q_b8",
    "g_p_1x1c",
    "g_p_1x1c_b8",
    "g_p_1x1l",
    "g_p_1x1l_b8",
    "g_p_1x1f",
    "g_p_1x1f_b8",
    "g_p_1x2q",
    "g_p_1x2q_b8",
    "g_p_1x2c",
    "g_p_1x2c_b8",
    "g_p_1x2l_b8",
    "g_p_1x3c",
    "g_p_1x3c_b8",
    "g_p_1x3l",
    "g_p_1x3l_b8",
    "g_p_2x1q_b8",
    "g_p_2x1c",
    "g_p_2x1c_b8",
    "g_p_2x1l",
    "g_p_2x1l_b8",
    "g_p_3x1c",
    "g_p_3x1c_b8",
    "g_p_3x1l",
    "g_p_3x1l_b8",
    "g_1x1q_1x1q_b8",
    "g_1x1q_1x1c",
    "g_1x1q_1x1c_b8",
    "g_1x1q_1x1f",
    "g_1x1q_1x1f_b8",
    "g_1x1q_1x2q",
    "g_1x1q_1x2q_b8",
    "g_1x1q_1x2c",
    "g_1x1q_1x2c_b8",
    "g_1x1q_2x1q",
    "g_1x1q_2x1q_b8",
    "g_1x1q_2x1c",
    "g_1x1q_2x1c_b8",
    "g_1x1c_1x1c",
    "g_1x1c_1x1c_b8",
    "g_1x1c_1x1l",
    "g_1x1c_1x1l_b8",
    "g_1x1c_1x1f",
    "g_1x1c_1x1f_b8",
    "g_1x1c_1x2q",
    "g_1x1c_1x2q_b8",
    "g_1x1c_1x2c",
    "g_1x1c_1x2c_b8",
    "g_1x1c_1x2l",
    "g_1x1c_1x2l_b8",
    "g_1x1c_1x3c",
    "g_1x1c_1x3c_b8",
    "g_1x1c_1x3l",
    "g_1x1c_1x3l_b8",
    "g_1x1c_2x1q",
    "g_1x1c_2x1q_b8",
    "g_1x1c_2x1c",
    "g_1x1c_2x1c_b8",
    "g_1x1c_2x1l",
    "g_1x1c_2x1l_b8",
    "g_1x1c_3x1c",
    "g_1x1c_3x1c_b8",
    "g_1x1c_3x1l",
    "g_1x1c_3x1l_b8",
    "g_1x1l_1x1l_b8",
    "g_1x1l_1x1f",
    "g_1x1l_1x1f_b8",
    "g_1x1l_1x2c",
    "g_1x1l_1x2c_b8",
    "g_1x1l_1x2l",
    "g_1x1l_1x2l_b8",
    "g_1x1l_1x3c",
    "g_1x1l_1x3c_b8",
    "g_1x1l_1x3l",
    "g_1x1l_1x3l_b8",
    "g_1x1l_2x1c",
    "g_1x1l_2x1c_b8",
    "g_1x1l_2x1l",
    "g_1x1l_2x1l_b8",
    "g_1x1l_3x1c",
    "g_1x1l_3x1c_b8",
    "g_1x1l_3x1l",
    "g_1x1l_3x1l_b8",
    "g_1x1f_1x1f_b8",
    "g_1x1f_1x2q",
    "g_1x1f_1x2q_b8",
    "g_1x1f_1x2c",
    "g_1x1f_1x2c_b8",
    "g_1x1f_1x2l",
    "g_1x1f_1x2l_b8",
    "g_1x1f_1x3c",
    "g_1x1f_1x3c_b8",
    "g_1x1f_1x3l",
    "g_1x1f_1x3l_b8",
    "g_1x1f_2x1q",
    "g_1x1f_2x1q_b8",
    "g_1x1f_2x1c",
    "g_1x1f_2x1c_b8",
    "g_1x1f_2x1l",
    "g_1x1f_2x1l_b8",
    "g_1x1f_3x1c",
    "g_1x1f_3x1c_b8",
    "g_1x1f_3x1l",
    "g_1x1f_3x1l_b8",
    "g_1x2c_1x2c",
    "g_1x2c_1x2c_b8",
    "g_1x2c_1x2l",
    "g_1x2c_1x2l_b8",
    "g_1x2c_1x2f",
    "g_1x2c_1x2f_b8",
    "g_1x2c_2x1c",
    "g_1x2c_2x1c_b8",
    "g_1x2c_2x1l",
    "g_1x2c_2x1l_b8",
    "g_1x2l_1x2l_b8",
    "g_1x2l_1x2f",
    "g_1x2l_1x2f_b8",
    "g_1x2l_2x1c",
    "g_1x2l_2x1c_b8",
    "g_1x2l_2x1l",
    "g_1x2l_2x1l_b8",
    "g_1x2f_1x2f",
    "g_1x2f_1x2f_b8",
    "g_1x2f_2x1c",
    "g_1x2f_2x1c_b8",
    "g_1x2f_2x1l",
    "g_1x2f_2x1l_b8",
    "g_2x1c_2x1c",
    "g_2x1c_2x1c_b8",
    "g_2x1c_2x1l",
    "g_2x1c_2x1l_b8",
    "g_2x1l_2x1l",
    "g_2x1l_2x1l_b8",
    "g_2x1f_2x1f",
    "g_2x1f_2x1f_b8",
];

/// Les montages : deux pages pleines de photos, chacune sa grille, de deux à
/// huit photos par planche. C'est ce que le Composer pose le plus souvent.
///
/// Énumérés et non jugés au banc : le Composer vérifie sur chaque photo ce que
/// le banc vérifierait sur les jeux (orientation, 250 ppi, visages), et le
/// sélecteur filtre par [`compatibles_notes`]. Une paire est émise une fois, le
/// verso couvre le miroir, et une paire déjà au catalogue ou dans [`RETENUS`]
/// n'est pas répétée.
pub fn montages() -> &'static [Spec] {
    static MONTAGES: std::sync::LazyLock<Vec<Spec>> = std::sync::LazyLock::new(|| {
        let grille = |cols, rangs, codes: &str| -> Vec<Page> {
            RATIOS
                .iter()
                .filter(|(c, _)| codes.contains(*c))
                .map(|&(_, ratio)| Page::Grille { cols, rangs, ratio })
                .collect()
        };
        let mut etats = vec![Page::Pleine];
        etats.extend(grille(1, 1, "eqclnf"));
        etats.extend(grille(1, 2, "clnf"));
        etats.extend(grille(2, 1, "eqcf"));
        etats.extend(MONTAGES_PAGE.iter().map(|(_, c)| Page::Montage(*c)));
        etats.extend(grille(2, 2, "eqclnf"));
        etats.extend(grille(2, 3, "clf"));
        etats.extend(grille(3, 2, "qcf"));
        let deja: Vec<Spec> = catalogue()
            .iter()
            .cloned()
            .chain(RETENUS.iter().filter_map(|n| parse_genere(n)))
            .filter(|s| s.legende == 0.0)
            .collect();
        let mut out = Vec::new();
        for (i, gauche) in etats.iter().enumerate() {
            for droite in &etats[i..] {
                let capacite = capacite_page(gauche) + capacite_page(droite);
                let connue = deja.iter().any(|s| {
                    (s.gauche == *gauche && s.droite == *droite)
                        || (s.gauche == *droite && s.droite == *gauche)
                });
                if !(2..=8).contains(&capacite) || connue {
                    continue;
                }
                out.push(Spec {
                    nom: &*Box::leak(nom_genere(gauche, droite, 0.0).into_boxed_str()),
                    capacite,
                    gauche: *gauche,
                    droite: *droite,
                    ordre: Ordre::ParPage,
                    legende: 0.0,
                    en_tete: false,
                    carnet: None,
                });
            }
        }
        out
    });
    &MONTAGES
}

/// Les frises : six photos penchées qui se lisent dans l'ordre du temps,
/// reliées par un pointillé, face à une ou deux photos droites. Comme les
/// [`montages`], hors du banc et vérifiées photo par photo.
pub fn frises() -> &'static [Spec] {
    static FRISES: std::sync::LazyLock<Vec<Spec>> = std::sync::LazyLock::new(|| {
        let mut out = Vec::new();
        for face in ["p", "1x1f", "1x2l", "1x2f", "2x1q", "2x1f"] {
            for six in ["2x3c", "2x3l", "3x2c", "3x2q"] {
                for style in CARNET_STYLES {
                    let nom = format!("g_{face}_{six}_{}_fil", nom_style_carnet(style));
                    out.push(parse_genere(&nom).expect("une frise se lit"));
                }
            }
        }
        out
    });
    &FRISES
}

/// Les cases de la page de six d'une frise, `None` pour toute autre
/// disposition : celles que le pointillé relie, dans l'ordre.
pub fn frise(spec: &Spec) -> Option<std::ops::Range<usize>> {
    if !spec.carnet?.fil {
        return None;
    }
    let a = capacite_page(&spec.gauche);
    Some(if a == 6 { 0..6 } else { a..spec.capacite })
}

/// Le pointillé d'une frise : le centre de chaque photo de sa page, dans
/// l'ordre du temps, là où la main les a laissées. Vide pour toute autre
/// disposition, et quand toutes ces photos portent un habit : la page a alors
/// été composée autrement, et le trait ne relierait plus rien.
pub fn fil(spread: &crate::model::Spread, cases: &[Case]) -> Vec<crate::pdf::Point> {
    let page = spec(&spread.template).and_then(frise).unwrap_or(0..0);
    let posees: Vec<_> = page
        .filter_map(|i| Some((spread.slots.get(i)?, cases.get(i)?)))
        .collect();
    if posees.len() < 2 || posees.iter().all(|(s, _)| s.habit.is_some()) {
        return Vec::new();
    }
    posees
        .iter()
        .map(|(_, c)| crate::scene::centre(&c.rect))
        .collect()
}

/// Combien de photos sur la page de gauche, et sur celle de droite.
pub fn par_page(spec: &Spec) -> (usize, usize) {
    (capacite_page(&spec.gauche), capacite_page(&spec.droite))
}

/// Une disposition droite, sans bande de texte, dont les deux pages portent
/// des photos : ce que le Composer essaie.
pub fn montage_droit(spec: &Spec) -> bool {
    let (a, b) = par_page(spec);
    a > 0 && b > 0 && spec.legende == 0.0 && !spec.en_tete && spec.carnet.is_none()
}

/// Une planche dont une page ne porte qu'une photo : celle où l'œil se pose.
pub fn respire(spec: &Spec) -> bool {
    capacite_page(&spec.gauche) == 1 || capacite_page(&spec.droite) == 1
}

/// The whole offered list: the locked historical catalogue, every retained
/// generated template, the [`montages`] and the [`frises`], each with its
/// derived verso. The picker, the G cycle, `compatibles`, the dump and the
/// composer all read this.
pub fn offerts() -> &'static [Spec] {
    static OFFERTS: std::sync::LazyLock<Vec<Spec>> = std::sync::LazyLock::new(|| {
        let mut out = catalogue().to_vec();
        let retenus = RETENUS.iter().chain(RETENUS_CARNET).map(|nom| {
            parse_genere(nom).unwrap_or_else(|| panic!("RETENUS porte un nom illisible : {nom}"))
        });
        let composes = montages().iter().chain(frises()).cloned();
        for spec in retenus.chain(composes) {
            let nom = spec.nom;
            let miroir = (!spec.symetrique()).then(|| Spec {
                nom: &*Box::leak(format!("{nom}_verso").into_boxed_str()),
                capacite: spec.capacite,
                gauche: spec.droite,
                droite: spec.gauche,
                ordre: spec.ordre,
                legende: spec.legende,
                en_tete: spec.en_tete,
                carnet: spec.carnet,
            });
            out.push(spec);
            out.extend(miroir);
        }
        out
    });
    &OFFERTS
}

/// Parse-and-cache fallback of [`spec`]: the leaked `Spec` is kept so a
/// renderer calling in a loop does not leak one copy per call.
fn spec_generee(nom: &str) -> Option<&'static Spec> {
    static CACHE: std::sync::LazyLock<Mutex<HashMap<String, Option<&'static Spec>>>> =
        std::sync::LazyLock::new(|| Mutex::new(HashMap::new()));
    let mut cache = CACHE.lock().unwrap();
    *cache
        .entry(nom.to_string())
        .or_insert_with(|| parse_genere(nom).map(|s| &*Box::leak(Box::new(s))))
}

/// The one interpreter: parameters in, rectangles out, origin bottom-left
/// like the PDF. `n` truncates a partially filled spread.
///
/// Pour un carnet, ce sont les **fenêtres** des photos (la case réelle : son
/// ppi, son recadrage), droites ; l'angle et le bord sont dans [`cases`].
pub fn slots(spec: &Spec, n: usize, g: &SpreadGeometry) -> Vec<Rect> {
    if spec.carnet.is_some() {
        return cases(spec, n, g).into_iter().map(|c| c.rect).collect();
    }
    cellules(spec, n, g)
}

/// Les cellules de la grille, avant tout carnet : celles d'une disposition
/// droite.
fn cellules(spec: &Spec, n: usize, g: &SpreadGeometry) -> Vec<Rect> {
    if spec.capacite == 0 {
        return Vec::new();
    }
    // A positive caption height lifts the content off a band under the
    // frame; overlay (negative) and hunt (zero) leave the geometry alone.
    let bande = spec.legende.max(0.0);
    let en_tete = spec.en_tete;
    let fil = spec.carnet.is_some_and(|c| c.fil);
    let page = |droite: bool, p: &Page| -> Vec<Rect> {
        match p {
            Page::Vide => Vec::new(),
            Page::Pleine => {
                let mut r = full_page(droite, g);
                if bande > 0.0 && en_tete {
                    r.h -= bande;
                } else if bande > 0.0 {
                    // What must survive the cut is measured from the cut: a
                    // full-bleed page with a band stops bleeding at the
                    // bottom, `bande` millimetres above the trim line.
                    let bas = g.bleed + bande;
                    r.h -= bas - r.y;
                    r.y = bas;
                }
                vec![r]
            }
            Page::Grille { cols, rangs, ratio } => {
                let mut b = page_box(droite, g);
                if !en_tete {
                    b.y += bande;
                }
                b.h -= bande;
                // La frise écarte ses photos : le pointillé se lit entre elles.
                let ecart = if fil && cols * rangs == 6 {
                    g.gutter * FRISE_ECART
                } else {
                    g.gutter
                };
                let cells = grid(b, *cols, *rangs, ecart);
                match ratio {
                    Some(r) => cells.into_iter().map(|c| fitted(c, *r)).collect(),
                    None => cells,
                }
            }
            Page::Montage(cote) => {
                let mut b = page_box(droite, g);
                if !en_tete {
                    b.y += bande;
                }
                b.h -= bande;
                montage(b, *cote, g.gutter)
            }
        }
    };
    let gauche = page(false, &spec.gauche);
    let droite = page(true, &spec.droite);
    let mut v = match spec.ordre {
        Ordre::ParPage => {
            let mut v = gauche;
            v.extend(droite);
            v
        }
        // Row by row: the pages hold the same number of rows by
        // construction, and a missing side simply contributes nothing.
        Ordre::ParRangee => {
            let mut v = Vec::with_capacity(gauche.len() + droite.len());
            let rangs = gauche.len().max(droite.len());
            for i in 0..rangs {
                v.extend(gauche.get(i).copied());
                v.extend(droite.get(i).copied());
            }
            v
        }
    };
    v.truncate(n.max(1));
    v
}

/// L'écart entre les photos d'une frise, en gouttières.
const FRISE_ECART: f64 = 1.8;

/// Les trois cases d'un [`Page::Montage`], la grande d'abord si elle est en
/// haut ou à gauche : l'ordre des cases est celui de la lecture. La grande
/// prend la moitié du grand côté de la page, un peu plus quand la page est
/// carrée, pour que les trois restent proches d'une photo.
fn montage(b: Rect, cote: Cote, ecart: f64) -> Vec<Rect> {
    let debout = matches!(cote, Cote::Haut | Cote::Bas);
    let (long, large) = if debout { (b.h, b.w) } else { (b.w, b.h) };
    let part = if long / large > 1.2 { 0.5 } else { 0.6 };
    let grand = (long - ecart) * part;
    let petit = long - ecart - grand;
    let moitie = (large - ecart) / 2.0;
    let r = |x, y, w, h| Rect { x, y, w, h };
    match cote {
        Cote::Haut => vec![
            r(b.x, b.y + petit + ecart, b.w, grand),
            r(b.x, b.y, moitie, petit),
            r(b.x + moitie + ecart, b.y, moitie, petit),
        ],
        Cote::Bas => vec![
            r(b.x, b.y + grand + ecart, moitie, petit),
            r(b.x + moitie + ecart, b.y + grand + ecart, moitie, petit),
            r(b.x, b.y, b.w, grand),
        ],
        Cote::Gauche => vec![
            r(b.x, b.y, grand, b.h),
            r(b.x + grand + ecart, b.y + moitie + ecart, petit, moitie),
            r(b.x + grand + ecart, b.y, petit, moitie),
        ],
        Cote::Droite => vec![
            r(b.x, b.y + moitie + ecart, petit, moitie),
            r(b.x, b.y, petit, moitie),
            r(b.x + petit + ecart, b.y, grand, b.h),
        ],
    }
}

/// Les cases d'une disposition, angle et bord compris. Pour tout ce qui n'est
/// pas un carnet, ce sont les rectangles de [`slots`], droits et sans bord.
///
/// **Une case carnet est la plus grande photo qui tienne dans sa cellule une
/// fois bord et angle posés** : la cellule de la grille est celle d'une
/// disposition droite, déjà dans la boîte de contenu de sa page, et la
/// fenêtre est calculée pour que la boîte tournée, bord compris, y tienne
/// entière. C'est ce qui interdit le fond perdu, le pli et la marge **à la
/// construction** : aucun nom, de n'importe quel angle ou bord du vocabulaire,
/// ne produit une case qui en sorte. Le prévol le vérifie quand même
/// (`case_carnet`), parce qu'un `album.json` se répare à la main.
pub fn cases(spec: &Spec, n: usize, g: &SpreadGeometry) -> Vec<Case> {
    let Some(carnet) = spec.carnet else {
        return cellules(spec, n, g)
            .into_iter()
            .map(|rect| Case {
                rect,
                angle: 0.0,
                bord_mm: 0.0,
            })
            .collect();
    };
    let penchees = frise(spec);
    cellules(spec, n, g)
        .into_iter()
        .enumerate()
        .map(|(i, cellule)| {
            if penchees.as_ref().is_some_and(|f| !f.contains(&i)) {
                return Case {
                    rect: cellule,
                    angle: 0.0,
                    bord_mm: 0.0,
                };
            }
            // Une page pleine saigne : sa « cellule » va jusqu'au bord du
            // papier. Un carnet ne saigne jamais, il se pose dans la boîte de
            // contenu de la page où tombe le centre de la cellule.
            let boite = page_box(cellule.x + cellule.w / 2.0 > g.media_w / 2.0, g);
            let cellule = dans(cellule, boite);
            let angle = if i % 2 == 0 {
                carnet.angle_deg
            } else {
                -carnet.angle_deg
            };
            let (rect, angle, bord_mm) = fenetre_carnet(cellule, angle, carnet.bord_mm);
            Case {
                rect,
                angle,
                bord_mm,
            }
        })
        .collect()
}

/// En deçà, la fenêtre d'une case carnet n'est plus une photo.
pub const FENETRE_MIN_MM: f64 = 1.0;

/// L'intersection de deux rectangles. Une cellule déjà dans la boîte en sort
/// inchangée.
fn dans(r: Rect, boite: Rect) -> Rect {
    let x0 = r.x.max(boite.x);
    let y0 = r.y.max(boite.y);
    let x1 = (r.x + r.w).min(boite.x + boite.w);
    let y1 = (r.y + r.h).min(boite.y + boite.h);
    Rect {
        x: x0,
        y: y0,
        w: (x1 - x0).max(0.0),
        h: (y1 - y0).max(0.0),
    }
}

/// La fenêtre de la photo dans sa cellule : même rapport que la cellule,
/// centrée, la plus grande dont la boîte tournée à `angle`, bord compris,
/// tient dans la cellule. Avec `c = |cos|`, `s = |sin|` et `r = w/h`, la boîte
/// d'une fenêtre de hauteur `k` mesure `k(rc + s) + 2b(c + s)` de large et
/// `k(rs + c) + 2b(c + s)` de haut : deux bornes sur `k`, la plus serrée gagne.
fn fenetre_carnet(cellule: Rect, angle_deg: f64, bord_mm: f64) -> (Rect, f64, f64) {
    let (s, c) = angle_deg.to_radians().sin_cos();
    let (s, c) = (s.abs(), c.abs());
    let r = cellule.w / cellule.h;
    // La plus petite hauteur de fenêtre acceptée, pour que largeur et hauteur
    // gardent au moins `FENETRE_MIN_MM`.
    let k_min = FENETRE_MIN_MM.max(FENETRE_MIN_MM / r);
    let (k_largeur, k_hauteur) = (r * c + s, r * s + c);
    // Un bord qui ne laisse pas `k_min` à la fenêtre est **réduit** jusqu'à le
    // faire : jamais une fenêtre de zéro, jamais un aplat blanc plus large que
    // la cellule. Si même sans bord la cellule est trop petite pour pencher,
    // la case redevient droite : elle reste dans sa cellule, le prévol le dit.
    let bord_max =
        ((cellule.w - k_min * k_largeur).min(cellule.h - k_min * k_hauteur)) / (2.0 * (c + s));
    let bord = if bord_max >= bord_mm {
        bord_mm
    } else {
        bord_max.max(0.0)
    };
    let hauteur = |bord: f64, s: f64, c: f64| {
        ((cellule.w - 2.0 * bord * (c + s)) / (r * c + s))
            .min((cellule.h - 2.0 * bord * (c + s)) / (r * s + c))
    };
    let (angle, bord, k) = {
        let k = hauteur(bord, s, c);
        if k >= k_min - 1e-9 {
            (angle_deg, bord, k)
        } else {
            (0.0, 0.0, cellule.h.min(cellule.w / r))
        }
    };
    let (w, h) = (k * r, k);
    (
        Rect {
            x: cellule.x + (cellule.w - w) / 2.0,
            y: cellule.y + (cellule.h - h) / 2.0,
            w,
            h,
        },
        angle,
        bord,
    )
}

/// Templates a spread can switch to right now, judged the way the linter
/// counts: the capacity fits the photo count (a smaller one keeps the head
/// and drops the tail, exactly like the switch does), and no kept photo
/// would betray its cell's orientation past `audit::ASPECT_BETRAYAL`, the
/// threshold the composer places with. One rule, engine side: the picker
/// and the keyboard cycle both read this list, neither rewrites it.
pub fn compatibles(aspects: &[f64], g: &SpreadGeometry) -> Vec<&'static str> {
    compatibles_notes(aspects, g)
        .into_iter()
        .map(|(nom, _)| nom)
        .collect()
}

/// [`compatibles`] with each template's betrayal beside it, catalogue order
/// kept.
///
/// The picker groups the offered list by arrangement — how many cells on
/// each page, in how many rows — and shows one entry per arrangement
/// instead of one per cell shape; the shape it then applies is the variant
/// these photos fit best. Which one that is, is this number, and it is
/// measured here rather than on the other side of the bridge: the fitness
/// rule has one definition, and a second one drawn on rectangles the editor
/// re-read would be a second definition however carefully it was written.
pub fn compatibles_notes(aspects: &[f64], g: &SpreadGeometry) -> Vec<(&'static str, f64)> {
    offerts()
        .iter()
        .filter(|s| apte(s, aspects, g))
        .map(|s| (s.nom, trahison(s, aspects, g)))
        .collect()
}

/// The worst orientation betrayal a template inflicts on these photos, taken
/// in slot order: 1.0 when every photo matches its cell, growing as the two
/// shapes diverge. `audit::ASPECT_BETRAYAL` is where the composer stops
/// placing and the linter starts counting.
///
/// Measured on the rectangles the spread actually renders — `slots` truncates
/// to the photo count — so a template carrying fewer photos than its capacity
/// is judged on the cells that hold something, never on empty ones. For a
/// full spread this is the arithmetic `compatibles` has always run.
pub fn trahison(spec: &Spec, aspects: &[f64], g: &SpreadGeometry) -> f64 {
    slots(spec, aspects.len(), g)
        .iter()
        .zip(aspects)
        .map(|(r, a)| {
            let c = r.w / r.h;
            (a / c).max(c / a)
        })
        .fold(1.0, f64::max)
}

/// Whether a template can carry these photos on this geometry: it holds all
/// of them, and none betrays its cell. The project's single fitness rule —
/// the picker, the keyboard cycle and the bascule read it, none rewrites it.
pub fn apte(spec: &Spec, aspects: &[f64], g: &SpreadGeometry) -> bool {
    spec.capacite > 0
        && spec.capacite <= aspects.len()
        && trahison(spec, aspects, g) <= crate::audit::ASPECT_BETRAYAL
}

/// `compatibles` for photos of a saved album, named by their `src`, in
/// slot order. The aspects are read on the thumbnail headers (a thumbnail
/// keeps its photo's shape and a header costs nothing), the geometry is
/// the album's own. The live spread travels as the src list, so an
/// unsaved edit still filters right. Feeds the Tauri command and
/// `--gabarits`.
pub fn compatibles_srcs(dir: &Path, srcs: &[String]) -> Result<Vec<(&'static str, f64)>> {
    let album: crate::model::Album = crate::portable::lire(dir)?;
    let thumbs: HashMap<String, String> =
        serde_json::from_str(&std::fs::read_to_string(dir.join("thumbs.json"))?)
            .context("thumbs.json illisible")?;
    let aspects = srcs
        .iter()
        .map(|src| {
            let name = thumbs
                .get(src)
                .with_context(|| format!("{src} absent de thumbs.json"))?;
            let chemin = crate::thumb::chemin(dir, name)
                .with_context(|| format!("vignette de {src} : nom refusé dans thumbs.json"))?;
            let (w, h) = image::image_dimensions(chemin)
                .with_context(|| format!("vignette illisible pour {src}"))?;
            Ok(f64::from(w) / f64::from(h))
        })
        .collect::<Result<Vec<f64>>>()?;
    Ok(compatibles_notes(&aspects, &crate::pdf::geometry(&album)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn geom() -> SpreadGeometry {
        SpreadGeometry {
            media_w: 426.0,
            media_h: 216.0,
            margin: 14.0,
            gutter: 7.0,
            bleed: 3.0,
            legendes: crate::model::CorpsLegendes::NORMAL,
        }
    }

    /// Les mises en page d'essai des tests du carnet : formats de poche à
    /// grand album, marges et gouttières différentes.
    fn geoms() -> Vec<SpreadGeometry> {
        [
            (426.0, 216.0, 14.0, 7.0, 3.0),
            (406.0, 256.0, 12.0, 6.0, 3.0),
            (300.0, 156.0, 10.0, 5.0, 3.0),
            (606.0, 306.0, 20.0, 10.0, 5.0),
        ]
        .into_iter()
        .map(|(media_w, media_h, margin, gutter, bleed)| SpreadGeometry {
            media_w,
            media_h,
            margin,
            gutter,
            bleed,
            legendes: crate::model::CorpsLegendes::NORMAL,
        })
        .collect()
    }

    /// Un nom `_k<degrés>w<mm>` se lit : l'angle et le bord sont ceux du nom,
    /// et les cases penchent à tour de rôle, la première vers la gauche.
    #[test]
    fn un_nom_carnet_se_lit_et_les_cases_penchent_a_tour_de_role() {
        let s = spec("g_1x1c_1x2c_k4w5").expect("le nom se lit");
        assert_eq!(
            s.carnet,
            Some(Carnet {
                angle_deg: 4.0,
                bord_mm: 5.0,
                fil: false,
            })
        );
        let cs = cases(s, 3, &geom());
        assert_eq!(cs.len(), 3);
        assert_eq!(
            cs.iter().map(|c| c.angle).collect::<Vec<_>>(),
            vec![4.0, -4.0, 4.0]
        );
        assert!(cs.iter().all(|c| c.bord_mm == 5.0));
        // Le verso d'un carnet est un carnet.
        let v = spec("g_1x1c_1x2c_k4w5_verso").expect("le verso se lit");
        assert_eq!(v.carnet, s.carnet);
        // Et avec une bande de légende.
        let b = spec("g_1x1c_1x2c_b8_k4w5").expect("la bande et le carnet se lisent");
        assert_eq!((b.legende, b.carnet), (8.0, s.carnet));
    }

    /// Le carnet est un nom que le moteur refuse tel qu'il est écrit : un
    /// angle nul ou couché, un bord démesuré, un reste de nom, un chiffre
    /// manquant. Refuser, jamais arrondir.
    #[test]
    fn un_nom_carnet_hors_vocabulaire_est_refuse() {
        for nom in [
            "g_1x1c_1x1c_k0w5",
            "g_1x1c_1x1c_k16w5",
            "g_1x1c_1x1c_k4w21",
            "g_1x1c_1x1c_k4",
            "g_1x1c_1x1c_kw5",
            "g_1x1c_1x1c_k4w5_x",
            "g_1x1c_1x1c_k4w5_k4w5",
            "g_1x1c_1x1c_k-4w5",
            // Pas d'alias : k04w05 ne se lit pas comme k4w5.
            "g_1x1c_1x1c_k04w5",
            "g_1x1c_1x1c_k4w05",
            "g_1x1c_1x1c_k4w00",
        ] {
            assert!(parse_genere(nom).is_none(), "{nom} aurait dû être refusé");
        }
    }

    /// Sans carnet, `cases` rend les rectangles de `slots` à l'identique :
    /// aucun angle, aucun bord, et le bit près.
    #[test]
    fn sans_carnet_les_cases_sont_les_rectangles_d_hier() {
        for g in geoms() {
            for s in offerts().iter().filter(|s| s.carnet.is_none()) {
                let rs = slots(s, s.capacite, &g);
                let cs = cases(s, s.capacite, &g);
                assert_eq!(rs.len(), cs.len(), "{}", s.nom);
                for (r, c) in rs.iter().zip(&cs) {
                    assert_eq!(
                        [r.x, r.y, r.w, r.h].map(f64::to_bits),
                        [c.rect.x, c.rect.y, c.rect.w, c.rect.h].map(f64::to_bits),
                        "{}",
                        s.nom
                    );
                    assert_eq!((c.angle, c.bord_mm), (0.0, 0.0), "{}", s.nom);
                    let e = c.emprise();
                    assert_eq!(
                        [e.x, e.y, e.w, e.h].map(f64::to_bits),
                        [r.x, r.y, r.w, r.h].map(f64::to_bits)
                    );
                }
            }
        }
    }

    /// **L'interdit tenu par construction** : la boîte tournée d'une case
    /// carnet, bord compris, tient dans la boîte de contenu de sa page — donc
    /// ni fond perdu, ni pli, ni marge. Mesuré sur quatre mises en page et sur
    /// les angles et les bords extrêmes du vocabulaire.
    #[test]
    fn la_boite_tournee_d_une_case_carnet_reste_dans_sa_page() {
        for g in geoms() {
            for (angle, bord) in [(1, 0), (4, 5), (8, 12), (15, 20), (15, 0)] {
                for nom in [
                    format!("g_1x1c_1x1c_k{angle}w{bord}"),
                    format!("g_v_2x2l_k{angle}w{bord}"),
                    format!("g_1x2q_2x1c_k{angle}w{bord}"),
                    format!("g_p_1x1f_k{angle}w{bord}"),
                    format!("g_9x9c_9x9c_k{angle}w{bord}"),
                    format!("g_4x4e_4x4e_k{angle}w{bord}"),
                ] {
                    let s = spec(&nom).unwrap_or_else(|| panic!("{nom} se lit"));
                    for c in cases(s, s.capacite, &g) {
                        assert!(c.rect.w > 0.0 && c.rect.h > 0.0, "{nom} : case vide");
                        let boite =
                            crate::pdf::page_box(c.rect.x + c.rect.w / 2.0 > g.media_w / 2.0, &g);
                        for p in crate::scene::corners(
                            &crate::scene::boite_externe(&c.rect, c.bord_mm),
                            c.angle,
                        ) {
                            assert!(
                                p.x >= boite.x - 1e-9
                                    && p.x <= boite.x + boite.w + 1e-9
                                    && p.y >= boite.y - 1e-9
                                    && p.y <= boite.y + boite.h + 1e-9,
                                "{nom} : le coin ({:.2}, {:.2}) sort de la page {boite:?}",
                                p.x,
                                p.y
                            );
                        }
                    }
                }
            }
        }
    }

    /// **Un bord trop large pour sa cellule est réduit, jamais imprimé hors de
    /// la page** : la fenêtre garde au moins un millimètre, le bord s'amincit
    /// pour la lui laisser, et si la cellule est minuscule la case redevient
    /// droite et sans bord. Le nom reste lisible ; le prévol dit la réduction.
    #[test]
    fn un_bord_trop_large_est_reduit_pour_garder_une_fenetre() {
        for g in geoms() {
            let s = spec("g_9x9c_9x9c_k15w20").unwrap();
            let cs = cases(s, 2, &g);
            for c in &cs {
                assert!(
                    c.rect.w >= 1.0 - 1e-9 && c.rect.h >= 1.0 - 1e-9,
                    "fenêtre {}×{}",
                    c.rect.w,
                    c.rect.h
                );
                assert!(c.bord_mm < 20.0, "le bord n'a pas été réduit");
            }
            // Un bord qui tient reste celui du nom, au bit.
            let tient = cases(spec("g_1x1c_1x1c_k4w5").unwrap(), 2, &g);
            assert!(tient.iter().all(|c| c.bord_mm == 5.0));
        }
    }

    /// Chaque carnet d'essai se lit : un nom que le parseur refuserait serait
    /// écarté du dump en silence (`filter_map`), et la parité ne le verrait pas.
    #[test]
    fn les_carnets_d_essai_se_lisent_tous() {
        for nom in CARNETS_D_ESSAI {
            let s = spec(nom).unwrap_or_else(|| panic!("{nom} ne se lit pas"));
            assert!(s.carnet.is_some(), "{nom}");
        }
    }

    /// Le carnet n'entre ni dans le catalogue historique que le Composer
    /// parcourt, ni dans les combinaisons du banc des droites, ni dans
    /// `RETENUS` : sa famille a sa propre liste (C-s2), et `offerts()` ne porte
    /// de carnet que ceux-là, et les frises.
    #[test]
    fn le_carnet_n_est_que_dans_sa_liste() {
        assert!(catalogue().iter().all(|s| s.carnet.is_none()));
        assert!(combinaisons().iter().all(|s| s.carnet.is_none()));
        assert!(RETENUS.iter().all(|n| !n.contains("_k")));
        let carnets: Vec<&str> = offerts()
            .iter()
            .filter(|s| s.carnet.is_some() && frise(s).is_none())
            .map(|s| s.nom.trim_end_matches("_verso"))
            .collect();
        for nom in &carnets {
            assert!(
                RETENUS_CARNET.contains(nom),
                "{nom} offert sans être retenu"
            );
        }
        for nom in RETENUS_CARNET {
            assert!(carnets.contains(nom), "{nom} retenu mais pas offert");
        }
    }

    /// La famille se génère par paramètres : des dispositions de 2 à 6 photos,
    /// les deux pages portent des photos, aucune page pleine ni vide, deux
    /// styles modestes, une seule écriture par nom, et l'ordre est stable
    /// (le verdict du banc doit nommer le même candidat demain).
    #[test]
    fn la_famille_carnet_se_genere_par_parametres() {
        let c = carnets_candidats();
        assert!(c.len() >= 100, "une famille, pas {} noms", c.len());
        let mut noms = std::collections::HashSet::new();
        for s in c {
            assert!(noms.insert(s.nom), "{} deux fois", s.nom);
            assert!(
                (2..=6).contains(&s.capacite) && s.capacite != 5,
                "{}",
                s.nom
            );
            assert!(s.legende == 0.0 && !s.en_tete, "{}", s.nom);
            for p in [&s.gauche, &s.droite] {
                assert!(matches!(p, Page::Grille { .. }), "{} : page {p:?}", s.nom);
            }
            let k = s.carnet.expect(s.nom);
            assert!(CARNET_STYLES.contains(&(k.angle_deg as u32, k.bord_mm as u32)));
            // Le nom dit les paramètres, tout entiers.
            let p = parse_genere(s.nom).expect(s.nom);
            assert_eq!(
                (p.capacite, p.gauche, p.droite),
                (s.capacite, s.gauche, s.droite)
            );
            assert_eq!(p.carnet, s.carnet);
        }
        assert_eq!(
            c[0].nom, "g_1x1q_1x1q_k3w5",
            "l'ordre d'énumération a bougé"
        );
    }

    /// Les noms retenus sont ceux de la famille, du banc, et rien d'autre.
    #[test]
    fn les_retenus_carnet_viennent_des_candidats() {
        assert!(!RETENUS_CARNET.is_empty(), "le banc n'a rien retenu");
        let candidats: std::collections::HashSet<&str> =
            carnets_candidats().iter().map(|s| s.nom).collect();
        for nom in RETENUS_CARNET {
            assert!(candidats.contains(nom), "{nom} n'est pas un candidat");
        }
        let mut vus = std::collections::HashSet::new();
        assert!(RETENUS_CARNET.iter().all(|n| vus.insert(*n)), "un doublon");
    }

    /// La famille couvre ce que le Composer en attend : des dispositions pour
    /// deux, trois et quatre photos (le banc n'en retient aucune de six, voir
    /// `RETENUS_CARNET`), et les deux styles.
    #[test]
    fn les_retenus_carnet_couvrent_les_capacites_et_les_styles() {
        for cap in [2, 3, 4] {
            assert!(
                RETENUS_CARNET
                    .iter()
                    .filter_map(|n| spec(n))
                    .any(|s| s.capacite == cap),
                "aucun carnet de {cap} photos"
            );
        }
        for (a, b) in CARNET_STYLES {
            assert!(
                RETENUS_CARNET
                    .iter()
                    .filter_map(|n| spec(n))
                    .any(|s| s.carnet
                        == Some(Carnet {
                            angle_deg: f64::from(a),
                            bord_mm: f64::from(b),
                            fil: false,
                        })),
                "aucun carnet k{a}w{b}"
            );
        }
    }

    /// **Aucune case de la famille ne touche le fond perdu ni le pli**, sur
    /// les six formats d'album, et aucune fenêtre n'est réduite : le nom dit
    /// la case que le PDF dessine (« la place »).
    #[test]
    fn la_famille_carnet_ne_touche_ni_fond_perdu_ni_pli_et_garde_son_nom() {
        for g in geoms() {
            for s in carnets_candidats() {
                for c in cases(s, s.capacite, &g) {
                    let k = s.carnet.unwrap();
                    let boite =
                        crate::pdf::page_box(c.rect.x + c.rect.w / 2.0 > g.media_w / 2.0, &g);
                    for p in crate::scene::corners(
                        &crate::scene::boite_externe(&c.rect, c.bord_mm),
                        c.angle,
                    ) {
                        assert!(
                            p.x >= boite.x - 1e-9
                                && p.x <= boite.x + boite.w + 1e-9
                                && p.y >= boite.y - 1e-9
                                && p.y <= boite.y + boite.h + 1e-9,
                            "{} sort de sa page",
                            s.nom
                        );
                    }
                    assert_eq!(c.angle.abs(), k.angle_deg, "{} : angle réduit", s.nom);
                    assert_eq!(c.bord_mm, k.bord_mm, "{} : bord réduit", s.nom);
                }
            }
        }
    }

    /// The historic catalogue declares no band and no overlay: its geometry
    /// must not move an atom. The day a generated band template earns its
    /// place (1.5), it enters beside these, not instead of them.
    #[test]
    fn le_catalogue_historique_ne_declare_aucune_legende() {
        assert!(catalogue().iter().all(|s| s.legende == 0.0));
    }

    /// A positive height lifts the cells off a band under the frame: same
    /// left edge, same width, the bottom raised by exactly the band.
    #[test]
    fn la_bande_positive_souleve_les_cases() {
        let g = geom();
        let duo = spec("duo").unwrap();
        let avant = slots(duo, 2, &g);
        let bande = Spec {
            legende: 8.0,
            ..duo.clone()
        };
        let apres = slots(&bande, 2, &g);
        for (a, b) in avant.iter().zip(&apres) {
            assert!((b.y - (a.y + 8.0)).abs() < 1e-9);
            assert!((b.h - (a.h - 8.0)).abs() < 1e-9);
            assert_eq!(a.x, b.x);
            assert_eq!(a.w, b.w);
        }
    }

    /// What must survive the cut is measured from the cut: a full-bleed page
    /// with a band stops exactly `legende` above the trim line, and still
    /// bleeds at the top.
    #[test]
    fn la_bande_arrete_le_plein_fond_au_dessus_de_la_coupe() {
        let g = geom();
        let bande = Spec {
            legende: 8.0,
            ..spec("full1").unwrap().clone()
        };
        let r = slots(&bande, 1, &g)[0];
        assert!((r.y - (g.bleed + 8.0)).abs() < 1e-9);
        assert!((r.y + r.h - g.media_h).abs() < 1e-9);
    }

    /// 1.1-d : la bande pend sous le cadre, donc sur la page qui le porte.
    /// Une photo seule à droite avec bande posait sa légende sur la gauche
    /// vide, celle que la découpe en pages simples n'imprime pas pour la
    /// première planche. Les gabarits qui portent une photo à gauche ne
    /// bougent pas d'un micron.
    #[test]
    fn la_bande_pend_sur_la_page_qui_porte_les_photos() {
        let g = geom();
        let pli = g.media_w / 2.0;
        for nom in ["g_v_p_b8", "g_v_1x1q_b8", "g_v_1x1l_b8"] {
            let r = crate::pdf::slots_for(nom, 1, &g);
            let at = crate::pdf::caption_anchor(nom, &r, &g);
            assert!(at.x > pli, "{nom} : légende à {} pour un pli à {pli}", at.x);
            let verso = format!("{nom}_verso");
            let r = crate::pdf::slots_for(&verso, 1, &g);
            let at = crate::pdf::caption_anchor(&verso, &r, &g);
            assert!(
                at.x < pli,
                "{verso} : sa photo est à gauche, sa légende aussi"
            );
        }
        // Une bande sur deux pages garde l'ancre d'hier, à gauche.
        let r = crate::pdf::slots_for("g_1x1q_1x1q_b8", 2, &g);
        let deux = crate::pdf::caption_anchor("g_1x1q_1x1q_b8", &r, &g);
        let r = crate::pdf::slots_for("g_v_1x1q_b8_verso", 1, &g);
        let gauche = crate::pdf::caption_anchor("g_v_1x1q_b8_verso", &r, &g);
        assert_eq!(deux.x, gauche.x);
    }

    /// A declared overlay prints over the photo: the geometry is exactly the
    /// zero-height one, only the caption's place and the linter's verdict
    /// change.
    #[test]
    fn la_surimpression_ne_touche_pas_la_geometrie() {
        let g = geom();
        let duo = spec("duo").unwrap();
        let avant = slots(duo, 2, &g);
        let sur = Spec {
            legende: -6.0,
            ..duo.clone()
        };
        for (a, b) in avant.iter().zip(&slots(&sur, 2, &g)) {
            assert_eq!((a.x, a.y, a.w, a.h), (b.x, b.y, b.w, b.h));
        }
    }

    /// The list follows the count and the orientation: a template only
    /// enters when its capacity fits and no kept photo would betray its
    /// cell past the linter's threshold.
    #[test]
    fn compatibles_suit_le_nombre_et_l_orientation() {
        let g = geom();
        let portraits = [0.75, 0.75];
        let c = compatibles(&portraits, &g);
        assert!(c.contains(&"duo_portrait"));
        assert!(
            c.contains(&"solo"),
            "une capacité moindre juge les photos gardées"
        );
        assert!(
            !c.contains(&"duo_pano"),
            "un portrait trahirait la case panorama"
        );
        assert!(
            !c.contains(&"trio"),
            "trois cases pour deux photos, jamais de trou"
        );
        let panos = [2.0, 2.0];
        let cp = compatibles(&panos, &g);
        assert!(cp.contains(&"duo_pano"));
        assert!(!cp.contains(&"duo_portrait"));
        assert!(compatibles(&[], &g).is_empty());
    }

    /// The mirror is derived, never written: every asymmetric family has
    /// its `_verso` right behind it, symmetric ones none.
    #[test]
    fn les_versos_sont_derives_de_l_asymetrie() {
        let noms: Vec<&str> = catalogue().iter().map(|s| s.nom).collect();
        assert!(noms.contains(&"full1_verso"));
        assert!(noms.contains(&"trio_verso"));
        assert!(noms.contains(&"six_verso"));
        assert!(!noms.contains(&"duo_verso"));
        assert!(!noms.contains(&"quad_verso"));
        assert!(!noms.contains(&"octo_verso"));
        assert!(!noms.contains(&"vide_verso"));
    }

    /// The enumeration stays inside its bounds: thousands of combinations,
    /// every capacity one the chunker produces, no parameter twin of a
    /// historical family, and a stable order (the bench's verdict must name
    /// the same candidate tomorrow).
    #[test]
    fn les_combinaisons_sont_bornees_et_stables() {
        let c = combinaisons();
        assert!(
            c.len() >= 1500,
            "des milliers de combinaisons, pas {}",
            c.len()
        );
        assert!(c.iter().all(|s| CAPACITES.contains(&s.capacite)));
        assert!(c.iter().all(|s| s.ordre == Ordre::ParPage));
        assert!(c
            .iter()
            .all(|s| s.legende == 0.0 || s.legende == BANDE_GENEREE));
        for s in c {
            for f in familles() {
                let jumeau = s.legende == f.legende
                    && ((s.gauche == f.gauche && s.droite == f.droite)
                        || (s.gauche == f.droite && s.droite == f.gauche));
                assert!(!jumeau, "{} redéclare {}", s.nom, f.nom);
            }
        }
        let noms: std::collections::HashSet<&str> = c.iter().map(|s| s.nom).collect();
        assert_eq!(noms.len(), c.len(), "deux candidats partagent un nom");
        assert_eq!(c[0].nom, "g_v_p_b8", "l'ordre d'énumération a bougé");
    }

    /// The name is the whole declaration: every enumerated candidate parses
    /// back to its own parameters, and a verso name mirrors the pages.
    #[test]
    fn le_nom_encode_les_parametres() {
        for s in combinaisons() {
            let p = parse_genere(s.nom).expect(s.nom);
            assert_eq!(
                (p.capacite, p.gauche, p.droite, p.ordre),
                (s.capacite, s.gauche, s.droite, s.ordre)
            );
            assert_eq!(p.legende, s.legende);
        }
        let v = parse_genere("g_v_2x1q_verso").unwrap();
        assert_eq!(
            v.gauche,
            Page::Grille {
                cols: 2,
                rangs: 1,
                ratio: Some(CELL_PORTRAIT)
            }
        );
        assert_eq!(v.droite, Page::Vide);
        assert!(parse_genere("g_v_v").is_none(), "capacité zéro");
        assert!(
            parse_genere("g_1x1q_1x1q_verso").is_none(),
            "un symétrique n'a pas de verso"
        );
        assert!(parse_genere("solo").is_none());
        assert!(parse_genere("g_v_9z9x").is_none());
    }

    /// With nothing retained, the offered list is the locked catalogue and
    /// nothing else; `spec` still resolves any generated name through the
    /// parser, so a hand-carried album.json renders exactly.
    #[test]
    fn offerts_et_le_repli_du_parseur() {
        assert!(offerts().len() > catalogue().len());
        let s = spec("g_v_2x1q_b8").expect("le repli parse un nom généré");
        assert_eq!(s.capacite, 2);
        assert_eq!(s.legende, 8.0);
        let g = geom();
        let r = slots(s, 2, &g);
        assert_eq!(r.len(), 2);
        assert!(
            spec("g_v_2x1q_b8").unwrap().nom == s.nom,
            "le cache rend le même Spec"
        );
        assert!(spec("gabarit_inconnu").is_none());
    }

    /// The exact list the engine always had, in the same order: the front
    /// consumed it, the composer walks it, nothing may shift.
    #[test]
    fn le_catalogue_est_celui_du_match_d_avant() {
        let noms: Vec<&str> = catalogue().iter().map(|s| s.nom).collect();
        assert_eq!(
            noms,
            vec![
                "full1",
                "full1_verso",
                "solo",
                "solo_verso",
                "solo_paysage",
                "solo_paysage_verso",
                "solo_pano",
                "solo_pano_verso",
                "solo_etroit",
                "solo_etroit_verso",
                "solo_carre",
                "solo_carre_verso",
                "duo",
                "duo_portrait",
                "duo_paysage",
                "duo_etroit",
                "duo_pano",
                "trio",
                "trio_verso",
                "trio_portrait",
                "trio_portrait_verso",
                "quad",
                "quad_portrait",
                "quad_etroit",
                "quad_pano",
                "six",
                "six_verso",
                "octo",
                "vide",
                "texte",
                "colophon",
                "garde",
            ],
        );
    }
}
