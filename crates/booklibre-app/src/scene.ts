// What one spread holds, as objects — the editor's half of `core::scene`.
//
// The engine derives a scene to emit the PDF, to size its JPEGs, to count
// defects and to measure the preflight; this side derives the same one to
// draw it. **The scene is not fetched.** Bringing it over the bridge would
// make every keystroke in a caption and every template change asynchronous,
// where `edits.ts` is pure and synchronous today — so the assembly is
// ported, under the regime `album.ts` already states: the algorithmic
// residue the dump cannot carry, each piece pinned by the parity test.
//
// It invents no dimension. Every rectangle, anchor and type size it uses
// comes from `album.ts`, which reads them from the engine's geometry dump.
// What is written here is the order of the objects, their roles, and where
// a block of text is cut into lines — and that is exactly what the golden
// fixture pins, spread by spread, on every page shape.
//
// **Two conventions differ from the Rust type, on purpose.** Rectangles are
// millimetres with the origin at the *top left* of the media box, like every
// other rectangle on this side (see `album.ts::Rect`); and type sizes are in
// millimetres, not points, because a PDF speaks points and a screen does
// not. The parity test converts the fixture once, in one place, and compares
// everything else without touching it.

import type { ReglagesCarte, SourceCarte } from "./carte";
import {
  blocTitre,
  Alignement,
  captionAnchor,
  captionPose,
  CAPTION_SAFE,
  COLOPHON_LEADING_MM,
  COLOPHON_SIZE_MM,
  COLOPHON_TEMPLATE,
  gardeAnchor,
  gardeLayout,
  gardePlace,
  GARDE_TEMPLATE,
  interligneDe,
  Objet,
  PHOTO_CAPTION_DROP_MM,
  cotesLegendes,
  PT_MM,
  Rect,
  Slot,
  Spread,
  SpreadGeometry,
  textePose,
  TEXT_LEADING_MM,
  TEXT_SIZE_MM,
  filFor,
} from "./album";
import { habilleesDe, ordreDePeinture } from "./cadre";
import { type Contour, contientContour, lireContour } from "./contour";
import { couleurDe, couleurValide, encreLisible } from "./couleur";
import { familleObjet } from "./font";

/** Millimetres, origin top-left of the media box. */
export type Point = { x: number; y: number };

/** One line of a text block, already laid out: `dyMm` grows downward from
 *  the block's first baseline, `dxMm` rightward from its left edge.
 *
 *  `dxMm` carries the alignment of a free block, computed in the assembler
 *  rather than in each renderer: a line the canvas centred and the PDF did
 *  not would be a preview that lies. Zero for the three text pages, which
 *  have never been anything but left-aligned. */
export type SceneLine = {
  text: string;
  sizeMm: number;
  dyMm: number;
  dxMm: number;
};

/**
 * What an object is, as a code with the parameters an interface needs to
 * name it. Never a rendered sentence: a string born in the engine stays in
 * the language it was born in, and this side has to say "photo 3 of 4" in
 * two languages.
 */
export type Role =
  | {
      role: "photo";
      cell: number;
      src: string;
      focal: [number, number];
      zoom: number;
      /** Le bord blanc d'une case carnet, en millimètres, tout autour de la
       *  fenêtre. Absent d'une case droite, comme `bord_mm` côté moteur. */
      bordMm?: number;
      /** Le bas s'assombrit sous un texte (`Slot.voile`). Absent = non. */
      voile?: boolean;
      /** Où l'encre s'arrête, le bord blanc le suivant. Absent : la fenêtre. */
      contour?: Contour;
    }
  /** `at` is the baseline: a set line is placed by where it sits, and covers
   *  the ink it happens to cover; neither derives from the other. `sizeMm` is
   *  the nominal size unless the line shrank to stay clear of the fold. */
  /** `famille` : la face des légendes (`font.ts::famillesLegendes`), quand
   *  l'album en a une et que son fichier est chargé. Absente : la face du livre,
   *  comme le PDF. */
  | {
      role: "photo_caption";
      cell: number;
      text: string;
      at: Point;
      sizeMm: number;
      famille?: string;
    }
  | { role: "chapter_caption"; text: string; at: Point; sizeMm: number; famille?: string }
  /** The half-title, a text page, the colophon: one role, not three cases. */
  | { role: "text"; at: Point; lines: SceneLine[] }
  /** A block the reader placed and may have turned. `index` points into
   *  `spread.objets` the way `cell` points into `spread.slots`, and `at` is
   *  the first baseline in the object's own upright frame — the renderer
   *  turns the box once around its centre and draws upright inside it. */
  | {
      role: "free_text";
      index: number;
      at: Point;
      lines: SceneLine[];
      align: Alignement;
      /** Set text taller than its box. Signalled, never cut. */
      overflow: boolean;
      /** One word wider than the box: printed whole, past the edge. */
      tropLarge: boolean;
      /** La famille interne de la face du bloc (`font.ts::familleObjet`),
       *  absente quand il est dans celle du livre. Les deux rendus la posent
       *  devant la pile du livre, qui la remplace tant qu'elle manque. */
      famille?: string;
      /** L'encre du bloc, `#rrggbb`, défaut compris (`couleur.ts`). */
      couleur: string;
    }
  /** An ornament the reader placed, indexed into `spread.objets` exactly like
   *  a free block.
   *
   *  **The scene does not know the paths.** It names the ornament and stops:
   *  the drawing belongs to each renderer, which asks the pack for it. The
   *  parity with the engine therefore bears on the box, the angle and the
   *  identity — not on thousands of coordinates the two sides would each
   *  recompute. */
  | { role: "ornement"; index: number; pack: string; id: string; couleur: string }
  /** A sticker the reader placed, indexed into `spread.objets` like an
   *  ornament and for the same reason: **the scene does not know the paths**.
   *  No `couleur` either — a sticker's colours are the drawing's own, never
   *  the object's, and no ink follows the ground of the page. */
  | { role: "sticker"; index: number; pack: string; id: string }
  /** Un aplat uni, seul objet libre peint **sous les photos**. */
  | { role: "forme"; index: number; contour?: Contour; couleur: string }
  /** A map, indexed into `spread.objets` like an ornament, and for the same
   *  reason: **the scene does not know the paths**. It names the source (the
   *  range of steps of a voyage, or the photos) and carries the settings that
   *  find the drawing; `carte.ts` holds the drawing the engine computed, and
   *  both renderers read it from there. */
  | ({ role: "carte"; index: number; reglages?: ReglagesCarte } & SourceCarte);

