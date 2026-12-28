//! Le pont vers l'app ouverte (D6, I-s2), de bout en bout : le binaire du
//! serveur, un vrai canal (`booklibre_core::pont`), et une fausse app qui tient
//! l'album comme l'éditeur le tient (un album, son passé, son futur, une
//! révision) et l'écrit comme lui (`ecrire_album`).
//!
//! Le protocole que cette fausse app parle est celui de `pontIA.ts`, et les
//! deux le lisent dans la même fixture (`booklibre-app/src/pont.fixture.json`).

use booklibre_core::model::Album;
use booklibre_core::{ouvert, pont};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

// ---------------------------------------------------------------------------
// Le client MCP
// ---------------------------------------------------------------------------

struct Client {
    enfant: Child,
    entree: ChildStdin,
    sortie: BufReader<ChildStdout>,
    id: u64,
}

impl Client {
    /// Le serveur du crate, ou celui de l'app (`BOOKLIBRE_MCP_APP=<booklibre-app>`,
    /// lancé avec `--mcp`) : le gate rejoue ce banc sur l'app, un second
    /// processus du même exécutable que la fenêtre.
    fn lancer(racine: &Path, env: &[(&str, &str)]) -> Client {
        let mut cmd = match std::env::var_os("BOOKLIBRE_MCP_APP") {
            Some(app) => {
                let mut c = Command::new(app);
                c.arg("--mcp");
                c
            }
            None => Command::new(env!("CARGO_BIN_EXE_booklibre-mcp")),
        };
        cmd.arg("--racine").arg(racine);
        for (k, v) in env {
            cmd.env(k, v);
        }
        let mut enfant = cmd
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("le binaire se lance");
        let entree = enfant.stdin.take().unwrap();
        let sortie = BufReader::new(enfant.stdout.take().unwrap());
        let mut c = Client {
            enfant,
            entree,
            sortie,
            id: 0,
        };
        c.requete(
            "initialize",
            json!({"protocolVersion": "2025-06-18", "capabilities": {},
                   "clientInfo": {"name": "test", "version": "0"}}),
        );
        c.envoyer(json!({"jsonrpc": "2.0", "method": "notifications/initialized"}));
        c
    }

    fn envoyer(&mut self, v: Value) {
        writeln!(self.entree, "{v}").unwrap();
        self.entree.flush().unwrap();
    }

    fn requete(&mut self, methode: &str, params: Value) -> Value {
        self.id += 1;
        let id = self.id;
        self.envoyer(json!({"jsonrpc": "2.0", "id": id, "method": methode, "params": params}));
        loop {
            let mut ligne = String::new();
            assert!(
                self.sortie.read_line(&mut ligne).unwrap() > 0,
                "serveur fermé"
            );
            let v: Value = serde_json::from_str(&ligne).unwrap();
            if v["id"] == json!(id) {
                return v;
            }
        }
    }

    /// `Ok(json)` ou `Err(json de l'erreur)`.
    fn outil(&mut self, nom: &str, args: Value) -> Result<Value, Value> {
        let r = self.requete("tools/call", json!({"name": nom, "arguments": args}));
        let texte = r["result"]["content"]
            .as_array()
            .and_then(|c| c.iter().find_map(|b| b["text"].as_str()))
            .unwrap_or("")
            .to_string();
        let v: Value = serde_json::from_str(&texte).unwrap_or(json!({"text": texte}));
        if r.get("error").is_some() || r["result"]["isError"] == json!(true) {
            Err(v)
        } else {
            Ok(v)
        }
    }

    fn json(&mut self, nom: &str, args: Value) -> Value {
        self.outil(nom, args.clone())
            .unwrap_or_else(|e| panic!("{nom} {args} : {e}"))
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        let _ = self.enfant.kill();
        let _ = self.enfant.wait();
    }
}

fn code(e: &Value) -> String {
    e["error"]["code"].as_str().unwrap_or("").to_string()
}

// ---------------------------------------------------------------------------
// Les fixtures
// ---------------------------------------------------------------------------

