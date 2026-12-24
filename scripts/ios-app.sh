#!/usr/bin/env bash
# L'app sur iPhone (i2) : la coquille Tauri construite pour le simulateur,
# sans signature, puis installée et ouverte dans un iPhone du simulateur.
#
#   ./scripts/ios-app.sh construire            Booklibre.app pour le simulateur
#   ./scripts/ios-app.sh lancer [capture.png]  construire, installer, ouvrir, capturer
#
# Pourquoi pas `tauri ios build --target aarch64-sim` tout court : le CLI
# (cargo-mobile2) refuse de construire pour le simulateur tant qu'aucun
# runtime n'atteint la version du SDK d'Xcode (Xcode 27.3 demande un runtime
# 27.3, ~8 Go), alors qu'Xcode, lui, construit très bien avec le SDK 27.3 une
# app iOS 17 qui tourne sur le runtime 26.5. Le script garde donc le CLI pour
# ce qu'il fait seul (le frontend, l'Info.plist fusionné, les options que la
# phase « Build Rust Code » du projet lui demande), en `--open` : il sert ses
# options et attend. Un faux `open` en tête du PATH l'empêche d'ouvrir Xcode.
# Puis `xcodebuild` construit, sans signature, et le CLI est arrêté.
#
# Le simulateur : `BOOKLIBRE_SIM_UDID`, sinon « Booklibre iPhone 16 » sur le
# runtime iOS 26.5, créé au besoin (le même que ios-test-core.sh). La CI
# (job `ios` de check.yml) lance `construire` seulement.
set -euo pipefail
cd "$(dirname "$0")/.."

[ "$(uname -s)" = Darwin ] || { echo "ios-app.sh : macOS seulement (Xcode, simctl)" >&2; exit 1; }

ACTION="${1:-}"
APP_DIR=crates/booklibre-app
APPLE="$APP_DIR/src-tauri/gen/apple"
DERIVES="$PWD/target/ios-sim"
# `BOOKLIBRE_IOS_CONFIG=release` construit la version optimisée : c'est sur elle
# que se mesure un balayage.
CONFIG="${BOOKLIBRE_IOS_CONFIG:-debug}"
case "$CONFIG" in
  debug) OPTIONS_CLI=(--debug --open) ;;
  release) OPTIONS_CLI=(--open) ;;
  *) echo "BOOKLIBRE_IOS_CONFIG : debug ou release" >&2; exit 2 ;;
esac
PRODUIT="$DERIVES/Build/Products/$CONFIG-iphonesimulator/Booklibre.app"
IDENTIFIANT=fr.morain.colophon
RUNTIME=com.apple.CoreSimulator.SimRuntime.iOS-26-5
TYPE=com.apple.CoreSimulator.SimDeviceType.iPhone-16
NOM="Booklibre iPhone 16"

CLI_PID=""
FAUX=""
# Le CLI attend sans fin une fois Xcode « ouvert » : on l'arrête dès que
# xcodebuild a fini, et en partant quoi qu'il arrive, lui et ses enfants
# (npx, node, le binaire du CLI).
arreter_le_cli() {
  if [ -n "$CLI_PID" ]; then
    pkill -P "$CLI_PID" 2>/dev/null || true
    kill "$CLI_PID" 2>/dev/null || true
    pkill -f "tauri ios build --target aarch64-sim ${OPTIONS_CLI[*]}" 2>/dev/null || true
    CLI_PID=""
  fi
  [ -z "$FAUX" ] || rm -rf "$FAUX"
  FAUX=""
}
trap arreter_le_cli EXIT

