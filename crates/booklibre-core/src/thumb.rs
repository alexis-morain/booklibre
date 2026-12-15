//! Thumbnail cache. The whole pipeline works on bounded-size thumbnails;
//! originals are only reopened at render time, one at a time.

use anyhow::{Context, Result};
use image::DynamicImage;
use std::collections::hash_map::DefaultHasher;
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

pub const THUMB_SIZE: u32 = 1600;

/// The cache file a `thumbs.json` entry names, or `None` when the entry is
/// not a bare file name. `thumbs.json` is data from an album folder, and an
/// album folder is what people share: a value of `../../etc/passwd` used to
/// be joined as-is by six readers, none of which had the closed-set guard
/// the police file and the album id already have. A name is a name — no
/// separator, no `.`, no `..`, nothing empty — or it is nothing. And a link
/// that leads out of the album folder is not a thumbnail (`confinement`,
/// against the album folder, so a linked `.cache` is caught too): the
/// preview PDF, which can be shared, is made of these files.
pub fn chemin(dir: &Path, name: &str) -> Option<PathBuf> {
    if !nom_propre(name) {
        return None;
    }
    crate::confinement::dans(dir, &format!(".cache/thumbs/{name}")).ok()?;
    Some(dir.join(".cache").join("thumbs").join(name))
}

/// The cache folder, refused when `.cache` or `.cache/thumbs` is a link: an
/// album folder received from someone else could point it at any folder,
/// and pruning (`elaguer`) removes every file the index does not name.
fn dossier_du_cache(album_out: &Path) -> Result<PathBuf> {
    let cache = album_out.join(".cache");
    let dir = cache.join("thumbs");
    for d in [&cache, &dir] {
        if fs::symlink_metadata(d).is_ok_and(|m| m.file_type().is_symlink()) {
            anyhow::bail!(
                "cache de vignettes refusé : {} est un lien symbolique ; supprimez ce \
                 lien (le cache se refait seul à la prochaine composition)",
                d.display()
            );
        }
    }
    Ok(dir)
}

/// A bare file name: no separator, no `.` or `..`, nothing empty. The cache
/// and a travel's photo names use it; a photo `src`, which may sit in a
/// subfolder, goes through `confinement` instead.
pub fn nom_propre(name: &str) -> bool {
    !name.is_empty()
        && name != "."
        && name != ".."
        && !name.contains(['/', '\\'])
        && !name.contains('\0')
}

pub struct ThumbCache {
    dir: PathBuf,
}

impl ThumbCache {
    pub fn new(album_out: &Path) -> Result<Self> {
        let dir = dossier_du_cache(album_out)?;
        fs::create_dir_all(&dir)?;
        // Checked again once it exists: `create_dir_all` follows a link
        // planted between the check and the creation.
        dossier_du_cache(album_out)?;
        Ok(Self { dir })
    }

    fn key(path: &Path) -> String {
        let mut h = DefaultHasher::new();
        path.hash(&mut h);
        if let Ok(m) = fs::metadata(path) {
            m.len().hash(&mut h);
            if let Ok(t) = m.modified() {
                t.hash(&mut h);
            }
        }
        format!("{:016x}.jpg", h.finish())
    }

    pub fn path_for(&self, src: &Path) -> PathBuf {
        self.dir.join(Self::key(src))
    }

    /// Remove every cached file whose name is not in `gardes`, and say how
    /// many. The key above invalidates a thumbnail the moment its photo is
    /// touched — and never removed the old one: a photo edited, renamed or
    /// deleted orphaned its thumbnail for good, 227 Ko each, with no bound
    /// on age or size. `log.rs` caps its own file « so the log can never
    /// quietly eat the disk the way the thumbnail caches did » — this is
    /// that cache, finally pruned, right after the index that names what
    /// the album still uses has been written.
    pub fn elaguer(&self, gardes: &std::collections::BTreeSet<String>) -> Result<usize> {
        let mut retires = 0;
        for entree in fs::read_dir(&self.dir)? {
            let entree = entree?;
            let nom = entree.file_name().to_string_lossy().to_string();
            if gardes.contains(&nom) || !entree.file_type()?.is_file() {
                continue;
            }
            fs::remove_file(entree.path())?;
            retires += 1;
        }
        Ok(retires)
    }

