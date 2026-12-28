//! L'itinéraire (C-s1) : ce que [`super::dessiner`] dessine, quelle qu'en soit
//! la source.
//!
//! Deux producteurs : un [`Voyage`] (`depuis_voyage`, le comportement de P-s4,
//! rien n'y bouge) et **les photos d'un album** (`depuis_photos`). Aucun faux
//! `voyage.json` : sa seule présence change la composition.
//!
//! ## Depuis les photos
//!
//! - Les photos datées et géolocalisées, **triées par date**, forment des
//!   *groupes* : une suite de photos de la même ville GeoNames
//!   ([`crate::places::nearest`]). Revenir dans une ville après une autre fait
//!   **un nouveau lieu** (Kyoto, Nara, Kyoto : trois lieux, pour le tracé).
//!   Une photo loin de toute ville (au-delà de [`crate::places::MAX_KM`]) ne
//!   porte pas de nom : elle se groupe avec sa voisine dans le temps tant
//!   qu'elles tiennent dans ce rayon, et le lieu reste sans nom.
//! - **Le point d'un lieu est le médoïde** de son groupe, la position GPS
//!   réelle de la photo la plus centrale (D2) : jamais une moyenne, qui
//!   tomberait dans l'eau. À égalité, la plus ancienne.
//! - **Le cadrage** est celui de Polarsteps : on écarte l'aller et le retour
//!   s'ils sont séparés du reste par un saut de plus de 250 km/h et à moins
//!   de 48 h de la borne du voyage. Un cadrage qui laisserait moins de deux
//!   lieux n'est pas appliqué.
//! - Les heures des photos n'ont pas de fuseau : elles se lisent comme des
//!   instants UTC, ce qui ne fausse que la vitesse d'un saut (au pire de
//!   quelques heures sur un vol).

use super::geometrie::{haversine_km, P};
use super::trace::{heures_entre, plus_vite_qu_un_avion};
use crate::voyage::{PointDeTrace, Segment, Voyage};
use chrono::{DateTime, NaiveDateTime, Utc};

/// Un lieu de l'itinéraire : une étape de voyage, ou un groupe de photos.
#[derive(Debug, Clone, PartialEq)]
pub struct Lieu {
    /// **L'identifiant stable du lieu** ([`id_de_ville`], [`id_de_point`],
    /// [`id_d_etape`]) : ce que les réglages de la carte nomment pour masquer
    /// ou renommer un lieu (C-s3a). Il ne dépend que de la ville GeoNames, ou
    /// d'une position arrondie au centième de degré, jamais du rang : un lieu
    /// garde son identifiant quand d'autres photos s'ajoutent.
    pub id: String,
    /// Le nom (la ville GeoNames d'un groupe) ; vide quand aucune ville ne
    /// le nomme.
    pub nom: String,
    pub lat: f64,
    pub lon: f64,
    /// Le nombre de photos que le lieu porte.
    pub photos: usize,
    pub debut: DateTime<Utc>,
    pub fin: Option<DateTime<Utc>>,
}

/// Les lieux dans l'ordre, les trajets (avec leur mode) et la trace
/// facultative d'un tracker.
#[derive(Debug, Clone, Default)]
pub struct Itineraire {
    pub lieux: Vec<Lieu>,
    pub trajets: Vec<Segment>,
    pub trace: Vec<PointDeTrace>,
    /// Les lieux que le cadrage a écartés (aller et retour), pour le dire.
    pub ecartes: usize,
    /// En dessous, un trajet n'est jamais un vol, quelle que soit sa vitesse
    /// (0 : la règle de la vitesse seule, celle d'un voyage). Des photos aux
    /// positions périmées donnent des sauts de cent kilomètres en dix minutes.
    pub vol_min_km: f64,
    /// Le trait (D6) : « relier les lieux ». Vrai pour un voyage (son tracé est
    /// sa source) ; **faux par défaut pour des photos**, dont la carte n'a aucun
    /// trait. Vrai, les lieux sont reliés dans l'ordre de première visite, un
    /// trajet par paire de lieux qui se suivent : un lieu revisité n'ajoute rien,
    /// donc pas de gerbe en étoile.
    pub relie: bool,
    /// L'itinéraire vient des photos (épingles), pas d'un voyage (repères).
    pub des_photos: bool,
    /// Le trajet en arcs (K1) : chaque corde entre deux lieux se courbe.
    pub courbe: bool,
    /// L'auteur a ajouté, déplacé ou rangé des lieux (K1) : leurs dates ne
    /// disent plus la vitesse d'un saut, et un long trajet sans date est un vol.
    pub remanie: bool,
}

