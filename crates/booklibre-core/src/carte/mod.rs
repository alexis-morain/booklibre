//! Le fond de carte et le tracé d'un voyage (P-s4) : `carte::dessiner`.
//!
//! **Aucun objet de la scène, aucun rendu** : ce module rend un [`Dessin`], des
//! chemins en millimètres rangés par calque, et P-s5 le posera dans l'album.
//! Les chemins sont ceux des ornements (`ornement::Chemin`, droites
//! seulement) ; ce que l'ornement ne sait pas (le trait, le pointillé) est
//! dans [`Style`], par calque.
//!
//! Le fond est Natural Earth (domaine public), simplifié en un actif unique
//! (`assets/carte/carte.bin`, `compilation.rs`, `scripts/carte.sh`). Aucune
//! tuile, aucun réseau, aucune crate de projection : les trois projections
//! sont écrites à la main (`projection.rs`).
//!
//! ## Ce que `dessiner` décide
//!
//! - **Le centre** : la longitude *médiane circulaire* des étapes (celle des
//!   étapes qui minimise la somme des écarts angulaires). La couture du
//!   monde est à son antipode, loin de ce que le voyage a visité ; ce que la
//!   couture traverse malgré tout (un tracé, un continent) est rogné et
//!   ramené de chaque côté (`geometrie::decouper_fuseau`).
//! - **Le niveau et la projection**, selon l'étendue des points (étapes et
//!   tracé, en diagonale) : moins de 60 km, une *ville* (Mercator) ; moins de
//!   2 500 km, une *région* (équirectangulaire, corrigée par le cosinus de la
//!   latitude du milieu) ; au-delà, le *monde* (Equal Earth). Le fond est le
//!   1:10m des deux premiers, le 1:50m du dernier.
//! - **L'emprise** : la boîte des points plus 10 % de marge, jamais plus
//!   étroite que 10 km, jamais plus allongée que 2,1 pour 1 ; le plus grand
//!   côté vaut [`COTE_MM`]. Tout ce que le dessin porte tient dans cette
//!   boîte : le fond, le tracé et les étapes sont **rognés à ses bords**.
//! - **Le tracé** : Douglas-Peucker à [`TOLERANCE_TRACE_MM`], au plus
//!   [`SOMMETS_MAX`] sommets (la tolérance grandit jusqu'à y tenir).
//!
//! ## Une empreinte sur une grille
//!
//! Chaque coordonnée est ramenée au micromètre avant toute simplification ou
//! rognage : `sin`, `ln` et `atan2` ne rendent pas le même dernier bit sur les
//! trois systèmes, mais personne ne les voit au micromètre. [`Dessin::empreinte`]
//! lit cette grille, pas le flottant.

pub mod actif;
pub mod compilation;
pub mod detail;
pub mod epingles;
pub mod geometrie;
mod habillage;
pub mod itineraire;
mod noms;
pub mod palette;
pub mod projection;
pub mod reglages;
pub mod releve;
pub mod trace;
mod tuile;

use crate::model::SourceCarte;
use crate::ornement::{Chemin, Segment};
use crate::voyage::Voyage;
use actif::{Actif, Couche, ECHELLE};
pub use epingles::{
    Epingle, Forme, Reglages as ReglagesEpingles, RoleTexte, Texte, HALO, HALO_CORPS_MAX_MM,
};
use geometrie::{decouper_fuseau, douglas_peucker, envelopper, Rect, P};
pub use habillage::CREDIT;
pub use itineraire::Itineraire;
pub use palette::{Encres, Palette};
use projection::Projection;
pub use reglages::{
    Cadrage, Cote, FondDeCarte, LieuAjoute, Page, Position, ReglageLieu, ReglageTrajet,
    ReglagesCarte,
};
pub use releve::Refus;
use serde::Serialize;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// Les cartes d'un album : (source, réglages, largeur de la boîte en mm), dans
/// l'ordre du livre.
fn cartes_de(
    album: &crate::model::Album,
) -> impl Iterator<Item = (&SourceCarte, &ReglagesCarte, f64)> {
    album
        .spreads
        .iter()
        .flat_map(|s| s.objets.iter())
        .filter_map(|o| match &o.contenu {
            crate::model::Contenu::Carte { source, reglages } => Some((source, reglages, o.w)),
            _ => None,
        })
}

/// Le voyage d'un album : `voyage.json` à côté de ses photos (`album.root`),
/// lu seulement si une planche porte une carte de voyage. `None` quand l'album
/// n'en porte aucune, ou quand le fichier manque ou ne se lit pas : une carte
/// sans voyage ne dessine rien, et le prévol le dit.
pub fn voyage_de(album: &crate::model::Album) -> Option<Voyage> {
    let porte = cartes_de(album).any(|(s, _, _)| s.plage().is_some());
    if !porte {
        return None;
    }
    crate::voyage::lire(Path::new(&album.root)).ok()
}

/// Les photos placées d'un album, chacune une fois, dans l'ordre du livre.
pub fn sources_placees(album: &crate::model::Album) -> Vec<&str> {
    let mut vues = std::collections::HashSet::new();
    album
        .spreads
        .iter()
        .flat_map(|s| s.slots.iter())
        .map(|sl| sl.src.as_str())
        .filter(|src| vues.insert(*src))
        .collect()
}

/// **L'itinéraire des photos de l'album** (source `Photos`) : les photos
/// placées, datées et situées, lues par `meta` (`situe` dit la fiche d'une
/// photo, `None` si elle manque). Le même calcul à la composition (métadonnées
/// en mémoire) et au rendu (lues sur le disque). Un lieu unique y est aussi :
/// des lieux ajoutés peuvent en faire une carte (K1), et [`Sources::dessin`]
/// en juge.
pub fn itineraire_des_photos<'a>(
    srcs: impl IntoIterator<Item = &'a str>,
    situe: impl Fn(&str) -> Option<itineraire::PhotoSituee>,
) -> Result<Itineraire, itineraire::Raison> {
    let photos: Vec<itineraire::PhotoSituee> = srcs.into_iter().filter_map(situe).collect();
    Itineraire::depuis_photos_meme_seul(&photos)
}

/// Les photos placées, lues sur le disque : l'EXIF (ou le `.json` de Takeout)
/// de chacune, sous la racine de l'album. Un lieu unique y est aussi : des lieux
/// ajoutés peuvent en faire une carte (K1), et [`Sources::dessin`] en juge.
fn photos_de_l_album(album: &crate::model::Album) -> Result<Itineraire, itineraire::Raison> {
    let racine = crate::confinement::Racine::new(Path::new(&album.root));
    let photos: Vec<itineraire::PhotoSituee> = sources_placees(album)
        .into_iter()
        .filter_map(|src| {
            let p = racine.chemin(src).ok()?;
            p.is_file()
                .then(|| itineraire::PhotoSituee::de(&crate::meta::read(&p)))
                .flatten()
        })
        .collect();
    Itineraire::depuis_photos_meme_seul(&photos)
}

/// [`itineraire_des_photos`] sur le disque.
pub fn itineraire_de_l_album(
    album: &crate::model::Album,
) -> Result<Itineraire, itineraire::Raison> {
    photos_de_l_album(album).and_then(|it| {
        if it.lieux.len() < 2 {
            Err(itineraire::Raison::UnSeulLieu)
        } else {
            Ok(it)
        }
    })
}

/// Pourquoi une carte de l'album ne dessine rien : ce que le prévol nomme.
#[derive(Debug, Clone, PartialEq)]
pub enum Vide {
    /// `voyage.json` manque ou ne se lit pas.
    SansVoyage,
    /// Les photos ne donnent pas d'itinéraire (aucune située, un seul lieu).
    Photos(itineraire::Raison),
    /// Il y a des lieux, et les réglages les masquent tous : un choix, que le
    /// panneau défait.
    ToutMasque,
    /// La plage ou le cadrage n'a rien à dessiner.
    Dessin(Erreur),
}

