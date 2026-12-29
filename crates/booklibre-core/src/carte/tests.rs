//! La carte d'un voyage synthétique (P-s4). Aucune donnée d'un tiers : des
//! étapes inventées, aux coordonnées de villes publiques.

use super::*;
use crate::voyage::{Etape, Lieu, PointDeTrace, Provenance, Segment as Trajet, Voyage, VERSION};
use chrono::{DateTime, Utc};

/// Les empreintes d'or sont celles du voyage : l'itinéraire n'est que sa
/// conversion.
fn dessiner(v: &Voyage, plage: Range<usize>) -> Result<Dessin, Erreur> {
    super::dessiner(&Itineraire::depuis_voyage(v), plage)
}

fn instant(s: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(s).unwrap().with_timezone(&Utc)
}

/// Une étape par jour à partir du 1er mai 2024, à midi UTC.
fn etape(rang: usize, nom: &str, lat: f64, lon: f64) -> Etape {
    Etape {
        nom: nom.into(),
        recit: None,
        debut: instant(&format!("2024-05-{:02}T12:00:00Z", rang + 1)),
        fin: None,
        fuseau: "UTC".into(),
        lieu: Lieu {
            lat,
            lon,
            localite: None,
            pays: None,
            code_pays: None,
        },
        meteo: None,
        photos: vec![],
    }
}

fn voyage(
    etapes: Vec<(&str, f64, f64)>,
    segments: Vec<Trajet>,
    trace: Vec<PointDeTrace>,
) -> Voyage {
    Voyage {
        version: VERSION,
        titre: "Test".into(),
        resume: None,
        debut: None,
        fin: None,
        fuseau: None,
        distance_km: None,
        pays: vec![],
        etapes: etapes
            .into_iter()
            .enumerate()
            .map(|(i, (n, la, lo))| etape(i, n, la, lo))
            .collect(),
        segments,
        trace,
        videos_ignorees: 0,
        couverture: None,
        provenance: Provenance {
            source: "test".into(),
            reference: None,
            format: None,
        },
    }
}

fn vol(de: usize, a: usize) -> Trajet {
    Trajet {
        mode: Some("flight".into()),
        de: Some(de),
        a: Some(a),
        polyligne: vec![],
    }
}

/// USA, Fidji, Nouvelle-Zélande : le voyage passe l'antiméridien.
fn pacifique() -> Voyage {
    voyage(
        vec![
            ("Los Angeles", 34.05, -118.24),
            ("Nadi", -17.80, 177.42),
            ("Auckland", -36.85, 174.76),
        ],
        vec![vol(0, 1), vol(1, 2)],
        vec![],
    )
}

/// Quatre villes de France, d'un jour à l'autre, sans trajet : la suite des étapes.
fn france() -> Voyage {
    voyage(
        vec![
            ("Paris", 48.857, 2.352),
            ("Lyon", 45.764, 4.836),
            ("Marseille", 43.296, 5.370),
            ("Bordeaux", 44.838, -0.579),
        ],
        vec![],
        vec![],
    )
}

/// Trois points de Lisbonne, à quelques kilomètres l'un de l'autre.
fn lisbonne() -> Voyage {
    voyage(
        vec![
            ("Belém", 38.697, -9.206),
            ("Alfama", 38.711, -9.130),
            ("Parc des Nations", 38.768, -9.094),
        ],
        vec![],
        vec![],
    )
}

/// Le tour du monde : la couture passe par la Russie, sur la route Paris-Tokyo.
fn tour_du_monde() -> Voyage {
    voyage(
        vec![
            ("Paris", 48.857, 2.352),
            ("Tokyo", 35.68, 139.69),
            ("Nadi", -17.80, 177.42),
            ("Los Angeles", 34.05, -118.24),
            ("New York", 40.71, -74.0),
        ],
        vec![],
        vec![],
    )
}

/// Plus d'un tour du monde : le tracé, déroulé, couvre toutes les longitudes,
/// la couture le traverse forcément. (Un tour qui s'arrête au point de
/// départ laisse un vide, et la couture s'y pose sans rien couper.)
fn tour_du_monde_boucle() -> Voyage {
    voyage(
        vec![
            ("Paris", 48.857, 2.352),
            ("Tokyo", 35.68, 139.69),
            ("Nadi", -17.80, 177.42),
            ("Los Angeles", 34.05, -118.24),
            ("New York", 40.71, -74.0),
            ("Paris, retour", 48.857, 2.352),
            ("Tokyo, encore", 35.68, 139.69),
        ],
        vec![],
        vec![],
    )
}

fn dans_le_cadre(d: &Dessin) {
    let (w, h) = (d.viewbox[2], d.viewbox[3]);
    for (x, y) in d.points() {
        assert!(
            x >= 0.0 && x <= w && y >= 0.0 && y <= h,
            "({x}, {y}) hors de {w} × {h}"
        );
    }
}

fn plus_long_segment_de(d: &Dessin, role: Role) -> f64 {
    let mut plus = 0.0f64;
    for c in d.calque(role).iter().flat_map(|c| c.chemins.iter()) {
        let mut prec: Option<(f64, f64)> = None;
        for s in &c.segments {
            match *s {
                Segment::Vers { x, y } => prec = Some((x, y)),
                Segment::Ligne { x, y } => {
                    if let Some(p) = prec {
                        plus = plus.max((x - p.0).hypot(y - p.1));
                    }
                    prec = Some((x, y));
                }
                _ => {}
            }
        }
    }
    plus
}

/// L'empreinte d'or du Pacifique. Elle a changé en P-s5 (`6bf935774a4ec8b3`
/// avant) : le centre du monde n'est plus la médiane des étapes mais
/// l'antipode du milieu du plus grand vide de longitudes.
const EMPREINTE_PACIFIQUE: &str = "374a24a69155df8f";

#[test]
fn le_monde_qui_traverse_l_antimeridien() {
    let v = pacifique();
    let d = dessiner(&v, 0..3).unwrap();
    assert_eq!(d.niveau, Niveau::Monde);
    assert!(matches!(d.projection, Projection::EqualEarth { .. }));
    // Centré sur le Pacifique, pas sur Greenwich : la couture est dans le
    // plus grand vide de longitudes entre les points, de l'Atlantique à
    // l'Asie (P-s5 : milieu de ce vide, pas médiane des étapes).
    let lon0 = d.projection.lon0();
    assert!(lon0 > 170.0 || lon0 < -110.0, "centre {lon0}");
    dans_le_cadre(&d);
    // Le vol Los Angeles - Nadi franchit les 180° : un seul trait continu qui
    // va toujours vers l'ouest, pas une ligne qui revient d'un bord de la carte
    // à l'autre.
    let vol = d.calque(Role::Vol).unwrap();
    assert_eq!(
        vol.chemins.len(),
        1,
        "un seul tracé aérien, de Los Angeles à Auckland"
    );
    let xs: Vec<f64> = vol.chemins[0]
        .segments
        .iter()
        .filter_map(|s| match *s {
            Segment::Vers { x, .. } | Segment::Ligne { x, .. } => Some(x),
            _ => None,
        })
        .collect();
    assert!(xs.len() > 3);
    // Equal Earth rétrécit un parallèle en s'éloignant de l'équateur : de Nadi
    // à Auckland, `x` peut regagner une fraction de millimètre sans que le
    // trait revienne. Un tour de carte, lui, se compterait en dizaines.
    assert!(
        xs.windows(2).all(|w| w[1] <= w[0] + 0.5),
        "le tracé revient en arrière : {xs:?}"
    );
    assert_eq!(d.reperes.len(), 3);
    assert_eq!(d.empreinte(), dessiner(&v, 0..3).unwrap().empreinte());
    assert_eq!(d.empreinte(), EMPREINTE_PACIFIQUE);
}

