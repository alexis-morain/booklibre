/**
 * Un texte ou un dessin sous le doigt, sans écran (iPhone).
 *
 * Aucune règle neuve : la naissance est celle d'`edits.ts`, le pli et la marge
 * ceux de `scene.ts`, la taille par un coin celle du calque de l'ordinateur.
 * Ce qui s'ajoute tient à l'écran étroit : la boîte d'un texte suit ses lignes,
 * et rien ne part là où un doigt ne le rattraperait pas.
 */
import { PT_MM, type Album, type Objet, type Rect, type SpreadGeometry } from "./album";
import {
  addObjet,
  addOrnement,
  addSticker,
  gardesDePose,
  removeObjet,
  setObjet,
} from "./edits";
import { familleObjet, measureMm } from "./font";
import { tailler, type PoseObjet } from "./ObjetLibreCalque";
import {
  angleEcran,
  centre,
  corners,
  coteDe,
  coteDuGlisse,
  pageDePose,
  replier,
  retenirAuPli,
  retournerBoite,
  tourner,
  type Cote,
  type Measure,
  type Point,
} from "./scene";

type Texte = Extract<Objet, { type: "texte" }>;
const ORIGINE: Point = { x: 0, y: 0 };
const INTERLIGNE = 1.35;
/** Les corps que « plus petit » et « plus grand » parcourent, en points. */
const CORPS = [8, 10, 12, 14, 18, 22, 26, 32, 40, 50, 64, 80, 96];
const LARGEUR_MIN = 15;
/** À moins de cela d'un angle droit, c'est lui qu'on visait. */
const AIMANT = 4;
const CRAN = 15;

// ---- d'un repère à l'autre ----

export const poseDe = (o: Objet, g: SpreadGeometry): PoseObjet => ({
  rect: retournerBoite({ x: o.x, y: o.y, w: o.w, h: o.h }, g),
  angle: o.angle ?? 0,
});

export function avecPose<T extends Objet>(o: T, p: PoseObjet, g: SpreadGeometry): T {
  const { angle: _, ...reste } = o;
  const pose = { ...reste, ...retournerBoite(p.rect, g) } as T;
  return p.angle === 0 ? pose : { ...pose, angle: p.angle };
}

// ---- le texte et sa boîte ----

const mesureDe = (o: Texte, mesure: Measure): Measure => {
  const famille = o.police ? familleObjet(o.police) : undefined;
  return (s, mm) => mesure(s, mm, famille);
};

/** Ce que ses lignes occupent, comme la scène le compte (`objetLibre`). */
export function hauteurDuTexte(o: Texte, mesure: Measure = measureMm): number {
  const mm = o.taille_pt * PT_MM;
  const n = replier(o.texte, o.w, mm, mesureDe(o, mesure)).lignes.length;
  return (n - 1) * (o.interligne_mm ?? mm * INTERLIGNE) + mm * INTERLIGNE;
}

export const motTropLarge = (o: Texte, mesure: Measure = measureMm): boolean =>
  replier(o.texte, o.w, o.taille_pt * PT_MM, mesureDe(o, mesure)).tropLarge;

/** La boîte à la hauteur de ses lignes, son haut en place. Ce qui grandit
 *  jusqu'à sortir par le bas remonte dans la page. */
export function caler(o: Texte, g: SpreadGeometry, mesure: Measure = measureMm): Texte {
  const h = hauteurDuTexte(o, mesure);
  if (Math.abs(h - o.h) < 1e-6) return o;
  const pose = poseDe(o, g);
  // Une hauteur se change comme un coin se tire, dans les axes de la boîte.
  const d = tourner({ x: 0, y: h - o.h }, ORIGINE, pose.angle);
  let rect = tailler(pose, 2, d.x, d.y).rect;
  if (h > o.h) {
    const ys = corners(rect, pose.angle).map((p) => p.y);
    const [haut, bas] = [g.margin, g.h - g.margin];
    const trop = Math.max(...ys) - bas;
    if (trop > 0) rect = { ...rect, y: rect.y - Math.min(trop, Math.max(0, Math.min(...ys) - haut)) };
  }
  return avecPose(o, { ...pose, rect: retenirAuPli(rect, pose.angle, g, coteDe(pose.rect, g)) }, g);
}

