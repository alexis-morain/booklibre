//! Les vecteurs de parité des gestes d'édition.
//!
//! `crates/booklibre-app/src/parite-edition.test.ts` rejoue chaque geste de
//! `edits.ts` et écrit `tests/parite/<geste>.json` ; ce test rejoue les mêmes
//! vecteurs sur `booklibre_core::edition` et exige l'égalité JSON. Les deux
//! côtés tournent dans `scripts/check.sh` : un geste modifié d'un seul côté
//! casse le gate, dans le vecteur qui le montre.
//!
//! Un vecteur dit l'un de trois résultats :
//! - `sortie` : la sortie du TypeScript, que le Rust doit égaler ;
//! - `inchange` : l'album est déjà dans l'état demandé, le Rust rend `Ok` du
//!   même album ;
//! - `erreur` : la demande n'a pas de sens, le TypeScript rend l'album tel
//!   quel, le Rust refuse avec ce code (`ErreurEdition::code`).
//!
//! La seule normalisation, côté TypeScript : les valeurs que serde omet parce
//! qu'elles sont celles par défaut (`locked: false`, `zoom: 1`…) sont retirées
//! (`canon` dans le test vitest). Côté Rust, deux nombres sont égaux quand
//! leurs f64 le sont : `1` et `1.0` sont le même nombre pour JavaScript.

use booklibre_core::edition::{self as ed, CoteDuFond, ErreurEdition, GenreDePlanche};
use booklibre_core::model::{Album, Cover, Discard, Objet, Reglage, Slot, Spread};
use booklibre_core::pdf::{Point, Rect, SpreadGeometry};
use booklibre_core::scene::{self, Cote, Pose};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::PathBuf;

fn dossier() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/parite")
}

/// L'égalité JSON des vecteurs : les nombres comme des f64, à `eps` près (zéro :
/// à l'identique), le reste à la lettre, l'ordre des clés d'un objet pour rien.
fn egal(a: &Value, b: &Value, eps: f64) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => {
            let (x, y) = (x.as_f64().unwrap(), y.as_f64().unwrap());
            x == y || (x - y).abs() <= eps
        }
        (Value::Array(x), Value::Array(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(p, q)| egal(p, q, eps))
        }
        (Value::Object(x), Value::Object(y)) => {
            x.len() == y.len()
                && x.iter()
                    .all(|(k, v)| y.get(k).is_some_and(|w| egal(v, w, eps)))
        }
        _ => a == b,
    }
}

/// L'écart toléré entre deux nombres d'un geste, en millimètres ou en degrés.
///
/// **Zéro pour tout geste qui n'a pas de trigonométrie** : égalité au bit. Pour
/// ceux qui tournent une boîte (la butée au pli, la naissance hors des photos,
/// l'emprise d'une case carnet, le redimensionnement, la carte tournée, la
/// photo penchée contre le bord de sa page), V8 et la libm de la
/// machine peuvent différer d'un ulp sur `sin` et `cos`, et le TypeScript
/// convertit les degrés autrement que `to_radians` : un milliardième de
/// millimètre, que l'impression ne voit pas et qu'aucun test ne doit exiger.
fn tolerance(geste: &str) -> f64 {
    match geste {
        "add_objet" | "add_ornement" | "add_sticker" | "paste_objet" | "duplicate_objet"
        | "nudge_objet" | "gardes_de_pose" | "retenir_au_pli" | "tailler" | "set_carte"
        | "set_slot_cadre" | "set_slot_habit" => 1e-9,
        _ => 0.0,
    }
}

// ---- lire les arguments -----------------------------------------------------

