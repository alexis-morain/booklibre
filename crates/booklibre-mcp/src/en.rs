//! Le prévol dans la langue des outils : toutes les clés en anglais, **traduites
//! au bord** (le noyau garde les siennes, que l'app et la CLI lisent). Seules les
//! clés changent ; les phrases (`cause`, `remedy`, les réserves et les notes)
//! s'écrivent en anglais depuis les codes du moteur (`en_phrases.rs`, la copie de
//! `moteur.ts`), et `message_codes` donne les mêmes phrases en codes et en
//! valeurs pour qui veut les écrire autrement. Un code que ce build ne connaît
//! pas (un moteur plus récent) garde le français du moteur plutôt qu'un trou.

use crate::en_phrases::{PHRASES_EN, TEXTES_EN};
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

/// Une phrase anglaise remplie, ou `None` quand le code est inconnu ou qu'un
/// trou n'a pas de valeur : une phrase à moitié remplie dirait moins que le
/// français du moteur.
fn remplir(code: &str, valeurs: &Map<String, Value>) -> Option<String> {
    let modele = PHRASES_EN.iter().find(|(c, _)| *c == code)?.1;
    let mut sortie = String::with_capacity(modele.len());
    let mut reste = modele;
    while let Some(debut) = reste.find('{') {
        sortie.push_str(&reste[..debut]);
        let fin = reste[debut..].find('}')? + debut;
        let nom = &reste[debut + 1..fin];
        sortie.push_str(valeurs.get(nom)?.as_str()?);
        reste = &reste[fin + 1..];
    }
    sortie.push_str(reste);
    Some(sortie)
}

/// Un texte fixe du moteur (note, réserve), en anglais s'il est connu.
fn texte(fr: &str) -> String {
    TEXTES_EN
        .iter()
        .find(|(k, _)| *k == fr)
        .map_or_else(|| fr.to_string(), |(_, en)| (*en).to_string())
}

/// Le rapport (JSON du moteur, clés françaises) avec ses phrases en anglais et
/// ses clés traduites. Séparé de [`prevol`] pour se tester sans moteur.
fn rapport_en_anglais(mut v: Value) -> Value {
    if let Some(defauts) = v.get_mut("defauts").and_then(Value::as_array_mut) {
        for d in defauts {
            let Some(o) = d.as_object_mut() else { continue };
            if let Some(c) = o.remove("case").and_then(|c| c.as_u64()) {
                o.insert("slot".into(), json!(c + 1));
            }
            // Les phrases d'abord, tant que les valeurs portent encore leurs
            // noms français : `traduire` les renomme ensuite.
            let Some(p) = o.get("phrase").cloned() else {
                continue;
            };
            let valeurs = p
                .get("valeurs")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default();
            for (champ, code) in [("cause", "cause"), ("remede", "remede")] {
                if let Some(en) = p
                    .get(code)
                    .and_then(Value::as_str)
                    .and_then(|c| remplir(c, &valeurs))
                {
                    o.insert(champ.into(), json!(en));
                }
            }
        }
    }
    for liste in ["reserves", "notes"] {
        if let Some(a) = v.get_mut(liste).and_then(Value::as_array_mut) {
            for t in a {
                if let Some(fr) = t.as_str() {
                    *t = json!(texte(fr));
                }
            }
        }
    }
    traduire(v)
}

/// Le rapport de prévol, clés et phrases en anglais. Un défaut porte `spread`
/// (à partir de 1, comme les outils) et `slot` (à partir de 1 aussi, là où le
/// moteur écrit `case` à partir de 0).
pub fn prevol(rapport: &PrevolReport) -> Value {
    rapport_en_anglais(serde_json::to_value(rapport).unwrap_or(Value::Null))
}

pub const NOTE_PREVOL: &str = "`spread` and `slot` count from 1, as in these tools. `blocking: \
    true` defects stop the printer; the others are warnings, or (rule `resolution`) the author's \
    call. `cause` and `remedy` are in English, written from the engine's codes (a code this \
    build does not know keeps the engine's French); the remedies are worded for the Booklibre \
    app's screens, so map them to the tools here. `message_codes` carries the same sentences as \
    codes and values.";