#[test]
fn un_pays() {
    let v = france();
    let d = dessiner(&v, 0..4).unwrap();
    assert_eq!(d.niveau, Niveau::Region);
    assert!(matches!(d.projection, Projection::Equirectangulaire { .. }));
    dans_le_cadre(&d);
    // Le fond 1:10m : terre, côtes et frontières (l'Espagne, la Suisse…) y sont.
    for r in [Role::Terre, Role::Cotes, Role::Frontieres] {
        assert!(
            d.calque(r).is_some_and(|c| !c.chemins.is_empty()),
            "{r:?} manque"
        );
    }
    // Des étapes à un jour d'écart, à moins de 250 km/h : le sol, jamais un vol.
    assert!(d.calque(Role::Vol).is_none());
    assert_eq!(
        d.calque(Role::Trace).unwrap().chemins.len(),
        1,
        "les trois jambes se recollent en un trait"
    );
    assert_eq!(d.empreinte(), dessiner(&v, 0..4).unwrap().empreinte());
    assert_eq!(d.empreinte(), "c65d750d7c011b68");
}

#[test]
fn une_ville() {
    let v = lisbonne();
    let d = dessiner(&v, 0..3).unwrap();
    assert_eq!(d.niveau, Niveau::Ville);
    assert!(matches!(d.projection, Projection::Mercator { .. }));
    dans_le_cadre(&d);
    assert!(d.calque(Role::Terre).is_some());
    assert!(d.viewbox[2].max(d.viewbox[3]) == COTE_MM);
    assert_eq!(d.empreinte(), dessiner(&v, 0..3).unwrap().empreinte());
    assert_eq!(d.empreinte(), "a02cc706e997db4e");
}

#[test]
fn une_seule_etape_donne_une_carte_d_au_moins_trente_kilometres() {
    let v = voyage(vec![("Lisbonne", 38.711, -9.13)], vec![], vec![]);
    let d = dessiner(&v, 0..1).unwrap();
    assert_eq!(d.niveau, Niveau::Ville);
    assert_eq!(d.reperes.len(), 1);
    // Un repère au milieu, et un fond qui n'est pas vide.
    assert!(
        (d.reperes[0].x - d.viewbox[2] / 2.0).abs() < 0.01
            && (d.reperes[0].y - d.viewbox[3] / 2.0).abs() < 0.01
    );
    assert!(d.calque(Role::Terre).is_some());
    dans_le_cadre(&d);
}

#[test]
fn la_plage_choisit_les_etapes_et_une_plage_vide_se_refuse() {
    let v = tour_du_monde();
    let d = dessiner(&v, 1..3).unwrap();
    assert_eq!(
        d.reperes.iter().map(|r| r.etape).collect::<Vec<_>>(),
        vec![1, 2]
    );
    // Une plage qui dépasse le voyage est rognée à ses étapes.
    assert_eq!(dessiner(&v, 3..99).unwrap().reperes.len(), 2);
    assert_eq!(dessiner(&v, 5..9).unwrap_err(), Erreur::PlageVide);
    assert_eq!(dessiner(&v, 2..2).unwrap_err(), Erreur::PlageVide);
    // Le dessin d'une sous-plage n'est pas celui du tout.
    assert_ne!(d.empreinte(), dessiner(&v, 0..5).unwrap().empreinte());
}

#[test]
fn le_vol_suit_le_grand_cercle() {
    // Paris - Tokyo : le grand cercle monte vers la Sibérie. Une corde droite
    // entre les deux villes ne passerait jamais au nord des deux.
    let v = voyage(
        vec![("Paris", 48.857, 2.352), ("Tokyo", 35.68, 139.69)],
        vec![vol(0, 1)],
        vec![],
    );
    let d = dessiner(&v, 0..2).unwrap();
    assert_eq!(d.niveau, Niveau::Monde);
    let haut = d
        .calque(Role::Vol)
        .unwrap()
        .chemins
        .iter()
        .flat_map(|c| c.segments.iter())
        .filter_map(|s| match *s {
            Segment::Vers { y, .. } | Segment::Ligne { y, .. } => Some(y),
            _ => None,
        })
        .fold(f64::MAX, f64::min);
    let villes = d.reperes.iter().map(|r| r.y).fold(f64::MAX, f64::min);
    assert!(
        villes - haut > 5.0,
        "l'arc monte de {} mm au-dessus de la plus septentrionale des deux villes",
        villes - haut
    );
}

#[test]
fn sans_mode_la_vitesse_fait_l_avion() {
    // Un jour entre Paris et Tokyo : 400 km/h. Un jour entre Paris et Lyon : 20 km/h.
    let v = voyage(
        vec![
            ("Paris", 48.857, 2.352),
            ("Tokyo", 35.68, 139.69),
            ("Kyoto", 35.01, 135.77),
        ],
        vec![],
        vec![],
    );
    let d = dessiner(&v, 0..3).unwrap();
    assert!(
        d.calque(Role::Vol).is_some(),
        "Paris-Tokyo en un jour est un vol"
    );
    assert!(
        d.calque(Role::Trace).is_some(),
        "Tokyo-Kyoto est un trajet au sol"
    );
}

#[test]
fn une_couture_qui_traverse_le_trace_le_coupe_et_le_ramene() {
    let v = tour_du_monde_boucle();
    let d = dessiner(&v, 0..7).unwrap();
    assert_eq!(d.niveau, Niveau::Monde);
    // Plus d'un tour : aucun vide ne le laisse intact, la couture le traverse
    // quelque part et ce qu'elle traverse est coupé et ramené.
    dans_le_cadre(&d);
    assert!(
        plus_long_segment_de(&d, Role::Vol) < 0.2 * d.viewbox[2],
        "un trait a traversé la couture : {}",
        plus_long_segment_de(&d, Role::Vol)
    );
    assert!(
        d.calque(Role::Vol).unwrap().chemins.len() >= 2,
        "le tracé est coupé à la couture"
    );
}

#[test]
fn les_trajets_de_la_source_gardent_leur_mode_et_la_plage_les_trie() {
    let pl = |a: (f64, f64), b: (f64, f64)| {
        vec![
            crate::voyage::Point { lat: a.0, lon: a.1 },
            crate::voyage::Point { lat: b.0, lon: b.1 },
        ]
    };
    let v = voyage(
        vec![
            ("Paris", 48.857, 2.352),
            ("Lyon", 45.764, 4.836),
            ("Genève", 46.204, 6.143),
            ("Tokyo", 35.68, 139.69),
        ],
        vec![
            Trajet {
                mode: Some("car".into()),
                de: Some(0),
                a: Some(1),
                polyligne: pl((48.857, 2.352), (45.764, 4.836)),
            },
            // Sans `de` ni `a` : l'étape la plus proche de chaque bout les donne.
            Trajet {
                mode: None,
                de: None,
                a: None,
                polyligne: pl((45.77, 4.84), (46.2, 6.14)),
            },
            Trajet {
                mode: Some("flight".into()),
                de: Some(2),
                a: Some(3),
                polyligne: pl((46.204, 6.143), (35.68, 139.69)),
            },
        ],
        vec![],
    );
    // Les trois premières étapes : deux trajets au sol, le vol vers Tokyo est hors plage.
    let d = dessiner(&v, 0..3).unwrap();
    assert!(
        d.calque(Role::Vol).is_none(),
        "le vol n'est pas de cette plage"
    );
    assert!(d.calque(Role::Trace).is_some());
    // Tout le voyage : le vol en est.
    assert!(dessiner(&v, 0..4).unwrap().calque(Role::Vol).is_some());
}

