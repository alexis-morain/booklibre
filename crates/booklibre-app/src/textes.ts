/**
 * Les textes du livre sur iPhone, sans écran : où chacun s'imprime, ce qui y
 * tient, et la frappe qu'une page tuée par iOS doit retrouver.
 *
 * Rien n'est compté en signes : la place est celle que le moteur donne au
 * texte, mesurée dans la face qui l'imprimera. Écrire passe par `edits.ts`,
 * comme sur l'ordinateur.
 */
import type { Album, Cover, Rect, SpreadGeometry } from "./album";
import { casesDe } from "./cadre";
import {
  cotesLegendes,
  captionAnchor,
  captionPose,
  CAPTION_SIZE_MM,
  carnetsFor,
  COLOPHON_TEMPLATE,
  GARDE_TEMPLATE,
  PHOTO_CAPTION_DROP_MM,
  PHOTO_CAPTION_SIZE_MM,
  PT_MM,
  spreadGeometry,
  TEXT_LEADING_MM,
  TEXT_SIZE_MM,
  textePlace,
  textePose,
  TITLE_INSET,
  TITRE_MAX,
  titreDuLivre,
} from "./album";
import {
  renameAlbum,
  setCover,
  setSlotCaption,
  setSpreadCaption,
  setSpreadText,
} from "./edits";
import { ecartsQuatrieme, quatrieme, tailleQuatrieme } from "./quatrieme";
import type { Endroit } from "./retouche";
import { tailleDuFormat, tailleReglee } from "./styleCouverture";
import { emprise, legendeAuDessus, legendeImprimee, monteeLegende, replier, type Measure } from "./scene";

export type Cible =
  | { quoi: "legende"; planche: number; cell: number }
  | { quoi: "chapitre"; planche: number }
  | { quoi: "page"; planche: number }
  | { quoi: "titre" }
  | { quoi: "sousTitre" }
  | { quoi: "quatrieme" };

/** De quoi mesurer comme le livre s'imprimera. */
export interface Face {
  mesure: Measure;
  /** La famille du titre de couverture, ou rien : celle du livre. */
  titres?: string;
  /** Celle du sous-titre, ou rien. */
  sousTitre?: string;
  /** Celles de `font.ts::famillesLegendes`, ou rien. */
  planche?: string;
  legendes?: string;
  /** Celle de la quatrième, ou rien. */
  quatrieme?: string;
  /** La bande sûre de l'imprimeur, en millimètres. */
  sur: number;
}

/** Le texte qu'un outil de la retouche écrit, ou rien. */
export function cibleDe(e: Endroit): Cible | null {
  switch (e.outil) {
    case "legende":
      return e.cell === null ? null : { quoi: "legende", planche: e.planche, cell: e.cell };
    case "chapitre":
    case "page":
      return { quoi: e.outil, planche: e.planche };
    case "titre":
    case "sousTitre":
    case "quatrieme":
      return { quoi: e.outil };
    default:
      return null;
  }
}

/** Ces textes-là vont à la ligne ; les autres n'en ont qu'une. */
export const surPlusieursLignes = (c: Cible) => c.quoi === "page" || c.quoi === "quatrieme";

export const couvertureDe = (album: Album): Cover => album.cover ?? { title: album.title };

export function lireTexte(album: Album, c: Cible): string {
  switch (c.quoi) {
    case "legende":
      return album.spreads[c.planche]?.slots[c.cell]?.caption ?? "";
    case "chapitre":
      return album.spreads[c.planche]?.caption ?? "";
    case "page":
      return album.spreads[c.planche]?.text ?? "";
    case "titre":
      return titreDuLivre(album);
    case "sousTitre":
      return album.cover?.subtitle ?? "";
    case "quatrieme":
      return album.cover?.back_text ?? "";
  }
}

/** Un collage fait des seuls signes de largeur nulle est un texte vide. */
const INVISIBLE = /^[\s\p{Cf}]+$/u;

