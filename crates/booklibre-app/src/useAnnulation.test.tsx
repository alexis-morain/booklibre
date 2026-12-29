// Deux ⌘Z avant que l'écran n'ait suivi : sur le Mac ils arrivent du menu, hors
// de tout événement du DOM, et React remet le rendu à plus tard.

import { useCallback, useRef, useState } from "react";
import { expect, it } from "vitest";
import type { Album, Spread } from "./album";
import { poserFauxDom } from "./faux-dom";
import type { Histoire } from "./pontIA";
import { caseSuivie } from "./selection";
import { useAnnulation } from "./useAnnulation";

const livre = (...noms: string[]) =>
  ({
    spreads: [{ template: "duo", slots: noms.map((n) => ({ src: n, focal: [0.5, 0.5] })) } as unknown as Spread],
  }) as Album;

type Vu = { h: Histoire | null; choisie: number | null; undo: () => void; redo: () => void };
const vu = {} as Vu;

function Editeur({ depart, choix }: { depart: Histoire; choix: number }) {
  const [h, setHist] = useState<Histoire | null>(depart);
  const [choisie, setChoisie] = useState<number | null>(choix);
  const ref = useRef(h);
  ref.current = h;
  const courante = useCallback(() => ref.current, []);
  const suivre = useCallback((avant?: Album, apres?: Album) => {
    if (avant && apres) setChoisie((c) => caseSuivie(avant, apres, 0, c));
  }, []);
  Object.assign(vu, { h, choisie }, useAnnulation({ setHist, courante, cap: 50, suivre }));
  return null;
}

const photoChoisie = () => vu.h!.album.spreads[0].slots[vu.choisie!]?.src;
const rendu = () => new Promise((r) => setTimeout(r, 20));

it("deux annulations puis deux rétablissements d'affilée gardent la même photo choisie", async () => {
  const conteneur = poserFauxDom();
  const { createRoot } = await import("react-dom/client");
  // c a reculé d'une case à chaque geste ; elle est choisie, en tête.
  const [premier, deuxieme, dernier] = [livre("a", "b", "c"), livre("a", "c", "b"), livre("c", "a", "b")];
  createRoot(conteneur).render(<Editeur depart={{ album: dernier, past: [premier, deuxieme], future: [] }} choix={0} />);
  await rendu();
  expect(photoChoisie()).toBe("c");

  vu.undo();
  vu.undo();
  await rendu();
  expect(vu.h!.album).toBe(premier);
  expect(photoChoisie()).toBe("c");

  vu.redo();
  vu.redo();
  await rendu();
  expect(vu.h!.album).toBe(dernier);
  expect(photoChoisie()).toBe("c");
});
