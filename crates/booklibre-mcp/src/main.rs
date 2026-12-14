//! booklibre-mcp : le serveur MCP de Booklibre, en stdio.
//!
//! Il expose `booklibre-core` en outils pour qu'un assistant compose, lise,
//! corrige et exporte un album. Aucun réseau : ni commande, ni devis, ni
//! aperçu publié. Tout ce qu'il écrit est sous ses racines (`--racine`), et
//! jamais dans un album que l'app tient ouvert.

mod ecriture;
mod maquette;
mod outils;
mod racines;

use base64::Engine;
use outils::{Reponse, R};
use racines::Racines;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{CallToolResult, ContentBlock};
use rmcp::{schemars, tool, tool_handler, tool_router, ErrorData, ServerHandler, ServiceExt};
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
        Err(e) => CallToolResult::error(vec![ContentBlock::text(e)]),
    })
}

// --- Paramètres -------------------------------------------------------------

#[derive(Deserialize, schemars::JsonSchema)]
struct Rien {}

#[derive(Deserialize, schemars::JsonSchema)]
struct AlbumSeul {
    /// The album folder: an absolute path, or a folder name inside a root.
    album: String,
}

#[derive(Deserialize, schemars::JsonSchema)]
struct UnePlanche {
    /// The album folder: an absolute path, or a folder name inside a root.
    album: String,
    /// Spread number, from 1.
    spread: usize,
}

#[derive(Deserialize, schemars::JsonSchema)]
struct Prevol {
    /// The album folder: an absolute path, or a folder name inside a root.
    album: String,
    /// Printer profile: cloudprinter (default), prodigi, lulu, generique.
    profile: Option<String>,
}

#[derive(Deserialize, schemars::JsonSchema)]
struct ReserveParams {
    /// The album folder: an absolute path, or a folder name inside a root.
    album: String,
    /// Spread number, from 1. Given: the reserve ranked for that spread.
    /// Absent: every photo the composition left out, with its reason.
    spread: Option<usize>,
}

#[derive(Deserialize, schemars::JsonSchema)]
struct Composer {
    /// Folder of photos to compose from. Only read, never written.
    photos: String,
    /// Where to write the album, inside a root. Default: a new folder named
    /// after the photo folder in the first root.
    out: Option<String>,
    /// Page format: carre-21 (default), carre-30, portrait-20x25, portrait-a4,
    /// paysage-a4, paysage-28x21, or WIDTHxHEIGHT in millimetres.
    format: Option<String>,
    /// Pace: aeree, equilibree (default), dense.
    density: Option<String>,
    /// Target number of spreads (double pages). Default 48.
    spreads: Option<usize>,
    /// Album title. Default: the photo folder's name.
    title: Option<String>,
    /// Language of the words the book prints: fr (default) or en.
    language: Option<String>,
}

#[derive(Deserialize, schemars::JsonSchema)]
struct Recomposer {
    /// The album folder: an absolute path, or a folder name inside a root.
    album: String,
    /// A new page format, or absent to keep the album's.
    format: Option<String>,
    /// A new pace (aeree, equilibree, dense), or absent to keep the album's.
    density: Option<String>,
    /// Language of the words the book prints: fr (default) or en.
    language: Option<String>,
}

#[derive(Deserialize, schemars::JsonSchema)]
struct Titre {
    /// The album folder: an absolute path, or a folder name inside a root.
    album: String,
    /// The new title.
    title: String,
}

#[derive(Deserialize, schemars::JsonSchema)]
struct Legende {
    /// The album folder: an absolute path, or a folder name inside a root.
    album: String,
    /// Spread number, from 1.
    spread: usize,
    /// Slot number on that spread, from 1: sets that photo's caption. Absent:
    /// sets the spread's chapter title.
    slot: Option<usize>,
    /// The text. Empty clears it.
    text: String,
}

