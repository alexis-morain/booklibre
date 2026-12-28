// L'allure d'une photo au doigt : les crans, la feuille, l'endroit retrouvé.

import { renderToStaticMarkup } from "react-dom/server";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { Album } from "./album";
import { habillerPhoto } from "./edits";
import fixture from "./geometrie.fixture.json";
import { Dump, setGeometrie } from "./geometrie";
import { cranSuivant, HabitIphone } from "./HabitIphone";
import { setLangue } from "./i18n";
import { endroitValide } from "./retouche";

setGeometrie(fixture as unknown as Dump);
setLangue("fr");

const album = {
  version: 9,
  bleed_mm: 3,
  trim_mm: { w: 210, h: 210 },
  spreads: [{ template: "duo_paysage", slots: ["a", "b"].map((src) => ({ src, focal: [0.5, 0.5] })) }],
} as unknown as Album;
const rendu = (habit: object, propre = true) =>
  renderToStaticMarkup(<HabitIphone habit={habit} propre={propre} onHabiller={() => {}} />);

describe("cranSuivant", () => {
  it("avance d'un cran rond, depuis un demi aussi", () => {
    expect(cranSuivant(0, 1, -15, 15)).toBe(1);
    expect(cranSuivant(2.5, 1, -15, 15)).toBe(3);
    expect(cranSuivant(2.5, -1, -15, 15)).toBe(2);
    expect(cranSuivant(-2.5, -1, -15, 15)).toBe(-3);
  });
  it("s'arrête aux butées, et laisse revenir de plus loin", () => {
    expect(cranSuivant(15, 1, -15, 15)).toBeNull();
    expect(cranSuivant(0, -1, 0, 20)).toBeNull();
    expect(cranSuivant(30, 1, -15, 15)).toBeNull();
    expect(cranSuivant(30, -1, -15, 15)).toBe(29);
  });
});

describe("la place d'avant le rond", () => {
  afterEach(() => vi.unstubAllGlobals());
  it("survit à la page qu'iOS tue", async () => {
    const garde = new Map<string, string>();
    vi.stubGlobal("sessionStorage", {
      getItem: (k: string) => garde.get(k) ?? null,
      setItem: (k: string, v: string) => void garde.set(k, v),
    });
    const charger = async () => {
      vi.resetModules();
      (await import("./geometrie")).setGeometrie(fixture as unknown as Dump);
      return import("./edits");
    };
    const rond = (await charger()).habillerPhoto(album, 0, 0, { contour: "rond" });
    expect(rond.spreads[0].slots[0].cadre).toBeTruthy();
    const rendu = (await charger()).habillerPhoto(rond, 0, 0, null);
    expect(rendu.spreads[0].slots).toEqual(album.spreads[0].slots);
  });
});

describe("la feuille d'allure", () => {
  it("dit la forme, le sens de l'inclinaison et le bord", () => {
    const vu = rendu({ angle: -3, bord_mm: 4, contour: "arche" });
    expect(vu).toContain("3° vers la droite");
    expect(vu).toContain("4 mm");
    expect(vu).toMatch(/aria-label="Arche" aria-pressed="true"/);
    expect(vu.match(/aria-pressed="true"/g)).toHaveLength(1);
  });
  it("garde le focus à la butée, sans désactiver le bouton", () => {
    const vu = rendu({ angle: -15, bord_mm: 0 });
    expect(vu).not.toMatch(/ disabled/);
    expect(vu.match(/aria-disabled="true"/g)).toHaveLength(2);
  });
  it("ne propose de rendre l'allure que si la photo en a une", () => {
    expect(rendu({}, false)).not.toContain("Rendre");
    expect(rendu({})).toContain("Rendre");
  });
  it("se rouvre sur la même photo, et se ferme sans photo", () => {
    expect(endroitValide(album, { planche: 0, cell: 1, outil: "allure" }).outil).toBe("allure");
    expect(endroitValide(album, { planche: 0, cell: null, outil: "allure" }).outil).toBeNull();
  });
  it("un geste calculé deux fois, comme le fait la retouche, écrit la même chose", () => {
    const rond = habillerPhoto(album, 0, 0, { contour: "rond" });
    expect(habillerPhoto(album, 0, 0, { contour: "rond" })).toEqual(rond);
    habillerPhoto(rond, 0, 0, { contour: null });
    expect(habillerPhoto(rond, 0, 0, { contour: null }).spreads[0].slots).toEqual(album.spreads[0].slots);
  });
});
