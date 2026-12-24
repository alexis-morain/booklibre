Extrait du CLAUDE.md le 2026-12-24. Chemins relatifs à la racine du projet.

# Commandes, démo en ligne et bancs

## Commandes

```bash
./scripts/check.sh
```

```bash
./target/release/booklibre ~/Pictures/booklibre-testsets/corse-2013 -o .albums/corse-2013 --format carre-21 && ./target/release/booklibre --audit -o .albums/corse-2013
```

Autres drapeaux : `--print`, `--cover`, `--prevol --profil <id>`, `--densite`,
`--variantes`, `--legendes`, `--theme <id>`, `--reprise`, `--bascule <FORMAT> [--essai]`, `--dump-scene`,
`--dump-geometry`, `--dump-ornements`, `--profils`, `--preparer <DOSSIER>`. Cachés :
`--fiche`, `--releve-album`, `--dates`, `--reserve`, `--remplir`, `--cover --apercu`, `--recomposer [--vers <FORMAT>]
[--rythme <ID>]`, `--devis <album> --pays FR` (le
code de commande, clé lue dans `CLOUDPRINTER_SANDBOX_API_KEY`, jamais en argument).
Scripts :
`pdfx.sh full`, `install-app.sh`, `fixture-scene.sh`, `ornement-encre.py`, `notices.sh`,
`apercu-fidele.py`, `pages-simples.py`,
`banc-gabarits.sh`, `mesure-cdp.mjs`, `feuille-cdp.mjs`, `police-cdp.mjs`. App :
`npm run tauri dev`.

**La démo en ligne** (`npm run build:demo` dans l'app, `scripts/demo.sh <album-fr> <album-en> <sortie>`) :
la vraie interface sur un album enregistré, sans moteur ni serveur. `vite build --mode demo` pose
`import.meta.env.VITE_DEMO` (dans `vite.config.ts`, jamais dans un `.env`), `base: '/demo/'`, sortie
`dist-demo/`. `demo.ts` remplace `window.fetch` : les `GET /__dev/*` sortent d'un manifeste
(`demo-data/`, écrit par `scripts/demo-enregistrer.py` en rejouant le harnais sur une copie de
l'album, énumération déterministe, vignettes réencodées sans EXIF, GPS des fiches à deux décimales,
échec si un chemin de la machine ou une police choisie traîne), `POST /__dev/album` reste en
mémoire, le moteur répond 501 avec la phrase « disponible dans l'app ». Les gardes d'`App.tsx`
(Envoi, Recomposer, Remplir, Nouveau/Ouvrir, signaler) ouvrent la boîte de `DemoCadre.tsx`. La
condition s'écrit **en clair** (`import.meta.env.VITE_DEMO === "1"`) à chaque site, et les phrases
de la démo vivent dans `demo.ts`, pas dans `i18n.ts` : sans cela le build normal les garde (le test
est un `grep` du `dist` normal). La démo s'ouvre sur la première planche à deux photos (`premierCoupDOeil`), pas sur la planche 1
(page collée dans la couverture, vide). Le livre existe en deux langues : le même dossier composé
deux fois (`--langue fr`, `--langue en`, mêmes planches exigées), et les réponses qui en dépendent
(album d'ouverture, légendes proposées, deux PDF) portent `langues` dans le manifeste, choisies par
la langue de l'interface. En ligne, la file des vignettes (`fileDernierArrive`) remet la planche à
l'écran devant la légende de qualité (`prioriserVignettes`). `scripts/demo.sh … [sources.json]` écrit aussi
`credits.html` et `demo-data/credits.json` (le crédit du bandeau) depuis un fichier de sources
hors dépôt (`demo-credits.py`) ; un PDF d'aperçu de plus de 25 Mio est allégé par pikepdf
(`DEMO_PYTHON` choisit l'interpréteur). La seule police servie est Source Sans 3 (SIL OFL 1.1). Aucune
requête hors du site : `fetch` refuse tout ce qui sort de l'origine.

Les deux bancs à la main de la police, sur l'instance Brave de la cure : poser une vraie
face du Mac dans un album sans passer par la fenêtre, puis mesurer la parité écran/papier
contre la référence du moteur.

```bash
BOOKLIBRE_ALBUM=.albums/corse-2013 BOOKLIBRE_FACE="Helvetica Neue Regular" \
  cargo test -p booklibre-core --release banc_poser_une_face_du_mac -- --ignored --nocapture
```

```bash
BOOKLIBRE_POLICE=.albums/corse-2013 cargo test -p booklibre-core --release \
  banc_parite_ecran_papier -- --ignored --nocapture > /tmp/ref.json
```
