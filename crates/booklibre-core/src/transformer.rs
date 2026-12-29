//! « Transformer cette page » : des variantes façon scrapbooking d'une planche.
//!
//! Une transformation n'invente aucune disposition. Elle garde le gabarit, les
//! photos, leur page, les légendes et les objets posés à la main, et n'écrit
//! que des places ([`Slot::cadre`](crate::model::Slot)), des habits
//! ([`crate::habit`]), un fond et quelques objets ajoutés à la fin.
//!
//! **Des règles et une graine, aucune IA.** Chaque page est essayée des
//! centaines de fois, seule, puisque rien ne traverse le pli. Un essai qui
//! coupe ou couvre un visage, imprime trop gros, cache trop une photo ou touche
//! un texte est refusé ; les autres se notent, et les meilleurs qui ne se
//! ressemblent pas restent. Même planche, même graine : mêmes variantes.

use crate::audit::{self, PhotoInfo};
use crate::contour::Contour;
use crate::gabarit::Case;
use crate::habit::Habit;
use crate::model::{Album, Contenu, Objet, Police, Spread};
use crate::pdf::{self, Point, Rect, SpreadGeometry};
use crate::scene::{self, centre, tourner, Role, Scene};
use std::collections::HashMap;

/// Au-delà, chaque photo devient une vignette.
pub const PHOTOS_MAX: usize = 8;
/// Le petit côté d'une photo transformée ne descend pas plus bas.
const COTE_MIN_MM: f64 = 36.0;
/// La part d'une photo que ses voisines ont le droit de cacher.
const CACHE_MAX: f64 = 0.18;
/// Une forme garde au moins cette part de sa photo, recadrage et contour
/// compris. Entre le rond d'une photo 3:2 (0,52, un toit coupé des deux côtés)
/// et celui d'une 4:3 (0,59). Mesuré sur 38 albums : jusqu'à 0,75, aucune
/// planche n'y perd ses variantes.
const GARDE_MIN: f64 = 0.55;
/// Un tirage garde presque toute la sienne.
const RAPPORT_TIRAGE: f64 = 1.2;
/// Une forme posée à la main garde au moins cette part de ce qu'on en voyait.
const FORME_VUE_MIN: f64 = 0.35;
/// Sous cette part de la page, un petit objet ne suffit pas à l'occuper.
const PAGE_OCCUPEE: f64 = 0.03;
/// Le blanc laissé autour d'un texte.
const AIR_MM: f64 = 3.0;
const VARIANTES_MAX: usize = 24;
const ESSAIS: usize = 700;
const CRAN: usize = 14;
/// Les adhésifs du pack, tous au même rapport.
const ADHESIF_RAPPORT: f64 = 4.0;
const ENCRE_CLAIRE: &str = "#ffffff";
const ENCRE_SOMBRE: &str = "#2b2a28";

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Style {
    Tirages,
    Formes,
}

/// Pourquoi une planche n'a pas de variante. L'écran le dit, il ne se tait pas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Refus {
    SansPhoto,
    TropDePhotos,
    /// Aucun essai n'a passé le jugement.
    AucuneVariante,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct Variante {
    pub style: Style,
    pub spread: Spread,
    /// Les objets de rang `ajouts..` viennent de la transformation.
    pub ajouts: usize,
}

struct Palette {
    fond: &'static str,
    aplats: [&'static str; 3],
    adhesifs: [&'static str; 3],
}

/// Choisies à la main. Un fond calme, trois aplats francs, trois adhésifs qui
/// se détachent du fond.
const PALETTES: [Palette; 8] = [
    Palette {
        fond: "#efe6d6",
        aplats: ["#d9785f", "#7fa99b", "#e9b44c"],
        adhesifs: ["jaune", "sauge", "terracotta"],
    },
    Palette {
        fond: "#f7f3ea",
        aplats: ["#d8492f", "#2f5d62", "#e9b44c"],
        adhesifs: ["bleu", "jaune", "terracotta"],
    },
    Palette {
        fond: "#dfe5da",
        aplats: ["#4f7264", "#d9785f", "#e9b44c"],
        adhesifs: ["terracotta", "kraft", "sauge"],
    },
    Palette {
        fond: "#f3dcd6",
        aplats: ["#b4534a", "#2f5d62", "#e9b44c"],
        adhesifs: ["sauge", "terracotta", "raye"],
    },
    Palette {
        fond: "#dde6ec",
        aplats: ["#2f5877", "#e9b44c", "#d9785f"],
        adhesifs: ["jaune", "raye", "terracotta"],
    },
    Palette {
        fond: "#2f5d62",
        aplats: ["#e9b44c", "#f3c9c4", "#d9785f"],
        adhesifs: ["jaune", "rose", "kraft"],
    },
    Palette {
        fond: "#27374d",
        aplats: ["#d9785f", "#e9b44c", "#dde6ec"],
        adhesifs: ["terracotta", "jaune", "raye"],
    },
    Palette {
        fond: "#dcc8a8",
        aplats: ["#2f5d62", "#b4534a", "#f7f3ea"],
        adhesifs: ["raye", "sauge", "pois"],
    },
];

/// Un tirage de nombres sans horloge ni bibliothèque : splitmix64.
struct Des(u64);

impl Des {
    fn suivant(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }
    fn part(&mut self) -> f64 {
        (self.suivant() >> 11) as f64 / (1u64 << 53) as f64
    }
    fn entre(&mut self, a: f64, b: f64) -> f64 {
        a + (b - a) * self.part()
    }
    fn rang(&mut self, n: usize) -> usize {
        (self.suivant() % n.max(1) as u64) as usize
    }
    fn pile(&mut self) -> bool {
        self.suivant() & 1 == 1
    }
}

/// Une photo à placer.
struct Photo<'a> {
    /// Son rang dans `spread.slots`.
    i: usize,
    info: &'a PhotoInfo,
    focal: [f64; 2],
    zoom: f64,
    /// La définition à tenir : celle du livre, ou celle d'avant si elle était
    /// déjà en dessous.
    ppi_min: f64,
    legende: bool,
}

/// Une photo placée.
#[derive(Clone)]
struct Pose {
    i: usize,
    case: Case,
    contour: Option<Contour>,
    focal: [f64; 2],
}

impl Pose {
    /// Le point est-il sur la photo ou sur son bord blanc ?
    fn couvre(&self, p: Point) -> bool {
        let r = &self.case.rect;
        let p = tourner(p, centre(r), -self.case.angle);
        let b = self.case.bord_mm;
        match self.contour {
            Some(c) => c.contient(r, p, b),
            None => {
                p.x >= r.x - b && p.x <= r.x + r.w + b && p.y >= r.y - b && p.y <= r.y + r.h + b
            }
        }
    }
    /// Le point `(u, v)` de la fenêtre, `v` depuis le haut, sur la page.
    fn point(&self, u: f64, v: f64) -> Point {
        let r = &self.case.rect;
        let p = Point {
            x: r.x + u * r.w,
            y: r.y + (1.0 - v) * r.h,
        };
        tourner(p, centre(r), self.case.angle)
    }
    fn aire(&self) -> i64 {
        (self.case.rect.w * self.case.rect.h * 100.0).round() as i64
    }
}

/// Une page composée et jugée.
#[derive(Clone)]
struct Page {
    poses: Vec<Pose>,
    /// L'aplat, sa forme, et le rang de sa couleur dans la palette.
    aplat: Option<(Rect, Contour, usize)>,
    /// Les adhésifs : boîte droite, angle, rang dans la palette.
    adhesifs: Vec<(Rect, f64, usize)>,
    note: f64,
}

fn arrondi(v: f64, pas: f64) -> f64 {
    (v / pas).round() * pas
}

fn dedans(e: &Rect, r: &Rect) -> bool {
    e.x >= r.x - 1e-6
        && e.y >= r.y - 1e-6
        && e.x + e.w <= r.x + r.w + 1e-6
        && e.y + e.h <= r.y + r.h + 1e-6
}

/// Coupe `r` en `n` cellules inégales, séparées de `blanc`.
fn decouper(r: Rect, n: usize, blanc: f64, des: &mut Des, out: &mut Vec<Rect>) {
    if n <= 1 {
        out.push(r);
        return;
    }
    let k = 1 + des.rang(n - 1);
    let f = (k as f64 / n as f64 + des.entre(-0.13, 0.13)).clamp(0.24, 0.76);
    let debout = if des.part() < 0.75 {
        r.w >= r.h
    } else {
        r.w < r.h
    };
    // En ordre de lecture : la gauche ou le haut d'abord.
    let (a, b) = if debout {
        let w = (r.w - blanc) * f;
        (
            Rect { w, ..r },
            Rect {
                x: r.x + w + blanc,
                w: r.w - blanc - w,
                ..r
            },
        )
    } else {
        let h = (r.h - blanc) * f;
        (
            Rect {
                y: r.y + r.h - h,
                h,
                ..r
            },
            Rect {
                h: r.h - blanc - h,
                ..r
            },
        )
    };
    decouper(a, k, blanc, des, out);
    decouper(b, n - k, blanc, des, out);
}

/// Quelle photo prend quelle cellule : l'ordre de lecture, sauf si ranger par
/// forme rogne nettement moins.
fn servir(cellules: &[Rect], photos: &[Photo]) -> Vec<usize> {
    let lecture: Vec<usize> = (0..photos.len()).collect();
    let rapport = |k: usize| photos[k].info.w / photos[k].info.h;
    let forme = |c: usize| cellules[c].w / cellules[c].h;
    let mut par_forme: Vec<usize> = lecture.clone();
    par_forme.sort_by(|&a, &b| forme(a).total_cmp(&forme(b)));
    let mut par_rapport: Vec<usize> = lecture.clone();
    par_rapport.sort_by(|&a, &b| rapport(a).total_cmp(&rapport(b)));
    let mut range = lecture.clone();
    for (c, p) in par_forme.into_iter().zip(par_rapport) {
        range[c] = p;
    }
    let cout = |choix: &[usize]| -> f64 {
        choix
            .iter()
            .enumerate()
            .map(|(c, &p)| (forme(c) / rapport(p)).ln().abs())
            .sum()
    };
    if cout(&range) + 0.25 < cout(&lecture) {
        range
    } else {
        lecture
    }
}

/// Le point de la photo qui garde les visages dans la fenêtre, ou `None`.
fn viser(photo: &Photo, r: &Rect) -> Option<[f64; 2]> {
    let i = photo.info;
    let s = (r.w / i.w).max(r.h / i.h) * photo.zoom.max(1.0);
    let mut focal = photo.focal;
    for (axe, total, visible) in [(0, i.w, r.w / s), (1, i.h, r.h / s)] {
        // Un cheveu de plus que la marge : la place s'arrondit en s'écrivant,
        // et un visage posé pile dessus la perdrait.
        let air = 0.003 * visible;
        let visages = crate::layout::face_extent_dims(&i.faces, i.w, i.h, axe == 0)
            .map(|(a, b)| (a - air, b + air));
        let (point, ok) = crate::layout::safe_focal_axis(total, visible, visages, focal[axe]);
        if !ok {
            return None;
        }
        focal[axe] = point;
    }
    Some(focal)
}

/// Une photo seule tient-elle ? Taille, définition, visages.
fn poser(photo: &Photo, case: Case, contour: Option<Contour>, page: &Rect) -> Option<Pose> {
    let r = &case.rect;
    if r.w.min(r.h) < COTE_MIN_MM || !dedans(&case.emprise(), page) {
        return None;
    }
    let (w, h) = photo.info.orig;
    if crate::print::effective_ppi(r, w, h, photo.zoom) < photo.ppi_min {
        return None;
    }
    let focal = viser(photo, r)?;
    audit::face_cuts(
        r,
        photo.info.w,
        photo.info.h,
        focal,
        photo.zoom,
        &photo.info.faces,
        contour,
    )
    .is_empty()
    .then_some(Pose {
        i: photo.i,
        case,
        contour,
        focal,
    })
}

/// Les points des visages d'une photo placée, sur la page.
fn visages(pose: &Pose, photo: &Photo) -> Vec<Point> {
    let (iw, ih) = (photo.info.w, photo.info.h);
    let (x0, y0, vw, vh) = pdf::crop_window(&pose.case.rect, iw, ih, pose.focal, photo.zoom);
    let mut out = Vec::new();
    for b in photo
        .info
        .faces
        .iter()
        .filter(|b| b[2] >= audit::FACE_MIN_SHARE)
    {
        for (dx, dy) in (0..=4).flat_map(|a| (0..=4).map(move |b| (a, b))) {
            let u = ((b[0] + b[2] * f64::from(dx) / 4.0) * iw - x0) / vw;
            let v = ((b[1] + b[3] * f64::from(dy) / 4.0) * ih - y0) / vh;
            out.push(pose.point(u.clamp(0.0, 1.0), v.clamp(0.0, 1.0)));
        }
    }
    out
}

/// Les photos devant `poses[k]`, comme [`crate::cadre::ordre_de_peinture`].
fn devant(poses: &[Pose], k: usize) -> impl Iterator<Item = &Pose> {
    let (a, i) = (poses[k].aire(), poses[k].i);
    poses
        .iter()
        .filter(move |q| q.aire() < a || (q.aire() == a && q.i > i))
}

/// La part de chaque photo que les autres cachent. `None` : un visage couvert.
fn caches(poses: &[Pose], photos: &[Photo], mains: &[(Rect, f64)]) -> Option<Vec<f64>> {
    let mut parts = Vec::with_capacity(poses.len());
    for (k, pose) in poses.iter().enumerate() {
        let photo = photos.iter().find(|p| p.i == pose.i)?;
        if visages(pose, photo).iter().any(|&p| {
            devant(poses, k).any(|q| q.couvre(p)) || mains.iter().any(|(r, a)| sur(r, *a, p))
        }) {
            return None;
        }
        let (mut vus, mut caches) = (0usize, 0usize);
        for (a, b) in (0..CRAN).flat_map(|a| (0..CRAN).map(move |b| (a, b))) {
            let t = |v: usize| (v as f64 + 0.5) / CRAN as f64;
            let p = pose.point(t(a), t(b));
            if pose.couvre(p) {
                vus += 1;
                caches += usize::from(devant(poses, k).any(|q| q.couvre(p)));
            }
        }
        parts.push(caches as f64 / vus.max(1) as f64);
    }
    Some(parts)
}

/// Le point est-il dans cette boîte tournée ?
fn sur(r: &Rect, angle: f64, p: Point) -> bool {
    let p = tourner(p, centre(r), -angle);
    p.x >= r.x && p.x <= r.x + r.w && p.y >= r.y && p.y <= r.y + r.h
}

/// Un adhésif se lit quand il tient une seule photo : une partie dessus, une
/// partie sur le papier, et rien sur une voisine.
fn tient_sa_photo(r: &Rect, angle: f64, k: usize, poses: &[Pose]) -> bool {
    let o = centre(r);
    let mut dessus = 0;
    for (a, b) in (0..9).flat_map(|a| (0..3).map(move |b| (a, b))) {
        let p = Point {
            x: r.x + r.w * f64::from(a) / 8.0,
            y: r.y + r.h * f64::from(b) / 2.0,
        };
        let p = tourner(p, o, angle);
        if poses.iter().enumerate().any(|(j, q)| j != k && q.couvre(p)) {
            return false;
        }
        dessus += usize::from(poses[k].couvre(p));
    }
    // Sur 27 points.
    (8..=21).contains(&dessus)
}

/// La part de `zone` couverte, et l'écart du centre de l'encre au sien.
fn remplissage(zone: &Rect, poses: &[Pose], aplat: Option<&Rect>) -> (f64, f64) {
    let (mut n, mut sx, mut sy) = (0.0, 0.0, 0.0);
    for (a, b) in (0..24).flat_map(|a| (0..24).map(move |b| (a, b))) {
        let (u, v) = ((f64::from(a) + 0.5) / 24.0, (f64::from(b) + 0.5) / 24.0);
        let p = Point {
            x: zone.x + u * zone.w,
            y: zone.y + v * zone.h,
        };
        if poses.iter().any(|q| q.couvre(p)) || aplat.is_some_and(|r| sur(r, 0.0, p)) {
            n += 1.0;
            sx += u - 0.5;
            sy += v - 0.5;
        }
    }
    let ecart = if n > 0.0 { (sx / n).hypot(sy / n) } else { 1.0 };
    (n / 576.0, ecart)
}

/// Le contexte d'une page.
struct Atelier<'a> {
    photos: Vec<Photo<'a>>,
    /// Où les photos ont le droit d'être, textes ôtés.
    zone: Rect,
    /// Les stickers et ornements posés à la main : devant tout.
    mains: Vec<(Rect, f64)>,
    /// Les formes posées à la main, sous les photos.
    formes_main: &'a [FormeMain],
    page_w: f64,
    blanc: f64,
}

