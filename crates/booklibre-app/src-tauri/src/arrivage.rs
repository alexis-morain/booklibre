//! Choisir des photos sur l'iPhone (i3) : le sélecteur du système, la copie,
//! le rangement dans `Documents/Photos`. Tout ce qui décide est dans
//! `booklibre_core::arrivage` ; ici, l'ordre des étapes et les commandes.

use booklibre_core::arrivage::{self, Arrivage, Arrivee, Echec};
use booklibre_core::maison;
use booklibre_photos_ios::{PhotosIos, Progres, Source};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{ipc::Channel, AppHandle, Emitter, Manager};

/// Un choix à la fois : le second effacerait l'attente du premier.
static OCCUPE: AtomicBool = AtomicBool::new(false);

struct Tenu;
impl Drop for Tenu {
    fn drop(&mut self) {
        OCCUPE.store(false, Ordering::Release);
    }
}

fn dossiers() -> Result<(PathBuf, PathBuf), String> {
    let photos = maison::dossier_des_photos().ok_or("dossier des photos introuvable")?;
    let albums = maison::dossiers_des_albums()
        .into_iter()
        .next()
        .ok_or("dossier des albums introuvable")?;
    Ok((photos, albums))
}

/// Ce que l'écran reçoit d'un choix.
#[derive(serde::Serialize)]
pub struct Reponse {
    /// `None` : rien n'est choisi, ou rien n'a pu être copié.
    arrivage: Option<Arrivage>,
    /// Les photos perdues, dites même quand il n'en reste aucune.
    echecs: Vec<Echec>,
}

/// Montre le sélecteur (`phototheque` ou `fichiers`), copie les originaux et
/// les range. Émet `arrivage:progres` (`{fait, total}`) pendant la copie.
#[tauri::command]
pub async fn arrivage_choisir(
    source: Source,
    langue: String,
    app: AppHandle,
) -> Result<Reponse, String> {
    if OCCUPE.swap(true, Ordering::Acquire) {
        return Err("un choix de photos est déjà en cours".into());
    }
    let _tenu = Tenu;
    let langue = crate::langue_de(&langue)?;
    let (photos, albums) = dossiers()?;
    // Le dossier temporaire du conteneur : même volume que `Documents/`, donc
    // ranger est un renommage. Vidé d'abord de ce qu'un arrêt y aurait laissé.
    let attente = std::env::temp_dir().join("arrivage");
    let _ = std::fs::remove_dir_all(&attente);
    std::fs::create_dir_all(&attente).map_err(|e| e.to_string())?;

    let emetteur = app.clone();
    let progres = Channel::<Progres>::new(move |corps| {
        if let Ok(p) = corps.deserialize::<Progres>() {
            let _ = emetteur.emit("arrivage:progres", p);
        }
        Ok(())
    });
    let choix = app
        .state::<PhotosIos<tauri::Wry>>()
        .choisir(source, &attente.to_string_lossy(), progres)
        .await;
    let rangement = match choix {
        Err(e) => Err(e),
        Ok(c) if c.annule => Ok((None, Vec::new())),
        Ok(c) => {
            let arrivees: Vec<Arrivee> = c
                .photos
                .into_iter()
                .map(|p| Arrivee {
                    chemin: p.chemin.into(),
                    nom: p.nom,
                })
                .collect();
            let echecs = c
                .echecs
                .into_iter()
                .map(|e| Echec {
                    nom: e.nom,
                    motif: e.motif,
                })
                .collect();
            tauri::async_runtime::spawn_blocking(move || {
                // Un nouveau choix : ceux d'avant restés sans album s'effacent.
                arrivage::balayer(&photos, &albums);
                arrivage::ranger(&photos, &arrivees, echecs, langue)
            })
            .await
            .map_err(|e| e.to_string())
            .and_then(|r| r.map_err(|e| e.to_string()))
        }
    };
    let _ = std::fs::remove_dir_all(&attente);
    let (arrivage, echecs) = rangement.inspect_err(|e| {
        booklibre_core::log::line(&format!("choix de photos en échec : {e}"));
    })?;
    if let Some(a) = &arrivage {
        booklibre_core::log::line(&format!(
            "{} photo(s) copiée(s), {} datée(s), {} en échec",
            a.photos,
            a.datees,
            echecs.len()
        ));
    }
    Ok(Reponse { arrivage, echecs })
}

/// Arrête la copie en cours.
#[tauri::command]
pub async fn arrivage_annuler(app: AppHandle) -> Result<(), String> {
    app.state::<PhotosIos<tauri::Wry>>().annuler().await
}

/// La personne renonce avant de composer : les photos copiées s'effacent.
/// Celles de la photothèque ne bougent pas.
#[tauri::command]
pub async fn arrivage_abandonner(dossier: String) -> Result<bool, String> {
    let (photos, albums) = dossiers()?;
    tauri::async_runtime::spawn_blocking(move || {
        arrivage::abandonner(&photos, &albums, Path::new(&dossier))
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}
