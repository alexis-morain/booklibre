Extrait du CLAUDE.md le 2026-12-24. Chemins relatifs à la racine du projet.

# La carte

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
(`Palette` : `papier` défaut, `atlas`, `encre_noire`, `sepia`, `nuit`, `theme`) résolues en `Encres` (une encre par
calque et par texte) : Papier est la carte d'avant au caractère près, sans fond (empreintes d'or et PDF
inchangés) ; Nuit et Sépia posent une mer, `Role::Fond` (dernier de l'énumération : les codes des autres ne
bougent pas), rectangle de la vue **en premier calque** ; Thème dérive de **`album.cover.fond`**
(`carte::accent_de`, jamais `album.theme`), Papier sans couverture. Un nom tient 4,5:1 sur la terre et la
mer, un numéro sur son épingle, une épingle 3:1 sur la terre (test sur toutes les palettes et les couvertures
des thèmes livrés) ; une couleur d'épingle choisie garde un numéro lisible (`encre_lisible`) et
teint aussi le tracé, le vol et les repères (Alexis, 27/12). Les encres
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
`un_6_et_un_7_s_ouvrent_et_leur_carte_des_photos_se_dessine` (projet déménagé compris). **Les sources d'un album se lisent une fois** (`carte::Sources::de` : `voyage.json` si une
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
`carte_vide.un_lieu` ; remède `carte_vide.situer`), toujours un avertissement. Une carte dont tous les
lieux sont masqués à la main, voyage ou photos, dit `carte_vide.masques` (remède `carte_vide.remettre`).
**La page « Destinations »** (`build::destinations`) : à la **première composition** (`Cartes::ParDefaut`)
d'un album **sans voyage**, si les photos placées (métadonnées de la composition, `base`, depuis les
photos comme depuis les fiches) donnent au moins deux lieux, une planche `vide` porte la carte des photos,
**pleine page à droite**, gauche blanche, **juste après le faux-titre** (sans faux-titre, elle ouvre le
livre et aucune planche vide ne s'ajoute devant). `Cartes::Seulement(Vec<(SourceCarte, ReglagesCarte)>)`
à la recomposition (`recomposition::cartes_de_l_album`) : une carte supprimée ne revient pas, une carte
réglée revient même quand les photos seules ne la dessinent pas (lieux ajoutés, K1), les
réglages sont reposés (cartes de voyage comprises, `PageDeCarte::reglages`) ; une planche gardée qui porte
déjà la carte des photos suffit. Un album avec `voyage.json` garde exactement son comportement. Le
colophon : « Cartes réalisées avec Natural Earth. » dès qu'une carte est posée, puis « Noms de lieux :
GeoNames, sous licence CC BY 4.0. » quand une carte des photos écrit des noms (`Faits::noms_de_lieux`,
additif). Tests : `build::tests::{une_page_destinations_suit_le_faux_titre…, sans_faux_titre…,
un_seul_lieu…, la_recomposition_ne_remet_pas…}` (photos Takeout synthétiques, Calvi et Ajaccio),
`prevol::tests::carte_vide_nomme_ce_qui_manque_a_une_carte_des_photos`.

**Le panneau Carte (C-s4).** Deux gestes, tenus par la parité (`tests/parite/{add_carte,set_carte}.json`) :
`edition::add_carte(album, at, page, rapport)` / `edits.ts::addCarte` pose la carte des photos **sur une page
entière** (la plus grande boîte au rapport du dessin dans la boîte de contenu, centrée ; jamais sur la
planche, rien ne traverse le pli), `edition::poser_carte` choisit la page comme les autres poses ;
`edition::set_carte(album, at, index, reglages, rapport?)` / `setCarte` écrit des réglages **normalisés**
(`ReglagesCarte::normalise` = `normaliserReglages` : un lieu sans réglage et un nom fait de blancs
s'élaguent) et, quand le rapport du dessin change (un lieu masqué), garde **le centre et la surface** de
la boîte, puis la ramène dans sa page (`tenir_dans_sa_page` : la boîte de contenu, ou la place déjà prise
au-delà) pour qu'elle ne traverse jamais le pli ; mêmes réglages et même rapport : l'album inchangé. Refus `not_a_map` (`PasUneCarte`),
`invalid_ratio`. **Le rapport vient du moteur**, jamais du geste : `carte::infos_de_l_album(album,
source, reglages, largeur_mm) -> InfosCarte` (raison du vide sous le code du prévol, rapport, cadrage
dessiné, `relie_par_defaut`, lieux avec identifiant, nom GeoNames, nom donné, photos et masque, nuanciers
des cinq palettes), commande Tauri `carte_infos`, CLI `--carte-infos <json> [--album-stdin]`, harnais
`POST /__dev/carte-infos`. L'album reçu en valeur (fenêtre, `--album-stdin`)
passe par `poser_racine_locale` : sans racine, la carte des photos serait vide. **`Dessin::cadrage`** (hors empreinte) : le cadrage manuel tel quel, ou
l'équivalent du cadrage automatique (`cadrage_de`, centre inverse du plan ; Equal Earth approché) ; c'est
le point de départ du cadrage à la souris (test `le_cadrage_rapporte_redessine_le_meme_cadre`).
**L'écran** : `CartePanneau.tsx` s'ouvre dans la colonne des propriétés quand une carte est choisie
(vignettes des palettes en radiogroup aux flèches, forme, taille au relâcher, couleur au `change` natif et
retour à celle des encres, noms, relier, lieux à cocher et à renommer au blur, aperçu du dessin du moteur
qu'on glisse et qu'on roule, flèches et +/− au clavier, un seul pas par geste, « Revenir au cadrage
automatique ») ; bouton « Carte » dans « Ajouter à la planche », la raison du vide sous lui
(`carte.raison.*` ; depuis K1 il pose quand même, pour les lieux à soi), qui pose sur la page sans photo, la droite d'abord (`poserCarte`). **Les dessins
suivent l'album de l'écran** : `App` recharge (`rechargerCartes(album)`, commande `cartes` avec
`album`, `POST /__dev/cartes`) quand la clé des cartes (source, réglages, largeur au dixième de mm)
change, ⌘Z compris, sans attendre l'écriture automatique ; `carteVersion` fait redessiner. **MCP** :
`add_map`, `set_map` (palette, `pin_shape`, `pin_size_mm` 2 à 20, `pin_color` ou `"palette"`, `names`,
`link` yes/no/auto, `framing` ou `auto_framing`, `places` par identifiant), `read_map` (lecture) ;
`empty_map` quand les photos ne donnent pas deux lieux.

## La carte modifiable (K1)

**Le modèle, schéma 9.** `ReglagesCarte` gagne `ajoutes` (`{id, nom, lat, lon}`), `ordre` (identifiants), `titre`,
`sous_titre`, `cadre`, `echelle`, `trajet` (`{courbe, pointille, couleur, epaisseur_mm}`) ; `ReglageLieu` gagne
`position`, `forme`, `couleur`, `taille_mm`, `note`, `cote`. Tout est additif : un défaut ne s'écrit pas, une carte sans
nouveau réglage garde son dessin et son PDF. L'étape 8 → 9 (`etape_de_la_carte_modifiable`) estampille seulement : une
app plus ancienne refuse l'album au lieu d'y perdre les lieux.

**Les lieux.** Un ajout s'appelle `ajout:N` (`ReglagesCarte::ajouter` = `edits.ts::ajouterLieu`, le plus grand numéro
présent plus un) ; son nom modifié, son style et son déplacement vivent dans `lieux`, comme pour les autres. Il se
supprime, un lieu des photos se masque. Les ajouts suivent les lieux des photos ; `ordre` porte la numérotation et le
trajet, un lieu qu'il ne nomme pas suit celui qui le précède naturellement, un inconnu ou un doublon s'ignore. Deux
lieux suffisent à la carte, d'où qu'ils viennent. **Une carte de voyage garde ses étapes** : ni ajout, ni ordre, ni
position. Dès que l'auteur a remanié les lieux, les dates ne disent plus rien des trajets : un saut de plus de 500 km
est un vol.

**Les groupes.** Un lieu ajouté, déplacé ou habillé (forme, couleur, taille, note, côté) **n'est jamais fondu dans un
groupe** : son style et sa note seraient perdus. Deux épingles proches peuvent donc se toucher, c'est le choix de
l'auteur, qui a la main pour les écarter. Renommer un lieu ne le sort pas de son groupe.

**Les étiquettes.** La note s'écrit sous le nom, plus petite. Un côté choisi est toujours tenu : le nom n'est jamais tu,
l'étiquette est ramenée dans la carte. Titre et échelle prennent d'abord un coin sans épingle (haut gauche, bas gauche) et
les noms les évitent. Pas d'échelle sur une carte du monde : aucune n'y serait juste partout.

**Le trajet et les étiquettes.** Au côté automatique, un nom et sa note prennent le premier côté libre du trait (droite,
gauche, dessus, dessous) ; aucun ne l'est, celui qui en couvre le moins : un nom barré vaut mieux que tu. Le bout du
trait monte d'une épaisseur sous la pointe d'une goutte, plus fine que lui (`trajet_sous_les_pointes`). **Les deux ne
valent que pour une carte qui porte un réglage K1** (`ReglagesCarte::est_modifiee` : lieu ajouté, rangé, placé ou
habillé, titre, sous-titre, cadre, échelle, trajet) : une carte d'avant, même reliée, garde son dessin à l'octet. Le
premier réglage K1 posé peut donc changer un nom de côté.

**Le trajet.** Courbe : un arc dont la flèche vaut un douzième de la corde, seulement là où aucune route n'est connue.
Épaisseur bornée à 0,1..3 mm. Toute valeur d'un fichier réparé à la main est bornée ou ignorée au rendu.

**Le clic et la recherche.** `DemandeInfos.point` (fractions du dessin) rend `InfosCarte.position` ; chaque lieu dit où il
tombe (`sur_la_carte`). L'écran ne projette donc rien lui-même. La recherche (`places::chercher_carte`, huit villes,
cities1000 embarqué) passe par la commande `chercher_lieux`, la CLI `--chercher-lieux` (avec `--pres`), le harnais
`/__dev/lieux`. Aucun réseau. **L'ordre** : le nom exact, puis la distance au lieu montré le plus proche (à défaut le
centre du cadrage) par cercles de 100, 1 000 et 3 000 km, puis un nom qui commence par le texte avant un nom dont un
autre mot le fait, puis la population. Des cercles et non la distance nue : un hameau voisin passerait sinon devant
toute ville. Accents, casse et lettres barrées (`Tromsø`) ne comptent pas.

