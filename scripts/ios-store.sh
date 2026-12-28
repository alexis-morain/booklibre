#!/bin/bash
# La version App Store de l'iPhone, sœur de `mas.sh` : même fiche, même
# identifiant, même relais, et rien ne part sans `--envoyer`.
#
#   ios-store.sh                    construit, signe App Store, contrôle l'.ipa
#   ios-store.sh --essai            la même app, signée avec le profil de
#                                   développement local : prouve tout sauf la
#                                   signature App Store, ne part jamais
#   ios-store.sh --avec-synchro     (avec ou sans --essai) compile la synchro
#                                   réelle, adresse dans BOOKLIBRE_SYNC_REEL
#   ios-store.sh --envoyer          relit l'.ipa déjà construit puis l'envoie à
#                                   App Store Connect, geste d'Alexis
#
# La signature ne parle pas au portail d'Apple : Tauri archive sans signer
# (`--archive-only --no-sign`), puis `xcodebuild -exportArchive` signe à la
# main, avec le certificat du Trousseau et un profil déjà là. Sans
# `-allowProvisioningUpdates`, Xcode ne crée ni certificat ni profil.
#
# Dans le .env de gestion : `BOOKLIBRE_IOS_PROFIL`, le chemin du profil
# « App Store Connect » iOS de l'app (.mobileprovision). La clé d'API est celle
# de `mas.sh`.
#
# Xcode ne transmet pas les `BOOKLIBRE_*` à cargo : elles passent par un
# `.cargo/config.toml` temporaire, ôté en partant. Une adresse qu'on oublierait
# là donnerait une app sans Commander, sans erreur : le contrôle la cherche
# dans le binaire.
#
# La saveur est celle du Store (`--features mas`, `VITE_BOOKLIBRE_MAS=1`) : ni
# l'API d'un service tiers (règle 5.2.2), ni l'aperçu partageable.
#
# Le numéro de build est le nombre de commits de HEAD, ou `BOOKLIBRE_IOS_BUILD`.
# Apple compte les builds de l'iPhone à part de ceux du Mac.
set -euo pipefail
cd "$(dirname "$0")/.."

APP_DIR="crates/booklibre-app"
TAURI="$APP_DIR/src-tauri"
APPLE="$TAURI/gen/apple"
ARCHIVE="$APPLE/build/booklibre-app_iOS.xcarchive"
SORTIE="$PWD/target/ios-store"
IPA="$SORTIE/Booklibre.ipa"
PROFILS="$HOME/Library/Developer/Xcode/UserData/Provisioning Profiles"
IDENTIFIANT="fr.morain.colophon"
CARGO_CONF="$PWD/.cargo/config.toml"

echouer() { echo "ios-store : $*" >&2; exit 1; }
. scripts/store-commun.sh

ESSAI="" SYNCHRO="" ENVOYER=""
for a in "$@"; do
  case "$a" in
    --essai) ESSAI=1 ;;
    --avec-synchro) SYNCHRO=1 ;;
    --envoyer) ENVOYER=1 ;;
    *) echo "usage : ios-store.sh [--essai] [--avec-synchro] | --envoyer" >&2; exit 2 ;;
  esac
done
[ "$(uname -s)" = Darwin ] || echouer "macOS seulement"

# Un champ d'un profil : `profil <fichier> nom|uuid|sorte`. La sorte vaut
# « store », « essai » ou la raison qui l'écarte.
profil() {
  security cms -D -i "$1" 2>/dev/null | python3 -c '
import datetime, plistlib, sys
d = plistlib.loads(sys.stdin.buffer.read())
quoi, app = sys.argv[1:]
if quoi != "sorte":
    print(d["Name" if quoi == "nom" else "UUID"]); sys.exit()
e = d["Entitlements"]
vise = e.get("application-identifier", "") == d["TeamIdentifier"][0] + "." + app
if not vise: print("autre app")
elif "iOS" not in d.get("Platform", []): print("autre plateforme")
elif d["ExpirationDate"] <= datetime.datetime.now(datetime.timezone.utc).replace(tzinfo=None): print("périmé")
elif e.get("get-task-allow"): print("essai")
elif d.get("ProvisionedDevices") or d.get("ProvisionsAllDevices"): print("ad hoc ou entreprise")
elif d.get("IsXcodeManaged"): print("géré par Xcode, il en faut un créé sur le portail")
else: print("store")
' "$2" "$IDENTIFIANT"
}

