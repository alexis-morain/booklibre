use super::*;
use booklibre_core::relais::{Envoi, Transport};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::VecDeque;
use std::path::PathBuf;

const ID: &str = "0123456789abcdef0123456789abcdef";
const JETON: &str = "f0e1d2c3b4a5968778695a4b3c2d1e0ff0e1d2c3b4a5968778695a4b3c2d1e0f";
const REV: &str = "abcdefabcdefabcdefabcdefabcdefab";
const REV2: &str = "11111111111111111111111111111111";
const PAGE: &str = "https://share-sandbox.booklibre.app/0123456789abcdef0123456789abcdef";
const DATE: &str = "2026-12-28T10:00:00.000Z";

fn dossier(nom: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("booklibre-apercus-{nom}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn jpeg() -> Vec<u8> {
    std::fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../booklibre-core/src/apercu/fixtures/valide-baseline.jpg"),
    )
    .unwrap()
}

fn social() -> Vec<u8> {
    std::fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../booklibre-core/src/apercu/fixtures/valide-social.jpg"),
    )
    .unwrap()
}

/// Un faux Worker : une réponse par appel, dans l'ordre ; le détail de ce qu'il
/// a reçu (méthode, URL).
struct Faux {
    reponses: RefCell<VecDeque<Result<(u16, String), String>>>,
    vus: RefCell<Vec<(String, String)>>,
}

impl Faux {
    fn new(r: Vec<(u16, String)>) -> Self {
        Faux {
            reponses: RefCell::new(r.into_iter().map(Ok).collect()),
            vus: RefCell::new(Vec::new()),
        }
    }
    fn panne() -> Self {
        Faux {
            reponses: RefCell::new(VecDeque::from([Err("hors ligne".to_string())])),
            vus: RefCell::new(Vec::new()),
        }
    }
    fn appels(&self) -> usize {
        self.vus.borrow().len()
    }
    fn rendre(&self, m: &str, url: &str) -> Result<(u16, String), String> {
        self.vus.borrow_mut().push((m.into(), url.into()));
        self.reponses
            .borrow_mut()
            .pop_front()
            .expect("une réponse était prévue")
    }
}

impl Transport for Faux {
    fn get(&self, url: &str, _: Option<&Secret>) -> Result<(u16, String), String> {
        self.rendre("GET", url)
    }
    fn post_json(&self, url: &str, _: Option<&Secret>, _: &Value) -> Result<(u16, String), String> {
        self.rendre("POST", url)
    }
    fn put_fichier(&self, _: &Envoi<'_>, _: &dyn Fn(u64)) -> Result<(u16, Option<String>), String> {
        unreachable!()
    }
    fn put_octets(
        &self,
        url: &str,
        _: &Secret,
        _: &str,
        _: &[u8],
    ) -> Result<(u16, String), String> {
        self.rendre("PUT", url)
    }
    fn delete(&self, url: &str, _: &Secret) -> Result<(u16, String), String> {
        self.rendre("DELETE", url)
    }
}

fn api<'a>(t: &'a Faux, mode: Mode) -> Apercus<'a> {
    Apercus {
        base: "https://api.exemple",
        mode,
        transport: t,
        attente: std::time::Duration::ZERO,
    }
}

fn creation() -> (u16, String) {
    (
        201,
        format!(
            r#"{{"id":"{ID}","jeton":"{JETON}","revision":"{REV}","brouillon_expire_le":"{DATE}"}}"#
        ),
    )
}

fn publie() -> (u16, String) {
    (200, json!({"url": PAGE, "expire_le": DATE}).to_string())
}

fn etat_publie() -> (u16, String) {
    (
        200,
        json!({"etat":"publie","url":PAGE,"expire_le":DATE,"revision":REV,"planches":2})
            .to_string(),
    )
}

fn ok() -> (u16, String) {
    (200, "{}".into())
}

// ---- A19 : le fichier -----------------------------------------------------------------------

