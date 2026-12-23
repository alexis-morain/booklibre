//! Les livres que Peecho relie dans les formats de l'app, et les règles de sa
//! page de paiement : une seule table format + finition, la longueur d'un
//! titre de dos, et la seule adresse que l'app a le droit d'ouvrir.
//!
//! Relevés du 23/12/2026, sur chaque livre. Le même PDF sert à
//! toutes les reliures d'un format : ce qui change est ce qu'on lui demande,
//! ses bornes et l'épaisseur de son dos.

use crate::model::Size;
use crate::printer::{CodesQuatrieme, DosMesure, PrinterProfile};
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Finition {
    Rigide,
    RigideLuxe,
    Souple,
    SoupleLuxe,
}

use Finition::{Rigide, RigideLuxe, Souple, SoupleLuxe};

/// `(format, finition, pages_min, pages_max)`, en pages du PDF, couverture
/// comprise. Les livres ouverts à la vente, rien d'autre : ses livres à plat, et
/// ceux qu'il ne livre pas en France, ne sont pas ici.
const TABLE: &[(&str, Finition, usize, usize)] = &[
    ("carre-21", Rigide, 24, 300),
    ("carre-21", RigideLuxe, 20, 480),
    ("carre-21", Souple, 20, 300),
    ("carre-29", Rigide, 24, 300),
    ("portrait-a4", Rigide, 24, 300),
    ("portrait-a4", RigideLuxe, 24, 480),
    ("portrait-a4", Souple, 20, 300),
    ("portrait-a4", SoupleLuxe, 20, 480),
    ("paysage-a4", Rigide, 24, 300),
    ("paysage-a4", RigideLuxe, 24, 480),
    ("paysage-a4", Souple, 20, 300),
    ("portrait-lettre", Rigide, 24, 300),
    ("paysage-lettre", Rigide, 24, 300),
    ("portrait-a5", Rigide, 24, 300),
    ("portrait-a5", RigideLuxe, 20, 480),
    ("portrait-a5", Souple, 20, 300),
    ("paysage-a5", Rigide, 24, 300),
    ("paysage-a5", Souple, 20, 300),
];

/// L'épaisseur sous laquelle Peecho réduit le titre jusqu'à l'illisible.
const TITRE_MIN_MM: f64 = 8.0;

// L'épaisseur du dos, relevée le 23/12/2026 à l'API réelle, de deux en deux
// pages jusqu'à 130 puis de dix en dix. Son bac à sable en annonce une autre,
// plus épaisse et la même pour toutes les tailles : ne pas s'y fier.

