Extrait du CLAUDE.md le 2026-12-24. Chemins relatifs à la racine du projet.

# Le gate, la session cloud et la fusion

## Si tu es une session cloud, commence par ça

```bash
./scripts/install-cloud-deps.sh
```

Il pose deux choses que l'image n'a pas, et sans lesquelles le gate ment :

- les **dépendances système de Tauri** (webkit2gtk et compagnie), sans quoi
  `cargo build` échoue sur `booklibre-app` et rien d'autre ne se lit dans l'erreur ;
- les **paquets npm** de `crates/booklibre-app`. Mesuré le 27/08 : sans `node_modules`,
  `npx tsc --noEmit` sort 1088 erreurs de résolution de modules, aucune ne parlant d'un
  type du projet, et `vitest` ne démarre jamais. Le gate rend 2 sans que rien du projet
  soit en cause. La CI ne voit pas ce piège, elle fait son `npm ci` en étape séparée.

Le script ne sort jamais en échec et se saute tout seul partout ailleurs qu'en session
cloud. Compter environ quatre minutes pour le premier `cargo build --release` derrière.

Il n'est **pas** branché en hook : ce dépôt n'exécute rien tout seul au démarrage d'une
session. On l'appelle, explicitement, et ça se voit.

## Le gate

`./scripts/check.sh` est la seule définition de ce qui est vert. La CI ne fait que
l'installer et le lancer, sur macOS, Ubuntu et Windows. Une règle qui n'existerait que
dans la CI serait une règle que personne ne peut vérifier avant de pousser.

Un seul saut est légitime hors du Mac, et le script l'annonce lui-même : **`pdf-png`**,
qui dépend de `sips`, donc de macOS. Tout autre saut est un échec, pas une tolérance.
Le linter d'albums, lui, ne se saute plus jamais : fiches absentes, gate rouge.

### Le linter tourne partout, les photos ne voyagent pas

Le linter recompose les trois jeux de référence avec le code du jour, puis les audite :
c'est lui qui attrape une régression du Composer avant qu'elle ne parte. Les photos
(5,7 Go) restent sur le Mac ; ce qui voyage, c'est leur relevé — les fiches versionnées
de `crates/booklibre-core/fiches/`, régénérées par `scripts/fiches.sh` quand l'analyse
change. Sans les photos, `check.sh` compose depuis les fiches (`--depuis-fiches`, qui
s'arrête avant les pixels et le dit : ni vignettes, ni PDF, ni couverture) et audite
pareil — l'audit lit le `releve.json` posé à côté de l'album, et **refuse de noter**
quand il n'a ni photos ni relevé, plutôt que de laisser le compteur de résolution muet.
**Le GPS sort des fiches arrondi** (`releve::gps_public`, dans `Releve::ecrire`) : la
décimale la plus grossière sous laquelle `places::nearest` nomme encore la même ville,
une décimale (≈ 11 km) pour 99 % des points, jamais le mètre. Les fiches sont publiques
et ce sont des vacances. Un arrondi aveugle au kilomètre changeait deux titres de
chapitre (Roissy, Crozon) et rougissait l'identité ; garder la ville point par point la
tient par construction, parce que tout ce que la composition demande à une coordonnée
passe par `nearest`. Le chemin des photos lit toujours le chiffre de l'appareil.

Sur le Mac, `check.sh` prouve à chaque passage que les deux chemins rendent le même
`album.json` à l'octet (`root` excepté, normalisé par `scripts/identite-fiches.py`), la
même `curation.json`, et le même verdict de linter, compteur par compteur. Cette
identité est le test de la fonctionnalité **et** le test de fraîcheur des fiches, comme
la fixture de scène l'est pour le dump de géométrie : une fiche qui a vieilli rougit là,
avec `./scripts/fiches.sh` pour remède.

### Le régime de fusion

Le vert des trois OS suffit pour tout, et la fusion depuis le téléphone est légitime,
y compris pour une PR qui touche `layout`, `gabarit`, `audit`, `pipeline`, `prevol` ou
les seuils. (L'ancien régime 1 — `check.sh` local avant fusion pour ces fichiers — est
aboli depuis que le gate est portable, 27/08.)

`ai-review.yml` relit les PR d'Alexis (branches du dépôt, hors `pr-*`, hors
brouillon, 10 lignes ajoutées ou supprimées et plus) par une session Claude neuve,
sans le contexte de la session qui a écrit : justesse d'abord, géométries jumelles
comprises. Il commente, ne bloque rien et n'est pas un check requis ; le label
`ai-review` redemande un passage après de nouveaux commits.
