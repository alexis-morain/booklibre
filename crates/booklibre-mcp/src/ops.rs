//! Les opérations d'édition : une par geste de l'éditeur, les mêmes pour chaque
//! outil et pour `apply_edits`. Un outil est une opération seule ; `apply_edits`
//! en enchaîne plusieurs en mémoire, tout ou rien.
//!
//! Tout ce que l'appelant écrit se compte à partir de 1 (planches, cases,
//! objets) et se mesure dans le repère de [`crate::repere`] (millimètres,
//! origine en haut à gauche). Le noyau compte à partir de 0, en bas à gauche :
//! la conversion est ici, et nulle part ailleurs.

use crate::erreur::{indice, rang, Erreur};
use crate::repere::{arrondi, Repere};
use booklibre_core::edition::{self, CoteDuFond, GenreDePlanche};
use booklibre_core::model::{Album, Alignement, Contenu, Cover, Discard, Objet, Reglage, Slot};
use booklibre_core::pdf::{self, Rect, SpreadGeometry};
use booklibre_core::scene;
use rmcp::schemars::{self, JsonSchema};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::Path;

pub struct Ctx<'a> {
    pub dir: &'a Path,
}

// ---------------------------------------------------------------------------
// Les arguments
// ---------------------------------------------------------------------------

/// Remove one photo from a spread. The spread's layout shrinks to fit what is
/// left (a quad becomes a trio); an emptied spread leaves the album. The photo
/// goes back to the reserve.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RemovePhoto {
    /// Spread number, from 1.
    pub spread: usize,
    /// Slot number on that spread, from 1.
    pub slot: usize,
}

/// Put a reserve photo at the end of a spread, whose layout grows by one.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AddPhoto {
    /// Spread number, from 1.
    pub spread: usize,
    /// The photo's path as list_reserve gives it.
    pub src: String,
}

/// Move a photo to another spread, added at its end. The source spread
/// shrinks, the target grows.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MovePhoto {
    /// Spread the photo is on, from 1.
    pub from_spread: usize,
    /// Slot of the photo on that spread, from 1.
    pub slot: usize,
    /// Spread to move it to, from 1.
    pub to_spread: usize,
}

/// Swap two photos of one spread, with their crops.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SwapPhotos {
    /// Spread number, from 1.
    pub spread: usize,
    /// First slot, from 1.
    pub slot_a: usize,
    /// Second slot, from 1.
    pub slot_b: usize,
}

/// Put a reserve photo into a slot. The photo that was there goes back to the
/// reserve.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PlacePhoto {
    /// Spread number, from 1.
    pub spread: usize,
    /// Slot to fill, from 1.
    pub slot: usize,
    /// The photo's path as list_reserve gives it.
    pub src: String,
}

/// Bring a reserve photo back into the album, on the first spread near
/// `near_spread` that can grow (the one after, then the one before). Never on
/// a text page, never on spread 1.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RescuePhoto {
    /// The photo's path as list_reserve gives it.
    pub src: String,
    /// Where to look first, spread number from 1. Default: next to the photo
    /// it lost to, else spread 2.
    pub near_spread: Option<usize>,
}

/// Give a spread another layout, chosen among list_layouts. A layout with
/// fewer cells drops the photos at the end of the spread (they go back to the
/// reserve). Layouts without photo cells (blank, text, half-title, colophon)
/// are not accepted: they would erase the photos.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ChangeLayout {
    /// Spread number, from 1.
    pub spread: usize,
    /// A layout name from list_layouts.
    pub layout: String,
}

/// Set a photo's crop. Absent fields keep their value.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetCrop {
    /// Spread number, from 1.
    pub spread: usize,
    /// Slot number, from 1.
    pub slot: usize,
    /// Horizontal point of the photo kept at the cell's centre: 0 = left edge, 1 = right edge.
    pub focal_x: Option<f64>,
    /// Vertical point of the photo kept at the cell's centre: 0 = top edge, 1 = bottom edge.
    pub focal_y: Option<f64>,
    /// Zoom from 1 (the photo exactly fills the cell) to 4.
    pub zoom: Option<f64>,
}

/// Tilt a photo, give it a white border, cut it to a shape. The look belongs to
/// the slot: another photo put there takes it, a new layout drops it. Absent
/// fields keep their value.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetPhotoLook {
    /// Spread number, from 1.
    pub spread: usize,
    /// Slot number, from 1.
    pub slot: usize,
    /// Tilt in counter-clockwise degrees, -45 to 45 (0 = straight).
    pub angle: Option<f64>,
    /// White border around the photo, in mm, 0 to 20.
    pub border_mm: Option<f64>,
    /// "arche" (arch, round top), "arche:bas" (round bottom), "rond" (ellipse filling the
    /// frame), "pilule" (pill), "coin:hg", "coin:hd", "coin:bg", "coin:bd" (one rounded
    /// corner: top-left, top-right, bottom-left, bottom-right), or "none" for the whole photo.
    pub shape: Option<String>,
    /// true gives the photo the look of its layout back; use it alone.
    pub reset: Option<bool>,
}

/// Set a photo's exposure, contrast and black-and-white. The adjustment follows
/// the photo wherever it is shown. Name the photo by `src`, or by `spread` and
/// `slot`. Absent fields keep their value; all neutral removes the adjustment.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetAdjustments {
    /// Spread number, from 1 (with `slot`).
    pub spread: Option<usize>,
    /// Slot number, from 1 (with `spread`).
    pub slot: Option<usize>,
    /// The photo's path, instead of spread and slot.
    pub src: Option<String>,
    /// Exposure in stops, -1 to 1 (0 = untouched).
    pub exposure: Option<f64>,
    /// Contrast, -1 to 1 (0 = untouched).
    pub contrast: Option<f64>,
    /// Black and white.
    pub black_and_white: Option<bool>,
    /// Darken the bottom of the photo so light text reads over it. Belongs to
    /// the slot, not to the photo: needs `spread` and `slot`.
    pub veil: Option<bool>,
}

/// Set or clear the caption under one photo.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetPhotoCaption {
    /// Spread number, from 1.
    pub spread: usize,
    /// Slot number, from 1.
    pub slot: usize,
    /// The caption; empty clears it.
    pub text: String,
}

/// Set or clear a spread's chapter title (printed on the spread).
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetChapterTitle {
    /// Spread number, from 1.
    pub spread: usize,
    /// The title; empty clears it.
    pub text: String,
}

/// Set the text of a text page (a spread made by insert_spread with kind
/// "text"). Lines print as typed.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetPageText {
    /// Spread number, from 1.
    pub spread: usize,
    /// The text.
    pub text: String,
}

/// Write each photo's date at the end of its caption (enabled: true), or take
/// those dates away again (enabled: false). Only dates the engine trusts are
/// written; anything else in a caption is left alone.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DateCaptions {
    /// true writes the dates, false removes them.
    pub enabled: bool,
    /// Spread numbers, from 1. Absent: every spread.
    pub spreads: Option<Vec<usize>>,
}

/// Move a spread to another position; the others shift.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MoveSpread {
    /// Spread number now, from 1.
    pub from_spread: usize,
    /// Position it should end up at, from 1.
    pub to_position: usize,
}

/// Copy a spread right behind itself (the copy is never locked).
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DuplicateSpread {
    /// Spread number, from 1.
    pub spread: usize,
}

/// Insert a blank or text spread. It becomes spread `after + 1`.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct InsertSpread {
    /// Insert after this spread: 0 = at the very start. Default: after the last
    /// spread (before the colophon, if there is one).
    pub after: Option<usize>,
    /// "blank" (default) or "text" (a page of free text, see set_page_text).
    pub kind: Option<String>,
}

/// Remove a whole spread, photos included (they go back to the reserve).
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RemoveSpread {
    /// Spread number, from 1.
    pub spread: usize,
}

/// Lock a spread so recompose_album keeps it exactly, or unlock it. Locking is
/// not an edit.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LockSpread {
    /// Spread number, from 1.
    pub spread: usize,
    /// true locks, false unlocks.
    pub locked: bool,
}

/// Give a spread back the version the composer first proposed (its layout,
/// photos, captions and objects as composed), unlocked and no longer marked
/// as edited. Needs album.origin.json; refuses spreads inserted by hand.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RestoreSpread {
    /// Spread number, from 1.
    pub spread: usize,
}

/// Change the cover. Absent fields keep their value. The cover background is
/// set by set_background with target "cover".
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetCover {
    /// Cover title; empty falls back to the album's title.
    pub title: Option<String>,
    /// Cover subtitle.
    pub subtitle: Option<String>,
    /// Text of the back cover.
    pub back_text: Option<String>,
    /// The cover photo: a photo's path (album or reserve), or "none" to remove it.
    pub photo: Option<String>,
    /// Horizontal crop point, 0 to 1 (see set_crop).
    pub focal_x: Option<f64>,
    /// Vertical crop point, 0 to 1.
    pub focal_y: Option<f64>,
    /// Zoom, 1 to 4.
    pub zoom: Option<f64>,
    /// The framed photo on the back cover: a photo's path (album or reserve), or "none" to
    /// remove it. A square frame set inside the page, never to the bleed.
    pub back_photo: Option<String>,
    /// Where the back photo sits: "top" (default), "center" or "bottom".
    pub back_photo_position: Option<String>,
    /// How big the back photo is: "small", "medium" (default) or "large".
    pub back_photo_size: Option<String>,
    /// Horizontal crop point of the back photo, 0 to 1.
    pub back_focal_x: Option<f64>,
    /// Vertical crop point of the back photo, 0 to 1.
    pub back_focal_y: Option<f64>,
    /// Zoom of the back photo, 1 to 4.
    pub back_zoom: Option<f64>,
    /// Size of the back-cover text in points, 6 to 48; 0 gives it back to the automatic size
    /// the format picks.
    pub back_font_size_pt: Option<f64>,
}

/// Set a background colour: one page of a spread, every page of the album, or
/// the cover (and spine).
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetBackground {
    /// "page" (needs spread and side), "all_pages" or "cover".
    pub target: String,
    /// Spread number, from 1 (target "page" only).
    pub spread: Option<usize>,
    /// "left", "right" or "both" (target "page" only).
    pub side: Option<String>,
    /// Colour, #rrggbb or rrggbb, or "none" for paper white.
    pub color: String,
}

/// Add or remove the half-title page that opens the book.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetHalfTitle {
    /// true adds it, false removes it.
    pub enabled: bool,
    /// Language of its words: fr or en. Default: the album's.
    pub language: Option<String>,
}

/// Add or remove the colophon page that closes the book.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetColophon {
    /// true adds it, false removes it.
    pub enabled: bool,
    /// Language of its words: fr or en. Default: the album's.
    pub language: Option<String>,
}

/// Rename the album; an untitled cover and the half-title follow.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RenameAlbum {
    /// The new title.
    pub title: String,
}

/// Fill empty slots and empty spreads with reserve photos that print well there.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FillEmptySlots {}

/// Add a free text block. Without x and y it is born centred on the page, away
/// from the photos; with them it is put exactly there. The other fields shape it.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AddTextBlock {
    /// Spread number, from 1.
    pub spread: usize,
    /// "left" or "right" page. Default: where x falls, else the left page (the
    /// right one when the left is glued inside the cover).
    pub page: Option<String>,
    /// The text; lines print as typed and wrap at the box.
    pub text: Option<String>,
    /// Font size in points (default 26).
    pub size_pt: Option<f64>,
    /// "left", "center" or "right".
    pub align: Option<String>,
    /// True: this block is the spread's chapter title, printed large instead of
    /// the small caption; its text and set_chapter_title stay the same words.
    pub chapter_title: Option<bool>,
    /// Ink colour, #rrggbb or rrggbb.
    pub color: Option<String>,
    /// Left edge of the box, mm.
    pub x: Option<f64>,
    /// Top edge of the box, mm.
    pub y: Option<f64>,
    /// Box width, mm.
    pub w: Option<f64>,
    /// Box height, mm.
    pub h: Option<f64>,
    /// Rotation in degrees, counter-clockwise.
    pub angle: Option<f64>,
    /// Printer profile that says whether the left page of spread 1 is glued
    /// (default peecho, as the preflight).
    pub printer: Option<String>,
}

/// Add a typographic ornament (list_decor gives the ids) on a spread, born at
/// a third of the page's width, away from the photos.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AddOrnament {
    /// Spread number, from 1.
    pub spread: usize,
    /// Ornament id from list_decor.
    pub ornament: String,
    /// "left" or "right" page (see add_text_block).
    pub page: Option<String>,
    /// Left edge, mm (exact placement).
    pub x: Option<f64>,
    /// Top edge, mm (exact placement).
    pub y: Option<f64>,
    /// Width in mm; the height follows the drawing's shape.
    pub width: Option<f64>,
    /// Rotation in degrees, counter-clockwise.
    pub angle: Option<f64>,
    /// Ink colour, #rrggbb or rrggbb.
    pub color: Option<String>,
    /// Printer profile (see add_text_block).
    pub printer: Option<String>,
}

