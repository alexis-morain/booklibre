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

**Laissés à V2-s2** : `addObjet`, `addOrnement`, `addSticker`, `pasteObjet`,
`duplicateObjet`, `nudgeObjet`, `setObjet`, `setObjetTexte`, `removeObjet`, et la géométrie
de `scene.ts` (`retenirAuPli`, `horsMarge`, `tailler`, `recouvre`, `coteDe`).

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
7. **Titre du livre rogné.** `titreDuLivre` (`album.ts`) rend le titre de couverture
   **rogné** ; `cover::titre_du_livre` (moteur, utilisé pour le PDF) le rend **tel quel**.
   `edition` suit le TypeScript : un titre de couverture « ␠Un été␠ » écrit « Un été » sur la
   première ligne du faux-titre. Écart déjà présent entre l'app et le moteur, non corrigé ici.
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
