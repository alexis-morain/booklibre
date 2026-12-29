//! Les réglages du dessin et le seul chemin du rendu (C-s3a).

use super::super::epingles::RoleTexte;
use super::super::itineraire::{id_de_point, Lieu};
use super::super::{dessiner, Encres, Role};
use super::*;
use crate::carte::Segment;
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
        fonds: None,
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
            ..Default::default()
        },
    );
    lieux.insert(
        "JP:Kyoto@35.02,135.75".to_string(),
        ReglageLieu {
            masque: false,
            nom: Some("Kyōto".into()),
            ..Default::default()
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
        ajoutes: vec![LieuAjoute {
            id: "ajout:1".into(),
            nom: "Uji".into(),
            lat: 34.88,
            lon: 135.8,
        }],
        ordre: vec!["ajout:1".into()],
        titre: Some("Japon".into()),
        sous_titre: Some("mai 2024".into()),
        cadre: true,
        echelle: true,
        trajet: ReglageTrajet {
            courbe: true,
            pointille: Some(true),
            couleur: Some("#123456".into()),
            epaisseur_mm: Some(1.0),
        },
        fond: super::FondDeCarte::Detaille,
        relief: false,
        routes: false,
        villes: false,
        sommets: false,
        langue_fond: crate::langue::Langue::En,
    };
    let s = serde_json::to_string(&plein).unwrap();
    assert_eq!(serde_json::from_str::<ReglagesCarte>(&s).unwrap(), plein);
    assert!(s.contains("\"palette\":\"nuit\"") && s.contains("\"forme\":\"disque_numerote\""));
    // Un champ inconnu (une version plus récente) ne fait pas échouer la lecture.
    let futur: ReglagesCarte =
        serde_json::from_str(r#"{"palette":"sepia","jamais_vu":true}"#).unwrap();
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
            ..Default::default()
        },
    );
    lieux.insert(
        kyoto,
        ReglageLieu {
            masque: false,
            nom: Some("  Kyōto ".into()),
            ..Default::default()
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
                        ..Default::default()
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
            ..Default::default()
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

// --- K1 : lieux modifiables, trajet --------------------------------------

fn id(it: &Itineraire, nom: &str) -> String {
    it.lieux.iter().find(|l| l.nom == nom).unwrap().id.clone()
}

fn uji() -> LieuAjoute {
    LieuAjoute {
        id: "ajout:1".into(),
        nom: "Kanazawa".into(),
        lat: 36.56,
        lon: 136.65,
    }
}

fn avec_lieu(id: &str, r: ReglageLieu) -> ReglagesCarte {
    ReglagesCarte {
        lieux: BTreeMap::from([(id.to_string(), r)]),
        ..Default::default()
    }
}

fn noms_de(r: &ReglagesCarte, i: &Itineraire) -> Vec<String> {
    let (it, plage) = r.appliquer(i, 0..i.lieux.len());
    assert_eq!(plage, 0..it.lieux.len());
    it.lieux.iter().map(|l| l.nom.clone()).collect()
}

/// Un lieu ajouté suit ceux des photos ; l'ordre le range, et un lieu que
/// l'ordre ne nomme pas suit celui qui le précède naturellement.
#[test]
fn un_lieu_ajoute_se_range_ou_l_ordre_le_dit() {
    let j = japon();
    let mut r = ReglagesCarte {
        ajoutes: vec![uji()],
        ..Default::default()
    };
    assert_eq!(
        noms_de(&r, &j),
        ["Tokyo", "Kyoto", "Osaka", "Nara", "Kanazawa"]
    );
    r.ordre = vec![id(&j, "Osaka"), "ajout:1".into(), id(&j, "Tokyo")];
    assert_eq!(
        noms_de(&r, &j),
        ["Osaka", "Nara", "Kanazawa", "Tokyo", "Kyoto"]
    );
    // Un doublon et un inconnu ne comptent pas, un identifiant de photos non plus.
    r.ordre.push(id(&j, "Osaka"));
    r.ordre.push("ajout:99".into());
    r.ajoutes.push(LieuAjoute {
        id: id(&j, "Tokyo"),
        ..uji()
    });
    assert_eq!(
        noms_de(&r, &j),
        ["Osaka", "Nara", "Kanazawa", "Tokyo", "Kyoto"]
    );
}

/// L'ordre porte la numérotation et le trajet.
#[test]
fn l_ordre_porte_les_numeros_et_le_trajet() {
    let j = japon();
    let r = ReglagesCarte {
        forme: Forme::GoutteNumerotee,
        relier: Some(true),
        taille_mm: 2.0,
        ordre: vec![
            id(&j, "Nara"),
            id(&j, "Tokyo"),
            id(&j, "Kyoto"),
            id(&j, "Osaka"),
        ],
        ..Default::default()
    };
    let d = rendre(&j, 0..4, &r, &page()).unwrap();
    assert_eq!(
        d.epingles
            .iter()
            .map(|e| e.nom.as_str())
            .collect::<Vec<_>>(),
        ["Nara", "Tokyo", "Kyoto", "Osaka"]
    );
    let numeros: Vec<_> = d
        .textes
        .iter()
        .filter(|t| t.role == RoleTexte::Numero)
        .map(|t| t.texte.as_str())
        .collect();
    assert_eq!(numeros, ["1", "2", "3", "4"]);
    // Le premier point du trajet est Nara.
    let premier = d.calque(Role::Trace).unwrap().chemins[0].segments[0];
    let crate::ornement::Segment::Vers { x, y } = premier else {
        panic!("{premier:?}")
    };
    let e = &d.epingles[0];
    // Remonté d'une épaisseur, sous la pointe de la goutte.
    assert!(
        (x - e.x).abs() < 0.01 && (0.0..1.0).contains(&(e.y - y)),
        "{x},{y} contre {e:?}"
    );
}

/// Déplacer un lieu bouge son épingle ; retirer la position la rend.
#[test]
fn un_lieu_deplace_bouge_et_revient() {
    let j = japon();
    let r = avec_lieu(
        &id(&j, "Osaka"),
        ReglageLieu {
            position: Some(Position {
                lat: 34.0,
                lon: 131.0,
            }),
            ..Default::default()
        },
    );
    let (i, _) = r.appliquer(&j, 0..4);
    assert_eq!((i.lieux[2].lat, i.lieux[2].lon), (34.0, 131.0));
    let base = rendre(&j, 0..4, &ReglagesCarte::default(), &page()).unwrap();
    assert_ne!(
        rendre(&j, 0..4, &r, &page()).unwrap().empreinte(),
        base.empreinte()
    );
    // Le geste de retour vide le réglage, et la table avec lui.
    let mut rendu = r.clone();
    rendu.lieux.values_mut().for_each(|l| l.position = None);
    assert!(rendu.normalise().est_defaut());
}

/// **Un lieu que l'auteur a placé ou habillé n'est jamais fondu** : sa forme,
/// sa couleur et sa note ne se perdent dans aucun groupe.
#[test]
fn un_lieu_habille_ne_se_fond_dans_aucun_groupe() {
    let j = japon();
    let grosses = ReglagesCarte {
        taille_mm: 14.0,
        ..Default::default()
    };
    let base = rendre(&j, 0..4, &grosses, &page()).unwrap();
    assert!(base.epingles.len() < 4, "Osaka, Kyoto et Nara se touchent");
    let mut r = avec_lieu(
        &id(&j, "Nara"),
        ReglageLieu {
            forme: Some(Forme::Disque),
            couleur: Some("#2255AA".into()),
            taille_mm: Some(10.0),
            ..Default::default()
        },
    );
    r.taille_mm = grosses.taille_mm;
    let d = rendre(&j, 0..4, &r, &page()).unwrap();
    let nara = d.epingles.iter().find(|e| e.nom == "Nara").expect("seule");
    assert_eq!(nara.lieux, 1);
    let bleu = d
        .calques
        .iter()
        .find(|c| c.role == Role::Epingles && c.encre == "#2255aa")
        .expect("un calque à sa couleur");
    assert_eq!(bleu.chemins.len(), 1);
    // Dix millimètres à l'impression, sur une page de 150 mm.
    let xs: Vec<f64> = bleu.chemins[0]
        .segments
        .iter()
        .filter_map(|s| match *s {
            crate::ornement::Segment::Courbe { x, .. } => Some(x),
            _ => None,
        })
        .collect();
    let l =
        xs.iter().cloned().fold(f64::MIN, f64::max) - xs.iter().cloned().fold(f64::MAX, f64::min);
    assert!((l * 150.0 / d.viewbox[2] - 10.0).abs() < 0.01, "{l}");
    // Les autres gardent l'encre de la carte.
    assert!(d
        .calques
        .iter()
        .any(|c| c.role == Role::Epingles && c.encre == "#c0392b"));
}

/// Le numéro d'une épingle de couleur se lit sur elle, pas sur celle de la carte.
#[test]
fn le_numero_se_lit_sur_la_couleur_du_lieu() {
    let j = japon();
    let mut r = avec_lieu(
        &id(&j, "Tokyo"),
        ReglageLieu {
            couleur: Some("#ffe066".into()),
            ..Default::default()
        },
    );
    r.forme = Forme::DisqueNumerote;
    let d = rendre(&j, 0..4, &r, &page()).unwrap();
    let n: Vec<_> = d
        .textes
        .iter()
        .filter(|t| t.role == RoleTexte::Numero)
        .collect();
    assert_eq!(n[0].texte, "1");
    assert_ne!(n[0].encre, "#ffffff", "du blanc sur du jaune ne se lit pas");
    assert_eq!(n[1].encre, "#ffffff");
}

/// La note se pose sous le nom, plus petite ; à gauche, les deux s'alignent
/// sur l'épingle ; un côté choisi est tenu.
#[test]
fn la_note_suit_le_nom_du_cote_choisi() {
    let j = japon();
    let pose = |cote| {
        let r = avec_lieu(
            &id(&j, "Tokyo"),
            ReglageLieu {
                note: Some("arrivée".into()),
                cote,
                ..Default::default()
            },
        );
        let d = rendre(&j, 0..4, &r, &page()).unwrap();
        let t = |role, s: &str| {
            d.textes
                .iter()
                .find(|t| t.role == role && t.texte == s)
                .unwrap_or_else(|| panic!("{s} absent : {:?}", d.textes))
                .clone()
        };
        let e = d
            .epingles
            .iter()
            .find(|e| e.nom == "Tokyo")
            .unwrap()
            .clone();
        (t(RoleTexte::Nom, "Tokyo"), t(RoleTexte::Note, "arrivée"), e)
    };
    let (nom, note, e) = pose(Some(Cote::Gauche));
    assert!(note.y > nom.y && note.corps_mm < nom.corps_mm);
    assert!(nom.x < e.x && note.x < e.x);
    let (nom, _, e) = pose(Some(Cote::Dessous));
    assert!(nom.y > e.y);
    let (nom, _, e) = pose(Some(Cote::Dessus));
    assert!(nom.y < e.y);
    pose(None);
}

/// Un côté choisi tient même là où le moteur aurait tu le nom, et l'étiquette
/// reste dans la carte.
#[test]
fn un_cote_choisi_n_est_jamais_tu() {
    let j = japon();
    let long = "Un nom beaucoup trop long pour tenir à droite de Tokyo sans déborder";
    for cote in [Cote::Droite, Cote::Gauche, Cote::Dessus, Cote::Dessous] {
        let r = avec_lieu(
            &id(&j, "Tokyo"),
            ReglageLieu {
                nom: Some(long.into()),
                cote: Some(cote),
                ..Default::default()
            },
        );
        let d = rendre(&j, 0..4, &r, &page()).unwrap();
        let t = d.textes.iter().find(|t| t.texte == long).expect("posé");
        assert!(t.x >= 0.0, "{cote:?} : {}", t.x);
    }
}

/// Le trajet réglé : arc, pointillé, couleur, épaisseur ; rien de cela ne
/// touche une carte qui ne le demande pas.
#[test]
fn le_trajet_prend_ses_reglages() {
    let j = japon();
    let droit = ReglagesCarte {
        relier: Some(true),
        ..Default::default()
    };
    let d = rendre(&j, 0..4, &droit, &page()).unwrap();
    assert_eq!(d.calque(Role::Trace).unwrap().style, Role::Trace.style());
    let r = ReglagesCarte {
        trajet: ReglageTrajet {
            courbe: true,
            pointille: Some(true),
            couleur: Some("#113355".into()),
            epaisseur_mm: Some(1.2),
        },
        ..droit.clone()
    };
    let c = rendre(&j, 0..4, &r, &page()).unwrap();
    let t = c.calque(Role::Trace).unwrap();
    assert_eq!(t.encre, "#113355");
    let super::super::Style::Tracer {
        epaisseur_mm,
        pointille,
    } = t.style
    else {
        panic!()
    };
    assert!((epaisseur_mm * 150.0 / c.viewbox[2] - 1.2).abs() < 0.01);
    assert!(pointille.is_some());
    assert!(
        t.chemins[0].segments.len() > d.calque(Role::Trace).unwrap().chemins[0].segments.len() + 6
    );
    assert_eq!(
        c.calque(Role::Epingles).unwrap().encre,
        "#c0392b",
        "les épingles gardent la leur"
    );
    // Plein partout, vol compris.
    let mut loin = japon();
    loin.lieux[1].lat = -33.8;
    loin.lieux[1].lon = 151.2;
    let mut plein = droit;
    plein.trajet.pointille = Some(false);
    let v = rendre(&loin, 0..4, &plein, &page()).unwrap();
    for c in v
        .calques
        .iter()
        .filter(|c| matches!(c.role, Role::Trace | Role::Vol))
    {
        assert!(matches!(
            c.style,
            super::super::Style::Tracer {
                pointille: None,
                ..
            }
        ));
    }
}

/// Un arc se lit comme un arc : il ne casse qu'aux lieux, jamais entre deux.
#[test]
fn un_trajet_courbe_n_a_pas_d_angles() {
    let mut r = ReglagesCarte {
        relier: Some(true),
        ..Default::default()
    };
    r.trajet.courbe = true;
    let j = japon();
    let d = rendre(&j, 0..j.lieux.len(), &r, &page()).unwrap();
    let mut angles = 0;
    for c in &d.calque(Role::Trace).unwrap().chemins {
        let pts: Vec<(f64, f64)> = c
            .segments
            .iter()
            .filter_map(|s| match s {
                Segment::Vers { x, y } | Segment::Ligne { x, y } => Some((*x, *y)),
                _ => None,
            })
            .collect();
        angles += pts
            .windows(3)
            .filter(|w| {
                let (u, v) = (
                    (w[1].0 - w[0].0, w[1].1 - w[0].1),
                    (w[2].0 - w[1].0, w[2].1 - w[1].1),
                );
                let tourne = (u.0 * v.1 - u.1 * v.0).atan2(u.0 * v.0 + u.1 * v.1);
                // L'écart d'une corde à son arc, en mm.
                tourne.abs() * u.0.hypot(u.1).min(v.0.hypot(v.1)) / 8.0 > 0.05
            })
            .count();
    }
    assert!(angles <= j.lieux.len() - 2, "{angles} angles");
}

/// Un fichier réparé à la main : des nombres absurdes se bornent, rien ne panique.
#[test]
fn des_valeurs_absurdes_se_bornent() {
    let j = japon();
    for v in [f64::NAN, f64::INFINITY, -1e300, 1e300, 0.0] {
        let mut r = avec_lieu(
            &id(&j, "Tokyo"),
            ReglageLieu {
                position: Some(Position { lat: v, lon: v }),
                taille_mm: Some(v),
                couleur: Some("rouge".into()),
                note: Some("\n".into()),
                ..Default::default()
            },
        );
        r.ajoutes = vec![LieuAjoute {
            lat: v,
            lon: v,
            ..uji()
        }];
        r.relier = Some(true);
        r.trajet.epaisseur_mm = Some(v);
        r.trajet.courbe = true;
        r.trajet.couleur = Some("".into());
        r.titre = Some("x".repeat(400));
        r.cadre = true;
        r.echelle = true;
        for largeur in [1.0, 150.0] {
            let d = rendre(
                &j,
                0..4,
                &r,
                &Page {
                    largeur_mm: largeur,
                    ..page()
                },
            )
            .unwrap();
            assert!(
                d.points().all(|(x, y)| x.is_finite() && y.is_finite()),
                "{v}"
            );
            assert!(d
                .textes
                .iter()
                .all(|t| t.x.is_finite() && t.corps_mm.is_finite()));
        }
    }
}

/// La normalisation (la même que `edits.ts`) : ce qui ne dit rien disparaît,
/// et ce que l'auteur a réglé d'un lieu ajouté part avec lui.
#[test]
fn normaliser_retire_ce_qui_ne_dit_rien() {
    let vide = ReglageLieu {
        note: Some("  ".into()),
        ..Default::default()
    };
    let mut r = avec_lieu(
        "ajout:7",
        ReglageLieu {
            note: Some("x".into()),
            ..Default::default()
        },
    );
    r.lieux.insert("@1.00,2.00".into(), vide);
    r.ordre = vec!["ajout:7".into(), "@1.00,2.00".into(), "@1.00,2.00".into()];
    r.titre = Some(" ".into());
    r.sous_titre = Some(String::new());
    let n = r.normalise();
    assert!(n.lieux.is_empty(), "{:?}", n.lieux);
    assert_eq!(n.ordre, ["@1.00,2.00"]);
    assert!(n.titre.is_none() && n.sous_titre.is_none());
    let garde = ReglagesCarte {
        ajoutes: vec![uji(), uji()],
        ..avec_lieu(
            "ajout:1",
            ReglageLieu {
                cote: Some(Cote::Dessus),
                ..Default::default()
            },
        )
    }
    .normalise();
    assert_eq!(garde.ajoutes.len(), 1);
    assert_eq!(garde.lieux.len(), 1);
}

/// Une carte de voyage garde ses étapes : ni lieu ajouté, ni ordre, ni
/// position (son trajet vient de sa source).
#[test]
fn un_voyage_garde_ses_etapes() {
    let mut v = japon();
    v.des_photos = false;
    v.relie = true;
    let r = ReglagesCarte {
        ajoutes: vec![uji()],
        ordre: vec![id(&v, "Nara")],
        ..avec_lieu(
            &id(&v, "Osaka"),
            ReglageLieu {
                position: Some(Position { lat: 0.0, lon: 0.0 }),
                ..Default::default()
            },
        )
    };
    assert_eq!(noms_de(&r, &v), ["Tokyo", "Kyoto", "Osaka", "Nara"]);
}

/// Les segments du trajet, en mm de page.
fn traits(d: &Dessin, k: f64) -> Vec<((f64, f64), (f64, f64))> {
    d.calques
        .iter()
        .filter(|c| matches!(c.role, Role::Trace | Role::Vol))
        .flat_map(|c| &c.chemins)
        .flat_map(|c| {
            let pts: Vec<_> = c
                .segments
                .iter()
                .filter_map(|s| match *s {
                    Segment::Vers { x, y } | Segment::Ligne { x, y } => Some((x * k, y * k)),
                    _ => None,
                })
                .collect();
            pts.windows(2).map(|w| (w[0], w[1])).collect::<Vec<_>>()
        })
        .collect()
}

/// Le trajet passe-t-il sur ce texte ? Le segment s'échantillonne tous les
/// dixièmes de millimètre : le test ne reprend pas le calcul du moteur.
fn barre(d: &Dessin, texte: &str) -> bool {
    let k = 150.0 / d.viewbox[2];
    let t = d
        .textes
        .iter()
        .find(|t| t.texte == texte)
        .unwrap_or_else(|| panic!("{texte} tu : {:?}", d.textes));
    let corps = t.corps_mm * k;
    let (x0, y1) = (t.x * k, t.y * k);
    let (x1, y0) = (x0 + mesure(texte, corps * 72.0 / 25.4), y1 - corps * 0.75);
    traits(d, k).iter().any(|&(a, b)| {
        let n = ((b.0 - a.0).hypot(b.1 - a.1) * 10.0).ceil() as usize;
        (0..=n).any(|i| {
            let u = i as f64 / n.max(1) as f64;
            let (x, y) = (a.0 + (b.0 - a.0) * u, a.1 + (b.1 - a.1) * u);
            x > x0 && x < x1 && y > y0 && y < y1
        })
    })
}

fn reliee() -> ReglagesCarte {
    ReglagesCarte {
        relier: Some(true),
        forme: Forme::Disque,
        ..Default::default()
    }
}

/// Un nom posé sans qu'on ait choisi son côté laisse le trajet libre, sur une
/// carte qui porte un réglage K1 ; une carte d'avant garde son dessin (R4).
#[test]
fn un_nom_evite_le_trajet() {
    let j = it(&[("Ouest", 45.0, 5.0, 3), ("Est", 45.0, 8.0, 2)], true);
    let avant = rendre(&j, 0..2, &reliee(), &page()).unwrap();
    assert!(barre(&avant, "Ouest"), "la carte d'avant ne bouge pas");

    let k1 = ReglagesCarte {
        cadre: true,
        ..reliee()
    };
    let d = rendre(&j, 0..2, &k1, &page()).unwrap();
    assert!(!barre(&d, "Ouest") && !barre(&d, "Est"));

    // La note aussi.
    let mut r = avec_lieu(
        &id(&j, "Ouest"),
        ReglageLieu {
            note: Some("le départ du voyage".into()),
            ..Default::default()
        },
    );
    r.relier = Some(true);
    r.forme = Forme::Disque;
    let d = rendre(&j, 0..2, &r, &page()).unwrap();
    assert!(!barre(&d, "Ouest") && !barre(&d, "le départ du voyage"));
}

/// Barré des quatre côtés, un nom reste sur la carte.
#[test]
fn un_nom_cerne_par_le_trajet_n_est_pas_tu() {
    let nom = "Un nom assez long pour être barré";
    let j = it(
        &[
            ("A", 45.0, 4.0, 1),
            (nom, 45.0, 6.0, 9),
            ("B", 45.0, 8.0, 1),
            ("C", 45.113, 8.0, 1),
            ("D", 45.113, 4.0, 1),
            ("E", 44.887, 4.0, 1),
            ("F", 44.887, 8.0, 1),
        ],
        true,
    );
    let r = ReglagesCarte {
        cadre: true,
        ..reliee()
    };
    let d = rendre(&j, 0..7, &r, &page()).unwrap();
    assert!(barre(&d, nom), "le cas doit être celui d'un nom cerné");
}

/// Le bout du trajet reste sous l'épingle : rien ne dépasse de sa pointe.
#[test]
fn le_trajet_ne_depasse_pas_de_la_pointe() {
    // Le lieu du bas : le trajet y arrive d'en haut, des deux côtés.
    let j = it(
        &[
            ("A", 46.0, 5.0, 3),
            ("Bas", 45.0, 6.0, 2),
            ("C", 46.0, 7.0, 1),
        ],
        true,
    );
    let depasse = |r: &ReglagesCarte| {
        let d = rendre(&j, 0..3, r, &page()).unwrap();
        let k = 150.0 / d.viewbox[2];
        let pointe = d.epingles.iter().find(|e| e.nom == "Bas").unwrap().y * k;
        let super::super::Style::Tracer { epaisseur_mm, .. } = d.calque(Role::Trace).unwrap().style
        else {
            panic!()
        };
        let bas = traits(&d, k)
            .iter()
            .flat_map(|(a, b)| [a.1, b.1])
            .fold(f64::MIN, f64::max);
        bas + epaisseur_mm * k / 2.0 - pointe
    };
    let mut r = ReglagesCarte {
        relier: Some(true),
        ..Default::default()
    };
    assert!(depasse(&r) > 0.1, "la carte d'avant ne bouge pas");
    for (courbe, epaisseur_mm) in [(false, None), (true, None), (true, Some(2.0))] {
        r.trajet = ReglageTrajet {
            courbe,
            pointille: Some(true),
            epaisseur_mm,
            ..Default::default()
        };
        let d = depasse(&r);
        assert!(d < 0.0, "{courbe} {epaisseur_mm:?} : {d}");
    }
}
