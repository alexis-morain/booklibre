//! Le fond détaillé d'une carte (K2) : le relief, les eaux, les bois, les
//! routes et les frontières, dessinés depuis le relevé de l'album
//! ([`super::releve`]) sous les épingles et le trajet.
//!
//! **La projection de la carte ne bouge pas** : c'est le fond qui se reprojette
//! dessous. Tout ce qui se posait sur le fond embarqué reste donc à sa place.
//!
//! Deux morceaux, comme dans un atlas : une image ([`Raster`] : relief ombré,
//! mer, bois, trait de côte) et des traits vectoriels (un calque
//! [`Role::Detail`] par trait). L'écran et le PDF posent les mêmes octets et les
//! mêmes chemins.
//!
//! **Aucun réseau ici.** Un relevé qui manque, ou qui ne se lit pas, laisse le
//! fond embarqué et dit pourquoi ([`super::Refus`]).

use super::geometrie::{douglas_peucker, P};
use super::noms::{self, EncresDesNoms, Nom};
use super::palette::Palette;
use super::releve::{self, demercator, mercator, Emprise, Refus, Releve, Trouve};
use super::tuile::{Couche, Genre, Objet};
use super::{Calque, Dessin, Niveau, Page, ReglagesCarte, Role, Style as Trait};
use crate::ornement::{Chemin, Segment};
use rayon::prelude::*;
use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};

/// La définition du relief sur le papier, et ses bornes en pixels. Le plafond
/// tient la mémoire d'un téléphone : au-delà, l'image s'étire un peu.
const PX_PAR_MM: f64 = 2_000.0 / 180.0;
const PX_MIN: f64 = 400.0;
const PX_MAX: f64 = 2_400.0;
/// L'image change de taille par crans : une boîte tirée d'un millimètre ne la
/// refait pas.
const PX_CRAN: f64 = 100.0;
const QUALITE_JPEG: u8 = 93;
/// Les sommets de traits et les croisements de surfaces au plus : un relevé
/// fabriqué ne bloque pas l'app.
const SOMMETS_MAX: usize = 3_000_000;
const CROISEMENTS_MAX: usize = 80_000_000;
/// Ceux d'une seule surface, gardés ensemble en mémoire.
const CROISEMENTS_PAR_SURFACE: usize = 10_000_000;
/// La tolérance des traits, en mm de page.
const TOLERANCE_MM: f64 = 0.02;
/// Les sous-lignes d'un pixel, pour des bords lissés.
const SOUS: usize = 4;
/// Les fonds gardés en mémoire : l'écran redemande les mêmes à chaque geste.
const GARDES: usize = 6;

/// L'image du fond, un JPEG sRGB, étirée à la vue du dessin.
#[derive(Debug, Clone, PartialEq)]
pub struct Raster {
    pub largeur: u32,
    pub hauteur: u32,
    pub jpeg: Vec<u8>,
    /// Les codes des organismes du relief dessiné ([`releve::credits`]).
    pub organismes: BTreeSet<String>,
}

/// L'écran la pose telle quelle, en `data:`.
pub(super) fn en_data<S: serde::Serializer>(
    r: &Option<Arc<Raster>>,
    s: S,
) -> Result<S::Ok, S::Error> {
    match r {
        None => s.serialize_none(),
        Some(r) => s.serialize_str(&format!(
            "data:image/jpeg;base64,{}",
            crate::survol::base64(&r.jpeg)
        )),
    }
}

type Rampe = &'static [(f64, u32)];

/// Les couleurs d'un fond détaillé.
struct Teintes {
    terre: Rampe,
    mer: Rampe,
    /// Un bois et sa force, une ombre et sa force, la force de la lumière.
    bois: (u32, f64),
    ombre: (u32, f64),
    lumiere: f64,
    eau: u32,
    cote: u32,
    /// Grande route, route, frontière, voie ferrée.
    route: u32,
    route2: u32,
    frontiere: u32,
    rail: u32,
    /// Les villes et les sommets.
    nom: u32,
    /// L'intérieur des rues d'une ville, et le halo des noms (K3).
    rue: u32,
    /// Le nom d'une mer ; ceux des villes et des sommets ont l'encre du rail.
    nom_mer: u32,
    /// Les filets d'eau des cartes gravées.
    ondes: Option<u32>,
}

