//! L'itinéraire tiré des photos (C-s1) : des points synthétiques, aux
//! coordonnées de villes publiques, et les fiches du jeu de référence.

use super::*;
use chrono::NaiveDate;

fn ph(jour: u32, heure: u32, lat: f64, lon: f64) -> PhotoSituee {
    PhotoSituee {
        prise: NaiveDate::from_ymd_opt(2024, 5, jour)
            .unwrap()
            .and_hms_opt(heure, 0, 0)
            .unwrap(),
        lat,
        lon,
    }
}

const PARIS: (f64, f64) = (48.857, 2.352);
const TOKYO: (f64, f64) = (35.689, 139.692);
const KYOTO: (f64, f64) = (35.021, 135.754);
const NARA: (f64, f64) = (34.685, 135.805);
const OSAKA: (f64, f64) = (34.694, 135.502);

fn at(jour: u32, heure: u32, p: (f64, f64)) -> PhotoSituee {
    ph(jour, heure, p.0, p.1)
}

fn noms(it: &Itineraire) -> Vec<&str> {
    it.lieux.iter().map(|l| l.nom.as_str()).collect()
}

#[test]
fn sans_photo_ou_avec_un_seul_lieu_il_n_y_a_pas_d_itineraire() {
    assert_eq!(
        Itineraire::depuis_photos(&[]).unwrap_err(),
        Raison::AucunePhotoGeolocalisee
    );
    let une_ville = [at(1, 9, TOKYO), at(2, 9, (35.70, 139.70)), at(3, 9, TOKYO)];
    assert_eq!(
        Itineraire::depuis_photos(&une_ville).unwrap_err(),
        Raison::UnSeulLieu
    );
}

#[test]
fn une_photo_sans_exif_ne_place_rien() {
    let mut m = crate::meta::read(std::path::Path::new("/nulle/part.jpg"));
    m.gps = Some((1.0, 2.0));
    assert_eq!(PhotoSituee::de(&m), None, "date de fichier : pas fiable");
    m.taken_reliable = true;
    assert!(PhotoSituee::de(&m).is_some());
    m.gps = None;
    assert_eq!(PhotoSituee::de(&m), None);
}

#[test]
fn l_ordre_du_dossier_ne_compte_pas() {
    let a = [at(1, 9, TOKYO), at(3, 9, KYOTO), at(2, 9, NARA)];
    let b = [at(3, 9, KYOTO), at(2, 9, NARA), at(1, 9, TOKYO)];
    let (a, b) = (
        Itineraire::depuis_photos(&a).unwrap(),
        Itineraire::depuis_photos(&b).unwrap(),
    );
    assert_eq!(a.lieux, b.lieux);
    assert_eq!(noms(&a), ["Tokyo", "Nara-shi", "Kyoto"]);
}

/// D7 : un seul lieu par ville, quel que soit le nombre de passages. Il garde le
/// médoïde de **toutes** ses photos et le rang de sa première visite.
#[test]
fn une_ville_revisitee_n_est_qu_un_lieu_au_rang_de_sa_premiere_visite() {
    let p = [
        at(1, 9, KYOTO),
        at(1, 15, (35.03, 135.76)),
        at(2, 9, NARA),
        at(3, 9, KYOTO),
        at(3, 12, (35.0, 135.75)),
        at(3, 13, (35.0, 135.75)),
    ];
    let it = Itineraire::depuis_photos(&p).unwrap();
    assert_eq!(noms(&it), ["Kyoto", "Nara-shi"]);
    assert_eq!(it.lieux[0].photos, 5);
    assert_eq!(it.lieux[1].photos, 1);
    // Le médoïde des cinq : la position réelle d'une des photos, la plus
    // centrale (KYOTO, vue deux fois, entre (35.03, 135.76) et (35.0, 135.75)).
    assert_eq!((it.lieux[0].lat, it.lieux[0].lon), KYOTO);
    // De la première à la dernière photo de la ville.
    assert_eq!(it.lieux[0].debut, p[0].prise.and_utc());
    assert_eq!(it.lieux[0].fin, Some(p[5].prise.and_utc()));
}

