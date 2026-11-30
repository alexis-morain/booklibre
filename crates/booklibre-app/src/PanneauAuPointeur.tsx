// Un panneau de choix ouvert au point d'un clic droit : la grille du décor, la
// palette du fond de la page. Le même placement que sous un bouton
// (`placerPanneau` : tout entier dans la fenêtre, défilement interne), fermé à
// Échap et au clic dehors. Il vivait dans `App.tsx` sous le nom
// `GrilleAuPointeur`, et mesurait un panneau qui se rétrécissait au bord droit
// de la fenêtre avant d'être rabattu : petit et coupé.
//
// **Au clavier** : le premier bouton prend le focus à l'ouverture (le menu
// contextuel qui l'a ouvert vient de rendre le sien), et Échap rend le focus à
// l'élément qui l'avait avant.

import { useEffect, useRef } from "react";
import { usePanneauPlace } from "./panneauFixe";
import { rendreLeFocus as rendre } from "./retourFocus";

export function PanneauAuPointeur({
  point,
  largeur,
  onFermer,
  rendreLeFocus = false,
  origine,
  children,
}: {
  point: { x: number; y: number };
  /** La largeur voulue du panneau, plafonnée par la fenêtre. */
  largeur?: number;
  onFermer: () => void;
  /** Rendre le focus d'où il venait quand le panneau disparaît, quel que soit
   *  le motif (Échap, choix). Faux pour le décor : après la pose, le focus reste
   *  au corps de la page pour que les flèches poussent l'objet. */
  rendreLeFocus?: boolean;
  /** L'élément qui avait le focus avant le menu qui a ouvert ce panneau. */
  origine?: HTMLElement | null;
  /** Le panneau : on lui passe sa référence et son style. */
  children: (ref: React.RefObject<HTMLDivElement | null>, style: React.CSSProperties) => React.ReactNode;
}) {
  const root = useRef<HTMLDivElement>(null);
  const panneau = useRef<HTMLDivElement>(null);
  const style = usePanneauPlace(
    panneau,
    () => ({ left: point.x, top: point.y, right: point.x, bottom: point.y }),
    true,
    { largeur },
  );

  // Le panneau naît caché, le temps d'être mesuré : un élément caché ne prend
  // pas le focus, il le reçoit donc une fois placé.
  const place = style.visibility !== "hidden";
  const retour = useRef<HTMLElement | null>(origine ?? (document.activeElement as HTMLElement | null));
  useEffect(
    () => () => {
      if (rendreLeFocus) rendre(retour.current);
    },
    [rendreLeFocus],
  );
  useEffect(() => {
    if (place) panneau.current?.querySelector<HTMLElement>("button")?.focus();
  }, [place]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      e.stopPropagation();
      onFermer();
      rendre(retour.current);
    };
    const onDown = (e: MouseEvent) => {
      if (!root.current?.contains(e.target as Node)) onFermer();
    };
    window.addEventListener("keydown", onKey, true);
    window.addEventListener("mousedown", onDown, true);
    return () => {
      window.removeEventListener("keydown", onKey, true);
      window.removeEventListener("mousedown", onDown, true);
    };
  }, [onFermer]);

  return <div ref={root}>{children(panneau, style)}</div>;
}