const PAPIER: Teintes = Teintes {
    terre: &[(0.0, 0xf3ecdc), (900.0, 0xeadfc8), (2500.0, 0xf6f1e6)],
    mer: &[(-2500.0, 0xc3d8de), (-200.0, 0xd3e3e5), (0.0, 0xe0ebe9)],
    bois: (0xcdd6b4, 0.55),
    ombre: (0x6b5c49, 0.62),
    lumiere: 0.42,
    eau: 0x9dbcc6,
    cote: 0x5f7d88,
    route: 0xb79a72,
    route2: 0xcdb796,
    frontiere: 0x9a8468,
    rail: 0x6e6353,
    nom: 0x6e6353,
    rue: 0xf6f0e2,
    nom_mer: 0x4a7280,
    ondes: None,
};

const ATLAS: Teintes = Teintes {
    terre: &[
        (0.0, 0xb9cf9f),
        (250.0, 0xd8dea9),
        (700.0, 0xecdca3),
        (1300.0, 0xd6ad78),
        (2000.0, 0xb98a64),
        (2700.0, 0xf4efe9),
    ],
    mer: &[
        (-2700.0, 0x6fa8c9),
        (-1000.0, 0x93c2db),
        (-200.0, 0xb9dcea),
        (0.0, 0xd5ecf2),
    ],
    bois: (0x9dbd84, 0.25),
    ombre: (0x4c3d33, 0.62),
    lumiere: 0.42,
    eau: 0x5b9fc4,
    cote: 0x3f7ea3,
    route: 0xb5533c,
    route2: 0xc98f73,
    frontiere: 0x7a4b6a,
    rail: 0x4a4a42,
    nom: 0x4a4a42,
    rue: 0xf7f3e4,
    nom_mer: 0x1f5475,
    ondes: None,
};

const GRAVURE: Teintes = Teintes {
    terre: &[(0.0, 0xefe2c4), (2500.0, 0xe6d3ab)],
    mer: &[(-3000.0, 0xe9dcbd), (0.0, 0xebdfc3)],
    bois: (0xd8c898, 0.45),
    ombre: (0x5b3f22, 0.85),
    lumiere: 0.42,
    eau: 0x94774e,
    cote: 0x4d351c,
    route: 0x9b7448,
    route2: 0xb89a6e,
    frontiere: 0x7a3b1c,
    rail: 0x6b4f2f,
    nom: 0x4a331a,
    rue: 0xefe2c4,
    nom_mer: 0x7d6038,
    ondes: Some(0x8a6c42),
};

const NUIT: Teintes = Teintes {
    terre: &[(0.0, 0x22314f), (1200.0, 0x2d4066), (2600.0, 0x4a608a)],
    mer: &[(-2500.0, 0x0a1226), (0.0, 0x111c36)],
    bois: (0x24405a, 0.5),
    ombre: (0x060b18, 0.75),
    lumiere: 0.12,
    eau: 0x11203d,
    cote: 0x7e9cc4,
    route: 0xc9a25e,
    route2: 0x6f6a63,
    frontiere: 0x8c9cb8,
    rail: 0xaebbd0,
    nom: 0xaebbd0,
    rue: 0x1b2844,
    nom_mer: 0x7d9ac4,
    ondes: None,
};

const GRIS: Teintes = Teintes {
    terre: &[(0.0, 0xf4f4f4), (900.0, 0xebebeb), (2500.0, 0xfafafa)],
    mer: &[(-2500.0, 0xd2d2d2), (-200.0, 0xdedede), (0.0, 0xe6e6e6)],
    bois: (0xd6d6d6, 0.55),
    ombre: (0x4a4a4a, 0.62),
    lumiere: 0.42,
    eau: 0xb4b4b4,
    cote: 0x5a5a5a,
    route: 0x7d7d7d,
    route2: 0xb0b0b0,
    frontiere: 0x6a6a6a,
    rail: 0x5a5a5a,
    nom: 0x5a5a5a,
    rue: 0xffffff,
    nom_mer: 0x5a5a5a,
    ondes: None,
};

/// Les teintes d'une palette : un style de fond n'est rien d'autre (K3). Thème
/// prend celles du papier, ses épingles et son trajet gardent l'accent.
fn teintes(p: Palette) -> &'static Teintes {
    match p {
        Palette::Papier | Palette::Theme => &PAPIER,
        Palette::Atlas => &ATLAS,
        Palette::Sepia => &GRAVURE,
        Palette::Nuit => &NUIT,
        Palette::EncreNoire => &GRIS,
    }
}

