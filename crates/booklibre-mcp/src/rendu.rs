//! Le vrai rendu (décision 5) : le PDF d'une planche, ou de la couverture,
//! rendu par les fonctions du noyau puis rastérisé en Rust pur par `hayro`
//! (Apache-2.0 OR MIT, polices embarquées lues dans le PDF). C'est la page que
//! l'imprimeur recevra, pas une maquette.
//!
//! **Économie.** Un appel ne rend jamais l'album : une planche, à 150 dpi (300
//! quand on zoome), dans `.booklibre-mcp/cache/`. Le PDF y est gardé sous
//! l'empreinte de l'album (`export::empreinte_album`, qui ne voit ni `version`
//! ni `root`) et du binaire ([`moteur`]) : une édition ou une mise à jour invalide tout, un second regard sur la même planche
//! ne refait que la rastérisation (quelques centièmes de seconde), jamais le
//! décodage des photos. Le PNG, lui, n'est pas gardé : le zoom en change à chaque
//! appel.

use crate::ecriture::HISTORIQUE;
use booklibre_core::model::Album;
use booklibre_core::printer::PrinterProfile;
use hayro::hayro_interpret::util::TransformExt;
use hayro::hayro_interpret::InterpreterSettings;
use hayro::hayro_syntax::Pdf;
use hayro::kurbo::Affine;
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::vello_cpu::{Pixmap, RasterizerSettings, RenderContext, Resources, TargetInit};
use hayro::{render_into, RenderCache, RenderSettings};
use std::path::{Path, PathBuf};
use std::time::Instant;

/// La largeur d'une planche entière, fond perdu compris.
pub const LARGEUR: u32 = 1600;
/// Le plus long côté d'un zoom.
pub const COTE_ZOOM: u32 = 2000;
/// Résolution des photos dans le PDF qu'on regarde, et dans celui qu'on zoome.
const DPI_VUE: f64 = 150.0;
const DPI_ZOOM: f64 = 300.0;
/// Sous cette part d'encre, une couverture est dite presque vide.
pub const SEUIL_COUVERTURE: f64 = 5.0;
const PT_PAR_MM: f64 = 72.0 / 25.4;

/// Une région de la planche, en mm, repère des outils (haut gauche).
#[derive(Debug, Clone, Copy)]
pub struct Region {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

/// L'encre d'une couverture, en pour cent de la surface de chaque panneau (dans
/// la coupe, fond perdu exclu) qui n'est **pas le fond uni** : la couleur de
/// fond de la couverture, ou le blanc du papier.
#[derive(Debug, Clone, Copy)]
pub struct EncreCouverture {
    /// Les trois panneaux ensemble : quatrième, dos, première.
    pub total: f64,
    pub avant: f64,
    pub arriere: f64,
    /// Vrai quand le fond est le blanc du papier (aucune couleur choisie).
    pub fond_blanc: bool,
}

/// Ce que rend un regard.
pub struct Vue {
    pub png: Vec<u8>,
    pub largeur: u32,
    pub hauteur: u32,
    /// Millimètres de planche par pixel de l'image.
    pub mm_par_px: f64,
    /// La région montrée, en mm (la planche entière sans zoom), bornée à la feuille.
    pub region: Region,
    /// Part de pixels non blancs, en pour cent.
    pub encre: f64,
    /// Pour une couverture : l'encre mesurée sur les trois panneaux.
    pub couverture: Option<EncreCouverture>,
    pub depuis_le_cache: bool,
    pub duree_s: f64,
    /// Les cotes de la feuille, en mm.
    pub feuille: (f64, f64),
}

fn dossier_cache(dir: &Path) -> PathBuf {
    dir.join(HISTORIQUE).join("cache")
}

/// Ce binaire : sa version et sa date. Un moteur mis à jour dessine peut-être
/// autrement un album inchangé, ses anciens PDF ne valent plus. Lu une fois, au
/// démarrage du serveur : plus tard, le fichier peut être celui d'un autre moteur.
pub fn moteur() -> &'static str {
    static MOTEUR: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    MOTEUR.get_or_init(|| {
        let date = std::env::current_exe()
            .and_then(|p| p.metadata())
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_secs());
        format!("{}-{date}", env!("CARGO_PKG_VERSION"))
    })
}