#[test]
fn la_trace_ne_sert_que_sans_trajet_et_se_coupe_sur_la_fenetre_de_la_plage() {
    let t = |h: u32, lat: f64, lon: f64| PointDeTrace {
        lat,
        lon,
        instant: instant(&format!("2024-05-01T{h:02}:00:00Z")),
    };
    let trace = vec![
        t(8, 48.0, 2.0),
        t(9, 48.2, 2.2),
        t(10, 48.4, 2.4),
        t(11, 48.6, 2.6),
    ];
    let mut v = voyage(
        vec![("Départ", 48.0, 2.0), ("Arrivée", 48.6, 2.6)],
        vec![],
        trace,
    );
    v.etapes[0].debut = instant("2024-05-01T08:00:00Z");
    v.etapes[1].debut = instant("2024-05-01T11:00:00Z");
    let d = dessiner(&v, 0..2).unwrap();
    // Quatre points de trace alignés se réduisent à deux sommets.
    assert_eq!(d.sommets_du_trace(), 2);
    assert_eq!(d.calque(Role::Trace).unwrap().chemins.len(), 1);
}

#[test]
fn un_trace_de_milliers_de_points_tient_sous_le_plafond() {
    // Une marche au hasard (congruentielle, donc la même partout) de 5 000 points.
    let mut graine = 12345u64;
    let mut alea = || {
        graine = graine
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((graine >> 33) as f64 / (1u64 << 31) as f64) - 0.5
    };
    let (mut lat, mut lon) = (45.0, 5.0);
    let mut trace = Vec::new();
    for i in 0..5000u32 {
        lat += alea() * 0.04;
        lon += alea() * 0.04 + 0.0004;
        trace.push(PointDeTrace {
            lat,
            lon,
            instant: instant("2024-05-01T00:00:00Z") + chrono::Duration::seconds(i as i64 * 60),
        });
    }
    let mut v = voyage(vec![("A", 45.0, 5.0), ("B", lat, lon)], vec![], trace);
    v.etapes[1].debut = instant("2024-06-01T00:00:00Z");
    let d = dessiner(&v, 0..2).unwrap();
    let n = d.sommets_du_trace();
    assert!(n <= SOMMETS_MAX, "{n} sommets");
    assert!(n > 100, "le tracé n'est pas écrasé : {n} sommets");
    dans_le_cadre(&d);
    // Et sans le plafond, ce tracé n'y tiendrait pas : la tolérance seule en laisse plus.
    let seul = trace_simplifie_sans_plafond(&v);
    assert!(seul > SOMMETS_MAX, "le plafond ne sert à rien ici : {seul}");
}

/// Les sommets du tracé de ce voyage à la seule tolérance de 0,2 mm.
fn trace_simplifie_sans_plafond(v: &Voyage) -> usize {
    let d = dessiner(v, 0..v.etapes.len()).unwrap();
    // Le cadre du dessin plafonné est celui du dessin libre : on reprend les
    // points projetés tels que `dessiner` les a posés, en retirant la boucle.
    let pieces = trace::pieces(&Itineraire::depuis_voyage(v), &(0..v.etapes.len()));
    let lon0 = longitude_mediane(&v.etapes.iter().map(|e| e.lieu.lon).collect::<Vec<_>>());
    let proj = d.projection;
    let _ = lon0;
    let pts: Vec<P> = pieces[0]
        .points
        .iter()
        .map(|&(la, lo)| proj.projeter(envelopper(lo - proj.lon0()), la))
        .collect();
    // Échelle du dessin : 180 mm sur le grand côté de la boîte de ses points.
    let (x0, x1) = pts
        .iter()
        .fold((f64::MAX, f64::MIN), |(a, b), p| (a.min(p.0), b.max(p.0)));
    let (y0, y1) = pts
        .iter()
        .fold((f64::MAX, f64::MIN), |(a, b), p| (a.min(p.1), b.max(p.1)));
    let echelle = COTE_MM / ((x1 - x0).max(y1 - y0) * (1.0 + 2.0 * MARGE));
    let mm: Vec<P> = pts.iter().map(|p| (p.0 * echelle, p.1 * echelle)).collect();
    douglas_peucker(&mm, TOLERANCE_TRACE_MM).len()
}

/// La plus grande distance entre deux repères, en mm.
fn ecart_des_reperes(d: &Dessin) -> f64 {
    let mut m = 0.0f64;
    for a in &d.reperes {
        for b in &d.reperes {
            m = m.max((a.x - b.x).hypot(a.y - b.y));
        }
    }
    m
}

#[test]
fn un_trajet_au_sol_par_dessus_l_antimeridien_reste_court() {
    // Nadi et Apia, à 1 100 km de part et d'autre des 180°, un jour d'écart : un trajet
    // au sol. Si la corde faisait le tour du monde, la boîte s'étendrait à 350° et les
    // deux repères se toucheraient.
    let v = voyage(
        vec![("Nadi", -17.80, 177.42), ("Apia", -13.83, -171.76)],
        vec![],
        vec![],
    );
    let d = dessiner(&v, 0..2).unwrap();
    assert_eq!(d.niveau, Niveau::Region);
    assert!(
        ecart_des_reperes(&d) > 0.6 * COTE_MM,
        "repères à {} mm : le tracé a fait le tour du monde",
        ecart_des_reperes(&d)
    );
    assert_eq!(d.calque(Role::Trace).unwrap().chemins.len(), 1);
}

#[test]
fn une_polyligne_de_vol_a_plusieurs_points_passe_l_antimeridien_sans_saut() {
    let p = |lat: f64, lon: f64| crate::voyage::Point { lat, lon };
    let v = voyage(
        vec![
            ("Nadi", -17.80, 177.42),
            ("Apia", -13.83, -171.76),
            ("Tongatapu", -21.14, -175.20),
        ],
        vec![Trajet {
            mode: Some("flight".into()),
            de: Some(0),
            a: Some(2),
            polyligne: vec![p(-17.80, 177.42), p(-13.83, -171.76), p(-21.14, -175.20)],
        }],
        vec![],
    );
    let d = dessiner(&v, 0..3).unwrap();
    assert_eq!(d.niveau, Niveau::Region);
    assert!(
        ecart_des_reperes(&d) > 0.6 * COTE_MM,
        "repères à {} mm",
        ecart_des_reperes(&d)
    );
    assert_eq!(
        d.calque(Role::Vol).unwrap().chemins.len(),
        1,
        "un seul tracé aérien continu"
    );
}

