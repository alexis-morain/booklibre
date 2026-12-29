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

use super::reglages::{borner_taille, Cote, ReglageLieu, PREFIXE_AJOUT};
use super::{r3, Calque, Dessin, Role, Style};
use crate::ornement::{Chemin, Segment};
use serde::Serialize;
use std::collections::BTreeMap;

/// La forme d'une épingle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Forme {
    /// Une goutte dont la pointe est sur le point GPS.
    #[default]
    Goutte,
    /// Un disque centré sur le point GPS.
    Disque,
    /// Une goutte portant l'ordre du voyage dans sa tête (K1).
    GoutteNumerotee,
    /// Un disque portant l'ordre du voyage (le nombre de lieux, pour un groupe).
    DisqueNumerote,
}

impl Forme {
    fn est_numerotee(self) -> bool {
        matches!(self, Forme::GoutteNumerotee | Forme::DisqueNumerote)
    }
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
    /// La note sous un nom (K1).
    Note,
    Titre,
    SousTitre,
    /// Les chiffres de l'échelle graphique.
    Echelle,
    /// Le crédit du fond détaillé (K2).
    Credit,
    /// Les noms du fond détaillé (K3).
    Ville,
    Sommet,
    Mer,
}

/// L'épaisseur du trait d'un halo, pour un corps de 1. Miroir de `carte.ts`.
pub const HALO: f64 = 0.28;
/// Au-delà de ce corps, en mm de dessin, un halo ne s'épaissit plus : celui d'un
/// titre se verrait plus que le titre.
pub const HALO_CORPS_MAX_MM: f64 = 3.0;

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
    /// `#rrggbb`, celle de la palette ([`super::Encres::texte`]).
    pub encre: String,
    /// Le halo qui le détache d'un fond détaillé (K3), `#rrggbb` ; son trait
    /// fait [`HALO`] fois le corps.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub halo: Option<String>,
    /// Une encre que la palette ne change pas (K1) : le numéro d'une épingle
    /// dont l'auteur a choisi la couleur.
    #[serde(skip)]
    pub encre_choisie: bool,
}

impl Texte {
    pub(super) fn de(role: RoleTexte, texte: String, x: f64, y: f64, corps_mm: f64) -> Self {
        Texte {
            role,
            texte,
            x: r3(x),
            y: r3(y),
            corps_mm: r3(corps_mm),
            encre: super::Encres::papier().texte(role).to_string(),
            halo: None,
            encre_choisie: false,
        }
    }
}

/// Ce qui entoure les épingles (K1) : les réglages des lieux, les rectangles
/// déjà pris (titre, échelle) et la marge du cadre, en mm de page.
pub struct Autour<'a> {
    pub lieux: &'a BTreeMap<String, ReglageLieu>,
    pub(super) reserve: &'a [Rect],
    pub marge_mm: f64,
    /// Un nom au côté automatique laisse le trajet libre, s'il le peut.
    pub evite_trajet: bool,
}

/// Le vide qu'une étiquette garde avec le bord du trait, en mm de page.
const VIDE_DU_TRAIT_MM: f64 = 0.3;

/// Un segment du trajet et la demi-épaisseur de son trait, en mm de page.
type Trait = ((f64, f64), (f64, f64), f64);

/// Les segments du trajet, `k` mm de page par mm de dessin.
pub(super) fn traits(d: &Dessin, k: f64) -> Vec<Trait> {
    let mut sortie = Vec::new();
    for c in &d.calques {
        let (Role::Trace | Role::Vol, Style::Tracer { epaisseur_mm, .. }) = (c.role, c.style)
        else {
            continue;
        };
        for ch in &c.chemins {
            let mut dernier = None;
            for s in &ch.segments {
                let (Segment::Vers { x, y } | Segment::Ligne { x, y }) = *s else {
                    continue;
                };
                let p = (x * k, y * k);
                if let (Segment::Ligne { .. }, Some(a)) = (s, dernier) {
                    sortie.push((a, p, epaisseur_mm * k / 2.0));
                }
                dernier = Some(p);
            }
        }
    }
    sortie
}