/** Le texte tel qu'il s'écrira : une dictée ou un collage apporte des retours
 *  à la ligne là où le livre n'a qu'une ligne. */
export const nettoyer = (c: Cible, texte: string): string =>
  surPlusieursLignes(c)
    ? texte.replace(/\r\n?|[\u2028\u2029]/g, "\n").replace(INVISIBLE, "").trimEnd()
    : texte.replace(/\s*[\r\n\u2028\u2029]+\s*/g, " ").replace(INVISIBLE, "").trim();

/** Un texte rendu tel quel ne change rien, même s'il porte des blancs venus
 *  d'ailleurs. */
export function ecrireTexte(album: Album, c: Cible, brut: string): Album {
  if (brut === lireTexte(album, c)) return album;
  const texte = nettoyer(c, brut);
  if (texte === lireTexte(album, c)) return album;
  switch (c.quoi) {
    case "legende":
      return setSlotCaption(album, c.planche, c.cell, texte);
    case "chapitre":
      return setSpreadCaption(album, c.planche, texte);
    case "page":
      return setSpreadText(album, c.planche, texte);
    case "titre": {
      if (texte === "") return album;
      // Une couverture qui porte le nom de l'album le suit : un seul titre, sur
      // l'accueil comme sur le livre. Une couverture nommée à part garde le sien.
      const propre = album.cover?.title.trim();
      return propre && propre !== album.title
        ? setCover(album, { ...couvertureDe(album), title: texte })
        : renameAlbum(album, texte);
    }
    case "sousTitre":
      return setCover(album, avecTexte(couvertureDe(album), "subtitle", texte));
    case "quatrieme":
      return setCover(album, avecTexte(couvertureDe(album), "back_text", texte));
  }
}

/** Vidé, le champ quitte le fichier. */
function avecTexte(cover: Cover, champ: "subtitle" | "back_text", texte: string): Cover {
  const { [champ]: _, ...reste } = cover;
  return texte ? { ...reste, [champ]: texte } : reste;
}

/** L'emprise de chaque case de la planche : là où pendent les légendes. */
export function emprises(album: Album, planche: number, g: SpreadGeometry): (Rect | null)[] {
  const s = album.spreads[planche];
  if (!s) return [];
  const rects = casesDe(s, g);
  const carnets = carnetsFor(s.template, s.slots.length, g);
  return s.slots.map((_, i) =>
    rects[i] ? emprise(rects[i], carnets[i]?.angle ?? 0, carnets[i]?.bordMm ?? 0) : null,
  );
}

/** Une légende s'imprime-t-elle sous cette photo ? Au bas de la page, elle
 *  partirait à la coupe : la règle de `SpreadView`. */
export function legendePossible(album: Album, planche: number, cell: number): boolean {
  const g = spreadGeometry(album);
  const r = emprises(album, planche, g)[cell];
  if (!r) return false;
  return (
    r.y + r.h + PHOTO_CAPTION_DROP_MM <= g.h - 4 ||
    legendeAuDessus(album.spreads[planche].slots[cell], r, g)
  );
}

/** Un chapitre peut-il commencer ici ? Les deux pages que le moteur écrit
 *  seul, le faux-titre et le colophon, n'en portent pas. */
export const chapitrePossible = (album: Album, planche: number): boolean => {
  const modele = album.spreads[planche]?.template;
  return !!modele && modele !== GARDE_TEMPLATE && modele !== COLOPHON_TEMPLATE;
};

