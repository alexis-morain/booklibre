//! Les épingles : formes, regroupement selon l'échelle, noms (C-s2).

use super::super::itineraire::Lieu;
use super::super::{dessiner, Itineraire};
use super::*;
use chrono::{DateTime, Utc};

fn t0() -> DateTime<Utc> {
    DateTime::parse_from_rfc3339("2024-05-01T12:00:00Z")
        .unwrap()
        .with_timezone(&Utc)
}

fn it(l: &[(&str, f64, f64, usize)]) -> Itineraire {
    Itineraire {
        lieux: l
            .iter()
            .enumerate()
            .map(|(i, &(nom, lat, lon, photos))| Lieu {
                id: nom.into(),
                nom: nom.into(),
                lat,
                lon,
                photos,
                debut: t0() + chrono::Duration::days(i as i64),
                fin: None,
            })
            .collect(),
        ..Default::default()
    }
}

/// Une largeur de police fictive : un demi-corps par lettre.
fn mesure(s: &str, pt: f64) -> f64 {
    s.chars().count() as f64 * pt * 0.5 * 25.4 / 72.0
}

fn pose(i: &Itineraire, page_mm: f64, r: &Reglages) -> Dessin {
    dessiner(i, 0..i.lieux.len())
        .unwrap()
        .avec_epingles(i, page_mm, r, &mesure)
}

/// Le Japon : Tokyo et ses quartiers à quelques kilomètres l'un de l'autre,
/// puis Kyoto et Osaka.
fn japon() -> Itineraire {
    it(&[
        ("Shinjuku", 35.690, 139.700, 12),
        ("Tokyo", 35.680, 139.760, 40),
        ("Asakusa", 35.711, 139.797, 9),
        ("Kyoto", 35.011, 135.768, 30),
        ("Osaka", 34.694, 135.502, 20),
    ])
}

fn tout(c: &Calque) -> impl Iterator<Item = &Segment> {
    c.chemins.iter().flat_map(|c| c.segments.iter())
}

#[test]
fn la_goutte_a_sa_pointe_sur_le_point_et_le_disque_son_centre() {
    let g = chemin(Forme::Goutte, 50.0, 40.0, 3.0);
    assert_eq!(g.segments[0], Segment::Vers { x: 50.0, y: 40.0 });
    assert_eq!(g.segments.last(), Some(&Segment::Ferme));
    // La tête monte à trois rayons de la pointe, pas plus.
    let hauts: Vec<f64> = g
        .segments
        .iter()
        .filter_map(|s| match s {
            Segment::Courbe { y, .. } | Segment::Ligne { y, .. } => Some(*y),
            _ => None,
        })
        .collect();
    let haut = hauts.iter().cloned().fold(f64::MAX, f64::min);
    assert!((31.0..32.0).contains(&haut), "{haut}"); // le sommet est entre deux nœuds
    let d = chemin(Forme::Disque, 50.0, 40.0, 3.0);
    assert_eq!(d.segments[0], Segment::Vers { x: 53.0, y: 40.0 });
    let extr: Vec<(f64, f64)> = d
        .segments
        .iter()
        .filter_map(|s| match s {
            Segment::Courbe { x, y, .. } => Some((*x, *y)),
            _ => None,
        })
        .collect();
    assert_eq!(extr.len(), 4);
    assert!(extr
        .iter()
        .all(|(x, y)| ((x - 50.0).hypot(y - 40.0) - 3.0).abs() < 0.01));
}

#[test]
fn chaque_lieu_loin_des_autres_a_son_epingle() {
    let i = it(&[
        ("Paris", 48.857, 2.352, 5),
        ("Lyon", 45.764, 4.836, 5),
        ("Marseille", 43.296, 5.370, 5),
        ("Bordeaux", 44.838, -0.579, 5),
    ]);
    let d = pose(&i, 180.0, &Reglages::default());
    assert_eq!(d.epingles.len(), 4);
    assert!(d.epingles.iter().all(|e| e.lieux == 1));
    assert_eq!(d.calque(Role::Epingles).unwrap().chemins.len(), 4);
    // Les noms sont là, un par épingle, sans rien de tu.
    assert_eq!(d.textes.len(), 4);
    assert_eq!(d.noms_tus, 0);
    assert!(d.textes.iter().all(|t| t.role == RoleTexte::Nom));
}

#[test]
fn les_epingles_qui_se_touchent_se_fondent_au_medoide_sous_le_nom_le_plus_photographie() {
    // Sur une page de 180 mm, l'agglomération de Tokyo (14 km) tient sous un
    // diamètre plus une marge : trois lieux, une épingle ; Kyoto et Osaka
    // restent seuls.
    let i = japon();
    let sans = dessiner(&i, 0..5).unwrap();
    let d = pose(&i, 180.0, &Reglages::default());
    assert_eq!(d.epingles.len(), 3, "{:?}", d.epingles);
    let tokyo = &d.epingles[0];
    assert_eq!(
        (tokyo.lieux, tokyo.photos, tokyo.nom.as_str()),
        (3, 61, "Tokyo")
    );
    // Le médoïde : la position d'un des trois repères, pas une moyenne.
    assert!(sans.reperes[..3]
        .iter()
        .any(|r| (r.x - tokyo.x).abs() < 0.002 && (r.y - tokyo.y).abs() < 0.002));
    assert!(
        d.textes.iter().any(|t| t.texte == "Tokyo · 3"),
        "{:?}",
        d.textes
    );
}