/// Rigide, carrés et A5 : cinq épaisseurs de carton, 54 pages pour un titre.
#[rustfmt::skip]
const RIGIDE: &[(usize, f64)] = &[
    (24, 6.76), (52, 6.76), (54, 11.25), (102, 11.25), (104, 15.75), (150, 15.75), (160, 20.24),
    (200, 20.24), (210, 24.74), (250, 24.74), (260, 29.24), (300, 29.24),
];
/// Rigide A4 : 36 pages pour un titre.
#[rustfmt::skip]
const RIGIDE_A4: &[(usize, f64)] = &[
    (24, 7.0), (34, 7.0), (36, 10.0), (70, 10.0), (72, 12.0), (94, 12.0), (96, 14.0), (118, 14.0),
    (120, 16.0), (140, 16.0), (150, 18.0), (160, 18.0), (170, 20.0), (190, 20.0), (200, 22.0),
    (210, 22.0), (220, 24.0), (230, 24.0), (240, 26.0), (250, 26.0), (260, 28.0), (280, 28.0),
    (290, 30.0), (300, 30.0),
];
/// Rigide Lettre, la gamme américaine : un titre dès 24 pages.
#[rustfmt::skip]
const RIGIDE_LETTRE: &[(usize, f64)] = &[
    (24, 8.0), (32, 8.0), (34, 9.0), (46, 9.0), (48, 10.0), (60, 10.0), (62, 11.0), (74, 11.0),
    (76, 12.0), (86, 12.0), (88, 13.0), (100, 13.0), (102, 14.0), (114, 14.0), (116, 15.0),
    (128, 15.0), (130, 16.0), (140, 16.0), (150, 17.0), (160, 18.0), (170, 19.0), (180, 19.0),
    (190, 20.0), (200, 21.0), (210, 22.0), (220, 22.0), (230, 23.0), (240, 24.0), (250, 25.0),
    (260, 25.0), (270, 26.0), (280, 27.0), (290, 27.0), (300, 28.0),
];
/// Rigide luxe : 42 pages pour un titre.
#[rustfmt::skip]
const RIGIDE_LUXE: &[(usize, f64)] = &[
    (20, 6.5), (22, 6.6), (24, 6.8), (26, 6.9), (28, 7.1), (30, 7.2), (32, 7.3), (34, 7.5),
    (36, 7.6), (38, 7.8), (40, 7.9), (42, 8.1), (44, 8.2), (46, 8.4), (48, 8.5), (50, 8.6),
    (52, 8.8), (54, 8.9), (56, 9.1), (58, 9.2), (60, 9.4), (62, 9.5), (64, 9.6), (66, 9.8),
    (68, 9.9), (70, 10.1), (72, 10.2), (74, 10.4), (76, 10.5), (78, 10.7), (80, 10.8), (82, 10.9),
    (84, 11.1), (86, 11.2), (88, 11.4), (90, 11.5), (92, 11.7), (94, 11.8), (96, 12.0), (98, 12.1),
    (100, 12.2), (102, 12.4), (104, 12.5), (106, 12.7), (108, 12.8), (110, 13.0), (112, 13.1),
    (114, 13.2), (116, 13.4), (118, 13.5), (120, 13.7), (122, 13.8), (124, 14.0), (126, 14.1),
    (128, 14.3), (130, 14.4), (140, 15.1), (150, 15.8), (160, 16.6), (170, 17.3), (180, 18.0),
    (190, 18.7), (200, 19.4), (210, 20.2), (220, 20.9), (230, 21.6), (240, 22.3), (250, 23.0),
    (260, 23.8), (270, 24.5), (280, 25.2), (290, 25.9), (300, 26.6), (310, 27.4), (320, 28.1),
    (330, 28.8), (340, 29.5), (350, 30.2), (360, 31.0), (370, 31.7), (380, 32.4), (390, 33.1),
    (400, 33.8), (410, 34.6), (420, 35.3), (430, 36.0), (440, 36.7), (450, 37.4), (460, 38.2),
    (470, 38.9), (480, 39.6),
];
/// Souple : 98 pages pour un titre.
#[rustfmt::skip]
const SOUPLE: &[(usize, f64)] = &[
    (20, 1.7), (22, 1.8), (24, 2.0), (26, 2.1), (28, 2.3), (30, 2.5), (32, 2.6), (34, 2.8),
    (36, 3.0), (38, 3.1), (40, 3.3), (42, 3.5), (44, 3.6), (46, 3.8), (48, 4.0), (50, 4.1),
    (52, 4.3), (54, 4.5), (56, 4.6), (58, 4.8), (60, 5.0), (62, 5.1), (64, 5.3), (66, 5.4),
    (68, 5.6), (70, 5.8), (72, 5.9), (74, 6.1), (76, 6.3), (78, 6.4), (80, 6.6), (82, 6.8),
    (84, 6.9), (86, 7.1), (88, 7.3), (90, 7.4), (92, 7.6), (94, 7.8), (96, 7.9), (98, 8.1),
    (100, 8.3), (102, 8.4), (104, 8.6), (106, 8.7), (108, 8.9), (110, 9.1), (112, 9.2), (114, 9.4),
    (116, 9.6), (118, 9.7), (120, 9.9), (122, 10.1), (124, 10.2), (126, 10.4), (128, 10.6),
    (130, 10.7), (140, 11.6), (150, 12.4), (160, 13.2), (170, 14.0), (180, 14.9), (190, 15.7),
    (200, 16.5), (210, 17.3), (220, 18.2), (230, 19.0), (240, 19.8), (250, 20.6), (260, 21.5),
    (270, 22.3), (280, 23.1), (290, 23.9), (300, 24.8),
];
/// Souple luxe : 102 pages pour un titre.
#[rustfmt::skip]
const SOUPLE_LUXE: &[(usize, f64)] = &[
    (20, 1.6), (22, 1.7), (24, 1.9), (26, 2.0), (28, 2.2), (30, 2.3), (32, 2.5), (34, 2.7),
    (36, 2.8), (38, 3.0), (40, 3.1), (42, 3.3), (44, 3.4), (46, 3.6), (48, 3.7), (50, 3.9),
    (52, 4.1), (54, 4.2), (56, 4.4), (58, 4.5), (60, 4.7), (62, 4.8), (64, 5.0), (66, 5.1),
    (68, 5.3), (70, 5.5), (72, 5.6), (74, 5.8), (76, 5.9), (78, 6.1), (80, 6.2), (82, 6.4),
    (84, 6.6), (86, 6.7), (88, 6.9), (90, 7.0), (92, 7.2), (94, 7.3), (96, 7.5), (98, 7.6),
    (100, 7.8), (102, 8.0), (104, 8.1), (106, 8.3), (108, 8.4), (110, 8.6), (112, 8.7), (114, 8.9),
    (116, 9.0), (118, 9.2), (120, 9.4), (122, 9.5), (124, 9.7), (126, 9.8), (128, 10.0),
    (130, 10.1), (140, 10.9), (150, 11.7), (160, 12.5), (170, 13.3), (180, 14.0), (190, 14.8),
    (200, 15.6), (210, 16.4), (220, 17.2), (230, 17.9), (240, 18.7), (250, 19.5), (260, 20.3),
    (270, 21.1), (280, 21.8), (290, 22.6), (300, 23.4), (310, 24.2), (320, 25.0), (330, 25.7),
    (340, 26.5), (350, 27.3), (360, 28.1), (370, 28.9), (380, 29.6), (390, 30.4), (400, 31.2),
    (410, 32.0), (420, 32.8), (430, 33.5), (440, 34.3), (450, 35.1), (460, 35.9), (470, 36.7),
    (480, 37.4),
];

