# MCP V2 : notes de la session V2-s1 (le noyau `edition` et la parité)

Plan : `plans/2026-12-15-mcp-v2-tout-faire.md` (hors dépôt). Ce fichier est repris dans la
PR. Il dit ce que V2-s1 a porté, comment la parité est tenue, et **chaque écart au
TypeScript ou cas non couvert**, pour que personne ne le découvre en lisant le diff.

## Ce qui est porté

`booklibre-core::edition` (`crates/booklibre-core/src/edition/`) : fonctions pures
`&Album, arguments -> Result<Album, ErreurEdition>`. Planches et cases comptées **à partir
de zéro**, comme `edits.ts` : les outils MCP convertiront (V2-s3).

| Domaine | Gestes (nom `edits.ts` → nom Rust) |
| --- | --- |
| Photos | `removePhoto`, `addPhoto`, `addBlocker`, `movePhoto`, `moveBlocker`, `swapPhotos`, `placePhoto`, `poserDansCase`, `rescuePhoto` (`rescue_photo`), `photoEnPageUne`, `spreadOf`, `triEntries` (`tri_entries`) |
| Gabarits | `changeTemplate`, `growTemplate`, `templateChoices` |
| Recadrage, réglages | `setSlotCrop`, `setReglage` |
| Légendes et textes | `setSlotCaption`, `setSpreadCaption`, `setSpreadText`, `daterLegendes`, `dedaterLegendes`, `estDatee`, `legendeDatee`, `legendeDedatee` |
| Planches | `moveSpread`, `duplicateSpread`, `insertSpread`, `removeSpread`, `toggleLock`, `restoreSpread` |
| Couverture, fonds, titre | `setCover`, `setFond`, `setFondDePage`, `setFondDeToutesLesPages`, `renameAlbum` |
| Garde, colophon | `setGarde`, `hasGarde`, `setColophon`, `hasColophon` |

**Portés par V2-s2** : voir la section « V2-s2 » plus bas.

Côté serveur MCP, quatre outils V1 appelaient un portage « au plus court » du même geste et
passent maintenant par `edition` : `set_title` (`rename_album`), `set_caption`
(`set_slot_caption` / `set_spread_caption`), `set_page_background` (`set_fond_de_page`),
`fill_empty_slots` (`poser_dans_case`). `set_theme`, `recompose_album`, `compose_album` et
`export_pdf` ne sont pas des gestes d'`edits.ts` : inchangés.

## La parité

- `crates/booklibre-app/src/parite-edition.test.ts` rejoue chaque geste TypeScript sur trois
  albums de fixture (`crates/booklibre-core/tests/parite/albums/`) et écrit
  `crates/booklibre-core/tests/parite/<geste>.json` : **359 vecteurs dans 40 fichiers**.
- `crates/booklibre-core/tests/parite.rs` rejoue les mêmes vecteurs sur `edition` et exige
  l'égalité JSON (nombres comparés comme des f64, ordre des clés sans effet).
- Par défaut le test vitest **vérifie** : si les vecteurs committés diffèrent de ce que
  produit `edits.ts`, il échoue. `npm run parite` (dans `crates/booklibre-app`) les réécrit.
  Les deux tournent dans `scripts/check.sh` (et déjà dans `cargo test --workspace` /
  `vitest run`).
- **Preuve que la parité mord** : un `touche()` retiré de `swap_photos` et un plafond de zoom
  changé font échouer cinq vecteurs nommés ; rétablis, le gate est vert.
- Les fixtures : `corse` et `mauritanie` sont des albums composés par le moteur depuis les
  fiches publiques (`booklibre --depuis-fiches`, carré 21), rognés à 8-10 planches, puis
  chargés de ce qu'une main fait (légendes, planche figée, fond de page, garde, page de
  texte, réglage, objet libre, couverture à fond) ; `atelier` est bâti à la main pour les
  gabarits que les albums composés n'ont pas (octo, six verso, carnet, `g_v_1x3q`, planche
  vide, photo au point focal et au zoom choisis). Un test Rust vérifie qu'elles traversent
  `model::Album` sans rien perdre.

### Ce que dit un vecteur

- `sortie` : ce que le TypeScript rend.
- `inchange: true` : le TypeScript rend l'album d'entrée **parce qu'il est déjà dans l'état
  demandé** ; le Rust rend `Ok` du même album.
- `erreur: "<code>"` : le TypeScript rend l'album d'entrée (ou `null`) **parce que la
  demande n'a pas de sens** ; le Rust refuse avec ce code. Le TypeScript ne dit jamais
  pourquoi ; c'est le fichier de vecteurs qui dit quelle cause le Rust doit nommer, et le
  générateur vérifie que le TypeScript a bien refusé.

### La seule normalisation

Le TypeScript écrit des valeurs que serde omet parce que ce sont celles par défaut :
`locked: false`, `edited: false`, `zoom: 1` (sur une case, la photo de couverture, la photo
de quatrième) et, sur la couverture, `subtitle: ""` / `back_text: ""`. `canon()` les retire,
des entrées comme des sorties. **Rien d'autre n'est masqué** : ni un champ absent contre
`null`, ni un ordre de liste. Les entrées des fixtures sont canoniques (un test le tient).

## Écarts au TypeScript, et cas non couverts

1. **Refus au lieu de « rend l'album tel quel ».** Un geste TypeScript dont l'argument n'a pas
   de sens (planche ou case hors de l'album, photo déjà là, gabarit trop grand, couleur
   illisible, titre vide) est ici une `ErreurEdition` dont `code()` est stable
   (`spread_out_of_range`, `slot_out_of_range`, `no_target`, `target_full`, `target_text`,
   `duplicate`, `source_breaks`, `template_too_large`, `no_room`, `spread_locked`,
   `text_spread`, `slot_not_empty`, `invalid_color`, `empty_title`, `unknown_template`,
   `not_finite`). Un album déjà dans l'état demandé reste `Ok` du même album. Les vecteurs
   tiennent cette frontière cas par cas. `move_photo` nomme `spread_out_of_range` /
   `slot_out_of_range` là où `moveBlocker` dit `no_target` pour les deux.
2. **Gabarit inconnu refusé** (`unknown_template`, dans `change_template` et
   `poser_dans_case`). Le TypeScript lit sa capacité à 1 (`templateCapacity` rend 1 pour un
   nom absent de `ordre`) et réduit la planche à une photo sous un nom que personne ne sait
   dessiner. Pas de vecteur : le TypeScript l'accepte. Test Rust seul.
3. **Capacité d'un gabarit** : `pdf::template_capacity` (`gabarit::spec`, qui reparse tout
   nom `g_*`) plutôt que la recherche dans `ordre` (liste offerte) du TypeScript. Identiques
   pour tout nom offert, ce que les vecteurs exercent ; seul un nom généré hors liste
   diffère, où le Rust est exact et le TypeScript vaut 1. De même la recherche d'un
   `<famille>_verso` du repli se fait dans le catalogue (`pdf::fallback_template`) au lieu de
   `ordre` : mêmes réponses pour les familles de base.
