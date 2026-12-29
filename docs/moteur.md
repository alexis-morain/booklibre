Extrait du CLAUDE.md le 2026-12-24. Chemins relatifs à la racine du projet.

# Le moteur : scan, curation, Composer, réserve, bascule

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

**Les notes de l'utilisateur entrent dans le score** (`meta.rs`) : une photo rejetée sort
avant comparaison, une étoilée vaut ×1,18 par étoile. `album.json.bak` à chaque sauvegarde.


**Une planche se remplit** (29/12) : aucune page blanche face à une photo. Le Composer pose des **montages**
`g_<page>_<page>` de deux à huit photos (`gabarit::montages`), la respiration étant une page donnée à une seule photo.
Il regarde jusqu'à `VUE` photos plus loin pour en trouver qui ne se ressemblent pas, et prend une ou deux photos de plus
quand elles laissent moins de blanc (`PLUS_SERRE`). Une photo restée seule rejoint une planche du chapitre ou va à la
réserve ; un petit dossier (moins de 25) et un voyage les gardent toutes, quitte à laisser une page blanche. Un chapitre qui
n'aurait qu'une photo rejoint son voisin (`pipeline::rattacher_les_solitaires`). **La longueur** se cherche d'abord sur le
budget de photos, puis sur la cadence (`Composer::a_la_cadence`, de `CADENCE_MIN` à `CADENCE_MAX`).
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
mêmes photos, mêmes recadrages —, elle ne change que `trim_mm`, la boîte des objets libres
et le `template` d'une planche devenue inapte, et jamais vers une capacité plus basse (une photo perdue ne se
voit pas, une cellule trahie se voit et se change). **Les objets libres suivent la page**
(`replacer_objet`) : le centre garde sa place relative, la boîte prend une seule échelle (la
plus petite des deux), le corps et l'interligne d'un bloc aussi (demi-point inférieur, de 5 à
96 pt) ; ce qui tenait dans la page et d'un côté du pli y tient encore, au bord exact
compris (`scene::ARRONDI_MM`, la tolérance du prévol au pli et à la coupe). Un aller-retour entre deux formats de proportions différentes réduit donc les
objets ; ⌘Z, lui, rend tout. Elle ne décode aucune photo : les
tailles viennent du relevé, sinon des en-têtes des originaux. Elle n'écrit rien côté app,
le moteur rendant un album que l'éditeur applique par son historique — d'où ⌘Z. Son bilan
nomme d'abord les photos passées sous 250 ppi, seul dégât qu'aucune main ne rattrape, et les
planches où un texte libre ne tient plus dans sa boîte (`textes_a_l_etroit`, par `bascule_dossier`).
**Pas de « proposition à côté »** (décision 3.3) : ⌘Z côté app, `album.json.bak` côté CLI
et `album.<id>.json` pour les variantes occupent déjà les trois places — un quatrième
mécanisme serait une chose de plus à expliquer. Après une bascule, `--reprise` rend
`"non mesurable"` (champ `bascule`, les deux formats nommés) : les replis machine se
confondraient avec des mains, le verdict se retire, les faits restent, `ok` reste vrai.
**L'aptitude d'un gabarit a une seule définition**, `gabarit::apte` / `gabarit::trahison` ;
le sélecteur, le cycle clavier et la bascule la lisent.

Titres de chapitre depuis le GPS (`core::places`, GeoNames CC-BY) ; seul
`DateTimeOriginal` date un chapitre. **Un seul rythme dans l'app**, `equilibree` ; `aeree`
et `dense` restent dans `layout::Densite` pour lire les anciens albums et pour `--densite` de la CLI. **Une recomposition garde la
longueur du livre** : elle vise les planches de photos à refaire, sans les pages que la composition
repose d'elle-même, et part des photos qu'elles portaient (`BuildOptions::photos_portees`). **L'app ne propose
qu'un livre** ; la CLI (`--variantes`) en compose un second plus court (`build::variantes_offertes`) pour que le gate audite deux budgets, en `album.<id>.json`, effacées à la fermeture
de l'album ou au ⌘S, jamais par l'écriture automatique. **Deux planches ordinaires peuvent encadrer le livre** (`album.colophon`,
cochables depuis Envoi) : colophon en queue, coché d'office ; page de garde en tête,
décochée d'office depuis 1.1-d ; hors chapitres.
