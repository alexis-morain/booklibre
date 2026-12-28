Extrait du CLAUDE.md le 2026-12-24. Chemins relatifs à la racine du projet.

# album.json : identité, emplacement, schéma et migrations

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

### Le schéma, et sa migration étagée (6.4)

**`SCHEMA` vaut 9** (3 : « ce fichier peut porter des objets libres » ; 4 : la carte, P-s5 ; 5 : le sticker, S-s1 ; 6 : la case carnet, C-s1, voir « La case carnet » ; 7 : l'album portable, voir « L'album portable » ; 8 : la source et les réglages d'une carte, C-s3b, voir « La source et les réglages dans l'album » ; 9 : les lieux ajoutés, déplacés et habillés d'une carte, K1, voir « La carte modifiable » dans `carte.md`). **Ce que le 5 n'achète pas** : la 1.3.0 désérialise tout avant de lire `version`, donc devant un album à sticker son erreur est « album.json illisible : unknown variant `sticker` », pas `SchemaTropRecent` ; rien n'est perdu, le fichier n'est pas réécrit. **Depuis S-s1, `migrate_album_folder` lit `version` d'abord** : un schéma futur est refusé par son nom, variante inconnue comprise (test `un_schema_futur_a_variante_inconnue…`), à partir du schéma 6.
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