/// L'identifiant d'un lieu nommé par une ville GeoNames : son pays, son nom et
/// sa position dans le gazetteer, au centième de degré (`JP:Kyoto@35.02,135.75`).
/// Deux Saint-Pierre ne se confondent pas, et le gazetteer ne bouge pas.
pub fn id_de_ville(c: &crate::places::City) -> String {
    format!("{}:{}@{:.2},{:.2}", c.country, c.name, c.lat, c.lon)
}

/// L'identifiant d'un lieu sans nom : la position de sa première photo, au
/// centième de degré (`@20.52,-13.05`).
pub fn id_de_point(lat: f64, lon: f64) -> String {
    format!("@{lat:.2},{lon:.2}")
}

/// L'identifiant d'une étape de voyage : son nom et sa position
/// (`etape:Lisbonne@38.72,-9.14`).
pub fn id_d_etape(nom: &str, lat: f64, lon: f64) -> String {
    format!("etape:{nom}@{lat:.2},{lon:.2}")
}

impl Itineraire {
    /// Le même itinéraire, relié ou non (D6). Le réglage persistant de l'album
    /// viendra avec C-s3 ; ceci est le paramètre du dessin.
    pub fn relier(mut self, oui: bool) -> Self {
        self.relie = oui;
        self
    }

    /// Un voyage tel qu'il est : étapes, trajets et trace, sans rien changer.
    pub fn depuis_voyage(v: &Voyage) -> Self {
        Itineraire {
            lieux: v
                .etapes
                .iter()
                .map(|e| Lieu {
                    id: id_d_etape(&e.nom, e.lieu.lat, e.lieu.lon),
                    nom: e.nom.clone(),
                    lat: e.lieu.lat,
                    lon: e.lieu.lon,
                    photos: e.photos.len(),
                    debut: e.debut,
                    fin: e.fin,
                })
                .collect(),
            trajets: v.segments.clone(),
            trace: v.trace.clone(),
            ecartes: 0,
            vol_min_km: 0.0,
            relie: true,
            des_photos: false,
            courbe: false,
            remanie: false,
        }
    }

    /// Les photos d'un album, groupées par ville puis par continuité.
    pub fn depuis_photos(photos: &[PhotoSituee]) -> Result<Self, Raison> {
        let it = Self::depuis_photos_meme_seul(photos)?;
        if it.lieux.len() < 2 {
            return Err(Raison::UnSeulLieu);
        }
        Ok(it)
    }

