//! Le pont entre le serveur MCP et l'app qui tient l'album ouvert (D6, I-s2).
//!
//! Quand l'app ouvre un album, elle écoute sur un canal local et en écrit
//! l'adresse et un jeton aléatoire dans le marqueur `.booklibre-ouvert`
//! (`ouvert`). Le serveur MCP qui trouve ce marqueur, d'un processus vivant,
//! n'écrit plus `album.json` : il demande à l'app, par ce canal, l'album
//! qu'elle montre et lui confie le geste. Deux processus n'écrivent donc
//! jamais le même fichier.
//!
//! **Le canal ne sort jamais de la machine, ni de l'utilisateur.** Sous Unix,
//! un socket de domaine Unix dans un dossier `0700` du dossier temporaire de la
//! personne (`booklibre-pont-<uid>`), le socket lui-même en `0600`, et l'uid du
//! pair vérifié des deux côtés. Sous Windows, un tube nommé refusé aux clients
//! distants, dont la liste d'accès ne donne rien qu'au propriétaire, et dont le
//! client vérifie que le serveur est bien le processus que nomme le marqueur.
//! Aucune écoute réseau, nulle part. Le jeton (256 bits) prouve en plus que le
//! client a lu le marqueur, qui n'est lisible que par la personne (`0600`).
//!
//! **Le message** : une ligne de JSON dans chaque sens, une demande par
//! connexion. Le client envoie `{"jeton": …, "demande": …}`, l'app répond.
//! Ce que dit une demande est l'affaire de l'app et du serveur, pas du canal.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::time::Duration;

/// Le plus long message que le canal accepte : un album de plusieurs
/// milliers de photos tient en quelques mégaoctets.
pub const TAILLE_MAX: u64 = 64 << 20;

/// Combien de temps une extrémité attend que l'autre parle.
pub const DELAI_LECTURE: Duration = Duration::from_secs(10);

/// Ce que le marqueur porte pour joindre l'app. `Debug` tait le jeton.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Acces {
    /// Le chemin du socket (Unix) ou le nom du tube (Windows).
    pub adresse: String,
    /// 64 chiffres hexadécimaux, tirés de l'aléa du système.
    pub jeton: String,
}

impl std::fmt::Debug for Acces {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Acces")
            .field("adresse", &self.adresse)
            .field("jeton", &"***")
            .finish()
    }
}

/// Le préfixe des tubes du pont, sous Windows.
pub const PREFIXE_DE_TUBE: &str = r"\\.\pipe\booklibre-pont-";

/// Un nom de tube du pont, exactement : le préfixe, le PID, un tiret, seize
/// chiffres hexadécimaux. Rien d'autre (ni `..`, ni séparateur) : l'adresse
/// vient d'un fichier.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn nom_de_tube_valide(s: &str) -> bool {
    let Some(reste) = s.strip_prefix(PREFIXE_DE_TUBE) else {
        return false;
    };
    let Some((pid, hasard)) = reste.split_once('-') else {
        return false;
    };
    !pid.is_empty()
        && pid.len() <= 10
        && pid.bytes().all(|b| b.is_ascii_digit())
        && hasard.len() == 16
        && hasard.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Un jeton neuf : 32 octets de l'aléa du système, en hexadécimal.
pub fn jeton() -> io::Result<String> {
    let mut b = [0u8; 32];
    getrandom::fill(&mut b).map_err(|e| io::Error::other(e.to_string()))?;
    Ok(b.iter().map(|x| format!("{x:02x}")).collect())
}

/// Deux jetons égaux, comparés en temps constant. Un jeton vide n'est égal à
/// rien.
pub fn jetons_egaux(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.is_empty() || a.len() != b.len() {
        return false;
    }
    a.iter().zip(b).fold(0u8, |d, (x, y)| d | (x ^ y)) == 0
}