/// Le dos dépend de la finition, et en rigide de la taille aussi.
fn dos_releve(format: &str, finition: Finition) -> DosMesure {
    DosMesure {
        points: match (finition, format) {
            (Rigide, "portrait-a4" | "paysage-a4") => RIGIDE_A4,
            (Rigide, "portrait-lettre" | "paysage-lettre") => RIGIDE_LETTRE,
            (Rigide, _) => RIGIDE,
            (RigideLuxe, _) => RIGIDE_LUXE,
            (Souple, _) => SOUPLE,
            (SoupleLuxe, _) => SOUPLE_LUXE,
        },
        titre_min_mm: TITRE_MIN_MM,
    }
}

/// Un livre qu'on peut commander, et le profil Peecho réglé sur lui : le
/// contrôle le lit comme n'importe quel profil, bornes et dos compris.
pub struct Livre {
    pub format: &'static str,
    pub finition: Finition,
    pub profil: PrinterProfile,
}

static LIVRES: LazyLock<Vec<Livre>> = LazyLock::new(|| {
    let peecho = PrinterProfile::par_id("peecho").expect("le profil Peecho existe");
    TABLE
        .iter()
        .map(|&(format, finition, min, max)| {
            let mut profil = peecho.clone();
            profil.pages_min = min;
            profil.pages_max = max;
            profil.dos_mesure = Some(dos_releve(format, finition));
            // Son code-barres de droite n'est que sur les rigides.
            if !matches!(finition, Rigide | RigideLuxe) {
                profil.codes_quatrieme = profil.codes_quatrieme.map(|c| CodesQuatrieme {
                    droite_mm: [0.0, 0.0],
                    ..c
                });
            }
            Livre {
                format,
                finition,
                profil,
            }
        })
        .collect()
});

