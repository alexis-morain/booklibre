Extrait du CLAUDE.md le 2026-12-24. Chemins relatifs à la racine du projet.

# La case carnet et sa famille

### La case carnet (C-s1)

**Une case carnet est ce qu'un gabarit produit, penché.** Elle ne se stocke pas : elle se lit dans le **nom**
de la disposition, `g_<gauche>_<droite>[_b<mm>]_k<degrés>w<mm>` (`gabarit::Carnet`, `parse_carnet` : angle de 1 à
15, bord de 0 à 20 mm, entiers, tout autre nom est refusé tel quel). `Spec::carnet`, `gabarit::cases` (angle, bord) ;
**`slots`/`slots_for` rendent la fenêtre de la photo**, la case réelle, droite : c'est sur elle que se mesurent le ppi
(prévol, `print`, `qualite`), le recadrage et `trahison`. Les angles alternent (+, −, +… dans l'ordre des cases).
**Ni le catalogue, ni `combinaisons`, ni `RETENUS` n'en portent** (un test) : seule la famille de C-s2 (`RETENUS_CARNET`, voir
plus bas) et un nom écrit à la main y mènent. `gabarit::CARNETS_D_ESSAI` garde trois noms hors vocabulaire pour le dump et la
fixture : les extrêmes de C-s1.

**L'interdit tenu par construction, puis vérifié.** `fenetre_carnet` rend la plus grande fenêtre dont la boîte
tournée, bord compris, tient dans sa cellule ; la cellule est ramenée à la boîte de contenu de sa page (une page
pleine ne saigne pas pour un carnet). Ni fond perdu, ni pli, ni marge, quel que soit le nom du vocabulaire (test sur
quatre mises en page). Le prévol le **revérifie** (`case_carnet`, bloquant, `scene::debord_de_page` : un
`album.json` se répare à la main) sur les seules cases inclinées ou à bord ; les cases droites qui saignent ne sont pas
son affaire. `Object::boite()` (fenêtre grandie du bord) est ce que `closest_to_trim` mesure ; `Role::Photo::bord_mm`
est absent d'une case droite. **Légendes** : sous l'`emprise` (boîte droite qui enferme la boîte tournée), ancre de
la légende de chapitre comprise (`Case::emprise`).

**Un bord trop large est réduit, jamais imprimé hors de la page.** `fenetre_carnet` garde à la fenêtre au moins
`FENETRE_MIN_MM` (1 mm) : le bord s'amincit, et si la cellule est minuscule la case redevient droite et sans bord. Le nom
reste lisible ; le prévol dit la réduction (`case_carnet.vide`, bloquant, en comparant la scène au carnet du nom). Le
dump porte `carnet.angles` et `carnet.bords` **par case**. Les noms n'ont pas d'alias : pas de zéro initial (`k04w5`
refusé). Le repli silencieux d'un nom hors grammaire vers une case droite est antérieur et reste (parking-lot).
Le geste d'écran se ramène dans la case par `scene.ts::versRepereCase`, partagée par le DOM et le canvas.

**PDF** : `q`, la rotation autour du centre de la fenêtre (`poser_rotation`, la même que l'ornement), l'aplat
`1 1 1 rg … re f` du bord, la photo rognée par le `re W n` d'une case droite *dans* la rotation, `Q`. Aucune ombre,
aucune retouche : le bord est un aplat. Droite et sans bord, `draw_image` est appelée comme avant : le banc
`banc_octets_d_un_album_sans_objet_libre` rend 214 821 o, `cmp` contre `main`. PASS PDF/A-2b
(`un_album_a_cases_inclinees_passe_pdf_a_2b`). `scripts/carnet-encre.py` (dans `check.sh`) mesure au raster les quatre
coins de deux cases et leur bord.

**Schéma 6, et pourquoi.** Un build qui ne connaît pas la grammaire lit le nom comme un gabarit inconnu et retombe sur
une seule case marginée : un livre faux en silence. Le 6 est une estampille (5 → 6 ne convertit rien) ; les builds qui
lisent `version` d'abord (depuis S-s1) refusent le fichier par son nom, la 1.3.0 aussi (elle lit `version` après avoir
désérialisé, et le nom passe pour une chaîne). **Éditeur** : `scene.ts` (`carnetsFor`, `emprise`, `boiteExterne`),
dump `templates[nom].carnet = {angles, bords}`, rotation CSS/canvas autour du centre, bord en `box-shadow` / aplat blanc.
**Recadrage** : le geste d'écran est ramené dans le repère de la case par la rotation inverse (`CropPhoto`), le cadre
est droit dans la case ; non essayé à la souris dans la vraie fenêtre.

