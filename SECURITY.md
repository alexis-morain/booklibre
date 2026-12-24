# Security policy

Booklibre runs offline: no server, no account, no telemetry, ever. The
application, as published on the releases page, makes at most two network
calls on its own, each only while you leave it on, and one more that you ask
for with a click (sharing a preview, below).
At launch it asks whether a newer version exists: first
`https://booklibre.app/latest.json`, a static file served by Cloudflare, then
the releases feed on GitHub if the site does not answer. What goes out is an
HTTPS request for that one file; what Cloudflare or GitHub sees of it is the
IP address and user agent of that request, nothing of your photographs,
nothing of your album, and no identifier Booklibre invents. Nothing is downloaded or installed
without a click. Preferences (Cmd-comma) turns the check off.

The second call exists only once you have answered "Through Booklibre" to
"How will you print it?", on the welcome screen or in Preferences; until you
answer, and if you answer "Myself", it never goes. Then, once each time the
app opens, the Rust process asks the price server (`prices.booklibre.app`,
a Cloudflare Worker) for its price table: one HTTPS GET for one file, with
no identifier, no header of its own, and not even the country you picked,
which stays on your machine. Cloudflare sees the IP address and user agent of
that request; the Worker logs neither. Which price server a build talks to
is fixed when it is compiled (`BOOKLIBRE_TARIFS_REEL`, a host alone; a debug
build and a release built with `BOOKLIBRE_RELAIS_SANDBOX=1` use the test
one); a build without one never asks the question. The Mac App Store version
has neither the question nor the call. With both switched off, nothing
leaves the machine at all.

Two things you can check rather than take on trust. The interface cannot
reach the network whatever it tries: its content security policy allows
`connect-src 'self' ipc:` and nothing else, so these calls are made by the
Rust process and nowhere else. And reporting a bug opens a
prefilled GitHub page in your browser, on your click; the application uploads
nothing, which is why the same screen offers to copy the report instead.

The command line, built from source, can reach one more host, and only when
you hand it your own key. Its hidden `--devis` flag asks Cloudprinter's API
(`api.cloudprinter.com`) for a quote: what goes out is the key, read from the
`CLOUDPRINTER_SANDBOX_API_KEY` environment variable, the product and paper
codes, the page count, the number of copies and the delivery country, nothing
of your photographs. For that, the engine carries an HTTP client, `ureq`.
The engine also holds code that places the two PDFs on an S3 bucket you name
and orders from Cloudprinter; no flag of the command line runs it, only a
test you start by hand with your own keys.

The source also holds a way to order a printed copy from inside the app,
through a relay: a small server that quotes, takes the payment with Stripe
and places the order with Cloudprinter, so that the app holds no key. Which
relay a build talks to is fixed when it is compiled. Since 1.1, the published
builds for macOS and Windows carry Booklibre's relay, `api.booklibre.app` (a
Cloudflare Worker), and ordering is open for delivery in France; up to 1.0.1
they carried none. A debug build points at a test relay, as does a release built from source with
`BOOKLIBRE_RELAIS_SANDBOX=1`; a release built with `BOOKLIBRE_RELAIS_REEL` set
points at that address. Setting both stops the build.

A build that carries a relay asks it for the list of countries it delivers
to each time you open the Send panel: an HTTPS request from the Rust
process, of which the relay sees the IP address and user agent, nothing of
your album and no identifier. Nothing else goes until you click Order, on a
folder you prepared for Cloudprinter. From then on, and from the Rust
process, never from the interface: the delivery country (and
its state or region where the address requires one), the MD5 checksum and
the size of each of the two PDFs, the book format and its page count; then
the two PDFs themselves, `album-print.pdf` and `album-cover.pdf`, uploaded
to a presigned storage address the relay returns. That is your album, every
photograph in it, at print resolution. The relay answers with an order
number and a read secret, kept in `commande.json` in the app's data folder
and never shown to the interface; later calls about that order (its state,
opening the payment, cancelling, giving up) send the number and the secret,
nothing else. Never sent by the app: your card, your name, your address,
your e-mail or phone number. You type those on Stripe's page, in your own
browser.

The third call is sharing a preview. In the Send panel, "Share a preview"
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
