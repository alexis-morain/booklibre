//! Un relevé d'essai, servi par un faux transport : ni réseau, ni donnée d'un
//! tiers. Le relief est un cône, la mer un coin de chaque tuile.

use super::*;
use crate::carte::tuile::tests::couche_d_essai;
use crate::carte::{dessin_d_une_carte, Cadrage, FondDeCarte, Itineraire, ReglagesCarte};
use crate::voyage::lien::Reponse;

/// Un dossier à soi, effacé à la fin du test.
pub(in crate::carte) struct Dossier(PathBuf);

impl Dossier {
    pub(in crate::carte) fn neuf() -> Dossier {
        static RANG: AtomicUsize = AtomicUsize::new(0);
        let d = std::env::temp_dir().join(format!(
            "booklibre-releve-{}-{}",
            std::process::id(),
            RANG.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        Dossier(d)
    }

    pub(in crate::carte) fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Dossier {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

type Truque = Box<dyn Fn(&str) -> Option<Result<Reponse, String>> + Sync>;

/// Le service qui répond juste, sauf ce que `truque` répond à sa place.
pub(in crate::carte) struct Faux {
    truque: Truque,
    sources: Option<&'static str>,
    pub urls: Mutex<Vec<String>>,
    /// Les requêtes en cours, et le plus qu'il y en ait eu.
    ensemble: Mutex<(usize, usize)>,
}

pub(in crate::carte) fn service() -> Faux {
    Faux {
        truque: Box::new(|_| None),
        sources: Some("srtm/N41E008.tif, etopo1/x.tif"),
        urls: Mutex::new(vec![]),
        ensemble: Mutex::new((0, 0)),
    }
}

pub(in crate::carte) fn truque(
    f: impl Fn(&str) -> Option<Result<Reponse, String>> + Sync + 'static,
) -> Faux {
    Faux {
        truque: Box::new(f),
        ..service()
    }
}

pub(in crate::carte) fn reponse(statut: u16, corps: Vec<u8>) -> Result<Reponse, String> {
    Ok(Reponse { statut, corps })
}

fn png(cote: u32) -> Vec<u8> {
    let i = image::RgbImage::from_fn(cote, cote, |x, y| {
        let r = (f64::from(x) - 128.0).hypot(f64::from(y) - 128.0);
        let v = 32768.0 + 1500.0 - 12.0 * r;
        image::Rgb([(v / 256.0) as u8, (v % 256.0) as u8, 0])
    });
    let mut o = std::io::Cursor::new(Vec::new());
    i.write_to(&mut o, image::ImageFormat::Png).unwrap();
    o.into_inner()
}

fn traits() -> Vec<u8> {
    [
        couche_d_essai("poi", &[(2, "x", vec![vec![(0, 0), (9, 9)]])]),
        couche_d_essai(
            "water",
            &[(3, "ocean", vec![vec![(0, 0), (2048, 0), (0, 2048)]])],
        ),
        couche_d_essai(
            "transportation",
            &[(2, "primary", vec![vec![(0, 4096), (4096, 0)]])],
        ),
    ]
    .concat()
}

impl Transport for Faux {
    fn get(&self, url: &str, _: u64) -> Result<Reponse, String> {
        {
            let mut e = self.ensemble.lock().unwrap();
            e.0 += 1;
            e.1 = e.1.max(e.0);
        }
        std::thread::sleep(Duration::from_millis(1));
        self.ensemble.lock().unwrap().0 -= 1;
        self.urls.lock().unwrap().push(url.into());
        if let Some(r) = (self.truque)(url) {
            return r;
        }
        if url == INDEX {
            return reponse(
                200,
                br#"{"tiles":["https://tiles.openfreemap.org/planet/20261201_x/{z}/{x}/{y}.pbf"]}"#
                    .to_vec(),
            );
        }
        reponse(
            200,
            if url.ends_with(".png") {
                png(256)
            } else {
                traits()
            },
        )
    }

    fn get_entete(
        &self,
        url: &str,
        plafond: u64,
        entete: &str,
    ) -> Result<(Reponse, Option<String>), String> {
        let vu = (entete == ENTETE_SOURCES).then_some(self.sources).flatten();
        Ok((self.get(url, plafond)?, vu.map(String::from)))
    }
}

pub(in crate::carte) fn reglages(lat: f64, lon: f64, demi_km: f64) -> ReglagesCarte {
    ReglagesCarte {
        cadrage: Some(Cadrage { lat, lon, demi_km }),
        fond: FondDeCarte::Detaille,
        ajoutes: vec![crate::carte::LieuAjoute {
            id: "ajout:1".into(),
            nom: "Ici".into(),
            lat,
            lon,
        }],
        ..Default::default()
    }
}

pub(in crate::carte) fn dessin(r: &ReglagesCarte, dir: Option<&Path>) -> Dessin {
    let fonds = dir.map(|d| d.join(DOSSIER));
    let vide = Itineraire {
        des_photos: true,
        ..Default::default()
    };
    dessin_d_une_carte(&vide, 0..0, r, 150.0, None, fonds.as_deref()).unwrap()
}

fn corse() -> ReglagesCarte {
    reglages(42.16, 9.08, 112.0)
}

fn prendre_tout(dir: &Path, r: &ReglagesCarte, t: &Faux) -> Result<Bilan, Erreur> {
    telecharger(dir, &dessin(r, None), t, Duration::ZERO, &|_, _| true)
}

fn sources(dir: &Path) -> Vec<PathBuf> {
    fichiers(&dir.join(DOSSIER))
        .into_iter()
        .map(|f| f.0)
        .collect()
}

#[test]
fn un_releve_se_telecharge_se_garde_et_se_relit() {
    let dir = Dossier::neuf();
    let t = service();
    let b = prendre_tout(dir.path(), &corse(), &t).unwrap();
    let urls = t.urls.lock().unwrap().clone();
    assert_eq!(
        urls.len(),
        b.tuiles + 1,
        "l'index, puis chaque tuile une fois"
    );
    assert!(b.tuiles <= TUILES_PAR_CARTE);
    assert!(t.ensemble.lock().unwrap().1 <= PARALLELES);
    assert!(urls.iter().all(|u| u == INDEX
        || u.starts_with("https://tiles.openfreemap.org/planet/20261201_x/")
        || u.starts_with(RELIEF)));

    let e = Emprise::de(&dessin(&corse(), None)).unwrap();
    let r = trouver(&dir.path().join(DOSSIER), &e)
        .unwrap()
        .lire()
        .unwrap();
    assert_eq!(r.tuiles.len(), r.traits.nombre());
    let noms: Vec<_> = r.tuiles[0].iter().map(|c| c.nom.as_str()).collect();
    assert_eq!(
        noms,
        ["water", "transportation"],
        "le reste ne se garde pas"
    );
    let sommet = r.altitudes.iter().copied().fold(f32::MIN, f32::max);
    assert_eq!(sommet, 1500.0);
    assert_eq!(
        organismes(dir.path()),
        ["etopo1".to_string(), "srtm".to_string()].into()
    );
}

#[test]
fn deux_telechargements_donnent_le_meme_fichier() {
    let lire = || {
        let dir = Dossier::neuf();
        let b = prendre_tout(dir.path(), &corse(), &service()).unwrap();
        std::fs::read(dir.path().join(DOSSIER).join(b.fichier)).unwrap()
    };
    assert!(lire() == lire());
}

#[test]
fn un_cadre_a_cheval_sur_l_antimeridien_reste_d_un_bloc() {
    let dir = Dossier::neuf();
    let r = reglages(-17.0, 179.9, 100.0);
    let t = service();
    prendre_tout(dir.path(), &r, &t).unwrap();
    for u in t.urls.lock().unwrap().iter().filter(|u| *u != INDEX) {
        assert!(!u.contains('-') || u.starts_with(RELIEF), "{u}");
        assert!(!u.contains("/-"), "{u}");
    }
    // Le même endroit cadré de l'autre côté : le relevé sert encore.
    for lon in [179.9, -180.1] {
        let d = dessin(&reglages(-17.0, lon, 100.0), Some(dir.path()));
        assert_eq!(d.fond_refus, None, "{lon}");
    }
}

#[test]
fn les_plafonds_tiennent_pour_toute_carte() {
    for lat in [-80.0, -45.0, 0.0, 42.0, 70.0, 84.0] {
        for demi in [2.0, 6.5, 30.0, 112.0, 600.0, 1200.0] {
            let Ok(e) = Emprise::de(&dessin(&reglages(lat, 9.0, demi), None)) else {
                continue;
            };
            let (t, r) = e.plages();
            assert!(t.nombre() + r.nombre() <= TUILES_PAR_CARTE, "{lat} {demi}");
            assert!(t.valide(ZOOM_TRAITS_MAX) && r.valide(ZOOM_RELIEF_MAX));
            assert!(t.couvre(&e, 0.0) && r.couvre(&e, 0.0), "{lat} {demi}");
        }
    }
    const { assert!(TUILES_PAR_CARTE <= TUILES_MAX) };
}

#[test]
fn les_octets_se_reservent_avant_de_partir() {
    let c = Compte(Mutex::new((0, 0)));
    c.reserver(OCTETS_MAX - 10).unwrap();
    assert_eq!(c.reserver(11), Err(Erreur::TropGros));
    c.solder(OCTETS_MAX - 10, 100);
    c.reserver(OCTETS_MAX - 100).unwrap();
    assert_eq!(c.reserver(1), Err(Erreur::TropGros));
}

#[test]
fn un_service_qui_peine_se_reprend_puis_se_dit() {
    // La première réponse à chaque adresse est un 429 : trois essais suffisent.
    let vues = Mutex::new(BTreeSet::new());
    let t = truque(move |u| {
        vues.lock()
            .unwrap()
            .insert(u.to_string())
            .then(|| reponse(429, vec![]))
    });
    let dir = Dossier::neuf();
    prendre_tout(dir.path(), &corse(), &t).unwrap();

    for (statut, essais) in [(503, ESSAIS as usize), (404, 1)] {
        let dir = Dossier::neuf();
        let t = truque(move |_| Some(reponse(statut, vec![])));
        assert_eq!(
            prendre_tout(dir.path(), &corse(), &t),
            Err(Erreur::Statut(statut))
        );
        assert_eq!(t.urls.lock().unwrap().len(), essais);
        assert!(!dir.path().join(DOSSIER).exists());
    }
}

/// Une réponse abîmée arrête tout, et rien ne reste sur le disque.
#[test]
fn une_reponse_abimee_se_refuse_et_n_ecrit_rien() {
    type Cas = (&'static str, fn() -> Vec<u8>, &'static str);
    let cas: [Cas; 9] = [
        ("planet", || b"<html>".to_vec(), "format"),
        ("planet", || br#"{"tiles":[]}"#.to_vec(), "format"),
        (
            "planet",
            || br#"{"tiles":["https://ailleurs.example/planet/a/{z}/{x}/{y}.pbf"]}"#.to_vec(),
            "format",
        ),
        (
            "planet",
            || {
                br#"{"tiles":["https://tiles.openfreemap.org/planet/../a/{z}/{x}/{y}.pbf"]}"#
                    .to_vec()
            },
            "format",
        ),
        (".pbf", || b"<html>".to_vec(), "format"),
        (
            ".pbf",
            || vec![0; TUILE_TRAITS_MAX as usize + 1],
            "trop_gros",
        ),
        (".png", || png(256)[..200].to_vec(), "format"),
        (".png", || png(255), "format"),
        (".png", || png(512), "format"),
    ];
    for (fin, corps, genre) in cas {
        let dir = Dossier::neuf();
        let t = truque(move |u| u.ends_with(fin).then(|| reponse(200, corps())));
        let e = prendre_tout(dir.path(), &corse(), &t).unwrap_err();
        assert_eq!(e.genre(), genre, "{fin} : {e}");
        assert!(sources(dir.path()).is_empty());
    }
}

#[test]
fn un_reseau_coupe_se_dit() {
    let dir = Dossier::neuf();
    let t = truque(|_| Some(Err("pas de route".into())));
    let e = prendre_tout(dir.path(), &corse(), &t).unwrap_err();
    assert_eq!(e.genre(), "reseau");
}

#[test]
fn un_arret_demande_arrete_sans_rien_ecrire() {
    let dir = Dossier::neuf();
    let t = service();
    let d = dessin(&corse(), None);
    let r = telecharger(dir.path(), &d, &t, Duration::ZERO, &|n, _| n < 3);
    assert_eq!(r, Err(Erreur::Annule));
    assert!(sources(dir.path()).is_empty());
    assert!(t.urls.lock().unwrap().len() < 12);
}

#[test]
fn une_carte_du_monde_ne_telecharge_rien() {
    let dir = Dossier::neuf();
    let t = service();
    let r = reglages(20.0, 0.0, 9000.0);
    assert_eq!(prendre_tout(dir.path(), &r, &t), Err(Erreur::Monde));
    assert!(t.urls.lock().unwrap().is_empty());
}

#[test]
fn un_fichier_abime_se_refuse_sans_paniquer() {
    let (l, h) = (COTE_TUILE, COTE_TUILE);
    let une = |z| Plage {
        z,
        x0: 0,
        y0: 0,
        x1: 0,
        y1: 0,
    };
    let tuile = tuile::filtrer(&traits(), &COUCHES).unwrap();
    let e = EnTete {
        traits: une(0),
        relief: une(0),
        pas_m: 1.0,
        organismes: ["srtm".to_string()].into(),
        tailles: vec![tuile.len() as u32],
        traits_octets: compresser(&tuile).len() as u64,
    };
    let pas: Vec<i32> = (0..(l * h) as i32).map(|i| i % 97 - 40).collect();
    let relief = griller(&pas, l);
    let bon = assembler(&e, &compresser(&tuile), &relief);
    let r = depuis_octets(&bon).unwrap();
    assert!(r.altitudes.iter().zip(&pas).all(|(a, &b)| *a == b as f32));

    for n in (0..bon.len()).step_by(7) {
        assert!(depuis_octets(&bon[..n]).is_none(), "coupé à {n}");
    }
    for i in 0..bon.len() {
        let mut o = bon.clone();
        o[i] ^= 0x15;
        let _ = depuis_octets(&o);
    }
    // Des en-têtes qui mentent.
    type Faussee = fn(&mut EnTete);
    let faux: [Faussee; 8] = [
        |e| e.traits.x1 = i64::MAX,
        |e| e.traits.x0 = i64::MIN,
        |e| e.relief.z = 40,
        |e| e.relief.z = -1,
        |e| e.relief.y1 = 900,
        |e| e.pas_m = 0.0,
        |e| e.tailles = vec![u32::MAX],
        |e| e.traits_octets = u64::MAX,
    ];
    for (i, f) in faux.iter().enumerate() {
        let mut e = e.clone();
        f(&mut e);
        assert!(
            depuis_octets(&assembler(&e, &compresser(&tuile), &relief)).is_none(),
            "{i}"
        );
    }
    // Une bombe : le relief d'une tuile qui se décompresse en 50 Mo.
    let bombe = compresser(&vec![0u8; 50_000_000]);
    assert!(depuis_octets(&assembler(&e, &compresser(&tuile), &bombe)).is_none());
}

#[test]
fn les_credits_nomment_chaque_organisme_ou_tous() {
    let c = |v: &[&str]| credits(&v.iter().map(|s| s.to_string()).collect());
    assert!(c(&[]).is_empty());
    assert_eq!(c(&["srtm", "gmted"]).len(), 1);
    assert_eq!(c(&["srtm", "etopo1", "eudem"]).len(), 3);
    assert_eq!(c(&["srtm", "jamais_vu"]).len(), CREDITS.len());
    assert_eq!(codes(None), [INCONNU.to_string()].into());
    assert_eq!(c(&[INCONNU]).len(), CREDITS.len());
    assert_eq!(
        codes(Some("eudem/a.tif, srtm/b.tif,srtm/c.tif")),
        ["eudem".to_string(), "srtm".to_string()].into()
    );
}

#[test]
fn une_reponse_coupee_compte_ce_qu_elle_avait_reserve() {
    // Trois coupures au plus par adresse, et le compte s'épuise en seize.
    let c = Compte(Mutex::new((0, 0)));
    let arret = AtomicBool::new(false);
    let t = truque(|_| Some(Err("coupé".into())));
    for _ in 0..20 {
        let r = prendre(
            &t,
            &c,
            "x",
            TUILE_TRAITS_MAX,
            "",
            Duration::ZERO,
            &arret,
            &|| true,
        );
        assert!(r.is_err());
    }
    let coupees = t.urls.lock().unwrap().len() as u64;
    assert_eq!(coupees, OCTETS_MAX / TUILE_TRAITS_MAX);
}

/// Annuler pendant l'attente entre deux essais n'attend pas sa fin.
#[test]
fn une_annulation_coupe_l_attente() {
    let dir = Dossier::neuf();
    let t = truque(|_| Some(reponse(503, vec![])));
    let debut = std::time::Instant::now();
    let r = telecharger(
        dir.path(),
        &dessin(&corse(), None),
        &t,
        Duration::from_secs(60),
        &|_, _| debut.elapsed() < Duration::from_millis(150),
    );
    assert_eq!(r, Err(Erreur::Annule));
    assert!(debut.elapsed() < Duration::from_secs(5));
    assert!(sources(dir.path()).is_empty());
}

#[test]
fn deux_cadres_voisins_gardent_chacun_leur_fond() {
    let (a, b) = (reglages(45.51, 16.94, 396.0), reglages(46.04, 17.32, 396.0));
    let dir = Dossier::neuf();
    let noms = [&a, &b].map(|r| prendre_tout(dir.path(), r, &service()).unwrap().fichier);
    assert_ne!(noms[0], noms[1]);
    for r in [&a, &b] {
        assert_eq!(dessin(r, Some(dir.path())).fond_refus, None);
    }
}

#[test]
fn un_cadre_au_dela_des_tuiles_garde_le_fond_embarque() {
    let dir = Dossier::neuf();
    let r = reglages(80.0, 20.0, 700.0);
    assert_eq!(prendre_tout(dir.path(), &r, &service()), Err(Erreur::Pole));
    let d = dessin(&r, Some(dir.path()));
    assert_eq!(d.fond_refus, Some(Refus::Pole));
    assert!(d.raster.is_none());
}

/// Le chemin de l'app (K3) : la carte de l'écran, le dossier de l'album. Et
/// annuler, même sur la dernière tuile, n'écrit rien.
#[test]
fn l_app_telecharge_la_carte_de_l_ecran() {
    let dir = Dossier::neuf();
    let a = crate::carte::detail::tests::planche(dir.path());
    let crate::model::Contenu::Carte { source, reglages } = &a.spreads[0].objets[0].contenu else {
        unreachable!()
    };
    let d = crate::carte::DemandeInfos::de(source, reglages, a.spreads[0].objets[0].w);
    let infos = || crate::carte::infos_de_l_album(&a, Some(dir.path()), &d).fond_refus;
    let prendre = |suivi: &(dyn Fn(usize, usize) -> bool + Sync)| {
        crate::carte::telecharger_le_fond(&a, dir.path(), &d, &service(), Duration::ZERO, suivi)
    };
    assert_eq!(infos(), Some(Refus::Absent));
    assert_eq!(
        prendre(&|faites, total| faites < total),
        Err(Erreur::Annule)
    );
    // Et annuler pendant l'assemblage, toutes les tuiles reçues, non plus.
    let au_bout = AtomicUsize::new(0);
    assert_eq!(
        prendre(&|faites, total| faites < total || au_bout.fetch_add(1, Ordering::Relaxed) < 2),
        Err(Erreur::Annule)
    );
    assert!(!dir.path().join(DOSSIER).exists());
    prendre(&|_, _| true).unwrap();
    assert_eq!(infos(), None);
}
