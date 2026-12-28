// La place d'une photo sur sa page : le port de `cadre.rs`, plus les gestes
// qui la changent. `Slot.cadre` est en fractions de la case, coin haut gauche,
// y vers le bas, dans le repère de la case (une case carnet garde son angle) ;
// il peut en sortir et la dépasser, sa page le tient. Absent, la photo remplit
// sa case.
//
// **`fenetre` est la seule porte vers des millimètres**, et `casesDe` celle des
// planches : `album.ts::slotsFor` ne sert plus qu'aux gabarits candidats.

import type { Rect, Slot, Spread, SpreadGeometry } from "./album";
import { carnetsFor, slotsFor } from "./album";
import { ENCRE_BAS, ENCRE_HAUT } from "./quatrieme";
import { centre, emprise, tourner } from "./scene";

export type Cadre = [number, number, number, number];
/** Les quatre coins d'une photo, dans l'ordre où on les lit. */
export type Coin = "hg" | "hd" | "bg" | "bd";
export const COINS: Coin[] = ["hg", "hd", "bg", "bd"];

/** Le petit côté ne descend pas plus bas (`cadre.rs::CADRE_MIN_MM`). */
export const CADRE_MIN_MM = 20;
const PLEIN: Cadre = [0, 0, 1, 1];

/** Sous ce dépassement, en millimètres, rien ne bouge (`cadre.rs::RIEN_MM`). */
const RIEN_MM = 1e-9;

/** Où vit une photo : sa case, l'angle de la case, et la page qui la tient. */
export interface Lieu {
  rect: Rect;
  angle: number;
  page: Rect;
}

/** Une surface de couverture : la photo n'en sort pas. */
export const surface = (rect: Rect): Lieu => ({ rect, angle: 0, page: rect });

/** La moitié de planche de la case `r`, fond perdu compris : `cadre.rs::page_de`. */
export function pageDe(r: Rect, g: SpreadGeometry): Rect {
  const pli = g.w / 2;
  if (r.x >= pli - 1e-6) return { x: pli, y: 0, w: pli, h: g.h };
  if (r.x + r.w <= pli + 1e-6) return { x: 0, y: 0, w: pli, h: g.h };
  return { x: 0, y: 0, w: g.w, h: g.h };
}

const estPleine = (c: Cadre) =>
  [c[0], c[1], c[2] - 1, c[3] - 1].every((v) => Math.abs(v) < 5e-5);

/** La boîte droite d'une photo de `w` × `h` mm penchée de `angle` degrés. */
function boite(w: number, h: number, angle: number): [number, number] {
  if (angle === 0) return [w, h];
  const a = (angle * Math.PI) / 180;
  const [sin, cos] = [Math.abs(Math.sin(a)), Math.abs(Math.cos(a))];
  return [w * cos + h * sin, w * sin + h * cos];
}

/** Le cadre tel qu'il s'imprime, `null` quand la photo remplit sa case :
 *  `cadre.rs::borner`, expression pour expression. */
export function borner(cadre: Cadre | null | undefined, lieu: Lieu): Cadre | null {
  if (!Array.isArray(cadre) || cadre.length !== 4) return null;
  const [x, y, cw0, ch0] = cadre;
  if (!cadre.every(Number.isFinite) || cw0 <= 0 || ch0 <= 0) return null;
  // Sa case, même quand un gabarit la pose plus près du bord que la page.
  if (estPleine(cadre)) return null;
  const { rect: r, angle, page } = lieu;
  let k = Math.max(
    Math.min(CADRE_MIN_MM, r.w) / (cw0 * r.w),
    Math.min(CADRE_MIN_MM, r.h) / (ch0 * r.h),
    1,
  );
  const [gw, gh] = boite(cw0 * k * r.w, ch0 * k * r.h, angle);
  if (gw > page.w + RIEN_MM || gh > page.h + RIEN_MM) k *= Math.min(page.w / gw, page.h / gh);
  const [cw, ch] = [cw0 * k, ch0 * k];
  const [bw, bh] = boite(cw * r.w, ch * r.h, angle);
  const c = tourner(
    { x: r.x + (x + cw / 2) * r.w, y: r.y + (y + ch / 2) * r.h },
    centre(r),
    angle,
  );
  const dx = rentrer(c.x, bw, page.x, page.w);
  const dy = rentrer(c.y, bh, page.y, page.h);
  let rendu: Cadre = [x, y, cw, ch];
  if (dx !== 0 || dy !== 0) {
    const d = tourner({ x: dx, y: dy }, { x: 0, y: 0 }, -angle);
    rendu = [x + d.x / r.w, y + d.y / r.h, cw, ch];
  }
  return estPleine(rendu) ? null : rendu;
}

