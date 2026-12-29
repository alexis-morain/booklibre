//! booklibre-mcp : le serveur MCP de Booklibre, en stdio.
//!
//! Une bibliothèque et deux portes : le binaire `booklibre-mcp` (sources,
//! `cargo install`) et l'app elle-même lancée avec `--mcp` (DMG, MSI), qui
//! appelle [`servir_stdio`] avant toute initialisation de Tauri.
//!
//! Il expose `booklibre-core` en outils pour qu'un assistant compose, lise,
//! corrige et exporte un album. Aucun réseau : ni commande, ni devis, ni
//! aperçu publié. Tout ce qu'il écrit est sous ses racines (`--racine`), et
//! jamais l'`album.json` d'un album que l'app tient ouvert : celui-là passe
//! par l'app (`app`, le pont).

mod app;
mod bac;
mod ecriture;
mod en;
mod en_phrases;
mod erreur;
mod essai;
mod libelles;
mod maquette;
mod ops;
mod outils;
mod racines;
mod rendu;
mod repere;

use base64::Engine;
use erreur::Erreur;
use ops::*;
use outils::{Reponse, R};
use racines::Racines;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{CallToolResult, ContentBlock};
use rmcp::model::{
    ListResourcesResult, PaginatedRequestParams, PromptMessage, ReadResourceRequestParams,
    ReadResourceResult, Resource, ResourceContents, Role,
};
use rmcp::service::RequestContext;
use rmcp::{
    prompt, prompt_handler, prompt_router, schemars, tool, tool_handler, tool_router, ErrorData,
    RoleServer, ServerHandler, ServiceExt,
};
use serde::Deserialize;
use std::path::PathBuf;
use std::sync::Arc;

const AIDE: &str = "\
booklibre-mcp: the Booklibre MCP server, over stdio.

Usage: booklibre-mcp [--racine <folder>]...

  --racine <folder>  A folder the server may read and write albums in: an
                     album folder, or a folder of album folders. Repeat it
                     for several. Without it, the folders where the Booklibre
                     app keeps its albums.
  --help             This text.
  --version          The version.

Nothing goes over the network. See docs/mcp.md.";

#[derive(Clone)]
struct Booklibre {
    racines: Arc<Racines>,
}

/// Un outil tourne hors du fil du protocole : une composition prend des
/// minutes, et le transport doit continuer de lire pendant ce temps.
async fn executer(
    racines: &Arc<Racines>,
    f: impl FnOnce(&Racines) -> R + Send + 'static,
) -> Result<CallToolResult, ErrorData> {
    let r = Arc::clone(racines);
    let res = tokio::task::spawn_blocking(move || f(&r))
        .await
        .map_err(|e| ErrorData::internal_error(e.to_string(), None))?;
    Ok(match res {
        Ok(Reponse::Json(v)) => CallToolResult::success(vec![ContentBlock::text(
            serde_json::to_string_pretty(&v).unwrap_or_default(),
        )]),
        Ok(Reponse::Image { png, texte }) => CallToolResult::success(vec![
            ContentBlock::image(
                base64::engine::general_purpose::STANDARD.encode(png),
                "image/png",
            ),
            ContentBlock::text(texte),
        ]),
        Ok(Reponse::JsonEtImages { v, pngs }) => {
            let mut c = vec![ContentBlock::text(
                serde_json::to_string_pretty(&v).unwrap_or_default(),
            )];
            c.extend(pngs.into_iter().map(|png| {
                ContentBlock::image(
                    base64::engine::general_purpose::STANDARD.encode(png),
                    "image/png",
                )
            }));
            CallToolResult::success(c)
        }
        Err(e) => CallToolResult::error(vec![ContentBlock::text(
            serde_json::to_string_pretty(&e.json()).unwrap_or_default(),
        )]),
    })
}

// --- Paramètres -------------------------------------------------------------

#[derive(Deserialize, schemars::JsonSchema)]
struct Rien {}

/// Un outil qui vise un album : son nom de dossier ou son chemin, puis les
/// arguments de l'opération.
#[derive(Deserialize, schemars::JsonSchema)]
struct Sur<T> {
    /// The album: its folder name as list_albums gives it, or an absolute path.
    album: String,
    /// true: apply in memory only. Nothing is written, no history entry is made;
    /// the answer carries the same report, the warnings and a `diff` of what
    /// would change.
    dry_run: Option<bool>,
    /// With dry_run: also render the REAL page of each touched spread (three at
    /// most) from the in-memory state, one image each.
    preview: Option<bool>,
    #[serde(flatten)]
    args: T,
}

#[derive(Deserialize, schemars::JsonSchema)]
struct AlbumSeul {
    /// The album: its folder name as list_albums gives it, or an absolute path.
    album: String,
}

#[derive(Deserialize, schemars::JsonSchema)]
struct UnePlanche {
    /// The album: its folder name as list_albums gives it, or an absolute path.
    album: String,
    /// Spread number, from 1.
    spread: usize,
}

#[derive(Deserialize, schemars::JsonSchema)]
struct UneCarte {
    /// The album: its folder name as list_albums gives it, or an absolute path.
    album: String,
    /// Spread number, from 1.
    spread: usize,
    /// Object number, from 1 (read_spread; it must be a map).
    object: usize,
}

#[derive(Deserialize, schemars::JsonSchema)]
struct Regarder {
    /// The album: its folder name as list_albums gives it, or an absolute path.
    album: String,
    /// Spread number, from 1.
    spread: usize,
    /// "pdf" (default): the real page, rasterised from the PDF the engine writes.
    /// "mockup": a fast sketch with no fonts.
    mode: Option<String>,
    /// A region to inspect in detail (real render only): x, y, w, h in mm from the
    /// TOP-LEFT of the spread sheet, bleed included, as in read_spread.
    zoom: Option<Zone>,
}

#[derive(Deserialize, schemars::JsonSchema)]
struct Zone {
    /// Left edge, mm.
    x: f64,
    /// Top edge, mm.
    y: f64,
    /// Width, mm.
    w: f64,
    /// Height, mm.
    h: f64,
}

