// Thumbnail loading. The backend hands over raw JPEG bytes; we keep a bounded
// pool of blob URLs so flipping through a 50-spread album never holds more
// than a few dozen images in memory.

import type { Reglage } from "./album";
import { fetchThumb } from "./bridge";
import { reduire } from "./petite";
import { transfert } from "./reglage";

// Sized for the sorting view: a couple of screens of grid cells plus the
// book view's neighbourhood, without ever holding a whole album.
const LIMIT = 240;
const urls = new Map<string, string>();
const pending = new Map<string, Promise<string>>();

export function cachedThumb(src: string): string | undefined {
  const url = urls.get(src);
  if (url) {
    // touch: re-insert to move to the end of the eviction order
    urls.delete(src);
    urls.set(src, url);
  }
  return url;
}

export function loadThumb(src: string): Promise<string> {
  const hit = cachedThumb(src);
  if (hit) return Promise.resolve(hit);

  const inflight = pending.get(src);
  if (inflight) return inflight;

  const job = fetchThumb(src)
    .then((bytes) => {
      const url = URL.createObjectURL(new Blob([bytes], { type: "image/jpeg" }));
      urls.set(src, url);
      evict();
      return url;
    })
    .finally(() => {
      pending.delete(src);
    });

  pending.set(src, job);
  return job;
}

function evict() {
  while (urls.size > LIMIT) {
    const oldest = urls.keys().next();
    if (oldest.done) return;
    URL.revokeObjectURL(urls.get(oldest.value)!);
    urls.delete(oldest.value);
  }
}

// ---- the phone's small thumbnails -------------------------------------------
//
// A cell of the phone's grid is 38 to 150 points wide. The cache holds one
// size, 1600 px, some seven megabytes once decoded: three hundred of them on
// one screen took the page past a gigabyte. The reduction happens in a worker,
// in memory: neither the cache on disk nor the other views change.

/** How many large images are ever decoded at the same time. */
const DE_FRONT = 2;
const PETITES_MAX = 1000;
/** Past this, whoever holds a place gives it back: two silent images would
 *  otherwise leave the whole grid empty. */
const DELAI_MS = 10_000;

const petites = new Map<string, string>();
const petitesEnCours = new Map<string, Promise<string>>();
/** Who waits for a turn, and how far from the screen it stands. */
const file: { src: string; distance: () => number; tour: () => void; non: (e: Error) => void }[] = [];
let enTrain = 0;
/** Bumped when another album opens: a late image is then thrown away. */
let generation = 0;

let ouvrier: Worker | undefined;
let numero = 0;
const attendus = new Map<number, { oui: (b: Blob) => void; non: (e: Error) => void }>();

/** The worker died or went silent: the photograph itself is not to blame. */
class OuvrierPerdu extends Error {}

/** Stops the worker and frees whoever waits for it; the next image starts
 *  another one. */
function arreterOuvrier() {
  ouvrier?.terminate();
  ouvrier = undefined;
  const laisses = [...attendus.values()];
  attendus.clear();
  for (const a of laisses) a.non(new OuvrierPerdu("the thumbnail worker stopped"));
}

function avecDelai<T>(travail: Promise<T>, trop: () => void = () => {}): Promise<T> {
  return new Promise<T>((oui, non) => {
    const garde = setTimeout(() => {
      non(new OuvrierPerdu("the thumbnail took too long"));
      trop();
    }, DELAI_MS);
    travail.then(oui, non).finally(() => clearTimeout(garde));
  });
}

