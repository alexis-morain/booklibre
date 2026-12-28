//! La place qu'une photo prend dans sa case, quand la main l'a rétrécie.
//!
//! `Slot::cadre` dit cette place en fractions de la case (`[x, y, w, h]`, coin
//! haut gauche, y vers le bas, comme `focal`), dans le repère de la case : une
//! case carnet garde son angle et son bord. Absent, la photo remplit sa case.
//!
//! [`fenetre`] est la seule porte vers des millimètres : la scène, le PDF, la
//! couverture et le prévol la prennent, et `cadre.ts::fenetre` en est le port.

use crate::pdf::{Point, Rect};
use crate::scene::tourner;

/// En dessous, une photo ne se lit plus : le petit côté ne descend pas plus
/// bas, sauf dans une case qui est déjà plus petite.
pub const CADRE_MIN_MM: f64 = 20.0;

/// Le cadre tel qu'il s'imprime dans une case de `w` × `h` mm : `None` quand la
/// photo remplit sa case. Lecture tolérante, `album.json` se répare à la main :
/// une valeur illisible ou une taille nulle s'ignore, un cadre trop petit
/// grandit dans ses proportions, un cadre qui déborde rentre dans la case.
pub fn borner(cadre: Option<[f64; 4]>, w: f64, h: f64) -> Option<[f64; 4]> {
    let [x, y, cw, ch] = cadre?;
    if ![x, y, cw, ch].iter().all(|v| v.is_finite()) || cw <= 0.0 || ch <= 0.0 {
        return None;
    }
    let k = (CADRE_MIN_MM.min(w) / (cw * w))
        .max(CADRE_MIN_MM.min(h) / (ch * h))
        .max(1.0);
    let (cw, ch) = ((cw * k).min(1.0), (ch * k).min(1.0));
    if cw >= 1.0 && ch >= 1.0 {
        return None;
    }
    Some([x.clamp(0.0, 1.0 - cw), y.clamp(0.0, 1.0 - ch), cw, ch])
}

/// La fenêtre réelle de la photo dans la case `r`, tournée de `angle` degrés
/// autour de son centre. Elle porte le même angle, autour du sien. Sans cadre,
/// la case elle-même, au bit.
pub fn fenetre(r: &Rect, angle: f64, cadre: Option<[f64; 4]>) -> Rect {
    let Some([x, y, w, h]) = borner(cadre, r.w, r.h) else {
        return *r;
    };
    let f = Rect {
        x: r.x + x * r.w,
        y: r.y + (1.0 - y - h) * r.h,
        w: w * r.w,
        h: h * r.h,
    };
    if angle == 0.0 {
        return f;
    }
    let centre = |r: &Rect| Point {
        x: r.x + r.w / 2.0,
        y: r.y + r.h / 2.0,
    };
    let c = tourner(centre(&f), centre(r), angle);
    Rect {
        x: c.x - f.w / 2.0,
        y: c.y - f.h / 2.0,
        ..f
    }
}

/// Lit la clé sans jamais faire échouer l'ouverture : ce qui n'est pas quatre
/// nombres est une photo pleine.
pub(crate) fn lire<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<[f64; 4]>, D::Error> {
    let v: serde_json::Value = serde::Deserialize::deserialize(d)?;
    Ok(serde_json::from_value(v).ok())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Slot;

    const CASE: Rect = Rect {
        x: 10.0,
        y: 20.0,
        w: 120.0,
        h: 80.0,
    };

    fn proche(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-9, "{a} contre {b}");
    }

    #[test]
    fn sans_cadre_la_case_au_bit() {
        for cadre in [None, Some([0.0, 0.0, 1.0, 1.0])] {
            let f = fenetre(&CASE, 4.0, cadre);
            assert_eq!([f.x, f.y, f.w, f.h], [CASE.x, CASE.y, CASE.w, CASE.h]);
        }
    }

    /// L'origine est en haut : y = 0 colle la photo au haut de sa case, donc au
    /// plus grand y du moteur.
    #[test]
    fn le_cadre_part_du_haut_gauche() {
        let f = fenetre(&CASE, 0.0, Some([0.0, 0.0, 0.5, 0.5]));
        assert_eq!([f.x, f.y, f.w, f.h], [10.0, 60.0, 60.0, 40.0]);
        let f = fenetre(&CASE, 0.0, Some([0.5, 0.5, 0.5, 0.5]));
        assert_eq!([f.x, f.y, f.w, f.h], [70.0, 20.0, 60.0, 40.0]);
    }

    #[test]
    fn un_cadre_abime_se_borne_ou_s_ignore() {
        let nan = f64::NAN;
        for c in [
            [nan, 0.0, 0.5, 0.5],
            [0.0, 0.0, f64::INFINITY, 0.5],
            [0.0, 0.0, 0.0, 0.5],
            [0.0, 0.0, 0.5, -1.0],
            [0.3, 0.3, 4.0, 4.0],
        ] {
            assert_eq!(borner(Some(c), 120.0, 80.0), None, "{c:?}");
        }
        assert_eq!(
            borner(Some([-3.0, 9.0, 0.5, 0.5]), 120.0, 80.0),
            Some([0.0, 0.5, 0.5, 0.5])
        );
    }

    /// Le plancher se lit en millimètres, garde les proportions, et une case
    /// déjà plus petite que lui reste pleine.
    #[test]
    fn trop_petit_grandit_dans_ses_proportions() {
        let [_, _, w, h] = borner(Some([0.0, 0.0, 0.1, 0.1]), 120.0, 80.0).unwrap();
        proche(h * 80.0, CADRE_MIN_MM);
        proche(w, h);
        assert_eq!(borner(Some([0.0, 0.0, 0.5, 0.5]), 15.0, 15.0), None);
    }

    /// Case tournée : les coins de la photo restent dans la case tournée, et
    /// le coin haut gauche du cadre est celui de la case.
    #[test]
    fn une_case_tournee_retrecit_dans_son_repere() {
        let f = fenetre(&CASE, 10.0, Some([0.0, 0.0, 0.5, 0.5]));
        let (a, b) = (
            crate::scene::corners(&f, 10.0)[3],
            crate::scene::corners(&CASE, 10.0)[3],
        );
        proche(a.x, b.x);
        proche(a.y, b.y);
    }

    #[test]
    fn la_cle_illisible_n_empeche_pas_d_ouvrir() {
        for c in ["null", "[0.1,0.2]", "\"grand\"", "[0,0,null,1]", "{}"] {
            let s: Slot = serde_json::from_str(&format!(
                r#"{{"src":"a.jpg","focal":[0.5,0.5],"cadre":{c}}}"#
            ))
            .unwrap();
            assert!(s.cadre.is_none(), "{c}");
        }
        let s: Slot =
            serde_json::from_str(r#"{"src":"a","focal":[0.5,0.5],"cadre":[0,0.5,0.5,0.5]}"#)
                .unwrap();
        assert_eq!(s.cadre, Some([0.0, 0.5, 0.5, 0.5]));
        let pleine = serde_json::to_string(&Slot::new("a".into(), [0.5, 0.5])).unwrap();
        assert!(!pleine.contains("cadre"));
    }
}
