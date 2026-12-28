// La place d'une photo pendant son geste : montrée partout, écrite nulle part.
//
// Un magasin comme celui des réglages (`reglages.ts`) : la glissière vit dans
// le panneau, la photo sur la planche, et l'App entière n'a pas à se redessiner
// à chaque frémissement de la main. Relâcher écrit l'album une fois.

import { useSyncExternalStore } from "react";
import { avecCadreDePhoto, type Cadre } from "./cadre";
import type { Slot } from "./album";

/** Où est la photo tenue : la planche ouverte, ou l'une des deux couvertures. */
export type LieuDeCadre = "planche" | "premiere" | "quatrieme";
/** `null` : pleine. */
type Brouillon = { lieu: LieuDeCadre; cadre: Cadre | null };

let brouillon: Brouillon | null = null;
const ecouteurs = new Set<() => void>();

/** `undefined` : le geste est fini, l'album reprend la main. */
export function poserBrouillonCadre(lieu: LieuDeCadre, cadre: Cadre | null | undefined) {
  if (cadre === undefined && brouillon?.lieu !== lieu) return;
  brouillon = cadre === undefined ? null : { lieu, cadre };
  ecouteurs.forEach((f) => f());
}

const suivre = (f: () => void) => {
  ecouteurs.add(f);
  return () => void ecouteurs.delete(f);
};
const lire = () => brouillon;

/** La photo telle que le geste en cours la montre. */
export function useCadreEnGeste(lieu: LieuDeCadre): (slot: Slot) => Slot {
  const b = useSyncExternalStore(suivre, lire, lire);
  return (slot) => (b?.lieu === lieu ? avecCadreDePhoto(slot, b.cadre) : slot);
}
