// Les pages d'ouverture : quatre modèles qui annoncent un chapitre ou un pays.
//
// Une ouverture n'est rien de neuf dans `album.json` : une planche, un fond, un
// bloc de texte qui porte le titre du chapitre, une photo ou une carte. Ce
// module ne fait que les poser d'un coup, à la bonne taille ; tout se retouche
// ensuite avec les gestes ordinaires, et rien n'y redit « ouverture ».

import {
  type Album,
  blocTitre,
  boiteDePage,
  fallbackTemplate,
  GARDE_TEMPLATE,
  type Objet,
  type Police,
  PT_MM,
  type Rect,
  type Slot,
  type Spread,
  type SpreadGeometry,
  spreadGeometry,
} from "./album";
import { avecVoile, pleines } from "./cadre";
import { contraste, CONTRASTE_MIN, ENCRE_LIVRE, encreLisible, PAPIER, versHex, versRgb } from "./couleur";
import { addCarte, estPageDeTexte, removePhoto } from "./edits";
import { faceObjetManque, familleObjet, measureMm } from "./font";
import type { ReglagesCarte, SourceCarte } from "./carte";
import type { Cle } from "./i18n";
import { hauteurDuTexte } from "./objetTactile";
import { type Measure, replier, retournerBoite } from "./scene";

export type Modele = "couleur" | "photo" | "carte" | "titre";
export const MODELES: readonly Modele[] = ["couleur", "photo", "carte", "titre"];

/** Une planche de plus devant celle-ci, ou celle-ci qui devient l'ouverture. */
export type Mode = "inserer" | "transformer";

/** Une photo du livre, là où elle est posée. */
export type Place = { planche: number; cell: number; src: string };

export type Demande = {
  /** La planche que l'ouverture précède, ou devient. */
  at: number;
  mode: Mode;
  modele: Modele;
  titre: string;
  dates: string;
  /** Quelques lignes, pour le modèle « titre sur photo » seulement. */
  recit: string;
  photo: Place | null;
  /** Le fond de la page du titre, modèle « couleur ». */
  couleur: string;
  /** Le rapport de la carte et la couleur de sa mer ; `null` sans deux lieux.
   *  Sans `source`, c'est la carte des photos. */
  carte: { rapport: number; mer: string; reglages?: ReglagesCarte; source?: SourceCarte } | null;
  /** La première page du livre est collée dans la couverture. */
  collee: boolean;
};

type Texte = Extract<Objet, { type: "texte" }>;

const BLANC = "#ffffff";
/** La part de la planche, depuis le haut, où le voile tient un titre blanc même
 *  sur une photo blanche (3:1, un grand corps). */
export const HAUT_DU_VOILE = 0.66;

// ---- ce que le livre permet ----

/** La planche qu'une ouverture demandée en `at` précède : le faux-titre et la
 *  page blanche du début restent les premiers du livre. */
export function plancheAOuvrir(album: Pick<Album, "spreads">, at: number): number {
  const n = album.spreads.length;
  const i = Math.max(0, Math.min(at, n - 1));
  const s = album.spreads[i];
  if (!s || i + 1 >= n) return i;
  const blanche = i === 0 && !s.slots.length && !s.objets?.length && !s.caption && !s.text;
  return s.template === GARDE_TEMPLATE || blanche ? i + 1 : i;
}

/** La fin du chapitre où tombe `at`, exclue. */
export function finDuChapitre(album: Pick<Album, "spreads">, at: number): number {
  const suivant = album.spreads.findIndex((s, i) => i > at && s.caption);
  return suivant === -1 ? album.spreads.length : suivant;
}

/** Le chapitre en cours juste avant une planche : son nom, et où il commence. */
export function chapitreAvant(album: Pick<Album, "spreads">, at: number): { nom: string; at: number } | null {
  for (let i = at - 1; i >= 0; i -= 1) {
    const nom = album.spreads[i].caption;
    if (nom) return { nom, at: i };
  }
  return null;
}

/** Les photos que l'ouverture peut prendre dans son chapitre. Une photo n'est
 *  jamais deux fois dans un livre : elle quitte sa planche. Seules celles dont
 *  le départ n'emporte rien d'autre (ni bloc posé, ni nom de chapitre) sont
 *  offertes, les planches retouchées en dernier. */
