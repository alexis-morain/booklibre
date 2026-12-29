//! Le relevé d'un fond détaillé (K2) : ce qu'une carte télécharge une fois, et
//! ce que l'album en garde dans `cartes/`, à côté d'`album.json`.
//!
//! **Un seul endroit parle au réseau, [`telecharger`]**, et rien dans le moteur
//! ne l'appelle : ni l'ouverture, ni l'écran, ni l'export. Le reste lit des
//! fichiers.
//!
//! Un relevé porte **des données, pas une image** : les couches utiles des
//! tuiles OpenStreetMap (schéma OpenMapTiles, servies par OpenFreeMap) et la
//! grille des altitudes (Terrain Tiles). Changer de palette ou de taille se
//! redessine donc hors ligne.
//!
//! Les conditions d'OpenFreeMap (19/12/2026) bornent un téléchargement :
//! [`TUILES_MAX`] tuiles, [`OCTETS_MAX`] octets, [`PARALLELES`] requêtes à la
//! fois, un `User-Agent` propre à l'application. Les deux sources comptent ici
//! dans les mêmes plafonds.
//!
//! **Une tuile reçue et un fichier relu sont des données non fiables** : tailles
//! bornées avant lecture, décompression bornée, dimensions vérifiées avant
//! toute allocation.

use super::tuile::{self, Couche};
use super::{Dessin, Niveau};
use crate::voyage::lien::Transport;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::Duration;

/// Le dossier des relevés, dans celui de l'album.
pub const DOSSIER: &str = "cartes";
const EXTENSION: &str = "fond";

/// Les plafonds d'OpenFreeMap pour un téléchargement.
pub const TUILES_MAX: usize = 3_000;
pub const OCTETS_MAX: u64 = 50_000_000;
pub const PARALLELES: usize = 4;
/// Ce qu'une carte demande au plus, les deux sources ensemble.
pub const TUILES_PAR_CARTE: usize = 200;
const TUILE_TRAITS_MAX: u64 = 3_000_000;
const TUILE_RELIEF_MAX: u64 = 400_000;
const INDEX_MAX: u64 = 1_000_000;
const ESSAIS: u32 = 3;

const INDEX: &str = "https://tiles.openfreemap.org/planet";
const PREFIXE_TRAITS: &str = "https://tiles.openfreemap.org/planet/";
const SUFFIXE_TRAITS: &str = "/{z}/{x}/{y}.pbf";
const RELIEF: &str = "https://s3.amazonaws.com/elevation-tiles-prod/terrarium";
const ENTETE_SOURCES: &str = "x-amz-meta-x-imagery-sources";

/// Les zooms les plus fins des deux sources qui servent au dessin.
const ZOOM_TRAITS_MAX: i32 = 14;
const ZOOM_RELIEF_MAX: i32 = 12;
/// Les pixels de relief visés sur le plus grand côté d'une carte.
const RELIEF_PX: f64 = 2_000.0;
const COTE_TUILE: usize = 256;
const EQUATEUR_M: f64 = 40_075_016.7;

const MAGIE: &[u8; 8] = b"BLFOND2\n";
const FICHIER_MAX: u64 = 80_000_000;
const ENTETE_MAX: usize = 64 * 1024;
const TRAITS_MAX: u64 = OCTETS_MAX;
/// Ce que les traits d'un relevé prennent en mémoire, une fois lus.
const MEMOIRE_MAX: usize = 250_000_000;
/// Un dossier où quelqu'un a versé mille fichiers ne ralentit pas chaque dessin.
const FICHIERS_MAX: usize = 400;

/// Les couches gardées des tuiles : celles que `detail.rs` dessine, et les noms
/// que `noms.rs` pose (K3). En changer relève [`MAGIE`].
const COUCHES: [&str; 8] = [
    "water",
    "landcover",
    "waterway",
    "transportation",
    "boundary",
    "place",
    "mountain_peak",
    "water_name",
];

/// Pourquoi une carte qui demande le fond détaillé porte le fond embarqué.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Refus {
    /// Une carte du monde n'a pas de fond détaillé.
    Monde,
    /// Le cadre dépasse 85° de latitude, où les tuiles s'arrêtent.
    Pole,
    /// Aucun relevé de l'album ne couvre ce cadre : à télécharger.
    Absent,
    /// Le relevé qui le couvre a été pris de trop loin : à reprendre.
    TropGrossier,
    /// Un relevé est abîmé : à reprendre.
    Illisible,
}

/// Le cadre d'une carte dans le monde de Mercator (0..1, `v` vers le bas).
/// `u` ne s'enroule pas : un cadre à cheval sur l'antiméridien reste d'un bloc.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Emprise {
    pub u0: f64,
    pub u1: f64,
    pub v0: f64,
    pub v1: f64,
    /// Le plus grand côté, en mètres au sol, et le parallèle du milieu.
    cote_m: f64,
    lat: f64,
}

