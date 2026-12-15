//! Ce que fait chaque outil, sans rien savoir du protocole : des fonctions
//! de `booklibre-core`, appelées dans les racines, sur le chemin d'écriture.
//! Les planches, les cases et les objets se comptent à partir de 1, les
//! longueurs se donnent dans le repère de `repere` (millimètres, origine en
//! haut à gauche).

use crate::ecriture;
use crate::en;
use crate::erreur::{indice, Erreur};
use crate::ops::{self, Ctx, Op};
use crate::racines::Racines;
use crate::repere::{self, Repere};
use booklibre_core::edition;
use booklibre_core::model::{Album, Contenu};
use booklibre_core::pdf::Rect;
use booklibre_core::printer::PrinterProfile;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub enum Reponse {
    Json(Value),
    Image { png: Vec<u8>, texte: String },
}

pub type R = Result<Reponse, Erreur>;

fn ok(v: Value) -> R {
    Ok(Reponse::Json(v))
}

fn chemin(p: &Path) -> String {
    p.to_string_lossy().to_string()
}

fn nom_du_dossier(dir: &Path) -> String {
    dir.file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default()
}

fn profil(id: Option<&str>) -> Result<&'static PrinterProfile, Erreur> {
    let id = id.unwrap_or(booklibre_core::printer::PROFIL_DEFAUT);
    PrinterProfile::par_id(id).ok_or_else(|| {
        Erreur::new(
            "unknown_printer_profile",
            format!(
                "unknown printer profile: {id} (known: {})",
                PrinterProfile::tous()
                    .iter()
                    .map(|p| p.id)
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        )
    })
}

fn langue(code: Option<&str>) -> Result<booklibre_core::langue::Langue, Erreur> {
    let code = code.unwrap_or("fr");
    booklibre_core::langue::Langue::par_code(code)
        .ok_or_else(|| Erreur::argument("language", format!("{code:?} is not known: fr or en")))
}

fn densite(id: &str) -> Result<booklibre_core::layout::Densite, Erreur> {
    booklibre_core::layout::Densite::par_id(id).ok_or_else(|| {
        Erreur::argument(
            "density",
            format!("{id:?} is not known: aeree, equilibree or dense"),
        )
    })
}

/// Les dates de la première et de la dernière photo, quand la composition les a
/// notées (`colophon`).
fn dates(a: &Album) -> (Option<String>, Option<String>) {
    match &a.colophon {
        Some(f) => (
            f.debut.map(|d| d.format("%Y-%m-%d").to_string()),
            f.fin.map(|d| d.format("%Y-%m-%d").to_string()),
        ),
        None => (None, None),
    }
}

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
                Ok(a) => {
                    let (premiere, derniere) = dates(&a);
                    json!({
                        "folder": nom_du_dossier(&dir),
                        "path": chemin(&dir),
                        "title": a.title,
                        "format": booklibre_core::format::nom(a.trim_mm),
                        "spreads": a.spreads.len(),
                        "first_photo_date": premiere,
                        "last_photo_date": derniere,
                        "modified": quand,
                        "open_in_app": booklibre_core::ouvert::ouvert_ailleurs(&dir).is_some(),
                    })
                }
                Err(e) => json!({
                    "folder": nom_du_dossier(&dir), "path": chemin(&dir),
                    "modified": quand, "problem": e.message,
                }),
            };
            (modif, v)
        })
        .collect();
    albums.sort_by_key(|b| std::cmp::Reverse(b.0));
    ok(json!({
        "roots": racines.liste().iter().map(|r| chemin(r)).collect::<Vec<_>>(),
        "albums": albums.into_iter().map(|(_, v)| v).collect::<Vec<_>>(),
        "note": "Name an album by its `folder` (or its absolute `path`) in every other tool.",
    }))
}

fn type_d_objet(c: &Contenu) -> &'static str {
    match c {
        Contenu::Texte { .. } => "text",
        Contenu::Ornement { .. } => "ornament",
        Contenu::Sticker { .. } => "sticker",
        _ => "map",
    }
}