/** Changer de corps : l'interligne choisi suit, la boîte aussi. */
export function auCorps(o: Texte, pt: number, g: SpreadGeometry, mesure: Measure = measureMm): Texte {
  const suivant: Texte = { ...o, taille_pt: pt };
  if (o.interligne_mm !== undefined) suivant.interligne_mm = (o.interligne_mm * pt) / o.taille_pt;
  return caler(suivant, g, mesure);
}

export const corpsVoisin = (pt: number, sens: 1 | -1): number | null =>
  (sens === 1 ? CORPS.find((c) => c > pt) : [...CORPS].reverse().find((c) => c < pt)) ?? null;

const auPlusGrand = (o: Texte, haut: number, mesure: Measure): Texte | null => {
  for (const pt of [o.taille_pt, ...[...CORPS].reverse().filter((c) => c < o.taille_pt)]) {
    const essai: Texte = { ...o, taille_pt: pt };
    if (o.interligne_mm !== undefined) essai.interligne_mm = (o.interligne_mm * pt) / o.taille_pt;
    if (hauteurDuTexte(essai, mesure) <= haut) return essai;
  }
  return null;
};

function blocOu(album: Album, planche: number, index: number | null, droite: boolean) {
  const spread = album.spreads[planche];
  if (!spread) return null;
  const { g, page, photos } = gardesDePose(album, spread, droite);
  const base = index === null ? addObjet(album, planche, page, photos) : album;
  const i = index ?? (base.spreads[planche].objets?.length ?? 1) - 1;
  const o = base.spreads[planche].objets?.[i];
  return o?.type === "texte" ? { base, i, o, g, page } : null;
}

/** Ce texte tient-il sur une page, fût-ce au plus petit corps ? */
export function texteTient(
  album: Album,
  planche: number,
  index: number | null,
  droite: boolean,
  texte: string,
  mesure: Measure = measureMm,
): boolean {
  const b = blocOu(album, planche, index, droite);
  return !!b && auPlusGrand({ ...b.o, texte }, b.page.h, mesure) !== null;
}

/** Écrire un texte posé, ou en poser un (`index` nul). Vide, il ne reste pas ;
 *  trop long pour la page à ce corps, il rapetisse. */
export function ecrireObjet(
  album: Album,
  planche: number,
  index: number | null,
  droite: boolean,
  texte: string,
  mesure: Measure = measureMm,
): Album {
  if (texte === "") return index === null ? album : removeObjet(album, planche, index);
  const b = blocOu(album, planche, index, droite);
  if (!b || (index !== null && b.o.texte === texte)) return album;
  const ecrit = { ...b.o, texte };
  return setObjet(b.base, planche, b.i, caler(auPlusGrand(ecrit, b.page.h, mesure) ?? ecrit, b.g, mesure));
}

// ---- poser ----

type Reliure = Parameters<typeof pageDePose>[1];

/** La page que les photos laissent le plus libre ; à égalité, celle de
 *  l'ordinateur. Vrai : la droite. */
export function pageLibre(album: Album, planche: number, profil: Reliure): boolean {
  if (pageDePose(planche, profil)) return true;
  const spread = album.spreads[planche];
  if (!spread) return false;
  const { g, photos } = gardesDePose(album, spread, false);
  const pli = g.w / 2;
  const prise = (de: number, a: number) =>
    photos.reduce((n, r) => n + Math.max(0, Math.min(r.x + r.w, a) - Math.max(r.x, de)) * r.h, 0);
  return prise(pli, g.w) < prise(0, pli) - 1;
}

export function poserDessin(
  album: Album,
  planche: number,
  droite: boolean,
  type: "sticker" | "ornement",
  pack: string,
  id: string,
  rapport: number,
): Album {
  const spread = album.spreads[planche];
  if (!spread) return album;
  const { page, photos } = gardesDePose(album, spread, droite);
  return (type === "sticker" ? addSticker : addOrnement)(album, planche, page, pack, id, rapport, photos);
}

// ---- les gestes ----

export interface Prise {
  mode: "deplacer" | "elargir" | "agrandir" | "tourner";
  /** Le coin tiré, de 0 à 3 dans le sens horaire depuis le haut à gauche.
   *  Pour élargir : 2 tient le bord droit, 3 le gauche. */
  coin: number;
  /** L'objet au départ : tout se calcule depuis lui, jamais de proche en
   *  proche. */
  objet: Objet;
  geom: SpreadGeometry;
  gaucheInterdite: boolean;
  /** Pour tourner : le centre de l'objet et le doigt au départ, dans une même
   *  unité, y vers le bas. */
  centre: Point;
  depart: Point;
}