4. **`changeTemplate` vers un gabarit sans case** (`vide`, `texte`, `garde`, `colophon`)
   est accepté par le TypeScript (capacité 0 ≤ nombre de photos) et **efface toutes les
   photos de la planche**. Le sélecteur de l'app ne les offre pas
   (`templateChoices` les écarte). Reproduit à l'identique ; **V2-s3 doit restreindre l'outil
   MCP aux gabarits de `template_choices`**. Pas de vecteur qui fige ce comportement.
5. **`rescuePhoto` n'écarte pas une page de texte** (garde, colophon, texte libre), alors
   que `addBlocker` et `moveBlocker` le font : une planche de texte (0 photo) grandit en
   `solo` en gardant son texte. Reproduit tel quel, **non figé par un vecteur**. Probable
   défaut du TypeScript à trancher (le corriger des deux côtés serait un seul commit plus
   `npm run parite`).
6. **`setSpreadText` accepte n'importe quelle planche**, y compris une planche de photos, et
   `setReglage` n'importe quelle `src` (même absente de l'album) : reproduits. L'outil MCP
   devra valider (`texte` seul ; `src` présente).
7. **Titre du livre rogné.** *Levé en V2-s3* : `titreDuLivre` (`album.ts`) et `titre_du_livre`
   (`edition`) rendent maintenant le titre de couverture **tel quel**, comme
   `cover::titre_du_livre` (moteur) ; seul un titre blanc cède la place à celui de l'album.
   Un titre « ␠Un été␠ » s'écrit donc avec ses blancs sur la première ligne du faux-titre,
   comme sur la couverture (vecteur `set_cover-4` refait).
8. **Les blancs rognés sont ceux de JavaScript** (`trim_js`) : U+FEFF en est un, U+0085 n'en
   est pas un (l'inverse de `str::trim` de Rust). Vecteurs `set_slot_caption-3` et `-4`.
9. **`insert_spread` prend `at: isize`** : `splice(at + 1, 0, …)` du TypeScript, donc `-1`
   insère en tête, un indice au-delà de la fin ajoute à la fin, un indice très négatif
   compte depuis la fin. Les outils MCP exposeront autre chose (planche « après N »).
10. **`move_spread`** contrôle d'abord que `from` et `to` existent, puis seulement
    `from == to` ; le TypeScript rend `inchange` pour `from == to` même hors de l'album.
11. **Valeurs non finies** (`NaN`, infini) refusées dans `set_slot_crop` et `set_reglage`
    (`not_finite`) ; le TypeScript les propage. JSON ne les porte pas : sans vecteur.
12. **`template_choices` trie par `localeCompare` côté TypeScript, par octets côté Rust.**
    Identiques sur les 513 gabarits offerts (noms ASCII en minuscules, chiffres et `_`),
    ce que le vecteur tient ; `localeCompare` dépend pourtant de la langue du processus, et
    un futur nom qui sépare les deux ordres rougirait ce vecteur.
13. **`dater_legendes` / `dedater_legendes` ignorent sans bruit une planche visée qui n'existe
    pas** (comme le TypeScript) ; une date vide vaut une date absente.
14. **`rename_album` : les chaînes vides ne se distinguent plus** : un titre vide est
    `empty_title` (le TypeScript : inchangé). Le serveur V1 le refusait déjà.

## Côté serveur MCP

Les messages d'erreur de `set_title` / `set_caption` / `set_page_background` sont ceux
d'`ErreurEdition` (en anglais, avec ce qu'il faut corriger) ; `set_title` les préfixe de
`title:` et `set_page_background` de `color:`. Les tests du serveur (`tests/serveur.rs`)
passent sans modification. `docs/mcp.md` n'a pas été touché : il parle des outils, et les
nouveaux outils arrivent en V2-s3.

## Le gate

`cargo clippy` n'est pas installé dans la chaîne de ce Mac (`rustup component add clippy`
le ferait) et **`check.sh` n'en lance aucun** : rien n'a donc été lint par clippy ici.
`cargo fmt --all -- --check` est propre.


---

# V2-s2 : les objets libres, stickers et ornements

## Ce qui est porté