/// Remplace le fond embarqué par le fond détaillé, ou dit pourquoi non.
pub(super) fn poser(mut d: Dessin, r: &ReglagesCarte, page: &Page) -> (Dessin, Option<Arc<Fond>>) {
    match fond(&d, r, page) {
        Ok(f) => {
            d.calques.retain(|c| {
                !matches!(
                    c.role,
                    Role::Terre | Role::Lacs | Role::Rivieres | Role::Frontieres | Role::Cotes
                )
            });
            d.calques.splice(0..0, f.calques.iter().cloned());
            d.raster = Some(f.raster.clone());
            (d, Some(f))
        }
        Err(r) => {
            d.fond_refus = Some(r);
            (d, None)
        }
    }
}

pub(super) struct Fond {
    raster: Arc<Raster>,
    calques: Vec<Calque>,
    /// Ce que [`noms::poser`] écrit, une fois le reste en place (K3).
    pub noms: Vec<Nom>,
    pub encres: EncresDesNoms,
}

/// Tout ce dont un fond dépend ; les flottants par leurs bits.
type Cle = (
    (std::path::PathBuf, u64, Option<std::time::SystemTime>),
    (Palette, bool, bool),
    (usize, usize),
    Vec<u64>,
);

fn fond(d: &Dessin, r: &ReglagesCarte, page: &Page) -> Result<Arc<Fond>, Refus> {
    static GARDE: Mutex<Vec<(Cle, Arc<Fond>)>> = Mutex::new(Vec::new());
    let e = Emprise::de(d)?;
    let trouve = releve::trouver(page.fonds.ok_or(Refus::Absent)?, &e)?;
    let [_, _, w, h] = d.viewbox;
    let k = page.largeur_mm / w;
    let grand = w.max(h);
    let cran = ((grand * k * PX_PAR_MM / PX_CRAN).ceil() * PX_CRAN).clamp(PX_MIN, PX_MAX);
    let px = |cote: f64| ((cote / grand * cran).round() as usize).max(1);
    let taille = (px(w), px(h));
    let lat = d.position(0.5, 0.5).lat;
    let cle: Cle = (
        trouve.marque.clone(),
        (r.palette, r.relief, r.routes),
        taille,
        [
            d.plan[0],
            d.plan[1],
            d.plan[2],
            w,
            h,
            k,
            d.projection.lon0(),
            lat,
        ]
        .map(f64::to_bits)
        .to_vec(),
    );
    let garde = || GARDE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, f)) = garde().iter().find(|(c, _)| *c == cle) {
        return Ok(f.clone());
    }
    // Hors du verrou : deux dessins en même temps calculent deux fois, sans
    // s'attendre.
    let f = Arc::new(Vue::nouvelle(d, &trouve, k, taille)?.dessiner(teintes(r.palette), r)?);
    let mut g = garde();
    if g.len() >= GARDES {
        g.remove(0);
    }
    g.push((cle, f.clone()));
    Ok(f)
}

/// Le cadre d'une carte sur son relevé.
pub(super) struct Vue<'a> {
    pub d: &'a Dessin,
    releve: Releve,
    tour: f64,
    /// Les mm de page d'un mm de dessin.
    k: f64,
    taille: (usize, usize),
    ville: bool,
}

type Plan = Vec<f32>;

impl<'a> Vue<'a> {
    fn nouvelle(d: &'a Dessin, t: &Trouve, k: f64, taille: (usize, usize)) -> Result<Self, Refus> {
        Ok(Vue {
            d,
            releve: t.lire().ok_or(Refus::Illisible)?,
            tour: t.tour,
            k,
            taille,
            ville: d.niveau == Niveau::Ville,
        })
    }

    /// Un point du monde de Mercator, en mm de dessin.
    fn mm(&self, u: f64, v: f64) -> P {
        let (lon, lat) = demercator(u + self.tour, v);
        let (x, y) = self
            .d
            .projection
            .projeter(lon - self.d.projection.lon0(), lat);
        let [x0, y1, e] = self.d.plan;
        ((x - x0) * e, (y1 - y) * e)
    }