/// Lit un message : une ligne de JSON, au plus [`TAILLE_MAX`] octets.
pub fn lire_message(r: impl Read) -> io::Result<Value> {
    let mut lu = Vec::new();
    BufReader::new(r.take(TAILLE_MAX + 1)).read_until(b'\n', &mut lu)?;
    if lu.len() as u64 > TAILLE_MAX {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "message trop long",
        ));
    }
    if lu.last() != Some(&b'\n') {
        return Err(io::Error::new(
            io::ErrorKind::UnexpectedEof,
            "message coupé",
        ));
    }
    serde_json::from_slice(&lu).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

/// Écrit un message : le JSON sur une ligne, puis le retour à la ligne.
pub fn ecrire_message(mut w: impl Write, v: &Value) -> io::Result<()> {
    let mut octets = serde_json::to_vec(v).map_err(io::Error::other)?;
    octets.push(b'\n');
    w.write_all(&octets)?;
    w.flush()
}

pub use plateforme::{Ecoute, Flux};

/// Pourquoi une demande n'a pas eu de réponse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ErreurPont {
    /// Le canal ne s'ouvre pas, ou s'est fermé avant la réponse.
    Injoignable(String),
    /// L'app n'a pas répondu à temps.
    Delai,
}

impl std::fmt::Display for ErreurPont {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ErreurPont::Injoignable(e) => write!(f, "canal injoignable : {e}"),
            ErreurPont::Delai => write!(f, "pas de réponse à temps"),
        }
    }
}

/// Une demande à l'app qui écoute à `acces`, processus `pid`. L'échange court
/// dans un fil à lui, pour que le délai tienne même quand le système n'en
/// donne pas (un tube nommé n'a pas de délai de lecture).
pub fn demander(
    acces: &Acces,
    pid: u32,
    demande: &Value,
    delai: Duration,
) -> Result<Value, ErreurPont> {
    let (tx, rx) = mpsc::channel();
    let adresse = acces.adresse.clone();
    let requete = json!({"jeton": acces.jeton, "demande": demande});
    std::thread::spawn(move || {
        let r = (|| {
            let mut f = plateforme::connecter(&adresse, pid)?;
            ecrire_message(&mut f, &requete)?;
            lire_message(&mut f)
        })();
        let _ = tx.send(r);
    });
    match rx.recv_timeout(delai) {
        Ok(Ok(v)) => Ok(v),
        Ok(Err(e)) => Err(ErreurPont::Injoignable(e.to_string())),
        Err(_) => Err(ErreurPont::Delai),
    }
}

/// Ce que l'app fait d'une demande dont le jeton est bon.
pub type Traiter = Arc<dyn Fn(Value) -> Value + Send + Sync>;

/// La réponse à un jeton faux : rien d'autre que le refus.
pub fn refus_du_jeton() -> Value {
    json!({"ok": false, "code": "refused", "message": "bad token"})
}

/// Sert les demandes de `ecoute` jusqu'à ce que `arret` soit levé (puis
/// [`Ecoute::reveiller`] appelé). Chaque connexion a son fil : une connexion
/// qui traîne ne retient pas les suivantes. Bloquant : l'appelant le lance
/// dans un fil.
pub fn servir(ecoute: Arc<Ecoute>, jeton: String, arret: Arc<AtomicBool>, traiter: Traiter) {
    loop {
        let flux = ecoute.accepter();
        if arret.load(Ordering::SeqCst) {
            return;
        }
        let Ok(mut flux) = flux else {
            // Un pair d'un autre utilisateur, une connexion avortée : la
            // suivante.
            std::thread::sleep(Duration::from_millis(5));
            continue;
        };
        let (jeton, traiter) = (jeton.clone(), traiter.clone());
        std::thread::spawn(move || {
            let Ok(message) = lire_message(&mut flux) else {
                return;
            };
            let bon = message
                .get("jeton")
                .and_then(Value::as_str)
                .is_some_and(|j| jetons_egaux(j, &jeton));
            let reponse = if bon {
                traiter(message.get("demande").cloned().unwrap_or(Value::Null))
            } else {
                refus_du_jeton()
            };
            let _ = ecrire_message(&mut flux, &reponse);
        });
    }
}

