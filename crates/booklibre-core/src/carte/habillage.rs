//! Le titre, le cadre et l'échelle d'une carte (K1).
//!
//! [`poser`] les met sur le dessin **avant** les épingles : elles passent
//! dessus, et leurs noms évitent les rectangles rendus. Comme les épingles, tout
//! se décide en millimètres sur la page. Sans aucun des trois, le dessin
//! ressort tel quel.
//!
//! Le titre se pose dans le premier coin sans épingle (en haut à gauche
//! d'abord), l'échelle dans le premier coin libre en partant du bas ; aucun de
//! libre, celui qui en cache le moins.

use super::epingles::{se_touchent, une_ligne, Rect};
use super::{Calque, Dessin, Niveau, Page, ReglagesCarte, Role, RoleTexte, Style, Texte};
use crate::ornement::{Chemin, Segment};

/// Ce que le cadre prend au bord de la carte, en mm de page : rien de ce qui
/// s'écrit n'y entre.
pub(super) const MARGE_CADRE_MM: f64 = 4.0;
/// Les deux filets : leur retrait du bord et leur épaisseur, en mm de page.
const FILETS_MM: [(f64, f64); 2] = [(1.2, 0.5), (2.4, 0.15)];
/// Le vide autour du titre et de l'échelle, au bord d'une carte sans cadre.
const MARGE_MM: f64 = 3.0;
/// Le crédit que le fond détaillé doit (OpenFreeMap, OpenMapTiles, ODbL), à
/// recopier tel quel, en anglais, et sur la carte.
pub const CREDIT: [&str; 2] = [
    "© OpenMapTiles · Data from OpenStreetMap",
    "openstreetmap.org/copyright",
];
const CREDIT_MM: f64 = 1.9;
const CREDIT_MARGE_MM: f64 = 1.5;
const PT_PAR_MM: f64 = 72.0 / 25.4;

/// La plus grande longueur ronde (1, 2 ou 5 fois une puissance de dix) d'au
/// plus `km`.
pub(super) fn longueur_ronde(km: f64) -> f64 {
    let dix = 10f64.powi(km.max(1e-3).log10().floor() as i32);
    [5.0, 2.0, 1.0]
        .iter()
        .map(|m| m * dix)
        .find(|l| *l <= km)
        .unwrap_or(dix)
}

fn rectangle((x0, y0, x1, y1): Rect, k: f64) -> Chemin {
    let p = |v: f64| super::r3(v / k);
    Chemin {
        segments: vec![
            Segment::Vers { x: p(x0), y: p(y0) },
            Segment::Ligne { x: p(x1), y: p(y0) },
            Segment::Ligne { x: p(x1), y: p(y1) },
            Segment::Ligne { x: p(x0), y: p(y1) },
            Segment::Ferme,
        ],
        evenodd: false,
    }
}

#[derive(Clone, Copy)]
struct Coin {
    droite: bool,
    bas: bool,
}

const COINS: [Coin; 4] = [
    Coin {
        droite: false,
        bas: false,
    },
    Coin {
        droite: true,
        bas: false,
    },
    Coin {
        droite: false,
        bas: true,
    },
    Coin {
        droite: true,
        bas: true,
    },
];

/// Le coin d'un bloc de `w` sur `h` : le premier sans rien dessous, sinon celui
/// qui cache le moins.
fn coin(
    ordre: [usize; 4],
    (w, h): (f64, f64),
    (largeur, hauteur): (f64, f64),
    marge: f64,
    pris: &[Rect],
) -> (Coin, Rect) {
    ordre
        .iter()
        .map(|&i| {
            let c = COINS[i];
            let x = if c.droite { largeur - marge - w } else { marge };
            let y = if c.bas { hauteur - marge - h } else { marge };
            (c, (x, y, x + w, y + h))
        })
        .min_by_key(|&(_, r)| pris.iter().filter(|&&q| se_touchent(r, q)).count())
        .expect("quatre coins")
}

