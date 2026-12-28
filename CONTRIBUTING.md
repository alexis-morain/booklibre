# Contributing to Booklibre

Bug reports are worth as much as patches here. The three issue templates tell
you exactly what to paste, and the app's Help menu builds the whole report
for you, one entry per template; outside the app, `booklibre --audit` prints
the numbers it quotes. Read on if you want to change the code.

## Where to start

The issues labelled
[good first issue](https://github.com/alexis-morain/booklibre/issues?q=is%3Aissue+is%3Aopen+label%3A%22good+first+issue%22)
each describe the expected result and the files involved, and none needs to
know the composer: reading TIFF files, exporting spreads as JPEG, dropping a
folder on the welcome screen. Say in the issue that you are taking one, so two
people do not do the same work.

## Build and run

Requirements: a stable Rust toolchain, Node 20 or newer, and the
[Tauri prerequisites](https://tauri.app/start/prerequisites/) for your
platform.

```bash
cargo build --release
```

```bash
./target/release/booklibre ~/Pictures/some-folder -o .albums/test --format carre-21
```

The editor runs from `crates/booklibre-app` with `npm install` then
`npm run tauri dev`.

## The one gate

```bash
./scripts/check.sh
```

It builds, runs the Rust tests, composes the three test sets in every format
and lints them, measures rework, rasterises the PDF back to PNG and checks
420 cells, then runs `tsc` and vitest. It has to be green before and after
your change. If it is red on a fresh clone, that is a bug, please report it.

Two things it needs to be true: `cargo build --release` must have run first,
because the geometry parity test compares against the real binary, and no
other process may be writing into `.albums/`.

## Four traps worth knowing before you touch anything

**The two geometries, and there are two pairs.** Slot geometry exists twice, in
`pdf.rs::slots_for` and in `album.ts::slotsFor`, including the fallback
table, the template list, the anchors and the caption box. The cover sheet
exists twice as well, spine included: `cover.rs::geometry` and
`album.ts::coverSheet`. The Rust side draws the PDF, the TypeScript side draws
the editor, and the PDF is the one that is right. Change one side and you
change the other in the same commit; the parity test will catch you, but only
after you have wasted an hour.

**The linter and the composer share their constants.** The 250 ppi floor, the
1.4 aspect gap, the duplicate thresholds (24 bits of dHash, 8 of pHash, 180
seconds plus colour distance) live in `audit.rs` and are imported by
`layout.rs`. Moving a threshold on one side without the other makes the check
fail, which is the intended behaviour: they are one setting.

**`album.origin.json` is never rewritten.** It is the composer's original
proposal, and `--reprise` measures how much of it a human had to correct.
Recomposing over it would quietly fold manual fixes into the reference and the
measurement would fall to zero on its own.

**The bundled typeface is an asset of the repository, and it ships twice.**
Source Sans 3 lives in `crates/booklibre-core/assets/` with its OFL licence
next to it, embedded in every exported PDF, and again in
`crates/booklibre-app/public/fonts/` for the editor. Substitute one and you
substitute both, and any substitute has to pass the tests in `font.rs`: an
`fsType` that allows embedding, and the full French character set. A font
missing the `œ` glyph compiles perfectly and ruins a book.

## What a good patch looks like

Small, and green. One concern per pull request.

Match the code around you rather than the style you prefer: comment density,
naming, and the habit of explaining *why* rather than *what*. Comments in the
codebase are in English.

If your change alters what the composer produces, say so explicitly and post
the audit numbers before and after, on the three test sets. A layout change
that improves one album and quietly degrades another is the failure mode this
project is built to catch.

New behaviour comes with the measurement that proves it. That usually means a
test, sometimes a new counter in the linter.

## What will get declined

Pixel masks: soft edges, transparency, fades. Patterned or image backgrounds.
Textures, torn paper, drop shadows. Fancy borders and frames. Anything that
retouches the user's pixels.

This line moved twice, on purpose, and it is drawn here so it does not drift.
What is in: typographic ornaments (a fleuron, a rule, a printer's divider);
stickers, as their own thing and under their own name; a flat colour behind a
page; a plain shape in one flat colour; the plain white border of a photo;
and a vector *contour* around a photo (an arch, a circle, a slanted cut, a
letter, the outline of its subject). What those share is that none of them
touches a photograph's pixels, and none is an image. A contour is a clipping
path: the photo goes into the PDF whole, and the path says where its ink
stops, with a hard edge. An ornament and a sticker are vector drawings from a
pack shipped with the application, under CC0 or the public domain only,
because a licence that asks for credit would follow the user's own book. A
sticker may sit on a photo. Nothing crosses the fold: not a sticker, not a
shape, not a contour. A background is one colour, never a texture. The white border is the only frame there is; it
follows the contour when there is one. Stickers, page backgrounds, themes and
the carnet layouts are built; contours and flat shapes are being built. To add
or change one, open an issue first, so it lands in the format the engine reads.

Telemetry, in any form, however anonymous, however opt-in. Accounts, logins, sync. Onboarding carousels, guided tours,
badges, streaks, rating prompts, promotional banners. Any feature that makes a
project captive.

Some of these are good ideas in other products. They are not this one, and
saying no to them is the design.

## What happens on your pull request

- **`check`** runs the gate on macOS, Linux and Windows. All three are
  required.
- **autofix.ci** runs `cargo fmt` on your branch and pushes the result as one
  commit. You do not need to format by hand.
- **A triage bot** labels the areas you touched and the size of the change,
  and flags geometry files.
- **An AI review** (Claude, CodeRabbit) may be requested by the maintainer.
  Its remarks are suggestions; the decision stays with a human.
- If the maintainer labels your pull request `waiting-for-author` and nothing
  moves for 30 days, it gets a reminder, then closes 14 days later. It can be
  reopened at any time.

Leave "Allow edits by maintainers" ticked, so formatting and small fixes can
land on your branch instead of in a comment.

## Reporting a problem instead

Three issue templates: a bug, a bad spread, a bad crop. Each one asks for the
album's diagnostic block, which `booklibre --audit` prints today and which the
app will one day paste for you, because a report with the album's counters in
it is a report someone can act on, and a free-form form produces "it does not
work".

Suggestions and questions go to Discussions.

## Licence

GPL-3.0-or-later. By contributing you agree your contribution is licensed
under it. Keep the header on files you create. You also grant, for your
contribution, the additional permission written in
[LICENSE-APPSTORE.md](LICENSE-APPSTORE.md), so that Booklibre can keep being
distributed through the App Store, on every Apple platform.
