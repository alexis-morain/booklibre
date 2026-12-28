//! Les gestes qui déplacent, ajoutent, retirent ou recadrent une photo.

use super::gabarits::{grown_with, template_pour};
use super::{avec_planche, case, fini, planche, touche, Blocage, ErreurEdition};
use crate::model::{Album, Discard, Reglage, Slot};
use serde::Serialize;

/// Borne dure du zoom manuel : 1 est le remplissage exact, 4 isole un visage
/// sans jamais imprimer de la bouillie. Miroir de `ZOOM_MIN`/`ZOOM_MAX`.
const ZOOM_MIN: f64 = 1.0;
const ZOOM_MAX: f64 = 4.0;

/// Retire une photo d'une planche. Le gabarit suit ce qui reste : un quad qui
/// perd une photo devient un trio. Un compte sans gabarit exact tombe au plus
/// grand en dessous, et la planche peut perdre aussi une photo de queue ; ⌘Z
/// rend tout. Une planche vidée quitte l'album.
pub fn remove_photo(album: &Album, at: usize, slot: usize) -> Result<Album, ErreurEdition> {
    let (spread, _) = case(album, at, slot)?;
    let slots: Vec<Slot> = spread
        .slots
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != slot)
        .map(|(_, s)| s.clone())
        .collect();
    let Some((gabarit, capacite)) = template_pour(&spread.template, slots.len()) else {
        return Ok(avec_planche(album, at, None));
    };
    let mut suite = spread.clone();
    suite.template = gabarit;
    suite.slots = slots;
    suite.slots.truncate(capacite);
    suite.photos_pleines();
    Ok(avec_planche(album, at, Some(touche(suite))))
}

/// Une page de texte : le faux-titre, le colophon, une page écrite à la main.
/// Une photo qui y tombe en ferait une planche de photos et l'avalerait, **vide
/// ou non** : la page est de texte par son gabarit, pas seulement par ce
/// qu'elle porte. La page blanche (`vide`) n'en est pas une : en faire un solo,
/// c'est à quoi sert d'y poser une photo. Miroir d'`estPageDeTexte`.
pub fn est_page_de_texte(s: &crate::model::Spread) -> bool {
    matches!(s.template.as_str(), "texte" | "garde" | "colophon")
        || !s.text.as_deref().unwrap_or("").is_empty()
}

/// Pourquoi une photo ne peut pas être ajoutée à une planche, ou `None`
/// quand elle le peut. Une page de texte perdrait son texte, une planche
/// pleine n'a pas de gabarit exact plus grand, et une photo déjà là ferait une
/// paire en double, que le linter compte comme un défaut.
pub fn add_blocker(album: &Album, at: usize, src: &str) -> Option<Blocage> {
    let Some(dst) = album.spreads.get(at) else {
        return Some(Blocage::NoTarget);
    };
    if est_page_de_texte(dst) {
        return Some(Blocage::TargetText);
    }
    if dst.slots.iter().any(|s| s.src == src) {
        return Some(Blocage::Duplicate);
    }
    if super::gabarits::grow_template(&dst.template, dst.slots.len()).is_none() {
        return Some(Blocage::TargetFull);
    }
    None
}

/// Ajoute une photo au bout d'une planche, dont le gabarit grandit d'un cran.
/// Un refus dit pourquoi ([`add_blocker`]) : l'appelant propose « Insérer une
/// planche après ».
pub fn add_photo(album: &Album, at: usize, photo: &Slot) -> Result<Album, ErreurEdition> {
    if let Some(b) = add_blocker(album, at, &photo.src) {
        return Err(ErreurEdition::Bloque(b));
    }
    let grandie = grown_with(&album.spreads[at], photo.clone())
        .ok_or(ErreurEdition::Bloque(Blocage::TargetFull))?;
    Ok(avec_planche(album, at, Some(grandie)))
}