/** What a hand placed on a spread: a block, an ornament, a sticker, a map.
 *  One test for all of them, so a new content cannot be left out of a
 *  selection by a condition someone forgot to widen. */
export type RoleLibre = Extract<
  Role,
  { role: "free_text" | "ornement" | "sticker" | "forme" | "carte" }
>;
export function estLibre(role: Role): role is RoleLibre {
  return (
    role.role === "free_text" ||
    role.role === "ornement" ||
    role.role === "sticker" ||
    role.role === "forme" ||
    role.role === "carte"
  );
}

/** One visible element: where it is, how it is turned, when it is read, and
 *  what it is.
 *
 *  **An angle and an origin, never a matrix**, mirroring `scene.rs::Object`.
 *  The angle is degrees counter-clockwise **in the engine's frame** around
 *  the rectangle's centre — the same number the engine stores, kept
 *  unconverted so the parity fixture compares like with like. A screen's y
 *  runs the other way, so a renderer negates it exactly once; `angleEcran`
 *  below is that once. */
export type SceneObject = {
  rect: Rect;
  angle: number;
  reading: number;
  role: Role;
};

/** The angle to hand a screen transform — a CSS `rotate()`, a canvas
 *  `ctx.rotate()` — for an object turned by `angle` in the engine's frame.
 *
 *  The whole y-flip of this file, for rotations, is this one negation. It is
 *  a function rather than a comment because three renderers need it and a
 *  fourth will. */
export function angleEcran(angle: number): number {
  return -angle;
}

/** The centre a turned object pivots around: the middle of its box. */
export function centre(r: Rect): Point {
  return { x: r.x + r.w / 2, y: r.y + r.h / 2 };
}

/** One point turned around another. Port of `scene.rs::tourner`, in the
 *  screen's frame — hence the sign, taken once from `angleEcran`. */
export function tourner(p: Point, c: Point, angle: number): Point {
  const t = (angleEcran(angle) * Math.PI) / 180;
  const [sin, cos] = [Math.sin(t), Math.cos(t)];
  const [dx, dy] = [p.x - c.x, p.y - c.y];
  return { x: c.x + dx * cos - dy * sin, y: c.y + dx * sin + dy * cos };
}

/** The four corners of an oriented rectangle. **The upright case returns the
 *  rectangle's own numbers**, for the reason `scene.rs::corners` gives:
 *  `(x + w/2) - w/2` is not `x` in binary floating point, and an upright
 *  object must measure exactly what it measured before the angle existed. */
export function corners(r: Rect, angle: number): Point[] {
  const coins = [
    { x: r.x, y: r.y },
    { x: r.x + r.w, y: r.y },
    { x: r.x + r.w, y: r.y + r.h },
    { x: r.x, y: r.y + r.h },
  ];
  if (angle === 0) return coins;
  const c = centre(r);
  return coins.map((p) => tourner(p, c, angle));
}

/**
 * Un geste d'écran `(dx, dy)` ramené dans le repère d'une case tournée de
 * `angle` (degrés moteur) : la rotation inverse de celle que le rendu pose. Le
 * cadre de recadrage est droit **dans la case**, donc c'est ce déplacement-là
 * qui lit la photo. À l'angle zéro, les deux nombres tels quels, au bit.
 * Écrite une fois : le DOM et le canvas la partagent.
 */
export function versRepereCase(
  dx: number,
  dy: number,
  angle: number,
): { dx: number; dy: number } {
  if (angle === 0) return { dx, dy };
  const th = (angleEcran(angle) * Math.PI) / 180;
  const [c, s] = [Math.cos(th), Math.sin(th)];
  return { dx: dx * c + dy * s, dy: -dx * s + dy * c };
}

/** La fenêtre d'une case carnet **avec son bord blanc** : grandie de `bordMm`
 *  de chaque côté, ou elle-même sans bord. Port de `scene.rs::boite_externe`. */
export function boiteExterne(r: Rect, bordMm: number): Rect {
  if (bordMm === 0) return r;
  return { x: r.x - bordMm, y: r.y - bordMm, w: r.w + 2 * bordMm, h: r.h + 2 * bordMm };
}

/** La boîte droite qui enferme une case tournée, bord compris : ce qu'elle
 *  prend sur la page. Port de `scene.rs::emprise`. */
export function emprise(r: Rect, angle: number, bordMm: number): Rect {
  const externe = boiteExterne(r, bordMm);
  if (angle === 0) return externe;
  const cs = corners(externe, angle);
  const xs = cs.map((p) => p.x);
  const ys = cs.map((p) => p.y);
  const x = Math.min(...xs);
  const y = Math.min(...ys);
  return { x, y, w: Math.max(...xs) - x, h: Math.max(...ys) - y };
}

/** La boîte qui se mesure contre la coupe, le pli et la marge : `rect`, et
 *  pour une case carnet le même rectangle grandi de son bord blanc. Port de
 *  `scene.rs::Object::boite`. */
export function boiteDe(o: { rect: Rect; role: { role: string; bordMm?: number } }): Rect {
  return o.role.role === "photo" && o.role.bordMm ? boiteExterne(o.rect, o.role.bordMm) : o.rect;
}

/** Whether two oriented rectangles overlap, corners included. Port of
 *  `scene.rs::recouvre`, and it lives here for the reason the fold and the
 *  margin do: one home per rule, in both languages.
 *
 *  A separating-axis test on the four normals of the two rectangles. The axes
 *  are **normalised**, and that is what makes the upright case exact: at the
 *  angle zero they are `(1, 0)` and `(0, 1)` to the bit, the projection of a
 *  corner is its own coordinate, and the verdict is the one a plain overlap of
 *  two rectangles would give. A tangency does not overlap: two edges that meet
 *  leave no square millimetre of ink one over the other. */
