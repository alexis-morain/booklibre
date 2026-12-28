Extrait du CLAUDE.md le 2026-12-24. Chemins relatifs à la racine du projet.

# Thèmes et fonds de page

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
absent) ; le prévol Peecho ne gagne aucun défaut à cause du fond.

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
(`date`, `lieu`, `date-lieu`, `rien`), `densite` (lu, mais aucun thème ne le pose : l'app n'a qu'un rythme), `ornements` (validés contre le pack) et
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
(`encre_lisible`) : un test par thème. **Aucun ne pose de rythme**
(`Densite::offertes` n'en a qu'un), un test le tient.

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
accessible viennent du navigateur. La création lui donne sa page (étape 2, `theme: null` par
défaut ; « Dates et lieux » ne s'y demande que si le thème n'écrit rien sous les photos) ; le panneau **« Thème et police »** (`PoliceView`, intitulé `bar.format`) en tête, section « Thème » — **sur tout album, ancien ou neuf** (voir « Les retours d'Alexis, première passe »).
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
`ApercuThemeGrand` prend les miniatures du dossier (celles de `survol`) : couverture et deux planches
d'exemple, avec les fonds, les polices, les photos penchées et les mots du thème ; la planche composée se voit dès la composition, dans le panneau.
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
La création passe par `theme::pour_la_creation` (légendes dans la langue de l'interface, `rien`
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