pub fn tous() -> &'static [Livre] {
    &LIVRES
}

pub fn livre(format: &str, finition: Finition) -> Option<&'static Livre> {
    tous()
        .iter()
        .find(|l| l.format == format && l.finition == finition)
}

/// Le dos qu'un imprimeur annonce pour cet album. Chez Peecho il dépend du
/// livre : tant qu'aucune reliure n'est choisie, c'est celui du rigide de cette
/// taille, le premier que Commander propose.
pub fn dos_mesure(profil: &PrinterProfile, trim: Size) -> Option<DosMesure> {
    profil.dos_mesure.or_else(|| {
        if profil.formats.is_empty() {
            return None;
        }
        livre(&crate::format::nom(trim), Rigide)?.profil.dos_mesure
    })
}

// ---- le titre du dos ------------------------------------------------------

/// Le relais n'en prend pas plus.
pub const TITRE_MAX: usize = 60;
/// Le corps où Peecho compose le dos, en points, avant de le réduire à son
/// épaisseur. Il ne le réduit pas à sa longueur.
const CORPS_PT: f64 = 16.0;
/// Ce qui reste libre en tête et en pied du dos, ensemble.
const RETRAIT_MM: f64 = 20.0;

/// Ce qui empêche un titre d'aller sur le dos.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TitreRefuse {
    /// Plus de [`TITRE_MAX`] caractères.
    Caracteres,
    /// Plus long que le dos.
    Longueur,
}

/// La chasse d'un caractère en Arial, en millièmes de corps. Une lettre
/// accentuée a celle de sa lettre nue. Ce que la table ne connaît pas compte
/// pour un cadratin et plus : on refuse un titre qui aurait tenu plutôt que
/// d'en laisser déborder un.
fn chasse(c: char) -> u32 {
    use unicode_normalization::UnicodeNormalization;
    match c {
        'i' | 'j' | 'l' | '‘' | '’' | 'ł' => 222,
        '\'' => 191,
        '|' => 260,
        ' ' | '\u{a0}' | '\u{202f}' | '!' | ',' | '.' | '/' | ':' | ';' | '\\' | '[' | ']'
        | 'I' | 'f' | 't' | 'ı' => 278,
        '-' | '(' | ')' | '`' | 'r' | '·' | '“' | '”' | '{' | '}' => 334,
        '"' => 355,
        '*' | '°' | '•' => 400,
        '^' => 469,
        'J' | 'c' | 'k' | 's' | 'v' | 'x' | 'y' | 'z' => 500,
        '0'..='9'
        | '#'
        | '$'
        | '€'
        | '?'
        | '_'
        | 'L'
        | 'Ł'
        | 'a'
        | 'b'
        | 'd'
        | 'e'
        | 'g'
        | 'h'
        | 'n'
        | 'o'
        | 'p'
        | 'q'
        | 'u'
        | '«'
        | '»'
        | '–' => 556,
        '+' | '<' | '=' | '>' | '~' => 584,
        'F' | 'T' | 'Z' | 'ß' | 'ø' => 611,
        '&' | 'A' | 'B' | 'E' | 'K' | 'P' | 'S' | 'V' | 'X' | 'Y' => 667,
        'C' | 'D' | 'H' | 'N' | 'R' | 'U' | 'w' => 722,
        'G' | 'O' | 'Q' | 'Ø' => 778,
        'M' | 'm' => 833,
        '%' | 'æ' => 889,
        'W' | 'œ' => 944,
        'Æ' | 'Œ' | '—' | '…' => 1000,
        '@' => 1015,
        _ => match std::iter::once(c).nfd().next() {
            // Le point du i cède la place à l'accent, plus large que lui.
            Some('i') => 278,
            Some(nue) if nue != c => chasse(nue),
            _ if c.is_alphabetic() => 1015,
            _ => 1400,
        },
    }
}