#[test]
fn la_longitude_mediane_est_circulaire() {
    assert_eq!(longitude_mediane(&[10.0, 20.0, 30.0]), 20.0);
    assert_eq!(longitude_mediane(&[42.0]), 42.0);
    let c = longitude_mediane(&[179.0, -179.0]);
    assert!(c == 179.0 || c == -179.0, "{c}");
    // Le Pacifique : la médiane est dans le Pacifique, pas à Greenwich.
    assert!(longitude_mediane(&[-118.0, 177.0, 175.0]) > 170.0);
    // Égalité : la plus petite.
    assert_eq!(longitude_mediane(&[0.0, 90.0]), 0.0);
}

#[test]
fn le_cadre_garde_la_marge_et_le_rapport() {
    let d = dessiner(&france(), 0..4).unwrap();
    let (w, h) = (d.viewbox[2], d.viewbox[3]);
    assert!((w.max(h) - COTE_MM).abs() < 0.01);
    assert!(w.max(h) / w.min(h) <= RAPPORT_MAX + 1e-6);
    // Les repères ne touchent pas les bords : la marge est de 10 %.
    for r in &d.reperes {
        assert!(
            r.x > 0.05 * w && r.x < 0.95 * w && r.y > 0.05 * h && r.y < 0.95 * h,
            "{r:?} dans {w} × {h}"
        );
    }
}

#[test]
fn le_dessin_se_serialise() {
    let d = dessiner(&lisbonne(), 0..3).unwrap();
    let j = serde_json::to_value(&d).unwrap();
    assert_eq!(j["niveau"], "ville");
    assert_eq!(j["projection"]["projection"], "mercator");
    assert!(j["calques"][0]["chemins"].is_array());
}

// ── l'actif ────────────────────────────────────────────────────────────────

#[test]
fn l_actif_embarque_est_lisible_et_sous_le_plafond() {
    assert!(
        ACTIF.len() < 6_000_000,
        "{} octets : le plafond du plan est de 6 Mo",
        ACTIF.len()
    );
    let a = Actif::lire(ACTIF).unwrap();
    for c in Couche::TOUTES {
        let n = a.nombre_de_parties(c);
        assert!(n > 300, "{c:?} : {n} parties");
        let mut vues = 0;
        for p in a.parties(c) {
            let p = p.unwrap();
            let pts = p.points().unwrap();
            assert!(pts.len() >= if c.est_surface() { 3 } else { 2 });
            assert!(pts
                .iter()
                .all(|&(x, y)| (-180.0..=180.0).contains(&x) && (-90.0..=90.0).contains(&y)));
            vues += 1;
        }
        assert_eq!(vues, n);
    }
}

#[test]
fn l_actif_correspond_a_sa_provenance() {
    let source = include_str!("../../assets/carte/SOURCE.md");
    let attendue = source
        .lines()
        .find_map(|l| l.split("`").nth(1).filter(|_| l.contains("Empreinte")))
        .expect("SOURCE.md porte l'empreinte");
    assert_eq!(
        compilation::empreinte(ACTIF),
        attendue,
        "carte.bin a changé sans que SOURCE.md le dise : scripts/carte.sh compiler"
    );
    for mot in [
        "domaine public",
        "Natural Earth",
        "ne_10m_coastline",
        "SHA-256",
    ] {
        assert!(source.contains(mot), "{mot}");
    }
}

#[test]
#[ignore = "recompile Natural Earth (hors dépôt) : scripts/carte.sh verifier le fait dans le gate local"]
fn l_actif_se_recompile_a_l_identique() {
    let dossier = std::env::var("BOOKLIBRE_NATURAL_EARTH").unwrap_or_else(|_| {
        format!(
            "{}/Documents/08_IA/02_Outputs/Booklibre/travail/natural-earth",
            std::env::var("HOME").unwrap()
        )
    });
    let lire = |n: &str| std::fs::read(format!("{dossier}/{n}/{n}.shp")).unwrap();
    let (a, b, c, d, e, f) = (
        lire("ne_50m_land"),
        lire("ne_50m_admin_0_countries"),
        lire("ne_10m_admin_0_countries"),
        lire("ne_10m_coastline"),
        lire("ne_10m_lakes"),
        lire("ne_10m_rivers_lake_centerlines"),
    );
    let src = compilation::Sources {
        land50: &a,
        countries50: &b,
        countries10: &c,
        coastline10: &d,
        lakes10: &e,
        rivers10: &f,
    };
    let une = compilation::compiler(&src, &compilation::Reglages::default()).unwrap();
    assert!(
        une == ACTIF,
        "l'actif versionné n'est pas ce que ce code compile"
    );
    assert!(
        une == compilation::compiler(&src, &compilation::Reglages::default()).unwrap(),
        "deux compilations diffèrent"
    );
}

// ── le rendu, pour les yeux ────────────────────────────────────────────────

fn svg(d: &Dessin) -> String {
    let (w, h) = (d.viewbox[2], d.viewbox[3]);
    let mut s = format!("<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 {w} {h}' width='{}' height='{}'>\n<rect width='{w}' height='{h}' fill='#cfe3ee'/>\n", w * 6.0, h * 6.0);
    for c in &d.calques {
        let mut dd = String::new();
        for ch in &c.chemins {
            for sg in &ch.segments {
                match *sg {
                    Segment::Vers { x, y } => dd += &format!("M{x} {y}"),
                    Segment::Ligne { x, y } => dd += &format!("L{x} {y}"),
                    Segment::Ferme => dd += "Z",
                    Segment::Courbe {
                        x1,
                        y1,
                        x2,
                        y2,
                        x,
                        y,
                    } => dd += &format!("C{x1} {y1} {x2} {y2} {x} {y}"),
                }
            }
        }
        let attrs = match (c.role, c.style) {
            (Role::Terre, _) => "fill='#f1ead8' stroke='none'".to_string(),
            (Role::Lacs, _) => "fill='#cfe3ee' stroke='none'".to_string(),
            (Role::Rivieres, Style::Tracer { epaisseur_mm, .. }) => format!("fill='none' stroke='#8fb4cc' stroke-width='{epaisseur_mm}'"),
            (Role::Frontieres, Style::Tracer { epaisseur_mm, .. }) => format!("fill='none' stroke='#b9a98f' stroke-width='{epaisseur_mm}'"),
            (Role::Cotes, Style::Tracer { epaisseur_mm, .. }) => format!("fill='none' stroke='#6b7f8c' stroke-width='{epaisseur_mm}'"),
            (Role::Trace, Style::Tracer { epaisseur_mm, .. }) => format!("fill='none' stroke='#c0392b' stroke-width='{epaisseur_mm}' stroke-linejoin='round'"),
            (Role::Vol, Style::Tracer { epaisseur_mm, pointille }) => {
                let p = pointille.unwrap_or([1.0, 1.0]);
                format!("fill='none' stroke='#c0392b' stroke-width='{epaisseur_mm}' stroke-dasharray='{} {}'", p[0], p[1])
            }
            (Role::Epingles, _) => "fill='#c0392b' stroke='white' stroke-width='0.35'".to_string(),
            _ => "fill='none' stroke='black'".to_string(),
        };
        s += &format!("<path d='{dd}' {attrs}/>\n");
    }
    for r in d.reperes.iter().filter(|_| d.epingles.is_empty()) {
        s += &format!(
            "<circle cx='{}' cy='{}' r='1.1' fill='#222' stroke='white' stroke-width='0.3'/>\n",
            r.x, r.y
        );
    }
    for tx in &d.textes {
        let halo = if tx.role == RoleTexte::Nom {
            " stroke='#f1ead8' stroke-width='0.5' paint-order='stroke'"
        } else {
            ""
        };
        s += &format!(
            "<text x='{}' y='{}' font-size='{}' font-family='Helvetica, Arial, sans-serif' fill='{}'{halo}>{}</text>\n",
            tx.x, tx.y, tx.corps_mm, tx.encre, tx.texte
        );
    }
    s + "</svg>\n"
}

