Extrait du CLAUDE.md le 2026-12-24. Chemins relatifs à la racine du projet.

# iPhone et iOS

**Le moteur tourne sur iOS (i1)** : `booklibre-core` compile pour `aarch64-apple-ios`
(iOS 17, `IPHONEOS_DEPLOYMENT_TARGET=17.0`) et ses tests passent dans un iPhone du
simulateur. **ImageIO et CoreGraphics sont gardés par `target_vendor = "apple"`**
(`heic::system()`, le module `imageio`) : un HEIC d'iPhone, un RAW et leurs profils se lisent
par le même décodeur sur le Mac et sur iOS, sans `CoreServices`. Ce qui est propre au Mac reste
`target_os = "macos"` : `maison.rs` (i2), `sips`, `/System/Library/ColorSync`, les bancs sur des
chemins du Mac. Polices : sur iOS `font::dossiers_de` ne rend que `/System/Library/Fonts`, et une
liste vide retombe sur la face du projet et les six faces OFL des thèmes. **Le simulateur lit le
`/System/Library/Fonts` du Mac hôte** (786 faces), pas celui du runtime iOS : ce qu'un vrai
iPhone laisse lire reste à mesurer (`docs/mesures/2026-12-22-ios-determinisme.json`). Les tests du pont, du
marqueur et du dossier personnel sont `ignore` sous iOS, raison écrite. `scripts/ios-test-core.sh`
construit, crée au besoin « Booklibre iPhone 16 » (runtime iOS 26.5), lance chaque binaire par
`simctl spawn`, puis compare **à l'octet** le PDF de fixture du Mac et de l'iPhone
(`pdf::tests::le_pdf_de_fixture_est_le_meme_partout`, empreinte `EMPREINTE_FIXTURE_I1` tenue sur
les trois OS par le gate). La CI ne l'exécute pas : le job `ios` de `check.yml` (PR seulement)
fait `cargo check` pour l'iPhone et `cargo test --no-run` pour le simulateur. Fixture HEIC :
`crates/booklibre-core/tests/fixtures/heic/` (CC0, `ORIGINE.md`).