/// Une forme posée à la main, et la part de son encre à laisser voir.
#[derive(Clone)]
struct FormeMain {
    rect: Rect,
    angle: f64,
    contour: Option<Contour>,
    min: f64,
}

impl FormeMain {
    /// La part de son encre qu'aucune photo ne cache. Dans son contour : les
    /// coins vides d'un rond ne se voient pas.
    fn part_vue(&self, poses: &[Pose]) -> f64 {
        const PAS: usize = 2 * CRAN;
        let r = &self.rect;
        let (mut encre, mut vue) = (0usize, 0usize);
        for (a, b) in (0..PAS).flat_map(|a| (0..PAS).map(move |b| (a, b))) {
            let t = |v: usize| (v as f64 + 0.5) / PAS as f64;
            let p = Point {
                x: r.x + t(a) * r.w,
                y: r.y + t(b) * r.h,
            };
            if self.contour.is_some_and(|c| !c.contient(r, p, 0.0)) {
                continue;
            }
            encre += 1;
            let p = tourner(p, centre(r), self.angle);
            vue += usize::from(!poses.iter().any(|q| q.couvre(p)));
        }
        vue as f64 / encre.max(1) as f64
    }
    fn se_voit(&self, poses: &[Pose]) -> bool {
        self.part_vue(poses) >= self.min
    }
}

