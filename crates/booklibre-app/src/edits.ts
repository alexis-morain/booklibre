// Edit operations on an album. All pure: each returns a fresh Album, which is
// what the undo stack stores. The template fallback rule lives in core
// (`pdf.rs::fallback_template`); album.ts carries its port.

import {
  Album,
  COLOPHON_TEMPLATE,
  Cover,
  Discard,
  GARDE_TEMPLATE,
  Habit,
  Objet,
  Police,
  Rect,
  Reglage,
  Slot,
  Spread,
  SpreadGeometry,
  TailleLegendes,
  blocTitre,
  boiteDePage,
  spreadGeometry,
  templates,
  ZOOM_MAX,
  ZOOM_MIN,
  fallbackTemplate,
  templateCapacity,
  templateForCount,
  titreDuLivre,
} from "./album";
import {
  aLaPlaceDe, avecCadreDePhoto, avecHabit, avecVoile, borner, bornerHabit, carreDe, emprisesDe, habitPorte,
  lieuxDe, pleines, type Cadre,
} from "./cadre";
import { type Position, PREFIXE_AJOUT, type ReglageLieu, type ReglagesCarte, vueSerde } from "./carte";
import { lireContour, type Contour } from "./contour";
import { couleurValide } from "./couleur";
import { geometrieCourante } from "./geometrie";
import { REGLAGE_BORNE, estIdentite } from "./reglage";
import { ObjetColle } from "./pressePapier";
import { Cote, coteDe, emprise, pageDePose, recouvre, retenirAuPli, retournerBoite } from "./scene";

function withSpread(album: Album, at: number, spread: Spread | null): Album {
  const spreads = album.spreads.slice();
  if (spread) spreads[at] = spread;
  else spreads.splice(at, 1);
  return { ...album, spreads };
}

/** Every hand edit stamps its spread: the badge, and the recomposition
 *  shield, derive from this single mark. */
function touched(spread: Spread): Spread {
  return spread.edited ? spread : { ...spread, edited: true };
}

/**
 * Remove one photo from a spread. The template follows what remains: a quad
 * losing a photo becomes a trio. Counts without an exact template drop to the
 * largest one below, so the spread may lose a tail photo too; undo restores
 * everything. An emptied spread leaves the album.
 */
export function removePhoto(album: Album, at: number, slot: number): Album {
  const spread = album.spreads[at];
  if (!spread || slot >= spread.slots.length) return album;
  const slots = spread.slots.filter((_, i) => i !== slot);
  const fb = fallbackTemplate(spread.template, slots.length);
  if (!fb) return withSpread(album, at, null);
  return withSpread(album, at, touched({
    ...spread,
    template: fb.template,
    slots: pleines(slots.slice(0, fb.capacity)),
  }));
}

/**
 * Give a spread another template. A smaller one drops the tail photos; the
 * picker only offers templates the current count can fill, so no grid ever
 * shows a hole. Every photo takes its new cell whole.
 */
export function changeTemplate(album: Album, at: number, template: string): Album {
  const spread = album.spreads[at];
  if (!spread || spread.template === template) return album;
  const cap = templateCapacity(template);
  if (cap > spread.slots.length) return album;
  return withSpread(album, at, touched({
    ...spread,
    template,
    slots: pleines(spread.slots.slice(0, cap)),
  }));
}

/**
 * A spread can absorb one more photo only when the count n+1 has an exact
 * template; otherwise its grid would render with a hole. Same core table as
 * the fallback, read upward.
 */
export function growTemplate(
  current: string,
  count: number,
): { template: string; capacity: number } | null {
  const fam = templateForCount(count + 1);
  if (!fam || fam[1] !== count + 1) return null;
  const [family, capacity] = fam;
  const verso = `${family}_verso`;
  const keepVerso =
    current.endsWith("_verso") && templates().some(([t]: [string, number]) => t === verso);
  return { template: keepVerso ? verso : family, capacity };
}

/**
 * The spread one photo bigger, appended at the end and its template grown
 * to the exact count, or null when no template holds one more. The one
 * place a spread grows: a move, a rescue and an add all land here, so the
 * template rule cannot drift between them.
 */
function grownWith(spread: Spread, slot: Slot): Spread | null {
  const grown = growTemplate(spread.template, spread.slots.length);
  if (!grown) return null;
  return touched({
    ...spread,
    template: grown.template,
    slots: pleines([...spread.slots, slot]),
  });
}

/**
 * Is this spread a text page: the half-title, the colophon, a page somebody
 * wrote? A photo landing there would turn it into a photo spread and swallow
 * it, **empty or not** — the page is a text page by its template, not only by
 * the words it holds. The blank breathing page (`vide`) is not one: turning it
 * into a solo is what dropping a photo on it is for.
 */
export function estPageDeTexte(spread: Spread): boolean {
  return (
    spread.template === "texte" ||
    spread.template === "garde" ||
    spread.template === "colophon" ||
    (spread.text ?? "") !== ""
  );
}

/**
 * Why a photo cannot be added to a spread, or null when it can. A text page
 * would lose its text; a full spread has no larger exact template; a photo
 * already on the spread would make a duplicate pair, which the linter counts
 * as a defect.
 */
export function addBlocker(
  album: Album,
  at: number,
  src: string,
): "no_target" | "target_full" | "target_text" | "duplicate" | null {
  const dst = album.spreads[at];
  if (!dst) return "no_target";
  if (estPageDeTexte(dst)) return "target_text";
  if (dst.slots.some((s) => s.src === src)) return "duplicate";
  if (!growTemplate(dst.template, dst.slots.length)) return "target_full";
  return null;
}

/**
 * Add a photo to a spread, appended at the end; the template grows one
 * (E4, the counterpart of `movePhoto`'s destination). Returns the album
 * unchanged when `addBlocker` says why: the caller reads the reason and
 * offers « Insérer une planche après ».
 */
export function addPhoto(album: Album, at: number, photo: Slot): Album {
  if (addBlocker(album, at, photo.src) !== null) return album;
  const grown = grownWith(album.spreads[at], photo);
  return grown ? withSpread(album, at, grown) : album;
}

/**
 * Why a photo cannot move from one spread to another, or null when it can.
 * Moving never sacrifices a third photo: when the source would fall past an
 * exact template (6→5, 8→7), the move is refused rather than dropping a
 * bystander. Nor a page of text: a photo landing there would swallow it.
 */
export function moveBlocker(
  album: Album,
  from: number,
  slot: number,
  to: number,
): "no_target" | "target_full" | "target_text" | "source_breaks" | null {
  const src = album.spreads[from];
  const dst = album.spreads[to];
  if (!src || !dst || from === to || !src.slots[slot]) return "no_target";
  // A page that carries text would become a photo spread and lose it without
  // saying so: the half-title, the colophon, and a text page somebody wrote.
  // The breathing page has nothing to lose, and turning it into a solo is
  // what dropping a photo on it is for.
  if (estPageDeTexte(dst)) return "target_text";
  if (!growTemplate(dst.template, dst.slots.length)) return "target_full";
  const rest = src.slots.length - 1;
  if (rest > 0) {
    const fb = fallbackTemplate(src.template, rest);
    if (!fb || fb.capacity !== rest) return "source_breaks";
  }
  return null;
}

/**
 * Move one photo to another spread, appended at the end. The source falls
 * back one template (or leaves the album when emptied); the target grows one.
 */
export function movePhoto(
  album: Album,
  from: number,
  slot: number,
  to: number,
): Album {
  if (moveBlocker(album, from, slot, to) !== null) return album;
  const src = album.spreads[from];
  const dst = album.spreads[to];

  const spreads = album.spreads.slice();
  spreads[to] = grownWith(dst, src.slots[slot])!;
  const rest = src.slots.filter((_, i) => i !== slot);
  const fb = fallbackTemplate(src.template, rest.length);
  if (!fb) spreads.splice(from, 1);
  else spreads[from] = touched({ ...src, template: fb.template, slots: pleines(rest) });
  return { ...album, spreads };
}