    /// Returns the cached thumbnail, building it (orientation applied) if needed.
    pub fn get(&self, src: &Path, orientation: u32) -> Result<DynamicImage> {
        let cached = self.path_for(src);
        if cached.exists() {
            if let Ok(img) = image::open(&cached) {
                return Ok(img);
            }
        }
        // A RAW hands over the preview its camera rendered, never the
        // demosaic: everything up to the print reads this cache, and the
        // print asks for the sensor itself only when the preview falls
        // short of the resolution floor (`print.rs`).
        let (img, icc) = if crate::heic::is_raw(src) {
            crate::heic::apercu_vignette(src, THUMB_SIZE)
        } else {
            crate::heic::open_avec_profil(src)
        }
        .with_context(|| format!("decode {}", src.display()))?;
        let img = apply_orientation(img, orientation);
        // Downscale only: `thumbnail` would upscale a small photo to the
        // box, forging pixels the original never had and hiding its real
        // size from every reader. The thumbnail of a small photo is the
        // photo; a thumbnail under THUMB_SIZE is therefore always the
        // original's exact pixel count, which is what lets the editor warn
        // about resolution without reopening the file.
        let thumb = if img.width().max(img.height()) > THUMB_SIZE {
            img.thumbnail(THUMB_SIZE, THUMB_SIZE)
        } else {
            img
        };
        // The pixels are in the source's space, so the file names it: WebKit
        // manages the colour of a JPEG that declares a profile. Without one
        // (sRGB), this is the encoder `save_with_format` uses, byte for byte.
        let rgb = thumb.to_rgb8();
        let ecrire = || -> Result<()> {
            use image::ImageEncoder;
            use std::io::Write;
            let mut fichier = std::io::BufWriter::new(fs::File::create(&cached)?);
            let mut encodeur = image::codecs::jpeg::JpegEncoder::new(&mut fichier);
            if let Some(p) = &icc {
                encodeur.set_icc_profile(p.to_vec())?;
            }
            encodeur.write_image(
                &rgb,
                rgb.width(),
                rgb.height(),
                image::ExtendedColorType::Rgb8,
            )?;
            fichier.flush()?;
            Ok(())
        };
        ecrire().with_context(|| format!("write thumb for {}", src.display()))?;
        // Read it back instead of returning the in-memory version: JPEG is
        // lossy, and every later run analyses the encoded pixels. Without this
        // the first build and the next one produce different albums.
        image::open(&cached).with_context(|| format!("reread thumb for {}", src.display()))
    }
}

pub fn apply_orientation(img: DynamicImage, orientation: u32) -> DynamicImage {
    match orientation {
        2 => img.fliph(),
        3 => img.rotate180(),
        4 => img.flipv(),
        5 => img.rotate90().fliph(),
        6 => img.rotate90(),
        7 => img.rotate270().fliph(),
        8 => img.rotate270(),
        _ => img,
    }
}

#[cfg(test)]
mod tests_chemin {
    use super::*;

