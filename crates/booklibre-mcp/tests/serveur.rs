//! Le serveur MCP de bout en bout : le binaire lancé, une conversation JSON-RPC
//! en stdio, chaque outil appelé, refus compris.
//!
//! L'album de fixture est composé depuis les fiches, comme le linter du gate :
//! aucune photo ne voyage. Un second album, composé depuis de petites photos
//! fabriquées ici, porte les outils qui demandent des pixels (composer,
//! recomposer, exporter).

use base64::Engine;
use booklibre_core::model::Album;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::OnceLock;

const OUTILS: [&str; 16] = [
    "list_albums",
    "read_album",
    "read_spread",
    "view_spread",
    "preflight",
    "list_reserve",
    "compatible_layouts",
    "compose_album",
    "recompose_album",
    "fill_empty_slots",
    "set_title",
    "set_caption",
    "set_theme",
    "set_page_background",
    "export_pdf",
    "undo",
];

// ---------------------------------------------------------------------------
// Le client
// ---------------------------------------------------------------------------

struct Client {
    enfant: Child,
    entree: ChildStdin,
    sortie: BufReader<ChildStdout>,
    id: u64,
}

impl Client {
    fn lancer(racines: &[&Path]) -> Client {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_booklibre-mcp"));
        for r in racines {
            cmd.arg("--racine").arg(r);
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
        let init = c.requete(
            "initialize",
            json!({
                "protocolVersion": "2025-06-18",
                "capabilities": {},
                "clientInfo": {"name": "test", "version": "0"}
            }),
        );
        assert!(init["result"]["serverInfo"]["name"].is_string(), "{init}");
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
            let n = self.sortie.read_line(&mut ligne).unwrap();
            assert!(n > 0, "le serveur a fermé sa sortie");
            let v: Value = serde_json::from_str(&ligne).expect("une ligne JSON");
            if v["id"] == json!(id) {
                return v;
            }
        }
    }

    /// Un appel d'outil : `Ok(contenu)` ou `Err(texte de l'erreur)`.
    fn outil(&mut self, nom: &str, args: Value) -> Result<Vec<Value>, String> {
        let r = self.requete("tools/call", json!({"name": nom, "arguments": args}));
        if let Some(e) = r.get("error") {
            return Err(e["message"].as_str().unwrap_or("").to_string());
        }
        let res = &r["result"];
        let contenu = res["content"].as_array().cloned().unwrap_or_default();
        if res["isError"] == json!(true) {
            return Err(contenu
                .iter()
                .filter_map(|c| c["text"].as_str())
                .collect::<Vec<_>>()
                .join("\n"));
        }
        Ok(contenu)
    }

    /// Le premier bloc de texte d'un appel réussi, lu en JSON.
    fn json(&mut self, nom: &str, args: Value) -> Value {
        let c = self
            .outil(nom, args.clone())
            .unwrap_or_else(|e| panic!("{nom} {args} : {e}"));
        let texte = c
            .iter()
            .find_map(|b| b["text"].as_str())
            .expect("un bloc de texte");
        serde_json::from_str(texte).unwrap_or_else(|_| panic!("{nom} : pas du JSON : {texte}"))
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        let _ = self.enfant.kill();
        let _ = self.enfant.wait();
    }
}

// ---------------------------------------------------------------------------
// Les fixtures
// ---------------------------------------------------------------------------

