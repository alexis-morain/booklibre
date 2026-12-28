// La retouche sur iPhone n'a aucune règle d'édition à elle : ces épreuves
// tiennent ce qu'elle ajoute autour des gestes d'`edits.ts`.

import { beforeEach, describe, expect, it, vi } from "vitest";
import type { Album, Slot, Spread } from "./album";
import { ZOOM_MAX, ZOOM_MIN } from "./album";
import { swapPhotos } from "./edits";
import fixture from "./geometrie.fixture.json";
import { Dump, setGeometrie } from "./geometrie";
import {
  couperAuMilieu,
  endroitValide,
  type Endroit,
  glisser,
  memeCadre,
  nomDuPas,
  nommerPas,
  permuterEntre,
  plancheChangee,
  ramener,
  relireRetouche,
  retenirRetouche,
  zoomer,
  couvertureChangee,
  surLaCouverture,
} from "./retouche";

setGeometrie(fixture as unknown as Dump);

const slot = (src: string): Slot => ({ src, focal: [0.5, 0.5] });
const planche = (template: string, ...srcs: string[]): Spread => ({ template, slots: srcs.map(slot) });
const album = (...spreads: Spread[]) =>
  ({ version: 8, trim_mm: { w: 210, h: 210 }, spreads }) as unknown as Album;
const srcs = (a: Album) => a.spreads.map((s) => s.slots.map((x) => x.src));

const deux = () => album(planche("duo_paysage", "a", "b"), planche("duo_paysage", "c", "d"));

describe("permuterEntre", () => {
  it("échange deux photos de deux planches, sans toucher au reste", () => {
    const a = deux();
    expect(srcs(permuterEntre(a, { planche: 0, cell: 1 }, { planche: 1, cell: 0 }))).toEqual([
      ["a", "c"],
      ["b", "d"],
    ]);
    expect(srcs(a)).toEqual([["a", "b"], ["c", "d"]]);
  });

  it("ne fait rien si l'une des photos est déjà sur l'autre planche, dans les deux sens", () => {
    const a = album(planche("duo_paysage", "a", "b"), planche("duo_paysage", "a", "d"));
    expect(permuterEntre(a, { planche: 0, cell: 0 }, { planche: 1, cell: 1 })).toBe(a);
    expect(permuterEntre(a, { planche: 1, cell: 1 }, { planche: 0, cell: 0 })).toBe(a);
  });

  it("refuse une case qui n'existe pas et une planche avec elle-même", () => {
    const a = deux();
    expect(permuterEntre(a, { planche: 0, cell: 5 }, { planche: 1, cell: 0 })).toBe(a);
    expect(permuterEntre(a, { planche: 0, cell: 0 }, { planche: 0, cell: 1 })).toBe(a);
  });
});

describe("l'endroit", () => {
  it("garde la photo et l'outil quand l'album les porte encore", () => {
    const e = { planche: 1, cell: 1, outil: "recadrer" as const };
    expect(endroitValide(deux(), e)).toEqual(e);
  });

  it("lâche la photo et son outil quand une annulation les a retirés", () => {
    expect(endroitValide(deux(), { planche: 0, cell: 4, outil: "recadrer" })).toEqual({
      planche: 0,
      cell: null,
      outil: null,
    });
    // La planche d'avant n'est pas celle qu'on tenait : sa photo non plus.
    expect(endroitValide(deux(), { planche: 7, cell: 0, outil: "disposition" })).toEqual({
      planche: 1,
      cell: null,
      outil: "disposition",
    });
  });

  it("montre la première planche qui diffère", () => {
    const a = deux();
    expect(plancheChangee(a, swapPhotos(a, 1, 0, 1))).toBe(1);
    expect(plancheChangee(a, a)).toBeNull();
    expect(plancheChangee(a, { ...a, spreads: a.spreads.slice(0, 1) })).toBe(1);
  });
});

describe("la couverture", () => {
  const a = { title: "Corse", spreads: [{ template: "full1", slots: [] }] } as unknown as Album;

  it("se retouche avant la première planche, sans photo choisie", () => {
    expect(endroitValide(a, { planche: 9, cell: 2, outil: "titre" })).toEqual({
      planche: 0,
      cell: null,
      outil: "titre",
    });
    expect(surLaCouverture("quatrieme")).toBe(true);
    expect(surLaCouverture("legende")).toBe(false);
    expect(surLaCouverture(null)).toBe(false);
  });

  it("annuler un titre y ramène, annuler une planche non", () => {
    expect(couvertureChangee(a, { ...a, title: "Mer" })).toBe(true);
    expect(couvertureChangee(a, { ...a, cover: { title: "Mer" } } as Album)).toBe(true);
    expect(couvertureChangee(a, { ...a, spreads: [] })).toBe(false);
  });
});