fn ecrire_svg(nom: &str, d: &Dessin) {
    if let Ok(dir) = std::env::var("BOOKLIBRE_CARTE_RENDU") {
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(format!("{dir}/{nom}.svg"), svg(d)).unwrap();
    }
}

#[test]
#[ignore = "écrit les SVG des cas dans $BOOKLIBRE_CARTE_RENDU, pour les yeux"]
fn le_rendu_des_cas() {
    ecrire_svg(
        "1-monde-antimeridien",
        &dessiner(&pacifique(), 0..3).unwrap(),
    );
    ecrire_svg("2-pays-france", &dessiner(&france(), 0..4).unwrap());
    ecrire_svg("3-ville-lisbonne", &dessiner(&lisbonne(), 0..3).unwrap());
    ecrire_svg(
        "4-tour-du-monde-couture",
        &dessiner(&tour_du_monde(), 0..5).unwrap(),
    );
}

#[test]
#[ignore = "le voyage réel d'Alexis (hors dépôt) : $BOOKLIBRE_VOYAGE_REEL"]
fn le_voyage_reel() {
    let dossier = std::path::PathBuf::from(
        std::env::var("BOOKLIBRE_VOYAGE_REEL").expect("BOOKLIBRE_VOYAGE_REEL"),
    );
    let v = crate::voyage::lire(&dossier).unwrap();
    let t0 = std::time::Instant::now();
    let d = dessiner(&v, 0..v.etapes.len()).unwrap();
    eprintln!(
        "tout le voyage : {:?}, niveau {:?}, {} sommets de tracé, {} × {} mm, empreinte {}",
        t0.elapsed(),
        d.niveau,
        d.sommets_du_trace(),
        d.viewbox[2],
        d.viewbox[3],
        d.empreinte()
    );
    dans_le_cadre(&d);
    assert!(d.sommets_du_trace() <= SOMMETS_MAX);
    ecrire_svg("5-voyage-reel-entier", &d);
    // Sous-plages : un pays à la fois, comme P-s5 le demandera.
    let mut debut = 0;
    while debut < v.etapes.len() {
        let code = v.etapes[debut].lieu.code_pays.clone();
        let mut fin = debut + 1;
        while fin < v.etapes.len() && v.etapes[fin].lieu.code_pays == code {
            fin += 1;
        }
        let t = std::time::Instant::now();
        let p = dessiner(&v, debut..fin).unwrap();
        eprintln!(
            "{:?} {debut}..{fin} : {:?} {:?}, {} sommets, {:?}",
            code,
            p.niveau,
            p.viewbox,
            p.sommets_du_trace(),
            t.elapsed()
        );
        dans_le_cadre(&p);
        if fin - debut >= 3 {
            ecrire_svg(&format!("6-pays-{}-{debut}", code.unwrap_or_default()), &p);
        }
        debut = fin;
    }
}

/// Les longitudes d'un voyage d'un an, en gros : beaucoup d'Europe et d'Asie,
/// l'Océanie, et deux villes des États-Unis. Leur médiane est à 73° E.
const LONGITUDES_DU_REEL: [f64; 15] = [
    -122.4, -87.6, 28.9, 35.2, 55.3, 72.8, 73.4, 77.2, 77.6, 100.5, 103.8, 106.7, 139.7, 151.2,
    174.8,
];

#[test]
fn la_couture_du_monde_tombe_dans_le_plus_grand_vide_pas_entre_deux_etapes() {
    let points: Vec<P> = LONGITUDES_DU_REEL.iter().map(|&l| (0.0, l)).collect();
    // Le défaut de la médiane, tel qu'il a été mesuré sur le voyage réel : la
    // couture, à son antipode, tombe entre San Francisco et Chicago.
    let mediane = longitude_mediane(&LONGITUDES_DU_REEL);
    let ancienne = geometrie::envelopper(mediane + 180.0);
    assert!(
        ancienne > -122.4 && ancienne < -87.6,
        "précondition : la couture de la médiane était à {ancienne}"
    );
    // Le plus grand vide est celui de Chicago (-87,6°) à 28,9° E : 116,5°. C'est
    // lui qui reçoit la couture, en son milieu.
    let centre = centre_du_monde(&points);
    let couture = geometrie::envelopper(centre + 180.0);
    assert!(
        (couture - (-87.6 + 116.5 / 2.0)).abs() < 1e-9,
        "couture {couture}"
    );
    // Aucune étape n'est de l'autre côté de la couture : toutes tiennent dans
    // le tour moins le vide.
    let rel: Vec<f64> = LONGITUDES_DU_REEL
        .iter()
        .map(|&l| geometrie::envelopper(l - centre))
        .collect();
    let (mn, mx) = rel
        .iter()
        .fold((f64::MAX, f64::MIN), |(a, b), &r| (a.min(r), b.max(r)));
    assert!(
        (mx - mn) < 360.0 - 116.5 + 1e-9,
        "les étapes occupent {}° du tour",
        mx - mn
    );
    // San Francisco et Chicago sont voisines sur la carte, à 34,8° l'une de l'autre.
    let (sf, chi) = (
        geometrie::envelopper(-122.4 - centre),
        geometrie::envelopper(-87.6 - centre),
    );
    assert!((chi - sf - 34.8).abs() < 1e-9, "{sf} {chi}");
}

#[test]
fn un_seul_point_ou_aucun_vide_ne_fait_pas_n_importe_quoi() {
    assert_eq!(centre_du_monde(&[]), 0.0);
    assert!((centre_du_monde(&[(10.0, 33.0)]) - 33.0).abs() < 1e-9);
    // Deux antipodes : deux vides de 180°, le plus à l'ouest reçoit la couture.
    let c = centre_du_monde(&[(0.0, 0.0), (0.0, 180.0)]);
    assert!(c.abs() <= 180.0);
}

/// Le voyage réel de P-s5 en petit : Chicago puis San Francisco, le Pacifique,
/// l'Asie, l'Afrique, l'Europe, le Pérou — **un tour du monde, des vols dans
/// tous les vides**. Avec la médiane des étapes, la couture tombait entre les
/// deux villes des États-Unis (mesuré : centre à 73,4° E sur le vrai voyage).
/// Le tracé ne doit pas compter : sinon ses vols comblent chaque vide et la
/// couture n'a plus aucune raison de tomber à l'Atlantique.
#[test]
fn un_tour_du_monde_ne_coupe_pas_ses_etapes_entre_deux_villes_voisines() {
    let v = voyage(
        vec![
            ("Chicago", 41.88, -87.63),
            ("San Francisco", 37.77, -122.42),
            ("Nadi", -17.80, 177.42),
            ("Sydney", -33.87, 151.21),
            ("Colombo", 6.93, 79.86),
            ("Arusha", -3.39, 36.68),
            ("Istanbul", 41.01, 28.98),
            ("Oslo", 59.91, 10.75),
            ("Lima", -12.05, -77.04),
        ],
        vec![],
        vec![],
    );
    let d = dessiner(&v, 0..9).unwrap();
    assert_eq!(d.niveau, Niveau::Monde);
    // La couture est dans l'Atlantique : entre Oslo (10,75° E) et Lima (77° O).
    let couture = geometrie::envelopper(d.projection.lon0() + 180.0);
    assert!(
        couture < 10.75 && couture > -77.04,
        "couture à {couture}° E"
    );
    // Chicago et San Francisco sont voisines sur la page, pas aux deux bords.
    let (chicago, sf) = (d.reperes[0], d.reperes[1]);
    assert!(
        (chicago.x - sf.x).abs() < 0.3 * d.viewbox[2],
        "{} mm entre les deux villes",
        (chicago.x - sf.x).abs()
    );
    dans_le_cadre(&d);
}

