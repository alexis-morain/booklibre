use super::super::releve::tests::{dessin, reglages, reponse, truque, Dossier};
use super::super::tuile::tests::{couche_d_essai, couche_de_noms};
use super::super::{dessin_d_une_carte, releve, FondDeCarte, Itineraire};
use super::*;
use std::time::Duration;

fn corse() -> ReglagesCarte {
    reglages(42.16, 9.08, 112.0)
}

/// Douze villes serrées, quatre sommets et une mer par tuile, partout.
fn tuile_chargee(url: &str) -> Vec<u8> {
    let ou: Vec<&str> = url.trim_end_matches(".pbf").rsplit('/').take(2).collect();
    let ou = format!("{} {}", ou[1], ou[0]);
    let villes: Vec<_> = (0..12)
        .map(|i| (format!("Bourg {i} {ou}"), format!("Town {i} {ou}"), i))
        .collect();
    let villes: Vec<_> = villes
        .iter()
        .map(|(fr, en, i)| {
            let a = vec![
                ("class", if *i == 0 { "city" } else { "village" }),
                ("name:fr", fr.as_str()),
                ("name:en", en.as_str()),
            ];
            ((300 * i, (i * 977) % 4096), a)
        })
        .collect();
    let cimes: Vec<_> = (0..4).map(|i| format!("Pic {i} {ou}")).collect();
    let cimes: Vec<_> = cimes
        .iter()
        .enumerate()
        .map(|(i, n)| {
            let a = vec![("class", "peak"), ("name", n.as_str()), ("ele", "2706")];
            ((900 * i as i64 + 200, 2000), a)
        })
        .collect();
    let mer = format!("Mer {ou}/Mare {ou}");
    let mer = vec![((3000, 3000), vec![("class", "sea"), ("name", mer.as_str())])];
    [
        couche_d_essai(
            "transportation",
            &[(2, "primary", vec![vec![(0, 4096), (4096, 0)]])],
        ),
        noms_en("place", &villes),
        noms_en("mountain_peak", &cimes),
        noms_en("water_name", &mer),
    ]
    .concat()
}

type Point<'a> = ((i64, i64), Vec<(&'a str, &'a str)>);

fn noms_en(couche: &str, p: &[Point]) -> Vec<u8> {
    let p: Vec<_> = p.iter().map(|(ou, a)| (*ou, a.as_slice())).collect();
    couche_de_noms(couche, &p)
}

fn album() -> Dossier {
    let dir = Dossier::neuf();
    let t = truque(|url| {
        url.ends_with(".pbf")
            .then(|| reponse(200, tuile_chargee(url)))
    });
    let d = dessin(&corse(), None);
    releve::telecharger(dir.path(), &d, &t, Duration::ZERO, &|_, _| true).unwrap();
    dir
}

fn a_la_largeur(r: &ReglagesCarte, dir: &Dossier, mm: f64) -> Dessin {
    let vide = Itineraire {
        des_photos: true,
        ..Default::default()
    };
    let fonds = dir.path().join(releve::DOSSIER);
    dessin_d_une_carte(&vide, 0..0, r, mm, None, Some(&fonds)).unwrap()
}

fn json_de(d: &Dessin) -> String {
    serde_json::to_string(&d.calques).unwrap()
}

fn de(d: &Dessin, role: RoleTexte) -> Vec<&Texte> {
    d.textes.iter().filter(|t| t.role == role).collect()
}

/// La règle de la session : aucun nom n'en touche un autre, ni une épingle, ni
/// le bord, à toutes les tailles de carte.
#[test]
fn aucun_nom_n_en_touche_un_autre() {
    let dir = album();
    for mm in [50.0, 90.0, 150.0, 300.0] {
        let r = ReglagesCarte {
            titre: Some("La Corse".into()),
            sous_titre: Some("Août 2026".into()),
            echelle: true,
            cadre: true,
            ..corse()
        };
        let d = a_la_largeur(&r, &dir, mm);
        assert_eq!(d.fond_refus, None);
        assert!(de(&d, RoleTexte::Ville).len() > 1, "{mm}");
        let mesure = |t: &str, pt: f64| crate::font::text_width_mm(t, pt);
        let page = Page {
            largeur_mm: mm,
            accent: None,
            mesure: &mesure,
            fonds: None,
        };
        let k = mm / d.viewbox[2];
        let boites: Vec<_> = d
            .textes
            .iter()
            .map(|t| (&t.texte, place_de(t, k, &page)))
            .collect();
        for (i, (a, qa)) in boites.iter().enumerate() {
            for (b, qb) in &boites[..i] {
                assert!(!se_touchent(*qa, *qb), "{mm} : {a} / {b}");
            }
        }
        let fond = d.textes.iter().zip(&boites).filter(|(t, _)| {
            matches!(
                t.role,
                RoleTexte::Ville | RoleTexte::Sommet | RoleTexte::Mer
            )
        });
        for (_, (nom, q)) in fond {
            assert!(dedans(*q, mm, d.viewbox[3] * k, 1.0), "{mm} : {nom}");
            for e in &d.epingles {
                let p = boite(Forme::Goutte, e.x * k, e.y * k, r.taille_mm / 2.0);
                assert!(!se_touchent(*q, p), "{mm} : {nom} sur une épingle");
            }
        }
    }
}