**Le panneau.** `CarteLieux.tsx` (liste, détails repliés, un seul lieu ouvert, ajout) et `CarteChamps.tsx` (champs qui ne
s'écrivent qu'à la fin du geste). Sur l'aperçu, une poignée par lieu : on la tire, ses flèches la poussent, Entrée ouvre
les détails et y met le focus, Échap le ramène à la poignée. ⌘Z et Ctrl+Z passent depuis tout bouton de l'app
(`annulation.ts`), sans lui prendre le focus. « Placer un lieu sur l'aperçu » prend le clic suivant ; au clavier, Entrée pose au milieu et Échap annule.
Chaque geste passe par `file-reglages.ts` : un seul pas d'annulation.

**Un écran, deux allures.** `useCarte.ts` lit la carte et écrit ses réglages, `CarteReglages.tsx` porte les champs,
`CarteCadreur.tsx` l'aperçu : le panneau de l'ordinateur (`CartePanneau.tsx`) et l'écran de l'iPhone (`CarteIphone.tsx`)
n'en changent que la disposition. `pageDeCarte` (`edits.ts`) choisit la page où une carte se pose. L'iPhone :
`docs/iphone.md`.

**MCP.** `add_map.add_places` ; `set_map` : `add_places` (nom seul, ou avec `lat` et `lon`), `remove_places`, `order`,
`title`, `subtitle`, `frame`, `scale`, `route`, et par lieu `position`, `reset_position`, `shape`, `color`, `size_mm`,
`note`, `label_side`.

