use super::super::releve::tests::{dessin, reglages, service, Dossier};
use super::super::{releve, FondDeCarte};
use super::*;
use std::path::Path;
use std::time::Duration;

fn corse() -> ReglagesCarte {
    reglages(42.16, 9.08, 112.0)
}

fn album() -> Dossier {
    let dir = Dossier::neuf();
    let d = dessin(&corse(), None);
    releve::telecharger(dir.path(), &d, &service(), Duration::ZERO, &|_, _| true).unwrap();
    dir
}

fn json(d: &Dessin) -> String {
    serde_json::to_string(d).unwrap()
}

#[test]
fn le_fond_detaille_remplace_l_embarque_sans_bouger_le_reste() {
    let dir = album();
    let avec = dessin(&corse(), Some(dir.path()));
    let sans = dessin(
        &ReglagesCarte {
            fond: FondDeCarte::Embarque,
            ..corse()
        },
        Some(dir.path()),
    );
    assert_eq!(avec.fond_refus, None);
    assert_eq!((avec.viewbox, avec.plan), (sans.viewbox, sans.plan));
    assert_eq!(
        serde_json::to_string(&avec.epingles).unwrap(),
        serde_json::to_string(&sans.epingles).unwrap()
    );
    assert!(sans.raster.is_none() && !json(&sans).contains("image"));
    assert_eq!(avec.calques[0].role, Role::Detail, "sous les épingles");
    assert!(avec.calques.iter().all(|c| c.role != Role::Terre));
    let r = avec.raster.as_ref().unwrap();
    let i = image::load_from_memory(&r.jpeg).unwrap();
    assert_eq!((i.width(), i.height()), (r.largeur, r.hauteur));
    let [_, _, w, h] = avec.viewbox;
    let rapport = f64::from(r.largeur) / f64::from(r.hauteur);
    assert!((rapport - w / h).abs() < 0.01);
    assert!(json(&avec).contains("\"image\":\"data:image/jpeg;base64,"));
    assert!(avec
        .textes
        .iter()
        .any(|t| t.texte.contains("OpenStreetMap")));
}

/// Le trait et l'image se posent au même endroit : une route du faux relevé
/// longe la diagonale d'une tuile, à sa vraie longitude.
#[test]
fn le_fond_tombe_sous_les_epingles() {
    let dir = album();
    let d = dessin(&corse(), Some(dir.path()));
    let e = Emprise::de(&d).unwrap();
    let t = releve::trouver(&dir.path().join(releve::DOSSIER), &e).unwrap();
    let v = Vue::nouvelle(&d, &t, 1.0, (100, 100)).ok().unwrap();
    let (u, w) = mercator(9.08, 42.16);
    let (x, y) = v.mm(u, w);
    let p = &d.epingles[0];
    assert!((x - p.x).hypot(y - p.y) < 0.01, "{x} {y} {p:?}");
}

#[test]
fn chaque_palette_a_son_fond_et_le_redonne_a_l_octet() {
    let dir = album();
    let mut vus: Vec<Vec<u8>> = vec![];
    for palette in [
        Palette::Papier,
        Palette::Atlas,
        Palette::Sepia,
        Palette::Nuit,
        Palette::EncreNoire,
    ] {
        let r = ReglagesCarte { palette, ..corse() };
        let d = dessin(&r, Some(dir.path()));
        let e = Emprise::de(&d).unwrap();
        let t = releve::trouver(&dir.path().join(releve::DOSSIER), &e).unwrap();
        // Sans la mémoire de `fond` : le même calcul, refait.
        let refait = Vue::nouvelle(&d, &t, 150.0 / d.viewbox[2], {
            let i = d.raster.as_ref().unwrap();
            (i.largeur as usize, i.hauteur as usize)
        })
        .and_then(|v| v.dessiner(teintes(palette), &r))
        .ok()
        .unwrap();
        assert!(refait.raster == *d.raster.as_ref().unwrap());
        assert!(!vus.contains(&refait.raster.jpeg));
        vus.push(refait.raster.jpeg.clone());
    }
}