/** The reduction, in a worker: nothing of it runs under the finger. */
function reduireAilleurs(bytes: ArrayBuffer): Promise<Blob> {
  if (!ouvrier) {
    let w: Worker;
    try {
      w = new Worker(new URL("./petite.worker.ts", import.meta.url), { type: "module" });
    } catch {
      // No worker here: slower under the finger, but the cell is not empty.
      return reduire(bytes);
    }
    w.onmessage = ({ data }: MessageEvent<{ id: number; blob?: Blob; erreur?: string }>) => {
      const attendu = attendus.get(data.id);
      attendus.delete(data.id);
      if (data.blob) attendu?.oui(data.blob);
      else attendu?.non(new Error(data.erreur ?? "empty thumbnail"));
    };
    w.onerror = () => {
      if (ouvrier === w) arreterOuvrier();
    };
    ouvrier = w;
  }
  const w = ouvrier;
  return new Promise((oui, non) => {
    const id = numero++;
    attendus.set(id, { oui, non });
    w.postMessage({ id, bytes }, [bytes]);
  });
}

/** One image, small. A lost worker gets a second chance with a new one: the
 *  bytes left with the first, so they are read again. */
async function lireEnPetit(src: string, perimee: () => void): Promise<Blob> {
  for (let essai = 0; ; essai++) {
    const bytes = await avecDelai(fetchThumb(src));
    perimee();
    try {
      return await avecDelai(reduireAilleurs(bytes), arreterOuvrier);
    } catch (e) {
      perimee();
      if (essai > 0 || !(e instanceof OuvrierPerdu)) throw e;
    }
  }
}

/** Nearest to the screen first, judged when a place frees up and not when
 *  the image was asked for: the page has scrolled since. */
function avancer() {
  while (enTrain < DE_FRONT && file.length > 0) {
    let choisi = 0;
    let pres = Infinity;
    file.forEach((f, i) => {
      const d = f.distance();
      if (d < pres) [choisi, pres] = [i, d];
    });
    enTrain++;
    file.splice(choisi, 1)[0].tour();
  }
}

export function cachedPetite(src: string): string | undefined {
  return petites.get(src);
}

export function loadPetite(src: string, distance: () => number = () => 0): Promise<string> {
  const hit = petites.get(src);
  if (hit) return Promise.resolve(hit);
  const inflight = petitesEnCours.get(src);
  if (inflight) {
    // Asked again by a cell that has just mounted: the nearest one counts.
    const attend = file.find((f) => f.src === src);
    if (attend) {
      const avant = attend.distance;
      attend.distance = () => Math.min(avant(), distance());
    }
    return inflight;
  }

  const nee = generation;
  const perimee = () => {
    if (nee !== generation) throw new Error("another album is open");
  };
  const job = new Promise<void>((tour, non) => {
    file.push({ src, distance, tour, non });
    // Every image of the screen asks in the same breath: wait for all of them.
    queueMicrotask(avancer);
  })
    .then(async () => {
      try {
        const blob = await lireEnPetit(src, perimee);
        perimee();
        const url = URL.createObjectURL(blob);
        petites.set(src, url);
        if (petites.size > PETITES_MAX) {
          const [vieille, son] = petites.entries().next().value!;
          URL.revokeObjectURL(son);
          petites.delete(vieille);
        }
        return url;
      } finally {
        // The place of a closed album was already given back.
        if (nee === generation) {
          enTrain--;
          avancer();
        }
      }
    })
    .finally(() => {
      if (petitesEnCours.get(src) === job) petitesEnCours.delete(src);
    });
  petitesEnCours.set(src, job);
  return job;
}

/** Drop everything: called when another album is opened. */
export function resetThumbs() {
  generation++;
  for (const url of petites.values()) URL.revokeObjectURL(url);
  petites.clear();
  petitesEnCours.clear();
  enTrain = 0;
  for (const f of file.splice(0)) f.non(new Error("another album is open"));
  arreterOuvrier();
  for (const url of urls.values()) URL.revokeObjectURL(url);
  urls.clear();
  pending.clear();
  lumas.clear();
}

/**
 * What one thumbnail's luminance is worth, sampled once — two quantities,
 * because they answer two different questions and neither derives from the
 * other without a loss.
 *
 * `moyenne` is the exact mean of the unrounded luma. `DARK_MEAN_LUMA` was
 * measured against *that* number, so it is kept as it always was: a
 * threshold must not move because a histogram rounds.
 *
 * `histo` is the same samples in 256 bins. A réglage needs the distribution
 * and not its mean, because the mean of a corrected photograph is not the
 * correction of its mean — see `moyenneCorrigee`. A kilobyte per photo,
 * against a blob URL pool that holds whole images.
 */