pub fn read_album(racines: &Racines, album: &str) -> R {
    let dir = racines.album(album)?;
    let a = ecriture::lire(&dir)?;
    let slots = || a.spreads.iter().flat_map(|s| s.slots.iter());
    let numeros = |f: &dyn Fn(&booklibre_core::model::Spread) -> bool| -> Vec<usize> {
        a.spreads
            .iter()
            .enumerate()
            .filter(|(_, s)| f(s))
            .map(|(i, _)| i + 1)
            .collect()
    };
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
    let (premiere, derniere) = dates(&a);
    let planches: Vec<Value> = a
        .spreads
        .iter()
        .enumerate()
        .map(|(i, s)| {
            json!({
                "spread": i + 1,
                "layout": s.template,
                "photos": s.slots.len(),
                "free_objects": s.objets.len(),
                "edited": s.edited,
                "locked": s.locked,
            })
        })
        .collect();
    let avec_fond: Vec<Value> = a
        .spreads
        .iter()
        .enumerate()
        .filter(|(_, s)| s.fond_gauche.is_some() || s.fond_droite.is_some())
        .map(|(i, s)| json!({"spread": i + 1, "left": s.fond_gauche, "right": s.fond_droite}))
        .collect();
    ok(json!({
        "folder": nom_du_dossier(&dir),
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
        "first_photo_date": premiere,
        "last_photo_date": derniere,
        "spreads": a.spreads.len(),
        "photos": slots().count(),
        "photo_captions": slots().filter(|s| s.caption.as_deref().is_some_and(|c| !c.is_empty())).count(),
        "captions_setting": a.legendes,
        "chapters": chapitres,
        "edited_spreads": numeros(&|s| s.edited),
        "locked_spreads": numeros(&|s| s.locked),
        "cover": a.cover.as_ref().map(|c| json!({
            "title": c.title, "subtitle": c.subtitle, "back_text": c.back_text,
            "photo": c.photo.as_ref().map(|p| &p.src), "background": c.fond,
        })),
        "half_title": edition::has_garde(&a),
        "colophon": edition::has_colophon(&a),
        "page_backgrounds": avec_fond,
        "adjusted_photos": a.reglages.len(),
        "spread_list": planches,
        "open_in_app": booklibre_core::ouvert::ouvert_ailleurs(&dir).is_some(),
    }))
}

pub fn read_spread(racines: &Racines, album: &str, spread: usize) -> R {
    let dir = racines.album(album)?;
    let a = ecriture::lire(&dir)?;
    let i = indice("spread", spread, a.spreads.len())?;
    let g = booklibre_core::pdf::geometry(&a);
    let rep = Repere::de(&g);
    // La même source que `--dump-scene`.
    let sc = booklibre_core::scene::album(&a).swap_remove(i);
    let s = &a.spreads[i];
    let mut scene = serde_json::to_value(&sc).unwrap_or(Value::Null);
    repere::scene_haut_gauche(&mut scene, &rep);
    // La boîte de chaque case, et ce que le moteur a replié pour chaque bloc.
    let mut cases: std::collections::BTreeMap<usize, Value> = Default::default();
    let mut blocs: std::collections::BTreeMap<usize, (bool, bool)> = Default::default();
    for o in &sc.objects {
        match &o.role {
            booklibre_core::scene::Role::Photo { cell, .. } => {
                cases.insert(*cell, rep.boite_json(&o.rect));
            }
            booklibre_core::scene::Role::FreeText {
                index,
                overflow,
                trop_large,
                ..
            } => {
                blocs.insert(*index, (*overflow, *trop_large));
            }
            _ => {}
        }
    }
    let objets: Vec<Value> = s
        .objets
        .iter()
        .enumerate()
        .map(|(k, o)| {
            let mut v = json!({
                "object": k + 1,
                "kind": type_d_objet(&o.contenu),
                "box": rep.boite_json(&Rect { x: o.x, y: o.y, w: o.w, h: o.h }),
                "angle": o.angle,
                "color": o.couleur,
            });
            match &o.contenu {
                Contenu::Texte {
                    texte,
                    taille_pt,
                    alignement,
                    ..
                } => {
                    v["text"] = json!(texte);
                    v["size_pt"] = json!(taille_pt);
                    v["align"] = json!(match alignement {
                        booklibre_core::model::Alignement::Gauche => "left",
                        booklibre_core::model::Alignement::Centre => "center",
                        booklibre_core::model::Alignement::Droite => "right",
                    });
                    if let Some((trop_haut, trop_large)) = blocs.get(&k) {
                        v["text_overflows_box"] = json!(trop_haut);
                        v["word_wider_than_box"] = json!(trop_large);
                    }
                }
                Contenu::Ornement { pack, id } | Contenu::Sticker { pack, id } => {
                    v["pack"] = json!(pack);
                    v["id"] = json!(id);
                }
                _ => {}
            }
            v
        })
        .collect();
    let pages = |droite| {
        edition::gardes_de_pose(&a, i, droite)
            .map(|g| rep.boite_json(&g.page))
            .unwrap_or(Value::Null)
    };
    let slots: Vec<Value> = s
        .slots
        .iter()
        .enumerate()
        .map(|(k, sl)| {
            json!({
                "slot": k + 1, "src": sl.src, "caption": sl.caption, "mention": sl.mention,
                "focal": sl.focal, "zoom": sl.zoom, "box": cases.get(&k),
                "adjustments": a.reglages.get(&sl.src).map(|r| json!({
                    "exposure": r.expo, "contrast": r.contraste, "black_and_white": r.nb,
                })),
            })
        })
        .collect();
    ok(json!({
        "spread": spread,
        "layout": s.template,
        "edited": s.edited,
        "locked": s.locked,
        "chapter_title": s.caption,
        "page_text": s.text,
        "background": {"left": s.fond_gauche, "right": s.fond_droite},
        "units": repere::UNITES,
        "sheet": {
            "w": repere::arrondi(g.media_w), "h": repere::arrondi(g.media_h),
            "bleed": g.bleed, "fold_x": repere::arrondi(g.media_w / 2.0),
            "left_page_content": pages(false), "right_page_content": pages(true),
        },
        "slots": slots,
        "free_objects": objets,
        "scene": scene,
    }))
}