/// **Les sources des cartes d'un album, lues une fois** : le voyage si une
/// carte de voyage le demande, l'itinéraire des photos si une carte des photos
/// le demande, et l'accent de la couverture. Le PDF, l'écran et le prévol
/// passent tous par là, puis par [`Sources::dessin`].
pub struct Sources {
    voyage: Option<Itineraire>,
    photos: Option<Result<Itineraire, itineraire::Raison>>,
    accent: Option<[f64; 3]>,
    /// Les fonds détaillés de l'album (K2), à côté d'`album.json`.
    fonds: Option<PathBuf>,
}

impl Sources {
    /// `dir` est le dossier de l'album, celui d'`album.json` : pas toujours
    /// celui de ses photos (`album.root`).
    pub fn de(album: &crate::model::Album, dir: &Path) -> Self {
        Sources {
            fonds: Some(dir.join(releve::DOSSIER)),
            ..Self::sans_fonds(album)
        }
    }

    /// Les mêmes sans fond détaillé : pour qui demande si une carte dessine
    /// quelque chose, sans la peindre.
    pub fn sans_fonds(album: &crate::model::Album) -> Self {
        let des_photos = cartes_de(album).any(|(s, _, _)| *s == SourceCarte::Photos);
        Sources {
            voyage: voyage_de(album).map(|v| Itineraire::depuis_voyage(&v)),
            photos: des_photos.then(|| photos_de_l_album(album)),
            accent: accent_de(album),
            fonds: None,
        }
    }

    /// Des sources posées à la main (tests, composition).
    pub fn avec(
        voyage: Option<Itineraire>,
        photos: Option<Result<Itineraire, itineraire::Raison>>,
        accent: Option<[f64; 3]>,
    ) -> Self {
        Sources {
            voyage,
            photos,
            accent,
            fonds: None,
        }
    }

    /// Le dessin d'une carte de l'album, à la largeur de sa boîte.
    pub fn dessin(
        &self,
        source: &SourceCarte,
        reglages: &ReglagesCarte,
        largeur_mm: f64,
    ) -> Result<Dessin, Vide> {
        let vide_de_photos;
        let (it, plage) = match source {
            SourceCarte::Voyage { debut, fin } => {
                (self.voyage.as_ref().ok_or(Vide::SansVoyage)?, *debut..*fin)
            }
            SourceCarte::Photos => {
                let raison = match self.photos.as_ref() {
                    Some(Ok(it)) if it.lieux.len() >= 2 => None,
                    Some(Ok(_)) => Some(itineraire::Raison::UnSeulLieu),
                    Some(Err(r)) => Some(*r),
                    None => Some(itineraire::Raison::AucunePhotoGeolocalisee),
                };
                let it = match self.photos.as_ref() {
                    Some(Ok(it)) => it,
                    _ => {
                        vide_de_photos = Itineraire::vide_de_photos();
                        &vide_de_photos
                    }
                };
                // Trop peu de lieux dans les photos : ceux que l'auteur a
                // ajoutés font la carte (K1).
                if let Some(r) = raison {
                    if reglages.lieux_ajoutes(it).next().is_none() {
                        return Err(Vide::Photos(r));
                    }
                }
                (it, 0..it.lieux.len())
            }
        };
        let lieux = reglages.lieux_de(it, &plage);
        let masque = |id: &str| reglages.lieux.get(id).is_some_and(|r| r.masque);
        if !lieux.is_empty() && lieux.iter().all(|l| masque(&l.id)) {
            return Err(Vide::ToutMasque);
        }
        dessin_d_une_carte(
            it,
            plage,
            reglages,
            largeur_mm,
            self.accent,
            self.fonds.as_deref(),
        )
        .map_err(Vide::Dessin)
    }
}

/// Les cartes qui demandent un fond détaillé et s'imprimeront avec le fond
/// simple (K3) : l'index de la planche, celui de l'objet, et pourquoi. Rien ne
/// se peint ; une carte vide n'y est pas, `carte_vide` parle déjà d'elle.
pub fn fonds_refuses(album: &crate::model::Album, dir: &Path) -> Vec<(usize, usize, Refus)> {
    let cartes = album.spreads.iter().enumerate().flat_map(|(i, s)| {
        s.objets.iter().enumerate().filter_map(move |(k, o)| {
            let crate::model::Contenu::Carte { source, reglages } = &o.contenu else {
                return None;
            };
            (reglages.fond == FondDeCarte::Detaille).then_some((i, k, source, reglages, o.w))
        })
    });
    let mut sources = None;
    cartes
        .filter_map(|(i, k, source, reglages, w)| {
            let s = sources.get_or_insert_with(|| Sources::sans_fonds(album));
            let d = s.dessin(source, reglages, w).ok()?;
            Some((i, k, releve::refus(&dir.join(releve::DOSSIER), &d)?))
        })
        .collect()
}

/// Un lieu de la carte, pour la liste du panneau (C-s4) : son identifiant
/// stable, le nom que GeoNames (ou l'étape) lui donne, celui que les réglages
/// lui donnent, ses photos, et s'il est masqué. Les lieux masqués y sont : on
/// les remet d'ici.
#[derive(Debug, Clone, Serialize)]
pub struct LieuDeCarte {
    pub id: String,
    pub nom: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub renomme: Option<String>,
    pub photos: usize,
    pub masque: bool,
    /// Ajouté par l'auteur (K1) : il se supprime, un lieu des photos se masque.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub ajoute: bool,
    /// Où il est, déplacement compris, en degrés.
    pub lat: f64,
    pub lon: f64,
    /// Où il tombe sur le dessin, en fractions de sa largeur et de sa hauteur ;
    /// absent s'il est masqué ou hors du cadrage.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sur_la_carte: Option<[f64; 2]>,
}

/// Le nuancier d'une palette, pour sa vignette dans le panneau : la mer (la
/// page quand la palette n'en pose pas), la terre, l'épingle.
#[derive(Debug, Clone, Serialize)]
pub struct Nuancier {
    pub palette: Palette,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mer: Option<String>,
    pub terre: String,
    pub epingle: String,
}

/// Ce que le panneau Carte et le bouton « Ajouter une carte » demandent au
/// moteur (C-s4), ou la raison pour laquelle la carte ne dessine rien
/// (`raison`, la phrase du prévol : `carte_vide`, `carte_vide.photos`,
/// `carte_vide.un_lieu`, `carte_vide.masques`).
#[derive(Debug, Clone, Serialize)]
pub struct InfosCarte {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub raison: Option<&'static str>,
    /// Le rapport largeur sur hauteur du dessin avec ces réglages.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rapport: Option<f64>,
    /// Le cadrage que le dessin montre.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cadrage: Option<Cadrage>,
    /// Le relier que l'itinéraire choisit quand le réglage est absent.
    pub relie_par_defaut: bool,
    /// Dans l'ordre de la carte.
    pub lieux: Vec<LieuDeCarte>,
    /// La position géographique du point demandé ([`DemandeInfos::point`]).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub position: Option<Position>,
    /// Pourquoi le fond détaillé demandé ne se dessine pas (K2).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fond_refus: Option<Refus>,
    pub nuanciers: Vec<Nuancier>,
}