/** Ce qu'il faut ajouter à un axe pour que la boîte tienne dans la page. */
function rentrer(c: number, b: number, bord: number, taille: number): number {
  const [avant, apres] = [bord - (c - b / 2), c + b / 2 - (bord + taille)];
  return avant > RIEN_MM ? avant : apres > RIEN_MM ? -apres : 0;
}

/** La fenêtre réelle de la photo, origine en haut à gauche ; elle porte l'angle
 *  de la case, autour de son propre centre. */
export function fenetre(cadre: Cadre | null | undefined, lieu: Lieu): Rect {
  const { rect: r, angle } = lieu;
  const c = borner(cadre, lieu);
  if (!c) return r;
  const [x, y, w, h] = c;
  const f = { x: r.x + x * r.w, y: r.y + y * r.h, w: w * r.w, h: h * r.h };
  if (angle === 0) return f;
  const m = tourner(centre(f), centre(r), angle);
  return { ...f, x: m.x - f.w / 2, y: m.y - f.h / 2 };
}

/** Le lieu de chaque photo d'une planche. */
export function lieuxDe(spread: Spread, g: SpreadGeometry): Lieu[] {
  const n = spread.slots.length;
  const carnets = carnetsFor(spread.template, n, g);
  return slotsFor(spread.template, n, g).map((rect, i) => ({
    rect,
    angle: carnets[i]?.angle ?? 0,
    page: pageDe(rect, g),
  }));
}

/** Les cases d'une planche telles qu'elles s'impriment : `pdf.rs::cases_de`. */
export const casesDe = (spread: Spread, g: SpreadGeometry): Rect[] =>
  lieuxDe(spread, g).map((lieu, i) => fenetre(spread.slots[i]?.cadre, lieu));

/** L'ordre de peinture des photos : la plus grande dessous dès qu'une main en a
 *  posé une, sinon celui des cases (`cadre.rs::ordre_de_peinture`). */
export function ordreDePeinture(slots: Slot[], fenetres: Rect[]): number[] {
  const ordre = slots.slice(0, fenetres.length).map((_, i) => i);
  if (!slots.some((s) => s.cadre)) return ordre;
  const aire = fenetres.map((f) => Math.round(f.w * f.h * 100));
  return ordre.sort((a, b) => aire[b] - aire[a]);
}

/** Une ligne de la première s'imprime-t-elle sur la photo ? Le miroir de
 *  `cover.rs::sur_la_photo`, `y` étant ici la ligne de base comptée du haut. */
