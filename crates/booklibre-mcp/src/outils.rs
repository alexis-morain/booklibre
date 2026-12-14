//! Ce que fait chaque outil, sans rien savoir du protocole : des fonctions
//! de `booklibre-core`, appelées dans les racines, sur le chemin d'écriture.
//! Les planches et les cases se comptent à partir de 1, comme dans la CLI.

use crate::ecriture;
use crate::racines::Racines;
use booklibre_core::model::Album;
use booklibre_core::printer::PrinterProfile;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub enum Reponse {
    Json(Value),
    Image { png: Vec<u8>, texte: String },
}

pub type R = Result<Reponse, String>;

fn ok(v: Value) -> R {
    Ok(Reponse::Json(v))
}

fn chemin(p: &Path) -> String {
    p.to_string_lossy().to_string()
}

/// La planche `n` (à partir de 1) en indice, ou un refus qui dit l'étendue.
fn indice(album: &Album, n: usize) -> Result<usize, String> {
    if n == 0 || n > album.spreads.len() {
        return Err(format!(
            "spread {n} out of range: this album has spreads 1 to {}",
            album.spreads.len()
        ));
    }
    Ok(n - 1)
}

fn profil(id: Option<&str>) -> Result<&'static PrinterProfile, String> {
    let id = id.unwrap_or(booklibre_core::printer::PROFIL_DEFAUT);
    PrinterProfile::par_id(id).ok_or_else(|| {
        format!(
            "unknown printer profile: {id} (known: {})",
            PrinterProfile::tous()
                .iter()
                .map(|p| p.id)
                .collect::<Vec<_>>()
                .join(", ")
        )
    })
}

fn langue(code: Option<&str>) -> Result<booklibre_core::langue::Langue, String> {
    let code = code.unwrap_or("fr");
    booklibre_core::langue::Langue::par_code(code)
        .ok_or_else(|| format!("unknown language: {code} (fr, en)"))
}

fn densite(id: &str) -> Result<booklibre_core::layout::Densite, String> {
    booklibre_core::layout::Densite::par_id(id)
        .ok_or_else(|| format!("unknown density: {id} (aeree, equilibree, dense)"))
}

fn erreur(e: anyhow::Error) -> String {
    format!("{e:#}")
}

/// Le rapport de prévol tel que le moteur le rend, plus un `slot` compté à
/// partir de 1 à côté de chaque `case` (que le moteur compte à partir de 0) :
/// c'est ce que `set_caption` attend. `planche` y compte déjà à partir de 1.
fn prevol_json(rapport: &booklibre_core::prevol::PrevolReport) -> Value {
    let mut v = serde_json::to_value(rapport).unwrap_or(Value::Null);
    if let Some(defauts) = v.get_mut("defauts").and_then(Value::as_array_mut) {
        for d in defauts {
            if let Some(c) = d.get("case").and_then(Value::as_u64) {
                d["slot"] = json!(c + 1);
            }
        }
    }
    v
}

const NOTE_PREVOL: &str = "`planche` is the spread number from 1, as in these tools; `case` is \
                           the engine's slot index from 0, and `slot` the same slot from 1, \
                           as set_caption takes it. `bloquant` issues stop the printer; the \
                           others are warnings, or (resolution) the author's call.";

// ---------------------------------------------------------------------------
// Lecture
// ---------------------------------------------------------------------------

pub fn list_albums(racines: &Racines) -> R {
    let mut albums: Vec<(Option<std::time::SystemTime>, Value)> = racines
        .albums()
        .into_iter()
        .map(|dir| {
            let modif = std::fs::metadata(dir.join("album.json"))
                .and_then(|m| m.modified())
                .ok();
            let quand = modif.map(|t| {
                booklibre_core::chrono::DateTime::<booklibre_core::chrono::Local>::from(t)
                    .to_rfc3339()
            });
            let v = match ecriture::lire(&dir) {
                Ok(a) => json!({
                    "path": chemin(&dir),
                    "title": a.title,
                    "format": booklibre_core::format::nom(a.trim_mm),
                    "spreads": a.spreads.len(),
                    "modified": quand,
                    "open_in_app": booklibre_core::ouvert::ouvert_ailleurs(&dir).is_some(),
                }),
                Err(e) => json!({"path": chemin(&dir), "modified": quand, "problem": e}),
            };
            (modif, v)
        })
        .collect();
    albums.sort_by(|a, b| b.0.cmp(&a.0));
    ok(json!({
        "roots": racines.liste().iter().map(|r| chemin(r)).collect::<Vec<_>>(),
        "albums": albums.into_iter().map(|(_, v)| v).collect::<Vec<_>>(),
    }))
}

