//! Les épingles, leur regroupement et leurs noms (C-s2).
//!
//! [`Dessin::avec_epingles`] prend le dessin de [`super::dessiner`] et pose,
//! par-dessus, ce que les cartes de voyage n'ont pas : de grosses épingles
//! (un calque [`Role::Epingles`]), leurs numéros et les noms des lieux
//! (des [`Texte`]), le tout **dans le dessin**. Le PDF et l'écran lisent la
//! même sortie ; ni l'un ni l'autre ne décide de rien.
//!
//! ## Tout se décide en millimètres sur la page
//!
//! Une épingle a une taille d'impression (6 mm par défaut), pas une taille
//! de dessin : la carte tient dans une boîte que l'auteur redimensionne.
//! L'appelant donne donc **la largeur de la boîte sur la page** ; ici le
//! dessin est mis à cette échelle, décidé, puis ramené en millimètres de
//! dessin.
//!
//! ## Le regroupement (D5)
//!
//! Deux épingles à moins d'un diamètre plus une marge fusionnent, **la paire
//! la plus proche d'abord** (à égalité, la première dans l'ordre du voyage),
//! jusqu'à ce qu'aucune ne se touche. L'épingle d'un groupe est posée au
//! **médoïde** de ses membres (la position d'une épingle réelle, jamais une
//! moyenne), porte le nombre de lieux, et prend le nom du lieu qui a le plus
//! de photos. La même carte donne toujours les mêmes groupes.
//!
//! ## Les noms
//!
//! Placement glouton : les groupes aux plus de photos d'abord, quatre
//! positions autour de l'épingle (droite, gauche, dessus, dessous), la
//! première libre, c'est-à-dire dans la carte et sans toucher ni un autre
//! nom ni une épingle. Un nom sans place est tu, et compté
//! ([`Dessin::noms_tus`]).

use super::{r3, Calque, Dessin, Role};
use crate::ornement::{Chemin, Segment};
use serde::Serialize;

/// La forme d'une épingle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Forme {
    /// Une goutte dont la pointe est sur le point GPS.
    #[default]
    Goutte,
    /// Un disque centré sur le point GPS.
    Disque,
    /// Un disque portant l'ordre du voyage (le nombre de lieux, pour un groupe).
    DisqueNumerote,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reglages {
    pub forme: Forme,
    /// Le diamètre de la tête, en mm à l'impression.
    pub diametre_mm: f64,
    /// Le vide exigé entre deux épingles pour qu'elles restent deux, en mm.
    pub marge_mm: f64,
    /// Le corps des noms, en points.
    pub nom_pt: f64,
    pub noms: bool,
}

impl Default for Reglages {
    fn default() -> Self {
        Reglages {
            forme: Forme::Goutte,
            diametre_mm: 6.0,
            marge_mm: 1.0,
            nom_pt: 9.0,
            noms: true,
        }
    }
}

/// Ce qu'un texte de carte est : sa seule encre en dépend.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RoleTexte {
    Nom,
    Numero,
}

impl RoleTexte {
    /// L'encre, `#rrggbb` : ici, avec celle des calques ([`Role::encre`]) et
    /// nulle part ailleurs.
    pub fn encre(self) -> &'static str {
        match self {
            RoleTexte::Nom => "#2f2a24",
            RoleTexte::Numero => "#ffffff",
        }
    }
}

/// Un texte posé sur la carte, dans la police de l'album.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Texte {
    pub role: RoleTexte,
    pub texte: String,
    /// Le début de la ligne de base, en mm de dessin, y vers le bas.
    pub x: f64,
    pub y: f64,
    /// Le corps, en mm de dessin : la mise à l'échelle de la boîte le met à
    /// la taille de la page, comme les épaisseurs.
    pub corps_mm: f64,
    pub encre: &'static str,
}

/// Une épingle posée, groupe ou lieu seul.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Epingle {
    /// Le point GPS (la pointe d'une goutte), en mm de dessin.
    pub x: f64,
    pub y: f64,
    /// Le nombre de lieux fondus ; 1 pour un lieu seul.
    pub lieux: usize,
    pub photos: usize,
    /// Le nom du lieu qui a le plus de photos ; vide si aucune ville ne le nomme.
    pub nom: String,
}

