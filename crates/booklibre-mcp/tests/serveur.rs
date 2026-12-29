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

const OUTILS: [&str; 56] = [
    "list_albums",
    "read_album",
    "read_spread",
    "view_spread",
    "view_album",
    "find_photos",
    "view_cover",
    "preflight",
    "list_reserve",
    "list_layouts",
    "list_decor",
    "history",
    "compose_album",
    "recompose_album",
    "set_theme",
    "apply_edits",
    "export_pdf",
    "undo",
    "redo",
    "remove_photo",
    "add_photo",
    "move_photo",
    "swap_photos",
    "place_photo",
    "rescue_photo",
    "change_layout",
    "set_crop",
    "set_photo_look",
    "set_adjustments",
    "set_photo_caption",
    "set_chapter_title",
    "set_page_text",
    "date_captions",
    "move_spread",
    "duplicate_spread",
    "insert_spread",
    "remove_spread",
    "lock_spread",
    "restore_spread",
    "set_cover",
    "set_background",
    "set_half_title",
    "set_colophon",
    "rename_album",
    "fill_empty_slots",
    "add_text_block",
    "add_ornament",
    "add_sticker",
    "add_map",
    "set_map",
    "read_map",
    "update_object",
    "nudge_object",
    "duplicate_object",
    "copy_object_to_spread",
    "remove_object",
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
        Self::lancer_binaire(Path::new(env!("CARGO_BIN_EXE_booklibre-mcp")), racines)
    }

    fn lancer_binaire(binaire: &Path, racines: &[&Path]) -> Client {
        let mut cmd = Command::new(binaire);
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

    /// Plusieurs appels envoyés d'un coup, avant de lire la moindre réponse :
    /// le serveur les traite ensemble. Rend, dans l'ordre d'envoi, chaque
    /// résultat (`Ok(json)` ou `Err(texte)`).
    fn en_parallele(&mut self, appels: Vec<(&str, Value)>) -> Vec<Result<Value, String>> {
        let mut ids = Vec::new();
        for (nom, args) in &appels {
            self.id += 1;
            ids.push(self.id);
            self.envoyer(
                json!({"jsonrpc": "2.0", "id": self.id, "method": "tools/call",
                "params": {"name": nom, "arguments": args}}),
            );
        }
        let mut reponses: std::collections::HashMap<u64, Value> = Default::default();
        while reponses.len() < ids.len() {
            let mut ligne = String::new();
            let n = self.sortie.read_line(&mut ligne).unwrap();
            assert!(n > 0, "le serveur a fermé sa sortie");
            let v: Value = serde_json::from_str(&ligne).expect("une ligne JSON");
            if let Some(i) = v["id"].as_u64() {
                reponses.insert(i, v);
            }
        }
        ids.iter()
            .map(|i| {
                let r = &reponses[i];
                let texte = r["result"]["content"]
                    .as_array()
                    .and_then(|c| c.iter().find_map(|b| b["text"].as_str()))
                    .unwrap_or("")
                    .to_string();
                if r.get("error").is_some() || r["result"]["isError"] == json!(true) {
                    Err(texte)
                } else {
                    Ok(serde_json::from_str(&texte).unwrap_or(Value::Null))
                }
            })
            .collect()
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
    assert_eq!(albums[0]["folder"], "corse");
    assert_eq!(albums[0]["path"], chemin(&album));
    assert_eq!(albums[0]["first_photo_date"], "2013-10-27");
    assert_eq!(albums[0]["last_photo_date"], "2013-10-29");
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
    assert_eq!(planche["layout"], json!(a.spreads[p - 1].template));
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
    // Album de fiches, sans photos sur le disque : le rendu réel est impossible,
    // la réponse retombe sur la maquette et le dit.
    assert!(
        texte.contains("MOCKUP") && texte.contains("real render is not possible"),
        "{texte}"
    );

    let prevol = c.json("preflight", json!({"album": chemin(&album)}));
    assert_eq!(prevol["profile"], booklibre_core::printer::PROFIL_DEFAUT);
    assert!(prevol["report"]["ok"].is_boolean(), "{prevol}");
    // Toutes les clés en anglais : aucune clé française du noyau ne survit.
    let rapport = &prevol["report"];
    for cle in [
        "profile",
        "blocking_count",
        "warning_count",
        "summary",
        "defects",
    ] {
        assert!(rapport.get(cle).is_some(), "{cle} manque : {rapport}");
    }
    for cle in ["profil", "bloquants", "avertissements", "fiche", "defauts"] {
        assert!(rapport.get(cle).is_none(), "{cle} reste : {rapport}");
    }
    for cle in ["printer", "page_size_mm", "interior_pages", "bleed_mm"] {
        assert!(rapport["summary"].get(cle).is_some(), "{cle} manque");
    }
    for d in rapport["defects"].as_array().unwrap() {
        assert!(d.get("case").is_none() && d.get("regle").is_none(), "{d}");
        assert!(d["rule"].is_string() && d["blocking"].is_boolean(), "{d}");
    }
    let lulu = c.json(
        "preflight",
        json!({"album": chemin(&album), "profile": "lulu"}),
    );
    assert_eq!(lulu["profile"], "lulu");
    // Le grammage ne se dit qu'avec le dos calculé, jamais chez Peecho.
    assert!(
        lulu["report"]["summary"].get("paper_gsm").is_some(),
        "{lulu}"
    );
    assert!(rapport["summary"].get("paper_gsm").is_none(), "{rapport}");
    let e = c
        .outil(
            "preflight",
            json!({"album": chemin(&album), "profile": "inconnu"}),
        )
        .unwrap_err();
    assert!(e.contains("inconnu") || e.contains("unknown"), "{e}");

    let reserve = c.json("list_reserve", json!({"album": chemin(&album)}));
    assert!(
        !reserve["photos"].as_array().unwrap().is_empty(),
        "{reserve}"
    );
    let classee = c.json(
        "list_reserve",
        json!({"album": chemin(&album), "spread": p}),
    );
    assert!(classee["candidates"].is_array(), "{classee}");

    // Composé depuis les fiches, l'album n'a pas de vignettes : la forme des
    // photos ne se lit pas, la liste vient sans note de fidélité.
    let gabarits = c.json(
        "list_layouts",
        json!({"album": chemin(&album), "spread": p}),
    );
    assert_eq!(gabarits["current_layout"], json!(a.spreads[p - 1].template));
    assert!(gabarits["layouts"][0]["betrayal"].is_null(), "{gabarits}");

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

    // undo sans historique : refusé, avec un code.
    let e = c.outil("undo", arg(json!({}))).unwrap_err();
    assert!(e.contains("nothing_to_undo"), "{e}");

    c.json("rename_album", arg(json!({"title": "Corse, l'été"})));
    let a = lire_album(&album);
    assert_eq!(a.title, "Corse, l'été");
    let h = c.json("history", arg(json!({})));
    assert_eq!(h["undo"].as_array().unwrap().len(), 1, "{h}");
    assert_eq!(h["undo"][0]["tool"], "rename_album");

    c.json(
        "set_photo_caption",
        arg(json!({"spread": p, "slot": 1, "text": "  Le port  "})),
    );
    let a = lire_album(&album);
    assert_eq!(
        a.spreads[p - 1].slots[0].caption.as_deref(),
        Some("Le port")
    );
    assert!(a.spreads[p - 1].edited);

    c.json(
        "set_chapter_title",
        arg(json!({"spread": p, "text": "Bastia"})),
    );
    assert_eq!(
        lire_album(&album).spreads[p - 1].caption.as_deref(),
        Some("Bastia")
    );

    c.json(
        "set_background",
        arg(json!({"target": "page", "spread": p, "side": "left", "color": "#1A2B3C"})),
    );
    let a = lire_album(&album);
    assert_eq!(a.spreads[p - 1].fond_gauche.as_deref(), Some("#1a2b3c"));
    assert_eq!(a.spreads[p - 1].fond_droite, a0.spreads[p - 1].fond_droite);
    let e = c
        .outil(
            "set_background",
            arg(json!({"target": "page", "spread": p, "side": "left", "color": "rouge"})),
        )
        .unwrap_err();
    assert!(e.contains("invalid_color"), "{e}");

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

    // Vingt instantanés au plus, ni plus de fichiers sur le disque.
    for i in 0..23 {
        c.json("rename_album", arg(json!({"title": format!("Titre {i}")})));
    }
    let h = c.json("history", arg(json!({})));
    assert_eq!(h["undo"].as_array().unwrap().len(), 20);
    let snapshots = std::fs::read_dir(album.join(".booklibre-mcp"))
        .unwrap()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with("s-"))
        .count();
    assert_eq!(snapshots, 20);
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
        .outil("rename_album", json!({"album": ailleurs, "title": "x"}))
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
        assert!(e.contains("outside_roots"), "{e}");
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
        .outil(
            "rename_album",
            json!({"album": chemin(&album), "title": "x"}),
        )
        .unwrap_err();
    assert!(
        e.contains("album_open_in_app") && e.contains("open in Booklibre"),
        "{e}"
    );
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
    c.json(
        "rename_album",
        json!({"album": chemin(&album), "title": "x"}),
    );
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
        "list_layouts",
        json!({"album": chemin(&album), "spread": p}),
    );
    let liste = gabarits["layouts"].as_array().unwrap();
    assert!(
        liste
            .iter()
            .any(|g| g["layout"] == json!(a.spreads[p - 1].template)),
        "{gabarits}"
    );
    // Avec de vraies vignettes, chaque gabarit porte sa note de fidélité.
    assert!(liste[0]["betrayal"].is_number(), "{gabarits}");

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
    let f0 = &ex["files"][0];
    let pdf = PathBuf::from(f0["path"].as_str().unwrap());
    assert!(pdf.is_file() && pdf.starts_with(&album), "{ex}");
    let octets = std::fs::read(&pdf).unwrap();
    assert!(octets.starts_with(b"%PDF"));
    assert_eq!(f0["bytes"], json!(octets.len()));
    assert_eq!(f0["sha256"].as_str().unwrap().len(), 64, "{ex}");
    assert!(f0["pages"].as_u64().unwrap() > 0, "{ex}");
    assert!(ex["duration_s"].is_number(), "{ex}");
    assert!(ex["preflight"]["ok"].is_boolean(), "{ex}");
}

// ---------------------------------------------------------------------------
// V2 : un outil par geste
// ---------------------------------------------------------------------------

/// Un `thumbs.json` qui nomme toutes les photos de l'album et de la curation :
/// la réserve voit alors aussi les photos retirées à la main, comme dans un
/// album composé depuis de vraies photos.
fn avec_vignettes(dir: &Path) {
    let a = lire_album(dir);
    let mut m = serde_json::Map::new();
    for s in a.spreads.iter().flat_map(|s| &s.slots) {
        m.insert(s.src.clone(), json!("absente.jpg"));
    }
    let cur: Vec<Value> =
        serde_json::from_str(&std::fs::read_to_string(dir.join("curation.json")).unwrap()).unwrap();
    for d in cur {
        m.insert(d["src"].as_str().unwrap().to_string(), json!("absente.jpg"));
    }
    std::fs::write(dir.join("thumbs.json"), Value::Object(m).to_string()).unwrap();
}

/// La première planche (numéro à partir de 1) qui porte exactement `n` photos
/// et pas de texte.
fn planche_a(a: &Album, n: usize) -> usize {
    a.spreads
        .iter()
        .position(|s| s.slots.len() == n && s.text.is_none())
        .unwrap_or_else(|| panic!("aucune planche à {n} photos"))
        + 1
}

fn avec(album: &Path, extra: Value) -> Value {
    let mut v = json!({"album": chemin(album)});
    v.as_object_mut()
        .unwrap()
        .extend(extra.as_object().unwrap().clone());
    v
}

fn srcs(a: &Album, planche: usize) -> Vec<String> {
    a.spreads[planche - 1]
        .slots
        .iter()
        .map(|s| s.src.clone())
        .collect()
}

