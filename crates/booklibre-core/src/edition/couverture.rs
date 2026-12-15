//! La couverture, les fonds, le titre, la garde et le colophon.

use super::{avec_planche, couleur_valide, planche, touche, trim_js, ErreurEdition};
use crate::model::{Album, Cover, Spread};

/// Le titre que le livre porte : celui de la couverture quand elle en a un à
/// elle, celui de l'album sinon. Port de `titreDuLivre`, aligné sur
/// `cover::titre_du_livre` : le titre de la couverture **tel quel**, seul un
/// titre blanc cède la place à celui de l'album (écart 7 de V2-s1, levé en V2-s3).
fn titre_du_livre(album: &Album) -> &str {
    match album.cover.as_ref() {
        Some(c) if !trim_js(&c.title).is_empty() => &c.title,
        _ => &album.title,
    }
}

/// Remet le titre du livre sur la première ligne de la garde. Appelée partout
/// où ce titre peut changer, un renommage ou une retouche de couverture : une
/// page laissée sur l'ancien nom serait découverte chez l'imprimeur. Seule
/// cette ligne bouge, les dates et les villes dessous sont ce que la
/// composition a mesuré.
fn avec_titre_du_livre(mut album: Album) -> Album {
    let titre = titre_du_livre(&album).to_string();
    for s in album
        .spreads
        .iter_mut()
        .filter(|s| s.template == crate::garde::TEMPLATE)
    {
        let texte = s.text.clone().unwrap_or_default();
        let mut lignes: Vec<&str> = texte.split('\n').collect();
        if lignes[0] == titre {
            continue;
        }
        lignes[0] = &titre;
        s.text = Some(lignes.join("\n"));
    }
    album
}

/// Remplace la couverture de l'album.
pub fn set_cover(album: &Album, cover: &Cover) -> Result<Album, ErreurEdition> {
    let mut suite = album.clone();
    suite.cover = Some(cover.clone());
    Ok(avec_titre_du_livre(suite))
}

fn en_minuscules(c: &str) -> String {
    c.to_ascii_lowercase()
}

/// La couleur du fond de la couverture et du dos (A4). `None` est le blanc
/// papier, c'est-à-dire l'absence : le champ quitte la couverture, et
/// `album.json` redevient celui d'avant. La même couleur ne change rien ; une
/// chaîne hors `#rrggbb` est refusée. Un album sans couverture en reçoit une,
/// au titre de l'album, comme l'éditeur de couverture la sème.
pub fn set_fond(album: &Album, fond: Option<&str>) -> Result<Album, ErreurEdition> {
    if let Some(f) = fond {
        if !couleur_valide(f) {
            return Err(ErreurEdition::CouleurInvalide(f.to_string()));
        }
    }
    let f = fond.map(en_minuscules);
    let mut cover = album.cover.clone().unwrap_or_else(|| Cover {
        title: album.title.clone(),
        ..Cover::default()
    });
    if cover.fond.as_deref().map(en_minuscules) == f {
        return Ok(album.clone());
    }
    cover.fond = f;
    let mut suite = album.clone();
    suite.cover = Some(cover);
    Ok(suite)
}

/// Quelle page d'une planche : l'une des deux, ou les deux d'un seul geste.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoteDuFond {
    Gauche,
    Droite,
    LesDeux,
}

/// Pose, ou retire, le fond d'une page (F-s1) : `Gauche`, `Droite`, ou
/// `LesDeux`, qui pose les deux champs d'un seul pas, aucune valeur « planche
/// entière » n'existant dans `album.json`. `None` est le blanc papier. La
/// couleur se range en minuscules. Un fond est un geste de la main : la
/// planche est marquée, et la recomposition ne la reconstruit pas.
pub fn set_fond_de_page(
    album: &Album,
    at: usize,
    cote: CoteDuFond,
    couleur: Option<&str>,
) -> Result<Album, ErreurEdition> {
    let spread = planche(album, at)?;
    if let Some(c) = couleur {
        if !couleur_valide(c) {
            return Err(ErreurEdition::CouleurInvalide(c.to_string()));
        }
    }
    let f = couleur.map(en_minuscules);
    let gauche = matches!(cote, CoteDuFond::Gauche | CoteDuFond::LesDeux);
    let droite = matches!(cote, CoteDuFond::Droite | CoteDuFond::LesDeux);
    let deja = |actuel: &Option<String>| actuel.as_deref().map(en_minuscules) == f;
    if (!gauche || deja(&spread.fond_gauche)) && (!droite || deja(&spread.fond_droite)) {
        return Ok(album.clone());
    }
    let mut suite = spread.clone();
    if gauche {
        suite.fond_gauche = f.clone();
    }
    if droite {
        suite.fond_droite = f;
    }
    Ok(avec_planche(album, at, Some(touche(suite))))
}