#[derive(Deserialize, schemars::JsonSchema)]
struct VueAlbum {
    /// The album: its folder name as list_albums gives it, or an absolute path.
    album: String,
    /// First spread of the range, from 1 (default 1).
    from: Option<usize>,
    /// Last spread of the range (default: the last spread).
    to: Option<usize>,
    /// Which image of a long range, from 1 (24 spreads per image; default 1).
    page: Option<usize>,
}

#[derive(Deserialize, schemars::JsonSchema)]
struct Recherche {
    /// The album: its folder name as list_albums gives it, or an absolute path.
    album: String,
    /// Shot on or after this day, YYYY-MM-DD.
    date_from: Option<String>,
    /// Shot on or before this day, YYYY-MM-DD.
    date_to: Option<String>,
    /// Part of the file name (case-insensitive).
    filename: Option<String>,
    /// Part of the photo's caption (case-insensitive).
    caption: Option<String>,
    /// Part of the chapter title of the spread the photo is on (case-insensitive).
    chapter: Option<String>,
    /// How many photos to return (default 50).
    limit: Option<usize>,
}

#[derive(Deserialize, schemars::JsonSchema)]
struct Prevol {
    /// The album: its folder name as list_albums gives it, or an absolute path.
    album: String,
    /// Printer profile: peecho (default), prodigi, lulu, generique.
    profile: Option<String>,
}

#[derive(Deserialize, schemars::JsonSchema)]
struct ReserveParams {
    /// The album: its folder name as list_albums gives it, or an absolute path.
    album: String,
    /// Spread number, from 1. Given: the reserve ranked for that spread.
    /// Absent: every photo the album does not show, with its reason.
    spread: Option<usize>,
    /// With spread: the slot (from 1) you mean to fill. Each candidate then
    /// carries the ppi it would print at there (`effective_ppi`,
    /// `meets_min_ppi`), and a photo that holds the printer's floor goes ahead of
    /// one that does not when their ranks are close (3 or fewer).
    slot: Option<usize>,
}

#[derive(Deserialize, schemars::JsonSchema)]
struct Gabarits {
    /// The album: its folder name as list_albums gives it, or an absolute path.
    album: String,
    /// Spread number, from 1.
    spread: usize,
    /// Also list layouts with fewer cells than photos (they drop photos).
    include_smaller: Option<bool>,
    /// How many layouts to return (default 30).
    limit: Option<usize>,
}

#[derive(Deserialize, schemars::JsonSchema)]
struct Decor {
    /// "stickers" or "ornaments"; absent for both.
    kind: Option<String>,
    /// Only items a theme features (mariage, anniversaire, vacances, naissance, famille).
    theme: Option<String>,
}

#[derive(Deserialize, schemars::JsonSchema)]
struct Composer {
    /// Folder of photos to compose from. Only read, never written.
    photos: String,
    /// Where to write the album, inside a root. Default: a new folder named
    /// after the photo folder in the first root.
    out: Option<String>,
    /// Page format: carre-21 (default), carre-29, carre-30, portrait-a4,
    /// paysage-a4, portrait-lettre, paysage-lettre, portrait-a5, paysage-a5,
    /// paysage-28x21, portrait-20x25, or WIDTHxHEIGHT in millimetres.
    format: Option<String>,
    /// Target number of spreads (double pages). Default 48.
    spreads: Option<usize>,
    /// Album title. Default: the photo folder's name.
    title: Option<String>,
    /// Language of the words the book prints: fr (default) or en.
    language: Option<String>,
}

#[derive(Deserialize, schemars::JsonSchema)]
struct Recomposer {
    /// The album: its folder name as list_albums gives it, or an absolute path.
    album: String,
    /// A new page format, or absent to keep the album's.
    format: Option<String>,
    /// Language of the words the book prints: fr (default) or en.
    language: Option<String>,
    /// true: apply in memory only. Nothing is written and no history entry is
    /// made; the answer carries the report, the warnings and a `diff`.
    dry_run: Option<bool>,
}

#[derive(Deserialize, schemars::JsonSchema)]
struct ThemeParams {
    /// The album: its folder name as list_albums gives it, or an absolute path.
    album: String,
    /// mariage, anniversaire, vacances, naissance, famille; "none" removes the
    /// album's theme.
    theme: String,
    /// Language for captions a theme brings to an album that had none: fr or en.
    language: Option<String>,
    /// true: apply in memory only. Nothing is written and no history entry is
    /// made; the answer carries the report, the warnings and a `diff`.
    dry_run: Option<bool>,
    /// With dry_run: also render the touched spreads (three at most).
    preview: Option<bool>,
}

#[derive(Deserialize, schemars::JsonSchema)]
struct Lot {
    /// The album: its folder name as list_albums gives it, or an absolute path.
    album: String,
    /// The edits, applied in this order in memory. Each one is a tool's
    /// arguments (minus `album`) with `op` set to the tool's name; spread, slot
    /// and object numbers are the ones valid at that point of the sequence.
    operations: Vec<Op>,
    /// true: apply in memory only. Nothing is written and no history entry is
    /// made; the answer carries the reports, the warnings and a `diff`.
    dry_run: Option<bool>,
    /// With dry_run: also render the REAL page of each touched spread (three at
    /// most) from the in-memory state, one image each.
    preview: Option<bool>,
}

const MAX_OPERATIONS: usize = 100;

// --- Outils -----------------------------------------------------------------

impl Booklibre {
    /// Une opération seule : un outil d'écriture.
    async fn op<T>(
        &self,
        outil: &'static str,
        p: Sur<T>,
        geste: impl FnOnce(T) -> Op,
    ) -> Result<CallToolResult, ErrorData> {
        let essai = outils::Essai {
            a_blanc: p.dry_run.unwrap_or(false),
            apercu: p.preview.unwrap_or(false),
        };
        let album = p.album;
        let op = geste(p.args);
        executer(&self.racines, move |r| {
            outils::ecrire(r, &album, outil, vec![op], essai)
        })
        .await
    }
}

