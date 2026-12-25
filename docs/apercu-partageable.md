Extrait du CLAUDE.md le 2026-12-24. Chemins relatifs à la racine du projet.

# L'aperçu partageable

## L'aperçu partageable (A-s2)

**Envoi → « Partager un aperçu » met les planches en ligne en JPEG, derrière un lien que sert
le Worker `booklibre-apercu`** (dépôt du relais, A-s1 ; plan `plans/2026-11-28-apercu-partageable.md`
côté gestion, conditions A1 à A36). Hors édition App Store et hors build sans adresse compilée.

- **Moteur** (`core::apercu`) : l'adresse sur le patron du relais (`BOOKLIBRE_APERCU_REEL`, hôte seul,
  jugé à la compilation ; debug ou `BOOKLIBRE_RELAIS_SANDBOX=1` : `share-api-sandbox.booklibre.app`) ;
  le client (`Apercus`, trait `relais::Transport` étendu de `put_octets` et `delete`) ; **A21** :
  l'adresse publique rendue vaut exactement `https://share[-sandbox].booklibre.app/` + 32 hex, sinon
  `Erreur::Url` ; **A22** : `jpeg::nettoyer` retire tout APPn et COM de la sortie du navigateur puis
  rejoue la marche du Worker, **corpus partagé** (`apercu/fixtures/`, `ORIGINE.md`, 32 cas, même
  raison cas par cas) ; un PUT d'image se rejoue 3 fois (coupure, 5xx, 429), pas sur un 4xx.
  `relais::Reseau` dit `User-Agent: Booklibre/<version>` partout (Cloudflare refuse 1010 sans).
- **Coquille** (`src-tauri/src/apercu.rs`) : **A19** `apercus.json` à côté de `commande.json`, `0600`,
  atomique (`commande::ecrire_prive`), **même verrou** `AppState.stock`, cloisonné par mode ; clé d'un
  album = empreinte du chemin de son dossier ; la fenêtre ne reçoit qu'une `Vue` (état, lien, expiration).
  **A20** : aucun appel au lancement ni à l'ouverture d'un album ; `apercu_etat` (à l'ouverture d'Envoi)
  ne fait aucun appel sans aperçu créé ici ; CSP `connect-src` inchangée (test). **A24** : modules,
  commandes et entrées de `generate_handler!` sous `cfg(not(feature = "mas"))` ; `mas.sh prouver`
  refuse `share-api.booklibre.app` et `share-api-sandbox`. Les images arrivent en corps brut
  (`tauri::ipc::Request`, nom dans l'en-tête `nom`).
- **`album.json`** : clé additive `apercu {url, expire_le}` (`model::Apercu`), sans montée de schéma ;
  ni id ni jeton. **L'empreinte de l'export l'ignore** (publier ne rend aucun export périmé),
  `BuildOptions::apercu` la reporte à la recomposition. Un dossier copié porte le lien, pas le jeton :
  « géré depuis un autre ordinateur », ni mise à jour ni suppression. Le poser n'est pas une retouche :
  `apercu.ts::avecApercuPartout` le met dans tout l'historique, ⌘Z ne le retire pas.
- **Fenêtre** : `apercu.ts` (pur : poids sous 800 000 octets par qualité puis échelle, planche rognée à la
  coupe, couverture = `decoupeAvant(…, 0)`, image des liens 1 200 × 630, le fil `partager`), `useApercu.ts`
  (le hook, seul appelant du pont), `ApercuBloc.tsx` (le bloc, rendu sans navigateur). **Ce qui part vient
  des deux PDF d'aperçu** (`raster.ts`), jamais d'un original. Démo : le bouton ouvre `DemoCadre`.
  Harnais : `/__dev/apercu/*` (`apercu-faux.ts`, le contrat en mémoire ; `panne`, `expirer`).
- **Pas de gate pour la vérité du WebKit réel** : les tests passent des JPEG de fixtures ; ce que
  `canvas.toBlob` écrit dans la vraie fenêtre (JFIF en APP0 attendu, autre chose possible) se mesure
  à l'écran, et le nettoyage Rust est là pour ça.