/// La longueur du segment `a`-`b` à l'intérieur de `r` (Liang et Barsky).
fn longueur_dedans(r: Rect, a: (f64, f64), b: (f64, f64)) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let (mut t0, mut t1) = (0.0f64, 1.0f64);
    for (p, q) in [
        (-dx, a.0 - r.0),
        (dx, r.2 - a.0),
        (-dy, a.1 - r.1),
        (dy, r.3 - a.1),
    ] {
        if p == 0.0 {
            if q < 0.0 {
                return 0.0;
            }
        } else if p < 0.0 {
            t0 = t0.max(q / p);
        } else {
            t1 = t1.min(q / p);
        }
    }
    (t1 - t0).max(0.0) * dx.hypot(dy)
}

/// La longueur de trajet qu'une étiquette couvrirait, en mm de page.
pub(super) fn trajet_couvert(r: Rect, traits: &[Trait]) -> f64 {
    traits
        .iter()
        .map(|&(a, b, demi)| {
            let m = demi + VIDE_DU_TRAIT_MM;
            longueur_dedans((r.0 - m, r.1 - m, r.2 + m, r.3 + m), a, b)
        })
        .sum()
}

/// La forme et le diamètre de l'épingle d'un lieu : les siens, sinon ceux de la
/// carte.
fn epingle_de(r: &Reglages, l: Option<&ReglageLieu>) -> (Forme, f64) {
    (
        l.and_then(|l| l.forme).unwrap_or(r.forme),
        l.and_then(|l| l.taille_mm)
            .and_then(borner_taille)
            .unwrap_or(r.diametre_mm),
    )
}

/// La boîte de l'épingle de chaque repère, avant tout regroupement, en mm de
/// page : ce que le titre et l'échelle évitent.
pub(super) fn boites(
    d: &Dessin,
    it: &super::Itineraire,
    largeur_page_mm: f64,
    r: &Reglages,
    lieux: &BTreeMap<String, ReglageLieu>,
) -> Vec<Rect> {
    let k = largeur_page_mm / d.viewbox[2];
    d.reperes
        .iter()
        .map(|p| {
            let (forme, diametre) = epingle_de(r, lieux.get(&it.lieux[p.etape].id));
            boite(forme, p.x * k, p.y * k, diametre / 2.0)
        })
        .collect()
}

