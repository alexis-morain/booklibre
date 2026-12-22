//! Le marqueur d'un album ouvert dans l'app (MCP, décision 9).
//!
//! L'app pose `.booklibre-ouvert` dans le dossier de l'album qu'elle ouvre et
//! l'enlève quand elle le ferme, en ouvre un autre ou quitte. Le serveur MCP
//! refuse toute écriture tant que ce fichier existe **et** que le processus
//! qu'il nomme vit : l'éditeur tient une copie de l'album en mémoire et
//! l'écrit seul une seconde après chaque retouche, donc une écriture de
//! dehors serait écrasée sans un mot. Un marqueur dont le processus est mort
//! (l'app a planté) ne bloque rien.
//!
//! Le fichier est du JSON lisible à la main : le PID et l'instant de la pose.
//! Il vit dans le dossier de l'album, où l'app écrit déjà sous le bac à sable
//! du Mac App Store (`album.json`, `album.ouverture.json`).

use serde::{Deserialize, Serialize};
use std::path::Path;

/// Le nom du marqueur, dans le dossier de l'album.
pub const MARQUEUR: &str = ".booklibre-ouvert";

/// Ce que le marqueur dit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Marqueur {
    pub pid: u32,
    /// L'instant de la pose, RFC 3339, heure locale.
    pub depuis: String,
    /// Le canal par lequel l'app accepte les gestes du serveur MCP (`pont`).
    /// Absent : une app d'avant le pont, ou un pont qui n'a pas pu s'ouvrir ;
    /// le serveur refuse alors d'écrire, comme avant.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pont: Option<crate::pont::Acces>,
}

/// Pose le marqueur du processus courant dans `dir`. Écrit à côté puis
/// renommé, comme `album.json`.
pub fn poser(dir: &Path) -> std::io::Result<()> {
    poser_avec(dir, None)
}

/// Pose le marqueur, avec le canal du pont quand il y en a un. Le fichier
/// porte alors un jeton : il n'est lisible que par la personne (`0600` sous
/// Unix ; sous Windows, il hérite des droits du dossier de l'album).
pub fn poser_avec(dir: &Path, pont: Option<&crate::pont::Acces>) -> std::io::Result<()> {
    use std::io::Write;
    let m = Marqueur {
        pid: std::process::id(),
        depuis: chrono::Local::now().to_rfc3339(),
        pont: pont.cloned(),
    };
    let tmp = dir.join(format!("{MARQUEUR}.tmp"));
    let _ = std::fs::remove_file(&tmp);
    let mut o = std::fs::OpenOptions::new();
    o.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        o.mode(0o600);
    }
    let mut f = o.open(&tmp)?;
    f.write_all(serde_json::to_string(&m).expect("sérialisable").as_bytes())?;
    drop(f);
    std::fs::rename(&tmp, dir.join(MARQUEUR))
}

/// Retire le marqueur de `dir` **s'il est celui de ce processus**. Une
/// seconde fenêtre (une autre instance) qui aurait ouvert le même album
/// garde le sien. Absent, rien à faire.
pub fn retirer(dir: &Path) {
    if lire(dir).is_some_and(|m| m.pid == std::process::id()) {
        let _ = std::fs::remove_file(dir.join(MARQUEUR));
    }
}

/// Le marqueur de `dir`, s'il existe et se lit. Un fichier illisible vaut
/// un marqueur d'un processus inconnu : voir [`ouvert_ailleurs`].
pub fn lire(dir: &Path) -> Option<Marqueur> {
    let texte = std::fs::read_to_string(dir.join(MARQUEUR)).ok()?;
    serde_json::from_str(&texte).ok()
}

/// L'album de `dir` est-il ouvert par un processus vivant ? Rend son
/// marqueur alors. Un marqueur présent mais illisible compte pour ouvert :
/// dans le doute, on n'écrit pas par-dessus la fenêtre de quelqu'un.
pub fn ouvert_ailleurs(dir: &Path) -> Option<Marqueur> {
    let chemin = dir.join(MARQUEUR);
    if !chemin.exists() {
        return None;
    }
    match lire(dir) {
        Some(m) if pid_vivant(m.pid) => Some(m),
        Some(_) => None,
        None => Some(Marqueur {
            pid: 0,
            depuis: String::new(),
            pont: None,
        }),
    }
}