#[cfg(unix)]
mod plateforme {
    use super::DELAI_LECTURE;
    use std::io;
    use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
    use std::os::unix::io::AsRawFd;
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::path::{Path, PathBuf};

    /// Une connexion acceptée ou ouverte.
    pub type Flux = UnixStream;

    /// L'écoute de l'app : un socket dans un dossier à la personne seule.
    pub struct Ecoute {
        ecoute: UnixListener,
        chemin: PathBuf,
    }

    fn uid() -> u32 {
        // SAFETY: geteuid ne peut pas échouer.
        unsafe { libc::geteuid() }
    }

    fn refus(quoi: &str) -> io::Error {
        io::Error::new(io::ErrorKind::PermissionDenied, quoi.to_string())
    }

    /// Un dossier à nous seuls : un vrai dossier (pas un lien), à notre uid,
    /// fermé au groupe et aux autres.
    fn verifier_prive(d: &Path) -> io::Result<()> {
        let m = std::fs::symlink_metadata(d)?;
        if !m.is_dir() || m.uid() != uid() || m.mode() & 0o077 != 0 {
            return Err(refus("dossier du pont non privé"));
        }
        Ok(())
    }

    fn dossier() -> io::Result<PathBuf> {
        // Où vit le socket : le dossier temporaire de la personne, ou celui du
        // conteneur sous le bac à sable du Store (`lieu_du_pont`, I-s4).
        let d = crate::lieu_du_pont::dossier();
        match std::fs::DirBuilder::new().mode(0o700).create(&d) {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
        verifier_prive(&d)?;
        Ok(d)
    }

    #[cfg(any(target_os = "linux", target_os = "android"))]
    fn uid_du_pair(f: &UnixStream) -> io::Result<u32> {
        // SAFETY: `ucred` est une structure C plate, remplie par le noyau.
        let mut c: libc::ucred = unsafe { std::mem::zeroed() };
        let mut n = std::mem::size_of::<libc::ucred>() as libc::socklen_t;
        let r = unsafe {
            libc::getsockopt(
                f.as_raw_fd(),
                libc::SOL_SOCKET,
                libc::SO_PEERCRED,
                &mut c as *mut libc::ucred as *mut libc::c_void,
                &mut n,
            )
        };
        if r != 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(c.uid)
    }

    #[cfg(not(any(target_os = "linux", target_os = "android")))]
    fn uid_du_pair(f: &UnixStream) -> io::Result<u32> {
        let (mut u, mut g) = (0, 0);
        // SAFETY: deux sorties entières, un descripteur valide.
        let r = unsafe { libc::getpeereid(f.as_raw_fd(), &mut u, &mut g) };
        if r != 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(u)
    }

    fn regler(f: &UnixStream) -> io::Result<()> {
        f.set_read_timeout(Some(DELAI_LECTURE))?;
        f.set_write_timeout(Some(DELAI_LECTURE))
    }

    impl Ecoute {
        pub fn ouvrir() -> io::Result<Ecoute> {
            let d = dossier()?;
            let lieu = &crate::lieu_du_pont::nom_du_socket(
                crate::lieu_du_pont::sous_bac_a_sable(),
                std::process::id(),
                &super::jeton()?[..16],
            );
            let chemin = crate::lieu_du_pont::chemin_du_socket(&d, lieu)?;
            let ecoute = UnixListener::bind(&chemin)?;
            std::fs::set_permissions(&chemin, std::fs::Permissions::from_mode(0o600))?;
            Ok(Ecoute { ecoute, chemin })
        }

        pub fn adresse(&self) -> String {
            self.chemin.to_string_lossy().into_owned()
        }

        /// Attend une connexion. Un pair d'un autre utilisateur est refusé.
        pub fn accepter(&self) -> io::Result<Flux> {
            let (f, _) = self.ecoute.accept()?;
            if uid_du_pair(&f)? != uid() {
                return Err(refus("pair d'un autre utilisateur"));
            }
            regler(&f)?;
            Ok(f)
        }

        /// Débloque [`Ecoute::accepter`], pour un arrêt.
        pub fn reveiller(&self) {
            let _ = UnixStream::connect(&self.chemin);
        }
    }

    impl Drop for Ecoute {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.chemin);
        }
    }

    /// Ouvre le canal de l'app. L'adresse vient d'un fichier : elle doit
    /// nommer un socket de notre dossier privé, qui est à nous, et le pair
    /// doit être de notre uid.
    pub fn connecter(adresse: &str, _pid: u32) -> io::Result<Flux> {
        let p = Path::new(adresse);
        let parent = p.parent().ok_or_else(|| refus("adresse sans dossier"))?;
        if !crate::lieu_du_pont::adresse_permise(p) {
            return Err(refus("adresse hors du dossier du pont"));
        }
        verifier_prive(parent)?;
        let m = std::fs::symlink_metadata(p)?;
        if m.uid() != uid() {
            return Err(refus("socket d'un autre utilisateur"));
        }
        let f = UnixStream::connect(p)?;
        if uid_du_pair(&f)? != uid() {
            return Err(refus("pair d'un autre utilisateur"));
        }
        regler(&f)?;
        Ok(f)
    }
}

