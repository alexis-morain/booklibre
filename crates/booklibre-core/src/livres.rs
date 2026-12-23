//! Les livres que Peecho relie dans les formats de l'app, et les règles de sa
//! page de paiement : une seule table format + finition, la longueur d'un
//! titre de dos, et la seule adresse que l'app a le droit d'ouvrir.
//!
//! Relevés du 23/12/2026 au bac à sable, sur chaque livre. Le même PDF sert à
//! toutes les reliures d'un format : ce qui change est ce qu'on lui demande,
//! ses bornes et l'épaisseur de son dos.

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
    APlat,
}

use Finition::{APlat, Rigide, RigideLuxe, Souple, SoupleLuxe};

/// `(format, finition, pages_min, pages_max)`, en pages du PDF, couverture
/// comprise. Le carré en souple-luxe existe chez lui mais ne se livre pas en
/// Europe : il n'est pas ici.
const TABLE: &[(&str, Finition, usize, usize)] = &[
    ("carre-21", Rigide, 24, 300),
    ("carre-21", RigideLuxe, 20, 480),
    ("carre-21", Souple, 20, 300),
    ("carre-21", APlat, 18, 122),
    ("portrait-a4", Rigide, 24, 300),
    ("portrait-a4", RigideLuxe, 24, 480),
    ("portrait-a4", Souple, 20, 300),
    ("portrait-a4", SoupleLuxe, 20, 480),
    ("portrait-a4", APlat, 18, 122),
    ("paysage-a4", Rigide, 24, 300),
    ("paysage-a4", RigideLuxe, 24, 480),
    ("paysage-a4", Souple, 20, 300),
    ("paysage-a4", APlat, 18, 122),
];

/// L'épaisseur sous laquelle Peecho réduit le titre jusqu'à l'illisible.
const TITRE_MIN_MM: f64 = 8.0;

impl Finition {
    /// Le dos ne dépend que de la finition, à format égal ou non.
    fn dos(self) -> DosMesure {
        DosMesure {
            points: match self {
                Rigide | RigideLuxe => &[
                    (20, 7.0),
                    (24, 8.0),
                    (48, 10.0),
                    (100, 13.0),
                    (300, 28.0),
                    (480, 32.0),
                ],
                Souple | SoupleLuxe => &[
                    (20, 1.7),
                    (24, 2.0),
                    (48, 4.0),
                    (100, 8.3),
                    (300, 24.8),
                    (480, 39.6),
                ],
                APlat => &[(18, 9.0), (24, 11.0), (48, 15.0), (100, 29.0), (122, 35.0)],
            },
            titre_min_mm: TITRE_MIN_MM,
        }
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
            profil.dos_mesure = Some(finition.dos());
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

    /// Chaque livre a son dos sur toute l'étendue de ses bornes, jamais
    /// extrapolé, et son format est un de ceux de l'app.
    #[test]
    fn chaque_livre_connait_son_dos_sur_toutes_ses_bornes() {
        for l in tous() {
            assert!(crate::format::FORMATS.iter().any(|f| f.0 == l.format));
            for p in (l.profil.pages_min..=l.profil.pages_max).step_by(2) {
                assert!(
                    mm(l.format, l.finition, p).is_some(),
                    "{} {:?} {p}",
                    l.format,
                    l.finition
                );
            }
            assert!(l.profil.formats.contains(&l.format));
        }
        assert!(livre("carre-21", SoupleLuxe).is_none());
        assert!(livre("carre-30", Rigide).is_none());
    }

    #[test]
    fn le_titre_suit_la_finition_et_le_compte_de_pages() {
        let porte = |f, p| {
            livre("carre-21", f)
                .unwrap()
                .profil
                .dos_mesure
                .unwrap()
                .porte_titre(p)
        };
        assert!(porte(Rigide, 24));
        assert!(!porte(RigideLuxe, 20) && !porte(RigideLuxe, 22) && porte(RigideLuxe, 24));
        assert!(!porte(Souple, 96) && porte(Souple, 98));
        assert!(porte(APlat, 18));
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
