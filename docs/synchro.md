# La synchro entre les appareils (S-s6)

Client du serveur `booklibre-sync`. Le cœur est dans `crates/booklibre-core/src/sync/`,
sans écran, commun au Mac, à Windows et à l'iPhone.

| Fichier | Rôle |
|---|---|
| `coffre.rs` | le jeton dans le trousseau du système ; Linux n'en a pas, donc pas de synchro |
| `transport.rs` | les octets, remplaçable par un faux serveur |
| `client.rs` | les routes, une fonction chacune |
| `enveloppe.rs` | l'album tel qu'il part : photos montrées, textes que le serveur refuserait |
| `moteur.rs` | envoi, réception, désaccord, reprise |
| `disque.rs` | l'espace libre avant une réception |

## Règles

- `SYNC_URL` vaut `None` dans une version publiée tant que `BOOKLIBRE_SYNC_REEL` n'est pas
  posé : rien ne doit alors montrer la synchro.
- Rien ne part sans l'accord de la personne **pour ce compte** : `avec_accord(cle_du_compte)`,
  sinon `AccordManquant`. La question est dans le moteur, pas dans l'écran.
- Un album que ce compte n'a jamais eu rend `JamaisEnvoye` ; il n'y entre que sur un geste
  (`renvoyer`), même s'il se synchronisait avec un autre compte.
- Une synchro se fait au nom d'une seule session, du début à la fin (`sous`). Elle change :
  `CompteChange`, et tout s'arrête.
- Seules les photos **montrées** (pages, couverture) voyagent. Le réglage d'une photo hors
  des pages ne part pas, est retiré d'un album reçu, et reste ici quand on en reçoit un.
- `lieu.json` peut désigner n'importe quel dossier. Une seule photo que l'album montrait
  déjà et dont le fichier n'est plus celui qu'il connaissait, et rien ne part
  (`PhotosNonReconnues`). Ouvrir l'album pose la nouvelle empreinte et l'enregistrer la
  grave : ce n'est pas une réponse. `photos-changees.json`, à côté d'`album.json`, retient
  donc l'empreinte d'avant, à la résolution (`resoudre`) et à chaque écriture
  (`preparer_ecriture`) ; illisible, il arrête tout envoi. Un dossier à ce nom empêche aussi
  de confirmer : il s'ôte à la main. Impossible à écrire, la trace manque et seul le journal
  le dit. La coquille montre `photos_a_confirmer`, puis appelle
  `confirmer_photos` avec ce qu'elle a montré : la réponse vaut pour ces octets-là. Un album
  sans empreintes, comme avant le schéma 7, demande une fois. `photos-changees.json` ne
  voyage pas.
- Une photo que la personne ajoute, ou qu'une recomposition fait entrer, ne se redemande
  pas : elle vient d'apparaître dans le livre, sous ses yeux. De même une photo de la
  réserve posée sur une page, sauf si l'album en connaissait l'empreinte et qu'elle a
  changé. Une photo retirée de l'album laisse donc son empreinte dans
  `photos-changees.json` : remise telle quelle, elle ne demande rien.
- Un album d'un schéma d'avant ne se synchronise pas (`AlbumAncien`) : l'ouvrir dans l'app
  le migre.
- Une seule synchro à la fois par dossier, entre processus aussi (`DejaEnCours`). Le verrou
  est sur le dossier de l'album : le dossier temporaire n'est pas le même pour l'édition de
  l'App Store et celle du site. Windows, et un disque qui ne verrouille pas un
  dossier, gardent le fichier temporaire : là, deux éditions ne s'y voient pas.
- L'accord vaut pour la version des conditions que la personne a lue : changer `CONDITIONS`
  dans la coquille le redemande, sans toucher aux albums choisis.
- Les photos ne vont que chez `HOTE_PHOTOS`, le compte du service chez l'hébergeur. Il change
  en même temps que `R2_ACCOUNT_ID` du serveur, sinon plus aucune photo ne passe.
- L'album part d'abord ; le serveur réclame les photos qui lui manquent. Une photo déjà
  rangée ne coûte ni annonce ni octet. Une coupure se reprend en relançant.
- `synchro.json`, à côté d'`album.json`, retient la dernière version commune. Un dossier
  copié porte son histoire : il provoque un désaccord, jamais un écrasement. Le compte y
  est haché, le jeton n'y est pas.
- Une version, c'est son numéro **et** l'heure où le serveur l'a enregistrée : un compte
  effacé puis recréé, ou un album purgé puis renvoyé, repart de 1. Sans cette heure, ou si
  elle diffère, on compare les contenus : égaux, c'est réglé ; sinon la personne choisit. Un
  choix ne vaut que contre la version montrée, numéro et heure.
- Un album ne se remplace seul que si la version d'ici est une aïeule de celle du serveur.
  Absente de la liste (trop vieille, ou compte recréé), rien ne le dit : la personne choisit.
- Tout remplacement laisse l'album d'ici dans `album.ecarte-<empreinte de son texte>.json`,
  les vingt dernières copies au plus. Un fichier dont le nom ne dit pas le contenu n'est pas
  à la synchro, elle n'y touche pas.
- Un album ouvert ne se remplace pas (`OuvertAilleurs`) : l'éditeur en tient une copie, que
  son prochain enregistrement graverait par-dessus. `Suivi::reserver` le demande à l'appelant
  avant de recevoir, puis juste avant d'écrire ; `.booklibre-ouvert` le dit des autres
  processus.
- `recevoir` ne remplace aucun album : l'absence d'`album.json` se revérifie sous le verrou,
  après les photos, et juste avant l'écriture (`DossierOccupe`). Restent les quelques
  instants entre ce dernier regard et le renommage.
