// Où s'ouvre un popover ancré à un objet de la planche : la légende sous sa
// photo, les réglages d'un bloc sous le bloc. Position fixe, en pixels de la
// fenêtre, pour qu'il puisse pendre sous la feuille sans être coupé par elle.

/** Un rectangle droit à l'écran. */
export type Boite = { left: number; top: number; right: number; bottom: number };

/** L'écart entre l'objet et son popover, et entre le popover et la fenêtre. */
const ECART = 8;

/** La légende prend la largeur de sa case, entre 320 et 420 px : plus
 *  étroite, le champ ne se lit plus ; plus large, l'œil perd la case. */
export function largeurLegende(largeurCase: number, fenetre = Infinity): number {
  return Math.min(Math.max(320, Math.min(largeurCase, 420)), fenetre - 2 * ECART);
}

/** Sous l'objet, aligné sur son bord gauche ; au-dessus quand le bas est
 *  trop proche ; toujours dans la fenêtre.
 *
 *  `bas` est la limite qu'il ne doit pas franchir : le haut de la barre
 *  contextuelle (`basUtile`), pas le bas de la fenêtre. Mesuré avec #55 : un
 *  bloc posé bas ouvrait ses réglages par-dessus « Bloc de texte » et
 *  « Ornement ». */
export function placerSous(
  ancre: Boite,
  taille: { w: number; h: number },
  fenetre: { w: number; h: number },
  bas: number = fenetre.h,
): { left: number; top: number } {
  const left = Math.max(ECART, Math.min(ancre.left, fenetre.w - taille.w - ECART));
  const dessous = ancre.bottom + ECART;
  const top =
    dessous + taille.h + ECART > bas
      ? Math.max(ECART, ancre.top - taille.h - ECART)
      : dessous;
  return { left, top };
}

/** La bulle Légende : hors de la photo **et** de la légende imprimée, qu'on
 *  relit pendant qu'on l'écrit. Une photo qui prend toute la hauteur ne laisse
 *  de place ni dessous ni dessus : la bulle va au bout sans légende. */
export function placerLegende(
  photo: Boite,
  texte: Boite | null,
  taille: { w: number; h: number },
  fenetre: { w: number; h: number },
  bas: number = fenetre.h,
): { left: number; top: number } {
  const haut = Math.min(photo.top, texte?.top ?? Infinity);
  const fond = Math.max(photo.bottom, texte?.bottom ?? -Infinity);
  const p = placerSous({ ...photo, top: haut, bottom: fond }, taille, fenetre, bas);
  const couvre = texte && p.top < texte.bottom && p.top + taille.h > texte.top;
  return couvre ? { left: p.left, top: Math.max(ECART, bas - taille.h - ECART) } : p;
}

/** Un panneau qui s'ouvre vers la gauche depuis un bouton de la colonne de
 *  droite : sous le bouton, bord droit sur le sien, et pas plus haut que ce
 *  qui reste de la fenêtre. Position fixe : la colonne défile, et un panneau
 *  absolu y serait coupé à son bord gauche. */
export function placerAGauche(
  ancre: Boite,
  fenetre: { w: number; h: number },
): { top: number; right: number; maxHeight: number } {
  const top = ancre.bottom + 6;
  return { top, right: Math.max(ECART, fenetre.w - ancre.right), maxHeight: Math.max(120, fenetre.h - top - ECART) };
}

/** Le rectangle droit qui contient des points : l'emprise d'un objet tourné. */
export function enveloppe(points: { x: number; y: number }[]): Boite {
  const xs = points.map((p) => p.x);
  const ys = points.map((p) => p.y);
  return {
    left: Math.min(...xs),
    top: Math.min(...ys),
    right: Math.max(...xs),
    bottom: Math.max(...ys),
  };
}

/** Le haut de la barre contextuelle, à défaut le bas de la fenêtre : ce
 *  qu'un popover ne recouvre jamais. */
export function basUtile(): number {
  const barre = document.querySelector(".context-line");
  return barre ? barre.getBoundingClientRect().top : window.innerHeight;
}

