//! Légendes de photo, titres de chapitre, texte libre d'une planche, et la
//! date écrite au bout des légendes.

use super::{avec_planche, case, planche, touche, trim_js, ErreurEdition};
use crate::model::{Album, Contenu, Slot};
use std::collections::BTreeMap;

/// Ce qui sépare une légende de sa date : la date s'écrit sur la même ligne,
/// la bande de légende n'en a qu'une.
const POINT_MEDIAN: &str = " · ";

/// Pose, ou retire, la légende d'une photo.
pub fn set_slot_caption(
    album: &Album,
    at: usize,
    slot: usize,
    caption: &str,
) -> Result<Album, ErreurEdition> {
    let (spread, s) = case(album, at, slot)?;
    let rogne = trim_js(caption);
    if s.caption.as_deref().unwrap_or("") == rogne {
        return Ok(album.clone());
    }
    let mut suite = spread.clone();
    suite.slots[slot].caption = (!rogne.is_empty()).then(|| rogne.to_string());
    Ok(avec_planche(album, at, Some(touche(suite))))
}

/// La légende porte-t-elle déjà cette date, seule ou en suffixe ?
pub fn est_datee(caption: Option<&str>, date: &str) -> bool {
    let c = caption.unwrap_or("");
    c == date
        || c.strip_suffix(date)
            .is_some_and(|d| d.ends_with(POINT_MEDIAN))
}

/// La légende datée : la date seule si elle était vide, `· date` ajouté
/// sinon, inchangée si elle la porte déjà.
pub fn legende_datee(caption: Option<&str>, date: &str) -> String {
    let c = caption.unwrap_or("");
    if est_datee(Some(c), date) {
        return c.to_string();
    }
    if c.is_empty() {
        date.to_string()
    } else {
        format!("{c}{POINT_MEDIAN}{date}")
    }
}

/// La légende sans sa date : exactement le suffixe que [`legende_datee`] a
/// écrit, ou rien quand elle ne valait que la date.
pub fn legende_dedatee(caption: Option<&str>, date: &str) -> String {
    let c = caption.unwrap_or("");
    if c == date {
        return String::new();
    }
    let suffixe = format!("{POINT_MEDIAN}{date}");
    c.strip_suffix(&suffixe).unwrap_or(c).to_string()
}

/// Réécrit les légendes des planches visées (toutes par défaut) en un seul
/// album, donc un seul pas d'annulation. Une planche n'est marquée que si une
/// de ses légendes a changé, comme [`set_slot_caption`]. Une planche visée qui
/// n'existe pas est ignorée sans bruit.
fn reecrire_legendes(
    album: &Album,
    planches: Option<&[usize]>,
    mut reecrire: impl FnMut(&Slot) -> String,
) -> Album {
    let mut suite = album.clone();
    for (i, spread) in suite.spreads.iter_mut().enumerate() {
        if planches.is_some_and(|p| !p.contains(&i)) {
            continue;
        }
        let mut touche_une = false;
        for s in spread.slots.iter_mut() {
            let suivante = reecrire(s);
            if suivante == s.caption.as_deref().unwrap_or("") {
                continue;
            }
            touche_une = true;
            s.caption = (!suivante.is_empty()).then_some(suivante);
        }
        if touche_une {
            spread.edited = true;
        }
    }
    suite
}

/// Le résultat de [`dater_legendes`] : l'album et les deux nombres de la
/// ligne de statut.
#[derive(Debug, Clone)]
pub struct Datage {
    pub album: Album,
    /// Les légendes qui portent leur date après coup.
    pub datees: usize,
    /// Les photos visées qui n'ont pas de date fiable.
    pub sans_date: usize,
}

/// Le résultat de [`dedater_legendes`].
#[derive(Debug, Clone)]
pub struct Dedatage {
    pub album: Album,
    /// Les légendes qui ont perdu leur date.
    pub retirees: usize,
}