/// Les arguments de `view_spread` au-delà de l'album et de la planche.
pub struct Regard<'a> {
    /// `pdf` (le vrai rendu, par défaut) ou `mockup`.
    pub mode: Option<&'a str>,
    /// Une région à inspecter, en mm, repère des outils.
    pub zoom: Option<crate::rendu::Region>,
}

fn mode_vrai(mode: Option<&str>, zoom: bool) -> Result<bool, Erreur> {
    match mode {
        None | Some("pdf") => Ok(true),
        Some("mockup") if zoom => Err(Erreur::argument(
            "zoom",
            "needs the real render: drop `zoom`, or use mode \"pdf\" (the default). The mockup has no detail to inspect.",
        )),
        Some("mockup") => Ok(false),
        Some(_) => Err(Erreur::argument(
            "mode",
            "is not known: \"pdf\" (the real page, default) or \"mockup\" (fast, no fonts).",
        )),
    }
}

fn reel(e: String) -> Erreur {
    Erreur::new(
        "render_error",
        format!("{e}. Try mode \"mockup\" for a rough look, or fix the album (missing photos?)."),
    )
}

pub fn view_spread(racines: &Racines, album: &str, spread: usize, regard: Regard<'_>) -> R {
    let dir = racines.album(album)?;
    let a = ecriture::lire(&dir)?;
    let i = indice("spread", spread, a.spreads.len())?;
    if let Some(z) = &regard.zoom {
        if ![z.x, z.y, z.w, z.h].iter().all(|v| v.is_finite()) || z.w <= 0.0 || z.h <= 0.0 {
            return Err(Erreur::argument(
                "zoom",
                "needs finite x, y and a positive w, h, in mm from the TOP-LEFT of the spread sheet.",
            ));
        }
    }
    // Sans mode demandé ni zoom, un rendu réel impossible (les originaux ne
    // sont pas là : album composé depuis des fiches, disque absent) retombe sur
    // la maquette, en le disant. Un mode ou un zoom demandé explicitement refuse.
    let explicite = regard.mode.is_some() || regard.zoom.is_some();
    let mut repli: Option<String> = None;
    let vrai = if mode_vrai(regard.mode, regard.zoom.is_some())? {
        match crate::rendu::planche(&dir, &a, i, regard.zoom) {
            Ok(v) => Some(v),
            Err(e) if explicite => return Err(reel(e)),
            Err(e) => {
                repli = Some(e);
                None
            }
        }
    } else {
        None
    };
    if let Some(v) = vrai {
        let zone = &v.region;
        let texte = format!(
            "REAL RENDER: this is the page the printer would get, rasterised from the PDF the \
             engine writes (fonts, colours and crops as in the export; photos at {} dpi). \
             Spread {spread}, {}×{} px, one pixel is {:.4} mm. Region shown: x {:.1}, y {:.1}, \
             {:.1} × {:.1} mm of the {:.1} × {:.1} mm sheet (bleed included; the trim is inside it). \
             Coordinates are mm from the top-left of the sheet, as in read_spread. Ink: {:.1} % \
             of the pixels are not white. {} in {:.1} s. Pass `zoom` {{x, y, w, h}} (mm) to inspect \
             a detail, `mode: \"mockup\"` for the quick sketch.",
            if regard.zoom.is_some() { 300 } else { 150 },
            v.largeur,
            v.hauteur,
            v.mm_par_px,
            zone.x,
            zone.y,
            zone.w,
            zone.h,
            v.feuille.0,
            v.feuille.1,
            v.encre,
            if v.depuis_le_cache { "From the cache" } else { "Rendered" },
            v.duree_s,
        );
        return Ok(Reponse::Image { png: v.png, texte });
    }
    let m = crate::maquette::rendre(&dir, &a, i).map_err(|e| Erreur::new("render_error", e))?;
    let pourquoi = repli
        .map(|e| format!("The real render is not possible here ({e}), so this is the mockup. "))
        .unwrap_or_default();
    let texte = format!(
        "{pourquoi}MOCKUP, not the printed page (view_spread without `mode` gives the real render \
         when the original photos are on disk): photos are their thumbnails at their crop, without colour adjustments; texts and free \
         objects are numbered colour blocks, with no font rendering; the dotted frame is the trim, \
         the dotted vertical line the fold. {}×{} px, so one pixel is {:.4} mm; coordinates in the \
         block list below follow the image ({}).\nBlocks: {}",
        m.largeur,
        m.hauteur,
        booklibre_core::pdf::geometry(&a).media_w / f64::from(m.largeur),
        repere::UNITES,
        serde_json::to_string(&m.legende).unwrap_or_default()
    );
    Ok(Reponse::Image { png: m.png, texte })
}