impl Sources {
    /// [`InfosCarte`] d'une carte de l'album : sa source, ses réglages, la
    /// largeur de sa boîte, et le point du dessin dont on veut la position.
    pub fn infos(
        &self,
        source: &SourceCarte,
        reglages: &ReglagesCarte,
        largeur_mm: f64,
        point: Option<[f64; 2]>,
    ) -> InfosCarte {
        let nuanciers = Palette::TOUTES
            .iter()
            .map(|&palette| {
                let e = palette.encres(self.accent);
                Nuancier {
                    palette,
                    mer: e.fond.clone(),
                    terre: e.terre.clone(),
                    epingle: e.epingles.clone(),
                }
            })
            .collect();
        let vide_de_photos = Itineraire::vide_de_photos();
        let itineraire = match source {
            SourceCarte::Voyage { debut, fin } => self.voyage.as_ref().map(|it| {
                let fin = (*fin).min(it.lieux.len());
                (it, (*debut).min(fin)..fin)
            }),
            SourceCarte::Photos => {
                let it = match self.photos.as_ref() {
                    Some(Ok(it)) => it,
                    _ => &vide_de_photos,
                };
                Some((it, 0..it.lieux.len()))
            }
        };
        let relie_par_defaut = itineraire.as_ref().is_some_and(|(it, _)| it.relie);
        let dessin = self.dessin(source, reglages, largeur_mm);
        let lieux = itineraire
            .map(|(it, plage)| {
                // Le rang d'un repère compte les lieux que la carte montre.
                let mut rang = reglages.appliquer(it, plage.clone()).1.start;
                let mut sur_la_carte = |masque: bool| {
                    if masque {
                        return None;
                    }
                    rang += 1;
                    let d = dessin.as_ref().ok()?;
                    let p = d.reperes.iter().find(|p| p.etape == rang - 1)?;
                    Some([r3(p.x / d.viewbox[2]), r3(p.y / d.viewbox[3])])
                };
                reglages
                    .lieux_de(it, &plage)
                    .iter()
                    .map(|l| {
                        let r = reglages.lieux.get(&l.id);
                        let masque = r.is_some_and(|r| r.masque);
                        LieuDeCarte {
                            id: l.id.clone(),
                            nom: l.nom.clone(),
                            renomme: r.and_then(|r| r.nom.clone()),
                            photos: l.photos,
                            masque,
                            ajoute: l.id.starts_with(reglages::PREFIXE_AJOUT),
                            lat: l.lat,
                            lon: l.lon,
                            sur_la_carte: sur_la_carte(masque),
                        }
                    })
                    .collect()
            })
            .unwrap_or_default();
        let position = point.and_then(|[u, v]| Some(dessin.as_ref().ok()?.position(u, v)));
        let fond_refus = dessin.as_ref().ok().and_then(|d| d.fond_refus);
        let (raison, rapport, cadrage) = match dessin {
            Ok(d) => (None, Some(d.rapport()), d.cadrage),
            Err(Vide::Photos(itineraire::Raison::AucunePhotoGeolocalisee)) => {
                (Some("carte_vide.photos"), None, None)
            }
            Err(Vide::Photos(itineraire::Raison::UnSeulLieu)) => {
                (Some("carte_vide.un_lieu"), None, None)
            }
            Err(Vide::ToutMasque) => (Some("carte_vide.masques"), None, None),
            Err(_) => (Some("carte_vide"), None, None),
        };
        InfosCarte {
            raison,
            rapport,
            cadrage,
            relie_par_defaut,
            lieux,
            position,
            fond_refus,
            nuanciers,
        }
    }
}

/// Ce que l'écran demande pour une carte (C-s4) : sa source, aplatie comme
/// dans `album.json`, ses réglages et la largeur de sa boîte.
#[derive(Debug, Clone, serde::Deserialize)]
pub struct DemandeInfos {
    #[serde(flatten)]
    pub source: SourceCarte,
    #[serde(default)]
    pub reglages: ReglagesCarte,
    pub largeur_mm: f64,
    /// Un point du dessin, en fractions de sa largeur et de sa hauteur : la
    /// réponse en donne la position (un clic, un lieu lâché ; K1).
    #[serde(default)]
    pub point: Option<[f64; 2]>,
}

impl DemandeInfos {
    pub fn de(source: &SourceCarte, reglages: &ReglagesCarte, largeur_mm: f64) -> Self {
        DemandeInfos {
            source: source.clone(),
            reglages: reglages.clone(),
            largeur_mm,
            point: None,
        }
    }
}

/// [`InfosCarte`] d'une carte, posée ou à poser, sur cet album (C-s4). La
/// source des photos se lit même quand l'album ne porte encore aucune carte
/// des photos : c'est ce que le bouton « Ajouter une carte » demande.
pub fn infos_de_l_album(
    album: &crate::model::Album,
    dir: Option<&Path>,
    d: &DemandeInfos,
) -> InfosCarte {
    let sources = sources_de_la_demande(album, d);
    let mut infos = sources.infos(&d.source, &d.reglages, d.largeur_mm, d.point);
    // Le fond détaillé ne se peint pas pour répondre : on demande seulement
    // s'il est là.
    if let (FondDeCarte::Detaille, Some(dir)) = (d.reglages.fond, dir) {
        infos.fond_refus = sources
            .dessin(&d.source, &d.reglages, d.largeur_mm)
            .ok()
            .and_then(|x| releve::refus(&dir.join(releve::DOSSIER), &x));
    }
    infos
}

fn sources_de_la_demande(album: &crate::model::Album, d: &DemandeInfos) -> Sources {
    let mut sources = Sources::sans_fonds(album);
    if d.source == SourceCarte::Photos && sources.photos.is_none() {
        sources.photos = Some(photos_de_l_album(album));
    }
    sources
}

/// Télécharger le fond détaillé de cette carte dans le dossier de l'album
/// (K3) : [`releve::telecharger`], pour la carte telle que l'écran la porte.
/// **Le seul chemin de l'app vers le réseau des cartes**, d'un clic.
pub fn telecharger_le_fond(
    album: &crate::model::Album,
    dir: &Path,
    d: &DemandeInfos,
    transport: &(dyn crate::voyage::lien::Transport + Sync),
    attente: std::time::Duration,
    suivi: &(dyn Fn(usize, usize) -> bool + Sync),
) -> Result<releve::Bilan, releve::Erreur> {
    let dessin = sources_de_la_demande(album, d)
        .dessin(&d.source, &d.reglages, d.largeur_mm)
        .map_err(|_| releve::Erreur::Format("la carte ne dessine rien".into()))?;
    releve::telecharger(dir, &dessin, transport, attente, suivi)
}

/// Une carte de l'album dessinée pour l'écran : ce qui l'identifie (sa source
/// aplatie, ses réglages, la largeur de sa boîte) et son dessin. L'écran
/// retrouve le dessin d'un objet par sa source et ses réglages, à la largeur la
/// plus proche.
#[derive(Debug, Clone, Serialize)]
pub struct CarteDessinee {
    #[serde(flatten)]
    pub source: SourceCarte,
    #[serde(skip_serializing_if = "ReglagesCarte::est_defaut")]
    pub reglages: ReglagesCarte,
    pub largeur_mm: f64,
    pub dessin: Dessin,
}

/// L'accent de l'album, que la palette Thème lit : **sa couleur de
/// couverture**, que le thème y a copiée. Jamais `album.theme` : le rendu ne
/// lit pas le nom d'un thème.
pub fn accent_de(album: &crate::model::Album) -> Option<[f64; 3]> {
    album
        .cover
        .as_ref()?
        .fond
        .as_deref()
        .and_then(crate::couleur::parse)
}

