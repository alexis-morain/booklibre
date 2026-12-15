#!/usr/bin/env bash
# The whole gate in one command: what CI runs, runnable locally.
# Order matters: the release binary must exist before the Vitest parity
# test, which executes it (and skips silently when it is missing).
set -euo pipefail
cd "$(dirname "$0")/.."

# The gate reads its own reports with python. python3 everywhere, except the
# Windows runner, where the interpreter only answers to python — resolved
# once, refused loudly when neither name exists.
PY="$(command -v python3 || command -v python || true)"
if [ -z "$PY" ]; then
  echo "python introuvable : le gate s'en sert pour lire ses rapports" >&2
  exit 1
fi

# La version vit à quatre endroits et la release la prend du tag seul : le
# gate refuse qu'elles divergent, avant qu'un tag ne le découvre.
"$PY" scripts/versions.py

# Le normaliseur d'ornements ramène un SVG de Commons dans le sous-ensemble
# du pack. Ses tests sont en bibliothèque standard, donc ils tournent partout.
"$PY" scripts/ornement-normaliser.py --test

# L'envoi au Mac App Store (mas.sh valider|envoyer) : ce qui se teste sans
# réseau ni clé, en bibliothèque standard aussi.
"$PY" scripts/asc-envoi.py --test

cargo build --release
# L'app est aussi le serveur MCP (I-s1) : lancée avec `--mcp`, elle sert sur
# stdio sans rien démarrer de Tauri, et part dès que stdin se ferme. L'essai
# porte sur l'exécutable release, donc sous Windows sur le sous-système
# « windows » (pas de console) que la release publie : c'est là que des
# tubes hérités pourraient ne pas suivre.
app_exe="target/release/booklibre-app"
[ -f "$app_exe" ] || app_exe="$app_exe.exe"
"$PY" scripts/serveur-mcp-sonde.py --outils 52 -- "$app_exe" --mcp
# Le serveur MCP compris : `crates/booklibre-mcp/tests/serveur.rs` lance le
# binaire et lui parle en stdio, outil par outil, refus compris.
cargo test --workspace
# Le pont vers l'app ouverte (I-s2), rejoué sur l'app lancée avec `--mcp` : le
# serveur y est un second processus du même exécutable que la fenêtre.
# `--workspace` et non `-p` : les mêmes fonctionnalités que la ligne d'au-dessus,
# donc rien à recompiler (sous Windows, `-p` refaisait tout l'arbre).
BOOKLIBRE_MCP_APP="$PWD/$app_exe" cargo test --workspace --test pont
# La parité des gestes d'édition, côté Rust (V2-s1) : `booklibre_core::edition`
# rejoue les vecteurs de `crates/booklibre-core/tests/parite/*.json`, que le
# test vitest `parite-edition.test.ts` (plus bas) tient égaux à ce que produit
# `edits.ts`. Déjà dans `cargo test --workspace` ; nommée ici pour qu'on la voie
# au journal du gate et qu'elle ne disparaisse pas d'une réorganisation.
cargo test -p booklibre-core --test parite

# L'actif de carte (P-s4) se recompile à l'octet près à partir de Natural Earth.
# Les fichiers bruts (40 Mo) ne sont pas dans le dépôt : sans eux, le test
# `l_actif_correspond_a_sa_provenance` (dans cargo test) tient l'empreinte écrite
# dans assets/carte/SOURCE.md, et ce pas-ci le dit au lieu de se taire.
NE="${BOOKLIBRE_NATURAL_EARTH:-$HOME/Documents/08_IA/02_Outputs/Booklibre/travail/natural-earth}"
if [ -d "$NE/ne_10m_coastline" ]; then
  ./scripts/carte.sh verifier "$NE"
else
  echo "carte : recompilation sautée (Natural Earth absent de $NE), l'empreinte de SOURCE.md a été vérifiée par cargo test"
fi

