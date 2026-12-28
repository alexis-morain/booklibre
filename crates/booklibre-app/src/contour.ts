// Le contour d'une photo, le tracé où son encre s'arrête : le port de
// `contour.rs`, origine en haut à gauche. La table `tests/contours.json` du
// moteur tient les deux ensemble.

import type { Rect } from "./album";

export const CONTOURS = [
  "arche",
  "arche:bas",
  "rond",
  "pilule",
  "coin:hg",
  "coin:hd",
  "coin:bg",
  "coin:bd",
] as const;
export type Contour = (typeof CONTOURS)[number];

type P = [number, number];
/** Aller, droite, ou courbe (deux poignées puis l'arrivée), en millimètres. */
export type Pas = ["M", P] | ["L", P] | ["C", P, P, P];

/** La distance des poignées d'un quart de cercle en cubiques. */
const K = 0.5522847498;

/** `null` pour un nom inconnu : la photo se montre alors entière. */
export const lireContour = (nom: unknown): Contour | null =>
  CONTOURS.find((c) => c === nom) ?? null;

/** L'arrondi [horizontal, vertical] de chaque coin : haut gauche, haut droit,
 *  bas droit, bas gauche. */
function arrondis(c: Contour, w: number, h: number): [P, P, P, P] {
  const vif: P = [0, 0];
  const p = Math.min(w, h) / 2;
  const petit: P = [p, p];
  const a = Math.min(w / 2, h);
  const arche: P = [a, a];
  const ovale: P = [w / 2, h / 2];
  switch (c) {
    case "arche":
      return [arche, arche, vif, vif];
    case "arche:bas":
      return [vif, vif, arche, arche];
    case "rond":
      return [ovale, ovale, ovale, ovale];
    case "pilule":
      return [petit, petit, petit, petit];
    case "coin:hg":
      return [petit, vif, vif, vif];
    case "coin:hd":
      return [vif, petit, vif, vif];
    case "coin:bd":
      return [vif, vif, petit, vif];
    case "coin:bg":
      return [vif, vif, vif, petit];
  }
}

/** Le tracé sur la fenêtre `r`, dans le sens des aiguilles d'une montre depuis
 *  le coin haut gauche. Il se referme sur son premier point. */
export function traceDe(c: Contour, r: Rect): Pas[] {
  const [g, d, h, b] = [r.x, r.x + r.w, r.y, r.y + r.h];
  const [hg, hd, bd, bg] = arrondis(c, r.w, r.h);
  const t: Pas[] = [["M", [g + hg[0], h]]];
  const coins: [P, P, P][] = [
    [[d, h], [d - hd[0], h], [d, h + hd[1]]],
    [[d, b], [d, b - bd[1]], [d - bd[0], b]],
    [[g, b], [g + bg[0], b], [g, b - bg[1]]],
    [[g, h], [g, h + hg[1]], [g + hg[0], h]],
  ];
  for (const [coin, de, vers] of coins) {
    t.push(["L", de]);
    if (de[0] === vers[0] && de[1] === vers[1]) continue;
    const poignee = (p: P): P => [p[0] + (coin[0] - p[0]) * K, p[1] + (coin[1] - p[1]) * K];
    t.push(["C", poignee(de), poignee(vers), vers]);
  }
  return t;
}

/** Le tracé en chemin SVG, que prennent aussi `Path2D` et `clip-path`. */
export const cheminSvg = (trace: Pas[]): string =>
  trace.map(([lettre, ...points]) => lettre + points.flat().join(" ")).join("") + "Z";

/** Le tracé en `clip-path`, en pour cent de sa boîte : la même découpe pour une
 *  vignette et pour la planche. Une courbe y devient 32 droites. */
export function decoupe(c: Contour, w: number, h: number): string {
  const points: P[] = [];
  for (const pas of traceDe(c, { x: 0, y: 0, w, h })) {
    if (pas[0] !== "C") {
      points.push(pas[1]);
      continue;
    }
    const [, p1, p2, p3] = pas;
    const p0 = points[points.length - 1];
    for (let i = 1; i <= 32; i++) {
      const [t, u] = [i / 32, 1 - i / 32];
      const en = (k: 0 | 1) =>
        u ** 3 * p0[k] + 3 * u * u * t * p1[k] + 3 * u * t * t * p2[k] + t ** 3 * p3[k];
      points.push([en(0), en(1)]);
    }
  }
  const pct = (v: number, cote: number) => `${+((100 * v) / cote).toFixed(3)}%`;
  return `polygon(${points.map(([x, y]) => `${pct(x, w)} ${pct(y, h)}`).join(",")})`;
}

/** Le point est-il dans le contour, grandi de son bord blanc ? */
export function contientContour(c: Contour, r: Rect, px: number, py: number, bordMm = 0): boolean {
  const [x, y, m] = [px - r.x, py - r.y, bordMm];
  if (x < -m || x > r.w + m || y < -m || y > r.h + m) return false;
  const [hg, hd, bd, bg] = arrondis(c, r.w, r.h);
  const dans = (a: P, dx: number, dy: number) =>
    a[0] <= 0 ||
    a[1] <= 0 ||
    dx <= 0 ||
    dy <= 0 ||
    (dx / (a[0] + m)) ** 2 + (dy / (a[1] + m)) ** 2 <= 1;
  return (
    dans(hg, hg[0] - x, hg[1] - y) &&
    dans(hd, x - (r.w - hd[0]), hd[1] - y) &&
    dans(bd, x - (r.w - bd[0]), y - (r.h - bd[1])) &&
    dans(bg, bg[0] - x, y - (r.h - bg[1]))
  );
}
