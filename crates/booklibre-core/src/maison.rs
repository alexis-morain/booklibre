//! Le dossier personnel de la personne, le vrai.
//!
//! `$HOME` ment sous le bac à sable du Mac App Store : il y vaut le conteneur
//! de l'app (`~/Library/Containers/fr.morain.colophon/Data`), et tout ce qui
//! s'en déduit — `~/Pictures`, `~/Library/Fonts` — vise un dossier que
//! personne ne voit. La base des comptes, elle, dit toujours la vérité :
//! `getpwuid(getuid())->pw_dir` rend `/Users/<nom>` dans les deux saveurs.
//! Hors bac à sable les deux coïncident, donc le DMG ne change pas.

use std::path::{Path, PathBuf};

/// Le dossier personnel tel que la base des comptes le connaît, `None` si
/// elle ne le connaît pas. Ne lit jamais `$HOME`.
#[cfg(unix)]
pub fn vrai_dossier_personnel() -> Option<PathBuf> {
    use std::ffi::CStr;
    use std::os::unix::ffi::OsStrExt;
    // `getpwuid_r`, pas `getpwuid` : le second rend un tampon statique que
    // n'importe quel autre fil peut réécrire pendant qu'on le lit.
    let mut tampon = vec![0u8; 4096];
    let mut entree: libc::passwd = unsafe { std::mem::zeroed() };
    let mut resultat: *mut libc::passwd = std::ptr::null_mut();
    let code = unsafe {
        libc::getpwuid_r(
            libc::getuid(),
            &mut entree,
            tampon.as_mut_ptr().cast(),
            tampon.len(),
            &mut resultat,
        )
    };
    if code != 0 || resultat.is_null() || entree.pw_dir.is_null() {
        return None;
    }
    let dir = unsafe { CStr::from_ptr(entree.pw_dir) };
    let dir = PathBuf::from(std::ffi::OsStr::from_bytes(dir.to_bytes()));
    (!dir.as_os_str().is_empty()).then_some(dir)
}

/// Ailleurs qu'en Unix, pas de bac à sable qui déplace le dossier : on garde
/// ce que le système annonce.
#[cfg(not(unix))]
pub fn vrai_dossier_personnel() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE").map(PathBuf::from)
}

/// L'identifiant de l'app (`identifier` de `tauri.conf.json`), d'où Tauri
/// tire le nom de son dossier de données. Un test de l'app compare les deux.
pub const IDENTIFIANT_APP: &str = "fr.morain.colophon";

/// Le dossier des albums sur l'iPhone, dans `Documents/` (i2).
pub const ALBUMS_IOS: &str = "Albums";

/// Le dossier des photos choisies sur l'iPhone, dans `Documents/` (i3).
pub const PHOTOS_IOS: &str = "Photos";

/// `Documents/Photos` du conteneur : là où [`crate::arrivage`] range les
/// photos choisies. À côté des albums, donc visible dans l'app Fichiers.
#[cfg(target_os = "ios")]
pub fn dossier_des_photos() -> Option<PathBuf> {
    documents_de_l_app().map(|d| d.join(PHOTOS_IOS))
}

/// Un chemin écrit par cette app, tel qu'il est **aujourd'hui**.
///
/// Sur l'iPhone, le conteneur de l'app porte un identifiant qui change (mise
/// à jour, restauration d'une sauvegarde) : le chemin absolu que `lieu.json`
/// garde, ou qu'un album récent nomme, désigne alors un dossier qui n'existe
/// plus, et toutes les photos paraissent perdues. Ses deux dossiers, eux, ne
/// bougent pas sous `Documents/`. Partout ailleurs, le chemin est rendu tel
/// quel.
pub fn chemin_actuel(chemin: &Path) -> PathBuf {
    #[cfg(target_os = "ios")]
    if let Some(ici) = documents_de_l_app().and_then(|d| rebaser(chemin, &d)) {
        return ici;
    }
    chemin.to_path_buf()
}

/// `…/Containers/Data/Application/<id>/Documents/{Albums,Photos}/…` ramené
/// sous `documents`. `None` pour tout autre chemin, et pour un chemin qui
/// remonte (`..`).
#[cfg_attr(not(target_os = "ios"), allow(dead_code))]
fn rebaser(chemin: &Path, documents: &Path) -> Option<PathBuf> {
    use std::path::Component;
    let c: Vec<Component> = chemin.components().collect();
    if c.contains(&Component::ParentDir) {
        return None;
    }
    let est = |i: usize, nom: &str| c.get(i).is_some_and(|x| x.as_os_str() == nom);
    let i = (0..c.len()).find(|&i| {
        est(i, "Containers")
            && est(i + 1, "Data")
            && est(i + 2, "Application")
            && est(i + 4, "Documents")
            && (est(i + 5, ALBUMS_IOS) || est(i + 5, PHOTOS_IOS))
    })?;
    Some(documents.join(c[i + 5..].iter().collect::<PathBuf>()))
}