/// Les tuiles s'arrêtent un peu plus haut, à 85,05°.
const LATITUDE_MAX: f64 = 85.0;

pub(super) fn mercator(lon: f64, lat: f64) -> (f64, f64) {
    let phi = lat.clamp(-LATITUDE_MAX, LATITUDE_MAX).to_radians();
    (
        (lon + 180.0) / 360.0,
        (1.0 - phi.tan().asinh() / std::f64::consts::PI) / 2.0,
    )
}

/// `(longitude, latitude)` d'un point du monde de Mercator.
pub(super) fn demercator(u: f64, v: f64) -> (f64, f64) {
    (
        u * 360.0 - 180.0,
        ((1.0 - 2.0 * v) * std::f64::consts::PI)
            .sinh()
            .atan()
            .to_degrees(),
    )
}

impl Emprise {
    pub(super) fn de(d: &Dessin) -> Result<Emprise, Refus> {
        if d.niveau == Niveau::Monde {
            return Err(Refus::Monde);
        }
        let [x0, y1, e] = d.plan;
        let [_, _, w, h] = d.viewbox;
        let (l0, haut) = d.projection.inverse(x0, y1).ok_or(Refus::Pole)?;
        let (l1, bas) = d
            .projection
            .inverse(x0 + w / e, y1 - h / e)
            .ok_or(Refus::Pole)?;
        if haut > LATITUDE_MAX || bas < -LATITUDE_MAX {
            return Err(Refus::Pole);
        }
        let lon0 = d.projection.lon0();
        let (u0, v0) = mercator(lon0 + l0, haut);
        let (u1, v1) = mercator(lon0 + l1, bas);
        let s = Emprise {
            u0,
            u1,
            v0,
            v1,
            cote_m: d.km_par_mm() * 1000.0 * w.max(h),
            lat: (haut + bas) / 2.0,
        };
        if s.u1 > s.u0 && s.u1 - s.u0 <= 1.0 && s.v1 > s.v0 && s.cote_m.is_finite() {
            Ok(s)
        } else {
            Err(Refus::Monde)
        }
    }

    /// Les tuiles à prendre : les traits quatre par côté environ, le relief au
    /// pixel de l'image, moins fin tant que la carte dépasse son compte.
    fn plages(&self) -> (Plage, Plage) {
        let tour = EQUATEUR_M * self.lat.to_radians().cos();
        let zoom = |v: f64, max: i32| (v.log2().round() as i32).clamp(0, max);
        let mut zt = zoom(4.0 * tour / self.cote_m, ZOOM_TRAITS_MAX);
        let mut zr = zoom(
            tour * RELIEF_PX / (COTE_TUILE as f64 * self.cote_m),
            ZOOM_RELIEF_MAX,
        );
        loop {
            let (t, r) = (Plage::de(self, zt), Plage::de(self, zr));
            if t.nombre() + r.nombre() <= TUILES_PAR_CARTE || (zt == 0 && zr == 0) {
                return (t, r);
            }
            if r.nombre() >= t.nombre() {
                zr = (zr - 1).max(0);
            } else {
                zt = (zt - 1).max(0);
            }
        }
    }
}

/// Un rectangle de tuiles, bornes comprises. `x` ne s'enroule pas non plus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Plage {
    pub z: i32,
    pub x0: i64,
    pub y0: i64,
    pub x1: i64,
    pub y1: i64,
}

impl Plage {
    fn de(e: &Emprise, z: i32) -> Plage {
        let n = (1i64 << z) as f64;
        let y = |v: f64| ((v * n).floor() as i64).clamp(0, n as i64 - 1);
        Plage {
            z,
            x0: (e.u0 * n).floor() as i64,
            x1: ((e.u1 * n).ceil() as i64 - 1).max((e.u0 * n).floor() as i64),
            y0: y(e.v0),
            y1: y(e.v1),
        }
    }

    pub(super) fn cotes(&self) -> (usize, usize) {
        (
            (self.x1 - self.x0 + 1) as usize,
            (self.y1 - self.y0 + 1) as usize,
        )
    }

    fn nombre(&self) -> usize {
        let (l, h) = self.cotes();
        l * h
    }

    /// Une plage lue dans un fichier : tout ce qui suit compte sur ces bornes.
    fn valide(&self, zoom_max: i32) -> bool {
        let n = 1i64 << self.z.clamp(0, zoom_max);
        (0..=zoom_max).contains(&self.z)
            && (-n..=2 * n).contains(&self.x0)
            && (self.x0..=self.x0 + n).contains(&self.x1)
            && (0..n).contains(&self.y0)
            && (self.y0..n).contains(&self.y1)
            && self.nombre() <= TUILES_PAR_CARTE
    }

