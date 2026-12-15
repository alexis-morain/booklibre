//! L'essai à blanc : un geste appliqué en mémoire, jamais écrit. Ce module dit
//! ce qui changerait (`comparer`) et dessine les planches touchées (`apercu`).

use crate::rendu;
use booklibre_core::model::Album;
use serde_json::{json, Map, Value};
use std::path::Path;

/// Combien de planches un aperçu dessine, au plus.
pub const PLANCHES_VUES: usize = 3;
/// Combien de champs changés le diff nomme, au plus.
const CHANGEMENTS_MAX: usize = 60;

/// Une valeur trop longue pour un diff se résume.
fn court(v: &Value) -> Value {
    let t = v.to_string();
    if t.chars().count() <= 160 {
        return v.clone();
    }
    match v {
        Value::Array(a) => json!(format!("(list of {})", a.len())),
        Value::Object(o) => json!(format!("(object of {} fields)", o.len())),
        _ => json!(format!("(text of {} characters)", t.chars().count())),
    }
}

/// Les feuilles qui diffèrent, chemin à points ; les listes se comptent à
/// partir de 1, comme tout ce que l'appelant lit.
fn feuilles(chemin: &str, a: &Value, b: &Value, sortie: &mut Vec<(String, Value, Value)>) {
    if a == b {
        return;
    }
    let sous = |k: &str| {
        if chemin.is_empty() {
            k.to_string()
        } else {
            format!("{chemin}.{k}")
        }
    };
    match (a, b) {
        (Value::Object(x), Value::Object(y)) => {
            let mut cles: Vec<&String> = x.keys().chain(y.keys()).collect();
            cles.sort();
            cles.dedup();
            for k in cles {
                feuilles(
                    &sous(k),
                    x.get(k).unwrap_or(&Value::Null),
                    y.get(k).unwrap_or(&Value::Null),
                    sortie,
                );
            }
        }
        (Value::Array(x), Value::Array(y)) if x.len() == y.len() => {
            for (i, (p, q)) in x.iter().zip(y).enumerate() {
                feuilles(&sous(&(i + 1).to_string()), p, q, sortie);
            }
        }
        _ => sortie.push((chemin.to_string(), court(a), court(b))),
    }
}

/// Ce qu'un essai a changé.
pub struct Diff {
    pub json: Value,
    /// Les planches touchées, numéros de l'album d'après, à partir de 0.
    pub touchees: Vec<usize>,
}

/// Compare l'album d'avant et celui d'après : les champs de l'album, puis les
/// planches. Le début et la fin communs des deux listes de planches sont écartés
/// (une insertion ne fait pas « changer » tout ce qui suit) ; entre les deux,
/// les planches se comparent deux à deux.
pub fn comparer(avant: &Album, apres: &Album) -> Diff {
    let (mut va, mut vb) = (
        serde_json::to_value(avant).unwrap_or(Value::Null),
        serde_json::to_value(apres).unwrap_or(Value::Null),
    );
    let sa: Vec<Value> = va["spreads"].as_array().cloned().unwrap_or_default();
    let sb: Vec<Value> = vb["spreads"].as_array().cloned().unwrap_or_default();
    if let Some(o) = va.as_object_mut() {
        o.remove("spreads");
    }
    if let Some(o) = vb.as_object_mut() {
        o.remove("spreads");
    }
    let mut champs = Vec::new();
    feuilles("", &va, &vb, &mut champs);
    let mut album = Map::new();
    for (c, de, vers) in champs {
        album.insert(c, json!({"from": de, "to": vers}));
    }

    let debut = sa.iter().zip(&sb).take_while(|(a, b)| a == b).count();
    let fin = sa[debut..]
        .iter()
        .rev()
        .zip(sb[debut..].iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    let region_a = &sa[debut..sa.len() - fin];
    let region_b = &sb[debut..sb.len() - fin];
    let mut changements: Vec<Value> = Vec::new();
    let mut tronque = false;
    let mut touchees = Vec::new();
    for (k, b) in region_b.iter().enumerate() {
        let i = debut + k;
        touchees.push(i);
        let mut f = Vec::new();
        match region_a.get(k) {
            Some(a) => feuilles("", a, b, &mut f),
            None => f.push((
                "(new spread)".to_string(),
                Value::Null,
                json!(b["template"]),
            )),
        }
        for (champ, de, vers) in f {
            if changements.len() >= CHANGEMENTS_MAX {
                tronque = true;
                break;
            }
            changements.push(json!({"spread": i + 1, "field": champ, "from": de, "to": vers}));
        }
    }
    let retirees: Vec<usize> = (region_b.len()..region_a.len())
        .map(|k| debut + k + 1)
        .collect();
    Diff {
        json: json!({
            "album": album,
            "spreads_before": sa.len(),
            "spreads_after": sb.len(),
            "spreads_touched": touchees.iter().map(|i| i + 1).collect::<Vec<_>>(),
            "spreads_removed": retirees,
            "changes": changements,
            "truncated": tronque,
            "note": "Spread numbers in `spreads_touched` and `changes` are those of the album AFTER the edit; `spreads_removed` are numbers of the album BEFORE. Paths count list items from 1.",
        }),
        touchees,
    }
}

/// Le vrai rendu des planches touchées (trois au plus) depuis l'album en
/// mémoire : le résumé pour la réponse, les PNG à joindre.
pub fn apercu(dir: &Path, apres: &Album, touchees: &[usize]) -> (Value, Vec<Vec<u8>>) {
    let vues: Vec<usize> = touchees
        .iter()
        .copied()
        .filter(|i| *i < apres.spreads.len())
        .take(PLANCHES_VUES)
        .collect();
    let mut pngs = Vec::new();
    let mut rendues = Vec::new();
    let mut erreurs = Vec::new();
    for i in &vues {
        match rendu::planche_a_blanc(dir, apres, *i) {
            Ok(v) => {
                pngs.push(v.png);
                rendues.push(i + 1);
            }
            Err(e) => erreurs.push(json!({"spread": i + 1, "error": e})),
        }
    }
    let en_plus: Vec<usize> = touchees
        .iter()
        .copied()
        .filter(|i| *i < apres.spreads.len())
        .skip(PLANCHES_VUES)
        .map(|i| i + 1)
        .collect();
    (
        json!({
            "spreads": rendues,
            "not_rendered": en_plus,
            "errors": erreurs,
            "note": "One image per spread, in this order, after the text block: the real page rendered from the in-memory state (nothing was written).",
        }),
        pngs,
    )
}