# Album linter as a non-regression gate: recompose the reference sets with
# today's code, then audit. A Composer change that raises a counter fails
# here before it ships. It never skips: with the photos it composes from
# them, without them it composes from their fiches, and where both are at
# hand it asserts the two give the same album to the byte.
TESTSETS="${BOOKLIBRE_TESTSETS:-$HOME/Pictures/booklibre-testsets}"
FICHES="crates/booklibre-core/fiches"
for set in corse-2013 mauritanie-2019 random-2024; do
  # No fiches, no linter, and that is a failure rather than a tolerance: the
  # album linter is the Composer's non-regression gate, and a gate that
  # steps aside is not a gate.
  if [ ! -f "$FICHES/$set.json" ]; then
    echo "fiches manquantes pour $set : ./scripts/fiches.sh les régénère" >&2
    exit 1
  fi
  out=".albums/check/$set"
  temoin=""
  # From scratch, every time. album.origin.json is never rewritten, being
  # the reprise's reference: composing into a folder an earlier run left
  # behind measures today's album against last month's proposal, and the
  # reprise then reads a hand correction nobody ever made.
  rm -rf "$out"
  if [ -d "$TESTSETS/$set" ]; then
    ./target/release/booklibre "$TESTSETS/$set" -o "$out" --format carre-21 \
      --variantes >/dev/null 2>&1
    # The same album again, composed from the versioned fiches. One assertion
    # doing two jobs: it is this feature's own test, and it is the freshness
    # test of the fiches, exactly as the scene fixture is for the geometry
    # dump. Both compositions run in the same minute, so the colophon's
    # « composé le » date is the same on both sides.
    temoin=".albums/check/$set-fiches"
    rm -rf "$temoin"
    ./target/release/booklibre --depuis-fiches "$FICHES/$set.json" -o "$temoin" \
      --format carre-21 --variantes >/dev/null 2>&1
    "$PY" scripts/identite-fiches.py "$out" "$temoin" "$set"
    # Le seul album de la boucle qui porte de vraies photographies, donc le
    # seul dont on peut tirer un PDF 300 dpi. Le plus léger des trois est
    # gardé pour la sonde d'imposition, plus bas.
    if [ "$set" = "mauritanie-2019" ]; then AVEC_PHOTOS="$out"; fi
  else
    ./target/release/booklibre --depuis-fiches "$FICHES/$set.json" -o "$out" \
      --format carre-21 --variantes >/dev/null 2>&1
    echo "linter $set : composé depuis les fiches, les photos n'étant pas là"
  fi
  if ! ./target/release/booklibre --audit -o "$out" > "$out/audit.json"; then
    echo "audit : compteurs au-dessus des seuils sur $set" >&2
    "$PY" -c "