    /// A `thumbs.json` value is a file name or it is nothing: the six
    /// readers of the cache go through here, and here is the only place
    /// that knows what a name is.
    #[test]
    fn un_nom_de_vignette_est_un_nom_ou_rien() {
        let dir = Path::new("/albums/x");
        assert_eq!(
            chemin(dir, "0123456789abcdef.jpg"),
            Some(
                dir.join(".cache")
                    .join("thumbs")
                    .join("0123456789abcdef.jpg")
            )
        );
        for mauvais in [
            "../../../../etc/passwd",
            "a/b.jpg",
            "a\\b.jpg",
            "..",
            ".",
            "",
            "/etc/passwd",
            "a\0b",
        ] {
            assert!(chemin(dir, mauvais).is_none(), "{mauvais:?} a passé");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The cache keeps what the index names and nothing else: a stray file
    /// goes, a referenced one stays, a subfolder is left alone.
    #[test]
    fn le_cache_ne_garde_que_ce_que_l_index_nomme() {
        let dir = std::env::temp_dir().join(format!("booklibre-elague-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let cache = ThumbCache::new(&dir).unwrap();
        let racine = dir.join(".cache").join("thumbs");
        fs::write(racine.join("garde.jpg"), b"a").unwrap();
        fs::write(racine.join("orphelin.jpg"), b"b").unwrap();
        fs::write(racine.join("orphelin-2.jpg"), b"c").unwrap();
        fs::create_dir_all(racine.join("sous")).unwrap();
        let gardes = std::collections::BTreeSet::from(["garde.jpg".to_string()]);
        assert_eq!(cache.elaguer(&gardes).unwrap(), 2);
        assert!(racine.join("garde.jpg").is_file());
        assert!(!racine.join("orphelin.jpg").exists());
        assert!(racine.join("sous").is_dir());
        assert_eq!(
            cache.elaguer(&gardes).unwrap(),
            0,
            "rien à retirer la seconde fois"
        );
        fs::remove_dir_all(&dir).ok();
    }

    /// Une vignette est un nom, et ce nom ne mène pas hors du dossier de
    /// l'album par un lien : un dossier d'album reçu peut en porter un, et
    /// l'aperçu PDF (qui se partage) est fait de vignettes.
    #[cfg(unix)]
    #[test]
    fn une_vignette_qui_est_un_lien_sortant_est_refusee() {
        let base =
            std::env::temp_dir().join(format!("booklibre-vignette-lien-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let dir = base.join("album");
        ThumbCache::new(&dir).unwrap();
        let cache = dir.join(".cache").join("thumbs");
        fs::write(base.join("secret.jpg"), b"x").unwrap();
        fs::write(cache.join("vraie.jpg"), b"x").unwrap();
        std::os::unix::fs::symlink(base.join("secret.jpg"), cache.join("lien.jpg")).unwrap();
        assert_eq!(chemin(&dir, "vraie.jpg"), Some(cache.join("vraie.jpg")));
        assert_eq!(chemin(&dir, "absente.jpg"), Some(cache.join("absente.jpg")));
        assert_eq!(chemin(&dir, "lien.jpg"), None);
        fs::remove_dir_all(&base).ok();
    }

    /// Un `.cache/thumbs` qui est un lien (un album reçu) : aucune vignette
    /// ne s'y lit, et le cache refuse de s'ouvrir, donc l'élagage n'efface
    /// rien dans le dossier visé.
    #[cfg(unix)]
    #[test]
    fn un_cache_qui_est_un_lien_est_refuse() {
        let base =
            std::env::temp_dir().join(format!("booklibre-cache-lien-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let dir = base.join("album");
        let victime = base.join("victime");
        fs::create_dir_all(dir.join(".cache")).unwrap();
        fs::create_dir_all(&victime).unwrap();
        fs::write(victime.join("x.jpg"), b"x").unwrap();
        std::os::unix::fs::symlink(&victime, dir.join(".cache/thumbs")).unwrap();
        assert_eq!(chemin(&dir, "x.jpg"), None);
        assert!(ThumbCache::new(&dir).is_err());
        assert!(victime.join("x.jpg").is_file());
        // Le dossier `.cache` entier en lien : même refus.
        let dir2 = base.join("album2");
        fs::create_dir_all(&dir2).unwrap();
        std::os::unix::fs::symlink(&base, dir2.join(".cache")).unwrap();
        assert!(ThumbCache::new(&dir2).is_err());
        fs::remove_dir_all(&base).ok();
    }
}
