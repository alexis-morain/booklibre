Extrait du CLAUDE.md le 2026-12-24. Chemins relatifs à la racine du projet.

# Booklibre (ex-Colophon), pilote technique

Ce fichier possède la **technique** : le moteur, l'app, le gate, les pièges de code,
l'architecture. La **gestion** (le cap, la publication, les fournisseurs, le verdict
papier, le lancement, les arbitrages produit) vit hors du dépôt, dans
`~/Documents/08_IA/02_Outputs/Booklibre/CLAUDE.md`. Une session cloud ne voit que ce
fichier : tout ce qu'il faut pour coder est ici, et rien d'autre n'est supposé.

Le glossaire du domaine est `CONTEXT.md`. Un synonyme dans un diff est un rapport de bug
qui attend.

Logiciel libre d'albums photo : un dossier en entrée, composition automatique, tout
modifiable, PDF prêt à imprimer. Tauri 2 (Rust + React), GPL-3.0, version 1.4.0 : `release.yml` refuse un tag
si les quatre fichiers de version ou la section `## [X.Y.Z]` du CHANGELOG manquent. Depuis la
1.1, la release compile le relais réel et les tarifs (variables du dépôt
`BOOKLIBRE_RELAIS_REEL` et `BOOKLIBRE_TARIFS_REEL`), depuis la 1.3 l'API de l'aperçu
(`BOOKLIBRE_APERCU_REEL`) ; `mas.sh` les retire. Le tag `v1.0.0` (`b222272`) existe, ne sort jamais (import
Photos cassé) et ne se repose pas ; au Mac App Store, la 1.0.0 (build 173) a été retirée de la revue et la 1.1.0 (build 198) y attend, sortie manuelle.

