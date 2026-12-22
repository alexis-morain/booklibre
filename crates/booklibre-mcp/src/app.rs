//! L'album ouvert dans l'app (D6, I-s2) : le serveur ne l'écrit plus, il le
//! confie à l'app par le pont (`booklibre_core::pont`).
//!
//! Trois états, lus dans le marqueur `.booklibre-ouvert` :
//!
//! - **fermé** (pas de marqueur, ou celui d'un processus mort) : le serveur
//!   écrit `album.json` comme toujours ;
//! - **ouvert avec un pont** : le serveur demande l'album à l'app, y applique le
//!   geste avec le noyau (le même code que la parité tient égal à `edits.ts`),
//!   et rend l'album d'après à l'app, qui l'adopte comme un pas de son historique
//!   (« IA : … », annulable par ⌘Z), l'écrit et répond. L'album d'avant porte une
//!   révision : si la personne a retouché entre-temps, l'app répond `conflit`,
//!   et le serveur recommence sur l'album d'après la retouche. Rien ne se perd ;
//! - **ouvert sans pont** (une app d'avant le pont) : le refus d'avant.
//!
//! **Les demandes**, une par connexion (`type`) : `lire`, `poser`, `annuler`,
//! `refaire`, `historique`, `enregistrer`. Les réponses portent `ok` ; un refus
//! porte un `code` que ce module traduit pour l'appelant.

use crate::ecriture;
use crate::erreur::Erreur;
use crate::libelles::Libelle;
use booklibre_core::model::Album;
use booklibre_core::{ouvert, pont};
use serde_json::{json, Value};
use std::path::Path;
use std::time::Duration;

/// Ce que le marqueur dit de l'album.
pub enum Etat {
    Ferme,
    Pont(Lien),
    /// Ouvert par un processus vivant qui n'offre pas de pont (son PID).
    SansPont(u32),
}

pub fn etat(dir: &Path) -> Etat {
    match ouvert::ouvert_ailleurs(dir) {
        None => Etat::Ferme,
        Some(m) => match m.pont {
            Some(acces) if m.pid != 0 => Etat::Pont(Lien {
                pid: m.pid,
                acces,
                dossier: dir
                    .canonicalize()
                    .unwrap_or_else(|_| dir.to_path_buf())
                    .to_string_lossy()
                    .into_owned(),
            }),
            _ => Etat::SansPont(m.pid),
        },
    }
}

/// Combien de temps l'app a pour répondre. Court : le serveur quitte dès que
/// son entrée se ferme, et un appel au canal ne doit pas le retenir.
/// `BOOKLIBRE_MCP_DELAI_APP_MS` le raccourcit pour les tests.
fn delai() -> Duration {
    std::env::var("BOOKLIBRE_MCP_DELAI_APP_MS")
        .ok()
        .and_then(|v| v.parse().ok())
        .map(Duration::from_millis)
        .unwrap_or(Duration::from_secs(8))
}

/// Le refus d'une app d'avant le pont.
pub fn refus_sans_pont(pid: u32) -> Erreur {
    Erreur::new(
        "album_open_in_app",
        format!(
            "album open in Booklibre (process {pid}), and this version of the app does not take \
             edits from an AI while an album is open: update Booklibre, or close the album there \
             (File → Close album). Reading is still allowed."
        ),
    )
}

/// La porte vers l'app qui tient l'album.
pub struct Lien {
    pid: u32,
    acces: pont::Acces,
    /// Le dossier où le marqueur a été lu : chaque demande le nomme, et l'app
    /// refuse celle qui ne vise pas l'album qu'elle tient (`wrong_album`).
    dossier: String,
}

/// Ce que l'app a fait d'un album confié.
pub enum Pose {
    Appliquee,
    /// L'album a bougé dans l'app depuis la lecture : à refaire sur le neuf.
    Conflit,
}

impl Lien {
    fn demander(&self, mut demande: Value) -> Result<Value, Erreur> {
        demande["dossier"] = json!(self.dossier);
        demande["schema"] = json!(booklibre_core::model::SCHEMA);
        let d = delai();
        let r = pont::demander(&self.acces, self.pid, &demande, d).map_err(|e| {
            Erreur::new(
                "app_not_responding",
                format!(
                    "this album is open in Booklibre (process {}), which did not answer ({e}, \
                     waited {} s). Bring the Booklibre window to the front and try again; if it \
                     stays stuck, close the album there and the server will write the file itself. \
                     If Booklibre is not showing this album at all, the file .booklibre-ouvert in \
                     the album folder is stale and can be deleted.",
                    self.pid,
                    d.as_secs_f64()
                ),
            )
        })?;
        if r["ok"] == json!(true) {
            return Ok(r);
        }
        let code = r["code"].as_str().unwrap_or("app_refused").to_string();
        Err(refus_de_l_app(&code, r["message"].as_str()))
    }

