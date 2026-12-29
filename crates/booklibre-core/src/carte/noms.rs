//! Les noms d'un fond détaillé (K3) : villes, sommets et mers du relevé.
//!
//! **Ils cèdent la place.** Tout ce que l'auteur a mis est déjà posé quand ils
//! arrivent : un nom du fond qui toucherait une épingle, un autre nom, le titre,
//! l'échelle, le crédit ou le trajet essaie un autre côté, puis ne s'écrit pas.
//! Une ville que l'auteur a déjà nommée, ou sous une épingle, disparaît.
//!
//! Un nom vient d'une tuile, donc d'inconnus : nettoyé, borné, compté.

use super::detail::Vue;
use super::epingles::{
    boite, chemin, dedans, se_touchent, traits, trajet_couvert, une_ligne, Forme, Rect,
};
use super::tuile::Genre;
use super::{habillage, Calque, Dessin, Niveau, Page, ReglagesCarte, Role, RoleTexte, Texte};
use crate::langue::Langue;
use crate::ornement::{Chemin, Segment};

/// Une ville plus près d'un lieu de l'auteur que cela est ce lieu, en mm de page.
const MEME_LIEU_MM: f64 = 3.0;
/// Le vide entre deux sommets, pour qu'un massif n'en montre pas dix.
const ENTRE_SOMMETS_MM: f64 = 12.0;
/// Le vide que chaque nom garde autour de lui.
const VIDE_MM: f64 = 0.6;
const POINT_MM: f64 = 0.7;
/// Les noms gardés d'un relevé, par sorte, et la longueur d'un nom.
const GARDES: usize = 300;
const LETTRES_MAX: usize = 60;
const PT_PAR_MM: f64 = 72.0 / 25.4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sorte {
    Ville,
    Sommet,
    /// Une mer, ou une baie, plus petite.
    Mer {
        grande: bool,
    },
}

#[derive(Debug, Clone)]
pub(super) struct Nom {
    sorte: Sorte,
    /// En mm de dessin.
    x: f64,
    y: f64,
    fr: String,
    en: String,
    /// L'altitude d'un sommet, en mètres.
    altitude: Option<i32>,
}

impl Nom {
    fn texte(&self, langue: Langue) -> &str {
        match langue {
            Langue::Fr => &self.fr,
            Langue::En => &self.en,
        }
    }
}

/// Une écriture que la police d'un album latin sait poser.
fn est_latin(s: &str) -> bool {
    s.chars()
        .all(|c| (c as u32) < 0x250 || (0x1e00..0x1f00).contains(&(c as u32)) || c == '’')
        && s.chars().any(char::is_alphabetic)
}

/// Le premier nom qui s'écrit, réduit à sa première moitié quand il est double
/// (« Terranoa/Olbia »).
fn choisir(noms: &[&str]) -> Option<String> {
    noms.iter().find_map(|n| {
        let n = une_ligne(Some(n.split('/').next().unwrap_or("")))?;
        // OSM écrit parfois « pointe Cali » : un nom de carte commence en capitale.
        let mut c = n.chars();
        let n: String = c.next()?.to_uppercase().chain(c).collect();
        (est_latin(&n) && n.chars().count() <= LETTRES_MAX).then_some(n)
    })
}

/// Les noms du cadre, les plus importants d'abord dans chaque sorte.
pub(super) fn relever(vue: &Vue) -> Vec<Nom> {
    let [_, _, l, h] = vue.d.viewbox;
    let ville = vue.d.niveau == Niveau::Ville;
    let mut sortie = Vec::new();
    for couche in ["place", "mountain_peak", "water_name"] {
        let mut lus: Vec<(f64, Nom)> = Vec::new();
        for (c, o, place) in vue.objets(couche, Genre::Point) {
            let Some(&p) = o.chemins.first().and_then(|p| p.first()) else {
                continue;
            };
            let (x, y) = place(p);
            if !(0.0..=l).contains(&x) || !(0.0..=h).contains(&y) {
                continue;
            }
            let rang = c.nombre(o, "rank").unwrap_or(99.0);
            let altitude = c.nombre(o, "ele").filter(|e| e.abs() < 9_000.0);
            // Le plus petit passe d'abord.
            let (sorte, poids) = match (couche, c.texte(o, "class")) {
                ("place", classe) => {
                    let taille = match classe {
                        "city" => 0.0,
                        "town" => 1.0,
                        "village" => 2.0,
                        "suburb" | "quarter" if ville => 3.0,
                        _ => continue,
                    };
                    (Sorte::Ville, taille * 100.0 + rang)
                }
                ("mountain_peak", "peak" | "volcano") => {
                    (Sorte::Sommet, -altitude.unwrap_or(-9_000.0))
                }
                ("water_name", "ocean") => (Sorte::Mer { grande: true }, 0.0),
                ("water_name", "sea") => (Sorte::Mer { grande: true }, 1.0),
                ("water_name", "bay" | "lake") => (Sorte::Mer { grande: false }, 2.0 + rang),
                _ => continue,
            };
            let t = |cle| c.texte(o, cle);
            let nom = |langue| choisir(&[t(langue), t("name:latin"), t("name")]);
            let (Some(fr), Some(en)) = (nom("name:fr"), nom("name:en")) else {
                continue;
            };
            lus.push((
                poids,
                Nom {
                    sorte,
                    x,
                    y,
                    fr,
                    en,
                    altitude: altitude.map(|a| a.round() as i32),
                },
            ));
        }
        // À poids égal, un ordre qui ne dépend pas des tuiles.
        lus.sort_by(|a, b| {
            a.0.total_cmp(&b.0)
                .then_with(|| a.1.fr.cmp(&b.1.fr))
                .then(a.1.x.total_cmp(&b.1.x))
        });
        sortie.extend(lus.into_iter().take(GARDES).map(|(_, n)| n));
    }
    sortie
}

