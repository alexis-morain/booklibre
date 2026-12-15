//! Où vit le socket du pont (I-s4), et rien d'autre.
//!
//! Le pont (`pont`, I-s2) relie l'app qui tient un album ouvert et l'instance
//! `--mcp` que l'IA de la personne a lancée. Les deux doivent nommer **le même
//! dossier**, et ce dossier doit tenir dans un `sun_path` de 104 octets.
//!
//! **Hors bac à sable** (DMG, Windows, Linux) : rien ne change, un dossier
//! `booklibre-pont-<uid>` du dossier temporaire de la personne.
//!
//! **Sous le bac à sable du Mac App Store**, les deux instances sont le même
//! exécutable signé, donc le même conteneur, et le système force `TMPDIR` sur
//! `~/Library/Containers/<id>/Data/tmp/` **même quand le parent en passe un
//! autre** (mesuré le 15/12 : `HOME=/bogus TMPDIR=/tmp/bogus` au lancement,
//! le processus lit le conteneur). Le dossier temporaire est donc commun aux
//! deux, sans app group et sans droit de plus. Mais il est long : avec le nom
//! d'I-s2, `…/Data/tmp/booklibre-pont-501/12345-<16 hex>.sock` fait 110
//! octets pour le compte `alex-pack`, et `bind` échoue. Sous bac à sable, le
//! dossier s'appelle donc `p` (le conteneur est déjà à la personne seule) et
//! le socket `<16 hex>.sock` : 87 octets pour ce compte.
//!
//! Le bac à sable se reconnaît à `APP_SANDBOX_CONTAINER_ID`, que le système
//! pose lui-même au lancement de tout processus sandboxé. Un processus hors
//! bac à sable qui le poserait à la main ne gagnerait rien : il choisirait un
//! nom de dossier plus court sous son propre dossier temporaire.

use std::io;
use std::path::{Path, PathBuf};

/// La plus longue adresse qu'un `sockaddr_un` de macOS porte : 104 octets,
/// le zéro final compris.
pub const LONGUEUR_MAX: usize = 103;

/// Le nom du dossier des sockets sous bac à sable.
pub const DOSSIER_SOUS_BAC: &str = "p";

/// Ce processus tourne-t-il sous un bac à sable ?
pub fn sous_bac_a_sable() -> bool {
    std::env::var_os("APP_SANDBOX_CONTAINER_ID").is_some_and(|v| !v.is_empty())
}

/// Le dossier des sockets, décidé sans rien lire du système : `temp` est le
/// dossier temporaire du processus, `uid` son utilisateur.
pub fn dossier_pour(sous_bac: bool, temp: &Path, uid: u32) -> PathBuf {
    if sous_bac {
        temp.join(DOSSIER_SOUS_BAC)
    } else {
        temp.join(format!("booklibre-pont-{uid}"))
    }
}

/// Le nom du socket dans ce dossier. `pid` et `alea` le rendent unique ; sous
/// bac à sable, l'aléa seul (16 caractères hexadécimaux), pour tenir.
pub fn nom_du_socket(sous_bac: bool, pid: u32, alea: &str) -> String {
    if sous_bac {
        format!("{alea}.sock")
    } else {
        format!("{pid}-{alea}.sock")
    }
}

/// Le chemin du socket, ou une erreur qui dit pourquoi il ne tient pas. Le
/// pont s'en passe alors : l'app reste utilisable, le serveur écrit le
/// fichier quand elle est fermée.
pub fn chemin_du_socket(dossier: &Path, nom: &str) -> io::Result<PathBuf> {
    let p = dossier.join(nom);
    let n = p.as_os_str().len();
    if n > LONGUEUR_MAX {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!(
                "chemin du socket trop long ({n} octets, {LONGUEUR_MAX} au plus) : {}",
                p.display()
            ),
        ));
    }
    Ok(p)
}

/// Une adresse lue dans un marqueur est-elle un socket de `dossier`, et de
/// lui seul ? Le chemin entier compte, pas le seul nom du dossier : sous bac
/// à sable il s'appelle `p`, et n'importe quel dossier `p` ne vaut pas le nôtre.
pub fn adresse_dans(dossier: &Path, adresse: &Path) -> bool {
    adresse.parent() == Some(dossier)
        && adresse.extension().is_some_and(|e| e == "sock")
        && adresse
            .file_name()
            .is_some_and(|n| !n.to_string_lossy().starts_with('.'))
}

/// Une adresse lue dans un marqueur, vue de ce processus : un socket de notre
/// dossier. **Sous bac à sable, le chemin entier** : le système y force
/// `TMPDIR` sur le conteneur, donc l'app et le serveur nomment le même
/// dossier, et un dossier `p` d'ailleurs ne vaut pas le nôtre. **Hors bac à
/// sable, le nom du dossier** (`booklibre-pont-<uid>`), comme I-s2 : le client
/// IA qui lance le serveur peut lui donner un autre `TMPDIR` que celui de
/// l'app. Dans les deux cas, `pont::connecter` vérifie ensuite que le dossier
/// est à nous, en `0700`, et que le pair est de notre uid.
#[cfg(unix)]
pub fn adresse_permise(adresse: &Path) -> bool {
    adresse_permise_pour(sous_bac_a_sable(), &dossier(), adresse)
}