fn date_de<'a>(table: &'a BTreeMap<String, String>, src: &str) -> Option<&'a str> {
    table.get(src).map(String::as_str).filter(|d| !d.is_empty())
}

/// La légende sans la date qu'une autre langue de l'interface y a écrite, ou
/// telle quelle. `autres` : les dates fiables, par src, dans les autres
/// langues ; les mots du livre suivent la langue du moment où ils sont écrits,
/// et l'interface a pu changer depuis.
fn sans_autre_date(
    caption: Option<&str>,
    src: &str,
    autres: &[BTreeMap<String, String>],
) -> String {
    for table in autres {
        if let Some(date) = date_de(table, src) {
            if est_datee(caption, date) {
                return legende_dedatee(caption, date);
            }
        }
    }
    caption.unwrap_or("").to_string()
}

/// Date les légendes des planches visées, toutes par défaut, avec les dates
/// fiables du moteur (`dates_fiables`, par src).
pub fn dater_legendes(
    album: &Album,
    dates: &BTreeMap<String, String>,
    planches: Option<&[usize]>,
    autres: &[BTreeMap<String, String>],
) -> Result<Datage, ErreurEdition> {
    let mut datees = 0;
    let mut sans_date = 0;
    let suivant = reecrire_legendes(album, planches, |s| {
        let Some(date) = date_de(dates, &s.src) else {
            sans_date += 1;
            return s.caption.clone().unwrap_or_default();
        };
        datees += 1;
        // Datée dans l'autre langue de l'interface : la date se remplace.
        legende_datee(
            Some(&sans_autre_date(s.caption.as_deref(), &s.src, autres)),
            date,
        )
    });
    Ok(Datage {
        album: suivant,
        datees,
        sans_date,
    })
}

/// Retire des légendes visées la date que [`dater_legendes`] a écrite, et rien
/// d'autre, dans la langue du moment ou dans une de celles d'`autres`.
pub fn dedater_legendes(
    album: &Album,
    dates: &BTreeMap<String, String>,
    planches: Option<&[usize]>,
    autres: &[BTreeMap<String, String>],
) -> Result<Dedatage, ErreurEdition> {
    let mut retirees = 0;
    let suivant = reecrire_legendes(album, planches, |s| {
        for table in std::iter::once(dates).chain(autres) {
            let Some(date) = date_de(table, &s.src) else {
                continue;
            };
            if !est_datee(s.caption.as_deref(), date) {
                continue;
            }
            retirees += 1;
            return legende_dedatee(s.caption.as_deref(), date);
        }
        s.caption.clone().unwrap_or_default()
    });
    Ok(Dedatage {
        album: suivant,
        retirees,
    })
}

/// Renomme (ou efface) la légende de chapitre d'une planche.
pub fn set_spread_caption(album: &Album, at: usize, caption: &str) -> Result<Album, ErreurEdition> {
    let spread = planche(album, at)?;
    let rogne = trim_js(caption);
    if spread.caption.as_deref().unwrap_or("") == rogne {
        return Ok(album.clone());
    }
    let mut suite = spread.clone();
    suite.caption = (!rogne.is_empty()).then(|| rogne.to_string());
    // Le bloc qui porte le titre en grand dit toujours le même nom.
    if let Some(Contenu::Texte { texte, .. }) =
        suite.bloc_titre().map(|k| &mut suite.objets[k].contenu)
    {
        *texte = rogne.to_string();
    }
    Ok(avec_planche(album, at, Some(touche(suite))))
}

/// Pose le texte libre d'une planche `texte`. Le texte n'est pas rogné : les
/// lignes s'impriment comme elles sont tapées.
pub fn set_spread_text(album: &Album, at: usize, text: &str) -> Result<Album, ErreurEdition> {
    let spread = planche(album, at)?;
    if spread.text.as_deref().unwrap_or("") == text {
        return Ok(album.clone());
    }
    let mut suite = spread.clone();
    suite.text = Some(text.to_string());
    Ok(avec_planche(album, at, Some(touche(suite))))
}