/** La ligne qu'une cible imprime, et la largeur qu'elle a. */
function ligne(
  album: Album,
  c: Cible,
  texte: string,
  face: Face,
): { large: number; place: number; corps: number; famille?: string } | null {
  const g = spreadGeometry(album);
  switch (c.quoi) {
    case "legende": {
      const r = emprises(album, c.planche, g)[c.cell];
      const slot = album.spreads[c.planche]?.slots[c.cell];
      const ou = placeDe(album, c);
      if (!r || !slot || !ou) return null;
      const dit = legendeImprimee({ ...slot, caption: texte || undefined }, r, g) ?? "";
      // Au corps normal, même dans un livre aux légendes agrandies : c'est
      // jusque-là qu'une légende rapetisse sans rien perdre.
      const corps = PHOTO_CAPTION_SIZE_MM;
      const famille = face.legendes;
      return { large: face.mesure(dit, corps, famille), place: ou.w, corps, famille };
    }
    case "chapitre": {
      const ou = placeDe(album, c);
      if (!ou) return null;
      const corps = CAPTION_SIZE_MM;
      const famille = face.planche;
      return { large: face.mesure(texte, corps, famille), place: ou.w, corps, famille };
    }
    case "sousTitre": {
      // Trop long, le livre le rapetisse : jusqu'au corps d'une légende, le plus
      // petit qu'on y lise.
      const pt =
        tailleReglee(couvertureDe(album), "sousTitre") ??
        tailleDuFormat("sousTitre", album.trim_mm.w);
      const corps = pt * PT_MM;
      const famille = face.sousTitre;
      const place = album.trim_mm.w * (1 - 2 * TITLE_INSET);
      return {
        large: face.mesure(texte, corps, famille),
        place: place * Math.max(1, corps / PHOTO_CAPTION_SIZE_MM),
        corps,
        famille,
      };
    }
    default:
      return null;
  }
}

/** Où se pose la ligne d'une légende ou d'un chapitre, et la largeur qu'elle a
 *  avant que le moteur la rapetisse : son début et son bord sont ceux de
 *  `captionPose`. Une légende s'arrête aussi au bout de sa photo, pour ne pas
 *  entrer chez la voisine. */
export function placeDe(album: Album, c: Cible): { x: number; y: number; w: number } | null {
  const g = spreadGeometry(album);
  let ancre: { x: number; y: number };
  let bout = Infinity;
  if (c.quoi === "legende") {
    const r = emprises(album, c.planche, g)[c.cell];
    if (!r) return null;
    const dessus = legendeAuDessus(album.spreads[c.planche].slots[c.cell], r, g);
    ancre = {
      x: r.x,
      y: dessus ? r.y - monteeLegende(cotesLegendes(g)) : r.y + r.h + PHOTO_CAPTION_DROP_MM,
    };
    bout = r.x + r.w;
  } else {
    const s = c.quoi === "chapitre" ? album.spreads[c.planche] : undefined;
    if (!s) return null;
    ancre = captionAnchor(s.template, s.slots.length, g);
  }
  // Une ligne plus longue que la planche remplit la place, réduite : sa largeur
  // imprimée est la place.
  const trop = 10 * g.w;
  const { x, echelle } = captionPose(ancre.x, trop, bout, g);
  return { x, y: ancre.y, w: Math.max(0, Math.min(trop * echelle, bout - x)) };
}

/** Une page de texte que le moteur poserait sans la rapetisser. */
function pageTient(album: Album, texte: string, face: Face): boolean {
  const ls = texte.split("\n");
  const large = Math.max(...ls.map((l) => face.mesure(l, TEXT_SIZE_MM)));
  const g = spreadGeometry(album);
  return textePose(g, false, (ls.length - 1) * TEXT_LEADING_MM, large).echelle > 1 - 1e-6;
}

/** Le panneau de la quatrième, seul, en repère du moteur. */
export const panneauDe = (album: Album): Rect => ({
  x: 0,
  y: 0,
  w: album.trim_mm.w,
  h: album.trim_mm.h,
});

export function poseQuatrieme(album: Album, cover: Cover, face: Face) {
  return quatrieme(panneauDe(album), face.sur, cover, tailleQuatrieme(cover, album.trim_mm.w), (s, pt) =>
    face.mesure(s, pt * PT_MM, face.quatrieme),
  );
}

