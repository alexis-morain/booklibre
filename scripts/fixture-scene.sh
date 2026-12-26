#!/usr/bin/env bash
# Regenerate the committed scene fixture.
#
# Its input is `scene.album.json`, hand-written to hold one of everything a
# spread can be — the half-title, a full-bleed page, an empty caption that must
# produce no object, a verso truncated below its capacity, a declared caption
# band, a text page with a blank line in it, a template nobody knows, the
# colophon. A fixture taken from a real album would cover whatever that album
# happened to contain, and would need photographs nobody else has.
#
# The same committed album is re-derived at each page shape, which is how one
# file covers every format without being composed six times.
#
# Run this whenever the scene changes shape. `parity.test.ts` fails until you
# do, which is the point: a stale fixture is a test of last month's model.
set -euo pipefail
cd "$(dirname "$0")/.."

BIN=./target/release/booklibre
[ -x "$BIN" ] || { echo "construisez d'abord : cargo build --release" >&2; exit 1; }

ALBUM=crates/booklibre-app/src/scene.album.json
OUT=crates/booklibre-app/src/scene.fixture.json

python3 - "$BIN" "$ALBUM" "$OUT" <<'PY'
import json, subprocess, sys, pathlib, tempfile

# The page shapes the raster gate walks, in the same order.
FORMATS = [
    "carre-21",
    "carre-29",
    "carre-30",
    "portrait-a4",
    "paysage-a4",
    "portrait-lettre",
    "paysage-lettre",
    "portrait-a5",
    "paysage-a5",
    "paysage-28x21",
    "portrait-20x25",
]
binaire, album, sortie = sys.argv[1:4]
out = {
    f: json.loads(
        subprocess.check_output([binaire, "--dump-scene", album, "--format", f], text=True)
    )
    for f in FORMATS
}
# Le même album aux légendes agrandies, sur la page courante et la plus petite :
# clé `<format>/<taille>`. Assez pour tenir le port, sans tripler le fichier.
with tempfile.TemporaryDirectory() as d:
    for taille in ["grande", "tres_grande"]:
        a = json.loads(pathlib.Path(album).read_text())
        a["taille_legendes"] = taille
        copie = pathlib.Path(d) / "album.json"
        copie.write_text(json.dumps(a))
        for f in ["carre-21", "paysage-a5"]:
            out[f"{f}/{taille}"] = json.loads(
                subprocess.check_output(
                    [binaire, "--dump-scene", str(copie), "--format", f], text=True
                )
            )
p = pathlib.Path(sortie)
p.write_text(json.dumps(out, indent=1, ensure_ascii=False, sort_keys=True) + "\n")
print(f"{p} : {p.stat().st_size / 1024:.1f} Kio, {len(out)} scènes")
PY
