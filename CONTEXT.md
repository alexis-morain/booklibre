# Booklibre

The words this codebase uses for the things it manipulates. One meaning, one
term, listed once. Code, comments and issue templates use these; a synonym in
a diff is a bug report waiting to happen.

This is a glossary, not a specification. What the project is building lives in
the README; what it decided and why lives in `docs/adr/`.

**Booklibre**:
The software. It was called Colophon until 1.0.1; the code was renamed in N-s2
(crates, modules, `BOOKLIBRE_*` variables). Only the bundle identifier, the
import folder, the ornament pack and a few stored keys keep the old name on
purpose. The software is Booklibre, and *colophon* is only ever the last page
of the book.
_Avoid_: Colophon, for the software.

## The book

**Spread**:
Two facing pages, the unit Booklibre composes. Never a single page: no image
crosses the fold, and everything from `album.json` to the editor to the linter
reasons on spreads. Whether the exported PDF carries them whole or cut in two
is the printer's business, and only the export's — see **Imposition**.
_Avoid_: page, double page

**Imposition**:
The arrangement of a composed interior into the pages of the delivered PDF,
decided by the printer profile and nowhere else. A supplier who imposes our
spreads gets them whole; one who binds one PDF page as one page of the book
gets each spread cut at the fold, its photographs bled the fold's width past
it, the first spread's recto alone at the head — a half-title belongs on page
one — and a blank verso closing the block. It changes the file, never the book:
the same album, the same page count, the same ink.
_Avoid_: pagination, page order, layout, découpe

**Sheet**:
The piece of paper that turns. Its front is the right page of spread *n*, its
back the left page of spread *n + 1*: one sheet, two spreads, and no image on
either face is cut by the movement. A sheet is not a spread and never stands
in for the word; the cover is a sheet of its own, flat, with the spine down
the middle.
_Avoid_: leaf, folio, page

**Turn**:
One sheet going from flat on one side of the fold to flat on the other.
Started by its corner or by the keyboard, reversible for as long as the finger
is down, and replaced by an instant change for a reader who asked for less
movement.
_Avoid_: flip, page transition, animation

**Cell**:
One rectangle of a spread that holds one photo. A template lays out cells; a
slot fills one.
_Avoid_: frame, box, placeholder

**Slot**:
The photo assigned to a cell, with its framing: a focal, a manual zoom and a
source path. Stored in `album.json`; the cell it lands in is derived.
_Avoid_: image, picture, photo entry

**Focal**:
The point of a photograph a slot is framed on, as a fraction of its width and
its height. A property of the photograph and not of the cell, which is what
lets a crop survive a change of format: the window centres on the focal, and
only the image borders may move it off centre.

Before `album.json` schema 2 the same field held a fraction of the leftover
room inside the cell. That is cell-dependent, so the same number showed a
different part of the photo as soon as the format changed — a bascule
destroyed hand-set framing in silence. An album is converted once, on open,
and stamped; the conversion needs only the two aspect ratios and the zoom.
_Avoid_: offset, crop position, centre of interest

**Template**:
The named parameters that place a spread's cells: what covers each page, how
slot indices run across the two, and the signed caption height. Sole authority
over every rectangle it generates.
_Avoid_: layout, grid, arrangement

**Trim**:
The finished page, the piece the guillotine leaves. Anything that must survive
the cut is measured from here, never from the media edge.
_Avoid_: page size, final size

**Réglage**:
The non-destructive adjustment of one photograph — exposure, contrast, black
and white — stored in `album.json` (`Album::reglages`, keyed by source),
applied where pixels are resolved (screen and export), never an octet on the
original. A property of the photograph, not of the cell: never in `Slot`,
never posing `edited`, invisible to `--reprise` by construction. The
transform is defined once, in `core::reglage`, and it is the CSS filter
formula; `reglage.ts` is its port, held by the LUT parity fixture.
_Avoid_: retouche (already drifting in comments as « any edit »), filtre,
correction

