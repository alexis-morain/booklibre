//! Les réglages du dessin et le seul chemin du rendu (C-s3a).

use super::super::epingles::RoleTexte;
use super::super::itineraire::{id_de_point, Lieu};
use super::super::{dessiner, Encres, Role};
use super::*;
use chrono::{DateTime, Utc};

fn t0() -> DateTime<Utc> {
    DateTime::parse_from_rfc3339("2024-05-01T12:00:00Z")
        .unwrap()
        .with_timezone(&Utc)
}

fn it(l: &[(&str, f64, f64, usize)], des_photos: bool) -> Itineraire {
    Itineraire {
        lieux: l
            .iter()
            .enumerate()
            .map(|(i, &(nom, lat, lon, photos))| Lieu {
                id: id_de_point(lat, lon),
                nom: nom.into(),
                lat,
                lon,
                photos,
                debut: t0() + chrono::Duration::days(i as i64),
                fin: None,
            })
            .collect(),
        des_photos,
        ..Default::default()
    }
}

fn japon() -> Itineraire {
    it(
        &[
            ("Tokyo", 35.680, 139.760, 40),
            ("Kyoto", 35.011, 135.768, 30),
            ("Osaka", 34.694, 135.502, 20),
            ("Nara", 34.685, 135.805, 8),
        ],
        true,
    )
}

fn mesure(s: &str, pt: f64) -> f64 {
    s.chars().count() as f64 * pt * 0.5 * 25.4 / 72.0
}

fn page() -> Page<'static> {
    Page {
        largeur_mm: 150.0,
        accent: None,
        mesure: &mesure,
    }
}

fn json(d: &Dessin) -> String {
    serde_json::to_string(d).unwrap()
}

