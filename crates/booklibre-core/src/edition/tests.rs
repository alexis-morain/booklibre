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

const PETIT: Option<[f64; 4]> = Some([0.25, 0.25, 0.5, 0.5]);

#[test]
fn le_cadre_d_une_photo_se_pose_se_borne_et_se_retire() {
    let a = album(vec![spread("duo", 2)]);
    let e = set_slot_cadre(&a, 0, 0, Some([f64::NAN, 0.0, 0.5, 0.5])).unwrap_err();
    assert_eq!(e.code(), "not_finite");
    let b = set_slot_cadre(&a, 0, 1, PETIT).unwrap();
    assert_eq!(b.spreads[0].slots[1].cadre, PETIT);
    assert!(b.spreads[0].edited && b.spreads[0].slots[0].cadre.is_none());
    // Hors de sa case, jusqu'au bord de sa page : le coin haut droit.
    let c = set_slot_cadre(&a, 0, 1, Some([0.9, -1.0, 0.5, 0.5])).unwrap();
    let g = crate::pdf::geometry(&c);
    let r = crate::pdf::cases_de(&c.spreads[0], &g)[1].rect;
    assert!((r.x + r.w - g.media_w).abs() < 1e-9 && (r.y + r.h - g.media_h).abs() < 1e-9);
    for plein in [None, Some([0.0, 0.0, 1.0, 1.0])] {
        let d = set_slot_cadre(&b, 0, 1, plein).unwrap();
        assert_eq!(d.spreads[0].slots[1].cadre, None);
    }
}

/// L'habit suit la même règle que le cadre, et une case droite ne garde pas un
/// habit qui ne change rien.
#[test]
fn l_habit_reste_a_sa_place() {
    let penche = Some(crate::habit::Habit {
        angle: -4.0,
        bord_mm: 3.0,
        contour: Some("arche".into()),
    });
    let habits = |a: &Album, at: usize| -> Vec<bool> {
        let slots = &a.spreads[at].slots;
        slots.iter().map(|s| s.habit.is_some()).collect()
    };
    let mut a = album(vec![spread("trio", 3), spread("solo", 1)]);
    a.spreads[1].slots[0] = Slot::new("z.jpg".into(), [0.5, 0.5]);
    a = set_slot_habit(&a, 0, 0, penche.clone()).unwrap();
    assert_eq!(a.spreads[0].slots[0].habit, penche);

    let s = swap_photos(&a, 0, 0, 2).unwrap();
    assert_eq!(s.spreads[0].slots[0].src, "p2.jpg");
    assert_eq!(habits(&s, 0), [true, false, false]);
    let neuve = Slot::new("n.jpg".into(), [0.5, 0.5]);
    assert_eq!(
        habits(&place_photo(&a, 0, 0, &neuve).unwrap(), 0),
        [true, false, false]
    );

    for s in [
        change_template(&a, 0, "trio_verso").unwrap(),
        remove_photo(&a, 0, 1).unwrap(),
        add_photo(&a, 0, &neuve).unwrap(),
    ] {
        assert!(!habits(&s, 0).contains(&true));
    }
    let s = move_photo(&a, 0, 0, 1).unwrap();
    assert!(!habits(&s, 0).contains(&true) && !habits(&s, 1).contains(&true));

    // Une forme venue d'une version plus récente se garde quand on penche la
    // photo ; elle ne se pose pas sur une autre.
    let futur = Some(crate::habit::Habit {
        angle: 5.0,
        contour: Some("etoile".into()),
        ..Default::default()
    });
    let mut b = a.clone();
    b.spreads[0].slots[0].habit.as_mut().unwrap().contour = Some("etoile".into());
    let b = set_slot_habit(&b, 0, 0, futur.clone()).unwrap();
    assert_eq!(b.spreads[0].slots[0].habit, futur);
    assert!(set_slot_habit(&b, 0, 1, futur).is_err());

    let vide = Some(crate::habit::Habit::default());
    assert_eq!(
        habits(&set_slot_habit(&a, 0, 0, vide).unwrap(), 0),
        [false; 3]
    );
}

