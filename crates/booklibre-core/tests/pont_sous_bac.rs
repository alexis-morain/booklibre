//! Le pont sous le lieu du bac à sable du Store (I-s4).
//!
//! Un binaire de test à lui seul : il pose `APP_SANDBOX_CONTAINER_ID` et
//! `TMPDIR` comme le système le fait pour un processus sandboxé, ce qu'aucun
//! autre test ne doit voir. Le conteneur est imité par un dossier court sous
//! `/tmp` : la vraie longueur (87 octets pour `alex-pack`) est tenue par les
//! tests de `lieu_du_pont`, et la vraie mise en bac à sable par la preuve sur
//! la build `mas`.
#![cfg(unix)]

use booklibre_core::{lieu_du_pont, pont};
use serde_json::json;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::Duration;

#[test]
fn le_pont_parle_sous_le_lieu_du_bac_a_sable() {
    let conteneur = std::path::PathBuf::from(format!("/tmp/blb-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&conteneur);
    let tmp = conteneur.join("Data/tmp");
    std::fs::create_dir_all(&tmp).unwrap();
    // SAFETY: ce binaire ne porte que ce test, aucun autre fil ne lit
    // l'environnement à cet instant.
    unsafe {
        std::env::set_var("APP_SANDBOX_CONTAINER_ID", "fr.morain.colophon");
        std::env::set_var("TMPDIR", format!("{}/", tmp.display()));
    }
    assert!(lieu_du_pont::sous_bac_a_sable());

    let ecoute = Arc::new(pont::Ecoute::ouvrir().expect("écoute sous le lieu du bac"));
    let adresse = std::path::PathBuf::from(ecoute.adresse());
    // `<conteneur>/Data/tmp/p/<16 hex>.sock`, et pas le nom d'I-s2.
    assert_eq!(adresse.parent(), Some(tmp.join("p").as_path()));
    let nom = adresse.file_name().unwrap().to_string_lossy().into_owned();
    assert_eq!(nom.len(), "0123456789abcdef.sock".len(), "{nom}");
    assert!(!adresse.to_string_lossy().contains("booklibre-pont-"));
    use std::os::unix::fs::PermissionsExt;
    let mode = std::fs::metadata(tmp.join("p"))
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o700);

    let jeton = pont::jeton().unwrap();
    let arret = Arc::new(AtomicBool::new(false));
    let (e, j, a) = (ecoute.clone(), jeton.clone(), arret.clone());
    std::thread::spawn(move || pont::servir(e, j, a, Arc::new(|d| json!({"ok": true, "echo": d}))));

    let acces = pont::Acces {
        adresse: ecoute.adresse(),
        jeton,
    };
    let r = pont::demander(
        &acces,
        std::process::id(),
        &json!({"type": "lire"}),
        Duration::from_secs(5),
    )
    .expect("réponse de l'app");
    assert_eq!(r, json!({"ok": true, "echo": {"type": "lire"}}));

    // Un autre dossier `p`, même privé et à nous, n'est pas le nôtre.
    let ailleurs = conteneur.join("autre/p");
    std::fs::create_dir_all(&ailleurs).unwrap();
    std::fs::set_permissions(&ailleurs, std::fs::Permissions::from_mode(0o700)).unwrap();
    let faux = pont::Acces {
        adresse: ailleurs
            .join("0123456789abcdef.sock")
            .to_string_lossy()
            .into_owned(),
        jeton: acces.jeton.clone(),
    };
    let e = pont::demander(
        &faux,
        std::process::id(),
        &json!({}),
        Duration::from_secs(5),
    )
    .unwrap_err();
    assert!(e.to_string().contains("hors du dossier du pont"), "{e}");

    arret.store(true, std::sync::atomic::Ordering::SeqCst);
    ecoute.reveiller();
    drop(ecoute);
    let _ = std::fs::remove_dir_all(&conteneur);
}