/// Le dessin de rendu d'une carte, **le même pour le PDF et pour l'écran** :
/// [`reglages::rendre`] avec les réglages de la carte, à la largeur réelle de
/// sa boîte (une épingle a une taille d'impression, et le regroupement se
/// décide en mm de page). Une carte de voyage n'a pas d'épingle : sa largeur
/// ne change rien à son dessin.
pub fn dessin_d_une_carte(
    itineraire: &Itineraire,
    plage: Range<usize>,
    reglages: &ReglagesCarte,
    largeur_mm: f64,
    accent: Option<[f64; 3]>,
    fonds: Option<&Path>,
) -> Result<Dessin, Erreur> {
    let mesure = |s: &str, pt: f64| crate::font::text_width_mm(s, pt);
    let largeur_mm = if largeur_mm.is_finite() && largeur_mm > 0.0 {
        largeur_mm
    } else {
        COTE_MM
    };
    reglages::rendre(
        itineraire,
        plage,
        reglages,
        &Page {
            largeur_mm,
            accent,
            mesure: &mesure,
            fonds,
        },
    )
}

/// Le dessin de rendu de chaque carte de l'album, une fois par source, réglages
/// et largeur. C'est ce que l'écran lit, de [`Sources::dessin`] comme le PDF,
/// et il n'en dessine jamais d'autre. Une carte qui ne dessine rien est
/// absente : l'écran la dit vide, comme le prévol.
pub fn dessins_de_l_album(album: &crate::model::Album, dir: &Path) -> Vec<CarteDessinee> {
    let sources = Sources::de(album, dir);
    let mut sortie: Vec<CarteDessinee> = Vec::new();
    for (source, reglages, largeur_mm) in cartes_de(album) {
        let deja = sortie
            .iter()
            .any(|c| c.source == *source && c.reglages == *reglages && c.largeur_mm == largeur_mm);
        if deja {
            continue;
        }
        if let Ok(dessin) = sources.dessin(source, reglages, largeur_mm) {
            sortie.push(CarteDessinee {
                source: source.clone(),
                reglages: reglages.clone(),
                largeur_mm,
                dessin,
            });
        }
    }
    sortie
}

/// L'actif compilé, embarqué.
pub const ACTIF: &[u8] = include_bytes!("../../assets/carte/carte.bin");

/// Le plus grand côté du dessin, en mm : une carte pleine page de l'album.
pub const COTE_MM: f64 = 180.0;
/// Le plafond de sommets du tracé (plan D9).
pub const SOMMETS_MAX: usize = 500;
/// La tolérance du tracé, en mm à l'échelle d'impression (plan D9).
pub const TOLERANCE_TRACE_MM: f64 = 0.2;
/// Celle d'un trajet courbe : à 0,2 mm, ses arcs se liraient en ligne brisée.
const TOLERANCE_ARC_MM: f64 = 0.02;

const MARGE: f64 = 0.10;
const RAPPORT_MAX: f64 = 2.1;
/// Plus près que cela, la carte dépasse ce que le 1:10m sait dessiner (un
/// kilomètre) : un voyage dans un seul quartier reste une carte de 30 km.
const ETENDUE_MIN_KM: f64 = 30.0;
/// Le même plancher sous un fond détaillé (K2), pour un cadrage à la main : un
/// quartier s'y lit.
const ETENDUE_MIN_DETAILLE_KM: f64 = 4.0;
const VILLE_KM: f64 = 60.0;
const REGION_KM: f64 = 2500.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Niveau {
    Ville,
    Region,
    Monde,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Terre,
    Lacs,
    Rivieres,
    Frontieres,
    Cotes,
    /// Le tracé au sol.
    Trace,
    /// Le tracé aérien : arcs de grand cercle.
    Vol,
    /// Les étapes, en petits disques (P-s5) : jamais produit par
    /// [`dessiner`], ajouté au dessin de rendu par [`Dessin::pour_le_rendu`].
    Reperes,
    /// Les épingles de la carte des photos (C-s2) : jamais produit par
    /// [`dessiner`], posé par [`Dessin::avec_epingles`].
    Epingles,
    /// La mer d'une palette qui en pose une (Nuit, Sépia, C-s3a) : un
    /// rectangle sous tout le reste, posé par [`Dessin::peindre`]. Un rôle
    /// nouveau s'ajoute à la fin de l'énumération : le code des autres, que
    /// l'empreinte lit, ne bouge pas.
    Fond,
    /// Les filets du cadre et la barre de l'échelle (K1), posés par
    /// `habillage.rs`.
    Cadre,
    Echelle,
    /// Les traits du fond détaillé (K2) : eaux, routes, rails, frontières,
    /// un calque par trait, posés par `detail.rs`.
    Detail,
}

/// Comment un calque se pose. Les mesures sont en mm **à la taille du dessin**
/// (`COTE_MM`) : P-s5 les met à l'échelle de la boîte.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(tag = "style", rename_all = "snake_case")]
pub enum Style {
    /// Les chemins sont fermés, à remplir.
    Remplir,
    /// Les chemins sont ouverts (ou fermés), à tracer ; `pointille` : plein, vide.
    Tracer {
        epaisseur_mm: f64,
        pointille: Option<[f64; 2]>,
    },
}

impl Role {
    pub fn style(self) -> Style {
        match self {
            Role::Terre | Role::Lacs => Style::Remplir,
            Role::Rivieres => Style::Tracer {
                epaisseur_mm: 0.08,
                pointille: None,
            },
            Role::Frontieres => Style::Tracer {
                epaisseur_mm: 0.10,
                pointille: None,
            },
            Role::Cotes => Style::Tracer {
                epaisseur_mm: 0.15,
                pointille: None,
            },
            Role::Trace => Style::Tracer {
                epaisseur_mm: 0.50,
                pointille: None,
            },
            Role::Vol => Style::Tracer {
                epaisseur_mm: 0.40,
                pointille: Some([1.2, 0.9]),
            },
            Role::Reperes | Role::Epingles | Role::Fond | Role::Echelle => Style::Remplir,
            Role::Cadre | Role::Detail => Style::Tracer {
                epaisseur_mm: 0.70,
                pointille: None,
            },
        }
    }

    /// Le contour de même encre qu'un calque rempli porte, en mm à la taille
    /// du dessin. La terre est coupée à l'antiméridien en deux moitiés qui se
    /// touchent : un lecteur anti-crénelé laisse entre elles un filet de
    /// papier, et un contour de la couleur de la terre le recouvre.
    pub fn contour_mm(self) -> Option<f64> {
        match self {
            Role::Terre => Some(0.12),
            _ => None,
        }
    }