/// Pourquoi une photo ne peut pas passer d'une planche à une autre, ou `None`.
/// Un déplacement ne sacrifie jamais une troisième photo : quand la planche de
/// départ tomberait au-delà d'un gabarit exact (6 vers 5, 8 vers 7), il est
/// refusé. Ni une page de texte : la photo qui y atterrirait l'avalerait.
pub fn move_blocker(album: &Album, from: usize, slot: usize, to: usize) -> Option<Blocage> {
    let (Some(src), Some(dst)) = (album.spreads.get(from), album.spreads.get(to)) else {
        return Some(Blocage::NoTarget);
    };
    if from == to || src.slots.get(slot).is_none() {
        return Some(Blocage::NoTarget);
    }
    // Une page qui porte du texte deviendrait une planche de photos et le
    // perdrait sans le dire : la garde, le colophon, une page écrite à la
    // main. La page blanche n'a rien à perdre.
    if est_page_de_texte(dst) {
        return Some(Blocage::TargetText);
    }
    if super::gabarits::grow_template(&dst.template, dst.slots.len()).is_none() {
        return Some(Blocage::TargetFull);
    }
    let reste = src.slots.len() - 1;
    if reste > 0 {
        match template_pour(&src.template, reste) {
            Some((_, capacite)) if capacite == reste => {}
            _ => return Some(Blocage::SourceBreaks),
        }
    }
    None
}

/// Déplace une photo vers une autre planche, ajoutée au bout. La planche de
/// départ retombe d'un gabarit (ou quitte l'album si elle est vidée), celle
/// d'arrivée grandit d'un.
pub fn move_photo(
    album: &Album,
    from: usize,
    slot: usize,
    to: usize,
) -> Result<Album, ErreurEdition> {
    // Les indices d'abord : un refus qui dit « planche inconnue » aide plus
    // que `no_target`, que le geste TypeScript rend pour les deux.
    planche(album, from)?;
    planche(album, to)?;
    case(album, from, slot)?;
    if let Some(b) = move_blocker(album, from, slot, to) {
        return Err(ErreurEdition::Bloque(b));
    }
    let src = &album.spreads[from];
    let dst = &album.spreads[to];
    let mut spreads = album.spreads.clone();
    spreads[to] = grown_with(dst, src.slots[slot].clone())
        .ok_or(ErreurEdition::Bloque(Blocage::TargetFull))?;
    let reste: Vec<Slot> = src
        .slots
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != slot)
        .map(|(_, s)| s.clone())
        .collect();
    match template_pour(&src.template, reste.len()) {
        None => {
            spreads.remove(from);
        }
        Some((gabarit, _)) => {
            let mut s = src.clone();
            s.template = gabarit;
            s.slots = reste;
            s.photos_pleines();
            spreads[from] = touche(s);
        }
    }
    let mut suite = album.clone();
    suite.spreads = spreads;
    Ok(suite)
}

/// Une entrée de la vue de tri : ce que la curation a écarté, plus ce que la
/// main a retiré.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TriEntree {
    pub src: String,
    pub reason: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kept: Option<String>,
    pub focal: [f64; 2],
    /// Retirée à la main : dans l'index des vignettes, ni montrée ni listée.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub manual: bool,
}

/// Ce que la vue de tri liste maintenant : les entrées de la curation, plus
/// les photos retirées à la main (dans l'index des vignettes, ni montrées ni
/// listées), moins tout ce que l'album montre. Sauver ou annuler met la liste
/// à jour sans comptabilité.
pub fn tri_entries(album: &Album, curation: &[Discard], thumb_srcs: &[String]) -> Vec<TriEntree> {
    let montrees: std::collections::HashSet<&str> = album
        .spreads
        .iter()
        .flat_map(|s| s.slots.iter().map(|sl| sl.src.as_str()))
        .collect();
    let listees: std::collections::HashSet<&str> =
        curation.iter().map(|d| d.src.as_str()).collect();
    let mut sortie: Vec<TriEntree> = curation
        .iter()
        .filter(|d| !montrees.contains(d.src.as_str()))
        .map(|d| TriEntree {
            src: d.src.clone(),
            reason: d.reason.clone(),
            kept: d.kept.clone(),
            focal: d.focal,
            manual: false,
        })
        .collect();
    for src in thumb_srcs {
        if !montrees.contains(src.as_str()) && !listees.contains(src.as_str()) {
            sortie.push(TriEntree {
                src: src.clone(),
                reason: "retiree".to_string(),
                kept: None,
                focal: [0.5, 0.42],
                manual: true,
            });
        }
    }
    sortie
}

