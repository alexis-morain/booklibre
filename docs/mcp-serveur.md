Extrait du CLAUDE.md le 2026-12-24. Chemins relatifs à la racine du projet.

# Le serveur MCP, côté code

## Le serveur MCP (feat/mcp, feat/mcp-v2)

**`crates/booklibre-mcp`, un binaire stdio sur `rmcp`** (SDK officiel, Apache-2.0, audité
avec son arbre avant la première ligne), qui ne dépend que de `booklibre-core` et, pour le vrai rendu,
de `hayro` (Apache-2.0 OR MIT, audité le 15/12 avant la première ligne, voir plus bas). Doc
publique : `docs/mcp.md` (servie aussi en ressource MCP `booklibre://docs/conventions`),
écarts et décisions : `docs/mcp-v2-notes.md`. **55 outils**, un par geste de l'éditeur (plus `view_cover`, `view_album`, `find_photos`, `read_map`), plus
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
`scripts/serveur-mcp-sonde.py --outils 55 -- <exe> --mcp` parle à l'exécutable comme une IA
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
l'album (`export::empreinte_album`) et du binaire (version et date), **purgés à la première édition ou mise à jour** : un seul état à la fois. `view_cover`
rend la feuille de couverture à plat (`cover::render_cover_pdf`) ; `export_pdf` et `view_cover` donnent
`cover_ink_percent` et l'avertissement `cover_nearly_blank` sous 5 %. **`mode: "mockup"`** garde
l'ancienne maquette (`maquette.rs` : vignettes au recadrage, textes et objets en blocs numérotés sans
police) ; sans mode ni zoom, un rendu réel impossible (album de fiches, photos absentes) retombe sur elle
en le disant. **Audit de licence de `hayro` (15/12)** : `cargo about generate --fail -m
crates/booklibre-mcp/Cargo.toml` passe, 34 crates neufs (36 versions), tous MIT, Apache-2.0, Zlib ou BSD-3-Clause ;
`NOTICES.md` les porte depuis I-s1, avec `rmcp` (Apache-2.0) et `tokio` : le serveur est dans le
binaire de l'app.