pub fn read_album(racines: &Racines, album: &str) -> R {
    let dir = racines.album(album)?;
    let a = ecriture::lire(&dir)?;
    let chapitres: Vec<Value> = a
        .spreads
        .iter()
        .enumerate()
        .filter_map(|(i, s)| {
            s.caption
                .as_ref()
                .filter(|c| !c.trim().is_empty())
                .map(|c| json!({"spread": i + 1, "title": c}))
        })
        .collect();
    let slots = || a.spreads.iter().flat_map(|s| s.slots.iter());
    ok(json!({
        "path": chemin(&dir),
        "title": a.title,
        "schema_version": a.version,
        "format": booklibre_core::format::nom(a.trim_mm),
        "trim_mm": {"w": a.trim_mm.w, "h": a.trim_mm.h},
        "bleed_mm": a.bleed_mm,
        "density": a.densite.id(),
        "theme": a.theme,
        "font": a.police.as_ref().map(|p| &p.nom),
        "title_font": a.police_titres.as_ref().map(|p| &p.nom),
        "spreads": a.spreads.len(),
        "photos": slots().count(),
        "photo_captions": slots().filter(|s| s.caption.as_deref().is_some_and(|c| !c.is_empty())).count(),
        "captions_setting": a.legendes,
        "chapters": chapitres,
        "edited_spreads": a.spreads.iter().filter(|s| s.edited).count(),
        "locked_spreads": a.spreads.iter().filter(|s| s.locked).count(),
        "cover": a.cover.as_ref().map(|c| json!({
            "title": c.title, "subtitle": c.subtitle,
            "photo": c.photo.as_ref().map(|p| &p.src), "background": c.fond,
        })),
        "open_in_app": booklibre_core::ouvert::ouvert_ailleurs(&dir).is_some(),
    }))
}

pub fn read_spread(racines: &Racines, album: &str, spread: usize) -> R {
    let dir = racines.album(album)?;
    let a = ecriture::lire(&dir)?;
    let i = indice(&a, spread)?;
    // La même source que `--dump-scene`.
    let scene = booklibre_core::scene::album(&a).swap_remove(i);
    let s = &a.spreads[i];
    let g = booklibre_core::pdf::geometry(&a);
    ok(json!({
        "spread": spread,
        "template": s.template,
        "edited": s.edited,
        "locked": s.locked,
        "chapter_title": s.caption,
        "slots": s.slots.iter().enumerate().map(|(k, sl)| json!({
            "slot": k + 1, "src": sl.src, "caption": sl.caption, "mention": sl.mention,
            "focal": sl.focal, "zoom": sl.zoom,
        })).collect::<Vec<_>>(),
        "background": {"left": s.fond_gauche, "right": s.fond_droite},
        "units": "millimetres, origin at the bottom-left of the spread's media box (bleed included); the fold is at x = media_w / 2",
        "media_mm": {"w": g.media_w, "h": g.media_h, "bleed": g.bleed},
        "scene": scene,
    }))
}

pub fn view_spread(racines: &Racines, album: &str, spread: usize) -> R {
    let dir = racines.album(album)?;
    let a = ecriture::lire(&dir)?;
    let i = indice(&a, spread)?;
    let m = crate::maquette::rendre(&dir, &a, i)?;
    let texte = format!(
        "This is a mockup of spread {spread}, not the printed page: the PDF is the reference \
         (export_pdf). Photos are their thumbnails at their crop, without colour adjustments; \
         texts and free objects are numbered colour blocks, with no font rendering; the dotted \
         frame is the trim, the dotted vertical line the fold. {}×{} px.\nBlocks: {}",
        m.largeur,
        m.hauteur,
        serde_json::to_string(&m.legende).unwrap_or_default()
    );
    Ok(Reponse::Image { png: m.png, texte })
}