impl Atelier<'_> {
    /// Ce que la main a posé sous les photos se voit encore, et aucun aplat
    /// ajouté ne passe dessus.
    fn formes_vues(&self, poses: &[Pose], aplat: Option<&Rect>) -> bool {
        self.formes_main.iter().all(|f| {
            f.se_voit(poses) && !aplat.is_some_and(|b| scene::recouvre(&f.rect, f.angle, b, 0.0))
        })
    }

    fn tirages(&self, g: &SpreadGeometry, des: &mut Des) -> Option<Page> {
        let n = self.photos.len();
        let bord_mm = arrondi(self.page_w * 0.02, 0.5);
        let mut cellules = Vec::with_capacity(n);
        decouper(self.zone, n, 0.0, des, &mut cellules);
        let legendes = self.photos.iter().any(|p| p.legende);
        let mut signe = if des.pile() { 1.0 } else { -1.0 };
        let mut poses = Vec::with_capacity(n);
        for (c, k) in servir(&cellules, &self.photos).into_iter().enumerate() {
            let (cell, photo) = (cellules[c], &self.photos[k]);
            let natif = photo.info.w / photo.info.h;
            let rapport = (cell.w / cell.h).clamp(natif / RAPPORT_TIRAGE, natif * RAPPORT_TIRAGE);
            let gonfle = match (n, legendes) {
                (1, _) => des.entre(0.9, 1.0),
                (_, true) => des.entre(0.82, 0.96),
                _ => des.entre(1.0, 1.32),
            };
            let angle = signe * arrondi(des.entre(1.5, if n == 1 { 3.5 } else { 6.0 }), 0.5);
            signe = -signe;
            let (sin, cos) = {
                let (s, c) = angle.to_radians().sin_cos();
                (s.abs(), c.abs())
            };
            let marge = 2.0 * bord_mm * (sin + cos);
            let (lw, lh) = (
                (cell.w * gonfle).min(self.zone.w) - marge,
                (cell.h * gonfle).min(self.zone.h) - marge,
            );
            let h = (lw / (rapport * cos + sin)).min(lh / (rapport * sin + cos));
            let (w, h) = (arrondi(h * rapport, 0.1), arrondi(h, 0.1));
            let (bw, bh) = (w * cos + h * sin + marge, w * sin + h * cos + marge);
            let o = centre(&cell);
            let jeu = self.page_w * 0.03;
            let tenir = |c: f64, b: f64, d: f64, t: f64| {
                let (min, max) = (d + b / 2.0 + 0.05, d + t - b / 2.0 - 0.05);
                (min <= max).then(|| c.clamp(min, max))
            };
            let x = tenir(o.x + des.entre(-jeu, jeu), bw, self.zone.x, self.zone.w)?;
            let y = tenir(o.y + des.entre(-jeu, jeu), bh, self.zone.y, self.zone.h)?;
            let case = Case {
                rect: Rect {
                    x: x - w / 2.0,
                    y: y - h / 2.0,
                    w,
                    h,
                },
                angle,
                bord_mm,
            };
            poses.push(poser(photo, case, None, &self.zone)?);
        }
        let parts = caches(&poses, &self.photos, &self.mains)?;
        let pire = parts.iter().copied().fold(0.0, f64::max);
        if pire > CACHE_MAX || !self.formes_vues(&poses, None) {
            return None;
        }
        let (plein, ecart) = remplissage(&self.zone, &poses, None);
        let aires = poses.iter().map(|p| p.aire() as f64);
        let (min, max) = aires.fold((f64::MAX, 0.0_f64), |(a, b), v| (a.min(v), b.max(v)));
        let mut note = plein - 0.8 * ecart - 0.8 * pire;
        if n > 1 {
            // Des tirages posés les uns sur les autres, et un qui domine.
            note += 0.10 * (parts.iter().sum::<f64>() / 0.08).min(1.0);
            note += 0.08 * (max / min - 1.0).min(1.0) - 0.1 * (max / min - 3.0).max(0.0);
        }
        let adhesifs = self.adhesifs(&poses, g, des);
        note += 0.03 * adhesifs.len().min(2) as f64;
        Some(Page {
            poses,
            aplat: None,
            adhesifs,
            note,
        })
    }

    /// Un adhésif au bord haut de certains tirages : ni sur un visage, ni sur
    /// un voisin, ni sur un texte, ni près de la coupe ou du pli.
    fn adhesifs(
        &self,
        poses: &[Pose],
        g: &SpreadGeometry,
        des: &mut Des,
    ) -> Vec<(Rect, f64, usize)> {
        let mut out: Vec<(Rect, f64, usize)> = Vec::new();
        let visages: Vec<Point> = poses
            .iter()
            .zip(
                poses
                    .iter()
                    .filter_map(|q| self.photos.iter().find(|p| p.i == q.i)),
            )
            .flat_map(|(q, p)| visages(q, p))
            .collect();
        let teinte = des.rang(3);
        for (k, pose) in poses.iter().enumerate() {
            if out.len() >= 3 {
                break;
            }
            let seule = poses.len() == 1;
            // Seule, un par coin ; à plusieurs, la première place qui se lit.
            for essai in 0..if seule { 2 } else { 6 } {
                let w = arrondi(self.page_w * des.entre(0.13, 0.18), 0.5);
                let h = w / ADHESIF_RAPPORT;
                let (c, b) = (&pose.case, pose.case.bord_mm);
                // Au milieu, ou en travers d'un coin.
                let coin = seule || des.part() < 0.35;
                let gauche = if seule { essai == 0 } else { des.pile() };
                let (u, tour) = match (coin, gauche) {
                    (true, true) => (0.03, 42.0),
                    (true, false) => (0.97, -42.0),
                    _ => (des.entre(0.25, 0.75), des.entre(-9.0, 9.0)),
                };
                let a = tourner(
                    Point {
                        x: c.rect.x + u * c.rect.w,
                        y: c.rect.y + c.rect.h + b * if coin { 0.2 } else { 0.6 },
                    },
                    centre(&c.rect),
                    c.angle,
                );
                let r = Rect {
                    x: arrondi(a.x - w / 2.0, 0.1),
                    y: arrondi(a.y - h / 2.0, 0.1),
                    w,
                    h,
                };
                let angle = arrondi(c.angle + tour, 0.5);
                let e = scene::emprise(&r, angle, 1.0);
                let libre = !scene::hors_marge(&r, angle, g)
                    && !scene::traverse_le_pli(&e, 0.0, g)
                    && (e.y + e.h <= self.zone.y + self.zone.h
                        || self.zone.y + self.zone.h >= g.media_h - g.margin - 1e-6)
                    && !visages.iter().any(|&p| sur(&r, angle, p))
                    && tient_sa_photo(&r, angle, k, poses)
                    && !self
                        .mains
                        .iter()
                        .any(|(m, a)| scene::recouvre(m, *a, &r, angle))
                    && !out
                        .iter()
                        .any(|(q, qa, _)| scene::recouvre(q, *qa, &r, angle));
                if libre {
                    out.push((r, angle, (teinte + out.len()) % 3));
                    if !seule {
                        break;
                    }
                }
            }
        }
        out
    }

    fn formes(&self, des: &mut Des) -> Option<Page> {
        let n = self.photos.len();
        let avec_aplat = n <= 3 && des.part() < 0.6;
        let mut cellules = Vec::with_capacity(n + 1);
        decouper(
            self.zone,
            n + usize::from(avec_aplat),
            self.blanc,
            des,
            &mut cellules,
        );
        let mut pris: Vec<Contour> = Vec::new();
        let mut aplat = None;
        if avec_aplat {
            let k = (0..cellules.len()).min_by(|&a, &b| {
                (cellules[a].w * cellules[a].h).total_cmp(&(cellules[b].w * cellules[b].h))
            })?;
            let r = cellules.remove(k);
            let part = r.w * r.h / (self.zone.w * self.zone.h);
            if part > if n == 1 { 0.34 } else { 0.24 } || r.w.min(r.h) < 24.0 {
                return None;
            }
            let (r, c) = former(r, &pris, des)?;
            pris.push(c);
            aplat = Some((r, c, des.rang(3)));
        }
        if self.photos.iter().any(|p| p.legende) {
            // La ligne sous la photo, prise sur la cellule.
            for c in &mut cellules {
                if c.y > self.zone.y + 1.0 {
                    let h = (AIR_MM + 3.0).min(c.h / 3.0);
                    c.y += h;
                    c.h -= h;
                }
            }
        }
        let mut poses = Vec::with_capacity(n);
        let (mut garde, mut pire) = (0.0, 1.0_f64);
        for (c, k) in servir(&cellules, &self.photos).into_iter().enumerate() {
            let photo = &self.photos[k];
            let natif = photo.info.w / photo.info.h;
            let (rect, contour, part) = vetir(cellules[c], natif, &pris, des)?;
            pris.push(contour);
            garde += part / n as f64;
            pire = pire.min(part);
            let case = Case {
                rect,
                angle: 0.0,
                bord_mm: 0.0,
            };
            poses.push(poser(photo, case, Some(contour), &self.zone)?);
        }
        caches(&poses, &self.photos, &self.mains)?;
        if !self.formes_vues(&poses, aplat.as_ref().map(|a| &a.0)) {
            return None;
        }
        let (plein, ecart) = remplissage(&self.zone, &poses, aplat.as_ref().map(|a| &a.0));
        let aires = poses.iter().map(|p| p.aire() as f64);
        let (min, max) = aires.fold((f64::MAX, 0.0_f64), |(a, b), v| (a.min(v), b.max(v)));
        // Le quart de rond remplit le mieux sa case : sans ce contrepoids, il
        // serait partout.
        let mut familles: Vec<u8> = pris.iter().map(|c| famille(*c)).collect();
        let coins = familles.iter().filter(|f| **f == COIN).count() as f64;
        familles.sort_unstable();
        familles.dedup();
        let variete = familles.len() as f64 / pris.len() as f64;
        let note = 0.7 * plein + 0.4 * garde + 0.3 * pire - 0.5 * ecart + 0.25 * variete
            - 0.35 * coins / pris.len() as f64
            + 0.06 * f64::from(u8::from(aplat.is_some()))
            - 0.1 * (max / min - 3.0).max(0.0);
        Some(Page {
            poses,
            aplat,
            adhesifs: Vec::new(),
            note,
        })
    }
}

/// La famille d'un contour : deux coins sont la même idée, deux arches aussi.
const COIN: u8 = 4;

fn famille(c: Contour) -> u8 {
    match c {
        Contour::Arche => 0,
        Contour::ArcheBas => 1,
        Contour::Rond => 2,
        Contour::Pilule => 3,
        _ => COIN,
    }
}

/// Les proportions qui vont à un contour, `l / h`, pour une photo de rapport
/// `natif`.
fn plage(c: Contour, natif: f64) -> (f64, f64) {
    match c {
        Contour::Rond => (1.0, 1.0),
        Contour::Arche | Contour::ArcheBas => (0.6, 1.25),
        Contour::Pilule if natif >= 1.0 => (1.5, 2.6),
        Contour::Pilule => (0.38, 0.67),
        _ => (0.5, 2.0),
    }
}

/// La forme d'une photo dans sa cellule : la fenêtre part des proportions de la
/// photo, cède un peu à celles de la cellule, et le contour qui garde le plus de
/// photo sort le plus souvent. Rend aussi la part de photo gardée.
fn vetir(r: Rect, natif: f64, pris: &[Contour], des: &mut Des) -> Option<(Rect, Contour, f64)> {
    let cede = des.entre(0.0, 0.6);
    // Sans `powf`, dont le dernier bit change d'un système à l'autre.
    let voulu = natif + (r.w / r.h - natif) * cede;
    let fois = |c: Contour| pris.iter().filter(|p| famille(**p) == famille(c)).count();
    let mut choix: Vec<(Rect, Contour, f64)> = Contour::TOUS
        .into_iter()
        .filter(|c| !pris.contains(c))
        .filter_map(|c| {
            let (min, max) = plage(c, natif);
            let a = voulu.clamp(min, max);
            let w = r.w.min(r.h * a);
            let h = w / a;
            let garde = (a / natif).min(natif / a) * c.part(w, h);
            let o = centre(&r);
            let rect = Rect {
                x: o.x - w / 2.0,
                y: o.y - h / 2.0,
                w,
                h,
            };
            (garde >= GARDE_MIN).then_some((rect, c, garde))
        })
        .collect();
    // Six photos sur une page pour cinq familles : la moins vue passe.
    let moins = choix.iter().map(|c| fois(c.1)).min()?;
    choix.retain(|c| fois(c.1) == moins);
    // Les quatre coins comptent pour un, et les deux arches aussi.
    let poids: Vec<f64> = choix
        .iter()
        .map(|c| {
            let freres = choix
                .iter()
                .filter(|d| famille(d.1) == famille(c.1))
                .count();
            c.2 * c.2 * c.2 / freres as f64
        })
        .collect();
    let mut reste = des.part() * poids.iter().sum::<f64>();
    let k = poids.iter().position(|p| {
        reste -= p;
        reste <= 0.0
    });
    choix.get(k.unwrap_or(choix.len() - 1)).copied()
}

/// Un contour qui va à la cellule d'un aplat.
fn former(r: Rect, pris: &[Contour], des: &mut Des) -> Option<(Rect, Contour)> {
    use Contour::{
        Arche, ArcheBas, CoinBasDroit, CoinBasGauche, CoinHautDroit, CoinHautGauche, Pilule, Rond,
    };
    let f = r.w / r.h;
    let coin = [CoinHautGauche, CoinHautDroit, CoinBasGauche, CoinBasDroit][des.rang(4)];
    let mut choix = vec![coin];
    if f < 1.0 {
        choix.extend([Arche, ArcheBas]);
    }
    if !(0.62..=1.6).contains(&f) {
        choix.push(Pilule);
    }
    if (0.88..=1.5).contains(&f) {
        // Une case carrée appelle le rond, ou une arche plus étroite qu'elle.
        choix = vec![Rond, Arche, ArcheBas, coin];
    }
    let fois = |c: Contour| pris.iter().filter(|p| famille(**p) == famille(c)).count();
    // Une page de six cellules n'a que cinq familles : le moins vu passe.
    let moins = choix.iter().map(|c| fois(*c)).min()?;
    choix.retain(|c| fois(*c) == moins && !pris.contains(c));
    if moins > 1 || choix.is_empty() {
        return None;
    }
    let c = choix[des.rang(choix.len())];
    let (w, h) = match c {
        Rond => (r.w.min(r.h), r.w.min(r.h)),
        Arche | ArcheBas => (r.w.min(r.h * 0.76), r.h),
        _ => (r.w, r.h),
    };
    let o = centre(&r);
    let r = Rect {
        x: o.x - w / 2.0,
        y: o.y - h / 2.0,
        w,
        h,
    };
    Some((r, c))
}