#[tool_router]
impl Booklibre {
    #[tool(
        description = "List the albums in the server's roots: folder name (the handle every tool takes), path, title, format, number of spreads, date of the first and last photo, last modification. Reads only."
    )]
    async fn list_albums(
        &self,
        Parameters(_): Parameters<Rien>,
    ) -> Result<CallToolResult, ErrorData> {
        executer(&self.racines, outils::list_albums).await
    }

    #[tool(
        description = "Everything about one album at a glance: folder, path, format, theme, fonts, dates, chapters, a line per spread (layout, photo count, edited, locked), cover, half-title, colophon, page backgrounds. Reads only."
    )]
    async fn read_album(
        &self,
        Parameters(p): Parameters<AlbumSeul>,
    ) -> Result<CallToolResult, ErrorData> {
        executer(&self.racines, move |r| outils::read_album(r, &p.album)).await
    }

    #[tool(
        description = "One spread in detail: slots (photo, crop, caption, adjustments, box), free objects numbered from 1 (kind, box, angle, text), chapter title, page text, backgrounds, page geometry. Boxes are mm from the TOP-LEFT of the spread sheet, as in view_spread. Reads only."
    )]
    async fn read_spread(
        &self,
        Parameters(p): Parameters<UnePlanche>,
    ) -> Result<CallToolResult, ErrorData> {
        executer(&self.racines, move |r| {
            outils::read_spread(r, &p.album, p.spread)
        })
        .await
    }

    #[tool(
        description = "A PNG of one spread (1600 px wide): by default the REAL page, rasterised from the PDF the engine writes (fonts, backgrounds, stickers, crops, adjustments), the first time in a few seconds and then from a cache until the album changes. Pass zoom {x, y, w, h} in mm to inspect a detail at high resolution, or mode \"mockup\" for a fast sketch with no fonts. The answer says which one you got. Writes only a cache in the album's .booklibre-mcp folder."
    )]
    async fn view_spread(
        &self,
        Parameters(p): Parameters<Regarder>,
    ) -> Result<CallToolResult, ErrorData> {
        executer(&self.racines, move |r| {
            let zoom = p.zoom.map(|z| rendu::Region {
                x: z.x,
                y: z.y,
                w: z.w,
                h: z.h,
            });
            outils::view_spread(
                r,
                &p.album,
                p.spread,
                outils::Regard {
                    mode: p.mode.as_deref(),
                    zoom,
                },
            )
        })
        .await
    }

    #[tool(
        description = "The whole album, or a range of spreads, as one contact sheet: reduced mockups four to a row, each numbered, 24 spreads per image (page picks the next image). A fast overview of the book's rhythm; use view_spread for the real page. Writes nothing."
    )]
    async fn view_album(
        &self,
        Parameters(p): Parameters<VueAlbum>,
    ) -> Result<CallToolResult, ErrorData> {
        executer(&self.racines, move |r| {
            outils::view_album(r, &p.album, p.from, p.to, p.page)
        })
        .await
    }

    #[tool(
        description = "Find photos by shooting date (date_from, date_to), file name, caption or chapter title; filters combine. Each hit says where it is: {spread, slot}, or {reserve: true} when the album does not show it. Reads only."
    )]
    async fn find_photos(
        &self,
        Parameters(p): Parameters<Recherche>,
    ) -> Result<CallToolResult, ErrorData> {
        executer(&self.racines, move |r| {
            outils::find_photos(
                r,
                &p.album,
                outils::Recherche {
                    date_from: p.date_from.as_deref(),
                    date_to: p.date_to.as_deref(),
                    filename: p.filename.as_deref(),
                    caption: p.caption.as_deref(),
                    chapter: p.chapter.as_deref(),
                    limit: p.limit,
                },
            )
        })
        .await
    }

    #[tool(
        description = "A PNG of the whole cover sheet, flat (back cover, spine, front), as the printer would receive it: the real render, with the ink measured (cover_ink_percent) and a warning cover_nearly_blank under 5 %. Printer profile peecho by default. Writes only a cache in the album's .booklibre-mcp folder."
    )]
    async fn view_cover(
        &self,
        Parameters(p): Parameters<Prevol>,
    ) -> Result<CallToolResult, ErrorData> {
        executer(&self.racines, move |r| {
            outils::view_cover(r, &p.album, p.profile.as_deref())
        })
        .await
    }

    #[tool(
        description = "Preflight the album against a printer profile (default peecho): blocking defects and warnings, spread and slot numbered from 1. Reads only."
    )]
    async fn preflight(
        &self,
        Parameters(p): Parameters<Prevol>,
    ) -> Result<CallToolResult, ErrorData> {
        executer(&self.racines, move |r| {
            outils::preflight(r, &p.album, p.profile.as_deref())
        })
        .await
    }

    #[tool(
        description = "The photos the album does not show, with the reason they were left out (or removed by hand); with spread, the reserve ranked for that spread. add_photo, place_photo and rescue_photo take their src from here. Reads only."
    )]
    async fn list_reserve(
        &self,
        Parameters(p): Parameters<ReserveParams>,
    ) -> Result<CallToolResult, ErrorData> {
        executer(&self.racines, move |r| {
            outils::list_reserve(r, &p.album, p.spread, p.slot)
        })
        .await
    }

    #[tool(
        description = "The layouts change_layout accepts for a spread: by default those with exactly as many cells as photos, best fit for the photos' shapes first (betrayal 0 is perfect); include_smaller adds the ones that drop photos. Reads only."
    )]
    async fn list_layouts(
        &self,
        Parameters(p): Parameters<Gabarits>,
    ) -> Result<CallToolResult, ErrorData> {
        executer(&self.racines, move |r| {
            outils::list_layouts(
                r,
                &p.album,
                p.spread,
                p.include_smaller.unwrap_or(false),
                p.limit,
            )
        })
        .await
    }

    #[tool(
        description = "The catalogue of stickers and ornaments add_sticker and add_ornament take, with the themes that feature each. Reads only."
    )]
    async fn list_decor(
        &self,
        Parameters(p): Parameters<Decor>,
    ) -> Result<CallToolResult, ErrorData> {
        executer(&self.racines, move |_| {
            outils::list_decor(p.kind.as_deref(), p.theme.as_deref())
        })
        .await
    }

    #[tool(
        description = "The album's history: the snapshots undo walks back through (newest first, each with its time and the tool that made the change) and the ones redo would bring back. Twenty are kept. An entry keeps its id through undo and redo; `history_id` in a write's answer is the id shown here. Reads only."
    )]
    async fn history(
        &self,
        Parameters(p): Parameters<AlbumSeul>,
    ) -> Result<CallToolResult, ErrorData> {
        executer(&self.racines, move |r| outils::history(r, &p.album)).await
    }

    #[tool(
        description = "Compose a new album from a folder of photos. Writes a new album folder inside a root (never over an existing album); the photo folder is only read. Can take minutes."
    )]
    async fn compose_album(
        &self,
        Parameters(p): Parameters<Composer>,
    ) -> Result<CallToolResult, ErrorData> {
        executer(&self.racines, move |r| {
            outils::compose_album(
                r,
                outils::Composition {
                    photos: &p.photos,
                    out: p.out.as_deref(),
                    format: p.format.as_deref(),
                    spreads: p.spreads,
                    title: p.title.as_deref(),
                    language: p.language.as_deref(),
                },
            )
        })
        .await
    }

    #[tool(
        description = "Recompose an album from its photos, optionally at another format or pace. Rewrites album.json; spreads edited or locked by hand are kept. Saves a snapshot first (undo). dry_run true tries it on a copy and writes nothing."
    )]
    async fn recompose_album(
        &self,
        Parameters(p): Parameters<Recomposer>,
    ) -> Result<CallToolResult, ErrorData> {
        executer(&self.racines, move |r| {
            outils::recompose_album(
                r,
                &p.album,
                p.format.as_deref(),
                p.language.as_deref(),
                p.dry_run.unwrap_or(false),
            )
        })
        .await
    }

    #[tool(
        description = "Put a theme on the album, or take it off (theme none). Rewrites album.json and copies the theme's font files next to it; saves a snapshot first (undo). Does not recompose. dry_run true (with preview) writes nothing, not even the fonts."
    )]
    async fn set_theme(
        &self,
        Parameters(p): Parameters<ThemeParams>,
    ) -> Result<CallToolResult, ErrorData> {
        executer(&self.racines, move |r| {
            outils::set_theme(
                r,
                &p.album,
                Some(&p.theme),
                p.language.as_deref(),
                outils::Essai {
                    a_blanc: p.dry_run.unwrap_or(false),
                    apercu: p.preview.unwrap_or(false),
                },
            )
        })
        .await
    }

    #[tool(
        description = "Apply several edits as one step, all or nothing, in memory in order: if one fails nothing is written and the error names it (operation number, op). One history snapshot, one report per operation. Each operation is a tool's arguments (minus album) plus op set to the tool's name; numbers are those valid at that point. Up to 100. dry_run true writes nothing and returns a diff; preview true adds the real render of up to three touched spreads. Every writing tool takes both."
    )]
    async fn apply_edits(
        &self,
        Parameters(p): Parameters<Lot>,
    ) -> Result<CallToolResult, ErrorData> {
        if p.operations.is_empty() || p.operations.len() > MAX_OPERATIONS {
            return executer(&self.racines, move |_| {
                Err(Erreur::argument(
                    "operations",
                    format!("give between 1 and {MAX_OPERATIONS} operations."),
                ))
            })
            .await;
        }
        executer(&self.racines, move |r| {
            outils::ecrire(
                r,
                &p.album,
                "apply_edits",
                p.operations,
                outils::Essai {
                    a_blanc: p.dry_run.unwrap_or(false),
                    apercu: p.preview.unwrap_or(false),
                },
            )
        })
        .await
    }

    #[tool(
        description = "Render the print PDF (and the cover PDF when the printer takes two files) at 300 dpi from the original photos, into the album folder, and preflight those files. Writes album-print.pdf, album-cover.pdf, export.json; returns path, size, SHA-256 and page count of each, the duration and the preflight. Nothing is sent anywhere."
    )]
    async fn export_pdf(
        &self,
        Parameters(p): Parameters<Prevol>,
    ) -> Result<CallToolResult, ErrorData> {
        executer(&self.racines, move |r| {
            outils::export_pdf(r, &p.album, p.profile.as_deref())
        })
        .await
    }

    #[tool(
        description = "Put the album back as it was before the last write (by any tool, one apply_edits counts as one). The state undone can be brought back with redo until a new write."
    )]
    async fn undo(
        &self,
        Parameters(p): Parameters<AlbumSeul>,
    ) -> Result<CallToolResult, ErrorData> {
        executer(&self.racines, move |r| outils::undo(r, &p.album)).await
    }

    #[tool(
        description = "Bring back what the last undo took away. Refused when nothing was undone or when a write came since."
    )]
    async fn redo(
        &self,
        Parameters(p): Parameters<AlbumSeul>,
    ) -> Result<CallToolResult, ErrorData> {
        executer(&self.racines, move |r| outils::redo(r, &p.album)).await
    }

    #[tool(
        description = "Remove a photo from a spread. Rewrites album.json: the spread's layout shrinks to fit (a quad becomes a trio), an emptied spread leaves the album, the photo goes back to the reserve. Spread and slot count from 1."
    )]
    async fn remove_photo(
        &self,
        Parameters(p): Parameters<Sur<RemovePhoto>>,
    ) -> Result<CallToolResult, ErrorData> {
        self.op("remove_photo", p, Op::RemovePhoto).await
    }

    #[tool(
        description = "Add a reserve photo (src from list_reserve) at the end of a spread, whose layout grows by one. Rewrites album.json. Refused on a text page, a full spread, or a photo already on that spread."
    )]
    async fn add_photo(
        &self,
        Parameters(p): Parameters<Sur<AddPhoto>>,
    ) -> Result<CallToolResult, ErrorData> {
        self.op("add_photo", p, Op::AddPhoto).await
    }

    #[tool(
        description = "Move a photo to the end of another spread. Rewrites album.json: the source spread shrinks (or leaves the album when emptied), the target grows. Refused when the target is full or a text page, or when the source layout would lose a second photo."
    )]
    async fn move_photo(
        &self,
        Parameters(p): Parameters<Sur<MovePhoto>>,
    ) -> Result<CallToolResult, ErrorData> {
        self.op("move_photo", p, Op::MovePhoto).await
    }

    #[tool(description = "Swap two photos of one spread, crops with them. Rewrites album.json.")]
    async fn swap_photos(
        &self,
        Parameters(p): Parameters<Sur<SwapPhotos>>,
    ) -> Result<CallToolResult, ErrorData> {
        self.op("swap_photos", p, Op::SwapPhotos).await
    }

    #[tool(
        description = "Put a reserve photo (src from list_reserve) into a slot; the photo it replaces goes back to the reserve. Rewrites album.json."
    )]
    async fn place_photo(
        &self,
        Parameters(p): Parameters<Sur<PlacePhoto>>,
    ) -> Result<CallToolResult, ErrorData> {
        self.op("place_photo", p, Op::PlacePhoto).await
    }

    #[tool(
        description = "Bring a reserve photo back on the first photo spread near near_spread that can grow (after it, then before it). Rewrites album.json. Refuses text pages (text_page) and never lands on spread 1."
    )]
    async fn rescue_photo(
        &self,
        Parameters(p): Parameters<Sur<RescuePhoto>>,
    ) -> Result<CallToolResult, ErrorData> {
        self.op("rescue_photo", p, Op::RescuePhoto).await
    }

    #[tool(
        description = "Give a spread a layout from list_layouts. Rewrites album.json. A layout with fewer cells drops trailing photos to the reserve (reported); layouts with no photo cell (blank, text, half-title, colophon) are refused."
    )]
    async fn change_layout(
        &self,
        Parameters(p): Parameters<Sur<ChangeLayout>>,
    ) -> Result<CallToolResult, ErrorData> {
        self.op("change_layout", p, Op::ChangeLayout).await
    }

    #[tool(
        description = "Set a photo's crop: focal point (0 to 1 on each axis, the point kept at the cell's centre) and zoom 1 to 4. Absent fields keep their value. Rewrites album.json."
    )]
    async fn set_crop(
        &self,
        Parameters(p): Parameters<Sur<SetCrop>>,
    ) -> Result<CallToolResult, ErrorData> {
        self.op("set_crop", p, Op::SetCrop).await
    }

    #[tool(
        description = "Tilt a photo (-45 to 45 degrees), give it a white border (0 to 20 mm) or cut it to a shape (arch, ellipse, pill, one rounded corner). A tilted or bordered photo is kept inside its page, never across the fold. Absent fields keep their value; reset gives the layout's look back. Look at the page after: a shape can cut a face. Rewrites album.json."
    )]
    async fn set_photo_look(
        &self,
        Parameters(p): Parameters<Sur<SetPhotoLook>>,
    ) -> Result<CallToolResult, ErrorData> {
        self.op("set_photo_look", p, Op::SetPhotoLook).await
    }

    #[tool(
        description = "Set a photo's exposure and contrast (-1 to 1) and black and white. Name the photo by src, or spread and slot. Rewrites album.json; the adjustment follows the photo. veil darkens the bottom of the photo in that slot only, for light text set over it."
    )]
    async fn set_adjustments(
        &self,
        Parameters(p): Parameters<Sur<SetAdjustments>>,
    ) -> Result<CallToolResult, ErrorData> {
        self.op("set_adjustments", p, Op::SetAdjustments).await
    }

    #[tool(description = "Set or clear the caption under one photo. Rewrites album.json.")]
    async fn set_photo_caption(
        &self,
        Parameters(p): Parameters<Sur<SetPhotoCaption>>,
    ) -> Result<CallToolResult, ErrorData> {
        self.op("set_photo_caption", p, Op::SetPhotoCaption).await
    }

    #[tool(description = "Set or clear a spread's chapter title. Rewrites album.json.")]
    async fn set_chapter_title(
        &self,
        Parameters(p): Parameters<Sur<SetChapterTitle>>,
    ) -> Result<CallToolResult, ErrorData> {
        self.op("set_chapter_title", p, Op::SetChapterTitle).await
    }

    #[tool(
        description = "Set the text of a text page (a spread made by insert_spread with kind text). Rewrites album.json; refused on other spreads."
    )]
    async fn set_page_text(
        &self,
        Parameters(p): Parameters<Sur<SetPageText>>,
    ) -> Result<CallToolResult, ErrorData> {
        self.op("set_page_text", p, Op::SetPageText).await
    }

    #[tool(
        description = "Append each photo's trusted date to its caption (enabled true) or remove those dates (false), on all spreads or the ones listed. Rewrites album.json; reports how many."
    )]
    async fn date_captions(
        &self,
        Parameters(p): Parameters<Sur<DateCaptions>>,
    ) -> Result<CallToolResult, ErrorData> {
        self.op("date_captions", p, Op::DateCaptions).await
    }

    #[tool(description = "Move a spread to another position. Rewrites album.json.")]
    async fn move_spread(
        &self,
        Parameters(p): Parameters<Sur<MoveSpread>>,
    ) -> Result<CallToolResult, ErrorData> {
        self.op("move_spread", p, Op::MoveSpread).await
    }

    #[tool(
        description = "Copy a spread right behind itself (the copy is unlocked). Rewrites album.json."
    )]
    async fn duplicate_spread(
        &self,
        Parameters(p): Parameters<Sur<DuplicateSpread>>,
    ) -> Result<CallToolResult, ErrorData> {
        self.op("duplicate_spread", p, Op::DuplicateSpread).await
    }

    #[tool(
        description = "Insert a blank or text spread after a position (0 = at the start; default: before the colophon). Rewrites album.json."
    )]
    async fn insert_spread(
        &self,
        Parameters(p): Parameters<Sur<InsertSpread>>,
    ) -> Result<CallToolResult, ErrorData> {
        self.op("insert_spread", p, Op::InsertSpread).await
    }

    #[tool(description = "Remove a whole spread, photos back to the reserve. Rewrites album.json.")]
    async fn remove_spread(
        &self,
        Parameters(p): Parameters<Sur<RemoveSpread>>,
    ) -> Result<CallToolResult, ErrorData> {
        self.op("remove_spread", p, Op::RemoveSpread).await
    }

    #[tool(
        description = "Lock a spread so recompose_album keeps it exactly, or unlock it (locked true or false). Rewrites album.json."
    )]
    async fn lock_spread(
        &self,
        Parameters(p): Parameters<Sur<LockSpread>>,
    ) -> Result<CallToolResult, ErrorData> {
        self.op("lock_spread", p, Op::LockSpread).await
    }

    #[tool(
        description = "Give a spread back the composer's first proposal (layout, photos, captions, objects), unlocked and unedited. Rewrites album.json; needs album.origin.json and refuses spreads inserted by hand."
    )]
    async fn restore_spread(
        &self,
        Parameters(p): Parameters<Sur<RestoreSpread>>,
    ) -> Result<CallToolResult, ErrorData> {
        self.op("restore_spread", p, Op::RestoreSpread).await
    }

    #[tool(
        description = "Change the cover: title, subtitle, back-cover text, photo (src, or none) and its crop; the back-cover photo (back_photo, with its position, size and crop) and the size of the back-cover text (back_font_size_pt). Absent fields keep their value. Rewrites album.json. The cover colour is set_background with target cover."
    )]
    async fn set_cover(
        &self,
        Parameters(p): Parameters<Sur<SetCover>>,
    ) -> Result<CallToolResult, ErrorData> {
        self.op("set_cover", p, Op::SetCover).await
    }

    #[tool(
        description = "Set a background colour (#rrggbb or rrggbb, or none for paper white): target page (spread and side left/right/both), all_pages, or cover. Rewrites album.json."
    )]
    async fn set_background(
        &self,
        Parameters(p): Parameters<Sur<SetBackground>>,
    ) -> Result<CallToolResult, ErrorData> {
        self.op("set_background", p, Op::SetBackground).await
    }

    #[tool(
        description = "Add or remove the half-title page that opens the book. Rewrites album.json; needs the composition facts the album was made with."
    )]
    async fn set_half_title(
        &self,
        Parameters(p): Parameters<Sur<SetHalfTitle>>,
    ) -> Result<CallToolResult, ErrorData> {
        self.op("set_half_title", p, Op::SetHalfTitle).await
    }

    #[tool(
        description = "Add or remove the colophon page that closes the book. Rewrites album.json; needs the composition facts the album was made with."
    )]
    async fn set_colophon(
        &self,
        Parameters(p): Parameters<Sur<SetColophon>>,
    ) -> Result<CallToolResult, ErrorData> {
        self.op("set_colophon", p, Op::SetColophon).await
    }

    #[tool(
        description = "Rename the album; an untitled cover and the half-title follow. Rewrites album.json."
    )]
    async fn rename_album(
        &self,
        Parameters(p): Parameters<Sur<RenameAlbum>>,
    ) -> Result<CallToolResult, ErrorData> {
        self.op("rename_album", p, Op::RenameAlbum).await
    }

    #[tool(
        description = "Fill empty slots and empty spreads with reserve photos that print well there. Rewrites album.json."
    )]
    async fn fill_empty_slots(
        &self,
        Parameters(p): Parameters<Sur<FillEmptySlots>>,
    ) -> Result<CallToolResult, ErrorData> {
        self.op("fill_empty_slots", p, Op::FillEmptySlots).await
    }

    #[tool(
        description = "Add a free text block on a spread. Without x and y it is born centred and clear of the photos; with them, exactly there. Coordinates are mm from the TOP-LEFT of the spread sheet. Rewrites album.json; returns the object number and warnings (crosses_fold, outside_margin, overlaps_photo, text_overflow)."
    )]
    async fn add_text_block(
        &self,
        Parameters(p): Parameters<Sur<AddTextBlock>>,
    ) -> Result<CallToolResult, ErrorData> {
        self.op("add_text_block", p, Op::AddTextBlock).await
    }

    #[tool(
        description = "Add a typographic ornament (id from list_decor) on a spread. Coordinates are mm from the TOP-LEFT of the sheet; width sets the size, the height follows the drawing. Rewrites album.json; returns the object number and warnings."
    )]
    async fn add_ornament(
        &self,
        Parameters(p): Parameters<Sur<AddOrnament>>,
    ) -> Result<CallToolResult, ErrorData> {
        self.op("add_ornament", p, Op::AddOrnament).await
    }

    #[tool(
        description = "Add a sticker (id from list_decor) on a spread. Coordinates are mm from the TOP-LEFT of the sheet; width sets the size, the height follows the drawing. Rewrites album.json; returns the object number and warnings."
    )]
    async fn add_sticker(
        &self,
        Parameters(p): Parameters<Sur<AddSticker>>,
    ) -> Result<CallToolResult, ErrorData> {
        self.op("add_sticker", p, Op::AddSticker).await
    }

    #[tool(
        description = "Add the map of the album's photos (their GPS positions, named after the nearest GeoNames town) on one page of a spread: it fills the page's content box, never crosses the fold. add_places puts places of your own on it. Refused with empty_map when the photos give fewer than two places and none is added. Rewrites album.json; returns the object number. set_map tunes it."
    )]
    async fn add_map(
        &self,
        Parameters(p): Parameters<Sur<AddMap>>,
    ) -> Result<CallToolResult, ErrorData> {
        self.op("add_map", p, Op::AddMap).await
    }

    #[tool(
        description = "Change a map's settings (the object must be a map, read_spread says which): palette, pins, names, route, framing, title, frame, scale, background (simple or detailed), its places by the stable ids read_map lists, places of your own and their order. Absent fields keep their value. A place with a position, style or note of its own never merges into a group of pins. A journey map keeps its steps: no added, moved or reordered place. When hiding places changes the drawing's shape, the box keeps its centre and area. Rewrites album.json; returns the map as read_map does."
    )]
    async fn set_map(
        &self,
        Parameters(p): Parameters<Sur<SetMap>>,
    ) -> Result<CallToolResult, ErrorData> {
        self.op("set_map", p, Op::SetMap).await
    }

    #[tool(
        description = "One map in detail: its source (the album's photos, or a range of journey steps), its settings, the framing it draws, its places in order with their stable ids, names, positions, styles and photo counts (hidden ones included), or why it draws nothing. Reads only."
    )]
    async fn read_map(
        &self,
        Parameters(p): Parameters<UneCarte>,
    ) -> Result<CallToolResult, ErrorData> {
        executer(&self.racines, move |r| {
            outils::read_map(r, &p.album, p.spread, p.object)
        })
        .await
    }

    #[tool(
        description = "Change a free object (numbers from read_spread): box x, y, w, h in mm from the TOP-LEFT of the sheet, angle, text, size_pt, align, color. Absent fields keep their value. Size must be positive. Rewrites album.json; never refuses a position, warns instead (crosses_fold, outside_margin, overlaps_photo, text_overflow)."
    )]
    async fn update_object(
        &self,
        Parameters(p): Parameters<Sur<UpdateObject>>,
    ) -> Result<CallToolResult, ErrorData> {
        self.op("update_object", p, Op::UpdateObject).await
    }

    #[tool(
        description = "Push a free object by dx (right) and dy (down) millimetres. The fold stops it (stopped_at_fold), the margin only warns. Rewrites album.json."
    )]
    async fn nudge_object(
        &self,
        Parameters(p): Parameters<Sur<NudgeObject>>,
    ) -> Result<CallToolResult, ErrorData> {
        self.op("nudge_object", p, Op::NudgeObject).await
    }

    #[tool(
        description = "Copy a free object on its spread, 4 mm down and right, on top. Rewrites album.json."
    )]
    async fn duplicate_object(
        &self,
        Parameters(p): Parameters<Sur<DuplicateObject>>,
    ) -> Result<CallToolResult, ErrorData> {
        self.op("duplicate_object", p, Op::DuplicateObject).await
    }

    #[tool(
        description = "Copy a free object to another spread, keeping its place unless it lands on a photo. Rewrites album.json."
    )]
    async fn copy_object_to_spread(
        &self,
        Parameters(p): Parameters<Sur<CopyObjectToSpread>>,
    ) -> Result<CallToolResult, ErrorData> {
        self.op("copy_object_to_spread", p, Op::CopyObjectToSpread)
            .await
    }

    #[tool(
        description = "Remove a free object; those above it move down one rank. Rewrites album.json."
    )]
    async fn remove_object(
        &self,
        Parameters(p): Parameters<Sur<RemoveObject>>,
    ) -> Result<CallToolResult, ErrorData> {
        self.op("remove_object", p, Op::RemoveObject).await
    }
}

