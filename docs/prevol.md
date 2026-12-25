Extrait du CLAUDE.md le 2026-12-24. Chemins relatifs à la racine du projet.

# Le prévol, le linter et la reprise

**L'intérieur sort page par page chez qui relie page par page (08/09).** `core::imposition` découpe une planche composée en deux pages, à la
sortie et nulle part ailleurs (voir « L'imposition »), chez Peecho comme chez Prodigi ; la
règle du prévol est `imposition`.

**Un seuil réglé pour taire une règle ne mesure rien (08/09).** **`zone_sure` avertit au lieu de bloquer**, et c'est la mesure qui l'a
décidé : la ligne de base d'une légende de planche vient de la marge du format
(`pdf::caption_marge` : la moitié de la marge, jamais moins de 10 mm de la coupe ; 57 % et 10 mm sur le côté), donc
la raccourcir ne la déplace pas, et le remède affiché était faux quoi qu'on décide du reste. Celle
d'une photo suit sa case : son remède à elle est de changer de gabarit (`zone_sure.gabarit`). **Une légende dont l'encre passe la coupe bloque**
(`legende_coupee`, `distance_to_trim` sur le rectangle de la scène) : sous une pleine page, la légende tapée tombe
hors du papier. Bloquante, la règle refusait **tout album légendé** chez Prodigi et
Lulu. Molle, les vrais chiffres entrent (10 chez Peecho et Prodigi, 12,7 chez Lulu), et ce
qu'un imprimeur nuance voyage en
réserve. C'est la doctrine de 6.4 étendue d'un cran : le pli bute, la marge avertit. **Sous une
photo qui occupe les 10 mm, la légende de planche reprend l'ancienne hauteur** (`bleed + marge × CAPTION_SAFE`,
`caption_anchor_free`) avant d'essayer l'autre page : sans ce repli elle s'imprime sur la photo. Elle y garde
l'avertissement.

**Et le prévol voit enfin la couverture.** La fiche porte la **feuille à plat** quand
c'est nous qui la livrons ; `couverture_resolution` mesure la photo de couverture sur la
surface de **ce** fournisseur — `cover::photo_rect_du_profil`, seule porte —, et
`dos_nu` prévient qu'un dos sous `SPINE_TEXT_MIN_MM` sortira sans titre. Le verdict par
profil est dans `docs/mesures/2026-09-08-le-verdict-a-trois.json` : **Prodigi livrable**, Lulu
dehors pour son CMJN ; chez les autres, ce qui reste est le plancher de 250 ppi de
l'album, que le Composer n'a jamais garanti.

**Le prévol regarde enfin les fichiers qu'on s'apprête à envoyer (08/09).** Il mesurait
l'album contre un profil et n'avait jamais ouvert le dossier : le 08/09 la couverture
posée pour la commande était le rendu `generique` — 426 × 216, sans dos —
pendant que la fiche annonçait une autre feuille, et le rapport disait `ok: true`.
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
`export::preparer` dans le dossier préparé (voir « Envoi, le dossier préparé et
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

## Compteurs, seuils et ce qui bloque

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