    /// L'album que l'app montre, et sa révision.
    pub fn lire(&self) -> Result<(u64, Album), Erreur> {
        let r = self.demander(json!({"type": "lire"}))?;
        let revision = r["revision"].as_u64().ok_or_else(hors_contrat)?;
        let mut album = ecriture::album_de_valeur(r["album"].clone())?;
        // `root` ne voyage pas (schéma 7) : la racine que l'app a résolue à
        // l'ouverture est dans `lieu.json`, à côté de l'album.
        booklibre_core::portable::poser_racine_locale(Path::new(&self.dossier), &mut album);
        Ok((revision, album))
    }

    /// Confie l'album d'après à l'app, s'il part bien de la révision lue.
    pub fn poser(
        &self,
        revision: u64,
        album: &Album,
        outil: &str,
        resume: &str,
        libelle: &Libelle,
    ) -> Result<Pose, Erreur> {
        let r = self.demander(json!({
            "type": "poser",
            "revision": revision,
            "album": album,
            "outil": outil,
            "resume": resume.chars().take(160).collect::<String>(),
            "libelle": libelle,
        }))?;
        match r["etat"].as_str() {
            Some("applique") => Ok(Pose::Appliquee),
            Some("conflit") => Ok(Pose::Conflit),
            _ => Err(hors_contrat()),
        }
    }

    /// `annuler` ou `refaire` dans l'historique de l'app.
    pub fn pas(&self, annuler: bool) -> Result<Value, Erreur> {
        self.demander(json!({"type": if annuler { "annuler" } else { "refaire" }}))
    }

    pub fn historique(&self) -> Result<Value, Erreur> {
        self.demander(json!({"type": "historique"}))
    }

    /// L'app écrit tout de suite ce qu'elle montre : ce que lit l'export.
    pub fn enregistrer(&self) -> Result<(), Erreur> {
        self.demander(json!({"type": "enregistrer"})).map(|_| ())
    }
}

fn hors_contrat() -> Erreur {
    Erreur::new(
        "app_not_responding",
        "Booklibre answered something this server does not understand: the app and the server \
         are not the same version. Update Booklibre.",
    )
}

/// Les refus de l'app, en phrases pour l'appelant.
fn refus_de_l_app(code: &str, detail: Option<&str>) -> Erreur {
    let message = match code {
        "nothing_to_undo" => "nothing to undo in the open app: its history is empty.".to_string(),
        "nothing_to_redo" => {
            "nothing to redo in the open app: redo only follows an undo, and any new edit \
             empties it."
                .to_string()
        }
        "last_change_by_hand" => "the last change in the open album was made by hand in \
             Booklibre, not by you: undo only reverses your own edits. Ask the person to use \
             ⌘Z in the app if they want theirs undone."
            .to_string(),
        "next_redo_by_hand" => "the next redo in the open album is a change made by hand in \
             Booklibre: redo only remakes your own edits."
            .to_string(),
        "no_album" => "the Booklibre window has no album open any more: try again, the server \
             now writes the file itself."
            .to_string(),
        "write_failed" => format!(
            "Booklibre could not write album.json ({}): the change is on screen, not yet on disk.",
            detail.unwrap_or("no detail")
        ),
        "refused" => "Booklibre refused the request (bad token): the marker of the open album \
             changed. Try again."
            .to_string(),
        "wrong_album" => "this folder carries the open-album marker of another album (a copy \
             made while the album was open?). Booklibre has a different album open: delete the \
             file .booklibre-ouvert in this folder, then try again."
            .to_string(),
        "schema_too_new" => "this server is newer than the Booklibre app holding the album: \
             update Booklibre."
            .to_string(),
        "window_busy" => "the Booklibre window did not take the request in time (it is busy, \
             or another request was ahead): try again."
            .to_string(),
        "bad_request" => "Booklibre could not read what this server sent: the app and the \
             server are not the same version. Update Booklibre."
            .to_string(),
        _ => format!(
            "Booklibre refused the request ({code}){}",
            detail.map(|d| format!(": {d}")).unwrap_or_default()
        ),
    };
    Erreur::new(code, message)
}

/// La lecture d'un album pour les outils qui ne l'écrivent pas : ce que
/// l'app montre quand elle le tient, sinon le disque. Une app qui ne répond
/// pas laisse lire le disque, que l'écriture automatique tient à une seconde
/// près.
pub fn lire_courant(dir: &Path) -> Result<Album, Erreur> {
    if let Etat::Pont(l) = etat(dir) {
        if let Ok((_, a)) = l.lire() {
            return Ok(a);
        }
    }
    ecriture::lire(dir)
}
