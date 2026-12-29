//! Ce que fait chaque outil, sans rien savoir du protocole : des fonctions
//! de `booklibre-core`, appelées dans les racines, sur le chemin d'écriture.
//! Les planches, les cases et les objets se comptent à partir de 1, les
//! longueurs se donnent dans le repère de `repere` (millimètres, origine en
//! haut à gauche).

use crate::app;
use crate::ecriture;
use crate::en;
use crate::erreur::{indice, Erreur};
use crate::libelles;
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
    Image {
        png: Vec<u8>,
        texte: String,
    },
    /// Un bloc de texte JSON, puis des images (l'aperçu d'un essai à blanc).
    JsonEtImages {
        v: Value,
        pngs: Vec<Vec<u8>>,
    },
}

/// Un essai à blanc : le geste s'applique en mémoire, rien ne s'écrit.
#[derive(Clone, Copy, Default)]
pub struct Essai {
    pub a_blanc: bool,
    pub apercu: bool,
}

impl Essai {
    fn verifier(self) -> Result<(), Erreur> {
        if self.apercu && !self.a_blanc {
            return Err(Erreur::argument(
                "preview",
                "needs dry_run: true. A preview draws what a dry run would do; a real write \
                 is seen with view_spread.",
            ));
        }
        Ok(())
    }
}

/// La réponse d'un essai à blanc : le rapport, `dry_run`, le diff, et, si on le
/// demande, les planches touchées dessinées depuis l'état en mémoire.
fn reponse_a_blanc(mut r: Value, dir: &Path, avant: &Album, apres: &Album, essai: Essai) -> R {
    let d = crate::essai::comparer(avant, apres);
    r["dry_run"] = json!(true);
    r["diff"] = d.json;
    if !essai.apercu {
        return ok(r);
    }
    let (resume, pngs) = crate::essai::apercu(dir, apres, &d.touchees);
    r["preview"] = resume;
    if pngs.is_empty() {
        return ok(r);
    }
    Ok(Reponse::JsonEtImages { v: r, pngs })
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
        Contenu::Forme { .. } => "shape",
        _ => "map",
    }
}

pub fn read_album(racines: &Racines, album: &str) -> R {
    let dir = racines.album(album)?;
    let a = app::lire_courant(&dir)?;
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
        "caption_size": a.taille_legendes,
        "caption_font": a.police_legendes.as_ref().map(|p| &p.nom),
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
            "title_font": c.title_police.as_ref().map(|p| &p.nom),
            "title_font_size_pt": c.title_taille_pt,
            "subtitle_font": c.subtitle_police.as_ref().map(|p| &p.nom),
            "subtitle_font_size_pt": c.subtitle_taille_pt,
            "back_font": c.back_police.as_ref().map(|p| &p.nom),
            "back_font_size_pt": c.back_taille_pt,
        })),
        "half_title": edition::has_garde(&a),
        "colophon": edition::has_colophon(&a),
        "page_backgrounds": avec_fond,
        "adjusted_photos": a.reglages.len(),
        "spread_list": planches,
        "open_in_app": booklibre_core::ouvert::ouvert_ailleurs(&dir).is_some(),
    }))
}

/// `read_map` : une carte de l'album, ses lieux par identifiant stable (C-s4).
pub fn read_map(racines: &Racines, album: &str, spread: usize, object: usize) -> R {
    let dir = racines.album(album)?;
    let a = app::lire_courant(&dir)?;
    let mut v = crate::ops::lire_carte(&a, &crate::ops::ReadMap { spread, object })?;
    // Le fond détaillé vit dans le dossier, pas dans l'album.
    let manque = booklibre_core::carte::fonds_refuses(&a, &dir)
        .into_iter()
        .find(|(i, k, _)| (i + 1, k + 1) == (spread, object))
        .map(|(_, _, refus)| refus);
    v["background_missing"] = serde_json::json!(manque);
    ok(v)
}