/// Un quart de tour de cubique : l'arc de `a0` à `a1` (degrés, y vers le bas),
/// découpé en morceaux d'au plus 90°.
fn arc(cx: f64, cy: f64, r: f64, a0: f64, a1: f64) -> Vec<Segment> {
    let n = ((a1 - a0).abs() / 90.0).ceil().max(1.0) as usize;
    let pas = (a1 - a0) / n as f64;
    let k = 4.0 / 3.0 * (pas.to_radians() / 4.0).tan();
    let pt = |a: f64| (cx + r * a.to_radians().cos(), cy + r * a.to_radians().sin());
    (0..n)
        .map(|i| {
            let (b0, b1) = (a0 + pas * i as f64, a0 + pas * (i + 1) as f64);
            let (p0, p1) = (pt(b0), pt(b1));
            let t0 = (-b0.to_radians().sin(), b0.to_radians().cos());
            let t1 = (-b1.to_radians().sin(), b1.to_radians().cos());
            Segment::Courbe {
                x1: r3(p0.0 + k * r * t0.0),
                y1: r3(p0.1 + k * r * t0.1),
                x2: r3(p1.0 - k * r * t1.0),
                y2: r3(p1.1 - k * r * t1.1),
                x: r3(p1.0),
                y: r3(p1.1),
            }
        })
        .collect()
}

/// Le chemin d'une épingle de pointe (ou de centre) `(x, y)`, de tête de
/// rayon `r`, dans la même unité.
fn chemin(forme: Forme, x: f64, y: f64, r: f64) -> Chemin {
    let mut segments = Vec::new();
    match forme {
        Forme::Goutte => {
            let c = (x, y - 2.0 * r);
            // La pointe, la tangente à droite, le tour de la tête par le haut,
            // la tangente à gauche : la tête est à deux rayons de la pointe,
            // donc les tangentes touchent à 30° sous l'horizontale.
            segments.push(Segment::Vers { x: r3(x), y: r3(y) });
            segments.push(Segment::Ligne {
                x: r3(c.0 + r * 30f64.to_radians().cos()),
                y: r3(c.1 + r * 30f64.to_radians().sin()),
            });
            segments.extend(arc(c.0, c.1, r, 30.0, -210.0));
            segments.push(Segment::Ferme);
        }
        Forme::Disque | Forme::DisqueNumerote => {
            segments.push(Segment::Vers {
                x: r3(x + r),
                y: r3(y),
            });
            segments.extend(arc(x, y, r, 0.0, 360.0));
            segments.push(Segment::Ferme);
        }
    }
    Chemin {
        segments,
        evenodd: false,
    }
}

/// Le centre de la tête, pour y mettre un numéro.
fn tete(forme: Forme, x: f64, y: f64, r: f64) -> (f64, f64) {
    match forme {
        Forme::Goutte => (x, y - 2.0 * r),
        _ => (x, y),
    }
}

/// La boîte d'une épingle : `(x0, y0, x1, y1)`.
fn boite(forme: Forme, x: f64, y: f64, r: f64) -> (f64, f64, f64, f64) {
    match forme {
        Forme::Goutte => (x - r, y - 3.0 * r, x + r, y),
        _ => (x - r, y - r, x + r, y + r),
    }
}

type Rect = (f64, f64, f64, f64);

fn se_touchent(a: Rect, b: Rect) -> bool {
    a.0 < b.2 && b.0 < a.2 && a.1 < b.3 && b.1 < a.3
}

fn dedans(a: Rect, l: f64, h: f64) -> bool {
    a.0 >= 0.0 && a.1 >= 0.0 && a.2 <= l && a.3 <= h
}

/// Un groupe d'épingles : les rangs des repères qu'il fond.
struct Cluster {
    membres: Vec<usize>,
}