fn refus(r: &ReglagesCarte, dir: Option<&Path>) -> Option<Refus> {
    let d = dessin(r, dir);
    assert!(d.raster.is_none());
    assert!(d.calques.iter().any(|c| c.role == Role::Terre), "le repli");
    assert!(!json(&d).contains("OpenStreetMap"), "rien à créditer");
    d.fond_refus
}

#[test]
fn le_repli_dit_sa_raison() {
    let vide = Dossier::neuf();
    assert_eq!(refus(&corse(), None), Some(Refus::Absent));
    assert_eq!(refus(&corse(), Some(vide.path())), Some(Refus::Absent));
    let dir = album();
    let ailleurs = reglages(35.0, 135.76, 112.0);
    assert_eq!(refus(&ailleurs, Some(dir.path())), Some(Refus::Absent));
    let monde = reglages(20.0, 0.0, 9000.0);
    assert_eq!(refus(&monde, Some(dir.path())), Some(Refus::Monde));
    let pres = reglages(42.16, 9.08, 10.0);
    assert_eq!(refus(&pres, Some(dir.path())), Some(Refus::TropGrossier));

    // Le relevé coupé, puis remplacé par autre chose.
    let fichier = std::fs::read_dir(dir.path().join(releve::DOSSIER))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let o = std::fs::read(&fichier).unwrap();
    for abime in [&o[..o.len() / 2], b"rien".as_slice()] {
        std::fs::write(&fichier, abime).unwrap();
        assert_eq!(refus(&corse(), Some(dir.path())), Some(Refus::Illisible));
    }
}

#[test]
fn un_flou_garde_un_plan_uni_et_une_distance_se_compte_en_pixels() {
    assert!(flou(&[3.0; 60], 10, 2.0)
        .iter()
        .all(|v| (v - 3.0).abs() < 1e-4));
    let mut eau = vec![1f32; 25];
    eau[12] = 0.0;
    let d = distances(&eau, 5);
    assert_eq!((d[12], d[11], d[10]), (0.0, 1.0, 2.0));
    assert!((d[0] - 8f32.sqrt()).abs() < 1e-5);
}

/// La carte posée deux fois sur une planche, et son album.
pub(in crate::carte) fn planche(dir: &Path) -> crate::model::Album {
    let taille = crate::model::Size { w: 210.0, h: 210.0 };
    let mut a = crate::model::Album::new("t", dir, taille);
    let objet = |x: f64| crate::model::Objet {
        couleur: None,
        police: None,
        x,
        y: 20.0,
        w: 60.0,
        h: 120.0,
        angle: 0.0,
        contenu: crate::model::Contenu::Carte {
            source: crate::model::SourceCarte::Photos,
            reglages: corse(),
        },
    };
    a.spreads.push(crate::model::Spread {
        template: "vide".into(),
        slots: vec![],
        caption: None,
        text: None,
        edited: false,
        locked: false,
        fond_gauche: None,
        fond_droite: None,
        objets: vec![objet(20.0), objet(100.0)],
    });
    a
}

#[test]
fn le_pdf_porte_l_image_de_l_ecran_une_seule_fois() {
    let dir = album();
    let a = planche(dir.path());
    let mut w = crate::pdf::PdfWriter::with_stamp(&a, dir.path(), chrono::Local::now());
    w.add_spread(&a.spreads[0], &[]).unwrap();
    let pdf = dir.path().join("t.pdf");
    w.save(&pdf).unwrap();
    let doc = lopdf::Document::load(&pdf).unwrap();
    let images: Vec<_> = doc
        .objects
        .values()
        .filter_map(|o| o.as_stream().ok())
        .filter(|s| {
            s.dict
                .get(b"Filter")
                .and_then(|f| f.as_name())
                .is_ok_and(|n| n == b"DCTDecode")
        })
        .collect();
    assert_eq!(images.len(), 1);
    let (source, r) = match &a.spreads[0].objets[0].contenu {
        crate::model::Contenu::Carte { source, reglages } => (source, reglages),
        _ => unreachable!(),
    };
    let ecran = crate::carte::Sources::de(&a, dir.path())
        .dessin(source, r, 60.0)
        .unwrap();
    assert!(images[0].content == ecran.raster.unwrap().jpeg);
}

