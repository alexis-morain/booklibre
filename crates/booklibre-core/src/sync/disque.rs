//! L'espace libre du disque, avant d'y poser des photos.

use std::path::Path;

/// Les octets que cette personne peut encore écrire là où est `dossier`.
/// `None` : le système ne le dit pas, et l'écriture dira ce qu'il en est.
#[cfg(unix)]
#[allow(clippy::unnecessary_cast)] // Les deux champs n'ont pas la même taille partout.
pub(super) fn libres(dossier: &Path) -> Option<u64> {
    use std::os::unix::ffi::OsStrExt;
    let c = std::ffi::CString::new(dossier.as_os_str().as_bytes()).ok()?;
    let mut s = std::mem::MaybeUninit::<libc::statvfs>::uninit();
    // SAFETY: `c` finit par un zéro et `s` a la taille que `statvfs` remplit ;
    // elle n'est lue que si l'appel a réussi.
    let s = unsafe {
        if libc::statvfs(c.as_ptr(), s.as_mut_ptr()) != 0 {
            return None;
        }
        s.assume_init()
    };
    Some((s.f_bavail as u64).saturating_mul(s.f_frsize as u64))
}

#[cfg(windows)]
pub(super) fn libres(dossier: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let large: Vec<u16> = dossier.as_os_str().encode_wide().chain([0]).collect();
    let mut octets = 0u64;
    // SAFETY: `large` finit par un zéro, `octets` vit pendant l'appel, et les
    // deux autres sorties ont le droit d'être nulles.
    let r = unsafe {
        GetDiskFreeSpaceExW(
            large.as_ptr(),
            &mut octets,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    (r != 0).then_some(octets)
}