/// A19 : `0600`, écriture atomique (aucun fichier temporaire ne traîne), le
/// jeton survit à la relecture et ne s'affiche jamais.
#[test]
fn le_stock_s_ecrit_en_0600_et_se_relit() {
    let dir = dossier("0600");
    assert!(
        Stock::lire(&dir).unwrap().apercus.is_empty(),
        "absent : vide"
    );
    let mut s = Stock::default();
    s.poser(Gardee {
        id: ID.into(),
        jeton: Secret::new(JETON),
        mode: Mode::Sandbox,
        album: "cle".into(),
    });
    s.ecrire(&dir).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(dir.join(FICHIER))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
    }
    let restes: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().to_string())
        .collect();
    assert_eq!(restes, [FICHIER], "aucun fichier temporaire");
    let relu = Stock::lire(&dir).unwrap();
    assert_eq!(relu.apercus, s.apercus);
    assert_eq!(relu.apercus[0].jeton, Secret::new(JETON));
    assert!(!format!("{relu:?}").contains(JETON), "Debug rend ***");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A19 : cloisonné par mode. Un jeton du sandbox est invisible du build réel,
/// qui n'a donc rien à relire ni à envoyer.
#[test]
fn le_stock_est_cloisonne_par_mode() {
    let dir = dossier("mode");
    let verrou = Mutex::new(());
    modifier(&verrou, &dir, |s| {
        s.poser(Gardee {
            id: ID.into(),
            jeton: Secret::new(JETON),
            mode: Mode::Sandbox,
            album: "cle".into(),
        });
        Ok(())
    })
    .unwrap();
    let s = Stock::lire(&dir).unwrap();
    assert!(s.trouver("cle", Mode::Sandbox).is_some());
    assert!(s.trouver("cle", Mode::Reel).is_none());
    // Sous l'API réelle : zéro appel, rien à gérer.
    let t = Faux::new(vec![]);
    let v = etat(&verrou, &dir, &api(&t, Mode::Reel), "cle").unwrap();
    assert_eq!(v, Vue::rien());
    assert_eq!(t.appels(), 0);
    // Et un jeton réel ne remplace pas celui du sandbox : deux entrées.
    modifier(&verrou, &dir, |s| {
        s.poser(Gardee {
            id: REV.into(),
            jeton: Secret::new("autre"),
            mode: Mode::Reel,
            album: "cle".into(),
        });
        Ok(())
    })
    .unwrap();
    assert_eq!(Stock::lire(&dir).unwrap().apercus.len(), 2);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A19 : ce que la fenêtre reçoit n'a ni identifiant ni jeton.
#[test]
fn la_fenetre_ne_voit_ni_l_identifiant_ni_le_jeton() {
    let v = Vue {
        gere: true,
        url: Some(PAGE.into()),
        expire_le: Some(DATE.into()),
        disparu: false,
        injoignable: false,
    };
    let texte = serde_json::to_string(&v).unwrap();
    // L'adresse publique porte l'identifiant : c'est le lien, que la fenêtre a
    // le droit de montrer. Le jeton, lui, n'y est jamais, et aucun champ
    // n'est nommé `id` ni `jeton`.
    assert!(!texte.contains(JETON));
    let o: Value = serde_json::from_str(&texte).unwrap();
    let champs: Vec<&String> = o.as_object().unwrap().keys().collect();
    assert_eq!(
        champs,
        ["disparu", "expire_le", "gere", "injoignable", "url"]
    );
}

#[test]
fn la_cle_d_un_album_est_une_empreinte_du_dossier_pas_son_chemin() {
    let a = dossier("cle-a");
    let b = dossier("cle-b");
    std::fs::create_dir_all(&a).unwrap();
    std::fs::create_dir_all(&b).unwrap();
    let ka = cle_d_album(&a);
    assert_eq!(ka.len(), 32);
    assert!(ka.bytes().all(|c| c.is_ascii_hexdigit()));
    assert_eq!(ka, cle_d_album(&a), "stable");
    assert_ne!(ka, cle_d_album(&b));
    assert!(!ka.contains("colophon"));
    std::fs::remove_dir_all(&a).unwrap();
    std::fs::remove_dir_all(&b).unwrap();
}

#[test]
fn l_identifiant_d_installation_est_un_uuid_v4_tire_une_fois() {
    let u = uuid_v4();
    assert_eq!(u.len(), 36);
    let p: Vec<&str> = u.split('-').collect();
    assert_eq!(
        p.iter().map(|x| x.len()).collect::<Vec<_>>(),
        [8, 4, 4, 4, 12]
    );
    assert!(p[2].starts_with('4'), "version 4 : {u}");
    assert!(
        "89ab".contains(p[3].chars().next().unwrap()),
        "variante : {u}"
    );
    assert!(u
        .bytes()
        .all(|c| c == b'-' || matches!(c, b'0'..=b'9' | b'a'..=b'f')));
    assert_ne!(u, uuid_v4());
    let dir = dossier("inst");
    let verrou = Mutex::new(());
    let un = installation(&verrou, &dir).unwrap();
    assert_eq!(
        un,
        installation(&verrou, &dir).unwrap(),
        "tiré une fois, gardé"
    );
    assert_eq!(
        Stock::lire(&dir).unwrap().installation.as_deref(),
        Some(un.as_str())
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

// ---- A20 : des appels sur geste seulement -----------------------------------------------------------

/// A20 : sans aperçu connu de cette installation, relire l'état ne fait aucun
/// appel ; avec un aperçu, un seul GET.
#[test]
fn relire_l_etat_sans_apercu_connu_ne_fait_aucun_appel() {
    let dir = dossier("zero");
    let verrou = Mutex::new(());
    let t = Faux::new(vec![]);
    assert_eq!(
        etat(&verrou, &dir, &api(&t, Mode::Sandbox), "cle").unwrap(),
        Vue::rien()
    );
    assert_eq!(t.appels(), 0);
    assert!(
        !dir.join(FICHIER).exists(),
        "et rien n'est écrit pour autant"
    );
}

/// A20 : ni le lancement ni l'ouverture d'un album n'atteignent l'aperçu. Les
/// seuls chemins qui y mènent sont les commandes `apercu_*`, que la fenêtre
/// appelle sur un geste.
#[test]
fn ni_le_lancement_ni_l_ouverture_d_un_album_n_appellent_l_apercu() {
    // Git rend les sources en CRLF sous Windows : on cherche des fins de ligne `\n`.
    let src = include_str!("../lib.rs").replace("\r\n", "\n");
    let src = src.as_str();
    let corps = |debut: &str| -> String {
        let i = src
            .find(debut)
            .unwrap_or_else(|| panic!("{debut} introuvable"));
        let suite = &src[i..];
        // jusqu'à la prochaine fonction de même niveau
        let fin = suite[debut.len()..]
            .find("\n}\n")
            .map_or(suite.len(), |f| f + debut.len());
        suite[..fin].to_string()
    };
    for (nom, debut) in [("open_album", "fn open_album("), ("run", "pub fn run() {")] {
        let c = corps(debut);
        assert!(!c.contains("apercu::"), "{nom} appelle l'aperçu");
        assert!(!c.contains("Apercus"), "{nom} appelle l'aperçu");
    }
    // Le seul endroit qui construit un client d'aperçu est une commande
    // `apercu_*` : jamais une autre.
    for (i, _) in src.match_indices("Apercus::new(") {
        let avant = &src[..i];
        let fonction = avant
            .rfind("\nasync fn ")
            .max(avant.rfind("\nfn "))
            .unwrap();
        let nom = &src[fonction..][..60];
        assert!(
            nom.contains("apercu_"),
            "client d'aperçu hors commande : {nom}"
        );
    }
}

/// A20 : la CSP du webview ne bouge pas. Les appels partent de Rust, jamais
/// de la fenêtre, donc `connect-src` reste `'self'` et l'IPC.
#[test]
fn la_csp_connect_src_ne_bouge_pas() {
    let conf =
        std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("tauri.conf.json"))
            .unwrap();
    let v: Value = serde_json::from_str(&conf).unwrap();
    let csp = v["app"]["security"]["csp"].as_str().expect("une CSP");
    let connect = csp
        .split(';')
        .map(str::trim)
        .find(|d| d.starts_with("connect-src"))
        .unwrap();
    assert_eq!(connect, "connect-src 'self' ipc: http://ipc.localhost");
    assert!(
        !csp.contains("booklibre"),
        "aucun hôte d'aperçu dans la CSP"
    );
    assert!(!csp.contains("workers.dev"));
}

// ---- A24 : hors de l'édition App Store -------------------------------------------------------------

/// A24 : chaque commande `apercu_*` est derrière `cfg(not(feature = "mas"))`,
/// dans sa définition comme dans `generate_handler!`, et la déclaration du
/// module aussi.
#[test]
fn toute_commande_apercu_est_hors_de_l_edition_app_store() {
    let src = include_str!("../lib.rs");
    let lignes: Vec<&str> = src.lines().collect();
    let cfg = r#"#[cfg(not(feature = "mas"))]"#;
    let mut commandes = 0;
    for (i, l) in lignes.iter().enumerate() {
        let t = l.trim();
        // Une définition : `fn apercu_x(` ou `async fn apercu_x(`.
        let def = t
            .strip_prefix("async fn ")
            .or_else(|| t.strip_prefix("fn "));
        if let Some(d) = def.filter(|d| d.starts_with("apercu_")) {
            commandes += 1;
            // Remonter à travers les attributs : `#[tauri::command]` et le cfg.
            let mut j = i;
            let mut vu = false;
            while j > 0 && lignes[j - 1].trim().starts_with("#[") {
                j -= 1;
                vu |= lignes[j].trim() == cfg;
            }
            assert!(vu, "{d} n'est pas sous cfg(not(feature = \"mas\"))");
        }
        // Une entrée du handler : `apercu_x,` précédée du cfg.
        if t.starts_with("apercu_") && t.ends_with(',') {
            assert_eq!(lignes[i - 1].trim(), cfg, "{t} dans generate_handler!");
        }
    }
    assert!(commandes >= 6, "les commandes sont là : {commandes}");
    // Le module lui-même.
    let decl = lignes
        .iter()
        .position(|l| l.trim() == "mod apercu;")
        .unwrap();
    assert_eq!(lignes[decl - 1].trim(), cfg);
}

// ---- le fil d'une publication --------------------------------------------------------------------------

/// Le cycle : partager (création, huit images, publication), relire,
/// mettre à jour au même lien, supprimer. Le jeton ne quitte jamais le
/// fichier.
#[test]
fn partager_mettre_a_jour_puis_supprimer() {
    let dir = dossier("cycle");
    let verrou = Mutex::new(());
    let t = Faux::new(vec![
        creation(),
        ok(),
        ok(),
        ok(),
        ok(), // couverture, social, 0, 1
        publie(),
        etat_publie(),
        (201, json!({"revision": REV2}).to_string()), // mise à jour
        ok(),
        ok(),
        ok(),
        ok(),
        publie(),
        (204, String::new()), // suppression
    ]);
    let a = api(&t, Mode::Sandbox);
    let cle = "cle-de-l-album";

    let mut en = preparer(&verrou, &dir, &a, cle, "Corse", 2).unwrap();
    assert_eq!((en.id.as_str(), en.revision.as_str()), (ID, REV));
    // L'aperçu est gardé avant la première image.
    let s = Stock::lire(&dir).unwrap();
    assert_eq!(s.apercus.len(), 1);
    assert_eq!(s.apercus[0].album, cle);
    assert!(s.installation.is_some());

    // Un ordre incomplet est refusé sans appel.
    let avant = t.appels();
    assert_eq!(
        publier(&verrou, &dir, &a, &en).unwrap_err(),
        "images_incompletes"
    );
    assert_eq!(t.appels(), avant);
    // Un nom hors manifeste aussi.
    assert_eq!(
        image(&verrou, &dir, &a, &mut en, "2", &jpeg()).unwrap_err(),
        "image_inconnue"
    );
    image(&verrou, &dir, &a, &mut en, "couverture", &jpeg()).unwrap();
    image(&verrou, &dir, &a, &mut en, "social", &social()).unwrap();
    image(&verrou, &dir, &a, &mut en, "0", &jpeg()).unwrap();
    image(&verrou, &dir, &a, &mut en, "1", &jpeg()).unwrap();
    let v = publier(&verrou, &dir, &a, &en).unwrap();
    assert_eq!(v.url.as_deref(), Some(PAGE));
    assert_eq!(v.expire_le.as_deref(), Some(DATE));
    assert!(v.gere);

    let relu = etat(&verrou, &dir, &a, cle).unwrap();
    assert_eq!(relu.url.as_deref(), Some(PAGE));

    // Mise à jour : une révision, pas une création, le même identifiant.
    let mut en2 = preparer(&verrou, &dir, &a, cle, "Corse", 2).unwrap();
    assert_eq!((en2.id.as_str(), en2.revision.as_str()), (ID, REV2));
    for n in ["couverture", "social", "0", "1"] {
        let o = if n == "social" { social() } else { jpeg() };
        image(&verrou, &dir, &a, &mut en2, n, &o).unwrap();
    }
    publier(&verrou, &dir, &a, &en2).unwrap();
    assert_eq!(
        Stock::lire(&dir).unwrap().apercus.len(),
        1,
        "un seul aperçu"
    );

    supprimer(&verrou, &dir, &a, cle).unwrap();
    assert!(
        Stock::lire(&dir).unwrap().apercus.is_empty(),
        "le jeton est oublié"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Un aperçu que le serveur ne connaît plus (404 unique : expiré, supprimé)
/// est oublié à la relecture, et un partage qui le retrouve introuvable en
/// crée un neuf.
#[test]
fn un_apercu_disparu_est_oublie_et_se_recree() {
    let dir = dossier("disparu");
    let verrou = Mutex::new(());
    let cle = "cle";
    let garde = || {
        modifier(&verrou, &dir, |s| {
            s.poser(Gardee {
                id: ID.into(),
                jeton: Secret::new(JETON),
                mode: Mode::Sandbox,
                album: cle.into(),
            });
            Ok(())
        })
        .unwrap();
    };
    garde();
    let t = Faux::new(vec![(404, r#"{"erreur":"introuvable"}"#.into())]);
    let v = etat(&verrou, &dir, &api(&t, Mode::Sandbox), cle).unwrap();
    assert!(v.disparu && !v.gere && v.url.is_none());
    assert!(Stock::lire(&dir).unwrap().apercus.is_empty());

    garde();
    let t = Faux::new(vec![
        (404, r#"{"erreur":"introuvable"}"#.into()),
        creation(),
    ]);
    let en = preparer(&verrou, &dir, &api(&t, Mode::Sandbox), cle, "T", 1).unwrap();
    assert_eq!(en.id, ID);
    assert_eq!(Stock::lire(&dir).unwrap().apercus.len(), 1);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Hors ligne, rien n'est oublié : le jeton reste, la fenêtre garde ce que
/// l'album dit. Même chose pour une suppression qui échoue.
#[test]
fn une_panne_n_oublie_pas_le_jeton() {
    let dir = dossier("panne");
    let verrou = Mutex::new(());
    modifier(&verrou, &dir, |s| {
        s.poser(Gardee {
            id: ID.into(),
            jeton: Secret::new(JETON),
            mode: Mode::Sandbox,
            album: "cle".into(),
        });
        Ok(())
    })
    .unwrap();
    let t = Faux::panne();
    let v = etat(&verrou, &dir, &api(&t, Mode::Sandbox), "cle").unwrap();
    assert!(v.gere && v.injoignable && !v.disparu);
    let t = Faux::panne();
    assert_eq!(
        supprimer(&verrou, &dir, &api(&t, Mode::Sandbox), "cle").unwrap_err(),
        "reseau"
    );
    let t = Faux::new(vec![(503, r#"{"erreur":"plafond_global"}"#.into())]);
    assert_eq!(
        supprimer(&verrou, &dir, &api(&t, Mode::Sandbox), "cle").unwrap_err(),
        "plafond_global"
    );
    assert_eq!(
        Stock::lire(&dir).unwrap().apercus.len(),
        1,
        "le jeton reste"
    );
    // Un 404 à la suppression : il n'y a plus rien à supprimer, le jeton part.
    let t = Faux::new(vec![(404, r#"{"erreur":"introuvable"}"#.into())]);
    supprimer(&verrou, &dir, &api(&t, Mode::Sandbox), "cle").unwrap();
    assert!(Stock::lire(&dir).unwrap().apercus.is_empty());
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Un refus du serveur à la création laisse `apercus.json` intact : aucun
/// jeton n'a été rendu.
#[test]
fn une_creation_refusee_ne_garde_rien() {
    let dir = dossier("refus");
    let verrou = Mutex::new(());
    let t = Faux::new(vec![(429, r#"{"erreur":"plafond_installation"}"#.into())]);
    let e = preparer(&verrou, &dir, &api(&t, Mode::Sandbox), "cle", "T", 3).unwrap_err();
    assert_eq!(e, "plafond_installation");
    assert!(Stock::lire(&dir).unwrap().apercus.is_empty());
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A24 : `mas.sh prouver` refuse un binaire qui porte l'API de l'aperçu, réelle
/// ou sandbox.
#[test]
fn mas_sh_refuse_un_binaire_qui_porte_l_adresse_de_l_apercu() {
    let mas = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../scripts/mas.sh"),
    )
    .unwrap()
    .replace("\r\n", "\n");
    let prouver = &mas[mas.find("prouver() {").unwrap()..];
    let prouver = &prouver[..prouver.find("\n}\n").unwrap()];
    assert!(prouver.contains(r#"grep -aqF "share-api.booklibre.app" "$binaire""#));
    assert!(prouver.contains(r#"grep -aqF "share-api-sandbox" "$binaire""#));
    // Et c'est bien l'hôte que le moteur compile.
    assert!(include_str!("../../../../booklibre-core/src/apercu/mod.rs")
        .contains("https://share-api-sandbox.booklibre.app"));
}