#[derive(Deserialize, schemars::JsonSchema)]
struct ComposeEtRevoir {
    /// Folder of photos to compose from.
    photos: String,
    /// Album title.
    title: Option<String>,
}

#[prompt_router]
impl Booklibre {
    #[prompt(
        name = "compose_and_review",
        description = "Compose an album from a folder of photos, look at every spread, fix what is wrong, check the preflight and export the PDF."
    )]
    async fn compose_and_review(
        &self,
        Parameters(a): Parameters<ComposeEtRevoir>,
    ) -> Result<Vec<PromptMessage>, ErrorData> {
        let titre = a
            .title
            .map(|t| format!(" with the title {t:?}"))
            .unwrap_or_default();
        Ok(vec![PromptMessage::new_text(
            Role::User,
            format!(
                "Make a print-ready photo album from the folder {photos}{titre} with the \
                 booklibre tools.\n\n\
                 1. compose_album (photos: {photos}). Note the `folder` it returns: it names the \
                    album in every other tool.\n\
                 2. read_album for the overview, then for EVERY spread: view_spread to look at it (view_cover for the cover), \
                    and read_spread when you need exact numbers. Judge as a designer would: photos \
                    cropped on a face or a horizon, a cramped or empty layout, a caption in the \
                    wrong place, a spread that repeats its neighbour.\n\
                 3. Fix with the edit tools, in small steps, or several at once with apply_edits \
                    (all or nothing, one undo). change_layout picks from list_layouts; set_crop \
                    reframes; swap_photos, move_photo and remove_photo reorder; list_reserve and \
                    add_photo or rescue_photo bring a left-out photo back; set_photo_caption, \
                    set_chapter_title and set_cover write the words. Coordinates are mm from the \
                    TOP-LEFT of the spread sheet, as in the image. Look again after each fix.\n\
                 4. A good fix goes wrong sometimes: undo and redo are there, history lists them.\n\
                 5. preflight: every `blocking` defect must go; read the warnings and decide.\n\
                 6. export_pdf, and report the files, their pages and sizes, and anything left for \
                    the person to decide. Do not order or share anything: that stays with them.",
                photos = a.photos
            ),
        )])
    }
}