#[derive(Deserialize, schemars::JsonSchema)]
struct ThemeParams {
    /// The album folder: an absolute path, or a folder name inside a root.
    album: String,
    /// mariage, anniversaire, vacances, naissance, famille; "none" or null
    /// removes the album's theme.
    theme: Option<String>,
    /// Language for captions a theme brings to an album that had none: fr or en.
    language: Option<String>,
}

#[derive(Deserialize, schemars::JsonSchema)]
struct Fond {
    /// The album folder: an absolute path, or a folder name inside a root.
    album: String,
    /// Spread number, from 1.
    spread: usize,
    /// left, right or both.
    side: String,
    /// #rrggbb, or null for paper white.
    color: Option<String>,
}

// --- Outils -----------------------------------------------------------------

#[tool_router]
impl Booklibre {
    #[tool(
        description = "List the albums in the server's roots: title, format, number of spreads, last modification. Reads only."
    )]
    async fn list_albums(
        &self,
        Parameters(_): Parameters<Rien>,
    ) -> Result<CallToolResult, ErrorData> {
        executer(&self.racines, outils::list_albums).await
    }

    #[tool(
        description = "Summary of one album: format, theme, fonts, chapters, spreads, photos, captions, schema version. Reads only."
    )]
    async fn read_album(
        &self,
        Parameters(p): Parameters<AlbumSeul>,
    ) -> Result<CallToolResult, ErrorData> {
        executer(&self.racines, move |r| outils::read_album(r, &p.album)).await
    }

    #[tool(
        description = "The scene of one spread: slots, photos with their crop, texts, free objects, backgrounds, in millimetres. Reads only."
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
        description = "A PNG mockup of one spread (about 1600 px wide): photos at their crop from the thumbnails, texts as numbered colour blocks. Not the print: the PDF is the reference. Reads only."
    )]
    async fn view_spread(
        &self,
        Parameters(p): Parameters<UnePlanche>,
    ) -> Result<CallToolResult, ErrorData> {
        executer(&self.racines, move |r| {
            outils::view_spread(r, &p.album, p.spread)
        })
        .await
    }

    #[tool(
        description = "Preflight the album against a printer profile (default cloudprinter): blocking issues and warnings. Reads only."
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
        description = "The photos the album does not show: all of them with the reason they were left out, or, for one spread, the reserve ranked for it. Reads only."
    )]
    async fn list_reserve(
        &self,
        Parameters(p): Parameters<ReserveParams>,
    ) -> Result<CallToolResult, ErrorData> {
        executer(&self.racines, move |r| {
            outils::list_reserve(r, &p.album, p.spread)
        })
        .await
    }

    #[tool(
        description = "The layouts that fit the photos of one spread, with how much each betrays their shapes (0 is a perfect fit). Reads only."
    )]
    async fn compatible_layouts(
        &self,
        Parameters(p): Parameters<UnePlanche>,
    ) -> Result<CallToolResult, ErrorData> {
        executer(&self.racines, move |r| {
            outils::compatible_layouts(r, &p.album, p.spread)
        })
        .await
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
                    density: p.density.as_deref(),
                    spreads: p.spreads,
                    title: p.title.as_deref(),
                    language: p.language.as_deref(),
                },
            )
        })
        .await
    }

    #[tool(
        description = "Recompose an album from its photos, optionally at another format or pace. Rewrites album.json; spreads edited or locked by hand are kept. Saves a copy first (undo)."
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
                p.density.as_deref(),
                p.language.as_deref(),
            )
        })
        .await
    }

    #[tool(
        description = "Fill empty slots and empty spreads with photos from the reserve that print well there. Rewrites album.json; saves a copy first (undo)."
    )]
    async fn fill_empty_slots(
        &self,
        Parameters(p): Parameters<AlbumSeul>,
    ) -> Result<CallToolResult, ErrorData> {
        executer(&self.racines, move |r| {
            outils::fill_empty_slots(r, &p.album)
        })
        .await
    }

    #[tool(
        description = "Rename the album; an untitled cover and the half-title follow. Rewrites album.json; saves a copy first (undo)."
    )]
    async fn set_title(
        &self,
        Parameters(p): Parameters<Titre>,
    ) -> Result<CallToolResult, ErrorData> {
        executer(&self.racines, move |r| {
            outils::set_title(r, &p.album, &p.title)
        })
        .await
    }

    #[tool(
        description = "Set or clear a photo's caption (with slot) or a spread's chapter title (without). Rewrites album.json; saves a copy first (undo)."
    )]
    async fn set_caption(
        &self,
        Parameters(p): Parameters<Legende>,
    ) -> Result<CallToolResult, ErrorData> {
        executer(&self.racines, move |r| {
            outils::set_caption(r, &p.album, p.spread, p.slot, &p.text)
        })
        .await
    }

    #[tool(
        description = "Put a theme on the album, or take it off. Rewrites album.json and copies the theme's font files next to it; saves a copy first (undo). Does not recompose."
    )]
    async fn set_theme(
        &self,
        Parameters(p): Parameters<ThemeParams>,
    ) -> Result<CallToolResult, ErrorData> {
        executer(&self.racines, move |r| {
            outils::set_theme(r, &p.album, p.theme.as_deref(), p.language.as_deref())
        })
        .await
    }

    #[tool(
        description = "Set or clear the background colour of a spread's left page, right page or both. Rewrites album.json; saves a copy first (undo)."
    )]
    async fn set_page_background(
        &self,
        Parameters(p): Parameters<Fond>,
    ) -> Result<CallToolResult, ErrorData> {
        executer(&self.racines, move |r| {
            outils::set_page_background(r, &p.album, p.spread, &p.side, p.color.as_deref())
        })
        .await
    }

    #[tool(
        description = "Render the print PDF (and the cover PDF when the printer takes two files) at 300 dpi from the original photos, into the album folder, and preflight those files. Writes album-print.pdf, album-cover.pdf, export.json. Nothing is sent anywhere."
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
        description = "Put back album.json as it was before this server's last write to it, and drop that copy from the history (20 kept)."
    )]
    async fn undo(
        &self,
        Parameters(p): Parameters<AlbumSeul>,
    ) -> Result<CallToolResult, ErrorData> {
        executer(&self.racines, move |r| outils::undo(r, &p.album)).await
    }
}