/// Les trois jeux de photos de la session (lus seulement) : ce qu'ils donnent
/// à l'œil et en chiffres. `BOOKLIBRE_CARTE_PHOTOS=<dossier de sortie>`.
#[test]
#[ignore = "photos hors dépôt (~/Pictures), écrit SVG et chiffres dans $BOOKLIBRE_CARTE_PHOTOS"]
fn le_rendu_des_cartes_de_photos() {
    use crate::carte::itineraire::PhotoSituee;
    use crate::carte::{Forme, ReglagesEpingles};
    let Ok(sortie) = std::env::var("BOOKLIBRE_CARTE_PHOTOS") else {
        return;
    };
    std::fs::create_dir_all(&sortie).unwrap();
    let home = std::env::var("HOME").unwrap();
    let face = crate::font::face_projet();
    let mesure = |s: &str, pt: f64| face.largeur_mm(s, pt);
    let mut chiffres = serde_json::Map::new();
    for (nom, dossier) in [
        ("japon", "booklibre-demo-japon"),
        ("mauritanie", "Mauritania 2019"),
        ("corse", "Corsica 2013"),
    ] {
        let racine = std::path::Path::new(&home).join("Pictures").join(dossier);
        let mut fichiers: Vec<_> = walkdir::WalkDir::new(&racine)
            .into_iter()
            .filter_map(|e| e.ok())
            .filter(|e| {
                e.path()
                    .extension()
                    .and_then(|x| x.to_str())
                    .is_some_and(|x| matches!(x.to_lowercase().as_str(), "jpg" | "jpeg" | "heic"))
            })
            .map(|e| e.into_path())
            .collect();
        fichiers.sort();
        let photos: Vec<_> = fichiers
            .iter()
            .filter_map(|f| PhotoSituee::de(&crate::meta::read(f)))
            .collect();
        let mut ligne = serde_json::Map::new();
        ligne.insert("fichiers".into(), fichiers.len().into());
        ligne.insert("situees".into(), photos.len().into());
        match Itineraire::depuis_photos(&photos) {
            Err(r) => {
                ligne.insert("itineraire".into(), r.to_string().into());
            }
            Ok(it) => {
                ligne.insert("lieux".into(), it.lieux.len().into());
                ligne.insert("ecartes".into(), it.ecartes.into());
                ligne.insert(
                    "lieux_sans_nom".into(),
                    it.lieux.iter().filter(|l| l.nom.is_empty()).count().into(),
                );
                let d = super::dessiner(&it, 0..it.lieux.len()).unwrap();
                ligne.insert("niveau".into(), format!("{:?}", d.niveau).into());
                ligne.insert(
                    "noms_des_lieux".into(),
                    it.lieux
                        .iter()
                        .map(|l| {
                            if l.nom.is_empty() {
                                "(sans nom)".to_string()
                            } else {
                                l.nom.clone()
                            }
                        })
                        .collect::<Vec<_>>()
                        .into(),
                );
                // La variante « relier » (D6) : une épingle goutte à 180 mm.
                {
                    let relie = it.clone().relier(true);
                    let dr = super::dessiner(&relie, 0..relie.lieux.len()).unwrap();
                    let r = ReglagesEpingles::default();
                    let e = dr.avec_epingles(&relie, 180.0, &r, &mesure);
                    std::fs::write(format!("{sortie}/{nom}-goutte-180mm-relie.svg"), svg(&e))
                        .unwrap();
                }
                for (forme, suffixe) in [
                    (Forme::Goutte, "goutte"),
                    (Forme::DisqueNumerote, "numerote"),
                ] {
                    for page in [180.0, 90.0] {
                        let r = ReglagesEpingles {
                            forme,
                            ..Default::default()
                        };
                        let e = d.clone().avec_epingles(&it, page, &r, &mesure);
                        ligne.insert(
                            format!("{suffixe}_{page:.0}mm"),
                            serde_json::json!({
                                "groupes": e.epingles.len(),
                                "noms_poses": e.textes.iter().filter(|t| t.role == RoleTexte::Nom).count(),
                                "noms_tus": e.noms_tus,
                                "plus_gros_groupe": e.epingles.iter().map(|g| g.lieux).max(),
                                "noms": e.epingles.iter().map(|g| if g.nom.is_empty() { "(sans nom)".to_string() } else if g.lieux > 1 { format!("{} · {}", g.nom, g.lieux) } else { g.nom.clone() }).collect::<Vec<_>>(),
                            }),
                        );
                        std::fs::write(
                            format!("{sortie}/{nom}-{suffixe}-{page:.0}mm.svg"),
                            svg(&e),
                        )
                        .unwrap();
                    }
                }
            }
        }
        chiffres.insert(nom.into(), ligne.into());
    }
    std::fs::write(
        format!("{sortie}/chiffres.json"),
        serde_json::to_string_pretty(&chiffres).unwrap(),
    )
    .unwrap();
}

/// Un dessin de rendu en SVG, **avec ses propres encres** (celles de la
/// palette, que le PDF pose) : la page blanche fait la mer quand la palette
/// n'en pose pas.
fn svg_peint(d: &Dessin, ox: f64, oy: f64) -> String {
    let (w, h) = (d.viewbox[2], d.viewbox[3]);
    let id = format!("c{}", (ox * 1000.0) as i64);
    let mut s = format!("<clipPath id='{id}'><rect width='{w}' height='{h}'/></clipPath>\n<g transform='translate({ox} {oy})' clip-path='url(#{id})'>\n<rect width='{w}' height='{h}' fill='#ffffff'/>\n");
    for c in &d.calques {
        let mut dd = String::new();
        for ch in &c.chemins {
            for sg in &ch.segments {
                match *sg {
                    Segment::Vers { x, y } => dd += &format!("M{x} {y}"),
                    Segment::Ligne { x, y } => dd += &format!("L{x} {y}"),
                    Segment::Ferme => dd += "Z",
                    Segment::Courbe {
                        x1,
                        y1,
                        x2,
                        y2,
                        x,
                        y,
                    } => dd += &format!("C{x1} {y1} {x2} {y2} {x} {y}"),
                }
            }
        }
        let attrs = match (c.style, c.contour_mm) {
            (Style::Remplir, Some(k)) => format!("fill='{e}' stroke='{e}' stroke-width='{k}'", e = c.encre),
            (Style::Remplir, None) => format!("fill='{}' stroke='none'", c.encre),
            (Style::Tracer { epaisseur_mm, pointille }, _) => format!(
                "fill='none' stroke='{}' stroke-width='{epaisseur_mm}' stroke-linejoin='round' stroke-linecap='round'{}",
                c.encre,
                pointille.map(|p| format!(" stroke-dasharray='{} {}'", p[0], p[1])).unwrap_or_default()
            ),
        };
        s += &format!("<path d='{dd}' {attrs}/>\n");
    }
    for t in &d.textes {
        s += &format!(
            "<text x='{}' y='{}' font-size='{}' font-family='Source Sans 3, Helvetica, Arial, sans-serif' fill='{}'>{}</text>\n",
            t.x, t.y, t.corps_mm, t.encre, t.texte
        );
    }
    s + &format!(
        "<rect width='{w}' height='{h}' fill='none' stroke='#999' stroke-width='0.2'/>\n</g>\n"
    )
}