export function photosOffertes(album: Album, at: number, fin = finDuChapitre(album, at)): Place[] {
  const libres: Place[] = [];
  const retouchees: Place[] = [];
  for (let p = at; p < fin; p += 1) {
    const s = album.spreads[p];
    if (!s || s.locked || estPageDeTexte(s)) continue;
    const n = s.slots.length;
    const seule = n === 1 && !s.objets?.length && !s.caption;
    if (!seule && fallbackTemplate(s.template, n - 1)?.capacity !== n - 1) continue;
    s.slots.forEach((x, cell) => (s.edited ? retouchees : libres).push({ planche: p, cell, src: x.src }));
  }
  return [...libres, ...retouchees];
}

/** Ce qu'une ouverture déjà posée raconte, ou `null` : la planche n'en est pas
 *  une, ou elle porte autre chose que ce que `poserOuverture` écrit. */
export function lireOuverture(
  spread: Spread,
  g: SpreadGeometry,
): { modele: Modele; titre: string; dates: string; recit: string } | null {
  const modele = modeleDe(spread);
  if (!modele) return null;
  const lu = { modele, titre: spread.caption ?? "", dates: "", recit: "" };
  let cartes = 0;
  for (const o of spread.objets ?? []) {
    if (o.type === "carte" && modele === "carte" && cartes === 0) {
      cartes += 1;
      continue;
    }
    if (o.type !== "texte") return null;
    if (o.chapitre) continue;
    const recit = modele === "titre" && o.x + o.w / 2 < g.w / 2;
    if (lu[recit ? "recit" : "dates"]) return null;
    lu[recit ? "recit" : "dates"] = o.texte;
  }
  return lu;
}

/** Cette planche peut-elle devenir l'ouverture ? Une ouverture déjà faite
 *  toujours, dont la fenêtre reprend les mots : elle change de modèle plutôt
 *  que d'en avoir une seconde devant elle. Sinon une seule photo (aucune pour
 *  la carte), et rien de posé dessus. */
export function transformable(spread: Spread | undefined, modele: Modele, g: SpreadGeometry): boolean {
  if (!spread || estPageDeTexte(spread) || spread.locked) return false;
  if (lireOuverture(spread, g)) return true;
  return spread.slots.length === (modele === "carte" ? 0 : 1) && !spread.objets?.length;
}

/** La carte d'un voyage importé qui dit le mieux ces planches : la plus courte
 *  plage posée dedans, sinon la plus longue du livre. Les photos d'un tel
 *  voyage n'ont souvent pas de position ; ses étapes en ont une. */
export function carteDuVoyage(
  album: Pick<Album, "spreads">,
  at: number,
  fin: number,
): { debut: number; fin: number } | null {
  const plages = (l: Spread[]) =>
    l
      .flatMap((s) => s.objets ?? [])
      .flatMap((o) => (o.type === "carte" && "debut" in o ? [{ debut: o.debut, fin: o.fin }] : []))
      .sort((a, b) => a.fin - a.debut - (b.fin - b.debut));
  return plages(album.spreads.slice(at, fin))[0] ?? plages(album.spreads).pop() ?? null;
}

/** Le modèle d'une ouverture déjà posée, lu sur la planche. */
export function modeleDe(spread: Spread): Modele | null {
  if (blocTitre(spread) === -1) return null;
  if (spread.slots.length === 0) return spread.objets?.some((o) => o.type === "carte") ? "carte" : null;
  if (spread.slots.length > 1) return null;
  if (spread.slots[0].voile) return "titre";
  if (spread.template === "solo") return "photo";
  return spread.template === "full1" && spread.fond_gauche ? "couleur" : null;
}

/** Le modèle proposé : celui de l'ouverture précédente, sinon d'une suivante,
 *  pour que les chapitres d'un livre se ressemblent. */
export function modeleParDefaut(album: Pick<Album, "spreads">, at: number): Modele {
  const avant = album.spreads.slice(0, at).reverse();
  for (const s of [...avant, ...album.spreads.slice(at)]) {
    const m = modeleDe(s);
    if (m) return m;
  }
  return "couleur";
}