type Luma = { moyenne: number; histo: Uint32Array };

// Keyed by src and never evicted. Raw pixels only: no corrected value ever
// enters this map, so « Rendre à l'original » gives the original badge back
// without waiting for a reload.
const lumas = new Map<string, Luma>();

/**
 * Sample a decoded thumbnail's luminance, once per photo. 0..255, mixed in
 * 601, the same quantity `analyze.rs::exposure_score` averages. Sampled on a
 * 64 px square: the engine works at 128, and the extra precision buys
 * nothing for a threshold no photo of the reference sets sits near.
 */
function lumaDe(src: string, img: HTMLImageElement): Luma | undefined {
  const seen = lumas.get(src);
  if (seen) return seen;
  if (!img.complete || !img.naturalWidth) return undefined;
  if (typeof document === "undefined") return undefined;
  const size = 64;
  const canvas = document.createElement("canvas");
  canvas.width = size;
  canvas.height = size;
  const ctx = canvas.getContext("2d", { willReadFrequently: true });
  if (!ctx) return undefined;
  ctx.drawImage(img, 0, 0, size, size);
  let sum = 0;
  const histo = new Uint32Array(256);
  try {
    const { data } = ctx.getImageData(0, 0, size, size);
    for (let i = 0; i < data.length; i += 4) {
      const y = 0.299 * data[i] + 0.587 * data[i + 1] + 0.114 * data[i + 2];
      sum += y;
      histo[Math.round(y)] += 1;
    }
  } catch {
    return undefined; // a tainted canvas is not worth an exception
  }
  const out = { moyenne: sum / (size * size), histo };
  lumas.set(src, out);
  return out;
}

/** Mean luminance of a decoded thumbnail, 0..255: what the photograph is,
 *  before any adjustment. */
export function meanLuma(src: string, img: HTMLImageElement): number | undefined {
  return lumaDe(src, img)?.moyenne;
}

/** The same sampling, kept as a distribution: what an adjustment needs. */
export function histoLuma(
  src: string,
  img: HTMLImageElement,
): Uint32Array | undefined {
  return lumaDe(src, img)?.histo;
}

/**
 * The mean luminance a photograph will print at, once its réglage is burnt
 * in: the transfer applied bin by bin, then averaged. Never the transfer of
 * the mean.
 *
 * The two are not the same because the transfer clamps. Between its clamps
 * it is affine — exposure scales, contrast pivots around 0,5 — and an affine
 * function does commute with an average; it is the clipping at each end that
 * breaks it. Which is exactly the case that matters here: lifting a night
 * shot crushes its highlights against 1, and the mean of the clipped
 * photograph is lower than the mean the affine part predicts. Averaging
 * first would report a photograph nobody will print.
 *
 * The transfer is mono-channel and runs on the sampled 601 luma, while `nb`
 * greys in 709. For a colour photograph that is an approximation — a LUT per
 * channel then mixed is not the transfer of the mix — exact on greys,
 * monotonic everywhere. The badge is a threshold, not a measurement, and
 * `DARK_MEAN_LUMA` was measured under these coefficients: harmonising them
 * would move a measured threshold, not fix anything. `nb` itself is
 * therefore not in the formula, which is first-order right — greying
 * preserves the luminance it is a mix of.
 */
export function moyenneCorrigee(histo: Uint32Array, r: Reglage): number {
  let somme = 0;
  let n = 0;
  for (let k = 0; k < 256; k++) {
    const cases = histo[k];
    if (cases === 0) continue;
    n += cases;
    somme += cases * transfert(k / 255, r.expo, r.contraste);
  }
  return n === 0 ? 0 : (somme / n) * 255;
}