/// Le processus `pid` existe-t-il ? `kill(pid, 0)` sous Unix : 0, ou EPERM
/// (il existe mais appartient à un autre), disent oui.
#[cfg(unix)]
pub fn pid_vivant(pid: u32) -> bool {
    if pid == 0 || pid > i32::MAX as u32 {
        return false;
    }
    let r = unsafe { libc::kill(pid as i32, 0) };
    r == 0 || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
}

/// Sous Windows : le processus s'ouvre et son code de sortie dit qu'il tourne.
#[cfg(windows)]
pub fn pid_vivant(pid: u32) -> bool {
    use windows_sys::Win32::Foundation::{CloseHandle, STILL_ACTIVE};
    use windows_sys::Win32::System::Threading::{
        GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    if pid == 0 {
        return false;
    }
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return false;
        }
        let mut code = 0u32;
        let ok = GetExitCodeProcess(h, &mut code) != 0;
        CloseHandle(h);
        ok && code == STILL_ACTIVE as u32
    }
}

#[cfg(not(any(unix, windows)))]
pub fn pid_vivant(_pid: u32) -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dossier(nom: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("booklibre-ouvert-{nom}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// Un PID qui n'existe pas : un enfant lancé puis attendu jusqu'au bout.
    fn pid_mort() -> u32 {
        let mut c = if cfg!(windows) {
            std::process::Command::new("cmd")
                .args(["/C", "exit"])
                .spawn()
                .unwrap()
        } else {
            std::process::Command::new("true").spawn().unwrap()
        };
        let pid = c.id();
        c.wait().unwrap();
        pid
    }

    #[test]
    fn poser_puis_retirer() {
        let d = dossier("poser");
        assert!(ouvert_ailleurs(&d).is_none());
        poser(&d).unwrap();
        let m = lire(&d).expect("posé");
        assert_eq!(m.pid, std::process::id());
        assert!(!m.depuis.is_empty());
        assert_eq!(ouvert_ailleurs(&d), Some(m));
        retirer(&d);
        assert!(!d.join(MARQUEUR).exists());
        assert!(ouvert_ailleurs(&d).is_none());
    }

    #[cfg_attr(
        target_os = "ios",
        ignore = "iOS ne lance pas de processus enfant ; le marqueur sert le pont du bureau"
    )]
    #[test]
    fn un_pid_mort_ne_bloque_rien() {
        let d = dossier("mort");
        let m = Marqueur {
            pid: pid_mort(),
            depuis: "2026-12-14T10:00:00+01:00".into(),
            pont: None,
        };
        std::fs::write(d.join(MARQUEUR), serde_json::to_string(&m).unwrap()).unwrap();
        assert!(!pid_vivant(m.pid));
        assert!(ouvert_ailleurs(&d).is_none());
    }

    #[cfg_attr(
        target_os = "ios",
        ignore = "iOS ne lance pas de processus enfant ; le marqueur sert le pont du bureau"
    )]
    #[test]
    fn on_ne_retire_pas_le_marqueur_d_un_autre() {
        let d = dossier("autre");
        let m = Marqueur {
            pid: pid_mort(),
            depuis: String::new(),
            pont: None,
        };
        std::fs::write(d.join(MARQUEUR), serde_json::to_string(&m).unwrap()).unwrap();
        retirer(&d);
        assert!(d.join(MARQUEUR).exists());
    }

    #[test]
    fn le_marqueur_porte_le_pont_et_ne_se_lit_que_par_la_personne() {
        let d = dossier("pont");
        let acces = crate::pont::Acces {
            adresse: "/tmp/x.sock".into(),
            jeton: "ab".repeat(32),
        };
        poser_avec(&d, Some(&acces)).unwrap();
        assert_eq!(lire(&d).unwrap().pont, Some(acces));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(d.join(MARQUEUR))
                .unwrap()
                .permissions()
                .mode();
            assert_eq!(
                mode & 0o077,
                0,
                "le jeton n'est lisible que par la personne"
            );
        }
        // Un marqueur d'avant le pont se lit encore, sans pont.
        std::fs::write(d.join(MARQUEUR), r#"{"pid":1,"depuis":""}"#).unwrap();
        assert_eq!(lire(&d).unwrap().pont, None);
    }

    #[test]
    fn un_marqueur_illisible_compte_pour_ouvert() {
        let d = dossier("illisible");
        std::fs::write(d.join(MARQUEUR), "pas du json").unwrap();
        assert!(ouvert_ailleurs(&d).is_some());
    }
}