const INSTRUCTIONS: &str = "Booklibre turns a folder of photos into a print-ready photo album, and this server edits it as the app's editor does. Name an album by its folder name (list_albums gives it) or its absolute path; two albums with the same name are refused until you give the path. Spreads, slots and free objects are numbered from 1. Lengths are millimetres, origin at the TOP-LEFT of the spread sheet (bleed included), x to the right, y downwards, the same frame as the view_spread image; a box is its top-left corner plus w and h, an angle is counter-clockwise degrees around the centre; the fold is x = sheet width / 2. Every write rewrites album.json after saving a snapshot: undo, redo and history walk through the last twenty; apply_edits runs several edits all-or-nothing as one step. Writes refuse an album open in the Booklibre app. Errors carry a stable code and say which tool or argument to fix. view_spread and view_cover show the real page (the PDF the engine writes); mode \"mockup\" is a fast sketch. A good loop: compose_album, then read_album and view_spread on each spread, fix with the edit tools, preflight, export_pdf. Nothing goes over the network: ordering, quotes and sharing stay with the person.";

const DOC_CONVENTIONS: &str = include_str!("../../../docs/mcp.md");
const URI_CONVENTIONS: &str = "booklibre://docs/conventions";

#[prompt_handler]
#[tool_handler(name = "booklibre")]
impl ServerHandler for Booklibre {
    fn get_info(&self) -> rmcp::model::ServerConfig {
        rmcp::model::ServerConfig::new(
            rmcp::model::ServerCapabilities::builder()
                .enable_tools()
                .enable_prompts()
                .enable_resources()
                .build(),
        )
        .with_server_info(rmcp::model::Implementation::new(
            "booklibre",
            env!("CARGO_PKG_VERSION"),
        ))
        .with_instructions(INSTRUCTIONS.to_string())
    }