export function tient(album: Album, c: Cible, brut: string, face: Face): boolean {
  const texte = nettoyer(c, brut);
  if (texte === "") return true;
  if (c.quoi === "page") return pageTient(album, texte, face);
  // Un titre long rapetisse sur la couverture ; le faux-titre, lui, ne porte
  // que ce que le moteur y a mesuré. Il compte des caractères, un emoji pour un.
  if (c.quoi === "titre") return [...texte].length <= TITRE_MAX;
  if (c.quoi === "quatrieme") {
    const q = poseQuatrieme(album, { ...couvertureDe(album), back_text: texte }, face);
    return !q.tropLarge && ecartsQuatrieme(q, panneauDe(album), face.sur)[0] === 0;
  }
  const l = ligne(album, c, texte, face);
  return !!l && l.large <= l.place + 1e-6;
}

/** Ce que le champ écrira : une page de texte va d'abord à la ligne, le livre
 *  ne le fait pas pour elle. */
export function aEcrire(album: Album, c: Cible, brut: string, face: Face): string {
  const texte = nettoyer(c, brut);
  if (c.quoi !== "page" || tient(album, c, texte, face)) return texte;
  return replier(texte, textePlace(spreadGeometry(album)), TEXT_SIZE_MM, face.mesure).lignes.join("\n");
}

export interface Verdict {
  tient: boolean;
  /** Combien de lettres moyennes tiennent encore. Rien à dire d'un texte de
   *  plusieurs lignes : ses mots décident des coupures. */
  reste: number | null;
  /** La part tapée qui dépasse, telle quelle. Vide quand tout tient. */
  dehors: string;
}

/** De quoi estimer une lettre moyenne, dans la face et au corps du texte. */
const PHRASE = "Le soir tombe sur la baie, nous marchons encore un peu";

export function juger(album: Album, c: Cible, brut: string, face: Face): Verdict {
  const texte = aEcrire(album, c, brut, face);
  const ok = tient(album, c, texte, face);
  const l = ligne(album, c, texte, face);
  const lettre = l ? face.mesure(PHRASE, l.corps, l.famille) / PHRASE.length : 0;
  return {
    tient: ok,
    reste: !ok
      ? null
      : c.quoi === "titre"
        ? TITRE_MAX - [...texte].length
        : l && lettre > 0
          ? Math.max(0, Math.floor((l.place - l.large) / lettre))
          : null,
    dehors: ok ? "" : texte.slice(quiTient(album, c, texte, face).length),
  };
}

/** `Intl.Segmenter`, que la cible TypeScript du projet ne connaît pas encore. */
type Segmenteur = new (
  langue: undefined,
  options: { granularity: "grapheme" },
) => { segment(s: string): Iterable<{ segment: string }> };

/** Un emoji ou une lettre accentuée ne se coupe pas en deux. */
function signes(texte: string): string[] {
  const S = (Intl as unknown as { Segmenter?: Segmenteur }).Segmenter;
  if (!S) return [...texte];
  return [...new S(undefined, { granularity: "grapheme" }).segment(texte)].map((s) => s.segment);
}

function quiTient(album: Album, c: Cible, texte: string, face: Face): string {
  const ss = signes(texte);
  let bas = 0;
  let haut = ss.length;
  while (bas < haut) {
    const n = Math.ceil((bas + haut) / 2);
    if (tient(album, c, ss.slice(0, n).join(""), face)) bas = n;
    else haut = n - 1;
  }
  return ss.slice(0, bas).join("");
}

/** Le texte ramené à ce qui tient : une page va d'abord à la ligne, puis la
 *  fin tombe, au dernier mot entier. */
export function faireTenir(album: Album, c: Cible, brut: string, face: Face): string {
  const texte = aEcrire(album, c, brut, face);
  if (tient(album, c, texte, face)) return texte;
  const garde = quiTient(album, c, texte, face);
  if (/\s/.test(texte[garde.length] ?? "")) return garde.trimEnd();
  const mot = garde.search(/\s\S*$/);
  return (mot > 0 ? garde.slice(0, mot) : garde).trimEnd();
}

// ---- les signes que la police n'a pas ------------------------------------