fn gonfler(r: Rect, m: f64) -> Rect {
    (r.0 - m, r.1 - m, r.2 + m, r.3 + m)
}

/// Le rectangle de ces chemins, points de contrôle compris, en mm de page.
fn etendue(c: &Chemin, k: f64) -> Option<Rect> {
    let mut r: Option<Rect> = None;
    let mut voir = |x: f64, y: f64| {
        let (x, y) = (x * k, y * k);
        let v = r.unwrap_or((x, y, x, y));
        r = Some((v.0.min(x), v.1.min(y), v.2.max(x), v.3.max(y)));
    };
    for s in &c.segments {
        match *s {
            Segment::Vers { x, y } | Segment::Ligne { x, y } => voir(x, y),
            Segment::Courbe {
                x1,
                y1,
                x2,
                y2,
                x,
                y,
            } => {
                voir(x1, y1);
                voir(x2, y2);
                voir(x, y);
            }
            Segment::Ferme => {}
        }
    }
    r
}

/// La place d'un texte posé, jambages compris, en mm de page.
fn place_de(t: &Texte, k: f64, page: &Page) -> Rect {
    let corps = t.corps_mm * k;
    let (x, y) = (t.x * k, t.y * k);
    let l = (page.mesure)(&t.texte, corps * PT_PAR_MM);
    (x, y - corps * 0.8, x + l, y + corps * 0.22)
}

/// Les encres des noms du fond : le halo, les villes et sommets, les mers.
#[derive(Debug, Clone)]
pub(super) struct EncresDesNoms {
    pub halo: String,
    pub terre: String,
    pub mer: String,
}

