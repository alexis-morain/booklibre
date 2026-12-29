// Album types and slot geometry. Since the templates became data
// (`gabarit::catalogue`), the editor draws every rectangle, anchor and type
// constant from the engine's geometry dump (`geometrie.ts`), loaded before
// the album renders: no dimension is declared twice any more. What remains
// written here is the algorithmic residue the dump cannot carry (crop
// windows, cover sheet, half-title layout), each pinned by the parity test.

import type { ReglagesCarte, SourceCarte } from "./carte";
import { geometrie, geometrieCourante, onGeometrie } from "./geometrie";

export type Slot = {
  src: string;
  focal: [number, number];
  /** Manual zoom past the cover fill, absent = 1. Never below 1. */
  zoom?: number;
  /** Caption printed under the photo. */
  caption?: string;
  /** Les mots que la machine écrit sous la photo, sa date ou son lieu, selon
   *  `Album.legendes` (1.2-b). Jamais saisis : dérivés de la photo par le
   *  moteur, posés par `edits.ts::poserMentions` et `avecMentions`. Miroir
   *  de `model.rs::Slot::mention`. */
  mention?: string;
  /** La place de la photo dans sa case quand la main l'a rétrécie :
   *  `[x, y, w, h]` en fractions de la case, coin haut gauche. Absente, elle
   *  la remplit. Se lit par `cadre.ts`. Miroir de `model.rs::Slot::cadre`. */
  cadre?: [number, number, number, number];
  /** Le bas de la photo s'assombrit sous un texte posé dessus. Il appartient à
   *  la place, comme le cadre ; absent = non. Miroir de `Slot::voile`. */
  voile?: boolean;
  /** L'angle, le bord blanc et le contour de la photo à cette place. Absent,
   *  ceux de la disposition ; présent, même vide, il les remplace. Se lit par
   *  `cadre.ts`. Miroir de `model.rs::Slot::habit`. */
  habit?: Habit;
};
/** Miroir de `habit.rs::Habit` : un zéro ne s'écrit pas. */
export type Habit = {
  /** Degrés, sens direct, autour du centre de la photo. */
  angle?: number;
  bord_mm?: number;
  /** Un nom de `contour.ts::CONTOURS` ; inconnu, la photo reste entière. */
  contour?: string;
};
export type Spread = {
  template: string;
  slots: Slot[];
  caption?: string;
  /** Free text of a `texte` spread, lines printed as typed. */
  text?: string;
  /** Touched by hand: survives any recomposition, wears the badge. */
  edited?: boolean;
  /** Pinned without being edited: same recomposition shield. */
  locked?: boolean;
  /** Free objects, mirror of `model.rs::Spread::objets`. **Their order is
   *  their depth**, and all of them sit above what the template produced.
   *  Absent = none, which is what every album composed before wave 6.2 says.
   *
   *  **These are in the engine's frame** — millimetres, origin bottom-left of
   *  the media box — because they come straight out of `album.json`, which
   *  the engine writes. Everything else on this side is top-left; `scene.ts`
   *  is where the two meet, once. */
  objets?: Objet[];
  /** Le fond de la page de gauche, `#rrggbb` ; absent, le blanc du papier.
   *  Miroir de `model.rs::Spread::fond_gauche` : additif, sans montée de
   *  schéma. Une valeur hors `#rrggbb` se lit « pas de fond » (`scene.ts`). */
  fond_gauche?: string;
  /** Le fond de la page de droite, mêmes règles. */
  fond_droite?: string;
};

/** One free object as `album.json` stores it: a box, an angle, and what
 *  fills it. Mirror of `model.rs::Objet`. */
export type Objet = {
  x: number;
  y: number;
  w: number;
  h: number;
  /** Degrees, counter-clockwise **in the engine's frame**, around the box's
   *  centre. Absent = 0. A screen turns the other way, and `scene.ts` is the
   *  one place that flips the sign. */
  angle?: number;
  /** L'encre du texte d'un bloc ou du remplissage d'un ornement, `#rrggbb`.
   *  Absente : l'encre de texte du livre pour un bloc, le noir pour un
   *  ornement. Miroir de `model.rs::Objet::couleur`, lu par `couleur::parse`
   *  côté moteur : tout ce qui n'est pas six chiffres hexadécimaux retombe
   *  sur le défaut. */
  couleur?: string;
  /** La face propre d'un bloc, copiée à côté d'`album.json` sous un nom
   *  `objet-<postscript>.ttf|otf`. Absente : la face du livre. Ignorée sur un
   *  ornement. Miroir de `model.rs::Objet::police`. */
  police?: Police;
} & ObjetContenu;