#[cfg(windows)]
mod plateforme {
    use std::fs::File;
    use std::io;
    use std::os::windows::io::{FromRawHandle, RawHandle};
    use std::ptr::{null, null_mut};
    use std::sync::Mutex;
    use std::time::{Duration, Instant};
    use windows_sys::Win32::Foundation::{
        CloseHandle, GetLastError, LocalFree, ERROR_FILE_NOT_FOUND, ERROR_PIPE_BUSY,
        ERROR_PIPE_CONNECTED, GENERIC_READ, GENERIC_WRITE, HANDLE, INVALID_HANDLE_VALUE,
    };
    use windows_sys::Win32::Security::Authorization::{
        ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW,
        SDDL_REVISION_1,
    };
    use windows_sys::Win32::Security::{
        GetLengthSid, GetTokenInformation, TokenUser, PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES,
        TOKEN_QUERY, TOKEN_USER,
    };
    use windows_sys::Win32::Storage::FileSystem::{
        CreateFileW, FILE_FLAG_FIRST_PIPE_INSTANCE, OPEN_EXISTING, PIPE_ACCESS_DUPLEX,
        SECURITY_IDENTIFICATION, SECURITY_SQOS_PRESENT,
    };
    use windows_sys::Win32::System::Pipes::{
        ConnectNamedPipe, CreateNamedPipeW, GetNamedPipeServerProcessId, WaitNamedPipeW,
        PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_UNLIMITED_INSTANCES,
        PIPE_WAIT,
    };
    use windows_sys::Win32::System::Threading::{
        GetCurrentProcess, OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION,
    };

    /// Une connexion acceptée ou ouverte.
    pub type Flux = File;

    const PREFIXE: &str = super::PREFIXE_DE_TUBE;

    /// L'écoute de l'app : un tube nommé, et toujours une instance qui attend,
    /// pour que le nom ne soit jamais libre tant que l'app écoute.
    pub struct Ecoute {
        nom: String,
        suivante: Mutex<Option<usize>>,
    }

    fn large(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }

    fn refus(quoi: &str) -> io::Error {
        io::Error::new(io::ErrorKind::PermissionDenied, quoi.to_string())
    }