#[test]
fn les_reglages_par_defaut_s_ecrivent_vides_et_se_relisent() {
    let r = ReglagesCarte::default();
    assert_eq!(serde_json::to_string(&r).unwrap(), "{}");
    let lu: ReglagesCarte = serde_json::from_str("{}").unwrap();
    assert_eq!(lu, r);
    assert!(lu.noms, "les noms sont là par défaut");

    let mut lieux = BTreeMap::new();
    lieux.insert(
        "@35.68,139.76".to_string(),
        ReglageLieu {
            masque: true,
            nom: None,
        },
    );
    lieux.insert(
        "JP:Kyoto@35.02,135.75".to_string(),
        ReglageLieu {
            masque: false,
            nom: Some("Kyōto".into()),
        },
    );
    let plein = ReglagesCarte {
        palette: Palette::Nuit,
        forme: Forme::DisqueNumerote,
        taille_mm: 9.0,
        couleur_epingle: Some("#ffe066".into()),
        noms: false,
        relier: Some(true),
        cadrage: Some(Cadrage {
            lat: 35.0,
            lon: 135.7,
            demi_km: 40.0,
        }),
        lieux,
    };
    let s = serde_json::to_string(&plein).unwrap();
    assert_eq!(serde_json::from_str::<ReglagesCarte>(&s).unwrap(), plein);
    assert!(s.contains("\"palette\":\"nuit\"") && s.contains("\"forme\":\"disque_numerote\""));
    // Un champ inconnu (une version plus récente) ne fait pas échouer la lecture.
    let futur: ReglagesCarte =
        serde_json::from_str(r#"{"palette":"sepia","relief":true}"#).unwrap();
    assert_eq!(futur.palette, Palette::Sepia);
}

/// **Réglages par défaut : le dessin d'avant**, voyage (repères) comme photos
/// (épingles), au caractère près du JSON que l'écran lit.
#[test]
fn par_defaut_le_rendu_est_celui_d_avant() {
    let mut voyage = japon();
    voyage.des_photos = false;
    voyage.relie = true;
    let r = ReglagesCarte::default();
    let avant = dessiner(&voyage, 0..4).unwrap().pour_le_rendu();
    assert_eq!(
        json(&rendre(&voyage, 0..4, &r, &page()).unwrap()),
        json(&avant)
    );

    let photos = japon();
    let avant = dessiner(&photos, 0..4).unwrap().avec_epingles(
        &photos,
        150.0,
        &ReglagesEpingles::default(),
        &mesure,
    );
    assert_eq!(
        json(&rendre(&photos, 0..4, &r, &page()).unwrap()),
        json(&avant)
    );
}

/// Une palette repeint chaque calque et chaque texte depuis sa table, et Nuit
/// pose sa mer sous tout le reste, sur toute la vue.
#[test]
fn la_palette_repeint_tout_et_nuit_pose_sa_mer_dessous() {
    let r = ReglagesCarte {
        palette: Palette::Nuit,
        ..Default::default()
    };
    let d = rendre(&japon(), 0..4, &r, &page()).unwrap();
    let e = Palette::Nuit.encres(None);
    assert_eq!(d.calques[0].role, Role::Fond);
    assert_eq!(d.calques[0].encre, "#14213d");
    let [_, _, w, h] = d.viewbox;
    let points: Vec<_> = d.calques[0].chemins[0]
        .segments
        .iter()
        .filter_map(|s| match *s {
            crate::ornement::Segment::Vers { x, y } | crate::ornement::Segment::Ligne { x, y } => {
                Some((x, y))
            }
            _ => None,
        })
        .collect();
    assert_eq!(points, vec![(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)]);
    for c in &d.calques {
        assert_eq!(c.encre, e.encre(c.role), "{:?}", c.role);
    }
    assert!(!d.textes.is_empty());
    for t in &d.textes {
        assert_eq!(t.encre, e.texte(t.role));
    }
    // La géométrie ne bouge pas : seule l'encre change.
    let papier = rendre(&japon(), 0..4, &ReglagesCarte::default(), &page()).unwrap();
    let mut sans_fond = d.clone();
    sans_fond.calques.remove(0);
    assert_eq!(sans_fond.empreinte(), papier.empreinte());
    assert_ne!(
        d.empreinte(),
        papier.empreinte(),
        "la mer est dans l'empreinte"
    );
}

/// La palette Thème suit la couleur de couverture de l'album.
#[test]
fn la_palette_theme_suit_l_accent_de_la_page() {
    let r = ReglagesCarte {
        palette: Palette::Theme,
        ..Default::default()
    };
    let bleu = crate::couleur::parse("#1f5f8b").unwrap();
    let d = rendre(
        &japon(),
        0..4,
        &r,
        &Page {
            accent: Some(bleu),
            ..page()
        },
    )
    .unwrap();
    let e = Palette::Theme.encres(Some(bleu));
    assert_eq!(d.calque(Role::Terre).unwrap().encre, e.terre);
    assert_eq!(d.calque(Role::Epingles).unwrap().encre, e.epingles);
    assert_ne!(e, Encres::papier());
}

#[test]
fn forme_taille_couleur_et_noms_se_reglent() {
    let base = rendre(&japon(), 0..4, &ReglagesCarte::default(), &page()).unwrap();
    let r = ReglagesCarte {
        forme: Forme::DisqueNumerote,
        couleur_epingle: Some("#ffe066".into()),
        noms: false,
        ..Default::default()
    };
    let d = rendre(&japon(), 0..4, &r, &page()).unwrap();
    assert_eq!(d.calque(Role::Epingles).unwrap().encre, "#ffe066");
    assert!(d.textes.iter().all(|t| t.role == RoleTexte::Numero));
    assert!(
        d.textes.iter().all(|t| t.encre == "#1a1a1a"),
        "un numéro noir sur une épingle claire"
    );
    assert!(base.textes.iter().any(|t| t.role == RoleTexte::Nom));
    // La taille est bornée : un fichier réparé à la main ne fait pas d'épingle
    // de deux mètres.
    for (demande, attendu) in [
        (0.0, TAILLE_MIN_MM),
        (500.0, TAILLE_MAX_MM),
        (f64::NAN, TAILLE_MM),
    ] {
        let r = ReglagesCarte {
            taille_mm: demande,
            ..Default::default()
        };
        assert_eq!(r.epingles().diametre_mm, attendu);
    }
}

#[test]
fn relier_ajoute_le_trait_aux_photos_et_l_ote_au_voyage() {
    let oui = ReglagesCarte {
        relier: Some(true),
        ..Default::default()
    };
    let d = rendre(&japon(), 0..4, &oui, &page()).unwrap();
    assert!(d.calque(Role::Trace).is_some() || d.calque(Role::Vol).is_some());
    let bleue = ReglagesCarte {
        couleur_epingle: Some("#123456".into()),
        ..oui
    };
    let d = rendre(&japon(), 0..4, &bleue, &page()).unwrap();
    for role in [Role::Trace, Role::Vol, Role::Epingles] {
        if let Some(c) = d.calque(role) {
            assert_eq!(c.encre, "#123456", "{role:?}");
        }
    }
    let sans = rendre(&japon(), 0..4, &ReglagesCarte::default(), &page()).unwrap();
    assert!(sans.calque(Role::Trace).is_none() && sans.calque(Role::Vol).is_none());

    let mut voyage = japon();
    voyage.des_photos = false;
    voyage.relie = true;
    let non = ReglagesCarte {
        relier: Some(false),
        ..Default::default()
    };
    let d = rendre(&voyage, 0..4, &non, &page()).unwrap();
    assert!(d.calque(Role::Trace).is_none() && d.calque(Role::Vol).is_none());
}

/// Un lieu masqué n'a ni épingle ni nom, et sort du cadrage : Tokyo masqué, la
/// carte se resserre sur le Kansai. Un lieu renommé porte son nouveau nom.
#[test]
fn un_lieu_masque_disparait_et_un_lieu_renomme_change_de_nom() {
    let j = japon();
    let tokyo = j.lieux[0].id.clone();
    let kyoto = j.lieux[1].id.clone();
    let mut lieux = BTreeMap::new();
    lieux.insert(
        tokyo,
        ReglageLieu {
            masque: true,
            nom: None,
        },
    );
    lieux.insert(
        kyoto,
        ReglageLieu {
            masque: false,
            nom: Some("  Kyōto ".into()),
        },
    );
    let r = ReglagesCarte {
        lieux,
        ..Default::default()
    };
    let avant = rendre(&j, 0..4, &ReglagesCarte::default(), &page()).unwrap();
    let d = rendre(&j, 0..4, &r, &page()).unwrap();
    let noms: Vec<&str> = d.epingles.iter().map(|e| e.nom.as_str()).collect();
    assert!(!noms.contains(&"Tokyo"), "{noms:?}");
    assert!(d.textes.iter().all(|t| !t.texte.contains("Tokyo")));
    assert!(
        d.textes.iter().any(|t| t.texte.starts_with("Kyōto")),
        "{:?}",
        d.textes
    );
    assert_eq!(d.reperes.len(), 3);
    assert_eq!(
        (avant.niveau, d.niveau),
        (Niveau::Region, Niveau::Ville),
        "le cadrage se resserre"
    );
    // Tout masquer : rien à dessiner, une erreur nommée.
    let tout = ReglagesCarte {
        lieux: j
            .lieux
            .iter()
            .map(|l| {
                (
                    l.id.clone(),
                    ReglageLieu {
                        masque: true,
                        nom: None,
                    },
                )
            })
            .collect(),
        ..Default::default()
    };
    assert_eq!(
        rendre(&j, 0..4, &tout, &page()).unwrap_err(),
        Erreur::PlageVide
    );
}

/// Masquer une étape d'un voyage : ses trajets partent avec elle, les autres
/// gardent leurs bouts, renumérotés.
#[test]
fn masquer_une_etape_renumerote_les_trajets() {
    let mut v = japon();
    v.des_photos = false;
    v.relie = true;
    let seg = |de: usize, a: usize| crate::voyage::Segment {
        mode: Some("car".into()),
        de: Some(de),
        a: Some(a),
        polyligne: Vec::new(),
    };
    v.trajets = vec![seg(0, 1), seg(1, 2), seg(2, 3)];
    let mut lieux = BTreeMap::new();
    lieux.insert(
        v.lieux[1].id.clone(),
        ReglageLieu {
            masque: true,
            nom: None,
        },
    );
    let r = ReglagesCarte {
        lieux,
        ..Default::default()
    };
    let (sortie, plage) = r.appliquer(&v, 1..4);
    assert_eq!(plage, 1..3);
    assert_eq!(sortie.lieux.len(), 3);
    let bouts: Vec<_> = sortie.trajets.iter().map(|t| (t.de, t.a)).collect();
    assert_eq!(bouts, vec![(Some(1), Some(2))]);
    // Sans rien à changer, l'itinéraire d'entrée lui-même.
    let (meme, p) = ReglagesCarte::default().appliquer(&v, 0..4);
    assert!(matches!(meme, Cow::Borrowed(_)));
    assert_eq!(p, 0..4);
}

/// Un cadrage à la main : centré sur Kyoto à 20 km, une carte de ville, au
/// rapport du cadrage automatique ; Tokyo, hors du cadre, n'a pas d'épingle.
#[test]
fn le_cadrage_manuel_choisit_centre_niveau_et_lieux() {
    let j = japon();
    let auto = rendre(&j, 0..4, &ReglagesCarte::default(), &page()).unwrap();
    let r = ReglagesCarte {
        cadrage: Some(Cadrage {
            lat: 35.011,
            lon: 135.768,
            demi_km: 20.0,
        }),
        noms: false,
        ..Default::default()
    };
    let d = rendre(&j, 0..4, &r, &page()).unwrap();
    assert_eq!(d.niveau, Niveau::Ville);
    assert!(
        (d.rapport() - auto.rapport()).abs() < 1e-2,
        "{} contre {}",
        d.rapport(),
        auto.rapport()
    );
    assert_eq!(d.reperes.len(), 1, "Kyoto seul : {:?}", d.reperes);
    assert_eq!(d.reperes[0].etape, 1);
    // Kyoto est au centre.
    let (cx, cy) = (d.viewbox[2] / 2.0, d.viewbox[3] / 2.0);
    assert!((d.reperes[0].x - cx).abs() < 0.5 && (d.reperes[0].y - cy).abs() < 0.5);
    assert_eq!(d.epingles.len(), 1);
    // Plus large, une région ; plus large encore, le monde.
    for (demi, niveau) in [(300.0, Niveau::Region), (5000.0, Niveau::Monde)] {
        let r = ReglagesCarte {
            cadrage: Some(Cadrage {
                lat: 35.0,
                lon: 137.0,
                demi_km: demi,
            }),
            ..Default::default()
        };
        assert_eq!(rendre(&j, 0..4, &r, &page()).unwrap().niveau, niveau);
    }
}
