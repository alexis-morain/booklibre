Extrait du CLAUDE.md le 2026-12-24. Chemins relatifs à la racine du projet.

# Architecture du code

## Architecture

Workspace Cargo. **`booklibre-core`** : `scan` → `meta` → `thumb` → `analyze` → `face` →
`heic` → `pipeline` (curation) → `layout` (Composer, `Densite`) → `scene` → `pdf` →
`print` → `cover` → `audit` ; `build.rs` enchaîne. À côté : `font`, `icc`, `places`,
`ornement` (le pack), `pdfx`, `reprise`, `log`, `printer`, `prevol`, `recomposition`
(la recomposition d'un album composé, au même format ou à un autre),
`imposition` (la découpe en pages simples), `export` (le manifeste `export.json`,
l'empreinte d'un album, le dossier préparé, MD5 et SHA-256), `colophon` (la page),
`fiche` (la fiche d'une photo), `qualite` (la mesure de l'alerte), `legende` (la
proposition et les dates), `reserve`, `commande` (CloudCore), `depot` (le seau S3), `relais` (le client du relais
marchand), `voyage` (le voyage neutre et le lecteur du lien), `carte` (le fond de carte d'un voyage).
**`booklibre-cli`** : clap. **`booklibre-app`** : React et Vite (`bridge.ts` seule porte,
`album.ts` géométries, `scene.ts` la scène et `hitTest`, `SceneCanvas.tsx` le peintre,
`SceneProxies.tsx` le clavier, `rendu.ts` l'interrupteur, `feuille.ts` le modèle de la
feuille qui tourne, `raster.ts` le PDF en bitmaps, `Feuilletage.tsx` la scène du
feuilletage, `photos.ts` vignettes décodées et badges, `font.ts` la mesure de texte sur
les octets de l'album, `police.ts` les noms et les refus d'une face,
`ornement.ts` le pack et le seul tracé que les deux rendus partagent,
`menu.ts`, `signaler.ts`, `pdfview.tsx`, `reasons.ts`, `icons.tsx`, `recents.ts`,
`envoi.ts` la logique pure d'Envoi, `commande.ts` celle de Commander, `CommandeView.tsx`
son parcours, `Livre3D.tsx` et `volume.ts` le livre en volume, `fond.ts` et
`PaletteFond.tsx` le fond de la couverture) plus
la coquille Tauri, marques d'icône dans `design/marques` (posée depuis le 28/10 : `pages.svg`, les
deux pages de la DA « La page calme », par `scripts/icone.sh`).

Le prompt de la session en cours, quand il y en a un : `docs/prompts/en-cours.md`.
Mesures : `docs/mesures/`. Glossaire : `CONTEXT.md`.
