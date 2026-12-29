// Single door to the backend. Inside the Tauri window it is the IPC; inside a
// plain browser it is the dev album server declared in vite.config.ts, which
// serves the exact same two things from a folder on disk. That fallback is how
// the book view gets checked without rebuilding the Rust side.

import type { Reperes } from "./ouverture";
import { invoke } from "@tauri-apps/api/core";
import { ajouterCartes, CarteDessinee, DemandeCarte, InfosCarte, setCartes, Ville } from "./carte";
import { Ornement, setOrnements } from "./ornement";
import { Sticker, setStickers, setStickersConnus } from "./sticker";
import { setThemes, themeDe, type Faces, type Theme } from "./theme";
import { adresseDeFaceWeb, adresseDeFamilleWeb, facesWebDuTheme } from "./themeWeb";
import { Album, Discard, Legendes, OpenedAlbum, Police, Spread } from "./album";
import type { BilanComposition } from "./voyage";

import { albumDOrigine, texteDemo } from "./demo";
import { Dump, setGeometrie, setGeometrieFormat } from "./geometrie";
import { Lang, langue, t } from "./i18n";
import type { CommandeVue, Finition, LivreOuvert, Mode, Prix, Progres } from "./commande";
import type { VueApercu } from "./apercu";
import { saveurMas } from "./saveur";
import { surIphone } from "./iphone";

export const inTauri =
  typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

/** Native folder picker. In the browser, the dev server's folder is implied. */
export async function pickAlbumFolder(): Promise<string | null> {
  if (!inTauri) return "__dev__";
  return pickFolder("Choisir un dossier d’album");
}

/** Native folder picker for a folder of photos to compose from. In the
 *  browser the whole creation flow runs against the dev album, so any
 *  readable path does; it only feeds the title and the folder line. */
export async function pickPhotosFolder(): Promise<string | null> {
  if (!inTauri) return "~/Photos/corse-2013";
  return pickFolder("Choisir un dossier de photos");
}

async function pickFolder(title: string, defaultPath?: string): Promise<string | null> {
  const { open } = await import("@tauri-apps/plugin-dialog");
  const picked = await open({ directory: true, multiple: false, title, defaultPath });
  return typeof picked === "string" ? picked : null;
}

/** La version App Store ne lit plus le dossier de photos de l'album : la
 *  personne le rechoisit, le choix s'ouvrant sur l'ancien chemin, et l'album
 *  se rouvre. Null quand elle renonce. */
export async function revoirDossier(ancien: string): Promise<OpenedAlbum | null> {
  if (!inTauri) return null;
  const choisi = await pickFolder(t("racine.a.revoir.titre"), ancien);
  if (choisi === null) return null;
  return invoke<OpenedAlbum>("revoir_dossier", { chemin: choisi });
}

export type FormatPreset = { name: string; w: number; h: number; about: string };

/** Page format presets, from the engine. A static mirror serves the browser
 *  harness so the creation screen can be worked on without the shell. */
export async function listFormats(): Promise<FormatPreset[]> {
  if (!inTauri) return DEV_FORMATS;
  return invoke<FormatPreset[]>("list_formats");
}

const DEV_FORMATS: FormatPreset[] = [
  { name: "carre-21", w: 210, h: 210, about: "carré 21 × 21, le format d’album courant" },
  { name: "carre-29", w: 294, h: 294, about: "carré 29 × 29, grand format de table" },
  { name: "carre-30", w: 300, h: 300, about: "carré 30 × 30, grand format de table" },
  { name: "portrait-a4", w: 210, h: 297, about: "A4 portrait" },
  { name: "paysage-a4", w: 297, h: 210, about: "A4 paysage" },
  { name: "portrait-lettre", w: 216, h: 280, about: "portrait 21,6 × 28, le format Lettre" },
  { name: "paysage-lettre", w: 280, h: 216, about: "paysage 28 × 21,6, le format Lettre" },
  { name: "portrait-a5", w: 148, h: 210, about: "A5 portrait, petit format" },
  { name: "paysage-a5", w: 210, h: 148, about: "A5 paysage, petit format" },
  { name: "paysage-28x21", w: 280, h: 210, about: "paysage 28 × 21" },
  { name: "portrait-20x25", w: 203.2, h: 254, about: "portrait 20 × 25, le 8 × 10 pouces" },
];

/** The formats Booklibre can have printed (`printer::formats_imprimables`),
 *  the only ones the creation screen offers. Mirrored for the browser
 *  harness like the formats themselves. */
export async function formatsImprimables(): Promise<string[]> {
  if (!inTauri) return DEV_IMPRIMABLES;
  return invoke<string[]>("formats_imprimables");
}

const DEV_IMPRIMABLES = [
  "carre-21",
  "carre-29",
  "portrait-a4",
  "paysage-a4",
  "portrait-lettre",
  "paysage-lettre",
  "portrait-a5",
  "paysage-a5",
];

/** The miniature a photo embeds, oriented, as a data URL (`survol.rs`).
 *  Never the album's thumbnail cache, which does not exist yet. */
export type Miniature = { src: string; w: number; h: number; url: string };

/** The creation screen's survol of a photo folder, before any composition. */
export type Survol = { photos: number; petit: boolean; miniatures: Miniature[] };

/** Count a folder's photos and read a handful of miniatures, never an
 *  original. In the browser, the dev album's photo folder stands in for
 *  whatever was "picked". */
export async function survolDossier(dir: string): Promise<Survol> {
  if (!inTauri) {
    const res = await fetch("/__dev/survol");
    if (!res.ok) throw new Error(await res.text());
    return res.json();
  }
  return invoke<Survol>("survol_dossier", { dir });
}

/** The theme preview's photographs, read from the originals: slower than the
 *  survol, so asked after it. None in the browser, which keeps its own. */
export async function photosDossier(dir: string): Promise<Miniature[]> {
  return inTauri ? invoke<Miniature[]>("photos_dossier", { dir }) : [];
}

/** A composition pace offered at the first build, as the engine names it. */
export type DensitePreset = {
  id: string;
  nom: string;
  about: string;
  /** Photos per spread on average, for the small preview beside it. */
  photos_par_planche: number;
};

/** The composition pace, from the engine. Mirrored for the browser harness
 *  the way the formats are, so the creation screen works without the shell. */
export async function listDensities(): Promise<DensitePreset[]> {
  if (!inTauri) return DEV_DENSITES;
  return invoke<DensitePreset[]>("list_densities");
}

const DEV_DENSITES: DensitePreset[] = [
  {
    id: "equilibree",
    nom: "Équilibrée",
    about:
      "Deux à quatre photos, avec des mosaïques de temps en temps. Le rythme par défaut.",
    photos_par_planche: 3.2,
  },
];

/** The three counts only the engine knows at the end of a build; the
 *  discard detail comes from curation.json. Shown once, before the book. */
export type BuildBilan = {
  photos_scanned: number;
  photos_kept: number;
  chapters: number;
  /** Photos the composer left in the reserve, no cell printing them at
   *  250 ppi. Absent from an older engine: read as zero. */
  trop_petites?: number;
  /** Titles of the chapters those photos emptied, empty when untitled. */
  chapitres_vides?: string[];
  /** Ce que la composition d'un voyage a fait de ses étapes (P-s3). Absent
   *  pour un dossier ordinaire. */
  voyage?: BilanComposition | null;
};

/** One proposal composed beside the album, as the creation screen shows it. */
export type VarianteResume = {
  /** Handle: `album.<id>.json` on disk. Empty for the one asked for. */
  id: string;
  nom: string;
  about: string;
  /** The pace it was composed at, by id: what the English screen words
   *  « autre-rythme » from (`moteur.ts`). Absent from an older engine. */
  densite?: string;
  planches: number;
  photos: number;
  /** Three photo sources spread across the book, for the thumbnails. */
  apercu: string[];
};

export type BuiltAlbum = {
  opened: OpenedAlbum;
  bilan: BuildBilan;
  variantes: VarianteResume[];
};

/** Swap in one of the proposals composed beside the album. Reversible until
 *  the first save, which takes the unchosen ones off the disk. */
export async function chooseVariante(id: string): Promise<OpenedAlbum> {
  if (!inTauri) {
    throw new Error(
      "Les propositions vivent dans le dossier de l’album, que le serveur de dev ne sert qu’une fois.",
    );
  }
  const opened = await invoke<OpenedAlbum>("choose_variante", { id });
  await chargeGeometrie();
  return opened;
}

/** Build an album from a photo folder, then open it. Long: seconds cold. */
export async function buildAlbum(
  photosDir: string,
  format: string,
  spreads: number,
  title: string | null,
  legendes: Legendes | null = null,
  /** Le thème choisi à la création, `null` pour « Sans thème » (T-s2). */
  theme: string | null = null,
): Promise<BuiltAlbum> {
  if (!inTauri) {
    const built = await devBuild();
    await chargeGeometrie();
    return built;
  }
  const built = await invoke<BuiltAlbum>("build_album_from_folder", {
    photosDir,
    // Les mots du livre (garde, colophon, chapitres) dans la langue de
    // l'interface qui compose. Un album déjà composé garde les siens.
    langue: langue(),
    format,
    spreads,
    title,
    legendes,
    theme,
  });
  await chargeGeometrie();
  return built;
}

/** The album already composed from this photo folder, if any: its folder,
 *  for the creation screen to offer reopening it rather than composing a
 *  second one beside it. Null in the browser harness, which has one album. */
export async function albumExistant(photosDir: string): Promise<string | null> {
  if (!inTauri) return null;
  return invoke<string | null>("album_existant", { photosDir });
}

/** Une photo choisie qui n'est pas arrivée dans l'app, et pourquoi. */
export type EchecArrivage = { nom: string; motif: string };

/** Les photos choisies sur l'iPhone, rangées dans un dossier de l'app
 *  (`booklibre_core::arrivage`). `titre` : « Juin 2019 », `null` sans date. */
export type Arrivage = {
  dossier: string;
  photos: number;
  titre: string | null;
  periode: string | null;
  lieux: number;
  datees: number;
  echecs: EchecArrivage[];
};

/** `annule` : la personne a refermé le sélecteur, ou arrêté la copie. */
export type ReponseArrivage = {
  annule: boolean;
  arrivage: Arrivage | null;
  echecs: EchecArrivage[];
};
const CHOIX_ANNULE: ReponseArrivage = { annule: true, arrivage: null, echecs: [] };

export type SourcePhotos = "phototheque" | "fichiers";

