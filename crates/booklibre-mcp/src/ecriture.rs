//! Le chemin unique de toute écriture (décision 8).
//!
//! Avant : l'album n'est pas ouvert dans l'app (`ouvert`), il est migré si
//! besoin, et l'`album.json` courant est copié dans
//! `.booklibre-mcp/avant-<horodatage>.json`, les vingt derniers gardés.
//! Pendant : l'écriture de l'app quand elle n'élague pas
//! (`enregistrer(…, elaguer = false)`) : la face du livre réparée, puis
//! `album.json` écrit à côté et renommé. `undo` remet la dernière copie.

use booklibre_core::model::Album;
use std::path::{Path, PathBuf};

/// Le dossier de l'historique, dans le dossier de l'album.
pub const HISTORIQUE: &str = ".booklibre-mcp";
/// Combien de copies l'historique garde.
pub const GARDER: usize = 20;

/// Le refus d'un album ouvert dans l'app, en clair.
pub fn verifier_libre(dir: &Path) -> Result<(), String> {
    match booklibre_core::ouvert::ouvert_ailleurs(dir) {
        None => Ok(()),
        Some(m) => Err(format!(
            "album open in Booklibre (process {}): close it there, or work on a copy. \
             (album ouvert dans Booklibre, fermez-le ou travaillez sur une copie)",
            m.pid
        )),
    }
}

/// L'album tel que le disque le porte. Un schéma plus récent que ce build
/// se refuse : le relire lui ferait perdre ce que ce build ne connaît pas.
pub fn lire(dir: &Path) -> Result<Album, String> {
    let f = dir.join("album.json");
    let texte = std::fs::read_to_string(&f).map_err(|e| format!("{}: {e}", f.display()))?;
    let brut: serde_json::Value =
        serde_json::from_str(&texte).map_err(|e| format!("album.json unreadable: {e}"))?;
    if let Some(v) = brut.get("version").and_then(|v| v.as_u64()) {
        if v > booklibre_core::model::SCHEMA as u64 {
            return Err(format!(
                "album.json is schema {v}, this server reads up to {}: update booklibre-mcp",
                booklibre_core::model::SCHEMA
            ));
        }
    }
    serde_json::from_value(brut).map_err(|e| format!("album.json unreadable: {e}"))
}

/// Tout ce qui précède une écriture, sauf la copie : libre, migré, relu.
pub fn preparer(dir: &Path) -> Result<Album, String> {
    verifier_libre(dir)?;
    booklibre_core::build::migrate_album_folder(dir).map_err(|e| format!("{e:#}"))?;
    lire(dir)
}

/// Copie l'`album.json` courant dans l'historique et n'en garde que
/// [`GARDER`].
pub fn instantane(dir: &Path) -> Result<(), String> {
    let hist = dir.join(HISTORIQUE);
    std::fs::create_dir_all(&hist).map_err(|e| format!("{}: {e}", hist.display()))?;
    let stamp = booklibre_core::chrono::Local::now()
        .format("%Y%m%dT%H%M%S%.9f")
        .to_string();
    let mut cible = hist.join(format!("avant-{stamp}.json"));
    let mut n = 1;
    while cible.exists() {
        cible = hist.join(format!("avant-{stamp}-{n:03}.json"));
        n += 1;
    }
    std::fs::copy(dir.join("album.json"), &cible)
        .map_err(|e| format!("copy to {}: {e}", cible.display()))?;
    let copies = copies(dir);
    if copies.len() > GARDER {
        for vieille in &copies[..copies.len() - GARDER] {
            let _ = std::fs::remove_file(vieille);
        }
    }
    Ok(())
}

/// Les copies de l'historique, de la plus ancienne à la plus récente : leur
/// nom porte l'horodatage, l'ordre des noms est celui du temps.
pub fn copies(dir: &Path) -> Vec<PathBuf> {
    let Ok(lecture) = std::fs::read_dir(dir.join(HISTORIQUE)) else {
        return Vec::new();
    };
    let mut v: Vec<PathBuf> = lecture
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("avant-") && n.ends_with(".json"))
        })
        .collect();
    v.sort();
    v
}

/// L'écriture de l'app sans élagage : la face réparée, l'album écrit.
pub fn enregistrer(dir: &Path, album: &Album) -> Result<(), String> {
    if let Err(e) = booklibre_core::font::reparer_la_face(dir, album.police.as_ref()) {
        eprintln!("réparation de la police : {e}");
    }
    booklibre_core::build::write_album_json(dir, album)
        .map(|_| ())
        .map_err(|e| format!("{e:#}"))
}

/// Une retouche : l'album préparé, changé par `geste`, puis écrit après sa
/// copie. Un geste qui ne change rien n'écrit rien et ne pose aucune copie.
pub fn retoucher<T>(
    dir: &Path,
    geste: impl FnOnce(&mut Album) -> Result<T, String>,
) -> Result<(T, bool), String> {
    let avant = preparer(dir)?;
    let mut album = avant.clone();
    let r = geste(&mut album)?;
    let change = serde_json::to_value(&album).ok() != serde_json::to_value(&avant).ok();
    if change {
        instantane(dir)?;
        enregistrer(dir, &album)?;
    }
    Ok((r, change))
}

/// Remet la dernière copie et la retire de l'historique.
pub fn annuler(dir: &Path) -> Result<PathBuf, String> {
    verifier_libre(dir)?;
    let derniere = copies(dir)
        .pop()
        .ok_or("nothing to undo: no history for this album")?;
    let texte =
        std::fs::read_to_string(&derniere).map_err(|e| format!("{}: {e}", derniere.display()))?;
    let album: Album =
        serde_json::from_str(&texte).map_err(|e| format!("{}: {e}", derniere.display()))?;
    enregistrer(dir, &album)?;
    std::fs::remove_file(&derniere).map_err(|e| format!("{}: {e}", derniere.display()))?;
    Ok(derniere)
}
