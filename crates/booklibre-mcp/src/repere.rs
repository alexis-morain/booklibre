//! Le repère des outils : **millimètres, origine en haut à gauche de la
//! planche**, la planche étant sa feuille entière, fond perdu compris : c'est
//! l'image de `view_spread`, pixel pour pixel (1600 px pour la largeur de la
//! feuille). `x` croît vers la droite, `y` vers le bas, une boîte se donne par
//! son **coin haut gauche**, un angle positif tourne **dans le sens inverse des
//! aiguilles d'une montre**, autour du centre de la boîte, comme on le voit.
//!
//! Le moteur, lui, a son origine en bas à gauche et son `y` vers le haut. La
//! conversion se fait ici, au bord, une fois : ni le noyau ni ses vecteurs de
//! parité ne la connaissent.

use booklibre_core::pdf::{Rect, SpreadGeometry};
use serde_json::{json, Value};

#[derive(Clone, Copy)]
pub struct Repere {
    pub hauteur: f64,
    pub largeur: f64,
}

impl Repere {
    pub fn de(g: &SpreadGeometry) -> Repere {
        Repere {
            hauteur: g.media_h,
            largeur: g.media_w,
        }
    }

    /// Un `y` du moteur vers l'outil, ou l'inverse (le retournement est son
    /// propre inverse).
    pub fn y(&self, y: f64) -> f64 {
        self.hauteur - y
    }

    /// Une boîte du moteur vers l'outil, ou l'inverse.
    pub fn boite(&self, r: &Rect) -> Rect {
        Rect {
            x: r.x,
            y: self.hauteur - (r.y + r.h),
            w: r.w,
            h: r.h,
        }
    }

    /// Une boîte arrondie au centième de millimètre, pour la sortie : un
    /// nombre lu par une IA n'a pas besoin de quinze décimales.
    pub fn boite_json(&self, r: &Rect) -> Value {
        let b = self.boite(r);
        json!({"x": arrondi(b.x), "y": arrondi(b.y), "w": arrondi(b.w), "h": arrondi(b.h)})
    }
}

pub fn arrondi(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

/// Convertit une scène sérialisée du moteur dans le repère des outils : le
/// `rect` de chaque objet, et le point d'ancrage (`at`) de ses textes. Les
/// `dy_mm` des lignes sont déjà « sous l'ancre, vers le bas », donc inchangés.
pub fn scene_haut_gauche(scene: &mut Value, r: &Repere) {
    let Some(objets) = scene.get_mut("objects").and_then(Value::as_array_mut) else {
        return;
    };
    for o in objets {
        let champ = |o: &Value, k: &str| o.pointer(&format!("/rect/{k}")).and_then(Value::as_f64);
        if let (Some(x), Some(y), Some(w), Some(h)) =
            (champ(o, "x"), champ(o, "y"), champ(o, "w"), champ(o, "h"))
        {
            o["rect"] = r.boite_json(&Rect { x, y, w, h });
        }
        if let Some(at) = o.pointer_mut("/role/at") {
            if let (Some(x), Some(y)) = (
                at.get("x").and_then(Value::as_f64),
                at.get("y").and_then(Value::as_f64),
            ) {
                *at = json!({"x": arrondi(x), "y": arrondi(r.y(y))});
            }
        }
    }
}

/// Ce que dit la documentation, une fois : la phrase que les descriptions
/// d'outils et `read_spread` citent.
pub const UNITES: &str =
    "millimetres, origin at the TOP-LEFT of the spread sheet (bleed included), \
x to the right, y downwards: the same frame as the view_spread image. A box is its top-left \
corner (x, y) plus w and h; an angle is in degrees, counter-clockwise as seen, around the box's \
centre. The fold is the vertical line x = sheet_w / 2.";