/// La planche qui montre une photo.
pub fn spread_of(album: &Album, src: &str) -> Option<usize> {
    album
        .spreads
        .iter()
        .position(|s| s.slots.iter().any(|sl| sl.src == src))
}

/// Ramène une photo écartée dans l'album. Essayée autour de la planche
/// d'ancrage (celle qui porte la photo qui l'a emporté, sinon l'endroit où
/// se tient le lecteur) : la première des trois qui peut grandir la prend.
/// Rend l'album et la planche où elle a atterri.
///
/// La page 1 ne reçoit aucune photo : depuis la première planche, la
/// recherche part de la suivante.
pub fn rescue_photo(
    album: &Album,
    slot: &Slot,
    anchor: usize,
) -> Result<(Album, usize), ErreurEdition> {
    let depuis = anchor.max(1);
    for at in [Some(depuis), Some(depuis + 1), depuis.checked_sub(1)]
        .into_iter()
        .flatten()
    {
        if at == 0 {
            continue;
        }
        let Some(spread) = album.spreads.get(at) else {
            continue;
        };
        // Une page de texte, vide ou non, avalerait la photo : la voisine.
        if est_page_de_texte(spread) {
            continue;
        }
        let Some(grandie) = grown_with(spread, slot.clone()) else {
            continue;
        };
        return Ok((avec_planche(album, at, Some(grandie)), at));
    }
    Err(ErreurEdition::AucunePlace)
}

/// Une édition pose-t-elle sur la page 1 une photo qu'elle n'avait pas ? La
/// première planche ne porte aucune photo : c'est la page juste derrière la
/// couverture. Ce qu'elle portait déjà (un album composé avant cette règle)
/// ne compte pas.
pub fn photo_en_page_une(avant: &Album, apres: &Album) -> bool {
    let deja: std::collections::HashSet<&str> = avant
        .spreads
        .first()
        .map(|s| s.slots.iter().map(|sl| sl.src.as_str()).collect())
        .unwrap_or_default();
    apres
        .spreads
        .first()
        .is_some_and(|s| s.slots.iter().any(|sl| !deja.contains(sl.src.as_str())))
}

/// Échange deux photos d'une planche, leurs points focaux avec elles. Les
/// cadres, les voiles et les habits restent : ils appartiennent à la place.
pub fn swap_photos(album: &Album, at: usize, a: usize, b: usize) -> Result<Album, ErreurEdition> {
    let (spread, _) = case(album, at, a)?;
    case(album, at, b)?;
    if a == b {
        return Ok(album.clone());
    }
    let mut suite = spread.clone();
    suite.slots.swap(a, b);
    for k in [a, b] {
        suite.slots[k].cadre = spread.slots[k].cadre;
        suite.slots[k].voile = spread.slots[k].voile;
        suite.slots[k].habit = spread.slots[k].habit.clone();
    }
    Ok(avec_planche(album, at, Some(touche(suite))))
}

