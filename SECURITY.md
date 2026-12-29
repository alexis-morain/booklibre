# Security policy

Booklibre runs offline: no server, no account, no telemetry, ever. The
application, as published on the releases page, makes one network call on its
own, only while you leave it on. The others follow something you do: opening
the Send panel, ordering a book, sharing a preview, downloading a map
background (all below).
At launch it asks whether a newer version exists: first
`https://booklibre.app/latest.json`, a static file served by Cloudflare, then
the releases feed on GitHub if the site does not answer. What goes out is an
HTTPS request for that one file; what Cloudflare or GitHub sees of it is the
IP address and user agent of that request, nothing of your photographs,
nothing of your album, and no identifier Booklibre invents. Nothing is downloaded or installed
without a click. Preferences (Cmd-comma) turns the check off.

With that check off, nothing leaves the machine until you open the Send panel
or click Download in the Map panel.

Two things you can check rather than take on trust. The interface cannot
reach the network whatever it tries: its content security policy allows
`connect-src 'self' ipc:` and nothing else, so these calls are made by the
Rust process and nowhere else. And reporting a bug opens a
prefilled GitHub page in your browser, on your click; the application uploads
nothing, which is why the same screen offers to copy the report instead.

The application can order a printed copy from inside the app,
through a relay: a small server that quotes, receives the PDF and creates the
checkout page at Peecho, who sells, prints and ships the book, so that the app
holds no key. Which
relay a build talks to is fixed when it is compiled. Since 1.1, the published
builds for macOS and Windows carry Booklibre's relay, `api.booklibre.app` (a
Cloudflare Worker), which says which countries are open; up to 1.0.1
they carried none. A debug build points at a test relay, as does a release built from source with
`BOOKLIBRE_RELAIS_SANDBOX=1`; a release built with `BOOKLIBRE_RELAIS_REEL` set
points at that address. Setting both stops the build.

A build that carries a relay asks it for the books and countries it opens
each time you open the Send panel: an HTTPS request from the Rust process, of
which the relay sees the IP address and user agent, nothing of your album and
no identifier. In Order, each choice asks for a price: the book format, the
binding, the page count and the country. Nothing else goes until you confirm,
on a screen that says who receives what. From then on, and from the Rust
process, never from the interface: those same four values, the language of the
app, the MD5 checksum and the size of the PDF, and the page numbers and
resolution of any page you agreed to print below 250 ppi; then the PDF itself,
uploaded to a presigned storage address the relay returns; then the title you
left for the spine, with its two colours. That PDF is your album, every
photograph in it, at print resolution. Peecho receives the spine title when the
checkout page opens, and fetches the PDF once the book is paid.

The relay answers with an order number and a read secret, kept in
`commande.json` in the app's data folder with the upload address and the
address of the checkout page while they are of use; none of them is shown to
the interface or written to the log. Later calls about that order send the
number and the secret. The app opens the checkout page only if its address has
the exact shape of Peecho's. Never sent by the app: your card, your name, your
address, your e-mail or phone number. You type those on Peecho's page, in your
own browser.

A map can take a detailed background (relief, roads, names). Choosing it sends
nothing: the Map panel says what is missing and who provides it, and the Rust
process calls only when you click Download. It then asks two services for the
map tiles of the area shown: `tiles.openfreemap.org` (OpenFreeMap) and
`s3.amazonaws.com/elevation-tiles-prod` (Terrain Tiles, hosted by Amazon). Each
sees the IP address, a user agent that says Booklibre, and the tile numbers,
so the area of the map; never your photographs, the names or positions of your
places, or an identifier. At most 200 tiles per map, 50 MB and four requests at
a time; you can cancel. What comes back is treated as untrusted: sizes and
decompression are bounded. The result is one file in the album's `cartes`
folder, read offline from then on: opening, printing and exporting never
download anything. The Mac App Store version does the same.

