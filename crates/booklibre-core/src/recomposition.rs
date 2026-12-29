//! La recomposition d'un album déjà composé, au même format ou à un autre.
//!
//! Elle vivait dans la coquille Tauri (`recompose_album`), où aucun test ne
//! l'atteignait ; elle est ici pour que l'app et la CLI passent par la même
//! fonction, et qu'un test tienne la promesse qui la rend sûre : les planches
//! éditées à la main ou verrouillées passent telles quelles, tout le reste
//! se recompose.
//!
//! **Deux paramètres, tous deux facultatifs.** Absents, c'est la recomposition
//! d'avant au bit près : le format et le rythme sont relus dans `album.json`.
//! Un format donné remplace `trim_mm`, et alors les planches épinglées passent
//! **d'abord par la bascule** ([`crate::bascule::bascule`], pas une seconde
//! implémentation) : mêmes photos, même ordre, et seul le gabarit d'une
//! planche que le nouveau format trahirait se replie. Le reste se recompose au
//! nouveau format. Un rythme donné remplace `album.densite`.

use crate::bascule;
use crate::build::{build_album, BuildOptions, BuildReport};
use crate::layout::Densite;
use crate::model::{Album, Size};
use crate::printer::PrinterProfile;
use anyhow::Result;
use std::path::{Path, PathBuf};

/// Ce qu'une recomposition peut changer, et de quoi elle rend compte.
pub struct Recomposition {
    /// Le nouveau format de page, en millimètres ; `None` garde celui de
    /// l'album.
    pub format: Option<Size>,
    /// Le nouveau rythme ; `None` garde celui de l'album.
    pub densite: Option<Densite>,
    pub langue: crate::langue::Langue,
    /// Le jour que le colophon imprime ; `None` est l'horloge, comme pour
    /// toute composition (`BuildOptions::aujourdhui`).
    pub aujourdhui: Option<chrono::NaiveDate>,
    pub progress: Box<dyn Fn(&str) + Send + Sync>,
    pub cancel: Box<dyn Fn() -> bool + Send + Sync>,
}

impl Default for Recomposition {
    fn default() -> Self {
        Self {
            format: None,
            densite: None,
            langue: crate::langue::Langue::Fr,
            aujourdhui: None,
            progress: Box::new(|_| {}),
            cancel: Box::new(|| false),
        }
    }
}

/// Combien de planches une recomposition garde telles quelles : celles
/// qu'une main a éditées ou verrouillées. Le panneau Recomposer le dit en
/// chiffre ; c'est la même règle que celle qui les retient.
pub fn planches_gardees(album: &Album) -> usize {
    album.spreads.iter().filter(|s| s.pinned()).count()
}

/// Les cartes de l'album (source et réglages), dans l'ordre du livre, sans
/// doublon.
fn cartes_de_l_album(
    album: &Album,
) -> Vec<(crate::model::SourceCarte, crate::carte::ReglagesCarte)> {
    let mut cartes = Vec::new();
    for o in album.spreads.iter().flat_map(|s| s.objets.iter()) {
        if let crate::model::Contenu::Carte { source, reglages } = &o.contenu {
            let c = (source.clone(), reglages.clone());
            if !cartes.contains(&c) {
                cartes.push(c);
            }
        }
    }
    cartes
}

/// Recompose l'album de `dir` depuis son dossier de photos, et l'écrit.
///
/// `album.origin.json` ne bouge pas (la composition ne l'écrit qu'une fois),
/// et l'`album.json` d'avant survit en `.bak`, comme à chaque écriture.
pub fn recomposer(dir: &Path, opts: Recomposition) -> Result<BuildReport> {
    let mut album: Album = crate::portable::lire(dir)?;
    let root = PathBuf::from(&album.root);
    if !root.is_dir() {
        anyhow::bail!(
            "dossier de photos introuvable ({}) : impossible de recomposer",
            root.display()
        );
    }

    // Un autre format : la bascule d'abord, sur tout l'album, parce que c'est
    // elle qui sait replier un gabarit sans perdre une photo. Seules ses
    // planches épinglées comptent ensuite, le reste se recompose. Le profil
    // ne sert qu'au bilan de couverture, que personne ne lit ici.
    if let Some(trim) = opts.format {
        let tailles = bascule::tailles_du_dossier(dir, &album)?;
        let profil = PrinterProfile::par_id("generique").expect("le profil générique existe");
        let (basculee, bilan) = bascule::bascule(&album, trim, &tailles, profil);
        if !bilan.epinglees_touchees.is_empty() {
            (opts.progress)(&format!(
                "bascule : {} planches gardées changent de gabarit",
                bilan.epinglees_touchees.len()
            ));
        }
        album = basculee;
    }

    // Un src refusé (hors du dossier) n'a pas d'heure : la planche prend
    // celle d'avant, comme une planche sans photo.
    let racine = crate::confinement::Racine::new(&root);
    let heure = |src: &str| racine.chemin(src).ok().map(|p| crate::meta::read(&p).taken);
    let build = options(&album, opts, heure);
    build_album(&root, dir, build)
}