export type ObjetContenu =
  | {
      type: "texte";
      texte: string;
      taille_pt: number;
      /** Absent = the natural leading of that size (1.35 x). */
      interligne_mm?: number;
      alignement?: Alignement;
      /** Ce bloc est le titre du chapitre de sa planche, en grand : `caption`
       *  dit le même nom et sa petite légende ne s'imprime plus. */
      chapitre?: boolean;
    }
  /** A typographic ornament, named by its pack and its identifier — never by
   *  a file path, never with a drawing or a scale of its own. The box already
   *  carries the size and the angle, the pack carries the paths. La couleur
   *  est celle de l'objet. Mirror of `model.rs::Contenu::Ornement`. */
  | { type: "ornement"; pack: string; id: string }
  /** A sticker (S-s1): a coloured drawing named by its pack **and** its
   *  identifier — never a path, never a drawing or a scale of its own. Like the
   *  ornament, the box carries the size and the angle; unlike it, **the colours
   *  are the drawing's own**, so `couleur` never applies. Mirror of
   *  `model.rs::Contenu::Sticker`. */
  | { type: "sticker"; pack: string; id: string }
  /** Un aplat uni, peint **sous les photos** : sa boîte, son contour et
   *  `couleur`. Miroir de `model.rs::Contenu::Forme`. */
  | { type: "forme"; contour?: string }
  /** A map (P-s5, C-s3b): its source — the steps `debut..fin` of the
   *  `voyage.json` beside the photographs (`fin` excluded), or `source:
   *  "photos"`, the itinerary of the album's own photos — and its settings,
   *  absent when nothing is set. **Never a drawing**: the engine recomputes it
   *  and the screen reads it from `carte.ts`. Mirror of
   *  `model.rs::Contenu::Carte`. */
  | ({ type: "carte"; reglages?: ReglagesCarte } & SourceCarte);

export type Alignement = "gauche" | "centre" | "droite";

/** Le rang du bloc qui porte le titre du chapitre, ou -1. */
export function blocTitre(spread: Pick<Spread, "objets">): number {
  return (spread.objets ?? []).findIndex((o) => o.type === "texte" && o.chapitre === true);
}

/** Le bloc, titre de son chapitre ou simple texte. Le nom du chapitre suit
 *  dans `edits.ts::setObjet`. */
export function avecTitre(bloc: Extract<Objet, { type: "texte" }>, oui: boolean): Objet {
  const { chapitre: _, ...sans } = bloc;
  return oui ? { ...sans, chapitre: true } : sans;
}

/** The leading an object sets at: what an absent `interligne_mm` means.
 *  Mirror of `model.rs::Objet::interligne`, and the reason it is a function
 *  rather than a default is that the answer depends on the type size. */
export function interligneDe(objet: Objet): number {
  if (objet.type !== "texte") return 0;
  return objet.interligne_mm ?? (objet.taille_pt / (72 / 25.4)) * 1.35;
}

export type Cover = {
  title: string;
  subtitle?: string;
  photo?: Slot;
  back_text?: string;
  /** Le fond de la couverture et du dos, `#rrggbb` ; absent, le blanc
   *  papier. Miroir de `model.rs::Cover::fond`. */
  fond?: string;
  /** La photo encadrée de la quatrième (1.2-d), miroir de
   *  `model.rs::Cover::back_photo`. */
  back_photo?: PhotoQuatrieme;
  /** La face du texte de la quatrième, un fichier `objet-*` ; absente, la
   *  face du livre. */
  back_police?: Police;
  /** La taille du texte de la quatrième, en points ; absente, celle du
   *  format (`quatrieme.ts::tailleQuatrieme`). */
  back_taille_pt?: number;
  /** La face du titre, sur la première et le dos ; absente, celle des titres
   *  du livre. Les quatre se lisent par `styleCouverture.ts`. */
  title_police?: Police;
  /** La taille du titre de la première, en points ; absente, celle du format. */
  title_taille_pt?: number;
  /** La face du sous-titre ; absente, celle du livre. */
  subtitle_police?: Police;
  subtitle_taille_pt?: number;
};

export type PositionQuatrieme = "haut" | "centre" | "bas";
export type TailleQuatrieme = "petite" | "moyenne" | "grande";

/** Miroir de `model.rs::PhotoQuatrieme` : absents, `haut` et `moyenne`. */
export type PhotoQuatrieme = {
  photo: Slot;
  position?: PositionQuatrieme;
  taille?: TailleQuatrieme;
};

/** One photograph's adjustments, mirror of `model.rs::Reglage`. The
 *  transform the numbers name is defined in core (`reglage.rs`) and ported
 *  in `reglage.ts`; it is the CSS filter formula, which is what lets the
 *  screen show it with one line of style. */
export type Reglage = {
  /** Exposure, in stops of `brightness(2^expo)`, clamped to ±1. */
  expo: number;
  /** Contrast, `contrast(2^contraste)` around the 0,5 pivot, clamped to ±1. */
  contraste: number;
  /** Black and white: luma 709, the coefficients of `grayscale(1)`. */
  nb: boolean;
};