/// Le cadrage se calcule sur la suite chronologique, **avant** la fusion : le
/// retour à la maison, une ville revisitée au bout du voyage, n'est pas fondu
/// dans le séjour qu'il a déjà quitté.
#[test]
fn le_cadrage_se_fait_avant_la_fusion_par_ville() {
    let p = [
        at(1, 8, PARIS),
        at(1, 22, TOKYO),
        at(4, 9, KYOTO),
        at(6, 9, OSAKA),
        at(8, 9, TOKYO),
        at(9, 8, PARIS),
    ];
    let it = Itineraire::depuis_photos(&p).unwrap();
    assert_eq!(noms(&it), ["Tokyo", "Kyoto", "Osaka"]);
    assert_eq!(it.ecartes, 2, "deux lieux chronologiques écartés");
    // Tokyo, au rang 0, a ses deux passages (le 1er et le 8).
    assert_eq!(it.lieux[0].photos, 2);
}

/// Hors rayon de toute ville, des lieux sans nom se regroupent par proximité :
/// un lieu par grappe à moins de `GRAPPE_KM`, ancrée sur sa première position.
#[test]
fn les_lieux_sans_nom_se_regroupent_par_proximite() {
    let sahara = |lat: f64| (lat, -10.0);
    let p = [
        at(1, 9, KYOTO),
        at(2, 9, sahara(23.00)),
        at(3, 9, KYOTO),
        at(4, 9, sahara(23.03)), // 3 km : le même lieu
        at(5, 9, KYOTO),
        at(6, 9, sahara(23.30)), // 33 km : un autre
    ];
    let it = Itineraire::depuis_photos(&p).unwrap();
    assert_eq!(noms(&it), ["Kyoto", "", ""]);
    assert_eq!(it.lieux[1].photos, 2);
    assert_eq!(it.lieux[2].photos, 1);
    // Un lieu sans nom reste une vraie photo, au médoïde.
    assert_eq!((it.lieux[1].lat, it.lieux[1].lon), sahara(23.00));
}

/// D8 : les noms viennent de `cities1000`. Saint-Florent (1 600 habitants) n'est
/// pas dans `cities5000` : il s'appelait « Biguglia », à onze kilomètres.
#[test]
fn les_noms_de_la_carte_viennent_de_cities1000() {
    let p = [at(1, 9, SAINT_FLORENT), at(2, 9, CALVI), at(3, 9, BASTIA)];
    let it = Itineraire::depuis_photos(&p).unwrap();
    assert_eq!(noms(&it), ["Saint-Florent", "Calvi", "Bastia"]);
}

/// D6 : une carte des photos n'a aucun trait par défaut ; « relier » les
/// relie dans l'ordre de première visite, sans compter les retours.
#[test]
fn le_trace_est_une_option_et_relie_dans_l_ordre_de_premiere_visite() {
    use crate::carte::{dessiner, trace, Role};
    let p = [
        at(1, 9, TOKYO),
        at(3, 9, KYOTO),
        at(4, 9, NARA),
        at(5, 9, KYOTO),
        at(6, 9, TOKYO),
        at(7, 9, NARA),
    ];
    let it = Itineraire::depuis_photos(&p).unwrap();
    assert!(!it.relie, "pas de trait par défaut");
    assert_eq!(noms(&it), ["Tokyo", "Kyoto", "Nara-shi"]);
    let sans = dessiner(&it, 0..3).unwrap();
    assert!(sans.calque(Role::Trace).is_none() && sans.calque(Role::Vol).is_none());
    let relie = it.clone().relier(true);
    // Deux jambes, Tokyo-Kyoto et Kyoto-Nara : pas de gerbe, pas de retour.
    assert_eq!(trace::pieces(&relie, &(0..3)).len(), 2);
    let d = dessiner(&relie, 0..3).unwrap();
    assert!(d.calque(Role::Trace).is_some() || d.calque(Role::Vol).is_some());
    assert_ne!(sans.empreinte(), d.empreinte());
}

#[test]
fn l_epingle_est_le_medoide_une_vraie_photo() {
    // Trois photos de Tokyo : la plus centrale est celle du milieu, et l'on
    // rend sa position exacte, pas une moyenne.
    let p = [
        ph(1, 9, 35.60, 139.60),
        ph(1, 10, 35.70, 139.70),
        ph(1, 11, 35.80, 139.80),
        at(2, 9, KYOTO),
    ];
    let it = Itineraire::depuis_photos(&p).unwrap();
    assert_eq!((it.lieux[0].lat, it.lieux[0].lon), (35.70, 139.70));
    // Un groupe de deux : à égalité, la plus ancienne.
    let q = [
        ph(1, 9, 35.60, 139.60),
        ph(1, 10, 35.70, 139.70),
        at(2, 9, KYOTO),
    ];
    let it = Itineraire::depuis_photos(&q).unwrap();
    assert_eq!((it.lieux[0].lat, it.lieux[0].lon), (35.60, 139.60));
}

