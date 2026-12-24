Extrait du CLAUDE.md le 2026-12-24. Chemins relatifs à la racine du projet.

# Journal

## 2026-12-24 : Repris du CLAUDE.md

## La vague en cours

**Les chantiers A à L du test à l'écran sont fusionnés (#55 à #77), avec #41 et #52.**
Ce qu'ils ont posé, et qui se lit plus bas : la fiche d'une photo et son original
(F-s1), l'alerte de qualité (G-s1), les dates dans les légendes (H-s1), Envoi pour
Cloudprinter seul avec le dossier préparé et la couverture composée (K-s1), la sortie
d'un export bloqué par la résolution et le glisser depuis la réserve (L-s1), lopdf 0.42
(#41) et le passe-plat JPEG vérifié (#52). Le code de commande de K-s2 reste dans le
moteur et la CLI ; l'écran de K-s3 est retiré de l'app (S-s3a), et Commander revient par le
relais (S-s3), inerte dans un build de release publié.
Ce qui suit est l'état laissé par les vagues 2 à 6.

**La vague 3 est close** (3.1, 3.2 et 3.3 dans `main`). 3.1 a fait de `focal` un point
de l'image, invariant au ratio ; 3.2 est la bascule, qui en est le premier usage ; 3.3
retire le verdict de la reprise à travers une bascule (« non mesurable ») au lieu de
compter les replis machine comme des mains. **La vague 4 est close sauf 4.2**, différée
(compenser le papier sans épreuve imprimée serait deviner). **5.1 et 5.2 sont dans
`main`** (les sidecars Takeout et la photothèque, voir « Le moteur » et « La
photothèque du Mac ») ; **5.3 aussi** (le RAW, voir « Le moteur ») : la vague 5 est
codée en entier, son *fait quand* attend le parcours depuis Photos dans la fenêtre.

**6.1 est close, ses quatre sessions faites.** s1 : le moteur *lit* les polices du
système. s2 : il sait **sortir une face de son fichier** (`Face::extraire`, chirurgie
de table, jamais de glyphe) — les deux étaient de capacité, le PDF ne bougeait pas d'un
octet. s3 : **le composite**, où chaque octet de chaque PDF change et pas un pixel de
l'image. s4 : **la police voyage avec l'album** (voir « La police de l'album »).
Le sous-ensemblage a été reporté avec sa mesure, et il n'est entré dans aucune des
quatre.

**Les deux verrous de la vague 6 sont tournés (04/09)** : les objets libres se codent
contre la scène, sans prérequis canvas ; **la rotation est en V1**. La seconde va contre
la recommandation de la note, en connaissance de son coût, et elle a imposé l'ordre de
travail : l'angle entre dans la géométrie au premier objet stocké.

**6.2 est close, ses deux sessions faites** : s1 le modèle stocké, l'angle dans la scène,
l'émission PDF, le port TypeScript et sa parité ; s2 l'éditeur (voir « Les objets libres »
et « L'éditeur des objets libres »).

**6.3 s1 est close (06/09)** : l'ornement typographique entre dans le modèle et sort
dans le PDF (voir « Les ornements »). **6.3 s2 est close (09/09)**, en deux PR : le
compteur `ornement_sur_photo` avec `scene::recouvre` d'abord, puis le sélecteur, la
naissance hors des cases photo et l'attribution dans À propos (voir « L'ornement se
pose »). **6.3 est donc close aussi**, et les 32 actifs de Commons sont dans le pack
(#58) : 35 ornements, quatorze fleurons, treize filets, huit séparateurs.

**6.4 est close** : ce que les objets libres obligeaient partout ailleurs. Le linter
gagne **deux compteurs**, `objet_hors_marge` et `objet_deborde` (voir « Le linter et les
objets libres ») ; `--reprise` gagne la classe **`objet_libre`**, sans compteur parent,
parce que le Composer n'en propose jamais et qu'aucun compteur ne pouvait donc prévenir
la main ; le prévol gagne **deux bloquants**, `objet_coupe` et `objet_pli` ; et le schéma
d'`album.json` **monte à 3** (voir « Le schéma, et sa migration étagée »). Rien de neuf à
l'écran, aucun seuil existant touché, et les trois jeux de référence rendent les mêmes
verdicts qu'avant, compteur par compteur.

Vagues 0 et 1 closes. **Verdict de 2.5 : le défaut reste `dom`**, gravé dans `rendu.ts`
et `scripts/mesure-rendu.md`, dettes canvas au parking lot. Une bascule future resterait
un commit qui ne fait que ça. VoiceOver et le rang via le menu natif : entendus et
validés le 28/08 avec le questionnaire du bundle.