    fn couvre(&self, e: &Emprise, tour: f64) -> bool {
        const JEU: f64 = 1e-6;
        let n = (1i64 << self.z) as f64;
        (e.u0 - tour) * n >= self.x0 as f64 - JEU
            && (e.u1 - tour) * n <= self.x1 as f64 + 1.0 + JEU
            && e.v0 * n >= self.y0 as f64 - JEU
            && e.v1 * n <= self.y1 as f64 + 1.0 + JEU
    }

    /// Les tuiles, ligne par ligne.
    pub(super) fn tuiles(self) -> impl Iterator<Item = (i64, i64)> {
        (self.y0..=self.y1).flat_map(move |y| (self.x0..=self.x1).map(move |x| (x, y)))
    }
}

/// L'en-tête d'un relevé, en JSON : lisible sans décompresser le reste.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct EnTete {
    traits: Plage,
    relief: Plage,
    /// Les mètres d'un pas d'altitude.
    pas_m: f64,
    /// Les codes des organismes du relief ; `inconnu` quand une tuile n'a rien
    /// dit ([`credits`]).
    organismes: BTreeSet<String>,
    /// Les octets de chaque tuile de traits, décompressés, dans l'ordre.
    tailles: Vec<u32>,
    /// Les octets compressés des traits ; les altitudes suivent.
    traits_octets: u64,
}

impl EnTete {
    fn valide(&self) -> bool {
        self.traits.valide(ZOOM_TRAITS_MAX)
            && self.relief.valide(ZOOM_RELIEF_MAX)
            && self.pas_m.is_finite()
            && (0.01..=100.0).contains(&self.pas_m)
            && self.tailles.len() == self.traits.nombre()
            && self.tailles.iter().map(|&t| u64::from(t)).sum::<u64>() <= TRAITS_MAX
            && self.traits_octets <= FICHIER_MAX
    }
}

/// Un relevé trouvé pour un cadre, son corps pas encore lu.
#[derive(Debug)]
pub(super) struct Trouve {
    chemin: PathBuf,
    entete: EnTete,
    /// Les tours du monde entre le cadre et le fichier.
    pub tour: f64,
    /// Ce qui change quand le fichier change.
    pub marque: (PathBuf, u64, Option<std::time::SystemTime>),
}

/// Un relevé en mémoire.
#[derive(Debug)]
pub(super) struct Releve {
    pub traits: Plage,
    pub tuiles: Vec<Vec<Couche>>,
    pub relief: Plage,
    /// Les altitudes en mètres, ligne par ligne, 256 par tuile.
    pub altitudes: Vec<f32>,
    pub organismes: BTreeSet<String>,
}

/// Le relevé de `dossier` qui couvre le cadre, le plus proche du niveau de
/// détail voulu.
pub(super) fn trouver(dossier: &Path, e: &Emprise) -> Result<Trouve, Refus> {
    let voulu = e.plages().0.z;
    let mut abime = false;
    let mut mieux: Option<Trouve> = None;
    for (chemin, meta) in fichiers(dossier) {
        let Some(entete) = lire_entete(&chemin, meta.len()) else {
            abime = true;
            continue;
        };
        let Some(tour) = [0.0, -1.0, 1.0]
            .into_iter()
            .find(|&t| entete.traits.couvre(e, t) && entete.relief.couvre(e, t))
        else {
            continue;
        };
        let ecart = |z: i32| (z - voulu).abs();
        if mieux
            .as_ref()
            .is_none_or(|m| ecart(entete.traits.z) < ecart(m.entete.traits.z))
        {
            mieux = Some(Trouve {
                marque: (chemin.clone(), meta.len(), meta.modified().ok()),
                chemin,
                entete,
                tour,
            });
        }
    }
    match mieux {
        Some(m) if m.entete.traits.z + 1 < voulu => Err(Refus::TropGrossier),
        Some(m) => Ok(m),
        None if abime => Err(Refus::Illisible),
        None => Err(Refus::Absent),
    }
}

/// Pourquoi ce dossier ne donnerait pas son fond détaillé à ce dessin, sans le
/// peindre : ce que le prévol demande.
pub(super) fn refus(dossier: &Path, d: &Dessin) -> Option<Refus> {
    Emprise::de(d)
        .and_then(|e| trouver(dossier, &e).map(|_| ()))
        .err()
}