DEBALLE=""
nettoyer() {
  rm -f "$CARGO_CONF"
  [ -z "$DEBALLE" ] || rm -rf "$DEBALLE"
  # Tauri réécrit la version et ses réglages dans le projet Xcode suivi par
  # git. `construire` a refusé de partir s'il portait un travail en cours.
  git checkout -q -- "$APPLE"
}

construire() {
  local relais="$1" synchro="$2"
  if pgrep -f "tauri (ios )?build|bundle_dmg.sh" >/dev/null; then
    echouer "une construction tourne déjà : attendre qu'elle finisse"
  fi
  [ ! -e "$CARGO_CONF" ] || echouer ".cargo/config.toml existe déjà : construction interrompue ? L'ôter après l'avoir lu"
  [ -z "$(git status --porcelain -- "$APPLE")" ] || echouer "$APPLE porte des changements non commités"
  [ -d "$APP_DIR/node_modules" ] || (cd "$APP_DIR" && npm ci)

  local methode style="manual" fichier="" f
  if [ -n "$ESSAI" ]; then
    methode="debugging" style="automatic"
    for f in "$PROFILS"/*.mobileprovision; do
      [ "$(profil "$f" sorte)" != essai ] || fichier="$f"
    done
    [ -n "$fichier" ] || echouer "aucun profil de développement pour $IDENTIFIANT"
    echo "ios-store : --essai : signature de DÉVELOPPEMENT, cet .ipa ne part pas chez Apple"
  else
    methode="app-store-connect"
    fichier="$(lire BOOKLIBRE_IOS_PROFIL)"; fichier="${fichier/#\~/$HOME}"
    [ -n "$fichier" ] || echouer "BOOKLIBRE_IOS_PROFIL manque : créer le profil « App Store Connect » iOS de $IDENTIFIANT, ou essayer avec --essai"
    [ -f "$fichier" ] || echouer "BOOKLIBRE_IOS_PROFIL ne désigne aucun fichier"
    [ "$(profil "$fichier" sorte)" = store ] || echouer "BOOKLIBRE_IOS_PROFIL n'est pas un profil App Store valable : $(profil "$fichier" sorte)"
    # Xcode ne lit un profil que dans son dossier.
    mkdir -p "$PROFILS"
    cp "$fichier" "$PROFILS/$(profil "$fichier" uuid).mobileprovision"
  fi

  rm -rf "$SORTIE" "$ARCHIVE"
  mkdir -p "$SORTIE" .cargo
  trap nettoyer EXIT
  {
    echo "[env]"
    [ -z "$relais" ] || echo "BOOKLIBRE_RELAIS_REEL = \"$relais\""
    [ -z "$synchro" ] || echo "BOOKLIBRE_SYNC_REEL = \"$synchro\""
  } >"$CARGO_CONF"
  touch crates/booklibre-core/src/lib.rs

  echo "ios-store : build $NUMERO, archive sans signature (journal : $SORTIE/construction.log)"
  # Aucune variable d'Apple : Tauri signerait ou parlerait au portail.
  (
    cd "$APP_DIR"
    env -u APPLE_API_KEY -u APPLE_API_ISSUER -u APPLE_API_KEY_PATH -u APPLE_CERTIFICATE \
      -u APPLE_CERTIFICATE_PASSWORD -u IOS_CERTIFICATE -u IOS_CERTIFICATE_PASSWORD \
      -u IOS_MOBILE_PROVISION -u APPLE_DEVELOPMENT_TEAM \
      -u BOOKLIBRE_RELAIS_REEL -u BOOKLIBRE_RELAIS_SANDBOX -u BOOKLIBRE_SYNC_REEL -u BOOKLIBRE_APERCU_REEL \
      CI=true VITE_BOOKLIBRE_MAS=1 \
      npx tauri ios build --archive-only --no-sign --features mas \
      --config "{\"bundle\":{\"iOS\":{\"bundleVersion\":\"$NUMERO\"}}}"
  ) >"$SORTIE/construction.log" 2>&1 || { tail -40 "$SORTIE/construction.log" >&2; echouer "la construction a échoué"; }
  [ -d "$ARCHIVE" ] || echouer "pas d'archive à $ARCHIVE"

  python3 - "$SORTIE/export.plist" "$methode" "$style" "$(equipe)" "$IDENTIFIANT" "$(profil "$fichier" nom)" <<'PY'
import plistlib, sys
sortie, methode, style, equipe, app, profil = sys.argv[1:]
options = {
    "method": methode, "destination": "export", "teamID": equipe, "signingStyle": style,
    # Le numéro est celui d'ici : Xcode le changerait sans le dire.
    "manageAppVersionAndBuildNumber": False, "uploadSymbols": True,
}
# Le profil de développement est géré par Xcode, qui le refuse en signature
# manuelle : l'essai le laisse choisir, parmi ceux qui sont déjà là.
if style == "manual":
    options |= {"signingCertificate": "Apple Distribution", "provisioningProfiles": {app: profil}}
plistlib.dump(options, open(sortie, "wb"))
PY
  xcodebuild -exportArchive -archivePath "$ARCHIVE" -exportPath "$SORTIE" \
    -exportOptionsPlist "$SORTIE/export.plist" >"$SORTIE/export.log" 2>&1 \
    || { tail -20 "$SORTIE/export.log" >&2; echouer "l'export signé a échoué"; }
  [ -f "$IPA" ] || echouer "pas d'.ipa à $IPA"
}

equipe() { python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["bundle"]["iOS"]["developmentTeam"])' "$TAURI/tauri.ios.conf.json"; }

# Les preuves, sur l'.ipa et sur lui seul.
prouver() {
  local relais="$1" synchro="$2" app binaire version hs importes
  DEBALLE="$(mktemp -d "${TMPDIR:-/tmp}/booklibre-ipa.XXXXXX")"
  ditto -x -k "$IPA" "$DEBALLE"
  app="$DEBALLE/Payload/Booklibre.app"
  binaire="$app/Booklibre"
  [ -f "$binaire" ] || echouer "pas de binaire dans l'.ipa"
  champ() { /usr/libexec/PlistBuddy -c "Print :$1" "$app/Info.plist" 2>/dev/null | tr -d '\n '; }
  exiger() { [ "$(champ "$1")" = "$2" ] || echouer "$1 vaut « $(champ "$1") », attendu « $2 »"; }

  version="$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["version"])' "$TAURI/tauri.conf.json")"
  exiger CFBundleIdentifier "$IDENTIFIANT"
  exiger CFBundleShortVersionString "$version"
  exiger CFBundleVersion "$NUMERO"
  exiger CFBundleSupportedPlatforms "Array{iPhoneOS}"
  exiger MinimumOSVersion "17.0"
  exiger UIDeviceFamily "Array{1}"
  exiger ITSAppUsesNonExemptEncryption "false"
  exiger UILaunchStoryboardName "LaunchScreen"
  [ -z "$(champ NSPhotoLibraryUsageDescription)" ] || echouer "l'Info.plist demande la photothèque, que l'iPhone ne lit pas"

  [ "$(lipo -archs "$binaire")" = arm64 ] || echouer "architectures : $(lipo -archs "$binaire")"
  xcrun assetutil --info "$app/Assets.car" | python3 -c '
import json, sys
icones = [i for i in json.load(sys.stdin) if i.get("AssetType") == "Icon Image"]
if not any(i.get("PixelWidth") == 1024 for i in icones): sys.exit("pas d’icône de 1024 pixels")
if any(i.get("Opaque") is False for i in icones): sys.exit("une icône porte de la transparence")
' || echouer "icônes refusées"

  # Rien du Mac, rien de la mise à jour, rien de ce que `mas` écarte.
  if otool -L "$binaire" | grep -qE "AppKit|Cocoa|/Versions/"; then echouer "le binaire est lié à une bibliothèque du Mac"; fi
  local interdit
  for interdit in latest.json com.apple.security.app-sandbox com.apple.photolibraryd \
    api.polarsteps.com share-api.booklibre.app share-api-sandbox booklibre-sync-sandbox; do
    if grep -aqF "$interdit" "$binaire"; then echouer "le binaire porte « $interdit »"; fi
  done
  if grep -rqF "plugin:updater" "$APP_DIR/dist"; then echouer "le bundle web porte le plugin updater"; fi

  hs="$(hote_sandbox)"
  [ -n "$hs" ] || echouer "hôte du relais sandbox illisible dans relais.rs"
  if grep -aqF "$hs" "$binaire"; then echouer "le binaire porte le relais sandbox"; fi
  grep -aqF "$(hote_de "$relais")" "$binaire" || echouer "le binaire ne porte pas le relais réel : pas de Commander"
  if [ -n "$synchro" ]; then
    grep -aqF "$(hote_de "$synchro")" "$binaire" || echouer "le binaire ne porte pas l'adresse de la synchro"
  fi

  # Le manifeste livré est celui du dépôt, et déclare chaque famille d'API à
  # raison obligatoire que le binaire importe.
  importes="$(nm -u "$binaire")"
  printf '%s\n' "$importes" | python3 -c '
import plistlib, sys
livre, depot = (plistlib.load(open(p, "rb")) for p in sys.argv[1:])
if livre != depot: sys.exit("le manifeste livré n’est pas celui du dépôt")
familles = {
    "FileTimestamp": "stat fstat fstatat lstat getattrlist getattrlistbulk fgetattrlist getattrlistat NSFileModificationDate NSFileCreationDate NSURLContentModificationDateKey NSURLCreationDateKey",
    "DiskSpace": "statfs statvfs fstatfs fstatvfs getattrlist fgetattrlist getattrlistat NSFileSystemFreeSize NSFileSystemSize NSURLVolumeAvailableCapacityKey NSURLVolumeAvailableCapacityForImportantUsageKey NSURLVolumeAvailableCapacityForOpportunisticUsageKey NSURLVolumeTotalCapacityKey",
    "SystemBootTime": "mach_absolute_time",
    "UserDefaults": "OBJC_CLASS_$_NSUserDefaults",
}
vus = {l.split()[-1].lstrip("_").split("$INODE64")[0] for l in sys.stdin if l.strip()}
declares = {t["NSPrivacyAccessedAPIType"].removeprefix("NSPrivacyAccessedAPICategory") for t in livre["NSPrivacyAccessedAPITypes"]}
for famille, noms in familles.items():
    pris = vus & set(noms.split())
    if pris and famille not in declares:
        sys.exit(f"{famille} non déclaré : {sorted(pris)}")
' "$app/PrivacyInfo.xcprivacy" "$TAURI/PrivacyInfo.xcprivacy" || echouer "manifeste de confidentialité"

  codesign --verify --strict --deep "$app" || echouer "signature invalide"
  rm -rf "$DEBALLE"
  echo "ios-store : $version ($NUMERO), arm64, iPhone seul, icônes opaques, manifeste complet, rien du Mac"
  echo "ios-store : Commander branché sur le relais réel ; synchro : $([ -n "$synchro" ] && echo réelle || echo absente)"

  if [ -n "$ESSAI" ]; then
    echo "ios-store : essai seulement, la signature App Store n'est pas prouvée"
  else
    python3 scripts/asc-envoi.py lire "$IPA"
  fi
}

if [ -n "$ENVOYER" ]; then
  [ -z "$ESSAI$SYNCHRO" ] || echouer "--envoyer se lance seul, sur l'.ipa déjà construit et contrôlé"
  api envoyer "$IPA"
  exit
fi

NUMERO="${BOOKLIBRE_IOS_BUILD:-$(git rev-list --count HEAD)}"
[[ "$NUMERO" =~ ^[0-9]+$ ]] || echouer "numéro de build invalide : $NUMERO (un entier)"
[ -z "${BOOKLIBRE_RELAIS_SANDBOX:-}" ] || echouer "BOOKLIBRE_RELAIS_SANDBOX est posée : jamais dans une version Store"
RELAIS="$(relais_reel)"
[ -n "$RELAIS" ] || echouer "BOOKLIBRE_RELAIS_REEL introuvable : une version Store sans Commander ne part pas"
ADRESSE_SYNCHRO=""
if [ -n "$SYNCHRO" ]; then
  ADRESSE_SYNCHRO="$(lire BOOKLIBRE_SYNC_REEL)"
  [ -n "$ADRESSE_SYNCHRO" ] || echouer "--avec-synchro sans BOOKLIBRE_SYNC_REEL"
elif [ -n "${BOOKLIBRE_SYNC_REEL:-}" ]; then
  echouer "BOOKLIBRE_SYNC_REEL est posée sans --avec-synchro : la synchro change les étiquettes de confidentialité, la demander exprès"
fi

construire "$RELAIS" "$ADRESSE_SYNCHRO"
prouver "$RELAIS" "$ADRESSE_SYNCHRO"
echo "ios-store : $IPA"