fn arg<'a>(args: &'a Value, nom: &str) -> &'a Value {
    args.get(nom)
        .unwrap_or_else(|| panic!("argument « {nom} » absent de {args}"))
}
fn usz(args: &Value, nom: &str) -> usize {
    arg(args, nom)
        .as_u64()
        .unwrap_or_else(|| panic!("« {nom} » n'est pas un entier : {args}")) as usize
}
fn texte<'a>(args: &'a Value, nom: &str) -> &'a str {
    arg(args, nom)
        .as_str()
        .unwrap_or_else(|| panic!("« {nom} » n'est pas un texte : {args}"))
}
fn opt_texte<'a>(args: &'a Value, nom: &str) -> Option<&'a str> {
    args.get(nom).and_then(Value::as_str)
}
fn en<T: serde::de::DeserializeOwned>(v: &Value) -> T {
    serde_json::from_value(v.clone()).unwrap_or_else(|e| panic!("{e} : {v}"))
}
fn album_de(v: &Value) -> Album {
    en(v)
}
fn val(a: &Album) -> Value {
    serde_json::to_value(a).expect("un album se sérialise")
}
fn flottant(args: &Value, nom: &str) -> f64 {
    arg(args, nom).as_f64().expect("un nombre")
}
fn table(v: &Value) -> BTreeMap<String, String> {
    en(v)
}
fn cote(s: &str) -> CoteDuFond {
    match s {
        "gauche" => CoteDuFond::Gauche,
        "droite" => CoteDuFond::Droite,
        "les-deux" => CoteDuFond::LesDeux,
        _ => panic!("côté inconnu : {s}"),
    }
}
fn planches(args: &Value) -> Option<Vec<usize>> {
    args.get("planches").filter(|v| !v.is_null()).map(en)
}
fn autres(args: &Value) -> Vec<BTreeMap<String, String>> {
    args.get("autres").map(en).unwrap_or_default()
}
/// La couleur d'un vecteur : `null` ou un texte.
fn couleur<'a>(args: &'a Value, nom: &str) -> Option<&'a str> {
    arg(args, nom).as_str()
}

fn rect(v: &Value) -> Rect {
    Rect {
        x: flottant(v, "x"),
        y: flottant(v, "y"),
        w: flottant(v, "w"),
        h: flottant(v, "h"),
    }
}
fn rects(args: &Value, nom: &str) -> Vec<Rect> {
    args.get(nom)
        .and_then(Value::as_array)
        .map(|l| l.iter().map(rect).collect())
        .unwrap_or_default()
}
fn point(args: &Value) -> Option<Point> {
    args.get("a").map(|p| Point {
        x: flottant(p, "x"),
        y: flottant(p, "y"),
    })
}
fn geometrie(a: &Album) -> SpreadGeometry {
    booklibre_core::pdf::geometry(a)
}
fn rect_json(r: &Rect) -> Value {
    json!({"x": r.x, "y": r.y, "w": r.w, "h": r.h})
}
fn cote_de_texte(s: &str) -> Cote {
    match s {
        "gauche" => Cote::Gauche,
        "droite" => Cote::Droite,
        _ => panic!("côté inconnu : {s}"),
    }
}
/// Un objet collé : l'objet et la planche d'où il vient (`de`), qui n'est pas un
/// champ de l'objet.
fn colle(v: &Value) -> (Objet, Option<usize>) {
    let mut o = v.clone();
    let de = o
        .as_object_mut()
        .and_then(|m| m.remove("de"))
        .and_then(|d| d.as_u64())
        .map(|d| d as usize);
    (en(&o), de)
}

// ---- jouer un geste ---------------------------------------------------------

