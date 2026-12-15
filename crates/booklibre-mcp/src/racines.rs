//! Le périmètre des fichiers (décision 3) : tout ce que le serveur lit ou
//! écrit d'un album est sous une des racines, liens symboliques résolus avant
//! la comparaison. Le dossier de photos que lit `compose_album` est la seule
//! exception, et il n'est que lu.

use crate::erreur::Erreur;
use std::path::{Component, Path, PathBuf};

pub struct Racines {
    /// Canonisées, donc absolues et sans lien.
    liste: Vec<PathBuf>,
}

impl Racines {
    /// Les racines données à la ligne de commande. Une racine qui n'existe
    /// pas est une faute de frappe : refusée au lancement plutôt que de
    /// laisser un serveur qui ne voit rien.
    pub fn donnees(chemins: &[PathBuf]) -> Result<Racines, String> {
        let mut liste = Vec::new();
        for c in chemins {
            let r = c
                .canonicalize()
                .map_err(|e| format!("--racine {} : {e}", c.display()))?;
            if !r.is_dir() {
                return Err(format!("--racine {} : not a folder", c.display()));
            }
            if !liste.contains(&r) {
                liste.push(r);
            }
        }
        Ok(Racines { liste })
    }

    /// Sans racine : les dossiers où l'app range ses albums, ceux qui existent.
    pub fn par_defaut() -> Racines {
        let liste = booklibre_core::maison::dossiers_des_albums()
            .into_iter()
            .filter_map(|d| d.canonicalize().ok())
            .filter(|d| d.is_dir())
            .collect();
        Racines { liste }
    }

    pub fn liste(&self) -> &[PathBuf] {
        &self.liste
    }

    fn dedans(&self, p: &Path) -> bool {
        self.liste.iter().any(|r| p.starts_with(r))
    }