export function recouvre(a: Rect, angleA: number, b: Rect, angleB: number): boolean {
  const ca = corners(a, angleA);
  const cb = corners(b, angleB);
  for (const axe of [...normales(ca), ...normales(cb)]) {
    if (!axe) continue;
    const [amin, amax] = projeter(ca, axe);
    const [bmin, bmax] = projeter(cb, axe);
    if (amax <= bmin || bmax <= amin) return false;
  }
  return true;
}

/** The two unit axes of an oriented rectangle, or `null` for a side of zero
 *  length: a degenerate box has no axis to project on, and dividing by its
 *  length would answer every question with a NaN. */
function normales(c: Point[]): (Point | null)[] {
  return [
    [c[0], c[1]],
    [c[0], c[3]],
  ].map(([o, p]) => {
    const dx = p.x - o.x;
    const dy = p.y - o.y;
    const len = Math.hypot(dx, dy);
    return len > 0 ? { x: dx / len, y: dy / len } : null;
  });
}

/** The span the four corners cover on one axis. */
function projeter(c: Point[], axe: Point): [number, number] {
  let min = Infinity;
  let max = -Infinity;
  for (const p of c) {
    const d = p.x * axe.x + p.y * axe.y;
    min = Math.min(min, d);
    max = Math.max(max, d);
  }
  return [min, max];
}

/** Un arrondi au bord exact n'est pas un débord. Port de `scene.rs::ARRONDI_MM`. */
const ARRONDI_MM = 1e-6;

/** Whether an oriented box runs across the fold. Port of
 *  `scene.rs::traverse_le_pli`: the editor stops a gesture with this, because
 *  nothing has ever crossed the fold and a free object does not start. */
export function traverseLePli(
  r: Rect,
  angle: number,
  g: SpreadGeometry,
): boolean {
  const xs = corners(r, angle).map((p) => p.x);
  const pli = g.w / 2;
  return Math.min(...xs) < pli - ARRONDI_MM && Math.max(...xs) > pli + ARRONDI_MM;
}

/** Distance from an oriented box to the trimmed edge, in millimetres.
 *  Negative means the cut runs through it. Port of
 *  `scene.rs::distance_to_trim`, in the screen's frame, where the flip is
 *  invisible: the four trim lines are symmetric. */
export function distanceToTrim(
  r: Rect,
  angle: number,
  g: SpreadGeometry,
): number {
  return Math.min(
    ...corners(r, angle).map((p) =>
      Math.min(p.x - g.bleed, p.y - g.bleed, g.w - g.bleed - p.x, g.h - g.bleed - p.y),
    ),
  );
}

/** Where a line sits inside the box it was wrapped to, given its alignment.
 *  Port of `scene.rs::decalage`, and one function rather than a ternary
 *  copied into each renderer for the same reason the engine has one. */
export function decalage(
  align: Alignement,
  boite: number,
  ligne: number,
): number {
  if (align === "gauche") return 0;
  return align === "centre" ? (boite - ligne) / 2 : boite - ligne;
}

/**
 * Une boîte du repère de l'écran vers celui du moteur, ou l'inverse.
 *
 * Le moteur pose l'origine en bas à gauche, l'écran en haut à gauche — et le
 * retournement est **son propre inverse**, donc une seule fonction dit les
 * deux sens. C'est la conversion que `objetLibre` fait à l'aller ; celle-ci
 * est le retour, celui qu'un geste emprunte pour écrire dans `album.json`.
 */
export function retournerBoite(r: Rect, g: SpreadGeometry): Rect {
  return { ...r, y: g.h - (r.y + r.h) };
}

/** De quel côté du pli un objet se tient : -1 la page de gauche, 1 celle de
 *  droite. Pris au *début* d'un geste et gardé jusqu'à sa fin, pour qu'un
 *  glissement ne fasse jamais sauter un objet d'une page à l'autre. */
export type Cote = -1 | 1;

/** Le côté où se tient le centre d'une boîte. */
export function coteDe(r: Rect, g: SpreadGeometry): Cote {
  return r.x + r.w / 2 < g.w / 2 ? -1 : 1;
}

/**
 * Le côté où retenir un objet qu'on **déplace** : celui où son centre est
 * arrivé. Le pli reste dur — l'objet ne s'y met jamais à cheval —, mais il se
 * franchit : passé le milieu, l'objet saute sur l'autre page. Retenu du côté
 * de départ, un bloc né à gauche n'atteignait jamais la droite. La page
 * collée dans la couverture ne reçoit rien, donc on y reste à droite.
 * Tailler et tourner gardent le côté de départ : là, sauter surprendrait.
 */
export function coteDuGlisse(r: Rect, g: SpreadGeometry, gaucheInterdite: boolean): Cote {
  return gaucheInterdite ? 1 : coteDe(r, g);
}

/** Ce que le prévol lit d'un profil pour la page collée. */
type Reliure = { pages_simples: boolean } | null | undefined;

/** La moitié gauche de la planche `planche` est-elle collée dans la
 *  couverture ? Chez qui relie page par page, la première page de gauche ne
 *  s'imprime pas (`imposition.rs`) : la condition du prévol, et la seule. */
function collee(planche: number, profil: Reliure): boolean {
  return planche === 0 && profil?.pages_simples === true;
}

/**
 * 1.1-d : ce point de la planche tombe-t-il sur la page collée dans la
 * couverture ? `x` en millimètres de la planche, fond perdu compris. C'est le
 * prédicat que l'éditeur partage — la moitié grisée, le dépôt refusé, la
 * vignette de la table — et il dit la même chose que le prévol, qui bloque
 * ce que cette page porterait (`imposition::objets_a_gauche`). Un profil
 * encore inconnu ne refuse rien.
 */
export function gaucheCollee(
  planche: number,
  profil: Reliure,
  x: number,
  g: SpreadGeometry,
): boolean {
  return collee(planche, profil) && x < g.w / 2;
}

/**
 * La page où un bloc ou un ornement naît : `droite` vrai ou faux, ou `null`
 * quand la pose vise la page collée et se refuse. Sans page visée (le bouton
 * de la barre), la gauche d'hier, sauf sur la page collée, où c'est la
 * droite : rien n'y a été lâché, il n'y a rien à refuser.
 */
export function pageDePose(planche: number, profil: Reliure, droite?: boolean): boolean | null {
  if (droite === undefined) return collee(planche, profil);
  if (!droite && collee(planche, profil)) return null;
  return droite;
}

