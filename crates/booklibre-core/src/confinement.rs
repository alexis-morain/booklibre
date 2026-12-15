//! Le seul chemin par lequel un nom lu dans un fichier d'album devient un
//! chemin sur le disque.
//!
//! `album.json` se répare à la main, se reçoit d'un autre, et une IA l'écrit
//! par le serveur MCP : un `src` de photo y est une donnée, pas un chemin sûr.
//! Joint tel quel à `album.root`, `/Users/x/.ssh/id_ed25519`, `../../secret.jpg`
//! ou un lien posé dans le dossier font lire un fichier que l'album n'a jamais
//! nommé, et le PDF l'embarque. Même règle pour une police posée à côté
//! d'`album.json` ou une vignette du cache.
//!
//! La règle, dans cet ordre :
//!
//! 1. **lexicale** : un chemin vide, un octet nul, un chemin absolu (ou à
//!    préfixe de lecteur sous Windows) et toute composante `..` sont refusés,
//!    même un `..` qui resterait dedans (`a/../b.jpg`) : aucun `src` écrit par
//!    Booklibre n'en porte, et un refus net vaut mieux qu'une normalisation ;
//! 2. **sur le disque** : quand le fichier existe, son chemin canonique (liens
//!    suivis) doit commencer par le chemin canonique de la racine. Un lien qui
//!    reste dans la racine passe, un lien qui en sort est refusé ;
//! 3. un fichier absent n'a rien à lire : le chemin rendu est celui d'avant,
//!    et l'appelant dit « introuvable » comme il le faisait déjà.
//!
//! Ce qui est rendu est toujours `racine.join(relatif)`, **jamais** la forme
//! canonique : la clé du cache de vignettes hache ce chemin, et un album
//! légitime doit rendre les mêmes octets qu'avant.
//!
//! La racine elle-même (`album.root`) n'est pas jugée ici : c'est le dossier
//! que la personne a choisi, n'importe où sur le disque (un disque externe, un
//! dossier rouvert par marque-page sous le bac à sable). On confine ce qui
//! est *sous* elle.

use std::fmt;
use std::path::{Component, Path, PathBuf};

/// Pourquoi un chemin est refusé.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refus {
    /// Vide, `.` seul, ou un octet nul.
    Vide,
    /// Absolu, ou à préfixe de lecteur.
    Absolu,
    /// Une composante `..`.
    Remonte,
    /// Le fichier existe, mais un lien le fait sortir de la racine.
    HorsRacine,
}

/// Un chemin refusé, avec ce qu'il disait : l'erreur se lit sans le code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheminRefuse {
    pub chemin: String,
    pub refus: Refus,
}

impl fmt::Display for CheminRefuse {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let raison = match self.refus {
            Refus::Vide => "nom vide",
            Refus::Absolu => "chemin absolu",
            Refus::Remonte => "le chemin remonte d'un dossier (..)",
            Refus::HorsRacine => "un lien symbolique sort du dossier",
        };
        write!(
            f,
            "chemin refusé dans l'album : {:?} ({raison})",
            self.chemin
        )
    }
}

impl std::error::Error for CheminRefuse {}

/// Une racine, canonisée une fois pour tous les chemins qu'on y joint.
#[derive(Debug, Clone)]
pub struct Racine {
    lexicale: PathBuf,
    /// `None` quand la racine n'existe pas : rien ne s'y lit, seule la règle
    /// lexicale s'applique.
    canonique: Option<PathBuf>,
}

impl Racine {
    pub fn new(racine: &Path) -> Self {
        Racine {
            lexicale: racine.to_path_buf(),
            canonique: racine.canonicalize().ok(),
        }
    }

    /// La racine telle qu'on l'a donnée.
    pub fn chemin_racine(&self) -> &Path {
        &self.lexicale
    }

    /// `relatif` sous la racine, ou la raison du refus.
    pub fn chemin(&self, relatif: &str) -> Result<PathBuf, CheminRefuse> {
        let refus = |refus| CheminRefuse {
            chemin: relatif.to_string(),
            refus,
        };
        lexical(relatif).map_err(refus)?;
        let joint = self.lexicale.join(relatif);
        if let (Some(racine), Ok(cible)) = (&self.canonique, joint.canonicalize()) {
            if !cible.starts_with(racine) {
                return Err(refus(Refus::HorsRacine));
            }
        }
        Ok(joint)
    }
}

/// [`Racine::chemin`] pour un seul nom.
pub fn dans(racine: &Path, relatif: &str) -> Result<PathBuf, CheminRefuse> {
    Racine::new(racine).chemin(relatif)
}