/// [`adresse_permise`], décidée sans rien lire du système.
pub fn adresse_permise_pour(sous_bac: bool, dossier: &Path, adresse: &Path) -> bool {
    if sous_bac {
        return adresse_dans(dossier, adresse);
    }
    adresse.parent().and_then(|p| p.file_name()) == dossier.file_name()
        && adresse_dans(adresse.parent().unwrap_or(dossier), adresse)
}

/// Le dossier des sockets de ce processus.
#[cfg(unix)]
pub fn dossier() -> PathBuf {
    // SAFETY: geteuid ne peut pas échouer.
    let uid = unsafe { libc::geteuid() };
    dossier_pour(sous_bac_a_sable(), &std::env::temp_dir(), uid)
}

/// Le nom du dossier des sockets de ce processus, sans son parent : ce que
/// `pont::connecter` compare au parent d'une adresse lue dans un marqueur.
#[cfg(unix)]
pub fn nom_du_dossier() -> String {
    dossier()
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    const CONTENEUR_TMP: &str = "/Users/alex-pack/Library/Containers/fr.morain.colophon/Data/tmp/";

    #[test]
    fn hors_bac_a_sable_le_lieu_d_i_s2_ne_change_pas() {
        let t = Path::new("/var/folders/1f/x/T/");
        assert_eq!(
            dossier_pour(false, t, 501),
            Path::new("/var/folders/1f/x/T/booklibre-pont-501")
        );
        assert_eq!(
            nom_du_socket(false, 4242, "0123456789abcdef"),
            "4242-0123456789abcdef.sock"
        );
    }

    /// La mesure du 15/12 : sous bac à sable, le nom d'I-s2 ne tient pas.
    #[test]
    fn sous_bac_a_sable_le_nom_d_i_s2_depasserait_sun_path() {
        let long = dossier_pour(false, Path::new(CONTENEUR_TMP), 501).join(nom_du_socket(
            false,
            12345,
            "0123456789abcdef",
        ));
        assert_eq!(long.as_os_str().len(), 110);
        assert!(chemin_du_socket(
            &dossier_pour(false, Path::new(CONTENEUR_TMP), 501),
            &nom_du_socket(false, 12345, "0123456789abcdef")
        )
        .is_err());
    }

    #[test]
    fn sous_bac_a_sable_le_socket_tient_dans_le_conteneur() {
        let d = dossier_pour(true, Path::new(CONTENEUR_TMP), 501);
        assert_eq!(
            d,
            Path::new("/Users/alex-pack/Library/Containers/fr.morain.colophon/Data/tmp/p")
        );
        let p = chemin_du_socket(&d, &nom_du_socket(true, 12345, "0123456789abcdef")).unwrap();
        assert_eq!(p.as_os_str().len(), 87);
        assert!(p.starts_with(CONTENEUR_TMP));
    }

    /// Le plus long nom de compte qui tient : 25 caractères. Au-delà, une
    /// erreur qui le dit, jamais un `bind` qui tronque.
    #[test]
    fn un_nom_de_compte_trop_long_est_refuse_en_clair() {
        let tmp = |compte: &str| {
            PathBuf::from(format!(
                "/Users/{compte}/Library/Containers/fr.morain.colophon/Data/tmp/"
            ))
        };
        let nom = nom_du_socket(true, 1, "0123456789abcdef");
        let tient = "a".repeat(25);
        assert!(chemin_du_socket(&dossier_pour(true, &tmp(&tient), 501), &nom).is_ok());
        let deborde = "a".repeat(26);
        let e = chemin_du_socket(&dossier_pour(true, &tmp(&deborde), 501), &nom).unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::InvalidInput);
        assert!(e.to_string().contains("104") || e.to_string().contains("103"));
    }

    #[cfg(unix)]
    #[test]
    fn le_nom_du_dossier_est_celui_du_dossier() {
        assert_eq!(
            Some(nom_du_dossier().as_str()),
            dossier().file_name().and_then(|n| n.to_str())
        );
    }

    #[test]
    fn seule_une_adresse_du_dossier_meme_est_permise() {
        let d = Path::new("/Users/x/Library/Containers/fr.morain.colophon/Data/tmp/p");
        assert!(adresse_dans(d, &d.join("0123456789abcdef.sock")));
        assert!(!adresse_dans(d, Path::new("/tmp/p/0123456789abcdef.sock")));
        assert!(!adresse_dans(d, &d.join("sous/x.sock")));
        assert!(!adresse_dans(d, &d.join("x.txt")));
        assert!(!adresse_dans(d, &d.join("../p/x.sock")));
    }

    #[test]
    fn hors_bac_a_sable_le_nom_du_dossier_suffit_comme_avant() {
        let d = Path::new("/var/folders/x/T/booklibre-pont-501");
        let autre_tmp = Path::new("/tmp/claude/booklibre-pont-501/42-0123456789abcdef.sock");
        assert!(adresse_permise_pour(false, d, autre_tmp));
        assert!(!adresse_permise_pour(
            false,
            d,
            Path::new("/tmp/booklibre-pont-502/x.sock")
        ));
        assert!(!adresse_permise_pour(false, d, &d.join("x.txt")));
        // Sous bac à sable, un autre dossier `p` ne passe pas.
        let p = Path::new("/c/Data/tmp/p");
        assert!(adresse_permise_pour(
            true,
            p,
            &p.join("0123456789abcdef.sock")
        ));
        assert!(!adresse_permise_pour(
            true,
            p,
            Path::new("/tmp/p/0123456789abcdef.sock")
        ));
    }
}
