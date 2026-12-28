//! L'habit d'une photo : son angle, son bord blanc et son contour.
//!
//! `Slot::habit` appartient à la **place**, comme le cadre et le voile. Absent,
//! la photo prend l'angle et le bord que sa disposition lui donne ; présent, il
//! les remplace tous les deux. [`habiller`] est la seule fonction qui décide,
//! et `cadre.ts::habiller` en est le port.
//!
//! Une photo inclinée ou bordée tient dans la boîte de contenu de sa page, bord
//! compris : une coupe ou une reliure qui mordrait un blanc se voit. Droite et
//! sans bord, elle garde le droit d'une photo ordinaire, le fond perdu.

use crate::cadre::{borner_tenue, page_de, poser, Tenue, CADRE_MIN_MM};
use crate::contour::Contour;
use crate::gabarit::Case;
use crate::pdf::{Point, Rect, SpreadGeometry};
use crate::scene::{centre, tourner};
use serde::{Deserialize, Serialize};

/// Au-delà, une photo n'est plus penchée, elle est couchée.
pub const ANGLE_MAX_DEG: f64 = 45.0;
/// Le bord le plus large, celui des carnets.
pub const BORD_MAX_MM: f64 = crate::gabarit::CARNET_BORD_MAX_MM;

fn nul(v: &f64) -> bool {
    *v == 0.0
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Habit {
    /// Degrés, sens direct, autour du centre de la photo.
    #[serde(default, skip_serializing_if = "nul")]
    pub angle: f64,
    /// Le bord blanc autour de la photo.
    #[serde(default, skip_serializing_if = "nul")]
    pub bord_mm: f64,
    /// Le **nom** d'un contour ([`Contour::lire`]). Un nom inconnu reste dans
    /// le fichier : la photo s'imprime entière et le prévol le dit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contour: Option<String>,
}

impl Habit {
    /// Le même, dans ses bornes. Une valeur illisible vaut zéro.
    pub fn borne(&self) -> Self {
        let net = |v: f64, min: f64, max: f64| {
            if v.is_finite() {
                // `+ 0.0` : jamais de zéro négatif dans le fichier.
                v.clamp(min, max) + 0.0
            } else {
                0.0
            }
        };
        Habit {
            angle: net(self.angle, -ANGLE_MAX_DEG, ANGLE_MAX_DEG),
            bord_mm: net(self.bord_mm, 0.0, BORD_MAX_MM),
            contour: self.contour.clone(),
        }
    }

    pub fn contour_lu(&self) -> Option<Contour> {
        self.contour.as_deref().and_then(Contour::lire)
    }
}

/// Lit la clé sans jamais faire échouer l'ouverture : un champ abîmé se tait,
/// les autres restent. Rien de lisible : pas d'habit.
pub(crate) fn lire<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Habit>, D::Error> {
    let v: serde_json::Value = Deserialize::deserialize(d)?;
    let Some(o) = v.as_object() else {
        return Ok(None);
    };
    let nombre = |cle| o.get(cle).and_then(serde_json::Value::as_f64);
    let (angle, bord) = (nombre("angle"), nombre("bord_mm"));
    let contour = o.get("contour").and_then(|c| c.as_str());
    let lisible = angle.is_some() || bord.is_some() || contour.is_some();
    Ok((o.is_empty() || lisible).then(|| Habit {
        angle: angle.unwrap_or(0.0),
        bord_mm: bord.unwrap_or(0.0),
        contour: contour.map(str::to_owned),
    }))
}

/// Ce qui tient la photo de `case` : son angle, son bord, et la surface qu'elle
/// ne quitte pas.
fn tenue(case: &Case, habit: &Habit, g: &SpreadGeometry) -> Tenue {
    let h = habit.borne();
    Tenue {
        repere: case.angle,
        angle: h.angle,
        bord_mm: h.bord_mm,
        page: if h.angle == 0.0 && h.bord_mm == 0.0 {
            page_de(&case.rect, g)
        } else {
            crate::pdf::page_box(centre(&case.rect).x > g.media_w / 2.0, g)
        },
    }
}

/// La place écrite dans le fichier, bornée pour la case et l'habit : ce que
/// `set_slot_cadre` range. `None` : la photo remplit sa case.
pub fn borner_cadre(
    cadre: Option<[f64; 4]>,
    case: &Case,
    habit: Option<&Habit>,
    g: &SpreadGeometry,
) -> Option<[f64; 4]> {
    match habit {
        None => crate::cadre::borner(cadre, &case.rect, case.angle, &page_de(&case.rect, g)),
        Some(h) => borner_tenue(cadre, &case.rect, &tenue(case, h, g)),
    }
}

/// Une photo habillée que la main n'a pas déplacée reste **dans sa case** : elle
/// y rétrécit, angle et bord compris, sans changer de forme, et n'entre pas
/// chez sa voisine. Elle ne grandit jamais.
fn ajuster(case: &Case, t: &Tenue) -> Option<[f64; 4]> {
    let (r, env) = (&case.rect, case.emprise());
    let (x0, y0) = (env.x.max(t.page.x), env.y.max(t.page.y));
    let place = Rect {
        x: x0,
        y: y0,
        w: (env.x + env.w).min(t.page.x + t.page.w) - x0,
        h: (env.y + env.h).min(t.page.y + t.page.h) - y0,
    };
    let (sin, cos) = t.sin_cos();
    let marge = 2.0 * t.bord_mm * (sin + cos);
    let plancher = (CADRE_MIN_MM.min(r.w) / r.w).max(CADRE_MIN_MM.min(r.h) / r.h);
    let k = ((place.w - marge) / (r.w * cos + r.h * sin))
        .min((place.h - marge) / (r.w * sin + r.h * cos))
        .min(1.0)
        .max(plancher);
    let (a, b) = (centre(&place), centre(r));
    let d = tourner(
        Point {
            x: a.x - b.x,
            y: a.y - b.y,
        },
        Point { x: 0.0, y: 0.0 },
        -t.repere,
    );
    let cadre = [0.5 + d.x / r.w - k / 2.0, 0.5 - d.y / r.h - k / 2.0, k, k];
    borner_tenue(Some(cadre), r, t)
}

/// La case telle qu'elle s'imprime : fenêtre, angle et bord.
pub fn habiller(
    case: &Case,
    cadre: Option<[f64; 4]>,
    habit: Option<&Habit>,
    g: &SpreadGeometry,
) -> Case {
    let Some(h) = habit else {
        let page = page_de(&case.rect, g);
        return Case {
            rect: crate::cadre::fenetre(&case.rect, case.angle, cadre, &page),
            ..*case
        };
    };
    let t = tenue(case, h, g);
    let place = borner_tenue(cadre, &case.rect, &t).or_else(|| ajuster(case, &t));
    Case {
        rect: poser(&case.rect, case.angle, place),
        angle: t.angle,
        bord_mm: t.bord_mm,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Slot;

    fn g() -> SpreadGeometry {
        SpreadGeometry {
            media_w: 426.0,
            media_h: 216.0,
            margin: 15.0,
            gutter: 8.0,
            bleed: 3.0,
            legendes: crate::model::CorpsLegendes::NORMAL,
        }
    }

    fn case(x: f64, y: f64, w: f64, h: f64) -> Case {
        Case {
            rect: Rect { x, y, w, h },
            angle: 0.0,
            bord_mm: 0.0,
        }
    }

    fn habit(angle: f64, bord_mm: f64) -> Habit {
        Habit {
            angle,
            bord_mm,
            contour: None,
        }
    }

    fn dedans(c: &Case, r: &Rect) {
        let e = c.emprise();
        assert!(
            e.x > r.x - 1e-6
                && e.y > r.y - 1e-6
                && e.x + e.w < r.x + r.w + 1e-6
                && e.y + e.h < r.y + r.h + 1e-6,
            "{e:?} hors de {r:?}"
        );
    }

    #[test]
    fn un_contour_seul_ne_bouge_pas_la_photo() {
        let c = case(0.0, 0.0, 213.0, 216.0);
        let h = Habit {
            contour: Some("arche".into()),
            ..Habit::default()
        };
        let f = habiller(&c, None, Some(&h), &g());
        assert_eq!(
            [f.rect.x, f.rect.y, f.rect.w, f.rect.h],
            [0.0, 0.0, 213.0, 216.0]
        );
    }

    /// Penchée et bordée, elle rétrécit dans sa case et garde sa forme.
    #[test]
    fn une_photo_habillee_reste_dans_sa_case() {
        for c in [
            case(20.0, 30.0, 80.0, 60.0),
            case(217.0, 15.0, 194.0, 186.0),
        ] {
            for (a, b) in [(0.0, 5.0), (6.0, 0.0), (-8.0, 4.0), (45.0, 3.0)] {
                let f = habiller(&c, None, Some(&habit(a, b)), &g());
                dedans(&f, &c.rect);
                assert!((f.rect.w / f.rect.h - c.rect.w / c.rect.h).abs() < 1e-9);
                assert_eq!((f.angle, f.bord_mm), (a, b));
            }
        }
    }

    /// Une photo à fond perdu qu'on penche rentre dans le contenu de sa page,
    /// des deux côtés du pli, et une photo poussée au bord y bute.
    #[test]
    fn une_photo_penchee_ne_passe_ni_le_pli_ni_la_coupe() {
        for (x, droite) in [(0.0, false), (213.0, true)] {
            let c = case(x, 0.0, 213.0, 216.0);
            let page = crate::pdf::page_box(droite, &g());
            for cadre in [
                None,
                Some([0.7, 0.8, 0.6, 0.6]),
                Some([-4.0, -4.0, 0.4, 0.4]),
                Some([0.0, 0.0, 6.0, 6.0]),
            ] {
                for a in [-45.0, -7.0, 0.0, 3.0, 20.0] {
                    dedans(&habiller(&c, cadre, Some(&habit(a, 6.0)), &g()), &page);
                }
            }
        }
    }

    /// L'habit remplace l'angle et le bord du carnet, un habit vide compris.
    #[test]
    fn l_habit_passe_avant_la_disposition() {
        let c = Case {
            angle: 4.0,
            bord_mm: 5.0,
            ..case(40.0, 40.0, 90.0, 70.0)
        };
        let nue = habiller(&c, None, None, &g());
        assert_eq!((nue.angle, nue.bord_mm), (4.0, 5.0));
        let droite = habiller(&c, None, Some(&Habit::default()), &g());
        assert_eq!((droite.angle, droite.bord_mm), (0.0, 0.0));
        let f = habiller(&c, None, Some(&habit(-2.0, 3.0)), &g());
        assert_eq!((f.angle, f.bord_mm), (-2.0, 3.0));
        dedans(&f, &c.emprise());
    }

    /// Pencher une photo déplacée la fait tourner sur elle-même.
    #[test]
    fn pencher_ne_deplace_pas_la_photo() {
        let c = case(20.0, 30.0, 80.0, 60.0);
        let cadre = Some([0.6, 0.4, 0.6, 0.6]);
        let a = centre(&habiller(&c, cadre, Some(&habit(0.0, 3.0)), &g()).rect);
        let b = centre(&habiller(&c, cadre, Some(&habit(9.0, 3.0)), &g()).rect);
        assert!((a.x - b.x).abs() < 1e-9 && (a.y - b.y).abs() < 1e-9);
    }

    #[test]
    fn un_habit_abime_se_borne_et_n_empeche_pas_d_ouvrir() {
        let h = habit(f64::NAN, 900.0).borne();
        assert_eq!((h.angle, h.bord_mm), (0.0, BORD_MAX_MM));
        for v in ["null", "3", "\"arche\"", r#"{"angle":"x"}"#] {
            let s: Slot =
                serde_json::from_str(&format!(r#"{{"src":"a","focal":[0.5,0.5],"habit":{v}}}"#))
                    .unwrap();
            assert!(s.habit.is_none(), "{v}");
        }
        let s: Slot = serde_json::from_str(
            r#"{"src":"a","focal":[0.5,0.5],"habit":{"angle":"x","bord_mm":4,"contour":"arche"}}"#,
        )
        .unwrap();
        let h = s.habit.unwrap();
        assert_eq!((h.angle, h.bord_mm), (0.0, 4.0));
        assert_eq!(h.contour.as_deref(), Some("arche"));
        let vide: Slot =
            serde_json::from_str(r#"{"src":"a","focal":[0.5,0.5],"habit":{}}"#).unwrap();
        assert_eq!(vide.habit, Some(Habit::default()));
        let json = r#"{"src":"a","focal":[0.5,0.5],"habit":{"angle":-3.0,"contour":"etoile"}}"#;
        let s: Slot = serde_json::from_str(json).unwrap();
        assert_eq!(s.habit.as_ref().unwrap().contour_lu(), None);
        assert_eq!(serde_json::to_string(&s).unwrap(), json);
        let nue = serde_json::to_string(&Slot::new("a".into(), [0.5, 0.5])).unwrap();
        assert!(!nue.contains("habit"));
    }
}
