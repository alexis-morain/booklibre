Extrait du CLAUDE.md le 2026-12-24. Chemins relatifs à la racine du projet.

# L'app : écrans, clavier, DA, structure

## L'app

Recadrage, tiroir, table lumineuse ⌘3, badge « éditée » et cadenas ⌘L, « rendre à
l'automatique », recomposition préservante, légendes, texte, couverture, **Envoi ⌘4**
(qui offre le verdict après un export ou une préparation), bilan de choix, revue
clavier, Stockage, À propos, **fiche d'une photo ⌘I**, **Préférences ⌘,** (langue
`i18n.ts` sans redémarrage, mises à jour, apparence), **aperçu
fidèle ⇧⌘P** (pdf.js). Ni clé ni dépôt dans les Préférences : Commander passe par le
relais (voir plus haut). L'interrupteur DOM/canvas a quitté les Préférences : il ne vit
plus que dans la clé `booklibre.rendu` du `localStorage` (`rendu.ts`), pour la mesure.

**L'album s'écrit seul** (1.1-b, `autosave.ts`) : une seconde après la dernière
modification, et tout de suite avant Envoi, un rendu PDF, une recomposition. Une écriture
à la fois, la suivante part avec le dernier état. **Deux commandes** : `ecrire_album`
n'écrit que `album.json` ; `save_album` (⌘S, fermer, ouvrir un autre, quitter) élague en
plus les propositions et les faces de bloc orphelines — pendant la séance, un ⌘Z
ramènerait un bloc sans sa police. À l'ouverture (`open_album`, pas une recomposition),
`album.ouverture.json` copie l'album, hors d'`IDS_PROPOSITIONS` ; Fichier → « Revenir à
l'ouverture de la séance » l'applique comme une retouche. Aucun dialogue « non
enregistré » : un échec d'écriture tient la ligne d'état en terracotta, et seul Quitter
redemande tant qu'il dure.