/// Le geste nommé, sur l'album d'entrée, rendu comme le TypeScript le rend.
fn jouer(geste: &str, a: &Album, g: &Value) -> Result<Value, ErreurEdition> {
    let alb = |r: Result<Album, ErreurEdition>| r.map(|a| val(&a));
    match geste {
        "remove_photo" => alb(ed::remove_photo(a, usz(g, "at"), usz(g, "slot"))),
        "change_template" => alb(ed::change_template(a, usz(g, "at"), texte(g, "template"))),
        "grow_template" => Ok(ed::grow_template(texte(g, "current"), usz(g, "count"))
            .map_or(Value::Null, |(t, c)| json!({"template": t, "capacity": c}))),
        "template_choices" => {
            let s = &a.spreads[usz(g, "at")];
            Ok(json!(ed::template_choices(s)))
        }
        "add_blocker" => Ok(ed::add_blocker(a, usz(g, "at"), texte(g, "src"))
            .map_or(Value::Null, |b| json!(b.code()))),
        "add_photo" => alb(ed::add_photo(a, usz(g, "at"), &en::<Slot>(arg(g, "photo")))),
        "move_blocker" => Ok(
            ed::move_blocker(a, usz(g, "from"), usz(g, "slot"), usz(g, "to"))
                .map_or(Value::Null, |b| json!(b.code())),
        ),
        "move_photo" => alb(ed::move_photo(
            a,
            usz(g, "from"),
            usz(g, "slot"),
            usz(g, "to"),
        )),
        "tri_entries" => {
            let curation: Vec<Discard> = en(arg(g, "curation"));
            let miniatures: Vec<String> = en(arg(g, "thumbs"));
            Ok(json!(ed::tri_entries(a, &curation, &miniatures)))
        }
        "spread_of" => Ok(json!(
            ed::spread_of(a, texte(g, "src")).map_or(-1, |i| i as i64)
        )),
        "rescue_photo" => ed::rescue_photo(a, &en::<Slot>(arg(g, "photo")), usz(g, "anchor"))
            .map(|(album, at)| json!({"album": val(&album), "at": at})),
        "photo_en_page_une" => Ok(json!(ed::photo_en_page_une(a, &album_de(arg(g, "apres"))))),
        "swap_photos" => alb(ed::swap_photos(a, usz(g, "at"), usz(g, "a"), usz(g, "b"))),
        "set_slot_crop" => {
            let f: [f64; 2] = en(arg(g, "focal"));
            alb(ed::set_slot_crop(
                a,
                usz(g, "at"),
                usz(g, "slot"),
                f,
                flottant(g, "zoom"),
            ))
        }
        "set_slot_cadre" => alb(ed::set_slot_cadre(
            a,
            usz(g, "at"),
            usz(g, "slot"),
            en(arg(g, "cadre")),
        )),
        "set_slot_voile" => alb(ed::set_slot_voile(
            a,
            usz(g, "at"),
            usz(g, "slot"),
            en(arg(g, "voile")),
        )),
        "set_slot_habit" => alb(ed::set_slot_habit(
            a,
            usz(g, "at"),
            usz(g, "slot"),
            en(arg(g, "habit")),
        )),
        "set_reglage" => alb(ed::set_reglage(
            a,
            texte(g, "src"),
            en::<Reglage>(arg(g, "reglage")),
        )),
        "place_photo" => alb(ed::place_photo(
            a,
            usz(g, "at"),
            usz(g, "slot"),
            &en::<Slot>(arg(g, "photo")),
        )),
        "poser_dans_case" => alb(ed::poser_dans_case(
            a,
            usz(g, "at"),
            usz(g, "cellule"),
            &en::<Slot>(arg(g, "photo")),
            opt_texte(g, "gabarit"),
        )),
        "set_slot_caption" => alb(ed::set_slot_caption(
            a,
            usz(g, "at"),
            usz(g, "slot"),
            texte(g, "caption"),
        )),
        "est_datee" => Ok(json!(ed::est_datee(
            opt_texte(g, "caption"),
            texte(g, "date")
        ))),
        "legende_datee" => Ok(json!(ed::legende_datee(
            opt_texte(g, "caption"),
            texte(g, "date")
        ))),
        "legende_dedatee" => Ok(json!(ed::legende_dedatee(
            opt_texte(g, "caption"),
            texte(g, "date")
        ))),
        "dater_legendes" => ed::dater_legendes(
            a,
            &table(arg(g, "dates")),
            planches(g).as_deref(),
            &autres(g),
        )
        .map(|r| json!({"album": val(&r.album), "datees": r.datees, "sansDate": r.sans_date})),
        "dedater_legendes" => ed::dedater_legendes(
            a,
            &table(arg(g, "dates")),
            planches(g).as_deref(),
            &autres(g),
        )
        .map(|r| json!({"album": val(&r.album), "retirees": r.retirees})),
        "set_spread_caption" | "set_spread_caption_titre" => {
            alb(ed::set_spread_caption(a, usz(g, "at"), texte(g, "caption")))
        }
        "set_spread_text" => alb(ed::set_spread_text(a, usz(g, "at"), texte(g, "text"))),
        "move_spread" => alb(ed::move_spread(a, usz(g, "from"), usz(g, "to"))),
        "duplicate_spread" => alb(ed::duplicate_spread(a, usz(g, "at"))),
        "insert_spread" => {
            let genre = match texte(g, "kind") {
                "vide" => GenreDePlanche::Vide,
                "texte" => GenreDePlanche::Texte,
                k => panic!("genre inconnu : {k}"),
            };
            let at = arg(g, "at").as_i64().expect("un entier") as isize;
            alb(ed::insert_spread(a, at, genre))
        }
        "remove_spread" => alb(ed::remove_spread(a, usz(g, "at"))),
        "toggle_lock" => alb(ed::toggle_lock(a, usz(g, "at"))),
        "restore_spread" => alb(ed::restore_spread(
            a,
            usz(g, "at"),
            &en::<Spread>(arg(g, "origine")),
        )),
        "set_cover" => alb(ed::set_cover(a, &en::<Cover>(arg(g, "cover")))),
        "set_fond" => alb(ed::set_fond(a, couleur(g, "fond"))),
        "set_fond_de_page" => alb(ed::set_fond_de_page(
            a,
            usz(g, "at"),
            cote(texte(g, "cote")),
            couleur(g, "couleur"),
        )),
        "set_fond_de_toutes_les_pages" => {
            alb(ed::set_fond_de_toutes_les_pages(a, couleur(g, "couleur")))
        }
        "rename_album" => alb(ed::rename_album(a, texte(g, "title"))),
        "set_garde" => alb(ed::set_garde(
            a,
            Some(arg(g, "spread"))
                .filter(|v| !v.is_null())
                .map(en::<Spread>),
        )),
        "set_colophon" => alb(ed::set_colophon(
            a,
            Some(arg(g, "spread"))
                .filter(|v| !v.is_null())
                .map(en::<Spread>),
        )),
        "has_garde" => Ok(json!(ed::has_garde(a))),
        "has_colophon" => Ok(json!(ed::has_colophon(a))),
        "add_objet" => alb(ed::add_objet(
            a,
            usz(g, "at"),
            &rect(arg(g, "page")),
            &rects(g, "photos"),
            point(g),
        )),
        "add_ornement" => alb(ed::add_ornement(
            a,
            usz(g, "at"),
            &rect(arg(g, "page")),
            texte(g, "pack"),
            texte(g, "id"),
            flottant(g, "rapport"),
            &rects(g, "photos"),
            point(g),
        )),
        "add_sticker" => alb(ed::add_sticker(
            a,
            usz(g, "at"),
            &rect(arg(g, "page")),
            texte(g, "pack"),
            texte(g, "id"),
            flottant(g, "rapport"),
            &rects(g, "photos"),
            point(g),
        )),
        "paste_objet" => {
            let (objet, de) = colle(arg(g, "colle"));
            alb(ed::paste_objet(
                a,
                usz(g, "at"),
                &objet,
                de,
                &rects(g, "cases"),
                &rect(arg(g, "page")),
                &geometrie(a),
            ))
        }
        "duplicate_objet" => alb(ed::duplicate_objet(
            a,
            usz(g, "at"),
            usz(g, "index"),
            &geometrie(a),
        )),
        "nudge_objet" => alb(ed::nudge_objet(
            a,
            usz(g, "at"),
            usz(g, "index"),
            flottant(g, "dx"),
            flottant(g, "dy"),
            &geometrie(a),
        )),
        "add_carte" => alb(ed::add_carte(
            a,
            usz(g, "at"),
            &rect(arg(g, "page")),
            flottant(g, "rapport"),
        )),
        "set_carte" => alb(ed::set_carte(
            a,
            usz(g, "at"),
            usz(g, "index"),
            &en::<booklibre_core::carte::ReglagesCarte>(arg(g, "reglages")),
            g.get("rapport").and_then(Value::as_f64),
        )),
        "set_objet" => alb(ed::set_objet(
            a,
            usz(g, "at"),
            usz(g, "index"),
            en::<Objet>(arg(g, "objet")),
        )),
        "set_objet_texte" => alb(ed::set_objet_texte(
            a,
            usz(g, "at"),
            usz(g, "index"),
            texte(g, "texte"),
        )),
        "remove_objet" => alb(ed::remove_objet(a, usz(g, "at"), usz(g, "index"))),
        "gardes_de_pose" => {
            ed::gardes_de_pose(a, usz(g, "at"), arg(g, "droite").as_bool().unwrap()).map(|r| {
                json!({
                    "page": rect_json(&r.page),
                    "photos": r.photos.iter().map(rect_json).collect::<Vec<_>>(),
                })
            })
        }
        "page_de_pose" => Ok(json!(ed::page_de_pose(
            usz(g, "planche"),
            arg(g, "pages_simples").as_bool().unwrap(),
            arg(g, "droite").as_bool(),
        ))),
        "gauche_collee" => Ok(json!(ed::gauche_collee(
            usz(g, "planche"),
            arg(g, "pages_simples").as_bool().unwrap(),
            flottant(g, "x"),
            &geometrie(a),
        ))),
        "cote_de" => Ok(json!(
            match scene::cote_de(&rect(arg(g, "rect")), &geometrie(a)) {
                Cote::Gauche => -1,
                Cote::Droite => 1,
            }
        )),
        "retenir_au_pli" => Ok(rect_json(&scene::retenir_au_pli(
            &rect(arg(g, "rect")),
            flottant(g, "angle"),
            &geometrie(a),
            cote_de_texte(texte(g, "cote")),
        ))),
        "hors_marge" => Ok(json!(scene::hors_marge(
            &rect(arg(g, "rect")),
            flottant(g, "angle"),
            &geometrie(a),
        ))),
        "tailler" => {
            let p = arg(g, "pose");
            let pose = Pose {
                rect: rect(arg(p, "rect")),
                angle: flottant(p, "angle"),
            };
            Ok(scene::tailler(
                &pose,
                usz(g, "coin"),
                flottant(g, "dx"),
                flottant(g, "dy"),
                g.get("rapport").and_then(Value::as_f64),
            )
            .map(|r| json!({"rect": rect_json(&r.rect), "angle": r.angle}))
            .expect("une poignée parmi les quatre"))
        }
        autre => panic!("geste sans port Rust dans tests/parite.rs : {autre}"),
    }
}

