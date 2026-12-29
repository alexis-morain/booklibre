//! Le fond détaillé d'une carte, téléchargé d'un clic (K3) : le seul endroit
//! de l'app qui parle aux services de cartes. Ouvrir, imprimer et exporter
//! lisent le fichier que ceci a écrit, ou s'en passent.

use crate::{album_recu, dossier_ouvert, AppState};
use booklibre_core::carte::{releve, telecharger_le_fond, DemandeInfos};
use booklibre_core::model::Album;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{Emitter, Manager, State};

/// L'arrêt du téléchargement en cours. Chacun a le sien : en lancer un autre,
/// ou annuler, lève celui d'avant.
#[derive(Default)]
pub struct Tenu(Mutex<Arc<AtomicBool>>);

impl Tenu {
    fn suivant(&self) -> Arc<AtomicBool> {
        let neuf = Arc::new(AtomicBool::new(false));
        let mut tenu = self.0.lock().unwrap_or_else(|e| e.into_inner());
        std::mem::replace(&mut *tenu, neuf.clone()).store(true, Ordering::Relaxed);
        neuf
    }
}

/// Entre deux essais d'une tuile que le service n'a pas donnée.
const ATTENTE: Duration = Duration::from_secs(2);

/// Pourquoi rien n'est arrivé : un mot stable, que l'écran dit dans sa langue,
/// et le détail pour un signalement.
#[derive(Debug, serde::Serialize)]
pub struct ErreurFond {
    genre: &'static str,
    detail: String,
}

/// Télécharge le fond détaillé de cette carte dans le dossier de l'album ouvert.
/// Progression par `carte:progres` (faites, total). Ouvrir un autre album
/// arrête : rien ne s'écrit dans un album qu'on a quitté.
#[tauri::command]
pub async fn carte_telecharger(
    album: Album,
    demande: DemandeInfos,
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<(), ErreurFond> {
    let disque = |detail| ErreurFond {
        genre: "disque",
        detail,
    };
    let dir = dossier_ouvert(&state).map_err(disque)?;
    let arret = state.fond.suivant();
    tauri::async_runtime::spawn_blocking(move || {
        let suivi = |faites: usize, total: usize| {
            let ici = dossier_ouvert(&app.state::<AppState>()).is_ok_and(|d| d == dir);
            if arret.load(Ordering::Relaxed) || !ici {
                return false;
            }
            let _ = app.emit("carte:progres", (faites, total));
            true
        };
        telecharger_le_fond(
            &album_recu(&dir, album),
            &dir,
            &demande,
            &booklibre_core::voyage::lien::Reseau::default(),
            ATTENTE,
            &suivi,
        )
        .map(|_| ())
        .map_err(|e: releve::Erreur| ErreurFond {
            genre: e.genre(),
            detail: e.to_string(),
        })
    })
    .await
    .map_err(|e| disque(e.to_string()))?
}

#[tauri::command]
pub fn carte_telecharger_annuler(state: State<'_, AppState>) {
    state.fond.suivant();
}

/// La page de colophon déjà posée, avec les mentions de licence qui lui
/// manquent : l'index de sa planche et son texte. `None` : rien à ajouter.
#[tauri::command(async)]
pub fn colophon_completer(
    album: Album,
    state: State<'_, AppState>,
) -> Result<Option<(usize, String)>, String> {
    let dir = dossier_ouvert(&state)?;
    Ok(booklibre_core::colophon::completer(
        &album_recu(&dir, album),
        &dir,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_seul_telechargement_a_la_fois() {
        let t = Tenu::default();
        let premier = t.suivant();
        assert!(!premier.load(Ordering::Relaxed));
        let second = t.suivant();
        assert!(premier.load(Ordering::Relaxed) && !second.load(Ordering::Relaxed));
        t.suivant();
        assert!(second.load(Ordering::Relaxed));
    }
}