#[test]
fn l_aller_et_le_retour_sont_ecartes() {
    let p = [
        at(1, 8, PARIS),
        at(1, 22, TOKYO),
        at(4, 9, KYOTO),
        at(6, 9, OSAKA),
        at(8, 9, OSAKA),
        at(9, 8, PARIS),
    ];
    let it = Itineraire::depuis_photos(&p).unwrap();
    // Paris, à l'aller et au retour, est écarté : le séjour est Tokyo, Kyoto, Osaka.
    assert_eq!(noms(&it), ["Tokyo", "Kyoto", "Osaka"]);
    assert_eq!(it.ecartes, 2);
}

#[test]
fn le_cadrage_ne_garde_que_les_sauts_de_plus_de_250_kmh_et_de_moins_de_48_h() {
    // Paris puis Tokyo en vol : écarté. Mais Paris pendant dix jours avant le
    // vol est un séjour, pas un aller.
    let long = [
        at(1, 8, PARIS),
        at(11, 8, PARIS),
        at(11, 22, TOKYO),
        at(13, 9, KYOTO),
    ];
    let it = Itineraire::depuis_photos(&long).unwrap();
    assert_eq!(noms(&it), ["Paris", "Tokyo", "Kyoto"]);
    assert_eq!(it.ecartes, 0);
    // Le même trajet en train (Kyoto-Tokyo en six heures, 80 km/h) : rien à écarter.
    let train = [at(1, 8, KYOTO), at(1, 15, TOKYO), at(3, 9, KYOTO)];
    let it = Itineraire::depuis_photos(&train).unwrap();
    assert_eq!((noms(&it).len(), it.ecartes), (2, 0));
}

#[test]
fn un_cadrage_qui_ne_laisse_pas_deux_lieux_n_est_pas_applique() {
    // Paris, puis Tokyo en avion, puis Kyoto : l'aller écarté laisse deux
    // lieux, on l'applique ; mais Paris, Tokyo seuls en laisseraient un.
    let deux = [at(1, 8, PARIS), at(1, 22, TOKYO)];
    let it = Itineraire::depuis_photos(&deux).unwrap();
    assert_eq!(noms(&it), ["Paris", "Tokyo"]);
    assert_eq!(it.ecartes, 0);
}

#[test]
fn l_antimeridien_se_dessine() {
    // Nadi (177° E), Apia (172° O), Auckland : le voyage passe la ligne.
    let p = [
        ph(1, 9, -17.80, 177.42),
        ph(3, 9, -13.83, -171.77),
        ph(5, 9, -36.85, 174.76),
    ];
    let it = Itineraire::depuis_photos(&p).unwrap();
    assert_eq!(noms(&it), ["Nadi", "Apia", "Auckland"]);
    let d = crate::carte::dessiner(&it, 0..3).unwrap();
    assert_eq!(d.reperes.len(), 3);
    let [_, _, w, h] = d.viewbox;
    assert!(d
        .reperes
        .iter()
        .all(|r| (0.0..=w).contains(&r.x) && (0.0..=h).contains(&r.y)));
    // Un groupe à cheval sur la ligne : le médoïde est une photo réelle.
    let q = [
        ph(1, 9, -16.80, 179.95),
        ph(1, 10, -16.80, -179.98),
        ph(1, 11, -16.81, -179.99),
        ph(2, 9, -36.85, 174.76),
    ];
    let it = Itineraire::depuis_photos(&q).unwrap();
    assert_eq!((it.lieux[0].lat, it.lieux[0].lon), (-16.81, -179.99));
    assert_eq!(it.lieux[0].nom, "", "en mer, aucune ville ne nomme le lieu");
}

#[test]
fn un_voyage_converti_garde_tout() {
    use crate::voyage::{Etape, Lieu as LieuV, Provenance, VERSION};
    let t = chrono::DateTime::parse_from_rfc3339("2024-05-01T12:00:00Z")
        .unwrap()
        .with_timezone(&Utc);
    let v = Voyage {
        version: VERSION,
        titre: "t".into(),
        resume: None,
        debut: None,
        fin: None,
        fuseau: None,
        distance_km: None,
        pays: vec![],
        etapes: vec![Etape {
            nom: "Paris".into(),
            recit: None,
            debut: t,
            fin: None,
            fuseau: "UTC".into(),
            lieu: LieuV {
                lat: 48.8,
                lon: 2.3,
                localite: None,
                pays: None,
                code_pays: None,
            },
            meteo: None,
            photos: vec![],
        }],
        segments: vec![],
        trace: vec![],
        videos_ignorees: 0,
        couverture: None,
        provenance: Provenance {
            source: "t".into(),
            reference: None,
            format: None,
        },
    };
    let it = Itineraire::depuis_voyage(&v);
    assert_eq!(it.lieux.len(), 1);
    assert_eq!((it.lieux[0].nom.as_str(), it.lieux[0].lat), ("Paris", 48.8));
    assert!(it.relie, "une carte de voyage garde son trait");
}