const FAUX_ARRIVAGE: Arrivage = {
  dossier: "__dev__",
  photos: 89,
  titre: "Juin 2019",
  periode: "juin 2019",
  lieux: 4,
  datees: 89,
  echecs: [],
};
let fauxAnnule = false;

/** Montre le sélecteur du système, copie les originaux et les range. Au
 *  harnais, 89 photos arrivent en deux secondes. */
export async function arrivageChoisir(
  source: SourcePhotos,
  jeton: string,
  progres: (fait: number, total: number) => void,
): Promise<ReponseArrivage> {
  if (!inTauri) {
    fauxAnnule = false;
    for (let i = 1; i <= FAUX_ARRIVAGE.photos; i += 1) {
      if (fauxAnnule) return CHOIX_ANNULE;
      progres(i, FAUX_ARRIVAGE.photos);
      await new Promise((r) => setTimeout(r, 22));
    }
    return { annule: false, arrivage: FAUX_ARRIVAGE, echecs: [] };
  }
  return suivreCopie("arrivage_choisir", { source, langue: langue(), jeton }, progres);
}

/** La suite du choix `jeton`, lancé avant qu'iOS ne recharge la page. */
export async function arrivageReprendre(
  jeton: string,
  progres: (fait: number, total: number) => void,
): Promise<ReponseArrivage> {
  if (!inTauri) return CHOIX_ANNULE;
  return suivreCopie("arrivage_reprendre", { jeton }, progres);
}

/** Attend la fin d'une composition lancée avant qu'iOS ne recharge la page.
 *  Rend ce qui l'a fait échouer, une seule fois, ou `null`. */
export async function compositionAttendre(): Promise<string | null> {
  return inTauri ? invoke<string | null>("composition_attendre") : null;
}

/** Une ligne de l'accueil de l'iPhone (`booklibre_core::accueil::Ligne`). */
export type LigneAccueil = {
  id: string;
  dossier: string;
  titre: string;
  format: [number, number] | null;
  pages: number;
  photos: number;
  fond: string | null;
  /** Secondes depuis 1970. */
  modifie: number;
  /** La photo de couverture a sa vignette : la première peut la montrer. */
  vignette: boolean;
  probleme: string | null;
};

/** Ce qu'une suppression emporte : des copies de photos, ou aucune quand un
 *  autre album y puise encore. */
export type Effacement = { copies: number; octets: number; dedans: number };

const fauxSupprimes = new Set<string>();

export async function accueilLister(): Promise<LigneAccueil[]> {
  if (inTauri) return invoke<LigneAccueil[]>("accueil_lister");
  const res = await fetch("/__dev/accueil");
  if (!res.ok) throw new Error(await res.text());
  const lignes = (await res.json()) as LigneAccueil[];
  return lignes.filter((l) => !fauxSupprimes.has(l.id));
}

/** Le PDF d'une page : la première de l'album, à rogner de son fond perdu. */
export async function accueilPremiere(id: string): Promise<ArrayBuffer> {
  if (inTauri) return invoke<ArrayBuffer>("accueil_premiere", { id });
  const res = await fetch(`/__dev/premiere?id=${encodeURIComponent(id)}`);
  if (!res.ok) throw new Error(await res.text());
  return res.arrayBuffer();
}

export async function accueilEffacement(id: string): Promise<Effacement> {
  if (inTauri) return invoke<Effacement>("accueil_effacement", { id });
  return { copies: 89, octets: 312_000_000, dedans: 0 };
}

/** Supprime l'album et ses copies de photos. Au harnais, la ligne seule. */
export async function accueilSupprimer(id: string): Promise<void> {
  if (inTauri) await invoke("accueil_supprimer", { id });
  else fauxSupprimes.add(id);
}

async function suivreCopie(
  commande: string,
  args: Record<string, unknown>,
  progres: (fait: number, total: number) => void,
): Promise<ReponseArrivage> {
  const { listen } = await import("@tauri-apps/api/event");
  const off = await listen<{ fait: number; total: number }>("arrivage:progres", (e) =>
    progres(e.payload.fait, e.payload.total),
  );
  try {
    return await invoke<ReponseArrivage>(commande, args);
  } finally {
    off();
  }
}

/** Arrête la copie en cours ; `arrivageChoisir` rend alors un choix annulé. */
export async function arrivageAnnuler(): Promise<void> {
  if (!inTauri) {
    fauxAnnule = true;
    return;
  }
  await invoke("arrivage_annuler");
}

let ecran: Promise<unknown> = Promise.resolve();
/** Cache ou rend la barre d'état de l'iPhone. À la file : deux demandes
 *  rapprochées (la page qui démarre, puis le feuilletage) gardent leur ordre. */
export function barreEtat(cachee: boolean): void {
  if (!inTauri || !surIphone) return;
  ecran = ecran.then(() => invoke("barre_etat", { cachee })).catch(() => {});
}

/** Laisse tourner l'écran de l'iPhone, ou le ramène debout. L'app n'a qu'un
 *  écran qui tourne : le feuilletage. Même file que la barre d'état. */
export function orientationLibre(libre: boolean): void {
  if (!inTauri || !surIphone) return;
  ecran = ecran.then(() => invoke("orientation", { libre })).catch(() => {});
}

/** Efface les photos copiées d'un choix auquel on renonce avant de composer. */
export async function arrivageAbandonner(dossier: string): Promise<void> {
  if (!inTauri) return;
  await invoke("arrivage_abandonner", { dossier });
}

/** Subscribe to the engine's progress lines. Returns the unsubscribe. */
export async function onBuildProgress(
  cb: (line: string) => void,
): Promise<() => void> {
  if (!inTauri) {
    devProgressListeners.add(cb);
    return () => devProgressListeners.delete(cb);
  }
  const { listen } = await import("@tauri-apps/api/event");
  return listen<string>("build:progress", (e) => cb(e.payload));
}

/* The browser harness stands in for the engine: the same progress lines the
 * Rust side emits, paced so the whole creation flow can be watched and
 * styled without the shell, then the dev album opens as the result. */
const devProgressListeners = new Set<(line: string) => void>();

async function devBuild(): Promise<BuiltAlbum> {
  const emit = (line: string) => devProgressListeners.forEach((cb) => cb(line));
  const tick = (ms: number) => new Promise((r) => setTimeout(r, ms));
  const photos = 575;
  emit(`scan: ${photos} photos`);
  await tick(300);
  for (let i = 20; i <= photos; i += 20) {
    emit(`analyze: ${i}/${photos}`);
    await tick(60);
  }
  emit(`analyze: ${photos} photos, 4.1s`);
  for (const line of [
    "junk: 3 écartées",
    "dedup: 96 doublons",
    "thinning: 95 écartées",
    "chapters: 9 chapitres",
    "layout: 48 planches",
    "curation: 419 entrées",
    "pdf: album.pdf",
  ]) {
    await tick(280);
    emit(line);
  }
  await tick(200);
  const opened = await openAlbum("__dev__");
  // Two proposals from the harness's one album: the counts and the wording
  // are what the screen has to lay out, the photos are the same.
  const avecPhoto = opened.album.spreads.filter((s) => s.slots.length > 0);
  const apercu = [1, 2, 3]
    .map((q) => avecPhoto[Math.floor((avecPhoto.length * q) / 4)])
    .filter(Boolean)
    .map((s) => s.slots[0].src);
  return {
    opened,
    // Photos too small for any cell, as corse-2013 leaves in carre-21 (1.1-a2).
    bilan: { photos_scanned: photos, photos_kept: 152, chapters: 9, trop_petites: 2 },
    variantes: [
      {
        id: "resserree",
        nom: "Plus court",
        densite: "equilibree",
        about:
          "Un tiers de planches en moins, donc moins de photos retenues. Un livre qui se feuillette d’un trait, et qui coûte moins cher à imprimer.",
        planches: Math.round(opened.album.spreads.length * 0.68),
        photos: 68,
        apercu,
      },
    ],
  };
}

/** L'album qu'une synchro est en train de remplacer ne s'ouvre pas. */
function enReception(e: unknown): never {
  throw e === "refus-ouvrir:reception" ? t("synchro.ouvrir.reception") : e;
}

export async function openAlbum(path: string): Promise<OpenedAlbum> {
  if (inTauri) {
    const opened = await invoke<OpenedAlbum>("open_album", { path }).catch(enReception);
    await chargeGeometrie();
    return opened;
  }
  const res = await fetch("/__dev/album");
  if (!res.ok) throw new Error(await res.text());
  if (!res.headers.get("content-type")?.includes("json")) {
    throw new Error(
      "Serveur de dev sans album : relancez avec BOOKLIBRE_ALBUM=<dossier> npm run dev",
    );
  }
  const opened = (await res.json()) as OpenedAlbum;
  await chargeGeometrie();
  return opened;
}

/**
 * Charger le pack d'ornements, une fois pour la vie de la fenêtre.
 *
 * **Il ne bloque rien.** La géométrie est refusée quand elle manque, parce
 * qu'un album sans elle ne se dessine pas ; un pack absent laisse un album
 * entier lisible, avec des ornements que personne ne peut poser. Un moteur
 * qui rendrait ici serait un moteur qu'on vient de casser, et l'écran ne doit
 * pas mourir avec lui.
 */
export async function chargeOrnements(): Promise<void> {
  try {
    if (inTauri) {
      setOrnements(await invoke<Ornement[]>("ornements"));
      return;
    }
    const res = await fetch("/__dev/ornements");
    if (res.ok) setOrnements((await res.json()) as Ornement[]);
  } catch {
    // Rien : le pack reste vide, et le panneau des ornements le dira.
  }
}

/**
 * Charger les stickers compilés (S-s1), une fois pour la vie de la fenêtre.
 * Comme le pack d'ornements, **ils ne bloquent rien** : sans eux un album qui
 * en porte un reste lisible, le sticker ne se dessine pas et son proxy le dit.
 */
export async function chargeStickers(): Promise<void> {
  // Deux listes : ce que le sélecteur propose, et tout ce que le moteur connaît
  // (le pack d'essai compris) pour dessiner. Chacune se publie dès que sa
  // requête aboutit, et l'échec de l'une n'emporte pas l'autre : rien en cas
  // d'échec, le catalogue reste vide et le sélecteur le dit.
  const charger = (commande: string, route: string, poser: (s: Sticker[]) => void) =>
    (inTauri
      ? invoke<Sticker[]>(commande)
      : fetch(route).then((r) => (r.ok ? (r.json() as Promise<Sticker[]>) : []))
    ).then(poser, () => {});
  await Promise.all([
    charger("stickers", "/__dev/stickers", setStickers),
    charger("stickers_connus", "/__dev/stickers-connus", setStickersConnus),
  ]);
}

