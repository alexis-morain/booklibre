//! L'alerte de qualité (chantier G) : ce que l'app doit savoir d'une photo
//! pour dire qu'elle imprimera mal, lu une fois par album.
//!
//! Quatre nombres par photo, rien d'autre : la taille de l'original (le ppi
//! se calcule côté app, dans la case, par `effectivePpi`), la netteté et
//! l'exposition de l'analyse. Ils viennent du relevé quand l'album en porte
//! un, et des vignettes sinon — les deux chemins de `audit::mesure_photos`,
//! jamais un troisième chiffre : une fiche a été prise sur la vignette même
//! que l'autre chemin rouvre.
//!
//! **Le seuil de flou n'est pas une constante.** La curation n'écarte
//! aucune photo pour son flou dans l'absolu : la netteté ne sert qu'à
//! départager une rafale ou une scène (`pipeline::dedup`), et l'analyse
//! prévient qu'elle ne se compare qu'entre photos de tailles voisines. Une
//! photo est donc dite floue quand elle tombe dans le dernier décile de
//! netteté de son dossier. Sous `pipeline::PETIT_DOSSIER`, où la curation
//! coupe ses propres règles statistiques, le décile se coupe aussi : sur
//! cinq photos, il désignerait toujours la moins nette, floue ou non.
//!
//! Un dossier entièrement net a donc toujours un dixième de photos dites
//! floues. Un seuil absolu devait le corriger ; il a été cherché
//! (`banc_seuil_de_flou`, `docs/mesures/2026-10-17-seuil-de-flou.json`) et
//! n'existe pas sur cette mesure : floutée d'un gaussien σ = 3, une scène
//! texturée garde une variance du laplacien (jusqu'à 936) bien au-dessus du
//! 2ᵉ centile des originales (63). La netteté dit la texture avant le flou.

use crate::analyze;
use crate::confinement::Racine;
use crate::releve::Releve;
use anyhow::{Context, Result};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::path::Path;

/// Ce qu'une photo dit d'elle-même à l'alerte.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Mesure {
    /// Taille de l'original, orientation appliquée ; le capteur pour un RAW.
    pub largeur: u32,
    pub hauteur: u32,
    /// `Analysis::sharpness`, mesurée sur la vignette.
    pub nettete: f64,
    /// `Analysis::exposure`, 0..1, celle de l'original.
    pub exposition: f64,
}

/// Le relevé tel que l'app le lit : par `src`, et le seuil qui en découle.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ReleveAlbum {
    pub photos: BTreeMap<String, Mesure>,
    /// Netteté à partir de laquelle, et au-dessous, une photo est floue :
    /// le haut du dernier décile du dossier. `None` sous `PETIT_DOSSIER`.
    pub seuil_flou: Option<f64>,
}

/// La part du dossier dite floue : le dernier décile.
pub const PART_FLOUE: f64 = 0.1;

/// La netteté la plus haute du dernier décile, ou `None` quand le dossier
/// est trop petit pour qu'un décile veuille dire quelque chose. Une photo
/// est floue quand sa netteté est au plus ce seuil.
pub fn seuil_de_flou(nettetes: &[f64]) -> Option<f64> {
    if nettetes.len() < crate::pipeline::PETIT_DOSSIER {
        return None;
    }
    let mut v = nettetes.to_vec();
    v.sort_by(f64::total_cmp);
    let n = (v.len() as f64 * PART_FLOUE).ceil() as usize;
    Some(v[n.max(1) - 1])
}

/// Le relevé de l'album rangé dans `dir`, dont les photos vivent sous
/// `root`. Une photo dont la vignette ou l'en-tête ne se lit pas manque,
/// et une photo qui manque ne porte aucune alerte : l'alerte ne s'invente
/// rien.
pub fn releve_album(dir: &Path, root: &Path) -> Result<ReleveAlbum> {
    let photos: BTreeMap<String, Mesure> = match Releve::dans_album(dir)? {
        Some(releve) => releve
            .photos
            .iter()
            .map(|p| {
                (
                    releve.src(&p.path),
                    Mesure {
                        largeur: p.orig.0,
                        hauteur: p.orig.1,
                        nettete: p.analysis.sharpness,
                        exposition: p.analysis.exposure,
                    },
                )
            })
            .collect(),
        None => depuis_les_vignettes(dir, root)?,
    };
    let nettetes: Vec<f64> = photos.values().map(|m| m.nettete).collect();
    Ok(ReleveAlbum {
        seuil_flou: seuil_de_flou(&nettetes),
        photos,
    })
}

