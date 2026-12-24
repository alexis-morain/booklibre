Extrait du CLAUDE.md le 2026-12-24. Chemins relatifs à la racine du projet.

# Envoi, commande, relais, prix

## Envoi, le dossier préparé et la commande

**Envoi parle à qui fait un album, pas à un imprimeur** (A2, `EnvoiView.tsx`, `envoi.ts`).
`EnvoiView` tient l'état, `EnvoiPage` le dessine et se rend sans navigateur
(`envoi-page.test.tsx`). Les défauts d'abord, puis **deux portes** en cartes radio
(`envoi.ts::portesOffertes`, `porteEffective`) : « Télécharger le PDF » et « Faire imprimer
par Booklibre ». **Sans relais compilé, la seconde n'existe pas** et la première n'est pas
une carte : rien n'annonce la commande (test). Le bouton suit la porte
(`actionEnvoi(p, porte)`) : « Télécharger le PDF » prépare le dossier Cloudprinter dans
une boîte, ou le PDF libre sous « Un autre imprimeur ? » (profil `generique`, `export_pdf`,
sans manifeste) ; « Faire imprimer » est A1 ci-dessous. Le « à partir de » de la porte
vient de la dernière grille vue (`commande.ts::retenirPrix`, mémoire du processus) :
**jamais une intention créée pour afficher un prix**, jamais un chiffre en dur. À droite,
le livre en volume (`Livre3D.tsx`, A4, voir « Le livre en volume et son fond »), son
fond sous lui, format en cm, pages, papier tiré du profil (`papierEnClair`, jamais ses
codes), et « Feuilleter », qui est ⇧⌘P **ouvert sur la couverture** quand son aperçu
vient d'être rendu, sur la première planche sinon (`envoi.ts::ouvertureDuFeuilletage`,
`basculerFidele(true)`). **Liste noire** : fond perdu, zone sûre, PDF/X, sRGB, RVB, CMJN, ppi, dpi, output
intent, imposition, prévol, profil ne s'affichent que dans un repli — la fiche sous
« Pour les imprimeurs » (porte PDF seulement), faux-titre et colophon sous « Pages de
début et de fin » (ouvert d'office quand un défaut y renvoie). Prodigi et Lulu restent
dans `printer.rs` et la CLI (`--profil`). Cloudprinter relie de 24 à 800 pages. Au
harnais, `POST /__dev/relais/panne {"absent": true}` rejoue un build sans relais.

**« Préparer pour Cloudprinter » est `export::preparer`** (commande `preparer_dossier`,
CLI `--preparer`) : la boîte native choisit un dossier, l'app y crée
`<Titre> – Cloudprinter` avec `album-print.pdf`, `album-cover.pdf`, `export.json` (par
`export::noter`) et `fiche.txt`, puis relit le prévol **sur ces fichiers-là**
(`prevol::prevol_dossier(dir, fichiers, profil)`, dont `prevol(dir)` est le cas
`dir, dir` ; `check()` reste pure). Les codes de papier et de finition vivent dans
`PrinterProfile::commande` (`pageblock_150mcs`, `cover_130mcg`, `cover_finish_matte`),
jamais dans un `match` sur l'identifiant. MD5 et SHA-256 sont écrits à la main dans
`export`, testés contre les vecteurs de la RFC 1321 et du NIST : le workspace n'a pas de
crate de hachage et n'en gagne pas. Le chemin du dossier reste dans `AppState`
(`montrer_dossier_prepare`), le front n'en reçoit que le nom.

**Par la porte Booklibre, le bouton s'appelle « Faire imprimer »** (A1,
`envoi.ts::actionEnvoi(p, "booklibre")`) : `preparer_pour_commande(titre)`, le même
`export::preparer` sous Cloudprinter, **sans boîte ni Finder**, dans
`<données>/commandes/<Titre> – Cloudprinter` (`dossier_pour_commande`, qui vide
`commandes/` d'abord : une préparation à la fois, jamais hors du dossier de données).
`Preparation.commande` vaut alors vrai et `commandeDirecte` ouvre le parcours tout seul,
sans « Commander » (qui revient si l'on retourne au repos). Relais `injoignable` : la porte
reste et dit la panne, avec « Réessayer ». L'état du relais
est tenu par Envoi (`useRelais`) et passé à `CommandeView`. Au harnais,
`POST /__dev/preparer-commande`.

**Le Composer pose une couverture** quand `BuildOptions.cover` est vide
(`build::photo_de_couverture`) : la mieux notée du quartile haut, paysage ou carrée,
parmi les photos qui tiennent 250 ppi sur la feuille de couverture des quatre profils ;
titre de l'album, sous-titre `garde::ligne_des_dates`. Une recomposition garde la
couverture choisie. **`couverture_vide` bloque** chez `Fichiers::Deux` (Cloudprinter,
Lulu) : c'est la planche blanche du 21/09. La date du colophon passe par
`BuildOptions.aujourdhui`, `None` lisant `pdfx::stamp()` : plus aucun `set_var` dans
le dépôt.

**La fenêtre ne juge que l'album, et chaque défaut mène quelque part** (13/10). La
commande `preflight` appelle `prevol::prevol_album` (`FichiersPoses::default()`) : les
PDF restés à côté d'`album.json` ne se jugent plus que dans le dossier préparé
(`prevol_dossier`) ; la CLI garde `prevol()` et ses conseils à drapeaux, et
`--prevol --sans-fichiers` (caché) est ce que lance le harnais. Les règles sont une
liste fermée, `prevol::REGLES` (vérifiée en debug à chaque défaut, donnée à l'app par
`moteur.codes.json`) ; chacune a une destination dans `envoi.ts::DESTINATIONS` —
planche, couverture (choix de photo ouvert), Format, « Préparer à nouveau » sous le
dossier préparé, `ici` pour une page à décocher, `composition` pour le fond perdu — et
une phrase simple sans chiffre, `envoi.simple.<règle>` dans `i18n.ts`, FR et EN. La
phrase du moteur passe sous « Détails ». **`format_sans_produit` bloque** chez un
profil à `commande` quand `commande::produit_pour` ne connaît pas le format.

**Une photo sous 250 ppi a une sortie dans Envoi** (L-s1, `ResolutionLigne`,
`envoi.ts::actionsDefaut`) : Voir, Remplacer, Retirer de la planche. La barre ne bouge
pas. Retirer et Remplacer **enregistrent l'album**, parce que le prévol lit le disque ;
une ligne dont la case ne porte plus la photo du rapport se tait.

**Exporter malgré la résolution** (1.1-c). `resolution` et `couverture_resolution` sont
**à vous de voir** (`prevol::A_VOUS_DE_VOIR`, donnée à l'app par `moteur.codes.json`) :
`bloquant: false`, donc `ok` veut dire « l'imprimeur ne refuse rien », et `--prevol` comme
`--preparer` sortent en 0. Le rapport porte **`acquittement`** : une entrée par page du
livre (planche k : gauche 2k − 2, droite 2k − 1 ; couverture : 1), le ppi le plus bas
arrondi vers le bas, la page 0 écartée (`imposition` la refuse déjà). Envoi range les
défauts en trois groupes (`envoi.ts::groupesDefauts`) et ne grise que sur un refus
(`boutonEnvoi`). Porte PDF : un `Dialogue` qui nomme les pages, puis l'export. Porte
Booklibre : une case au libellé **versionné** (`envoi.acquittement*`, archivé mot pour mot
dans `docs/acquittement-v1.md`, `i18n.test.ts` les compare : changer un mot, c'est une
version 2), qui se décoche quand la liste change. **La fenêtre n'envoie qu'un booléen**
(`relais_creer(…, acquitte)`) : `Prepare` garde la liste relue sur le dossier préparé,
`relais::acquittement_pour` la met en `[[page, ppi]]` avec `version`, `seuil_ppi`
(`relais::SEUIL_PPI`, le `min_ppi` de Cloudprinter) et `coche_le` (UTC à la seconde, à
l'appel), refuse sans case ou au-delà de 200 pages avant le réseau. Jamais un nom de
photo : le relais le garde 180 jours, sans effet sur prix ni états.

### Commander, par le relais (S-s3)

**L'app ne tient aucune clé.** Le relais d'Alexis (`booklibre-relais`, dépôt privé, un
Worker) devise, encaisse par Stripe Checkout et commande chez Cloudprinter. L'app ne
connaît qu'une adresse compilée, **`relais::RELAIS_URL`** =
`url_pour(cfg!(debug_assertions), SANDBOX_EN_RELEASE, REEL)` : le sandbox `workers.dev` en
debug, ou en release avec `BOOKLIBRE_RELAIS_SANDBOX=1` (le produit final à tester, intentions
en mode sandbox, sinon `Stock::vue` les cacherait) ; en release sinon, **`REEL`**, lu par
`option_env!("BOOKLIBRE_RELAIS_REEL")`, et rien sans lui ; les deux à la fois, ou une autre
valeur que `1`, arrêtent le build (`sandbox_valide`, `relais_unique`) (le gate tourne en debug, d'où la
fonction : son test tient aussi la valeur de la release). La CI publique ne la pose pas : la
release publiée reste inerte. Posée, elle doit être `https://` puis un hôte seul
(`reel_valide`, `const`) : un chemin, un port, des identifiants ou une requête font
**échouer le build** à l'évaluation de la constante, et changer la variable recompile le
moteur (mesuré le 12/10, `option_env!` entre dans les dépendances de cargo, pas de
`build.rs`). Sans adresse, `relais_pays` rend `null` sans un appel et Commander ne s'affiche
pas (jamais grisé) ; une adresse qui échoue n'est pas une absence, et la phrase
`commande.indisponible` avec « Réessayer » prend sa place (`commande.ts::relaisDe`,
`relaisIndisponible` ; au harnais, `POST /__dev/relais/panne`). Commander demande aussi un dossier préparé dans cette ouverture, vert, et
**un produit à ses cotes** (`Fiche::produit`, `commande::produit_pour`, Cloudprinter seul) :
un 28 × 21 ou une taille libre affichent `commande.format.invendable` à la place, et
`relais_creer` les refuse avant le réseau. **Une release contre le sandbox** :
`BOOKLIBRE_RELAIS_SANDBOX=1 npm run tauri build -- --bundles app`, signée par
`APPLE_SIGNING_IDENTITY`. **Un bundle contre le relais réel** :
`BOOKLIBRE_RELAIS_REEL=https://<hôte> npm run tauri build` dans `crates/booklibre-app` (l'hôte
seul, sans `/` final), puis `install-app.sh` comme d'habitude.

**Le client vit dans le moteur** (`core::relais`), derrière son trait `Transport` (GET,
POST JSON avec `Authorization: Bearer`, PUT d'un fichier en flux), écrit sur le modèle de
`commande::Http`, qui ne sait poser ni en-tête ni GET et que la CLI garde. Les appels
partent de Rust, jamais du webview : la CSP `connect-src` n'a pas bougé. Une réponse non
2xx devient `Erreur::Relais { statut, erreur }`, le seul champ `erreur` du relais. Les
deux PDF montent par les URL PUT que la création rend, **le gros d'abord**, avec
`Content-Length` et les en-têtes signés qu'elle rend à côté. **Le relais n'est pas cru sur
parole** : seuls `content-md5` et `content-type` sont recopiés, et l'URL doit être en
`https` sur un hôte `*.r2.cloudflarestorage.com`, sans port ni identifiants, sinon rien
ne part. L'ETag relu est comparé au MD5. La progression sort par l'événement
`relais:progres`, en octets. Pas de `papier` dans la demande : la liste blanche du
relais le refuse, et `relais::PAPIER` refuse avant tout appel un dossier préparé pour
un autre papier.

**Le secret ne quitte pas Rust.** `commande.json` (dossier de données, `0600`, écriture
atomique, `src-tauri/src/commande.rs`) garde par intention identifiant, secret de
lecture, mode, date, état, dernier code et niveau choisi. **Toute écriture passe sous
`AppState.stock`** (`commande::modifier`) ; une relecture fait ses appels hors du verrou
puis relit le fichier sous lui et ne pose que l'état des intentions relues
(`commande::relire`), jamais un cliché, et jamais un état terminal défait. Debug et
release partagent ce fichier : la liste comme la relecture ne voient que le mode du relais
compilé (`RELAIS_MODE`), donc un secret ne part jamais vers le relais de l'autre mode. La fenêtre ne
reçoit que `IntentionVue` (identifiant, mode, état, dernier code, niveau) et la grille ; les URL de dépôt restent dans
`AppState.envoi`. `relais::Secret` rend `***` en `Debug` et `Display`, et tout texte venu
de dehors passe par son masque. Le rapport de Signaler ne cite jamais `commande.json`
(`le_rapport_ne_cite_jamais_commande_json`).

**Le paiement s'ouvre sans plugin opener** (condition 33) : `ouvrir_paiement` demande
l'URL au relais et la donne au navigateur du système par `navigateur`, la porte
d'`open_report_url`, après `url_de_paiement` — préfixe `https://checkout.stripe.com/`
exact, donc ni autre schéma, ni autre hôte, ni suffixe, ni port, ni identifiants, et un
jeu fermé de caractères. L'URL ne passe jamais par la fenêtre.

**Le parcours** (`CommandeView.tsx`, la machine `commande.ts::avancer`) : pays, grille
TTC par niveau, envoi à deux barres, confirmation en toutes lettres
(`phraseConfirmation`), navigateur, attente. Un seul pays sans région (`saute`) : la
grille se demande seule, une fois par étape, et la grille rappelle la livraison avec
« Changer » (événement `changer`) ; un échec du devis rend le choix du pays. Le bouton de
la grille, « Continuer vers le paiement · {prix} », enchaîne l'envoi et la confirmation.
Une ligne d'explication par étape (`commande.explique.*`), et le bandeau
`commande.sandbox.bandeau` dès qu'une offre est en sandbox. Ce qui bouge seul (`enAttente` :
`attente_paiement`, `payee`, et les deux états de remboursement et d'annulation) se
relit toutes les cinq secondes tant qu'Envoi est ouvert, tout le reste à chaque
ouverture. Les dix états du relais ont leur phrase (`phraseIntention`), un état inconnu
une phrase neutre. La liste offre « Payer » (niveau gardé) et « Abandonner » avant tout
paiement. **Abandonner demande au relais** (`POST /abandon`, `relais::Relais::abandonner`,
S-s4b) : le relais expire chez Stripe toute session Checkout ouverte, puis abandonne.
`commande::abandonner` n'oublie que sur son 200 (`abandonnee`, `purgee`) ou son 404, dans
la fermeture de `modifier` et seulement si l'état local n'a pas bougé depuis l'appel ; sur
409 `avancee` l'intention reste avec l'état relu, sur 502, une panne ou une réponse hors
contrat elle reste telle quelle. **Aucune horloge dans la décision** : ni durée de session
ni date d'ouverture côté app. Refusé pendant l'envoi des fichiers (`abandon_envoi_en_cours`)
et pendant un autre abandon de la même intention (`abandon_en_cours`, marqueur
`AppState.abandons`, libéré par `Drop`). Un paiement rouvert après l'abandon reçoit le 409
`etat` du relais, refus définitif. `abandonnee` est terminal. L'attente se referme par « Fermer » sans rien oublier ; un refus définitif du paiement
(`devis_expire`, `intention_expiree`, `trop_de_sessions`) mène à une étape d'erreur
d'où l'on recommence au pays ; un second envoi de la même intention rend
`envoi_en_cours` et l'écran l'ignore. « Commander » ne s'offre que sur un dossier préparé **dans cette
ouverture** d'Envoi : la vue retient la préparation trouvée à son montage. Au harnais,
`/__dev/relais/*` rejoue le relais en mémoire, `POST /__dev/relais/suivant` force
l'état suivant, et `POST /__dev/relais/abandon {"reponse": 200|404|409|502}` la réponse du
prochain abandon. Banc : `banc_relais_sandbox` (`#[ignore]`, en debug, aucune clé),
`docs/mesures/2026-10-09-commander-sandbox.json`.

**Le parcours se montre en six étapes** (A3) : *Votre livre · Livraison · Prix · Fichiers
· Paiement · Suivi*, un bandeau en tête. **La machine ne change pas d'états** :
`commande.ts::etapeVisible(parcours, { preparation, suivi })` en est l'habit, et
`etapesDuParcours` rend passées, courante, futures, avec le seul retour que `avancer`
accepte — la Livraison depuis la grille ; les fichiers partis, rien ne revient en
arrière. « Votre livre » est l'écran de la préparation (`progresExport` d'App, page par
page) ; « Suivi » tient tant qu'un paiement vient d'aboutir (état local `suivi`,
« Fermer » le lâche). Chaque commande est une carte : `referenceCourte` (huit signes,
l'identifiant entier au survol), la date d'`IntentionVue`, « test » en sandbox, la frise
`JALONS` placée par `jalonsAtteints` — **« Livrée » n'est jamais atteinte**, aucun état ne
la dit ; un état inconnu ou hors du chemin ne pose aucun jalon. **À droite du parcours,
`Rassurance`** : chaque phrase est un fait du relais, et une phrase qu'on ne prouve plus
s'en va. Stripe Checkout encaisse (le relais ne voit qu'une session) ; rien n'est débité
sans session payée ; les fichiers montent en `https` et le balayage quotidien retire
les objets dès l'état 100, à trente jours au plus tard ; l'annulation rembourse sous
l'état 30 ; « en France » seulement quand le relais n'ouvre qu'elle (`livreEnFrance`).
Rien sur le suivi du colis (le niveau `cp_postal` n'en promet pas) ni sur un délai que la
grille ne rend pas. **Et aucun lien vers Signaler** (A4) : il ouvre une issue GitHub
publique, quelqu'un y citerait sa commande ; un contact commande attend le réel.

### Le prix pendant la construction (1.1-f)

**« À partir de 46 € livré » dans le pied du livre et des planches** (`ChoixImpression.tsx::PrixLivre`),
pour `2 × planches` pages relevées au minimum du produit, lu dans une table que publie un Worker
à part, `booklibre-tarifs` (dépôt du relais, `wrangler.tarifs.toml`), rempli par cron quotidien :
un devis par nombre pair de pages, parce que Cloudprinter change de site en chemin (mesure du
20/10). **L'app lit une case et ne recalcule rien** (`impression.ts::prixPour`). Rien sans table,
sans pays livré, pour un format sans produit, au-delà de 200 pages ou d'un instantané de plus de
sept jours (`core::tarifs`, et le Worker le refuse aussi) : jamais un chiffre en dur.

**L'appel ne part qu'après « Par Booklibre »** (revue 1.1-c-f, C59) : la question « Comment
l'imprimer ? » (`QuestionAccueil`, sur l'accueil, puis les Préférences) est rangée dans
`booklibre.impression` sur le modèle de `maj.ts`, et `impression.ts::appelPermis` décide. Une
lecture par ouverture, en mémoire. « Moi-même » oublie la table. Le pays vient de la table
(noms par `Intl.DisplayNames`), « Un autre pays » dit « pas encore livré » et continue ; il ne
part jamais. **Jamais dans la version App Store** : `tarifs_offerts` et `tarifs_lire` y sont
coupés par `cfg`, le front ne pose pas la question, `mas.sh` refuse un binaire qui porte
`booklibre-tarifs` ou `/v1/prices`. **L'adresse est compilée comme celle du relais**
(`tarifs::url_pour`) : le sandbox en debug ou avec `BOOKLIBRE_RELAIS_SANDBOX=1`, sinon
`BOOKLIBRE_TARIFS_REEL` (hôte seul, `reel_valide`), posé par `release.yml` depuis la variable du
dépôt du même nom, seulement si elle l'est. Sans adresse, ni question ni prix. Un GET nu par
`relais::Transport`, sans bearer ni en-tête propre. Au harnais, `/__dev/relais/tarifs` rend une
table fixe.

## CloudCore et S3, côté moteur et CLI

**Le moteur et la CLI gardent CloudCore et S3.** `core::commande` parle à CloudCore
(`devis`, `commander`, `etat`, `annuler`) derrière le trait `Http`, `Ureq` en vrai
(rustls, 60 s), un faux en test ; `core::depot` pose les deux PDF sur un seau S3 par PUT
présigné (`rusty-s3`, URL en chemin), lisible sept jours, clés d'objet limitées à
`booklibre/<référence>/album-print.pdf` et `album-cover.pdf`. Le moteur reste synchrone,
sans tokio ; les deux crates sont passés à l'audit de licence avant leur première ligne.
Seul `--devis` les appelle depuis la CLI ; le dépôt et la commande ne tournent qu'au banc.
`SECURITY.md` le dit : l'app fait un appel, la vérification de mise à jour, et la CLI
joint `api.cloudprinter.com` avec la clé de qui la lance.

Cinq choses à ne pas défaire. **Le secret ne fuit pas** : `Cle` et `Acces` rendent `***`
en `Debug` et `Display`, sans `Serialize`, la clé n'entre que dans le corps par
`commande::appeler`, et tout texte venu de dehors passe par un masque. **Le mode sandbox
ou réel est déclaré**, CloudCore ne le dit jamais (seul l'état 501 le trahit). **Le devis
et la commande nomment l'article pareil** (`commande::ARTICLE`), et `orders/info` met le
numéro d'état dans `state`, pas dans `state_code`. **Le papier est figé** sur celui du
dossier préparé : `passer` rend `PapierRefuse` avant tout dépôt. **Les objets se
retirent** à 100, 500, 501 ou trente jours (`depot::a_retirer`), et une erreur à
mi-chemin retire ce qui a été posé. Un produit par format (`commande::produit_pour`) :
tous sauf `paysage-28x21`, qui passe par Quick order. Banc : `banc_commande_sandbox`
(`#[ignore]`, `CLOUDPRINTER_SANDBOX_API_KEY` et `R2_*`).