/**
 * Charger les thèmes compilés, une fois pour la vie de la fenêtre. Comme le
 * pack d'ornements, **ils ne bloquent rien** : sans eux l'album reste entier
 * et la liste des thèmes se dit vide.
 */
export async function chargeThemes(): Promise<void> {
  try {
    if (inTauri) {
      setThemes(await invoke<Theme[]>("themes"));
      return;
    }
    const res = await fetch("/__dev/themes");
    if (res.ok) setThemes((await res.json()) as Theme[]);
  } catch {
    // Rien : la liste reste vide.
  }
}

/**
 * Load the engine's geometry dump for the album that just opened, before it
 * reaches React: every rectangle the editor draws comes from this dump, so
 * an album without it must not render at all.
 */
async function chargeGeometrie(): Promise<void> {
  if (inTauri) {
    setGeometrie(await invoke<Dump>("geometrie"));
    await chargeCartes();
    return;
  }
  const res = await fetch("/__dev/geometrie");
  if (!res.ok) throw new Error(await res.text());
  setGeometrie(await res.json());
  await chargeCartes();
}

/**
 * Les dessins des cartes de l'album qui vient de s'ouvrir, par plage d'étapes.
 *
 * Comme le pack d'ornements, **ils ne bloquent rien** : sans eux l'album reste
 * lisible, ses cartes sont des cadres vides que le panneau d'avertissement dit
 * déjà (`carte_vide`). Mais, contrairement au pack, ils changent avec l'album :
 * on les recharge chaque fois que la géométrie l'est.
 */
async function chargeCartes(): Promise<void> {
  const moi = ++tourDesCartes;
  let cartes: CarteDessinee[] = [];
  try {
    if (inTauri) cartes = await invoke<CarteDessinee[]>("cartes");
    else {
      const res = await fetch("/__dev/cartes");
      if (res.ok) cartes = (await res.json()) as CarteDessinee[];
    }
  } catch {
    // Des cadres vides, que le panneau d'avertissement dit déjà.
  }
  if (moi === tourDesCartes) setCartes(cartes);
}

/** La dernière demande de dessins : le moteur peint hors du fil de la fenêtre,
 *  et un fond détaillé lent ne doit pas revenir par-dessus un dessin plus neuf. */
let tourDesCartes = 0;

/**
 * Redessiner les cartes de l'album **de l'écran** (C-s4) : un réglage, une
 * boîte agrandie, une carte posée. L'écriture automatique attend une seconde ;
 * le dessin, lui, suit tout de suite. Rien ne casse sans lui : les cartes
 * gardent leur dernier dessin.
 */
export async function rechargerCartes(album: Album): Promise<boolean> {
  const moi = ++tourDesCartes;
  try {
    let cartes: CarteDessinee[];
    if (inTauri) cartes = await invoke<CarteDessinee[]>("cartes", { album });
    else {
      const res = await fetch("/__dev/cartes", { method: "POST", body: JSON.stringify(album) });
      if (!res.ok) return false;
      cartes = (await res.json()) as CarteDessinee[];
    }
    if (moi !== tourDesCartes) return false;
    setCartes(cartes);
    return true;
  } catch {
    return false;
  }
}

/** Dessiner les cartes d'un album d'essai, sans toucher à celles de l'album
 *  ouvert : la vignette d'une page d'ouverture. */
export async function dessinerCartesDEssai(album: Album): Promise<void> {
  try {
    if (inTauri) {
      ajouterCartes(await invoke<CarteDessinee[]>("cartes", { album }));
      return;
    }
    const res = await fetch("/__dev/cartes", { method: "POST", body: JSON.stringify(album) });
    if (res.ok) ajouterCartes((await res.json()) as CarteDessinee[]);
  } catch {
    // Sans dessin, la vignette garde sa case vide.
  }
}

/** Le jour et le pays de chaque photo posée, par src. Vide quand le moteur ne
 *  répond pas (la démo). Lire toutes les photos coûte : la même liste ne se lit
 *  qu'une fois. */
export function reperesPhotos(album: Album): Promise<Reperes> {
  const srcs = album.spreads.flatMap((s) => s.slots.map((x) => x.src));
  const cle = JSON.stringify([album.album_id, [...new Set(srcs)].sort()]);
  if (reperesLus?.cle !== cle) reperesLus = { cle, lus: lireReperes(album) };
  return reperesLus.lus;
}

let reperesLus: { cle: string; lus: Promise<Reperes> } | null = null;

async function lireReperes(album: Album): Promise<Reperes> {
  try {
    if (inTauri) return await invoke<Reperes>("reperes", { album });
    const res = await fetch("/__dev/reperes");
    if (res.ok) return (await res.json()) as Reperes;
  } catch {
    // Relu à la prochaine demande.
  }
  reperesLus = null;
  return {};
}

/** Ce que le moteur sait d'une carte, posée ou à poser, sur l'album de
 *  l'écran (C-s4) ; `null` quand il ne répond pas (la démo n'a pas de moteur). */
export async function carteInfos(
  album: Album,
  demande: DemandeCarte,
): Promise<InfosCarte | null> {
  try {
    if (inTauri) return await invoke<InfosCarte>("carte_infos", { album, demande });
    const res = await fetch("/__dev/carte-infos", {
      method: "POST",
      body: JSON.stringify({ album, demande }),
    });
    return res.ok ? ((await res.json()) as InfosCarte) : null;
  } catch {
    return null;
  }
}

/** Télécharger le fond détaillé de cette carte dans l'album ouvert (K3), la
 *  progression en (faites, total). Rejette avec un `genre` que l'écran sait dire. */
export async function telechargerFondDeCarte(
  album: Album,
  demande: DemandeCarte,
  onProgres: (faites: number, total: number) => void,
): Promise<void> {
  if (!inTauri) {
    const moi = ++tourFactice;
    for (let pas = 0; pas <= 12; pas++) {
      if (moi !== tourFactice) throw { genre: "annule" };
      const res = await fetch(`/__dev/carte-fond?pas=${pas}`);
      if (!res.ok) throw { genre: "reseau" };
      onProgres(pas, 12);
    }
    return;
  }
  const { listen } = await import("@tauri-apps/api/event");
  const off = await listen<[number, number]>("carte:progres", (e) => onProgres(e.payload[0], e.payload[1]));
  try {
    await invoke("carte_telecharger", { album, demande });
  } finally {
    off();
  }
}

export const annulerFondDeCarte = async (): Promise<void> => {
  if (inTauri) await invoke("carte_telecharger_annuler");
  else tourFactice++;
};
let tourFactice = 0;

/** Les mentions de licence qui manquent à la page de colophon déjà posée :
 *  l'index de sa planche et son texte complété, ou `null`. */
export async function colophonCompleter(album: Album): Promise<[number, string] | null> {
  try {
    return inTauri ? await invoke<[number, string] | null>("colophon_completer", { album }) : null;
  } catch {
    return null;
  }
}

/** Les villes dont le nom répond à `texte`, prises dans la liste embarquée (K1) :
 *  rien ne part de la machine. Celles proches des points de `pres` (latitude,
 *  longitude) passent devant. Aucune quand le moteur ne répond pas. */
export async function chercherLieux(texte: string, pres: [number, number][]): Promise<Ville[]> {
  try {
    if (inTauri) return await invoke<Ville[]>("chercher_lieux", { texte, pres });
    const res = await fetch(`/__dev/lieux?texte=${encodeURIComponent(texte)}&pres=${JSON.stringify(pres)}`);
    return res.ok ? ((await res.json()) as Ville[]) : [];
  } catch {
    return [];
  }
}

/** The dump for a bare page format (creation screen previews). */
export async function chargeGeometrieFormat(
  w: number,
  h: number,
  bleed: number,
): Promise<void> {
  if (inTauri) {
    setGeometrieFormat(await invoke<Dump>("geometrie_format", { w, h, bleed }));
    return;
  }
  const res = await fetch(
    `/__dev/geometrie?format=${w}x${h}&bleed=${bleed}`,
  );
  if (!res.ok) throw new Error(await res.text());
  setGeometrieFormat(await res.json());
}

/** One face this machine carries, as the picker shows it. `rang` is a rank
 *  in the list that was just returned and means nothing outside it: the
 *  front end never holds a font's path, the way it never holds a
 *  thumbnail's. */
export type PoliceOfferte = {
  rang: number;
  famille: string;
  nom: string;
  postscript: string;
  /** Engine code (`illisible`, `embarquement_interdit`, `bitmap_seulement`,
   *  `cmap_illisible`, `format_non_embarquable`), worded by `i18n.ts`. */
  refus: string | null;
  /** Ce que disent les tables de la face (OS/2, `post`, `head`), jamais son nom. */
  gras: boolean;
  italique: boolean;
};

/** Every face installed on this machine, refused ones included: a picker
 *  that hides what it refuses sends people hunting for a missing font. */
export async function polices_installees(): Promise<PoliceOfferte[]> {
  if (!inTauri) return [];
  return invoke<PoliceOfferte[]>("polices_installees");
}

/** Copy the chosen face into the album's folder. The record comes back and
 *  goes into the album through the edit history, so ⌘Z undoes the choice. */
export async function choisirPolice(rang: number): Promise<Police> {
  return invoke<Police>("choisir_police", { rang });
}

/**
 * Les faces d'un thème pour l'album ouvert. Dans l'application, le moteur les
 * **écrit** à côté d'`album.json` (`poser_polices`, l'unique effet de bord du
 * thème) quand `ecrire`, et rend les fiches ; sans, il les décrit seulement :
 * c'est le cas du thème qu'on retire. Dans un navigateur (dev, démo), il n'y a rien à
 * écrire : les six faces embarquées sont servies par le site (`themeWeb.ts`).
 */
export async function themeFaces(id: string, ecrire: boolean): Promise<Faces> {
  if (inTauri) return invoke<Faces>("theme_faces", { id, ecrire });
  const theme = themeDe(id);
  return theme ? facesWebDuTheme(theme, import.meta.env.BASE_URL) : {};
}