    fn code(self) -> u8 {
        self as u8
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Calque {
    pub role: Role,
    pub style: Style,
    /// `#rrggbb`, celle de la palette ([`Encres::encre`]) : le PDF la lit, et
    /// l'écran la lit du dump, comme les chemins.
    pub encre: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub contour_mm: Option<f64>,
    pub chemins: Vec<Chemin>,
    /// L'auteur a choisi cette encre (K1) : la palette n'y touche pas.
    #[serde(skip)]
    pub encre_choisie: bool,
}

impl Calque {
    pub fn de(role: Role, chemins: Vec<Chemin>) -> Self {
        Calque {
            role,
            style: role.style(),
            encre: Encres::papier().encre(role).to_string(),
            contour_mm: role.contour_mm(),
            chemins,
            encre_choisie: false,
        }
    }

    /// Ce calque dans l'encre que l'auteur a choisie.
    fn choisie(mut self, encre: String) -> Self {
        self.encre = encre;
        self.encre_choisie = true;
        self
    }
}

/// Une étape posée sur la carte, en mm.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Repere {
    /// Le rang de l'étape dans `Voyage::etapes`.
    pub etape: usize,
    pub x: f64,
    pub y: f64,
}

/// Une carte dessinée : `viewbox` est `[0, 0, largeur, hauteur]` en mm, **y
/// vers le bas** comme celui d'un ornement.
#[derive(Debug, Clone, Serialize)]
pub struct Dessin {
    pub viewbox: [f64; 4],
    pub niveau: Niveau,
    pub projection: Projection,
    /// Dans l'ordre où ils se posent : la terre d'abord, le tracé en dernier.
    pub calques: Vec<Calque>,
    pub reperes: Vec<Repere>,
    /// Les épingles posées par [`Dessin::avec_epingles`] ; vide sinon.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub epingles: Vec<Epingle>,
    /// Les numéros et les noms, dans la police de l'album ; vide sinon.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub textes: Vec<Texte>,
    /// Les noms sans place, tus et comptés.
    #[serde(skip_serializing_if = "is_zero")]
    pub noms_tus: usize,
    /// Le cadrage que ce dessin montre (C-s4) : le manuel tel qu'il a été
    /// demandé, ou l'équivalent du cadrage automatique. C'est de là que part
    /// un cadrage à la souris. Hors de l'empreinte.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cadrage: Option<Cadrage>,
    /// Le plan de la projection sous le dessin : l'abscisse de son bord gauche,
    /// l'ordonnée de son bord haut, les mm de dessin par rayon terrestre (K1).
    #[serde(skip)]
    pub plan: [f64; 3],
    /// L'image du fond détaillé (K2), sous tous les calques, étirée à la vue.
    #[serde(
        rename = "image",
        skip_serializing_if = "Option::is_none",
        serialize_with = "detail::en_data"
    )]
    pub raster: Option<std::sync::Arc<detail::Raster>>,
    /// Pourquoi le fond détaillé demandé n'y est pas : la carte porte alors le
    /// fond embarqué.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fond_refus: Option<Refus>,
}

fn is_zero(n: &usize) -> bool {
    *n == 0
}

#[derive(Debug, Clone, PartialEq)]
pub enum Erreur {
    /// La plage ne contient aucune étape du voyage.
    PlageVide,
    /// L'actif embarqué est illisible : un défaut de fabrication, pas d'usage.
    Actif(String),
}

impl std::fmt::Display for Erreur {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Erreur::PlageVide => write!(f, "carte : aucune étape dans la plage"),
            Erreur::Actif(e) => write!(f, "carte : {e}"),
        }
    }
}

impl std::error::Error for Erreur {}

fn r3(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}

/// Le rayon d'un repère d'étape, en mm à la taille du dessin.
pub const REPERE_RAYON_MM: f64 = 0.9;

impl Dessin {
    /// Le dessin tel que les deux rendus le posent : celui de [`dessiner`],
    /// plus un dernier calque, les étapes en disques. Les repères restent des
    /// points dans `dessiner` (et dans ses empreintes d'or) ; ils deviennent
    /// des chemins ici, **une seule fois**, pour que le PDF et l'écran
    /// n'aient à interpréter rien d'autre qu'un calque.
    pub fn pour_le_rendu(mut self) -> Dessin {
        const K: f64 = 0.552_284_749_8; // le quart de cercle en cubiques
        let r = REPERE_RAYON_MM;
        let chemins: Vec<Chemin> = self
            .reperes
            .iter()
            .map(|p| {
                let (x, y) = (p.x, p.y);
                let c = K * r;
                Chemin {
                    segments: vec![
                        Segment::Vers { x: x + r, y },
                        Segment::Courbe {
                            x1: x + r,
                            y1: y + c,
                            x2: x + c,
                            y2: y + r,
                            x,
                            y: y + r,
                        },
                        Segment::Courbe {
                            x1: x - c,
                            y1: y + r,
                            x2: x - r,
                            y2: y + c,
                            x: x - r,
                            y,
                        },
                        Segment::Courbe {
                            x1: x - r,
                            y1: y - c,
                            x2: x - c,
                            y2: y - r,
                            x,
                            y: y - r,
                        },
                        Segment::Courbe {
                            x1: x + c,
                            y1: y - r,
                            x2: x + r,
                            y2: y - c,
                            x: x + r,
                            y,
                        },
                        Segment::Ferme,
                    ],
                    evenodd: false,
                }
            })
            .collect();
        if !chemins.is_empty() {
            self.calques.push(Calque::de(Role::Reperes, chemins));
        }
        self
    }

    /// Le même dessin dans une autre palette : chaque calque et chaque texte
    /// reprend son encre de la table, et une palette qui pose une mer ajoute,
    /// **sous tout le reste**, un calque [`Role::Fond`] qui couvre la vue.
    /// Papier ne change rien : ni encre, ni calque, ni octet.
    pub fn peindre(mut self, encres: &Encres) -> Dessin {
        for c in self.calques.iter_mut().filter(|c| !c.encre_choisie) {
            c.encre = encres.encre(c.role).to_string();
        }
        for t in self.textes.iter_mut().filter(|t| !t.encre_choisie) {
            t.encre = encres.texte(t.role).to_string();
        }
        if encres.fond.is_some() && self.raster.is_none() && self.calque(Role::Fond).is_none() {
            let [x, y, w, h] = self.viewbox;
            let rect = Chemin {
                segments: vec![
                    Segment::Vers { x, y },
                    Segment::Ligne { x: x + w, y },
                    Segment::Ligne { x: x + w, y: y + h },
                    Segment::Ligne { x, y: y + h },
                    Segment::Ferme,
                ],
                evenodd: false,
            };
            let mut fond = Calque::de(Role::Fond, vec![rect]);
            fond.encre = encres.encre(Role::Fond).to_string();
            self.calques.insert(0, fond);
        }
        self
    }

    /// Le rapport largeur/hauteur du dessin, que la boîte d'une carte garde.
    pub fn rapport(&self) -> f64 {
        self.viewbox[2] / self.viewbox[3]
    }

    /// La position géographique d'un point du dessin, en fractions de sa
    /// largeur et de sa hauteur (0..1, y vers le bas) : un clic (K1).
    pub fn position(&self, u: f64, v: f64) -> Position {
        let [x0, y1, e] = self.plan;
        let borne = |t: f64| {
            if t.is_finite() {
                t.clamp(0.0, 1.0)
            } else {
                0.5
            }
        };
        let (x, y) = (borne(u) * self.viewbox[2], borne(v) * self.viewbox[3]);
        let (lon, lat) = self.projection.inverse_partout(x0 + x / e, y1 - y / e);
        let r5 = |v: f64| (v * 1e5).round() / 1e5;
        Position {
            lat: r5(lat.clamp(-90.0, 90.0)),
            lon: r5(envelopper(lon + self.projection.lon0())),
        }
    }

    /// Les kilomètres d'un millimètre de dessin, au centre de la carte.
    fn km_par_mm(&self) -> f64 {
        let etirement = match self.projection {
            Projection::Mercator { .. } => {
                1.0 / self.position(0.5, 0.5).lat.to_radians().cos().max(1e-6)
            }
            _ => 1.0,
        };
        geometrie::RAYON_KM / self.plan[2] / etirement
    }

