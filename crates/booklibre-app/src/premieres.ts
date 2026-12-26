// Les couvertures de l'accueil (i4a) : la première que le moteur rend, une page
// de PDF dessinée une fois, gardée en petite image. Jamais un titre posé par
// l'interface : ce qu'on voit est ce qui s'imprimera.

import { accueilPremiere, type LigneAccueil } from "./bridge";
import { lib } from "./raster";

const MM = 25.4 / 72;

/** Le côté long d'une image gardée, en pixels : la couverture d'honneur, 168
 *  points, à trois pixels par point. */
const COTE_PX = 504;
/** La même tenue en main, au milieu de la page de l'album. */
export const COTE_EN_MAIN_PX = 1200;

/** La part de la page qui reste après la coupe : le fond perdu est le même sur
 *  les quatre bords, et il se déduit de la page et du format. */
export function coupeDeLaPremiere(page: [number, number], format: [number, number]) {
  const w = Math.min(1, format[0] / page[0]);
  const h = Math.min(1, format[1] / page[1]);
  return { x: (1 - w) / 2, y: (1 - h) / 2, w, h };
}

const gardees = new Map<string, Promise<string>>();
/** Une seule à la fois : dix albums ne lancent pas dix rendus du moteur. */
let file: Promise<unknown> = Promise.resolve();

async function dessiner(l: LigneAccueil, format: [number, number], cote: number): Promise<string> {
  const octets = await accueilPremiere(l.id);
  const pdfjs = await lib();
  const tache = pdfjs.getDocument({ data: new Uint8Array(octets) });
  try {
    const doc = await tache.promise;
    const page = await doc.getPage(1);
    const nue = page.getViewport({ scale: 1 });
    const coupe = coupeDeLaPremiere([nue.width * MM, nue.height * MM], format);
    const scale = cote / Math.max(nue.width * coupe.w, nue.height * coupe.h);
    const viewport = page.getViewport({
      scale,
      offsetX: -nue.width * coupe.x * scale,
      offsetY: -nue.height * coupe.y * scale,
    });
    const toile = document.createElement("canvas");
    toile.width = Math.round(nue.width * coupe.w * scale);
    toile.height = Math.round(nue.height * coupe.h * scale);
    const ctx = toile.getContext("2d");
    if (!ctx) throw new Error("canvas");
    await page.render({ canvas: toile, canvasContext: ctx, viewport }).promise;
    const image = await new Promise<Blob | null>((r) => toile.toBlob(r, "image/jpeg", 0.88));
    toile.width = toile.height = 0;
    if (!image) throw new Error("image");
    return URL.createObjectURL(image);
  } finally {
    void tache.destroy();
  }
}

/** Ce qui fait qu'une image gardée vaut encore. La vignette de la couverture
 *  peut arriver sans que l'album change (un dossier posé par Fichiers, qu'on
 *  ouvre une fois) : sans elle dans la clé, la première resterait sans photo. */
export const cleDeLaPremiere = (l: LigneAccueil) => `${l.id}|${l.modifie}|${l.vignette ? 1 : 0}`;

/** L'image d'un album, redemandée seulement quand sa première a changé. */
export function premiere(l: LigneAccueil, cote = COTE_PX): Promise<string> {
  const { format } = l;
  if (!format) return Promise.reject(new Error("format"));
  const version = cleDeLaPremiere(l);
  const cle = `${version}|${cote}`;
  const deja = gardees.get(cle);
  if (deja) return deja;
  for (const [autre, image] of gardees)
    if (autre.startsWith(`${l.id}|`) && !autre.startsWith(`${version}|`)) {
      gardees.delete(autre);
      void image.then(URL.revokeObjectURL, () => {});
    }
  const image = file.then(() => dessiner(l, format, cote));
  file = image.catch(() => {});
  gardees.set(cle, image);
  image.catch(() => gardees.delete(cle));
  return image;
}
