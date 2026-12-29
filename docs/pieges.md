Extrait du CLAUDE.md le 2026-12-24. Chemins relatifs à la racine du projet.

# Pièges et décisions, texte complet

## Pièges connus

**Ce que le moteur rédige reste en français, et l'app l'écrit en anglais depuis des
codes** (`moteur.ts`) : les défauts du prévol portent `phrase` (codes et valeurs déjà
formatées, table `prevol::PHRASES`), un format, un rythme et une proposition leur
identifiant, et les textes fixes —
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

**WebKit rogne l'encre qui sort d'une boîte de texte.** Une écriture à la main dépasse son
avance (le « o » final de « Tokyo » en Caveat) ; dès que le texte a sa propre couche, WebKit
coupe net à la boîte, Chromium non. D'où la marge et le retrait qui s'annulent sur les lignes
du papier (`styles.css`, `.objet-libre-ligne`). Ne se voit que dans un vrai WebKit.
**La sélection suit l'album** (`selection.ts`) : Annuler, Rétablir et un geste de l'IA gardent la
photo ou l'objet choisi tant qu'il est sur la planche. Ne pas remettre `setSelected(null)`.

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
