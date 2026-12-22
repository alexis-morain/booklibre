# cities1000.tsv, provenance et licence

Extrait du jeu de données GeoNames `cities1000` : les localités de plus de
1 000 habitants (et les sièges de division administrative), 162 603 entrées après
filtrage. Récupéré le 22/12/2026 sur

    https://download.geonames.org/export/dump/cities1000.zip

(SHA-256 de l'archive : `48e96a180c2bc542416cb4e7c4b5cac91b35f82c435d7f9573c6b2cfccfc0639`.)

**Il ne sert qu'aux noms de la carte des photos** (`places::nearest_carte`, C-s2).
Les titres de chapitre gardent `cities5000.tsv` : un hameau de 1 200 habitants
est un bon nom pour une épingle, pas pour un chapitre.

## Licence

Les données GeoNames sont publiées sous **Creative Commons Attribution 4.0
International (CC BY 4.0)**.

    https://creativecommons.org/licenses/by/4.0/

## Attribution, telle qu'elle doit apparaître

> Noms de lieux : données GeoNames (https://www.geonames.org), sous licence
> Creative Commons Attribution 4.0.

C'est la phrase de `cities5000-LICENSE.md`, déjà portée par le README, l'app et
`NOTICES.md` : ce jeu-ci la partage, rien de plus à afficher.

## Ce qui a été modifié

Même extraction que `cities5000.tsv` : cinq colonnes (`nom latitude longitude
code pays population`) séparées par des tabulations, classe `P` seulement,
sans le code `PPLX` (les quartiers), coordonnées arrondies à quatre décimales.
Trié par latitude croissante, puis longitude, puis nom (le tri est total :
l'extrait est le même d'une fabrication à l'autre).