/** Pourquoi ce modèle ne se pose pas ici, ou `null`. */
export function refus(d: Pick<Demande, "at" | "modele" | "photo" | "carte" | "collee">): Cle | null {
  if (d.collee && d.at === 0 && d.modele !== "titre") return "ouverture.refus.collee";
  if (d.modele === "carte") return d.carte ? null : "ouverture.refus.lieux";
  return d.photo ? null : "ouverture.refus.photo";
}

// ---- les pays ----

/** Ce qu'une photo sait de son jour et de son pays. Miroir de `legende::Repere`. */
export type Repere = { jour?: string; pays?: string; lat?: number; lon?: number };
export type Reperes = Record<string, Repere>;

/** Des photos de suite dans un même pays. */
export type Sejour = {
  /** `JP`, puis `JP-2` au second séjour : ce qu'un refus retient. */
  cle: string;
  pays: string;
  /** La planche que son ouverture précède. */
  at: number;
  /** La fin du séjour, exclue. */
  fin: number;
  srcs: string[];
};

/** Une frontière proche ou une escale ne fait pas un pays. */
const PHOTOS_MIN = 4;

/** Les séjours du livre, dans son ordre. Une photo sans pays n'en change pas. */
export function sejours(album: Album, reperes: Reperes): Sejour[] {
  type Suite = { pays: string; photos: { planche: number; src: string }[] };
  const joindre = (l: Suite[]) =>
    l.reduce<Suite[]>((o, s) => {
      const d = o[o.length - 1];
      if (d?.pays === s.pays) d.photos.push(...s.photos);
      else o.push({ pays: s.pays, photos: [...s.photos] });
      return o;
    }, []);
  const photos = album.spreads.flatMap((s, planche) =>
    s.slots.flatMap(({ src }) => {
      const pays = reperes[src]?.pays;
      return pays ? [{ pays, photos: [{ planche, src }] }] : [];
    }),
  );
  // Les séjours trop courts s'effacent un à un, l'enclave d'abord : elle rend
  // au pays qui l'entoure ses deux moitiés.
  let suites = joindre(photos);
  for (;;) {
    const courts = suites
      .map((s, i) => ({ i, n: s.photos.length, enclave: suites[i - 1]?.pays === (suites[i + 1]?.pays ?? null) }))
      .filter((s) => s.n < PHOTOS_MIN)
      .sort((a, b) => Number(b.enclave) - Number(a.enclave) || a.n - b.n);
    if (!courts.length) break;
    suites = joindre(suites.filter((_, i) => i !== courts[0].i));
  }
  // Une planche à cheval reste au pays qui y a le plus de photos.
  // Le premier prend aussi les photos sans position qui ouvrent le livre.
  const debuts = suites.map(({ pays, photos: siennes }, i) => {
    if (i === 0) return 0;
    const majoritaire = siennes.find(({ planche }) => {
      const situees = album.spreads[planche].slots.filter((x) => reperes[x.src]?.pays);
      return situees.filter((x) => reperes[x.src].pays === pays).length * 2 >= situees.length;
    });
    const debut = (majoritaire ?? siennes[0]).planche;
    // Un voyage importé pose la carte du pays avant ses photos : l'ouverture
    // passe devant.
    const carte = album.spreads[debut - 1];
    const seule = carte && !carte.slots.length && carte.objets?.some((o) => o.type === "carte" && "debut" in o);
    return seule ? debut - 1 : debut;
  });
  const vus = new Map<string, number>();
  return suites.map(({ pays, photos: siennes }, i) => {
    const n = (vus.get(pays) ?? 0) + 1;
    vus.set(pays, n);
    return {
      cle: n === 1 ? pays : `${pays}-${n}`,
      pays,
      at: plancheAOuvrir(album, debuts[i]),
      fin: debuts[i + 1] ?? album.spreads.length,
      srcs: siennes.map((p) => p.src),
    };
  });
}

/** Les séjours à annoncer : ni déjà ouverts, ni refusés. Un livre d'un seul
 *  pays n'en change pas : rien à proposer. */
export function sejoursAProposer(album: Album, reperes: Reperes): Sejour[] {
  const tous = sejours(album, reperes);
  if (tous.length < 2) return [];
  return tous.filter((s, i) => {
    if (album.pays_refuses?.includes(s.cle)) return false;
    if (album.spreads[s.at] && modeleDe(album.spreads[s.at])) return false;
    // Une carte n'a pas de photo : son ouverture est juste avant le séjour.
    const avant = album.spreads[s.at - 1];
    const autre = tous[i - 1];
    return !(avant && modeleDe(avant) && !avant.slots.some((x) => autre?.srcs.includes(x.src)));
  });
}

