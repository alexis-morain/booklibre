//! What one spread holds, as objects.
//!
//! A spread used to be walked five separate times: the emitter drew it, the
//! print pass sized its JPEGs from it, the linter counted defects on it, and
//! the preflight measured its caption against the trim — each rebuilding the
//! same rectangles and each knowing, separately, that `garde`, `texte` and
//! `colophon` are special. A scene is that walk done once.
//!
//! **A scene is derived, never stored.** `album.json` carries a template and
//! its slots; everything a template generates is reconstructible from them, so
//! writing it down would create a second source of truth for a rectangle the
//! template already owns. Nothing here reaches the file, and nothing here
//! needs a migration. The first thing ever stored will be the free objects of
//! wave 6, precisely because no template can produce them.
//!
//! **The order is the depth.** Objects come out back to front, in the exact
//! order [`crate::pdf::PdfWriter::add_spread`] emits them: that is what lets a
//! port of the emitter prove it displaced nothing.
//!
//! **The reading order is not the depth**, and it is not a heuristic either.
//! [`crate::gabarit::Ordre`] already declares it — `ParPage` reads one page
//! then the other, `ParRangee` reads row by row across the spread — so the
//! slot order *is* the reading order, verified across all 387 templates the
//! dump offers. The accessibility layer of 2.4 gets its tab order from here
//! rather than inventing one over a canvas that has none.
//!
//! **A role is a code, never a sentence.** Strings born in the engine stay in
//! the language they were born in; an interface that has to say "photo 3 of 4"
//! in two languages needs the 3, the 4 and the role, not the sentence.

use crate::contour::Contour;
use crate::gabarit;
use crate::model::{CorpsLegendes, Spread};
use crate::pdf::{self, Point, Rect, SpreadGeometry};
use serde::Serialize;

/// Everything visible on one spread, back to front. The index is the depth:
/// object `n` prints over object `n - 1`, exactly as the content stream lays
/// them down.
#[derive(Debug, Clone, Serialize)]
pub struct Scene {
    pub objects: Vec<Object>,
    /// Le fond de la page de gauche, `#rrggbb` en minuscules, **lu** : une
    /// valeur hors grammaire n'y est pas (« pas de fond »), comme à l'export.
    /// Absent sans fond, donc une fixture d'avant F-s1 reste celle d'avant.
    /// Un fond n'est pas un objet : il n'a ni rang de lecture ni rectangle,
    /// il est ce sous quoi tout le reste se pose.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fond_gauche: Option<String>,
    /// Le fond de la page de droite, mêmes règles.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fond_droite: Option<String>,
    /// Le pointillé d'une frise ([`gabarit::fil`]), point par point. Comme un
    /// fond, ce n'est pas un objet : ni rang de lecture ni rectangle, et tout
    /// le reste se pose dessus, photos comprises. Absent partout ailleurs.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub fil: Vec<Point>,
}

/// One visible element. It carries where it is, how it is turned, when it is
/// read, and what it is — and nothing else.
///
/// **An angle and an origin, never a matrix.** The day of the free objects
/// arrived (wave 6, decision of 04/09) and with it the oriented box the
/// earlier version of this comment refused. What it does not bring is a
/// general transform: everything that measures an object has to recover its
/// four corners, and a matrix would let a shear in through the same door.
/// Everything a template produces is upright, and [`corners`] returns its
/// rectangle untouched — bit for bit, which is the whole reason the reduction
/// is provable rather than merely plausible.
#[derive(Debug, Clone, Serialize)]
pub struct Object {
    /// Millimetres, origin bottom-left of the media box, like every rectangle
    /// the engine computes. For one of the three text *pages* this is the
    /// measured ink, not the placement proxy — see [`Scene::of`]. For a free
    /// object it is the box the reader drew, because that is the thing they
    /// placed and the thing every guard has to measure.
    pub rect: Rect,
    /// Degrees, counter-clockwise, around the centre of `rect`. Zero for
    /// everything a template produces.
    #[serde(default, skip_serializing_if = "est_nul")]
    pub angle: f64,
    /// Rank in the reading order, which is not the depth. Derived from the
    /// template's own slot order.
    pub reading: usize,
    pub role: Role,
}

fn est_nul(v: &f64) -> bool {
    *v == 0.0
}

impl Object {
    /// La boîte qui se mesure contre la coupe, le pli et la marge : `rect`, et
    /// pour une case carnet **le même rectangle grandi de son bord blanc**,
    /// parce que le blanc est de l'encre au regard de la guillotine. Sans bord,
    /// `rect` lui-même.
    pub fn boite(&self) -> Rect {
        match self.role {
            Role::Photo { bord_mm, .. } => boite_externe(&self.rect, bord_mm),
            _ => self.rect,
        }
    }

    /// Ce qui reste jusqu'à la coupe aux lignes d'un bloc libre qui déborde de
    /// sa boîte, angle compris. Infini pour tout autre objet, et pour un texte
    /// qui tient : sa boîte dit déjà tout. `mesure` est celle de sa face.
    pub fn debord_to_trim(&self, g: &SpreadGeometry, mesure: &dyn Fn(&str, f64) -> f64) -> f64 {
        let Role::FreeText {
            at,
            lines,
            overflow,
            trop_large,
            ..
        } = &self.role
        else {
            return f64::INFINITY;
        };
        if !overflow && !trop_large {
            return f64::INFINITY;
        }
        let pivot = centre(&self.rect);
        lines
            .iter()
            .filter(|l| !l.text.trim().is_empty())
            .map(|l| {
                let corps = l.size_pt / (72.0 / 25.4);
                let mut r = Rect {
                    x: at.x + l.dx_mm,
                    y: at.y - l.dy_mm - corps * 0.3,
                    w: mesure(&l.text, l.size_pt),
                    h: corps * 1.3,
                };
                let c = tourner(centre(&r), pivot, self.angle);
                r.x = c.x - r.w / 2.0;
                r.y = c.y - r.h / 2.0;
                distance_to_trim(&r, self.angle, g)
            })
            .fold(f64::INFINITY, f64::min)
    }

    /// The four corners of the object, rotation included: bottom-left,
    /// bottom-right, top-right, top-left before the angle is applied.
    pub fn corners(&self) -> [Point; 4] {
        corners(&self.rect, self.angle)
    }
}

/// The four corners of an oriented rectangle, counter-clockwise from the
/// bottom-left, in the engine's frame.
///
/// **The upright case returns the rectangle's own numbers**, and that is not
/// an optimisation: `(x + w/2) - w/2` is not `x` in binary floating point, so
/// routing an upright object through the rotation would move it by an ulp
/// and quietly change what every album has always measured against the cut.
pub fn corners(r: &Rect, angle_deg: f64) -> [Point; 4] {
    let coins = [
        (r.x, r.y),
        (r.x + r.w, r.y),
        (r.x + r.w, r.y + r.h),
        (r.x, r.y + r.h),
    ];
    if angle_deg == 0.0 {
        return coins.map(|(x, y)| Point { x, y });
    }
    let centre = Point {
        x: r.x + r.w / 2.0,
        y: r.y + r.h / 2.0,
    };
    coins.map(|(x, y)| tourner(Point { x, y }, centre, angle_deg))
}

/// Le rectangle d'une case carnet **avec son bord blanc** : la fenêtre de la
/// photo grandie de `bord_mm` de chaque côté. Sans bord, c'est la fenêtre
/// elle-même, rendue telle quelle : une case droite mesure ce qu'elle mesurait
/// avant que le bord existe.
pub fn boite_externe(r: &Rect, bord_mm: f64) -> Rect {
    if bord_mm == 0.0 {
        return *r;
    }
    Rect {
        x: r.x - bord_mm,
        y: r.y - bord_mm,
        w: r.w + 2.0 * bord_mm,
        h: r.h + 2.0 * bord_mm,
    }
}

/// La boîte droite qui enferme une case tournée, bord compris : ce qu'elle
/// prend sur la page. À l'angle zéro et sans bord, la fenêtre elle-même.
pub fn emprise(r: &Rect, angle_deg: f64, bord_mm: f64) -> Rect {
    let externe = boite_externe(r, bord_mm);
    if angle_deg == 0.0 {
        return externe;
    }
    let cs = corners(&externe, angle_deg);
    let (mut x0, mut y0) = (f64::INFINITY, f64::INFINITY);
    let (mut x1, mut y1) = (f64::NEG_INFINITY, f64::NEG_INFINITY);
    for p in cs {
        x0 = x0.min(p.x);
        y0 = y0.min(p.y);
        x1 = x1.max(p.x);
        y1 = y1.max(p.y);
    }
    Rect {
        x: x0,
        y: y0,
        w: x1 - x0,
        h: y1 - y0,
    }
}

/// One point turned around another, counter-clockwise, in the engine's frame.
///
/// The one place the rotation is written down. The emitter turns a baseline
/// with it, [`corners`] turns the four corners with it, and `scene.ts` mirrors
/// it once with the sign the screen's downward y demands — so a preview that
/// turned the other way would be a bug in one line, not in four files.
pub fn tourner(p: Point, centre: Point, angle_deg: f64) -> Point {
    let (sin, cos) = angle_deg.to_radians().sin_cos();
    let (dx, dy) = (p.x - centre.x, p.y - centre.y);
    Point {
        x: centre.x + dx * cos - dy * sin,
        y: centre.y + dx * sin + dy * cos,
    }
}

/// The centre a free object turns around: the middle of its box.
pub fn centre(r: &Rect) -> Point {
    Point {
        x: r.x + r.w / 2.0,
        y: r.y + r.h / 2.0,
    }
}

/// Ce que le pli et la coupe tiennent pour un arrondi, en millimètres. Un objet
/// buté au bord exact, tourné ou porté dans un autre format, retombe à 1e-14 mm
/// près : aucun massicot ne le voit, et le prévol bloquait l'export pour ça.
pub const ARRONDI_MM: f64 = 1e-6;

/// Whether an oriented rectangle runs across the fold, beyond [`ARRONDI_MM`].
///
/// The fold is the middle of the media box. No image has ever crossed it —
/// the doctrine is older than this module — and a free object does not
/// either. The editor stops a gesture with this; the linter will count what
/// an album repaired by hand slipped past (wave 6.4).
pub fn traverse_le_pli(r: &Rect, angle_deg: f64, g: &SpreadGeometry) -> bool {
    let pli = g.media_w / 2.0;
    let xs = corners(r, angle_deg).map(|p| p.x);
    let min = xs.iter().copied().fold(f64::INFINITY, f64::min);
    let max = xs.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    min < pli - ARRONDI_MM && max > pli + ARRONDI_MM
}

/// Whether an oriented rectangle leaves the safe zone.
///
/// **The margin is soft**, where the fold is hard: an object deliberately
/// laid to the bleed is a choice, so the editor warns and the linter counts,
/// and neither refuses. What is measured is the box the reader drew, corners
/// included, against the band the engine already keeps free for a chapter
/// caption — [`crate::pdf::CAPTION_SAFE`] of the margin, inside the cut.
///
/// The screen's `scene.ts::horsMarge` is this function, and was written
/// before it: the threshold used to live on the TypeScript side alone, which
/// is one language too few for a rule the linter now reads too.
pub fn hors_marge(r: &Rect, angle_deg: f64, g: &SpreadGeometry) -> bool {
    distance_to_trim(r, angle_deg, g) < pdf::CAPTION_SAFE * g.margin
}

/// De quel côté du pli un objet se tient. Pris au *début* d'un geste et gardé
/// jusqu'à sa fin, pour qu'un glissement ne fasse jamais sauter un objet d'une
/// page à l'autre. Port de `scene.ts::Cote` (`-1` gauche, `1` droite).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cote {
    Gauche,
    Droite,
}

/// Le côté où se tient le centre d'une boîte. Port de `scene.ts::coteDe` : le
/// centre exactement sur le pli est à droite.
pub fn cote_de(r: &Rect, g: &SpreadGeometry) -> Cote {
    if r.x + r.w / 2.0 < g.media_w / 2.0 {
        Cote::Gauche
    } else {
        Cote::Droite
    }
}

/// Ramener une boîte du bon côté du pli, en la translatant. Port de
/// `scene.ts::retenirAuPli`.
///
/// **Le pli est dur** : aucune image ne l'a jamais traversé, et un objet libre
/// ne commence pas. La butée est une translation et pas un refus, pour que le
/// geste suive la main au lieu de se figer. Elle travaille sur les coins, donc
/// sur l'objet tourné : une boîte qui dégagerait le pli droite peut le franchir
/// d'un coin une fois tournée. Rien à déplacer, la boîte est rendue telle quelle.
pub fn retenir_au_pli(r: &Rect, angle_deg: f64, g: &SpreadGeometry, cote: Cote) -> Rect {
    let xs = corners(r, angle_deg).map(|p| p.x);
    let min = xs.iter().copied().fold(f64::INFINITY, f64::min);
    let max = xs.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let pli = g.media_w / 2.0;
    let dx = match cote {
        Cote::Gauche => 0f64.min(pli - max),
        Cote::Droite => 0f64.max(pli - min),
    };
    if dx == 0.0 {
        *r
    } else {
        Rect { x: r.x + dx, ..*r }
    }
}

/// Une boîte du repère de l'écran (origine en haut) vers celui du moteur, ou
/// l'inverse : le retournement est son propre inverse **en mathématiques**, pas
/// en flottant, donc le TypeScript qui passe deux fois par l'écran n'écrit pas
/// toujours le nombre du moteur. Port de `scene.ts::retournerBoite`.
pub fn retourner_boite(r: &Rect, g: &SpreadGeometry) -> Rect {
    Rect {
        y: g.media_h - (r.y + r.h),
        ..*r
    }
}

/// La boîte et l'angle qu'un geste de redimensionnement est en train de rendre.
#[derive(Debug, Clone, Copy)]
pub struct Pose {
    pub rect: Rect,
    pub angle: f64,
}

/// Plus petit que ça, une boîte ne se prend plus à la souris : la butée du
/// redimensionnement, sur le grand côté d'un objet à rapport imposé.
pub const COTE_MIN_MM: f64 = 4.0;

