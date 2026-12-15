# The Booklibre MCP server

`booklibre-mcp` lets an AI assistant (Claude Code, Claude Desktop, Cursor, or any
[Model Context Protocol](https://modelcontextprotocol.io) client) read, edit and export a
Booklibre album. It is a small program that speaks MCP over stdio and calls the same engine
as the app and the command line.

It never goes on the network. Ordering a book, getting a quote and publishing a preview stay
with you, in the app.

## Install

From a checkout of this repository, with a Rust toolchain:

```bash
cargo install --path crates/booklibre-mcp
```

This puts `booklibre-mcp` in `~/.cargo/bin`. It is not bundled with the app.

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
      "command": "/Users/you/.cargo/bin/booklibre-mcp",
      "args": ["--racine", "/Users/you/Albums"]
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
  snapshot. A tool that changes nothing writes nothing and says `"changed": false`.
- **History.** `history` lists the snapshots, newest first, each with its time and the tool that
  made the change. `undo` puts the album back as it was before the last write; `redo` brings
  back what `undo` took away; any new write empties the redo stack. The last 20 are kept, in
  `.booklibre-mcp/` inside the album folder (the app ignores it). One `apply_edits` is one step.
- **Errors.** A tool error is JSON: `{"error": {"code": "...", "message": "..."}}`. The code is
  stable (`spread_out_of_range`, `slot_out_of_range`, `object_out_of_range`, `invalid_argument`,
  `invalid_color`, `invalid_size`, `unknown_photo`, `photo_already_in_album`, `unknown_layout`,
  `layout_not_allowed`, `text_page`, `not_a_text_page`, `not_a_text_block`, `glued_page`,
  `no_room`, `target_full`, `target_text`, `source_breaks`, `duplicate`, `spread_locked`,
  `unknown_sticker`, `unknown_ornament`, `unknown_printer_profile`, `album_ambiguous`,
  `album_not_found`, `outside_roots`, `album_open_in_app`, `nothing_to_undo`, `nothing_to_redo`,
  `no_reference`, `no_composition_facts`, ...). The message says which tool or argument to fix and
  the values that are allowed. A failed operation of `apply_edits` adds `operation` (its number)
  and `op` (its name).
- **Warnings** on object tools never refuse: `crosses_fold`, `outside_margin`, `overlaps_photo`,
  `text_overflow`, `word_too_wide`, `stopped_at_fold`, `photos_dropped`.
- **Printer profile.** Tools that need one (`preflight`, `export_pdf`, and the `printer` argument
  of the object tools, which decides whether the left page of spread 1 is glued inside the
  cover) default to `cloudprinter`, like the preflight.
- **The PDF is the reference.** `view_spread` is a mockup; `export_pdf` writes the book.

## Tools (49)

### Reading

| Tool | What it returns |
| --- | --- |
| `list_albums` | The albums in the roots: `folder`, `path`, title, format, spreads, date of the first and last photo, last modification. |
| `read_album` | One album at a glance: format, theme, fonts, dates, chapters, a line per spread (layout, photo count, edited, locked), cover, half-title, colophon, page backgrounds. |
| `read_spread` | One spread: `slots` (photo, crop, caption, adjustments, `box`), `free_objects` (numbered, with kind, `box`, angle, text), chapter title, page text, backgrounds, `sheet` geometry, the raw `scene`. |
| `view_spread` | A PNG mockup of a spread, about 1600 px wide (see Limits). |
| `preflight` | The preflight against a printer profile (`cloudprinter` by default; `prodigi`, `lulu`, `generique`): `defects` with `rule`, `blocking`, `spread`, `slot`, `cause`, `remedy`. |
| `list_reserve` | The photos the album does not show, with the reason (left out by the composition, or `removed_by_hand`); with `spread`, the reserve ranked for that spread. |
| `list_layouts` | What `change_layout` accepts for a spread: by default layouts with as many cells as photos, best fit first (`betrayal` 0 is perfect); `include_smaller` adds the ones that drop photos. |
| `list_decor` | The stickers and ornaments `add_sticker` and `add_ornament` take, with their themes. |
| `history` | The undo and redo stacks. |

### Creating

| Tool | What it changes on disk |
| --- | --- |
| `compose_album` | Creates a new album folder in a root, from a folder of photos. Never writes over an album. |
| `recompose_album` | Rewrites `album.json` from the photos, optionally at another format or pace. Spreads edited or locked by hand are kept. |
| `set_theme` | Rewrites `album.json` and copies the theme's fonts next to it. Does not recompose. |
| `export_pdf` | Writes `album-print.pdf` (and `album-cover.pdf` when the printer takes two files) and `export.json`, at 300 dpi from the original photos; returns path, bytes, SHA-256 and page count of each file, the duration, and the preflight of those files. |

### Editing (each rewrites `album.json`)

| Family | Tools |
| --- | --- |
| Photos | `remove_photo`, `add_photo`, `move_photo`, `swap_photos`, `place_photo`, `rescue_photo`, `fill_empty_slots` |
| Look of a photo | `change_layout`, `set_crop`, `set_adjustments` |
| Words | `set_photo_caption`, `set_chapter_title`, `set_page_text`, `date_captions`, `rename_album` |
| Spreads | `move_spread`, `duplicate_spread`, `insert_spread`, `remove_spread`, `lock_spread`, `restore_spread` |
| Cover and pages | `set_cover`, `set_background` (page, all pages or cover), `set_half_title`, `set_colophon` |
| Free objects | `add_text_block`, `add_ornament`, `add_sticker`, `update_object`, `nudge_object`, `duplicate_object`, `copy_object_to_spread`, `remove_object` |
| Batch and history | `apply_edits`, `undo`, `redo` |

Guard rails worth knowing:

- `change_layout` only accepts the layouts of `list_layouts` for that spread. A layout with no
  photo cell (`vide`, `texte`, `garde`, `colophon`) would erase the photos and is refused
  (`layout_not_allowed`); blank and text pages have their own tools. A layout with fewer cells
  drops the trailing photos to the reserve, and says which.
- `rescue_photo` never lands on a text page and never on spread 1; asking for a text page as
  `near_spread` is `text_page`.
- `update_object` refuses a non-positive or non-finite size (`invalid_size`) but never a
  position: crossing the fold or the margin comes back as warnings.
- `set_crop` and `set_adjustments` refuse out-of-range values (focal 0 to 1, zoom 1 to 4,
  exposure and contrast -1 to 1) instead of clamping them silently.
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

Not batchable (they write files besides `album.json`, or are not edits): `compose_album`,
`recompose_album`, `set_theme`, `export_pdf`, `undo`, `redo`.

## Examples

A free text block, placed exactly, then pushed 5 mm down and warned if it touches the fold:

```json
{"tool": "add_text_block", "album": "corse", "spread": 4, "text": "Bastia", "x": 20, "y": 30, "w": 60, "h": 25, "align": "center"}
{"tool": "nudge_object", "album": "corse", "spread": 4, "object": 1, "dx": 0, "dy": 5}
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

## Limits

- **`view_spread` is a mockup.** Photos are drawn from their thumbnails at their crop,
  without colour adjustments. Texts, ornaments and stickers are numbered colour blocks: no
  font is rendered. The trim is a dotted frame, the fold a dotted line. The PDF is the
  reference: export it to see the book.
- **An album open in the app cannot be written.** The app marks the album it has open
  (`.booklibre-ouvert` in its folder) and the server refuses every write while that app is
  running: the app writes the album on its own a second after each change, and would silently
  overwrite the server's work. Close the album in the app (File → Close album), or work on a
  copy. Reading is always allowed. A mark left by an app that crashed is ignored.
- **Not covered, on purpose.** Ordering, quotes, the published preview, the relay and the
  import from Apple Photos: money, publication and the network stay with you, in the app.
- **Not covered yet.** The back-cover photo and its position, and the font of a single text
  block; the preflight's `cause` and `remedy` sentences are the engine's French (the keys, and
  the same sentences as codes and values in `message_codes`, are English).