/// Les dossiers où l'app range les albums qu'elle compose : `<données>/albums`,
/// où `<données>` est ce que Tauri appelle `app_data_dir`, soit le dossier de
/// données de la plate-forme suivi de [`IDENTIFIANT_APP`].
///
/// Deux sur macOS : celui du DMG (`~/Library/Application Support/…`) et celui
/// de l'édition App Store, dans son conteneur, où `$HOME` la fait écrire. Les
/// deux sont rendus, qu'ils existent ou non ; à l'appelant de trier.
///
/// Un sur l'iPhone : `Documents/Albums` du conteneur, que l'app Fichiers
/// montre (`UIFileSharingEnabled`), pour qu'`album.json` y reste lisible et
/// réparable à la main. Hors de `<données>`, que Fichiers ne montre pas.
pub fn dossiers_des_albums() -> Vec<PathBuf> {
    #[cfg(target_os = "ios")]
    {
        documents_de_l_app()
            .into_iter()
            .map(|d| d.join(ALBUMS_IOS))
            .collect()
    }
    #[cfg(not(target_os = "ios"))]
    donnees_de_l_app()
        .into_iter()
        .map(|d| d.join("albums"))
        .collect()
}

/// `Documents/` du conteneur de l'app. Sur iOS, `$HOME` **est** le
/// conteneur (`NSHomeDirectory`) et la base des comptes, elle, rend
/// `/var/mobile` : c'est l'inverse du Mac App Store, et ici `$HOME` dit vrai.
#[cfg(target_os = "ios")]
fn documents_de_l_app() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|h| h.is_absolute())
        .map(|h| h.join("Documents"))
}

#[cfg(target_os = "macos")]
fn donnees_de_l_app() -> Vec<PathBuf> {
    let Some(maison) = vrai_dossier_personnel() else {
        return Vec::new();
    };
    let support = |base: PathBuf| {
        base.join("Library")
            .join("Application Support")
            .join(IDENTIFIANT_APP)
    };
    vec![
        support(maison.clone()),
        support(
            maison
                .join("Library")
                .join("Containers")
                .join(IDENTIFIANT_APP)
                .join("Data"),
        ),
    ]
}

#[cfg(windows)]
fn donnees_de_l_app() -> Vec<PathBuf> {
    // FOLDERID_RoamingAppData, que `%APPDATA%` nomme.
    std::env::var_os("APPDATA")
        .map(|d| vec![PathBuf::from(d).join(IDENTIFIANT_APP)])
        .unwrap_or_default()
}

#[cfg(all(unix, not(target_os = "macos"), not(target_os = "ios")))]
fn donnees_de_l_app() -> Vec<PathBuf> {
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| vrai_dossier_personnel().map(|h| h.join(".local").join("share")));
    base.map(|b| vec![b.join(IDENTIFIANT_APP)])
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(not(target_os = "ios"))]
    #[test]
    fn les_albums_sont_sous_l_identifiant_de_l_app() {
        let dossiers = dossiers_des_albums();
        assert!(!dossiers.is_empty());
        for d in &dossiers {
            assert!(
                d.ends_with(std::path::Path::new(IDENTIFIANT_APP).join("albums")),
                "{d:?}"
            );
            assert!(d.is_absolute(), "{d:?}");
        }
    }

    /// Une mise à jour change l'identifiant du conteneur (i3) : le chemin
    /// gardé suit, et rien d'autre ne bouge.
    #[test]
    fn un_chemin_du_conteneur_d_avant_se_retrouve_dans_l_actuel() {
        let avant = "/var/mobile/Containers/Data/Application/AAAA/Documents";
        let ici = Path::new("/private/var/mobile/Containers/Data/Application/BBBB/Documents");
        let r = |s: &str| rebaser(Path::new(s), ici);
        assert_eq!(
            r(&format!("{avant}/Photos/2019-06")),
            Some(ici.join("Photos").join("2019-06"))
        );
        assert_eq!(
            r(&format!("{avant}/Albums/2019-06-ab")),
            Some(ici.join("Albums").join("2019-06-ab"))
        );
        assert_eq!(r(&format!("{avant}/Photos/../../x")), None);
        assert_eq!(r(&format!("{avant}/Autre/x")), None);
        assert_eq!(r("/Users/a/Documents/Photos/2019"), None);
        #[cfg(not(target_os = "ios"))]
        assert_eq!(
            chemin_actuel(Path::new(&format!("{avant}/Photos/x"))),
            Path::new(&format!("{avant}/Photos/x"))
        );
    }

    /// L'iPhone (i2) : un seul dossier, `Documents/Albums` sous `$HOME`, le
    /// conteneur de l'app.
    #[cfg(target_os = "ios")]
    #[test]
    fn sur_l_iphone_les_albums_sont_dans_documents() {
        let home = PathBuf::from(std::env::var_os("HOME").expect("HOME"));
        assert_eq!(
            dossiers_des_albums(),
            vec![home.join("Documents").join(ALBUMS_IOS)]
        );
        assert!(dossiers_des_albums()[0].is_absolute());
    }

    /// Le bac à sable, simulé : `$HOME` pointé sur un conteneur. Le dossier
    /// rendu ne doit pas le suivre. Le test remet `$HOME` avant de juger,
    /// pour ne rien laisser derrière lui aux tests voisins. Sans objet sur
    /// l'iPhone, où `$HOME` est le conteneur et dit vrai.
    #[cfg(all(unix, not(target_os = "ios")))]
    #[test]
    fn le_dossier_personnel_ne_suit_pas_home() {
        let avant = std::env::var_os("HOME");
        let conteneur = "/tmp/booklibre-conteneur-simule/Data";
        std::env::set_var("HOME", conteneur);
        let lu = vrai_dossier_personnel();
        match avant {
            Some(h) => std::env::set_var("HOME", h),
            None => std::env::remove_var("HOME"),
        }
        let lu = lu.expect("la base des comptes connaît l'utilisateur courant");
        assert_ne!(lu, PathBuf::from(conteneur));
        assert!(lu.is_absolute(), "{lu:?}");
    }
}
