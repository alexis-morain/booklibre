//! Choisir des photos sur l'iPhone (i3) : le sélecteur du système, la copie,
//! le rangement dans `Documents/Photos`. Tout ce qui décide est dans
//! `booklibre_core::arrivage` ; ici, l'ordre des étapes et les commandes.

use booklibre_core::arrivage::{self, Arrivage, Arrivee, Echec};
use booklibre_core::maison;
use booklibre_photos_ios::{PhotosIos, Progres, Source};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use tauri::{async_runtime::Mutex, ipc::Channel, AppHandle, Emitter, Manager};

// iOS peut tuer la page et la recharger pendant que le Rust, lui, continue.
// Ces deux verrous disent à la page revenue ce qui court encore : elle les
// attend, puis lit le résultat que la page morte n'a pas reçu.

/// Un choix à la fois. Dedans, le jeton du dernier et sa réponse : elle y
/// reste, car une page qui l'attendait a pu mourir elle aussi.
static CHOIX: Mutex<Option<(String, Result<Reponse, String>)>> = Mutex::const_new(None);

/// Tenu pendant une composition ou une recomposition : rien n'efface alors de dossier de photos.
pub static COMPOSITION: Mutex<()> = Mutex::const_new(());

/// Pourquoi la dernière recomposition a échoué : la page qui l'attendait a pu
/// mourir, et rouvrir l'album d'avant sans un mot passerait pour une réussite.
static ECHEC: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

pub fn echec_de_recomposition(raison: Option<String>) {
    *ECHEC.lock().unwrap() = raison;
}

/// Chaque choix a son dossier d'attente : une copie annulée qui finit en
/// retard n'écrit pas dans celui du suivant.
static NUMERO: AtomicU32 = AtomicU32::new(0);

/// Les photos, puis les albums.
pub fn dossiers() -> Result<(PathBuf, PathBuf), String> {
    let photos = maison::dossier_des_photos().ok_or("dossier des photos introuvable")?;
    let albums = maison::dossiers_des_albums()
        .into_iter()
        .next()
        .ok_or("dossier des albums introuvable")?;
    Ok((photos, albums))
}

/// Ce que l'écran reçoit d'un choix.
#[derive(Clone, serde::Serialize)]
pub struct Reponse {
    /// La personne a refermé le sélecteur, ou arrêté la copie.
    annule: bool,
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
    jeton: String,
    app: AppHandle,
) -> Result<Reponse, String> {
    let mut dernier = CHOIX
        .try_lock()
        .map_err(|_| "un choix de photos est déjà en cours")?;
    *dernier = None;
    let r = choisir(source, langue, app).await;
    *dernier = Some((jeton, r.clone()));
    r
}

/// La suite d'un choix lancé par une page qu'iOS a rechargée : attend qu'il
/// finisse, et rend sa réponse. Un autre jeton : ce choix-là n'est jamais
/// parti, il compte pour annulé.
#[tauri::command]
pub async fn arrivage_reprendre(jeton: String) -> Result<Reponse, String> {
    match &*CHOIX.lock().await {
        Some((j, r)) if *j == jeton => r.clone(),
        _ => Ok(Reponse {
            annule: true,
            arrivage: None,
            echecs: Vec::new(),
        }),
    }
}

/// Attend la fin de la composition ou de la recomposition qu'une page
/// rechargée par iOS avait lancée. Rend la main aussitôt s'il n'y en a pas,
/// avec la raison d'une recomposition qui a échoué, dite une seule fois.
#[tauri::command]
pub async fn composition_attendre() -> Result<Option<String>, String> {
    let _finie = COMPOSITION.lock().await;
    Ok(ECHEC.lock().unwrap().take())
}

async fn choisir(source: Source, langue: String, app: AppHandle) -> Result<Reponse, String> {
    let langue = crate::langue_de(&langue)?;
    let (photos, albums) = dossiers()?;
    // Le dossier temporaire du conteneur : même volume que `Documents/`, donc
    // ranger est un renommage. Vidé d'abord de ce qu'un arrêt y aurait laissé.
    let attentes = std::env::temp_dir().join("arrivage");
    let _ = std::fs::remove_dir_all(&attentes);
    let attente = attentes.join(NUMERO.fetch_add(1, Ordering::Relaxed).to_string());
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
    let annule = matches!(&choix, Ok(c) if c.annule);
    let rangement = match choix {
        Err(e) => Err(e),
        Ok(_) if annule => Ok((None, Vec::new())),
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
            // Un nouveau choix : ceux d'avant restés sans album s'effacent,
            // sauf pendant une composition, dont le dossier n'a pas encore le sien.
            let libre = COMPOSITION.try_lock().ok();
            tauri::async_runtime::spawn_blocking(move || {
                if libre.is_some() {
                    arrivage::balayer(&photos, &albums);
                }
                drop(libre);
                arrivage::ranger(&photos, &arrivees, echecs, langue)
            })
            .await
            .map_err(|e| e.to_string())
            .and_then(|r| r.map_err(|e| e.to_string()))
        }
    };
    let _ = std::fs::remove_dir_all(&attentes);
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
    Ok(Reponse {
        annule,
        arrivage,
        echecs,
    })
}

/// Arrête la copie en cours.
#[tauri::command]
pub async fn arrivage_annuler(app: AppHandle) -> Result<(), String> {
    app.state::<PhotosIos<tauri::Wry>>().annuler().await
}

/// L'iPhone est-il en Wi-Fi (ou au câble) ? Faux aussi sans réseau.
pub async fn en_wifi(app: &AppHandle) -> Result<bool, String> {
    app.state::<PhotosIos<tauri::Wry>>().en_wifi().await
}

/// La barre d'état du système, cachée tant qu'on feuillette couché.
#[tauri::command]
pub async fn barre_etat(app: AppHandle, cachee: bool) -> Result<(), String> {
    app.state::<PhotosIos<tauri::Wry>>()
        .barre_etat(cachee)
        .await
}

/// L'écran tourne dans le feuilletage seulement ; ailleurs l'app reste debout.
#[tauri::command]
pub async fn orientation(app: AppHandle, libre: bool) -> Result<(), String> {
    app.state::<PhotosIos<tauri::Wry>>()
        .orientation(libre)
        .await
}

/// La personne renonce avant de composer : les photos copiées s'effacent.
/// Celles de la photothèque ne bougent pas.
#[tauri::command]
pub async fn arrivage_abandonner(dossier: String) -> Result<bool, String> {
    let (photos, albums) = dossiers()?;
    let _libre = COMPOSITION.lock().await;
    tauri::async_runtime::spawn_blocking(move || {
        arrivage::abandonner(&photos, &albums, Path::new(&dossier))
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}
