import { useCallback, useEffect, useRef, useState } from "react";
import { flushSync } from "react-dom";
import {
  AlbumPhotos,
  Etat as EtatPhotos,
  RapportImport,
  cleDeLetat,
  demanderAcces,
  dossierPropose,
  etatBibliotheque,
  importerAlbum,
  tenterImport,
} from "./bibliotheque";
import {
  BuildBilan,
  buildAlbum,
  checkUpdate,
  chooseVariante,
  VarianteResume,
  cancelBuild,
  cancelExport,
  confirmDialog,
  quitApp,
  surFermeture,
  exportPdf,
  preparerPourCommande,
  Preparation,
  fetchCuration,
  FormatPreset,
  inTauri,
  chargeGeometrieFormat,
  albumExistant,
  policeAbsents,
  legendeProposee,
  listDensities,
  listFormats,
  formatsImprimables,
  survolDossier,
  Survol,
  chargeOrnements,
  chargeStickers,
  chargeThemes,
  listPrinters,
  compositionAttendre,
  onBuildProgress,
  colophonSpread,
  gardeSpread,
  openAlbum as openAlbumAt,
  originSpread,
  pickAlbumFolder,
  pickPhotosFolder,
  Printer,
  gabaritsCompatibles,
  recomposeAlbum,
  basculeAlbum,
  BasculeBilan,
  choisirPolice,
  themeFaces,
  reparerPolice,
  policeEtat,
  PoliceEtat,
  policeObjetOctets,
  policeOctets,
  polices_installees,
  PoliceOfferte,

  renderCoverPreview,
  renderPdf,
  revoirDossier,
  saveAlbum,
  fermerAlbum,
  ecrireAlbum,
  albumOuverture,
  datesFiables,
  mentionsPhotos,
  rechargerCartes,
  carteInfos,
} from "./bridge";
import { cleReglages, cleSource, type InfosCarte, type ReglagesCarte } from "./carte";
import { annulationTapee } from "./annulation";
import { creerEcrivain } from "./autosave";
import { BandeauIA } from "./BandeauIA";
import { usePontIA } from "./usePontIA";
import { PROFIL_ENVOI, PROFIL_LIBRE, exportSeul, ouvertureDuFeuilletage } from "./envoi";
import {
  Album,
  Discard,
  Legendes,
  Objet,
  OpenedAlbum,
  Rect,
  Slot,
  Spread,
  spreadGeometry,
  templateCapacity,
  TITRE_MAX,
} from "./album";
import { casesDe } from "./cadre";
import { adopterGeometrie } from "./geometrie";
import { coteDe, gaucheCollee, horsMarge, pageDePose, recouvre } from "./scene";
import { lire, pressePapierActif, serialiser } from "./pressePapier";
import { poserReglages } from "./reglages";
import { MiniThumb } from "./MiniThumb";
import {
  changeTemplate,
  duplicateObjet,
  duplicateSpread,
  gardesDePose,
  insertSpread,
  moveBlocker,
  movePhoto,
  moveSpread,
  nudgeObjet,
  pasteObjet,
  photoEnPageUne,
  placePhoto,
  removePhoto,
  removeSpread,
  renameAlbum,
  setColophon,
  hasColophon,
  setGarde,
  hasGarde,
  rescuePhoto,
  restoreSpread,
  setCover,
  setFond,
  setFondDePage,
  setFondDeToutesLesPages,
  setReglage,
  setSlotCaption,
  daterLegendes,
  dedaterLegendes,
  setSlotCadre,
  setSlotVoile,
  setSlotCrop,
  setObjet as setObjetEdit,
  setObjetTexte,
  removeObjet,
  addBlocker,
  addObjet,
  addOrnement,
  addSticker,
  addCarte,
  pageDeCarte,
  placeDeCarte,
  setCarteDe,
  addPhoto,
  setSpreadCaption,
  setSpreadText,
  setStyleLegendes,
  spreadOf,
  swapPhotos,
  templateChoices,
  toggleLock,
  triEntries,
  TriEntry,
} from "./edits";
import { BilanView } from "./BilanView";
import { SpreadView } from "./SpreadView";
import { DecorPanel } from "./DecorPicker";
import { FondAuPointeur } from "./FondAuPointeur";
import { cotesOfferts } from "./fondPage";
import { PanneauAuPointeur } from "./PanneauAuPointeur";
import { rapport as rapportSticker } from "./sticker";
import { PACK_INTERNE, rapport } from "./ornement";
import { MenuContextuel } from "./MenuContextuel";
import { Cible, EntreeId, entreesPour } from "./contextuel";
import { ChoixReserve } from "./ChoixReserve";
import {
  appliquerRemplissage,
  messageRemplissage,
  ModeChoix,
  pleineAvant,
  poser as poserCandidate,
  poserApres,
} from "./reserve";
import { Remplissage, remplirCasesVides, Reserve, reserveClassee, revelerPhoto } from "./bridge";
import { FichePhoto } from "./FichePhoto";
import { choixOfferts, faceFor, cleDeForme, formeDe, styleCarnetDe } from "./gabarit";
import { RevueView, TriView } from "./TriView";
import { Drawer } from "./Drawer";
import { PlanchesView } from "./PlanchesView";
import { ditSuppression } from "./planches";
import { CoverView } from "./CoverView";
import { EnvoiView } from "./EnvoiView";
import { type LienApercu, avecApercuPartout } from "./apercu";
import { langue, t, useLangue } from "./i18n";
import { etatRacine, refusRevoir } from "./racine";
import { jusquAuRendu } from "./mesure";
import VisionneuseFormat from "./VisionneuseFormat";
import { FormatCard } from "./FormatCard";
import { couvertureProposee, estimerLivre, formatsOfferts } from "./nouvelAlbum";
import { RaccourcisView } from "./Raccourcis";
import { BasculeView } from "./BasculeView";
import { PoliceView } from "./PoliceView";
import { RecomposerView } from "./RecomposerView";
import { choixDeRecomposition, formatsDeRecomposition, planchesGardees } from "./recomposer";
import { chargerFace, chargerFacesObjet, oublierFacesObjet, setAbsents } from "./font";
import { nomLisible } from "./police";
import { useVeille } from "./maj";


import { SignalerView } from "./SignalerView";
import { SignalKind } from "./signaler";
import { Chevron, CoverGlyph, IcoAnnuler, IcoPanneau, IcoRetablir, MarqueBooklibre } from "./icons";
import { Lateral } from "./Lateral";
import { IaView } from "./IaView";
import { demarrerEcouteIa, iaOfferte } from "./ia";
import { Proprietes } from "./Proprietes";
import { Chapitre, chapitreDe, chapitres } from "./chapitres";
import { useRelais } from "./CommandeView";
import { installMenu, MenuActions, RecentAlbum } from "./menu";
import { fault, type Fault } from "./faute";
import { readRecents, pushRecent, forgetRecent, albumId } from "./recents";
import { StockageView } from "./StockageView";
import { SynchroView } from "./SynchroView";
import { AProposView } from "./AProposView";
import { PrefsView } from "./PrefsView";
import { LegendesView } from "./LegendesView";
import { type Demande, plancheAOuvrir, poserOuverture } from "./ouverture";
import { OuvertureView } from "./OuvertureView";
import { VoyageImport } from "./VoyageImport";
import { RapportVoyage, reglerChiffres, voyageOffert } from "./voyage";
import { avecMentions, bilanMentions, cleDe, poserMentions, TableMentions } from "./mentions";
import { carnetAVenir, changerDeTheme, densiteChange, themeDe, type Theme } from "./theme";
import { ApercuThemeCreation } from "./ApercuTheme";
import { BoutonTheme, nomDuTheme, ThemeChoix } from "./ThemeChoix";
import { useThemes } from "./useThemes";
import { ExportIphone } from "./ExportIphone";
import { CommanderIphone } from "./CommanderIphone";
import { relireCommande, retenirCommande } from "./commande-iphone";
import { relireExport, retenirExport } from "./export-iphone";
import { IphoneAlbum } from "./AlbumIphone";
import { IphoneAccueil, type Reprise } from "./IphoneView";
import { RetoucheView } from "./RetoucheView";
import {
  type Endroit,
  endroitValide,
  nomDuPas,
  nommerPas,
  type Pas,
  relireRetouche,
  retenirRetouche,
  surLaCouverture,
} from "./retouche";
import {
  annulationRetenue,
  issueDeReprise,
  relireChoix,
  retenirAnnulation,
  retenirChoix,
  surIphone,
} from "./iphone";
import { Liseuse } from "./LiseuseView";
import { COUVERTURE_LUE, type Lieu, relireLecture, retenirLecture } from "./liseuse";
import { buildStage } from "./progression";
import { ApercuFidele } from "./pdfview";
import { forgetPdfs } from "./raster";
import { Tourneur } from "./Feuilletage";
import { chargerReleve } from "./photos";
import { LegendeQualite } from "./LegendeQualite";
import type { Finition } from "./commande";
import { demoRefus, premierCoupDOeil, prioriserVignettes, texteDemo } from "./demo";
import { loadThumb, resetThumbs } from "./thumbs";
import "./styles.css";

/** Sous cette largeur de fenêtre, la barre latérale se replie d'elle-même. */
const LARGEUR_LATERALE = 1180;

/** Full album snapshots: a 50-spread album is a few tens of kilobytes. */
type History = { album: Album; past: Album[]; future: Album[] };
const HISTORY_CAP = 50;

/** The banner a Fault renders as: the sentence, the detail folded away. */
function FaultBlock({
  fault,
  onDismiss,
}: {
  fault: Fault;
  onDismiss?: () => void;
}) {
  return (
    <div className="warn fault">
      <p className="fault-quoi">
        {fault.quoi}
        {onDismiss && (
          <button className="link" onClick={onDismiss}>
            {t("commun.fermer")}
          </button>
        )}
      </p>
      {fault.detail !== fault.quoi && (
        <details className="fault-detail">
          <summary>{t("erreur.detail")}</summary>
          <pre>{fault.detail}</pre>
        </details>
      )}
    </div>
  );
}

type View = "livre" | "tri" | "planches" | "envoi" | "ia";

/** In the book view, index -1 is the cover. */
const COVER = -1;

/** Un champ de saisie garde son copier-coller et ses touches : l'objet
 *  choisi ne les lui prend jamais. */
function estChamp(cible: EventTarget | null): boolean {
  return (
    cible instanceof HTMLElement &&
    (/^(INPUT|TEXTAREA)$/.test(cible.tagName) || cible.isContentEditable)
  );
}

/**
 * Combien de cases de la planche `at` tombent sur la page collée dans la
 * couverture (1.1-d). Une photo ajoutée qui en pose une de plus se refuse :
 * le gabarit qui grandit la mettrait là où rien ne s'imprime.
 */
function casesCollees(album: Album, at: number, reliure: { pages_simples: boolean } | undefined) {
  const s = album.spreads[at];
  if (!s?.slots.length) return 0;
  const g = spreadGeometry(album);
  return casesDe(s, g).filter((r) =>
    gaucheCollee(at, reliure, r.x + r.w / 2, g),
  ).length;
}