/// Add a sticker (list_decor gives the ids) on a spread, born at a third of
/// the page's width, away from the photos.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AddSticker {
    /// Spread number, from 1.
    pub spread: usize,
    /// Sticker id from list_decor.
    pub sticker: String,
    /// Sticker pack, default "booklibre".
    pub pack: Option<String>,
    /// "left" or "right" page (see add_text_block).
    pub page: Option<String>,
    /// Left edge, mm (exact placement).
    pub x: Option<f64>,
    /// Top edge, mm (exact placement).
    pub y: Option<f64>,
    /// Width in mm; the height follows the drawing's shape.
    pub width: Option<f64>,
    /// Rotation in degrees, counter-clockwise.
    pub angle: Option<f64>,
    /// Printer profile (see add_text_block).
    pub printer: Option<String>,
}

/// Change a free object (read_spread numbers them). Absent fields keep their
/// value. Never refuses a position: crossing the fold or the margin comes back
/// as warnings. Size must be positive.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateObject {
    /// Spread number, from 1.
    pub spread: usize,
    /// Object number, from 1.
    pub object: usize,
    /// Left edge, mm.
    pub x: Option<f64>,
    /// Top edge, mm.
    pub y: Option<f64>,
    /// Width, mm.
    pub w: Option<f64>,
    /// Height, mm.
    pub h: Option<f64>,
    /// Rotation in degrees, counter-clockwise.
    pub angle: Option<f64>,
    /// The text (text blocks only).
    pub text: Option<String>,
    /// Font size in points (text blocks only).
    pub size_pt: Option<f64>,
    /// "left", "center" or "right" (text blocks only).
    pub align: Option<String>,
    /// True: this block is the spread's chapter title, printed large instead of
    /// the small caption; its text and set_chapter_title stay the same words.
    pub chapter_title: Option<bool>,
    /// Ink colour, #rrggbb or rrggbb, or "none" for the default ink.
    pub color: Option<String>,
}

/// Push a free object by (dx, dy) millimetres: dx to the right, dy downwards.
/// The fold stops it, the margin only warns.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NudgeObject {
    /// Spread number, from 1.
    pub spread: usize,
    /// Object number, from 1.
    pub object: usize,
    /// Millimetres to the right (negative: left).
    pub dx: f64,
    /// Millimetres downwards (negative: up).
    pub dy: f64,
}

/// Copy a free object on its spread, 4 mm down and right, on top.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DuplicateObject {
    /// Spread number, from 1.
    pub spread: usize,
    /// Object number, from 1.
    pub object: usize,
}

/// Copy a free object to another spread, keeping its place unless it lands on
/// a photo or the fold.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CopyObjectToSpread {
    /// Spread the object is on, from 1.
    pub from_spread: usize,
    /// Object number, from 1.
    pub object: usize,
    /// Spread to copy it to, from 1.
    pub to_spread: usize,
    /// Printer profile (see add_text_block).
    pub printer: Option<String>,
}

/// Remove a free object; those above it move down one rank.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RemoveObject {
    /// Spread number, from 1.
    pub spread: usize,
    /// Object number, from 1.
    pub object: usize,
}

/// Add the map of the album's photos on one page of a spread, filling the
/// page's content box (a map never crosses the fold). Refused when the photos
/// give fewer than two places.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AddMap {
    /// Spread number, from 1.
    pub spread: usize,
    /// "left" or "right" page (see add_text_block).
    pub page: Option<String>,
    /// Printer profile (see add_text_block).
    pub printer: Option<String>,
    /// Places of your own (see set_map): they make a map even when the photos
    /// give fewer than two places.
    pub add_places: Option<Vec<NewMapPlace>>,
}

/// A place the photos do not give.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NewMapPlace {
    /// The name printed for it. Without `lat` and `lon`, the town looked up in
    /// the embedded GeoNames list: exact name first, then near the places already
    /// on the map, then the most populated.
    pub name: String,
    pub lat: Option<f64>,
    pub lon: Option<f64>,
}

/// A position in degrees.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MapPosition {
    pub lat: f64,
    pub lon: f64,
}

/// The line that links the places. Absent fields keep their value.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MapRoute {
    /// Arcs (true) or straight lines (false) between places.
    pub curved: Option<bool>,
    /// "yes", "no" or "auto" (solid on the ground, dashed in flight).
    pub dashed: Option<String>,
    /// #rrggbb, or "pins" for the pins' colour.
    pub color: Option<String>,
    /// Width in mm, 0.1 to 3; 0 gives back the drawing's own.
    pub width_mm: Option<f64>,
}

/// One place of a map, by its stable id (read_map lists them).
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MapPlace {
    /// The place's stable id from read_map.
    pub id: String,
    /// Hide the place (true) or show it again (false).
    pub hidden: Option<bool>,
    /// The name printed for it; "" gives back the GeoNames name.
    pub name: Option<String>,
    /// Move the place (a map of photos only).
    pub position: Option<MapPosition>,
    /// true gives back the position of its photos.
    pub reset_position: Option<bool>,
    /// Its own pin shape (see pin_shape), or "map" for the map's.
    pub shape: Option<String>,
    /// Its own colour, #rrggbb, or "map".
    pub color: Option<String>,
    /// Its own size in mm, 2 to 20; 0 gives back the map's.
    pub size_mm: Option<f64>,
    /// A note printed under the name; "" removes it.
    pub note: Option<String>,
    /// Side of the label: right, left, above, below or auto.
    pub label_side: Option<String>,
}

/// The framing of a map: its centre and half its larger side, in km.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MapFraming {
    pub lat: f64,
    pub lon: f64,
    /// Half the larger side of the map, km at the centre.
    pub half_km: f64,
}

/// Change a map's settings. Absent fields keep their value.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetMap {
    /// Spread number, from 1.
    pub spread: usize,
    /// Object number, from 1 (read_spread; the object must be a map).
    pub object: usize,
    /// papier, atlas, encre_noire, sepia, nuit or theme.
    pub palette: Option<String>,
    /// Pin shape: goutte, goutte_numerotee, disque or disque_numerote.
    pub pin_shape: Option<String>,
    /// Pin size in mm, 2 to 20.
    pub pin_size_mm: Option<f64>,
    /// Colour of the pins and of the lines between places, #rrggbb, or
    /// "palette" for the palette's own.
    pub pin_color: Option<String>,
    /// Print the place names.
    pub names: Option<bool>,
    /// Link the places in order: "yes", "no" or "auto" (the itinerary decides).
    pub link: Option<String>,
    /// A framing by hand, or absent to keep it.
    pub framing: Option<MapFraming>,
    /// true goes back to the automatic framing.
    pub auto_framing: Option<bool>,
    /// Places to hide, show, rename, move or style.
    pub places: Option<Vec<MapPlace>>,
    /// Places the photos do not give (a map of photos only).
    pub add_places: Option<Vec<NewMapPlace>>,
    /// Ids of added places to remove; a place of the photos is hidden instead.
    pub remove_places: Option<Vec<String>>,
    /// The ids in the order that numbers and links the places (a map of photos
    /// only); a place left out follows the one before it. [] gives back the
    /// order of the photos.
    pub order: Option<Vec<String>>,
    /// A title in a corner of the map; "" removes it.
    pub title: Option<String>,
    /// A line under the title; "" removes it.
    pub subtitle: Option<String>,
    /// A frame of two rules.
    pub frame: Option<bool>,
    /// A graphic scale (never drawn on a world map).
    pub scale: Option<bool>,
    /// The line that links the places.
    pub route: Option<MapRoute>,
    /// "simple", or "detailed": relief, roads and names. The detailed one is
    /// downloaded by the person, from the map panel of the app; until then the
    /// map draws the simple one, and read_map says why.
    pub background: Option<String>,
    /// Relief of the detailed background.
    pub relief: Option<bool>,
    /// Roads, streets and railways of the detailed background.
    pub roads: Option<bool>,
    /// Names of towns and seas on the detailed background.
    pub towns: Option<bool>,
    /// Peaks, with their height, on the detailed background.
    pub peaks: Option<bool>,
    /// Language of the names on the detailed background: "fr" or "en".
    pub names_language: Option<String>,
}

/// What a map shows: its places with their stable ids, its framing, its
/// settings, or why it draws nothing. Reads only.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReadMap {
    /// Spread number, from 1.
    pub spread: usize,
    /// Object number, from 1.
    pub object: usize,
}

/// One edit, named like its tool, with the same arguments minus `album`.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Op {
    RemovePhoto(RemovePhoto),
    AddPhoto(AddPhoto),
    MovePhoto(MovePhoto),
    SwapPhotos(SwapPhotos),
    PlacePhoto(PlacePhoto),
    RescuePhoto(RescuePhoto),
    ChangeLayout(ChangeLayout),
    SetCrop(SetCrop),
    SetPhotoLook(SetPhotoLook),
    SetAdjustments(SetAdjustments),
    SetPhotoCaption(SetPhotoCaption),
    SetChapterTitle(SetChapterTitle),
    SetPageText(SetPageText),
    DateCaptions(DateCaptions),
    MoveSpread(MoveSpread),
    DuplicateSpread(DuplicateSpread),
    InsertSpread(InsertSpread),
    RemoveSpread(RemoveSpread),
    LockSpread(LockSpread),
    RestoreSpread(RestoreSpread),
    SetCover(SetCover),
    SetBackground(SetBackground),
    SetHalfTitle(SetHalfTitle),
    SetColophon(SetColophon),
    RenameAlbum(RenameAlbum),
    FillEmptySlots(FillEmptySlots),
    AddTextBlock(AddTextBlock),
    AddOrnament(AddOrnament),
    AddSticker(AddSticker),
    AddMap(AddMap),
    SetMap(SetMap),
    UpdateObject(UpdateObject),
    NudgeObject(NudgeObject),
    DuplicateObject(DuplicateObject),
    CopyObjectToSpread(CopyObjectToSpread),
    RemoveObject(RemoveObject),
}

impl Op {
    /// Le nom de l'outil, celui du champ `op`.
    pub fn nom(&self) -> String {
        serde_json::to_value(self)
            .ok()
            .and_then(|v| v.get("op").and_then(Value::as_str).map(str::to_string))
            .unwrap_or_default()
    }

    /// Une ligne pour l'historique : l'outil et ses arguments.
    pub fn resume(&self) -> String {
        let mut v = serde_json::to_value(self).unwrap_or(Value::Null);
        if let Some(o) = v.as_object_mut() {
            o.remove("op");
        }
        format!("{} {}", self.nom(), v)
    }

    /// Cette opération change-t-elle les photos de l'album ? Les mentions sous
    /// les photos (date, lieu) se recalculent alors, comme l'app le fait.
    fn change_les_photos(&self) -> bool {
        matches!(
            self,
            Op::AddPhoto(_)
                | Op::MovePhoto(_)
                | Op::PlacePhoto(_)
                | Op::RescuePhoto(_)
                | Op::FillEmptySlots(_)
        )
    }
}

// ---------------------------------------------------------------------------
// Les aides
// ---------------------------------------------------------------------------

fn langue_de(album: &Album, code: Option<&str>) -> Result<booklibre_core::langue::Langue, Erreur> {
    match code {
        None => Ok(album.legendes.map(|l| l.langue).unwrap_or_default()),
        Some(c) => booklibre_core::langue::Langue::par_code(c)
            .ok_or_else(|| Erreur::argument("language", format!("{c:?} is not known: fr or en"))),
    }
}