/// Chaque photo de `thumbs.json` — tout le dossier, réserve comprise :
/// sa vignette pour la netteté, l'en-tête de son original pour la taille,
/// par la seule règle de taille du projet (`heic::oriented_dimensions`).
fn depuis_les_vignettes(dir: &Path, root: &Path) -> Result<BTreeMap<String, Mesure>> {
    let index = dir.join("thumbs.json");
    if !index.is_file() {
        return Ok(BTreeMap::new());
    }
    let thumbs: HashMap<String, String> =
        serde_json::from_str(&std::fs::read_to_string(&index)?).context("thumbs.json illisible")?;
    let racine = Racine::new(root);
    Ok(thumbs
        .par_iter()
        .filter_map(|(src, nom)| Some((src.clone(), par_la_vignette(dir, &racine, src, nom)?)))
        .collect())
}

/// Une photo, par sa vignette et l'en-tête de son original : le seul calcul
/// du chemin sans relevé, que le dossier entier et la fiche d'une photo
/// partagent.
fn par_la_vignette(dir: &Path, racine: &Racine, src: &str, nom: &str) -> Option<Mesure> {
    let vignette = crate::thumb::chemin(dir, nom)?;
    let img = image::open(vignette).ok()?;
    let (nettete, exposition) = analyze::nettete_et_exposition(&img);
    // Un src refusé par `confinement` n'a pas d'original à mesurer.
    let original = racine.chemin(src).ok()?;
    let m = crate::meta::read(&original);
    let (largeur, hauteur) = crate::heic::oriented_dimensions(&original, m.orientation).ok()?;
    Some(Mesure {
        largeur,
        hauteur,
        nettete,
        exposition,
    })
}