#[tool_handler(
    name = "booklibre",
    instructions = "Booklibre turns a folder of photos into a print-ready photo album. Spreads and slots are numbered from 1. Writes refuse an album open in the Booklibre app; every write to album.json keeps a copy that `undo` restores. view_spread is a mockup: the PDF is the reference. Nothing goes over the network: ordering and sharing stay with the person."
)]
impl ServerHandler for Booklibre {}

fn lire_arguments() -> Result<Vec<PathBuf>, String> {
    let mut racines = Vec::new();
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--racine" | "--root" => racines.push(PathBuf::from(
                args.next().ok_or("--racine expects a folder")?,
            )),
            "--help" | "-h" => {
                println!("{AIDE}");
                std::process::exit(0);
            }
            "--version" | "-V" => {
                println!("booklibre-mcp {}", env!("CARGO_PKG_VERSION"));
                std::process::exit(0);
            }
            _ => return Err(format!("unknown argument: {a}\n\n{AIDE}")),
        }
    }
    Ok(racines)
}

fn main() {
    let racines = match lire_arguments().and_then(|r| {
        if r.is_empty() {
            Ok(Racines::par_defaut())
        } else {
            Racines::donnees(&r)
        }
    }) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(2);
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
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime tokio");
    let fin = rt.block_on(async move {
        let service = serveur.serve(rmcp::transport::stdio()).await?;
        service.waiting().await?;
        Ok::<_, Box<dyn std::error::Error + Send + Sync>>(())
    });
    if let Err(e) = fin {
        eprintln!("booklibre-mcp: {e}");
        std::process::exit(1);
    }
}