`booklibre-core::edition::objets` (fichier `objets.rs`) : `addObjet` → `add_objet`,
`addOrnement` → `add_ornement`, `addSticker` → `add_sticker`, `pasteObjet` → `paste_objet`
(`de: Option<usize>` au lieu du champ `de` de l'objet collé), `duplicateObjet` →
`duplicate_objet`, `nudgeObjet` → `nudge_objet`, `setObjet` → `set_objet`, `setObjetTexte` →
`set_objet_texte`, `removeObjet` → `remove_objet`. Mêmes arguments, dans le même ordre : la
boîte de la page, les cases photo et le point du clic se passent **en repère moteur**, la
géométrie de la planche se déduit de l'album (`pdf::geometry`).

Autour d'eux :

| Rust | TypeScript | Où |
| --- | --- | --- |
| `gardes_de_pose(album, at, droite)` | `gardesDePose` (passé d'`App.tsx` à `edits.ts`, exporté) | `edition::objets` |
| `page_de_pose`, `gauche_collee` | `pageDePose`, `gaucheCollee` | `edition::objets` (le profil se réduit à `pages_simples: bool`) |
| `cote_de`, `retenir_au_pli`, `retourner_boite` | `coteDe`, `retenirAuPli`, `retournerBoite` | `scene.rs` |
| `tailler`, `Pose` | `tailler` d'`ObjetLibreCalque.tsx` | `scene.rs`, **dans le repère de l'écran** comme l'original (`retourner_boite` pour convertir) |

**Réutilisé, pas dupliqué** : `scene::recouvre`, `scene::corners`, `scene::hors_marge`,
`scene::traverse_le_pli`, `scene::emprise`, `pdf::page_box`, `pdf::cases_for`,
`pdf::geometry` existaient déjà dans le moteur ; seuls `retenir_au_pli`, `cote_de`,
`retourner_boite` et `tailler` manquaient et ont rejoint `scene.rs`. Pas de seconde rotation :
`edition` n'en écrit aucune.

### Le catalogue (pour l'outil MCP de V2-s3)

`edition::catalogue() -> Catalogue { stickers, ornements }` (`decor.rs`, sérialisable) :

- `stickers` : pack livré `booklibre` seulement (**jamais** le pack d'essai `test`), 107
  entrées `{pack, id, titre_fr, titre_en, rapport, largeur, hauteur, themes}` ; `largeur` et
  `hauteur` sont celles du `viewBox`, `rapport` leur quotient (celui de la boîte posée),
  `themes` les thèmes dont la liste `stickers` le met en avant (vide : « tous les stickers »
  seulement).
- `ornements` : pack `colophon`, `{pack, id, famille (fleuron|filet|separateur), titres,
  rapport, largeur, hauteur, themes}`, les filets compris (`famille: "filet"`).

Et la pose **par identifiant**, comme `poser` d'`App.tsx`, sans que l'appelant connaisse le
rapport ni la boîte de page : `poser_bloc`, `poser_ornement`, `poser_sticker` (page visée
`Option<bool>`, `pages_simples`, point optionnel). Elles refusent un identifiant inconnu
(`unknown_ornament`, `unknown_sticker`) et la page collée dans la couverture (`glued_page`).

## Les vecteurs

**221 vecteurs** nouveaux (580 au total, 56 fichiers), dans la suite de V2-s1 :

| Fichier | Vecteurs | Ce qu'il exerce |
| --- | --- | --- |
| `add_objet` | 19 | naissance, cascade, point de clic, photos, aucune place libre, carnet, refus |
| `add_ornement`, `add_sticker` | 11, 8 | tiers de page, rapport, hauteur qui commande, photos, clic |
| `paste_objet` | 18 | même planche (+4 mm), autre planche, pli (retenu des deux côtés), objet tourné, photos, ornement, sticker |
| `duplicate_objet`, `nudge_objet` | 12, 16 | décalage, butée du pli, objet tourné, `inchange` au butoir, refus |
| `set_objet`, `set_objet_texte`, `remove_objet` | 11, 10, 8 | remplacement, même texte, ornement/sticker, dernier objet |
| `gardes_de_pose` | 24 | chaque planche de la fixture `objets`, atelier (octo, carnet…), corse, mauritanie, deux pages |
| `page_de_pose`, `gauche_collee` | 12, 20 | la page collée dans la couverture |
| `cote_de`, `retenir_au_pli`, `hors_marge` | 5, 17, 9 | pli, rotation 17,5°/30°/33°/45°/90°/180° |
| `tailler` | 21 | les quatre poignées, rotation, rapport imposé, butée de 4 mm |

La fixture `albums/objets.json` est neuve (six planches : vide, duo, quad chargé d'un bloc,
d'un bloc tourné, d'un ornement tourné et d'un sticker, carnet, solo à objets tournés, planche
figée). **Mutation vérifiée** : un décalage de copie changé de 4 à 5 mm fait rougir 14
vecteurs nommés ; `retenir_au_pli` côté droite avec `max` au lieu de `min` en fait rougir 12.
Retirés, le gate est vert.

**Tolérance nommée.** Pour les gestes qui tournent une boîte (`add_*`, `paste_objet`,
`duplicate_objet`, `nudge_objet`, `gardes_de_pose`, `retenir_au_pli`, `tailler`), `parite.rs`
accepte 1e-9 d'écart (`tolerance()`), parce que V8 et la libm de l'OS ne donnent pas toujours
le même dernier bit de `sin`/`cos`, et que le TypeScript convertit les degrés avec
`(a * π) / 180` là où Rust fait `to_radians`. **Sur ce Mac, les 580 vecteurs passent à
l'égalité exacte** (essayé avec une tolérance de zéro) ; la tolérance protège Windows et
Linux. Les autres gestes restent comparés au bit.

## Écarts au TypeScript, et cas non couverts (V2-s2)

15. **(Corrigé en V2-s3, voir plus bas.)** ~~La rotation est jugée à l'envers pour le
    recouvrement des photos, dans l'app, et `edition` fait pareil.~~ Texte d'origine : `scene.ts::corners` tourne dans le repère de l'écran (`-angle`),
    et `edits.ts` lui passe des boîtes en repère moteur : un bloc de +30° est testé contre les
    photos comme un bloc de −30°. Seul `horsDesPhotos` est touché (naissance et collage d'un
    objet tourné près d'une photo) : `retenirAuPli` et `coteDe` ne lisent que des `x`, que la
    symétrie laisse intacts. Le moteur (`scene::recouvre`, le linter, le PDF) tourne dans le
    bon sens. `hors_des_photos` appelle donc `recouvre(r, -angle, …)`, pour que Rust et app
    écrivent le même album (vecteurs `paste_objet-14` et `-15` : la photo au-dessus déplace un
    bloc qu'elle ne touche pas, la photo en dessous ne déplace pas un bloc qu'elle recouvre).
    Les deux appels à `recouvre` d'`App.tsx` (le message « encombrée ») ont le même défaut.
    **À trancher** : corriger `horsDesPhotos` des deux côtés (un seul changement de signe, plus
    `npm run parite`). Le test `le_typescript_juge_la_rotation_a_l_envers_et_edition_l_imite`
    garde le désaccord visible.
16. **Refus au lieu de « rend l'album tel quel »**, codes stables : `spread_out_of_range`
    (planche), `object_out_of_range` (index d'objet), `not_a_text_block` (`set_objet_texte`
    sur un ornement ou un sticker), `invalid_ratio` (`add_ornement`/`add_sticker` : rapport
    nul, négatif ou non fini, que le TypeScript laisse devenir une largeur infinie),
    `not_finite` (`x`, `y`, `w`, `h`, `angle`, `dx`, `dy`, page, cases, point), `glued_page`,
    `unknown_ornament`, `unknown_sticker`. Un même texte (`set_objet_texte`) ou un appui qui ne
    déplace rien (`nudge_objet`) restent `Ok` du même album, comme le TypeScript.
17. **Rien n'est contrôlé par `set_objet`**, comme en TypeScript : ni taille minimale, ni pli,
    ni marge, ni cohérence du contenu (un sticker peut devenir un bloc). Le plancher de
    4 mm n'existe que dans `tailler` (le geste de la poignée) et dans `pressePapier.lire`
    (qui valide ce que le presse-papier apporte). **L'outil MCP de V2-s3 devra valider** :
    taille positive, et prévenir au pli (`traverse_le_pli`) et à la marge (`hors_marge`),
    comme l'écran le fait avant d'appeler le geste.
18. **`pressePapier.lire` n'est pas porté.** Il reconstruit un objet champ par champ depuis
    du JSON arbitraire ; `serde` fait la même chose au chargement (`Objet` ignore ou refuse ce
    qu'il ne connaît pas), et une IA ne passe pas par le presse-papier. `paste_objet` prend un
    `Objet` déjà lu. La règle de `COTE_MIN` (4 mm) de `lire` n'y est donc pas.
19. **Le double retournement de `gardesDePose`** est refait à l'identique (moteur → écran →
    moteur) : les nombres écrits dans l'album sont ceux de l'app, au bit. Le vecteur
    `gardes_de_pose` compare la fonction Rust au TypeScript, qui lit le dump de géométrie
    (`geometrie.fixture.json`) : un gabarit dont le dump diverge du moteur rougit ici aussi.
    **Seul le format 210 × 210 (fond perdu 3) est dans ce dump** : un autre format ne peut pas
    être vectorisé (`géométrie non chargée`), et n'a que le test Rust
    `les_gardes_de_pose_suivent_le_format_de_l_album`.
20. **`tailler` est dans le repère de l'écran**, comme l'original (origine en haut, `dy` vers
    le bas, poignée 0 = haut gauche). Un appelant en repère moteur convertit avec
    `retourner_boite` à l'aller et au retour. Sa poignée hors de 0 à 3 est un `None` côté
    Rust, une exception côté TypeScript : sans vecteur. L'outil MCP n'en a probablement pas
    besoin (il dira la boîte entière) ; il est là parce que la parité le tient.
21. **Le pack d'essai du moteur est refusé par `poser_sticker`** (comme le sélecteur ne le
    propose pas), mais pas par `add_sticker`, qui, comme en TypeScript, accepte n'importe quel
    pack et identifiant : un sticker inconnu s'exporte (le moteur le signale au prévol,
    `sticker_inconnu`) au lieu de tomber. **Un identifiant d'`add_ornement` inconnu aussi.**
    Seules les trois fonctions `poser_*` vérifient le catalogue.
22. **Le profil d'impression se réduit à `pages_simples`.** `pageDePose` et `gaucheCollee`
    reçoivent un `{pages_simples}` ou rien ; Rust prend un `bool`. Où l'outil MCP lira ce
    drapeau (`printer::Profil`) est à décider en V2-s3 ; sans profil, `false` (rien n'est
    refusé), comme le TypeScript.
23. **Un objet de type `carte` se colle et se duplique comme les autres** (le contenu n'est
    jamais lu), mais aucun vecteur n'en porte : la carte n'a pas de rapport ici, et son
    dessin dépend du `voyage.json`.

## Le gate, V2-s2

`cargo clippy` est installé (`rustup component add clippy`, 0.1.97) ; `check.sh` n'en lance
toujours aucun. `cargo clippy -p booklibre-core -p booklibre-mcp --all-targets` rend une centaine
d'avertissements (36 en bibliothèque, 64 avec les tests), **tous dans du code qui précède V2** (le moteur, et trois dans le crate MCP de
la V1 : `outils.rs:118` `sort_by`, `outils.rs:515` emprunts inutiles, `racines.rs:226/246`
`clone` d'une tranche, `tests/serveur.rs:325` `len() > 0`). Rien de V2-s1 ni de V2-s2 ne
reste, à un `#[allow(clippy::too_many_arguments)]` près sur `add_ornement` et `add_sticker`,
dont la signature à huit arguments est celle d'`edits.ts`.


---

# V2-s3 : les outils MCP, l'historique, le repère

Ce que la session a fait : tout `crates/booklibre-mcp` (49 outils, `apply_edits`, historique
`undo`/`redo`/`history`, repère haut gauche, erreurs à code, prévol en anglais, un prompt et une
ressource), deux correctifs qui touchent l'app (rotation, titre du livre), les quatre avertissements
clippy de la V1. `docs/mcp.md` est la documentation de référence (conventions, outils, exemples).

## Le nombre d'outils, et pourquoi à plat

**49 outils**, un par geste, plus `apply_edits`. Au-dessus des 40 envisagés, **j'ai gardé le plat**
et tranché ainsi :

- *Pour* : un modèle trouve `swap_photos` ou `lock_spread` par son nom ; chaque outil a ses
  arguments, son schéma, ses refus ; `apply_edits` reprend **exactement les mêmes noms** (`op`),
  donc un seul vocabulaire à apprendre. Regrouper (`edit_photo` avec un `action`, `edit_object`…)
  met des arguments de formes différentes derrière un champ qui les choisit : c'est là que les
  modèles se trompent (arguments d'une autre action, champs ignorés en silence).
- *Contre* : `tools/list` pèse environ 60 Ko, dont 22 Ko pour le schéma de `apply_edits`, qui
  recopie celui de chaque opération. Les clients qui chargent les outils à la demande (Claude Code)
  ne paient pas ce prix à chaque tour ; un client qui les charge tous le paie une fois par session.
  **Si ça gêne**, le remède est de resserrer le schéma de `apply_edits` (champ `op` seul et les
  arguments décrits dans les outils), pas de regrouper les outils.
- Les seules fusions faites, parce qu'elles sont naturelles et sans argument de travers :
  `lock_spread` (verrouiller *ou* déverrouiller, idempotent, au lieu du basculement du TypeScript),
  `date_captions` (`enabled: true|false`), `set_background` (`target: page|all_pages|cover`),
  `set_half_title` / `set_colophon` (`enabled`), `update_object` qui porte aussi le texte
  (`set_objet_texte` n'a pas d'outil à part).

Renommés par rapport à la V1 : `set_title` devient `rename_album`, `set_caption` se scinde en
`set_photo_caption` et `set_chapter_title`, `set_page_background` devient `set_background`,
`compatible_layouts` devient `list_layouts` (même note de fidélité, plus la liste des gabarits
acceptés, 30 par défaut). Les noms V1 n'existent plus : la V1 n'a jamais été publiée.

## Les garde-fous décidés, et où ils vivent

| Garde-fou | Où | Code |
| --- | --- | --- |
| `change_layout` n'accepte que `template_choices` ; `vide`, `texte`, `garde`, `colophon` refusés (ils effacent les photos) ; un gabarit plus petit lâche les photos de queue et les nomme | serveur (`ops.rs`) | `layout_not_allowed`, `unknown_layout` |
| `rescue_photo` refuse une page de texte comme `near_spread`, saute les pages de texte voisines, jamais la planche 1 | **serveur seulement** | `text_page` |
| `add_photo` et `move_photo` refusent aussi une page de texte, **même vide** (le noyau ne refuse que celles qui portent du texte) | serveur | `text_page` |
| `update_object` : taille finie et > 0 ; pli et marge n'avertissent que | serveur | `invalid_size`, avertissements |
| `set_crop`, `set_adjustments`, `set_cover` : valeurs hors bornes refusées, pas rognées | serveur | `invalid_argument` |
| `set_page_text` : seulement le gabarit `texte` | serveur | `not_a_text_page` |
| `pages_simples` lu du profil d'imprimeur (`printer`, Cloudprinter par défaut) | serveur | `glued_page` |

## Le correctif de rotation (commit « Rotation : un bloc tourné… »)

`horsDesPhotos` (`edits.ts`) et le test de « planche encombrée » d'`App.tsx` passaient un angle
moteur à `scene.ts::recouvre`, qui tourne dans le repère de l'écran. **Un seul changement de signe**
des deux côtés : `recouvre(r, -angle, p, 0)` en TypeScript, `recouvre(r, angle, p, 0.0)` en Rust.
Seuls les vecteurs `paste_objet-14` et `-15` ont changé (leurs notes inversent leur verdict : la
photo du dessus ne déplace plus un bloc de +30°, celle du dessous le déplace). Le test Rust
`un_bloc_tourne_est_juge_contre_la_bonne_zone` prouve les deux cas contre `scene::recouvre`, la
vérité du moteur ; vitest, `npm run parite`, `tsc` verts.
**Effet pour l'utilisateur de l'app** : un bloc tourné collé près d'une photo se place désormais
là où le recouvrement est vrai ; l'ancien comportement déplaçait un bloc qui ne touchait rien et
laissait un bloc qui en recouvrait une. Pas de migration : seules des positions futures changent.

## Ce que V2-s3 tranche des écarts précédents

- **4** (`changeTemplate` vers un gabarit sans case efface les photos) : `change_layout` n'accepte
  que `template_choices` ; le noyau reste fidèle à l'app.
- **5** (`rescuePhoto` n'écarte pas une page de texte) : refusé côté serveur (écart 24).
- **6** (`setSpreadText` et `setReglage` sans validation) : `set_page_text` exige le gabarit
  `texte`, `set_adjustments` exige une photo montrée (planche ou couverture).
- **7** et **15** : corrigés (titre du livre, rotation).
- **17** (`set_objet` ne contrôle rien) : `update_object` valide la taille et avertit au pli, à la marge,
  sur une photo, sur un texte qui déborde.
- **21** (pack d'essai) : `add_sticker` passe par `poser_sticker`, qui refuse un identifiant inconnu et
  le pack d'essai.
- **22** (`pages_simples`) : lu du profil d'imprimeur (`printer`, Cloudprinter par défaut).
- **9** (`insert_spread` en `isize`) : l'outil expose « après la planche N » (0 = en tête).

## Écarts nouveaux (suite de la numérotation)

24. **`rescue_photo` n'a pas le même garde-fou dans l'app.** Le serveur refuse une page de texte ;
    le TypeScript (`rescuePhoto`) l'accepte toujours et le noyau `edition::rescue_photo` aussi, pour
    que la parité ne bouge pas. Le serveur refait la boucle des trois planches candidates avec
    `edition::add_photo`, qui rend les mêmes planches en dehors des pages de texte. À trancher :
    porter le refus dans `edits.ts`, le noyau et les vecteurs (un commit), ou le laisser au serveur.
25. **`add_photo` et `move_photo` refusent une page de texte vide**, ce que l'app laisse faire (la
    page devient une planche de photos, son `text` vide restant dans le fichier). Même remarque.
26. **Le prévol garde ses phrases en français.** Les clés sont anglaises, `cause` et `remedy` sont
    les phrases de référence du moteur ; `message_codes` donne les mêmes en codes et valeurs, et
    l'anglais complet vit dans `moteur.ts` de l'app. Porter la table anglaise en Rust (une cinquantaine
    de codes) est le remède ; non fait.
27. **`list_reserve` sans `spread` lit `thumbs.json`** pour voir les photos retirées à la main
    (`removed_by_hand`), comme la vue de tri de l'app ; un album composé depuis des fiches (sans
    vignettes) ne voit que la curation. `add_photo`, `place_photo` et `rescue_photo` prennent
    leur point focal dans cette même liste : une photo que ni la curation ni les vignettes ne
    nomment est `unknown_photo`.
28. **Les mentions sous les photos** (`legende::poser_mentions`) sont recalculées en fin de lot
    quand une opération a changé les photos (`add_photo`, `move_photo`, `place_photo`,
    `rescue_photo`, `fill_empty_slots`) et que l'album a un réglage de légendes et ses originaux.
    L'app le fait par la commande `mentions_photos` ; ici c'est la même fonction du noyau.
29. **`apply_edits` exclut `set_theme`** (il copie des polices à côté de l'album : un lot tout ou
    rien ne peut pas défaire un fichier), `recompose_album`, `compose_album`, `export_pdf`, `undo`,
    `redo`. `restore_spread`, `date_captions` et `fill_empty_slots` y sont : ils lisent le disque
    (`album.origin.json`, les originaux, les vignettes) sans y écrire.
30. **`restore_spread` apparie par position**, comme `reprise::spread_origine` (le même code que
    « Rendre à l'automatique » de l'app) : une planche insérée à la main peut être appariée à une
    planche de la composition qui avait disparu à son rang, et reçoit sa version. Le refus
    `inserted_by_hand` n'existe que quand aucune planche d'origine ne correspond.
31. **`set_cover` ne règle ni la photo de quatrième, ni sa taille, ni la police du dos**
    (`back_photo`, `back_police`, `back_taille_pt` du modèle) : à ajouter si une IA en a besoin.
    Une police propre à un bloc (`Objet::police`) n'a pas d'outil non plus.
32. **Le fond de couverture passe par `set_background`** (`target: cover`), pas par `set_cover` ;
    `set_cover` remplace le titre, le sous-titre, le texte de quatrième et la photo.
33. **L'historique n'est plus compatible avec celui de la V1** : l'index (`index.json`) et les
    instantanés (`s-<id>.json`) remplacent les `avant-<horodatage>.json`. Les anciens instantanés
    sont repris dans la pile d'annulation à la première lecture (outil `earlier version`), mais un
    serveur V1 ne lira pas l'historique d'un serveur V2.
34. **`apply_edits` plafonne à 100 opérations** (le schéma n'a pas de plafond, le serveur oui).
35. **Les entiers du schéma ont `minimum: 0`** (le type Rust est `usize`), pas 1 : `0` est refusé
    avec un message qui dit « à partir de 1 », pas par le schéma.
36. **`view_spread` rend `box` (repère des outils) à la place de `rect_mm`** dans sa légende : même
    information, même repère que `read_spread`. La V1 était en repère moteur sans le dire.
37. **Le serveur ne vérifie pas la cohérence d'un sticker ou d'un ornement posé par `update_object`**
    (largeur et hauteur libres, comme l'app : l'écart 17 tient). Un rapport déformé s'imprime
    déformé ; `add_ornament` et `add_sticker` gardent le rapport du dessin.

## Le gate, V2-s3

`cargo clippy -p booklibre-mcp --all-targets` n'avertit plus sur le crate MCP (les avertissements
restants sont ceux du moteur, antérieurs à V2). `check.sh` n'en lance toujours aucun.


---

# V2-s4 : le vrai rendu, la couverture, l'encre

## L'audit de licence de `hayro` (avant la première ligne)

`hayro 0.10.0` (Apache-2.0 OR MIT, `rust-version` 1.92 ; la chaîne du Mac est la 1.97.1, le dépôt ne
déclare aucun `rust-version`). `cargo add` ajoute **34 crates (36 versions)** à `Cargo.lock` : `hayro`, `hayro-syntax`,
`hayro-interpret`, `hayro-font`, `hayro-cmap`, `hayro-ccitt`, `hayro-jbig2`, `hayro-jpeg2000`,
`hayro-postscript`, `vello_cpu`, `vello_common`, `peniko`, `kurbo`, `color`, `fearless_simd`(+macros),
`glifo`, `skrifa` 0.49 et 0.50, `read-fonts` 0.46 et 0.47, `font-types`, `polycool`, `pic-scale`, `pxfm`,
`brotli`(+decompressor, `alloc-no-stdlib`, `alloc-stdlib`), `euclid`, `guillotiere`, `ab_glyph_rasterizer`, `arrayvec`, `bytemuck_derive`,
`zlib-rs`, `linebender_resource_handle`. Licences lues dans `cargo metadata` : MIT, Apache-2.0,
`MIT OR Apache-2.0`, `Zlib`, `Zlib OR Apache-2.0 OR MIT`, `BSD-3-Clause OR Apache-2.0`,
`BSD-3-Clause` et `BSD-3-Clause AND MIT` (brotli) : **rien de copyleft**, tout est dans `accepted` d'`about.toml`. `cargo about generate --fail -m
crates/booklibre-mcp/Cargo.toml -c about.toml about.hbs` sort 0. (`cargo add` a aussi monté `syn` de
3.0.3 à 3.0.10 dans `Cargo.lock`, sans conséquence.) **Pas de repli** (`sips`, maquette seule) : hayro
rend correctement (voir plus bas).

**NOTICES.md** : non régénéré, **comme pour `rmcp`** (décision de la V1) : le serveur n'est ni dans
le DMG, ni dans le MSI, ni dans la variante Store ; il s'installe par `cargo install` depuis les
sources. Le jour où il entre dans un binaire distribué, `scripts/notices.sh` couvre tout le workspace et
reprendra `rmcp`, `tokio` et `hayro` d'un coup.

## Le chemin de rendu choisi

Le noyau ne savait rendre que l'album entier (`render_print_pdf`). Ajout de
**`print::render_spread_pdf(dir, album, index, dpi, out)`** : une planche, entière (les deux pages et le
fond perdu, **jamais découpée**, quel que soit le profil), par les mêmes `PdfWriter::add_spread` et
`print_asset` que l'export, donc mêmes polices, fonds, ornements, stickers, recadrages et réglages.
`print_asset` est devenu `print_asset_a(…, dpi)` (`print_asset` l'appelle à 300) : **les octets de
l'export ne changent pas** (même fonction, même constante). Le PDF de regard est à **150 dpi** (300 pour un
zoom) : un original déjà sous cette résolution passe tel quel, les autres sont réduits ; c'est ce qui
rend le premier regard rapide. Ce PDF ne se note jamais au manifeste et n'est jamais envoyé.

Le serveur (`rendu.rs`) garde le PDF dans `.booklibre-mcp/cache/<empreinte>-s<n>-<dpi>dpi.pdf`, sous
l'empreinte d'`album.json` (`export::empreinte_album`) ; tout fichier d'une autre empreinte est
**purgé** à l'appel suivant : une édition invalide, et le dossier garde un seul état. `hayro` rastérise
avec `render_into` et une transformation à nous (échelle × translation de la région × transformation
initiale de la page), ce qui donne le zoom sans rendre la feuille entière puis la rogner : un détail de
60 × 40 mm sort en 2000 × 1333 px sans passer par une image de 14 000 px. Le PNG n'est pas gardé.
La couverture passe par `cover::render_cover_pdf` (profil au choix, Cloudprinter par défaut), mis en cache
sous l'empreinte et le profil ; l'encre de `export_pdf` se mesure sur `album-cover.pdf` qu'il vient
d'écrire (800 px de large), ou, chez un imprimeur à un seul fichier, sur le rendu de la feuille à plat.

## Temps mesurés (release, Mac de dev, copie `MCP essai-copie`, 94 pages)

| Appel | Temps |
| --- | --- |
| `view_spread` planche 2, premier rendu (une photo, une légende) | 0,30 s |
| idem, deuxième appel (PDF en cache) | 0,05 s |
| `view_spread` planche 5, premier rendu / en cache | 0,10 s / 0,03 s |
| `view_spread` avec `zoom` 120 × 80 mm (300 dpi), premier rendu | 0,15 s |
| `view_spread` `mode: "mockup"` | 0,01 s |
| `view_cover`, premier rendu / en cache | 0,28 s / 0,13 s |
| `export_pdf` (94 pages, 61 Mo, couverture comprise, encre mesurée) | 7,6 s |

Les originaux de cette copie sont des JPEG de quelques mégapixels : un album de RAW ou de photos de 45 Mpx
paiera le décodage au premier regard de chaque planche (la même chose que l'export, à une planche près),
puis plus rien tant que l'album ne change pas. L'encre de la couverture de cette copie : **48,8 %**, le
chiffre de `.albums/mesure-couv` (journal du 21/09).

## Vérifié à l'œil

PNG regardés : planche 5 (la photo en portrait, bien cadrée, le reste de la feuille blanc, comme le
PDF), planche 2 (photo à droite, légende de chapitre « Goussainville, 24 February 2019 » en bas à
gauche, **dans la bonne police**), couverture (l'âne, le titre et le sous-titre en blanc ombré, le dos
avec « Mauritania 2019 » à la verticale, le plat de dos blanc), zoom (les lampadaires et le panneau
« AEROPORT », net à 300 dpi). La maquette de la planche 5 montre la même photo au même endroit, avec
le cadre pointillé de la coupe, le pli et le numéro de case.
Limites vues : le rendu réel ne montre pas le trait de coupe ni le pli (la maquette, oui) ; il montre
en revanche ce qui s'imprime. Le texte de la page de droite d'un test (« HELLO WORLD ») est rendu :
le test mesure de l'encre dans la page, aucune dans un coin de fond perdu.

## Tests

`tests/serveur.rs` : `le_vrai_rendu_d_une_planche_porte_les_photos_le_texte_et_le_zoom` (largeur
1600, rapport de la feuille, texte annoncé `REAL RENDER`, **de l'encre dans la page de texte** d'un
album de photos fabriquées, aucune dans un coin du fond perdu, zoom de 2000 px sur le long côté et
`300 dpi`, refus d'une région hors feuille, d'un `w` négatif, de `zoom` en maquette, d'un `mode`
inconnu, maquette dite `MOCKUP`), `le_rendu_se_garde_par_empreinte_et_se_refait_apres_une_edition`
(`Rendered`, puis `From the cache`, un fichier ; une édition purge et refait ; un zoom ajoute le PDF à
300 dpi), `la_couverture_se_regarde_et_son_encre_se_mesure` (couverture à photo : plus de 5 % d'encre,
pas d'avertissement, `cover_ink_percent` dans `export_pdf` ; **couverture vidée : moins de 1 %,
`cover_nearly_blank` dans `view_cover` et dans `export_pdf.warnings`**). Un rendu impossible
(album de fiches) retombe sur la maquette en le disant (`les_outils_de_lecture`) et ne laisse aucun
dossier `.booklibre-mcp`.

## Écarts tranchés

24-25. **Une page de texte ne reçoit aucune photo, vide ou non**, partout : `estPageDeTexte` dans
    `edits.ts` (`addBlocker`, `moveBlocker`, `rescuePhoto` qui passe à la voisine), `est_page_de_texte` dans le
    noyau, avec **vecteurs régénérés** (`npm run parite`, 5 fichiers, 7 cas neufs : page de texte vide et garde
    vide en cible d'`add_photo`, de `move_photo` et de `move_blocker`, en ancre et en voisinage de
    `rescue_photo`). Le serveur n'a plus sa copie de la règle (il appelle celle du noyau) ni sa boucle de
    sauvetage (il appelle `edition::rescue_photo`) ; il garde son code `text_page`. Le commit touche l'app.
    Une page blanche (`vide`) reste une cible : on en fait un solo.
26. **Le prévol en anglais, en Rust** : `en_phrases.rs` copie `PHRASES_EN` (60 phrases) et `TEXTES_EN`
    (11 notes et réserves) de `moteur.ts` ; `en.rs` remplit les trous avec `phrase.valeurs` avant de
    renommer les clés. `cause`, `remedy`, `caveats` et `notes` sortent en anglais. Un code inconnu ou une
    valeur manquante **garde le français** (jamais « {ppi} » à l'écran). Tests : chaque code de
    `prevol::PHRASES` a sa phrase anglaise, chaque trou est une valeur que le moteur donne pour ce code, pas
    de phrase sans code, chaque note et chaque réserve des profils a sa traduction. **Reste à la main** : un
    mot changé dans `moteur.ts` se change dans `en_phrases.rs` (aucun test ne compare les deux textes).
    Les remèdes parlent des écrans de l'app (« in Send », « in Format ») : dit dans `NOTE_PREVOL`.
27. **`list_reserve` sans `thumbs.json`** : la photo retirée à la main se déduit de **`album.origin.json`**
    (la composition d'origine, jamais réécrite) : une photo qu'elle montrait, que le livre ne montre plus
    et que la curation ne nomme pas. Cumulé avec les vignettes quand elles existent. Test sur la fixture de
    fiches (sans `thumbs.json`) : retirée, vue, remise par `add_photo`. **Limite** : un album sans
    `album.origin.json` (composé avant lui) et sans vignettes ne voit toujours que la curation.
31. **`set_cover` règle la quatrième** : le modèle porte `back_photo` (photo, position, taille), `back_taille_pt`
    et `back_police`. Ajoutés : `back_photo` (chemin ou `none`), `back_photo_position` (top, center, bottom),
    `back_photo_size` (small, medium, large), `back_focal_x`, `back_focal_y`, `back_zoom`,
    `back_font_size_pt` (6 à 48, 0 = automatique). Changer seulement la photo garde la place et la taille.
    **Reste sans outil** : `back_police` (et la police propre à un bloc), parce qu'elle suppose de copier
    un fichier de police à côté de l'album, ce qu'aucun outil ne fait.

Les autres écarts (1 à 23, 28 à 30, 32 à 37) restent notés plus haut, inchangés.

## Le gate, V2-s4

`cargo clippy -p booklibre-mcp --all-targets` n'avertit rien dans le crate MCP. `check.sh` n'en lance
toujours aucun.

## V2-s5 : les corrections (vérification à froid et essai Claude Code, 8/10)

Chaque point, ce qui a été fait, et pourquoi quand ce n'est pas la lettre.

1. **Écritures concurrentes.** `ecriture::verrouiller` : un verrou par chemin canonique dans le processus
   (ensemble de chemins + `Condvar`) et un verrou de fichier `.booklibre-mcp/lock` (`std::fs::File::try_lock`,
   stable depuis la 1.89, donc aucune dépendance), tenus de la lecture de l'album jusqu'après l'écriture de
   l'index, relâchés à la chute du garde. Attente de 120 s au plus, puis `album_busy`. `retoucher`, `annuler`,
   `refaire` et `recompose_album` le prennent ; `export_pdf` ne le tient que le temps de sa migration (un
   export dure, n'écrit pas `album.json`). Le fichier provisoire de l'index porte le pid et un compteur.
   Tests stdio : dix `add_text_block` envoyés d'un coup, dix « ok », dix objets, dix entrées d'historique ;
   deux serveurs (deux processus) sur le même album, cinq appels chacun, dix « ok » et dix objets.
   Avant le correctif, le test ne tenait pas (3 « ok », 1 objet, 7 `io_error`) : je ne l'ai pas rejoué
   rouge à la main, le correctif et le test sont arrivés dans le même commit.
2. **Un échec n'écrit rien, migration comprise.** `booklibre_core::build::migrate_album_in_memory`
   (la migration, sans écriture) ; `migrate_album_folder` l'appelle puis écrit, comme avant. `preparer` migre
   en mémoire ; seule une écriture qui réussit et change l'album écrit (l'instantané garde le fichier ancien).
   Réponse : `migrated_from_schema: <ancien>`. `recompose_album` et `export_pdf`, qui font lire le disque au
   moteur, migrent sur disque et le disent ; `recompose_album` remet l'`album.json` d'avant en cas d'échec.
3. **Bornes.** `invalid_value` avec les bornes dites : taille 1 mm à 2 feuilles, coin à une feuille de la
   planche, `size_pt` 1 à 500, `dx` et `dy` d'un `nudge_object` à une feuille, angle fini ramené dans
   [-180, 180] (450 devient 90). Les focales et zooms de `set_crop` et `set_cover` l'étaient déjà
   (`invalid_argument`, 0 à 1 et 1 à 4). **Choix des plafonds** : `size_pt` 500 est de moi (le plan ne le dit pas).
4. **Parité.** Deux vecteurs `set_slot_crop` : focal `[1.7, -0.3]` et `[0.95, 0.5]`. La mutation
   `focal[0].clamp(0.0, 0.9)` fait rougir `set_slot_crop-3` et `-4`.
5. **Encre de couverture.** Enquête : pas de cache (l'empreinte couvre `cover`, et `export_pdf` rend de
   neuf) ; la mesure était **légitimement saturée** : elle comptait les pixels non blancs de la feuille,
   donc une photo pleine page donne la même part quelle que soit la photo. Nouvelle mesure : part de la
   surface de chaque panneau (quatrième, dos, première, dans la coupe) qui s'écarte du **fond uni** (le fond
   de la couverture, ou le blanc), tolérance 8 par canal. `cover_ink_percent` (les trois), `front_ink_percent`,
   `back_ink_percent`. Test : deux photos différentes donnent la même encre de première (> 90, écart < 1), et
   c'est dit dans la doc ; un texte de quatrième fait bouger la quatrième et le total ; un fond de couleur sans
   rien dessus mesure ~0 sur la première et **n'avertit plus** `cover_nearly_blank` (un fond choisi est un
   parti pris). **Écart** : sur papier blanc l'avertissement reste sous 5 %, mais ce 5 % est maintenant celui des
   panneaux et non de la feuille entière (fond perdu compris).
6. **Couleurs.** `#rrggbb` ou `rrggbb`, partout où l'outil prend une couleur d'encre ou de fond (`couleur()`
   rend toujours `#rrggbb` minuscule) ; schémas et message d'erreur le disent.
7. **`change_layout`** : `empty_page` (avec `page`) quand une page n'a ni photo, ni texte, ni objet (lu dans la
   scène, donc la légende de chapitre, un bloc, un sticker comptent). `list_layouts` : `left_page_photos`,
   `right_page_photos`, `pages_without_photo`.
8. **`low_resolution`** (ppi effectif et plancher du profil par défaut) sur `set_cover`, `place_photo`,
   `add_photo`, `change_layout`, `set_crop`. Le calcul est celui du prévol : `prevol::ppi_de`, `ppi_des_cases`,
   `ppi_de_la_couverture`, que le prévol appelle lui-même. `read_spread` : `effective_ppi` par case. Rien
   quand les originaux ne sont pas sur le disque (comme le prévol).
9. **`renumbered`** sur `move_spread`, `insert_spread`, `remove_spread`, `duplicate_spread`.
10. **Titre de couverture** : le modèle (`Cover`) ne porte ni police, ni taille, ni couleur, ni position du
    titre de couverture (seulement `title`, `subtitle`, `back_text`, `fond`, `back_*`). Rien exposé, noté dans
    la doc. La face des titres est celle de l'album (`police_titres`, via `set_theme`).
11. **`view_album`** : planche-contact de maquettes (vignettes, sans polices), quatre par ligne, 24 planches
    par image, numéro sur chaque tuile, `from`, `to`, `page`. Rapide, mais **maquette** : le vrai rendu reste
    `view_spread`.
12. **`find_photos`** : date (intervalle, EXIF lu sur les originaux), nom, légende, chapitre ; planche et case,
    ou `reserve: true`. Les filtres de légende et de chapitre écartent la réserve ; un filtre de date écarte
    (et compte dans `unknown_date_skipped`) les photos sans date fiable ou sans original sur le disque.
13. **`history`** : `steps` dans l'ordre du temps (faites, puis défaites), `next_undo`, `next_redo`.
    `undo` et `redo` (anciennes clés) restent, du plus récent au plus ancien.

Outils : **52** (`view_album`, `find_photos`).

# V2-s6 : la dernière passe (vérification à froid CONFIRMED, essai Claude Code 7,5/10)

TDD : les neuf tests sont écrits d'abord (huit rouges ; le neuvième, l'échec de `recompose_album`, ne se
rougit pas à la main : l'ancien code écrivait déjà les mêmes octets, seul le chemin change).

1. **Historique après un arrêt.** `instantane`, `annuler`, `refaire` et `retirer_instantane` ne suppriment
   plus un fichier d'instantané qu'**après** `sauver` l'index. Un arrêt entre les deux laisse des restes, jamais
   une entrée sans fichier. Un instantané manquant (anciens arrêts, effacement à la main) est **sauté, dit**
   (`skipped`, avec l'id, l'outil, la raison) et l'entrée quitte l'historique ; s'il ne reste rien d'utilisable,
   `nothing_to_undo` / `nothing_to_redo` dit combien d'entrées ont été écartées. Un fichier présent mais
   illisible reste `album_unreadable` (ce n'est pas un manque). Les `index.json.*.tmp` et les `s-*.json` que
   l'index ne nomme pas, de plus de cinq minutes, sont retirés à la prise du verrou (`nettoyer_les_restes`).
   **Non testé** : l'arrêt lui-même (tuer le processus entre deux instructions) ; le test pose les états qu'un
   arrêt laisse (index qui nomme un fichier absent, provisoire ancien) et la règle d'ordre se lit dans le code.
2. **`recompose_album` en échec** remet `album.json` par un fichier provisoire renommé (`ecriture::remettre`),
   comme l'écriture normale. Le test vérifie octet pour octet, aucun `*.tmp`, aucun instantané qui reste.
3. **`export_pdf` tient le verrou tout l'export.** Le moteur rend l'intérieur et la couverture **depuis le
   disque** (`render_print_pdf` et `render_cover_pdf` relisent `album.json`) : il n'y a pas de rendu depuis
   l'état en mémoire à appeler sans toucher au noyau, et c'est la seconde option du brief qui s'applique.
   L'album est lu une fois sous le verrou, les deux fichiers, l'encre, le prévol et `export.json` en viennent.
   **Coût** : une écriture lancée pendant un export attend sa fin, jusqu'à 120 s (`album_busy` au-delà ; un
   gros album à plusieurs centaines de pages peut dépasser) ; les lectures ne bloquent pas. L'app, elle, n'est
   pas tenue par ce verrou (un album ouvert dans l'app est refusé avant, pas pendant).
   Test : un export, un `set_crop` et un `rename_album` partent ensemble ; les deux entrées du manifeste ont la
   même empreinte et c'est celle d'un état de l'album. **Limite** : ce test passerait aussi sur l'ancien code
   dans la plupart des entrelacements (le défaut est une course) ; il tient l'invariant, pas la course.
4. **`dry_run` / `preview`** sur les 33 outils d'édition (`Sur<T>` porte les deux champs), `apply_edits`,
   `set_theme` et `recompose_album` (`dry_run` seul). À blanc : pas de verrou, pas d'instantané, pas de
   migration, pas de police posée (`set_theme` appelle `decrire_polices` au lieu de `poser_polices_atomique`).
   `retoucher` rend l'album d'avant et d'après ; `essai::comparer` fait le diff (début et fin communs des
   planches écartés, comparaison deux à deux entre les deux, feuilles à chemin 1-based, 60 changements au
   plus) ; `essai::apercu` rend les planches touchées (3 au plus) par `rendu::planche_a_blanc`, un PDF dans le
   dossier temporaire du système, sans cache ni trace dans l'album. `preview` sans `dry_run` : `invalid_argument`.
   `recompose_album` à blanc travaille sur une copie des fichiers de tête de l'album (hors PDF) dans le
   dossier temporaire : il rend le résumé (planches, planches gardées, format), pas de diff champ par champ, pas
   d'aperçu. **Écart** : l'aperçu de couverture n'existe pas (le brief dit « planches touchées »).
5. **Ids stables.** Une entrée qui change de pile garde son id (`copier_courant(.., Some(id))`) ; son fichier
   prend un nom libre (`s-000007-1.json`). Les ids ne sont donc plus des numéros de fichier : l'`id` d'une
   entrée neuve est toujours supérieur à tous ceux déjà vus.
6. **`low_resolution` une fois.** Comparaison par photo du ppi (arrondi bas) d'avant et d'après le geste ;
   avertissement seulement si le ppi sous le seuil a changé (ou si la photo est nouvelle dans la planche).
   `effective_ppi` en champ discret sur `set_crop`, `place_photo`, `add_photo`. Même règle pour la couverture.
7. **`layout_changed`** sur `add_photo`, `remove_photo`, `place_photo` (aussi dans `apply_edits`) ; rien quand
   la planche a disparu. `move_photo` ne le dit pas (deux planches) : à décider si l'usage le demande.
8. **`place_photo` par classement.** Interprétation : `place_photo` prend toujours un `src` ; le classement est
   `list_reserve`, qui prend maintenant `slot`. Chaque candidat porte `effective_ppi` (mesuré en posant la photo
   dans une copie en mémoire : le chiffre que `place_photo` dira), `meets_min_ppi`, `original_rank` ; à rang
   proche (fenêtre de 4, déplacement de 3 au plus) un candidat qui tient le seuil passe devant. Les 24
   premiers candidats seulement sont mesurés (chaque mesure relit des en-têtes d'originaux) ; un ppi inconnu
   compte comme « tient ». Le `ppi` du noyau (`Candidate::ppi`) est retiré de la sortie au profit du nôtre.

Outils : **52** (aucun nouveau : `dry_run`, `preview` et `slot` sont des paramètres).
