// La file des réglages d'une carte (C-s4). Un réglage attend le moteur, qui
// donne le rapport du nouveau dessin, avant de s'écrire : deux gestes rapprochés
// se croiseraient, et le second écrirait par-dessus le premier. Ils passent donc
// un par un, et chacun repart de la carte que le précédent a écrite.
//
// **Un réglage ne vise que la carte du geste.** Un objet n'a pas d'identifiant :
// si, à son tour ou pendant l'attente, la carte n'est plus celle du geste ni
// ce que la file en a fait (un déplacement, une planche supprimée), rien ne dit que c'est la
// même. Le réglage s'abandonne plutôt que d'atterrir sur sa voisine.

import type { ReglagesCarte } from "./carte";
import { normaliserReglages } from "./edits";

/** Ce qu'un geste change, d'après les réglages du moment. */
export type Retouche = (r: ReglagesCarte) => Partial<ReglagesCarte> | Promise<Partial<ReglagesCarte>>;

export function fileDeReglages<O extends { reglages?: ReglagesCarte }>(o: {
  /** La carte d'aujourd'hui : le même objet tant que rien ne l'a changée. */
  lire: () => O;
  /** Le rapport du dessin avec ces réglages, demandé au moteur. */
  rapport: (objet: O, r: ReglagesCarte) => Promise<number | undefined>;
  /** Un pas d'annulation. Rend la carte écrite, que `lire` rend désormais. */
  ecrire: (objet: O, r: ReglagesCarte, rapport: number | undefined) => O | undefined;
  /** Un réglage n'a pas été écrit : l'affichage revient à la carte. */
  abandonner?: () => void;
}): (retouche: Retouche, depuis?: O) => Promise<void> {
  let file: Promise<void> = Promise.resolve();
  /** Ce que chaque carte est devenue par cette file. */
  const devenue = new WeakMap<O, O>();
  /** La carte d'aujourd'hui descend-elle de celle du geste ? Tout maillon vaut,
   *  pas seulement le dernier : ⌘Z rend l'objet d'avant, pas une copie. */
  const descend = (depuis: O, objet: O) => {
    for (let c: O | undefined = depuis; c; c = devenue.get(c)) if (c === objet) return true;
    return false;
  };
  const passer = async (retouche: Retouche, depuis: O) => {
    const objet = o.lire();
    if (!descend(depuis, objet)) return o.abandonner?.();
    const avant = normaliserReglages(objet.reglages);
    const suite = normaliserReglages({ ...avant, ...(await retouche(avant)) });
    const rapport = await o.rapport(objet, suite);
    if (o.lire() !== objet) return o.abandonner?.();
    const ecrite = o.ecrire(objet, suite, rapport);
    if (ecrite && ecrite !== objet) devenue.set(objet, ecrite);
  };
  /** `depuis` : la carte du début du geste, quand il a duré. */
  return (retouche, depuis = o.lire()) => {
    const tour = file.then(() => passer(retouche, depuis));
    file = tour.catch(() => {});
    return tour;
  };
}
