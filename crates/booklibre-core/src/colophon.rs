//! The colophon page. The software was called Colophon and did not print one.
//!
//! A colophon says what a book is made of, and this one can say things only
//! the machine knows: how many photographs were looked at before these were
//! kept, what stretch of time they cover, which towns they were taken in,
//! which cameras took them. Nobody would type that page, and every book
//! deserves it.
//!
//! Two rules the page shares with the report channel, and for the same
//! reason: **never a full path, never a coordinate, never a caption**. The
//! town names come from the gazetteer resolving the GPS the cameras wrote
//! ([`crate::places`]), not from what the user typed in a chapter line, and
//! no file name ever reaches the page either.
//!
//! The facts are computed once, at composition, and stored in `album.json`:
//! recomputing them would mean reopening every original, and none of them
//! changes when the album is edited.
//!
//! The paper is not named: no supplier has confirmed the grammage of the book
//! being ordered, and a page that will be printed does not guess.

use crate::langue::Langue;
use crate::model::Size;
use serde::{Deserialize, Serialize};

/// The template name of the colophon spread. It carries no photo, like
/// `vide` and `texte`, so every geometry already returns nothing for it.
pub const TEMPLATE: &str = "colophon";

/// Quieter than a text page (11 pt): this is the page nobody has to read.
pub const SIZE_PT: f64 = 8.5;
pub const LEADING_MM: f64 = 4.6;
/// Ce qu'un bloc de texte garde de blanc jusqu'aux trois bords de coupe : en
/// haut, en bas et à droite. À gauche c'est le pli
/// ([`crate::pdf::MARGE_PLI_MM`]).
pub const MARGE_COUPE_MM: f64 = 10.0;

/// Où se pose le bloc d'une page de texte ou du colophon : sa première ligne de
/// base, et l'échelle de son corps.
///
/// Il monte de ce qu'il faut pour garder [`MARGE_COUPE_MM`] sous lui, et ne
/// rapetisse que si une ligne est trop large dans la face du livre ou la page
/// trop courte. `dernier_mm` est la descente de sa dernière ligne, `large_mm`
/// sa ligne la plus large, toutes deux au corps nominal. Un bloc qui tenait
/// reste à son ancre, à l'échelle 1.
pub fn pose(
    g: &crate::pdf::SpreadGeometry,
    colophon: bool,
    dernier_mm: f64,
    large_mm: f64,
) -> (crate::pdf::Point, f64) {
    let (mut at, corps_pt) = if colophon {
        (crate::pdf::colophon_anchor(g), SIZE_PT)
    } else {
        (crate::pdf::text_anchor(g), crate::pdf::TEXT_SIZE_PT)
    };
    let marge = g.bleed + MARGE_COUPE_MM;
    let corps = corps_pt * 25.4 / 72.0;
    let echelle = ((g.media_w - marge - at.x) / large_mm)
        .min((g.media_h - 2.0 * marge) / (dernier_mm + corps * 1.35))
        .min(1.0);
    at.y = at.y.max(marge + (dernier_mm + corps * 0.3) * echelle);
    (at, echelle)
}

/// At most this many towns and cameras. A list of fifteen villages is a
/// database dump, not a colophon; the first ones are the ones that matter.
const MAX_LIEUX: usize = 6;
const MAX_APPAREILS: usize = 3;

/// What the composition knew about the album, kept for the page. Everything
/// here is a count, a date, a town or a camera model: nothing that could
/// identify a file on a disk.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Faits {
    /// Photographs the album shows, over the photographs the folder held.
    pub photos_retenues: usize,
    pub photos_scannees: usize,
    /// Span of the trusted capture dates. Absent when no photo carried one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub debut: Option<chrono::NaiveDate>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fin: Option<chrono::NaiveDate>,
    /// Towns the gazetteer agreed on, in reading order, deduplicated.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lieux: Vec<String>,
    /// Camera models from EXIF, most used first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub appareils: Vec<String>,
    pub compose_le: chrono::NaiveDate,
    /// L'album porte une carte (P-s5) : la page crédite alors son fond,
    /// Natural Earth. Une courtoisie, pas une obligation (domaine public), et
    /// absente d'un album sans carte : sa page reste celle d'avant, à l'octet.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub carte: bool,
    /// Une carte de l'album écrit des noms de lieux (C-s5) : ils viennent de
    /// GeoNames, sous CC BY 4.0, et la page le crédite. Absent sinon.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub noms_de_lieux: bool,
    /// Les organismes du relief d'un fond détaillé (K2), par code
    /// ([`crate::carte::releve::credits`]) : la page crédite alors
    /// OpenStreetMap et chacun d'eux, une obligation. Vide sinon.
    #[serde(default, skip_serializing_if = "std::collections::BTreeSet::is_empty")]
    pub relief: std::collections::BTreeSet<String>,
}

