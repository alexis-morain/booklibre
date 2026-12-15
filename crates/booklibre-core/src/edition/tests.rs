//! Ce que le Rust garde en plus du TypeScript, ou dit autrement : les écarts
//! assumés d'`edition`, que les vecteurs de parité ne peuvent pas porter
//! puisque le TypeScript les accepte. Le reste est dans `tests/parite.rs`.

use super::*;
use crate::model::{Album, Reglage, Size, Slot, Spread};

fn spread(gabarit: &str, n: usize) -> Spread {
    Spread {
        template: gabarit.to_string(),
        slots: (0..n)
            .map(|i| Slot::new(format!("p{i}.jpg"), [0.5, 0.5]))
            .collect(),
        caption: None,
        text: None,
        edited: false,
        locked: false,
        objets: Vec::new(),
        fond_gauche: None,
        fond_droite: None,
    }
}

fn album(planches: Vec<Spread>) -> Album {
    let mut a = Album::new(
        "Test",
        std::path::Path::new("/tmp"),
        Size { w: 210.0, h: 210.0 },
    );
    a.spreads = planches;
    a
}

#[test]
fn un_gabarit_inconnu_est_refuse_la_ou_le_typescript_tronque() {
    // `templateCapacity` rend 1 pour un nom inconnu : le TypeScript poserait
    // « nope » sur la planche et la réduirait à une photo.
    let a = album(vec![spread("quad", 4)]);
    let e = change_template(&a, 0, "nope").unwrap_err();
    assert_eq!(e, ErreurEdition::GabaritInconnu("nope".into()));
    assert_eq!(e.code(), "unknown_template");
    let vide = album(vec![spread("vide", 0)]);
    let photo = Slot::new("x.jpg".into(), [0.5, 0.5]);
    assert_eq!(
        poser_dans_case(&vide, 0, 0, &photo, Some("nope"))
            .unwrap_err()
            .code(),
        "unknown_template"
    );
}

#[test]
fn un_nombre_qui_n_en_est_pas_un_est_refuse() {
    let a = album(vec![spread("duo", 2)]);
    let e = set_slot_crop(&a, 0, 0, [f64::NAN, 0.5], 1.0).unwrap_err();
    assert_eq!(e.code(), "not_finite");
    assert_eq!(
        set_slot_crop(&a, 0, 0, [0.5, 0.5], f64::INFINITY)
            .unwrap_err()
            .code(),
        "not_finite"
    );
    let r = Reglage {
        expo: f64::NAN,
        contraste: 0.0,
        nb: false,
    };
    assert_eq!(
        set_reglage(&a, "p0.jpg", r).unwrap_err().code(),
        "not_finite"
    );
}

#[test]
fn trim_js_est_celui_de_javascript_pas_celui_de_rust() {
    // U+FEFF est un blanc de JavaScript, pas de Rust ; U+0085 l'inverse.
    assert_eq!(trim_js("\u{feff} x \u{a0}\u{3000}"), "x");
    assert_eq!(trim_js("\u{85}x\u{85}"), "\u{85}x\u{85}");
    assert_eq!("\u{85}x\u{85}".trim(), "x");
    assert_eq!(trim_js(" \t\n\r\u{b}\u{c}"), "");
}

#[test]
fn inserer_en_tete_en_queue_et_depuis_la_fin() {
    let a = album(vec![spread("solo", 1), spread("duo", 2), spread("trio", 3)]);
    let gabarits = |a: &Album| {
        a.spreads
            .iter()
            .map(|s| s.template.clone())
            .collect::<Vec<_>>()
    };
    let en_tete = insert_spread(&a, -1, GenreDePlanche::Texte).unwrap();
    assert_eq!(gabarits(&en_tete), ["texte", "solo", "duo", "trio"]);
    assert_eq!(en_tete.spreads[0].text.as_deref(), Some(""));
    assert!(en_tete.spreads[0].edited);
    let queue = insert_spread(&a, 99, GenreDePlanche::Vide).unwrap();
    assert_eq!(gabarits(&queue), ["solo", "duo", "trio", "vide"]);
    // `splice(-1, …)` compte depuis la fin : `at = -2` insère avant la dernière.
    let depuis_la_fin = insert_spread(&a, -2, GenreDePlanche::Vide).unwrap();
    assert_eq!(gabarits(&depuis_la_fin), ["solo", "duo", "vide", "trio"]);
    let apres_la_premiere = insert_spread(&a, 0, GenreDePlanche::Vide).unwrap();
    assert_eq!(
        gabarits(&apres_la_premiere),
        ["solo", "vide", "duo", "trio"]
    );
}

#[test]
fn un_geste_ne_modifie_jamais_son_entree() {
    let a = album(vec![spread("quad", 4), spread("duo", 2)]);
    let avant = serde_json::to_value(&a).unwrap();
    let _ = remove_photo(&a, 0, 1).unwrap();
    let _ = move_photo(&a, 0, 0, 1).unwrap();
    let _ = swap_photos(&a, 0, 0, 3).unwrap();
    let _ = rename_album(&a, "Autre").unwrap();
    assert_eq!(serde_json::to_value(&a).unwrap(), avant);
}

#[test]
fn les_codes_sont_distincts_et_les_messages_disent_quoi_faire() {
    let erreurs = [
        ErreurEdition::PlancheInconnue {
            planche: 9,
            total: 3,
        },
        ErreurEdition::CaseInconnue {
            planche: 0,
            case: 9,
            total: 2,
        },
        ErreurEdition::Bloque(Blocage::NoTarget),
        ErreurEdition::Bloque(Blocage::TargetFull),
        ErreurEdition::Bloque(Blocage::TargetText),
        ErreurEdition::Bloque(Blocage::Duplicate),
        ErreurEdition::Bloque(Blocage::SourceBreaks),
        ErreurEdition::GabaritTropGrand {
            gabarit: "quad".into(),
            capacite: 4,
            photos: 2,
        },
        ErreurEdition::GabaritInconnu("x".into()),
        ErreurEdition::AucunePlace,
        ErreurEdition::PlancheFigee { planche: 1 },
        ErreurEdition::PlancheDeTexte { planche: 1 },
        ErreurEdition::CaseNonVide {
            planche: 1,
            case: 0,
        },
        ErreurEdition::CouleurInvalide("red".into()),
        ErreurEdition::TitreVide,
        ErreurEdition::ValeurNonFinie("zoom"),
    ];
    let mut codes: Vec<&str> = erreurs.iter().map(ErreurEdition::code).collect();
    codes.sort();
    codes.dedup();
    assert_eq!(codes.len(), erreurs.len(), "un code par erreur");
    for e in &erreurs {
        assert!(!e.to_string().is_empty(), "{e:?}");
    }
    assert!(erreurs[0].to_string().contains("0 to 2"));
}