/// Les relevés d'un dossier, dans l'ordre de leur nom. Un lien ou un dossier
/// n'en est pas un : ce n'est pas nous qui l'avons écrit.
fn fichiers(dossier: &Path) -> Vec<(PathBuf, std::fs::Metadata)> {
    let mut l: Vec<_> = std::fs::read_dir(dossier)
        .into_iter()
        .flatten()
        .flatten()
        .map(|f| f.path())
        .filter(|p| p.extension().is_some_and(|x| x == EXTENSION))
        .take(FICHIERS_MAX)
        .filter_map(|p| {
            let m = std::fs::symlink_metadata(&p).ok()?;
            m.is_file().then_some((p, m))
        })
        .collect();
    l.sort_by(|a, b| a.0.cmp(&b.0));
    l
}

/// Les codes des organismes du relief de tous les relevés de l'album `dir`.
pub fn organismes(dir: &Path) -> BTreeSet<String> {
    fichiers(&dir.join(DOSSIER))
        .iter()
        .filter_map(|(p, m)| lire_entete(p, m.len()))
        .flat_map(|e| e.organismes)
        .collect()
}

fn lire_entete(chemin: &Path, taille: u64) -> Option<EnTete> {
    if taille > FICHIER_MAX {
        return None;
    }
    let mut debut = Vec::new();
    std::fs::File::open(chemin)
        .ok()?
        .take((12 + ENTETE_MAX) as u64)
        .read_to_end(&mut debut)
        .ok()?;
    decouper(&debut).map(|(e, _)| e)
}

/// L'en-tête vérifié d'un fichier, et ce qui le suit.
fn decouper(octets: &[u8]) -> Option<(EnTete, &[u8])> {
    let reste = octets.strip_prefix(MAGIE)?;
    let (n, reste) = reste.split_first_chunk::<4>()?;
    let n = u32::from_le_bytes(*n) as usize;
    if n > ENTETE_MAX {
        return None;
    }
    let (json, reste) = reste.split_at_checked(n)?;
    let e: EnTete = serde_json::from_slice(json).ok()?;
    e.valide().then_some((e, reste))
}

/// Décompresse au plus `max` octets : au-delà, c'est un refus.
fn decompresser(octets: &[u8], max: u64) -> Option<Vec<u8>> {
    let mut s = Vec::new();
    flate2::read::ZlibDecoder::new(octets)
        .take(max + 1)
        .read_to_end(&mut s)
        .ok()?;
    (s.len() as u64 <= max).then_some(s)
}

impl Trouve {
    pub(super) fn lire(&self) -> Option<Releve> {
        let mut octets = Vec::new();
        std::fs::File::open(&self.chemin)
            .ok()?
            .take(FICHIER_MAX + 1)
            .read_to_end(&mut octets)
            .ok()?;
        let r = depuis_octets(&octets)?;
        // Le fichier a pu changer depuis son en-tête.
        (r.traits == self.entete.traits && r.relief == self.entete.relief).then_some(r)
    }
}

fn depuis_octets(octets: &[u8]) -> Option<Releve> {
    let (e, reste) = decouper(octets)?;
    let (traits, relief) = reste.split_at_checked(usize::try_from(e.traits_octets).ok()?)?;
    let total: u64 = e.tailles.iter().map(|&t| u64::from(t)).sum();
    let traits = decompresser(traits, total)?;
    let mut suite = traits.as_slice();
    let mut memoire = MEMOIRE_MAX;
    let mut tuiles = Vec::with_capacity(e.tailles.len());
    for &t in &e.tailles {
        let (une, reste) = suite.split_at_checked(t as usize)?;
        suite = reste;
        tuiles.push(tuile::lire(une, &COUCHES, &mut memoire).ok()?);
    }
    let (l, h) = e.relief.cotes();
    let altitudes = degriller(relief, l * COTE_TUILE, h * COTE_TUILE, e.pas_m)?;
    Some(Releve {
        traits: e.traits,
        tuiles,
        relief: e.relief,
        altitudes,
        organismes: e.organismes,
    })
}

/// La grille des altitudes, en pas entiers : l'écart de chaque point à ce que
/// ses trois voisins déjà lus annoncent, en varint, puis zlib.
fn griller(pas: &[i32], largeur: usize) -> Vec<u8> {
    let mut brut = Vec::with_capacity(pas.len() * 2);
    for (i, &v) in pas.iter().enumerate() {
        let d = v.wrapping_sub(prevu(pas, i, largeur));
        let mut z = ((d << 1) ^ (d >> 31)) as u32;
        while z >= 0x80 {
            brut.push(z as u8 | 0x80);
            z >>= 7;
        }
        brut.push(z as u8);
    }
    compresser(&brut)
}

fn prevu(pas: &[i32], i: usize, largeur: usize) -> i32 {
    let gauche = if i.is_multiple_of(largeur) {
        None
    } else {
        Some(pas[i - 1])
    };
    let haut = i.checked_sub(largeur).map(|j| pas[j]);
    match (gauche, haut) {
        (Some(g), Some(h)) => g.wrapping_add(h).wrapping_sub(pas[i - largeur - 1]),
        (Some(v), None) | (None, Some(v)) => v,
        (None, None) => 0,
    }
}