describe("l'ajout choisi", () => {
  const objets = [
    { x: 0, y: 0, w: 9, h: 9, type: "texte", texte: "a", taille_pt: 12 },
    { x: 0, y: 0, w: 9, h: 9, type: "carte" },
    { x: 0, y: 0, w: 9, h: 9, type: "sticker", pack: "p", id: "i" },
  ];
  const a = { spreads: [{ slots: [{ src: "x" }], objets }, { slots: [] }] } as unknown as Album;
  const la = (e: Partial<Endroit>) => endroitValide(a, { planche: 0, cell: null, outil: null, ...e });

  it("l'écran de la carte ne s'ouvre que sur une carte, et se retrouve", () => {
    expect(la({ objet: 1, outil: "carte" }).outil).toBe("carte");
    expect(la({ objet: 0, outil: "carte" }).outil).toBeNull();
    expect(la({ outil: "carte" }).outil).toBeNull();
    // Une annulation a retiré la carte : l'écran s'en va avec elle.
    expect(la({ objet: 7, outil: "carte" }).outil).toBeNull();
  });

  it("se tient, une carte aussi, sauf ce qui n'est plus là", () => {
    expect(la({ objet: 0 }).objet).toBe(0);
    expect(la({ objet: 1 }).objet).toBe(1);
    expect(la({ objet: 1, outil: "reglages" }).outil).toBe("reglages");
    expect(la({ objet: 7 })).not.toHaveProperty("objet");
    expect(la({ planche: 9, objet: 0 })).not.toHaveProperty("objet");
  });

  it("ne se tient pas en même temps qu'une photo", () => {
    expect(la({ cell: 0, objet: 0 })).toEqual({ planche: 0, cell: 0, outil: null });
  });

  it("ferme ses réglages quand il s'en va, et n'écrit pas un autre texte à sa place", () => {
    expect(la({ objet: 7, outil: "reglages" }).outil).toBeNull();
    expect(la({ objet: 2, outil: "police" }).outil).toBeNull();
    expect(la({ objet: 2, outil: "reglages" }).outil).toBe("reglages");
    expect(la({ objet: 7, outil: "texteLibre" }).outil).toBeNull();
    expect(la({ outil: "texteLibre" }).outil).toBe("texteLibre");
  });
});

describe("la page tuée", () => {
  const garde = new Map<string, string>();
  beforeEach(() => {
    garde.clear();
    vi.stubGlobal("sessionStorage", {
      getItem: (k: string) => garde.get(k) ?? null,
      setItem: (k: string, v: string) => void garde.set(k, v),
      removeItem: (k: string) => void garde.delete(k),
    });
  });

  it("retrouve l'album, la planche et l'outil", () => {
    const endroit = { planche: 3, cell: 1, outil: "permuter" as const };
    retenirRetouche("corse", endroit);
    expect(relireRetouche()).toEqual({ album: "corse", endroit });
    const tenu = { planche: 3, cell: null, outil: "texteLibre" as const, objet: 2 };
    retenirRetouche("corse", tenu);
    expect(relireRetouche()?.endroit).toEqual(tenu);
    retenirRetouche("corse", null);
    expect(relireRetouche()).toBeNull();
  });

  it("ne se laisse pas tromper par un reste illisible", () => {
    for (const v of ["{", "3", '{"album":"a"}', '{"album":"a","endroit":{"planche":-1}}']) {
      garde.set("iphone.retouche", v);
      expect(relireRetouche()).toBeNull();
    }
    garde.set("iphone.retouche", '{"album":"a","endroit":{"planche":2,"cell":-4,"outil":"scier"}}');
    expect(relireRetouche()?.endroit).toEqual({ planche: 2, cell: null, outil: null });
  });
});

describe("le cadre", () => {
  // Une case carrée, une photo deux fois plus large : elle ne glisse qu'en x.
  const r = { x: 0, y: 0, w: 100, h: 100 };
  const c = { focal: [0.5, 0.5] as [number, number], zoom: 1 };

  it("suit le doigt, et seulement dans l'axe où il y a du jeu", () => {
    const g = glisser(c, r, 2000, 1000, 20, 20);
    expect(g.focal[0]).toBeCloseTo(0.4);
    expect(g.focal[1]).toBe(0.5);
    expect(glisser(c, r, 2000, 1000, -9999, 0).focal[0]).toBe(1);
  });

  it("ramène un point hors de portée au bord que l'image atteint", () => {
    expect(ramener({ focal: [0, 0.5], zoom: 1 }, r, 2000, 1000).focal[0]).toBeCloseTo(0.25);
    expect(ramener(c, r, 2000, 1000)).toEqual(c);
  });

  it("borne l'agrandissement", () => {
    expect(zoomer(c, 100).zoom).toBe(ZOOM_MAX);
    expect(zoomer(c, 0.01).zoom).toBe(ZOOM_MIN);
    expect(memeCadre(c, zoomer(c, 1))).toBe(true);
  });
});

it("un pas garde son nom sans rien écrire dans l'album", () => {
  const a = deux();
  const b = nommerPas(swapPhotos(a, 0, 0, 1), "permuter");
  expect(nomDuPas(b)).toBe("permuter");
  expect(nomDuPas(a)).toBeNull();
  expect(JSON.stringify(b)).toBe(JSON.stringify(swapPhotos(a, 0, 0, 1)));
});

it("un nom de fichier perd son milieu, jamais sa fin", () => {
  expect(couperAuMilieu("IMG_1.jpg")).toBe("IMG_1.jpg");
  const long = couperAuMilieu("PXL_20190612_180409123.PORTRAIT-01.COVER_retouche.jpg");
  expect([...long]).toHaveLength(26);
  expect(long).toMatch(/^PXL_.*….*\.jpg$/);
});