**Le clavier garde sa place quand la page tourne** : la couche est démontée à chaque tour
(`key={index}` rejoue l'animation), donc la mémoire du rang vit hors du composant ; au
bout de l'ordre de lecture, la flèche tourne la planche. **Un champ ouvert depuis une
boîte rend le focus à cette boîte** : le rang survit au blur vers le champ, et Entrée
valide avec `preventDefault`, sans lui l'action par défaut rouvrait le champ. **Le canvas
avale son clic résiduel**, sans quoi le papier désélectionnait dans le même souffle. **La
ligne de statut est vivante** (`role="status"`, les quatre pieds) et **la table lumineuse
se parcourt au clavier** (un arrêt de tabulation, flèches, verticales d'une rangée).
**La légende proposée** : champ vide, fantôme gris (`legende::proposition`), Tab la pose
et marque `edited`. Les badges de case sont l'alerte de qualité (voir plus bas).

**L'écran Nouvel album n'offre que ce qui s'imprime, et ne laisse aucune colonne vide**
(C1-C2). Huit formats, ceux de `printer::formats_imprimables` (les
`formats` de Peecho, commande `formats_imprimables`) : carré 21 et 29, A4, Lettre et A5 dans les deux sens ; carré 30, 20 × 25, 28 × 21 et la taille libre restent à la
CLI. À droite, dès qu'un dossier est choisi : une couverture proposée (`nouvelAlbum.ts::couvertureProposee`,
dite « aperçu », pas celle du Composer), la **visionneuse de format** et le compte des photos. Tout vient du **survol**
(`core::survol`, commande `survol_dossier`, CLI cachée `--survol`) : le compte de `scan`
et huit **miniatures** lues dans l'en-tête des fichiers, jamais un original, budget
200 ms — 4 ms sur corse, 70 sur mauritanie, mesuré le 18/10. Huit photos nettes les remplacent ensuite
(`survol::photos`, commande `photos_dossier`, `useSurvol.ts`), lues dans les originaux : une miniature
d'en-tête fait 160 × 120, et une photo reçue par messagerie n'en a pas. `VisionneuseFormat.tsx`
ne sait rien de l'écran qui l'appelle : une échelle commune à tous les formats
(`visionneuse.ts::BOITE_MM`, une constante, jamais calculée sur la liste offerte), les
cases du moteur (`slotsFor`), une main de 19 cm, la cote ouverte, des aplats sans
vignette, la taille animée en 250 ms.

**La création tient en trois étapes, et chacune a déjà sa réponse** (`Creation.tsx` ; l'iPhone a
les mêmes dans `IphoneView.tsx`). 1 : dossier, titre, taille. 2 : le thème, seul sur sa page
(`ThemeChoix` avec les couleurs de chacun, `ApercuThemeGrand` et sa description), « Sans thème »
par défaut. 3 : les pages et le prix (`LongueurPrix.tsx`). Une composition arrêtée ou en panne
ramène à l'étape 3 avec ses choix (`depart`). **Un seul rythme**, `equilibree` : ni la création, ni
les thèmes, ni Recomposer, ni le MCP n'en proposent d'autre ; un album `aeree` ou `dense` se lit
toujours, et le recomposer depuis l'app le ramène à `equilibree`.
**La longueur** (`nouvelAlbum.ts`) : conseillée (48 planches au plus, moins si le dossier est
court), courte, longue, ou un nombre exact ; moins de 25 photos, tout entre et rien ne se choisit.
L'étape n'annonce que des pages, jamais un compte de photos (Alexis, 28/12) : à longueur égale il
varie presque du simple au double d'un dossier à l'autre. **Le prix** vient du relais (`guichet.ts` : 400 ms d'attente,
une heure de mémoire), jamais d'un calcul de l'app ; il part un format, une reliure, un nombre de
pages et un pays, ni photo ni titre. Il est dit « estimé » : l'album composé peut avoir quelques
pages de plus, et la page de paiement fait foi. Sans relais compilé, l'étape ne parle pas de prix ;
sans réponse, elle le dit et « Composer » reste ouvert.

**Le sélecteur de gabarits montre des dispositions** (`gabarit.ts`) : verso, bande de
légende et forme de cellule repliés, une entrée par disposition, groupées par nombre
de photos — les 171 gabarits qu'une planche de quatre photos peut prendre deviennent
au plus 23 entrées (**droites** : la famille carnet est un groupe à part, voir « La famille carnet »), et chacune porte un nom français au lieu du `g_1x2f_1x2f` que le
catalogue généré affichait. La variante réellement posée est celle de plus faible
trahison, **sans bande d'abord** (le Composer n'en pose aucune) : `gabarits_compatibles`
remonte donc `[nom, trahison]`, l'aptitude gardant sa définition unique côté moteur.
La grammaire des noms générés est relue côté app **pour le seul libellé**, et
`gabarit.test.ts` exige qu'aucun nom du dump n'y échappe, que la disposition déclare
autant de cases que le dump en pose, et qu'elle les répartisse du même côté du pli —
c'est ce test qui tient la table des familles historiques, seul endroit de l'app qui
redit une forme du moteur. G et ⇧G lisent la même liste.

**Recomposer ouvre un panneau, et c'est là que le format se change** (C3,
`RecomposerView.tsx`, `recomposer.ts`). Les huit formats de Nouvel album (le format
d'un album en 28 × 21 ou en taille libre s'y ajoute, coché, « non imprimable par
Booklibre »), la `VisionneuseFormat` garnie des vignettes de l'album, la phrase chiffrée des planches gardées, et le bouton.
Le panneau n'envoie **que ce qui a changé** (`choixDeRecomposition`) : rien de changé,
`recompose_album` reçoit `format: null, densite: null` et rend l'`album.json` d'avant au
bit près — c'est le test `sans_parametres_le_meme_album_json_qu_avant`, qui recopie
l'ancien assemblage de la coquille. Un format donné passe les planches gardées par
`bascule::bascule` **avant** de recomposer le reste au nouveau format
(`core::recomposition::recomposer`, appelé par la commande et par la CLI cachée
`--recomposer`, que le harnais lance par `POST /__dev/recomposer`). La phrase dit alors
que les planches gardées « gardent leurs photos ; leur mise en page s'adapte » : « telles
quelles » serait faux. ⌘Z repart de zéro après une recomposition, et le panneau le dit.
**`recomposeAlbum` recharge la géométrie** après la commande : avant C3 le format ne
changeait jamais là, et un album passé en A4 sur le dump du carré est une fenêtre
blanche. « Changer de format sans recomposer », lien du panneau, est le seul chemin vers
`BasculeView` ; l'ancien « Format et police » est devenu **Police** (`PoliceView.tsx`),
sans format (il s'appelle **Thème et police** depuis la première passe des retours d'Alexis), et la destination `format` d'Envoi mène à Recomposer.

