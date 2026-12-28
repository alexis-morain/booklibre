//! Les gestes qui portent sur une planche entière : la déplacer, la copier,
//! en insérer une, la retirer, la figer, lui rendre sa version d'origine.

use super::objets::sans_titre;
use super::{avec_planche, planche, touche, ErreurEdition};
use crate::model::{Album, Spread};

/// Déplace une planche entière à une autre position. Marquée comme éditée,
/// même quand elle l'était déjà.
pub fn move_spread(album: &Album, from: usize, to: usize) -> Result<Album, ErreurEdition> {
    planche(album, from)?;
    planche(album, to)?;
    if from == to {
        return Ok(album.clone());
    }
    let mut suite = album.clone();
    let s = suite.spreads.remove(from);
    suite.spreads.insert(to, touche(s));
    Ok(suite)
}

/// Copie une planche, juste derrière elle. La copie n'est jamais figée, et reste
/// dans le même chapitre : ni son nom, ni le rôle de titre, seulement les mots.
pub fn duplicate_spread(album: &Album, at: usize) -> Result<Album, ErreurEdition> {
    let spread = planche(album, at)?;
    let mut copie = spread.clone();
    copie.locked = false;
    copie.caption = None;
    copie.objets = copie.objets.into_iter().map(sans_titre).collect();
    let mut suite = album.clone();
    suite.spreads.insert(at + 1, touche(copie));
    Ok(suite)
}

/// Ce qu'une planche insérée porte : une page blanche qui respire, ou un
/// texte libre.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GenreDePlanche {
    Vide,
    Texte,
}

/// Insère une planche sans photo (page blanche ou texte libre) **après** `at`.
///
/// `at` est celui du TypeScript, `splice(at + 1, 0, …)` : `-1` insère en tête
/// du livre, un indice au-delà de la fin ajoute à la fin, et un indice très
/// négatif compte depuis la fin comme `splice` le fait.
pub fn insert_spread(
    album: &Album,
    at: isize,
    genre: GenreDePlanche,
) -> Result<Album, ErreurEdition> {
    let (gabarit, texte) = match genre {
        GenreDePlanche::Vide => ("vide", None),
        GenreDePlanche::Texte => ("texte", Some(String::new())),
    };
    let spread = Spread {
        template: gabarit.to_string(),
        slots: Vec::new(),
        caption: None,
        text: texte,
        edited: true,
        locked: false,
        objets: Vec::new(),
        fond_gauche: None,
        fond_droite: None,
    };
    let n = album.spreads.len() as isize;
    let debut = at.saturating_add(1);
    let place = if debut < 0 {
        (n + debut).max(0)
    } else {
        debut.min(n)
    } as usize;
    let mut suite = album.clone();
    suite.spreads.insert(place, spread);
    Ok(suite)
}

/// Retire une planche entière. ⌘Z la rend, photos comprises.
pub fn remove_spread(album: &Album, at: usize) -> Result<Album, ErreurEdition> {
    planche(album, at)?;
    Ok(avec_planche(album, at, None))
}

/// Bascule le cadenas. Figer n'est pas une édition : le badge reste honnête.
pub fn toggle_lock(album: &Album, at: usize) -> Result<Album, ErreurEdition> {
    let mut spread = planche(album, at)?.clone();
    spread.locked = !spread.locked;
    Ok(avec_planche(album, at, Some(spread)))
}

/// Rend à une planche la version que le Composer proposait, badge et
/// cadenas compris. Le cadenas avait une entrée et pas de sortie : voici la
/// sortie. La planche d'origine vient d'`album.origin.json` : c'est le seul
/// fichier qui la garde encore, tout le reste a été édité.
pub fn restore_spread(album: &Album, at: usize, origine: &Spread) -> Result<Album, ErreurEdition> {
    planche(album, at)?;
    let mut s = origine.clone();
    s.edited = false;
    s.locked = false;
    Ok(avec_planche(album, at, Some(s)))
}