export type Album = {
  version: number;
  title: string;
  /** L'identité de l'album (schéma 7, UUID v4), tirée par le moteur à la
   *  première écriture. La fenêtre la garde telle quelle. */
  album_id?: string;
  /** L'empreinte SHA-256 de chaque photo citée, par src (schéma 7). Tenue par
   *  le moteur à l'écriture ; la fenêtre ne la lit ni ne la calcule. Le
   *  dossier des photos, lui, ne voyage pas dans l'album : il est propre à
   *  chaque machine (`OpenedAlbum.racine`). */
  photos?: Record<string, string>;
  trim_mm: { w: number; h: number };
  bleed_mm: number;
  spreads: Spread[];
  cover?: Cover;
  /** What the composition measured, kept for the colophon page. Absent on
   *  albums composed before the page existed: the page is then not offered,
   *  because nothing here can be invented after the fact. The shape is
   *  opaque to the front, which only asks the engine to render it. */
  colophon?: unknown;
  /** Non-destructive adjustments, keyed by `Slot::src`: a property of the
   *  photograph, never of the cell. Applied at render time only, never an
   *  octet on the original. Absent = none; an identity entry leaves the
   *  table at the edit that produced it (`edits.ts::setReglage`). */
  reglages?: Record<string, Reglage>;
  /** The face the whole book is set in, copied into the album's folder.
   *  Absent = the face the engine ships, which is what every album composed
   *  before the picker says, and it needs nothing to say it. The file name
   *  is one of two the engine writes; nothing here ever looks a font up by
   *  name on the machine that opens the album. */
  police?: Police;
  /** The pace the album was composed at (`layout::Densite`). Absent means
   *  the default, `equilibree`: the engine does not write it then. */
  densite?: "aeree" | "equilibree" | "dense";
  /** Ce que la machine écrit sous chaque photo (1.2-b). Absent = rien.
   *  Miroir de `model.rs::Legendes`. */
  legendes?: Legendes;
  /** La page « Le voyage en chiffres » est posée (P-s6). */
  chiffres?: boolean;
  /** Le lien de l'aperçu partageable (A-s2). Ni identifiant ni jeton : ils
   *  restent dans les données de l'app, et un dossier copié porte le lien sans
   *  le droit de le gérer. Poser ou retirer ce champ n'est pas une retouche :
   *  `apercu.ts::avecApercuPartout` le fait hors de l'historique. */
  apercu?: { url: string; expire_le: string };
  /** Les ouvertures de pays refusées (`JP`, `JP-2`). Miroir de
   *  `model.rs::Album::pays_refuses`. */
  pays_refuses?: string[];
  /** La face des titres (T-s1) : légendes de chapitre, titre de couverture et
   *  du dos. Absente = la face du livre. Miroir de `model.rs::Album::police_titres`,
   *  additif ; son fichier est un `objet-*`. Rien ne l'affiche encore : la face
   *  des titres à l'écran attend T-s2. */
  police_titres?: Police;
  /** Le corps des légendes de tout le livre. Absent = normal. Miroir de
   *  `model.rs::TailleLegendes` : une valeur inconnue se lit normale. */
  taille_legendes?: TailleLegendes;
  /** La face des légendes, photos et planches. Absente : les premières dans la
   *  face du livre, les secondes dans celle des titres. */
  police_legendes?: Police;
  /** Le nom du thème posé, pour l'écran seulement : ses valeurs sont copiées
   *  dans les champs de l'album, et le rendu ne lit jamais ce nom
   *  (`theme.ts`). */
  theme?: string;
};

/** Les tailles agrandies ; la normale ne s'écrit pas. */
export type TailleLegendes = "grande" | "tres_grande";

/** Le réglage « sous les photos ». */
export type Legendes = {
  contenu: "date" | "lieu" | "date_lieu";
  date: "jour" | "court" | "mois";
  /** La langue des mots, celle de l'interface au moment du choix. */
  langue: "fr" | "en";
  /** La météo de l'étape au bout de la mention, dans un album de voyage
   *  (P-s6). Absente = fausse. */
  meteo?: boolean;
};

/** The chosen face, as `album.json` records it: the file beside it, and who
 *  that face was when it was picked. */
export type Police = {
  fichier: string;
  postscript: string;
  nom: string;
};


export type OpenedAlbum = {
  album: Album;
  dir: string;
  /** Le dossier des photos sur cette machine, tel que l'ouverture l'a résolu
   *  (ou celui qu'on attendait, quand rien ne porte les photos). */
  racine: string;
  /** Les photos de l'album que la résolution n'a trouvées nulle part. */
  manquantes?: number;
  root_present: boolean;
  /** Version App Store seulement : le bac à sable ne lit plus le dossier de
   *  photos, la personne doit le rechoisir (`racine.ts`). */
  dossier_a_revoir: boolean;
  /** Every source with a cached thumbnail: shown photos plus discarded. */
  thumb_srcs: string[];
  /** Un `voyage.json` est à côté des photos : les cases « Météo » et « Le
   *  voyage en chiffres » se montrent (P-s3). */
  voyage?: boolean;
};

/** One photo curation set aside, as written in curation.json. */
export type Discard = {
  src: string;
  reason: string;
  kept?: string;
  focal: [number, number];
};

/** Every template with its photo count, in catalogue order, straight from
 *  the engine's dump. */