export default function App() {
  const [opened, setOpened] = useState<OpenedAlbum | null>(null);
  const [hist, setHist] = useState<History | null>(null);
  const [savedAlbum, setSavedAlbum] = useState<Album | null>(null);
  /** La raison du dernier échec d'écriture automatique, tant que rien n'a
   *  réussi depuis : la ligne d'état la tient, en rouge, sans délai. */
  const [echecEcriture, setEchecEcriture] = useState<string | null>(null);
  /** L'écriture automatique (1.1-b) : une seconde après la dernière
   *  modification, une écriture à la fois, jamais d'élagage. */
  const [ecrivain] = useState(() =>
    creerEcrivain<Album>(ecrireAlbum, {
      delai: 1000,
      ecrit: (a) => {
        setSavedAlbum(a);
        setEchecEcriture(null);
      },
      echec: (e) => setEchecEcriture(String(e)),
    }),
  );
  const [index, setIndex] = useState(0);
  const [selected, setSelected] = useState<number | null>(null);
  /** L'objet libre choisi. Un second état à côté de `selected`, et non une
   *  union tagguée : une case choisie ouvre l'éditeur de recadrage, un objet
   *  choisi ouvre celui de transformation — deux choses différentes, et les
   *  fondre churnerait trente sites d'appel pour ne rien gagner. */
  const [objet, setObjet] = useState<number | null>(null);
  /** Le menu contextuel ouvert, un seul à la fois : sa cible et le pointeur. */
  const [menu, setMenu] = useState<{ cible: Cible; point: { x: number; y: number } } | null>(
    null,
  );
  /** « Changer de mise en page… » depuis la table : le sélecteur s'ouvre
   *  une fois le livre monté. */
  const [gabaritAOuvrir, setGabaritAOuvrir] = useState(false);
  /** Le choix d'une photo de la réserve, et la réserve classée pour lui
   *  (`null` tant que le moteur classe). */
  const [choix, setChoix] = useState<{
    mode: ModeChoix;
    at: number;
    point: { x: number; y: number };
  } | null>(null);
  const [reserve, setReserve] = useState<Reserve | null>(null);
  /** La grille du décor (stickers et ornements) ouverte depuis le menu d'une page. */
  const [decorAu, setDecorAu] = useState<{
    cible: Extract<Cible, { type: "page" }>;
    point: { x: number; y: number };
  } | null>(null);
  /** La palette du fond de la page cliquée, ouverte depuis le menu d'une page. */
  const [fondAu, setFondAu] = useState<{
    cible: Extract<Cible, { type: "page" }>;
    point: { x: number; y: number };
  } | null>(null);
  /** La photo que le menu vient de demander à copier : `presse.copier` la
   *  sérialise quand `execCommand("copy")` fait partir l'événement. */
  const photoACopier = useRef<Slot | null>(null);
  const [error, setError] = useState<Fault | null>(null);
  const [status, setStatus] = useState<string | null>(null);
  const [building, setBuilding] = useState<string[] | null>(null);
  // The end-of-build report; the book opens behind it, it dismisses once.
  const [bilan, setBilan] = useState<BuildBilan | null>(null);
  /** La planche que montre la page de l'album sur iPhone (-1 : la couverture).
   *  La liseuse et la retouche y ramènent. */
  const enMain = useRef({ dir: "", planche: COUVERTURE_LUE.planche });
  /** Le feuilletage de l'iPhone, ou rien. `cle` attend que les PDF soient rendus. */
  const [lecture, setLecture] = useState<{
    depart: Lieu;
    cle: number | null;
    couverture: boolean;
  } | null>(null);
  /** La retouche de l'iPhone, ou rien. `depuis` : la page de la liseuse d'où
   *  l'on vient, `null` pour la fiche de l'album. */
  const [retouche, setRetouche] = useState<{ endroit: Endroit; depuis: Lieu | null } | null>(null);
  const retoucheAReprendre = useRef(surIphone ? relireRetouche() : null);
  /** L'écran d'export de l'iPhone, sous le feuilletage qu'il ouvre. */
  const [exportIphone, setExportIphone] = useState(false);
  /** Son écran Commander, de même. */
  const [commandeIphone, setCommandeIphone] = useState(false);
  /** Ce qu'une page rechargée par iOS lisait, jusqu'à ce que ce soit rouvert. */
  const aReprendre = useRef(surIphone && !relireChoix() ? relireLecture() : null);
  const reprisePartie = useRef(false);
  const [reouvre, setReouvre] = useState(() => aReprendre.current !== null);
  // Le rapport de l'import d'un voyage, tant que le bilan de sa composition
  // est à l'écran (P-s3). Il ne vaut que pour le dossier qu'il a écrit.
  const [voyageImporte, setVoyageImporte] = useState<RapportVoyage | null>(null);
  const voyageImporteRef = useRef<RapportVoyage | null>(null);
  // The proposals composed beside the album, and which one is on screen.
  // Both die with the report screen: past it there is one album.
  const [variantes, setVariantes] = useState<VarianteResume[]>([]);
  const [variante, setVariante] = useState<string | null>(null);
  // Index into the sorting view's entries while the keyboard review is up.
  const [revue, setRevue] = useState<number | null>(null);
  const [busyTitle, setBusyTitle] = useState<string | null>(null);
  const [rendering, setRendering] = useState(false);
  // A print PDF left the machine for this album: the Envoi screen then
  // offers the verdict form (the two questions of the launch protocol).
  const [exporte, setExporte] = useState(false);
  // What the last « Préparer » wrote and what the check read on its files
  // said. Dies with the album it judged, like the verdict offer above.
  const [view, setView] = useState<View>("livre");
  // Les gestes de l'IA s'écoutent toute la séance, onglet IA ouvert ou non.
  useEffect(demarrerEcouteIa, []);

  // Une grille ouverte depuis le menu vise un album, une planche et un point :
  // elle ne survit ni à un changement d'album (même indice et même vue, point de
  // l'ancien), ni de planche, ni de vue.
  useEffect(() => {
    setDecorAu(null);
    setFondAu(null);
  }, [index, view, opened?.dir]);
  // La barre latérale : tant que personne n'a tranché (⌘\), elle suit la
  // largeur de la fenêtre et se replie d'elle-même sous le seuil, où la
  // planche n'aurait plus que la moitié de la place.
  const [lateralVoulu, setLateralVoulu] = useState<boolean | null>(null);
  const [large, setLarge] = useState(() => window.innerWidth >= LARGEUR_LATERALE);
  useEffect(() => {
    const suivre = () => setLarge(window.innerWidth >= LARGEUR_LATERALE);
    window.addEventListener("resize", suivre);
    return () => window.removeEventListener("resize", suivre);
  }, []);
  const lateral = lateralVoulu ?? large;
  // Commander n'est offert que si un relais est compilé : la release publique
  // ne l'annonce nulle part (la sonde est la même qu'Envoi).
  const { relais } = useRelais();
  useEffect(() => {
    if (!gabaritAOuvrir || view !== "livre") return;
    setGabaritAOuvrir(false);
    fire("menu", "gabarit");
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [gabaritAOuvrir, view]);
  const [curation, setCuration] = useState<Discard[]>([]);
  const [triSelected, setTriSelected] = useState<string | null>(null);
  const [drawerOpen, setDrawerOpen] = useState(false);
  const [overflow, setOverflow] = useState<string | null>(null);
  // The supplier the destination screen reads. One per session:
  // the album carries no printer, the file it produces does.
  const [profilChoisi, setProfil] = useState(PROFIL_ENVOI);
  // Loaded once and shared: the cover editor draws its sheet for the same
  // supplier the destination screen preflights against.
  const [printers, setPrinters] = useState<Printer[] | null>(null);
  // The caption proposed for the spread on screen, when its field is empty:
  // grey in place, Tab accepts, any other gesture ignores it. Never saved
  // by itself, never fetched twice for the same spread.
  const [proposition, setProposition] = useState<string | null>(null);
  // The keyboard cheat-sheet overlay (⌘/, menu Aide).
  const [shortcuts, setShortcuts] = useState(false);
  /** La fiche d'une photo ouverte (chantier F) : son src, et sa case sur la
   *  planche affichée quand elle en a une, pour le ppi. */
  const [fiche, setFiche] = useState<{ src: string; cell: number | null } | null>(null);
  // Le panneau de ce dont le livre est fait, une seule place pour trois
  // faces qui s'excluent : Recomposer (format et rythme, puis le moteur
  // recompose), le changement de format sans recomposer où son lien mène, et
  // la Police. Un seul état, donc jamais deux de ces panneaux à la fois, et
  // le compte des panneaux exclusifs n'a pas bougé (C3).
  //
  // Le changement de format ne détient rien : le moteur rend un album et un
  // bilan, l'aperçu se lit, et l'appliquer passe par `apply` — donc par
  // l'historique, donc par ⌘Z, et l'écriture automatique l'emporte ensuite.
  const themesDuMoteur = useThemes();
  /** « Thème et police » ouvert depuis les légendes. */
  const [surLegendes, setSurLegendes] = useState(false);
  const [bascule, setBascule] = useState<"recomposer" | "format" | "police" | false>(false);
  // Les formats que Booklibre fait imprimer, pour Recomposer : la liste de
  // l'écran de création, lue une fois.
  const [imprimables, setImprimables] = useState<string[] | null>(null);
  const [basculeFormats, setBasculeFormats] = useState<FormatPreset[]>([]);
  const [basculeChoisi, setBasculeChoisi] = useState<string | null>(null);
  const [basculeApercu, setBasculeApercu] = useState<{
    album: Album;
    bilan: BasculeBilan;
  } | null>(null);
  const [basculeEnCours, setBasculeEnCours] = useState(false);
  // La police de l'album, dans le même panneau : le format et la police sont
  // les deux propriétés qui changent tout sans rien recomposer. La liste est
  // chargée une seule fois, comme celle des formats — 787 faces sur un Mac
  // de série, et le filtre est ce qui rend ça praticable.
  const [polices, setPolices] = useState<PoliceOfferte[]>([]);
  const [policeFiltre, setPoliceFiltre] = useState("");
  const [policeInfo, setPoliceInfo] = useState<PoliceEtat | null>(null);

  // The report panel (Aide → Signaler), one of the three issue variants.
  const [signaler, setSignaler] = useState<SignalKind | null>(null);
  // The storage panel (Fichier → Stockage…): what the app wrote on the disk.
  const [stockage, setStockage] = useState(false);
  // La synchronisation (Fichier → Synchronisation…).
  const [synchro, setSynchro] = useState(false);
  // The faithful preview: the book view reads the PDF instead of drawing it.
  // `pdfCle` counts re-renders, so pdf.js drops a document it has parsed.
  const [fidele, setFidele] = useState(false);
  // Le rendu de la couverture a abouti à la dernière entrée dans la
  // visionneuse : le livre fermé peut porter l'avant du PDF, et s'ouvrir.
  const [couvertureRendue, setCouvertureRendue] = useState(false);
  // La préparation qui tourne, page par page : la barre de « Votre livre ».
  const [progresExport, setProgresExport] = useState<{ done: number; total: number } | null>(null);
  // À propos : version, licence, et les trois actifs sous licence tierce.
  const [apropos, setApropos] = useState(false);
  // Préférences (⌘,) : la langue, et une note sur l'apparence.
  const [prefs, setPrefs] = useState(false);
  // Planche → « Dates et lieux sous les photos… » (1.2-b), et la lecture des
  // photos qui précède un choix. La table du moteur vit dans une ref : toute
  // édition la repose (`apply`), donc une photo qui entre prend ses mots.
  const [legendesOuvert, setLegendesOuvert] = useState(false);
  /** La fenêtre « Page d'ouverture », sur cette planche. */
  const [ouvertureAu, setOuvertureAu] = useState<number | null>(null);
  const [lectureMentions, setLectureMentions] = useState(false);
  const tableMentions = useRef<TableMentions | null>(null);
  // Une mise à jour disponible, quand il y en a une. Jamais téléchargée
  // toute seule : le bandeau attend un clic, et se referme sans en attendre.
  const [maj, setMaj] = useState<Awaited<ReturnType<typeof checkUpdate>>>(null);
  const [majEnCours, setMajEnCours] = useState(false);
  // Est-ce qu'on regarde. Réglage, donc il survit à la fermeture.
  const veilleMaj = useVeille();
  const [pdfCle, setPdfCle] = useState(0);
  // La feuille de l'aperçu fidèle, quand il y en a une à l'écran. Le clavier
  // lui propose le tour avant de changer la planche sèchement : le geste n'est
  // jamais le seul chemin, et les deux chemins doivent donner le même livre.
  const feuilletage = useRef<Tourneur | null>(null);
  // The recent-albums list: welcome screen and Fichier menu read it.
  const [recents, setRecents] = useState<RecentAlbum[]>(readRecents);

  useEffect(() => {
    listPrinters().then(setPrinters, () => setPrinters([]));
    listFormats().then(setBasculeFormats, () => {});
  }, []);

  // Le pack d'ornements, une fois. Il est compilé dans le moteur, donc il ne
  // change pas sous la fenêtre, et rien n'attend après lui : un pack absent
  // laisse un album entier lisible.
  useEffect(() => {
    void chargeOrnements();
    void chargeStickers();
    void chargeThemes();
  }, []);

  // Une seule interrogation, au lancement, en arrière-plan, et seulement si
  // la veille est allumée : c'est la seule chose qui sorte de la machine, et
  // elle se coupe dans les Préférences. Hors ligne, feed injoignable,
  // signature refusée : tout cela rend null, et l'app ne dit rien. Une app
  // qui ne joint pas GitHub est une app qui marche.
  //
  // L'effet suit le réglage plutôt que le seul montage : rallumer la veille
  // regarde tout de suite au lieu d'attendre le prochain lancement. Un
  // réglage qui ne se voit pas agir est un réglage dont personne ne croit
  // qu'il agit.
  useEffect(() => {
    if (veilleMaj === "jamais") return;
    checkUpdate().then(setMaj, () => {});
  }, [veilleMaj]);

  // Le bandeau suit la veille, à une exception près : une installation que
  // quelqu'un a demandée d'un clic va jusqu'au bout, et continue de le dire.
  // Couper la veille arrête de regarder, ça n'annule pas ce qui est lancé.
  // La version trouvée, elle, reste en mémoire : rallumer la veille la
  // remontre sans attendre la réponse d'une seconde question.
  const bandeauMaj = veilleMaj === "au-lancement" || majEnCours;

  const album = hist?.album ?? null;
  const total = album?.spreads.length ?? 0;
  const dirty = album !== null && album !== savedAlbum;

  // Les cartes de l'album à l'écran (C-s4) : une carte posée, réglée,
  // agrandie ou annulée se redessine tout de suite, sans attendre l'écriture
  // automatique. La clé ne porte que ce qui change un dessin.
  const [carteVersion, setCarteVersion] = useState(0);
  const cleDesCartes = album
    ? JSON.stringify(
        album.spreads.flatMap((s) =>
          (s.objets ?? []).flatMap((o) =>
            o.type === "carte" ? [[cleSource(o), cleReglages(o.reglages), Math.round(o.w * 10)]] : [],
          ),
        ),
      )
    : "";
  const derniereCle = useRef<string | null>(null);
  useEffect(() => {
    if (!album || derniereCle.current === cleDesCartes) return;
    const premiere = derniereCle.current === null;
    derniereCle.current = cleDesCartes;
    // À l'ouverture, `chargeGeometrie` a déjà chargé les dessins.
    if (premiere) return;
    const minuterie = window.setTimeout(() => {
      rechargerCartes(album).then((ok) => ok && setCarteVersion((v) => v + 1));
    }, 80);
    return () => window.clearTimeout(minuterie);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [cleDesCartes]);

  // Le bouton « Carte » sait d'avance s'il peut poser la carte des photos :
  // il demande au moteur quand les photos de l'album changent.
  const [ajoutCarte, setAjoutCarte] = useState<{ raison: NonNullable<InfosCarte["raison"]> | null } | undefined>();
  const clePhotos = album ? album.spreads.map((s) => s.slots.map((c) => c.src).join("|")).join("/") : "";
  useEffect(() => {
    if (!album) return;
    let vivant = true;
    const minuterie = window.setTimeout(() => {
      carteInfos(album, { source: "photos", largeur_mm: 180 }).then((i) => {
        if (vivant) setAjoutCarte(i ? { raison: i.raison ?? null } : undefined);
      });
    }, 300);
    return () => {
      vivant = false;
      window.clearTimeout(minuterie);
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [clePhotos]);

  // Chaque modification, ⌘Z compris, part sur le disque une seconde après la
  // dernière. L'album d'ouverture est `connu` : il n'est pas réécrit.
  useEffect(() => {
    if (album) ecrivain.planifier(album);
  }, [album, ecrivain]);

  // Le dump courant suit la page de l'album, pas seulement celle de son
  // ouverture. Un ⌘Z sur une bascule ramène l'ancien format sous un dump
  // qui décrit le nouveau : les rectangles se retrouvent quand même, la
  // recherche retombant sur le cache par format, mais `geometrieCourante`
  // rendrait l'autre page. Le dump est forcément déjà là — l'album affiché
  // a été dessiné une fois —, donc rien ne se charge ici, on repointe.
  // Et si le dump n'y est pas — un album dont le format a été édité à la
  // main dans le fichier —, on le charge plutôt que de laisser le prochain
  // rendu lever : la frontière d'erreur attraperait la levée, mais une
  // fenêtre qui se répare vaut mieux qu'une fenêtre qui s'explique.
  useEffect(() => {
    if (!album) return;
    if (adopterGeometrie(album.trim_mm, album.bleed_mm)) return;
    void chargeGeometrieFormat(album.trim_mm.w, album.trim_mm.h, album.bleed_mm).then(
      () => adopterGeometrie(album.trim_mm, album.bleed_mm),
      () => {},
    );
  }, [album]);

  // Les caractères de l'album que sa police ne dessine pas, tels que le
  // moteur les nomme : l'écran les dessine « ? » comme le PDF (font.ts), le
  // panneau Format et Envoi les listent. Recalculé à chaque changement de
  // l'album — une légende tapée à l'instant doit se lire comme elle
  // s'imprimera — et c'est une recherche dans une table, pas un décodage.
  const [absents, setAbsentsEtat] = useState<string[]>([]);
  useEffect(() => {
    if (!opened || !album) {
      setAbsents([]);
      setAbsentsEtat([]);
      return;
    }
    let vivant = true;
    policeAbsents(album).then(
      (liste) => {
        if (!vivant) return;
        setAbsents(liste);
        setAbsentsEtat((avant) =>
          avant.length === liste.length && avant.every((c, i) => c === liste[i]) ? avant : liste,
        );
      },
      () => {},
    );
    return () => {
      vivant = false;
    };
  }, [opened, album]);

  // The adjustments store is a reading mirror, and App is its single truth:
  // after any album change — opening, an edit, ⌘Z, a bascule, a
  // recomposition, closing — the whole table is re-posed. A component
  // writing a committed réglage into the store instead of through
  // `edits.ts` would make ⌘Z lie; this effect is what keeps that invariant
  // cheap to hold.
  useEffect(() => {
    poserReglages(album?.reglages);
  }, [album]);

  // La face de l'album atteint le navigateur, et c'est la même que celle du
  // PDF : des octets rendus par une commande, jamais un nom de police
  // installée. Elle se recharge à l'ouverture et à chaque changement de
  // choix — y compris un ⌘Z, qui remet le champ à ce qu'il était.
  //
  // Le fichier manquant ne casse rien et ne se tait pas : le moteur retombe
  // sur la face du projet, l'export réussira, et l'écran le dit ici. Un livre
  // imprimé dans une police que personne n'a choisie sans le savoir est
  // exactement ce que ce projet refuse.
  const policeFichier = album?.police?.fichier;
  // La clé du rechargement n'est pas le nom du fichier : deux faces
  // différentes s'écrivent sous le même `police.ttf`, et s'arrêter au nom
  // laisserait l'écran mesurer la face d'avant pendant que l'album nomme
  // la suivante.
  const policeCle = album?.police
    ? `${album.police.fichier}|${album.police.postscript}|${album.police.nom}`
    : "";
  useEffect(() => {
    if (!opened) return;
    let vivant = true;
    void (async () => {
      try {
        // La fiche vient peut-être de revenir (⌘Z, ⌘⇧Z d'un thème) sans que le
        // fichier ait suivi : le moteur le remet d'après sa copie, **avant** de
        // lire les octets.
        await reparerPolice(histRef.current?.album.police ?? null).catch(() => false);
        const [octets, etat] = await Promise.all([
          policeOctets(policeFichier),
          policeEtat(policeFichier),
        ]);

        if (!vivant) return;
        await chargerFace(octets);
        if (!vivant) return;
        setPoliceInfo(etat);
        if (etat.manquante) setStatus(t("police.manquante"));
      } catch {
        // Une face illisible n'empêche pas d'ouvrir l'album : la pile de
        // `font.ts` retombe sur celle du moteur, qui est celle du PDF.
      }
    })();
    return () => {
      vivant = false;
    };
    // policeFichier est lu dans l'effet, policeCle est ce qui le déclenche.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [opened, policeCle]);

  // Les faces des blocs, une par fichier `objet-*` que l'album nomme, des
  // octets que l'émetteur embarquera (`font.ts`). Un autre album les oublie
  // toutes : le même nom de fichier peut y porter une autre face. Une face
  // partie du dossier reste inconnue du navigateur, le bloc se mesure et se
  // dessine dans celle du livre, et son popover le dit.
  const dossier = opened?.dir;
  useEffect(() => {
    oublierFacesObjet();
  }, [dossier]);
  const fichiersObjet = (album?.spreads ?? [])
    .flatMap((s) => s.objets ?? [])
    .flatMap((o) => (o.type === "texte" && o.police ? [o.police.fichier] : []))
    // Les textes de la couverture portent la leur, de la même grammaire.
    .concat(
      [album?.cover?.title_police, album?.cover?.subtitle_police, album?.cover?.back_police].flatMap(
        (p) => (p ? [p.fichier] : []),
      ),
    )
    // La face des titres (T-s2) : un fichier `objet-*` comme celui d'un bloc.
    .concat(album?.police_titres ? [album.police_titres.fichier] : [])
    .concat(album?.police_legendes ? [album.police_legendes.fichier] : []);
  const fichiersCle = [...new Set(fichiersObjet)].sort().join("|");
  useEffect(() => {
    if (!opened || fichiersCle === "") return;
    void chargerFacesObjet(fichiersCle.split("|"), policeObjetOctets);
    // fichiersCle porte la liste entière.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [opened, fichiersCle]);

  // Les faces de la machine, lues au premier objet choisi si le panneau
  // Format ne l'a pas déjà fait : la famille d'un bloc se choisit dans la
  // même liste.
  const objetChoisi = objet !== null;
  useEffect(() => {
    if (objetChoisi && inTauri && polices.length === 0) {
      polices_installees().then(setPolices, () => {});
    }
  }, [objetChoisi, polices.length]);



  // Deux chronos de rendu, dev seulement (`mesure.ts`), pris avant le port en
  // Canvas pour qu'après il y ait quelque chose à comparer. Ils se ferment
  // dans un effet du parent : les effets des enfants tournent d'abord, donc la
  // planche est commitée quand celui-ci s'exécute, et le double `rAF` de
  // `jusquAuRendu` attend le pixel plutôt que la trame d'avant.
  const finPremiere = useRef<(() => void) | null>(null);
  const finPlanche = useRef<(() => void) | null>(null);
  const indexMesure = useRef<number | null>(null);
  // Comparé au rendu plutôt que dans un effet : ce qu'on veut chronométrer
  // est le travail d'affichage, pas le trajet de la frappe jusqu'à lui, et ce
  // trajet-là ne bougera pas d'un port de rendu. Le double rendu de
  // StrictMode ne relance rien, la ref ayant déjà pris la valeur.
  if (indexMesure.current !== index) {
    indexMesure.current = index;
    finPlanche.current = jusquAuRendu("planche.suivante");
  }
  useEffect(() => {
    finPremiere.current?.();
    finPremiere.current = null;
    finPlanche.current?.();
    finPlanche.current = null;
  });

  // Saving reads the freshest history through a ref: ⌘S from inside a
  // caption field blurs the field first, and the commit that blur applies
  // must be part of what lands on disk.
  const histRef = useRef<History | null>(null);
  histRef.current = hist;

  /** Écrire tout de suite, sans élagage : avant Envoi, un rendu PDF, une
   *  recomposition — tout ce qui lit le disque. Vrai quand le disque porte
   *  l'album à l'écran ; un échec se dit déjà dans la ligne d'état. */
  const ecrire = useCallback(async () => {
    const h = histRef.current;
    if (h) ecrivain.planifier(h.album);
    return ecrivain.maintenant();
  }, [ecrivain]);
  // iOS tue une app cachée sans prévenir : la dernière seconde s'écrit avant.
  // Une écriture ratée se retente, en partant comme en revenant.
  useEffect(() => {
    if (!surIphone) return;
    const cache = () => {
      if (document.hidden || ecrivain.echoue()) void ecrire();
    };
    document.addEventListener("visibilitychange", cache);
    return () => document.removeEventListener("visibilitychange", cache);
  }, [ecrivain, ecrire]);

  /** ⌘S, et la fin de la séance (fermer, ouvrir un autre album, quitter) :
   *  l'écriture puis les élagages (`save_album`), dans la file de
   *  l'écriture automatique pour ne jamais la croiser. `dire` affiche
   *  « Enregistré », ce que seul ⌘S fait. Rien d'ouvert : rien à perdre. */
  const save = useCallback(
    async (dire = true) => {
      const h = histRef.current;
      if (!h) return true;
      ecrivain.oublier();
      try {
        await ecrivain.enFile(async () => {
          await saveAlbum(h.album);
          ecrivain.connu(h.album);
        });
        setSavedAlbum(h.album);
        setEchecEcriture(null);
        if (dire) setStatus(t("etat.enregistre"));
        return true;
      } catch (e) {
        setError(fault(t("erreur.enregistrement"), e));
        return false;
      }
    },
    [ecrivain],
  );

  const adopt = useCallback((result: OpenedAlbum) => {
    finPremiere.current = jusquAuRendu("planche.premiere");
    resetThumbs();
    // Le relevé de l'album qui s'ouvre, lu une fois : celui d'avant tombe
    // ici, et aucune case ne porte d'alerte tant que le nouveau n'est pas là.
    void chargerReleve();
    setOpened(result);
    // Rien de l'album d'avant n'attend plus : il a été écrit avant d'arriver ici.
    ecrivain.oublier();
    ecrivain.connu(result.album);
    setEchecEcriture(null);
    setHist({ album: result.album, past: [], future: [] });
    setSavedAlbum(result.album);
    setIndex(import.meta.env.VITE_DEMO === "1" ? premierCoupDOeil(result.album.spreads) : 0);
    setSelected(null);
    setTriSelected(null);
    setView("livre");
    setError(null);
    setStatus(null);
    setBilan(null);
    enMain.current = { dir: "", planche: COUVERTURE_LUE.planche };
    setLecture(null);
    setRetouche(null);
    setFidele(false);
    forgetPdfs();
    // La création aboutit : la page de l'iPhone n'a plus rien à reprendre.
    if (surIphone) retenirChoix(null);
    // The browser harness's « __dev__ » album never enters the list.
    if (inTauri && result.dir) {
      setRecents(pushRecent({ dir: result.dir, title: result.album.title }));
    }
  }, [ecrivain]);

  /** Open one of the recent albums, by its remembered path. The album on
   *  screen closes its session first: written and pruned, so `adopt` can
   *  drop the undo stack without losing anything. */
  const openRecent = useCallback(
    async (dir: string): Promise<boolean> => {
      if (!(await save(false))) return false;
      try {
        const result = await openAlbumAt(dir);
        adopt(result);
        setCuration(await fetchCuration().catch(() => []));
        return true;
      } catch (e) {
        setError(
          fault(t("erreur.reouverture"), e),
        );
        return false;
      }
    },
    [adopt, save],
  );

  /** La version App Store ne lit plus le dossier de photos : la personne le
   *  rechoisit et l'album se rouvre, dans la même séance : écrit d'abord,
   *  sans élagage. */
  const revoir = useCallback(async () => {
    if (!opened) return;
    if (!(await ecrire())) return;
    try {
      const result = await revoirDossier(opened.racine);
      if (result === null) return;
      adopt(result);
      setCuration(await fetchCuration().catch(() => []));
    } catch (e) {
      setError(fault(refusRevoir(String(e)) ?? t("erreur.revoir"), e));
    }
  }, [adopt, ecrire, opened]);

  // `auto` : l'ouverture d'arrivée au harnais. La démo n'ouvre que celle-là.
  const openAlbum = useCallback(async (auto?: boolean) => {
    if (import.meta.env.VITE_DEMO === "1" && auto !== true) {
      demoRefus("album");
      return;
    }
    const picked = await pickAlbumFolder();
    if (picked === null) return;
    if (!(await save(false))) return;
    try {
      const result = await openAlbumAt(picked);
      adopt(result);
      setCuration(await fetchCuration().catch(() => []));
    } catch (e) {
      setError(fault(t("erreur.ouverture"), e));
    }
  }, [adopt, save]);

  /** Push an edited album onto the history. No-op edits stay off the stack. */
  /** Choisir une case, et lâcher l'objet libre s'il y en avait un. C'est ici
   *  qu'est tenu l'invariant : au plus un des deux choix est posé. */
  const choisirCase = useCallback((cell: number | null) => {
    setSelected(cell);
    if (cell !== null) setObjet(null);
  }, []);

  /** Et la réciproque. */
  const choisirObjet = useCallback((index: number | null) => {
    setObjet(index);
    if (index !== null) setSelected(null);
  }, []);

  const apply = useCallback((edit: (album: Album) => Album, pas?: Pas) => {
    setHist((h) => {
      if (!h) return h;
      const edite = edit(h.album);
      if (edite === h.album) return h;
      // Aucun chemin ne pose de photo sur la page 1 : la question est posée
      // ici une fois, sur l'avant et l'après, plutôt qu'à chaque geste.
      if (photoEnPageUne(h.album, edite)) {
        queueMicrotask(() => setStatus(t("page.une.refus")));
        return h;
      }
      // Chaque case porte les mots de sa photo, jamais ceux d'une autre :
      // une photo remplacée, ajoutée ou sauvée prend aussitôt les siens.
      const next = avecMentions(edite, tableMentions.current);
      if (pas) nommerPas(next, pas);
      return {
        album: next,
        past: [...h.past.slice(-(HISTORY_CAP - 1)), h.album],
        future: [],
      };
    });
  }, []);

  /** Régler une carte de cette planche, d'un pas. Rendu tout de suite : le
   *  réglage suivant part de la carte écrite, même si son panneau s'est fermé
   *  entre-temps. */
  const ecrireCarte = useCallback(
    (planche: number, carte: Objet, r: ReglagesCarte, rapport: number | undefined, pas?: Pas) => {
      const avant = histRef.current?.album;
      const place = avant ? placeDeCarte(avant, planche, carte) : null;
      if (!place) return undefined;
      flushSync(() => apply((a) => setCarteDe(a, planche, carte, r, rapport), pas));
      return histRef.current?.album.spreads[place.at]?.objets?.[place.index];
    },
    [apply],
  );

  const undo = useCallback(() => {
    setSelected(null);
    setHist((h) => {
      if (!h || h.past.length === 0) return h;
      return {
        album: h.past[h.past.length - 1],
        past: h.past.slice(0, -1),
        future: [h.album, ...h.future],
      };
    });
  }, []);

  const redo = useCallback(() => {
    setSelected(null);
    setHist((h) => {
      if (!h || h.future.length === 0) return h;
      return {
        album: h.future[0],
        past: [...h.past.slice(-(HISTORY_CAP - 1)), h.album],
        future: h.future.slice(1),
      };
    });
  }, []);

  // Le pont vers l'IA (D6) : les gestes du serveur MCP sur l'album ouvert,
  // un pas d'historique chacun (« IA : … »), annulables par ⌘Z.
  const dossierRef = useRef<string | null>(null);
  dossierRef.current = opened?.dir ?? null;
  const indexRef = useRef(index);
  indexRef.current = index;
  /** Une carte attend le moteur avant de se poser : un second clic ne compte pas. */
  const carteEnRoute = useRef(false);
  const iaActive = usePontIA({
    setHist,
    courante: () => histRef.current,
    dossier: () => dossierRef.current,
    cap: HISTORY_CAP,
    ecrire,
    apresGeste: () => setSelected(null),
    dire: setStatus,
  });

  // The report screen's own state, read from callbacks that must not be
  // rebuilt every time a proposal is swapped in.
  const fideleRef = useRef(false);
  fideleRef.current = fidele;
  // Un format que Peecho ne fait pas garde sa sortie : le PDF sans contrainte.
  const horsCatalogue = !!hist && exportSeul(printers, basculeFormats, hist.album.trim_mm);
  const profil = horsCatalogue ? PROFIL_LIBRE : profilChoisi;
  const profilRef = useRef(profil);
  profilRef.current = profil;
  const bilanRef = useRef<BuildBilan | null>(null);
  const variantesRef = useRef<VarianteResume[]>([]);
  variantesRef.current = variantes;

  /**
   * Turn the faithful preview on or off. Entering it re-renders the PDF when
   * the album has moved since the last one: the whole point of this mode is
   * that what is on screen is the file, so showing a stale file would be
   * worse than showing the DOM.
   *
   * The cover is its own render, per printer profile: the spine width comes
   * from the supplier, and a preview of somebody else's spine is a lie.
   *
   * `surCouverture` is « Feuilleter » (A4, décision 11): the book opens on its
   * cover when that render exists, on the first spread otherwise — decided
   * in the same tick as the mode turns on, so no spread flashes before it.
   */
  const basculerFidele = useCallback(async (surCouverture = false) => {
    if (fideleRef.current) {
      setFidele(false);
      return;
    }
    setRendering(true);
    setStatus(t("fidele.rendu"));
    try {
      // The browser harness has no engine: it shows whatever PDF the dev
      // album folder holds, which is the right thing to work the mode on and
      // the wrong thing to trust, so it says so.
      if (inTauri) {
        if (!(await ecrire())) return;
        await renderPdf();
      }
      // The cover is its own file and its own render. A failure there (a
      // photo folder that moved, say) must not cost the whole preview: the
      // interior is what the mode is mostly about. The harness renders it
      // too, through its dev server.
      const couverture = await renderCoverPreview(profilRef.current).then(
        () => true,
        () => false,
      );
      forgetPdfs();
      setPdfCle((k) => k + 1);
      setCouvertureRendue(couverture);
      if (surCouverture) setIndex(ouvertureDuFeuilletage(couverture) === "couverture" ? COVER : 0);
      setFidele(true);
      setStatus(
        inTauri
          ? t("fidele.pret")
          : import.meta.env.VITE_DEMO === "1"
            ? texteDemo("fidele.demo")
            : t("fidele.harnais"),
      );
    } catch (e) {
      setError(fault(t("erreur.fidele"), e));
    } finally {
      setRendering(false);
    }
  }, [ecrire]);

  /** L'aperçu partageable : l'album d'abord sur le disque, puis les deux PDF
   *  d'aperçu rendus comme pour l'aperçu fidèle, et la clé sous laquelle
   *  `raster.ts` les ouvre. Rien n'est affiché : le PDF n'est lu que pour en
   *  faire des images. */
  const rendrePourApercu = useCallback(async () => {
    if (inTauri) {
      if (!(await ecrire())) return null;
      await renderPdf();
    }
    const couverture = await renderCoverPreview(profilRef.current).then(
      () => true,
      () => false,
    );
    forgetPdfs();
    return { cle: Date.now(), couverture };
  }, [ecrire]);

  /** Feuilleter sur iPhone : la table se montre tout de suite, les pages y
   *  arrivent quand leur PDF est écrit. Un album qui n'a pas changé depuis la
   *  dernière fois se rouvre sur le PDF déjà rendu. */
  const dernierPdf = useRef<{ album: Album; cle: number; couverture: boolean } | null>(null);
  const feuilleter = useCallback(
    async (depart: Lieu, album: Album, dir: string) => {
      setError(null);
      enMain.current = { dir, planche: depart.planche };
      retenirLecture({ album: dir, lieu: depart });
      const deja = dernierPdf.current;
      if (deja && deja.album === album) {
        setLecture({ depart, cle: deja.cle, couverture: deja.couverture });
        return;
      }
      setLecture({ depart, cle: null, couverture: false });
      try {
        const rendu = await rendrePourApercu();
        if (!rendu) return;
        dernierPdf.current = { album, ...rendu };
        setLecture((l) => l && { ...l, ...rendu });
      } catch (e) {
        setError(fault(t("iphone.lire.echec"), e));
      }
    },
    [rendrePourApercu],
  );

  /** Le lien de l'aperçu entre dans l'album, et dans tout son historique :
   *  ce n'est pas une retouche du livre, ⌘Z ne le retire pas. L'écriture
   *  automatique l'emporte une seconde plus tard. */
  const poserApercu = useCallback(
    (lien: LienApercu | null) => setHist((h) => (h ? avecApercuPartout(h, lien) : h)),
    [],
  );

  /**
   * Show another of the proposals composed from the same photos. The album on
   * screen is swapped whole, curation included: a tighter book sets more
   * photos aside, and the sorting view has to describe the album that is
   * open. Reversible until the first save, which takes the others away.
   */
  const basculerVariante = useCallback(
    async (id: string | null) => {
      try {
        const result = await chooseVariante(id ?? "demandee");
        // `adopt` clears the report screen, which is precisely the screen the
        // user is standing on: put it back, with the count of the proposal
        // now open. What was read and how many chapters do not change from
        // one proposal to the next; how many photos were kept does.
        const base = bilanRef.current;
        adopt(result);
        setCuration(await fetchCuration().catch(() => []));
        setVariante(id);
        const v = id ? variantesRef.current.find((x) => x.id === id) : null;
        if (base) {
          setBilan(v ? { ...base, photos_kept: v.photos } : base);
        }
      } catch (e) {
        setError(fault(t("erreur.variante"), e));
      }
    },
    [adopt],
  );

  /**
   * Put the colophon page in or take it out, from the Envoi screen. The page
   * is an ordinary spread at the end of the book, so this is an ordinary
   * edit: ⌘Z undoes it, ⌘S saves it, and the preflight recounts the pages on
   * its own. The text is rendered by the engine from the facts the album
   * carries; the window never writes that page itself.
   */
  const toggleColophon = useCallback(
    async (on: boolean) => {
      const current = histRef.current?.album;
      if (!current) return;
      try {
        const spread = on ? await colophonSpread(current) : null;
        if (on && !spread) {
          setStatus(
            t("etat.colophon.trop.vieux"),
          );
          return;
        }
        apply((a) => setColophon(a, spread));
        setStatus(
          on
            ? t("etat.colophon.ajoute")
            : t("etat.colophon.retire"),
        );
      } catch (e) {
        setError(fault(t("erreur.colophon"), e));
      }
    },
    [apply],
  );

  /**
   * Put the half-title in or take it out, from the Envoi screen. Same
   * mechanics as the colophon page at the other end of the book: an
   * ordinary spread, an ordinary edit, ⌘Z and ⌘S included, and the text
   * comes from the engine rather than from the window.
   */
  const toggleGarde = useCallback(
    async (on: boolean) => {
      const current = histRef.current?.album;
      if (!current) return;
      try {
        const spread = on ? await gardeSpread(current) : null;
        if (on && !spread) {
          setStatus(
            t("etat.garde.trop.vieux"),
          );
          return;
        }
        apply((a) => setGarde(a, spread));
        setStatus(
          on
            ? t("etat.garde.ajoutee")
            : t("etat.garde.retiree"),
        );
      } catch (e) {
        setError(fault(t("erreur.garde"), e));
      }
    },
    [apply],
  );

  const regenPdf = useCallback(async () => {
    if (rendering || !hist || !(await ecrire())) return;
    setRendering(true);
    setStatus(t("export.rendu"));
    try {
      // Une fois par photo à l'écran serait bavard pour une région vivante :
      // le compteur avance au plus une fois par seconde, et la dernière
      // photo passe toujours.
      let dernier = 0;
      const written = await exportPdf(hist.album.title, profil, (done, total) => {
        const now = performance.now();
        if (done < total && now - dernier < 1000) return;
        dernier = now;
        setStatus(t("export.progress", { done, total }));
      });
      // What was actually written, named. A supplier who wants two files gets
      // two, and the second one is the thing nobody thinks to look for.
      setStatus(
        written === null
          ? t("export.enregistrement.annule")
          : written.length > 1
            ? t("export.fichiers", { n: written.length, liste: written.join(" · ") })
            : t("export.pdf", { nom: written[0] }),
      );
      if (written !== null) setExporte(true);
    } catch (e) {
      if (String(e).includes("export annulé")) {
        setStatus(t("export.annule"));
      } else {
        setError(fault(t("erreur.export"), e));
      }
    } finally {
      setRendering(false);
      setProgresExport(null);
    }
  }, [ecrire, rendering, hist, profil]);

  /** Prepare an order's file: one PDF in the app's data folder, then the
   *  check read again on it. No dialog, and the order screen takes what comes
   *  back. Null when nothing was written. */
  const preparer = useCallback(async (livre: Finition): Promise<Preparation | null> => {
    if (rendering || !hist || !(await ecrire())) return null;
    setRendering(true);
    setStatus(t("export.rendu"));
    setProgresExport(null);
    try {
      let dernier = 0;
      const p = await preparerPourCommande(hist.album.title, livre, (done, total) => {
        const now = performance.now();
        // La barre d'Envoi suit chaque page ; la ligne de statut, une fois
        // par seconde.
        setProgresExport({ done, total });
        if (done < total && now - dernier < 1000) return;
        dernier = now;
        setStatus(t("export.progress", { done, total }));
      });
      setStatus(null);
      return p;
    } catch (e) {
      if (String(e).includes("export annulé")) {
        setStatus(t("export.annule"));
      } else {
        setError(fault(t("erreur.export"), e));
      }
      return null;
    } finally {
      setRendering(false);
    }
  }, [ecrire, rendering, hist]);

  /** Build an album from a photo folder, streaming the engine's progress. */
  const createAlbum = useCallback(async (
    dir: string,
    format: string,
    spreads: number,
    densite: string,
    title: string | null,
    legendes: boolean = false,
    theme: string | null = null,
  ) => {
    // A folder already composed once has an album somewhere, maybe edited
    // for hours. The engine never writes over it any more (a second album
    // lands beside the first), but the first question is whether a second
    // one is wanted at all: most of the time the answer is « reopen mine ».
    const deja = await albumExistant(dir).catch(() => null);
    if (deja && (await confirmDialog(t("compo.existe")))) {
      await openRecent(deja);
      return;
    }
    setBuilding([]);
    setBusyTitle(null);
    setError(null);
    // Every line is kept: the counter lines drive the progress bar, the
    // named stages feed the visible log.
    const off = await onBuildProgress((line) =>
      setBuilding((b) => (b ? [...b, line] : [line])),
    );
    try {
      // La case « Dates et lieux sous les photos » : la date et le lieu, la
      // forme longue, dans la langue de l'interface qui compose.
      const reglage: Legendes | null = legendes
        ? { contenu: "date_lieu", date: "jour", langue: langue() }
        : null;
      const result = await buildAlbum(dir, format, spreads, densite, title, reglage, theme);
      adopt(result.opened);
      setCuration(await fetchCuration().catch(() => []));
      setBilan(result.bilan);
      setVoyageImporte(voyageImporteRef.current?.dossier === dir ? voyageImporteRef.current : null);
      bilanRef.current = result.bilan;
      setVariantes(result.variantes ?? []);
      setVariante(null);
    } catch (e) {
      const msg = String(e);
      if (msg.includes("annulée")) setStatus(t("compo.annulee"));
      else if (msg.includes("aucune photo exploitable"))
        // The engine refused rather than open an empty album. The gesture
        // that gets the user out is choosing another folder, so say so.
        setError(
          fault(t("compo.vide"), e),
        );
      else setError(fault(t("erreur.compo"), e));
    } finally {
      off();
      setBuilding(null);
    }
  }, [adopt, openRecent]);

  /** Compte les albums supprimés depuis Stockage, pour que la liste se relise. */
  const [revisionListe, setRevisionListe] = useState(0);

  /** Sur iPhone, la composition (ou la recomposition) qu'une page rechargée
   *  avait lancée : le Rust l'a poursuivie, on l'attend, puis on ouvre l'album. */
  const repriseAnnulee = useRef(annulationRetenue());
  const reprendreComposition = useCallback(async (c: Reprise) => {
    setBuilding([]);
    const off = await onBuildProgress((line) =>
      setBuilding((b) => (b ? [...b, line] : [line])),
    );
    // L'accueil vient de réécrire l'étape : une seconde page tuée doit
    // encore savoir qu'on a annulé.
    if (repriseAnnulee.current) retenirAnnulation();
    try {
      const echec = await compositionAttendre();
      if (c.etape === "recomposition") retenirChoix(null);
      const dir = c.etape === "recomposition" ? c.album : await albumExistant(c.arrivage.dossier);
      const ouvert = dir ? await openRecent(dir) : false;
      // Après l'ouverture, qui efface l'erreur précédente : l'album d'avant
      // rouvert sans un mot passerait pour l'album recomposé.
      const issue = issueDeReprise({ echec, trouve: !!dir, annulee: repriseAnnulee.current });
      if (issue === "annulee" && ouvert) setStatus(t("recomp.annulee"));
      else if (issue === "echec" && ouvert) setError(fault(t("erreur.recomp"), echec));
      else if (issue === "introuvable") setError({ quoi: t("erreur.compo"), detail: "" });
    } catch (e) {
      setError(fault(t("erreur.compo"), e));
    } finally {
      off();
      setBuilding(null);
    }
  }, [openRecent]);

  /** Ouvrir le panneau Recomposer. Enregistrer d'abord : le moteur
   *  recompose `album.json`, donc l'album tel qu'il est sur le disque, et le
   *  compte des planches gardées doit être celui qu'il lira. */
  const ouvrirRecomposer = useCallback(async () => {
    if (import.meta.env.VITE_DEMO === "1") {
      demoRefus("recomposer");
      return;
    }
    if (!hist || building) return;
    if (!(await ecrire())) return;
    setBascule("recomposer");
    if (basculeFormats.length === 0) listFormats().then(setBasculeFormats, () => {});
    if (imprimables === null) formatsImprimables().then(setImprimables, () => {});
  }, [hist, building, ecrire, basculeFormats.length, imprimables]);

  /**
   * Recompose the album in place, with what the panel changed. Edited and
   * locked spreads survive — through the bascule when the format changes —
   * so the gesture is safe; it still resets ⌘Z, and the panel says so.
   */
  const recompose = useCallback(
    async (choix: ReturnType<typeof choixDeRecomposition>) => {
      if (!hist || building) return;
      setBascule(false);
      if (!(await ecrire())) return;
      setBusyTitle(hist.album.title);
      if (surIphone && opened)
        retenirChoix({ etape: "recomposition", album: opened.dir, titre: hist.album.title });
      setBuilding([]);
      const off = await onBuildProgress((line) =>
        setBuilding((b) => (b ? [...b, line] : [line])),
      );
      try {
        const result = await recomposeAlbum(choix);
        adopt(result);
        setCuration(await fetchCuration().catch(() => []));
        setStatus(t("recomp.ok"));
      } catch (e) {
        if (String(e).includes("annulée")) setStatus(t("recomp.annulee"));
        else setError(fault(t("erreur.recomp"), e));
      } finally {
        off();
        if (surIphone) retenirChoix(null);
        setBuilding(null);
        setBusyTitle(null);
      }
    },
    [hist, opened, building, ecrire, adopt],
  );

  /** Le changement de format sans recomposer, depuis le lien du panneau
   *  Recomposer : il prend sa place. Écrire d'abord, comme la
   *  recomposition : le moteur bascule `album.json`, donc l'album tel qu'il
   *  est sur le disque. Avec des retouches pas encore écrites, l'aperçu
   *  porterait sur une version périmée et l'appliquer les effacerait sans
   *  rien dire — précisément la perte silencieuse que la vague 3 existe pour
   *  empêcher. */
  const ouvrirBascule = useCallback(async () => {
    if (!(await ecrire())) return;
    setBasculeChoisi(null);
    setBasculeApercu(null);
    setBascule("format");
    if (basculeFormats.length === 0) listFormats().then(setBasculeFormats, () => {});
  }, [basculeFormats.length, ecrire]);

  /** Ouvrir le panneau Police. */
  const ouvrirPolice = useCallback(() => {
    // Le panneau s'ouvre neuf, filtre compris : rouvrir sur « Aucune police
    // ne correspond » et un mot tapé il y a une heure se lit comme une panne.
    setPoliceFiltre("");
    setBascule("police");
    setSurLegendes(false);
    // Les faces de la machine, une fois par ouverture du panneau plutôt
    // qu'une fois par session : une police installée entre-temps doit
    // apparaître, et la marche des dossiers coûte quelques dizaines de
    // millisecondes.
    if (inTauri) polices_installees().then(setPolices, () => {});
  }, []);

  /** Choisir une face : le moteur la copie dans le dossier de l'album, et
   *  l'album la nomme. Par `apply`, donc annulable par ⌘Z comme la bascule
   *  de format — le fichier reste à côté, l'album ne le nomme plus. */
  const choisirLaPolice = useCallback(
    async (offerte: PoliceOfferte) => {
      try {
        const police = await choisirPolice(offerte.rang);
        apply((a) => ({ ...a, police }));
        setStatus(t("police.choisie", { nom: nomLisible(offerte) }));
      } catch (e) {
        setError(fault(t("erreur.police"), e));
      }
    },
    [apply],
  );

  /** Revenir à la face du moteur. Le fichier posé reste sur le disque : il
   *  ne pèse rien, un autre choix l'écrase, et l'effacer derrière un ⌘Z qui
   *  peut se ⇧⌘Z serait le seul geste destructeur du panneau. */
  const rendreLaPolice = useCallback(() => {
    apply((a) => {
      if (!a.police) return a;
      const { police: _, ...reste } = a;
      return reste as Album;
    });
    setStatus(t("police.rendue"));
  }, [apply]);


  const styleLegendes = useCallback(
    (style: Parameters<typeof setStyleLegendes>[1]) => {
      apply((a) => setStyleLegendes(a, style));
      setStatus(t("legendes.style.fait"));
    },
    [apply],
  );

  /**
   * Changer de thème, ou le retirer (`null`) : **un seul pas d'annulation**.
   * `changerDeTheme` retire l'ancien puis pose le nouveau (T-s1 : une valeur que
   * la personne a changée reste). Le moteur pose les faces du nouveau à côté de
   * l'album ; celles de l'ancien ne sont que décrites, parce que les écrire
   * écraserait `police.ttf`. Si le thème fait naître des mots sous les photos,
   * leur table est lue **avant** l'`apply`, pour que tout tienne en un pas.
   * Rien n'est recomposé : une densité nouvelle est dite, la prochaine
   * recomposition la lira.
   */
  const changerLeTheme = useCallback(
    async (id: string | null) => {
      const courant = histRef.current?.album;
      if (!courant) return;
      const ancien = courant.theme ? themeDe(courant.theme) : undefined;
      const nouveau = id ? themeDe(id) : undefined;
      if (id && !nouveau) return;
      try {
        // Re-choisir le thème courant ne change pas l'album, mais repose ses
        // faces quand le fichier ne les porte plus (un autre choix de police, un
        // dossier abîmé) : seulement si la fiche annonce encore celle du thème,
        // sans quoi on écraserait la police qu'une personne a choisie depuis.
        if ((courant.theme ?? null) === id) {
          if (!nouveau) return;
          const vues = await themeFaces(nouveau.id, false);
          if (vues.texte && courant.police?.postscript === vues.texte.postscript) {
            await themeFaces(nouveau.id, true);
            await chargerFace(await policeOctets(courant.police.fichier));
            setStatus(t("theme.refait", { nom: nomDuTheme(nouveau) }));
          }
          return;
        }
        const fa = ancien ? await themeFaces(ancien.id, false) : {};
        const fn = nouveau ? await themeFaces(nouveau.id, true) : {};
        const avant = histRef.current?.album;
        if (!avant) return;
        let apres = changerDeTheme(
          avant,
          ancien ? { theme: ancien, faces: fa } : null,
          nouveau ? { theme: nouveau, faces: fn } : null,
          langue(),
        );
        // Un nom de thème que ce build ne connaît pas ne survit pas à « Sans thème ».
        if (!nouveau && apres.theme) {
          const { theme: _, ...sans } = apres;
          apres = sans as Album;
        }
        // Les mots sous les photos suivent le réglage que le thème a posé ou retiré.
        const l = apres.legendes;
        const avaitL = avant.legendes ? cleDe(avant.legendes) : null;
        if (l && cleDe(l) !== avaitL) {
          try {
            const table = {
              cle: cleDe(l),
              textes: await mentionsPhotos(apres, l, srcsConnues(apres)),
            };
            tableMentions.current = table;
            apres = poserMentions(apres, l, table);
          } catch {
            // Hors du moteur (navigateur) : la table se lira à la prochaine occasion.
          }
        } else if (!l && avaitL) {
          apres = poserMentions(apres, null, null);
        }
        const final = apres;
        apply(() => final);
        let phrase = nouveau
          ? t("theme.pose", { nom: nomDuTheme(nouveau) })
          : t("theme.retire");
        if (densiteChange(avant, final)) {
          phrase += " " + t("theme.densite", { rythme: t(`theme.rythme.${final.densite ?? "equilibree"}`) });
        }
        // Le carnet du thème vient à la composition : poser ne penche aucune photo.
        if (carnetAVenir(avant, nouveau)) phrase += " " + t("theme.carnet.status");
        setStatus(phrase);
      } catch (e) {
        setError(fault(t("erreur.theme"), e));
      }
    },
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [apply],
  );

  /** Demander au moteur ce que ce format donnerait. Il n'écrit rien.
   *
   *  Et charger la géométrie de ce format-là, dans le fond perdu de
   *  l'album : chaque rectangle de l'écran sort du dump du moteur, celui
   *  de l'album ouvert décrit l'ancienne page, et une page dont personne
   *  n'a chargé la géométrie ne se dessine pas — elle jette, et sans
   *  frontière d'erreur au-dessus de l'arbre, une fenêtre blanche. Le
   *  dump vient donc *avant* que le bilan s'affiche : « Appliquer » ne
   *  s'offre que quand il y a de quoi dessiner ce qu'il applique. */
  const apercuBascule = useCallback(
    async (f: FormatPreset) => {
      setBasculeChoisi(f.name);
      setBasculeApercu(null);
      setBasculeEnCours(true);
      try {
        const apercu = await basculeAlbum(f.w, f.h, profilRef.current);
        const { trim_mm, bleed_mm } = apercu.album;
        await chargeGeometrieFormat(trim_mm.w, trim_mm.h, bleed_mm);
        setBasculeApercu(apercu);
      } catch (e) {
        setBascule(false);
        setError(fault(t("erreur.bascule"), e));
      } finally {
        setBasculeEnCours(false);
      }
    },
    [],
  );

  /** Appliquer l'aperçu. Par `apply`, donc annulable par ⌘Z comme une
   *  retouche : c'est pour ça que le moteur rend un album au lieu d'en
   *  enregistrer un.
   *
   *  La géométrie du nouveau format est adoptée d'abord, dans le même
   *  souffle : l'album change de page à l'instruction suivante, et un
   *  rendu entre les deux dessinerait l'ancienne. `adopterGeometrie`
   *  rend faux quand le dump manque, et alors rien ne s'applique — un
   *  album qu'on ne sait pas dessiner ne monte pas à l'écran. */
  const appliquerBascule = useCallback(() => {
    if (!basculeApercu) return;
    const { album } = basculeApercu;
    if (!adopterGeometrie(album.trim_mm, album.bleed_mm)) {
      setBascule(false);
      setError(fault(t("erreur.bascule"), t("bascule.geometrie")));
      return;
    }
    apply(() => album);
    setBascule(false);
    setStatus(t("bascule.faite", { w: album.trim_mm.w, h: album.trim_mm.h }));
  }, [basculeApercu, apply]);

  /** Quitter l'application, la fin de la séance : l'album s'écrit et
   *  s'élague. Le menu Quitter prédéfini passait par
   *  `NSApplication.terminate`, qui ne laisse aucun endroit où écrire ; il
   *  est à nous depuis, ⌘Q compris, et la pastille rouge passe par le même
   *  chemin. Un échec d'écriture est le seul cas qui demande encore. */
  const quitterApp = useCallback(async () => {
    if (!(await save(false)) && !(await confirmDialog(t("quitter.confirme")))) return;
    await quitApp();
  }, [save]);

  /** Back to the creation screen, once the session is written and pruned.
   *  A failed write keeps the album open: the error says why. */
  const closeAlbum = useCallback(async () => {
    if (import.meta.env.VITE_DEMO === "1") {
      demoRefus("album");
      return;
    }
    if (!(await save(false))) return;
    // Le marqueur d'album ouvert quitte le dossier : un échec ne retient pas
    // la fermeture, le marqueur d'un processus qui quitte ne bloque rien.
    await fermerAlbum().catch(() => {});
    setHist(null);
    setOpened(null);
    setSavedAlbum(null);
    setCuration([]);
    setSelected(null);
    setTriSelected(null);
    setView("livre");
    setStatus(null);
    setError(null);
    setLecture(null);
    setRetouche(null);
    if (surIphone) {
      retenirLecture(null);
      retenirRetouche("", null);
    }
  }, [save]);

  /** « Revenir à l'ouverture de la séance » : la copie posée à l'ouverture,
   *  appliquée comme une retouche, donc ⌘Z la défait. Sa page est chargée
   *  avant, comme pour une bascule : un format qu'on ne sait pas dessiner ne
   *  monte pas à l'écran. */
  const revenir = useCallback(async () => {
    if (!histRef.current) return;
    if (!(await confirmDialog(t("revenir.confirme")))) return;
    try {
      const a = await albumOuverture();
      await chargeGeometrieFormat(a.trim_mm.w, a.trim_mm.h, a.bleed_mm);
      if (!adopterGeometrie(a.trim_mm, a.bleed_mm)) throw new Error(t("bascule.geometrie"));
      choisirCase(null);
      setObjet(null);
      setIndex((i) => Math.min(i, a.spreads.length - 1));
      apply(() => a);
      setStatus(t("revenir.fait"));
    } catch (e) {
      setError(fault(t("erreur.revenir"), e));
    }
  }, [apply, choisirCase]);

  /** Bring a discarded photo back, next to the photo that beat it. */
  const rescue = useCallback(
    (entry: TriEntry) => {
      if (!album) return;
      const anchorByWinner = entry.kept ? spreadOf(album, entry.kept) : -1;
      const anchor = anchorByWinner >= 0 ? anchorByWinner : Math.max(index, 0);
      const result = rescuePhoto(
        album,
        { src: entry.src, focal: entry.focal },
        anchor,
      );
      if (!result) {
        setStatus(
          t("repeche.place", { n: anchor + 1 }),
        );
        return;
      }
      setTriSelected(null);
      apply(() => result.album);
      setIndex(result.at);
      setStatus(t("repeche.ok", { n: result.at + 1 }));
    },
    [album, index, apply],
  );

  /** A drawer photo lands in a case; the displaced one joins the drawer. */
  const place = useCallback(
    (slot: number, photo: Slot) => {
      if (!album || index < 0) return;
      const before = album.spreads[index]?.slots[slot]?.src;
      const next = placePhoto(album, index, slot, photo);
      if (next === album) {
        setStatus(t("place.doublon"));
        return;
      }
      apply(() => next);
      setStatus(
        before
          ? t("place.remplacee")
          : t("place.ok"),
      );
    },
    [album, index, apply],
  );

  /** Change view the one canonical way: selections drop, and only the book
   *  view knows the cover. */
  const gotoView = useCallback(
    (v: View) => {
      if (import.meta.env.VITE_DEMO === "1" && v === "envoi") {
        demoRefus("export");
        return;
      }
      // Envoi lit le disque : l'album y part sans attendre la seconde.
      if (v === "envoi") void ecrire();
      setView(v);
      setSelected(null);
      setTriSelected(null);
      if (v !== "livre" && index === COVER) setIndex(0);
      // The clicked tab keeps focus and would eat the view's own keys,
      // Enter first among them: give the keyboard back to the view.
      (document.activeElement as HTMLElement | null)?.blur?.();
    },
    [index, ecrire],
  );

  /** True when the keyboard focus sits in a text field: the field owns its
   *  own undo history and its own editing keys. */
  const inField = () => {
    const el = document.activeElement;
    return el !== null && /^(INPUT|TEXTAREA)$/.test(el.tagName);
  };

  // The quick template cycle: G walks the spread through the layouts its
  // photos can take right now, engine-judged (count and orientation, the
  // same rule the picker filters on), ⇧G walks back. Exact capacity only:
  // the cycle never drops a photo; the smaller layouts stay in the picker.
  const cycleGabarit = (sens: 1 | -1) => {
    if (!album || view !== "livre" || index < 0) return;
    const spread = album.spreads[index];
    if (!spread || templateCapacity(spread.template) === 0) return;
    void (async () => {
      const notes = await gabaritsCompatibles(spread.slots.map((s) => s.src));
      // Engine unreachable: cycle the count-compatible list, which is the
      // same honest fallback the picker shows.
      const offerts: [string, number][] =
        notes ?? templateChoices(spread).map(([nom]) => [nom, 1]);
      // Same entries as the picker — one per arrangement — so G and the
      // panel walk one list and not two: exact capacity only, the cycle
      // never drops a photo, the smaller layouts stay in the picker.
      const choix = choixOfferts(
        offerts,
        spread.template,
        styleCarnetDe(
          spread.template,
          album.theme ? themeDe(album.theme)?.carnet : null,
        ),
      ).filter(
        (c) => c.capacite === spread.slots.length,
      );
      const f = formeDe(spread.template);
      const courante = f ? cleDeForme(f) : "";
      const at = choix.findIndex((c) => c.cle === courante);
      const suivante = choix[(at + sens + choix.length) % choix.length];
      if (!suivante || suivante.cle === courante) return;
      apply((a) => changeTemplate(a, index, faceFor(suivante.template, index)));
      setStatus(t("gabarit.cycle", { nom: suivante.libelle }));
    })();
  };

  /** Les photos dont la table des mentions doit savoir les mots : celles de
   *  l'album et celles de la réserve, qui peuvent y entrer. */
  const srcsConnues = (a: Album): string[] => [
    ...new Set([
      ...a.spreads.flatMap((s) => s.slots.map((sl) => sl.src)),
      ...(opened?.thumb_srcs ?? []),
    ]),
  ];

  // La table du réglage de l'album ouvert, lue une fois par réglage : sans
  // elle, `apply` ne repose rien, et une photo qui entre n'a rien sous elle
  // en attendant (jamais les mots d'une autre).
  const cleMentions = album?.legendes ? cleDe(album.legendes) : null;
  useEffect(() => {
    const courant = histRef.current?.album;
    const l = courant?.legendes;
    if (!courant || !l || !inTauri) return;
    if (tableMentions.current?.cle === cleDe(l)) return;
    let vivant = true;
    mentionsPhotos(courant, l, srcsConnues(courant)).then(
      (textes) => {
        if (vivant) tableMentions.current = { cle: cleDe(l), textes };
      },
      () => {},
    );
    return () => {
      vivant = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [cleMentions, opened?.dir]);

  /** Choisir ce qui s'écrit sous les photos, ou rien (1.2-b). Un pas
   *  d'annulation par choix ; la ligne d'état compte ce qui s'est posé. */
  const choisirLegendes = async (
    contenu: Legendes["contenu"] | null,
    date: Legendes["date"],
    meteo: boolean = !!histRef.current?.album.legendes?.meteo,
  ) => {
    const courant = histRef.current?.album;
    if (!courant) return;
    if (contenu === null) {
      apply((a) => poserMentions(a, null, null));
      setStatus(t("legendes.retirees"));
      return;
    }
    const l: Legendes = { contenu, date, langue: langue(), ...(meteo ? { meteo: true } : {}) };
    let table: TableMentions;
    setLectureMentions(true);
    try {
      table = { cle: cleDe(l), textes: await mentionsPhotos(courant, l, srcsConnues(courant)) };
    } catch (e) {
      setError(fault(t("erreur.dates"), e));
      return;
    } finally {
      setLectureMentions(false);
    }
    tableMentions.current = table;
    const avant = histRef.current?.album;
    if (!avant) return;
    const apres = poserMentions(avant, l, table);
    apply((a) => poserMentions(a, l, table));
    const b = bilanMentions(apres, spreadGeometry(apres));
    setStatus(t("legendes.bilan", { n: b.posees, m: b.sansRien, p: b.sansPlace }));
  };

  /** Les photos d'un voyage viennent de changer sur le disque (P-s8) : écrit
   *  d'abord, puis l'album se rouvre, ses vignettes en cache refaites. Le bilan
   *  qui était à l'écran y reste. */
  const apresOriginaux = async () => {
    if (!opened) return;
    if (!(await save(false))) return;
    const enBilan = bilan;
    try {
      const result = await openAlbumAt(opened.dir);
      adopt(result);
      setCuration(await fetchCuration().catch(() => []));
      if (enBilan) setBilan(enBilan);
    } catch (e) {
      setError(fault(t("erreur.reouverture"), e));
    }
  };

  /** Coche ou décoche « Le voyage en chiffres » : le moteur pose ou retire
   *  la page sur l'album tel qu'il est, un seul pas d'annulation. */
  const poserChiffres = async (actif: boolean) => {
    const courant = histRef.current?.album;
    if (!courant) return;
    try {
      const nouveau = await reglerChiffres(courant, actif, langue());
      apply(() => nouveau);
      setStatus(t(actif ? "legendes.chiffres.posee" : "legendes.chiffres.retiree"));
    } catch (e) {
      setError(fault(t("erreur.chiffres"), e));
    }
  };

  /** Planche → « Dater toutes les légendes » (ou les retirer) : les dates
   *  fiables de tout l'album en un appel, puis une seule édition. Le compte
   *  se lit sur l'album du moment, celui que l'édition reçoit. */
  const daterTout = async (dater: boolean) => {
    const courant = histRef.current?.album;
    if (!courant) return;
    let dates: Record<string, string>;
    // Les mêmes dates dans l'autre langue : une légende datée avant un
    // changement de langue se reconnaît, se retire et se remplace.
    let autre: Record<string, string>;
    try {
      [dates, autre] = await Promise.all([
        datesFiables(courant),
        datesFiables(courant, langue() === "fr" ? "en" : "fr"),
      ]);
    } catch (e) {
      setError(fault(t("erreur.dates"), e));
      return;
    }
    const avant = histRef.current?.album;
    if (!avant) return;
    if (dater) {
      const r = daterLegendes(avant, dates, undefined, [autre]);
      apply((a) => daterLegendes(a, dates, undefined, [autre]).album);
      setStatus(
        r.sansDate
          ? t("legendes.datees.sans", { n: r.datees, m: r.sansDate })
          : t("legendes.datees", { n: r.datees }),
      );
    } else {
      const r = dedaterLegendes(avant, dates, undefined, [autre]);
      apply((a) => dedaterLegendes(a, dates, undefined, [autre]).album);
      setStatus(t("legendes.dedatees", { n: r.retirees }));
    }
  };

  /** « Remplir les cases vides » (1.2-a) : le moteur choisit sur l'album tel
   *  qu'il est au moment de la demande, l'app pose sur celui d'au retour, en
   *  un seul pas d'annulation ; une pose devenue fausse entre-temps se saute
   *  et compte comme restée vide. */
  const remplirTout = async () => {
    if (import.meta.env.VITE_DEMO === "1") {
      demoRefus("remplir");
      return;
    }
    const courant = histRef.current?.album;
    if (!courant) return;
    setStatus(t("remplir.cherche"));
    let r: Remplissage;
    try {
      r = await remplirCasesVides(courant);
    } catch (e) {
      setStatus(null);
      setError(fault(t("erreur.remplir"), e));
      return;
    }
    const avant = histRef.current?.album;
    if (!avant) return;
    const { posees } = appliquerRemplissage(avant, r.poses);
    apply((a) => appliquerRemplissage(a, r.poses).album);
    const restees = r.restees.length + r.poses.length - posees;
    setStatus(messageRemplissage(posees, restees) + (r.note ? ` (${r.note})` : ""));
  };

  /** Supprimer une planche : ⌫, le pied de la table, sa corbeille, son menu
   *  et le menu Fichier passent tous ici. Sous le minimum du produit, le
   *  message le dit, rien ne bloque (1.1-e). */
  const supprimerPlanche = (at: number) => {
    if (!album?.spreads[at]) return;
    apply((a) => removeSpread(a, at));
    // La corbeille d'une autre vignette : la planche courante garde sa place.
    if (at < index) setIndex(index - 1);
    setStatus(
      ditSuppression(
        at + 1,
        album.spreads.length - 1,
        printers?.find((p) => p.id === profil) ?? null,
      ),
    );
  };

  /** Insérer une planche sans photo après `apres` (-1 : en tête), et la
   *  choisir. */
  const insererPlanche = (kind: "vide" | "texte", apres: number) => {
    apply((a) => insertSpread(a, apres, kind));
    setIndex(apres + 1);
    setStatus(kind === "vide" ? t("planche.vide.inseree") : t("planche.texte.inseree"));
  };

  const ouvrirOuverture = (at: number) => {
    if (album?.spreads.length) setOuvertureAu(plancheAOuvrir(album, at));
  };

  const creerOuverture = (d: Demande) => {
    if (!album) return;
    const pose = poserOuverture(album, d);
    setOuvertureAu(null);
    if (pose.album === album) return;
    apply(() => pose.album);
    setIndex(pose.at);
    setStatus(t("ouverture.posee"));
  };

  // Every command of the app, by name. The window's keydown handler and the
  // native menu both land here, so a chord and its menu item are one code
  // path with one guard each.
  const raw: Record<string, () => void> = {
    nouveau: () => void closeAlbum(),
    ouvrir: () => void openAlbum(),
    enregistrer: () => {
      // Blur commits the field being edited; save once that landed.
      const el = document.activeElement as HTMLElement | null;
      if (el && inField()) {
        el.blur();
        setTimeout(() => void save(), 0);
      } else {
        void save();
      }
    },
    exporter: () => {
      if (album) gotoView("envoi");
    },
    revenir: () => void revenir(),
    fermerAlbum: () => void closeAlbum(),
    quitter: () => void quitterApp(),
    annuler: () => {
      if (inField()) document.execCommand("undo");
      else undo();
    },
    retablir: () => {
      if (inField()) document.execCommand("redo");
      else redo();
    },
    "barre-laterale": () => setLateralVoulu(!lateral),
    "vue-livre": () => album && gotoView("livre"),
    "vue-tri": () => album && gotoView("tri"),
    "vue-planches": () => album && gotoView("planches"),
    "vue-envoi": () => album && gotoView("envoi"),
    couverture: () => {
      if (!album) return;
      setView("livre");
      setSelected(null);
      setTriSelected(null);
      setIndex(COVER);
    },
    revue: () => {
      if (!album) return;
      const entries = triEntries(album, curation, opened?.thumb_srcs ?? []);
      if (!entries.length) return;
      setView("tri");
      setStatus(null);
      setRevue(0);
    },
    reserve: () => {
      if (!album) return;
      setView("livre");
      setDrawerOpen((o) => !o);
    },
    gabarit: () => {
      if (album && view === "livre" && index >= 0) {
        window.dispatchEvent(new Event("booklibre:gabarit"));
      }
    },
    "gabarit-suivant": () => cycleGabarit(1),
    "gabarit-precedent": () => cycleGabarit(-1),
    dupliquer: () => {
      if (!album || index < 0 || (view !== "livre" && view !== "planches")) return;
      // L'objet choisi d'abord : c'est lui qu'on a sous les yeux, et la
      // planche se duplique encore depuis Planches ou sans rien de choisi.
      const objets = album.spreads[index]?.objets;
      if (view === "livre" && objet !== null && objets?.[objet]) {
        apply((a) => duplicateObjet(a, index, objet, spreadGeometry(a)));
        choisirObjet(objets.length);
        setStatus(t("objet.duplique"));
        return;
      }
      apply((a) => duplicateSpread(a, index));
      setIndex(index + 1);
      setStatus(t("planche.dupliquee", { n: index + 1 }));
    },
    figer: () => {
      if (!album || index < 0 || (view !== "livre" && view !== "planches")) return;
      const was = album.spreads[index]?.locked;
      apply((a) => toggleLock(a, index));
      setStatus(
        was
          ? t("planche.liberee")
          : t("planche.figee.status"),
      );
    },
    // The way out of the lock. Asks first: it throws away hand work, and
    // the spread it gives back may be nothing like the one on screen.
    "rendre-auto": () => {
      if (!album || index < 0 || (view !== "livre" && view !== "planches")) return;
      const spread = album.spreads[index];
      if (!spread) return;
      if (import.meta.env.VITE_DEMO === "1") {
        demoRefus("origine");
        return;
      }
      void (async () => {
        try {
          const origin = await originSpread(album, index);
          if (!origin) {
            setStatus(
              t("etat.auto.insertion", { n: index + 1 }),
            );
            return;
          }
          const ok = await confirmDialog(
            t("auto.confirme", { n: index + 1 }),
          );
          if (!ok) return;
          apply((a) => restoreSpread(a, index, origin));
          setStatus(t("etat.auto.rendue", { n: index + 1 }));
        } catch (e) {
          setError(
            fault(t("erreur.auto"), e),
          );
        }
      })();
    },
    "inserer-vide": () => {
      if (!album || view !== "livre" && view !== "planches") return;
      insererPlanche("vide", Math.max(index, 0));
    },
    "inserer-texte": () => {
      if (!album || view !== "livre" && view !== "planches") return;
      insererPlanche("texte", Math.max(index, 0));
    },
    ouverture: () => {
      if (!album || (view !== "livre" && view !== "planches")) return;
      ouvrirOuverture(index);
    },
    // Dater tout l'album, ou retirer ces dates : les dates viennent du
    // moteur en un appel, l'édition est un seul pas d'annulation.
    dater: () => void daterTout(true),
    dedater: () => void daterTout(false),
    remplir: () => void remplirTout(),
    legendes: () => {
      if (!album) return;
      setShortcuts(false);
      setStockage(false);
      setSynchro(false);
      setApropos(false);
      setSignaler(null);
      setPrefs(false);
      setLegendesOuvert((o) => !o);
    },
    // Recomposer… et Police… : les deux panneaux de ce dont le livre est
    // fait, comme les boutons de la barre.
    recomposer: () => {
      if (!album) return;
      void ouvrirRecomposer();
    },
    police: () => {
      if (!album || (!inTauri && themesDuMoteur.length === 0)) return;
      ouvrirPolice();
    },
    "supprimer-planche": () => {
      if (!album || index < 0 || (view !== "livre" && view !== "planches")) return;
      supprimerPlanche(index);
    },
    // The four overlays are one place at a time: opening one closes the
    // others. Two panels stacked, neither trapping the keyboard, is how
    // Échap stops doing what it says.
    raccourcis: () => {
      setStockage(false);
      setSynchro(false);
      setApropos(false);
      setSignaler(null);
      setPrefs(false);
      setBascule(false);
      setShortcuts((s) => !s);
    },
    stockage: () => {
      if (import.meta.env.VITE_DEMO === "1") return demoRefus("stockage");
      setShortcuts(false);
      setApropos(false);
      setSignaler(null);
      setPrefs(false);
      setSynchro(false);
      setStockage((s) => !s);
    },
    synchro: () => {
      setShortcuts(false);
      setStockage(false);
      setApropos(false);
      setSignaler(null);
      setPrefs(false);
      setSynchro((s) => !s);
    },
    // ⌘I : la fiche de la photo choisie sur la planche. Sans photo choisie,
    // la ligne de statut le dit plutôt que de ne rien faire.
    informations: () => {
      if (!album || view !== "livre" || index < 0) return;
      const planche = album.spreads[index];
      const s = selected !== null ? planche?.slots[selected] : undefined;
      if (!s) {
        setStatus(t("fiche.photo.dabord"));
        return;
      }
      setShortcuts(false);
      setStockage(false);
      setSynchro(false);
      setApropos(false);
      setSignaler(null);
      setPrefs(false);
      setFiche((f) => (f ? null : { src: s.src, cell: selected }));
    },
    apropos: () => {
      setShortcuts(false);
      setStockage(false);
      setSynchro(false);
      setSignaler(null);
      setPrefs(false);
      setApropos((a) => !a);
    },
    preferences: () => {
      setShortcuts(false);
      setStockage(false);
      setSynchro(false);
      setSignaler(null);
      setApropos(false);
      setPrefs((p) => !p);
    },
    // The faithful preview: only in the book view, where there is a spread
    // to be faithful about.
    fidele: () => {
      if (!album || view !== "livre") return;
      void basculerFidele();
    },
    // The three report variants. A bug needs nothing; the two layout
    // complaints quote the spread on screen, the crop one its selected cell.
    "signaler-bug": () => {
      if (import.meta.env.VITE_DEMO === "1") return demoRefus("signaler");
      setPrefs(false);
      setShortcuts(false);
      setStockage(false);
      setSynchro(false);
      setApropos(false);
      setSignaler("bug");
    },
    "signaler-planche": () => {
      if (import.meta.env.VITE_DEMO === "1") return demoRefus("signaler");
      if (!album || index < 0) {
        setStatus(t("signal.planche.dabord"));
        return;
      }
      setPrefs(false);
      setSignaler("planche");
    },
    "signaler-recadrage": () => {
      if (import.meta.env.VITE_DEMO === "1") return demoRefus("signaler");
      if (!album || index < 0 || selected === null) {
        setStatus(t("signal.case.dabord"));
        return;
      }
      setPrefs(false);
      setSignaler("recadrage");
    },
  };
  const rawRef = useRef(raw);
  rawRef.current = raw;

  // A chord can reach the app twice, once through the window's keydown and
  // once through the menu accelerator, depending on how WebKit routes key
  // equivalents. Whoever speaks second within the window is the same
  // keypress: one action runs.
  const lastFire = useRef({ action: "", source: "", t: 0 });
  const fire = useCallback((source: "kbd" | "menu", action: string) => {
    const now = performance.now();
    const l = lastFire.current;
    if (l.action === action && l.source !== source && now - l.t < 150) return;
    lastFire.current = { action, source, t: now };
    rawRef.current[action]?.();
  }, []);

  // Copier, couper, coller un objet libre, par le presse-papier du système.
  // Pas de raccourci intercepté : ⌘C et le menu Édition déclenchent les
  // mêmes événements du document, et un champ de saisie garde les siens.
  const panneau =
    bilan !== null ||
    bascule ||
    prefs ||
    apropos ||
    stockage ||
    synchro ||
    signaler !== null ||
    shortcuts ||
    fiche !== null;
  const livre = pressePapierActif({
    iphone: surIphone,
    livre: album !== null && view === "livre" && index >= 0,
    panneau: Boolean(panneau),
  });
  const presse = {
    /** Un objet est là à copier, hors d'un champ — ou une photo que le menu
     *  vient de désigner. */
    copiable: (e: Event) =>
      livre &&
      !estChamp(e.target) &&
      (photoACopier.current !== null ||
        (objet !== null && album!.spreads[index]?.objets?.[objet] !== undefined)),
    copier: (e: ClipboardEvent, couper: boolean) => {
      if (!presse.copiable(e) || !e.clipboardData) return;
      // Une photo voyage sous le type que le tiroir glisse déjà sur une
      // case : la coller est l'ajouter à la planche affichée.
      if (photoACopier.current) {
        const photo = photoACopier.current;
        e.clipboardData.setData("application/x-booklibre-photo", JSON.stringify(photo));
        e.clipboardData.setData("text/plain", photo.src);
        e.preventDefault();
        setStatus(t("photo.copiee"));
        return;
      }
      const o = album!.spreads[index].objets![objet!];
      for (const [type, v] of Object.entries(serialiser(o, index))) {
        e.clipboardData.setData(type, v);
      }
      e.preventDefault();
      if (couper) {
        const i = objet!;
        setObjet(null);
        apply((a) => removeObjet(a, index, i));
      } else {
        setStatus(t("objet.copie"));
      }
    },
    /** Une planche est là pour recevoir, hors d'un champ. */
    collable: (e: Event) => livre && !estChamp(e.target),
    coller: (e: ClipboardEvent) => {
      if (!presse.collable(e) || !e.clipboardData) return;
      const spread = album!.spreads[index];
      // Une photo copiée s'ajoute à la planche affichée, qui grandit d'une
      // case ; pleine, elle le dit et ne bouge pas.
      const photoCollee = spread ? e.clipboardData.getData("application/x-booklibre-photo") : "";
      if (photoCollee) {
        e.preventDefault();
        let photo: Slot | null = null;
        try {
          const lu = JSON.parse(photoCollee) as Partial<Slot>;
          if (typeof lu.src === "string") {
            photo = { src: lu.src, focal: Array.isArray(lu.focal) ? lu.focal : [0.5, 0.42] };
          }
        } catch {
          /* pas une photo */
        }
        if (!photo) return;
        const blocage = addBlocker(album!, index, photo.src);
        if (blocage === "duplicate") setStatus(t("place.doublon"));
        else if (blocage !== null) setStatus(t("photo.coller.pleine"));
        else {
          const suivant = addPhoto(album!, index, photo);
          const reliure = printers?.find((p) => p.id === profil);
          if (casesCollees(suivant, index, reliure) > casesCollees(album!, index, reliure)) {
            setStatus(t("planche.collee.refus"));
            return;
          }
          apply(() => suivant);
          setStatus(t("photo.collee", { n: suivant.spreads[index].slots.length }));
        }
        return;
      }
      // Un texte brut seul ne crée rien : pas de bloc implicite.
      const colle = spread ? lire(e.clipboardData) : null;
      if (!colle) return;
      e.preventDefault();
      const g = spreadGeometry(album!);
      if (
        gaucheCollee(index, printers?.find((p) => p.id === profil), colle.x + colle.w / 2, g)
      ) {
        setStatus(t("planche.collee.refus"));
        return;
      }
      const { page, photos } = gardesDePose(album!, spread, coteDe(colle, g) === 1);
      const rang = spread.objets?.length ?? 0;
      const suivant = pasteObjet(album!, index, colle, photos, page, g);
      apply(() => suivant);
      choisirObjet(rang);
      const pose = suivant.spreads[index]?.objets?.[rang];
      if (!pose) return;
      const angle = pose.angle ?? 0;
      if (photos.some((p) => recouvre(pose, -angle, p, 0))) {
        setStatus(t("objet.pose.encombree"));
      } else if (horsMarge(pose, angle, g)) {
        setStatus(t("objet.marge"));
      } else {
        setStatus(null);
      }
    },
  };
  const presseRef = useRef(presse);
  presseRef.current = presse;
  useEffect(() => {
    const copier = (e: ClipboardEvent) => presseRef.current.copier(e, false);
    const couper = (e: ClipboardEvent) => presseRef.current.copier(e, true);
    const coller = (e: ClipboardEvent) => presseRef.current.coller(e);
    // WebKit grise Copier, Couper et Coller quand rien n'est sélectionné, et
    // ne livre alors ni l'événement ni le raccourci. Annuler `beforecopy`
    // (et ses deux frères) est la manière documentée de lui dire que la page
    // a de quoi répondre : c'est ce qui rallume le menu Édition sur un objet.
    const avantCopie = (e: Event) => {
      if (presseRef.current.copiable(e)) e.preventDefault();
    };
    const avantCollage = (e: Event) => {
      if (presseRef.current.collable(e)) e.preventDefault();
    };
    document.addEventListener("copy", copier);
    document.addEventListener("cut", couper);
    document.addEventListener("paste", coller);
    document.addEventListener("beforecopy", avantCopie);
    document.addEventListener("beforecut", avantCopie);
    document.addEventListener("beforepaste", avantCollage);
    return () => {
      document.removeEventListener("copy", copier);
      document.removeEventListener("cut", couper);
      document.removeEventListener("paste", coller);
      document.removeEventListener("beforecopy", avantCopie);
      document.removeEventListener("beforecut", avantCopie);
      document.removeEventListener("beforepaste", avantCollage);
    };
  }, []);

  // The browser harness has no native menu: a window event stands in for
  // the three Aide → Signaler items, the two dating items and « Remplir les
  // cases vides », the way the gabarit picker is asked for. Same table, same
  // guards.
  useEffect(() => {
    const onSignal = (e: Event) => {
      const kind = (e as CustomEvent<string>).detail;
      if (kind === "bug" || kind === "planche" || kind === "recadrage") {
        fire("menu", `signaler-${kind}`);
      }
    };
    const onStockage = () => fire("menu", "stockage");
    // Planche → « Dater toutes les légendes » et sa réciproque.
    const onDater = (e: Event) => {
      const kind = (e as CustomEvent<string>).detail;
      if (kind === "dater" || kind === "dedater") fire("menu", kind);
    };
    window.addEventListener("booklibre:signaler", onSignal);
    window.addEventListener("booklibre:stockage", onStockage);
    window.addEventListener("booklibre:dater", onDater);
    const onRemplir = () => fire("menu", "remplir");
    window.addEventListener("booklibre:remplir", onRemplir);
    return () => {
      window.removeEventListener("booklibre:remplir", onRemplir);
      window.removeEventListener("booklibre:signaler", onSignal);
      window.removeEventListener("booklibre:stockage", onStockage);
      window.removeEventListener("booklibre:dater", onDater);
    };
  }, [fire]);

  // The native menu follows the app state: rebuilt when the album opens or
  // closes and when the recents change, cheap both times.
  const openRecentRef = useRef(openRecent);
  openRecentRef.current = openRecent;
  const albumOpen = album !== null;
  // One subscription for the whole tree: a language change re-renders App,
  // and every component below re-reads its t() calls on that render.
  const lang = useLangue();
  useEffect(() => {
    if (!inTauri) return;
    const actions: MenuActions = {
      nouveau: () => fire("menu", "nouveau"),
      ouvrir: () => fire("menu", "ouvrir"),
      ouvrirRecent: (dir) => void openRecentRef.current(dir),
      enregistrer: () => fire("menu", "enregistrer"),
      revenir: () => fire("menu", "revenir"),
      exporter: () => fire("menu", "exporter"),
      fermerAlbum: () => fire("menu", "fermerAlbum"),
      quitter: () => fire("menu", "quitter"),
      stockage: () => fire("menu", "stockage"),
      synchro: () => fire("menu", "synchro"),
      apropos: () => fire("menu", "apropos"),
      preferences: () => fire("menu", "preferences"),
      apercuFidele: () => fire("menu", "fidele"),
      annuler: () => fire("menu", "annuler"),
      retablir: () => fire("menu", "retablir"),
      vue: (v) => fire("menu", `vue-${v}`),
      barreLaterale: () => fire("menu", "barre-laterale"),
      couverture: () => fire("menu", "couverture"),
      revue: () => fire("menu", "revue"),
      reserve: () => fire("menu", "reserve"),
      gabarit: () => fire("menu", "gabarit"),
      informations: () => fire("menu", "informations"),
      dupliquer: () => fire("menu", "dupliquer"),
      figer: () => fire("menu", "figer"),
      rendreAuto: () => fire("menu", "rendre-auto"),
      insererVide: () => fire("menu", "inserer-vide"),
      insererTexte: () => fire("menu", "inserer-texte"),
      ouverture: () => fire("menu", "ouverture"),
      dater: () => fire("menu", "dater"),
      dedater: () => fire("menu", "dedater"),
      remplir: () => fire("menu", "remplir"),
      legendes: () => fire("menu", "legendes"),
      supprimerPlanche: () => fire("menu", "supprimer-planche"),
      recomposer: () => fire("menu", "recomposer"),
      police: () => fire("menu", "police"),
      raccourcis: () => fire("menu", "raccourcis"),
      signalerBug: () => fire("menu", "signaler-bug"),
      signalerPlanche: () => fire("menu", "signaler-planche"),
      signalerRecadrage: () => fire("menu", "signaler-recadrage"),
    };
    installMenu(() => actions, albumOpen, recents).catch(() => {
      // A shell without the menu permission still has the window shortcuts.
    });
  }, [albumOpen, recents, fire, lang]);

  // The faithful preview belongs to the book view and to the album it was
  // rendered from: leaving either drops it rather than showing a page of a
  // file nobody is looking at any more.
  useEffect(() => {
    if (view !== "livre") setFidele(false);
  }, [view]);

  // A removed spread can leave the position past the end.
  useEffect(() => {
    if (total > 0 && index >= total) setIndex(total - 1);
  }, [total, index]);

  // The selection belongs to one spread only. « Voir », dans Envoi, ouvre une
  // planche sur une case : celle-là survit au changement de planche.
  const caseALOuverture = useRef<number | null>(null);
  // Envoi demande la couverture avec son choix de photo ouvert : l'éditeur
  // le lit à son arrivée, puis l'oublie.
  const [choixCouverture, setChoixCouverture] = useState(false);
  useEffect(() => {
    setSelected(caseALOuverture.current);
    caseALOuverture.current = null;
    setObjet(null);
  }, [index]);

  // Le travail non enregistré garde la fenêtre. Deux gardes, parce qu'il y a
  // deux fenêtres : dans le navigateur de développement, `beforeunload` (avec
  // son `returnValue`, que WebKit veut encore, et sans lequel le garde ne
  // faisait rien) ; dans l'application, la pastille rouge, qui détruit une
  // fenêtre native sans jamais décharger le webview. Le second est le seul
  // qui compte pour quelqu'un qui n'a pas le dépôt.
  useEffect(() => {
    if (!dirty) return;
    const guard = (e: BeforeUnloadEvent) => {
      e.preventDefault();
      e.returnValue = "";
    };
    window.addEventListener("beforeunload", guard);
    return () => window.removeEventListener("beforeunload", guard);
  }, [dirty]);

  // Un seul abonnement, pour toute la vie de la fenêtre, et l'état lu par une
  // ref plutôt que par la fermeture. Se réabonner à chaque frappe laisserait,
  // entre le désabonnement et l'abonnement suivant, une poignée de
  // millisecondes où la pastille rouge détruit sans demander : c'est
  // exactement le défaut qu'on corrige, en plus rare et donc en pire.
  // `save` est stable (sa seule dépendance l'est), l'effet ne tourne qu'une fois.
  useEffect(() => {
    let partie = false;
    let desabonne: (() => void) | null = null;
    void surFermeture(async (garder) => {
      if (!(await save(false)) && !(await confirmDialog(t("quitter.confirme")))) garder();
    }).then((f) => {
      if (partie) f();
      else desabonne = f;
    });
    return () => {
      partie = true;
      desabonne?.();
    };
  }, [save]);

  // Transient status line: every message expires the same way; errors have
  // their own banner and never travel through here.
  useEffect(() => {
    if (!status) return;
    const t = setTimeout(() => setStatus(null), 4000);
    return () => clearTimeout(t);
  }, [status]);

  // In a plain browser the album comes from the dev server: open it straight
  // away on arrival. Once only: « Nouveau » must reach the welcome screen in
  // the harness too, that is where the creation flow gets styled.
  const autoOpened = useRef(false);
  useEffect(() => {
    if (inTauri || opened || autoOpened.current) return;
    autoOpened.current = true;
    void openAlbum(true);
  }, [opened, openAlbum]);

  // iOS peut tuer la page : l'album ouvert se rouvre, à l'endroit lu. Une
  // création en cours passe devant, elle a sa propre reprise.
  useEffect(() => {
    const l = aReprendre.current;
    if (!l || !inTauri || reprisePartie.current) return;
    reprisePartie.current = true;
    void openRecent(l.album).then((ouvert) => {
      if (!ouvert) retenirLecture(null);
      setReouvre(false);
    });
  }, [openRecent]);
  useEffect(() => {
    if (!surIphone || !opened) return;
    const l = aReprendre.current;
    aReprendre.current = null;
    setReouvre(false);
    setExportIphone(l?.album === opened.dir && relireExport()?.album === opened.dir);
    setCommandeIphone(l?.album === opened.dir && relireCommande()?.album === opened.dir);
    const r = retoucheAReprendre.current;
    retoucheAReprendre.current = null;
    if (r && r.album === opened.dir) {
      retenirLecture({ album: opened.dir, lieu: null });
      setRetouche({ endroit: endroitValide(opened.album, r.endroit), depuis: null });
      return;
    }
    if (l?.lieu && l.album === opened.dir) void feuilleter(l.lieu, opened.album, opened.dir);
    else retenirLecture({ album: opened.dir, lieu: null });
    // Un album qui s'ouvre, et lui seul.
  }, [opened]);

  // Neighbouring spreads are fetched ahead so a page turn never flashes empty.
  useEffect(() => {
    if (!album) return;
    for (const i of [index + 1, index - 1, index + 2]) {
      album.spreads[i]?.slots.forEach((s) => loadThumb(s.src).catch(() => {}));
    }
    // En ligne, la légende de qualité a déjà mis tout l'album en file : la
    // planche à l'écran, puis ses voisines, repassent devant.
    if (import.meta.env.VITE_DEMO === "1") {
      prioriserVignettes(
        [index, index + 1, index - 1, index + 2].flatMap((i) => album.spreads[i]?.slots.map((s) => s.src) ?? []),
      );
    }
  }, [album, index]);

  // Another album, another verdict: the offer dies with the album it judged.
  useEffect(() => {
    setExporte(false);
  }, [opened]);

  // The proposed caption of the spread on screen, fetched when its field is
  // empty. Any move drops it, a refusal leaves no trace, and it never enters
  // the album without Tab (`legende::proposition` writes the words).
  useEffect(() => {
    setProposition(null);
    if (!album || view !== "livre" || index < 0) return;
    const s = album.spreads[index];
    if (!s || s.caption || !s.slots.length) return;
    let alive = true;
    legendeProposee(index).then(
      (p) => alive && setProposition(p),
      () => {},
    );
    return () => {
      alive = false;
    };
  }, [album, index, view]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      // A focused control owns the keyboard: an input takes the letters, a
      // button takes space and enter (standard activation). App-level
      // chords still pass: ⌘S from inside a caption field must save.
      const cible = e.target as HTMLElement | null;
      const key = e.key.toLowerCase();
      // The end-of-build report holds the keyboard: Enter or Escape opens
      // the book, nothing may reach the editor behind it. Enter on a focused
      // button stays native, both its actions dismiss the report anyway.
      if (bilan) {
        if (
          e.key === "Escape" ||
          (e.key === "Enter" && !(cible && cible.tagName === "BUTTON"))
        ) {
          e.preventDefault();
          setBilan(null);
        }
        return;
      }
      // The keyboard review owns the plain keys, even from a focused button:
      // arrows browse, R rescues, X confirms the discard and moves on,
      // Escape leaves. ⌘-chords keep their app meaning below.
      if (view === "tri" && revue !== null && !e.metaKey && album) {
        const entries = triEntries(album, curation, opened?.thumb_srcs ?? []);
        const last = entries.length - 1;
        const i = Math.max(0, Math.min(revue, last));
        if (e.key === "Escape") {
          e.preventDefault();
          setRevue(null);
          return;
        }
        if (e.key === "ArrowLeft") {
          e.preventDefault();
          setStatus(null);
          setRevue(Math.max(0, i - 1));
          return;
        }
        if (e.key === "ArrowRight" || key === "x") {
          e.preventDefault();
          if (i >= last) {
            setRevue(null);
            setStatus(t("revue.terminee"));
          } else {
            setStatus(null);
            setRevue(i + 1);
          }
          return;
        }
        if (key === "r") {
          e.preventDefault();
          if (entries[i]) rescue(entries[i]);
          return;
        }
        return;
      }
      // The Format panel holds the keyboard like the panels below it. It was
      // the one panel Escape did not close — and the heaviest, the one that
      // lists every face of the machine, so the one to dismiss fastest.
      if (bascule) {
        if (e.key === "Escape") {
          e.preventDefault();
          setBascule(false);
        }
        return;
      }
      if (ouvertureAu !== null) {
        if (e.key === "Escape") {
          e.preventDefault();
          setOuvertureAu(null);
        }
        return;
      }
      // Le réglage des dates et lieux tient le clavier comme les autres.
      if (legendesOuvert) {
        if (e.key === "Escape") {
          e.preventDefault();
          setLegendesOuvert(false);
        }
        return;
      }
      // Preferences hold the keyboard like the panels below them.
      if (prefs) {
        if (e.key === "Escape") {
          e.preventDefault();
          setPrefs(false);
        }
        return;
      }
      // The photo sheet holds the keyboard like the panels below it; ⌘I
      // closes what ⌘I opened.
      if (fiche) {
        if (e.key === "Escape" || (e.metaKey && key === "i")) {
          e.preventDefault();
          setFiche(null);
        }
        return;
      }
      // À propos holds the keyboard like the panels below it.
      if (apropos) {
        if (e.key === "Escape") {
          e.preventDefault();
          setApropos(false);
        }
        return;
      }
      // The storage panel holds the keyboard like the two below it.
      if (stockage) {
        if (e.key === "Escape") {
          e.preventDefault();
          setStockage(false);
        }
        return;
      }
      if (synchro) {
        if (e.key === "Escape") {
          e.preventDefault();
          setSynchro(false);
        }
        return;
      }
      // The report panel holds the keyboard the way the cheat-sheet does;
      // its focused controls keep their native keys.
      if (signaler) {
        if (e.key === "Escape") {
          e.preventDefault();
          setSignaler(null);
        }
        return;
      }
      // The shortcuts overlay holds the keyboard until it closes.
      if (shortcuts) {
        if (e.key === "Escape" || (e.metaKey && key === "/")) {
          e.preventDefault();
          setShortcuts(false);
        }
        return;
      }
      // Un clavier posé devant l'iPhone n'a aucune touche ici : ses écrans ne
      // montrent ni planche ouverte ni photo choisie, et ⌫ ou G agiraient sur
      // ce que personne ne voit. La liseuse écoute les siennes.
      if (surIphone) return;
      // Un bouton n'a pas d'annulation à lui : ⌘Z passe, et le focus reste où
      // il est (l'épingle d'une carte qu'on vient de pousser).
      const annulation = annulationTapee(e);
      if (annulation && !(cible && /^(INPUT|SELECT|TEXTAREA)$/.test(cible.tagName))) {
        e.preventDefault();
        fire("kbd", annulation);
        return;
      }
      if (cible && /^(INPUT|SELECT|TEXTAREA|BUTTON)$/.test(cible.tagName)) {
        // A focused field keeps its letters and its own editing chords,
        // native ⌘Z included; a few app chords still pass.
        const appChord =
          e.metaKey && ["s", "o", "1", "2", "3", "4", "\\"].includes(key);
        if (!appChord) return;
        if (cible.tagName === "BUTTON") cible.blur();
      }
      // App chords: one name each, the same names the menu speaks, so a
      // keypress and its menu item are one code path.
      if (e.metaKey) {
        const chord =
          key === "n"
            ? "nouveau"
            : key === "o"
              ? "ouvrir"
              : key === "s"
                ? "enregistrer"
                : key === "e" && e.shiftKey
                    ? "exporter"
                    : key === "p" && e.shiftKey
                      ? "fidele"
                      : key === "d"
                      ? "dupliquer"
                      : key === "i"
                        ? "informations"
                      : key === "l"
                        ? "figer"
                        : key === "\\"
                        ? "barre-laterale"
                        : key === ","
                        ? "preferences"
                        : key === "/"
                          ? "raccourcis"
                          : key === "1"
                            ? "vue-livre"
                            : key === "2"
                              ? "vue-tri"
                              : key === "3"
                                ? "vue-planches"
                                : key === "4"
                                  ? "vue-envoi"
                                  : null;
        if (chord) {
          e.preventDefault();
          fire("kbd", chord);
          return;
        }
      }
      // The destination screen has no spread under the cursor: it keeps the
      // global shortcuts and nothing else.
      if (view === "envoi" || view === "ia") return;
      // The sorting view keeps the global shortcuts, plus Enter to start
      // the keyboard review; nothing spread-bound.
      if (view === "tri") {
        if (e.key === "Enter" && album) {
          e.preventDefault();
          const entries = triEntries(album, curation, opened?.thumb_srcs ?? []);
          if (entries.length) {
            const at = triSelected
              ? entries.findIndex((x) => x.src === triSelected)
              : 0;
            setStatus(null);
            setRevue(Math.max(0, at));
          }
          return;
        }
        if (e.key === "Escape") setTriSelected(null);
        return;
      }
      if (!total || !album) return;

      if (view === "planches") {
        if ((e.key === "Backspace" || e.key === "Delete") && index >= 0) {
          e.preventDefault();
          supprimerPlanche(index);
          return;
        }
        // Escape behaves like everywhere else: it lets go of the current
        // selection instead of being swallowed.
        if (e.key === "Escape") {
          setSelected(null);
          setTriSelected(null);
          return;
        }
        // The cover is the light table's page zero: ← reaches it.
        const step = (d: number) =>
          setIndex((i) => Math.min(total - 1, Math.max(COVER, i + d)));
        if (e.key === "ArrowRight") step(1);
        if (e.key === "ArrowLeft") step(-1);
        if (e.key === "Enter") setView("livre");
        return;
      }

      if (
        e.metaKey &&
        e.shiftKey &&
        (e.key === "ArrowRight" || e.key === "ArrowLeft") &&
        selected !== null &&
        index >= 0
      ) {
        e.preventDefault();
        const to = index + (e.key === "ArrowRight" ? 1 : -1);
        if (to < 0 || to >= total) return;
        const blocked = moveBlocker(album, index, selected, to);
        if (blocked === "target_full") {
          setStatus(t("move.pleine", { n: to + 1 }));
        } else if (blocked === "target_text") {
          setStatus(t("move.texte", { n: to + 1 }));
        } else if (blocked === "source_breaks") {
          setStatus(t("move.refuse"));
        } else if (blocked === null) {
          setSelected(null);
          apply((a) => movePhoto(a, index, selected, to));
          setStatus(t("move.ok", { n: to + 1 }));
        }
        return;
      }

      // Crop keys on the selected photo: ⌥flèches déplacent le cadrage,
      // + / − zooment, 0 revient au remplissage exact.
      if (selected !== null && index >= 0) {
        const slot = album.spreads[index]?.slots[selected];
        if (slot) {
          const zoom = slot.zoom ?? 1;
          if (e.altKey && e.key.startsWith("Arrow")) {
            e.preventDefault();
            const d = 0.02;
            const [fx, fy] = slot.focal;
            const focal: [number, number] =
              e.key === "ArrowLeft"
                ? [fx - d, fy]
                : e.key === "ArrowRight"
                  ? [fx + d, fy]
                  : e.key === "ArrowUp"
                    ? [fx, fy - d]
                    : [fx, fy + d];
            apply((a) => setSlotCrop(a, index, selected, focal, zoom));
            return;
          }
          if (e.key === "+" || e.key === "=") {
            e.preventDefault();
            apply((a) => setSlotCrop(a, index, selected, slot.focal, zoom + 0.1));
            return;
          }
          if (e.key === "-" || e.key === "_") {
            e.preventDefault();
            apply((a) => setSlotCrop(a, index, selected, slot.focal, zoom - 0.1));
            return;
          }
          if (e.key === "0") {
            e.preventDefault();
            apply((a) => setSlotCrop(a, index, selected, slot.focal, 1));
            setStatus(t("zoom.remis"));
            return;
          }
        }
      }

      // Les touches de l'objet libre choisi : les flèches le poussent d'un
      // millimètre, de cinq avec ⇧, ⌫ le retire. Le pli bute ici comme il
      // bute à la souris, par la même garde ; la marge avertit dans la ligne
      // de statut. Un appui vaut un pas d'annulation.
      if (objet !== null && index >= 0) {
        const stocke = album?.spreads[index]?.objets?.[objet];
        const pas = e.shiftKey ? 5 : 1;
        const vers: Record<string, [number, number]> = {
          ArrowLeft: [-pas, 0],
          ArrowRight: [pas, 0],
          // Le repère du fichier a son y vers le haut : la flèche du haut
          // augmente y, contrairement à celle de l'écran.
          ArrowUp: [0, pas],
          ArrowDown: [0, -pas],
        };
        const d = vers[e.key];
        if (stocke && d && !e.metaKey && !e.altKey) {
          e.preventDefault();
          const g = spreadGeometry(album!);
          apply((a) => nudgeObjet(a, index, objet, d[0], d[1], g));
          const apres = nudgeObjet(album!, index, objet, d[0], d[1], g).spreads[index]
            ?.objets?.[objet];
          const hors = apres && horsMarge(apres, apres.angle ?? 0, g);
          setStatus(hors ? t("objet.marge") : null);
          return;
        }
        if (stocke && (e.key === "Backspace" || e.key === "Delete")) {
          e.preventDefault();
          setObjet(null);
          apply((a) => removeObjet(a, index, objet));
          return;
        }
      }

      if ((e.key === "Backspace" || e.key === "Delete") && selected !== null && index >= 0) {
        e.preventDefault();
        setSelected(null);
        apply((a) => removePhoto(a, index, selected));
        return;
      }
      // The proposed caption: Tab takes it, any other gesture ignores it.
      // One press, then Tab is a plain Tab again (the proposal is gone).
      // Never from a focused field: the guard above already returned.
      if (
        e.key === "Tab" &&
        !e.metaKey &&
        !e.altKey &&
        !e.ctrlKey &&
        proposition &&
        index >= 0
      ) {
        e.preventDefault();
        const p = proposition;
        apply((a) => setSpreadCaption(a, index, p));
        setStatus(t("legende.posee", { texte: p }));
        return;
      }
      // Escape lets go of whatever is held: the cell, or the free object —
      // without the second, the arrows kept nudging a block by a millimetre
      // while one believed to be turning pages.
      if (e.key === "Escape") {
        // La loupe de la visionneuse d'abord : Échap la referme, et rien
        // d'autre.
        if (feuilletage.current?.fermerLoupe()) return;
        setSelected(null);
        setObjet(null);
        return;
      }
      if (key === "p" && !e.metaKey) {
        setDrawerOpen((o) => !o);
        return;
      }
      if (key === "g" && !e.metaKey && !e.altKey && !e.ctrlKey) {
        e.preventDefault();
        fire("kbd", e.shiftKey ? "gabarit-precedent" : "gabarit-suivant");
        return;
      }
      // La feuille d'abord : si l'aperçu fidèle est à l'écran et qu'elle peut
      // tourner, elle prend la commande et changera la planche au bout de son
      // mouvement. Sinon la planche change sèchement, comme avant — c'est
      // aussi ce que reçoit un lecteur qui a demandé moins de mouvement.
      const step = (d: number) => {
        if (feuilletage.current?.tourner(d)) return;
        setIndex((i) => Math.min(total - 1, Math.max(COVER, i + d)));
      };
      switch (e.key) {
        case "ArrowRight":
        case "ArrowDown":
        case " ":
        // Page haut et Page bas font ce que fait le coin de la feuille : le
        // geste n'est jamais le seul chemin, et un clavier de portable qui
        // n'a pas de pavé les porte quand même.
        case "PageDown":
          e.preventDefault();
          step(1);
          break;
        case "ArrowLeft":
        case "ArrowUp":
        case "PageUp":
          e.preventDefault();
          step(-1);
          break;
        case "Home":
          setIndex(0);
          break;
        case "End":
          setIndex(total - 1);
          break;
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [
    total,
    apply,
    index,
    selected,
    album,
    view,
    bilan,
    revue,
    curation,
    opened,
    rescue,
    triSelected,
    fire,
    shortcuts,
    fiche,
    signaler,
    stockage,
    synchro,
    apropos,
    prefs,
    legendesOuvert,
    ouvertureAu,
    bascule,
    proposition,
  ]);

  // The sheet dies with its subject: leaving the book view, or closing the
  // album, closes it.
  useEffect(() => {
    if (view !== "livre" || !opened) setFiche(null);
  }, [view, opened]);

  // The review dies with its subject: leaving the sorting view, or rescuing
  // the last photo, closes it. There is nothing left to review.
  useEffect(() => {
    if (revue === null) return;
    const left = album
      ? triEntries(album, curation, opened?.thumb_srcs ?? []).length
      : 0;
    if (view !== "tri" || left === 0) setRevue(null);
  }, [revue, view, album, curation, opened]);

  // Hook : avant tout return anticipé (règle des hooks, app-hooks.test.ts).

  // La touche Menu et Maj+F10 ouvrent le menu contextuel de la planche : sans
  // elle, « Couleur du fond… », « Ajouter un décor… » et le reste n'existaient
  // qu'à la souris. Le gestionnaire est posé plus bas, à chaque rendu, là où
  // `surMenu` et la planche existent ; l'écouteur, lui, ne change jamais.
  const menuAuClavier = useRef<(e: KeyboardEvent) => void>(() => {});
  /** L'élément qui avait le focus à l'ouverture du menu contextuel. */
  const origineMenu = useRef<HTMLElement | null>(null);
  useEffect(() => {
    const surTouche = (e: KeyboardEvent) => menuAuClavier.current(e);
    window.addEventListener("keydown", surTouche);
    return () => window.removeEventListener("keydown", surTouche);
  }, []);

  // La démo n'a pas d'écran d'accueil : le temps que l'album d'origine
  // arrive, une page calme plutôt que l'accueil de l'app, qui clignotait.
  if (import.meta.env.VITE_DEMO === "1" && !album && !error) {
    return (
      <div className="empty" aria-busy="true">
        <p className="caption">{texteDemo("chargement")}</p>
      </div>
    );
  }

  if (surIphone && !album && reouvre) {
    return <main className="iphone-ecran" aria-busy="true" />;
  }
  if (surIphone && (!album || building)) {
    return (
      <>
        <IphoneAccueil
          building={building}
          album={album}
          onReprendre={(c) => void reprendreComposition(c)}
          erreur={error && <FaultBlock fault={error} onDismiss={() => setError(null)} />}
          onCreer={(c) =>
            void createAlbum(c.dossier, c.format, 48, RYTHME_DE_CREATION, c.titre, false, c.theme)
          }
          onAnnulerComposition={() => {
            repriseAnnulee.current = true;
            retenirAnnulation();
            void cancelBuild();
          }}
          onEffacerErreur={() => setError(null)}
          onRecent={(dir) => void openRecent(dir)}
          onOublier={(id) => setRecents(forgetRecent(id))}
          revision={revisionListe}
          onPanneau={(p) => {
            if (p === "stockage") setStockage(true);
            if (p === "apropos") setApropos(true);
            if (p === "signaler") setSignaler("bug");
          }}
        />
        {stockage && (
          <StockageView
            ouvertId={null}
            onSupprime={(id) => {
              setRecents(forgetRecent(id));
              setRevisionListe((n) => n + 1);
            }}
            onClose={() => setStockage(false)}
          />
        )}
        {apropos && (
          <AProposView
            onClose={() => setApropos(false)}
            onErreur={(e) => setError(fault(t("erreur.confidentialite"), e))}
          />
        )}
        {signaler && (
          <SignalerView
            kind={signaler}
            album={null}
            index={-1}
            selected={null}
            onClose={() => setSignaler(null)}
          />
        )}
      </>
    );
  }

  if (!album || building) {
    return (
      <>
        <Empty
          onOpen={openAlbum}
          onCreate={createAlbum}
          building={building}
          busyTitle={busyTitle}
          error={error}
          onDismissError={() => setError(null)}
          onCancelBuild={() => void cancelBuild()}
          onVoyageImporte={(r) => {
            voyageImporteRef.current = r;
          }}
          recents={inTauri ? recents : []}
          onOpenRecent={(dir) => void openRecent(dir)}
        />
        {shortcuts && <RaccourcisView onClose={() => setShortcuts(false)} />}
        {signaler && (
          <SignalerView
            kind={signaler}
            album={null}
            index={-1}
            selected={null}
            onClose={() => setSignaler(null)}
          />
        )}
        {synchro && (
          <SynchroView
            onOuvrir={(dir) => {
              setSynchro(false);
              void openRecent(dir);
            }}
            onClose={() => setSynchro(false)}
          />
        )}
        {stockage && (
          <StockageView
            ouvertId={null}
            onSupprime={(id) => setRecents(forgetRecent(id))}
            onClose={() => setStockage(false)}
          />
        )}
      {maj && bandeauMaj && (
        <MajBandeau
          version={maj.version}
          enCours={majEnCours}
          onInstaller={() => {
            setMajEnCours(true);
            maj
              .install()
              .catch((e) => {
                setMajEnCours(false);
                setError(
                  fault(t("erreur.maj"), e),
                );
              });
          }}
          onPlusTard={() => setMaj(null)}
        />
      )}
        {apropos && (
        <AProposView
          onClose={() => setApropos(false)}
          onErreur={(e) => setError(fault(t("erreur.confidentialite"), e))}
        />
      )}
        {prefs && <PrefsView onClose={() => setPrefs(false)} />}
      </>
    );
  }

  // The album emptied itself, one deletion at a time. Never a mute return
  // to the welcome screen: the way back is spelled out.
  if (total === 0) {
    return (
      <div className="empty">
        <div className="empty-block">
          <p className="kicker">Booklibre</p>
          <div className="setup">
            <h1 className="setup-heading">{t("vide.titre")}</h1>
            <p className="lede">{t("vide.lede")}</p>
            <p className="setup-actions">
              <button
                className="cta"
                autoFocus
                disabled={(hist?.past.length ?? 0) === 0}
                onClick={undo}
              >
                {t("vide.ramener")}
              </button>
              <button className="link" onClick={() => void closeAlbum()}>
                {t("vide.autre")}
              </button>
            </p>
          </div>
        </div>
      </div>
    );
  }

  if (surIphone) {
    const dir = opened?.dir ?? "";
    const panne = (error || echecEcriture) && (
      <>
        {echecEcriture && (
          <div className="warn fault" role="alert">
            <p className="fault-quoi">
              {t("iphone.nonecrit")}
              <button className="link" onClick={() => void ecrire()}>
                {t("iphone.liste.reessayer")}
              </button>
            </p>
            <details className="fault-detail">
              <summary>{t("erreur.detail")}</summary>
              <pre>{echecEcriture}</pre>
            </details>
          </div>
        )}
        {error && <FaultBlock fault={error} onDismiss={() => setError(null)} />}
      </>
    );
    const retoucher = (planche: number, depuis: Lieu | null, cell: number | null = null) => {
      const endroit = endroitValide(album, {
        planche,
        cell,
        outil: planche === COUVERTURE_LUE.planche ? "couverture" : null,
      });
      retenirLecture({ album: dir, lieu: null });
      retenirRetouche(dir, endroit);
      setLecture(null);
      setRetouche({ endroit, depuis });
    };
    if (retouche && hist) {
      return (
        <RetoucheView
          album={album}
          cle={dir}
          endroit={retouche.endroit}
          profil={printers?.find((p) => p.id === profil) ?? null}
          styleDuTheme={album.theme ? themeDe(album.theme)?.carnet : null}
          passe={hist.past.length > 0 ? (nomDuPas(album) ?? "autre") : null}
          futur={hist.future.length > 0 ? (nomDuPas(hist.future[0]) ?? "autre") : null}
          erreur={panne}
          carteVersion={carteVersion}
          onGeste={(pas, edit) => apply(edit, pas)}
          onCarte={(planche, carte, r, rapport) => ecrireCarte(planche, carte, r, rapport, "reglerCarte")}
          onAnnuler={undo}
          onRetablir={redo}
          onEndroit={(endroit) => {
            retenirRetouche(dir, endroit);
            setRetouche((r) => r && { ...r, endroit });
          }}
          onOk={async () => {
            // La fiche et la liseuse montrent la couverture que le moteur lit
            // sur le disque : elle s'écrit d'abord.
            await ecrire();
            retenirRetouche(dir, null);
            setRetouche(null);
            const planche = Math.min(retouche.endroit.planche, album.spreads.length - 1);
            enMain.current = {
              dir,
              planche: surLaCouverture(retouche.endroit.outil) ? COUVERTURE_LUE.planche : planche,
            };
            if (retouche.depuis)
              void feuilleter(
                surLaCouverture(retouche.endroit.outil)
                  ? COUVERTURE_LUE
                  : { planche, cote: planche === 0 ? "droite" : "gauche" },
                album,
                dir,
              );
          }}
        />
      );
    }
    if (lecture) {
      return (
        <Liseuse
          album={album}
          cle={lecture.cle}
          couverture={lecture.couverture}
          profil={printers?.find((p) => p.id === profil) ?? null}
          depart={lecture.depart}
          erreur={panne}
          onLieu={(lieu) => {
            enMain.current = { dir, planche: lieu.planche };
            retenirLecture({ album: dir, lieu });
          }}
          onRetoucher={(lieu) => retoucher(lieu.planche, lieu)}
          onFermer={() => {
            retenirLecture({ album: dir, lieu: null });
            setLecture(null);
          }}
        />
      );
    }
    const sortie = {
      album,
      dir,
      erreur: panne,
      ecrire,
      onVoir: (planche: number | null) =>
        void feuilleter(
          planche === null
            ? COUVERTURE_LUE
            : { planche: planche - 1, cote: planche === 1 ? "droite" : "gauche" },
          album,
          dir,
        ),
      // L'écran reste demandé dessous : « OK » y ramène, et il contrôle à nouveau.
      onRetoucher: (planche: number, cellule: number | null) => retoucher(planche - 1, null, cellule),
      sansPhoto: (planche: number, cellule: number) => removePhoto(album, planche - 1, cellule),
      appliquer: (suivant: Album) => apply(() => suivant),
    };
    if (commandeIphone) {
      return <CommanderIphone {...sortie} onAlbum={() => setCommandeIphone(false)} />;
    }
    if (exportIphone) {
      return (
        <ExportIphone
          {...sortie}
          onAlbum={() => {
            retenirExport(null);
            setExportIphone(false);
          }}
        />
      );
    }
    return (
      <IphoneAlbum
        album={album}
        dir={dir}
        depart={enMain.current.dir === dir ? enMain.current.planche : COUVERTURE_LUE.planche}
        profil={printers?.find((p) => p.id === profil) ?? null}
        erreur={panne}
        onAlbums={() => void closeAlbum()}
        onPlanche={(planche) => (enMain.current = { dir, planche })}
        onLire={(planche) =>
          void feuilleter(
            planche < 0 ? COUVERTURE_LUE : { planche, cote: planche === 0 ? "droite" : "gauche" },
            album,
            dir,
          )
        }
        onRetoucher={(planche) => retoucher(planche, null)}
        onCouverture={() => retoucher(COUVERTURE_LUE.planche, null)}
        onExporter={() => setExportIphone(true)}
        onCommander={() => {
          retenirCommande({ album: dir });
          setCommandeIphone(true);
        }}
      />
    );
  }

  if (bilan) {
    return (
      <BilanView
        bilan={bilan}
        album={album}
        curation={curation}
        variantes={variantes}
        choisie={variante}
        voyageImporte={voyageImporte}
        onOriginaux={inTauri ? apresOriginaux : undefined}
        onChoisir={(id) => void basculerVariante(id)}
        onOpen={() => setBilan(null)}
        onTri={() => {
          // Straight into the keyboard review: the link promises a review,
          // not a grid to hunt through.
          setBilan(null);
          setView("tri");
          setRevue(0);
        }}
      />
    );
  }

  const onCover = index === COVER && view === "livre";
  const spread = onCover ? null : album.spreads[Math.min(index, total - 1)];
  /** Une planche de plus ou de moins, et l'application le dit. Le clavier de
   *  l'éditeur et la feuille de l'aperçu fidèle passent tous deux par ici :
   *  ce qui change la page ne doit exister qu'une fois. */
  const allerPlanche = (sens: number) => {
    const to = index + sens;
    // La couverture est une page du livre comme une autre : la visionneuse
    // y referme le livre (1.2-c), et le clavier de l'éditeur y allait déjà.
    if (to < COVER || to >= total) return false;
    setIndex(to);
    // Le clavier vient de traverser une page sans que rien ne le dise : la
    // ligne de statut est la seule voix de l'application, et elle est vivante
    // depuis peu.
    setStatus(
      to === COVER
        ? t("planche.position.couverture")
        : t("planche.position", { n: to + 1, total }),
    );
    return true;
  };
  /**
   * Poser un objet libre sur la planche courante, et le choisir.
   *
   * Les deux boutons de la barre passent par ici. Il rassemble ce qu'une
   * naissance demande — la boîte de contenu de la page de gauche et les cases
   * photo, toutes deux en repère moteur, qui est celui d'`album.json` — et
   * laisse l'appelant dire lequel des deux contenus il pose.
   *
   * L'objet naît donc dans la boîte de page (jamais à cheval sur le pli,
   * jamais hors marge, par construction) et hors des photos quand la page a
   * de la place. Quand elle n'en a plus, il se pose quand même : refuser
   * serait un cul-de-sac, et la ligne de statut le dit.
   */
  const poser = (
    edit: (album: Album, page: Rect, photos: Rect[]) => Album,
    vise?: boolean,
    // Après une attente, l'album du moment, pas celui du clic.
    sur: Album = album,
  ) => {
    const planche = onCover ? null : sur.spreads[index];
    if (!planche) return;
    // La page collée dans la couverture ne reçoit rien (1.1-d) : la viser se
    // refuse en le disant, ne viser aucune page pose à droite.
    const droite = pageDePose(index, printers?.find((p) => p.id === profil), vise);
    if (droite === null) {
      setStatus(t("planche.collee.refus"));
      return;
    }
    const { page, photos } = gardesDePose(sur, planche, droite);
    const rang = planche.objets?.length ?? 0;
    const suivant = edit(sur, page, photos);
    apply(() => suivant);
    choisirObjet(rang);
    const pose = suivant.spreads[index]?.objets?.[rang];
    if (pose && photos.some((p) => recouvre(pose, 0, p, 0))) {
      setStatus(t("objet.pose.encombree"));
    }
  };

  /** Poser la carte des photos (C-s4) **sur une page entière**, jamais sur la
   *  planche : aucune image ne traverse le pli. La page sans photo d'abord, la
   *  droite avant la gauche (là où la composition pose « Destinations ») ;
   *  sinon la page de pose habituelle. Le rapport vient du moteur. */
  const poserCarte = async () => {
    if (!spread || carteEnRoute.current) return;
    carteEnRoute.current = true;
    const dossier = dossierRef.current;
    const i = await carteInfos(album, { source: "photos", largeur_mm: 180 });
    carteEnRoute.current = false;
    // Pendant l'attente, l'album a pu changer : la carte se pose sur celui
    // d'aujourd'hui, ou pas du tout si on est passé ailleurs.
    const actuel = histRef.current?.album;
    const planche = actuel?.spreads[index];
    if (!actuel || !planche || dossierRef.current !== dossier || indexRef.current !== index) return;
    if (!i) return;
    const droite = pageDeCarte(actuel, index, printers?.find((p) => p.id === profil));
    // Sans deux lieux, elle se pose vide : l'auteur ajoute les siens (K1).
    const rapport = i.rapport ?? 1;
    poser((a, page) => addCarte(a, index, page, rapport), droite, actuel);
  };

  /** Le clic droit sur la planche : un objet se choisit d'abord, pour que ses
   *  entrées parlent de lui ; une photo ou le papier nu n'y touchent pas. */
  const surMenu = (cible: Cible, point: { x: number; y: number }) => {
    // Le focus revient là d'où le menu l'a pris, pas sur son entrée démontée.
    origineMenu.current = document.activeElement as HTMLElement | null;
    setChoix(null);
    setDecorAu(null);
    setFondAu(null);
    if (cible.type === "objet") choisirObjet(cible.index);
    setMenu({ cible, point });
  };

  /** Le menu d'une vignette de la table : la planche se choisit d'abord, et
   *  « Recomposer cette planche » s'éteint quand le moteur dit qu'elle n'a
   *  pas de version automatique. Hors Tauri ou en échec, elle reste active,
   *  et la commande dit pourquoi comme avant. */
  const surMenuPlanche = (at: number, point: { x: number; y: number }) => {
    const s = album.spreads[at];
    if (!s) return;
    setIndex(at);
    const cible: Cible = {
      type: "planche",
      index: at,
      photos: templateCapacity(s.template) > 0,
    };
    setMenu({ cible, point });
    void originSpread(album, at).then(
      (origin) =>
        setMenu((m) =>
          m?.cible === cible ? { ...m, cible: { ...cible, origine: origin !== null } } : m,
        ),
      () => {},
    );
  };

  /** Ouvrir le choix de la réserve pour la planche affichée, et demander le
   *  classement au moteur : l'album voyage tel que l'éditeur le tient. */
  const ouvrirChoix = (mode: ModeChoix, point: { x: number; y: number }, at = index) => {
    setChoix({ mode, at, point });
    setReserve(null);
    const cellule = mode.type === "remplacer" ? mode.cell : undefined;
    void reserveClassee(album, at, cellule).then(
      (r) => setReserve(r),
      (e) => setReserve({ candidats: [], note: String(e) }),
    );
  };

  const choisirEntree = (id: EntreeId) => {
    const m = menu;
    setMenu(null);
    if (!m || !spread) return;
    const { cible, point } = m;
    switch (id) {
      case "remplacer":
        if (cible.type === "photo") ouvrirChoix({ type: "remplacer", cell: cible.cell }, point);
        return;
      case "retirer":
        if (cible.type !== "photo") return;
        if (selected === cible.cell) setSelected(null);
        apply((a) => removePhoto(a, index, cible.cell));
        return;
      case "copier":
        if (cible.type === "photo") {
          const s = spread.slots[cible.cell];
          if (!s) return;
          photoACopier.current = { src: s.src, focal: s.focal };
          document.execCommand("copy");
          photoACopier.current = null;
        } else {
          document.execCommand("copy");
        }
        return;
      case "couper":
        document.execCommand("cut");
        return;
      case "dupliquer":
        fire("menu", "dupliquer");
        return;
      case "supprimer":
        if (cible.type === "planche") {
          supprimerPlanche(cible.index);
          return;
        }
        if (cible.type !== "objet") return;
        setObjet(null);
        apply((a) => removeObjet(a, index, cible.index));
        return;
      case "reglages": {
        // Le popover du bloc est déjà ouvert sous l'objet choisi : on y
        // envoie le clavier.
        const premier = document.querySelector<HTMLElement>(
          ".objet-popover button, .objet-popover input",
        );
        premier?.focus();
        return;
      }
      case "ajouter":
        ouvrirChoix({ type: "ajouter" }, point);
        return;
      case "bloc":
        if (cible.type === "page") {
          poser((a, page, photos) => addObjet(a, index, page, photos, cible.point), cible.droite);
        }
        return;
      case "decor":
        if (cible.type === "page") setDecorAu({ cible, point });
        return;
      case "fond": {
        if (cible.type !== "page") return;
        // La page collée dans la couverture ne s'imprime pas : on le dit,
        // comme pour tout ce qu'on voudrait y poser.
        const cote = cible.droite ? "droite" : "gauche";
        // Au clavier, la page n'est pas désignée par un pointeur : le panneau offre les deux.
        if (!cible.clavier && !cotesOfferts(index, printers?.find((p) => p.id === profil)).includes(cote)) {
          setStatus(t("planche.collee.refus"));
          return;
        }
        setFondAu({ cible, point });
        return;
      }
      case "voir-original":
        if (cible.type === "photo") {
          void revelerPhoto(cible.src).catch((e) =>
            setError(fault(t("fiche.erreur.original"), e)),
          );
        }
        return;
      case "informations":
        if (cible.type === "photo") setFiche({ src: cible.src, cell: cible.cell });
        return;
      case "inserer-avant":
        if (cible.type === "planche") insererPlanche("vide", cible.index - 1);
        return;
      case "inserer-apres":
        if (cible.type === "planche") insererPlanche("vide", cible.index);
        return;
      case "ouverture":
        if (cible.type === "planche") ouvrirOuverture(cible.index);
        return;
      case "recomposer-planche":
        fire("menu", "rendre-auto");
        return;
      case "mise-en-page":
        // Comme l'entrée « Gabarit… », une fois le livre monté : le
        // sélecteur n'écoute qu'en vue livre.
        if (cible.type !== "planche") return;
        setSelected(null);
        setView("livre");
        setGabaritAOuvrir(true);
        return;
    }
  };

  menuAuClavier.current = (e) => {
    if (e.key !== "ContextMenu" && !(e.key === "F10" && e.shiftKey)) return;
    if (view !== "livre" || !spread || onCover || menu) return;
    // Un champ garde le menu du système, un panneau tient le clavier.
    const cibleDom = e.target as HTMLElement | null;
    if (cibleDom && /^(INPUT|TEXTAREA|SELECT)$/.test(cibleDom.tagName)) return;
    if (document.querySelector('[role="dialog"], .decor-panel')) return;
    const boite = document.querySelector<HTMLElement>(".media-box");
    if (!boite) return;
    e.preventDefault();
    // Le centre de la page de droite — celle où naît un objet sans cible —,
    // en pixels pour le menu et en repère moteur (origine en bas) pour la pose.
    const g = spreadGeometry(album);
    const r = boite.getBoundingClientRect();
    const point = { x: r.left + r.width * 0.75, y: r.top + r.height / 2 };
    const objetChoisi = objet !== null ? spread.objets?.[objet] : undefined;
    const photoChoisie = selected !== null ? spread.slots[selected] : undefined;
    surMenu(
      objetChoisi
        ? { type: "objet", index: objet as number }
        : photoChoisie
          ? { type: "photo", cell: selected as number, src: photoChoisie.src }
          : { type: "page", droite: true, clavier: true, point: { x: g.w * 0.75, y: g.h / 2 } },
      point,
    );
  };

  /** Un geste d'Envoi sur une photo trop petite. Le prévol lit le disque :
   *  l'album s'écrit aussitôt, sans attendre la seconde, pour que le
   *  contrôle relu voie la correction. Le geste reste une entrée
   *  d'historique, et ⌘Z le défait. */
  const appliquerDepuisEnvoi = (suivant: Album) => {
    apply(() => suivant);
    ecrivain.planifier(suivant);
    void ecrivain.maintenant();
  };

  /** Une candidate choisie dans le popover : ajoutée, remplacée, ou posée
   *  sur une planche neuve quand la planche visée n'a plus de place. */
  const choisirCandidate = (c: Parameters<typeof poserCandidate>[3]) => {
    const ch = choix;
    if (!ch) return;
    setChoix(null);
    const r = poserCandidate(album, ch.at, ch.mode, c);
    switch (r.type) {
      case "posee": {
        const reliure = printers?.find((p) => p.id === profil);
        if (casesCollees(r.album, r.at, reliure) > casesCollees(album, r.at, reliure)) {
          setStatus(t("planche.collee.refus"));
          return;
        }
        apply(() => r.album);
        setStatus(t("reserve.posee", { n: r.album.spreads[r.at].slots.length }));
        return;
      }
      case "remplacee":
        if (view === "envoi") {
          appliquerDepuisEnvoi(r.album);
          return;
        }
        apply(() => r.album);
        setStatus(t("place.remplacee"));
        return;
      case "pleine": {
        const apres = poserApres(album, ch.at, c);
        apply(() => apres.album);
        setIndex(apres.at);
        setStatus(t("reserve.posee.apres", { n: apres.at + 1 }));
        return;
      }
      case "refus":
        setStatus(t("place.doublon"));
        return;
    }
  };

  /** L'issue d'une planche pleine sans choisir encore : une planche vide
   *  après, et le choix s'y rouvre. */
  const insererApresPuisChoisir = () => {
    const ch = choix;
    if (!ch) return;
    apply((a) => insertSpread(a, ch.at, "vide"));
    setIndex(ch.at + 1);
    setStatus(t("planche.vide.inseree"));
    ouvrirChoix({ type: "ajouter" }, ch.point, ch.at + 1);
  };
  // Un échec d'écriture prend la ligne d'état et la garde, en rouge, jusqu'à
  // la prochaine écriture réussie.
  const statut = echecEcriture ? t("auto.echec", { raison: echecEcriture }) : status;
  const entries = triEntries(album, curation, opened?.thumb_srcs ?? []);
  const triEntry = entries.find((e) => e.src === triSelected) ?? null;
  const listeChapitres = chapitres(album);
  const chapitreCourant = chapitreDe(listeChapitres, index);
  const commanderOffert = import.meta.env.VITE_DEMO === "1" || (relais !== null && relais.etat !== "absent");
  /** Un chapitre se rejoint par sa première planche : en Planches on y reste,
   *  partout ailleurs on ouvre le Livre. */
  const allerAuChapitre = (debut: number) => {
    if (view !== "planches") gotoView("livre");
    setIndex(debut);
  };

  return (
    <div className={"app" + (echecEcriture ? " echec-ecriture" : "")}>
      <BandeauIA actif={iaActive} />
      {lateral && (
        <Lateral
          album={album}
          view={view}
          triCount={entries.length}
          index={index}
          onView={gotoView}
          onCouverture={() => {
            if (view !== "planches") gotoView("livre");
            setIndex(COVER);
          }}
          onChapitre={allerAuChapitre}
          chapitres={listeChapitres}
          courant={chapitreCourant}
          // Dans un navigateur (dev, démo) le panneau ne sert que par ses thèmes :
          // la liste des polices de la machine n'y existe pas.
          onPolice={inTauri || themesDuMoteur.length > 0 ? ouvrirPolice : undefined}
          onNouveau={() => void closeAlbum()}
          onOuvrir={inTauri ? undefined : openAlbum}
          virgule={langue() === "fr"}
          ia={iaOfferte()}
        />
      )}
      <div className="app-main">
      <Bar
        album={album}
        canUndo={(hist?.past.length ?? 0) > 0}
        canRedo={(hist?.future.length ?? 0) > 0}
        view={view}
        index={index}
        chapitre={chapitreCourant}
        lateral={lateral}
        onLateral={() => setLateralVoulu(!lateral)}
        onUndo={undo}
        onRedo={redo}
        onRename={(titre) => {
          apply((a) => renameAlbum(a, titre));
          setStatus(t("etat.titre.modifie"));
        }}
        onRecompose={() => void ouvrirRecomposer()}
        onTheme={inTauri || themesDuMoteur.length > 0 ? ouvrirPolice : undefined}
        themes={themesDuMoteur}
        onExporter={() => gotoView("envoi")}
        onCommander={commanderOffert ? () => (import.meta.env.VITE_DEMO === "1" ? demoRefus("commande") : gotoView("envoi")) : undefined}
      />
      {view === "tri" ? (
        <TriView
          entries={entries}
          page={album.trim_mm}
          selected={triSelected}
          onSelect={setTriSelected}
          onRescue={rescue}
          onRevue={() => {
            if (!entries.length) return;
            const at = triSelected
              ? entries.findIndex((x) => x.src === triSelected)
              : 0;
            setStatus(null);
            setRevue(Math.max(0, at));
          }}
        />
      ) : view === "ia" ? (
        <IaView titre={album.title} />
      ) : view === "envoi" ? (
        <EnvoiView
          album={album}
          printers={printers}
          profil={profil}
          onProfil={setProfil}
          onJump={(planche) => {
            setIndex(planche - 1);
            setSelected(null);
            setView("livre");
          }}
          onCouverture={(choisir) => {
            setChoixCouverture(choisir);
            raw.couverture();
          }}
          onFormat={() => void ouvrirRecomposer()}
          onVoir={(planche, cell) => {
            // Sur la planche déjà ouverte, l'effet ne repasse pas : rien à
            // garder pour lui.
            if (planche - 1 !== index) caseALOuverture.current = cell;
            setIndex(planche - 1);
            choisirCase(cell);
            setView("livre");
          }}
          onRemplacer={(planche, cell, point) =>
            ouvrirChoix({ type: "remplacer", cell }, point, planche - 1)
          }
          onRetirer={(planche, cell) =>
            appliquerDepuisEnvoi(removePhoto(album, planche - 1, cell))
          }
          reserveVide={entries.length === 0}
          exportSeul={horsCatalogue}
          onExport={() => void regenPdf()}
          onPreparerLivre={preparer}
          exporting={rendering}
          exporte={exporte}
          dirty={dirty}
          colophonPossible={album.colophon !== undefined && album.colophon !== null}
          colophonActif={hasColophon(album)}
          onColophon={(on) => void toggleColophon(on)}
          gardeActif={hasGarde(album)}
          onGarde={(on) => void toggleGarde(on)}
          policeManquante={policeInfo?.manquante ?? false}
          absents={absents}
          onFond={(f) => {
            // Enregistré comme Retirer et Remplacer : le prévol et le dossier
            // préparé lisent le disque, et l'empreinte de l'album change.
            const suivant = setFond(album, f);
            if (suivant !== album) appliquerDepuisEnvoi(suivant);
          }}
          onFeuilleter={() => {
            // L'aperçu fidèle : le même chemin que ⇧⌘P, qui rend le PDF s'il
            // a vieilli. Aucun second lecteur. Il ouvre sur la couverture
            // quand son rendu a abouti, sur la première planche sinon
            // (`envoi.ts::ouvertureDuFeuilletage`).
            setIndex(0);
            setSelected(null);
            setView("livre");
            void basculerFidele(true);
          }}
          progresExport={progresExport}
          onRendrePourApercu={rendrePourApercu}
          onApercuLien={poserApercu}
        />

      ) : view === "planches" ? (
        <PlanchesView
          album={album}
          current={index}
          onSelect={setIndex}
          onOpen={(at) => {
            setIndex(at);
            setView("livre");
          }}
          onMove={(from, to) => {
            apply((a) => moveSpread(a, from, to));
            setIndex(to);
            setStatus(t("planche.deplacee", { n: to + 1 }));
          }}
          onLock={(at) => apply((a) => toggleLock(a, at))}
          onRemove={supprimerPlanche}
          onMenu={surMenuPlanche}
          reliure={printers?.find((p) => p.id === profil) ?? null}
        />
      ) : (
        <div className="livre">
        <div className="livre-table">
        <main className="stage">
          {/* La clé rejoue l'animation d'entrée à chaque planche — sauf dans
              l'aperçu fidèle, où le tour de feuille EST la transition : la
              remonter à chaque page tuerait le mouvement au milieu, et sa
              mémoire avec. */}
          <div className="turn" key={fidele ? "fidele" : index}>
            {fidele ? (
              <ApercuFidele
                index={index}
                total={total}
                cle={pdfCle}
                album={album}
                printer={printers?.find((p) => p.id === profil) ?? null}
                couvertureRendue={couvertureRendue}
                onPlanche={allerPlanche}
                onStatut={setStatus}
                ref={feuilletage}
                onErreur={(m) =>
                  setError(fault(t("erreur.fidele"), m))
                }
              />
            ) : onCover ? (
              <CoverView
                album={album}
                printer={printers?.find((p) => p.id === profil) ?? null}
                onCover={(c) => apply((a) => setCover(a, c))}
                onFond={(f) => apply((a) => setFond(a, f))}
                onReglage={(src, r) => apply((a) => setReglage(a, src, r))}
                choixALOuverture={choixCouverture}
                onChoixOuvert={() => setChoixCouverture(false)}
                polices={polices}
                onPolices={() => {
                  if (inTauri && polices.length === 0) {
                    polices_installees().then(setPolices, () => {});
                  }
                }}
              />
            ) : (
              spread && (
                <SpreadView
                  album={album}
                  spread={spread}
                  planche={index}
                  reliure={printers?.find((p) => p.id === profil) ?? null}
                  onCollee={() => setStatus(t("planche.collee.refus"))}
                  selected={selected}
                  onSelect={choisirCase}
                  objet={objet}
                  onObjetSelect={choisirObjet}
                  onObjet={(i, rect, angle) =>
                    apply((a) => {
                      const o = a.spreads[index]?.objets?.[i];
                      if (!o) return a;
                      return setObjetEdit(a, index, i, {
                        ...o,
                        ...rect,
                        angle: angle === 0 ? undefined : angle,
                      });
                    })
                  }
                  onObjetTexte={(i, texte) =>
                    apply((a) => setObjetTexte(a, index, i, texte))
                  }
                  onObjetSupprimer={(i) => apply((a) => removeObjet(a, index, i))}
                  onObjetReglage={(i, o) => apply((a) => setObjetEdit(a, index, i, o))}
                  polices={polices}
                  policeLivre={policeInfo?.postscript ?? null}
                  onSwap={(a, b) => apply((al) => swapPhotos(al, index, a, b))}
                  onPlace={place}
                  onMenu={surMenu}
                  onCrop={(slot, focal, zoom) =>
                    apply((a) => setSlotCrop(a, index, slot, focal, zoom))
                  }
                  onCadre={(slot, cadre) =>
                    apply((a) => setSlotCadre(a, index, slot, cadre))
                  }
                  onCaption={(slot, text) =>
                    apply((a) => setSlotCaption(a, index, slot, text))
                  }
                  onSpreadCaption={(c) =>
                    apply((a) => setSpreadCaption(a, index, c))
                  }
                  proposition={proposition}
                  onText={(text) => apply((a) => setSpreadText(a, index, text))}
                  onOverflow={setOverflow}
                  onSansMarge={() => setStatus(t("planche.recadrer.pleine.status"))}
                  onPlanche={allerPlanche}
                />
              )
            )}
          </div>
        </main>
        <ContextLine
          spread={spread}
          onCover={onCover}
          selected={selected}
          objet={objet}
          fidele={fidele}
          onFidele={() => void basculerFidele()}
        />
        {!onCover && (
          <Drawer
            entries={entries}
            open={drawerOpen}
            onToggle={() => setDrawerOpen((o) => !o)}
          />
        )}
        </div>
        {!fidele && (
          <Proprietes
            album={album}
            spread={spread}
            index={index}
            onCover={onCover}
            chapitre={chapitreCourant}
            selected={selected}
            onTemplate={(tpl) => apply((a) => changeTemplate(a, index, tpl))}
            onLock={
              spread
                ? () => {
                    const was = spread.locked;
                    apply((a) => toggleLock(a, index));
                    setStatus(was ? t("planche.liberee") : t("planche.figee.status"));
                  }
                : undefined
            }
            onReglage={(src, r) => apply((a) => setReglage(a, src, r))}
            onCadre={(cell, cadre) => apply((a) => setSlotCadre(a, index, cell, cadre))}
            onVoile={(cell, voile) => apply((a) => setSlotVoile(a, index, cell, voile))}
            onInformations={() => fire("menu", "informations")}
            onRemplacer={(cell, point) => ouvrirChoix({ type: "remplacer", cell }, point)}
            onRetirer={(cell) => {
              if (selected === cell) setSelected(null);
              apply((a) => removePhoto(a, index, cell));
            }}
            onAjouterObjet={
              spread && !onCover
                ? () => poser((a, page, photos) => addObjet(a, index, page, photos))
                : undefined
            }
            onAjouterCarte={spread && !onCover && ajoutCarte ? poserCarte : undefined}
            ajoutCarte={ajoutCarte}
            objet={objet}
            carteVersion={carteVersion}
            onCarte={(carte, r, rapport) => ecrireCarte(index, carte, r, rapport)}
            onAjouterOrnement={
              spread && !onCover
                ? (o) =>
                    poser((a, page, photos) =>
                      addOrnement(a, index, page, PACK_INTERNE, o.id, rapport(o.dessin), photos),
                    )
                : undefined
            }
            onAjouterSticker={
              spread && !onCover
                ? (st) =>
                    poser((a, page, photos) =>
                      addSticker(a, index, page, st.pack, st.id, rapportSticker(st.dessin), photos),
                    )
                : undefined
            }
            onSupprimer={spread && !onCover ? () => supprimerPlanche(index) : undefined}
            reliure={printers?.find((p) => p.id === profil) ?? null}
            onFondDePage={(cote, c) => apply((a) => setFondDePage(a, index, cote, c))}
            onFondToutes={(c) => {
              apply((a) => setFondDeToutesLesPages(a, c));
              setStatus(c ? t("fond.toutes.status") : t("fond.toutes.retire.status"));
            }}
          />
        )}
        </div>
      )}
      {view === "tri" && revue !== null && entries.length > 0 && (
        <RevueView
          entries={entries}
          index={revue}
          status={statut}
          onIndex={(i) => {
            if (i >= entries.length) {
              setRevue(null);
              setStatus("Revue terminée, chaque écart est vu");
            } else {
              setStatus(null);
              setRevue(i);
            }
          }}
          onRescue={rescue}
          onClose={() => setRevue(null)}
        />
      )}
      {view === "tri" ? (
        <TriFoot
          entry={triEntry}
          status={statut}
          onRescue={rescue}
          onShowSpread={(src) => {
            const at = spreadOf(album, src);
            if (at < 0) return;
            setView("livre");
            setIndex(at);
            setTriSelected(null);
          }}
        />
      ) : view === "planches" ? (
        <PlanchesFoot
          album={album}
          index={Math.max(index, 0)}
          onSeek={setIndex}
          status={statut}
          onInsert={(kind) => insererPlanche(kind, Math.max(index, 0))}
          onOuverture={() => ouvrirOuverture(index)}
          onDuplicate={() => {
            const at = Math.max(index, 0);
            apply((a) => duplicateSpread(a, at));
            setIndex(at + 1);
          }}
          onRemove={() => supprimerPlanche(Math.max(index, 0))}
          onRemplir={() => void remplirTout()}
        />
      ) : view === "envoi" || view === "ia" ? (
        <footer className="foot envoi-foot">
          <span className="status" role="status">{statut}</span>
        </footer>
      ) : (
        <BookFoot
          album={album}
          index={index}
          total={total}
          status={statut}
          overflow={overflow}
          rendering={rendering}
          onCancelExport={() => void cancelExport()}
          onSeek={(i) => setIndex(Math.min(total - 1, Math.max(COVER, i)))}
        />
      )}
      {opened && etatRacine(opened) !== "present" && (
        <p className="warn warn-action">
          <span>
            {etatRacine(opened) === "a-revoir"
              ? t("racine.a.revoir", { dossier: opened.racine })
              : etatRacine(opened) === "incomplet"
                ? t("racine.incomplet", { n: opened.manquantes ?? 0 })
                : t("racine.introuvable", { dossier: opened.racine })}
          </span>
          <button className="cta small" onClick={() => void revoir()}>
            {t("racine.a.revoir.bouton")}
          </button>
        </p>
      )}
      {error && <FaultBlock fault={error} onDismiss={() => setError(null)} />}
      {shortcuts && <RaccourcisView onClose={() => setShortcuts(false)} />}
      {fiche && (
        <FichePhoto
          src={fiche.src}
          rect={
            spread && fiche.cell !== null && spread.slots[fiche.cell]
              ? casesDe(spread, spreadGeometry(album))[fiche.cell]
              : null
          }
          zoom={(fiche.cell !== null && spread?.slots[fiche.cell]?.zoom) || 1}
          onClose={() => setFiche(null)}
        />
      )}
      {menu && view === (menu.cible.type === "planche" ? "planches" : "livre") && (
        <MenuContextuel
          point={menu.point}
          entrees={entreesPour(menu.cible, { fiche: true })}
          onChoisir={choisirEntree}
          onFermer={() => setMenu(null)}
        />
      )}
      {choix && (view === "livre" || view === "envoi") && (
        <ChoixReserve
          point={choix.point}
          reserve={reserve}
          pleine={choix.mode.type === "ajouter" ? pleineAvant(album, choix.at) : null}
          onChoisir={choisirCandidate}
          onInsererApres={insererApresPuisChoisir}
          onFermer={() => setChoix(null)}
        />
      )}
      {decorAu && view === "livre" && (
        <PanneauAuPointeur
          point={decorAu.point}
          origine={origineMenu.current}
          onFermer={() => setDecorAu(null)}
        >
          {(ref, style) => (
            <DecorPanel
              ref={ref}
              style={style}
              themeId={album?.theme}
              onPickOrnement={(o) => {
                const { cible } = decorAu;
                setDecorAu(null);
                poser(
                  (a, page, photos) =>
                    addOrnement(a, index, page, PACK_INTERNE, o.id, rapport(o.dessin), photos, cible.point),
                  cible.droite,
                );
              }}
              onPickSticker={(st) => {
                const { cible } = decorAu;
                setDecorAu(null);
                poser(
                  (a, page, photos) =>
                    addSticker(a, index, page, st.pack, st.id, rapportSticker(st.dessin), photos, cible.point),
                  cible.droite,
                );
              }}
            />
          )}
        </PanneauAuPointeur>
      )}
      {fondAu && view === "livre" && spread && (
        <FondAuPointeur
          album={album}
          spread={spread}
          cote={fondAu.cible.droite ? "droite" : "gauche"}
          cotes={
            fondAu.cible.clavier
              ? cotesOfferts(index, printers?.find((p) => p.id === profil)).filter(
                  (c): c is "gauche" | "droite" => c !== "les-deux",
                )
              : undefined
          }
          point={fondAu.point}
          origine={origineMenu.current}
          onFond={(c, cote) => apply((a) => setFondDePage(a, index, cote, c))}
          onFermer={() => setFondAu(null)}
        />
      )}
      {bascule === "recomposer" && hist && (() => {
        const { formats, courant } = formatsDeRecomposition(
          basculeFormats,
          imprimables,
          hist.album.trim_mm,
        );
        return (
          <RecomposerView
            // Remonté à chaque liste reçue : la présélection se pose sur
            // le format de l'album quand la liste arrive.
            key={formats.map((f) => f.name).join()}
            album={hist.album}
            formats={formats}
            courant={courant}
            gardees={planchesGardees(hist.album)}
            onRecomposer={(choix) => void recompose(choix)}
            onSansRecomposer={() => void ouvrirBascule()}
            onClose={() => setBascule(false)}
          />
        );
      })()}
      {bascule === "format" && hist && (
        <BasculeView
          formats={basculeFormats}
          courant={hist.album.trim_mm}
          choisi={basculeChoisi}
          apercu={basculeApercu?.bilan ?? null}
          enCours={basculeEnCours}
          onChoisir={(f) => void apercuBascule(f)}
          onAppliquer={appliquerBascule}
          onClose={() => setBascule(false)}
        />
      )}
      {bascule === "police" && hist && (
        <PoliceView
          polices={polices}
          policeAlbum={hist.album.police ?? null}
          policeInfo={policeInfo}
          absents={absents}
          filtre={policeFiltre}
          onFiltre={setPoliceFiltre}
          onPolice={(p) => void choisirLaPolice(p)}
          onRendrePolice={rendreLaPolice}
          album={hist.album}
          themes={themesDuMoteur}
          onTheme={(id) => void changerLeTheme(id)}
          onRecomposer={() => {
            setBascule(false);
            void ouvrirRecomposer();
          }}
          surLegendes={surLegendes}
          onTailleLegendes={(taille) => styleLegendes({ taille })}
          onPoliceLegendes={(police) => styleLegendes({ police })}
          onClose={() => setBascule(false)}
        />
      )}
      {signaler && (
        <SignalerView
          kind={signaler}
          album={album}
          index={onCover ? -1 : Math.min(index, total - 1)}
          selected={selected}
          onClose={() => setSignaler(null)}
        />
      )}
      {ouvertureAu !== null && album?.spreads[ouvertureAu] && (
        <OuvertureView
          album={album}
          at={ouvertureAu}
          profil={printers?.find((p) => p.id === profil) ?? null}
          onPoser={creerOuverture}
          onClose={() => setOuvertureAu(null)}
        />
      )}
      {legendesOuvert && album && (
        <LegendesView
          reglage={album.legendes ?? null}
          enCours={lectureMentions}
          onChoisir={(c, d) => void choisirLegendes(c, d)}
          voyage={!!opened?.voyage}
          chiffres={!!album.chiffres}
          onMeteo={(m) => {
            const l = album.legendes;
            if (l) void choisirLegendes(l.contenu, l.date, m);
          }}
          onChiffres={(actif) => void poserChiffres(actif)}
          onOriginaux={inTauri ? apresOriginaux : undefined}
          onStyle={() => {
            setLegendesOuvert(false);
            ouvrirPolice();
            setSurLegendes(true);
          }}
          onClose={() => setLegendesOuvert(false)}
        />
      )}
      {synchro && (
        <SynchroView
          avant={ecrire}
          onOuvrir={(dir) => {
            setSynchro(false);
            void openRecent(dir);
          }}
          onClose={() => setSynchro(false)}
        />
      )}
      {stockage && (
        <StockageView
          ouvertId={opened?.dir ? albumId(opened.dir) : null}
          onSupprime={(id) => setRecents(forgetRecent(id))}
          onClose={() => setStockage(false)}
        />
      )}
      {maj && bandeauMaj && (
        <MajBandeau
          version={maj.version}
          enCours={majEnCours}
          onInstaller={() => {
            setMajEnCours(true);
            maj
              .install()
              .catch((e) => {
                setMajEnCours(false);
                setError(
                  fault(t("erreur.maj"), e),
                );
              });
          }}
          onPlusTard={() => setMaj(null)}
        />
      )}
      {apropos && (
        <AProposView
          onClose={() => setApropos(false)}
          onErreur={(e) => setError(fault(t("erreur.confidentialite"), e))}
        />
      )}
        {prefs && <PrefsView onClose={() => setPrefs(false)} />}
      </div>
    </div>
  );
}

/**
 * The album title, editable in place. It stayed frozen at the name of the
 * photo folder for seven sessions; a book whose title cannot be changed after
 * composition is a dead end, and the cover follows this field.
 *
 * Committed on Enter or on leaving the field, abandoned on Escape. An empty
 * name snaps back rather than leaving the book nameless: `renameAlbum`
 * refuses it, and the field must not show what the album does not carry.
 */

function TitreAlbum({
  titre,
  onRename,
}: {
  titre: string;
  onRename: (titre: string) => void;
}) {
  const [brouillon, setBrouillon] = useState(titre);
  const [edite, setEdite] = useState(false);
  // A recomposition, an undo or another album replaces the title under us.
  useEffect(() => {
    if (!edite) setBrouillon(titre);
  }, [titre, edite]);

  const valider = (el: HTMLInputElement) => {
    setEdite(false);
    // A field left with the caret at the end stays scrolled there, and a long
    // title would read from its middle for the rest of the session.
    el.scrollLeft = 0;
    if (brouillon.trim() === "" || brouillon.trim() === titre) {
      setBrouillon(titre);
      return;
    }
    onRename(brouillon);
  };

  return (
    <span className="bar-titre-boite" data-valeur={brouillon}>
    <input
      className="bar-titre"
      value={brouillon}
      aria-label={t("bar.titre.aria")}
      spellCheck={false}
      // The half-title prints this line whole, on the narrowest format: the
      // engine measures that guarantee against this number
      // (`garde.rs::TITRE_MAX`), and the field is where it is held.
      maxLength={TITRE_MAX}
      onFocus={() => setEdite(true)}
      onChange={(e) => setBrouillon(e.target.value)}
      onBlur={(e) => valider(e.currentTarget)}
      onKeyDown={(e) => {
        if (e.key === "Enter") {
          e.preventDefault();
          e.currentTarget.blur();
        } else if (e.key === "Escape") {
          e.preventDefault();
          setBrouillon(titre);
          setEdite(false);
          e.currentTarget.blur();
        }
      }}
    />
    </span>
  );
}


/**
 * A newer version exists. A banner, not a dialog: nobody asked, and nothing
 * should stand between somebody and their album. Nothing has been downloaded
 * at this point; « Plus tard » dismisses it and the next launch asks again.
 */
function MajBandeau({
  version,
  enCours,
  onInstaller,
  onPlusTard,
}: {
  version: string;
  enCours: boolean;
  onInstaller: () => void;
  onPlusTard: () => void;
}) {
  return (
    <div className="maj" role="status">
      <span className="maj-texte">
        {t("maj.dispo", { version })}
        {enCours
          ? t("maj.encours")
          : t("maj.attente")}
      </span>
      <span className="maj-actions">
        <button className="cta small" onClick={onInstaller} disabled={enCours}>
          {enCours ? t("maj.installation") : t("maj.installer")}
        </button>
        <button className="link" onClick={onPlusTard} disabled={enCours}>
          {t("maj.plus.tard")}
        </button>
      </span>
    </div>
  );
}

/**
 * The top bar says where you are and what you can do about it: the album and
 * the road down to the spread as a breadcrumb, undo and redo, then the few
 * actions that leave the editor. The views live in the sidebar. One primary
 * button, and none on Envoi, which is where it leads.
 */
function Bar({
  album,
  canUndo,
  canRedo,
  view,
  index,
  chapitre,
  lateral,
  onLateral,
  onUndo,
  onRedo,
  onRename,
  onRecompose,
  onTheme,
  themes,
  onExporter,
  onCommander,
}: {
  album: Album;
  canUndo: boolean;
  canRedo: boolean;
  view: View;
  /** La planche affichée ; -1 est la couverture. */
  index: number;
  chapitre: Chapitre | null;
  lateral: boolean;
  onLateral: () => void;
  onUndo: () => void;
  onRedo: () => void;
  onRename: (titre: string) => void;
  onRecompose: () => void;
  /** Ouvrir « Thème et police » : absent quand ni l'app ni un thème ne le permettent. */
  onTheme?: () => void;
  themes: Theme[];
  onExporter: () => void;
  /** Absent quand aucun relais n'est compilé : rien n'annonce la commande. */
  onCommander?: () => void;
  /** La limite de pages du relais, `null` tant que la table n'est pas lue. */
}) {
  const fil: string[] =
    view === "livre"
      ? [
          ...(chapitre && index >= 0 ? [chapitre.titre] : []),
          index === COVER ? t("table.couverture") : t("bar.planche.n", { n: index + 1 }),
        ]
      : [t(`bar.${view}` as const)];
  return (
    <header className={"bar" + (lateral ? "" : " sans-lateral")}>
      <button
        className="bar-ico"
        onClick={onLateral}
        aria-pressed={lateral}
        aria-keyshortcuts="Meta+Backslash"
        aria-label={t(lateral ? "lateral.masquer" : "lateral.afficher")}
        title={t(lateral ? "lateral.masquer" : "lateral.afficher")}
      >
        <IcoPanneau />
      </button>
      <nav className="bar-fil" aria-label={t("bar.fil")}>
        <h1>
          <TitreAlbum titre={album.title} onRename={onRename} />
        </h1>
        {fil.map((c, i) => (
          <span key={i} className="bar-crumb">
            <span className="bar-barre" aria-hidden="true">
              /
            </span>
            <span className={i === fil.length - 1 ? "courant" : undefined}>{c}</span>
          </span>
        ))}
      </nav>
      <span className="bar-sp" />
      <button
        className="bar-ico"
        onClick={onUndo}
        disabled={!canUndo}
        aria-label={t("bar.annuler")}
        title={t("bar.annuler.titre")}
      >
        <IcoAnnuler />
      </button>
      <button
        className="bar-ico"
        onClick={onRedo}
        disabled={!canRedo}
        aria-label={t("bar.retablir")}
        title={t("bar.retablir.titre")}
      >
        <IcoRetablir />
      </button>
      <span className="actions-sep" aria-hidden="true" />
      {onTheme && <BoutonTheme themeId={album.theme} themes={themes} onClick={onTheme} />}
      <button className="link" onClick={onRecompose} title={t("bar.recomposer.titre")}>
        {t("bar.recomposer")}
      </button>
      {view !== "envoi" && (
        <>
          {onCommander && (
            <button className="btn-second" onClick={onCommander} title={t("bar.commander.titre")}>
              {t("bar.commander")}
            </button>
          )}
          <button className="cta small" onClick={onExporter} title={t("bar.exporter.titre")}>
            {t("bar.exporter")}
          </button>
        </>
      )}
    </header>
  );
}

/**
 * The book view's context line, between the planche and its foot: which
 * template, edited badge, padlock, and the hint of the moment (crop gestures
 * on a selection, the drawer's whereabouts on the cover). Fixed height, so
 * the planche above never moves.
 */
function ContextLine({
  spread,
  onCover,
  selected,
  objet,
  fidele,
  onFidele,
}: {
  spread: Spread | null;
  onCover: boolean;
  selected: number | null;
  /** L'objet libre choisi. */
  objet?: number | null;
  /** The faithful preview is on, and the toggle that turns it off. */
  fidele: boolean;
  onFidele: () => void;
}) {
  return (
    <div className="context-line">
      {/* The one control that leaves the DOM behind. Always here, on the
          cover as on a spread: the question « est-ce vraiment ça qui va
          s'imprimer ? » is asked of every page. */}
      <button
        className={"fidele-toggle" + (fidele ? " actif" : "")}
        onClick={onFidele}
        aria-pressed={fidele}
        title={
          fidele ? t("fidele.titre.off") : t("fidele.titre.on")
        }
      >
        {fidele ? t("fidele.actif") : t("fidele.voir")}
      </button>
      {onCover ? (
        <span className="context-hint">{t("contexte.couverture")}</span>
      ) : (
        spread &&
        (() => {
          const aide =
            objet !== null && objet !== undefined
              ? // Un ornement n'a pas de champ : lui proposer le double-clic
                // serait promettre un geste qui ne fait rien. Sa boîte, elle,
                // garde ses proportions, et c'est la seule chose que la
                // phrase doit apprendre.
                spread.objets?.[objet]?.type === "ornement" ||
                spread.objets?.[objet]?.type === "sticker"
                ? t("contexte.ornement")
                : spread.objets?.[objet]?.type === "carte"
                  ? t("contexte.carte")
                  : t("contexte.objet")
              : selected !== null
                ? t("contexte.recadrage")
                : "";
          // Coupée d'une ellipse quand la barre est étroite : la phrase
          // entière reste au survol.
          return (
            <span className="context-hint" title={aide || undefined}>
              {aide}
            </span>
          );
        })()
      )}
    </div>
  );
}

/**
 * The book's foot: page-turn arrows, a ruler graduated one tick per spread
 * (chapter starts marked in accent, their caption on hover), the cover
 * tick, the position, and a fixed line for statuses. The ruler navigates
 * and nothing else: reordering lives in the Planches view, its one home.
 * Constant height, whatever shows: the spread above never moves.
 */
function BookFoot({
  album,
  index,
  total,
  status,
  overflow,
  rendering,
  onCancelExport,
  onSeek,
}: {
  album: Album;
  index: number;
  total: number;
  status: string | null;
  overflow: string | null;
  rendering: boolean;
  onCancelExport: () => void;
  onSeek: (i: number) => void;
}) {
  return (
    <footer className="foot">
      <div className="foot-nav">
        <button
          className="foot-arrow"
          onClick={() => onSeek(index - 1)}
          disabled={index <= COVER}
          aria-label={t("nav.precedente")}
          title="←"
        >
          <Chevron dir="left" />
        </button>
        <button
          className={"ruler-cover" + (index === COVER ? " current" : "")}
          onClick={() => onSeek(COVER)}
          title={t("menu.couverture")}
          aria-label={t("menu.couverture")}
        >
          <CoverGlyph />
        </button>
        <nav className="ruler" aria-label={t("nav.aller")}>
          {album.spreads.map((s, i) => (
            <button
              key={i}
              className={
                "ruler-tick" +
                (s.caption ? " chapter" : "") +
                (i === index ? " current" : "")
              }
              style={{ left: `${total > 1 ? (i / (total - 1)) * 100 : 0}%` }}
              title={(s.caption ? `${s.caption} · ` : "") + t("nav.planche", { n: i + 1 })}
              onClick={() => onSeek(i)}
            />
          ))}
          {index >= 0 && (
            <span
              className="ruler-mark"
              style={{ left: `${total > 1 ? (index / (total - 1)) * 100 : 0}%` }}
            />
          )}
        </nav>
        <button
          className="foot-arrow"
          onClick={() => onSeek(index + 1)}
          disabled={index >= total - 1}
          aria-label={t("nav.suivante")}
          title={t("nav.espace.titre")}
        >
          <Chevron dir="right" />
        </button>
        <span className="foot-pos">
          {index === COVER ? "C" : index + 1} / {total}
        </span>
      </div>
      {/* La seule voix de l'application : « Photo à la taille exacte de sa
          case », « Planche déplacée en 12 ». Vivante, donc entendue par qui
          ne la voit pas — et posée sur le conteneur, qui lui existe avant
          le message, faute de quoi certains lecteurs d'écran ne verraient
          jamais naître la région. */}
      <div className="foot-bas">
        <div className="foot-line" role="status">
          {rendering ? (
            <span className="foot-render">
              {status ?? t("export.rendu")}{" "}
              <button className="link" onClick={onCancelExport}>
                {t("export.annuler")}
              </button>
            </span>
          ) : (
            <span className={overflow && !status ? "foot-overflow" : undefined}>
              {status ?? overflow ?? ""}
            </span>
          )}
        </div>
        <LegendeQualite album={album} index={index} onSeek={onSeek} />
      </div>
    </footer>
  );
}

/** The light table's foot: insertion and spread actions on the current one. */
function PlanchesFoot({
  album,
  index,
  status,
  onInsert,
  onOuverture,
  onDuplicate,
  onRemove,
  onRemplir,
  onSeek,
}: {
  album: Album;
  index: number;
  onSeek: (i: number) => void;
  status: string | null;
  onInsert: (kind: "vide" | "texte") => void;
  onOuverture: () => void;
  onDuplicate: () => void;
  onRemove: () => void;
  onRemplir: () => void;
}) {
  const spread = album.spreads[index];
  return (
    <footer className="foot">
      <div className="foot-nav planches-actions">
        <span className="foot-pos planches-pos">
          {t("planches.pos", { n: index + 1, total: album.spreads.length })}
          {spread?.caption ? ` · ${spread.caption}` : ""}
        </span>
        <button className="link" onClick={() => onInsert("vide")} title={t("planches.apres")}>
          {t("planches.inserer.vide")}
        </button>
        <button className="link" onClick={() => onInsert("texte")} title={t("planches.apres")}>
          {t("planches.inserer.texte")}
        </button>
        <button className="link" onClick={onOuverture}>
          {t("ouverture.bouton")}
        </button>
        <button className="link" onClick={onRemplir}>
          {t("menu.remplir")}
        </button>
        <span className="actions-sep" aria-hidden="true" />
        <button className="link" onClick={onDuplicate} title="⌘D">
          {t("menu.dupliquer")}
        </button>
        <button className="link" onClick={onRemove} title="⌫">
          {t("stockage.supprimer")}
        </button>
      </div>
      <div className="foot-bas">
        <p className="foot-line" role="status">
          {status ?? t("planches.hint")}
        </p>
        <LegendeQualite album={album} index={index} onSeek={onSeek} />
      </div>
    </footer>
  );
}

/**
 * The sorting view's foot. Nothing selected: what this view is. A photo
 * selected: its name, the photo that won over it (a click shows its spread),
 * and the rescue. Same fixed height as the book's foot.
 */
function TriFoot({
  entry,
  status,
  onRescue,
  onShowSpread,
}: {
  entry: TriEntry | null;
  status: string | null;
  onRescue: (entry: TriEntry) => void;
  onShowSpread: (src: string) => void;
}) {
  return (
    <footer className="foot">
      {entry ? (
        <div className="foot-tri">
          <code className="foot-tri-name">{entry.src.split("/").pop()}</code>
          {entry.kept && (
            <button
              className="foot-winner"
              onClick={() => onShowSpread(entry.kept!)}
              title={t("tri.gardee.voir")}
            >
              <MiniThumb src={entry.kept} />
              <span>{t("tri.gardee.label")}</span>
            </button>
          )}
          <button className="cta small" onClick={() => onRescue(entry)}>
            {t("revue.repecher")}
          </button>
        </div>
      ) : (
        <div className="foot-tri muted">{t("tri.foot.vide")}</div>
      )}
      <p className="foot-line" role="status">{status ?? ""}</p>
    </footer>
  );
}

/** The pace every new album is composed at: the engine's default. The
 *  creation screen no longer asks (the difference did not show); Recomposer
 *  offers the other one. */
const RYTHME_DE_CREATION = "equilibree";

function Empty({
  onOpen,
  onCreate,
  building,
  busyTitle,
  error,
  onDismissError,
  onCancelBuild,
  onVoyageImporte,
  recents,
  onOpenRecent,
}: {
  onOpen: () => void;
  onCreate: (
    dir: string,
    format: string,
    spreads: number,
    densite: string,
    title: string | null,
    legendes: boolean,
    theme: string | null,
  ) => void;
  building: string[] | null;
  busyTitle: string | null;
  error: Fault | null;
  onDismissError: () => void;
  onCancelBuild: () => void;
  /** Le rapport d'un voyage importé, avant que sa composition ne commence. */
  onVoyageImporte: (r: RapportVoyage) => void;
  recents: RecentAlbum[];
  onOpenRecent: (dir: string) => void;
}) {
  const [tousFormats, setTousFormats] = useState<FormatPreset[]>([]);
  const [imprimables, setImprimables] = useState<string[] | null>(null);
  const [parPlanche, setParPlanche] = useState<number | null>(null);
  const [dir, setDir] = useState<string | null>(null);
  const [title, setTitle] = useState("");
  // Décochée par défaut (1.2-b) : rien n'est écrit sous les photos sans
  // qu'on l'ait demandé.
  const [legendes, setLegendes] = useState(false);
  // « Sans thème » d'abord (T-s2) : un thème est un choix, jamais un défaut.
  const [theme, setTheme] = useState<string | null>(null);
  const themesDispo = useThemes();
  const [format, setFormat] = useState("carre-21");
  const [spreads, setSpreads] = useState(48);

  // The formats Booklibre can have printed, and their geometry dumps loaded
  // ahead: the preview draws the engine's own cells, and switching format
  // should not flash the placeholder while a dump is fetched.
  useEffect(() => {
    listFormats().then((f) => {
      setTousFormats(f);
      f.forEach((preset) => void chargeGeometrieFormat(preset.w, preset.h, 0).catch(() => {}));
    }, () => {});
    formatsImprimables().then(setImprimables, () => {});
    listDensities().then((d) => {
      const r = d.find((x) => x.id === RYTHME_DE_CREATION);
      if (r) setParPlanche(r.photos_par_planche);
    }, () => {});
  }, []);
  const formats = formatsOfferts(tousFormats, imprimables);

  // The folder's survol, before any composition: its photo count and a
  // handful of miniatures the files embed (`survol.rs`). `"echec"` keeps the
  // column drawn, in flat tints, without claiming the folder is empty.
  const [survol, setSurvol] = useState<Survol | "echec" | null>(null);
  useEffect(() => {
    setSurvol(null);
    if (!dir) return;
    let vivant = true;
    survolDossier(dir).then(
      (a) => vivant && setSurvol(a),
      () => vivant && setSurvol("echec"),
    );
    return () => {
      vivant = false;
    };
  }, [dir]);

  const lu = survol !== null && survol !== "echec" ? survol : null;
  const folderName = dir?.split("/").pop() ?? "";
  const chosen = formats.find((f) => f.name === format);
  const titreVu = title.trim() || folderName;

  const pick = async () => {
    const picked = await pickPhotosFolder();
    if (!picked) return;
    setDir(picked);
    setTitle(picked.split("/").pop() ?? "");
  };

  // La photothèque du Mac. Elle n'est qu'un raccourci vers la porte
  // d'au-dessus : l'import écrit un dossier de photographies, et c'est ce
  // dossier que le formulaire de création reçoit, exactement comme s'il
  // avait été choisi au Finder.
  const [photosOuvert, setPhotosOuvert] = useState(false);
  const [etatPhotos, setEtatPhotos] = useState<EtatPhotos | null>(null);
  const [albumPhotos, setAlbumPhotos] = useState<AlbumPhotos | null>(null);
  const [dossierImport, setDossierImport] = useState("");
  const [progresImport, setProgresImport] = useState<[number, number] | null>(null);
  const [rapport, setRapport] = useState<RapportImport | null>(null);
  const [erreurImport, setErreurImport] = useState<string | null>(null);

  // Sondé une fois, au montage : hors macOS l'état est « indisponible » et le
  // lien ne s'affiche jamais. Proposer une photothèque Apple sur Windows
  // serait une porte qui ne mène nulle part.
  useEffect(() => {
    etatBibliotheque().then(setEtatPhotos, () => {});
  }, []);
  const photosPossible = etatPhotos !== null && etatPhotos.etat !== "indisponible";

  // Importer un voyage Polarsteps : hors version App Store. Le dossier écrit,
  // la composition suit d'elle-même et le bilan dit ce qui a été laissé.
  const [voyageOuvert, setVoyageOuvert] = useState(false);
  const voyageImporte = (r: RapportVoyage) => {
    setVoyageOuvert(false);
    onVoyageImporte(r);
    onCreate(r.dossier, "carre-21", 48, RYTHME_DE_CREATION, r.titre, false, null);
  };

  const ouvrirPhotos = async () => {
    setPhotosOuvert(true);
    setRapport(null);
    setErreurImport(null);
    setAlbumPhotos(null);
    setEtatPhotos(await etatBibliotheque());
  };

  const autoriserPhotos = async () => {
    // Bloque le temps que macOS pose sa question et que l'utilisateur
    // réponde. Il n'y a rien à afficher entre les deux.
    setEtatPhotos(await demanderAcces());
  };

  const choisirAlbumPhotos = async (a: AlbumPhotos) => {
    setAlbumPhotos(a);
    setErreurImport(null);
    setDossierImport(await dossierPropose(a.nom));
  };

  const lancerImport = async () => {
    if (!albumPhotos) return;
    setProgresImport([0, albumPhotos.photos]);
    setErreurImport(null);
    try {
      const issue = await tenterImport(() =>
        importerAlbum(albumPhotos.id, dossierImport, false, (f, n) => setProgresImport([f, n])),
      );
      if ("erreur" in issue) {
        setErreurImport(issue.erreur);
        return;
      }
      const r = issue.rapport;
      setRapport(r);
      // Rien ne passe sous silence : tant qu'une photographie manque, l'écran
      // reste et le dit. Sinon on enchaîne directement sur la création.
      if (r.importees > 0 && r.absentes_du_mac.length === 0 && r.echecs.length === 0) {
        entrerDansLaCreation(r);
      }
    } finally {
      setProgresImport(null);
    }
  };

  const entrerDansLaCreation = (r: RapportImport) => {
    setPhotosOuvert(false);
    setDir(r.dossier);
    setTitle(r.album);
  };

  return (
    <div className="empty">
      <div className={"empty-block" + (dir || building ? " wide" : "")}>
        <p className="kicker marque">
          <MarqueBooklibre />
          Booklibre
        </p>

        {!dir && !building && !photosOuvert && !voyageOuvert && (
          <>
            <h1>
              {t("accueil.titre")
                .split("\n")
                .map((l, i) => (i === 0 ? l : [<br key={i} />, l]))}
            </h1>
            <p className="lede">{t("accueil.lede")}</p>
            <div className="accueil-portes">
              <button className="cta" onClick={() => void pick()}>
                {t("accueil.choisir")}
              </button>
              {photosPossible && (
                <button className="btn-second accueil-photos" onClick={() => void ouvrirPhotos()}>
                  {t("photos.titre")}
                </button>
              )}
              {voyageOffert() && (
                <button className="btn-second accueil-photos" onClick={() => setVoyageOuvert(true)}>
                  {t("voyage.entree")}
                </button>
              )}
            </div>
            <p className="hint">
              <button className="link" onClick={onOpen}>
                {t("accueil.ou.ouvrir")}
              </button>{" "}
              (<kbd>⌘</kbd> <kbd>O</kbd>)
            </p>
            {recents.length > 0 && (
              <div className="recents">
                <h2 className="recents-title">{t("accueil.recents")}</h2>
                <ul className="recents-list">
                  {recents.map((r) => (
                    <li key={r.dir}>
                      <button
                        className="recent"
                        onClick={() => onOpenRecent(r.dir)}
                        title={r.dir}
                      >
                        <span className="recent-nom">{r.title}</span>
                        <span className="recent-dir">{r.dir}</span>
                      </button>
                    </li>
                  ))}
                </ul>
              </div>
            )}
          </>
        )}

        {!dir && !building && voyageOuvert && (
          <VoyageImport onImporte={voyageImporte} onRetour={() => setVoyageOuvert(false)} />
        )}

        {!dir && !building && photosOuvert && etatPhotos && (
          <div className="photos-import">
            <h1 className="setup-heading">{t("photos.titre")}</h1>

            {cleDeLetat(etatPhotos) && (
              <p className="lede">
                {etatPhotos.etat === "injoignable"
                  ? etatPhotos.chemin
                    ? t("photos.injoignable", { chemin: etatPhotos.chemin })
                    : t("photos.injoignable.sans.chemin")
                  : t(cleDeLetat(etatPhotos)!)}
              </p>
            )}

            {etatPhotos.etat === "a-demander" && (
              <button className="cta" onClick={() => void autoriserPhotos()}>
                {t("photos.demander.bouton")}
              </button>
            )}

            {etatPhotos.etat === "lisible" && !albumPhotos && (
              <ul className="recents-list">
                {etatPhotos.albums.map((a) => (
                  <li key={a.id}>
                    <button
                      className="recent"
                      onClick={() => void choisirAlbumPhotos(a)}
                    >
                      <span className="recent-nom">{a.nom}</span>
                      <span className="recent-dir">
                        {t("photos.compte", { n: a.photos })}
                        {a.intelligent ? ` \u00b7 ${t("photos.intelligent")}` : ""}
                      </span>
                    </button>
                  </li>
                ))}
              </ul>
            )}

            {albumPhotos && !rapport && (
              <>
                <p className="setup-folder">
                  {t("photos.dossier")} <code>{dossierImport}</code>
                </p>
                {progresImport ? (
                  <p className="lede" role="status">
                    {t("photos.import.encours", {
                      fait: progresImport[0],
                      total: progresImport[1],
                    })}
                  </p>
                ) : (
                  <>
                    {erreurImport && (
                      <p className="lede" role="alert">
                        {t("photos.import.echec", { raison: erreurImport })}
                      </p>
                    )}
                    <button className="cta" onClick={() => void lancerImport()}>
                      {t("photos.importer", { n: albumPhotos.photos })}
                    </button>
                  </>
                )}
              </>
            )}

            {rapport && (
              <>
                {rapport.absentes_du_mac.length > 0 && (
                  <p className="lede">
                    {t("photos.absentes", { n: rapport.absentes_du_mac.length })}
                  </p>
                )}
                {rapport.echecs.length > 0 && (
                  <p className="lede">
                    {t("photos.echecs", { n: rapport.echecs.length })}
                  </p>
                )}
                <button className="cta" onClick={() => entrerDansLaCreation(rapport)}>
                  {t("photos.continuer")}
                </button>
              </>
            )}

            <p className="hint">
              <button className="link" onClick={() => setPhotosOuvert(false)}>
                {t("photos.retour")}
              </button>
            </p>
          </div>
        )}

        {(dir || building) && (
          <div className="setup-layout">
            {dir && !building && (
              <form
                className="setup"
                onSubmit={(e) => {
                  e.preventDefault();
                  onCreate(
                    dir,
                    format,
                    spreads,
                    RYTHME_DE_CREATION,
                    title.trim() || null,
                    legendes,
                    theme && themeDe(theme) ? theme : null,
                  );
                }}
              >
                <h1 className="setup-heading">{t("setup.nouvel")}</h1>
                <p className="setup-folder">
                  <code>{dir}</code>
                  <button type="button" className="link" onClick={() => void pick()}>
                    {t("setup.changer.dossier")}
                  </button>
                </p>

                <div className="setup-duo">
                  <label className="setup-field">
                    <span className="setup-label">{t("setup.titre")}</span>
                    <input
                      className="setup-input"
                      value={title}
                      onChange={(e) => setTitle(e.target.value)}
                      placeholder={folderName}
                      autoFocus
                    />
                  </label>
                  <label className="setup-field">
                    <span className="setup-label">{t("setup.planches")}</span>
                    <span className="setup-spreads">
                      <input
                        className="setup-input narrow"
                        type="number"
                        min={8}
                        max={200}
                        value={spreads}
                        onChange={(e) => setSpreads(Number(e.target.value) || 48)}
                      />
                      <span className="setup-hint">
                        {t("setup.pages", { n: spreads * 2 })}
                      </span>
                    </span>
                  </label>
                </div>

                <div className="setup-field">
                  <span className="setup-label">{t("setup.format")}</span>
                  <div className="format-cards">
                    {formats.map((f) => (
                      <FormatCard
                        key={f.name}
                        f={f}
                        active={f.name === format}
                        onPick={() => setFormat(f.name)}
                      />
                    ))}
                  </div>
                </div>

                {themesDispo.length > 0 && (
                  <fieldset className="setup-field setup-theme">
                    <legend className="setup-label">{t("setup.theme")}</legend>
                    <p className="setup-hint">{t("setup.theme.note")}</p>
                    <ThemeChoix
                      nom="theme-creation"
                      themes={themesDispo}
                      choisi={theme}
                      onChoisir={setTheme}
                      apercu={(th) => (
                        <ApercuThemeCreation
                          theme={th}
                          photos={(lu?.miniatures ?? []).map((m) => ({ url: m.url, ratio: m.w / m.h }))}
                          titre={titreVu || t("compo.album.defaut")}
                          ratio={chosen ? chosen.w / chosen.h : 1}
                        />
                      )}
                    />
                  </fieldset>
                )}

                <label className="setup-case">
                  <input
                    type="checkbox"
                    checked={legendes}
                    onChange={(e) => setLegendes(e.target.checked)}
                  />
                  <span>
                    <span className="setup-case-nom">{t("setup.legendes")}</span>
                    <span className="setup-case-note">{t("setup.legendes.note")}</span>
                  </span>
                </label>

                <p className="setup-actions">
                  <button className="cta" type="submit">
                    {t("setup.composer")}
                  </button>
                  <button type="button" className="link" onClick={() => setDir(null)}>
                    {t("setup.annuler")}
                  </button>
                </p>
              </form>
            )}

            {building && (
              <div className="setup">
                <h1 className="setup-heading">
                  {busyTitle
                    ? t("compo.recomposition", { titre: busyTitle })
                    : t("compo.composition", {
                        titre: title.trim() || folderName || t("compo.album.defaut"),
                      })}
                </h1>
                <BuildProgress lines={building} onCancel={onCancelBuild} />
                <p className="setup-hint">
                  {busyTitle ? t("compo.hint.recomp") : t("compo.hint.compo")}
                </p>
              </div>
            )}

            {dir && chosen && (
              <LivreAVenir
                format={chosen}
                titre={titreVu}
                survol={survol}
                planches={spreads}
                parPlanche={parPlanche}
              />
            )}
          </div>
        )}

        {error && <FaultBlock fault={error} onDismiss={onDismissError} />}
      </div>
    </div>
  );
}

/**
 * The right column of the creation screen, drawn as soon as a folder is
 * chosen: a small cover (the photo we would propose, the title as it is
 * typed), the format viewer filled with the folder's own miniatures, and
 * three lines saying what the book will hold. Every number is an estimate
 * of what the Composer does, and says so.
 */
function LivreAVenir({
  format,
  titre,
  survol,
  planches,
  parPlanche,
}: {
  format: FormatPreset;
  titre: string;
  survol: Survol | "echec" | null;
  planches: number;
  parPlanche: number | null;
}) {
  const lu = survol !== null && survol !== "echec" ? survol : null;
  const miniatures = lu?.miniatures ?? [];
  const couverture = couvertureProposee(miniatures);
  const interieur = miniatures
    .filter((v) => v !== couverture)
    .map((v) => ({ url: v.url, ratio: v.w / v.h }));
  const estimation =
    lu && parPlanche !== null
      ? estimerLivre({ photos: lu.photos, petit: lu.petit, planches, parPlanche })
      : null;
  return (
    <aside className="setup-livre" aria-label={t("setup.livre.nom")}>
      <CouvertureProposee format={format} url={couverture?.url ?? null} titre={titre} />
      <VisionneuseFormat format={format} vignettes={interieur} titre={titre} />
      <ul className="setup-chiffres" role="status">
        {survol === null && <li>{t("setup.dossier.lecture")}</li>}
        {lu && lu.photos === 0 && <li>{t("setup.dossier.vide")}</li>}
        {lu && lu.photos > 0 && (
          <>
            <li>
              {t(lu.photos === 1 ? "setup.dossier.photo" : "setup.dossier.photos", {
                n: lu.photos,
              })}
            </li>
            {estimation && (
              <>
                <li>{t("setup.livre.photos", { n: estimation.photos })}</li>
                <li>
                  {t("setup.livre.planches", {
                    planches: estimation.planches,
                    pages: estimation.pages,
                  })}
                </li>
              </>
            )}
          </>
        )}
      </ul>
    </aside>
  );
}

/** The front cover, small, at the format's proportions: the proposed photo
 *  over the title. The screen says « aperçu »: the Composer picks its own. */
function CouvertureProposee({
  format,
  url,
  titre,
}: {
  format: FormatPreset;
  url: string | null;
  titre: string;
}) {
  const h = 150;
  const w = (format.w / format.h) * h;
  return (
    <figure className="setup-couverture">
      <div className="setup-couverture-plat" style={{ width: w, height: h }}>
        {url ? (
          <img className="setup-couverture-photo" src={url} alt="" />
        ) : (
          <span className="setup-couverture-photo aplat" />
        )}
        <span className="setup-couverture-titre">{titre || t("compo.album.defaut")}</span>
      </div>
      <figcaption className="setup-hint">{t("setup.couverture.apercu")}</figcaption>
    </figure>
  );
}

function BuildProgress({
  lines,
  onCancel,
}: {
  lines: string[];
  onCancel: () => void;
}) {
  const { pct, label } = buildStage(lines);
  const log = lines.filter((l) => !/^analyze: \d+\/\d+$/.test(l)).slice(-6);
  return (
    <div className="build">
      <div
        className="build-bar"
        role="progressbar"
        aria-valuenow={Math.round(pct)}
        aria-valuemin={0}
        aria-valuemax={100}
      >
        <span style={{ width: `${pct}%` }} />
      </div>
      <p className="build-stage">
        <span key={label} className="build-stage-label">
          {label}
        </span>
        <span className="build-actions">
          <button
            className="link"
            type="button"
            onClick={onCancel}
            title={t("compo.arreter.titre")}
          >
            {t("setup.annuler")}
          </button>
          <span className="build-pct">{Math.round(pct)} %</span>
        </span>
      </p>
      <details className="build-details">
        <summary>{t("compo.details")}</summary>
        <pre className="buildlog">
          {log.length ? log.join("\n") : t("compo.lecture")}
        </pre>
      </details>
    </div>
  );
}