    /// Les pixels d'un mm de dessin.
    fn px_par_mm(&self) -> f64 {
        self.taille.0 as f64 / self.d.viewbox[2]
    }

    /// Les objets d'une couche, avec de quoi placer leurs points.
    pub(super) fn objets<'b>(
        &'b self,
        nom: &'b str,
        genre: Genre,
    ) -> impl Iterator<Item = (&'b Couche, &'b Objet, impl Fn((i32, i32)) -> P + 'b)> + 'b {
        let plage = self.releve.traits;
        let n = (1i64 << plage.z) as f64;
        plage
            .tuiles()
            .zip(&self.releve.tuiles)
            .flat_map(move |((tx, ty), couches)| {
                couches
                    .iter()
                    .filter(move |c| c.nom == nom)
                    .flat_map(move |c| {
                        let e = f64::from(c.etendue);
                        c.objets
                            .iter()
                            .filter(move |o| o.genre == genre)
                            .map(move |o| {
                                let place = move |(x, y): (i32, i32)| {
                                    self.mm(
                                        (tx as f64 + f64::from(x) / e) / n,
                                        (ty as f64 + f64::from(y) / e) / n,
                                    )
                                };
                                (c, o, place)
                            })
                    })
            })
    }

    /// La part de chaque pixel que couvrent les surfaces retenues, 0..1.
    fn masque(
        &self,
        nom: &str,
        ok: impl Fn(&str) -> bool,
        reste: &mut usize,
    ) -> Result<Plan, Refus> {
        let (l, h) = self.taille;
        let q = self.px_par_mm();
        let mut plan = vec![0f32; l * h];
        let mut ligne = vec![0f32; l];
        let mut croisements: Vec<(u32, f32, i8)> = Vec::new();
        for (c, o, place) in self.objets(nom, Genre::Surface) {
            if !ok(c.texte(o, "class")) {
                continue;
            }
            croisements.clear();
            for anneau in &o.chemins {
                let pts: Vec<P> = anneau
                    .iter()
                    .map(|&p| {
                        let (x, y) = place(p);
                        (x * q, y * q * SOUS as f64)
                    })
                    .collect();
                for (i, &a) in pts.iter().enumerate() {
                    let b = pts[(i + 1) % pts.len()];
                    let (haut, bas, sens) = if a.1 < b.1 { (a, b, 1) } else { (b, a, -1) };
                    // Les centres des sous-lignes que ce côté traverse.
                    let debut = (haut.1 - 0.5).ceil().max(0.0) as usize;
                    let fin = (bas.1 - 0.5).ceil().clamp(0.0, (h * SOUS) as f64) as usize;
                    *reste = reste
                        .checked_sub(1 + fin.saturating_sub(debut))
                        .ok_or(Refus::Illisible)?;
                    if croisements.len() + fin.saturating_sub(debut) > CROISEMENTS_PAR_SURFACE {
                        return Err(Refus::Illisible);
                    }
                    let pente = (bas.0 - haut.0) / (bas.1 - haut.1);
                    for s in debut..fin {
                        let x = haut.0 + (s as f64 + 0.5 - haut.1) * pente;
                        croisements.push((s as u32, x.clamp(0.0, l as f64) as f32, sens));
                    }
                }
            }
            croisements.sort_unstable_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
            let mut i = 0;
            while i < croisements.len() {
                let y = croisements[i].0 as usize / SOUS;
                ligne.fill(0.0);
                let mut tours = 0i32;
                while i < croisements.len() && croisements[i].0 as usize / SOUS == y {
                    let (s, x, sens) = croisements[i];
                    tours += i32::from(sens);
                    i += 1;
                    match croisements.get(i) {
                        Some(&(s2, x2, _)) if s2 == s => {
                            if tours != 0 {
                                couvrir(&mut ligne, x, x2);
                            }
                        }
                        _ => tours = 0,
                    }
                }
                for (p, v) in plan[y * l..(y + 1) * l].iter_mut().zip(&ligne) {
                    *p = p.max(v.min(1.0));
                }
            }
        }
        Ok(plan)
    }

    /// Les altitudes aux pixels de l'image, en mètres.
    fn altitudes(&self) -> Plan {
        let (l, h) = self.taille;
        let r = &self.releve.relief;
        let n = (1i64 << r.z) as f64 * 256.0;
        let (gl, gh) = r.cotes();
        let (gl, gh) = (gl * 256, gh * 256);
        let [x0, y1, e] = self.d.plan;
        let q = self.px_par_mm();
        let lon0 = self.d.projection.lon0();
        // Les deux projections d'une carte détaillée séparent les axes : une
        // colonne est un méridien, une ligne un parallèle.
        let monde = |i: f64, j: f64| {
            let (lon, lat) = self
                .d
                .projection
                .inverse_partout(x0 + i / q / e, y1 - j / q / e);
            let (u, v) = mercator(lon + lon0, lat);
            (
                (u - self.tour) * n - r.x0 as f64 * 256.0 - 0.5,
                v * n - r.y0 as f64 * 256.0 - 0.5,
            )
        };
        let case = |t: f64, max: usize| {
            let t = t.clamp(0.0, (max - 1) as f64);
            let i = (t as usize).min(max.saturating_sub(2));
            (i, (t - i as f64) as f32)
        };
        let xs: Vec<_> = (0..l)
            .map(|i| case(monde(i as f64 + 0.5, h as f64 / 2.0).0, gl))
            .collect();
        let mut s = vec![0f32; l * h];
        s.par_chunks_mut(l).enumerate().for_each(|(j, ligne)| {
            let (y, fy) = case(monde(l as f64 / 2.0, j as f64 + 0.5).1, gh);
            let a = &self.releve.altitudes[y * gl..];
            for (p, &(x, fx)) in ligne.iter_mut().zip(&xs) {
                let haut = a[x] + (a[x + 1] - a[x]) * fx;
                let bas = a[gl + x] + (a[gl + x + 1] - a[gl + x]) * fx;
                *p = haut + (bas - haut) * fy;
            }
        });
        s
    }

    fn dessiner(&self, t: &Teintes, r: &ReglagesCarte) -> Result<Fond, Refus> {
        Ok(Fond {
            raster: Arc::new(self.raster(t, r.relief)?),
            calques: self.traits(t, r.routes)?,
            noms: noms::relever(self),
            encres: EncresDesNoms {
                halo: encre(t.rue),
                terre: encre(t.nom),
                mer: encre(t.nom_mer),
            },
        })
    }

    fn raster(&self, t: &Teintes, relief: bool) -> Result<Raster, Refus> {
        let (l, h) = self.taille;
        // Les pixels d'un mm de page : les flous se comptent sur le papier.
        let q = self.px_par_mm() / self.k;
        let mut reste = CROISEMENTS_MAX;
        let eau = self.masque("water", |_| true, &mut reste)?;
        let mut bois = self.masque("landcover", |c| c == "wood", &mut reste)?;
        if self.ville {
            let herbe = self.masque("landcover", |c| c == "grass", &mut reste)?;
            for (b, v) in bois.iter_mut().zip(herbe) {
                *b = b.max(v * 0.7);
            }
        }
        let brut = self.altitudes();
        let alt = flou(&brut, l, 0.126 * q);
        let mer = if self.ville {
            None
        } else {
            let fonds: Plan = brut.iter().map(|a| a.min(0.0)).collect();
            Some(flou(&fonds, l, 1.26 * q))
        };
        let ondes = t.ondes.filter(|_| !self.ville).map(|c| {
            let rive = distances(&eau, l);
            (couleur(c), rive)
        });

        let metres = (self.d.km_par_mm() * 1000.0 / self.px_par_mm()) as f32;
        // Plus le pas est grand, plus les pentes s'aplatissent : le relief se
        // force avec lui, 1,3 fois pour une ville, 2,2 pour une île.
        let force = 2.2 * (f64::from(metres) * q / PX_PAR_MM / 112.0).powf(0.185) as f32;
        let al = 42f32.to_radians();
        let plat = al.sin();
        let soleils = [(315f32, 0.6f32), (270.0, 0.2), (0.0, 0.2)].map(|(az, p)| {
            let a = az.to_radians();
            (a.sin(), a.cos(), p)
        });
        let (bois_c, ombre_c) = (couleur(t.bois.0), couleur(t.ombre.0));
        let (eau_c, cote_c) = (couleur(t.eau), couleur(t.cote));
        let bord = |i: usize| (1.0 - (eau[i] - 0.5).abs() * 2.0).clamp(0.0, 1.0);

        let mut pixels = vec![0u8; l * h * 3];
        pixels
            .par_chunks_mut(l * 3)
            .enumerate()
            .for_each(|(y, ligne)| {
                for (x, sortie) in ligne.chunks_exact_mut(3).enumerate() {
                    let i = y * l + x;
                    let (g, d) = (x.saturating_sub(1), (x + 1).min(l - 1));
                    let (n, s) = (y.saturating_sub(1), (y + 1).min(h - 1));
                    let pas = |a: usize, b: usize| (b.max(a + 1) - a) as f32 * metres;
                    let gx = (alt[y * l + d] - alt[y * l + g]) / pas(g, d) * force;
                    let gy = (alt[s * l + x] - alt[n * l + x]) / pas(n, s) * force;
                    let nz = 1.0 / (1.0 + gx * gx + gy * gy).sqrt();
                    let clair: f32 = soleils
                        .iter()
                        .map(|&(sin, cos, p)| {
                            p * ((-gx * sin + gy * cos) * nz * al.cos() + nz * al.sin())
                                .clamp(0.0, 1.0)
                        })
                        .sum();
                    // Sans relief, la plaine partout : ni ombre ni altitude.
                    let (altitude, clair) = if relief { (alt[i], clair) } else { (0.0, plat) };
                    let mut c = rampe(altitude.max(0.0), t.terre);
                    c = meler(c, bois_c, bois[i] * t.bois.1 as f32);
                    c = meler(
                        c,
                        ombre_c,
                        ((plat - clair) / plat).clamp(0.0, 1.0) * t.ombre.1 as f32,
                    );
                    c = meler(
                        c,
                        [255.0; 3],
                        ((clair - plat) / (1.0 - plat)).clamp(0.0, 1.0) * t.lumiere as f32,
                    );
                    if eau[i] > 0.0 {
                        let mut m = mer.as_ref().map_or(eau_c, |m| rampe(m[i], t.mer));
                        if let Some((encre, rive)) = &ondes {
                            let r = rive[i] / q as f32;
                            for (k, o) in [0.7f32, 1.5, 2.5, 3.8, 5.4, 7.4].iter().enumerate() {
                                let f = (1.0 - (r - o).abs() / 0.11).clamp(0.0, 1.0);
                                m = meler(m, *encre, f * (0.75 - k as f32 * 0.11));
                            }
                        }
                        c = meler(c, m, eau[i]);
                    }
                    let b = bord(i)
                        .max(bord(y * l + g))
                        .max(bord(n * l + x))
                        .max(bord(n * l + g));
                    c = meler(c, cote_c, b * if self.ville { 0.35 } else { 0.85 });
                    for (s, v) in sortie.iter_mut().zip(c) {
                        *s = v.clamp(0.0, 255.0) as u8;
                    }
                }
            });
        let mut jpeg = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, QUALITE_JPEG)
            .encode(&pixels, l as u32, h as u32, image::ExtendedColorType::Rgb8)
            .map_err(|_| Refus::Illisible)?;
        Ok(Raster {
            largeur: l as u32,
            hauteur: h as u32,
            jpeg,
            organismes: self.releve.organismes.clone(),
        })
    }

    /// Les traits, dans l'ordre où ils se posent.
    fn traits(&self, t: &Teintes, routes: bool) -> Result<Vec<Calque>, Refus> {
        let mut reste = SOMMETS_MAX;
        let mut calques = Vec::new();
        let mut poser = |couche: &str,
                         ok: &dyn Fn(&Couche, &Objet) -> bool,
                         traits: &[(u32, f64, Option<[f64; 2]>)]|
         -> Result<(), Refus> {
            if couche == "transportation" && !routes {
                return Ok(());
            }
            let chemins = self.lignes(couche, ok, &mut reste)?;
            if chemins.is_empty() {
                return Ok(());
            }
            for &(teinte, epaisseur, pointille) in traits {
                let mut c = Calque::de(Role::Detail, chemins.clone()).choisie(encre(teinte));
                c.style = Trait::Tracer {
                    epaisseur_mm: epaisseur / self.k,
                    pointille: pointille.map(|p| p.map(|v| v / self.k)),
                };
                calques.push(c);
            }
            Ok(())
        };
        let route = |classes: &'static [&'static str]| {
            move |c: &Couche, o: &Objet| {
                classes.contains(&c.texte(o, "class")) && c.texte(o, "brunnel") != "tunnel"
            }
        };
        const GRANDES: &[&str] = &["primary", "trunk", "motorway"];
        if self.ville {
            poser("waterway", &|_, _| true, &[(t.eau, 0.35, None)])?;
            poser(
                "transportation",
                &route(&["minor", "service", "tertiary"]),
                &[(t.rue, 0.28, None)],
            )?;
            poser(
                "transportation",
                &route(&["secondary"]),
                &[(t.rue, 0.6, None)],
            )?;
            poser(
                "transportation",
                &route(GRANDES),
                &[(t.route2, 1.15, None), (t.rue, 0.75, None)],
            )?;
            poser(
                "transportation",
                &route(&["rail"]),
                &[(t.rail, 0.25, Some([1.2, 0.7]))],
            )?;
        } else {
            poser(
                "waterway",
                &|c, o| c.texte(o, "class") == "river",
                &[(t.eau, 0.28, None)],
            )?;
            poser(
                "transportation",
                &route(&["secondary"]),
                &[(t.route2, 0.22, None)],
            )?;
            poser("transportation", &route(GRANDES), &[(t.route, 0.42, None)])?;
            poser(
                "boundary",
                &|c, o| {
                    c.nombre(o, "admin_level") == Some(2.0)
                        && c.nombre(o, "maritime").unwrap_or(0.0) == 0.0
                },
                &[(t.frontiere, 0.4, Some([1.6, 0.8]))],
            )?;
        }
        Ok(calques)
    }

    /// Les lignes retenues, rognées au cadre, en un seul chemin : un trait de
    /// dix mille rues reste un objet pour l'écran comme pour le PDF.
    fn lignes(
        &self,
        couche: &str,
        ok: &dyn Fn(&Couche, &Objet) -> bool,
        reste: &mut usize,
    ) -> Result<Vec<Chemin>, Refus> {
        let [_, _, l, h] = self.d.viewbox;
        let cadre = super::geometrie::Rect {
            x0: 0.0,
            y0: 0.0,
            x1: l,
            y1: h,
        };
        // Au centième de mm : rien ne s'y voit, et le fichier maigrit.
        let r2 = |v: f64| (v * 100.0).round() / 100.0;
        let mut segments = Vec::new();
        for (c, o, place) in self.objets(couche, Genre::Ligne) {
            if !ok(c, o) {
                continue;
            }
            for ligne in &o.chemins {
                *reste = reste.checked_sub(ligne.len()).ok_or(Refus::Illisible)?;
                let pts: Vec<P> = ligne.iter().map(|&p| place(p)).collect();
                for m in cadre.ligne(&pts) {
                    let m: Vec<P> = douglas_peucker(&m, TOLERANCE_MM / self.k)
                        .into_iter()
                        .map(|(x, y)| (r2(x), r2(y)))
                        .collect();
                    let m = super::dedoublonner(&m);
                    if m.len() < 2 {
                        continue;
                    }
                    segments.extend(m.iter().enumerate().map(|(i, &(x, y))| {
                        if i == 0 {
                            Segment::Vers { x, y }
                        } else {
                            Segment::Ligne { x, y }
                        }
                    }));
                }
            }
        }
        Ok(if segments.is_empty() {
            Vec::new()
        } else {
            vec![Chemin {
                segments,
                evenodd: false,
            }]
        })
    }
}