export function templates(): [string, number][] {
  return geometrieCourante().ordre;
}

export function templateCapacity(name: string): number {
  return templates().find(([t]) => t === name)?.[1] ?? 1;
}

/** The engine's own count table (`fallbacks` in the dump). Counts without
 *  an exact template (5, 7) drop to the largest one below. */
export function templateForCount(n: number): [string, number] | null {
  if (n <= 0) return null;
  const table = geometrieCourante().fallbacks;
  return table[String(Math.min(n, 9))] ?? null;
}

/** Where a spread lands after a loss, `_verso` side kept when it exists. */
export function fallbackTemplate(
  current: string,
  remaining: number,
): { template: string; capacity: number } | null {
  const fam = templateForCount(remaining);
  if (!fam) return null;
  const [family, capacity] = fam;
  const verso = `${family}_verso`;
  const keepVerso =
    current.endsWith("_verso") && templates().some(([t]) => t === verso);
  return { template: keepVerso ? verso : family, capacity };
}

/** Millimetres, origin top-left of the spread's media box (bleed included). */
/**
 * La boîte de contenu d'une page, marges comprises, **en repère moteur**.
 *
 * Lue du dump plutôt que recalculée : c'est `pdf.rs::page_box` qui décide
 * qu'une demi-gouttière reste du côté du pli, et l'éditeur n'a pas à
 * redécouvrir cette règle pour poser un bloc. Le repli garde la formule, pour
 * qu'un dump d'avant ce champ n'empêche pas de poser un bloc.
 */
export function boiteDePage(droite: boolean, g: SpreadGeometry): Rect {
  const dump = geometrieCourante().pages?.[droite ? 1 : 0];
  if (dump) return { x: dump[0], y: dump[1], w: dump[2], h: dump[3] };
  const moitie = g.w / 2;
  return {
    x: droite ? moitie + g.gutter / 2 : g.margin,
    y: g.margin,
    w: moitie - g.margin - g.gutter / 2,
    h: g.h - 2 * g.margin,
  };
}

/** Points to millimetres, exactly as the engine computes it.
 *
 *  Not the dump's rounded 0.352778: a free block decides where its lines
 *  break on this number, and a rounding that moved a break would put one line
 *  on the screen and another in the PDF. */
export const PT_MM = 25.4 / 72;

export type Rect = { x: number; y: number; w: number; h: number };

export type SpreadGeometry = {
  w: number;
  h: number;
  margin: number;
  gutter: number;
  /** Bleed on every side; the trimmed spread is the media inset by this much. */
  bleed: number;
  /** Les points que les légendes du livre ajoutent au corps normal, absents
   *  quand il l'est : la place d'une légende en dépend. */
  legendes?: number;
};

/** Full geometry of a spread, from the dump: the media box of two trimmed
 *  pages plus bleed all round, and the margins the engine derived. Mirror of
 *  `pdf::geometry`, whose struct carries the same name. */
export function spreadGeometry(album: Album): SpreadGeometry {
  const d = geometrie(album.trim_mm, album.bleed_mm);
  const legendes = d.tailles_legendes[album.taille_legendes ?? "normale"];
  return {
    ...d.media,
    bleed: d.bleed_mm,
    ...(legendes ? { legendes } : {}),
  };
}

/** Les cotes d'un palier de légende : corps et descente sous la photo. */
export function cotesLegendes(
  g: SpreadGeometry,
): { photoMm: number; plancheMm: number; descenteMm: number } {
  if (!g.legendes) {
    return {
      photoMm: PHOTO_CAPTION_SIZE_MM,
      plancheMm: CAPTION_SIZE_MM,
      descenteMm: PHOTO_CAPTION_DROP_MM,
    };
  }
  const c = geometrie(trimOf(g), g.bleed).cotes_legendes[g.legendes];
  return { photoMm: c.photo_mm, plancheMm: c.planche_mm, descenteMm: c.descente_mm };
}

/**
 * Share of the margin a text keeps, at the very least, from the trimmed edge.
 * Hydrated from the dump, like every constant below.
 */
export let CAPTION_SAFE = 0.5;

/** Part de la marge gardée entre une légende et le bord extérieur (hydratée). */
export let CAPTION_RETRAIT = 0.57;

/** Ce qu'une légende garde au moins de blanc jusqu'à la coupe (hydraté). */
export let CAPTION_MARGE_MM = 10;

/** The trim behind a geometry: exact, because the media box was built from
 *  it by additions a subtraction undoes without loss. */
function trimOf(g: SpreadGeometry): { w: number; h: number } {
  return { w: (g.w - 2 * g.bleed) / 2, h: g.h - 2 * g.bleed };
}

/** Slot rectangles for a template, top-left origin, ready for CSS: the
 *  engine's own rectangles, truncated like `slots_for` truncates. */