    /// Tous les points de tous les chemins, et les repères.
    pub fn points(&self) -> impl Iterator<Item = (f64, f64)> + '_ {
        let chemins = self
            .calques
            .iter()
            .flat_map(|c| c.chemins.iter())
            .flat_map(|c| c.segments.iter())
            .filter_map(|s| match *s {
                Segment::Vers { x, y } | Segment::Ligne { x, y } | Segment::Courbe { x, y, .. } => {
                    Some((x, y))
                }
                Segment::Ferme => None,
            });
        chemins.chain(self.reperes.iter().map(|r| (r.x, r.y)))
    }

    /// Les sommets du tracé (au sol et aérien).
    pub fn sommets_du_trace(&self) -> usize {
        self.calques
            .iter()
            .filter(|c| matches!(c.role, Role::Trace | Role::Vol))
            .flat_map(|c| c.chemins.iter())
            .map(|c| {
                c.segments
                    .iter()
                    .filter(|s| !matches!(s, Segment::Ferme))
                    .count()
            })
            .sum()
    }

    pub fn calque(&self, role: Role) -> Option<&Calque> {
        self.calques.iter().find(|c| c.role == role)
    }

    /// FNV-1a 64 de ce que le dessin porte, lu au micromètre : deux dessins
    /// d'une même entrée portent la même empreinte, sur tous les systèmes.
    pub fn empreinte(&self) -> String {
        let mut h = Fnv(0xcbf29ce484222325);
        let g = |v: f64| (v * 1000.0).round() as i64;
        for v in self.viewbox {
            h.i64(g(v));
        }
        h.i64(self.niveau as i64);
        for c in &self.calques {
            h.i64(c.role.code() as i64);
            h.i64(c.chemins.len() as i64);
            for ch in &c.chemins {
                h.i64(ch.evenodd as i64);
                h.i64(ch.segments.len() as i64);
                for s in &ch.segments {
                    match *s {
                        Segment::Vers { x, y } => (h.i64(1), h.i64(g(x)), h.i64(g(y))),
                        Segment::Ligne { x, y } => (h.i64(2), h.i64(g(x)), h.i64(g(y))),
                        Segment::Courbe { x, y, .. } => (h.i64(3), h.i64(g(x)), h.i64(g(y))),
                        Segment::Ferme => (h.i64(4), (), ()),
                    };
                }
            }
        }
        for r in &self.reperes {
            h.i64(r.etape as i64);
            h.i64(g(r.x));
            h.i64(g(r.y));
        }
        // Ce que `avec_epingles` pose n'entre dans l'empreinte que s'il y est :
        // celle d'une carte de voyage est celle d'avant.
        for e in &self.epingles {
            h.i64(e.lieux as i64);
            h.i64(g(e.x));
            h.i64(g(e.y));
        }
        for t in &self.textes {
            h.i64(g(t.x));
            h.i64(g(t.y));
            h.i64(g(t.corps_mm));
            for b in t.texte.bytes() {
                h.i64(b as i64);
            }
        }
        if self.noms_tus > 0 {
            h.i64(self.noms_tus as i64);
        }
        if let Some(r) = &self.raster {
            r.jpeg.iter().for_each(|b| h.i64(*b as i64));
        }
        format!("{:016x}", h.0)
    }
}

struct Fnv(u64);

impl Fnv {
    fn i64(&mut self, v: i64) {
        for b in v.to_le_bytes() {
            self.0 ^= b as u64;
            self.0 = self.0.wrapping_mul(0x100000001b3);
        }
    }
}

fn actif() -> Result<&'static Actif<'static>, Erreur> {
    static LU: OnceLock<Result<Actif<'static>, String>> = OnceLock::new();
    LU.get_or_init(|| Actif::lire(ACTIF))
        .as_ref()
        .map_err(|e| Erreur::Actif(e.clone()))
}

/// La longitude médiane circulaire : parmi les longitudes données, celle qui
/// minimise la somme des écarts angulaires aux autres ; à égalité, la plus
/// petite. Pour des longitudes qui tiennent sur un côté du monde, c'est la
/// médiane ordinaire ; pour `[179, -179]`, l'une ou l'autre, jamais 0.
pub fn longitude_mediane(lons: &[f64]) -> f64 {
    let somme = |c: f64| lons.iter().map(|l| envelopper(l - c).abs()).sum::<f64>();
    let mut meilleur = (f64::MAX, 0.0);
    for &c in lons {
        let s = somme(c);
        if s < meilleur.0 - 1e-9 || ((s - meilleur.0).abs() <= 1e-9 && c < meilleur.1) {
            meilleur = (s, c);
        }
    }
    meilleur.1
}

/// Le centre d'une carte du monde : l'antipode du milieu du plus grand vide de
/// longitudes entre les points. Les points tiennent alors du même côté de la
/// couture, qui tombe là où personne n'a dormi ; à égalité de deux vides, le
/// plus à l'ouest.
pub fn centre_du_monde(points: &[P]) -> f64 {
    let mut lons: Vec<f64> = points.iter().map(|&(_, lon)| envelopper(lon)).collect();
    lons.sort_by(|a, b| a.partial_cmp(b).unwrap());
    lons.dedup();
    let Some(&premier) = lons.first() else {
        return 0.0;
    };
    // Le vide qui suit chaque longitude, en tournant ; le dernier boucle sur le premier.
    let (mut meilleur, mut debut) = (f64::MIN, premier);
    for (i, &l) in lons.iter().enumerate() {
        let suivante = lons.get(i + 1).copied().unwrap_or(premier + 360.0);
        let vide = suivante - l;
        if vide > meilleur + 1e-9 {
            meilleur = vide;
            debut = l;
        }
    }
    let couture = debut + meilleur / 2.0;
    envelopper(couture + 180.0)
}

/// Le cadre : du plan de la projection aux millimètres.
struct Cadre {
    x0: f64,
    y1: f64,
    echelle: f64,
    largeur: f64,
    hauteur: f64,
    /// Les bornes du cadre dans le plan : `(x0, y0, x1, y1)`.
    plan: (f64, f64, f64, f64),
}

impl Cadre {
    fn mm(&self, p: P) -> P {
        (
            r3((p.0 - self.x0) * self.echelle),
            r3((self.y1 - p.1) * self.echelle),
        )
    }

    fn rect(&self) -> Rect {
        Rect {
            x0: 0.0,
            y0: 0.0,
            x1: self.largeur,
            y1: self.hauteur,
        }
    }
}

/// Le cadre d'un cadrage manuel : centré sur son point, le plus grand côté de
/// deux demi-étendues, au rapport du cadrage automatique des mêmes points.
fn cadre_manuel(proj: &Projection, points: &[P], c: &Cadrage, minimum_km: f64) -> Cadre {
    let auto = cadre(proj, points);
    let rapport = auto.largeur / auto.hauteur;
    let (cx, cy) = proj.projeter(0.0, c.lat.clamp(-85.0, 85.0));
    // Le plan est en rayons terrestres ; Mercator y étire d'un facteur 1/cos.
    let etirement = match proj {
        Projection::Mercator { .. } => 1.0 / c.lat.clamp(-85.0, 85.0).to_radians().cos(),
        _ => 1.0,
    };
    let cote = 2.0 * c.demi_km.max(minimum_km / 2.0) / geometrie::RAYON_KM * etirement;
    let (mut w, mut h) = if rapport >= 1.0 {
        (cote, cote / rapport)
    } else {
        (cote * rapport, cote)
    };
    let (mut ox, mut oy) = (cx - w / 2.0, cy - h / 2.0);
    if let Some((dw, dh)) = proj.demi_monde() {
        w = w.min(2.0 * dw);
        h = h.min(2.0 * dh);
        ox = ox.clamp(-dw, dw - w);
        oy = oy.clamp(-dh, dh - h);
    }
    cadre_de(ox, oy, w, h)
}

fn cadre_de(ox: f64, oy: f64, w: f64, h: f64) -> Cadre {
    let echelle = COTE_MM / w.max(h);
    Cadre {
        x0: ox,
        y1: oy + h,
        echelle,
        largeur: r3(w * echelle),
        hauteur: r3(h * echelle),
        plan: (ox, oy, ox + w, oy + h),
    }
}