The last one is sharing a preview. In the Send panel, "Share a preview"
puts the spreads of your album online as JPEG images behind a link, on
Booklibre's preview server (`share-api.booklibre.app`, a Cloudflare Worker,
with the images kept in a Cloudflare R2 bucket). Nothing goes until you click
that button, and only after the panel has told you who will see what: anyone
who has the link sees every page, captions, dates and places included. What
goes out, from the Rust process and never from the interface (whose content
security policy is unchanged): one JPEG per spread, about 2,000 pixels wide,
drawn from the preview PDF and stripped of every metadata segment (no EXIF, no
GPS, no profile; the Rust side removes them and checks the file the way the
server does), the cover, a 1,200 by 630 image for link previews, the album
title, the number of spreads, and a random installation identifier (a UUID
made on your machine, which the server keeps only as a hash, to count
previews). Your original photographs never go. The server returns an
identifier, which makes the link, and a management token, kept in
`apercus.json` in the app's data folder (readable by you alone) and never
written to `album.json`, to the export manifest, to a bug report or to the
interface; "Update" and "Delete" send it as a bearer token. The link expires
after 30 days, and each update renews it. When you open the panel on an album
whose preview you made here, the app asks the server for its state, once. An
album folder copied to another computer carries the link, not the token: it
cannot update or delete the preview. If the token is lost, the preview stays
online until it expires. Deleting removes it from Booklibre's servers, not a
copy someone already saw. The Mac App Store version has no such button and its
binary carries no such address; a build without `BOOKLIBRE_APERCU_REEL` (a debug
build and a release built with `BOOKLIBRE_RELAIS_SANDBOX=1` use the test server)
has no button either.

The source also holds a client that keeps your albums in step between your own
devices, through a Booklibre account. No published build carries it: the
server's address is fixed at compile time (`BOOKLIBRE_SYNC_REEL`, a host
alone; a debug build and a release built with `BOOKLIBRE_RELAIS_SANDBOX=1` use
the test server), and a build without one has no sync at all. Where it exists,
the app stays whole without an account, and these calls too are made by the
Rust process, never by the interface. What goes out once you are signed in and
synchronise an album: your e-mail address and the six-digit code you received,
the language of that e-mail, a name for the device and its system (macOS,
Windows or iOS), the album (`album.json`, captions, dates and places included)
and the original files of the photographs it uses, unchanged, with their EXIF
data and GPS position. Only the photographs shown on a page or on the cover go
out: an adjustment naming another photograph of the folder is left out of the
album sent, and dropped from an album received. Nothing is sent until you have
agreed for this very account, to the current terms, and an album enters an account only when you ask
for it, never on its own because you signed in. If even one photograph the album
already showed, or had a fingerprint for, is no longer the file it knew, because
it was retouched elsewhere or because the folder is another one, nothing leaves
until you have confirmed it; opening or saving the album does not count as
confirming. A photograph you add, or that a new composition brings in, is not
asked about again: you have just seen it enter the book. Each photograph is
named by its SHA-256 fingerprint, checked again just before it leaves and on
arrival; a name sent by the server never becomes a path without passing the
same confinement as an album file. Photographs only travel to and from the
service's own storage account, in the European Union, whatever address the
server gives. A HEIC or RAW file announcing more than 178 million pixels is
refused by the synchronisation before it is decoded, as the other formats
already are.

The session token lives in the system's keychain and nowhere else: the login
Keychain on macOS (not synchronised to iCloud), the Keychain on iOS (this
device only, never in a backup restored elsewhere), Credential Manager on
Windows. On Linux the client refuses to sign in. It is never written to
`album.json`, to `synchro.json` (the file beside the album that remembers the
last common version), to the export manifest, to a log or to a bug report.
Signing out empties the keychain first, even offline; a session refused by the server
does the same, and leaves your albums where they are.

The attack surface is the files it reads (your images, `album.json`) and the
files it writes (PDF, thumbnails). A crafted image or album file that crashes
the app is a bug; one that executes code or reads files outside the album
folder is a security problem, and so is anything that makes a photograph or a
path leave the machine outside that one click on Order, on
Share a preview, or an album you chose to synchronise.

Report security problems privately, by e-mail to
[security@booklibre.app](mailto:security@booklibre.app) or through
[GitHub security advisories](https://github.com/alexis-morain/booklibre/security/advisories/new),
not in a public issue. You will get an answer within 48 hours and a fix as
fast as one person can write it, in the next release. There is no bug bounty:
this is free software maintained by one person, and the reward on offer is a
prompt fix and your name in the release notes if you want it there.