/** Combien de la planche la page collée couvre, en millimètres depuis le
 *  bord gauche du fond perdu : la moitié, ou rien. */
export function largeurCollee(planche: number, profil: Reliure, g: SpreadGeometry): number {
  return collee(planche, profil) ? g.w / 2 : 0;
}

/**
 * Ramener une boîte du bon côté du pli, en la translatant.
 *
 * **Le pli est dur** : aucune image ne l'a jamais traversé, et un objet libre
 * ne commence pas. La butée est une translation et pas un refus, pour que le
 * geste continue de suivre la main au lieu de se figer — on bute, on ne casse
 * pas.
 *
 * Elle travaille sur les coins, donc sur l'objet tourné : une boîte qui
 * dégagerait le pli droite peut le franchir d'un coin une fois tournée.
 */
export function retenirAuPli(
  r: Rect,
  angle: number,
  g: SpreadGeometry,
  cote: Cote,
): Rect {
  const xs = corners(r, angle).map((p) => p.x);
  const pli = g.w / 2;
  const dx =
    cote === -1
      ? Math.min(0, pli - Math.max(...xs))
      : Math.max(0, pli - Math.min(...xs));
  return dx === 0 ? r : { ...r, x: r.x + dx };
}

/**
 * L'objet sort-il de la zone sûre ?
 *
 * **La marge est molle** : on avertit, on ne refuse pas. C'est la règle du
 * projet — tout défaut a une échappatoire manuelle — et c'est aussi la seule
 * tenable, puisqu'un objet délibérément posé à fond perdu est un choix, pas
 * une erreur. Le compteur de linter qui comptera ceux-là arrive en 6.4.
 *
 * La zone sûre est celle que le moteur ancre déjà pour les légendes :
 * `CAPTION_SAFE` de marge à l'intérieur de la coupe.
 *
 * Port de `scene.rs::hors_marge`, comme `traverseLePli` l'est de
 * `traverse_le_pli` : le compteur `objet_hors_marge` du linter lit la même
 * règle, et un seuil qui ne vivrait que de ce côté-ci ferait avertir l'écran
 * sur des objets que le rapport ne compterait pas.
 */
export function horsMarge(r: Rect, angle: number, g: SpreadGeometry): boolean {
  return distanceToTrim(r, angle, g) < CAPTION_SAFE * g.margin;
}

/**
 * Cut a text into the lines it sets as, inside a box `largeur` wide. Port of
 * `scene.rs::replier`, and the parity fixture is what keeps the two the same
 * function rather than two functions that agree today.
 *
 * A typed newline is a hard break and an empty paragraph keeps its turn.
 * **A word wider than the box goes on its line whole**: hyphenating is a
 * decision about someone's language, and the caller is told instead.
 */
export function replier(
  texte: string,
  largeur: number,
  tailleMm: number,
  measure: Measure,
): { lignes: string[]; tropLarge: boolean } {
  const lignes: string[] = [];
  let tropLarge = false;
  for (const para of texte.split("\n")) {
    const mots = para.split(" ").filter((m) => m !== "");
    if (mots.length === 0) {
      lignes.push("");
      continue;
    }
    let courante = "";
    for (const mot of mots) {
      if (courante === "") {
        courante = mot;
        continue;
      }
      const candidat = `${courante} ${mot}`;
      if (measure(candidat, tailleMm) <= largeur) {
        courante = candidat;
      } else {
        tropLarge ||= measure(courante, tailleMm) > largeur;
        lignes.push(courante);
        courante = mot;
      }
    }
    tropLarge ||= measure(courante, tailleMm) > largeur;
    lignes.push(courante);
  }
  return { lignes, tropLarge };
}

/** Everything visible on one spread, back to front. **The index is the
 *  depth**: object `n` paints over object `n - 1`, in the exact order the
 *  PDF's content stream lays them down. */
export type Scene = {
  objects: SceneObject[];
  /** Le fond de la page de gauche, `#rrggbb` en minuscules, lu : absent sans
   *  fond ou hors grammaire, comme `scene.rs::Scene::fond_gauche`. Un fond
   *  n'est pas un objet : il est ce sous quoi tout le reste se pose. */
  fondGauche?: string;
  /** Le fond de la page de droite, mêmes règles. */
  fondDroite?: string;
  /** Le pointillé d'une frise (`gabarit.rs::fil`), point par point : comme un
   *  fond, tout le reste se pose dessus. Absent partout ailleurs. */
  fil?: Point[];
};

/** Le pointillé : des points ronds de ce diamètre, à ce pas, en millimètres
 *  (`pdf.rs::FIL_MM`, `FIL_PAS_MM`). Le tiret, lui, est presque nul. */
export const FIL = { mm: 0.7, pas: 2.4, tiret: 0.004 };

/** Port de `gabarit.rs::fil` : le centre de chaque photo de la frise, là où la
 *  main l'a laissée ; rien quand toutes portent un habit. */
function filDe(spread: Spread, rects: Rect[], g: SpreadGeometry): Point[] {
  const [a, b] = filFor(spread.template, g);
  const slots = spread.slots.slice(a, b);
  if (slots.length < 2 || slots.every((s) => s.habit)) return [];
  return rects.slice(a, a + slots.length).map(centre);
}

/** Le fond de la page où tombe l'abscisse `x` (millimètres, repère de la
 *  scène), s'il y en a un : la page de gauche jusqu'au pli, celle de droite
 *  après. */
export function fondA(scene: Scene, x: number, g: SpreadGeometry): string | undefined {
  return x < g.w / 2 ? scene.fondGauche : scene.fondDroite;
}

/** L'encre par défaut d'un texte posé à l'abscisse `x`, suivant le fond de sa
 *  page : celle qu'on donne sans fond, `encreLisible` avec. Le miroir de
 *  `pdf.rs::Fonds::encre`. */
export function encreDePage(
  scene: Scene,
  x: number,
  g: SpreadGeometry,
  parDefaut: string,
): string {
  return encreLisible(fondA(scene, x, g), parDefaut);
}

/** Un fond lu comme le moteur le lit : `#rrggbb` ou rien. */
function fondLu(f: string | undefined): string | undefined {
  return f !== undefined && couleurValide(f) ? f.toLowerCase() : undefined;
}