/// Ajoute à une ligne de pixels la part que couvre une sous-ligne de `a` à `b`.
fn couvrir(ligne: &mut [f32], a: f32, b: f32) {
    const PART: f32 = 1.0 / SOUS as f32;
    if b <= a {
        return;
    }
    let (i, j) = (a as usize, (b as usize).min(ligne.len() - 1));
    if i >= j {
        ligne[i.min(ligne.len() - 1)] += (b - a) * PART;
        return;
    }
    ligne[i] += (i as f32 + 1.0 - a) * PART;
    ligne[i + 1..j].iter_mut().for_each(|p| *p += PART);
    ligne[j] += (b - j as f32) * PART;
}

fn couleur(c: u32) -> [f32; 3] {
    [(c >> 16) as u8, (c >> 8) as u8, c as u8].map(f32::from)
}

fn encre(c: u32) -> String {
    format!("#{c:06x}")
}

fn meler(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t)
}

fn rampe(v: f32, arrets: Rampe) -> [f32; 3] {
    let v = f64::from(v);
    let i = arrets.partition_point(|a| a.0 <= v);
    match (i.checked_sub(1).map(|i| arrets[i]), arrets.get(i)) {
        (Some(a), Some(b)) => meler(couleur(a.1), couleur(b.1), ((v - a.0) / (b.0 - a.0)) as f32),
        (Some(a), None) => couleur(a.1),
        (None, Some(b)) => couleur(b.1),
        (None, None) => [0.0; 3],
    }
}