export type TriEntry = Discard & { manual?: boolean };

/**
 * What the sorting view lists right now: curation entries plus hand-removed
 * photos (in the thumbnail index but neither shown nor listed), minus
 * everything the album currently shows. Rescuing or undoing updates the
 * list with no bookkeeping.
 */
export function triEntries(
  album: Album,
  curation: Discard[],
  thumbSrcs: string[],
): TriEntry[] {
  const shown = new Set(
    album.spreads.flatMap((s) => s.slots.map((sl) => sl.src)),
  );
  const listed = new Set(curation.map((d) => d.src));
  const out: TriEntry[] = curation.filter((d) => !shown.has(d.src));
  for (const src of thumbSrcs) {
    if (!shown.has(src) && !listed.has(src)) {
      out.push({ src, reason: "retiree", focal: [0.5, 0.42], manual: true });
    }
  }
  return out;
}

/** The spread currently showing a photo, or -1. */
export function spreadOf(album: Album, src: string): number {
  return album.spreads.findIndex((s) => s.slots.some((sl) => sl.src === src));
}

/**
 * Bring a discarded photo back into the album. Tried around the anchor
 * spread (the one holding the photo that won over it, else wherever the
 * reader stands): first spread of the three that can grow takes it.
 * Returns the new album and where it landed, or null when all three are full.
 */
export function rescuePhoto(
  album: Album,
  slot: Slot,
  anchor: number,
): { album: Album; at: number } | null {
  // La page 1 ne reçoit aucune photo : depuis la première planche, la
  // recherche part de la suivante.
  const depuis = Math.max(anchor, 1);
  const candidates = [depuis, depuis + 1, depuis - 1];
  for (const at of candidates) {
    const spread = album.spreads[at];
    // Une page de texte, vide ou non, avalerait la photo : on passe à la voisine.
    if (!spread || at === 0 || estPageDeTexte(spread)) continue;
    const grown = grownWith(spread, slot);
    if (!grown) continue;
    return { album: withSpread(album, at, grown), at };
  }
  return null;
}

/**
 * Une édition pose-t-elle sur la page 1 une photo qu'elle n'avait pas ? La
 * première planche ne porte aucune photo : c'est la page juste derrière la
 * couverture. Une seule question pour tous les chemins — grandir la planche,
 * y glisser une photo, y déplacer une planche, supprimer celle qui la tenait
 * vide —, posée par `apply` sur l'avant et l'après. Ce qu'elle portait déjà
 * (un album composé avant cette règle) ne compte pas.
 */
export function photoEnPageUne(avant: Album, apres: Album): boolean {
  const deja = new Set((avant.spreads[0]?.slots ?? []).map((s) => s.src));
  return (apres.spreads[0]?.slots ?? []).some((s) => !deja.has(s.src));
}

/** Swap two photos of the same spread, focal points travelling with them. The
 *  frames stay: they belong to the place. */
export function swapPhotos(album: Album, at: number, a: number, b: number): Album {
  const spread = album.spreads[at];
  if (!spread || a === b || !spread.slots[a] || !spread.slots[b]) return album;
  const slots = spread.slots.slice();
  slots[a] = aLaPlaceDe(spread.slots[b], spread.slots[a]);
  slots[b] = aLaPlaceDe(spread.slots[a], spread.slots[b]);
  return withSpread(album, at, touched({ ...spread, slots }));
}

/** Set a slot's manual crop: focal point and zoom, both clamped. */
export function setSlotCrop(
  album: Album,
  at: number,
  slot: number,
  focal: [number, number],
  zoom: number,
): Album {
  const spread = album.spreads[at];
  const s = spread?.slots[slot];
  if (!s) return album;
  const clamp = (v: number, lo: number, hi: number) =>
    Math.min(Math.max(v, lo), hi);
  const z = clamp(zoom, ZOOM_MIN, ZOOM_MAX);
  const next: Slot = {
    ...s,
    focal: [clamp(focal[0], 0, 1), clamp(focal[1], 0, 1)],
    // The exact fill stays off the file, like serde's default skip.
    ...(z > 1 ? { zoom: z } : {}),
  };
  if (z === 1) delete next.zoom;
  if (
    next.focal[0] === s.focal[0] &&
    next.focal[1] === s.focal[1] &&
    (next.zoom ?? 1) === (s.zoom ?? 1)
  ) {
    return album;
  }
  const slots = spread.slots.slice();
  slots[slot] = next;
  return withSpread(album, at, touched({ ...spread, slots }));
}

/** Pose la place d'une photo sur sa page (`cadre.ts`), bornée ; `null`, ou un
 *  cadre qui est sa case, lui rend sa taille pleine. */
export function setSlotCadre(
  album: Album,
  at: number,
  slot: number,
  cadre: Cadre | null,
): Album {
  const spread = album.spreads[at];
  const s = spread?.slots[slot];
  if (!s) return album;
  const lieu = lieuxDe(spread, spreadGeometry(album))[slot];
  const suivant = lieu ? borner(cadre, lieu) : null;
  if (String(suivant ?? "") === String(s.cadre ?? "")) return album;
  const slots = spread.slots.slice();
  slots[slot] = avecCadreDePhoto(s, suivant);
  return withSpread(album, at, touched({ ...spread, slots }));
}

/** Assombrit le bas d'une photo sous un texte, ou lui rend son jour. */
export function setSlotVoile(album: Album, at: number, slot: number, voile: boolean): Album {
  const spread = album.spreads[at];
  const s = spread?.slots[slot];
  if (!s || Boolean(s.voile) === voile) return album;
  const slots = spread.slots.slice();
  slots[slot] = avecVoile(s, voile);
  return withSpread(album, at, touched({ ...spread, slots }));
}

const cleHabit = (h: Habit | null | undefined) =>
  h ? [h.angle ?? 0, h.bord_mm ?? 0, h.contour ?? ""].join() : "";

/** Pose l'habit d'une photo, borné ; `null` lui rend celui de sa disposition.
 *  Un habit qui ne change rien à sa case ne s'écrit pas. Son cadre ne bouge
 *  pas : redresser une photo lui rend la place qu'elle avait. */
export function setSlotHabit(album: Album, at: number, slot: number, habit: Habit | null): Album {
  const spread = album.spreads[at];
  const s = spread?.slots[slot];
  // Un contour inconnu ne se pose pas ; celui que le fichier porte se garde.
  const contour = habit?.contour;
  if (!s || (contour !== undefined && contour !== s.habit?.contour && !lireContour(contour)))
    return album;
  const droite = !geometrieCourante().templates[spread.template]?.carnet;
  const net = habit && bornerHabit(habit);
  const suivant = net && !(droite && Object.keys(net).length === 0) ? net : null;
  if (cleHabit(suivant) === cleHabit(s.habit)) return album;
  const slots = spread.slots.slice();
  slots[slot] = avecHabit(s, suivant);
  return withSpread(album, at, touched({ ...spread, slots }));
}

/** Ce qu'un réglage change à l'allure d'une photo ; `contour: null` rend le
 *  rectangle. */
export type Allure = { angle?: number; bord_mm?: number; contour?: Contour | null };

/** La place qu'avait une photo avant le carré que le rond lui a donné, sous sa
 *  source et ce carré exact : la moindre main dessus, et la clé ne répond plus.
 *  Le temps de la séance, page tuée par iOS comprise ; après, « Place
 *  d'origine » reste. */
const CLE_ROND = "habit.avant-le-rond";
const avantLeRond = new Map<string, Cadre | null>(relireRonds());
function relireRonds(): [string, Cadre | null][] {
  try {
    const lu = JSON.parse(globalThis.sessionStorage.getItem(CLE_ROND) ?? "[]");
    return Array.isArray(lu) ? lu.filter((x) => Array.isArray(x) && typeof x[0] === "string") : [];
  } catch {
    return [];
  }
}
function retenirRonds() {
  try {
    globalThis.sessionStorage.setItem(CLE_ROND, JSON.stringify([...avantLeRond]));
  } catch {
    // Sans stockage, la mémoire tient jusqu'à la fermeture.
  }
}
const cleDuRond = (s: Slot) => `${s.src}|${s.cadre}`;

