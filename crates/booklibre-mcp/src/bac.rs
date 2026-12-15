//! Ce que le bac à sable du Mac App Store demande au serveur (I-s4).
//!
//! Lancée avec `--mcp`, l'app du Store sert le MCP **sous son bac à sable** :
//! même exécutable signé, donc même conteneur et mêmes droits que la fenêtre.
//! Les albums vivent dans le conteneur et se lisent tels quels ; le dossier de
//! photos d'un album, lui, est hors du conteneur, et ne s'ouvre que par le
//! marque-page de sécurité que l'app a posé à côté d'`album.json`
//! (`root.bookmark`, portée app). Le serveur ne sait pas parler à Foundation :
//! c'est l'app qui lui prête [`BacASable`] au démarrage, et le serveur décide
//! seul quand s'en servir.
//!
//! Ce que le bac à sable refuse, il le refuse : un dossier que la personne
//! n'a jamais ouvert dans Booklibre ne se lit pas, et le serveur le dit avec
//! la marche à suivre, au lieu d'un « Operation not permitted ».

use std::path::Path;

/// Les deux gestes du bac à sable que seule l'app sait faire.
pub trait BacASable: Send + Sync {
    /// Ouvre l'accès au dossier de photos de l'album `album` (le dossier
    /// d'`album.json`) par son marque-page, et le garde ouvert jusqu'à la fin
    /// du processus. Faux sans marque-page, ou s'il ne se résout plus.
    fn ouvrir_photos(&self, album: &Path) -> bool;
    /// Écrit le marque-page du dossier `photos` à côté de l'album `album`.
    /// L'accès à `photos` doit être ouvert à cet instant.
    fn marquer(&self, album: &Path, photos: &Path) -> Result<(), String>;
}

/// Un dossier se lit-il ? Sous bac à sable, `stat` peut répondre pour un
/// dossier dont la lecture est refusée : c'est la lecture qui compte.
pub fn lisible(dir: &Path) -> bool {
    std::fs::read_dir(dir).is_ok()
}

/// Le message d'un dossier de photos que l'édition App Store ne peut pas lire.
pub fn phrase_dossier_ferme(dossier: &str) -> String {
    format!(
        "{dossier}: the App Store edition of Booklibre can only read a photo folder \
         you have chosen in the app (or one inside your Pictures folder). Open Booklibre, \
         make an album from this folder (New album), then ask again: that album is then \
         listed by list_albums."
    )
}

/// Le message d'un album dont le dossier de photos ne s'ouvre plus.
pub fn phrase_photos_fermees(racine: &str) -> String {
    format!(
        "the photos of this album ({racine}) cannot be reached: the App Store edition of \
         Booklibre reads them only through the access the app was given. Open this album \
         in Booklibre once (it asks you to locate the folder if it moved), then ask again."
    )
}