/// Un flou gaussien, les bords prolongés.
fn flou(plan: &[f32], l: usize, sigma: f64) -> Plan {
    let h = plan.len() / l;
    let rayon = (4.0 * sigma).ceil().max(1.0) as usize;
    let poids: Vec<f32> = (0..=rayon)
        .map(|i| (-((i * i) as f64) / (2.0 * sigma * sigma).max(1e-9)).exp() as f32)
        .collect();
    let somme = poids[0] + 2.0 * poids[1..].iter().sum::<f32>();
    let mut a = vec![0f32; plan.len()];
    a.par_chunks_mut(l).enumerate().for_each(|(y, sortie)| {
        let ligne = &plan[y * l..(y + 1) * l];
        for (x, s) in sortie.iter_mut().enumerate() {
            let mut v = ligne[x] * poids[0];
            for (k, p) in poids.iter().enumerate().skip(1) {
                v += (ligne[x.saturating_sub(k)] + ligne[(x + k).min(l - 1)]) * p;
            }
            *s = v / somme;
        }
    });
    let mut b = vec![0f32; plan.len()];
    b.par_chunks_mut(l).enumerate().for_each(|(y, sortie)| {
        for (k, p) in poids.iter().enumerate() {
            let (n, s) = (y.saturating_sub(k) * l, (y + k).min(h - 1) * l);
            let p = if k == 0 { p / 2.0 } else { *p } / somme;
            for ((o, u), v) in sortie.iter_mut().zip(&a[n..n + l]).zip(&a[s..s + l]) {
                *o += (u + v) * p;
            }
        }
    });
    b
}