/// Pose le recadrage manuel d'une case : point focal et zoom, tous deux
/// bornés. L'exact remplissage reste hors du fichier, comme le défaut de
/// serde.
pub fn set_slot_crop(
    album: &Album,
    at: usize,
    slot: usize,
    focal: [f64; 2],
    zoom: f64,
) -> Result<Album, ErreurEdition> {
    let (spread, s) = case(album, at, slot)?;
    fini(focal[0], "focal x")?;
    fini(focal[1], "focal y")?;
    fini(zoom, "zoom")?;
    let z = zoom.clamp(ZOOM_MIN, ZOOM_MAX);
    let suivant = [focal[0].clamp(0.0, 1.0), focal[1].clamp(0.0, 1.0)];
    if suivant == s.focal && z == s.zoom {
        return Ok(album.clone());
    }
    let mut suite = spread.clone();
    suite.slots[slot].focal = suivant;
    suite.slots[slot].zoom = z;
    Ok(avec_planche(album, at, Some(touche(suite))))
}

/// Pose la place d'une photo sur sa page ([`crate::cadre`]), bornée ; `None`,
/// ou un cadre qui est sa case, lui rend sa taille pleine.
pub fn set_slot_cadre(
    album: &Album,
    at: usize,
    slot: usize,
    cadre: Option<[f64; 4]>,
) -> Result<Album, ErreurEdition> {
    let (spread, s) = case(album, at, slot)?;
    for v in cadre.iter().flatten() {
        fini(*v, "cadre")?;
    }
    let g = crate::pdf::geometry(album);
    let cases = crate::pdf::cases_for(&spread.template, spread.slots.len(), &g);
    let suivant = cases
        .get(slot)
        .and_then(|c| crate::habit::borner_cadre(cadre, c, s.habit.as_ref(), &g));
    if suivant == s.cadre {
        return Ok(album.clone());
    }
    let mut suite = spread.clone();
    suite.slots[slot].cadre = suivant;
    Ok(avec_planche(album, at, Some(touche(suite))))
}

/// Assombrit le bas d'une photo sous un texte, ou lui rend son jour.
pub fn set_slot_voile(
    album: &Album,
    at: usize,
    slot: usize,
    voile: bool,
) -> Result<Album, ErreurEdition> {
    let (spread, s) = case(album, at, slot)?;
    if s.voile == voile {
        return Ok(album.clone());
    }
    let mut suite = spread.clone();
    suite.slots[slot].voile = voile;
    Ok(avec_planche(album, at, Some(touche(suite))))
}

/// Pose l'habit d'une photo ([`crate::habit`]), borné ; `None` lui rend celui de
/// sa disposition. Un habit qui ne change rien à sa case ne s'écrit pas. Le
/// cadre ne bouge pas : redresser une photo lui rend la place qu'elle avait.
pub fn set_slot_habit(
    album: &Album,
    at: usize,
    slot: usize,
    habit: Option<crate::habit::Habit>,
) -> Result<Album, ErreurEdition> {
    let (spread, s) = case(album, at, slot)?;
    if let Some(h) = &habit {
        fini(h.angle, "angle")?;
        fini(h.bord_mm, "bord_mm")?;
        // Un contour inconnu ne se pose pas ; celui que le fichier porte se garde.
        let porte = s.habit.as_ref().and_then(|h| h.contour.as_ref());
        if let Some(nom) = &h.contour {
            if h.contour_lu().is_none() && porte != Some(nom) {
                return Err(ErreurEdition::ContourInconnu(nom.clone()));
            }
        }
    }
    let droite = crate::gabarit::spec(&spread.template).map_or(true, |t| t.carnet.is_none());
    let suivant = habit
        .map(|h| h.borne())
        .filter(|h| !(droite && *h == crate::habit::Habit::default()));
    if suivant == s.habit {
        return Ok(album.clone());
    }
    let mut suite = spread.clone();
    suite.slots[slot].habit = suivant;
    Ok(avec_planche(album, at, Some(touche(suite))))
}

