//! La liste d'albums de l'iPhone (i4a) : ce qu'une ligne dit, et ce qu'une
//! suppression emporte. Rien ici n'ouvre une photo ni n'écrit dans un album.

use serde::Serialize;
use std::fs;
use std::io;
use std::path::Path;
use std::time::UNIX_EPOCH;

/// Une ligne de l'accueil. Un `album.json` illisible garde la sienne, avec sa
/// raison : c'est un album qu'on veut pouvoir supprimer.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Ligne {
    /// Le nom du dossier dans `albums`, seule poignée que la fenêtre renvoie.
    pub id: String,
    pub dossier: String,
    pub titre: String,
    /// Le format fini, en millimètres.
    pub format: Option<[f64; 2]>,
    pub pages: usize,
    /// Les photos placées, chacune une fois.
    pub photos: usize,
    /// Le fond de la couverture, à montrer le temps que son rendu arrive.
    pub fond: Option<String>,
    /// Dernière écriture d'`album.json`, en secondes.
    pub modifie: u64,
    /// La photo de couverture a sa vignette. Elle peut arriver sans qu'`album.json`
    /// change, et la première change alors avec elle.
    pub vignette: bool,
    pub probleme: Option<String>,
}

fn ligne(dir: &Path) -> Option<Ligne> {
    let json = dir.join("album.json");
    let meta = fs::metadata(&json).ok()?;
    let id = dir.file_name()?.to_str()?.to_string();
    let mut l = Ligne {
        titre: id.clone(),
        id,
        dossier: dir.to_string_lossy().into_owned(),
        format: None,
        pages: 0,
        photos: 0,
        fond: None,
        modifie: meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_secs()),
        vignette: false,
        probleme: None,
    };
    match crate::portable::lire_fichier(&json) {
        Ok(a) => {
            let titre = a
                .cover
                .as_ref()
                .map(|c| c.title.trim())
                .filter(|t| !t.is_empty())
                .unwrap_or(a.title.trim());
            // Vide, il reste vide : l'écran a sa phrase, le nom du dossier n'en est pas une.
            l.titre = titre.to_string();
            l.format = Some([a.trim_mm.w, a.trim_mm.h]);
            l.pages = 2 * a.spreads.len();
            l.photos = crate::carte::sources_placees(&a).len();
            l.fond = a.cover.as_ref().and_then(|c| c.fond.clone());
            l.vignette = a
                .cover
                .as_ref()
                .and_then(|c| c.photo.as_ref())
                .is_some_and(|slot| crate::build::vignette_de(dir, &a, slot).is_some());
        }
        Err(e) => l.probleme = Some(format!("{e:#}")),
    }
    Some(l)
}

/// Les albums de `albums`, le dernier modifié d'abord. Un dossier sans
/// `album.json` n'est pas un album.
pub fn lister(albums: &Path) -> Vec<Ligne> {
    let mut lignes: Vec<Ligne> = fs::read_dir(albums)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .filter(|e| !e.file_name().to_string_lossy().starts_with('.'))
        .filter_map(|e| ligne(&e.path()))
        .collect();
    lignes.sort_by(|a, b| b.modifie.cmp(&a.modifie).then_with(|| a.id.cmp(&b.id)));
    lignes
}

/// Ce que la confirmation dit avant de supprimer.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Effacement {
    /// Les copies de photos qui partent avec l'album ; zéro si elles restent.
    pub copies: usize,
    /// Ce que la suppression rend, album et copies compris.
    pub octets: u64,
    /// Les autres albums rangés dans son dossier : au-dessus de zéro, la
    /// suppression est refusée.
    pub dedans: usize,
}

/// Mesure ce que [`crate::arrivage::supprimer`] effacerait, sans rien ôter. Un
/// sous-dossier illisible est une erreur : il peut cacher un autre album.
pub fn effacement(base: &Path, albums: &Path, album: &Path) -> io::Result<Effacement> {
    let copies = crate::arrivage::copies_de(base, albums, album);
    let des_copies = copies
        .map(|d| crate::arrivage::copies_rangees(&d))
        .unwrap_or_default();
    let poids = |f: &std::path::PathBuf| fs::metadata(f).map_or(0, |m| m.len());
    Ok(Effacement {
        copies: des_copies.len(),
        octets: peser(album) + des_copies.iter().map(poids).sum::<u64>(),
        dedans: crate::arrivage::albums_dedans(album)?,
    })
}