/** Change l'allure d'une photo en gardant ce que `allure` ne nomme pas ; `null`
 *  lui rend celle de sa disposition. Le rond est rond : il prend un carré au
 *  milieu de la photo, et le rend en partant si personne n'y a touché. */
export function habillerPhoto(
  album: Album,
  at: number,
  cell: number,
  allure: Allure | null,
): Album {
  const spread = album.spreads[at];
  const slot = spread?.slots[cell];
  if (!slot) return album;
  const g = spreadGeometry(album);
  const porte = habitPorte(spread, cell, g);
  const { contour, ...reste } = allure ?? {};
  const habit = allure && {
    ...porte,
    ...reste,
    ...(contour === undefined ? {} : { contour: contour ?? undefined }),
  };
  // Ce que la disposition donne déjà ne s'écrit pas.
  if (habit && !slot.habit && cleHabit(bornerHabit(habit)) === cleHabit(porte)) return album;
  const suivant = setSlotHabit(album, at, cell, habit);
  const neuf = suivant.spreads[at].slots[cell];
  const rond = neuf.habit?.contour === "rond";
  if (rond === (slot.habit?.contour === "rond")) return suivant;
  if (!rond) {
    const avant = avantLeRond.get(cleDuRond(slot));
    return avant === undefined ? suivant : setSlotCadre(suivant, at, cell, avant);
  }
  const lieu = lieuxDe(suivant.spreads[at], g)[cell];
  if (!lieu) return suivant;
  const carre = setSlotCadre(suivant, at, cell, carreDe(slot.cadre, lieu, g));
  const pose = carre.spreads[at].slots[cell];
  if (String(pose.cadre) === String(slot.cadre)) avantLeRond.delete(cleDuRond(pose));
  else avantLeRond.set(cleDuRond(pose), slot.cadre ?? null);
  retenirRonds();
  return carre;
}

/**
 * Set one photo's adjustment, by source: the step ⌘Z undoes, one per slider
 * release. Values clamp to ±1; the identity leaves the table, so absence
 * keeps meaning « no adjustment » and the file stays diffable. Deliberately
 * not `touched()`: adjusting a photo is not editing a spread — it neither
 * shields anything from a recomposition nor counts as a hand in `--reprise`.
 */
export function setReglage(album: Album, src: string, reglage: Reglage): Album {
  const clamp = (v: number) =>
    Math.min(Math.max(v, -REGLAGE_BORNE), REGLAGE_BORNE);
  const next: Reglage = {
    expo: clamp(reglage.expo),
    contraste: clamp(reglage.contraste),
    nb: reglage.nb,
  };
  const avant = album.reglages?.[src];
  if (estIdentite(next)) {
    if (!avant) return album;
    const table = { ...album.reglages };
    delete table[src];
    if (Object.keys(table).length === 0) {
      const { reglages: _, ...sans } = album;
      return sans;
    }
    return { ...album, reglages: table };
  }
  if (
    avant &&
    avant.expo === next.expo &&
    avant.contraste === next.contraste &&
    avant.nb === next.nb
  ) {
    return album;
  }
  return { ...album, reglages: { ...album.reglages, [src]: next } };
}

/** Set or clear a photo's caption. */
export function setSlotCaption(
  album: Album,
  at: number,
  slot: number,
  caption: string,
): Album {
  const spread = album.spreads[at];
  const s = spread?.slots[slot];
  if (!s) return album;
  const trimmed = caption.trim();
  if ((s.caption ?? "") === trimmed) return album;
  const slots = spread.slots.slice();
  slots[slot] = { ...s, caption: trimmed || undefined };
  return withSpread(album, at, touched({ ...spread, slots }));
}

/** Ce qui sépare une légende de sa date : la date s'écrit sur la même
 *  ligne, la bande de légende n'en a qu'une. */
const POINT_MEDIAN = " · ";

/** La légende porte-t-elle déjà cette date, seule ou en suffixe ? */
export function estDatee(caption: string | undefined, date: string): boolean {
  const c = caption ?? "";
  return c === date || c.endsWith(POINT_MEDIAN + date);
}

/** La légende datée : la date seule si elle était vide, `· date` ajouté
 *  sinon, inchangée si elle la porte déjà. */
export function legendeDatee(caption: string | undefined, date: string): string {
  const c = caption ?? "";
  if (estDatee(c, date)) return c;
  return c ? c + POINT_MEDIAN + date : date;
}

/** La légende sans sa date : exactement le suffixe que `legendeDatee` a
 *  écrit, ou rien quand elle ne valait que la date. */
export function legendeDedatee(caption: string | undefined, date: string): string {
  const c = caption ?? "";
  if (c === date) return "";
  const suffixe = POINT_MEDIAN + date;
  return c.endsWith(suffixe) ? c.slice(0, -suffixe.length) : c;
}

/** Réécrit les légendes des planches visées (toutes par défaut) en un seul
 *  album, donc un seul pas d'annulation. Une planche n'est marquée que si
 *  une de ses légendes a changé, comme `setSlotCaption`. Rend l'album
 *  d'entrée tel quel quand rien ne change. */
function reecrireLegendes(
  album: Album,
  planches: number[] | undefined,
  reecrire: (s: Slot) => string,
): Album {
  const visees = new Set(planches ?? album.spreads.map((_, i) => i));
  let change = false;
  const spreads = album.spreads.map((spread, i) => {
    if (!visees.has(i)) return spread;
    let touche = false;
    const slots = spread.slots.map((s) => {
      const suivante = reecrire(s);
      if (suivante === (s.caption ?? "")) return s;
      touche = true;
      const { caption: _, ...sans } = s;
      return suivante ? { ...sans, caption: suivante } : sans;
    });
    if (!touche) return spread;
    change = true;
    return touched({ ...spread, slots });
  });
  return change ? { ...album, spreads } : album;
}

/**
 * Date les légendes des planches visées, toutes par défaut, avec les dates
 * fiables du moteur (`dates_fiables`, par src). Rend aussi les deux nombres
 * de la ligne de statut : les légendes qui portent leur date après coup, et
 * les photos visées qui n'ont pas de date fiable.
 */
export function daterLegendes(
  album: Album,
  dates: Record<string, string>,
  planches?: number[],
  autres: Record<string, string>[] = [],
): { album: Album; datees: number; sansDate: number } {
  let datees = 0;
  let sansDate = 0;
  const suivant = reecrireLegendes(album, planches, (s) => {
    const date = dates[s.src];
    if (!date) {
      sansDate++;
      return s.caption ?? "";
    }
    datees++;
    // Datée dans l'autre langue de l'interface : la date se remplace.
    return legendeDatee(sansAutreDate(s.caption, s.src, autres), date);
  });
  return { album: suivant, datees, sansDate };
}

/** La légende sans la date qu'une autre langue de l'interface y a écrite,
 *  ou telle quelle. `autres` : les dates fiables, par src, dans les autres
 *  langues ; les mots du livre suivent la langue du moment où ils sont
 *  écrits, et l'interface a pu changer depuis. */
function sansAutreDate(
  caption: string | undefined,
  src: string,
  autres: Record<string, string>[],
): string {
  for (const table of autres) {
    const date = table[src];
    if (date && estDatee(caption, date)) return legendeDedatee(caption, date);
  }
  return caption ?? "";
}

/** Retire des légendes visées la date que `daterLegendes` a écrite, et rien
 *  d'autre, dans la langue du moment ou dans une de celles d'`autres`. Rend
 *  le nombre de légendes qui l'ont perdue. */
export function dedaterLegendes(
  album: Album,
  dates: Record<string, string>,
  planches?: number[],
  autres: Record<string, string>[] = [],
): { album: Album; retirees: number } {
  let retirees = 0;
  const suivant = reecrireLegendes(album, planches, (s) => {
    for (const table of [dates, ...autres]) {
      const date = table[s.src];
      if (!date || !estDatee(s.caption, date)) continue;
      retirees++;
      return legendeDedatee(s.caption, date);
    }
    return s.caption ?? "";
  });
  return { album: suivant, retirees };
}