#[test]
fn zoomer_ou_rapetisser_les_epingles_les_separe() {
    let i = japon();
    // La carte plus grande sur la page : les mêmes lieux s'écartent.
    let grande = pose(&i, 2000.0, &Reglages::default());
    assert_eq!(grande.epingles.len(), 5);
    // Des épingles plus petites aussi.
    let petites = pose(
        &i,
        180.0,
        &Reglages {
            diametre_mm: 1.0,
            marge_mm: 0.2,
            ..Reglages::default()
        },
    );
    assert!(petites.epingles.len() > 3);
    // Et à l'inverse, de grosses épingles fondent davantage.
    let grosses = pose(
        &i,
        180.0,
        &Reglages {
            diametre_mm: 40.0,
            ..Reglages::default()
        },
    );
    assert!(grosses.epingles.len() < 3, "{}", grosses.epingles.len());
}

#[test]
fn le_regroupement_est_deterministe() {
    let i = japon();
    let a = pose(&i, 180.0, &Reglages::default());
    let b = pose(&i, 180.0, &Reglages::default());
    assert_eq!(a.empreinte(), b.empreinte());
    assert_eq!(
        serde_json::to_string(&a).unwrap(),
        serde_json::to_string(&b).unwrap()
    );
}

#[test]
fn le_disque_numerote_porte_l_ordre_et_un_groupe_son_nombre() {
    let r = Reglages {
        forme: Forme::DisqueNumerote,
        ..Reglages::default()
    };
    let d = pose(&japon(), 180.0, &r);
    let num: Vec<&str> = d
        .textes
        .iter()
        .filter(|t| t.role == RoleTexte::Numero)
        .map(|t| t.texte.as_str())
        .collect();
    // Tokyo (trois lieux fondus) montre 3, puis Kyoto est le quatrième lieu
    // du voyage et Osaka le cinquième.
    assert_eq!(num, ["3", "4", "5"]);
    // Le nom d'un groupe n'a pas son nombre : il est dans le disque.
    assert!(d.textes.iter().any(|t| t.texte == "Tokyo"));
    assert!(!d.textes.iter().any(|t| t.texte.contains('·')));
    assert!(d.textes.iter().all(|t| t.encre.starts_with('#')));
}

#[test]
fn les_noms_ne_se_chevauchent_ni_ne_couvrent_une_epingle_ni_ne_sortent() {
    let r = Reglages::default();
    let i = it(&[
        ("Lisbonne", 38.72, -9.14, 30),
        ("Sintra", 38.80, -9.38, 20),
        ("Cascais", 38.70, -9.42, 10),
        ("Setúbal", 38.52, -8.89, 12),
        ("Évora", 38.57, -7.91, 8),
        ("Porto", 41.15, -8.61, 25),
    ]);
    let d = pose(&i, 180.0, &r);
    let [_, _, w, h] = d.viewbox;
    let k = 180.0 / w;
    let cap = r.nom_pt * 25.4 / 72.0 * 0.75 / k;
    let rect = |t: &Texte| {
        let l = mesure(&t.texte, r.nom_pt) / k;
        (t.x, t.y - cap, t.x + l, t.y)
    };
    let noms: Vec<_> = d
        .textes
        .iter()
        .filter(|t| t.role == RoleTexte::Nom)
        .collect();
    assert!(!noms.is_empty());
    for (a, ta) in noms.iter().enumerate() {
        let ra = rect(ta);
        assert!(
            ra.0 >= -1e-6 && ra.1 >= -1e-6 && ra.2 <= w + 1e-6 && ra.3 <= h + 1e-6,
            "{ta:?} sort"
        );
        for tb in &noms[a + 1..] {
            assert!(!se_touchent(ra, rect(tb)), "{ta:?} et {tb:?} se couvrent");
        }
        for e in &d.epingles {
            let b = boite(r.forme, e.x, e.y, r.diametre_mm / 2.0 / k);
            assert!(!se_touchent(ra, b), "{ta:?} couvre l'épingle {}", e.nom);
        }
    }
}

#[test]
fn un_nom_sans_place_est_tu_et_compte() {
    // Une carte de 12 mm de large pour des noms de 9 pt : rien ne tient.
    let i = it(&[
        ("Lisbonne", 38.72, -9.14, 30),
        ("Évora", 38.57, -7.91, 8),
        ("Porto", 41.15, -8.61, 25),
    ]);
    let r = Reglages {
        diametre_mm: 1.0,
        marge_mm: 0.1,
        ..Reglages::default()
    };
    let d = pose(&i, 12.0, &r);
    assert!(d.noms_tus > 0, "{:?}", d.textes);
    assert_eq!(d.textes.len() + d.noms_tus, 3);
    // Sans noms demandés, rien n'est tu : on n'a rien voulu.
    let sans = pose(&i, 12.0, &Reglages { noms: false, ..r });
    assert_eq!((sans.textes.len(), sans.noms_tus), (0, 0));
}

#[test]
fn un_lieu_sans_nom_a_son_epingle_et_pas_d_etiquette() {
    let i = it(&[("", 38.72, -9.14, 3), ("Porto", 41.15, -8.61, 25)]);
    let d = pose(&i, 180.0, &Reglages::default());
    assert_eq!(d.epingles.len(), 2);
    assert_eq!((d.textes.len(), d.noms_tus), (1, 0));
}

#[test]
fn le_dessin_d_une_carte_de_voyage_n_a_ni_epingles_ni_textes() {
    let d = dessiner(&japon(), 0..5).unwrap();
    let json = serde_json::to_value(&d).unwrap();
    assert!(json.get("epingles").is_none() && json.get("textes").is_none());
    assert!(json.get("noms_tus").is_none());
    let avec = pose(&japon(), 180.0, &Reglages::default());
    assert_ne!(d.empreinte(), avec.empreinte());
    assert!(tout(avec.calque(Role::Epingles).unwrap()).count() > 10);
}