/// La clé du cache : l'état de l'album, et le moteur qui l'a dessiné.
fn cle(album: &Album) -> String {
    format!(
        "{}-{}",
        booklibre_core::export::empreinte_album(album),
        moteur()
    )
}

/// Efface le cache d'un album dont l'empreinte ou le moteur a changé : un seul
/// état à la fois, le dossier ne grossit jamais.
fn purger(cache: &Path, empreinte: &str) {
    if let Ok(entrees) = std::fs::read_dir(cache) {
        for e in entrees.flatten() {
            if !e.file_name().to_string_lossy().starts_with(empreinte) {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
}

/// Le PDF rendu, relu du cache ou fait (`faire` écrit à `out`).
fn pdf_en_cache(
    cache: &Path,
    empreinte: &str,
    nom: &str,
    faire: impl FnOnce(&Path) -> anyhow::Result<PathBuf>,
) -> Result<(Vec<u8>, bool), String> {
    std::fs::create_dir_all(cache).map_err(|e| format!("{}: {e}", cache.display()))?;
    purger(cache, empreinte);
    let chemin = cache.join(format!("{empreinte}-{nom}.pdf"));
    if let Ok(octets) = std::fs::read(&chemin) {
        return Ok((octets, true));
    }
    if let Err(e) = faire(&chemin) {
        // Un rendu impossible ne laisse rien derrière lui : `remove_dir` ne
        // retire que des dossiers vides, jamais l'historique.
        let _ = std::fs::remove_dir(cache);
        let _ = cache.parent().map(std::fs::remove_dir);
        return Err(format!("{e:#}"));
    }
    let octets = std::fs::read(&chemin).map_err(|e| format!("{}: {e}", chemin.display()))?;
    Ok((octets, false))
}

/// Rastérise la première page de `pdf`. `region` en mm, haut gauche de la
/// feuille (toute la feuille si absente) ; la sortie fait `largeur` pixels,
/// ou, pour une région, au plus [`COTE_ZOOM`] sur son long côté.
pub fn rasteriser(
    pdf: &[u8],
    region: Option<Region>,
    largeur: u32,
) -> Result<(Pixmap, Region, (f64, f64)), String> {
    let doc = Pdf::new(pdf.to_vec()).map_err(|e| format!("rendered PDF unreadable: {e:?}"))?;
    let pages = doc.pages();
    let page = pages.first().ok_or("rendered PDF has no page")?;
    let (w_pt, h_pt) = page.base_dimensions();
    let feuille = (f64::from(w_pt) / PT_PAR_MM, f64::from(h_pt) / PT_PAR_MM);
    let zone = match region {
        None => Region {
            x: 0.0,
            y: 0.0,
            w: feuille.0,
            h: feuille.1,
        },
        Some(r) => {
            let x0 = r.x.max(0.0);
            let y0 = r.y.max(0.0);
            let x1 = (r.x + r.w).min(feuille.0);
            let y1 = (r.y + r.h).min(feuille.1);
            if x1 - x0 < 0.5 || y1 - y0 < 0.5 {
                return Err(format!(
                    "zoom region is outside the sheet ({:.1} × {:.1} mm, origin top-left) or smaller than 0.5 mm",
                    feuille.0, feuille.1
                ));
            }
            Region {
                x: x0,
                y: y0,
                w: x1 - x0,
                h: y1 - y0,
            }
        }
    };
    let echelle = if region.is_none() {
        f64::from(largeur) / (zone.w * PT_PAR_MM)
    } else {
        f64::from(COTE_ZOOM) / (zone.w.max(zone.h) * PT_PAR_MM)
    };
    let px_w = (zone.w * PT_PAR_MM * echelle).round().clamp(1.0, 4000.0) as u16;
    let px_h = (zone.h * PT_PAR_MM * echelle).round().clamp(1.0, 4000.0) as u16;
    let mut ctx = RenderContext::new(px_w, px_h);
    // Points de la page, origine en haut à gauche (initial_transform(true)),
    // puis le coin de la région à l'origine, puis l'échelle.
    let transform = Affine::scale(echelle)
        * Affine::translate((-zone.x * PT_PAR_MM, -zone.y * PT_PAR_MM))
        * page.initial_transform(true).to_kurbo();
    let cache = RenderCache::new();
    render_into(
        page,
        &cache,
        &InterpreterSettings::default(),
        &RenderSettings::default(),
        &mut ctx,
        transform,
    );
    ctx.flush();
    let mut pixmap = Pixmap::new(ctx.width(), ctx.height());
    ctx.render_with(
        &mut pixmap,
        &mut Resources::default(),
        RasterizerSettings {
            target_init: TargetInit::Clear(WHITE),
            ..Default::default()
        },
    );
    Ok((pixmap, zone, feuille))
}

/// La part de pixels qui ne sont pas du blanc de papier, en pour cent.
pub fn encre(p: &Pixmap) -> f64 {
    let o = p.data_as_u8_slice();
    let total = o.len() / 4;
    if total == 0 {
        return 0.0;
    }
    let non_blancs = o
        .chunks_exact(4)
        .filter(|px| px[0] < 250 || px[1] < 250 || px[2] < 250)
        .count();
    100.0 * non_blancs as f64 / total as f64
}

/// Ce qui permet de mesurer une couverture : où sont ses panneaux, et le fond.
pub struct Panneaux {
    geo: booklibre_core::cover::CoverGeometry,
    fond: [u8; 3],
    fond_blanc: bool,
}

impl Panneaux {
    pub fn de(album: &Album, profil: &'static PrinterProfile) -> Panneaux {
        let fond = album.cover.as_ref().and_then(|c| c.fond_rgb());
        Panneaux {
            geo: booklibre_core::cover::geometry(album, profil),
            fond: fond.map_or([255; 3], |f| {
                f.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8)
            }),
            fond_blanc: fond.is_none(),
        }
    }

    /// La part de pixels du rectangle (mm, repère du moteur) qui s'écarte du fond.
    fn part(&self, p: &Pixmap, r: &booklibre_core::pdf::Rect) -> (usize, usize) {
        let (pw, ph) = (usize::from(p.width()), usize::from(p.height()));
        let sx = pw as f64 / self.geo.media_w;
        let sy = ph as f64 / self.geo.media_h;
        let bornes = |a: f64, b: f64, max: usize| {
            let (a, b) = ((a.round().max(0.0)) as usize, (b.round().max(0.0)) as usize);
            (a.min(max), b.min(max))
        };
        let (x0, x1) = bornes(r.x * sx, (r.x + r.w) * sx, pw);
        let (y0, y1) = bornes(
            (self.geo.media_h - (r.y + r.h)) * sy,
            (self.geo.media_h - r.y) * sy,
            ph,
        );
        let o = p.data_as_u8_slice();
        let mut encre = 0;
        for y in y0..y1 {
            let ligne = &o[(y * pw + x0) * 4..(y * pw + x1) * 4];
            encre += ligne
                .chunks_exact(4)
                .filter(|px| (0..3).any(|k| px[k].abs_diff(self.fond[k]) > 8))
                .count();
        }
        (encre, (x1 - x0) * (y1 - y0))
    }

    pub fn mesurer(&self, p: &Pixmap) -> EncreCouverture {
        let pct = |v: &[(usize, usize)]| {
            let (e, t) = v.iter().fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
            if t == 0 {
                0.0
            } else {
                100.0 * e as f64 / t as f64
            }
        };
        let avant = self.part(p, &self.geo.front);
        let arriere = self.part(p, &self.geo.back);
        let mut tous = vec![avant, arriere];
        if let Some(d) = &self.geo.spine {
            tous.push(self.part(p, d));
        }
        EncreCouverture {
            total: pct(&tous),
            avant: pct(&[avant]),
            arriere: pct(&[arriere]),
            fond_blanc: self.fond_blanc,
        }
    }
}

fn vue_depuis(
    pdf: &[u8],
    region: Option<Region>,
    largeur: u32,
    depuis_le_cache: bool,
    debut: Instant,
    panneaux: Option<&Panneaux>,
) -> Result<Vue, String> {
    let (pixmap, zone, feuille) = rasteriser(pdf, region, largeur)?;
    let couverture = panneaux.map(|p| p.mesurer(&pixmap));
    let encre = encre(&pixmap);
    let (w, h) = (u32::from(pixmap.width()), u32::from(pixmap.height()));
    let png = pixmap.into_png().map_err(|e| format!("PNG: {e}"))?;
    Ok(Vue {
        png,
        largeur: w,
        hauteur: h,
        mm_par_px: zone.w / f64::from(w),
        region: zone,
        encre,
        couverture,
        depuis_le_cache,
        duree_s: debut.elapsed().as_secs_f64(),
        feuille,
    })
}

/// Le vrai rendu d'une planche (de 0), PNG de 1600 px de large ou zoom sur
/// `region`.
pub fn planche(dir: &Path, album: &Album, i: usize, region: Option<Region>) -> Result<Vue, String> {
    let debut = Instant::now();
    let empreinte = cle(album);
    let dpi = if region.is_some() { DPI_ZOOM } else { DPI_VUE };
    let (pdf, en_cache) = pdf_en_cache(
        &dossier_cache(dir),
        &empreinte,
        &format!("s{}-{}dpi", i + 1, dpi as u32),
        |out| booklibre_core::print::render_spread_pdf(dir, album, i, dpi, out),
    )?;
    vue_depuis(&pdf, region, LARGEUR, en_cache, debut, None)
}

/// Le vrai rendu d'une planche d'un album **qui n'est pas sur le disque** : le
/// PDF va dans le dossier temporaire du système, sans cache ni trace dans
/// l'album.
pub fn planche_a_blanc(dir: &Path, album: &Album, i: usize) -> Result<Vue, String> {
    use std::sync::atomic::{AtomicU64, Ordering};
    static N: AtomicU64 = AtomicU64::new(0);
    let debut = Instant::now();
    let tmp = std::env::temp_dir().join(format!(
        "booklibre-mcp-apercu-{}-{}.pdf",
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    ));
    let fait = booklibre_core::print::render_spread_pdf(dir, album, i, DPI_VUE, &tmp)
        .map_err(|e| format!("{e:#}"))
        .and_then(|_| std::fs::read(&tmp).map_err(|e| format!("{}: {e}", tmp.display())));
    let _ = std::fs::remove_file(&tmp);
    vue_depuis(&fait?, None, LARGEUR, false, debut, None)
}

/// Le vrai rendu de la couverture, à plat, dos compris, pour ce profil.
pub fn couverture(
    dir: &Path,
    album: &Album,
    profil: &'static PrinterProfile,
) -> Result<Vue, String> {
    let debut = Instant::now();
    let empreinte = cle(album);
    let (pdf, en_cache) = pdf_en_cache(
        &dossier_cache(dir),
        &empreinte,
        &format!("couverture-{}", profil.id),
        |out| booklibre_core::cover::render_cover_pdf(dir, profil, out),
    )?;
    vue_depuis(
        &pdf,
        None,
        LARGEUR,
        en_cache,
        debut,
        Some(&Panneaux::de(album, profil)),
    )
}

/// L'encre d'un PDF de couverture déjà écrit (celui de l'export), mesurée à
/// 800 px : de quoi compter, pas de quoi regarder.
pub fn encre_du_fichier(
    pdf: &Path,
    album: &Album,
    profil: &'static PrinterProfile,
) -> Result<EncreCouverture, String> {
    let octets = std::fs::read(pdf).map_err(|e| format!("{}: {e}", pdf.display()))?;
    let (pixmap, _, _) = rasteriser(&octets, None, 800)?;
    Ok(Panneaux::de(album, profil).mesurer(&pixmap))
}

#[cfg(test)]
mod tests {
    use super::*;
    use booklibre_core::contour::Contour;
    use booklibre_core::habit::Habit;
    use booklibre_core::model::{Size, Slot, Spread};
    use booklibre_core::pdf::{cases_de, geometry, Point};
    use booklibre_core::scene::{centre, tourner};

    /// L'encre du vrai PDF, pixel par pixel : la photo dans son contour, le
    /// blanc tout autour, le fond de la page au-delà. Le ppi ne bouge pas.
    #[test]
    fn l_encre_suit_le_contour_et_le_blanc_aussi() {
        const ROUGE: [u8; 3] = [200, 30, 40];
        const FOND: [u8; 3] = [30, 90, 160];
        let dir = std::env::temp_dir().join(format!("booklibre-encre-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        booklibre_core::image::RgbImage::from_pixel(1200, 900, booklibre_core::image::Rgb(ROUGE))
            .save(dir.join("a.png"))
            .unwrap();
        let mut album = Album::new("Encre", &dir, Size { w: 210.0, h: 210.0 });
        let fond = Some("#1e5aa0".to_string());
        for (angle, bord_mm) in [(0.0, 0.0), (7.0, 4.0)] {
            for c in Contour::TOUS {
                let mut s = Spread {
                    template: "solo".into(),
                    slots: vec![Slot::new("a.png".into(), [0.5, 0.5])],
                    fond_gauche: fond.clone(),
                    fond_droite: fond.clone(),
                    ..Spread::vide()
                };
                s.slots[0].cadre = Some([0.25, 0.25, 0.5, 0.5]);
                s.slots[0].habit = Some(Habit {
                    angle,
                    bord_mm,
                    contour: Some(c.nom().into()),
                });
                album.spreads = vec![s];
                let out = dir.join("p.pdf");
                booklibre_core::print::render_spread_pdf(&dir, &album, 0, 72.0, &out).unwrap();
                let (image, _, _) = rasteriser(&std::fs::read(&out).unwrap(), None, 900).unwrap();
                let g = geometry(&album);
                let case = cases_de(&album.spreads[0], &g)[0];
                let mm = g.media_w / f64::from(image.width());
                let (mut dans, mut blancs, mut hors) = (0, 0, 0);
                for py in 0..image.height() {
                    for px in 0..image.width() {
                        let p = Point {
                            x: (f64::from(px) + 0.5) * mm,
                            y: g.media_h - (f64::from(py) + 0.5) * mm,
                        };
                        let p = tourner(p, centre(&case.rect), -case.angle);
                        let en = |marge: f64| c.contient(&case.rect, p, marge);
                        // Un millimètre de part et d'autre d'un trait : ce que
                        // le lissage du rendu mélange.
                        let attendu = if en(-1.0) {
                            dans += 1;
                            ROUGE
                        } else if bord_mm > 0.0 && en(bord_mm - 1.0) && !en(1.0) {
                            blancs += 1;
                            [255; 3]
                        } else if !en(bord_mm + 1.0) {
                            hors += 1;
                            FOND
                        } else {
                            continue;
                        };
                        let vu = image.sample(px, py);
                        let vu = [vu.r, vu.g, vu.b];
                        assert!(
                            vu.iter().zip(attendu).all(|(a, b)| a.abs_diff(b) < 25),
                            "{} à {angle}° : {vu:?} au lieu de {attendu:?} en ({px}, {py})",
                            c.nom()
                        );
                    }
                }
                assert!(dans > 5000 && hors > 5000, "{dans} {hors}");
                assert_eq!(blancs > 500, bord_mm > 0.0, "{blancs}");
                let ppi = |a: &Album| booklibre_core::prevol::ppi_des_cases(a, 0)[0].unwrap();
                let avec = ppi(&album);
                album.spreads[0].slots[0].habit.as_mut().unwrap().contour = None;
                assert!((avec - ppi(&album)).abs() < 1e-9);
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
