//! Where a chapter happened, from the GPS the camera wrote.
//!
//! A chapter titled « 27 – 29 octobre 2013 » says when. « Porto-Vecchio,
//! 27 – 29 octobre » says where, which is what anybody actually remembers a
//! trip by. The coordinates are already in the files; all that was missing
//! was a gazetteer to turn them into a name.
//!
//! GeoNames `cities5000`, under CC BY 4.0 (see
//! `assets/cities5000-LICENSE.md`, which carries the attribution this
//! licence requires). Every populated place above five thousand
//! inhabitants: fine enough to name a Corsican village, coarse enough that
//! the nearest match is a place a reader has a chance of recognising.
//!
//! Nothing here decides anything on its own. A chapter whose photos carry no
//! GPS, or that sits far from any town, keeps its dates and says nothing
//! about a place it cannot name. Same rule as everywhere else in the engine:
//! a heuristic that is unsure stays quiet.

use std::sync::LazyLock;

/// The gazetteer, sorted by latitude so a lookup only reads a band of it.
const CITIES: &str = include_str!("../assets/cities5000.tsv");

/// `cities1000` : le même extrait, aux localités de plus de mille habitants.
/// **Pour les noms de la carte des photos seulement** ; les titres de chapitre
/// restent sur [`CITIES`], et aucune fiche ne bouge.
const CITIES_CARTE: &str = include_str!("../assets/cities1000.tsv");

/// How far a town may be and still name the place. Beyond this the chapter
/// happened somewhere else: a village 40 km up the coast is a wrong answer,
/// not an approximate one.
pub const MAX_KM: f64 = 30.0;

/// Share of a chapter's located photos that must agree on the same town for
/// it to become the title. A day trip that crosses three villages is not
/// « Bonifacio », it is just a day.
const AGREEMENT: f64 = 0.5;

#[derive(Debug, Clone, Copy, serde::Serialize)]
pub struct City {
    pub name: &'static str,
    pub lat: f64,
    pub lon: f64,
    /// ISO country code, for telling two Saint-Pierre apart in a log.
    pub country: &'static str,
    pub population: u32,
}

/// Parsed once. 70 000 lines of tab-separated text, a few milliseconds, and
/// only when an album actually carries coordinates.
static GAZETTEER: LazyLock<Vec<City>> = LazyLock::new(|| lire(CITIES));

static GAZETTEER_CARTE: LazyLock<Vec<City>> = LazyLock::new(|| lire(CITIES_CARTE));

fn lire(tsv: &'static str) -> Vec<City> {
    tsv.lines()
        .filter_map(|line| {
            let mut f = line.split('\t');
            let name = f.next()?;
            let lat = f.next()?.parse().ok()?;
            let lon = f.next()?.parse().ok()?;
            let country = f.next()?;
            let population = f.next()?.parse().ok()?;
            Some(City {
                name,
                lat,
                lon,
                country,
                population,
            })
        })
        .collect()
}

pub fn gazetteer() -> &'static [City] {
    &GAZETTEER
}

/// Kilometres between two coordinates, flat-earth style. Over the tens of
/// kilometres this module cares about, the error against a great circle is
/// centimetres, and the comparison runs seventy thousand times per photo.
pub fn distance_km(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
    const KM_PER_DEGREE: f64 = 111.195;
    let dlat = lat2 - lat1;
    // A degree of longitude shrinks towards the poles.
    let dlon = (lon2 - lon1) * ((lat1 + lat2) / 2.0).to_radians().cos();
    (dlat * dlat + dlon * dlon).sqrt() * KM_PER_DEGREE
}

/// How far a town's own name reasonably reaches, in kilometres, from its
/// population. A city of two million covers about ten; a village of five
/// thousand, a few hundred metres.
///
/// This exists because the gazetteer holds districts as ordinary towns:
/// « Paris 16 Passy » and « Paris 04 Hôtel-de-Ville » are entries of their
/// own, and a photo taken in the sixteenth really is nearer to the first
/// than to the point GeoNames calls Paris. Nobody names a holiday after an
/// arrondissement. Measuring each candidate against its own reach picks the
/// city there, and still picks Nanterre over Paris eleven kilometres out,
/// where the suburb is the true answer.
fn reach_km(population: u32) -> f64 {
    f64::from(population).sqrt() / 150.0
}

