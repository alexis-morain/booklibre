# The Booklibre MCP server

`booklibre-mcp` lets an AI assistant (Claude Code, Claude Desktop, Cursor, or any
[Model Context Protocol](https://modelcontextprotocol.io) client) read, edit and export a
Booklibre album. It is a small program that speaks MCP over stdio and calls the same engine
as the app and the command line.

It never goes on the network. Ordering a book, getting a quote and publishing a preview stay
with you, in the app.

## Install

**The app is the server** (macOS and Windows downloads, and the Mac App Store edition).
Started with `--mcp`, Booklibre opens no window and serves MCP over stdio until its input
closes:

- macOS: command `/Applications/Booklibre.app/Contents/MacOS/booklibre-app`, args `["--mcp"]`
- Windows: Booklibre's executable in its install folder, args `["--mcp"]`

Booklibre never starts it: your AI does.

Or from a checkout of this repository, with a Rust toolchain:

```bash
cargo install --path crates/booklibre-mcp
```

This puts `booklibre-mcp` in `~/.cargo/bin`.

## Where it may read and write

The server works inside **roots**, folders you give it:

```bash
booklibre-mcp --racine ~/Albums --racine ~/Desktop/copie-album
```

A root is an album folder, or a folder of album folders. Everything outside the roots is
refused, symbolic links resolved first. Without `--racine`, the roots are the folders where
the Booklibre app keeps its albums (`~/Library/Application Support/fr.morain.colophon/albums`
on macOS, and the App Store edition's container; `%APPDATA%\fr.morain.colophon\albums` on
Windows; `~/.local/share/fr.morain.colophon/albums` on Linux).

The one exception: `compose_album` reads a folder of photos anywhere. It never writes there.

Name an album by its **folder name** (`corse`, as `list_albums` gives it) or by its absolute
path, in every tool. A name that matches two albums in the roots is refused
(`album_ambiguous`, with the paths): give the path.

`--root` is accepted as a synonym of `--racine`.

### The Mac App Store edition

Started with `--mcp`, the App Store edition runs under the **same sandbox as its window**:
same signed executable, so same container and same entitlements, nothing more. What that
means for your AI:

- The roots are the app's own album folder, in its container. `--racine` cannot reach
  anything outside it.
- An album's photos are read through the access you gave the app when you chose its folder
  (a security-scoped bookmark, `root.bookmark`). If that access is gone (the folder moved or
  was deleted), the tools that need the photos say `photos_unreachable`: open the album once
  in Booklibre, then ask again.
- `compose_album` reads a photo folder only if you chose it in the app before (an album
  already made from it) or if it sits in your Pictures folder. Any other folder is refused
  with `folder_not_opened`: make an album from it in Booklibre first (New album). The server
  never asks for access itself; only you give it, in the app.
- `export_pdf` writes inside the album folder, in the container. To save a PDF elsewhere, use
  Send in the app.
- With the album open in the app, edits go through the app as in the other editions (you see
  them happen, ⌘Z undoes them): both run in the same container, which holds the local socket.
- The server never starts the app, and nothing goes over the network.

## Claude Code

```bash
claude mcp add booklibre -- booklibre-mcp --racine ~/Albums
```

## Claude Desktop

In `claude_desktop_config.json` (Settings → Developer → Edit Config):

```json
{
  "mcpServers": {
    "booklibre": {
      "command": "/Applications/Booklibre.app/Contents/MacOS/booklibre-app",
      "args": ["--mcp", "--racine", "/Users/you/Albums"]
    }
  }
}
```

Give the full path to the binary: Claude Desktop does not read your shell's `PATH`.

## Conventions

These hold for every tool and are the only place they are written down.

- **Numbering.** Spreads, slots (the photo cells of a spread) and free objects are numbered
  **from 1**, in the order `read_album` and `read_spread` list them. Numbers are the ones that
  are true *now*: after `insert_spread` or `remove_spread` the following spreads change number.
- **Coordinates.** Millimetres, origin at the **top-left of the spread sheet** (the two pages
  plus the bleed), `x` to the right, `y` downwards, exactly the frame of the `view_spread`
  image. A box is its top-left corner `(x, y)` plus `w` and `h`. An angle is in degrees,
  counter-clockwise as you see it, around the centre of the box. The fold is the vertical
  line `x = sheet.w / 2`. `read_spread` gives `sheet` (size, bleed, fold, the content box of
  each page) in this frame. The engine's own frame (origin bottom-left) is converted at the
  server's edge: you never see it.
- **Keys** are English everywhere, the preflight included.
- **Writes.** Every write tool rewrites `album.json` (never the photos), after saving a
  snapshot. A tool that changes nothing writes nothing and says `"changed": false`. A tool that
  fails writes nothing at all, not even a schema migration: an album saved by an older version is
  migrated in memory and written only by a write that succeeds, which then says
  `"migrated_from_schema": 3` (the old schema). **Writes to one album run one at a time**, inside
  one server (a lock per album) and between servers (the file `.booklibre-mcp/lock`): ten parallel
  calls are ten steps, in some order, never a lost "ok". `export_pdf` **holds that lock for the whole
  export**, so the interior, the cover and `export.json` all come from the one `album.json` it read
  (the engine renders from disk, one file after the other): writes sent meanwhile wait for the export
  (up to 120 s, then `album_busy`), reads never wait. `export.json` carries the fingerprint of that
  state for both files.
- **Dry run.** Every writing tool (the edit tools, `apply_edits`, `set_theme`, `recompose_album`)
  takes `dry_run: true`: the edit is applied in memory and **nothing is written**: no lock, no history
  entry, no font file, no migration. The answer is the usual report (with its `warnings`) plus
  `"dry_run": true`, `"history_id": null`, and a `diff`: `album` (changed album-level fields, each
  `{from, to}`), `spreads_touched` (numbers in the album after the edit), `spreads_removed` (numbers
  before it) and `changes`, one `{spread, field, from, to}` per changed field (paths count list items
  from 1: `slots.1.zoom`; at most 60, then `truncated`). A failing operation fails the same way. An
  album open in the app is tried on what the app shows (nothing is written). `recompose_album` tries on a copy of the
  album's small files in the system temp folder and gives only the summary (no per-field diff).
  `preview: true` (only with `dry_run`; refused otherwise) adds the **real render** of each touched
  spread, drawn from the in-memory state: one PNG per spread after the JSON block, three at most
  (`preview.spreads` names them, `preview.not_rendered` the rest). Nothing is cached or left in the
  album. The cover is not previewed (use `view_cover` after a real write).
- **Values.** A free object's size is 1 mm to twice the sheet, its corner at most one sheet
  outside the spread, `size_pt` 1 to 500, a nudge at most one sheet; otherwise `invalid_value`,
  with the bounds in the message. An angle is any finite number of degrees, stored in -180 to 180.
  A colour is `#rrggbb` or `rrggbb` (six hex digits, either case), or `none` where the tool says so.
- **History.** `history` lists `steps` in time order (the writes made, then the ones undone), and
  names `next_undo` (the write `undo` reverses) and `next_redo` (the one `redo` remakes); `undo` and
  `redo` list the same entries newest first. Each entry has its time and the tool that made the change,
  and **its id is stable**: `history_id` in a write's answer is the id `history` shows, an `undo`
  keeps it on the entry that moves to the redo stack, and `redo` gives back that entry with the id it
  had. An entry whose snapshot file has gone missing (a crash, a manual deletion) is **skipped and
  reported** in `skipped` of the `undo` or `redo` answer, and dropped from the history; when nothing
  usable is left the error is `nothing_to_undo` (or `nothing_to_redo`), never `io_error`. Snapshot
  files are deleted only after the index that stops naming them is saved; leftovers of a killed
  server (`index.json.*.tmp`, unlisted snapshots older than five minutes) are removed when the next
  write takes the lock. `undo` puts the album back as it was before the last write; `redo` brings
  back what `undo` took away; any new write empties the redo stack. The last 20 are kept, in
  `.booklibre-mcp/` inside the album folder (the app ignores it). One `apply_edits` is one step.
- **Errors.** A tool error is JSON: `{"error": {"code": "...", "message": "..."}}`. The code is
  stable (`spread_out_of_range`, `slot_out_of_range`, `object_out_of_range`, `invalid_argument`,
  `invalid_color`, `invalid_size`, `unknown_photo`, `photo_already_in_album`, `unknown_layout`,
  `layout_not_allowed`, `text_page`, `not_a_text_page`, `not_a_text_block`, `glued_page`,
  `no_room`, `target_full`, `target_text`, `source_breaks`, `duplicate`, `spread_locked`,
  `unknown_sticker`, `unknown_ornament`, `unknown_printer_profile`, `render_error`, `album_ambiguous`,
  `album_not_found`, `outside_roots`, `folder_not_opened`, `photos_unreachable`,
  `album_open_in_app`, `app_not_responding`,
  `last_change_by_hand`, `next_redo_by_hand`, `nothing_to_undo`, `nothing_to_redo`,
  `no_reference`, `no_composition_facts`, ...). The message says which tool or argument to fix and
  the values that are allowed. A failed operation of `apply_edits` adds `operation` (its number)
  and `op` (its name).
- **Warnings** never refuse: `crosses_fold`, `outside_margin`, `overlaps_photo`,
  `text_overflow`, `word_too_wide`, `stopped_at_fold`, `photos_dropped` on object tools;
  `low_resolution` (with `effective_ppi` and `min_ppi`, from the preflight's own calculation) on
  `set_cover`, `place_photo`, `add_photo`, `change_layout` and `set_crop`, **only when the gesture
  changed that photo's ppi** (a photo already under the floor at the same ppi is not warned again);
  `place_photo`, `set_crop` and `add_photo` always give a plain `effective_ppi` for the slot they touch; `empty_page` (with
  `page`: `left` or `right`) on `change_layout` when a page is left with no photo, no text and no
  object. `read_spread` gives `effective_ppi` for each slot (null when the original is not on disk).
- **Layout changes.** `add_photo`, `remove_photo` and `place_photo` say `layout_changed: {from, to}`
  when the spread's layout is not the one it had (a quad becoming a trio); nothing when it stays.
- **Choosing a photo.** `list_reserve` with `spread` and `slot` gives each candidate the ppi it would
  print at in that slot (`effective_ppi`, `meets_min_ppi`, the same number `place_photo` then says);
  among candidates of close rank (within 3) one that holds the printer's floor goes first, and
  `original_rank` keeps the rank without that preference. Only the first 24 candidates are measured.
- **Renumbering.** `move_spread`, `insert_spread`, `remove_spread` and `duplicate_spread` return
  `renumbered`: the spreads whose number changed, `[{"from": 3, "to": 2}, ...]`, with `"to": null`
  for a spread that left the album.
- **Printer profile.** Tools that need one (`preflight`, `export_pdf`, and the `printer` argument
  of the object tools, which decides whether the left page of spread 1 is glued inside the
  cover) default to `peecho`, like the preflight.
- **The PDF is the reference.** `view_spread` and `view_cover` show the page rasterised from the PDF the engine writes (the real render); `export_pdf` writes the book itself. `view_spread` with `mode: "mockup"` is a quick sketch.

## Tools (56)

### Reading

| Tool | What it returns |
| --- | --- |
| `list_albums` | The albums in the roots: `folder`, `path`, title, format, spreads, date of the first and last photo, last modification. |
| `read_album` | One album at a glance: format, theme, fonts, dates, chapters, a line per spread (layout, photo count, edited, locked), cover, half-title, colophon, page backgrounds. |
| `read_spread` | One spread: `slots` (photo, crop, caption, adjustments, `box`, and `frame`: the photo's place in its cell as `[x, y, w, h]` fractions from the top-left, `null` when it fills it; read only; `look`: tilt, border and shape set by hand, `null` for the look of the layout), `free_objects` (numbered, with kind, `box`, angle, text), chapter title, page text, backgrounds, `sheet` geometry, the raw `scene`. |
| `view_spread` | A PNG of a spread, 1600 px wide: **the real render** by default (the PDF page, fonts included), `mode: "mockup"` for a quick sketch, `zoom: {x, y, w, h}` (mm, top-left frame) to inspect a detail at high resolution. The answer says which one you got (see Seeing the page). |
| `view_album` | The whole album, or a range (`from`, `to`), as one contact sheet: reduced mockups four to a row, each numbered; 24 spreads per image, `page` picks the next image. Fast; `view_spread` shows the real page. |
| `find_photos` | Photos by shooting date (`date_from`, `date_to`, YYYY-MM-DD), file name, caption or chapter title (filters combine); each hit says `where`: `{spread, slot}` or `{reserve: true}`. |
| `view_cover` | A PNG of the whole cover sheet, flat (back cover, spine, front), as the printer receives it, with `cover_ink_percent`, `front_ink_percent`, `back_ink_percent` and the `cover_nearly_blank` warning. |
| `preflight` | The preflight against a printer profile (`peecho` by default; `prodigi`, `lulu`, `generique`): `defects` with `rule`, `blocking`, `spread`, `slot`, `cause`, `remedy` (in English; the remedies are worded for the app's screens). |
| `list_reserve` | The photos the album does not show, with the reason (left out by the composition, or `removed_by_hand`, read from the thumbnails and from the original composition, so it works without `thumbs.json`); with `spread`, the reserve ranked for that spread. |
| `list_layouts` | What `change_layout` accepts for a spread: by default layouts with as many cells as photos, best fit first (`betrayal` 0 is perfect); `include_smaller` adds the ones that drop photos. Each layout says how many photos it puts on the left and right page (`left_page_photos`, `right_page_photos`, `pages_without_photo`). |
| `list_decor` | The stickers and ornaments `add_sticker` and `add_ornament` take, with their themes. |
| `history` | The steps in time order, `next_undo` and `next_redo`, and the undo and redo stacks. |
| `read_map` | One map: its source (the album's photos, or a range of journey steps), its settings, the framing it draws, its places with their stable `id`, name and photo count (hidden ones included), or `empty_reason`. |

### Creating

| Tool | What it changes on disk |
| --- | --- |
| `compose_album` | Creates a new album folder in a root, from a folder of photos. Never writes over an album. |
| `recompose_album` | Rewrites `album.json` from the photos, optionally at another format or pace. Spreads edited or locked by hand are kept. |
| `set_theme` | Rewrites `album.json` and copies the theme's fonts next to it. Does not recompose. |
| `export_pdf` | Writes `album-print.pdf` (and `album-cover.pdf` when the printer takes two files) and `export.json`, at 300 dpi from the original photos; returns path, bytes, SHA-256 and page count of each file, the duration, `cover_ink_percent`, `front_ink_percent`, `back_ink_percent` (see Seeing the page), `warnings` (`cover_nearly_blank` under 5 %) and the preflight of those files. |

### Editing (each rewrites `album.json`)

| Family | Tools |
| --- | --- |
| Photos | `remove_photo`, `add_photo`, `move_photo`, `swap_photos`, `place_photo`, `rescue_photo`, `fill_empty_slots` |
| Look of a photo | `change_layout`, `set_crop`, `set_photo_look` (tilt, white border, shape), `set_adjustments` |
| Words | `set_photo_caption`, `set_chapter_title`, `set_page_text`, `date_captions`, `rename_album` |
| Spreads | `move_spread`, `duplicate_spread`, `insert_spread`, `remove_spread`, `lock_spread`, `restore_spread` |
| Cover and pages | `set_cover`, `set_background` (page, all pages or cover), `set_half_title`, `set_colophon` |
| Maps | `add_map` (the photos' map, on one whole page, with places of your own if you give some), `set_map` (palette, pins, names, link, framing; places by `id`: hide, rename, move, style, note; places added by town name or position, their order; title, subtitle, frame, scale, route; the detailed background, which only the person can download, in the app) |
| Free objects | `add_text_block`, `add_ornament`, `add_sticker`, `update_object`, `nudge_object`, `duplicate_object`, `copy_object_to_spread`, `remove_object` |
| Batch and history | `apply_edits`, `undo`, `redo` |

Guard rails worth knowing:

- `change_layout` only accepts the layouts of `list_layouts` for that spread. A layout with no
  photo cell (`vide`, `texte`, `garde`, `colophon`) would erase the photos and is refused
  (`layout_not_allowed`); blank and text pages have their own tools. A layout with fewer cells
  drops the trailing photos to the reserve, and says which.
- A **text page** (half-title, colophon, a page written by hand, **empty or not**: template `texte`, `garde`, `colophon`, or any spread with text) takes no photo: `add_photo`, `move_photo` and `rescue_photo` refuse it (`text_page`; the app's editor and the engine's `edition` module apply the same rule). `rescue_photo` skips the text pages around its anchor, never lands on spread 1, and asking for a text page as `near_spread` is `text_page`. A blank page (`vide`) is not a text page: a photo turns it into a solo.
- `set_cover` also sets the back-cover photo (`back_photo`, `back_photo_position`, `back_photo_size`, `back_focal_x`, `back_focal_y`, `back_zoom`) and the size of the back-cover text (`back_font_size_pt`, 6 to 48; 0 gives the automatic size back). Changing only the photo keeps its place and size.
- `update_object` refuses a non-positive or non-finite size (`invalid_size`) but never a
  position: crossing the fold or the margin comes back as warnings.
- `set_crop` and `set_adjustments` refuse out-of-range values (focal 0 to 1, zoom 1 to 4,
  exposure and contrast -1 to 1) instead of clamping them silently.
- `set_adjustments` with `veil` darkens the bottom of the photo in one slot, for light text set over
  it. It belongs to the slot, not to the photo: name it by `spread` and `slot`.
- `set_photo_look` keeps a tilted or bordered photo inside its page, border included, and refuses
  an angle beyond 45 degrees or a border beyond 20 mm. The look belongs to the slot: `swap_photos`
  leaves it where it is, `change_layout` drops it.
- `set_page_text` only edits text pages (`insert_spread` with `kind: "text"`).

## Batches: `apply_edits`

`apply_edits` takes an `album` and `operations`: each one is the arguments of an edit tool
(without `album`) plus `op`, the tool's name. They run **in memory, in order, all or nothing**:
if one fails, nothing is written and the error carries `operation` (1-based) and `op`. One
history snapshot, one report per operation.

```json
{
  "album": "corse",
  "operations": [
    {"op": "swap_photos", "spread": 3, "slot_a": 1, "slot_b": 2},
    {"op": "change_layout", "spread": 3, "layout": "duo_portrait"},
    {"op": "set_chapter_title", "spread": 3, "text": "Calvi"},
    {"op": "add_text_block", "spread": 3, "text": "Le port, 7 h", "x": 20, "y": 180, "w": 60, "h": 12, "size_pt": 11}
  ]
}
```

`apply_edits` takes `dry_run` and `preview` like the single tools. Not batchable (they write files
besides `album.json`, or are not edits): `compose_album`, `recompose_album`, `set_theme`,
`export_pdf`, `undo`, `redo`.

## Examples

A free text block, placed exactly, then pushed 5 mm down and warned if it touches the fold:

```json
{"tool": "add_text_block", "album": "corse", "spread": 4, "text": "Bastia", "x": 20, "y": 30, "w": 60, "h": 25, "align": "center"}
{"tool": "nudge_object", "album": "corse", "spread": 4, "object": 1, "dx": 0, "dy": 5}
```

Looking at the real page, then at a detail (a 60 × 40 mm region, millimetres from the top-left of the
sheet):

```json
{"tool": "view_spread", "album": "corse", "spread": 4}
{"tool": "view_spread", "album": "corse", "spread": 4, "zoom": {"x": 20, "y": 30, "w": 60, "h": 40}}
{"tool": "view_cover", "album": "corse"}
```

Undoing a change of mind:

```json
{"tool": "history", "album": "corse"}
{"tool": "undo", "album": "corse"}
{"tool": "redo", "album": "corse"}
```

## MCP prompt and resource

The server offers the prompt `compose_and_review` (compose from a folder, look at every spread,
fix, preflight, export) and the resource `booklibre://docs/conventions` (this file).

## Seeing the page

`view_spread` and `view_cover` rasterise the PDF page the engine writes, with
[hayro](https://github.com/LaurenzV/hayro) (pure Rust, Apache-2.0 OR MIT): same fonts, backgrounds,
stickers, crops and colour adjustments as the export, and the bleed around the trim. The answer
starts with `REAL RENDER` or `MOCKUP`.

- **What is rendered.** One spread, not the album, as a one-page PDF with the photos downscaled to
  150 dpi (300 dpi when you pass `zoom`). The whole sheet is shown, never cut in two pages, whatever
  the printer's profile. `view_cover` renders the flat cover sheet of the printer profile
  (`peecho` by default), at the engine's 300 dpi, spine included.
- **Cache.** The PDFs are kept in `.booklibre-mcp/cache/` inside the album folder, under the
  fingerprint of `album.json` (the engine's, the one that ignores `version` and `root`) and of the
  server binary (its version and date): an edit or an update
  invalidates them all, so the folder holds one state at a time. The first look at a spread takes a
  fraction of a second to a few seconds (the photos are decoded), a second look a few hundredths.
- **`zoom`** is a region `{x, y, w, h}` in mm, origin at the top-left of the sheet (the frame of
  `read_spread`), clipped to the sheet; the image is 2000 px on its long side and the answer gives
  the millimetres per pixel. `zoom` needs the real render.
- **Fallback.** Without `mode` or `zoom`, if the real render is impossible (an album composed from
  fiches has no photos on the disk, or the photo folder moved), the answer is the mockup and says why.
  With `mode: "pdf"` or `zoom`, the failure is an error (`render_error`).
- **Cover ink.** `view_cover` and `export_pdf` give `cover_ink_percent` (back cover, spine and front
  together), `front_ink_percent` and `back_ink_percent`: the share of each panel's surface, inside
  the trim, that is **not the flat background**, which is the cover's background colour, or plain
  paper when none is set. A full-bleed front photo reads about 100 on the front whichever photo it
  is, so two different photos give the same number: compare the pictures with `view_cover`, not the
  figures; what moves the total is the rest of the cover (the back-cover text, a spine, a framed
  photo). Under 5 % on plain paper they warn `cover_nearly_blank` (no photo, no background colour,
  little text: it would print almost blank); a cover with a chosen background colour never does.
- **Title of the cover.** `set_cover` sets the title's text (and the subtitle). The font, size,
  colour and position of the title are not stored in the album: the engine sets it in the album's
  title font (`set_theme` changes it), so no tool offers them.
- **Contact sheet.** `view_album` draws mockups (thumbnails, no fonts), so it is fast even for a
  long album; one image holds 24 spreads at 400 px wide each.

## Limits

- **The mockup (`mode: "mockup"`) is a sketch.** Photos are drawn from their thumbnails at their
  crop, without colour adjustments. Texts, ornaments and stickers are numbered colour blocks: no
  font is rendered. The trim is a dotted frame, the fold a dotted line.
- **An album open in the app is edited through the app.** The app marks the album it has open
  (`.booklibre-ouvert` in its folder) with the address of a local channel (a Unix socket on macOS,
  a named pipe on Windows; never a network port) and a random token. While that app is running the
  server does not write `album.json`: it reads the album the app shows, applies the edit with the
  same engine, and hands the result to the app, which shows it at once, saves it and keeps it in its
  own history as « AI: … » (⌘Z undoes it). The answer then says `"applied_in_app": true` and has no
  `history_id`. If the person edited the album in between, the app refuses the hand-over and the
  server starts again on the album as it now is: nothing of either is lost. Reads and `view_spread`
  see what the app shows (falling back to the file if the app does not answer). `undo`, `redo` and
  `history` use the app's history (`"in_app": true`); `undo` and `redo` only reverse **your** edits
  (`last_change_by_hand`, `next_redo_by_hand` otherwise). `export_pdf` first asks the app to save.
  `recompose_album` is refused (`album_open_in_app`): it rebuilds the whole book, the person
  recomposes in the app. An app that does not answer within 8 s gives `app_not_responding` and
  nothing is written; an older app without the channel gives `album_open_in_app`. A mark left by an
  app that crashed is ignored. The view tools write only their cache.
- **Not covered, on purpose.** Ordering, quotes, the published preview, the relay and the
  import from Apple Photos: money, publication and the network stay with you, in the app.
- **Not covered yet.** The font of the back-cover text and the font of a single text block (a font
  file copied next to the album: no tool does that). The preflight's `cause` and `remedy` are
  written in English from the engine's codes; a code newer than this build keeps the engine's French.