/** Rename (or clear) a spread's chapter caption, in place. */
export function setSpreadCaption(album: Album, at: number, caption: string): Album {
  const spread = album.spreads[at];
  if (!spread) return album;
  const trimmed = caption.trim();
  if ((spread.caption ?? "") === trimmed) return album;
  // Le bloc qui porte le titre en grand dit toujours le même nom.
  const titre = blocTitre(spread);
  const objets = spread.objets?.map((o, i) =>
    i === titre && o.type === "texte" ? { ...o, texte: trimmed } : o,
  );
  return withSpread(
    album,
    at,
    touched({ ...spread, caption: trimmed || undefined, ...(titre >= 0 ? { objets } : {}) }),
  );
}

/** Set the free text of a `texte` spread. */
export function setSpreadText(album: Album, at: number, text: string): Album {
  const spread = album.spreads[at];
  if (!spread) return album;
  if ((spread.text ?? "") === text) return album;
  return withSpread(album, at, touched({ ...spread, text }));
}

// ---- les objets libres ---------------------------------------------------
//
// Des mutations toutes pures, toutes un pas d'annulation. Ce qui décide
// qu'une boîte a le droit d'être là est dans `scene.ts` (le pli, la coupe) :
// la souris l'applique avant d'arriver ici, et le clavier et le collage,
// qui n'ont pas de geste, l'appellent d'ici. Aucune ne le refait : une
// seconde version du contrôle divergerait de la première.

/** La taille de corps d'un bloc neuf, et la part de la page qu'il occupe.
 *  Le corps du titre de couverture (`cover.rs::TITLE_PT_AT_210`), le plus
 *  gros que le livre emploie : un bloc se dessine à sa taille d'impression,
 *  et à 12 pt il se lisait à peine à l'écran. */
export const OBJET_TAILLE_PT = 26;
const OBJET_PART = 0.6;
/** Le décalage en cascade d'un bloc posé quand la planche en porte déjà. */
const OBJET_CASCADE_MM = 4;

/**
 * Poser un bloc de texte vide sur une planche.
 *
 * **Il naît dans la boîte de contenu de la page de gauche**, centré, à 60 % de
 * sa largeur : donc jamais à cheval sur le pli et jamais hors de la marge, par
 * construction. Chaque bloc suivant descend d'un cran vers la droite, comme
 * une fenêtre dupliquée, et le cran s'arrête au bord de la boîte plutôt que de
 * pousser le bloc dehors.
 *
 * La boîte arrive en repère moteur — origine en bas à gauche — parce que c'est
 * ce que `album.json` stocke ; l'appelant lui passe la boîte de contenu déjà
 * convertie, comme il le fait pour tout le reste.
 *
 * Il évite les cases photo quand l'appelant les donne (voir `naissance`), et
 * ne bouge pas d'un millimètre quand il n'en donne pas.
 */
export function addObjet(
  album: Album,
  at: number,
  /** Boîte de contenu de la page de gauche, repère moteur. */
  page: Rect,
  /** Les cases photo de la planche, repère moteur. Absente ou vide, la
   *  naissance est celle d'avant que ce paramètre existe, au millimètre. */
  photos?: Rect[],
  /** Le point du clic droit, repère moteur, quand le bloc naît du menu. */
  a?: { x: number; y: number },
): Album {
  const spread = album.spreads[at];
  if (!spread) return album;
  const objets = spread.objets ?? [];
  const objet: Objet = {
    ...naissance(
      page,
      page.w * OBJET_PART,
      (OBJET_TAILLE_PT / (72 / 25.4)) * 1.35 * 3,
      objets.length,
      photos,
      a,
    ),
    type: "texte",
    texte: "",
    taille_pt: OBJET_TAILLE_PT,
  };
  return withSpread(album, at, touched({ ...spread, objets: [...objets, objet] }));
}

/** La part de la largeur de page qu'un ornement neuf occupe. Un tiers : un
 *  filet à 20:1 naît long et fin, un fleuron à 1:1 naît à un tiers de page
 *  dans les deux sens. Ni plancher ni plafond de plus — la main retaille. */
export const ORNEMENT_PART = 1 / 3;

/**
 * Poser un ornement du pack sur une planche.
 *
 * **La boîte garde le rapport du dessin dès la naissance**, comme `tailler` le
 * garde ensuite : la boîte *est* l'encre d'un ornement, donc le pli et la coupe
 * mesurent exactement ce qui s'imprime, et la règle n'a pas d'exception, pas
 * même à la première image. Le rapport arrive en nombre plutôt qu'en dessin :
 * c'est tout ce dont la géométrie a besoin, et `edits.ts` n'a rien à apprendre
 * du pack.
 */
export function addOrnement(
  album: Album,
  at: number,
  page: Rect,
  pack: string,
  id: string,
  /** `ornement.ts::rapport`, largeur sur hauteur du `viewBox`. */
  rapport: number,
  photos?: Rect[],
  /** Le point du clic droit, repère moteur, quand l'ornement naît du menu. */
  a?: { x: number; y: number },
): Album {
  return addDessin(album, at, page, { type: "ornement", pack, id }, rapport, photos, a);
}

/** Poser un sticker d'un pack sur une planche : la naissance d'un ornement,
 *  au tiers de la page, hors des cases photo, la boîte au rapport du dessin.
 *  Il n'a pas de couleur : il garde les siennes. */
export function addSticker(
  album: Album,
  at: number,
  page: Rect,
  pack: string,
  id: string,
  /** `sticker.ts::rapport`, largeur sur hauteur du `viewBox`. */
  rapport: number,
  photos?: Rect[],
  a?: { x: number; y: number },
): Album {
  return addDessin(album, at, page, { type: "sticker", pack, id }, rapport, photos, a);
}

/** La naissance commune des deux objets-dessins : un seul code, donc une seule
 *  règle de pose. */
function addDessin(
  album: Album,
  at: number,
  page: Rect,
  contenu: { type: "ornement" | "sticker"; pack: string; id: string },
  rapport: number,
  photos?: Rect[],
  a?: { x: number; y: number },
): Album {
  const spread = album.spreads[at];
  if (!spread) return album;
  const objets = spread.objets ?? [];
  // Le tiers commande, sauf quand la hauteur qui en découle sortirait de la
  // page : alors c'est la hauteur qui commande et la largeur suit.
  let w = page.w * ORNEMENT_PART;
  let h = w / rapport;
  if (h > page.h) {
    h = page.h;
    w = h * rapport;
  }
  const objet: Objet = {
    ...naissance(page, w, h, objets.length, photos, a),
    ...contenu,
  };
  return withSpread(album, at, touched({ ...spread, objets: [...objets, objet] }));
}

/** Le côté de la grille des positions candidates. C'est une aide à la pose et
 *  pas une mise en page : pas de plus grand rectangle vide, une grille qu'on
 *  peut rejouer de tête. */
const NAISSANCE_GRILLE = 24;

/**
 * Où une boîte neuve se pose : à sa place d'hier, ou à la position libre la
 * plus proche de celle-là quand elle y recouvrirait une photo.
 *
 * **Aucune position libre : c'est la place d'hier qui sert**, et on pose quand
 * même. Refuser serait un cul-de-sac, et l'appelant a la ligne de statut pour
 * le dire.
 */