**Bascule**:
Carrying a composed album into another trim. Not a recomposition: every
spread, its order, its photographs and their framing come across untouched.
The template of a spread whose photos would betray their new cells is
replaced, and free objects follow the page. It reads no pixel — the photo sizes come from the relevé, or from
the originals' headers — and writes nothing until the editor's own save, so
⌘Z undoes a change of format like any other edit.
_Avoid_: resize, convert, reflow, re-layout

**Recomposition**:
Running the Composer again on an album already composed, from its photo
folder: every spread a hand edited or locked passes through untouched, and the
rest is laid out anew. It may change the trim and the pace; a new trim sends
the kept spreads through the bascule first, so they fold their templates
rather than lose a photograph (`core::recomposition`). It resets the undo
history, which a bascule does not.
_Avoid_: rebuild, regenerate, re-layout

**Aptitude**:
Whether a template can carry given photographs on a given geometry: it holds
all of them, and none betrays its cell past `audit::ASPECT_BETRAYAL`. One
rule, in `gabarit::apte`; the picker, the keyboard cycle and the bascule read
it and none of them rewrites it.
_Avoid_: fit, compatibility, suitability

**Repli**:
The template a spread falls back to when its own stops being apt, always of
the same capacity so no photograph is dropped. When nothing of that capacity
is apt the spread keeps what it has and the bilan names it: a betrayed cell is
visible and one click from being changed, a lost photograph is neither.
_Avoid_: fallback, downgrade, substitution

**Disposition**:
What one entry of the template picker is: how many cells each page of a spread
carries and in how many rows, the caption band and the cell shapes folded
away. Several templates share one — 171 compatible templates on a four-photo
spread are at most 23 dispositions — and the one actually applied is whichever
of them these photographs fit best, by `gabarit::trahison`. The engine knows
nothing of it: it is how the interface makes a catalogue of 209 families
readable. It has no side, the picker flipping it onto the right page from the
spread's parity.
_Avoid_: layout, arrangement, shape, grid

**Spécimen**:
A face's own name, and a line of text, drawn in that face, so a typeface is
seen before it is chosen. The bytes are the ones the emitter would embed —
`police_apercu`, the same extraction as choosing it, writing nothing beside
the album — registered under a family internal to the application: the screen
never names an installed font.
_Avoid_: preview, sample, specimen sheet

**Face**:
One named design inside a font file. `Helvetica.ttc` is a file and carries
several faces; each has its own name, its own metrics, and its own right to
enter a PDF, which the licence bits grant or refuse. The engine addresses a
face by path and index, and reads faces rather than files. A face can be
pulled out of its file as a font file of its own — one face, the tables a PDF
asks for, no glyph touched — which is what lets one that lives in a collection
be embedded at all. The album's own travels inside every PDF it exports.
Reading a face and setting type in it are two different needs: the reader lets
the file go, and a face **opened for writing** keeps it, because every line
asks the character map for glyphs and the file itself goes into the PDF. That
one path both measures and draws, so what an editor shows and what a printer
receives cannot drift apart.
_Avoid_: font, typeface, family, style

**Mention**:
The words the machine writes under a photo: its date, its place, or both, as
the album's setting asks (`album.legendes`). Derived from the photograph and
never typed: a trusted capture date, a town the gazetteer names within reach,
otherwise nothing — a mention is never invented. Stored on the cell
(`Slot::mention`), apart from the caption a hand typed, and printed after it on
the same line; a cell with no room under it (a full-bleed bottom) prints none.
_Avoid_: auto-caption, automatic caption, date caption

**The album's face**:
The one face a book is set in, whatever else the machine carries: captions,
chapter titles, half-title, colophon, cover and spine. It is a property of the
album, never of an object on a page (a block that wants another face carries
its own, below), and it is recorded in `album.json` by the
name of the file **copied beside it** — so a folder carried to another machine
opens and prints the same, and nothing ever looks a face up by name on the
machine that opens it. Absent means the face the engine ships. Changing it
recomposes nothing: same spreads, same photographs, same crops, and only the
line breaks follow the new set widths.
_Avoid_: the album font, the chosen font, embedded font

