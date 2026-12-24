# La synchro entre les appareils (S-s6)

Client du serveur `booklibre-sync`. Le cœur est dans `crates/booklibre-core/src/sync/`,
sans écran, commun au Mac, à Windows et à l'iPhone.

| Fichier | Rôle |
|---|---|
| `coffre.rs` | le jeton dans le trousseau du système ; Linux n'en a pas, donc pas de synchro |
| `transport.rs` | les octets, remplaçable par un faux serveur |
| `client.rs` | les routes, une fonction chacune |
| `enveloppe.rs` | l'album tel qu'il part : photos citées, textes que le serveur refuserait |
| `moteur.rs` | envoi, réception, désaccord, reprise |

## Règles

- `SYNC_URL` vaut `None` dans une version publiée tant que `BOOKLIBRE_SYNC_REEL` n'est pas
  posé : rien ne doit alors montrer la synchro.
- L'album part d'abord ; le serveur réclame les photos qui lui manquent. Une photo déjà
  rangée ne coûte ni annonce ni octet. Une coupure se reprend en relançant.
- `synchro.json`, à côté d'`album.json`, retient la dernière version commune. Un dossier
  copié porte son histoire : il provoque un désaccord, jamais un écrasement. Le compte y
  est haché, le jeton n'y est pas.
- Une version, c'est son numéro **et** l'heure où le serveur l'a enregistrée : un compte
  effacé puis recréé, ou un album purgé puis renvoyé, repart de 1. Sans cette heure, ou si
  elle diffère, on compare les contenus, et la personne choisit.
- Un album ne se remplace seul que si la version d'ici est une aïeule de celle du serveur.
  Trop vieille pour y figurer encore, elle laisse une copie `album.ecarte-<empreinte>.json`.
- À la réception : photos, polices, vignettes, puis `album.json`, puis `synchro.json`. Sans
  `thumbs.json` l'app refuse d'ouvrir l'album : `album.json` ne s'écrit donc qu'après lui.
- Deux versions différentes : `Issue::Conflit`, et la personne choisit. `garder_ici` écarte
  la version du serveur ; `garder_serveur` copie d'abord la version locale dans
  `album.ecarte-<empreinte>.json`.
- Un album retiré du serveur reste sur la machine et ne remonte que sur un geste (`renvoyer`).
- Une photo reçue n'en écrase jamais une autre : même nom, autres octets, elle prend un nom
  tiré de son empreinte et `src` suit. La casse et la forme Unicode ne séparent pas deux
  noms. Le nom d'une photo n'entre pas dans l'empreinte de l'album : le changer à l'arrivée
  n'est pas une modification.
- Une photo part de la mémoire, son empreinte vérifiée sur ces octets-là.
- Le lien d'aperçu (`apercu`) ne voyage pas et survit à une réception.
- L'arrêt s'entend partout, y compris devant un serveur muet (`Patience` finit les fils).
- La réserve (`curation.json`) et les fichiers de police ne voyagent pas. Les polices
  absentes reviennent dans `Recu.polices_absentes`.
- Tout nom du serveur passe `confinement`, tous vérifiés avant le premier octet écrit.
- Un texte qui ressemble à une adresse de fichier (`/Users/…`, ou commençant par `/`) fait
  refuser l'album par le serveur. Le client le voit avant et le nomme (`TexteRefuse`).

## À la charge de la coquille

Le consentement avant le premier envoi ; enregistrer l'album ouvert avant de synchroniser et
le recharger après une réception ; sur iPhone, noter `Recu.posees` dans `.copies`.

## Tests

`cargo test -p booklibre-core --lib sync::` joue tout contre un faux serveur. Deux tests
restent ignorés : `trousseau_du_systeme` (écrit dans le trousseau de la machine) et
`serveur_d_essai` (réseau, jeton d'un compte jetable dans `BOOKLIBRE_SYNC_JETON_ESSAI`).