pub fn preflight(racines: &Racines, album: &str, profile: Option<&str>) -> R {
    let dir = racines.album(album)?;
    let p = profil(profile)?;
    // Comme la fenêtre : l'album seul, sans juger les PDF posés à côté.
    let rapport = booklibre_core::prevol::prevol_album(&dir, p).map_err(erreur)?;
    ok(json!({"profile": p.id, "report": prevol_json(&rapport), "note": NOTE_PREVOL}))
}

pub fn list_reserve(racines: &Racines, album: &str, spread: Option<usize>) -> R {
    let dir = racines.album(album)?;
    let a = ecriture::lire(&dir)?;
    match spread {
        Some(n) => {
            let i = indice(&a, n)?;
            let r = booklibre_core::reserve::reserve_classee(&dir, &a, i, None).map_err(erreur)?;
            ok(json!({
                "spread": n,
                "candidates": r.candidats.iter().enumerate().map(|(k, c)| {
                    let mut v = serde_json::to_value(c).unwrap_or(Value::Null);
                    v["rank"] = json!(k + 1);
                    v
                }).collect::<Vec<_>>(),
                "note": r.note,
            }))
        }
        None => {
            let curation: Vec<booklibre_core::model::Discard> =
                std::fs::read_to_string(dir.join("curation.json"))
                    .ok()
                    .and_then(|t| serde_json::from_str(&t).ok())
                    .unwrap_or_default();
            let posees: std::collections::HashSet<&str> = a
                .spreads
                .iter()
                .flat_map(|s| s.slots.iter().map(|sl| sl.src.as_str()))
                .collect();
            ok(json!({
                "discarded": curation.iter().filter(|d| !posees.contains(d.src.as_str()))
                    .enumerate().map(|(k, d)| json!({
                        "rank": k + 1, "src": d.src, "reason": d.reason, "kept_instead": d.kept,
                    })).collect::<Vec<_>>(),
                "note": "In curation order, with the reason the composition left each photo out. \
                         Pass `spread` for the reserve ranked for one spread.",
            }))
        }
    }
}

pub fn compatible_layouts(racines: &Racines, album: &str, spread: usize) -> R {
    let dir = racines.album(album)?;
    let a = ecriture::lire(&dir)?;
    let i = indice(&a, spread)?;
    let srcs: Vec<String> = a.spreads[i].slots.iter().map(|s| s.src.clone()).collect();
    if srcs.is_empty() {
        return Err(format!("spread {spread} has no photo"));
    }
    if !dir.join("thumbs.json").is_file() {
        return Err(
            "this album has no thumbnails (thumbs.json): compatible_layouts reads the \
                    photos' shapes from them. Recompose the album from its photos."
                .into(),
        );
    }
    let noms = booklibre_core::gabarit::compatibles_srcs(&dir, &srcs).map_err(erreur)?;
    ok(json!({
        "spread": spread,
        "current": a.spreads[i].template,
        "layouts": noms.iter().map(|(n, t)| json!({"name": n, "betrayal": t})).collect::<Vec<_>>(),
        "note": "Changing a spread's layout is not available in this version of the server.",
    }))
}

// ---------------------------------------------------------------------------
// Écriture
// ---------------------------------------------------------------------------

pub struct Composition<'a> {
    pub photos: &'a str,
    pub out: Option<&'a str>,
    pub format: Option<&'a str>,
    pub density: Option<&'a str>,
    pub spreads: Option<usize>,
    pub title: Option<&'a str>,
    pub language: Option<&'a str>,
}

