#!/usr/bin/env bash
# Une marque en SVG, tout le reste en une commande.
#
# L'icône de l'app était encore celle de Tauri : dans le Dock, dans le DMG,
# et donc dans chaque capture d'écran qui circulera. Le fond est un
# arbitrage, la mécanique n'en est pas un : ce script produit l'.icns,
# l'.ico, les PNG du bundle, le favicon du site et l'image sociale depuis
# un fichier source unique.
#
#   scripts/icone.sh design/marques/coupe.svg
#
# Changer de marque, une fois le choix fait, coûte exactement cette ligne.
# Prérequis : rsvg-convert (brew install librsvg) et npm install fait.
set -euo pipefail
cd "$(dirname "$0")/.."

SRC="${1:-design/marques/coupe.svg}"
[ -f "$SRC" ] || { echo "marque introuvable : $SRC" >&2; exit 2; }
command -v rsvg-convert >/dev/null || {
  echo "rsvg-convert absent : brew install librsvg" >&2; exit 2; }

OUT="design/rendu"
mkdir -p "$OUT"

# 1024 px : la source que `tauri icon` décline en .icns, .ico et en tous les
# PNG du bundle, Windows compris. Une seule taille à produire ici.
rsvg-convert -w 1024 -h 1024 "$SRC" -o "$OUT/icone-1024.png"

# Le favicon du site : 32 px, la taille où la marque doit encore tenir.
rsvg-convert -w 32 -h 32 "$SRC" -o "$OUT/favicon-32.png"
rsvg-convert -w 180 -h 180 "$SRC" -o "$OUT/apple-touch-icon.png"

# L'image sociale, 1200 × 630 : la marque centrée sur le papier, pas
# étirée. rsvg-convert ne recadre pas, donc la marque est rendue au carré
# puis posée sur un fond à la bonne forme.
rsvg-convert -w 630 -h 630 "$SRC" -o "$OUT/social-carre.png"
python3 - "$OUT" <<'PY'
import sys
from pathlib import Path
try:
    from PIL import Image
except ImportError:
    print("Pillow absent : image sociale sautée", file=sys.stderr)
    raise SystemExit(0)
out = Path(sys.argv[1])
marque = Image.open(out / "social-carre.png").convert("RGB")
fond = Image.new("RGB", (1200, 630), (246, 242, 233))
fond.paste(marque, ((1200 - 630) // 2, 0))
fond.save(out / "social-1200x630.png")
print(f"  image sociale : {out / 'social-1200x630.png'}")
PY

# Le jeu du bundle, par l'outil de Tauri : il écrit dans src-tauri/icons,
# exactement les fichiers que tauri.conf.json déclare. Le jeu iOS part dans
# un dossier à part, sur le papier de la marque (#F6F2E9) : l'iPhone masque
# lui-même les coins, et un fond blanc y laissait un liseré autour du carré
# arrondi du Mac.
IOS_TMP="$(mktemp -d)"
trap 'rm -rf "$IOS_TMP"' EXIT
(cd crates/booklibre-app && npx tauri icon "../../$OUT/icone-1024.png")
(cd crates/booklibre-app && npx tauri icon "../../$OUT/icone-1024.png" \
  -o "$IOS_TMP" --ios-color "#F6F2E9" >/dev/null)
# L'iPhone (i2) : le jeu iOS va dans le catalogue du projet Xcode, aplati en
# RVB. App Store Connect refuse une icône qui porte un canal alpha, même
# opaque (ITMS-90717), et `tauri icon` en laisse un.
python3 - "$IOS_TMP/ios" \
  crates/booklibre-app/src-tauri/gen/apple/Assets.xcassets/AppIcon.appiconset <<'PY'
import glob, os, sys
from PIL import Image
src, dst = sys.argv[1:]
for f in sorted(glob.glob(os.path.join(src, "*.png"))):
    i = Image.open(f).convert("RGBA")
    fond = Image.new("RGB", i.size, (0xF6, 0xF2, 0xE9))
    fond.paste(i, mask=i.split()[3])
    fond.save(os.path.join(dst, os.path.basename(f)))
PY
# `tauri icon` écrit aussi les jeux Android et iOS à côté du bureau : ils ne
# partent nulle part d'ici (l'iOS vit dans gen/apple, ci-dessus).
rm -rf crates/booklibre-app/src-tauri/icons/android crates/booklibre-app/src-tauri/icons/ios

echo "icône : $SRC → crates/booklibre-app/src-tauri/icons et $OUT"