fn degriller(octets: &[u8], largeur: usize, hauteur: usize, pas_m: f64) -> Option<Vec<f32>> {
    let n = largeur * hauteur;
    let brut = decompresser(octets, 5 * n as u64)?;
    // Chaque point a coûté au moins un octet : rien n'est réservé avant.
    if brut.len() < n {
        return None;
    }
    let mut pas: Vec<i32> = Vec::with_capacity(n);
    let mut suite = brut.iter();
    for i in 0..n {
        let (mut z, mut rang) = (0u32, 0);
        loop {
            let o = *suite.next()?;
            z |= u32::from(o & 0x7f).checked_shl(rang)?;
            if o & 0x80 == 0 {
                break;
            }
            rang += 7;
        }
        let d = (z >> 1) as i32 ^ -((z & 1) as i32);
        let v = prevu(&pas, i, largeur).wrapping_add(d);
        pas.push(v);
    }
    // Aucune altitude terrestre ne sort de là : un fichier abîmé ne donne pas
    // une montagne de deux millions de mètres.
    Some(
        pas.into_iter()
            .map(|v| (f64::from(v) * pas_m).clamp(-12_000.0, 9_000.0) as f32)
            .collect(),
    )
}

fn compresser(octets: &[u8]) -> Vec<u8> {
    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::best());
    z.write_all(octets).expect("écriture en mémoire");
    z.finish().expect("écriture en mémoire")
}

// ---- le téléchargement ------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Erreur {
    /// Une carte du monde n'a pas de fond détaillé.
    Monde,
    /// Un cadre trop près d'un pôle non plus.
    Pole,
    Reseau(String),
    Statut(u16),
    /// Un plafond atteint.
    TropGros,
    /// Une réponse qu'on ne sait pas lire.
    Format(String),
    Disque(String),
    Annule,
}

impl Erreur {
    /// Un mot stable pour l'écran, qui dit la phrase dans sa langue.
    pub fn genre(&self) -> &'static str {
        match self {
            Erreur::Monde => "monde",
            Erreur::Pole => "pole",
            Erreur::Reseau(_) => "reseau",
            Erreur::Statut(s) if *s == 429 || *s >= 500 => "indisponible",
            Erreur::Statut(_) => "statut",
            Erreur::TropGros => "trop_gros",
            Erreur::Format(_) => "format",
            Erreur::Disque(_) => "disque",
            Erreur::Annule => "annule",
        }
    }
}

impl std::fmt::Display for Erreur {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Erreur::Monde => write!(f, "une carte du monde n'a pas de fond détaillé"),
            Erreur::Pole => write!(f, "le fond détaillé s'arrête à 85° de latitude"),
            Erreur::Reseau(m) => write!(f, "le réseau a échoué : {m}"),
            Erreur::Statut(s) => write!(f, "le service de cartes a répondu {s}"),
            Erreur::TropGros => write!(f, "la carte dépasse ce que Booklibre accepte de recevoir"),
            Erreur::Format(m) => write!(f, "une tuile reçue n'est pas lisible : {m}"),
            Erreur::Disque(m) => write!(f, "écriture impossible : {m}"),
            Erreur::Annule => write!(f, "téléchargement annulé"),
        }
    }
}

impl std::error::Error for Erreur {}

/// Ce qu'un téléchargement a pris.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Bilan {
    pub fichier: String,
    pub tuiles: usize,
    pub octets_recus: u64,
    pub octets_gardes: u64,
}

/// Le compte des octets reçus : chaque requête réserve son plafond avant de
/// partir, donc quatre requêtes ensemble ne dépassent jamais le total.
struct Compte(Mutex<(u64, u64)>);

impl Compte {
    fn reserver(&self, plafond: u64) -> Result<(), Erreur> {
        let mut c = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if c.0 + c.1 + plafond > OCTETS_MAX {
            return Err(Erreur::TropGros);
        }
        c.1 += plafond;
        Ok(())
    }

    fn solder(&self, plafond: u64, recus: u64) {
        let mut c = self.0.lock().unwrap_or_else(|e| e.into_inner());
        c.1 -= plafond;
        c.0 += recus;
    }
}

/// Attend, sauf si l'on annule entre-temps.
fn patienter(attente: Duration, arret: &AtomicBool, continuer: &dyn Fn() -> bool) {
    const PAS: Duration = Duration::from_millis(100);
    let mut reste = attente;
    while !reste.is_zero() && !arret.load(Ordering::Relaxed) && continuer() {
        let p = reste.min(PAS);
        std::thread::sleep(p);
        reste -= p;
    }
}