/** Chaque signe déjà jugé par le moteur, et s'il manque à la police. */
export type Connus = ReadonlyMap<string, boolean>;

/** Le texte tel qu'il s'imprime : un signe absent sort « ? ». */
export const imprimer = (connus: Connus, s: string) =>
  [...s].map((c) => (connus.get(c) ? "?" : c)).join("");

/** La face qui mesure ce qui s'imprimera, et non ce qui est tapé. */
export const faceImprimee = (face: Face, connus: Connus): Face => ({
  ...face,
  mesure: (s, mm, famille) => face.mesure(imprimer(connus, s), mm, famille),
});

/** Demande au moteur les signes pas encore jugés, ou rien s'il n'y en a pas.
 *  Il ne juge que ce qui s'écrit : un signe que `nettoyer` retire reste à
 *  demander. */
export function jugerSignes(
  album: Album,
  c: Cible,
  texte: string,
  connus: Connus,
  absents: (essai: Album) => Promise<string[]>,
): Promise<Connus> | null {
  const essai = ecrireTexte(album, c, texte);
  const neufs = [...new Set(lireTexte(essai, c))].filter((s) => !connus.has(s));
  if (neufs.length === 0) return null;
  return absents(essai).then(
    (l) => new Map([...connus, ...neufs.map((s) => [s, l.includes(s)] as const)]),
  );
}

/** « OK » : ce qui s'écrit, une fois tous les signes jugés, ou rien si le texte
 *  se révèle trop long. Un moteur muet ne retient pas la personne : le livre
 *  rapetisserait la ligne, et le prévol le dirait. */
export async function conclure(
  album: Album,
  c: Cible,
  texte: string,
  face: Face,
  connus: Connus,
  absents: (essai: Album) => Promise<string[]>,
): Promise<{ connus: Connus; ecrit: string | null }> {
  const juges = await (jugerSignes(album, c, texte, connus, absents) ?? connus);
  const f = faceImprimee(face, juges);
  const ecrit = aEcrire(album, c, texte, f);
  return { connus: juges, ecrit: tient(album, c, ecrit, f) ? ecrit : null };
}

// ---- la frappe en cours --------------------------------------------------

const CLE = "iphone.brouillon";
/** Les photos d'une planche la reconnaissent mieux que son rang ; une page
 *  sans photo se reconnaît à ses voisines. */
const porteDe = (album: Album, c: Cible & { planche: number }) => {
  const photos = (i: number) => album.spreads[i]?.slots.map((s) => s.src) ?? null;
  if (c.quoi === "legende") return photos(c.planche)?.[c.cell] ?? null;
  const siennes = photos(c.planche);
  return siennes?.length ? siennes : [photos(c.planche - 1), photos(c.planche + 1)];
};

/** La place, et ce qu'elle porte : une photo permutée ou un texte changé
 *  entre-temps ne reçoit pas la phrase commencée pour un autre. */
const nomDe = (album: Album, c: Cible) =>
  JSON.stringify([
    c.quoi,
    "planche" in c ? c.planche : null,
    c.quoi === "legende" ? c.cell : null,
    "planche" in c ? porteDe(album, c) : null,
    lireTexte(album, c),
  ]);

/** iOS tue la page sans prévenir : la phrase commencée revient avec elle. */
export function retenirBrouillon(cle: string, album: Album, c: Cible, texte: string | null) {
  try {
    if (texte === null) sessionStorage.removeItem(CLE);
    else sessionStorage.setItem(CLE, JSON.stringify({ album: cle, cible: nomDe(album, c), texte }));
  } catch {
    // Sans stockage, on repart du texte écrit.
  }
}

export function relireBrouillon(cle: string, album: Album, c: Cible): string | null {
  try {
    const lu = JSON.parse(sessionStorage.getItem(CLE) ?? "null");
    return lu?.album === cle && lu.cible === nomDe(album, c) && typeof lu.texte === "string"
      ? lu.texte
      : null;
  } catch {
    return null;
  }
}
