//! La place qu'une photo prend sur sa page, quand la main l'a déplacée ou
//! redimensionnée.
//!
//! `Slot::cadre` dit cette place en fractions de sa case (`[x, y, w, h]`, coin
//! haut gauche, y vers le bas, comme `focal`), dans le repère de la case : une
//! case carnet garde son angle et son bord. Il peut en sortir et la dépasser ;
//! ce qui le tient est sa **page**, fond perdu compris, donc jamais le pli
//! ([`page_de`]). Sur une couverture, c'est sa surface. Absent, la photo
//! remplit sa case.
//!
//! [`fenetre`] est la seule porte vers des millimètres : la scène, le PDF, la
//! couverture et le prévol la prennent, et `cadre.ts::fenetre` en est le port.

use crate::pdf::{Point, Rect, SpreadGeometry};
use crate::scene::{centre, tourner};

/// En dessous, une photo ne se lit plus : le petit côté ne descend pas plus
/// bas, sauf dans une case qui est déjà plus petite.
pub const CADRE_MIN_MM: f64 = 20.0;

/// Sous ce dépassement, en millimètres, rien ne bouge : une place déjà bornée
/// se relit au bit.
const RIEN_MM: f64 = 1e-9;

/// La page qui tient la photo de la case `r` : sa moitié de planche, fond
/// perdu compris. Une case à cheval sur le pli, qu'aucun gabarit ne fait, a la
/// feuille entière.
pub fn page_de(r: &Rect, g: &SpreadGeometry) -> Rect {
    let pli = g.media_w / 2.0;
    let (x, w) = if r.x >= pli - 1e-6 {
        (pli, pli)
    } else if r.x + r.w <= pli + 1e-6 {
        (0.0, pli)
    } else {
        (0.0, g.media_w)
    };
    Rect {
        x,
        y: 0.0,
        w,
        h: g.media_h,
    }
}

/// Le cadre tel qu'il s'imprime pour la case `r`, tournée de `angle` degrés,
/// dans `page` : `None` quand la photo remplit sa case. Lecture tolérante,
/// `album.json` se répare à la main : une valeur illisible ou une taille nulle
/// s'ignore, un cadre trop petit ou trop grand change dans ses proportions, un
/// cadre qui déborde rentre dans la page.
pub fn borner(cadre: Option<[f64; 4]>, r: &Rect, angle: f64, page: &Rect) -> Option<[f64; 4]> {
    let t = Tenue {
        repere: angle,
        angle,
        bord_mm: 0.0,
        page: *page,
    };
    borner_tenue(cadre, r, &t)
}

/// Ce qui borne une photo. Le cadre se lit dans le repère de la case, tourné de
/// `repere` ; la photo, elle, porte `angle` autour de son propre centre. Les
/// deux ne diffèrent que sous un habit ([`crate::habit`]) : pencher une photo
/// déplacée ne la fait pas tourner autour de sa case.
pub(crate) struct Tenue {
    pub repere: f64,
    pub angle: f64,
    pub bord_mm: f64,
    pub page: Rect,
}

impl Tenue {
    /// Le sinus et le cosinus de l'angle, sans signe.
    pub fn sin_cos(&self) -> (f64, f64) {
        if self.angle == 0.0 {
            return (0.0, 1.0);
        }
        let (s, c) = self.angle.to_radians().sin_cos();
        (s.abs(), c.abs())
    }
}

