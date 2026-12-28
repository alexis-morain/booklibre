// La logique pure de l'écran « Nouvel album » : quels formats il offre, ce
// qu'il annonce du livre avant toute composition, et la photo qu'il montre en
// couverture. Rien ici ne lit le disque ni le moteur : les chiffres arrivent
// en arguments, ce qui garde l'estimation testable sans dossier.

import type { FormatPreset, Miniature } from "./bridge";

/** Les formats du moteur que Booklibre sait faire imprimer, dans l'ordre du
 *  moteur. Tant que la liste des imprimables n'est pas arrivée (`null`),
 *  tous restent : un écran sans carte serait pire qu'une carte de trop
 *  pendant quelques millisecondes. */
export function formatsOfferts(
  formats: FormatPreset[],
  imprimables: string[] | null,
): FormatPreset[] {
  if (imprimables === null) return formats;
  return formats.filter((f) => imprimables.includes(f.name));
}

/** Ce que le Composer pose en moyenne sur une planche, mesuré sur les jeux
 *  d'essai (`docs/app.md`, « La création ») : de 1,3 à 2,1, loin des 3,2 que
 *  son rythme vise, parce que deux vues trop proches ne partagent pas une
 *  planche. */
const PHOTOS_POSEES_PAR_PLANCHE = 1.6;

/** Les bornes du moteur (`build_album_from_folder`). */
export const PLANCHES_MIN = 8;
export const PLANCHES_MAX = 200;

/** Le livre qu'on propose d'abord : assez long pour un voyage, et le moins
 *  cher à la page sans devenir un pavé. */
const PLANCHES_CONSEILLEES = 48;
const PLANCHES_LONGUES = 72;
/** Vingt-quatre pages : le plus court des livres reliés. */
const PLANCHES_COURTES = 12;

/** Le plus de planches que ce dossier remplit. Le Composer en rend moins
 *  qu'on n'en demande quand les photos ne suivent pas. */
export function planchesPossibles(photos: number, parPlanche: number): number {
  return Math.min(PLANCHES_MAX, Math.max(PLANCHES_COURTES, Math.ceil(photos / parPlanche)));
}

/** La longueur proposée à qui ne choisit rien. */
export function planchesConseillees(photos: number, parPlanche: number): number {
  return Math.min(PLANCHES_CONSEILLEES, planchesPossibles(photos, parPlanche));
}

/** Un nombre de pages tapé, en planches ; `null` tant que ce n'en est pas un
 *  que le moteur prend. Un nombre impair compte la planche entière. */
export function pagesSaisies(texte: string): number | null {
  const n = Number(texte);
  if (!Number.isInteger(n) || n < PLANCHES_MIN * 2 || n > PLANCHES_MAX * 2) return null;
  return Math.ceil(n / 2);
}

export type Longueur = { role: "courte" | "conseillee" | "longue"; planches: number };

/** Une à trois longueurs pour ce dossier, de la plus courte à la plus longue,
 *  dont toujours la conseillée. Un choix que le dossier ne remplit pas, ou
 *  trop proche de la conseillée, ne s'offre pas. */
export function longueursOffertes(photos: number, parPlanche: number): Longueur[] {
  const possibles = planchesPossibles(photos, parPlanche);
  const conseillee = planchesConseillees(photos, parPlanche);
  const courte = Math.max(PLANCHES_COURTES, Math.round(conseillee / 2));
  const longue = Math.min(PLANCHES_LONGUES, possibles);
  return [
    ...(courte <= conseillee - 6 ? [{ role: "courte", planches: courte } as const] : []),
    { role: "conseillee", planches: conseillee },
    ...(longue >= conseillee + 12 ? [{ role: "longue", planches: longue } as const] : []),
  ];
}

export type Estimation = { photos: number; planches: number; pages: number };

/**
 * Ce que le livre portera, à la manière du Composer (`build.rs`) : un petit
 * dossier entre en entier, et sa longueur suit ses photos ; sinon les planches
 * demandées, dans la limite de ce que le dossier remplit. L'écran dit
 * « environ » : la curation et le découpage en chapitres déplacent les deux
 * chiffres de quelques unités.
 */
export function estimerLivre(e: {
  photos: number;
  petit: boolean;
  planches: number;
  parPlanche: number;
}): Estimation {
  if (e.photos <= 0) return { photos: 0, planches: 0, pages: 0 };
  if (e.petit) {
    const planches = Math.max(1, Math.ceil(e.photos / e.parPlanche));
    return { photos: e.photos, planches, pages: planches * 2 };
  }
  const planches = Math.min(e.planches, planchesPossibles(e.photos, e.parPlanche));
  const photos = Math.min(e.photos, Math.round(planches * PHOTOS_POSEES_PAR_PLANCHE));
  return { photos: arrondiDizaine(photos), planches, pages: planches * 2 };
}

/** À la dizaine la plus proche ; sous vingt le chiffre exact, qu'un arrondi
 *  rendrait faux du simple au double. */
export function arrondiDizaine(n: number): number {
  return n < 20 ? n : Math.round(n / 10) * 10;
}

/** La photo de la couverture proposée : la première paysage ou carrée, comme
 *  le Composer en choisit une (`build::photo_de_couverture`), sinon la
 *  première. Ce n'est pas celle que le Composer prendra : l'écran le dit. */
export function couvertureProposee(v: Miniature[]): Miniature | null {
  return v.find((x) => x.w >= x.h) ?? v[0] ?? null;
}
