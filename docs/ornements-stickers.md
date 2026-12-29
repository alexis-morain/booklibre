Extrait du CLAUDE.md le 2026-12-24. Chemins relatifs à la racine du projet.

# Ornements, stickers et panneau Décor

### Les ornements (6.3 s1)

**Un ornement est un objet libre de plus, et rien d'autre n'a bougé** : il se pose, se
glisse, se tourne et se supprime avec le code de 6.2, sans une ligne de geste réécrite.
`Contenu::Ornement { pack, id }` **ne porte que l'identité** — pas de couleur, pas
d'échelle, pas de miroir : la boîte tient la taille, l'angle est déjà là, et un champ de
plus serait une seconde source de vérité pour une géométrie qu'`Objet` détient.
`Role::Ornement { index, pack, id }` fait pareil côté scène : **la scène ne connaît pas
les chemins**, le dessin est affaire de rendu, et la parité Rust/TypeScript porte donc
sur la boîte, l'angle et l'identité, pas sur des milliers de coordonnées que les deux
côtés recalculeraient chacun de son côté.

**Le mot « clipart » a quitté le projet.** `CONTRIBUTING.md` porte désormais la frontière
publiquement, réécrite le 29/11 : l'ornement typographique entre sous son nom, et le
**sticker** aussi, sous le sien (dessin vectoriel en couleur d'un pack, CC0 ou domaine
public, permis sur une photo, jamais à travers le pli), avec le fond de page uni et le bord
blanc d'une photo ; depuis le 28/12, un contour vectoriel autour d'une photo et une forme unie aussi ;
masques en pixels, textures, ombres, fonds à motif ou à image, cadres fantaisie et toute
retouche des pixels restent refusés. `CONTEXT.md` définit les deux mots et interdit l'un
comme synonyme de l'autre. Le carnet est codé (C-s1, C-s2, voir « La case carnet » et « La famille carnet ») ; le sticker l'est dans le moteur (S-s1, voir « Les stickers ») ; le fond de page l'est (F-s1, F-s2) et le thème aussi (T-s1, voir « Le thème »).

**La boîte d'un ornement garde le rapport de son `viewBox`** (`Dessin::rapport`,
`ornement.ts::rapport`), et c'est la décision dont tout le reste découle : la boîte **est**
l'encre, donc « le rectangle d'un objet libre est sa boîte » reste vrai sans exception, et
le pli comme la coupe mesurent exactement ce qui s'imprime. Le redimensionnement est donc
proportionnel — `tailler` prend un rapport optionnel, et **le plancher entre dans le même
maximum**, sinon il écraserait la forme au moment précis où la boîte devient petite.
Mesuré à l'écran le 06/09 : 0,7058 après un glissement de coin, soit 12/17 à la
quatrième décimale.

**Le pack est de la donnée compilée, jamais un dossier de l'utilisateur** :
`assets/ornements/pack.toml` plus un `.svg` par actif. Contribuer, c'est une entrée et un
fichier, sans une ligne de Rust — **ni de TypeScript** : l'app lit le pack du moteur
(`--dump-ornements`, commande `ornements`, `/__dev/ornements`), donc une seconde liste ne
peut pas dériver puisqu'il n'y en a pas. Trois refus tenus par des tests : licence hors de
`{CC0-1.0, PD}`, champ manquant, `.svg` hors sous-ensemble. Le manifeste **refuse au lieu
d'ignorer** toute ligne qu'il ne comprend pas : un lecteur tolérant est celui qui laisse
passer une faute de frappe dans une licence.

**Le sous-ensemble SVG est `<svg viewBox>`, `<path d>`, `M m L l H h V v C c Z z`,
`fill-rule`, et rien d'autre** — le domaine où la traduction en opérateurs PDF est
littérale. Le refus se prononce **à la fabrication du pack**, jamais au chargement :
personne ne dépose de SVG dans un album, donc un message à l'écran serait un message que
personne ne devrait lire. `lire_svg` rend un dessin **normalisé** — absolu, droites et
cubiques —, si bien qu'aucun rendu n'interprète de SVG : le PDF émet les opérateurs, et
`ornement.ts::attributD` écrit le tracé **une fois** pour le `<path>` du DOM et le
`Path2D` du canvas. Trois pièges mesurés le 06/09 : une paire de coordonnées après un `M`
est un `L` (deux des trois actifs livrés en portent), `c0,0.931-33.845,3.722` porte six
nombres où le signe tient lieu de séparateur, et un `Z` ramène le point courant au départ
du sous-chemin — sans quoi le dessin dérive sans qu'aucune commande soit fausse.

