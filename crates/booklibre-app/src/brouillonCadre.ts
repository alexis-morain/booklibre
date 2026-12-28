// La place d'une photo pendant son geste : montrée partout, écrite nulle part.
//
// Un magasin comme celui des réglages (`reglages.ts`) : la glissière vit dans
// le panneau, la photo sur la planche, et l'App entière n'a pas à se redessiner
// à chaque frémissement de la main. Relâcher écrit l'album une fois.

import { useSyncExternalStore } from "react";
import { avecCadreDePhoto, avecHabit, type Cadre } from "./cadre";
import type { Habit, Slot } from "./album";

/** Où est la photo tenue : la planche ouverte, ou l'une des deux couvertures. */
export type LieuDeCadre = "planche" | "premiere" | "quatrieme";
/** `null` : pleine. */
type Brouillon = { lieu: LieuDeCadre } & ({ cadre: Cadre | null } | { habit: Habit });

let brouillon: Brouillon | null = null;
const ecouteurs = new Set<() => void>();

/** `undefined` : le geste est fini, l'album reprend la main. */
export function poserBrouillonCadre(lieu: LieuDeCadre, cadre: Cadre | null | undefined) {
  if (cadre === undefined && brouillon?.lieu !== lieu) return;
  poser(cadre === undefined ? null : { lieu, cadre });
}

/** L'allure d'une photo de la planche pendant qu'une glissière la règle. */
export function poserBrouillonHabit(habit: Habit | undefined) {
  if (habit === undefined && !(brouillon && "habit" in brouillon)) return;
  poser(habit === undefined ? null : { lieu: "planche", habit });
}

function poser(b: Brouillon | null) {
  brouillon = b;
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
  return (slot) => {
    if (b?.lieu !== lieu) return slot;
    return "habit" in b ? avecHabit(slot, b.habit) : avecCadreDePhoto(slot, b.cadre);
  };
}