export function slotsFor(template: string, n: number, g: SpreadGeometry): Rect[] {
  const d = geometrie(trimOf(g), g.bleed);
  const t = d.templates[template];
  // A template the catalogue does not know (album.json repaired by hand):
  // the engine falls back to one margined box, and so does the view.
  const slots = t
    ? t.slots
    : [
        [
          g.margin,
          g.margin,
          g.w / 2 - g.margin - g.gutter / 2,
          g.h - 2 * g.margin,
        ],
      ];
  return slots.slice(0, Math.max(n, 1)).map(([x, y, w, h]) => ({
    x,
    y: g.h - (y + h),
    w,
    h,
  }));
}

/** L'angle et le bord blanc de chaque case d'un gabarit : ceux du dump, que le
 *  moteur écrit une fois (`gabarit::cases`). Un gabarit droit, ou qu'aucun dump
 *  ne porte, n'en a aucun : le tableau est vide et les cases sont droites. */
export function carnetsFor(
  template: string,
  n: number,
  g: SpreadGeometry,
): { angle: number; bordMm: number }[] {
  const t = geometrie(trimOf(g), g.bleed).templates[template];
  if (!t?.carnet) return [];
  return t.carnet.angles
    .slice(0, Math.max(n, 1))
    .map((angle, i) => ({ angle, bordMm: t.carnet!.bords[i] ?? 0 }));
}

/** Les cases que relie le pointillé d'une frise, `[0, 0]` partout ailleurs. */
export function filFor(template: string, g: SpreadGeometry): [number, number] {
  return geometrie(trimOf(g), g.bleed).templates[template]?.carnet?.fil ?? [0, 0];
}

/** Caption type size: 9 pt, in millimetres (hydrated). */
export let CAPTION_SIZE_MM = 9 * 0.352778;

/**
 * Where the chapter caption goes, top-left origin: the engine computed one
 * anchor per photo count, because the free spot moves with the rectangles.
 */
export function captionAnchor(template: string, n: number, g: SpreadGeometry): Rect {
  const d = geometrie(trimOf(g), g.bleed);
  const t = d.templates[template];
  const caps = g.legendes
    ? (t?.captions_agrandies[g.legendes] ?? [d.anchors.legende_inconnu_agrandie[g.legendes]])
    : (t?.captions ?? [d.anchors.legende_inconnu]);
  const at = caps[Math.max(0, Math.min(n, caps.length - 1))];
  return { x: at[0], y: g.h - at[1], w: 0, h: 0 };
}

/**
 * The part of an image a cover-crop into `rect` shows, in image pixels:
 * `[x0, y0, vw, vh]`, top-left origin. Port of `pdf.rs::crop_window`; the
 * parity test compares both over the engine's sample dump. The crop editor
 * converts pointer deltas with it, so a drag moves the print's crop, not an
 * approximation of it.
 *
 * `focal` is a point of the image, as a fraction of its width and height:
 * the window centres on it, and only the image borders may move it off
 * centre. Ratio-invariant by construction — see the Rust twin for why the
 * pre-schema-2 meaning was not.
 */
export function cropWindow(
  rect: { w: number; h: number },
  iw: number,
  ih: number,
  focal: [number, number],
  zoom: number,
): [number, number, number, number] {
  const s = Math.max(rect.w / iw, rect.h / ih) * Math.max(zoom, 1);
  const vw = rect.w / s;
  const vh = rect.h / s;
  const clamp = (v: number, lo: number, hi: number) =>
    Math.min(Math.max(v, lo), hi);
  const x0 = clamp(clamp(focal[0], 0, 1) * iw - vw / 2, 0, Math.max(iw - vw, 0));
  const y0 = clamp(clamp(focal[1], 0, 1) * ih - vh / 2, 0, Math.max(ih - vh, 0));
  return [x0, y0, vw, vh];
}

/**
 * How far a photo can slide inside its cell, in the unit `rect` is given in.
 *
 * A cover-crop scales the photo until it covers the cell, so the room to slide
 * is whatever hangs over the edges. When photo and cell share an aspect ratio
 * the overhang is zero on both axes and there is nothing to drag — and that is
 * not a corner case: the composer places photos in cells fitted to their
 * shape, so the better it does its job the more often this happens. Measured
 * on the reference sets, 26 % to 82 % of placed photos have no room at all at
 * zoom 1. Zooming past the fill is what buys it back.
 *
 * Same arithmetic as `cropWindow` above, read the other way round: that one
 * says which pixels show, this one says how many are left over.
 */
export function slidingRoom(
  rect: { w: number; h: number },
  iw: number,
  ih: number,
  zoom = 1,
): { x: number; y: number } {
  if (iw <= 0 || ih <= 0) return { x: 0, y: 0 };
  const { x, y } = imageSpan(rect, iw, ih, zoom);
  return { x: x - rect.w, y: y - rect.h };
}

/**
 * How much room the whole photo takes, in the unit `rect` is given in — the
 * cover-crop scale applied to the full image, overhang included.
 *
 * This is the denominator of a manual crop since schema 2: `focal` is a point
 * of the image, so dragging by one unit moves it by `1 / span` of the image,
 * whatever the cell's ratio. `slidingRoom` above is this minus the cell, and
 * answers the other question — whether a drag can move anything at all.
 */
