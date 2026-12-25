# Security policy

Booklibre runs offline: no server, no account, no telemetry, ever. The
application, as published on the releases page, makes one network call on its
own, only while you leave it on. The others follow something you do: opening
the Send panel, ordering a book, sharing a preview (all below).
At launch it asks whether a newer version exists: first
`https://booklibre.app/latest.json`, a static file served by Cloudflare, then
the releases feed on GitHub if the site does not answer. What goes out is an
HTTPS request for that one file; what Cloudflare or GitHub sees of it is the
IP address and user agent of that request, nothing of your photographs,
nothing of your album, and no identifier Booklibre invents. Nothing is downloaded or installed
without a click. Preferences (Cmd-comma) turns the check off.

With that check off, nothing leaves the machine until you open the Send panel.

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

The attack surface is the files it reads (your images, `album.json`) and the
files it writes (PDF, thumbnails). A crafted image or album file that crashes
the app is a bug; one that executes code or reads files outside the album
folder is a security problem, and so is anything that makes a photograph or a
path leave the machine outside that one click on Order, or on
Share a preview.

Report security problems privately, by e-mail to
[security@booklibre.app](mailto:security@booklibre.app) or through
[GitHub security advisories](https://github.com/alexis-morain/booklibre/security/advisories/new),
not in a public issue. You will get an answer within 48 hours and a fix as
fast as one person can write it, in the next release. There is no bug bounty:
this is free software maintained by one person, and the reward on offer is a
prompt fix and your name in the release notes if you want it there.
