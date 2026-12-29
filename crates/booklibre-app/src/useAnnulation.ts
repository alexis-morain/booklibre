// Annuler et Rétablir, avec la sélection qui suit (`selection.ts`).
//
// Chaque pas se dessine tout de suite (`flushSync`) : le ⌘Z du menu natif
// arrive hors de tout événement du DOM, React remettrait le rendu à plus tard,
// et un second ⌘Z ferait suivre la sélection depuis l'album d'avant.

import { useCallback } from "react";
import { flushSync } from "react-dom";
import type { Album } from "./album";
import type { Histoire } from "./pontIA";

type Options = {
  /** Le `setHist` de l'éditeur. */
  setHist: (f: (h: Histoire | null) => Histoire | null) => void;
  /** L'histoire telle que l'écran la montre (la dernière rendue). */
  courante: () => Histoire | null;
  /** Combien de pas l'historique garde. */
  cap: number;
  /** La sélection passe d'un album à l'autre. */
  suivre: (avant?: Album, apres?: Album) => void;
};

/** `courante`, `setHist` et `suivre` gardent leur identité d'un rendu à l'autre. */
export function useAnnulation({ setHist, courante, cap, suivre }: Options): { undo: () => void; redo: () => void } {
  const undo = useCallback(() => {
    flushSync(() => {
      suivre(courante()?.album, courante()?.past.slice(-1)[0]);
      setHist((h) => {
        if (!h || h.past.length === 0) return h;
        return {
          album: h.past[h.past.length - 1],
          past: h.past.slice(0, -1),
          future: [h.album, ...h.future],
        };
      });
    });
  }, [setHist, courante, suivre]);

  const redo = useCallback(() => {
    flushSync(() => {
      suivre(courante()?.album, courante()?.future[0]);
      setHist((h) => {
        if (!h || h.future.length === 0) return h;
        return {
          album: h.future[0],
          past: [...h.past.slice(-(cap - 1)), h.album],
          future: h.future.slice(1),
        };
      });
    });
  }, [setHist, courante, cap, suivre]);

  return { undo, redo };
}