**A block's face**:
A face one free text block is set in instead of the album's, copied beside
`album.json` like it, under a name of a closed grammar
(`objet-<postscript>.ttf|otf`) so the file cannot be a path. Bold and italic
are faces of their own, never a simulation: a block is bold because its face
says so in its own tables. Two blocks in one face share one file, and a save
removes the files no block names any more. Gone from the folder, the block
prints in the album's face and never fails an export.
_Avoid_: object font, custom font, bold flag


**Bleed**:
The margin of print beyond the trim, cut away in binding. Photos bleed on
purpose; text never does, and neither does an object placed by hand. A spread
has three bled edges and not four: the fold is the middle of the ink, not an
edge, and it only becomes one for a printer who cuts the block page by page.
_Avoid_: overprint, margin

**Fond**:
The colour of the cover card under the photograph and the type: one flat fill
of the whole flat sheet, bleed and spine included, because the front,
the spine and the back are one piece of card. Absent means paper white. It is
`cover.fond` in `album.json`, a `#rrggbb`, and the type that sits on it takes
whichever ink reads there.
_Avoid_: background, couleur de couverture, teinte (a teinte is one of the five
colours proposed from the cover photograph, not the chosen fond)

**Fond de page**:
The colour of one page of a spread: a flat fill of that page, bleed included,
under everything the template produces. Never a pattern, a texture or an
image, so nothing about it crosses the fold. Absent means paper white. The
cover has its own, the **fond**; the two are different fields and different
words. Not in the code yet.
_Avoid_: background, page colour, wallpaper

**Thème**:
A named set of choices — typeface, fonds and their inks, margins, caption
style, the ornaments and stickers offered first, the default rhythm — that
the album copies into the fields it already has when the theme is applied.
`album.json` keeps only the theme's name, for the screen: an album made with
a theme prints the same in a build that knows no themes. A spread touched by
hand keeps its own choices when the theme changes. In the engine and the
TypeScript port since T-s1 (no screen yet; margins and caption style wait for
the album to have a field for them).
_Avoid_: template (a template is a spread layout), style, skin, preset

**Quatrième**:
The back cover: its text (`back_text`), set in its own face and size when it
was given them, and at most one **framed photo** — a square set inside the
page, never at the bleed, at one of three positions and three sizes, cropped
like a cell. The text takes the band the frame leaves. In the code, `back_*`.
_Avoid_: dos (the dos is the spine), back page, verso

**Media box**:
The whole printed surface of a spread: two trimmed pages plus bleed all round.
The rectangle the PDF declares, and the frame every geometry is expressed in.
_Avoid_: canvas, sheet, page box

**Spread geometry**:
The media box of one spread plus the margins and gutter the engine derived
from it. `pdf::geometry` computes it; the editor reads the same numbers from
the geometry dump and declares none of its own.
_Avoid_: canvas, dimensions

## The scene

**Scene**:
Everything visible on one spread, as objects, derived from a spread and its
geometry by a single function. Not stored: a scene is what a template plus
its slots mean, computed the same way for every renderer.
_Avoid_: scene graph, display list, render tree

**Object**:
One visible element of a scene — a photo in its cell, a caption, a text block,
a free object. It carries a rectangle, an angle, a depth, a reading rank and a
role, and nothing else: **an angle around the rectangle's centre, never a
matrix**. Everything a template produces is upright, and an upright object's
corners are its rectangle's own numbers, to the bit.
_Avoid_: item, element, node

**Angle**:
Degrees, counter-clockwise, around an object's centre, in the engine's frame.
Stored on a free object and carried unchanged into the scene, so both sides
compare the same number; a screen's y runs the other way, and the sign is
flipped in exactly one place (`scene.ts::angleEcran`).
_Avoid_: rotation matrix, transform, orientation

