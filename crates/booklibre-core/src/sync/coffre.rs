//! Le jeton de connexion et son trousseau.
//!
//! Le jeton ouvre toutes les photos d'une personne : il vit dans le trousseau
//! du système et nulle part ailleurs, ni fichier, ni journal, ni fenêtre. Il
//! n'est pas synchronisé par iCloud ni par un domaine Windows : chaque appareil
//! se connecte pour lui-même et se déconnecte seul.

use super::{Erreur, Res};
use crate::relais::Mode;
use serde::{Deserialize, Serialize};

/// Un jeton du serveur. Ni `Serialize`, ni `Display` ; `Debug` rend `***`.
#[derive(Clone, PartialEq, Eq)]
pub struct Jeton(String);

impl Jeton {
    /// `bls1_` puis des lettres, chiffres, `-` ou `_` : rien qui puisse
    /// s'échapper d'un en-tête.
    pub(super) fn lire(s: &str) -> Option<Self> {
        let reste = s.strip_prefix("bls1_")?;
        let bon = (16..=256).contains(&reste.len())
            && reste
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
        bon.then(|| Jeton(s.to_string()))
    }

    pub(super) fn en_tete(&self) -> String {
        format!("Bearer {}", self.0)
    }
}

impl std::fmt::Debug for Jeton {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("***")
    }
}

/// La session de cet appareil : le jeton, et l'adresse à montrer.
#[derive(Clone, PartialEq, Eq)]
pub struct Session {
    pub email: String,
    pub(super) jeton: Jeton,
}

impl std::fmt::Debug for Session {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Session(***)")
    }
}

/// Ce que porte l'entrée du trousseau. Privé : c'est la seule forme écrite du
/// jeton, et elle ne va que dans [`Coffre::poser`].
#[derive(Serialize, Deserialize)]
struct Entree {
    email: String,
    jeton: String,
}

/// Un endroit où garder une valeur secrète.
pub trait Coffre: Send + Sync {
    fn lire(&self) -> Res<Option<Vec<u8>>>;
    fn poser(&self, valeur: &[u8]) -> Res<()>;
    /// Vider un coffre vide réussit.
    fn vider(&self) -> Res<()>;
}

/// La session gardée. Une entrée illisible vaut « déconnecté ».
pub fn session(coffre: &dyn Coffre) -> Res<Option<Session>> {
    Ok(coffre.lire()?.and_then(|v| {
        let e: Entree = serde_json::from_slice(&v).ok()?;
        Some(Session {
            email: e.email,
            jeton: Jeton::lire(&e.jeton)?,
        })
    }))
}

pub(super) fn garder(coffre: &dyn Coffre, s: &Session) -> Res<()> {
    let v = serde_json::to_vec(&Entree {
        email: s.email.clone(),
        jeton: s.jeton.0.clone(),
    })
    .map_err(|_| Erreur::Trousseau("entrée illisible".into()))?;
    coffre.poser(&v)
}

/// Le nom de l'entrée : l'essai et le réel ont chacun la leur.
#[allow(dead_code)] // Linux n'a pas de trousseau.
const fn service(mode: Mode) -> &'static str {
    match mode {
        Mode::Sandbox => "Booklibre synchro (essai)",
        Mode::Reel => "Booklibre synchro",
    }
}

/// Le trousseau du système.
pub struct Trousseau {
    #[allow(dead_code)]
    service: &'static str,
}

impl Trousseau {
    pub fn new(mode: Mode) -> Self {
        Trousseau {
            service: service(mode),
        }
    }

    /// Une entrée à part, pour l'essai du vrai trousseau.
    #[cfg(test)]
    pub(super) fn essai(service: &'static str) -> Self {
        Trousseau { service }
    }
}

#[cfg(any(target_os = "macos", target_os = "ios"))]
mod systeme {
    use super::*;
    use security_framework::passwords::{
        delete_generic_password_options, generic_password, set_generic_password_options,
        PasswordOptions,
    };

    const COMPTE: &str = "session";
    /// `errSecItemNotFound`.
    const ABSENT: i32 = -25300;

    fn erreur(e: security_framework::base::Error) -> Erreur {
        Erreur::Trousseau(format!("code {}", e.code()))
    }

    impl Trousseau {
        fn options(&self) -> PasswordOptions {
            let mut o = PasswordOptions::new_generic_password(self.service, COMPTE);
            o.set_access_synchronized(Some(false));
            o
        }
    }

    impl Coffre for Trousseau {
        fn lire(&self) -> Res<Option<Vec<u8>>> {
            match generic_password(self.options()) {
                Ok(v) => Ok(Some(v)),
                Err(e) if e.code() == ABSENT => Ok(None),
                Err(e) => Err(erreur(e)),
            }
        }