/// Un GET compté, repris deux fois quand le service peine.
fn prendre(
    t: &dyn Transport,
    compte: &Compte,
    url: &str,
    plafond: u64,
    entete: &str,
    attente: Duration,
    arret: &AtomicBool,
    continuer: &dyn Fn() -> bool,
) -> Result<(Vec<u8>, Option<String>), Erreur> {
    let mut essai = 0;
    let mut dernier = None;
    loop {
        if arret.load(Ordering::Relaxed) || !continuer() {
            arret.store(true, Ordering::Relaxed);
            return Err(Erreur::Annule);
        }
        // Le compte épuisé par des coupures : la cause est le réseau.
        if let Err(e) = compte.reserver(plafond) {
            return Err(dernier.unwrap_or(e));
        }
        let r = t.get_entete(url, plafond, entete);
        // Une réponse coupée a pu arriver presque entière : elle compte pour
        // tout ce qu'elle avait réservé.
        let recus = r.as_ref().map_or(plafond, |(r, _)| r.corps.len() as u64);
        compte.solder(plafond, recus.min(plafond));
        let e = match r {
            Ok((r, _)) if r.corps.len() as u64 > plafond => return Err(Erreur::TropGros),
            Ok((r, v)) if r.statut == 200 => return Ok((r.corps, v)),
            Ok((r, _)) if r.statut == 429 || r.statut >= 500 => Erreur::Statut(r.statut),
            Ok((r, _)) => return Err(Erreur::Statut(r.statut)),
            Err(m) => Erreur::Reseau(m),
        };
        essai += 1;
        if essai == ESSAIS {
            return Err(e);
        }
        dernier = Some(e);
        patienter(attente * 2u32.pow(essai - 1), arret, continuer);
    }
}

/// L'adresse des tuiles du jour, lue dans l'index d'OpenFreeMap. Elle ne sort
/// pas de son domaine, quoi que l'index réponde.
fn modele_des_traits(index: &[u8]) -> Result<String, Erreur> {
    #[derive(Deserialize)]
    struct Index {
        tiles: Vec<String>,
    }
    let i: Index = serde_json::from_slice(index).map_err(|e| Erreur::Format(e.to_string()))?;
    i.tiles
        .into_iter()
        .find(|u| {
            u.strip_prefix(PREFIXE_TRAITS)
                .and_then(|r| r.strip_suffix(SUFFIXE_TRAITS))
                .is_some_and(|v| {
                    !v.is_empty() && v.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
                })
        })
        .ok_or_else(|| Erreur::Format("adresse des tuiles inattendue".into()))
}

/// Une tuile Terrarium en mètres.
fn altitudes(png: &[u8]) -> Result<Vec<f64>, Erreur> {
    let format = |e: String| Erreur::Format(format!("relief : {e}"));
    let mut lecteur =
        image::ImageReader::with_format(std::io::Cursor::new(png), image::ImageFormat::Png);
    let mut bornes = image::Limits::default();
    bornes.max_image_width = Some(COTE_TUILE as u32);
    bornes.max_image_height = Some(COTE_TUILE as u32);
    bornes.max_alloc = Some(4_000_000);
    lecteur.limits(bornes);
    let i = lecteur
        .decode()
        .map_err(|e| format(e.to_string()))?
        .into_rgb8();
    if i.dimensions() != (COTE_TUILE as u32, COTE_TUILE as u32) {
        return Err(format("dimensions".into()));
    }
    Ok(i.pixels()
        .map(|p| f64::from(p[0]) * 256.0 + f64::from(p[1]) + f64::from(p[2]) / 256.0 - 32768.0)
        .collect())
}

/// Les codes d'un en-tête « `srtm/N41E008.tif, gmted/…` ».
fn codes(entete: Option<&str>) -> BTreeSet<String> {
    let lus: BTreeSet<String> = entete
        .unwrap_or("")
        .split(',')
        .filter_map(|s| s.trim().split_once('/'))
        .map(|(c, _)| c.chars().take(40).collect())
        .collect();
    if lus.is_empty() {
        [INCONNU.to_string()].into()
    } else {
        lus
    }
}

enum Recue {
    Traits(Vec<u8>),
    Relief(Vec<f64>, BTreeSet<String>),
}