export function surLaPhoto(
  photo: Slot,
  rect: Rect,
  x: number,
  y: number,
  corpsMm: number,
  large: number,
): boolean {
  if (!borner(photo.cadre, surface(rect))) return true;
  const f = fenetre(photo.cadre, surface(rect));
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

/** La photo, voilée ou non ; la clé absente quand elle ne l'est pas. */
export function avecVoile(slot: Slot, voile: boolean | undefined): Slot {
  const { voile: _, ...claire } = slot;
  return voile ? { ...claire, voile } : claire;
}

/** `photo` dans la place de `place` : son cadre et son voile y restent. */
export const aLaPlaceDe = (photo: Slot, place: Slot): Slot =>
  avecVoile(avecCadreDePhoto(photo, place.cadre ?? null), place.voile);

/** Chaque photo à la taille de sa case et sans voile : ce que fait toute
 *  disposition nouvelle (`model.rs::photos_pleines`). */
export const pleines = (slots: Slot[]): Slot[] =>
  slots.map((s) => (s.cadre || s.voile ? avecVoile(avecCadreDePhoto(s, null), false) : s));

// ---- les gestes -------------------------------------------------------------

/** Au dix millième de case : trois centièmes de millimètre au plus, et un
 *  `album.json` qui se relit. */
const arrondir = (v: number) => Math.round(v * 1e4) / 1e4;
const net = (c: Cadre): Cadre => c.map(arrondir) as Cadre;

/** À combien de millimètres un bord se colle à un repère. */
export const AIMANT_MM = 2;

/** Une ligne où un bord ou un milieu se colle, et à quelle distance. */
interface Ligne {
  v: number;
  seuil: number;
}
/** Les repères d'une page, par axe : les bords visent des bords, les milieux
 *  des milieux. */
export interface Reperes {
  bords: { x: Ligne[]; y: Ligne[] };
  milieux: { x: Ligne[]; y: Ligne[] };
}

/** Ce qui attire la photo d'un lieu : sa case, le bord et le milieu de sa page,
 *  la marge, et les autres photos de la même page.
 *
 *  Le bord extérieur attire de plus loin que le fond perdu n'est large : une
 *  photo qui s'arrêterait entre la coupe et lui laisserait un filet blanc. La
 *  coupe elle-même n'est donc pas un repère. */
export function reperesDe(
  lieu: Lieu,
  { bleed = 0, margin = 0, w = 0 }: Partial<SpreadGeometry> = {},
  voisines: Rect[] = [],
): Reperes {
  const { page } = lieu;
  const ligne = (v: number): Ligne => ({ v, seuil: AIMANT_MM });
  const bord = (v: number, exterieur: boolean): Ligne => ({
    v,
    seuil: AIMANT_MM + (exterieur ? bleed : 0),
  });
  const droites = [emprise(lieu.rect, lieu.angle, 0), ...voisines.filter((r) => memePage(r, page))];
  const axe = (a: number, l: number, debut: [number, number][], ouvertA: boolean, ouvertB: boolean) => ({
    bords: [
      bord(a, ouvertA),
      bord(a + l, ouvertB),
      ...(margin > 0
        ? [ligne(a + margin + (ouvertA ? bleed : 0)), ligne(a + l - margin - (ouvertB ? bleed : 0))]
        : []),
      ...debut.flatMap(([p, t]) => [ligne(p), ligne(p + t)]),
    ],
    milieux: [ligne(a + l / 2), ...debut.map(([p, t]) => ligne(p + t / 2))],
  });
  const x = axe(page.x, page.w, droites.map((r) => [r.x, r.w]), page.x === 0, page.x + page.w >= w - 1e-6);
  const y = axe(page.y, page.h, droites.map((r) => [r.y, r.h]), true, true);
  return { bords: { x: x.bords, y: y.bords }, milieux: { x: x.milieux, y: y.milieux } };
}

const memePage = (r: Rect, page: Rect) => {
  const m = r.x + r.w / 2;
  return m >= page.x && m <= page.x + page.w;
};

export const SANS_REPERES: Reperes = { bords: { x: [], y: [] }, milieux: { x: [], y: [] } };

/** Le plus petit écart qui colle l'une des valeurs à l'une des lignes. */
function ecartAimante(paires: [number, Ligne[]][]): number {
  let mieux = 0;
  let part = 1;
  for (const [v, lignes] of paires)
    for (const l of lignes) {
      const p = Math.abs(l.v - v) / l.seuil;
      if (p < part) [part, mieux] = [p, l.v - v];
    }
  return mieux;
}

/** Les repères que la photo touche, à tracer pendant le geste. */
export function reperesTouches(
  cadre: Cadre | null,
  lieu: Lieu,
  { bords, milieux }: Reperes,
): { x: number[]; y: number[] } {
  const e = emprise(fenetre(cadre, lieu), lieu.angle, 0);
  const touche = (valeurs: number[], lignes: Ligne[]) =>
    lignes.map((l) => l.v).filter((v) => valeurs.some((w) => Math.abs(v - w) < 0.05));
  const uniques = (v: number[]) => [...new Set(v.map((n) => Math.round(n * 10) / 10))];
  return {
    x: uniques([
      ...touche([e.x, e.x + e.w], bords.x),
      ...touche([e.x + e.w / 2], milieux.x),
    ]),
    y: uniques([
      ...touche([e.y, e.y + e.h], bords.y),
      ...touche([e.y + e.h / 2], milieux.y),
    ]),
  };
}

/** Le cadre `depart` déplacé de (`dx`, `dy`) mm **sur la page**, tenu dedans.
 *  Les flèches ne passent pas de repères : un pas plus petit que l'aimant n'en
 *  sortirait jamais. */
export function deplacerCadre(
  depart: Cadre | null,
  dx: number,
  dy: number,
  lieu: Lieu,
  { bords, milieux }: Reperes = SANS_REPERES,
): Cadre | null {
  const { rect, angle, page } = lieu;
  const [x, y, cw, ch] = depart ?? PLEIN;
  const e = emprise(fenetre(depart, lieu), angle, 0);
  const axe = (v: number, taille: number, a: number, l: number, b: Ligne[], m: Ligne[]) => {
    const tenu = Math.max(a, Math.min(v, a + l - taille));
    return tenu + ecartAimante([[tenu, b], [tenu + taille, b], [tenu + taille / 2, m]]);
  };
  const d = tourner(
    {
      x: axe(e.x + dx, e.w, page.x, page.w, bords.x, milieux.x) - e.x,
      y: axe(e.y + dy, e.h, page.y, page.h, bords.y, milieux.y) - e.y,
    },
    { x: 0, y: 0 },
    -angle,
  );
  return borner(net([x + d.x / rect.w, y + d.y / rect.h, cw, ch]), lieu);
}

/** Le cadre `depart` dont on tire le coin `coin` de (`dx`, `dy`) mm **sur la
 *  page**. Le coin opposé ne bouge pas, les proportions restent : l'image
 *  visible ne se recadre pas. `null` : la photo est pleine. */
export function tirerCoin(
  depart: Cadre | null,
  coin: Coin,
  dx: number,
  dy: number,
  lieu: Lieu,
  { bords }: Reperes = SANS_REPERES,
): Cadre | null {
  const { rect, angle, page } = lieu;
  const [x, y, cw, ch] = borner(depart, lieu) ?? PLEIN;
  const f = fenetre(depart, lieu);
  const [sx, sy] = [coin === "hg" || coin === "bg" ? -1 : 1, coin === "hg" || coin === "hd" ? -1 : 1];
  const O = { x: 0, y: 0 };
  const ancre = tourner({ x: f.x + (sx < 0 ? f.w : 0), y: f.y + (sy < 0 ? f.h : 0) }, centre(f), angle);
  // Les trois coins qui bougent, vus de celui qui ne bouge pas.
  const [cote, pied, main] = [
    tourner({ x: sx * f.w, y: 0 }, O, angle),
    tourner({ x: 0, y: sy * f.h }, O, angle),
    tourner({ x: sx * f.w, y: sy * f.h }, O, angle),
  ];
  // La main projetée sur la diagonale : c'est elle qui garde les proportions.
  const k0 = 1 + (dx * main.x + dy * main.y) / (f.w * f.w + f.h * f.h);
  const jusque = (a: number, v: number, bas: number, haut: number) =>
    Math.abs(v) < 1e-9 ? Infinity : ((v > 0 ? haut : bas) - a) / v;
  const max = Math.min(
    ...[cote, pied, main].flatMap((v) => [
      jusque(ancre.x, v.x, page.x, page.x + page.w),
      jusque(ancre.y, v.y, page.y, page.y + page.h),
    ]),
  );
  const min = Math.max(Math.min(CADRE_MIN_MM, rect.w) / f.w, Math.min(CADRE_MIN_MM, rect.h) / f.h);
  let k = Math.min(Math.max(k0, Math.min(min, max)), max);
  // Les aimants : la taille d'origine, puis les repères qu'un bord droit croise.
  // Ils se comparent à ce que la main voit bouger, pas à une part de la taille.
  const pres = AIMANT_MM / Math.max(f.w, f.h);
  const crans: Ligne[] = [
    { v: 1 / Math.max(cw, ch), seuil: pres },
    { v: max, seuil: pres },
  ];
  if (angle === 0) {
    for (const l of bords.x) crans.push({ v: (l.v - ancre.x) / main.x, seuil: l.seuil / f.w });
    for (const l of bords.y) crans.push({ v: (l.v - ancre.y) / main.y, seuil: l.seuil / f.h });
  }
  k = Math.min(k + ecartAimante([[k, crans.filter((c) => c.v >= min && c.v <= max)]]), max);
  const [nw, nh] = [cw * k, ch * k];
  return borner(net([sx < 0 ? x + cw - nw : x, sy < 0 ? y + ch - nh : y, nw, nh]), lieu);
}

/** La taille d'une photo en pour cent de sa case, pour la glissière. */
export function tailleDuCadre(cadre: Cadre | null | undefined, lieu: Lieu): number {
  const c = borner(cadre, lieu);
  return c ? Math.round(Math.max(c[2], c[3]) * 100) : 100;
}

/** La plus petite taille que la glissière offre, en pour cent. */
export function tailleMin({ rect: { w, h } }: Lieu): number {
  return Math.min(100, Math.ceil(100 * Math.max(CADRE_MIN_MM / w, CADRE_MIN_MM / h)));
}

/** La plus grande : la photo touche les deux bords de sa page. */
export function tailleMax({ rect, angle, page }: Lieu): number {
  const [w, h] = boite(rect.w, rect.h, angle);
  return Math.max(100, Math.floor(100 * Math.min(page.w / w, page.h / h) + 1e-6));
}

/** La photo occupe-t-elle toute sa page ? Rien à déplacer : la glisser la
 *  recadre, comme avant. */
export function pleinePage(cadre: Cadre | null | undefined, lieu: Lieu): boolean {
  const f = fenetre(cadre, lieu);
  return f.w >= lieu.page.w - 0.5 && f.h >= lieu.page.h - 0.5;
}

/** Le cadre mis à `pourcent` de sa case, autour de son centre : ce que règlent
 *  la glissière, le pincement et les touches, sans viser un coin. */
export function taillerCadre(
  cadre: Cadre | null | undefined,
  pourcent: number,
  lieu: Lieu,
): Cadre | null {
  const [x, y, cw, ch] = borner(cadre, lieu) ?? PLEIN;
  const k = pourcent / 100 / Math.max(cw, ch);
  const [nw, nh] = [cw * k, ch * k];
  return borner(net([x + (cw - nw) / 2, y + (ch - nh) / 2, nw, nh]), lieu);
}