export function imageSpan(
  rect: { w: number; h: number },
  iw: number,
  ih: number,
  zoom = 1,
): { x: number; y: number } {
  if (iw <= 0 || ih <= 0) return { x: 0, y: 0 };
  const s = Math.max(rect.w / iw, rect.h / ih) * Math.max(zoom, 1);
  return { x: iw * s, y: ih * s };
}

/** Hard bounds of the manual zoom: 1 = exact fill, 4 = enough to isolate a
 *  face without ever printing mush. */
export const ZOOM_MIN = 1;
export const ZOOM_MAX = 4;

/** Photo captions: baseline this far under the slot (hydrated). */
export let PHOTO_CAPTION_SIZE_MM = 7 * 0.352778;
export let PHOTO_CAPTION_DROP_MM = 3.4;

/** Free-text pages (hydrated). */
export let TEXT_SIZE_MM = 11 * 0.352778;
export let TEXT_LEADING_MM = 6.4;

/** First baseline of a `texte` spread, top-left origin (the engine works
 *  bottom-up; the flip happens here like in slotsFor). */
export function textAnchor(g: SpreadGeometry): { x: number; y: number } {
  const [x, y] = geometrie(trimOf(g), g.bleed).anchors.texte;
  return { x, y: g.h - y };
}

/** The colophon spread: quieter than a text page and low on the recto. */
export const COLOPHON_TEMPLATE = "colophon";
export let COLOPHON_SIZE_MM = 8.5 * PT_MM;
export let COLOPHON_LEADING_MM = 4.6;

/** Ce qu'une ligne de texte garde de blanc jusqu'au pli (hydraté). */
export let MARGE_PLI_MM = 10;

/** Où commence une légende, et l'échelle de son corps, pour garder sa marge au
 *  pli et au bord extérieur : le miroir de `pdf::caption_pose`, qui dit la
 *  règle. */
export function captionPose(
  x: number,
  largeMm: number,
  limiteMm: number,
  g: SpreadGeometry,
): { x: number; echelle: number } {
  const pli = g.w / 2;
  const retrait = g.bleed + Math.max(g.margin * CAPTION_RETRAIT, CAPTION_MARGE_MM);
  const [debut, bord] =
    x <= pli - MARGE_PLI_MM
      ? [Math.max(x, retrait), pli - MARGE_PLI_MM]
      : [Math.max(x, pli + MARGE_PLI_MM), g.w - retrait];
  const fin = debut > x ? Math.min(Math.max(limiteMm, x + largeMm), bord) : bord;
  return { x: debut, echelle: largeMm <= fin - debut ? 1 : (fin - debut) / largeMm };
}

/** Ce qu'un bloc de texte garde de blanc jusqu'au bord de coupe (hydraté). */
export let TEXTE_MARGE_MM = 10;

/** La largeur d'une ligne de page de texte ou de colophon : de l'ancre à la
 *  marge de coupe. */
export function textePlace(g: SpreadGeometry): number {
  return g.w - g.bleed - TEXTE_MARGE_MM - textAnchor(g).x;
}

/** Où se pose une page de texte ou le colophon, et à quelle échelle : le
 *  miroir de `colophon::pose`. Le bloc monte pour garder sa marge, et ne rapetisse que si
 *  une ligne est trop large ou la page trop courte. */
export function textePose(
  g: SpreadGeometry,
  colophon: boolean,
  dernierMm: number,
  largeMm: number,
): { at: { x: number; y: number }; echelle: number } {
  const { anchors } = geometrie(trimOf(g), g.bleed);
  const [x, y] = colophon ? anchors.colophon : anchors.texte;
  const corps = colophon ? COLOPHON_SIZE_MM : TEXT_SIZE_MM;
  const marge = g.bleed + TEXTE_MARGE_MM;
  const echelle = Math.min(
    1,
    (g.w - marge - x) / largeMm,
    (g.h - 2 * marge) / (dernierMm + corps * 1.35),
  );
  const bas = Math.max(y, marge + (dernierMm + corps * 0.3) * echelle);
  return { at: { x, y: g.h - bas }, echelle };
}

/** La première de couverture (hydraté) : les corps à 210 mm de large, et le
 *  retrait du bloc de titre en part de la page. */
export let TITLE_PT_AT_210 = 26;
export let SUBTITLE_PT_AT_210 = 12;
export let TITLE_INSET = 0.09;

/** The half-title spread: two sizes on one page, so it carries its own
 *  layout (`gardeLayout`), the algorithm pinned by the dump's samples. */
export const GARDE_TEMPLATE = "garde";
export let GARDE_TITRE_MM = 18 * 0.352778;
export let GARDE_TITRE_MIN_MM = 5.9 * 0.352778;
export let GARDE_LIGNE_MM = 9.5 * 0.352778;
export let GARDE_LIGNE_LEADING_MM = 5;
export let GARDE_APRES_TITRE_MM = 14;

/** The longest title the field accepts. The engine measured, on every
 *  format and in the face the PDF embeds, that a title of this length
 *  still prints whole on the half-title (hydrated). */