/** Width of a string at a print size in millimetres. Passed in rather than
 *  imported so the assembler stays pure: the application hands it
 *  `font.ts::measureMm`, the parity test hands it the synthetic measure the
 *  engine also runs.
 *
 *  `famille` is a free block's own face, when it has one: its lines break
 *  on that face's widths, like `Scene::of_avec` breaks them on the engine
 *  side. Absent, the album's face. */
export type Measure = (text: string, sizeMm: number, famille?: string) => number;

/** Ink of one set line: the measured width, and the vertical box the engine
 *  has always used around a baseline (`scene.rs::ink_box`, read top-down). */
function inkBox(
  x: number,
  baseline: number,
  text: string,
  sizeMm: number,
  measure: Measure,
): Rect {
  return {
    x,
    y: baseline - sizeMm * 1.05,
    w: measure(text, sizeMm),
    h: sizeMm * 1.35,
  };
}

/** Deux boîtes droites se recouvrent : `pdf::overlaps`. */
const croise = (a: Rect, b: Rect) =>
  a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;

/** The union of two boxes. */
function union(a: Rect, b: Rect): Rect {
  const x = Math.min(a.x, b.x);
  const y = Math.min(a.y, b.y);
  return {
    x,
    y,
    w: Math.max(a.x + a.w, b.x + b.w) - x,
    h: Math.max(a.y + a.h, b.y + b.h) - y,
  };
}

/** Une légende dont le corps a assez rapetissé pour que cela se voie : le seuil
 *  de la règle `legende_reduite` du prévol. */
export function legendeReduite(role: Role, g: SpreadGeometry): boolean {
  const { photoMm, plancheMm } = cotesLegendes(g);
  return (
    (role.role === "photo_caption" && role.sizeMm < photoMm * 0.9) ||
    (role.role === "chapter_caption" && role.sizeMm < plancheMm * 0.9)
  );
}

/** Ce qu'une légende agrandie garde libre au-dessus de la coupe :
 *  `scene.rs::LEGENDE_COUPE_MM`. */
const LEGENDE_COUPE_MM = 4;

type Pose = { at: Point; sizeMm: number; rect: Rect };

/** L'écart entre deux paliers, en points : `CorpsLegendes::PALIER`. */
const PALIER_PT = 3;

/** La plus grande taille de légende, à partir de celle du livre, qui ne touche
 *  rien de plus que la normale : le miroir de `scene.rs::la_plus_grande`, qui
 *  dit la règle. */
function laPlusGrande(
  g: SpreadGeometry,
  obstacles: () => Rect[],
  poser: (g: SpreadGeometry) => Pose,
): Pose {
  const normale = poser({ ...g, legendes: undefined });
  if (!g.legendes) return normale;
  const autour = obstacles();
  for (let legendes = g.legendes; legendes > 0; legendes -= PALIER_PT) {
    const p = poser({ ...g, legendes });
    if (
      p.rect.y + p.rect.h <= g.h - g.bleed - LEGENDE_COUPE_MM &&
      autour.every((o) => !croise(o, p.rect) || croise(o, normale.rect))
    ) {
      return p;
    }
  }
  return normale;
}

const tientDessous = (r: Rect, g: SpreadGeometry) =>
  r.y + r.h + PHOTO_CAPTION_DROP_MM <= g.h - g.bleed - g.margin * CAPTION_SAFE + 1e-9;

/** La ligne de base au-dessus de la photo : `scene.rs::montee_mm`. */
export const monteeLegende = ({ photoMm, descenteMm }: { photoMm: number; descenteMm: number }) =>
  descenteMm - photoMm * 0.75;

/** Une photo descendue à la main contre le bas de sa page porte sa légende
 *  au-dessus d'elle, si la place y est : `scene.rs::legende_au_dessus`. */
export function legendeAuDessus(slot: Slot, r: Rect, g: SpreadGeometry): boolean {
  if (!slot.cadre || tientDessous(r, g)) return false;
  const cotes = cotesLegendes(g);
  const haut = r.y - monteeLegende(cotes) - cotes.photoMm * 1.05;
  return haut >= g.bleed + g.margin * CAPTION_SAFE - 1e-9;
}

/** Ce qui sépare une légende de sa date, ici comme dans `edits.ts`. */
const POINT_MEDIAN = " · ";

/**
 * Ce qui s'imprime sous une case : la légende tapée, puis la mention que la
 * machine y pose (1.2-b). Le miroir de `scene.rs::legende_imprimee`, avec ses
 * deux règles : pas de répétition quand la légende finit déjà par la mention,
 * et pas de mention quand la ligne de base tomberait sous la bande sûre basse
 * (une photo à fond perdu en bas). `rect` est en repère écran, origine en
 * haut à gauche.
 */
export function legendeImprimee(slot: Slot, rect: Rect, g: SpreadGeometry): string | null {
  const caption = slot.caption ?? "";
  const aLaPlace = tientDessous(rect, g) || legendeAuDessus(slot, rect, g);
  const m = slot.mention ?? "";
  const mention =
    m && aLaPlace && caption !== m && !caption.endsWith(POINT_MEDIAN + m) ? m : "";
  if (!caption) return mention || null;
  return mention ? caption + POINT_MEDIAN + mention : caption;
}

/**
 * The scene of one spread.
 *
 * The emission order is the emitter's: photographs, then their captions,
 * then the text block, then the chapter caption. A caller that wants the
 * rectangles of a template nobody has chosen yet — the picker previewing a
 * candidate — wants `album.ts::slotsFor` instead: that question is about a
 * template, this one is about a spread.
 *
 * A template the catalogue does not know still renders, as one margined box,
 * silently: `slotsFor` falls back and so does this.
 */