**Depth**:
Where an object sits in the paint order, back to front. It is the object's
index in the scene, not a field: object *n* prints over object *n − 1*.
_Avoid_: z, layer, stacking order

**Reading rank**:
Where an object comes in the order a person reads the spread, which is not the
depth. Derived from the template's own slot order, which already declares it.
_Avoid_: tab index, focus order

**Anchor**:
Where a set line sits: its baseline. A text object is placed by its anchor and
covers its ink; neither derives from the other.
_Avoid_: position, origin

**Ink**:
The rectangle a set text actually covers, measured in the embedded face.
Distinct from the placement proxy the geometry dump reserves, which has no
album to measure and so must assume a caption of unknown length.
_Avoid_: bounds, text box

**Role**:
What an object is, as a code the engine emits and the interface translates:
`photo`, `photo_caption`, `chapter_caption`, `text`, never a rendered
sentence. Strings born in the engine stay in one language; codes do not.
_Avoid_: kind, label, type name

**Derived object**:
An object a template generates, and which therefore never appears in
`album.json`. Writing one down would create a second source of truth for a
rectangle the template already owns.

**Free object**:
An object no template can generate, placed by hand, which is why it is stored —
the first thing `album.json` has ever held beyond a template and its slots. It
carries its box, its angle and what fills it; its order in the spread's list is
its depth, and it sits above everything the template produced. Three of them
exist: free text, an ornament, and a map; a sticker will be the fourth.
_Avoid_: custom element, overlay, layer (and sticker, which is one kind of
free object, not the name of them all)

**Ornament**:
A vector drawing taken from a pack shipped with the application, designated by
its pack and its identifier — never by a file path, and never carrying its own
paths into `album.json`. A fleuron, a rule, a divider: the vocabulary of
typography, not of clip art, and the word « clipart » does not belong to this
project. Its box keeps its drawing's aspect ratio, which is what makes the box
its ink. One ink, `Objet::couleur`.
_Avoid_: clipart, sticker (a sticker is something else), decoration, graphic,
asset

**Sticker**:
A drawing in colour taken from a pack shipped with the application — a heart,
a balloon, a shell, a suitcase — designated, like an ornament, by its pack and
its identifier, and like it a vector drawing whose box keeps its aspect ratio.
It is not an ornament: an ornament belongs to typography and takes one ink;
a sticker belongs to the occasion, carries its own colours, one per path, and
may sit on a photo, counted by the linter, never across the fold. CC0 or the
public domain only. Not in the code yet.
_Avoid_: clipart, emoji, ornament, decoration, graphic

**Carnet**:
A family of spread layouts in the scrapbook manner: two to four photos (the
layout bench kept none of six), each tilted by a few degrees with a plain
white border, never at the bleed and never across the fold, so a carnet cell
is never trimmed. The Composer chooses it only when a theme asks for it or the
user picks it in the layout picker, where it is named « Carnet » in French and
"Scrapbook" in English (the label the interface shows; the domain word stays
*carnet*). The white border is the only frame the project has.
_Avoid_: scrapbook mode, collage, free layout

**Habit**:
What one photo wears on its page: an angle, a white border and a contour, each
optional. It lives in the slot, beside the place a hand gave the photo, and
changes neither the template nor the photograph. On a carnet cell it replaces
the angle and the border read in the layout's name. It belongs to the place,
as the frame does: swapping two photos leaves it where it is, except a contour
cut from the subject, which belongs to its photograph. No habit, and the PDF
is the same to the byte. Not in the code yet.
_Avoid_: style, effect, frame, decoration, skin

**Contour**:
The closed vector path that says where a photo's ink stops: an arch, a circle,
a slanted cut, nine tiles, a letter. It is stored by its name, never as a list
of points, except the outline of a subject, which only that photograph has. A
contour is a clipping path with a hard edge: the photo is placed whole, no
pixel is changed, and resolution is still judged on the whole window. It never
crosses the fold. Not in the code yet.
_Avoid_: mask, crop (the crop is the window, chosen by the focal and the
zoom), cutout, clip, shape