## Le fond détaillé (K2 et K3)

**Le moteur (`carte::{tuile, releve, detail}`).** Le réglage
`"fond": "detaille"` (`FondDeCarte`, additif, absent par défaut, pas de montée de schéma) remplace le fond
Natural Earth par une image : OpenStreetMap par les tuiles vectorielles d'OpenFreeMap (schéma
OpenMapTiles) et le relief de Terrain Tiles. **Un seul endroit parle au réseau, `releve::telecharger`**, et
seule l'app l'appelle, d'un clic (`carte::telecharger_le_fond`), jamais la CLI ni le serveur MCP. L'ouverture, l'écran et l'export lisent
des fichiers.

- **Le relevé** : un fichier `cartes/<traits>_<relief>.fond` (les deux plages de tuiles) à côté d'`album.json`, écrit d'un
  bloc à la fin. Il porte les couches utiles et la grille d'altitudes, pas une image : palette et taille
  se redessinent hors ligne. `releve::trouver` prend celui qui couvre le cadre. Il ne se synchronise pas.
- **Bornes** : 3 000 tuiles, 50 Mo, 4 requêtes à la fois (conditions d'OpenFreeMap), 200 tuiles par
  carte, `User-Agent` propre à l'application. Tuiles et fichiers relus sont non fiables : tailles et
  décompression bornées, dimensions vérifiées avant d'allouer. Le décodeur MVT est écrit à la main.
- **Le rendu** : `detail` peint une image JPEG (`Dessin::raster`, autour de 290 ppi, 2 400 px au plus) dans la
  projection **de la carte**, qui ne change pas : épingles, trajet et gestes tombent au même endroit. Le
  même JPEG va dans le PDF (un XObject, `PdfWriter::fond_de_carte`) et à l'écran (`dessin.image`, URL
  `data:`). Calque `Role::Detail`, sous les épingles.
