// La file des réglages d'une carte (C-s4). Un réglage attend le moteur, qui
// donne le rapport du nouveau dessin, avant de s'écrire : deux gestes rapprochés
// se croiseraient, et le second écrirait par-dessus le premier. Ils passent donc
// un par un, et chacun repart de la carte **telle qu'elle est** quand son tour
// vient. Si elle change pendant l'attente (⌘Z, un déplacement), la question est
// reposée au moteur avec la nouvelle.

import type { ReglagesCarte } from "./carte";
import { normaliserReglages } from "./edits";

/** Ce qu'un geste change, d'après les réglages du moment. */
export type Retouche = (r: ReglagesCarte) => Partial<ReglagesCarte> | Promise<Partial<ReglagesCarte>>;

/** Au-delà, la carte bouge sans cesse : le réglage s'abandonne. */
const ESSAIS = 8;

export function fileDeReglages<O extends { reglages?: ReglagesCarte }>(o: {
  /** La carte d'aujourd'hui : le même objet tant que rien ne l'a changée. */
  lire: () => O;
  /** Le rapport du dessin avec ces réglages, demandé au moteur. */
  rapport: (objet: O, r: ReglagesCarte) => Promise<number | undefined>;
  /** Un pas d'annulation. Au retour, `lire` rend la carte écrite. */
  ecrire: (objet: O, r: ReglagesCarte, rapport: number | undefined) => void;
}): (retouche: Retouche) => Promise<void> {
  let file: Promise<void> = Promise.resolve();
  const passer = async (retouche: Retouche) => {
    for (let k = 0; k < ESSAIS; k++) {
      const objet = o.lire();
      const avant = normaliserReglages(objet.reglages);
      const suite = normaliserReglages({ ...avant, ...(await retouche(avant)) });
      const rapport = await o.rapport(objet, suite);
      if (o.lire() !== objet) continue;
      o.ecrire(objet, suite, rapport);
      return;
    }
  };
  return (retouche) => {
    const tour = file.then(() => passer(retouche));
    file = tour.catch(() => {});
    return tour;
  };
}
