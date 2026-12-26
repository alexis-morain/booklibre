// Un réglage de carte arrive après une attente : il vise la carte, pas son rang.

import { describe, expect, it } from "vitest";
import type { Album, Objet } from "./album";
import { duplicateSpread, setCarte, setCarteDe } from "./edits";
import fixture from "./geometrie.fixture.json";
import { Dump, setGeometrie } from "./geometrie";

setGeometrie(fixture as unknown as Dump);

const carte = (x: number): Objet => ({ x, y: 30, w: 80, h: 50, type: "carte", source: "photos" });

const album = (objets: Objet[]): Album =>
  ({ version: 8, title: "", trim_mm: { w: 210, h: 210 }, bleed_mm: 3, spreads: [{ template: "vide", slots: [], objets }] }) as Album;

describe("setCarteDe", () => {
  it("retrouve sa carte quand une autre, avant elle, a disparu", () => {
    const [a, b] = [carte(20), carte(250)];
    const apres = setCarteDe(album([b]), 0, b, { palette: "nuit" });
    expect(apres.spreads[0].objets).toEqual([{ ...b, reglages: { palette: "nuit" } }]);
    void a;
  });

  it("une carte retirée entre-temps ne règle pas sa voisine", () => {
    const [a, b] = [carte(20), carte(250)];
    const avant = album([b]);
    expect(setCarteDe(avant, 0, a, { palette: "nuit" })).toBe(avant);
  });

  it("sur une planche dupliquée, règle la copie et laisse l'original", () => {
    const deux = duplicateSpread(album([carte(20)]), 0);
    const apres = setCarteDe(deux, 1, deux.spreads[1].objets![0], { palette: "nuit" });
    expect(apres.spreads[0]).toBe(deux.spreads[0]);
    expect(apres.spreads[1].objets![0]).toMatchObject({ reglages: { palette: "nuit" } });
  });

  it("une planche déplacée pendant l'attente : la carte est retrouvée", () => {
    const c = carte(20);
    const a = album([c]);
    const plus = { ...a, spreads: [{ template: "vide", slots: [] }, ...a.spreads] } as Album;
    expect(setCarteDe(plus, 0, c, { palette: "nuit" }).spreads[1].objets![0]).toMatchObject({ reglages: { palette: "nuit" } });
  });
});

describe("une planche dupliquée", () => {
  it("ne partage aucun objet avec l'original : un réglage en route ne change pas d'exemplaire", () => {
    const deux = duplicateSpread(album([carte(20)]), 0);
    const [a, b] = deux.spreads.map((s) => s.objets![0]);
    expect(b).toEqual(a);
    expect(b).not.toBe(a);
    const sansCopie = { ...deux, spreads: [deux.spreads[0]] };
    expect(setCarteDe(sansCopie, 1, b, { palette: "nuit" })).toBe(sansCopie);
  });
});

describe("la surface d'une carte retenue par sa page", () => {
  it("masquer puis réafficher un lieu lui rend sa taille", () => {
    const pleine: Objet = { x: 220, y: 14, w: 188, h: 188, type: "carte", source: "photos" };
    let a = setCarte(album([pleine]), 0, 0, { noms: false }, 2.1);
    const large = a.spreads[0].objets![0];
    expect(large.w * large.h).toBeLessThan(188 * 188 * 0.6);
    a = setCarte(a, 0, 0, { noms: false, palette: "nuit" }, 2.1); // un réglage entre-temps
    a = setCarte(a, 0, 0, { palette: "nuit" }, 1);
    expect(a.spreads[0].objets![0].w).toBeCloseTo(188, 6);
  });
});