#[cfg(test)]
mod tests {
    use super::*;
    use booklibre_core::prevol::{NOTE_PDF_X4, NOTE_PHOTOS_INTROUVABLES, PHRASES};

    /// Les noms des trous d'un modèle.
    fn trous(modele: &str) -> Vec<&str> {
        modele
            .split('{')
            .skip(1)
            .filter_map(|m| m.split('}').next())
            .collect()
    }

    #[test]
    fn chaque_code_du_prevol_a_sa_phrase_anglaise() {
        for (code, valeurs) in PHRASES {
            let (_, en) = PHRASES_EN
                .iter()
                .find(|(c, _)| c == code)
                .unwrap_or_else(|| panic!("pas de phrase anglaise pour le code {code}"));
            for t in trous(en) {
                assert!(
                    valeurs.contains(&t),
                    "{code} : le trou {{{t}}} n'est pas une valeur que le moteur donne ({valeurs:?})"
                );
            }
            // Pas de phrase vide, pas de reste de français évident.
            assert!(!en.trim().is_empty(), "{code}");
        }
        for (code, _) in PHRASES_EN {
            assert!(
                PHRASES.iter().any(|(c, _)| c == code),
                "{code} : une phrase anglaise sans code dans le moteur"
            );
        }
    }

    #[test]
    fn chaque_note_et_chaque_reserve_a_sa_traduction() {
        let mut fixes: Vec<&str> = vec![NOTE_PDF_X4, NOTE_PHOTOS_INTROUVABLES];
        for p in booklibre_core::printer::PrinterProfile::tous() {
            fixes.extend(p.reserves.iter().copied());
        }
        for fr in fixes {
            assert!(
                TEXTES_EN.iter().any(|(k, _)| *k == fr),
                "pas de traduction pour : {fr}"
            );
        }
    }

    fn defaut(code_cause: &str, code_remede: &str, valeurs: Value) -> Value {
        json!({
            "defauts": [{
                "regle": "resolution", "bloquant": false, "planche": 3, "case": 1,
                "cause": "FR cause", "remede": "FR remède",
                "phrase": {"cause": code_cause, "remede": code_remede, "valeurs": valeurs},
            }],
            "reserves": [NOTE_PHOTOS_INTROUVABLES],
        })
    }

    #[test]
    fn un_defaut_se_lit_en_anglais_avec_ses_valeurs() {
        let v = rapport_en_anglais(defaut(
            "resolution",
            "resolution.case",
            json!({"src": "a.jpg", "ppi": "180", "imprimeur": "Cloudprinter", "min_ppi": "250"}),
        ));
        let d = &v["defects"][0];
        assert_eq!(
            d["cause"],
            "a.jpg would print at 180 ppi in this cell, Cloudprinter requires 250"
        );
        assert_eq!(
            d["remedy"],
            "put it in a smaller cell, replace it, or remove it"
        );
        assert_eq!(d["slot"], 2);
        assert_eq!(d["spread"], 3);
        // Les valeurs voyagent sous leurs noms anglais.
        assert_eq!(d["message_codes"]["values"]["min_ppi"], "250");
        assert_eq!(
            v["caveats"][0],
            "photo folder not found: the effective resolution could not be checked"
        );
    }

    #[test]
    fn un_code_inconnu_ou_une_valeur_manquante_garde_le_francais() {
        let v = rapport_en_anglais(defaut("code_du_futur", "resolution.case", json!({})));
        assert_eq!(v["defects"][0]["cause"], "FR cause");
        // Une valeur qui manque : mieux vaut le français que « would print at {ppi} ».
        let v = rapport_en_anglais(defaut("resolution", "resolution.case", json!({"src": "a"})));
        assert_eq!(v["defects"][0]["cause"], "FR cause");
        assert_eq!(
            v["defects"][0]["remedy"],
            "put it in a smaller cell, replace it, or remove it"
        );
    }
}