/// Le message d'une couverture presque blanche (la planche partie blanche du
/// 21/09 : 0,12 % d'encre, et personne ne l'avait vu).
fn avertir_couverture(encre: f64) -> Option<Value> {
    (encre < crate::rendu::SEUIL_COUVERTURE).then(|| {
        json!({
            "code": "cover_nearly_blank",
            "message": format!(
                "Only {encre:.1} % of the cover is not white (under {} %): a cover with no photo, \
                 no background colour and little text prints almost blank. Check set_cover \
                 (title, photo) and set_background with target \"cover\", then view_cover.",
                crate::rendu::SEUIL_COUVERTURE
            ),
        })
    })
}

pub fn view_cover(racines: &Racines, album: &str, profile: Option<&str>) -> R {
    let dir = racines.album(album)?;
    let p = profil(profile)?;
    let a = ecriture::lire(&dir)?;
    let v = crate::rendu::couverture(&dir, &a, p).map_err(reel)?;
    let avert = avertir_couverture(v.encre);
    let texte = format!(
        "REAL RENDER of the whole cover sheet for {}: back cover, spine and front, flat, as the \
         printer would receive it. {}×{} px, one pixel is {:.4} mm; the sheet is {:.1} × {:.1} mm, \
         coordinates from its top-left. cover_ink_percent: {:.1}.{} {} in {:.1} s.",
        p.id,
        v.largeur,
        v.hauteur,
        v.mm_par_px,
        v.feuille.0,
        v.feuille.1,
        v.encre,
        avert
            .as_ref()
            .map(|w| format!(
                " WARNING cover_nearly_blank: {}",
                w["message"].as_str().unwrap_or("")
            ))
            .unwrap_or_default(),
        if v.depuis_le_cache {
            "From the cache"
        } else {
            "Rendered"
        },
        v.duree_s,
    );
    Ok(Reponse::Image { png: v.png, texte })
}

pub fn preflight(racines: &Racines, album: &str, profile: Option<&str>) -> R {
    let dir = racines.album(album)?;
    let p = profil(profile)?;
    // Comme la fenêtre : l'album seul, sans juger les PDF posés à côté.
    let rapport = booklibre_core::prevol::prevol_album(&dir, p).map_err(Erreur::moteur)?;
    ok(json!({"profile": p.id, "report": en::prevol(&rapport), "note": en::NOTE_PREVOL}))
}