**Un analyseur écrit à la main refuse ou casse là où personne ne regarde**, et quatre
défauts l'ont montré, tous trouvés en relecture et aucun par un actif du pack. Un fichier
qui s'arrête sur son `=` **paniquait** ; un nombre après un `Z` **bouclait à l'infini** ;
un commentaire sauté jusqu'au premier `>` venu faisait **revenir à l'encre un chemin
commenté** (`<!-- ancien <path/> <path d="…"/> -->` rendait deux chemins au lieu
d'aucun) ; et un `<path>` sans `d` entrait comme un chemin vide, l'émetteur posant alors
un `f` sans le moindre tracé devant. Aucun n'est atteignable depuis un album — le pack
est compilé — et tous les quatre frappaient la personne à qui ce module doit un message
clair : le contributeur. La leçon est dans le module : **refuser, jamais ignorer**.

**Une seule rotation dans le projet.** Un bloc tourne par `Tm`, un ornement par `cm`, et
les quatre coefficients sortent de `pdf::coefficients_rotation`, appelée par les deux ;
le test compare les deux flux au même angle. **`Td` reste `Td`** : un album sans ornement
rend le PDF de `main` à l'octet, revérifié à 214 814 octets. Un ornement est noir, un seul
remplissage, et il s'écrit `0 0 0 rg` et non `0 g` — ce document déclare un espace de
couleur et un OutputIntent, et faire entrer DeviceGray par un fleuron mettrait un second
espace devant veraPDF sans rien acheter. **PASS PDF/A-2b** avec neuf ornements dedans.
Un identifiant qu'aucun pack ne porte **ne dessine rien et ne fait rien échouer** : un
`album.json` se répare à la main, donc cet état est atteignable.

**L'encre tombe dans la boîte, et c'est mesuré au raster**
(`scripts/ornement-encre.py`, dans `check.sh` à côté de `pdf-png`, macOS seulement).
Trois poses, dix pixels par millimètre — à 72 ppp un demi-millimètre vaut un pixel et
demi et la mesure battrait au hasard. **La flèche est la sonde** : elle touche ses quatre
bords, là où un filet en losange se termine en pointe et absorbe un millimètre d'erreur
en silence. Vérifié en mutant la matrice de trois points : le losange passe à +0,20 mm et
laisse vert, la flèche à +1,00 mm et rougit. Chiffres :
`docs/mesures/2026-09-06-l-ornement.json`.

**6.3 s2 est faite**, et elle est ci-dessous, moins son compteur qui vit avec les autres
dans « Le linter, la reprise et le prévol devant un objet libre ». Le pack porte
**35 actifs** (#58, normalisés par `scripts/ornement-normaliser.py`). Les cartouches
n'ont aucun gisement libre sur Commons : trois familles, `fleuron`, `filet`,
`separateur`, et pas de quatrième.

### Les stickers (S-s1)

**Un sticker est un objet libre de plus, calqué sur l'ornement** : `Contenu::Sticker { pack, id }`
ne porte que l'identité, `Role::Sticker { index, pack, id }` côté scène (Rust et `scene.ts`), la
boîte garde le rapport du `viewBox`, et il se pose, se glisse, se tourne et se supprime avec le
code de 6.2. Ce qui change : **ses couleurs sont les siennes**, une par chemin, et `Objet::couleur`
ne s'y applique **jamais** (S-s0, décision 5 : un thème choisit ses stickers, il ne les repeint
pas) ; aucune encre ne suit non plus le fond de la page. Le sélecteur de couleur est absent du
popover. Détail de la décision : `plans/2026-11-29-note-decision-stickers.md` (côté gestion).

**Le lecteur** (`sticker.rs`) réutilise ceux des ornements (chemins, `viewBox`, manifeste
`[[sticker]]` via `ornement::toml_tables`) et **ne lit que des `<path>`** : les formes sont
converties par le script hors dépôt. Il gagne `fill` (**obligatoire**, exactement `#rrggbb`, rendu en
minuscules) et `fill-rule`, **et refuse tout autre attribut** (`stroke`, `opacity`, `style`,
`transform`, `class`…), là où le lecteur d'ornements n'en refuse que deux : refuser, jamais
ignorer. Plafonds de la note, refusés **à la fabrication du pack** : 16 Ko de flux compressé
(`pdf::octets_de_sticker`, mesuré sur ce que le PDF écrit) et 24 couleurs par sticker.

**Le PDF** : `pdf::poser_dessin` (le `q`, la rotation, la matrice du `viewBox`) est écrit une fois
pour l'ornement et le sticker — l'ornement rend les mêmes octets qu'avant —, puis `sticker_chemins`
écrit `r g b rg` quand la couleur change, jamais `g`. Un nom que le catalogue ne porte pas ne dessine
rien et ne fait rien échouer. **Deux packs** : `assets/stickers/test/` (trois
dessins CC0, pack `"test"`, `sticker::PACK_DE_TEST`) donne de la matière aux tests, et le pack livré `booklibre` (S-s3, section suivante). **Il n'est
jamais exposé** : `sticker::exposes()` (le catalogue moins lui) est la seule liste que rendent la
commande Tauri `stickers`, `--dump-stickers` et `/__dev/stickers` ; seul `--dump-stickers
--avec-stickers-de-test` le donne, pour les tests. Le moteur, lui, le résout toujours (`catalogue`,
`par_id`, PDF, prévol). S-s3 a apporté le vrai pack, ses thèmes et `LICENCES.md`. L'app lit la liste
exposée comme celle des ornements (`sticker.ts`) ; `demo-enregistrer.py` enregistre la route.
**Deux listes côté app depuis S-s2** : voir « Le sélecteur de stickers ».

**Un sticker inconnu ne se tait pas.** Pack ou id absents du catalogue (faute de frappe, album d'un
Booklibre plus récent) : le PDF ne dessine rien et n'échoue pas, **mais le prévol bloque**
(`sticker_inconnu`, destination « planche », message FR/EN qui nomme planche, pack et id et dit de le
supprimer ou d'ouvrir l'album avec un Booklibre plus récent), parce que le livre imprimé n'aurait pas
ce que l'écran annonce. À l'écran (DOM et canvas) il se dessine en **boîte pointillée « Sticker
absent »**, qu'on peut voir, choisir et supprimer. L'audit n'a pas de compteur pour lui : ses compteurs
mesurent des défauts de composition, et le prévol, qui bloque l'envoi, est l'endroit naturel.

**Le linter** : `sticker_sur_photo` (quinzième compteur), une ligne par sticker dont la boîte recouvre
une case (`scene::recouvre`) ; **sans seuil** — il compte, détaille, ne décide pas, comme les trois
compteurs de la main. Le prévol, lui, mord sur un sticker comme sur tout objet (`objet_coupe`,
`objet_pli`). **Le banc** `banc_octets_d_un_album_sans_objet_libre` reste à 214 821 octets, `cmp` contre
`main`. `scripts/ornement-encre.py` mesure aussi trois stickers au raster (seuil « différent du
papier », les teintes claires échappant au « < 128 » des ornements) ; mutation de 4 pt dans
`sticker_op` : cœur et palmier rougissent, le ballon tourné non (une pose tournée mesure mal une
erreur fine, comme `filet-flare`).

### Le sélecteur de stickers (S-s2)

**Deux listes, deux usages.** `sticker.ts` tient les stickers **proposés** (`setStickers`, commande
`stickers` = `exposes()`) et ceux que **le moteur connaît** (`setStickersConnus`, commande
`stickers_connus` = `catalogue()`, route `/__dev/stickers-connus`, pack d'essai compris). `stickerDe`
cherche dans les connus, puis dans les proposés : l'écran dessine ce que le prévol et le PDF
résolvent, la règle « connu » de `sticker_inconnu`, et « Sticker absent » ne s'affiche plus que
pour un nom que le moteur ignore aussi. Le sélecteur, lui, ne lit que les proposés ; ne jamais lui
donner les connus. En développement, `BOOKLIBRE_STICKERS_DE_TEST=1` met le pack d'essai dans
`/__dev/stickers` pour voir le sélecteur plein.

**`StickerPicker.tsx` a été fusionné avec le sélecteur d'ornements** dans `DecorPicker.tsx` (voir « Le panneau
Décor »). Ce qui reste de S-s2 : les **groupes** (`sticker.ts::groupes`) — le thème de l'album (`album.theme`, champ
`stickers` du `.toml`, un sticker désigné par son seul identifiant) dans l'ordre du thème, puis les autres sans
doublon ; un identifiant que le pack n'a pas est passé, un groupe vide n'existe pas. Un bouton natif par sticker,
nommé par `titre_fr`/`titre_en`. Aucun sticker proposé : une phrase (`sticker.vide`), pas de bouton mort.
**Pose** : `addSticker` et `addOrnement` passent par `addDessin` (naissance hors des cases, tiers de
page, rapport du dessin). **Presse-papier** : `lire` accepte un sticker de tout pack non vide, sans
couleur ; un nom inconnu se colle et se dessine « Sticker absent ». **À propos** : une ligne par pack
proposé, licence et auteur de ses métadonnées (`attributions`), rien tant que le pack est vide.
**Le focus après la pose reste au corps de la page, exprès.** Un bouton qui le garderait (le
déclencheur « Décor ») ferait renvoyer les flèches par le gestionnaire global
d'`App` (un `BUTTON` focalisé garde ses touches), et le proxy de l'objet posé les prendrait pour
marcher d'une case à l'autre au lieu de pousser l'objet. Au corps, les flèches poussent l'objet
(`nudgeObjet`). Les grilles ouvertes depuis le menu se ferment au changement d'album, de planche ou de vue.
Non fait ici : le menu contextuel d'un sticker déjà posé (il n'a que
les entrées des objets libres).