import json
r = json.load(open('$out/audit.json'))
for k, c in r['compteurs'].items():
    seuil = c.get('seuil')
    if seuil is None:
        # Un compteur sans seuil avertit et ne décide pas : il n'est jamais
        # la cause du rouge, mais il fait partie de ce qu'on lit ici.
        if c['count']:
            print(f\"  {k}: {c['count']} (avertit)\")
    elif c['count'] > seuil:
        print(f\"  {k}: {c['count']} (seuil {seuil})\")" >&2
    exit 1
  fi
  # What the linter measured, and on what. An audit that starts from the
  # fiches says so in its report; relaying it here is the whole difference
  # between a green and a green somebody can weigh.
  "$PY" -c "
import json
r = json.load(open('$out/audit.json'))
for n in r.get('notes', []):
    print(f'  {n}')"
  # Same album is not the same verdict, and the verdict is what this gate
  # exists for. A fiche can go stale without moving a single spread and still
  # move a counter — colorsig feeds the doublon rule, which no spread reads —
  # so the two linters are compared, not only the two albums they read.
  if [ -n "$temoin" ]; then
    # || true : a counter may cross its threshold on the fiches side only,
    # and that story belongs to the comparison below, not to a silent set -e.
    ./target/release/booklibre --audit -o "$temoin" > "$temoin/audit.json" || true
    "$PY" -c "
import json, sys
a = json.load(open('$out/audit.json'))['compteurs']
b = json.load(open('$temoin/audit.json'))['compteurs']
ecarts = [f\"  {k} : {a[k]['count']} depuis les photos, {b[k]['count']} depuis les fiches\"
          for k in a if a[k]['count'] != b[k]['count']]
if ecarts:
    print('verdict $set : le linter ne dit pas la même chose des deux côtés', file=sys.stderr)
    print(chr(10).join(ecarts), file=sys.stderr)
    print('  ./scripts/fiches.sh', file=sys.stderr)
    sys.exit(1)"
    echo "verdict $set : mêmes compteurs depuis les photos et depuis les fiches"
  fi
  # A freshly composed album has been corrected by nobody, so the reprise
  # must read exactly zero. It fails here if the composer stopped laying
  # down its reference, or if the diff started seeing corrections in an
  # untouched book.
  if ! ./target/release/booklibre --reprise -o "$out" > "$out/reprise.json"; then
    echo "reprise : l'album neuf de $set ne mesure pas zéro" >&2
    exit 1
  fi
  "$PY" -c "
import json, sys
r = json.load(open('$out/reprise.json'))
if r['planches_touchees'] != 0:
    print(f\"  reprise {r['planches_touchees']} planches sur un album neuf\", file=sys.stderr)
    sys.exit(1)"
  # The two proposals shown beside the album go through the same linter:
  # an option the composer offers is an album somebody will print, and a
  # variant green nowhere is a variant that must not be offered.
  for v in autre-rythme resserree; do
    cp "$out/album.$v.json" "$out/album.json"
    if ! ./target/release/booklibre --audit -o "$out" > "$out/audit-$v.json"; then
      echo "audit : la variante $v de $set passe un seuil" >&2
      "$PY" -c "
import json
r = json.load(open('$out/audit-$v.json'))
for k, c in r['compteurs'].items():
    seuil = c.get('seuil')
    if seuil is None:
        # Un compteur sans seuil avertit et ne décide pas : il n'est jamais
        # la cause du rouge, mais il fait partie de ce qu'on lit ici.
        if c['count']:
            print(f\"  {k}: {c['count']} (avertit)\")
    elif c['count'] > seuil:
        print(f\"  {k}: {c['count']} (seuil {seuil})\")" >&2
      exit 1
    fi
  done
  cp "$out/album.demandee.json" "$out/album.json"
  echo "audit $set : ok (3 propositions)"
done

# Le Composer sous et sur le seuil du petit dossier (25) : les trois jeux
# font plus de 500 photos, et ce chemin-là n'était gardé par rien. Une fiche
# tronquée suffit, pas une photo de plus.
"$PY" scripts/petit-dossier.py "$FICHES/corse-2013.json" .albums/check/petit-dossier

# PDF → PNG : le rendu réel de chaque gabarit, rasterisé et vérifié case
# par case sur les six formats. macOS seulement (sips) et Pillow requis ;
# ailleurs le test passe son tour en le disant.
if command -v sips >/dev/null && "$PY" -c "import PIL" 2>/dev/null; then
  "$PY" scripts/pdf-png.py
  # L'encre d'un ornement tombe dans sa boîte, lue sur le papier. Le pli, la
  # coupe et le prévol ne mesurent jamais que le rectangle ; pour un ornement
  # c'est un invariant, pas une approximation, et il se vérifie au raster.
  "$PY" scripts/ornement-encre.py
  # Les quatre coins d'une case carnet inclinée (C-s1), et son bord blanc, lus
  # sur le papier : une case qui ne se rogne jamais n'a que la géométrie pour
  # garantir qu'elle est où le prévol la croit.
  "$PY" -W ignore scripts/carnet-encre.py
  # L'encre de la feuille de couverture, pas seulement ses cotes : la
  # première encrée, la photo de quatrième dans son cadre, son texte sous
  # elle, le mors nu. Le mutant tourne sur le même raster (1.2-d).
  "$PY" scripts/couverture-encre.py target/release/booklibre --avec-mutant
  # Le fond de page (F-s1), lu sur le papier : l'aplat couvre sa page fond
  # perdu compris et change au pli, l'encre par défaut d'un bloc et d'un
  # ornement posés sur du noir est claire, le fichier passe PDF/A-2b et le
  # prévol Cloudprinter n'y gagne aucun défaut. Mutant dans la foulée.
  "$PY" scripts/fond-de-page.py target/release/booklibre
else
  echo "pdf-png : sauté (sips ou Pillow absent)"
fi

# L'imposition en pages simples, lue sur le papier. Le même album sort en
# planches doubles et en pages simples, et chaque page doit coïncider avec la
# moitié de planche dont elle vient. Le mutant tourne dans la foulée, sur le
# même rendu : une sonde qu'on ne prouve pas mordante ne mesure rien.
#
# Il faut de vraies photographies — un tirage 300 dpi n'existe pas sans elles —
# donc ce bloc ne tourne que là où les jeux de test sont posés, jamais en CI.
if [ -n "${AVEC_PHOTOS:-}" ] && "$PY" -c "import pypdfium2, PIL" 2>/dev/null; then
  "$PY" scripts/pages-simples.py "$AVEC_PHOTOS" --avec-mutant
elif [ -n "${AVEC_PHOTOS:-}" ]; then
  echo "pages-simples : sauté (pypdfium2 absent : python3 -m pip install --user --break-system-packages pypdfium2)"
else
  echo "pages-simples : sauté (pas de photos, un tirage 300 dpi en demande)"
fi

cd crates/booklibre-app
npx tsc --noEmit
# La parité des gestes d'édition, côté TypeScript : les vecteurs committés
# doivent être ce que `edits.ts` produit aujourd'hui. Un geste modifié sans
# `npm run parite` rougit ici ; un geste modifié d'un seul côté, au pas Rust
# plus haut. Déjà dans `vitest run` ; nommée pour la même raison.
npx vitest run src/parite-edition.test.ts
npx vitest run
# Le bundle Vite, celui que `tauri build` embarque : la release était le
# premier et le seul endroit où il se construisait, donc une panne de build
# ne se découvrait qu'au moment de publier.
npx vite build --logLevel warn
