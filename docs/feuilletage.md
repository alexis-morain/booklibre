Extrait du CLAUDE.md le 2026-12-24. Chemins relatifs à la racine du projet.

# Le feuilletage : la page qui tourne et la visionneuse

**2.6, la page qui tourne, est close — et la vague 2 avec elle (28/08).** Session 1
livrée le 27/08 : le geste au coin, le clavier, le mouvement réduit, le *fait quand*
tenu sur ses cinq points et mesuré. Les sept verdicts humains du bundle sont tombés le
28/08, tous favorables : la session 2 n'avait rien à coder, et **l'état actuel est
figé** — `DUREE_TOUR`/`DUREE_MIN` restent, une demande pendant un tour reste avalée,
pas de chantier tactile. **La lamelle est levée (1.2-c)** : la page se courbe, en rendu
maison, douze lamelles CSS 3D dont `feuille.ts::courbe` donne les angles — aucune
bibliothèque, donc aucun audit dû ; une bibliothèque de courbure qui entrerait un jour
passerait l'audit GPL-3.0 avant sa première ligne. Le geste vit dans la visionneuse,
**jamais dans l'éditeur** — la seule surface de lecture du projet, les autres vues étant une
grille, une table lumineuse et une revue photo par photo.

**La feuille**, et c'est le modèle du livre : elle porte au recto la page de droite de la
planche N, au verso la page de gauche de la planche N + 1 — donc un tour ne demande que
les deux planches qu'il joint. `feuille.ts` décide (faces, coin, relâchement, courbe),
`raster.ts` dessine chaque page une fois dans un canvas que personne ne monte,
`Feuilletage.tsx` assemble quatre morceaux par `drawImage`. **Ce qui bouge est une image
du PDF, jamais un redessin de la scène.** Trois règles à ne pas défaire : sans les images
des deux planches, aucune feuille ne se monte et le changement se fait sec ; une feuille
en vol garde la main jusqu'au bout, et un saut la retire ; `prefers-reduced-motion`
supprime le mouvement au lieu de le raccourcir.

**Une seule visionneuse (1.2-c)** : « Feuilleter » (barre de l'éditeur, menu, ⇧⌘P,
Envoi) est l'aperçu fidèle. Sur la couverture elle montre le **livre fermé** —
`Livre3D`, son avant découpé dans le PDF de couverture (`lecture.ts::decoupeAvant`) —
qui s'ouvre : il se met de face, puis son plat tourne autour du dos comme une feuille
(`feuilleDe(COUVERTURE, 1)`, verso = page gauche de la planche 1, à gauche la table), et
← depuis la planche 1 le referme. La **loupe** montre une page seule, tirée à sa taille
(`lecture.ts::largeurDeLoupe`, jamais un agrandissement CSS), flèches page par page,
Échap la referme (`Tourneur::fermerLoupe`) ; « Couverture à plat » est la loupe de la
couverture. La barre de la visionneuse rend le focus après un clic : le clavier d'App se
tait devant un bouton.