/// Le trajet, remonté d'une épaisseur là où il touche la pointe d'une goutte
/// (K1) : la pointe est plus fine que le trait, dont le bout rond dépassait
/// dessous. À 60° d'ouverture, elle cache un rond d'une épaisseur de diamètre
/// posé une épaisseur plus haut. Entre deux lieux le décalage passe de l'un à
/// l'autre, ce qui garde la forme d'un arc.
pub(super) fn trajet_sous_les_pointes(
    mut d: Dessin,
    it: &super::Itineraire,
    r: &Reglages,
    lieux: &BTreeMap<String, ReglageLieu>,
) -> Dessin {
    let points: Vec<(f64, f64, bool)> = d
        .reperes
        .iter()
        .map(|p| {
            let (forme, _) = epingle_de(r, lieux.get(&it.lieux[p.etape].id));
            let goutte = matches!(forme, Forme::Goutte | Forme::GoutteNumerotee);
            (p.x, p.y, goutte)
        })
        .collect();
    for c in &mut d.calques {
        let (Role::Trace | Role::Vol, Style::Tracer { epaisseur_mm, .. }) = (c.role, c.style)
        else {
            continue;
        };
        for ch in &mut c.chemins {
            let mut pts: Vec<&mut Segment> = ch.segments.iter_mut().collect();
            let place = |s: &Segment| match *s {
                Segment::Vers { x, y } | Segment::Ligne { x, y } => (x, y),
                _ => (0.0, 0.0),
            };
            // Le long du trait : où sont les lieux, et de combien ils montent.
            let mut au_long = Vec::with_capacity(pts.len());
            let mut ancres: Vec<(f64, f64)> = Vec::new();
            let mut l = 0.0;
            for (i, s) in pts.iter().enumerate() {
                let p = place(s);
                if i > 0 {
                    let q = place(pts[i - 1]);
                    l += (p.0 - q.0).hypot(p.1 - q.1);
                }
                au_long.push(l);
                let lieu = points
                    .iter()
                    .find(|(x, y, _)| (x - p.0).hypot(y - p.1) < 0.01);
                let bout = i == 0 || i + 1 == pts.len();
                if lieu.is_some() || bout {
                    let monte = lieu.is_some_and(|l| l.2);
                    ancres.push((l, if monte { epaisseur_mm } else { 0.0 }));
                }
            }
            for (s, l) in pts.iter_mut().zip(au_long) {
                let i = ancres.partition_point(|a| a.0 < l).max(1);
                let (a, b) = (ancres[i - 1], ancres[i.min(ancres.len() - 1)]);
                let u = if b.0 > a.0 {
                    ((l - a.0) / (b.0 - a.0)).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                if let Segment::Vers { y, .. } | Segment::Ligne { y, .. } = &mut **s {
                    *y = r3(*y - (a.1 + (b.1 - a.1) * u));
                }
            }
        }
    }
    d
}

/// Un texte de l'auteur sur une ligne, au propre ; `None` s'il n'en reste rien.
pub(super) fn une_ligne(t: Option<&str>) -> Option<String> {
    let s = crate::cover::titre_propre(t?);
    (!s.is_empty()).then_some(s)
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
pub(super) fn chemin(forme: Forme, x: f64, y: f64, r: f64) -> Chemin {
    let mut segments = Vec::new();
    match forme {
        Forme::Goutte | Forme::GoutteNumerotee => {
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
        Forme::Goutte | Forme::GoutteNumerotee => (x, y - 2.0 * r),
        _ => (x, y),
    }
}

/// La boîte d'une épingle : `(x0, y0, x1, y1)`.
pub(super) fn boite(forme: Forme, x: f64, y: f64, r: f64) -> (f64, f64, f64, f64) {
    match forme {
        Forme::Goutte | Forme::GoutteNumerotee => (x - r, y - 3.0 * r, x + r, y),
        _ => (x - r, y - r, x + r, y + r),
    }
}

pub(super) type Rect = (f64, f64, f64, f64);

pub(super) fn se_touchent(a: Rect, b: Rect) -> bool {
    a.0 < b.2 && b.0 < a.2 && a.1 < b.3 && b.1 < a.3
}

pub(super) fn dedans(a: Rect, l: f64, h: f64, marge: f64) -> bool {
    a.0 >= marge && a.1 >= marge && a.2 <= l - marge && a.3 <= h - marge
}

/// `v` dans `min..max`, `min` l'emportant quand rien n'y tient.
fn entre(v: f64, min: f64, max: f64) -> f64 {
    v.min(max).max(min)
}

/// Le corps d'une note, pour celui du nom qu'elle suit.
const NOTE_SUR_NOM: f64 = 0.8;

/// Un groupe d'épingles : les rangs des repères qu'il fond.
struct Cluster {
    membres: Vec<usize>,
    /// Un lieu que l'auteur a placé ou habillé (K1) : il reste seul.
    seul: bool,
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
        self,
        it: &super::Itineraire,
        largeur_page_mm: f64,
        r: &Reglages,
        mesure: &dyn Fn(&str, f64) -> f64,
    ) -> Dessin {
        let rien = Autour {
            lieux: &BTreeMap::new(),
            reserve: &[],
            marge_mm: 0.0,
            evite_trajet: false,
        };
        self.avec_epingles_reglees(it, largeur_page_mm, r, &rien, mesure)
    }

    /// [`Dessin::avec_epingles`], chaque lieu avec ses réglages (K1).
    pub fn avec_epingles_reglees(
        mut self,
        it: &super::Itineraire,
        largeur_page_mm: f64,
        r: &Reglages,
        autour: &Autour,
        mesure: &dyn Fn(&str, f64) -> f64,
    ) -> Dessin {
        let reglage = |rang: usize| autour.lieux.get(&it.lieux[rang].id);
        let seul = |rang: usize| {
            it.lieux[rang].id.starts_with(PREFIXE_AJOUT)
                || reglage(rang).is_some_and(ReglageLieu::est_habille)
        };
        let k = largeur_page_mm / self.viewbox[2];
        let (largeur, hauteur) = (self.viewbox[2] * k, self.viewbox[3] * k);
        let pts: Vec<(f64, f64)> = self.reperes.iter().map(|p| (p.x * k, p.y * k)).collect();
        let premier = self.reperes.iter().map(|p| p.etape).min().unwrap_or(0);

        // Le regroupement : la paire la plus proche d'abord, jusqu'à ce que plus
        // rien ne se touche.
        let mut groupes: Vec<Cluster> = (0..pts.len())
            .map(|i| Cluster {
                membres: vec![i],
                seul: seul(self.reperes[i].etape),
            })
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
                    if groupes[a].seul || groupes[b].seul {
                        continue;
                    }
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
        struct Pose<'a> {
            forme: Forme,
            diametre: f64,
            /// Les réglages d'un lieu resté seul.
            regle: Option<&'a ReglageLieu>,
            seul: bool,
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
                let regle = g.seul.then(|| reglage(rang(g.membres[0]))).flatten();
                let (forme, diametre) = epingle_de(r, regle);
                Pose {
                    forme,
                    diametre,
                    regle,
                    seul: g.seul,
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

        // Le calque des épingles, puis un par épingle à la couleur choisie.
        let couleur = |p: &Pose| p.regle?.couleur.as_deref().and_then(crate::couleur::parse);
        let goutte = |p: &Pose| chemin(p.forme, p.x / k, p.y / k, p.diametre / 2.0 / k);
        let chemins: Vec<Chemin> = poses
            .iter()
            .filter(|p| couleur(p).is_none())
            .map(goutte)
            .collect();
        if !chemins.is_empty() {
            self.calques.push(Calque::de(Role::Epingles, chemins));
        }
        for p in &poses {
            if let Some(c) = couleur(p) {
                self.calques.push(
                    Calque::de(Role::Epingles, vec![goutte(p)]).choisie(super::palette::hex(c)),
                );
            }
        }

        let mut textes: Vec<Texte> = std::mem::take(&mut self.textes);
        // Les numéros, dans la tête.
        for p in poses.iter().filter(|p| p.forme.est_numerotee()) {
            let n = if p.lieux > 1 { p.lieux } else { p.ordre };
            let s = n.to_string();
            let mut pt = p.diametre * 0.55 * 72.0 / 25.4;
            let l = mesure(&s, pt);
            if l > p.diametre * 0.8 {
                pt *= p.diametre * 0.8 / l;
            }
            let (cx, cy) = tete(p.forme, p.x, p.y, p.diametre / 2.0);
            let corps = pt * 25.4 / 72.0;
            let x = (cx - mesure(&s, pt) / 2.0) / k;
            let y = (cy + corps * 0.36) / k;
            let mut t = Texte::de(RoleTexte::Numero, s, x, y, corps / k);
            if let Some(c) = couleur(p) {
                t.encre = super::palette::numero_sur(c);
                t.encre_choisie = true;
            }
            textes.push(t);
        }

        // Les noms : glouton, les plus photographiés d'abord.
        let mut noms_tus = 0;
        if r.noms {
            let hauteur_nom = r.nom_pt * 25.4 / 72.0;
            let cap = hauteur_nom * 0.75;
            let ecart = 0.8;
            let boites: Vec<Rect> = poses
                .iter()
                .map(|p| boite(p.forme, p.x, p.y, p.diametre / 2.0))
                .collect();
            let mut ordre: Vec<usize> = (0..poses.len()).collect();
            // Un côté choisi d'abord, puis les lieux de l'auteur.
            let choix = |p: &Pose| (p.regle.is_none_or(|r| r.cote.is_none()), !p.seul);
            ordre.sort_by(|&a, &b| {
                choix(&poses[a])
                    .cmp(&choix(&poses[b]))
                    .then(poses[b].photos.cmp(&poses[a].photos))
                    .then(poses[a].ordre.cmp(&poses[b].ordre))
            });
            let traits = if autour.evite_trajet {
                traits(&self, k)
            } else {
                Vec::new()
            };
            let mut pris: Vec<Rect> = autour.reserve.to_vec();
            let mut posees: Vec<(usize, Texte)> = Vec::new();
            for i in ordre {
                let p = &poses[i];
                let note = une_ligne(p.regle.and_then(|r| r.note.as_deref()));
                let etiquette = match (p.nom.is_empty(), p.lieux > 1) {
                    (true, _) if note.is_none() => continue,
                    (false, true) if !p.forme.est_numerotee() => {
                        format!("{} · {}", p.nom, p.lieux)
                    }
                    _ => p.nom.clone(),
                };
                // Un côté choisi se tient : une étiquette plus large que la
                // carte se resserre au lieu de déborder.
                let cote = p.regle.and_then(|r| r.cote);
                let mesurer = |nom_pt: f64| {
                    let l_nom = mesure(&etiquette, nom_pt);
                    let l_note = note
                        .as_deref()
                        .map_or(0.0, |n| mesure(n, nom_pt * NOTE_SUR_NOM));
                    (l_nom, l_note, l_nom.max(l_note))
                };
                let mut nom_pt = r.nom_pt;
                let (mut l_nom, mut l_note, mut w) = mesurer(nom_pt);
                let place = largeur - 2.0 * autour.marge_mm;
                if cote.is_some() && w > place {
                    nom_pt *= place.max(0.0) / w;
                    (l_nom, l_note, w) = mesurer(nom_pt);
                }
                let echelle = nom_pt / r.nom_pt;
                let cap_nom = if etiquette.is_empty() {
                    0.0
                } else {
                    cap * echelle
                };
                // Sous le nom, un interligne et la hauteur de la note.
                let sous = match (&note, etiquette.is_empty()) {
                    (None, _) => 0.0,
                    (Some(_), true) => cap * echelle * NOTE_SUR_NOM,
                    (Some(_), false) => hauteur_nom * echelle * NOTE_SUR_NOM * 1.15,
                };
                let h = cap_nom + sous;
                let b = boites[i];
                let (cx, cy) = ((b.0 + b.2) / 2.0, (b.1 + b.3) / 2.0);
                let candidats: [(Cote, Rect); 4] = [
                    (
                        Cote::Droite,
                        (b.2 + ecart, cy - h / 2.0, b.2 + ecart + w, cy + h / 2.0),
                    ),
                    (
                        Cote::Gauche,
                        (b.0 - ecart - w, cy - h / 2.0, b.0 - ecart, cy + h / 2.0),
                    ),
                    (
                        Cote::Dessus,
                        (cx - w / 2.0, b.1 - ecart - h, cx + w / 2.0, b.1 - ecart),
                    ),
                    (
                        Cote::Dessous,
                        (cx - w / 2.0, b.3 + ecart, cx + w / 2.0, b.3 + ecart + h),
                    ),
                ];
                let libre = match cote {
                    Some(c) => candidats.iter().find(|(d, _)| *d == c).map(|&(d, q)| {
                        let m = autour.marge_mm;
                        let x = entre(q.0, m, largeur - m - w);
                        let y = entre(q.1, m, hauteur - m - h);
                        (d, (x, y, x + w, y + h))
                    }),
                    // Le premier côté libre du trait ; aucun ne l'est, celui
                    // qui en couvre le moins : un nom barré vaut mieux que tu.
                    None => candidats
                        .iter()
                        .copied()
                        .filter(|&(_, c)| {
                            dedans(c, largeur, hauteur, autour.marge_mm)
                                && !pris.iter().any(|&q| se_touchent(c, q))
                                && !boites.iter().any(|&q| se_touchent(c, q))
                        })
                        .min_by(|&(_, a), &(_, b)| {
                            trajet_couvert(a, &traits).total_cmp(&trajet_couvert(b, &traits))
                        }),
                };
                let Some((cote, c)) = libre else {
                    noms_tus += 1;
                    continue;
                };
                pris.push(c);
                // Chaque ligne se serre contre l'épingle, ou se centre sur elle.
                let bord = |l: f64| match cote {
                    Cote::Droite => c.0,
                    Cote::Gauche => c.0 + (w - l),
                    Cote::Dessus | Cote::Dessous => c.0 + (w - l) / 2.0,
                };
                if !etiquette.is_empty() {
                    let y = if note.is_none() { c.3 } else { c.1 + cap_nom };
                    posees.push((
                        p.ordre,
                        Texte::de(
                            RoleTexte::Nom,
                            etiquette,
                            bord(l_nom) / k,
                            y / k,
                            hauteur_nom * echelle / k,
                        ),
                    ));
                }
                if let Some(n) = note {
                    posees.push((
                        p.ordre,
                        Texte::de(
                            RoleTexte::Note,
                            n,
                            bord(l_note) / k,
                            c.3 / k,
                            hauteur_nom * echelle * NOTE_SUR_NOM / k,
                        ),
                    ));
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