export function sceneOf(
  spread: Spread,
  g: SpreadGeometry,
  measure: Measure,
  /** Les deux familles de `font.ts::famillesLegendes` : une légende s'imprime
   *  dans la sienne, donc se mesure dedans. Rien : la face du livre. */
  famillePlanche?: string,
  familleLegendes?: string,
): Scene {
  const cases = habilleesDe(spread, g);
  const rects = cases.map((c) => c.rect);
  // Ce que chaque case prend sur la page, bord et angle compris : la fenêtre
  // elle-même pour une case droite. C'est là que pendent les légendes.
  const emprises = cases.map((c) => emprise(c.rect, c.angle, c.bordMm));
  const objects: SceneObject[] = [];
  // Les mêmes textes au corps normal, pour qu'une légende agrandie laisse leur
  // place à ceux qui se posent après elle.
  const normales = g.legendes
    ? sceneOf(spread, { ...g, legendes: undefined }, measure, famillePlanche, familleLegendes)
        .objects.filter((o) => o.role.role !== "forme")
    : [];
  const obstacles = () => [
    ...[...objects, ...normales.slice(objects.length + 1)]
      .filter((o) => o.role.role !== "photo")
      .map((o) => o.rect),
    ...emprises,
  ];

  for (const cell of ordreDePeinture(spread.slots, rects)) {
    const slot = spread.slots[cell];
    const { rect, angle, bordMm, contour } = cases[cell];
    objects.push({
      rect,
      // L'angle du moteur, tel quel : un renderer le retourne une fois.
      angle,
      reading: cell,
      role: {
        role: "photo",
        cell,
        src: slot.src,
        focal: slot.focal,
        zoom: slot.zoom ?? 1,
        ...(bordMm > 0 ? { bordMm } : {}),
        ...(slot.voile ? { voile: true } : {}),
        ...(contour ? { contour } : {}),
      },
    });
  }

  // The reading rank of everything below continues past the photographs: a
  // caption is read after the picture it names, and what belongs to the
  // whole spread comes last.
  let reading = spread.slots.length;

  spread.slots.forEach((slot, cell) => {
    const rect = emprises[cell];
    const text = rect && legendeImprimee(slot, rect, g);
    if (!rect || !text) return;
    const dessus = legendeAuDessus(slot, rect, g);
    const mesure: Measure = familleLegendes ? (t, s) => measure(t, s, familleLegendes) : measure;
    const { at, sizeMm, rect: encre } = laPlusGrande(g, obstacles, (g) => {
      const { photoMm, descenteMm } = cotesLegendes(g);
      const large = mesure(text, photoMm);
      const pose = captionPose(rect.x, large, rect.x + rect.w, g);
      const { x } = pose;
      let { echelle } = pose;
      if (g.legendes) {
        // Agrandie, elle ne va pas plus loin que la normale quand elle dépasse
        // déjà sa photo : elle entrerait chez sa voisine.
        const nue = mesure(text, cotesLegendes({ ...g, legendes: undefined }).photoMm);
        const e = captionPose(rect.x, nue, rect.x + rect.w, g).echelle;
        echelle = Math.min(echelle, Math.max(rect.x + rect.w - x, nue * e) / large);
      }
      const at = {
        x,
        y: dessus ? rect.y - monteeLegende({ photoMm, descenteMm }) : rect.y + rect.h + descenteMm,
      };
      const sizeMm = photoMm * echelle;
      return { at, sizeMm, rect: inkBox(at.x, at.y, text, sizeMm, mesure) };
    });
    objects.push({
      rect: encre,
      angle: 0,
      reading,
      role: {
        role: "photo_caption",
        cell,
        text,
        at,
        sizeMm,
        ...(familleLegendes ? { famille: familleLegendes } : {}),
      },
    });
    reading += 1;
  });

  if (spread.text !== undefined && spread.text !== null) {
    const block = textBlock(spread, spread.text, g, measure);
    if (block) {
      objects.push({ ...block, reading });
      reading += 1;
    }
  }

  if (spread.caption !== undefined && spread.caption !== null && blocTitre(spread) < 0) {
    const caption = spread.caption;
    const mesure: Measure = famillePlanche ? (t, s) => measure(t, s, famillePlanche) : measure;
    const { at, sizeMm, rect } = laPlusGrande(g, obstacles, (g) => {
      const anchor = captionAnchor(spread.template, spread.slots.length, g);
      const { plancheMm } = cotesLegendes(g);
      const large = mesure(caption, plancheMm);
      const { x, echelle } = captionPose(anchor.x, large, Infinity, g);
      const at = { x, y: anchor.y };
      const sizeMm = plancheMm * echelle;
      let rect = inkBox(at.x, at.y, caption, sizeMm, mesure);
      // Page de droite : sous la légende d'une photo posée sur la même ligne, si
      // la place y est libre. Même règle que `Scene::of_avec_legendes`.
      const touche = (r: Rect) =>
        Math.max(
          ...objects.filter((o) => croise(o.rect, r)).map((o) => o.rect.y + o.rect.h),
        );
      const bas = at.x > g.w / 2 ? touche(rect) : -Infinity;
      if (bas > -Infinity) {
        const descente = bas - rect.y + 0.1;
        const dessous = { ...rect, y: rect.y + descente };
        if (
          at.y + descente <= g.h - g.bleed - g.margin * CAPTION_SAFE &&
          touche(dessous) === -Infinity
        ) {
          at.y += descente;
          rect = dessous;
        }
      }
      return { at, sizeMm, rect };
    });
    objects.push({
      rect,
      angle: 0,
      reading,
      role: {
        role: "chapter_caption",
        text: spread.caption,
        at,
        sizeMm,
        ...(famillePlanche && spread.caption !== "" ? { famille: famillePlanche } : {}),
      },
    });
    reading += 1;
  }

  // The free objects come last, so they are on top (a flat shape excepted): the order is the depth
  // here as in the engine, and what the reader placed covers what the
  // template produced.
  const fondGauche = fondLu(spread.fond_gauche);
  const fondDroite = fondLu(spread.fond_droite);
  const sceneDesFonds: Scene = { objects, fondGauche, fondDroite };
  (spread.objets ?? []).forEach((objet, index) => {
    const o = objetLibre(index, objet, g, reading, measure);
    // Seule l'encre par défaut suit le fond de la page ; une couleur choisie
    // ne bouge jamais, même illisible (le prévol s'en inquiète).
    const choisie = objet.couleur !== undefined && couleurValide(objet.couleur);
    if (!choisie && (o.role.role === "free_text" || o.role.role === "ornement")) {
      o.role.couleur = encreDePage(sceneDesFonds, o.rect.x + o.rect.w / 2, g, o.role.couleur);
    }
    objects.push(o);
    reading += 1;
  });
  // Les aplats passent sous les photos, chacun à son rang parmi les siens
  // (tri stable, comme `scene.rs`).
  const forme = (o: SceneObject) => o.role.role === "forme";
  const fil = filDe(spread, rects, g);

  return {
    objects: [...objects.filter(forme), ...objects.filter((o) => !forme(o))],
    ...(fondGauche ? { fondGauche } : {}),
    ...(fondDroite ? { fondDroite } : {}),
    ...(fil.length > 0 ? { fil } : {}),
  };
}