**Le logiciel s'appelle Booklibre, le code aussi (N-s2).** Tout ce
qu'un utilisateur lit dit Booklibre : `productName`, fenêtre, menus, i18n, installeurs,
CLI `booklibre`, page de fin (« Composé le … avec Booklibre {version}. », titre
« Colophon » inchangé), `/Producer` et `x:xmptk`, liens (`booklibre.app`,
`hello@booklibre.app`, `github.com/alexis-morain/booklibre`). Les crates, les modules
et les variables s'appellent `booklibre-*` / `BOOKLIBRE_*` depuis N-s2. **Gardent le nom
Colophon, exprès** : la page de fin (clé `colophon` d'`album.json`, `colophon.rs`,
`setColophon`/`hasColophon`, clés i18n `*.colophon.*`, `colophon_size_mm`), le pack
d'ornements `colophon` (`PACK_INTERNE`, cité par les albums), le fichier `colophon.log` du dossier de données ; les clés `localStorage` s'appellent
`booklibre.langue|maj|impression|recents|rendu` et `stockage.ts::lireCle` relit l'ancienne
clé `colophon.*` (recopiée sous la neuve) : ne jamais la retirer,
l'identifiant `fr.morain.colophon`, l'ancien dossier d'import `~/Pictures/Colophon`
(`photos::DOSSIER_D_AVANT`, toujours accepté : les photos déjà importées y vivent), le petit
dépôt `colophon-site` (renvois Pages de la 1.0.1), et **l'`UpgradeCode` du MSI**,
épinglé dans `tauri.conf.json` à la
valeur lue par `msiinfo` dans le MSI publié de `v1.0.1` (le UUID v5 de
`Colophon.exe.app.x64`) : sans lui, Tauri le dérive du `productName` et la 1.1
s'installerait à côté de la 1.0.1. `i18n.test.ts` refuse « Colophon » dans toute chaîne
sauf trois anglaises qui nomment la page ; `le_renommage_garde_l_identifiant_et_l_upgrade_code`
tient la configuration. L'updater interroge `booklibre.app/latest.json` puis GitHub ;
`maj-site.yml` publie le premier à la publication d'une release, inerte sans
`CLOUDFLARE_API_TOKEN`. Le nom est dans chaque PDF : le banc
`banc_octets_d_un_album_sans_objet_libre` rend désormais **214 821 o** (les 214 814 cités
plus bas sont ceux de l'ancien nom, et le code de R-s1 les rend encore avec lui), et
`EMPREINTE_SANS_FOND` de `cover.rs` a été reprise de même.

**Le dossier d'import est `~/Pictures/Booklibre/<album>` (N-s1).** Un album importé avant
lui vit sous `~/Pictures/Colophon/<album>` et `album.root` y pointe : `photos::dossier_propose`
réutilise ce dossier s'il existe (un réimport ne recopie rien), `dossier_d_import_valide`
accepte les deux bases, et rien n'est jamais déplacé. La phrase de la photothèque
(`Info.macos.plist`, `Info.mas.plist`, les deux `InfoPlist.strings`) nomme le nouveau dossier, un
test le tient.

## Chaîne de distribution, signature et Mac App Store

Chaîne de distribution : `NOTICES.md` et `src-tauri/notices.md`, la copie embarquée,
régénérés ensemble par `notices.sh` et identiques (le gate ne les compare pas), CSP réelle, CHANGELOG, README,
modèles d'issue, `check.yml` et `release.yml` (binaires, SHA-256, `latest.json`), updater
branché, `audit.yml` (avis RustSec, hebdomadaire, hors chemin de fusion). **La version vit
à quatre endroits et `scripts/versions.py` est le seul à les comparer** : dans le gate sans
argument, dans `release.yml` avec `--attendue <tag>`, qui refuse aussi un CHANGELOG sans
section `## [<tag>]`, et qui ne construit rien avant un `check.sh` vert. Le gate construit
le bundle Vite et garde le petit dossier (`scripts/petit-dossier.py`, 24/25/30/2 photos
depuis la fiche de corse). Windows ne sort que le MSI (`bundle.targets`), pour une seule
forme d'artefact de mise à jour. **Le DMG est signé Developer ID et notarisé** quand les
cinq secrets Apple sont posés, tous ou aucun (`release.yml` refuse un jeu partiel) :
Tauri signe l'app en runtime durci, la notarise et l'agrafe ; `scripts/signature-macos.sh`
notarise le DMG, que Tauri laisse, puis vérifie au lieu de supposer. **Le runtime durci
refuse la photothèque** à qui ne la déclare pas : sans `entitlements.plist`
(`personal-information.photos-library`), seule une release signée rencontrerait ce refus,
jamais le bundle ad hoc du Mac de dev. Vérifié le 10/10 : un DMG Developer ID notarisé
par Apple, agrafé, accepté par `spctl`, installé, demande la photothèque et en affiche les
albums. La forme du refus sans la clé n'est pas mesurée. `signature-macos.sh verifier`
tourne aussi en local avec un certificat Apple Development.
**La version Mac App Store est une saveur, pas une branche** (MAS-s1) : feature Cargo
`mas` et `VITE_BOOKLIBRE_MAS=1`, construite par `scripts/mas.sh build|pkg|valider|envoyer`
seulement, jamais par la CI ni le DMG. Elle n'enregistre pas l'updater et ne charge pas
`capabilities/maj.json` (`build.rs`), `tauri.appstore.conf.json` retire `plugins.updater`
par fusion (`null`), et `mas.sh` le **prouve sur le binaire** (ni `latest.json` ni la clé).
**Elle commande (C-s1)** : `mas.sh build` compile le relais réel de la release
(`BOOKLIBRE_RELAIS_REEL` de l'environnement, du `.env` de gestion ou de la variable du dépôt)
et refuse de signer pour le Store sans lui ; `BOOKLIBRE_RELAIS_SANDBOX=1 mas.sh build --essai`
branche le sandbox, jamais avec une signature App Store ; le binaire est prouvé porter l'hôte
attendu et pas l'autre. Tarifs et aperçu restent dehors. `src-tauri/src/store.rs` tient que
les commandes de Commander et `relais_attente` n'ont aucun `cfg` de saveur, et que
`PrivacyInfo.xcprivacy` déclare les six types collectés de l'étiquette.
Sous bac à sable, `$HOME` est le conteneur : tout dossier de la personne passe par
`core::maison::vrai_dossier_personnel` (getpwuid), et `~/Library/Fonts` n'est pas listé
(`font::installed_avec`). `album.root` se rouvre par un **marque-page de sécurité**,
`root.bookmark` à côté d'`album.json` (`signet.rs`, `signet.m`), résolu dans `open_album`
avant toute lecture ; sans lui, `dossier_a_revoir` et le bouton qui rechoisit le dossier.
Un dossier déplacé, le marque-page le suit : `ouvrir` le donne à la résolution comme dossier
indiqué (`portable::resoudre`, après `lieu.json`), qui le retient dans `lieu.json`. Un refus de
`revoir_dossier` est un code `refus-revoir:…` que `racine.ts` traduit en phrase.
**Une app signée « Apple Distribution » ne se lance pas sur ce Mac** (AMFI, « No matching
profile found ») : l'essai à l'écran se fait par `mas.sh build --essai`, ad hoc même quand le
`.env` porte les identités. **`valider` et `envoyer` passent par l'API `buildUploads`**
(`scripts/asc-envoi.py`, bibliothèque standard, jeton ES256 signé par `openssl`, tests au gate) :
`xcrun altool` est cassé depuis Xcode 27.2. L'API n'a pas d'équivalent de `--validate-app` :
`valider` vérifie la signature Installer du .pkg, le profil et le bac à sable de l'app qu'il
porte, la clé, l'app chez Apple et un build neuf et croissant ; les refus d'Apple sur le binaire
n'arrivent qu'à l'envoi (buildUpload FAILED, messages affichés). Le `CFBundleVersion` est le nombre de commits de `HEAD`
(`BOOKLIBRE_MAS_BUILD` le force) : unique et croissant si l'on envoie depuis `main` à jour.
Ouvrir, révéler, naviguer passent par NSWorkspace en `mas`, par `open` ailleurs. Les droits
sont exactement ceux de `entitlements.mas.plist`, un test les compte ; **`network.client` y est
pour WebKit**, pas pour l'app : sans lui, sous bac à sable, WebContent meurt au lancement et la
fenêtre reste blanche (mesuré le 15/10). **Le dialogue d'enregistrement n'accorde que le fichier
choisi**, jamais son dossier : un `.part` ou un second fichier d'à côté est refusé. D'où
`print::poser_pdf` (repli par le dossier temporaire) et le dialogue propre à la couverture en `mas`
(qu'aucun bouton n'atteint aujourd'hui : Cloudprinter passe par « Préparer », qui choisit un
dossier, et « PDF sans contrainte » n'écrit qu'un fichier). La GPL tient par la
permission additionnelle de `LICENSE-APPSTORE.md`.
**`thumb::chemin` est la seule porte vers une vignette
du cache**, six lecteurs y passent, un nom qui n'est pas un nom de fichier est refusé.
**`url_de_rapport` est un jeu fermé**, et Windows ouvre par `rundll32`, jamais `cmd`.
Reste le parcours de correction.