/// Le cadre appartient à la place : l'échange et le remplacement le laissent,
/// une autre disposition le retire partout.
#[test]
fn le_cadre_reste_a_sa_place() {
    let cadres = |a: &Album, at: usize| -> Vec<bool> {
        a.spreads[at]
            .slots
            .iter()
            .map(|s| s.cadre.is_some())
            .collect()
    };
    let mut a = album(vec![spread("trio", 3), spread("solo", 1)]);
    a.spreads[1].slots[0] = Slot::new("z.jpg".into(), [0.5, 0.5]);
    a = set_slot_cadre(&a, 0, 0, PETIT).unwrap();

    let s = swap_photos(&a, 0, 0, 2).unwrap();
    assert_eq!(s.spreads[0].slots[0].src, "p2.jpg");
    assert_eq!(cadres(&s, 0), [true, false, false]);

    let neuve = Slot::new("n.jpg".into(), [0.5, 0.5]);
    let s = place_photo(&a, 0, 0, &neuve).unwrap();
    assert_eq!(s.spreads[0].slots[0].src, "n.jpg");
    assert_eq!(cadres(&s, 0), [true, false, false]);

    let s = change_template(&a, 0, "trio_verso").unwrap();
    assert_eq!(cadres(&s, 0), [false; 3]);
    assert_eq!(cadres(&remove_photo(&a, 0, 1).unwrap(), 0), [false; 2]);
    assert_eq!(cadres(&add_photo(&a, 0, &neuve).unwrap(), 0), [false; 4]);
    let s = move_photo(&a, 0, 0, 1).unwrap();
    assert_eq!(cadres(&s, 0), [false; 2]);
    assert_eq!(cadres(&s, 1), [false; 2]);
    assert_eq!(
        cadres(&duplicate_spread(&a, 0).unwrap(), 1),
        [true, false, false]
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
        ErreurEdition::ContourInconnu("x".into()),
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
        ErreurEdition::ObjetInconnu {
            planche: 0,
            index: 5,
            total: 2,
        },
        ErreurEdition::PasUnBloc {
            planche: 0,
            index: 1,
        },
        ErreurEdition::RapportInvalide(0.0),
        ErreurEdition::PageCollee { planche: 0 },
        ErreurEdition::OrnementInconnu("x".into()),
        ErreurEdition::StickerInconnu {
            pack: "p".into(),
            id: "x".into(),
        },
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

// ---- les objets libres (V2-s2) -------------------------------------------------

mod objets_libres {
    use super::*;
    use crate::model::{Contenu, Objet};
    use crate::pdf::{self, Point, Rect};
    use crate::scene;

    fn bloc(x: f64, y: f64, w: f64, h: f64) -> Objet {
        Objet {
            x,
            y,
            w,
            h,
            angle: 0.0,
            contenu: Contenu::Texte {
                texte: "t".into(),
                taille_pt: 26.0,
                interligne_mm: None,
                alignement: Default::default(),
                chapitre: false,
            },
            couleur: None,
            police: None,
        }
    }

    fn avec(objets: Vec<Objet>) -> Album {
        let mut s = spread("duo", 2);
        s.objets = objets;
        album(vec![s])
    }

    fn page() -> Rect {
        Rect {
            x: 14.0,
            y: 14.0,
            w: 195.5,
            h: 188.0,
        }
    }

    #[test]
    fn un_nombre_qui_n_en_est_pas_un_est_refuse_par_chaque_geste() {
        let a = avec(vec![bloc(20.0, 30.0, 80.0, 20.0)]);
        let g = pdf::geometry(&a);
        let mauvais = Objet {
            x: f64::NAN,
            ..bloc(0.0, 0.0, 1.0, 1.0)
        };
        assert_eq!(
            set_objet(&a, 0, 0, mauvais.clone()).unwrap_err().code(),
            "not_finite"
        );
        assert_eq!(
            nudge_objet(&a, 0, 0, f64::INFINITY, 0.0, &g)
                .unwrap_err()
                .code(),
            "not_finite"
        );
        assert_eq!(
            paste_objet(&a, 0, &mauvais, None, &[], &page(), &g)
                .unwrap_err()
                .code(),
            "not_finite"
        );
        let pas_une_page = Rect {
            w: f64::NAN,
            ..page()
        };
        assert_eq!(
            add_objet(&a, 0, &pas_une_page, &[], None)
                .unwrap_err()
                .code(),
            "not_finite"
        );
        let pt = Point {
            x: 1.0,
            y: f64::NAN,
        };
        assert_eq!(
            add_objet(&a, 0, &page(), &[], Some(pt)).unwrap_err().code(),
            "not_finite"
        );
    }

    #[test]
    fn un_rapport_qui_n_est_pas_un_nombre_positif_est_refuse() {
        let a = avec(vec![]);
        for r in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            let e = add_ornement(&a, 0, &page(), "colophon", "x", r, &[], None).unwrap_err();
            assert_eq!(e.code(), "invalid_ratio", "{r}");
            assert_eq!(
                add_sticker(&a, 0, &page(), "booklibre", "x", r, &[], None)
                    .unwrap_err()
                    .code(),
                "invalid_ratio"
            );
        }
    }

    #[test]
    fn un_bloc_tourne_est_juge_contre_la_bonne_zone() {
        // Repère moteur, y vers le haut : un bloc de +30° (antihoraire autour
        // de son centre) monte à droite et descend à gauche. Une photo au-dessus
        // de son bout gauche ne le touche pas ; une photo au-dessous, si.
        // `recouvre` de scene.ts tournait dans le repère de l'écran et l'app
        // jugeait l'inverse : corrigé des deux côtés en V2-s3.
        let r = Rect {
            x: 100.0,
            y: 100.0,
            w: 80.0,
            h: 10.0,
        };
        let dessus = Rect {
            x: 100.0,
            y: 125.0,
            w: 25.0,
            h: 15.0,
        };
        let dessous = Rect {
            x: 100.0,
            y: 80.0,
            w: 25.0,
            h: 15.0,
        };
        assert!(!scene::recouvre(&r, 30.0, &dessus, 0.0));
        assert!(scene::recouvre(&r, 30.0, &dessous, 0.0));
        let a = avec(vec![]);
        let g = pdf::geometry(&a);
        let colle = Objet {
            angle: 30.0,
            ..bloc(100.0, 100.0, 80.0, 10.0)
        };
        let suite = paste_objet(&a, 0, &colle, None, &[dessus], &page(), &g).unwrap();
        let pose = &suite.spreads[0].objets[0];
        assert_eq!(
            (pose.x, pose.y),
            (100.0, 100.0),
            "la photo du dessus ne touche pas un bloc de +30° : il reste où il est"
        );
        let suite = paste_objet(&a, 0, &colle, None, &[dessous], &page(), &g).unwrap();
        let pose = &suite.spreads[0].objets[0];
        assert!(
            (pose.x, pose.y) != (100.0, 100.0),
            "la photo du dessous le recouvre vraiment : il est déplacé"
        );
        let libre = Rect {
            x: pose.x,
            y: pose.y,
            w: 80.0,
            h: 10.0,
        };
        assert!(!scene::recouvre(&libre, 30.0, &dessous, 0.0));
    }

    #[test]
    fn un_bloc_pose_sur_la_page_collee_est_refuse_et_ailleurs_il_naît() {
        let a = avec(vec![]);
        let e = poser_bloc(&a, 0, true, Some(false), None).unwrap_err();
        assert_eq!(e.code(), "glued_page");
        // Sans page visée, la page collée envoie le bloc à droite.
        let s = poser_bloc(&a, 0, true, None, None).unwrap();
        assert!(s.spreads[0].objets[0].x > 213.0, "page de droite");
        // Hors page collée (ou sans reliure page par page), la gauche d'hier.
        let s = poser_bloc(&a, 0, false, None, None).unwrap();
        assert!(s.spreads[0].objets[0].x < 213.0);
        let s = poser_bloc(&a, 0, false, Some(true), None).unwrap();
        assert!(s.spreads[0].objets[0].x > 213.0);
    }

    #[test]
    fn un_ornement_ou_un_sticker_s_pose_par_son_identifiant_et_un_nom_inconnu_est_refuse() {
        let a = avec(vec![]);
        let s = poser_ornement(&a, 0, "filet-flare", false, None, None).unwrap();
        let o = &s.spreads[0].objets[0];
        assert!(
            matches!(&o.contenu, Contenu::Ornement { pack, id } if pack == "colophon" && id == "filet-flare")
        );
        assert!(
            (o.w / o.h
                - crate::ornement::par_id("filet-flare")
                    .unwrap()
                    .dessin
                    .rapport())
            .abs()
                < 1e-9
        );
        assert!((o.w - page().w / 3.0).abs() < 1e-9, "au tiers de la page");
        assert!(s.spreads[0].edited);
        let s = poser_sticker(&a, 0, "booklibre", "coeur", false, Some(true), None).unwrap();
        assert!(
            matches!(&s.spreads[0].objets[0].contenu, Contenu::Sticker { id, .. } if id == "coeur")
        );
        assert_eq!(
            poser_ornement(&a, 0, "inconnu", false, None, None)
                .unwrap_err()
                .code(),
            "unknown_ornament"
        );
        assert_eq!(
            poser_sticker(&a, 0, "booklibre", "inconnu", false, None, None)
                .unwrap_err()
                .code(),
            "unknown_sticker"
        );
        assert_eq!(
            poser_sticker(&a, 0, "test", "coeur", false, None, None)
                .unwrap_err()
                .code(),
            "unknown_sticker",
            "le pack d'essai du moteur n'est jamais proposé"
        );
        assert_eq!(
            poser_bloc(&a, 3, false, None, None).unwrap_err().code(),
            "spread_out_of_range"
        );
    }

    #[test]
    fn le_catalogue_liste_les_stickers_par_theme_et_les_ornements_par_famille() {
        let c = catalogue();
        assert!(
            c.stickers.len() >= 100,
            "le pack livré : {}",
            c.stickers.len()
        );
        assert!(
            c.stickers.iter().all(|s| s.pack == "booklibre"),
            "jamais le pack d'essai"
        );
        assert!(c
            .stickers
            .iter()
            .all(|s| s.rapport > 0.0 && s.largeur > 0.0 && s.hauteur > 0.0));
        let coeur = c.stickers.iter().find(|s| s.id == "coeur").unwrap();
        assert!((coeur.rapport - coeur.largeur / coeur.hauteur).abs() < 1e-12);
        assert!(
            c.stickers.iter().any(|s| !s.themes.is_empty()),
            "au moins un thème met un sticker en avant"
        );
        let familles: std::collections::BTreeSet<_> =
            c.ornements.iter().map(|o| o.famille).collect();
        assert_eq!(
            familles.into_iter().collect::<Vec<_>>(),
            ["filet", "fleuron", "separateur"]
        );
        assert!(c.ornements.iter().all(|o| o.pack == "colophon"));
        // Ce que le catalogue nomme se pose, au rapport qu'il annonce.
        let a = avec(vec![]);
        for o in c.ornements.iter().step_by(7) {
            let s = poser_ornement(&a, 0, &o.id, false, None, None).unwrap();
            let p = &s.spreads[0].objets[0];
            assert!((p.w / p.h - o.rapport).abs() < 1e-9, "{}", o.id);
        }
        for st in c.stickers.iter().step_by(11) {
            let s = poser_sticker(&a, 0, &st.pack, &st.id, false, None, None).unwrap();
            let p = &s.spreads[0].objets[0];
            assert!((p.w / p.h - st.rapport).abs() < 1e-9, "{}", st.id);
        }
    }

    #[test]
    fn les_gardes_de_pose_suivent_le_format_de_l_album() {
        let mut a = avec(vec![]);
        a.trim_mm = Size { w: 148.5, h: 105.0 };
        a.bleed_mm = 3.5;
        let g = pdf::geometry(&a);
        let gauche = gardes_de_pose(&a, 0, false).unwrap();
        let droite = gardes_de_pose(&a, 0, true).unwrap();
        let boite = pdf::page_box(false, &g);
        assert!((gauche.page.x - boite.x).abs() < 1e-9 && (gauche.page.w - boite.w).abs() < 1e-9);
        assert!(
            droite.page.x > g.media_w / 2.0,
            "la page de droite est à droite du pli"
        );
        assert_eq!(gauche.photos.len(), 2, "un duo : deux cases");
        assert!(gardes_de_pose(&a, 4, false).is_err());
        // Une planche sans photo n'en a aucune à éviter, même si le moteur
        // dessine une case de repli pour un gabarit sans case.
        let vide = album(vec![spread("vide", 0)]);
        assert!(gardes_de_pose(&vide, 0, false).unwrap().photos.is_empty());
    }

    #[test]
    fn retirer_le_dernier_objet_retire_la_liste_et_marque_la_planche() {
        let a = avec(vec![bloc(1.0, 2.0, 3.0, 4.0)]);
        let s = remove_objet(&a, 0, 0).unwrap();
        assert!(s.spreads[0].objets.is_empty());
        assert!(s.spreads[0].edited);
        assert!(!a.spreads[0].edited, "l'entrée n'est jamais touchée");
    }
}