/** Remettre `police.ttf|otf` d'après sa copie quand la fiche et le fichier ne
 *  s'accordent plus (⌘Z, ⌘⇧Z d'un thème). Vrai : le fichier a changé, relire les
 *  octets. Sans moteur (navigateur), les faces sont servies par leur fiche :
 *  rien à réparer. */
export async function reparerPolice(police: Police | null): Promise<boolean> {
  if (!inTauri) return false;
  return invoke<boolean>("reparer_police", { police });
}

/** Les octets d'une face de thème pour un **aperçu** : rien n'est écrit à côté
 *  de l'album (`theme_face_octets`). `null` quand le thème n'a pas cette face
 *  ou que la face n'est pas embarquée : l'aperçu garde alors la face du livre. */
export async function themeFaceOctets(
  theme: Theme,
  titres: boolean,
): Promise<ArrayBuffer | null> {
  const famille = titres ? theme.police_titres : theme.police_texte;
  if (!famille) return null;
  try {
    if (inTauri) return await invoke<ArrayBuffer>("theme_face_octets", { id: theme.id, titres });
    const adresse = adresseDeFamilleWeb(famille, import.meta.env.BASE_URL);
    return adresse ? await (await fetch(adresse)).arrayBuffer() : null;
  } catch {
    return null;
  }
}

/** Les faces d'une famille, avec leur rang dans la liste que tient le
 *  moteur : là où les boutons gras et italique d'un bloc cherchent la face
 *  qui le dit. Vide hors de l'application, comme la liste elle-même. */
export async function policesDeFamille(famille: string): Promise<PoliceOfferte[]> {
  if (!inTauri) return [];
  return invoke<PoliceOfferte[]>("polices_de_famille", { famille });
}

/** Copier une face à côté de l'album pour un bloc. La fiche revient et se
 *  pose sur l'objet par l'historique d'édition, donc ⌘Z l'annule. */
export async function poserPoliceObjet(rang: number): Promise<Police> {
  return invoke<Police>("poser_police_objet", { rang });
}

/** Les octets de la face d'un bloc, tels que l'émetteur les embarque.
 *  Rejette avec `fichier_absent` quand le fichier est parti ou que son nom
 *  sort de la grammaire : le bloc se dessine alors dans la face du livre,
 *  comme au PDF. */
export async function policeObjetOctets(fichier: string): Promise<ArrayBuffer> {
  if (inTauri) return invoke<ArrayBuffer>("police_objet_octets", { fichier });
  const web = adresseDeFaceWeb(fichier);
  if (web) {
    const res = await fetch(web);
    if (!res.ok) throw new Error("fichier_absent");
    return res.arrayBuffer();
  }
  const res = await fetch(`/__dev/police-objet?fichier=${encodeURIComponent(fichier)}`);
  if (!res.ok) throw new Error(await res.text());
  return res.arrayBuffer();
}

/** What the album will actually be set in, resolved exactly as the emitter
 *  resolves it. `manquante` is the one thing the screen must not swallow. */
export type PoliceEtat = { manquante: boolean; postscript: string; octets: number };

export async function policeEtat(fichier?: string): Promise<PoliceEtat> {
  if (!inTauri) {
    return { manquante: false, postscript: "SourceSans3-Regular", octets: 431196 };
  }
  return invoke<PoliceEtat>("police_etat", { fichier: fichier ?? null });
}

/** The bytes of the face the emitter will embed. Measured and drawn with on
 *  this side, so screen and paper cannot answer differently. */
export async function policeOctets(fichier?: string): Promise<ArrayBuffer> {
  if (inTauri) return invoke<ArrayBuffer>("police_octets", { fichier: fichier ?? null });
  const web = fichier ? adresseDeFaceWeb(fichier) : undefined;
  if (web) return (await fetch(web)).arrayBuffer();
  const res = await fetch(
    `/__dev/police${fichier ? `?fichier=${encodeURIComponent(fichier)}` : ""}`,
  );
  if (!res.ok) throw new Error(await res.text());
  return res.arrayBuffer();
}

/** The bytes of a face the picker is *offering*, so its name can be drawn
 *  in it. Same extraction as choosing it, nothing written beside the album:
 *  a specimen is what the PDF would embed, not what the disk holds.
 *
 *  `max` is a ceiling in bytes; the engine refuses a heavier face rather
 *  than shipping it over the bridge, and the caller then simply leaves that
 *  name in the interface's own face. Outside the shell there is no list of
 *  installed faces at all, so there is nothing to draw. */
export async function policeApercu(rang: number, max: number): Promise<ArrayBuffer> {
  if (!inTauri) throw new Error("aperçu de police indisponible hors de l’application");
  return invoke<ArrayBuffer>("police_apercu", { rang, max });
}

export async function fetchThumb(src: string): Promise<ArrayBuffer> {

  if (inTauri) return invoke<ArrayBuffer>("thumb", { src });
  const res = await fetch(`/__dev/thumb?src=${encodeURIComponent(src)}`);
  if (!res.ok) throw new Error(await res.text());
  return res.arrayBuffer();
}

/** A blocking yes/no question. window.confirm silently returns true inside
 *  the Tauri webview (no JS dialogs in WKWebView), which would turn every
 *  guard into a rubber stamp: the native dialog plugin asks for real. */
export async function confirmDialog(message: string): Promise<boolean> {
  if (!inTauri) return window.confirm(message);
  const { ask } = await import("@tauri-apps/plugin-dialog");
  // Les libellés, parce que le greffon met « Yes » et « No » en dur : la
  // question était en français et les deux boutons en anglais, sur les sept
  // dialogues de l'application. Mesuré à l'écran le 21/09.
  return ask(message, {
    title: "Booklibre",
    kind: "warning",
    okLabel: t("commun.oui"),
    cancelLabel: t("commun.non"),
  });
}

/** Quitter l'application, pour de bon. Le menu Quitter est le nôtre depuis
 *  que le travail non enregistré doit être demandé avant d'être jeté : un
 *  `PredefinedMenuItem` passe par `NSApplication.terminate`, qui ne déroule
 *  rien et ne demande rien.
 *
 *  Deux chemins, parce qu'une app qu'on ne peut plus quitter serait pire que
 *  le défaut corrigé : `exit` du greffon processus, et si la permission
 *  manquait, la destruction de la fenêtre. Dans le navigateur de
 *  développement il n'y a pas de processus à fermer. */
export async function quitApp(): Promise<void> {
  if (!inTauri) {
    window.close();
    return;
  }
  try {
    const { exit } = await import("@tauri-apps/plugin-process");
    await exit(0);
  } catch {
    const { getCurrentWindow } = await import("@tauri-apps/api/window");
    await getCurrentWindow().destroy();
  }
}

/** La pastille rouge demande avant de détruire la fenêtre. `garder` retient
 *  la fermeture ; ne rien appeler la laisse aller. Rend de quoi se
 *  désabonner. Hors Tauri il n'y a pas de fenêtre native à écouter, et
 *  `beforeunload` tient ce rôle. */
export async function surFermeture(
  demande: (garder: () => void) => Promise<void> | void,
): Promise<() => void> {
  if (!inTauri) return () => {};
  const { getCurrentWindow } = await import("@tauri-apps/api/window");
  return getCurrentWindow().onCloseRequested(async (e) => {
    await demande(() => e.preventDefault());
  });
}

/** Recompose the open album from its photo folder. Edited and locked
 *  spreads survive verbatim; progress streams like a build.
 *
 *  `choix` carries only what the Recomposer panel changed
 *  (`recomposer.ts::choixDeRecomposition`): empty, the engine reads the
 *  format and the pace back from the file, exactly as before the panel. The
 *  browser harness recomposes through the engine binary, on the album it
 *  serves. */
export async function recomposeAlbum(
  choix: { format?: { w: number; h: number }; densite?: string } = {},
): Promise<OpenedAlbum> {
  if (!inTauri) {
    const res = await fetch("/__dev/recomposer", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ ...choix, langue: langue() }),
    });
    if (!res.ok) throw new Error(await res.text());
    return openAlbum("");
  }
  const opened = await invoke<OpenedAlbum>("recompose_album", {
    langue: langue(),
    format: choix.format ?? null,
    densite: choix.densite ?? null,
  }).catch(enReception);
  // The geometry of the album as recomposed, which may be another format:
  // a page whose dump nobody loaded does not draw, it throws, and without an
  // error boundary over the tree that is a blank window.
  await chargeGeometrie();
  return opened;
}

/** Abandon the composition in flight. The engine stops between photos. */
/** What a bascule would do to the open album, without doing it. */
export type BasculeBilan = {
  trim_avant: { w: number; h: number };
  trim_apres: { w: number; h: number };
  planches: number;
  planches_inchangees: number;
  sous_resolution: { planche: number; src: string; ppi_avant: number; ppi_apres: number }[];
  deja_sous_resolution: number;
  replis: { planche: number; avant: string; apres: string }[];
  inaptes: { planche: number; gabarit: string; trahison: number }[];
  epinglees_touchees: number[];
  tailles_manquantes: string[];
  couverture_sous_resolution:
    | { planche: number; src: string; ppi_avant: number; ppi_apres: number }
    | null;
  /** Les planches où un texte posé à la main ne tient plus dans sa boîte. */
  textes_a_l_etroit: number[];
  /** Les planches dont les photos penchées ou découpées redeviennent droites. */
  habits_perdus: number[];
};

/** The same album in another format, proposed. Nothing is written: the caller
 *  applies the album through the edit history, so ⌘Z undoes it and ⌘S commits
 *  it, exactly like every other edit. */
export async function basculeAlbum(
  w: number,
  h: number,
  profil: string,
): Promise<{ album: Album; bilan: BasculeBilan }> {
  return invoke<{ album: Album; bilan: BasculeBilan }>("bascule_album", { w, h, profil });
}

export async function cancelBuild(): Promise<void> {
  if (!inTauri) return;
  return invoke("cancel_build");
}

/** Abandon the print render in flight. No half-written PDF can survive. */
export async function cancelExport(): Promise<void> {
  if (!inTauri) return;
  return invoke("cancel_export");
}

/** EXIF date of a photo, formatted for a caption suggestion, or null. The
 *  dev server answers from the same table as « Dater » (`/__dev/dates`), so
 *  the popover's buttons show in a browser too. */
export async function captionSuggestion(src: string): Promise<string | null> {
  if (inTauri) return invoke<string | null>("caption_suggestion", { src, langue: langue() });
  const res = await fetch(`/__dev/dates?langue=${langue()}`);
  if (!res.ok) return null;
  const dates: Record<string, string> = await res.json();
  return dates[src] ?? null;
}

