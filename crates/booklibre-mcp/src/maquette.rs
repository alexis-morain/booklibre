//! La maquette d'une planche (décision 6) : un PNG d'environ 1600 px, dessiné
//! en Rust pur depuis la scène et les vignettes. Les photos sont à leur place
//! et à leur recadrage, les fonds posés, les textes et les objets libres en
//! blocs de couleur numérotés, sans aucun rendu de police. Ce n'est pas le
//! livre : le PDF fait foi, et la réponse le dit.

use booklibre_core::contour::Contour;
use booklibre_core::image::{DynamicImage, GenericImageView, ImageFormat, Rgb, RgbImage};
use booklibre_core::model::Album;
use booklibre_core::pdf::{Point, Rect};
use booklibre_core::scene::{Role, Scene};
use std::collections::BTreeMap;
use std::io::Cursor;
use std::path::Path;

/// La largeur de l'image, fond perdu compris.
pub const LARGEUR: u32 = 1600;

/// Ce que la maquette rend : l'image, et la légende de ses blocs numérotés.
pub struct Maquette {
    pub png: Vec<u8>,
    pub largeur: u32,
    pub hauteur: u32,
    pub legende: Vec<serde_json::Value>,
}

const PAPIER: Rgb<u8> = Rgb([255, 255, 255]);
const COUPE: Rgb<u8> = Rgb([150, 150, 150]);
const PLI: Rgb<u8> = Rgb([110, 110, 110]);
const SANS_VIGNETTE: Rgb<u8> = Rgb([200, 200, 200]);
const ENCRE: Rgb<u8> = Rgb([30, 30, 30]);

/// La couleur d'un bloc qui n'est pas une photo, et le nom de son genre.
fn genre(role: &Role) -> Option<(&'static str, Rgb<u8>)> {
    Some(match role {
        Role::Photo { .. } => return None,
        Role::PhotoCaption { .. } => ("photo caption", Rgb([70, 120, 220])),
        Role::ChapterCaption { .. } => ("chapter title", Rgb([200, 90, 60])),
        Role::Text { .. } => ("text page", Rgb([120, 120, 120])),
        Role::FreeText { .. } => ("text block", Rgb([40, 160, 90])),
        Role::Ornement { .. } => ("ornament", Rgb([140, 70, 180])),
        Role::Sticker { .. } => ("sticker", Rgb([230, 140, 30])),
        Role::Forme { .. } => ("flat shape", Rgb([205, 205, 205])),
        _ => ("map or other object", Rgb([30, 150, 160])),
    })
}

fn texte_de(role: &Role) -> Option<String> {
    match role {
        Role::PhotoCaption { text, .. } | Role::ChapterCaption { text, .. } => Some(text.clone()),
        Role::Text { lines, .. } | Role::FreeText { lines, .. } => Some(
            lines
                .iter()
                .map(|l| l.text.clone())
                .collect::<Vec<_>>()
                .join("\n"),
        ),
        Role::Ornement { pack, id, .. } | Role::Sticker { pack, id, .. } => {
            Some(format!("{pack}/{id}"))
        }
        _ => None,
    }
}

fn rgb_de(hex: &str) -> Option<Rgb<u8>> {
    let h = hex.strip_prefix('#')?;
    (h.len() == 6).then_some(())?;
    let v = u32::from_str_radix(h, 16).ok()?;
    Some(Rgb([(v >> 16) as u8, (v >> 8) as u8, v as u8]))
}

/// Le repère : millimètres, origine en bas à gauche, vers des pixels, origine
/// en haut à gauche.
struct Repere {
    s: f64,
    h_px: f64,
}

impl Repere {
    fn px(&self, x_mm: f64, y_mm: f64) -> (f64, f64) {
        (x_mm * self.s, self.h_px - y_mm * self.s)
    }
    fn mm(&self, px: f64, py: f64) -> (f64, f64) {
        (px / self.s, (self.h_px - py) / self.s)
    }
}

/// La vignette d'une photo, par `thumbs.json` et la seule porte du cache.
fn vignette(dir: &Path, index: &BTreeMap<String, String>, src: &str) -> Option<DynamicImage> {
    let nom = index.get(src)?;
    let f = booklibre_core::thumb::chemin(dir, nom)?;
    booklibre_core::image::open(f).ok()
}

