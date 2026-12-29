//! Booklibre engine. Everything between a folder of photos and a rendered
//! album lives here: scanning, metadata, curation, layout, PDF. The CLI and
//! the desktop app are both thin shells over this crate.

pub mod accueil;
pub mod analyze;
pub mod apercu;
pub mod arrivage;
pub mod audit;
pub mod banc;
pub mod bascule;
pub mod build;
pub mod cadre;
pub mod carte;
pub mod codes;
pub mod colophon;
pub mod confinement;
pub mod contour;
pub mod couleur;
pub mod cover;
pub mod edition;
pub mod export;
pub mod face;
pub mod fiche;
pub mod font;
pub mod format;
pub mod gabarit;
pub mod garde;
pub mod habit;
pub mod heic;
pub mod icc;
pub mod imposition;
pub mod langue;
pub mod layout;
pub mod legende;
pub mod lieu_du_pont;
pub mod livres;
pub mod log;
pub mod maison;
pub mod meta;
pub mod model;
pub mod ornement;
pub mod ouvert;
pub mod pdf;
pub mod pdfx;
pub mod pipeline;
pub mod places;
pub mod pont;
pub mod portable;
pub mod prevol;
pub mod print;
pub mod printer;
pub mod qualite;
pub mod recomposition;
pub mod reglage;
pub mod relais;
pub mod releve;
pub mod reprise;
pub mod reserve;
pub mod scan;
pub mod scene;
pub mod sticker;
pub mod survol;
pub mod sync;
pub mod theme;
pub mod thumb;
pub mod transformer;
pub mod voyage;

pub use build::{
    build_album, composer, releve, render_album_pdf, write_album_json, BuildOptions, BuildReport,
};
pub use model::{Album, Size, Slot, Spread};
pub use print::render_print_pdf;
pub use releve::Releve;
// The shells reason about capture times (pinned-spread anchors) and decode
// thumbnails (detected-focal lookups) without carrying their own pins.
pub use chrono;
pub use image;