fn temp(nom: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("booklibre-pont-t-{nom}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d.canonicalize().unwrap()
}

fn modele() -> &'static Path {
    static MODELE: OnceLock<PathBuf> = OnceLock::new();
    MODELE.get_or_init(|| {
        let base = temp("modele");
        let fiches =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../booklibre-core/fiches/corse-2013.json");
        let mut v: Value = serde_json::from_str(&std::fs::read_to_string(fiches).unwrap()).unwrap();
        v["photos"].as_array_mut().unwrap().truncate(80);
        let fiche = base.join("fiche.json");
        std::fs::write(&fiche, v.to_string()).unwrap();
        let out = base.join("album");
        std::fs::create_dir_all(&out).unwrap();
        let releve = booklibre_core::Releve::lire(&fiche).unwrap();
        booklibre_core::build::composer(
            releve,
            &out,
            booklibre_core::BuildOptions {
                title: Some("Corse".into()),
                spreads: 12,
                ..Default::default()
            },
        )
        .expect("composé depuis les fiches");
        out
    })
}

fn copier(de: &Path, vers: &Path) {
    std::fs::create_dir_all(vers).unwrap();
    for e in std::fs::read_dir(de).unwrap() {
        let e = e.unwrap();
        let cible = vers.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            copier(&e.path(), &cible);
        } else {
            std::fs::copy(e.path(), cible).unwrap();
        }
    }
}

fn racine_avec_album(nom: &str) -> (PathBuf, PathBuf) {
    let racine = temp(nom);
    let album = racine.join("corse");
    copier(modele(), &album);
    (racine, album)
}

fn octets(dir: &Path) -> String {
    std::fs::read_to_string(dir.join("album.json")).unwrap()
}

fn lire_album(dir: &Path) -> Album {
    serde_json::from_str(&octets(dir)).unwrap()
}

// ---------------------------------------------------------------------------
// La fausse app
// ---------------------------------------------------------------------------

type Etiquette = Option<(String, String)>;

/// L'historique de l'éditeur (`App.tsx`) : l'album à l'écran, son passé et son
/// futur, chaque état avec l'étiquette du pas qui l'a fait (`None` : la main).
struct Histoire {
    album: (Value, Etiquette),
    passe: Vec<(Value, Etiquette)>,
    futur: Vec<(Value, Etiquette)>,
    revision: u64,
}

struct FausseApp {
    dir: PathBuf,
    ecoute: Arc<pont::Ecoute>,
    arret: Arc<AtomicBool>,
    histoire: Arc<Mutex<Histoire>>,
    /// Une retouche de la main, jouée juste avant la prochaine pose de l'IA.
    main: Arc<Mutex<Option<Box<dyn FnOnce(&mut Value) + Send>>>>,
    lectures: Arc<AtomicUsize>,
}

/// Ce que fait `ecrire_album` : la face réparée, l'album écrit.
fn ecrire(dir: &Path, v: &Value) {
    let a: Album = serde_json::from_value(v.clone()).unwrap();
    let _ = booklibre_core::font::reparer_la_face(dir, a.police.as_ref());
    booklibre_core::build::write_album_json(dir, &a).unwrap();
}

fn etape(e: &Etiquette) -> Value {
    match e {
        Some((outil, resume)) => json!({"ia": true, "outil": outil, "resume": resume}),
        None => json!({"ia": false, "outil": null, "resume": null}),
    }
}

impl Histoire {
    fn pas(&mut self, annuler: bool) -> Value {
        let (pile_vide, code_main) = if annuler {
            (self.passe.is_empty(), "last_change_by_hand")
        } else {
            (self.futur.is_empty(), "next_redo_by_hand")
        };
        if pile_vide {
            let code = if annuler {
                "nothing_to_undo"
            } else {
                "nothing_to_redo"
            };
            return json!({"ok": false, "code": code});
        }
        let vise = if annuler {
            self.album.1.clone()
        } else {
            self.futur[0].1.clone()
        };
        if vise.is_none() {
            return json!({"ok": false, "code": code_main});
        }
        if annuler {
            let avant = self.passe.pop().unwrap();
            let courant = std::mem::replace(&mut self.album, avant);
            self.futur.insert(0, courant);
        } else {
            let apres = self.futur.remove(0);
            let courant = std::mem::replace(&mut self.album, apres);
            self.passe.push(courant);
        }
        self.revision += 1;
        json!({"ok": true, "etape": etape(&vise), "peut_annuler": self.passe.len(),
               "peut_refaire": self.futur.len()})
    }
}