Menu natif (`menu.ts`), barre latérale et barre du haut (voir **DA**), couverture = cellule zéro de Planches,
export uniquement par Envoi. **Toute commande passe par la table `raw` d'App et
`menu.ts`** ; les cinq panneaux s'excluent. Recomposer, le changement de format sans
recomposer et Police sont **une seule place** (l'état `bascule` d'App, une union de trois
valeurs) : ils s'excluent par construction et le compte ne bouge pas. Fichier porte
« Recomposer… » et « Thème et police… ». **Aide puis Signaler** (`signaler.ts`) :
rapport entier visible avant envoi, jamais un chemin ni une légende.

**DA** : « La page calme » (`DESIGN.md`, plan `plans/2026-10-28-da-la-page-calme.md` côté gestion).
Chrome blanc, encre gris chaud, un seul filet, police du système pour tout le chrome (aucune
police chargée pour lui) ; `--font-book` et Source Sans 3 ne servent que le livre. Trois
rayons, un rôle chacun (`--r-tag` 4, `--r-ctl` 6, `--r-panel` 10), **le papier reste carré**.
Action presque noire, **une seule par écran** (`.cta`, secondaire `.btn-second`, discret
`.link`) ; le terracotta ne vit que dans le chapitre (étiquette, repère) et la marque ; le
bleu `--link` est le focus et la sélection, et **ce qui est dessiné sur le papier garde sa
paire fixe** (`--link-paper`, `--paper-warn`), sinon le sombre rend du pâle sur du crème.
Quatre étiquettes (`.tag` : `chap`, `qual`, `main`, `pret`, gris par défaut), aucune
décorative ; le rouge est l'erreur et la destruction, jamais une étiquette. **Jamais de
bordure colorée sur un côté** (un encart a un fond pâle). Deux ombres : `--shadow-float`
pour ce qui flotte, `--shadow-sheet` pour la feuille sur la table. Six tailles, rien sous
12 px (`--fs-12` à `--fs-28`). Le sombre suit le système. **`couleurs-chrome.test.ts` lit
`styles.css` et tient chaque paire** (texte 4,5:1, frontière de champ 3:1, clair et
sombre) : une paire neuve s'y ajoute avant de partir. Les bordures d'un champ prennent
`--field-border`, celles d'un bouton qui porte son libellé prennent `--line`. La salle
sombre de la revue clavier (`--salle-*`) et les `--chip-*` sur photo ne bougent pas. `--ink-rgb`
= encre du papier, `--ui-rgb` = encre du chrome.

**La structure** : barre latérale (`Lateral.tsx`, 240 px, `⌘\`, entrée « Barre latérale » du
menu Affichage, repliée d'elle-même sous 1180 px de fenêtre tant que personne n'a tranché),
barre du haut en fil d'Ariane (`Bar` dans `App.tsx` : annuler, rétablir, Recomposer discret,
Commander secondaire **seulement si un relais est compilé** — `useRelais`, la même sonde
qu'Envoi —, « Exporter le PDF » mène à Envoi, qui est le seul chemin d'export ; aucun des
deux sur Envoi), les vues et les chapitres à gauche (`chapitres.ts` : un chapitre est une
planche dont `caption` est posée, jusqu'à la suivante). Le Livre est la planche sur sa table
et **le panneau de propriétés** (`Proprietes.tsx`, 290 px) : chapitre, disposition (le
sélecteur de gabarit, qui s'ouvre vers la gauche), moment (la prise de vue de la première
photo, si le fichier la dit), état, qualité, puis la photo choisie, son encart qualité et
ses réglages. La ligne de contexte ne garde que « Feuilleter » et l'aide du geste.
Planches : une vignette montre la page imprimée (`MiniSpread` pose les photos, `VignetteObjets` peint le reste par `peindre`, à portée d'écran seulement, rien pour une planche de photos nues) ; vues en onglets (Toutes, À vérifier, Éditées) ; **le glisser et Alt + flèches
n'existent que sur la vue complète** (réordonner entre des voisines qu'on ne voit pas serait
un piège), le clavier marche sur les cellules visibles. « À vérifier » compte ce que les
vignettes décodées ont dit : son nombre peut croître au défilement (« sombre » lit les
pixels). Le menu contextuel porte raccourcis, filets et Supprimer seul en rouge
(`Entree.raccourci|filet|danger`). Pas de zone de dépôt à l'accueil : `dragDropEnabled`
est faux, la zone mentirait.