pub fn compose_album(racines: &Racines, c: Composition) -> R {
    let photos = PathBuf::from(c.photos)
        .canonicalize()
        .map_err(|e| format!("photos {}: {e}", c.photos))?;
    if !photos.is_dir() {
        return Err(format!("photos {}: not a folder", c.photos));
    }
    // Les mêmes défauts que la CLI.
    let trim = booklibre_core::format::parse(c.format.unwrap_or("carre-21")).map_err(erreur)?;
    let densite = densite(c.density.unwrap_or("equilibree"))?;
    let spreads = c.spreads.unwrap_or(48);
    if spreads == 0 {
        return Err("spreads must be at least 1".into());
    }
    let langue = langue(c.language)?;
    let nom = photos
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "album".into());
    let out = racines.nouveau(c.out, &nom)?;
    std::fs::create_dir_all(&out).map_err(|e| format!("{}: {e}", out.display()))?;
    let rapport = booklibre_core::build_album(
        &photos,
        &out,
        booklibre_core::BuildOptions {
            title: c.title.map(str::to_string),
            spreads,
            trim,
            densite,
            langue,
            progress: Box::new(|l| eprintln!("{l}")),
            ..Default::default()
        },
    )
    .map_err(erreur)?;
    ok(json!({
        "album": chemin(&out),
        "spreads": rapport.album.spreads.len(),
        "photos_scanned": rapport.photos_scanned,
        "photos_kept": rapport.photos_kept,
        "chapters": rapport.chapters,
        "too_small": rapport.trop_petites,
        "empty_chapters": rapport.chapitres_vides,
        "preview_pdf": rapport.album_pdf.map(|p| chemin(&p)),
    }))
}

pub fn recompose_album(
    racines: &Racines,
    album: &str,
    format: Option<&str>,
    density: Option<&str>,
    language: Option<&str>,
) -> R {
    let dir = racines.album(album)?;
    let format = format
        .map(booklibre_core::format::parse)
        .transpose()
        .map_err(erreur)?;
    let densite = density.map(densite).transpose()?;
    let langue = langue(language)?;
    ecriture::preparer(&dir)?;
    ecriture::instantane(&dir)?;
    let r = booklibre_core::recomposition::recomposer(
        &dir,
        booklibre_core::recomposition::Recomposition {
            format,
            densite,
            langue,
            progress: Box::new(|l| eprintln!("{l}")),
            ..Default::default()
        },
    )
    .map_err(|e| {
        // Rien n'a été écrit : la copie qui vient d'être posée ne décrit aucun
        // changement, elle s'en va.
        if let Some(c) = ecriture::copies(&dir).pop() {
            let _ = std::fs::remove_file(c);
        }
        erreur(e)
    })?;
    ok(json!({
        "spreads": r.album.spreads.len(),
        "kept_spreads": booklibre_core::recomposition::planches_gardees(&r.album),
        "format": booklibre_core::format::nom(r.album.trim_mm),
        "density": r.album.densite.id(),
        "note": "Spreads edited or locked by hand were kept; everything else was recomposed. `undo` brings the album back.",
    }))
}

pub fn fill_empty_slots(racines: &Racines, album: &str) -> R {
    let dir = racines.album(album)?;
    let ((poses, restees, note), _) = ecriture::retoucher(&dir, |a| {
        let r = booklibre_core::reserve::remplir(&dir, a).map_err(erreur)?;
        // Les poses dans l'ordre que le moteur rend, comme
        // `reserve.ts::appliquerRemplissage` et `edits.ts::poserDansCase`.
        let mut presentes: std::collections::HashSet<String> = a
            .spreads
            .iter()
            .flat_map(|s| s.slots.iter().map(|sl| sl.src.clone()))
            .collect();
        let mut posees = 0usize;
        for p in &r.poses {
            if presentes.contains(&p.src) {
                continue;
            }
            let Some(s) = a.spreads.get_mut(p.planche) else {
                continue;
            };
            if s.locked || !s.text.as_deref().unwrap_or("").is_empty() {
                continue;
            }
            let slot = booklibre_core::model::Slot::new(p.src.clone(), p.focal);
            match &p.gabarit {
                Some(g) => {
                    let vide = s.template == "vide" && s.slots.is_empty() && s.objets.is_empty();
                    if !vide || p.cellule != 0 {
                        continue;
                    }
                    s.template = g.clone();
                    s.slots = vec![slot];
                }
                None => {
                    if s.template == "vide"
                        || p.cellule != s.slots.len()
                        || p.cellule >= booklibre_core::pdf::template_capacity(&s.template)
                    {
                        continue;
                    }
                    s.slots.push(slot);
                }
            }
            s.edited = true;
            presentes.insert(p.src.clone());
            posees += 1;
        }
        if posees > 0 && a.legendes.is_some() && Path::new(&a.root).is_dir() {
            booklibre_core::legende::poser_mentions(a);
        }
        Ok((posees, r.restees.len(), r.note))
    })?;
    ok(json!({"placed": poses, "left_empty": restees, "note": note}))
}