impl FausseApp {
    fn ouvrir(dir: &Path, lente: Option<std::time::Duration>) -> FausseApp {
        let v: Value = serde_json::from_str(&octets(dir)).unwrap();
        let histoire = Arc::new(Mutex::new(Histoire {
            album: (v, None),
            passe: vec![],
            futur: vec![],
            revision: 1,
        }));
        let main: Arc<Mutex<Option<Box<dyn FnOnce(&mut Value) + Send>>>> =
            Arc::new(Mutex::new(None));
        let lectures = Arc::new(AtomicUsize::new(0));
        let ecoute = Arc::new(pont::Ecoute::ouvrir().unwrap());
        let jeton = pont::jeton().unwrap();
        let arret = Arc::new(AtomicBool::new(false));
        let (h, m, l, d) = (
            histoire.clone(),
            main.clone(),
            lectures.clone(),
            dir.to_path_buf(),
        );
        let traiter: pont::Traiter = Arc::new(move |demande: Value| {
            if let Some(t) = lente {
                std::thread::sleep(t);
            }
            // Comme la coquille : la demande vise l'album de cette ouverture.
            let vise = demande["dossier"]
                .as_str()
                .and_then(|x| Path::new(x).canonicalize().ok());
            if vise.as_deref() != Some(d.canonicalize().unwrap().as_path()) {
                return json!({"ok": false, "code": "wrong_album"});
            }
            if demande["schema"].as_u64() != Some(booklibre_core::model::SCHEMA as u64) {
                return json!({"ok": false, "code": "schema_too_new"});
            }
            let mut h = h.lock().unwrap();
            match demande["type"].as_str() {
                Some("lire") => {
                    l.fetch_add(1, Ordering::SeqCst);
                    json!({"ok": true, "revision": h.revision, "album": h.album.0})
                }
                Some("poser") => {
                    if let Some(f) = m.lock().unwrap().take() {
                        let mut neuf = h.album.0.clone();
                        f(&mut neuf);
                        let courant = std::mem::replace(&mut h.album, (neuf, None));
                        h.passe.push(courant);
                        h.futur.clear();
                        h.revision += 1;
                    }
                    if demande["revision"].as_u64() != Some(h.revision) {
                        return json!({"ok": true, "etat": "conflit"});
                    }
                    let etiquette = Some((
                        demande["outil"].as_str().unwrap().to_string(),
                        demande["resume"].as_str().unwrap().to_string(),
                    ));
                    assert!(demande["libelle"]["fr"].is_string());
                    let courant =
                        std::mem::replace(&mut h.album, (demande["album"].clone(), etiquette));
                    h.passe.push(courant);
                    h.futur.clear();
                    h.revision += 1;
                    ecrire(&d, &h.album.0);
                    json!({"ok": true, "etat": "applique", "revision": h.revision})
                }
                Some(t @ ("annuler" | "refaire")) => {
                    let r = h.pas(t == "annuler");
                    if r["ok"] == json!(true) {
                        ecrire(&d, &h.album.0);
                    }
                    r
                }
                Some("historique") => {
                    let mut etapes = Vec::new();
                    let appliques: Vec<&(Value, Etiquette)> = h
                        .passe
                        .iter()
                        .skip(1)
                        .chain(std::iter::once(&h.album))
                        .collect();
                    if !h.passe.is_empty() {
                        for (_, e) in appliques {
                            let mut v = etape(e);
                            v["etat"] = json!("applique");
                            etapes.push(v);
                        }
                    }
                    for (_, e) in &h.futur {
                        let mut v = etape(e);
                        v["etat"] = json!("annule");
                        etapes.push(v);
                    }
                    json!({"ok": true, "etapes": etapes, "garde": 50})
                }
                Some("enregistrer") => {
                    ecrire(&d, &h.album.0);
                    json!({"ok": true})
                }
                _ => json!({"ok": false, "code": "unknown_request"}),
            }
        });
        let (e2, a2, j2) = (ecoute.clone(), arret.clone(), jeton.clone());
        std::thread::spawn(move || pont::servir(e2, j2, a2, traiter));
        ouvert::poser_avec(
            dir,
            Some(&pont::Acces {
                adresse: ecoute.adresse(),
                jeton,
            }),
        )
        .unwrap();
        FausseApp {
            dir: dir.to_path_buf(),
            ecoute,
            arret,
            histoire,
            main,
            lectures,
        }
    }

