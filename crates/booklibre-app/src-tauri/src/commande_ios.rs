//! Commander sur iPhone (i6) : les gestes du comptoir (`commande.rs`) sont les
//! mêmes que sur ordinateur. Ce module y ajoute ce que le système impose.
//!
//! iOS met l'app en pause quand on la quitte, et recharge parfois la page
//! pendant que le Rust continue : la préparation tient derrière un verrou avec
//! le jeton de la page qui l'a lancée, et un second envoi attend la fin du
//! premier au lieu d'être refusé.

use booklibre_core::livres::Finition;
use booklibre_photos_ios::PhotosIos;
use tauri::{async_runtime::Mutex, AppHandle, Emitter, Manager};

use crate::{export_ios::eveil, AppState};

/// Ce qu'un geste du comptoir a rendu, sous le jeton de sa page.
struct Rendue {
    jeton: String,
    resultat: Result<serde_json::Value, String>,
}

static PREPARATION: Mutex<Option<Rendue>> = Mutex::const_new(None);
static ENVOI: Mutex<()> = Mutex::const_new(());
/// La commande créée depuis cette préparation, sous le même jeton.
static CREATION: Mutex<Option<Rendue>> = Mutex::const_new(None);

/// Prépare le PDF de cette reliure, écran allumé.
#[tauri::command]
pub async fn preparer_iphone(
    app: AppHandle,
    jeton: String,
    titre: String,
    finition: Finition,
) -> Result<serde_json::Value, String> {
    let mut place = PREPARATION
        .try_lock()
        .map_err(|_| "une préparation est déjà en cours".to_string())?;
    // Une préparation vide le dossier de la précédente : jamais sous un envoi.
    let _envoi = ENVOI.try_lock().map_err(|_| "envoi_en_cours".to_string())?;
    *place = None;
    eveil(&app, true).await;
    let resultat =
        crate::preparer_pour_commande(app.clone(), titre, finition, app.state::<AppState>())
            .await
            .and_then(|p| serde_json::to_value(p).map_err(|e| e.to_string()));
    eveil(&app, false).await;
    *place = Some(Rendue {
        jeton,
        resultat: resultat.clone(),
    });
    resultat
}

/// La préparation d'une page que le système a rechargée : attend sa fin,
/// `None` quand ce jeton n'a plus rien à rendre.
#[tauri::command]
pub async fn preparer_iphone_reprendre(jeton: String) -> Result<Option<serde_json::Value>, String> {
    match PREPARATION.lock().await.as_ref() {
        Some(p) if p.jeton == jeton => p.resultat.clone().map(Some),
        _ => Ok(None),
    }
}

/// Crée la commande du livre préparé sous `jeton`. Une préparation ne fait
/// qu'une commande : redemandée, la même revient, sans second appel au relais.
#[tauri::command]
pub async fn creer_iphone(
    app: AppHandle,
    jeton: String,
    pays: String,
    langue: String,
    dos: String,
    acquitte: bool,
) -> Result<serde_json::Value, String> {
    let mut place = CREATION.lock().await;
    if let Some(Rendue {
        jeton: deja,
        resultat: Ok(vue),
    }) = place.as_ref()
    {
        if *deja == jeton {
            return Ok(vue.clone());
        }
    }
    let resultat = crate::relais_creer(
        app.clone(),
        app.state::<AppState>(),
        pays,
        langue,
        dos,
        acquitte,
    )
    .await
    .and_then(|c| serde_json::to_value(c).map_err(|e| e.to_string()));
    *place = Some(Rendue {
        jeton,
        resultat: resultat.clone(),
    });
    resultat
}

/// La création d'une page que le système a rechargée : attend sa réponse,
/// `None` quand rien n'a été demandé sous ce jeton.
#[tauri::command]
pub async fn creer_iphone_reprendre(jeton: String) -> Result<Option<serde_json::Value>, String> {
    match CREATION.lock().await.as_ref() {
        Some(c) if c.jeton == jeton => c.resultat.clone().map(Some),
        _ => Ok(None),
    }
}

/// Envoie le PDF de la commande `id`, écran allumé. Appelé pendant un envoi, il
/// l'attend : le comptoir répond alors que le fichier est déjà arrivé.
#[tauri::command]
pub async fn envoyer_iphone(app: AppHandle, id: String) -> Result<(), String> {
    let _tenu = ENVOI.lock().await;
    eveil(&app, true).await;
    let resultat = crate::relais_envoyer(app.clone(), id).await;
    eveil(&app, false).await;
    resultat
}

/// Le mode du relais compilé, pour dire un essai avant la première commande.
#[tauri::command]
pub fn relais_mode() -> Option<booklibre_core::relais::Mode> {
    booklibre_core::relais::RELAIS_MODE
}

/// Montre la page de paiement dans l'app et attend qu'on la referme. Appelé
/// hors du fil principal, par le comptoir. `paiement:ferme` prévient une page
/// que le système aurait rechargée entre-temps.
pub fn page_de_paiement(app: &AppHandle, url: &str) -> Result<(), String> {
    let ouverte =
        tauri::async_runtime::block_on(app.state::<PhotosIos<tauri::Wry>>().paiement(url));
    let _ = app.emit("paiement:ferme", ());
    ouverte
}
