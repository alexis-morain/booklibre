//! Les gestes d'édition d'un album, en fonctions pures : `&Album, arguments ->
//! Result<Album, ErreurEdition>`. C'est le port Rust de
//! `crates/booklibre-app/src/edits.ts`, geste pour geste.
//!
//! **Deux copies d'un même geste dérivent en silence**, donc elles sont tenues
//! par des vecteurs de parité : `crates/booklibre-app/src/parite-edition.test.ts`
//! rejoue chaque geste TypeScript et écrit `tests/parite/*.json`, et
//! `tests/parite.rs` rejoue les mêmes vecteurs ici et exige l'égalité JSON.
//! Modifier un geste d'un côté sans l'autre casse le gate.
//!
//! Les conventions sont celles du TypeScript : planches et cases comptées **à
//! partir de zéro**, albums jamais modifiés (chaque geste rend un album neuf).
//! Un geste TypeScript qui rend l'album d'entrée tel quel parce que la demande
//! n'a pas de sens (index hors de l'album, photo déjà là, couleur illisible)
//! est ici un [`ErreurEdition`] : une IA doit lire pourquoi rien n'a bougé.
//! Un geste qui ne change rien parce que l'album est déjà dans l'état demandé
//! rend `Ok` avec l'album inchangé. Les écarts au TypeScript sont notés dans
//! `docs/mcp-v2-notes.md`.
//!

mod couverture;
mod decor;
mod gabarits;
mod legendes;
mod objets;
mod photos;
mod planches;
#[cfg(test)]
mod tests;

pub use couverture::{
    has_colophon, has_garde, rename_album, set_colophon, set_cover, set_fond, set_fond_de_page,
    set_fond_de_toutes_les_pages, set_garde, CoteDuFond,
};
pub use decor::{
    catalogue, poser_bloc, poser_carte, poser_ornement, poser_sticker, Catalogue, EntreeOrnement,
    EntreeSticker,
};
pub use gabarits::{change_template, grow_template, template_choices};
pub use legendes::{
    dater_legendes, dedater_legendes, est_datee, legende_datee, legende_dedatee, set_slot_caption,
    set_spread_caption, set_spread_text, Datage, Dedatage,
};
pub use objets::{
    add_carte, add_objet, add_ornement, add_sticker, duplicate_objet, gardes_de_pose,
    gauche_collee, nudge_objet, page_de_pose, paste_objet, remove_objet, set_carte, set_objet,
    set_objet_texte, Gardes, OBJET_TAILLE_PT, ORNEMENT_PART,
};
pub use photos::{
    add_blocker, add_photo, est_page_de_texte, move_blocker, move_photo, photo_en_page_une,
    place_photo, poser_dans_case, remove_photo, rescue_photo, set_reglage, set_slot_cadre,
    set_slot_crop, set_slot_habit, set_slot_voile, spread_of, swap_photos, tri_entries, TriEntree,
};
pub use planches::{
    duplicate_spread, insert_spread, move_spread, remove_spread, restore_spread, toggle_lock,
    GenreDePlanche,
};

use crate::model::{Album, Slot, Spread};

/// Pourquoi une photo ne peut pas aller là. Les codes sont ceux d'`edits.ts`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Blocage {
    /// La planche, ou la case de départ, n'existe pas.
    NoTarget,
    /// Aucun gabarit exact ne tient une photo de plus.
    TargetFull,
    /// La planche porte du texte, qu'une photo avalerait.
    TargetText,
    /// La photo est déjà sur cette planche : une paire en double est un défaut.
    Duplicate,
    /// La planche de départ tomberait sur un gabarit qui sacrifie une autre
    /// photo (6 vers 5, 8 vers 7).
    SourceBreaks,
}

impl Blocage {
    pub fn code(self) -> &'static str {
        match self {
            Blocage::NoTarget => "no_target",
            Blocage::TargetFull => "target_full",
            Blocage::TargetText => "target_text",
            Blocage::Duplicate => "duplicate",
            Blocage::SourceBreaks => "source_breaks",
        }
    }
}

