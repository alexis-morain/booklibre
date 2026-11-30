// Le focus revient d'où le menu contextuel l'a pris : mémorisé à l'ouverture du
// MENU (l'élément qui avait le focus, « Feuilleter » par exemple), pas au
// montage du panneau, où il ne reste que l'entrée de menu, déjà démontée.
import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { rendreLeFocus } from "./retourFocus";

const el = (connecte: boolean) => {
  const e = { isConnected: connecte, appele: 0, focus() { this.appele += 1; } };
  return e;
};

describe("rendreLeFocus", () => {
  it("rend le focus à un élément encore dans la page", () => {
    const e = el(true);
    expect(rendreLeFocus(e)).toBe(true);
    expect(e.appele).toBe(1);
  });
  it("ne fait rien d'un élément démonté ou absent", () => {
    const e = el(false);
    expect(rendreLeFocus(e)).toBe(false);
    expect(e.appele).toBe(0);
    expect(rendreLeFocus(null)).toBe(false);
  });
});

describe("App mémorise l'origine à l'ouverture du menu et la donne aux panneaux", () => {
  const src = readFileSync(new URL("./App.tsx", import.meta.url), "utf8");
  it("surMenu note document.activeElement", () => {
    expect(src).toMatch(/const surMenu = [\s\S]{0,400}origineMenu\.current = document\.activeElement/);
  });
  it("les deux panneaux au pointeur reçoivent cette origine", () => {
    expect(src.match(/origine=\{origineMenu\.current\}/g)?.length).toBe(2);
  });
});
