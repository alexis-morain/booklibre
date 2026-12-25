Extrait du CLAUDE.md le 2026-12-24. Chemins relatifs à la racine du projet.

# Envoi, commande, relais, livres

## Envoi, le dossier préparé et la commande

**Envoi parle à qui fait un album, pas à un imprimeur** (A2, `EnvoiView.tsx`, `envoi.ts`).
`EnvoiView` tient l'état, `EnvoiPage` le dessine et se rend sans navigateur
(`envoi-page.test.tsx`). Les défauts d'abord, puis **deux portes** en cartes radio
(`envoi.ts::portesOffertes`, `porteOuverte`) : « Télécharger le PDF » et « Faire imprimer
et livrer ». **Sans relais compilé, la seconde n'existe pas** et la première n'est pas
une carte : rien n'annonce la commande (test). Le bouton suit la porte
(`envoi.ts::boutonEnvoi` pour celui du PDF) : « Télécharger le PDF » enregistre un seul PDF (`export_pdf`, sans
manifeste) : celui de Peecho, sans fond perdu, ou sous « Un autre imprimeur ? » le PDF libre à
3 mm (profil `generique`). Un album d'un format que Peecho ne vend pas (`envoi.ts::exportSeul`)
sort toujours en `generique` ; « Faire imprimer » ouvre Commander, ci-dessous. **La porte
n'affiche aucun prix** : il vient au choix de la reliure (`commande.ts::guichetDesPrix`),
**jamais une commande créée pour afficher un prix**, jamais un chiffre en dur. À droite,
le livre en volume (`Livre3D.tsx`, A4, voir « Le livre en volume et son fond »), son
fond sous lui, format en cm, pages, reliure par la porte Booklibre seulement (`commande.ts::nomFinition`),
et « Feuilleter », qui est ⇧⌘P **ouvert sur la couverture** quand son aperçu
vient d'être rendu, sur la première planche sinon (`envoi.ts::ouvertureDuFeuilletage`,
`basculerFidele(true)`). **Liste noire** : fond perdu, zone sûre, PDF/X, sRGB, RVB, CMJN, ppi, dpi, output
intent, imposition, prévol, profil ne s'affichent que dans un repli — la fiche sous
« Pour les imprimeurs » (porte PDF seulement), faux-titre et colophon sous « Pages de
début et de fin » (ouvert d'office quand un défaut y renvoie). Prodigi et Lulu restent
dans `printer.rs` et la CLI (`--profil`) ; Lulu y garde ses deux fichiers. Au
harnais, `POST /__dev/relais/panne {"absent": true}` rejoue un build sans relais.

**Le dossier préparé est `export::preparer`** (CLI `--preparer`, et Commander par
`preparer_pour_commande`) : `<Titre> – <imprimeur>` avec `album-print.pdf`,
`album-cover.pdf` chez qui prend deux fichiers, `export.json` (par
`export::noter`) et `fiche.txt`, puis le prévol relu **sur ces fichiers-là**
(`prevol::prevol_dossier(dir, fichiers, profil)`, dont `prevol(dir)` est le cas
`dir, dir` ; `check()` reste pure). **Un identifiant d'imprimeur inconnu, lu dans des
données, retombe sur `printer::PROFIL_DEFAUT`** ; tapé à la main (`--profil`, MCP), il est refusé
avec la liste. Un `export.json` au profil inconnu bloque par `fichier_profil`, sans le citer.
MD5 et SHA-256 sont écrits à la main dans
`export`, testés contre les vecteurs de la RFC 1321 et du NIST : le workspace n'a pas de
crate de hachage et n'en gagne pas.

**Peecho est le profil d'un seul fichier** (`printer.rs`, `peecho`, le défaut de l'app, de la CLI et du MCP ;
`formats` : carré 21 et 29, A4, Lettre et A5 dans les deux sens) :
première page la couverture avant, dernière la quatrième, l'intérieur entre les deux, dos
fabriqué par Peecho (`Dos::Fourni`, `cover::dos_fourni` rend son titre, son fond et son encre).
`rogne_exacte` fait sortir **toutes** les pages à la rogne exacte, sans fond perdu ni décalage
gauche/droite : `imposition::feuille` est la seule cote, lue par l'export et par le prévol.
Les bornes de pages se comptent sur le fichier entier, couverture comprise. Règles à lui :
`quatrieme_codes` bloque un texte sous les deux zones de codes-barres de la quatrième,
`quatrieme_codes_photo` avertit pour la photo. Ses codes de la dernière page intérieure tombent
sur notre blanche en queue. `livres::dos_mesure` rend l'épaisseur relevée du dos, par
finition et par taille (la plus basse des deux entre deux relevés, rien au-delà), et son seuil de titre (8 mm compris, contre `SPINE_TEXT_MIN_MM` ailleurs).
`preparer` lui écrit `album-print.pdf`, `export.json` et `fiche.txt`, sans `album-cover.pdf`.
Un livre rigide de Peecho reçoit deux feuilles de garde blanches **qu'on ne met pas dans le PDF** :
notre page 2 y tombe à droite, l'avant-dernière à gauche, c'est l'imposition de `ordre`.

