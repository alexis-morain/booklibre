Extrait du CLAUDE.md le 2026-12-24. Chemins relatifs à la racine du projet.

# La scène, la géométrie et les objets libres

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
l'assemblage de la scène, épinglé objet par objet sur neuf planches, dans chaque format. Seule
l'encre mesurée échappe, faute de fonte sous Vitest, et court la mesure synthétique des
deux côtés. **Les deux fixtures se régénèrent** quand le dump ou la scène change
(`--dump-geometry`, `scripts/fixture-scene.sh`) : leur fraîcheur est un test.

### Une photo posée à la main sur sa page

`Slot.cadre` = `[x, y, w, h]`, fractions de la case, origine en haut à gauche, y vers le bas. Il peut sortir de la
case et la dépasser. Clé additive, sans montée de schéma ; absente = case entière, et le PDF est celui d'avant à
l'octet. Une version plus ancienne l'ignore et la perd à l'enregistrement. **Une seule porte** : `cadre.rs`
(`borner`, `fenetre`, `pdf::cases_de`) et son miroir `cadre.ts` ; `slots_for` et `slotsFor` ne rendent que la case
pleine. Un cadre non fini ou vide est ignoré, trop petit il grandit en proportion jusqu'à `CADRE_MIN_MM` (20 mm du
petit côté). **Ce qui le tient est sa page** (`page_de` : sa moitié de planche, fond perdu compris, jamais au-delà
du pli ; une couverture est sa propre page), par la boîte tournée d'une case carnet. Ppi, prévol, légende de photo
et recadrage se comptent sur la fenêtre ; la légende de chapitre reste calée sur les cases pleines.

**L'ordre de peinture** (`ordre_de_peinture`) : dès qu'une photo de la planche a un cadre, la plus grande passe
dessous. Le rang d'un objet `Photo` n'est donc plus sa case : lire `cell`. Un chevauchement voulu ne se signale pas.

**Sa légende** passe au-dessus d'elle quand elle n'a plus la place dessous (`legende_au_dessus`) ; une photo sans
cadre garde la règle d'avant.

**L'habit** (`Slot.habit { angle, bord_mm, contour }`, `habit.rs` et son miroir dans `cadre.ts`) : absent, la
photo prend l'angle et le bord de sa disposition ; présent, il remplace les deux ensemble (un habit vide redresse
une case carnet). Bornes : 45° et 20 mm. Penchée ou bordée, la photo tient dans la boîte de contenu de sa page,
bord compris ; droite et sans bord, elle garde le fond perdu. Pencher une photo déplacée la tourne autour de son
propre centre. Il suit les règles du cadre ci-dessous. La couverture l'ignore.

À l'écran, `HabitBloc.tsx` le règle depuis le panneau de la photo : un réglage garde les deux autres
(`habillerPhoto`), une glissière montre un brouillon (`brouillonCadre.ts`) et n'écrit qu'au relâchement. Le rond
prend un carré au milieu de la photo (dans les marges si la coupe l'entamait) et rend la place d'avant en partant,
sauf si la photo a été déplacée ou redimensionnée. L'app s'en souvient le temps de la séance, pas dans le fichier.

**Le contour** (`contour.rs`, `contour.ts`, table commune `tests/contours.json`) s'écrit par son nom : `arche`,
`arche:bas`, `rond` (ovale si la fenêtre n'est pas carrée), `pilule`, `coin:hg`, `coin:hd`, `coin:bg`, `coin:bd`.
Il touche les quatre côtés de la fenêtre, donc pli, coupe et ppi se mesurent toujours sur elle. Un nom inconnu
dans le fichier imprime la photo entière, avec l'avertissement `contour_inconnu`. Un visage qu'il coupe est
compté par l'audit.

**La forme unie** (`Contenu::Forme { contour }`, couleur par `Objet::couleur`) est le seul objet libre peint
**sous** les photos : la scène la range en tête, et elle ne gêne pas les légendes.

**Le cadre appartient à la place** : échanger ou remplacer une photo le garde ; changer de disposition,
ajouter ou retirer une photo rend les photos pleines.

À l'écran, glisser la photo choisie la déplace (`saisirPhoto.ts`, un ou deux doigts), ses coins la redimensionnent
(`CadreCalque.tsx`) ; double-clic, bouton ou ⌥ la recadrent. Une photo qui tient toute sa page se recadre en
glissant. Aimants de 2 mm : place d'origine, marge, bord et milieu de page, voisines. Les écouteurs du geste vivent
sur la fenêtre : la photo change de rang dans le DOM en cours de route. Clavier et VoiceOver : flèches sur la
poignée, `TailleDansCase`. Épreuve, souris et doigt : `scripts/photo-taille-cdp.mjs`.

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
