//! Les gestes de gabarit, et la règle de gabarit que tous les autres gestes
//! partagent : où atterrit une planche qui perd ou gagne une photo.

use super::{avec_planche, planche, touche, ErreurEdition};
use crate::model::{Slot, Spread};

/// Le gabarit d'une planche qui garde `restantes` photos : celui de la règle
/// du moteur (`pdf::fallback_template`), le côté `_verso` gardé quand la
/// famille en a un. `None` quand il n'en reste aucune.
pub(super) fn template_pour(courant: &str, restantes: usize) -> Option<(String, usize)> {
    crate::pdf::fallback_template(courant, restantes)
}

/// Une planche ne peut absorber une photo de plus que si le compte n + 1 a un
/// gabarit exact ; sinon sa grille s'afficherait avec un trou. La même table
/// que le repli, lue vers le haut.
pub fn grow_template(courant: &str, count: usize) -> Option<(String, usize)> {
    let (famille, capacite) = crate::pdf::template_for_count(count + 1)?;
    if capacite != count + 1 {
        return None;
    }
    let verso = format!("{famille}_verso");
    let garder =
        courant.ends_with("_verso") && crate::gabarit::offerts().iter().any(|s| s.nom == verso);
    Some((if garder { verso } else { famille.to_string() }, capacite))
}

/// La planche agrandie d'une photo, posée au bout et son gabarit grandi au
/// compte exact, ou `None` quand aucun gabarit n'en tient une de plus. Le
/// seul endroit où une planche grandit : un déplacement, un sauvetage et un
/// ajout y passent tous, la règle ne peut donc pas dériver entre eux.
pub(super) fn grown_with(spread: &Spread, slot: Slot) -> Option<Spread> {
    let (gabarit, _) = grow_template(&spread.template, spread.slots.len())?;
    let mut suite = spread.clone();
    suite.template = gabarit;
    suite.slots.push(slot);
    suite.photos_pleines();
    Some(touche(suite))
}

/// Le nom est-il celui d'un gabarit du moteur ? Le TypeScript prend un nom
/// inconnu pour un gabarit d'une photo et y tronque la planche ; ici c'est
/// une erreur.
pub(super) fn connu(nom: &str) -> Result<(), ErreurEdition> {
    if crate::gabarit::spec(nom).is_some() {
        Ok(())
    } else {
        Err(ErreurEdition::GabaritInconnu(nom.to_string()))
    }
}

/// Donne à une planche un autre gabarit. Un plus petit laisse tomber les
/// photos de queue ; le sélecteur n'offre que les gabarits que le compte
/// actuel peut remplir, donc aucune grille n'a de trou.
/// Chaque photo reprend la taille de sa nouvelle case.
pub fn change_template(
    album: &crate::model::Album,
    at: usize,
    gabarit: &str,
) -> Result<crate::model::Album, ErreurEdition> {
    let spread = planche(album, at)?;
    if spread.template == gabarit {
        return Ok(album.clone());
    }
    connu(gabarit)?;
    let capacite = crate::pdf::template_capacity(gabarit);
    if capacite > spread.slots.len() {
        return Err(ErreurEdition::GabaritTropGrand {
            gabarit: gabarit.to_string(),
            capacite,
            photos: spread.slots.len(),
        });
    }
    let mut suite = spread.clone();
    suite.template = gabarit.to_string();
    suite.slots.truncate(capacite);
    suite.photos_pleines();
    Ok(avec_planche(album, at, Some(touche(suite))))
}

/// Les gabarits vers lesquels la planche peut passer maintenant, l'actuel
/// compris : du plus grand au plus petit, puis par nom. Les gabarits sans
/// photo (capacité 0) n'entrent jamais dans le sélecteur.
pub fn template_choices(spread: &Spread) -> Vec<(String, usize)> {
    let mut tous: Vec<(String, usize)> = crate::gabarit::offerts()
        .iter()
        .map(|s| (s.nom.to_string(), s.capacite))
        .collect();
    tous.sort_by(|x, y| y.1.cmp(&x.1).then_with(|| x.0.cmp(&y.0)));
    tous.into_iter()
        .filter(|(t, cap)| (*cap > 0 && *cap <= spread.slots.len()) || *t == spread.template)
        .collect()
}
