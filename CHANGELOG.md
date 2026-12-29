# Journal des versions

Le format suit [Keep a Changelog](https://keepachangelog.com/fr/1.1.0/), et
la numérotation le [versionnage sémantique](https://semver.org/lang/fr/).

Une release par semaine le premier mois qui suit le lancement. Les binaires
macOS et Windows, leurs empreintes SHA-256 et ces notes sont publiés ensemble
sur la page des releases.

## [Non publié]

> **The Polarsteps trip import is paused (17/11) and hidden in every build, 1.3.0 to 1.5.2 included**:
> photos from a trip's public link stop at 960 × 1280, too small for a printed album. The entries
> below describe code that ships but cannot be reached from the app until the import is turned
> back on (`VITE_BOOKLIBRE_VOYAGE=1` at build time). Albums already imported open as before.

### Added

- Maps: a detailed background with relief, roads, town, sea and peak names, printed at full quality. Choose it in the
  Map panel, on the computer. Nothing is downloaded until you click Download, and the panel first names the two
  services that provide it; it then stays with the album and works offline. Relief, roads, names and peaks turn off
  one by one, and there is a new Atlas palette. Without the download, the map prints with the simple background.
- Opening pages: announce a chapter or a country in one step, from Insert › Opening page, the spread
  overview or a spread's menu, and from Edit on iPhone. Four designs (colour, photo, map, title on photo),
  each previewed with the chapter's own photos, with its title and dates filled in. Everything on the page
  stays editable. The map design needs photos taken in at least two places, or an
  imported trip, whose stages it draws. An opening page can change design later, in place.
- When the trip changes country, Booklibre offers an opening page for it, with the country's name, its dates
  and a map of its places alone. It needs photos that carry their position, or an imported trip; a refusal is
  remembered.
- Darken the bottom of a photo under light text (`veil` in the MCP server's `set_adjustments`).
- Choose the size and the font of the cover title and subtitle, on the computer and on iPhone: title from
  10 to 120 pt, subtitle from 6 to 60 pt, in any font Booklibre can embed. The spine follows the title's
  font. A line too wide for the cover is made smaller, never cut, and the size that will print is shown;
  a large title moves up so the two lines never overlap. On iPhone, "Size and font" is in the writing
  screen of the title, the subtitle and the back cover text, and the back cover photo gets its size and
  position. A cover you leave alone prints exactly as before. Opening and saving the album in 1.5.1 or
  earlier drops the title and subtitle settings.
- Move a photo anywhere on its page and change its size, directly. Select it and drag: it follows the hand.
  Pull a corner: it grows or shrinks and keeps its shape. It can leave its frame, overlap another photo (the
  smaller one stays on top) and reach the edge of the page, never across the fold. It snaps lightly to its
  original place, the margins, the middle of the page and its neighbours. Double-click, or the crop button,
  to recrop it in place; "Original place" puts it back. On iPhone, one finger moves the selected photo and
  two fingers resize it. The arrow keys and a "Size" slider do the same from the keyboard. It works on both
  covers too. A photo set down at the foot of its page carries its caption above it. A cover title that no
  longer sits on the photo is printed in the ink of the paper. The MCP server reads it as `frame` in
  `read_spread`. Albums that do not use it print exactly as before. Opening and saving the album in 1.5.1 or
  earlier drops the setting.
- Set a chapter title in large type. Select a text block and press "Chapter title": the block names the
  chapter, in the font, size and colour you choose, and the small caption at the foot of the page is no
  longer printed. The block, the chapter list and the chapter field always say the same name. The MCP
  server gets `chapter_title` in `add_text_block` and `update_object`. Albums that do not use it print
  exactly as before.
- Tilt a photo, give it a white border or cut it to a shape (arch, circle, pill, one rounded corner), and put a
  flat coloured shape under the photos. The PDF cuts the photo along the curve itself, so the edge stays
  sharp. On the computer, select a photo: its shape, tilt and white border are in the panel, under "On the
  page". A circle takes a square in the middle of the photo. The MCP server does the same with
  `set_photo_look`. An album without any prints exactly as before.
- Darken the bottom of a photo so that light text reads over it: "Darken the bottom", in the photo's
  adjustments. It belongs to that place in the book: the same photo elsewhere stays as it was, and
  it is melted into the pixels, so the PDF carries no transparency. MCP: `veil` in `set_adjustments`.
- Adjust the "Destinations" map. Select it, or add one with "Carte" on any page, and a panel
  lets you choose the palette, the pins, the names and the line between places, hide or rename
  a place, and drag or zoom to frame it. The lines between places take the colour of the pins.
  The MCP server gets `add_map`, `set_map` and `read_map`.
- Make the map your own. Add a place by its town name or by clicking on the preview, drag a pin to move it, put
  it back, change the order of the places. Each place can have its own shape, colour and size, a note under its
  name, and a side for its label. The map takes a title, a subtitle, a frame and a scale bar, and the route can
  be curved, dashed, thicker or in another colour. A map now works with places you add even if no photo says
  where it was taken. All of it works on iPhone too: "Add" puts a map on a page, one finger moves a pin,
  two fingers frame the map, and buttons do the same with VoiceOver. Town names come from a list inside the app, those near your map first: nothing is sent
  anywhere. On these maps the names keep clear of the route when they can. Albums saved by
  this version do not open in 1.5.1 or earlier.
- Choose the size and the font of the captions, for the whole book: Normal, Large or Extra large
  (11 and 14 pt instead of 7 under the photos, 13 and 16 instead of 9 for the chapter titles), and any
  font Booklibre can embed. On the computer it is in "Theme and typeface"; on iPhone, in "Size and
  font" while writing a caption. The layout does not move. Where an enlarged caption would run into
  something or too close to the cut, it takes the largest size that fits, and the preflight says so. New albums start
  in Large; an existing album keeps its size and prints exactly as before. Opening and saving the
  album in 1.5.1 or earlier drops the setting.
- On iPhone, "Add" puts a text, a sticker or an ornament on a spread. Drag it, resize it by a
  corner, turn it, or use the buttons in its settings; a text takes its size, colour, alignment
  and font. Same packs as on the computer, and everything can be undone.
- Replace a trip's thumbnails with your original photos. A trip imported from its link
  only has 960 px thumbnails, almost all too small to print sharp. In the import summary,
  and in Page, Dates and places, "Photos d'origine" lets you pick the folder of your
  originals (Booklibre reads it, never writes to it). A thumbnail is replaced only when
  its original is sure: the shooting time narrows the choice (the trip's UTC time and the
  step's time zone against the camera's local time), then a small image fingerprint decides,
  and a single candidate clearly ahead of the next one is required, with a compatible aspect
  ratio. A burst never replaces anything. The photo keeps its name, its place, its crop and
  its caption: the album file is not touched. Nothing is deleted: the thumbnails move to a
  folder beside the trip (`<folder>-vignettes`), `originaux.json` says what became what, and
  "Put the thumbnails back" restores them. The summary reads "1,412 photos replaced by
  their original; 134 without a sure original", with the list and the reason for each.
  HEIC (an iPhone folder) and PNG originals replace too: they are decoded by the system, turned
  upright by their EXIF, and written under the thumbnail's name as a high-quality JPEG (quality 95,
  shooting date kept); a RAW is named, not used, and where the system cannot read HEIC the summary says
  so. Command line:
  `--originaux <FOLDER> --originaux-voyage <TRIP> [--originaux-album <ALBUM>]`, and
  `--originaux-retablir <TRIP>`.
- Import a Polarsteps trip from its link (not in the Mac App Store edition). On the
  start screen, "Import a Polarsteps trip": paste the link of your trip (a public one,
  or a share link with its "?s="), and Booklibre downloads it into a folder of its own,
  then composes and opens the album. The address is checked on your machine before
  anything goes over the network, the progress reads "Photos: 412 / 1,546", and
  Cancel stops cleanly: run it again and the import resumes where it stopped, without
  asking again for the photos already received. A network failure, a 5xx or a 429 is
  tried up to three times with a growing wait, never a 4xx or a format it does not know.
  Every failure says what happened and what to do: bad link, private or missing trip,
  Polarsteps changed its format (use the data export), network down, disk full. When the
  composition ends, the report names the videos ignored, the emoji not printed, the
  stories longer than their pages and the steps grouped on one page; for photos too
  small to be printed well it advises the Polarsteps data export or your original
  photos (the link only gives thumbnails). A book longer than the relay sells
  (200 pages, read from the app's own limit) can no longer be ordered from Booklibre:
  the Order buttons are greyed out and say why before the click ("This book has 488
  pages. Ordering in Booklibre goes up to 200 pages: remove some spreads, or export the
  PDF to have it printed elsewhere"). The PDF export has no limit and stays available. Booklibre is not affiliated with Polarsteps. The Mentions
  panel of a trip album gets its two boxes: "Weather of the step" and "The trip in
  numbers", which can be ticked and unticked on an existing album.
- Weather and a numbers page in a trip album. The line under a step now ends with the
  step's weather ("Bloomington, 25 May 2024 · 31 °C, rain"), in French or English; the
  temperature stays when the condition is not one Booklibre knows, nothing is printed
  when the step has no weather, and it is a part of the line you can remove. An optional
  page "The trip in numbers" (dates and number of days, steps, countries, distance,
  lowest and highest temperature) closes the book before the colophon; it is off by
  default, and a recomposition keeps it as it was.
- Maps in a trip album. A map is an object like a block or an ornament: it moves,
  resizes (keeping its proportions), turns and deletes the same way, and its drawing
  is the one the PDF prints, recomputed from the trip, never stored. A trip album
  opens on a map of the whole trip, then gets one map for each stay of three steps
  or more in a country, each on a page of its own (never beside a blank page). A
  recomposition puts back the maps the album had and nothing else: one you
  deleted stays deleted, one you moved stays where you left it. The preflight
  warns about a map that draws nothing (the trip file is gone). The album file
  moves to schema 4 (an older Booklibre refuses it instead of dropping the maps);
  an album of schema 3 opens unchanged. The colophon page and About credit
  Natural Earth ("Made with Natural Earth"). The world map now puts its seam in
  the widest gap between the steps' longitudes instead of on their median, so a
  trip around the world is no longer cut between two neighbouring cities.
- The map behind a trip: `carte::dessiner(voyage, steps)` draws
  the land, borders, coasts, lakes and rivers of the area a trip covers, with the
  route on top (ground in a line, flights as great-circle arcs) and the steps as
  points. A city, a region or the whole world picks its own projection, all
  written by hand, and the whole world is cut cleanly at the antimeridian. The
  background is Natural Earth (public domain), compiled by `scripts/carte.sh`
  into one 5.1 MB file. Nothing in the album uses it yet.
- `booklibre --voyage-importer <link> --voyage-vers <folder>` reads a trip from
  its public link (one trip, pasted by hand) into a folder: the photos and a
  `voyage.json`, then a summary of what came across (steps, photos, videos left
  out, photos under the print size, track present or not). `--voyage-lire
  <folder>` prints the same summary for an existing `voyage.json`. No screen
  yet, and the link reader is not in the Mac App Store edition.
- A folder that holds a `voyage.json` now composes as a trip: one step is one
  chapter, in the trip's order, and the photos follow their step. The text is
  laid out by a few plain rules, in this order:
  1. A step's name opens its text as a title; its date and place (never typed,
     never from the gazetteer) sit under it, and a place the name already says
     is not written again.
  2. A short story heads the opening's left page with photos beneath it and on
     the right page; a longer one fills the left page and the first photos go
     on the right; a story longer than a page runs on to a second page, and
     what does not fit two pages is named in the summary, never cut.
  3. A step without usable photos (none, or none a page can print) waits for
     the next step: its text joins the next opening, or a page that several
     short steps share. The step stays a chapter in the book; only the layout
     groups, and the summary counts the steps grouped.
  4. No text spread has a blank right page, except the book's last one (when
     no layout can hold a step's photos beside its text, the page stays blank and
     the summary says so). The book still opens on a blank spread.
  Emojis stay in `voyage.json`, are not printed, and are counted. The step's
  date and place setting can be turned off like any other and a recomposition
  keeps it off. Without a `voyage.json` the composition is unchanged to the
  byte. A `voyage.json` that cannot be read leaves an ordinary composition and
  says so.
- The link reader now records the source's cover photo in `voyage.json`.

### Changed

- The linter measures a chapter's opening on the chapter's first photo, and in a
  trip a text-only chapter is not counted by `chapitre_orphelin`; ordinary
  albums are counted as before.
- On iPhone, an album's page now holds the book itself: the cover, then each spread, slide under
  your finger in the middle of the screen, with a strip of thumbnails to jump anywhere. Touch the
  spread to read it full screen; "Edit" opens the spread you are looking at. Edit, Cover and Order
  sit at the bottom, export at the top. Coming back from reading or editing keeps your place.

### Fixed

- The spread overview shows each page as it prints: captions, chapter titles, text blocks, maps and
  decorations included. It only showed the photos.
- The caption bubble shows its whole field and button, and no longer covers the printed caption.
- Undo and Redo keep the photo or block you had selected, as long as it is still on the spread.
- On Mac, handwritten typefaces no longer lose the end of their last letter on screen. The PDF was right.
- Undo works right after you add a town to a map with Enter: the search field kept it for itself.
- On the computer, a map, a text or an ornament resized by a corner stops at the edge of the page, bleed
  included, and at the fold. One wider than its
  page can be moved to the other page, and dragging no longer highlights the texts around it.
- Scrolling the Map panel over its preview no longer zooms the map: hold ⌘ (Ctrl on Windows) and scroll to zoom.
- Duplicating a spread that starts a chapter no longer creates a second chapter with the same name: the copy
  keeps the words and stays in the chapter.
- On iPhone, "Privacy" and "Report a problem" open their page, inside the app; nothing happened before.
  Storage, Report and About follow the text size chosen in Settings, their buttons are large enough
  for a finger, and Storage says where the photos you chose are kept and how to delete them.
- Recomposing an album keeps its length. A book could grow each time it was recomposed: one of our
  test albums went from 57 to 70 spreads with nothing changed, which costs more to print. It now stays
  within a few spreads of the book you had, at the same pace and format or at new ones. Spreads you
  edited or locked still pass through untouched. New albums are composed exactly as before.
- A map whose places are all hidden now says so, in its panel and in the check before export, and
  how to show one again, instead of blaming the trip or the photos. The box beside each place is
  announced "Show Tokyo" to screen readers whether it is ticked or not, and a spread without photos
  reads "No photo" instead of "vide".
- After replacing a trip's thumbnails, the import summary no longer says "N photos too small
  are left in the reserve" for photos that now have their original: it counts the ones still
  too small, and the line about the reserve names the button in quotes ("Recomposer l'album").

## [1.5.2] - 2026-12-28

### Changed

- Connecting your AI takes three steps: pick it by its logo, paste one text into it, ask for something. The
  text carries the exact setup for that AI, which does it itself, keeps the servers you already have and
  checks that Booklibre answers; an AI that cannot reach your files guides you instead. Setting it up by
  hand is still there, folded.

## [1.5.1] - 2026-12-28

### Fixed

- Changing the format of an album now tells you, before you apply it, which spreads hold a text you
  placed that will no longer fit its box.
- After an update, the MCP server draws its page images again instead of showing the ones the previous
  version had kept.
- Changing the format of an album now carries along what you placed by hand: texts, stickers,
  ornaments and maps keep their place on the page and scale with it. They used to stay at the
  millimetres of the old format, so a map on the right-hand page of a 21 × 21 album ended up
  outside an A5 one. "Give back to the machine" on a spread follows the current format too.
- A very long chapter name no longer runs over the album title in the top bar: the chapter is cut
  short first, and the current spread stays readable.
- The check before export no longer repeats the same warning once per spread. With a theme that
  prints the date and place under each photo, "a caption sits close to the trim" filled the screen;
  warnings that call for the same fix now share a line listing their spreads, each number a link,
  and "Details" keeps the measure of each spread.

## [1.5.0] - 2026-12-25

### Changed

- **Order now goes through Peecho**, who sells, prints and ships the book. You choose a country, a
  binding and see the price of one copy; Booklibre prepares and uploads one PDF, then opens
  Peecho's checkout page in your browser, where you choose the quantity and type your address. An
  order picks up where it was after the app is closed. The price in the footer of the book is gone:
  it is read in Order, for the binding you choose. Orders made in an earlier version, paid ones
  included, are no longer listed.
- **Opening an album in this version converts its file (`album.json`) at once to a new format that
  1.4.0 and earlier refuse to open**, even if you change nothing. From the command line, any command
  on the album does it; through an AI assistant, its first change or export does. The previous file
  is kept beside it as `album.json.bak`, but only until the next save, which replaces it: to keep
  an album usable in 1.4.0, copy its folder before opening it here.
- **Peecho is the default printer everywhere**: the app, the command line and the MCP server. The PDF
  that Send downloads is made for Peecho, every page at its exact trim, with no bleed; "Another
  printer?" writes one plain PDF with a 3 mm bleed. An album in a size Peecho does not sell keeps its
  size and its pages, and exports that plain PDF. Lulu and Prodigi stay in the command line and the
  MCP server.
- New album offers the eight sizes you can order: 21 and 29 cm square, and A4, US Letter and A5 in
  portrait and landscape. 30 cm square, 28 × 21 and 20 × 25 cm stay in the command line, and albums
  already made in them open and export as before.
- The spine is as thick as Peecho's own, by binding and size. A book too thin for a title on its
  spine says so in Order and prints without one.
- The price in Order is an estimate with shipping and tax included when the tax is known, and says
  so; otherwise it shows the price before tax and says that tax is added on the payment page.
- Text pages, the title page and the colophon now start 10 mm from the fold instead of about 3.5 mm,
  so the text is not lost in the binding. In albums you already made, that text shifts slightly at
  the next export, and a page whose lines no longer fit is set smaller instead of being cut. Captions
  near the fold follow the same rule: they move away from it. Under a photo that runs off the side of
  the page, a photo caption now starts, or stops, at least 10 mm inside the trim; before, its first or
  last words were cut off. The caption of a spread also sits at least 10 mm from the trim, as printers
  ask, instead of about 7 mm, unless a photo takes that place: it then stays where it was, below the
  photo. A caption too long for its place prints smaller, with a warning before export. Photos do not
  move.
- The check before export and order now stops a free text block, a trip story for instance, whose
  lines run off the page, even when its frame stays inside. Before, the end of the text was lost in
  print without a word.
- That check now also stops a caption that falls off the page, for instance one typed under a photo
  that fills the page to its bottom edge. Before, it only warned, and the caption was missing from
  the book: change the layout, or remove the caption.

### Added

- The binding is chosen in Order: hardcover or softcover, on premium paper where Peecho sells it in
  France for that size. Each has its own page limits, checked before anything is prepared, and the
  spine title can be changed for one order without changing the album.
- **An "AI" page in the sidebar**: connect the AI assistant you already use (Claude Desktop, Codex and
  others) by copying the text shown for it. It can compose an album from a folder, look at every
  spread, fix captions, change a theme or a layout, and export the PDF. It cannot order, pay or
  publish a preview. The album can stay open: you see each change, and ⌘Z (Ctrl+Z) undoes it. What
  Booklibre shows your assistant (images of the pages, captions) goes through its service.
- The app is now also the MCP server: started with `--mcp`, Booklibre opens no window and
  serves its tools over stdio to the AI assistant that launched it, then quits when the
  assistant closes the connection. Nothing to build or install, and no second program in the
  download (macOS and Windows). Its libraries are listed in
  the third-party notices.
- A "Destinations" map: a new album whose photos carry their location and were taken in at
  least two places gets a map of
  them on a page of its own, near the start of the book, drawn on your machine. It can be moved,
  resized and deleted; one you delete does not come back when you recompose.
- When an album's photo folder has moved, Booklibre looks in the album's folder and the ones above it,
  and recognises it by its photos; if it is not found, "Find the folder…" lets you show where it is. A message counts the
  photos still missing.
- A `peecho` printer profile, in the app, the command line and the MCP server:
  one PDF with the front cover first and the back cover last, every page at its exact trim, the
  spine made by the printer. The preflight stops a back-cover text that would sit under the
  printer's codes and warns when a photo does.
- A waiting list for countries outside France: under the country choice in Order (and on its own
  when France is the only country), "Is your country not in the list? Leave your address and we will
  write when delivery opens there." opens a country list, an email field and a Send button. The
  address goes to the relay (`POST /v1/waitlist`, `source: "app"`), is used only to tell you once
  when delivery opens in your country, then deleted (after 24 months at the latest). Absent from
  any build without a relay.

### Removed

- The question "How will you print it?" and the price table read at launch.
- "Prepare the folder" in Send, and `--devis` in the command line.

### Fixed

- A cover title or subtitle too long for the page is now set smaller until it fits; it used to be cut
  at the right edge. One that already fitted keeps its exact size.
- The colophon stays at least 10 mm from the trimmed edges in every size, and no longer names a paper
  weight. In an album made before this version, that line is still there: untick and tick the colophon
  page again to rewrite it.
- A photo path in `album.json` can no longer reach a file outside the album's photo folder. An
  absolute path, a `..`, or a symbolic link leading out of the folder used to be read and printed
  into the PDF; the export now stops and names the path, and the other screens treat it as a
  missing photo. Fonts and thumbnails beside the album follow the same rule, and an album whose
  `.cache` folder is a symbolic link is refused instead of having its cache pruned elsewhere.
  An album whose photos sit in a linked subfolder on another disk now has to have them copied
  into the photo folder. Photos in subfolders keep working, and their info sheet now opens.

## [1.4.0] - 2026-12-01

### Added

- "Background colour…" in a page's context menu: the page-background palette for the page you
  clicked (left or right), one undo step. The Menu key and Shift+F10 open the spread's context menu
  from the keyboard, so every entry in it is reachable without a mouse.
- The carnet layout family (C-s2): 70 layouts for two to four photos, each photo tilted a few
  degrees with a white border (two styles, `k3w5` soft and `k5w6` marked), measured at the layout
  bench before they entered `gabarit::RETENUS_CARNET`. The layout picker names them (« Carnet : une par
  page » / "Scrapbook: one per page") next to the straight layouts, on any album, and a carnet photo
  is cropped, swapped and drawn on screen as it prints. A theme can ask for the family: Holidays,
  Birthday (marked) and Family (soft) do, and the Composer then gives about every other spread of
  two to four photos a carnet layout, where the photos fit one; Wedding and Newborn keep their calm
  rhythm. An album with no theme, or with a theme that does not ask, composes exactly as before, and
  every PDF without a carnet layout is byte for byte the same. CLI: `--theme <id>` composes under a
  theme, as the creation screen does. `scripts/banc-gabarits.sh` composes from the versioned fiches
  when the photos are not on the machine.
- Tilted photo cases in the engine (C-s1, engine and editor drawing only: no carnet family yet, no
  layout offers one, the Composer never picks one). A layout whose name ends in `_k<degrees>w<mm>`
  (for example `g_1x1c_1x1c_k4w5`) gives each photo a few degrees of tilt, alternating, and a white
  border. A tilted case never bleeds and never crosses the fold: its turned box, border included,
  is fitted inside its page's content box, and the preflight blocks it (`case_carnet`) if it ever
  leaves. Print resolution is measured on the photo window, not on the turned box. Layouts without
  it render the same PDF as before, byte for byte. Album schema 6: a build that does not know the
  name would draw one margined box instead, so the older build refuses the file by name.
- Stickers in the engine (S-s1, engine only: no picker yet, no sticker pack shipped, three test
  drawings for the tests): a sticker is a free object like an ornament, named by its pack and its
  identifier, drawn in colour from a compiled pack and kept in its box's aspect ratio. Its colours
  are its own, one per path (`fill`, `#rrggbb`), written `r g b rg` in the PDF and never recoloured
  by the object. The SVG reader accepts `fill` and `fill-rule` on a path and refuses everything
  else; a pack is refused at build time above 16 KB compressed or 24 colours per sticker. The
  linter counts stickers lying on a photo (`sticker_sur_photo`) and warns without ever blocking;
  the preflight keeps refusing anything crossing the fold or the cut. `album.json` moves to
  schema 5; the 1.3.0 reads an album that carries a sticker as « unreadable » (nothing is lost, the
  file is not rewritten). From this build on the schema version is read first, so a future schema
  is refused by name. An album without stickers writes the same PDF as before, byte for byte.
- The sticker pack (S-s3): 107 colour stickers drawn for Booklibre and given under CC0-1.0
  (weddings, birthdays, holidays, newborns, family, from rings and cakes to palm trees and prams),
  with a French and an English name each for screen readers. The picker now shows them, and each
  theme offers its own first, the most obvious ones at the top. The pack adds about 165 KB to the
  app. An album without stickers writes the same PDF as before, byte for byte.
- The sticker picker (S-s2): a "Sticker" button next to "Ornament" in the properties column and a
  "Sticker" entry in a page's context menu, one picker apart from the ornaments'. Stickers are
  grouped by theme: the album's theme first, in the order the theme names them, then all the
  others. Each button is named for VoiceOver in the screen's language; with no sticker pack
  shipped yet, the picker says so in one sentence. A sticker is placed outside the photo boxes,
  and moved, turned, resized, copied, pasted and deleted like any free object (the object's
  colour never applies). The screen now draws every sticker the engine knows, as the preflight and
  the PDF do, instead of showing "Sticker absent" for one the picker does not offer. About credits
  each offered sticker pack with the licence and author read from its metadata.
- Themes in the app: a "Theme" choice on the new-album screen ("No theme" ticked first) and in the
  Typeface panel, each choice shown on your own photos (the cover and a spread, drawn by the same
  renderer as the editor). Changing theme is one undo step; what you set yourself stays. The theme
  is applied before the first composition, so its pace and captions count from the first album,
  and a recomposition puts the theme's page backgrounds back on the spreads it rebuilds. Chapter
  titles, the cover title and the spine are drawn in the theme's title typeface on screen, as in
  the PDF, and the preflight counts missing glyphs in it.
- Five starter themes (Wedding, Birthday, Holidays, Newborn, Family) and the six typefaces they
  use (Cormorant Garamond, EB Garamond, Fraunces, Nunito, Caveat, Work Sans, SIL OFL 1.1), compiled
  into the app and tried before the machine's own faces: the same themed album now writes the same
  PDF on macOS, Windows and Linux. Engine only, the theme screen comes next.
- A theme is now data (engine only for now, no screen yet, no theme shipped): a file in
  `assets/themes/` naming a typeface, a cover colour, page colours, the caption setting, the
  rhythm and the ornaments offered first. Applying one copies its values into the fields an album
  already has and keeps only its name in `album.json`; removing it takes back what it set and
  leaves what you changed. Titles (chapter captions, cover title, spine) can be set in their own
  typeface (`police_titres`); without one the file printed is the one it always was.
- A page can carry a background colour (engine only for now, no screen to pick it yet). Each
  page of a spread takes its own plain colour in `album.json` (`fond_gauche`, `fond_droite`),
  printed under everything else, bleed included, and stopping at the fold. Captions and text
  blocks left in their default ink switch to whichever of the book's ink and the paper white
  reads on it; a colour you chose is never changed. The preflight warns about a text that is
  hard to read on its page. An album without a background prints the file it always did.
- Pick a page background in the editor. The panel of a spread has a "Page background" control:
  the cover's colour choices (paper white, cream, black, tones taken from the page's photo,
  any other colour), for the left page, the right page or both, plus "Apply to all pages" and
  "Remove from all pages". Every choice is a single undo step, and the web demo has it too.

### Changed

- **Decoration, one panel (feedback from the first try).** The "Ornament" and "Sticker" buttons and
  menu entries are merged into one "Decoration" button and one "Add decoration…" entry in a page's
  context menu, with one panel: the theme's stickers first, then the other stickers, then the
  ornaments by family. Accessible names, the empty states and the hidden test pack are unchanged.
- **The panel opens whole, at any window size.** The decoration panel (from its button and from the
  right-click menu) and the page-colour palette now fit entirely in the window from 900 px wide to
  full screen: below the button or flipped above it, below or above the pointer, scrolling inside
  when the window is shorter than the panel. Before, a panel opened from the button at the bottom
  of the properties column was cut to 142 px, and one opened near the right edge shrank. Sticker
  thumbnails are 72 px instead of 64.
- **"Theme and typeface".** The panel that picks the theme was called "Police" / "Typeface" and
  sat in a sidebar that folds itself under 1180 px, so an album opened from before the themes
  seemed to have no theme choice. It is now called "Theme and typeface" (sidebar, File menu, panel
  title), and the top bar has a button that says the album's theme, or "Choose a theme" when it has
  none, on any album at any window width. A theme with the scrapbook look says that the look comes
  with the next composition, and offers "Recompose to get it…" (Recompose is not undone by ⌘Z).

### Fixed

- The keyboard went dead after closing the "Typeface", Recompose or Format panel: the key handler
  kept "a panel is open" until something else changed. It now follows the panel.
- In the DOM renderer, dropping a photo on the white border of a tilted scrapbook case did nothing
  (the border is a shadow the pointer does not hit); the canvas renderer swapped. Both now do.

## [1.3.0] - 2026-11-29

### Added

- Share a preview, from the Send panel: the album's spreads go online as JPEG images behind a
  link you send to your family, who open it on a phone before you order. Nothing goes until you
  click, after the panel has said who will see what, where the images are kept and for how long
  (30 days, renewed at each update). "Update the preview" keeps the same link; "Delete the
  preview" removes it from the server. The images come from the preview PDF, with no EXIF, GPS
  or profile; the original photos never leave. Not in the Mac App Store version, and absent from
  any build compiled without a preview server address.

### Changed

- On macOS, the request to read your Photos library now says, in your language, what Booklibre
  does with it and gives an example: the photos of the album you pick are copied to a folder in
  Pictures to make the book, and the originals are never changed or deleted.

### Fixed

- The app no longer crashes (React error #310) when leaving an import summary or an empty
  folder for the album: the page-limit hook ran only once an album was open.
- Photos taken in Display P3 (iPhone) or Adobe RGB now print in their own colours. Their profile
  goes into the PDF with them instead of their values being read as sRGB, which washed out or
  shifted saturated colours (a mean ΔE of 2.5, up to 5.4, on the JPEGs measured; 0.75 now). The
  thumbnails keep the profile too. sRGB photos and photos without a profile export exactly as
  before. The faithful preview still shows them as sRGB.
- A chapter now always opens on a right-hand page. Every other chapter used to open on the left,
  with a blank page facing it, which reads like an ending.
- A date range within one month reads "7–8 June 2019" instead of "7 June – 8 June 2019"; a range
  across two years keeps each year ("27 December 2013 – 3 January 2014").
- The layout and ornament pickers are no longer cut off by the properties column.

### Security

- The Windows updater now unpacks updates with zip 9 (tauri-plugin-updater 2.14.1, Tauri 2.12).
  This closes six RustSec advisories on zip 4.6.1, none of them reachable before the update's
  signature is checked against our key. The updater also refuses non-canonical signatures now.
- url 2.5.9 (RUSTSEC-2026-0592: stack overflow in `Url::origin()` on nested `blob:` URLs). Our
  code never calls `Url::origin()`; the bump keeps the audit clean.
- cookie 0.18.3 (RUSTSEC-2026-0594: private cookie nonces can repeat after `fork()`). Booklibre
  uses no private cookies and never forks; the bump keeps the audit clean.

## [1.2.0] - 2026-10-31

### Changed

- A new look, quieter: the system's own typeface for the interface, a
  sidebar with the views and the chapters (⌘\ hides it), a breadcrumb at the
  top, a properties panel beside the spread in Book, and labels in Spreads.
  The paper stays square and cream; the book's typeface is unchanged.
- A new album opens on a blank page 1: no photo sits right behind the cover
  any more. Bringing a photo back from the sorting view, pasting, dropping or
  moving a spread never puts one there either.
- A new text block starts at 26 pt instead of 12, readable on screen.
- The cover photo picker marks the photos too small for the cover sheet of
  your printer, with the resolution they would print at.
- The colophon page at the end of the book can be rewritten: click its text,
  like a text page. Deleting its spread takes it away.
- The spread properties panel has a button to delete the spread on screen;
  ⌘Z brings it back.

### Fixed

- A text block or an ornament can be dragged across the fold to the right
  page; it used to stop at the fold of the page it was born on.
- On screen, a photo caption no longer runs over its photo on a small
  spread, and the colophon no longer runs off its page. The printed file was
  right; the editor's larger type was not.

## [1.1.0] - 2026-10-28

### Added

- Order the printed album from Booklibre, for delivery in France. Send →
  Order quotes the book, uploads the two PDFs, and opens the payment on
  Stripe's page in your browser; the album is printed and shipped by
  Cloudprinter. Your card, name and address are typed on Stripe's page, never
  in the app. An order can be cancelled from the app until production starts,
  and is then refunded. The PDF export stays free, offline and without an
  account. The Mac App Store version has no ordering.

- While you build an album, the foot of the book and of the spreads shows what
  it would cost printed and delivered by Booklibre ("From €38 delivered"),
  following the number of pages. Only if you answer "Through Booklibre" to "How
  will you print it?" (welcome screen, then Preferences): the app then reads a
  price table once per launch, with nothing of your album. "Myself" turns it
  off. The Mac App Store version neither asks nor calls.

### Changed

- A new album opens on a photograph: the half-title page is no longer added
  (its days and towns stay on the colophon page, and you can still tick it in
  Send). The first left page, pasted inside the cover at Cloudprinter, is
  shown greyed out in the editor and in the spread table, and anything dropped
  on it is refused with a sentence saying why. Albums composed before keep
  their half-title. On the command line, `--garde` brings it back.

- A photo under 250 ppi no longer blocks the export. Send names the pages it
  is on and lets you decide: "Download the PDF" asks once, naming them, then
  exports; ordering through Booklibre asks you to tick a box that names them.
  What the printer refuses (size, page count, the cut, the fold, the files)
  still blocks.

- Prices no longer say "incl. VAT": the price shown is the price paid.

- Dates and places under the photos: Spread → Dates and places under the
  photos sets what is written under each photo (nothing, the date, the place,
  or both, in three date forms), and the New album screen offers it as a box,
  unticked. Only what the photo knows is written: a reliable capture date, a
  town within 30 km. A full-page photo has no room underneath, and gets
  nothing.

- The album saves itself, a second after each change: no more "unsaved
  changes" questions when closing, opening another album or quitting. ⌘Z still
  undoes, and File → Revert to the start of the session brings back the album
  as it was when you opened it.

- Colophon is now called Booklibre: the window, the menus, the installers, the
  command line (`booklibre`), the last page of the book ("Composed with
  Booklibre") and the PDF metadata. Your albums, preferences and imported
  photos stay where they were, and the app updates in place on macOS and
  Windows. On a Mac updated from 1.0.1, the application keeps its file name,
  `Colophon.app`, in the Applications folder. An album composed before keeps
  its last page as it was written, with the old name, until you tick that page
  again or recompose the album.
- The website is now [booklibre.app](https://booklibre.app), and the contact
  address hello@booklibre.app. The update check asks booklibre.app first, then
  GitHub.

## [1.0.1] - 2026-10-18

First public release. Colophon takes a folder of photos and turns it into a
composed album, spread by spread, in under a minute. You can rework any of it
by hand, then export a 300 dpi PDF for whichever printer you choose. Free,
offline, no account, GPL-3.0.

Requires macOS 11 or later. The app is signed with an Apple Developer ID and
notarized by Apple, so it opens on first launch like any other app. Windows has
an unsigned installer, but
nobody has run it on a real Windows machine yet. Unless you send a file
somewhere yourself, only one request ever leaves your computer: the update
check sent to GitHub at launch, which you can turn off in Preferences.

### Fixed

- Making an album from Apple Photos works. The app used to reject the list of
  photos it had just read from the library, so no import from Photos ever finished.
- A Photos library whose albums the app can read is no longer reported as
  unreachable. The app trusted the library location macOS reports, which can still
  point at a folder that was deleted.
- When an import from Photos fails, the window now says why, instead of staying
  silent.
- Windows: the next versions will reach you through the in-app update. The signed
  update package was built but left out of the release, so a Windows install would
  never have been offered a newer version.

Everything Colophon does is listed under 1.0.0 in
[CHANGELOG.md](https://github.com/alexis-morain/colophon/blob/main/CHANGELOG.md),
and all of it is part of this release.

## [1.0.0] - 2026-10-15

Tagged but never published: its import from Apple Photos was broken. 1.0.1 is the
first public release and contains everything below.

### Added

#### Compose

- A folder goes in, with no import step and no catalogue. JPEG and PNG work
  everywhere; HEIC and RAW work on macOS through the system decoder. On a Mac,
  an album from Apple Photos is copied into a visible folder, and the photo
  library is never modified.
- Curation drops near-duplicates, bursts and repeated shots of a scene,
  keeping the sharpest frame or the one you starred, plus panoramas too wide
  for the page, photos too small for the format, and whatever a full book has
  no room for. The Sort view shows every dropped photo, the reason, and the
  frame it lost to; a double-click rescues it.
- Lightroom star ratings and rejects (XMP) count, a Google Takeout export
  keeps its dates, and a folder of scans with no EXIF still makes an album.
- Three albums from a single analysis, at different paces and lengths, with a
  summary: photos read, kept, dropped, and why.
- Six page formats. Switching format keeps the spreads, the photos and the
  crops.
- A half-title (title, dates, towns) at the front and a colophon page at the
  back, each removed with one click.
- The words Colophon writes into the book (half-title, colophon page,
  chapter lines, cover subtitle, caption dates) are in the language of the
  interface at the time they are written: compose in English, get an English
  book. Switching language later leaves an album as it is.
- A new album comes with its cover: one of the book's best-rated photos,
  landscape or square, the album's title, and the dates of the half-title.
  Change it in Cover; a recomposition keeps the one you chose.

#### Edit

- Crop inside a cell, replace a photo or add one from the reserve with a
  right-click, reorder and duplicate spreads, pick from at most 23 named
  dispositions, write captions, rename chapters, lay out the cover.
- Exposure, contrast and black and white, without a byte of the original
  changing.
- Text blocks and 35 ornaments, public domain or CC0, that go anywhere on a
  spread and can be turned, coloured, copied and pasted.
- The book's typeface: a shortlist of ten families, and every typeface on the
  computer one click behind it. It is copied into the album's folder, so the
  album prints the same on another computer.
- A photo that will print badly carries a triangle in the corner of its cell,
  "N ppi, under 250", "dark" or "blurry", which VoiceOver reads too. The same
  sign marks it in Sort, and Spreads puts an alert dot on its spread.
- "Date every caption" writes the shooting date at the end of each caption,
  "Date it" does it for one photo, and "Remove the dates from the captions"
  takes them off again.
- Photo info (⌘I), and "Show the original" in the Finder or Explorer.
- ⌘Z undoes everything. Quitting, closing or opening another album asks
  before discarding anything.

#### Export

- A 300 dpi PDF with its typeface embedded, PDF/A-2b checked with veraPDF,
  PDF/X-4 declared, plus a light preview PDF for the screen.
- The Faithful preview (⇧⌘P) shows the PDF itself, not a drawing of the
  spread.
- The preflight blocks what the guillotine would cut or the binding would
  swallow, warns about the safe zone, and for every problem names the spread
  and the gesture that fixes it. No photo ever prints below 250 ppi.
- In Send, every problem reads as one plain sentence, in French or English,
  with the button that leads to the fix: the spread, the cover with its photo
  picker open, the Format panel, or Prepare again. The figures (ppi,
  millimetres, file names) wait under Details.
- The preflight also blocks a file exported for another printer, or one older
  than the album's last change. It judges the files in the folder Send
  prepares, and no longer the PDFs an earlier export left next to the album.

#### Print

- Any printer that accepts a PDF: no watermark, no logo, no partner you have
  to use. In Send, "Another printer? A PDF without constraints" writes one
  file, cover included.
- "Prepare for Cloudprinter" writes a folder with the interior, the cover as
  one flat sheet with its spine, `export.json`, and `fiche.txt`, which lists
  what the order form asks for (format, pages, paper, file sizes, SHA-256 and
  MD5). The preflight then runs again on the files written.
- The command line ships four profiles: Cloudprinter, Prodigi, Lulu and a
  generic one. Binders that work page by page get the interior as single
  pages.

#### Reporting and updates

- Help, Report a problem: the app builds the report, you read it before it
  goes, and it carries no photo, no path and no GPS coordinate. After an
  export, Send asks for your verdict on the first draft.
- Updates arrive through the app, signed, and nothing installs without a
  click.
- French and English, a dark mode that follows the system, a Storage panel to
  see and clear what the app has written, and an About screen with the
  licences.

### Changed

Compared with 0.9.0, described below, which was built but never distributed:

- *Install.* macOS 11 at minimum, and the macOS app is now signed with a
  Developer ID and notarized. Windows now ships only as an MSI installer.
- *Compose.* A photo with no date, no GPS and no stars is no longer dropped
  for lacking a camera fingerprint when most of the folder lacks one too: the
  filter switches itself off and says so.
- *Edit.* The picker shows at most 23 named dispositions instead of 171
  template names. A block's settings open right below the block. Preferences
  no longer carry the Elements or Canvas switch, which changed nothing in the
  book.
- *Print.* Send no longer offers four profiles: it prepares for Cloudprinter,
  or writes a plain PDF for any other printer. Prodigi and Lulu stay on the
  command line (`--profil`). A new album comes with a cover, and a cover with
  no photo blocks a printer that takes it as a separate file. Cloudprinter
  takes 24 to 800 pages. A format it does not print, such as landscape
  28 × 21 or a custom size, blocks the preparation and points to Format.
- *Export.* A photo too small for its cell still blocks the export, but its
  line in Send carries three gestures: Show, Replace, Remove from spread.
  Remove always works.
- *Formats.* Portrait 20 × 25 is 203.2 mm wide, a true 8 × 10 inches,
  instead of 203.0.
- *Updates.* The update check is documented in the README and in the security
  policy, and Preferences turns it off.

### Fixed

- *Compose.* Composing a folder that already has an album no longer
  overwrites it: the new album is written next to the old one, and the app
  offers to reopen the old one.
- *Edit.* Saving no longer deletes a copy of `album.json` you made by hand. A
  photo moved onto a text page no longer wipes out its text. Spreads reorder
  with the mouse as well as with the keyboard. A photo dragged from the
  reserve drawer onto a cell lands there. An error no longer leaves a blank
  window, and the panels work with the keyboard and with a screen reader.
- *Export.* A title like "Zażółć" prints as written, not as question marks. A
  character the typeface cannot draw shows as "?" on screen, exactly as on
  paper, and Send names it. A truncated JPEG no longer goes to print with a
  grey band where the image stops: the export halts and names the file.
- *Reporting.* Bug reports no longer go out empty on Windows.
- *Security.* The interface no longer handles any path on disk, and a
  thumbnail name that points outside the cache is refused.
- *Security.* The update check and the CLI's network calls use rustls
  0.23.45, which fixes RUSTSEC-2026-0285 (TLS 1.3 handshake messages accepted
  across encryption levels).

## [0.9.0] - 2026-08-17

Première version candidate publique. Le moteur, l'éditeur et l'export sont
là ; il manque la signature des binaires, la mise à jour automatique et
l'icône définitive.

### Ajouté

- **Trois propositions au lieu d'une.** Le même dossier donne trois albums
  qui diffèrent par le rythme et la longueur, composés d'une seule analyse.
  L'écran de fin de composition devient un écran de choix, et les deux
  propositions écartées restent récupérables jusqu'à la première retouche.
- **Page de colophon.** Une dernière page discrète : photos retenues sur
  photos lues, période couverte, villes traversées, appareils utilisés,
  format et papier. Activée par défaut, retirable d'un clic depuis Envoi.
  Elle ne porte jamais un chemin, une coordonnée ni une légende.
- **Aperçu fidèle (⇧⌘P).** La vue Livre lit le PDF plutôt que de le
  redessiner : ce qui est à l'écran est le fichier, glyphes et rognages
  compris. Rendu par pdf.js, sans réseau.
- **Panneau Stockage** (Fichier → Stockage…) : ce que l'application a écrit
  sur le disque, album par album, avec la suppression et la purge des
  caches de vignettes. Les photos d'origine ne sont jamais touchées.
- **Rendre une planche à l'automatique.** Le cadenas avait une porte
  d'entrée sans sortie ; la planche reprend la composition proposée au
  départ, et la mesure de reprise cesse de la compter.
- **Titre d'album modifiable** depuis la barre, la couverture suivant tant
  qu'elle n'a pas de titre à elle.
- **Écran À propos** : version, licence GPL-3.0, notices des licences
  tierces embarquées, et l'attribution GeoNames qu'exige la CC BY 4.0.

### Modifié

- Politique de sécurité de contenu réelle à la place de l'absence de
  politique : plus rien ne peut être chargé depuis le réseau.
- Le linter passe désormais les trois propositions, sur les trois jeux de
  référence et les six formats.

### Sécurité

- La commande qui supprime un album ne peut atteindre qu'un enfant direct du
  dossier de données, liens symboliques résolus des deux côtés. Un dossier
  de photos n'est jamais atteignable depuis l'application.