    fn hors(&self, demande: &str) -> Erreur {
        Erreur::new(
            "outside_roots",
            format!(
                "{demande} is outside the allowed roots ({}). Start the server with --racine <folder> to allow it.",
                self.liste
                    .iter()
                    .map(|r| r.display().to_string())
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        )
    }

    /// Le dossier d'un album existant : un chemin absolu, ou un nom de dossier
    /// (ou un chemin relatif) à chercher sous les racines. **Un nom qui désigne
    /// deux albums est refusé** (`album_ambiguous`, avec les chemins parmi
    /// lesquels choisir) : le serveur ne devine jamais lequel écrire. Refusé
    /// aussi hors des racines, sans `album.json`, ou absent.
    pub fn album(&self, demande: &str) -> Result<PathBuf, Erreur> {
        if demande.trim().is_empty() {
            return Err(Erreur::argument(
                "album",
                "empty. Give a folder name (list_albums lists them) or an absolute path.",
            ));
        }
        let p = Path::new(demande);
        let mut candidats: Vec<PathBuf> = if p.is_absolute() {
            vec![p.to_path_buf()]
        } else {
            self.liste.iter().map(|r| r.join(p)).collect()
        };
        // Un nom seul peut aussi être celui d'une racine qui est elle-même un album.
        if !p.is_absolute() && p.components().count() == 1 {
            candidats.extend(
                self.liste
                    .iter()
                    .filter(|r| r.file_name().is_some_and(|n| n == p.as_os_str()))
                    .cloned(),
            );
        }
        let mut hors = false;
        let mut sans_album = false;
        let mut trouvees: Vec<PathBuf> = Vec::new();
        for c in candidats {
            let Ok(canon) = c.canonicalize() else {
                continue;
            };
            if !self.dedans(&canon) {
                hors = true;
                continue;
            }
            let dir = if canon.is_file() && canon.file_name().is_some_and(|n| n == "album.json") {
                canon
                    .parent()
                    .expect("un fichier a un parent")
                    .to_path_buf()
            } else {
                canon
            };
            if !dir.join("album.json").is_file() {
                sans_album = true;
                continue;
            }
            if !trouvees.contains(&dir) {
                trouvees.push(dir);
            }
        }
        match trouvees.len() {
            1 => Ok(trouvees.remove(0)),
            0 if hors => Err(self.hors(demande)),
            0 if sans_album => Err(Erreur::new(
                "no_album_here",
                format!("{demande}: no album.json in this folder. list_albums lists the albums."),
            )),
            0 => Err(Erreur::new(
                "album_not_found",
                format!("album not found: {demande}. list_albums lists the albums in the roots."),
            )),
            _ => {
                let chemins: Vec<String> = trouvees
                    .iter()
                    .map(|t| t.to_string_lossy().to_string())
                    .collect();
                Err(Erreur::new(
                    "album_ambiguous",
                    format!(
                        "{demande} names {} albums: pass the absolute path of the one you mean.",
                        chemins.len()
                    ),
                )
                .avec(serde_json::json!({"candidates": chemins})))
            }
        }
    }

    /// Le dossier où composer un album neuf. `demande` absent : un dossier
    /// neuf dans la première racine, nommé d'après les photos (`-2`, `-3`…
    /// s'il est pris). Donné : son parent doit exister sous une racine, et le
    /// dossier ne doit pas déjà porter un album. Jamais créé ici.
    pub fn nouveau(&self, demande: Option<&str>, nom: &str) -> Result<PathBuf, Erreur> {
        let premiere = self.liste.first().ok_or_else(|| {
            Erreur::new(
                "no_root",
                "no root to write the album in: start the server with --racine <folder>",
            )
        })?;
        let Some(demande) = demande else {
            let base = nom_propre(nom);
            for i in 1.. {
                let essai = if i == 1 {
                    premiere.join(&base)
                } else {
                    premiere.join(format!("{base}-{i}"))
                };
                if !essai.exists() {
                    return Ok(essai);
                }
            }
            unreachable!()
        };
        let p = Path::new(demande);
        let p = if p.is_absolute() {
            p.to_path_buf()
        } else {
            premiere.join(p)
        };
        // Le dernier composant est un nom, jamais `..` : le parent canonisé
        // porte alors toute la décision.
        let Some(Component::Normal(fin)) = p.components().next_back() else {
            return Err(self.hors(demande));
        };
        let parent = p
            .parent()
            .and_then(|d| d.canonicalize().ok())
            .ok_or_else(|| {
                Erreur::argument(
                    "out",
                    format!("{demande}: its parent folder does not exist"),
                )
            })?;
        let cible = parent.join(fin);
        let cible = cible.canonicalize().unwrap_or(cible);
        if !self.dedans(&cible) {
            return Err(self.hors(demande));
        }
        if cible.join("album.json").exists() {
            return Err(Erreur::argument(
                "out",
                format!("{demande} already holds an album: an album is never written over another"),
            ));
        }
        if cible.exists() && !cible.is_dir() {
            return Err(Erreur::argument(
                "out",
                format!("{demande} is a file, not a folder"),
            ));
        }
        Ok(cible)
    }

    /// Les albums des racines : une racine qui est elle-même un album, et
    /// ses sous-dossiers directs qui en sont un. Un sous-dossier qui mène
    /// hors des racines par un lien n'en est pas.
    pub fn albums(&self) -> Vec<PathBuf> {
        let mut out = Vec::new();
        for r in &self.liste {
            if r.join("album.json").is_file() {
                out.push(r.clone());
            }
            let Ok(lecture) = std::fs::read_dir(r) else {
                continue;
            };
            for e in lecture.flatten() {
                if e.file_name().to_string_lossy().starts_with('.') {
                    continue;
                }
                let Ok(canon) = e.path().canonicalize() else {
                    continue;
                };
                if canon.is_dir()
                    && self.dedans(&canon)
                    && canon.join("album.json").is_file()
                    && !out.contains(&canon)
                {
                    out.push(canon);
                }
            }
        }
        out
    }
}

/// Un nom de dossier tiré d'un nom de dossier de photos : ce qui n'est ni
/// lettre, ni chiffre, ni `-_ ` devient `-`.
fn nom_propre(nom: &str) -> String {
    let n: String = nom
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || matches!(c, '-' | '_' | ' ') {
                c
            } else {
                '-'
            }
        })
        .collect();
    let n = n.trim().trim_start_matches('.').to_string();
    if n.is_empty() {
        "album".into()
    } else {
        n
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(nom: &str) -> PathBuf {
        let d =
            std::env::temp_dir().join(format!("booklibre-racines-{nom}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d.canonicalize().unwrap()
    }

    #[test]
    fn un_album_se_trouve_par_chemin_ou_par_nom() {
        let r = temp("trouve");
        std::fs::create_dir_all(r.join("a")).unwrap();
        std::fs::write(r.join("a/album.json"), "{}").unwrap();
        let racines = Racines::donnees(std::slice::from_ref(&r)).unwrap();
        assert_eq!(racines.album("a").unwrap(), r.join("a"));
        assert_eq!(
            racines.album(r.join("a").to_str().unwrap()).unwrap(),
            r.join("a")
        );
        assert_eq!(
            racines
                .album(r.join("a/album.json").to_str().unwrap())
                .unwrap(),
            r.join("a")
        );
        assert!(racines.album("b").is_err());
        assert!(racines.album("../x").is_err());
        assert_eq!(racines.albums(), vec![r.join("a")]);
    }

    #[test]
    fn un_nouvel_album_ne_s_ecrit_ni_dehors_ni_par_dessus() {
        let r = temp("nouveau");
        let racines = Racines::donnees(std::slice::from_ref(&r)).unwrap();
        assert_eq!(
            racines.nouveau(None, "Corse 2013").unwrap(),
            r.join("Corse 2013")
        );
        std::fs::create_dir_all(r.join("Corse 2013")).unwrap();
        assert_eq!(
            racines.nouveau(None, "Corse 2013").unwrap(),
            r.join("Corse 2013-2")
        );
        assert_eq!(racines.nouveau(None, "../..").unwrap(), r.join("-----"));
        std::fs::write(r.join("Corse 2013/album.json"), "{}").unwrap();
        assert!(racines.nouveau(Some("Corse 2013"), "x").is_err());
        assert!(racines.nouveau(Some("../dehors"), "x").is_err());
        assert!(racines.nouveau(Some("sous/dossier"), "x").is_err());
        assert_eq!(racines.nouveau(Some("neuf"), "x").unwrap(), r.join("neuf"));
    }
}