/// Pourquoi un geste n'a rien fait. Les indices sont ceux du moteur, à partir
/// de zéro : un appelant qui compte à partir de 1 les convertit avant de
/// montrer le message.
#[derive(Debug, Clone, PartialEq)]
pub enum ErreurEdition {
    /// Pas de planche à cet indice.
    PlancheInconnue { planche: usize, total: usize },
    /// Pas de case à cet indice sur la planche.
    CaseInconnue {
        planche: usize,
        case: usize,
        total: usize,
    },
    /// La photo ne peut pas aller là ([`Blocage`]).
    Bloque(Blocage),
    /// Le gabarit demandé tient plus de photos que la planche n'en porte.
    GabaritTropGrand {
        gabarit: String,
        capacite: usize,
        photos: usize,
    },
    /// Le nom n'est celui d'aucun gabarit du moteur.
    GabaritInconnu(String),
    /// Aucune des planches voisines ne peut recevoir la photo.
    AucunePlace,
    /// La planche est figée : une pose calculée plus tôt ne la touche pas.
    PlancheFigee { planche: usize },
    /// La planche porte du texte : la pose le ferait disparaître.
    PlancheDeTexte { planche: usize },
    /// La case visée n'est plus une case vide de cette planche.
    CaseNonVide { planche: usize, case: usize },
    /// Pas un `#rrggbb`.
    CouleurInvalide(String),
    /// Un titre vide ne renomme rien.
    TitreVide,
    /// Un nombre à virgule qui n'en est pas un (NaN, infini).
    ValeurNonFinie(&'static str),
    /// Pas d'objet libre à cet indice sur la planche.
    ObjetInconnu {
        planche: usize,
        index: usize,
        total: usize,
    },
    /// Le geste vaut pour un bloc de texte, et cet objet n'en est pas un.
    PasUnBloc { planche: usize, index: usize },
    /// La pose vise la page collée dans la couverture, où rien ne s'imprime.
    PageCollee { planche: usize },
    /// Aucun ornement du pack n'a cet identifiant.
    OrnementInconnu(String),
    /// Aucun contour ([`crate::contour`]) n'a ce nom.
    ContourInconnu(String),
    /// Aucun sticker du pack livré n'a ce pack et cet identifiant.
    StickerInconnu { pack: String, id: String },
    /// Le rapport d'un dessin (largeur sur hauteur) n'est pas un nombre positif.
    RapportInvalide(f64),
    /// Le geste vaut pour une carte, et cet objet n'en est pas une.
    PasUneCarte { planche: usize, index: usize },
}

impl ErreurEdition {
    /// Un code stable, anglais, que les vecteurs de parité et les outils
    /// lisent. Celui d'un blocage est le sien.
    pub fn code(&self) -> &'static str {
        match self {
            ErreurEdition::PlancheInconnue { .. } => "spread_out_of_range",
            ErreurEdition::CaseInconnue { .. } => "slot_out_of_range",
            ErreurEdition::Bloque(b) => b.code(),
            ErreurEdition::GabaritTropGrand { .. } => "template_too_large",
            ErreurEdition::GabaritInconnu(_) => "unknown_template",
            ErreurEdition::AucunePlace => "no_room",
            ErreurEdition::PlancheFigee { .. } => "spread_locked",
            ErreurEdition::PlancheDeTexte { .. } => "text_spread",
            ErreurEdition::CaseNonVide { .. } => "slot_not_empty",
            ErreurEdition::CouleurInvalide(_) => "invalid_color",
            ErreurEdition::TitreVide => "empty_title",
            ErreurEdition::ValeurNonFinie(_) => "not_finite",
            ErreurEdition::ObjetInconnu { .. } => "object_out_of_range",
            ErreurEdition::PasUnBloc { .. } => "not_a_text_block",
            ErreurEdition::RapportInvalide(_) => "invalid_ratio",
            ErreurEdition::PageCollee { .. } => "glued_page",
            ErreurEdition::OrnementInconnu(_) => "unknown_ornament",
            ErreurEdition::ContourInconnu(_) => "unknown_contour",
            ErreurEdition::StickerInconnu { .. } => "unknown_sticker",
            ErreurEdition::PasUneCarte { .. } => "not_a_map",
        }
    }
}