fn temp(nom: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("booklibre-mcp-{nom}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d.canonicalize().unwrap()
}

/// L'album composé une fois depuis les fiches de corse (tronquées), recopié
/// dans un dossier neuf par test : chaque test a sa racine.
fn modele() -> &'static Path {
    static MODELE: OnceLock<PathBuf> = OnceLock::new();
    MODELE.get_or_init(|| {
        let base = temp("modele");
        let fiches =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../booklibre-core/fiches/corse-2013.json");
        let mut v: Value = serde_json::from_str(&std::fs::read_to_string(fiches).unwrap()).unwrap();
        let photos = v["photos"].as_array_mut().unwrap();
        photos.truncate(80);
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

/// Une racine qui porte une copie de l'album de fixture, nommée `corse`.
fn racine_avec_album(nom: &str) -> (PathBuf, PathBuf) {
    let racine = temp(nom);
    let album = racine.join("corse");
    copier(modele(), &album);
    (racine, album)
}

fn lire_album(dir: &Path) -> Album {
    serde_json::from_str(&std::fs::read_to_string(dir.join("album.json")).unwrap()).unwrap()
}

fn chemin(p: &Path) -> String {
    p.to_string_lossy().to_string()
}

/// Une planche qui porte au moins une photo, en numéro à partir de 1.
fn planche_a_photos(a: &Album) -> usize {
    a.spreads.iter().position(|s| !s.slots.is_empty()).unwrap() + 1
}

// ---------------------------------------------------------------------------
// Les tests
// ---------------------------------------------------------------------------

#[test]
fn la_liste_des_outils_est_celle_du_plan() {
    let racine = temp("liste");
    let mut c = Client::lancer(&[&racine]);
    let r = c.requete("tools/list", json!({}));
    let mut noms: Vec<String> = r["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap().to_string())
        .collect();
    noms.sort();
    let mut attendus: Vec<String> = OUTILS.iter().map(|s| s.to_string()).collect();
    attendus.sort();
    assert_eq!(noms, attendus);
    for t in r["result"]["tools"].as_array().unwrap() {
        let d = t["description"].as_str().unwrap();
        assert!(!d.is_empty(), "{t}");
    }
}

#[test]
fn les_outils_de_lecture() {
    let (racine, album) = racine_avec_album("lecture");
    let mut c = Client::lancer(&[&racine]);

    let liste = c.json("list_albums", json!({}));
    let albums = liste["albums"].as_array().unwrap();
    assert_eq!(albums.len(), 1, "{liste}");
    assert_eq!(albums[0]["title"], "Corse");
    assert_eq!(albums[0]["format"], "carre-21");
    assert!(albums[0]["spreads"].as_u64().unwrap() > 0);
    assert!(albums[0]["modified"].is_string());

    let a = lire_album(&album);
    let lu = c.json("read_album", json!({"album": chemin(&album)}));
    assert_eq!(lu["title"], "Corse");
    assert_eq!(lu["format"], "carre-21");
    assert_eq!(lu["spreads"].as_u64().unwrap() as usize, a.spreads.len());
    assert_eq!(lu["schema_version"], booklibre_core::model::SCHEMA);
    assert!(lu["photos"].as_u64().unwrap() > 0);
    assert!(lu["chapters"].is_array());
    // Un nom relatif se lit dans la racine.
    let relatif = c.json("read_album", json!({"album": "corse"}));
    assert_eq!(relatif["title"], "Corse");

    let p = planche_a_photos(&a);
    let planche = c.json("read_spread", json!({"album": chemin(&album), "spread": p}));
    assert_eq!(planche["spread"], p);
    let objets = planche["scene"]["objects"].as_array().unwrap();
    assert!(
        objets.iter().any(|o| o["role"]["role"] == "photo"),
        "{planche}"
    );
    assert_eq!(planche["template"], json!(a.spreads[p - 1].template));
    assert!(c
        .outil(
            "read_spread",
            json!({"album": chemin(&album), "spread": 999})
        )
        .is_err());

    // La maquette : un PNG d'environ 1600 px, pas uniforme, et la réponse
    // dit que le PDF fait foi.
    let vue = c
        .outil("view_spread", json!({"album": chemin(&album), "spread": p}))
        .unwrap();
    let image = vue
        .iter()
        .find(|b| b["type"] == "image")
        .expect("une image");
    assert_eq!(image["mimeType"], "image/png");
    let octets = base64::engine::general_purpose::STANDARD
        .decode(image["data"].as_str().unwrap())
        .unwrap();
    let png = booklibre_core::image::load_from_memory(&octets)
        .unwrap()
        .to_rgb8();
    assert!((1500..=1700).contains(&png.width()), "{}", png.width());
    assert!(png.height() > 400);
    let premier = *png.get_pixel(0, 0);
    assert!(png.pixels().any(|px| *px != premier), "image uniforme");
    let texte: String = vue.iter().filter_map(|b| b["text"].as_str()).collect();
    assert!(texte.contains("mockup") && texte.contains("PDF"), "{texte}");

    let prevol = c.json("preflight", json!({"album": chemin(&album)}));
    assert_eq!(prevol["profile"], booklibre_core::printer::PROFIL_DEFAUT);
    assert!(prevol["report"]["ok"].is_boolean(), "{prevol}");
    for d in prevol["report"]["defauts"].as_array().unwrap() {
        if let Some(c) = d["case"].as_u64() {
            assert_eq!(d["slot"], json!(c + 1), "{d}");
        }
    }
    let lulu = c.json(
        "preflight",
        json!({"album": chemin(&album), "profile": "lulu"}),
    );
    assert_eq!(lulu["profile"], "lulu");
    let e = c
        .outil(
            "preflight",
            json!({"album": chemin(&album), "profile": "inconnu"}),
        )
        .unwrap_err();
    assert!(e.contains("inconnu") || e.contains("unknown"), "{e}");

    let reserve = c.json("list_reserve", json!({"album": chemin(&album)}));
    assert!(
        !reserve["discarded"].as_array().unwrap().is_empty(),
        "{reserve}"
    );
    let classee = c.json(
        "list_reserve",
        json!({"album": chemin(&album), "spread": p}),
    );
    assert!(classee["candidates"].is_array(), "{classee}");

    // Composé depuis les fiches, l'album n'a pas de vignettes : la forme des
    // photos ne se lit pas, et le refus le dit (le cas réel est plus bas).
    let e = c
        .outil(
            "compatible_layouts",
            json!({"album": chemin(&album), "spread": p}),
        )
        .unwrap_err();
    assert!(e.contains("thumbnails"), "{e}");

    // Lire n'écrit rien.
    assert!(!album.join(".booklibre-mcp").exists());
}

#[test]
fn les_ecritures_et_undo() {
    let (racine, album) = racine_avec_album("ecriture");
    let mut c = Client::lancer(&[&racine]);
    let a0 = lire_album(&album);
    let p = planche_a_photos(&a0);
    let arg = |extra: Value| {
        let mut v = json!({"album": chemin(&album)});
        v.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        v
    };

    // undo sans historique : refusé.
    let e = c.outil("undo", arg(json!({}))).unwrap_err();
    assert!(e.contains("history") || e.contains("historique"), "{e}");

    c.json("set_title", arg(json!({"title": "Corse, l'été"})));
    let a = lire_album(&album);
    assert_eq!(a.title, "Corse, l'été");
    let historique = album.join(".booklibre-mcp");
    assert_eq!(std::fs::read_dir(&historique).unwrap().count(), 1);

    c.json(
        "set_caption",
        arg(json!({"spread": p, "slot": 1, "text": "  Le port  "})),
    );
    let a = lire_album(&album);
    assert_eq!(
        a.spreads[p - 1].slots[0].caption.as_deref(),
        Some("Le port")
    );
    assert!(a.spreads[p - 1].edited);

    c.json("set_caption", arg(json!({"spread": p, "text": "Bastia"})));
    assert_eq!(
        lire_album(&album).spreads[p - 1].caption.as_deref(),
        Some("Bastia")
    );

    c.json(
        "set_page_background",
        arg(json!({"spread": p, "side": "left", "color": "#1A2B3C"})),
    );
    let a = lire_album(&album);
    assert_eq!(a.spreads[p - 1].fond_gauche.as_deref(), Some("#1a2b3c"));
    assert_eq!(a.spreads[p - 1].fond_droite, a0.spreads[p - 1].fond_droite);
    assert!(c
        .outil(
            "set_page_background",
            arg(json!({"spread": p, "side": "left", "color": "rouge"}))
        )
        .is_err());

    c.json("set_theme", arg(json!({"theme": "mariage"})));
    let a = lire_album(&album);
    assert_eq!(a.theme.as_deref(), Some("mariage"));
    assert!(a.police.is_some());
    assert!(album.join(&a.police.as_ref().unwrap().fichier).is_file());
    assert!(c
        .outil("set_theme", arg(json!({"theme": "inconnu"})))
        .is_err());

    // undo, pas à pas, jusqu'à l'album d'origine.
    c.json("undo", arg(json!({})));
    assert_eq!(lire_album(&album).theme, None);
    c.json("undo", arg(json!({})));
    assert_eq!(
        lire_album(&album).spreads[p - 1].fond_gauche,
        a0.spreads[p - 1].fond_gauche
    );
    c.json("undo", arg(json!({})));
    c.json("undo", arg(json!({})));
    c.json("undo", arg(json!({})));
    assert_eq!(
        serde_json::to_value(lire_album(&album)).unwrap(),
        serde_json::to_value(&a0).unwrap()
    );
    assert!(c.outil("undo", arg(json!({}))).is_err());

    // Vingt copies au plus.
    for i in 0..23 {
        c.json("set_title", arg(json!({"title": format!("Titre {i}")})));
    }
    assert_eq!(std::fs::read_dir(&historique).unwrap().count(), 20);
}

#[test]
fn les_refus() {
    let (racine, album) = racine_avec_album("refus");
    let dehors = temp("refus-dehors");
    copier(modele(), &dehors.join("corse"));
    let mut c = Client::lancer(&[&racine]);

    // Hors des racines : refusé, en lecture comme en écriture.
    let ailleurs = chemin(&dehors.join("corse"));
    assert!(c.outil("read_album", json!({"album": ailleurs})).is_err());
    assert!(c
        .outil("set_title", json!({"album": ailleurs, "title": "x"}))
        .is_err());
    let e = c
        .outil(
            "read_album",
            json!({"album": chemin(&racine.join("../refus-dehors-x"))}),
        )
        .unwrap_err();
    assert!(!e.is_empty());
    assert!(c
        .outil(
            "read_album",
            json!({"album": format!("{}/../{}", chemin(&racine), "x")})
        )
        .is_err());
    // Un lien symbolique posé dans la racine ne fait pas sortir.
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(dehors.join("corse"), racine.join("lien")).unwrap();
        let e = c
            .outil("read_album", json!({"album": chemin(&racine.join("lien"))}))
            .unwrap_err();
        assert!(e.contains("root") || e.contains("racine"), "{e}");
        assert!(c.outil("read_album", json!({"album": "lien"})).is_err());
    }
    // L'export ne sort pas non plus : rien n'a été écrit dehors.
    assert!(!dehors.join("corse").join(".booklibre-mcp").exists());

    // L'album ouvert dans l'app (le PID vivant est celui du test).
    let marque = album.join(booklibre_core::ouvert::MARQUEUR);
    std::fs::write(
        &marque,
        json!({"pid": std::process::id(), "depuis": "2026-12-14T10:00:00+01:00"}).to_string(),
    )
    .unwrap();
    let e = c
        .outil("set_title", json!({"album": chemin(&album), "title": "x"}))
        .unwrap_err();
    assert!(e.contains("open in Booklibre"), "{e}");
    assert_ne!(lire_album(&album).title, "x");
    // La lecture reste permise.
    c.json("read_album", json!({"album": chemin(&album)}));
    assert!(c.outil("undo", json!({"album": chemin(&album)})).is_err());

    // Un PID mort ne bloque plus rien.
    let mut mort = if cfg!(windows) {
        Command::new("cmd").args(["/C", "exit"]).spawn().unwrap()
    } else {
        Command::new("true").spawn().unwrap()
    };
    let pid = mort.id();
    mort.wait().unwrap();
    std::fs::write(&marque, json!({"pid": pid, "depuis": ""}).to_string()).unwrap();
    c.json("set_title", json!({"album": chemin(&album), "title": "x"}));
    assert_eq!(lire_album(&album).title, "x");

    // compose_album n'écrit pas hors des racines, ni par-dessus un album.
    let photos = temp("refus-photos");
    assert!(c
        .outil(
            "compose_album",
            json!({"photos": chemin(&photos), "out": chemin(&dehors.join("neuf"))})
        )
        .is_err());
    assert!(c
        .outil(
            "compose_album",
            json!({"photos": chemin(&photos), "out": chemin(&album)})
        )
        .is_err());
}

/// Des photos fabriquées : une mosaïque de blocs tirés au hasard (graine fixe)
/// sous une trame fine, pour que chacune ait sa signature et sa netteté, assez
/// grandes pour tenir 250 ppi dans une case d'un carré de 21.
fn fabriquer_photos(dir: &Path, n: usize) {
    use booklibre_core::image::{Rgb, RgbImage};
    let mut graine: u64 = 0x2545_f491_4f6c_dd1d;
    let mut hasard = move || {
        graine ^= graine << 13;
        graine ^= graine >> 7;
        graine ^= graine << 17;
        graine
    };
    for i in 0..n {
        let (w, h) = if i % 3 == 0 {
            (2400u32, 3200u32)
        } else {
            (3200, 2400)
        };
        let (cols, lignes) = (8u32, 6u32);
        let blocs: Vec<[u8; 3]> = (0..cols * lignes)
            .map(|_| {
                let v = hasard();
                [v as u8, (v >> 8) as u8, (v >> 16) as u8]
            })
            .collect();
        let img = RgbImage::from_fn(w, h, |x, y| {
            let b = blocs[((y * lignes / h) * cols + x * cols / w) as usize];
            let trame = if (x / 3 + y / 3) % 2 == 0 { 1.0 } else { 0.8 };
            Rgb(b.map(|c| (c as f64 * trame) as u8))
        });
        img.save(dir.join(format!("photo-{i:02}.jpg"))).unwrap();
    }
}

#[test]
fn composer_remplir_recomposer_exporter() {
    let racine = temp("composer");
    let photos = temp("composer-photos");
    fabriquer_photos(&photos, 30);
    let mut c = Client::lancer(&[&racine]);

    let r = c.json(
        "compose_album",
        json!({"photos": chemin(&photos), "title": "Motifs", "spreads": 3}),
    );
    let album = PathBuf::from(r["album"].as_str().unwrap());
    assert!(album.starts_with(&racine), "{r}");
    assert!(album.join("album.json").is_file());
    assert_eq!(lire_album(&album).title, "Motifs");
    // Le dossier de photos n'a pas été écrit.
    let fichiers: Vec<_> = std::fs::read_dir(&photos).unwrap().collect();
    assert_eq!(fichiers.len(), 30);

    // Avec de vraies vignettes, la maquette montre des photos.
    let a = lire_album(&album);
    let p = planche_a_photos(&a);
    let vue = c
        .outil("view_spread", json!({"album": chemin(&album), "spread": p}))
        .unwrap();
    assert!(vue.iter().any(|b| b["type"] == "image"));

    let gabarits = c.json(
        "compatible_layouts",
        json!({"album": chemin(&album), "spread": p}),
    );
    let liste = gabarits["layouts"].as_array().unwrap();
    assert!(
        liste
            .iter()
            .any(|g| g["name"] == json!(a.spreads[p - 1].template)),
        "{gabarits}"
    );

    // Une planche vide au milieu du livre (un album.json réparé à la main en
    // porte) : le remplissage y pose une photo de la réserve.
    let mut a = lire_album(&album);
    let curation = std::fs::read_to_string(album.join("curation.json")).unwrap();
    assert!(
        booklibre_core::reserve::RECONDUITES
            .iter()
            .any(|r| curation.contains(r)),
        "{curation}"
    );
    a.spreads.insert(2, booklibre_core::model::Spread::vide());
    std::fs::write(album.join("album.json"), serde_json::to_string(&a).unwrap()).unwrap();
    let rempli = c.json("fill_empty_slots", json!({"album": chemin(&album)}));
    assert!(rempli["placed"].as_u64().unwrap() >= 1, "{rempli}");
    let a = lire_album(&album);
    assert_eq!(a.spreads[2].slots.len(), 1, "{:?}", a.spreads[2]);
    assert!(a.spreads[2].edited);
    assert_ne!(a.spreads[2].template, "vide");

    let re = c.json("recompose_album", json!({"album": chemin(&album)}));
    assert!(re["spreads"].as_u64().unwrap() > 0, "{re}");
    assert!(album.join(".booklibre-mcp").read_dir().unwrap().count() >= 1);

    let ex = c.json("export_pdf", json!({"album": chemin(&album)}));
    let pdf = PathBuf::from(ex["files"][0].as_str().unwrap());
    assert!(pdf.is_file() && pdf.starts_with(&album), "{ex}");
    assert!(std::fs::read(&pdf).unwrap().starts_with(b"%PDF"));
    assert!(ex["preflight"]["ok"].is_boolean(), "{ex}");
}