pub fn set_title(racines: &Racines, album: &str, title: &str) -> R {
    let dir = racines.album(album)?;
    let t = title.trim();
    if t.is_empty() {
        return Err("title: empty".into());
    }
    let (_, change) = ecriture::retoucher(&dir, |a| {
        // `edits.ts::renameAlbum` : une couverture sans titre à elle suit
        // l'album, et la première ligne du faux-titre suit le livre.
        let suivait = a.cover.as_ref().is_none_or(|c| c.title.trim() == a.title);
        a.title = t.to_string();
        if suivait {
            if let Some(c) = a.cover.as_mut() {
                c.title = t.to_string();
            }
        }
        let livre = a
            .cover
            .as_ref()
            .map(|c| c.title.trim().to_string())
            .filter(|c| !c.is_empty())
            .unwrap_or_else(|| a.title.clone());
        for s in a
            .spreads
            .iter_mut()
            .filter(|s| s.template == booklibre_core::garde::TEMPLATE)
        {
            let texte = s.text.clone().unwrap_or_default();
            let mut lignes: Vec<&str> = texte.split('\n').collect();
            if lignes[0] != livre {
                lignes[0] = &livre;
                s.text = Some(lignes.join("\n"));
            }
        }
        Ok(())
    })?;
    ok(json!({"title": t, "changed": change}))
}

pub fn set_caption(
    racines: &Racines,
    album: &str,
    spread: usize,
    slot: Option<usize>,
    text: &str,
) -> R {
    let dir = racines.album(album)?;
    let t = text.trim().to_string();
    let (quoi, change) = ecriture::retoucher(&dir, |a| {
        let i = indice(a, spread)?;
        let s = &mut a.spreads[i];
        let quoi = match slot {
            Some(k) => {
                let n = s.slots.len();
                let sl = k
                    .checked_sub(1)
                    .and_then(|k| s.slots.get_mut(k))
                    .ok_or_else(|| {
                        format!("slot {k} out of range: spread {spread} has slots 1 to {n}")
                    })?;
                if sl.caption.as_deref().unwrap_or("") == t {
                    return Ok("photo caption");
                }
                sl.caption = (!t.is_empty()).then(|| t.clone());
                "photo caption"
            }
            None => {
                if s.caption.as_deref().unwrap_or("") == t {
                    return Ok("chapter title");
                }
                s.caption = (!t.is_empty()).then(|| t.clone());
                "chapter title"
            }
        };
        s.edited = true;
        Ok(quoi)
    })?;
    ok(json!({"spread": spread, "slot": slot, "set": quoi, "text": t, "changed": change}))
}

