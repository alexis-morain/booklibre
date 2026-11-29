# Le corpus de JPEG de l'aperçu partageable

Copie de `test/fixtures/jpeg/` du dépôt `booklibre-relais` (branche
`apercu-worker`, commit `7ebf94a`, 28/11/2026 : 32 cas, dont les tables DQT et
DHT, le scan vide et le progressif optimisé).
`cas.json` dit, pour chaque fichier, ce que le Worker `booklibre-apercu`
(A7) en rend : `ok`, ou la raison du refus.

Le test `apercu::jpeg::tests::le_corpus_du_worker` rejoue ce même corpus
contre le validateur Rust (A22) : **les deux côtés rendent la même raison, cas
par cas**. Une fixture qui change côté Worker se recopie ici telle quelle, ou
la parité est rompue. Aucune de ces images n'est une photographie : ce sont des
JPEG synthétiques de quelques dizaines de pixels.
