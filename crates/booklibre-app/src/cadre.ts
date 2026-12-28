// La place d'une photo dans sa case : le port de `cadre.rs`, plus les gestes
// qui la changent. `Slot.cadre` est en fractions de la case, coin haut gauche,
// y vers le bas, dans le repère de la case (une case carnet garde son angle).
// Absent, la photo remplit sa case.
//
// **`fenetre` est la seule porte vers des millimètres**, et `casesDe` celle des
// planches : `album.ts::slotsFor` ne sert plus qu'aux gabarits candidats.

import type { Rect, Slot, Spread, SpreadGeometry } from "./album";
import { carnetsFor, slotsFor } from "./album";
import { ENCRE_BAS, ENCRE_HAUT } from "./quatrieme";
import { centre, tourner } from "./scene";

export type Cadre = [number, number, number, number];
/** Les quatre coins d'une photo, dans l'ordre où on les lit. */
export type Coin = "hg" | "hd" | "bg" | "bd";
export const COINS: Coin[] = ["hg", "hd", "bg", "bd"];

/** Le petit côté ne descend pas plus bas (`cadre.rs::CADRE_MIN_MM`). */
export const CADRE_MIN_MM = 20;
const PLEIN: Cadre = [0, 0, 1, 1];

/** Le cadre tel qu'il s'imprime dans une case de `w` × `h` mm, `null` quand la
 *  photo la remplit : `cadre.rs::borner`, expression pour expression. */
export function borner(cadre: Cadre | null | undefined, w: number, h: number): Cadre | null {
  if (!Array.isArray(cadre) || cadre.length !== 4) return null;
  const [x, y, cw0, ch0] = cadre;
  if (!cadre.every(Number.isFinite) || cw0 <= 0 || ch0 <= 0) return null;
  const k = Math.max(
    Math.min(CADRE_MIN_MM, w) / (cw0 * w),
    Math.min(CADRE_MIN_MM, h) / (ch0 * h),
    1,
  );
  const [cw, ch] = [Math.min(cw0 * k, 1), Math.min(ch0 * k, 1)];
  if (cw >= 1 && ch >= 1) return null;
  const dans = (v: number, max: number) => Math.min(Math.max(v, 0), max);
  return [dans(x, 1 - cw), dans(y, 1 - ch), cw, ch];
}

/** La fenêtre réelle de la photo dans la case `r`, origine en haut à gauche ;
 *  elle porte l'angle de la case, autour de son propre centre. */
export function fenetre(r: Rect, angle: number, cadre: Cadre | null | undefined): Rect {
  const c = borner(cadre, r.w, r.h);
  if (!c) return r;
  const [x, y, w, h] = c;
  const f = { x: r.x + x * r.w, y: r.y + y * r.h, w: w * r.w, h: h * r.h };
  if (angle === 0) return f;
  const m = tourner(centre(f), centre(r), angle);
  return { ...f, x: m.x - f.w / 2, y: m.y - f.h / 2 };
}

/** Les cases d'une planche telles qu'elles s'impriment : `pdf.rs::cases_de`. */
export function casesDe(spread: Spread, g: SpreadGeometry): Rect[] {
  const n = spread.slots.length;
  const carnets = carnetsFor(spread.template, n, g);
  return slotsFor(spread.template, n, g).map((r, i) =>
    fenetre(r, carnets[i]?.angle ?? 0, spread.slots[i]?.cadre),
  );
}

/** Une ligne de la première s'imprime-t-elle sur la photo ? Le miroir de
 *  `cover.rs::sur_la_photo`, `y` étant ici la ligne de base comptée du haut. */
export function surLaPhoto(
  photo: Slot,
  surface: Rect,
  x: number,
  y: number,
  corpsMm: number,
  large: number,
): boolean {
  if (!borner(photo.cadre, surface.w, surface.h)) return true;
  const f = fenetre(surface, 0, photo.cadre);
  return (
    x >= f.x &&
    x + large <= f.x + f.w &&
    y + corpsMm * ENCRE_BAS <= f.y + f.h &&
    y - corpsMm * ENCRE_HAUT >= f.y
  );
}

/** La photo avec ce cadre, la clé absente quand elle remplit sa case. */
export function avecCadreDePhoto(slot: Slot, cadre: Cadre | null): Slot {
  const { cadre: _, ...pleine } = slot;
  return cadre ? { ...pleine, cadre } : pleine;
}