const borne = (v: number, a: number, b: number) => Math.max(a, Math.min(b, v));

/** L'objet pour un doigt parti de `depart` et déplacé de `d`. En millimètres,
 *  sauf pour tourner, où seul l'angle compte. */
export function suivre(p: Prise, d: Point, mesure: Measure = measureMm): Objet {
  const g = p.geom;
  const pose = poseDe(p.objet, g);
  const cote = coteDe(pose.rect, g);
  const poser = (s: PoseObjet, c: Cote = cote) =>
    avecPose(p.objet, { ...s, rect: retenirAuPli(s.rect, s.angle, g, c) }, g);

  if (p.mode === "deplacer") {
    const { w, h } = pose.rect;
    const rect = {
      x: borne(pose.rect.x + d.x, -w / 2, g.w - w / 2),
      y: borne(pose.rect.y + d.y, -h / 2, g.h - h / 2),
      w,
      h,
    };
    return poser({ ...pose, rect }, coteDuGlisse(rect, g, p.gaucheInterdite));
  }
  if (p.mode === "tourner") {
    const vers = (x: number, y: number) => (Math.atan2(y - p.centre.y, x - p.centre.x) * 180) / Math.PI;
    const tour = vers(p.depart.x + d.x, p.depart.y + d.y) - vers(p.depart.x, p.depart.y);
    return poser({ rect: pose.rect, angle: aimanter(pose.angle + angleEcran(tour)) });
  }
  const page = g.w / 2;
  if (p.mode === "elargir") {
    const axe = tourner({ x: 1, y: 0 }, ORIGINE, pose.angle);
    const sens = p.coin === 3 ? -1 : 1;
    const { w } = pose.rect;
    const large = borne(w + sens * (d.x * axe.x + d.y * axe.y), Math.min(LARGEUR_MIN, w), Math.max(page, w));
    const pas = sens * (large - w);
    const o = poser(tailler(pose, p.coin, axe.x * pas, axe.y * pas));
    return o.type === "texte" ? caler(o, g, mesure) : o;
  }
  const { w, h } = pose.rect;
  const tire = tailler(pose, p.coin, d.x, d.y, w / h);
  return poser(tire.rect.w > plafond(pose, g) ? auPlafond(pose, p.coin, g) : tire);
}

/** Rond, il tourne sans gêne : la plus grande largeur qui garde l'objet dans
 *  sa page, à son angle. */
function plafond({ rect, angle }: PoseObjet, g: SpreadGeometry): number {
  const c = corners(rect, angle);
  const etendue = (vs: number[]) => Math.max(...vs) - Math.min(...vs);
  const k = Math.min(g.w / 2 / etendue(c.map((p) => p.x)), g.h / etendue(c.map((p) => p.y)));
  return rect.w * Math.max(1, k);
}

function auPlafond(pose: PoseObjet, coin: number, g: SpreadGeometry): PoseObjet {
  const { w, h } = pose.rect;
  const k = plafond(pose, g) / w - 1;
  const [sx, sy] = [coin === 1 || coin === 2 ? 1 : -1, coin >= 2 ? 1 : -1];
  const d = tourner({ x: sx * w * k, y: sy * h * k }, ORIGINE, pose.angle);
  return tailler(pose, coin, d.x, d.y, w / h);
}

/** Au degré, dans [-180, 180[, et droit quand on est tout près de l'être. */
function aimanter(angle: number): number {
  const droit = Math.round(angle / 90) * 90;
  const a = Math.abs(angle - droit) < AIMANT ? droit : Math.round(angle);
  return ((((a + 180) % 360) + 360) % 360) - 180;
}

/** Un doigt est moins fin qu'un fichier : le centième de millimètre suffit.
 *  Rien, si le geste n'a rien changé. */
export function finDuGeste(avant: Objet, apres: Objet): Objet | null {
  const cent = (v: number) => Math.round(v * 100) / 100;
  const change = (["x", "y", "w", "h", "angle"] as const).some(
    (k) => Math.abs((avant[k] ?? 0) - (apres[k] ?? 0)) > 0.005,
  );
  return change ? { ...apres, x: cent(apres.x), y: cent(apres.y) } : null;
}

// ---- les mêmes gestes, par bouton ----