/// Gather the facts from a finished composition. Called once, at build time,
/// where the photos are already open and the chapters already resolved.
pub fn faits(
    chapitres: &[crate::pipeline::Chapter],
    photos_retenues: usize,
    photos_scannees: usize,
    aujourdhui: chrono::NaiveDate,
) -> Faits {
    let mut debut: Option<chrono::NaiveDate> = None;
    let mut fin: Option<chrono::NaiveDate> = None;
    let mut lieux: Vec<String> = Vec::new();
    // Counted, not just collected: a phone that took four hundred photos and
    // a borrowed camera that took two are not equally worth naming.
    let mut appareils: Vec<(String, usize)> = Vec::new();

    for c in chapitres {
        if let Some(ville) = crate::build::chapter_place(c) {
            if !lieux.iter().any(|l| l == ville) {
                lieux.push(ville.to_string());
            }
        }
        for p in &c.photos {
            if p.meta.taken_reliable {
                let d = p.meta.taken.date();
                debut = Some(debut.map_or(d, |x: chrono::NaiveDate| x.min(d)));
                fin = Some(fin.map_or(d, |x: chrono::NaiveDate| x.max(d)));
            }
            let Some(modele) = p.meta.model.as_ref().map(|m| m.trim()) else {
                continue;
            };
            if modele.is_empty() {
                continue;
            }
            match appareils.iter_mut().find(|(m, _)| m == modele) {
                Some((_, n)) => *n += 1,
                None => appareils.push((modele.to_string(), 1)),
            }
        }
    }
    appareils.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    lieux.truncate(MAX_LIEUX);

    Faits {
        photos_retenues,
        photos_scannees,
        debut,
        fin,
        lieux,
        appareils: appareils
            .into_iter()
            .take(MAX_APPAREILS)
            .map(|(m, _)| m)
            .collect(),
        compose_le: aujourdhui,
        carte: false,
        noms_de_lieux: false,
        relief: Default::default(),
    }
}

/// The span the album covers, as a sentence fragment: « le 21 octobre 2013 »
/// for a single day, « du 21 au 29 octobre 2013 » when one month holds both
/// ends, « du 29 décembre 2013 au 2 janvier 2014 » when it does not; the
/// same three shapes in English (`Langue::periode`).
///
/// `None` when no photo carried a trusted capture date, and every page that
/// asks then says nothing about time rather than printing a copy date as a
/// shooting date. Shared with [`crate::garde`] so the two pages of a book
/// cannot come to two different readings of the same trip.
pub fn periode(
    debut: Option<chrono::NaiveDate>,
    fin: Option<chrono::NaiveDate>,
    langue: Langue,
) -> Option<String> {
    langue.periode(debut, fin)
}

