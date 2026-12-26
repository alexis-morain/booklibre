# Booklibre (ex-Colophon), pilote technique

Logiciel libre d'albums photo : un dossier en entrée, composition automatique, tout modifiable, PDF prêt à imprimer. Tauri 2 (Rust et React), GPL-3.0.

Ce fichier porte les règles qui valent partout. Le détail de chaque sous-système est dans `docs/` : **ouvre le fichier de la table avant de toucher au code qu'il couvre, ou de le relire**. Une session cloud n'a que ce dépôt, et il suffit pour coder. La gestion (cap, publication, fournisseurs, arbitrages) vit hors dépôt : `~/Documents/08_IA/02_Outputs/Booklibre/CLAUDE.md`.

Glossaire : `CONTEXT.md`. Un synonyme dans un diff est un rapport de bug. Un titre cité entre guillemets (« Le schéma ») se retrouve par `grep -rn "^#.*Le schéma" docs`.

## État

- Version 1.5.0, schéma d'`album.json` 8.
- Mac App Store : 1.0.0 (build 173) retirée de la revue, 1.1.0 (build 198) en attente, sortie manuelle.
- iPhone : i1 à i6 codés (moteur, app, photos, accueil, feuilletage, retouche, textes et couverture, export, commande).
- Import Polarsteps en pause : ne pas coder plus loin sans levée par Alexis.
- Vagues 0 à 6 codées, sauf 4.2, différée faute d'épreuve imprimée. La vague 5 attend encore le parcours depuis Photos dans la fenêtre.

## Prochaines actions

- Carte, C-s4 : panneau de réglages, bouton « Ajouter une carte », rechargement des dessins.
- iPhone, i5 et i6 (export, commande) : codés, l'envoi et la page de paiement restent à voir au simulateur.
- Prompt de la session en cours, s'il y en a un : `docs/prompts/en-cours.md`.

## Commandes

```bash
./scripts/install-cloud-deps.sh   # session cloud : à lancer en premier, sinon le gate ment
./scripts/check.sh                # le gate, seule définition du vert
cargo build --release
./target/release/booklibre ~/Pictures/booklibre-testsets/corse-2013 -o .albums/corse-2013 --format carre-21
./target/release/booklibre --audit -o .albums/corse-2013
cd crates/booklibre-app && npm run tauri dev
```

Hors du Mac, seul `pdf-png` peut se sauter. Le vert des trois OS suffit pour fusionner.

## Ce qui ne se casse pas

**Données de la personne**
- Jamais un octet écrit sur un original : la retouche vit dans `album.json`. Aucune retouche des pixels.
- `album.origin.json` ne se réécrit jamais (référence de `--reprise`).
- Un album ne s'écrit jamais où un album est (`lib.rs::dossier_libre`).
- Un schéma inconnu se refuse. Une migration est étagée : une étape par version de départ.
- Un nom lu dans un album ne devient un chemin que par `confinement`, jamais par un `root.join(src)` nu.
- `lieu.json` s'écrit avant `album.json`. `lieu.json` et `empreintes.json` portent des chemins de la machine et ne voyagent jamais.
- `album.root` est le dossier des photos ; la police est à côté d'`album.json`.
- Une recomposition détruit tout champ que `BuildOptions` ne porte pas.
- Le serveur de dev écrase le vrai `album.json` : travailler sur des copies jetables.
- Sur iPhone, supprimer un album n'efface que les copies notées dans `.copies`.

**Argent et commande**
- L'app ne tient aucune clé. Peecho vend, encaisse, imprime et livre. Le secret et les adresses à jeton de `commande.json` ne quittent pas Rust ; `Secret` et `Adresse` s'affichent `***`.
- Jamais une commande créée pour afficher un prix, jamais un prix ni un taux de TVA en dur.
- Sandbox et réel ne se mélangent pas : adresses compilées (`BOOKLIBRE_RELAIS_REEL`, `BOOKLIBRE_APERCU_REEL`), aucun secret vers le relais de l'autre mode.
- Le paiement n'ouvre que la page de Peecho, reconstruite par `livres::adresse_de_paiement` (l'hôte de test avec le sandbox seulement). Une commande abandonnée reste listée tant que sa page peut être payée.
- Les livres vendus sont une seule table, `core::livres::LIVRES`, sans copie dans l'app (le harnais de `vite.config.ts` a la sienne).
- Changer un mot de l'acquittement, c'est une version 2 : `docs/acquittement-v1.md` ne se modifie pas.
- L'aperçu de couverture s'écrit `album-cover.apercu.pdf`, jamais sous le nom de la livraison.

**Vie privée et réseau**
- Ni télémétrie, ni compte, ni fonction captive. GPS arrondi dans les fiches publiques.
- Signaler ouvre une issue publique : jamais un chemin, une légende ni `commande.json`.
- Le serveur MCP ne va jamais sur le réseau : ni commande, ni devis, ni aperçu publié.
- Photothèque : rien ne se télécharge d'iCloud sans un oui devant un chiffre.

