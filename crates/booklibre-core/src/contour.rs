//! Le contour d'une photo : le tracé fermé où son encre s'arrête.
//!
//! Un contour s'écrit par son **nom** (`arche`, `rond`, `coin:hd`), jamais par
//! une liste de points, et se calcule sur la fenêtre de la photo. Ceux d'ici
//! sont tous la même figure, un rectangle dont chaque coin a son arrondi, et
//! touchent les quatre côtés de la fenêtre : ce qui mesure la fenêtre (pli,
//! coupe, ppi) reste vrai du contour. `contour.ts` en est le port, et
//! `tests/contours.json` la table que les deux doivent retrouver.

use crate::pdf::{Point, Rect};

/// La distance des poignées d'un quart de cercle en cubiques.
const K: f64 = 0.552_284_749_8;

/// Un contour connu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Contour {
    /// Une arche : les deux coins du haut arrondis.
    Arche,
    /// L'arche retournée.
    ArcheBas,
    /// L'ovale inscrit dans la fenêtre, un cercle quand elle est carrée.
    Rond,
    /// Les deux bouts du grand côté arrondis.
    Pilule,
    /// Un seul coin arrondi, sur la moitié du petit côté.
    CoinHautGauche,
    CoinHautDroit,
    CoinBasGauche,
    CoinBasDroit,
}

/// Écrit dans la scène par son nom, comme dans l'album.
impl serde::Serialize for Contour {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.nom())
    }
}

/// Un pas du tracé, en millimètres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Pas {
    Aller([f64; 2]),
    Droite([f64; 2]),
    /// Deux poignées, puis l'arrivée.
    Courbe([f64; 2], [f64; 2], [f64; 2]),
}

impl Contour {
    pub const TOUS: [Contour; 8] = [
        Contour::Arche,
        Contour::ArcheBas,
        Contour::Rond,
        Contour::Pilule,
        Contour::CoinHautGauche,
        Contour::CoinHautDroit,
        Contour::CoinBasGauche,
        Contour::CoinBasDroit,
    ];

