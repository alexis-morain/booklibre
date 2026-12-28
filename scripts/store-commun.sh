# Ce que `mas.sh` et `ios-store.sh` ont en commun : lire les réglages de gestion,
# trouver le relais, passer la clé d'API à `asc-envoi.py`. Se charge par `.`,
# depuis la racine du dépôt, après avoir défini `echouer`.

GESTION="${BOOKLIBRE_GESTION:-$HOME/Documents/08_IA/02_Outputs/Booklibre}"

# Une valeur du .env de gestion, sans jamais l'afficher. L'environnement
# l'emporte : c'est ce qui permet d'essayer une autre identité sans éditer le
# fichier.
lire() {
  local nom="$1" val="${!1:-}"
  if [ -z "$val" ] && [ -f "$GESTION/.env" ]; then
    val="$(grep -E "^${nom}=" "$GESTION/.env" | tail -1 | cut -d= -f2- || true)"
    val="${val%\"}"; val="${val#\"}"
  fi
  printf '%s' "$val"
}

# L'adresse du relais réel, celle que la release DMG compile : l'environnement,
# puis le .env de gestion, puis la variable du dépôt GitHub (publique, posée
# pour `release.yml`). Vide si aucune des trois ne la porte.
relais_reel() {
  local val
  val="$(lire BOOKLIBRE_RELAIS_REEL)"
  if [ -z "$val" ] && command -v gh >/dev/null; then
    val="$(gh variable get BOOKLIBRE_RELAIS_REEL 2>/dev/null || true)"
  fi
  printf '%s' "$val"
}

# L'hôte d'une adresse `https://hôte`, seul.
hote_de() { local h="${1#https://}"; printf '%s' "${h%%/*}"; }

# L'hôte du relais sandbox, lu dans le moteur : écrit une seule fois.
hote_sandbox() {
  hote_de "$(sed -nE 's/^const SANDBOX: &str = "([^"]+)";/\1/p' crates/booklibre-core/src/relais.rs)"
}

# La clé passe au script par l'environnement de ce seul processus, jamais en
# argument ni à l'écran.
api() {
  local action="$1" fichier="$2" id emetteur cle
  id="$(lire APPLE_MAS_API_KEY_ID)"; emetteur="$(lire APPLE_MAS_API_ISSUER)"
  [ -n "$id" ] && [ -n "$emetteur" ] || echouer "APPLE_MAS_API_KEY_ID et APPLE_MAS_API_ISSUER manquent"
  cle="$(lire APPLE_MAS_API_KEY_PATH)"
  [ -n "$cle" ] || cle="$(lire ASC_KEY_PATH)"
  [ -n "$cle" ] || cle="$HOME/.appstoreconnect/private_keys/AuthKey_$id.p8"
  cle="${cle/#\~/$HOME}"
  [ -f "$cle" ] || echouer "aucune clé .p8 : poser APPLE_MAS_API_KEY_PATH"
  [ -f "$fichier" ] || echouer "rien à envoyer à $fichier : le construire d'abord"
  APPLE_MAS_API_KEY_ID="$id" APPLE_MAS_API_ISSUER="$emetteur" APPLE_MAS_API_KEY_PATH="$cle" \
    python3 scripts/asc-envoi.py "$action" "$fichier"
}
