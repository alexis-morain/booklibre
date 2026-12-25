Extrait du CLAUDE.md le 2026-12-24. Chemins relatifs à la racine du projet.

# Alerte de qualité, fiche d'une photo, dates et lieux

## L'alerte de qualité, la fiche et les dates

**Trois signes, un par cause, au coin de la case rognée** (B1, `photos.ts::badgesDe`,
`SignesAlerte.tsx`, `icons.tsx::SignePixels`/`SigneLune`/`SigneFlou`) : quatre carrés sur
pastille rouge (`--chip-danger`) pour `sous_resolution`, seule qui bloque l'impression ;
une lune et deux cercles sur pastille neutre (`--chip-fond`) pour `sombre` et `floue`. La
plus grave à gauche (`qualite.ts::GRAVITE`). Une bulle au survol et au focus de la case
(`SceneProxies.onFocusCase`) dit la phrase simple sans chiffre (`phraseDAlerte`), le ppi
en petit dessous (`detailDAlerte`) ; chaque signe porte `role="img"` et sa phrase. **La
légende du pied** (`LegendeQualite.tsx`, Livre et Planches) compte les cases par cause,
chaque compte mène à la première planche concernée puis à la suivante
(`qualite.ts::plancheSuivante`), et se tait quand tout est bon : Booklibre ne note pas
les photos. `sous_resolution` sur la taille de l'**original**, pas de la vignette,
`sombre` sur la vignette au travers du réglage, `floue` dans le dernier décile de
netteté du dossier (`qualite::seuil_de_flou`, `PART_FLOUE`, rien sous `PETIT_DOSSIER`).
**Le décile reste un quota, et c'est mesuré** : un seuil absolu de netteté a été cherché
(B2, `qualite::tests::banc_seuil_de_flou`,
`docs/mesures/2026-10-17-seuil-de-flou.json`) et n'existe pas sur cette mesure — le haut
des vignettes floutées σ = 3 vaut 936, le 2ᵉ centile des originales 63 : la variance du
laplacien à 256 px dit la texture de la scène avant le flou. **Sans relevé, aucune
alerte.** La mesure vient de `qualite::releve_album` (le `releve.json`, sinon les
vignettes et les en-têtes, au bit de `analyze`), une fois par album. `SceneProxies`
reçoit les alertes en codes et les ajoute au nom : il reste une fonction de la scène. Le
Tri et Planches reprennent les signes et la bulle. Aucun seuil de l'audit n'a bougé.

**La fiche d'une photo** (F-s1, `core::fiche`, `FichePhoto.tsx`, ⌘I) lit l'EXIF étendu de
`meta.rs` et la mesure par `qualite::mesure_photo`. « Voir l'original » passe par
`fiche::a_reveler` (nom validé par `thumb::nom_propre`, chemins canonisés), puis
`open -R`, `explorer /select,` en `raw_arg` ou `xdg-open` : jamais un shell.

**Les dates des légendes** (H-s1) : `legende::date_de` est la seule formulation, la
proposition de case et le bouton l'appellent tous les deux ; `dates_fiables` en fait la
table, `edits.ts::daterLegendes` et `dedaterLegendes` sont idempotents et un seul pas
d'annulation.

**Dates et lieux sous les photos** (1.2-b) : `album.legendes` (contenu `date`, `lieu`,
`date_lieu`, forme `jour`/`court`/`mois`, langue retenue au choix), additif, absent = rien.
Les mots sont la **mention** de chaque case, `Slot::mention`, à part de `caption` : « Rien »
retire tout sans toucher une lettre tapée, et `reprise` ne la voit pas. Une seule source,
`legende::mention` (date si `taken_reliable`, ville si `places::nearest`, jamais rien
d'inventé) ; `poser_mentions` l'écrit à la composition et à la recomposition
(`BuildOptions.legendes`), la commande `mentions_photos` rend la table que `mentions.ts`
pose, et `apply` la repose après toute édition (une photo remplacée prend ses mots, jamais
ceux d'une autre ; une table d'un autre réglage ne s'applique pas). La scène imprime
`caption · mention` par `scene::legende_imprimee` / `scene.ts::legendeImprimee`, sans
répéter une date déjà posée par « Dater », et **sans mention sous une case dont la ligne de
base tomberait sous la bande sûre** (une pleine page). `zone_sure` mesure chaque légende de
photo à sa ligne de base. Le réglage : Planche → « Dates et lieux… » (`LegendesView.tsx`)
et une case décochée à la création ; CLI `--legendes`.

**Le glisser depuis la réserve** annonce une copie (`reserve.ts::effetDeDepot`), l'échange
de deux cases un déplacement, et `dragDropEnabled` est coupé sur la fenêtre. Le
portrait 20 × 25 mesure **203,2 mm** (`format.rs`), le vrai 8 × 10.