/// Les planches des palettes (C-s3a), pour les yeux : une par palette, les
/// trois jeux côte à côte, réglages par défaut (goutte de 6 mm, noms) sur une
/// carte dont le plus grand côté fait 180 mm. Thème : l'accent de Vacances (`#1f5f8b`).
/// `BOOKLIBRE_CARTE_PALETTES=<dossier de sortie>`.
#[test]
#[ignore = "photos hors dépôt (~/Pictures), écrit une planche SVG par palette dans $BOOKLIBRE_CARTE_PALETTES"]
fn les_planches_des_palettes() {
    use crate::carte::itineraire::PhotoSituee;
    use crate::carte::{reglages, Page, Palette, ReglagesCarte};
    let Ok(sortie) = std::env::var("BOOKLIBRE_CARTE_PALETTES") else {
        return;
    };
    std::fs::create_dir_all(&sortie).unwrap();
    let home = std::env::var("HOME").unwrap();
    let face = crate::font::face_projet();
    let mesure = |s: &str, pt: f64| face.largeur_mm(s, pt);
    let mut jeux = Vec::new();
    for (nom, dossier) in [
        ("Japon", "booklibre-demo-japon"),
        ("Mauritanie 2019", "Mauritania 2019"),
        ("Corse 2013", "Corsica 2013"),
    ] {
        let racine = std::path::Path::new(&home).join("Pictures").join(dossier);
        let mut fichiers: Vec<_> = walkdir::WalkDir::new(&racine)
            .into_iter()
            .filter_map(|e| e.ok())
            .filter(|e| {
                e.path()
                    .extension()
                    .and_then(|x| x.to_str())
                    .is_some_and(|x| matches!(x.to_lowercase().as_str(), "jpg" | "jpeg" | "heic"))
            })
            .map(|e| e.into_path())
            .collect();
        fichiers.sort();
        let photos: Vec<_> = fichiers
            .iter()
            .filter_map(|f| PhotoSituee::de(&crate::meta::read(f)))
            .collect();
        jeux.push((nom, Itineraire::depuis_photos(&photos).expect(nom)));
    }
    let accent = crate::couleur::parse("#1f5f8b");
    let mut chiffres = serde_json::Map::new();
    for palette in Palette::TOUTES {
        let r = ReglagesCarte {
            palette,
            ..Default::default()
        };
        let mut corps = String::new();
        let (mut x, mut hmax) = (10.0, 0.0f64);
        for (nom, it) in &jeux {
            // La boîte à la taille du dessin : une épingle de 6 mm y fait 6 mm.
            let largeur = super::dessiner(it, 0..it.lieux.len()).unwrap().viewbox[2];
            let page = Page {
                largeur_mm: largeur,
                accent,
                mesure: &mesure,
                fonds: None,
            };
            let d = reglages::rendre(it, 0..it.lieux.len(), &r, &page).unwrap();
            corps += &format!(
                "<text x='{x}' y='8' font-size='4' font-family='Helvetica, Arial, sans-serif' fill='#333'>{nom} · {:?} · {} épingles, {} noms tus</text>\n",
                d.niveau,
                d.epingles.len(),
                d.noms_tus
            );
            corps += &svg_peint(&d, x, 12.0);
            x += d.viewbox[2] + 10.0;
            hmax = hmax.max(d.viewbox[3]);
        }
        let (lw, lh) = (x, hmax + 22.0);
        let nom = format!("{palette:?}").to_lowercase();
        std::fs::write(
            format!("{sortie}/planche-{nom}.svg"),
            format!("<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 {lw} {lh}' width='{}' height='{}'>\n<rect width='{lw}' height='{lh}' fill='#f6f6f4'/>\n{corps}</svg>\n", lw * 5.0, lh * 5.0),
        )
        .unwrap();
        chiffres.insert(nom, serde_json::to_value(palette.encres(accent)).unwrap());
    }
    std::fs::write(
        format!("{sortie}/encres.json"),
        serde_json::to_string_pretty(&chiffres).unwrap(),
    )
    .unwrap();
}

// ---- le panneau (C-s4) -------------------------------------------------------

fn sources_des_photos(v: &Voyage) -> Sources {
    Sources::avec(None, Some(Ok(Itineraire::depuis_voyage(v))), None)
}

#[test]
fn les_infos_d_une_carte_donnent_rapport_cadrage_lieux_et_nuanciers() {
    let v = france();
    let s = sources_des_photos(&v);
    let i = s.infos(
        &SourceCarte::Photos,
        &ReglagesCarte::default(),
        COTE_MM,
        None,
    );
    assert_eq!(i.raison, None);
    assert!(i.rapport.unwrap() > 0.0);
    assert!(i.cadrage.is_some());
    assert_eq!(i.lieux.len(), v.etapes.len());
    assert!(i.lieux.iter().all(|l| !l.masque && l.renomme.is_none()));
    assert_eq!(i.nuanciers.len(), Palette::TOUTES.len());

    let id = i.lieux[0].id.clone();
    let mut r = ReglagesCarte::default();
    r.lieux.insert(
        id.clone(),
        ReglageLieu {
            masque: true,
            nom: Some("Chez nous".into()),
            ..Default::default()
        },
    );
    let j = s.infos(&SourceCarte::Photos, &r, COTE_MM, None);
    let l = j.lieux.iter().find(|l| l.id == id).unwrap();
    assert!(
        l.masque,
        "un lieu masqué reste dans la liste, pour qu'on le remette"
    );
    assert_eq!(l.renomme.as_deref(), Some("Chez nous"));
}

#[test]
fn les_infos_d_une_carte_vide_disent_pourquoi() {
    let un = Sources::avec(None, Some(Err(itineraire::Raison::UnSeulLieu)), None);
    let i = un.infos(
        &SourceCarte::Photos,
        &ReglagesCarte::default(),
        COTE_MM,
        None,
    );
    assert_eq!(i.raison, Some("carte_vide.un_lieu"));
    assert!(i.rapport.is_none() && i.lieux.is_empty());
    let aucune = Sources::avec(
        None,
        Some(Err(itineraire::Raison::AucunePhotoGeolocalisee)),
        None,
    );
    let i = aucune.infos(
        &SourceCarte::Photos,
        &ReglagesCarte::default(),
        COTE_MM,
        None,
    );
    assert_eq!(i.raison, Some("carte_vide.photos"));
    let sans_voyage = Sources::avec(None, None, None);
    let i = sans_voyage.infos(
        &SourceCarte::Voyage { debut: 0, fin: 3 },
        &ReglagesCarte::default(),
        COTE_MM,
        None,
    );
    assert_eq!(i.raison, Some("carte_vide"));
}