pub fn list_reserve(racines: &Racines, album: &str, spread: Option<usize>) -> R {
    let dir = racines.album(album)?;
    let a = ecriture::lire(&dir)?;
    match spread {
        Some(n) => {
            let i = indice("spread", n, a.spreads.len())?;
            let r = booklibre_core::reserve::reserve_classee(&dir, &a, i, None)
                .map_err(Erreur::moteur)?;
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
            let entrees = ops::reserve(&dir, &a);
            ok(json!({
                "photos": entrees.iter().enumerate().map(|(k, e)| json!({
                    "rank": k + 1,
                    "src": e.src,
                    "reason": if e.manual { "removed_by_hand" } else { e.reason.as_str() },
                    "kept_instead": e.kept,
                })).collect::<Vec<_>>(),
                "note": "Every photo the album does not show: left out by the composition (with \
                         its reason) or removed by hand. Pass `spread` for the reserve ranked for \
                         one spread. add_photo, place_photo and rescue_photo take `src` from here.",
            }))
        }
    }
}

pub fn list_layouts(
    racines: &Racines,
    album: &str,
    spread: usize,
    include_smaller: bool,
    limit: Option<usize>,
) -> R {
    let dir = racines.album(album)?;
    let a = ecriture::lire(&dir)?;
    let i = indice("spread", spread, a.spreads.len())?;
    let s = &a.spreads[i];
    let n = s.slots.len();
    let choix = edition::template_choices(s);
    // Sans vignettes, la forme des photos ne se lit pas : pas de note.
    let notes: Option<std::collections::HashMap<String, f64>> =
        if n > 0 && dir.join("thumbs.json").is_file() {
            let srcs: Vec<String> = s.slots.iter().map(|x| x.src.clone()).collect();
            booklibre_core::gabarit::compatibles_srcs(&dir, &srcs)
                .ok()
                .map(|v| v.into_iter().map(|(k, t)| (k.to_string(), t)).collect())
        } else {
            None
        };
    let mut liste: Vec<Value> = choix
        .iter()
        .filter(|(nom, cap)| include_smaller || *cap == n || *nom == s.template)
        .map(|(nom, cap)| {
            json!({
                "layout": nom,
                "cells": cap,
                "betrayal": notes.as_ref().and_then(|m| m.get(nom)),
                "fits_photo_shapes": notes.as_ref().map(|m| m.contains_key(nom)),
            })
        })
        .collect();
    if notes.is_some() {
        // Les gabarits qui épousent les photos d'abord, le moins infidèle en tête.
        liste.sort_by(|x, y| {
            let t = |v: &Value| v["betrayal"].as_f64().unwrap_or(f64::INFINITY);
            t(x).total_cmp(&t(y))
        });
    }
    let total = liste.len();
    liste.truncate(limit.unwrap_or(30));
    ok(json!({
        "spread": spread,
        "current_layout": s.template,
        "photos_on_spread": n,
        "total_matching": total,
        "layouts": liste,
        "note": "change_layout accepts exactly these names (and, with include_smaller, the ones \
                 with fewer cells, which drop photos). `betrayal` 0 is a perfect fit for the \
                 photos' shapes; it is null when the album has no thumbnails.",
    }))
}

pub fn list_decor(kind: Option<&str>, theme: Option<&str>) -> R {
    let c = edition::catalogue();
    let garde = |themes: &[String]| theme.is_none_or(|t| themes.iter().any(|x| x == t));
    let stickers = matches!(kind, None | Some("stickers"));
    let ornements = matches!(kind, None | Some("ornaments"));
    if !stickers && !ornements {
        return Err(Erreur::argument(
            "kind",
            "is not known: stickers or ornaments (or absent for both).",
        ));
    }
    let themes: Vec<String> = booklibre_core::theme::themes()
        .iter()
        .map(|t| t.id.clone())
        .collect();
    ok(json!({
        "themes": themes,
        "stickers": if stickers { c.stickers.iter().filter(|s| garde(&s.themes)).map(|s| json!({
            "pack": s.pack, "sticker": s.id, "title": s.titre_en, "title_fr": s.titre_fr,
            "width_over_height": repere::arrondi(s.rapport), "themes": s.themes,
        })).collect::<Vec<_>>() } else { vec![] },
        "ornaments": if ornements { c.ornements.iter().filter(|o| garde(&o.themes)).map(|o| json!({
            "ornament": o.id, "family": o.famille, "title": o.titre_en, "title_fr": o.titre_fr,
            "width_over_height": repere::arrondi(o.rapport), "themes": o.themes,
        })).collect::<Vec<_>>() } else { vec![] },
        "note": "add_sticker takes `sticker` (and `pack`, default booklibre); add_ornament takes \
                 `ornament`. `themes` lists the themes that feature the item first; an empty list \
                 means it is in the general catalogue only. `width_over_height` is the shape of \
                 the drawing: pass `width` and the height follows.",
    }))
}