function naissance(
  page: Rect,
  w: number,
  h: number,
  rang: number,
  photos?: Rect[],
  /** Où la main a cliqué, repère moteur : le coin haut gauche de la boîte
   *  s'y pose, ramené dans la page quand il en sortirait. Absent, la
   *  naissance d'aujourd'hui, en cascade au centre. */
  a?: { x: number; y: number },
): Rect {
  const cran = rang * OBJET_CASCADE_MM;
  const depart: Rect = a
    ? {
        x: Math.max(page.x, Math.min(a.x, page.x + page.w - w)),
        y: Math.max(page.y, Math.min(a.y - h, page.y + page.h - h)),
        w,
        h,
      }
    : {
        x: Math.min(page.x + (page.w - w) / 2 + cran, page.x + page.w - w),
        y: Math.max(page.y + (page.h - h) / 2 - cran, page.y),
        w,
        h,
      };
  // Un objet neuf n'est jamais tourné, et une case ne l'est jamais : les deux
  // angles valent zéro, et `recouvre` rend alors ce qu'un chevauchement droit
  // rendrait, au bit. C'est la scène qui répond, comme pour le pli et la marge.
  return horsDesPhotos(depart, 0, page, photos);
}

/**
 * La position libre la plus proche de `depart`, cherchée sur une grille dans
 * la boîte de page. Sans photo ou déjà libre, `depart` tel quel ; sans place
 * libre, `depart` aussi. La naissance et le collage passent par ici.
 */
function horsDesPhotos(
  depart: Rect,
  angle: number,
  page: Rect,
  photos?: Rect[],
): Rect {
  if (!photos?.length) return depart;
  const { w, h } = depart;
  // Les boîtes sont en repère moteur et `recouvre` tourne dans celui de
  // l'écran : l'angle moteur y entre nié, sinon un bloc de +30° est jugé
  // comme un bloc de -30° (docs/mcp-v2-notes.md, écart 15).
  const libre = (r: Rect) => !photos.some((p) => recouvre(r, -angle, p, 0));
  if (libre(depart)) return depart;
  const jeu = { x: Math.max(0, page.w - w), y: Math.max(0, page.h - h) };
  const candidats: Rect[] = [];
  for (let i = 0; i < NAISSANCE_GRILLE; i += 1) {
    for (let j = 0; j < NAISSANCE_GRILLE; j += 1) {
      const t = i / (NAISSANCE_GRILLE - 1);
      const u = j / (NAISSANCE_GRILLE - 1);
      candidats.push({ x: page.x + jeu.x * t, y: page.y + jeu.y * u, w, h });
    }
  }
  const loin = (r: Rect) => (r.x - depart.x) ** 2 + (r.y - depart.y) ** 2;
  candidats.sort((a, b) => loin(a) - loin(b));
  return candidats.find(libre) ?? depart;
}

/**
 * Ce qu'une pose doit éviter et où elle doit tenir, en repère moteur : les
 * cases photo de la planche, et la boîte de contenu d'une de ses pages. Une
 * planche sans photo n'en a aucune à éviter, et il faut le dire : `casesDe`
 * rend toujours au moins une case, donc une page de garde repousserait un
 * objet loin d'une photo qui n'existe pas.
 */
export function gardesDePose(album: Album, spread: Spread, droite: boolean) {
  const g = spreadGeometry(album);
  const page = retournerBoite(boiteDePage(droite, g), g);
  const photos = spread.slots.length
    ? emprisesDe(spread, g).map((r) => retournerBoite(r, g))
    : [];
  return { g, page, photos };
}

/** Le décalage d'une copie posée sur la planche de son original : vers le
 *  bas à droite à l'écran, comme la cascade de la naissance. */
const COPIE_DECALAGE_MM = OBJET_CASCADE_MM;

/** Poser un objet au-dessus de tout, retenu au pli du côté où il se tenait
 *  avant de bouger. */
function empiler(
  album: Album,
  at: number,
  objet: Objet,
  cote: Cote,
  g: SpreadGeometry,
): Album {
  const spread = album.spreads[at];
  if (!spread) return album;
  const tenu = retenirAuPli(objet, objet.angle ?? 0, g, cote);
  const pose: Objet = { ...objet, x: tenu.x };
  return withSpread(
    album,
    at,
    touched({ ...spread, objets: [...(spread.objets ?? []), pose] }),
  );
}

/**
 * Coller un objet reçu du presse-papier sur une planche.
 *
 * **Sur sa propre planche il est décalé de 4 mm**, pour qu'on voie la copie
 * au lieu de la croire perdue sous l'original ; ailleurs il garde sa place.
 * Puis il passe par les gardes de la naissance : hors des photos quand la
 * page a de la place, et retenu au pli du côté où il se tenait. Le pli, la
 * coupe et la marge se jugent dans le repère du fichier sans retournement :
 * `retenirAuPli` et `coteDe` ne lisent que des x, que le retournement ne
 * touche pas.
 */
export function pasteObjet(
  album: Album,
  at: number,
  colle: ObjetColle,
  /** Les cases photo de la planche, repère moteur. */
  cases: Rect[],
  /** La boîte de contenu de la page où l'objet se tient, repère moteur. */
  boitePage: Rect,
  g: SpreadGeometry,
): Album {
  if (!album.spreads[at]) return album;
  const { de, ...reste } = colle;
  const objet = reste as Objet;
  const decale = de === at ? decaler(objet) : sansTitre(objet);
  const libre = horsDesPhotos(decale, decale.angle ?? 0, boitePage, cases);
  return empiler(album, at, { ...decale, x: libre.x, y: libre.y }, coteDe(objet, g), g);
}

/** Dupliquer un objet sur sa planche : la copie décalée de 4 mm, au-dessus de
 *  tout, retenue au pli. Elle ne fuit pas les photos : un bloc posé sur une
 *  photo exprès se duplique à côté de lui, pas à l'autre bout de la page. */
export function duplicateObjet(
  album: Album,
  at: number,
  index: number,
  g: SpreadGeometry,
): Album {
  const objet = album.spreads[at]?.objets?.[index];
  if (!objet) return album;
  return empiler(album, at, decaler(objet), coteDe(objet, g), g);
}

function decaler(objet: Objet): Objet {
  return {
    ...sansTitre(objet),
    x: objet.x + COPIE_DECALAGE_MM,
    y: objet.y - COPIE_DECALAGE_MM,
  };
}

/**
 * Pousser un objet au clavier, en millimètres du repère du fichier (y vers
 * le haut). Le pli bute comme à la souris, du côté où l'objet se tenait avant
 * l'appui ; la marge, elle, ne fait qu'avertir, et c'est l'appelant qui le
 * dit. Au butoir, rien ne bouge et l'album rendu est le même : un appui qui
 * ne déplace rien n'est pas un pas d'annulation.
 */
export function nudgeObjet(
  album: Album,
  at: number,
  index: number,
  dx: number,
  dy: number,
  g: SpreadGeometry,
): Album {
  const objet = album.spreads[at]?.objets?.[index];
  if (!objet) return album;
  const bouge = { ...objet, x: objet.x + dx, y: objet.y + dy };
  const tenu = retenirAuPli(bouge, objet.angle ?? 0, g, coteDe(objet, g));
  if (tenu.x === objet.x && bouge.y === objet.y) return album;
  return setObjet(album, at, index, { ...bouge, x: tenu.x });
}

/** La page où une carte se pose (vrai : la droite) : une page sans photo, la
 *  droite d'abord, là où la composition met « Destinations » ; sinon celle des
 *  autres ajouts. */
export function pageDeCarte(album: Album, at: number, reliure: Parameters<typeof pageDePose>[1]): boolean {
  const libre = [true, false].find((droite) => {
    if (pageDePose(at, reliure, droite) === null) return false;
    const { page, photos } = gardesDePose(album, album.spreads[at], droite);
    return !photos.some((p) => recouvre(page, 0, p, 0));
  });
  return libre ?? pageDePose(at, reliure) ?? true;
}

/**
 * Poser la carte des photos de l'album sur une page (C-s4). **Elle prend la
 * page entière** : la plus grande boîte au rapport du dessin qui tient dans
 * `page` (la boîte de contenu de la page visée), centrée, comme la page
 * « Destinations » de la composition. Le rapport arrive en nombre : le dessin
 * dépend des photos sur le disque, que le moteur lit (`carteInfos`). Miroir de
 * `edition::add_carte`.
 */
