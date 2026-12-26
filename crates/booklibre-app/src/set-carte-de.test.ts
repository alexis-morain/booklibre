// Un réglage de carte arrive après une attente : il vise la carte, pas son rang.

import { describe, expect, it } from "vitest";
import type { Album, Objet } from "./album";
import { setCarteDe } from "./edits";

const carte = (x: number): Objet => ({ x, y: 30, w: 80, h: 50, type: "carte", source: "photos" });

const album = (objets: Objet[]): Album =>
  ({ version: 8, title: "", trim_mm: { w: 210, h: 210 }, bleed_mm: 3, spreads: [{ template: "vide", slots: [], objets }] }) as Album;

describe("setCarteDe", () => {
  it("retrouve sa carte quand une autre, avant elle, a disparu", () => {
    const [a, b] = [carte(20), carte(250)];
    const apres = setCarteDe(album([b]), b, { palette: "nuit" });
    expect(apres.spreads[0].objets).toEqual([{ ...b, reglages: { palette: "nuit" } }]);
    void a;
  });

  it("une carte retirée entre-temps ne règle pas sa voisine", () => {
    const [a, b] = [carte(20), carte(250)];
    const avant = album([b]);
    expect(setCarteDe(avant, a, { palette: "nuit" })).toBe(avant);
  });
});