### Le pack de stickers (S-s3)

**Le pack `booklibre`** (`sticker::PACK_LIVRE`, `assets/stickers/booklibre/`) : **115 stickers**, CC0-1.0,
dessinés pour Booklibre par l'agent à la demande d'Alexis Morain (aucune source tierce, D2). Le seul pack
que `exposes()` rende. Les SVG viennent de `depot/stickers/svg/` (côté gestion, `fabriquer.py` les écrit
depuis `registre.py` et `pack_*.py`) : **le dépôt ne garde pas le script de fabrication**, il n'est pas
l'outil d'un contributeur, et le pack est des fichiers qu'on remplace. `cigogne.svg`, orphelin de
`depot/stickers/svg/` (hors registre), n'est pas entré. `pack.toml` porte, par sticker, id, fichier,
`titre.fr`, `titre.en` (les noms vocaux, **distincts** d'un sticker à l'autre : un test), licence, auteur
(`Booklibre`), source ; les noms ont été écrits à la main depuis l'id, **en anglais américain** (Airplane, Ladybug, Stroller, Soccer ball, Life ring : public mondial). Les fichiers sont compilés par la
macro `fichiers!` de `sticker.rs` : ajouter un sticker, c'est le `.svg`, son bloc `pack.toml`, sa ligne de
`LICENCES.md` **et** son id dans `PACKS` (un test compare le dossier à la liste compilée).