    /// Une retouche de la main, tout de suite (pas d'IA en vol).
    fn retoucher_a_la_main(&self, f: impl FnOnce(&mut Value)) {
        let mut h = self.histoire.lock().unwrap();
        let mut neuf = h.album.0.clone();
        f(&mut neuf);
        let courant = std::mem::replace(&mut h.album, (neuf, None));
        h.passe.push(courant);
        h.futur.clear();
        h.revision += 1;
    }

    fn album(&self) -> Value {
        self.histoire.lock().unwrap().album.0.clone()
    }
}

impl Drop for FausseApp {
    fn drop(&mut self) {
        ouvert::retirer(&self.dir);
        self.arret.store(true, Ordering::SeqCst);
        self.ecoute.reveiller();
    }
}

// ---------------------------------------------------------------------------
// Les tests
// ---------------------------------------------------------------------------

/// Le premier `src` trouvé dans une valeur.
fn premier_src(v: &Value, sauf: &[String]) -> Option<String> {
    match v {
        Value::Object(o) => {
            if let Some(s) = o.get("src").and_then(Value::as_str) {
                if !sauf.iter().any(|x| x == s) {
                    return Some(s.to_string());
                }
            }
            o.values().find_map(|x| premier_src(x, sauf))
        }
        Value::Array(a) => a.iter().find_map(|x| premier_src(x, sauf)),
        _ => None,
    }
}

fn premier_id(v: &Value, cle: &str) -> String {
    v[cle].as_array().unwrap()[0][if cle == "stickers" {
        "sticker"
    } else {
        "ornament"
    }]
    .as_str()
    .unwrap()
    .to_string()
}