fn charger(chemin: &PathBuf) -> Value {
    let t = std::fs::read_to_string(chemin).unwrap_or_else(|e| panic!("{}: {e}", chemin.display()));
    serde_json::from_str(&t).unwrap_or_else(|e| panic!("{}: {e}", chemin.display()))
}

fn albums_de_fixture() -> BTreeMap<String, Value> {
    let mut sortie = BTreeMap::new();
    for e in std::fs::read_dir(dossier().join("albums")).expect("tests/parite/albums") {
        let p = e.expect("une entrée").path();
        if p.extension().is_some_and(|x| x == "json") {
            let nom = p.file_stem().unwrap().to_string_lossy().to_string();
            sortie.insert(nom, charger(&p));
        }
    }
    sortie
}

/// Les albums de fixture traversent le modèle sans rien perdre : sinon une
/// différence de sortie pourrait n'être qu'un champ que le modèle ne connaît pas.
#[test]
fn les_fixtures_traversent_le_modele_sans_rien_perdre() {
    let albums = albums_de_fixture();
    assert!(albums.len() >= 3, "au moins trois albums de fixture");
    for (nom, v) in &albums {
        let a: Album = en(v);
        assert!(
            egal(&val(&a), v, 0.0),
            "la fixture {nom} ne traverse pas le modèle à l'identique"
        );
    }
}