    /// Le SID de l'utilisateur d'un processus, en octets.
    fn sid_du_processus(processus: HANDLE) -> io::Result<Vec<u8>> {
        let mut jeton: HANDLE = null_mut();
        // SAFETY: sorties valides ; le jeton est refermé plus bas.
        if unsafe { OpenProcessToken(processus, TOKEN_QUERY, &mut jeton) } == 0 {
            return Err(io::Error::last_os_error());
        }
        let mut n = 0u32;
        // SAFETY: premier appel pour la taille seulement.
        unsafe { GetTokenInformation(jeton, TokenUser, null_mut(), 0, &mut n) };
        // Des u64 : TOKEN_USER porte un pointeur, il veut son alignement.
        let mut tampon = vec![0u64; (n as usize).div_ceil(8).max(1)];
        // SAFETY: tampon d'au moins `n` octets, aligné.
        let ok =
            unsafe { GetTokenInformation(jeton, TokenUser, tampon.as_mut_ptr().cast(), n, &mut n) };
        let err = io::Error::last_os_error();
        // SAFETY: jeton ouvert ci-dessus.
        unsafe { CloseHandle(jeton) };
        if ok == 0 {
            return Err(err);
        }
        // SAFETY: GetTokenInformation(TokenUser) a rempli un TOKEN_USER, dont
        // le SID pointe dans le même tampon.
        let sid = unsafe { (*(tampon.as_ptr() as *const TOKEN_USER)).User.Sid };
        let long = unsafe { GetLengthSid(sid) } as usize;
        Ok(unsafe { std::slice::from_raw_parts(sid as *const u8, long) }.to_vec())
    }

    fn sid_courant() -> io::Result<Vec<u8>> {
        // SAFETY: pseudo-handle du processus courant.
        sid_du_processus(unsafe { GetCurrentProcess() })
    }