/// Ce que la recomposition demande au Composer pour `album`. `heure` rend la
/// prise de vue d'une source : lue dans l'original par [`recomposer`], dans
/// un relevé là où les photographies ne sont pas.
fn options(
    album: &Album,
    opts: Recomposition,
    heure: impl Fn(&str) -> Option<chrono::NaiveDateTime>,
) -> BuildOptions {
    // Pinned spreads keep their place through a capture-time anchor. A
    // photo-less spread (texte, vide) inherits the time of the spread
    // before it, so it stays glued to its chapter.
    let mut pinned = Vec::new();
    let mut last: Option<chrono::NaiveDateTime> = None;
    for spread in &album.spreads {
        let t = spread
            .slots
            .iter()
            .filter_map(|sl| heure(&sl.src))
            .min()
            .or(last);
        if spread.pinned() {
            pinned.push((spread.clone(), t));
        }
        last = t;
    }
    // La longueur à retrouver : les planches de photos à refaire, et elles
    // seules. Les autres (page 1 blanche, faux-titre, carte, colophon) sont
    // reposées par la composition en plus de sa cible ; les compter
    // allongeait le livre d'autant à chaque passage.
    let a_refaire: Vec<usize> = album
        .spreads
        .iter()
        .filter(|s| !s.pinned() && !s.slots.is_empty())
        .map(|s| s.slots.len())
        .collect();

    BuildOptions {
        title: Some(album.title.clone()),
        // L'identité ne change jamais : recomposer, c'est le même album.
        album_id: Some(album.album_id.clone()),
        // Un album sans aucune planche à photos n'a pas de longueur à garder.
        spreads: a_refaire.len(),
        photos_portees: (!a_refaire.is_empty() || !pinned.is_empty())
            .then(|| a_refaire.iter().sum()),
        trim: album.trim_mm,
        progress: opts.progress,
        cancel: opts.cancel,
        pinned,
        cover: album.cover.clone(),
        // The pace the album was built at, read back from the file unless
        // the caller asks for another: a recomposition never quietly
        // reverts to the default one.
        densite: opts.densite.unwrap_or(album.densite),
        // Same reasoning for the colophon page: somebody who took it away
        // must not have to take it away again after every recomposition.
        colophon: album
            .spreads
            .iter()
            .any(|s| s.template == crate::colophon::TEMPLATE),
        // And the half-title at the head of the book, on the same rule.
        garde: album
            .spreads
            .iter()
            .any(|s| s.template == crate::garde::TEMPLATE),
        // A recomposition is not a choice of album: the user already made
        // that one, and a second offer would throw away every hand edit that
        // the pinned spreads were kept for.
        variantes: Vec::new(),
        // The adjustments follow the photographs, not the spreads: a field
        // BuildOptions did not carry would be destroyed by the rebuild.
        reglages: album.reglages.clone(),
        // And the face, on the same rule: the file stays beside album.json,
        // which the rebuild writes into, so only the album's record of it
        // could be lost — silently, and in the one place nobody would look.
        police: album.police.clone(),
        police_titres: album.police_titres.clone(),
        taille_legendes: album.taille_legendes,
        police_legendes: album.police_legendes.clone(),
        theme: album.theme.clone(),
        // Le colophon dit le jour où le livre a été composé, et une
        // recomposition le compose : la date du jour, sauf à la donner.
        aujourdhui: opts.aujourdhui,
        // Une recomposition récrit les lignes de chapitre, la garde et le
        // colophon : dans la langue de qui la lance. Les planches épinglées
        // gardent leurs mots, elles passent telles quelles.
        langue: opts.langue,
        // Le réglage « sous les photos », sur la même règle que `reglages` :
        // les planches neuves portent leurs dates et leurs lieux, dans la
        // langue que le réglage a retenue.
        legendes: album.legendes,
        // « Rien » est un choix : une recomposition ne le défait pas (P-s2).
        legendes_de_voyage_par_defaut: false,
        // Les cartes de l'album, ni plus ni moins : une carte supprimée à la
        // main n'y est plus, et la machine ne la remet pas (P-s5).
        cartes: crate::voyage::composition::Cartes::Seulement(cartes_de_l_album(album)),
        // La page de chiffres, comme les cartes : celle de l'album, ni plus ni moins.
        chiffres: album.chiffres,
        // Le lien de l'aperçu : le jeton qui le gère n'est pas dans l'album.
        apercu: album.apercu.clone(),
        pays_refuses: album.pays_refuses.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model;
    use std::fs;

    fn jour_fixe() -> chrono::NaiveDate {
        chrono::NaiveDate::from_ymd_opt(2023, 11, 14).unwrap()
    }

    /// Un dossier de photos jetable et son dossier d'album, pas encore créé.
    fn dossier(nom: &str) -> (PathBuf, PathBuf) {
        let base = std::env::temp_dir().join(format!(
            "booklibre-recomposition-{nom}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&base);
        let photos = base.join("photos");
        fs::create_dir_all(&photos).unwrap();
        (photos, base.join("album"))
    }

    /// Une photo imprimable de `w × h` pixels, en grandes cases de couleur
    /// tirées de `graine` (des dHash éloignés : aucun doublon), datée à
    /// l'heure `graine` pour que le livre ait un ordre.
    fn photo(path: &Path, graine: u32, w: u32, h: u32) {
        let mut rng = graine.wrapping_mul(2654435761).wrapping_add(97);
        let mut cases = [[0u8; 3]; 64];
        for c in cases.iter_mut() {
            for ch in c.iter_mut() {
                rng = rng.wrapping_mul(1664525).wrapping_add(1013904223);
                *ch = (rng >> 24) as u8;
            }
        }
        let img = image::RgbImage::from_fn(w, h, |x, y| {
            let cx = (x * 8 / w).min(7);
            let cy = (y * 8 / h).min(7);
            image::Rgb(cases[(cy * 8 + cx) as usize])
        });
        img.save(path).unwrap();
        let f = fs::File::options().write(true).open(path).unwrap();
        let t = std::time::SystemTime::UNIX_EPOCH
            + std::time::Duration::from_secs(1_700_000_000 + u64::from(graine) * 3600);
        f.set_modified(t).unwrap();
    }

    /// Un petit voyage aux trois formes : des paysages, des portraits, des
    /// carrés, assez pour plusieurs planches de photographies.
    fn voyage(photos: &Path) {
        voyage_de(photos, 12);
    }

    fn voyage_de(photos: &Path, combien: u32) {
        for i in 0..combien {
            let (w, h) = match i % 3 {
                0 => (2400, 1600),
                1 => (1600, 2400),
                _ => (2000, 2000),
            };
            photo(&photos.join(format!("p-{i:02}.jpg")), i, w, h);
        }
    }

    /// Le dossier d'un album recopié entier, vignettes comprises : les
    /// planches gardées ne repassent pas par l'analyse, donc leurs vignettes
    /// doivent être là.
    fn copier(de: &Path, vers: &Path) {
        fs::create_dir_all(vers).unwrap();
        for e in fs::read_dir(de).unwrap() {
            let e = e.unwrap();
            let cible = vers.join(e.file_name());
            if e.file_type().unwrap().is_dir() {
                copier(&e.path(), &cible);
            } else {
                fs::copy(e.path(), cible).unwrap();
            }
        }
    }

    fn composer(photos: &Path, album: &Path) -> Album {
        let opts = BuildOptions {
            aujourdhui: Some(jour_fixe()),
            ..Default::default()
        };
        build_album(photos, album, opts).expect("un album").album
    }

    fn lire(dir: &Path) -> Album {
        crate::portable::lire(dir).unwrap()
    }

    /// Verrouille une planche de photos sur deux, et l'écrit : les planches
    /// que la recomposition doit garder.
    fn verrouiller(dir: &Path) -> Vec<usize> {
        let mut album = lire(dir);
        let mut verrouillees = Vec::new();
        let mut n = 0;
        for (i, s) in album.spreads.iter_mut().enumerate() {
            if s.slots.is_empty() {
                continue;
            }
            if n % 2 == 0 {
                s.locked = true;
                verrouillees.push(i);
            }
            n += 1;
        }
        crate::build::write_album_json(dir, &album).unwrap();
        verrouillees
    }

    /// Pose sur une planche de photos non verrouillée un gabarit de même
    /// capacité, apte au format de l'album et trahi au format `vers`, et la
    /// marque éditée. Rend son indice.
    fn editer_un_gabarit_trahi_en(dir: &Path, vers: Size) -> usize {
        let mut album = lire(dir);
        let tailles = bascule::tailles_du_dossier(dir, &album).unwrap();
        let ici = crate::pdf::geometry(&album);
        let mut ailleurs = album.clone();
        ailleurs.trim_mm = vers;
        let la_bas = crate::pdf::geometry(&ailleurs);
        for (i, s) in album.spreads.iter_mut().enumerate() {
            if s.slots.is_empty() || s.pinned() {
                continue;
            }
            let aspects: Vec<f64> = s
                .slots
                .iter()
                .map(|sl| {
                    let (w, h) = tailles[&sl.src];
                    f64::from(w) / f64::from(h)
                })
                .collect();
            let trahi = crate::gabarit::compatibles(&aspects, &ici)
                .into_iter()
                .find(|nom| {
                    crate::gabarit::spec(nom).is_some_and(|sp| {
                        sp.capacite == aspects.len()
                            && crate::gabarit::trahison(sp, &aspects, &la_bas)
                                > crate::audit::ASPECT_BETRAYAL
                    })
                });
            if let Some(nom) = trahi {
                s.template = nom.to_string();
                s.edited = true;
                crate::build::write_album_json(dir, &album).unwrap();
                return i;
            }
        }
        panic!("aucune planche du jeu ne peut porter un gabarit trahi en {vers:?}");
    }

    /// Les options que `recompose_album` assemblait dans la coquille avant
    /// cette session, recopiées ligne pour ligne : la référence du « au bit
    /// près ».
    fn options_d_avant(album: &Album) -> BuildOptions {
        let root = PathBuf::from(&album.root);
        let mut pinned = Vec::new();
        let mut last: Option<chrono::NaiveDateTime> = None;
        for spread in &album.spreads {
            let t = spread
                .slots
                .iter()
                .map(|sl| crate::meta::read(&root.join(&sl.src)).taken)
                .min()
                .or(last);
            if spread.pinned() {
                pinned.push((spread.clone(), t));
            }
            last = t;
        }
        let target = album.spreads.len().saturating_sub(pinned.len()).max(4);
        BuildOptions {
            title: Some(album.title.clone()),
            album_id: Some(album.album_id.clone()),
            spreads: target,
            trim: album.trim_mm,
            pinned,
            cover: album.cover.clone(),
            densite: album.densite,
            colophon: album
                .spreads
                .iter()
                .any(|s| s.template == crate::colophon::TEMPLATE),
            garde: album
                .spreads
                .iter()
                .any(|s| s.template == crate::garde::TEMPLATE),
            variantes: Vec::new(),
            reglages: album.reglages.clone(),
            police: album.police.clone(),
            aujourdhui: Some(jour_fixe()),
            langue: crate::langue::Langue::Fr,
            ..Default::default()
        }
    }

    /// Sans paramètres, la recomposition rend l'`album.json` d'avant cette
    /// session, à l'octet : même format, même rythme, mêmes planches gardées.
    #[test]
    fn sans_parametres_le_meme_album_json_qu_avant() {
        let (photos, a) = dossier("sans-a");
        voyage(&photos);
        composer(&photos, &a);
        verrouiller(&a);
        // Le même album dans un second dossier, pour recomposer par les deux
        // chemins sans que l'un lise ce que l'autre a écrit.
        let b = a.with_file_name("album-b");
        copier(&a, &b);
        let avant = lire(&a);

        build_album(&photos, &a, options_d_avant(&avant)).expect("l'ancien chemin");
        recomposer(
            &b,
            Recomposition {
                aujourdhui: Some(jour_fixe()),
                ..Default::default()
            },
        )
        .expect("le nouveau chemin");

        assert_eq!(
            fs::read_to_string(a.join("album.json")).unwrap(),
            fs::read_to_string(b.join("album.json")).unwrap(),
            "sans format ni rythme, la recomposition d'avant au bit près"
        );
    }

    /// Le lien de l'aperçu partageable survit à la recomposition : le jeton
    /// qui le gère est dans les données de l'app, et un lien effacé d'ici
    /// resterait en ligne sans que rien ne dise comment le retirer.
    #[test]
    fn la_recomposition_garde_le_lien_de_l_apercu() {
        let (photos, dir) = dossier("apercu");
        voyage(&photos);
        composer(&photos, &dir);
        let mut album = lire(&dir);
        album.apercu = Some(crate::model::Apercu {
            url: "https://share.booklibre.app/0123456789abcdef0123456789abcdef".into(),
            expire_le: "2026-12-28T10:00:00.000Z".into(),
        });
        album.pays_refuses = vec!["JP".into(), "FR-2".into()];
        crate::build::write_album_json(&dir, &album).unwrap();
        recomposer(
            &dir,
            Recomposition {
                aujourdhui: Some(jour_fixe()),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(lire(&dir).apercu, album.apercu);
        assert_eq!(lire(&dir).pays_refuses, album.pays_refuses);
    }

    /// La face des titres et le nom du thème survivent à la recomposition
    /// (T-s1) : un champ que `BuildOptions` ne porte pas est détruit par la
    /// reconstruction, et le fichier de la face resterait sur le disque sans
    /// que l'album le nomme.
    #[test]
    fn la_recomposition_garde_la_face_des_titres_et_le_nom_du_theme() {
        let (photos, dir) = dossier("titres");
        voyage(&photos);
        composer(&photos, &dir);
        let mut album = lire(&dir);
        album.police_titres = Some(crate::model::Police {
            fichier: "objet-Titres.ttf".into(),
            postscript: "Titres".into(),
            nom: "Titres".into(),
        });
        // Pas « Grande », la taille d'un livre neuf : un album d'avant reste d'avant.
        album.taille_legendes = crate::model::TailleLegendes::Normale;
        album.police_legendes = album.police_titres.clone();
        album.theme = Some("essai".into());
        crate::build::write_album_json(&dir, &album).unwrap();
        recomposer(
            &dir,
            Recomposition {
                aujourdhui: Some(jour_fixe()),
                ..Default::default()
            },
        )
        .unwrap();
        let apres = lire(&dir);
        assert_eq!(apres.police_titres, album.police_titres);
        assert_eq!(apres.taille_legendes, album.taille_legendes);
        assert_eq!(apres.police_legendes, album.police_legendes);
        assert_eq!(apres.theme.as_deref(), Some("essai"));
    }

    fn fonds(a: &Album) -> Vec<(Option<String>, Option<String>)> {
        a.spreads
            .iter()
            .map(|s| (s.fond_gauche.clone(), s.fond_droite.clone()))
            .collect()
    }

    /// **T-s2, la condition de sortie** : une recomposition ne laisse pas un
    /// album à thème aux pages blanches. Les planches qu'elle reconstruit
    /// reprennent les fonds du thème (règle `alterne` de « vacances », au rang
    /// de la planche dans le livre) ; les planches gardées gardent les leurs.
    #[test]
    fn la_recomposition_repose_les_fonds_du_theme_sur_les_planches_reconstruites() {
        let (photos, dir) = dossier("theme-fonds");
        voyage(&photos);
        composer(&photos, &dir);
        let verrouillees = verrouiller(&dir);
        let mut album = lire(&dir);
        album.theme = Some("vacances".into());
        // Une planche gardée porte un fond de sa main : il ne bouge pas.
        album.spreads[verrouillees[0]].fond_gauche = Some("#abcdef".into());
        crate::build::write_album_json(&dir, &album).unwrap();
        recomposer(
            &dir,
            Recomposition {
                aujourdhui: Some(jour_fixe()),
                ..Default::default()
            },
        )
        .unwrap();
        let apres = lire(&dir);
        let t = crate::theme::par_id("vacances").unwrap();
        let attendu = crate::theme::reposer_fonds(&apres, t);
        let mut rebuites = 0;
        for (i, s) in apres.spreads.iter().enumerate() {
            if s.pinned() {
                continue;
            }
            rebuites += 1;
            assert_eq!(
                s.fond_gauche, attendu.spreads[i].fond_gauche,
                "planche {i} : le fond du thème"
            );
            assert!(s.fond_gauche.is_some() && s.fond_droite == s.fond_gauche);
        }
        assert!(rebuites > 2, "un jeu qui reconstruit des planches");
        assert!(
            apres
                .spreads
                .iter()
                .any(|s| s.fond_gauche.as_deref() == Some("#abcdef")),
            "la planche gardée a gardé son fond"
        );
        assert_eq!(apres.theme.as_deref(), Some("vacances"));
    }

    /// Un nom de thème que ce build ne connaît pas ne fait rien : l'album
    /// s'ouvre et se recompose, sans fond. Et **un album sans thème recomposé
    /// n'a aucun fond de plus** : le rendu ne lit jamais `album.theme`.
    #[test]
    fn un_theme_inconnu_ou_absent_ne_pose_aucun_fond() {
        for (nom, theme) in [("sans-theme", None), ("theme-inconnu", Some("zzz-futur"))] {
            let (photos, dir) = dossier(nom);
            voyage(&photos);
            composer(&photos, &dir);
            let mut album = lire(&dir);
            album.theme = theme.map(String::from);
            crate::build::write_album_json(&dir, &album).unwrap();
            recomposer(
                &dir,
                Recomposition {
                    aujourdhui: Some(jour_fixe()),
                    ..Default::default()
                },
            )
            .unwrap();
            let apres = lire(&dir);
            assert!(
                fonds(&apres).iter().all(|f| *f == (None, None)),
                "{nom} : aucun fond"
            );
            assert_eq!(apres.theme.as_deref(), theme);
        }
    }

    /// **T-s2, la création** : le thème est posé *avant* la première composition,
    /// comme l'app le fait (`build_album_from_folder`) : ses mots
    /// sous les photos comptent dès le premier album, ses faces sont à côté
    /// d'`album.json`, la composition pose les fonds de page et celui de la
    /// couverture qu'elle fabrique.
    #[test]
    fn la_creation_pose_le_theme_avant_la_composition() {
        use crate::langue::Langue;
        let (photos, dir) = dossier("creation-theme");
        voyage(&photos);
        let t = crate::theme::par_id("mariage").unwrap();
        fs::create_dir_all(&dir).unwrap();
        let faces = crate::theme::poser_polices(&dir, t, &[]).unwrap();
        let c = crate::theme::pour_la_creation(t, None, Langue::En);
        let album = build_album(
            &photos,
            &dir,
            BuildOptions {
                densite: c.densite.unwrap_or_default(),
                legendes: c.legendes,
                legendes_de_voyage_par_defaut: c.legendes_de_voyage_par_defaut,
                police: faces.texte.clone(),
                police_titres: faces.titres.clone(),
                theme: Some(t.id.clone()),
                langue: Langue::En,
                aujourdhui: Some(jour_fixe()),
                ..Default::default()
            },
        )
        .expect("un album")
        .album;

        assert_eq!(album.densite, Densite::Equilibree, "un seul rythme");
        let l = album.legendes.expect("les mots du thème");
        assert_eq!(l.contenu, crate::model::Mention::Date);
        assert_eq!(l.langue, Langue::En, "la langue de l'interface");
        assert_eq!(album.theme.as_deref(), Some("mariage"));
        assert_eq!(album.police_titres, faces.titres);
        assert_eq!(album.police, faces.texte);
        assert_eq!(
            album.cover.as_ref().and_then(|c| c.fond.as_deref()),
            t.couverture_fond.as_deref(),
            "la couverture que la composition fabrique prend le fond du thème"
        );
        assert!(!album.spreads.is_empty());
        assert!(
            album
                .spreads
                .iter()
                .all(|s| s.fond_gauche.as_deref() == Some("#fbf8f1")
                    && s.fond_droite == s.fond_gauche),
            "chaque planche porte le fond du thème dès la première composition"
        );
        // Et le sans-thème, dans les mêmes conditions, n'en a aucun.
        let (photos2, dir2) = dossier("creation-sans-theme");
        voyage(&photos2);
        let nu = build_album(
            &photos2,
            &dir2,
            BuildOptions {
                aujourdhui: Some(jour_fixe()),
                ..Default::default()
            },
        )
        .unwrap()
        .album;
        assert!(nu.theme.is_none() && nu.police_titres.is_none());
        assert!(nu.cover.as_ref().is_some_and(|c| c.fond.is_none()));
        assert!(fonds(&nu).iter().all(|f| *f == (None, None)));
    }

    /// Le rythme donné remplace celui de l'album, et il est écrit.
    #[test]
    fn le_rythme_donne_remplace_celui_de_l_album() {
        let (photos, dir) = dossier("rythme");
        voyage(&photos);
        assert_eq!(composer(&photos, &dir).densite, Densite::Equilibree);
        let r = recomposer(
            &dir,
            Recomposition {
                densite: Some(Densite::Aeree),
                aujourdhui: Some(jour_fixe()),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(r.album.densite, Densite::Aeree);
        assert_eq!(lire(&dir).densite, Densite::Aeree);
    }

    /// 21 × 21 vers A4 paysage : `trim_mm` change, chaque planche verrouillée
    /// est gardée — mêmes photos, mêmes recadrages, même légende — avec le
    /// gabarit que la bascule lui donne à ce format, et le prévol n'y voit
    /// aucun défaut de géométrie qu'il ne voyait pas avant.
    #[test]
    fn carre_21_vers_a4_paysage_garde_les_verrouillees_repliees() {
        let (photos, dir) = dossier("a4");
        // De quoi laisser des planches libres à côté des gardées.
        voyage_de(&photos, 30);
        composer(&photos, &dir);
        let verrouillees = verrouiller(&dir);
        assert!(
            verrouillees.len() >= 2,
            "un jeu qui verrouille quelque chose"
        );
        let a4 = Size { w: 297.0, h: 210.0 };
        // Une planche éditée à la main : un gabarit que le sélecteur offre au
        // carré et que l'A4 paysage trahit. C'est elle que la bascule doit
        // replier ; sans elle, le Composer ne pose que des gabarits qui
        // tiennent dans les deux formats et le test ne prouverait rien.
        let editee = editer_un_gabarit_trahi_en(&dir, a4);
        let avant = lire(&dir);
        assert_eq!(planches_gardees(&avant), verrouillees.len() + 1);

        // Ce que la bascule seule ferait des planches gardées : la référence
        // du repli, calculée par le module qui en a la définition.
        let tailles = bascule::tailles_du_dossier(&dir, &avant).unwrap();
        let profil = crate::printer::relieur();
        let (basculee, bilan) = bascule::bascule(&avant, a4, &tailles, profil);
        assert!(
            bilan.epinglees_touchees.contains(&(editee + 1)),
            "la planche éditée doit se replier : {:?}",
            bilan.replis
        );
        let attendues: Vec<model::Spread> = basculee
            .spreads
            .iter()
            .filter(|s| s.pinned())
            .cloned()
            .collect();
        assert_ne!(
            basculee.spreads[editee].template, avant.spreads[editee].template,
            "repliée"
        );

        let geometrie = [
            "fond_perdu",
            "imposition",
            "objet_coupe",
            "objet_pli",
            "format_sans_produit",
        ];
        let codes = |dir: &Path| -> std::collections::BTreeSet<&'static str> {
            crate::prevol::prevol_album(dir, profil)
                .unwrap()
                .defauts
                .iter()
                .map(|d| d.regle)
                .filter(|r| geometrie.contains(r))
                .collect()
        };
        let defauts_avant = codes(&dir);

        let r = recomposer(
            &dir,
            Recomposition {
                format: Some(a4),
                aujourdhui: Some(jour_fixe()),
                ..Default::default()
            },
        )
        .unwrap();

        let cotes = |s: Size| (s.w, s.h);
        assert_eq!(cotes(r.album.trim_mm), cotes(a4));
        assert_eq!(cotes(lire(&dir).trim_mm), cotes(a4), "le format est écrit");
        // Comparées comme ensembles : une planche gardée revient à sa date,
        // et la recomposition peut la poser à un autre rang.
        let json = |s: &model::Spread| serde_json::to_string(s).unwrap();
        let mut gardees: Vec<String> = r
            .album
            .spreads
            .iter()
            .filter(|s| s.pinned())
            .map(json)
            .collect();
        let mut attendues: Vec<String> = attendues.iter().map(json).collect();
        gardees.sort();
        attendues.sort();
        assert_eq!(
            gardees, attendues,
            "les planches gardées sont celles que la bascule rend"
        );
        let nouveaux: Vec<_> = codes(&dir).difference(&defauts_avant).copied().collect();
        assert!(
            nouveaux.is_empty(),
            "défauts de géométrie nouveaux : {nouveaux:?}"
        );
    }

    /// Un format donné égal au format courant ne change rien de ce qu'un
    /// format absent aurait rendu : la bascule sur place est l'identité.
    #[test]
    fn le_format_courant_donne_vaut_le_format_absent() {
        let (photos, a) = dossier("courant");
        voyage(&photos);
        composer(&photos, &a);
        verrouiller(&a);
        let b = a.with_file_name("album-b");
        copier(&a, &b);
        let trim = lire(&a).trim_mm;
        recomposer(
            &a,
            Recomposition {
                aujourdhui: Some(jour_fixe()),
                ..Default::default()
            },
        )
        .unwrap();
        recomposer(
            &b,
            Recomposition {
                format: Some(trim),
                aujourdhui: Some(jour_fixe()),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(
            fs::read_to_string(a.join("album.json")).unwrap(),
            fs::read_to_string(b.join("album.json")).unwrap()
        );
    }

    /// Recompose `album` depuis la fiche `jeu`, par les options que
    /// [`recomposer`] passe : les photographies des jeux de référence ne
    /// voyagent pas, leur relevé si.
    fn recomposer_depuis_la_fiche(
        jeu: &Path,
        dir: &Path,
        album: &Album,
        densite: Option<Densite>,
    ) -> Album {
        let mut releve = crate::releve::Releve::lire(jeu).unwrap();
        let heures: std::collections::HashMap<String, chrono::NaiveDateTime> = releve
            .photos
            .iter()
            .map(|p| (releve.src(&p.path), p.meta.taken))
            .collect();
        let build = options(
            album,
            Recomposition {
                densite,
                aujourdhui: Some(jour_fixe()),
                ..Default::default()
            },
            |src| heures.get(src).copied(),
        );
        // Ce que `build::releve` fait des photos des planches gardées.
        let gardees: std::collections::HashSet<PathBuf> = build
            .pinned
            .iter()
            .flat_map(|(s, _)| s.slots.iter().map(|sl| releve.racine.join(&sl.src)))
            .collect();
        releve.photos.retain(|p| !gardees.contains(&p.path));
        crate::build::composer(releve, dir, build).unwrap().album
    }

    /// Recomposer ne fait pas grossir le livre : mauritanie-2019 passait de
    /// 57 planches à 70, et random-2024 grossissait encore à chaque passage.
    /// À réglages identiques, à un autre rythme ou avec des planches gardées,
    /// trois recompositions de suite restent à deux planches de l'album
    /// d'avant, et les planches gardées passent telles quelles.
    #[test]
    fn la_recomposition_garde_la_longueur_du_livre() {
        for nom in ["corse-2013", "mauritanie-2019", "random-2024"] {
            let jeu = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("fiches/{nom}.json"));
            let (_, dir) = dossier(&format!("longueur-{nom}"));
            let depart = crate::build::composer(
                crate::releve::Releve::lire(&jeu).unwrap(),
                &dir,
                BuildOptions {
                    aujourdhui: Some(jour_fixe()),
                    ..Default::default()
                },
            )
            .unwrap()
            .album;
            for (cas, densite, verrou) in [
                ("identique", None, false),
                ("autre rythme", Some(Densite::Aeree), false),
                ("planches gardées", None, true),
            ] {
                let mut album = depart.clone();
                let photos = album.spreads.iter_mut().filter(|s| !s.slots.is_empty());
                for s in photos.step_by(4) {
                    s.locked = verrou;
                }
                let gardees: Vec<_> = album
                    .spreads
                    .iter()
                    .filter(|s| s.pinned())
                    .cloned()
                    .collect();
                for passage in 1..=3 {
                    album = recomposer_depuis_la_fiche(&jeu, &dir, &album, densite);
                    let (avant, apres) = (depart.spreads.len(), album.spreads.len());
                    assert!(
                        avant.abs_diff(apres) <= 2,
                        "{nom}, {cas}, passage {passage} : {avant} planches, puis {apres}"
                    );
                    let passees: Vec<_> = album
                        .spreads
                        .iter()
                        .filter(|s| s.pinned())
                        .cloned()
                        .collect();
                    assert_eq!(
                        serde_json::to_string(&gardees).unwrap(),
                        serde_json::to_string(&passees).unwrap(),
                        "{nom}, {cas}, passage {passage} : les planches gardées"
                    );
                }
            }
            fs::remove_dir_all(dir.parent().unwrap()).ok();
        }
    }

    /// Presque tout est gardé, quelques planches se refont : le livre garde
    /// sa longueur là aussi. Sous huit planches, la composition en visait
    /// huit ; sous vingt-cinq photos restantes, elle prenait le reste pour un
    /// petit dossier et les posait toutes, réserve comprise.
    #[test]
    fn refaire_peu_de_planches_n_allonge_pas_le_livre() {
        let mut mesures = Vec::new();
        for nom in ["corse-2013", "mauritanie-2019", "random-2024"] {
            let jeu = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("fiches/{nom}.json"));
            let (_, dir) = dossier(&format!("peu-{nom}"));
            let depart = crate::build::composer(
                crate::releve::Releve::lire(&jeu).unwrap(),
                &dir,
                BuildOptions {
                    aujourdhui: Some(jour_fixe()),
                    ..Default::default()
                },
            )
            .unwrap()
            .album;
            let total = depart
                .spreads
                .iter()
                .filter(|s| !s.slots.is_empty())
                .count();
            for libres in [0, 1, 2, 4, 6, 10] {
                let mut album = depart.clone();
                let photos = album.spreads.iter_mut().filter(|s| !s.slots.is_empty());
                for s in photos.take(total - libres) {
                    s.locked = true;
                }
                // La réserve ne revient pas entière : le dossier du relevé
                // garde toutes ses photos, écartées comprises.
                for passage in 1..=2 {
                    album = recomposer_depuis_la_fiche(&jeu, &dir, &album, None);
                    mesures.push((
                        nom,
                        libres,
                        passage,
                        depart.spreads.len(),
                        album.spreads.len(),
                    ));
                }
            }
            fs::remove_dir_all(dir.parent().unwrap()).ok();
        }
        let faux: Vec<_> = mesures.iter().filter(|m| m.3.abs_diff(m.4) > 2).collect();
        assert!(
            faux.is_empty(),
            "(jeu, à refaire, passage, avant, après) : {faux:?}"
        );
    }
}