/** Chaque photo à la taille de sa case : ce que fait toute disposition
 *  nouvelle (`model.rs::photos_pleines`). */
export const pleines = (slots: Slot[]): Slot[] =>
  slots.map((s) => (s.cadre ? avecCadreDePhoto(s, null) : s));

// ---- les gestes -------------------------------------------------------------

/** Au dix millième de case : trois centièmes de millimètre au plus, et un
 *  `album.json` qui se relit. */
const arrondir = (v: number) => Math.round(v * 1e4) / 1e4;
const net = (c: Cadre): Cadre => c.map(arrondir) as Cadre;

/** L'aimant, en part de case : la photo se colle à sa taille pleine et au
 *  centre de sa case quand elle en est à moins de ça. */
export const AIMANT = 0.03;

/** Le cadre `depart` dont on tire le coin `coin` de (`dx`, `dy`) mm **dans le
 *  repère de la case**. Le coin opposé ne bouge pas, les proportions restent :
 *  l'image visible ne se recadre pas. `null` : la photo est pleine. */
export function tirerCoin(
  depart: Cadre | null,
  coin: Coin,
  dx: number,
  dy: number,
  w: number,
  h: number,
): Cadre | null {
  const [x, y, cw, ch] = depart ?? PLEIN;
  const [gauche, haut] = [coin === "hg" || coin === "bg", coin === "hg" || coin === "hd"];
  const [pw, ph] = [cw * w, ch * h];
  // La main projetée sur la diagonale : c'est elle qui garde les proportions.
  const k0 = 1 + ((gauche ? -dx : dx) * pw + (haut ? -dy : dy) * ph) / (pw * pw + ph * ph);
  const max = Math.min((gauche ? x + cw : 1 - x) / cw, (haut ? y + ch : 1 - y) / ch);
  const min = Math.max(Math.min(CADRE_MIN_MM, w) / pw, Math.min(CADRE_MIN_MM, h) / ph);
  let k = Math.min(Math.max(k0, Math.min(min, max)), max);
  if (max - k < AIMANT / Math.max(cw, ch)) k = max;
  const [nw, nh] = [cw * k, ch * k];
  return borner(net([gauche ? x + cw - nw : x, haut ? y + ch - nh : y, nw, nh]), w, h);
}

/** Le cadre `depart` déplacé de (`dx`, `dy`) mm dans le repère de la case, tenu
 *  dans la case et aimanté à son centre, un axe à la fois. Les flèches passent
 *  `aimant` à 0 : un pas plus petit que lui n'en sortirait jamais. */
export function deplacerCadre(
  depart: Cadre,
  dx: number,
  dy: number,
  w: number,
  h: number,
  aimant = AIMANT,
): Cadre {
  const [x, y, cw, ch] = depart;
  const axe = (v: number, taille: number) => {
    const tenu = Math.min(Math.max(v, 0), 1 - taille);
    const milieu = (1 - taille) / 2;
    return Math.abs(tenu - milieu) < aimant ? milieu : tenu;
  };
  return net([axe(x + dx / w, cw), axe(y + dy / h, ch), cw, ch]);
}

/** La taille d'une photo en pour cent de sa case, pour la glissière. */
export function tailleDuCadre(cadre: Cadre | null | undefined, w: number, h: number): number {
  const c = borner(cadre, w, h);
  return c ? Math.round(Math.max(c[2], c[3]) * 100) : 100;
}

/** La plus petite taille que la glissière offre, en pour cent. */
export function tailleMin(w: number, h: number): number {
  return Math.min(100, Math.ceil(100 * Math.max(CADRE_MIN_MM / w, CADRE_MIN_MM / h)));
}

/** Le cadre mis à `pourcent` de sa case, autour de son centre : ce que règlent
 *  la glissière et les flèches, sans viser un coin. */
export function taillerCadre(
  cadre: Cadre | null | undefined,
  pourcent: number,
  w: number,
  h: number,
): Cadre | null {
  const [x, y, cw, ch] = borner(cadre, w, h) ?? PLEIN;
  const k = pourcent / 100 / Math.max(cw, ch);
  const [nw, nh] = [cw * k, ch * k];
  return borner(net([x + (cw - nw) / 2, y + (ch - nh) / 2, nw, nh]), w, h);
}
