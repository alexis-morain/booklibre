// La barre du haut ne doit jamais passer sur deux lignes ni faire chevaucher le
// titre (défaut vu à 900 px avec « Choisir un thème », sur #193). Pas de DOM dans
// les tests : on tient les règles de `styles.css` qui l'empêchent, et la mesure
// réelle est faite au navigateur (captures de la PR).
import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

const css = readFileSync(new URL("./styles.css", import.meta.url), "utf8").replace(/\/\*[\s\S]*?\*\//g, "");
/** Le corps de toutes les règles dont la liste de sélecteurs finit par `sel`. */
const regle = (sel: string): string =>
  [...css.matchAll(/([^{}]+)\{([^}]*)\}/g)]
    .filter((m) => m[1].trim().split(/\s*,\s*/).includes(sel))
    .map((m) => m[2])
    .join("\n");

describe("la barre du haut à 900 px", () => {
  it("garde les boutons sur une ligne, sans les écraser", () => {
    const r = regle(".bar > .bar-theme");
    expect(r).toMatch(/white-space:\s*nowrap/);
    expect(r).toMatch(/flex:\s*none/);
  });
  it("tronque le libellé du thème par des points de suspension", () => {
    const r = regle(".bar > .bar-theme");
    expect(r).toMatch(/max-width:/);
    expect(r).toMatch(/text-overflow:\s*ellipsis/);
    expect(r).toMatch(/overflow:\s*hidden/);
  });
  it("laisse le fil d'Ariane rétrécir et rogner, au lieu de déborder sur ses voisins", () => {
    const r = regle(".bar-fil");
    expect(r).toMatch(/overflow:\s*hidden/);
    expect(r).toMatch(/flex:\s*0 1 auto/);
  });
  it("rogne le chapitre avant le titre, et le titre avant la planche", () => {
    const force = (sel: string) => Number(regle(sel).match(/flex-shrink:\s*(\d+)/)?.[1]);
    expect(force(".bar-crumb")).toBeGreaterThan(100 * force(".bar-fil h1"));
    expect(force(".bar-crumb:last-child")).toBe(0);
    expect(regle(".bar-crumb:last-child")).toMatch(/max-width:\s*100%/);
  });
  it("plafonne le titre sur l'élément du fil, pas sur sa boîte", () => {
    expect(regle(".bar-fil h1")).toMatch(/max-width:\s*26ch/);
    expect(regle(".bar-titre-boite")).toMatch(/max-width:\s*100%/);
  });
});