/// Rend la planche `i` (à partir de 0) de l'album de `dir`.
pub fn rendre(dir: &Path, album: &Album, i: usize) -> Result<Maquette, String> {
    let (img, legende) = dessiner(dir, album, i, true)?;
    let hauteur = img.height();
    let mut png = Vec::new();
    DynamicImage::ImageRgb8(img)
        .write_to(&mut Cursor::new(&mut png), ImageFormat::Png)
        .map_err(|e| format!("png: {e}"))?;
    Ok(Maquette {
        png,
        largeur: LARGEUR,
        hauteur,
        legende,
    })
}

/// La planche `i` dessinée, avec ou sans le numéro de chaque bloc.
fn dessiner(
    dir: &Path,
    album: &Album,
    i: usize,
    numeros: bool,
) -> Result<(RgbImage, Vec<serde_json::Value>), String> {
    let spread = album.spreads.get(i).ok_or_else(|| {
        format!(
            "spread {} out of range (1..={})",
            i + 1,
            album.spreads.len()
        )
    })?;
    let g = booklibre_core::pdf::geometry(album);
    let scene = Scene::of(spread, &g);
    let s = LARGEUR as f64 / g.media_w;
    let hauteur = (g.media_h * s).round().max(1.0) as u32;
    let r = Repere {
        s,
        h_px: hauteur as f64,
    };
    let mut img = RgbImage::from_pixel(LARGEUR, hauteur, PAPIER);

    // Les fonds : une page chacun, l'aplat s'arrête au pli.
    let pli = LARGEUR / 2;
    for (fond, x0, x1) in [
        (&scene.fond_gauche, 0, pli),
        (&scene.fond_droite, pli, LARGEUR),
    ] {
        if let Some(c) = fond.as_deref().and_then(rgb_de) {
            for y in 0..hauteur {
                for x in x0..x1 {
                    img.put_pixel(x, y, c);
                }
            }
        }
    }

    let index: BTreeMap<String, String> = std::fs::read_to_string(dir.join("thumbs.json"))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();

    let mut legende = Vec::new();
    let mut ordre: Vec<usize> = (0..scene.objects.len()).collect();
    ordre.sort_by_key(|&k| scene.objects[k].reading);
    let numero: BTreeMap<usize, usize> =
        ordre.iter().enumerate().map(|(n, &k)| (k, n + 1)).collect();

    // La profondeur est l'ordre de la scène : on peint dans cet ordre.
    for (k, o) in scene.objects.iter().enumerate() {
        let n = numero[&k];
        match &o.role {
            Role::Photo {
                src,
                focal,
                zoom,
                bord_mm,
                contour,
                ..
            } => {
                let v = vignette(dir, &index, src);
                peindre_photo(
                    &mut img,
                    &r,
                    &o.rect,
                    o.angle,
                    *bord_mm,
                    *contour,
                    *focal,
                    *zoom,
                    v.as_ref(),
                );
                legende.push(serde_json::json!({
                    "n": n, "kind": "photo", "src": src,
                    "thumbnail": v.is_some(),
                    "box": rect_json(&o.rect, g.media_h), "angle": o.angle,
                }));
                if numeros {
                    etiqueter(&mut img, &r, &o.rect, n);
                }
            }
            role => {
                let (nom, couleur) = genre(role).expect("pas une photo");
                peindre_bloc(&mut img, &r, &o.rect, o.angle, couleur);
                if numeros {
                    etiqueter(&mut img, &r, &o.rect, n);
                }
                legende.push(serde_json::json!({
                    "n": n, "kind": nom,
                    "color": format!("#{:02x}{:02x}{:02x}", couleur[0], couleur[1], couleur[2]),
                    "text": texte_de(role),
                    "box": rect_json(&o.rect, g.media_h), "angle": o.angle,
                }));
            }
        }
    }

    // La coupe (pointillés) et le pli.
    let b = g.bleed;
    let (x0, y0) = r.px(b, g.media_h - b);
    let (x1, y1) = r.px(g.media_w - b, b);
    cadre_pointille(&mut img, x0 as i64, y0 as i64, x1 as i64, y1 as i64, COUPE);
    for y in 0..hauteur {
        if (y / 6) % 2 == 0 {
            img.put_pixel(pli, y, PLI);
        }
    }

    Ok((img, legende))
}

/// Combien de planches une planche-contact porte au plus.
pub const PAR_IMAGE: usize = 24;
const COLONNES: u32 = 4;
const TUILE: u32 = 400;
const ECART: u32 = 12;