/// Redimensionner par un coin, dans le repère propre de la boîte. Port de
/// `ObjetLibreCalque.tsx::tailler`, **qui travaille dans le repère de l'écran**
/// (origine en haut à gauche) : `coin` compte `0` en haut à gauche, `1` en haut
/// à droite, `2` en bas à droite, `3` en bas à gauche, comme les poignées, et
/// `dy` est positif vers le bas. Un appelant en repère moteur convertit la boîte
/// avec [`retourner_boite`] à l'aller et au retour, et nie l'angle de la même
/// façon que l'écran (`angle_ecran`).
///
/// Le coin opposé reste fixe. Avec `rapport`, la boîte **couvre** ce que la main
/// demande dans les deux axes et garde sa forme ; sans, chaque côté suit sa
/// propre demande. Les deux butent à [`COTE_MIN_MM`]. `None` si `coin` n'est pas
/// un des quatre.
pub fn tailler(pose: &Pose, coin: usize, dx: f64, dy: f64, rapport: Option<f64>) -> Option<Pose> {
    const FIXE: [usize; 4] = [2, 3, 0, 1];
    let fixe_idx = *FIXE.get(coin)?;
    let Pose { rect, angle } = *pose;
    let c = centre(&rect);
    let sommets = [
        Point {
            x: rect.x,
            y: rect.y,
        },
        Point {
            x: rect.x + rect.w,
            y: rect.y,
        },
        Point {
            x: rect.x + rect.w,
            y: rect.y + rect.h,
        },
        Point {
            x: rect.x,
            y: rect.y + rect.h,
        },
    ];
    // Le repère de l'écran retourne le signe de la rotation : `scene.ts::tourner`
    // est `tourner(.., -angle)` ici.
    let ecran = |p: Point, autour: Point, a: f64| {
        if a == 0.0 {
            p
        } else {
            tourner(p, autour, -a)
        }
    };
    let fixe = ecran(sommets[fixe_idx], c, angle);
    let monde = ecran(sommets[coin], c, angle);
    let p = Point {
        x: monde.x + dx,
        y: monde.y + dy,
    };
    let origine = Point { x: 0.0, y: 0.0 };
    let v = Point {
        x: p.x - fixe.x,
        y: p.y - fixe.y,
    };
    let local = ecran(v, origine, -angle);
    let (w, h) = match rapport {
        None => (
            local.x.abs().max(COTE_MIN_MM),
            local.y.abs().max(COTE_MIN_MM),
        ),
        Some(r) => {
            let l = local
                .x
                .abs()
                .max(local.y.abs() * r)
                .max(COTE_MIN_MM)
                .max(COTE_MIN_MM * r);
            (l, l / r)
        }
    };
    // `Math.sign(x) || 1` : zéro, et donc -0, compte pour un.
    let signe = |v: f64| if v < 0.0 { -1.0 } else { 1.0 };
    let demi = Point {
        x: signe(local.x) * (w / 2.0),
        y: signe(local.y) * (h / 2.0),
    };
    let vers_centre = ecran(demi, origine, angle);
    let nc = Point {
        x: fixe.x + vers_centre.x,
        y: fixe.y + vers_centre.y,
    };
    Some(Pose {
        rect: Rect {
            x: nc.x - w / 2.0,
            y: nc.y - h / 2.0,
            w,
            h,
        },
        angle,
    })
}

/// De combien une case carnet sort de **la boîte de contenu de sa page**, en
/// millimètres, et zéro quand elle y tient entière. Ce qui se mesure est la
/// boîte tournée **bord compris** (`Object::boite`), contre `page_box` de la
/// page où tombe son centre : ni fond perdu, ni pli, ni marge, parce qu'une
/// case carnet ne se rogne jamais et n'a donc aucune échappatoire à la coupe.
pub fn debord_de_page(o: &Object, g: &SpreadGeometry) -> f64 {
    let c = centre(&o.rect);
    let page = pdf::page_box(c.x > g.media_w / 2.0, g);
    corners(&o.boite(), o.angle)
        .iter()
        .map(|p| {
            (page.x - p.x)
                .max(p.x - (page.x + page.w))
                .max(page.y - p.y)
                .max(p.y - (page.y + page.h))
        })
        .fold(0.0, f64::max)
}

/// Whether two oriented rectangles overlap, corners included.
///
/// One implementation for one doctrine, beside [`hors_marge`] and
/// [`traverse_le_pli`]: the linter asks it whether an ornament sits on a
/// photograph, and it is the only place that knows the answer.
///
/// **A separating-axis test on the four normals of the two rectangles.** A
/// rectangle is convex, so a single axis on which the two projections come
/// apart proves they do not touch; four axes are enough for two of them.
/// The axes are **normalised**, and that is what makes the upright case
/// exact: at the angle zero the axes are `(1, 0)` and `(0, 1)` to the bit,
/// the projection of a corner is its own coordinate, and the verdict is the
/// one a plain overlap of two rectangles would give.
///
/// **A tangency does not overlap**: two edges that meet leave no square
/// millimetre of ink one over the other, and an ornament laid against a cell
/// is a placement, not a defect.
pub fn recouvre(a: &Rect, angle_a: f64, b: &Rect, angle_b: f64) -> bool {
    let ca = corners(a, angle_a);
    let cb = corners(b, angle_b);
    for axe in normales(&ca).into_iter().chain(normales(&cb)) {
        let Some(axe) = axe else { continue };
        let (amin, amax) = projeter(&ca, axe);
        let (bmin, bmax) = projeter(&cb, axe);
        if amax <= bmin || bmax <= amin {
            return false;
        }
    }
    true
}

/// The two unit axes of an oriented rectangle, or `None` for a side of zero
/// length — a degenerate box has no axis to project on, and dividing by its
/// length would answer every question with a NaN.
fn normales(c: &[Point; 4]) -> [Option<Point>; 2] {
    [(c[0], c[1]), (c[0], c[3])].map(|(o, p)| {
        let (dx, dy) = (p.x - o.x, p.y - o.y);
        let len = dx.hypot(dy);
        (len > 0.0).then(|| Point {
            x: dx / len,
            y: dy / len,
        })
    })
}

/// The span the four corners cover on one axis.
fn projeter(c: &[Point; 4], axe: Point) -> (f64, f64) {
    let mut min = f64::INFINITY;
    let mut max = f64::NEG_INFINITY;
    for p in c {
        let d = p.x * axe.x + p.y * axe.y;
        min = min.min(d);
        max = max.max(d);
    }
    (min, max)
}

/// What an object is, with what the interface needs to name it.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "role", rename_all = "snake_case")]
pub enum Role {
    /// A photograph in its cell, framed by its focal point and manual zoom.
    Photo {
        cell: usize,
        src: String,
        focal: [f64; 2],
        zoom: f64,
        /// Le bord blanc d'une case carnet (C-s1), en millimètres, tout autour
        /// de la fenêtre. Absent d'une case droite : la scène d'avant reste
        /// celle d'avant, fixture comprise.
        #[serde(default, skip_serializing_if = "est_nul")]
        bord_mm: f64,
        /// Le bas de la photo s'assombrit sous un texte ([`Slot::voile`]).
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        voile: bool,
        /// Où l'encre de la photo s'arrête ([`crate::contour`]), son bord blanc
        /// le suivant. Absent : la fenêtre entière.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        contour: Option<Contour>,
    },
    /// Un aplat uni ([`crate::model::Contenu::Forme`]), indexé dans
    /// `spread.objets` comme un ornement et peint **avant les photos**. Sa
    /// couleur vit sur l'objet.
    Forme {
        index: usize,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        contour: Option<Contour>,
    },
    /// The caption printed under one photo. `at` is the baseline: a set line
    /// is placed by where it sits, not by the box its ink happens to cover,
    /// and neither derives from the other without re-encoding the convention.
    /// `size_pt` is the nominal size unless the line had to shrink to stay
    /// clear of the fold ([`pdf::caption_pose`]).
    PhotoCaption {
        cell: usize,
        text: String,
        at: Point,
        size_pt: f64,
    },
    /// The chapter caption of the spread, at its baseline.
    ChapterCaption {
        text: String,
        at: Point,
        size_pt: f64,
    },
    /// A block of set text: the half-title, a text page, the colophon. The
    /// three used to be three special cases in every renderer; here they are
    /// one role whose lines are already laid out, each `dy_mm` below `at`.
    Text { at: Point, lines: Vec<Line> },
    /// A block of text the reader placed and may have turned. Not the same
    /// role as [`Role::Text`], and deliberately: those three are pages the
    /// engine composes, this one is an object the reader owns, indexed into
    /// `spread.objets` the way a photograph is indexed into `spread.slots`.
    ///
    /// `at` is the first baseline **in the object's own upright frame**. The
    /// renderer turns the whole box around its centre and then draws upright
    /// inside it: one transform per object, and no line that has to know
    /// about the angle.
    FreeText {
        index: usize,
        at: Point,
        lines: Vec<Line>,
        align: crate::model::Alignement,
        /// The set text is taller than the box it was drawn in. Signalled,
        /// never cut: what does not fit runs past the bottom and says so.
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        overflow: bool,
        /// One word is wider than the box. It prints past the edge rather
        /// than being broken, because breaking a word is a decision about
        /// someone's language and this engine does not take it.
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        trop_large: bool,
    },
    /// A typographic ornament the reader placed, indexed into `spread.objets`
    /// exactly like [`Role::FreeText`].
    ///
    /// **The scene does not know the paths.** It names the ornament and stops
    /// there: the drawing is a matter for each renderer — the PDF emits the
    /// operators, the screen lays the pack's own path down. The Rust/TypeScript
    /// parity therefore bears on the box, the angle and the identity, not on
    /// thousands of coordinates the two sides would each recompute.
    Ornement {
        index: usize,
        pack: String,
        id: String,
    },
    /// A sticker the reader placed, indexed into `spread.objets` like an
    /// ornament and for the same reason: **the scene does not know the paths**,
    /// the parity bears on the box, the angle and the identity. No colour
    /// either — a sticker's colours are the drawing's own, never the object's.
    Sticker {
        index: usize,
        pack: String,
        id: String,
    },
    /// Une carte, indexée dans `spread.objets` comme un ornement et pour la
    /// même raison : **la scène ne connaît pas les chemins**. Elle nomme la
    /// source (la plage d'étapes `debut..fin` d'un voyage, aplatie comme dans
    /// `album.json`, ou `source: "photos"`) et s'arrête là ; le dessin se
    /// recalcule de chaque côté depuis la source, les réglages de l'objet et
    /// l'actif, et la parité Rust/TypeScript porte sur la boîte, l'angle et
    /// l'identité.
    Carte {
        index: usize,
        #[serde(flatten)]
        source: crate::model::SourceCarte,
        /// Ce qui retrouve le dessin que le moteur a calculé pour cet objet
        /// (`carte.ts::carteDe`), jamais lu par la parité : absent quand rien
        /// n'est réglé.
        #[serde(skip_serializing_if = "crate::carte::ReglagesCarte::est_defaut")]
        reglages: crate::carte::ReglagesCarte,
    },
}

impl Role {
    /// The index into `spread.objets`, whatever fills the object.
    ///
    /// **One accessor rather than one match per caller.** The linter and the
    /// preflight both mean "any object the reader placed", and the day a third
    /// content arrives, a caller that matched on `FreeText` alone would go on
    /// compiling while it quietly stopped measuring.
    pub fn index_libre(&self) -> Option<usize> {
        match self {
            Role::FreeText { index, .. }
            | Role::Ornement { index, .. }
            | Role::Sticker { index, .. }
            | Role::Forme { index, .. }
            | Role::Carte { index, .. } => Some(*index),
            _ => None,
        }
    }
}

/// Cut a text into the lines it sets as, inside a box `largeur` wide.
///
/// A typed newline is a hard break and an empty paragraph keeps its turn —
/// same convention as a text page. Inside a paragraph the break is greedy and
/// at word boundaries, measured in the face the album is set in, which is why
/// the measure arrives as an argument here exactly as it does everywhere else
/// in this module.
///
/// **A word wider than the box is put on its line whole.** Hyphenating is a
/// decision about a language; the caller is told instead.
pub fn replier(
    texte: &str,
    largeur: f64,
    taille_pt: f64,
    mesure: &dyn Fn(&str, f64) -> f64,
) -> (Vec<String>, bool) {
    let mut lignes: Vec<String> = Vec::new();
    let mut trop_large = false;
    for para in texte.split('\n') {
        let mots: Vec<&str> = para.split(' ').filter(|m| !m.is_empty()).collect();
        if mots.is_empty() {
            // The blank line of a stored text is spacing, and here it has to
            // become a real line to take its turn: a wrapped block counts its
            // leading off the lines it produced, not off the ones that were
            // typed, so dropping the blank would close the gap the reader
            // left. That is the one place this parts from a text page.
            lignes.push(String::new());
            continue;
        }
        let mut courante = String::new();
        for mot in mots {
            if courante.is_empty() {
                courante = mot.to_string();
                continue;
            }
            let candidat = format!("{courante} {mot}");
            if mesure(&candidat, taille_pt) <= largeur {
                courante = candidat;
            } else {
                trop_large |= mesure(&courante, taille_pt) > largeur;
                lignes.push(std::mem::take(&mut courante));
                courante = mot.to_string();
            }
        }
        trop_large |= mesure(&courante, taille_pt) > largeur;
        lignes.push(courante);
    }
    (lignes, trop_large)
}

/// One line of a text block, already placed: `dy_mm` grows downward from the
/// block's first baseline, the way [`crate::garde::Ligne`] already does, and
/// `dx_mm` runs rightward from its left edge.
///
/// `dx_mm` exists for the alignment of a free block, and it is computed here
/// rather than in each renderer for the reason everything in this module is
/// computed here: a line the canvas centred and the PDF did not would be a
/// preview that lies. It is zero for the three text pages, which have never
/// been anything but left-aligned.
#[derive(Debug, Clone, Serialize)]
pub struct Line {
    pub text: String,
    pub size_pt: f64,
    pub dy_mm: f64,
    #[serde(default, skip_serializing_if = "est_nul")]
    pub dx_mm: f64,
}

/// Ink of one set line: the measured width, and the vertical box the engine
/// has always used around a baseline.
/// Ce qui s'imprime sous une case : la légende tapée, puis la mention que la
/// machine y pose (1.2-b), séparées comme « Dater » les sépare. Écrit une
/// fois ici et une fois dans `scene.ts::legendeImprimee`, jamais ailleurs.
///
/// Deux règles. Une légende qui se termine déjà par la mention (une date
/// posée par « Dater ») ne la répète pas. Et la mention ne s'imprime que là
/// où la ligne de base reste au-dessus de la bande sûre basse,
/// `bleed + marge × CAPTION_SAFE`, celle des légendes de chapitre : sous une
/// photo à fond perdu en bas, elle tomberait hors de la page. Une légende
/// tapée garde sa place d'avant, que l'éditeur signale déjà. Une photo posée à
/// la main porte les deux au-dessus d'elle ([`legende_au_dessus`]).
pub fn legende_imprimee(
    slot: &crate::model::Slot,
    rect: &Rect,
    g: &SpreadGeometry,
) -> Option<String> {
    let caption = slot.caption.as_deref().unwrap_or("");
    let a_la_place = tient_dessous(rect, g) || legende_au_dessus(slot, rect, g);
    let mention = slot
        .mention
        .as_deref()
        .filter(|m| !m.is_empty() && a_la_place)
        .filter(|m| caption != *m && !caption.ends_with(&format!("{POINT_MEDIAN}{m}")));
    match (caption.is_empty(), mention) {
        (true, None) => None,
        (true, Some(m)) => Some(m.to_string()),
        (false, None) => Some(caption.to_string()),
        (false, Some(m)) => Some(format!("{caption}{POINT_MEDIAN}{m}")),
    }
}