/** La date fiable de chaque photo posée, par src, écrite comme la
 *  proposition de la case (`legende::date_de`). Une photo absente de la
 *  table n'a pas de date fiable. Le serveur de dev lit l'album du disque. */
export async function datesFiables(
  album: Album,
  l: Lang = langue(),
): Promise<Record<string, string>> {
  if (inTauri) {
    return invoke<Record<string, string>>("dates_fiables", { album, langue: l });
  }
  const res = await fetch(`/__dev/dates?langue=${l}`);
  if (!res.ok) throw new Error(await res.text());
  return res.json();
}

/** Ce que le réglage « sous les photos » écrit sous chaque photo, par src
 *  (1.2-b) : celles de l'album et celles de `srcs` (la réserve). Une photo
 *  absente de la table n'a rien sous elle. Le moteur seul en décide ; le
 *  harnais navigateur ne sait pas le faire et le dit. */
export async function mentionsPhotos(
  album: Album,
  legendes: Legendes,
  srcs: string[],
): Promise<Record<string, string>> {
  if (!inTauri) throw new Error("mentions_photos : le harnais navigateur n'a pas le moteur");
  return invoke<Record<string, string>>("mentions_photos", { album, legendes, srcs });
}

/** The caption proposed for a spread whose caption is empty: town when it
 *  diverges from the chapter, day when the chapter covers several. Null is
 *  silence, and silence is a full answer. */
export async function legendeProposee(planche: number): Promise<string | null> {
  if (inTauri) {
    return invoke<string | null>("proposition_legende", { planche, langue: langue() });
  }
  const res = await fetch(`/__dev/proposition?planche=${planche + 1}&langue=${langue()}`);
  if (!res.ok) return null;
  return res.json();
}

/** Templates the spread can switch to right now, count and orientation
 *  both fitting: the engine's one rule (`gabarit::compatibles`), photos
 *  passed live so an unsaved edit filters right. Each name comes with its
 *  betrayal — how far the worst photo is from its cell — which is what
 *  lets `gabarit.ts` offer one entry per arrangement and apply, inside it,
 *  the cell shape these photos fit best. Null when the engine cannot answer
 *  (no server, unreadable thumbs): the caller then filters nothing rather
 *  than guessing. */
export async function gabaritsCompatibles(
  srcs: string[],
): Promise<[string, number][] | null> {
  try {
    if (inTauri) {
      return await invoke<[string, number][]>("gabarits_compatibles", { srcs });
    }
    const res = await fetch(
      `/__dev/gabarits?srcs=${encodeURIComponent(JSON.stringify(srcs))}`,
    );
    if (!res.ok) return null;
    return await res.json();
  } catch {
    return null;
  }
}

/** Face-anchored focal point, recomputed on the thumbnail. The crop
 *  editor's double-click recentres on it. */
export async function detectedFocal(src: string): Promise<[number, number]> {
  if (!inTauri) return [0.5, 0.42];
  return invoke<[number, number]>("detected_focal", { src });
}

/** The photos curation set aside. Empty for albums built before the export. */
export async function fetchCuration(): Promise<Discard[]> {
  if (inTauri) return invoke<Discard[]>("curation");
  const res = await fetch("/__dev/curation");
  if (!res.ok) throw new Error(await res.text());
  return res.json();
}

/** Pourquoi une photo de la réserve est à sa place, en code : le libellé est
 *  à `i18n.ts`. Miroir de `reserve::Raison`. */
export type Raison = "meme_jour" | "proche" | "nette";

/** Une photo de la réserve, telle que le moteur la classe. `focal` est celui
 *  qu'elle gardera une fois posée : la case se construit sans relire la
 *  curation. */
export type Candidat = {
  src: string;
  score: number;
  taken?: string;
  raison: Raison;
  focal: [number, number];
  /** Ce qu'elle imprimerait dans la case qu'on remplace, quand on en remplace
   *  une et que la taille de l'original est connue. */
  ppi?: number;
};

/** La réserve classée pour une planche, et ce qui a manqué pour la classer
 *  tout à fait (`note`). */
export type Reserve = { candidats: Candidat[]; note?: string };

/** Les photos qu'aucune planche ne montre, classées pour la planche `at` :
 *  le même jour d'abord, puis par écart de date et par score, sans les
 *  quasi-doublons de ce qu'elle porte, douze au plus ; avec `cellule`, celles
 *  qui tiennent cette case à 250 ppi d'abord. L'album voyage pour
 *  qu'une photo retirée à l'instant soit déjà de la réserve. Le serveur de
 *  dev, lui, lit `album.json` : le harnais enregistre avant de demander.
 *  Sans serveur de dev, une liste vide. */
export async function reserveClassee(
  album: Album,
  at: number,
  cellule?: number,
): Promise<Reserve> {
  if (inTauri) return invoke<Reserve>("reserve_classee", { album, planche: at, cellule });
  try {
    const q = cellule === undefined ? "" : `&case=${cellule + 1}`;
    const res = await fetch(`/__dev/reserve?planche=${at + 1}${q}`);
    if (!res.ok) return { candidats: [] };
    return await res.json();
  } catch {
    return { candidats: [] };
  }
}

/** Une photo que « Remplir les cases vides » pose (`reserve::Pose`) :
 *  la planche, le rang de la case, ce qu'elle imprime, et le gabarit que
 *  prend une planche vide. */
export type Pose = {
  planche: number;
  cellule: number;
  src: string;
  focal: [number, number];
  ppi: number;
  gabarit?: string;
};

/** Ce que le moteur rend : les poses, les cases qu'aucune photo n'a tenues,
 *  et ce qui a manqué pour mesurer (`note`). */
export type Remplissage = {
  poses: Pose[];
  restees: { planche: number; cellule: number }[];
  note?: string;
};

/** « Remplir les cases vides » (`reserve::remplir`) sur l'album tel que
 *  l'éditeur le tient. Le serveur de dev lit `album.json` : le harnais
 *  enregistre avant de demander. Sans serveur de dev, rien à poser. */
export async function remplirCasesVides(album: Album): Promise<Remplissage> {
  if (inTauri) return invoke<Remplissage>("remplir_cases_vides", { album });
  try {
    const res = await fetch("/__dev/remplir");
    if (!res.ok) return { poses: [], restees: [] };
    return await res.json();
  } catch {
    return { poses: [], restees: [] };
  }
}

/** La fiche d'une photo, telle que le moteur la lit (`fiche::FichePhoto`) :
 *  le fichier, la prise de vue, le lieu, les mesures du relevé s'il y en a.
 *  Jamais un chemin : `nom` est le nom du fichier. */
export type FichePhoto = {
  nom: string;
  largeur: number;
  hauteur: number;
  octets: number;
  format: string;
  taken: string;
  taken_reliable: boolean;
  appareil: string | null;
  objectif: string | null;
  ouverture: number | null;
  temps_de_pose: string | null;
  iso: number | null;
  focale_mm: number | null;
  gps: [number, number] | null;
  lieu: { nom: string; pays: string } | null;
  note: number | null;
  nettete: number | null;
  exposition: number | null;
};

/** La fiche d'une photo par son `src` ; le moteur refuse tout `src` qui
 *  n'est pas un nom de fichier, et forme le chemin depuis `album.root`. */
export async function photoFiche(src: string): Promise<FichePhoto> {
  if (inTauri) return invoke<FichePhoto>("photo_fiche", { src });
  const res = await fetch(`/__dev/fiche?src=${encodeURIComponent(src)}`);
  if (!res.ok) throw new Error(await res.text());
  return res.json();
}

/** Ce que l'alerte de qualité lit d'une photo (`qualite::Mesure`) : la
 *  taille de l'original, orientation appliquée, et deux mesures de
 *  l'analyse. */
export type MesurePhoto = {
  largeur: number;
  hauteur: number;
  nettete: number;
  exposition: number;
};

/** Le relevé de l'album ouvert, par `src`, et le seuil de flou du dossier
 *  (le dernier décile ; `null` pour un petit dossier). */
export type ReleveAlbum = {
  photos: Record<string, MesurePhoto>;
  seuil_flou: number | null;
};

/** Le relevé, lu une fois par album : du `releve.json` de l'album quand il
 *  en porte un, des vignettes sinon. Le serveur de dev lance le même
 *  moteur. */
export async function releveAlbum(): Promise<ReleveAlbum> {
  if (inTauri) return invoke<ReleveAlbum>("releve_album");
  const res = await fetch("/__dev/releve");
  if (!res.ok) throw new Error(await res.text());
  return res.json();
}

/** Montrer l'original dans le gestionnaire de fichiers, sélectionné. Le
 *  chemin se résout et se vérifie côté moteur (canonique, sous `album.root`).
 *  Dans le navigateur il n'y a pas de Finder : rien ne se passe. */
export async function revelerPhoto(src: string): Promise<void> {
  if (!inTauri) return;
  return invoke("reveler_photo", { src });
}

/** Overwrite album.json, atomically on both sides of the bridge. */
/** The characters of this album its face cannot draw, each once. The engine
 *  prints them as `?`, and the screen must show the same. Empty in the
 *  browser harness, whose face is the engine's own. */
export async function policeAbsents(album: Album): Promise<string[]> {
  if (!inTauri) return [];
  return invoke<string[]>("police_absents", { album });
}

/** ⌘S and the closing of the album: the write, then the pruning of the
 *  proposals and of the block faces nobody names. */
export async function saveAlbum(album: Album): Promise<void> {
  if (inTauri) return invoke("save_album", { album });
  return posterAlbum(album);
}

/** The automatic write: album.json alone, nothing pruned. The harness has
 *  one way to write, the same for both. */
export async function ecrireAlbum(album: Album): Promise<void> {
  if (inTauri) return invoke("ecrire_album", { album });
  return posterAlbum(album);
}

/** L'album n'est plus ouvert dans la fenêtre : le marqueur
 *  `.booklibre-ouvert` quitte son dossier, et le serveur MCP peut y écrire.
 *  Le harnais n'en pose aucun. */
export async function fermerAlbum(): Promise<void> {
  if (inTauri) return invoke("fermer_album");
}

/** The album as it opened, for « Revenir à l'ouverture de la séance ». The
 *  harness keeps no copy. */
export async function albumOuverture(): Promise<Album> {
  // La démo repart de son enregistrement : c'est l'album « d'ouverture ».
  if (import.meta.env.VITE_DEMO === "1") return (await albumDOrigine()) as Album;
  if (!inTauri) throw new Error("le harnais ne garde pas de copie d'ouverture");
  return invoke<Album>("album_ouverture");
}