/// La planche-contact des planches `de..a` (de 0, `a` exclu) : des vignettes de
/// maquette, quatre par ligne, le numéro (à partir de 1) sur chacune.
pub fn contact(
    dir: &Path,
    album: &Album,
    de: usize,
    a: usize,
) -> Result<(Vec<u8>, u32, u32), String> {
    use booklibre_core::image::imageops::{resize, FilterType};
    let n = a - de;
    let colonnes = COLONNES.min(n as u32).max(1);
    let lignes = (n as u32).div_ceil(colonnes);
    let g = booklibre_core::pdf::geometry(album);
    let th = ((f64::from(TUILE) * g.media_h / g.media_w).round() as u32).max(1);
    let (w, h) = (
        colonnes * TUILE + (colonnes + 1) * ECART,
        lignes * th + (lignes + 1) * ECART,
    );
    let mut feuille = RgbImage::from_pixel(w, h, Rgb([236, 236, 236]));
    for (k, i) in (de..a).enumerate() {
        let (img, _) = dessiner(dir, album, i, false)?;
        let vignette = resize(&img, TUILE, th, FilterType::Triangle);
        let (cx, cy) = (k as u32 % colonnes, k as u32 / colonnes);
        let (x0, y0) = (ECART + cx * (TUILE + ECART), ECART + cy * (th + ECART));
        for (x, y, p) in vignette.enumerate_pixels() {
            feuille.put_pixel(x0 + x, y0 + y, *p);
        }
        pastille(&mut feuille, i64::from(x0) + 4, i64::from(y0) + 4, i + 1, 4);
    }
    let mut png = Vec::new();
    DynamicImage::ImageRgb8(feuille)
        .write_to(&mut Cursor::new(&mut png), ImageFormat::Png)
        .map_err(|e| format!("png: {e}"))?;
    Ok((png, w, h))
}

/// La boîte dans le repère des outils (origine en haut à gauche, voir
/// `repere`), comme `read_spread` la rend.
fn rect_json(r: &Rect, media_h: f64) -> serde_json::Value {
    crate::repere::Repere {
        hauteur: media_h,
        largeur: 0.0,
    }
    .boite_json(r)
}