pub fn read_spread(racines: &Racines, album: &str, spread: usize) -> R {
    let dir = racines.album(album)?;
    let a = app::lire_courant(&dir)?;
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
                    chapitre,
                    ..
                } => {
                    v["text"] = json!(texte);
                    v["size_pt"] = json!(taille_pt);
                    v["chapter_title"] = json!(chapitre);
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
                Contenu::Forme { contour } => v["shape"] = json!(contour),
                // Une carte dit sa source : les étapes d'un voyage (numérotées
                // à partir de 1, fin comprise) ou les photos de l'album.
                Contenu::Carte { source, .. } => match source.plage() {
                    Some((debut, fin)) => {
                        v["source"] = json!("voyage");
                        v["steps"] = json!([debut + 1, fin]);
                    }
                    None => v["source"] = json!("photos"),
                },
            }
            v
        })
        .collect();
    let pages = |droite| {
        edition::gardes_de_pose(&a, i, droite)
            .map(|g| rep.boite_json(&g.page))
            .unwrap_or(Value::Null)
    };
    let ppis = ops::ppi_des_cases(&a, i);
    let slots: Vec<Value> = s
        .slots
        .iter()
        .enumerate()
        .map(|(k, sl)| {
            json!({
                "slot": k + 1, "src": sl.src, "caption": sl.caption, "mention": sl.mention,
                "focal": sl.focal, "zoom": sl.zoom, "box": cases.get(&k),
                // La place dans la case (`cadre.rs`), `null` quand la photo la
                // remplit ; `box` est déjà celle de la photo rétrécie.
                "frame": sl.cadre,
                "veil": sl.voile,
                // Son habit (`habit.rs`) ; `null` : l'angle et le bord de la
                // disposition.
                "look": sl.habit.as_ref().map(|h| json!({
                    "angle": h.angle, "border_mm": h.bord_mm, "shape": h.contour,
                })),
                "effective_ppi": ppis.get(k).copied().flatten(),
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
    let a = app::lire_courant(&dir)?;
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
fn avertir_couverture(e: &crate::rendu::EncreCouverture) -> Option<Value> {
    // Un fond de couleur choisi est un parti pris : seule une couverture sur
    // papier blanc et sans rien dessus est presque vide.
    (e.fond_blanc && e.total < crate::rendu::SEUIL_COUVERTURE).then(|| {
        json!({
            "code": "cover_nearly_blank",
            "message": format!(
                "Only {:.1} % of the cover (back, spine, front) is anything but plain paper \
                 (under {} %): a cover with no photo, no background colour and little text prints \
                 almost blank. Check set_cover (title, photo) and set_background with target \
                 \"cover\", then view_cover.",
                e.total,
                crate::rendu::SEUIL_COUVERTURE
            ),
        })
    })
}

pub fn view_cover(racines: &Racines, album: &str, profile: Option<&str>) -> R {
    let dir = racines.album(album)?;
    let p = profil(profile)?;
    let a = app::lire_courant(&dir)?;
    let v = crate::rendu::couverture(&dir, &a, p).map_err(reel)?;
    let couv = v
        .couverture
        .expect("la vue d'une couverture porte son encre");
    let avert = avertir_couverture(&couv);
    let texte = format!(
        "REAL RENDER of the whole cover sheet for {}: back cover, spine and front, flat, as the \
         printer would receive it. {}×{} px, one pixel is {:.4} mm; the sheet is {:.1} × {:.1} mm, \
         coordinates from its top-left. cover_ink_percent: {:.1} (front {:.1}, back {:.1}).{} {} in {:.1} s.",
        p.id,
        v.largeur,
        v.hauteur,
        v.mm_par_px,
        v.feuille.0,
        v.feuille.1,
        couv.total,
        couv.avant,
        couv.arriere,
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

/// L'album entier (ou une plage de planches) en une image : des maquettes
/// réduites, quatre par ligne, le numéro de chaque planche dessus. Vingt-quatre
/// planches au plus par image ; `page` tourne.
pub fn view_album(
    racines: &Racines,
    album: &str,
    from: Option<usize>,
    to: Option<usize>,
    page: Option<usize>,
) -> R {
    let dir = racines.album(album)?;
    let a = app::lire_courant(&dir)?;
    let n = a.spreads.len();
    if n == 0 {
        return Err(Erreur::new(
            "no_spreads",
            "this album has no spread to show.",
        ));
    }
    let de = from.map_or(Ok(0), |f| indice("from", f, n))?;
    let jusqu = to.map_or(Ok(n - 1), |t| indice("to", t, n))?;
    if jusqu < de {
        return Err(Erreur::argument(
            "to",
            format!("is before from: from {} to {}.", de + 1, jusqu + 1),
        ));
    }
    let total = jusqu - de + 1;
    let pages = total.div_ceil(crate::maquette::PAR_IMAGE);
    let p = page.unwrap_or(1);
    if p == 0 || p > pages {
        return Err(Erreur::argument(
            "page",
            format!("is out of range: this range makes {pages} image(s), page is 1 to {pages}."),
        ));
    }
    let a0 = de + (p - 1) * crate::maquette::PAR_IMAGE;
    let a1 = (a0 + crate::maquette::PAR_IMAGE).min(jusqu + 1);
    let (png, w, h) =
        crate::maquette::contact(&dir, &a, a0, a1).map_err(|e| Erreur::new("render_error", e))?;
    let texte = format!(
        "CONTACT SHEET (mockups, not the printed pages): spreads {} to {} of {n}, four per row, \
         each numbered at its top-left; the dotted frame is the trim and the dotted vertical line \
         the fold. {w}×{h} px. Image {p} of {pages} for the range {} to {}{}",
        a0 + 1,
        a1,
        de + 1,
        jusqu + 1,
        if pages > p {
            format!(" (page {} shows the next spreads). Use view_spread for the real page of one spread.", p + 1)
        } else {
            ". Use view_spread for the real page of one spread.".to_string()
        },
    );
    Ok(Reponse::Image { png, texte })
}

/// Les filtres de `find_photos`, tous facultatifs et cumulatifs.
pub struct Recherche<'a> {
    pub date_from: Option<&'a str>,
    pub date_to: Option<&'a str>,
    pub filename: Option<&'a str>,
    pub caption: Option<&'a str>,
    pub chapter: Option<&'a str>,
    pub limit: Option<usize>,
}

fn jour(nom: &str, v: Option<&str>) -> Result<Option<booklibre_core::chrono::NaiveDate>, Erreur> {
    v.map(|t| {
        booklibre_core::chrono::NaiveDate::parse_from_str(t.trim(), "%Y-%m-%d")
            .map_err(|_| Erreur::argument(nom, format!("{t:?} is not a date: write YYYY-MM-DD.")))
    })
    .transpose()
}

pub fn find_photos(racines: &Racines, album: &str, f: Recherche<'_>) -> R {
    let dir = racines.album(album)?;
    let a = app::lire_courant(&dir)?;
    let (du, au) = (jour("date_from", f.date_from)?, jour("date_to", f.date_to)?);
    if let (Some(x), Some(y)) = (du, au) {
        if x > y {
            return Err(Erreur::argument("date_to", "is before date_from."));
        }
    }
    let contient = |champ: Option<&str>, motif: Option<&str>| match motif {
        None => true,
        Some(m) => champ.is_some_and(|c| c.to_lowercase().contains(&m.to_lowercase())),
    };
    let racine = booklibre_core::confinement::Racine::new(Path::new(&a.root));
    let date_de = |src: &str| -> Option<booklibre_core::chrono::NaiveDate> {
        let p = racine.chemin(src).ok()?;
        if !p.is_file() {
            return None;
        }
        let m = booklibre_core::meta::read(&p);
        m.taken_reliable.then(|| m.taken.date())
    };
    // Les candidates : les photos montrées, puis celles de la réserve.
    type Candidate<'x> = (String, Value, Option<&'x str>, Option<&'x str>);
    let mut candidates: Vec<Candidate> = Vec::new();
    for (i, s) in a.spreads.iter().enumerate() {
        for (k, sl) in s.slots.iter().enumerate() {
            candidates.push((
                sl.src.clone(),
                json!({"spread": i + 1, "slot": k + 1}),
                sl.caption.as_deref(),
                s.caption.as_deref(),
            ));
        }
    }
    if f.caption.is_none() && f.chapter.is_none() {
        for e in ops::reserve(&dir, &a) {
            candidates.push((e.src, json!({"reserve": true}), None, None));
        }
    }
    let veut_date = du.is_some() || au.is_some();
    let mut sans_date = 0usize;
    let mut trouvees: Vec<(Value, String)> = Vec::new();
    for (src, ou, caption, chapitre) in candidates {
        if !contient(Some(&src), f.filename)
            || !contient(caption, f.caption)
            || !contient(chapitre, f.chapter)
        {
            continue;
        }
        let mut d = None;
        if veut_date {
            d = date_de(&src);
            match d {
                None => {
                    sans_date += 1;
                    continue;
                }
                Some(d) if du.is_some_and(|x| d < x) || au.is_some_and(|y| d > y) => continue,
                _ => {}
            }
        }
        trouvees.push((
            json!({"src": src, "where": ou, "date": d.map(|d| d.format("%Y-%m-%d").to_string()),
                   "caption": caption, "chapter": chapitre}),
            src,
        ));
    }
    let total = trouvees.len();
    trouvees.truncate(f.limit.unwrap_or(50));
    // Les dates des seules photos rendues, quand le filtre ne les a pas lues.
    let trouvees: Vec<Value> = trouvees
        .into_iter()
        .map(|(mut v, src)| {
            if v["date"].is_null() {
                v["date"] = json!(date_de(&src).map(|d| d.format("%Y-%m-%d").to_string()));
            }
            v
        })
        .collect();
    ok(json!({
        "total_matching": total,
        "photos": trouvees,
        "unknown_date_skipped": sans_date,
        "note": "Filters combine (all must match). `where` is {spread, slot} for a photo the \
                 album shows, {reserve: true} for one it does not (list_reserve says why); \
                 photos in the reserve have no caption and no chapter, so those two filters leave \
                 them out. Dates are the shooting days read from the original files; a photo \
                 with no reliable date, or whose original is not on disk, is skipped by a date \
                 filter and counted in unknown_date_skipped.",
    }))
}

pub fn preflight(racines: &Racines, album: &str, profile: Option<&str>) -> R {
    let dir = racines.album(album)?;
    let p = profil(profile)?;
    // Comme la fenêtre : l'album seul, sans juger les PDF posés à côté.
    let rapport = booklibre_core::prevol::prevol_album(&dir, p).map_err(Erreur::moteur)?;
    ok(json!({"profile": p.id, "report": en::prevol(&rapport), "note": en::NOTE_PREVOL}))
}

/// Combien de candidats voient leur ppi mesuré : chaque mesure relit les
/// dimensions de l'original.
const CANDIDATS_MESURES: usize = 24;
/// « À rang proche » : une photo qui tient le seuil dépasse au plus trois rangs.
const FENETRE: usize = 4;

pub fn list_reserve(
    racines: &Racines,
    album: &str,
    spread: Option<usize>,
    slot: Option<usize>,
) -> R {
    let dir = racines.album(album)?;
    let a = app::lire_courant(&dir)?;
    if spread.is_none() && slot.is_some() {
        return Err(Erreur::argument(
            "slot",
            "needs spread: the slot is one of that spread's.",
        ));
    }
    match spread {
        Some(n) => {
            let i = indice("spread", n, a.spreads.len())?;
            let c = slot
                .map(|s| indice("slot", s, a.spreads[i].slots.len()))
                .transpose()?;
            let r =
                booklibre_core::reserve::reserve_classee(&dir, &a, i, c).map_err(Erreur::moteur)?;
            let mut liste: Vec<Value> = r
                .candidats
                .iter()
                .enumerate()
                .map(|(k, cand)| {
                    let mut v = serde_json::to_value(cand).unwrap_or(Value::Null);
                    v["rank"] = json!(k + 1);
                    v
                })
                .collect();
            let mut extra = json!({});
            if let Some(c) = c {
                let min = ops::seuil_ppi();
                // Le ppi de chaque candidat, mesuré posé dans la case : celui que
                // `place_photo` dira, au chiffre près.
                for (k, v) in liste.iter_mut().enumerate() {
                    v["original_rank"] = json!(k + 1);
                    let ppi = (k < CANDIDATS_MESURES)
                        .then(|| ops::ppi_si_posee(&a, i, c, &r.candidats[k]))
                        .flatten();
                    v["effective_ppi"] = json!(ppi);
                    v["meets_min_ppi"] = ppi.map_or(Value::Null, |p| json!(f64::from(p) >= min));
                    if let Some(o) = v.as_object_mut() {
                        o.remove("ppi");
                    }
                }
                // À rang proche, une photo qui tient le seuil passe devant ; un ppi
                // inconnu ne se devine pas, il ne retient personne.
                let tient = |v: &Value| v["meets_min_ppi"] != json!(false);
                let mut restantes = std::mem::take(&mut liste);
                while !restantes.is_empty() {
                    let k = restantes.iter().take(FENETRE).position(&tient).unwrap_or(0);
                    let mut v = restantes.remove(k);
                    v["rank"] = json!(liste.len() + 1);
                    liste.push(v);
                }
                extra = json!({
                    "slot": slot,
                    "min_ppi": min,
                    "ppi_note": "`effective_ppi` is what the photo would print at in that slot, at its default crop. A photo under `min_ppi` still prints, less sharp: among photos of close rank (within 3) the ones that hold the floor come first; `original_rank` is the rank without that preference.",
                });
            }
            let mut out = json!({"spread": n, "candidates": liste, "note": r.note});
            if let Some(o) = extra.as_object() {
                for (k, v) in o {
                    out[k] = v.clone();
                }
            }
            ok(out)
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
                         one spread (and `slot` to see the ppi each would print at there). \
                         add_photo, place_photo and rescue_photo take `src` from here.",
            }))
        }
    }
}

/// Combien de photos une disposition porte sur sa page de gauche et sur sa
/// page de droite.
fn cellules_par_page(nom: &str) -> (usize, usize) {
    use booklibre_core::gabarit::{spec, Page};
    let n = |p: Page| match p {
        Page::Vide => 0,
        Page::Pleine => 1,
        Page::Grille { cols, rangs, .. } => cols * rangs,
    };
    spec(nom).map_or((0, 0), |s| (n(s.gauche), n(s.droite)))
}

pub fn list_layouts(
    racines: &Racines,
    album: &str,
    spread: usize,
    include_smaller: bool,
    limit: Option<usize>,
) -> R {
    let dir = racines.album(album)?;
    let a = app::lire_courant(&dir)?;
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
            let (gauche, droite) = cellules_par_page(nom);
            let sans_photo: Vec<&str> = [
                (gauche == 0).then_some("left"),
                (droite == 0).then_some("right"),
            ]
            .into_iter()
            .flatten()
            .collect();
            json!({
                "layout": nom,
                "cells": cap,
                "left_page_photos": gauche,
                "right_page_photos": droite,
                "pages_without_photo": sans_photo,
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
        "note": "left_page_photos and right_page_photos say how many photos the layout puts on \
                 each page; a page with none prints blank unless it carries text (the \
                 chapter title, a text block). change_layout accepts exactly these names (and, with include_smaller, the ones \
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

/// L'historique de l'app qui tient l'album : ses pas, de la main ou de l'IA.
fn historique_de_l_app(lien: &app::Lien) -> R {
    let r = lien.historique()?;
    let etapes: Vec<Value> = r["etapes"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .enumerate()
        .map(|(n, e)| {
            let ia = e["ia"] == json!(true);
            json!({
                "step": n + 1,
                "status": if e["etat"] == json!("annule") { "undone" } else { "applied" },
                "by": if ia { "ai" } else { "hand" },
                "tool": if ia { e["outil"].clone() } else { json!("edit in the app") },
                "summary": if ia { e["resume"].clone() } else { Value::Null },
            })
        })
        .collect();
    let suivant = |statut: &str, dernier: bool| -> Value {
        let mut it: Vec<&Value> = etapes
            .iter()
            .filter(|e| e["status"] == json!(statut))
            .collect();
        if dernier {
            it.reverse();
        }
        it.first().map(|v| (*v).clone()).unwrap_or(Value::Null)
    };
    let (prochain_annuler, prochain_refaire) = (suivant("applied", true), suivant("undone", false));
    ok(json!({
        "in_app": true,
        "steps": etapes,
        "next_undo": prochain_annuler,
        "next_redo": prochain_refaire,
        "kept": r["garde"],
        "note": "The album is open in Booklibre: this is the app's own history, the person's \
                 edits (by hand) and yours (by ai) in time order. undo and redo only reverse \
                 your own edits; the person uses ⌘Z for theirs.",
    }))
}

pub fn history(racines: &Racines, album: &str) -> R {
    let dir = racines.album(album)?;
    if let app::Etat::Pont(l) = app::etat(&dir) {
        return historique_de_l_app(&l);
    }
    let i = ecriture::charger(&dir);
    let ligne = |e: &ecriture::Entree| json!({"id": e.id, "at": e.at, "tool": e.tool, "summary": e.summary});
    // L'ordre des temps : les écritures faites (la plus ancienne d'abord, la
    // dernière est ce qu'`undo` défait), puis celles qui ont été défaites (la
    // première est ce que `redo` refait).
    let mut etapes: Vec<Value> = Vec::new();
    for e in &i.undo {
        let mut v = ligne(e);
        v["status"] = json!("applied");
        etapes.push(v);
    }
    for e in i.redo.iter().rev() {
        let mut v = ligne(e);
        v["status"] = json!("undone");
        etapes.push(v);
    }
    for (n, v) in etapes.iter_mut().enumerate() {
        v["step"] = json!(n + 1);
    }
    let prochain_annuler = i.undo.last().map(ligne);
    let prochain_refaire = i.redo.last().map(ligne);
    ok(json!({
        "steps": etapes,
        "next_undo": prochain_annuler,
        "next_redo": prochain_refaire,
        "undo": i.undo.iter().rev().map(ligne).collect::<Vec<_>>(),
        "redo": i.redo.iter().rev().map(ligne).collect::<Vec<_>>(),
        "kept": ecriture::GARDER,
        "note": "`steps` reads in time order: the writes made (status applied, oldest first) \
                 then the ones undone (status undone, the next redo first). `next_undo` is the \
                 write the next undo reverses; `next_redo` the one the next redo remakes (null \
                 when nothing was undone, and any new write empties it). `undo` and `redo` list \
                 the same entries newest first.",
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
/// À blanc : appliquées en mémoire, rien écrit, un diff rendu.
pub fn ecrire(racines: &Racines, album: &str, outil: &str, ops_: Vec<Op>, essai: Essai) -> R {
    essai.verifier()?;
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
    let libelle = libelles::des_ops(&ops_);
    let t = ecriture::retoucher(&dir, outil, &resume, &libelle, essai.a_blanc, |a| {
        ops::lot(&ctx, a, &ops_)
    })?;
    let (rapports, change, id) = (t.resultat, t.change, t.id);
    let migre = if essai.a_blanc { None } else { t.migre_de };
    let mut r = if ops_.len() == 1 {
        let mut r = rapports.into_iter().next().unwrap_or(Value::Null);
        r["changed"] = json!(change);
        r["history_id"] = json!(id);
        r
    } else {
        json!({
            "applied": ops_.len(),
            "changed": change,
            "history_id": id,
            "operations": rapports,
        })
    };
    migration_dite(&mut r, migre);
    if essai.a_blanc {
        return reponse_a_blanc(r, &dir, &t.avant, &t.apres, essai);
    }
    dans_l_app(&mut r, t.app);
    ok(r)
}

/// Un geste passé par l'app ouverte le dit : c'est elle qui l'a écrit, son
/// historique le garde, et la personne le voit.
fn dans_l_app(r: &mut Value, app: bool) {
    if app {
        r["applied_in_app"] = json!(true);
        r["note_app"] = json!(
            "The album is open in Booklibre: the edit went through the app, which shows it, \
             saved it and keeps it in its history (undo, or ⌘Z in the app, reverses it)."
        );
    }
}

pub struct Composition<'a> {
    pub photos: &'a str,
    pub out: Option<&'a str>,
    pub format: Option<&'a str>,
    pub spreads: Option<usize>,
    pub title: Option<&'a str>,
    pub language: Option<&'a str>,
}

pub fn compose_album(racines: &Racines, c: Composition) -> R {
    // Sous le bac à sable du Store, un dossier que la personne n'a jamais
    // ouvert dans l'app est refusé ici, avec la marche à suivre (`bac`).
    let photos = racines.dossier_de_photos(c.photos)?;
    // Les mêmes défauts que la CLI.
    let trim = booklibre_core::format::parse(c.format.unwrap_or("carre-21")).map_err(|e| {
        Erreur::argument(
            "format",
            format!(
                "{e:#}. Known: {}, or WIDTHxHEIGHT in millimetres.",
                booklibre_core::format::names()
            ),
        )
    })?;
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
            langue,
            progress: Box::new(|l| eprintln!("{l}")),
            ..Default::default()
        },
    )
    .map_err(Erreur::moteur)?;
    let avertissement = racines.marquer(&out, &photos);
    let mut v = json!({
        "folder": nom_du_dossier(&out),
        "album": chemin(&out),
        "spreads": rapport.album.spreads.len(),
        "photos_scanned": rapport.photos_scanned,
        "photos_kept": rapport.photos_kept,
        "chapters": rapport.chapters,
        "too_small": rapport.trop_petites,
        "empty_chapters": rapport.chapitres_vides,
        "preview_pdf": rapport.album_pdf.map(|p| chemin(&p)),
    });
    if let Some(a) = avertissement {
        v["warnings"] = json!([a]);
    }
    ok(v)
}

pub fn recompose_album(
    racines: &Racines,
    album: &str,
    format: Option<&str>,
    language: Option<&str>,
    a_blanc: bool,
) -> R {
    let dir = racines.album(album)?;
    let format = format
        .map(booklibre_core::format::parse)
        .transpose()
        .map_err(|e| Erreur::argument("format", format!("{e:#}")))?;
    let langue = langue(language)?;
    let options = |progress: bool| booklibre_core::recomposition::Recomposition {
        format,
        langue,
        progress: Box::new(move |l| {
            if progress {
                eprintln!("{l}")
            }
        }),
        ..Default::default()
    };
    let resume = |r: &booklibre_core::build::BuildReport| {
        json!({
            "spreads": r.album.spreads.len(),
            "kept_spreads": booklibre_core::recomposition::planches_gardees(&r.album),
            "format": booklibre_core::format::nom(r.album.trim_mm),
            "density": r.album.densite.id(),
        })
    };
    racines.exiger_photos(&dir, &ecriture::lire(&dir)?.root)?;
    if a_blanc {
        // La recomposition travaille sur un dossier : à blanc, elle travaille sur
        // une copie des fichiers de tête de l'album, dans le dossier temporaire.
        let avant = ecriture::lire(&dir)?;
        let copie = copie_pour_essai(&dir)?;
        let r = booklibre_core::recomposition::recomposer(&copie, options(false));
        let _ = std::fs::remove_dir_all(&copie);
        let r = r.map_err(Erreur::moteur)?;
        let mut v = resume(&r);
        v["dry_run"] = json!(true);
        v["changed"] = json!(true);
        v["spreads_before"] = json!(avant.spreads.len());
        v["history_id"] = Value::Null;
        v["note"] = json!(
            "Dry run on a copy: nothing was written. Spreads edited or locked by hand would be kept; everything else recomposed. No per-field diff here: view_album after a real run shows the result, and undo brings the album back."
        );
        return ok(v);
    }
    if let app::Etat::Pont(_) = app::etat(&dir) {
        return Err(Erreur::new(
            "album_open_in_app",
            "album open in Booklibre: recompose_album rebuilds the whole book and does not go \
             through the open window. Ask the person to recompose in the app (File → Recompose…), \
             or to close the album there first. The other edits work while it is open.",
        ));
    }
    let _verrou = ecriture::verrouiller(&dir)?;
    ecriture::verifier_libre(&dir)?;
    // Ce que le disque porte avant : un échec le remet tel quel, migration comprise.
    let avant = std::fs::read(dir.join("album.json")).ok();
    let migre_de = ecriture::migrer_sur_disque(&dir)?;
    let id = ecriture::instantane(&dir, "recompose_album", "recompose_album")?;
    let r = booklibre_core::recomposition::recomposer(&dir, options(true)).map_err(|e| {
        // Rien n'a été écrit : l'instantané qui vient d'être posé ne décrit
        // aucun changement, il s'en va, et l'album revient octet pour octet,
        // par un fichier provisoire renommé (jamais à moitié écrit).
        ecriture::retirer_instantane(&dir, id);
        if let Some(b) = &avant {
            if let Err(x) = ecriture::remettre(&dir, b) {
                eprintln!("album.json non remis : {}", x.message);
            }
        }
        Erreur::moteur(e)
    })?;
    let mut v = resume(&r);
    v["migrated_from_schema"] = json!(migre_de);
    v["history_id"] = json!(id);
    v["note"] = json!("Spreads edited or locked by hand were kept; everything else was recomposed. `undo` brings the album back.");
    ok(v)
}

/// Une copie des fichiers de tête d'un album (pas de dossier, pas de PDF) dans
/// le dossier temporaire : de quoi essayer une recomposition sans y toucher.
fn copie_pour_essai(dir: &Path) -> Result<PathBuf, Erreur> {
    let copie = std::env::temp_dir().join(format!(
        "booklibre-mcp-essai-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    let es = |e: std::io::Error, f: &Path| Erreur::new("io_error", format!("{}: {e}", f.display()));
    std::fs::create_dir_all(&copie).map_err(|e| es(e, &copie))?;
    for e in std::fs::read_dir(dir).map_err(|e| es(e, dir))?.flatten() {
        let p = e.path();
        let nom = e.file_name().to_string_lossy().to_string();
        if p.is_file() && !nom.ends_with(".pdf") {
            std::fs::copy(&p, copie.join(&nom)).map_err(|x| es(x, &p))?;
        }
    }
    Ok(copie)
}

pub fn set_theme(
    racines: &Racines,
    album: &str,
    theme: Option<&str>,
    language: Option<&str>,
    essai: Essai,
) -> R {
    essai.verifier()?;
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
        &libelles::de_l_outil("set_theme", None),
        essai.a_blanc,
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
                    // L'effet de bord unique : les faces du thème à côté de l'album
                    // (à blanc, elles se décrivent sans rien écrire).
                    let faces = if essai.a_blanc {
                        theme::decrire_polices(t, &installees(t))
                    } else {
                        theme::poser_polices_atomique(&dir, t, &installees(t))
                    }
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
        "note": "A theme copies its fonts, backgrounds, and captions setting into the album. \
                 It does not recompose: the scrapbook layouts a theme asks for \
                 come with the next recompose_album.",
    });
    if essai.a_blanc {
        return reponse_a_blanc(r, &dir, &t.avant, &t.apres, essai);
    }
    migration_dite(&mut r, t.migre_de);
    dans_l_app(&mut r, t.app);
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
    // **Le verrou tient tout l'export.** Le moteur rend l'intérieur et la couverture
    // depuis `album.json` sur le disque, chacun à son tour : une écriture entre les
    // deux donnerait deux fichiers de deux états, et un manifeste qui en nomme un
    // seul. Les écritures attendent donc la fin de l'export (elles patientent
    // jusqu'à 120 s, puis disent `album_busy`) ; la lecture, elle, ne bloque jamais.
    // L'album lu ici, une fois, est celui des deux rendus et du manifeste.
    let _verrou = ecriture::verrouiller(&dir)?;
    let migre_de = ecriture::migrer_sur_disque(&dir)?;
    let a = ecriture::lire(&dir)?;
    racines.exiger_photos(&dir, &a.root)?;
    // Album ouvert : le verrou ne retient pas l'app, qui peut écrire pendant le
    // rendu. Ce que le disque porte avant est comparé à ce qu'il porte après.
    let app_ouverte = matches!(app::etat(&dir), app::Etat::Pont(_));
    let octets_avant = std::fs::read(dir.join("album.json")).ok();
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
        Some((chemin_, _)) => crate::rendu::encre_du_fichier(chemin_, &a, p),
        None => crate::rendu::couverture(&dir, &a, p).and_then(|v| {
            v.couverture
                .ok_or_else(|| "couverture non mesurée".to_string())
        }),
    }
    .map_err(reel)?;
    if app_ouverte && std::fs::read(dir.join("album.json")).ok() != octets_avant {
        return Err(Erreur::new(
            "album_busy",
            "the album changed in Booklibre while it was being exported, so the interior and the \
             cover may come from two states: run export_pdf again.",
        ));
    }
    let avertissements: Vec<Value> = avertir_couverture(&encre).into_iter().collect();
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
        "cover_ink_percent": repere::arrondi(encre.total),
        "front_ink_percent": repere::arrondi(encre.avant),
        "back_ink_percent": repere::arrondi(encre.arriere),
        "warnings": avertissements,
        "preflight": en::prevol(&rapport),
        "note": en::NOTE_PREVOL,
    }))
}

fn entree_json(e: &ecriture::Entree) -> Value {
    json!({"id": e.id, "at": e.at, "tool": e.tool, "summary": e.summary})
}

fn pas_json(cle: &str, p: &ecriture::Pas, i: &ecriture::Index) -> Value {
    let mut r = json!({
        cle: entree_json(&p.entree),
        "can_undo": i.undo.len(),
        "can_redo": i.redo.len(),
    });
    if !p.ecartees.is_empty() {
        r["skipped"] = json!(p.ecartees);
    }
    r
}

/// `undo` et `redo` d'un album ouvert : l'historique de l'app.
fn pas_dans_l_app(lien: &app::Lien, annuler: bool) -> R {
    let r = lien.pas(annuler)?;
    let cle = if annuler { "undone" } else { "redone" };
    ok(json!({
        cle: {"tool": r["etape"]["outil"], "summary": r["etape"]["resume"]},
        "can_undo": r["peut_annuler"],
        "can_redo": r["peut_refaire"],
        "in_app": true,
        "note": "The album is open in Booklibre: this used the app's own history, as ⌘Z does.",
    }))
}

pub fn undo(racines: &Racines, album: &str) -> R {
    let dir = racines.album(album)?;
    match app::etat(&dir) {
        app::Etat::Pont(l) => return pas_dans_l_app(&l, true),
        app::Etat::SansPont(pid) => return Err(app::refus_sans_pont(pid)),
        app::Etat::Ferme => {}
    }
    let p = ecriture::annuler(&dir)?;
    let i = ecriture::charger(&dir);
    ok(pas_json("undone", &p, &i))
}

pub fn redo(racines: &Racines, album: &str) -> R {
    let dir = racines.album(album)?;
    match app::etat(&dir) {
        app::Etat::Pont(l) => return pas_dans_l_app(&l, false),
        app::Etat::SansPont(pid) => return Err(app::refus_sans_pont(pid)),
        app::Etat::Ferme => {}
    }
    let p = ecriture::refaire(&dir)?;
    let i = ecriture::charger(&dir);
    ok(pas_json("redone", &p, &i))
}
