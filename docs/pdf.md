Extrait du CLAUDE.md le 2026-12-24. Chemins relatifs à la racine du projet.

# Le PDF et l'imposition

## Le PDF

**L'export se déclare PDF/X-4 et PDF/A-2b** (`core::pdfx`) : OutputIntent sRGB, XMP,
`/Trapped`, `/ID`, en-tête 1.6. Aucun validateur gratuit ne certifie X-4 : la mesure est
PDF/A-2b (veraPDF) plus cinq tests Rust, le verdict X-4 revient au prévol imprimeur.
**Le PDF est reproductible** : `SOURCE_DATE_EPOCH` honoré, deux exports du même album
sont identiques à l'octet.

**Le texte est écrit en composite** (`/Type0` sous Identity-H, descendant
`/CIDFontType2`, `/CIDToGIDMap /Identity`, plus `/ToUnicode`) : le code du flux **est**
le glyphe, écrit en chaîne hexadécimale, et rien ne dépend plus d'une table d'encodage.
Une légende porte donc **tout ce que la face sait dessiner**, et plus les 224 codes d'un
encodage à un octet. La face entre **entière** : aucun préfixe de sous-ensemble sur son
nom, aucun `/CIDSet` — les deux annonceraient un sous-ensemble qui n'existe pas. Seuls
`/W` et `/ToUnicode` sont restreints aux glyphes **dessinés**, accumulés pendant le
dessin dans `font::Utilises`. Trois conséquences à ne pas défaire : l'accumulateur est
**ordonné** (une carte de hachage rendrait un fichier différent d'un export à l'autre) ;
les objets de police sont **réservés à la construction et écrits à `save()`**, les
glyphes n'étant connus qu'à la dernière planche ; et l'écrivain **descend jusqu'aux
appelants**, `cover.rs` écrivant son flux hors du writer — un accumulateur logé dans le
writer perdrait tout le texte du dos sans que rien le voie.

**Le passe-plat JPEG vérifie le fichier entier avant de le recopier** (`print::jpeg_entier`) :
une marche des segments jusqu'à `FFD9`, en-têtes sautés par leur longueur (la vignette EXIF
a son propre EOI, qui ne compte pas), données de scan sautées au marqueur suivant. Mesuré le
26/09 (`docs/mesures/2026-09-26-le-passe-plat-jpeg.json`) : 1 ms par photo, zéro refus sur
les 572 de corse ; le décodage complet coûtait 29 ms et n'attrapait rien de plus, le
décodeur tolérant une soupe de marqueurs. Piège : un fichier réel du jeu finit par soixante
espaces après son EOI, une recherche en queue de fichier le refusait à tort.

**Trois PDF** : `album.pdf` = aperçu vignettes, jamais imprimé, mais c'est lui que lit
l'aperçu fidèle ; `--print` = 300 dpi, rien ne court-circuite `print_scale` ; `--cover` =
la feuille à plat, une par profil. **Ce qui doit survivre au massicot se mesure depuis la
coupe**, et il n'y a plus qu'une implémentation, `scene::distance_to_trim`.