/// Chaque outil d'écriture, joué sur deux copies du même album : l'une fermée
/// (le serveur écrit le fichier), l'autre ouverte dans l'app (le geste passe par
/// le pont, l'app l'écrit). Après chaque appel, les deux `album.json` sont les
/// mêmes octets, et un refus est le même refus.
#[test]
fn chaque_outil_d_ecriture_donne_le_meme_album_app_ouverte_ou_fermee() {
    let (ra, a) = racine_avec_album("parite-fermee");
    let (rb, b) = racine_avec_album("parite-ouverte");
    let app = FausseApp::ouvrir(&b, None);
    let mut ca = Client::lancer(&ra, &[]);
    let mut cb = Client::lancer(&rb, &[]);

    let album0 = lire_album(&a);
    let avec_photos: Vec<usize> = album0
        .spreads
        .iter()
        .enumerate()
        .filter(|(_, s)| s.slots.len() >= 2)
        .map(|(i, _)| i + 1)
        .collect();
    let (duo, autre) = (avec_photos[0], avec_photos[1]);
    let reserve = ca.json("list_reserve", json!({"album": "corse"}));
    let r1 = premier_src(&reserve, &[]).expect("une photo en réserve");
    let r2 = premier_src(&reserve, std::slice::from_ref(&r1)).expect("une deuxième");
    let decor = ca.json("list_decor", json!({"album": "corse"}));
    let (ornement, sticker) = (
        premier_id(&decor, "ornaments"),
        premier_id(&decor, "stickers"),
    );

    let appels: Vec<(&str, Value)> = vec![
        ("rename_album", json!({"title": "Corse, l'été"})),
        (
            "set_photo_caption",
            json!({"spread": duo, "slot": 1, "text": "Le port"}),
        ),
        (
            "set_chapter_title",
            json!({"spread": duo, "text": "Bastia"}),
        ),
        (
            "set_background",
            json!({"target": "page", "spread": duo, "side": "left", "color": "#1A2B3C"}),
        ),
        (
            "swap_photos",
            json!({"spread": duo, "slot_a": 1, "slot_b": 2}),
        ),
        (
            "set_crop",
            json!({"spread": duo, "slot": 1, "focal_x": 0.2, "zoom": 2}),
        ),
        (
            "set_photo_look",
            json!({"spread": duo, "slot": 1, "angle": -4, "border_mm": 3, "shape": "arche"}),
        ),
        (
            "set_adjustments",
            json!({"spread": duo, "slot": 1, "exposure": 0.5, "black_and_white": true}),
        ),
        ("place_photo", json!({"spread": duo, "slot": 1, "src": r1})),
        ("remove_photo", json!({"spread": autre, "slot": 2})),
        ("add_photo", json!({"spread": autre, "src": r2})),
        (
            "move_photo",
            json!({"from_spread": autre, "slot": 1, "to_spread": duo}),
        ),
        (
            "change_layout",
            json!({"spread": duo, "layout": "nulle_part"}),
        ),
        ("insert_spread", json!({"after": 2, "kind": "text"})),
        (
            "set_page_text",
            json!({"spread": 3, "text": "Pour Marie.\nÉté 2013"}),
        ),
        (
            "rescue_photo",
            json!({"src": "inconnue.jpg", "near_spread": 2}),
        ),
        ("date_captions", json!({"enabled": true})),
        (
            "move_spread",
            json!({"from_spread": duo + 1, "to_position": duo + 2}),
        ),
        ("duplicate_spread", json!({"spread": duo + 1})),
        ("lock_spread", json!({"spread": duo + 1, "locked": true})),
        ("restore_spread", json!({"spread": duo + 1})),
        ("remove_spread", json!({"spread": duo + 2})),
        (
            "set_cover",
            json!({"title": "Corse", "subtitle": "2013", "back_text": "Un été."}),
        ),
        ("set_half_title", json!({"enabled": true})),
        ("set_colophon", json!({"enabled": false})),
        ("fill_empty_slots", json!({})),
        (
            "add_text_block",
            json!({"spread": duo, "text": "Bonjour", "size_pt": 18}),
        ),
        ("add_ornament", json!({"spread": duo, "ornament": ornement})),
        ("add_sticker", json!({"spread": duo, "sticker": sticker})),
        (
            "update_object",
            json!({"spread": duo, "object": 1, "text": "Bonsoir", "angle": 5}),
        ),
        (
            "nudge_object",
            json!({"spread": duo, "object": 1, "dx": 3, "dy": -2}),
        ),
        ("duplicate_object", json!({"spread": duo, "object": 2})),
        (
            "copy_object_to_spread",
            json!({"from_spread": duo, "object": 3, "to_spread": duo + 1}),
        ),
        ("remove_object", json!({"spread": duo, "object": 4})),
        ("set_theme", json!({"theme": "mariage"})),
        (
            "apply_edits",
            json!({"operations": [
                {"op": "rename_album", "title": "Corse 2013"},
                {"op": "set_chapter_title", "spread": duo, "text": "Ajaccio"}
            ]}),
        ),
        ("set_theme", json!({"theme": "none"})),
    ];
    let mut reussis = std::collections::BTreeSet::new();
    for (outil, args) in appels {
        let mut args = args;
        args["album"] = json!("corse");
        let (ra_, rb_) = (ca.outil(outil, args.clone()), cb.outil(outil, args.clone()));
        match (&ra_, &rb_) {
            (Ok(x), Ok(y)) => {
                assert_eq!(x["changed"], y["changed"], "{outil} : {x} / {y}");
                if y["changed"] == json!(true) {
                    assert_eq!(y["applied_in_app"], json!(true), "{outil} : {y}");
                }
                reussis.insert(outil);
            }
            (Err(x), Err(y)) => assert_eq!(code(x), code(y), "{outil} : {x} / {y}"),
            _ => panic!("{outil} : fermé {ra_:?}, ouvert {rb_:?}"),
        }
        assert_eq!(octets(&a), octets(&b), "après {outil} {args}");
    }
    // Le banc ne dit rien s'il ne joue presque rien.
    assert!(
        reussis.len() >= 30,
        "seulement {} outils réussis : {reussis:?}",
        reussis.len()
    );
    // Ouvert, le serveur n'a rien écrit de lui-même : l'historique est celui de
    // l'app.
    assert!(!b.join(".booklibre-mcp/index.json").exists());
    // Et l'app garde chaque geste dans son historique.
    assert!(app.histoire.lock().unwrap().passe.len() >= 25);
}