        fn poser(&self, valeur: &[u8]) -> Res<()> {
            #[allow(unused_mut)]
            let mut o = self.options();
            // Sur iPhone : lisible une fois le téléphone déverrouillé, et
            // absent d'une sauvegarde restaurée ailleurs. Le trousseau de
            // session du Mac ne connaît pas cette classe : elle demande un
            // droit que l'app n'a pas.
            #[cfg(target_os = "ios")]
            {
                use security_framework::access_control::{ProtectionMode, SecAccessControl};
                // Une mise à jour garde la protection d'avant : repartir de rien.
                self.vider()?;
                o.set_access_control(
                    SecAccessControl::create_with_protection(
                        Some(ProtectionMode::AccessibleAfterFirstUnlockThisDeviceOnly),
                        0,
                    )
                    .map_err(erreur)?,
                );
            }
            set_generic_password_options(valeur, o).map_err(erreur)
        }

        fn vider(&self) -> Res<()> {
            match delete_generic_password_options(self.options()) {
                Ok(()) => Ok(()),
                Err(e) if e.code() == ABSENT => Ok(()),
                Err(e) => Err(erreur(e)),
            }
        }
    }
}

#[cfg(windows)]
mod systeme {
    use super::*;
    use windows_sys::Win32::Foundation::{GetLastError, ERROR_NOT_FOUND};
    use windows_sys::Win32::Security::Credentials::{
        CredDeleteW, CredFree, CredReadW, CredWriteW, CREDENTIALW, CRED_PERSIST_LOCAL_MACHINE,
        CRED_TYPE_GENERIC,
    };

    fn large(s: &str) -> Vec<u16> {
        s.encode_utf16().chain([0]).collect()
    }

    impl Coffre for Trousseau {
        fn lire(&self) -> Res<Option<Vec<u8>>> {
            let cible = large(self.service);
            let mut p: *mut CREDENTIALW = std::ptr::null_mut();
            // SAFETY: `cible` finit par un zéro et vit pendant l'appel ; `p` est
            // rendu par Windows et libéré plus bas par `CredFree`.
            if unsafe { CredReadW(cible.as_ptr(), CRED_TYPE_GENERIC, 0, &mut p) } == 0 {
                // SAFETY: lecture du dernier code d'erreur du fil.
                return match unsafe { GetLastError() } {
                    ERROR_NOT_FOUND => Ok(None),
                    c => Err(Erreur::Trousseau(format!("code {c}"))),
                };
            }
            // SAFETY: l'appel a réussi : `p` vise une entrée valide, dont le
            // contenu compte `CredentialBlobSize` octets. Copié avant `CredFree`.
            let v = unsafe {
                let c = &*p;
                let v = if c.CredentialBlob.is_null() {
                    Vec::new()
                } else {
                    std::slice::from_raw_parts(c.CredentialBlob, c.CredentialBlobSize as usize)
                        .to_vec()
                };
                CredFree(p as *const _);
                v
            };
            Ok(Some(v))
        }

        fn poser(&self, valeur: &[u8]) -> Res<()> {
            let mut cible = large(self.service);
            let mut nom = large("session");
            let mut octets = valeur.to_vec();
            // SAFETY: une structure C de nombres et de pointeurs, tous nuls.
            let mut c: CREDENTIALW = unsafe { std::mem::zeroed() };
            c.Type = CRED_TYPE_GENERIC;
            c.TargetName = cible.as_mut_ptr();
            c.UserName = nom.as_mut_ptr();
            c.CredentialBlobSize = octets.len() as u32;
            c.CredentialBlob = octets.as_mut_ptr();
            // Cette machine seulement : `ENTERPRISE` suivrait la personne sur
            // tout le domaine.
            c.Persist = CRED_PERSIST_LOCAL_MACHINE;
            // SAFETY: tous les pointeurs visent des tampons vivants.
            if unsafe { CredWriteW(&c, 0) } == 0 {
                // SAFETY: lecture du dernier code d'erreur du fil.
                let e = unsafe { GetLastError() };
                return Err(Erreur::Trousseau(format!("code {e}")));
            }
            Ok(())
        }

        fn vider(&self) -> Res<()> {
            let cible = large(self.service);
            // SAFETY: `cible` finit par un zéro et vit pendant l'appel.
            if unsafe { CredDeleteW(cible.as_ptr(), CRED_TYPE_GENERIC, 0) } == 0 {
                // SAFETY: lecture du dernier code d'erreur du fil.
                return match unsafe { GetLastError() } {
                    ERROR_NOT_FOUND => Ok(()),
                    c => Err(Erreur::Trousseau(format!("code {c}"))),
                };
            }
            Ok(())
        }
    }
}

/// Ailleurs, aucun trousseau : pas de session, donc pas de synchro. Jamais un
/// fichier à la place.
#[cfg(not(any(target_os = "macos", target_os = "ios", windows)))]
mod systeme {
    use super::*;

    impl Coffre for Trousseau {
        fn lire(&self) -> Res<Option<Vec<u8>>> {
            Ok(None)
        }
        fn poser(&self, _: &[u8]) -> Res<()> {
            Err(Erreur::Trousseau("aucun sur ce système".into()))
        }
        fn vider(&self) -> Res<()> {
            Ok(())
        }
    }
}
