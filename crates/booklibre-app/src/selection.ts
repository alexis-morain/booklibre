// Ce qui reste choisi quand l'album change d'un coup : Annuler, Rétablir, un
// geste de l'IA. La sélection tient tant que ce qu'elle montre est sur la
// planche, et tombe avec lui. Un indice seul ne suffit pas : une photo de moins
// devant elle, et il désigne la voisine.

import type { Album, Spread } from "./album";

type Livre = Pick<Album, "spreads">;

const porte = (l: Livre, src: string) => l.spreads.some((s) => s.slots.some((c) => c.src === src));

/** La planche `at` avant et après, ou `null` quand ce n'est plus la même. */
function memePlanche(avant: Livre, apres: Livre, at: number): [Spread, Spread] | null {
  const [a, b] = [avant.spreads[at], apres.spreads[at]];
  if (!a || !b) return null;
  if (a === b) return [a, b];
  // L'historique partage les planches qu'un geste n'a pas touchées : celle-ci
  // se retrouve ailleurs, ou une autre est venue à sa place.
  if (apres.spreads.includes(a) || avant.spreads.includes(b)) return null;
  // Réécrites toutes les deux : sans photo commune, une photo partie ou venue
  // d'ailleurs dans le livre dit que ce sont deux planches.
  if (
    !a.slots.some((s) => b.slots.some((c) => c.src === s.src)) &&
    (a.slots.some((s) => porte(apres, s.src)) || b.slots.some((s) => porte(avant, s.src)))
  )
    return null;
  return [a, b];
}

/** La case à garder choisie : celle de la même photo, sinon la même case dont
 *  la photo a été remplacée. */
export function caseSuivie(avant: Livre, apres: Livre, at: number, cell: number | null): number | null {
  const p = cell === null ? null : memePlanche(avant, apres, at);
  const src = p?.[0].slots[cell!]?.src;
  if (!p || src === undefined) return null;
  if (p[1].slots[cell!]?.src === src) return cell;
  const ou = p[1].slots.findIndex((s) => s.src === src);
  if (ou !== -1) return ou;
  // Remplacée, et non déplacée : l'ancienne n'est plus dans le livre, la
  // nouvelle n'y était pas.
  const neuve = p[1].slots[cell!]?.src;
  if (neuve === undefined || porte(apres, src) || porte(avant, neuve)) return null;
  return p[1].slots.length === p[0].slots.length ? cell : null;
}

/** L'objet libre à garder choisi : le même, sinon celui du même rang et de la
 *  même sorte, qui vient de changer. */
export function objetSuivi(avant: Livre, apres: Livre, at: number, index: number | null): number | null {
  const p = index === null ? null : memePlanche(avant, apres, at);
  const [a, b] = [p?.[0].objets ?? [], p?.[1].objets ?? []];
  const o = a[index ?? -1];
  if (!o) return null;
  const mots = JSON.stringify(o);
  if (b[index!] && JSON.stringify(b[index!]) === mots) return index;
  const ou = b.findIndex((x) => JSON.stringify(x) === mots);
  if (ou !== -1) return ou;
  return a.length === b.length && b[index!].type === o.type ? index : null;
}