    /// [`Self::depuis_photos`], qui rend aussi un lieu unique : seul, il ne fait
    /// pas une carte, mais l'auteur peut lui en ajouter d'autres (K1).
    pub fn depuis_photos_meme_seul(photos: &[PhotoSituee]) -> Result<Self, Raison> {
        let mut p: Vec<&PhotoSituee> = photos.iter().collect();
        if p.is_empty() {
            return Err(Raison::AucunePhotoGeolocalisee);
        }
        // Par date ; à date égale, par position, pour que l'ordre ne dépende
        // jamais de celui du dossier.
        p.sort_by(|a, b| {
            a.prise
                .cmp(&b.prise)
                .then(a.lat.total_cmp(&b.lat))
                .then(a.lon.total_cmp(&b.lon))
        });
        let mut groupes: Vec<Groupe> = Vec::new();
        for ph in p {
            let ville = crate::places::nearest_carte(ph.lat, ph.lon).map(|(c, _)| c);
            let suit = groupes.last().is_some_and(|g| match (g.ville, ville) {
                (Some(a), Some(b)) => std::ptr::eq(a, b),
                (None, None) => {
                    let der = g.photos.last().unwrap();
                    // Le grand cercle, pas le plan de `places` : il ne passe pas
                    // l'antiméridien.
                    haversine_km((der.lat, der.lon), (ph.lat, ph.lon)) <= crate::places::MAX_KM
                }
                _ => false,
            });
            if suit {
                groupes.last_mut().unwrap().photos.push(ph);
            } else {
                groupes.push(Groupe {
                    ville,
                    photos: vec![ph],
                });
            }
        }
        // Le cadrage sur la suite chronologique, **avant** la fusion par ville :
        // le retour à la maison est un lieu de la fin, pas une ville revisitée.
        let chrono: Vec<Lieu> = groupes.iter().map(Groupe::lieu).collect();
        let (debut, fin) = cadrer(&chrono);
        let ecartes = debut + (chrono.len() - fin);
        let lieux = fusionner(&groupes[debut..fin]);
        Ok(Itineraire {
            lieux,
            ecartes,
            ..Itineraire::vide_de_photos()
        })
    }

    /// Des photos sans aucun lieu : ce que des lieux ajoutés complètent (K1).
    pub fn vide_de_photos() -> Self {
        Itineraire {
            vol_min_km: SAUT_MIN_KM,
            des_photos: true,
            ..Default::default()
        }
    }
}

/// Un seul lieu par ville GeoNames, quel que soit le nombre de passages (D7) ;
/// les lieux sans nom (hors du rayon de toute ville) se regroupent par
/// proximité. Le lieu garde le médoïde de **toutes** ses photos et le rang de sa
/// première visite.
fn fusionner(groupes: &[Groupe]) -> Vec<Lieu> {
    // Chaque lieu : ses photos, dans l'ordre du temps.
    struct Fondu<'a> {
        ville: Option<&'static crate::places::City>,
        ancre: (f64, f64),
        photos: Vec<&'a PhotoSituee>,
    }
    let mut lieux: Vec<Fondu> = Vec::new();
    for g in groupes {
        let premiere = g.photos[0];
        let cible = lieux.iter_mut().find(|l| match (l.ville, g.ville) {
            (Some(a), Some(b)) => std::ptr::eq(a, b),
            (None, None) => haversine_km(l.ancre, (premiere.lat, premiere.lon)) <= GRAPPE_KM,
            _ => false,
        });
        match cible {
            Some(l) => l.photos.extend(&g.photos),
            None => lieux.push(Fondu {
                ville: g.ville,
                ancre: (premiere.lat, premiere.lon),
                photos: g.photos.clone(),
            }),
        }
    }
    lieux
        .into_iter()
        .map(|l| {
            Groupe {
                ville: l.ville,
                photos: l.photos,
            }
            .lieu()
        })
        .collect()
}

/// Des lieux sans nom à moins de cette distance de la première position d'une
/// grappe sont le même lieu. Cinq kilomètres : sous le millimètre sur une carte
/// de région, et trop peu pour confondre deux hameaux d'une piste.
pub const GRAPPE_KM: f64 = 5.0;

/// Une photo datée et géolocalisée : `meta.taken` et `meta.gps`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PhotoSituee {
    pub prise: NaiveDateTime,
    pub lat: f64,
    pub lon: f64,
}

impl PhotoSituee {
    /// `None` quand la photo n'a pas de GPS ou que sa date ne vient pas de
    /// l'EXIF (une date de fichier ne place rien dans le temps).
    pub fn de(meta: &crate::meta::PhotoMeta) -> Option<Self> {
        let (lat, lon) = meta.gps?;
        meta.taken_reliable.then_some(PhotoSituee {
            prise: meta.taken,
            lat,
            lon,
        })
    }
}

/// Pourquoi il n'y a pas d'itinéraire : une raison nommée, jamais un blanc.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Raison {
    AucunePhotoGeolocalisee,
    UnSeulLieu,
}

