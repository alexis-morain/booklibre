//! Deux albums composés par la 1.4.0 publiée, l'un dans un format qui se
//! commande et l'autre non, s'ouvrent sans que le livre change : l'imprimeur
//! par défaut ne touche ni la mise en page, ni le format, ni un recadrage.

use booklibre_core::build::migrate_album_folder;
use booklibre_core::model::{self, Album};
use serde_json::Value;

fn ouvre_sans_rien_changer(nom: &str, ecrit: &str) {
    let dir = std::env::temp_dir().join(format!("booklibre-1.4.0-{nom}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("album.json"), ecrit).unwrap();

    migrate_album_folder(&dir).unwrap();
    let relu = std::fs::read_to_string(dir.join("album.json")).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();

    let album: Album = serde_json::from_str(&relu).unwrap();
    assert_eq!(album.version, model::SCHEMA);
    let (avant, apres): (Value, Value) = (
        serde_json::from_str(ecrit).unwrap(),
        serde_json::to_value(&album).unwrap(),
    );
    for champ in [
        "title", "trim_mm", "bleed_mm", "spreads", "cover", "colophon",
    ] {
        assert!(!avant[champ].is_null(), "{nom} : le témoin porte {champ}");
        assert_eq!(avant[champ], apres[champ], "{nom} : {champ}");
    }
}

#[test]
fn un_album_de_la_1_4_0_s_ouvre_tel_quel() {
    ouvre_sans_rien_changer(
        "carre-21",
        include_str!("fixtures/album-1.4.0-carre-21.json"),
    );
}

#[test]
fn un_album_de_la_1_4_0_dans_un_format_qui_ne_se_commande_pas_garde_son_format() {
    ouvre_sans_rien_changer(
        "carre-30",
        include_str!("fixtures/album-1.4.0-carre-30.json"),
    );
}