#[test]
fn les_noms_du_fond_ne_deplacent_rien_de_l_auteur() {
    let dir = album();
    let avec = dessin(&corse(), Some(dir.path()));
    let sans = dessin(
        &ReglagesCarte {
            villes: false,
            sommets: false,
            ..corse()
        },
        Some(dir.path()),
    );
    let n = sans.textes.len();
    assert!(avec.textes.len() > n);
    assert_eq!(avec.textes[..n], sans.textes[..]);
    assert_eq!(avec.raster, sans.raster);
    assert_eq!(avec.noms_tus, sans.noms_tus);
}

#[test]
fn chaque_bascule_ote_ce_qu_elle_nomme() {
    let dir = album();
    let voir = |r: &ReglagesCarte| {
        let d = dessin(r, Some(dir.path()));
        let v = [RoleTexte::Ville, RoleTexte::Sommet, RoleTexte::Mer].map(|x| de(&d, x).len());
        (v, d)
    };
    let (tout, plein) = voir(&corse());
    assert!(tout.iter().all(|n| *n > 0), "{tout:?}");
    let (v, _) = voir(&ReglagesCarte {
        villes: false,
        ..corse()
    });
    assert!(v[0] == 0 && v[1] > 0 && v[2] == 0);
    let (v, _) = voir(&ReglagesCarte {
        sommets: false,
        ..corse()
    });
    assert!(v[0] > 0 && v[1] == 0);
    let (_, plat) = voir(&ReglagesCarte {
        relief: false,
        ..corse()
    });
    assert_ne!(plat.raster, plein.raster);
    assert_eq!(json_de(&plat), json_de(&plein));
    let (_, sans) = voir(&ReglagesCarte {
        routes: false,
        ..corse()
    });
    assert_eq!(sans.raster, plein.raster);
    assert!(sans.calques.len() < plein.calques.len());
    // Sur le fond embarqué, aucune ne change rien.
    let simple = |r: ReglagesCarte| {
        let r = ReglagesCarte {
            fond: FondDeCarte::Embarque,
            ..r
        };
        serde_json::to_string(&dessin(&r, Some(dir.path()))).unwrap()
    };
    assert_eq!(
        simple(corse()),
        simple(ReglagesCarte {
            relief: false,
            routes: false,
            villes: false,
            sommets: false,
            langue_fond: Langue::En,
            ..corse()
        })
    );
    assert!(!simple(corse()).contains("halo"));
}

#[test]
fn un_nom_suit_sa_langue_et_un_nom_double_n_en_garde_qu_un() {
    let dir = album();
    let fr = dessin(&corse(), Some(dir.path()));
    let en = dessin(
        &ReglagesCarte {
            langue_fond: Langue::En,
            ..corse()
        },
        Some(dir.path()),
    );
    let tous = |d: &Dessin, s: &str| {
        de(d, RoleTexte::Ville)
            .iter()
            .all(|t| t.texte.starts_with(s) && t.halo.is_some())
    };
    assert!(tous(&fr, "Bourg ") && tous(&en, "Town "));
    assert!(de(&fr, RoleTexte::Mer)
        .iter()
        .all(|t| t.texte.starts_with("Mer ") && !t.texte.contains('/') && t.halo.is_none()));
    assert!(de(&fr, RoleTexte::Sommet)[0]
        .texte
        .ends_with("\u{a0}2706\u{a0}m"));
    assert_eq!(choisir(&["", "京都市", "Kyoto"]).as_deref(), Some("Kyoto"));
    assert_eq!(choisir(&["京都市", ""]), None);
    assert_eq!(choisir(&["île d’Or"]).as_deref(), Some("Île d’Or"));
    assert_eq!(choisir(&["Terranoa/Olbia"]).as_deref(), Some("Terranoa"));
    assert_eq!(choisir(&["a".repeat(200).as_str()]), None);
}

/// Une ville nommée par l'auteur ne s'écrit pas deux fois.
#[test]
fn une_ville_de_l_auteur_disparait_du_fond() {
    let dir = album();
    let mut r = corse();
    r.taille_mm = 2.0;
    let d = dessin(&r, Some(dir.path()));
    let vue = d.viewbox;
    let p = &d.epingles[0];
    let k = 150.0 / vue[2];
    for c in d.calques.iter().filter(|c| c.role == Role::Detail) {
        assert!(c.encre_choisie);
    }
    let nom = de(&d, RoleTexte::Ville)[0].texte.clone();
    r.ajoutes[0].nom = nom.clone();
    let d = dessin(&r, Some(dir.path()));
    assert!(de(&d, RoleTexte::Ville).iter().all(|t| t.texte != nom));
    assert!(p.x * k > 0.0);
}
