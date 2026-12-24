Extrait du CLAUDE.md le 2026-12-24. Chemins relatifs à la racine du projet.

# Le voyage : lien Polarsteps, composition, originaux

## Le voyage (P-s1)

**`core::voyage`** : `Voyage` (étapes, lieux, dates, récits, météo, segments de trajet, trace)
sérialisé en `voyage.json` à côté des photos, `version: 1` (`lire` refuse une version plus
récente, `TropRecent`). Même patron que la photothèque : **une source produit un dossier**, le
moteur n'apprend pas son nom (seul `Provenance` la porte, jamais un nom d'utilisateur ni un jeton).
`Voyage::bilan` compte étapes, photos, vidéos ignorées, photos sous `SEUIL_COTE_COURT_PX` (2126,
le ppi réel viendra à la composition) et dit si la trace est là.

**`core::voyage::lien`** lit le lien public d'un voyage Polarsteps (`api.polarsteps.com`, API
**figée en 62**, jeton `?s=` transmis tel quel) : `ureq` comme le relais, par un `Transport`
qu'un faux remplace en test (aucun test ne touche le réseau, fixture synthétique dans
`voyage/fixtures/`). Garde-fous : une requête à la fois, `User-Agent` Booklibre, 120 ms de pause,
plafonds de réponse, d'étapes, de photos, de trace et d'octets (`Limites`), hôtes de photos en
liste fermée, jamais d'énumération, de cookie ni de redirection suivie. **La conversion cueille
ses champs un à un** : `user`, `trip_buddies`, `users` ne sont jamais lus. Un champ obligatoire
manquant ou changé de type donne `Erreur::Format` (« passe par l'export »), jamais un voyage à
moitié rempli. Les pays se **recomptent** depuis les codes des étapes (le compteur de la source
vaut 0 sur un tour du monde, et `00` n'est pas un pays). Une photo déjà là n'est pas redemandée
(reprise d'un import interrompu : environ 1,1 s par photo, 28 minutes pour 1 546). Pièges :
`order` des médias n'est pas l'ordre de la réponse ; `route` préfixée `off_` ne se lit pas ;
le trajet prévu (`future_directions`) n'est pas un trajet fait.
**Absent de l'édition Mac App Store** : le module est dans le moteur, mais l'app ne l'appellera
que derrière `cfg(not(feature = "mas"))` (P-s3), le linker ne garde rien de ce que personne n'appelle,
et `mas.sh` refuse un binaire qui porte `api.polarsteps.com` (comme pour les tarifs). CLI :
`--voyage-importer <URL> --voyage-vers <DOSSIER>`, `--voyage-lire <DOSSIER>`. Mesure :
`docs/mesures/2026-11-12-le-lien-polarsteps.json`.

**Composer un voyage (P-s2, `voyage::composition`, `build::composer`).** Un `voyage.json` valide
à côté des photos change le découpage, rien d'autre : une étape est un chapitre, ses photos
suivent l'étape (pas l'EXIF d'une vignette), `dedup`, parasites et `cap_moments` sont coupés
(`thin_twins` et les rejets certains restent), un seul passage, toutes les photos placées.
Sans `voyage.json`, le chemin est celui d'avant à l'octet (comparé au binaire de `main`) ;
un fichier illisible ou trop récent compose en dossier ordinaire et le bilan le dit
(`BuildReport::voyage`). Le récit est un bloc libre (`Contenu::Texte`, 11 pt, 135 mm).
Le texte passe par un **flux** (`voyage::composition::Flux`) : le titre de l'étape (18 pt,
`garde::TITRE_PT`), sa mention (date et lieu, écrite une fois) et son récit, empilés (`empiler`).
Une étape sans photo posable (aucune, ou aucune que `compose` prenne) n'est qu'un texte : elle
attend la suivante, et les textes courts se partagent une page ; le chapitre reste une étape dans
le modèle, seule la mise en page regroupe (`Placement::Groupee`, `Bilan::etapes_groupees`).
**Aucune planche de texte n'a une page blanche, sauf la dernière du livre** : une page finie
attend, la planche s'écrit à deux faces (deux pages de texte, ou un texte à gauche et les
premières photos de l'étape à droite). À l'ouverture d'une étape aux photos, un texte d'au plus
une demi-page (`lignes_pour_etre_court`) est en tête de la page de gauche, photos dessous sur
les deux pages (`Composer::ouverture_avec_texte`, `TexteOuvert::Tete`, gabarit généré
`g_<grille>_<grille>_t<mm>` : `Spec::en_tete`) ; sinon il prend la page de gauche et les photos
sont à droite (`g_v_<grille>`). Les cases sont petites (960 px ne tiennent à 250 ppi que sous dix
centimètres de large). Un récit plus long qu'une page court sur la seconde ; au-delà de deux
pages le bloc dépasse et le bilan nomme l'étape. La mention est celle de l'étape (`jiff`, fuseau
de l'étape, `legende::mentions_du_voyage`, sans le lieu que le nom de l'étape dit déjà ; le livre s'ouvre sur une planche blanche même quand la première planche est du texte) ; « date + lieu » n'est que le défaut de la
**première** composition (`BuildOptions::legendes_de_voyage_par_defaut`, faux en recomposition :
« Rien » reste Rien). Une planche épinglée se replace par l'ordre du voyage, et une étape dont une
planche gardée porte déjà le titre ne refait ni titre ni page de récit. Le linter ne compte pas
une page de texte d'un voyage dans `chapitre_orphelin`.

**La météo et les chiffres (P-s6).** *Météo* : `Legendes::meteo` (additif, faux et absent
par défaut ; vrai dans `legendes_par_defaut`, donc à la première composition d'un voyage),
ajoutée par `voyage::composition::mention` **au bout** du patron d'avant (« Lieu, date · 31 °C,
pluie » : le patron existant garde sa forme, « lieu, date »). `texte_meteo` : température
arrondie en °C, condition par `Langue::condition_meteo`, **table fermée** (`rain`,
`partly-cloudy-day`, `clear-day` sont celles du voyage réel ; plus `clear-night`, `partly-cloudy-night`,
`cloudy`, `thunderstorm`, `snow`, `sleet`, `hail`, `fog`, `wind`) ; inconnue, la température seule
reste ; rien, rien. Elle suit la mention : dans le bloc de titre d'une ouverture quand il y en a
un (tout le voyage réel), sinon sous la première photo ; « Rien » reste Rien. *Chiffres* :
`Album::chiffres` (additif) et `voyage::chiffres` : une planche `texte` posée **avant le
colophon** (qui reste la dernière), reconnue à son titre (`est_la_page`), reposée par la
composition (`BuildOptions::chiffres`, portée par `recomposer`). Étapes et jours : ceux des
étapes dans leur fuseau ; **pays recomptés** sur les codes des étapes (`00` exclu, jamais le compteur
de la source) ; **distance : le `total_km` de la source** (73 451 km sur le réel : le trajet
mesuré), sinon la somme haversine des étapes, écrite « au moins » (60 728 km sur le réel, un
plancher) ; températures min et max. CLI : `--chiffres` à la composition,
`--page-chiffres oui|non` sur l'album de `--out` (`chiffres::regler`), `--meteo` avec
`--legendes`. Pas de pictos (V2). Les deux cases sont dans l'app depuis P-s3 (ci-dessous).

**L'import Polarsteps est en pause (17/11, décision d'Alexis)** : les photos du lien plafonnent à
960 × 1280. `voyageOffert()` exige en plus `VITE_BOOKLIBRE_VOYAGE=1` à la construction, donc le bouton
n'existe dans aucune release ; les commandes Rust, le moteur et la CLI restent, et un album de voyage
déjà importé s'ouvre comme avant. Ne pas coder plus loin sans que la pause soit levée.

**L'écran d'import (P-s3, `voyage.ts`, `VoyageImport.tsx`).** Accueil → « Importer un voyage
Polarsteps » (texte, « non affilié », FR/EN), **hors édition App Store** : le bouton
(`voyageOffert()` = Tauri et pas `saveurMas()`), les commandes `voyage_analyser` et
`voyage_importer` (`#[cfg(not(feature = "mas"))]`, y compris dans `generate_handler!`) et
l'appel au lecteur n'existent pas là ; `mas.sh prouver` refuse `api.polarsteps.com` dans le
binaire. `voyage_analyser` valide l'adresse **sans réseau** (`analyser_url`) et propose le
dossier `~/Pictures/Booklibre/Voyage <id>` (même patron que la photothèque, validé par
`dossier_d_import_valide`, pas de sélecteur). `voyage_importer` : progression par l'événement
`voyage:progres` (faites, total), **annulation par `cancel_build`** (le bouton Annuler des autres
imports), erreur sérialisée `{genre, detail}` (`Erreur::genre()` : `url`, `prive`, `format`,
`reseau`, `indisponible`, `disque_plein`, `disque`, `trop_gros`, `photo`, `statut`, `annule`)
que `voyage.ts::phrasesDe` met en phrase et remède. L'écran est une machine d'états pure
(`reduire`), rendue par `VoyageImportVue` (testée sans fenêtre). **Nouvelle tentative** dans
`lien.rs::Demandeur::prendre` : `ESSAIS` = 3, attente `Reglages::attente` doublée (2 s, 4 s),
sur erreur de transport, 5xx et 429 seulement ; `importer_annulable` lit l'annulation avant
chaque requête et la reprise ne redemande aucune photo déjà là. Au retour, l'écran enchaîne sur
`createAlbum` (carré 21, légendes de voyage par défaut) puis le **bilan** (`BilanView`,
`lignesBilanVoyage`) : vidéos ignorées (rapport d'import), émojis non imprimés, récits
débordants, étapes groupées (`BuildBilan::voyage`). **Une seule ligne de définition** : celle de la
réserve (`trop_petites`), à laquelle un voyage importé par lien ajoute « le lien ne donne que des
vignettes : l'export de vos données Polarsteps ou vos photos d'origine » ; le repère de 2 126 px
(`photos_sous_seuil`) n'est pas un ppi et n'est plus dit à l'écran. Les étapes sans photo posée ne
sont pas un défaut : une phrase, seulement pour celles dont les photos étaient trop petites.
« Toutes les photos du dossier sont dans l'album » exige `toutesDansLAlbum` (rien écarté ni en
réserve). **Commander se grise au-delà de la limite du relais** (décision d'Alexis, 15/11) : la limite est
`tarifs::PAGES_MAX`, ajoutée à `Tarifs` à la sérialisation (`pages_max`, jamais lue dans le JSON du
Worker) et lue par `useLimitePages()` ; aucune constante côté TS. Le compte est celui des pages
intérieures (`pagesDuLivre`, `fiche.pages_interieur`), `pagesInvendables(pages, max)` ferme à
`max + 1`. Trois endroits : le bouton de la barre (`BoutonCommander`, `aria-describedby`), « Faire
imprimer » (`EnvoiPage`) et « Commander » (`CommandeView`), plus la raison dans le pied
(`LignePrix`). **Limite : la table ne se lit qu'avec le choix « Par Booklibre »** ; sans elle rien ne
se grise et `phraseErreur(e, pages, max)` traduit le refus `relais : pages (400)` en filet. L'export
du PDF n'a aucune limite. `OpenedAlbum::voyage` (un `voyage.json` lisible à côté des photos) montre, dans
Planche → Dates et lieux, « Météo de l'étape » (grisée sans mention) et « Le voyage en chiffres »
(`voyage_chiffres` = `chiffres::regler`, un pas d'annulation). Le guide du zip tient en un
paragraphe : le lecteur du zip n'est pas codé.

**Remplacer les vignettes par les originaux (P-s8, `voyage::originaux`).** La personne désigne
un dossier de ses originaux (bilan de l'import, ou Planche → Dates et lieux d'un album de voyage ;
`VoyageOriginaux.tsx`, `voyage-originaux.ts`, commandes `originaux_etat|remplacer|retablir`, **dans
l'édition App Store aussi** : aucune adresse réseau, le dossier se lit seulement). **Une vignette n'a
aucune date de prise de vue** (la source retire l'EXIF, 0 sur 1 546) : seule son étape en a une. L'heure
**borne** donc le choix (fenêtre de l'étape, début − 6 h à max(fin, début + 24 h) + 6 h ; l'EXIF est une
heure locale sans fuseau, lue dans le fuseau de l'étape, ou dans `OffsetTimeOriginal` quand il existe :
`instant_de`), et **l'image tranche** : luminance 24 × 24 centrée-réduite, écart quadratique, ratio
d'aspect à 2,5 %. Sûr = un candidat sous `SEUIL_HEURE` (0,12) avec `MARGE_HEURE` (0,10) sur le suivant ;
sinon tout le dossier concourt, plus sévère (`SEUIL_IMAGE` 0,08, `MARGE_IMAGE` 0,15) : une photo posée
dans une autre étape que sa prise de vue passe par là. Mesures et justification des seuils :
`docs/mesures/2026-11-15-les-originaux.json` (vrais appariés ≤ 0,019, meilleur faux candidat ≥ 0,175,
rafale 0,006). Refus nommés (`Raison`) : `sans_original`, `ambigu` (une rafale), `conflit` (deux
vignettes, un original), `pas_plus_grand`, `format` (original sûr mais RAW), `illisible`.
**Le remplacement garde le nom** : `e001-p01-….jpg` reçoit les octets de l'original, donc
`album.json`, la curation, les réglages et `voyage.json` ne changent pas d'une lettre (mesuré : même
empreinte avant et après), et aucune photo ne change de planche. Un original **JPEG** est copié à
l'octet. Un original **HEIC ou PNG** (un dossier d'iPhone est presque tout HEIC) est **réécrit en JPEG sous
le nom de la vignette** (`ecrire_jpeg`) : décodé par `heic::open` (décodeur système, jamais une crate),
redressé par son EXIF (les pixels sont droits, aucun tag d'orientation), PNG transparent posé sur du blanc,
JPEG à `QUALITE_JPEG` (95), avec un segment EXIF minimal (`DateTimeOriginal` et `OffsetTimeOriginal`, ce
que `meta::read` relit). **Aucun profil ICC n'est écrit, et c'est juste** : `heic::open` dessine en sRGB
nommé (`Espace::Srgb`), la plate-forme convertit en chemin, donc ce JPEG sans profil est bien du sRGB ; l'import Photos
ne ré-encode rien (copie d'octets), il n'y avait pas de réglage à reprendre. `originaux.json` garde le
chemin de l'original réel (`.heic`). Hors macOS, sans décodeur HEIC, le scan écarte le HEIC : il est
compté (`Rapport::heic_illisibles`) et le bilan dit « HEIC non lisible sur ce système ». Un RAW sûr est
nommé (`format`), jamais réécrit. **Le bilan de l'import** (`BilanView`) retire de « N photos trop
petites… restées dans la réserve » celles qui ont maintenant leur original (`petitesRestantes`, cumul
`Etat.revenues`), pour ne jamais contredire la ligne « ont maintenant leur original » ; le nom du bouton est
entre guillemets, « Recomposer l'album ».
Rien n'est effacé : la vignette part dans `<dossier>-vignettes` (voisin du dossier, hors du balayage de
`scan.rs`), `originaux.json` (à côté de `voyage.json`) dit qui est devenu quoi, d'où, à quelle distance ;
`retablir` rend tout (`--originaux-retablir`). `thumbs.json` et le cache de l'album sont refaits pour les
photos changées (sinon l'éditeur montrerait la vignette). **La recomposition n'est jamais faite
d'office** : elle redistribue les planches non retouchées. Sur le cas fabriqué, 297 photos de la réserve
ont leur original, et recomposer fait passer l'album de 153 à 450 photos placées ; le bilan le dit
(`Rapport::revenues_possibles`, curation `definition` ou `hors_budget`), la personne tranche. CLI :
`--originaux <DOSSIER> --originaux-voyage <VOYAGE> [--originaux-album <ALBUM>]`. Banc hors dépôt :
`BOOKLIBRE_ORIGINAUX_CAS=<cas> cargo test -p booklibre-core --release banc_du_cas -- --ignored --nocapture`.
**Non vérifié sur un vrai voyage** : les originaux du voyage réel n'existent pas. Cas fabriqué avec la
moitié des originaux en HEIC (`sips`) : mêmes 469 appariés, 0 faux, que tout en JPEG.