export let TITRE_MAX = 64;

/** The title the book wears: the cover's when it was given one of its own,
 *  the album's name otherwise. Port of `cover.rs::titre_du_livre`. The
 *  half-title prints this, so a book called « Un été » on its cover is not
 *  called something else three pages later. */
export function titreDuLivre(album: Album): string {
  // Tel que la couverture l'écrit, comme `cover::titre_du_livre` : seul un titre
  // blanc cède la place à celui de l'album, le titre lui-même n'est jamais rogné.
  const c = album.cover?.title;
  return c && c.trim() ? c : album.title;
}

export function gardeAnchor(g: SpreadGeometry): { x: number; y: number } {
  const [x, y] = geometrie(trimOf(g), g.bleed).anchors.garde;
  return { x, y: g.h - y };
}

/** The room a line has on that page, from there to the outer margin. */
export function gardePlace(g: SpreadGeometry): number {
  return geometrie(trimOf(g), g.bleed).anchors.garde_place;
}

/** One line of the half-title, ready to draw. Port of `garde.rs::Ligne`,
 *  with `dy` growing downward like everything else on this side. */
export type GardeLigne = { texte: string; tailleMm: number; dyMm: number };

/**
 * The stored text laid out: the first line is the title, at the size that
 * fits the page, and every other non-empty line is quiet under it. The blank
 * line of the stored text is spacing, not a line to draw.
 *
 * `mesure` is the caller's own width measurement in the embedded face: the
 * engine fits the title against the widths the PDF draws, and the editor has
 * to fit it against the same ones or show a size the print will not use.
 */
export function gardeLayout(
  text: string,
  placeMm: number,
  mesure: (s: string, tailleMm: number) => number,
): GardeLigne[] {
  const lignes = text.split("\n");
  if (lignes.length === 0) return [];
  const titre = lignes[0];
  const taille = (l: string, nominal: number) => {
    const large = mesure(l, nominal);
    return large <= placeMm || large <= 0
      ? nominal
      : Math.max((nominal * placeMm) / large, GARDE_TITRE_MIN_MM);
  };
  const out: GardeLigne[] = [
    { texte: titre, tailleMm: taille(titre, GARDE_TITRE_MM), dyMm: 0 },
  ];
  lignes
    .slice(1)
    .filter((l) => l.trim() !== "")
    .forEach((l, i) =>
      out.push({
        texte: l,
        // Une ligne écrite pour une page plus large (un album d'avant).
        tailleMm: taille(l, GARDE_LIGNE_MM),
        dyMm: GARDE_APRES_TITRE_MM + i * GARDE_LIGNE_LEADING_MM,
      }),
    );
  return out;
}

/** Reference paper weight of the spine coefficients (hydrated). */
export let GRAMMAGE_REFERENCE = 150;
export let GRAMMAGE_DEFAUT = 150;

/** The spine parameters a printer profile carries, as `printer.rs`
 *  serialises them. Declared here so the geometry below takes plain data and
 *  the parity check can feed it without the bridge. */
export type DosProfil =
  | { mode: "fourni" }
  | { mode: "calcule"; mm_par_feuille: number; constante_mm: number };

/**
 * Spine width in millimetres, or null when the supplier builds its own.
 * Port of `PrinterProfile::dos_mm`: the coefficients belong to the profile
 * and never to this file, so the day a supplier confirms its formula one
 * edit moves both the editor and the printed sheet. The provisional value is
 * flagged where it shows, not here.
 */
export function spineMm(
  dos: DosProfil,
  pages: number,
  grammage = GRAMMAGE_DEFAUT,
): number | null {
  if (dos.mode === "fourni") return null;
  // A sheet is two pages, and heavier paper thickens the spine pro rata.
  const feuilles = pages / 2;
  return (
    feuilles * dos.mm_par_feuille * (grammage / GRAMMAGE_REFERENCE) +
    dos.constante_mm
  );
}

/** The flat cover sheet, in millimetres. Port of `cover.rs::geometry`: back
 *  cover, spine, front, plus the profile's bleed on the outer edges. */
export type CoverSheet = {
  w: number;
  h: number;
  /** `[x, width]` of each trim panel, left to right. */
  back: [number, number];
  spine: [number, number] | null;
  front: [number, number];
};

export function coverSheet(
  album: { trim_mm: { w: number; h: number }; spreads: unknown[] },
  profil: {
    dos: DosProfil;
    bleed_mm: { haut: number; bas: number; exterieur: number };
  },
): CoverSheet {
  const pages = album.spreads.length * 2;
  const spine = spineMm(profil.dos, pages);
  const s = spine ?? 0;
  const ext = profil.bleed_mm.exterieur;
  return {
    w: album.trim_mm.w * 2 + s + ext * 2,
    h: album.trim_mm.h + profil.bleed_mm.haut + profil.bleed_mm.bas,
    back: [ext, album.trim_mm.w],
    spine: spine === null ? null : [ext + album.trim_mm.w, spine],
    front: [ext + album.trim_mm.w + s, album.trim_mm.w],
  };
}