pub fn largeur_arial_mm(texte: &str) -> f64 {
    let milliemes: u32 = texte.chars().map(chasse).sum();
    f64::from(milliemes) / 1000.0 * CORPS_PT * 25.4 / 72.0
}

/// Un titre qu'on ne coupe jamais : il tient sur un livre de `hauteur_mm`, ou
/// il se refuse. Vide, il tient toujours.
pub fn verifier_titre(texte: &str, hauteur_mm: f64) -> Result<(), TitreRefuse> {
    if texte.chars().count() > TITRE_MAX {
        Err(TitreRefuse::Caracteres)
    } else if largeur_arial_mm(texte) > hauteur_mm - RETRAIT_MM {
        Err(TitreRefuse::Longueur)
    } else {
        Ok(())
    }
}

// ---- l'adresse de paiement ------------------------------------------------

/// Les langues que la page de Peecho sait parler.
const LANGUES: [&str; 9] = ["en", "es", "nl", "de", "fi", "sv", "it", "fr", "pl"];

fn uuid(s: &str) -> bool {
    s.len() == 36
        && s.bytes().enumerate().all(|(i, b)| match i {
            8 | 13 | 18 | 23 => b == b'-',
            _ => matches!(b, b'0'..=b'9' | b'a'..=b'f'),
        })
}