### La famille carnet (C-s2)

**Une famille de 70 dispositions, générée puis jugée.** `gabarit::carnets_candidats()` énumère par paramètres (204 noms,
ordre stable) : deux pages qui portent des photos (ni vide ni pleine : un carnet ne saigne pas), de une à quatre cases par
page, portrait, carré ou paysage, deux styles (`CARNET_STYLES` : **`k3w5`** doux, **`k5w6`** marqué), de deux à six photos.
`scripts/banc-gabarits.sh` les juge **dans la même passe que les droites** (`RapportBanc::verts_carnet`, `verdicts_carnet`,
un verdict par nom) et ne retient que celles qui passent : assignables sur chacun des trois jeux (la règle des droites),
aucun compteur franchi, et deux refus propres au carnet (`banc::refus_du_carnet`) : **`carnet_reduit`** (le moteur a
aminci le bord ou redressé la case : le nom mentirait) et **`carnet_trop_petit`** (un côté de fenêtre sous
`CARNET_FENETRE_MIN_MM` = 40 mm). Le fond perdu, le pli et la marge sont tenus par construction (`fenetre_carnet`, un test
sur les 204) et revérifiés par le prévol. Verdict du 30/11 : **70 verts** (10 à deux photos, 28 à trois, 32 à quatre),
8 recalés `carnet_trop_petit` (trois cases sur une page à côté d'une seule), 126 sans verdict plein. **Aucune disposition de
six photos n'est verte** : Mauritanie et random n'ont aucune planche de six photos où la substituer, et un verdict vide
n'est pas un vert. La liste collée vit dans `gabarit::RETENUS_CARNET` ; `offerts()` = historique + `RETENUS` +
`RETENUS_CARNET`. **Les verdicts des droites ne bougent pas** : les carnets sont énumérés après elles, et la liste des
droites (`RETENUS`) n'a pas été retouchée (le banc rend aujourd'hui 180 verts droits pour les 186 collés le 19/08 : la
dérive est celle des compositions de référence, pas du carnet).

**Le banc tourne sans les photos.** Il compose depuis les fiches (`--depuis-fiches`) quand `~/Pictures/booklibre-testsets`
est absent, comme `check.sh`, et mesure par le relevé que l'album porte (`banc` ne demande le dossier de photos que sans
relevé). La référence doit être propre sur les huit compteurs que le banc **juge** (`compteurs_juges`), plus sur les
compteurs de structure de chapitre : la proposition resserrée de corse en carré 30 porte un `ouverture_faible`, sans lien
avec un gabarit, et barrait tout le banc.