/// Un fond téléchargé après la composition se crédite quand la page se crée.
#[test]
fn le_colophon_credite_le_relief_telecharge() {
    let dir = album();
    let mut a = planche(dir.path());
    let page = |a: &crate::model::Album| {
        let f = crate::colophon::faits_a_jour(a, dir.path()).unwrap();
        crate::colophon::spread(&f, a.trim_mm, "1", crate::langue::Langue::Fr)
            .text
            .unwrap()
    };
    assert!(crate::colophon::faits_a_jour(&a, dir.path()).is_none());
    a.colophon = Some(crate::colophon::faits(
        &[],
        1,
        1,
        chrono::NaiveDate::default(),
    ));
    assert!(page(&a).contains("ETOPO1"));
    a.spreads.clear();
    assert!(!page(&a).contains("ETOPO1"));
}

/// Une page déjà posée reçoit les mentions qui lui manquent, à la fin, et rien
/// d'autre n'y bouge (K3).
#[test]
fn le_colophon_deja_pose_gagne_ses_mentions_sans_perdre_un_mot() {
    use crate::colophon::{completer, faits, faits_a_jour, spread};
    let dir = album();
    let mut a = planche(dir.path());
    a.colophon = Some(faits(&[], 1, 1, chrono::NaiveDate::default()));
    assert!(completer(&a, dir.path()).is_none(), "pas de page");
    let f = crate::colophon::Faits {
        relief: Default::default(),
        ..faits_a_jour(&a, dir.path()).unwrap()
    };
    a.spreads
        .push(spread(&f, a.trim_mm, "1", crate::langue::Langue::Fr));
    a.spreads[1].text = Some("Pour Jeanne,\nà la main.\n".into());
    let (i, texte) = completer(&a, dir.path()).unwrap();
    assert_eq!(i, 1);
    assert!(texte.starts_with("Pour Jeanne,\nà la main.\n©"), "{texte}");
    assert!(texte.contains("OpenStreetMap") && texte.contains("ETOPO1"));
    a.spreads[1].text = Some(texte);
    assert!(completer(&a, dir.path()).is_none(), "déjà dit");
    // La page que le moteur écrit lui-même, repliée ou pas, dit déjà tout.
    for w in [148.0, 210.0, 300.0] {
        a.trim_mm.w = w;
        let f = faits_a_jour(&a, dir.path()).unwrap();
        a.spreads[1] = spread(&f, a.trim_mm, "1", crate::langue::Langue::En);
        assert!(completer(&a, dir.path()).is_none(), "{w}");
    }
}

/// Le prévol nomme la carte qui s'imprimera sans son fond détaillé, sans
/// bloquer, et se tait quand le relevé est là (K3).
#[test]
fn le_prevol_dit_quand_le_fond_detaille_manque() {
    let (plein, vide) = (album(), Dossier::neuf());
    let regles = |dir: &Path, r: Option<ReglagesCarte>| {
        let mut a = planche(dir);
        a.spreads[0].objets.truncate(1);
        if let (Some(r), crate::model::Contenu::Carte { reglages, .. }) =
            (r, &mut a.spreads[0].objets[0].contenu)
        {
            *reglages = r;
        }
        std::fs::write(dir.join("album.json"), serde_json::to_vec(&a).unwrap()).unwrap();
        let p = crate::printer::PrinterProfile::par_id("generique").unwrap();
        crate::prevol::prevol(dir, p)
            .unwrap()
            .defauts
            .into_iter()
            .filter(|d| d.regle == "carte_fond")
            .map(|d| (d.planche, d.bloquant, d.phrase.cause))
            .collect::<Vec<_>>()
    };
    assert_eq!(regles(plein.path(), None), vec![]);
    assert_eq!(
        regles(vide.path(), None),
        vec![(Some(1), false, "carte_fond")]
    );
    let monde = reglages(20.0, 0.0, 9_000.0);
    assert_eq!(
        regles(vide.path(), Some(monde.clone())),
        vec![(Some(1), false, "carte_fond.sans")]
    );
    let simple = ReglagesCarte {
        fond: FondDeCarte::Embarque,
        ..monde
    };
    assert_eq!(regles(vide.path(), Some(simple)), vec![]);
}