export function grandir<T extends Objet>(o: T, facteur: number, g: SpreadGeometry): T {
  const pose = poseDe(o, g);
  const c = centre(pose.rect);
  const w = borne(pose.rect.w * facteur, Math.min(4 * Math.max(1, o.w / o.h), o.w), plafond(pose, g));
  const h = (w * o.h) / o.w;
  const rect = { x: c.x - w / 2, y: c.y - h / 2, w, h };
  return avecPose(o, { ...pose, rect: retenirAuPli(rect, pose.angle, g, coteDe(pose.rect, g)) }, g);
}

/** `sens` 1 : contre l'horloge, comme le fichier compte. */
export function pivoter<T extends Objet>(o: T, sens: 1 | -1, g: SpreadGeometry): T {
  const pose = poseDe(o, g);
  const crans = pose.angle / CRAN;
  const angle = aimanter((sens === 1 ? Math.floor(crans) + 1 : Math.ceil(crans) - 1) * CRAN);
  return avecPose(o, { angle, rect: retenirAuPli(pose.rect, angle, g, coteDe(pose.rect, g)) }, g);
}

export function autrePage<T extends Objet>(o: T, g: SpreadGeometry): T {
  const pose = poseDe(o, g);
  const cote = coteDe(pose.rect, g);
  const rect = { ...pose.rect, x: pose.rect.x - (cote * g.w) / 2 };
  return avecPose(o, { ...pose, rect: retenirAuPli(rect, pose.angle, g, cote === 1 ? -1 : 1) }, g);
}

// ---- où le doigt se pose ----

export interface PriseVue {
  mode: "elargir" | "agrandir" | "tourner";
  coin: number;
  /** Le centre de la prise, en pixels de la planche. */
  x: number;
  y: number;
}

/** De l'objet au centre d'une prise : assez pour ne pas le couvrir. */
const ECART = 24;
const RAYON = 11;

/** Les prises vivent autour de l'objet et non dessus : à l'écran d'un
 *  téléphone, une ligne de texte est plus petite qu'un doigt. */
export function prises(
  { rect, angle }: PoseObjet,
  mm: number,
  g: SpreadGeometry,
  genre: "texte" | "dessin",
): PriseVue[] {
  const c = centre(rect);
  const [dw, dh] = [(rect.w * mm) / 2, (rect.h * mm) / 2];
  const ici = (x: number, y: number): Point => {
    const p = tourner({ x, y }, ORIGINE, angle);
    return { x: borne(c.x * mm + p.x, RAYON, g.w * mm - RAYON), y: c.y * mm + p.y };
  };
  // Trop près du haut, la barre de l'écran la prendrait : elle passe dessous.
  const haut = ici(0, -dh - ECART);
  const rotation = haut.y < -4 ? ici(0, dh + ECART) : haut;
  if (genre === "texte")
    return [
      { mode: "elargir", coin: 3, ...ici(-dw - ECART, 0) },
      { mode: "elargir", coin: 2, ...ici(dw + ECART, 0) },
      { mode: "tourner", coin: -1, ...rotation },
    ];
  // Le coin qui regarde le milieu de la planche a toujours de la place.
  const e = ECART * 0.7;
  const coins = [
    ici(-dw - e, -dh - e),
    ici(dw + e, -dh - e),
    ici(dw + e, dh + e),
    ici(-dw - e, dh + e),
  ];
  const milieu = { x: (g.w * mm) / 2, y: (g.h * mm) / 2 };
  const loin = (p: Point) => Math.hypot(p.x - milieu.x, p.y - milieu.y);
  const coin = coins.reduce((m, p, i) => (loin(p) < loin(coins[m]) ? i : m), 2);
  return [
    { mode: "agrandir", coin, ...coins[coin] },
    { mode: "tourner", coin: -1, ...rotation },
  ];
}

/** Couvre-t-il une photo au point qu'on ne puisse plus la toucher ? */
export const couvrePresque = (o: Rect, photos: readonly (Rect | null)[]): boolean =>
  photos.some((r) => {
    if (!r) return false;
    const w = Math.min(o.x + o.w, r.x + r.w) - Math.max(o.x, r.x);
    const h = Math.min(o.y + o.h, r.y + r.h) - Math.max(o.y, r.y);
    return w > 0 && h > 0 && w * h > 0.8 * r.w * r.h;
  });