construire() {
  command -v xcodegen >/dev/null || { echo "xcodegen absent : brew install xcodegen" >&2; exit 1; }
  rustup target add aarch64-apple-ios-sim >/dev/null
  [ -d "$APP_DIR/node_modules" ] || (cd "$APP_DIR" && npm ci)

  local serveur journal
  FAUX="$(mktemp -d "${TMPDIR:-/tmp}/booklibre-ios-open.XXXXXX")"
  printf '#!/bin/sh\nexit 0\n' >"$FAUX/open"
  chmod +x "$FAUX/open"
  serveur="$APPLE/.tauri/cli-options-server.json"
  journal="$DERIVES/tauri-cli.log"
  mkdir -p "$DERIVES"
  rm -f "$serveur"

  echo "› le CLI Tauri : frontend, Info.plist, options ($journal)"
  (cd "$APP_DIR" && PATH="$FAUX:$PATH" CI=true \
    npx tauri ios build --target aarch64-sim "${OPTIONS_CLI[@]}") >"$journal" 2>&1 &
  CLI_PID=$!

  local i
  for i in $(seq 1 600); do
    [ -f "$serveur" ] && break
    kill -0 "$CLI_PID" 2>/dev/null || { cat "$journal" >&2; echo "le CLI Tauri s'est arrêté" >&2; exit 1; }
    sleep 1
  done
  [ -f "$serveur" ] || { cat "$journal" >&2; echo "le CLI Tauri n'a pas servi ses options" >&2; exit 1; }

  echo "› xcodebuild, simulateur, sans signature ($DERIVES)"
  xcodebuild -project "$APPLE/booklibre-app.xcodeproj" -scheme booklibre-app_iOS \
    -configuration "$CONFIG" -sdk iphonesimulator -destination 'generic/platform=iOS Simulator' \
    -derivedDataPath "$DERIVES" CODE_SIGNING_ALLOWED=NO build -quiet
  arreter_le_cli
  [ -d "$PRODUIT" ] || { echo "Booklibre.app introuvable : $PRODUIT" >&2; exit 1; }

  # Ce que la session i2 promet du bundle, relu sur lui.
  local plist="$PRODUIT/Info.plist"
  lire() { /usr/libexec/PlistBuddy -c "Print :$1" "$plist" 2>/dev/null; }
  [ "$(lire CFBundleIdentifier)" = "$IDENTIFIANT" ] || { echo "identifiant inattendu" >&2; exit 1; }
  [ "$(lire MinimumOSVersion)" = "17.0" ] || { echo "iOS minimum : $(lire MinimumOSVersion)" >&2; exit 1; }
  [ "$(lire UIDeviceFamily | tr -d ' \n')" = "Array{1}" ] || { echo "pas iPhone seul : $(lire UIDeviceFamily)" >&2; exit 1; }
  [ "$(lire UIFileSharingEnabled)" = "true" ] || { echo "UIFileSharingEnabled manque" >&2; exit 1; }
  [ "$(lire LSSupportsOpeningDocumentsInPlace)" = "true" ] || { echo "LSSupportsOpeningDocumentsInPlace manque" >&2; exit 1; }
  [ "$(lire ITSAppUsesNonExemptEncryption)" = "false" ] || { echo "ITSAppUsesNonExemptEncryption manque" >&2; exit 1; }
  if lire NSPhotoLibraryUsageDescription >/dev/null; then
    echo "l'iPhone demande la photothèque : Info.plist du Mac fusionné ?" >&2; exit 1
  fi
  [ -f "$PRODUIT/PrivacyInfo.xcprivacy" ] || { echo "PrivacyInfo.xcprivacy absent du bundle" >&2; exit 1; }
  echo "› $PRODUIT"
}

lancer() {
  local capture="${1:-$DERIVES/accueil.png}"
  construire
  local udid="${BOOKLIBRE_SIM_UDID:-}"
  if [ -z "$udid" ]; then
    udid="$(xcrun simctl list devices -j | python3 -c '
import json, sys
d = json.load(sys.stdin)["devices"].get(sys.argv[1], [])
print(next((x["udid"] for x in d if x["name"] == sys.argv[2] and x.get("isAvailable", True)), ""))
' "$RUNTIME" "$NOM")"
  fi
  if [ -z "$udid" ]; then
    echo "› création de « $NOM » ($RUNTIME)"
    udid="$(xcrun simctl create "$NOM" "$TYPE" "$RUNTIME")"
  fi
  xcrun simctl bootstatus "$udid" -b >/dev/null
  echo "› simulateur $udid : installation, lancement"
  xcrun simctl install "$udid" "$PRODUIT"
  xcrun simctl terminate "$udid" "$IDENTIFIANT" >/dev/null 2>&1 || true
  xcrun simctl launch "$udid" "$IDENTIFIANT" >/dev/null
  sleep 8
  xcrun simctl io "$udid" screenshot "$capture" >/dev/null 2>&1
  echo "› capture : $capture"
  local donnees
  donnees="$(xcrun simctl get_app_container "$udid" "$IDENTIFIANT" data)"
  [ -d "$donnees/Documents/Albums" ] || { echo "Documents/Albums n'a pas été créé" >&2; exit 1; }
  echo "› Documents/Albums présent dans le conteneur"
}

case "$ACTION" in
  construire) construire ;;
  lancer) shift; lancer "${1:-}" ;;
  *) echo "usage : $0 construire | lancer [capture.png]" >&2; exit 2 ;;
esac