pub fn history(racines: &Racines, album: &str) -> R {
    let dir = racines.album(album)?;
    let i = ecriture::charger(&dir);
    let ligne = |e: &ecriture::Entree| json!({"id": e.id, "at": e.at, "tool": e.tool, "summary": e.summary});
    ok(json!({
        "undo": i.undo.iter().rev().map(ligne).collect::<Vec<_>>(),
        "redo": i.redo.iter().rev().map(ligne).collect::<Vec<_>>(),
        "kept": ecriture::GARDER,
        "note": "`undo` lists the states undo walks back through, newest first: each entry is the \
                 album as it was just BEFORE that tool ran. `redo` appears after an undo and is \
                 emptied by any new write.",
    }))
}

// ---------------------------------------------------------------------------
// Écriture
// ---------------------------------------------------------------------------

/// Une écriture qui a migré le schéma le dit.
fn migration_dite(r: &mut Value, de: Option<u32>) {
    if let Some(v) = de {
        r["migrated_from_schema"] = json!(v);
    }
}

/// Une ou plusieurs opérations, tout ou rien, un seul instantané d'historique.
pub fn ecrire(racines: &Racines, album: &str, outil: &str, ops_: Vec<Op>) -> R {
    let dir = racines.album(album)?;
    let resume = if ops_.len() == 1 {
        ops_[0].resume()
    } else {
        format!(
            "{} operations: {}",
            ops_.len(),
            ops_.iter().map(Op::nom).collect::<Vec<_>>().join(", ")
        )
    };
    let ctx = Ctx { dir: &dir };
    let t = ecriture::retoucher(&dir, outil, &resume, |a| ops::lot(&ctx, a, &ops_))?;
    let (rapports, change, id) = (t.resultat, t.change, t.id);
    if ops_.len() == 1 {
        let mut r = rapports.into_iter().next().unwrap_or(Value::Null);
        r["changed"] = json!(change);
        r["history_id"] = json!(id);
        migration_dite(&mut r, t.migre_de);
        return ok(r);
    }
    let mut r = json!({
        "applied": ops_.len(),
        "changed": change,
        "history_id": id,
        "operations": rapports,
    });
    migration_dite(&mut r, t.migre_de);
    ok(r)
}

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
        .map_err(|e| Erreur::argument("photos", format!("{}: {e}", c.photos)))?;
    if !photos.is_dir() {
        return Err(Erreur::argument(
            "photos",
            format!("{}: not a folder", c.photos),
        ));
    }
    // Les mêmes défauts que la CLI.
    let trim = booklibre_core::format::parse(c.format.unwrap_or("carre-21")).map_err(|e| {
        Erreur::argument(
            "format",
            format!(
                "{e:#}. Known: carre-21, carre-30, portrait-20x25, portrait-a4, paysage-a4, \
                 paysage-28x21, or WIDTHxHEIGHT in millimetres."
            ),
        )
    })?;
    let densite = densite(c.density.unwrap_or("equilibree"))?;
    let spreads = c.spreads.unwrap_or(48);
    if spreads == 0 {
        return Err(Erreur::argument("spreads", "must be at least 1"));
    }
    let langue = langue(c.language)?;
    let nom = photos
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "album".into());
    let out = racines.nouveau(c.out, &nom)?;
    std::fs::create_dir_all(&out)
        .map_err(|e| Erreur::new("io_error", format!("{}: {e}", out.display())))?;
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
    .map_err(Erreur::moteur)?;
    ok(json!({
        "folder": nom_du_dossier(&out),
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
        .map_err(|e| Erreur::argument("format", format!("{e:#}")))?;
    let densite = density.map(densite).transpose()?;
    let langue = langue(language)?;
    let _verrou = ecriture::verrouiller(&dir)?;
    ecriture::verifier_libre(&dir)?;
    // Ce que le disque porte avant : un échec le remet tel quel, migration comprise.
    let avant = std::fs::read(dir.join("album.json")).ok();
    let migre_de = ecriture::migrer_sur_disque(&dir)?;
    let id = ecriture::instantane(&dir, "recompose_album", "recompose_album")?;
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
        // Rien n'a été écrit : l'instantané qui vient d'être posé ne décrit
        // aucun changement, il s'en va.
        ecriture::retirer_instantane(&dir, id);
        if let Some(b) = &avant {
            let _ = std::fs::write(dir.join("album.json"), b);
        }
        Erreur::moteur(e)
    })?;
    ok(json!({
        "migrated_from_schema": migre_de,
        "spreads": r.album.spreads.len(),
        "kept_spreads": booklibre_core::recomposition::planches_gardees(&r.album),
        "format": booklibre_core::format::nom(r.album.trim_mm),
        "density": r.album.densite.id(),
        "history_id": id,
        "note": "Spreads edited or locked by hand were kept; everything else was recomposed. `undo` brings the album back.",
    }))
}