/// Deux pages se ressemblent quand leurs photos tombent au même endroit.
fn ecart(a: &Page, b: &Page, page_w: f64) -> f64 {
    let n = a.poses.len().max(1) as f64;
    a.poses
        .iter()
        .map(|p| {
            let Some(q) = b.poses.iter().find(|q| q.i == p.i) else {
                return 1.0;
            };
            let (c, d) = (centre(&p.case.rect), centre(&q.case.rect));
            let forme = match (p.contour, q.contour) {
                (Some(a), Some(b)) if famille(a) != famille(b) => 0.25,
                (a, b) if a != b => 0.08,
                _ => 0.0,
            };
            (c.x - d.x).hypot(c.y - d.y) / page_w
                + (p.case.rect.w - q.case.rect.w).abs() / page_w
                + (p.case.rect.h - q.case.rect.h).abs() / page_w
                + forme
        })
        .sum::<f64>()
        / n
}

/// Les `combien` meilleures pages qui ne se ressemblent pas.
fn choisir(mut essais: Vec<Page>, combien: usize, page_w: f64) -> Vec<Page> {
    // Au millième : deux processeurs qui arrondissent autrement trient pareil.
    let cle = |p: &Page| (p.note * 1000.0).round() as i64;
    essais.sort_by_key(|p| std::cmp::Reverse(cle(p)));
    // Différente, mais jamais nettement moins bonne.
    if let Some(mieux) = essais.first().map(|p| p.note) {
        essais.retain(|p| p.note >= mieux - 0.3);
    }
    let mut out: Vec<Page> = Vec::new();
    for seuil in [0.30, 0.18, 0.08] {
        for p in &essais {
            if out.len() >= combien {
                return out;
            }
            if out.iter().all(|q| ecart(p, q, page_w) >= seuil) {
                out.push(p.clone());
            }
        }
    }
    out
}

/// `zone` sans la bande qu'occupe `r` : le plus grand des quatre restes.
fn contourner(zone: Rect, r: &Rect) -> Rect {
    let r = Rect {
        x: r.x - AIR_MM,
        y: r.y - AIR_MM,
        w: r.w + 2.0 * AIR_MM,
        h: r.h + 2.0 * AIR_MM,
    };
    if !pdf::overlaps(&zone, &r) {
        return zone;
    }
    let (d, h) = (zone.x + zone.w, zone.y + zone.h);
    let restes = [
        Rect {
            w: r.x - zone.x,
            ..zone
        },
        Rect {
            x: r.x + r.w,
            w: d - r.x - r.w,
            ..zone
        },
        Rect {
            h: r.y - zone.y,
            ..zone
        },
        Rect {
            y: r.y + r.h,
            h: h - r.y - r.h,
            ..zone
        },
    ];
    restes
        .into_iter()
        .map(|r| Rect {
            w: r.w.max(0.0),
            h: r.h.max(0.0),
            ..r
        })
        .max_by(|a, b| (a.w * a.h).total_cmp(&(b.w * b.h)))
        .unwrap_or(zone)
}

/// La place écrite dans l'album pour que la case brute `c` imprime `r`.
fn cadre_vers(c: &Case, r: &Rect) -> [f64; 4] {
    let b = &c.rect;
    let o = tourner(centre(r), centre(b), -c.angle);
    let (w, h) = (r.w / b.w, r.h / b.h);
    [
        (o.x - b.x) / b.w - w / 2.0,
        1.0 - (o.y - b.y) / b.h - h / 2.0,
        w,
        h,
    ]
    .map(|v| arrondi(v, 1e-6))
}

/// Les palettes, de la plus proche des photos à la plus lointaine.
fn palettes(photos: &[&PhotoInfo], encres: &[[f64; 3]]) -> Vec<&'static Palette> {
    let lu = |c: &str| crate::couleur::parse(c).unwrap_or(Contenu::APLAT);
    let loin = |p: &Palette| -> i64 {
        let couleurs: Vec<[f64; 3]> = std::iter::once(p.fond).chain(p.aplats).map(lu).collect();
        let somme: f64 = photos
            .iter()
            .flat_map(|i| i.colorsig.chunks_exact(3))
            .map(|q| {
                couleurs
                    .iter()
                    .map(|c| {
                        (0..3)
                            .map(|k| (c[k] - f64::from(q[k]) / 255.0).powi(2))
                            .sum::<f64>()
                    })
                    .fold(f64::MAX, f64::min)
            })
            .sum();
        (somme / (photos.len().max(1) * 4) as f64 * 1e4).round() as i64
    };
    let mut out: Vec<&Palette> = PALETTES
        .iter()
        // Une encre choisie à la main doit rester lisible.
        .filter(|p| {
            encres
                .iter()
                .all(|e| crate::couleur::contraste(lu(p.fond), *e) >= 3.0)
        })
        .collect();
    out.sort_by_key(|p| loin(p));
    out
}

/// L'écriture du nom de chapitre : la Caveat grasse que l'app embarque déjà.
fn face_manuscrite() -> Option<&'static [u8]> {
    crate::theme::face_embarquee("Caveat")
}

/// Copie cette écriture à côté de l'album. À faire **avant** d'imprimer ou de
/// montrer une variante qui porte un titre : la planche ne fait que la nommer.
pub fn poser_l_ecriture(dir: &std::path::Path) -> anyhow::Result<()> {
    if let Some(data) = face_manuscrite() {
        crate::build::poser_police_objet_depuis(dir, data, 0)?;
    }
    Ok(())
}

/// Le nom du chapitre écrit à la main, au bas de `page`, ou en son milieu s'il
/// y est seul (`vide` : la place libre). Jamais sur `pris`, ce que la main y a
/// posé : il change alors de coin, puis de taille.
fn manuscrit(
    nom: &str,
    page: &Rect,
    vide: Option<&Rect>,
    pris: &[(Rect, f64)],
) -> Option<(Objet, Rect)> {
    let data = face_manuscrite()?;
    let extrait = crate::font::extraire_pour_objet_depuis(data, 0);
    let police: Police = crate::build::decrire_police_objet(extrait).ok()?;
    let face = crate::font::Embarquee::depuis(data.to_vec(), 0).ok()?;
    if !face.absents(nom).is_empty() {
        return None;
    }
    let tailles: &[f64] = if vide.is_some() {
        &[64.0, 54.0, 46.0, 38.0, 32.0, 27.0, 22.0]
    } else {
        &[38.0, 32.0, 27.0, 22.0]
    };
    let angle: f64 = 2.0;
    let (r, taille_pt) = tailles
        .iter()
        .filter(|pt| face.largeur_mm(nom, **pt) <= page.w * 0.8)
        .find_map(|&pt| {
            let w = arrondi(face.largeur_mm(nom, pt) * 1.04 + 1.0, 0.1);
            let h = arrondi(pt * 25.4 / 72.0 * 1.35, 0.1);
            let milieu = |p: &Rect| (p.x + (p.w - w) / 2.0, p.y + (p.h - h) / 2.0);
            let (g, d) = (page.x + 2.0, page.x + page.w - w - 2.0);
            let (bas, haut) = (page.y, page.y + page.h - h);
            vide.map(|libre| [milieu(page), milieu(libre)])
                .into_iter()
                .flatten()
                .chain([(g, bas), (d, bas), (g, haut), (d, haut)])
                .find_map(|(x, y)| {
                    let r = Rect { x, y, w, h };
                    // Penché, il déborde un peu : ramené sur la page.
                    let e = scene::emprise(&r, angle, 0.0);
                    let r = Rect {
                        y: y + (page.y - e.y).max(0.0) - (e.y + e.h - page.y - page.h).max(0.0),
                        ..r
                    };
                    let air = scene::boite_externe(&r, 1.0);
                    let libre = !pris
                        .iter()
                        .any(|(q, a)| scene::recouvre(q, *a, &air, angle));
                    (libre && dedans(&scene::emprise(&r, angle, 0.0), page)).then_some((r, pt))
                })
        })?;
    let objet = Objet {
        x: r.x,
        y: r.y,
        w: r.w,
        h: r.h,
        angle,
        contenu: Contenu::Texte {
            texte: nom.to_string(),
            taille_pt,
            interligne_mm: None,
            alignement: crate::model::Alignement::Gauche,
            chapitre: true,
        },
        couleur: None,
        police: Some(police),
    };
    Some((objet, scene::emprise(&r, angle, 0.0)))
}

/// Ce qui se lit sur la planche : boîte et angle.
fn textes(scene: &Scene) -> Vec<(Rect, f64)> {
    scene
        .objects
        .iter()
        .filter(|o| {
            matches!(
                o.role,
                Role::PhotoCaption { .. }
                    | Role::ChapterCaption { .. }
                    | Role::Text { .. }
                    | Role::FreeText { .. }
                    | Role::Carte { .. }
            )
        })
        .map(|o| (o.rect, o.angle))
        .collect()
}

/// Les textes que la transformation déplace ou ajoute ne tombent ni sur un autre
/// texte ni sous un objet de la main, et aucune légende ne rapetisse plus que
/// le prévol ne le tolère, sauf si elle l'était déjà.
fn textes_lisibles(scene: &Scene, avant: &Scene, ajouts: usize, g: &SpreadGeometry) -> bool {
    let bouge = |r: &Role| match r {
        Role::PhotoCaption { .. } => true,
        Role::FreeText { index, .. } => *index >= ajouts,
        _ => false,
    };
    let texte = |r: &Role| {
        matches!(
            r,
            Role::PhotoCaption { .. }
                | Role::ChapterCaption { .. }
                | Role::Text { .. }
                | Role::FreeText { .. }
                | Role::Carte { .. }
                | Role::Sticker { .. }
                | Role::Ornement { .. }
        )
    };
    let corps = |s: &Scene, case: usize| {
        s.objects.iter().find_map(|o| match o.role {
            Role::PhotoCaption { cell, size_pt, .. } if cell == case => Some(size_pt),
            _ => None,
        })
    };
    let o = &scene.objects;
    let seuls = o.iter().enumerate().all(|(i, a)| {
        !bouge(&a.role)
            || o.iter().enumerate().all(|(j, b)| {
                i == j || !texte(&b.role) || !scene::recouvre(&a.rect, a.angle, &b.rect, b.angle)
            })
    });
    seuls
        && o.iter().all(|o| match o.role {
            Role::PhotoCaption { cell, size_pt, .. } => {
                let nominal = g.legendes.photo_pt() * 0.9;
                size_pt >= corps(avant, cell).map_or(nominal, |c| c.min(nominal)) - 1e-6
            }
            _ => true,
        })
}