/// Le cadre, l'échelle et le titre que les réglages demandent, et les
/// rectangles (en mm de page) que les noms des lieux évitent.
pub(super) fn poser(
    mut d: Dessin,
    r: &ReglagesCarte,
    page: &Page,
    epingles: &[Rect],
) -> (Dessin, Vec<Rect>) {
    let k = page.largeur_mm / d.viewbox[2];
    let taille = (page.largeur_mm, d.viewbox[3] * k);
    let marge = MARGE_MM + if r.cadre { MARGE_CADRE_MM } else { 0.0 };
    let place = (taille.0 - 2.0 * marge).max(taille.0 * 0.2);
    let mut pris = epingles.to_vec();

    if r.cadre {
        for (retrait, epaisseur) in FILETS_MM {
            // Une boîte minuscule garde un cadre à sa mesure.
            let e = retrait.min(taille.0.min(taille.1) * 0.1);
            let filet = rectangle((e, e, taille.0 - e, taille.1 - e), k);
            let mut c = Calque::de(Role::Cadre, vec![filet]);
            c.style = Style::Tracer {
                epaisseur_mm: epaisseur / k,
                pointille: None,
            };
            d.calques.push(c);
        }
    }

    let titre = une_ligne(r.titre.as_deref());
    let sous_titre = une_ligne(r.sous_titre.as_deref());
    if titre.is_some() || sous_titre.is_some() {
        let corps = (taille.0 * 0.055).clamp(4.0, 14.0);
        // (rôle, texte, corps, largeur), chaque ligne resserrée à la place.
        let ligne = |role, texte: Option<String>, corps: f64| {
            let texte = texte?;
            let l = (page.mesure)(&texte, corps * PT_PAR_MM);
            let serre = if l > place { place / l } else { 1.0 };
            Some((role, texte, corps * serre, l * serre))
        };
        let lignes: Vec<_> = [
            ligne(RoleTexte::Titre, titre, corps),
            ligne(RoleTexte::SousTitre, sous_titre, (corps * 0.42).max(2.6)),
        ]
        .into_iter()
        .flatten()
        .collect();
        let w = lignes.iter().map(|l| l.3).fold(0.0, f64::max);
        let h: f64 = lignes.iter().map(|l| l.2 * 1.25).sum();
        let (c, b) = coin([0, 1, 2, 3], (w, h), taille, marge, &pris);
        let mut y = b.1;
        for (role, texte, corps, l) in lignes {
            let x = if c.droite { b.2 - l } else { b.0 };
            d.textes.push(Texte::de(
                role,
                texte,
                x / k,
                (y + corps * 0.85) / k,
                corps / k,
            ));
            y += corps * 1.25;
        }
        pris.push(b);
    }

    // Le crédit du fond détaillé (K2) : une obligation, donc toujours, en bas à
    // droite ; sur deux lignes quand la carte est étroite.
    if d.raster.is_some() {
        let marge = CREDIT_MARGE_MM + if r.cadre { MARGE_CADRE_MM } else { 0.0 };
        let place = (taille.0 - 2.0 * marge).max(taille.0 * 0.5);
        let l = |s: &str| (page.mesure)(s, CREDIT_MM * PT_PAR_MM);
        let entier = CREDIT.join(" · ");
        let lignes: Vec<String> = if l(&entier) <= place {
            vec![entier]
        } else {
            CREDIT.iter().map(|s| s.to_string()).collect()
        };
        let large = lignes.iter().map(|s| l(s)).fold(0.0, f64::max);
        let serre = (place / large).min(1.0);
        let (corps, w) = (CREDIT_MM * serre, large * serre);
        let (x1, y1) = (taille.0 - marge, taille.1 - marge);
        let pas = corps * 1.25;
        let n = lignes.len() as f64;
        for (i, s) in lignes.into_iter().enumerate() {
            let y = y1 - corps * 0.25 - pas * (n - 1.0 - i as f64);
            let x = x1 - l(&s) * serre;
            d.textes
                .push(Texte::de(RoleTexte::Credit, s, x / k, y / k, corps / k));
        }
        pris.push((x1 - w, y1 - pas * n, x1, y1));
    }

    if r.echelle && d.niveau != Niveau::Monde {
        let km_par_mm = d.km_par_mm() / k;
        let km = longueur_ronde(taille.0 * 0.28 * km_par_mm);
        let barre = km / km_par_mm;
        let corps = 2.5f64.min(taille.0 * 0.05);
        let epais = corps * 0.4;
        let (zero, fin) = ("0".to_string(), format!("{km}\u{a0}km"));
        let l = |s: &str| (page.mesure)(s, corps * PT_PAR_MM);
        let (l0, l1) = (l(&zero), l(&fin));
        // Les chiffres se centrent sur les bouts de la barre.
        let (w, h) = (barre + (l0 + l1) / 2.0, corps * 1.2 + epais);
        let (_, b) = coin([2, 3, 0, 1], (w, h), taille, marge, &pris);
        let x = b.0 + l0 / 2.0;
        let (haut, bas) = (b.3 - epais, b.3);
        let filet = epais * 0.18;
        let quart = barre / 4.0;
        // Deux filets sur toute la longueur, et un quart sur deux plein.
        let blocs = [
            (x, haut, x + barre, haut + filet),
            (x, bas - filet, x + barre, bas),
            (x, haut, x + quart, bas),
            (x + 2.0 * quart, haut, x + 3.0 * quart, bas),
            (x + barre - filet, haut, x + barre, bas),
        ];
        let chemins = blocs.iter().map(|&r| rectangle(r, k)).collect();
        d.calques.push(Calque::de(Role::Echelle, chemins));
        let y = (haut - corps * 0.35) / k;
        for (s, x, l) in [(zero, x, l0), (fin, x + barre, l1)] {
            d.textes.push(Texte::de(
                RoleTexte::Echelle,
                s,
                (x - l / 2.0) / k,
                y,
                corps / k,
            ));
        }
        pris.push(b);
    }

    let reserve = pris.split_off(epingles.len());
    (d, reserve)
}

#[cfg(test)]
mod tests;
