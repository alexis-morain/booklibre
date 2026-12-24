Extrait du CLAUDE.md le 2026-12-24. Chemins relatifs à la racine du projet.

# Les polices de l'album

**`font.rs` lit les faces du monde, et n'en embarque toujours qu'une.** `Face::parse`
(données, index) rend nom PostScript, nom lisible, métriques, genre (`glyf`/`cff`),
`variable`, et un **verdict codé** — `illisible`, `embarquement_interdit`,
`bitmap_seulement`, `cmap_illisible` — parce que le refus s'affichera un jour avec sa
raison. Une face refusée **se nomme quand même** : seule l'illisible perd son nom.
`installed()` marche les dossiers de la plate-forme aux manières de `scan.rs` (symlinks
non suivis, cachés ignorés, tri par chemin puis rang) et rend **toutes** les faces,
refusées comprises. **Jamais un glyphe n'est lu** : `lire_tables` ne tire du disque que
les huit tables de `TABLES_LUES`, la présence de `glyf`/`CFF `/`CFF2` venant du
répertoire — 787 faces d'un Mac de série en 29 ms, 4,2 % des octets. `metrics()` passe
par le même lecteur, `text_width_mm` et l'aval ne bougent pas. Trois pièges mesurés le
28/08 : `CFF2` est du CFF (sinon neuf faces indiennes tombent), un refus bitmap se
décide sur les contours **avant** les tables communes (une police `bdat` n'a pas de
`head`), et le nom se choisit **en anglais d'abord** (sinon Times s'appelle
« Times 標準體 »). La règle bitmap est « aucune table de contour », jamais « une strike
présente » : cette dernière refuserait Courier New, Monaco, Geneva et Cochin.

**Une face s'ouvre pour écrire, et alors elle garde ses octets** (`font::Embarquee`).
`Face` lit un fichier et le lâche, ce que veut la découverte ; composer une ligne est le
besoin inverse — chaque caractère demande un glyphe au `cmap` et sa chasse à `hmtx`, et
le PDF réclame le fichier lui-même. **C'est le seul endroit où une chaîne devient des
glyphes** : `text_width_mm` et l'émetteur y passent tous les deux, sinon l'album serait
mesuré sur un jeu de chasses et dessiné sur un autre. La règle de substitution y vit
aussi : un caractère que la face ne dessine pas devient `?`, jamais la case vide du
`.notdef` ; une face qui ne dessine pas `?` le laisse tomber. **WinAnsi a quitté le
projet** avec `/Widths` : plus de table de chasses par code, plus d'échappement octal.

**La police de l'album voyage avec lui, et rien ne cherche jamais une police par son
nom** (6.1 s4). `album.police` est **additif** — le précédent est `reglages` : absent veut
dire « la face du projet », donc aucune migration et un vieil album s'ouvre tel quel. Le
schéma n'a pas bougé pour lui (il est monté à 3 en 6.4, pour une autre raison). Il porte
le **nom du fichier** posé à côté d'`album.json`, et ce nom n'a que deux valeurs
(`police.ttf` pour du `glyf`, `police.otf` pour du CFF) : un `album.json` est réparable à
la main, donc `dir.join(ce qu'il dit)` serait une traversée de chemin. Les octets posés
sont ceux de `Face::extraire`, **jamais le fichier système recopié** — Helvetica Neue
sort à 14 % de sa `.ttc`. `font::face_album(dir, fichier)` est la seule porte : elle rend
la face **et** `defaut`, le code d'un fichier nommé et introuvable. **Ce cas ne fait
jamais échouer un export** : l'album sort dans la face du projet et l'écran le dit, en
haut d'Envoi comme dans le panneau *Police*.

**Le dossier qui compte est celui d'`album.json`, jamais `album.root`** (les photos).
`PdfWriter::new(album, dir)` le prend, `print`, `cover` et `build` l'ont tous en main.
`Ecrivain` passe alors en `Cow::Owned`, et **toute coupure de ligne se mesure sur la
face du document** (`Ecrivain::largeur_mm`) : `cover.rs` pour le dos et la quatrième,
`Scene::of_avec` pour la page de garde, dont le titre rétrécit jusqu'à tenir — mesuré
dans une face et dessiné dans une autre, il sortirait du massicot. `Scene::of` garde la
face du projet : le linter, le prévol et le dump raisonnent sur une planche, pas sur un
rendu. **Une recomposition détruit tout champ que `BuildOptions` ne porte pas** :
`police` y est, comme `reglages` et `densite`.

**Ce que la face ne dessine pas se compte et se montre** : `Embarquee::absents` nomme les
caractères qu'`glyphes` imprimera « ? » ; le linter les compte par texte, couverture
comprise (`caractere_absent`, quatorzième compteur, sans seuil), dans la face de l'album
(`compteurs_avec_face`) ; la commande `police_absents` les rend à l'app, qui les dessine
« ? » (`font.ts::afficher`, `substituer` sur la scène de `SpreadView`, `measureMm` mesure
le texte substitué) et les liste dans *Format* et *Envoi*. Jamais un glyphe de repli à
l'écran pour un caractère que le papier n'aura pas.

**L'app mesure les octets de l'album, jamais une police installée** (`font.ts`). La
commande `police_octets` rend les octets que l'émetteur embarquera, `chargerFace` les
enregistre en `FontFace` sous la famille interne **`booklibre-album`**, et `--font-book`
comme le canvas lisent cette pile. La parité est vraie **par construction** : mêmes
octets des deux côtés. Le crénage et les ligatures sont coupés des deux côtés
(`featureSettings`, `ctx.fontKerning`), le moteur n'en dessinant aucun. Mesuré le
29/08 : l'écart écran/moteur est de 1,6·10⁻⁵ mm pour une borne de 6,4·10⁻² mm — et
nommer la face **installée** avec le crénage du navigateur décale de 0,067 mm sur une
ligne de 74,8 mm. Le sélecteur vit dans le panneau *Police*, montre les faces refusées
grisées avec leur raison (`police.ts`, sur le modèle de `reasons.ts`), et le
« Regular » final s'élague **à l'écran** : le moteur rend ce que le fichier déclare.
Il offre **dix familles, une par voix** (`police::selection`, une liste ordonnée de
noms connus dont la première présente gagne), les 787 faces restant derrière
« toutes les polices » — cacher une police installée serait le défaut que ce panneau
existe pour éviter. **Chaque nom est écrit dans ses propres octets** (`specimen.ts`,
commande `police_apercu`, même extraction que le choix mais sans rien poser à côté
de l'album), crénage et ligatures coupés comme dans `font.ts` : un spécimen montre
ce que le livre imprimera. Deux plafonds, et ils sont la raison du compteur — 4 Mo
par face, 24 Mo en tout, au-delà de quoi le nom reste dans la police de l'interface :
une face CJK sortie de sa collection pèse 28,6 Mo et la liste en demande des dizaines.