/// La distance de chaque pixel d'eau à la terre, en pixels (Felzenszwalb et
/// Huttenlocher, deux passes de paraboles).
fn distances(eau: &[f32], l: usize) -> Plan {
    const LOIN: f32 = 1e12;
    let h = eau.len() / l;
    let mut colonnes = vec![0f32; eau.len()];
    colonnes
        .par_chunks_mut(h)
        .enumerate()
        .for_each(|(x, sortie)| {
            let f: Plan = (0..h)
                .map(|y| if eau[y * l + x] > 0.5 { LOIN } else { 0.0 })
                .collect();
            parabole(&f, sortie);
        });
    let mut s = vec![0f32; eau.len()];
    s.par_chunks_mut(l).enumerate().for_each(|(y, sortie)| {
        let f: Plan = (0..l).map(|x| colonnes[x * h + y]).collect();
        parabole(&f, sortie);
        sortie.iter_mut().for_each(|v| *v = v.sqrt());
    });
    s
}

fn parabole(f: &[f32], sortie: &mut [f32]) {
    let f = |i: usize| f64::from(f[i]);
    let croise = |p: usize, q: usize| {
        let (a, b) = (p as f64, q as f64);
        ((f(q) + b * b) - (f(p) + a * a)) / (2.0 * (b - a))
    };
    let (mut sommets, mut debuts) = (vec![0usize], vec![f64::NEG_INFINITY]);
    for q in 1..sortie.len() {
        let mut s = croise(sommets[sommets.len() - 1], q);
        while s <= debuts[debuts.len() - 1] {
            sommets.pop();
            debuts.pop();
            s = croise(sommets[sommets.len() - 1], q);
        }
        sommets.push(q);
        debuts.push(s);
    }
    let mut k = 0;
    for (q, o) in sortie.iter_mut().enumerate() {
        while k + 1 < debuts.len() && debuts[k + 1] < q as f64 {
            k += 1;
        }
        let d = q as f64 - sommets[k] as f64;
        *o = (d * d + f(sommets[k])) as f32;
    }
}

#[cfg(test)]
#[path = "detail/tests.rs"]
pub(in crate::carte) mod tests;