**Transformer**:
Giving one page a habit in one gesture: the photos keep their page, their
captions and the objects a hand placed; what changes is each photo's place and
habit, the fond de page, and a few added objects, marked as such so the next
variant replaces them and "make the page plain" removes them. A marked object
that a hand then edits loses its mark. Variants come from rules and a seed, so
the same page gives the same variants on every machine. It is a command on a
page, never something the Composer does on its own. The interface says
« Transformer cette page ». Not in the code yet.
_Avoid_: recompose (that is the Composer, on the whole album), restyle, magic,
generate, theme

## The measures

**Composer**:
The pass that turns curated photos into spreads: it chooses templates, assigns
photos to cells, and paces the book. It proposes; every decision it makes can
be overridden by hand.
_Avoid_: layout engine, generator

**Linter**:
The audit that counts a composed album's defects against written thresholds,
and fails when one is crossed. It judges the machine's work, not the file's
validity.
_Avoid_: validator, checker

**Preflight**:
The gate between a composed album and a print order, read against one printer
profile. It reads the album, and it reads the files the export left beside it:
a sheet rendered for another supplier is the one mistake nobody catches after
the press, so a PDF whose geometry is not this profile's blocks — while one
that is not there at all says nothing at all. Geometry is not the whole of it:
a file can be right in every dimension and still carry yesterday's captions,
which is what the manifest is for. A blocking defect stops the export; the line between the two is the
same one the editor draws — what the guillotine cuts through or the binding
splits blocks, and what a supplier would merely rather see further from the
edge warns. The three safe zones on file differ by a factor of two, which is
why the second kind cannot refuse anything.
_Avoid_: prepress check, validation

**Manifest**:
What the exports of one album folder wrote, listed in `export.json` beside
the files it describes: one entry per delivered file, naming the printer
profile it was rendered for, the fingerprint of the album at the time, its
size and its date. The command line writes it beside `album.json`; the
application writes it in the prepared folder, beside the two PDFs, with the
same function. It only ever adds precision: a file it says nothing about is
not suspect for that.
_Avoid_: manifeste (French in a diff), receipt, index, ledger

**Prepared folder**:
The folder « Préparer » writes for a two-file supplier, away from the album:
the interior, the cover, their manifest and `fiche.txt`, the sheet to copy
into the order, sizes and checksums included. The preflight is read again on
these files, never on whatever lies beside `album.json`.
_Avoid_: export folder, bundle, package, dossier prêt (French in a diff)

**Fingerprint**:
Sixteen bytes that differ between two albums that would print differently, and
match between two spellings of the same one. Every field enters but `version`,
the schema stamp a migration moves without the book moving, `root`, where
the photographs live rather than what the book shows, and the album's
identity and photo hashes, which name the album and its photographs rather
than what prints. The preflight never hashes the photographs: it would cost
95 MB at every run to catch a rare case.
_Avoid_: hash, checksum, digest, signature

**Album identity**:
`album_id`, a UUID v4 drawn by the engine at the album's first write (schema
7) and never changed after. It names the album wherever its folder goes, and
keys what a machine knows about it locally (`lieu.json`).
_Avoid_: album key, uuid, guid