/// Télécharge le fond détaillé d'une carte dans le dossier de l'album.
///
/// `d` est le dessin de la carte, d'où vient le cadre. `suivi(faites, total)`
/// est appelé à chaque tuile, avant chaque requête et pendant l'attente entre
/// deux essais ; il rend `false` pour arrêter. Rien n'est écrit tant
/// que tout n'est pas là et relu.
///
/// Ce qui part sur le réseau : les numéros des tuiles, donc la région.
pub fn telecharger(
    dir: &Path,
    d: &Dessin,
    transport: &(dyn Transport + Sync),
    attente: Duration,
    suivi: &(dyn Fn(usize, usize) -> bool + Sync),
) -> Result<Bilan, Erreur> {
    let e = Emprise::de(d).map_err(|r| match r {
        Refus::Pole => Erreur::Pole,
        _ => Erreur::Monde,
    })?;
    let (traits, relief) = e.plages();
    let demandes: Vec<(bool, i64, i64)> = traits
        .tuiles()
        .map(|(x, y)| (true, x, y))
        .chain(relief.tuiles().map(|(x, y)| (false, x, y)))
        .collect();
    let total = demandes.len();
    if total > TUILES_PAR_CARTE.min(TUILES_MAX) {
        return Err(Erreur::TropGros);
    }
    let compte = Compte(Mutex::new((0, 0)));
    let (suivante, faites) = (AtomicUsize::new(0), AtomicUsize::new(0));
    let arret = AtomicBool::new(false);
    let continuer = || suivi(faites.load(Ordering::Relaxed), total);
    let prendre = |url: &str, plafond, entete| {
        prendre(
            transport, &compte, url, plafond, entete, attente, &arret, &continuer,
        )
    };
    let modele = modele_des_traits(&prendre(INDEX, INDEX_MAX, "")?.0)?;

    let une = |(est_trait, x, y): (bool, i64, i64)| -> Result<Recue, Erreur> {
        let z = if est_trait { traits.z } else { relief.z };
        let x = x.rem_euclid(1 << z);
        if est_trait {
            let url = modele
                .replace("{z}", &z.to_string())
                .replace("{x}", &x.to_string())
                .replace("{y}", &y.to_string());
            let (corps, _) = prendre(&url, TUILE_TRAITS_MAX, "")?;
            // Vide : la pleine mer, ou rien à cet endroit.
            tuile::filtrer(&corps, &COUCHES)
                .and_then(|f| {
                    tuile::lire(&f, &COUCHES, &mut { MEMOIRE_MAX }).map(|_| Recue::Traits(f))
                })
                .map_err(Erreur::Format)
        } else {
            let url = format!("{RELIEF}/{z}/{x}/{y}.png");
            let (corps, sources) = prendre(&url, TUILE_RELIEF_MAX, ENTETE_SOURCES)?;
            Ok(Recue::Relief(altitudes(&corps)?, codes(sources.as_deref())))
        }
    };

    let recues: Mutex<Vec<Option<Recue>>> = Mutex::new((0..total).map(|_| None).collect());
    let echec: Mutex<Option<Erreur>> = Mutex::new(None);
    std::thread::scope(|s| {
        for _ in 0..PARALLELES {
            s.spawn(|| loop {
                let i = suivante.fetch_add(1, Ordering::Relaxed);
                let Some(&demande) = demandes.get(i) else {
                    return;
                };
                match une(demande) {
                    Ok(r) => {
                        recues.lock().unwrap_or_else(|e| e.into_inner())[i] = Some(r);
                        let n = faites.fetch_add(1, Ordering::Relaxed) + 1;
                        if !suivi(n, total) {
                            arret.store(true, Ordering::Relaxed);
                        }
                    }
                    Err(e) => {
                        // La première cause, pas l'arrêt qu'elle provoque.
                        echec
                            .lock()
                            .unwrap_or_else(|e| e.into_inner())
                            .get_or_insert(e);
                        arret.store(true, Ordering::Relaxed);
                        return;
                    }
                }
            });
        }
    });
    if let Some(e) = echec.into_inner().unwrap_or_else(|e| e.into_inner()) {
        return Err(e);
    }
    // Annuler sur la dernière tuile n'est l'échec d'aucune.
    if arret.load(Ordering::Relaxed) || !continuer() {
        return Err(Erreur::Annule);
    }

    let pas_m = if relief.z <= 10 { 1.0 } else { 0.25 };
    let (l, h) = relief.cotes();
    let largeur = l * COTE_TUILE;
    let mut grille = vec![0i32; largeur * h * COTE_TUILE];
    let (mut tailles, mut corps, mut organismes) = (Vec::new(), Vec::new(), BTreeSet::new());
    let recues = recues.into_inner().unwrap_or_else(|e| e.into_inner());
    for (r, (_, x, y)) in recues.into_iter().zip(demandes) {
        match r.ok_or(Erreur::Annule)? {
            Recue::Traits(o) => {
                tailles.push(o.len() as u32);
                corps.extend(o);
            }
            Recue::Relief(a, c) => {
                organismes.extend(c);
                let (tx, ty) = ((x - relief.x0) as usize, (y - relief.y0) as usize);
                for (j, ligne) in a.chunks(COTE_TUILE).enumerate() {
                    let debut = (ty * COTE_TUILE + j) * largeur + tx * COTE_TUILE;
                    for (g, v) in grille[debut..].iter_mut().zip(ligne) {
                        *g = (v / pas_m).round() as i32;
                    }
                }
            }
        }
    }
    let corps = compresser(&corps);
    let octets = assembler(
        &EnTete {
            traits,
            relief,
            pas_m,
            organismes,
            tailles,
            traits_octets: corps.len() as u64,
        },
        &corps,
        &griller(&grille, largeur),
    );
    if octets.len() as u64 > FICHIER_MAX || depuis_octets(&octets).is_none() {
        return Err(Erreur::Format("le relevé ne se relit pas".into()));
    }
    // Les deux plages : deux cadres voisins ont souvent les mêmes traits et pas
    // le même relief, et le second effacerait le fond du premier.
    let nom = |p: Plage| format!("{}-{}-{}-{}-{}", p.z, p.x0, p.y0, p.x1, p.y1);
    let fichier = format!("{}_{}.{EXTENSION}", nom(traits), nom(relief));
    // Assembler prend du temps : annuler entre-temps n'écrit rien non plus.
    if !continuer() {
        return Err(Erreur::Annule);
    }
    let dossier = dir.join(DOSSIER);
    std::fs::create_dir_all(&dossier).map_err(|e| Erreur::Disque(e.to_string()))?;
    crate::portable::ecrire_atomique(&dossier, &fichier, &octets)
        .map_err(|e| Erreur::Disque(format!("{e:#}")))?;
    let recus = compte.0.lock().unwrap_or_else(|e| e.into_inner()).0;
    Ok(Bilan {
        fichier,
        tuiles: total,
        octets_recus: recus,
        octets_gardes: octets.len() as u64,
    })
}