impl std::fmt::Display for Raison {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Raison::AucunePhotoGeolocalisee => write!(f, "aucune photo datée et géolocalisée"),
            Raison::UnSeulLieu => write!(f, "un seul lieu : rien à relier"),
        }
    }
}

struct Groupe<'a> {
    ville: Option<&'static crate::places::City>,
    photos: Vec<&'a PhotoSituee>,
}

impl Groupe<'_> {
    fn lieu(&self) -> Lieu {
        let m = medoide(&self.photos);
        let (premiere, derniere) = (self.photos[0], self.photos[self.photos.len() - 1]);
        Lieu {
            id: match self.ville {
                Some(c) => id_de_ville(c),
                None => id_de_point(premiere.lat, premiere.lon),
            },
            nom: self.ville.map(|c| c.name.to_string()).unwrap_or_default(),
            lat: m.lat,
            lon: m.lon,
            photos: self.photos.len(),
            debut: premiere.prise.and_utc(),
            fin: Some(derniere.prise.and_utc()),
        }
    }
}

/// La photo dont la somme des distances aux autres est la plus petite ; à
/// égalité, la plus ancienne (l'ordre du groupe).
fn medoide<'a>(photos: &[&'a PhotoSituee]) -> &'a PhotoSituee {
    let mut meilleur = (f64::MAX, photos[0]);
    for &a in photos {
        let s: f64 = photos
            .iter()
            .map(|b| haversine_km((a.lat, a.lon), (b.lat, b.lon)))
            .sum();
        if s < meilleur.0 - 1e-9 {
            meilleur = (s, a);
        }
    }
    meilleur.1
}

/// Le saut de `i` à `j` est celui d'un avion.
///
/// **Un saut est d'au moins [`SAUT_MIN_KM`]** : à dix minutes d'écart, deux
/// lieux voisins de quarante kilomètres « vont » à 240 km/h, et sans ce
/// plancher le cadrage prenait les hameaux du désert pour des vols.
fn saut_rapide(lieux: &[Lieu], i: usize, j: usize) -> bool {
    let p = |l: &Lieu| -> P { (l.lat, l.lon) };
    let km = haversine_km(p(&lieux[i]), p(&lieux[j]));
    km >= SAUT_MIN_KM && plus_vite_qu_un_avion(km, heures_entre(lieux, i, j))
}

/// Sous cette distance, aucun saut n'est un vol.
pub const SAUT_MIN_KM: f64 = 200.0;

const BORNE_H: i64 = 48;

/// Le rang du premier et la fin (exclue) des lieux gardés, une fois l'aller et le
/// retour écartés (règle de Polarsteps).
fn cadrer(lieux: &[Lieu]) -> (usize, usize) {
    let n = lieux.len();
    let fin_de = |l: &Lieu| l.fin.unwrap_or(l.debut);
    let heures = chrono::Duration::hours(BORNE_H);

    // L'aller : le **dernier** saut rapide dont tout ce qui le précède tient
    // dans les 48 h du début. Le premier ne suffit pas : la nuit du départ,
    // les photos de l'aéroport et celles du séjour se mêlent (deux horloges,
    // une photo de la maison dans le dossier), et chaque aller-retour
    // impossible est un saut rapide de plus ; s'arrêter au premier laissait
    // la maison dans le voyage.
    let mut debut = 0;
    for k in 1..n {
        if fin_de(&lieux[k - 1]) - lieux[0].debut > heures {
            break;
        }
        if saut_rapide(lieux, k - 1, k) {
            debut = k;
        }
    }
    // Le retour : de même, le **premier** saut rapide dont tout ce qui le suit
    // tient dans les 48 h de la fin.
    let mut fin = n;
    for k in (debut + 1..n).rev() {
        if fin_de(&lieux[n - 1]) - lieux[k].debut > heures {
            break;
        }
        if saut_rapide(lieux, k - 1, k) {
            fin = k;
        }
    }
    if fin - debut < 2 {
        return (0, n);
    }
    (debut, fin)
}

#[cfg(test)]
mod tests;