/// [`borner`], pour un angle et un bord qui ne sont pas ceux de la case.
pub(crate) fn borner_tenue(cadre: Option<[f64; 4]>, r: &Rect, t: &Tenue) -> Option<[f64; 4]> {
    let page = &t.page;
    let [x, y, cw, ch] = cadre?;
    if ![x, y, cw, ch].iter().all(|v| v.is_finite()) || cw <= 0.0 || ch <= 0.0 {
        return None;
    }
    // Sous un angle ou un bord à elle, une photo sans cadre ne remplit plus sa
    // case ([`crate::habit`]) : la case pleine est alors une place comme une autre.
    let habillee = t.angle != t.repere || t.bord_mm != 0.0;
    let pleine = |c: [f64; 4]| {
        !habillee
            && [c[0], c[1], c[2] - 1.0, c[3] - 1.0]
                .iter()
                .all(|v| v.abs() < 5e-5)
    };
    // Sa case, même quand un gabarit la pose plus près du bord que la page.
    if pleine([x, y, cw, ch]) {
        return None;
    }
    let (sin, cos) = t.sin_cos();
    // Ce que le bord blanc ajoute à cette boîte, sur chaque axe.
    let marge = 2.0 * t.bord_mm * (sin + cos);
    // La boîte droite que la photo occupe sur la page, son angle compris.
    let boite = |cw: f64, ch: f64| {
        let (w, h) = (cw * r.w, ch * r.h);
        (w * cos + h * sin, w * sin + h * cos)
    };
    let mut k = (CADRE_MIN_MM.min(r.w) / (cw * r.w))
        .max(CADRE_MIN_MM.min(r.h) / (ch * r.h))
        .max(1.0);
    let (bw, bh) = boite(cw * k, ch * k);
    if bw + marge > page.w + RIEN_MM || bh + marge > page.h + RIEN_MM {
        k *= ((page.w - marge) / bw).min((page.h - marge) / bh);
    }
    let (cw, ch) = (cw * k, ch * k);
    let (bw, bh) = boite(cw, ch);
    let c = tourner(
        Point {
            x: r.x + (x + cw / 2.0) * r.w,
            y: r.y + (1.0 - y - ch / 2.0) * r.h,
        },
        centre(r),
        t.repere,
    );
    // Ce qu'il faut ajouter à un axe pour que la boîte tienne dans la page.
    let rentrer = |c: f64, b: f64, bord: f64, taille: f64| {
        let (avant, apres) = (bord - (c - b / 2.0), c + b / 2.0 - (bord + taille));
        if avant > RIEN_MM {
            avant
        } else if apres > RIEN_MM {
            -apres
        } else {
            0.0
        }
    };
    let d = Point {
        x: rentrer(c.x, bw + marge, page.x, page.w),
        y: rentrer(c.y, bh + marge, page.y, page.h),
    };
    let (x, y) = if d.x == 0.0 && d.y == 0.0 {
        (x, y)
    } else {
        let d = tourner(d, Point { x: 0.0, y: 0.0 }, -t.repere);
        (x + d.x / r.w, y - d.y / r.h)
    };
    let c = [x, y, cw, ch];
    (!pleine(c)).then_some(c)
}

/// La fenêtre réelle de la photo de la case `r`, tournée de `angle` degrés
/// autour de son centre. Elle porte le même angle, autour du sien. Sans cadre,
/// la case elle-même, au bit.
pub fn fenetre(r: &Rect, angle: f64, cadre: Option<[f64; 4]>, page: &Rect) -> Rect {
    poser(r, angle, borner(cadre, r, angle, page))
}