**`LICENCES.md` est écrit à la main**, une ligne de tableau par fichier (contrairement à celui des
ornements, engendré). **Les trois refus, chacun testé sur le pack réel et sur un cas fabriqué** :
*licence* (`verifier_licences` : un `.svg` sans ligne, une ligne sans `.svg`, un doublon, une
contradiction avec le manifeste), *champ* (chacun des sept champs retiré du manifeste livré, un champ vide
valant absent), *sous-ensemble* (le lecteur sur les 115 : chemins seuls, `fill`, 16 Ko, 24 couleurs ;
mesuré : max 2 083 o et 7 couleurs). Chaque refus a été **vu rouge sur le pack réel muté**
(ligne retirée, `.svg` orphelin, `titre.en` retiré, `stroke` ajouté), puis remis.

**Les thèmes** : `stickers` des cinq `.toml` (29, 29, 36, 34 et 50) vient du registre, **les plus évidents
du thème d'abord** (alliances, gâteau, palmier, biberon, maison), les partagés ensuite. Un test (`theme/tests.rs`)
exige que chaque id existe dans le pack exposé, sans doublon, et que chaque sticker soit rangé par un
thème au moins. **`EMPREINTES_THEMES` n'a pas bougé** : poser un thème ne pose aucun sticker. Le sélecteur
montre « Thème : X » puis « Tous les stickers ». **PDF** : un sticker de chaque thème dans un même PDF
passe PDF/A-2b (`un_sticker_de_chaque_theme_passe_pdf_a_2b`, veraPDF requis comme les thèmes) ;
`scripts/ornement-encre.py` mesure aussi cinq stickers du vrai pack (voilier, gâteau, boussole, colombe
tournée, phare), sans le ralentir (1,14 s avant et après). **Poids** :
`docs/mesures/2026-11-30-le-pack-de-stickers.json` (+165 Ko au binaire, rien au bundle web ; `--dump-stickers`
pèse 1,1 Mo en JSON et part **deux fois** à l'ouverture, `stickers` et `stickers_connus`).

### Le panneau Décor

**Un seul bouton, une seule entrée de menu, un seul panneau** (`DecorPicker.tsx`) : « Décor » / « Decoration »
dans la barre contextuelle à côté de « Bloc de texte », « Ajouter un décor… » dans le menu d'une page
(`EntreeId` `decor`). Il remplace `StickerPicker.tsx` et `OrnementPicker.tsx` (supprimés), clés i18n
`ornement.ajouter*` et `sticker.ajouter*` comprises. **Ordre** : les stickers du thème (« Thème : X »), puis les
autres (« Autres stickers » ; « Stickers » sans thème), puis les ornements par famille (« Ornements : Fleurons »,
filets, séparateurs). Le dessin en couleur avant le dessin à l'encre : un ornement prend la couleur qu'on lui règle
après la pose. **Intact** : boutons natifs nommés par le titre du pack en FR et EN, pas de `listbox` (les flèches
n'y naviguent pas), Échap referme et rend le focus au bouton, **les deux états vides** (`sticker-vide`,
`ornement-vide`, chacun à sa place), le pack `test` caché (`sticker::exposes()`), la démo web (aucun appel Tauri),
le focus au corps de la page après la pose (les flèches poussent l'objet).

**Tout entier dans la fenêtre, à toute taille.** Le défaut (« petite et coupée ») avait deux causes. Sous le bouton
de la colonne des propriétés, `placerAGauche` bornait la hauteur à ce qui restait **sous** le bouton : posé en bas
de la colonne, il ne lui restait que **142 px** (mesuré à 1280 × 800). Et au clic droit, un panneau en position fixe
au `left` du pointeur **se rétrécissait à ce qui restait à sa droite** avant d'être mesuré, puis rabattu : petit.
`popover.ts::placerPanneau(ancre, voulu, fenêtre, {aDroite})` pose un panneau de choix : largeur
`min(560, fenêtre − 16)`, sous l'ancre quand la hauteur voulue (au plus 560) y tient, **retourné au-dessus** sinon,
du côté le plus grand s'il fait au moins 300 px, **sinon sur toute la hauteur de la fenêtre** ; il défile en interne
(`maxHeight`). `panneauFixe.ts::usePanneauPlace` le mesure dans un effet de mise en page, à sa largeur et sans
plafond (`scrollHeight`), avant la peinture (il naît `visibility: hidden`), et se replace au `resize`.
`PanneauAuPointeur.tsx` (ex-`GrilleAuPointeur` d'`App`) en est l'enveloppe au point d'un clic droit : Échap et clic
dehors ferment, **le premier bouton prend le focus une fois placé** (un élément caché ne le prend pas). Les
vignettes de sticker passent de 64 à **72 px** (sept par ligne). Vérifié à 900 × 600, 1280 × 800 et 1920 × 1080,
au bouton et au clic droit aux quatre bords (droite, bas, coin, milieu) : jamais sous 8 px d'un bord.

### L'ornement se pose (6.3 s2)

**Le sélecteur d'ornements n'existe plus à part** : depuis la première passe des retours d'Alexis, les
ornements et les stickers sont **un seul panneau « Décor »** (`DecorPicker.tsx`, voir « Le panneau Décor »).
Ce qui reste vrai : il **montre des dessins, pas des noms** (une entrée *est* le dessin, en SVG inline, le titre du
pack la nomme pour VoiceOver et au survol), les familles sont `fleuron`, `filet`, `separateur` et cet ordre vit dans
`ornement.ts` et non dans le manifeste (une PR de données ne déplace pas les groupes), un pack vide — moteur plus
vieux que la fenêtre — rend **une phrase, jamais une grille vide**. Le nom du pack ne voyage pas dans le dump (un
ornement y porte son identifiant) : `ornement.ts::PACK_INTERNE` en est le miroir, et c'est la pose qui l'écrit.

**Un objet libre naît hors des cases photo, et les deux contenus passent par la même
porte.** `addObjet` et le nouvel `addOrnement` prennent **en plus** les rectangles des
cases, en repère moteur ; `App::poser` les rassemble (`slotsFor` puis `retournerBoite`,
comme il le fait déjà pour `boiteDePage`) et choisit l'objet posé. Le contrat, dans cet
ordre. **Liste vide ou absente : la position d'hier, au millimètre** — c'est ce qui garde
verts, sans y toucher, les tests de naissance d'avant. Sinon on part de cette position et,
si la boîte y recouvre une photo, on glisse à la position libre **la plus proche de
celle-là**, cherchée sur une grille de 24 × 24 dans la boîte de page, candidates ordonnées
par distance : c'est une aide à la pose, pas une mise en page, et il n'y a pas d'algorithme
de plus grand rectangle vide. **Aucune position libre : on pose quand même**, à la place
d'hier, et la ligne de statut le dit — refuser serait un cul-de-sac. « Recouvre » est un
chevauchement **strict** et une tangence ne recouvre pas. C'est `scene.ts::recouvre` qui
répond, le port de `scene.rs::recouvre` : la géométrie de l'app vit dans `scene.ts` avec
`horsMarge` et `retenirAuPli`, jamais dans le module des éditions, et une règle qui aurait
deux maisons dans deux langues en aurait bientôt quatre. La naissance l'appelle **aux deux
angles zéro** — un objet neuf n'est jamais tourné, une case ne l'est jamais — et il rend
alors ce qu'un chevauchement droit rendrait, au bit.

**Un ornement naît au tiers de la largeur de la page** (`ORNEMENT_PART`), **et sa boîte
garde le rapport de son dessin dès la première image** : si la hauteur qui en découle
dépassait la page, c'est la hauteur qui commande et la largeur qui suit. « La boîte **est**
l'encre » n'a pas d'exception, pas même à la naissance, comme `tailler` le tient ensuite.
Ni plancher ni plafond de plus : la main retaille.

**À propos crédite le pack, et seulement quand il est là** : créditer un pack absent serait
un mensonge dans le seul écran dont c'est tout le métier de dire ce qui voyage à
l'intérieur, et le cas est atteignable. Le détail par actif reste dans
`assets/ornements/LICENCES.md`, engendré et déjà testé pour sa fraîcheur. `notices.sh` et
`NOTICES.md` ne bougent pas : ils portent les obligations des bibliothèques tierces sous
copyleft, et un actif CC0 n'en est pas une.

## « Transformer cette page » (`transformer.rs`)

`transformer::variantes_de(dir, album, planche, graine, combien)` rend jusqu'à
`combien` variantes d'une planche de une à huit photos, en deux styles, Tirages et
Formes, ou la raison de n'en rendre aucune. Elle n'écrit que des places
(`cadre`), des habits, un fond et des objets ajoutés à la fin ; `ajouts` dit où
ils commencent. Aucune IA : des essais tirés d'une graine, puis un jugement qui
refuse un visage coupé ou couvert, une définition sous le seuil, une photo trop
cachée, un texte touché. Avant de montrer ou d'imprimer une variante, appeler
`poser_l_ecriture(dir)` : le nom de chapitre s'y écrit en Caveat, et la planche
ne fait que nommer le fichier. Pour juger à l'œil : `scripts/planche-contact.py`.

Trois règles qui ne se devinent pas à la lecture :

- **Formes part de la photo** : la fenêtre prend ses proportions, puis le contour
  qui en garde le plus est favorisé. Sous `GARDE_MIN` (0,55 de la photo, recadrage
  et contour compris, hors zoom choisi à la main), la variante est refusée : une 4:3 tient dans un rond, une
  3:2 non.
- **Une photo seule ne laisse pas la page d'en face nue** : le nom du chapitre y
  est écrit en grand, sinon des papiers scotchés (Tirages) ou des formes de
  couleur (Formes). Seule exception, la page de gauche de la première planche,
  collée dans la couverture chez certains imprimeurs.
- **Ce que la main a posé passe d'abord** : le nom du chapitre change de coin
  plutôt que de couvrir un texte ou un sticker, une forme posée à la main garde
  au moins un tiers de ce qu'on en voyait, et aucune légende ne finit sous un
  sticker, sur une autre légende ou sous 90 % de son corps.
- **Un adhésif tient une photo, et une seule** : une partie dessus, une partie sur
  le papier, rien sur une voisine (`tient_sa_photo`). Trois au plus par planche ;
  sans place honnête, il n'y en a pas.