/// Les pixels d'image que couvre la boîte (tournée, bord compris), et pour
/// chacun le point du rectangle droit où il tombe, en fractions (u, v),
/// v vers le bas.
fn pour_chaque_point(
    img: &mut RgbImage,
    r: &Repere,
    rect: &Rect,
    angle: f64,
    bord: f64,
    mut f: impl FnMut(&mut RgbImage, u32, u32, f64, f64),
) {
    let e = booklibre_core::scene::emprise(rect, angle, bord);
    let (ax, ay) = r.px(e.x, e.y + e.h);
    let (bx, by) = r.px(e.x + e.w, e.y);
    let (w, h) = (img.width() as i64, img.height() as i64);
    let x0 = (ax.floor() as i64).clamp(0, w);
    let x1 = (bx.ceil() as i64).clamp(0, w);
    let y0 = (ay.floor() as i64).clamp(0, h);
    let y1 = (by.ceil() as i64).clamp(0, h);
    let (cx, cy) = (rect.x + rect.w / 2.0, rect.y + rect.h / 2.0);
    let (sin, cos) = (-angle.to_radians()).sin_cos();
    for py in y0..y1 {
        for px in x0..x1 {
            let (x, y) = r.mm(px as f64 + 0.5, py as f64 + 0.5);
            // La rotation inverse, autour du centre.
            let (dx, dy) = (x - cx, y - cy);
            let (xr, yr) = (cx + dx * cos - dy * sin, cy + dx * sin + dy * cos);
            let u = (xr - rect.x) / rect.w;
            let v = 1.0 - (yr - rect.y) / rect.h;
            let (bu, bv) = (bord / rect.w, bord / rect.h);
            if u >= -bu && u <= 1.0 + bu && v >= -bv && v <= 1.0 + bv {
                f(img, px as u32, py as u32, u, v);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn peindre_photo(
    img: &mut RgbImage,
    r: &Repere,
    rect: &Rect,
    angle: f64,
    bord: f64,
    contour: Option<Contour>,
    focal: [f64; 2],
    zoom: f64,
    v: Option<&DynamicImage>,
) {
    let fenetre = v.map(|v| {
        let (iw, ih) = v.dimensions();
        (
            v,
            booklibre_core::pdf::crop_window(rect, iw as f64, ih as f64, focal, zoom),
        )
    });
    pour_chaque_point(img, r, rect, angle, bord, |img, px, py, u, vv| {
        let mut dedans = (0.0..=1.0).contains(&u) && (0.0..=1.0).contains(&vv);
        if let Some(c) = contour {
            let p = Point {
                x: rect.x + u * rect.w,
                y: rect.y + (1.0 - vv) * rect.h,
            };
            if !c.contient(rect, p, bord) {
                return;
            }
            dedans = c.contient(rect, p, 0.0);
        }
        let c = if !dedans {
            PAPIER
        } else if let Some((v, (x0, y0, vw, vh))) = fenetre {
            let sx = (x0 + u * vw).clamp(0.0, v.width() as f64 - 1.0) as u32;
            let sy = (y0 + vv * vh).clamp(0.0, v.height() as f64 - 1.0) as u32;
            let p = v.get_pixel(sx, sy);
            Rgb([p[0], p[1], p[2]])
        } else if ((u * 40.0) as i64 + (vv * 40.0) as i64) % 2 == 0 {
            SANS_VIGNETTE
        } else {
            Rgb([215, 215, 215])
        };
        img.put_pixel(px, py, c);
    });
}

/// Un bloc de couleur : un voile sur ce qui est dessous, un bord franc.
fn peindre_bloc(img: &mut RgbImage, r: &Repere, rect: &Rect, angle: f64, c: Rgb<u8>) {
    let (bu, bv) = (2.0 / (rect.w * r.s).max(1.0), 2.0 / (rect.h * r.s).max(1.0));
    pour_chaque_point(img, r, rect, angle, 0.0, |img, px, py, u, v| {
        let bord = u < bu || u > 1.0 - bu || v < bv || v > 1.0 - bv;
        let dessous = *img.get_pixel(px, py);
        let a = if bord { 1.0 } else { 0.35 };
        let m = |k: usize| (c[k] as f64 * a + dessous[k] as f64 * (1.0 - a)).round() as u8;
        img.put_pixel(px, py, Rgb([m(0), m(1), m(2)]));
    });
}

/// Le numéro du bloc, en chiffres de 3 × 5 sur une pastille blanche, au coin
/// haut gauche du rectangle.
fn etiqueter(img: &mut RgbImage, r: &Repere, rect: &Rect, n: usize) {
    let (x, y) = r.px(rect.x, rect.y + rect.h);
    pastille(img, x as i64 + 3, y as i64 + 3, n, 3);
}

/// Un nombre en chiffres de 3 × 5 (pixels de `k` de côté) sur une pastille
/// blanche dont le coin haut gauche est en (`x`, `y`).
fn pastille(img: &mut RgbImage, x: i64, y: i64, n: usize, k: i64) {
    const CHIFFRES: [[u8; 5]; 10] = [
        [7, 5, 5, 5, 7],
        [2, 6, 2, 2, 7],
        [7, 1, 7, 4, 7],
        [7, 1, 7, 1, 7],
        [5, 5, 7, 1, 1],
        [7, 4, 7, 1, 7],
        [7, 4, 7, 5, 7],
        [7, 1, 1, 1, 1],
        [7, 5, 7, 5, 7],
        [7, 5, 7, 1, 7],
    ];
    let texte = n.to_string();
    let largeur = texte.len() as i64 * 4 * k + k;
    let hauteur = 7 * k;
    let mut poser = |px: i64, py: i64, c: Rgb<u8>| {
        if px >= 0 && py >= 0 && (px as u32) < img.width() && (py as u32) < img.height() {
            img.put_pixel(px as u32, py as u32, c);
        }
    };
    for dy in 0..hauteur {
        for dx in 0..largeur {
            poser(x + dx, y + dy, PAPIER);
        }
    }
    for (i, ch) in texte.chars().enumerate() {
        let motif = CHIFFRES[ch.to_digit(10).unwrap() as usize];
        for (ligne, bits) in motif.iter().enumerate() {
            for col in 0..3 {
                if bits & (4 >> col) != 0 {
                    for a in 0..k {
                        for b in 0..k {
                            poser(
                                x + k + (i as i64 * 4 + col) * k + a,
                                y + k + ligne as i64 * k + b,
                                ENCRE,
                            );
                        }
                    }
                }
            }
        }
    }
}

fn cadre_pointille(img: &mut RgbImage, x0: i64, y0: i64, x1: i64, y1: i64, c: Rgb<u8>) {
    let (w, h) = (img.width() as i64, img.height() as i64);
    let mut poser = |x: i64, y: i64| {
        if x >= 0 && y >= 0 && x < w && y < h && ((x + y) / 6) % 2 == 0 {
            img.put_pixel(x as u32, y as u32, c);
        }
    };
    for x in x0..=x1 {
        poser(x, y0);
        poser(x, y1);
    }
    for y in y0..=y1 {
        poser(x0, y);
        poser(x1, y);
    }
}
