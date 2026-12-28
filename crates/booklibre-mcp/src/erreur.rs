//! Les erreurs d'un outil : un **code stable** (une chaîne anglaise que le
//! client peut tester) et une phrase qui dit quoi corriger : l'outil, l'argument,
//! les valeurs permises. Le noyau compte les planches, les cases et les objets à
//! partir de zéro ; le serveur les compte à partir de 1, et traduit ici, au bord.

use booklibre_core::edition::{Blocage, ErreurEdition};
use serde_json::{json, Value};

#[derive(Debug, Clone)]
pub struct Erreur {
    pub code: String,
    pub message: String,
    /// Ce que l'appelant gagne à savoir de plus (l'opération d'un lot qui a
    /// échoué, les albums parmi lesquels choisir).
    pub contexte: Option<Value>,
}

impl Erreur {
    pub fn new(code: &str, message: impl Into<String>) -> Erreur {
        Erreur {
            code: code.to_string(),
            message: message.into(),
            contexte: None,
        }
    }

    pub fn avec(mut self, contexte: Value) -> Erreur {
        self.contexte = Some(contexte);
        self
    }

    /// Un argument qui n'a pas de sens : `argument` est le nom que l'appelant a
    /// écrit, `permis` ce qu'il pouvait écrire.
    pub fn argument(argument: &str, message: impl Into<String>) -> Erreur {
        Erreur::new(
            "invalid_argument",
            format!("{argument}: {}", message.into()),
        )
    }

    /// Une erreur du moteur (anyhow), sans code plus précis.
    pub fn moteur(e: anyhow::Error) -> Erreur {
        Erreur::new("engine_error", format!("{e:#}"))
    }

    /// Le texte que le client reçoit : du JSON, pour qu'un programme lise le
    /// code et qu'un modèle lise la phrase.
    pub fn json(&self) -> Value {
        let mut e = json!({"code": self.code, "message": self.message});
        if let Some(c) = &self.contexte {
            if let (Some(o), Some(extra)) = (e.as_object_mut(), c.as_object()) {
                for (k, v) in extra {
                    o.insert(k.clone(), v.clone());
                }
            }
        }
        json!({"error": e})
    }
}

impl std::fmt::Display for Erreur {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

/// La planche `n` (compté à partir de 1) en indice, ou le refus qui dit
/// l'étendue. `nom` est l'argument de l'appelant (`spread`, `from_spread`…).
pub fn indice(nom: &str, n: usize, total: usize) -> Result<usize, Erreur> {
    if n == 0 || n > total {
        return Err(Erreur::new(
            "spread_out_of_range",
            format!(
                "{nom} {n} does not exist: this album has {total} spreads, numbered 1 to {total}. \
                 read_album lists them."
            ),
        ));
    }
    Ok(n - 1)
}

/// Le même pour une case (`slot`) ou un objet libre (`object`).
pub fn rang(nom: &str, n: usize, total: usize, ou: &str) -> Result<usize, Erreur> {
    if n == 0 || n > total {
        let etendue = if total == 0 {
            format!("{ou} has none")
        } else {
            format!("{ou} has {nom}s 1 to {total}")
        };
        return Err(Erreur::new(
            &format!("{nom}_out_of_range"),
            format!("{nom} {n} does not exist: {etendue}. read_spread lists them."),
        ));
    }
    Ok(n - 1)
}

impl From<ErreurEdition> for Erreur {
    fn from(e: ErreurEdition) -> Erreur {
        let code = e.code();
        let message = match &e {
            ErreurEdition::PlancheInconnue { planche, total } => format!(
                "spread {} does not exist: this album has {total} spreads (1 to {total}). \
                 read_album lists them.",
                planche + 1
            ),
            ErreurEdition::CaseInconnue {
                planche,
                case,
                total,
            } => format!(
                "slot {} does not exist on spread {}: it has {total} slots. read_spread lists them.",
                case + 1,
                planche + 1
            ),
            ErreurEdition::Bloque(b) => match b {
                Blocage::NoTarget => "no such spread or slot to move the photo from or to. \
                     read_album and read_spread list what exists."
                    .into(),
                Blocage::TargetFull => "the target spread is full: no layout holds one more \
                     photo. insert_spread first, or choose another spread."
                    .into(),
                Blocage::TargetText => "the target spread carries text, and a photo would \
                     swallow it. Choose another spread, or insert_spread a blank one."
                    .into(),
                Blocage::Duplicate => {
                    "that photo is already on this spread: a pair of the same photo is a defect"
                        .into()
                }
                Blocage::SourceBreaks => "taking this photo away would leave its spread on a \
                     layout that loses another photo (6 to 5, 8 to 7). Remove or move one more \
                     photo first, or change_layout."
                    .into(),
            },
            ErreurEdition::GabaritTropGrand {
                gabarit,
                capacite,
                photos,
            } => format!(
                "layout {gabarit} holds {capacite} photos but the spread has {photos}. \
                 list_layouts gives the layouts this spread can take."
            ),
            ErreurEdition::GabaritInconnu(n) => format!(
                "unknown layout {n:?}. list_layouts gives the layouts this spread can take."
            ),
            ErreurEdition::ContourInconnu(n) => format!(
                "unknown shape {n:?}. The shapes are: {}.",
                booklibre_core::contour::Contour::TOUS
                    .map(|c| c.nom())
                    .join(", ")
            ),
            ErreurEdition::AucunePlace => "no spread around can take one more photo. \
                 insert_spread first, then add_photo."
                .into(),
            ErreurEdition::PlancheFigee { planche } => format!(
                "spread {} is locked. lock_spread with locked=false unlocks it.",
                planche + 1
            ),
            ErreurEdition::PlancheDeTexte { planche } => format!(
                "spread {} is a text page: a photo there would swallow its text.",
                planche + 1
            ),
            ErreurEdition::CaseNonVide { planche, case } => format!(
                "slot {} of spread {} is not an empty slot any more.",
                case + 1,
                planche + 1
            ),
            ErreurEdition::CouleurInvalide(c) => {
                format!("colour {c:?} is not #rrggbb. Use six hex digits after #, or \"none\" for paper white.")
            }
            ErreurEdition::TitreVide => "the title is empty: write at least one character.".into(),
            ErreurEdition::ValeurNonFinie(q) => format!("{q} is not a finite number."),
            ErreurEdition::ObjetInconnu {
                planche,
                index,
                total,
            } => format!(
                "object {} does not exist on spread {}: it has {total} free objects \
                 (numbered 1 to {total}). read_spread lists them.",
                index + 1,
                planche + 1
            ),
            ErreurEdition::PasUnBloc { planche, index } => format!(
                "object {} of spread {} is not a text block: only a text block carries text.",
                index + 1,
                planche + 1
            ),
            ErreurEdition::PageCollee { planche } => format!(
                "the left page of spread {} is glued inside the cover for this printer and \
                 prints nothing: aim at the right page (page=\"right\").",
                planche + 1
            ),
            ErreurEdition::OrnementInconnu(id) => {
                format!("no ornament called {id:?}. list_decor gives the catalogue.")
            }
            ErreurEdition::StickerInconnu { pack, id } => {
                format!("no sticker {id:?} in pack {pack:?}. list_decor gives the catalogue.")
            }
            ErreurEdition::PasUneCarte { planche, index } => format!(
                "object {} of spread {} is not a map: only a map has map settings. \
                 read_spread lists the objects and their kind.",
                index + 1,
                planche + 1
            ),
            ErreurEdition::RapportInvalide(r) => {
                format!("the drawing's width/height ratio {r} is not a positive number.")
            }
        };
        Erreur::new(code, message)
    }
}