pub fn set_theme(racines: &Racines, album: &str, theme: Option<&str>, language: Option<&str>) -> R {
    use booklibre_core::theme;
    let dir = racines.album(album)?;
    let theme = theme.filter(|t| !t.is_empty() && *t != "none");
    let nouveau = match theme {
        None => None,
        Some(id) => Some(theme::par_id(id).ok_or_else(|| {
            format!(
                "unknown theme: {id} (known: {}, or none)",
                theme::themes()
                    .iter()
                    .map(|t| t.id.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        })?),
    };
    let langue = language.map(|l| langue(Some(l))).transpose()?;
    // Comme `theme_faces` de l'app : les faces de la machine ne sont lues
    // que si le thème nomme une famille que le binaire ne porte pas.
    let installees = |t: &theme::Theme| {
        let besoin = [&t.police_texte, &t.police_titres]
            .into_iter()
            .flatten()
            .any(|n| theme::face_embarquee(n).is_none());
        if besoin {
            booklibre_core::font::installed()
        } else {
            Vec::new()
        }
    };
    let (_, change) = ecriture::retoucher(&dir, |a| {
        // `theme.ts::changerDeTheme` : retirer l'ancien, poser le nouveau.
        let ancien = a.theme.as_deref().and_then(theme::par_id);
        let sans = match ancien {
            Some(t) => {
                let faces = theme::decrire_polices(t, &installees(t)).map_err(erreur)?;
                theme::retirer_theme(a, t, &faces)
            }
            None => a.clone(),
        };
        let mut avec = match nouveau {
            Some(t) => {
                // L'effet de bord unique : les faces du thème à côté de l'album.
                let faces =
                    theme::poser_polices_atomique(&dir, t, &installees(t)).map_err(erreur)?;
                theme::appliquer_theme(&sans, t, &faces)
            }
            None => sans.clone(),
        };
        if let (Some(l), Some(lg), None) = (langue, avec.legendes.as_mut(), sans.legendes.as_ref())
        {
            lg.langue = l;
        }
        let legendes_changent =
            serde_json::to_value(&avec.legendes).ok() != serde_json::to_value(&a.legendes).ok();
        if legendes_changent && Path::new(&avec.root).is_dir() {
            booklibre_core::legende::poser_mentions(&mut avec);
        }
        *a = avec;
        Ok(())
    })?;
    ok(json!({
        "theme": theme,
        "changed": change,
        "note": "A theme copies its fonts, backgrounds, captions setting and density into the album. \
                 It does not recompose: a new density, or the scrapbook layouts a theme asks for, \
                 come with the next recompose_album.",
    }))
}

pub fn set_page_background(
    racines: &Racines,
    album: &str,
    spread: usize,
    side: &str,
    color: Option<&str>,
) -> R {
    let dir = racines.album(album)?;
    let champs: &[bool] = match side {
        "left" => &[true],
        "right" => &[false],
        "both" => &[true, false],
        _ => return Err(format!("side: {side} (left, right or both)")),
    };
    let couleur = match color {
        None => None,
        Some(c) => {
            let ok =
                c.len() == 7 && c.starts_with('#') && c[1..].chars().all(|h| h.is_ascii_hexdigit());
            if !ok {
                return Err(format!(
                    "color: {c} is not #rrggbb (or null for paper white)"
                ));
            }
            Some(c.to_ascii_lowercase())
        }
    };
    let (_, change) = ecriture::retoucher(&dir, |a| {
        let i = indice(a, spread)?;
        let s = &mut a.spreads[i];
        let mut touche = false;
        for &gauche in champs {
            let f = if gauche {
                &mut s.fond_gauche
            } else {
                &mut s.fond_droite
            };
            if f.as_deref().map(str::to_ascii_lowercase) != couleur {
                *f = couleur.clone();
                touche = true;
            }
        }
        if touche {
            s.edited = true;
        }
        Ok(())
    })?;
    ok(json!({"spread": spread, "side": side, "color": couleur, "changed": change}))
}

pub fn export_pdf(racines: &Racines, album: &str, profile: Option<&str>) -> R {
    use booklibre_core::export;
    let dir = racines.album(album)?;
    let p = profil(profile)?;
    let a = ecriture::preparer(&dir)?;
    let mut fichiers = Vec::new();
    let interieur = booklibre_core::render_print_pdf(
        &dir,
        p,
        &dir.join(export::LIVRAISON_INTERIEUR),
        &|l| eprintln!("{l}"),
        &|| false,
    )
    .map_err(erreur)?;
    export::noter(&dir, &a, export::LIVRAISON_INTERIEUR, p.id).map_err(erreur)?;
    fichiers.push(chemin(&interieur));
    if matches!(p.fichiers, booklibre_core::printer::Fichiers::Deux) {
        let couverture = booklibre_core::cover::render_cover_pdf(
            &dir,
            p,
            &dir.join(export::LIVRAISON_COUVERTURE),
        )
        .map_err(erreur)?;
        export::noter(&dir, &a, export::LIVRAISON_COUVERTURE, p.id).map_err(erreur)?;
        fichiers.push(chemin(&couverture));
    }
    // Le prévol relu sur les fichiers qui viennent d'être écrits.
    let rapport = booklibre_core::prevol::prevol(&dir, p).map_err(erreur)?;
    ok(json!({
        "files": fichiers,
        "profile": p.id,
        "preflight": prevol_json(&rapport),
        "note": NOTE_PREVOL,
    }))
}

pub fn undo(racines: &Racines, album: &str) -> R {
    let dir = racines.album(album)?;
    let copie = ecriture::annuler(&dir)?;
    ok(json!({
        "restored": copie.file_name().map(|n| n.to_string_lossy().to_string()),
        "left_in_history": ecriture::copies(&dir).len(),
    }))
}
