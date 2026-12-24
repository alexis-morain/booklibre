# Booklibre (ex-Colophon), pilote technique

Ce fichier possède la **technique** : le moteur, l'app, le gate, les pièges de code,
l'architecture. La **gestion** (le cap, la publication, les fournisseurs, le verdict
papier, le lancement, les arbitrages produit) vit hors du dépôt, dans
`~/Documents/08_IA/02_Outputs/Booklibre/CLAUDE.md`. Une session cloud ne voit que ce
fichier : tout ce qu'il faut pour coder est ici, et rien d'autre n'est supposé.

Le glossaire du domaine est `CONTEXT.md`. Un synonyme dans un diff est un rapport de bug
qui attend.

Logiciel libre d'albums photo : un dossier en entrée, composition automatique, tout
modifiable, PDF prêt à imprimer. Tauri 2 (Rust + React), GPL-3.0, version 1.4.0 : `release.yml` refuse un tag
si les quatre fichiers de version ou la section `## [X.Y.Z]` du CHANGELOG manquent. Depuis la
1.1, la release compile le relais réel et les tarifs (variables du dépôt
`BOOKLIBRE_RELAIS_REEL` et `BOOKLIBRE_TARIFS_REEL`), depuis la 1.3 l'API de l'aperçu
(`BOOKLIBRE_APERCU_REEL`) ; `mas.sh` les retire. Le tag `v1.0.0` (`b222272`) existe, ne sort jamais (import
Photos cassé) et ne se repose pas ; au Mac App Store, la 1.0.0 (build 173) a été retirée de la revue et la 1.1.0 (build 198) y attend, sortie manuelle.