fn assembler(e: &EnTete, traits: &[u8], relief: &[u8]) -> Vec<u8> {
    let json = serde_json::to_vec(e).expect("en-tête");
    let mut s = MAGIE.to_vec();
    s.extend((json.len() as u32).to_le_bytes());
    s.extend(json);
    s.extend(traits);
    s.extend(relief);
    s
}

// ---- les crédits ------------------------------------------------------------

const INCONNU: &str = "inconnu";

/// Les crédits que le relief exige, par organisme : `tilezen/joerd`,
/// `docs/attribution.md`, recopiés mot pour mot. Les codes sont ceux de l'en-tête des
/// tuiles, relevés le 28/12/2026. INEGI n'a pas été vu : son code manque, donc
/// il tombe dans la liste entière.
const CREDITS: [(&[&str], &str); 11] = [
    (&["pgdc_5m"], "ArcticDEM terrain data DEM(s) were created from DigitalGlobe, Inc., imagery and funded under National Science Foundation awards 1043681, 1559691, and 1542736"),
    (&["geoscience_au"], "Australia terrain data © Commonwealth of Australia (Geoscience Australia) 2017"),
    (&["austria"], "Austria terrain data © offene Daten Österreichs – Digitales Geländemodell (DGM) Österreich"),
    (&["nrcan_cdem"], "Canada terrain data contains information licensed under the Open Government Licence – Canada"),
    (&["eudem"], "Europe terrain data produced using Copernicus data and information funded by the European Union - EU-DEM layers"),
    (&["etopo1"], "Global ETOPO1 terrain data U.S. National Oceanic and Atmospheric Administration"),
    (&[], "Mexico terrain data source: INEGI, Continental relief, 2016"),
    (&["nzlinz"], "New Zealand terrain data Copyright 2011 Crown copyright (c) Land Information New Zealand and the New Zealand Government (All rights reserved)"),
    (&["kartverket"], "Norway terrain data © Kartverket"),
    (&["uk_lidar"], "United Kingdom terrain data © Environment Agency copyright and/or database right 2015. All rights reserved"),
    (&["ned", "ned13", "ned_topobathy", "gmted", "srtm"], "United States 3DEP (formerly NED) and global GMTED2010 and SRTM terrain data courtesy of the U.S. Geological Survey"),
];

/// Les crédits à imprimer pour ces codes. Un code qu'on ne connaît pas donne la
/// liste entière : trop créditer plutôt que pas assez.
pub fn credits(codes: &BTreeSet<String>) -> Vec<&'static str> {
    let connu = |c: &String| CREDITS.iter().any(|(k, _)| k.contains(&c.as_str()));
    let tout = !codes.iter().all(connu);
    CREDITS
        .iter()
        .filter(|(k, _)| tout || k.iter().any(|k| codes.contains(*k)))
        .map(|(_, t)| *t)
        .collect()
}

#[cfg(test)]
#[path = "releve/tests.rs"]
pub(super) mod tests;