export function addCarte(album: Album, at: number, page: Rect, rapport: number): Album {
  const spread = album.spreads[at];
  if (!spread || !(Number.isFinite(rapport) && rapport > 0)) return album;
  const w = Math.min(page.w, page.h * rapport);
  const h = w / rapport;
  const objet: Objet = {
    x: page.x + (page.w - w) / 2,
    y: page.y + (page.h - h) / 2,
    w,
    h,
    type: "carte",
    source: "photos",
  };
  return withSpread(album, at, touched({ ...spread, objets: [...(spread.objets ?? []), objet] }));
}

/** Les réglages qu'un geste écrit (C-s4) : sans leurs défauts, sans lieu qui
 *  n'a aucun réglage, sans texte fait de blancs ; un lieu ajouté est unique, et
 *  ce qui le nommait (réglages, ordre) part avec lui. Miroir de
 *  `carte::ReglagesCarte::normalise`. */
export function normaliserReglages(r: ReglagesCarte | undefined): ReglagesCarte {
  const o = vueSerde(r);
  const blanc = (s: string | undefined) => s != null && s.trim() === "";
  if (blanc(o.titre)) delete o.titre;
  if (blanc(o.sous_titre)) delete o.sous_titre;
  const vus = new Set<string>();
  o.ajoutes = o.ajoutes?.filter((a) => a.id.startsWith(PREFIXE_AJOUT) && !vus.has(a.id) && vus.add(a.id));
  if (!o.ajoutes?.length) delete o.ajoutes;
  const existe = (id: string) => !id.startsWith(PREFIXE_AJOUT) || vus.has(id);
  o.ordre = [...new Set(o.ordre)].filter(existe);
  if (!o.ordre.length) delete o.ordre;
  if (o.lieux) {
    for (const id of Object.keys(o.lieux)) {
      const l = o.lieux[id];
      if (blanc(l.nom)) delete l.nom;
      if (blanc(l.note)) delete l.note;
      if (!existe(id) || !Object.keys(l).length) delete o.lieux[id];
    }
    if (!Object.keys(o.lieux).length) delete o.lieux;
  }
  return o;
}

/** Un lieu de plus (K1), sous le premier numéro libre au-delà des siens. Miroir
 *  de `carte::ReglagesCarte::ajouter`. */
export function ajouterLieu(
  r: ReglagesCarte,
  nom: string,
  p: Position,
): { id: string; reglages: Partial<ReglagesCarte> } {
  const numeros = (r.ajoutes ?? []).map((a) => /^ajout:(\d{1,9})$/.exec(a.id)).map((m) => (m ? Number(m[1]) : 0));
  const id = `${PREFIXE_AJOUT}${Math.max(0, ...numeros) + 1}`;
  return { id, reglages: { ajoutes: [...(r.ajoutes ?? []), { id, nom: nom.trim(), lat: p.lat, lon: p.lon }] } };
}

/** Ce qu'un geste change d'un lieu ; une clé à `undefined` rend celle de la carte. */
export function reglerLieu(r: ReglagesCarte, id: string, l: ReglageLieu): Partial<ReglagesCarte> {
  return { lieux: { ...r.lieux, [id]: { ...r.lieux?.[id], ...l } } };
}

/** L'ordre où `id` a passé son voisin, avant (`pas` = -1) ou après (1) ; le même
 *  en butée. */
export function ordreDeplace(ids: string[], id: string, pas: -1 | 1): string[] {
  const i = ids.indexOf(id);
  const j = i + pas;
  if (i < 0 || j < 0 || j >= ids.length) return ids;
  const suite = [...ids];
  [suite[i], suite[j]] = [suite[j], suite[i]];
  return suite;
}

const memeJson = (a: unknown, b: unknown): boolean => {
  const trie = (v: unknown): unknown =>
    Array.isArray(v)
      ? v.map(trie)
      : v && typeof v === "object"
        ? Object.fromEntries(
            Object.keys(v as object)
              .sort()
              .map((k) => [k, trie((v as Record<string, unknown>)[k])]),
          )
        : v;
  return JSON.stringify(trie(a)) === JSON.stringify(trie(b));
};

/**
 * Une boîte qui vient de changer de forme, ramenée dans la boîte de contenu de
 * sa page, ou dans la place qu'elle prenait déjà au-delà (`avant` : une carte
 * tirée à la main dans la marge y reste). Trop grande, elle rétrécit autour de
 * son centre ; puis elle se translate. Tournée, c'est son emprise qui compte.
 * Miroir d'`edition::tenir_dans_sa_page`.
 */
function tenirDansSaPage(r: Rect, avant: Rect, angle: number, page: Rect): Rect {
  const a = emprise(avant, angle, 0);
  const x0 = Math.min(page.x, a.x);
  const y0 = Math.min(page.y, a.y);
  const x1 = Math.max(page.x + page.w, a.x + a.w);
  const y1 = Math.max(page.y + page.h, a.y + a.h);
  let { x, y, w, h } = r;
  let e = emprise({ x, y, w, h }, angle, 0);
  const k = Math.min(1, (x1 - x0) / e.w, (y1 - y0) / e.h);
  if (k < 1) {
    x += (w * (1 - k)) / 2;
    y += (h * (1 - k)) / 2;
    w *= k;
    h *= k;
    e = emprise({ x, y, w, h }, angle, 0);
  }
  if (e.x + e.w > x1) x -= e.x + e.w - x1;
  else if (e.x < x0) x += x0 - e.x;
  if (e.y + e.h > y1) y -= e.y + e.h - y1;
  else if (e.y < y0) y += y0 - e.y;
  return { x, y, w, h };
}

/** La surface d'une carte avant que sa page ne la fasse rétrécir : masquer un
 *  lieu puis le réafficher lui rend sa taille. Mémoire de la séance, jamais
 *  écrite dans l'album ; elle tient à l'objet, donc un déplacement ou un
 *  redimensionnement à la main, qui en fait un autre, l'oublie. */
const surfaceVoulue = new WeakMap<Objet, number>();

/**
 * Les réglages d'une carte (C-s4), normalisés. Quand le dessin change de forme
 * (un lieu masqué déplace le cadrage automatique), `rapport` est le nouveau :
 * la boîte le prend **autour du même centre et à la même surface**, puis rentre
 * dans sa page si elle en sort ({@link tenirDansSaPage}) : elle ne traverse
 * jamais le pli. Les mêmes réglages et le même rapport : l'album est rendu tel
 * quel. Miroir de `edition::set_carte`.
 */
export function setCarte(
  album: Album,
  at: number,
  index: number,
  reglages: ReglagesCarte,
  rapport?: number,
): Album {
  const spread = album.spreads[at];
  const o = spread?.objets?.[index];
  if (!spread || !o || o.type !== "carte") return album;
  if (rapport !== undefined && !(Number.isFinite(rapport) && rapport > 0)) return album;
  const net = normaliserReglages(reglages);
  const { reglages: _avant, ...sans } = o;
  void _avant;
  const suite: Objet = { ...sans, ...(Object.keys(net).length ? { reglages: net } : {}) } as Objet;
  const voulue = surfaceVoulue.get(o);
  if (voulue !== undefined) surfaceVoulue.set(suite, voulue);
  if (rapport !== undefined && Math.abs(o.w / o.h - rapport) > 1e-9) {
    const aire = voulue ?? o.w * o.h;
    const cx = o.x + o.w / 2;
    const cy = o.y + o.h / 2;
    suite.w = Math.sqrt(aire * rapport);
    suite.h = Math.sqrt(aire / rapport);
    suite.x = cx - suite.w / 2;
    suite.y = cy - suite.h / 2;
    const { page } = gardesDePose(album, spread, coteDe(o, spreadGeometry(album)) === 1);
    Object.assign(suite, tenirDansSaPage(suite, o, o.angle ?? 0, page));
    surfaceVoulue.set(suite, aire);
  }
  const memeBoite = suite.x === o.x && suite.y === o.y && suite.w === o.w && suite.h === o.h;
  if (memeBoite && memeJson(vueSerde(o.reglages), net)) return album;
  const objets = spread.objets!.slice();
  objets[index] = suite;
  return withSpread(album, at, touched({ ...spread, objets }));
}