fn cadre(proj: &Projection, points: &[P]) -> Cadre {
    let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for p in points {
        x0 = x0.min(p.0);
        x1 = x1.max(p.0);
        y0 = y0.min(p.1);
        y1 = y1.max(p.1);
    }
    let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    let minimum = ETENDUE_MIN_KM / geometrie::RAYON_KM;
    let mut w = (x1 - x0).max(minimum);
    let mut h = (y1 - y0).max(minimum);
    let marge = MARGE * w.max(h);
    w += 2.0 * marge;
    h += 2.0 * marge;
    if w > RAPPORT_MAX * h {
        h = w / RAPPORT_MAX;
    } else if h > RAPPORT_MAX * w {
        w = h / RAPPORT_MAX;
    }
    let (mut ox, mut oy) = (cx - w / 2.0, cy - h / 2.0);
    if let Some((dw, dh)) = proj.demi_monde() {
        w = w.min(2.0 * dw);
        h = h.min(2.0 * dh);
        ox = ox.clamp(-dw, dw - w);
        oy = oy.clamp(-dh, dh - h);
    }
    cadre_de(ox, oy, w, h)
}

/// Le fond d'une couche : ce que l'emprise touche, coupé aux coutures, projeté,
/// rogné au cadre.
struct Fond<'a> {
    proj: &'a Projection,
    cadre: &'a Cadre,
    /// `(lon min, lon max, lat min, lat max)` relatifs, `None` : tout lire.
    fenetre: Option<(f64, f64, f64, f64)>,
}

impl Fond<'_> {
    fn touche(&self, boite: [i32; 4]) -> bool {
        let Some((lo, hi, la0, la1)) = self.fenetre else {
            return true;
        };
        let e = ECHELLE;
        let (a, b, c, d) = (
            boite[0] as f64 / e,
            boite[2] as f64 / e,
            boite[1] as f64 / e,
            boite[3] as f64 / e,
        );
        if d < la0 || c > la1 {
            return false;
        }
        let lon0 = self.proj.lon0();
        (-1..=1).any(|m| {
            let s = 360.0 * m as f64 - lon0;
            b + s >= lo && a + s <= hi
        })
    }

    fn couche(&self, actif: &Actif, couche: Couche, role: Role) -> Result<Option<Calque>, Erreur> {
        let surface = couche.est_surface();
        let mut chemins = Vec::new();
        for partie in actif.parties(couche) {
            let partie = partie.map_err(Erreur::Actif)?;
            if !self.touche(partie.boite) {
                continue;
            }
            let pts = partie.points().map_err(Erreur::Actif)?;
            for morceau in decouper_fuseau(&pts, self.proj.lon0(), surface) {
                let plan: Vec<P> = morceau
                    .iter()
                    .map(|&(lon, lat)| self.cadre.mm(self.proj.projeter(lon, lat)))
                    .collect();
                let rect = self.cadre.rect();
                if surface {
                    let p = arrondir(&rect.polygone(&plan));
                    if p.len() >= 3 && aire(&p) != 0.0 {
                        chemins.push(chemin(&p, true));
                    }
                } else {
                    for l in rect.ligne(&plan) {
                        let l = dedoublonner(&arrondir(&l));
                        if l.len() >= 2 {
                            chemins.push(chemin(&l, false));
                        }
                    }
                }
            }
        }
        Ok((!chemins.is_empty()).then(|| Calque::de(role, chemins)))
    }
}

fn arrondir(p: &[P]) -> Vec<P> {
    p.iter().map(|&(x, y)| (r3(x), r3(y))).collect()
}

fn dedoublonner(p: &[P]) -> Vec<P> {
    let mut s: Vec<P> = Vec::with_capacity(p.len());
    for &q in p {
        if s.last() != Some(&q) {
            s.push(q);
        }
    }
    s
}

fn aire(p: &[P]) -> f64 {
    (0..p.len())
        .map(|i| p[i].0 * p[(i + 1) % p.len()].1 - p[(i + 1) % p.len()].0 * p[i].1)
        .sum::<f64>()
        / 2.0
}

fn chemin(p: &[P], ferme: bool) -> Chemin {
    let mut segments = Vec::with_capacity(p.len() + 1);
    for (i, &(x, y)) in p.iter().enumerate() {
        segments.push(if i == 0 {
            Segment::Vers { x, y }
        } else {
            Segment::Ligne { x, y }
        });
    }
    if ferme {
        segments.push(Segment::Ferme);
    }
    Chemin {
        segments,
        evenodd: false,
    }
}

/// La carte des étapes `plage` du voyage (les rangs hors du voyage sont
/// ignorés). Même voyage, même plage : même dessin, à la même empreinte.
pub fn dessiner(voyage: &Itineraire, plage: Range<usize>) -> Result<Dessin, Erreur> {
    dessiner_cadre(voyage, plage, None, false)
}