/// The page as it prints, line by line. Blank lines separate the three
/// blocks: what was kept, where and with what, and what the object is.
pub fn texte(f: &Faits, trim: Size, version: &str, langue: Langue) -> String {
    let mut l: Vec<String> = Vec::new();
    l.push("Colophon".into());
    l.push(String::new());

    let retenues = match (langue, f.photos_retenues) {
        (Langue::Fr, 1) => "1 photographie retenue".to_string(),
        (Langue::Fr, n) => format!("{n} photographies retenues"),
        (Langue::En, 1) => "1 photograph kept".to_string(),
        (Langue::En, n) => format!("{n} photographs kept"),
    };
    let sur = match langue {
        Langue::Fr => "sur",
        Langue::En => "out of",
    };
    l.push(match periode(f.debut, f.fin, langue) {
        Some(p) => {
            let prises = match langue {
                Langue::Fr => "prises",
                Langue::En => "taken",
            };
            format!("{retenues} {sur} {}, {prises} {p}.", f.photos_scannees)
        }
        // No photo carried a trusted capture date: the page says the counts
        // and stops, rather than printing a copy date as a shooting date.
        None => format!("{retenues} {sur} {}.", f.photos_scannees),
    });

    if !f.lieux.is_empty() {
        l.push(langue.liste(&f.lieux) + ".");
    }
    if !f.appareils.is_empty() {
        l.push(langue.liste(&f.appareils) + ".");
    }

    l.push(String::new());
    let le = langue.date(f.compose_le, true);
    l.push(match langue {
        Langue::Fr => format!("Composé le {le} avec Booklibre {version}."),
        Langue::En => format!("Composed on {le} with Booklibre {version}."),
    });
    l.push(format!("{} × {} mm.", arrondi(trim.w), arrondi(trim.h)));
    if f.carte {
        l.push(match langue {
            Langue::Fr => "Cartes réalisées avec Natural Earth.".into(),
            Langue::En => "Maps made with Natural Earth.".into(),
        });
    }
    if f.noms_de_lieux {
        l.push(match langue {
            Langue::Fr => "Noms de lieux : GeoNames, sous licence CC BY 4.0.".into(),
            Langue::En => "Place names: GeoNames, licensed under CC BY 4.0.".into(),
        });
    }
    l.extend(mentions(f));
    plier(&l, trim)
}

/// Ce que les licences d'un fond détaillé demandent (K2), mot pour mot et donc
/// en anglais dans les deux langues. Rien sans fond détaillé.
fn mentions(f: &Faits) -> Vec<String> {
    if f.relief.is_empty() {
        return Vec::new();
    }
    std::iter::once(crate::carte::CREDIT.join(" · "))
        .chain(
            crate::carte::releve::credits(&f.relief)
                .into_iter()
                .map(String::from),
        )
        .map(|c| format!("{c}."))
        .collect()
}

/// La page de colophon déjà posée, avec les mentions qui lui manquent ajoutées
/// à la fin (K3) : l'index de sa planche et son texte neuf. `None` quand
/// l'album n'a pas la page, ou qu'elle dit déjà tout. **Rien n'est réécrit** :
/// un texte retouché à la main garde chacun de ses mots.
pub fn completer(album: &crate::model::Album, dir: &std::path::Path) -> Option<(usize, String)> {
    let f = faits_a_jour(album, dir)?;
    let i = album.spreads.iter().position(|s| s.template == TEMPLATE)?;
    let texte = album.spreads[i].text.as_deref().unwrap_or("");
    // Sans les coupes de lignes : la page a pu replier une mention.
    let serre = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
    let deja = serre(texte);
    let manquent: Vec<String> = mentions(&f)
        .into_iter()
        .filter(|m| !deja.contains(serre(m).trim_end_matches('.')))
        .collect();
    if manquent.is_empty() {
        return None;
    }
    let suite = plier(&manquent, album.trim_mm);
    let texte = texte.trim_end();
    Some((
        i,
        if texte.is_empty() {
            suite
        } else {
            format!("{texte}\n{suite}")
        },
    ))
}

