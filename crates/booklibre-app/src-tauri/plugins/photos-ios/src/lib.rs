//! Le sélecteur de photos de l'iPhone, côté Rust (i3).
//!
//! Le Swift (`ios/Sources`) montre le sélecteur du système et copie les
//! originaux dans le dossier d'attente qu'on lui donne ; il ne nomme rien, ne
//! range rien, ne lit aucune date. C'est `booklibre_core::arrivage` qui en
//! fait un dossier d'album.
//!
//! **Aucun accès à la photothèque** : `PHPickerViewController` tourne hors du
//! processus et ne rend que ce qui est choisi. Pas de
//! `NSPhotoLibraryUsageDescription`, pas de question posée à la personne.
#![cfg(target_os = "ios")]

use serde::{Deserialize, Serialize};
use tauri::{
    ipc::Channel,
    plugin::{Builder, PluginHandle, TauriPlugin},
    Manager, Runtime,
};

tauri::ios_plugin_binding!(init_plugin_photos_ios);

/// D'où viennent les photos.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    Phototheque,
    /// L'app Fichiers : des images, ou des dossiers d'images.
    Fichiers,
}

#[derive(Serialize)]
struct Demande<'a> {
    source: Source,
    /// Un dossier vide, où le Swift écrit.
    attente: &'a str,
    progres: Channel<Progres>,
}

/// Où en est la copie.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Progres {
    pub fait: usize,
    pub total: usize,
}

#[derive(Debug, Deserialize)]
pub struct Copiee {
    pub chemin: String,
    pub nom: String,
}

#[derive(Debug, Deserialize)]
pub struct Echec {
    pub nom: String,
    pub motif: String,
}

/// Ce que le sélecteur a rendu, dans l'ordre du choix.
#[derive(Debug, Deserialize)]
pub struct Choix {
    /// Le sélecteur refermé sans choisir, ou la copie annulée.
    pub annule: bool,
    pub photos: Vec<Copiee>,
    pub echecs: Vec<Echec>,
}

#[derive(Serialize)]
struct BarreEtat {
    cachee: bool,
}

#[derive(Deserialize)]
struct Reseau {
    wifi: bool,
}

#[derive(Serialize)]
struct Orientation {
    libre: bool,
}

#[derive(Serialize)]
struct Partage<'a> {
    fichier: &'a str,
}

#[derive(Deserialize)]
struct Parti {
    parti: bool,
}

#[derive(Serialize)]
struct Eveil {
    garde: bool,
}

#[derive(Serialize)]
struct Page<'a> {
    url: &'a str,
}

pub struct PhotosIos<R: Runtime>(PluginHandle<R>);

impl<R: Runtime> PhotosIos<R> {
    /// Montre le sélecteur, attend le choix et la copie.
    pub async fn choisir(
        &self,
        source: Source,
        attente: &str,
        progres: Channel<Progres>,
    ) -> Result<Choix, String> {
        self.0
            .run_mobile_plugin_async(
                "choisir",
                Demande {
                    source,
                    attente,
                    progres,
                },
            )
            .await
            .map_err(|e| e.to_string())
    }

    /// Cache ou rend la barre d'état du système (le feuilletage couché).
    pub async fn barre_etat(&self, cachee: bool) -> Result<(), String> {
        self.0
            .run_mobile_plugin_async("barreEtat", BarreEtat { cachee })
            .await
            .map_err(|e| e.to_string())
    }

    /// Laisse tourner l'écran (le feuilletage), ou le ramène debout.
    pub async fn orientation(&self, libre: bool) -> Result<(), String> {
        self.0
            .run_mobile_plugin_async("orientation", Orientation { libre })
            .await
            .map_err(|e| e.to_string())
    }

    /// Montre la feuille de partage du système ; vrai quand le fichier est
    /// parti, faux quand la feuille s'est refermée.
    pub async fn partager(&self, fichier: &str) -> Result<bool, String> {
        self.0
            .run_mobile_plugin_async::<Parti>("partager", Partage { fichier })
            .await
            .map(|p| p.parti)
            .map_err(|e| e.to_string())
    }

    /// Montre la page de paiement par-dessus l'app ; rend la main quand la
    /// personne la referme.
    pub async fn paiement(&self, url: &str) -> Result<(), String> {
        self.0
            .run_mobile_plugin_async("paiement", Page { url })
            .await
            .map_err(|e| e.to_string())
    }

    /// Garde l'écran allumé et demande un sursis en arrière-plan, ou rend les
    /// deux.
    pub async fn eveil(&self, garde: bool) -> Result<(), String> {
        self.0
            .run_mobile_plugin_async("eveil", Eveil { garde })
            .await
            .map_err(|e| e.to_string())
    }

    /// Le réseau du moment passe-t-il par le Wi-Fi ou un câble ?
    pub async fn en_wifi(&self) -> Result<bool, String> {
        self.0
            .run_mobile_plugin_async::<Reseau>("reseau", ())
            .await
            .map(|r| r.wifi)
            .map_err(|e| e.to_string())
    }

    /// Arrête la copie en cours ; `choisir` rend alors `annule`.
    pub async fn annuler(&self) -> Result<(), String> {
        self.0
            .run_mobile_plugin_async("annuler", ())
            .await
            .map_err(|e| e.to_string())
    }
}

pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("photos-ios")
        .setup(|app, api| {
            let handle = api.register_ios_plugin(init_plugin_photos_ios)?;
            app.manage(PhotosIos(handle));
            Ok(())
        })
        .build()
}
