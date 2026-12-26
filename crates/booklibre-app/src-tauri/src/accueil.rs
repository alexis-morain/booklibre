//! L'accueil de l'iPhone (i4a) : la liste des albums, leur première, et la
//! suppression. Tout ce qui décide est dans `booklibre_core::{accueil, arrivage}`.

use crate::{arrivage as choix, resolve_album_dir, AppState};
use booklibre_core::{accueil, arrivage};
use tauri::{async_runtime::spawn_blocking, ipc::Response, State};

/// Les albums, le dernier modifié d'abord.
#[tauri::command]
pub async fn accueil_lister() -> Result<Vec<accueil::Ligne>, String> {
    let (_, albums) = choix::dossiers()?;
    spawn_blocking(move || accueil::lister(&albums))
        .await
        .map_err(|e| e.to_string())
}

/// Le PDF d'une seule page : la première d'un album, qui n'a pas à être ouvert.
#[tauri::command]
pub async fn accueil_premiere(id: String) -> Result<Response, String> {
    let (_, albums) = choix::dossiers()?;
    spawn_blocking(move || {
        let dir = resolve_album_dir(&albums, &id)?;
        booklibre_core::portable::lire_fichier(&dir.join("album.json"))
            .and_then(|a| booklibre_core::cover::premiere_pdf(&dir, &a))
            .and_then(|pdf| Ok(std::fs::read(pdf)?))
            .map(Response::new)
            .map_err(|e| format!("{e:#}"))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Ce que la confirmation annonce avant de supprimer.
#[tauri::command]
pub async fn accueil_effacement(id: String) -> Result<accueil::Effacement, String> {
    let (photos, albums) = choix::dossiers()?;
    spawn_blocking(move || {
        let dir = resolve_album_dir(&albums, &id)?;
        accueil::effacement(&photos, &albums, &dir).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Supprime un album, et ses copies de photos si aucun autre n'y puise. Celui
/// qui vient d'être refermé se supprime aussi : la fenêtre ne le montre plus.
#[tauri::command]
pub async fn accueil_supprimer(id: String, state: State<'_, AppState>) -> Result<(), String> {
    let (photos, albums) = choix::dossiers()?;
    let _libre = choix::COMPOSITION.lock().await;
    let dir = resolve_album_dir(&albums, &id)?;
    let est_lui = |d: &std::path::Path| d.canonicalize().is_ok_and(|d| d == dir);
    if state.marque.lock().unwrap().as_deref().is_some_and(est_lui) {
        return Err("cet album est ouvert".into());
    }
    {
        let mut tenu = state.open.lock().unwrap();
        if tenu.as_ref().is_some_and(|o| est_lui(&o.dir)) {
            *tenu = None;
        }
    }
    let copies = spawn_blocking(move || arrivage::supprimer(&photos, &albums, &dir))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| {
            booklibre_core::log::line(&format!("suppression d'un album en échec : {e}"));
            e.to_string()
        })?;
    booklibre_core::log::line(match copies {
        Some(_) => "album supprimé avec ses copies de photos",
        None => "album supprimé, copies de photos gardées",
    });
    Ok(())
}