/** Où est cette carte : sur la planche `at` d'abord ; ailleurs, si la planche
 *  a bougé entre-temps. */
export function placeDeCarte(album: Album, at: number, carte: Objet): { at: number; index: number } | null {
  for (const s of [at, ...album.spreads.keys()]) {
    const index = album.spreads[s]?.objets?.indexOf(carte) ?? -1;
    if (index >= 0) return { at: s, index };
  }
  return null;
}

/** Les réglages d'une carte **retrouvée par elle-même** : le moteur a répondu
 *  entre-temps, et son rang sur la planche a pu changer. Retirée depuis, rien
 *  ne bouge. */
export function setCarteDe(
  album: Album,
  at: number,
  carte: Objet,
  reglages: ReglagesCarte,
  rapport?: number,
): Album {
  const place = placeDeCarte(album, at, carte);
  return place ? setCarte(album, place.at, place.index, reglages, rapport) : album;
}

/** Remplacer un objet libre, boîte et angle compris. Le seul chemin par lequel
 *  un geste atterrit : glisser, redimensionner et tourner rendent tous une
 *  boîte, et c'est celle-là qu'on écrit. */
export function setObjet(
  album: Album,
  at: number,
  index: number,
  objet: Objet,
): Album {
  const spread = album.spreads[at];
  const objets = spread?.objets;
  if (!spread || !objets || !objets[index]) return album;
  if (objet.type !== "texte" || !objet.chapitre) {
    const suite = objets.slice();
    suite[index] = objet;
    return withSpread(album, at, touched({ ...spread, objets: suite }));
  }
  // Un bloc titre emporte le nom du chapitre, et une planche n'en a qu'un. Un
  // bloc encore vide qui prend le rôle prend le nom que la planche porte déjà.
  const nom = nomDeChapitre(objet.texte);
  const repris = !nom && blocTitre(spread) !== index ? spread.caption : undefined;
  const suite = objets.map(sansTitre);
  suite[index] = repris ? { ...objet, texte: repris } : objet;
  return withSpread(album, at, touched({ ...spread, caption: nom ?? repris, objets: suite }));
}

/** Le texte d'un bloc titre lu comme un nom de chapitre, sur une ligne. Vide,
 *  il n'y a pas de chapitre. */
function nomDeChapitre(texte: string): string | undefined {
  return texte.split(/\s+/).filter(Boolean).join(" ") || undefined;
}

/** Une copie n'est jamais le titre du chapitre : une planche n'en a qu'un. */
function sansTitre(objet: Objet): Objet {
  if (objet.type !== "texte" || !objet.chapitre) return objet;
  const { chapitre: _, ...sans } = objet;
  return sans;
}

/** Le texte d'un bloc. Vide est une valeur : un bloc sans texte reste un objet
 *  qu'on peut déplacer et dans lequel on reviendra taper — l'effacer serait
 *  supprimer sous la main de quelqu'un qui vient d'effacer sa phrase. */
export function setObjetTexte(
  album: Album,
  at: number,
  index: number,
  texte: string,
): Album {
  const objet = album.spreads[at]?.objets?.[index];
  // Un ornement n'a pas de texte, et lui en poser un est un défaut d'appelant,
  // pas une saisie : l'éditeur n'ouvre son champ que sur un bloc.
  if (!objet || objet.type !== "texte" || objet.texte === texte) return album;
  return setObjet(album, at, index, { ...objet, texte });
}

/** Retirer un objet libre. Les objets qui le suivaient remontent d'un rang,
 *  donc d'une profondeur : leur ordre est leur profondeur, et rien d'autre ne
 *  la porte. */
export function removeObjet(album: Album, at: number, index: number): Album {
  const spread = album.spreads[at];
  const objets = spread?.objets;
  if (!spread || !objets || !objets[index]) return album;
  const suite = objets.filter((_, i) => i !== index);
  return withSpread(
    album,
    at,
    touched({ ...spread, objets: suite.length ? suite : undefined }),
  );
}

/** Toggle the padlock. Locking is not an edit: the badge stays honest. */
export function toggleLock(album: Album, at: number): Album {
  const spread = album.spreads[at];
  if (!spread) return album;
  return withSpread(album, at, { ...spread, locked: !spread.locked });
}

/**
 * Put a drawer photo into a case. The photo already there leaves the album
 * and reappears in the drawer: nothing is ever lost, only displaced.
 */
export function placePhoto(
  album: Album,
  at: number,
  slot: number,
  photo: Slot,
): Album {
  const spread = album.spreads[at];
  if (!spread || !spread.slots[slot]) return album;
  if (spread.slots.some((s, i) => i !== slot && s.src === photo.src)) {
    return album; // already on this spread: a duplicate pair is a defect
  }
  const slots = spread.slots.slice();
  // À la taille que la place avait.
  slots[slot] = aLaPlaceDe(photo, spread.slots[slot]);
  return withSpread(album, at, touched({ ...spread, slots }));
}

/**
 * Poser une photo dans une case vide (« Remplir les cases vides », 1.2-a).
 * Deux sortes de case vide et pas une de plus, celles du moteur
 * (`reserve::cases_vides`) : la case `cellule` d'un gabarit qui n'a que
 * `cellule` photos, remplie au bout sans toucher au gabarit ; et la planche
 * vide, qui prend le `gabarit` que le moteur a choisi pour la forme de la
 * photo. Une planche figée, une page de texte, une planche vide qui porte un
 * objet ou une case déjà prise rendent l'album tel quel : la pose a été
 * calculée sur un album qui a bougé depuis.
 */
export function poserDansCase(
  album: Album,
  at: number,
  cellule: number,
  photo: Slot,
  gabarit?: string,
): Album {
  const spread = album.spreads[at];
  if (!spread || spread.locked || (spread.text ?? "") !== "") return album;
  if (gabarit !== undefined) {
    const vide =
      spread.template === "vide" && spread.slots.length === 0 && !spread.objets?.length;
    if (!vide || cellule !== 0 || templateCapacity(gabarit) < 1) return album;
    return withSpread(album, at, touched({ ...spread, template: gabarit, slots: pleines([photo]) }));
  }
  if (spread.template === "vide") return album;
  if (cellule !== spread.slots.length || cellule >= templateCapacity(spread.template)) {
    return album;
  }
  return withSpread(album, at, touched({ ...spread, slots: [...spread.slots, ...pleines([photo])] }));
}

/** Move a whole spread to another position. */
export function moveSpread(album: Album, from: number, to: number): Album {
  if (
    from === to ||
    !album.spreads[from] ||
    to < 0 ||
    to >= album.spreads.length
  ) {
    return album;
  }
  const spreads = album.spreads.slice();
  const [spread] = spreads.splice(from, 1);
  spreads.splice(to, 0, touched(spread));
  return { ...album, spreads };
}

/** Duplicate a spread, right after itself. The copy stays in the same chapter:
 *  it carries neither its name nor the title role, only the words. */
export function duplicateSpread(album: Album, at: number): Album {
  const spread = album.spreads[at];
  if (!spread) return album;
  const spreads = album.spreads.slice();
  // Des objets à elle : un réglage de carte retrouve la sienne par identité.
  const objets = spread.objets ? { objets: spread.objets.map((o) => ({ ...sansTitre(o) })) } : {};
  const { caption: _, ...copie } = spread;
  spreads.splice(at + 1, 0, touched({ ...copie, ...objets, locked: false }));
  return { ...album, spreads };
}

/** Insert a photo-less spread (breathing page or free text) after `at`. */
export function insertSpread(
  album: Album,
  at: number,
  kind: "vide" | "texte",
): Album {
  const spreads = album.spreads.slice();
  const spread: Spread = {
    template: kind,
    slots: [],
    edited: true,
    ...(kind === "texte" ? { text: "" } : {}),
  };
  spreads.splice(at + 1, 0, spread);
  return { ...album, spreads };
}