/// La position du médoïde d'un ensemble de points : celle des points dont la
/// somme des distances aux autres est la plus petite ; à égalité, le premier.
fn medoide(pts: &[(f64, f64)], membres: &[usize]) -> usize {
    let mut meilleur = (f64::MAX, membres[0]);
    for &a in membres {
        let s: f64 = membres
            .iter()
            .map(|&b| (pts[a].0 - pts[b].0).hypot(pts[a].1 - pts[b].1))
            .sum();
        if s < meilleur.0 - 1e-9 {
            meilleur = (s, a);
        }
    }
    meilleur.1
}

impl Dessin {
    /// Ce dessin, avec les épingles, leurs numéros et leurs noms. `largeur_page_mm`
    /// est la largeur de la boîte de la carte sur la page ; `mesure(texte, pt)`
    /// rend la largeur en mm d'un texte à ce corps, dans la police de l'album.
    ///
    /// Les repères de [`super::dessiner`] sont gardés (ils disent d'où vient
    /// chaque épingle) mais ne se dessinent pas : le calque des épingles les
    /// remplace.
    pub fn avec_epingles(
        mut self,
        it: &super::Itineraire,
        largeur_page_mm: f64,
        r: &Reglages,
        mesure: &dyn Fn(&str, f64) -> f64,
    ) -> Dessin {
        let k = largeur_page_mm / self.viewbox[2];
        let (largeur, hauteur) = (self.viewbox[2] * k, self.viewbox[3] * k);
        let pts: Vec<(f64, f64)> = self.reperes.iter().map(|p| (p.x * k, p.y * k)).collect();
        let premier = self.reperes.iter().map(|p| p.etape).min().unwrap_or(0);
        let rayon = r.diametre_mm / 2.0;

        // Le regroupement : la paire la plus proche d'abord, jusqu'à ce que plus
        // rien ne se touche.
        let mut groupes: Vec<Cluster> = (0..pts.len())
            .map(|i| Cluster { membres: vec![i] })
            .collect();
        let seuil = r.diametre_mm + r.marge_mm;
        loop {
            let place: Vec<(f64, f64)> = groupes
                .iter()
                .map(|g| pts[medoide(&pts, &g.membres)])
                .collect();
            let mut paire: Option<(f64, usize, usize)> = None;
            for a in 0..groupes.len() {
                for b in a + 1..groupes.len() {
                    let d = (place[a].0 - place[b].0).hypot(place[a].1 - place[b].1);
                    if d < seuil && paire.is_none_or(|(m, _, _)| d < m - 1e-9) {
                        paire = Some((d, a, b));
                    }
                }
            }
            let Some((_, a, b)) = paire else { break };
            let fondu = groupes.remove(b);
            groupes[a].membres.extend(fondu.membres);
            groupes[a].membres.sort_unstable();
        }

        // Ce que chaque groupe est : où, combien, quel nom.
        struct Pose {
            x: f64,
            y: f64,
            lieux: usize,
            photos: usize,
            nom: String,
            ordre: usize,
        }
        let mut poses: Vec<Pose> = groupes
            .iter()
            .map(|g| {
                let m = medoide(&pts, &g.membres);
                let rang = |i: usize| self.reperes[i].etape;
                let plus_photographie = g
                    .membres
                    .iter()
                    .copied()
                    .max_by(|&a, &b| {
                        let (pa, pb) = (it.lieux[rang(a)].photos, it.lieux[rang(b)].photos);
                        pa.cmp(&pb).then(rang(b).cmp(&rang(a)))
                    })
                    .unwrap();
                Pose {
                    x: pts[m].0,
                    y: pts[m].1,
                    lieux: g.membres.len(),
                    photos: g.membres.iter().map(|&i| it.lieux[rang(i)].photos).sum(),
                    nom: it.lieux[rang(plus_photographie)].nom.clone(),
                    ordre: rang(g.membres[0]) - premier + 1,
                }
            })
            .collect();
        poses.sort_by_key(|p| p.ordre);

        // Le calque des épingles.
        let chemins: Vec<Chemin> = poses
            .iter()
            .map(|p| chemin(r.forme, p.x / k, p.y / k, rayon / k))
            .collect();
        if !chemins.is_empty() {
            self.calques.push(Calque::de(Role::Epingles, chemins));
        }

        let mut textes: Vec<Texte> = Vec::new();
        // Les numéros, dans la tête.
        if r.forme == Forme::DisqueNumerote {
            for p in &poses {
                let n = if p.lieux > 1 { p.lieux } else { p.ordre };
                let s = n.to_string();
                let mut pt = r.diametre_mm * 0.55 * 72.0 / 25.4;
                let l = mesure(&s, pt);
                if l > r.diametre_mm * 0.8 {
                    pt *= r.diametre_mm * 0.8 / l;
                }
                let (cx, cy) = tete(r.forme, p.x, p.y, rayon);
                let corps = pt * 25.4 / 72.0;
                textes.push(Texte {
                    role: RoleTexte::Numero,
                    x: r3((cx - mesure(&s, pt) / 2.0) / k),
                    y: r3((cy + corps * 0.36) / k),
                    texte: s,
                    corps_mm: r3(corps / k),
                    encre: RoleTexte::Numero.encre(),
                });
            }
        }

        // Les noms : glouton, les plus photographiés d'abord.
        let mut noms_tus = 0;
        if r.noms {
            let hauteur_nom = r.nom_pt * 25.4 / 72.0;
            let cap = hauteur_nom * 0.75;
            let ecart = 0.8;
            let boites: Vec<Rect> = poses
                .iter()
                .map(|p| boite(r.forme, p.x, p.y, rayon))
                .collect();
            let mut ordre: Vec<usize> = (0..poses.len()).collect();
            ordre.sort_by(|&a, &b| {
                poses[b]
                    .photos
                    .cmp(&poses[a].photos)
                    .then(poses[a].ordre.cmp(&poses[b].ordre))
            });
            let mut pris: Vec<Rect> = Vec::new();
            let mut posees: Vec<(usize, Texte)> = Vec::new();
            for i in ordre {
                let p = &poses[i];
                let etiquette = match (p.nom.is_empty(), p.lieux > 1, r.forme) {
                    (true, _, _) => continue,
                    (false, true, Forme::DisqueNumerote) | (false, false, _) => p.nom.clone(),
                    (false, true, _) => format!("{} · {}", p.nom, p.lieux),
                };
                let w = mesure(&etiquette, r.nom_pt);
                let b = boites[i];
                let (cx, cy) = ((b.0 + b.2) / 2.0, (b.1 + b.3) / 2.0);
                let candidats: [Rect; 4] = [
                    (b.2 + ecart, cy - cap / 2.0, b.2 + ecart + w, cy + cap / 2.0),
                    (b.0 - ecart - w, cy - cap / 2.0, b.0 - ecart, cy + cap / 2.0),
                    (cx - w / 2.0, b.1 - ecart - cap, cx + w / 2.0, b.1 - ecart),
                    (cx - w / 2.0, b.3 + ecart, cx + w / 2.0, b.3 + ecart + cap),
                ];
                let libre = candidats.iter().copied().find(|&c| {
                    dedans(c, largeur, hauteur)
                        && !pris.iter().any(|&q| se_touchent(c, q))
                        && !boites.iter().any(|&q| se_touchent(c, q))
                });
                match libre {
                    Some(c) => {
                        pris.push(c);
                        posees.push((
                            p.ordre,
                            Texte {
                                role: RoleTexte::Nom,
                                texte: etiquette,
                                x: r3(c.0 / k),
                                y: r3(c.3 / k),
                                corps_mm: r3(hauteur_nom / k),
                                encre: RoleTexte::Nom.encre(),
                            },
                        ));
                    }
                    None => noms_tus += 1,
                }
            }
            posees.sort_by_key(|(o, _)| *o);
            textes.extend(posees.into_iter().map(|(_, t)| t));
        }

        self.epingles = poses
            .into_iter()
            .map(|p| Epingle {
                x: r3(p.x / k),
                y: r3(p.y / k),
                lieux: p.lieux,
                photos: p.photos,
                nom: p.nom,
            })
            .collect();
        self.textes = textes;
        self.noms_tus = noms_tus;
        self
    }
}

#[cfg(test)]
mod tests;