    async fn list_resources(
        &self,
        _: Option<PaginatedRequestParams>,
        _: RequestContext<RoleServer>,
    ) -> Result<ListResourcesResult, ErrorData> {
        Ok(ListResourcesResult::with_all_items(vec![Resource::new(
            URI_CONVENTIONS,
            "conventions",
        )
        .with_title("Booklibre MCP: tools, conventions, examples")
        .with_description("Numbering, coordinates, errors, history and the full list of tools.")
        .with_mime_type("text/markdown")]))
    }

    async fn read_resource(
        &self,
        r: ReadResourceRequestParams,
        _: RequestContext<RoleServer>,
    ) -> Result<rmcp::model::ReadResourceResponse, ErrorData> {
        if r.uri != URI_CONVENTIONS {
            return Err(ErrorData::invalid_params(
                format!("unknown resource {}: only {URI_CONVENTIONS}", r.uri),
                None,
            ));
        }
        Ok(ReadResourceResult::new(vec![ResourceContents::text(
            DOC_CONVENTIONS,
            URI_CONVENTIONS,
        )
        .with_mime_type("text/markdown")])
        .into())
    }
}

/// Les racines demandées, ou `None` quand `--help` ou `--version` a déjà
/// répondu : une bibliothèque ne quitte pas le processus à la place de l'app.
fn lire_arguments(args: Vec<String>) -> Result<Option<Vec<PathBuf>>, String> {
    let mut racines = Vec::new();
    let mut args = args.into_iter();
    while let Some(a) = args.next() {
        match a.as_str() {
            "--racine" | "--root" => racines.push(PathBuf::from(
                args.next().ok_or("--racine expects a folder")?,
            )),
            "--help" | "-h" => {
                println!("{AIDE}");
                return Ok(None);
            }
            "--version" | "-V" => {
                println!("booklibre-mcp {}", env!("CARGO_PKG_VERSION"));
                return Ok(None);
            }
            _ => return Err(format!("unknown argument: {a}\n\n{AIDE}")),
        }
    }
    Ok(Some(racines))
}