/// `pages_simples` du profil d'imprimeur (Peecho par défaut, celui du
/// prévol) : la page de gauche de la planche 1 y est collée dans la couverture.
fn pages_simples(printer: Option<&str>) -> Result<bool, Erreur> {
    let id = printer.unwrap_or(booklibre_core::printer::PROFIL_DEFAUT);
    booklibre_core::printer::PrinterProfile::par_id(id)
        .map(|p| p.pages_simples)
        .ok_or_else(|| {
            Erreur::new(
                "unknown_printer_profile",
                format!(
                    "unknown printer profile {id:?} (known: {})",
                    booklibre_core::printer::PrinterProfile::tous()
                        .iter()
                        .map(|p| p.id)
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
            )
        })
}

/// Les photos que le livre a montrées à sa composition : celles de
/// `album.origin.json`, la référence qui ne se réécrit jamais. Une photo d'ici
/// que le livre ne montre plus et que la curation ne nomme pas a été retirée à
/// la main : c'est de quoi voir ce que la main a retiré sans `thumbs.json`
/// (un album composé depuis des fiches, des vignettes perdues).
fn photos_d_origine(dir: &Path) -> Vec<String> {
    let Some(v) = std::fs::read_to_string(dir.join("album.origin.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
    else {
        return Vec::new();
    };
    v["spreads"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|s| s["slots"].as_array().into_iter().flatten())
        .filter_map(|sl| sl["src"].as_str().map(str::to_string))
        .collect()
}

/// Ce que la vue de tri liste : la curation, plus ce que la main a retiré. Le
/// « retiré à la main » se lit des vignettes (comme l'app) **et** de la
/// composition d'origine, pour qu'un album sans `thumbs.json` le dise aussi.
pub fn reserve(dir: &Path, album: &Album) -> Vec<edition::TriEntree> {
    let curation: Vec<Discard> = std::fs::read_to_string(dir.join("curation.json"))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    let mut connues: Vec<String> = std::fs::read_to_string(dir.join("thumbs.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<std::collections::BTreeMap<String, String>>(&t).ok())
        .map(|m| m.into_keys().collect())
        .unwrap_or_default();
    for src in photos_d_origine(dir) {
        if !connues.contains(&src) {
            connues.push(src);
        }
    }
    edition::tri_entries(album, &curation, &connues)
}

fn est_montree(album: &Album, src: &str) -> bool {
    album
        .spreads
        .iter()
        .any(|s| s.slots.iter().any(|sl| sl.src == src))
}

/// Une photo de la réserve, prête à être posée : son point focal est celui que
/// le moteur lui a trouvé.
fn photo_de_reserve(ctx: &Ctx, album: &Album, src: &str) -> Result<Slot, Erreur> {
    if let Some(e) = reserve(ctx.dir, album).iter().find(|e| e.src == src) {
        return Ok(Slot::new(src.to_string(), e.focal));
    }
    if est_montree(album, src) {
        return Err(Erreur::new(
            "photo_already_in_album",
            format!(
                "{src} is already in the album: use move_photo to change its spread, or \
                 remove_photo first."
            ),
        ));
    }
    Err(Erreur::new(
        "unknown_photo",
        format!("{src:?} is not in the reserve: list_reserve gives the photos that can be added."),
    ))
}

/// Une photo ne se pose pas sur une page de texte, même vide : la page
/// deviendrait une planche de photos et perdrait son statut. La règle est celle
/// du noyau et de l'app (`edition::est_page_de_texte`, `estPageDeTexte`) ; le
/// serveur la dit avec son propre code, `text_page`, avant le `target_text` du
/// noyau.
fn refuser_page_de_texte(album: &Album, i: usize, nom: &str) -> Result<(), Erreur> {
    if edition::est_page_de_texte(&album.spreads[i]) {
        return Err(Erreur::new(
            "text_page",
            format!(
                "{nom} {} is a text page: a photo there would swallow it. Choose a photo \
                 spread, or insert_spread a blank one first.",
                i + 1
            ),
        ));
    }
    Ok(())
}

/// Une couleur d'encre : `#rrggbb` ou `rrggbb`, ou `none`. Rend `#rrggbb`.
fn couleur(c: &str) -> Result<Option<String>, Erreur> {
    if c.eq_ignore_ascii_case("none") || c.is_empty() {
        return Ok(None);
    }
    let hex = c.strip_prefix('#').unwrap_or(c);
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(Erreur::new(
            "invalid_color",
            format!(
                "colour {c:?} is not a colour: write six hex digits, #rrggbb or rrggbb \
                 (for example #1a2b3c), or \"none\"."
            ),
        ));
    }
    Ok(Some(format!("#{}", hex.to_ascii_lowercase())))
}

/// Le refus d'une valeur hors de ses bornes, bornes dites.
fn hors_bornes(nom: &str, v: f64, min: f64, max: f64, unite: &str, pourquoi: &str) -> Erreur {
    Erreur::new(
        "invalid_value",
        format!(
            "{nom} = {} {unite} is out of range: it must be between {} and {} {unite} ({pourquoi}).",
            arrondi(v),
            arrondi(min),
            arrondi(max)
        ),
    )
}

fn borne(
    nom: &str,
    v: f64,
    min: f64,
    max: f64,
    unite: &str,
    pourquoi: &str,
) -> Result<f64, Erreur> {
    if !v.is_finite() {
        return Err(Erreur::new(
            "invalid_value",
            format!("{nom} must be a finite number."),
        ));
    }
    if v < min || v > max {
        return Err(hors_bornes(nom, v, min, max, unite, pourquoi));
    }
    Ok(v)
}

/// Un angle fini, ramené dans [-180, 180].
fn angle_normalise(a: f64) -> Result<f64, Erreur> {
    if !a.is_finite() {
        return Err(Erreur::new(
            "invalid_value",
            "angle must be a finite number of degrees.",
        ));
    }
    let r = (a + 180.0).rem_euclid(360.0) - 180.0;
    // 180 et -180 sont la même rotation : on garde 180 tel qu'il a été écrit.
    Ok(if r == -180.0 && a > 0.0 { 180.0 } else { r })
}

/// La boîte d'un objet libre, dans le repère des outils : sa taille de 1 mm à
/// deux fois la feuille, son coin à au plus une feuille hors de la planche.
fn boite_bornee(b: &Rect, rep: &Repere) -> Result<(), Erreur> {
    let (l, h) = (rep.largeur, rep.hauteur);
    if l <= 0.0 {
        return Ok(());
    }
    borne(
        "w",
        b.w,
        1.0,
        2.0 * l,
        "mm",
        "from 1 mm to twice the sheet's width",
    )?;
    borne(
        "h",
        b.h,
        1.0,
        2.0 * h,
        "mm",
        "from 1 mm to twice the sheet's height",
    )?;
    borne(
        "x",
        b.x,
        -l,
        2.0 * l,
        "mm",
        "at most one sheet's width outside the spread",
    )?;
    borne(
        "y",
        b.y,
        -h,
        2.0 * h,
        "mm",
        "at most one sheet's height outside the spread",
    )?;
    Ok(())
}

fn dans_intervalle(nom: &str, v: f64, min: f64, max: f64) -> Result<f64, Erreur> {
    if !v.is_finite() || v < min || v > max {
        return Err(Erreur::argument(
            nom,
            format!("{v} is out of range: allowed values are {min} to {max}."),
        ));
    }
    Ok(v)
}

fn alignement(a: &str) -> Result<Alignement, Erreur> {
    match a {
        "left" => Ok(Alignement::Gauche),
        "center" => Ok(Alignement::Centre),
        "right" => Ok(Alignement::Droite),
        _ => Err(Erreur::argument(
            "align",
            format!("{a:?} is not known: left, center or right."),
        )),
    }
}

fn page_visee(page: Option<&str>) -> Result<Option<bool>, Erreur> {
    match page {
        None => Ok(None),
        Some("left") => Ok(Some(false)),
        Some("right") => Ok(Some(true)),
        Some(p) => Err(Erreur::argument(
            "page",
            format!("{p:?} is not known: left or right."),
        )),
    }
}

fn rect_de(o: &Objet) -> Rect {
    Rect {
        x: o.x,
        y: o.y,
        w: o.w,
        h: o.h,
    }
}

fn chaque_nombre(nom: &str, v: Option<f64>) -> Result<(), Erreur> {
    if let Some(v) = v {
        if !v.is_finite() {
            return Err(Erreur::argument(nom, "must be a finite number."));
        }
    }
    Ok(())
}

/// Le bloc, l'ornement ou le sticker dont les champs donnés remplacent ceux de
/// `objet`, la boîte lue et écrite dans le repère des outils.
#[allow(clippy::too_many_arguments)]
fn modifie(
    objet: &Objet,
    rep: &Repere,
    x: Option<f64>,
    y: Option<f64>,
    w: Option<f64>,
    h: Option<f64>,
    angle: Option<f64>,
    couleur_arg: Option<&str>,
) -> Result<Objet, Erreur> {
    for (n, v) in [("x", x), ("y", y), ("w", w), ("h", h), ("angle", angle)] {
        chaque_nombre(n, v)?;
    }
    let ici = rep.boite(&rect_de(objet));
    let mut b = Rect {
        x: x.unwrap_or(ici.x),
        y: y.unwrap_or(ici.y),
        w: w.unwrap_or(ici.w),
        h: h.unwrap_or(ici.h),
    };
    if !(b.w > 0.0 && b.h > 0.0) {
        return Err(Erreur::new(
            "invalid_size",
            format!(
                "w and h must be positive millimetres (asked {} x {}).",
                arrondi(b.w),
                arrondi(b.h)
            ),
        ));
    }
    boite_bornee(&b, rep)?;
    b = rep.boite(&b);
    let mut o = objet.clone();
    o.x = b.x;
    o.y = b.y;
    o.w = b.w;
    o.h = b.h;
    if let Some(a) = angle {
        o.angle = angle_normalise(a)?;
    }
    if let Some(c) = couleur_arg {
        o.couleur = couleur(c)?;
    }
    Ok(o)
}

/// Le fournisseur dont le plancher de ppi sert aux avertissements d'écriture
/// (celui du prévol par défaut).
fn fournisseur() -> &'static booklibre_core::printer::PrinterProfile {
    booklibre_core::printer::PrinterProfile::par_id(booklibre_core::printer::PROFIL_DEFAUT)
        .expect("le profil par défaut existe")
}

/// Le ppi effectif de chaque case de la planche `i` (de 0), arrondi vers le bas.
pub fn ppi_des_cases(album: &Album, i: usize) -> Vec<Option<u32>> {
    booklibre_core::prevol::ppi_des_cases(album, i)
        .into_iter()
        .map(|p| p.map(|v| v.floor().max(0.0) as u32))
        .collect()
}

/// Le plancher de ppi du fournisseur par défaut.
pub fn seuil_ppi() -> f64 {
    fournisseur().min_ppi
}

/// Le ppi qu'imprimerait ce candidat de la réserve dans la case `c` de la
/// planche `i`, posé au cadrage par défaut : ce que `place_photo` dira ensuite.
pub fn ppi_si_posee(
    album: &Album,
    i: usize,
    c: usize,
    cand: &booklibre_core::reserve::Candidate,
) -> Option<u32> {
    let slot = Slot::new(cand.src.clone(), cand.focal);
    let posee = edition::place_photo(album, i, c, &slot).ok()?;
    ppi_des_cases(&posee, i).get(c).copied().flatten()
}

fn resolution_basse(slot: Option<usize>, src: &str, ppi: f64) -> Option<Value> {
    let min = fournisseur().min_ppi;
    (ppi < min).then(|| {
        let ou = match slot {
            Some(k) => format!("slot {}", k + 1),
            None => "the cover".to_string(),
        };
        let mut v = json!({
            "code": "low_resolution",
            "src": src,
            "effective_ppi": ppi.floor().max(0.0) as u32,
            "min_ppi": min,
            "message": format!(
                "{src} would print at {} ppi in {ou}, under the {min:.0} ppi the printer asks: \
                 it prints, less sharp. Put it in a smaller cell, reduce the zoom, or pick a \
                 sharper photo.",
                ppi.floor().max(0.0) as u32
            ),
        });
        if let Some(k) = slot {
            v["slot"] = json!(k + 1);
        }
        v
    })
}

/// Le ppi (arrondi bas) de chaque case de la planche `i`, par photo.
fn ppi_par_photo(album: &Album, i: usize) -> std::collections::HashMap<String, u32> {
    let slots = &album.spreads[i].slots;
    ppi_des_cases(album, i)
        .into_iter()
        .enumerate()
        .filter_map(|(k, p)| Some((slots.get(k)?.src.clone(), p?)))
        .collect()
}

/// `low_resolution` pour les cases de la planche `i` (de 0), ou pour la seule
/// case `seule`, **quand le geste a changé ce ppi** : une photo qui était déjà
/// sous le seuil au même ppi ne se redit pas (`effective_ppi` le rappelle, en
/// discret). Rien quand l'original n'est pas sur le disque.
fn avertir_resolution(avant: &Album, album: &Album, i: usize, seule: Option<usize>) -> Vec<Value> {
    let ppis = booklibre_core::prevol::ppi_des_cases(album, i);
    let slots = &album.spreads[i].slots;
    let d_avant = if i < avant.spreads.len() {
        ppi_par_photo(avant, i)
    } else {
        Default::default()
    };
    ppis.iter()
        .enumerate()
        .filter(|(k, _)| seule.is_none_or(|s| s == *k))
        .filter_map(|(k, p)| {
            let src = &slots.get(k)?.src;
            let p = (*p)?;
            let maintenant = p.floor().max(0.0) as u32;
            if d_avant.get(src) == Some(&maintenant) {
                return None;
            }
            resolution_basse(Some(k), src, p)
        })
        .collect()
}

/// Le ppi effectif (arrondi bas) de la case visée par un geste, quand on le sait.
fn ppi_vise(album: &Album, op: &Op) -> Option<u32> {
    let (n, k) = match op {
        Op::PlacePhoto(a) => (a.spread, a.slot),
        Op::SetCrop(a) => (a.spread, a.slot),
        Op::SetPhotoLook(a) => (a.spread, a.slot),
        Op::AddPhoto(a) => (
            a.spread,
            album.spreads.get(a.spread.checked_sub(1)?)?.slots.len(),
        ),
        _ => return None,
    };
    let i = n.checked_sub(1).filter(|i| *i < album.spreads.len())?;
    ppi_des_cases(album, i).get(k.checked_sub(1)?)?.to_owned()
}

fn avertir_resolution_couverture(avant: &Album, album: &Album) -> Vec<Value> {
    let Some(src) = album
        .cover
        .as_ref()
        .and_then(|c| c.photo.as_ref())
        .map(|p| p.src.as_str())
    else {
        return Vec::new();
    };
    let plancher = |p: f64| p.floor().max(0.0) as u32;
    let d_avant = booklibre_core::prevol::ppi_de_la_couverture(avant, fournisseur())
        .filter(|_| {
            avant
                .cover
                .as_ref()
                .and_then(|c| c.photo.as_ref())
                .map(|p| p.src.as_str())
                == Some(src)
        })
        .map(plancher);
    booklibre_core::prevol::ppi_de_la_couverture(album, fournisseur())
        .filter(|p| d_avant != Some(plancher(*p)))
        .and_then(|p| resolution_basse(None, src, p))
        .into_iter()
        .collect()
}

/// Les pages (« left », « right ») de la planche `i` où rien ne s'imprime : ni
/// photo, ni légende, ni texte, ni objet libre.
fn pages_vides(album: &Album, i: usize) -> Vec<&'static str> {
    let g = pdf::geometry(album);
    let sc = scene::Scene::of(&album.spreads[i], &g);
    let (mut gauche, mut droite) = (false, false);
    for o in &sc.objects {
        match scene::cote_de(&o.rect, &g) {
            scene::Cote::Gauche => gauche = true,
            scene::Cote::Droite => droite = true,
        }
    }
    let mut v = Vec::new();
    if !gauche {
        v.push("left");
    }
    if !droite {
        v.push("right");
    }
    v
}

/// Ce qu'une écriture réussie dit d'elle-même, en plus de son rapport : une
/// photo trop peu définie pour sa case, une planche qui reste sans rien.
fn avertissements_d_ecriture(avant: &Album, album: &Album, op: &Op) -> Vec<Value> {
    let planche = |n: usize| (n >= 1 && n <= album.spreads.len()).then(|| n - 1);
    match op {
        Op::PlacePhoto(a) => planche(a.spread)
            .map(|i| avertir_resolution(avant, album, i, Some(a.slot.wrapping_sub(1))))
            .unwrap_or_default(),
        Op::SetPhotoLook(a) => planche(a.spread)
            .map(|i| avertir_resolution(avant, album, i, Some(a.slot.wrapping_sub(1))))
            .unwrap_or_default(),
        Op::SetCrop(a) => planche(a.spread)
            .map(|i| avertir_resolution(avant, album, i, Some(a.slot.wrapping_sub(1))))
            .unwrap_or_default(),
        Op::AddPhoto(a) => planche(a.spread)
            .map(|i| avertir_resolution(avant, album, i, None))
            .unwrap_or_default(),
        Op::ChangeLayout(a) => planche(a.spread)
            .map(|i| {
                let mut v = avertir_resolution(avant, album, i, None);
                for page in pages_vides(album, i) {
                    v.push(json!({
                        "code": "empty_page",
                        "page": page,
                        "message": format!(
                            "the {page} page of spread {} has no photo and no text with this \
                             layout: it prints blank. Pick another layout (list_layouts says \
                             which pages each carries), or add text or a photo.",
                            a.spread
                        ),
                    }));
                }
                v
            })
            .unwrap_or_default(),
        Op::SetCover(_) => avertir_resolution_couverture(avant, album),
        _ => Vec::new(),
    }
}

/// Ajoute `extra` aux `warnings` du rapport `r`.
fn ajouter_avertissements(r: &mut Value, extra: Vec<Value>) {
    if extra.is_empty() {
        return;
    }
    match r.get_mut("warnings").and_then(Value::as_array_mut) {
        Some(w) => w.extend(extra),
        None => r["warnings"] = Value::Array(extra),
    }
}

/// Une planche qui bouge de place : ce qui change de numéro, `to` nul pour une
/// planche qui part.
fn renumerotees(avant: usize, vers: impl Fn(usize) -> Option<usize>) -> Value {
    Value::Array(
        (0..avant)
            .filter_map(|k| {
                let a = vers(k);
                (a != Some(k)).then(|| json!({"from": k + 1, "to": a.map(|x| x + 1)}))
            })
            .collect(),
    )
}

fn avertir(code: &str, message: &str) -> Value {
    json!({"code": code, "message": message})
}

/// Ce qu'un objet pose comme question : le pli, la marge, une photo dessous, un
/// texte qui ne tient pas. Jamais un refus.
fn avertissements(album: &Album, i: usize, k: usize) -> Vec<Value> {
    let Some(o) = album.spreads[i].objets.get(k) else {
        return Vec::new();
    };
    let g = pdf::geometry(album);
    let r = rect_de(o);
    let mut v = Vec::new();
    if scene::traverse_le_pli(&r, o.angle, &g) {
        v.push(avertir(
            "crosses_fold",
            "the object straddles the fold: it prints split across two pages. Move it to one \
             side (update_object or nudge_object).",
        ));
    }
    if scene::hors_marge(&r, o.angle, &g) {
        v.push(avertir(
            "outside_margin",
            "the object reaches into the margin or the bleed: it may be trimmed or look cramped.",
        ));
    }
    if let Ok(gardes) = edition::gardes_de_pose(album, i, false) {
        if gardes
            .photos
            .iter()
            .enumerate()
            // Une photo voilée attend un texte : c'est fait exprès.
            // Un aplat est dessous, il ne cache rien.
            .any(|(k, p)| {
                let attendu = matches!(o.contenu, Contenu::Forme { .. })
                    || matches!(o.contenu, Contenu::Texte { .. })
                        && album.spreads[i].slots.get(k).is_some_and(|s| s.voile);
                !attendu && scene::recouvre(&r, o.angle, p, 0.0)
            })
        {
            v.push(avertir("overlaps_photo", "the object lies over a photo."));
        }
    }
    if matches!(o.contenu, Contenu::Texte { .. }) {
        let sc = scene::Scene::of(&album.spreads[i], &g);
        for ob in &sc.objects {
            if let scene::Role::FreeText {
                index,
                overflow,
                trop_large,
                ..
            } = &ob.role
            {
                if *index == k {
                    if *overflow {
                        v.push(avertir(
                            "text_overflow",
                            "the text does not fit the box's height: enlarge h or shrink size_pt.",
                        ));
                    }
                    if *trop_large {
                        v.push(avertir(
                            "word_too_wide",
                            "a word is wider than the box: enlarge w or shrink size_pt.",
                        ));
                    }
                }
            }
        }
    }
    v
}

/// Le rapport d'un objet : son numéro, sa boîte, ses avertissements.
fn rapport_objet(album: &Album, i: usize, k: usize) -> Value {
    let g = pdf::geometry(album);
    let rep = Repere::de(&g);
    let o = &album.spreads[i].objets[k];
    json!({
        "spread": i + 1,
        "object": k + 1,
        "box": rep.boite_json(&rect_de(o)),
        "angle": o.angle,
        "warnings": avertissements(album, i, k),
    })
}

/// Écrit sur l'objet `k` de la planche `i` ce que `modifie` a calculé.
fn poser_objet(album: &mut Album, i: usize, k: usize, o: Objet) -> Result<(), Erreur> {
    *album = edition::set_objet(album, i, k, o)?;
    Ok(())
}

fn planche_d(album: &Album, nom: &str, n: usize) -> Result<usize, Erreur> {
    indice(nom, n, album.spreads.len())
}

fn case_d(album: &Album, i: usize, n: usize) -> Result<usize, Erreur> {
    rang(
        "slot",
        n,
        album.spreads[i].slots.len(),
        &format!("spread {}", i + 1),
    )
}

fn objet_d(album: &Album, i: usize, n: usize) -> Result<usize, Erreur> {
    rang(
        "object",
        n,
        album.spreads[i].objets.len(),
        &format!("spread {}", i + 1),
    )
}

fn texte_ou_refus(o: &Objet, i: usize, k: usize) -> Result<(), Erreur> {
    if matches!(o.contenu, Contenu::Texte { .. }) {
        Ok(())
    } else {
        Err(Erreur::new(
            "not_a_text_block",
            format!(
                "object {} of spread {} is not a text block: text, size_pt, align and chapter_title only \
                 apply to text blocks.",
                k + 1,
                i + 1
            ),
        ))
    }
}

/// Les champs de texte d'un bloc (texte, corps, alignement) posés sur `o`.
fn texte_du_bloc(
    o: &mut Objet,
    texte: Option<&str>,
    taille: Option<f64>,
    align: Option<&str>,
    titre: Option<bool>,
) -> Result<(), Erreur> {
    if let Contenu::Texte {
        texte: t,
        taille_pt,
        alignement: a,
        chapitre,
        ..
    } = &mut o.contenu
    {
        if let Some(x) = texte {
            *t = x.to_string();
        }
        if let Some(s) = taille {
            borne("size_pt", s, 1.0, 500.0, "pt", "text size in points")?;
            *taille_pt = s;
        }
        if let Some(x) = align {
            *a = alignement(x)?;
        }
        if let Some(x) = titre {
            *chapitre = x;
        }
    }
    Ok(())
}

fn geometrie(album: &Album) -> (SpreadGeometry, Repere) {
    let g = pdf::geometry(album);
    let rep = Repere::de(&g);
    (g, rep)
}

fn nb(album: &Album) -> usize {
    album.spreads.len()
}

// ---------------------------------------------------------------------------
// Le lot
// ---------------------------------------------------------------------------

/// Applique les opérations en mémoire, dans l'ordre, et rend un rapport par
/// opération. **La première qui échoue arrête tout** : l'appelant n'écrit rien.
pub fn lot(ctx: &Ctx, album: &mut Album, ops: &[Op]) -> Result<Vec<Value>, Erreur> {
    let mut rapports = Vec::with_capacity(ops.len());
    for (n, op) in ops.iter().enumerate() {
        let avant_album = album.clone();
        let avant = serde_json::to_value(&*album).ok();
        let gabarit = gabarit_vise(album, op);
        let mut r = appliquer(ctx, album, op).map_err(|mut e| {
            let mut c = e.contexte.take().unwrap_or_else(|| json!({}));
            c["operation"] = json!(n + 1);
            c["op"] = json!(op.nom());
            e.message = format!("operation {} ({}): {}", n + 1, op.nom(), e.message);
            e.avec(c)
        })?;
        let change = serde_json::to_value(&*album).ok() != avant;
        ajouter_avertissements(&mut r, avertissements_d_ecriture(&avant_album, album, op));
        if let Some(ppi) = ppi_vise(album, op) {
            r["effective_ppi"] = json!(ppi);
        }
        // Une photo qui entre ou sort peut changer la disposition de sa planche.
        if let Some((i, de)) = gabarit {
            if nb(album) == nb(&avant_album) && album.spreads[i].template != de {
                r["layout_changed"] = json!({"from": de, "to": album.spreads[i].template});
            }
        }
        r["operation"] = json!(n + 1);
        r["op"] = json!(op.nom());
        r["changed"] = json!(change);
        r["spreads_total"] = json!(nb(album));
        rapports.push(r);
    }
    if ops.iter().any(Op::change_les_photos)
        && album.legendes.is_some()
        && Path::new(&album.root).is_dir()
    {
        booklibre_core::legende::poser_mentions(album);
    }
    Ok(rapports)
}

/// La planche et la disposition qu'un geste de photo (ajout, retrait, pose)
/// vise, pour dire si la disposition change.
fn gabarit_vise(album: &Album, op: &Op) -> Option<(usize, String)> {
    let n = match op {
        Op::AddPhoto(a) => a.spread,
        Op::RemovePhoto(a) => a.spread,
        Op::PlacePhoto(a) => a.spread,
        _ => return None,
    };
    let i = n.checked_sub(1).filter(|i| *i < album.spreads.len())?;
    Some((i, album.spreads[i].template.clone()))
}

// ---------------------------------------------------------------------------
// Les gestes
// ---------------------------------------------------------------------------

pub fn appliquer(ctx: &Ctx, album: &mut Album, op: &Op) -> Result<Value, Erreur> {
    match op {
        Op::RemovePhoto(a) => {
            let i = planche_d(album, "spread", a.spread)?;
            let c = case_d(album, i, a.slot)?;
            let src = album.spreads[i].slots[c].src.clone();
            let avant = nb(album);
            *album = edition::remove_photo(album, i, c)?;
            Ok(json!({"removed": src, "spread_removed": nb(album) < avant}))
        }
        Op::AddPhoto(a) => {
            let i = planche_d(album, "spread", a.spread)?;
            refuser_page_de_texte(album, i, "spread")?;
            let slot = photo_de_reserve(ctx, album, &a.src)?;
            *album = edition::add_photo(album, i, &slot)?;
            Ok(json!({"added": a.src, "spread": a.spread, "layout": album.spreads[i].template}))
        }
        Op::MovePhoto(a) => {
            let from = planche_d(album, "from_spread", a.from_spread)?;
            let to = planche_d(album, "to_spread", a.to_spread)?;
            let c = case_d(album, from, a.slot)?;
            refuser_page_de_texte(album, to, "to_spread")?;
            if from == to {
                return Err(Erreur::argument(
                    "to_spread",
                    "is the spread the photo is already on: use swap_photos or change_layout \
                     inside a spread.",
                ));
            }
            let src = album.spreads[from].slots[c].src.clone();
            let avant = nb(album);
            *album = edition::move_photo(album, from, c, to)?;
            // Si la planche de départ a disparu, la planche d'arrivée a reculé d'un rang.
            let arrivee = if nb(album) < avant && from < to {
                to
            } else {
                to + 1
            };
            Ok(
                json!({"moved": src, "now_on_spread": arrivee, "source_spread_removed": nb(album) < avant}),
            )
        }
        Op::SwapPhotos(a) => {
            let i = planche_d(album, "spread", a.spread)?;
            let x = case_d(album, i, a.slot_a)?;
            let y = case_d(album, i, a.slot_b)?;
            *album = edition::swap_photos(album, i, x, y)?;
            Ok(json!({"spread": a.spread, "swapped": [a.slot_a, a.slot_b]}))
        }
        Op::PlacePhoto(a) => {
            let i = planche_d(album, "spread", a.spread)?;
            let c = case_d(album, i, a.slot)?;
            let slot = photo_de_reserve(ctx, album, &a.src)?;
            let ancienne = album.spreads[i].slots[c].src.clone();
            *album = edition::place_photo(album, i, c, &slot)?;
            Ok(json!({"placed": a.src, "replaced": ancienne}))
        }
        Op::RescuePhoto(a) => rescue(ctx, album, a),
        Op::ChangeLayout(a) => changer_de_gabarit(album, a),
        Op::SetCrop(a) => {
            let i = planche_d(album, "spread", a.spread)?;
            let c = case_d(album, i, a.slot)?;
            let cur = album.spreads[i].slots[c].clone();
            let fx = dans_intervalle("focal_x", a.focal_x.unwrap_or(cur.focal[0]), 0.0, 1.0)?;
            let fy = dans_intervalle("focal_y", a.focal_y.unwrap_or(cur.focal[1]), 0.0, 1.0)?;
            let z = dans_intervalle("zoom", a.zoom.unwrap_or(cur.zoom), 1.0, 4.0)?;
            *album = edition::set_slot_crop(album, i, c, [fx, fy], z)?;
            Ok(json!({"focal_x": fx, "focal_y": fy, "zoom": z}))
        }
        Op::SetPhotoLook(a) => habiller(album, a),
        Op::SetAdjustments(a) => reglage(album, a),
        Op::SetPhotoCaption(a) => {
            let i = planche_d(album, "spread", a.spread)?;
            let c = case_d(album, i, a.slot)?;
            *album = edition::set_slot_caption(album, i, c, &a.text)?;
            Ok(json!({"caption": album.spreads[i].slots[c].caption.clone().unwrap_or_default()}))
        }
        Op::SetChapterTitle(a) => {
            let i = planche_d(album, "spread", a.spread)?;
            *album = edition::set_spread_caption(album, i, &a.text)?;
            Ok(json!({"chapter_title": album.spreads[i].caption.clone().unwrap_or_default()}))
        }
        Op::SetPageText(a) => {
            let i = planche_d(album, "spread", a.spread)?;
            if album.spreads[i].template != "texte" {
                return Err(Erreur::new(
                    "not_a_text_page",
                    format!(
                        "spread {} is not a text page (its layout is {:?}). set_page_text only \
                         edits spreads made by insert_spread with kind \"text\".",
                        a.spread, album.spreads[i].template
                    ),
                ));
            }
            *album = edition::set_spread_text(album, i, &a.text)?;
            Ok(json!({"spread": a.spread, "characters": a.text.chars().count()}))
        }
        Op::DateCaptions(a) => dater(album, a),
        Op::MoveSpread(a) => {
            let from = planche_d(album, "from_spread", a.from_spread)?;
            let to = indice("to_position", a.to_position, nb(album))?;
            let n = nb(album);
            *album = edition::move_spread(album, from, to)?;
            Ok(json!({
                "now_at": a.to_position,
                "renumbered": renumerotees(n, |k| Some(if k == from {
                    to
                } else if from < to && k > from && k <= to {
                    k - 1
                } else if to < from && k >= to && k < from {
                    k + 1
                } else {
                    k
                })),
            }))
        }
        Op::DuplicateSpread(a) => {
            let i = planche_d(album, "spread", a.spread)?;
            let n = nb(album);
            *album = edition::duplicate_spread(album, i)?;
            Ok(json!({
                "copy_is_spread": a.spread + 1,
                "renumbered": renumerotees(n, |k| Some(if k > i { k + 1 } else { k })),
            }))
        }
        Op::InsertSpread(a) => {
            let n = nb(album);
            let genre = match a.kind.as_deref() {
                None | Some("blank") => GenreDePlanche::Vide,
                Some("text") => GenreDePlanche::Texte,
                Some(k) => {
                    return Err(Erreur::argument(
                        "kind",
                        format!("{k:?} is not known: blank or text."),
                    ))
                }
            };
            let apres = match a.after {
                Some(x) if x > n => {
                    return Err(Erreur::argument(
                        "after",
                        format!(
                            "{x} is past the end: this album has {n} spreads, after is 0 to {n}."
                        ),
                    ))
                }
                Some(x) => x,
                None if edition::has_colophon(album) => n - 1,
                None => n,
            };
            *album = edition::insert_spread(album, apres as isize - 1, genre)?;
            Ok(json!({
                "inserted_spread": apres + 1,
                "renumbered": renumerotees(n, |k| Some(if k >= apres { k + 1 } else { k })),
            }))
        }
        Op::RemoveSpread(a) => {
            let i = planche_d(album, "spread", a.spread)?;
            let n = nb(album);
            *album = edition::remove_spread(album, i)?;
            Ok(json!({
                "removed_spread": a.spread,
                "renumbered": renumerotees(n, |k| match k.cmp(&i) {
                    std::cmp::Ordering::Less => Some(k),
                    std::cmp::Ordering::Equal => None,
                    std::cmp::Ordering::Greater => Some(k - 1),
                }),
            }))
        }
        Op::LockSpread(a) => {
            let i = planche_d(album, "spread", a.spread)?;
            if album.spreads[i].locked != a.locked {
                *album = edition::toggle_lock(album, i)?;
            }
            Ok(json!({"spread": a.spread, "locked": a.locked}))
        }
        Op::RestoreSpread(a) => {
            let i = planche_d(album, "spread", a.spread)?;
            let origine = booklibre_core::reprise::origine(ctx.dir).map_err(|e| {
                Erreur::new(
                    "no_reference",
                    format!(
                        "{e:#} Recompose the album from its photos (recompose_album) to \
                         get a reference."
                    ),
                )
            })?;
            let Some(s) = booklibre_core::reprise::spread_origine(&origine, album, i) else {
                return Err(Erreur::new(
                    "inserted_by_hand",
                    format!(
                        "spread {} was inserted by hand: the composer never proposed it, so \
                         there is no automatic version to give back.",
                        a.spread
                    ),
                ));
            };
            *album = edition::restore_spread(album, i, &s)?;
            Ok(json!({"spread": a.spread, "layout": album.spreads[i].template}))
        }
        Op::SetCover(a) => couverture(ctx, album, a),
        Op::SetBackground(a) => fond(album, a),
        Op::SetHalfTitle(a) => {
            let langue = langue_de(album, a.language.as_deref())?;
            if a.enabled == edition::has_garde(album) {
                return Ok(json!({"half_title": a.enabled}));
            }
            let s = if a.enabled {
                let Some(f) = album.colophon.as_ref() else {
                    return Err(sans_faits("half-title"));
                };
                let place = booklibre_core::garde::place(&pdf::geometry(album));
                let titre = booklibre_core::cover::titre_du_livre(album).to_string();
                Some(booklibre_core::garde::spread(&titre, f, place, langue))
            } else {
                None
            };
            *album = edition::set_garde(album, s)?;
            Ok(json!({"half_title": a.enabled}))
        }
        Op::SetColophon(a) => {
            let langue = langue_de(album, a.language.as_deref())?;
            if a.enabled == edition::has_colophon(album) {
                return Ok(json!({"colophon": a.enabled}));
            }
            let s = if a.enabled {
                let Some(f) = booklibre_core::colophon::faits_a_jour(album, ctx.dir) else {
                    return Err(sans_faits("colophon"));
                };
                Some(booklibre_core::colophon::spread(
                    &f,
                    album.trim_mm,
                    env!("CARGO_PKG_VERSION"),
                    langue,
                ))
            } else {
                None
            };
            *album = edition::set_colophon(album, s)?;
            Ok(json!({"colophon": a.enabled}))
        }
        Op::RenameAlbum(a) => {
            *album = edition::rename_album(album, &a.title)?;
            Ok(json!({"title": album.title}))
        }
        Op::FillEmptySlots(_) => remplir(ctx, album),
        Op::AddTextBlock(a) => ajouter_bloc(album, a),
        Op::AddOrnament(a) => ajouter_dessin(album, Dessin::Ornement(a)),
        Op::AddSticker(a) => ajouter_dessin(album, Dessin::Sticker(a)),
        Op::AddMap(a) => ajouter_carte(album, a),
        Op::SetMap(a) => regler_carte(album, a),
        Op::UpdateObject(a) => {
            let i = planche_d(album, "spread", a.spread)?;
            let k = objet_d(album, i, a.object)?;
            let (_, rep) = geometrie(album);
            let cur = album.spreads[i].objets[k].clone();
            let mut o = modifie(&cur, &rep, a.x, a.y, a.w, a.h, a.angle, a.color.as_deref())?;
            if a.text.is_some()
                || a.size_pt.is_some()
                || a.align.is_some()
                || a.chapter_title.is_some()
            {
                texte_ou_refus(&o, i, k)?;
                texte_du_bloc(
                    &mut o,
                    a.text.as_deref(),
                    a.size_pt,
                    a.align.as_deref(),
                    a.chapter_title,
                )?;
            }
            poser_objet(album, i, k, o)?;
            Ok(rapport_objet(album, i, k))
        }
        Op::NudgeObject(a) => {
            let i = planche_d(album, "spread", a.spread)?;
            let k = objet_d(album, i, a.object)?;
            let g = pdf::geometry(album);
            borne(
                "dx",
                a.dx,
                -g.media_w,
                g.media_w,
                "mm",
                "at most one sheet's width",
            )?;
            borne(
                "dy",
                a.dy,
                -g.media_h,
                g.media_h,
                "mm",
                "at most one sheet's height",
            )?;
            let avant = rect_de(&album.spreads[i].objets[k]);
            *album = edition::nudge_objet(album, i, k, a.dx, -a.dy, &g)?;
            let apres = rect_de(&album.spreads[i].objets[k]);
            let mut r = rapport_objet(album, i, k);
            let fait = apres.x - avant.x;
            if (fait - a.dx).abs() > 1e-9 {
                if let Some(w) = r["warnings"].as_array_mut() {
                    w.push(avertir(
                        "stopped_at_fold",
                        "the fold stopped the object: it moved less than asked.",
                    ));
                }
            }
            r["moved"] = json!({"dx": arrondi(fait), "dy": arrondi(-(apres.y - avant.y))});
            Ok(r)
        }
        Op::DuplicateObject(a) => {
            let i = planche_d(album, "spread", a.spread)?;
            let k = objet_d(album, i, a.object)?;
            let g = pdf::geometry(album);
            *album = edition::duplicate_objet(album, i, k, &g)?;
            Ok(rapport_objet(album, i, album.spreads[i].objets.len() - 1))
        }
        Op::CopyObjectToSpread(a) => {
            let from = planche_d(album, "from_spread", a.from_spread)?;
            let to = planche_d(album, "to_spread", a.to_spread)?;
            let k = objet_d(album, from, a.object)?;
            let ps = pages_simples(a.printer.as_deref())?;
            let colle = album.spreads[from].objets[k].clone();
            let g = pdf::geometry(album);
            if scene::cote_de(&rect_de(&colle), &g) == scene::Cote::Gauche
                && edition::gauche_collee(to, ps, colle.x + colle.w / 2.0, &g)
            {
                return Err(Erreur::new(
                    "glued_page",
                    "the left page of spread 1 is glued inside the cover for this printer and \
                     prints nothing: copy the object to a right-page position, or to another \
                     spread.",
                ));
            }
            let droite = scene::cote_de(&rect_de(&colle), &g) == scene::Cote::Droite;
            let gardes = edition::gardes_de_pose(album, to, droite)?;
            *album = edition::paste_objet(
                album,
                to,
                &colle,
                Some(from),
                &gardes.photos,
                &gardes.page,
                &g,
            )?;
            Ok(rapport_objet(album, to, album.spreads[to].objets.len() - 1))
        }
        Op::RemoveObject(a) => {
            let i = planche_d(album, "spread", a.spread)?;
            let k = objet_d(album, i, a.object)?;
            *album = edition::remove_objet(album, i, k)?;
            Ok(json!({"removed_object": a.object, "spread": a.spread}))
        }
    }
}

fn sans_faits(quoi: &str) -> Erreur {
    Erreur::new(
        "no_composition_facts",
        format!(
            "this album carries no composition facts (it was composed before the {quoi} page \
             existed): it cannot be built. Recompose the album from its photos."
        ),
    )
}

fn rescue(ctx: &Ctx, album: &mut Album, a: &RescuePhoto) -> Result<Value, Erreur> {
    let slot = photo_de_reserve(ctx, album, &a.src)?;
    let ancre = match a.near_spread {
        Some(n) => {
            let i = planche_d(album, "near_spread", n)?;
            if edition::est_page_de_texte(&album.spreads[i]) {
                return Err(Erreur::new(
                    "text_page",
                    format!(
                        "spread {n} is a text page: a photo there would swallow its text. \
                         Aim at a photo spread."
                    ),
                ));
            }
            i
        }
        None => reserve(ctx.dir, album)
            .iter()
            .find(|e| e.src == a.src)
            .and_then(|e| e.kept.as_deref())
            .and_then(|k| edition::spread_of(album, k))
            .unwrap_or(1),
    };
    // Le noyau essaie la planche d'ancrage, la suivante, la précédente (jamais
    // la première) et saute les pages de texte : le même geste que l'app.
    match edition::rescue_photo(album, &slot, ancre) {
        Ok((suite, at)) => {
            *album = suite;
            Ok(json!({"rescued": a.src, "landed_on_spread": at + 1}))
        }
        Err(edition::ErreurEdition::AucunePlace) => Err(Erreur::new(
            "no_room",
            "no photo spread near the anchor can take one more photo. insert_spread first, then \
             add_photo.",
        )),
        Err(e) => Err(e.into()),
    }
}

fn changer_de_gabarit(album: &mut Album, a: &ChangeLayout) -> Result<Value, Erreur> {
    let i = planche_d(album, "spread", a.spread)?;
    let courant = album.spreads[i].template.clone();
    let choix = edition::template_choices(&album.spreads[i]);
    if !choix.iter().any(|(n, _)| *n == a.layout) {
        let (code, message) = if booklibre_core::gabarit::spec(&a.layout).is_none() {
            (
                "unknown_layout",
                format!(
                    "unknown layout {:?}. list_layouts gives the layouts spread {} can take.",
                    a.layout, a.spread
                ),
            )
        } else if booklibre_core::pdf::template_capacity(&a.layout) == 0 {
            (
                "layout_not_allowed",
                format!(
                    "layout {:?} has no photo cell: it would erase the photos of spread {}. \
                     Blank, text, half-title and colophon pages have their own tools \
                     (insert_spread, set_page_text, set_half_title, set_colophon).",
                    a.layout, a.spread
                ),
            )
        } else {
            (
                "layout_not_allowed",
                format!(
                    "layout {:?} holds {} photos but spread {} has {}: list_layouts gives the \
                     layouts it can take.",
                    a.layout,
                    booklibre_core::pdf::template_capacity(&a.layout),
                    a.spread,
                    album.spreads[i].slots.len()
                ),
            )
        };
        return Err(Erreur::new(code, message));
    }
    let avant: Vec<String> = album.spreads[i]
        .slots
        .iter()
        .map(|s| s.src.clone())
        .collect();
    *album = edition::change_template(album, i, &a.layout)?;
    let reste = album.spreads[i].slots.len();
    let abandonnees: Vec<&String> = avant.iter().skip(reste).collect();
    let mut r = json!({"layout": a.layout, "previous_layout": courant});
    if !abandonnees.is_empty() {
        r["dropped_photos"] = json!(abandonnees);
        r["warnings"] = json!([avertir(
            "photos_dropped",
            "the new layout has fewer cells: these photos went back to the reserve."
        )]);
    }
    Ok(r)
}

fn habiller(album: &mut Album, a: &SetPhotoLook) -> Result<Value, Erreur> {
    use booklibre_core::habit::{Habit, ANGLE_MAX_DEG, BORD_MAX_MM};
    let i = planche_d(album, "spread", a.spread)?;
    let c = case_d(album, i, a.slot)?;
    let geste = a.angle.is_some() || a.border_mm.is_some() || a.shape.is_some();
    let rendre = a.reset == Some(true);
    if rendre == geste {
        return Err(Erreur::argument(
            "reset",
            "give angle, border_mm or shape, or reset=true alone.",
        ));
    }
    // Ce que la photo porte déjà, l'inclinaison de sa disposition comprise :
    // un champ absent garde ce qu'on voit.
    let porte = |album: &Album| {
        let g = booklibre_core::pdf::geometry(album);
        let case = booklibre_core::pdf::cases_de(&album.spreads[i], &g)
            .get(c)
            .map_or((0.0, 0.0), |k| (k.angle, k.bord_mm));
        let habit = album.spreads[i].slots[c].habit.as_ref();
        (case, habit.and_then(|h| h.contour.clone()))
    };
    let habit = if rendre {
        None
    } else {
        let ((angle, bord), contour) = porte(album);
        Some(Habit {
            angle: dans_intervalle(
                "angle",
                a.angle.unwrap_or(angle),
                -ANGLE_MAX_DEG,
                ANGLE_MAX_DEG,
            )?,
            bord_mm: dans_intervalle("border_mm", a.border_mm.unwrap_or(bord), 0.0, BORD_MAX_MM)?,
            contour: match a.shape.as_deref() {
                None => contour,
                Some("none") => None,
                Some(nom) => Some(nom.to_string()),
            },
        })
    };
    *album = edition::set_slot_habit(album, i, c, habit)?;
    let ((angle, bord), contour) = porte(album);
    Ok(json!({"angle": angle, "border_mm": bord, "shape": contour}))
}

fn reglage(album: &mut Album, a: &SetAdjustments) -> Result<Value, Erreur> {
    if let Some(voile) = a.veil {
        let (Some(sp), Some(sl), None) = (a.spread, a.slot, &a.src) else {
            return Err(Erreur::argument(
                "veil",
                "the veil belongs to a slot: name it by `spread` and `slot`.",
            ));
        };
        let i = planche_d(album, "spread", sp)?;
        let c = case_d(album, i, sl)?;
        *album = edition::set_slot_voile(album, i, c, voile)?;
    }
    let src = match (&a.src, a.spread, a.slot) {
        (Some(s), None, None) => s.clone(),
        (None, Some(sp), Some(sl)) => {
            let i = planche_d(album, "spread", sp)?;
            let c = case_d(album, i, sl)?;
            album.spreads[i].slots[c].src.clone()
        }
        _ => {
            return Err(Erreur::argument(
                "src",
                "name the photo either by `src`, or by `spread` and `slot` together.",
            ))
        }
    };
    let couverture = album
        .cover
        .as_ref()
        .and_then(|c| c.photo.as_ref())
        .is_some_and(|p| p.src == src);
    if !est_montree(album, &src) && !couverture {
        return Err(Erreur::new(
            "unknown_photo",
            format!(
                "{src:?} is not shown in the album: adjustments follow photos that are printed."
            ),
        ));
    }
    let cur = album.reglages.get(&src).copied().unwrap_or(Reglage {
        expo: 0.0,
        contraste: 0.0,
        nb: false,
    });
    let b = booklibre_core::reglage::BORNE;
    let suivant = Reglage {
        expo: dans_intervalle("exposure", a.exposure.unwrap_or(cur.expo), -b, b)?,
        contraste: dans_intervalle("contrast", a.contrast.unwrap_or(cur.contraste), -b, b)?,
        nb: a.black_and_white.unwrap_or(cur.nb),
    };
    *album = edition::set_reglage(album, &src, suivant)?;
    Ok(json!({
        "src": src,
        "exposure": suivant.expo,
        "contrast": suivant.contraste,
        "black_and_white": suivant.nb,
    }))
}

fn dater(album: &mut Album, a: &DateCaptions) -> Result<Value, Erreur> {
    use booklibre_core::langue::Langue;
    let planches: Option<Vec<usize>> = match &a.spreads {
        None => None,
        Some(v) => Some(
            v.iter()
                .map(|n| planche_d(album, "spreads", *n))
                .collect::<Result<_, _>>()?,
        ),
    };
    let langue = album.legendes.map(|l| l.langue).unwrap_or_default();
    let autre = if langue == Langue::Fr {
        Langue::En
    } else {
        Langue::Fr
    };
    let dates = booklibre_core::legende::dates_fiables(album, langue);
    let autres = [booklibre_core::legende::dates_fiables(album, autre)];
    if a.enabled {
        let r = edition::dater_legendes(album, &dates, planches.as_deref(), &autres)?;
        *album = r.album;
        let mut v = json!({"dated": r.datees, "without_trusted_date": r.sans_date});
        if r.datees == 0 && dates.is_empty() {
            v["warnings"] = json!([avertir(
                "no_trusted_dates",
                "no photo has a trusted date: the original photos may have moved \
                 (album root), or carry no EXIF date."
            )]);
        }
        Ok(v)
    } else {
        let r = edition::dedater_legendes(album, &dates, planches.as_deref(), &autres)?;
        *album = r.album;
        Ok(json!({"undated": r.retirees}))
    }
}

/// Une photo de la réserve ou de l'album, avec son point focal.
fn photo_connue(ctx: &Ctx, album: &Album, src: &str) -> Result<Slot, Erreur> {
    let focal = reserve(ctx.dir, album)
        .iter()
        .find(|e| e.src == src)
        .map(|e| e.focal)
        .or_else(|| {
            album
                .spreads
                .iter()
                .flat_map(|s| &s.slots)
                .find(|s| s.src == src)
                .map(|s| s.focal)
        })
        .ok_or_else(|| {
            Erreur::new(
                "unknown_photo",
                format!(
                    "{src:?} is neither in the album nor in the reserve: list_reserve and \
                     read_spread give photo paths."
                ),
            )
        })?;
    Ok(Slot::new(src.to_string(), focal))
}

/// Recadre une photo (focal 0 à 1, zoom 1 à 4) ; `quoi` nomme l'argument fautif.
fn recadrer(
    p: &mut Slot,
    fx: Option<f64>,
    fy: Option<f64>,
    zoom: Option<f64>,
    (nx, ny, nz): (&str, &str, &str),
) -> Result<(), Erreur> {
    p.focal = [
        dans_intervalle(nx, fx.unwrap_or(p.focal[0]), 0.0, 1.0)?,
        dans_intervalle(ny, fy.unwrap_or(p.focal[1]), 0.0, 1.0)?,
    ];
    p.zoom = dans_intervalle(nz, zoom.unwrap_or(p.zoom), 1.0, 4.0)?;
    Ok(())
}

fn couverture(ctx: &Ctx, album: &mut Album, a: &SetCover) -> Result<Value, Erreur> {
    use booklibre_core::model::{PhotoQuatrieme, PositionQuatrieme, TailleQuatrieme};
    let rien = a.title.is_none()
        && a.subtitle.is_none()
        && a.back_text.is_none()
        && a.photo.is_none()
        && a.focal_x.is_none()
        && a.focal_y.is_none()
        && a.zoom.is_none()
        && a.back_photo.is_none()
        && a.back_photo_position.is_none()
        && a.back_photo_size.is_none()
        && a.back_focal_x.is_none()
        && a.back_focal_y.is_none()
        && a.back_zoom.is_none()
        && a.back_font_size_pt.is_none();
    if rien {
        return Err(Erreur::new(
            "nothing_to_change",
            "set_cover needs at least one of title, subtitle, back_text, photo, focal_x, \
             focal_y, zoom, back_photo, back_photo_position, back_photo_size, back_focal_x, \
             back_focal_y, back_zoom, back_font_size_pt.",
        ));
    }
    let mut c: Cover = album.cover.clone().unwrap_or_else(|| Cover {
        title: album.title.clone(),
        ..Cover::default()
    });
    if let Some(t) = &a.title {
        c.title = t.clone();
    }
    if let Some(t) = &a.subtitle {
        c.subtitle = t.clone();
    }
    if let Some(t) = &a.back_text {
        c.back_text = t.clone();
    }
    match a.photo.as_deref() {
        Some("none") => c.photo = None,
        Some(src) => c.photo = Some(photo_connue(ctx, album, src)?),
        None => {}
    }
    if a.focal_x.is_some() || a.focal_y.is_some() || a.zoom.is_some() {
        let Some(p) = c.photo.as_mut() else {
            return Err(Erreur::argument(
                "focal_x",
                "the cover has no photo to crop: pass `photo` too.",
            ));
        };
        recadrer(
            p,
            a.focal_x,
            a.focal_y,
            a.zoom,
            ("focal_x", "focal_y", "zoom"),
        )?;
    }
    // La photo de la quatrième, son cadre et son recadrage.
    match a.back_photo.as_deref() {
        Some("none") => c.back_photo = None,
        Some(src) => {
            let photo = photo_connue(ctx, album, src)?;
            // Sans mot sur sa place ni sa taille, celles qu'elle avait déjà.
            let (position, taille) = c.back_photo.as_ref().map_or(
                (PositionQuatrieme::default(), TailleQuatrieme::default()),
                |q| (q.position, q.taille),
            );
            c.back_photo = Some(PhotoQuatrieme {
                photo,
                position,
                taille,
            });
        }
        None => {}
    }
    let veut_cadre = a.back_photo_position.is_some()
        || a.back_photo_size.is_some()
        || a.back_focal_x.is_some()
        || a.back_focal_y.is_some()
        || a.back_zoom.is_some();
    if veut_cadre {
        let Some(q) = c.back_photo.as_mut() else {
            return Err(Erreur::argument(
                "back_photo_position",
                "the back cover has no photo to place or crop: pass `back_photo` too.",
            ));
        };
        if let Some(p) = a.back_photo_position.as_deref() {
            q.position = match p {
                "top" => PositionQuatrieme::Haut,
                "center" => PositionQuatrieme::Centre,
                "bottom" => PositionQuatrieme::Bas,
                _ => {
                    return Err(Erreur::argument(
                        "back_photo_position",
                        "is not known: top, center or bottom.",
                    ))
                }
            };
        }
        if let Some(t) = a.back_photo_size.as_deref() {
            q.taille = match t {
                "small" => TailleQuatrieme::Petite,
                "medium" => TailleQuatrieme::Moyenne,
                "large" => TailleQuatrieme::Grande,
                _ => {
                    return Err(Erreur::argument(
                        "back_photo_size",
                        "is not known: small, medium or large.",
                    ))
                }
            };
        }
        recadrer(
            &mut q.photo,
            a.back_focal_x,
            a.back_focal_y,
            a.back_zoom,
            ("back_focal_x", "back_focal_y", "back_zoom"),
        )?;
    }
    if let Some(pt) = a.back_font_size_pt {
        c.back_taille_pt = if pt == 0.0 {
            None
        } else {
            Some(dans_intervalle(
                "back_font_size_pt",
                pt,
                booklibre_core::cover::BACK_TAILLE_MIN_PT,
                booklibre_core::cover::BACK_TAILLE_MAX_PT,
            )?)
        };
    }
    *album = edition::set_cover(album, &c)?;
    Ok(json!({"cover": {
        "title": c.title, "subtitle": c.subtitle, "back_text": c.back_text,
        "photo": c.photo.as_ref().map(|p| &p.src),
        "back_photo": c.back_photo.as_ref().map(|q| &q.photo.src),
        "back_font_size_pt": c.back_taille_pt,
    }}))
}

fn fond(album: &mut Album, a: &SetBackground) -> Result<Value, Erreur> {
    let c = couleur(&a.color)?;
    let c = c.as_deref();
    match a.target.as_str() {
        "page" => {
            let (Some(n), Some(side)) = (a.spread, a.side.as_deref()) else {
                return Err(Erreur::argument(
                    "spread",
                    "target \"page\" needs `spread` and `side` (left, right or both).",
                ));
            };
            let i = planche_d(album, "spread", n)?;
            let cote = match side {
                "left" => CoteDuFond::Gauche,
                "right" => CoteDuFond::Droite,
                "both" => CoteDuFond::LesDeux,
                _ => {
                    return Err(Erreur::argument(
                        "side",
                        format!("{side:?} is not known: left, right or both."),
                    ))
                }
            };
            *album = edition::set_fond_de_page(album, i, cote, c)?;
        }
        "all_pages" => {
            if a.spread.is_some() || a.side.is_some() {
                return Err(Erreur::argument(
                    "target",
                    "\"all_pages\" takes no spread or side: it sets every page of the album.",
                ));
            }
            *album = edition::set_fond_de_toutes_les_pages(album, c)?;
        }
        "cover" => {
            if a.spread.is_some() || a.side.is_some() {
                return Err(Erreur::argument(
                    "target",
                    "\"cover\" takes no spread or side.",
                ));
            }
            *album = edition::set_fond(album, c)?;
        }
        t => {
            return Err(Erreur::argument(
                "target",
                format!("{t:?} is not known: page, all_pages or cover."),
            ))
        }
    }
    Ok(json!({"target": a.target, "color": c}))
}

fn remplir(ctx: &Ctx, album: &mut Album) -> Result<Value, Erreur> {
    let r = booklibre_core::reserve::remplir(ctx.dir, album).map_err(Erreur::moteur)?;
    // Les poses dans l'ordre que le moteur rend, comme
    // `reserve.ts::appliquerRemplissage` et `edits.ts::poserDansCase`.
    let mut presentes: std::collections::HashSet<String> = album
        .spreads
        .iter()
        .flat_map(|s| s.slots.iter().map(|sl| sl.src.clone()))
        .collect();
    let mut posees = 0usize;
    for p in &r.poses {
        if presentes.contains(&p.src) {
            continue;
        }
        let slot = Slot::new(p.src.clone(), p.focal);
        // Une pose calculée sur un album qui a bougé depuis (planche figée,
        // page de texte, case prise) est refusée, et on passe à la suivante.
        match edition::poser_dans_case(album, p.planche, p.cellule, &slot, p.gabarit.as_deref()) {
            Ok(suite) => *album = suite,
            Err(_) => continue,
        }
        presentes.insert(p.src.clone());
        posees += 1;
    }
    Ok(json!({"placed": posees, "left_empty": r.restees.len(), "note": r.note}))
}

fn ajouter_bloc(album: &mut Album, a: &AddTextBlock) -> Result<Value, Erreur> {
    let i = planche_d(album, "spread", a.spread)?;
    let ps = pages_simples(a.printer.as_deref())?;
    let (g, rep) = geometrie(album);
    let mut droite = page_visee(a.page.as_deref())?;
    if droite.is_none() {
        if let Some(x) = a.x {
            droite = Some(x >= g.media_w / 2.0);
        }
    }
    *album = edition::poser_bloc(album, i, ps, droite, None)?;
    let k = album.spreads[i].objets.len() - 1;
    let ne = album.spreads[i].objets[k].clone();
    let mut o = modifie(&ne, &rep, a.x, a.y, a.w, a.h, a.angle, a.color.as_deref())?;
    texte_du_bloc(
        &mut o,
        a.text.as_deref(),
        a.size_pt,
        a.align.as_deref(),
        a.chapter_title,
    )?;
    if o != ne {
        poser_objet(album, i, k, o)?;
    }
    Ok(rapport_objet(album, i, k))
}

enum Dessin<'a> {
    Ornement(&'a AddOrnament),
    Sticker(&'a AddSticker),
}

fn ajouter_dessin(album: &mut Album, d: Dessin) -> Result<Value, Erreur> {
    let (spread, page, x, y, width, angle, color, printer) = match &d {
        Dessin::Ornement(a) => (
            a.spread, &a.page, a.x, a.y, a.width, a.angle, &a.color, &a.printer,
        ),
        Dessin::Sticker(a) => (
            a.spread, &a.page, a.x, a.y, a.width, a.angle, &None, &a.printer,
        ),
    };
    let i = planche_d(album, "spread", spread)?;
    let ps = pages_simples(printer.as_deref())?;
    let (g, rep) = geometrie(album);
    let mut droite = page_visee(page.as_deref())?;
    if droite.is_none() {
        if let Some(x) = x {
            droite = Some(x >= g.media_w / 2.0);
        }
    }
    *album = match &d {
        Dessin::Ornement(a) => edition::poser_ornement(album, i, &a.ornament, ps, droite, None)?,
        Dessin::Sticker(a) => edition::poser_sticker(
            album,
            i,
            a.pack.as_deref().unwrap_or("booklibre"),
            &a.sticker,
            ps,
            droite,
            None,
        )?,
    };
    let k = album.spreads[i].objets.len() - 1;
    let ne = album.spreads[i].objets[k].clone();
    let h = width.map(|w| w * ne.h / ne.w);
    let o = modifie(&ne, &rep, x, y, width, h, angle, color.as_deref())?;
    if o != ne {
        poser_objet(album, i, k, o)?;
    }
    Ok(rapport_objet(album, i, k))
}

// ---------------------------------------------------------------------------
// La carte (C-s4)
// ---------------------------------------------------------------------------

/// Le refus d'une carte qui ne dessine rien, avec la raison du prévol.
fn carte_vide(raison: &str) -> Erreur {
    let pourquoi = match raison {
        "carte_vide.photos" => "no photo of the album carries a GPS position",
        "carte_vide.un_lieu" => "the photos give a single place, and a map needs two",
        _ => "its source gives no place",
    };
    Erreur::new(
        "empty_map",
        format!("the map would draw nothing: {pourquoi}."),
    )
}

fn ajouter_carte(album: &mut Album, a: &AddMap) -> Result<Value, Erreur> {
    let i = planche_d(album, "spread", a.spread)?;
    let ps = pages_simples(a.printer.as_deref())?;
    let droite = page_visee(a.page.as_deref())?;
    let source = booklibre_core::model::SourceCarte::Photos;
    let mut r = booklibre_core::carte::ReglagesCarte::default();
    ajouter_lieux(
        album,
        &source,
        &mut r,
        a.add_places.as_deref().unwrap_or_default(),
    )?;
    let infos = infos_carte(album, &source, &r, booklibre_core::carte::COTE_MM);
    let Some(rapport) = infos.rapport else {
        return Err(carte_vide(infos.raison.unwrap_or("carte_vide")));
    };
    *album = edition::poser_carte(album, i, ps, droite, rapport)?;
    let k = album.spreads[i].objets.len() - 1;
    *album = edition::set_carte(album, i, k, &r, None)?;
    Ok(rapport_objet(album, i, k))
}

fn infos_carte(
    album: &Album,
    source: &booklibre_core::model::SourceCarte,
    r: &booklibre_core::carte::ReglagesCarte,
    largeur_mm: f64,
) -> booklibre_core::carte::InfosCarte {
    use booklibre_core::carte::{infos_de_l_album, DemandeInfos};
    infos_de_l_album(album, None, &DemandeInfos::de(source, r, largeur_mm))
}

/// Une position donnée par le client, dans ses bornes.
fn position_d(lat: f64, lon: f64) -> Result<booklibre_core::carte::Position, Erreur> {
    borne("lat", lat, -90.0, 90.0, "°", "between -90 and 90")?;
    borne("lon", lon, -180.0, 180.0, "°", "between -180 and 180")?;
    Ok(booklibre_core::carte::Position { lat, lon })
}

/// Autour de quoi chercher une ville : les lieux que la carte montre, sinon le
/// centre de son cadrage. Miroir de `CartePanneau.tsx::presDe`.
fn pres_de(infos: &booklibre_core::carte::InfosCarte) -> Vec<(f64, f64)> {
    let mut pres: Vec<(f64, f64)> = infos
        .lieux
        .iter()
        .filter(|l| !l.masque)
        .map(|l| (l.lat, l.lon))
        .collect();
    if pres.is_empty() {
        pres.extend(infos.cadrage.map(|c| (c.lat, c.lon)));
    }
    pres
}

/// Ajoute des lieux aux réglages d'une carte (K1) : à leur position, ou à celle
/// de la ville de ce nom, la plus proche des lieux que la carte montre déjà.
fn ajouter_lieux(
    album: &Album,
    source: &booklibre_core::model::SourceCarte,
    r: &mut booklibre_core::carte::ReglagesCarte,
    lieux: &[NewMapPlace],
) -> Result<(), Erreur> {
    if lieux.is_empty() {
        return Ok(());
    }
    let mut pres = pres_de(&infos_carte(
        album,
        source,
        r,
        booklibre_core::carte::COTE_MM,
    ));
    for l in lieux {
        let p = match (l.lat, l.lon) {
            (Some(lat), Some(lon)) => position_d(lat, lon)?,
            (None, None) => booklibre_core::places::chercher_carte(&l.name, &pres, 1)
                .first()
                .map(|c| booklibre_core::carte::Position {
                    lat: c.lat,
                    lon: c.lon,
                })
                .ok_or_else(|| {
                    Erreur::argument(
                        "add_places",
                        format!("no town named {:?} is known: give lat and lon.", l.name),
                    )
                })?,
            _ => {
                return Err(Erreur::argument(
                    "add_places",
                    "lat and lon go together: give both, or neither to look the name up."
                        .to_string(),
                ))
            }
        };
        r.ajouter(&l.name, p);
        pres.push((p.lat, p.lon));
    }
    Ok(())
}

/// `yes`, `no` ou `auto`.
fn oui_non_auto(champ: &str, v: &str) -> Result<Option<bool>, Erreur> {
    match v {
        "yes" => Ok(Some(true)),
        "no" => Ok(Some(false)),
        "auto" => Ok(None),
        autre => Err(Erreur::argument(
            champ,
            format!("{autre:?} is not known: yes, no or auto."),
        )),
    }
}

const COTES: [(&str, booklibre_core::carte::Cote); 4] = {
    use booklibre_core::carte::Cote::*;
    [
        ("right", Droite),
        ("left", Gauche),
        ("above", Dessus),
        ("below", Dessous),
    ]
};

/// La source, les réglages et la largeur de la carte `k` de la planche `i`.
fn carte_d(
    album: &Album,
    i: usize,
    k: usize,
) -> Result<
    (
        booklibre_core::model::SourceCarte,
        booklibre_core::carte::ReglagesCarte,
        f64,
    ),
    Erreur,
> {
    let o = &album.spreads[i].objets[k];
    match &o.contenu {
        Contenu::Carte { source, reglages } => Ok((source.clone(), reglages.clone(), o.w)),
        _ => Err(edition::ErreurEdition::PasUneCarte {
            planche: i,
            index: k,
        }
        .into()),
    }
}

fn en_enum<T: serde::de::DeserializeOwned>(
    champ: &str,
    v: &str,
    connus: &str,
) -> Result<T, Erreur> {
    serde_json::from_value(Value::String(v.to_string()))
        .map_err(|_| Erreur::argument(champ, format!("{v:?} is not known: {connus}.")))
}

const FORMES: &str = "goutte, goutte_numerotee, disque, disque_numerote";

fn regler_carte(album: &mut Album, a: &SetMap) -> Result<Value, Erreur> {
    use booklibre_core::carte::reglages::{
        EPAISSEUR_MAX_MM, EPAISSEUR_MIN_MM, PREFIXE_AJOUT, TAILLE_MAX_MM, TAILLE_MIN_MM,
    };
    use booklibre_core::carte::{Cadrage, FondDeCarte, ReglageLieu};
    let i = planche_d(album, "spread", a.spread)?;
    let k = objet_d(album, i, a.object)?;
    let (source, mut r, largeur) = carte_d(album, i, k)?;
    if let Some(p) = &a.palette {
        r.palette = en_enum(
            "palette",
            p,
            "papier, atlas, encre_noire, sepia, nuit, theme",
        )?;
    }
    if let Some(f) = &a.pin_shape {
        r.forme = en_enum("pin_shape", f, FORMES)?;
    }
    if let Some(t) = a.pin_size_mm {
        borne(
            "pin_size_mm",
            t,
            TAILLE_MIN_MM,
            TAILLE_MAX_MM,
            "mm",
            "the pin sizes the engine draws",
        )?;
        r.taille_mm = t;
    }
    if let Some(c) = &a.pin_color {
        r.couleur_epingle = if c == "palette" { None } else { couleur(c)? };
    }
    if let Some(n) = a.names {
        r.noms = n;
    }
    if let Some(l) = &a.link {
        r.relier = oui_non_auto("link", l)?;
    }
    if a.auto_framing == Some(true) {
        r.cadrage = None;
    }
    if let Some(c) = &a.framing {
        borne("lat", c.lat, -85.0, 85.0, "°", "between -85 and 85")?;
        borne("lon", c.lon, -180.0, 180.0, "°", "between -180 and 180")?;
        borne("half_km", c.half_km, 1.0, 20000.0, "km", "1 to 20000 km")?;
        r.cadrage = Some(Cadrage {
            lat: c.lat,
            lon: c.lon,
            demi_km: c.half_km,
        });
    }
    if let Some(t) = &a.title {
        r.titre = Some(t.clone());
    }
    if let Some(t) = &a.subtitle {
        r.sous_titre = Some(t.clone());
    }
    if let Some(c) = a.frame {
        r.cadre = c;
    }
    if let Some(e) = a.scale {
        r.echelle = e;
    }
    if let Some(f) = &a.background {
        r.fond = match f.as_str() {
            "simple" => FondDeCarte::Embarque,
            "detailed" => FondDeCarte::Detaille,
            _ => {
                return Err(Erreur::argument(
                    "background",
                    format!("unknown background {f:?}. Valid values: simple, detailed."),
                ))
            }
        };
    }
    for (voulu, reglage) in [
        (a.relief, &mut r.relief),
        (a.roads, &mut r.routes),
        (a.towns, &mut r.villes),
        (a.peaks, &mut r.sommets),
    ] {
        if let Some(v) = voulu {
            *reglage = v;
        }
    }
    if let Some(l) = &a.names_language {
        r.langue_fond = en_enum("names_language", l, "fr, en")?;
    }
    if let Some(t) = &a.route {
        if let Some(c) = t.curved {
            r.trajet.courbe = c;
        }
        if let Some(p) = &t.dashed {
            r.trajet.pointille = oui_non_auto("route.dashed", p)?;
        }
        if let Some(c) = &t.color {
            r.trajet.couleur = if c == "pins" { None } else { couleur(c)? };
        }
        if let Some(e) = t.width_mm {
            r.trajet.epaisseur_mm = if e == 0.0 {
                None
            } else {
                borne(
                    "route.width_mm",
                    e,
                    EPAISSEUR_MIN_MM,
                    EPAISSEUR_MAX_MM,
                    "mm",
                    "the widths the engine draws, or 0 for its own",
                )?;
                Some(e)
            };
        }
    }
    // Un voyage garde ses étapes, leur place et leur ordre.
    let des_photos = source == booklibre_core::model::SourceCarte::Photos;
    let photos_seulement = |champ: &str| {
        if des_photos {
            Ok(())
        } else {
            Err(Erreur::argument(
                champ,
                "a journey map keeps the steps of its journey: only a map of the photos takes this."
                    .to_string(),
            ))
        }
    };
    if let Some(ids) = &a.remove_places {
        for id in ids {
            if !id.starts_with(PREFIXE_AJOUT) || !r.ajoutes.iter().any(|l| l.id == *id) {
                return Err(Erreur::argument(
                    "remove_places",
                    format!("{id:?} is not an added place: hide a place of the photos instead."),
                ));
            }
            r.ajoutes.retain(|l| l.id != *id);
        }
        // Les réglages des lieux partis partent avant tout ajout, qui peut
        // reprendre leur numéro.
        r = r.normalise();
    }
    if let Some(l) = &a.add_places {
        photos_seulement("add_places")?;
        ajouter_lieux(album, &source, &mut r, l)?;
    }
    let connus: Vec<String> = if a.places.is_some() || a.order.is_some() {
        let infos = infos_carte(album, &source, &r, largeur);
        infos.lieux.into_iter().map(|l| l.id).collect()
    } else {
        Vec::new()
    };
    let connu = |champ: &str, id: &String| {
        if connus.contains(id) {
            Ok(())
        } else {
            Err(Erreur::argument(
                champ,
                format!("no place {id:?} on this map. read_map lists the ids."),
            ))
        }
    };
    if let Some(ordre) = &a.order {
        photos_seulement("order")?;
        for id in ordre {
            connu("order", id)?;
        }
        r.ordre = ordre.clone();
    }
    if let Some(lieux) = &a.places {
        for l in lieux {
            connu("places", &l.id)?;
            let e = r
                .lieux
                .entry(l.id.clone())
                .or_insert_with(ReglageLieu::default);
            if let Some(h) = l.hidden {
                e.masque = h;
            }
            if let Some(n) = &l.name {
                e.nom = Some(n.clone());
            }
            if l.reset_position == Some(true) {
                e.position = None;
            }
            if let Some(p) = &l.position {
                photos_seulement("places.position")?;
                e.position = Some(position_d(p.lat, p.lon)?);
            }
            if let Some(f) = &l.shape {
                e.forme = if f == "map" {
                    None
                } else {
                    Some(en_enum("places.shape", f, FORMES)?)
                };
            }
            if let Some(c) = &l.color {
                e.couleur = if c == "map" { None } else { couleur(c)? };
            }
            if let Some(t) = l.size_mm {
                e.taille_mm = if t == 0.0 {
                    None
                } else {
                    borne(
                        "places.size_mm",
                        t,
                        TAILLE_MIN_MM,
                        TAILLE_MAX_MM,
                        "mm",
                        "the pin sizes the engine draws, or 0 for the map's",
                    )?;
                    Some(t)
                };
            }
            if let Some(n) = &l.note {
                e.note = Some(n.clone());
            }
            if let Some(c) = &l.label_side {
                e.cote = if c == "auto" {
                    None
                } else {
                    let cote = COTES.iter().find(|(nom, _)| nom == c);
                    Some(
                        cote.ok_or_else(|| {
                            Erreur::argument(
                                "places.label_side",
                                format!("{c:?} is not known: right, left, above, below, auto."),
                            )
                        })?
                        .1,
                    )
                };
            }
        }
    }
    let r = r.normalise();
    let infos = infos_carte(album, &source, &r, largeur);
    *album = edition::set_carte(album, i, k, &r, infos.rapport)?;
    let mut v = rapport_objet(album, i, k);
    v["map"] = lire_carte_de(album, i, k)?;
    Ok(v)
}

/// Ce que `read_map` rend de la carte `k` de la planche `i`.
pub(crate) fn lire_carte_de(album: &Album, i: usize, k: usize) -> Result<Value, Erreur> {
    let (source, r, largeur) = carte_d(album, i, k)?;
    let infos = infos_carte(album, &source, &r, largeur);
    let source = match source {
        booklibre_core::model::SourceCarte::Photos => json!("photos"),
        booklibre_core::model::SourceCarte::Voyage { debut, fin } => {
            json!({"voyage": {"first_step": debut + 1, "last_step": fin}})
        }
    };
    let lieux: Vec<Value> = infos
        .lieux
        .iter()
        .map(|l| {
            let g = r.lieux.get(&l.id).cloned().unwrap_or_default();
            let cote = COTES.iter().find(|(_, c)| Some(*c) == g.cote);
            json!({
                "id": l.id,
                "name": l.renomme.as_deref().unwrap_or(&l.nom),
                "geonames_name": l.nom,
                "photos": l.photos,
                "hidden": l.masque,
                "added": l.ajoute,
                "lat": l.lat,
                "lon": l.lon,
                "moved": g.position.is_some(),
                "shape": g.forme.map_or(json!("map"), |f| json!(f)),
                "color": g.couleur.as_deref().unwrap_or("map"),
                "size_mm": g.taille_mm,
                "note": g.note,
                "label_side": cote.map_or("auto", |c| c.0),
            })
        })
        .collect();
    Ok(json!({
        "source": source,
        "settings": {
            "palette": r.palette,
            "pin_shape": r.forme,
            "pin_size_mm": r.taille_mm,
            "pin_color": r.couleur_epingle.as_deref().unwrap_or("palette"),
            "names": r.noms,
            "link": match r.relier { Some(true) => "yes", Some(false) => "no", None => "auto" },
            "framing": r.cadrage.map(|c| json!({"lat": c.lat, "lon": c.lon, "half_km": c.demi_km})),
            "title": r.titre,
            "subtitle": r.sous_titre,
            "frame": r.cadre,
            "scale": r.echelle,
            "route": {
                "curved": r.trajet.courbe,
                "dashed": match r.trajet.pointille { Some(true) => "yes", Some(false) => "no", None => "auto" },
                "color": r.trajet.couleur.as_deref().unwrap_or("pins"),
                "width_mm": r.trajet.epaisseur_mm,
            },
            "background": match r.fond {
                booklibre_core::carte::FondDeCarte::Embarque => "simple",
                booklibre_core::carte::FondDeCarte::Detaille => "detailed",
            },
            "relief": r.relief,
            "roads": r.routes,
            "towns": r.villes,
            "peaks": r.sommets,
            "names_language": r.langue_fond,
        },
        "drawn_framing": infos.cadrage.map(|c| json!({"lat": c.lat, "lon": c.lon, "half_km": c.demi_km})),
        "empty_reason": infos.raison,
        "places": lieux,
    }))
}

/// `read_map` : lecture seule.
pub fn lire_carte(album: &Album, a: &ReadMap) -> Result<Value, Erreur> {
    let i = planche_d(album, "spread", a.spread)?;
    let k = objet_d(album, i, a.object)?;
    lire_carte_de(album, i, k)
}