    /// Le nom écrit dans `album.json`.
    pub fn nom(self) -> &'static str {
        match self {
            Contour::Arche => "arche",
            Contour::ArcheBas => "arche:bas",
            Contour::Rond => "rond",
            Contour::Pilule => "pilule",
            Contour::CoinHautGauche => "coin:hg",
            Contour::CoinHautDroit => "coin:hd",
            Contour::CoinBasGauche => "coin:bg",
            Contour::CoinBasDroit => "coin:bd",
        }
    }

    /// `None` pour un nom inconnu : la photo s'imprime alors entière.
    pub fn lire(nom: &str) -> Option<Self> {
        Self::TOUS.into_iter().find(|c| c.nom() == nom)
    }

    /// L'arrondi `[horizontal, vertical]` de chaque coin d'une fenêtre de
    /// `w` × `h` : haut gauche, haut droit, bas droit, bas gauche.
    fn arrondis(self, w: f64, h: f64) -> [[f64; 2]; 4] {
        const VIF: [f64; 2] = [0.0, 0.0];
        let petit = [w.min(h) / 2.0; 2];
        let arche = [(w / 2.0).min(h); 2];
        match self {
            Contour::Arche => [arche, arche, VIF, VIF],
            Contour::ArcheBas => [VIF, VIF, arche, arche],
            Contour::Rond => [[w / 2.0, h / 2.0]; 4],
            Contour::Pilule => [petit; 4],
            Contour::CoinHautGauche => [petit, VIF, VIF, VIF],
            Contour::CoinHautDroit => [VIF, petit, VIF, VIF],
            Contour::CoinBasDroit => [VIF, VIF, petit, VIF],
            Contour::CoinBasGauche => [VIF, VIF, VIF, petit],
        }
    }

    /// La part d'une fenêtre de `w` × `h` que le contour garde.
    pub fn part(self, w: f64, h: f64) -> f64 {
        let vide = 1.0 - std::f64::consts::FRAC_PI_4;
        let coins = self.arrondis(w, h);
        1.0 - coins.iter().map(|a| vide * a[0] * a[1]).sum::<f64>() / (w * h)
    }

    /// Le tracé sur la fenêtre `r`, dans le sens des aiguilles d'une montre
    /// depuis le coin haut gauche. Il se referme sur son premier point.
    pub fn trace(self, r: &Rect) -> Vec<Pas> {
        let (g, d, b, h) = (r.x, r.x + r.w, r.y, r.y + r.h);
        let [hg, hd, bd, bg] = self.arrondis(r.w, r.h);
        let mut t = vec![Pas::Aller([g + hg[0], h])];
        // Chaque coin : son sommet, d'où l'on arrive, et où l'on repart.
        for (coin, de, vers) in [
            ([d, h], [d - hd[0], h], [d, h - hd[1]]),
            ([d, b], [d, b + bd[1]], [d - bd[0], b]),
            ([g, b], [g + bg[0], b], [g, b + bg[1]]),
            ([g, h], [g, h - hg[1]], [g + hg[0], h]),
        ] {
            t.push(Pas::Droite(de));
            if de != vers {
                let poignee =
                    |p: [f64; 2]| [p[0] + (coin[0] - p[0]) * K, p[1] + (coin[1] - p[1]) * K];
                t.push(Pas::Courbe(poignee(de), poignee(vers), vers));
            }
        }
        t
    }

    /// Le point est-il dans le contour, grandi de son bord blanc ?
    pub fn contient(self, r: &Rect, p: Point, bord_mm: f64) -> bool {
        let (x, y) = (p.x - r.x, r.y + r.h - p.y);
        let m = bord_mm;
        if x < -m || x > r.w + m || y < -m || y > r.h + m {
            return false;
        }
        let [hg, hd, bd, bg] = self.arrondis(r.w, r.h);
        // La distance au centre de l'arrondi, positive vers le coin.
        [
            (hg, hg[0] - x, hg[1] - y),
            (hd, x - (r.w - hd[0]), hd[1] - y),
            (bd, x - (r.w - bd[0]), y - (r.h - bd[1])),
            (bg, bg[0] - x, y - (r.h - bg[1])),
        ]
        .into_iter()
        .all(|(a, dx, dy)| {
            a[0] <= 0.0
                || a[1] <= 0.0
                || dx <= 0.0
                || dy <= 0.0
                || (dx / (a[0] + m)).powi(2) + (dy / (a[1] + m)).powi(2) <= 1.0
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    /// La table compte ses y du haut, comme l'écran ; le moteur du bas.
    const HAUT: f64 = 216.0;

    fn fenetres() -> [Rect; 4] {
        [
            (10.0, 20.0, 120.0, 80.0),
            (12.5, 7.0, 60.0, 140.0),
            (100.0, 100.0, 90.0, 90.0),
            (0.0, 0.0, 200.0, 30.0),
        ]
        .map(|(x, y, w, h)| Rect { x, y, w, h })
    }

    fn points(t: &[Pas]) -> Vec<[f64; 2]> {
        t.iter()
            .flat_map(|p| match *p {
                Pas::Aller(a) | Pas::Droite(a) => vec![a],
                Pas::Courbe(a, b, c) => vec![a, b, c],
            })
            .collect()
    }

    #[test]
    fn un_nom_se_relit_et_un_inconnu_est_une_photo_entiere() {
        for c in Contour::TOUS {
            assert_eq!(Contour::lire(c.nom()), Some(c));
        }
        for n in ["", "Arche", "etoile", "coin", "coin:"] {
            assert_eq!(Contour::lire(n), None, "{n}");
        }
    }

    /// Fermé, dans sa fenêtre, et touchant ses quatre côtés.
    #[test]
    fn chaque_trace_est_ferme_et_tient_dans_sa_fenetre() {
        for c in Contour::TOUS {
            for r in fenetres() {
                let p = points(&c.trace(&r));
                let (a, z) = (p[0], p[p.len() - 1]);
                assert!(
                    (a[0] - z[0]).abs() < 1e-9 && (a[1] - z[1]).abs() < 1e-9,
                    "{c:?} ouvert"
                );
                for (axe, bas, haut) in [(0, r.x, r.x + r.w), (1, r.y, r.y + r.h)] {
                    let min = p.iter().map(|q| q[axe]).fold(f64::INFINITY, f64::min);
                    let max = p.iter().map(|q| q[axe]).fold(f64::NEG_INFINITY, f64::max);
                    assert!((min - bas).abs() < 1e-9, "{c:?} {r:?} : {min}");
                    assert!((max - haut).abs() < 1e-9, "{c:?} {r:?} : {max}");
                }
            }
        }
    }

    #[test]
    fn le_coin_vide_d_une_arche_n_est_pas_la_photo() {
        let r = fenetres()[1];
        let haut = r.y + r.h;
        let coin = Point {
            x: r.x + 1.0,
            y: haut - 1.0,
        };
        assert!(!Contour::Arche.contient(&r, coin, 0.0));
        assert!(Contour::ArcheBas.contient(&r, coin, 0.0));
        let sommet = Point {
            x: r.x + r.w / 2.0,
            y: haut + 2.0,
        };
        assert!(!Contour::Arche.contient(&r, sommet, 0.0));
        assert!(Contour::Arche.contient(&r, sommet, 3.0));
    }

    /// Le tracé et `contient` disent la même figure : au milieu de chaque
    /// arrondi, un cheveu dedans est dedans, un cheveu dehors est dehors.
    #[test]
    fn le_trace_et_le_toucher_disent_la_meme_figure() {
        for c in Contour::TOUS {
            for r in fenetres() {
                let mut de = [0.0; 2];
                for pas in c.trace(&r) {
                    match pas {
                        Pas::Aller(a) | Pas::Droite(a) => de = a,
                        Pas::Courbe(a, b, z) => {
                            let m = [0, 1].map(|i| (de[i] + 3.0 * a[i] + 3.0 * b[i] + z[i]) / 8.0);
                            let o = [r.x + r.w / 2.0, r.y + r.h / 2.0];
                            let vers = |k: f64| Point {
                                x: o[0] + (m[0] - o[0]) * k,
                                y: o[1] + (m[1] - o[1]) * k,
                            };
                            assert!(c.contient(&r, vers(0.99), 0.0), "{c:?} {r:?}");
                            assert!(!c.contient(&r, vers(1.01), 0.0), "{c:?} {r:?}");
                            de = z;
                        }
                    }
                }
            }
        }
    }

    /// La table partagée avec `contour.test.ts`. `BOOKLIBRE_ECRIRE=1` la
    /// réécrit quand une forme change exprès.
    #[test]
    fn la_table_des_contours_est_a_jour() {
        let table: Vec<Value> = Contour::TOUS
            .into_iter()
            .flat_map(|c| {
                fenetres().map(|r| {
                    let bas = Rect {
                        y: HAUT - r.y - r.h,
                        ..r
                    };
                    let net = |v: f64| (v * 1e6).round() / 1e6 + 0.0;
                    let trace: Vec<[f64; 2]> = points(&c.trace(&bas))
                        .iter()
                        .map(|p| [net(p[0]), net(HAUT - p[1])])
                        .collect();
                    json!({ "nom": c.nom(), "rect": [r.x, r.y, r.w, r.h], "points": trace })
                })
            })
            .collect();
        let chemin = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/contours.json");
        if std::env::var_os("BOOKLIBRE_ECRIRE").is_some() {
            let lignes: Vec<String> = table.iter().map(Value::to_string).collect();
            std::fs::write(&chemin, format!("[\n{}\n]\n", lignes.join(",\n"))).unwrap();
        }
        let lue: Vec<Value> =
            serde_json::from_str(&std::fs::read_to_string(&chemin).unwrap()).unwrap();
        assert_eq!(lue.len(), table.len());
        for (a, b) in lue.iter().zip(&table) {
            assert_eq!((&a["nom"], &a["rect"]), (&b["nom"], &b["rect"]));
            let plat = |v: &Value| serde_json::from_value::<Vec<[f64; 2]>>(v["points"].clone());
            let (p, q) = (plat(a).unwrap(), plat(b).unwrap());
            assert_eq!(p.len(), q.len(), "{}", a["nom"]);
            for (u, v) in p.iter().flatten().zip(q.iter().flatten()) {
                assert!((u - v).abs() < 2e-6, "{} : {u} contre {v}", a["nom"]);
            }
        }
    }
}
