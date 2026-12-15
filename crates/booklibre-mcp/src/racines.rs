//! Le périmètre des fichiers (décision 3) : tout ce que le serveur lit ou
//! écrit d'un album est sous une des racines, liens symboliques résolus avant
//! la comparaison. Le dossier de photos que lit `compose_album` est la seule
//! exception, et il n'est que lu.

use crate::bac::{self, BacASable};
use crate::erreur::Erreur;
use std::collections::HashSet;
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex};

pub struct Racines {
    /// Canonisées, donc absolues et sans lien.
    liste: Vec<PathBuf>,
    /// Sous le bac à sable du Mac App Store, ce que l'app prête au serveur
    /// pour ouvrir les dossiers de photos (`bac`). Absent ailleurs : rien ne
    /// change pour le DMG, Windows ni `cargo install`.
    bac: Option<Arc<dyn BacASable>>,
    /// Les albums dont le marque-page est ouvert : une fois par processus. Un
    /// échec n'est pas retenu, pour que la personne puisse réparer l'accès
    /// dans l'app pendant que l'IA attend.
    ouverts: Mutex<HashSet<PathBuf>>,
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
        Ok(Racines::de(liste))
    }

    fn de(liste: Vec<PathBuf>) -> Racines {
        Racines {
            liste,
            bac: None,
            ouverts: Mutex::new(HashSet::new()),
        }
    }

    /// Les mêmes racines, sous le bac à sable que l'app décrit.
    pub fn avec_bac(mut self, bac: Arc<dyn BacASable>) -> Racines {
        self.bac = Some(bac);
        self
    }

    /// Sans racine : les dossiers où l'app range ses albums, ceux qui existent
    /// et se lisent. Sous le bac à sable, celui du DMG existe peut-être mais
    /// ne se lit pas : il n'est pas une racine.
    pub fn par_defaut() -> Racines {
        let liste = booklibre_core::maison::dossiers_des_albums()
            .into_iter()
            .filter_map(|d| d.canonicalize().ok())
            .filter(|d| d.is_dir() && bac::lisible(d))
            .collect();
        Racines::de(liste)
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
            1 => {
                let dir = trouvees.remove(0);
                self.ouvrir_photos(&dir);
                Ok(dir)
            }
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

    /// Ouvre l'accès au dossier de photos de l'album `dir` par son
    /// marque-page, et le retient s'il s'ouvre : une ouverture réussie ne se
    /// refait pas, un échec se réessaie à la demande suivante. Sans bac à
    /// sable, rien (faux).
    fn ouvrir_photos(&self, dir: &Path) -> bool {
        let Some(bac) = &self.bac else {
            return false;
        };
        let Ok(mut ouverts) = self.ouverts.lock() else {
            return false;
        };
        if ouverts.contains(dir) {
            return true;
        }
        let ouvert = bac.ouvrir_photos(dir);
        if ouvert {
            ouverts.insert(dir.to_path_buf());
        }
        ouvert
    }

    /// Les photos de l'album `dir`, dont `album.json` dit `root`, se lisent-elles ?
    /// Sous le bac à sable, un refus qui dit quoi faire (`photos_unreachable`) ;
    /// ailleurs toujours oui, et le moteur dit ce qui manque comme avant.
    pub fn exiger_photos(&self, dir: &Path, root: &str) -> Result<(), Erreur> {
        if self.bac.is_none() {
            return Ok(());
        }
        self.ouvrir_photos(dir);
        if bac::lisible(Path::new(root)) {
            Ok(())
        } else {
            Err(Erreur::new(
                "photos_unreachable",
                bac::phrase_photos_fermees(root),
            ))
        }
    }

    /// Le dossier de photos que `compose_album` doit lire, canonisé. Sous le
    /// bac à sable, il doit se lire déjà (`~/Pictures`) ou être celui d'un
    /// album des racines, dont le marque-page l'ouvre ; sinon
    /// `folder_not_opened`, avec la marche à suivre. Le serveur ne demande
    /// jamais d'accès lui-même : seule la personne en donne un, dans l'app.
    pub fn dossier_de_photos(&self, demande: &str) -> Result<PathBuf, Erreur> {
        let p = PathBuf::from(demande);
        if self.bac.is_some() {
            if !p.is_absolute() {
                return Err(Erreur::argument(
                    "photos",
                    format!("{demande}: give the absolute path of the photo folder"),
                ));
            }
            if !bac::lisible(&p) {
                // Tous les albums faits de ce dossier, dans l'ordre : le
                // premier dont le marque-page s'ouvre suffit.
                for album in self.albums().into_iter().filter(|a| {
                    root_de(a).is_some_and(|r| r == p || r.canonicalize().is_ok_and(|c| c == p))
                }) {
                    if self.ouvrir_photos(&album) && bac::lisible(&p) {
                        break;
                    }
                }
                if !bac::lisible(&p) {
                    return Err(Erreur::new(
                        "folder_not_opened",
                        bac::phrase_dossier_ferme(demande),
                    ));
                }
            }
        }
        let photos = p
            .canonicalize()
            .map_err(|e| Erreur::argument("photos", format!("{demande}: {e}")))?;
        if !photos.is_dir() {
            return Err(Erreur::argument(
                "photos",
                format!("{demande}: not a folder"),
            ));
        }
        Ok(photos)
    }

    /// Après une composition sous le bac à sable : le marque-page du dossier
    /// de photos à côté du nouvel album, pour que l'app (et le serveur, au
    /// prochain lancement) le rouvrent. Rend l'avertissement d'un échec ; le
    /// nouvel album reste, l'app demandera alors de revoir le dossier.
    pub fn marquer(&self, album: &Path, photos: &Path) -> Option<String> {
        let bac = self.bac.as_ref()?;
        bac.marquer(album, photos).err().map(|e| {
            format!(
                "the album was made, but its access to the photo folder was not saved ({e}): \
                 Booklibre will ask you to locate the folder when you open it."
            )
        })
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

/// Le dossier de photos qu'`album.json` nomme, sans rien d'autre lire.
fn root_de(album: &Path) -> Option<PathBuf> {
    let texte = std::fs::read_to_string(album.join("album.json")).ok()?;
    let v: serde_json::Value = serde_json::from_str(&texte).ok()?;
    v.get("root")?.as_str().map(PathBuf::from)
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

    /// Un faux bac à sable : un dossier « fermé » est un dossier absent, et
    /// ouvrir le marque-page d'un album crée son dossier de photos, comme le
    /// système le rendrait lisible.
    struct FauxBac {
        ouvre: std::sync::atomic::AtomicBool,
        appels: Mutex<Vec<PathBuf>>,
        marques: Mutex<Vec<(PathBuf, PathBuf)>>,
    }

    impl FauxBac {
        fn new(ouvre: bool) -> Arc<FauxBac> {
            Arc::new(FauxBac {
                ouvre: std::sync::atomic::AtomicBool::new(ouvre),
                appels: Mutex::new(Vec::new()),
                marques: Mutex::new(Vec::new()),
            })
        }
    }

    impl BacASable for FauxBac {
        fn ouvrir_photos(&self, album: &Path) -> bool {
            self.appels.lock().unwrap().push(album.to_path_buf());
            let ouvre = self.ouvre.load(std::sync::atomic::Ordering::SeqCst);
            if ouvre {
                if let Some(r) = root_de(album) {
                    std::fs::create_dir_all(r).unwrap();
                }
            }
            ouvre
        }
        fn marquer(&self, album: &Path, photos: &Path) -> Result<(), String> {
            self.marques
                .lock()
                .unwrap()
                .push((album.to_path_buf(), photos.to_path_buf()));
            Ok(())
        }
    }

    fn album_de(r: &Path, nom: &str, root: &Path) -> PathBuf {
        let a = r.join(nom);
        std::fs::create_dir_all(&a).unwrap();
        std::fs::write(
            a.join("album.json"),
            serde_json::json!({"root": root}).to_string(),
        )
        .unwrap();
        a
    }

    #[test]
    fn sans_bac_le_dossier_de_photos_est_lu_comme_avant() {
        let r = temp("sans-bac");
        let photos = r.join("photos");
        std::fs::create_dir_all(&photos).unwrap();
        let racines = Racines::donnees(std::slice::from_ref(&r)).unwrap();
        assert_eq!(
            racines.dossier_de_photos(photos.to_str().unwrap()).unwrap(),
            photos
        );
        let e = racines
            .dossier_de_photos(r.join("absent").to_str().unwrap())
            .unwrap_err();
        assert_eq!(e.code, "invalid_argument");
        assert!(racines.exiger_photos(&r, "/nulle/part").is_ok());
        assert_eq!(racines.marquer(&r, &photos), None);
    }

    #[test]
    fn sous_bac_un_dossier_lisible_passe_sans_marque_page() {
        let r = temp("bac-lisible");
        let photos = r.join("Pictures-x");
        std::fs::create_dir_all(&photos).unwrap();
        let faux = FauxBac::new(false);
        let racines = Racines::donnees(std::slice::from_ref(&r))
            .unwrap()
            .avec_bac(faux.clone());
        assert_eq!(
            racines.dossier_de_photos(photos.to_str().unwrap()).unwrap(),
            photos
        );
        assert!(faux.appels.lock().unwrap().is_empty());
    }

    /// Le dossier d'un album que la personne a ouvert dans l'app se rouvre par
    /// le marque-page de cet album.
    #[test]
    fn sous_bac_le_dossier_d_un_album_ouvert_se_rouvre_par_son_marque_page() {
        let r = temp("bac-signet");
        let photos = r.join("dehors/Mauritanie 2019");
        let a = album_de(&r, "Mauritanie", &photos);
        let faux = FauxBac::new(true);
        let racines = Racines::donnees(std::slice::from_ref(&r))
            .unwrap()
            .avec_bac(faux.clone());
        assert_eq!(
            racines.dossier_de_photos(photos.to_str().unwrap()).unwrap(),
            photos
        );
        assert_eq!(*faux.appels.lock().unwrap(), vec![a]);
    }

    #[test]
    fn sous_bac_un_dossier_jamais_ouvert_est_refuse_avec_la_marche_a_suivre() {
        let r = temp("bac-ferme");
        let racines = Racines::donnees(std::slice::from_ref(&r))
            .unwrap()
            .avec_bac(FauxBac::new(true));
        // Absolu sur chaque système (sous Windows, `/Users/…` ne l'est pas).
        let jamais = r.join("dehors/Jamais ouvert");
        let e = racines
            .dossier_de_photos(jamais.to_str().unwrap())
            .unwrap_err();
        assert_eq!(e.code, "folder_not_opened");
        assert!(e.message.contains("New album"), "{}", e.message);
        let e = racines.dossier_de_photos("relatif").unwrap_err();
        assert_eq!(e.code, "invalid_argument");
    }

    /// Un marque-page qui ne se résout plus : le même refus, pas une erreur
    /// du système.
    #[test]
    fn sous_bac_un_marque_page_mort_est_refuse_en_clair() {
        let r = temp("bac-mort");
        let photos = r.join("dehors/corse");
        album_de(&r, "corse", &photos);
        let racines = Racines::donnees(std::slice::from_ref(&r))
            .unwrap()
            .avec_bac(FauxBac::new(false));
        let e = racines
            .dossier_de_photos(photos.to_str().unwrap())
            .unwrap_err();
        assert_eq!(e.code, "folder_not_opened");
        let e = racines
            .exiger_photos(&r.join("corse"), photos.to_str().unwrap())
            .unwrap_err();
        assert_eq!(e.code, "photos_unreachable");
        assert!(e.message.contains("Open this album in Booklibre"));
    }

    /// Désigner un album ouvre ses photos, une seule fois par processus.
    #[test]
    fn sous_bac_un_album_ouvre_ses_photos_une_fois() {
        let r = temp("bac-album");
        let photos = r.join("dehors/islande");
        let a = album_de(&r, "islande", &photos);
        let faux = FauxBac::new(true);
        let racines = Racines::donnees(std::slice::from_ref(&r))
            .unwrap()
            .avec_bac(faux.clone());
        assert_eq!(racines.album("islande").unwrap(), a);
        assert_eq!(racines.album("islande").unwrap(), a);
        assert_eq!(*faux.appels.lock().unwrap(), vec![a.clone()]);
        assert!(racines.exiger_photos(&a, photos.to_str().unwrap()).is_ok());
        assert_eq!(racines.marquer(&a, &photos), None);
        assert_eq!(*faux.marques.lock().unwrap(), vec![(a, photos)]);
    }

    /// La personne répare l'accès dans l'app pendant que le serveur tourne :
    /// la demande suivante relit le marque-page, au lieu de garder l'échec.
    #[test]
    fn sous_bac_un_echec_se_reessaie_apres_reparation_dans_l_app() {
        let r = temp("bac-repare");
        let photos = r.join("dehors/japon");
        let a = album_de(&r, "japon", &photos);
        let faux = FauxBac::new(false);
        let racines = Racines::donnees(std::slice::from_ref(&r))
            .unwrap()
            .avec_bac(faux.clone());
        assert_eq!(racines.album("japon").unwrap(), a);
        let racine = photos.to_str().unwrap();
        assert_eq!(
            racines.exiger_photos(&a, racine).unwrap_err().code,
            "photos_unreachable"
        );
        assert_eq!(
            racines.dossier_de_photos(racine).unwrap_err().code,
            "folder_not_opened"
        );
        faux.ouvre.store(true, std::sync::atomic::Ordering::SeqCst);
        assert!(racines.exiger_photos(&a, racine).is_ok());
        assert_eq!(racines.dossier_de_photos(racine).unwrap(), photos);
        // Ouvert, il ne se rouvre plus.
        let n = faux.appels.lock().unwrap().len();
        assert!(racines.exiger_photos(&a, racine).is_ok());
        racines.album("japon").unwrap();
        assert_eq!(faux.appels.lock().unwrap().len(), n);
    }

    /// Deux albums du même dossier, le premier sans marque-page valide : le
    /// second ouvre le dossier.
    #[test]
    fn sous_bac_le_dossier_s_ouvre_par_n_importe_quel_album_qui_le_porte() {
        struct ParAlbum(PathBuf);
        impl BacASable for ParAlbum {
            fn ouvrir_photos(&self, album: &Path) -> bool {
                if album.ends_with("b-bon") {
                    std::fs::create_dir_all(&self.0).unwrap();
                    true
                } else {
                    false
                }
            }
            fn marquer(&self, _: &Path, _: &Path) -> Result<(), String> {
                Ok(())
            }
        }
        let r = temp("bac-deux");
        let photos = r.join("dehors/grece");
        album_de(&r, "a-mort", &photos);
        album_de(&r, "b-bon", &photos);
        let racines = Racines::donnees(std::slice::from_ref(&r))
            .unwrap()
            .avec_bac(Arc::new(ParAlbum(photos.clone())));
        assert_eq!(
            racines.dossier_de_photos(photos.to_str().unwrap()).unwrap(),
            photos
        );
    }
}