/** The one text block a spread may carry, whichever of the three pages it
 *  is. Nothing set means no object: a focusable stop over a blank is worse
 *  than no stop at all. */
function textBlock(
  spread: Spread,
  text: string,
  g: SpreadGeometry,
  measure: Measure,
): SceneObject | null {
  let at: Point;
  let lines: SceneLine[];

  if (spread.template === GARDE_TEMPLATE) {
    at = gardeAnchor(g);
    lines = gardeLayout(text, gardePlace(g), measure).map((l) => ({
      text: l.texte,
      sizeMm: l.tailleMm,
      dyMm: l.dyMm,
      dxMm: 0,
    }));
  } else {
    const colophon = spread.template === COLOPHON_TEMPLATE;
    const sizeMm = colophon ? COLOPHON_SIZE_MM : TEXT_SIZE_MM;
    const leading = colophon ? COLOPHON_LEADING_MM : TEXT_LEADING_MM;
    // An empty line prints nothing and still takes its turn: the blank line
    // of a stored text is spacing, and the index is what spaces it.
    lines = text
      .split("\n")
      .map((l, i): SceneLine => ({ text: l, sizeMm, dyMm: i * leading, dxMm: 0 }))
      .filter((l) => l.text !== "");
    const pose = textePose(
      g,
      colophon,
      lines[lines.length - 1]?.dyMm ?? 0,
      Math.max(0, ...lines.map((l) => measure(l.text, sizeMm))),
    );
    at = pose.at;
    lines = lines.map((l) => ({
      ...l,
      sizeMm: l.sizeMm * pose.echelle,
      dyMm: l.dyMm * pose.echelle,
    }));
  }

  if (lines.length === 0) return null;
  const rect = lines
    .map((l) => inkBox(at.x, at.y + l.dyMm, l.text, l.sizeMm, measure))
    .reduce(union);
  return { rect, angle: 0, reading: 0, role: { role: "text", at, lines } };
}

/**
 * One free object, laid out inside the box the reader drew.
 *
 * **This is the one place the two frames meet.** The object comes straight
 * out of `album.json`, so its box is in the engine's own frame — millimetres,
 * origin bottom-left — and everything else on this side is top-left. The flip
 * happens here, once, and reads like the flip the parity test performs on the
 * fixture, because it is the same flip.
 *
 * The angle is not flipped: it is kept as the engine stores it, and a
 * renderer negates it once through `angleEcran`.
 */
function objetLibre(
  index: number,
  objet: Objet,
  g: SpreadGeometry,
  reading: number,
  measure: Measure,
): SceneObject {
  const rect: Rect = { x: objet.x, y: g.h - (objet.y + objet.h), w: objet.w, h: objet.h };
  // An ornament is laid out by nothing: its box keeps the drawing's own
  // aspect ratio, so the box **is** the ink. Nothing to wrap, and no face to
  // wrap it in.
  if (objet.type === "ornement") {
    return {
      rect,
      angle: objet.angle ?? 0,
      reading,
      role: {
        role: "ornement",
        index,
        pack: objet.pack,
        id: objet.id,
        couleur: couleurDe(objet),
      },
    };
  }
  // Neither is a sticker: its box keeps the drawing's aspect ratio, and it
  // carries no ink of its own to resolve.
  if (objet.type === "sticker") {
    return {
      rect,
      angle: objet.angle ?? 0,
      reading,
      role: { role: "sticker", index, pack: objet.pack, id: objet.id },
    };
  }
  // Un aplat est sa boîte.
  if (objet.type === "forme") {
    const contour = lireContour(objet.contour);
    return {
      rect,
      angle: objet.angle ?? 0,
      reading,
      role: { role: "forme", index, ...(contour ? { contour } : {}), couleur: couleurDe(objet) },
    };
  }
  // A map is laid out by nothing either: its box is its ink.
  if (objet.type === "carte") {
    return {
      rect,
      angle: objet.angle ?? 0,
      reading,
      role: {
        role: "carte",
        index,
        ...("source" in objet && objet.source === "photos"
          ? { source: "photos" as const }
          : { debut: (objet as { debut: number }).debut, fin: (objet as { fin: number }).fin }),
        ...(objet.reglages ? { reglages: objet.reglages } : {}),
      },
    };
  }
  const tailleMm = objet.taille_pt * PT_MM;
  const interligne = interligneDe(objet);
  const align: Alignement = objet.alignement ?? "gauche";
  // Un bloc dans sa face se replie dans sa face : ses coupures et ses
  // décalages en dépendent. Quand le fichier manque, la famille n'est pas
  // posée et la mesure retombe sur la face du livre, comme le PDF.
  const famille = objet.police ? familleObjet(objet.police) : undefined;
  const mesureBloc: Measure = (t, s) => measure(t, s, famille);

  const { lignes, tropLarge } = replier(objet.texte, objet.w, tailleMm, mesureBloc);
  const lines: SceneLine[] = lignes.map((text, i) => ({
    text,
    sizeMm: tailleMm,
    dyMm: i * interligne,
    dxMm: decalage(align, objet.w, mesureBloc(text, tailleMm)),
  }));

  // The set height: the drop to the last baseline plus the line box that
  // baseline carries. Taller than the box means the text runs past the bottom
  // — which it may, out loud.
  const hauteur = (lines[lines.length - 1]?.dyMm ?? 0) + tailleMm * 1.35;
  const at: Point = { x: rect.x, y: rect.y + tailleMm };

  return {
    rect,
    angle: objet.angle ?? 0,
    reading,
    role: {
      role: "free_text",
      index,
      at,
      lines,
      align,
      overflow: hauteur > objet.h + 1e-9,
      tropLarge,
      ...(famille ? { famille } : {}),
      couleur: couleurDe(objet),
    },
  };
}