/// L'adresse de la page de paiement, reconstruite à partir de ses trois
/// morceaux reconnus, ou rien. La forme est fermée : pas de port, pas
/// d'identifiants, pas de paramètre de plus. L'hôte d'essai ne passe que dans
/// un build qui parle au bac à sable.
pub fn adresse_de_paiement(url: &str, bac_a_sable: bool) -> Option<String> {
    let (hote, reste) = url.strip_prefix("https://")?.split_once('/')?;
    if hote != "www.peecho.com" && !(bac_a_sable && hote == "test.www.peecho.com") {
        return None;
    }
    let (langue, reste) = reste.strip_prefix("checkout/print/")?.split_once('/')?;
    let (page, jeton) = reste.split_once("?token=")?;
    (LANGUES.contains(&langue) && uuid(page) && uuid(jeton))
        .then(|| format!("https://{hote}/checkout/print/{langue}/{page}?token={jeton}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mm(format: &str, finition: Finition, pages: usize) -> Option<f64> {
        livre(format, finition)
            .unwrap()
            .profil
            .dos_mesure
            .unwrap()
            .mm(pages)
    }

    /// Les livres ouverts à la sortie (contrat, section 15), leurs bornes et
    /// leur page. Rien d'autre ne se commande, même si le relais l'annonçait.
    #[test]
    fn la_table_est_la_liste_des_livres_ouverts() {
        let attendus = [
            ("carre-21", Rigide, 24, 300, 210.0, 210.0),
            ("carre-21", RigideLuxe, 20, 480, 210.0, 210.0),
            ("carre-21", Souple, 20, 300, 210.0, 210.0),
            ("carre-29", Rigide, 24, 300, 294.0, 294.0),
            ("portrait-a4", Rigide, 24, 300, 210.0, 297.0),
            ("portrait-a4", RigideLuxe, 24, 480, 210.0, 297.0),
            ("portrait-a4", Souple, 20, 300, 210.0, 297.0),
            ("portrait-a4", SoupleLuxe, 20, 480, 210.0, 297.0),
            ("paysage-a4", Rigide, 24, 300, 297.0, 210.0),
            ("paysage-a4", RigideLuxe, 24, 480, 297.0, 210.0),
            ("paysage-a4", Souple, 20, 300, 297.0, 210.0),
            ("portrait-lettre", Rigide, 24, 300, 216.0, 280.0),
            ("paysage-lettre", Rigide, 24, 300, 280.0, 216.0),
            ("portrait-a5", Rigide, 24, 300, 148.0, 210.0),
            ("portrait-a5", RigideLuxe, 20, 480, 148.0, 210.0),
            ("portrait-a5", Souple, 20, 300, 148.0, 210.0),
            ("paysage-a5", Rigide, 24, 300, 210.0, 148.0),
            ("paysage-a5", Souple, 20, 300, 210.0, 148.0),
        ];
        let table: Vec<_> = tous()
            .iter()
            .map(|l| {
                let t = crate::format::parse(l.format).unwrap();
                let (min, max) = (l.profil.pages_min, l.profil.pages_max);
                (l.format, l.finition, min, max, t.w, t.h)
            })
            .collect();
        assert_eq!(table, attendus);
        let mut formats: Vec<_> = table.iter().map(|l| l.0).collect();
        formats.dedup();
        assert_eq!(crate::printer::formats_imprimables(), formats);
    }

    /// Chaque livre a son dos sur toute l'étendue de ses bornes, jamais
    /// extrapolé.
    #[test]
    fn chaque_livre_connait_son_dos_sur_toutes_ses_bornes() {
        for l in tous() {
            for p in (l.profil.pages_min..=l.profil.pages_max).step_by(2) {
                assert!(
                    mm(l.format, l.finition, p).is_some(),
                    "{} {:?} {p}",
                    l.format,
                    l.finition
                );
            }
        }
    }

    /// Le titre se décide sur le dos réel de chaque famille : au seuil il part,
    /// deux pages dessous il ne part pas.
    #[test]
    fn le_titre_part_au_seuil_de_sa_famille_et_pas_dessous() {
        for l in tous() {
            let seuil = match (l.finition, l.format) {
                (Rigide, "carre-21" | "carre-29" | "portrait-a5" | "paysage-a5") => 54,
                (Rigide, "portrait-a4" | "paysage-a4") => 36,
                (Rigide, "portrait-lettre" | "paysage-lettre") => 24,
                (RigideLuxe, _) => 42,
                (Souple, _) => 98,
                (SoupleLuxe, _) => 102,
                autre => panic!("{autre:?}"),
            };
            let d = l.profil.dos_mesure.unwrap();
            let nom = format!("{} {:?}", l.format, l.finition);
            assert!(d.porte_titre(seuil), "{nom}");
            assert!(!d.porte_titre(seuil - 2), "{nom}");
        }
    }

    /// L'API de Peecho accepte un nombre impair de pages, son guide non : on
    /// suit le guide, pour chaque livre et jusqu'à ses deux bornes.
    #[test]
    fn chaque_livre_prend_ses_bornes_et_refuse_l_impair() {
        for l in tous() {
            let p = &l.profil;
            let nom = format!("{} {:?}", l.format, l.finition);
            assert!(
                p.pagination_ok(p.pages_min) && p.pagination_ok(p.pages_max),
                "{nom}"
            );
            for n in [
                p.pages_min - 2,
                p.pages_min + 1,
                p.pages_max - 1,
                p.pages_max + 2,
            ] {
                assert!(!p.pagination_ok(n), "{nom} {n}");
            }
        }
    }

    /// Entre deux relevés, la plus basse des deux épaisseurs ; hors d'eux, rien.
    #[test]
    fn entre_deux_releves_le_dos_est_le_plus_mince() {
        assert_eq!(mm("carre-21", Rigide, 54), Some(11.25));
        assert_eq!(mm("carre-21", Rigide, 53), Some(6.76));
        assert_eq!(mm("carre-21", Rigide, 152), Some(15.75));
        assert_eq!(mm("portrait-a4", Souple, 138), Some(10.7));
        assert_eq!(mm("carre-21", Rigide, 22), None);
        assert_eq!(mm("carre-21", Rigide, 302), None);
    }

    /// Sans reliure choisie, le profil Peecho répond par le rigide de la taille.
    #[test]
    fn sans_reliure_le_dos_est_celui_du_rigide_de_la_taille() {
        let porte = |profil: &str, format: &str, pages| {
            let trim = crate::format::parse(format).unwrap();
            dos_mesure(PrinterProfile::par_id(profil).unwrap(), trim).map(|d| d.porte_titre(pages))
        };
        assert_eq!(porte("peecho", "carre-21", 36), Some(false));
        assert_eq!(porte("peecho", "portrait-a4", 36), Some(true));
        assert_eq!(porte("peecho", "carre-30", 36), None);
        assert_eq!(porte("lulu", "carre-21", 36), None);
    }

    /// « Ajoutez des planches » n'est vrai que si un livre plus épais, dans
    /// les bornes, finit par porter son titre.
    #[test]
    fn toute_finition_porte_un_titre_avant_sa_derniere_page() {
        for l in tous() {
            let d = l.profil.dos_mesure.unwrap();
            assert!(
                d.porte_titre(l.profil.pages_max),
                "{} {:?}",
                l.format,
                l.finition
            );
        }
    }

    #[test]
    fn un_titre_tient_ou_se_refuse_selon_la_hauteur() {
        let titre = "Un grand voyage en Mongolie, de Khovd à Oulan-Bator";
        let titre: String = titre.chars().take(49).collect();
        assert_eq!(titre.chars().count(), 49);
        assert_eq!(verifier_titre(&titre, 210.0), Ok(()));
        assert_eq!(verifier_titre(&titre, 148.0), Err(TitreRefuse::Longueur));
        assert_eq!(verifier_titre("", 148.0), Ok(()));
        assert_eq!(verifier_titre(&"i".repeat(60), 210.0), Ok(()));
        assert_eq!(
            verifier_titre(&"i".repeat(61), 210.0),
            Err(TitreRefuse::Caracteres)
        );
        // Cinquante capitales larges sont sous les 60, pas sous les 190 mm.
        assert_eq!(
            verifier_titre(&"M".repeat(50), 210.0),
            Err(TitreRefuse::Longueur)
        );
    }

    #[test]
    fn la_chasse_connait_les_capitales_les_accents_et_doute_du_reste() {
        assert!(largeur_arial_mm("JAPON") > largeur_arial_mm("japon"));
        assert_eq!(largeur_arial_mm("éàçÉ"), largeur_arial_mm("eacE"));
        assert!(largeur_arial_mm("î") > largeur_arial_mm("i"));
        // Hors de la table : jamais plus étroit qu'un cadratin.
        for c in ["日", "Ж", "🌍", "\u{301}"] {
            assert!(largeur_arial_mm(c) >= CORPS_PT * 25.4 / 72.0, "{c}");
        }
    }

    #[test]
    fn seule_la_page_de_paiement_de_peecho_s_ouvre() {
        let (p, j) = (
            "0a1b2c3d-0000-4000-8000-0123456789ab",
            "ffffffff-1111-4222-8333-abcdefabcdef",
        );
        let bonne = format!("https://www.peecho.com/checkout/print/fr/{p}?token={j}");
        let essai = bonne.replace("www.", "test.www.");
        assert_eq!(
            adresse_de_paiement(&bonne, false).as_deref(),
            Some(bonne.as_str())
        );
        assert_eq!(
            adresse_de_paiement(&essai, true).as_deref(),
            Some(essai.as_str())
        );
        assert_eq!(adresse_de_paiement(&essai, false), None);
        for fausse in [
            bonne.replace("https", "http"),
            bonne.replace("www.peecho.com", "www.peecho.com.exemple.fr"),
            bonne.replace("www.peecho.com", "a@www.peecho.com"),
            bonne.replace("www.peecho.com", "www.peecho.com:444"),
            bonne.replace("www.peecho.com", "WWW.peecho.com"),
            bonne.replace("/fr/", "/xx/"),
            bonne.replace("/fr/", "/../"),
            bonne.replace("0a1b", "0A1B"),
            bonne.replace("?token=", "?jeton="),
            format!("{bonne}&next=https://exemple.fr"),
            format!("{bonne}#ici"),
            format!("{bonne}\n"),
            format!(" {bonne}"),
            format!("https://www.peecho.com/checkout/print/fr/{p}"),
            String::new(),
        ] {
            assert_eq!(adresse_de_paiement(&fausse, true), None, "{fausse}");
        }
    }
}
