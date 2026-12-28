Extrait du CLAUDE.md le 2026-12-24. Chemins relatifs à la racine du projet.

# La couverture : livre en volume, fond, textes, quatrième

### Le livre en volume et son fond (A4)

**`cover.fond`, un `#rrggbb` additif comme `album.police`, sans montée de schéma** : une
version plus ancienne l'ignore et le perd à l'enregistrement, la couverture retombe en
blanc. Il se lit par `Cover::fond_rgb` et rien d'autre ; une valeur hors grammaire vaut
« pas de fond », se signale au journal (à l'ouverture dans `load_album`, au rendu) et
n'empêche ni l'ouverture ni l'export. **L'aplat couvre la feuille entière** — fond perdu
et dos compris, une seule opération en tête du flux, arrondie au centième de
point par excès — sur la feuille à plat comme sur les feuillets d'un fournisseur à un
fichier. **Sans fond, le PDF de couverture est celui d'avant à l'octet**
(`sans_fond_la_feuille_est_celle_d_avant_a_l_octet`, empreinte relevée sur `main`). Le
texte posé à même la feuille (titre sans photo, dos, quatrième) prend
`couleur::encre_lisible` : l'encre du livre tant qu'elle tient 4,5:1 en luminance WCAG,
sinon la plus contrastée d'elle et du blanc papier ; le texte sur la photo garde le blanc
et son ombre dure. `couleur.ts::encreSurFond` en est le miroir, `PAPIER` relu dans
`cover.rs` par le test. Mesures : `docs/mesures/2026-10-18-couleur-couverture.json`.

**`Livre3D.tsx` est en CSS 3D, sans dépendance** : six faces autour d'un centre, cotes de
`volume.ts::cotesLivre` (format et `fiche.dos_mm` à une seule échelle), avant =
`ApercuPremiere`, dos et arrière à l'aplat du fond avec l'encre de `encreSurFond`, bloc de
pages blanc cassé rayé. Glisser (souris, trackpad, balayage horizontal à deux doigts) et
flèches au focus ; relâché, retour au trois-quarts par le chemin court (`repos`). Sous
`prefers-reduced-motion`, ni glisser ni transition : trois vues fixes au clic
(`VUES_FIXES`). `role="img"`, nom = format, pages, fond. Le titre de la vignette sur la
photo est un objet imprimé : blanc papier et ombre dure quel que soit le thème. Le dos se
lit de bas en haut, comme le PDF — l'éditeur de couverture le montrait de haut en bas
jusqu'à A4.

**`PaletteFond.tsx`**, sous le livre dans Envoi et dans l'éditeur de couverture (avec un
petit `Livre3D`) : blanc papier (`null`), crème `#f3ead8`, noir `#1a1a1a`, puis jusqu'à cinq
teintes de la photo (`fond.ts::teintesDe` : histogramme 4 bits par canal, centres
déterministes — la case la plus lourde puis la plus éloignée —, Lloyd pondéré, saturation
HSL plafonnée à `SATURATION_MAX`), puis « Autre… » qui ouvre le sélecteur natif, validé à
`change`. Un choix est un pas d'annulation (`edits.ts::setFond`, `null` retire le champ) ;
dans Envoi il s'enregistre aussi (`appliquerDepuisEnvoi`), le dossier préparé devenant
périmé par l'empreinte. Au harnais, `POST /__dev/couverture?profil=` rend l'aperçu de
couverture par `--cover --apercu` (caché), que `renderCoverPreview` appelle hors Tauri.

### Les textes de la première

**Quatre champs additifs sur `Cover`, sans montée de schéma, comme `back_police`** : `title_police` et
`subtitle_police` (une face `objet-*`), `title_taille_pt` (bornée à [10, 120]) et `subtitle_taille_pt`
([6, 60]). `title_police` vaut aussi pour le dos et retombe sur `album.police_titres` ; la taille du dos
ne se règle pas ; le sous-titre sans police prend la face du livre. **Une seule mise en place,
`cover::premiere`**, portée par `premiere.ts` sous parité (`premiere_samples`). Une ligne plus large que
la place entre les deux retraits se réduit, jamais coupée, et l'interface dit la taille imprimée. Dès
qu'une taille est réglée, l'écart entre les lignes suit les deux corps et la ligne du bas remonte de ce
que son jambage prend en plus ; **sans taille, la mise en place est celle d'avant, et sans les quatre
champs, la feuille l'est à l'octet** (`EMPREINTE_SANS_FOND`). Un changement de format met les trois
tailles à l'échelle (`bascule`), sans les borner, pour que l'aller-retour soit exact.

`styleCouverture.ts` tient les règles des trois textes, quatrième comprise, et `TexteCouverture.tsx`
leurs contrôles : `TexteReglages` sur ordinateur, `StyleTexteCouverture` sur iPhone.

### Une photo plus petite que sa place

`cover.photo` et `cover.back_photo.photo` portent le même `cadre` qu'une photo de planche (`docs/scene.md`), le
fond se voit autour. Première : une ligne de titre n'est en blanc ombré que si elle tient entière sur la photo,
sinon elle prend l'encre du papier, à la taille et dans la police choisies (`cover.rs::sur_la_photo`, `premiere.ts::premiereSurPhoto`). Quatrième : le
texte évite toujours le carré entier, pour ne pas bouger pendant qu'on règle la photo.

### La quatrième (1.2-d)

**Trois champs additifs sur `Cover`, sans montée de schéma, comme `fond`** :
`back_photo` (`PhotoQuatrieme { photo: Slot, position, taille }`, `haut`/`centre`/`bas`
× `petite`/`moyenne`/`grande`), `back_police` (une face `objet-*`, posée par
`poser_police_objet`, comptée par `elaguer_polices_objet`, `police_absents` et
`caractere_absent`), `back_taille_pt` (absente : `BACK_TEXT_PT_AT_210 × w/210`, bornée à
[6, 48]). **Une seule mise en page, `cover::quatrieme`** : le cadre carré dans la boîte
intérieure (`TITLE_INSET`), la bande que le texte prend (sous la photo, au-dessus si elle
est en bas, une interligne à l'écart), les lignes par `scene::replier` dans la face de la
quatrième (`Ecrivain::largeur_mm_dans`), et `coupees` : **plus aucune ligne jetée en
silence**, le prévol les compte. Sans les trois champs, la feuille est celle d'avant à
l'octet (`EMPREINTE_SANS_FOND`). `quatrieme.ts` en est le port, sous parité par
`quatrieme_samples` ; `QuatriemeView.tsx` dessine les lignes du port dans un SVG au repère
du panneau, **à la taille d'impression** (règle des blocs libres), et le champ s'ouvre au
clic, à la même taille par `cqw`. Le prévol gagne `quatrieme_deborde` (bloque : une ligne
sort du panneau, monte sur la photo ou ne s'imprime pas), `quatrieme_zone_sure` (avertit)
et `quatrieme_resolution` (bloque), mesurés par `check_faces` dans la face que
`prevol()` lit sur le disque ; `check()` mesure dans la face du projet. `legende_reduite`
(avertit) : une légende tient sur une ligne, ne se replie pas et rapetisse pour rester à 10 mm du pli et à
`caption_marge(CAPTION_RETRAIT)` du bord extérieur, 10 mm au moins (`pdf::caption_pose`, miroir `album.ts::captionPose`) ; celle de
planche se mesure dans la face des titres. **L'encre se lit** :
`scripts/couverture-encre.py --avec-mutant`, dans le bloc macOS de `check.sh`.