/// Les lignes d'une page, repliées à sa largeur.
fn plier(l: &[String], trim: Size) -> String {
    let g = crate::pdf::geometry(&crate::model::Album::new(
        "",
        std::path::Path::new(""),
        trim,
    ));
    let place = crate::garde::place(&g);
    l.iter()
        .flat_map(|ligne| replier(ligne, place))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Une ligne trop longue pour la page se replie entre deux mots. Seuls les A5
/// en ont besoin ; ailleurs la plus longue tient, et ressort telle quelle.
fn replier(ligne: &str, place_mm: f64) -> Vec<String> {
    let mut out = vec![String::new()];
    for mot in ligne.split(' ') {
        let courante = out.last_mut().unwrap();
        let suite = if courante.is_empty() {
            mot.to_string()
        } else {
            format!("{courante} {mot}")
        };
        if courante.is_empty() || crate::font::text_width_mm(&suite, SIZE_PT) <= place_mm {
            *courante = suite;
        } else {
            out.push(mot.to_string());
        }
    }
    out
}

/// « a, b et c ». The last separator is a word, the way a sentence joins
/// things, not a comma the way a database does.
#[cfg(test)]
fn liste(v: &[String]) -> String {
    Langue::Fr.liste(v)
}

/// Millimetres print whole when they are whole: « 210 × 210 mm », not
/// « 210.0 × 210.0 mm ».
fn arrondi(v: f64) -> String {
    if (v - v.round()).abs() < 0.05 {
        format!("{}", v.round() as i64)
    } else {
        format!("{v:.1}")
    }
}

/// Les faits de l'album, le relief de ses cartes relu dans son dossier : un
/// fond détaillé a pu se télécharger après la composition.
pub fn faits_a_jour(album: &crate::model::Album, dir: &std::path::Path) -> Option<Faits> {
    let mut f = album.colophon.clone()?;
    f.relief = Default::default();
    let detaillee = album.spreads.iter().flat_map(|s| &s.objets).any(|o| {
        matches!(&o.contenu, crate::model::Contenu::Carte { reglages, .. }
            if reglages.fond == crate::carte::FondDeCarte::Detaille)
    });
    if detaillee {
        f.relief = crate::carte::releve::organismes(dir);
    }
    Some(f)
}

/// The spread the album carries, text already rendered. A spread rather than
/// a late-bound flag on purpose: the page then counts in the pagination the
/// suppliers sanction, shows up in the editor, and travels through the
/// preflight, all without a single special case.
pub fn spread(f: &Faits, trim: Size, version: &str, langue: Langue) -> crate::model::Spread {
    crate::model::Spread {
        template: TEMPLATE.into(),
        slots: Vec::new(),
        caption: None,
        text: Some(texte(f, trim, version, langue)),
        edited: false,
        locked: false,
        fond_gauche: None,
        fond_droite: None,
        objets: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn faits_test() -> Faits {
        Faits {
            photos_retenues: 152,
            photos_scannees: 575,
            debut: chrono::NaiveDate::from_ymd_opt(2013, 10, 21),
            fin: chrono::NaiveDate::from_ymd_opt(2013, 10, 29),
            lieux: vec!["Porto-Vecchio".into(), "Bonifacio".into()],
            appareils: vec!["Canon EOS 550D".into()],
            compose_le: chrono::NaiveDate::from_ymd_opt(2026, 8, 17).unwrap(),
            carte: false,
            noms_de_lieux: false,
            relief: Default::default(),
        }
    }

    fn trim() -> Size {
        Size { w: 210.0, h: 210.0 }
    }

    #[test]
    fn the_page_says_what_only_the_machine_knows() {
        let t = texte(&faits_test(), trim(), "0.9.0", Langue::Fr);
        assert!(t.contains("152 photographies retenues sur 575"));
        assert!(t.contains("prises du 21 au 29 octobre 2013."), "{t}");
        assert!(t.contains("Porto-Vecchio et Bonifacio."));
        assert!(t.contains("Canon EOS 550D."));
        assert!(t.contains("Composé le 17 août 2026 avec Booklibre 0.9.0."));
        // Aucun imprimeur n'a donné le papier du livre commandé : la page
        // s'arrête au format.
        assert!(t.contains("\n210 × 210 mm."), "{t}");
        assert!(!t.contains("g/m") && !t.contains("papier"), "{t}");
    }

    /// Same forbidden list as the report channel. A page that leaked a path
    /// would leak it to a printer, on paper, forever.
    /// La courtoisie de Natural Earth (P-s5) : dans les deux langues, et
    /// seulement quand l'album porte une carte — sans, la page est celle d'avant.
    #[test]
    fn la_page_credite_natural_earth_seulement_avec_une_carte() {
        let mut f = faits_test();
        let sans_fr = texte(&f, trim(), "0.9.0", Langue::Fr);
        let sans_en = texte(&f, trim(), "0.9.0", Langue::En);
        assert!(!sans_fr.contains("Natural Earth") && !sans_en.contains("Natural Earth"));
        f.carte = true;
        let fr = texte(&f, trim(), "0.9.0", Langue::Fr);
        let en = texte(&f, trim(), "0.9.0", Langue::En);
        assert!(fr.ends_with("Cartes réalisées avec Natural Earth."), "{fr}");
        assert!(en.ends_with("Maps made with Natural Earth."), "{en}");
        assert_eq!(
            fr.replace("\nCartes réalisées avec Natural Earth.", ""),
            sans_fr
        );
    }

    /// Le crédit de GeoNames (C-s5) : dans les deux langues, après celui de
    /// Natural Earth, et seulement quand une carte écrit des noms.
    #[test]
    fn la_page_credite_geonames_quand_une_carte_ecrit_des_noms() {
        let mut f = faits_test();
        f.carte = true;
        let sans = texte(&f, trim(), "0.9.0", Langue::Fr);
        assert!(!sans.contains("GeoNames"), "{sans}");
        f.noms_de_lieux = true;
        let fr = texte(&f, trim(), "0.9.0", Langue::Fr);
        let en = texte(&f, trim(), "0.9.0", Langue::En);
        assert!(
            fr.ends_with("Cartes réalisées avec Natural Earth.\nNoms de lieux : GeoNames, sous licence CC BY 4.0."),
            "{fr}"
        );
        assert!(
            en.ends_with("Place names: GeoNames, licensed under CC BY 4.0."),
            "{en}"
        );
    }

    #[test]
    fn the_page_never_carries_a_path_a_coordinate_or_a_caption() {
        let mut f = faits_test();
        f.lieux = vec!["Bonifacio".into()];
        let t = texte(&f, trim(), "0.9.0", Langue::Fr);
        assert!(!t.contains('\\'), "{t}");
        for ext in [".jpg", ".JPG", ".png", ".heic", ".HEIC"] {
            assert!(!t.contains(ext), "{ext} dans la page : {t}");
        }
        // A coordinate would print as a decimal degree pair; only the town
        // travels, and only from the gazetteer.
        assert!(!t.contains('\u{b0}'), "{t}");
        // A slash is a path that escaped.
        assert!(!t.contains('/'), "{t}");
    }

    /// No trusted capture date anywhere: the page counts and stops rather
    /// than printing a file copy date as a shooting date.
    #[test]
    fn without_a_trusted_date_the_page_says_nothing_about_time() {
        let mut f = faits_test();
        f.debut = None;
        f.fin = None;
        let t = texte(&f, trim(), "0.9.0", Langue::Fr);
        assert!(t.contains("152 photographies retenues sur 575."));
        assert!(!t.contains("prises"));
    }

    /// A single day, a single photo, a single camera: no plural, no range.
    #[test]
    fn one_of_everything_reads_as_one() {
        let f = Faits {
            photos_retenues: 1,
            photos_scannees: 1,
            debut: chrono::NaiveDate::from_ymd_opt(2013, 10, 21),
            fin: chrono::NaiveDate::from_ymd_opt(2013, 10, 21),
            lieux: vec!["Bonifacio".into()],
            appareils: vec!["iPhone 5".into()],
            compose_le: chrono::NaiveDate::from_ymd_opt(2026, 8, 17).unwrap(),
            carte: false,
            noms_de_lieux: false,
            relief: Default::default(),
        };
        let t = texte(&f, trim(), "0.9.0", Langue::Fr);
        assert!(t.contains("1 photographie retenue sur 1, prises le 21 octobre 2013."));
        assert!(t.contains("Bonifacio."));
    }

    /// A trip across a new year keeps the first year: « du 29 décembre 2013
    /// au 2 janvier 2014 », never « du 29 décembre au 2 janvier 2014 ».
    #[test]
    fn a_span_across_two_years_names_both() {
        let mut f = faits_test();
        f.debut = chrono::NaiveDate::from_ymd_opt(2013, 12, 29);
        f.fin = chrono::NaiveDate::from_ymd_opt(2014, 1, 2);
        let t = texte(&f, trim(), "0.9.0", Langue::Fr);
        assert!(t.contains("du 29 décembre 2013 au 2 janvier 2014"), "{t}");
    }

    /// The spread carries no photo and no caption: every geometry, every
    /// counter and every preflight already knows what to do with that.
    #[test]
    fn the_spread_holds_text_and_nothing_else() {
        let s = spread(&faits_test(), trim(), "0.9.0", Langue::Fr);
        assert_eq!(s.template, TEMPLATE);
        assert!(s.slots.is_empty());
        assert!(s.caption.is_none());
        assert!(!s.edited && !s.locked);
        assert!(s.text.as_deref().unwrap().starts_with("Colophon"));
    }

    /// The page prints as typed, like every text page: nothing is wrapped
    /// and nothing is cut. So it has to fit on the narrowest format, with
    /// the fullest content the generator can produce, or it would run off
    /// the paper on somebody's book. Measured with the face the PDF embeds.
    #[test]
    fn the_page_fits_the_recto_on_every_format() {
        let plein = Faits {
            photos_retenues: 1875,
            photos_scannees: 12480,
            debut: chrono::NaiveDate::from_ymd_opt(2013, 12, 29),
            fin: chrono::NaiveDate::from_ymd_opt(2014, 1, 2),
            lieux: vec![
                "Villefranche-sur-Saône".into(),
                "Saint-Rémy-de-Provence".into(),
                "Bagnères-de-Bigorre".into(),
                "Châteauneuf-du-Pape".into(),
                "Fontenay-sous-Bois".into(),
                "Boulogne-Billancourt".into(),
            ],
            appareils: vec![
                "Panasonic DMC-TZ10 / V-LUX 20".into(),
                "Canon EOS 5D Mark III".into(),
                "iPhone 15 Pro Max".into(),
            ],
            compose_le: chrono::NaiveDate::from_ymd_opt(2026, 12, 28).unwrap(),
            carte: false,
            noms_de_lieux: false,
            relief: Default::default(),
        };
        for (nom, w, h, _) in crate::format::FORMATS {
            for langue in [Langue::Fr, Langue::En] {
                let mut a = crate::model::Album::new(
                    "t",
                    std::path::Path::new("/p"),
                    Size { w: *w, h: *h },
                );
                a.spreads.push(spread(&plein, a.trim_mm, "0.9.0", langue));
                let g = crate::pdf::geometry(&a);
                let at = crate::pdf::colophon_anchor(&g);
                // From the first baseline to the trimmed edge of the recto page.
                let place = g.media_w - g.bleed - at.x;
                for ligne in texte(&plein, a.trim_mm, "0.9.0", langue).lines() {
                    let large = crate::font::text_width_mm(ligne, SIZE_PT);
                    assert!(
                        large <= place,
                        "{nom} : « {ligne} » fait {large:.1} mm pour {place:.1} mm de place"
                    );
                }
                // And the block has to stop above the bottom of the page.
                let lignes = texte(&plein, a.trim_mm, "0.9.0", langue).lines().count();
                // Seul l'A5 portrait replie une ligne, celle des villes.
                assert_eq!(lignes, if *nom == "portrait-a5" { 9 } else { 8 }, "{nom}");
                let bas = at.y - (lignes - 1) as f64 * LEADING_MM;
                assert!(bas > g.bleed, "{nom} : le bloc descend sous la coupe");
            }
        }
    }

    /// **Le bloc entier reste à 10 mm du bord de coupe**, dans tous les
    /// formats, au pire cas : toutes les lignes, les deux crédits de carte, les
    /// listes repliées, dans la face du livre et dans celles des thèmes. Un
    /// bloc qui tenait déjà ne bouge pas d'un point.
    #[test]
    fn le_colophon_reste_a_dix_millimetres_de_la_coupe() {
        let mut plein = faits_test();
        plein.photos_retenues = 1875;
        plein.photos_scannees = 12480;
        plein.debut = chrono::NaiveDate::from_ymd_opt(2013, 12, 29);
        plein.fin = chrono::NaiveDate::from_ymd_opt(2014, 1, 2);
        plein.compose_le = chrono::NaiveDate::from_ymd_opt(2026, 12, 28).unwrap();
        plein.lieux = [
            "Villefranche-sur-Saône",
            "Saint-Rémy-de-Provence",
            "Bagnères-de-Bigorre",
            "Châteauneuf-du-Pape",
            "Fontenay-sous-Bois",
            "Boulogne-Billancourt",
        ]
        .map(String::from)
        .to_vec();
        plein.appareils = [
            "Panasonic DMC-TZ10 / V-LUX 20",
            "Canon EOS 5D Mark III",
            "iPhone 15 Pro Max",
        ]
        .map(String::from)
        .to_vec();
        plein.carte = true;
        plein.noms_de_lieux = true;

        let faces = crate::theme::faces_des_tests();
        let mut fautes = Vec::new();
        let mut tenaient = 0;
        for (nom, w, h, _) in crate::format::FORMATS {
            for langue in [Langue::Fr, Langue::En] {
                for f in [&plein, &faits_test()] {
                    let mut a = crate::model::Album::new(
                        "t",
                        std::path::Path::new("/p"),
                        Size { w: *w, h: *h },
                    );
                    a.spreads.push(spread(f, a.trim_mm, "0.9.0", langue));
                    let g = crate::pdf::geometry(&a);
                    for (face, police) in &faces {
                        let mesure = |s: &str, pt: f64| police.largeur_mm(s, pt);
                        let scene =
                            crate::scene::Scene::of_avec(&a.spreads[0], &g, &mesure, &|_| None);
                        let o = &scene.objects[0];
                        let marge = crate::scene::distance_to_trim(&o.rect, o.angle, &g);
                        if marge < 10.0 - 1e-9 {
                            fautes.push(format!("{nom} {langue:?} {face} : {marge:.1} mm"));
                        }
                        let crate::scene::Role::Text { at, lines } = &o.role else {
                            panic!("un bloc de texte");
                        };
                        let pli = at.x - g.media_w / 2.0;
                        if pli < 10.0 - 1e-9 {
                            fautes.push(format!("{nom} {langue:?} {face} : {pli:.1} mm du pli"));
                        }
                        // Le bloc tel qu'il s'est toujours posé : s'il tenait, il
                        // n'a pas bougé.
                        let texte = a.spreads[0].text.as_deref().unwrap();
                        let base = crate::pdf::colophon_anchor(&g);
                        let bas = base.y
                            - (texte.lines().count() - 1) as f64 * LEADING_MM
                            - SIZE_PT * 25.4 / 72.0 * 0.3;
                        let large = texte
                            .lines()
                            .map(|l| mesure(l, SIZE_PT))
                            .fold(0.0, f64::max);
                        let droite = g.media_w - base.x - large;
                        if bas.min(droite) - g.bleed >= 10.0 {
                            tenaient += 1;
                            assert_eq!((at.x, at.y), (base.x, base.y), "{nom} {face}");
                            assert!(lines.iter().all(|l| l.size_pt == SIZE_PT), "{nom} {face}");
                        }
                    }
                }
            }
        }
        assert!(fautes.is_empty(), "{}", fautes.join("\n"));
        assert!(tenaient > 0);
    }

    #[test]
    fn a_list_joins_with_a_word() {
        assert_eq!(liste(&["a".into()]), "a");
        assert_eq!(liste(&["a".into(), "b".into()]), "a et b");
        assert_eq!(liste(&["a".into(), "b".into(), "c".into()]), "a, b et c");
    }

    /// Composé en anglais, le colophon s'écrit en anglais, phrase par phrase,
    /// et rien du français ne traîne : ni « papier », ni « Composé », ni « et ».
    #[test]
    fn la_page_parle_la_langue_de_la_composition() {
        let t = texte(&faits_test(), trim(), "1.0.0", Langue::En);
        assert!(t.starts_with("Colophon\n\n"), "{t}");
        assert!(
            t.contains("152 photographs kept out of 575, taken from 21 to 29 October 2013."),
            "{t}"
        );
        assert!(t.contains("Porto-Vecchio and Bonifacio."), "{t}");
        assert!(
            t.contains("Composed on 17 August 2026 with Booklibre 1.0.0."),
            "{t}"
        );
        // « Colophon » n'y est plus que le titre de la page, son nom de métier.
        assert_eq!(t.matches("Colophon").count(), 1, "{t}");
        assert!(t.contains("\n210 × 210 mm."), "{t}");
        assert!(!t.contains("g/m") && !t.contains("paper"), "{t}");
        for mot in [
            "papier",
            "Composé",
            " et ",
            "photographies",
            "prises",
            "octobre",
        ] {
            assert!(!t.contains(mot), "« {mot} » dans la page anglaise : {t}");
        }
        let mut un = faits_test();
        un.photos_retenues = 1;
        un.debut = None;
        un.fin = None;
        let t = texte(&un, trim(), "1.0.0", Langue::En);
        assert!(t.contains("1 photograph kept out of 575."), "{t}");
    }
}