- **Le repli** : pas de relevé, relevé illisible ou trop grossier, carte du monde, cadre au-delà de 85° : le fond embarqué, et la
  raison dans `Dessin::fond_refus` et `InfosCarte::fond_refus`. Le prévol la dit (`carte_fond`, avertissement).
- **Crédits** : OpenMapTiles et OpenStreetMap sur la carte (`RoleTexte::Credit`) ; au colophon, la même mention
  et les organismes du relief que les relevés de l'album citent (`releve::credits` : un code inconnu donne
  la liste entière). `colophon::faits_a_jour` les relit quand la page se crée ; une page **déjà posée** gagne
  à la fin les mentions qui lui manquent (`colophon::completer`), le texte de l'auteur ne change pas.
- **Essayer** : `cargo run --release -p booklibre-core --example carte_telecharger -- <dossier de l'album>`
  télécharge les fonds que l'album demande, puis `booklibre --print --out <dossier>`.

**Les réglages (K3).** `relief`, `routes`, `villes` (villes et mers) et `sommets`, vrais par défaut, écrits seulement
éteints ; `langue_fond`, posée avec le fond, celle de l'écran à ce moment-là. Un style est une palette : Papier, Atlas,
Gravure (`sepia`, renommée à l'écran sur un fond détaillé seulement), Nuit.

**Les noms du fond.** Posés après tout ce que l'auteur a mis, jamais l'un sur l'autre ; sans place, pas écrits. Une ville
à moins de 3 mm d'un lieu de l'auteur, ou de même nom, disparaît. D'un nom double, la première moitié ; un nom non
latin sans équivalent ne s'écrit pas.

**Le panneau.** `CarteFond.tsx`. Choisir « Détaillé » ne télécharge rien : l'encart dit ce qui manque, nomme les deux
services et ce qu'ils voient, puis attend le bouton. `fond-carte.ts` tient le téléchargement **hors de React** : il continue
panneau fermé, un seul à la fois, et annuler rend la main tout de suite. Côté Tauri (`fond_carte.rs`), ouvrir un autre album
l'arrête. ⌘Z défait le choix, jamais le fichier. `useFondsDeCarte.ts` redessine les cartes à l'arrivée et complète le
colophon, en un pas d'annulation. La commande `cartes` tourne hors du fil de la fenêtre (0,4 s par fond à peindre, puis gardé
en mémoire) : `tourDesCartes` écarte une réponse dépassée.

**Au harnais**, `/__dev/carte-fond` rejoue le téléchargement sans réseau : les relevés du dossier `fonds-factices` de l'album
arrivent au douzième pas ; sans ce dossier, c'est la panne de réseau.

**MCP.** `set_map` : `background`, `relief`, `roads`, `towns`, `peaks`, `names_language` ; `read_map.background_missing`. Le
serveur ne télécharge jamais.

**iPhone.** Il dessine le fond si le relevé est dans le dossier ; il n'a pas encore le choix.

**L'aperçu et la molette.** Seule, elle fait défiler le panneau ; avec ⌘ (Ctrl sous Windows), elle rapproche. Une épingle déplacée
en cadrage automatique ne reste pas toujours sous la souris : le cadrage se recalcule, exprès, pour garder tous les lieux.