/// Les fiches de référence portent du GPS (arrondi) : la Corse, la
/// Mauritanie, un dossier tiré au hasard. Chacune donne un itinéraire, ou une
/// raison.
fn fiche(nom: &str) -> Vec<PhotoSituee> {
    let f = format!("{}/fiches/{nom}.json", env!("CARGO_MANIFEST_DIR"));
    let v: serde_json::Value = serde_json::from_slice(&std::fs::read(f).unwrap()).unwrap();
    v["photos"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|p| {
            let m = &p["meta"];
            let g = m["gps"].as_array()?;
            Some(PhotoSituee {
                prise: m["taken"].as_str()?.parse().ok()?,
                lat: g[0].as_f64()?,
                lon: g[1].as_f64()?,
            })
        })
        .collect()
}

#[test]
fn la_corse_de_reference_donne_un_itineraire() {
    let p = fiche("corse-2013");
    assert!(p.len() > 100, "{} photos géolocalisées", p.len());
    let it = Itineraire::depuis_photos(&p).unwrap();
    eprintln!("corse : {:?}", noms(&it));
    assert!(it.lieux.len() >= 2);
    // Les photos de Corse, et les quelques-unes de Paris que le jeu porte.
    // D8 : Saint-Florent a son nom, et chaque ville n'est qu'un lieu.
    assert!(noms(&it).contains(&"Calvi") && noms(&it).contains(&"Saint-Florent"));
    assert!(!noms(&it).contains(&"Biguglia"), "{:?}", noms(&it));
    let mut vus = noms(&it);
    vus.sort();
    vus.dedup();
    assert_eq!(
        vus.len(),
        it.lieux.len(),
        "un lieu par ville : {:?}",
        noms(&it)
    );
    assert!(crate::carte::dessiner(&it, 0..it.lieux.len()).is_ok());
    // Le même jeu, deux fois : le même itinéraire.
    assert_eq!(it.lieux, Itineraire::depuis_photos(&p).unwrap().lieux);
}

#[test]
fn les_autres_fiches_disent_oui_ou_pourquoi_non() {
    for n in ["mauritanie-2019", "random-2024"] {
        match Itineraire::depuis_photos(&fiche(n)) {
            Ok(it) => assert!(
                crate::carte::dessiner(&it, 0..it.lieux.len()).is_ok(),
                "{n}"
            ),
            Err(r) => eprintln!("{n} : {r}"),
        }
    }
}

const CDG: (f64, f64) = (49.0038, 2.5261);
const ATAR: (f64, f64) = (20.4012, -12.8096);
const CHINGUETTI: (f64, f64) = (20.4600, -12.3700);
const CALVI: (f64, f64) = (42.5623, 8.7419);
const BASTIA: (f64, f64) = (42.70, 9.45);
const SAINT_FLORENT: (f64, f64) = (42.6810, 9.2994);

/// Le jeu Mauritanie réel : les photos de l'aéroport (Goussainville) et une
/// photo d'Atar se mêlent dans la nuit du départ (horloges de deux
/// appareils), et le séjour ne commence que le lendemain matin. Le premier
/// saut rapide n'est pas le dernier : l'aller entier doit partir.
#[test]
fn un_aller_entremele_de_photos_du_sejour_est_ecarte_en_entier() {
    let p = [
        at(24, 18, CDG),
        at(24, 19, CDG),
        at(24, 21, ATAR), // l'appareil qui avait déjà l'heure du sable
        at(24, 22, CDG),
        at(25, 7, ATAR),
        at(25, 17, ATAR),
        at(27, 10, CHINGUETTI),
        at(28, 10, ATAR),
    ];
    let it = Itineraire::depuis_photos(&p).unwrap();
    assert!(!noms(&it).contains(&"Goussainville"), "{:?}", noms(&it));
    assert_eq!(it.lieux[0].debut.date_naive().to_string(), "2024-05-25");
    assert_eq!(it.ecartes, 3);
}