/// Le dernier mot, sur la planche assemblée : les photos sont où l'essai les
/// voulait, et aucun texte ne touche une photo, un ajout, le pli ou la coupe.
fn tient(
    spread: &Spread,
    infos: &HashMap<String, PhotoInfo>,
    ajouts: usize,
    voulues: &[Pose],
    avant: &Scene,
    g: &SpreadGeometry,
) -> bool {
    let cases = pdf::cases_de(spread, g);
    let placees = voulues.iter().all(|p| {
        let (a, b) = (&cases[p.i], &p.case);
        (a.rect.x - b.rect.x).abs() < 0.05
            && (a.rect.y - b.rect.y).abs() < 0.05
            && (a.rect.w - b.rect.w).abs() < 0.05
            && (a.rect.h - b.rect.h).abs() < 0.05
            && a.angle == b.angle
    }) && spread.slots.iter().zip(&cases).all(|(s, c)| {
        let i = &infos[&s.src];
        audit::face_cuts(&c.rect, i.w, i.h, s.focal, s.zoom, &i.faces, s.contour()).is_empty()
    });
    let mut encres: Vec<(Rect, f64)> = cases
        .iter()
        .map(|c| (scene::boite_externe(&c.rect, c.bord_mm), c.angle))
        .collect();
    encres.extend(
        spread
            .objets
            .iter()
            .enumerate()
            .filter(|(k, o)| *k >= ajouts && !matches!(o.contenu, Contenu::Texte { .. }))
            .map(|(_, o)| {
                (
                    Rect {
                        x: o.x,
                        y: o.y,
                        w: o.w,
                        h: o.h,
                    },
                    o.angle,
                )
            }),
    );
    let scene = Scene::of(spread, g);
    placees
        && textes_lisibles(&scene, avant, ajouts, g)
        && textes(&scene)
            .iter()
            .all(|(t, a)| !encres.iter().any(|(r, b)| scene::recouvre(t, *a, r, *b)))
        && scene
            .objects
            .iter()
            .filter(|o| matches!(o.role, Role::PhotoCaption { .. }))
            .all(|o| {
                !scene::traverse_le_pli(&o.rect, 0.0, g)
                    && scene::distance_to_trim(&o.rect, 0.0, g) >= 3.0
            })
}

fn empreinte(spread: &Spread, graine: u64) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325_u64 ^ graine.wrapping_mul(0x9e37_79b9_7f4a_7c15);
    for b in spread.slots.iter().flat_map(|s| s.src.bytes().chain([0])) {
        h = (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
    }
    h
}

/// Jusqu'à `combien` variantes de la planche `at`, un style après l'autre.
/// `graine` change à chaque « Autres variantes ».
pub(crate) fn variantes(
    album: &Album,
    infos: &HashMap<String, PhotoInfo>,
    at: usize,
    graine: u64,
    combien: usize,
) -> Result<Vec<Variante>, Refus> {
    let combien = combien.min(VARIANTES_MAX);
    let g = &pdf::geometry(album);
    let spread = album.spreads.get(at).ok_or(Refus::SansPhoto)?;
    let n = spread.slots.len();
    if n == 0 {
        return Err(Refus::SansPhoto);
    }
    if n > PHOTOS_MAX {
        return Err(Refus::TropDePhotos);
    }
    let brutes = pdf::cases_for(&spread.template, n, g);
    let actuelles = pdf::cases_de(spread, g);
    let mesuree =
        |s: &crate::model::Slot| infos.get(&s.src).is_some_and(|i| i.w > 0.0 && i.h > 0.0);
    if brutes.len() < n || !spread.slots.iter().all(mesuree) {
        return Err(Refus::AucuneVariante);
    }
    let info = |i: usize| &infos[&spread.slots[i].src];
    let avant = Scene::of(spread, g);
    let page_w = g.media_w / 2.0 - g.bleed;
    let cotes: Vec<bool> = [false, true]
        .into_iter()
        .filter(|&d| brutes[..n].iter().any(|c| a_droite(c, g) == d))
        .collect();
    let encres: Vec<[f64; 3]> = spread
        .objets
        .iter()
        .filter(|o| matches!(o.contenu, Contenu::Texte { .. }))
        .filter_map(|o| crate::couleur::parse(o.couleur.as_deref()?))
        .collect();
    let teintes = palettes(&(0..n).map(info).collect::<Vec<_>>(), &encres);
    if teintes.is_empty() {
        return Err(Refus::AucuneVariante);
    }
    let base = empreinte(spread, graine);
    // La page sans rien, en face des photos. Celle de la première planche se
    // colle dans la couverture chez certains imprimeurs : elle reste nue.
    let vide = Some(!cotes[0]).filter(|&d| {
        let page = pdf::page_box(d, g);
        cotes.len() == 1
            && (at > 0 || d)
            && !avant.objects.iter().any(|o| {
                matches!(
                    o.role,
                    Role::Text { .. } | Role::FreeText { .. } | Role::Carte { .. }
                ) && pdf::overlaps(&page, &scene::emprise(&o.rect, o.angle, 0.0))
            })
            // Un petit sticker au bord du pli ne remplit pas une page.
            && avant
                .objects
                .iter()
                .filter(|o| !matches!(o.role, Role::ChapterCaption { .. }))
                .map(|o| commun(&page, &scene::emprise(&o.rect, o.angle, 0.0)))
                .sum::<f64>()
                < PAGE_OCCUPEE * page.w * page.h
    });
    // Sans le nom de chapitre, quand Caveat ne sait pas l'écrire.
    let face = vide.map(|d| {
        avant.objects.iter().fold(pdf::page_box(d, g), |z, o| {
            contourner(z, &scene::emprise(&o.rect, o.angle, 0.0))
        })
    });
    let titre = spread.chapitre_en_legende().and_then(|t| {
        let cote = vide.unwrap_or(cotes[0]);
        let pris: Vec<(Rect, f64)> = avant
            .objects
            .iter()
            .filter(|o| {
                !matches!(
                    o.role,
                    Role::Photo { .. } | Role::PhotoCaption { .. } | Role::ChapterCaption { .. }
                )
            })
            .map(|o| (o.rect, o.angle))
            .collect();
        manuscrit(t, &pdf::page_box(cote, g), face.as_ref(), &pris)
    });
    let poses_avant: Vec<Pose> = actuelles[..n]
        .iter()
        .enumerate()
        .map(|(i, c)| Pose {
            i,
            case: *c,
            contour: spread.slots[i].contour(),
            focal: spread.slots[i].focal,
        })
        .collect();
    let formes_main: Vec<FormeMain> = avant
        .objects
        .iter()
        .filter_map(|o| {
            let Role::Forme { contour, .. } = o.role else {
                return None;
            };
            let f = FormeMain {
                rect: o.rect,
                angle: o.angle,
                contour,
                min: 0.0,
            };
            let min = f.part_vue(&poses_avant) * FORME_VUE_MIN;
            Some(FormeMain { min, ..f })
        })
        .collect();

    let styles = [Style::Tirages, Style::Formes];
    let mut par_style: Vec<Vec<Variante>> = Vec::new();
    for (si, style) in styles.into_iter().enumerate() {
        // Une seule page a des photos : le nom du chapitre s'écrit en grand dans
        // les deux styles. Sinon, les Formes gardent la légende du livre.
        let titre = titre
            .as_ref()
            .filter(|_| style == Style::Tirages || cotes.len() == 1);
        let mut pages: Vec<Vec<Page>> = Vec::new();
        for &droite in &cotes {
            let mut zone = pdf::page_box(droite, g);
            for o in &avant.objects {
                let bloque = match o.role {
                    Role::Text { .. } | Role::FreeText { .. } | Role::Carte { .. } => true,
                    Role::ChapterCaption { .. } => titre.is_none(),
                    _ => false,
                };
                if bloque {
                    zone = contourner(zone, &scene::emprise(&o.rect, o.angle, 0.0));
                }
            }
            if let Some((_, e)) = titre {
                zone = contourner(zone, e);
            }
            let atelier = Atelier {
                photos: (0..n)
                    .filter(|&i| a_droite(&brutes[i], g) == droite)
                    .map(|i| {
                        let (s, p) = (&spread.slots[i], info(i));
                        let deja = crate::print::effective_ppi(
                            &actuelles[i].rect,
                            p.orig.0,
                            p.orig.1,
                            s.zoom,
                        );
                        Photo {
                            i,
                            info: p,
                            focal: s.focal,
                            zoom: s.zoom,
                            ppi_min: audit::MIN_EFFECTIVE_PPI.min(deja),
                            legende: s.caption.as_deref().is_some_and(|c| !c.is_empty())
                                || s.mention.as_deref().is_some_and(|c| !c.is_empty()),
                        }
                    })
                    .collect(),
                zone,
                mains: avant
                    .objects
                    .iter()
                    .filter(|o| matches!(o.role, Role::Sticker { .. } | Role::Ornement { .. }))
                    .map(|o| (o.rect, o.angle))
                    .collect(),
                formes_main: &formes_main,
                page_w,
                blanc: g.gutter,
            };
            let mut des = Des(base ^ ((si as u64 * 2 + u64::from(droite) + 1) << 56));
            let essais: Vec<Page> = (0..ESSAIS)
                .filter_map(|_| match style {
                    Style::Tirages => atelier.tirages(g, &mut des),
                    Style::Formes => atelier.formes(&mut des),
                })
                .collect();
            pages.push(choisir(essais, combien * 3, page_w));
        }
        par_style.push(assembler(
            album,
            infos,
            at,
            style,
            &pages,
            &cotes,
            &brutes,
            &teintes,
            titre,
            face,
            si + (graine % 120) as usize,
            combien,
            &avant,
            &formes_main,
            g,
        ));
    }

    // Un style après l'autre, pour que les premières vignettes diffèrent.
    let mut out = Vec::new();
    for k in 0..combien {
        for s in &par_style {
            if let Some(v) = s.get(k).filter(|_| out.len() < combien) {
                out.push(v.clone());
            }
        }
    }
    if out.is_empty() {
        return Err(Refus::AucuneVariante);
    }
    Ok(out)
}

/// L'aire commune à deux boîtes.
fn commun(a: &Rect, b: &Rect) -> f64 {
    let w = (a.x + a.w).min(b.x + b.w) - a.x.max(b.x);
    let h = (a.y + a.h).min(b.y + b.h) - a.y.max(b.y);
    w.max(0.0) * h.max(0.0)
}

fn a_droite(c: &Case, g: &SpreadGeometry) -> bool {
    centre(&c.rect).x > g.media_w / 2.0
}

/// Ce qu'une page répète de celle d'en face.
fn redite(a: &Page, b: &Page) -> usize {
    let formes = |p: &Page| -> Vec<u8> {
        let photos = p.poses.iter().filter_map(|p| p.contour);
        photos.chain(p.aplat.map(|a| a.1)).map(famille).collect()
    };
    let (fa, fb) = (formes(a), formes(b));
    3 * usize::from(a.aplat.is_some() && b.aplat.is_some())
        + fa.iter().filter(|f| fb.contains(f)).count()
}