/**
 * La surface où la photo de première s'imprime chez un fournisseur, en mm.
 * Port de `cover.rs::photo_rect_du_profil` : sur la feuille à plat, du bout
 * du dos au bord droit, toute la hauteur ; sur une feuille seule, toute la
 * feuille. Le choix de la photo y mesure ses ppi, contre ceux du profil.
 */
export function surfacePhotoCouverture(
  album: { trim_mm: { w: number; h: number }; spreads: unknown[] },
  profil: Parameters<typeof coverSheet>[1] & { fichiers: "un" | "deux" },
): { w: number; h: number } {
  const b = profil.bleed_mm;
  if (profil.fichiers === "un") {
    return { w: album.trim_mm.w + b.exterieur * 2, h: album.trim_mm.h + b.haut + b.bas };
  }
  const sheet = coverSheet(album, profil);
  const x = sheet.spine ? sheet.spine[0] + sheet.spine[1] : sheet.front[0];
  return { w: sheet.w - x, h: sheet.h };
}

/** Below this a spine is a fold, not a surface: no title on it (hydrated). */
export let SPINE_TEXT_MIN_MM = 9;

/** Longest side of a cached thumbnail (hydrated from `thumb.rs`).
 *  A thumbnail below this size was never downscaled, so its pixel count is
 *  the original's: the only case where the editor knows a photo's true
 *  resolution without reopening the file. */
export let THUMB_SIZE = 1600;

/** Below this effective resolution a cell prints visibly soft: the floor
 *  the preflight blocks on (hydrated from `audit.rs`). */
export let MIN_EFFECTIVE_PPI = 250;

/**
 * Effective print resolution of a photo in a cell, in ppi. Port of the
 * preflight's own rule (`prevol.rs`, règle `resolution`): the cover-crop
 * scale of `print.rs::print_scale`, times the manual zoom, which crops
 * further into the same pixels.
 */
export function effectivePpi(
  rect: { w: number; h: number },
  pixelW: number,
  pixelH: number,
  zoom = 1,
): number {
  if (pixelW <= 0 || pixelH <= 0) return Infinity;
  const mmPerPixel = Math.max(rect.w / pixelW, rect.h / pixelH);
  return 25.4 / (mmPerPixel * Math.max(zoom, 1));
}

/** Mean luminance under which a photo prints noticeably darker than it
 *  looks on screen, on the 0..255 scale `analyze.rs::exposure_score` works
 *  in. Measured on the reference sets rather than guessed: at 60 it marks
 *  4 of the 294 placed photos of corse-2013, mauritanie-2019 and
 *  random-2024, all four real night shots. The engine's own dark penalty
 *  starts at 70, which would have marked ordinary evening photos too, and
 *  a badge that fires on ordinary photos teaches people to ignore badges. */
export const DARK_MEAN_LUMA = 60;

// ---- hydration ----------------------------------------------------------
// The bindings above keep their historical defaults only until the first
// dump lands; from then on the engine's numbers are the numbers. `let` plus
// a hook, so the two hundred call sites read a constant and the constant
// still has exactly one source.
onGeometrie((d) => {
  const c = d.constantes;
  CAPTION_SAFE = c.caption_safe;
  CAPTION_RETRAIT = c.caption_retrait;
  CAPTION_MARGE_MM = c.caption_marge_mm;
  CAPTION_SIZE_MM = c.caption_size_mm;
  PHOTO_CAPTION_SIZE_MM = c.photo_caption_size_mm;
  PHOTO_CAPTION_DROP_MM = c.photo_caption_drop_mm;
  TEXT_SIZE_MM = c.text_size_mm;
  TEXT_LEADING_MM = c.text_leading_mm;
  COLOPHON_SIZE_MM = c.colophon_size_mm;
  COLOPHON_LEADING_MM = c.colophon_leading_mm;
  MARGE_PLI_MM = c.marge_pli_mm;
  TEXTE_MARGE_MM = c.texte_marge_mm;
  TITLE_PT_AT_210 = c.title_pt_at_210;
  SUBTITLE_PT_AT_210 = c.subtitle_pt_at_210;
  TITLE_INSET = c.title_inset;
  GARDE_TITRE_MM = c.garde_titre_mm;
  GARDE_TITRE_MIN_MM = c.garde_titre_min_mm;
  GARDE_LIGNE_MM = c.garde_ligne_mm;
  GARDE_LIGNE_LEADING_MM = c.garde_ligne_leading_mm;
  GARDE_APRES_TITRE_MM = c.garde_apres_titre_mm;
  TITRE_MAX = c.titre_max;
  SPINE_TEXT_MIN_MM = c.spine_text_min_mm;
  GRAMMAGE_REFERENCE = c.grammage_reference;
  GRAMMAGE_DEFAUT = c.grammage_defaut;
  MIN_EFFECTIVE_PPI = c.min_effective_ppi;
  THUMB_SIZE = c.thumb_size;
});
