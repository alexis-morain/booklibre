// Un panneau qui s'ouvre depuis la colonne des propriétés y serait coupé :
// la colonne défile, donc tout ce qui en déborde est rogné. Le sélecteur de
// dispositions l'a été (#166), celui des ornements aussi. Les deux passent
// par ce crochet ; ailleurs (barre contextuelle, menu), le panneau garde sa
// position de CSS.

import { useEffect, useLayoutEffect, useState, type RefObject } from "react";
import {
  PANNEAU_LARGEUR_MAX,
  placerPanneau,
  styleFixeAGauche,
  type Boite,
  type PlacementPanneau,
} from "./popover";

export function usePanneauFixe(
  racine: RefObject<HTMLElement | null>,
  ouvert: boolean,
): React.CSSProperties | undefined {
  const [style, setStyle] = useState<React.CSSProperties | undefined>();
  useLayoutEffect(() => {
    const el = racine.current;
    if (!ouvert || !el?.closest(".props")) return setStyle(undefined);
    setStyle(styleFixeAGauche(el.getBoundingClientRect(), { w: window.innerWidth, h: window.innerHeight }));
  }, [ouvert, racine]);
  return style;
}

/**
 * Un panneau de choix (décor, fond de page) posé **tout entier dans la
 * fenêtre**, à toute taille : mesuré à la largeur qu'on lui donne, puis placé
 * par `placerPanneau` sous son ancre ou retourné au-dessus, avec un défilement
 * interne quand la fenêtre est plus petite que lui. Remplace `usePanneauFixe`
 * pour ces panneaux : celui-là ne bornait que la hauteur sous le bouton, et un
 * bouton posé en bas de la colonne ne laissait que 142 px.
 *
 * Le panneau est mesuré dans l'effet de mise en page, avant la peinture : il
 * naît caché, et n'apparaît qu'à sa place. Il se replace quand la fenêtre
 * change de taille.
 */
export function usePanneauPlace(
  panneau: RefObject<HTMLElement | null>,
  ancre: () => Boite | null,
  ouvert: boolean,
  options: { aDroite?: boolean; largeur?: number } = {},
): React.CSSProperties {
  const [taille, setTaille] = useState(() => ({ w: window.innerWidth, h: window.innerHeight }));
  const [place, setPlace] = useState<PlacementPanneau | null>(null);
  const largeurVoulue = options.largeur ?? PANNEAU_LARGEUR_MAX;
  const largeur = Math.min(largeurVoulue, taille.w - 16);

  useEffect(() => {
    if (!ouvert) return;
    const surTaille = () => setTaille({ w: window.innerWidth, h: window.innerHeight });
    window.addEventListener("resize", surTaille);
    return () => window.removeEventListener("resize", surTaille);
  }, [ouvert]);

  useLayoutEffect(() => {
    const el = panneau.current;
    const a = ancre();
    if (!ouvert || !el || !a) return setPlace(null);
    // Mesuré à sa largeur, sans plafond de hauteur : `scrollHeight` est la
    // hauteur que le contenu voudrait.
    // La fenêtre se relit à chaque ouverture : `taille` n'est qu'un déclencheur
    // de `resize`, et un panneau monté fermé n'en a rien vu.
    const fenetre = { w: window.innerWidth, h: window.innerHeight };
    const largeurNow = Math.min(largeurVoulue, fenetre.w - 16);
    el.style.width = `${largeurNow}px`;
    el.style.maxHeight = "none";
    const p = placerPanneau(a, { w: largeurVoulue, h: el.scrollHeight }, fenetre, {
      aDroite: options.aDroite,
    });
    // Le plafond est remis à la main : React saute une propriété dont la valeur
    // n'a pas changé entre deux rendus, et laisserait « none » en place.
    el.style.width = `${p.width}px`;
    el.style.maxHeight = `${p.maxHeight}px`;
    setPlace(p);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [ouvert, taille.w, taille.h, largeur, largeurVoulue, options.aDroite]);

  return {
    position: "fixed",
    right: "auto",
    bottom: "auto",
    width: place?.width ?? largeur,
    ...(place
      ? { left: place.left, top: place.top, maxHeight: place.maxHeight }
      : { left: 8, top: 8, visibility: "hidden" as const }),
  };
}
