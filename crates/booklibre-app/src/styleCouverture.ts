// La taille et la police des trois textes de la couverture. Les mêmes règles
// pour chacun, sur l'ordinateur et sur iPhone ; retirer un réglage retire sa
// clé, pour qu'une couverture revenue à son état d'avant écrive l'`album.json`
// d'avant.

import { onGeometrie } from "./geometrie";
import {
  SUBTITLE_PT_AT_210,
  TITLE_PT_AT_210,
  type Cover,
  type Police,
} from "./album";
import { BACK_TAILLE_MAX_PT, BACK_TAILLE_MIN_PT, BACK_TEXT_PT_AT_210 } from "./quatrieme";

export type TexteCouverture = "titre" | "sousTitre" | "quatrieme";

const CLES = {
  titre: { police: "title_police", taille: "title_taille_pt" },
  sousTitre: { police: "subtitle_police", taille: "subtitle_taille_pt" },
  quatrieme: { police: "back_police", taille: "back_taille_pt" },
} as const;

/** Ce qu'une taille lue peut valoir, en points (hydraté de `cover.rs`). */
export const BORNES: Record<TexteCouverture, [number, number]> = {
  titre: [10, 120],
  sousTitre: [6, 60],
  quatrieme: [BACK_TAILLE_MIN_PT, BACK_TAILLE_MAX_PT],
};
onGeometrie(({ constantes: c }) => {
  BORNES.titre = [c.title_taille_min_pt, c.title_taille_max_pt];
  BORNES.sousTitre = [c.subtitle_taille_min_pt, c.subtitle_taille_max_pt];
});

/** Les tailles offertes, en points d'impression. */
export const TAILLES: Record<TexteCouverture, readonly number[]> = {
  titre: [14, 18, 22, 26, 32, 40, 48, 60, 72, 96, 120],
  sousTitre: [8, 10, 12, 14, 18, 24, 32, 40, 48, 60],
  quatrieme: [8, 9, 10, 10.5, 12, 14, 18, 24],
};

export const policeDe = (cover: Cover, quoi: TexteCouverture): Police | undefined =>
  cover[CLES[quoi].police];

/** La taille réglée, dans ses bornes ; rien quand elle suit le format. */
export function tailleReglee(cover: Cover, quoi: TexteCouverture): number | undefined {
  const t = cover[CLES[quoi].taille];
  if (typeof t !== "number" || !Number.isFinite(t)) return undefined;
  const [min, max] = BORNES[quoi];
  return Math.min(max, Math.max(min, t));
}

/** Celle que le format donne à qui ne règle rien. */
export const tailleDuFormat = (quoi: TexteCouverture, trimW: number): number =>
  ({ titre: TITLE_PT_AT_210, sousTitre: SUBTITLE_PT_AT_210, quatrieme: BACK_TEXT_PT_AT_210 })[quoi] *
  (trimW / 210);

/** La taille offerte juste au-dessus ou juste en dessous, ou rien au bout. */
export const tailleVoisine = (quoi: TexteCouverture, pt: number, sens: 1 | -1): number | null =>
  (sens === 1
    ? TAILLES[quoi].find((t) => t > pt + 1e-6)
    : [...TAILLES[quoi]].reverse().find((t) => t < pt - 1e-6)) ?? null;

/** `null` rend le texte à la police qu'il suivait. */
export function avecPolice(cover: Cover, quoi: TexteCouverture, police: Police | null): Cover {
  const { [CLES[quoi].police]: _, ...reste } = cover;
  return police ? { ...reste, [CLES[quoi].police]: police } : reste;
}

/** `null` rend le texte à la taille de son format. */
export function avecTaille(cover: Cover, quoi: TexteCouverture, pt: number | null): Cover {
  const { [CLES[quoi].taille]: _, ...reste } = cover;
  return pt === null ? reste : { ...reste, [CLES[quoi].taille]: pt };
}