/// Écrit les noms du fond là où il reste de la place, et le halo de chaque texte
/// que le relief porterait mal.
pub(super) fn poser(
    mut d: Dessin,
    noms: &[Nom],
    encres: &EncresDesNoms,
    r: &ReglagesCarte,
    page: &Page,
) -> Dessin {
    for t in &mut d.textes {
        if t.role != RoleTexte::Numero {
            t.halo = Some(encres.halo.clone());
        }
    }
    let k = page.largeur_mm / d.viewbox[2];
    let (l, h) = (page.largeur_mm, d.viewbox[3] * k);
    let marge = 1.5
        + if r.cadre {
            habillage::MARGE_CADRE_MM
        } else {
            0.0
        };
    let trajet = traits(&d, k);
    let mut pris: Vec<Rect> = d.textes.iter().map(|t| place_de(t, k, page)).collect();
    for c in &d.calques {
        if matches!(c.role, Role::Epingles | Role::Reperes | Role::Echelle) {
            pris.extend(c.chemins.iter().filter_map(|c| etendue(c, k)));
        }
    }
    let lieux: Vec<(f64, f64)> = d
        .reperes
        .iter()
        .map(|p| (p.x * k, p.y * k))
        .chain(d.epingles.iter().map(|p| (p.x * k, p.y * k)))
        .collect();
    let mut nommes: Vec<String> = d.epingles.iter().map(|e| e.nom.to_lowercase()).collect();
    let loin = |de: &[(f64, f64)], x: f64, y: f64, mm: f64| {
        de.iter().all(|p| (p.0 - x).hypot(p.1 - y) >= mm)
    };

    let surface = l * h;
    let compte = |mm2: f64, max: usize| ((surface / mm2).ceil() as usize).min(max);
    let (mut villes, mut cimes, mut mers) = (compte(1_500.0, 40), compte(3_500.0, 15), 4);
    // Une petite carte se lit encore : ses noms rapetissent, jamais sous 5 points.
    let corps_de = |mm: f64| mm.min((l * mm / 130.0).max(1.9));
    let (mut points, mut coeurs, mut triangles) = (Vec::new(), Vec::new(), Vec::new());
    let mut sommets: Vec<(f64, f64)> = Vec::new();
    let r3 = super::r3;

    for n in noms {
        let (x, y) = (n.x * k, n.y * k);
        let (reste, corps, role) = match n.sorte {
            Sorte::Ville if r.villes => (&mut villes, corps_de(2.6), RoleTexte::Ville),
            Sorte::Sommet if r.sommets => (&mut cimes, corps_de(2.35), RoleTexte::Sommet),
            Sorte::Mer { grande } if r.villes => (
                &mut mers,
                corps_de(if grande { 4.2 } else { 2.8 }),
                RoleTexte::Mer,
            ),
            _ => continue,
        };
        let nom = n.texte(r.langue_fond);
        if *reste == 0
            || (role == RoleTexte::Ville && !loin(&lieux, x, y, MEME_LIEU_MM))
            || (role != RoleTexte::Sommet && nommes.contains(&nom.to_lowercase()))
            || (role == RoleTexte::Sommet && !loin(&sommets, x, y, ENTRE_SOMMETS_MM))
        {
            continue;
        }
        let texte = match n.altitude {
            Some(a) if role == RoleTexte::Sommet => format!("{nom}\u{a0}{a}\u{a0}m"),
            _ => nom.to_string(),
        };
        let w = (page.mesure)(&texte, corps * PT_PAR_MM);
        let (haut, bas) = (corps * 0.78, corps * 0.22);
        let e = POINT_MM + 0.5;
        // La ligne de base : son début, et sa hauteur.
        let a_cote = y + corps * 0.28;
        let candidats: Vec<(f64, f64)> = match role {
            RoleTexte::Mer => vec![(x - w / 2.0, y + corps * 0.28)],
            _ => vec![
                (x + e, a_cote),
                (x - e - w, a_cote),
                (x - w / 2.0, y - e - bas * 0.5),
                (x - w / 2.0, y + e + haut),
                (x + e * 0.6, y - e * 0.6 - bas * 0.5),
                (x + e * 0.6, y + e * 0.6 + haut),
                (x - e * 0.6 - w, y - e * 0.6 - bas * 0.5),
                (x - e * 0.6 - w, y + e * 0.6 + haut),
            ],
        };
        let libre = |q: Rect| {
            dedans(q, l, h, marge)
                && !pris.iter().any(|&p| se_touchent(gonfler(q, VIDE_MM), p))
                && trajet_couvert(q, &trajet) == 0.0
        };
        let marque = boite(Forme::Disque, x, y, POINT_MM);
        if role != RoleTexte::Mer && !libre(marque) {
            continue;
        }
        let Some((tx, ty, q)) = candidats
            .into_iter()
            .map(|(tx, ty)| (tx, ty, (tx, ty - haut, tx + w, ty + bas)))
            .find(|c| libre(c.2))
        else {
            continue;
        };
        *reste -= 1;
        nommes.push(nom.to_lowercase());
        pris.push(q);
        match role {
            RoleTexte::Ville => {
                pris.push(marque);
                points.push(chemin(Forme::Disque, n.x, n.y, POINT_MM / k));
                coeurs.push(chemin(Forme::Disque, n.x, n.y, POINT_MM * 0.6 / k));
            }
            RoleTexte::Sommet => {
                pris.push(marque);
                sommets.push((x, y));
                let u = 0.9 / k;
                let p = |dx: f64, dy: f64| (r3(n.x + dx * u), r3(n.y + dy * u));
                let ((x0, y0), (x1, y1), (x2, y2)) = (p(-1.0, 0.78), p(0.0, -1.0), p(1.0, 0.78));
                triangles.push(Chemin {
                    segments: vec![
                        Segment::Vers { x: x0, y: y0 },
                        Segment::Ligne { x: x1, y: y1 },
                        Segment::Ligne { x: x2, y: y2 },
                        Segment::Ferme,
                    ],
                    evenodd: false,
                });
            }
            _ => {}
        }
        let mut t = Texte::de(role, texte, tx / k, ty / k, corps / k);
        t.encre_choisie = true;
        if role == RoleTexte::Mer {
            t.encre = encres.mer.clone();
        } else {
            t.encre = encres.terre.clone();
            t.halo = Some(encres.halo.clone());
        }
        d.textes.push(t);
    }

    // Sous le trajet et les épingles.
    let rang = d
        .calques
        .iter()
        .position(|c| c.role != Role::Detail)
        .unwrap_or(d.calques.len());
    let marques = [
        (points, &encres.terre),
        (coeurs, &encres.halo),
        (triangles, &encres.terre),
    ]
    .into_iter()
    .filter(|(c, _)| !c.is_empty())
    .map(|(chemins, encre)| {
        let mut c = Calque::de(Role::Detail, chemins).choisie(encre.clone());
        c.style = super::Style::Remplir;
        c
    });
    d.calques.splice(rang..rang, marques);
    d
}

#[cfg(test)]
#[path = "noms/tests.rs"]
mod tests;