#[test]
fn chaque_vecteur_de_parite_est_rejoue_par_edition() {
    let albums = albums_de_fixture();
    let mut fichiers: Vec<PathBuf> = std::fs::read_dir(dossier())
        .expect("tests/parite")
        .map(|e| e.expect("une entrée").path())
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .collect();
    fichiers.sort();
    assert!(fichiers.len() >= 56, "un fichier par geste porté");

    let mut total = 0;
    let mut echecs: Vec<String> = Vec::new();
    for f in &fichiers {
        let doc = charger(f);
        let geste = doc["geste"].as_str().expect("geste").to_string();
        for v in doc["vecteurs"].as_array().expect("vecteurs") {
            total += 1;
            let id = v["id"].as_str().expect("id");
            let entree: Album = match (v.get("album"), v.get("entree")) {
                (Some(n), _) => en(&albums[n.as_str().expect("nom")]),
                (None, Some(e)) => en(e),
                // Un geste sans album (les légendes, `grow_template`) n'en lit pas.
                (None, None) => en(&albums["atelier"]),
            };
            let args = v.get("args").cloned().unwrap_or(Value::Null);
            let resultat = std::panic::catch_unwind(|| jouer(&geste, &entree, &args));
            let resultat = match resultat {
                Ok(r) => r,
                Err(_) => {
                    echecs.push(format!("{id} : le geste a paniqué"));
                    continue;
                }
            };
            if let Some(code) = v.get("erreur").and_then(Value::as_str) {
                match resultat {
                    Err(e) if e.code() == code => {}
                    Err(e) => echecs.push(format!(
                        "{id} : refus « {} » ({e}), attendu « {code} »",
                        e.code()
                    )),
                    Ok(_) => echecs.push(format!("{id} : accepté, attendu le refus « {code} »")),
                }
                continue;
            }
            let attendu = if v.get("inchange").is_some() {
                val(&entree)
            } else {
                v["sortie"].clone()
            };
            match resultat {
                Ok(obtenu) if egal(&obtenu, &attendu, tolerance(&geste)) => {}
                Ok(obtenu) => echecs.push(format!(
                    "{id} : sortie différente\n  attendu {attendu}\n  obtenu  {obtenu}"
                )),
                Err(e) => echecs.push(format!("{id} : refus inattendu « {} » ({e})", e.code())),
            }
        }
    }
    assert!(total >= 500, "au moins cinq cents vecteurs, {total} lus");
    assert!(
        echecs.is_empty(),
        "{} vecteurs sur {total} diffèrent :\n{}",
        echecs.len(),
        echecs.join("\n")
    );
    println!("parité : {total} vecteurs dans {} fichiers", fichiers.len());
}
