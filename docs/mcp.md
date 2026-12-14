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

## Tools

Spreads and slots are numbered from 1. `album` is an absolute path to an album folder, or a
folder name inside a root.

### Reading

| Tool | What it returns |
| --- | --- |
| `list_albums` | The albums in the roots: title, format, number of spreads, last modification. |
| `read_album` | One album: format, theme, fonts, chapters, spreads, photos, captions, schema version. |
| `read_spread` | The scene of a spread: slots, photos and their crop, texts, free objects, backgrounds, in millimetres. |
| `view_spread` | A PNG mockup of a spread, about 1600 px wide (see below). |
| `preflight` | The preflight against a printer profile (`cloudprinter` by default; `prodigi`, `lulu`, `generique`). |
| `list_reserve` | The photos the album does not show, with the reason; or, with `spread`, the reserve ranked for that spread. |
| `compatible_layouts` | The layouts that fit a spread's photos. |

### Writing

| Tool | What it changes on disk |
| --- | --- |
| `compose_album` | Creates a new album folder in a root, from a folder of photos. Never writes over an album. |
| `recompose_album` | Rewrites `album.json` from the photos, optionally at another format or pace. Spreads edited or locked by hand are kept. |
| `fill_empty_slots` | Rewrites `album.json`: empty slots get reserve photos that print well there. |
| `set_title` | Rewrites `album.json`: the title, an untitled cover's title, the half-title. |
| `set_caption` | Rewrites `album.json`: a photo's caption (`slot` given) or a chapter title. |
| `set_theme` | Rewrites `album.json` and copies the theme's fonts next to it. Does not recompose. |
| `set_page_background` | Rewrites `album.json`: the background of a left page, right page or both. |
| `export_pdf` | Writes `album-print.pdf` (and `album-cover.pdf` when the printer takes two files) and `export.json` in the album folder, at 300 dpi from the original photos, then preflights those files. |
| `undo` | Puts back `album.json` as it was before the server's last write to it. |

Every write to `album.json` first copies the current file to
`.booklibre-mcp/avant-<timestamp>.json` in the album folder. The last 20 copies are kept;
`undo` restores the latest and drops it. The app ignores that folder.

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
- **Not yet available**: moving a photo, changing a spread's layout, placing or moving a text
  block, an ornament or a sticker, crop and colour adjustments. These gestures live in the app
  for now.
- **No network.** No ordering, no quote, no published preview, no import from Apple Photos.
