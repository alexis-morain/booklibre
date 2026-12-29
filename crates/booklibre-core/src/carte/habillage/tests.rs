//! Le titre, le cadre et l'échelle (K1).

use super::super::itineraire::{id_de_point, Lieu};
use super::super::reglages::rendre;
use super::super::{Dessin, Itineraire, Page, Palette, ReglagesCarte, Role, RoleTexte};
use super::longueur_ronde;

fn mesure(s: &str, pt: f64) -> f64 {
    s.chars().count() as f64 * pt * 0.5 * 25.4 / 72.0
}

fn corse(points: &[(&str, f64, f64)]) -> Itineraire {
    Itineraire {
        lieux: points
            .iter()
            .map(|&(nom, lat, lon)| Lieu {
                id: id_de_point(lat, lon),
                nom: nom.into(),
                lat,
                lon,
                photos: 3,
                debut: Default::default(),
                fin: None,
            })
            .collect(),
        des_photos: true,
        ..Default::default()
    }
}

const ILE: [(&str, f64, f64); 3] = [
    ("Calvi", 42.567, 8.757),
    ("Bastia", 42.703, 9.45),
    ("Bonifacio", 41.387, 9.159),
];

fn dessin(points: &[(&str, f64, f64)], r: &ReglagesCarte) -> Dessin {
    let page = Page {
        largeur_mm: 100.0,
        accent: None,
        mesure: &mesure,
        fonds: None,
    };
    rendre(&corse(points), 0..points.len(), r, &page).unwrap()
}

fn texte(d: &Dessin, role: RoleTexte) -> Vec<&super::super::Texte> {
    d.textes.iter().filter(|t| t.role == role).collect()
}

#[test]
fn les_longueurs_rondes_d_une_echelle() {
    assert_eq!(longueur_ronde(23.0), 20.0);
    assert_eq!(longueur_ronde(50.0), 50.0);
    assert_eq!(longueur_ronde(9.9), 5.0);
    assert_eq!(longueur_ronde(1.2), 1.0);
}

/// La barre a la longueur que son chiffre annonce, mesurée sur la carte : deux
/// lieux à la même latitude donnent la même échelle.
#[test]
fn l_echelle_dit_vrai() {
    let points = [("A", 42.0, 9.0), ("B", 42.0, 10.0)];
    let d = dessin(
        &points,
        &ReglagesCarte {
            echelle: true,
            ..Default::default()
        },
    );
    let km_par_mm = 111.195 * 42f64.to_radians().cos() / (d.reperes[1].x - d.reperes[0].x);
    let t = texte(&d, RoleTexte::Echelle);
    assert_eq!(t[0].texte, "0");
    let km: f64 = t[1]
        .texte
        .strip_suffix("\u{a0}km")
        .unwrap()
        .parse()
        .unwrap();
    let barre = d.calques.iter().rfind(|c| c.role == Role::Echelle).unwrap();
    let xs: Vec<f64> = barre
        .chemins
        .iter()
        .flat_map(|c| &c.segments)
        .filter_map(|s| match *s {
            crate::ornement::Segment::Vers { x, .. }
            | crate::ornement::Segment::Ligne { x, .. } => Some(x),
            _ => None,
        })
        .collect();
    let l =
        xs.iter().cloned().fold(f64::MIN, f64::max) - xs.iter().cloned().fold(f64::MAX, f64::min);
    assert!(
        (l * km_par_mm / km - 1.0).abs() < 0.01,
        "{l} mm pour {km} km"
    );
}

#[test]
fn une_carte_du_monde_n_a_pas_d_echelle() {
    let d = dessin(
        &[("Paris", 48.85, 2.35), ("Sydney", -33.8, 151.2)],
        &ReglagesCarte {
            echelle: true,
            ..Default::default()
        },
    );
    assert!(d.calque(Role::Echelle).is_none() && texte(&d, RoleTexte::Echelle).is_empty());
}

/// Le titre tient dans la carte quelle que soit sa longueur, le sous-titre
/// dessous et plus petit, et aucun nom de lieu ne passe dessus.
#[test]
fn le_titre_tient_dans_la_carte() {
    for titre in [
        "Corse",
        "Un titre bien plus long que la carte n'est large, et de loin",
    ] {
        let d = dessin(
            &ILE,
            &ReglagesCarte {
                titre: Some(titre.into()),
                sous_titre: Some("mai 2020".into()),
                ..Default::default()
            },
        );
        let k = 100.0 / d.viewbox[2];
        let t = texte(&d, RoleTexte::Titre)[0];
        let s = texte(&d, RoleTexte::SousTitre)[0];
        let l = mesure(&t.texte, t.corps_mm * k * 72.0 / 25.4) / k;
        assert!(t.x > 0.0 && t.x + l < d.viewbox[2], "{titre}");
        assert!(s.y > t.y && s.corps_mm < t.corps_mm);
    }
}

/// Le titre évite les épingles : une épingle en haut à gauche l'envoie ailleurs.
#[test]
fn le_titre_evite_les_epingles() {
    let r = ReglagesCarte {
        titre: Some("Corse".into()),
        ..Default::default()
    };
    let libre = dessin(&[("SO", 41.4, 8.6), ("NE", 43.0, 9.5)], &r);
    let t = texte(&libre, RoleTexte::Titre)[0];
    assert!(t.x < libre.viewbox[2] / 2.0 && t.y < libre.viewbox[3] / 2.0);
    let pris = dessin(&[("NO", 43.0, 8.6), ("SE", 41.4, 9.5)], &r);
    let t = texte(&pris, RoleTexte::Titre)[0];
    assert!(t.x > pris.viewbox[2] / 2.0, "à droite : {}", t.x);
}

/// Le cadre suit l'encre des noms, reste sous les épingles et dans la vue.
#[test]
fn le_cadre_est_a_l_encre_des_noms() {
    let d = dessin(
        &ILE,
        &ReglagesCarte {
            cadre: true,
            palette: Palette::Nuit,
            ..Default::default()
        },
    );
    let rang = |r: Role| d.calques.iter().position(|c| c.role == r).unwrap();
    assert!(rang(Role::Cadre) < rang(Role::Epingles));
    assert_eq!(d.calque(Role::Cadre).unwrap().encre, "#f1f5f9");
    let nu = dessin(
        &ILE,
        &ReglagesCarte {
            palette: Palette::Nuit,
            ..Default::default()
        },
    );
    assert_ne!(nu.empreinte(), d.empreinte());
}