**Par la porte Booklibre, « Faire imprimer » ouvre Commander**, et le PDF se prépare une fois
la reliure choisie : `preparer_pour_commande(titre, finition)`, le même `export::preparer` sous le
profil du livre (`livres::livre`), **sans boîte ni Finder**, dans `<données>/commandes/<Titre> –
Peecho` (`dossier_pour_commande`, qui vide `commandes/` d'abord : une préparation à la fois,
jamais hors du dossier de données). `Preparation.dos` porte alors le titre proposé et dit si le
dos est assez épais. Au harnais, `POST /__dev/preparer-commande`.

**Le Composer pose une couverture** quand `BuildOptions.cover` est vide
(`build::photo_de_couverture`) : la mieux notée du quartile haut, paysage ou carrée,
parmi les photos qui tiennent 250 ppi sur la feuille de couverture des quatre profils ;
titre de l'album, sous-titre `garde::ligne_des_dates`. Une recomposition garde la
couverture choisie. **`couverture_vide` bloque** chez `Fichiers::Deux` (Lulu) et chez qui a
des `formats` : c'est la planche blanche du 21/09. La date du colophon passe par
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
profil à `formats` quand l'album n'en est pas. Avec `finition`,
`preflight` juge sous les bornes et le dos de cette reliure, pas sous ceux du profil.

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
(`relais_creer(…, acquitte)`) : `Vente`, dans `Prepare`, garde la liste relue sur le dossier préparé,
`relais::acquittement_pour` la met en `[[page, ppi]]` avec `version`, `seuil_ppi`
(`relais::SEUIL_PPI`) et `coche_le` (UTC à la seconde, à
l'appel), refuse sans case ou au-delà de 200 pages avant le réseau. Jamais un nom de
photo : le relais le garde 180 jours, sans effet sur prix ni états.

### Commander, par le relais et la page de Peecho

**Peecho vend, encaisse, imprime et livre** ; Booklibre pose un PDF et ouvre une page.
**L'app ne tient aucune clé.** Le relais d'Alexis (`booklibre-relais`, dépôt privé, un
Worker) donne les prix, reçoit le fichier et crée la page de paiement. L'app ne
connaît qu'une adresse compilée, **`relais::RELAIS_URL`** =
`url_pour(cfg!(debug_assertions), SANDBOX_EN_RELEASE, REEL)` : le sandbox `workers.dev` en
debug, ou en release avec `BOOKLIBRE_RELAIS_SANDBOX=1` (le produit final à tester, commandes
en mode sandbox, sinon `Stock::vue` les cacherait) ; en release sinon, **`REEL`**, lu par
`option_env!("BOOKLIBRE_RELAIS_REEL")`, et rien sans lui ; les deux à la fois, ou une autre
valeur que `1`, arrêtent le build (`sandbox_valide`, `relais_unique`) (le gate tourne en debug, d'où la
fonction : son test tient aussi la valeur de la release). La CI publique ne la pose pas : la
release publiée reste inerte. Posée, elle doit être `https://` puis un hôte seul
(`reel_valide`, `const`) : un chemin, un port, des identifiants ou une requête font
**échouer le build** à l'évaluation de la constante, et changer la variable recompile le
moteur (mesuré le 12/10, `option_env!` entre dans les dépendances de cargo, pas de
`build.rs`). Sans adresse, `relais_livres` rend `null` sans un appel et Commander ne s'affiche
pas (jamais grisé) ; une adresse qui échoue n'est pas une absence, et la phrase
`commande.indisponible` avec « Réessayer » prend sa place (`commande.ts::relaisDe`,
état `injoignable` ; au harnais, `POST /__dev/relais/panne`).

**Une release contre le sandbox** :
`BOOKLIBRE_RELAIS_SANDBOX=1 npm run tauri build -- --bundles app`, signée par
`APPLE_SIGNING_IDENTITY`. **Un bundle contre le relais réel** :
`BOOKLIBRE_RELAIS_REEL=https://<hôte> npm run tauri build` dans `crates/booklibre-app` (l'hôte
seul, sans `/` final), puis `install-app.sh` comme d'habitude.

**Les livres sont une seule table**, `core::livres::LIVRES` : un format et une finition, et le
profil Peecho réglé pour eux (bornes de pages, dos mesuré, seuil du titre). Aucune copie en
TypeScript. L'écran ne montre que ce que le relais ouvre (`/v1/checkouts/countries`) **et** que
la table connaît ; aucun pays en dur. Les règles du titre du dos (`verifier_titre` : 60
caractères, largeur en Arial 16 au plus la hauteur moins 20 mm, jamais coupé) et celles de
l'adresse de paiement y vivent aussi.

**Les A5 gardent 14 mm de marge** (`pdf::geometry`) : en proportion ils tomberaient à 9,9 mm et leur
légende à 4,9 mm de la coupe. Le colophon s'y replie entre deux mots (`colophon::replier`) et le titre
de garde peut descendre à 5,9 pt ; aucun autre format n'y arrive.

**Le texte courant reste à 10 mm du pli** (`pdf::MARGE_PLI_MM`, une seule constante) : pages de texte
et de chiffres, garde, colophon, récits de voyage. Les légendes gardent la même marge (`pdf::caption_pose`) : trop longues, elles rapetissent sur leur ligne et le prévol le dit (`legende_reduite`). `gutter` ne règle que les photos.
Une page trop large pour la place rapetisse (`colophon::pose`), elle n'est jamais coupée. Les blocs
d'un récit sont écrits dans `album.json` : un album déjà composé garde les siens.

**Deux comptes de pages.** L'acheteur voit les pages intérieures ; le relais reçoit celles du PDF,
couverture comprise (`relais::pages_du_pdf`, intérieures + 2) et ses bornes se lisent de même
(`commande.ts::bornesInterieures`).

**Le prix ne se calcule pas** (`prixEnClair`) : TTC s'il est rendu, dit « Total estimé » et le montant
définitif renvoyé à la page de paiement ; sinon livre et livraison HT, avec la TVA qui s'y ajoute, jamais
dits le total. Aucun taux dans l'app. `null` n'est jamais zéro. C'est le prix d'un exemplaire en euros : la quantité et
la monnaie se choisissent sur la page de Peecho, comme l'adresse, que l'app ne voit pas.
Les demandes sont comptées (300 par jour et par connexion, puis 429) : `guichetDesPrix` attend
que le choix se pose, garde chaque réponse, et ne réessaie jamais seul.

**Le client vit dans le moteur** (`core::relais`), derrière son trait `Transport` (GET, POST JSON
avec `Authorization: Bearer`, PUT d'un fichier en flux). Les appels partent de Rust, jamais du
webview : la CSP `connect-src` n'a pas bougé. **Le relais n'est pas cru sur parole** : seuls
`content-md5` et `content-type` sont recopiés au dépôt, et l'URL doit être en `https` sur un hôte
`*.r2.cloudflarestorage.com`, sans port ni identifiants. L'ETag relu est comparé au MD5. La
progression sort par `relais:progres`, en octets. **Un refus voyage en un mot** (`Erreur::mot`),
que `commande.ts::phraseErreur` traduit : jamais une erreur brute à l'écran.

**Le secret et les adresses à jeton ne quittent pas Rust.** `commande.json` (dossier de données,
`0600`, écriture atomique, `src-tauri/src/commande.rs`) garde par commande le secret de lecture,
l'URL de dépôt tant que le PDF n'est pas parti et l'adresse de paiement tant qu'elle vit : elles
s'effacent à l'expiration ou au paiement. La fenêtre ne reçoit que des `CommandeVue`. Les
commandes sont sous la clé `livres` ; l'ancienne clé `intentions` ne se lit plus et disparaît à la
première écriture. **Toute écriture passe sous `AppState.stock`** (`commande::modifier`) ; une
relecture fait ses appels hors du verrou puis ne pose que l'état des commandes relues, et une
commande payée ne redevient jamais impayée. Debug et release partagent ce fichier : liste et
relecture ne voient que le mode du relais compilé (`RELAIS_MODE`). `Secret` et `Adresse` rendent
`***` en `Debug`, et le rapport de Signaler ne cite jamais ce fichier
(`le_rapport_ne_cite_jamais_commande_json`).

**Le paiement s'ouvre sans plugin opener** : `ouvrir_paiement` passe par
`livres::adresse_de_paiement`, qui n'accepte qu'une forme fermée et **reconstruit** l'adresse ;
l'hôte de test de Peecho ne passe qu'avec le relais sandbox. Elle ne traverse jamais la fenêtre.

**La machine** (`commande.ts::avancer`) : `repos`, `livraison` (pays, reliure, prix),
`preparation`, `verification` (case des 250 ppi, titre du dos, qui reçoit quoi), `commande`. Un seul
bouton crée la commande, envoie le PDF et ouvre la page. Après, l'état du relais fait foi : le
geste suivant est `Suite`, calculé dans Rust (`deposer`, `page`, `rouvrir`, `perdue`), le même
avant et après une fermeture de l'app. Une retouche de l'album pendant la vérification ramène au
choix. **Le titre du dos est propre à la commande**, l'album n'en change pas ; sous le seuil, le
champ laisse place à l'avertissement.

**Une page déjà ouverte se rouvre.** Sans adresse gardée, le relais répond `page_ouverte` et l'app
avertit que les deux pages restent payables avant `remplacer`. Abandonner n'y change rien : la
commande reste listée tant que sa page peut être payée. **« Payée » ne se dit que quand le relais
le dit** ; « fichier en route » tant que `fichier` n'est pas `lu`, sans délai promis. Une commande
porte autant de suivis que de paiements. Ce qui attend se relit toutes les trente secondes et au
retour sur la fenêtre.

Au harnais, `/__dev/relais/*` rejoue le relais en mémoire : `POST /__dev/relais/panne`
(`{livres}`, `{vide}`, `{absent}`, `{refus}`, `{lent}`) et `POST /__dev/relais/suivant`
(`{etat, payable, commandes, suite}`). `Rassurance` n'a **aucun lien vers Signaler** (A4) : il ouvre
une issue GitHub publique, quelqu'un y citerait sa commande.