export const refuserPays = (album: Album, cle: string): Album => ({
  ...album,
  pays_refuses: [...new Set([...(album.pays_refuses ?? []), cle])],
});

/** « Japon », « Japan ». Le système connaît les noms ; un code inconnu reste
 *  tel quel. */
export function nomDuPays(code: string, langue: "fr" | "en"): string {
  // La forme longue de ces trois-là porte leur statut administratif.
  const style = ["HK", "MO", "PS"].includes(code) ? "short" : "long";
  try {
    return new Intl.DisplayNames([langue], { type: "region", style }).of(code) ?? code;
  } catch {
    return code;
  }
}

/** Les réglages qui ne laissent sur la carte que les lieux d'un pays : chaque
 *  lieu est au pays de la photo la plus proche. */
export function lieuxDuPays(
  lieux: readonly { id: string; lat: number; lon: number }[],
  reperes: Reperes,
  pays: string,
): ReglagesCarte["lieux"] {
  const situes = Object.values(reperes).filter((r) => r.pays && r.lat !== undefined && r.lon !== undefined);
  const paysDe = (l: { lat: number; lon: number }) => {
    let [mieux, d]: [string | undefined, number] = [undefined, Infinity];
    const k = Math.cos((l.lat * Math.PI) / 180);
    for (const r of situes) {
      const est = Math.abs(r.lon! - l.lon);
      const e = (r.lat! - l.lat) ** 2 + (Math.min(est, 360 - est) * k) ** 2;
      if (e < d) [mieux, d] = [r.pays, e];
    }
    return mieux;
  };
  const ailleurs = lieux.filter((l) => paysDe(l) !== pays);
  return ailleurs.length ? Object.fromEntries(ailleurs.map((l) => [l.id, { masque: true }])) : undefined;
}

// ---- les mots et les couleurs ----

/** Le nom d'un chapitre sans la date que la composition écrit derrière
 *  (« Kyoto, 9 juin 2019 ») : l'ouverture dit les dates à part. */
export function nomSansDate(caption: string): string {
  return caption.replace(/,\s[^,]*\d[^,]*\b(?:19|20)\d{2}$/, "") || caption;
}

/** « 7–16 juin 2019 » : du premier au dernier jour (`AAAA-MM-JJ`). */
export function periode(jours: string[], langue: "fr" | "en"): string {
  const tries = [...jours].sort();
  if (!tries.length) return "";
  const midi = (j: string) => new Date(`${j}T12:00:00Z`);
  const [a, b] = [midi(tries[0]), midi(tries[tries.length - 1])];
  if (Number.isNaN(a.getTime()) || Number.isNaN(b.getTime())) return "";
  const f = new Intl.DateTimeFormat(langue === "fr" ? "fr-FR" : "en-GB", {
    day: "numeric",
    month: "long",
    year: "numeric",
    timeZone: "UTC",
  });
  // Les espaces fines d'Intl n'ont pas de glyphe dans toutes les polices.
  // `formatRange` manque aux types d'ES2020, pas aux webviews de l'app.
  const g = f as Intl.DateTimeFormat & { formatRange?: (a: Date, b: Date) => string };
  const dit = g.formatRange ? g.formatRange(a, b) : `${f.format(a)} – ${f.format(b)}`;
  return dit.replace(/[\u2009\u202f\u00a0]/g, " ");
}

const melange = (a: readonly number[], b: readonly number[], t: number) =>
  a.map((v, i) => v + (b[i] - v) * t) as [number, number, number];

/** Le fond de la page du titre : la première teinte de la photo qui porte un
 *  texte clair, une vraie couleur avant un gris ; sinon la première, foncée
 *  jusqu'à le porter. */
