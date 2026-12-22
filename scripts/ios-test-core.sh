#!/usr/bin/env bash
# Le moteur sur iOS (i1) : `booklibre-core` construit pour le simulateur, ses
# tests exécutés dans un iPhone du simulateur, puis le PDF de fixture comparé
# octet pour octet à celui du Mac.
#
#   ./scripts/ios-test-core.sh            tout
#   ./scripts/ios-test-core.sh <filtre>   seulement les tests dont le nom contient <filtre>
#
# Le simulateur : `BOOKLIBRE_SIM_UDID` s'il est posé, sinon un appareil
# « Booklibre iPhone 16 » sur le runtime iOS 26.5, créé au premier passage
# (le runtime doit être installé, Xcode → Settings → Components). La CI ne
# lance pas ce script : elle construit seulement (job `ios` de check.yml).
#
# Les tests qui n'ont pas de sens sur un iPhone (le pont et le marqueur de
# l'app ouverte, le dossier personnel du Mac) sont marqués `ignore` sous iOS
# avec leur raison ; les bancs et les tests qui lisent des chemins du Mac ne
# sont pas compilés pour iOS.
set -euo pipefail
cd "$(dirname "$0")/.."

[ "$(uname -s)" = Darwin ] || { echo "ios-test-core.sh : macOS seulement (Xcode, simctl)" >&2; exit 1; }

export IPHONEOS_DEPLOYMENT_TARGET=17.0
CIBLE=aarch64-apple-ios-sim
RUNTIME=com.apple.CoreSimulator.SimRuntime.iOS-26-5
TYPE=com.apple.CoreSimulator.SimDeviceType.iPhone-16
NOM="Booklibre iPhone 16"
FILTRE="${1:-}"

rustup target add aarch64-apple-ios "$CIBLE" >/dev/null

# 1. Construire, et relever les exécutables de test.
echo "› construction des tests pour $CIBLE"
EXES=()
while IFS= read -r ligne; do
  EXES+=("$ligne")
done < <(cargo test -p booklibre-core --target "$CIBLE" --no-run --message-format=json 2>/dev/null |
  python3 -c '
import json, sys
for l in sys.stdin:
    try:
        m = json.loads(l)
    except ValueError:
        continue
    if m.get("reason") == "compiler-artifact" and m.get("executable") and m["profile"]["test"]:
        print(m["executable"])
')
[ "${#EXES[@]}" -gt 0 ] || { echo "aucun exécutable de test : la construction a échoué ?" >&2;
  cargo test -p booklibre-core --target "$CIBLE" --no-run; exit 1; }

# 2. Le simulateur.
UDID="${BOOKLIBRE_SIM_UDID:-}"
if [ -z "$UDID" ]; then
  UDID="$(xcrun simctl list devices -j | python3 -c '
import json, sys
d = json.load(sys.stdin)["devices"].get(sys.argv[1], [])
print(next((x["udid"] for x in d if x["name"] == sys.argv[2] and x.get("isAvailable", True)), ""))
' "$RUNTIME" "$NOM")"
fi
if [ -z "$UDID" ]; then
  echo "› création de « $NOM » ($RUNTIME)"
  UDID="$(xcrun simctl create "$NOM" "$TYPE" "$RUNTIME")"
fi
# Un simulateur que ce script démarre, il l'éteint en partant ; un simulateur
# déjà allumé reste allumé.
if ! xcrun simctl list devices booted | grep -q "$UDID"; then
  trap 'xcrun simctl shutdown "$UDID" >/dev/null 2>&1 || true' EXIT
fi
xcrun simctl bootstatus "$UDID" -b >/dev/null
echo "› simulateur $UDID"

# 3. Les tests, binaire par binaire. `simctl spawn` rend le code de sortie du
#    test ; les variables `SIMCTL_CHILD_*` arrivent au processus sans préfixe.
ECHECS=0
for exe in "${EXES[@]}"; do
  echo "› $(basename "$exe")"
  if [ -n "$FILTRE" ]; then
    xcrun simctl spawn "$UDID" "$exe" "$FILTRE" || ECHECS=$((ECHECS + 1))
  else
    xcrun simctl spawn "$UDID" "$exe" || ECHECS=$((ECHECS + 1))
  fi
done

# 4. Ce que le simulateur laisse lire des polices du système.
LIB="$(printf '%s\n' "${EXES[@]}" | grep '/booklibre_core-' | head -1)"
xcrun simctl spawn "$UDID" "$LIB" sur_ios_seul_le_dossier_du_systeme --nocapture 2>&1 |
  grep 'relevé ios' || true

# 5. Le PDF de fixture : même date, même fuseau, le Mac puis l'iPhone, puis cmp.
SORTIE="$(mktemp -d "${TMPDIR:-/tmp}/booklibre-ios-determinisme.XXXXXX")"
EPOCH=1766400000
echo "› PDF de fixture, Mac puis simulateur ($SORTIE)"
BOOKLIBRE_PDF_DETERMINISME="$SORTIE" SOURCE_DATE_EPOCH="$EPOCH" \
  cargo test -q -p booklibre-core --lib le_pdf_de_fixture_est_le_meme_partout >/dev/null
SIMCTL_CHILD_BOOKLIBRE_PDF_DETERMINISME="$SORTIE" SIMCTL_CHILD_SOURCE_DATE_EPOCH="$EPOCH" \
  SIMCTL_CHILD_TZ="${TZ:-$(readlink /etc/localtime | sed 's|.*zoneinfo/||')}" \
  xcrun simctl spawn "$UDID" "$LIB" le_pdf_de_fixture_est_le_meme_partout >/dev/null
if cmp "$SORTIE/fixture-macos.pdf" "$SORTIE/fixture-ios.pdf"; then
  echo "  identiques : $(wc -c <"$SORTIE/fixture-macos.pdf" | tr -d ' ') octets, $(shasum -a 256 "$SORTIE/fixture-macos.pdf" | cut -c1-16)…"
else
  echo "  LES DEUX PDF DIFFÈRENT ($SORTIE)" >&2
  ECHECS=$((ECHECS + 1))
fi

if [ "$ECHECS" -gt 0 ]; then
  echo "ios-test-core.sh : $ECHECS échec(s)" >&2
  exit 1
fi
echo "ios-test-core.sh : vert"