#[allow(clippy::too_many_arguments)]
fn assembler(
    album: &Album,
    infos: &HashMap<String, PhotoInfo>,
    at: usize,
    style: Style,
    pages: &[Vec<Page>],
    cotes: &[bool],
    brutes: &[Case],
    teintes: &[&'static Palette],
    titre: Option<&(Objet, Rect)>,
    face: Option<Rect>,
    decale: usize,
    combien: usize,
    avant: &Scene,
    formes_main: &[FormeMain],
    g: &SpreadGeometry,
) -> Vec<Variante> {
    let spread = &album.spreads[at];
    let mut out: Vec<Variante> = Vec::new();
    if pages.iter().any(Vec::is_empty) {
        return out;
    }
    let essais = pages.iter().map(Vec::len).max().unwrap_or(0);
    for k in 0..essais {
        if out.len() >= combien {
            break;
        }
        // Les cinq plus proches des photos tournent, une par variante.
        let palette = teintes[(out.len() * 2 + decale) % teintes.len().min(5)];
        let mut choisies: Vec<&Page> = vec![&pages[0][k % pages[0].len()]];
        if let Some(autres) = pages.get(1) {
            // En face, la suivante qui ne répète ni l'aplat ni les formes.
            let gauche = choisies[0];
            let choix = (0..autres.len())
                .map(|d| &autres[(k + d) % autres.len()])
                .min_by_key(|p| redite(gauche, p));
            choisies.extend(choix);
        }
        let mut s = spread.clone();
        let ajouts = s.objets.len();
        let mut voulues = Vec::new();
        for page in &choisies {
            for p in &page.poses {
                let slot = &mut s.slots[p.i];
                slot.cadre = Some(cadre_vers(&brutes[p.i], &p.case.rect));
                slot.focal = p.focal;
                slot.voile = false;
                slot.habit = Some(Habit {
                    angle: p.case.angle,
                    bord_mm: p.case.bord_mm,
                    contour: p.contour.map(|c| c.nom().to_string()),
                });
                voulues.push(p.clone());
            }
            if let Some((r, c, teinte)) = page.aplat {
                s.objets
                    .push(forme(&r, 0.0, Some(c), palette.aplats[teinte]));
            }
            for (r, angle, teinte) in &page.adhesifs {
                s.objets.push(adhesif(r, *angle, palette.adhesifs[*teinte]));
            }
        }
        if let Some(page) = face.filter(|_| titre.is_none()) {
            let tour = out.len() + decale;
            s.objets.extend(match style {
                Style::Tirages => papiers(&page, palette, tour, g),
                Style::Formes => {
                    let seule = voulues.first().and_then(|p| p.contour);
                    figures(&page, palette, tour, seule, g.gutter)
                }
            });
        }
        if let Some((o, _)) = titre {
            let fond = crate::couleur::parse(palette.fond).unwrap_or([1.0; 3]);
            let clair = crate::couleur::luminance(fond) < 0.3;
            let encre = if clair { ENCRE_CLAIRE } else { ENCRE_SOMBRE };
            s.objets.push(Objet {
                couleur: Some(encre.to_string()),
                ..o.clone()
            });
        }
        // La page collée dans la couverture chez les imprimeurs à pages simples :
        // sans photo, elle reste comme elle était.
        if at > 0 || cotes.contains(&false) {
            s.fond_gauche = Some(palette.fond.to_string());
        }
        s.fond_droite = Some(palette.fond.to_string());
        s.edited = true;
        // Ensemble cette fois : à cheval sur le pli, chaque page croirait que
        // l'autre moitié se voit.
        if formes_main.iter().all(|f| f.se_voit(&voulues))
            && tient(&s, infos, ajouts, &voulues, avant, g)
        {
            out.push(Variante {
                style,
                spread: s,
                ajouts,
            });
        }
    }
    out
}

/// Une boîte dans `page` : centre et taille en parts de la page.
fn boite(page: &Rect, [u, v, l, h]: [f64; 4]) -> Rect {
    let (w, h) = (l * page.w, h * page.h);
    Rect {
        x: page.x + u * page.w - w / 2.0,
        y: page.y + v * page.h - h / 2.0,
        w,
        h,
    }
}

fn forme(r: &Rect, angle: f64, contour: Option<Contour>, teinte: &str) -> Objet {
    let contour = contour.map(|c| c.nom().to_string());
    objet(r, angle, Contenu::Forme { contour }, Some(teinte))
}

/// En face d'un tirage seul : un ou deux papiers de couleur, scotchés.
fn papiers(page: &Rect, palette: &Palette, tour: usize, g: &SpreadGeometry) -> Vec<Objet> {
    // Du fond vers le devant ; l'adhésif tient le dernier.
    let feuilles: &[([f64; 4], f64)] = match tour % 3 {
        0 => &[([0.5, 0.5, 0.62, 0.74], -3.0)],
        1 => &[
            ([0.42, 0.58, 0.60, 0.62], 4.0),
            ([0.60, 0.38, 0.52, 0.54], -3.5),
        ],
        _ => &[
            ([0.5, 0.52, 0.80, 0.56], 2.5),
            ([0.5, 0.50, 0.44, 0.66], -4.0),
        ],
    };
    let mut out: Vec<Objet> = feuilles
        .iter()
        .enumerate()
        .map(|(k, (b, a))| forme(&boite(page, *b), *a, None, palette.aplats[k]))
        .collect();
    let Some((b, a)) = feuilles.last() else {
        return out;
    };
    let r = boite(page, *b);
    let w = arrondi((g.media_w / 2.0 - g.bleed) * 0.16, 0.5);
    let haut = tourner(
        Point {
            x: r.x + r.w / 2.0,
            y: r.y + r.h,
        },
        centre(&r),
        *a,
    );
    let h = w / ADHESIF_RAPPORT;
    let bande = Rect {
        x: haut.x - w / 2.0,
        y: haut.y - h / 2.0,
        w,
        h,
    };
    out.push(adhesif(&bande, a + 5.0, palette.adhesifs[tour % 3]));
    out
}

/// En face d'une photo en forme : une ou deux formes de couleur, jamais la même
/// que la sienne en grand.
fn figures(
    page: &Rect,
    palette: &Palette,
    tour: usize,
    seule: Option<Contour>,
    blanc: f64,
) -> Vec<Objet> {
    use Contour::{Arche, ArcheBas, Pilule, Rond};
    let cote = page.w.min(page.h);
    let mut out = Vec::new();
    let mut poser = |cx: f64, cy: f64, w: f64, h: f64, c: Contour| {
        let r = Rect {
            x: page.x + page.w / 2.0 + cx - w / 2.0,
            y: page.y + page.h / 2.0 + cy - h / 2.0,
            w,
            h,
        };
        let teinte = palette.aplats[out.len()];
        out.push(forme(&r, 0.0, Some(c), teinte));
    };
    match tour % 3 {
        // Une grande.
        0 if seule == Some(Rond) => poser(0.0, 0.0, 0.62 * cote, 0.82 * cote, Arche),
        0 => poser(0.0, 0.0, 0.7 * cote, 0.7 * cote, Rond),
        // Deux debout, côte à côte.
        1 => {
            let (a, b) = (0.44 * cote, 0.26 * cote);
            let h = 0.8 * cote;
            let x = (a + b + blanc) / 2.0;
            poser(-x + a / 2.0, 0.0, a, h, ArcheBas);
            poser(x - b / 2.0, 0.0, b, h, Pilule);
        }
        // Deux ronds en diagonale. Un rond au-dessus d'une arche se lirait comme
        // une icône de profil.
        _ => {
            let (d, e) = (0.56 * cote, 0.26 * cote);
            poser(-0.12 * cote, -0.12 * cote, d, d, Rond);
            poser(0.24 * cote, 0.25 * cote, e, e, Rond);
        }
    }
    out
}

fn adhesif(r: &Rect, angle: f64, nom: &str) -> Objet {
    let contenu = Contenu::Sticker {
        pack: crate::sticker::PACK_LIVRE.to_string(),
        id: format!("adhesif-{nom}"),
    };
    objet(r, angle, contenu, None)
}

fn objet(r: &Rect, angle: f64, contenu: Contenu, couleur: Option<&str>) -> Objet {
    let v = |v: f64| arrondi(v, 1e-4);
    Objet {
        x: v(r.x),
        y: v(r.y),
        w: v(r.w),
        h: v(r.h),
        angle,
        contenu,
        couleur: couleur.map(str::to_string),
        police: None,
    }
}

/// Les variantes de la planche `at` d'un album ouvert, photos mesurées comme
/// le linter les mesure.
pub fn variantes_de(
    dir: &std::path::Path,
    album: &Album,
    at: usize,
    graine: u64,
    combien: usize,
) -> anyhow::Result<Result<Vec<Variante>, Refus>> {
    let Some(s) = album.spreads.get(at) else {
        return Ok(Err(Refus::SansPhoto));
    };
    let mut srcs: Vec<String> = s.slots.iter().map(|s| s.src.clone()).collect();
    srcs.sort();
    srcs.dedup();
    let root = std::path::PathBuf::from(&album.root);
    let (infos, _) = audit::mesure_photos(dir, &root, root.is_dir(), &srcs)?;
    Ok(variantes(album, &infos, at, graine, combien))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Size, Slot};

    fn info(w: f64, h: f64, faces: &[[f64; 4]]) -> PhotoInfo {
        PhotoInfo {
            w,
            h,
            dhash: 1,
            phash: 1,
            colorsig: [90, 120, 160, 200, 180, 150, 60, 70, 60, 120, 110, 90],
            score: 1.0,
            faces: faces.to_vec(),
            orig: ((w * 8.0) as u32, (h * 8.0) as u32),
            taken: None,
        }
    }

    /// Une planche de `n` photos variées, sur un gabarit réel de cette taille.
    fn terrain(trim: Size, n: usize, faces: &[[f64; 4]]) -> (Album, HashMap<String, PhotoInfo>) {
        let mut album = Album::new("t", std::path::Path::new("/nulle-part"), trim);
        let formes = [(800.0, 600.0), (600.0, 800.0), (900.0, 600.0)];
        let mut infos = HashMap::new();
        let slots: Vec<Slot> = (0..n)
            .map(|i| {
                let (w, h) = formes[i % 3];
                infos.insert(format!("p{i}"), info(w, h, faces));
                Slot::new(format!("p{i}"), [0.5, 0.45])
            })
            .collect();
        let g = pdf::geometry(&album);
        let noms = crate::gabarit::offerts()
            .into_iter()
            .map(|t| t.nom.to_string());
        // Six photos sur une page, une ou deux en face : la frise.
        let denses = ["g_1x1c_2x3c", "g_1x2c_2x3c"].map(str::to_string);
        let template = noms
            .chain(denses)
            .find(|nom| {
                let c = pdf::cases_for(nom, n, &g);
                c.len() == n
                    && (n == 1
                        || (c.iter().any(|c| a_droite(c, &g))
                            && c.iter().any(|c| !a_droite(c, &g))))
            })
            .unwrap();
        album.spreads = vec![Spread {
            template,
            slots,
            ..Spread::vide()
        }];
        (album, infos)
    }

    fn formats() -> Vec<Size> {
        [
            (210.0, 210.0),
            (300.0, 300.0),
            (210.0, 297.0),
            (297.0, 210.0),
            (148.0, 210.0),
        ]
        .map(|(w, h)| Size { w, h })
        .to_vec()
    }

    /// De une à huit photos, dans chaque format : des variantes, et chacune
    /// garde les photos, leur page et tout ce qui se mesure.
    #[test]
    fn chaque_variante_est_propre() {
        for trim in formats() {
            for n in 1..=PHOTOS_MAX {
                let (album, infos) = terrain(trim, n, &[]);
                let g = pdf::geometry(&album);
                let avant = &album.spreads[0];
                let v = variantes(&album, &infos, 0, 0, 6)
                    .unwrap_or_else(|r| panic!("{trim:?} {n} photos : {r:?}"));
                assert!(v.len() >= 3, "{trim:?} {n} photos : {}", v.len());
                let brutes = pdf::cases_for(&avant.template, n, &g);
                for v in &v {
                    let s = &v.spread;
                    let srcs =
                        |s: &Spread| s.slots.iter().map(|s| s.src.clone()).collect::<Vec<_>>();
                    assert_eq!(srcs(s), srcs(avant));
                    assert_eq!(s.template, avant.template);
                    for (c, b) in pdf::cases_de(s, &g).iter().zip(&brutes) {
                        let page = pdf::page_box(a_droite(b, &g), &g);
                        // Au centième : la place s'arrondit en s'écrivant.
                        let large = scene::boite_externe(&page, 0.01);
                        assert!(dedans(&c.emprise(), &large), "{trim:?} {n} {:?}", v.style);
                        assert!(c.rect.w.min(c.rect.h) >= COTE_MIN_MM - 0.1);
                    }
                    for o in &s.objets {
                        let r = Rect {
                            x: o.x,
                            y: o.y,
                            w: o.w,
                            h: o.h,
                        };
                        assert!(!scene::traverse_le_pli(&r, o.angle, &g));
                        assert!(!scene::hors_marge(&r, o.angle, &g));
                    }
                }
            }
        }
    }

    /// Une photo seule : la page d'en face porte toujours quelque chose, le nom
    /// du chapitre ou des couleurs, et pas la même chose à chaque variante.
    #[test]
    fn la_page_d_en_face_n_est_jamais_nue() {
        for chapitre in [None, Some("Bonifacio".to_string())] {
            for graine in 0..4 {
                let (mut album, infos) = terrain(Size { w: 210.0, h: 210.0 }, 1, &[]);
                album.spreads.insert(0, Spread::vide());
                album.spreads[1].caption = chapitre.clone();
                let g = pdf::geometry(&album);
                let cote = !a_droite(&pdf::cases_de(&album.spreads[1], &g)[0], &g);
                let page = pdf::page_box(cote, &g);
                let v = variantes(&album, &infos, 1, graine, 6).unwrap();
                let mut vus = std::collections::BTreeSet::new();
                for v in &v {
                    if chapitre.is_some() {
                        assert!(v.spread.bloc_titre().is_some(), "{:?}", v.style);
                        continue;
                    }
                    let poses: Vec<&Objet> = v.spread.objets[v.ajouts..]
                        .iter()
                        .filter(|o| matches!(o.contenu, Contenu::Forme { .. }))
                        .filter(|o| (page.x..page.x + page.w).contains(&(o.x + o.w / 2.0)))
                        .collect();
                    assert!(!poses.is_empty(), "{:?} : page nue", v.style);
                    let tailles = poses.iter().map(|o| (o.w as i32, o.h as i32));
                    vus.insert(format!("{:?}", tailles.collect::<Vec<_>>()));
                }
                assert!(chapitre.is_some() || vus.len() >= 3, "{vus:?}");
            }
        }
    }

    /// Une forme suit les proportions de sa photo, et n'en jette pas la moitié.
    #[test]
    fn une_forme_garde_sa_photo() {
        for trim in formats() {
            for n in 1..=PHOTOS_MAX {
                let (album, infos) = terrain(trim, n, &[]);
                let g = pdf::geometry(&album);
                let v = variantes(&album, &infos, 0, 0, 6).unwrap();
                for v in v.iter().filter(|v| v.style == Style::Formes) {
                    for (c, s) in pdf::cases_de(&v.spread, &g).iter().zip(&v.spread.slots) {
                        let Some(contour) = s.contour() else { continue };
                        let natif = infos[&s.src].w / infos[&s.src].h;
                        let a = c.rect.w / c.rect.h;
                        let garde = (a / natif).min(natif / a) * contour.part(c.rect.w, c.rect.h);
                        assert!(garde >= GARDE_MIN - 0.01, "{contour:?} garde {garde}");
                    }
                }
            }
        }
    }

    #[test]
    fn un_adhesif_tient_une_photo_et_une_seule() {
        let pose = |i, x: f64| Pose {
            i,
            case: Case {
                rect: Rect {
                    x,
                    y: 20.0,
                    w: 60.0,
                    h: 45.0,
                },
                angle: 0.0,
                bord_mm: 2.0,
            },
            contour: None,
            focal: [0.5; 2],
        };
        let poses = [pose(0, 20.0), pose(1, 86.0)];
        let bande = |x: f64, y: f64| Rect {
            x,
            y,
            w: 20.0,
            h: 5.0,
        };
        assert!(tient_sa_photo(&bande(40.0, 64.5), 0.0, 0, &poses));
        assert!(
            !tient_sa_photo(&bande(40.0, 75.0), 0.0, 0, &poses),
            "posé sur rien"
        );
        assert!(
            !tient_sa_photo(&bande(40.0, 40.0), 0.0, 0, &poses),
            "en pleine photo"
        );
        assert!(
            !tient_sa_photo(&bande(72.0, 64.5), 0.0, 0, &poses),
            "à cheval"
        );
    }

    #[test]
    fn meme_planche_meme_graine_memes_variantes() {
        let (album, infos) = terrain(Size { w: 210.0, h: 210.0 }, 4, &[]);
        let ecrit = |graine| {
            let v = variantes(&album, &infos, 0, graine, 6).unwrap();
            let s: Vec<&Spread> = v.iter().map(|v| &v.spread).collect();
            serde_json::to_string(&s).unwrap()
        };
        assert_eq!(ecrit(0), ecrit(0));
        assert_ne!(
            ecrit(0),
            ecrit(1),
            "« Autres variantes » en montre d'autres"
        );
    }

    /// Un visage sur chaque photo : aucune variante ne le coupe ni ne le couvre.
    #[test]
    fn un_visage_n_est_ni_coupe_ni_couvert() {
        for f in [
            [0.42, 0.2, 0.16, 0.2],
            [0.08, 0.1, 0.14, 0.18],
            [0.7, 0.6, 0.15, 0.2],
        ] {
            for n in 1..=5 {
                let (album, infos) = terrain(Size { w: 210.0, h: 210.0 }, n, &[f]);
                let g = pdf::geometry(&album);
                let Ok(v) = variantes(&album, &infos, 0, 0, 6) else {
                    continue;
                };
                for v in &v {
                    let cases = pdf::cases_de(&v.spread, &g);
                    let poses: Vec<Pose> = v
                        .spread
                        .slots
                        .iter()
                        .zip(&cases)
                        .enumerate()
                        .map(|(i, (s, c))| Pose {
                            i,
                            case: *c,
                            contour: s.contour(),
                            focal: s.focal,
                        })
                        .collect();
                    for (k, p) in poses.iter().enumerate() {
                        let inf = &infos[&v.spread.slots[k].src];
                        assert!(audit::face_cuts(
                            &p.case.rect,
                            inf.w,
                            inf.h,
                            p.focal,
                            1.0,
                            &inf.faces,
                            p.contour
                        )
                        .is_empty());
                        let ph = Photo {
                            i: k,
                            info: inf,
                            focal: p.focal,
                            zoom: 1.0,
                            ppi_min: 0.0,
                            legende: false,
                        };
                        for q in visages(p, &ph) {
                            assert!(
                                !devant(&poses, k).any(|d| d.couvre(q)),
                                "couvert par une photo"
                            );
                            for o in &v.spread.objets {
                                if matches!(o.contenu, Contenu::Sticker { .. }) {
                                    let r = Rect {
                                        x: o.x,
                                        y: o.y,
                                        w: o.w,
                                        h: o.h,
                                    };
                                    assert!(!sur(&r, o.angle, q), "couvert par un adhésif");
                                }
                            }
                        }
                    }
                }
            }
        }
        // Et le jugement n'est pas creux : sans adhésif ni voisine, il en reste.
        let (album, infos) = terrain(Size { w: 210.0, h: 210.0 }, 2, &[[0.42, 0.2, 0.16, 0.2]]);
        assert!(variantes(&album, &infos, 0, 0, 6).unwrap().len() >= 3);
    }

    #[test]
    fn un_visage_sous_une_photo_refuse_l_essai() {
        let i = info(800.0, 600.0, &[[0.4, 0.4, 0.2, 0.2]]);
        let photo = |k| Photo {
            i: k,
            info: &i,
            focal: [0.5; 2],
            zoom: 1.0,
            ppi_min: 0.0,
            legende: false,
        };
        let pose = |k, x: f64, w: f64| Pose {
            i: k,
            case: Case {
                rect: Rect {
                    x,
                    y: 20.0,
                    w,
                    h: w * 0.75,
                },
                angle: 0.0,
                bord_mm: 0.0,
            },
            contour: None,
            focal: [0.5; 2],
        };
        let photos = [photo(0), photo(1)];
        assert!(caches(&[pose(0, 20.0, 80.0), pose(1, 50.0, 60.0)], &photos, &[]).is_none());
        let part = caches(&[pose(0, 20.0, 80.0), pose(1, 90.0, 60.0)], &photos, &[]).unwrap();
        assert!(
            part[0] > 0.05 && part[0] < 0.2 && part[1] == 0.0,
            "{part:?}"
        );
        let main = [(
            Rect {
                x: 50.0,
                y: 40.0,
                w: 20.0,
                h: 20.0,
            },
            0.0,
        )];
        assert!(caches(&[pose(0, 20.0, 80.0)], &photos[..1], &main).is_none());
    }

    /// Trop petite pour grandir, une photo ne s'imprime pas plus gros qu'avant.
    #[test]
    fn la_definition_ne_baisse_pas_sous_le_seuil() {
        let (album, mut infos) = terrain(Size { w: 210.0, h: 210.0 }, 3, &[]);
        for i in infos.values_mut() {
            i.orig = ((i.w * 1.2) as u32, (i.h * 1.2) as u32);
        }
        let g = pdf::geometry(&album);
        let ppi = |s: &Spread| -> Vec<f64> {
            pdf::cases_de(s, &g)
                .iter()
                .zip(&s.slots)
                .map(|(c, s)| {
                    crate::print::effective_ppi(
                        &c.rect,
                        infos[&s.src].orig.0,
                        infos[&s.src].orig.1,
                        1.0,
                    )
                })
                .collect()
        };
        let avant = ppi(&album.spreads[0]);
        for v in variantes(&album, &infos, 0, 0, 6).unwrap_or_default() {
            for (a, b) in ppi(&v.spread).iter().zip(&avant) {
                assert!(
                    *a >= audit::MIN_EFFECTIVE_PPI.min(*b) - 0.5,
                    "{a} contre {b}"
                );
            }
        }
    }

    #[test]
    fn les_textes_et_les_objets_de_la_main_restent() {
        let (mut album, infos) = terrain(Size { w: 210.0, h: 210.0 }, 3, &[]);
        let s = &mut album.spreads[0];
        s.slots[0].caption = Some("Au port, le soir".into());
        s.caption = Some("Bonifacio".into());
        s.objets = vec![Objet {
            x: 20.0,
            y: 160.0,
            w: 80.0,
            h: 30.0,
            angle: 0.0,
            contenu: Contenu::Texte {
                texte: "Un mot à moi".into(),
                taille_pt: 18.0,
                interligne_mm: None,
                alignement: crate::model::Alignement::Gauche,
                chapitre: false,
            },
            couleur: Some("#2b2a28".into()),
            police: None,
        }];
        let avant = album.spreads[0].clone();
        let v = variantes(&album, &infos, 0, 0, 6).unwrap();
        assert!(v.iter().any(|v| v.style == Style::Tirages));
        for v in v {
            assert_eq!(v.ajouts, 1);
            assert_eq!(v.spread.objets[0], avant.objets[0]);
            assert_eq!(v.spread.caption, avant.caption);
            assert_eq!(v.spread.slots[0].caption, avant.slots[0].caption);
            let titre = v.spread.bloc_titre().is_some();
            // Des photos sur les deux pages : les Formes gardent la légende.
            assert_eq!(
                titre,
                v.style == Style::Tirages,
                "le chapitre s'écrit à la main"
            );
        }
    }

    fn a_la_main(x: f64, y: f64, w: f64, h: f64, contenu: Contenu) -> Objet {
        objet(&Rect { x, y, w, h }, 0.0, contenu, Some("#2b2a28"))
    }

    fn mot(texte: &str) -> Contenu {
        Contenu::Texte {
            texte: texte.into(),
            taille_pt: 18.0,
            interligne_mm: None,
            alignement: crate::model::Alignement::Gauche,
            chapitre: false,
        }
    }

    fn boite_de(o: &Objet) -> Rect {
        Rect {
            x: o.x,
            y: o.y,
            w: o.w,
            h: o.h,
        }
    }

    /// Des légendes longues sur une petite page : aucune ne tombe sur une autre
    /// ni ne devient illisible.
    #[test]
    fn deux_legendes_ne_se_superposent_pas() {
        let mut vues = 0;
        for trim in formats() {
            for n in 2..=5 {
                for graine in 0..4 {
                    let (mut album, infos) = terrain(trim, n, &[]);
                    for (k, s) in album.spreads[0].slots.iter_mut().enumerate() {
                        let long = "Le grand marché aux poissons de Bastia, un matin de juillet";
                        s.caption = Some(if k == 0 { long } else { "Au port" }.into());
                        s.mention = Some("12 juillet 2019, Ajaccio".into());
                    }
                    let g = pdf::geometry(&album);
                    let avant = Scene::of(&album.spreads[0], &g);
                    let corps = |s: &Scene| -> Vec<(usize, f64, Rect)> {
                        let mut v: Vec<_> = s
                            .objects
                            .iter()
                            .filter_map(|o| match o.role {
                                Role::PhotoCaption { cell, size_pt, .. } => {
                                    Some((cell, size_pt, o.rect))
                                }
                                _ => None,
                            })
                            .collect();
                        v.sort_by_key(|c| c.0);
                        v
                    };
                    let nominal = g.legendes.photo_pt();
                    for v in variantes(&album, &infos, 0, graine, 6).unwrap_or_default() {
                        vues += 1;
                        let c = corps(&Scene::of(&v.spread, &g));
                        for (i, a) in c.iter().enumerate() {
                            for b in &c[i + 1..] {
                                assert!(!pdf::overlaps(&a.2, &b.2), "{trim:?} {n} {:?}", v.style);
                            }
                            let min = corps(&avant)[i].1.min(nominal * 0.9);
                            assert!(a.1 >= min - 1e-6, "{trim:?} {n} : {} pt", a.1);
                        }
                    }
                }
            }
        }
        assert!(vues > 200, "{vues} variantes seulement");
    }

    /// Le nom du chapitre s'écarte de ce que la main a déjà posé au bas.
    #[test]
    fn le_chapitre_ne_s_ecrit_pas_sur_un_objet_de_la_main() {
        let sticker = Contenu::Sticker {
            pack: crate::sticker::PACK_LIVRE.into(),
            id: "adhesif-kraft".into(),
        };
        for contenu in [mot("Un mot à moi, écrit ici"), sticker] {
            let (mut album, infos) = terrain(Size { w: 210.0, h: 210.0 }, 2, &[]);
            let s = &mut album.spreads[0];
            s.caption = Some("Bonifacio".into());
            s.objets = vec![a_la_main(16.0, 14.0, 70.0, 14.0, contenu)];
            let v = variantes(&album, &infos, 0, 0, 6).unwrap();
            let titres: Vec<Rect> = v
                .iter()
                .flat_map(|v| &v.spread.objets[v.ajouts..])
                .filter(|o| matches!(o.contenu, Contenu::Texte { .. }))
                .map(boite_de)
                .collect();
            assert!(!titres.is_empty());
            let main = boite_de(&album.spreads[0].objets[0]);
            for t in titres {
                assert!(!scene::recouvre(&main, 0.0, &t, 2.0), "{t:?}");
            }
        }
    }

    /// Un petit sticker à cheval sur le pli ne dispense pas d'habiller la page.
    #[test]
    fn un_petit_objet_n_occupe_pas_la_page_d_en_face() {
        let (mut album, infos) = terrain(Size { w: 210.0, h: 210.0 }, 1, &[]);
        album.spreads.insert(0, Spread::vide());
        let g = pdf::geometry(&album);
        let contenu = Contenu::Sticker {
            pack: crate::sticker::PACK_LIVRE.into(),
            id: "adhesif-kraft".into(),
        };
        album.spreads[1].objets = vec![a_la_main(g.media_w / 2.0 - 12.0, 20.0, 24.0, 6.0, contenu)];
        for v in variantes(&album, &infos, 1, 0, 6).unwrap() {
            assert!(
                v.spread.objets[v.ajouts..]
                    .iter()
                    .any(|o| matches!(o.contenu, Contenu::Forme { .. })),
                "{:?} : page nue",
                v.style
            );
        }
    }

    /// Une forme posée à la main reste visible, sans aplat par-dessus : dans son
    /// contour, et sur la planche entière.
    #[test]
    fn une_forme_de_la_main_se_voit_encore() {
        let places = [
            (14.0, 14.0, 30.0, 25.0),
            (80.0, 90.0, 30.0, 25.0),
            (260.0, 150.0, 30.0, 25.0),
            (110.0, 15.0, 80.0, 80.0),
            // À cheval sur le pli.
            (170.0, 70.0, 85.0, 85.0),
        ];
        let mut vues = 0;
        for n in 1..=5 {
            for (x, y, w, h) in places {
                for contour in [None, Some(Contour::Rond), Some(Contour::Arche)] {
                    let (mut album, infos) = terrain(Size { w: 210.0, h: 210.0 }, n, &[]);
                    let nom = contour.map(|c| c.nom().to_string());
                    album.spreads[0].objets =
                        vec![a_la_main(x, y, w, h, Contenu::Forme { contour: nom })];
                    let g = pdf::geometry(&album);
                    let r = boite_de(&album.spreads[0].objets[0]);
                    let vue = |s: &Spread| {
                        let poses: Vec<Pose> = pdf::cases_de(s, &g)
                            .iter()
                            .zip(&s.slots)
                            .enumerate()
                            .map(|(i, (c, s))| Pose {
                                i,
                                case: *c,
                                contour: s.contour(),
                                focal: s.focal,
                            })
                            .collect();
                        // Mesuré ici à part, au millimètre, sans le code jugé.
                        let encre: Vec<Point> = (0..w as usize)
                            .flat_map(|a| (0..h as usize).map(move |b| (a, b)))
                            .map(|(a, b)| Point {
                                x: x + a as f64 + 0.5,
                                y: y + b as f64 + 0.5,
                            })
                            .filter(|p| contour.is_none_or(|c| c.contient(&r, *p, 0.0)))
                            .collect();
                        let vus = encre
                            .iter()
                            .filter(|p| !poses.iter().any(|q| q.couvre(**p)));
                        vus.count() as f64 / encre.len() as f64
                    };
                    let avant = vue(&album.spreads[0]);
                    for v in &variantes(&album, &infos, 0, 0, 6).unwrap_or_default() {
                        vues += 1;
                        let apres = vue(&v.spread);
                        assert!(
                            apres >= avant * FORME_VUE_MIN - 0.02,
                            "{n} photos, {x} {y} {contour:?} : {avant} puis {apres}"
                        );
                        for o in &v.spread.objets[v.ajouts..] {
                            if matches!(o.contenu, Contenu::Forme { .. }) {
                                assert!(!scene::recouvre(&r, 0.0, &boite_de(o), o.angle));
                            }
                        }
                    }
                }
            }
        }
        assert!(vues > 300, "{vues} variantes seulement");
    }

    #[test]
    fn des_valeurs_extremes_ne_font_rien_tomber() {
        let (album, mut infos) = terrain(Size { w: 210.0, h: 210.0 }, 2, &[]);
        assert!(variantes(&album, &infos, 0, u64::MAX, usize::MAX).is_ok());
        infos.insert("p0".into(), info(0.0, 0.0, &[]));
        assert_eq!(
            variantes(&album, &infos, 0, 0, 6).err(),
            Some(Refus::AucuneVariante)
        );
    }

    #[test]
    fn sans_photo_ou_trop_de_photos_il_le_dit() {
        let (mut album, infos) = terrain(Size { w: 210.0, h: 210.0 }, 1, &[]);
        album.spreads.push(Spread::vide());
        let refus = |a: &Album, i, at| variantes(a, i, at, 0, 6).err();
        assert_eq!(refus(&album, &infos, 1), Some(Refus::SansPhoto));
        let seule = album.spreads[0].slots[0].clone();
        album.spreads[0].slots = vec![seule; PHOTOS_MAX + 1];
        assert_eq!(refus(&album, &infos, 0), Some(Refus::TropDePhotos));
        // Un visage qui remplit une photo trop pauvre pour rien d'autre.
        let (mut album, _) = terrain(Size { w: 210.0, h: 210.0 }, 1, &[]);
        album.spreads[0].slots[0].zoom = 3.0;
        let infos = HashMap::from([(
            "p0".to_string(),
            info(800.0, 600.0, &[[0.0, 0.0, 1.0, 1.0]]),
        )]);
        assert_eq!(refus(&album, &infos, 0), Some(Refus::AucuneVariante));
    }

    #[test]
    fn les_palettes_se_lisent_et_leurs_adhesifs_existent() {
        for p in &PALETTES {
            for c in p.aplats.iter().chain([&p.fond]) {
                assert!(crate::couleur::parse(c).is_some(), "{c}");
            }
            for a in p.adhesifs {
                let id = format!("adhesif-{a}");
                assert!(
                    crate::sticker::par_id(crate::sticker::PACK_LIVRE, &id).is_some(),
                    "{id}"
                );
            }
        }
    }
}
