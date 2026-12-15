//! Le prévol dans la langue des outils : toutes les clés en anglais, **traduites
//! au bord** (le noyau garde les siennes, que l'app et la CLI lisent). Seules les
//! clés changent ; les valeurs de `cause` et de `remedy` restent la phrase de
//! référence du moteur, en français, et `message_codes` donne les mêmes phrases
//! en codes et en valeurs pour qui veut les écrire autrement.

use booklibre_core::prevol::PrevolReport;
use serde_json::{json, Map, Value};

/// Une clé du prévol, en anglais. Une clé inconnue passe telle quelle.
fn cle(k: &str) -> &str {
    match k {
        "profil" => "profile",
        "bloquants" => "blocking_count",
        "avertissements" => "warning_count",
        "fiche" => "summary",
        "reserves" => "caveats",
        "defauts" => "defects",
        "acquittement" => "below_threshold_pages",
        "regle" => "rule",
        "bloquant" => "blocking",
        "planche" => "spread",
        "remede" => "remedy",
        "phrase" => "message_codes",
        "valeurs" => "values",
        "imprimeur" => "printer",
        "format_page_mm" => "page_size_mm",
        "produit" => "product",
        "planches" => "spreads",
        "pages_interieur" => "interior_pages",
        "pages_fichier" => "file_pages",
        "fond_perdu_mm" => "bleed_mm",
        "zone_sure_mm" => "safe_zone_mm",
        "feuille_couverture_mm" => "cover_sheet_mm",
        "espace" => "colour_space",
        "conformite" => "conformance",
        "fichiers" => "files",
        "fichier" => "file",
        "dos_mm" => "spine_mm",
        "grammage_g_m2" => "paper_gsm",
        "resolution_cible_dpi" => "target_dpi",
        // Les valeurs que les phrases en codes portent.
        "marge_mm" => "margin_mm",
        "sure_mm" => "safe_mm",
        "requis_mm" => "required_mm",
        "depasse_mm" => "overshoot_mm",
        "sort_mm" => "sticks_out_mm",
        "bord_mm" => "border_mm",
        "pas" => "step",
        "objets" => "objects",
        "planches_min" => "spreads_min",
        "planches_max" => "spreads_max",
        "annoncee" => "announced",
        "trouvee" => "found",
        _ => k,
    }
}

fn traduire(v: Value) -> Value {
    match v {
        Value::Object(o) => {
            let mut sortie = Map::new();
            for (k, v) in o {
                sortie.insert(cle(&k).to_string(), traduire(v));
            }
            Value::Object(sortie)
        }
        Value::Array(a) => Value::Array(a.into_iter().map(traduire).collect()),
        autre => autre,
    }
}

/// Le rapport de prévol, clés en anglais. Un défaut porte `spread` (à partir de
/// 1, comme les outils) et `slot` (à partir de 1 aussi, là où le moteur écrit
/// `case` à partir de 0).
pub fn prevol(rapport: &PrevolReport) -> Value {
    let mut v = serde_json::to_value(rapport).unwrap_or(Value::Null);
    if let Some(defauts) = v.get_mut("defauts").and_then(Value::as_array_mut) {
        for d in defauts {
            if let Some(o) = d.as_object_mut() {
                if let Some(c) = o.remove("case").and_then(|c| c.as_u64()) {
                    o.insert("slot".into(), json!(c + 1));
                }
            }
        }
    }
    traduire(v)
}

pub const NOTE_PREVOL: &str = "`spread` and `slot` count from 1, as in these tools. `blocking: \
    true` defects stop the printer; the others are warnings, or (rule `resolution`) the author's \
    call. `cause` and `remedy` are the engine's reference sentences, in French; `message_codes` \
    carries the same sentences as codes and values.";