**L'app s'ouvre sur iPhone (i2).** Projet Xcode versionné dans `src-tauri/gen/apple` (`tauri ios init` puis retouché à la main :
`project.yml` porte `TARGETED_DEVICE_FAMILY: "1"`, iPhone seul, portrait et paysage, et
`PrivacyInfo.xcprivacy`, **le même fichier que le Mac App Store**, inventaire iOS dans son
commentaire ; `xcodegen generate` après toute retouche). Identifiant `fr.morain.colophon`, équipe
`27VZJ5H6Q9`, iOS 17 : `tauri.ios.conf.json`, que Tauri fusionne (fenêtre sans `minWidth` ni
`titleBarStyle`, sans updater). **L'`Info.plist` du Mac s'appelle `Info.macos.plist`** et
`tauri.conf.json` le nomme (`bundle.macOS.infoPlist`) : Tauri fusionne un `Info.plist` posé à
côté de la configuration dans le bundle iOS aussi, qui aurait reçu la demande de photothèque.
L'iPhone a `Info.ios.plist` (nom, FR et EN, catégorie Photo, `ITSAppUsesNonExemptEncryption`
faux, `UIFileSharingEnabled` et `LSSupportsOpeningDocumentsInPlace` vrais) ; aucune demande de
photothèque. **Ce qui n'existe que sur ordinateur est sous `cfg(desktop)`** (la cfg de
tauri-build) et en dépendances `cfg(not(any(ios, android)))` : updater, process, `booklibre-mcp`
et `--mcp`, le pont et le marqueur `.booklibre-ouvert`, `mcp_chemin_serveur`. Capacités : `default.json` (toutes
plates-formes), `default-bureau.json` (quitter) et `maj.json` portent `"platforms"` d'ordinateur ;
la saveur `mas` charge `default*.json`. **Les albums vivent dans `Documents/Albums`** du conteneur
(`maison::dossiers_des_albums`, branche iOS sur `$HOME`, qui y est le conteneur ;
`albums_base` de l'app la lit, le Stockage compte ce dossier en plus des données), créé au
lancement pour que l'app Fichiers montre Booklibre. Le menu natif est en TypeScript : sur iOS
ses appels échouent sans rien casser. **`scripts/ios-app.sh construire|lancer`** construit
`Booklibre.app` pour le simulateur sans signature et relit l'`Info.plist` du bundle : le CLI
Tauri seul refuse (cargo-mobile2 exige un runtime simulateur ≥ le SDK d'Xcode, 27.3 ici, que la
machine n'a pas), le script le lance donc en `--open` derrière un faux `open` pour qu'il serve
ses options à `xcodebuild`. La CI (`ios`) le lance après `cargo check -p booklibre-app --target
aarch64-apple-ios`. Icônes iOS : `scripts/icone.sh`, fond papier `#F6F2E9`, aplaties en RVB
(ITMS-90717). Sur l'iPhone d'Alexis, en release : dans
`crates/booklibre-app`, `CI=true npx tauri ios build --export-method debugging`, puis `xcrun devicectl
device install app --device <udid> src-tauri/gen/apple/build/arm64/Booklibre.ipa`. **Toute entrée Swift
`@_cdecl` est `public`** : Xcode 27 rend les autres locales en release, et ni le simulateur ni la CI
(debug) ne le voient ; un test lit notre greffon, `tauri-plugin-dialog` est tenu à 2.8.2 au moins.

**Les photos arrivent sur iPhone (i3)** par le sélecteur du système, `PHPickerViewController`
**sans `photoLibrary:`** : aucun accès à la photothèque, aucune question posée, et
`preferredAssetRepresentationMode = .current`, sans quoi iOS rend un HEIC en JPEG ;
`UIDocumentPicker` (images ou dossiers) en second. Le greffon
`src-tauri/plugins/photos-ios` (Swift) ne fait que copier vers un dossier d'attente, quatre à la
fois, une photo en échec nommée sans arrêter les autres ; il n'a **aucune commande pour le
JavaScript** : la fenêtre appelle `arrivage_choisir|annuler|abandonner`, qui l'appellent.
**iOS tue et recharge la page pendant que le Rust continue** : l'étape vit en `sessionStorage`
(`retenirChoix`), et la page revenue attend `arrivage_reprendre` ou `composition_attendre`, qui
tiennent sur deux verrous (`CHOIX`, `COMPOSITION`) ; rien ne s'efface sous une composition. Se
prouve au simulateur par `kill -9` du processus `WebContentExtension`.
`booklibre_core::arrivage` décide du reste, testé sans iPhone : noms `0001-IMG_0001.HEIC` (l'ordre
du choix, deux `IMG_0001` possibles), dossier `Documents/Photos/2019-06`, date et lieux relus dans
le fichier rangé, déplacé à l'octet. Un dossier sans album porte `.arrivage` et s'efface au choix
suivant ; `adopter` ôte la marque après la composition. **iOS change le chemin du conteneur à
chaque mise à jour** : `maison::chemin_actuel` ramène au conteneur courant les chemins absolus de
`lieu.json` et des albums. Les écrans vivent dans `IphoneView.tsx` (`surIphone`, jamais vrai
pour la démo en ligne) : accueil, choix du livre, composition ; la page de l'album est dans
`AlbumIphone.tsx`, la retouche a les siens (i4b, plus bas).
`html.iphone` prend `font: -apple-system-body` : les écrans sont en `rem` et suivent Dynamic Type,
les seuils AX1 et AX3 par requêtes de conteneur.

**L'accueil et le feuilletage de l'iPhone (i4a).** Trois onglets au premier niveau seulement
(`OngletsIphone.tsx` : Albums, Commandes, Compte). La liste vient de `booklibre_core::accueil`
(le harnais lit la même) ; un album illisible reste listé et supprimable. **Sa vignette est la
couverture du moteur** (`cover::premiere_pdf`, photo prise dans le cache de vignettes, jamais un
original), dessinée une fois et gardée par `premieres.ts` sous `id|modifie`. **Supprimer efface
aussi les copies de photos que plus aucun album ne lit** (`arrivage::supprimer`, sous le verrou
`COMPOSITION`) ; seules les copies rangées par l'app partent (`copies_rangees` : les noms
que `ranger` a notés dans `.copies` avec leur taille, jamais l'allure d'un nom ; un fichier remplacé depuis reste ; sans liste, rien ne part), un fichier déposé par la personne reste ; l'album ouvert refuse, et au harnais
rien ne s'efface du disque.
**`LiseuseView.tsx` montre le PDF d'aperçu, jamais un second rendu** : une page debout, la planche
couché (`liseuse.ts`, pur), trois pages montées au plus, canvas remis à zéro au démontage. Tourner
l'appareil met fin au geste et garde la page ; l'endroit lu vit en `sessionStorage`
(`iphone.lecture`), que relit une page rechargée par iOS. **Les marges sûres ne suivent la
rotation que grâce à `UIApplicationSceneManifest`** (`Info.ios.plist`, sans
`UISceneConfigurations`) : sans lui, `env(safe-area-inset-*)` garde les valeurs du portrait. Une
seule marge, `--marge-g`/`--marge-d`. La barre d'état ne se cache qu'en feuilletage couché
(`barre_etat`). **L'app se tient debout, seule la liseuse tourne** : `orientationLibre` (commande
`orientation`, dans la même file que la barre d'état) ouvre le couché à l'entrée de la liseuse et le
referme à la sortie ; le greffon le ferme dès que la fenêtre existe (`load`), `main.tsx` au
chargement, pour une page rechargée par iOS.
`project.yml` garde les trois sens, sans quoi iOS refuserait le couché à la liseuse aussi.
**Toute retouche de ces écrans repasse `scripts/iphone-rotation-cdp.mjs`**
(393 × 852 et 852 × 393, à la main : Chromium, le serveur de dev et un album ; il simule les
marges sûres, donc ne voit pas un défaut des vraies) ; un balayage se mesure en release,
`BOOKLIBRE_IOS_CONFIG=release scripts/ios-app.sh lancer`. Mesures :
`docs/mesures/2026-12-24-ios-accueil-feuilletage.json`.

**La page de l'album, « le livre en main ».** `AlbumIphone.tsx` ; `enMain.ts`, pur, tient les
mesures du rail. La couverture, puis les planches, glissent au milieu ; la bande de vignettes sert de
repère ; Retoucher, Couverture et Commander sont en bas, l'export en haut. **Aucun rendu de plus** :
la couverture est celle de `premieres.ts` (504 px, puis 1200) sur `MiniCouverture` ; une planche est
une `MiniSpread legere` (photos et objets posés, sans légendes), puis un `SceneCanvas fidele` par-dessus, quand rien ne bouge (`Calme`) et que
ses photos sont là. Le PDF d'aperçu n'est demandé qu'à l'ouverture de la liseuse. Trois feuilles
montées au plus, et `neGarderQue` rend les grandes photos des planches quittées. Le ressort et la
vitesse du doigt sont ceux de la liseuse (`avancerRessort`, `vitesseDe`). Le bouton qui ouvre la
liseuse est unique et immobile au milieu : VoiceOver et le clavier le gardent quand la planche change
dessous. La planche regardée vit dans la ref `enMain` d'`App.tsx` : la liseuse et la retouche y
ramènent, l'ouverture d'un album la remet à la couverture. « Retoucher » ouvre la planche
regardée ; depuis la couverture, la première à photos, et son nom la dit (« Couverture » est à côté).

**La retouche au doigt (i4b).** `RetoucheView.tsx` (planche, outils nommés, feuilles) et
`Recadrage.tsx` ; la logique sans écran est dans `retouche.ts`. L'éditeur d'ordinateur n'est jamais
rendu sur iPhone. **Aucune règle d'édition n'y vit** : un geste est un appel à `edits.ts` (ou à
`reserve.ts::poser`), et l'`album.json` sort identique à l'octet à celui de l'ordinateur
(`scripts/iphone-identite-cdp.mjs`). Un geste, un pas, nommé par `apply(edit, pas)`. Un refus se
calcule avant `apply` et se dit au bandeau, qui passe **dans** la feuille quand il y en a une :
dessous, tout est `inert`. Un geste coupé (app cachée, rotation, second doigt) n'a pas eu lieu.
Cacher l'app écrit tout de suite, et une écriture ratée se dit et se retente. La planche et l'outil
tiennent en `sessionStorage` (`retenirRetouche`), pour la page qu'iOS tue. Épreuves :
`scripts/iphone-retouche-cdp.mjs` (gestes), `-tailles-` (petit iPhone, AX1, AX3, anglais),
`-coupures-` (écriture ratée, focus, gestes coupés) ; toutes écrivent dans une copie jetable.

**La place et la taille d'une photo** se règlent sur la planche : choisie, un doigt la déplace, deux doigts où qu'ils
soient et ses coins de 44 points la redimensionnent, un seul pas. Sous la planche, des boutons de pas pour VoiceOver ;
« Place d'origine » est dans « Plus ». « Recadrer » n'y touche qu'au cadrage (`placeFixe`) ; sur les couvertures, où
la planche n'existe pas, `Recadrage.tsx` garde prises et glissière.

**La forme, l'inclinaison et le bord d'une photo** : « Plus », puis « Forme, inclinaison et bord » (`HabitIphone.tsx`,
outil `allure`). Les réglages de `HabitBloc.tsx`, en boutons : un degré ou un millimètre par appui, un appui un pas.
Le bandeau annule sans fermer la feuille ; comme sous toute feuille, la barre du haut est inerte. Épreuve : `scripts/iphone-habit-cdp.mjs` ; l'identité
avec l'ordinateur est le geste `allure` de `iphone-identite-cdp.mjs`.

**La présentation de l'iPhone** (`TutoIphone.tsx`) : trois écrans, montrés si `booklibre.tuto` est absent
**et** la liste d'albums lue et vide ; une liste non vide vaut « déjà vu » ; relus depuis Compte. L'aide de la
première retouche (`booklibre.aide-retouche`) part à la première modification de l'album. Un stockage qui ne s'écrit pas les tait. Elle n'annonce que ce qui marche dans ce build : un test
refuse commande, synchro et PDF tant qu'ils n'y sont pas. Épreuve : `scripts/iphone-tuto-cdp.mjs`.

**Les textes et la couverture au doigt (i4c).** `TexteView.tsx` (l'écran, calé sur `visualViewport`,
seul à savoir la place que laisse le clavier) et `textes.ts`, pur : où chaque texte s'imprime, ce qui
y tient, la frappe à retrouver (`iphone.brouillon`). **La limite est une largeur mesurée** dans la face
du livre, jamais un nombre de signes ; ce qui dépasse est montré, « OK » attend, et rien n'est coupé
sans « Garder ce qui tient ». Le moteur rapetisse une ligne trop longue (`captionPose`, `textePose`,
`premiere`) ; l'écran garde légende, chapitre et page de texte au corps plein, la légende au bout
de sa photo, le sous-titre au moins au corps d'une légende, le titre dans `TITRE_MAX`, la borne que le
moteur a mesurée. Une page de texte va à la ligne à l'écriture (`aEcrire`) : le moteur ne la replie pas.
« OK » attend que le moteur ait jugé les signes tapés (`conclure`) : un signe absent s'imprime « ? », plus
ou moins large. La frappe survit à la page qu'iOS tue, pas à l'app fermée (`sessionStorage`).
La couverture (`CouvertureRetouche.tsx`) est une planche avant la première, par des outils
d'`Endroit` ; son titre suit celui de l'album tant qu'ils sont égaux. « Taille et police », dans l'écran
d'écriture du titre, du sous-titre et de la quatrième, ouvre `StyleTexteCouverture` : l'aperçu y montre la
frappe en attente, qu'on retrouve en fermant. La photo de quatrième a sa taille et sa position. **`SceneCanvas` prend `fidele`
sur iPhone** : sans grossissement ni plancher, une légende qui tient ne sort plus de la page à l'écran.
Épreuve : `scripts/iphone-textes-cdp.mjs` (`CAS=iphone,se,se-en,ax1,se-ax3,se-ax3-en,pire,pire-ax3`,
deux ou trois à la fois ; clavier simulé, les signes absents de la police ne s'y voient pas).

**Exporter et commander (i5, i6).** `ExportIphone.tsx` et `CommanderIphone.tsx`, leur logique sans
écran dans `export-iphone.ts` ; le parcours et les phrases du relais restent ceux de `commande.ts`.
L'export écrit un seul PDF (profil `generique`) dans le dossier temporaire et passe par la feuille de
partage du système. Le natif de la commande est `commande_ios.rs` : une préparation ne fait qu'une
commande (jeton et verrou `CREATION`), que la page rechargée par iOS reprend ; la préparation, elle,
ne vit qu'en mémoire. `Paiement.swift` montre la page de Peecho dans `SFSafariViewController`, et
`ouvrir_paiement` ne rend la main qu'à sa fermeture. « Commander le livre » n'existe pas sans relais
compilé, se montre toujours en sandbox, et en réel seulement si le relais répond. Un refus du
contrôle offre « Retoucher » quand un geste d'iPhone le répare (`aRetoucher`), sinon composer à nouveau.

**Textes libres, stickers et ornements au doigt.** Une seule entrée, « Ajouter », dans la barre de la
retouche. `objetTactile.ts`, pur, compte les gestes ; il appelle `edits.ts` (`addObjet`, `addSticker`,
`addOrnement`, `setObjet`, `removeObjet`) et n'écrit aucune règle : mêmes packs, même pli, même `album.json`
que l'ordinateur. `AjoutsIphone.tsx` porte le choix, le calque et les réglages, `TexteLibreView.tsx`
l'écriture. Un premier toucher prend l'objet, un second ouvre son texte. **Chaque glissement a son bouton
dans les réglages** (déplacer, élargir, tourner), pour VoiceOver. Un texte vidé se retire. La frappe
survit à la page qu'iOS tue, comme les autres textes. `ObjetsPlanche.tsx` liste ce que porte la planche.
Épreuve : `scripts/iphone-ajouts-cdp.mjs`
(`CAS=iphone,se,se-en,ax1,se-ax3,se-ax3-en`) ; il relit l'`album.json` après chaque geste.

**La carte au doigt.** Elle se pose par « Ajouter », même sans lieux, et se manie sur la planche comme les
autres objets. « Modifier », ou un second toucher, ouvre `CarteIphone.tsx` : l'aperçu, qui reste en haut, et
les réglages dessous. La logique est dans `useCarte.ts`, les champs dans `CarteReglages.tsx` et
`CarteLieux.tsx`, l'aperçu dans `CarteCadreur.tsx` : l'ordinateur s'en sert aussi, **une règle de carte ne
s'écrit pas dans `CarteIphone.tsx`**. Un doigt glisse une épingle ou le fond, deux doigts cadrent ; un geste
coupé n'écrit rien ; chaque glissement a ses boutons. Le lieu ouvert se retrouve après une page tuée. Une carte de
voyage garde ses étapes, et l'écran le dit. Épreuve : `scripts/iphone-carte-cdp.mjs`
(`CAS=iphone,se,se-en,ax1,se-ax3,sans-lieu,ensemble`), sur la copie d'un album dont les photos ont au moins deux lieux.

**La version App Store de l'iPhone** partage la fiche, l'identifiant et la saveur `mas` du Mac.
`scripts/ios-store.sh` archive sans signature, signe à l'export avec un profil déjà sur la machine
(`BOOKLIBRE_IOS_PROFIL`), puis contrôle l'`.ipa` lui-même : version, `Info.plist`, icônes, manifeste face aux
API importées, relais réel présent, sandbox, updater, Polarsteps et aperçu absents. `--essai` fait la même
chose avec le profil de développement ; **rien ne part sans `--envoyer`**. **Xcode ne transmet pas les
`BOOKLIBRE_*` à cargo** : le script les passe par un `.cargo/config.toml` temporaire. La synchro n'entre
qu'avec `--avec-synchro`. Ce que `mas.sh` et lui partagent est dans `scripts/store-commun.sh`. Brouillons de la
fiche : `docs/store-ios/`.

**Un lien web s'ouvre par `PhotosIos::paiement`** (feuille Safari dans l'app) : `navigateur` n'a pas
d'autre chemin sur iPhone. Stockage, Signaler et À propos repassent `scripts/iphone-panneaux-cdp.mjs`.