    /// Le SID de l'utilisateur courant, en texte (`S-1-5-…`).
    fn sid_en_texte(sid: &mut [u8]) -> io::Result<String> {
        let mut texte: *mut u16 = null_mut();
        // SAFETY: `sid` est un SID valide ; la chaîne rendue se libère par LocalFree.
        if unsafe { ConvertSidToStringSidW(sid.as_mut_ptr().cast(), &mut texte) } == 0 {
            return Err(io::Error::last_os_error());
        }
        let mut n = 0;
        // SAFETY: chaîne terminée par zéro, rendue par le système.
        while unsafe { *texte.add(n) } != 0 {
            n += 1;
        }
        let s = String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(texte, n) });
        unsafe { LocalFree(texte as _) };
        Ok(s)
    }

    /// Une instance du tube, que seul l'utilisateur courant peut ouvrir
    /// (`D:P(A;;GA;;;<son SID>)` : liste protégée, tout pour lui, rien pour
    /// personne d'autre, même lancé en administrateur), et jamais depuis une
    /// autre machine.
    fn instance(nom: &str, premiere: bool) -> io::Result<usize> {
        let sddl = large(&format!(
            "D:P(A;;GA;;;{})",
            sid_en_texte(&mut sid_courant()?)?
        ));
        let mut sd: PSECURITY_DESCRIPTOR = null_mut();
        // SAFETY: chaîne terminée par zéro, sorties valides ; `sd` est libéré
        // par LocalFree.
        let ok = unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                sddl.as_ptr(),
                SDDL_REVISION_1,
                &mut sd,
                null_mut(),
            )
        };
        if ok == 0 {
            return Err(io::Error::last_os_error());
        }
        let sa = SECURITY_ATTRIBUTES {
            nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: sd,
            bInheritHandle: 0,
        };
        let mut ouverture = PIPE_ACCESS_DUPLEX;
        if premiere {
            ouverture |= FILE_FLAG_FIRST_PIPE_INSTANCE;
        }
        let w = large(nom);
        // SAFETY: nom terminé par zéro, attributs valides le temps de l'appel.
        let h = unsafe {
            CreateNamedPipeW(
                w.as_ptr(),
                ouverture,
                PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
                PIPE_UNLIMITED_INSTANCES,
                65536,
                65536,
                0,
                &sa,
            )
        };
        let err = io::Error::last_os_error();
        // SAFETY: `sd` vient de ConvertStringSecurityDescriptor….
        unsafe { LocalFree(sd as _) };
        if h == INVALID_HANDLE_VALUE {
            return Err(err);
        }
        Ok(h as usize)
    }

    impl Ecoute {
        pub fn ouvrir() -> io::Result<Ecoute> {
            let nom = format!("{PREFIXE}{}-{}", std::process::id(), &super::jeton()?[..16]);
            let h = instance(&nom, true)?;
            Ok(Ecoute {
                nom,
                suivante: Mutex::new(Some(h)),
            })
        }

        pub fn adresse(&self) -> String {
            self.nom.clone()
        }

        /// Attend une connexion. L'instance suivante est créée avant : le nom
        /// reste à nous.
        pub fn accepter(&self) -> io::Result<Flux> {
            let h = {
                let mut g = self.suivante.lock().unwrap_or_else(|e| e.into_inner());
                match g.take() {
                    Some(h) => h,
                    None => instance(&self.nom, false)?,
                }
            };
            if let Ok(s) = instance(&self.nom, false) {
                *self.suivante.lock().unwrap_or_else(|e| e.into_inner()) = Some(s);
            }
            // SAFETY: `h` est une instance du tube, à nous.
            let ok = unsafe { ConnectNamedPipe(h as HANDLE, null_mut()) };
            if ok == 0 && unsafe { GetLastError() } != ERROR_PIPE_CONNECTED {
                let e = io::Error::last_os_error();
                unsafe { CloseHandle(h as HANDLE) };
                return Err(e);
            }
            // SAFETY: le handle est à nous et passe au fichier, qui le ferme.
            Ok(unsafe { File::from_raw_handle(h as RawHandle) })
        }

        /// Débloque [`Ecoute::accepter`], pour un arrêt.
        pub fn reveiller(&self) {
            let _ = ouvrir(&self.nom);
        }
    }

    impl Drop for Ecoute {
        fn drop(&mut self) {
            if let Some(h) = self
                .suivante
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .take()
            {
                // SAFETY: instance à nous, jamais passée à un fichier.
                unsafe { CloseHandle(h as HANDLE) };
            }
        }
    }

    fn ouvrir(nom: &str) -> Result<File, u32> {
        let w = large(nom);
        // SAFETY: nom terminé par zéro ; SECURITY_IDENTIFICATION empêche le
        // serveur de se faire passer pour nous.
        let h = unsafe {
            CreateFileW(
                w.as_ptr(),
                GENERIC_READ | GENERIC_WRITE,
                0,
                null(),
                OPEN_EXISTING,
                SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION,
                null_mut(),
            )
        };
        if h == INVALID_HANDLE_VALUE {
            return Err(unsafe { GetLastError() });
        }
        // SAFETY: le handle vient d'être ouvert, le fichier le fermera.
        Ok(unsafe { File::from_raw_handle(h as RawHandle) })
    }

    /// Le serveur du tube tourne-t-il sous l'utilisateur courant ? Ne dépend
    /// pas du marqueur, que d'autres peuvent écrire.
    fn serveur_a_nous(serveur: u32) -> io::Result<bool> {
        // SAFETY: ouverture en lecture des seules informations du processus.
        let h = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, serveur) };
        if h.is_null() {
            return Err(io::Error::last_os_error());
        }
        let sid = sid_du_processus(h);
        // SAFETY: ouvert ci-dessus.
        unsafe { CloseHandle(h) };
        Ok(sid? == sid_courant()?)
    }

    /// Ouvre le canal de l'app. L'adresse vient d'un fichier : elle doit
    /// nommer exactement un tube du pont, son serveur doit être le processus
    /// que nomme le marqueur, et tourner sous l'utilisateur courant.
    pub fn connecter(adresse: &str, pid: u32) -> io::Result<Flux> {
        use std::os::windows::io::AsRawHandle;
        if !super::nom_de_tube_valide(adresse) {
            return Err(refus("adresse hors du pont"));
        }
        let fin = Instant::now() + Duration::from_secs(2);
        let w = large(adresse);
        loop {
            match ouvrir(adresse) {
                Ok(f) => {
                    let mut serveur = 0u32;
                    // SAFETY: handle valide, sortie entière.
                    let ok = unsafe {
                        GetNamedPipeServerProcessId(f.as_raw_handle() as HANDLE, &mut serveur)
                    };
                    if ok == 0 || serveur != pid || !serveur_a_nous(serveur)? {
                        return Err(refus("le tube n'est pas tenu par l'app du marqueur"));
                    }
                    return Ok(f);
                }
                Err(e) => {
                    if Instant::now() >= fin {
                        return Err(io::Error::from_raw_os_error(e as i32));
                    }
                    if e == ERROR_PIPE_BUSY {
                        // SAFETY: nom terminé par zéro.
                        unsafe { WaitNamedPipeW(w.as_ptr(), 200) };
                    } else if e == ERROR_FILE_NOT_FOUND {
                        std::thread::sleep(Duration::from_millis(20));
                    } else {
                        return Err(io::Error::from_raw_os_error(e as i32));
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    fn ecoute_qui_repond(traiter: Traiter) -> (Acces, Arc<Ecoute>, Arc<AtomicBool>) {
        let e = Arc::new(Ecoute::ouvrir().unwrap());
        let j = jeton().unwrap();
        let arret = Arc::new(AtomicBool::new(false));
        let acces = Acces {
            adresse: e.adresse(),
            jeton: j.clone(),
        };
        let (e2, a2) = (e.clone(), arret.clone());
        std::thread::spawn(move || servir(e2, j, a2, traiter));
        (acces, e, arret)
    }

    #[test]
    fn un_jeton_a_256_bits_et_change_a_chaque_tirage() {
        let (a, b) = (jeton().unwrap(), jeton().unwrap());
        assert_eq!(a.len(), 64);
        assert!(a.chars().all(|c| c.is_ascii_hexdigit()));
        assert_ne!(a, b);
    }

    #[test]
    fn un_nom_de_tube_se_lit_exactement() {
        let bon = format!("{PREFIXE_DE_TUBE}1234-0123456789abcdef");
        assert!(nom_de_tube_valide(&bon));
        for mauvais in [
            format!("{PREFIXE_DE_TUBE}1234-0123456789abcdef\\..\\..\\autre"),
            format!("{PREFIXE_DE_TUBE}x-0123456789abcdef"),
            format!("{PREFIXE_DE_TUBE}1234-0123"),
            format!("{PREFIXE_DE_TUBE}-0123456789abcdef"),
            r"\\.\pipe\autre-1234-0123456789abcdef".to_string(),
        ] {
            assert!(!nom_de_tube_valide(&mauvais), "{mauvais}");
        }
    }

    #[test]
    fn le_jeton_ne_sort_pas_par_debug() {
        let a = Acces {
            adresse: "x".into(),
            jeton: "secret".into(),
        };
        assert!(!format!("{a:?}").contains("secret"));
    }

    #[test]
    fn deux_jetons_se_comparent_entiers() {
        assert!(jetons_egaux("abc", "abc"));
        assert!(!jetons_egaux("abc", "abd"));
        assert!(!jetons_egaux("abc", "ab"));
        assert!(!jetons_egaux("", ""));
    }

    #[test]
    fn un_message_est_une_ligne_et_un_message_trop_long_se_refuse() {
        let mut tampon = Vec::new();
        ecrire_message(&mut tampon, &json!({"a": "b\nc"})).unwrap();
        assert_eq!(tampon.iter().filter(|b| **b == b'\n').count(), 1);
        assert_eq!(lire_message(&tampon[..]).unwrap(), json!({"a": "b\nc"}));
        assert!(
            lire_message(&b"{\"a\":1}"[..]).is_err(),
            "sans fin de ligne : coupé"
        );
        let long = vec![b' '; (TAILLE_MAX + 2) as usize];
        assert!(lire_message(&long[..]).is_err());
    }

    #[cfg_attr(
        target_os = "ios",
        ignore = "le pont vers l'app de bureau n'existe pas sur iOS (pas de MCP) ; le TMPDIR du simulateur dépasse sun_path"
    )]
    #[test]
    fn une_demande_fait_l_aller_retour_avec_le_bon_jeton() {
        let vus: Arc<Mutex<Vec<Value>>> = Arc::new(Mutex::new(Vec::new()));
        let v2 = vus.clone();
        let (acces, e, arret) = ecoute_qui_repond(Arc::new(move |d: Value| {
            v2.lock().unwrap().push(d.clone());
            json!({"ok": true, "echo": d})
        }));
        let r = demander(
            &acces,
            std::process::id(),
            &json!({"type": "lire"}),
            DELAI_LECTURE,
        )
        .unwrap();
        assert_eq!(r, json!({"ok": true, "echo": {"type": "lire"}}));
        assert_eq!(vus.lock().unwrap().len(), 1);
        arret.store(true, Ordering::SeqCst);
        e.reveiller();
    }

    #[cfg_attr(
        target_os = "ios",
        ignore = "le pont vers l'app de bureau n'existe pas sur iOS (pas de MCP) ; le TMPDIR du simulateur dépasse sun_path"
    )]
    #[test]
    fn un_jeton_faux_est_refuse_sans_rien_traiter() {
        let vus = Arc::new(Mutex::new(0));
        let v2 = vus.clone();
        let (mut acces, e, arret) = ecoute_qui_repond(Arc::new(move |_: Value| {
            *v2.lock().unwrap() += 1;
            json!({"ok": true})
        }));
        acces.jeton = jeton().unwrap();
        let r = demander(&acces, std::process::id(), &json!({}), DELAI_LECTURE).unwrap();
        assert_eq!(r, refus_du_jeton());
        assert_eq!(*vus.lock().unwrap(), 0);
        arret.store(true, Ordering::SeqCst);
        e.reveiller();
    }

    #[cfg_attr(
        target_os = "ios",
        ignore = "le pont vers l'app de bureau n'existe pas sur iOS (pas de MCP) ; le TMPDIR du simulateur dépasse sun_path"
    )]
    #[test]
    fn une_app_muette_rend_le_delai_et_une_adresse_morte_injoignable() {
        let (acces, e, arret) = ecoute_qui_repond(Arc::new(|_: Value| {
            std::thread::sleep(Duration::from_secs(3));
            json!({})
        }));
        let r = demander(
            &acces,
            std::process::id(),
            &json!({}),
            Duration::from_millis(200),
        );
        assert_eq!(r, Err(ErreurPont::Delai));
        arret.store(true, Ordering::SeqCst);
        e.reveiller();
        // L'écoute fermée, son adresse ne mène plus nulle part.
        let adresse = acces.adresse.clone();
        let fin = std::time::Instant::now() + Duration::from_secs(5);
        while Arc::strong_count(&e) > 1 && std::time::Instant::now() < fin {
            std::thread::sleep(Duration::from_millis(10));
        }
        drop(e);
        let morte = Acces {
            adresse,
            jeton: acces.jeton,
        };
        let r = demander(&morte, std::process::id(), &json!({}), DELAI_LECTURE);
        assert!(matches!(r, Err(ErreurPont::Injoignable(_))), "{r:?}");
    }

    #[cfg(unix)]
    #[cfg_attr(
        target_os = "ios",
        ignore = "le pont vers l'app de bureau n'existe pas sur iOS (pas de MCP) ; le TMPDIR du simulateur dépasse sun_path"
    )]
    #[test]
    fn le_socket_est_a_la_personne_seule() {
        use std::os::unix::fs::PermissionsExt;
        let e = Ecoute::ouvrir().unwrap();
        let p = std::path::PathBuf::from(e.adresse());
        let mode = |p: &std::path::Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&p) & 0o077, 0, "socket fermé au groupe et aux autres");
        assert_eq!(mode(p.parent().unwrap()), 0o700);
        // Une adresse hors du dossier du pont ne s'ouvre pas, même existante.
        let ailleurs = Acces {
            adresse: std::env::temp_dir()
                .join("ailleurs.sock")
                .to_string_lossy()
                .into(),
            jeton: jeton().unwrap(),
        };
        assert!(matches!(
            demander(&ailleurs, std::process::id(), &json!({}), DELAI_LECTURE),
            Err(ErreurPont::Injoignable(_))
        ));
        drop(e);
        assert!(!p.exists(), "l'écoute fermée retire son socket");
    }
}
