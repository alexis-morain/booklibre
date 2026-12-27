//! La table des palettes (C-s3a).

use super::*;
use crate::couleur::{contraste, parse, CONTRASTE_MIN};

/// Les accents qu'une palette Thème rencontre : les couvertures des cinq
/// thèmes livrés, plus les extrêmes.
fn accents() -> Vec<[f64; 3]> {
    let mut a: Vec<[f64; 3]> = crate::theme::themes()
        .iter()
        .filter_map(|t| t.couverture_fond.as_deref().and_then(parse))
        .collect();
    assert!(a.len() >= 5, "les thèmes livrés ont une couverture");
    a.extend([[0.0; 3], [1.0; 3], [1.0, 1.0, 0.0], [0.0, 0.0, 1.0]]);
    a
}

fn toutes_les_tables() -> Vec<(String, Encres)> {
    let mut v: Vec<(String, Encres)> = Palette::TOUTES
        .iter()
        .map(|p| (format!("{p:?}"), p.encres(None)))
        .collect();
    for a in accents() {
        v.push((format!("Theme {}", hex(a)), Palette::Theme.encres(Some(a))));
    }
    v
}

/// **Papier est la carte d'avant** : les encres de P-s4 et de C-s2 au
/// caractère près, et aucun fond. C'est ce qui tient les PDF des cartes de
/// voyage identiques à l'octet.
#[test]
fn papier_est_la_carte_d_avant() {
    let e = Palette::Papier.encres(None);
    assert_eq!(Palette::default(), Palette::Papier);
    assert_eq!(e.fond, None);
    for (role, attendue) in [
        (Role::Terre, "#f1ead8"),
        (Role::Lacs, "#cfe3ee"),
        (Role::Rivieres, "#8fb4cc"),
        (Role::Frontieres, "#b9a98f"),
        (Role::Cotes, "#6b7f8c"),
        (Role::Trace, "#c0392b"),
        (Role::Vol, "#c0392b"),
        (Role::Reperes, "#c0392b"),
        (Role::Epingles, "#c0392b"),
    ] {
        assert_eq!(e.encre(role), attendue, "{role:?}");
        assert_eq!(Palette::Papier.encre(role), attendue);
    }
    assert_eq!(e.texte(RoleTexte::Nom), "#2f2a24");
    assert_eq!(e.texte(RoleTexte::Numero), "#ffffff");
}

#[test]
fn chaque_encre_est_un_hexadecimal_lisible() {
    for (nom, e) in toutes_les_tables() {
        for s in [
            &e.terre,
            &e.lacs,
            &e.rivieres,
            &e.frontieres,
            &e.cotes,
            &e.trace,
            &e.epingles,
            &e.nom,
            &e.numero,
        ] {
            assert!(parse(s).is_some(), "{nom} : {s}");
        }
        if let Some(f) = &e.fond {
            assert!(parse(f).is_some(), "{nom} : fond {f}");
        }
    }
}

/// Un nom se lit sur la terre et sur la mer (le fond, ou le blanc de la
/// page) ; un numéro sur son épingle ; une épingle se voit sur la terre.
#[test]
fn les_noms_les_numeros_et_les_epingles_se_lisent() {
    for (nom, e) in toutes_les_tables() {
        let c = |s: &str| parse(s).unwrap();
        let mer = e.fond.as_deref().map(c).unwrap_or([1.0; 3]);
        let n = c(&e.nom);
        assert!(
            contraste(n, c(&e.terre)) >= CONTRASTE_MIN,
            "{nom} : nom sur terre {:.2}",
            contraste(n, c(&e.terre))
        );
        assert!(
            contraste(n, mer) >= CONTRASTE_MIN,
            "{nom} : nom sur mer {:.2}",
            contraste(n, mer)
        );
        assert!(
            contraste(c(&e.numero), c(&e.epingles)) >= CONTRASTE_MIN,
            "{nom} : numéro sur épingle {:.2}",
            contraste(c(&e.numero), c(&e.epingles))
        );
        assert!(
            contraste(c(&e.epingles), c(&e.terre)) >= 3.0,
            "{nom} : épingle sur terre {:.2}",
            contraste(c(&e.epingles), c(&e.terre))
        );
    }
}

/// Les palettes se distinguent : cinq noms, au moins quatre tables (Thème sans
/// accent retombe sur Papier).
#[test]
fn les_palettes_sont_distinctes_et_theme_sans_accent_est_papier() {
    let t: Vec<Encres> = Palette::TOUTES.iter().map(|p| p.encres(None)).collect();
    for i in 0..4 {
        for j in i + 1..4 {
            assert_ne!(
                t[i],
                t[j],
                "{:?} = {:?}",
                Palette::TOUTES[i],
                Palette::TOUTES[j]
            );
        }
    }
    assert_eq!(t[4], Encres::papier());
    let vacances = parse("#1f5f8b").unwrap();
    assert_ne!(Palette::Theme.encres(Some(vacances)), Encres::papier());
    assert_eq!(Palette::Nuit.encres(None).fond.as_deref(), Some("#14213d"));
}

/// Une couleur d'épingle choisie remplace celle de la palette, et le numéro
/// suit : blanc sur une épingle sombre, noir sur une épingle claire.
#[test]
fn la_couleur_d_epingle_choisie_garde_un_numero_lisible() {
    let claire = Encres::papier().avec_epingle(Some("#ffe066"));
    assert_eq!(claire.epingles, "#ffe066");
    assert_eq!(claire.trace, "#ffe066", "le tracé suit les épingles");
    assert_eq!(claire.numero, "#1a1a1a");
    let sombre = Encres::papier().avec_epingle(Some("#123456"));
    assert_eq!(sombre.numero, "#ffffff");
    assert_eq!(
        Encres::papier().avec_epingle(Some("rouge")),
        Encres::papier(),
        "une couleur illisible ne change rien"
    );
}

#[test]
fn la_palette_se_serialise_par_son_nom() {
    assert_eq!(
        serde_json::to_string(&Palette::EncreNoire).unwrap(),
        "\"encre_noire\""
    );
    let p: Palette = serde_json::from_str("\"nuit\"").unwrap();
    assert_eq!(p, Palette::Nuit);
}