export function couleurDOuverture(teintes: readonly string[]): string {
  const rgb = teintes.map(versRgb).filter((c) => c !== null);
  const porte = (c: readonly [number, number, number]) => contraste(c, PAPIER) >= CONTRASTE_MIN;
  const vive = (c: readonly number[]) => Math.max(...c) - Math.min(...c) >= 0.08;
  const prete = rgb.find((c) => porte(c) && vive(c));
  if (prete) return versHex(prete);
  const base = rgb.find(vive) ?? rgb[0];
  if (!base) return "#2b3440";
  let c = base;
  for (let k = 0; !porte(c) && k < 40; k += 1) c = melange(base, [0, 0, 0], (k + 1) / 40);
  return versHex(c);
}

/** L'encre des dates : celle du titre, un cran vers le fond tant qu'elle se lit. */
function adoucie(encre: string, fond: string): string {
  const [e, f] = [versRgb(encre), versRgb(fond)];
  if (!e || !f) return encre;
  const c = melange(e, f, 0.25);
  return contraste(c, f) >= CONTRASTE_MIN ? versHex(c) : encre;
}

// ---- la pose ----

/** Le bloc au plus grand corps qui tient : jamais un mot coupé, trois lignes au
 *  plus pour un titre, et la hauteur donnée. */
function auCorpsJuste(
  bloc: Omit<Texte, "x" | "y" | "h" | "taille_pt">,
  max: number,
  haut: number,
  lignes: number,
  mesure: Measure,
): Texte {
  const famille = bloc.police ? familleObjet(bloc.police) : undefined;
  let o: Texte = { ...bloc, x: 0, y: 0, h: 0, taille_pt: 0 };
  for (let pt = max; ; pt *= 0.95) {
    const taille = Math.max(8, Math.round(pt * 2) / 2);
    o = { ...o, taille_pt: taille };
    const r = replier(o.texte, o.w, taille * PT_MM, (s, mm) => mesure(s, mm, famille));
    o.h = hauteurDuTexte(o, mesure);
    if (taille <= 8 || (!r.tropLarge && r.lignes.length <= lignes && o.h <= haut)) return o;
  }
}

/** Le contenu d'une page, en repère écran. */
const pageDe = (droite: boolean, g: SpreadGeometry): Rect => retournerBoite(boiteDePage(droite, g), g);

function textes(d: Demande, g: SpreadGeometry, fond: string | undefined, police: Police | undefined, mesure: Measure) {
  const p = pageDe(d.modele === "titre", g);
  const cote = Math.min(p.w, p.h);
  const x = p.x + p.w * 0.02;
  const w = p.w * 0.94;
  const encre = d.modele === "titre" ? BLANC : encreLisible(fond, ENCRE_LIVRE);
  const encreDates = d.modele === "titre" ? BLANC : adoucie(encre, fond ?? BLANC);
  const couleur = encre === ENCRE_LIVRE ? {} : { couleur: encre };

  const dates = d.dates.trim()
    ? auCorpsJuste(
        { type: "texte", texte: d.dates.trim(), w, couleur: encreDates },
        Math.max(10, cote * 0.08),
        p.h * 0.1,
        1,
        mesure,
      )
    : null;
  const jeu = p.h * 0.015;
  const bas = p.y + p.h * (d.modele === "titre" ? 0.97 : 0.94);
  const sousTitre = dates ? dates.h + jeu : 0;
  const part = { couleur: 0.33, photo: 0.45, carte: 0.45, titre: 0.21 }[d.modele];
  const place = d.modele === "titre" ? bas - sousTitre - g.h * HAUT_DU_VOILE : p.h * 0.6;
  const titre = auCorpsJuste(
    { type: "texte", texte: d.titre.trim(), w, chapitre: true, ...couleur, ...(police ? { police } : {}) },
    cote * part,
    place,
    3,
    mesure,
  );
  // Au milieu de sa page pour le modèle « photo », en bas pour les autres.
  const haut = d.modele === "photo" ? p.y + (p.h - titre.h - sousTitre) / 2 : bas - sousTitre - titre.h;
  const blocs: Texte[] = [{ ...titre, x, y: haut }];
  if (dates) blocs.push({ ...dates, x, y: haut + titre.h + jeu });

  if (d.modele === "titre" && d.recit.trim() && !(d.collee && d.at === 0)) {
    const q = pageDe(false, g);
    const e = encreLisible(fond, ENCRE_LIVRE);
    const recit = auCorpsJuste(
      {
        type: "texte",
        texte: d.recit.trim(),
        w: q.w * 0.86,
        ...(e === ENCRE_LIVRE ? {} : { couleur: e }),
      },
      Math.max(10, cote * 0.08),
      q.h * 0.9,
      Infinity,
      mesure,
    );
    blocs.push({ ...recit, x: q.x + q.w * 0.07, y: q.y + (q.h - recit.h) / 2 });
  }
  return blocs.map((o) => ({ ...o, ...retournerBoite({ x: o.x, y: o.y, w: o.w, h: o.h }, g) }));
}