**Géométrie et PDF**
- Géométries jumelles, changées ensemble ou pas du tout : `pdf.rs::slots_for` / `album.ts::slotsFor`, `cover.rs::geometry` / `album.ts::coverSheet`.
- Linter et Composer partagent leurs seuils dans `audit.rs`. Jamais un seuil réglé pour faire taire une règle.
- `prevol::check()` reste pure. Jamais d'échec silencieux à l'export.
- Tout ce qui touche le PDF remesure la conformité (cinq tests Rust et veraPDF). Deux exports du même album sont identiques à l'octet.
- Une bascule de format charge la géométrie de sa cible avant de s'appliquer, sinon fenêtre blanche.

**Nom, distribution, licences**
- Gardent l'ancien nom, exprès : identifiant `fr.morain.colophon`, `UpgradeCode` du MSI, pack d'ornements et page `colophon`, `colophon.log`. Ne jamais retirer `stockage.ts::lireCle`. `~/Pictures/Colophon` reste accepté, rien n'est déplacé.
- Le tag `v1.0.0` ne sort jamais et ne se repose pas. Ne pas toucher aux workflows de release et de signature sans raison écrite.
- La version vit à plusieurs endroits, comparés par `scripts/versions.py` ; un tag exige aussi sa section du CHANGELOG.
- Édition Mac App Store : `scripts/mas.sh` seulement ; ni updater, ni aperçu partageable, ni Polarsteps.
- Toute dépendance passe l'audit de licence avant sa première ligne. Jamais `imazen/heic` (AGPL). Les actifs gardent leur licence à côté.

**Vérifier à l'écran**
- Une UX ne se valide jamais au seul harnais navigateur ; clavier et focus se vérifient au premier plan.
- Recharger la page après toute édition de source. Installer le bundle après chaque push.

## Décisions à ne pas rouvrir

Tauri 2 et React. GPL-3.0. `album.json` état unique, réparable à la main. Le PDF fait foi. Ni image ni objet libre à travers le pli : le pli bute, la marge avertit. Heuristiques d'abord, IA jamais décisionnaire. Rien sous 250 ppi sans que l'auteur l'ait vu et accepté. Un objet porte un angle et une origine, jamais une matrice. Texte complet : fin de `docs/pieges.md`.

## Quel fichier ouvrir, et quand

| Avant de toucher à | Ouvrir |
|---|---|
| Un bug inexpliqué, `moteur.ts`, `Dialogue.tsx`, `confinement`, un banc à l'écran | `docs/pieges.md` |
| Un module à situer | `docs/architecture.md` |
| Un drapeau de la CLI, la démo en ligne, un banc de police | `docs/commandes.md` |
| `check.sh`, les fiches, la CI, une session cloud | `docs/gate.md` |
| Le nom, une release, la signature, `mas.sh`, l'updater | `docs/nom-et-distribution.md` |
| Scan, RAW, HEIC, curation, `layout`, `reserve`, `bascule` | `docs/moteur.md` |
| `font.rs`, `font.ts`, `police.ts` | `docs/polices.md` |
| Le schéma, une migration, `portable`, `lieu.json` | `docs/album-portable.md` |
| `photos.m`, `photos.rs`, `bibliotheque.ts` | `docs/phototheque.md` |
| `voyage`, l'import Polarsteps, les originaux | `docs/voyage.md` |
| `carte`, `carte.ts`, la page « Destinations » | `docs/carte.md` |
| `scene`, `gabarit`, les objets libres, `SceneProxies` | `docs/scene.md` |
| `ornement`, les stickers, `DecorPicker.tsx` | `docs/ornements-stickers.md` |
| Les cases penchées, `Theme::carnet` | `docs/carnet.md` |
| `theme`, les fonds de page | `docs/themes-et-fonds.md` |
| `cover`, `Livre3D.tsx`, la quatrième | `docs/couverture.md` |
| `qualite`, `fiche`, `legende`, les mentions | `docs/qualite-legendes.md` |
| `pdf`, `pdfx`, `print`, `icc`, `imposition` | `docs/pdf.md` |
| `prevol`, `audit`, `reprise`, `export.json` | `docs/prevol.md` |
| Envoi, `livres`, `relais`, `commande`, `export::preparer` | `docs/envoi-commande.md` |
| `apercu`, le partage par lien | `docs/apercu-partageable.md` |
| `App.tsx`, les menus, l'écriture automatique, `styles.css` | `docs/app.md` |
| `feuille.ts`, `raster.ts`, `Feuilletage.tsx` | `docs/feuilletage.md` |
| iOS, `gen/apple`, `arrivage`, `IphoneView.tsx` | `docs/iphone.md` |
| `booklibre-mcp`, `edition`, `pont` | `docs/mcp-serveur.md` ; doc publique `docs/mcp.md` ; un écart de parité : `grep` dans `docs/mcp-v2-notes.md` (50 000 caractères) |
| Une décision passée, l'histoire des vagues | `docs/journal.md`, mesures dans `docs/mesures/` |