pub use bac::BacASable;

/// Sert MCP sur stdin et stdout jusqu'à la fermeture de stdin. `args` sont
/// les arguments du serveur, sans le nom du programme (`--racine`, `--help`,
/// `--version`). Rend le code de sortie : 0 à la fermeture de stdin, 1 sur
/// une erreur du transport, 2 sur des arguments refusés.
pub fn servir_stdio(args: Vec<String>) -> std::process::ExitCode {
    servir_stdio_avec(args, None)
}

/// [`servir_stdio`], sous le bac à sable que l'app décrit (édition Mac App
/// Store) : les dossiers de photos s'ouvrent par les marque-pages de l'app, et
/// ce qu'elle n'a jamais ouvert se refuse en clair.
pub fn servir_stdio_avec(
    args: Vec<String>,
    bac: Option<Arc<dyn BacASable>>,
) -> std::process::ExitCode {
    use std::process::ExitCode;
    // Avant tout : le binaire peut être remplacé pendant que le serveur tourne.
    rendu::moteur();
    let sous_bac = bac.is_some();
    let racines = match lire_arguments(args).and_then(|r| match r {
        None => Ok(None),
        Some(r) if r.is_empty() => Ok(Some(Racines::par_defaut())),
        Some(r) => Racines::donnees(&r).map(Some),
    }) {
        Ok(Some(r)) => match bac {
            Some(b) => r.avec_bac(b),
            None => r,
        },
        Ok(None) => return ExitCode::SUCCESS,
        Err(e) => {
            if sous_bac {
                eprintln!(
                    "{e} (the App Store edition reaches only the albums in its own folder: start it with --mcp alone)"
                );
            } else {
                eprintln!("{e}");
            }
            return ExitCode::from(2);
        }
    };
    if racines.liste().is_empty() {
        eprintln!(
            "booklibre-mcp: no root (the app's album folder does not exist yet); use --racine"
        );
    }
    let serveur = Booklibre {
        racines: Arc::new(racines),
    };
    let rt = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(rt) => rt,
        Err(e) => {
            eprintln!("booklibre-mcp: tokio runtime: {e}");
            return ExitCode::FAILURE;
        }
    };
    let fin = rt.block_on(async move {
        let service = serveur.serve(rmcp::transport::stdio()).await?;
        service.waiting().await?;
        Ok::<_, Box<dyn std::error::Error + Send + Sync>>(())
    });
    // Stdin fermé, on part tout de suite : un client attend peu (Claude Code
    // tue au bout de 300 ms sous Windows), et une tâche bloquante qui
    // traînerait dans le runtime ne doit pas retenir la sortie.
    rt.shutdown_timeout(std::time::Duration::from_millis(50));
    match fin {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("booklibre-mcp: {e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests_arguments {
    use super::lire_arguments;
    use std::path::PathBuf;

    fn v(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn aide_et_version_rendent_la_main_sans_quitter() {
        assert_eq!(lire_arguments(v(&["--help"])), Ok(None));
        assert_eq!(lire_arguments(v(&["--version"])), Ok(None));
    }

    #[test]
    fn les_racines_et_les_refus() {
        assert_eq!(lire_arguments(v(&[])), Ok(Some(vec![])));
        assert_eq!(
            lire_arguments(v(&["--racine", "/a", "--root", "/b"])),
            Ok(Some(vec![PathBuf::from("/a"), PathBuf::from("/b")]))
        );
        assert!(lire_arguments(v(&["--racine"])).is_err());
        assert!(lire_arguments(v(&["--zzz"])).is_err());
    }
}