**Photo hash**:
The SHA-256 of one photograph's bytes, recorded in `album.json` under
`photos`, keyed by `src`, for every photo the album cites (placed, cover, back
cover, reserve). It recognises a photograph by what it is rather than where it
lies: resolution finds a moved folder by it, and a photo rewritten outside
Booklibre is told apart by it. Required when the album is written, optional
when it is read: a missing or broken one warns and is recomputed, never
refuses. `empreintes.json` caches them by size and date, and is disposable.
_Avoid_: fingerprint (that is the album's), checksum, digest

**Photo root**:
The folder the photographs of an album live in, **on this machine**. Never
written in `album.json` since schema 7: `lieu.json`, beside it and never
synchronised, holds it with the album identity. Found at opening by
resolution, and held in memory as `Album::root` only.
_Avoid_: root (in prose), photo folder path, source dir

**Resolution**:
How an album finds its photo root: the one `lieu.json` names (or the `root` of
an album older than schema 7, or the sandbox bookmark), kept on the names of
its photos; else the album folder, its three parents and their direct
subfolders, kept only on photo hashes; else nothing, the photos are said
missing and the person may pick the folder again, judged by hash, never by
name. One function, `booklibre_core::portable::resoudre`; every reader goes
through `portable::lire`.
_Avoid_: lookup, relink, locate

**Reprise**:
The share of the composer's proposal a human had to correct by hand, measured
as a content diff against `album.origin.json`. The number the GO/NO-GO
milestone hangs on.
_Avoid_: rework rate, edit distance

**Sidecar**:
A file another program wrote next to a photograph and named after it, read
where the photo's own metadata is silent: the `.xmp` of a cataloguing app
(rating), the `.json` of a Google Takeout (capture date, GPS). Found by a
closed list of spellings, never by listing the folder. A sidecar is always
someone else's; what Booklibre writes about a photo is a fiche.
_Avoid_: companion file, metadata file

**Preview**:
The JPEG a camera renders and stores inside its RAW file, next to the sensor
data: the camera's own colours and exposure, at the sensor's size on many
bodies and smaller on some. Everything before the print reads it, and the
print does too whenever it holds the resolution floor for its cell; the
sensor is decoded — the platform's rendering, not the camera's — only when
the preview falls short. Resolution is always judged on the sensor.
_Avoid_: thumbnail (that is the album's cache), embedded JPEG, proxy

**Survol**:
The creation screen's look at a photo folder before anything is composed: how
many photos `scan` would keep, and a handful of miniatures spread across the
folder, read in a bounded time (`survol.rs`). Nothing is decoded, nothing is
cached, and no number it shows is the Composer's: the screen says « environ »
and « aperçu ».
_Avoid_: glance, scan (that is the walk itself), preview, aperçu

**Miniature**:
The small image a photo carries for quick display: in a JPEG, the one the
camera wrote in its EXIF block (160 × 120 on most bodies), read from the
header alone; in a HEIC or a RAW, what the system decoder hands back without
computing pixels — for a RAW, its preview, scaled. Only the survol reads
them. Never the album's thumbnail cache, never printed.
_Avoid_: thumbnail, vignette (those are the album's cache), embedded JPEG

**Fiche**:
What one reading of one photo measured — metadata, analysis, original size,
faces — exactly as the composer consumes it. A fiche is the `Photo` struct
itself, serialized; never a second model beside it.
_Avoid_: record, entry, sidecar

**Fiche (of a photo, on screen)**:
What the window shows of one photograph when asked — file, shot, place,
rating, and the relevé's sharpness and exposure when the album carries one —
read on demand by `photo_fiche` into a `FichePhoto` and never stored. The
same word as the relevé's fiche, a second sense: it quotes that fiche, and
nothing composes from it.
_Avoid_: info panel, properties, inspector, metadata sheet

**Relevé**:
Every fiche one reading of a folder produced, plus what that reading skipped
or could not decode. Serialized, it replays a composition on a machine that
holds no photograph; an album composed that way carries it as `releve.json`,
and the linter measures from it. The fiches of the reference sets live in
`crates/booklibre-core/fiches/`.
_Avoid_: dump, snapshot, manifest

**Voyage**:
A trip as a neutral file, `voyage.json`, written beside the photos it names:
steps, places, dates, texts, a track, and a `provenance` label saying who
produced it. A source (the public link of a trip today) produces a folder; the
engine reads the folder and never learns the source's name. Versioned
(`version: 1`), readable and repairable by hand.
_Avoid_: journey, trip file, import

**Étape (of a voyage)**:
One stop of a voyage: a name, a story, a local start time and its time zone, a
place, an optional weather, and its photos in order. Not a chapter: the
Composer will make one chapter of each step, but a step belongs to the voyage
file and a chapter to the album.
_Avoid_: stage, stop, leg (a leg is a `Segment`, the way between two steps)

**Itinéraire**:
What a map draws, whatever made it: ordered places (a name, a real GPS point,
a photo count, dates), the ways between them and an optional track. From photos
there is **one place per GeoNames town**, however many times it was visited,
ranked by its first visit and set at the real GPS point of its most central
photo; places too far from any town merge by proximity (5 km). No line joins
them unless the map asks to "link the places" (in order of first visit). Made from
a Voyage (its steps) or from an album's photos (grouped by town, then by
continuity in time). Not a Voyage: it is never a file, and a Voyage is only one
of its sources.
_Avoid_: route (the way between two places is a `Segment`), trip

**Épingle**:
The mark of one place, or of a group, on a map of photos: a drop, a disc or a
numbered disc, sized in millimetres on the printed page, set at the real GPS
point of its place. Not a `Repere`, the small dot of a voyage's map.
_Avoid_: marker, pin (in prose), flag

**Groupe (of pins)**:
Two or more pins that would touch at the map's scale on the page, merged into
one pin that carries the number of places and the name of the best-photographed
one. A group is decided from the page's millimetres, never from kilometres, so
zooming or shrinking the pins splits it.
_Avoid_: cluster, stack

**Identifiant de lieu**:
The stable name of an itinerary place, which the map's settings use to hide or
rename it: `<country>:<town>@<lat>,<lon>` for a GeoNames town (the town's own
position in the gazetteer, to the hundredth of a degree, so two Saint-Pierre
differ), `@<lat>,<lon>` for a place no town names (its first photo, to the
hundredth of a degree), `etape:<name>@<lat>,<lon>` for a voyage's step. It never
depends on a rank: adding photos does not rename a place.
_Avoid_: index, rank, key

**Palette (of a map)**:
The named set of inks a map is drawn in: Papier (the map as it was, and the
default), Encre noire, Sépia, Nuit, and Thème, derived from the album's cover
colour (never from the theme's name). It is resolved once into one ink per layer
and per text; the PDF and the screen both read the inks the drawing carries.
Nuit and Sépia lay a sea under everything (`fond`); the others let the page be
the sea.
_Avoid_: theme (a theme is an album setting), style, skin

**Réglages (of a map)**:
What an author can change on one map: palette, pin shape, size and colour
(the lines between places take it too), names on or off, linking the places, a manual framing (a centre and half the
longest side in kilometres; absent, automatic) and per-place hide/rename by
place identifier. Their default is the map as it was; a default setting is not
written.
_Avoid_: options, preferences, style

**Source (of a map)**:
Where one map of the album takes its places: a **Voyage** source, the steps
`debut..fin` of the `voyage.json` beside the photos, or the **Photos** source,
the itinerary of the photos placed in the album (dated and located), read again
at every drawing. It is stored flat in the map object (`debut`/`fin`, or
`source: "photos"`), never as a list of places: the places are always
recomputed.
_Avoid_: data, origin, layer

**Map panel**:
The column of controls the editor shows when a map is chosen: the palette, the
pins, names and linking, the places (hide or rename each, by place identifier)
and the framing, dragged and scrolled on a preview of the engine's own drawing.
Each change is one undo step. A map is always placed on a whole page, never
across the fold.
_Avoid_: map editor, inspector

**Destinations (page)**:
The spread the Composer proposes, at an album's first composition, when the
album has no voyage and its placed photos give at least two places: the Photos
map, full page on the right-hand page, right after the half-title. A
recomposition puts it back only if the album still carried it, with its
settings.
_Avoid_: map page (any page can carry a map), overview