#[test]
fn les_gestes_sur_les_photos_et_les_gabarits() {
    let (racine, album) = racine_avec_album("photos");
    avec_vignettes(&album);
    let mut c = Client::lancer(&[&racine]);
    let a0 = lire_album(&album);
    let duo = planche_a(&a0, 2);
    let quad = planche_a(&a0, 4);

    // swap_photos
    let avant = srcs(&a0, duo);
    c.json(
        "swap_photos",
        avec(&album, json!({"spread": duo, "slot_a": 1, "slot_b": 2})),
    );
    let a = lire_album(&album);
    assert_eq!(srcs(&a, duo), vec![avant[1].clone(), avant[0].clone()]);
    let e = c
        .outil(
            "swap_photos",
            avec(&album, json!({"spread": duo, "slot_a": 1, "slot_b": 9})),
        )
        .unwrap_err();
    assert!(
        e.contains("slot_out_of_range") && e.contains("slots 1 to 2"),
        "{e}"
    );

    // set_crop : les bornes se refusent, elles ne se rognent pas en silence.
    c.json(
        "set_crop",
        avec(
            &album,
            json!({"spread": duo, "slot": 1, "focal_x": 0.2, "zoom": 2}),
        ),
    );
    let s = &lire_album(&album).spreads[duo - 1].slots[0];
    assert_eq!((s.focal[0], s.zoom), (0.2, 2.0));
    let e = c
        .outil(
            "set_crop",
            avec(&album, json!({"spread": duo, "slot": 1, "zoom": 9})),
        )
        .unwrap_err();
    assert!(
        e.contains("invalid_argument") && e.contains("1 to 4"),
        "{e}"
    );

    // set_adjustments, par case puis par src ; le neutre l'efface.
    let src = lire_album(&album).spreads[duo - 1].slots[0].src.clone();
    c.json(
        "set_adjustments",
        avec(
            &album,
            json!({"spread": duo, "slot": 1, "exposure": 0.5, "black_and_white": true}),
        ),
    );
    let r = lire_album(&album).reglages[&src];
    assert!((r.expo, r.nb) == (0.5, true));
    c.json(
        "set_adjustments",
        avec(
            &album,
            json!({"src": src, "exposure": 0, "black_and_white": false}),
        ),
    );
    assert!(!lire_album(&album).reglages.contains_key(&src));
    let e = c
        .outil(
            "set_adjustments",
            avec(&album, json!({"src": "nulle.jpg", "exposure": 1})),
        )
        .unwrap_err();
    assert!(e.contains("unknown_photo"), "{e}");

    // Le voile appartient à la case : par `src`, il est refusé ; posé, il se
    // relit, et un texte sur cette photo n'est plus signalé.
    let e = c
        .outil(
            "set_adjustments",
            avec(&album, json!({"src": src, "veil": true})),
        )
        .unwrap_err();
    assert!(
        e.contains("invalid_argument") && e.contains("`slot`"),
        "{e}"
    );
    let voile = |oui: bool| json!({"spread": duo, "slot": 1, "veil": oui});
    let texte = |c: &mut Client| {
        let case = c.json("read_spread", avec(&album, json!({"spread": duo})))["slots"][0].clone();
        let b = &case["box"];
        let (x, y) = (b["x"].as_f64().unwrap(), b["y"].as_f64().unwrap());
        let r = c.json(
            "add_text_block",
            avec(
                &album,
                json!({"spread": duo, "text": "Corse", "x": x + 5.0, "y": y + 5.0, "w": 40, "h": 10}),
            ),
        );
        c.json(
            "remove_object",
            avec(&album, json!({"spread": duo, "object": r["object"]})),
        );
        (
            case["veil"].clone(),
            r.to_string().contains("overlaps_photo"),
        )
    };
    assert_eq!(texte(&mut c), (json!(false), true));
    c.json("set_adjustments", avec(&album, voile(true)));
    assert!(lire_album(&album).spreads[duo - 1].slots[0].voile);
    assert_eq!(texte(&mut c), (json!(true), false));
    c.json("set_adjustments", avec(&album, voile(false)));

    // change_layout : un gabarit de list_layouts passe, ceux qui effacent non.
    let liste = c.json("list_layouts", avec(&album, json!({"spread": duo})));
    let autre = liste["layouts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l["layout"].as_str().unwrap().to_string())
        .find(|n| *n != lire_album(&album).spreads[duo - 1].template)
        .expect("un autre gabarit à deux cases");
    let r = c.json(
        "change_layout",
        avec(&album, json!({"spread": duo, "layout": autre})),
    );
    assert_eq!(r["layout"], json!(autre));
    assert_eq!(lire_album(&album).spreads[duo - 1].template, autre);
    for refuse in ["vide", "texte", "garde", "colophon"] {
        let e = c
            .outil(
                "change_layout",
                avec(&album, json!({"spread": duo, "layout": refuse})),
            )
            .unwrap_err();
        assert!(e.contains("layout_not_allowed"), "{refuse} : {e}");
    }
    assert_eq!(
        srcs(&lire_album(&album), duo).len(),
        2,
        "aucune photo effacée"
    );
    let e = c
        .outil(
            "change_layout",
            avec(&album, json!({"spread": duo, "layout": "nulle_part"})),
        )
        .unwrap_err();
    assert!(e.contains("unknown_layout"), "{e}");
    // Un gabarit plus petit : permis, et les photos lâchées sont dites.
    let petit = c.json(
        "list_layouts",
        avec(
            &album,
            json!({"spread": quad, "include_smaller": true, "limit": 500}),
        ),
    );
    let trio = petit["layouts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|l| l["cells"] == json!(3))
        .map(|l| l["layout"].as_str().unwrap().to_string())
        .expect("un gabarit à trois cases");
    let r = c.json(
        "change_layout",
        avec(&album, json!({"spread": quad, "layout": trio})),
    );
    assert_eq!(r["dropped_photos"].as_array().unwrap().len(), 1, "{r}");
    c.json("undo", avec(&album, json!({})));

    // remove_photo : la photo retirée rejoint la réserve, add_photo la rend.
    let a = lire_album(&album);
    let retiree = a.spreads[quad - 1].slots[3].src.clone();
    let r = c.json(
        "remove_photo",
        avec(&album, json!({"spread": quad, "slot": 4})),
    );
    assert_eq!(r["removed"], json!(retiree));
    assert_eq!(lire_album(&album).spreads[quad - 1].slots.len(), 3);
    let reserve = c.json("list_reserve", avec(&album, json!({})));
    assert!(
        reserve["photos"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p["src"] == json!(retiree) && p["reason"] == "removed_by_hand"),
        "{reserve}"
    );
    c.json(
        "add_photo",
        avec(&album, json!({"spread": quad, "src": retiree})),
    );
    assert_eq!(lire_album(&album).spreads[quad - 1].slots.len(), 4);
    let e = c
        .outil(
            "add_photo",
            avec(&album, json!({"spread": duo, "src": retiree})),
        )
        .unwrap_err();
    assert!(e.contains("photo_already_in_album"), "{e}");

    // move_photo
    let a = lire_album(&album);
    let (de, vers) = (planche_a(&a, 2), planche_a(&a, 1));
    let src = a.spreads[de - 1].slots[1].src.clone();
    let r = c.json(
        "move_photo",
        avec(
            &album,
            json!({"from_spread": de, "slot": 2, "to_spread": vers}),
        ),
    );
    assert_eq!(r["moved"], json!(src));
    let a = lire_album(&album);
    assert!(srcs(&a, r["now_on_spread"].as_u64().unwrap() as usize).contains(&src));
    let e = c
        .outil(
            "move_photo",
            avec(
                &album,
                json!({"from_spread": 1, "slot": 1, "to_spread": 99}),
            ),
        )
        .unwrap_err();
    assert!(
        e.contains("spread_out_of_range") && e.contains("1 to"),
        "{e}"
    );

    // place_photo : l'ancienne photo retourne à la réserve.
    let a = lire_album(&album);
    let p = planche_a(&a, 2);
    let ancienne = a.spreads[p - 1].slots[0].src.clone();
    let cur: Vec<Value> =
        serde_json::from_str(&std::fs::read_to_string(album.join("curation.json")).unwrap())
            .unwrap();
    let neuve = cur[0]["src"].as_str().unwrap().to_string();
    let r = c.json(
        "place_photo",
        avec(&album, json!({"spread": p, "slot": 1, "src": neuve})),
    );
    assert_eq!(r["replaced"], json!(ancienne));
    assert_eq!(lire_album(&album).spreads[p - 1].slots[0].src, neuve);

    // rescue_photo : jamais sur une page de texte.
    c.json(
        "insert_spread",
        avec(&album, json!({"after": 2, "kind": "text"})),
    );
    let texte = 3;
    let autre = cur[1]["src"].as_str().unwrap().to_string();
    let e = c
        .outil(
            "rescue_photo",
            avec(&album, json!({"src": autre, "near_spread": texte})),
        )
        .unwrap_err();
    assert!(e.contains("text_page"), "{e}");
    let r = c.json(
        "rescue_photo",
        avec(&album, json!({"src": autre, "near_spread": 2})),
    );
    let atterri = r["landed_on_spread"].as_u64().unwrap() as usize;
    assert_ne!(atterri, texte, "{r}");
    assert!(srcs(&lire_album(&album), atterri).contains(&autre));
    // Même quand la planche voisine est une page de texte : elle est sautée.
    let encore = cur[2]["src"].as_str().unwrap().to_string();
    let r = c.json(
        "rescue_photo",
        avec(&album, json!({"src": encore, "near_spread": 2})),
    );
    assert_ne!(r["landed_on_spread"], json!(texte), "{r}");
}

#[test]
fn les_gestes_sur_les_planches_la_couverture_et_les_pages_de_garde() {
    let (racine, album) = racine_avec_album("planches");
    let mut c = Client::lancer(&[&racine]);
    let a0 = lire_album(&album);
    let n0 = a0.spreads.len();
    let p = planche_a(&a0, 2);

    // insert_spread, set_page_text, et son refus ailleurs.
    let r = c.json(
        "insert_spread",
        avec(&album, json!({"after": 0, "kind": "text"})),
    );
    assert_eq!(r["inserted_spread"], 1);
    c.json(
        "set_page_text",
        avec(
            &album,
            json!({"spread": 1, "text": "Pour Marie.\nÉté 2013"}),
        ),
    );
    assert_eq!(
        lire_album(&album).spreads[0].text.as_deref(),
        Some("Pour Marie.\nÉté 2013")
    );
    let e = c
        .outil(
            "set_page_text",
            avec(&album, json!({"spread": p + 1, "text": "x"})),
        )
        .unwrap_err();
    assert!(e.contains("not_a_text_page"), "{e}");
    // Par défaut, l'insertion tombe avant le colophon.
    let r = c.json("insert_spread", avec(&album, json!({})));
    let a = lire_album(&album);
    assert_eq!(a.spreads.last().unwrap().template, "colophon");
    assert_eq!(r["inserted_spread"], json!(a.spreads.len() - 1));
    assert_eq!(a.spreads.len(), n0 + 2);

    // move, duplicate, lock (idempotent), restore, remove.
    let p = p + 1; // la page de texte a décalé les planches
    c.json(
        "move_spread",
        avec(&album, json!({"from_spread": p, "to_position": p + 1})),
    );
    let p = p + 1;
    let r = c.json("duplicate_spread", avec(&album, json!({"spread": p})));
    assert_eq!(r["copy_is_spread"], json!(p + 1));
    c.json(
        "lock_spread",
        avec(&album, json!({"spread": p, "locked": true})),
    );
    let r = c.json(
        "lock_spread",
        avec(&album, json!({"spread": p, "locked": true})),
    );
    assert_eq!(r["changed"], false, "{r}");
    assert!(lire_album(&album).spreads[p - 1].locked);
    assert!(
        !lire_album(&album).spreads[p].locked,
        "la copie n'est pas figée"
    );
    let origine = lire_album(&album).spreads[p].template.clone();
    let liste = c.json("list_layouts", avec(&album, json!({"spread": p + 1})));
    let autre = liste["layouts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l["layout"].as_str().unwrap().to_string())
        .find(|n| *n != origine)
        .unwrap();
    c.json(
        "change_layout",
        avec(&album, json!({"spread": p + 1, "layout": autre})),
    );
    assert!(lire_album(&album).spreads[p].edited);
    let r = c.json("remove_spread", avec(&album, json!({"spread": p + 1})));
    assert_eq!(r["removed_spread"], json!(p + 1));

    // restore_spread : une planche de la composition retrouve son gabarit.
    let q = planche_a(&lire_album(&album), 4);
    let gabarit = lire_album(&album).spreads[q - 1].template.clone();
    let liste = c.json(
        "list_layouts",
        avec(
            &album,
            json!({"spread": q, "include_smaller": true, "limit": 500}),
        ),
    );
    let trio = liste["layouts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|l| l["cells"] == json!(3))
        .map(|l| l["layout"].as_str().unwrap().to_string())
        .unwrap();
    c.json(
        "change_layout",
        avec(&album, json!({"spread": q, "layout": trio})),
    );
    assert_ne!(lire_album(&album).spreads[q - 1].template, gabarit);
    c.json("restore_spread", avec(&album, json!({"spread": q})));
    let a = lire_album(&album);
    assert_eq!(a.spreads[q - 1].template, gabarit);
    assert_eq!(a.spreads[q - 1].slots.len(), 4);
    assert!(!a.spreads[q - 1].edited);
    // Sans album.origin.json, il n'y a rien à rendre : le refus dit quoi faire.
    std::fs::rename(album.join("album.origin.json"), album.join("origine.json")).unwrap();
    let e = c
        .outil("restore_spread", avec(&album, json!({"spread": q})))
        .unwrap_err();
    assert!(
        e.contains("no_reference") && e.contains("recompose_album"),
        "{e}"
    );
    std::fs::rename(album.join("origine.json"), album.join("album.origin.json")).unwrap();

    // date_captions : sans photos d'origine, aucune date fiable, et il le dit.
    let r = c.json("date_captions", avec(&album, json!({"enabled": true})));
    assert_eq!(r["dated"], 0, "{r}");
    assert_eq!(r["warnings"][0]["code"], "no_trusted_dates");
    let r = c.json(
        "date_captions",
        avec(&album, json!({"enabled": false, "spreads": [q]})),
    );
    assert_eq!(r["undated"], 0);

    // La couverture, les fonds.
    let r = c.json(
        "set_cover",
        avec(
            &album,
            json!({"title": "Corse", "subtitle": "Été 2013", "back_text": "Merci"}),
        ),
    );
    assert_eq!(r["cover"]["subtitle"], "Été 2013");
    let cover = lire_album(&album).cover.unwrap();
    assert_eq!(
        (cover.subtitle.as_str(), cover.back_text.as_str()),
        ("Été 2013", "Merci")
    );
    let e = c.outil("set_cover", avec(&album, json!({}))).unwrap_err();
    assert!(e.contains("nothing_to_change"), "{e}");
    let e = c
        .outil("set_cover", avec(&album, json!({"photo": "nulle.jpg"})))
        .unwrap_err();
    assert!(e.contains("unknown_photo"), "{e}");
    let photo = lire_album(&album).spreads[q - 1].slots[0].src.clone();
    c.json(
        "set_cover",
        avec(&album, json!({"photo": photo, "zoom": 2, "focal_x": 0.3})),
    );
    let p = lire_album(&album).cover.unwrap().photo.unwrap();
    assert_eq!((p.src, p.zoom, p.focal[0]), (photo.clone(), 2.0, 0.3));
    c.json("set_cover", avec(&album, json!({"photo": "none"})));
    assert!(lire_album(&album).cover.unwrap().photo.is_none());

    // La quatrième : sa photo, son cadre, son recadrage et la taille du texte
    // (écart 31). Le cadre garde sa place quand on ne change que la photo.
    use booklibre_core::model::{PositionQuatrieme, TailleQuatrieme};
    let e = c
        .outil(
            "set_cover",
            avec(&album, json!({"back_photo_size": "large"})),
        )
        .unwrap_err();
    assert!(
        e.contains("invalid_argument") && e.contains("back_photo"),
        "{e}"
    );
    let r = c.json(
        "set_cover",
        avec(
            &album,
            json!({"back_photo": photo, "back_photo_position": "bottom",
                   "back_photo_size": "large", "back_zoom": 2, "back_focal_y": 0.7,
                   "back_font_size_pt": 11}),
        ),
    );
    assert_eq!(r["cover"]["back_photo"], json!(photo), "{r}");
    let cv = lire_album(&album).cover.unwrap();
    let qp = cv.back_photo.as_ref().unwrap();
    assert_eq!(
        (
            qp.photo.src.as_str(),
            qp.position,
            qp.taille,
            qp.photo.zoom,
            qp.photo.focal[1]
        ),
        (
            photo.as_str(),
            PositionQuatrieme::Bas,
            TailleQuatrieme::Grande,
            2.0,
            0.7
        )
    );
    assert_eq!(cv.back_taille_pt, Some(11.0));
    let autre = lire_album(&album).spreads[q - 1].slots[1].src.clone();
    c.json("set_cover", avec(&album, json!({"back_photo": autre})));
    let qp = lire_album(&album).cover.unwrap().back_photo.unwrap();
    assert_eq!(
        (qp.position, qp.taille),
        (PositionQuatrieme::Bas, TailleQuatrieme::Grande)
    );
    for (args, mot) in [
        (
            json!({"back_photo_position": "left"}),
            "top, center or bottom",
        ),
        (json!({"back_photo_size": "huge"}), "small, medium or large"),
        (json!({"back_font_size_pt": 3}), "out of range"),
        (json!({"back_zoom": 9}), "out of range"),
        (json!({"back_photo": "nulle.jpg"}), "unknown_photo"),
    ] {
        let e = c
            .outil("set_cover", avec(&album, args.clone()))
            .unwrap_err();
        assert!(e.contains(mot), "{args} : {e}");
    }
    c.json(
        "set_cover",
        avec(
            &album,
            json!({"back_photo": "none", "back_font_size_pt": 0}),
        ),
    );
    let cv = lire_album(&album).cover.unwrap();
    assert!(cv.back_photo.is_none() && cv.back_taille_pt.is_none());
    c.json(
        "set_background",
        avec(&album, json!({"target": "cover", "color": "#223344"})),
    );
    assert_eq!(
        lire_album(&album).cover.unwrap().fond.as_deref(),
        Some("#223344")
    );
    c.json(
        "set_background",
        avec(&album, json!({"target": "all_pages", "color": "#fafaf0"})),
    );
    assert!(lire_album(&album)
        .spreads
        .iter()
        .all(|s| s.fond_gauche.as_deref() == Some("#fafaf0")
            && s.fond_droite.as_deref() == Some("#fafaf0")));
    c.json(
        "set_background",
        avec(&album, json!({"target": "all_pages", "color": "none"})),
    );
    assert!(lire_album(&album)
        .spreads
        .iter()
        .all(|s| s.fond_gauche.is_none()));
    let e = c
        .outil(
            "set_background",
            avec(&album, json!({"target": "page", "color": "#ffffff"})),
        )
        .unwrap_err();
    assert!(
        e.contains("invalid_argument") && e.contains("spread"),
        "{e}"
    );

    // Garde et colophon.
    assert!(!lire_album(&album)
        .spreads
        .iter()
        .any(|s| s.template == "garde"));
    c.json("set_half_title", avec(&album, json!({"enabled": true})));
    assert_eq!(lire_album(&album).spreads[0].template, "garde");
    c.json("set_half_title", avec(&album, json!({"enabled": false})));
    assert!(!lire_album(&album)
        .spreads
        .iter()
        .any(|s| s.template == "garde"));
    c.json("set_colophon", avec(&album, json!({"enabled": false})));
    assert!(!lire_album(&album)
        .spreads
        .iter()
        .any(|s| s.template == "colophon"));
    c.json(
        "set_colophon",
        avec(&album, json!({"enabled": true, "language": "en"})),
    );
    assert_eq!(
        lire_album(&album).spreads.last().unwrap().template,
        "colophon"
    );
    let r = c.json("set_colophon", avec(&album, json!({"enabled": true})));
    assert_eq!(r["changed"], false);

    // Le titre.
    c.json(
        "rename_album",
        avec(&album, json!({"title": "  Corse 2013  "})),
    );
    assert_eq!(lire_album(&album).title, "Corse 2013");
    let e = c
        .outil("rename_album", avec(&album, json!({"title": "  "})))
        .unwrap_err();
    assert!(e.contains("empty_title"), "{e}");
}

/// Le bloc `n` (à partir de 1) d'une planche, tel que `read_spread` le rend.
fn objet_lu(c: &mut Client, album: &Path, planche: usize, n: usize) -> Value {
    let r = c.json("read_spread", avec(album, json!({"spread": planche})));
    r["free_objects"][n - 1].clone()
}

#[test]
fn les_objets_libres_et_le_repere_haut_gauche() {
    let (racine, album) = racine_avec_album("objets");
    let mut c = Client::lancer(&[&racine]);
    let a0 = lire_album(&album);
    let p = planche_a(&a0, 2);
    let lu = c.json("read_spread", avec(&album, json!({"spread": p})));
    let sheet_h = lu["sheet"]["h"].as_f64().unwrap();
    let sheet_w = lu["sheet"]["w"].as_f64().unwrap();
    assert!(lu["units"].as_str().unwrap().contains("TOP-LEFT"));
    assert_eq!(
        lu["sheet"]["fold_x"].as_f64().unwrap(),
        (sheet_w / 2.0 * 100.0).round() / 100.0
    );

    // Un bloc posé exactement : l'aller-retour rend les mêmes nombres, et le
    // disque porte le repère du moteur (origine en bas).
    let r = c.json(
        "add_text_block",
        avec(
            &album,
            json!({
                "spread": p, "text": "Bonjour la Corse", "size_pt": 14,
                "x": 20.0, "y": 30.0, "w": 60.0, "h": 25.0, "align": "center", "color": "#112233"
            }),
        ),
    );
    assert_eq!(r["object"], 1);
    assert_eq!(
        r["box"],
        json!({"x": 20.0, "y": 30.0, "w": 60.0, "h": 25.0}),
        "{r}"
    );
    let o = objet_lu(&mut c, &album, p, 1);
    assert_eq!(
        o["box"],
        json!({"x": 20.0, "y": 30.0, "w": 60.0, "h": 25.0})
    );
    assert_eq!(
        (o["kind"].as_str().unwrap(), o["text"].as_str().unwrap()),
        ("text", "Bonjour la Corse")
    );
    assert_eq!(
        (o["size_pt"].as_f64().unwrap(), o["align"].as_str().unwrap()),
        (14.0, "center")
    );
    // Le même bloc devient le titre du chapitre, et les deux noms se suivent.
    assert_eq!(o["chapter_title"], false);
    let titre = |oui: bool| json!({"spread": p, "object": 1, "chapter_title": oui});
    c.json("update_object", avec(&album, titre(true)));
    let lu_titre = c.json("read_spread", avec(&album, json!({"spread": p})));
    assert_eq!(lu_titre["chapter_title"], "Bonjour la Corse");
    c.json(
        "set_chapter_title",
        avec(&album, json!({"spread": p, "text": "Corse"})),
    );
    let o = objet_lu(&mut c, &album, p, 1);
    assert_eq!(
        (&o["text"], &o["chapter_title"]),
        (&json!("Corse"), &json!(true))
    );
    c.json("update_object", avec(&album, titre(false)));
    let disque = &lire_album(&album).spreads[p - 1].objets[0];
    assert!(
        (disque.y - (sheet_h - 30.0 - 25.0)).abs() < 0.01,
        "y moteur : {}",
        disque.y
    );
    assert_eq!(disque.x, 20.0);

    // La scène elle-même est dans le repère haut gauche : le bloc y est où on l'a posé.
    let lu = c.json("read_spread", avec(&album, json!({"spread": p})));
    let objets = lu["scene"]["objects"].as_array().unwrap();
    let libre = objets
        .iter()
        .find(|o| o["role"]["role"] == "free_text")
        .unwrap();
    assert_eq!(libre["rect"]["y"].as_f64().unwrap(), 30.0, "{libre}");
    // Les cases photo aussi : une case du haut de la planche a un y petit.
    assert!(
        lu["slots"][0]["box"]["y"].as_f64().unwrap() < sheet_h / 2.0,
        "{lu}"
    );

    // update_object : la taille doit être positive ; le pli avertit sans refuser.
    let e = c
        .outil(
            "update_object",
            avec(&album, json!({"spread": p, "object": 1, "w": 0})),
        )
        .unwrap_err();
    assert!(e.contains("invalid_size"), "{e}");
    let e = c
        .outil(
            "update_object",
            avec(&album, json!({"spread": p, "object": 1, "h": -3})),
        )
        .unwrap_err();
    assert!(e.contains("invalid_size"), "{e}");
    let r = c.json(
        "update_object",
        avec(
            &album,
            json!({"spread": p, "object": 1, "x": sheet_w / 2.0 - 20.0, "w": 40.0}),
        ),
    );
    let codes: Vec<&str> = r["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| w["code"].as_str().unwrap())
        .collect();
    assert!(codes.contains(&"crosses_fold"), "{r}");
    c.json(
        "update_object",
        avec(
            &album,
            json!({"spread": p, "object": 1, "x": 5.0, "y": 5.0}),
        ),
    );
    let r = c.json(
        "update_object",
        avec(&album, json!({"spread": p, "object": 1, "x": 0.5})),
    );
    assert!(
        r["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w["code"] == "outside_margin"),
        "{r}"
    );
    // Un texte trop long pour sa boîte le dit.
    let r = c.json(
        "update_object",
        avec(&album, json!({"spread": p, "object": 1, "x": 20.0, "y": 30.0, "w": 40.0, "h": 6.0,
            "text": "Un texte beaucoup trop long pour tenir dans une boîte si petite, sur plusieurs lignes"})),
    );
    assert!(
        r["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w["code"] == "text_overflow"),
        "{r}"
    );
    c.json(
        "update_object",
        avec(
            &album,
            json!({"spread": p, "object": 1, "angle": 30, "h": 25.0}),
        ),
    );
    assert_eq!(lire_album(&album).spreads[p - 1].objets[0].angle, 30.0);
    c.json("update_object", avec(&album, json!({"spread": p, "object": 1, "angle": 0, "x": 20.0, "y": 30.0, "w": 60.0, "h": 25.0})));

    // nudge_object : dy positif descend ; le pli bute.
    let avant = objet_lu(&mut c, &album, p, 1)["box"].clone();
    let r = c.json(
        "nudge_object",
        avec(
            &album,
            json!({"spread": p, "object": 1, "dx": 3.0, "dy": 5.0}),
        ),
    );
    assert_eq!(
        r["box"]["x"].as_f64().unwrap(),
        avant["x"].as_f64().unwrap() + 3.0
    );
    assert_eq!(
        r["box"]["y"].as_f64().unwrap(),
        avant["y"].as_f64().unwrap() + 5.0
    );
    let r = c.json(
        "nudge_object",
        avec(
            &album,
            json!({"spread": p, "object": 1, "dx": 400.0, "dy": 0}),
        ),
    );
    assert!(
        r["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w["code"] == "stopped_at_fold"),
        "{r}"
    );
    assert!(
        r["box"]["x"].as_f64().unwrap() + 60.0 <= sheet_w / 2.0 + 0.01,
        "{r}"
    );

    // Ornements et stickers par leur identifiant.
    let d = c.json("list_decor", json!({}));
    let ornement = d["ornaments"][0]["ornament"].as_str().unwrap().to_string();
    let sticker = d["stickers"][0]["sticker"].as_str().unwrap().to_string();
    assert!(d["stickers"].as_array().unwrap().len() > 50);
    let par_theme = c.json(
        "list_decor",
        json!({"kind": "stickers", "theme": "mariage"}),
    );
    assert!(
        par_theme["stickers"].as_array().unwrap().len() < d["stickers"].as_array().unwrap().len()
    );
    assert!(par_theme["ornaments"].as_array().unwrap().is_empty());
    let r = c.json(
        "add_ornament",
        avec(
            &album,
            json!({"spread": p, "ornament": ornement, "width": 30.0, "x": 100.0, "y": 150.0}),
        ),
    );
    assert_eq!(r["object"], 2);
    assert_eq!(r["box"]["w"], 30.0);
    assert_eq!(
        (
            r["box"]["x"].as_f64().unwrap(),
            r["box"]["y"].as_f64().unwrap()
        ),
        (100.0, 150.0)
    );
    let r = c.json(
        "add_sticker",
        avec(
            &album,
            json!({"spread": p, "sticker": sticker, "width": 25.0}),
        ),
    );
    assert_eq!(r["object"], 3);
    assert_eq!(r["box"]["w"], 25.0);
    let o = objet_lu(&mut c, &album, p, 3);
    assert_eq!(o["kind"], "sticker");
    assert_eq!(o["id"], json!(sticker));
    let e = c
        .outil(
            "add_sticker",
            avec(&album, json!({"spread": p, "sticker": "licorne_geante"})),
        )
        .unwrap_err();
    assert!(
        e.contains("unknown_sticker") && e.contains("list_decor"),
        "{e}"
    );
    let e = c
        .outil(
            "add_ornament",
            avec(&album, json!({"spread": p, "ornament": "nulle"})),
        )
        .unwrap_err();
    assert!(e.contains("unknown_ornament"), "{e}");
    let e = c
        .outil(
            "update_object",
            avec(&album, json!({"spread": p, "object": 3, "text": "x"})),
        )
        .unwrap_err();
    assert!(e.contains("not_a_text_block"), "{e}");

    // duplicate, copy, remove.
    let r = c.json(
        "duplicate_object",
        avec(&album, json!({"spread": p, "object": 1})),
    );
    assert_eq!(r["object"], 4);
    let ailleurs = planche_a(&lire_album(&album), 1);
    let r = c.json(
        "copy_object_to_spread",
        avec(
            &album,
            json!({"from_spread": p, "object": 1, "to_spread": ailleurs}),
        ),
    );
    assert_eq!(r["spread"], json!(ailleurs));
    assert_eq!(lire_album(&album).spreads[ailleurs - 1].objets.len(), 1);
    let r = c.json(
        "remove_object",
        avec(&album, json!({"spread": p, "object": 4})),
    );
    assert_eq!(r["removed_object"], 4);
    let e = c
        .outil(
            "remove_object",
            avec(&album, json!({"spread": p, "object": 9})),
        )
        .unwrap_err();
    assert!(
        e.contains("object_out_of_range") && e.contains("1 to 3"),
        "{e}"
    );

    // La page de gauche de la planche 1 est collée dans la couverture chez
    // Peecho (le profil du prévol), pas chez Lulu.
    let e = c
        .outil(
            "add_text_block",
            avec(&album, json!({"spread": 1, "page": "left"})),
        )
        .unwrap_err();
    assert!(e.contains("glued_page"), "{e}");
    c.json(
        "add_text_block",
        avec(
            &album,
            json!({"spread": 1, "page": "left", "printer": "lulu"}),
        ),
    );
    let e = c
        .outil(
            "add_text_block",
            avec(&album, json!({"spread": 1, "printer": "inconnue"})),
        )
        .unwrap_err();
    assert!(e.contains("unknown_printer_profile"), "{e}");
}

#[test]
fn apply_edits_est_tout_ou_rien_avec_un_seul_instantane() {
    let (racine, album) = racine_avec_album("lot");
    let mut c = Client::lancer(&[&racine]);
    let a0 = lire_album(&album);
    let p = planche_a(&a0, 2);
    let q = planche_a(&a0, 1);

    let r = c.json(
        "apply_edits",
        avec(&album, json!({"operations": [
            {"op": "rename_album", "title": "Lot"},
            {"op": "swap_photos", "spread": p, "slot_a": 1, "slot_b": 2},
            {"op": "set_chapter_title", "spread": q, "text": "Le matin"},
            {"op": "add_text_block", "spread": p, "text": "Légende", "x": 10, "y": 10, "w": 50, "h": 20},
        ]})),
    );
    assert_eq!(r["applied"], 4);
    assert_eq!(r["operations"].as_array().unwrap().len(), 4);
    assert_eq!(r["operations"][3]["object"], 1);
    assert_eq!(r["operations"][0]["op"], "rename_album");
    let a = lire_album(&album);
    assert_eq!(
        (a.title.as_str(), a.spreads[q - 1].caption.as_deref()),
        ("Lot", Some("Le matin"))
    );
    let h = c.json("history", avec(&album, json!({})));
    assert_eq!(
        h["undo"].as_array().unwrap().len(),
        1,
        "un seul instantané : {h}"
    );
    assert_eq!(h["undo"][0]["tool"], "apply_edits");

    // Une opération fausse au milieu : rien ne change sur le disque.
    let avant = std::fs::read(album.join("album.json")).unwrap();
    let e = c
        .outil(
            "apply_edits",
            avec(
                &album,
                json!({"operations": [
                    {"op": "rename_album", "title": "Jamais"},
                    {"op": "swap_photos", "spread": p, "slot_a": 1, "slot_b": 99},
                    {"op": "set_chapter_title", "spread": q, "text": "Jamais non plus"},
                ]}),
            ),
        )
        .unwrap_err();
    assert!(e.contains("slot_out_of_range"), "{e}");
    assert!(
        e.contains("\"operation\": 2") && e.contains("\"op\": \"swap_photos\""),
        "{e}"
    );
    assert_eq!(std::fs::read(album.join("album.json")).unwrap(), avant);
    let h = c.json("history", avec(&album, json!({})));
    assert_eq!(
        h["undo"].as_array().unwrap().len(),
        1,
        "aucun instantané de plus"
    );

    // Les numéros sont ceux du moment : après une insertion, la planche suivante a bougé.
    c.json(
        "apply_edits",
        avec(
            &album,
            json!({"operations": [
                {"op": "insert_spread", "after": 0, "kind": "text"},
                {"op": "set_page_text", "spread": 1, "text": "Dédicace"},
            ]}),
        ),
    );
    assert_eq!(
        lire_album(&album).spreads[0].text.as_deref(),
        Some("Dédicace")
    );

    // Un nom d'opération inconnu, un champ inconnu, une liste vide : refusés avant d'écrire.
    for mauvais in [
        json!([{"op": "fait_le_cafe"}]),
        json!([{"op": "rename_album", "title": "x", "titel": "y"}]),
        json!([]),
    ] {
        assert!(c
            .outil("apply_edits", avec(&album, json!({"operations": mauvais})))
            .is_err());
    }

    // Un seul undo défait tout le lot.
    c.json("undo", avec(&album, json!({})));
    assert!(lire_album(&album).spreads[0].text.is_none());
    c.json("undo", avec(&album, json!({})));
    assert_eq!(
        serde_json::to_value(lire_album(&album)).unwrap(),
        serde_json::to_value(&a0).unwrap()
    );
}

#[test]
fn undo_redo_et_history() {
    let (racine, album) = racine_avec_album("histoire");
    let mut c = Client::lancer(&[&racine]);
    let a0 = lire_album(&album);

    assert!(c
        .outil("redo", avec(&album, json!({})))
        .unwrap_err()
        .contains("nothing_to_redo"));
    c.json("rename_album", avec(&album, json!({"title": "Un"})));
    c.json("rename_album", avec(&album, json!({"title": "Deux"})));
    let h = c.json("history", avec(&album, json!({})));
    let pile = h["undo"].as_array().unwrap();
    assert_eq!(pile.len(), 2);
    assert!(
        pile[0]["id"].as_u64() > pile[1]["id"].as_u64(),
        "le plus récent d'abord"
    );
    assert!(
        pile[0]["at"].as_str().unwrap().contains('T'),
        "horodaté : {h}"
    );
    assert_eq!(pile[0]["tool"], "rename_album");
    assert!(pile[0]["summary"].as_str().unwrap().contains("Deux"));
    assert!(h["redo"].as_array().unwrap().is_empty());

    let r = c.json("undo", avec(&album, json!({})));
    assert_eq!(r["undone"]["tool"], "rename_album");
    assert_eq!(lire_album(&album).title, "Un");
    assert_eq!(
        (r["can_undo"].as_u64(), r["can_redo"].as_u64()),
        (Some(1), Some(1))
    );
    c.json("redo", avec(&album, json!({})));
    assert_eq!(lire_album(&album).title, "Deux");
    c.json("undo", avec(&album, json!({})));
    c.json("undo", avec(&album, json!({})));
    assert_eq!(lire_album(&album).title, a0.title);
    let h = c.json("history", avec(&album, json!({})));
    assert_eq!(h["redo"].as_array().unwrap().len(), 2);
    c.json("redo", avec(&album, json!({})));
    c.json("redo", avec(&album, json!({})));
    assert_eq!(lire_album(&album).title, "Deux");

    // Une écriture neuve invalide le redo.
    c.json("undo", avec(&album, json!({})));
    c.json("rename_album", avec(&album, json!({"title": "Trois"})));
    let h = c.json("history", avec(&album, json!({})));
    assert!(h["redo"].as_array().unwrap().is_empty(), "{h}");
    assert!(c
        .outil("redo", avec(&album, json!({})))
        .unwrap_err()
        .contains("nothing_to_redo"));
    assert_eq!(lire_album(&album).title, "Trois");
}

#[test]
fn un_album_se_designe_par_son_nom_de_dossier_et_l_ambiguite_se_refuse() {
    let r1 = temp("amb-1");
    let r2 = temp("amb-2");
    copier(modele(), &r1.join("corse"));
    copier(modele(), &r2.join("corse"));
    copier(modele(), &r2.join("autre"));
    let mut c = Client::lancer(&[&r1, &r2]);

    // Un nom sans ambiguïté suffit.
    let lu = c.json("read_album", json!({"album": "autre"}));
    assert_eq!(lu["folder"], "autre");
    assert_eq!(lu["path"], chemin(&r2.join("autre")));
    // Deux albums du même nom : refus explicite, avec les chemins.
    let e = c
        .outil("read_album", json!({"album": "corse"}))
        .unwrap_err();
    assert!(e.contains("album_ambiguous"), "{e}");
    // Lu comme JSON : sous Windows, les antislashs du chemin sont doublés dans le texte.
    let v: Value = serde_json::from_str(&e).unwrap_or_else(|_| panic!("{e}"));
    let candidats: Vec<&str> = v["error"]["candidates"]
        .as_array()
        .unwrap_or_else(|| panic!("{e}"))
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert!(
        candidats.contains(&chemin(&r1.join("corse")).as_str())
            && candidats.contains(&chemin(&r2.join("corse")).as_str()),
        "{e}"
    );
    let e = c
        .outil("rename_album", json!({"album": "corse", "title": "x"}))
        .unwrap_err();
    assert!(e.contains("album_ambiguous"), "{e}");
    assert_ne!(lire_album(&r1.join("corse")).title, "x");
    // Le chemin lève le doute.
    c.json(
        "rename_album",
        json!({"album": chemin(&r2.join("corse")), "title": "x"}),
    );
    assert_eq!(lire_album(&r2.join("corse")).title, "x");
    // Absent : un code et un chemin vers la solution.
    let e = c
        .outil("read_album", json!({"album": "nulle"}))
        .unwrap_err();
    assert!(
        e.contains("album_not_found") && e.contains("list_albums"),
        "{e}"
    );
    // La liste les donne tous.
    let liste = c.json("list_albums", json!({}));
    assert_eq!(liste["albums"].as_array().unwrap().len(), 3);
}

#[test]
fn les_erreurs_ont_un_code_stable_et_disent_quoi_corriger() {
    let (racine, album) = racine_avec_album("erreurs");
    let mut c = Client::lancer(&[&racine]);
    let e = c
        .outil(
            "remove_photo",
            avec(&album, json!({"spread": 0, "slot": 1})),
        )
        .unwrap_err();
    let v: Value = serde_json::from_str(&e).expect("l'erreur est du JSON");
    assert_eq!(v["error"]["code"], "spread_out_of_range");
    assert!(
        v["error"]["message"]
            .as_str()
            .unwrap()
            .contains("read_album"),
        "{e}"
    );
    let e = c
        .outil(
            "set_background",
            avec(&album, json!({"target": "mur", "color": "none"})),
        )
        .unwrap_err();
    assert!(
        e.contains("invalid_argument") && e.contains("page, all_pages or cover"),
        "{e}"
    );
    let e = c
        .outil("preflight", avec(&album, json!({"profile": "lulu2"})))
        .unwrap_err();
    assert!(
        e.contains("unknown_printer_profile") && e.contains("peecho"),
        "{e}"
    );
    // Un argument inconnu ou manquant est refusé par le protocole, avec son nom.
    let e = c
        .outil(
            "remove_photo",
            avec(&album, json!({"spread": 2, "slott": 1})),
        )
        .unwrap_err();
    assert!(e.contains("slott") || e.contains("slot"), "{e}");
}

#[test]
fn le_schema_de_chaque_outil_est_un_objet_et_les_descriptions_sont_courtes() {
    let racine = temp("schema");
    let mut c = Client::lancer(&[&racine]);
    let r = c.requete("tools/list", json!({}));
    let outils = r["result"]["tools"].as_array().unwrap();
    assert_eq!(outils.len(), OUTILS.len());
    let mut taille = 0usize;
    for t in outils {
        let nom = t["name"].as_str().unwrap();
        assert_eq!(t["inputSchema"]["type"], "object", "{nom}");
        let d = t["description"].as_str().unwrap();
        assert!(
            d.len() < 600,
            "{nom} : description trop longue ({} octets)",
            d.len()
        );
        taille += t.to_string().len();
        // Les outils à album le demandent.
        if !["list_albums", "list_decor", "compose_album"].contains(&nom) {
            assert!(
                t["inputSchema"]["properties"]["album"].is_object(),
                "{nom} : {t}"
            );
        }
    }
    eprintln!("tools/list : {taille} octets pour {} outils", outils.len());
}

#[test]
fn le_prompt_de_composition_et_la_ressource_des_conventions() {
    let racine = temp("prompt");
    let mut c = Client::lancer(&[&racine]);
    let liste = c.requete("prompts/list", json!({}));
    let noms: Vec<&str> = liste["result"]["prompts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["name"].as_str().unwrap())
        .collect();
    assert_eq!(noms, vec!["compose_and_review"], "{liste}");
    let p = c.requete(
        "prompts/get",
        json!({"name": "compose_and_review", "arguments": {"photos": "/tmp/vacances", "title": "Été"}}),
    );
    let texte = p["result"]["messages"][0]["content"]["text"]
        .as_str()
        .unwrap();
    assert!(
        texte.contains("/tmp/vacances") && texte.contains("view_spread"),
        "{p}"
    );
    assert!(
        texte.contains("apply_edits") && texte.contains("preflight"),
        "{p}"
    );

    let res = c.requete("resources/list", json!({}));
    assert_eq!(
        res["result"]["resources"][0]["uri"], "booklibre://docs/conventions",
        "{res}"
    );
    let doc = c.requete(
        "resources/read",
        json!({"uri": "booklibre://docs/conventions"}),
    );
    let t = doc["result"]["contents"][0]["text"].as_str().unwrap();
    assert!(t.contains("top-left") && t.contains("apply_edits"), "{doc}");
    let inconnue = c.requete("resources/read", json!({"uri": "booklibre://autre"}));
    assert!(inconnue.get("error").is_some(), "{inconnue}");
}

// ---------------------------------------------------------------------------
// V2-s4 : le vrai rendu
// ---------------------------------------------------------------------------

/// Le PNG d'un appel de `view_spread` ou `view_cover`, décodé, et son texte.
fn image_de(contenu: &[Value]) -> (booklibre_core::image::RgbImage, String) {
    let b64 = contenu
        .iter()
        .find(|b| b["type"] == "image")
        .expect("un bloc image")["data"]
        .as_str()
        .unwrap();
    let octets = base64::engine::general_purpose::STANDARD
        .decode(b64)
        .unwrap();
    let img = booklibre_core::image::load_from_memory(&octets)
        .expect("un PNG")
        .to_rgb8();
    let texte = contenu
        .iter()
        .find_map(|b| b["text"].as_str())
        .unwrap_or("")
        .to_string();
    (img, texte)
}

/// La part de pixels non blancs d'une image, en pour cent.
fn encre(img: &booklibre_core::image::RgbImage) -> f64 {
    let n = img
        .pixels()
        .filter(|p| p.0.iter().any(|c| *c < 250))
        .count();
    100.0 * n as f64 / (img.width() * img.height()) as f64
}

/// Un album composé de photos fabriquées, avec une page de texte en planche 1.
fn album_a_rendre(nom: &str) -> (PathBuf, PathBuf) {
    let racine = temp(nom);
    let photos = temp(&format!("{nom}-photos"));
    fabriquer_photos(&photos, 12);
    let mut c = Client::lancer(&[&racine]);
    let r = c.json(
        "compose_album",
        json!({"photos": chemin(&photos), "title": "Motifs", "spreads": 3}),
    );
    let album = PathBuf::from(r["album"].as_str().unwrap());
    (racine, album)
}

#[test]
fn le_vrai_rendu_d_une_planche_porte_les_photos_le_texte_et_le_zoom() {
    let (racine, album) = album_a_rendre("rendu-reel");
    let mut c = Client::lancer(&[&racine]);
    let a = lire_album(&album);
    let photos = planche_a_photos(&a);

    // Une page de texte en tête, avec un texte connu, à la planche 1.
    c.json(
        "insert_spread",
        avec(&album, json!({"after": 0, "kind": "text"})),
    );
    c.json(
        "set_page_text",
        avec(&album, json!({"spread": 1, "text": "HELLO WORLD"})),
    );
    let lue = c.json("read_spread", avec(&album, json!({"spread": 1})));
    let feuille = &lue["sheet"];
    let (fw, fh) = (
        feuille["w"].as_f64().unwrap(),
        feuille["h"].as_f64().unwrap(),
    );

    // Planche entière : 1600 px de large, le bon rapport, de l'encre, annoncée réelle.
    let vue = c
        .outil("view_spread", avec(&album, json!({"spread": 1})))
        .unwrap();
    let (img, texte) = image_de(&vue);
    assert_eq!(img.width(), 1600);
    assert_eq!(img.height(), (1600.0 * fh / fw).round() as u32);
    assert!(texte.starts_with("REAL RENDER"), "{texte}");
    assert!(texte.contains("Rendered"), "{texte}");
    assert!(encre(&img) > 0.01, "la page de texte porte du texte");

    // Le texte connu : de l'encre dans la page de droite (le texte s'y pose),
    // aucune dans un coin de fond perdu.
    let droite = &feuille["right_page_content"];
    let mut zone = |x: f64, y: f64, w: f64, h: f64| {
        let v = c
            .outil(
                "view_spread",
                avec(
                    &album,
                    json!({"spread": 1, "zoom": {"x": x, "y": y, "w": w, "h": h}}),
                ),
            )
            .unwrap();
        image_de(&v)
    };
    let (dx, dy, dw, dh) = (
        droite["x"].as_f64().unwrap(),
        droite["y"].as_f64().unwrap(),
        droite["w"].as_f64().unwrap(),
        droite["h"].as_f64().unwrap(),
    );
    let (page, t_page) = zone(dx, dy, dw, dh);
    assert!(
        encre(&page) > 0.05,
        "le texte se lit dans la page : {}",
        encre(&page)
    );
    assert_eq!(page.width().max(page.height()), 2000, "{t_page}");
    assert!(t_page.contains("300 dpi"), "{t_page}");
    let (coin, _) = zone(0.0, 0.0, 8.0, 8.0);
    assert_eq!(encre(&coin), 0.0, "le coin de la feuille est blanc");
    // Hors feuille : un refus qui dit la feuille.
    let e = c
        .outil(
            "view_spread",
            avec(
                &album,
                json!({"spread": 1, "zoom": {"x": fw + 50.0, "y": 0, "w": 10, "h": 10}}),
            ),
        )
        .unwrap_err();
    assert!(
        e.contains("render_error") && e.contains("outside the sheet"),
        "{e}"
    );
    let e = c
        .outil(
            "view_spread",
            avec(
                &album,
                json!({"spread": 1, "zoom": {"x": 0, "y": 0, "w": -1, "h": 10}}),
            ),
        )
        .unwrap_err();
    assert!(e.contains("invalid_argument") && e.contains("zoom"), "{e}");

    // Une planche de photos : beaucoup plus d'encre qu'une page de texte, et
    // la maquette reste disponible, dite maquette.
    let p = photos + 1; // la planche de photos a glissé d'un rang
    let (img_p, _) = image_de(
        &c.outil("view_spread", avec(&album, json!({"spread": p})))
            .unwrap(),
    );
    assert!(encre(&img_p) > 30.0, "{}", encre(&img_p));
    let maq = c
        .outil(
            "view_spread",
            avec(&album, json!({"spread": p, "mode": "mockup"})),
        )
        .unwrap();
    let (img_m, t_m) = image_de(&maq);
    assert!(t_m.starts_with("MOCKUP"), "{t_m}");
    assert!(encre(&img_m) > 1.0);
    let e = c
        .outil(
            "view_spread",
            avec(
                &album,
                json!({"spread": p, "mode": "mockup", "zoom": {"x": 0, "y": 0, "w": 50, "h": 50}}),
            ),
        )
        .unwrap_err();
    assert!(e.contains("zoom") && e.contains("real render"), "{e}");
    let e = c
        .outil(
            "view_spread",
            avec(&album, json!({"spread": p, "mode": "x"})),
        )
        .unwrap_err();
    assert!(e.contains("mode"), "{e}");
}

#[test]
fn le_rendu_se_garde_par_empreinte_et_se_refait_apres_une_edition() {
    let (racine, album) = album_a_rendre("rendu-cache");
    let mut c = Client::lancer(&[&racine]);
    let p = planche_a_photos(&lire_album(&album));
    let texte = |c: &mut Client| {
        image_de(
            &c.outil("view_spread", avec(&album, json!({"spread": p})))
                .unwrap(),
        )
        .1
    };
    assert!(texte(&mut c).contains("Rendered"));
    assert!(texte(&mut c).contains("From the cache"));
    let cache = album.join(".booklibre-mcp").join("cache");
    assert_eq!(std::fs::read_dir(&cache).unwrap().count(), 1);
    // Une édition change l'empreinte : on refait, et l'ancien PDF est purgé.
    c.json(
        "set_chapter_title",
        avec(&album, json!({"spread": p, "text": "Calvi"})),
    );
    assert!(texte(&mut c).contains("Rendered"));
    assert_eq!(std::fs::read_dir(&cache).unwrap().count(), 1);
    // Une planche voisine : un second PDF sous la même empreinte.
    c.outil(
        "view_spread",
        avec(
            &album,
            json!({"spread": p, "zoom": {"x": 0, "y": 0, "w": 40, "h": 40}}),
        ),
    )
    .unwrap();
    assert_eq!(std::fs::read_dir(&cache).unwrap().count(), 2);
}

/// Le PDF laissé par un autre moteur (ici le nom d'avant, sans moteur) ne
/// ressort pas : il est purgé et la planche se redessine.
#[test]
fn le_rendu_d_un_autre_moteur_ne_ressort_pas_du_cache() {
    let (racine, album) = album_a_rendre("rendu-cache-moteur");
    let mut c = Client::lancer(&[&racine]);
    let p = planche_a_photos(&lire_album(&album));
    let args = || avec(&album, json!({"spread": p}));
    c.outil("view_spread", args()).unwrap();
    let cache = album.join(".booklibre-mcp").join("cache");
    let fichier = std::fs::read_dir(&cache).unwrap().next().unwrap().unwrap();
    let nom = fichier.file_name().into_string().unwrap();
    let (empreinte, reste) = nom
        .split_once(concat!("-", env!("CARGO_PKG_VERSION"), "-"))
        .expect("le nom porte le moteur");
    let (_, suite) = reste.split_once('-').unwrap();
    let ancien = cache.join(format!("{empreinte}-{suite}"));
    std::fs::rename(fichier.path(), &ancien).unwrap();
    let vue = image_de(&c.outil("view_spread", args()).unwrap()).1;
    assert!(vue.contains("Rendered"), "{vue}");
    assert!(!ancien.exists());
}

/// Un serveur dont le binaire est remplacé pendant qu'il tourne dessine
/// toujours avec l'ancien moteur : il ne signe pas ses PDF du nouveau.
#[test]
fn le_rendu_garde_la_date_du_binaire_lance() {
    let (racine, album) = album_a_rendre("rendu-cache-remplace");
    let binaire = racine.join(format!("mcp-copie{}", std::env::consts::EXE_SUFFIX));
    std::fs::copy(env!("CARGO_BIN_EXE_booklibre-mcp"), &binaire).unwrap();
    let dater = |s: u64| {
        std::fs::File::options()
            .append(true)
            .open(&binaire)
            .and_then(|f| f.set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(s)))
    };
    dater(1_000_000_000).unwrap();
    let mut c = Client::lancer_binaire(&binaire, &[&racine]);
    // Windows et Linux refusent d'ouvrir en écriture un binaire qui tourne ;
    // on le remplace donc, comme `cargo install`.
    std::fs::rename(&binaire, racine.join("mcp-ancien")).unwrap();
    std::fs::copy(env!("CARGO_BIN_EXE_booklibre-mcp"), &binaire).unwrap();
    dater(1_100_000_000).unwrap();
    let p = planche_a_photos(&lire_album(&album));
    c.outil("view_spread", avec(&album, json!({"spread": p})))
        .unwrap();
    let cache = album.join(".booklibre-mcp").join("cache");
    let fichier = std::fs::read_dir(&cache).unwrap().next().unwrap().unwrap();
    let nom = fichier.file_name().into_string().unwrap();
    assert!(nom.contains("-1000000000-"), "{nom}");
}

#[test]
fn la_couverture_se_regarde_et_son_encre_se_mesure() {
    let (racine, album) = album_a_rendre("rendu-couv");
    let mut c = Client::lancer(&[&racine]);

    // Une couverture à photo : de l'encre, pas d'avertissement.
    let (img, texte) = image_de(
        &c.outil("view_cover", json!({"album": chemin(&album)}))
            .unwrap(),
    );
    assert_eq!(img.width(), 1600);
    assert!(
        img.width() > img.height(),
        "la feuille est à plat, plus large que haute"
    );
    assert!(texte.starts_with("REAL RENDER"), "{texte}");
    assert!(!texte.contains("cover_nearly_blank"), "{texte}");
    assert!(encre(&img) > 5.0, "{}", encre(&img));
    let ex = c.json("export_pdf", json!({"album": chemin(&album)}));
    assert!(ex["cover_ink_percent"].as_f64().unwrap() > 5.0, "{ex}");
    assert_eq!(ex["warnings"], json!([]), "{ex}");

    // Une couverture vidée : ni photo, ni fond, ni titre.
    let mut a = lire_album(&album);
    let cov = a.cover.get_or_insert_with(Default::default);
    cov.photo = None;
    cov.fond = None;
    cov.title = String::new();
    cov.subtitle = String::new();
    cov.back_text = String::new();
    a.title = String::new();
    std::fs::write(album.join("album.json"), serde_json::to_string(&a).unwrap()).unwrap();
    let (img, texte) = image_de(
        &c.outil("view_cover", json!({"album": chemin(&album)}))
            .unwrap(),
    );
    assert!(encre(&img) < 1.0, "{}", encre(&img));
    assert!(texte.contains("cover_nearly_blank"), "{texte}");
    let ex = c.json("export_pdf", json!({"album": chemin(&album)}));
    assert!(ex["cover_ink_percent"].as_f64().unwrap() < 1.0, "{ex}");
    assert_eq!(ex["warnings"][0]["code"], "cover_nearly_blank", "{ex}");
}

#[test]
fn la_reserve_voit_une_photo_retiree_a_la_main_sans_vignettes() {
    let (racine, album) = racine_avec_album("reserve-origine");
    assert!(!album.join("thumbs.json").exists());
    assert!(album.join("album.origin.json").is_file());
    let mut c = Client::lancer(&[&racine]);
    let a = lire_album(&album);
    let p = planche_a(&a, 4);
    let retiree = a.spreads[p - 1].slots[0].src.clone();
    c.json(
        "remove_photo",
        avec(&album, json!({"spread": p, "slot": 1})),
    );
    let r = c.json("list_reserve", json!({"album": chemin(&album)}));
    let trouvee = r["photos"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["src"] == json!(retiree))
        .unwrap_or_else(|| panic!("la photo retirée manque : {r}"));
    assert_eq!(trouvee["reason"], "removed_by_hand", "{r}");
    // Et elle se repose depuis cette réserve.
    c.json(
        "add_photo",
        avec(&album, json!({"spread": p, "src": retiree})),
    );
}

// ---------------------------------------------------------------------------
// V2-s5 : écritures concurrentes, échec sans trace, valeurs bornées
// ---------------------------------------------------------------------------

#[test]
fn dix_ecritures_en_parallele_ne_perdent_aucun_ok() {
    let (racine, album) = racine_avec_album("parallele");
    let mut c = Client::lancer(&[&racine]);
    let p = planche_a(&lire_album(&album), 2);
    let appels: Vec<(&str, Value)> = (0..10)
        .map(|k| {
            (
                "add_text_block",
                avec(
                    &album,
                    json!({"spread": p, "text": format!("Bloc {k}"), "x": 10 + k, "y": 10, "w": 40, "h": 10}),
                ),
            )
        })
        .collect();
    let rs = c.en_parallele(appels);
    let oks = rs.iter().filter(|r| r.is_ok()).count();
    let a = lire_album(&album);
    assert_eq!(
        a.spreads[p - 1].objets.len(),
        oks,
        "chaque « ok » est sur le disque : {rs:?}"
    );
    assert_eq!(oks, 10, "tous passent l'un après l'autre : {rs:?}");
    let h = c.json("history", avec(&album, json!({})));
    assert_eq!(h["undo"].as_array().unwrap().len(), 10, "{h}");
    // Les dix numéros d'objet sont distincts.
    let mut n: Vec<u64> = rs
        .iter()
        .map(|r| r.as_ref().unwrap()["object"].as_u64().unwrap())
        .collect();
    n.sort();
    assert_eq!(n, (1..=10).collect::<Vec<u64>>());
}

#[test]
fn deux_processus_se_serialisent_par_le_verrou_de_fichier() {
    let (racine, album) = racine_avec_album("deux-processus");
    let p = planche_a(&lire_album(&album), 2);
    let mut a = Client::lancer(&[&racine]);
    let mut b = Client::lancer(&[&racine]);
    // Les deux serveurs écrivent en même temps : un ok est un objet sur le disque.
    let appels = |k: i64| -> Vec<(&'static str, Value)> {
        (0..5)
            .map(|j| {
                (
                    "add_text_block",
                    avec(
                        &album,
                        json!({"spread": p, "text": "x", "x": 10 + j, "y": 10 + k, "w": 40, "h": 10}),
                    ),
                )
            })
            .collect()
    };
    let (ta, tb) = (appels(0), appels(20));
    let (ra, rb) = std::thread::scope(|s| {
        let ha = s.spawn(|| a.en_parallele(ta));
        let hb = s.spawn(|| b.en_parallele(tb));
        (ha.join().unwrap(), hb.join().unwrap())
    });
    let oks = ra.iter().chain(rb.iter()).filter(|r| r.is_ok()).count();
    assert_eq!(lire_album(&album).spreads[p - 1].objets.len(), oks);
    assert_eq!(oks, 10, "{ra:?} {rb:?}");
}

/// Un album du schéma 3, comme une ancienne version l'a laissé.
fn vieillir(album: &Path) {
    let f = album.join("album.json");
    let mut v: Value = serde_json::from_str(&std::fs::read_to_string(&f).unwrap()).unwrap();
    v["version"] = json!(3);
    std::fs::write(&f, serde_json::to_string_pretty(&v).unwrap()).unwrap();
}

#[test]
fn un_geste_qui_echoue_ne_migre_ni_n_ecrit_rien_et_une_ecriture_dit_sa_migration() {
    let (racine, album) = racine_avec_album("migration");
    vieillir(&album);
    let mut c = Client::lancer(&[&racine]);
    let p = planche_a(&lire_album(&album), 2);
    let avant = std::fs::read(album.join("album.json")).unwrap();

    // Un lot dont la deuxième opération échoue.
    let e = c
        .outil(
            "apply_edits",
            avec(
                &album,
                json!({"operations": [
                    {"op": "rename_album", "title": "Jamais"},
                    {"op": "swap_photos", "spread": p, "slot_a": 1, "slot_b": 99},
                ]}),
            ),
        )
        .unwrap_err();
    assert!(e.contains("slot_out_of_range"), "{e}");
    // Un outil seul qui échoue.
    let e = c
        .outil(
            "swap_photos",
            avec(&album, json!({"spread": p, "slot_a": 1, "slot_b": 99})),
        )
        .unwrap_err();
    assert!(e.contains("slot_out_of_range"), "{e}");
    assert_eq!(
        std::fs::read(album.join("album.json")).unwrap(),
        avant,
        "ni migration ni écriture"
    );
    assert!(!album.join("album.json.bak").exists());
    let h = c.json("history", avec(&album, json!({})));
    assert!(h["undo"].as_array().unwrap().is_empty(), "{h}");

    // Un geste qui ne change rien n'écrit rien non plus.
    let r = c.json(
        "rename_album",
        avec(&album, json!({"title": lire_album(&album).title})),
    );
    assert_eq!(r["changed"], false, "{r}");
    assert_eq!(std::fs::read(album.join("album.json")).unwrap(), avant);

    // Une écriture qui réussit migre, et le dit.
    let r = c.json("rename_album", avec(&album, json!({"title": "Neuf"})));
    assert_eq!(r["migrated_from_schema"], 3, "{r}");
    assert_eq!(lire_album(&album).version, booklibre_core::model::SCHEMA);
    // Une fois migré, il ne se redit plus.
    let r = c.json("rename_album", avec(&album, json!({"title": "Encore"})));
    assert!(r.get("migrated_from_schema").is_none(), "{r}");
    // L'instantané garde l'album tel qu'il était : undo rend le schéma ancien.
    c.json("undo", avec(&album, json!({})));
    c.json("undo", avec(&album, json!({})));
    assert_eq!(lire_album(&album).version, 3);
}

#[test]
fn les_valeurs_hors_bornes_se_refusent_avec_leurs_bornes() {
    let (racine, album) = racine_avec_album("bornes");
    let mut c = Client::lancer(&[&racine]);
    let p = planche_a(&lire_album(&album), 2);
    let bloc = |extra: Value| {
        let mut v = json!({"spread": p, "text": "t", "x": 10, "y": 10, "w": 40, "h": 10});
        for (k, x) in extra.as_object().unwrap() {
            v[k] = x.clone();
        }
        avec(&album, v)
    };
    for extra in [
        json!({"w": 1e9}),
        json!({"w": 0.2}),
        json!({"h": 5000}),
        json!({"x": 1e6}),
        json!({"y": -1e6}),
        json!({"size_pt": 1e6}),
    ] {
        let e = c.outil("add_text_block", bloc(extra.clone())).unwrap_err();
        assert!(e.contains("invalid_value"), "{extra} : {e}");
        assert!(e.contains("between") || e.contains("allowed"), "{e}");
    }
    // L'angle fini se normalise dans [-180, 180].
    let r = c.json("add_text_block", bloc(json!({"angle": 450})));
    assert_eq!(r["angle"].as_f64().unwrap(), 90.0, "{r}");
    let r = c.json("add_text_block", bloc(json!({"angle": -190})));
    assert_eq!(r["angle"].as_f64().unwrap(), 170.0, "{r}");
    // update_object et nudge_object sont bornés de même.
    let e = c
        .outil(
            "update_object",
            avec(&album, json!({"spread": p, "object": 1, "w": 1e9})),
        )
        .unwrap_err();
    assert!(e.contains("invalid_value"), "{e}");
    let e = c
        .outil(
            "nudge_object",
            avec(
                &album,
                json!({"spread": p, "object": 1, "dx": 1e9, "dy": 0}),
            ),
        )
        .unwrap_err();
    assert!(e.contains("invalid_value"), "{e}");
    // Une couleur s'écrit avec ou sans dièse.
    let r = c.json("add_text_block", bloc(json!({"color": "AABBCC"})));
    assert_eq!(r["spread"], p, "{r}");
    let r = c.json(
        "update_object",
        avec(
            &album,
            json!({"spread": p, "object": 1, "color": "#ABCDEF"}),
        ),
    );
    assert_eq!(r["object"], 1);
    let e = c
        .outil("add_text_block", bloc(json!({"color": "#12345"})))
        .unwrap_err();
    assert!(e.contains("invalid_color") && e.contains("rrggbb"), "{e}");
}

#[test]
fn l_encre_de_couverture_se_mesure_contre_le_fond_uni_et_dit_pourquoi_elle_sature() {
    let (racine, album) = album_a_rendre("encre-couv");
    let mut c = Client::lancer(&[&racine]);
    let mesure = |c: &mut Client| {
        let ex = c.json("export_pdf", json!({"album": chemin(&album)}));
        (
            ex["cover_ink_percent"].as_f64().unwrap(),
            ex["front_ink_percent"].as_f64().unwrap(),
            ex["back_ink_percent"].as_f64().unwrap(),
        )
    };
    let a = lire_album(&album);
    let photos: Vec<String> = a
        .spreads
        .iter()
        .flat_map(|s| s.slots.iter().map(|x| x.src.clone()))
        .collect();
    // Une photo pleine page sature la première de couverture, quelle qu'elle soit :
    // deux photos différentes donnent la même encre, et c'est une mesure juste.
    c.json(
        "set_cover",
        avec(&album, json!({"photo": photos[0], "back_text": ""})),
    );
    let (t1, f1, d1) = mesure(&mut c);
    c.json("set_cover", avec(&album, json!({"photo": photos[5]})));
    let (t2, f2, _) = mesure(&mut c);
    assert!(f1 > 90.0 && f2 > 90.0, "première pleine : {f1} {f2}");
    assert!((t1 - t2).abs() < 1.0 && (f1 - f2).abs() < 1.0, "{t1} {t2}");
    assert!(d1 < 5.0, "la quatrième est vide : {d1}");
    // Ce qui bouge, c'est le reste : un texte de quatrième se mesure.
    c.json(
        "set_cover",
        avec(
            &album,
            json!({"back_text": "Un long texte de quatrième. ".repeat(12)}),
        ),
    );
    let (t3, f3, d3) = mesure(&mut c);
    assert!(
        d3 > d1 + 0.5 && t3 > t1,
        "quatrième {d1} -> {d3}, total {t1} -> {t3}"
    );
    assert!((f3 - f1).abs() < 1.0);
    // Un fond de couleur sans rien dessus : encre nulle contre le fond, et pas
    // d'avertissement « presque vide » (la couleur est un choix).
    c.json(
        "set_cover",
        avec(
            &album,
            json!({"photo": "none", "back_text": "", "title": "", "subtitle": ""}),
        ),
    );
    c.json(
        "set_background",
        avec(&album, json!({"target": "cover", "color": "336699"})),
    );
    let ex = c.json("export_pdf", json!({"album": chemin(&album)}));
    assert!(ex["front_ink_percent"].as_f64().unwrap() < 2.0, "{ex}");
    assert_eq!(ex["warnings"], json!([]), "{ex}");
}

// ---------------------------------------------------------------------------
// V2-s5 : finitions pour l'IA
// ---------------------------------------------------------------------------

/// Le segment EXIF d'une date de prise de vue, collé après le SOI d'un JPEG.
fn dater_jpeg(fichier: &Path, jour: u32) {
    let octets = std::fs::read(fichier).unwrap();
    let date = format!("2019:06:{jour:02} 10:00:00\0");
    let mut tiff: Vec<u8> = b"MM\x00\x2a".to_vec();
    tiff.extend_from_slice(&8u32.to_be_bytes());
    // IFD0 : un pointeur vers l'IFD Exif.
    tiff.extend_from_slice(&1u16.to_be_bytes());
    tiff.extend_from_slice(&0x8769u16.to_be_bytes());
    tiff.extend_from_slice(&4u16.to_be_bytes());
    tiff.extend_from_slice(&1u32.to_be_bytes());
    tiff.extend_from_slice(&26u32.to_be_bytes());
    tiff.extend_from_slice(&0u32.to_be_bytes());
    // IFD Exif : DateTimeOriginal.
    tiff.extend_from_slice(&1u16.to_be_bytes());
    tiff.extend_from_slice(&0x9003u16.to_be_bytes());
    tiff.extend_from_slice(&2u16.to_be_bytes());
    tiff.extend_from_slice(&(date.len() as u32).to_be_bytes());
    tiff.extend_from_slice(&44u32.to_be_bytes());
    tiff.extend_from_slice(&0u32.to_be_bytes());
    tiff.extend_from_slice(date.as_bytes());
    let mut seg = vec![0xFF, 0xE1];
    seg.extend_from_slice(&((2 + 6 + tiff.len()) as u16).to_be_bytes());
    seg.extend_from_slice(b"Exif\0\0");
    seg.extend_from_slice(&tiff);
    let mut out = vec![0xFF, 0xD8];
    out.extend_from_slice(&seg);
    out.extend_from_slice(&octets[2..]);
    std::fs::write(fichier, out).unwrap();
}

/// Un album de photos fabriquées, datées du 10 au 21 juin 2019 (une par jour).
fn album_date(nom: &str) -> (PathBuf, PathBuf) {
    let racine = temp(nom);
    let photos = temp(&format!("{nom}-photos"));
    fabriquer_photos(&photos, 12);
    for i in 0..12u32 {
        dater_jpeg(&photos.join(format!("photo-{i:02}.jpg")), 10 + i);
    }
    let mut c = Client::lancer(&[&racine]);
    let r = c.json(
        "compose_album",
        json!({"photos": chemin(&photos), "title": "Dates", "spreads": 3}),
    );
    (racine, PathBuf::from(r["album"].as_str().unwrap()))
}

#[test]
fn une_photo_trop_peu_definie_avertit_des_l_ecriture_et_read_spread_donne_le_ppi() {
    let (racine, album) = album_a_rendre("ppi");
    let mut c = Client::lancer(&[&racine]);
    let a = lire_album(&album);
    let p = planche_a_photos(&a);
    let lu = c.json("read_spread", avec(&album, json!({"spread": p})));
    let ppi = lu["slots"][0]["effective_ppi"]
        .as_u64()
        .expect("un ppi par case");
    assert!(ppi > 0, "{lu}");
    // Un zoom fort sur une case la fait passer sous 250.
    let r = c.json(
        "set_crop",
        avec(&album, json!({"spread": p, "slot": 1, "zoom": 4.0})),
    );
    let w = r["warnings"].as_array().expect("avertissements");
    let b = w
        .iter()
        .find(|x| x["code"] == "low_resolution")
        .expect("low_resolution");
    assert_eq!(b["slot"], 1);
    assert!(b["effective_ppi"].as_u64().unwrap() < 250, "{b}");
    assert_eq!(b["min_ppi"].as_f64().unwrap(), 250.0, "{b}");
    let lu = c.json("read_spread", avec(&album, json!({"spread": p})));
    assert!(
        lu["slots"][0]["effective_ppi"].as_u64().unwrap() < ppi,
        "{lu}"
    );
    // La couverture aussi.
    let src = lire_album(&album).spreads[p - 1].slots[0].src.clone();
    let r = c.json(
        "set_cover",
        avec(&album, json!({"photo": src, "zoom": 4.0})),
    );
    let w = r["warnings"]
        .as_array()
        .expect("avertissements de couverture");
    assert!(
        w.iter()
            .any(|x| x["code"] == "low_resolution" && x["slot"].is_null()),
        "{r}"
    );
    // Sans zoom, une photo bien définie n'avertit pas.
    let r = c.json(
        "set_crop",
        avec(&album, json!({"spread": p, "slot": 1, "zoom": 1.0})),
    );
    assert!(
        r.get("warnings")
            .is_none_or(|w| !w.to_string().contains("low_resolution")),
        "{r}"
    );
}

#[test]
fn read_spread_dit_la_place_d_une_photo_retrecie_et_set_crop_la_garde() {
    let (racine, album) = album_a_rendre("cadre");
    let mut c = Client::lancer(&[&racine]);
    let p = planche_a_photos(&lire_album(&album));
    let avant = c.json("read_spread", avec(&album, json!({"spread": p})));
    assert!(avant["slots"][0]["frame"].is_null(), "{avant}");
    let chemin = album.join("album.json");
    let mut v: Value = serde_json::from_slice(&std::fs::read(&chemin).unwrap()).unwrap();
    v["spreads"][p - 1]["slots"][0]["cadre"] = json!([0.25, 0.25, 0.5, 0.5]);
    std::fs::write(&chemin, v.to_string()).unwrap();
    c.json(
        "set_crop",
        avec(&album, json!({"spread": p, "slot": 1, "zoom": 1.5})),
    );
    let lu = c.json("read_spread", avec(&album, json!({"spread": p})));
    let case = &lu["slots"][0];
    assert_eq!(case["frame"], json!([0.25, 0.25, 0.5, 0.5]), "{lu}");
    let w = |v: &Value| v["slots"][0]["box"]["w"].as_f64().unwrap();
    assert!((w(&lu) - w(&avant) / 2.0).abs() < 0.1, "{lu}");
}

#[test]
fn set_photo_look_penche_borde_decoupe_et_rend_l_allure() {
    let (racine, album) = album_a_rendre("habit");
    let mut c = Client::lancer(&[&racine]);
    let p = planche_a_photos(&lire_album(&album));
    let lire = |c: &mut Client| {
        c.json("read_spread", avec(&album, json!({"spread": p})))["slots"][0].clone()
    };
    let depart = lire(&mut c);
    assert!(depart["look"].is_null(), "{depart}");
    let geste = |v: Value| {
        let mut a = json!({"spread": p, "slot": 1});
        a.as_object_mut()
            .unwrap()
            .extend(v.as_object().unwrap().clone());
        avec(&album, a)
    };
    c.json(
        "set_photo_look",
        geste(json!({"angle": -4, "border_mm": 3})),
    );
    // Un champ absent garde sa valeur.
    let r = c.json("set_photo_look", geste(json!({"shape": "arche"})));
    assert_eq!(r["shape"], "arche", "{r}");
    let lu = lire(&mut c);
    assert_eq!(
        lu["look"],
        json!({"angle": -4.0, "border_mm": 3.0, "shape": "arche"})
    );
    for (faux, dit) in [
        (json!({"angle": 60}), "angle: 60"),
        (json!({"border_mm": -1}), "border_mm: -1"),
        (json!({"shape": "etoile"}), "unknown_contour"),
        (json!({}), "reset=true alone"),
        (json!({"angle": 2, "reset": true}), "reset=true alone"),
    ] {
        let e = c.outil("set_photo_look", geste(faux)).unwrap_err();
        assert!(e.contains(dit), "{e}");
    }
    assert_eq!(lire(&mut c)["look"], lu["look"], "un refus n'écrit rien");
    c.json("set_photo_look", geste(json!({"shape": "none"})));
    assert!(lire(&mut c)["look"]["shape"].is_null());
    c.json("set_photo_look", geste(json!({"reset": true})));
    assert_eq!(lire(&mut c)["box"], depart["box"]);
    assert!(lire(&mut c)["look"].is_null());
}

#[test]
fn change_layout_avertit_d_une_page_vide_et_list_layouts_dit_les_pages() {
    let (racine, album) = racine_avec_album("pages-vides");
    let mut c = Client::lancer(&[&racine]);
    let a = lire_album(&album);
    let mut vu = false;
    'planches: for (i, s) in a.spreads.iter().enumerate() {
        if s.slots.is_empty() || s.caption.is_some() || !s.objets.is_empty() {
            continue;
        }
        let l = c.json(
            "list_layouts",
            avec(
                &album,
                json!({"spread": i + 1, "include_smaller": true, "limit": 200}),
            ),
        );
        for g in l["layouts"].as_array().unwrap() {
            let sans = g["pages_without_photo"].as_array().unwrap();
            assert_eq!(
                g["left_page_photos"].as_u64().unwrap() + g["right_page_photos"].as_u64().unwrap(),
                g["cells"].as_u64().unwrap(),
                "{g}"
            );
            if sans.is_empty() || g["layout"] == json!(s.template) {
                continue;
            }
            let r = c.json(
                "change_layout",
                avec(&album, json!({"spread": i + 1, "layout": g["layout"]})),
            );
            let vide = r["warnings"]
                .as_array()
                .and_then(|w| w.iter().find(|x| x["code"] == "empty_page"))
                .unwrap_or_else(|| panic!("empty_page attendu pour {g} : {r}"));
            assert_eq!(vide["page"], sans[0], "{r}");
            vu = true;
            break 'planches;
        }
    }
    assert!(vu, "aucune disposition à page vide trouvée dans la fixture");
    // Un gabarit qui porte des photos des deux côtés n'avertit pas.
    let (p, n) = a
        .spreads
        .iter()
        .enumerate()
        .find(|(_, s)| s.slots.len() == 2 && s.template == "duo")
        .map(|(i, s)| (i + 1, s.slots.len()))
        .unwrap_or((0, 0));
    if p > 0 {
        let r = c.json(
            "change_layout",
            avec(&album, json!({"spread": p, "layout": "duo"})),
        );
        assert!(
            r.get("warnings")
                .is_none_or(|w| !w.to_string().contains("empty_page")),
            "{n} {r}"
        );
    }
}

#[test]
fn les_gestes_de_planche_rendent_la_correspondance_des_numeros() {
    let (racine, album) = racine_avec_album("renumerotation");
    let mut c = Client::lancer(&[&racine]);
    let n = lire_album(&album).spreads.len();
    assert!(n >= 6);
    let paires = |r: &Value| -> Vec<(u64, Option<u64>)> {
        r["renumbered"]
            .as_array()
            .unwrap()
            .iter()
            .map(|x| (x["from"].as_u64().unwrap(), x["to"].as_u64()))
            .collect()
    };
    // 2 -> 4 : 2 devient 4, 3 et 4 reculent d'un rang.
    let r = c.json(
        "move_spread",
        avec(&album, json!({"from_spread": 2, "to_position": 4})),
    );
    assert_eq!(
        paires(&r),
        vec![(2, Some(4)), (3, Some(2)), (4, Some(3))],
        "{r}"
    );
    // 5 -> 3 : 5 devient 3, 3 et 4 avancent.
    let r = c.json(
        "move_spread",
        avec(&album, json!({"from_spread": 5, "to_position": 3})),
    );
    assert_eq!(
        paires(&r),
        vec![(3, Some(4)), (4, Some(5)), (5, Some(3))],
        "{r}"
    );
    // dupliquer 3 : tout ce qui suit avance d'un.
    let r = c.json("duplicate_spread", avec(&album, json!({"spread": 3})));
    let attendu: Vec<(u64, Option<u64>)> = (4..=n as u64).map(|k| (k, Some(k + 1))).collect();
    assert_eq!(paires(&r), attendu, "{r}");
    // retirer la copie (4) : la planche 4 part, ce qui suit recule.
    let r = c.json("remove_spread", avec(&album, json!({"spread": 4})));
    let mut attendu: Vec<(u64, Option<u64>)> = vec![(4, None)];
    attendu.extend((5..=n as u64 + 1).map(|k| (k, Some(k - 1))));
    assert_eq!(paires(&r), attendu, "{r}");
    // insérer après la 2 : la planche 3 et suivantes avancent.
    let r = c.json("insert_spread", avec(&album, json!({"after": 2})));
    assert_eq!(r["inserted_spread"], 3, "{r}");
    let attendu: Vec<(u64, Option<u64>)> = (3..=n as u64).map(|k| (k, Some(k + 1))).collect();
    assert_eq!(paires(&r), attendu, "{r}");
    // Un déplacement sur place ne renumérote rien.
    let r = c.json(
        "move_spread",
        avec(&album, json!({"from_spread": 3, "to_position": 3})),
    );
    assert!(r["renumbered"].as_array().unwrap().is_empty(), "{r}");
}

#[test]
fn l_historique_designe_le_prochain_undo_et_le_prochain_redo() {
    let (racine, album) = racine_avec_album("historique-ordre");
    let mut c = Client::lancer(&[&racine]);
    for t in ["Un", "Deux", "Trois"] {
        c.json("rename_album", avec(&album, json!({"title": t})));
    }
    let h = c.json("history", avec(&album, json!({})));
    assert!(h["next_redo"].is_null(), "{h}");
    assert!(
        h["next_undo"]["summary"]
            .as_str()
            .unwrap()
            .contains("Trois"),
        "{h}"
    );
    let pas = h["steps"].as_array().unwrap();
    assert_eq!(pas.len(), 3);
    assert!(pas.iter().all(|s| s["status"] == "applied"));
    assert!(pas[0]["summary"].as_str().unwrap().contains("Un"), "{h}");
    assert!(pas[2]["summary"].as_str().unwrap().contains("Trois"), "{h}");
    // Deux undo : « Trois » puis « Deux » sont défaits, « Deux » se refait en premier.
    c.json("undo", avec(&album, json!({})));
    c.json("undo", avec(&album, json!({})));
    let h = c.json("history", avec(&album, json!({})));
    assert!(
        h["next_undo"]["summary"].as_str().unwrap().contains("Un"),
        "{h}"
    );
    assert!(
        h["next_redo"]["summary"].as_str().unwrap().contains("Deux"),
        "{h}"
    );
    let etats: Vec<&str> = h["steps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["status"].as_str().unwrap())
        .collect();
    assert_eq!(etats, ["applied", "undone", "undone"], "{h}");
    let r = c.json("redo", avec(&album, json!({})));
    assert!(
        r["redone"]["summary"].as_str().unwrap().contains("Deux"),
        "{r}"
    );
}

#[test]
fn view_album_rend_une_planche_contact_numerotee_et_se_pagine() {
    let (racine, album) = racine_avec_album("view-album");
    let mut c = Client::lancer(&[&racine]);
    let n = lire_album(&album).spreads.len();
    let (img, texte) = image_de(
        &c.outil("view_album", json!({"album": chemin(&album)}))
            .unwrap(),
    );
    assert!(texte.starts_with("CONTACT SHEET"), "{texte}");
    assert!(texte.contains(&format!("of {n}")), "{texte}");
    assert!(
        img.width() >= 400 && img.height() >= 100,
        "{}x{}",
        img.width(),
        img.height()
    );
    assert!(encre(&img) > 5.0, "des planches y sont dessinées");
    // Une plage : moins de planches, donc une image plus petite.
    let (petite, texte) = image_de(
        &c.outil(
            "view_album",
            json!({"album": chemin(&album), "from": 2, "to": 3}),
        )
        .unwrap(),
    );
    assert!(texte.contains("spreads 2 to 3"), "{texte}");
    assert!(petite.width() < img.width() || petite.height() < img.height());
    let e = c
        .outil("view_album", json!({"album": chemin(&album), "page": 9}))
        .unwrap_err();
    assert!(e.contains("invalid_argument"), "{e}");
    let e = c
        .outil(
            "view_album",
            json!({"album": chemin(&album), "from": 4, "to": 2}),
        )
        .unwrap_err();
    assert!(e.contains("invalid_argument"), "{e}");
}

#[test]
fn find_photos_cherche_par_date_nom_legende_et_chapitre() {
    let (racine, album) = album_date("find");
    let mut c = Client::lancer(&[&racine]);
    let a = lire_album(&album);
    let p = planche_a_photos(&a);
    let montree = a.spreads[p - 1].slots[0].src.clone();
    c.json(
        "set_photo_caption",
        avec(
            &album,
            json!({"spread": p, "slot": 1, "text": "Le port au matin"}),
        ),
    );
    c.json(
        "set_chapter_title",
        avec(&album, json!({"spread": p, "text": "Arrivée"})),
    );

    // Par nom : la photo montrée dit où elle est.
    let r = c.json(
        "find_photos",
        avec(&album, json!({"filename": montree.to_uppercase()})),
    );
    assert_eq!(r["total_matching"], 1, "{r}");
    assert_eq!(
        r["photos"][0]["where"],
        json!({"spread": p, "slot": 1}),
        "{r}"
    );
    // Par légende, par chapitre.
    let r = c.json("find_photos", avec(&album, json!({"caption": "port au"})));
    assert_eq!(r["photos"][0]["src"], json!(montree), "{r}");
    let r = c.json("find_photos", avec(&album, json!({"chapter": "arriv"})));
    assert!(r["total_matching"].as_u64().unwrap() >= 1, "{r}");
    assert!(r["photos"]
        .as_array()
        .unwrap()
        .iter()
        .all(|x| x["chapter"] == "Arrivée"));
    // Par date : une photo par jour du 10 au 21 juin.
    let r = c.json(
        "find_photos",
        avec(
            &album,
            json!({"date_from": "2019-06-12", "date_to": "2019-06-14"}),
        ),
    );
    assert_eq!(r["total_matching"], 3, "{r}");
    let jours: Vec<&str> = r["photos"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x["date"].as_str().unwrap())
        .collect();
    assert!(
        jours
            .iter()
            .all(|d| ("2019-06-12"..="2019-06-14").contains(d)),
        "{jours:?}"
    );
    // Chaque hit est soit montré, soit en réserve.
    for x in r["photos"].as_array().unwrap() {
        assert!(
            x["where"]["spread"].is_u64() || x["where"]["reserve"] == true,
            "{x}"
        );
    }
    let r = c.json(
        "find_photos",
        avec(&album, json!({"date_from": "2019-07-01"})),
    );
    assert_eq!(r["total_matching"], 0, "{r}");
    let e = c
        .outil("find_photos", avec(&album, json!({"date_from": "demain"})))
        .unwrap_err();
    assert!(
        e.contains("invalid_argument") && e.contains("YYYY-MM-DD"),
        "{e}"
    );
}

// ---------------------------------------------------------------------------
// V2-s6 : historique à l'épreuve d'un arrêt, dry_run, ids stables, ppi
// ---------------------------------------------------------------------------

fn instantanes(album: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(album.join(".booklibre-mcp"))
        .unwrap()
        .flatten()
        .filter_map(|e| e.file_name().to_str().map(str::to_string))
        .filter(|n| n.starts_with("s-"))
        .collect();
    v.sort();
    v
}

#[test]
fn un_instantane_manquant_est_saute_et_dit_jamais_io_error() {
    let (racine, album) = racine_avec_album("instantane-manquant");
    let mut c = Client::lancer(&[&racine]);
    for t in ["Un", "Deux", "Trois"] {
        c.json("rename_album", avec(&album, json!({"title": t})));
    }
    // Un arrêt a laissé l'index parler d'un instantané déjà effacé : le plus récent.
    let h = c.json("history", avec(&album, json!({})));
    let fichier = format!("s-{:06}.json", h["next_undo"]["id"].as_u64().unwrap());
    std::fs::remove_file(album.join(".booklibre-mcp").join(&fichier)).unwrap();

    let r = c.json("undo", avec(&album, json!({})));
    assert!(
        r["undone"]["summary"].as_str().unwrap().contains("Deux"),
        "{r}"
    );
    assert_eq!(lire_album(&album).title, "Un");
    assert_eq!(r["skipped"].as_array().unwrap().len(), 1, "{r}");
    assert!(
        r["skipped"][0]["reason"]
            .as_str()
            .unwrap()
            .contains("missing"),
        "{r}"
    );
    // L'entrée manquante a quitté l'historique.
    let h = c.json("history", avec(&album, json!({})));
    assert_eq!(h["undo"].as_array().unwrap().len(), 1, "{h}");
    assert_eq!(h["redo"].as_array().unwrap().len(), 1, "{h}");

    // Rien d'utilisable : nothing_to_undo, qui dit ce qui a été écarté, jamais io_error.
    let h = c.json("history", avec(&album, json!({})));
    let fichier = format!("s-{:06}.json", h["next_undo"]["id"].as_u64().unwrap());
    std::fs::remove_file(album.join(".booklibre-mcp").join(&fichier)).unwrap();
    let e = c.outil("undo", avec(&album, json!({}))).unwrap_err();
    assert!(
        e.contains("nothing_to_undo") && !e.contains("io_error"),
        "{e}"
    );
    assert!(e.contains("missing"), "{e}");

    // Même chose pour redo.
    let dossier = album.join(".booklibre-mcp");
    for n in instantanes(&album) {
        std::fs::remove_file(dossier.join(n)).unwrap();
    }
    let e = c.outil("redo", avec(&album, json!({}))).unwrap_err();
    assert!(
        e.contains("nothing_to_redo") && !e.contains("io_error"),
        "{e}"
    );
}

#[test]
fn les_index_provisoires_orphelins_sont_nettoyes_a_la_prise_du_verrou() {
    let (racine, album) = racine_avec_album("tmp-orphelins");
    let mut c = Client::lancer(&[&racine]);
    c.json("rename_album", avec(&album, json!({"title": "Un"})));
    let d = album.join(".booklibre-mcp");
    let vieux = d.join("index.json.4242.0.tmp");
    let frais = d.join("index.json.4242.1.tmp");
    std::fs::write(&vieux, "{").unwrap();
    std::fs::write(&frais, "{").unwrap();
    let f = std::fs::OpenOptions::new()
        .write(true)
        .open(&vieux)
        .unwrap();
    f.set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(3600))
        .unwrap();
    drop(f);
    c.json("rename_album", avec(&album, json!({"title": "Deux"})));
    assert!(!vieux.exists(), "un provisoire vieux d'une heure part");
    assert!(
        frais.exists(),
        "un provisoire récent est peut-être en cours d'écriture"
    );
}

#[test]
fn les_id_de_l_historique_sont_stables_au_travers_d_undo_et_redo() {
    let (racine, album) = racine_avec_album("id-stables");
    let mut c = Client::lancer(&[&racine]);
    let a = c.json("rename_album", avec(&album, json!({"title": "Un"})));
    let b = c.json("rename_album", avec(&album, json!({"title": "Deux"})));
    let (ia, ib) = (
        a["history_id"].as_u64().unwrap(),
        b["history_id"].as_u64().unwrap(),
    );
    let h = c.json("history", avec(&album, json!({})));
    let ids: Vec<u64> = h["steps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["id"].as_u64().unwrap())
        .collect();
    assert_eq!(
        ids,
        [ia, ib],
        "history_id est l'id que history montre : {h}"
    );

    let u = c.json("undo", avec(&album, json!({})));
    assert_eq!(u["undone"]["id"], json!(ib), "{u}");
    let h = c.json("history", avec(&album, json!({})));
    assert_eq!(
        h["next_redo"]["id"],
        json!(ib),
        "l'entrée défaite garde son id : {h}"
    );
    let r = c.json("redo", avec(&album, json!({})));
    assert_eq!(
        r["redone"]["id"],
        json!(ib),
        "redo rend l'entrée d'origine : {r}"
    );
    let h = c.json("history", avec(&album, json!({})));
    let ids: Vec<u64> = h["steps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["id"].as_u64().unwrap())
        .collect();
    assert_eq!(ids, [ia, ib], "après undo puis redo, les mêmes id : {h}");
    // Une écriture neuve prend un id jamais vu.
    let n = c.json("rename_album", avec(&album, json!({"title": "Trois"})));
    assert!(n["history_id"].as_u64().unwrap() > ib, "{n}");
}

#[test]
fn dry_run_applique_en_memoire_n_ecrit_rien_et_rend_un_diff() {
    let (racine, album) = album_a_rendre("dry-run");
    let mut c = Client::lancer(&[&racine]);
    let a = lire_album(&album);
    let p = planche_a_photos(&a);
    let avant = std::fs::read(album.join("album.json")).unwrap();
    let hist_avant = c.json("history", avec(&album, json!({})));

    let r = c.json(
        "set_crop",
        avec(
            &album,
            json!({"spread": p, "slot": 1, "zoom": 4.0, "dry_run": true}),
        ),
    );
    assert_eq!(r["dry_run"], true, "{r}");
    assert_eq!(r["changed"], true, "{r}");
    assert!(r["history_id"].is_null(), "{r}");
    assert_eq!(r["zoom"], 4.0, "{r}");
    assert!(
        r["warnings"].to_string().contains("low_resolution"),
        "les avertissements d'une écriture : {r}"
    );
    assert_eq!(r["diff"]["spreads_touched"], json!([p]), "{r}");
    let champs = r["diff"]["changes"].to_string();
    assert!(champs.contains("zoom"), "le champ changé est nommé : {r}");
    // Rien n'est écrit : ni l'album, ni l'historique, ni un instantané.
    assert_eq!(std::fs::read(album.join("album.json")).unwrap(), avant);
    assert_eq!(c.json("history", avec(&album, json!({}))), hist_avant);

    // apply_edits : le même contrat, et une opération fausse échoue toujours.
    let r = c.json(
        "apply_edits",
        avec(
            &album,
            json!({"dry_run": true, "operations": [
                {"op": "rename_album", "title": "À blanc"},
                {"op": "set_chapter_title", "spread": p, "text": "Le matin"},
            ]}),
        ),
    );
    assert_eq!(r["dry_run"], true, "{r}");
    assert_eq!(r["applied"], 2, "{r}");
    assert!(r["diff"]["album"].to_string().contains("À blanc"), "{r}");
    assert_eq!(r["diff"]["spreads_touched"], json!([p]), "{r}");
    let e = c
        .outil(
            "apply_edits",
            avec(
                &album,
                json!({"dry_run": true, "operations": [
                {"op": "swap_photos", "spread": p, "slot_a": 1, "slot_b": 99}]}),
            ),
        )
        .unwrap_err();
    assert!(e.contains("slot_out_of_range"), "{e}");
    assert_eq!(std::fs::read(album.join("album.json")).unwrap(), avant);

    // Chaque outil d'écriture l'accepte, set_theme et recompose_album compris.
    let r = c.json(
        "rename_album",
        avec(&album, json!({"title": "Autre", "dry_run": true})),
    );
    assert_eq!(r["dry_run"], true, "{r}");
    let r = c.json(
        "set_theme",
        avec(&album, json!({"theme": "vacances", "dry_run": true})),
    );
    assert_eq!(r["dry_run"], true, "{r}");
    assert_eq!(std::fs::read(album.join("album.json")).unwrap(), avant);
    assert!(
        std::fs::read_dir(&album).unwrap().flatten().all(|e| !e
            .file_name()
            .to_string_lossy()
            .ends_with(".ttf")
            && !e.file_name().to_string_lossy().ends_with(".otf")),
        "set_theme à blanc ne pose aucune police"
    );
    let r = c.json("recompose_album", avec(&album, json!({"dry_run": true})));
    assert_eq!(r["dry_run"], true, "{r}");
    assert!(r["spreads"].as_u64().unwrap() > 0, "{r}");
    assert_eq!(std::fs::read(album.join("album.json")).unwrap(), avant);
    assert_eq!(c.json("history", avec(&album, json!({}))), hist_avant);
    // Un geste qui ne change rien le dit.
    let r = c.json(
        "set_crop",
        avec(
            &album,
            json!({"spread": p, "slot": 1, "zoom": 1.0, "dry_run": true}),
        ),
    );
    assert_eq!(r["changed"], false, "{r}");
}

#[test]
fn preview_rend_le_vrai_rendu_des_planches_touchees_sans_rien_ecrire() {
    let (racine, album) = album_a_rendre("preview");
    let mut c = Client::lancer(&[&racine]);
    let a = lire_album(&album);
    let p = planche_a_photos(&a);
    let avant = std::fs::read(album.join("album.json")).unwrap();
    let images = |c: &[Value]| c.iter().filter(|b| b["type"] == "image").count();

    let r = c
        .outil(
            "set_crop",
            avec(
                &album,
                json!({"spread": p, "slot": 1, "zoom": 3.0, "dry_run": true, "preview": true}),
            ),
        )
        .unwrap();
    assert_eq!(images(&r), 1, "une image par planche touchée");
    let (img, _) = image_de(&r);
    assert_eq!(img.width(), 1600);
    assert!(encre(&img) > 1.0);
    let texte = r.iter().find_map(|b| b["text"].as_str()).unwrap();
    let j: Value = serde_json::from_str(texte).unwrap();
    assert_eq!(j["dry_run"], true, "{j}");
    assert_eq!(j["preview"]["spreads"], json!([p]), "{j}");
    // Le rendu vient de l'état en mémoire : il diffère du rendu réel de la planche.
    let reel = c
        .outil("view_spread", avec(&album, json!({"spread": p})))
        .unwrap();
    assert_ne!(image_de(&r).0.as_raw(), image_de(&reel).0.as_raw());

    // Trois planches au plus.
    let n = a.spreads.len();
    let ops: Vec<Value> = (1..=n.min(6))
        .map(|i| json!({"op": "set_chapter_title", "spread": i, "text": format!("Chap {i}")}))
        .collect();
    let r = c
        .outil(
            "apply_edits",
            avec(
                &album,
                json!({"operations": ops, "dry_run": true, "preview": true}),
            ),
        )
        .unwrap();
    assert!(images(&r) >= 1 && images(&r) <= 3, "{}", images(&r));
    // Sans planche touchée, pas d'image.
    let r = c
        .outil(
            "rename_album",
            avec(
                &album,
                json!({"title": "X", "dry_run": true, "preview": true}),
            ),
        )
        .unwrap();
    assert_eq!(images(&r), 0);
    // preview sans dry_run se refuse : il ne dit rien d'une écriture réelle.
    let e = c
        .outil(
            "rename_album",
            avec(&album, json!({"title": "X", "preview": true})),
        )
        .unwrap_err();
    assert!(
        e.contains("invalid_argument") && e.contains("dry_run"),
        "{e}"
    );
    assert_eq!(std::fs::read(album.join("album.json")).unwrap(), avant);
    assert!(
        !album
            .join(".booklibre-mcp")
            .join("history-touched")
            .exists(),
        "pas de fichier de plus"
    );
}

#[test]
fn low_resolution_ne_se_repete_que_si_le_geste_change_le_ppi() {
    let (racine, album) = album_a_rendre("ppi-repete");
    let mut c = Client::lancer(&[&racine]);
    let p = planche_a_photos(&lire_album(&album));
    let a = |r: &Value| r["warnings"].to_string().contains("low_resolution");
    let r = c.json(
        "set_crop",
        avec(&album, json!({"spread": p, "slot": 1, "zoom": 4.0})),
    );
    assert!(a(&r), "le geste fait passer sous le seuil : {r}");
    let ppi = r["effective_ppi"].as_u64().expect("effective_ppi");
    // Même zoom : la valeur n'a pas changé, pas de répétition, mais le ppi reste dit.
    let r = c.json(
        "set_crop",
        avec(
            &album,
            json!({"spread": p, "slot": 1, "zoom": 4.0, "focal_x": 0.4}),
        ),
    );
    assert!(!a(&r), "pas de répétition : {r}");
    assert_eq!(r["effective_ppi"].as_u64(), Some(ppi), "{r}");
    // La valeur change et reste basse : on le redit.
    let r = c.json(
        "set_crop",
        avec(&album, json!({"spread": p, "slot": 1, "zoom": 3.5})),
    );
    assert!(a(&r), "la valeur a changé : {r}");
    assert!(r["effective_ppi"].as_u64().unwrap() > ppi, "{r}");
    // Remonter au-dessus du seuil : plus d'avertissement.
    let r = c.json(
        "set_crop",
        avec(&album, json!({"spread": p, "slot": 1, "zoom": 1.0})),
    );
    assert!(!a(&r), "{r}");
}

#[test]
fn le_changement_de_disposition_est_dit() {
    let (racine, album) = racine_avec_album("layout-dit");
    avec_vignettes(&album);
    let mut c = Client::lancer(&[&racine]);
    let a0 = lire_album(&album);
    let p = planche_a(&a0, 2);
    let r = c.json(
        "remove_photo",
        avec(&album, json!({"spread": p, "slot": 2})),
    );
    let l = &r["layout_changed"];
    assert_eq!(l["from"], json!(a0.spreads[p - 1].template), "{r}");
    assert!(l["to"].is_string() && l["to"] != l["from"], "{r}");
    // Remettre une photo : la disposition grandit, et le dit.
    let reserve = c.json("list_reserve", avec(&album, json!({})));
    let src = reserve["photos"][0]["src"].as_str().unwrap().to_string();
    let r = c.json("add_photo", avec(&album, json!({"spread": p, "src": src})));
    assert!(r["layout_changed"]["to"].is_string(), "{r}");
    // Un geste qui garde la disposition ne le dit pas.
    let r = c.json(
        "swap_photos",
        avec(&album, json!({"spread": p, "slot_a": 1, "slot_b": 2})),
    );
    assert!(r.get("layout_changed").is_none(), "{r}");
    let q = planche_a(&lire_album(&album), 3);
    let reserve = c.json("list_reserve", avec(&album, json!({})));
    if let Some(src) = reserve["photos"][0]["src"].as_str() {
        let r = c.json(
            "place_photo",
            avec(&album, json!({"spread": q, "slot": 1, "src": src})),
        );
        assert!(
            r.get("layout_changed").is_none(),
            "place_photo garde la disposition : {r}"
        );
    }
}

#[test]
fn place_photo_dit_son_ppi_et_la_reserve_classee_prefere_une_photo_assez_definie() {
    let (racine, album) = album_a_rendre("ppi-classement");
    let mut c = Client::lancer(&[&racine]);
    let a = lire_album(&album);
    let p = planche_a_photos(&a);
    // Des photos en réserve : on en retire de la dernière planche à photos, sans vider la planche visée.
    for _ in 0..6 {
        let a = lire_album(&album);
        let q = a
            .spreads
            .iter()
            .rposition(|s| !s.slots.is_empty())
            .map(|i| i + 1)
            .unwrap();
        if q == p {
            break;
        }
        c.json(
            "remove_photo",
            avec(&album, json!({"spread": q, "slot": 1})),
        );
    }
    let l = c.json(
        "list_reserve",
        avec(&album, json!({"spread": p, "slot": 1})),
    );
    let cands = l["candidates"].as_array().unwrap();
    assert!(cands.len() >= 4, "{l}");
    let min = l["min_ppi"].as_f64().unwrap();
    for x in cands {
        assert!(x["effective_ppi"].is_number(), "{x}");
        assert_eq!(
            x["meets_min_ppi"],
            json!(x["effective_ppi"].as_f64().unwrap() >= min),
            "{x}"
        );
        assert!(x["original_rank"].is_u64(), "{x}");
    }
    // À rang proche (3 au plus), une photo qui tient le seuil passe devant une qui ne le tient pas.
    for (i, x) in cands.iter().enumerate() {
        for y in &cands[i + 1..] {
            if x["meets_min_ppi"] == false && y["meets_min_ppi"] == true {
                let (rx, ry) = (
                    x["original_rank"].as_u64().unwrap(),
                    y["original_rank"].as_u64().unwrap(),
                );
                assert!(ry > rx + 3, "{x} précède {y} à rang proche");
            }
        }
    }
    let src = cands[0]["src"].as_str().unwrap();
    let r = c.json(
        "place_photo",
        avec(&album, json!({"spread": p, "slot": 1, "src": src})),
    );
    assert_eq!(r["effective_ppi"], cands[0]["effective_ppi"], "{r}");
}

#[test]
fn recompose_album_en_echec_remet_album_json_octet_pour_octet() {
    let (racine, album) = album_a_rendre("recompose-echec");
    let mut c = Client::lancer(&[&racine]);
    // Les photos deviennent illisibles. (Retirer le dossier ne suffit plus :
    // la résolution du schéma 7 retrouverait, par empreinte, les mêmes photos
    // fabriquées dans le dossier voisin d'un autre test.)
    let photos = booklibre_core::portable::racine_declaree(&album).expect("lieu.json");
    for e in std::fs::read_dir(&photos).unwrap() {
        std::fs::write(e.unwrap().path(), b"plus une photo").unwrap();
    }
    let casse = std::fs::read(album.join("album.json")).unwrap();
    let e = c
        .outil("recompose_album", avec(&album, json!({})))
        .unwrap_err();
    assert!(!e.is_empty());
    assert_eq!(std::fs::read(album.join("album.json")).unwrap(), casse);
    let restes: Vec<String> = std::fs::read_dir(&album)
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().to_string())
        .filter(|n| n.starts_with("album.json.") || n.ends_with(".tmp"))
        .collect();
    assert!(restes.is_empty(), "aucun provisoire ne traîne : {restes:?}");
    assert!(
        instantanes(&album).is_empty(),
        "l'instantané d'un échec s'en va"
    );
}

#[test]
fn l_export_ecrit_ses_deux_fichiers_depuis_le_meme_etat_meme_avec_des_ecritures_en_parallele() {
    let (racine, album) = album_a_rendre("export-coherent");
    let mut c = Client::lancer(&[&racine]);
    let p = planche_a_photos(&lire_album(&album));
    let rs = c.en_parallele(vec![
        (
            "export_pdf",
            json!({"album": chemin(&album), "profile": "lulu"}),
        ),
        (
            "set_crop",
            avec(&album, json!({"spread": p, "slot": 1, "zoom": 2.0})),
        ),
        (
            "rename_album",
            avec(&album, json!({"title": "Pendant l'export"})),
        ),
    ]);
    let ex = rs[0].as_ref().expect("export");
    assert_eq!(ex["files"].as_array().unwrap().len(), 2, "{ex}");
    let m: Value =
        serde_json::from_str(&std::fs::read_to_string(album.join("export.json")).unwrap()).unwrap();
    let emp: Vec<&str> = m["artefacts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x["album"].as_str().unwrap())
        .collect();
    assert_eq!(emp.len(), 2, "{m}");
    assert_eq!(
        emp[0], emp[1],
        "intérieur et couverture portent la même empreinte : {m}"
    );
    // L'empreinte est celle d'un état que l'album a vraiment eu : l'état final, ou
    // celui d'après l'une des écritures, jamais un mélange. On les relit en défaisant.
    let mut etats = vec![booklibre_core::export::empreinte_album(&lire_album(&album))];
    while c.outil("undo", avec(&album, json!({}))).is_ok() {
        etats.push(booklibre_core::export::empreinte_album(&lire_album(&album)));
    }
    assert!(
        etats.iter().any(|e| e == emp[0]),
        "l'empreinte {} n'est celle d'aucun état de l'album ({etats:?})",
        emp[0]
    );
    // Les écritures ont attendu leur tour : toutes deux réussies.
    assert!(rs[1].is_ok() && rs[2].is_ok(), "{rs:?}");
}

// ---------------------------------------------------------------------------
// La carte (C-s4)
// ---------------------------------------------------------------------------

/// Douze photos en quatre points de Corse, deux villes : Calvi et Ajaccio.
fn photos_situees(dir: &Path) {
    fabriquer_photos(dir, 12);
    let lieux = [
        (42.567, 8.757),
        (42.568, 8.758),
        (41.919, 8.738),
        (41.92, 8.739),
    ];
    for i in 0..12 {
        let (lat, lon) = lieux[i % 4];
        let ts = 1_589_112_000 + i as u64 * 43_200;
        std::fs::write(
            dir.join(format!("photo-{i:02}.jpg.json")),
            format!(
                r#"{{"title":"x","photoTakenTime":{{"timestamp":"{ts}"}},"geoData":{{"latitude":{lat},"longitude":{lon},"altitude":0.0}}}}"#
            ),
        )
        .unwrap();
    }
}

/// La planche et le rang (de 1) de la première carte de l'album.
fn premiere_carte(a: &Album) -> Option<(usize, usize)> {
    a.spreads.iter().enumerate().find_map(|(i, s)| {
        s.objets
            .iter()
            .position(|o| matches!(o.contenu, booklibre_core::model::Contenu::Carte { .. }))
            .map(|k| (i + 1, k + 1))
    })
}

#[test]
fn la_carte_se_pose_se_lit_et_se_regle_par_ses_lieux() {
    let racine = temp("carte");
    let photos = temp("carte-photos");
    photos_situees(&photos);
    let mut c = Client::lancer(&[&racine]);
    let r = c.json(
        "compose_album",
        json!({"photos": chemin(&photos), "title": "Corse", "spreads": 3}),
    );
    let album = PathBuf::from(r["album"].as_str().unwrap());

    // La composition a posé la page « Destinations ».
    let (p, k) = premiere_carte(&lire_album(&album)).expect("une carte des destinations");
    let m = c.json("read_map", avec(&album, json!({"spread": p, "object": k})));
    assert_eq!(m["source"], "photos", "{m}");
    assert!(m["empty_reason"].is_null(), "{m}");
    let lieux = m["places"].as_array().unwrap();
    assert_eq!(lieux.len(), 2, "{m}");
    assert!(m["drawn_framing"]["half_km"].as_f64().unwrap() > 0.0, "{m}");
    let id = lieux[0]["id"].as_str().unwrap().to_string();

    // Régler : palette, épingle, un lieu renommé, puis masqué.
    let r = c.json(
        "set_map",
        avec(
            &album,
            json!({"spread": p, "object": k, "palette": "nuit", "pin_shape": "disque",
                   "pin_color": "AA3300", "link": "no",
                   "places": [{"id": id, "name": "Chez nous"}]}),
        ),
    );
    assert_eq!(r["map"]["settings"]["palette"], "nuit", "{r}");
    assert_eq!(r["map"]["settings"]["pin_color"], "#aa3300", "{r}");
    assert_eq!(r["map"]["places"][0]["name"], "Chez nous", "{r}");
    let a = lire_album(&album);
    let o = &a.spreads[p - 1].objets[k - 1];
    let booklibre_core::model::Contenu::Carte { reglages, .. } = &o.contenu else {
        panic!("plus une carte")
    };
    assert_eq!(reglages.relier, Some(false));
    assert_eq!(reglages.lieux[&id].nom.as_deref(), Some("Chez nous"));

    // Un nom vide rend celui de GeoNames ; le réglage du lieu disparaît.
    c.json(
        "set_map",
        avec(
            &album,
            json!({"spread": p, "object": k, "places": [{"id": id, "name": ""}]}),
        ),
    );
    let a = lire_album(&album);
    let booklibre_core::model::Contenu::Carte { reglages, .. } =
        &a.spreads[p - 1].objets[k - 1].contenu
    else {
        panic!()
    };
    assert!(reglages.lieux.is_empty(), "{reglages:?}");

    // Un cadrage à la main, puis le retour à l'automatique.
    c.json(
        "set_map",
        avec(
            &album,
            json!({"spread": p, "object": k, "framing": {"lat": 42.2, "lon": 8.9, "half_km": 80}}),
        ),
    );
    let m = c.json("read_map", avec(&album, json!({"spread": p, "object": k})));
    assert_eq!(m["settings"]["framing"]["half_km"], 80.0, "{m}");
    c.json(
        "set_map",
        avec(
            &album,
            json!({"spread": p, "object": k, "auto_framing": true}),
        ),
    );
    let m = c.json("read_map", avec(&album, json!({"spread": p, "object": k})));
    assert!(m["settings"]["framing"].is_null(), "{m}");

    // Le fond détaillé (K3) : réglé d'ici, téléchargé seulement par la personne.
    let r = c.json(
        "set_map",
        avec(
            &album,
            json!({"spread": p, "object": k, "background": "detailed", "roads": false,
                   "names_language": "en"}),
        ),
    );
    let s = &r["map"]["settings"];
    assert_eq!(
        (&s["background"], &s["roads"], &s["relief"]),
        (&json!("detailed"), &json!(false), &json!(true)),
        "{r}"
    );
    assert_eq!(s["names_language"], "en", "{r}");
    let m = c.json("read_map", avec(&album, json!({"spread": p, "object": k})));
    assert_eq!(m["background_missing"], "absent", "{m}");
    c.json(
        "set_map",
        avec(
            &album,
            json!({"spread": p, "object": k, "background": "simple"}),
        ),
    );
    let m = c.json("read_map", avec(&album, json!({"spread": p, "object": k})));
    assert!(m["background_missing"].is_null(), "{m}");

    // Refus : un lieu inconnu, une forme inconnue, un objet qui n'est pas une carte.
    let e = c
        .outil(
            "set_map",
            avec(
                &album,
                json!({"spread": p, "object": k, "places": [{"id": "nulle-part", "hidden": true}]}),
            ),
        )
        .unwrap_err();
    assert!(e.contains("read_map"), "{e}");
    let e = c
        .outil(
            "set_map",
            avec(
                &album,
                json!({"spread": p, "object": k, "pin_shape": "etoile"}),
            ),
        )
        .unwrap_err();
    assert!(e.contains("goutte"), "{e}");

    // Une seconde carte, sur la page droite de la dernière planche : la page entière.
    let n = lire_album(&album).spreads.len();
    let r = c.json(
        "add_map",
        avec(&album, json!({"spread": n, "page": "right"})),
    );
    let k2 = r["object"].as_u64().unwrap() as usize;
    let a = lire_album(&album);
    let o = &a.spreads[n - 1].objets[k2 - 1];
    let g = booklibre_core::pdf::geometry(&a);
    assert!(
        o.x >= g.media_w / 2.0,
        "la carte reste sur la page droite : {o:?}"
    );
    let e = c
        .outil(
            "set_map",
            avec(&album, json!({"spread": n, "object": k2 + 1})),
        )
        .unwrap_err();
    assert!(e.contains("object"), "{e}");
}

/// K1 : des lieux à soi, leur place, leur style, leur ordre, et l'habillage.
#[test]
fn une_carte_recoit_des_lieux_un_ordre_et_un_habillage() {
    let racine = temp("carte-k1");
    let photos = temp("carte-k1-photos");
    photos_situees(&photos);
    let mut c = Client::lancer(&[&racine]);
    let r = c.json(
        "compose_album",
        json!({"photos": chemin(&photos), "title": "Corse", "spreads": 3}),
    );
    let album = PathBuf::from(r["album"].as_str().unwrap());
    let (p, k) = premiere_carte(&lire_album(&album)).expect("une carte des destinations");
    let regler = |c: &mut Client, mut v: serde_json::Value| {
        v["spread"] = json!(p);
        v["object"] = json!(k);
        c.outil("set_map", avec(&album, v))
    };
    let lire = |c: &mut Client| c.json("read_map", avec(&album, json!({"spread": p, "object": k})));

    // Par le nom d'une ville (son début suffit, la plus proche de la carte
    // répond), et par une position.
    regler(
        &mut c,
        json!({"add_places": [{"name": "Cort"}, {"name": "La cabane", "lat": 42.0, "lon": 9.0}],
               "title": "Notre été", "subtitle": "2013", "frame": true, "scale": true,
               "route": {"curved": true, "dashed": "yes", "color": "#112233", "width_mm": 0.8}}),
    )
    .unwrap();
    let m = lire(&mut c);
    let lieux = m["places"].as_array().unwrap().clone();
    assert_eq!(lieux.len(), 4, "{m}");
    assert_eq!(lieux[2]["id"], "ajout:1", "{m}");
    assert_eq!(lieux[2]["added"], true, "{m}");
    assert!(
        (lieux[2]["lat"].as_f64().unwrap() - 42.3).abs() < 0.1,
        "{m}"
    );
    assert_eq!(m["settings"]["title"], "Notre été", "{m}");
    assert_eq!(m["settings"]["route"]["dashed"], "yes", "{m}");

    // L'ordre, puis un lieu déplacé et habillé.
    let id = lieux[0]["id"].clone();
    regler(
        &mut c,
        json!({"order": ["ajout:2"], "places": [{"id": id, "position": {"lat": 42.1, "lon": 8.8},
               "shape": "disque", "color": "#445566", "size_mm": 8, "note": "Le port",
               "label_side": "left"}]}),
    )
    .unwrap();
    let m = lire(&mut c);
    let l = m["places"]
        .as_array()
        .unwrap()
        .iter()
        .find(|l| l["id"] == id)
        .unwrap()
        .clone();
    assert_eq!(l["moved"], true, "{m}");
    assert_eq!(l["note"], "Le port", "{m}");
    assert_eq!(l["label_side"], "left", "{m}");

    // Retirer un lieu réglé et en ajouter un autre d'un même appel : le nouveau
    // reprend le numéro, jamais les réglages du parti.
    regler(
        &mut c,
        json!({"places": [{"id": "ajout:2", "hidden": true, "name": "Ancien nom", "note": "Vieille note"}]}),
    )
    .unwrap();
    regler(
        &mut c,
        json!({"remove_places": ["ajout:2"], "add_places": [{"name": "Bastia", "lat": 42.7, "lon": 9.45}]}),
    )
    .unwrap();
    let m = lire(&mut c);
    let l = m["places"].as_array().unwrap().last().unwrap().clone();
    assert_eq!(l["id"], "ajout:2", "{m}");
    assert!(m["places"].to_string().contains("Bastia"), "{m}");
    assert!(!m.to_string().contains("Ancien nom"), "{m}");
    assert!(!m.to_string().contains("Vieille note"), "{m}");
    assert_ne!(l["hidden"], true, "{m}");

    // Tout rendre, retirer les ajouts : la carte n'a plus un réglage.
    regler(
        &mut c,
        json!({"remove_places": ["ajout:1", "ajout:2"], "order": [], "title": "", "subtitle": "",
               "frame": false, "scale": false,
               "route": {"curved": false, "dashed": "auto", "color": "pins", "width_mm": 0},
               "places": [{"id": id, "reset_position": true, "shape": "map", "color": "map",
                           "size_mm": 0, "note": "", "label_side": "auto"}]}),
    )
    .unwrap();
    let a = lire_album(&album);
    let booklibre_core::model::Contenu::Carte { reglages, .. } =
        &a.spreads[p - 1].objets[k - 1].contenu
    else {
        panic!()
    };
    assert!(reglages.est_defaut(), "{reglages:?}");

    // Les refus nomment leur argument.
    for (v, mot) in [
        (
            json!({"add_places": [{"name": "Zzyzxville"}]}),
            "add_places",
        ),
        (
            json!({"add_places": [{"name": "x", "lat": 4}]}),
            "add_places",
        ),
        (json!({"remove_places": [id]}), "remove_places"),
        (json!({"order": ["nulle-part"]}), "order"),
        (json!({"route": {"width_mm": 50}}), "route.width_mm"),
        (
            json!({"places": [{"id": id, "label_side": "haut"}]}),
            "label_side",
        ),
    ] {
        let e = regler(&mut c, v).unwrap_err();
        assert!(e.contains(mot), "{mot} : {e}");
    }
}

/// K1 : sans photo située, des lieux à soi font une carte.
#[test]
fn une_carte_de_lieux_ajoutes_seulement_se_pose() {
    let (_racine, album) = racine_avec_album("carte-ajouts");
    let mut c = Client::lancer(&[&_racine]);
    let p = planche_a_photos(&lire_album(&album));
    let r = c.json(
        "add_map",
        avec(
            &album,
            json!({"spread": p, "add_places": [{"name": "Lyon"}, {"name": "Marseille"}]}),
        ),
    );
    let k = r["object"].as_u64().unwrap();
    let m = c.json("read_map", avec(&album, json!({"spread": p, "object": k})));
    assert!(m["empty_reason"].is_null(), "{m}");
    assert_eq!(m["places"].as_array().unwrap().len(), 2, "{m}");
}

#[test]
fn une_carte_sans_photo_situee_se_refuse_et_dit_pourquoi() {
    let (_racine, album) = racine_avec_album("carte-vide");
    let mut c = Client::lancer(&[&_racine]);
    let a = lire_album(&album);
    let p = planche_a_photos(&a);
    let e = c
        .outil("add_map", avec(&album, json!({"spread": p})))
        .unwrap_err();
    assert!(e.contains("empty_map") || e.contains("draw nothing"), "{e}");
    // Un objet qui n'est pas une carte.
    let r = c.json("add_text_block", avec(&album, json!({"spread": p})));
    let k = r["object"].as_u64().unwrap();
    let e = c
        .outil(
            "set_map",
            avec(&album, json!({"spread": p, "object": k, "names": false})),
        )
        .unwrap_err();
    assert!(e.contains("not a map"), "{e}");
}