/** Remove a whole spread. Undo brings it back, photos and all. */
export function removeSpread(album: Album, at: number): Album {
  if (!album.spreads[at]) return album;
  return withSpread(album, at, null);
}

/** Replace the album's cover. */
export function setCover(album: Album, cover: Cover): Album {
  return avecTitreDuLivre({ ...album, cover });
}

/**
 * La couleur du fond de la couverture et du dos (A4), un pas d'annulation
 * comme une retouche. `null` est le blanc papier, c'est-à-dire l'absence :
 * le champ quitte la couverture, et `album.json` redevient celui d'avant.
 * La même couleur, ou une chaîne hors `#rrggbb`, ne pose aucun pas.
 * Un album sans couverture en reçoit une, au titre de l'album, comme
 * l'éditeur de couverture la sème.
 */
export function setFond(album: Album, fond: string | null): Album {
  if (fond !== null && !couleurValide(fond)) return album;
  const f = fond?.toLowerCase() ?? null;
  const cover: Cover = album.cover ?? { title: album.title };
  if ((cover.fond?.toLowerCase() ?? null) === f) return album;
  const { fond: _ancien, ...reste } = cover;
  return { ...album, cover: f === null ? reste : { ...reste, fond: f } };
}

/** Quelle page d'une planche : l'une des deux, ou les deux d'un seul geste. */
export type CoteDuFond = "gauche" | "droite" | "les-deux";

/**
 * Pose, ou retire, le fond d'une page (F-s1) : `gauche`, `droite`, ou
 * `les-deux`, qui pose les deux champs d'un seul pas — il n'existe aucune
 * valeur « planche entière » dans `album.json`. `null` est le blanc papier,
 * c'est-à-dire l'absence : le champ quitte la planche, et `album.json`
 * redevient celui d'avant. Comme `setFond`, la couleur se range en minuscules ;
 * la même couleur, une chaîne hors `#rrggbb` ou une planche qui n'existe pas
 * ne posent aucun pas.
 *
 * Un fond est un geste de la main : la planche est marquée, et la
 * recomposition ne la reconstruit pas.
 */
export function setFondDePage(
  album: Album,
  at: number,
  cote: CoteDuFond,
  couleur: string | null,
): Album {
  const spread = album.spreads[at];
  if (!spread) return album;
  if (couleur !== null && !couleurValide(couleur)) return album;
  const f = couleur?.toLowerCase() ?? null;
  const champs: ("fond_gauche" | "fond_droite")[] =
    cote === "gauche"
      ? ["fond_gauche"]
      : cote === "droite"
        ? ["fond_droite"]
        : ["fond_gauche", "fond_droite"];
  if (champs.every((c) => (spread[c]?.toLowerCase() ?? null) === f)) return album;
  const suivant: Spread = { ...spread };
  for (const c of champs) {
    if (f === null) delete suivant[c];
    else suivant[c] = f;
  }
  return withSpread(album, at, touched(suivant));
}

/**
 * Pose, ou retire, le même fond sur les deux pages de chaque planche de
 * l'album (F-s2), d'un seul pas d'annulation : la couverture n'en fait pas
 * partie, elle a son propre fond (`setFond`). Une planche qui l'a déjà telle
 * quelle garde sa référence ; si aucune ne change, l'album revient tel quel
 * et ne pose aucun pas. Les planches touchées sont marquées, comme par
 * `setFondDePage`, dont c'est la boucle.
 */
export function setFondDeToutesLesPages(album: Album, couleur: string | null): Album {
  if (couleur !== null && !couleurValide(couleur)) return album;
  let suivant = album;
  for (let i = 0; i < album.spreads.length; i++) {
    suivant = setFondDePage(suivant, i, "les-deux", couleur);
  }
  return suivant;
}

/**
 * Rename the album. The cover follows when it was never given a title of its
 * own: an untitled cover prints the album's name, and letting the two drift
 * apart at the first rename would be the surprise, not the convenience.
 */
export function renameAlbum(album: Album, title: string): Album {
  const t = title.trim();
  if (t === "" || t === album.title) return album;
  const suivait = !album.cover || album.cover.title.trim() === album.title;
  return avecTitreDuLivre({
    ...album,
    title: t,
    cover: album.cover && suivait ? { ...album.cover, title: t } : album.cover,
  });
}

/**
 * Put the book's title back on the half-title's first line. Called wherever
 * that title can change, a rename or a cover edit: a page left on the old
 * name would be found at the printer's. Only that line moves, the dates and
 * the towns underneath are what the composition measured.
 */
function avecTitreDuLivre(album: Album): Album {
  const titre = titreDuLivre(album);
  return {
    ...album,
    spreads: album.spreads.map((s) => {
      if (s.template !== GARDE_TEMPLATE) return s;
      const lignes = (s.text ?? "").split("\n");
      if (lignes[0] === titre) return s;
      lignes[0] = titre;
      return { ...s, text: lignes.join("\n") };
    }),
  };
}

/**
 * Add or drop the colophon page. It lives at the end of the book and nowhere
 * else: a page that says what the object is says it last. Passing null takes
 * it away, which is the one click the Envoi screen offers.
 */
export function setColophon(album: Album, spread: Spread | null): Album {
  const sans = album.spreads.filter((s) => s.template !== COLOPHON_TEMPLATE);
  const spreads = spread ? [...sans, spread] : sans;
  if (spreads.length === album.spreads.length && !spread) return album;
  return { ...album, spreads };
}

/** The album prints its colophon page. */
export function hasColophon(album: Album): boolean {
  return album.spreads.some((s) => s.template === COLOPHON_TEMPLATE);
}

/**
 * Add or drop the half-title. It opens the book and nowhere else: a page
 * that says what the book is says it first. Passing null takes it away,
 * which is the one click the Envoi screen offers.
 */
export function setGarde(album: Album, spread: Spread | null): Album {
  const sans = album.spreads.filter((s) => s.template !== GARDE_TEMPLATE);
  const spreads = spread ? [spread, ...sans] : sans;
  if (spreads.length === album.spreads.length && !spread) return album;
  return { ...album, spreads };
}

/** The album prints its half-title. */
export function hasGarde(album: Album): boolean {
  return album.spreads.some((s) => s.template === GARDE_TEMPLATE);
}

/**
 * Give a spread back the version the composer proposed, badge and lock
 * included. The lock had a way in and no way out; this is the way out.
 * The origin spread comes from `album.origin.json` through the bridge, which
 * is the only file that still holds it: everything else has been edited.
 */
export function restoreSpread(album: Album, at: number, origin: Spread): Album {
  if (!album.spreads[at]) return album;
  return withSpread(album, at, { ...origin, edited: false, locked: false });
}

/** Templates the spread can switch to right now, current one included.
 *  Photo-less templates (capacity 0) never enter the picker. */
export function templateChoices(spread: Spread): [string, number][] {
  return templateChoicesTriees().filter(
    ([t, cap]) =>
      (cap > 0 && cap <= spread.slots.length) || t === spread.template,
  );
}

// The picker lists plain families and their versos, largest first. Read at
// call time: the catalogue lives in the dump, which loads with the album.
function templateChoicesTriees(): [string, number][] {
  return [...templates()].sort(
    (x, y) => y[1] - x[1] || x[0].localeCompare(y[0]),
  );
}

/** Les légendes de tout le livre : leur corps et leur face. `null` rend la clé
 *  absente, donc le livre d'avant à l'octet ; ce qui ne change rien rend
 *  l'album tel quel. */
export function setStyleLegendes(
  album: Album,
  style: { taille?: TailleLegendes | null; police?: Police | null },
): Album {
  const apres = { ...album };
  if (style.taille !== undefined) {
    if (style.taille) apres.taille_legendes = style.taille;
    else delete apres.taille_legendes;
  }
  if (style.police !== undefined) {
    if (style.police) apres.police_legendes = style.police;
    else delete apres.police_legendes;
  }
  return apres.taille_legendes === album.taille_legendes &&
    apres.police_legendes?.fichier === album.police_legendes?.fichier
    ? album
    : apres;
}