**Le profil voyage avec les pixels** (couleur-profil-source). Une photo dans un autre espace que
sRGB (Display P3 d'un iPhone, Adobe RGB) entre dans le PDF avec son profil, en `[/ICCBased n]`, au
lieu d'être lue comme du sRGB ; le RIP convertit, rien ne convertit chez nous. **Le profil se lit à
la source** : `icc::du_jpeg` (APP2 recollé dans l'ordre de ses numéros, un segment manquant ou en
double rend `None`), `PngDecoder::icc_profile`, ou l'espace du `CGImage` pour ImageIO
(`heic::Espace::Source`, `open_avec_profil`, `apercu_avec_profil`, `apercu_vignette`). **Ne se
déclare que ce qui n'est pas sRGB** (`icc::a_declarer`) : RVB, v4 au plus, PCS XYZ ou Lab, et des
colorants à plus de `TOLERANCE_SRGB` (0,002) de ceux de l'`ICC_DATA` ; mesuré, tout sRGB des jeux
s'écarte de 0, Generic RGB de 0,032, Display P3 de 0,093. Un sRGB, un fichier sans profil ou un
profil refusé restent `DeviceRGB`, **donc corse et random rendent leurs trois PDF et leurs
vignettes à l'octet** ; mauritanie (188 P3) change, et sa fiche avec. **Un flux par profil
distinct**, dédoublonné sur ses octets (`PdfWriter::profils`), `{N 3, Alternate /DeviceRGB}` ;
deux « Display P3 » aux octets différents (JPEG, ImageIO) font deux flux. **ImageIO ne dessine
jamais en `DeviceRGB`**, qui laisse le sens des nombres à la plate-forme : l'espace de la source
quand il est déclarable, sinon sRGB nommé. La vignette porte le profil en APP2
(`set_icc_profile`), l'écran le lit, et `album.pdf` le reprend de ses octets. L'OutputIntent reste
sRGB, veraPDF PDF/A-2b passe. Mesures : `docs/mesures/2026-11-17-le-profil-voyage.json` (JPEG P3 :
ΔE76 2,51 → 0,75). **Deux angles morts** : pdf.js n'honore `ICCBased` qu'avec `wasmUrl` (qcms), que
`raster.ts` ne passe pas, donc l'aperçu fidèle montre une P3 comme du sRGB ; et une vignette en
cache ne se refait que si la photo change (clé chemin, taille, mtime), donc un album déjà ouvert
garde ses vignettes sRGB de HEIC jusqu'à ce qu'on vide son `.cache`.

### L'imposition, quand l'imprimeur relie page par page

**Le cadre change à l'export, jamais à la composition.** `core::imposition` prend une
scène déjà bâtie et la coupe en deux ; `pdf::geometry` ne bouge pas, `album.json` ne bouge
pas, l'éditeur ne bouge pas, **aucune fiche ne bouge**, et les deux fixtures se régénèrent
à l'octet. C'est cette immobilité qui sert de preuve, et elle est mesurée : le même
`--print` sous un profil qui relie des planches rend le fichier de `main` **à l'octet**,
95 Mo de photographies comprises (`docs/mesures/2026-09-08-les-pages-simples.json`).

Deux choses arrivent à un objet en chemin, et rien d'autre. **Une photo dont la case
atteint le pli** en donne `pli_mm` de plus vers le pli, comme elle en donne déjà sur les
trois autres bords — c'est tout le fond perdu intérieur. **Tout le reste est translaté**
dans le repère de sa page. Ni un texte ni un objet posé à la main ne saigne : le pli est
de la colle, et l'éditeur y bute exprès.

Le fond perdu du pli est le seul endroit où un rectangle change, donc **le prévol mesure la
résolution sur `rect_exporte`** et non sur la case composée : `s = max(w/iw, h/ih)`, donc
élargir la case ne coûte un pixel qu'aux photos dont le recadrage est piloté par la
largeur. Mesuré sur corse-2013 : 4 cases sur 17 perdent du ppi, 5 ppi au pire, aucune ne
franchit le plancher de 250.

**L'imposition est dans `faces`, et `ordre` en est le seul autre lecteur** : p1 = planche 1
recto, p2k = planche k+1 gauche, p2k+1 = sa droite, p2n = blanche. La moitié gauche de la
première planche ne s'imprime pas — c'est la page qui fait face à l'intérieur du plat — et
c'est ce qui met le faux-titre en page un et le colophon en page 95, deux rectos. En
échange, cette moitié doit être vide : le prévol la refuse (`imposition`) au lieu de la
tronquer en silence.

**Sans faux-titre, la page un est blanche (retours du 28/10, défait l'ouverture sur une
photo de 1.1-d).** `BuildOptions::garde` vaut faux par défaut (CLI : `--garde` le rend) ;
une recomposition reporte la garde d'un album qui en a une. Sans elle, `build.rs` pose une
planche `vide` en tête dès que la première porte une photo (`Spread::vide`) : rien juste
derrière la couverture, gauche collée comme droite. `Composer::ouverture_a_droite` et sa
recherche de gabarit sont retirés ; reste de 1.1-d **une bande dont toutes les photos sont
à droite pend à droite** (`caption_anchor_of`). `reserve::cases_vides` saute la planche 0,
et côté app `edits.ts::photoEnPageUne` est posée par `apply` sur l'avant et l'après de
toute édition : aucun chemin (repêcher, coller, glisser, déplacer ou supprimer une planche)
n'ajoute de photo à la page 1 ; ce qu'un album d'avant y porte reste. `rescuePhoto` cherche
à partir de la planche 1.
L'éditeur grise la page collée (`scene.ts::gaucheCollee`, le prédicat du prévol, profil
courant), refuse ce qu'on y lâche en le disant, pose bloc et ornement à droite
(`pageDePose`), et la table grise la même moitié.

**`Bleed::dos` a enfin un sens** : une planche n'a pas de bord au pli, une page simple en a
un, et il ne se lit que par `imposition::pli_mm`.

La sonde est `scripts/pages-simples.py` : elle rend les deux formes du même album, compare
chaque page à la moitié de planche dont elle sort, et **se vérifie mordante** avec
`--mutant`, qui décale l'imposition d'une page. `check.sh` l'appelle en `--avec-mutant`,
qui fait les deux passes sur **un seul rendu**, sur `mauritanie-2019` — le plus léger des
trois jeux, 37 s. Le bloc se saute là où il ne peut rien mesurer : sans photographies il
n'y a pas de tirage 300 dpi, donc jamais en CI ; et il demande `pypdfium2`, que le message
de saut nomme (`python3 -m pip install --user --break-system-packages pypdfium2`). Deux pièges
du raster y sont écrits, tous deux mesurés le 08/09 : pdfium étire la page sur un bitmap
arrondi vers le haut, et deux microns d'écart de coordonnée suffisent à faire glisser un
raster d'une colonne. **`ornement-encre.py` et `apercu-fidele.py` nomment désormais
`--profil lulu`** : ils ont besoin d'un intérieur de planches doubles sans couverture
dedans, et le défaut de la ligne de commande découpe.

## Lecture de PDF

**lopdf est en 0.42** (#41, RUSTSEC-2026-0187) : la seule lecture de PDF en production
est celle du prévol, sur des fichiers d'un dossier qui se partage, et un débordement de
pile n'est pas une erreur qu'on rattrape.