/// [`dessiner`], cadré à la main quand `cadrage` est donné (C-s3a) : le centre
/// et la demi-étendue décident de la projection, du niveau et de l'emprise ;
/// le rapport reste celui du cadrage automatique (la boîte ne change pas de
/// forme quand on zoome). Une étape hors du cadre n'a pas de repère.
/// `detaille` : la carte demande le fond détaillé, le cadrage peut descendre
/// plus près.
pub fn dessiner_cadre(
    voyage: &Itineraire,
    plage: Range<usize>,
    cadrage: Option<&Cadrage>,
    detaille: bool,
) -> Result<Dessin, Erreur> {
    let plage = plage.start..plage.end.min(voyage.lieux.len());
    if plage.start >= plage.end {
        return Err(Erreur::PlageVide);
    }
    let etapes = &voyage.lieux[plage.clone()];
    let actif = actif()?;

    // Le centre, puis le tracé en géographie.
    let lons: Vec<f64> = etapes.iter().map(|e| e.lon).collect();
    let pieces = trace::pieces(voyage, &plage);
    let mut geo: Vec<P> = etapes.iter().map(|e| (e.lat, e.lon)).collect();
    geo.extend(pieces.iter().flat_map(|p| p.points.iter().copied()));

    // L'étendue, en kilomètres, sur le monde enroulé autour d'un centre.
    let etendue = |lon0: f64| -> (Niveau, f64) {
        let (mut lmin, mut lmax, mut amin, mut amax) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
        for &(lat, lon) in &geo {
            let rel = envelopper(lon - lon0);
            lmin = lmin.min(rel);
            lmax = lmax.max(rel);
            amin = amin.min(lat);
            amax = amax.max(lat);
        }
        let lat_mid = (amin + amax) / 2.0;
        let largeur_km = (lmax - lmin) * 111.195 * lat_mid.to_radians().cos();
        let hauteur_km = (amax - amin) * 111.195;
        let diagonale = largeur_km.hypot(hauteur_km);
        let niveau = if diagonale < VILLE_KM {
            Niveau::Ville
        } else if diagonale < REGION_KM {
            Niveau::Region
        } else {
            Niveau::Monde
        };
        (niveau, lat_mid)
    };
    // Une ville ou une région se centre sur la médiane des étapes. Le monde
    // place sa couture au milieu du plus grand vide de longitudes **entre les
    // étapes** (P-s5) : la médiane, elle, tombait au milieu des États-Unis sur
    // le voyage réel, entre deux villes visitées. Les étapes seules : un tour
    // du monde a des vols dans tous les vides, et si le tracé comptait, la
    // couture tomberait n'importe où ; ce qu'elle traverse alors est un
    // trajet, coupé et ramené de chaque côté, jamais une ville.
    let mut lon0 = longitude_mediane(&lons);
    let (mut niveau, mut lat_mid) = etendue(lon0);
    if niveau == Niveau::Monde {
        lon0 = centre_du_monde(&etapes.iter().map(|e| (e.lat, e.lon)).collect::<Vec<P>>());
        (niveau, lat_mid) = etendue(lon0);
    }
    if let Some(c) = cadrage {
        lon0 = envelopper(c.lon);
        lat_mid = c.lat;
        niveau = c.niveau();
    }
    let proj = match niveau {
        Niveau::Ville => Projection::Mercator { lon0 },
        Niveau::Region => Projection::Equirectangulaire {
            lon0,
            lat_ref: lat_mid,
        },
        Niveau::Monde => Projection::EqualEarth { lon0 },
    };

    // Le tracé dans le plan, coupé aux coutures.
    let mut plan_pieces: Vec<(Role, Vec<P>)> = Vec::new();
    for p in &pieces {
        let contour: Vec<P> = p.points.iter().map(|&(lat, lon)| (lon, lat)).collect();
        let morceaux = decouper_fuseau(&contour, lon0, false);
        let arrondie = voyage.courbe && p.corde && morceaux.len() == 1;
        for m in morceaux {
            let mut pts: Vec<P> = m
                .iter()
                .map(|&(lon, lat)| proj.projeter(lon, lat))
                .collect();
            if arrondie {
                pts = geometrie::cambrer(pts[0], pts[pts.len() - 1]);
            }
            plan_pieces.push((if p.vol { Role::Vol } else { Role::Trace }, pts));
        }
    }
    let plan_etapes: Vec<P> = etapes
        .iter()
        .map(|e| proj.projeter(envelopper(e.lon - lon0), e.lat))
        .collect();

    // L'emprise : les étapes et le tracé.
    let tous: Vec<P> = plan_etapes
        .iter()
        .copied()
        .chain(plan_pieces.iter().flat_map(|p| p.1.iter().copied()))
        .collect();
    let cadre = match cadrage {
        None => cadre(&proj, &tous),
        Some(c) => cadre_manuel(
            &proj,
            &tous,
            c,
            if detaille {
                ETENDUE_MIN_DETAILLE_KM
            } else {
                ETENDUE_MIN_KM
            },
        ),
    };
    let rect = cadre.rect();

    // Le fond.
    let fenetre = match (&proj, niveau) {
        (_, Niveau::Monde) => None,
        _ => {
            let (x0, y0, x1, y1) = cadre.plan;
            let (a, b) = (proj.inverse(x0, y0), proj.inverse(x1, y1));
            a.zip(b).map(|((lo0, la0), (lo1, la1))| {
                let pad = 0.02 * (lo1 - lo0).abs().max(la1 - la0);
                (
                    lo0.min(lo1) - pad,
                    lo0.max(lo1) + pad,
                    la0.min(la1) - pad,
                    la0.max(la1) + pad,
                )
            })
        }
    };
    let fond = Fond {
        proj: &proj,
        cadre: &cadre,
        fenetre,
    };
    let couches: &[(Couche, Role)] = if niveau == Niveau::Monde {
        &[
            (Couche::Terre50, Role::Terre),
            (Couche::Frontieres50, Role::Frontieres),
            (Couche::Cotes50, Role::Cotes),
        ]
    } else {
        &[
            (Couche::Terre10, Role::Terre),
            (Couche::Lacs10, Role::Lacs),
            (Couche::Rivieres10, Role::Rivieres),
            (Couche::Frontieres10, Role::Frontieres),
            (Couche::Cotes10, Role::Cotes),
        ]
    };
    let mut calques = Vec::new();
    for &(couche, role) in couches {
        calques.extend(fond.couche(actif, couche, role)?);
    }

    // Le tracé : en mm, recollé, simplifié sous le plafond, rogné.
    let mut en_mm: Vec<(Role, Vec<P>)> = Vec::new();
    for (role, pts) in &plan_pieces {
        let pts = dedoublonner(&pts.iter().map(|&p| cadre.mm(p)).collect::<Vec<_>>());
        if pts.len() < 2 {
            continue;
        }
        match en_mm.last_mut() {
            Some((r, dernier)) if r == role && dist(*dernier.last().unwrap(), pts[0]) <= 0.5 => {
                dernier.extend_from_slice(&pts[1..])
            }
            _ => en_mm.push((*role, pts)),
        }
    }
    let mut tolerance = if voyage.courbe {
        TOLERANCE_ARC_MM
    } else {
        TOLERANCE_TRACE_MM
    };
    let simplifie = loop {
        let s: Vec<(Role, Vec<P>)> = en_mm
            .iter()
            .flat_map(|(role, pts)| {
                let simple = arrondir(&douglas_peucker(pts, tolerance));
                rect.ligne(&simple)
                    .into_iter()
                    .map(move |l| (*role, arrondir(&l)))
            })
            .collect();
        let n: usize = s.iter().map(|p| p.1.len()).sum();
        if n <= SOMMETS_MAX || tolerance > COTE_MM {
            break s;
        }
        tolerance *= 1.5;
    };
    for role in [Role::Trace, Role::Vol] {
        let chemins: Vec<Chemin> = simplifie
            .iter()
            .filter(|(r, _)| *r == role)
            .map(|(_, p)| chemin(p, false))
            .collect();
        if !chemins.is_empty() {
            calques.push(Calque::de(role, chemins));
        }
    }

    let reperes = plan_etapes
        .iter()
        .enumerate()
        .filter_map(|(i, &p)| {
            let (x, y) = cadre.mm(p);
            // Cadrée à la main, une étape hors du cadre n'est pas sur la carte.
            let dehors = x < 0.0 || y < 0.0 || x > cadre.largeur || y > cadre.hauteur;
            (cadrage.is_none() || !dehors).then(|| Repere {
                etape: plage.start + i,
                x: x.clamp(0.0, cadre.largeur),
                y: y.clamp(0.0, cadre.hauteur),
            })
        })
        .collect();

    Ok(Dessin {
        viewbox: [0.0, 0.0, cadre.largeur, cadre.hauteur],
        niveau,
        projection: proj,
        calques,
        reperes,
        epingles: Vec::new(),
        textes: Vec::new(),
        noms_tus: 0,
        cadrage: Some(match cadrage {
            Some(c) => *c,
            None => cadrage_de(&proj, &cadre, lon0),
        }),
        plan: [cadre.x0, cadre.y1, cadre.echelle],
        raster: None,
        fond_refus: None,
    })
}

/// Le cadrage équivalent d'un cadre automatique : son centre et la moitié de
/// son plus grand côté, en kilomètres au centre. Equal Earth n'a pas d'inverse
/// ici : son centre se lit à l'échelle linéaire du monde, une approximation qui
/// ne sert que de point de départ à un cadrage à la main.
fn cadrage_de(proj: &Projection, cadre: &Cadre, lon0: f64) -> Cadrage {
    let (x0, y0, x1, y1) = cadre.plan;
    let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    let (lon, lat) = proj
        .inverse(cx, cy)
        .unwrap_or_else(|| match proj.demi_monde() {
            Some((dw, dh)) => (cx / dw * 180.0, cy / dh * 90.0),
            None => (0.0, 0.0),
        });
    let lat = lat.clamp(-85.0, 85.0);
    let etirement = match proj {
        Projection::Mercator { .. } => 1.0 / lat.to_radians().cos(),
        _ => 1.0,
    };
    let cote = (x1 - x0).max(y1 - y0);
    Cadrage {
        lat: r3(lat),
        lon: r3(envelopper(lon + lon0)),
        demi_km: r3(cote / 2.0 * geometrie::RAYON_KM / etirement),
    }
}

fn dist(a: P, b: P) -> f64 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

#[cfg(test)]
mod tests;