/// Pose, ou retire, le même fond sur les deux pages de chaque planche de
/// l'album (F-s2). La couverture n'en fait pas partie, elle a son propre fond
/// ([`set_fond`]). Les planches touchées sont marquées, comme par
/// [`set_fond_de_page`], dont c'est la boucle.
pub fn set_fond_de_toutes_les_pages(
    album: &Album,
    couleur: Option<&str>,
) -> Result<Album, ErreurEdition> {
    if let Some(c) = couleur {
        if !couleur_valide(c) {
            return Err(ErreurEdition::CouleurInvalide(c.to_string()));
        }
    }
    let mut suite = album.clone();
    for i in 0..album.spreads.len() {
        suite = set_fond_de_page(&suite, i, CoteDuFond::LesDeux, couleur)?;
    }
    Ok(suite)
}

/// Renomme l'album. La couverture suit quand elle n'a jamais eu de titre à
/// elle : une couverture sans titre imprime le nom de l'album, et laisser les
/// deux diverger au premier renommage serait la surprise, pas la commodité.
pub fn rename_album(album: &Album, title: &str) -> Result<Album, ErreurEdition> {
    let t = trim_js(title);
    if t.is_empty() {
        return Err(ErreurEdition::TitreVide);
    }
    if t == album.title {
        return Ok(album.clone());
    }
    let suivait = album
        .cover
        .as_ref()
        .is_none_or(|c| trim_js(&c.title) == album.title);
    let mut suite = album.clone();
    suite.title = t.to_string();
    if suivait {
        if let Some(c) = suite.cover.as_mut() {
            c.title = t.to_string();
        }
    }
    Ok(avec_titre_du_livre(suite))
}

/// Ajoute ou retire la page de colophon. Elle vit en fin de livre et nulle
/// part ailleurs : une page qui dit ce qu'est l'objet le dit en dernier.
/// `None` la retire.
pub fn set_colophon(album: &Album, spread: Option<Spread>) -> Result<Album, ErreurEdition> {
    let mut spreads: Vec<Spread> = album
        .spreads
        .iter()
        .filter(|s| s.template != crate::colophon::TEMPLATE)
        .cloned()
        .collect();
    if spreads.len() == album.spreads.len() && spread.is_none() {
        return Ok(album.clone());
    }
    spreads.extend(spread);
    let mut suite = album.clone();
    suite.spreads = spreads;
    Ok(suite)
}

/// L'album imprime sa page de colophon.
pub fn has_colophon(album: &Album) -> bool {
    album
        .spreads
        .iter()
        .any(|s| s.template == crate::colophon::TEMPLATE)
}

/// Ajoute ou retire le faux-titre. Il ouvre le livre et nulle part ailleurs :
/// une page qui dit ce qu'est le livre le dit en premier. `None` le retire.
pub fn set_garde(album: &Album, spread: Option<Spread>) -> Result<Album, ErreurEdition> {
    let sans: Vec<Spread> = album
        .spreads
        .iter()
        .filter(|s| s.template != crate::garde::TEMPLATE)
        .cloned()
        .collect();
    if sans.len() == album.spreads.len() && spread.is_none() {
        return Ok(album.clone());
    }
    let mut spreads: Vec<Spread> = spread.into_iter().collect();
    spreads.extend(sans);
    let mut suite = album.clone();
    suite.spreads = spreads;
    Ok(suite)
}

/// L'album imprime son faux-titre.
pub fn has_garde(album: &Album) -> bool {
    album
        .spreads
        .iter()
        .any(|s| s.template == crate::garde::TEMPLATE)
}
