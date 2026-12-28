//! Ce que l'historique de l'app dit d'un geste de l'IA (« IA : légende,
//! planche 4 »), en français et en anglais : l'app choisit selon sa langue.
//! Les noms d'outils restent pour l'appelant ; ceci est pour la personne.

use crate::ops::Op;
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Libelle {
    pub fr: String,
    pub en: String,
}

/// Le nom d'un geste, par son outil. Un outil inconnu garde son nom.
fn nom(outil: &str) -> (&str, &str) {
    match outil {
        "remove_photo" => ("photo retirée", "photo removed"),
        "add_photo" => ("photo ajoutée", "photo added"),
        "move_photo" => ("photo déplacée", "photo moved"),
        "swap_photos" => ("photos échangées", "photos swapped"),
        "place_photo" => ("photo posée", "photo placed"),
        "rescue_photo" => ("photo repêchée", "photo rescued"),
        "change_layout" => ("disposition", "layout"),
        "set_crop" => ("recadrage", "crop"),
        "set_photo_look" => ("allure de la photo", "photo look"),
        "set_adjustments" => ("réglages de la photo", "photo adjustments"),
        "set_photo_caption" => ("légende", "caption"),
        "set_chapter_title" => ("titre de chapitre", "chapter title"),
        "set_page_text" => ("texte de la page", "page text"),
        "date_captions" => ("dates sous les photos", "dates under the photos"),
        "move_spread" => ("planche déplacée", "spread moved"),
        "duplicate_spread" => ("planche dupliquée", "spread duplicated"),
        "insert_spread" => ("planche insérée", "spread inserted"),
        "remove_spread" => ("planche supprimée", "spread removed"),
        "lock_spread" => ("planche figée", "spread locked"),
        "restore_spread" => ("planche rendue à l’automatique", "spread restored"),
        "set_cover" => ("couverture", "cover"),
        "set_background" => ("fond de page", "page background"),
        "set_half_title" => ("page de garde", "half-title"),
        "set_colophon" => ("colophon", "colophon"),
        "rename_album" => ("titre de l’album", "album title"),
        "fill_empty_slots" => ("cases vides remplies", "empty slots filled"),
        "add_text_block" => ("bloc de texte ajouté", "text block added"),
        "add_ornament" => ("ornement ajouté", "ornament added"),
        "add_sticker" => ("sticker ajouté", "sticker added"),
        "add_map" => ("carte ajoutée", "map added"),
        "set_map" => ("carte réglée", "map settings"),
        "update_object" => ("objet modifié", "object changed"),
        "nudge_object" => ("objet déplacé", "object nudged"),
        "duplicate_object" => ("objet dupliqué", "object duplicated"),
        "copy_object_to_spread" => ("objet copié", "object copied"),
        "remove_object" => ("objet supprimé", "object removed"),
        "set_theme" => ("thème", "theme"),
        autre => (autre, autre),
    }
}

/// Le libellé d'un outil, avec la planche quand le geste en vise une.
pub fn de_l_outil(outil: &str, planche: Option<u64>) -> Libelle {
    let (fr, en) = nom(outil);
    match planche {
        Some(n) => Libelle {
            fr: format!("{fr}, planche {n}"),
            en: format!("{en}, spread {n}"),
        },
        None => Libelle {
            fr: fr.to_string(),
            en: en.to_string(),
        },
    }
}

/// Le libellé d'un lot : son geste quand il n'y en a qu'un, sinon le compte.
pub fn des_ops(ops: &[Op]) -> Libelle {
    match ops {
        [op] => {
            let v = serde_json::to_value(op).unwrap_or_default();
            de_l_outil(&op.nom(), v.get("spread").and_then(|s| s.as_u64()))
        }
        _ => Libelle {
            fr: format!("{} retouches", ops.len()),
            en: format!("{} edits", ops.len()),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_geste_se_nomme_avec_sa_planche_et_un_lot_se_compte() {
        let op: Op = serde_json::from_value(serde_json::json!({
            "op": "set_photo_caption", "spread": 4, "slot": 1, "text": "x"
        }))
        .unwrap();
        assert_eq!(
            des_ops(std::slice::from_ref(&op)),
            Libelle {
                fr: "légende, planche 4".into(),
                en: "caption, spread 4".into()
            }
        );
        assert_eq!(des_ops(&[op.clone(), op]).fr, "2 retouches");
        assert_eq!(de_l_outil("set_theme", None).en, "theme");
    }

    /// Chaque geste d'`apply_edits` a un nom pour la personne, pas son nom d'outil.
    #[test]
    fn chaque_op_a_un_nom() {
        use rmcp::schemars;
        let schema = serde_json::to_value(schemars::schema_for!(Op)).unwrap();
        let texte = schema.to_string();
        let outils: Vec<&str> = texte
            .split("\"const\":\"")
            .skip(1)
            .filter_map(|s| s.split('"').next())
            .collect();
        assert!(
            outils.len() >= 30,
            "le schéma ne nomme pas les ops : {outils:?}"
        );
        for outil in outils {
            assert_ne!(
                nom(outil).0,
                outil,
                "{outil} n'a pas de nom pour la personne"
            );
        }
    }
}