/// Tous les lieux masqués à la main : la source n'y est pour rien, et la liste
/// reste là pour les remettre. Une carte de voyage aussi, et sa plage vide
/// garde sa propre raison.
#[test]
fn tous_les_lieux_masques_ont_leur_raison() {
    let v = france();
    let s = Sources::avec(
        Some(Itineraire::depuis_voyage(&v)),
        Some(Ok(Itineraire::depuis_voyage(&v))),
        None,
    );
    let n = v.etapes.len();
    let voyage = SourceCarte::Voyage { debut: 0, fin: n };
    let mut r = ReglagesCarte::default();
    for l in s.infos(&SourceCarte::Photos, &r, COTE_MM, None).lieux {
        r.lieux.insert(
            l.id,
            ReglageLieu {
                masque: true,
                nom: None,
                ..Default::default()
            },
        );
    }
    for source in [&SourceCarte::Photos, &voyage] {
        let i = s.infos(source, &r, COTE_MM, None);
        assert_eq!(i.raison, Some("carte_vide.masques"), "{source:?}");
        assert_eq!(i.lieux.len(), n);
    }
    let hors = SourceCarte::Voyage {
        debut: n + 1,
        fin: n + 3,
    };
    assert_eq!(s.infos(&hors, &r, COTE_MM, None).raison, Some("carte_vide"));
}

/// Le cadrage qu'un dessin automatique rapporte, rejoué comme cadrage manuel,
/// montre les mêmes lieux aux mêmes places, à quelques pour cent près : c'est
/// le point de départ d'un cadrage à la souris, il ne doit pas sauter.
#[test]
fn le_cadrage_rapporte_redessine_le_meme_cadre() {
    for v in [france(), lisbonne()] {
        let it = Itineraire::depuis_voyage(&v);
        let n = it.lieux.len();
        let auto = super::dessiner_cadre(&it, 0..n, None, false).unwrap();
        let c = auto.cadrage.expect("le dessin rapporte son cadrage");
        let manuel = super::dessiner_cadre(&it, 0..n, Some(&c), false).unwrap();
        let cote = auto.viewbox[2].max(auto.viewbox[3]);
        for (a, m) in auto.reperes.iter().zip(&manuel.reperes) {
            let (ax, ay) = (a.x / auto.viewbox[2], a.y / auto.viewbox[3]);
            let (mx, my) = (m.x / manuel.viewbox[2], m.y / manuel.viewbox[3]);
            assert!(
                (ax - mx).abs() < 0.05 && (ay - my).abs() < 0.05,
                "{a:?} contre {m:?} (côté {cote})"
            );
        }
    }
}

// --- K1 : lieux ajoutés, clic --------------------------------------------

fn un_ajout(n: usize, nom: &str, lat: f64, lon: f64) -> LieuAjoute {
    LieuAjoute {
        id: format!("ajout:{n}"),
        nom: nom.into(),
        lat,
        lon,
    }
}

/// Un album sans photo située, ou d'un seul lieu, porte une carte dès que
/// l'auteur lui ajoute ce qui manque ; sans ajout, la raison est celle d'avant.
#[test]
fn des_lieux_ajoutes_font_une_carte() {
    let r = ReglagesCarte {
        ajoutes: vec![un_ajout(1, "Corte", 42.306, 9.151)],
        ..Default::default()
    };
    let deux = ReglagesCarte {
        ajoutes: vec![
            un_ajout(1, "Corte", 42.306, 9.151),
            un_ajout(2, "Calvi", 42.567, 8.757),
        ],
        ..Default::default()
    };
    let photo = itineraire::PhotoSituee {
        prise: chrono::NaiveDate::from_ymd_opt(2024, 5, 1)
            .unwrap()
            .and_hms_opt(12, 0, 0)
            .unwrap(),
        lat: 41.387,
        lon: 9.159,
    };
    let seul = Itineraire::depuis_photos_meme_seul(&[photo]);
    assert_eq!(seul.as_ref().unwrap().lieux.len(), 1);
    let rien = || Err(itineraire::Raison::AucunePhotoGeolocalisee);
    for (photos, reglages, attendu, raison) in [
        (rien(), &r, 1, "carte_vide.photos"),
        (rien(), &deux, 2, "carte_vide.photos"),
        (seul, &r, 2, "carte_vide.un_lieu"),
    ] {
        let s = Sources::avec(None, Some(photos), None);
        let i = s.infos(&SourceCarte::Photos, reglages, COTE_MM, None);
        assert_eq!(i.raison, None);
        assert_eq!(i.lieux.len(), attendu);
        assert!(i.lieux.last().unwrap().ajoute);
        assert!(i.lieux.iter().all(|l| l.sur_la_carte.is_some()));
        let vide = ReglagesCarte::default();
        let sans = s.infos(&SourceCarte::Photos, &vide, COTE_MM, None);
        assert_eq!(sans.raison, Some(raison));
    }
}

/// Un clic sur l'épingle d'un lieu rend sa position, aux trois niveaux.
#[test]
fn un_clic_rend_la_position_du_lieu_dessous() {
    for lieux in [
        vec![un_ajout(1, "a", 48.85, 2.35), un_ajout(2, "b", 48.95, 2.5)],
        vec![un_ajout(1, "a", 42.3, 9.15), un_ajout(2, "b", 41.4, 8.7)],
        vec![
            un_ajout(1, "a", 48.85, 2.35),
            un_ajout(2, "b", -33.8, 151.2),
        ],
    ] {
        let r = ReglagesCarte {
            ajoutes: lieux.clone(),
            ..Default::default()
        };
        let s = Sources::avec(None, None, None);
        let i = s.infos(&SourceCarte::Photos, &r, COTE_MM, None);
        for (l, a) in i.lieux.iter().zip(&lieux) {
            let i = s.infos(&SourceCarte::Photos, &r, COTE_MM, l.sur_la_carte);
            let p = i.position.unwrap();
            // Une fraction au millième près : une fraction de la carte.
            let tol = i.cadrage.unwrap().demi_km / 111.0 * 0.004;
            assert!((p.lat - a.lat).abs() < tol, "{p:?} contre {a:?}");
            assert!((p.lon - a.lon).abs() < tol * 2.0, "{p:?} contre {a:?}");
        }
    }
}

/// Le numéro d'un lieu ajouté est celui d'`ajouterLieu` (edits.ts), même sur un
/// `album.json` retouché à la main ; son nom perd les blancs de JavaScript.
#[test]
fn un_lieu_ajoute_a_le_numero_et_le_nom_de_l_editeur() {
    for (la, attendu) in [
        ("ajout:7", "ajout:8"),
        ("ajout:4294967295", "ajout:1"),
        ("ajout:+5", "ajout:1"),
        ("ajout:x", "ajout:1"),
    ] {
        let mut r = ReglagesCarte::default();
        r.ajoutes.push(LieuAjoute {
            id: la.into(),
            nom: String::new(),
            lat: 0.0,
            lon: 0.0,
        });
        let id = r.ajouter("\u{feff}Corte ", Position { lat: 1.0, lon: 1.0 });
        assert_eq!(id, attendu, "{la}");
        assert_eq!(r.ajoutes[1].nom, "Corte");
    }
}