- `If-Match` ne porte que le numéro, et cela suffit : un album supprimé puis renvoyé
  garde sa numérotation tant que le serveur a ses versions (30 jours), et recréer un compte
  coupe toutes ses sessions, donc celle du choix en cours.
- À la réception : photos, vignettes, index, polices, puis `album.json`, puis `synchro.json`.
  La fin ratée, la police et l'index d'ici reviennent. Sans
  `thumbs.json` l'app refuse d'ouvrir l'album : `album.json` ne s'écrit donc qu'après lui.
- Deux versions différentes : `Issue::Conflit`, et la personne choisit. `garder_ici` écarte
  la version du serveur ; `garder_serveur` écarte celle d'ici, sur le serveur s'il a la place.
- Un album retiré du serveur reste sur la machine et ne remonte que sur un geste (`renvoyer`).
- Une photo reçue n'en écrase jamais une autre : même nom, autres octets, elle prend un nom
  tiré de son empreinte et `src` suit. La casse et la forme Unicode ne séparent pas deux
  noms (`Maß` et `MASS` non plus). Le nom d'une photo n'entre pas dans l'empreinte de l'album :
  un nom changé à l'arrivée ne fait rien repartir.
- Une réception s'arrête à 2 000 photos, à 10 Go, et avant de laisser moins de 300 Mo libres
  (`DisquePlein`).
- Un HEIC ou un RAW de plus de 178 millions de pixels ne part ni n'arrive, déjà dans le
  dossier ou pas, et ne se montre pas parmi les photos à confirmer : le décodeur du
  système n'a pas de borne, et quelques octets suffisent à annoncer une image qui viderait la
  mémoire. C'est la borne que `image` met déjà aux JPEG et aux PNG, un test le garde. Hors
  Apple il n'y a pas de décodeur : la photo part, et c'est l'appareil Apple qui la refuse.
- Un transfert est coupé après 60 s de silence, ou sous 500 ko en deux minutes. Une fois
  la photo partie, le serveur a 120 s pour répondre.
- Une réception tuée laisse un `.booklibre-….partiel` : la suivante, dans ce dossier, l'ôte si
  son processus est mort et qu'il n'a pas bougé depuis dix minutes, ou s'il a plus d'un jour.
- Le journal ne reçoit ni nom de photo, ni dossier, ni adresse signée : des nombres, un code,
  le numéro de l'erreur du système (`cause`).
- Une photo part de la mémoire, son empreinte vérifiée sur ces octets-là.
- Le lien d'aperçu (`apercu`) ne voyage pas et survit à une réception.
- L'arrêt s'entend pendant les échanges, devant un serveur muet aussi (`Patience` finit les
  fils), et entre deux photos lues ou deux vignettes. Une fois la réception entière, la pose
  de l'album ne s'arrête plus.
- `tout_retirer` retire tous les albums du serveur, qui les garde encore 30 jours ; seule la
  suppression du compte efface aussitôt.
- La réserve (`curation.json`) et les fichiers de police ne voyagent pas. Les polices
  absentes reviennent dans `Recu.polices_absentes`.
- Tout nom du serveur passe `confinement`, tous vérifiés avant le premier octet écrit.
- Une valeur qui ressemble à une adresse de fichier (`/Users/…`, ou commençant par `/`) fait
  refuser l'album par le serveur. Le client la voit avant et la nomme (`TexteRefuse`). Le
  texte que la personne écrit n'est pas jugé : `LIBRES` ici, `TEXTES_LIBRES` au serveur, la
  même liste. Un champ de texte neuf s'ajoute aux deux, le serveur déployé d'abord.

## À la charge de la coquille

Répondre vrai à `reserver` seulement si l'album n'est pas ouvert, et refuser alors de l'ouvrir,
de l'enregistrer ou de le recomposer jusqu'à la fin du passage ; demander l'accord et le garder avec la clé du
compte ; donner un geste à `JamaisEnvoye` et à
`PhotosNonReconnues` ; enregistrer l'album ouvert avant de synchroniser et
le recharger après une réception ; sur iPhone, noter `Recu.posees` dans `.copies`.

## Tests

`cargo test -p booklibre-core --lib sync::` joue tout contre un faux serveur. Deux tests
restent ignorés : `trousseau_du_systeme` (écrit dans le trousseau de la machine) et
`serveur_d_essai` (réseau, jeton d'un compte jetable dans `BOOKLIBRE_SYNC_JETON_ESSAI`).

## Parcours réel du 25 décembre 2026

App Mac d'essai et simulateur iPhone, serveur d'essai, copies de deux albums. Le compte
était un compte jetable posé en base : **la connexion par code e-mail n'a pas été jouée**.
L'éditeur n'étant pas dans cette branche sur iPhone, ses modifications ont été écrites
dans l'`album.json` du simulateur.

| Cas | Résultat |
|---|---|
| Mac vers iPhone, puis retour | `album.json` et photos identiques des deux côtés |
| Photos non posées du Mac | les dix sont encore là après un retour de l'iPhone |
| Coupure pendant une réception | rien d'inachevé à l'accueil, reprise sans retélécharger |
| Coupure pendant un envoi | la version du serveur ne bouge pas, l'envoi suivant finit |
| Ouvrir un album pendant sa réception | refusé, avec la raison |
| Modifié des deux côtés | la personne choisit, rien n'est coché d'avance |
| Choisir le serveur, album ouvert ici | refusé, avec la marche à suivre |
| Photo remplacée sur le disque | rien ne part avant un oui ; l'iPhone garde les deux |
| Tout effacer, tout déconnecter | aucun fichier local ne change (empreintes comparées), trousseau vidé |

Pas joué : code e-mail, suppression du compte, Windows, trousseau d'un vrai iPhone.