**Le Composer ne la prend que si le thème la demande.** `Theme::carnet` (champ `carnet = "k5w6"` du `.toml`, un des deux
styles, refusé sinon à la fabrication) est une **consigne de composition**, pas une valeur copiée dans l'album : le Composer
la lit une fois, par `album.theme`, et le rendu ne lit jamais le thème (D4 tient : un album à thème s'exporte dans un build
qui ne les connaît pas). **Vacances (`k5w6`), Anniversaire (`k5w6`) et Famille (`k3w5`)** la demandent : ce sont les trois
thèmes au rythme `equilibree`, de deux à quatre photos par planche. **Mariage et Naissance (`aeree`) non** : une ou deux
photos par double page, un rythme calme que des cases penchées casseraient ; l'utilisateur peut toujours la prendre. **La
proportion** : une planche de deux à quatre photos sur deux (`Composer::dernier_carnet`), jamais deux de suite, jamais une
photo seule, six ni huit (une ouverture à texte d'un voyage de 2 à 4 photos compte comme une planche droite) ; si aucun carnet ne tient les photos (panoramas, visages au bord, ppi), le choix droit d'hier
reste. Mesuré : Japon 12 carnets sur 23 planches éligibles (55 planches à photos), corse 15/30, mauritanie 6/28 (téléphones
en 18,5:9 : peu de cellules carnet), random 14/27, audit à zéro compteur partout. `pick_carnet` est la seule porte (même
règle d'affectation que `pick`, mêmes cases que le PDF) ; **`with_flip` lit `gabarit::spec`** pour le verso d'un carnet.
Sans thème ou sous un thème qui ne la demande pas, la composition est celle de `main` à l'octet : 18 compositions
(3 jeux × 3 formats × 2 rythmes, variantes comprises) comparées au binaire de `main`, `album.json` et `curation.json`
identiques ; le banc `banc_octets_d_un_album_sans_objet_libre` rend toujours 214 821 o, `cmp` identique sous `TZ=UTC` et
`TZ=Europe/Paris`. `EMPREINTES_THEMES` n'a pas bougé (les albums d'essai ne composent pas). **La bascule** (`replacant`) ne
remplace un gabarit que par un carnet si c'était un carnet, et cherche alors d'abord un carnet. CLI : **`--theme <id>`**
compose comme l'écran de création (faces embarquées, rythme, mots sous les photos, fonds) ; `poser_le_theme` ne s'exécute que
sur les deux chemins qui composent (jamais `--dump-fiches`), après ce qui peut échouer sans rien écrire (le relevé lu, l'id
du thème), et **si la composition échoue le dossier retrouve ses faces d'avant** (`theme::instantane_des_polices` /
`restaurer_les_polices`, que les fichiers `police*` et `objet-*`, un illisible étant protégé ; la CLI garde aussi `album.json` et le remet : l'échec peut venir après son écriture) ; sans `--theme`, rien n'est restauré : un échec après l'écriture d'`album.json` laisse le nouvel album en place, et l'ancien survit dans `album.json.bak` ; avec le thème, un fichier de face ou un `album.json` illisible arrête avant toute pose. Les bornes 2 à 4 photos du carnet sont `audit::CARNET_MIN_PHOTOS`/`CARNET_MAX_PHOTOS` (constantes partagées).

**Le sélecteur la nomme, sur n'importe quel album.** `gabarit.ts` lit le suffixe `_k<°>w<mm>` : `Forme.carnet`, la clé de
disposition gagne `|carnet` (« une par page » droite et en carnet sont deux choix), le libellé est « **Carnet : …** » en
français et « **Scrapbook: …** » en anglais (`gabarit.forme.carnet` ; le mot du domaine reste *carnet*). Les deux styles se
replient en une entrée ; le style posé est celui de la planche si elle est déjà un carnet, sinon celui du thème de l'album
(`styleCarnetDe`, `Theme.carnet` côté TS), sinon le doux (`choixOfferts` le prend par défaut : la note ne départage que deux
styles également demandés). **Les droites d'abord** dans chaque groupe, le carnet derrière ; G
et ⇧G lisent la même liste. **Le plafond de 23** porte sur les dispositions droites d'une planche de quatre photos ; la famille
a le sien (au plus six entrées, un test), rangée dans le même groupe par nombre de photos. Les vignettes du sélecteur
montrent les cases droites, pas l'inclinaison. **L'éditeur** : `scene.ts::touche` mesure une case carnet par sa boîte
**avec son bord blanc** (le bord fait partie de la photo que la main voit), et `caseAuPoint` est la seule définition de
« la case sous ce point », partagée par le DOM et le canvas (`caseSous`) ; testée sur une case penchée et encadrée, avec
deux cases qui se recouvrent (la dernière peinte l'emporte). Vu à l'écran (Vite + Chromium headless, copie d'album) :
sélection, recadrage (le geste ramené dans le repère de la case) et échange de deux cases penchées, ⌘Z d'un choix de
carnet. **Parité Rust/TS** : `geometrie.fixture.json` porte les 70 dispositions (+137 Ko), la parité de géométrie les
compare toutes sur six formats, et `scene.album.json` gagne deux planches carnet retenues (`g_1x1l_1x2l_k5w6_verso`,
`g_1x2l_2x1l_k3w5`) sous la parité de scène. **PDF** : `la_famille_carnet_passe_pdf_a_2b` (les 70, veraPDF) ;
`scripts/carnet-encre.py` mesure aussi deux dispositions de la famille au raster.

**Gabarit de repli après retrait d'une photo** : `fallback_template` ne connaît pas le carnet, une planche carnet qui
perd une photo retombe sur un gabarit droit (et la main peut reprendre un carnet au sélecteur). Non fait.