/// Ce que l'alerte lit d'une seule photo, par les deux mêmes chemins que
/// `releve_album` : le relevé quand l'album en porte un, sa vignette
/// sinon. Pour la fiche d'une photo, qui n'a pas à rouvrir tout le dossier.
pub fn mesure_photo(dir: &Path, root: &Path, src: &str) -> Result<Option<Mesure>> {
    if let Some(releve) = Releve::dans_album(dir)? {
        return Ok(releve
            .photos
            .iter()
            .find(|p| releve.src(&p.path) == src)
            .map(|p| Mesure {
                largeur: p.orig.0,
                hauteur: p.orig.1,
                nettete: p.analysis.sharpness,
                exposition: p.analysis.exposure,
            }));
    }
    let index = dir.join("thumbs.json");
    if !index.is_file() {
        return Ok(None);
    }
    let thumbs: HashMap<String, String> =
        serde_json::from_str(&std::fs::read_to_string(&index)?).context("thumbs.json illisible")?;
    Ok(thumbs
        .get(src)
        .and_then(|nom| par_la_vignette(dir, &Racine::new(root), src, nom)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    fn dossier(nom: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("booklibre-qualite-{nom}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// Une fiche réduite à ce que l'alerte lit.
    fn photo(racine: &Path, nom: &str, nettete: f64) -> crate::pipeline::Photo {
        crate::pipeline::Photo {
            path: racine.join(nom),
            meta: crate::meta::PhotoMeta {
                taken: chrono::NaiveDateTime::default(),
                taken_reliable: false,
                orientation: 1,
                gps: None,
                model: None,
                rating: None,
                make: None,
                lens: None,
                f_number: None,
                exposure_time: None,
                iso: None,
                focal_mm: None,
            },
            analysis: crate::analyze::Analysis {
                dhash: 0,
                phash: 0,
                colorsig: [0; 12],
                sharpness: nettete,
                exposure: 0.25,
                width: 400,
                height: 300,
            },
            orig: (4000, 3000),
            faces: vec![],
            focal: None,
        }
    }

    #[test]
    fn le_seuil_est_le_haut_du_dernier_decile() {
        // Trente photos, nettetés 1 à 30 dans le désordre : le dernier
        // décile en compte trois, 1, 2 et 3.
        let v: Vec<f64> = (1..=30).rev().map(f64::from).collect();
        assert_eq!(seuil_de_flou(&v), Some(3.0));
        // Trente et une : le décile en prend quatre, arrondi au-dessus,
        // jamais zéro photo dans un dossier qui en a assez.
        let v: Vec<f64> = (1..=31).map(f64::from).collect();
        assert_eq!(seuil_de_flou(&v), Some(4.0));
    }

    #[test]
    fn sous_le_petit_dossier_aucune_photo_n_est_floue() {
        let n = crate::pipeline::PETIT_DOSSIER;
        let v: Vec<f64> = (1..n).map(|i| i as f64).collect();
        assert_eq!(seuil_de_flou(&v), None);
        let v: Vec<f64> = (1..=n).map(|i| i as f64).collect();
        assert!(seuil_de_flou(&v).is_some());
    }

    /// Un album composé depuis ses fiches : le relevé fait foi, ses tailles
    /// d'origine et ses mesures passent telles quelles, sous la clé
    /// `Releve::src` (une fiche relue porte `jeu/photo.jpg`, un slot
    /// `photo.jpg`).
    #[test]
    fn le_releve_de_l_album_fait_foi() {
        let dir = dossier("releve");
        let racine = dir.join("vacances");
        let photos = (0..30)
            .map(|i| photo(&racine, &format!("p{i:02}.jpg"), f64::from(i) + 0.5))
            .collect();
        let releve = Releve {
            version: crate::releve::VERSION,
            racine,
            skipped_heic: 0,
            skipped_raw: 0,
            skipped_other: 0,
            illisibles: vec![],
            editees: vec![],
            photos,
            vignettes: false,
        };
        releve.ecrire(&dir.join(crate::releve::FICHIER)).unwrap();
        let r = releve_album(&dir, Path::new("/nulle/part")).unwrap();
        assert_eq!(r.photos.len(), 30);
        assert_eq!(
            r.photos["p00.jpg"],
            Mesure {
                largeur: 4000,
                hauteur: 3000,
                nettete: 0.5,
                exposition: 0.25
            }
        );
        assert_eq!(r.seuil_flou, Some(2.5));
        let _ = fs::remove_dir_all(&dir);
    }

    /// Sans relevé : les vignettes de `thumbs.json` pour la netteté, l'en-tête
    /// de l'original pour la taille. Une vignette absente ou un original
    /// introuvable font manquer la photo, sans faire échouer le reste.
    #[test]
    fn sans_releve_les_vignettes_et_les_en_tetes() {
        let dir = dossier("vignettes");
        let root = dir.join("photos");
        let cache = dir.join(".cache").join("thumbs");
        fs::create_dir_all(&cache).unwrap();
        fs::create_dir_all(&root).unwrap();
        let rayures = image::ImageBuffer::from_fn(64, 48, |x, _| {
            image::Rgb(if x % 2 == 0 {
                [0u8, 0, 0]
            } else {
                [255, 255, 255]
            })
        });
        let uni = image::ImageBuffer::from_fn(64, 48, |_, _| image::Rgb([128u8, 128, 128]));
        rayures.save(cache.join("v-nette.png")).unwrap();
        uni.save(cache.join("v-floue.png")).unwrap();
        // Les originaux : un PNG de 640 × 480, un de 320 × 240.
        image::ImageBuffer::from_fn(640, 480, |_, _| image::Rgb([1u8, 2, 3]))
            .save(root.join("nette.png"))
            .unwrap();
        image::ImageBuffer::from_fn(320, 240, |_, _| image::Rgb([1u8, 2, 3]))
            .save(root.join("floue.png"))
            .unwrap();
        let thumbs: HashMap<&str, &str> = [
            ("nette.png", "v-nette.png"),
            ("floue.png", "v-floue.png"),
            ("sans-vignette.png", "v-perdue.png"),
            ("sans-original.png", "v-nette.png"),
        ]
        .into_iter()
        .collect();
        fs::write(
            dir.join("thumbs.json"),
            serde_json::to_string(&thumbs).unwrap(),
        )
        .unwrap();

        let r = releve_album(&dir, &root).unwrap();
        assert_eq!(r.photos.len(), 2, "{:?}", r.photos.keys());
        let (nette, floue) = (&r.photos["nette.png"], &r.photos["floue.png"]);
        assert_eq!((nette.largeur, nette.hauteur), (640, 480));
        assert_eq!((floue.largeur, floue.hauteur), (320, 240));
        // Les mesures sont celles de l'analyse elle-même, au bit près.
        let a = analyze::analyze(&image::open(cache.join("v-nette.png")).unwrap());
        assert_eq!(nette.nettete.to_bits(), a.sharpness.to_bits());
        assert_eq!(nette.exposition.to_bits(), a.exposure.to_bits());
        assert!(nette.nettete > floue.nettete);
        assert_eq!(r.seuil_flou, None, "deux photos, aucun décile");
        let _ = fs::remove_dir_all(&dir);
    }

    /// Les centiles d'une population, par rang le plus proche.
    fn centiles(v: &[f64]) -> serde_json::Value {
        let mut v = v.to_vec();
        v.sort_by(f64::total_cmp);
        let rang = |p: f64| v[((v.len() as f64 * p).ceil() as usize).clamp(1, v.len()) - 1];
        serde_json::json!({
            "n": v.len(),
            "min": v[0],
            "p1": rang(0.01),
            "p2": rang(0.02),
            "p5": rang(0.05),
            "p10": rang(0.10),
            "p50": rang(0.50),
            "p90": rang(0.90),
            "max": v[v.len() - 1],
        })
    }

    /// Le seuil absolu de flou se mesure. Chaque vignette des trois jeux et
    /// des huit RAW, prise par le chemin même de l'analyse
    /// (`ThumbCache::get`), est mesurée telle quelle, puis floutée d'un
    /// gaussien σ = 1,5 et σ = 3 px à sa taille. Le seuil est le haut des
    /// floutées σ = 3, s'il reste sous le 2ᵉ centile des originales ; sinon
    /// aucun chiffre n'est réglé au jugé. Écrit la mesure dans
    /// `docs/mesures/` (`BOOKLIBRE_MESURE`) et le compte de photos floues par
    /// jeu, avant (le décile seul) et après.
    /// `cargo test -p booklibre-core --release banc_seuil_de_flou -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn banc_seuil_de_flou() {
        let home = PathBuf::from(std::env::var("HOME").unwrap());
        let jeux = home.join("Pictures/booklibre-testsets");
        let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let cache = crate::thumb::ThumbCache::new(&repo.join(".albums/banc-flou")).unwrap();
        let mut par_jeu = Vec::new();
        let (mut tous_o, mut tous_15, mut tous_3) = (Vec::new(), Vec::new(), Vec::new());
        for jeu in ["corse-2013", "mauritanie-2019", "random-2024", "raw"] {
            let images = crate::scan::scan(&jeux.join(jeu)).images;
            assert!(!images.is_empty(), "{jeu} absent");
            let mesures: Vec<(f64, f64, f64)> = images
                .par_iter()
                .filter_map(|p| {
                    let m = crate::meta::read(p);
                    let img = cache.get(p, m.orientation).ok()?;
                    let net = |i: &image::DynamicImage| analyze::nettete_et_exposition(i).0;
                    let flou =
                        |s: f32| image::DynamicImage::ImageRgba8(image::imageops::blur(&img, s));
                    Some((net(&img), net(&flou(1.5)), net(&flou(3.0))))
                })
                .collect();
            println!("{jeu} : {} photos sur {}", mesures.len(), images.len());
            let o: Vec<f64> = mesures.iter().map(|m| m.0).collect();
            tous_o.extend(&o);
            tous_15.extend(mesures.iter().map(|m| m.1));
            tous_3.extend(mesures.iter().map(|m| m.2));
            par_jeu.push((jeu, o, mesures));
        }
        let haut_3 = tous_3.iter().copied().fold(f64::MIN, f64::max);
        let mut triees = tous_o.clone();
        triees.sort_by(f64::total_cmp);
        let p2 = triees[((triees.len() as f64 * 0.02).ceil() as usize).max(1) - 1];
        let tient = haut_3 < p2;
        let mut jeux_json = serde_json::Map::new();
        for (jeu, o, mesures) in &par_jeu {
            let decile = {
                let mut v = o.clone();
                v.sort_by(f64::total_cmp);
                v[((v.len() as f64 * PART_FLOUE).ceil() as usize).max(1) - 1]
            };
            let avant = o.iter().filter(|&&n| n <= decile).count();
            let apres = o.iter().filter(|&&n| n <= decile.min(haut_3)).count();
            let floutees_3 = mesures.iter().filter(|m| m.2 <= decile.min(haut_3)).count();
            println!(
                "{jeu:<16} décile {decile:>9.2}  avant {avant:>3}  après {apres:>3}  floutées σ=3 attrapées {floutees_3}/{}",
                mesures.len()
            );
            jeux_json.insert(
                jeu.to_string(),
                serde_json::json!({
                    "photos": o.len(),
                    "seuil_decile": decile,
                    "floues_avant": avant,
                    "floues_apres": if tient { serde_json::json!(apres) } else { serde_json::Value::Null },
                    "floutees_sigma_3_attrapees": floutees_3,
                    "originales": centiles(o),
                    "sigma_1_5": centiles(&mesures.iter().map(|m| m.1).collect::<Vec<_>>()),
                    "sigma_3": centiles(&mesures.iter().map(|m| m.2).collect::<Vec<_>>()),
                }),
            );
        }
        println!("haut des floutées σ=3 : {haut_3:.3} ; 2ᵉ centile des originales : {p2:.3} ; tient : {tient}");
        let mesure = serde_json::json!({
            "banc": "qualite::tests::banc_seuil_de_flou",
            "mesure": "analyze::nettete_et_exposition sur la vignette de ThumbCache::get (1600 px), floutée par image::imageops::blur",
            "regle": "seuil = haut des floutées σ = 3 s'il reste sous le 2e centile des originales",
            "haut_sigma_3": haut_3,
            "p2_originales": p2,
            "tient": tient,
            "seuil_absolu": if tient { serde_json::json!(haut_3) } else { serde_json::Value::Null },
            "ensemble": {
                "originales": centiles(&tous_o),
                "sigma_1_5": centiles(&tous_15),
                "sigma_3": centiles(&tous_3),
            },
            "jeux": jeux_json,
        });
        if let Ok(chemin) = std::env::var("BOOKLIBRE_MESURE") {
            fs::write(
                &chemin,
                serde_json::to_string_pretty(&mesure).unwrap() + "\n",
            )
            .unwrap();
            println!("écrit : {chemin}");
        }
    }

    #[test]
    fn un_dossier_sans_releve_ni_vignettes_rend_un_releve_vide() {
        let dir = dossier("vide");
        assert_eq!(releve_album(&dir, &dir).unwrap(), ReleveAlbum::default());
        let _ = fs::remove_dir_all(&dir);
    }

    /// Le banc du badge « trop petite » (1.1-a) : d'où vient-il, sur les
    /// pleines pages ? Chaque jeu de référence est composé brut depuis ses
    /// fiches dans les cinq formats imprimables, puis chaque case est mesurée
    /// trois fois : par le moteur (la case de la scène, la taille que le
    /// Composer a lue dans la fiche), par l'écran (`badgesDe` : la case de
    /// `slots_for`, la taille de `releve_album`), et contre l'en-tête de
    /// l'original sur le disque (ce que l'app lit d'un album composé depuis
    /// ses photos, qui n'a pas de relevé). Pour chaque pleine page, la tête
    /// de « Remplacer par… » avant et après 1.1-a.
    ///
    /// `BOOKLIBRE_MESURE=docs/mesures/2026-10-19-badges-pleine-page.json
    /// cargo test -p booklibre-core --release banc_badges_pleine_page --
    /// --ignored --nocapture`, depuis la racine du dépôt.
    #[test]
    #[ignore]
    fn banc_badges_pleine_page() {
        use crate::audit::MIN_EFFECTIVE_PPI;
        use crate::model::Album;
        use crate::print::effective_ppi;
        use serde_json::json;

        let fiches = Path::new(env!("CARGO_MANIFEST_DIR")).join("fiches");
        let testsets = crate::maison::vrai_dossier_personnel()
            .expect("dossier personnel")
            .join("Pictures/booklibre-testsets");
        let tmp =
            std::env::temp_dir().join(format!("booklibre-banc-badges-{}", std::process::id()));
        let mut lignes = Vec::new();
        let mut total = [0usize; 6];
        for jeu in ["corse-2013", "mauritanie-2019", "random-2024"] {
            for format in crate::commande::formats_imprimables() {
                let out = tmp.join(format!("{jeu}-{format}"));
                let releve = Releve::lire(&fiches.join(format!("{jeu}.json"))).unwrap();
                crate::build::composer(
                    releve,
                    &out,
                    crate::build::BuildOptions {
                        trim: crate::format::parse(format).unwrap(),
                        aujourdhui: chrono::NaiveDate::from_ymd_opt(2026, 10, 19),
                        ..Default::default()
                    },
                )
                .unwrap();
                let album: Album =
                    serde_json::from_str(&fs::read_to_string(out.join("album.json")).unwrap())
                        .unwrap();
                let fiche: HashMap<String, (u32, u32)> = Releve::dans_album(&out)
                    .unwrap()
                    .map(|r| r.photos.iter().map(|p| (r.src(&p.path), p.orig)).collect())
                    .unwrap();
                let ecran = releve_album(&out, Path::new(&album.root)).unwrap();
                let originaux = testsets.join(jeu);
                let entete = |src: &str| -> Option<(u32, u32)> {
                    let chemin = originaux.join(src);
                    chemin.is_file().then_some(())?;
                    let m = crate::meta::read(&chemin);
                    crate::heic::oriented_dimensions(&chemin, m.orientation).ok()
                };
                let g = crate::pdf::geometry(&album);
                let page = album.trim_mm.w * album.trim_mm.h;
                let (mut cases, mut sous_moteur, mut sous_ecran, mut sous_entete) = (0, 0, 0, 0);
                let (mut pleines, mut pleines_sous, mut tete_avant, mut tete_apres) = (0, 0, 0, 0);
                let mut ecarts = Vec::new();
                let mut details = Vec::new();
                for (si, spread) in album.spreads.iter().enumerate() {
                    let scene = crate::scene::Scene::of(spread, &g);
                    let gabarit = crate::pdf::slots_for(&spread.template, spread.slots.len(), &g);
                    for o in &scene.objects {
                        let crate::scene::Role::Photo {
                            cell, src, zoom, ..
                        } = &o.role
                        else {
                            continue;
                        };
                        cases += 1;
                        let (fw, fh) = fiche[src];
                        let moteur = effective_ppi(&o.rect, fw, fh, *zoom);
                        let m = &ecran.photos[src];
                        let ecran_ppi = effective_ppi(&gabarit[*cell], m.largeur, m.hauteur, *zoom);
                        let disque = entete(src).map(|(w, h)| effective_ppi(&o.rect, w, h, *zoom));
                        sous_moteur += usize::from(moteur < MIN_EFFECTIVE_PPI);
                        sous_ecran += usize::from(ecran_ppi < MIN_EFFECTIVE_PPI);
                        sous_entete += usize::from(disque.is_some_and(|p| p < MIN_EFFECTIVE_PPI));
                        if (moteur - ecran_ppi).abs() > 1e-9
                            || disque.is_some_and(|p| (p - moteur).abs() > 1e-9)
                        {
                            ecarts.push(json!({ "planche": si + 1, "case": cell, "src": src,
                                "moteur": moteur, "ecran": ecran_ppi, "entete": disque }));
                        }
                        // Seule sur sa page : la moitié d'une page au moins.
                        let pleine = o.rect.w * o.rect.h >= 0.5 * page;
                        if moteur < MIN_EFFECTIVE_PPI {
                            details.push(json!({ "planche": si + 1, "case": cell, "src": src,
                                "gabarit": spread.template, "pleine_page": pleine, "ppi": moteur.round() }));
                        }
                        if !pleine {
                            continue;
                        }
                        pleines += 1;
                        pleines_sous += usize::from(moteur < MIN_EFFECTIVE_PPI);
                        let ppi_de = |c: &crate::reserve::Candidate| {
                            let (w, h) = fiche[&c.src];
                            effective_ppi(&o.rect, w, h, 1.0)
                        };
                        let avant =
                            crate::reserve::reserve_classee(&out, &album, si, None).unwrap();
                        let apres =
                            crate::reserve::reserve_classee(&out, &album, si, Some(*cell)).unwrap();
                        let (a, b) = (
                            avant.candidats.first().map(ppi_de),
                            apres.candidats.first().map(ppi_de),
                        );
                        tete_avant += usize::from(a.is_some_and(|p| p < MIN_EFFECTIVE_PPI));
                        tete_apres += usize::from(b.is_some_and(|p| p < MIN_EFFECTIVE_PPI));
                    }
                }
                for (t, n) in total.iter_mut().zip([
                    cases,
                    sous_moteur,
                    pleines,
                    pleines_sous,
                    tete_avant,
                    tete_apres,
                ]) {
                    *t += n;
                }
                eprintln!(
                    "{jeu} {format} : {cases} cases, {sous_moteur} sous {MIN_EFFECTIVE_PPI} (écran {sous_ecran}, \
                     en-tête {sous_entete}), {} écarts ; {pleines} pleines pages dont {pleines_sous} sous ; \
                     tête de Remplacer sous le seuil : {tete_avant} avant, {tete_apres} après",
                    ecarts.len()
                );
                lignes.push(json!({
                    "jeu": jeu, "format": format, "planches": album.spreads.len(), "cases": cases,
                    "sous_resolution": { "moteur": sous_moteur, "ecran": sous_ecran, "entete_original": sous_entete },
                    "ecarts_moteur_ecran": ecarts,
                    "pleines_pages": pleines, "pleines_pages_sous_resolution": pleines_sous,
                    "detail_sous_resolution": details,
                    "remplacer_tete_sous_resolution": { "avant": tete_avant, "apres": tete_apres },
                }));
                let _ = fs::remove_dir_all(&out);
            }
        }
        let [cases, sous, pleines, pleines_sous, avant, apres] = total;
        let rapport = json!({
            "date": "2026-10-19",
            "banc": "qualite::tests::banc_badges_pleine_page",
            "seuil_ppi": MIN_EFFECTIVE_PPI,
            "pleine_page": "case d'au moins la moitié de la surface d'une page",
            "totaux": { "cases": cases, "sous_resolution": sous, "pleines_pages": pleines,
                "pleines_pages_sous_resolution": pleines_sous,
                "remplacer_tete_sous_resolution": { "avant": avant, "apres": apres } },
            "albums": lignes,
        });
        let texte = serde_json::to_string_pretty(&rapport).unwrap();
        match std::env::var("BOOKLIBRE_MESURE") {
            Ok(chemin) => fs::write(chemin, texte + "\n").unwrap(),
            Err(_) => println!("{texte}"),
        }
        let _ = fs::remove_dir_all(&tmp);
    }
}