**Le logiciel s'appelle Booklibre, le code aussi (N-s2).** Tout ce
qu'un utilisateur lit dit Booklibre : `productName`, fenêtre, menus, i18n, installeurs,
CLI `booklibre`, page de fin (« Composé le … avec Booklibre {version}. », titre
« Colophon » inchangé), `/Producer` et `x:xmptk`, liens (`booklibre.app`,
`hello@booklibre.app`, `github.com/alexis-morain/booklibre`). Les crates, les modules
et les variables s'appellent `booklibre-*` / `BOOKLIBRE_*` depuis N-s2. **Gardent le nom
Colophon, exprès** : la page de fin (clé `colophon` d'`album.json`, `colophon.rs`,
`setColophon`/`hasColophon`, clés i18n `*.colophon.*`, `colophon_size_mm`), le pack
d'ornements `colophon` (`PACK_INTERNE`, cité par les albums), le fichier `colophon.log` du dossier de données ; les clés `localStorage` s'appellent
`booklibre.langue|maj|impression|recents|rendu` et `stockage.ts::lireCle` relit l'ancienne
clé `colophon.*` (recopiée sous la neuve) : ne jamais la retirer,
l'identifiant `fr.morain.colophon`, l'ancien dossier d'import `~/Pictures/Colophon`
(`photos::DOSSIER_D_AVANT`, toujours accepté : les photos déjà importées y vivent), le petit
dépôt `colophon-site` (renvois Pages de la 1.0.1), et **l'`UpgradeCode` du MSI**,
épinglé dans `tauri.conf.json` à la
valeur lue par `msiinfo` dans le MSI publié de `v1.0.1` (le UUID v5 de
`Colophon.exe.app.x64`) : sans lui, Tauri le dérive du `productName` et la 1.1
s'installerait à côté de la 1.0.1. `i18n.test.ts` refuse « Colophon » dans toute chaîne
sauf trois anglaises qui nomment la page ; `le_renommage_garde_l_identifiant_et_l_upgrade_code`
tient la configuration. L'updater interroge `booklibre.app/latest.json` puis GitHub ;
`maj-site.yml` publie le premier à la publication d'une release, inerte sans
`CLOUDFLARE_API_TOKEN`. Le nom est dans chaque PDF : le banc
`banc_octets_d_un_album_sans_objet_libre` rend désormais **214 821 o** (les 214 814 cités
plus bas sont ceux de l'ancien nom, et le code de R-s1 les rend encore avec lui), et
`EMPREINTE_SANS_FOND` de `cover.rs` a été reprise de même.

**Le dossier d'import est `~/Pictures/Booklibre/<album>` (N-s1).** Un album importé avant
lui vit sous `~/Pictures/Colophon/<album>` et `album.root` y pointe : `photos::dossier_propose`
réutilise ce dossier s'il existe (un réimport ne recopie rien), `dossier_d_import_valide`
accepte les deux bases, et rien n'est jamais déplacé. La phrase de la photothèque
(`Info.macos.plist`, `Info.mas.plist`, les deux `InfoPlist.strings`) nomme le nouveau dossier, un
test le tient.

## Si tu es une session cloud, commence par ça

```bash
./scripts/install-cloud-deps.sh
```

Il pose deux choses que l'image n'a pas, et sans lesquelles le gate ment :

- les **dépendances système de Tauri** (webkit2gtk et compagnie), sans quoi
  `cargo build` échoue sur `booklibre-app` et rien d'autre ne se lit dans l'erreur ;
- les **paquets npm** de `crates/booklibre-app`. Mesuré le 27/08 : sans `node_modules`,
  `npx tsc --noEmit` sort 1088 erreurs de résolution de modules, aucune ne parlant d'un
  type du projet, et `vitest` ne démarre jamais. Le gate rend 2 sans que rien du projet
  soit en cause. La CI ne voit pas ce piège, elle fait son `npm ci` en étape séparée.

Le script ne sort jamais en échec et se saute tout seul partout ailleurs qu'en session
cloud. Compter environ quatre minutes pour le premier `cargo build --release` derrière.

Il n'est **pas** branché en hook : ce dépôt n'exécute rien tout seul au démarrage d'une
session. On l'appelle, explicitement, et ça se voit.

## Le gate

`./scripts/check.sh` est la seule définition de ce qui est vert. La CI ne fait que
l'installer et le lancer, sur macOS, Ubuntu et Windows. Une règle qui n'existerait que
dans la CI serait une règle que personne ne peut vérifier avant de pousser.

Un seul saut est légitime hors du Mac, et le script l'annonce lui-même : **`pdf-png`**,
qui dépend de `sips`, donc de macOS. Tout autre saut est un échec, pas une tolérance.
Le linter d'albums, lui, ne se saute plus jamais : fiches absentes, gate rouge.

### Le linter tourne partout, les photos ne voyagent pas

Le linter recompose les trois jeux de référence avec le code du jour, puis les audite :
c'est lui qui attrape une régression du Composer avant qu'elle ne parte. Les photos
(5,7 Go) restent sur le Mac ; ce qui voyage, c'est leur relevé — les fiches versionnées
de `crates/booklibre-core/fiches/`, régénérées par `scripts/fiches.sh` quand l'analyse
change. Sans les photos, `check.sh` compose depuis les fiches (`--depuis-fiches`, qui
s'arrête avant les pixels et le dit : ni vignettes, ni PDF, ni couverture) et audite
pareil — l'audit lit le `releve.json` posé à côté de l'album, et **refuse de noter**
quand il n'a ni photos ni relevé, plutôt que de laisser le compteur de résolution muet.
**Le GPS sort des fiches arrondi** (`releve::gps_public`, dans `Releve::ecrire`) : la
décimale la plus grossière sous laquelle `places::nearest` nomme encore la même ville,
une décimale (≈ 11 km) pour 99 % des points, jamais le mètre. Les fiches sont publiques
et ce sont des vacances. Un arrondi aveugle au kilomètre changeait deux titres de
chapitre (Roissy, Crozon) et rougissait l'identité ; garder la ville point par point la
tient par construction, parce que tout ce que la composition demande à une coordonnée
passe par `nearest`. Le chemin des photos lit toujours le chiffre de l'appareil.

Sur le Mac, `check.sh` prouve à chaque passage que les deux chemins rendent le même
`album.json` à l'octet (`root` excepté, normalisé par `scripts/identite-fiches.py`), la
même `curation.json`, et le même verdict de linter, compteur par compteur. Cette
identité est le test de la fonctionnalité **et** le test de fraîcheur des fiches, comme
la fixture de scène l'est pour le dump de géométrie : une fiche qui a vieilli rougit là,
avec `./scripts/fiches.sh` pour remède.

### Le régime de fusion

Le vert des trois OS suffit pour tout, et la fusion depuis le téléphone est légitime,
y compris pour une PR qui touche `layout`, `gabarit`, `audit`, `pipeline`, `prevol` ou
les seuils. (L'ancien régime 1 — `check.sh` local avant fusion pour ces fichiers — est
aboli depuis que le gate est portable, 27/08.)

`ai-review.yml` relit les PR d'Alexis (branches du dépôt, hors `pr-*`, hors
brouillon, 10 lignes ajoutées ou supprimées et plus) par une session Claude neuve,
sans le contexte de la session qui a écrit : justesse d'abord, géométries jumelles
comprises. Il commente, ne bloque rien et n'est pas un check requis ; le label
`ai-review` redemande un passage après de nouveaux commits.

## La vague en cours

**Les chantiers A à L du test à l'écran sont fusionnés (#55 à #77), avec #41 et #52.**
Ce qu'ils ont posé, et qui se lit plus bas : la fiche d'une photo et son original
(F-s1), l'alerte de qualité (G-s1), les dates dans les légendes (H-s1), Envoi pour
Cloudprinter seul avec le dossier préparé et la couverture composée (K-s1), la sortie
d'un export bloqué par la résolution et le glisser depuis la réserve (L-s1), lopdf 0.42
(#41) et le passe-plat JPEG vérifié (#52). Le code de commande de K-s2 reste dans le
moteur et la CLI ; l'écran de K-s3 est retiré de l'app (S-s3a), et Commander revient par le
relais (S-s3), inerte dans un build de release publié.
Ce qui suit est l'état laissé par les vagues 2 à 6.

**2.6, la page qui tourne, est close — et la vague 2 avec elle (28/08).** Session 1
livrée le 27/08 : le geste au coin, le clavier, le mouvement réduit, le *fait quand*
tenu sur ses cinq points et mesuré. Les sept verdicts humains du bundle sont tombés le
28/08, tous favorables : la session 2 n'avait rien à coder, et **l'état actuel est
figé** — `DUREE_TOUR`/`DUREE_MIN` restent, une demande pendant un tour reste avalée,
pas de chantier tactile. **La lamelle est levée (1.2-c)** : la page se courbe, en rendu
maison, douze lamelles CSS 3D dont `feuille.ts::courbe` donne les angles — aucune
bibliothèque, donc aucun audit dû ; une bibliothèque de courbure qui entrerait un jour
passerait l'audit GPL-3.0 avant sa première ligne. Le geste vit dans la visionneuse,
**jamais dans l'éditeur** — la seule surface de lecture du projet, les autres vues étant une
grille, une table lumineuse et une revue photo par photo.

**La feuille**, et c'est le modèle du livre : elle porte au recto la page de droite de la
planche N, au verso la page de gauche de la planche N + 1 — donc un tour ne demande que
les deux planches qu'il joint. `feuille.ts` décide (faces, coin, relâchement, courbe),
`raster.ts` dessine chaque page une fois dans un canvas que personne ne monte,
`Feuilletage.tsx` assemble quatre morceaux par `drawImage`. **Ce qui bouge est une image
du PDF, jamais un redessin de la scène.** Trois règles à ne pas défaire : sans les images
des deux planches, aucune feuille ne se monte et le changement se fait sec ; une feuille
en vol garde la main jusqu'au bout, et un saut la retire ; `prefers-reduced-motion`
supprime le mouvement au lieu de le raccourcir.

**Une seule visionneuse (1.2-c)** : « Feuilleter » (barre de l'éditeur, menu, ⇧⌘P,
Envoi) est l'aperçu fidèle. Sur la couverture elle montre le **livre fermé** —
`Livre3D`, son avant découpé dans le PDF de couverture (`lecture.ts::decoupeAvant`) —
qui s'ouvre : il se met de face, puis son plat tourne autour du dos comme une feuille
(`feuilleDe(COUVERTURE, 1)`, verso = page gauche de la planche 1, à gauche la table), et
← depuis la planche 1 le referme. La **loupe** montre une page seule, tirée à sa taille
(`lecture.ts::largeurDeLoupe`, jamais un agrandissement CSS), flèches page par page,
Échap la referme (`Tourneur::fermerLoupe`) ; « Couverture à plat » est la loupe de la
couverture. La barre de la visionneuse rend le focus après un clic : le clavier d'App se
tait devant un bouton.

**La vague 3 est close** (3.1, 3.2 et 3.3 dans `main`). 3.1 a fait de `focal` un point
de l'image, invariant au ratio ; 3.2 est la bascule, qui en est le premier usage ; 3.3
retire le verdict de la reprise à travers une bascule (« non mesurable ») au lieu de
compter les replis machine comme des mains. **La vague 4 est close sauf 4.2**, différée
(compenser le papier sans épreuve imprimée serait deviner). **5.1 et 5.2 sont dans
`main`** (les sidecars Takeout et la photothèque, voir « Le moteur » et « La
photothèque du Mac ») ; **5.3 aussi** (le RAW, voir « Le moteur ») : la vague 5 est
codée en entier, son *fait quand* attend le parcours depuis Photos dans la fenêtre.

**6.1 est close, ses quatre sessions faites.** s1 : le moteur *lit* les polices du
système. s2 : il sait **sortir une face de son fichier** (`Face::extraire`, chirurgie
de table, jamais de glyphe) — les deux étaient de capacité, le PDF ne bougeait pas d'un
octet. s3 : **le composite**, où chaque octet de chaque PDF change et pas un pixel de
l'image. s4 : **la police voyage avec l'album** (voir « La police de l'album »).
Le sous-ensemblage a été reporté avec sa mesure, et il n'est entré dans aucune des
quatre.

**Les deux verrous de la vague 6 sont tournés (04/09)** : les objets libres se codent
contre la scène, sans prérequis canvas ; **la rotation est en V1**. La seconde va contre
la recommandation de la note, en connaissance de son coût, et elle a imposé l'ordre de
travail : l'angle entre dans la géométrie au premier objet stocké.

**6.2 est close, ses deux sessions faites** : s1 le modèle stocké, l'angle dans la scène,
l'émission PDF, le port TypeScript et sa parité ; s2 l'éditeur (voir « Les objets libres »
et « L'éditeur des objets libres »).

**6.3 s1 est close (06/09)** : l'ornement typographique entre dans le modèle et sort
dans le PDF (voir « Les ornements »). **6.3 s2 est close (09/09)**, en deux PR : le
compteur `ornement_sur_photo` avec `scene::recouvre` d'abord, puis le sélecteur, la
naissance hors des cases photo et l'attribution dans À propos (voir « L'ornement se
pose »). **6.3 est donc close aussi**, et les 32 actifs de Commons sont dans le pack
(#58) : 35 ornements, quatorze fleurons, treize filets, huit séparateurs.

**6.4 est close** : ce que les objets libres obligeaient partout ailleurs. Le linter
gagne **deux compteurs**, `objet_hors_marge` et `objet_deborde` (voir « Le linter et les
objets libres ») ; `--reprise` gagne la classe **`objet_libre`**, sans compteur parent,
parce que le Composer n'en propose jamais et qu'aucun compteur ne pouvait donc prévenir
la main ; le prévol gagne **deux bloquants**, `objet_coupe` et `objet_pli` ; et le schéma
d'`album.json` **monte à 3** (voir « Le schéma, et sa migration étagée »). Rien de neuf à
l'écran, aucun seuil existant touché, et les trois jeux de référence rendent les mêmes
verdicts qu'avant, compteur par compteur.


**L'intérieur sort page par page chez qui relie page par page (08/09).** La session B du
plan Cloudprinter : `core::imposition` découpe une planche composée en deux pages, à la
sortie et nulle part ailleurs (voir « L'imposition »). Cloudprinter passe en
`pages_simples`, Prodigi redevient livrable, et le prévol perd `planches_doubles` et gagne
`imposition`.

**Un seuil réglé pour taire une règle ne mesure rien (08/09).** La session C, qui clôt le
plan Cloudprinter. **`zone_sure` avertit au lieu de bloquer**, et c'est la mesure qui l'a
décidé : la ligne de base d'une légende vaut `bleed + marge × CAPTION_SAFE`, soit la
moitié de la marge du format — 7,00 mm sur cinq formats, 6,75 sur `portrait-20x25` —, donc
ni la raccourcir ni changer de gabarit ne la déplace, et le remède affiché était faux quoi
qu'on décide du reste. Bloquante, la règle refusait **tout album légendé** chez Prodigi et
Lulu, et le seul silence de Cloudprinter venait d'un `safe_mm` de 5 que rien chez eux
n'écrit. Molle, les trois vrais chiffres entrent : **7,0 / 10 / 12,7**, le premier étant
le bas de la fourchette de leur mail (« at least 7-10 mm »), et la fourchette voyage en
réserve. C'est la doctrine de 6.4 étendue d'un cran : le pli bute, la marge avertit. Le
vrai correctif est en amont — légende à `max(0,5 × marge, plancher)` — il déplace toutes
les légendes de tous les albums, donc c'est sa propre vague.

**Et le prévol voit enfin la couverture.** La fiche porte la **feuille à plat** quand
c'est nous qui la livrons (les trois cotes du cartonné vivaient dans le profil sans
atteindre personne) ; `couverture_resolution` mesure la photo de couverture sur la
surface de **ce** fournisseur — `cover::photo_rect_du_profil`, seule porte, parce qu'une
feuille cartonnée fait 239 × 258 mm là où un feuillet volant fait 216 × 216 — et
`dos_nu` prévient qu'un dos sous `SPINE_TEXT_MIN_MM` sortira sans titre. Mesuré sur
`corse-2013` : une 12 Mpx tombe à **241 ppi** en couverture cartonnée et passe chez
Prodigi, avec les mêmes pixels. Le verdict à trois est refait dans
`docs/mesures/2026-09-08-le-verdict-a-trois.json` : **Prodigi livrable**, Lulu toujours
dehors pour son CMJN, et plus un seul bloquant imputable à un profil chez Cloudprinter —
ce qui reste est le plancher de 250 ppi de l'album, que le Composer n'a jamais garanti.

**Le prévol regarde enfin les fichiers qu'on s'apprête à envoyer (08/09).** Il mesurait
l'album contre un profil et n'avait jamais ouvert le dossier : le 08/09 la couverture
posée pour la commande était le rendu `generique` — 426 × 216, sans dos, sans rempli —
pendant que la fiche annonçait 490,48 × 258, et le rapport disait `ok: true`.
**Quarante-quatre octets** séparaient les deux feuilles, sous le même nom, et ce qui a
rattrapé l'erreur est une empreinte notée à la main dans un journal. Deux règles,
`fichier_interieur` et `fichier_couverture` : **absent ne produit rien** — la plupart des
albums n'ont jamais été exportés et le prévol tourne dans l'app à tout moment —, présent
et faux **bloque**, avec les deux cotes dans le `cause` et la commande qui répare dans le
`remede`. Trois choses à ne pas défaire. **La lecture du disque vit dans `prevol()`**, qui
tient le `dir` ; elle entre dans `check()` en valeur (`FichiersPoses`, `Lecture::Pages` ou
`Lecture::Illisible`) comme `dims` y entre déjà, et `check()` reste pure — aucun test de
prévol n'a besoin d'un PDF sur le disque. **Le compte de pages attendu se calcule**, il ne
se lit pas dans `pages_fichier`, qui est le compte *déclaré à la commande* : sur 48
planches il vaut 96 chez Lulu pour un fichier qui en porte 48, et le brancher rougirait
sur un fichier juste. Et **la taille s'attend page par page**, parce que chez qui relie un
seul fichier les deux feuillets de couverture n'ont pas la taille d'une page d'intérieur.
La couverture ne se contrôle que chez `Fichiers::Deux` : ailleurs elle voyage *dans*
l'intérieur et `album-cover.pdf` est un sous-produit que personne n'envoie. Un fichier
illisible se dit et ne panique jamais — c'est la leçon de l'analyseur SVG de 6.3 s1.
**Ce que ça ne ferme pas** : un fichier juste de géométrie et vieux de contenu passe.
Pas de contrôle de fraîcheur, et surtout pas par `mtime` — un fichier plus vieux
qu'`album.json` n'est pas forcément faux, une géométrie se défend, une date de fichier
non. Le vrai remède est une empreinte du contenu écrite à l'export, et c'est le
manifeste ci-dessous.

**Un export dit de quel album il sort, et pour quel imprimeur (08/09).**
`core::export` pose **`export.json`** à côté d'`album.json` — une entrée par fichier
livré, avec son profil, l'empreinte de l'album au rendu, sa taille et sa date — et le
prévol gagne deux bloquants, **`fichier_profil`** (rendu pour un autre imprimeur) et
**`fichier_perime`** (l'album a changé depuis, ou le fichier a été remplacé). C'est
l'angle mort de #33 qui se ferme : une légende ne déplace aucun `MediaBox`, donc aucune
règle de géométrie ne pouvait voir ce fichier-là. **Un manifeste à côté de l'album,
jamais une empreinte dans le PDF** : la mettre dans `/ID` ou dans le XMP changerait les
octets de tous les PDF exportés, casserait le banc d'octets et forcerait une remesure
PDF/A-2b, alors que le prévol ne regarde jamais que des fichiers du dossier — un
manifeste posé là couvre toute sa portée pour une fraction du risque. **La preuve
inversée tient : `banc_octets_d_un_album_sans_objet_libre` rend toujours 214 814 o.**

Quatre choses à ne pas défaire. **L'empreinte neutralise `version` et `root`, et rien
d'autre** — l'estampille de schéma change à une migration sans que le livre change, et
`root` est l'endroit où vivent les photos, pas ce que montre le livre ; tout le reste
entre, parce que tout le reste s'imprime. **Un fichier sans entrée au manifeste ne dit
rien**, pas même un avertissement : sinon tout export antérieur deviendrait un bloquant,
à commencer par les deux fichiers vérifiés de `.albums/papier`, qui restent sans
manifeste et le resteront. **Pas de second algorithme de hachage** : `export::empreinte`
est le FNV-1a doublé que `pdfx` écrivait pour le `/ID`, sorti de son module et partagé
par les deux appelants — le workspace n'a aucun crate de hachage et n'en gagne pas un.
Et **on ne hache pas les photographies** : 95 Mo à chaque prévol paierait très cher un
cas rare, donc une photo réécrite hors de Booklibre n'est pas vue, et un `root` repointé
sur un autre dossier aux mêmes noms non plus. `octets` attrape le reste pour le prix d'un
`stat`. **Deux appelants notent, par la même fonction `export::noter`** : la CLI
(`main.rs`, après `--print` et après `--cover`) dans le dossier de l'album, et
`export::preparer` dans le dossier préparé (K-s1, voir « Envoi, le dossier préparé et
la commande »). `export_pdf` de l'app, le PDF sans contrainte, écrit un seul fichier à
la destination choisie et ne pose aucun manifeste.

**Et l'aperçu de la couverture a cessé d'écrire sous le nom de la livraison
(08/09).** `render_cover_preview` posait `album-cover.pdf`, au profil de
l'aperçu : prévisualiser sous un profil, en changer, puis préflighter affichait
un bloquant sur un fichier que personne n'avait demandé à exporter — et c'est la
même collision de noms qui a fait partir une couverture `generique` pour la
commande. L'aperçu s'appelle désormais **`album-cover.apercu.pdf`**, à côté
d'`album.pdf` ; la livraison ne bouge pas (`--cover`, `pdfx.sh`, le mail à
l'imprimeur la nomment), et le prévol ne juge qu'elle. L'intérieur séparait déjà
les deux, la couverture était le seul endroit qui les confondait. **Deux tables
de noms, et elles se nomment l'une l'autre** : `lib.rs::nom_apercu` et le
middleware `/__dev/pdf` de `vite.config.ts` traduisent les deux mêmes mots pour
les deux lecteurs, le TypeScript ne connaissant jamais un nom de fichier
(`raster.ts::Quoi` vaut `"album" | "couverture"`). Un test tient les constantes
côté Rust, un autre prouve qu'un `album-cover.apercu.pdf` d'une géométrie
absurde ne lève rien. **Aucune suppression automatique** : un vieux
`album-cover.pdf` laissé par un aperçu d'avant reste jugé comme une livraison,
rien dans ses octets ne l'en distingue et le remède dit déjà de le retirer.

Vagues 0 et 1 closes. **Verdict de 2.5 : le défaut reste `dom`**, gravé dans `rendu.ts`
et `scripts/mesure-rendu.md`, dettes canvas au parking lot. Une bascule future resterait
un commit qui ne fait que ça. VoiceOver et le rang via le menu natif : entendus et
validés le 28/08 avec le questionnaire du bundle.

## Le moteur

Chaîne : scan (JPEG, PNG, **HEIC et RAW via ImageIO, macOS seulement**), analyse (dHash +
pHash DCT, netteté, exposition, visages), curation, Composer, PDF aperçu + 300 dpi +
couverture. Hors macOS, `heic::system()` rend `None` et `scan.rs` compte `skipped_heic`
et `skipped_raw` : rien ne casse, et l'écran nomme les deux.

**Le RAW passe par le décodeur système du HEIC, jamais par un crate** (5.3, `heic.rs`) :
les crates purs Rust sont tous LGPL-2.1 et portent un dématriçage que la plate-forme a
déjà ; l'audit du 03/09 n'a rien eu à auditer. Un RAW porte deux images, le capteur et
l'**aperçu** JPEG que le boîtier a rendu. Tout ce qui précède le tirage lit l'aperçu
(`heic::apercu_vignette` dans `thumb.rs`), et le tirage le pose s'il tient le plancher de
250 ppi pour sa case (`print::apercu_suffit`), sinon il demande le capteur, rendu par
Apple. **La définition se juge toujours sur le capteur** (`heic::dimensions`), donc le
linter et le prévol ne bougent pas. Un boîtier dont l'aperçu est sous 1600 px sur un
capteur qui ne l'est pas paie un décodage, une fois, dans le cache : sinon l'invariant de
`thumb.rs` (une vignette sous le plafond est la taille de l'original) mentirait à l'écran.
**Les métadonnées d'un RAW viennent d'ImageIO** (`heic::exif`, avant le crate exif dans
`meta.rs`) : le crate n'ouvre que les signatures TIFF strictes et les marques HEIF, donc
ORF, RW2, RAF et CR3 tombaient au mtime. Hors macOS le crate reste le chemin (NEF, CR2,
ARW, DNG lisent), mtime le dernier repli. Trois pièges mesurés le 03/09 :
`CreateImageAtIndex` est paresseux, le dématriçage court au dessin ; `IfAbsent` sans
plafond rend nul ; un plafond sans `IfAbsent` rend l'aperçu natif. Mesuré sur huit
boîtiers : aperçu 15 à 153 ms, dématriçage 0,5 à 2,2 s ; Sony et Panasonic embarquent un
aperçu de 1616 et 1920 px, Fuji et Olympus un aperçu plus petit que le capteur, Canon et
Nikon la pleine taille. `heic::decodages_pleins()` compte, et deux bancs le tiennent :
`banc_raw_du_mac` et `banc_raw_compose_sans_decodage_plein`, sur les huit RAW de
référence (CC0, raw.pixls.us) de `~/Pictures/booklibre-testsets/raw/`, hors dépôt. Non
vérifié faute d'échantillon : un RAW en portrait (les huit sont droits), la parité
d'orientation entre l'aperçu et le capteur y est supposée.

**Le moteur tourne sur iOS (i1)** : `booklibre-core` compile pour `aarch64-apple-ios`
(iOS 17, `IPHONEOS_DEPLOYMENT_TARGET=17.0`) et ses tests passent dans un iPhone du
simulateur. **ImageIO et CoreGraphics sont gardés par `target_vendor = "apple"`**
(`heic::system()`, le module `imageio`) : un HEIC d'iPhone, un RAW et leurs profils se lisent
par le même décodeur sur le Mac et sur iOS, sans `CoreServices`. Ce qui est propre au Mac reste
`target_os = "macos"` : `maison.rs` (i2), `sips`, `/System/Library/ColorSync`, les bancs sur des
chemins du Mac. Polices : sur iOS `font::dossiers_de` ne rend que `/System/Library/Fonts`, et une
liste vide retombe sur la face du projet et les six faces OFL des thèmes. **Le simulateur lit le
`/System/Library/Fonts` du Mac hôte** (786 faces), pas celui du runtime iOS : ce qu'un vrai
iPhone laisse lire reste à mesurer (`docs/mesures/2026-12-22-ios-determinisme.json`). Les tests du pont, du
marqueur et du dossier personnel sont `ignore` sous iOS, raison écrite. `scripts/ios-test-core.sh`
construit, crée au besoin « Booklibre iPhone 16 » (runtime iOS 26.5), lance chaque binaire par
`simctl spawn`, puis compare **à l'octet** le PDF de fixture du Mac et de l'iPhone
(`pdf::tests::le_pdf_de_fixture_est_le_meme_partout`, empreinte `EMPREINTE_FIXTURE_I1` tenue sur
les trois OS par le gate). La CI ne l'exécute pas : le job `ios` de `check.yml` (PR seulement)
fait `cargo check` pour l'iPhone et `cargo test --no-run` pour le simulateur. Fixture HEIC :
`crates/booklibre-core/tests/fixtures/heic/` (CC0, `ORIGINE.md`).

**L'app s'ouvre sur iPhone (i2).** Projet Xcode versionné dans `src-tauri/gen/apple` (`tauri ios init` puis retouché à la main :
`project.yml` porte `TARGETED_DEVICE_FAMILY: "1"`, iPhone seul, portrait et paysage, et
`PrivacyInfo.xcprivacy`, **le même fichier que le Mac App Store**, inventaire iOS dans son
commentaire ; `xcodegen generate` après toute retouche). Identifiant `fr.morain.colophon`, équipe
`27VZJ5H6Q9`, iOS 17 : `tauri.ios.conf.json`, que Tauri fusionne (fenêtre sans `minWidth` ni
`titleBarStyle`, sans updater). **L'`Info.plist` du Mac s'appelle `Info.macos.plist`** et
`tauri.conf.json` le nomme (`bundle.macOS.infoPlist`) : Tauri fusionne un `Info.plist` posé à
côté de la configuration dans le bundle iOS aussi, qui aurait reçu la demande de photothèque.
L'iPhone a `Info.ios.plist` (nom, FR et EN, catégorie Photo, `ITSAppUsesNonExemptEncryption`
faux, `UIFileSharingEnabled` et `LSSupportsOpeningDocumentsInPlace` vrais) ; aucune demande de
photothèque. **Ce qui n'existe que sur ordinateur est sous `cfg(desktop)`** (la cfg de
tauri-build) et en dépendances `cfg(not(any(ios, android)))` : updater, process, `booklibre-mcp`
et `--mcp`, le pont et le marqueur `.booklibre-ouvert`, `mcp_chemin_serveur`, le choix d'un
dossier (`choisir_un_dossier` : le greffon de dialogue compile sur iOS mais n'y choisit pas de
dossier, `preparer_dossier` y refuse en le disant). Capacités : `default.json` (toutes
plates-formes), `default-bureau.json` (quitter) et `maj.json` portent `"platforms"` d'ordinateur ;
la saveur `mas` charge `default*.json`. **Les albums vivent dans `Documents/Albums`** du conteneur
(`maison::dossiers_des_albums`, branche iOS sur `$HOME`, qui y est le conteneur ;
`albums_base` de l'app la lit, le Stockage compte ce dossier en plus des données), créé au
lancement pour que l'app Fichiers montre Booklibre. Le menu natif est en TypeScript : sur iOS
ses appels échouent sans rien casser. **`scripts/ios-app.sh construire|lancer`** construit
`Booklibre.app` pour le simulateur sans signature et relit l'`Info.plist` du bundle : le CLI
Tauri seul refuse (cargo-mobile2 exige un runtime simulateur ≥ le SDK d'Xcode, 27.3 ici, que la
machine n'a pas), le script le lance donc en `--open` derrière un faux `open` pour qu'il serve
ses options à `xcodebuild`. La CI (`ios`) le lance après `cargo check -p booklibre-app --target
aarch64-apple-ios`. Icônes iOS : `scripts/icone.sh`, fond papier `#F6F2E9`, aplaties en RVB
(ITMS-90717). Sur l'iPhone d'Alexis, en release : dans
`crates/booklibre-app`, `CI=true npx tauri ios build --export-method debugging`, puis `xcrun devicectl
device install app --device <udid> src-tauri/gen/apple/build/arm64/Booklibre.ipa`. **Toute entrée Swift
`@_cdecl` est `public`** : Xcode 27 rend les autres locales en release, et ni le simulateur ni la CI
(debug) ne le voient ; un test lit notre greffon, `tauri-plugin-dialog` est tenu à 2.8.2 au moins.

**Les photos arrivent sur iPhone (i3)** par le sélecteur du système, `PHPickerViewController`
**sans `photoLibrary:`** : aucun accès à la photothèque, aucune question posée, et
`preferredAssetRepresentationMode = .current`, sans quoi iOS rend un HEIC en JPEG ;
`UIDocumentPicker` (images ou dossiers) en second. Le greffon
`src-tauri/plugins/photos-ios` (Swift) ne fait que copier vers un dossier d'attente, quatre à la
fois, une photo en échec nommée sans arrêter les autres ; il n'a **aucune commande pour le
JavaScript** : la fenêtre appelle `arrivage_choisir|annuler|abandonner`, qui l'appellent.
**iOS tue et recharge la page pendant que le Rust continue** : l'étape vit en `sessionStorage`
(`retenirChoix`), et la page revenue attend `arrivage_reprendre` ou `composition_attendre`, qui
tiennent sur deux verrous (`CHOIX`, `COMPOSITION`) ; rien ne s'efface sous une composition. Se
prouve au simulateur par `kill -9` du processus `WebContentExtension`.
`booklibre_core::arrivage` décide du reste, testé sans iPhone : noms `0001-IMG_0001.HEIC` (l'ordre
du choix, deux `IMG_0001` possibles), dossier `Documents/Photos/2019-06`, date et lieux relus dans
le fichier rangé, déplacé à l'octet. Un dossier sans album porte `.arrivage` et s'efface au choix
suivant ; `adopter` ôte la marque après la composition. **iOS change le chemin du conteneur à
chaque mise à jour** : `maison::chemin_actuel` ramène au conteneur courant les chemins absolus de
`lieu.json` et des albums. Les écrans vivent dans `IphoneView.tsx` (`surIphone`, jamais vrai
pour la démo en ligne) : accueil, choix du livre, composition, fiche de l'album ; la retouche
a les siens (i4b, plus bas).
`html.iphone` prend `font: -apple-system-body` : les écrans sont en `rem` et suivent Dynamic Type,
les seuils AX1 et AX3 par requêtes de conteneur.

**L'accueil et le feuilletage de l'iPhone (i4a).** Trois onglets au premier niveau seulement
(`OngletsIphone.tsx` : Albums, Commandes, Compte). La liste vient de `booklibre_core::accueil`
(le harnais lit la même) ; un album illisible reste listé et supprimable. **Sa vignette est la
couverture du moteur** (`cover::premiere_pdf`, photo prise dans le cache de vignettes, jamais un
original), dessinée une fois et gardée par `premieres.ts` sous `id|modifie`. **Supprimer efface
aussi les copies de photos que plus aucun album ne lit** (`arrivage::supprimer`, sous le verrou
`COMPOSITION`) ; seules les copies rangées par l'app partent (`copies_rangees` : les noms
que `ranger` a notés dans `.copies` avec leur taille, jamais l'allure d'un nom ; un fichier remplacé depuis reste ; sans liste, rien ne part), un fichier déposé par la personne reste ; l'album ouvert refuse, et au harnais
rien ne s'efface du disque.
**`LiseuseView.tsx` montre le PDF d'aperçu, jamais un second rendu** : une page debout, la planche
couché (`liseuse.ts`, pur), trois pages montées au plus, canvas remis à zéro au démontage. Tourner
l'appareil met fin au geste et garde la page ; l'endroit lu vit en `sessionStorage`
(`iphone.lecture`), que relit une page rechargée par iOS. **Les marges sûres ne suivent la
rotation que grâce à `UIApplicationSceneManifest`** (`Info.ios.plist`, sans
`UISceneConfigurations`) : sans lui, `env(safe-area-inset-*)` garde les valeurs du portrait. Une
seule marge, `--marge-g`/`--marge-d`. La barre d'état ne se cache qu'en feuilletage couché
(`barre_etat`). **L'app se tient debout, seule la liseuse tourne** : `orientationLibre` (commande
`orientation`, dans la même file que la barre d'état) ouvre le couché à l'entrée de la liseuse et le
referme à la sortie ; le greffon le ferme dès que la fenêtre existe (`load`), `main.tsx` au
chargement, pour une page rechargée par iOS.
`project.yml` garde les trois sens, sans quoi iOS refuserait le couché à la liseuse aussi.
**Toute retouche de ces écrans repasse `scripts/iphone-rotation-cdp.mjs`**
(393 × 852 et 852 × 393, à la main : Chromium, le serveur de dev et un album ; il simule les
marges sûres, donc ne voit pas un défaut des vraies) ; un balayage se mesure en release,
`BOOKLIBRE_IOS_CONFIG=release scripts/ios-app.sh lancer`. Mesures :
`docs/mesures/2026-12-24-ios-accueil-feuilletage.json`.

**La retouche au doigt (i4b).** `RetoucheView.tsx` (planche, outils nommés, feuilles) et
`Recadrage.tsx` ; la logique sans écran est dans `retouche.ts`. L'éditeur d'ordinateur n'est jamais
rendu sur iPhone. **Aucune règle d'édition n'y vit** : un geste est un appel à `edits.ts` (ou à
`reserve.ts::poser`), et l'`album.json` sort identique à l'octet à celui de l'ordinateur
(`scripts/iphone-identite-cdp.mjs`). Un geste, un pas, nommé par `apply(edit, pas)`. Un refus se
calcule avant `apply` et se dit au bandeau, qui passe **dans** la feuille quand il y en a une :
dessous, tout est `inert`. Un geste coupé (app cachée, rotation, second doigt) n'a pas eu lieu.
Cacher l'app écrit tout de suite, et une écriture ratée se dit et se retente. La planche et l'outil
tiennent en `sessionStorage` (`retenirRetouche`), pour la page qu'iOS tue. Épreuves :
`scripts/iphone-retouche-cdp.mjs` (gestes), `-tailles-` (petit iPhone, AX1, AX3, anglais),
`-coupures-` (écriture ratée, focus, gestes coupés) ; toutes écrivent dans une copie jetable.

**Les textes et la couverture au doigt (i4c).** `TexteView.tsx` (l'écran, calé sur `visualViewport`,
seul à savoir la place que laisse le clavier) et `textes.ts`, pur : où chaque texte s'imprime, ce qui
y tient, la frappe à retrouver (`iphone.brouillon`). **La limite est une largeur mesurée** dans la face
et au corps du livre, jamais un nombre de signes ; ce qui dépasse est montré, « OK » attend, et rien
n'est coupé sans « Garder ce qui tient ». Une page de texte va à la ligne à l'écriture (`aEcrire`) : le
moteur ne la replie pas. Les corps de la première sont recopiés de `cover.rs`, un test relit le
fichier. La couverture (`CouvertureRetouche.tsx`) est une planche avant la première, par des outils
d'`Endroit` ; son titre suit celui de l'album tant qu'ils sont égaux. **`SceneCanvas` prend `fidele`
sur iPhone** : sans grossissement ni plancher, une légende qui tient ne sort plus de la page à l'écran.
Un objet de l'ordinateur (`ObjetsPlanche.tsx`) se montre, dit pourquoi il ne bouge pas, se retire.
Épreuve : `scripts/iphone-textes-cdp.mjs` (`CAS=iphone,se,se-en,ax1,se-ax3,se-ax3-en,pire,pire-ax3`,
deux ou trois à la fois ; clavier simulé, les signes absents de la police ne s'y voient pas).

**La présentation de l'iPhone** (`TutoIphone.tsx`) : trois écrans, montrés si `booklibre.tuto` est absent
**et** la liste d'albums lue et vide ; une liste non vide vaut « déjà vu » ; relus depuis Compte. L'aide de la
première retouche (`booklibre.aide-retouche`) part à la première modification de l'album. Un stockage qui ne s'écrit pas les tait. Elle n'annonce que ce qui marche dans ce build : un test
refuse commande, synchro et PDF tant qu'ils n'y sont pas. Épreuve : `scripts/iphone-tuto-cdp.mjs`.

**Le catalogue a un seuil d'entrée** : le banc (`scripts/banc-gabarits.sh`) a retenu 186
générés sur 1893 dans `gabarit::RETENUS`, et 70 carnets sur 204 dans `RETENUS_CARNET` (C-s2, voir
« La famille carnet ») ; `offerts()` = historique + retenus + carnets, le Composer reste sur l'historique
(et sur la famille carnet quand le thème la demande), `spec()` reparse tout nom `g_*`.

**Les sidecars Takeout comblent ce que l'EXIF a tu** (`meta.rs`, 5.1) : liste fermée
d'orthographes — jamais un listage de dossier —, l'EXIF gagne toujours, la date de
sidecar est un epoch UTC assumé naïf et dite fiable, `(0,0)` refusé, `favorited` et
`geoDataExif` jamais lus. `-edited` gagne dans un Takeout seulement (la base porte un
sidecar) et l'originale entre dans `curation.json` en `originale_editee`, portée par le
relevé. Un cache de sondes par photo et par processus paie les dix appelants de
`meta::read` (chrono ×1,03 ; ×1,72 sans lui).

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

**Les notes de l'utilisateur entrent dans le score** (`meta.rs`) : une photo rejetée sort
avant comparaison, une étoilée vaut ×1,18 par étoile. `album.json.bak` à chaque sauvegarde.


**Le Composer garantit** : jamais un portrait dans une case paysage (écart ≤ 1,4), les
visages à 4 % des bords au moins, jamais deux quasi-doublons sur une planche, une
ouverture au quartile haut, jamais quatre gabarits d'affilée. Plancher 250 ppi visé,
**pas garanti** : l'audit en tolère trois, le prévol les nomme et laisse l'auteur trancher
(1.1-c, « Exporter malgré la résolution »). **Une photo sous le plancher
même seule sur sa page n'est pas posée** (1.1-a) : aucune case du catalogue du Composer
ne la tiendrait, partager une planche la mettait dans une case pas plus petite (mesuré),
elle reste dans la réserve avec son signe, et le bilan le dit (1.1-a2 :
`Composer::trop_petites`, `BuildReport::trop_petites` et `chapitres_vides`, une ligne à
l'écran du bilan et dans la CLI ; un chapitre vidé n'invente aucune planche, son titre est
nommé). Sur les trois jeux × cinq formats, plus une
case sous le seuil (`docs/mesures/2026-10-19-badges-pleine-page.json`, banc
`qualite::banc_badges_pleine_page`) ; l'écran et le moteur y lisent les mêmes tailles.

**« Remplacer par… » classe pour la case** (`reserve::classer`, `cellule`) : chaque
candidate porte son ppi dans cette case au cadrage par défaut, celles qui la tiennent
passent devant dans l'ordre d'hier, les autres suivent avec le signe de la case à la
place de leur date (`reserve.ts::alerteDeCandidat`), et le plafond de douze tombe après
ce rangement. Sans case (« Ajouter une photo… »), la liste est celle d'hier à l'octet.

**« Remplir les cases vides » ne pose que ce qui tient** (1.2-a, `reserve::remplir`,
`cases_vides`, `remplir_avec` ; commande `remplir_cases_vides`, CLI cachée `--remplir`,
menu Planche et pied de la table). Une case vide est une case de gabarit sans photo (un
`album.json` réparé à la main) ou une **planche vide** (`vide`, sans texte ni objet) ;
la page blanche d'un `solo` est un dessin, pas un trou, et une planche figée ne se touche
pas. Chaque case prend la première photo de `reserve::ranger` (l'ordre de `classer` sans
plafond) qui tient 250 ppi **et** 1,4 d'aspect, parmi ce que la curation a sorti faute de
place seulement (`hors_budget`, `meme_moment` : `RECONDUITES`) — doublons, refus, parasites
et retraits à la main restent à la main ; une taille inconnue ne se pose pas.
Une planche vide prend le `solo` de la forme de sa photo (`layout::solo_pour_aspect`),
que la pose porte. Le moteur décide, `reserve.ts::appliquerRemplissage` pose en un
`apply` et revalide chaque pose (`edits.ts::poserDansCase`). Rien n'est créé.

**La bascule (`core::bascule`) n'est pas une recomposition.** `core::recomposition` rebâtit
tout ce qui n'est pas épinglé ; la bascule ne rebâtit rien — mêmes planches, même ordre,
mêmes photos, mêmes recadrages —, elle ne change que `trim_mm` et le `template` d'une
planche devenue inapte, et jamais vers une capacité plus basse (une photo perdue ne se
voit pas, une cellule trahie se voit et se change). Elle ne décode aucune photo : les
tailles viennent du relevé, sinon des en-têtes des originaux. Elle n'écrit rien côté app,
le moteur rendant un album que l'éditeur applique par son historique — d'où ⌘Z. Son bilan
nomme d'abord les photos passées sous 250 ppi, seul dégât qu'aucune main ne rattrape.
**Pas de « proposition à côté »** (décision 3.3) : ⌘Z côté app, `album.json.bak` côté CLI
et `album.<id>.json` pour les variantes occupent déjà les trois places — un quatrième
mécanisme serait une chose de plus à expliquer. Après une bascule, `--reprise` rend
`"non mesurable"` (champ `bascule`, les deux formats nommés) : les replis machine se
confondraient avec des mains, le verdict se retire, les faits restent, `ok` reste vrai.
**L'aptitude d'un gabarit a une seule définition**, `gabarit::apte` / `gabarit::trahison` ;
le sélecteur, le cycle clavier et la bascule la lisent.

Titres de chapitre depuis le GPS (`core::places`, GeoNames CC-BY) ; seul
`DateTimeOriginal` date un chapitre. **Deux rythmes** choisis au lancement, stockés dans
`album.json`, relus à la recomposition (`layout::Densite`). **Une composition donne trois
propositions** (`build::variantes_offertes`), en `album.<id>.json`, effacées à la fermeture
de l'album ou au ⌘S, jamais par l'écriture automatique. **Deux planches ordinaires peuvent encadrer le livre** (`album.colophon`,
cochables depuis Envoi) : colophon en queue, coché d'office ; page de garde en tête,
décochée d'office depuis 1.1-d ; hors chapitres.

## L'album portable (sync S-s1, schéma 7)

**`album.json` porte l'identité, jamais l'emplacement** (Y1). `album_id` (UUID v4, tiré à la
première écriture, `portable::nouvel_id`), `photos` (src → SHA-256 de chaque photo citée :
cases, couverture, quatrième, et ce que `curation.json` nomme, réserve comprise), `src`
relatifs. **`Album::root` n'est plus écrit** (`skip_serializing`) : il vit en mémoire, posé
par la seule résolution. `export::empreinte_album` neutralise `album_id` et `photos` (ils ne
s'impriment pas). Un test refuse tout chemin absolu dans un `album.json` composé
(`portable::tests::sans_chemin_absolu`, appelé sur une vraie composition).

**Trois fichiers à côté d'`album.json`, un seul synchronisable.** `lieu.json`
(`{version: 1, album_id, racine}`, local à la machine, jamais synchronisé, Y2) dit où sont
les photos **ici** ; un `lieu.json` d'un autre `album_id` est ignoré. `empreintes.json` est
un cache jetable (src, taille, mtime → SHA-256). `root.bookmark` (bac à sable) reste ce qu'il
était.

**Une porte : `portable::lire(dir)`** (version lue d'abord, `build::refuser_schema_futur`,
puis `resoudre`). Moteur, CLI, MCP et app y passent tous ; `lire_fichier` pour un fichier
qui n'est pas l'`album.json` d'un dossier (proposition, référence de `--reprise`), sans
résolution. **La résolution** (`portable::resoudre`, Y5) : les racines déclarées (`lieu.json`,
le `root` d'un album d'avant le 7, le marque-page) retenues **sur le nom** de leurs photos ;
sinon le dossier de l'album, ses trois parents et leurs sous-dossiers directs non cachés,
retenus **seulement par empreinte** (sonde de huit photos au plus) ; sinon rien, les photos
sont « manquantes » et l'écran offre « Retrouver le dossier… » partout (plus seulement en
`mas`), jugé **par empreinte, jamais par nom** (`juger_dossier_choisi`, refus
`refus-revoir:manquantes:n:total`). Une racine retenue réécrit `lieu.json`. Une photo dont
l'empreinte a changé devient une autre photo (empreinte remplacée, avertissement) ; une
empreinte absente ou gâtée se recalcule (Y6 : facultative à la lecture, jamais un refus).

**Un album reçu en valeur** (la fenêtre, le pont) n'a pas de `root` : `portable::poser_racine_locale`
le repose depuis `lieu.json`, et l'`album_id` du disque s'il manque (`lib.rs::album_recu`,
`app.rs::Lien::lire`). La fenêtre ne voit jamais `root` : `OpenedAlbum.racine` et
`manquantes` lui disent le dossier (`racine.ts`, état `incomplet` en plus). Le TS ne calcule
rien de tout ça ; il rend `album_id` et `photos` intacts (`portable.test.ts`).

**L'écriture** (`write_album_json` → `portable::preparer_ecriture`) tire l'identité, complète
et réduit la table aux photos citées, et écrit `lieu.json` **avant** `album.json` : un échec
y arrête tout (un `album.json` sans `root` dont la racine n'est recopiée nulle part perdrait
les photos). `build_album` écrit donc `curation.json` **avant** `album.json`. Une photo
illisible à l'écriture reste sans empreinte (le chemin `--depuis-fiches` n'en a aucune).

**La migration 6 → 7** (`portable::completer`) : `root` recopié dans `lieu.json` avant
d'être retiré, identité tirée, empreintes calculées, rien d'autre. Tenu par
`un_album_6_migre_en_7_fichier_entier_et_pdf_identique` (fichier entier, vraies photos,
réserve comprise, PDF identique flux par flux) ; mesuré sur trois albums réels de l'app
(schémas 6, 3 et 4), PDF d'impression identique à l'octet
(`docs/mesures/2026-12-22-l-album-portable.json`). **La 1.4.0 refuse un album 7 par son nom**
(`SchemaTropRecent`), dix commandes de la CLI essayées, dossier inchangé à l'octet (Y4).
**Une lecture écrit** : `resoudre` réécrit `lieu.json` (racine retenue) et `empreintes.json`
(cache appris), même pour `--audit` ou un outil MCP en lecture ; un échec (dossier en lecture
seule) va au journal et ne coûte rien. **`empreintes.json` porte des chemins absolus de la
machine** : comme `lieu.json`, il ne doit jamais voyager (synchronisation, zip, démo, rapport).
`album.origin.json` et `album.<id>.json` n'ont pas de table d'empreintes : ils ne servent pas à
retrouver des photos. Écritures temporaires propres à chaque appel (`ecrire_atomique`) : deux processus résolvent
le même album sans se voler leur fichier `.tmp`.

## La photothèque du Mac

**Elle n'entre jamais dans le moteur : elle produit un dossier** (`app/photos.m`,
`app/photos.rs`, `app/bibliotheque.ts`). L'import écrit les photographies choisies dans
un dossier visible, et `build_album_from_folder` le compose comme n'importe quel dossier
du Finder. Ni `scan.rs`, ni `meta.rs`, ni la curation, ni le linter, ni le prévol
n'apprennent qu'Apple Photos existe, et le gate reste vert sur Ubuntu et Windows **sans
un `#[cfg]` de plus dans le moteur**. Ce choix se payait d'une copie ; la mesure du 02/09
l'a rendu gratuit : `writeDataForAssetResource:` rend le fichier d'origine **à l'octet**
et clone les blocs APFS, 219 Mo de photographies pour **2 Mo de disque réel**.

**Le pont est un fichier Objective-C compilé par `cc`**, la raison de `heic.rs` : les
liaisons à la main gardent l'arbre vide, et surtout les blocs restent dans la langue qui
les possède, repliés derrière un `dispatch_semaphore`. La frontière Rust ne voit que du C
plat et cinq fonctions. Toute la politique (ordre, noms, refus du réseau, annulation,
rapport) vit côté Rust.

**Le piège central : PhotoKit ne lève jamais pour un défaut d'accès, il rend une liste
vide.** Trois causes distinctes rendent cette même liste vide, d'où `Etat` à trois
branches et non un booléen : *pas encore demandé*, *autorisé mais bibliothèque système
injoignable*, *réellement vide*. Le deuxième est un état d'utilisateur réel, mesuré sur
cette machine : PhotoKit ne lit **que** la bibliothèque système (`SystemLibraryPath` de
`group.com.apple.photolibraryd.private`), pas celle qui est ouverte dans Photos.app, et
un renommage de photothèque laisse le chemin mort — autorisation accordée, échecs
`NSXPCConnection` en boucle, zéro album. La phrase de cet état nomme le chemin et la
case à cocher ; sans elle on cherche le défaut dans Booklibre pendant une heure.
**Ce chemin n'explique qu'une liste vide** (`photos::classer`) : mesuré le 17/10, il nomme
encore un dossier supprimé alors que PhotoKit lit la bibliothèque désignée depuis, et sous
bac à sable il ne se lit pas ; des albums rendus l'emportent toujours. **Un booléen du pont
s'écrit `@YES`/`@NO`**, jamais `@(a && b)` ni `@(x == y)`, qui sont des entiers en C : un `0`
JSON faisait refuser toute la liste par serde, et aucun import n'aboutissait depuis la 5.2
(`booleen_du_pont` garde les deux formes). Un import qui lève se dit à l'écran (`tenterImport`).
`bibliotheque.test.ts` tient la distinction, et il mord (vérifié par mutation).

**Trois règles à ne pas défaire.** Le réseau est refusé au premier passage
(`networkAccessAllowed = NO`) : ce qui est resté dans iCloud se compte, se **nomme**, et
ne se télécharge pas sans un oui devant un chiffre. Toute requête porte une garde de
délai, parce qu'en signature ad-hoc — la nôtre — une requête PhotoKit peut ne jamais
rendre la main. Et les noms sont préfixés par le rang (`0001-IMG_2193.jpg`) : dans une
bibliothèque, `originalFilename` collisionne massivement, et un suffixe « (1) »
rejouerait le dégât que 5.1 répare. Le rapport `import.json` est posé à côté des photos,
et `scan.rs` ignore déjà `json`.

**`PHAccessLevelReadWrite` n'est pas un choix** : l'énumération n'offre que `AddOnly` et
`ReadWrite`, il n'existe aucun niveau lecture seule, et `AddOnly` ne lit rien. macOS
annoncera donc que Booklibre peut modifier la photothèque, ce qui est faux ; la
`NSPhotoLibraryUsageDescription` de l'`Info.macos.plist` est le seul endroit où la vérité se
rétablit, et c'est elle que l'utilisateur lit.

## Le voyage (P-s1)

**`core::voyage`** : `Voyage` (étapes, lieux, dates, récits, météo, segments de trajet, trace)
sérialisé en `voyage.json` à côté des photos, `version: 1` (`lire` refuse une version plus
récente, `TropRecent`). Même patron que la photothèque : **une source produit un dossier**, le
moteur n'apprend pas son nom (seul `Provenance` la porte, jamais un nom d'utilisateur ni un jeton).
`Voyage::bilan` compte étapes, photos, vidéos ignorées, photos sous `SEUIL_COTE_COURT_PX` (2126,
le ppi réel viendra à la composition) et dit si la trace est là.

**`core::voyage::lien`** lit le lien public d'un voyage Polarsteps (`api.polarsteps.com`, API
**figée en 62**, jeton `?s=` transmis tel quel) : `ureq` comme le relais, par un `Transport`
qu'un faux remplace en test (aucun test ne touche le réseau, fixture synthétique dans
`voyage/fixtures/`). Garde-fous : une requête à la fois, `User-Agent` Booklibre, 120 ms de pause,
plafonds de réponse, d'étapes, de photos, de trace et d'octets (`Limites`), hôtes de photos en
liste fermée, jamais d'énumération, de cookie ni de redirection suivie. **La conversion cueille
ses champs un à un** : `user`, `trip_buddies`, `users` ne sont jamais lus. Un champ obligatoire
manquant ou changé de type donne `Erreur::Format` (« passe par l'export »), jamais un voyage à
moitié rempli. Les pays se **recomptent** depuis les codes des étapes (le compteur de la source
vaut 0 sur un tour du monde, et `00` n'est pas un pays). Une photo déjà là n'est pas redemandée
(reprise d'un import interrompu : environ 1,1 s par photo, 28 minutes pour 1 546). Pièges :
`order` des médias n'est pas l'ordre de la réponse ; `route` préfixée `off_` ne se lit pas ;
le trajet prévu (`future_directions`) n'est pas un trajet fait.
**Absent de l'édition Mac App Store** : le module est dans le moteur, mais l'app ne l'appellera
que derrière `cfg(not(feature = "mas"))` (P-s3), le linker ne garde rien de ce que personne n'appelle,
et `mas.sh` refuse un binaire qui porte `api.polarsteps.com` (comme pour les tarifs). CLI :
`--voyage-importer <URL> --voyage-vers <DOSSIER>`, `--voyage-lire <DOSSIER>`. Mesure :
`docs/mesures/2026-11-12-le-lien-polarsteps.json`.

**Composer un voyage (P-s2, `voyage::composition`, `build::composer`).** Un `voyage.json` valide
à côté des photos change le découpage, rien d'autre : une étape est un chapitre, ses photos
suivent l'étape (pas l'EXIF d'une vignette), `dedup`, parasites et `cap_moments` sont coupés
(`thin_twins` et les rejets certains restent), un seul passage, toutes les photos placées.
Sans `voyage.json`, le chemin est celui d'avant à l'octet (comparé au binaire de `main`) ;
un fichier illisible ou trop récent compose en dossier ordinaire et le bilan le dit
(`BuildReport::voyage`). Le récit est un bloc libre (`Contenu::Texte`, 11 pt, 135 mm).
Le texte passe par un **flux** (`voyage::composition::Flux`) : le titre de l'étape (18 pt,
`garde::TITRE_PT`), sa mention (date et lieu, écrite une fois) et son récit, empilés (`empiler`).
Une étape sans photo posable (aucune, ou aucune que `compose` prenne) n'est qu'un texte : elle
attend la suivante, et les textes courts se partagent une page ; le chapitre reste une étape dans
le modèle, seule la mise en page regroupe (`Placement::Groupee`, `Bilan::etapes_groupees`).
**Aucune planche de texte n'a une page blanche, sauf la dernière du livre** : une page finie
attend, la planche s'écrit à deux faces (deux pages de texte, ou un texte à gauche et les
premières photos de l'étape à droite). À l'ouverture d'une étape aux photos, un texte d'au plus
une demi-page (`lignes_pour_etre_court`) est en tête de la page de gauche, photos dessous sur
les deux pages (`Composer::ouverture_avec_texte`, `TexteOuvert::Tete`, gabarit généré
`g_<grille>_<grille>_t<mm>` : `Spec::en_tete`) ; sinon il prend la page de gauche et les photos
sont à droite (`g_v_<grille>`). Les cases sont petites (960 px ne tiennent à 250 ppi que sous dix
centimètres de large). Un récit plus long qu'une page court sur la seconde ; au-delà de deux
pages le bloc dépasse et le bilan nomme l'étape. La mention est celle de l'étape (`jiff`, fuseau
de l'étape, `legende::mentions_du_voyage`, sans le lieu que le nom de l'étape dit déjà ; le livre s'ouvre sur une planche blanche même quand la première planche est du texte) ; « date + lieu » n'est que le défaut de la
**première** composition (`BuildOptions::legendes_de_voyage_par_defaut`, faux en recomposition :
« Rien » reste Rien). Une planche épinglée se replace par l'ordre du voyage, et une étape dont une
planche gardée porte déjà le titre ne refait ni titre ni page de récit. Le linter ne compte pas
une page de texte d'un voyage dans `chapitre_orphelin`.

**La carte (P-s4, `core::carte`), sans objet dans la scène.** `carte::dessiner(&voyage, plage)`
rend un `Dessin` (viewbox en mm, plus grand côté `COTE_MM` = 180, y vers le bas) : des **calques**
(`Terre`, `Lacs`, `Rivieres`, `Frontieres`, `Cotes`, `Trace`, `Vol`), chacun avec son `Style`
(remplir, ou tracer : épaisseur et pointillé en mm à cette taille) et des chemins qui **sont**
ceux des ornements (`ornement::Chemin`, droites seulement), plus les repères des étapes. P-s5 le
pose ; rien ici n'est dans la scène, le schéma ou le PDF. **Le fond est Natural Earth**
(domaine public), compilé par `scripts/carte.sh compiler` (`carte/compilation.rs`, lecteur de
`.shp` écrit à la main, `example carte_compiler`) en **un seul actif de 5,07 Mo**
(`assets/carte/carte.bin`, format dans `carte/actif.rs`, provenance et empreinte dans
`assets/carte/SOURCE.md`, relue par un test). `scripts/carte.sh verifier` le recompile et compare
à l'octet ; `check.sh` le lance quand Natural Earth est là (hors dépôt, 40 Mo) et dit qu'il saute
sinon. Simplifié par Douglas-Peucker : 0,01° pour le 1:50m, **0,001° (110 m) pour le 1:10m** (0,2 mm
à 100 km de large). Les frontières sont les arêtes que **deux pays se partagent**, reliées en
chaînes puis simplifiées une fois (deux voisins ne se contredisent pas) ; les arêtes posées sur
l'antiméridien ou un pôle sont des coupures du fichier, jamais un trait. Les villes n'y sont pas
(une carte de voyage n'écrit aucun nom ; celle des photos écrit ceux de GeoNames, C-s2).

**Ce que `dessiner` décide.** Le centre est la *longitude médiane circulaire* des étapes ; la
couture du monde est à son antipode, et `geometrie::decouper_fuseau` coupe tout ce qu'elle traverse
(polygones bruts en `[-180, 180]`, tracés déroulés) et le ramène de chaque côté. **La coupe d'un
polygone est subdivisée** (un point par degré) : la couture est une courbe dans Equal Earth, et la
corde entre deux intersections mangeait 3,7 mm de terre (vu sur le voyage réel). Le niveau suit la
diagonale des points : moins de 60 km, ville (Mercator, 1:10m) ; moins de 2 500 km, région
(équirectangulaire, cos de la latitude du milieu, 1:10m) ; au-delà, monde (Equal Earth, 1:50m).
L'emprise est la boîte des étapes et du tracé plus 10 %, au moins 30 km (au-delà le 1:10m ne sait plus
rien dessiner), au plus 2,1 : 1 ; **tout est rogné à ses bords**. Le tracé : les trajets de la source
dont les deux bouts sont dans la plage, avec leur mode (`flight` : arc de grand cercle, pointillé) ;
sans mode, la **vitesse** (au-delà de 250 km/h, un vol) ; sans aucun trajet, la trace du tracker
sur la fenêtre de la plage, coupée aux sauts de vitesse ; sans trace, la suite des étapes. Douglas-Peucker
à 0,2 mm, au plus 500 sommets (la tolérance grandit jusqu'à y tenir). **Une empreinte se lit sur
une grille** : chaque coordonnée est arrondie au micromètre avant toute simplification, parce que
`sin`, `ln` et `atan2` ne rendent pas le même dernier bit sur les trois systèmes ; les empreintes
d'or de `carte/tests.rs` (monde, pays, ville) en dépendent. Le voyage réel entier se dessine en
16 ms. Rendu pour les yeux : `BOOKLIBRE_CARTE_RENDU=<dossier> cargo test -p booklibre-core --lib
carte:: -- --include-ignored le_rendu_des_cas` (SVG, `rsvg-convert` pour les PNG ; `qlmanage`
rogne). Sur ce Mac, la licence Xcode n'est pas signée : `DEVELOPER_DIR=/Library/Developer/CommandLineTools`
suffit à lier.

**La carte dans l'album (P-s5).** `Contenu::Carte` (depuis C-s3b : `{ source, reglages }`, la source
`Voyage { debut, fin }` aplatie, ci-dessous) : un objet libre de plus
(boîte, angle, origine, rien d'autre ; `fin` exclue), **schéma 4**, migration 3 → 4 qui
estampille (test sur le fichier entier). `Role::Carte` côté scène et miroir TS
(`scene.ts`, `estLibre`) ; la parité compare la boîte, l'angle et l'identité (`parity.ts`
lit désormais l'identité d'un ornement et d'une carte). **Un seul dessin** : `carte::dessiner`
puis `Dessin::pour_le_rendu` (les repères deviennent un calque), lu par l'émetteur
(`pdf::carte_op` : trait `S`, pointillé `d`, découpe `re W n`, terre en `B` avec contour de
même encre, qui masque le filet des moitiés coupées ; `ornement_op` n'a pas bougé, PDF
d'ornements identique à `main` à l'octet) et par l'écran (`--dump-cartes`, commande `cartes`,
`/__dev/cartes`, `carte.ts` ; DOM `<svg>` et canvas `Path2D` sur la même chaîne). L'encre de
chaque calque vit dans la table des palettes (`carte::palette`, C-s3a), nulle part ailleurs. Le PDF lit `voyage.json` à
`album.root` seulement si une planche porte une carte ; sans voyage, une carte ne peint rien et
n'échoue pas, le prévol dit `carte_vide` (avertissement). **Couture du monde** : au milieu du
plus grand vide de longitudes **entre les étapes** (`centre_du_monde`), pas la médiane : sur un
tour du monde les vols comblent tous les vides, donc le tracé ne compte pas ; un trajet qui
traverse la couture est coupé et ramené. **Placement** (`voyage::composition::{plages_de_cartes,
Flux::carte}`) : à la première composition, le voyage entier puis chaque séjour de trois étapes
de suite dans un pays (plage contiguë, jamais celle du voyage entier) ; une carte est une page
entière dans le flux du texte (sa voisine : le texte suivant ou les premières photos, jamais une
page blanche) ; deux cartes devant la même étape se font face. `BuildOptions::cartes` :
`ParDefaut` à la création, `Seulement(plages de l'album)` à la recomposition, qui ne remet
donc jamais une carte supprimée, et une carte déplacée épingle sa planche. Pas d'édition du
tracé, pas de bouton « ajouter une carte » en V1. Le colophon porte « Cartes réalisées avec
Natural Earth » (`Faits::carte`). Tests de composition : un voyage de huit étapes, composé une
fois (`OnceLock`), 31 s en debug sur un seul fil.

**L'itinéraire et les épingles (C-s1, C-s2, `core::carte::{itineraire, epingles}`).** `carte::dessiner`
ne prend plus un `Voyage` mais un `Itineraire` (lieux ordonnés : nom, lat/lon, photos, dates ;
trajets avec mode ; trace facultative) : `Itineraire::depuis_voyage` est le comportement de P-s4
(empreintes d'or de `carte/tests.rs` et PDF de cartes de voyage inchangés à l'octet ; le test
local `dessiner(&Voyage, …)` n'est que cette conversion), `Itineraire::depuis_photos(&[PhotoSituee])`
tire l'itinéraire des photos (`meta.taken` fiable + `meta.gps`, `PhotoSituee::de`). **Aucun schéma
touché, rien sous `cfg(target_os)`** : portable pour iOS et la démo web. Depuis les photos : tri par
date (puis position), **groupes chronologiques** de photos de la même ville GeoNames (une photo à
plus de 30 km de toute ville reste sans nom et se groupe avec la voisine du temps tant que les
deux tiennent à 30 km ; grand cercle, `places::distance_km` ne passe pas l'antiméridien), puis le
cadrage ci-dessous **sur cette suite chronologique**, puis **la fusion (D7, 22/12) : un seul lieu par
ville GeoNames**, quel nombre de passages, au **rang de sa première visite**, au **médoïde de toutes
ses photos** (position GPS réelle, jamais une moyenne ; à égalité la plus ancienne). Les lieux sans
nom se regroupent par proximité (`GRAPPE_KM` = 5 km, ancrés sur la première position de la
grappe, dans l'ordre du temps : sous le millimètre sur une carte de région). **Les noms (D8)** viennent
de `places::nearest_carte` sur `assets/cities1000.tsv` (GeoNames, CC BY 4.0, 162 603 lieux, 5,7 Mo,
licence dans `assets/cities1000-LICENSE.md`), même rayon de 30 km, même règle de portée ; **les titres
de chapitre gardent `cities5000` et `places::nearest`, inchangés** (aucune fiche ne bouge). **Le trait
(D6)** : `Itineraire::relie` (vrai pour un voyage, **faux par défaut pour des photos**) ;
`.relier(true)` relie les lieux dans l'ordre de première visite, une jambe par paire qui se suit
(un lieu revisité n'ajoute rien : pas de gerbe), `trace::pieces` rend rien tant que `relie` est faux ;
le réglage persistant vient avec C-s3. **Cadrage de Polarsteps** : on écarte l'aller et le retour (sur la suite chronologique, avant la fusion par ville). Un **saut** est un trajet de lieu
à lieu à plus de 250 km/h **et d'au moins `SAUT_MIN_KM` = 200 km** (sans plancher, deux hameaux à
60 km et dix minutes d'écart passaient pour des vols et mangeaient le séjour). L'aller va **jusqu'au
dernier** saut dont tout ce qui précède tient dans 48 h du début (le premier ne suffit pas : la nuit
du départ les photos de l'aéroport et du séjour se mêlent, deux horloges, une photo de la maison
dans le dossier, et chaque aller-retour impossible est un saut de plus) ; le retour, symétrique,
va jusqu'au **premier** saut dont tout ce qui suit tient dans 48 h de la fin. Un cadrage qui
laisserait moins de deux lieux n'est pas appliqué. `Itineraire::vol_min_km` (200 pour les
photos, 0 pour un voyage : sa règle de la vitesse seule ne bouge pas) interdit aussi à `trace` de
dessiner en pointillé un trajet plus court (le pointillé se superposait au trait plein de la même
jambe : les « crans en escalier » de la carte Mauritanie) ; sans photo située, ou avec un seul lieu, c'est
`Err(Raison)` nommée. Les heures des photos (naïves) se lisent en UTC, ce qui ne fausse que la
vitesse d'un saut. **Les épingles** : `Dessin::avec_epingles(itineraire, largeur_page_mm,
&ReglagesEpingles, mesure)` pose un calque `Role::Epingles` (goutte, disque, disque numéroté ;
6 mm, défaut ; `Forme`), des `Texte` (numéros, noms, encre de la palette) et
`noms_tus`, **dans le dessin**, tout en mm de page puis ramené en mm de dessin (une épingle a une
taille d'impression, la boîte se redimensionne). **Regroupement (D5)** : paire la plus proche
d'abord (égalité : l'ordre du voyage) tant que deux épingles sont à moins d'un diamètre plus la
marge (1 mm) ; position du groupe = médoïde de ses membres, nom = lieu aux plus de photos, « Nom · n »
(en disque numéroté le disque montre n et le nom reste seul). **Noms** : glouton, les plus
photographiés d'abord, droite/gauche/dessus/dessous, dans la carte et sans toucher ni nom ni
épingle ; sans place le nom est tu et compté ; un lieu sans nom a son épingle et pas d'étiquette.
**Un seul dessin** : `Dessin.epingles`/`textes`/`noms_tus` sont absents du JSON et de l'empreinte
d'une carte de voyage ; le PDF les lit (`pdf::carte_textes_op`, face de l'album, corps à
l'échelle de la boîte, tournés comme un bloc libre) et l'écran aussi (`carte.ts::TexteCarte`,
`peindreCarte(…, police)`, `<text>` du DOM). Branché dans l'album par C-s3b (ci-dessous). Rendu pour
les yeux (sans trait, plus une variante `-relie` en goutte à 180 mm) : `BOOKLIBRE_CARTE_PHOTOS=<dossier> cargo test -p booklibre-core --lib
le_rendu_des_cartes_de_photos -- --include-ignored` (lit `~/Pictures/{booklibre-demo-japon,Mauritania
2019,Corsica 2013}`, SVG et `chiffres.json` ; `rsvg-convert` pour les PNG, dont la police n'est pas
celle qui mesure, donc un nom peut y frôler son épingle).

**Palettes et réglages (C-s3a, `core::carte::{palette, reglages}`), sans schéma.** **Un seul chemin
du rendu** : `carte::reglages::rendre(itineraire, plage, &ReglagesCarte, &Page)` (réglages appliqués,
`dessiner_cadre`, épingles si `Itineraire::des_photos` sinon repères, puis `Dessin::peindre`), appelé par
`carte::dessin_d_une_carte`, que lisent le PDF (`dessin_de_carte`) et l'écran (`dessins_de_l_album`), tous
deux avec les réglages que porte `Contenu::Carte` (C-s3b). **Palettes**
(`Palette` : `papier` défaut, `encre_noire`, `sepia`, `nuit`, `theme`) résolues en `Encres` (une encre par
calque et par texte) : Papier est la carte d'avant au caractère près, sans fond (empreintes d'or et PDF
inchangés) ; Nuit et Sépia posent une mer, `Role::Fond` (dernier de l'énumération : les codes des autres ne
bougent pas), rectangle de la vue **en premier calque** ; Thème dérive de **`album.cover.fond`**
(`carte::accent_de`, jamais `album.theme`), Papier sans couverture. Un nom tient 4,5:1 sur la terre et la
mer, un numéro sur son épingle, une épingle 3:1 sur la terre (test sur les cinq palettes et les couvertures
des thèmes livrés) ; une couleur d'épingle choisie garde un numéro lisible (`encre_lisible`). Les encres
sont des `String` dans le dessin ; l'empreinte ne les lit pas, mais lit la mer. **`ReglagesCarte`** (serde,
additif, `{}` par défaut) : `palette`, `forme`, `taille_mm` (6, bornée 2..20 au rendu), `couleur_epingle`,
`noms`, `relier` (absent : l'itinéraire décide), `cadrage` (`{lat, lon, demi_km}` : centre et moitié du
plus grand côté ; niveau par la diagonale ; rapport du cadrage automatique, la boîte ne change pas de forme ;
une étape hors du cadre n'a pas de repère), `lieux` (identifiant → `{masque, nom}`). **Identifiant de lieu**
(`Lieu::id`, CONTEXT.md) : `JP:Kyoto@35.02,135.75` (ville GeoNames), `@20.52,-13.05` (sans nom, première
photo), `etape:<nom>@lat,lon` (voyage). Un lieu masqué sort du cadrage automatique ; les trajets d'un voyage
qui le touchent partent avec lui, les autres sont renumérotés, sa trace reste. Écran : `carte.ts` n'a rien
appris (le calque `fond` est un calque rempli de plus) ; parité tenue par
`pdf::la_palette_du_dessin_est_celle_du_flux` et `carte.test.ts`. Planches pour les yeux :
`BOOKLIBRE_CARTE_PALETTES=<dossier> cargo test -p booklibre-core --lib les_planches_des_palettes --
--include-ignored` (une planche par palette sur les trois jeux, Thème à l'accent de Vacances).

**La source et les réglages dans l'album (C-s3b), la page « Destinations » (C-s5).** `Contenu::Carte
{ source: SourceCarte, reglages: ReglagesCarte }` : la source est **aplatie** (`#[serde(flatten)]`,
`try_from`/`into` d'une `SourceBrute`) : une carte de voyage s'écrit `{"type":"carte","debut":0,"fin":3}`,
**à l'octet comme avant**, une carte des photos `{"type":"carte","source":"photos"}` ; des réglages par
défaut ne s'écrivent pas (`ReglagesCarte::est_defaut`) ; une source inconnue ou une carte de voyage sans
plage est un refus serde nommé. `Contenu::{carte_de_voyage, carte_des_photos, plage_de_carte}`.
**Schéma 8**, derrière l'album portable (7) : l'étape 7 → 8 est une estampille isolée
(`build::etape_de_la_carte_des_photos`, `SCHEMA_DE_LA_CARTE_DES_PHOTOS`) ; un 6 passe par les deux étapes.
**La carte des photos lit `album.root` en mémoire**, donc un album ouvert par `portable::lire` (ou reçu en
valeur puis passé par `poser_racine_locale`) : le fichier ne le porte plus. Tenu par
`un_6_et_un_7_s_ouvrent_en_8_et_leur_carte_des_photos_se_dessine` (projet déménagé compris). **Les sources d'un album se lisent une fois** (`carte::Sources::de` : `voyage.json` si une
carte de voyage le demande, l'itinéraire des photos si une carte des photos le demande, l'accent de la
couverture) puis `Sources::dessin(source, reglages, largeur_mm)` ; le PDF (`dessin_de_carte`, cache par
source + réglages + largeur), l'écran (`dessins_de_l_album`, une `CarteDessinee` par source, réglages et
largeur) et le prévol passent tous par là. **L'itinéraire des photos** (`carte::itineraire_des_photos`,
`itineraire_de_l_album`) : les photos **placées** (`sources_placees`, ordre du livre, une fois chacune),
`meta::read` sur le disque (EXIF ou `.json` de Takeout, que `meta` garde en cache pour le processus),
`PhotoSituee::de`, `Itineraire::depuis_photos`, plage `0..lieux.len()`. **Le dessin se fait à la largeur
réelle de la boîte** (`objet.w`, plus `COTE_MM`) : une épingle a une taille d'impression et le
regroupement se décide en mm de page ; une carte de voyage n'a pas d'épingle, son dessin et son PDF n'ont
pas bougé. **La scène** porte la source aplatie et les réglages (`Role::Carte { index, source, reglages }`,
réglages absents par défaut : la fixture de scène n'a pas bougé) ; la parité compare la source et les
réglages normalisés. **L'écran** (`carte.ts`) : `setCartes(CarteDessinee[])`, `carteDe(identité,
largeurMm)` retrouve le dessin de la même source et des mêmes réglages (`cleSource`, `cleReglages`, qui
lit un réglage écrit à sa valeur par défaut comme absent), à la largeur la plus proche. Le MCP
(`read_album`) dit `source` (`voyage` et `steps`, ou `photos`). **Prévol** : `carte_vide` couvre la carte
des photos sous deux phrases (`carte_vide.photos` : aucune photo placée datée et située ;
`carte_vide.un_lieu` ; remède `carte_vide.situer`), toujours un avertissement.
**La page « Destinations »** (`build::destinations`) : à la **première composition** (`Cartes::ParDefaut`)
d'un album **sans voyage**, si les photos placées (métadonnées de la composition, `base`, depuis les
photos comme depuis les fiches) donnent au moins deux lieux, une planche `vide` porte la carte des photos,
**pleine page à droite**, gauche blanche, **juste après le faux-titre** (sans faux-titre, elle ouvre le
livre et aucune planche vide ne s'ajoute devant). `Cartes::Seulement(Vec<(SourceCarte, ReglagesCarte)>)`
à la recomposition (`recomposition::cartes_de_l_album`) : une carte supprimée ne revient pas, les
réglages sont reposés (cartes de voyage comprises, `PageDeCarte::reglages`) ; une planche gardée qui porte
déjà la carte des photos suffit. Un album avec `voyage.json` garde exactement son comportement. Le
colophon : « Cartes réalisées avec Natural Earth. » dès qu'une carte est posée, puis « Noms de lieux :
GeoNames, sous licence CC BY 4.0. » quand une carte des photos écrit des noms (`Faits::noms_de_lieux`,
additif). Tests : `build::tests::{une_page_destinations_suit_le_faux_titre…, sans_faux_titre…,
un_seul_lieu…, la_recomposition_ne_remet_pas…}` (photos Takeout synthétiques, Calvi et Ajaccio),
`prevol::tests::carte_vide_nomme_ce_qui_manque_a_une_carte_des_photos`. **Reste à C-s4** : le panneau
(palettes, épingles, liste des lieux, cadrage à la souris), le bouton « Ajouter une carte », le
rechargement des dessins (`chargeCartes`) après un changement de réglage ou de taille de boîte.

**La météo et les chiffres (P-s6).** *Météo* : `Legendes::meteo` (additif, faux et absent
par défaut ; vrai dans `legendes_par_defaut`, donc à la première composition d'un voyage),
ajoutée par `voyage::composition::mention` **au bout** du patron d'avant (« Lieu, date · 31 °C,
pluie » : le patron existant garde sa forme, « lieu, date »). `texte_meteo` : température
arrondie en °C, condition par `Langue::condition_meteo`, **table fermée** (`rain`,
`partly-cloudy-day`, `clear-day` sont celles du voyage réel ; plus `clear-night`, `partly-cloudy-night`,
`cloudy`, `thunderstorm`, `snow`, `sleet`, `hail`, `fog`, `wind`) ; inconnue, la température seule
reste ; rien, rien. Elle suit la mention : dans le bloc de titre d'une ouverture quand il y en a
un (tout le voyage réel), sinon sous la première photo ; « Rien » reste Rien. *Chiffres* :
`Album::chiffres` (additif) et `voyage::chiffres` : une planche `texte` posée **avant le
colophon** (qui reste la dernière), reconnue à son titre (`est_la_page`), reposée par la
composition (`BuildOptions::chiffres`, portée par `recomposer`). Étapes et jours : ceux des
étapes dans leur fuseau ; **pays recomptés** sur les codes des étapes (`00` exclu, jamais le compteur
de la source) ; **distance : le `total_km` de la source** (73 451 km sur le réel : le trajet
mesuré), sinon la somme haversine des étapes, écrite « au moins » (60 728 km sur le réel, un
plancher) ; températures min et max. CLI : `--chiffres` à la composition,
`--page-chiffres oui|non` sur l'album de `--out` (`chiffres::regler`), `--meteo` avec
`--legendes`. Pas de pictos (V2). Les deux cases sont dans l'app depuis P-s3 (ci-dessous).

**L'import Polarsteps est en pause (17/11, décision d'Alexis)** : les photos du lien plafonnent à
960 × 1280. `voyageOffert()` exige en plus `VITE_BOOKLIBRE_VOYAGE=1` à la construction, donc le bouton
n'existe dans aucune release ; les commandes Rust, le moteur et la CLI restent, et un album de voyage
déjà importé s'ouvre comme avant. Ne pas coder plus loin sans que la pause soit levée.

**L'écran d'import (P-s3, `voyage.ts`, `VoyageImport.tsx`).** Accueil → « Importer un voyage
Polarsteps » (texte, « non affilié », FR/EN), **hors édition App Store** : le bouton
(`voyageOffert()` = Tauri et pas `saveurMas()`), les commandes `voyage_analyser` et
`voyage_importer` (`#[cfg(not(feature = "mas"))]`, y compris dans `generate_handler!`) et
l'appel au lecteur n'existent pas là ; `mas.sh prouver` refuse `api.polarsteps.com` dans le
binaire. `voyage_analyser` valide l'adresse **sans réseau** (`analyser_url`) et propose le
dossier `~/Pictures/Booklibre/Voyage <id>` (même patron que la photothèque, validé par
`dossier_d_import_valide`, pas de sélecteur). `voyage_importer` : progression par l'événement
`voyage:progres` (faites, total), **annulation par `cancel_build`** (le bouton Annuler des autres
imports), erreur sérialisée `{genre, detail}` (`Erreur::genre()` : `url`, `prive`, `format`,
`reseau`, `indisponible`, `disque_plein`, `disque`, `trop_gros`, `photo`, `statut`, `annule`)
que `voyage.ts::phrasesDe` met en phrase et remède. L'écran est une machine d'états pure
(`reduire`), rendue par `VoyageImportVue` (testée sans fenêtre). **Nouvelle tentative** dans
`lien.rs::Demandeur::prendre` : `ESSAIS` = 3, attente `Reglages::attente` doublée (2 s, 4 s),
sur erreur de transport, 5xx et 429 seulement ; `importer_annulable` lit l'annulation avant
chaque requête et la reprise ne redemande aucune photo déjà là. Au retour, l'écran enchaîne sur
`createAlbum` (carré 21, légendes de voyage par défaut) puis le **bilan** (`BilanView`,
`lignesBilanVoyage`) : vidéos ignorées (rapport d'import), émojis non imprimés, récits
débordants, étapes groupées (`BuildBilan::voyage`). **Une seule ligne de définition** : celle de la
réserve (`trop_petites`), à laquelle un voyage importé par lien ajoute « le lien ne donne que des
vignettes : l'export de vos données Polarsteps ou vos photos d'origine » ; le repère de 2 126 px
(`photos_sous_seuil`) n'est pas un ppi et n'est plus dit à l'écran. Les étapes sans photo posée ne
sont pas un défaut : une phrase, seulement pour celles dont les photos étaient trop petites.
« Toutes les photos du dossier sont dans l'album » exige `toutesDansLAlbum` (rien écarté ni en
réserve). **Commander se grise au-delà de la limite du relais** (décision d'Alexis, 15/11) : la limite est
`tarifs::PAGES_MAX`, ajoutée à `Tarifs` à la sérialisation (`pages_max`, jamais lue dans le JSON du
Worker) et lue par `useLimitePages()` ; aucune constante côté TS. Le compte est celui des pages
intérieures (`pagesDuLivre`, `fiche.pages_interieur`), `pagesInvendables(pages, max)` ferme à
`max + 1`. Trois endroits : le bouton de la barre (`BoutonCommander`, `aria-describedby`), « Faire
imprimer » (`EnvoiPage`) et « Commander » (`CommandeView`), plus la raison dans le pied
(`LignePrix`). **Limite : la table ne se lit qu'avec le choix « Par Booklibre »** ; sans elle rien ne
se grise et `phraseErreur(e, pages, max)` traduit le refus `relais : pages (400)` en filet. L'export
du PDF n'a aucune limite. `OpenedAlbum::voyage` (un `voyage.json` lisible à côté des photos) montre, dans
Planche → Dates et lieux, « Météo de l'étape » (grisée sans mention) et « Le voyage en chiffres »
(`voyage_chiffres` = `chiffres::regler`, un pas d'annulation). Le guide du zip tient en un
paragraphe : le lecteur du zip n'est pas codé.

**Remplacer les vignettes par les originaux (P-s8, `voyage::originaux`).** La personne désigne
un dossier de ses originaux (bilan de l'import, ou Planche → Dates et lieux d'un album de voyage ;
`VoyageOriginaux.tsx`, `voyage-originaux.ts`, commandes `originaux_etat|remplacer|retablir`, **dans
l'édition App Store aussi** : aucune adresse réseau, le dossier se lit seulement). **Une vignette n'a
aucune date de prise de vue** (la source retire l'EXIF, 0 sur 1 546) : seule son étape en a une. L'heure
**borne** donc le choix (fenêtre de l'étape, début − 6 h à max(fin, début + 24 h) + 6 h ; l'EXIF est une
heure locale sans fuseau, lue dans le fuseau de l'étape, ou dans `OffsetTimeOriginal` quand il existe :
`instant_de`), et **l'image tranche** : luminance 24 × 24 centrée-réduite, écart quadratique, ratio
d'aspect à 2,5 %. Sûr = un candidat sous `SEUIL_HEURE` (0,12) avec `MARGE_HEURE` (0,10) sur le suivant ;
sinon tout le dossier concourt, plus sévère (`SEUIL_IMAGE` 0,08, `MARGE_IMAGE` 0,15) : une photo posée
dans une autre étape que sa prise de vue passe par là. Mesures et justification des seuils :
`docs/mesures/2026-11-15-les-originaux.json` (vrais appariés ≤ 0,019, meilleur faux candidat ≥ 0,175,
rafale 0,006). Refus nommés (`Raison`) : `sans_original`, `ambigu` (une rafale), `conflit` (deux
vignettes, un original), `pas_plus_grand`, `format` (original sûr mais RAW), `illisible`.
**Le remplacement garde le nom** : `e001-p01-….jpg` reçoit les octets de l'original, donc
`album.json`, la curation, les réglages et `voyage.json` ne changent pas d'une lettre (mesuré : même
empreinte avant et après), et aucune photo ne change de planche. Un original **JPEG** est copié à
l'octet. Un original **HEIC ou PNG** (un dossier d'iPhone est presque tout HEIC) est **réécrit en JPEG sous
le nom de la vignette** (`ecrire_jpeg`) : décodé par `heic::open` (décodeur système, jamais une crate),
redressé par son EXIF (les pixels sont droits, aucun tag d'orientation), PNG transparent posé sur du blanc,
JPEG à `QUALITE_JPEG` (95), avec un segment EXIF minimal (`DateTimeOriginal` et `OffsetTimeOriginal`, ce
que `meta::read` relit). **Aucun profil ICC n'est écrit, et c'est juste** : `heic::open` dessine en sRGB
nommé (`Espace::Srgb`), la plate-forme convertit en chemin, donc ce JPEG sans profil est bien du sRGB ; l'import Photos
ne ré-encode rien (copie d'octets), il n'y avait pas de réglage à reprendre. `originaux.json` garde le
chemin de l'original réel (`.heic`). Hors macOS, sans décodeur HEIC, le scan écarte le HEIC : il est
compté (`Rapport::heic_illisibles`) et le bilan dit « HEIC non lisible sur ce système ». Un RAW sûr est
nommé (`format`), jamais réécrit. **Le bilan de l'import** (`BilanView`) retire de « N photos trop
petites… restées dans la réserve » celles qui ont maintenant leur original (`petitesRestantes`, cumul
`Etat.revenues`), pour ne jamais contredire la ligne « ont maintenant leur original » ; le nom du bouton est
entre guillemets, « Recomposer l'album ».
Rien n'est effacé : la vignette part dans `<dossier>-vignettes` (voisin du dossier, hors du balayage de
`scan.rs`), `originaux.json` (à côté de `voyage.json`) dit qui est devenu quoi, d'où, à quelle distance ;
`retablir` rend tout (`--originaux-retablir`). `thumbs.json` et le cache de l'album sont refaits pour les
photos changées (sinon l'éditeur montrerait la vignette). **La recomposition n'est jamais faite
d'office** : elle redistribue les planches non retouchées. Sur le cas fabriqué, 297 photos de la réserve
ont leur original, et recomposer fait passer l'album de 153 à 450 photos placées ; le bilan le dit
(`Rapport::revenues_possibles`, curation `definition` ou `hors_budget`), la personne tranche. CLI :
`--originaux <DOSSIER> --originaux-voyage <VOYAGE> [--originaux-album <ALBUM>]`. Banc hors dépôt :
`BOOKLIBRE_ORIGINAUX_CAS=<cas> cargo test -p booklibre-core --release banc_du_cas -- --ignored --nocapture`.
**Non vérifié sur un vrai voyage** : les originaux du voyage réel n'existent pas. Cas fabriqué avec la
moitié des originaux en HEIC (`sips`) : mêmes 469 appariés, 0 faux, que tout en JPEG.

## Envoi, le dossier préparé et la commande

**Envoi parle à qui fait un album, pas à un imprimeur** (A2, `EnvoiView.tsx`, `envoi.ts`).
`EnvoiView` tient l'état, `EnvoiPage` le dessine et se rend sans navigateur
(`envoi-page.test.tsx`). Les défauts d'abord, puis **deux portes** en cartes radio
(`envoi.ts::portesOffertes`, `porteEffective`) : « Télécharger le PDF » et « Faire imprimer
par Booklibre ». **Sans relais compilé, la seconde n'existe pas** et la première n'est pas
une carte : rien n'annonce la commande (test). Le bouton suit la porte
(`actionEnvoi(p, porte)`) : « Télécharger le PDF » prépare le dossier Cloudprinter dans
une boîte, ou le PDF libre sous « Un autre imprimeur ? » (profil `generique`, `export_pdf`,
sans manifeste) ; « Faire imprimer » est A1 ci-dessous. Le « à partir de » de la porte
vient de la dernière grille vue (`commande.ts::retenirPrix`, mémoire du processus) :
**jamais une intention créée pour afficher un prix**, jamais un chiffre en dur. À droite,
le livre en volume (`Livre3D.tsx`, A4, voir « Le livre en volume et son fond »), son
fond sous lui, format en cm, pages, papier tiré du profil (`papierEnClair`, jamais ses
codes), et « Feuilleter », qui est ⇧⌘P **ouvert sur la couverture** quand son aperçu
vient d'être rendu, sur la première planche sinon (`envoi.ts::ouvertureDuFeuilletage`,
`basculerFidele(true)`). **Liste noire** : fond perdu, zone sûre, PDF/X, sRGB, RVB, CMJN, ppi, dpi, output
intent, imposition, prévol, profil ne s'affichent que dans un repli — la fiche sous
« Pour les imprimeurs » (porte PDF seulement), faux-titre et colophon sous « Pages de
début et de fin » (ouvert d'office quand un défaut y renvoie). Prodigi et Lulu restent
dans `printer.rs` et la CLI (`--profil`). Cloudprinter relie de 24 à 800 pages. Au
harnais, `POST /__dev/relais/panne {"absent": true}` rejoue un build sans relais.

**« Préparer pour Cloudprinter » est `export::preparer`** (commande `preparer_dossier`,
CLI `--preparer`) : la boîte native choisit un dossier, l'app y crée
`<Titre> – Cloudprinter` avec `album-print.pdf`, `album-cover.pdf`, `export.json` (par
`export::noter`) et `fiche.txt`, puis relit le prévol **sur ces fichiers-là**
(`prevol::prevol_dossier(dir, fichiers, profil)`, dont `prevol(dir)` est le cas
`dir, dir` ; `check()` reste pure). Les codes de papier et de finition vivent dans
`PrinterProfile::commande` (`pageblock_150mcs`, `cover_130mcg`, `cover_finish_matte`),
jamais dans un `match` sur l'identifiant. MD5 et SHA-256 sont écrits à la main dans
`export`, testés contre les vecteurs de la RFC 1321 et du NIST : le workspace n'a pas de
crate de hachage et n'en gagne pas. Le chemin du dossier reste dans `AppState`
(`montrer_dossier_prepare`), le front n'en reçoit que le nom.

**Par la porte Booklibre, le bouton s'appelle « Faire imprimer »** (A1,
`envoi.ts::actionEnvoi(p, "booklibre")`) : `preparer_pour_commande(titre)`, le même
`export::preparer` sous Cloudprinter, **sans boîte ni Finder**, dans
`<données>/commandes/<Titre> – Cloudprinter` (`dossier_pour_commande`, qui vide
`commandes/` d'abord : une préparation à la fois, jamais hors du dossier de données).
`Preparation.commande` vaut alors vrai et `commandeDirecte` ouvre le parcours tout seul,
sans « Commander » (qui revient si l'on retourne au repos). Relais `injoignable` : la porte
reste et dit la panne, avec « Réessayer ». L'état du relais
est tenu par Envoi (`useRelais`) et passé à `CommandeView`. Au harnais,
`POST /__dev/preparer-commande`.

**Le Composer pose une couverture** quand `BuildOptions.cover` est vide
(`build::photo_de_couverture`) : la mieux notée du quartile haut, paysage ou carrée,
parmi les photos qui tiennent 250 ppi sur la feuille de couverture des quatre profils ;
titre de l'album, sous-titre `garde::ligne_des_dates`. Une recomposition garde la
couverture choisie. **`couverture_vide` bloque** chez `Fichiers::Deux` (Cloudprinter,
Lulu) : c'est la planche blanche du 21/09. La date du colophon passe par
`BuildOptions.aujourdhui`, `None` lisant `pdfx::stamp()` : plus aucun `set_var` dans
le dépôt.

**La fenêtre ne juge que l'album, et chaque défaut mène quelque part** (13/10). La
commande `preflight` appelle `prevol::prevol_album` (`FichiersPoses::default()`) : les
PDF restés à côté d'`album.json` ne se jugent plus que dans le dossier préparé
(`prevol_dossier`) ; la CLI garde `prevol()` et ses conseils à drapeaux, et
`--prevol --sans-fichiers` (caché) est ce que lance le harnais. Les règles sont une
liste fermée, `prevol::REGLES` (vérifiée en debug à chaque défaut, donnée à l'app par
`moteur.codes.json`) ; chacune a une destination dans `envoi.ts::DESTINATIONS` —
planche, couverture (choix de photo ouvert), Format, « Préparer à nouveau » sous le
dossier préparé, `ici` pour une page à décocher, `composition` pour le fond perdu — et
une phrase simple sans chiffre, `envoi.simple.<règle>` dans `i18n.ts`, FR et EN. La
phrase du moteur passe sous « Détails ». **`format_sans_produit` bloque** chez un
profil à `commande` quand `commande::produit_pour` ne connaît pas le format.

**Une photo sous 250 ppi a une sortie dans Envoi** (L-s1, `ResolutionLigne`,
`envoi.ts::actionsDefaut`) : Voir, Remplacer, Retirer de la planche. La barre ne bouge
pas. Retirer et Remplacer **enregistrent l'album**, parce que le prévol lit le disque ;
une ligne dont la case ne porte plus la photo du rapport se tait.

**Exporter malgré la résolution** (1.1-c). `resolution` et `couverture_resolution` sont
**à vous de voir** (`prevol::A_VOUS_DE_VOIR`, donnée à l'app par `moteur.codes.json`) :
`bloquant: false`, donc `ok` veut dire « l'imprimeur ne refuse rien », et `--prevol` comme
`--preparer` sortent en 0. Le rapport porte **`acquittement`** : une entrée par page du
livre (planche k : gauche 2k − 2, droite 2k − 1 ; couverture : 1), le ppi le plus bas
arrondi vers le bas, la page 0 écartée (`imposition` la refuse déjà). Envoi range les
défauts en trois groupes (`envoi.ts::groupesDefauts`) et ne grise que sur un refus
(`boutonEnvoi`). Porte PDF : un `Dialogue` qui nomme les pages, puis l'export. Porte
Booklibre : une case au libellé **versionné** (`envoi.acquittement*`, archivé mot pour mot
dans `docs/acquittement-v1.md`, `i18n.test.ts` les compare : changer un mot, c'est une
version 2), qui se décoche quand la liste change. **La fenêtre n'envoie qu'un booléen**
(`relais_creer(…, acquitte)`) : `Prepare` garde la liste relue sur le dossier préparé,
`relais::acquittement_pour` la met en `[[page, ppi]]` avec `version`, `seuil_ppi`
(`relais::SEUIL_PPI`, le `min_ppi` de Cloudprinter) et `coche_le` (UTC à la seconde, à
l'appel), refuse sans case ou au-delà de 200 pages avant le réseau. Jamais un nom de
photo : le relais le garde 180 jours, sans effet sur prix ni états.

### Commander, par le relais (S-s3)

**L'app ne tient aucune clé.** Le relais d'Alexis (`booklibre-relais`, dépôt privé, un
Worker) devise, encaisse par Stripe Checkout et commande chez Cloudprinter. L'app ne
connaît qu'une adresse compilée, **`relais::RELAIS_URL`** =
`url_pour(cfg!(debug_assertions), SANDBOX_EN_RELEASE, REEL)` : le sandbox `workers.dev` en
debug, ou en release avec `BOOKLIBRE_RELAIS_SANDBOX=1` (le produit final à tester, intentions
en mode sandbox, sinon `Stock::vue` les cacherait) ; en release sinon, **`REEL`**, lu par
`option_env!("BOOKLIBRE_RELAIS_REEL")`, et rien sans lui ; les deux à la fois, ou une autre
valeur que `1`, arrêtent le build (`sandbox_valide`, `relais_unique`) (le gate tourne en debug, d'où la
fonction : son test tient aussi la valeur de la release). La CI publique ne la pose pas : la
release publiée reste inerte. Posée, elle doit être `https://` puis un hôte seul
(`reel_valide`, `const`) : un chemin, un port, des identifiants ou une requête font
**échouer le build** à l'évaluation de la constante, et changer la variable recompile le
moteur (mesuré le 12/10, `option_env!` entre dans les dépendances de cargo, pas de
`build.rs`). Sans adresse, `relais_pays` rend `null` sans un appel et Commander ne s'affiche
pas (jamais grisé) ; une adresse qui échoue n'est pas une absence, et la phrase
`commande.indisponible` avec « Réessayer » prend sa place (`commande.ts::relaisDe`,
`relaisIndisponible` ; au harnais, `POST /__dev/relais/panne`). Commander demande aussi un dossier préparé dans cette ouverture, vert, et
**un produit à ses cotes** (`Fiche::produit`, `commande::produit_pour`, Cloudprinter seul) :
un 28 × 21 ou une taille libre affichent `commande.format.invendable` à la place, et
`relais_creer` les refuse avant le réseau. **Une release contre le sandbox** :
`BOOKLIBRE_RELAIS_SANDBOX=1 npm run tauri build -- --bundles app`, signée par
`APPLE_SIGNING_IDENTITY`. **Un bundle contre le relais réel** :
`BOOKLIBRE_RELAIS_REEL=https://<hôte> npm run tauri build` dans `crates/booklibre-app` (l'hôte
seul, sans `/` final), puis `install-app.sh` comme d'habitude.

**Le client vit dans le moteur** (`core::relais`), derrière son trait `Transport` (GET,
POST JSON avec `Authorization: Bearer`, PUT d'un fichier en flux), écrit sur le modèle de
`commande::Http`, qui ne sait poser ni en-tête ni GET et que la CLI garde. Les appels
partent de Rust, jamais du webview : la CSP `connect-src` n'a pas bougé. Une réponse non
2xx devient `Erreur::Relais { statut, erreur }`, le seul champ `erreur` du relais. Les
deux PDF montent par les URL PUT que la création rend, **le gros d'abord**, avec
`Content-Length` et les en-têtes signés qu'elle rend à côté. **Le relais n'est pas cru sur
parole** : seuls `content-md5` et `content-type` sont recopiés, et l'URL doit être en
`https` sur un hôte `*.r2.cloudflarestorage.com`, sans port ni identifiants, sinon rien
ne part. L'ETag relu est comparé au MD5. La progression sort par l'événement
`relais:progres`, en octets. Pas de `papier` dans la demande : la liste blanche du
relais le refuse, et `relais::PAPIER` refuse avant tout appel un dossier préparé pour
un autre papier.

**Le secret ne quitte pas Rust.** `commande.json` (dossier de données, `0600`, écriture
atomique, `src-tauri/src/commande.rs`) garde par intention identifiant, secret de
lecture, mode, date, état, dernier code et niveau choisi. **Toute écriture passe sous
`AppState.stock`** (`commande::modifier`) ; une relecture fait ses appels hors du verrou
puis relit le fichier sous lui et ne pose que l'état des intentions relues
(`commande::relire`), jamais un cliché, et jamais un état terminal défait. Debug et
release partagent ce fichier : la liste comme la relecture ne voient que le mode du relais
compilé (`RELAIS_MODE`), donc un secret ne part jamais vers le relais de l'autre mode. La fenêtre ne
reçoit que `IntentionVue` (identifiant, mode, état, dernier code, niveau) et la grille ; les URL de dépôt restent dans
`AppState.envoi`. `relais::Secret` rend `***` en `Debug` et `Display`, et tout texte venu
de dehors passe par son masque. Le rapport de Signaler ne cite jamais `commande.json`
(`le_rapport_ne_cite_jamais_commande_json`).

**Le paiement s'ouvre sans plugin opener** (condition 33) : `ouvrir_paiement` demande
l'URL au relais et la donne au navigateur du système par `navigateur`, la porte
d'`open_report_url`, après `url_de_paiement` — préfixe `https://checkout.stripe.com/`
exact, donc ni autre schéma, ni autre hôte, ni suffixe, ni port, ni identifiants, et un
jeu fermé de caractères. L'URL ne passe jamais par la fenêtre.

**Le parcours** (`CommandeView.tsx`, la machine `commande.ts::avancer`) : pays, grille
TTC par niveau, envoi à deux barres, confirmation en toutes lettres
(`phraseConfirmation`), navigateur, attente. Un seul pays sans région (`saute`) : la
grille se demande seule, une fois par étape, et la grille rappelle la livraison avec
« Changer » (événement `changer`) ; un échec du devis rend le choix du pays. Le bouton de
la grille, « Continuer vers le paiement · {prix} », enchaîne l'envoi et la confirmation.
Une ligne d'explication par étape (`commande.explique.*`), et le bandeau
`commande.sandbox.bandeau` dès qu'une offre est en sandbox. Ce qui bouge seul (`enAttente` :
`attente_paiement`, `payee`, et les deux états de remboursement et d'annulation) se
relit toutes les cinq secondes tant qu'Envoi est ouvert, tout le reste à chaque
ouverture. Les dix états du relais ont leur phrase (`phraseIntention`), un état inconnu
une phrase neutre. La liste offre « Payer » (niveau gardé) et « Abandonner » avant tout
paiement. **Abandonner demande au relais** (`POST /abandon`, `relais::Relais::abandonner`,
S-s4b) : le relais expire chez Stripe toute session Checkout ouverte, puis abandonne.
`commande::abandonner` n'oublie que sur son 200 (`abandonnee`, `purgee`) ou son 404, dans
la fermeture de `modifier` et seulement si l'état local n'a pas bougé depuis l'appel ; sur
409 `avancee` l'intention reste avec l'état relu, sur 502, une panne ou une réponse hors
contrat elle reste telle quelle. **Aucune horloge dans la décision** : ni durée de session
ni date d'ouverture côté app. Refusé pendant l'envoi des fichiers (`abandon_envoi_en_cours`)
et pendant un autre abandon de la même intention (`abandon_en_cours`, marqueur
`AppState.abandons`, libéré par `Drop`). Un paiement rouvert après l'abandon reçoit le 409
`etat` du relais, refus définitif. `abandonnee` est terminal. L'attente se referme par « Fermer » sans rien oublier ; un refus définitif du paiement
(`devis_expire`, `intention_expiree`, `trop_de_sessions`) mène à une étape d'erreur
d'où l'on recommence au pays ; un second envoi de la même intention rend
`envoi_en_cours` et l'écran l'ignore. « Commander » ne s'offre que sur un dossier préparé **dans cette
ouverture** d'Envoi : la vue retient la préparation trouvée à son montage. Au harnais,
`/__dev/relais/*` rejoue le relais en mémoire, `POST /__dev/relais/suivant` force
l'état suivant, et `POST /__dev/relais/abandon {"reponse": 200|404|409|502}` la réponse du
prochain abandon. Banc : `banc_relais_sandbox` (`#[ignore]`, en debug, aucune clé),
`docs/mesures/2026-10-09-commander-sandbox.json`.

**Le parcours se montre en six étapes** (A3) : *Votre livre · Livraison · Prix · Fichiers
· Paiement · Suivi*, un bandeau en tête. **La machine ne change pas d'états** :
`commande.ts::etapeVisible(parcours, { preparation, suivi })` en est l'habit, et
`etapesDuParcours` rend passées, courante, futures, avec le seul retour que `avancer`
accepte — la Livraison depuis la grille ; les fichiers partis, rien ne revient en
arrière. « Votre livre » est l'écran de la préparation (`progresExport` d'App, page par
page) ; « Suivi » tient tant qu'un paiement vient d'aboutir (état local `suivi`,
« Fermer » le lâche). Chaque commande est une carte : `referenceCourte` (huit signes,
l'identifiant entier au survol), la date d'`IntentionVue`, « test » en sandbox, la frise
`JALONS` placée par `jalonsAtteints` — **« Livrée » n'est jamais atteinte**, aucun état ne
la dit ; un état inconnu ou hors du chemin ne pose aucun jalon. **À droite du parcours,
`Rassurance`** : chaque phrase est un fait du relais, et une phrase qu'on ne prouve plus
s'en va. Stripe Checkout encaisse (le relais ne voit qu'une session) ; rien n'est débité
sans session payée ; les fichiers montent en `https` et le balayage quotidien retire
les objets dès l'état 100, à trente jours au plus tard ; l'annulation rembourse sous
l'état 30 ; « en France » seulement quand le relais n'ouvre qu'elle (`livreEnFrance`).
Rien sur le suivi du colis (le niveau `cp_postal` n'en promet pas) ni sur un délai que la
grille ne rend pas. **Et aucun lien vers Signaler** (A4) : il ouvre une issue GitHub
publique, quelqu'un y citerait sa commande ; un contact commande attend le réel.

### Le prix pendant la construction (1.1-f)

**« À partir de 46 € livré » dans le pied du livre et des planches** (`ChoixImpression.tsx::PrixLivre`),
pour `2 × planches` pages relevées au minimum du produit, lu dans une table que publie un Worker
à part, `booklibre-tarifs` (dépôt du relais, `wrangler.tarifs.toml`), rempli par cron quotidien :
un devis par nombre pair de pages, parce que Cloudprinter change de site en chemin (mesure du
20/10). **L'app lit une case et ne recalcule rien** (`impression.ts::prixPour`). Rien sans table,
sans pays livré, pour un format sans produit, au-delà de 200 pages ou d'un instantané de plus de
sept jours (`core::tarifs`, et le Worker le refuse aussi) : jamais un chiffre en dur.

**L'appel ne part qu'après « Par Booklibre »** (revue 1.1-c-f, C59) : la question « Comment
l'imprimer ? » (`QuestionAccueil`, sur l'accueil, puis les Préférences) est rangée dans
`booklibre.impression` sur le modèle de `maj.ts`, et `impression.ts::appelPermis` décide. Une
lecture par ouverture, en mémoire. « Moi-même » oublie la table. Le pays vient de la table
(noms par `Intl.DisplayNames`), « Un autre pays » dit « pas encore livré » et continue ; il ne
part jamais. **Jamais dans la version App Store** : `tarifs_offerts` et `tarifs_lire` y sont
coupés par `cfg`, le front ne pose pas la question, `mas.sh` refuse un binaire qui porte
`booklibre-tarifs` ou `/v1/prices`. **L'adresse est compilée comme celle du relais**
(`tarifs::url_pour`) : le sandbox en debug ou avec `BOOKLIBRE_RELAIS_SANDBOX=1`, sinon
`BOOKLIBRE_TARIFS_REEL` (hôte seul, `reel_valide`), posé par `release.yml` depuis la variable du
dépôt du même nom, seulement si elle l'est. Sans adresse, ni question ni prix. Un GET nu par
`relais::Transport`, sans bearer ni en-tête propre. Au harnais, `/__dev/relais/tarifs` rend une
table fixe.

### Le livre en volume et son fond (A4)

**`cover.fond`, un `#rrggbb` additif comme `album.police`, sans montée de schéma** : une
version plus ancienne l'ignore et le perd à l'enregistrement, la couverture retombe en
blanc. Il se lit par `Cover::fond_rgb` et rien d'autre ; une valeur hors grammaire vaut
« pas de fond », se signale au journal (à l'ouverture dans `load_album`, au rendu) et
n'empêche ni l'ouverture ni l'export. **L'aplat couvre la feuille entière** — fond perdu,
rempli, mors et dos compris, une seule opération en tête du flux, arrondie au centième de
point par excès — sur la feuille à plat comme sur les feuillets d'un fournisseur à un
fichier. **Sans fond, le PDF de couverture est celui d'avant à l'octet**
(`sans_fond_la_feuille_est_celle_d_avant_a_l_octet`, empreinte relevée sur `main`). Le
texte posé à même la feuille (titre sans photo, dos, quatrième) prend
`couleur::encre_lisible` : l'encre du livre tant qu'elle tient 4,5:1 en luminance WCAG,
sinon la plus contrastée d'elle et du blanc papier ; le texte sur la photo garde le blanc
et son ombre dure. `couleur.ts::encreSurFond` en est le miroir, `PAPIER` relu dans
`cover.rs` par le test. Mesures : `docs/mesures/2026-10-18-couleur-couverture.json`.

**`Livre3D.tsx` est en CSS 3D, sans dépendance** : six faces autour d'un centre, cotes de
`volume.ts::cotesLivre` (format et `fiche.dos_mm` à une seule échelle), avant =
`MiniCouverture`, dos et arrière à l'aplat du fond avec l'encre de `encreSurFond`, bloc de
pages blanc cassé rayé. Glisser (souris, trackpad, balayage horizontal à deux doigts) et
flèches au focus ; relâché, retour au trois-quarts par le chemin court (`repos`). Sous
`prefers-reduced-motion`, ni glisser ni transition : trois vues fixes au clic
(`VUES_FIXES`). `role="img"`, nom = format, pages, fond. Le titre de la vignette sur la
photo est un objet imprimé : blanc papier et ombre dure quel que soit le thème. Le dos se
lit de bas en haut, comme le PDF — l'éditeur de couverture le montrait de haut en bas
jusqu'à A4.

**`PaletteFond.tsx`**, sous le livre dans Envoi et dans l'éditeur de couverture (avec un
petit `Livre3D`) : blanc papier (`null`), crème `#f3ead8`, noir `#1a1a1a`, puis jusqu'à cinq
teintes de la photo (`fond.ts::teintesDe` : histogramme 4 bits par canal, centres
déterministes — la case la plus lourde puis la plus éloignée —, Lloyd pondéré, saturation
HSL plafonnée à `SATURATION_MAX`), puis « Autre… » qui ouvre le sélecteur natif, validé à
`change`. Un choix est un pas d'annulation (`edits.ts::setFond`, `null` retire le champ) ;
dans Envoi il s'enregistre aussi (`appliquerDepuisEnvoi`), le dossier préparé devenant
périmé par l'empreinte. Au harnais, `POST /__dev/couverture?profil=` rend l'aperçu de
couverture par `--cover --apercu` (caché), que `renderCoverPreview` appelle hors Tauri.

### Le fond de page (F-s1)

**`Spread::fond_gauche` et `fond_droite`, deux `#rrggbb` additifs, sans montée de schéma**
(même politique que `cover.fond` : une version plus ancienne les ignore et les perd à
l'enregistrement). « Les deux d'un seul geste » pose les deux champs ; aucune valeur
« planche entière » n'existe dans le fichier. Une lecture, `Spread::fond_rgb(Cote)`, qui
partage `fond_lu` avec `Cover::fond_rgb` ; une valeur hors grammaire vaut « pas de fond »,
se signale au journal (`signaler_fonds` à l'ouverture, `fond_rgb` au rendu) et ne ferme
rien. Un côté qui n'existe pas à l'impression (la gauche de la première planche en pages
simples) est ignoré sans erreur.

**`pdf::Fonds`, une seule porte pour l'aplat et pour l'encre.** Une opération de
remplissage par page qui a un fond, **en tête du flux**, avant le gabarit et les objets
libres (`dessiner` est commun aux planches doubles et aux pages simples). Aux bords
extérieurs elle est arrondie au centième de point **par excès** comme celle de la
couverture ; **au pli, au plus proche et à dix-millième de point, le même nombre des deux
côtés** : ni recouvrement ni fente, et l'aplat s'arrête au pli. En pages simples le pli est
rejeté à un bord de la feuille (`Fonds::page`), l'aplat de la page unique couvre toute sa
feuille, fond perdu du pli compris quand l'imposition en donne un. La page blanche qui clôt
le bloc n'a pas de fond. **Sans fond, `Fonds` n'écrit rien et rend l'encre qu'on lui donne** :
l'album sans fond rend le PDF de `main` à l'octet (banc 214 821 o, relevé sur `main`
avant F-s1 ; `sans_fond_de_page_le_pdf_est_celui_d_avant_a_l_octet` tient les flux de
trois planches).

**Les encres par défaut suivent le fond de leur page** (`Fonds::encre`, l'abscisse du centre
de l'objet dit la page) : légendes et titres de chapitre, pages de texte, bloc libre ou
ornement sans couleur passent par `couleur::encre_lisible` (`cover::PAPER`, devenu
`pub(crate)`). **Une couleur choisie ne passe jamais là**, même illisible : c'est le
prévol qui s'en inquiète. `couleur.ts::encreLisible` en est le miroir (`encreSurFond` en
est le cas de l'encre du livre) ; `scene.ts` l'applique aux blocs et ornements, les deux
rendus l'appliquent aux légendes et aux pages de texte.

**Prévol : `legende_peu_contrastee`**, une ligne par planche, avertissement jamais bloquant
(un compteur compte, détaille, ne décide pas) : un texte dont l'encre effective tombe sous
4,5:1 sur le fond de sa page. Ne mesure **que les pages qui ont un fond** ; exclut le bloc
libre qui recouvre une photo (texte sur photo : blanc et ombre) ; le texte d'une page de
texte, d'une légende ou d'un bloc compte. Code et phrases dans `PHRASES`, destination
`planche` dans `envoi.ts`, phrases simples dans `i18n.ts`.

**La scène porte le fond** (`Scene::fond_gauche`/`fond_droite`, `#rrggbb` en minuscules,
lu, absents sans fond : les anciennes fixtures n'ont pas bougé) ; `scene.ts` en est le
miroir (`fondGauche`, `fondA`, `encreDePage`), `parity.ts` compare les deux, et la
planche 2, 3 et 7 de `scene.album.json` en portent (majuscules, valeur illisible).
**Écran** : `.fond-de-page` sous les objets du DOM, le canvas repeint l'aplat sur son
papier ; `edits.ts::setFondDePage(album, planche, "gauche" | "droite" | "les-deux",
couleur | null)` en est le geste.

**L'éditeur (F-s2)** : `FondDePage.tsx`, section « Fond de la page » du panneau `Proprietes`
(avant la photo choisie). Un sélecteur de cible (radios : gauche, droite, les deux), la
palette de la couverture, puis « Appliquer à toutes les pages » (grisé sans couleur posée sur
la cible) et « Retirer de toutes les pages » (grisé sans aucun fond). `PaletteFond.tsx` a
été scindé : `PalettePastilles` est le cœur (src des teintes, `pose` = couleur, `null` papier,
`undefined` indéterminée quand les deux pages diffèrent : rien de pressé), `PaletteFond`
n'en est que l'habillage de la couverture. `fondPage.ts` : `photoDeLaPage` (teintes de la
plus grande case de la page, à défaut de la planche, à défaut aucune), `cotesOfferts` (la
première planche en pages simples n'offre que sa droite, `Proprietes` reçoit `reliure`),
`fondDeLaCible`. `edits.ts::setFondDeToutesLesPages` boucle sur `setFondDePage("les-deux")` :
un seul pas, la couverture exclue. Chaque pastille se nomme par `nomDuFond`. Aucun appel
Tauri : la démo web l'a telle quelle. Le choix natif « Autre… » ne pose son pas qu'à `change`.
Pas de test de clic (ni jsdom ni testing-library dans le dépôt) : les gestes sont des
fonctions pures testées, le composant l'est en rendu statique. **Preuves au papier** : `scripts/fond-de-page.py`
(`check.sh`, bloc `pdf-png`) lit le raster — aplat, fond perdu, pli, encre claire sur
noir, mutant sans fond — et passe le fichier à veraPDF PDF/A-2b (sauté et annoncé si
absent) ; le prévol Cloudprinter ne gagne aucun défaut à cause du fond.

### Le thème (T-s1)

**Un thème est un fichier de données, et poser un thème copie.** `core::theme`,
`assets/themes/<id>.toml` (un par thème, `LISEZMOI.md` en tient le format), compilés par
`include_str!` dans `theme::FICHIERS` comme le pack d'ornements, **refusés à la fabrication** :
le test `les_themes_livres_sont_conformes_et_tous_compiles` lit le dossier, refuse un `.toml` hors
de `FICHIERS` et la lecture de chacun nomme **le fichier, le champ et la raison** (`RefusTheme`).
Même TOML lu à la main que `pack.toml`, avec les listes `["a", "b"]` en plus. Identifiant = nom de
fichier, `[a-z0-9-]+`. Champs, tous facultatifs sauf `nom.fr` et `nom.en` : `police.texte` et
`police.titres` (un **nom de famille**, jamais un fichier), `couverture.fond`, `pages.fonds`
(1 à 6 `#rrggbb` minuscules) avec `pages.regle` (`uni`, `alterne`, `aucun`), `legendes`
(`date`, `lieu`, `date-lieu`, `rien`), `densite`, `ornements` (validés contre le pack) et
`stickers` (en forme au chargement ; qu'ils existent dans le pack exposé, un test le tient). **Marges et style de légende n'y sont pas** : l'album n'a
pas de champ pour eux. Les cinq thèmes réels sont dans le dossier (T-s3, section suivante) ; les tests portent
en plus deux thèmes d'essai et douze fichiers mal formés.

**`appliquer_theme(album, theme, faces)` et `retirer_theme(album, theme, faces)` sont pures**
(`theme.ts` en est le miroir, tenu par `theme.fixture.json` que le moteur écrit :
`BOOKLIBRE_REGENERER=1 cargo test -p booklibre-core --lib theme::tests::la_fixture`). Poser écrit
dans `police`, `police_titres`, `cover.fond` (une `Cover` par défaut est créée au besoin, son titre
retombe sur celui de l'album), `fond_gauche/droite` de chaque planche, `legendes` (seul le
*contenu*, forme de date, langue et météo restent ceux de l'album ; un album sans réglage prend les
défauts du moteur : `jour`, `fr`), `densite`, et note **`album.theme`, le nom seulement**. Les
planches `edited` **ou** `locked` gardent leurs fonds. `uni` pose la première couleur partout,
`alterne` la couleur `i % n` à la planche `i` (les deux pages ensemble), `aucun` ne touche aucun fond,
ni à la pose ni au retrait. **Une face n'est pas une donnée** : c'est un fichier copié à côté
d'`album.json`, donc `faces` (`Faces { texte, titres }`) entre déjà résolue, et
`theme::poser_polices(dir, theme, installees)` est l'unique effet de bord (famille trouvée parmi
les faces installées, embarquable, ni grasse ni italique ; texte → `police.ttf|otf`, titres →
`objet-*`). Une famille introuvable laisse la face à `None` : le champ n'est ni posé ni retiré.

**Retirer a une seule règle : la comparaison de valeur.** Un champ dont la valeur actuelle est
égale à celle que le thème poserait retourne à son absence ; une valeur différente reste.
`edited` n'y entre pas. Trois conséquences voulues, chacune figée par un test : retirer rend
**l'absence, pas la valeur d'avant** (aller-retour exact pour un album dont ces champs étaient
vides) ; **une planche qui avait déjà, avant le thème, exactement la couleur du thème la perd au
retrait** ; une planche prise en main après la pose et qui porte encore la couleur du thème la
perd aussi. Changer de thème est retirer puis poser. **Poser ne recompose pas** : `densite` est
posée et la prochaine composition la lira ; `legendes` pose le réglage et pas les mots sous les
photos (`legende::poser_mentions`, que l'appelant lance). Les fonds posés sur une planche non
épinglée disparaissent à une recomposition, qui reconstruit ces planches (**traité par T-s2** : la
composition les repose, voir plus bas).

**`album.police_titres`, additif** (`Option<Police>`, fichier `objet-*`), lu par la légende de
chapitre (`pdf.rs`), le titre de couverture et celui du dos (`cover.rs`) par `Ecrivain::ressource`
comme la face d'un bloc ; absent, introuvable ou hors grammaire, la face du livre, et le PDF est
celui d'avant à l'octet (banc `banc_octets_d_un_album_sans_objet_libre` : 214 821 o, comparé à
`main`). Le sous-titre, la garde, le colophon et les pages de texte restent dans la face du livre.
`BuildOptions` le porte avec `theme` (une recomposition détruit tout champ qu'elle ne porte pas) et
`elaguer_polices_objet` le nomme. **`album.theme` est additif, sans montée de schéma, et le rendu
ne le lit jamais** (test : mêmes octets avec et sans le nom) : un album à thème s'ouvre,
s'enregistre et s'exporte dans un build qui ne connaît pas les thèmes.

**Les thèmes arrivent à l'app comme le pack d'ornements** : `--dump-themes`, commande Tauri
`themes`, `/__dev/themes` (et `demo-enregistrer.py` l'enregistre pour la démo web), `bridge.ts::chargeThemes`,
`theme.ts::themes()`. **Rien n'attend plus T-s2** (section « Le thème dans l'app » plus bas) :
sélecteur, face des titres à l'écran, `caractere_absent`, langue du réglage `legendes`, résolution
des polices par une commande Tauri sont faits.

### Les thèmes de départ (T-s3)

**Cinq thèmes, six faces dans le binaire.** `assets/themes/{mariage,anniversaire,vacances,naissance,famille}.toml`
(inscrits dans `FICHIERS` ; leur champ `stickers` est rempli par S-s3, voir « Le pack de stickers »). Palette de pages **très pâle**
(luminance > 0,8, 4,5:1 contre `pdf::TEXT_INK`) et titre de couverture lisible
(`encre_lisible`) : un test par thème. **Vacances reste en `equilibree`** : `dense` n'est pas
offerte (`Densite::offertes`), le `.toml` le dit en commentaire.

**`theme::FACES_EMBARQUEES`** : six instances statiques OFL 1.1 (`assets/polices-themes/`, licences et
`LISEZMOI.md` à côté, `scripts/instancier-polices.py` pour les retirer à l'identique), `include_bytes!`,
par **nom de famille** (celui que les `.toml` citent, écrit une fois). **`poser_polices` les cherche
avant les faces installées**, sans filtre gras/italique (Cormorant SemiBold et Caveat Bold se disent
grasses) ; le filtre reste pour les installées. Une machine sans aucune face résout les cinq thèmes
(test) : c'est D5, le même album à thème rend le même PDF partout. `build::poser_police_depuis` et
`poser_police_objet_depuis` (octets en mémoire) en sont le chemin. À l'écran, la propriété est la même
par `theme_faces` (T-s2) ; un navigateur (dev, démo) les reçoit du site, voir plus bas.

**Empreintes figées** (`pdf::tests::EMPREINTES_THEMES`) : SHA-256 du PDF d'essai de chaque thème, **hors
`/Info`, XMP et `/ID`** (heure, fuseau et version du producteur, seuls champs qui ne sont pas fonction de
l'album) ; chaque objet, dictionnaire puis flux décompressé. Lancé par la CI sur les trois OS. Une
empreinte qui bouge : relire, puis `BOOKLIBRE_AFFICHER=1 cargo test -p booklibre-core --lib
les_themes_de_depart_rendent_le_meme_pdf_partout -- --nocapture`. Mutation tenue par un test (un point
de bleu dans un fond, la face des titres, celle du texte changent l'empreinte). **PDF/A-2b** :
`chaque_album_a_theme_passe_pdf_a_2b` lance veraPDF sur les cinq (sauté et annoncé sans veraPDF, comme
`fond-de-page.py`). Poids : `docs/mesures/2026-11-29-les-themes.json` (`banc_poids_des_themes`) ; l'album
sans thème reste à 214 821 o (banc `banc_octets_d_un_album_sans_objet_libre`). Le test des thèmes livrés
nomme le `.toml` non inscrit et compare les fichiers en valeurs (CRLF de Windows).

### Le thème dans l'app (T-s2)

**Un choix, deux endroits, un pas d'annulation.** `ThemeChoix.tsx` est un groupe de radios natifs
(« Sans thème » d'abord, puis les cinq thèmes de `themes()`, noms FR/EN) : flèches, état et nom
accessible viennent du navigateur. La création le pose avant « Dates et lieux » (`theme: null` par
défaut) ; le panneau **« Thème et police »** (`PoliceView`, intitulé `bar.format`) en tête, section « Thème » — **sur tout album, ancien ou neuf** (voir « Les retours d'Alexis, première passe »).
`App::changerLeTheme` → `theme.ts::changerDeTheme(album, ancien, nouveau, langue)` (pure, testée :
égale `retirerTheme` puis `appliquerTheme`, aller-retour A → B → A exact, valeurs de la main gardées,
un `apply` donc un ⌘Z). Les mots sous les photos sont lus (`mentionsPhotos`) **avant** l'`apply`, pour
rester un seul pas ; des légendes que le thème fait naître parlent la langue de l'interface (le miroir
du moteur prend `fr`). Une densité nouvelle est **dite** (`theme.densite`), jamais recomposée.
**Les faces** : `theme_faces(id, ecrire)`. Le thème qu'on **pose** est écrit à côté d'`album.json`
(`poser_polices`, l'effet de bord unique) ; celui qu'on **retire** n'est que **décrit**
(`theme::decrire_polices`, mêmes fiches, disque intact : l'écrire écraserait `police.ttf`, peut-être
choisie par la personne). `theme_face_octets(id, titres)` rend les octets embarqués **sans rien
écrire**, pour les aperçus (`themeApercu.ts`, familles internes `booklibre-theme-<id>-…`).
**Dans un navigateur** (dev et démo) : `vite.config.ts::facesDesThemes` sert `fonts/themes/` depuis
`booklibre-core/assets/polices-themes/` (lien de build, aucune copie ; le build démo les emporte, pas
l'app Tauri) ; `themeWeb.ts` en fait les `Faces` (fichiers `police-<nom>.ttf`, `objet-<nom>.ttf`, jamais
écrits), tenu au dossier et aux `.toml` par `themeWeb.test.ts`.
**Aperçu sur les vraies photos** : `ApercuTheme` dessine le candidat (le `changerDeTheme` du choix) avec
`sceneOf` + `SceneCanvas` (la planche, dans la face des titres et du texte du thème) et une
**vignette DOM** de couverture (la couverture n'a pas de scène). À la création, sans album,
`ApercuThemeCreation` prend les miniatures du dossier (celles de `survol`) : couverture et deux cases sur
le fond du thème ; la planche composée se voit dès la composition, dans le panneau.
**La face des titres à l'écran** : `album.police_titres` entre dans `fichiersObjet` d'`App` (un fichier
`objet-*` chargé comme celle d'un bloc), `sceneOf(spread, g, mesure, familleTitres)` mesure la légende
de chapitre dedans et la nomme (`role.famille`), les deux rendus la posent, `CoverView` aussi (titre
et dos, pas le sous-titre). Côté moteur, `Scene::of_avec_titres` (`of_avec` y délègue, 13 appelants
intacts), `PdfWriter::scene_de` résout la face avant de mesurer, et `audit::compteurs_avec_titres`
compte `caractere_absent` du titre de couverture et des titres de chapitre **dans cette face**. La
parité écran/PDF est tenue pareil des deux côtés (une mesure double dans la face des titres double
l'encre de la légende de chapitre, rien d'autre ne bouge) : `scene.rs` et `scene.test.ts`.
**La recomposition ne laisse plus un album à thème aux pages blanches** : `build.rs::compose_une` pose
`theme::reposer_fonds` (pure, mêmes règles `uni`/`alterne`/`aucun` qu'`appliquer_theme`, planches
`pinned()` exceptées) quand `opts.theme` nomme un thème de ce build, et le fond de couverture d'une
couverture fabriquée là ; un nom inconnu ne fait rien, le rendu ne lit toujours jamais `album.theme`.
La création passe par `theme::pour_la_creation` (densité, légendes dans la langue de l'interface, `rien`
= plus de réglage et pas de défaut de voyage) puis `BuildOptions` : tout est posé **avant** la
première composition.
**⌘Z d'un changement de thème, sans PDF faux** (deux couches, la grammaire de `police.fichier` n'a pas
bougé : un album à thème s'exporte toujours dans un build d'avant). Le fichier du texte est unique
(`police.ttf`), la fiche revient par l'historique et le fichier non : **1. le filet** : `font::face_album_fiche`
juge `police.ttf|otf` contre le `postscript` de la fiche (rendu `PdfWriter`, audit, `police_absents`, quatrième
du prévol) ; un désaccord ne s'utilise pas en silence, la face du projet sort avec `REFUS_DESACCORD`, le rendu
**refuse** (`verifier_la_face`, dans `add_spread` et `save`) et le prévol d'un dossier pose un défaut
**bloquant** `police_desaccord` (phrases FR/EN, destination `ici`). Une fiche muette (`postscript` vide) ou un
fichier absent (`fichier_absent`, repli dit à l'écran) ne sont pas un désaccord. **2. la réparation** :
`poser_police_depuis` garde, avant d'écraser, une copie de l'ancien fichier **et** de la nouvelle face, nommée par
son contenu (`police-<sha12>.ttf|otf`, `font::garder_une_copie` ; ni `face_album` ni l'élagage des `objet-*` ne les
voient, elles restent) ; `font::reparer_la_face` remet la copie qui porte la face de la fiche (tmp + renommage).
Elle tourne dans `enregistrer` (autosave, donc avant tout export), à l'ouverture (`ouvrir`) et par la commande
`reparer_police`, appelée par l'effet d'`App` qui recharge la face avant de lire ses octets (⌘Z, ⌘⇧Z). Re-choisir
le thème courant repose ses faces quand la fiche annonce encore la sienne (jamais par-dessus une police choisie
depuis). Poser un thème est **tout ou rien** : `theme::poser_polices_atomique` écrit dans un dossier temporaire
puis renomme. Test : `un_desaccord_de_face_est_signale_refuse_puis_repare_dans_les_deux_sens` (thème X → Y → ⌘Z
sort en X, ⌘⇧Z en Y ; l'accord ne change rien). Les copies inutilisées ne sont pas élaguées (de l'ordre de
l'octet par face, 0,1 à 0,8 Mo chacune) : un élagage à la sauvegarde est une suite possible.
La liste des caractères absents à l'écran (`police_absents`) ne lit toujours que la face du livre.
Dans un navigateur le bouton « Thème et police » de la barre latérale et celui de la barre du haut s'ouvrent dès que des thèmes sont chargés (le
panneau n'y sert que par eux) ; l'application, elle, l'ouvre toujours.

### La quatrième (1.2-d)

**Trois champs additifs sur `Cover`, sans montée de schéma, comme `fond`** :
`back_photo` (`PhotoQuatrieme { photo: Slot, position, taille }`, `haut`/`centre`/`bas`
× `petite`/`moyenne`/`grande`), `back_police` (une face `objet-*`, posée par
`poser_police_objet`, comptée par `elaguer_polices_objet`, `police_absents` et
`caractere_absent`), `back_taille_pt` (absente : `BACK_TEXT_PT_AT_210 × w/210`, bornée à
[6, 48]). **Une seule mise en page, `cover::quatrieme`** : le cadre carré dans la boîte
intérieure (`TITLE_INSET`), la bande que le texte prend (sous la photo, au-dessus si elle
est en bas, une interligne à l'écart), les lignes par `scene::replier` dans la face de la
quatrième (`Ecrivain::largeur_mm_dans`), et `coupees` : **plus aucune ligne jetée en
silence**, le prévol les compte. Sans les trois champs, la feuille est celle d'avant à
l'octet (`EMPREINTE_SANS_FOND`). `quatrieme.ts` en est le port, sous parité par
`quatrieme_samples` ; `QuatriemeView.tsx` dessine les lignes du port dans un SVG au repère
du panneau, **à la taille d'impression** (règle des blocs libres), et le champ s'ouvre au
clic, à la même taille par `cqw`. Le prévol gagne `quatrieme_deborde` (bloque : une ligne
sort du panneau, monte sur la photo ou ne s'imprime pas), `quatrieme_zone_sure` (avertit)
et `quatrieme_resolution` (bloque), mesurés par `check_mesure` dans la face que
`prevol()` lit sur le disque ; `check()` mesure dans la face du projet. **L'encre se lit** :
`scripts/couverture-encre.py --avec-mutant`, dans le bloc macOS de `check.sh`.

**Le moteur et la CLI gardent CloudCore et S3.** `core::commande` parle à CloudCore
(`devis`, `commander`, `etat`, `annuler`) derrière le trait `Http`, `Ureq` en vrai
(rustls, 60 s), un faux en test ; `core::depot` pose les deux PDF sur un seau S3 par PUT
présigné (`rusty-s3`, URL en chemin), lisible sept jours, clés d'objet limitées à
`booklibre/<référence>/album-print.pdf` et `album-cover.pdf`. Le moteur reste synchrone,
sans tokio ; les deux crates sont passés à l'audit de licence avant leur première ligne.
Seul `--devis` les appelle depuis la CLI ; le dépôt et la commande ne tournent qu'au banc.
`SECURITY.md` le dit : l'app fait un appel, la vérification de mise à jour, et la CLI
joint `api.cloudprinter.com` avec la clé de qui la lance.

Cinq choses à ne pas défaire. **Le secret ne fuit pas** : `Cle` et `Acces` rendent `***`
en `Debug` et `Display`, sans `Serialize`, la clé n'entre que dans le corps par
`commande::appeler`, et tout texte venu de dehors passe par un masque. **Le mode sandbox
ou réel est déclaré**, CloudCore ne le dit jamais (seul l'état 501 le trahit). **Le devis
et la commande nomment l'article pareil** (`commande::ARTICLE`), et `orders/info` met le
numéro d'état dans `state`, pas dans `state_code`. **Le papier est figé** sur celui du
dossier préparé : `passer` rend `PapierRefuse` avant tout dépôt. **Les objets se
retirent** à 100, 500, 501 ou trente jours (`depot::a_retirer`), et une erreur à
mi-chemin retire ce qui a été posé. Un produit par format (`commande::produit_pour`) :
tous sauf `paysage-28x21`, qui passe par Quick order. Banc : `banc_commande_sandbox`
(`#[ignore]`, `CLOUDPRINTER_SANDBOX_API_KEY` et `R2_*`).

**lopdf est en 0.42** (#41, RUSTSEC-2026-0187) : la seule lecture de PDF en production
est celle du prévol, sur des fichiers d'un dossier qui se partage, et un débordement de
pile n'est pas une erreur qu'on rattrape.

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

## La scène, source unique de ce que porte une planche

`Scene::of(planche, géométrie)` rend des objets : rectangle, **angle**, profondeur
(l'indice), rang de lecture, rôle codé (`photo`, `photo_caption`, `chapter_caption`,
`text`, `free_text`). L'émetteur, le tirage 300 dpi, le linter, le prévol **et l'écran**
la lisent tous. **Dérivée sauf les objets libres** : tout ce qu'un gabarit produit se
reconstruit de `album.json`, et les objets libres, que rien ne peut produire, y sont
stockés. `garde`, `texte` et
`colophon` sont un rôle `Text` aux lignes déjà mises en page. Un texte est placé par sa
ligne de base (`at`) et couvre son encre mesurée (`rect`), deux choses distinctes, et
`caption_box` reste le proxy de placement du dump. **Pour un gabarit-candidat, c'est
toujours `slots_for`** ; pour ce que porte une planche, c'est la scène.

`scene.ts::sceneOf` en est le miroir TypeScript, millimètres, origine en haut à gauche.
**Deux rendus consomment la même scène**, DOM et `SceneCanvas`, derrière `rendu.ts`,
défaut `dom`. Les quatre gestes passent par `scene.ts::hitTest` ; un recadrage en vol se
substitue **dans la scène** (`avecRecadrage`), donc aucun rendu ne sait ce qu'est un
brouillon. **`SceneProxies` pose une boîte focusable par objet**, dans l'ordre de lecture,
nommée depuis le rôle via `i18n.ts`, `pointer-events: none`, clippée au rognage. **Les
deux rendus donnent le même arbre d'accessibilité** (37 objets nommés, listes identiques
sur neuf planches) : ce qu'un rendu peint est du décor, marqué objet par objet, jamais un
`aria-hidden` sur le conteneur, deux champs de saisie y vivent.

**La géométrie a une seule source** (`gabarit.rs`, dump lu par le TS via `geometrie.ts`).
Restent portés et sous parité : fenêtres de recadrage, `coverSheet`, `gardeLayout`, et
l'assemblage de la scène, épinglé objet par objet sur neuf planches × six formats. Seule
l'encre mesurée échappe, faute de fonte sous Vitest, et court la mesure synthétique des
deux côtés. **Les deux fixtures se régénèrent** quand le dump ou la scène change
(`--dump-geometry`, `scripts/fixture-scene.sh`) : leur fraîcheur est un test.

### Les objets libres, et l'angle qu'ils ont apporté

**Le premier champ stocké au-delà d'un gabarit et de ses cases** : `Spread::objets`
(`model.rs`), additif, absent quand vide — **le schéma est monté à 3 en 6.4**, et pas
pour lui : un champ additif ne demande aucune conversion, et 3 n'achète que le refus
(voir « Le schéma, et sa migration étagée »). Un objet porte sa boîte, son angle et son
contenu (`Contenu::Texte` ou `Contenu::Ornement`, le tag étant dans le fichier
depuis le premier objet libre — un ornement n'a donc coûté aucune migration). **Leur ordre est leur profondeur**, et ils passent tous au-dessus de ce que le
gabarit a produit.

**La rotation est en V1** (décision d'Alexis du 04/09, contre la recommandation de la
note ; `plans/2026-08-28-note-decision-vague-6.md` hors dépôt). Elle est donc entrée dans
la géométrie **au premier objet stocké**, pas après : `distance_to_trim` prend l'angle,
`hitTest` aussi, l'émetteur pose une matrice. **Un angle et une origine, jamais une
matrice arbitraire** — tout ce qui mesure un objet doit pouvoir en retrouver les quatre
coins, et une matrice ferait entrer un cisaillement par la même porte.

Quatre choses à ne pas défaire :

- **`corners` rend le rectangle tel quel à l'angle zéro.** Ce n'est pas une optimisation :
  `(x + w/2) − w/2` n'est pas `x` en flottant binaire, et un objet droit doit mesurer
  exactement ce qu'il mesurait avant que l'angle existe. C'est là-dessus que repose
  l'égalité **au bit** de `distance_to_trim` sur les 10 000 cases du balayage de parité.
- **`Td` reste pour le texte droit, `Tm` n'arrive qu'au-dessus de zéro.** Mesuré : un
  album sans objet libre rend le PDF de `main` à l'octet (214 814 octets, banc
  `banc_octets_d_un_album_sans_objet_libre`, à lancer sur les deux arbres).
- **Un bloc revient à la ligne dans sa boîte**, aux mots, dans la face de l'album. Rien
  n'est replié en silence : ce qui dépasse dépasse **en hauteur** (`overflow`), et un mot
  plus large que la boîte est signalé (`trop_large`), jamais coupé — couper un mot est
  une décision sur une langue.
- **`decalage` et `replier` sont écrits une fois** et appelés par l'assembleur, le dump et
  le port. Une ligne que l'émetteur centrerait et qu'un rendu ne centrerait pas est
  précisément la classe de bug que ce module existe pour rendre impossible.

**Ce que la parité peut et ne peut pas dire.** La fixture de scène épingle ce qu'aucune
mesure ne bouge : la boîte, l'angle, l'index, l'alignement, l'ancre. Où les lignes se
coupent dépend de la face, et Vitest n'en a pas — donc c'est `libre_samples` du dump de
géométrie qui tient le repli, l'alignement et les décalages, rejoués des deux côtés sous
la mesure synthétique. **Et dans cette boucle-là, la taille se convertit avec le `PT_MM`
du harnais**, pas avec le 25,4 ÷ 72 du moteur : y verser la conversion exacte fait dériver
les deux côtés d'un millionième (7,9 contre 7,900008, mesuré). En production `scene.ts`
convertit bien avec `album.ts::PT_MM`, qui est celui du moteur.

**Un objet tourné garde son proxy d'accessibilité entier**, tourné avec lui, au lieu
d'être ramené au rognage : rogner un rectangle tourné donnerait un polygone, et ce qui
justifiait le rognage — le fond perdu — ne concerne que ce que les gabarits produisent,
qui est toujours droit.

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
blanc de la famille carnet ; masques, fonds à motif ou à image, cadres fantaisie et toute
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

**Le pack `booklibre`** (`sticker::PACK_LIVRE`, `assets/stickers/booklibre/`) : **107 stickers**, CC0-1.0,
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
valant absent), *sous-ensemble* (le lecteur sur les 107 : chemins seuls, `fill`, 16 Ko, 24 couleurs ;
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

### Les retours d'Alexis, première passe (UX1)

Quatre retours après l'essai de l'app installée depuis `main` (`9c4e5ee`), une PR.

**Le thème sur tout album (cause).** Rien dans le code ne refusait un album sans `album.theme` :
`changerDeTheme(album, null, …)` pose sur un album d'avant les thèmes (test `un album d'avant les thèmes`),
`ThemeChoix` coche « Sans thème » quand le nom manque, la commande n'a pas de garde. **Le défaut était
d'écran** : le choix ne vivait que dans un panneau nommé **« Police »**, ouvert depuis le pied de la barre
latérale ou Fichier → « Police… », et la barre latérale **se replie d'elle-même sous 1180 px**. Rien ne disait
« thème » hors du panneau, et à 900 px l'entrée n'était même pas à l'écran. Désormais : le panneau s'appelle
**« Thème et police »** (barre latérale, menu Fichier, titre du panneau, phrases des défauts), et **la barre du
haut porte un bouton** (`ThemeChoix.tsx::BoutonTheme`, `.bar-theme`) qui dit « Thème : Vacances » ou, sur un album
sans thème, **« Choisir un thème »** ; il est là à toute largeur, sur tout album. Un nom de thème que ce build ne
connaît pas se lit « pas de thème » et ne s'affiche pas. Rien de neuf côté données : un thème posé, c'est
`changerLeTheme`, un `apply`, un ⌘Z, aucune photo déplacée ni gabarit changé (testé et vu au navigateur sur une copie
d'album à `version` ancienne). `police_desaccord` et la réparation des faces n'ont pas bougé.
**Le carnet vient à la composition**, il n'est pas appliqué à l'album existant : `Theme.carnet` est une consigne de
composition que le Composer lit par `album.theme`. L'écran le dit au lieu de le taire : `theme.ts::carnetAVenir`
(le thème demande le carnet et l'album n'y était pas) ajoute une phrase à la ligne d'état, et le panneau montre
`NoteCarnet` (« le carnet vient à la prochaine composition ») avec un bouton **« Recomposer pour l'avoir… »**, qui
ouvre Recomposer. **Ce n'est pas annulable par ⌘Z** (une recomposition repart de zéro, Recomposer le dit) : le
carnet n'est donc proposé que comme geste explicite, jamais appliqué en silence.

**Un piège de clavier trouvé au passage** : l'effet du `keydown` d'`App` ne relisait pas `bascule`. Après avoir
fermé un panneau Thème et police, Recomposer ou Format, le gestionnaire gardait « un panneau est ouvert » et
**avalait toutes les touches** (flèches, ⌘Z au clavier hors coquille Tauri) jusqu'à ce qu'un autre état le
rafraîchisse. `bascule` est dans les dépendances (`app-hooks.test.ts` le tient). Au harnais navigateur, un bouton
focalisé garde ⌘Z pour l'édition de texte : la coquille Tauri le prend par son menu natif, le harnais non.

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

### La couleur du fond au clic droit

**« Couleur du fond… »** ferme le menu d'une page (`EntreeId` `fond`, après un filet) et ouvre `FondAuPointeur.tsx` :
la palette du fond de page (`PalettePastilles`, celle de F-s2) **pour la page cliquée seulement** (gauche ou droite,
jamais « les deux » : ce geste et « toutes les pages » restent dans le panneau de la planche). Un choix est
`setFondDePage` en un `apply`, donc ⌘Z, et le panneau se ferme. La page de gauche de la première planche en pages
simples, collée dans la couverture, refuse avec la phrase `planche.collee.refus` (`fondPage.ts::cotesOfferts`).
**Au clavier** : la touche **Menu** et **Maj+F10** ouvrent le menu de la planche en vue Livre
(`App::menuAuClavier`, écouteur posé une fois, gestionnaire réassigné à chaque rendu) : sur l'objet choisi, sinon sur
la photo choisie, sinon sur la page de droite, au centre de la page ; jamais dans un champ ni sous un panneau
(`[role="dialog"]`, `.decor-panel`). Le menu est déjà au clavier (flèches, Entrée), le panneau prend le focus. **Deux détails de clavier** : `App::surMenu` note
`document.activeElement` à l'ouverture du **menu** (`origineMenu`) et la donne aux panneaux (`origine`), sinon
`PanneauAuPointeur` mémorisait l'entrée de menu déjà démontée et le focus tombait au corps (`retourFocus.ts`) ; le fond
rend le focus après un choix comme après Échap, le décor seulement après Échap. Et **ouvert au clavier**
(`Cible.page.clavier`), « Couleur du fond… » n'a pas de pointeur pour désigner la page : `FondPanneau` propose les
pages offertes (gauche et droite, la gauche seule absente de la première planche en pages simples).

**Déposer sur le bord blanc d'une case carnet, rendu DOM.** Le bord blanc est un `box-shadow`, que le pointeur ne
touche pas : le dépôt tombait sur `.media-box` et rien ne se passait, là où le canvas échangeait (`caseAuPoint` lit
la boîte avec son bord). `scene.ts::depotSurLaPage(scene, x, y, {reserve, glisse})` est la décision commune (la case
dessous, bord compris ; photo de la réserve ou case glissée ; `null` sur le papier nu, une case sur elle-même, un
dépôt illisible), et `SpreadView` l'appelle depuis `onDragOver`/`onDrop` du conteneur de la page, **pour ce qu'une
case n'a pas pris** (`defaultPrevented`), en rendu DOM seulement. La case visée par le bord se surligne
(`survole`). Vu au navigateur sur une case `g_1x1l_1x1l_k5w6` : sans le correctif, pas d'échange ; avec, échange.
Non fait : **commencer** un glisser depuis le bord blanc (la case n'est draggable que par sa fenêtre).

### La case carnet (C-s1)

**Une case carnet est ce qu'un gabarit produit, penché.** Elle ne se stocke pas : elle se lit dans le **nom**
de la disposition, `g_<gauche>_<droite>[_b<mm>]_k<degrés>w<mm>` (`gabarit::Carnet`, `parse_carnet` : angle de 1 à
15, bord de 0 à 20 mm, entiers, tout autre nom est refusé tel quel). `Spec::carnet`, `gabarit::cases` (angle, bord) ;
**`slots`/`slots_for` rendent la fenêtre de la photo**, la case réelle, droite : c'est sur elle que se mesurent le ppi
(prévol, `print`, `qualite`), le recadrage et `trahison`. Les angles alternent (+, −, +… dans l'ordre des cases).
**Ni le catalogue, ni `combinaisons`, ni `RETENUS` n'en portent** (un test) : seule la famille de C-s2 (`RETENUS_CARNET`, voir
plus bas) et un nom écrit à la main y mènent. `gabarit::CARNETS_D_ESSAI` garde trois noms hors vocabulaire pour le dump et la
fixture : les extrêmes de C-s1.

**L'interdit tenu par construction, puis vérifié.** `fenetre_carnet` rend la plus grande fenêtre dont la boîte
tournée, bord compris, tient dans sa cellule ; la cellule est ramenée à la boîte de contenu de sa page (une page
pleine ne saigne pas pour un carnet). Ni fond perdu, ni pli, ni marge, quel que soit le nom du vocabulaire (test sur
quatre mises en page). Le prévol le **revérifie** (`case_carnet`, bloquant, `scene::debord_de_page` : un
`album.json` se répare à la main) sur les seules cases inclinées ou à bord ; les cases droites qui saignent ne sont pas
son affaire. `Object::boite()` (fenêtre grandie du bord) est ce que `closest_to_trim` mesure ; `Role::Photo::bord_mm`
est absent d'une case droite. **Légendes** : sous l'`emprise` (boîte droite qui enferme la boîte tournée), ancre de
la légende de chapitre comprise (`Case::emprise`).

**Un bord trop large est réduit, jamais imprimé hors de la page.** `fenetre_carnet` garde à la fenêtre au moins
`FENETRE_MIN_MM` (1 mm) : le bord s'amincit, et si la cellule est minuscule la case redevient droite et sans bord. Le nom
reste lisible ; le prévol dit la réduction (`case_carnet.vide`, bloquant, en comparant la scène au carnet du nom). Le
dump porte `carnet.angles` et `carnet.bords` **par case**. Les noms n'ont pas d'alias : pas de zéro initial (`k04w5`
refusé). Le repli silencieux d'un nom hors grammaire vers une case droite est antérieur et reste (parking-lot).
Le geste d'écran se ramène dans la case par `scene.ts::versRepereCase`, partagée par le DOM et le canvas.

**PDF** : `q`, la rotation autour du centre de la fenêtre (`poser_rotation`, la même que l'ornement), l'aplat
`1 1 1 rg … re f` du bord, la photo rognée par le `re W n` d'une case droite *dans* la rotation, `Q`. Aucune ombre,
aucune retouche : le bord est un aplat. Droite et sans bord, `draw_image` est appelée comme avant : le banc
`banc_octets_d_un_album_sans_objet_libre` rend 214 821 o, `cmp` contre `main`. PASS PDF/A-2b
(`un_album_a_cases_inclinees_passe_pdf_a_2b`). `scripts/carnet-encre.py` (dans `check.sh`) mesure au raster les quatre
coins de deux cases et leur bord.

**Schéma 6, et pourquoi.** Un build qui ne connaît pas la grammaire lit le nom comme un gabarit inconnu et retombe sur
une seule case marginée : un livre faux en silence. Le 6 est une estampille (5 → 6 ne convertit rien) ; les builds qui
lisent `version` d'abord (depuis S-s1) refusent le fichier par son nom, la 1.3.0 aussi (elle lit `version` après avoir
désérialisé, et le nom passe pour une chaîne). **Éditeur** : `scene.ts` (`carnetsFor`, `emprise`, `boiteExterne`),
dump `templates[nom].carnet = {angles, bords}`, rotation CSS/canvas autour du centre, bord en `box-shadow` / aplat blanc.
**Recadrage** : le geste d'écran est ramené dans le repère de la case par la rotation inverse (`CropPhoto`), le cadre
est droit dans la case ; non essayé à la souris dans la vraie fenêtre.

### La famille carnet (C-s2)

**Une famille de 70 dispositions, générée puis jugée.** `gabarit::carnets_candidats()` énumère par paramètres (204 noms,
ordre stable) : deux pages qui portent des photos (ni vide ni pleine : un carnet ne saigne pas), de une à quatre cases par
page, portrait, carré ou paysage, deux styles (`CARNET_STYLES` : **`k3w5`** doux, **`k5w6`** marqué), de deux à six photos.
`scripts/banc-gabarits.sh` les juge **dans la même passe que les droites** (`RapportBanc::verts_carnet`, `verdicts_carnet`,
un verdict par nom) et ne retient que celles qui passent : assignables sur chacun des trois jeux (la règle des droites),
aucun compteur franchi, et deux refus propres au carnet (`banc::refus_du_carnet`) : **`carnet_reduit`** (le moteur a
aminci le bord ou redressé la case : le nom mentirait) et **`carnet_trop_petit`** (un côté de fenêtre sous
`CARNET_FENETRE_MIN_MM` = 40 mm). Le fond perdu, le pli et la marge sont tenus par construction (`fenetre_carnet`, un test
sur les 204) et revérifiés par le prévol. Verdict du 30/11 : **70 verts** (10 à deux photos, 28 à trois, 32 à quatre),
8 recalés `carnet_trop_petit` (trois cases sur une page à côté d'une seule), 126 sans verdict plein. **Aucune disposition de
six photos n'est verte** : Mauritanie et random n'ont aucune planche de six photos où la substituer, et un verdict vide
n'est pas un vert. La liste collée vit dans `gabarit::RETENUS_CARNET` ; `offerts()` = historique + `RETENUS` +
`RETENUS_CARNET`. **Les verdicts des droites ne bougent pas** : les carnets sont énumérés après elles, et la liste des
droites (`RETENUS`) n'a pas été retouchée (le banc rend aujourd'hui 180 verts droits pour les 186 collés le 19/08 : la
dérive est celle des compositions de référence, pas du carnet).

**Le banc tourne sans les photos.** Il compose depuis les fiches (`--depuis-fiches`) quand `~/Pictures/booklibre-testsets`
est absent, comme `check.sh`, et mesure par le relevé que l'album porte (`banc` ne demande le dossier de photos que sans
relevé). La référence doit être propre sur les huit compteurs que le banc **juge** (`compteurs_juges`), plus sur les
compteurs de structure de chapitre : la proposition resserrée de corse en carré 30 porte un `ouverture_faible`, sans lien
avec un gabarit, et barrait tout le banc.

**Le Composer ne la prend que si le thème la demande.** `Theme::carnet` (champ `carnet = "k5w6"` du `.toml`, un des deux
styles, refusé sinon à la fabrication) est une **consigne de composition**, pas une valeur copiée dans l'album : le Composer
la lit une fois, par `album.theme`, et le rendu ne lit jamais le thème (D4 tient : un album à thème s'exporte dans un build
qui ne les connaît pas). **Vacances (`k5w6`), Anniversaire (`k5w6`) et Famille (`k3w5`)** la demandent : ce sont les trois
thèmes au rythme `equilibree`, de deux à quatre photos par planche. **Mariage et Naissance (`aeree`) non** : une ou deux
photos par double page, un rythme calme que des cases penchées casseraient ; l'utilisateur peut toujours la prendre. **La
proportion** : une planche de deux à quatre photos sur deux (`Composer::dernier_carnet`), jamais deux de suite, jamais une
photo seule, six ni huit (une ouverture à texte d'un voyage de 2 à 4 photos compte comme une planche droite) ; si aucun carnet ne tient les photos (panoramas, visages au bord, ppi), le choix droit d'hier
reste. Mesuré : Japon 12 carnets sur 23 planches éligibles (55 planches à photos), corse 15/30, mauritanie 6/28 (téléphones
en 18,5:9 : peu de cellules carnet), random 14/27, audit à zéro compteur partout. `pick_carnet` est la seule porte (même
règle d'affectation que `pick`, mêmes cases que le PDF) ; **`with_flip` lit `gabarit::spec`** pour le verso d'un carnet.
Sans thème ou sous un thème qui ne la demande pas, la composition est celle de `main` à l'octet : 18 compositions
(3 jeux × 3 formats × 2 rythmes, variantes comprises) comparées au binaire de `main`, `album.json` et `curation.json`
identiques ; le banc `banc_octets_d_un_album_sans_objet_libre` rend toujours 214 821 o, `cmp` identique sous `TZ=UTC` et
`TZ=Europe/Paris`. `EMPREINTES_THEMES` n'a pas bougé (les albums d'essai ne composent pas). **La bascule** (`replacant`) ne
remplace un gabarit que par un carnet si c'était un carnet, et cherche alors d'abord un carnet. CLI : **`--theme <id>`**
compose comme l'écran de création (faces embarquées, rythme, mots sous les photos, fonds) ; `poser_le_theme` ne s'exécute que
sur les deux chemins qui composent (jamais `--dump-fiches`), après ce qui peut échouer sans rien écrire (le relevé lu, l'id
du thème), et **si la composition échoue le dossier retrouve ses faces d'avant** (`theme::instantane_des_polices` /
`restaurer_les_polices`, que les fichiers `police*` et `objet-*`, un illisible étant protégé ; la CLI garde aussi `album.json` et le remet : l'échec peut venir après son écriture) ; sans `--theme`, rien n'est restauré : un échec après l'écriture d'`album.json` laisse le nouvel album en place, et l'ancien survit dans `album.json.bak` ; avec le thème, un fichier de face ou un `album.json` illisible arrête avant toute pose. Les bornes 2 à 4 photos du carnet sont `audit::CARNET_MIN_PHOTOS`/`CARNET_MAX_PHOTOS` (constantes partagées).

**Le sélecteur la nomme, sur n'importe quel album.** `gabarit.ts` lit le suffixe `_k<°>w<mm>` : `Forme.carnet`, la clé de
disposition gagne `|carnet` (« une par page » droite et en carnet sont deux choix), le libellé est « **Carnet : …** » en
français et « **Scrapbook: …** » en anglais (`gabarit.forme.carnet` ; le mot du domaine reste *carnet*). Les deux styles se
replient en une entrée ; le style posé est celui de la planche si elle est déjà un carnet, sinon celui du thème de l'album
(`styleCarnetDe`, `Theme.carnet` côté TS), sinon le doux (`choixOfferts` le prend par défaut : la note ne départage que deux
styles également demandés). **Les droites d'abord** dans chaque groupe, le carnet derrière ; G
et ⇧G lisent la même liste. **Le plafond de 23** porte sur les dispositions droites d'une planche de quatre photos ; la famille
a le sien (au plus six entrées, un test), rangée dans le même groupe par nombre de photos. Les vignettes du sélecteur
montrent les cases droites, pas l'inclinaison. **L'éditeur** : `scene.ts::touche` mesure une case carnet par sa boîte
**avec son bord blanc** (le bord fait partie de la photo que la main voit), et `caseAuPoint` est la seule définition de
« la case sous ce point », partagée par le DOM et le canvas (`caseSous`) ; testée sur une case penchée et encadrée, avec
deux cases qui se recouvrent (la dernière peinte l'emporte). Vu à l'écran (Vite + Chromium headless, copie d'album) :
sélection, recadrage (le geste ramené dans le repère de la case) et échange de deux cases penchées, ⌘Z d'un choix de
carnet. **Parité Rust/TS** : `geometrie.fixture.json` porte les 70 dispositions (+137 Ko), la parité de géométrie les
compare toutes sur six formats, et `scene.album.json` gagne deux planches carnet retenues (`g_1x1l_1x2l_k5w6_verso`,
`g_1x2l_2x1l_k3w5`) sous la parité de scène. **PDF** : `la_famille_carnet_passe_pdf_a_2b` (les 70, veraPDF) ;
`scripts/carnet-encre.py` mesure aussi deux dispositions de la famille au raster.

**Gabarit de repli après retrait d'une photo** : `fallback_template` ne connaît pas le carnet, une planche carnet qui
perd une photo retombe sur un gabarit droit (et la main peut reprendre un carnet au sélecteur). Non fait.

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

### L'éditeur des objets libres (6.2 s2)

**La sélection est un second état, pas une union.** `App` tient `selected` (l'indice de
case) et `objet` (l'indice de l'objet libre), et deux aides-mémoire imposent qu'**au plus
un des deux est posé**. Une case choisie ouvre l'éditeur de recadrage, un objet choisi
celui de transformation : les fondre en une union churnerait trente sites d'appel pour ne
rien gagner. Le papier nu lâche les deux.

**`ObjetLibreCalque` porte le geste, en DOM dans les deux rendus** — le précédent est
celui des pastilles d'une case : une poignée a un curseur, un nom pour VoiceOver et un
état de survol, et un canvas n'a rien de tout ça. Au canvas, la *sélection* passe par
`hitTest` (un objet libre est au-dessus de tout, donc il gagne), le calque prend le relais
ensuite. Le calque ne décide de rien de géométrique : `retenirAuPli` et `horsMarge` vivent
dans `scene.ts`, et le clavier les appelle aussi.

**Le pli bute, la marge avertit.** La butée est une translation, pas un refus — le geste
continue de suivre la main. Pour tailler et tourner, le côté est pris **au début** du
geste, sinon l'objet sauterait d'une page à l'autre en touchant le pli. **Déplacer le relit
à chaque pas** (`scene.ts::coteDuGlisse`, retours du 28/10) : passé le milieu, l'objet
saute sur l'autre page, jamais à cheval ; retenu du côté de départ, un bloc né à gauche ne
gagnait jamais la droite. La page collée reste interdite. Vérifié à l'écran le 05/09 :
bloc tourné à −46° poussé 293 px au-delà, bord droit arrêté au pli au pixel. Un bloc neuf
naît à 26 pt (`OBJET_TAILLE_PT`, le titre de couverture), 12 pt se lisait à peine.

**Un geste ne pose qu'un pas d'annulation** : un brouillon local pendant, une édition à la
fin. Le brouillon entre par la **planche**, pas par la scène — la boîte décide où les
lignes se coupent, donc substituer la boîte après coup montrerait le texte de l'ancienne.
Et c'est la dernière pose gardée dans la ref qui est validée, jamais la prop : un dernier
déplacement et le relâchement peuvent tomber dans la même image.

**Le piège qui a coûté le plus, et qu'il ne faut pas défaire.** Partout ailleurs l'éditeur
dessine le texte **un tiers plus grand** qu'il ne s'imprime, pour la lisibilité. Un bloc
libre est **la seule exception** : sa boîte décide de ses coupures, donc grossir son texte
sans grossir sa boîte montre des coupures que le PDF n'a pas. Mesuré le 05/09 avant
correction : une ligne rendait 331 px dans une boîte de 255. Il se dessine à sa taille
d'impression, **sans plancher de lisibilité non plus** — un plancher est un grossissement
qui ne dit pas son nom. Les deux rendus le font, et le disent au même endroit.

**Le champ de saisie est droit même si le bloc est tourné** : un curseur et une sélection
dans un champ tourné sont le plus faible chemin d'un navigateur, et ce qu'on vient y faire
est taper. Échap referme sans écrire, ⌘⏎ écrit et referme, un retour simple reste un
retour à la ligne.

**`boiteDePage` est lue du dump**, pas recalculée : c'est `pdf.rs::page_box` qui décide
qu'une demi-gouttière reste du côté du pli, et un bloc neuf naît dans cette boîte — donc
jamais à cheval sur le pli, jamais hors marge, par construction. La parité la compare.

`tailler` (redimensionner par un coin) travaille **dans les axes de la boîte** : on ramène
le déplacement par une rotation inverse, on y lit largeur et hauteur, puis on replace le
centre. L'invariant est testé à tous les angles — **le coin opposé ne bouge pas dans le
monde** —, et c'est lui qui empêche la boîte de glisser sous la main pendant qu'on la
retaille.

### Le linter, la reprise et le prévol devant un objet libre (6.4)

**Le linter et le prévol lisent la scène, aucun des deux ne recalcule.** `hors_marge`,
`traverse_le_pli` et `recouvre` vivent dans `scene.rs`, avec le geste de l'éditeur et
l'émetteur ; les deux les appellent. `recouvre` est une séparation d'axes sur les quatre
normales des deux rectangles, et ses axes sont normalisés : à l'angle zéro la projection
d'un coin est sa propre coordonnée, donc le verdict est celui d'un chevauchement droit,
au bit. Une seconde implémentation de la doctrine est exactement ce que ce
module-là existe pour supprimer, et `hors_marge` n'était écrit qu'en TypeScript jusqu'ici
— un seuil dans une seule langue pour une règle que deux lisent. `--reprise`, lui, ne
lit pas la scène mais le fichier : il mesure un écart entre deux `album.json`, et un
objet libre y est un champ, pas un rectangle.

**Trois compteurs de linter, et ils avertissent au lieu de décider.**
`objet_hors_marge` (la boîte entre dans la bande sûre, `CAPTION_SAFE` × marge à
l'intérieur de la coupe), `objet_deborde` (le texte est plus haut que sa boîte,
`overflow`, ou un mot y est plus large, `trop_large` — deux façons de ne pas tenir dans la
boîte qu'on a dessinée, un seul compteur) et `ornement_sur_photo` (la boîte d'un ornement
recouvre une case, `scene::recouvre`, une ligne par ornement quel que soit le nombre de
cases mordues — ce qui se répare est l'ornement). Un objet posé volontairement à fond
perdu est un choix, l'éditeur a déjà averti au moment du geste, et le refus vit au prévol
sur la coupe et le pli.

**Le linter a donc trois régimes et non deux, et `seuil` les porte tous les trois**
(`Counter::seuil: Option<usize>`). Un compteur sans seuil compte, détaille, et ne décide
pas : `passes()` rend vrai, `--audit` ne rougit pas, et le champ est **absent** du rapport
JSON, ce que `check.sh` et `signaler.ts` lisent tous les deux pour ne pas afficher un
« 2 / 0 » qui veut dire rouge. Les dix compteurs du Composer gardent leurs seuils et leur
pouvoir au chiffre près. Nés à `seuil: 0`, les trois compteurs de la main étaient durs en
fait pendant qu'on les décrivait mous — `dur` n'est lu par personne, c'est `seuil` qui
décide —, et la seule sortie disponible aurait été de relever un chiffre pour faire taire
une règle, ce que la session C a justement refusé de faire au prévol. C'est « le pli bute,
la marge avertit » porté au linter.

**Les deux compteurs n'ont pas la même portée, et 6.3 s1 l'a tranché** :
`objet_hors_marge` mesure une boîte, donc il compte tout ce qu'une main a posé, ornement
compris ; `objet_deborde` mesure un texte contre la boîte où on l'a coupé, et un ornement
n'a rien à déborder. Le prévol, lui, mord sur les deux sans distinction. Ce qui rend cela
sûr est `Role::index_libre` : **un seul accesseur** au lieu d'un `match` par appelant, sans
quoi un troisième contenu compilerait pendant qu'il cesserait silencieusement d'être
mesuré.

**Deux bloquants au prévol, et deux seulement** : `objet_coupe`
(`distance_to_trim < 0`) et `objet_pli` (`traverse_le_pli`). La marge reste molle
partout ; ce que la guillotine traverse et ce que la reliure coupe en deux, non.

**`--reprise` gagne la classe `objet_libre`, sans compteur parent.** Poser un objet est
un geste de goût, pas un défaut que le Composer aurait pu attraper — il n'en propose aucun,
donc aucun compteur ne pouvait prévenir la main, comme pour `insertion` et `suppression`.
La détection est une **égalité exacte** sur `Spread::objets`, sans epsilon à la différence
du recadrage : un focal est un nombre que la machine a proposé, un objet libre n'existe
que parce qu'une main l'a posé.

### Le schéma, et sa migration étagée (6.4)

**`SCHEMA` vaut 8** (3 : « ce fichier peut porter des objets libres » ; 4 : la carte, P-s5 ; 5 : le sticker, S-s1 ; 6 : la case carnet, C-s1, voir « La case carnet » ; 7 : l'album portable, voir « L'album portable » ; 8 : la source et les réglages d'une carte, C-s3b, voir « La source et les réglages dans l'album »). **Ce que le 5 n'achète pas** : la 1.3.0 désérialise tout avant de lire `version`, donc devant un album à sticker son erreur est « album.json illisible : unknown variant `sticker` », pas `SchemaTropRecent` ; rien n'est perdu, le fichier n'est pas réécrit. **Depuis S-s1, `migrate_album_folder` lit `version` d'abord** : un schéma futur est refusé par son nom, variante inconnue comprise (test `un_schema_futur_a_variante_inconnue…`), à partir du schéma 6.
**Le 3, qui est celui de cette section, veut dire « ce fichier peut porter des objets libres ».** Rien ne
s'y lit autrement — `objets` et `police` sont additifs, un album de schéma 2 les lit
déjà. La montée achète **une seule chose**, et elle la vaut : `migrate_album_folder`
**refuse** désormais toute version au-dessus de la sienne (`SchemaTropRecent`), au lieu
de laisser serde ouvrir le fichier en jetant ce qu'il ne connaît pas et la première
sauvegarde graver la perte. L'ancien `>= SCHEMA` laissait passer le dessus sans un mot.
C'est le seul échec de migration que les deux appelants ne ravalent pas.

**La migration est étagée, et il le fallait.** Chaque étape connaît la version d'où elle
part : 1 → 2 convertit les `focal` (`focal_du_schema_1`), 2 → 3 estampille et rien
d'autre. Faire tourner le tout pour « toute version sous `SCHEMA` » marchait tant qu'il
n'y avait qu'une étape et devenait un piège à la deuxième — un album de schéma 2 aurait
vu ses `focal` reconvertis, et **une double migration abîme ce qu'une simple réparait**.
Le test qui mord compare le fichier entier, à l'estampille près, avec les vignettes
présentes exprès : sans elles la conversion non étagée n'aurait rien eu à convertir et se
serait tue.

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

## Le serveur MCP (feat/mcp, feat/mcp-v2)

**`crates/booklibre-mcp`, un binaire stdio sur `rmcp`** (SDK officiel, Apache-2.0, audité
avec son arbre avant la première ligne), qui ne dépend que de `booklibre-core` et, pour le vrai rendu,
de `hayro` (Apache-2.0 OR MIT, audité le 15/12 avant la première ligne, voir plus bas). Doc
publique : `docs/mcp.md` (servie aussi en ressource MCP `booklibre://docs/conventions`),
écarts et décisions : `docs/mcp-v2-notes.md`. **52 outils**, un par geste de l'éditeur (plus `view_cover`, `view_album`, `find_photos`), plus
`apply_edits` ; noms et descriptions en anglais. **Aucun réseau** : jamais `ureq`, ni commande,
ni devis, ni aperçu publié, ni Photos.

**L'app est le serveur (I-s1)** : `booklibre-mcp` est une bibliothèque (`lib.rs`, toute la
logique, `servir_stdio(args) -> ExitCode`) plus un petit binaire (`main.rs`, un appel) pour
`cargo install`. L'app en dépend : `src-tauri/src/main.rs` regarde si le premier argument est `--mcp`
(`serveur_mcp::arguments_mcp`) **avant `run()`** et sert alors sur stdio, sans fenêtre, sans
updater, sans marqueur `.booklibre-ouvert` ; elle part dès que stdin se ferme (runtime coupé à
50 ms, Claude Code tue à 300 ms sous Windows). **Aucun second binaire dans le bundle** (un
sidecar ajoutait 16 Mo au DMG, mesure d'I-s0) ; ses dépendances (`rmcp`, `hayro`, `tokio`)
entrent dans le binaire de l'app et dans `NOTICES.md`. La commande **`mcp_chemin_serveur`** rend
`{ commande, args }` = l'exécutable courant et `["--mcp"]`, `None` pour une app transloquée par
macOS (chemin temporaire), **dans toutes les saveurs** depuis I-s4. L'app ne se lance jamais
elle-même en serveur.

**Sous le bac à sable du Store (I-s4)**, l'instance `--mcp` est le même exécutable signé, donc le
même conteneur et les mêmes droits que la fenêtre : **aucun droit de plus, aucun app group**.
Mesuré le 15/12 (sonde signée sous `fr.morain.colophon`, lancée d'un shell avec `HOME` et `TMPDIR`
faux) : le système force `HOME` et `TMPDIR` sur le conteneur, `/Users/Shared` et `~/Documents`
sont refusés, `~/Pictures` passe (droit `assets.pictures`), `kill(pid, 0)` rend EPERM pour un
processus vivant d'un autre et ESRCH pour un mort (`ouvert::pid_vivant` tient). L'app prête au
serveur `booklibre_mcp::BacASable` (`serveur_mcp::bac()`, `main.rs` → `servir_stdio_avec`) :
désigner un album ouvre une fois son `root.bookmark` (`signet::ouvrir`, accès gardé jusqu'à la
fin du processus) ; `export_pdf` et `recompose_album` refusent `photos_unreachable` si le dossier
ne se lit toujours pas ; `compose_album` ne lit qu'un dossier lisible (`~/Pictures`) ou le
`root` d'un album des racines, dont il ouvre le marque-page, sinon `folder_not_opened` (« faites
d'abord un album de ce dossier dans Booklibre ») — le serveur ne demande jamais d'accès, et
pose le marque-page du nouvel album (`signet::poser`). `export_pdf` écrit dans le dossier de
l'album (conteneur). Hors `mas`, `bac()` vaut `None` et rien ne change. **Le socket du pont**
se nomme par `core::lieu_du_pont` : hors bac à sable le lieu d'I-s2 (`booklibre-pont-<uid>`
du dossier temporaire) ; dedans, `<conteneur>/Data/tmp/p/<16 hex>.sock`, 87 octets pour
`alex-pack`, parce que le nom d'I-s2 y ferait 110 octets et que `sun_path` en tient 103 (un
compte de plus de 25 caractères : erreur claire, le pont se passe, le fichier s'écrit app
fermée).
`scripts/serveur-mcp-sonde.py --outils 52 -- <exe> --mcp` parle à l'exécutable comme une IA
(`initialize`, `tools/list`, fermeture de stdin, sortie à 0 sous `--sortie-max` ms) : le gate le
lance sur `target/release/booklibre-app` des trois OS (sous Windows, le sous-système
« windows », tubes hérités), la release sur l'exécutable du bundle.

**Les fichiers** : `ops.rs` (les arguments de chaque geste, l'enum `Op` d'`apply_edits`,
`appliquer` : un `match` qui appelle `booklibre_core::edition`), `outils.rs` (lecture,
composition, export ; rien du protocole), `ecriture.rs` (chemin d'écriture et historique),
`repere.rs` (le repère des outils), `erreur.rs` (codes stables, messages), `en.rs` et
`en_phrases.rs` (le prévol en anglais : table copiée de `moteur.ts`, tenue par un test par code),
`rendu.rs` (le vrai rendu), `racines.rs`, `maquette.rs`, `main.rs` (câblage : chaque outil est une ligne,
`spawn_blocking`). **Une opération a un seul chemin** : un outil d'écriture est une `Op` seule,
`apply_edits` en enchaîne plusieurs en mémoire ; ajouter un geste, c'est une struct d'arguments,
une variante d'`Op`, une branche d'`appliquer` et une ligne dans `main.rs`.

**Le repère des outils** : millimètres, origine **en haut à gauche de la feuille de la
planche** (fond perdu compris), `y` vers le bas, une boîte par son coin haut gauche, angle
antihoraire comme on le voit : c'est l'image de `view_spread`. Le noyau et l'app restent en
repère moteur (origine en bas) ; la conversion est dans `repere.rs`, jamais ailleurs. Planches,
cases et objets se comptent **à partir de 1**, le noyau à partir de 0 : `erreur::indice` et
`erreur::rang` convertissent et refusent, `From<ErreurEdition>` retraduit les messages.

**Les racines** (`racines.rs`) : `--racine` répétable ; sans elle,
`core::maison::dossiers_des_albums()` (DMG et conteneur Store), dont l'identifiant
`IDENTIFIANT_APP` est tenu égal à `tauri.conf.json` par un test de l'app. Tout chemin est
canonisé puis comparé (`starts_with`) ; seul le dossier de photos de `compose_album` est lu
hors racine, jamais écrit. **Un album se désigne par son nom de dossier ou son chemin** ; un nom
qui en désigne deux est refusé (`album_ambiguous`).

**Le chemin d'écriture et l'historique** (`ecriture.rs`) : marqueur, migration, instantané,
puis l'écriture de `enregistrer(…, elaguer = false)` de l'app (face réparée,
`write_album_json`). `.booklibre-mcp/` porte `index.json` (deux piles, annuler et refaire, vingt
chacune) et un `s-<id>.json` par entrée ; une écriture vide la pile de refaire. Un geste qui ne
change rien n'écrit rien. `recompose_album` pose son instantané avant que `recomposer` n'écrive
et le retire s'il échoue. `export_pdf` n'écrit pas `album.json` mais passe le marqueur.

**Le marqueur** `.booklibre-ouvert` (`core::ouvert`, JSON `{pid, depuis, pont?}`, `0600`) : l'app le
pose dans `ouvrir` (`changer_de_marqueur` → `src-tauri/src/pont.rs::poser`, `AppState.marque`), le
passe à l'album suivant, le retire par la commande `fermer_album` (appelée par `closeAlbum`) et à
`RunEvent::Exit`. Un PID mort ne bloque rien, un marqueur illisible bloque.

**Le pont (D6, I-s2) : l'album ouvert s'édite par l'app.** `core::pont` porte le canal, le même
des deux côtés : socket Unix dans `$TMPDIR/booklibre-pont-<uid>/` (`0700`, socket `0600`, uid du
pair vérifié des deux côtés, adresse refusée hors de ce dossier), tube nommé
`\\.\pipe\booklibre-pont-…` sous Windows (liste d'accès `D:P(A;;GA;;;OW)`, clients distants refusés,
première instance exclusive, une instance toujours en attente, le client vérifie que le serveur du
tube est le PID du marqueur). Aucune écoute réseau. Jeton de 256 bits (`getrandom`) dans le
marqueur, comparé en temps constant ; une ligne JSON par sens, une demande par connexion,
64 Mo au plus. L'app ouvre l'écoute avec l'album (`pont::poser`), la ferme avec lui ; chaque
demande passe une à une (`TOUR`) à la fenêtre par l'événement `mcp-demande` (avec `expire`), la
fenêtre répond par `mcp_repondre`. **Le geste est calculé par le serveur**, avec le noyau, sur
l'album que l'app lui donne (`lire`, avec sa révision) ; l'app l'adopte (`poser`) comme un pas de
son historique si la révision n'a pas bougé, sinon `conflit` et le serveur recommence (8 essais,
`ecriture::retoucher_par_l_app`). La révision est l'identité de l'objet album
(`pontIA.ts::revisionDe`, `WeakMap`), l'étiquette « IA : … » aussi (`etiquetteDe`) : `History`
n'a pas changé de forme. `usePontIA.ts` lit et pose dans un `flushSync(setHist(…))` (la dernière
retouche de la main, même non dessinée), répond, puis écrit (`ecrivain.maintenant`) avant la
demande suivante, et émet `mcp-geste {outil, libelle}`. `undo`/`redo` du serveur ne défont que
les pas de l'IA (`last_change_by_hand`), `history` montre ceux des deux, `export_pdf` demande
`enregistrer` d'abord, `recompose_album` est refusé app ouverte. Les lectures passent par l'app,
le disque en repli (`app::lire_courant`). Délais courts (le serveur quitte dès que son entrée se ferme) : 6 s côté fenêtre, 8 s côté serveur
(`BOOKLIBRE_MCP_DELAI_APP_MS` pour les tests), puis `app_not_responding`. Une app sans pont
(ancienne) garde le refus `album_open_in_app` ; l'édition `mas` ouvre le même pont depuis I-s4,
socket nommé par `core::lieu_du_pont` (test `booklibre-core/tests/pont_sous_bac.rs`).
Protocole : `src/pont.fixture.json`, rejoué par `pontIA.test.ts`, parlé par la fausse app de
`booklibre-mcp/tests/pont.rs` (parité de chaque outil d'écriture, app ouverte contre fermée),
que `check.sh` rejoue aussi sur `booklibre-app --mcp` (`BOOKLIBRE_MCP_APP`). `mcp-geste` porte
`pontIA.ts::chargeDuGeste`, que l'onglet IA lit (`ia.ts::lireGeste`) pour passer à « connectée ».

**Les gestes viennent du noyau** (`booklibre-core::edition`, V2-s1/s2), tenus égaux à
`edits.ts` par 580 vecteurs de parité (voir `docs/mcp-v2-notes.md`) ; le serveur y ajoute ses
refus (`change_layout` sans gabarit vide, taille d'objet positive ; une page de texte, vide ou non,
ne reçoit aucune photo : la règle est aussi dans `edits.ts` et le noyau, `estPageDeTexte`) et rend les avertissements (pli, marge, photo dessous, texte qui déborde).
`set_theme` suit `changerDeTheme` et reste hors d'`apply_edits` (il copie des polices).
**`view_spread` rend par défaut le vrai PDF de la planche** (`rendu.rs`) : le noyau écrit un PDF
d'**une seule planche** (`print::render_spread_pdf`, mêmes polices et mêmes fonds que l'export, photos à
150 dpi, 300 pour un `zoom`), `hayro` le rastérise en 1600 px (ou 2000 px sur le long côté d'un zoom,
région en mm, repère haut gauche). PDF et PNG vivent dans `.booklibre-mcp/cache/`, sous l'empreinte de
l'album (`export::empreinte_album`), **purgés à la première édition** : un seul état à la fois. `view_cover`
rend la feuille de couverture à plat (`cover::render_cover_pdf`) ; `export_pdf` et `view_cover` donnent
`cover_ink_percent` et l'avertissement `cover_nearly_blank` sous 5 %. **`mode: "mockup"`** garde
l'ancienne maquette (`maquette.rs` : vignettes au recadrage, textes et objets en blocs numérotés sans
police) ; sans mode ni zoom, un rendu réel impossible (album de fiches, photos absentes) retombe sur elle
en le disant. **Audit de licence de `hayro` (15/12)** : `cargo about generate --fail -m
crates/booklibre-mcp/Cargo.toml` passe, 34 crates neufs (36 versions), tous MIT, Apache-2.0, Zlib ou BSD-3-Clause ;
`NOTICES.md` les porte depuis I-s1, avec `rmcp` (Apache-2.0) et `tokio` : le serveur est dans le
binaire de l'app.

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
(C1-C2). Cinq formats, ceux de `commande::formats_imprimables` (déduite de
`produit_pour`, commande `formats_imprimables`) ; 28 × 21 et la taille libre restent à la
CLI. Plus de rythme : `equilibree` part toujours, C3 rouvre le choix dans Recomposer. À
droite, dès qu'un dossier est choisi : une couverture proposée (`nouvelAlbum.ts::couvertureProposee`,
dite « aperçu », pas celle du Composer), la **visionneuse de format** et trois lignes
(`estimerLivre`, la règle du Composer, « environ »). Tout vient du **survol**
(`core::survol`, commande `survol_dossier`, CLI cachée `--survol`) : le compte de `scan`
et huit **miniatures** lues dans l'en-tête des fichiers, jamais un original, budget
200 ms — 4 ms sur corse, 70 sur mauritanie, mesuré le 18/10. `VisionneuseFormat.tsx`
ne sait rien de l'écran qui l'appelle : une échelle commune à tous les formats
(`visionneuse.ts::BOITE_MM`, une constante, jamais calculée sur la liste offerte), les
cases du moteur (`slotsFor`), une main de 19 cm, la cote ouverte, des aplats sans
vignette, la taille animée en 250 ms.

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
`RecomposerView.tsx`, `recomposer.ts`). Les cinq formats de Nouvel album (le format
d'un album en 28 × 21 ou en taille libre s'y ajoute, coché, « non imprimable par
Booklibre »), la `VisionneuseFormat` garnie des vignettes de l'album, la case « Moins de
photos, plus grandes » (`aeree`), la phrase chiffrée des planches gardées, et le bouton.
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
Planches : vues en onglets (Toutes, À vérifier, Éditées) ; **le glisser et Alt + flèches
n'existent que sur la vue complète** (réordonner entre des voisines qu'on ne voit pas serait
un piège), le clavier marche sur les cellules visibles. « À vérifier » compte ce que les
vignettes décodées ont dit : son nombre peut croître au défilement (« sombre » lit les
pixels). Le menu contextuel porte raccourcis, filets et Supprimer seul en rouge
(`Entree.raccourci|filet|danger`). Pas de zone de dépôt à l'accueil : `dragDropEnabled`
est faux, la zone mentirait.

## Le PDF

**L'export se déclare PDF/X-4 et PDF/A-2b** (`core::pdfx`) : OutputIntent sRGB, XMP,
`/Trapped`, `/ID`, en-tête 1.6. Aucun validateur gratuit ne certifie X-4 : la mesure est
PDF/A-2b (veraPDF) plus cinq tests Rust, le verdict X-4 revient au prévol imprimeur.
**Le PDF est reproductible** : `SOURCE_DATE_EPOCH` honoré, deux exports du même album
sont identiques à l'octet.

**Le texte est écrit en composite** (`/Type0` sous Identity-H, descendant
`/CIDFontType2`, `/CIDToGIDMap /Identity`, plus `/ToUnicode`) : le code du flux **est**
le glyphe, écrit en chaîne hexadécimale, et rien ne dépend plus d'une table d'encodage.
Une légende porte donc **tout ce que la face sait dessiner**, et plus les 224 codes d'un
encodage à un octet. La face entre **entière** : aucun préfixe de sous-ensemble sur son
nom, aucun `/CIDSet` — les deux annonceraient un sous-ensemble qui n'existe pas. Seuls
`/W` et `/ToUnicode` sont restreints aux glyphes **dessinés**, accumulés pendant le
dessin dans `font::Utilises`. Trois conséquences à ne pas défaire : l'accumulateur est
**ordonné** (une carte de hachage rendrait un fichier différent d'un export à l'autre) ;
les objets de police sont **réservés à la construction et écrits à `save()`**, les
glyphes n'étant connus qu'à la dernière planche ; et l'écrivain **descend jusqu'aux
appelants**, `cover.rs` écrivant son flux hors du writer — un accumulateur logé dans le
writer perdrait tout le texte du dos sans que rien le voie.

**Le passe-plat JPEG vérifie le fichier entier avant de le recopier** (`print::jpeg_entier`) :
une marche des segments jusqu'à `FFD9`, en-têtes sautés par leur longueur (la vignette EXIF
a son propre EOI, qui ne compte pas), données de scan sautées au marqueur suivant. Mesuré le
26/09 (`docs/mesures/2026-09-26-le-passe-plat-jpeg.json`) : 1 ms par photo, zéro refus sur
les 572 de corse ; le décodage complet coûtait 29 ms et n'attrapait rien de plus, le
décodeur tolérant une soupe de marqueurs. Piège : un fichier réel du jeu finit par soixante
espaces après son EOI, une recherche en queue de fichier le refusait à tort.

**Trois PDF** : `album.pdf` = aperçu vignettes, jamais imprimé, mais c'est lui que lit
l'aperçu fidèle ; `--print` = 300 dpi, rien ne court-circuite `print_scale` ; `--cover` =
la feuille à plat, une par profil. **Ce qui doit survivre au massicot se mesure depuis la
coupe**, et il n'y a plus qu'une implémentation, `scene::distance_to_trim`.

**Le profil voyage avec les pixels** (couleur-profil-source). Une photo dans un autre espace que
sRGB (Display P3 d'un iPhone, Adobe RGB) entre dans le PDF avec son profil, en `[/ICCBased n]`, au
lieu d'être lue comme du sRGB ; le RIP convertit, rien ne convertit chez nous. **Le profil se lit à
la source** : `icc::du_jpeg` (APP2 recollé dans l'ordre de ses numéros, un segment manquant ou en
double rend `None`), `PngDecoder::icc_profile`, ou l'espace du `CGImage` pour ImageIO
(`heic::Espace::Source`, `open_avec_profil`, `apercu_avec_profil`, `apercu_vignette`). **Ne se
déclare que ce qui n'est pas sRGB** (`icc::a_declarer`) : RVB, v4 au plus, PCS XYZ ou Lab, et des
colorants à plus de `TOLERANCE_SRGB` (0,002) de ceux de l'`ICC_DATA` ; mesuré, tout sRGB des jeux
s'écarte de 0, Generic RGB de 0,032, Display P3 de 0,093. Un sRGB, un fichier sans profil ou un
profil refusé restent `DeviceRGB`, **donc corse et random rendent leurs trois PDF et leurs
vignettes à l'octet** ; mauritanie (188 P3) change, et sa fiche avec. **Un flux par profil
distinct**, dédoublonné sur ses octets (`PdfWriter::profils`), `{N 3, Alternate /DeviceRGB}` ;
deux « Display P3 » aux octets différents (JPEG, ImageIO) font deux flux. **ImageIO ne dessine
jamais en `DeviceRGB`**, qui laisse le sens des nombres à la plate-forme : l'espace de la source
quand il est déclarable, sinon sRGB nommé. La vignette porte le profil en APP2
(`set_icc_profile`), l'écran le lit, et `album.pdf` le reprend de ses octets. L'OutputIntent reste
sRGB, veraPDF PDF/A-2b passe. Mesures : `docs/mesures/2026-11-17-le-profil-voyage.json` (JPEG P3 :
ΔE76 2,51 → 0,75). **Deux angles morts** : pdf.js n'honore `ICCBased` qu'avec `wasmUrl` (qcms), que
`raster.ts` ne passe pas, donc l'aperçu fidèle montre une P3 comme du sRGB ; et une vignette en
cache ne se refait que si la photo change (clé chemin, taille, mtime), donc un album déjà ouvert
garde ses vignettes sRGB de HEIC jusqu'à ce qu'on vide son `.cache`.

### L'imposition, quand l'imprimeur relie page par page

**Le cadre change à l'export, jamais à la composition.** `core::imposition` prend une
scène déjà bâtie et la coupe en deux ; `pdf::geometry` ne bouge pas, `album.json` ne bouge
pas, l'éditeur ne bouge pas, **aucune fiche ne bouge**, et les deux fixtures se régénèrent
à l'octet. C'est cette immobilité qui sert de preuve, et elle est mesurée : le même
`--print` sous un profil qui relie des planches rend le fichier de `main` **à l'octet**,
95 Mo de photographies comprises (`docs/mesures/2026-09-08-les-pages-simples.json`).

Deux choses arrivent à un objet en chemin, et rien d'autre. **Une photo dont la case
atteint le pli** en donne `pli_mm` de plus vers le pli, comme elle en donne déjà sur les
trois autres bords — c'est tout le fond perdu intérieur. **Tout le reste est translaté**
dans le repère de sa page. Ni un texte ni un objet posé à la main ne saigne : le pli est
de la colle, et l'éditeur y bute exprès.

Le fond perdu du pli est le seul endroit où un rectangle change, donc **le prévol mesure la
résolution sur `rect_exporte`** et non sur la case composée : `s = max(w/iw, h/ih)`, donc
élargir la case ne coûte un pixel qu'aux photos dont le recadrage est piloté par la
largeur. Mesuré sur corse-2013 : 4 cases sur 17 perdent du ppi, 5 ppi au pire, aucune ne
franchit le plancher de 250.

**L'imposition est dans `faces`, et `ordre` en est le seul autre lecteur** : p1 = planche 1
recto, p2k = planche k+1 gauche, p2k+1 = sa droite, p2n = blanche. La moitié gauche de la
première planche ne s'imprime pas — c'est la page qui fait face à l'intérieur du plat — et
c'est ce qui met le faux-titre en page un et le colophon en page 95, deux rectos. En
échange, cette moitié doit être vide : le prévol la refuse (`imposition`) au lieu de la
tronquer en silence.

**Sans faux-titre, la page un est blanche (retours du 28/10, défait l'ouverture sur une
photo de 1.1-d).** `BuildOptions::garde` vaut faux par défaut (CLI : `--garde` le rend) ;
une recomposition reporte la garde d'un album qui en a une. Sans elle, `build.rs` pose une
planche `vide` en tête dès que la première porte une photo (`Spread::vide`) : rien juste
derrière la couverture, gauche collée comme droite. `Composer::ouverture_a_droite` et sa
recherche de gabarit sont retirés ; reste de 1.1-d **une bande dont toutes les photos sont
à droite pend à droite** (`caption_anchor_of`). `reserve::cases_vides` saute la planche 0,
et côté app `edits.ts::photoEnPageUne` est posée par `apply` sur l'avant et l'après de
toute édition : aucun chemin (repêcher, coller, glisser, déplacer ou supprimer une planche)
n'ajoute de photo à la page 1 ; ce qu'un album d'avant y porte reste. `rescuePhoto` cherche
à partir de la planche 1.
L'éditeur grise la page collée (`scene.ts::gaucheCollee`, le prédicat du prévol, profil
courant), refuse ce qu'on y lâche en le disant, pose bloc et ornement à droite
(`pageDePose`), et la table grise la même moitié.

**`Bleed::dos` a enfin un sens** : une planche n'a pas de bord au pli, une page simple en a
un, et il ne se lit que par `imposition::pli_mm`.

La sonde est `scripts/pages-simples.py` : elle rend les deux formes du même album, compare
chaque page à la moitié de planche dont elle sort, et **se vérifie mordante** avec
`--mutant`, qui décale l'imposition d'une page. `check.sh` l'appelle en `--avec-mutant`,
qui fait les deux passes sur **un seul rendu**, sur `mauritanie-2019` — le plus léger des
trois jeux, 37 s. Le bloc se saute là où il ne peut rien mesurer : sans photographies il
n'y a pas de tirage 300 dpi, donc jamais en CI ; et il demande `pypdfium2`, que le message
de saut nomme (`python3 -m pip install --user --break-system-packages pypdfium2`). Deux pièges
du raster y sont écrits, tous deux mesurés le 08/09 : pdfium étire la page sur un bitmap
arrondi vers le haut, et deux microns d'écart de coordonnée suffisent à faire glisser un
raster d'une colonne. **`ornement-encre.py` et `apercu-fidele.py` nomment désormais
`--profil lulu`** : ils ont besoin d'un intérieur de planches doubles sans couverture
dedans, et le défaut de la ligne de commande découpe.

`--audit` : quatorze compteurs, 18/18 verts (3 jeux × 6 formats), sur les trois propositions
de chaque jeu. `--reprise` : part des planches corrigées à la main contre
`album.origin.json` ; sous 10 % bon, jusqu'à 30 % à surveiller, au-delà rédhibitoire.
`--prevol --profil <id>` : bloquants et avertissements contre un `PrinterProfile`, et la
fiche que l'imprimeur demande au téléphone. **Bloque ce que la coupe traverse ou que la
reliure sépare** (`format_sans_produit`, `couverture_vide`,
`imposition`, `objet_coupe`, `objet_pli`, `fond_perdu`, `espace`, `pagination`,
`fichier_interieur`, `fichier_couverture`, `fichier_profil`, `fichier_perime`) ; **avertit de ce qu'un fournisseur
préfère** (`zone_sure`, `dos_nu`, un coefficient de dos provisoire) ; **laisse à l'auteur**
la résolution (`resolution`, `couverture_resolution`, 1.1-c). Un seuil réglé pour
faire taire une règle est le défaut que cette frontière existe pour empêcher.

## Pièges connus

**Ce que le moteur rédige reste en français, et l'app l'écrit en anglais depuis des
codes** (`moteur.ts`) : les défauts du prévol portent `phrase` (codes et valeurs déjà
formatées, table `prevol::PHRASES`), un format, un rythme et une proposition leur
identifiant (`VarianteResume.densite` pour « autre-rythme »), et les textes fixes —
notes du rapport, réserves des profils — se reconnaissent à leur français exact.
L'écran français affiche le français du moteur tel quel, aucune copie dans l'app. La
liste est `moteur.codes.json`, tenue fraîche par `codes.rs` (régénérer :
`cargo test -p booklibre-core ecrire_la_liste_des_codes -- --ignored`) ; `moteur.test.ts`
exige une phrase anglaise par code et aucun trou sans valeur, et un mot changé dans une
réserve ou une note rougit jusqu'à ce que l'anglais suive. Un code inconnu rend le
français, jamais un trou. **Une nouvelle règle de prévol = son nom dans `REGLES`, un
code dans `PHRASES`, la phrase dans `moteur.ts`, sa destination dans `envoi.ts` et sa
phrase simple dans `i18n.ts`.** Restent tels quels : ce que la fiche d'une photo cite
(appareil, lieu), qui est de la donnée, et la raison brute d'un PDF illisible. **Vitest tourne sans `navigator`**, langue par défaut
anglaise : un test qui affirme du français pose `setLangue("fr")`. Sous
`pipeline::PETIT_DOSSIER` (25 photos), la curation se limite aux rejets certains. **Et
le filtre parasite ne s'arme que si l'empreinte d'appareil est majoritaire**
(`pipeline::empreinte_est_un_signal`, majorité stricte) : un dossier de scans ou un
Takeout sans sidecars n'a personne d'empreint, la règle y mesurerait l'origine du dossier
et non ses parasites, elle se coupe et le dit (`note:`), le livre suit les dates de fichier.

**Une migration de schéma est étagée, jamais « tout ce qui est sous `SCHEMA` ».** Le
jour où une deuxième étape arrive, la première se remettrait à tourner sur des albums
qu'elle a déjà convertis, et une double conversion abîme ce qu'une simple réparait. Une
étape = une version de départ, et `Migration::slots` ne compte que ce que 1 → 2 a
converti. Voir « Le schéma, et sa migration étagée ».

**`album.origin.json` ne se réécrit jamais**, c'est la référence de `--reprise` :
composer dans un dossier déjà utilisé mesurerait l'album du jour contre une vieille
proposition. `check.sh` efface avant. **Les seuils du linter sont co-réglés avec le
Composer** (250 ppi, écart 1,4, doublons 24 bits dHash / 8 pHash / 180 s, couleur ≤ 20)
dans `audit.rs`, importés par `layout.rs`.

**Les actifs sous licence gardent leur licence à côté** : `booklibre-core/assets/` (OFL,
ICC sRGB, GeoNames **CC-BY, attribution obligatoire**) ; l'écran À propos porte les trois.
Le pack d'ornements a le sien, `assets/ornements/LICENCES.md`, **engendré** par
`ornement::licences_md` et dont la fraîcheur est un test — un inventaire de licences tenu
à la main est faux au premier ajout. À propos le crédite (6.3 s2). **Ce
test compare des contenus, pas des fins de ligne** : git rend un `.md` en CRLF sur
Windows là où le générateur écrit des `\n`, et le gate y accusait l'inventaire d'avoir
vieilli sans qu'un caractère diffère. Le dépôt n'a pas de `.gitattributes`, et en poser
un renormaliserait tous ses fichiers texte pour une seule comparaison ; tout autre
`include_str!` du projet est analysé, jamais comparé, donc aucun n'a ce piège.

**Un album ne s'écrit jamais où un album est** (`lib.rs::dossier_libre`) : composer deux
fois le même dossier pose le second à côté (`-2`, `-3`), jamais par-dessus. L'album déjà
composé se retrouve **par le `root` de son `album.json`** (`album_deja_compose`), jamais par
le hachage du chemin, qui est celui du projet (`export::empreinte`) et non `DefaultHasher`,
instable d'une version de Rust à l'autre. La question « le rouvrir ? » vit dans
`App::createAlbum`, avant tout travail.

**Le serveur de dev écrase le vrai `album.json`** (POST `/__dev/album`) : copies jetables.
**Recharger la page après toute édition de source**, le fast refresh Vite corrompt l'état
React. **Vignettes** : nom non devinable, tout lecteur passe par `thumbs.json` ; sous
1600 px une vignette EST l'original, le badge ppi s'y fie. **Mémoire** : pipeline sur
vignettes, l'original ne s'ouvre qu'au rendu.

**Une fenêtre en arrière-plan ne reçoit aucune trame d'animation** : pdf.js n'y résout
jamais sa promesse et `mesure.ts` n'y pose aucun chiffre, vérifier `document.visibilityState`
avant d'accuser le code. **Une fenêtre sans le focus système ne reçoit aucun événement de
focus** (`hasFocus()` faux, les deux harnais) : `focus()` déplace `activeElement`, mais
`focusin` ne part pas et `:focus` ne matche pas. Tout ce qui touche au clavier ou au
chronomètre se vérifie **au premier plan**, jamais au harnais. **Mais une capture d'écran
force une étape de rendu** : sans capture préalable, `ResizeObserver` n'a jamais livré ses
callbacks, l'échelle de la planche vaut 1 et tout relevé DOM est faussé. Capturer, puis
relever. La cure des fenêtres borgnes : instance Brave dédiée, drapeaux anti-occlusion,
focus émulé CDP, `scripts/mesure-cdp.mjs` et `scripts/mesure-rendu.md` § « La cure ».
**pdf.js** : jamais de lambda dans les dépendances de l'effet de rendu. Et **l'aperçu
fidèle ne s'affichera jamais dans un harnais borgne**, capture d'écran ou pas : la
promesse de rendu de pdf.js ne se résout que sur une trame d'animation, qu'une fenêtre
cachée ne reçoit pas. Tout ce qui lit le PDF à l'écran se vérifie sur l'instance Brave de
la cure — `scripts/feuille-cdp.mjs` en est le second pilote, 31 épreuves sur la page qui
tourne, et il se vérifie mordant en mutant le code, comme un test.

**Une bascule charge la géométrie de sa cible avant de s'appliquer.** `geometrie()`
jette pour un format que personne n'a chargé, et c'est le bon choix — mais aucune
frontière d'erreur ne couvre l'arbre React : la levée démonte tout et il ne reste
**qu'une fenêtre blanche**, sans message ni journal. Le dump du format visé se charge
donc pendant l'aperçu (`chargeGeometrieFormat`, **dans le fond perdu de l'album**, pas
celui de l'écran de création qui vaut zéro et n'a jamais la bonne clé), et
`adopterGeometrie` refuse plutôt que de laisser appliquer un album que personne ne
saurait dessiner. L'ancien dump reste en cache, et c'est ce qui fait tenir ⌘Z sur une
bascule. `geometrie.test.ts` tient les quatre cas.

**Une UX ne se valide jamais au seul harnais navigateur** (`.claude/launch.json`).
**Installer le bundle après chaque push** (TCC pour le pilotage à l'écran), 19 Mo.
**Les artefacts de mise à jour n'existent qu'en release** (`tauri.release.conf.json`).

**Les panneaux passent par `Dialogue.tsx`, et par rien d'autre** (Préférences, À propos,
Stockage, Signaler, Raccourcis, Format, la fiche d'une photo, la confirmation de
commande) : rôle, `aria-modal`,
nom par le titre, focus dedans à l'ouverture et rendu à la fermeture, Tab qui cycle, et
`inert` posé sur tous les frères de l'overlay le temps qu'il vit (un second panneau ne
réveille pas l'éditeur en se fermant : chacun ne retire que ce qu'il a posé). Échap reste
dans la table clavier d'App, où chaque panneau a sa ligne, `bascule` comprise. **La
frontière d'erreur est `Frontiere.tsx`**, montée dans `main.tsx` : elle dit, elle ne
sauve pas — un album dont le rendu vient de lever n'est pas un album à réécrire par-dessus
le fichier qui s'ouvre encore.

**Un canvas casse l'accessibilité par nature** : les proxies DOM sont posés, et
`SceneProxies` doit rester une fonction de la scène. Le jour où il lit le gabarit ou une
chaîne du moteur, il cesse de servir les deux rendus.

**Un nom lu dans un fichier d'album ne devient un chemin que par `confinement`**
(`Racine::new(root).chemin(src)`, `confinement::dans`) : refus de l'absolu, de tout `..`
et, quand le fichier existe, d'un lien qui sort de la racine (canonique contre canonique).
Le chemin rendu est `root.join(src)` à l'octet, la clé du cache de vignettes en dépend.
Un `src` peut porter un sous-dossier (Takeout, dossiers de jours) ; `album.root` lui-même
n'est pas jugé, c'est le dossier que la personne a choisi. L'export refuse en nommant le
chemin, une lecture de métadonnées le tient pour absent. Polices (`font::lire_a_cote`) et
vignettes (`thumb::chemin`) suivent la même règle ; un nom de photo de `voyage.json` est un
nom de fichier ou le voyage est refusé. **Jamais un `root.join(src)` nu.**

**`album.root` est le dossier des photos, la police est à côté d'`album.json`.** Les
confondre donne un album qui marche tant que les deux coïncident et casse au premier
album rangé ailleurs. Et **l'écran ne nomme jamais une police installée** : ça marche
sur la machine qui l'a, donc le défaut ne se voit qu'ailleurs. Le test qui mord est
`font.test.ts`, qui lit la chaîne posée sur le contexte, pas une constante à côté.

**Jamais un octet écrit sur un original**, la retouche vit dans `album.json`. **Jamais
d'échec silencieux à l'export.**
 **Tout ce qui touche le PDF remesure la conformité**
(cinq tests Rust plus veraPDF) dans la vague où c'est écrit.

**Trois manières de mesurer une photo, et deux qui mentent.** `image::image_dimensions`
perd toute photo HEIC : la seule répartition du projet est `heic::dimensions`. Un en-tête
brut n'est pas orienté alors que `Photo::orig` l'est : passer par `heic::oriente`, sans
quoi toute photo couchée se lit paysage. Et `Releve::lire` recompose ses chemins depuis la
racine, donc une fiche relue porte `jeu/photo.jpg` là où un slot porte `photo.jpg` :
la clé est `Releve::src`. Les trois se sont trouvées en confrontant la bascule depuis les
photos et depuis les fiches ; aucune n'aurait été vue autrement, la troisième rendant un
succès parfait sur zéro travail.

## Décisions à ne pas rouvrir, côté code

Tauri 2 et React. GPL-3.0. `album.json` état unique réparable à la main. Le PDF fait foi.
Aucune image ne traverse le pli, **ni aucun objet libre** : le pli est dur, l'éditeur y
bute et le prévol refuse — et c'est ce qui rend la découpe en pages simples possible ; la
marge de sécurité est molle, on avertit et le linter compte.
Un `album.json` d'un schéma inconnu se refuse, jamais ne s'ouvre en perdant des champs.
Heuristiques d'abord, IA jamais
décisionnaire. Jamais de résolution sous 250 ppi **sans que l'auteur l'ait vue et acceptée**
(levé le 19/10, 1.1-c : l'export la nomme, la commande demande la case). Jamais `imazen/heic` (AGPL). Un objet
de scène porte un angle et une origine, **jamais une matrice**.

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


Chaîne de distribution : `NOTICES.md` et `src-tauri/notices.md`, la copie embarquée,
régénérés ensemble par `notices.sh` et identiques (le gate ne les compare pas), CSP réelle, CHANGELOG, README,
modèles d'issue, `check.yml` et `release.yml` (binaires, SHA-256, `latest.json`), updater
branché, `audit.yml` (avis RustSec, hebdomadaire, hors chemin de fusion). **La version vit
à quatre endroits et `scripts/versions.py` est le seul à les comparer** : dans le gate sans
argument, dans `release.yml` avec `--attendue <tag>`, qui refuse aussi un CHANGELOG sans
section `## [<tag>]`, et qui ne construit rien avant un `check.sh` vert. Le gate construit
le bundle Vite et garde le petit dossier (`scripts/petit-dossier.py`, 24/25/30/2 photos
depuis la fiche de corse). Windows ne sort que le MSI (`bundle.targets`), pour une seule
forme d'artefact de mise à jour. **Le DMG est signé Developer ID et notarisé** quand les
cinq secrets Apple sont posés, tous ou aucun (`release.yml` refuse un jeu partiel) :
Tauri signe l'app en runtime durci, la notarise et l'agrafe ; `scripts/signature-macos.sh`
notarise le DMG, que Tauri laisse, puis vérifie au lieu de supposer. **Le runtime durci
refuse la photothèque** à qui ne la déclare pas : sans `entitlements.plist`
(`personal-information.photos-library`), seule une release signée rencontrerait ce refus,
jamais le bundle ad hoc du Mac de dev. Vérifié le 10/10 : un DMG Developer ID notarisé
par Apple, agrafé, accepté par `spctl`, installé, demande la photothèque et en affiche les
albums. La forme du refus sans la clé n'est pas mesurée. `signature-macos.sh verifier`
tourne aussi en local avec un certificat Apple Development.
**La version Mac App Store est une saveur, pas une branche** (MAS-s1) : feature Cargo
`mas` et `VITE_BOOKLIBRE_MAS=1`, construite par `scripts/mas.sh build|pkg|valider|envoyer`
seulement, jamais par la CI ni le DMG. Elle n'enregistre pas l'updater et ne charge pas
`capabilities/maj.json` (`build.rs`), `tauri.appstore.conf.json` retire `plugins.updater`
par fusion (`null`), et `mas.sh` le **prouve sur le binaire** (ni `latest.json` ni la clé).
**Elle commande (C-s1)** : `mas.sh build` compile le relais réel de la release
(`BOOKLIBRE_RELAIS_REEL` de l'environnement, du `.env` de gestion ou de la variable du dépôt)
et refuse de signer pour le Store sans lui ; `BOOKLIBRE_RELAIS_SANDBOX=1 mas.sh build --essai`
branche le sandbox, jamais avec une signature App Store ; le binaire est prouvé porter l'hôte
attendu et pas l'autre. Tarifs et aperçu restent dehors. `src-tauri/src/store.rs` tient que
les commandes de Commander et `relais_attente` n'ont aucun `cfg` de saveur, et que
`PrivacyInfo.xcprivacy` déclare les six types collectés de l'étiquette.
Sous bac à sable, `$HOME` est le conteneur : tout dossier de la personne passe par
`core::maison::vrai_dossier_personnel` (getpwuid), et `~/Library/Fonts` n'est pas listé
(`font::installed_avec`). `album.root` se rouvre par un **marque-page de sécurité**,
`root.bookmark` à côté d'`album.json` (`signet.rs`, `signet.m`), résolu dans `open_album`
avant toute lecture ; sans lui, `dossier_a_revoir` et le bouton qui rechoisit le dossier.
Un dossier déplacé, le marque-page le suit : `ouvrir` le donne à la résolution comme dossier
indiqué (`portable::resoudre`, après `lieu.json`), qui le retient dans `lieu.json`. Un refus de
`revoir_dossier` est un code `refus-revoir:…` que `racine.ts` traduit en phrase.
**Une app signée « Apple Distribution » ne se lance pas sur ce Mac** (AMFI, « No matching
profile found ») : l'essai à l'écran se fait par `mas.sh build --essai`, ad hoc même quand le
`.env` porte les identités. **`valider` et `envoyer` passent par l'API `buildUploads`**
(`scripts/asc-envoi.py`, bibliothèque standard, jeton ES256 signé par `openssl`, tests au gate) :
`xcrun altool` est cassé depuis Xcode 27.2. L'API n'a pas d'équivalent de `--validate-app` :
`valider` vérifie la signature Installer du .pkg, le profil et le bac à sable de l'app qu'il
porte, la clé, l'app chez Apple et un build neuf et croissant ; les refus d'Apple sur le binaire
n'arrivent qu'à l'envoi (buildUpload FAILED, messages affichés). Le `CFBundleVersion` est le nombre de commits de `HEAD`
(`BOOKLIBRE_MAS_BUILD` le force) : unique et croissant si l'on envoie depuis `main` à jour.
Ouvrir, révéler, naviguer passent par NSWorkspace en `mas`, par `open` ailleurs. Les droits
sont exactement ceux de `entitlements.mas.plist`, un test les compte ; **`network.client` y est
pour WebKit**, pas pour l'app : sans lui, sous bac à sable, WebContent meurt au lancement et la
fenêtre reste blanche (mesuré le 15/10). **Le dialogue d'enregistrement n'accorde que le fichier
choisi**, jamais son dossier : un `.part` ou un second fichier d'à côté est refusé. D'où
`print::poser_pdf` (repli par le dossier temporaire) et le dialogue propre à la couverture en `mas`
(qu'aucun bouton n'atteint aujourd'hui : Cloudprinter passe par « Préparer », qui choisit un
dossier, et « PDF sans contrainte » n'écrit qu'un fichier). La GPL tient par la
permission additionnelle de `LICENSE-APPSTORE.md`.
**`thumb::chemin` est la seule porte vers une vignette
du cache**, six lecteurs y passent, un nom qui n'est pas un nom de fichier est refusé.
**`url_de_rapport` est un jeu fermé**, et Windows ouvre par `rundll32`, jamais `cmd`.
Reste le parcours de correction.

Le prompt de la session en cours, quand il y en a un : `docs/prompts/en-cours.md`.
Mesures : `docs/mesures/`. Glossaire : `CONTEXT.md`.