async function posterAlbum(album: Album): Promise<void> {
  const res = await fetch("/__dev/album", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(album),
  });
  if (!res.ok) throw new Error(await res.text());
}

/** A printer profile, exactly as the engine holds it. Never restated here:
 *  a supplier's specs live in `printer.rs` and travel across the bridge. */
export type Printer = {
  id: string;
  nom: string;
  pdf_x: "x4" | "aucun";
  espace: "rgb" | "fogra39";
  bleed_mm: { haut: number; bas: number; exterieur: number };
  safe_mm: number;
  fichiers: "un" | "deux";
  /** The supplier reads one PDF page as one book page. The album is composed
   *  in spreads either way: the export cuts each one in two on its way out. */
  pages_simples: boolean;
  dos: { mode: "fourni" } | { mode: "calcule"; mm_par_feuille: number; constante_mm: number; certitude: Certitude };
  pages_min: number;
  pages_max: number;
  pas_pagination: number;
  min_ppi: number;
  certitude: Certitude;
  reserves: string[];
  /** Les formats qu'il fait, sous leur nom du moteur. Vide : rien n'est dit. */
  formats: string[];
};

export type Certitude = "confirme" | "provisoire";

/** One thing wrong with the file, named the way a human would name it. */
export type Defaut = {
  regle: string;
  bloquant: boolean;
  /** 1-based, as the ruler shows it. */
  planche?: number;
  case?: number;
  src?: string;
  cause: string;
  remede: string;
  /** The same thing in codes, for the English screen (`moteur.ts`): the
   *  engine writes French, and never has to be read back for a number. */
  phrase?: PhraseDefaut;
};

/** Codes and already formatted values: `prevol.rs::Phrase`. */
export type PhraseDefaut = {
  cause: string;
  remede: string;
  valeurs?: Record<string, string>;
};

/** The sheet handed to whoever receives the PDF. */
export type Fiche = {
  imprimeur: string;
  format_page_mm: [number, number];
  planches: number;
  pages_interieur: number;
  /** Pages in the delivered PDF, cover leaves included when there is one
   *  file: the count to declare at the order. */
  pages_fichier: number;
  fond_perdu_mm: { haut: number; bas: number; exterieur: number };
  zone_sure_mm: number;
  /** The flat cover sheet, when the supplier expects one from us. Absent when
   *  they bind a single file and build their own cover. */
  feuille_couverture_mm?: [number, number];
  espace: "rgb" | "fogra39";
  output_intent: string;
  conformite: "x4" | "aucun";
  fichiers: "un" | "deux";
  dos_mm?: number;
  /** L'hypothèse du calcul du dos ; absente quand l'imprimeur fait le sien. */
  grammage_g_m2?: number;
  resolution_cible_dpi: number;
};

export type PrevolReport = {
  album: string;
  profil: string;
  ok: boolean;
  bloquants: number;
  avertissements: number;
  fiche: Fiche;
  reserves?: string[];
  notes?: string[];
  defauts: Defaut[];
  /** Les pages sous le plancher que l'auteur acquitte pour commander
   *  (1.1-c). Absent quand il n'y en a pas. */
  acquittement?: PageSousSeuil[];
};

/** Une page du livre sous le plancher : la page (planche k : gauche 2k − 2,
 *  droite 2k − 1 ; la couverture : 1) et son ppi le plus bas. */
export type PageSousSeuil = {
  fichier: "interieur" | "couverture";
  page: number;
  ppi: number;
};

/** The printer profiles the engine knows. Outside the shell they come from
 *  the dev album server, which runs the same engine: no second copy of a
 *  supplier's specs anywhere in the front end. */
export async function listPrinters(): Promise<Printer[]> {
  if (inTauri) return invoke<Printer[]>("list_printers");
  const res = await fetch("/__dev/printers");
  if (!res.ok) throw new Error(await res.text());
  return res.json();
}

/** One audit counter, counts only. The engine's report also carries the
 *  finding details, which may name photos: the report panel never quotes
 *  them, the numbers alone travel. */
export type AuditCounter = {
  count: number;
  /** Absent = le compteur avertit et ne décide pas. Miroir de
   *  `audit.rs::Counter::seuil`, dont le `None` est un régime et pas un
   *  oubli : il n'y a rien à dépasser, donc rien à relever pour faire taire
   *  la règle. */
  seuil?: number;
  dur: boolean;
};

export type AuditSummary = {
  ok: boolean;
  planches: number;
  compteurs: Record<string, AuditCounter>;
  notes?: string[];
};

/** The raw material of a problem report, gathered on this machine and shown
 *  in full before anything is sent anywhere. */
export type ReportData = {
  version: string;
  os: string;
  /** Last log lines, paths already reduced to file names at write time. */
  log: string;
  /** Null without an album or when the audit fails: the report says so. */
  audit: AuditSummary | null;
};

export async function reportData(): Promise<ReportData> {
  if (inTauri) return invoke<ReportData>("report_data");
  const compteur = (count: number, seuil: number, dur: boolean) => ({
    count,
    seuil,
    dur,
  });
  const avertit = (count: number) => ({ count, dur: false });
  return {
    version: "dev",
    os: "harnais navigateur",
    log: [
      "2026-08-16 10:02:11 démarrage, version dev",
      "2026-08-16 10:02:40 scan: 575 photos",
      "2026-08-16 10:02:44 layout: 48 planches",
      "2026-08-16 10:03:02 export 300 dpi, profil peecho",
      "2026-08-16 10:05:19 export terminé",
    ].join("\n"),
    audit: {
      ok: true,
      planches: 48,
      compteurs: {
        visage_coupe: compteur(0, 0, true),
        orientation_trahie: compteur(0, 0, true),
        doublon_planche: compteur(0, 0, true),
        sous_resolution: compteur(1, 3, false),
        chapitre_orphelin: compteur(0, 0, false),
        ouverture_faible: compteur(0, 2, false),
        rythme_plat: compteur(0, 1, false),
        legende_manquante: compteur(2, 4, false),
        legende_sur_photo: compteur(0, 0, true),
        repetition_gabarit: compteur(0, 0, true),
        objet_hors_marge: avertit(0),
        objet_deborde: avertit(0),
        ornement_sur_photo: avertit(0),
        sticker_sur_photo: avertit(0),
      },
    },
  };
}

/** La page de confidentialité du site, dans le navigateur. L'adresse est
 *  fixée côté Rust : la fenêtre ne fait que demander. */
export async function ouvrirConfidentialite(): Promise<void> {
  if (!inTauri) {
    window.open("https://booklibre.app/privacy/", "_blank", "noopener");
    return;
  }
  return invoke("ouvrir_confidentialite");
}

/** Open the pre-filled issue form. In the shell a guarded Rust command hands
 *  the URL to the system browser; the harness opens a tab. */
export async function openReportUrl(url: string): Promise<void> {
  if (!inTauri) {
    window.open(url, "_blank", "noopener");
    return;
  }
  return invoke("open_report_url", { url });
}

/**
 * Ask the release feed whether a newer version exists. Returns its version
 * number, or null when there is nothing (and when there is no network, and
 * when the feed cannot be read): an app that cannot reach GitHub is an app
 * that works, and saying so out loud at every launch would be noise.
 *
 * Nothing is downloaded here. The download and the restart are a deliberate
 * click, in the notice this returns.
 */
export async function checkUpdate(): Promise<{
  version: string;
  notes: string;
  install: () => Promise<void>;
} | null> {
  // La version App Store n'a pas d'updater : la condition est écrite en
  // clair pour que Vite la remplace à la construction et que le paquet du
  // plugin ne finisse pas dans le bundle (`scripts/mas.sh` le vérifie).
  if (!inTauri || import.meta.env.VITE_BOOKLIBRE_MAS === "1") return null;
  try {
    const { check } = await import("@tauri-apps/plugin-updater");
    const maj = await check();
    if (!maj) return null;
    return {
      version: maj.version,
      notes: maj.body ?? "",
      install: async () => {
        await maj.downloadAndInstall();
        const { relaunch } = await import("@tauri-apps/plugin-process");
        await relaunch();
      },
    };
  } catch {
    // Offline, feed unreachable, signature refused: all the same to the
    // user, who did not ask. The next launch will try again.
    return null;
  }
}

/** What the About screen shows: the version, and the third-party notices
 *  generated from the two lock files and embedded in the binary. */
export type AboutData = { version: string; notices: string };

export async function aboutData(): Promise<AboutData> {
  if (import.meta.env.VITE_DEMO === "1") {
    return { version: "demo", notices: texteDemo("apropos.demo") };
  }
  if (!inTauri) {
    return {
      version: "dev",
      notices:
        "Les notices sont générées à la compilation (scripts/notices.sh) et " +
        "embarquées dans le binaire : le harnais navigateur n’en a pas.",
    };
  }
  return invoke<AboutData>("about_data");
}

/** Re-render album.pdf, the preview file, from the saved album.json. Seconds
 *  on a fifty-spread album: it draws from the thumbnail cache. */
export async function renderPdf(): Promise<string> {
  if (!inTauri) {
    throw new Error("Le rendu du PDF se fait dans l’application, pas au navigateur.");
  }
  return invoke<string>("render_pdf");
}

/** Raw bytes of one of the album's own PDFs, for the faithful preview. The
 *  two names are a closed set on the Rust side: no path travels here. */
export async function albumPdfBytes(
  quoi: "album" | "couverture",
): Promise<ArrayBuffer> {
  if (inTauri) return invoke<ArrayBuffer>("album_pdf_bytes", { quoi });
  const res = await fetch(`/__dev/pdf?quoi=${quoi}`);
  if (!res.ok) throw new Error(await res.text());
  return res.arrayBuffer();
}

/** Render the flat cover sheet into the album folder, for its preview. Same
 *  renderer the export uses, same profile. The harness asks its dev server,
 *  which runs the same renderer (`--cover --apercu`). */
export async function renderCoverPreview(profil: string): Promise<string> {
  if (!inTauri) {
    const res = await fetch(`/__dev/couverture?profil=${encodeURIComponent(profil)}`, {
      method: "POST",
    });
    if (!res.ok) throw new Error(await res.text());
    return "album-cover.apercu.pdf";
  }
  return invoke<string>("render_cover_preview", { profil });
}

