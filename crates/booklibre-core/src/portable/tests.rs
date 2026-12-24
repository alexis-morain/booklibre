use super::*;
use crate::model::{Discard, Size, Slot, Spread};

pub(crate) fn planche(srcs: &[&str]) -> Spread {
    let mut s: Spread =
        serde_json::from_value(serde_json::json!({"template": "solo", "slots": []})).unwrap();
    s.slots = srcs
        .iter()
        .map(|x| Slot::new((*x).into(), [0.5, 0.5]))
        .collect();
    s
}

/// `<temp>/booklibre-portable-<tag>-<pid>`, neuf.
pub(crate) fn base(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("booklibre-portable-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

/// Une vraie photo JPEG, différente pour chaque `graine`.
pub(crate) fn photo(chemin: &Path, graine: u8) {
    fs::create_dir_all(chemin.parent().unwrap()).unwrap();
    let img = image::RgbImage::from_fn(48, 32, |x, y| {
        image::Rgb([
            (x as u8).wrapping_mul(5).wrapping_add(graine),
            (y as u8).wrapping_mul(7),
            graine.wrapping_mul(31),
        ])
    });
    img.save_with_format(chemin, image::ImageFormat::Jpeg)
        .unwrap();
}

fn sha(chemin: &Path) -> String {
    crate::export::sha256_du_fichier(chemin).unwrap()
}

/// Un album de deux planches, une couverture et une photo en réserve, ses
/// photos sous `photos/`, l'album dans `album/` : la forme de la CLI.
pub(crate) fn album_et_photos(b: &Path) -> (PathBuf, PathBuf, Album) {
    let photos = b.join("photos");
    let dir = b.join("album");
    fs::create_dir_all(&dir).unwrap();
    for (i, n) in ["a.jpg", "b.jpg", "sous/c.jpg", "r.jpg"].iter().enumerate() {
        photo(&photos.join(n), i as u8 * 40);
    }
    let mut album = Album::new("Essai", &photos, Size { w: 210.0, h: 210.0 });
    album.spreads = vec![planche(&["a.jpg"]), planche(&["sous/c.jpg"])];
    album.cover = Some(crate::model::Cover {
        title: "Essai".into(),
        photo: Some(Slot::new("b.jpg".into(), [0.5, 0.5])),
        ..Default::default()
    });
    let reserve = vec![Discard {
        src: "r.jpg".into(),
        reason: "hors_budget".into(),
        kept: None,
        focal: [0.5, 0.42],
    }];
    fs::write(
        dir.join("curation.json"),
        serde_json::to_string(&reserve).unwrap(),
    )
    .unwrap();
    (dir, photos, album)
}

/// Toutes les chaînes d'un JSON, clés comprises.
fn chaines(v: &serde_json::Value, out: &mut Vec<String>) {
    match v {
        serde_json::Value::String(s) => out.push(s.clone()),
        serde_json::Value::Array(a) => a.iter().for_each(|x| chaines(x, out)),
        serde_json::Value::Object(o) => o.iter().for_each(|(k, x)| {
            out.push(k.clone());
            chaines(x, out)
        }),
        _ => {}
    }
}

/// Y1 : aucun chemin absolu ne sort dans `album.json`, ni `root`.
pub(crate) fn sans_chemin_absolu(texte: &str) {
    let v: serde_json::Value = serde_json::from_str(texte).unwrap();
    assert!(v.get("root").is_none(), "root écrit : {texte}");
    let mut c = Vec::new();
    chaines(&v, &mut c);
    for s in c {
        let absolu = s.starts_with('/')
            || s.starts_with('\\')
            || s.contains("/Users/")
            || s.contains("/home/")
            || s.contains(":\\")
            || (s.len() > 2 && s.as_bytes()[1] == b':' && s.as_bytes()[0].is_ascii_alphabetic())
            || Path::new(&s).is_absolute();
        assert!(!absolu, "chemin absolu dans album.json : {s:?}");
    }
}

#[test]
fn le_garde_fou_des_chemins_absolus_mord() {
    for faux in [
        r#"{"root":"x"}"#,
        r#"{"a":"/Users/x/a.jpg"}"#,
        r#"{"a":"/home/x"}"#,
        r#"{"a":"C:\\Photos"}"#,
        r#"{"a":["D:/x"]}"#,
        r#"{"/abs":1}"#,
    ] {
        assert!(
            std::panic::catch_unwind(|| sans_chemin_absolu(faux)).is_err(),
            "{faux}"
        );
    }
    sans_chemin_absolu(r##"{"a":"sous/c.jpg","b":"#ff0000","c":"2026-12-22T10:00:00+01:00"}"##);
}

#[test]
fn un_id_neuf_est_un_uuid_v4() {
    let a = nouvel_id();
    let b = nouvel_id();
    assert_ne!(a, b);
    assert_eq!(a.len(), 36);
    let p: Vec<&str> = a.split('-').collect();
    assert_eq!(
        p.iter().map(|x| x.len()).collect::<Vec<_>>(),
        [8, 4, 4, 4, 12]
    );
    assert!(p[2].starts_with('4'), "{a}");
    assert!(matches!(&p[3][..1], "8" | "9" | "a" | "b"), "{a}");
    assert!(a
        .bytes()
        .all(|c| c == b'-' || c.is_ascii_digit() || (b'a'..=b'f').contains(&c)));
}

/// L'écriture pose l'identité, l'empreinte de **toute** photo citée (cases,
/// couverture, réserve), `lieu.json`, et rien d'absolu.
#[test]
fn ecrire_pose_l_identite_et_jamais_l_emplacement() {
    let b = base("ecrire");
    let (dir, photos, album) = album_et_photos(&b);
    crate::build::write_album_json(&dir, &album).unwrap();
    let texte = fs::read_to_string(dir.join("album.json")).unwrap();
    sans_chemin_absolu(&texte);

    let lu: Album = serde_json::from_str(&texte).unwrap();
    assert_eq!(lu.version, crate::model::SCHEMA);
    assert_eq!(
        lu.album_id.len(),
        36,
        "identité tirée à la première écriture"
    );
    assert!(lu.root.is_empty());
    let attendu: BTreeMap<String, String> = ["a.jpg", "b.jpg", "r.jpg", "sous/c.jpg"]
        .iter()
        .map(|n| (n.to_string(), sha(&photos.join(n))))
        .collect();
    assert_eq!(lu.photos, attendu);

    let lieu = lire_lieu(&dir).expect("lieu.json posé");
    assert_eq!(lieu.album_id, lu.album_id);
    assert_eq!(PathBuf::from(&lieu.racine), photos);
    let cle = photos.join("a.jpg").to_string_lossy().into_owned();
    assert!(Cache::lire(&dir).empreintes.contains_key(&cle));
}

/// Une photo qui n'est plus citée sort de la table à l'écriture suivante.
#[test]
fn la_table_se_reduit_a_ce_qui_est_cite() {
    let b = base("reduit");
    let (dir, _, mut album) = album_et_photos(&b);
    crate::build::write_album_json(&dir, &album).unwrap();
    album = lire(&dir).unwrap();
    album.spreads.pop();
    crate::build::write_album_json(&dir, &album).unwrap();
    let lu = lire(&dir).unwrap();
    assert!(!lu.photos.contains_key("sous/c.jpg"));
    assert!(lu.photos.contains_key("a.jpg"));
}

/// « Un album composé, puis déplacé de dossier avec ses photos, s'ouvre
/// entier » : `lieu.json` pointe dans le vide, les photos sont trouvées à
/// côté, par empreinte, et `lieu.json` est réécrit.
#[test]
fn un_album_deplace_avec_ses_photos_s_ouvre_entier() {
    let b = base("deplace");
    let (dir, _, album) = album_et_photos(&b);
    crate::build::write_album_json(&dir, &album).unwrap();
    let ailleurs = base("deplace-ici").join("rangement");
    fs::rename(&b, &ailleurs).unwrap();
    let dir2 = ailleurs.join("album");

    let (lu, r) = lire_resolu(&dir2, &[]).unwrap();
    assert_eq!(r.source, Source::Voisin, "{r:?}");
    assert_eq!(PathBuf::from(&lu.root), ailleurs.join("photos"));
    assert!(r.manquantes.is_empty(), "{r:?}");
    assert_eq!(
        PathBuf::from(lire_lieu(&dir2).unwrap().racine),
        ailleurs.join("photos")
    );
}

/// Photos rangées **dans** le dossier de l'album, ou dans un dossier parent :
/// trouvées aussi.
#[test]
fn les_photos_dans_le_dossier_de_l_album_ou_au_dessus() {
    let b = base("dedans");
    let dir = b.join("a").join("b").join("album");
    fs::create_dir_all(&dir).unwrap();
    photo(&b.join("a").join("x.jpg"), 3);
    let mut album = Album::new("t", Path::new(""), Size { w: 210.0, h: 210.0 });
    album.root.clear();
    album.spreads = vec![planche(&["x.jpg"])];
    album
        .photos
        .insert("x.jpg".into(), sha(&b.join("a").join("x.jpg")));
    fs::write(
        dir.join("album.json"),
        serde_json::to_string(&album).unwrap(),
    )
    .unwrap();
    let (lu, r) = lire_resolu(&dir, &[]).unwrap();
    assert_eq!(r.source, Source::Voisin);
    assert_eq!(PathBuf::from(lu.root), b.join("a"));
}

/// « Copié sur une autre machine » : `lieu.json` ne voyage pas (ou parle d'un
/// autre chemin). Avec ses photos à côté, l'album s'ouvre entier ; sans
/// elles, toutes ses photos sont manquantes, et rien ne casse.
#[test]
fn un_album_copie_sur_une_autre_machine() {
    let b = base("copie");
    let (dir, photos, album) = album_et_photos(&b);
    crate::build::write_album_json(&dir, &album).unwrap();

    // L'autre machine : seul album.json voyage, avec ses photos.
    let autre = base("copie-autre");
    let dir2 = autre.join("Albums").join("Essai");
    fs::create_dir_all(&dir2).unwrap();
    fs::copy(dir.join("album.json"), dir2.join("album.json")).unwrap();
    fs::copy(dir.join("curation.json"), dir2.join("curation.json")).unwrap();
    // Un lieu.json venu d'ailleurs : un chemin qui n'existe pas ici.
    fs::write(
        dir2.join(LIEU),
        format!(
            r#"{{"version":1,"album_id":"{}","racine":"/Users/quelquun/Pictures/Essai"}}"#,
            album.album_id
        ),
    )
    .unwrap();

    let (_, r) = lire_resolu(&dir2, &[]).unwrap();
    assert_eq!(r.source, Source::Aucune);
    assert_eq!(r.manquantes.len(), 4, "{r:?}");
    assert!(r.racine.is_none());
    assert!(!r.avertissements().is_empty());

    // Les photos arrivent dans Albums/Essai/photos.
    for n in ["a.jpg", "b.jpg", "sous/c.jpg", "r.jpg"] {
        let cible = dir2.join("photos").join(n);
        fs::create_dir_all(cible.parent().unwrap()).unwrap();
        fs::copy(photos.join(n), cible).unwrap();
    }
    // Le sous-dossier `photos/` de l'album est sondé, et retenu par
    // empreinte.
    let (lu, r) = lire_resolu(&dir2, &[]).unwrap();
    assert_eq!(r.source, Source::Voisin);
    assert!(r.manquantes.is_empty());
    assert_eq!(PathBuf::from(&lu.root), dir2.join("photos"));
    juger_dossier_choisi(&dir2, &lu, &dir2.join("photos")).unwrap();
    // Et l'ouverture suivante le sait seule.
    let (_, r) = lire_resolu(&dir2, &[]).unwrap();
    assert_eq!(r.source, Source::Lieu);
}

/// Un `lieu.json` d'un autre album (dossier copié par-dessus) ne compte pas.
#[test]
fn un_lieu_d_un_autre_album_est_ignore() {
    let b = base("autre-id");
    let (dir, photos, album) = album_et_photos(&b);
    crate::build::write_album_json(&dir, &album).unwrap();
    let leurre = base("autre-id-leurre");
    photo(&leurre.join("a.jpg"), 99);
    fs::write(
        dir.join(LIEU),
        format!(
            r#"{{"version":1,"album_id":"autre","racine":"{}"}}"#,
            leurre.display().to_string().replace('\\', "\\\\")
        ),
    )
    .unwrap();
    // Plus de lieu valide, plus de root : la recherche voisine trouve
    // `photos/` ? Non, les photos sont sous `photos/` du parent : le parent
    // porte `photos/a.jpg`, pas `a.jpg`. Rien n'est retenu, rien n'est faux.
    let (lu, r) = lire_resolu(&dir, &[]).unwrap();
    assert_ne!(PathBuf::from(&lu.root), leurre);
    assert_ne!(r.source, Source::Lieu);
    let (lu, _) = lire_resolu(&dir, &[photos.clone()]).unwrap();
    assert_eq!(PathBuf::from(&lu.root), photos);
}

/// Y6 : une photo retouchée hors de Booklibre devient une photo nouvelle :
/// son empreinte est remplacée, et la résolution le dit. Jamais un refus.
#[test]
fn une_photo_modifiee_devient_une_photo_nouvelle() {
    let b = base("modifiee");
    let (dir, photos, album) = album_et_photos(&b);
    crate::build::write_album_json(&dir, &album).unwrap();
    let avant = sha(&photos.join("a.jpg"));
    photo(&photos.join("a.jpg"), 200);
    let apres = sha(&photos.join("a.jpg"));
    assert_ne!(avant, apres);
    let (lu, r) = lire_resolu(&dir, &[]).unwrap();
    assert_eq!(r.modifiees, vec!["a.jpg".to_string()]);
    assert!(r
        .avertissements()
        .iter()
        .any(|a| a.starts_with("1 photo(s) changée(s)") && !a.contains("a.jpg")));
    assert_eq!(lu.photos["a.jpg"], apres);
    crate::build::write_album_json(&dir, &lu).unwrap();
    assert_eq!(lire(&dir).unwrap().photos["a.jpg"], apres);
}

/// Y6 : une empreinte vide ou mal formée, réparée à la main, se recalcule.
#[test]
fn une_empreinte_videe_a_la_main_se_recalcule() {
    let b = base("videe");
    let (dir, photos, album) = album_et_photos(&b);
    crate::build::write_album_json(&dir, &album).unwrap();
    let mut v: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(dir.join("album.json")).unwrap()).unwrap();
    v["photos"]["a.jpg"] = "".into();
    v["photos"]["b.jpg"] = "PAS-UNE-EMPREINTE".into();
    v["photos"].as_object_mut().unwrap().remove("r.jpg");
    fs::write(dir.join("album.json"), v.to_string()).unwrap();
    let (lu, r) = lire_resolu(&dir, &[]).unwrap();
    let mut rec = r.recalculees.clone();
    rec.sort();
    assert_eq!(rec, ["a.jpg", "b.jpg", "r.jpg"]);
    assert_eq!(lu.photos["a.jpg"], sha(&photos.join("a.jpg")));
    assert_eq!(lu.photos["b.jpg"], sha(&photos.join("b.jpg")));
    assert_eq!(lu.photos["r.jpg"], sha(&photos.join("r.jpg")));
}

/// L'échappatoire vérifie par empreinte : un dossier aux mêmes noms et à
/// d'autres photos est refusé, par le code que l'interface traduit.
#[test]
fn le_dossier_rechoisi_se_juge_par_empreinte() {
    let b = base("rechoisi");
    let (dir, photos, album) = album_et_photos(&b);
    crate::build::write_album_json(&dir, &album).unwrap();
    let album = lire(&dir).unwrap();
    let homonyme = base("rechoisi-homonyme").join("photos");
    photo(&homonyme.join("a.jpg"), 77);
    photo(&homonyme.join("sous/c.jpg"), 78);
    assert_eq!(
        juger_dossier_choisi(&dir, &album, &homonyme),
        Err("refus-revoir:manquantes:2:2".to_string())
    );
    // Le bon dossier, déplacé et renommé : accepté, le nom ne compte pas.
    let renomme = base("rechoisi-bon").join("autre-nom");
    fs::rename(&photos, &renomme).unwrap();
    assert_eq!(juger_dossier_choisi(&dir, &album, &renomme), Ok(()));
}

/// Le cache évite de relire : une entrée dont la taille et la date n'ont pas
/// bougé est crue, même si son empreinte a été changée à la main dans le
/// cache. Sa taille change, il relit.
#[test]
fn le_cache_evite_de_relire_et_se_perime_tout_seul() {
    let b = base("cache");
    let p = b.join("x.jpg");
    photo(&p, 1);
    let vrai = sha(&p);
    let mut c = Cache::lire(&b);
    assert_eq!(c.empreinte(&p).unwrap(), vrai);
    c.ecrire(&b);
    let mut v: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(b.join(EMPREINTES)).unwrap()).unwrap();
    let leurre = "0".repeat(64);
    let cle = p.to_string_lossy().into_owned();
    v["empreintes"][cle.as_str()]["sha256"] = leurre.clone().into();
    fs::write(b.join(EMPREINTES), v.to_string()).unwrap();
    assert_eq!(Cache::lire(&b).empreinte(&p).unwrap(), leurre);
    fs::write(&p, b"autre chose, une autre taille").unwrap();
    assert_eq!(Cache::lire(&b).empreinte(&p).unwrap(), sha(&p));
    // Illisible : jetable, on repart de rien.
    fs::write(b.join(EMPREINTES), "{pas du json").unwrap();
    assert_eq!(Cache::lire(&b).empreinte(&p).unwrap(), sha(&p));
}

/// Sonder un dossier voisin aux mêmes noms ne chasse pas l'entrée de la vraie
/// photo : le cache se tient par chemin, et la vraie ne se relit pas.
#[test]
fn sonder_un_voisin_aux_memes_noms_ne_chasse_pas_la_vraie_photo() {
    let b = base("cache-voisin");
    let (vraie, voisine) = (b.join("a/x.jpg"), b.join("b/x.jpg"));
    fs::create_dir_all(vraie.parent().unwrap()).unwrap();
    fs::create_dir_all(voisine.parent().unwrap()).unwrap();
    photo(&vraie, 1);
    photo(&voisine, 2);
    let mut c = Cache::lire(&b);
    assert_eq!(c.empreinte(&vraie).unwrap(), sha(&vraie));
    assert_eq!(c.empreinte(&voisine).unwrap(), sha(&voisine));
    assert_eq!(c.empreinte(&vraie).unwrap(), sha(&vraie));
    assert_eq!(c.empreinte(&voisine).unwrap(), sha(&voisine));
    assert_eq!(c.relues, 2, "chaque fichier haché une fois");
    c.ecrire(&b);
    let mut relu = Cache::lire(&b);
    relu.empreinte(&vraie).unwrap();
    relu.empreinte(&voisine).unwrap();
    assert_eq!(relu.relues, 0, "le cache écrit les tient tous les deux");
}

/// Une recherche voisine dans un dossier encombré reste bornée : des
/// centaines de dossiers étrangers et un album dont les photos ne sont nulle
/// part se résolvent vite, sans rien hacher.
#[test]
fn une_recherche_sans_issue_reste_bornee() {
    // L'album est assez profond pour que ses trois parents restent dans la
    // base : sinon la recherche visite le dossier temporaire partagé, et y
    // hache, à bon droit, les photos homonymes des autres tests (sur un Mac
    // dont le dossier temporaire dépasse `ENFANTS_MAX`, elle s'y arrêtait,
    // et le test passait par hasard).
    let b = base("encombre").join("x/y/z");
    let (dir, photos, mut album) = album_et_photos(&b);
    // Les photos ont disparu : seule la recherche voisine reste.
    fs::remove_dir_all(&photos).unwrap();
    let _ = fs::remove_file(dir.join(LIEU));
    for i in 0..600 {
        fs::create_dir_all(b.join(format!("etranger-{i:04}"))).unwrap();
    }
    album.root.clear();
    let t = std::time::Instant::now();
    let r = resoudre(&dir, &mut album, &[]);
    assert!(r.racine.is_none());
    assert!(
        t.elapsed() < std::time::Duration::from_secs(2),
        "{:?}",
        t.elapsed()
    );
    assert!(!dir.join(EMPREINTES).exists(), "rien n'a été haché");
}

/// Un `src` qui sort de la racine n'est jamais haché.
#[test]
fn un_src_hors_racine_n_est_pas_lu() {
    let b = base("evasion");
    let (dir, photos, mut album) = album_et_photos(&b);
    photo(&b.join("secret.jpg"), 5);
    album.spreads[0]
        .slots
        .push(Slot::new("../secret.jpg".into(), [0.5, 0.5]));
    crate::build::write_album_json(&dir, &album).unwrap();
    let lu = lire(&dir).unwrap();
    assert!(!lu.photos.contains_key("../secret.jpg"));
    assert_eq!(PathBuf::from(lu.root), photos);
}

/// `lire` refuse un schéma futur avant de rien désérialiser, sans écrire.
#[test]
fn lire_refuse_un_schema_futur_sans_ecrire() {
    let b = base("futur");
    let texte = format!(
        r#"{{"version":{},"title":"x","trim_mm":{{"w":210,"h":210}},"bleed_mm":3,"spreads":[{{"template":"inconnu","slots":[],"objets":[{{"contenu":{{"type":"hologramme"}}}}]}}]}}"#,
        crate::model::SCHEMA + 1
    );
    fs::write(b.join("album.json"), &texte).unwrap();
    let e = lire(&b).unwrap_err();
    assert!(e.is::<crate::build::SchemaTropRecent>(), "{e:#}");
    assert_eq!(fs::read_to_string(b.join("album.json")).unwrap(), texte);
    assert!(!b.join(LIEU).exists());
}

/// Le dossier d'un album reçu porte son titre : le journal ne le répète pas.
#[test]
fn une_ecriture_ratee_ne_nomme_pas_l_album() {
    let d = std::env::temp_dir().join("Anniversaire surprise de Mamie Lucette chez Bernadette");
    let e = ecrire_atomique(&d, LIEU, "{}").unwrap_err();
    assert!(format!("{e:#}").contains("Lucette"));
    let dit = echec(LIEU, &e);
    assert!(
        dit.starts_with("lieu.json : écriture ratée (os error "),
        "{dit}"
    );
    assert!(!dit.contains("Lucette") && !dit.contains("Anniversaire"));
}
