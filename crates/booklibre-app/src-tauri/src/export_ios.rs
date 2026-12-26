//! L'export du PDF sur iPhone (i5). L'iPhone n'a pas de boîte
//! d'enregistrement : le PDF s'écrit dans le dossier temporaire de l'app, puis
//! la feuille de partage du système le donne à Fichiers, à Mail ou à AirDrop.
//!
//! iOS tue et recharge la page pendant que le Rust continue : l'export tient
//! derrière un verrou, avec le jeton de la page qui l'a lancé, et une page
//! revenue attend le même résultat au lieu d'en lancer un second.

use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::time::Instant;

use booklibre_photos_ios::PhotosIos;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::{nom_de_fichier_pdf, printer_profile, AppState};

/// Le PDF sans contrainte : aucun imprimeur nommé, un seul fichier.
const PROFIL: &str = "generique";

/// Ce que l'écran dit d'un export fini. Jamais un chemin : la page nomme le
/// fichier, le système le partage.
#[derive(Clone, Debug, Serialize)]
pub struct Exporte {
    pub nom: String,
    pub octets: u64,
    pub secondes: u64,
}

struct Rendu {
    jeton: String,
    resultat: Result<Exporte, String>,
}

/// Un export à la fois. Le verrou dure tout le rendu ; le dernier résultat y
/// reste pour la page que le système aurait rechargée.
static EXPORT: tauri::async_runtime::Mutex<Option<Rendu>> =
    tauri::async_runtime::Mutex::const_new(None);

fn dossier() -> PathBuf {
    std::env::temp_dir().join("export")
}

/// Vide la place du dernier PDF : un seul à la fois, il pèse cent mégaoctets.
fn place_nette(dossier: &Path) -> Result<(), String> {
    match std::fs::remove_dir_all(dossier) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.to_string()),
        _ => {}
    }
    std::fs::create_dir_all(dossier).map_err(|e| e.to_string())
}

/// Rend le PDF à 300 dpi. La progression sort par `export:progress`, l'arrêt
/// passe par `cancel_export`, comme sur ordinateur.
#[tauri::command]
pub async fn export_iphone(
    app: AppHandle,
    state: State<'_, AppState>,
    jeton: String,
    titre: String,
) -> Result<Exporte, String> {
    let mut place = EXPORT
        .try_lock()
        .map_err(|_| "un export est déjà en cours".to_string())?;
    let dir = state
        .open
        .lock()
        .unwrap()
        .as_ref()
        .ok_or("aucun album ouvert")?
        .dir
        .clone();
    let flag = state.cancel_export.clone();
    flag.store(false, Ordering::Relaxed);
    *place = None;

    // L'écran qui s'éteint endort l'app au milieu du livre.
    eveil(&app, true).await;
    let emetteur = app.clone();
    let resultat = tauri::async_runtime::spawn_blocking(move || {
        let depart = Instant::now();
        let dossier = dossier();
        place_nette(&dossier)?;
        let nom = nom_de_fichier_pdf(&titre);
        let dest = dossier.join(&nom);
        let rendu = booklibre_core::render_print_pdf(
            &dir,
            printer_profile(PROFIL),
            &dest,
            &|ligne| {
                let _ = emetteur.emit("export:progress", ligne);
            },
            &move || flag.load(Ordering::Relaxed),
        );
        if let Err(e) = rendu {
            let _ = std::fs::remove_dir_all(&dossier);
            return Err(format!("{e:#}"));
        }
        let octets = std::fs::metadata(&dest).map_err(|e| e.to_string())?.len();
        let secondes = depart.elapsed().as_secs();
        booklibre_core::log::line(&format!("export iPhone : {octets} octets en {secondes} s"));
        Ok(Exporte {
            nom,
            octets,
            secondes,
        })
    })
    .await
    .unwrap_or_else(|e| Err(e.to_string()));
    eveil(&app, false).await;

    if let Err(e) = &resultat {
        booklibre_core::log::line(&format!("export iPhone : {e}"));
    }
    *place = Some(Rendu {
        jeton,
        resultat: resultat.clone(),
    });
    resultat
}

/// L'export d'une page que le système a rechargée : attend la fin du rendu en
/// cours, `None` quand ce jeton n'a plus rien à rendre.
#[tauri::command]
pub async fn export_iphone_reprendre(jeton: String) -> Result<Option<Exporte>, String> {
    match EXPORT.lock().await.as_ref() {
        Some(rendu) if rendu.jeton == jeton => rendu.resultat.clone().map(Some),
        _ => Ok(None),
    }
}

/// Montre la feuille de partage du système sur le PDF de cet export. Rend vrai
/// quand il est parti quelque part, faux quand la feuille s'est refermée.
#[tauri::command]
pub async fn export_iphone_partager(app: AppHandle, jeton: String) -> Result<bool, String> {
    let nom = match EXPORT.lock().await.as_ref() {
        Some(Rendu {
            jeton: j,
            resultat: Ok(e),
        }) if *j == jeton => e.nom.clone(),
        _ => return Err("export introuvable".into()),
    };
    let fichier = dossier().join(nom);
    // Le système vide ce dossier quand la place manque.
    if !fichier.is_file() {
        return Err("export introuvable".into());
    }
    app.state::<PhotosIos<tauri::Wry>>()
        .partager(&fichier.to_string_lossy())
        .await
}

pub(crate) async fn eveil(app: &AppHandle, garde: bool) {
    if let Err(e) = app.state::<PhotosIos<tauri::Wry>>().eveil(garde).await {
        booklibre_core::log::line(&format!("veille de l'écran : {e}"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_place_du_dernier_pdf_se_vide_et_se_recree() {
        let d = std::env::temp_dir().join(format!("booklibre-export-{}", std::process::id()));
        place_nette(&d).unwrap();
        std::fs::write(d.join("Corse.pdf"), b"%PDF").unwrap();
        place_nette(&d).unwrap();
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 0);
        std::fs::remove_dir_all(&d).unwrap();
    }
}