/// Le rectangle qu'un cadre **déjà borné** prend dans la case `r`, dont le
/// repère est tourné de `angle`.
pub(crate) fn poser(r: &Rect, angle: f64, cadre: Option<[f64; 4]>) -> Rect {
    let Some([x, y, w, h]) = cadre else {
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
    let c = tourner(centre(&f), centre(r), angle);
    Rect {
        x: c.x - f.w / 2.0,
        y: c.y - f.h / 2.0,
        ..f
    }
}

/// L'ordre de peinture des photos d'une planche. Dès qu'une main en a posé
/// une, la plus grande passe dessous : une photo posée sur une autre ne
/// disparaît jamais entière. Sinon, celui des cases, comme toujours.
/// L'aire se compare au centième de mm² : deux cases égales gardent leur ordre
/// des deux côtés du port (`cadre.ts::ordreDePeinture`).
pub fn ordre_de_peinture(slots: &[crate::model::Slot], fenetres: &[Rect]) -> Vec<usize> {
    let mut ordre: Vec<usize> = (0..slots.len().min(fenetres.len())).collect();
    if slots.iter().any(|s| s.cadre.is_some()) {
        ordre.sort_by_key(|&i| {
            let aire = (fenetres[i].w * fenetres[i].h * 100.0).round();
            std::cmp::Reverse(aire as i64)
        });
    }
    ordre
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
            let f = fenetre(&CASE, 4.0, cadre, &CASE);
            assert_eq!([f.x, f.y, f.w, f.h], [CASE.x, CASE.y, CASE.w, CASE.h]);
        }
    }

    /// L'origine est en haut : y = 0 colle la photo au haut de sa case, donc au
    /// plus grand y du moteur.
    #[test]
    fn le_cadre_part_du_haut_gauche() {
        let f = fenetre(&CASE, 0.0, Some([0.0, 0.0, 0.5, 0.5]), &CASE);
        assert_eq!([f.x, f.y, f.w, f.h], [10.0, 60.0, 60.0, 40.0]);
        let f = fenetre(&CASE, 0.0, Some([0.5, 0.5, 0.5, 0.5]), &CASE);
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
            // Dans une surface qui est sa case, trop grand se tient plein.
            [0.3, 0.3, 4.0, 4.0],
        ] {
            assert_eq!(borner(Some(c), &CASE, 0.0, &CASE), None, "{c:?}");
        }
        assert_eq!(
            borner(Some([-3.0, 9.0, 0.5, 0.5]), &CASE, 0.0, &CASE),
            Some([0.0, 0.5, 0.5, 0.5])
        );
    }

    /// Le plancher se lit en millimètres, garde les proportions, et une case
    /// déjà plus petite que lui reste pleine.
    #[test]
    fn trop_petit_grandit_dans_ses_proportions() {
        let [_, _, w, h] = borner(Some([0.0, 0.0, 0.1, 0.1]), &CASE, 0.0, &CASE).unwrap();
        proche(h * 80.0, CADRE_MIN_MM);
        proche(w, h);
        let petite = Rect {
            w: 15.0,
            h: 15.0,
            ..CASE
        };
        assert_eq!(
            borner(Some([0.0, 0.0, 0.5, 0.5]), &petite, 0.0, &petite),
            None
        );
    }

    /// Case tournée : les coins de la photo restent dans la case tournée, et
    /// le coin haut gauche du cadre est celui de la case.
    #[test]
    fn une_case_tournee_retrecit_dans_son_repere() {
        let f = fenetre(&CASE, 10.0, Some([0.0, 0.0, 0.5, 0.5]), &PAGE);
        let (a, b) = (
            crate::scene::corners(&f, 10.0)[3],
            crate::scene::corners(&CASE, 10.0)[3],
        );
        proche(a.x, b.x);
        proche(a.y, b.y);
    }

    const PAGE: Rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 213.0,
        h: 216.0,
    };

    /// Sur sa page, la photo sort de sa case et la dépasse, jusqu'au fond
    /// perdu ; au-delà elle bute, et la place bornée se relit au bit.
    #[test]
    fn la_photo_va_jusqu_au_bord_de_sa_page() {
        let c = Some([0.5, -0.5, 0.5, 0.5]);
        assert_eq!(borner(c, &CASE, 0.0, &PAGE), c);
        let f = fenetre(&CASE, 0.0, Some([9.0, 9.0, 0.5, 0.5]), &PAGE);
        proche(f.x + f.w, PAGE.w);
        proche(f.y, 0.0);
        let grand = borner(Some([0.0, 0.0, 9.0, 9.0]), &CASE, 0.0, &PAGE);
        let f = fenetre(&CASE, 0.0, grand, &PAGE);
        proche(f.w, PAGE.w);
        proche(f.w / f.h, CASE.w / CASE.h);
        assert_eq!(borner(grand, &CASE, 0.0, &PAGE), grand);
    }

    /// Une photo penchée tient par la boîte qu'elle occupe, pas par son
    /// rectangle droit.
    #[test]
    fn une_photo_penchee_bute_par_ses_coins() {
        for c in [
            [-9.0, -9.0, 0.7, 0.7],
            [9.0, 9.0, 1.4, 1.4],
            [0.0, 0.0, 9.0, 9.0],
        ] {
            let f = fenetre(&CASE, 8.0, Some(c), &PAGE);
            let b = crate::scene::emprise(&f, 8.0, 0.0);
            assert!(b.x > -1e-6 && b.x + b.w < PAGE.w + 1e-6, "{c:?} {b:?}");
            assert!(b.y > -1e-6 && b.y + b.h < PAGE.h + 1e-6, "{c:?} {b:?}");
        }
    }

    #[test]
    fn la_page_d_une_case_s_arrete_au_pli() {
        let g = SpreadGeometry {
            media_w: 426.0,
            media_h: 216.0,
            margin: 12.0,
            gutter: 4.0,
            bleed: 3.0,
            legendes: crate::model::CorpsLegendes::NORMAL,
        };
        let x = |r: &Rect| (page_de(r, &g).x, page_de(r, &g).w);
        assert_eq!(x(&CASE), (0.0, 213.0));
        assert_eq!(x(&Rect { x: 213.0, ..CASE }), (213.0, 213.0));
        assert_eq!(x(&Rect { x: 150.0, ..CASE }), (0.0, 426.0));
    }

    #[test]
    fn la_plus_petite_se_peint_dessus() {
        let mut slots = vec![Slot::new("a".into(), [0.5, 0.5]); 3];
        let petite = Rect { w: 30.0, ..CASE };
        let f = [petite, CASE, CASE];
        assert_eq!(ordre_de_peinture(&slots, &f), [0, 1, 2]);
        slots[2].cadre = Some([0.1, 0.1, 1.0, 1.0]);
        assert_eq!(ordre_de_peinture(&slots, &f), [1, 2, 0]);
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