/// La ligne de base sous la photo reste-t-elle au-dessus de la bande sûre ?
fn tient_dessous(rect: &Rect, g: &SpreadGeometry) -> bool {
    rect.y - pdf::PHOTO_CAPTION_DROP_MM >= g.bleed + g.margin * pdf::CAPTION_SAFE - 1e-9
}

/// Une photo descendue à la main contre le bas de sa page porte sa légende
/// au-dessus d'elle, quand la place y est. Les autres n'y ont pas droit : les
/// albums d'avant s'impriment comme avant. Port : `scene.ts::legendeAuDessus`.
fn legende_au_dessus(slot: &crate::model::Slot, rect: &Rect, g: &SpreadGeometry) -> bool {
    let haut = rect.y + rect.h + montee_mm(g.legendes) + corps_mm(g.legendes) * 1.05;
    slot.cadre.is_some()
        && !tient_dessous(rect, g)
        && haut <= g.media_h - g.bleed - g.margin * pdf::CAPTION_SAFE + 1e-9
}

fn corps_mm(taille: CorpsLegendes) -> f64 {
    taille.photo_pt() / (72.0 / 25.4)
}

/// La ligne de base au-dessus de la photo : le même blanc entre la photo et la
/// boîte d'encre ([`ink_box`]) que dessous.
fn montee_mm(taille: CorpsLegendes) -> f64 {
    taille.descente_mm() - corps_mm(taille) * 0.75
}

/// Ce qui sépare une légende de sa date, ici comme dans `edits.ts`.
const POINT_MEDIAN: &str = " · ";

fn ink_box(
    x: f64,
    baseline: f64,
    text: &str,
    size_pt: f64,
    mesure: &dyn Fn(&str, f64) -> f64,
) -> Rect {
    let size_mm = size_pt / (72.0 / 25.4);
    Rect {
        x,
        y: baseline - size_mm * 0.3,
        w: mesure(text, size_pt),
        h: size_mm * 1.35,
    }
}

/// The union of two boxes.
fn union(a: Rect, b: Rect) -> Rect {
    let x = a.x.min(b.x);
    let y = a.y.min(b.y);
    Rect {
        x,
        y,
        w: (a.x + a.w).max(b.x + b.w) - x,
        h: (a.y + a.h).max(b.y + b.h) - y,
    }
}

/// Ce qu'une légende agrandie garde libre, encre comprise, au-dessus de la
/// coupe. Une cote à nous : la normale tombe à 7,6 mm sur une page de 210.
const LEGENDE_COUPE_MM: f64 = 4.0;

/// La plus grande taille de légende, à partir de celle du livre, qui ne touche
/// rien de plus que la normale et reste loin de la coupe. La normale se pose
/// toujours : c'est la règle d'avant, que l'éditeur et le prévol jugent.
///
/// `obstacles` : les photos, les textes déjà posés, et à leur corps normal ceux
/// qui viennent après, à qui la place est ainsi gardée.
fn la_plus_grande(
    g: &SpreadGeometry,
    obstacles: &[Rect],
    poser: impl Fn(CorpsLegendes) -> (Point, f64, Rect),
) -> (Point, f64, Rect) {
    let normale = poser(CorpsLegendes::NORMAL);
    if g.legendes.est_normal() {
        return normale;
    }
    g.legendes
        .paliers()
        .map(poser)
        .find(|(_, _, r)| {
            r.y >= g.bleed + LEGENDE_COUPE_MM
                && obstacles
                    .iter()
                    .all(|o| !pdf::overlaps(o, r) || pdf::overlaps(o, &normale.2))
        })
        .unwrap_or(normale)
}

impl Scene {
    /// The scene of one spread.
    ///
    /// The emission order is the emitter's: photographs, then their captions,
    /// then the text block, then the chapter caption. A caller that needs the
    /// rectangles of a template it has not chosen yet — the composer trying a
    /// candidate, the geometry dump describing the catalogue — wants
    /// [`crate::pdf::slots_for`] instead; that question is about a template,
    /// this one is about a spread.
    ///
    /// A template the catalogue does not know still renders: `slots_for`
    /// falls back to one margined box, and so does this.
    pub fn of(spread: &Spread, g: &SpreadGeometry) -> Self {
        Self::of_avec(spread, g, &crate::font::text_width_mm, &sans_face_d_objet)
    }

    /// The same scene under a caller-supplied measure, which is how the
    /// album's own face reaches the one place a set line is laid out.
    ///
    /// The sibling exists for the reason [`crate::garde::mise_en_page_avec`]
    /// exists, and the TypeScript port has taken its measure as an argument
    /// since it was written: what a line is worth depends on the face, and
    /// the face is a property of the album, not of this module. Everything
    /// that reasons about a spread without rendering it — the linter, the
    /// preflight, the geometry dump — keeps [`Scene::of`] and the face this
    /// crate ships.
    ///
    /// `face_objet` pose la même question pour un bloc qui porte sa propre
    /// face : `Some` est la face où il se replie, `None` le renvoie à
    /// `mesure`. Une recherche et pas une seconde mesure, parce que
    /// l'émetteur tient déjà la face qui dessinera le bloc, et que la scène
    /// doit couper les lignes dans celle-là exactement.
    pub fn of_avec<'f>(
        spread: &Spread,
        g: &SpreadGeometry,
        mesure: &dyn Fn(&str, f64) -> f64,
        face_objet: &dyn Fn(&crate::model::Objet) -> Option<&'f crate::font::Embarquee>,
    ) -> Self {
        Self::of_avec_legendes(spread, g, mesure, face_objet, None, None)
    }

    /// [`Scene::of_avec`] plus la face des légendes : celle de la planche se
    /// dessine dans [`crate::model::Album::police_planche`], celles des photos
    /// dans `album.police_legendes`, donc leur encre se mesure dans ces faces.
    /// `None` : la face du livre, et la scène est celle d'avant.
    ///
    /// La taille vient de `g.legendes`. **Une légende agrandie n'a pas plus de
    /// droits que la normale** : si elle touchait une photo ou un texte que la
    /// normale ne touche pas, ou passait la bande sûre, elle prend le palier du
    /// dessous. Le prévol dit celles qui ont rapetissé (`legende_reduite`).
    pub fn of_avec_legendes<'f>(
        spread: &Spread,
        g: &SpreadGeometry,
        mesure: &dyn Fn(&str, f64) -> f64,
        face_objet: &dyn Fn(&crate::model::Objet) -> Option<&'f crate::font::Embarquee>,
        mesure_planche: Option<&dyn Fn(&str, f64) -> f64>,
        mesure_legendes: Option<&dyn Fn(&str, f64) -> f64>,
    ) -> Self {
        let cases = pdf::cases_de(spread, g);
        // Ce que chaque case prend sur la page, bord et angle compris. Pour une
        // case droite et sans bord, c'est sa fenêtre, au bit.
        let emprises: Vec<Rect> = cases.iter().map(gabarit::Case::emprise).collect();

        // Les mêmes textes au corps normal, pour qu'une légende agrandie laisse
        // leur place à ceux qui se posent après elle.
        let normales: Vec<Object> = if g.legendes.est_normal() {
            Vec::new()
        } else {
            let g = SpreadGeometry {
                legendes: CorpsLegendes::NORMAL,
                ..*g
            };
            Self::of_avec_legendes(
                spread,
                &g,
                mesure,
                face_objet,
                mesure_planche,
                mesure_legendes,
            )
            .objects
            .into_iter()
            .filter(|o| !matches!(o.role, Role::Forme { .. }))
            .collect()
        };
        let obstacles = |poses: &[Object]| -> Vec<Rect> {
            poses
                .iter()
                .chain(normales.iter().skip(poses.len() + 1))
                .filter(|o| !matches!(o.role, Role::Photo { .. }))
                .map(|o| o.rect)
                .chain(emprises.iter().copied())
                .collect()
        };

        let mut objects = Vec::with_capacity(spread.slots.len() + 2);

        let fenetres: Vec<Rect> = cases.iter().map(|c| c.rect).collect();
        for cell in crate::cadre::ordre_de_peinture(&spread.slots, &fenetres) {
            let (slot, case) = (&spread.slots[cell], &cases[cell]);
            objects.push(Object {
                angle: case.angle,
                rect: case.rect,
                reading: cell,
                role: Role::Photo {
                    cell,
                    src: slot.src.clone(),
                    focal: slot.focal,
                    zoom: slot.zoom,
                    bord_mm: case.bord_mm,
                    voile: slot.voile,
                    contour: slot.contour(),
                },
            });
        }
        // The reading rank of everything below continues past the photographs:
        // a caption is read after the picture it names, and what belongs to
        // the whole spread comes last.
        let mut reading = spread.slots.len();

        for (cell, (slot, rect)) in spread.slots.iter().zip(emprises.iter()).enumerate() {
            let Some(text) = legende_imprimee(slot, rect, g) else {
                continue;
            };
            let text = &text;
            let dessus = legende_au_dessus(slot, rect, g);
            let mesure = mesure_legendes.unwrap_or(mesure);
            let poser = |taille: CorpsLegendes| {
                let corps = taille.photo_pt();
                let large = mesure(text, corps);
                let (x, mut echelle) = pdf::caption_pose(rect.x, large, rect.x + rect.w, g);
                if !taille.est_normal() {
                    // Agrandie, elle ne va pas plus loin que la normale quand
                    // elle dépasse déjà sa photo : elle entrerait chez sa voisine.
                    let nue = mesure(text, CorpsLegendes::NORMAL.photo_pt());
                    let (_, e) = pdf::caption_pose(rect.x, nue, rect.x + rect.w, g);
                    let place = (rect.x + rect.w - x).max(nue * e);
                    echelle = echelle.min(place / large);
                }
                let size_pt = corps * echelle;
                let at = Point {
                    x,
                    y: if dessus {
                        rect.y + rect.h + montee_mm(taille)
                    } else {
                        rect.y - taille.descente_mm()
                    },
                };
                (at, size_pt, ink_box(at.x, at.y, text, size_pt, mesure))
            };
            let (at, size_pt, encre) = la_plus_grande(g, &obstacles(&objects), poser);
            objects.push(Object {
                angle: 0.0,
                rect: encre,

                reading,
                role: Role::PhotoCaption {
                    cell,
                    text: text.clone(),
                    at,
                    size_pt,
                },
            });
            reading += 1;
        }

        if let Some(text) = &spread.text {
            if let Some(block) = text_block(spread, text, g, mesure) {
                objects.push(Object { reading, ..block });
                reading += 1;
            }
        }

        if let Some(text) = spread.chapitre_en_legende() {
            let mesure = mesure_planche.unwrap_or(mesure);
            // La place libre se cherche contre les cases pleines : la légende de
            // planche ne saute pas quand une photo rétrécit dans la sienne.
            let pleines: Vec<Rect> = pdf::cases_for(&spread.template, spread.slots.len(), g)
                .iter()
                .map(gabarit::Case::emprise)
                .collect();
            let poser = |taille: CorpsLegendes| {
                let g = &SpreadGeometry {
                    legendes: taille,
                    ..*g
                };
                let at = pdf::caption_anchor(&spread.template, &pleines, g);
                let corps = taille.planche_pt();
                let (x, echelle) = pdf::caption_pose(at.x, mesure(text, corps), f64::INFINITY, g);
                let size_pt = corps * echelle;
                let mut at = Point { x, ..at };
                let mut rect = ink_box(at.x, at.y, text, size_pt, mesure);
                // Page de droite, son début recule vers la légende d'une photo posée
                // sur la même ligne : elle passe dessous si la place y est libre.
                let touche = |r: &Rect| {
                    objects
                        .iter()
                        .filter(|o| pdf::overlaps(&o.rect, r))
                        .map(|o| o.rect.y)
                        .reduce(f64::min)
                };
                if let Some(bas) = touche(&rect).filter(|_| at.x > g.media_w / 2.0) {
                    let descente = rect.y + rect.h - bas + 0.1;
                    let dessous = Rect {
                        y: rect.y - descente,
                        ..rect
                    };
                    if at.y - descente >= g.bleed + g.margin * pdf::CAPTION_SAFE
                        && touche(&dessous).is_none()
                    {
                        at.y -= descente;
                        rect = dessous;
                    }
                }
                (at, size_pt, rect)
            };
            let (at, size_pt, rect) = la_plus_grande(g, &obstacles(&objects), poser);
            objects.push(Object {
                angle: 0.0,
                rect,
                reading,
                role: Role::ChapterCaption {
                    text: text.to_string(),
                    at,
                    size_pt,
                },
            });
            reading += 1;
        }

        // The free objects come last, so they are on top (a flat shape excepted): the order is the
        // depth here as everywhere, and what the reader placed by hand covers
        // what the template produced. Their own order among themselves is the
        // order they sit in on the spread, which is the only depth they have.
        for (index, objet) in spread.objets.iter().enumerate() {
            let propre = face_objet(objet);
            let dans_sa_face = |s: &str, pt: f64| match propre {
                Some(face) => face.largeur_mm(s, pt),
                None => mesure(s, pt),
            };
            objects.push(objet_libre(index, objet, reading, &dans_sa_face));
            reading += 1;
        }
        // Les aplats passent sous les photos (tri stable : chacun garde son rang
        // parmi les siens). En dernier, exprès : aucune légende posée plus haut
        // n'a à les contourner.
        objects.sort_by_key(|o| !matches!(o.role, Role::Forme { .. }));

        // Lu sans journal : la scène se bâtit dix fois par planche, et c'est
        // `Spread::fond_rgb` qui signale, à l'ouverture et au rendu.
        let lu = |f: &Option<String>| {
            f.as_deref()
                .filter(|f| crate::couleur::parse(f).is_some())
                .map(str::to_lowercase)
        };
        Scene {
            objects,
            fond_gauche: lu(&spread.fond_gauche),
            fond_droite: lu(&spread.fond_droite),
            fil: gabarit::fil(spread, &cases),
        }
    }

    /// How far the closest edge of every object sits from the guillotine, in
    /// millimetres, and which object that is. Negative means the cut runs
    /// through it.
    ///
    /// One implementation of the doctrine instead of one per caller: the
    /// preflight measured this on its own for the caption alone, and the
    /// linter did not measure it at all.
    pub fn closest_to_trim(&self, g: &SpreadGeometry) -> Option<(usize, f64)> {
        self.objects
            .iter()
            .enumerate()
            .map(|(i, o)| (i, distance_to_trim(&o.boite(), o.angle, g)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
    }
}

/// Distance from an oriented rectangle to the trimmed edge, in millimetres.
/// What must survive the cut is measured from the cut, never from the media
/// edge. Negative means the cut runs through it.
///
/// **One function, angle included**, rather than one for upright boxes and
/// one for turned ones: this module exists because the same doctrine used to
/// have four implementations, and a second distance to the guillotine would
/// be the first step back. An upright object reduces to the four numbers this
/// function has always returned — not close, equal, because [`corners`] hands
/// back the rectangle's own coordinates and `min` is exact.
pub fn distance_to_trim(r: &Rect, angle_deg: f64, g: &SpreadGeometry) -> f64 {
    corners(r, angle_deg)
        .iter()
        .map(|p| {
            (p.x - g.bleed)
                .min(p.y - g.bleed)
                .min((g.media_w - g.bleed) - p.x)
                .min((g.media_h - g.bleed) - p.y)
        })
        .fold(f64::INFINITY, f64::min)
}

/// The one text block a spread may carry, whichever of the three pages it is.
fn text_block(
    spread: &Spread,
    text: &str,
    g: &SpreadGeometry,
    mesure: &dyn Fn(&str, f64) -> f64,
) -> Option<Object> {
    let (at, lines) = if spread.template == crate::garde::TEMPLATE {
        let at = crate::garde::anchor(g);
        let place = crate::garde::place(g);
        // The half-title shrinks its title until it fits, so the size it
        // prints at is a function of the face: laid out here, in the face
        // the document will actually be set in.
        let lines = crate::garde::mise_en_page_avec(text, place, mesure)
            .into_iter()
            .map(|l| Line {
                text: l.texte,
                size_pt: l.taille_pt,
                dy_mm: l.dy_mm,
                dx_mm: 0.0,
            })
            .collect::<Vec<_>>();
        (at, lines)
    } else {
        let colophon = spread.template == crate::colophon::TEMPLATE;
        let (size_pt, leading) = if colophon {
            (crate::colophon::SIZE_PT, crate::colophon::LEADING_MM)
        } else {
            (pdf::TEXT_SIZE_PT, pdf::TEXT_LEADING_MM)
        };
        // An empty line prints nothing and still takes its turn: the blank
        // line of a stored text is spacing, and the index is what spaces it.
        let mut lines = text
            .lines()
            .enumerate()
            .filter(|(_, l)| !l.is_empty())
            .map(|(i, l)| Line {
                text: l.to_string(),
                size_pt,
                dy_mm: i as f64 * leading,
                dx_mm: 0.0,
            })
            .collect::<Vec<_>>();
        let large = lines.iter().map(|l| mesure(&l.text, size_pt));
        let (at, echelle) = crate::colophon::pose(
            g,
            colophon,
            lines.last().map_or(0.0, |l| l.dy_mm),
            large.fold(0.0, f64::max),
        );
        for l in &mut lines {
            l.size_pt *= echelle;
            l.dy_mm *= echelle;
        }
        (at, lines)
    };

    let rect = lines
        .iter()
        .map(|l| ink_box(at.x, at.y - l.dy_mm, &l.text, l.size_pt, mesure))
        .reduce(union)?;
    Some(Object {
        rect,
        angle: 0.0,
        reading: 0,
        role: Role::Text { at, lines },
    })
}

/// Where a line sits inside the box it was wrapped to, given its alignment.
///
/// One function rather than a `match` copied into the assembler, the dump and
/// the port: a line the emitter centred and a renderer did not is exactly the
/// class of bug this module exists to make impossible.
pub fn decalage(alignement: crate::model::Alignement, boite: f64, ligne: f64) -> f64 {
    match alignement {
        crate::model::Alignement::Gauche => 0.0,
        crate::model::Alignement::Centre => (boite - ligne) / 2.0,
        crate::model::Alignement::Droite => boite - ligne,
    }
}

/// One free object, laid out inside the box the reader drew.
///
/// Everything here happens in the object's own upright frame; the angle rides
/// on the object and the renderer applies it once, around the box's centre.
/// The first baseline sits one type size below the top edge, so a line's caps
/// stand inside the box rather than on it.
fn objet_libre(
    index: usize,
    objet: &crate::model::Objet,
    reading: usize,
    mesure: &dyn Fn(&str, f64) -> f64,
) -> Object {
    let rect = Rect {
        x: objet.x,
        y: objet.y,
        w: objet.w,
        h: objet.h,
    };
    let (texte, taille_pt, alignement) = match &objet.contenu {
        crate::model::Contenu::Texte {
            texte,
            taille_pt,
            alignement,
            ..
        } => (texte, taille_pt, alignement),
        // An ornament is laid out by nothing: its box is its ink, because the
        // box keeps the drawing's own aspect ratio. Nothing to wrap, nothing
        // to measure, and no face to measure it in.
        crate::model::Contenu::Ornement { pack, id } => {
            return Object {
                rect,
                angle: objet.angle,
                reading,
                role: Role::Ornement {
                    index,
                    pack: pack.clone(),
                    id: id.clone(),
                },
            };
        }
        // Neither is a sticker: its box keeps the drawing's aspect ratio,
        // so the box is the ink.
        crate::model::Contenu::Sticker { pack, id } => {
            return Object {
                rect,
                angle: objet.angle,
                reading,
                role: Role::Sticker {
                    index,
                    pack: pack.clone(),
                    id: id.clone(),
                },
            };
        }
        // Un aplat est sa boîte.
        crate::model::Contenu::Forme { contour } => {
            return Object {
                rect,
                angle: objet.angle,
                reading,
                role: Role::Forme {
                    index,
                    contour: contour.as_deref().and_then(Contour::lire),
                },
            };
        }
        // A map is laid out by nothing either: its box keeps the drawing's
        // aspect ratio, so the box is the ink.
        crate::model::Contenu::Carte { source, reglages } => {
            return Object {
                rect,
                angle: objet.angle,
                reading,
                role: Role::Carte {
                    index,
                    source: source.clone(),
                    reglages: reglages.clone(),
                },
            };
        }
    };
    let taille_pt = *taille_pt;
    let interligne = objet.interligne();
    let taille_mm = taille_pt / (72.0 / 25.4);

    let (textes, trop_large) = replier(texte, objet.w, taille_pt, mesure);
    let lines: Vec<Line> = textes
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let dx_mm = decalage(*alignement, objet.w, mesure(t, taille_pt));
            Line {
                text: t.clone(),
                size_pt: taille_pt,
                dy_mm: i as f64 * interligne,
                dx_mm,
            }
        })
        .collect();

    // The block's set height: the drop to the last baseline, plus the line box
    // that baseline carries. Taller than the box means the text runs past the
    // bottom edge — which it is allowed to do, out loud.
    let hauteur = lines.last().map_or(0.0, |l| l.dy_mm) + taille_mm * 1.35;
    let overflow = hauteur > objet.h + 1e-9;

    let at = Point {
        x: objet.x,
        y: objet.y + objet.h - taille_mm,
    };
    Object {
        rect,
        angle: objet.angle,
        reading,
        role: Role::FreeText {
            index,
            at,
            lines,
            align: *alignement,
            overflow,
            trop_large,
        },
    }
}