/** Le style d'un panneau de la colonne des propriétés (dispositions,
 *  ornements) : fixe, posé par `placerAGauche`. En `absolute`, la colonne
 *  qui défile le coupait à son bord gauche. */
export function styleFixeAGauche(
  ancre: Boite,
  fenetre: { w: number; h: number },
): { position: "fixed"; bottom: "auto"; left: "auto"; top: number; right: number; maxHeight: number } {
  return { position: "fixed", bottom: "auto", left: "auto", ...placerAGauche(ancre, fenetre) };
}

/** La largeur et la hauteur qu'un panneau de choix (décor, fond de page)
 *  demande au plus, et la hauteur sous laquelle il cesse d'être lisible : en
 *  deçà, il prend la fenêtre entière plutôt que le reste d'un seul côté. */
export const PANNEAU_LARGEUR_MAX = 560;
export const PANNEAU_HAUTEUR_MAX = 560;
export const PANNEAU_HAUTEUR_LISIBLE = 300;

export type PlacementPanneau = { left: number; top: number; width: number; maxHeight: number };

/**
 * Où poser un panneau de choix, en pixels de la fenêtre, pour qu'il y tienne
 * **tout entier** à toute taille : sous son ancre (un bouton, ou le point d'un
 * clic droit), retourné au-dessus quand le dessous ne suffit pas, sur la
 * hauteur de la fenêtre quand aucun des deux ne donne une taille lisible. Il
 * défile en interne (`maxHeight`) au lieu de sortir.
 *
 * `voulu` est sa taille naturelle : sa largeur est rabattue sur celle de la
 * fenêtre, sa hauteur plafonnée. Le défaut d'avant était de laisser le CSS
 * trouver la place — sous un bouton posé en bas de la colonne il ne restait
 * que 142 px, et près du bord droit un panneau en position fixe se rétrécissait
 * à ce qui restait à sa droite.
 */
export function placerPanneau(
  ancre: Boite,
  voulu: { w: number; h: number },
  fenetre: { w: number; h: number },
  options: { aDroite?: boolean; bas?: number } = {},
): PlacementPanneau {
  const point = ancre.left === ancre.right && ancre.top === ancre.bottom;
  const ecart = point ? 0 : 6;
  const width = Math.min(voulu.w, PANNEAU_LARGEUR_MAX, fenetre.w - 2 * ECART);
  const gauche = options.aDroite ? ancre.right - width : ancre.left;
  const left = Math.max(ECART, Math.min(gauche, fenetre.w - ECART - width));

  const bas = options.bas ?? fenetre.h;
  const voulue = Math.min(voulu.h, PANNEAU_HAUTEUR_MAX, fenetre.h - 2 * ECART);
  // Deux régions, chacune bornée par la fenêtre : sous l'ancre, au-dessus.
  const dessousTop = Math.max(ECART, ancre.bottom + ecart);
  const dessus = Math.min(ancre.top - ecart, fenetre.h - ECART) - ECART;
  const dessousBas = bas - ECART;
  const dessous = dessousBas - dessousTop;
  const auDessus = (h: number) => Math.min(ancre.top - ecart, fenetre.h - ECART) - h;

  if (dessous >= voulue) return { left, top: dessousTop, width, maxHeight: voulue };
  if (dessus >= voulue) return { left, top: auDessus(voulue), width, maxHeight: voulue };
  const lisible = Math.min(voulue, PANNEAU_HAUTEUR_LISIBLE);
  const meilleur = Math.max(dessous, dessus);
  if (meilleur >= lisible) {
    return dessous >= dessus
      ? { left, top: dessousTop, width, maxHeight: dessous }
      : { left, top: auDessus(dessus), width, maxHeight: dessus };
  }
  const maxHeight = Math.min(voulue, fenetre.h - 2 * ECART);
  return { left, top: Math.max(ECART, Math.min(ancre.top, fenetre.h - ECART - maxHeight)), width, maxHeight };
}
