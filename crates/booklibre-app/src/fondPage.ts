// Ce que l'éditeur sait d'un fond de page (F-s2), sans écran : d'où viennent
// les teintes proposées, quels côtés s'offrent, ce que la palette montre comme
// posé. Le geste lui-même, lui, est `edits.ts::setFondDePage`.

import { Spread, SpreadGeometry, slotsFor } from "./album";
import { couleurValide } from "./couleur";
import type { CoteDuFond } from "./edits";

/**
 * La photo dont on tire les teintes d'une page : la plus grande case photo de
 * cette page ; à défaut, la plus grande de la planche (une page de texte ou
 * vide propose tout de même les couleurs de sa voisine) ; à défaut, rien. Une
 * case est de la page où tombe son centre, comme partout ailleurs
 * (`scene.ts::fondA`). « Les deux » regarde toute la planche.
 */
export function photoDeLaPage(
  spread: Spread,
  cote: CoteDuFond,
  g: SpreadGeometry,
): string | null {
  if (spread.slots.length === 0) return null;
  const cases = slotsFor(spread.template, spread.slots.length, g).map((r, i) => ({
    i,
    aire: r.w * r.h,
    gauche: r.x + r.w / 2 < g.w / 2,
  }));
  const plusGrande = (liste: typeof cases): number | null =>
    liste.reduce<{ i: number; aire: number } | null>(
      (m, c) => (m === null || c.aire > m.aire ? c : m),
      null,
    )?.i ?? null;
  const surLaPage =
    cote === "les-deux" ? cases : cases.filter((c) => c.gauche === (cote === "gauche"));
  const i = plusGrande(surLaPage) ?? plusGrande(cases);
  return i === null ? null : (spread.slots[i]?.src ?? null);
}

/**
 * Les côtés qu'une planche offre, dans l'ordre du sélecteur. Chez qui relie
 * page par page, la gauche de la première planche est collée dans la
 * couverture et ne s'imprime pas : elle n'offre que sa page de droite, et
 * « les deux » n'aurait pas de sens.
 */
export function cotesOfferts(
  index: number,
  reliure: { pages_simples: boolean } | null | undefined,
): CoteDuFond[] {
  return index === 0 && reliure?.pages_simples === true
    ? ["droite"]
    : ["gauche", "droite", "les-deux"];
}

/** « Les deux » quand il est offert, sinon l'unique page. */
export function cibleParDefaut(cotes: CoteDuFond[]): CoteDuFond {
  return cotes.includes("les-deux") ? "les-deux" : cotes[0];
}

function lu(brut: string | undefined): string | null {
  return brut && couleurValide(brut) ? brut.toLowerCase() : null;
}

/**
 * Le fond que la palette montre comme posé pour la cible : la couleur de la
 * page, `null` pour le blanc papier (absent ou illisible, comme au moteur).
 * Pour « les deux », la couleur commune ; `undefined` quand les deux pages
 * diffèrent : aucune pastille n'est alors pressée, la palette ne ment pas.
 */
export function fondDeLaCible(spread: Spread, cote: CoteDuFond): string | null | undefined {
  const g = lu(spread.fond_gauche);
  const d = lu(spread.fond_droite);
  if (cote === "gauche") return g;
  if (cote === "droite") return d;
  return g === d ? g : undefined;
}

/** Un fond est posé quelque part sur la planche. */
export function aUnFond(spread: Spread): boolean {
  return lu(spread.fond_gauche) !== null || lu(spread.fond_droite) !== null;
}