/// La réponse d'un appelant qui ne connaît aucune face de bloc : tout bloc se
/// replie dans la face du livre. C'est ce que passent [`Scene::of`], les
/// compteurs simples du linter et les tests.
pub fn sans_face_d_objet(_: &crate::model::Objet) -> Option<&'static crate::font::Embarquee> {
    None
}

/// The scene of every spread of an album, in order.
pub fn album(album: &crate::model::Album) -> Vec<Scene> {
    let g = pdf::geometry(album);
    album.spreads.iter().map(|s| Scene::of(s, &g)).collect()
}

/// Every template the catalogue offers, as `(name, capacity)`, for the
/// exhaustive parity test and the dump.
pub fn offered() -> Vec<(&'static str, usize)> {
    gabarit::offerts()
        .iter()
        .map(|s| (s.nom, s.capacite))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Album, Alignement, Contenu, Objet, Size, Slot, TailleLegendes};

    /// A measure that does not need a face: one millimetre per character per
    /// point of size, scaled so the numbers are easy to reason about. The
    /// wrapping tests are about where the break falls, not about a typeface.
    fn regle(s: &str, taille_pt: f64) -> f64 {
        s.chars().count() as f64 * taille_pt * 0.2
    }

    fn bloc(texte: &str, w: f64, h: f64) -> Objet {
        Objet {
            couleur: None,
            police: None,
            x: 20.0,
            y: 20.0,
            w,
            h,
            angle: 0.0,
            contenu: Contenu::Texte {
                texte: texte.into(),
                taille_pt: 10.0,
                interligne_mm: Some(5.0),
                alignement: Alignement::Gauche,
                chapitre: false,
            },
        }
    }

    fn geom() -> SpreadGeometry {
        SpreadGeometry {
            media_w: 426.0,
            media_h: 216.0,
            margin: 14.0,
            gutter: 7.0,
            bleed: 3.0,
            legendes: CorpsLegendes::NORMAL,
        }
    }

    fn spread(template: &str, n: usize) -> Spread {
        Spread {
            template: template.into(),
            slots: (0..n)
                .map(|i| Slot::new(format!("{i}.jpg"), [0.5, 0.42]))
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

    /// Un sticker posé est un objet de scène comme un ornement : une boîte,
    /// un angle, son index dans `spread.objets`, son identité — pack compris —
    /// et **rien de plus**, ni couleur ni chemin. L'accesseur `index_libre`
    /// le voit, donc le linter et le prévol le mesurent.
    #[test]
    fn un_sticker_est_un_objet_de_scene_qui_ne_porte_que_son_identite() {
        let g = geom();
        let mut s = spread("duo", 2);
        s.objets.push(crate::model::Objet {
            couleur: Some("#00ff00".into()),
            police: None,
            x: 20.0,
            y: 30.0,
            w: 40.0,
            h: 35.0,
            angle: 12.5,
            contenu: crate::model::Contenu::Sticker {
                pack: "test".into(),
                id: "coeur".into(),
            },
        });
        let scene = Scene::of(&s, &g);
        let o = scene.objects.last().expect("le sticker est dans la scène");
        assert_eq!(
            (o.rect.x, o.rect.y, o.rect.w, o.rect.h),
            (20.0, 30.0, 40.0, 35.0)
        );
        assert_eq!(o.angle, 12.5);
        assert!(matches!(
            &o.role,
            Role::Sticker { index: 0, pack, id } if pack == "test" && id == "coeur"
        ));
        assert_eq!(o.role.index_libre(), Some(0));
        let json = serde_json::to_value(&o.role).unwrap();
        assert!(json.get("couleur").is_none(), "{json}");
    }

    /// The load-bearing claim of the whole session: for every template the
    /// catalogue offers, at every photo count, on every page shape, the
    /// scene's photo rectangles are the ones `slots_for` has always produced.
    /// Not close — equal.
    #[test]
    fn les_rectangles_de_la_scene_sont_ceux_du_moteur() {
        let mut compares = 0usize;
        for &(_, w, h, _) in crate::format::FORMATS {
            let mut a = Album::new("t", std::path::Path::new("."), Size { w, h });
            a.bleed_mm = 3.0;
            let g = pdf::geometry(&a);
            for (nom, capacite) in offered() {
                for n in 1..=capacite.max(1) {
                    let attendu = pdf::slots_for(nom, n, &g);
                    let scene = Scene::of(&spread(nom, n), &g);
                    let obtenu: Vec<Rect> = scene
                        .objects
                        .iter()
                        .filter_map(|o| match o.role {
                            Role::Photo { .. } => Some(o.rect),
                            _ => None,
                        })
                        .collect();
                    assert_eq!(
                        obtenu.len(),
                        attendu.len(),
                        "{nom} à {n} photos sur {w}×{h} : {} objets pour {} cases",
                        obtenu.len(),
                        attendu.len()
                    );
                    for (i, (got, want)) in obtenu.iter().zip(attendu.iter()).enumerate() {
                        assert!(
                            (got.x - want.x).abs() < 1e-9
                                && (got.y - want.y).abs() < 1e-9
                                && (got.w - want.w).abs() < 1e-9
                                && (got.h - want.h).abs() < 1e-9,
                            "{nom} case {i} à {n} photos sur {w}×{h}"
                        );
                        compares += 1;
                    }
                }
            }
        }
        // The count is asserted so a filter that silently stops matching
        // cannot turn this into a test of nothing.
        assert!(compares > 10_000, "seulement {compares} cases comparées");
    }

    /// The index is the depth, and the depth is the emitter's order:
    /// photographs, their captions, the text block, the chapter caption.
    #[test]
    fn l_ordre_des_objets_est_l_ordre_d_emission() {
        let g = geom();
        let mut s = spread("duo", 2);
        s.slots[0].caption = Some("la plage".into());
        s.caption = Some("Corse, 2013".into());
        let scene = Scene::of(&s, &g);
        let roles: Vec<&str> = scene
            .objects
            .iter()
            .map(|o| match o.role {
                Role::Photo { .. } => "photo",
                Role::PhotoCaption { .. } => "legende_photo",
                Role::ChapterCaption { .. } => "legende_chapitre",
                Role::Text { .. } => "texte",
                Role::FreeText { .. } => "libre",
                Role::Ornement { .. } => "ornement",
                Role::Sticker { .. } => "sticker",
                Role::Forme { .. } => "forme",
                Role::Carte { .. } => "carte",
            })
            .collect();
        assert_eq!(
            roles,
            ["photo", "photo", "legende_photo", "legende_chapitre"]
        );
    }

    /// Un bloc titre remplace la petite légende : le nom du chapitre ne
    /// s'imprime qu'une fois, et le reste de la scène ne bouge pas.
    #[test]
    fn un_bloc_titre_tait_la_petite_legende() {
        let g = geom();
        let mut s = spread("duo", 2);
        s.caption = Some("Corse, 2013".into());
        let mut bloc = bloc("Corse, 2013", 80.0, 20.0);
        if let Contenu::Texte { chapitre, .. } = &mut bloc.contenu {
            *chapitre = true;
        }
        let legendes = |s: &Spread| {
            Scene::of(s, &g)
                .objects
                .iter()
                .filter(|o| matches!(o.role, Role::ChapterCaption { .. }))
                .count()
        };
        assert_eq!(legendes(&s), 1);
        s.objets = vec![bloc];
        assert_eq!(legendes(&s), 0);
        s.objets.clear();
        assert_eq!(legendes(&s), 1, "bloc retiré, la légende revient");
    }

    /// The reading order is the template's own slot order, and everything
    /// that belongs to the spread is read after the pictures.
    #[test]
    fn le_rang_de_lecture_suit_le_gabarit() {
        let g = geom();
        let mut s = spread("quad", 4);
        s.caption = Some("un chapitre".into());
        let scene = Scene::of(&s, &g);
        let lecture: Vec<usize> = scene.objects.iter().map(|o| o.reading).collect();
        assert_eq!(lecture, [0, 1, 2, 3, 4]);
        // `quad` is a ParRangee template: it reads row by row across the
        // spread, so cell 1 sits on the other page at the same height as 0.
        let cells: Vec<Rect> = scene
            .objects
            .iter()
            .filter_map(|o| matches!(o.role, Role::Photo { .. }).then_some(o.rect))
            .collect();
        assert!(
            (cells[0].y - cells[1].y).abs() < 1e-9,
            "0 et 1 pas sur la même rangée"
        );
        assert!(cells[0].x < cells[1].x, "0 doit précéder 1 en travers");
        assert!(cells[2].y < cells[0].y, "la seconde rangée est plus bas");
    }

    /// An empty caption prints nothing, so it is nothing on the scene either:
    /// an object with no ink would give the accessibility layer a focusable
    /// stop over a blank.
    #[test]
    fn une_legende_vide_ne_fait_pas_un_objet() {
        let g = geom();
        let mut s = spread("duo", 2);
        s.slots[0].caption = Some(String::new());
        assert_eq!(Scene::of(&s, &g).objects.len(), 2);
    }

    fn legendes_de(scene: &Scene) -> Vec<(usize, String)> {
        scene
            .objects
            .iter()
            .filter_map(|o| match &o.role {
                Role::PhotoCaption { cell, text, .. } => Some((*cell, text.clone())),
                _ => None,
            })
            .collect()
    }

    fn photo_de(scene: &Scene, case: usize) -> &Object {
        scene
            .objects
            .iter()
            .find(|o| matches!(o.role, Role::Photo { cell, .. } if cell == case))
            .expect("la case a sa photo")
    }

    /// Une photo posée par-dessus sa voisine se peint après elle, garde son
    /// rang de lecture, et reste sur sa page.
    #[test]
    fn une_photo_deplacee_passe_devant_la_plus_grande() {
        let g = geom();
        let mut s = spread("duo", 2);
        s.slots[0].cadre = Some([5.0, 0.2, 0.4, 0.4]);
        let scene = Scene::of(&s, &g);
        let Role::Photo { cell, .. } = scene.objects[1].role else {
            panic!("les photos se peignent avant le reste");
        };
        assert_eq!((cell, scene.objects[1].reading), (0, 0));
        let r = scene.objects[1].rect;
        assert!((r.x + r.w - g.media_w / 2.0).abs() < 1e-9, "{r:?}");
    }

    /// La photo rétrécie prend sa fenêtre dans la scène, et sa légende descend
    /// ou remonte avec elle : sous la photo, à son bord gauche, pas sous la
    /// case.
    #[test]
    fn la_legende_suit_la_photo_retrecie() {
        let g = geom();
        let mut s = spread("duo", 2);
        s.slots[0].caption = Some("la plage".into());
        let pleine = Scene::of(&s, &g);
        s.slots[0].cadre = Some([0.25, 0.1, 0.5, 0.5]);
        let scene = Scene::of(&s, &g);
        let case = pleine.objects[0].rect;
        let photo = photo_de(&scene, 0).rect;
        assert!((photo.w - case.w / 2.0).abs() < 1e-9);
        assert!((photo.x - (case.x + case.w / 4.0)).abs() < 1e-9);
        let at = scene
            .objects
            .iter()
            .find_map(|o| match &o.role {
                Role::PhotoCaption { at, .. } => Some(*at),
                _ => None,
            })
            .expect("la légende est dans la scène");
        assert_eq!(at.x.to_bits(), photo.x.to_bits());
        assert_eq!(
            at.y.to_bits(),
            (photo.y - pdf::PHOTO_CAPTION_DROP_MM).to_bits()
        );
        assert_eq!(
            photo_de(&scene, 1).rect.x.to_bits(),
            pleine.objects[1].rect.x.to_bits(),
            "l'autre photo ne bouge pas"
        );
    }

    /// Une case carnet garde son bord et son angle : ils entourent la photo
    /// rétrécie.
    #[test]
    fn une_case_carnet_retrecie_garde_bord_et_angle() {
        let g = geom();
        let mut s = spread("g_1x1c_1x1c_k8w6", 2);
        let pleine = Scene::of(&s, &g);
        s.slots[0].cadre = Some([0.5, 0.5, 0.5, 0.5]);
        let retrecie = Scene::of(&s, &g);
        let (a, b) = (&pleine.objects[0], photo_de(&retrecie, 0));
        assert_eq!(a.angle.to_bits(), b.angle.to_bits());
        let bord = |o: &Object| match o.role {
            Role::Photo { bord_mm, .. } => bord_mm,
            _ => unreachable!(),
        };
        assert_eq!(bord(a), bord(b));
        assert!((b.rect.w - a.rect.w / 2.0).abs() < 1e-9);
    }

    /// La mention s'imprime après la légende tapée, seule quand il n'y en a
    /// pas, et pas deux fois quand « Dater » l'a déjà écrite (1.2-b).
    #[test]
    fn la_mention_suit_la_legende_sans_se_repeter() {
        let g = geom();
        let mut s = spread("duo", 2);
        s.slots[0].mention = Some("Calvi, 27 octobre 2013".into());
        s.slots[1].mention = Some("27 octobre 2013".into());
        s.slots[1].caption = Some("la plage".into());
        assert_eq!(
            legendes_de(&Scene::of(&s, &g)),
            [
                (0, "Calvi, 27 octobre 2013".to_string()),
                (1, "la plage · 27 octobre 2013".to_string())
            ]
        );
        s.slots[1].caption = Some("la plage · 27 octobre 2013".into());
        assert_eq!(
            legendes_de(&Scene::of(&s, &g))[1].1,
            "la plage · 27 octobre 2013"
        );
        s.slots[1].caption = Some("27 octobre 2013".into());
        assert_eq!(legendes_de(&Scene::of(&s, &g))[1].1, "27 octobre 2013");
    }

    /// Sous une photo à fond perdu en bas, la ligne de base tomberait hors de
    /// la page : la mention ne s'y imprime pas. Une légende tapée garde sa
    /// place d'avant, que l'éditeur signale déjà.
    #[test]
    fn pas_de_place_pas_de_mention() {
        let g = geom();
        let mut s = spread("full1", 1);
        s.slots[0].mention = Some("Calvi".into());
        assert!(legendes_de(&Scene::of(&s, &g)).is_empty());
        s.slots[0].caption = Some("la plage".into());
        assert_eq!(
            legendes_de(&Scene::of(&s, &g)),
            [(0, "la plage".to_string())]
        );
    }

    /// Descendue à la main contre le bas de sa page, une photo porte sa légende
    /// et sa mention au-dessus d'elle, à la même distance que dessous.
    #[test]
    fn une_photo_posee_en_bas_porte_sa_legende_au_dessus() {
        for legendes in [
            CorpsLegendes::NORMAL,
            crate::model::TailleLegendes::Grande.corps(),
        ] {
            let g = SpreadGeometry { legendes, ..geom() };
            let mut s = spread("duo", 2);
            s.slots[0].caption = Some("la plage".into());
            s.slots[0].mention = Some("Calvi".into());
            let ecart = |s: &Spread| {
                let scene = Scene::of(s, &g);
                let photo = scene.objects.iter().find_map(|o| match o.role {
                    Role::Photo { cell: 0, .. } => Some(o.rect),
                    _ => None,
                });
                let legende = scene.objects.iter().find_map(|o| match &o.role {
                    Role::PhotoCaption { text, .. } => Some((o.rect, text.clone())),
                    _ => None,
                });
                let (p, (l, texte)) = (photo.unwrap(), legende.unwrap());
                assert_eq!(texte, "la plage · Calvi");
                (p.y - l.y - l.h, l.y - p.y - p.h)
            };
            let (sous, _) = ecart(&s);
            assert!(sous > 0.0);
            s.slots[0].cadre = Some([0.0, 9.0, 0.6, 0.6]);
            let (_, sur) = ecart(&s);
            assert!((sous - sur).abs() < 1e-9, "{sous} contre {sur}");
        }
    }

    /// **Aucune légende n'a d'encre à moins de 10 mm du pli, ni sous le
    /// massicot à gauche ou à droite** : tous les
    /// gabarits, à tous leurs comptes de photos, dans les 11 formats et les
    /// faces des thèmes. Celles qui n'y touchaient pas ne bougent pas d'un
    /// point, et aucune n'en recouvre une autre, ni une photo, qu'elle ne
    /// recouvrait pas déjà. Reste `sur_une_ligne` : la légende de planche y
    /// partage la ligne basse d'une légende de photo, sans place dessous. Un nom
    /// de quelques lettres y passait avant elle, tout autre la recouvrait déjà.
    /// Même chose à gauche sous une photo à fond perdu : seul y passait un nom
    /// déjà rogné par la coupe.
    #[test]
    fn une_legende_reste_loin_du_pli_et_de_la_coupe() {
        // Une pleine page à gauche, des photos dans leurs marges à droite :
        // tous les gabarits de cette forme, plus trois du catalogue.
        let sur_une_ligne = |gab: &str, n: usize| {
            (gab.starts_with("g_p_") && !gab.ends_with("_verso") && n >= 2)
                || [
                    ("g_v_p_b8", 1),
                    ("trio_verso", 3),
                    ("trio_portrait_verso", 3),
                ]
                .contains(&(gab, n))
        };
        let faces = crate::theme::faces_des_tests();
        let gabarits: Vec<(&str, usize)> = offered()
            .into_iter()
            .chain(gabarit::CARNETS_D_ESSAI.iter().map(|n| (*n, 4)))
            .collect();
        let courte = "Calvi";
        let longue = "Le port de Calvi au petit matin, quand les pêcheurs rentrent et \
                      que la citadelle est encore dans l'ombre, 27 octobre 2013";
        let croise = |a: &Rect, b: &Rect| {
            a.x + 1e-6 < b.x + b.w
                && b.x + 1e-6 < a.x + a.w
                && a.y + 1e-6 < b.y + b.h
                && b.y + 1e-6 < a.y + a.h
        };
        let mut fautes = Vec::new();
        for (nom, w, h, _) in crate::format::FORMATS {
            let trim = crate::model::Size { w: *w, h: *h };
            let g = pdf::geometry(&Album::new("t", std::path::Path::new("/p"), trim));
            let pli = g.media_w / 2.0;
            let retrait = pdf::caption_marge(pdf::CAPTION_RETRAIT, &g);
            for (face, police) in &faces {
                let mesure = |s: &str, pt: f64| police.largeur_mm(s, pt);
                for (gab, capacite) in &gabarits {
                    for (n, texte) in (0..=*capacite).flat_map(|n| [(n, courte), (n, longue)]) {
                        let mut s = spread(gab, n);
                        s.caption = Some(texte.into());
                        for c in &mut s.slots {
                            c.caption = Some(texte.into());
                        }
                        let scene = Scene::of_avec(&s, &g, &mesure, &|_| None);
                        let cases = pdf::cases_for(gab, n, &g);
                        let photos: Vec<Rect> = cases.iter().map(gabarit::Case::emprise).collect();
                        // L'encre d'avant la règle, et celle d'aujourd'hui.
                        let encres: Vec<(Rect, Rect)> = scene
                            .objects
                            .iter()
                            .filter_map(|o| {
                                let (x, y, pt) = match &o.role {
                                    Role::PhotoCaption { cell, at, .. } => {
                                        (photos[*cell].x, at.y, pdf::PHOTO_CAPTION_SIZE_PT)
                                    }
                                    Role::ChapterCaption { at, .. } => {
                                        let x = if at.x < pli {
                                            at.x
                                        } else {
                                            pli + g.gutter / 2.0
                                        };
                                        (x, at.y, pdf::CAPTION_SIZE_PT)
                                    }
                                    _ => return None,
                                };
                                Some((ink_box(x, y, texte, pt, &mesure), o.rect))
                            })
                            .collect();
                        let ou = format!("{nom} {face} {gab}/{n} « {} »", &texte[..5]);
                        for (i, (avant, apres)) in encres.iter().enumerate() {
                            let loin = |r: &Rect| {
                                (r.x >= pli + 10.0 - 1e-6 || r.x + r.w <= pli - 10.0 + 1e-6)
                                    && r.x >= retrait - 1e-6
                                    && r.x + r.w <= g.media_w - retrait + 1e-6
                            };
                            if !loin(apres) {
                                fautes.push(format!(
                                    "{ou} : de {:.1} à {:.1} mm du pli, {:.1} et {:.1} mm de la coupe",
                                    apres.x - pli,
                                    apres.x + apres.w - pli,
                                    apres.x - g.bleed,
                                    g.media_w - g.bleed - apres.x - apres.w
                                ));
                            }
                            if loin(avant) && (avant.x != apres.x || avant.w != apres.w) {
                                fautes.push(format!("{ou} : a bougé sans raison"));
                            }
                            if photos.iter().any(|p| croise(apres, p) && !croise(avant, p)) {
                                fautes.push(format!("{ou} : passe sur une photo"));
                            }
                            for (avant2, apres2) in &encres[i + 1..] {
                                if croise(apres, apres2)
                                    && !croise(avant, avant2)
                                    && avant.x.min(avant2.x) >= g.bleed
                                    && !sur_une_ligne(gab, n)
                                {
                                    fautes.push(format!("{ou} : passe sur une légende"));
                                }
                            }
                        }
                    }
                }
            }
        }
        assert!(
            fautes.is_empty(),
            "{} fautes\n{}",
            fautes.len(),
            fautes[..fautes.len().min(40)].join("\n")
        );
    }

    /// **La légende de planche garde les 10 mm de l'imprimeur**, en bas et sur le
    /// côté ; sur un grand format, la marge en donne plus sur le côté. Quand une
    /// photo occupe cette hauteur-là, elle reprend l'ancienne sur la même page
    /// plutôt que de passer sur la photo ou de changer de page.
    #[test]
    fn la_legende_de_planche_est_a_dix_millimetres_de_la_coupe() {
        let format = |nom: &str| {
            let f = crate::format::FORMATS.iter().find(|f| f.0 == nom).unwrap();
            let trim = crate::model::Size { w: f.1, h: f.2 };
            pdf::geometry(&Album::new("t", std::path::Path::new("/p"), trim))
        };
        let de_la_coupe = |rects: &[Rect], g: &SpreadGeometry| {
            let at = pdf::caption_anchor_free(rects, g).expect("une place libre");
            (
                ((at.x - g.bleed) * 100.0).round() / 100.0,
                ((at.y - g.bleed) * 100.0).round() / 100.0,
            )
        };
        let g = format("carre-21");
        assert_eq!(de_la_coupe(&[], &g), (10.0, 10.0));
        assert_eq!(de_la_coupe(&[], &format("carre-29")), (11.17, 10.0));
        // Une photo à 11 mm du bas de la page de gauche.
        let photo = Rect {
            x: g.bleed + g.margin,
            y: g.bleed + 11.0,
            w: 180.0,
            h: 180.0,
        };
        assert_eq!(de_la_coupe(&[photo], &g), (10.0, 7.0));
    }

    /// **À 10 mm de la coupe, aucune légende de planche ne passe sur une photo
    /// qu'elle ne touchait pas à 7** : tous les gabarits, à tous leurs comptes de
    /// photos, dans les 11 formats et les faces des thèmes.
    #[test]
    fn la_legende_de_planche_ne_monte_sur_aucune_photo() {
        // L'ancre d'avant, gardée ici pour comparer.
        let ancre_avant = |gab: &str, rects: &[Rect], g: &SpreadGeometry| {
            let (gauche, droite) = (g.bleed + g.margin * 0.57, g.media_w / 2.0 + 10.0);
            let (bas, haut) = (
                g.bleed + g.margin * 0.5,
                g.media_h - g.bleed - g.margin * 0.75,
            );
            let spec = gabarit::spec(gab);
            let declaree = spec.map_or(0.0, |s| s.legende);
            if declaree > 0.0 && !spec.is_some_and(|s| s.en_tete) && !rects.is_empty() {
                let x = if rects.iter().all(|r| r.x >= g.media_w / 2.0) {
                    droite
                } else {
                    gauche
                };
                let pied = rects.iter().map(|r| r.y).fold(f64::INFINITY, f64::min);
                return (x, pied - pdf::PHOTO_CAPTION_DROP_MM);
            }
            let corps = pdf::CAPTION_SIZE_PT * 25.4 / 72.0;
            let libre = |&(x, y): &(f64, f64)| {
                let boite = Rect {
                    x,
                    y: y - corps * 0.3,
                    w: g.margin * 3.5,
                    h: corps * 1.35,
                };
                declaree < 0.0 || rects.iter().all(|r| !pdf::overlaps(r, &boite))
            };
            [(gauche, bas), (droite, bas), (gauche, haut), (droite, haut)]
                .into_iter()
                .find(libre)
                .unwrap_or((gauche, bas))
        };
        let gabarits: Vec<(&str, usize)> = offered()
            .into_iter()
            .chain(gabarit::CARNETS_D_ESSAI.iter().map(|n| (*n, 4)))
            .collect();
        let mut fautes = Vec::new();
        for (nom, w, h, _) in crate::format::FORMATS {
            let trim = crate::model::Size { w: *w, h: *h };
            let g = pdf::geometry(&Album::new("t", std::path::Path::new("/p"), trim));
            let pli = g.media_w / 2.0;
            for (face, police) in &crate::theme::faces_des_tests() {
                let mesure = |s: &str, pt: f64| police.largeur_mm(s, pt);
                for (gab, capacite) in &gabarits {
                    for (n, texte) in (0..=*capacite).flat_map(|n| {
                        [
                            (n, "Calvi"),
                            (n, "Corse, le cap et les villages, octobre 2013"),
                        ]
                    }) {
                        let photos: Vec<Rect> = pdf::cases_for(gab, n, &g)
                            .iter()
                            .map(gabarit::Case::emprise)
                            .collect();
                        let mut s = spread(gab, n);
                        s.caption = Some(texte.into());
                        let scene = Scene::of_avec(&s, &g, &mesure, &|_| None);
                        let apres = scene
                            .objects
                            .iter()
                            .find(|o| matches!(o.role, Role::ChapterCaption { .. }))
                            .expect("une légende de planche")
                            .rect;
                        let (x, y) = ancre_avant(gab, &photos, &g);
                        let bord = if x < pli {
                            pli - 10.0
                        } else {
                            g.media_w - g.bleed - g.margin * 0.57
                        };
                        let corps = pdf::CAPTION_SIZE_PT;
                        let echelle = ((bord - x) / mesure(texte, corps)).min(1.0);
                        let avant = ink_box(x, y, texte, corps * echelle, &mesure);
                        if photos
                            .iter()
                            .any(|p| pdf::overlaps(p, &apres) && !pdf::overlaps(p, &avant))
                        {
                            fautes.push(format!("{nom} {face} {gab}/{n} « {} »", &texte[..5]));
                        }
                    }
                }
            }
        }
        assert!(
            fautes.is_empty(),
            "{} légendes passent sur une photo\n{}",
            fautes.len(),
            fautes[..fautes.len().min(40)].join("\n")
        );
    }

    /// **Un texte ne commence jamais à moins de 10 mm du pli** : page de texte
    /// et page de garde, dans tous les formats et toutes les faces, avec des
    /// lignes taillées pour l'ancienne largeur (les albums déjà composés), une
    /// ligne sans fin et une page trop longue. Rien ne sort de la page pour
    /// autant, et un texte qui tient garde son corps.
    #[test]
    fn un_texte_reste_a_dix_millimetres_du_pli_et_dans_la_page() {
        let mut fautes = Vec::new();
        for (nom, w, h, _) in crate::format::FORMATS {
            let trim = crate::model::Size { w: *w, h: *h };
            let g = pdf::geometry(&crate::model::Album::new(
                "t",
                std::path::Path::new("/p"),
                trim,
            ));
            for (face, police) in &crate::theme::faces_des_tests() {
                let mesure = |s: &str, pt: f64| police.largeur_mm(s, pt);
                // La ligne la plus longue qui tenait entre l'ancienne ancre et
                // la marge, au corps donné.
                let pleine = |pt: f64| {
                    let place = g.media_w / 2.0 - g.margin - g.gutter / 2.0;
                    let mut l = String::from("n");
                    while mesure(&l, pt) <= place {
                        l.push('n');
                    }
                    l.pop();
                    l
                };
                let textes = [
                    ("texte", "Deux lignes\ncourtes".to_string()),
                    ("texte", pleine(pdf::TEXT_SIZE_PT)),
                    ("texte", "mot ".repeat(90).trim_end().to_string()),
                    ("texte", "ligne\n".repeat(60)),
                    (crate::garde::TEMPLATE, "Un été\n\n2013\nCalvi".into()),
                    (
                        crate::garde::TEMPLATE,
                        format!("{}\n\n{}", pleine(18.0), pleine(9.5)),
                    ),
                ];
                for (i, (page, texte)) in textes.iter().enumerate() {
                    let mut s = spread(page, 0);
                    s.text = Some(texte.clone());
                    let scene = Scene::of_avec(&s, &g, &mesure, &|_| None);
                    let o = &scene.objects[0];
                    let pli = o.rect.x - g.media_w / 2.0;
                    let coupe = distance_to_trim(&o.rect, 0.0, &g);
                    // La page de garde s'arrête à sa marge, les autres à 10 mm.
                    let voulu = (g.margin - g.bleed).min(10.0);
                    if pli < 10.0 - 1e-9 || coupe < voulu - 1e-9 {
                        fautes.push(format!(
                            "{nom} {face} {page} n° {i} : {pli:.1} mm du pli, {coupe:.1} de la coupe"
                        ));
                    }
                    let Role::Text { lines, .. } = &o.role else {
                        panic!("un bloc de texte");
                    };
                    if i == 0 {
                        assert!(
                            lines.iter().all(|l| l.size_pt == pdf::TEXT_SIZE_PT),
                            "{nom}"
                        );
                    }
                }
            }
        }
        assert!(fautes.is_empty(), "{}", fautes.join("\n"));
    }

    /// The three text pages are one role. The half-title keeps its two type
    /// sizes, the text page keeps its regular leading, and the blank line of
    /// a stored text still spaces what follows it.
    #[test]
    fn les_trois_pages_de_texte_sont_un_seul_role() {
        let g = geom();
        let mut garde = spread(crate::garde::TEMPLATE, 0);
        garde.text = Some("Un été\n\n2013\nCalvi, Corse".into());
        let lines = match &Scene::of(&garde, &g).objects[0].role {
            Role::Text { lines, .. } => lines.clone(),
            other => panic!("attendu un bloc de texte, reçu {other:?}"),
        };
        assert_eq!(lines.len(), 3, "titre plus deux lignes calmes");
        assert!(
            lines[0].size_pt > lines[1].size_pt,
            "le titre est plus grand"
        );
        assert_eq!(lines[0].dy_mm, 0.0);

        let mut texte = spread("texte", 0);
        texte.text = Some("premi\u{e8}re\n\ntroisi\u{e8}me".into());
        let lines = match &Scene::of(&texte, &g).objects[0].role {
            Role::Text { lines, .. } => lines.clone(),
            other => panic!("attendu un bloc de texte, reçu {other:?}"),
        };
        assert_eq!(lines.len(), 2, "la ligne vide ne s'imprime pas");
        // …mais elle a pris son tour : la troisième ligne est au troisième cran.
        assert_eq!(lines[1].dy_mm, 2.0 * pdf::TEXT_LEADING_MM);
    }

    /// A text object carries its measured ink, not the placement proxy. The
    /// two are different things on purpose: `caption_box` reserves room for a
    /// caption of unknown length, because the geometry dump has no album to
    /// read; a scene has the text in hand.
    #[test]
    fn un_objet_de_texte_porte_son_encre_mesuree() {
        let g = geom();
        let mut court = spread("duo", 2);
        court.caption = Some("Corse".into());
        let mut long = spread("duo", 2);
        long.caption = Some("Corse, octobre 2013, la traversée".into());
        let l = |s: &Spread| Scene::of(s, &g).objects.last().unwrap().rect.w;
        assert!(l(&long) > l(&court), "l'encre ne suit pas le texte");
        assert!(
            l(&long) < g.margin * 3.5,
            "l'encre vaut le proxy, pas le texte"
        );
    }

    /// C-s1 : une case carnet entre dans la scène avec son angle et son bord,
    /// et son rectangle reste la fenêtre de la photo, celle dont se mesure le
    /// ppi. Une case droite n'a ni l'un ni l'autre, et sa scène se sérialise
    /// sans le champ : les fixtures d'avant restent celles d'avant.
    #[test]
    fn une_case_carnet_porte_son_angle_et_son_bord() {
        let g = geom();
        let s = spread("g_1x1c_1x1c_k4w5", 2);
        let scene = Scene::of(&s, &g);
        let fenetres = pdf::slots_for(&s.template, 2, &g);
        let photos: Vec<_> = scene
            .objects
            .iter()
            .filter(|o| matches!(o.role, Role::Photo { .. }))
            .collect();
        assert_eq!(photos.len(), 2);
        assert_eq!(
            photos.iter().map(|o| o.angle).collect::<Vec<_>>(),
            vec![4.0, -4.0]
        );
        for (o, f) in photos.iter().zip(&fenetres) {
            assert_eq!(o.rect.w.to_bits(), f.w.to_bits());
            assert!(matches!(o.role, Role::Photo { bord_mm, .. } if bord_mm == 5.0));
        }
        let droit = Scene::of(&spread("duo", 2), &g);
        let json = serde_json::to_string(&droit.objects[0]).unwrap();
        assert!(!json.contains("bord_mm"), "{json}");
        assert!(!json.contains("\"angle\""), "{json}");
    }

    /// La légende d'une case carnet pend sous la boîte tournée, bord compris,
    /// et non sous la fenêtre : sinon elle s'imprimerait dans le bord blanc ou
    /// sur la photo de la case voisine.
    #[test]
    fn la_legende_d_une_case_carnet_pend_sous_son_emprise() {
        let g = geom();
        let mut s = spread("g_1x1c_1x1c_k8w6", 2);
        s.slots[0].caption = Some("la plage".into());
        let scene = Scene::of(&s, &g);
        let case = &gabarit::cases(gabarit::spec(&s.template).unwrap(), 2, &g)[0];
        let emprise = case.emprise();
        let at = scene
            .objects
            .iter()
            .find_map(|o| match &o.role {
                Role::PhotoCaption { at, .. } => Some(*at),
                _ => None,
            })
            .expect("la légende est dans la scène");
        assert_eq!(at.x.to_bits(), emprise.x.to_bits());
        assert_eq!(
            at.y.to_bits(),
            (emprise.y - pdf::PHOTO_CAPTION_DROP_MM).to_bits()
        );
        assert!(at.y < case.rect.y - case.bord_mm, "plus bas que le bord");
    }

    /// Ce qui se mesure contre la coupe, c'est la boîte tournée **avec son
    /// bord** : la fenêtre seule promettrait une marge que le papier blanc
    /// n'a pas.
    #[test]
    fn la_distance_au_rognage_d_une_case_carnet_compte_son_bord() {
        let g = geom();
        let s = spread("g_1x1c_1x1c_k8w6", 2);
        let scene = Scene::of(&s, &g);
        let (_, d) = scene.closest_to_trim(&g).unwrap();
        let attendue = scene
            .objects
            .iter()
            .map(|o| {
                let Role::Photo { bord_mm, .. } = o.role else {
                    unreachable!()
                };
                distance_to_trim(&boite_externe(&o.rect, bord_mm), o.angle, &g)
            })
            .fold(f64::INFINITY, f64::min);
        assert_eq!(d.to_bits(), attendue.to_bits());
        let nue = scene
            .objects
            .iter()
            .map(|o| distance_to_trim(&o.rect, o.angle, &g))
            .fold(f64::INFINITY, f64::min);
        assert!(d < nue, "le bord rapproche la case de la coupe");
        assert!(d > 0.0, "et une case carnet ne la touche jamais");
    }

    /// Quel que soit le nom, **rien d'une case carnet ne sort de sa page** : à
    /// la scène, la boîte tournée bord compris tient dans la boîte de contenu,
    /// même quand le bord demandé dépasse la cellule.
    #[test]
    fn une_case_carnet_extreme_reste_dans_sa_page_a_la_scene() {
        let g = geom();
        for nom in [
            "g_9x9c_9x9c_k15w20",
            "g_4x4e_4x4e_k15w20",
            "g_p_1x1f_k15w20",
        ] {
            let scene = Scene::of(&spread(nom, 2), &g);
            for o in &scene.objects {
                if matches!(o.role, Role::Photo { .. }) {
                    assert!(o.rect.w >= 1.0 - 1e-9 && o.rect.h >= 1.0 - 1e-9, "{nom}");
                    assert!(debord_de_page(o, &g) <= 1e-9, "{nom} sort de sa page");
                }
            }
        }
    }

    /// A template nobody knows still renders one margined box, silently, the
    /// way it always has: `album.json` is repairable by hand, and a typo in a
    /// template name must not empty the page.
    #[test]
    fn un_gabarit_inconnu_garde_son_repli() {
        let g = geom();
        let s = spread("gabarit-qui-n-existe-pas", 3);
        let scene = Scene::of(&s, &g);
        assert_eq!(scene.objects.len(), 1);
        assert_eq!(
            scene.objects[0].rect.x,
            pdf::slots_for("vide-inconnu", 1, &g)[0].x
        );
    }

    /// The doctrine has one implementation now. A full-bleed photograph runs
    /// past the cut by exactly the bleed; a margined cell stands clear of it.
    #[test]
    fn la_distance_au_rognage_se_mesure_depuis_la_coupe() {
        let g = geom();
        let pleine = Scene::of(&spread("full1", 1), &g);
        let (_, d) = pleine.closest_to_trim(&g).unwrap();
        assert!(
            (d + g.bleed).abs() < 1e-9,
            "une pleine page déborde du fond perdu"
        );

        let margee = Scene::of(&spread("duo_portrait", 2), &g);
        let (_, d) = margee.closest_to_trim(&g).unwrap();
        assert!(d > 0.0, "une case margée ne doit pas toucher la coupe");
    }

    /// **The reduction, proved rather than asserted.** The angle went into the
    /// one function that decides whether a book can be printed; an upright
    /// object has to come out of it with the float it came out with before,
    /// on every template, at every photo count, on every page shape. Not
    /// close — equal, bit for bit, which is why this compares with `==` and
    /// not with an epsilon.
    #[test]
    fn au_degre_zero_la_distance_ne_bouge_pas() {
        // The formula as it stood before the angle existed, written out here
        // so the comparison is against the old code and not against the new
        // code calling itself.
        fn avant(r: &Rect, g: &SpreadGeometry) -> f64 {
            let left = r.x - g.bleed;
            let bottom = r.y - g.bleed;
            let right = (g.media_w - g.bleed) - (r.x + r.w);
            let top = (g.media_h - g.bleed) - (r.y + r.h);
            left.min(bottom).min(right).min(top)
        }
        let mut compares = 0usize;
        for &(_, w, h, _) in crate::format::FORMATS {
            let mut a = Album::new("t", std::path::Path::new("."), Size { w, h });
            a.bleed_mm = 3.0;
            let g = pdf::geometry(&a);
            for (nom, capacite) in offered() {
                for n in 1..=capacite.max(1) {
                    for r in pdf::slots_for(nom, n, &g) {
                        assert_eq!(
                            distance_to_trim(&r, 0.0, &g).to_bits(),
                            avant(&r, &g).to_bits(),
                            "{nom} à {n} photos sur {w}×{h}"
                        );
                        compares += 1;
                    }
                }
            }
        }
        assert!(
            compares > 10_000,
            "seulement {compares} rectangles comparés"
        );
    }

    /// The corners of an upright object are the rectangle's own numbers, to
    /// the bit. This is what the test above rests on, stated on its own so a
    /// regression names itself.
    #[test]
    fn les_coins_d_un_objet_droit_sont_ceux_du_rectangle() {
        // Chosen so that `(x + w/2) - w/2` is *not* `x` in binary floating
        // point — 11.2 comes back 11.200000000000003 — so a rotation applied
        // at zero degrees really would move this box.
        let r = Rect {
            x: 11.2,
            y: 18.2,
            w: 87.3,
            h: 140.6,
        };
        let c = corners(&r, 0.0);
        assert_eq!(c[0].x.to_bits(), r.x.to_bits());
        assert_eq!(c[0].y.to_bits(), r.y.to_bits());
        assert_eq!(c[2].x.to_bits(), (r.x + r.w).to_bits());
        assert_eq!(c[2].y.to_bits(), (r.y + r.h).to_bits());
        // And the detour really would have moved it, so the special case is
        // load-bearing and not superstition.
        let centre_x = r.x + r.w / 2.0;
        assert_ne!((centre_x + (r.x - centre_x)).to_bits(), r.x.to_bits());
    }

    /// The reason decision (a) of 04/09 had to enter the geometry at the
    /// first stored object: a block that clears the guillotine upright can
    /// cross it once it is turned, and the number that decides whether a book
    /// ships has to see it.
    #[test]
    fn un_bloc_tourne_peut_mordre_la_coupe_qu_il_evitait_droit() {
        let g = geom();
        // A wide, flat block lying just inside the top trim line.
        let r = Rect {
            x: 100.0,
            y: 195.0,
            w: 120.0,
            h: 8.0,
        };
        let droit = distance_to_trim(&r, 0.0, &g);
        assert!(droit > 0.0, "droit, il évite la coupe : {droit}");
        let tourne = distance_to_trim(&r, 30.0, &g);
        assert!(tourne < 0.0, "tourné à 30°, il doit la mordre : {tourne}");
        // A quarter turn is not a rotation the geometry may forget: the box
        // swaps its dimensions and the distance follows.
        let quart = distance_to_trim(&r, 90.0, &g);
        let echange = Rect {
            x: 154.0,
            y: 139.0,
            w: 8.0,
            h: 120.0,
        };
        assert!(
            (quart - distance_to_trim(&echange, 0.0, &g)).abs() < 1e-9,
            "un quart de tour vaut le rectangle échangé"
        );
    }

    /// The fold is not a matter of degree: crossing it is refused, and a
    /// turned object crosses it with its corners, not with its box.
    #[test]
    fn le_pli_se_mesure_sur_les_coins() {
        let g = geom();
        let pli = g.media_w / 2.0;
        let a_gauche = Rect {
            x: pli - 60.0,
            y: 100.0,
            w: 50.0,
            h: 10.0,
        };
        assert!(!traverse_le_pli(&a_gauche, 0.0, &g));
        assert!(traverse_le_pli(
            &Rect {
                x: pli - 25.0,
                y: 100.0,
                w: 50.0,
                h: 10.0
            },
            0.0,
            &g
        ));
        // Upright it stops 10 mm short of the fold; turned, its corner reaches
        // across. The guard has to see the corner.
        // Upright, its right edge stops 5 mm short of the fold; turned by 45°
        // its corner swings 6.8 mm past it.
        let frole = Rect {
            x: pli - 55.0,
            y: 100.0,
            w: 50.0,
            h: 40.0,
        };
        assert!(!traverse_le_pli(&frole, 0.0, &g));
        assert!(
            traverse_le_pli(&frole, 45.0, &g),
            "le coin tourné passe le pli"
        );
    }

    /// La marge est molle, mais elle se mesure : la zone sûre est celle que
    /// le moteur garde déjà libre pour une légende, et elle se lit sur les
    /// coins comme le pli.
    #[test]
    fn la_marge_se_mesure_sur_les_coins() {
        let g = geom();
        let sur = pdf::CAPTION_SAFE * g.margin;
        // Bien à l'intérieur : rien à dire.
        let dedans = Rect {
            x: g.bleed + sur + 5.0,
            y: g.bleed + sur + 5.0,
            w: 40.0,
            h: 20.0,
        };
        assert!(!hors_marge(&dedans, 0.0, &g));
        // Le bord gauche entre dans la bande : on avertit.
        let bord = Rect {
            x: g.bleed + 1.0,
            y: 100.0,
            w: 40.0,
            h: 20.0,
        };
        assert!(hors_marge(&bord, 0.0, &g));
        // Droit il dégage la bande d'un cheveu ; tourné, son coin y entre.
        let frole = Rect {
            x: g.bleed + sur + 0.5,
            y: 100.0,
            w: 40.0,
            h: 30.0,
        };
        assert!(!hors_marge(&frole, 0.0, &g));
        assert!(
            hors_marge(&frole, 30.0, &g),
            "le coin tourné entre dans la marge"
        );
        // Et un objet que la coupe traverse est hors marge a fortiori : la
        // marge est la bande, le rognage en est le fond.
        let coupe = Rect {
            x: g.bleed - 5.0,
            y: 100.0,
            w: 40.0,
            h: 20.0,
        };
        assert!(distance_to_trim(&coupe, 0.0, &g) < 0.0);
        assert!(hors_marge(&coupe, 0.0, &g));
    }

    /// Le recouvrement est la seule chose qu'un ornement posé sur une photo
    /// ait à dire, et il se mesure sur les coins comme le pli et la marge :
    /// droit, tourné, tangent, disjoint.
    #[test]
    fn le_recouvrement_se_mesure_sur_les_coins() {
        let photo = Rect {
            x: 100.0,
            y: 100.0,
            w: 60.0,
            h: 40.0,
        };
        let dedans = Rect {
            x: 110.0,
            y: 110.0,
            w: 10.0,
            h: 10.0,
        };
        assert!(recouvre(&dedans, 0.0, &photo, 0.0));
        let loin = Rect {
            x: 200.0,
            y: 110.0,
            w: 10.0,
            h: 10.0,
        };
        assert!(!recouvre(&loin, 0.0, &photo, 0.0));
        // Une tangence ne recouvre pas : deux bords qui se touchent ne
        // laissent pas un millimètre carré d'encre l'un sur l'autre.
        let tangent = Rect {
            x: 160.0,
            y: 110.0,
            w: 10.0,
            h: 10.0,
        };
        assert!(!recouvre(&tangent, 0.0, &photo, 0.0));
        // Droit il dégage la photo de deux millimètres ; tourné, son coin y
        // entre. C'est l'angle de l'ornement qui décide, pas sa boîte.
        let frole = Rect {
            x: 162.0,
            y: 95.0,
            w: 40.0,
            h: 40.0,
        };
        assert!(!recouvre(&frole, 0.0, &photo, 0.0));
        assert!(recouvre(&frole, 45.0, &photo, 0.0));
        // Et la relation est symétrique : l'ordre des deux rectangles ne dit
        // rien de plus que lequel on a écrit en premier.
        assert!(recouvre(&photo, 0.0, &frole, 45.0));
        // La séparation ne se lit pas toujours sur les normales du premier :
        // un carré tourné posé au coin de la photo la manque, et seules ses
        // propres normales le disent — sur celles de la photo, les deux
        // projections se chevauchent en x comme en y. Les quatre normales
        // sont donc quatre, pas deux.
        let coin = Rect {
            x: 160.0,
            y: 140.0,
            w: 20.0,
            h: 20.0,
        };
        assert!(!recouvre(&coin, 45.0, &photo, 0.0));
        assert!(!recouvre(&photo, 0.0, &coin, 45.0));
    }

    /// À l'angle zéro, la séparation d'axes doit rendre **exactement** ce
    /// qu'un chevauchement droit rendrait : les axes sont normalisés, donc la
    /// projection d'un coin sur un axe est sa propre coordonnée, au bit.
    #[test]
    fn a_l_angle_zero_c_est_un_chevauchement_droit() {
        let photo = Rect {
            x: 100.0,
            y: 100.0,
            w: 60.0,
            h: 40.0,
        };
        let droit = |a: &Rect, b: &Rect| {
            a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h
        };
        for i in 0..80 {
            for j in 0..80 {
                let r = Rect {
                    x: 80.0 + i as f64 * 1.25,
                    y: 80.0 + j as f64 * 1.0,
                    w: 21.0,
                    h: 13.0,
                };
                assert_eq!(
                    recouvre(&r, 0.0, &photo, 0.0),
                    droit(&r, &photo),
                    "{r:?} contre {photo:?}"
                );
            }
        }
    }

    /// T-s2 : la légende de chapitre se dessine dans la face des titres, donc son
    /// encre se mesure dedans ; sans face des titres, la scène est celle d'avant.
    #[test]
    fn la_legende_de_chapitre_se_mesure_dans_la_face_des_titres() {
        let g = geom();
        let mut s = spread("duo", 2);
        s.caption = Some("Corse, 2013".into());
        let large = |t: &str, pt: f64| regle(t, pt) * 2.0;
        let chapitre = |scene: &Scene| {
            scene
                .objects
                .iter()
                .find(|o| matches!(o.role, Role::ChapterCaption { .. }))
                .map(|o| o.rect)
                .unwrap()
        };
        let sans = Scene::of_avec(&s, &g, &regle, &sans_face_d_objet);
        let delegue = Scene::of_avec_legendes(&s, &g, &regle, &sans_face_d_objet, None, None);
        assert_eq!(chapitre(&sans).w, chapitre(&delegue).w);
        let avec = Scene::of_avec_legendes(&s, &g, &regle, &sans_face_d_objet, Some(&large), None);
        assert!((chapitre(&avec).w - 2.0 * chapitre(&sans).w).abs() < 1e-9);
        // Le reste de la scène ne bouge pas.
        assert_eq!(avec.objects.len(), sans.objects.len());
    }

    /// Une légende agrandie, partout où le catalogue peut en poser une : jamais
    /// plus petite que la normale, jamais sur une photo ou un texte que la
    /// normale ne touche pas, jamais sous la bande sûre. Et la normale est la
    /// scène d'avant.
    #[test]
    fn une_legende_agrandie_ne_touche_rien_de_plus() {
        let courte = "Calvi au soir";
        let longue = "Le marché de Bastia, un samedi matin, avant que la pluie ne vide la place";
        let (mut agrandies, mut total) = (0, 0);
        for (w, h) in [
            (210.0, 210.0),
            (148.0, 210.0),
            (297.0, 210.0),
            (300.0, 300.0),
        ] {
            let a = crate::model::Album::new("t", std::path::Path::new("."), Size { w, h });
            let normale = pdf::geometry(&a);
            for spec in gabarit::offerts() {
                let (nom, n) = (spec.nom, spec.capacite);
                for (texte, chapitre) in [(courte, "Corse, 2013"), (longue, longue)] {
                    let mut s = spread(nom, n);
                    s.caption = Some(chapitre.into());
                    for slot in &mut s.slots {
                        slot.caption = Some(texte.into());
                    }
                    let avant = Scene::of_avec(&s, &normale, &regle, &sans_face_d_objet);
                    for taille in [TailleLegendes::Grande, TailleLegendes::TresGrande] {
                        let legendes = taille.corps();
                        let g = SpreadGeometry {
                            legendes,
                            ..normale
                        };
                        let apres = Scene::of_avec(&s, &g, &regle, &sans_face_d_objet);
                        assert_eq!(avant.objects.len(), apres.objects.len());
                        for (i, (o, p)) in avant.objects.iter().zip(&apres.objects).enumerate() {
                            let (x, y) = match (&o.role, &p.role) {
                                (
                                    Role::PhotoCaption { size_pt: x, .. },
                                    Role::PhotoCaption { size_pt: y, .. },
                                )
                                | (
                                    Role::ChapterCaption { size_pt: x, .. },
                                    Role::ChapterCaption { size_pt: y, .. },
                                ) => (x, y),
                                _ => {
                                    assert_eq!(o.rect.y.to_bits(), p.rect.y.to_bits());
                                    continue;
                                }
                            };
                            total += 1;
                            agrandies += usize::from(y > x);
                            assert!(*y >= x - 1e-9, "{nom} {w}x{h} : {y} sous {x}");
                            let bas = g.bleed + LEGENDE_COUPE_MM;
                            assert!(p.rect.y >= bas || y == x, "{nom} : trop près de la coupe");
                            for (j, q) in apres.objects.iter().enumerate().take(i) {
                                assert!(
                                    !pdf::overlaps(&q.rect, &p.rect)
                                        || pdf::overlaps(&avant.objects[j].rect, &o.rect)
                                        || y == x,
                                    "{nom} {w}x{h} {legendes:?} : {i} touche {j}"
                                );
                            }
                        }
                    }
                }
            }
        }
        // Le réglage sert : la grande majorité des légendes grandit vraiment.
        assert!(agrandies * 10 >= total * 5, "{agrandies} sur {total}");
        println!("{agrandies} sur {total}");
    }

    /// La face des légendes mesure celles des photos, et elles seules.
    #[test]
    fn la_face_des_legendes_mesure_celles_des_photos() {
        let g = geom();
        let mut s = spread("duo", 2);
        s.slots[0].caption = Some("Calvi".into());
        s.caption = Some("Corse".into());
        let double = |t: &str, pt: f64| regle(t, pt) * 2.0;
        let sans = Scene::of_avec(&s, &g, &regle, &sans_face_d_objet);
        let avec = Scene::of_avec_legendes(&s, &g, &regle, &sans_face_d_objet, None, Some(&double));
        for (o, p) in sans.objects.iter().zip(&avec.objects) {
            let fois = if matches!(o.role, Role::PhotoCaption { .. }) {
                2.0
            } else {
                1.0
            };
            assert!((p.rect.w - fois * o.rect.w).abs() < 1e-9);
        }
    }

    /// A free object is stored, so it is the one thing on the scene that no
    /// template produced — and it prints over everything the template did.
    #[test]
    fn un_objet_libre_est_au_dessus_de_tout() {
        let g = geom();
        let mut s = spread("duo", 2);
        s.caption = Some("Corse, 2013".into());
        s.objets = vec![bloc("un mot", 40.0, 20.0), bloc("un autre", 40.0, 20.0)];
        let scene = Scene::of_avec(&s, &g, &regle, &sans_face_d_objet);
        let roles: Vec<&str> = scene
            .objects
            .iter()
            .map(|o| match o.role {
                Role::Photo { .. } => "photo",
                Role::PhotoCaption { .. } => "legende_photo",
                Role::ChapterCaption { .. } => "legende_chapitre",
                Role::Text { .. } => "texte",
                Role::FreeText { .. } => "libre",
                Role::Ornement { .. } => "ornement",
                Role::Sticker { .. } => "sticker",
                Role::Forme { .. } => "forme",
                Role::Carte { .. } => "carte",
            })
            .collect();
        assert_eq!(
            roles,
            ["photo", "photo", "legende_chapitre", "libre", "libre"]
        );
        // Their order among themselves is their depth, and their index into
        // `spread.objets` is what the editor sends an edit back to.
        let index: Vec<usize> = scene
            .objects
            .iter()
            .filter_map(|o| match o.role {
                Role::FreeText { index, .. } => Some(index),
                _ => None,
            })
            .collect();
        assert_eq!(index, [0, 1]);
        // The reading order does not stop at the template either.
        let lecture: Vec<usize> = scene.objects.iter().map(|o| o.reading).collect();
        assert_eq!(lecture, [0, 1, 2, 3, 4]);
    }

    /// A box has a width, and a width is what a box means: the block wraps at
    /// word boundaries, in the face the album is set in.
    #[test]
    fn le_bloc_libre_revient_a_la_ligne_dans_sa_boite() {
        let g = geom();
        let mut s = spread("duo", 2);
        // Six characters cost 12 mm at 10 pt under `regle`; a 30 mm box holds
        // "un deux" (7 chars, 14 mm) but not "un deux trois".
        s.objets = vec![bloc("un deux trois quatre", 30.0, 40.0)];
        let scene = Scene::of_avec(&s, &g, &regle, &sans_face_d_objet);
        let Role::FreeText {
            lines,
            overflow,
            trop_large,
            ..
        } = &scene.objects[2].role
        else {
            panic!("attendu un objet libre");
        };
        assert!(lines.len() > 1, "rien n'a été replié");
        for l in lines {
            assert!(
                regle(&l.text, 10.0) <= 30.0,
                "« {} » dépasse la boîte",
                l.text
            );
        }
        // Nothing was lost and nothing was invented: the words come back in
        // order, whole.
        let recolle = lines
            .iter()
            .map(|l| l.text.clone())
            .collect::<Vec<_>>()
            .join(" ");
        assert_eq!(recolle, "un deux trois quatre");
        assert!(!overflow, "quatre lignes tiennent dans 40 mm");
        assert!(!trop_large);
        // Each produced line takes its own turn downward.
        assert_eq!(lines[1].dy_mm, 5.0);
    }

    /// Un bloc qui porte sa propre police revient à la ligne dans **sa** face,
    /// pas dans celle du livre : mesuré dans l'une et dessiné dans l'autre, il
    /// déborderait de sa boîte au papier. Le bloc voisin, sans police, reste
    /// mesuré dans la face du livre, et `Scene::of` ignore toute face d'objet.
    #[test]
    fn un_bloc_se_mesure_dans_sa_propre_face() {
        let g = geom();
        let face = crate::font::Embarquee::incorporee().expect("face ouverte");
        let mut s = spread("duo", 2);
        let texte = "un deux trois quatre cinq six";
        let propre = Objet {
            police: Some(crate::model::Police {
                fichier: "objet-SourceSans3-Regular.ttf".into(),
                postscript: "SourceSans3-Regular".into(),
                nom: "Source Sans 3".into(),
            }),
            ..bloc(texte, 30.0, 40.0)
        };
        s.objets = vec![propre, bloc(texte, 30.0, 40.0)];
        let faces = |o: &Objet| o.police.as_ref().map(|_| face);
        let scene = Scene::of_avec(&s, &g, &regle, &faces);
        let lignes = |i: usize| match &scene.objects[i].role {
            Role::FreeText { lines, .. } => {
                lines.iter().map(|l| l.text.clone()).collect::<Vec<_>>()
            }
            _ => panic!("attendu un objet libre"),
        };
        for l in lignes(2) {
            assert!(
                face.largeur_mm(&l, 10.0) <= 30.0,
                "« {l} » mesurée hors de sa face"
            );
        }
        let dans_la_regle = replier(texte, 30.0, 10.0, &regle).0;
        assert_ne!(
            lignes(2),
            dans_la_regle,
            "la face du bloc et la règle coupent ailleurs"
        );
        assert_eq!(
            lignes(3),
            dans_la_regle,
            "le voisin reste dans la face du livre"
        );

        let sans = Scene::of_avec(&s, &g, &regle, &sans_face_d_objet);
        assert!(matches!(&sans.objects[2].role, Role::FreeText { lines, .. }
            if lines.iter().map(|l| l.text.clone()).collect::<Vec<_>>() == dans_la_regle));
    }

    /// Breaking a word is a decision about someone's language, and this engine
    /// does not take it. It says so instead.
    #[test]
    fn un_mot_plus_large_que_la_boite_est_signale_jamais_coupe() {
        let g = geom();
        let mut s = spread("duo", 2);
        s.objets = vec![bloc("court anticonstitutionnellement", 30.0, 40.0)];
        let scene = Scene::of_avec(&s, &g, &regle, &sans_face_d_objet);
        let Role::FreeText {
            lines, trop_large, ..
        } = &scene.objects[2].role
        else {
            panic!("attendu un objet libre");
        };
        assert!(trop_large, "le mot trop large n'est pas signalé");
        assert!(
            lines.iter().any(|l| l.text == "anticonstitutionnellement"),
            "le mot a été coupé : {lines:?}"
        );
    }

    /// What does not fit runs past the bottom edge, out loud. The block is
    /// never shortened: the reader decides what to do about it.
    #[test]
    fn le_debordement_se_mesure_en_hauteur() {
        let g = geom();
        let mut s = spread("duo", 2);
        let tient = Scene::of_avec(
            &{
                let mut s = s.clone();
                s.objets = vec![bloc("un\ndeux", 40.0, 20.0)];
                s
            },
            &g,
            &regle,
            &sans_face_d_objet,
        );
        let Role::FreeText { overflow, .. } = tient.objects[2].role else {
            panic!()
        };
        assert!(!overflow, "deux lignes tiennent dans 20 mm");

        s.objets = vec![bloc("un\ndeux\ntrois\nquatre\ncinq", 40.0, 20.0)];
        let deborde = Scene::of_avec(&s, &g, &regle, &sans_face_d_objet);
        let Role::FreeText {
            overflow, lines, ..
        } = &deborde.objects[2].role
        else {
            panic!()
        };
        assert!(overflow, "cinq lignes ne tiennent pas dans 20 mm");
        assert_eq!(lines.len(), 5, "et rien n'a été retiré pour autant");
    }

    /// The blank line of a stored text is spacing. A text page drops it and
    /// counts its leading off the typed index; a wrapped block cannot, so it
    /// keeps the line — and the two conventions are tested side by side so
    /// nobody unifies them by accident.
    #[test]
    fn la_ligne_vide_d_un_bloc_libre_garde_son_tour() {
        let g = geom();
        let mut s = spread("duo", 2);
        s.objets = vec![bloc("un\n\ntrois", 40.0, 40.0)];
        let scene = Scene::of_avec(&s, &g, &regle, &sans_face_d_objet);
        let Role::FreeText { lines, .. } = &scene.objects[2].role else {
            panic!()
        };
        assert_eq!(lines.len(), 3, "la ligne vide est là, pour espacer");
        assert_eq!(lines[1].text, "");
        assert_eq!(
            lines[2].dy_mm, 10.0,
            "la troisième ligne est au troisième cran"
        );
    }

    /// The alignment is computed once, here, so the emitter and the two
    /// renderers cannot each centre a line differently.
    #[test]
    fn l_alignement_est_un_decalage_calcule_une_fois() {
        let g = geom();
        let mut s = spread("duo", 2);
        let pose = |a: Alignement| {
            let mut o = bloc("abc", 40.0, 20.0);
            let Contenu::Texte { alignement, .. } = &mut o.contenu else {
                unreachable!()
            };
            *alignement = a;
            o
        };
        // "abc" is 6 mm wide at 10 pt: 34 mm of room in a 40 mm box.
        s.objets = vec![
            pose(Alignement::Gauche),
            pose(Alignement::Centre),
            pose(Alignement::Droite),
        ];
        let scene = Scene::of_avec(&s, &g, &regle, &sans_face_d_objet);
        let dx: Vec<f64> = scene
            .objects
            .iter()
            .filter_map(|o| match &o.role {
                Role::FreeText { lines, .. } => Some(lines[0].dx_mm),
                _ => None,
            })
            .collect();
        assert_eq!(dx, [0.0, 17.0, 34.0]);
    }

    /// The angle reaches the scene from the stored object, and the object's
    /// rectangle is the box the reader drew — not the ink, which is what the
    /// three text *pages* carry. The two conventions are different on purpose.
    #[test]
    fn l_objet_libre_porte_sa_boite_et_son_angle() {
        let g = geom();
        let mut s = spread("duo", 2);
        let mut o = bloc("un", 40.0, 20.0);
        o.angle = 30.0;
        s.objets = vec![o];
        let scene = Scene::of_avec(&s, &g, &regle, &sans_face_d_objet);
        let libre = &scene.objects[2];
        assert_eq!(libre.angle, 30.0);
        assert_eq!(libre.rect.w, 40.0);
        assert_eq!(libre.rect.h, 20.0);
        // And the closest thing to the guillotine now answers about it.
        let (at, _) = scene.closest_to_trim(&g).unwrap();
        assert!(at < scene.objects.len());
    }

    /// An absent leading is the natural leading of the size, said in one
    /// place so the emitter and the renderers cannot each pick their own.
    #[test]
    fn l_interligne_absent_est_celui_de_la_taille() {
        let mut o = bloc("un", 40.0, 20.0);
        let Contenu::Texte { interligne_mm, .. } = &mut o.contenu else {
            unreachable!()
        };
        *interligne_mm = None;
        assert!((o.interligne() - 10.0 / (72.0 / 25.4) * 1.35).abs() < 1e-12);
    }

    /// La frise relie ses six photos dans l'ordre des cases, sur une seule
    /// page, et se tait quand toutes portent un habit.
    #[test]
    fn le_pointille_suit_l_ordre_des_photos_et_ne_passe_pas_le_pli() {
        let g = geom();
        for sp in gabarit::offerts() {
            let mut s = spread(sp.nom, sp.capacite);
            let scene = Scene::of(&s, &g);
            let Some(page) = gabarit::frise(sp) else {
                assert!(scene.fil.is_empty(), "{}", sp.nom);
                continue;
            };
            assert_eq!(scene.fil.len(), 6, "{}", sp.nom);
            let gauche = scene.fil[0].x < g.media_w / 2.0;
            assert!(
                scene.fil.iter().all(|p| (p.x < g.media_w / 2.0) == gauche),
                "{} franchit le pli",
                sp.nom
            );
            // De gauche à droite, puis de haut en bas.
            for w in scene.fil.windows(2) {
                assert!(
                    w[1].x > w[0].x + 1.0 || w[1].y < w[0].y - 1.0,
                    "{} : {w:?}",
                    sp.nom
                );
            }
            // Une photo déplacée à la main emmène son point.
            s.slots[page.start].cadre = Some([0.0, 0.0, 0.5, 0.5]);
            let bouge = Scene::of(&s, &g).fil;
            assert_ne!(bouge[0].x, scene.fil[0].x);
            assert_eq!(bouge[1].x, scene.fil[1].x);
            for sl in &mut s.slots[page.clone()] {
                sl.habit = Some(crate::habit::Habit::default());
            }
            assert!(Scene::of(&s, &g).fil.is_empty(), "{}", sp.nom);
            s.slots[page.start].habit = None;
            assert_eq!(Scene::of(&s, &g).fil.len(), 6);
        }
    }
}
