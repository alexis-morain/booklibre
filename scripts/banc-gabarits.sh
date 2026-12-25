#!/usr/bin/env bash
# The generated-template bench, end to end: compose the three reference sets
# on every page format (with the two alternative proposals beside each
# album), then let the linter judge every enumerated combination by
# substitution (`--banc-gabarits`). The verdict lands in
# .albums/banc/rapport.json; its `verts` array is what `gabarit::RETENUS`
# declares, pasted by hand so the review reads the decision.
#
# Fresh directories every run: album.origin.json is never rewritten, and a
# bench measuring today's candidates against last month's composition would
# lie quietly.
set -euo pipefail
cd "$(dirname "$0")/.."

TESTSETS="${BOOKLIBRE_TESTSETS:-$HOME/Pictures/booklibre-testsets}"
FICHES="crates/booklibre-core/fiches"

cargo build --release

FORMATS="carre-21 carre-29 carre-30 portrait-a4 paysage-a4 portrait-lettre paysage-lettre portrait-a5 paysage-a5 paysage-28x21 portrait-20x25"
DIRS=()
for set in corse-2013 mauritanie-2019 random-2024; do
  # Sans les photos, le banc compose depuis leurs fiches (`--depuis-fiches`),
  # comme `check.sh` : l'audit mesure alors par le relevé que l'album porte,
  # les mêmes chiffres que les vignettes auraient donnés.
  if [ ! -d "$TESTSETS/$set" ] && [ ! -f "$FICHES/$set.json" ]; then
    echo "jeu absent : $set (ni photos, ni fiches)" >&2
    exit 1
  fi
  for format in $FORMATS; do
    out=".albums/banc/$set-$format"
    rm -rf "$out"
    if [ -d "$TESTSETS/$set" ]; then
      echo "compose : $set en $format"
      ./target/release/booklibre "$TESTSETS/$set" -o "$out" --format "$format" \
        --variantes >/dev/null 2>&1
    else
      echo "compose : $set en $format (depuis les fiches)"
      ./target/release/booklibre --depuis-fiches "$FICHES/$set.json" -o "$out" \
        --format "$format" --variantes >/dev/null 2>&1
    fi
    DIRS+=("$out")
  done
done

./target/release/booklibre --banc-gabarits "${DIRS[@]}" > .albums/banc/rapport.json
python3 - <<'EOF'
import json
r = json.load(open('.albums/banc/rapport.json'))
print(f"{r['candidats']} candidats droits + {r['candidats_carnet']} carnets, "
      f"{r['albums']} albums, jeux : {len(r['jeux'])}")
print(f"verts : {len(r['verts'])} droits + {len(r['verts_carnet'])} carnets, "
      f"recalés : {r['recales']}, sans essai : {r['sans_essai']}, "
      f"jeu manquant : {r['jeu_manquant']}")
print("RETENUS :")
for v in r['verts']:
    print(f'    "{v}",')
print("RETENUS_CARNET :")
for v in r['verts_carnet']:
    print(f'    "{v}",')
EOF
echo "rapport : .albums/banc/rapport.json"