/** The colophon page, rendered from the facts the album carries. Null on an
 *  album composed before the page existed: nothing can be invented after the
 *  fact, so the Envoi screen simply does not offer it. */
export async function colophonSpread(album: Album): Promise<Spread | null> {
  if (!inTauri) {
    // The harness has no engine; the shape is enough to work the screen.
    if (!album.colophon) return null;
    return {
      template: "colophon",
      slots: [],
      text:
        langue() === "en"
          ? "Colophon\n\n152 photographs kept out of 575, taken from 21 to 29 October 2013.\n" +
            "Porto-Vecchio and Bonifacio.\nCanon EOS 550D.\n\n" +
            "Composed on 17 August 2026 with Booklibre dev.\n210 × 210 mm."
          : "Colophon\n\n152 photographies retenues sur 575, prises du 21 au 29 octobre 2013.\n" +
            "Porto-Vecchio et Bonifacio.\nCanon EOS 550D.\n\n" +
            "Composé le 17 août 2026 avec Booklibre dev.\n210 × 210 mm.",
    };
  }
  return invoke<Spread | null>("colophon_spread", { album, langue: langue() });
}

/** The half-title page, rendered from the facts the album carries and from
 *  the title it carries right now. Null on an album composed before the
 *  facts existed: nothing can be invented after the fact, so the Envoi
 *  screen simply does not offer it. */
export async function gardeSpread(album: Album): Promise<Spread | null> {
  if (!inTauri) {
    // The harness has no engine; the shape is enough to work the screen.
    if (!album.colophon) return null;
    return {
      template: "garde",
      slots: [],
      text:
        langue() === "en"
          ? `${album.title}\n\nFrom 21 to 29 October 2013\nPorto-Vecchio, Bonifacio`
          : `${album.title}\n\nDu 21 au 29 octobre 2013\nPorto-Vecchio, Bonifacio`,
    };
  }
  return invoke<Spread | null>("garde_spread", { album, langue: langue() });
}

/** The composer's own version of one spread, for « rendre à l'automatique ».
 *  Null when the spread was inserted by hand: nothing automatic proposed it.
 *  Throws when the album predates album.origin.json, and the message says so.
 *  Nothing is written: the caller applies it through the undo stack. */
export async function originSpread(
  album: Album,
  index: number,
): Promise<Spread | null> {
  if (!inTauri) {
    throw new Error(
      "La version automatique vit dans album.origin.json, que le serveur de dev ne sert pas.",
    );
  }
  return invoke<Spread | null>("origin_spread", { album, index });
}

/** One album folder as the storage panel shows it. The three weights are
 *  separated because they are not equally expensive to lose. */
export type AlbumEntry = {
  id: string;
  title: string;
  /** Page format in millimetres. Null when album.json could not be read. */
  format: [number, number] | null;
  spreads: number | null;
  /** Seconds since the epoch. */
  modified: number | null;
  bytes_total: number;
  bytes_thumbs: number;
  bytes_pdf: number;
  /** Set when album.json is unreadable: the row still shows and can be
   *  deleted, which is exactly what such an album is good for. */
  probleme: string | null;
};

export type StorageReport = {
  dir: string;
  total: number;
  albums: AlbumEntry[];
};

/** What the app has written on this disk. Walks the data directory, so it
 *  runs off the main thread on the Rust side. */
export async function listAlbums(): Promise<StorageReport> {
  if (!inTauri) return DEV_STORAGE;
  return invoke<StorageReport>("list_albums");
}

const DEV_STORAGE: StorageReport = {
  dir: "~/Library/Application Support/fr.morain.colophon",
  total: 702 * 1024 * 1024,
  albums: [
    {
      id: "random-2024-55846e90",
      title: "random-2024",
      format: [210, 210],
      spreads: 44,
      modified: 1786539600,
      bytes_total: 200 * 1024 * 1024,
      bytes_thumbs: 138 * 1024 * 1024,
      bytes_pdf: 46 * 1024 * 1024,
      probleme: null,
    },
    {
      id: "corse-2013-88f933b1",
      title: "Corse 2013",
      format: [210, 210],
      spreads: 48,
      modified: 1786366800,
      bytes_total: 183 * 1024 * 1024,
      bytes_thumbs: 138 * 1024 * 1024,
      bytes_pdf: 44 * 1024 * 1024,
      probleme: null,
    },
    {
      id: "mauritanie-2019-9ed43672",
      title: "mauritanie-2019",
      format: [297, 210],
      spreads: 30,
      modified: 1786107600,
      bytes_total: 136 * 1024 * 1024,
      bytes_thumbs: 104 * 1024 * 1024,
      bytes_pdf: 31 * 1024 * 1024,
      probleme: null,
    },
    {
      id: "froid-2013-ea70098b",
      title: "froid-2013",
      format: null,
      spreads: null,
      modified: null,
      bytes_total: 183 * 1024 * 1024,
      bytes_thumbs: 138 * 1024 * 1024,
      bytes_pdf: 44 * 1024 * 1024,
      probleme: "album.json illisible : EOF while parsing a value",
    },
  ],
};

/** Delete one album folder and return the bytes freed. The photos it was
 *  composed from are never touched: the Rust side cannot reach them. */
export async function deleteAlbum(id: string): Promise<number> {
  if (!inTauri) {
    const i = DEV_STORAGE.albums.findIndex((a) => a.id === id);
    if (i < 0) return 0;
    const [gone] = DEV_STORAGE.albums.splice(i, 1);
    DEV_STORAGE.total -= gone.bytes_total;
    return gone.bytes_total;
  }
  return invoke<number>("delete_album", { id });
}

/** Empty every thumbnail cache, returning the bytes freed. The caches
 *  rebuild themselves at the next open, they are the only thing that does. */
export async function purgeThumbCaches(): Promise<number> {
  if (!inTauri) {
    let freed = 0;
    for (const a of DEV_STORAGE.albums) {
      freed += a.bytes_thumbs;
      a.bytes_total -= a.bytes_thumbs;
      a.bytes_thumbs = 0;
    }
    DEV_STORAGE.total -= freed;
    return freed;
  }
  return invoke<number>("purge_thumb_caches");
}

/** Show the data directory in the system file manager. */
export async function revealDataDir(): Promise<void> {
  if (!inTauri) return;
  return invoke("reveal_data_dir");
}

/** Preflight the saved album against one profile. Seconds on a big album:
 *  it reopens every original to measure the effective resolution. `finition`:
 *  the book being ordered, whose page bounds and spine differ. */
export async function preflight(profil: string, finition: Finition | null = null): Promise<PrevolReport> {
  if (inTauri) return invoke<PrevolReport>("preflight", { profil, finition });
  const res = await fetch(`/__dev/prevol?profil=${encodeURIComponent(profil)}`);
  const text = await res.text();
  try {
    return JSON.parse(text);
  } catch {
    throw new Error(text);
  }
}

/** Ce que la préparation d'une commande a écrit : le nom du dossier (jamais
 *  son chemin), les fichiers posés, et le prévol relu sur eux. */
export type Preparation = {
  dossier: string;
  fichiers: string[];
  rapport: PrevolReport;
  /** Le dos de cette commande : assez épais pour un titre (`porte`), le
   *  titre de l'album, et les couleurs de Peecho. */
  dos: { porte: boolean; texte: string; fond: string; encre: string };
};

/** Le PDF d'une commande : un seul fichier, couverture comprise, pour la
 *  reliure choisie, et sans boîte. Le moteur l'écrit dans le dossier de
 *  données de l'app, le remplace à chaque fois, et n'en rend que le nom. */
export async function preparerPourCommande(
  title: string | null,
  finition: Finition,
  onProgress?: (done: number, total: number) => void,
): Promise<Preparation> {
  if (!inTauri) {
    const res = await fetch(`/__dev/preparer-commande?finition=${finition}`, { method: "POST" });
    const text = await res.text();
    if (!res.ok) throw new Error(text);
    return JSON.parse(text);
  }
  const { listen } = await import("@tauri-apps/api/event");
  const off = await listen<string>("export:progress", (e) => {
    const m = /^render: (\d+)\/(\d+)/.exec(e.payload);
    if (m && onProgress) onProgress(Number(m[1]), Number(m[2]));
  });
  try {
    return await invoke<Preparation>("preparer_pour_commande", { titre: title, finition });
  } finally {
    off();
  }
}

/** Ask where to keep the PDF (Téléchargements by default), then render it
 *  at print resolution straight to that path. The dialog comes first: the
 *  render reopens every original at 300 dpi and takes minutes, nobody
 *  should wait through it before being asked a question. Progress arrives
 *  as (done, total) photo counts. Returns the chosen path, or null when
 *  the dialog is dismissed. Tauri only: the dev server has no engine. */
export async function exportPdf(
  title: string,
  profil: string,
  onProgress?: (done: number, total: number) => void,
): Promise<string[] | null> {
  if (!inTauri) {
    throw new Error("PDF hors application : utilisez la commande booklibre");
  }
  // The destination is asked by the engine side, never sent from here: a
  // command that wrote at any path the webview named was a primitive this
  // window had no business holding. An empty answer is a cancelled dialog.
  const { listen } = await import("@tauri-apps/api/event");
  const off = await listen<string>("export:progress", (e) => {
    const m = /^render: (\d+)\/(\d+)/.exec(e.payload);
    if (m && onProgress) onProgress(Number(m[1]), Number(m[2]));
  });
  try {
    const ecrits = await invoke<string[]>("export_pdf", { titre: title, profil });
    return ecrits.length === 0 ? null : ecrits;
  } finally {
    off();
  }
}

// ---- L'export sur iPhone (i5) ------------------------------------------------
//
// Un seul PDF, dans le dossier temporaire de l'app, que la feuille de partage
// du système emporte. Le jeton vit dans la fenêtre : iOS recharge parfois la
// page pendant que le rendu continue, et la page revenue le redemande.

/** Le PDF rendu, tel que l'écran le dit. */
export interface Exporte {
  nom: string;
  octets: number;
  secondes: number;
}

const FAUX_EXPORT: Exporte = { nom: "Album.pdf", octets: 48_300_000, secondes: 21 };

async function suivreExport<T>(
  onProgress: ((fait: number, total: number) => void) | undefined,
  agir: () => Promise<T>,
): Promise<T> {
  const { listen } = await import("@tauri-apps/api/event");
  const off = await listen<string>("export:progress", (e) => {
    const m = /^render: (\d+)\/(\d+)/.exec(e.payload);
    if (m && onProgress) onProgress(Number(m[1]), Number(m[2]));
  });
  try {
    return await agir();
  } finally {
    off();
  }
}