/// La règle lexicale seule : ce que le texte dit, sans toucher au disque.
fn lexical(relatif: &str) -> Result<(), Refus> {
    if relatif.is_empty() || relatif.contains('\0') {
        return Err(Refus::Vide);
    }
    let p = Path::new(relatif);
    if p.is_absolute() || p.has_root() {
        return Err(Refus::Absolu);
    }
    let mut nom = false;
    for c in p.components() {
        match c {
            Component::Normal(_) => nom = true,
            Component::CurDir => {}
            Component::ParentDir => return Err(Refus::Remonte),
            Component::RootDir | Component::Prefix(_) => return Err(Refus::Absolu),
        }
    }
    if !nom {
        return Err(Refus::Vide);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn dossier(nom: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!(
            "booklibre-confinement-{nom}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn refus(r: Result<PathBuf, CheminRefuse>) -> Refus {
        r.expect_err("devait être refusé").refus
    }

    #[test]
    fn un_chemin_absolu_est_refuse() {
        let base = dossier("absolu");
        let dehors = base.join("dehors.jpg");
        fs::write(&dehors, b"x").unwrap();
        let racine = base.join("photos");
        fs::create_dir_all(&racine).unwrap();
        assert_eq!(
            refus(dans(&racine, dehors.to_str().unwrap())),
            Refus::Absolu
        );
        assert_eq!(refus(dans(&racine, "/etc/passwd")), Refus::Absolu);
        #[cfg(windows)]
        {
            assert_eq!(refus(dans(&racine, "C:\\Windows\\win.ini")), Refus::Absolu);
            assert_eq!(refus(dans(&racine, "C:secret.jpg")), Refus::Absolu);
            assert_eq!(refus(dans(&racine, "\\secret.jpg")), Refus::Absolu);
            assert_eq!(refus(dans(&racine, "\\\\?\\C:\\x.jpg")), Refus::Absolu);
            assert_eq!(
                refus(dans(&racine, "\\\\srv\\partage\\x.jpg")),
                Refus::Absolu
            );
            assert_eq!(refus(dans(&racine, "a\\..\\..\\x.jpg")), Refus::Remonte);
        }
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn un_point_point_est_refuse_meme_s_il_reste_dedans() {
        let base = dossier("remonte");
        let racine = base.join("photos");
        fs::create_dir_all(racine.join("a")).unwrap();
        fs::write(base.join("secret.jpg"), b"x").unwrap();
        fs::write(racine.join("b.jpg"), b"x").unwrap();
        for mauvais in ["../secret.jpg", "a/../../secret.jpg", "a/../b.jpg", ".."] {
            assert_eq!(refus(dans(&racine, mauvais)), Refus::Remonte, "{mauvais}");
        }
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn un_nom_vide_est_refuse() {
        let racine = Path::new("/nulle/part");
        for mauvais in ["", ".", "./", "a\0b"] {
            assert_eq!(refus(dans(racine, mauvais)), Refus::Vide, "{mauvais:?}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn un_lien_qui_sort_est_refuse_et_un_lien_qui_reste_passe() {
        let base = dossier("liens");
        let racine = base.join("photos");
        fs::create_dir_all(racine.join("sous")).unwrap();
        let dehors = base.join("dehors");
        fs::create_dir_all(&dehors).unwrap();
        fs::write(dehors.join("secret.jpg"), b"x").unwrap();
        fs::write(racine.join("vraie.jpg"), b"x").unwrap();
        std::os::unix::fs::symlink(dehors.join("secret.jpg"), racine.join("lien.jpg")).unwrap();
        std::os::unix::fs::symlink(&dehors, racine.join("tunnel")).unwrap();
        std::os::unix::fs::symlink(racine.join("vraie.jpg"), racine.join("sous/alias.jpg"))
            .unwrap();

        assert_eq!(refus(dans(&racine, "lien.jpg")), Refus::HorsRacine);
        assert_eq!(refus(dans(&racine, "tunnel/secret.jpg")), Refus::HorsRacine);
        assert_eq!(
            dans(&racine, "sous/alias.jpg").unwrap(),
            racine.join("sous/alias.jpg")
        );
        let _ = fs::remove_dir_all(&base);
    }

    /// Les albums d'avant : une photo d'un sous-dossier, une photo absente,
    /// une racine atteinte par un lien (`/tmp` sous macOS). Le chemin rendu
    /// est celui que les lecteurs joignaient déjà, à l'octet.
    #[test]
    fn les_chemins_legitimes_passent_tels_quels() {
        let base = dossier("legitimes");
        let racine = base.join("photos");
        fs::create_dir_all(racine.join("Jour 1")).unwrap();
        fs::write(racine.join("IMG_0001.jpg"), b"x").unwrap();
        fs::write(racine.join("Jour 1/IMG_0002.HEIC"), b"x").unwrap();
        let r = Racine::new(&racine);
        assert_eq!(
            r.chemin("IMG_0001.jpg").unwrap(),
            racine.join("IMG_0001.jpg")
        );
        assert_eq!(
            r.chemin("Jour 1/IMG_0002.HEIC").unwrap(),
            racine.join("Jour 1/IMG_0002.HEIC")
        );
        assert_eq!(
            r.chemin("./IMG_0001.jpg").unwrap(),
            racine.join("./IMG_0001.jpg")
        );
        assert_eq!(r.chemin("absente.jpg").unwrap(), racine.join("absente.jpg"));
        // Une racine absente : rien à lire, la règle lexicale seule.
        assert!(dans(&base.join("partie"), "a.jpg").is_ok());
        #[cfg(unix)]
        {
            let par_un_lien = base.join("raccourci");
            std::os::unix::fs::symlink(&racine, &par_un_lien).unwrap();
            assert_eq!(
                dans(&par_un_lien, "IMG_0001.jpg").unwrap(),
                par_un_lien.join("IMG_0001.jpg")
            );
        }
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn le_refus_se_lit() {
        let e = dans(Path::new("/x"), "../y.jpg").unwrap_err();
        let t = e.to_string();
        assert!(t.contains("../y.jpg") && t.contains(".."), "{t}");
    }
}
