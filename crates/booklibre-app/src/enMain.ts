// « Le livre en main » (la page d'un album sur iPhone), sa part pure : où se
// posent la couverture et les planches sur le rail, et laquelle on regarde.
// Rang 0 : la couverture ; rang k : la planche k - 1. Rien ici ne touche au
// DOM, `AlbumIphone.tsx` le dessine.

type Taille = { l: number; h: number };

/** Le vide entre deux feuilles. */
const ECART = 14;
/** Ce que la planche courante laisse de chaque côté : l'écart, puis le bord de
 *  la voisine, qui dit qu'il y a une suite. */
const COTE = 30;
/** La couverture tient une page : plus étroite, elle laisse voir davantage. */
const PART_COUVERTURE = 0.72;

export type Mesures = { couv: Taille; planche: Taille };

const tenir = ([w, h]: [number, number], l: number, max: number): Taille => {
  const k = Math.max(0, Math.min(l / w, max / h));
  return { l: Math.floor(w * k), h: Math.floor(h * k) };
};

/** Les deux tailles de feuille dans la place donnée. `page` et `planche` en
 *  millimètres. */
export function mesurer(
  place: Taille,
  page: [number, number],
  planche: [number, number],
): Mesures {
  return {
    couv: tenir(page, place.l * PART_COUVERTURE, place.h),
    planche: tenir(planche, place.l - 2 * COTE, place.h),
  };
}

/** Le centre d'une feuille sur le rail ; celui de la couverture est l'origine. */
export function centreDe(rang: number, m: Mesures): number {
  if (rang <= 0) return 0;
  return (m.couv.l + m.planche.l) / 2 + ECART + (rang - 1) * (m.planche.l + ECART);
}

/** Le pas d'une feuille à la suivante, vu de `rang`. */
export const pasDe = (rang: number, m: Mesures) => centreDe(Math.max(1, rang), m) - centreDe(Math.max(1, rang) - 1, m);

/** La feuille dont le centre est le plus proche. */
export function rangPres(pos: number, m: Mesures, dernier: number): number {
  const un = centreDe(1, m);
  const r = pos < un / 2 ? 0 : Math.max(1, Math.round((pos - un) / (m.planche.l + ECART)) + 1);
  return Math.max(0, Math.min(dernier, r));
}

/** La planche que « Retoucher » ouvre : celle qu'on regarde. Sur la couverture,
 *  qui a son bouton juste à côté, la première qui porte une photo. */
export function planchePourRetoucher(
  regardee: number,
  planches: readonly { slots: readonly unknown[] }[],
): number {
  if (regardee >= 0) return Math.min(regardee, planches.length - 1);
  return Math.max(0, planches.findIndex((s) => s.slots.length > 0));
}