/// Pose le réglage d'une photo, par source : le pas que ⌘Z défait, un par
/// lâcher de curseur. Les valeurs se bornent à ±1 ; l'identité quitte la
/// table, donc l'absence continue de dire « pas de réglage » et le fichier
/// reste lisible. **Pas `touche`, exprès** : régler une photo n'est pas
/// éditer une planche, cela ne protège rien d'une recomposition et ne compte
/// pas comme une main dans `--reprise`.
pub fn set_reglage(album: &Album, src: &str, reglage: Reglage) -> Result<Album, ErreurEdition> {
    fini(reglage.expo, "expo")?;
    fini(reglage.contraste, "contraste")?;
    let borne = crate::reglage::BORNE;
    let suivant = Reglage {
        expo: reglage.expo.clamp(-borne, borne),
        contraste: reglage.contraste.clamp(-borne, borne),
        nb: reglage.nb,
    };
    let avant = album.reglages.get(src);
    let mut suite = album.clone();
    if suivant.est_identite() {
        if avant.is_none() {
            return Ok(suite);
        }
        suite.reglages.remove(src);
        return Ok(suite);
    }
    if avant == Some(&suivant) {
        return Ok(suite);
    }
    suite.reglages.insert(src.to_string(), suivant);
    Ok(suite)
}

/// Met une photo du tiroir dans une case, à la taille que la place avait. Celle
/// qui y était quitte l'album et réapparaît dans le tiroir : rien ne se perd,
/// tout se déplace.
pub fn place_photo(
    album: &Album,
    at: usize,
    slot: usize,
    photo: &Slot,
) -> Result<Album, ErreurEdition> {
    let (spread, _) = case(album, at, slot)?;
    if spread
        .slots
        .iter()
        .enumerate()
        .any(|(i, s)| i != slot && s.src == photo.src)
    {
        // Déjà sur cette planche : une paire en double est un défaut.
        return Err(ErreurEdition::Bloque(Blocage::Duplicate));
    }
    let mut suite = spread.clone();
    suite.slots[slot] = Slot {
        cadre: spread.slots[slot].cadre,
        voile: spread.slots[slot].voile,
        habit: spread.slots[slot].habit.clone(),
        ..photo.clone()
    };
    Ok(avec_planche(album, at, Some(touche(suite))))
}

/// Pose une photo dans une case vide (« Remplir les cases vides », 1.2-a).
/// Deux sortes de case vide et pas une de plus, celles du moteur
/// (`reserve::cases_vides`) : la case `cellule` d'un gabarit qui n'a que
/// `cellule` photos, remplie au bout sans toucher au gabarit ; et la planche
/// vide, qui prend le `gabarit` que le moteur a choisi pour la forme de la
/// photo. Une planche figée, une page de texte, une planche vide qui porte un
/// objet ou une case déjà prise sont refusées : la pose a été calculée sur un
/// album qui a bougé depuis.
pub fn poser_dans_case(
    album: &Album,
    at: usize,
    cellule: usize,
    photo: &Slot,
    gabarit: Option<&str>,
) -> Result<Album, ErreurEdition> {
    let spread = planche(album, at)?;
    if spread.locked {
        return Err(ErreurEdition::PlancheFigee { planche: at });
    }
    if !spread.text.as_deref().unwrap_or("").is_empty() {
        return Err(ErreurEdition::PlancheDeTexte { planche: at });
    }
    let refus = ErreurEdition::CaseNonVide {
        planche: at,
        case: cellule,
    };
    if let Some(g) = gabarit {
        super::gabarits::connu(g)?;
        let vide = spread.template == "vide" && spread.slots.is_empty() && spread.objets.is_empty();
        if !vide || cellule != 0 || crate::pdf::template_capacity(g) < 1 {
            return Err(refus);
        }
        let mut suite = spread.clone();
        suite.template = g.to_string();
        suite.slots = vec![photo.clone().pleine()];
        return Ok(avec_planche(album, at, Some(touche(suite))));
    }
    if spread.template == "vide" {
        return Err(refus);
    }
    if cellule != spread.slots.len() || cellule >= crate::pdf::template_capacity(&spread.template) {
        return Err(refus);
    }
    let mut suite = spread.clone();
    suite.slots.push(photo.clone().pleine());
    Ok(avec_planche(album, at, Some(touche(suite))))
}