/// La Corse : Paris se glisse deux fois entre des photos de Calvi, le
/// premier jour. Aucun voyage ne va de Calvi à Paris en quatorze minutes.
#[test]
fn paris_entre_deux_photos_de_calvi_le_premier_jour_est_ecarte() {
    let p = [
        at(27, 15, CALVI),
        ph(27, 16, 48.8525, 2.3603),
        at(27, 17, CALVI),
        ph(27, 18, 48.8525, 2.3603),
        at(27, 19, CALVI),
        at(29, 13, BASTIA),
        at(30, 10, CALVI),
    ];
    let it = Itineraire::depuis_photos(&p).unwrap();
    assert!(!noms(&it).contains(&"Paris"), "{:?}", noms(&it));
    assert_eq!(noms(&it), ["Calvi", "Bastia"]);
}

/// Le retour, symétrique : la maison revient entre deux photos de la fin.
#[test]
fn le_retour_entremele_est_ecarte_en_entier() {
    let p = [
        at(1, 9, ATAR),
        at(3, 9, CHINGUETTI),
        at(8, 18, ATAR),
        at(9, 0, CDG),
        at(9, 1, ATAR),
        at(9, 2, CDG),
    ];
    let it = Itineraire::depuis_photos(&p).unwrap();
    assert!(!noms(&it).contains(&"Goussainville"), "{:?}", noms(&it));
}

/// Un hameau à cent kilomètres, dix minutes plus tard (600 km/h : l'horloge
/// d'un autre appareil), n'est pas un vol : le saut a un plancher. Sans lui,
/// l'aller consommait des jours de séjour.
#[test]
fn des_lieux_voisins_et_rapproches_dans_le_temps_ne_sont_pas_un_saut() {
    let minute = |h: u32, m: u32, p: (f64, f64)| PhotoSituee {
        prise: NaiveDate::from_ymd_opt(2024, 5, 25)
            .unwrap()
            .and_hms_opt(h, m, 0)
            .unwrap(),
        lat: p.0,
        lon: p.1,
    };
    let p = [
        at(24, 22, CDG),
        at(25, 6, ATAR),
        minute(7, 0, ATAR),
        minute(7, 10, (21.3, -12.8)), // 100 km, dix minutes
        minute(7, 20, ATAR),
        minute(7, 30, (21.3, -12.8)),
        at(26, 9, CHINGUETTI),
        at(27, 9, ATAR),
    ];
    let it = Itineraire::depuis_photos(&p).unwrap();
    assert_eq!(it.ecartes, 1, "seule la maison part : {:?}", noms(&it));
    // Atar, son voisin à cent kilomètres et Chinguetti : un lieu par ville.
    assert_eq!(it.lieux.len(), 3, "{:?}", noms(&it));
}

/// Les « crans en escalier » de la carte Mauritanie : des allers-retours de
/// cent kilomètres à dix minutes d'écart (des positions périmées) étaient pris
/// pour des vols et dessinés en pointillé **par-dessus** le trait plein de la
/// même jambe, deux tracés de même encre qui ne se recouvrent pas exactement.
/// Un trajet de moins de [`SAUT_MIN_KM`] n'est jamais un vol.
#[test]
fn un_hameau_a_cent_km_a_dix_minutes_n_est_pas_dessine_comme_un_vol() {
    use crate::carte::{dessiner, Role};
    let minute = |h: u32, m: u32, p: (f64, f64)| PhotoSituee {
        prise: NaiveDate::from_ymd_opt(2024, 5, 25)
            .unwrap()
            .and_hms_opt(h, m, 0)
            .unwrap(),
        lat: p.0,
        lon: p.1,
    };
    let p = [
        minute(7, 0, ATAR),
        minute(7, 10, (21.3, -12.8)),
        minute(7, 20, ATAR),
        minute(7, 30, (21.3, -12.8)),
    ];
    let it = Itineraire::depuis_photos(&p).unwrap().relier(true);
    assert_eq!(it.lieux.len(), 2);
    let d = dessiner(&it, 0..2).unwrap();
    assert!(d.calque(Role::Vol).is_none(), "pointillé sur du plein");
    assert!(d.calque(Role::Trace).is_some());
    // Un vrai vol, lui, reste un vol.
    let vol = [
        at(20, 9, ATAR),
        at(24, 15, CHINGUETTI),
        at(25, 3, CDG),
        at(30, 9, ATAR),
    ];
    let it = Itineraire::depuis_photos(&vol).unwrap().relier(true);
    assert_eq!(it.lieux.len(), 3, "{:?}", noms(&it));
    assert!(dessiner(&it, 0..3).unwrap().calque(Role::Vol).is_some());
}