pub fn set_theme(racines: &Racines, album: &str, theme: Option<&str>, language: Option<&str>) -> R {
    use booklibre_core::theme;
    let dir = racines.album(album)?;
    let theme = theme.filter(|t| !t.is_empty() && *t != "none");
    let nouveau = match theme {
        None => None,
        Some(id) => Some(theme::par_id(id).ok_or_else(|| {
            Erreur::new(
                "unknown_theme",
                format!(
                    "unknown theme: {id} (known: {}, or none)",
                    theme::themes()
                        .iter()
                        .map(|t| t.id.as_str())
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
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
    let t = ecriture::retoucher(
        &dir,
        "set_theme",
        &format!("set_theme {}", theme.unwrap_or("none")),
        |a| {
            // `theme.ts::changerDeTheme` : retirer l'ancien, poser le nouveau.
            let ancien = a.theme.as_deref().and_then(theme::par_id);
            let sans = match ancien {
                Some(t) => {
                    let faces =
                        theme::decrire_polices(t, &installees(t)).map_err(Erreur::moteur)?;
                    theme::retirer_theme(a, t, &faces)
                }
                None => a.clone(),
            };
            let mut avec = match nouveau {
                Some(t) => {
                    // L'effet de bord unique : les faces du thème à côté de l'album.
                    let faces = theme::poser_polices_atomique(&dir, t, &installees(t))
                        .map_err(Erreur::moteur)?;
                    theme::appliquer_theme(&sans, t, &faces)
                }
                None => sans.clone(),
            };
            if let (Some(l), Some(lg), None) =
                (langue, avec.legendes.as_mut(), sans.legendes.as_ref())
            {
                lg.langue = l;
            }
            let legendes_changent = serde_json::to_value(avec.legendes.as_ref()).ok()
                != serde_json::to_value(a.legendes.as_ref()).ok();
            if legendes_changent && Path::new(&avec.root).is_dir() {
                booklibre_core::legende::poser_mentions(&mut avec);
            }
            *a = avec;
            Ok(())
        },
    )?;
    let (change, id) = (t.change, t.id);
    let mut r = json!({
        "theme": theme,
        "changed": change,
        "history_id": id,
        "note": "A theme copies its fonts, backgrounds, captions setting and density into the album. \
                 It does not recompose: a new density, or the scrapbook layouts a theme asks for, \
                 come with the next recompose_album.",
    });
    migration_dite(&mut r, t.migre_de);
    ok(r)
}

fn hex(octets: &[u8]) -> String {
    octets.iter().map(|b| format!("{b:02x}")).collect()
}

/// Un fichier livré : taille, SHA-256 (lu par tranches), pages.
fn fichier_livre(chemin_: &Path, pages: Option<usize>) -> Result<Value, Erreur> {
    use std::io::Read;
    let es = |e: std::io::Error| Erreur::new("io_error", format!("{}: {e}", chemin_.display()));
    let mut f = std::fs::File::open(chemin_).map_err(es)?;
    let mut sha = booklibre_core::export::Sha256::new();
    let mut tampon = vec![0u8; 1 << 20];
    let mut octets = 0u64;
    loop {
        let n = f.read(&mut tampon).map_err(es)?;
        if n == 0 {
            break;
        }
        sha.update(&tampon[..n]);
        octets += n as u64;
    }
    Ok(json!({
        "name": chemin_.file_name().map(|n| n.to_string_lossy().to_string()),
        "path": chemin(chemin_),
        "bytes": octets,
        "sha256": hex(&sha.finish()),
        "pages": pages,
    }))
}

pub fn export_pdf(racines: &Racines, album: &str, profile: Option<&str>) -> R {
    use booklibre_core::export;
    let debut = std::time::Instant::now();
    let dir = racines.album(album)?;
    let p = profil(profile)?;
    // Le verrou ne tient que la migration : un export dure, et n'écrit pas album.json.
    let migre_de = {
        let _verrou = ecriture::verrouiller(&dir)?;
        ecriture::migrer_sur_disque(&dir)?
    };
    let a = ecriture::lire(&dir)?;
    let mut ecrits: Vec<(PathBuf, &str)> = Vec::new();
    let interieur = booklibre_core::render_print_pdf(
        &dir,
        p,
        &dir.join(export::LIVRAISON_INTERIEUR),
        &|l| eprintln!("{l}"),
        &|| false,
    )
    .map_err(Erreur::moteur)?;
    export::noter(&dir, &a, export::LIVRAISON_INTERIEUR, p.id).map_err(Erreur::moteur)?;
    ecrits.push((interieur, export::LIVRAISON_INTERIEUR));
    if matches!(p.fichiers, booklibre_core::printer::Fichiers::Deux) {
        let couverture = booklibre_core::cover::render_cover_pdf(
            &dir,
            p,
            &dir.join(export::LIVRAISON_COUVERTURE),
        )
        .map_err(Erreur::moteur)?;
        export::noter(&dir, &a, export::LIVRAISON_COUVERTURE, p.id).map_err(Erreur::moteur)?;
        ecrits.push((couverture, export::LIVRAISON_COUVERTURE));
    }
    // L'encre de la couverture : le fichier qu'on vient d'écrire quand
    // l'imprimeur en prend un, sinon le rendu de la feuille à plat.
    let encre = match ecrits
        .iter()
        .find(|(_, n)| *n == export::LIVRAISON_COUVERTURE)
    {
        Some((chemin_, _)) => crate::rendu::encre_du_fichier(chemin_),
        None => crate::rendu::couverture(&dir, &a, p).map(|v| v.encre),
    }
    .map_err(reel)?;
    let avertissements: Vec<Value> = avertir_couverture(encre).into_iter().collect();
    // Le prévol relu sur les fichiers qui viennent d'être écrits.
    let rapport = booklibre_core::prevol::prevol(&dir, p).map_err(Erreur::moteur)?;
    let poses = booklibre_core::prevol::FichiersPoses::lire(&dir);
    let pages = |nom: &str| -> Option<usize> {
        let pose = if nom == export::LIVRAISON_INTERIEUR {
            poses.interieur.as_ref()
        } else {
            poses.couverture.as_ref()
        };
        match pose.map(|p| &p.lecture) {
            Some(booklibre_core::prevol::Lecture::Pages(v)) => Some(v.len()),
            _ => None,
        }
    };
    let mut fichiers = Vec::new();
    for (chemin_, nom) in &ecrits {
        fichiers.push(fichier_livre(chemin_, pages(nom))?);
    }
    ok(json!({
        "migrated_from_schema": migre_de,
        "files": fichiers,
        "profile": p.id,
        "duration_s": repere::arrondi(debut.elapsed().as_secs_f64()),
        "cover_ink_percent": repere::arrondi(encre),
        "warnings": avertissements,
        "preflight": en::prevol(&rapport),
        "note": en::NOTE_PREVOL,
    }))
}

fn entree_json(e: &ecriture::Entree) -> Value {
    json!({"id": e.id, "at": e.at, "tool": e.tool, "summary": e.summary})
}

pub fn undo(racines: &Racines, album: &str) -> R {
    let dir = racines.album(album)?;
    let e = ecriture::annuler(&dir)?;
    let i = ecriture::charger(&dir);
    ok(json!({
        "undone": entree_json(&e),
        "can_undo": i.undo.len(),
        "can_redo": i.redo.len(),
    }))
}

pub fn redo(racines: &Racines, album: &str) -> R {
    let dir = racines.album(album)?;
    let e = ecriture::refaire(&dir)?;
    let i = ecriture::charger(&dir);
    ok(json!({
        "redone": entree_json(&e),
        "can_undo": i.undo.len(),
        "can_redo": i.redo.len(),
    }))
}