/** L'album avec son ouverture, et la planche où elle est. Un seul pas
 *  d'annulation. Rien ne change quand le modèle ne se pose pas ici. */
export function poserOuverture(
  album: Album,
  d: Demande,
  mesure: Measure = measureMm,
): { album: Album; at: number } {
  const source = album.spreads[d.at];
  if (!source || !d.titre.trim()) return { album, at: d.at };
  const g = spreadGeometry(album);
  const transforme = d.mode === "transformer";
  if (transforme && !transformable(source, d.modele, g)) return { album, at: d.at };
  const sienne = transforme && source.slots[0] ? { planche: d.at, cell: 0, src: source.slots[0].src } : d.photo;
  if (refus({ ...d, photo: sienne })) return { album, at: d.at };

  let suite = album;
  let at = d.at;
  let slot: Slot | null = null;
  if (d.modele !== "carte") {
    const place = sienne!;
    slot = album.spreads[place.planche]?.slots[place.cell] ?? null;
    if (!slot) return { album, at: d.at };
    if (!transforme || !source.slots[0]) {
      suite = removePhoto(album, place.planche, place.cell);
      if (suite.spreads.length < album.spreads.length && place.planche < at) at -= 1;
    }
  }

  // Une ouverture qui change de modèle rend la couleur de l'ancien.
  const herite: Pick<Spread, "fond_gauche" | "fond_droite"> = lireOuverture(source, g) ? {} : source;
  const police = album.police_titres && !faceObjetManque(album.police_titres.fichier) ? album.police_titres : undefined;
  const fonds: Pick<Spread, "fond_gauche" | "fond_droite"> =
    d.modele === "carte"
      ? { fond_gauche: d.carte!.mer, fond_droite: d.carte!.mer }
      : {
          ...(herite.fond_gauche ? { fond_gauche: herite.fond_gauche } : {}),
          ...(herite.fond_droite ? { fond_droite: herite.fond_droite } : {}),
          ...(d.modele === "couleur" ? { fond_gauche: d.couleur } : {}),
        };
  const spread: Spread = {
    template: { couleur: "full1", photo: "solo", carte: "vide", titre: "full1" }[d.modele],
    slots: slot ? pleines([slot]).map((s) => avecVoile(s, d.modele === "titre")) : [],
    caption: d.titre.trim().split(/\s+/).join(" "),
    edited: true,
    ...fonds,
    objets: textes(d, g, fonds.fond_gauche, police, mesure),
  };

  const spreads = suite.spreads.slice();
  if (transforme) spreads[at] = spread;
  else {
    // L'ancienne première planche du chapitre rend son nom quand l'ouverture
    // porte le même. Un autre nom garde les deux : « Japon », puis « Tokyo ».
    const vieille = spreads[at];
    if (vieille?.caption && [vieille.caption, nomSansDate(vieille.caption)].includes(spread.caption!) && blocTitre(vieille) === -1) {
      const { caption: _, ...sans } = vieille;
      spreads[at] = { ...sans, edited: true };
    }
    spreads.splice(at, 0, spread);
  }
  const pose = { ...suite, spreads };
  if (d.modele !== "carte") return { album: pose, at };
  const avecCarte = addCarte(pose, at, boiteDePage(true, g), d.carte!.rapport);
  const objets = avecCarte.spreads[at].objets!.map((o) =>
    o.type === "carte"
      ? {
          type: o.type,
          x: o.x,
          y: o.y,
          w: o.w,
          h: o.h,
          ...(d.carte!.source ?? { source: "photos" as const }),
          reglages: d.carte!.reglages ?? { palette: "nuit" as const },
        }
      : o,
  );
  spreads[at] = { ...avecCarte.spreads[at], objets };
  return { album: { ...suite, spreads }, at };
}