/// La personne retouche l'album pendant que l'IA travaille : la pose de l'IA
/// est refusée (`conflit`), le serveur relit et recommence, et les deux gestes
/// restent.
#[test]
fn un_geste_humain_et_un_geste_ia_meles_ne_se_perdent_pas() {
    let (r, b) = racine_avec_album("meles");
    let app = FausseApp::ouvrir(&b, None);
    *app.main.lock().unwrap() = Some(Box::new(|a: &mut Value| {
        a["title"] = json!("Écrit à la main");
    }));
    let mut c = Client::lancer(&r, &[]);
    let p = lire_album(&b)
        .spreads
        .iter()
        .position(|s| !s.slots.is_empty())
        .unwrap()
        + 1;
    let v = c.json(
        "set_chapter_title",
        json!({"album": "corse", "spread": p, "text": "Par l'IA"}),
    );
    assert_eq!(v["applied_in_app"], json!(true), "{v}");
    let a = app.album();
    assert_eq!(a["title"], json!("Écrit à la main"));
    assert_eq!(a["spreads"][p - 1]["caption"], json!("Par l'IA"));
    assert_eq!(
        app.lectures.load(Ordering::SeqCst),
        2,
        "relu après le conflit"
    );
    // Le disque porte les deux.
    let d = lire_album(&b);
    assert_eq!(d.title, "Écrit à la main");
    assert_eq!(d.spreads[p - 1].caption.as_deref(), Some("Par l'IA"));
    // Et l'historique de l'app les deux pas, dans l'ordre.
    let h = c.json("history", json!({"album": "corse"}));
    let par: Vec<&str> = h["steps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["by"].as_str().unwrap())
        .collect();
    assert_eq!(par, vec!["hand", "ai"], "{h}");
    assert_eq!(h["next_undo"]["tool"], json!("set_chapter_title"));
}

/// `undo` d'un album ouvert défait le geste de l'IA dans l'historique de l'app
/// (ce que ⌘Z ferait), et refuse de défaire celui de la main.
#[test]
fn undo_defait_le_geste_de_l_ia_dans_l_app_et_jamais_celui_de_la_main() {
    let (r, b) = racine_avec_album("undo");
    let app = FausseApp::ouvrir(&b, None);
    let mut c = Client::lancer(&r, &[]);
    let avant = octets(&b);
    c.json(
        "rename_album",
        json!({"album": "corse", "title": "Par l'IA"}),
    );
    assert_eq!(lire_album(&b).title, "Par l'IA");
    let u = c.json("undo", json!({"album": "corse"}));
    assert_eq!(u["in_app"], json!(true), "{u}");
    assert_eq!(u["undone"]["tool"], json!("rename_album"));
    assert_eq!(
        octets(&b),
        avant,
        "l'app a remis l'album d'avant et l'a écrit"
    );
    let re = c.json("redo", json!({"album": "corse"}));
    assert_eq!(re["redone"]["tool"], json!("rename_album"));
    assert_eq!(lire_album(&b).title, "Par l'IA");

    app.retoucher_a_la_main(|a| a["title"] = json!("La main"));
    let e = c.outil("undo", json!({"album": "corse"})).unwrap_err();
    assert_eq!(code(&e), "last_change_by_hand", "{e}");
    assert_eq!(app.album()["title"], json!("La main"));
    // Rien d'écrit par le serveur lui-même.
    assert!(!b.join(".booklibre-mcp/index.json").exists());
}

/// Les lectures voient ce que l'app montre, même pas encore écrit.
#[test]
fn les_lectures_passent_par_l_app() {
    let (r, b) = racine_avec_album("lecture");
    let app = FausseApp::ouvrir(&b, None);
    app.retoucher_a_la_main(|a| a["title"] = json!("Pas encore sur le disque"));
    let mut c = Client::lancer(&r, &[]);
    let v = c.json("read_album", json!({"album": "corse"}));
    assert_eq!(v["title"], json!("Pas encore sur le disque"), "{v}");
    assert_ne!(lire_album(&b).title, "Pas encore sur le disque");
    // À blanc, le geste s'essaie sur l'album de l'app, et rien ne bouge.
    let essai = c.json(
        "rename_album",
        json!({"album": "corse", "title": "Essai", "dry_run": true}),
    );
    assert_eq!(essai["changed"], json!(true), "{essai}");
    assert_eq!(app.album()["title"], json!("Pas encore sur le disque"));
}

/// Une app qui ne répond pas : un refus clair, à temps, et rien d'écrit.
#[test]
fn une_app_qui_ne_repond_pas_est_un_refus_clair_et_rien_ne_s_ecrit() {
    let (r, b) = racine_avec_album("muette");
    let _app = FausseApp::ouvrir(&b, Some(std::time::Duration::from_secs(3)));
    let mut c = Client::lancer(&r, &[("BOOKLIBRE_MCP_DELAI_APP_MS", "300")]);
    let avant = octets(&b);
    let debut = std::time::Instant::now();
    let e = c
        .outil("rename_album", json!({"album": "corse", "title": "x"}))
        .unwrap_err();
    assert_eq!(code(&e), "app_not_responding", "{e}");
    assert!(debut.elapsed() < std::time::Duration::from_secs(3));
    assert_eq!(octets(&b), avant);
    // La lecture, elle, retombe sur le disque.
    let v = c.json("read_album", json!({"album": "corse"}));
    assert_eq!(v["title"], json!("Corse"));
}

/// La recomposition ne passe pas par la fenêtre ouverte : elle se refuse, en
/// le disant.
#[test]
fn recompose_album_se_refuse_quand_l_app_tient_l_album() {
    let (r, b) = racine_avec_album("recompose");
    let _app = FausseApp::ouvrir(&b, None);
    let mut c = Client::lancer(&r, &[]);
    let e = c
        .outil("recompose_album", json!({"album": "corse"}))
        .unwrap_err();
    assert_eq!(code(&e), "album_open_in_app", "{e}");
    assert!(
        e["error"]["message"]
            .as_str()
            .unwrap()
            .contains("Recompose"),
        "{e}"
    );
}

/// Le protocole des deux côtés : les demandes et les réponses de la fixture
/// partagée avec `pontIA.test.ts` ont la forme que la fausse app parle.
#[test]
fn la_fixture_du_protocole_est_celle_de_la_fausse_app() {
    let f = Path::new(env!("CARGO_MANIFEST_DIR")).join("../booklibre-app/src/pont.fixture.json");
    let v: Value = serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap();
    let demandes: Vec<&Value> = v["demandes"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|d| d.get("demande").is_some())
        .collect();
    let types: Vec<&str> = demandes
        .iter()
        .map(|d| d["demande"]["type"].as_str().unwrap())
        .collect();
    for t in [
        "lire",
        "poser",
        "annuler",
        "refaire",
        "historique",
        "enregistrer",
    ] {
        assert!(types.contains(&t), "la fixture ne montre pas {t}");
    }
    for d in &demandes {
        let r = &d["reponse"];
        assert!(r["ok"].is_boolean(), "{d}");
        match d["demande"]["type"].as_str().unwrap() {
            "lire" => assert!(r["revision"].is_u64() && r["album"].is_object(), "{d}"),
            "poser" => {
                let dem = &d["demande"];
                assert!(dem["revision"].is_u64() && dem["outil"].is_string(), "{d}");
                assert!(dem["libelle"]["fr"].is_string() && dem["libelle"]["en"].is_string());
                assert!(["applique", "conflit"].contains(&r["etat"].as_str().unwrap()));
            }
            "annuler" | "refaire" if r["ok"] == json!(true) => {
                assert!(
                    r["etape"]["ia"].is_boolean() && r["peut_annuler"].is_u64(),
                    "{d}"
                )
            }
            "historique" => {
                for e in r["etapes"].as_array().unwrap() {
                    assert!(["applique", "annule"].contains(&e["etat"].as_str().unwrap()));
                }
            }
            _ => {}
        }
    }
}

/// Un dossier copié pendant que l'album était ouvert porte le marqueur de
/// l'original : la copie ne s'édite pas par la fenêtre de l'original.
#[test]
fn un_marqueur_recopie_n_edite_pas_l_album_ouvert() {
    let (r, b) = racine_avec_album("recopie");
    let copie = r.join("copie");
    copier(modele(), &copie);
    let app = FausseApp::ouvrir(&b, None);
    std::fs::copy(b.join(ouvert::MARQUEUR), copie.join(ouvert::MARQUEUR)).unwrap();
    let mut c = Client::lancer(&r, &[]);
    let e = c
        .outil("rename_album", json!({"album": "copie", "title": "x"}))
        .unwrap_err();
    assert_eq!(code(&e), "wrong_album", "{e}");
    assert_eq!(app.album()["title"], json!("Corse"));
    assert_eq!(lire_album(&copie).title, "Corse");
}