/**
 * The same scene with one cell framed differently — the gesture in flight,
 * before it lands on the undo stack.
 *
 * It belongs here rather than in a renderer because *both* renderers need
 * it, and because a draft is not a different scene: it is the same objects
 * with one framing not yet written down. Neither renderer has to know what
 * a crop draft is; they draw whatever scene they are handed.
 */
export function avecRecadrage(
  scene: Scene,
  cell: number,
  focal: [number, number],
  zoom: number,
): Scene {
  return {
    ...scene,
    objects: scene.objects.map((o) =>
      o.role.role === "photo" && o.role.cell === cell
        ? { ...o, role: { ...o.role, focal, zoom } }
        : o,
    ),
  };
}

/** Whether a rectangle holds a point, edges included. Which object wins on
 *  a shared edge is not this function's problem: the paint order decides,
 *  and `hitTest` reads it from the front. */
export function contains(r: Rect, x: number, y: number): boolean {
  return x >= r.x && x <= r.x + r.w && y >= r.y && y <= r.y + r.h;
}

/**
 * What sits under a point, as the object's depth — or null for bare paper.
 *
 * The scene comes out in paint order, so the answer is the *last* object
 * that holds the point: a caption laid over a photograph is what the reader
 * sees there, and what a click must reach. This is the function that
 * replaces the `<div>` a canvas takes away, which is why it is pure, why it
 * is tested without a canvas, and why it was written before anything needed
 * it.
 */
export function hitTest(scene: Scene, x: number, y: number): number | null {
  for (let i = scene.objects.length - 1; i >= 0; i -= 1) {
    if (touche(scene.objects[i], x, y)) return i;
  }
  return null;
}

/** Whether an object holds a point, its angle included.
 *
 * A turned box is not tested with a turned test: the *point* is turned back
 * instead, by the object's own angle, and then the box is the upright box it
 * always was. One rotation instead of four half-plane tests, and the upright
 * case costs nothing because `tourner` is never called for it. */
export function touche(o: SceneObject, x: number, y: number): boolean {
  // Une case carnet se touche par sa boîte **avec son bord blanc** : le bord
  // fait partie de la photo que la main voit. Sans bord, `boiteDe` rend `rect`.
  const boite = boiteDe(o);
  const p = o.angle === 0 ? { x, y } : tourner({ x, y }, centre(boite), -o.angle);
  if (!contains(boite, p.x, p.y)) return false;
  // Un coin que le contour coupe est du papier.
  const { role } = o;
  if ((role.role !== "photo" && role.role !== "forme") || !role.contour) return true;
  return contientContour(role.contour, o.rect, p.x, p.y, role.role === "photo" ? role.bordMm : 0);
}

/** La case sous un point, par la scène : le test lit l'ordre de peinture à
 *  l'envers, donc une légende posée sur une photo répond pour la photo qu'elle
 *  nomme — le cas dont un geste parle. La case du dessus l'emporte quand deux
 *  cases carnet se recouvrent un peu (l'ordre des cases est leur profondeur).
 *  Écrite une fois : le DOM et le canvas la partagent. */
export function caseAuPoint(scene: Scene, x: number, y: number): number | null {
  const at = hitTest(scene, x, y);
  if (at === null) return null;
  const role = scene.objects[at].role;
  return role.role === "photo" || role.role === "photo_caption" ? role.cell : null;
}

/** La photo ou la forme sous un doigt : la première peinte dessus, le papier
 *  d'un coin découpé laissant passer. Les textes et les autres objets ont leur
 *  propre cible sur l'iPhone. */
export function sousLeDoigt(
  scene: Scene,
  x: number,
  y: number,
): { cell: number } | { objet: number } | null {
  for (let i = scene.objects.length - 1; i >= 0; i -= 1) {
    const { role } = scene.objects[i];
    if (role.role !== "photo" && role.role !== "forme") continue;
    if (touche(scene.objects[i], x, y))
      return role.role === "photo" ? { cell: role.cell } : { objet: role.index };
  }
  return null;
}

/** The depth of the photograph in a given cell, or null when that cell holds
 *  none. The editor still speaks in cells — a selection, a swap, a drop are
 *  all about the cell — and this is the one place that translation lives. */
export function depthOfCell(scene: Scene, cell: number): number | null {
  const at = scene.objects.findIndex(
    (o) => o.role.role === "photo" && o.role.cell === cell,
  );
  return at === -1 ? null : at;
}

/** Ce qu'un dépôt sur la page demande : poser une photo de la réserve dans une
 *  case, ou échanger deux cases. */
export type Depot =
  | { type: "placer"; cell: number; photo: { src: string; focal: [number, number] } }
  | { type: "echanger"; from: number; cell: number };

/**
 * Ce que fait un dépôt au point `(x, y)` (millimètres, repère de la scène) : la
 * case dessous, par `caseAuPoint` — **bord blanc d'une case carnet compris** —,
 * puis la photo de la réserve (`reserve`, le JSON de `TYPE_PHOTO`) ou la case
 * qu'on glisse (`glisse`, son rang). `null` : le papier nu, une case sur
 * elle-même, ou un dépôt qu'on ne comprend pas.
 *
 * Écrite une fois pour les deux rendus. Le canvas lit le point lui-même ; le DOM
 * ne le pouvait pas depuis la case, dont le bord blanc est un `box-shadow` que
 * le pointeur ne touche pas : le dépôt tombait sur la page, et rien ne se
 * passait. Le conteneur de la page l'appelle donc pour ce que la case n'a pas pris.
 */
export function depotSurLaPage(
  scene: Scene,
  x: number,
  y: number,
  donnees: { reserve?: string; glisse?: string },
): Depot | null {
  const cell = caseAuPoint(scene, x, y);
  if (cell === null) return null;
  if (donnees.reserve) {
    try {
      const p = JSON.parse(donnees.reserve) as { src?: unknown; focal?: [number, number] };
      if (typeof p.src === "string" && p.src) {
        return { type: "placer", cell, photo: { src: p.src, focal: p.focal ?? [0.5, 0.42] } };
      }
    } catch {
      /* pas à nous */
    }
    return null;
  }
  if (donnees.glisse !== undefined && donnees.glisse !== "") {
    const from = Number(donnees.glisse);
    if (Number.isInteger(from) && from !== cell) return { type: "echanger", from, cell };
  }
  return null;
}