/** Rend le PDF de l'album ouvert. Rejette avec « export annulé » sur annulation. */
export async function exporterIphone(
  jeton: string,
  titre: string,
  onProgress?: (fait: number, total: number) => void,
): Promise<Exporte> {
  if (!inTauri) {
    for (let i = 1; i <= 24; i++) {
      await new Promise((r) => setTimeout(r, 60));
      onProgress?.(i, 24);
    }
    return FAUX_EXPORT;
  }
  return suivreExport(onProgress, () => invoke<Exporte>("export_iphone", { jeton, titre }));
}

/** Après un rechargement de la page : attend le rendu en cours, ou `null`. */
export async function exporterIphoneReprendre(
  jeton: string,
  onProgress?: (fait: number, total: number) => void,
): Promise<Exporte | null> {
  if (!inTauri) return null;
  return suivreExport(onProgress, () =>
    invoke<Exporte | null>("export_iphone_reprendre", { jeton }),
  );
}

/** Ouvre la feuille de partage. `false` quand la personne l'a refermée. */
export async function partagerExport(jeton: string): Promise<boolean> {
  if (!inTauri) return true;
  return invoke<boolean>("export_iphone_partager", { jeton });
}

// ---- Commander, par le relais (S-s3) ----------------------------------------
//
// Toutes les commandes passent par le moteur, qui seul parle au relais et
// tient dans `commande.json` le secret de chaque commande et l'adresse de sa
// page de paiement : la fenêtre ne reçoit ni l'un ni l'autre. Les refus sont
// des mots que `commande.ts::phraseErreur` traduit. Au harnais,
// `/__dev/relais/*` rejoue un faux relais en mémoire, aucun réseau.

export type Relu = { commandes: CommandeVue[]; erreur: string | null };

async function relaisDev<T>(action: string, corps: object = {}): Promise<T> {
  const res = await fetch(`/__dev/relais/${action}`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(corps),
  });
  const text = await res.text();
  if (!res.ok) throw new Error(text);
  return JSON.parse(text);
}

function relaisAppel<T>(commande: string, action: string, args: Record<string, unknown> = {}): Promise<T> {
  return inTauri ? invoke<T>(commande, args) : relaisDev<T>(action, args);
}

/** Les livres ouverts à la commande et leurs pays, ou null quand ce build ne
 *  porte aucun relais : Commander ne s'affiche alors pas. */
export const relaisLivres = () => relaisAppel<LivreOuvert[] | null>("relais_livres", "livres");

/** Le prix d'un exemplaire livré dans ce pays. `pages` : les intérieures, le
 *  moteur y ajoute les deux de la couverture. */
export const relaisPrix = (format: string, finition: Finition, pages: number, pays: string) =>
  relaisAppel<Prix>("relais_prix", "prix", { format, finition, pages, pays });

/** Le titre du dos tient-il ? Null s'il tient. Rien ne sort de la machine. */
export const verifierDos = (texte: string) =>
  relaisAppel<"caracteres" | "longueur" | null>("verifier_dos", "dos", { texte });

/** Inscrit une adresse et un pays à la liste d'attente hors de France. Le
 *  refus est un mot du moteur (`relais::code_d_attente`), lu par
 *  `commande.ts::motAttente`. */
export const relaisAttente = (email: string, pays: string, langue: string) =>
  relaisAppel<void>("relais_attente", "attente", { email, pays, langue });

/** Crée la commande du dossier préparé. `acquitte` : la case qui nomme les
 *  pages sous le plancher est cochée ; les pages, le moteur les lit dans le
 *  dossier. Rien n'est envoyé encore. */
export const relaisCreer = (pays: string, langue: string, dos: string, acquitte: boolean) =>
  relaisAppel<CommandeVue>("relais_creer", "creer", { pays, langue, dos, acquitte });

/** Envoie le PDF ; la progression arrive en octets. */
export async function relaisEnvoyer(id: string, onProgres?: (p: Progres) => void): Promise<void> {
  if (!inTauri) return relaisDev<void>("envoyer", { id });
  const { listen } = await import("@tauri-apps/api/event");
  const off = await listen<Progres>("relais:progres", (e) => onProgres?.(e.payload));
  try {
    await invoke<void>(surIphone ? "envoyer_iphone" : "relais_envoyer", { id });
  } finally {
    off();
  }
}

/** Ouvre la page de paiement dans le navigateur du système. Son adresse ne
 *  passe jamais par la fenêtre. `remplacer`, après l'avertissement seulement. */
export const ouvrirPaiement = (id: string, remplacer: boolean) =>
  relaisAppel<void>("ouvrir_paiement", "payer", { id, remplacer });

/** « Abandonner », au relais d'abord. Rend la liste, où la commande reste
 *  tant que sa page peut encore être payée. */
export const relaisAbandonner = (id: string) => relaisAppel<CommandeVue[]>("relais_abandonner", "abandonner", { id });

/** Prépare le PDF d'une commande sur iPhone, écran allumé. */
export async function preparerIphone(
  jeton: string,
  titre: string,
  finition: Finition,
  onProgress?: (fait: number, total: number) => void,
): Promise<Preparation> {
  if (!inTauri) return preparerPourCommande(titre, finition, onProgress);
  return suivreExport(onProgress, () =>
    invoke<Preparation>("preparer_iphone", { jeton, titre, finition }),
  );
}

/** Après un rechargement de la page : attend la préparation en cours, ou `null`. */
export async function preparerIphoneReprendre(
  jeton: string,
  onProgress?: (fait: number, total: number) => void,
): Promise<Preparation | null> {
  if (!inTauri) return null;
  return suivreExport(onProgress, () =>
    invoke<Preparation | null>("preparer_iphone_reprendre", { jeton }),
  );
}

/** Crée la commande de cette préparation ; redemandée, la même revient. */
export const creerIphone = (
  jeton: string,
  pays: string,
  langue: string,
  dos: string,
  acquitte: boolean,
): Promise<CommandeVue> =>
  inTauri
    ? invoke<CommandeVue>("creer_iphone", { jeton, pays, langue, dos, acquitte })
    : relaisCreer(pays, langue, dos, acquitte);

/** Après un rechargement de la page : la commande qui se créait, ou `null`. */
export const creerIphoneReprendre = async (jeton: string): Promise<CommandeVue | null> =>
  inTauri ? invoke<CommandeVue | null>("creer_iphone_reprendre", { jeton }) : null;

/** Le mode du relais compilé, `null` sans relais. Aucun appel au réseau. */
export const relaisMode = async (): Promise<Mode | null> =>
  inTauri ? invoke<Mode | null>("relais_mode") : "sandbox";

/** Prévient quand la page de paiement se referme, même si iOS a rechargé
 *  l'écran entre-temps. Rend de quoi ne plus écouter. */
export async function surPaiementFerme(fait: () => void): Promise<() => void> {
  if (!inTauri) return () => {};
  const { listen } = await import("@tauri-apps/api/event");
  return listen("paiement:ferme", fait);
}

/** Retire de la liste une commande finie, sur cette machine seulement. */
export const relaisRetirer = (id: string) => relaisAppel<CommandeVue[]>("relais_retirer", "retirer", { id });

/** Relit l'état d'une commande, ou de toutes celles qui bougent encore. */
export const relaisRelire = (id?: string) => relaisAppel<Relu>("relais_relire", "relire", { id: id ?? null });


// ---- L'aperçu partageable (A-s2) ---------------------------------------------
//
// Les appels partent du moteur, jamais de la fenêtre, et sur un geste : le
// panneau d'Envoi relit l'état à son ouverture (sans appel réseau tant que
// cette installation n'a créé aucun aperçu), puis « Partager », « Mettre à
// jour » et « Supprimer » appellent chacun le Worker. L'identifiant et le jeton
// de gestion restent dans `apercus.json` ; ce qui revient ici est une
// `VueApercu`. Au harnais, `/__dev/apercu/*` rejoue le contrat en mémoire.

async function apercuDev<T>(action: string, corps: object = {}): Promise<T> {
  const res = await fetch(`/__dev/apercu/${action}`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(corps),
  });
  const text = await res.text();
  if (!res.ok) throw new Error(text);
  return JSON.parse(text);
}

/** Ce build offre-t-il l'aperçu ? Une adresse compilée, hors version App
 *  Store : sans réseau. La démo l'offre sans rien appeler (`useApercu`). */
export async function apercuOffert(): Promise<boolean> {
  if (saveurMas()) return false;
  return inTauri ? invoke<boolean>("apercu_offert") : apercuDev<boolean>("offert");
}

/** Relit l'état de l'aperçu de l'album ouvert. Aucun appel au serveur tant
 *  que cette installation n'en a pas créé un pour cet album. */
export const apercuEtat = () =>
  inTauri ? invoke<VueApercu>("apercu_etat") : apercuDev<VueApercu>("etat");

/** Ouvre le brouillon d'un partage (ou d'une mise à jour, au même lien). */
export const apercuPreparer = (titre: string, planches: number) =>
  inTauri ? invoke<void>("apercu_preparer", { titre, planches }) : apercuDev<void>("preparer", { titre, planches });

/** Envoie une image du brouillon. Les octets partent en corps brut, pas en
 *  tableau de nombres ; le nom dans l'en-tête `nom`. */
export async function apercuImage(nom: string, octets: Uint8Array): Promise<void> {
  if (inTauri) {
    await invoke<void>("apercu_image", octets, { headers: { nom } });
    return;
  }
  const res = await fetch("/__dev/apercu/image", {
    method: "POST",
    headers: { "Content-Type": "application/octet-stream", nom },
    body: octets as unknown as BodyInit,
  });
  if (!res.ok) throw new Error(await res.text());
}

/** Publie : le lien et l'expiration que le serveur a fixés. */
export const apercuPublier = () =>
  inTauri ? invoke<VueApercu>("apercu_publier") : apercuDev<VueApercu>("publier");

/** Abandonne le brouillon en cours, sans rien supprimer en ligne. */
export const apercuAnnuler = () =>
  inTauri ? invoke<void>("apercu_annuler") : apercuDev<void>("annuler");

/** Supprime l'aperçu de l'album ouvert, chez le serveur d'abord. */
export const apercuSupprimer = () =>
  inTauri ? invoke<void>("apercu_supprimer") : apercuDev<void>("supprimer");