/// The town a point belongs to, with its distance, or `None` past
/// [`MAX_KM`]. Not simply the nearest: the one whose own reach the point
/// falls furthest inside.
pub fn nearest(lat: f64, lon: f64) -> Option<(&'static City, f64)> {
    plus_proche(gazetteer(), lat, lon)
}

/// Les noms de la carte des photos : [`nearest`] sur `cities1000`, même rayon
/// ([`MAX_KM`]), même règle de portée. Au-delà, pas de nom.
pub fn nearest_carte(lat: f64, lon: f64) -> Option<(&'static City, f64)> {
    plus_proche(&GAZETTEER_CARTE, lat, lon)
}

/// Le gazetteer des noms de carte (`cities1000`).
pub fn gazetteer_carte() -> &'static [City] {
    &GAZETTEER_CARTE
}

/// Un nom tel qu'on le tape : sans accent ni casse, tout ce qui n'est ni
/// lettre ni chiffre devenu une espace. Les lettres barrées et liées, que la
/// décomposition Unicode ne défait pas, se tapent sans leur barre.
fn cle_de_recherche(s: &str) -> String {
    use unicode_normalization::{char::is_combining_mark, UnicodeNormalization};
    let plat: String = s
        .nfd()
        .filter(|c| !is_combining_mark(*c))
        .flat_map(char::to_lowercase)
        .fold(String::with_capacity(s.len()), |mut plat, c| {
            match c {
                'ø' => plat.push('o'),
                'ł' => plat.push('l'),
                'đ' | 'ð' => plat.push('d'),
                'ı' => plat.push('i'),
                'æ' => plat.push_str("ae"),
                'œ' => plat.push_str("oe"),
                'ß' => plat.push_str("ss"),
                'þ' => plat.push_str("th"),
                c if c.is_alphanumeric() => plat.push(c),
                _ => plat.push(' '),
            }
            plat
        });
    plat.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Combien de villes une recherche propose.
pub const LIEUX_PROPOSES: usize = 8;

/// Les cercles de la recherche autour des lieux d'une carte, en km. Des cercles
/// et non la distance nue : dans chacun la population départage, sinon un
/// hameau voisin passerait toujours devant la ville qu'on cherche.
const CERCLES_KM: [f64; 3] = [100.0, 1000.0, 3000.0];

/// Les villes de `cities1000` dont le nom répond à `texte` (K1), au plus
/// `limite`. Le nom entier d'abord ; puis le cercle le plus proche d'un des
/// points de `pres` (les lieux de la carte, ou le centre de son cadrage) ; puis
/// un nom qui commence par `texte` avant un nom dont un autre mot le fait ;
/// puis la plus peuplée. Tout est embarqué, rien ne part.
pub fn chercher_carte(texte: &str, pres: &[(f64, f64)], limite: usize) -> Vec<&'static City> {
    static CLES: LazyLock<Vec<String>> = LazyLock::new(|| {
        GAZETTEER_CARTE
            .iter()
            .map(|c| cle_de_recherche(c.name))
            .collect()
    });
    let cle = cle_de_recherche(texte);
    if cle.is_empty() {
        return Vec::new();
    }
    let mot = format!(" {cle}");
    let cercle = |c: &City| {
        let d = pres
            .iter()
            .map(|&(lat, lon)| distance_km(lat, lon, c.lat, c.lon))
            .fold(f64::INFINITY, f64::min);
        CERCLES_KM.partition_point(|&r| r < d)
    };
    let mut trouves: Vec<((bool, usize, bool), &'static City)> = GAZETTEER_CARTE
        .iter()
        .zip(CLES.iter())
        .filter_map(|(ville, nom)| {
            let debute = nom.starts_with(&cle);
            (debute || nom.contains(&mot)).then(|| ((*nom != cle, cercle(ville), !debute), ville))
        })
        .collect();
    trouves.sort_by(|(a, x), (b, y)| {
        a.cmp(b)
            .then(y.population.cmp(&x.population))
            .then(x.name.cmp(y.name))
    });
    trouves.into_iter().map(|(_, c)| c).take(limite).collect()
}

fn plus_proche(cities: &'static [City], lat: f64, lon: f64) -> Option<(&'static City, f64)> {
    // The list is sorted by latitude: only the band that could hold a match
    // is worth measuring, which turns 64 000 comparisons into a few hundred.
    let margin = MAX_KM / 111.0;
    let lo = cities.partition_point(|c| c.lat < lat - margin);
    let hi = cities.partition_point(|c| c.lat < lat + margin);

    let mut best: Option<(&'static City, f64, f64)> = None;
    for c in &cities[lo..hi] {
        let d = distance_km(lat, lon, c.lat, c.lon);
        if d > MAX_KM {
            continue;
        }
        let score = d - reach_km(c.population);
        let better = match best {
            None => true,
            // Ties by name, so the answer never depends on the file's order.
            Some((bc, _, bs)) => score < bs || (score == bs && c.name < bc.name),
        };
        if better {
            best = Some((c, d, score));
        }
    }
    best.map(|(c, d, _)| (c, d))
}

/// The place a set of photos was taken, or `None` when they disagree, when
/// too few carry coordinates, or when there is simply no town nearby.
///
/// Every located photo votes for its own nearest town rather than the whole
/// chapter voting once on an average position: the midpoint of two ends of a
/// bay is the sea, and the sea has no name in this file.
pub fn place_of(points: &[(f64, f64)]) -> Option<&'static City> {
    if points.is_empty() {
        return None;
    }
    let mut votes: Vec<(&'static City, usize)> = Vec::new();
    for (lat, lon) in points {
        let Some((city, _)) = nearest(*lat, *lon) else {
            continue;
        };
        match votes.iter_mut().find(|(c, _)| std::ptr::eq(*c, city)) {
            Some((_, n)) => *n += 1,
            None => votes.push((city, 1)),
        }
    }
    // Ties go to the more populous town: between a hamlet and the town next
    // door, the one a reader places on a map wins.
    let (winner, count) = votes
        .into_iter()
        .max_by(|a, b| a.1.cmp(&b.1).then(a.0.population.cmp(&b.0.population)))?;
    (count as f64 >= points.len() as f64 * AGREEMENT).then_some(winner)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn on_cherche_une_ville_comme_on_la_tape() {
        let noms =
            |t: &str| -> Vec<&str> { chercher_carte(t, &[], 8).iter().map(|c| c.name).collect() };
        assert_eq!(chercher_carte("paris", &[], 8)[0].country, "FR");
        assert_eq!(noms("saint florent")[0], "Saint-Florent");
        assert_eq!(noms("  EVREUX ")[0], "Évreux");
        assert!(
            noms("vecchio").contains(&"Porto-Vecchio"),
            "{:?}",
            noms("vecchio")
        );
        assert!(noms("").is_empty() && noms("--").is_empty());
        assert_eq!(chercher_carte("a", &[], 5).len(), 5);
    }

    /// Une carte de Corse propose Corte avant Cortazar, sans enterrer Paris sous
    /// les hameaux voisins ; le nom entier passe toujours d'abord.
    #[test]
    fn une_ville_proche_de_la_carte_passe_devant() {
        let corse = [(42.57, 8.76), (42.70, 9.45)];
        let premiere = |t: &str, pres: &[(f64, f64)]| {
            let c = chercher_carte(t, pres, 8)[0];
            (c.name, c.country)
        };
        assert_eq!(premiere("cort", &corse), ("Corte", "FR"));
        assert_eq!(premiere("CÔRT", &corse), ("Corte", "FR"));
        assert_ne!(premiere("cort", &[]).0, "Corte");
        assert!(chercher_carte("par", &corse, 8)
            .iter()
            .any(|c| c.name == "Paris" && c.country == "FR"));
        // Le nom entier d'abord, le plus proche des homonymes en tête.
        assert_eq!(premiere("paris", &corse), ("Paris", "FR"));
        assert_eq!(premiere("paris", &[(32.78, -96.80)]), ("Paris", "US"));
        assert_eq!(premiere("lima", &corse), ("Lima", "PE"));
        // L'ordre des lieux de la carte ne compte pas.
        let envers = [corse[1], corse[0]];
        assert!(std::ptr::eq(
            chercher_carte("san", &corse, 8)[3],
            chercher_carte("san", &envers, 8)[3]
        ));
        // Une position absurde ne range rien, et ne fait rien tomber.
        assert_eq!(premiere("paris", &[(f64::NAN, 0.0)]), ("Paris", "FR"));
    }

    /// Les lettres que la décomposition Unicode ne défait pas.
    #[test]
    fn une_lettre_barree_se_tape_sans_barre() {
        for (tape, nom) in [("tromso", "Tromsø"), ("lodz", "Łódź")] {
            assert_eq!(chercher_carte(tape, &[], 1)[0].name, nom);
        }
    }

    /// D8 : `cities1000` ne sert qu'aux noms de la carte. Le point de Saint-Florent,
    /// à 400 m du village, était « Biguglia » (11 km) dans `cities5000` ; il prend
    /// son vrai nom sur la carte, et le titre de chapitre ne bouge pas.
    #[test]
    fn la_carte_a_ses_propres_noms_et_les_chapitres_gardent_les_leurs() {
        let g = gazetteer_carte();
        assert!(g.len() > 160_000, "{} lieux", g.len());
        assert!(g.windows(2).all(|w| w[0].lat <= w[1].lat), "jeu non trié");
        assert!(g.len() > gazetteer().len() * 2);
        let (c, d) = nearest_carte(42.6810, 9.2994).expect("Saint-Florent");
        assert_eq!(c.name, "Saint-Florent", "{c:?}");
        assert!(d < 1.0, "{d} km");
        assert_eq!(nearest(42.6810, 9.2994).unwrap().0.name, "Biguglia");
        // Le rayon est celui des chapitres : au-delà, pas de nom.
        assert!(nearest_carte(20.0, -13.9).is_none());
        // cities1000 est une extraction plus récente : presque tout cities5000 y est
        // (le reste, des lieux que GeoNames a reclassés depuis août).
        let echantillon: Vec<&City> = gazetteer().iter().step_by(11).collect();
        let absents = echantillon
            .iter()
            .filter(|c| {
                !g.iter()
                    .any(|k| k.name == c.name && (k.lat - c.lat).abs() < 1e-3)
            })
            .count();
        assert!(
            absents * 100 < echantillon.len(),
            "{absents} absents de cities1000"
        );
    }

    #[test]
    fn the_gazetteer_loads_whole() {
        let g = gazetteer();
        assert!(g.len() > 60_000, "{} villes", g.len());
        // Sorted by latitude, which is what the band lookup relies on.
        assert!(g.windows(2).all(|w| w[0].lat <= w[1].lat), "jeu non trié");
        assert!(g.iter().all(|c| !c.name.is_empty()));
        assert!(g.iter().all(|c| (-90.0..=90.0).contains(&c.lat)));
        assert!(g.iter().all(|c| (-180.0..=180.0).contains(&c.lon)));
    }

    /// Real coordinates from the Corsican test set land on the right town.
    #[test]
    fn a_known_point_finds_its_town() {
        let (c, d) = nearest(41.5912, 9.2795).expect("Porto-Vecchio trouvée");
        assert_eq!(c.name, "Porto-Vecchio", "{c:?}");
        assert!(d < 1.0, "{d} km");

        let (c, _) = nearest(48.8566, 2.3522).unwrap();
        assert_eq!(c.name, "Paris");
        assert_eq!(c.country, "FR");
    }

    /// The middle of the Mediterranean is not a place. A gazetteer that
    /// always answers would title a chapter after a town nobody visited.
    #[test]
    fn the_open_sea_has_no_name() {
        assert!(nearest(39.0, 6.0).is_none());
        assert!(nearest(-40.0, -140.0).is_none(), "Pacifique sud");
    }

    /// A stay in one place is named; a chapter scattered across a region is
    /// not, because no town holds half its photos.
    #[test]
    fn only_an_agreeing_chapter_gets_a_name() {
        let porto_vecchio = vec![(41.591, 9.279), (41.594, 9.283), (41.588, 9.271)];
        assert_eq!(place_of(&porto_vecchio).unwrap().name, "Porto-Vecchio");

        // One photo in Corsica, one in Paris, one in Marseille: nobody wins.
        let scattered = vec![(41.591, 9.279), (48.8566, 2.3522), (43.2965, 5.3698)];
        assert!(place_of(&scattered).is_none());

        // And a chapter with no coordinates at all stays silent.
        assert!(place_of(&[]).is_none());
    }

    /// A single located photo among many unlocated ones still names the
    /// chapter: the caller only passes the photos that carry coordinates,
    /// and one real coordinate beats none.
    #[test]
    fn one_point_is_enough_to_name_a_place() {
        assert_eq!(place_of(&[(41.591, 9.279)]).unwrap().name, "Porto-Vecchio");
    }

    /// The band lookup reads the same candidates a full sweep would. The
    /// optimisation is exactly the kind that silently drops the right town.
    #[test]
    fn the_band_lookup_agrees_with_the_whole_list() {
        for (lat, lon) in [
            (41.591, 9.279),
            (48.8566, 2.3522),
            (-33.86, 151.2),
            (64.14, -21.94),
        ] {
            let mut brute: Vec<&City> = gazetteer()
                .iter()
                .filter(|c| distance_km(lat, lon, c.lat, c.lon) <= MAX_KM)
                .collect();
            brute.sort_by_key(|c| c.name);
            let band = {
                let margin = MAX_KM / 111.0;
                let g = gazetteer();
                let lo = g.partition_point(|c| c.lat < lat - margin);
                let hi = g.partition_point(|c| c.lat < lat + margin);
                let mut v: Vec<&City> = g[lo..hi]
                    .iter()
                    .filter(|c| distance_km(lat, lon, c.lat, c.lon) <= MAX_KM)
                    .collect();
                v.sort_by_key(|c| c.name);
                v
            };
            assert_eq!(
                band.iter().map(|c| c.name).collect::<Vec<_>>(),
                brute.iter().map(|c| c.name).collect::<Vec<_>>(),
                "{lat},{lon}"
            );
        }
    }

    /// A city beats its own districts, which the gazetteer lists as towns.
    /// Both points below are nearer to an arrondissement's centre than to
    /// the one GeoNames calls Paris.
    #[test]
    fn a_city_wins_over_its_own_districts() {
        for (lat, lon) in [(48.8566, 2.3522), (48.8637, 2.2769), (48.8331, 2.3264)] {
            let (c, _) = nearest(lat, lon).unwrap();
            assert_eq!(c.name, "Paris", "{lat},{lon} → {c:?}");
        }
    }

    /// But a suburb is not the city: eleven kilometres out, the town whose
    /// name people actually use wins, and forty kilometres out Paris claims
    /// nothing at all.
    #[test]
    fn a_suburb_keeps_its_own_name() {
        assert_eq!(nearest(48.8924, 2.2069).unwrap().0.name, "Nanterre");
        assert_eq!(nearest(48.9474, 2.2482).unwrap().0.name, "Argenteuil");
        assert!(nearest(48.35, 1.6).is_none_or(|(c, _)| c.name != "Paris"));
    }
}