impl std::fmt::Display for ErreurEdition {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ErreurEdition::PlancheInconnue { planche, total } => write!(
                f,
                "no spread at index {planche}: the album has {total} spreads (indices 0 to {})",
                total.saturating_sub(1)
            ),
            ErreurEdition::CaseInconnue {
                planche,
                case,
                total,
            } => write!(
                f,
                "no slot at index {case} on spread {planche}: it has {total} slots"
            ),
            ErreurEdition::Bloque(Blocage::NoTarget) => {
                write!(f, "no such spread or slot to move the photo from or to")
            }
            ErreurEdition::Bloque(Blocage::TargetFull) => write!(
                f,
                "the target spread is full: no template holds one more photo. \
                 Insert a new spread instead"
            ),
            ErreurEdition::Bloque(Blocage::TargetText) => write!(
                f,
                "the target spread carries text, a photo would swallow it. \
                 Pick another spread or insert a new one"
            ),
            ErreurEdition::Bloque(Blocage::Duplicate) => {
                write!(f, "that photo is already on this spread")
            }
            ErreurEdition::Bloque(Blocage::SourceBreaks) => write!(
                f,
                "taking this photo would leave its spread on a template that loses \
                 another photo (6 to 5, 8 to 7). Remove or move one more photo first"
            ),
            ErreurEdition::GabaritTropGrand {
                gabarit,
                capacite,
                photos,
            } => write!(
                f,
                "template {gabarit} holds {capacite} photos but the spread has {photos}: \
                 pick a template that holds at most {photos}"
            ),
            ErreurEdition::GabaritInconnu(n) => write!(f, "unknown template: {n}"),
            ErreurEdition::ContourInconnu(n) => write!(f, "unknown contour: {n}"),
            ErreurEdition::AucunePlace => write!(
                f,
                "no spread around can take one more photo: insert a spread first"
            ),
            ErreurEdition::PlancheFigee { planche } => {
                write!(f, "spread {planche} is locked: unlock it first")
            }
            ErreurEdition::PlancheDeTexte { planche } => write!(
                f,
                "spread {planche} carries text: a photo there would swallow it"
            ),
            ErreurEdition::CaseNonVide { planche, case } => write!(
                f,
                "slot {case} of spread {planche} is not an empty slot any more"
            ),
            ErreurEdition::CouleurInvalide(c) => {
                write!(f, "color {c:?} is not #rrggbb (or null for paper white)")
            }
            ErreurEdition::TitreVide => write!(f, "the title is empty"),
            ErreurEdition::ValeurNonFinie(quoi) => write!(f, "{quoi} is not a finite number"),
            ErreurEdition::ObjetInconnu {
                planche,
                index,
                total,
            } => write!(
                f,
                "no free object at index {index} on spread {planche}: it has {total} \
                 (indices 0 to {})",
                total.saturating_sub(1)
            ),
            ErreurEdition::PasUnBloc { planche, index } => write!(
                f,
                "object {index} of spread {planche} is not a text block: only a block \
                 carries text"
            ),
            ErreurEdition::PageCollee { planche } => write!(
                f,
                "the left page of spread {planche} is glued inside the cover for this \
                 printer and prints nothing: aim at the right page"
            ),
            ErreurEdition::OrnementInconnu(id) => {
                write!(f, "no ornament called {id:?}: list the catalogue first")
            }
            ErreurEdition::StickerInconnu { pack, id } => write!(
                f,
                "no sticker {id:?} in pack {pack:?}: list the catalogue first"
            ),
            ErreurEdition::PasUneCarte { planche, index } => write!(
                f,
                "object {index} on spread {planche} is not a map: only a map has map settings"
            ),
            ErreurEdition::RapportInvalide(r) => write!(
                f,
                "the drawing's width/height ratio {r} is not a positive number"
            ),
        }
    }
}

impl std::error::Error for ErreurEdition {}

// ---------------------------------------------------------------------------
// Aides communes, les mêmes que le haut d'`edits.ts`
// ---------------------------------------------------------------------------

/// `withSpread` : l'album avec la planche `at` remplacée, ou retirée.
pub(crate) fn avec_planche(album: &Album, at: usize, spread: Option<Spread>) -> Album {
    let mut suite = album.clone();
    match spread {
        Some(s) => suite.spreads[at] = s,
        None => {
            suite.spreads.remove(at);
        }
    }
    suite
}

/// `touched` : toute retouche à la main marque sa planche. Le badge et le
/// bouclier de la recomposition en dérivent.
pub(crate) fn touche(mut spread: Spread) -> Spread {
    spread.edited = true;
    spread
}

pub(crate) fn planche(album: &Album, at: usize) -> Result<&Spread, ErreurEdition> {
    album.spreads.get(at).ok_or(ErreurEdition::PlancheInconnue {
        planche: at,
        total: album.spreads.len(),
    })
}

pub(crate) fn case(
    album: &Album,
    at: usize,
    case: usize,
) -> Result<(&Spread, &Slot), ErreurEdition> {
    let s = planche(album, at)?;
    let c = s.slots.get(case).ok_or(ErreurEdition::CaseInconnue {
        planche: at,
        case,
        total: s.slots.len(),
    })?;
    Ok((s, c))
}

/// Un blanc au sens de `String.prototype.trim` de JavaScript. Ce n'est pas
/// celui de Rust : U+FEFF en est un ici, pas là, et U+0085 l'inverse.
fn est_blanc_js(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n' | '\u{b}' | '\u{c}' | '\r' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200a}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202f}'
                | '\u{205f}'
                | '\u{3000}'
                | '\u{feff}'
    )
}

/// `s.trim()` de JavaScript.
pub(crate) fn trim_js(s: &str) -> &str {
    s.trim_matches(est_blanc_js)
}

/// `couleurValide` : `#` puis six chiffres hexadécimaux.
pub(crate) fn couleur_valide(s: &str) -> bool {
    s.len() == 7 && s.starts_with('#') && s[1..].bytes().all(|b| b.is_ascii_hexdigit())
}

pub(crate) fn fini(v: f64, quoi: &'static str) -> Result<(), ErreurEdition> {
    if v.is_finite() {
        Ok(())
    } else {
        Err(ErreurEdition::ValeurNonFinie(quoi))
    }
}