/// Tous les octets d'un dossier.
fn peser(dir: &Path) -> u64 {
    walkdir::WalkDir::new(dir)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_file())
        .filter_map(|e| e.metadata().ok())
        .map(|m| m.len())
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_liste_garde_l_album_illisible_et_ignore_le_reste() {
        let base = std::env::temp_dir().join(format!("booklibre-accueil-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let albums = base.join("Albums");
        let photos = base.join("Photos/2024-07");
        for d in ["bon", "casse", "vide", ".cache"] {
            fs::create_dir_all(albums.join(d)).unwrap();
        }
        fs::create_dir_all(&photos).unwrap();
        fs::write(photos.join("0001-a.jpg"), [0; 10]).unwrap();
        fs::write(photos.join("0002-b.JPG"), [0; 10]).unwrap();
        fs::write(photos.join("notes.json"), "{}").unwrap();
        crate::arrivage::noter_copies(&photos, [("0001-a.jpg", 10), ("0002-b.JPG", 10)]).unwrap();

        let mut a: serde_json::Value =
            serde_json::from_str(include_str!("../../booklibre-app/src/scene.album.json")).unwrap();
        a["cover"] = serde_json::json!({ "title": "Corse", "fond": "#204060" });
        a["root"] = serde_json::json!(photos);
        fs::write(albums.join("bon/album.json"), a.to_string()).unwrap();
        fs::write(albums.join("casse/album.json"), "{").unwrap();

        let avant = fs::read(albums.join("bon/album.json")).unwrap();
        let l = lister(&albums);
        assert_eq!(l.len(), 2, "{l:?}");
        let bon = l.iter().find(|l| l.id == "bon").unwrap();
        assert_eq!(bon.titre, "Corse");
        assert_eq!(bon.fond.as_deref(), Some("#204060"));
        assert_eq!(bon.pages, 2 * a["spreads"].as_array().unwrap().len());
        assert!(bon.photos > 0 && bon.format.is_some() && bon.probleme.is_none());
        let casse = l.iter().find(|l| l.id == "casse").unwrap();
        assert_eq!(casse.titre, "casse");
        assert!(casse.probleme.is_some());
        let mut sans = a.clone();
        sans["title"] = "".into();
        sans["cover"]["title"] = " ".into();
        let ailleurs = base.join("Sans titre");
        fs::create_dir_all(ailleurs.join("x")).unwrap();
        fs::write(ailleurs.join("x/album.json"), sans.to_string()).unwrap();
        assert_eq!(lister(&ailleurs)[0].titre, "");
        assert_eq!(fs::read(albums.join("bon/album.json")).unwrap(), avant);
        assert_eq!(fs::read_dir(albums.join("bon")).unwrap().count(), 1);

        let e = effacement(&base.join("Photos"), &albums, &albums.join("bon")).unwrap();
        // L'album illisible ne dit pas où sont ses photos : les copies restent.
        assert_eq!(e.copies, 0);
        fs::remove_dir_all(albums.join("casse")).unwrap();
        let e = effacement(&base.join("Photos"), &albums, &albums.join("bon")).unwrap();
        assert_eq!(e.copies, 2);
        assert_eq!(e.octets, avant.len() as u64 + 20);
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn la_ligne_dit_quand_la_vignette_de_la_couverture_arrive() {
        let base = std::env::temp_dir().join(format!("booklibre-premiere-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let album = base.join("a");
        fs::create_dir_all(album.join(".cache/thumbs")).unwrap();
        let mut a: serde_json::Value =
            serde_json::from_str(include_str!("../../booklibre-app/src/scene.album.json")).unwrap();
        a["cover"] = serde_json::json!({
            "title": "Corse",
            "photo": { "src": "a.jpg", "focal": [0.5, 0.5], "zoom": 1.0 },
        });
        fs::write(album.join("album.json"), a.to_string()).unwrap();
        assert!(!lister(&base)[0].vignette);
        image::RgbImage::new(8, 6)
            .save(album.join(".cache/thumbs/v.jpg"))
            .unwrap();
        fs::write(album.join("thumbs.json"), r#"{"a.jpg":"v.jpg"}"#).unwrap();
        assert!(lister(&base)[0].vignette);
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn sans_dossier_la_liste_est_vide() {
        assert!(lister(Path::new("/n/existe/pas")).is_empty());
    }
}
