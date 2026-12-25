// Ce qu'un texte du livre a de place, mesuré et jamais compté ; et la frappe
// que l'iPhone retrouve.

import { readFileSync } from "node:fs";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { Album, Slot, Spread } from "./album";
import { slotsFor, spreadGeometry } from "./album";
import fixture from "./geometrie.fixture.json";
import { Dump, setGeometrie } from "./geometrie";
import {
  boitePage,
  chapitrePossible,
  cibleDe,
  ecrireTexte,
  faireTenir,
  juger,
  legendePossible,
  lireTexte,
  nettoyer,
  placeDe,
  relireBrouillon,
  retenirBrouillon,
  SOUS_TITRE_PT_A_210,
  tient,
  TITRE_PT_A_210,
  type Cible,
  type Face,
} from "./textes";

setGeometrie(fixture as unknown as Dump);

/** Une demi-cadratine par unité UTF-16 : assez pour juger une règle. */
const face: Face = { mesure: (s, mm) => s.length * mm * 0.5, sur: 5 };
const trim = (fixture as unknown as { trim_mm: { w: number; h: number } }).trim_mm;
const bleed = (fixture as unknown as { bleed_mm: number }).bleed_mm;
const slot = (src: string, plus: Partial<Slot> = {}): Slot => ({ src, focal: [0.5, 0.5], ...plus });
const album = (spreads: Spread[], plus: Partial<Album> = {}) =>
  ({ version: 8, title: "Corse", trim_mm: trim, bleed_mm: bleed, spreads, ...plus }) as unknown as Album;
const duo = (plus: Partial<Slot> = {}) => album([{ template: "duo_paysage", slots: [slot("a", plus), slot("b")] }]);
const legende: Cible = { quoi: "legende", planche: 0, cell: 0 };

const LONGUE = "Le chemin des douaniers ".repeat(8).slice(0, 175);

describe("ce que l'écran ouvre", () => {
  it("la légende veut une photo, le reste non", () => {
    expect(cibleDe({ planche: 3, cell: null, outil: "legende" })).toBeNull();
    expect(cibleDe({ planche: 3, cell: 1, outil: "legende" })).toEqual({ quoi: "legende", planche: 3, cell: 1 });
    expect(cibleDe({ planche: 0, cell: null, outil: "titre" })).toEqual({ quoi: "titre" });
    expect(cibleDe({ planche: 0, cell: null, outil: "couverture" })).toBeNull();
  });

  it("cadre la ligne sous la photo, sans passer le pli", () => {
    const a = duo();
    const g = spreadGeometry(a);
    const r = slotsFor("duo_paysage", 2, g)[0];
    const p = placeDe(a, legende)!;
    expect(p.y).toBeGreaterThan(r.y + r.h);
    expect([p.x, p.w]).toEqual([r.x, r.w]);
    const c = placeDe(a, { quoi: "chapitre", planche: 0 })!;
    expect(c.x < g.w / 2 ? c.x + c.w < g.w / 2 : c.x + c.w < g.w).toBe(true);
    expect(placeDe(a, { quoi: "titre" })).toBeNull();
  });
});

describe("une légende", () => {
  it("a la largeur de sa case, pas un nombre de signes", () => {
    const a = duo();
    const place = slotsFor("duo_paysage", 2, spreadGeometry(a))[0].w;
    const parLettre = face.mesure("x", 7 * 0.352778);
    const juste = "x".repeat(Math.floor(place / parLettre));
    expect(tient(a, legende, juste, face)).toBe(true);
    expect(tient(a, legende, juste + "x", face)).toBe(false);
    expect(juger(a, legende, juste, face).reste).toBe(0);
  });

  it("compte la date que le livre ajoute après elle", () => {
    const place = slotsFor("duo_paysage", 2, spreadGeometry(duo()))[0].w;
    const juste = "x".repeat(Math.floor(place / face.mesure("x", 7 * 0.352778)));
    expect(tient(duo({ mention: "12 juin 2019" }), legende, juste, face)).toBe(false);
  });

  it("de 175 signes dit ce qui dépasse, et se ramène au dernier mot entier", () => {
    const a = duo();
    const v = juger(a, legende, LONGUE, face);
    expect(v.tient).toBe(false);
    expect(v.reste).toBeNull();
    expect(LONGUE.trim().endsWith(v.dehors)).toBe(true);
    const court = faireTenir(a, legende, LONGUE, face);
    expect(tient(a, legende, court, face)).toBe(true);
    expect(LONGUE.startsWith(court + " ")).toBe(true);
  });

  it("vide, tient, et quitte le fichier", () => {
    const a = duo({ caption: "Bonifacio" });
    expect(tient(a, legende, "  ", face)).toBe(true);
    expect(ecrireTexte(a, legende, "  ").spreads[0].slots[0].caption).toBeUndefined();
  });

  it("n'a pas de place sous une photo qui va au bord de la page", () => {
    expect(legendePossible(duo(), 0, 0)).toBe(true);
    const plein = Object.keys((fixture as unknown as { templates: object }).templates).find((nom) => {
      const g = spreadGeometry(duo());
      const r = slotsFor(nom, 1, g);
      return r.length === 1 && r[0].y + r[0].h >= g.h - 0.01;
    });
    expect(plein).toBeDefined();
    expect(legendePossible(album([{ template: plein!, slots: [slot("a")] }]), 0, 0)).toBe(false);
  });
});

describe("la frappe", () => {
  it("d'une ligne n'en garde qu'une ; celle d'une page garde les siennes", () => {
    expect(nettoyer(legende, " a\nb\r\n c ")).toBe("a b c");
    expect(nettoyer({ quoi: "page", planche: 0 }, "a\r\nb\n\n")).toBe("a\nb");
  });

  it("rendue telle quelle ne change rien, même avec des blancs au bord", () => {
    const a = duo({ caption: " Bonifacio " });
    expect(ecrireTexte(a, legende, " Bonifacio ")).toBe(a);
    const q = album([], { cover: { title: "Corse", back_text: "Fin.\n" } });
    expect(ecrireTexte(q, { quoi: "quatrieme" }, "Fin.\n")).toBe(q);
  });

  it("ne coupe pas un emoji en deux", () => {
    const famille = "👨‍👩‍👧";
    const court = faireTenir(duo(), legende, famille.repeat(60), face);
    expect(court.length % famille.length).toBe(0);
    expect(court).not.toBe("");
  });
});

describe("un chapitre", () => {
  it("s'arrête au pli ou à la marge", () => {
    const a = duo();
    const c: Cible = { quoi: "chapitre", planche: 0 };
    expect(tient(a, c, "Bastia", face)).toBe(true);
    expect(tient(a, c, "x".repeat(200), face)).toBe(false);
  });
  it("ne commence ni sur le faux-titre ni sur le colophon", () => {
    const a = album([
      { template: "garde", slots: [], text: "Corse" },
      { template: "duo_paysage", slots: [slot("a"), slot("b")] },
      { template: "colophon", slots: [], text: "Fin" },
    ]);
    expect([0, 1, 2, 3].map((i) => chapitrePossible(a, i))).toEqual([false, true, false, false]);
  });
});

describe("une page de texte", () => {
  const c: Cible = { quoi: "page", planche: 0 };
  const a = album([{ template: "texte", slots: [], text: "Un" }]);
  it("va à la ligne avant de perdre un mot", () => {
    const long = "mot ".repeat(60).trim();
    expect(tient(a, c, long, face)).toBe(false);
    const court = faireTenir(a, c, long, face);
    expect(court.replace(/\n/g, " ")).toBe(long);
    expect(tient(a, c, court, face)).toBe(true);
  });
  it("a un nombre de lignes", () => {
    const n = boitePage(spreadGeometry(a)).lignes;
    expect(tient(a, c, Array(n).fill("x").join("\n"), face)).toBe(true);
    expect(tient(a, c, Array(n + 1).fill("x").join("\n"), face)).toBe(false);
    expect(faireTenir(a, c, Array(n + 3).fill("x").join("\n"), face).split("\n")).toHaveLength(n);
  });
});

describe("la couverture", () => {
  const garde: Spread = { template: "garde", slots: [], text: "Corse\n\n2013" };
  it("nomme l'album avec elle tant qu'elle n'a pas son propre titre", () => {
    const a = ecrireTexte(album([garde], { cover: { title: "Corse" } }), { quoi: "titre" }, "Zażółć gęślą jaźń");
    expect([a.title, a.cover?.title, a.spreads[0].text]).toEqual([
      "Zażółć gęślą jaźń",
      "Zażółć gęślą jaźń",
      "Zażółć gęślą jaźń\n\n2013",
    ]);
  });
  it("garde le nom de l'album quand elle a le sien", () => {
    const a = ecrireTexte(album([garde], { cover: { title: "Un été" } }), { quoi: "titre" }, "مرحبا");
    expect([a.title, a.cover?.title, a.spreads[0].text]).toEqual(["Corse", "مرحبا", "مرحبا\n\n2013"]);
  });
  it("refuse un titre vide, et rend le fichier d'avant quand un texte s'efface", () => {
    const a = album([garde], { cover: { title: "Corse" } });
    expect(ecrireTexte(a, { quoi: "titre" }, " ")).toBe(a);
    for (const quoi of ["sousTitre", "quatrieme"] as const) {
      const b = ecrireTexte(a, { quoi }, "Juin");
      expect(lireTexte(b, { quoi })).toBe("Juin");
      expect(JSON.stringify(ecrireTexte(b, { quoi }, ""))).toBe(JSON.stringify(a));
    }
  });
  it("borne le titre à la boîte de la première, et la quatrième à ses lignes", () => {
    const a = album([garde], { cover: { title: "Corse" } });
    expect(tient(a, { quoi: "titre" }, "Corse", face)).toBe(true);
    expect(tient(a, { quoi: "titre" }, LONGUE, face)).toBe(false);
    expect(tient(a, { quoi: "quatrieme" }, LONGUE, face)).toBe(true);
    const trop = "Une ligne.\n".repeat(90);
    expect(tient(a, { quoi: "quatrieme" }, trop, face)).toBe(false);
    expect(tient(a, { quoi: "quatrieme" }, faireTenir(a, { quoi: "quatrieme" }, trop, face), face)).toBe(true);
  });
  it("a les corps du moteur", () => {
    const rs = readFileSync(new URL("../../booklibre-core/src/cover.rs", import.meta.url), "utf8");
    const lu = (nom: string) => Number(new RegExp(`const ${nom}: f64 = ([\\d.]+)`).exec(rs)?.[1]);
    expect(lu("TITLE_PT_AT_210")).toBe(TITRE_PT_A_210);
    expect(lu("SUBTITLE_PT_AT_210")).toBe(SOUS_TITRE_PT_A_210);
  });
});

describe("le brouillon", () => {
  const boite = new Map<string, string>();
  beforeEach(() => {
    boite.clear();
    vi.stubGlobal("sessionStorage", {
      getItem: (k: string) => boite.get(k) ?? null,
      setItem: (k: string, v: string) => void boite.set(k, v),
      removeItem: (k: string) => void boite.delete(k),
    });
  });
  it("revient au même texte du même album, et nulle part ailleurs", () => {
    retenirBrouillon("corse", duo(), legende, "Bonif");
    expect(relireBrouillon("corse", duo(), legende)).toBe("Bonif");
    expect(relireBrouillon("corse", duo(), { ...legende, cell: 1 })).toBeNull();
    expect(relireBrouillon("japon", duo(), legende)).toBeNull();
    retenirBrouillon("corse", duo(), legende, null);
    expect(relireBrouillon("corse", duo(), legende)).toBeNull();
  });
  it("vide reste un brouillon : on a tout effacé", () => {
    retenirBrouillon("corse", duo(), legende, "");
    expect(relireBrouillon("corse", duo(), legende)).toBe("");
  });
  it("illisible ou sans stockage, ne casse rien", () => {
    boite.set("iphone.brouillon", "{");
    expect(relireBrouillon("corse", duo(), legende)).toBeNull();
    vi.stubGlobal("sessionStorage", undefined);
    expect(() => retenirBrouillon("corse", duo(), legende, "x")).not.toThrow();
    expect(relireBrouillon("corse", duo(), legende)).toBeNull();
  });
  it("ne va ni à une autre photo, ni à un texte changé entre-temps", () => {
    retenirBrouillon("corse", duo(), legende, "Pour A");
    const permute = album([{ template: "duo_paysage", slots: [slot("b"), slot("a")] }]);
    expect(relireBrouillon("corse", permute, legende)).toBeNull();
    expect(relireBrouillon("corse", duo({ caption: "Autre" }), legende)).toBeNull();
    expect(relireBrouillon("corse", duo(), legende)).toBe("Pour A");
  });
});

it("la phrase d'un chapitre ne suit pas le rang quand la planche change", () => {
  const boite = new Map<string, string>();
  vi.stubGlobal("sessionStorage", {
    getItem: (k: string) => boite.get(k) ?? null,
    setItem: (k: string, v: string) => void boite.set(k, v),
    removeItem: (k: string) => void boite.delete(k),
  });
  const p = (s: string): Spread => ({ template: "solo", slots: [slot(s)] });
  const c: Cible = { quoi: "chapitre", planche: 1 };
  const avant = album([p("a"), p("b"), p("c")]);
  retenirBrouillon("corse", avant, c, "Pour B");
  expect(relireBrouillon("corse", avant, c)).toBe("Pour B");
  expect(relireBrouillon("corse", album([p("a"), p("c")]), c)).toBeNull();
  vi.unstubAllGlobals();
});

it("une page de droite ordinaire garde toute la largeur de sa case", () => {
  const r = slotsFor("duo_paysage", 2, spreadGeometry(duo()))[1];
  expect(placeDe(duo(), { ...legende, cell: 1 } as Cible)!.w).toBeCloseTo(r.w, 6);
});

describe("sous une photo à fond perdu", () => {
  const pleine = (n: number) => album([{ template: "g_v_p_b8", slots: Array.from({ length: n }, () => slot("a")) }]);
  it("la légende s'arrête à la marge, et ne commence jamais dans la coupe", () => {
    const a = pleine(2);
    const g = spreadGeometry(a);
    const rs = slotsFor("g_v_p_b8", 2, g);
    let vues = 0;
    rs.forEach((r, cell) => {
      const p = placeDe(a, { ...legende, cell } as Cible)!;
      expect(p.x + p.w).toBeLessThanOrEqual(g.w - g.margin + 1e-9);
      if (r.x < g.bleed) expect(legendePossible(a, 0, cell)).toBe(false);
      if (r.x < g.bleed || r.x + r.w > g.w - g.bleed) vues++;
    });
    expect(vues).toBeGreaterThan(0);
  });
});

it("un titre fait d'un signe invisible est vide", () => {
  const a = duo();
  expect(nettoyer({ quoi: "titre" }, "\u200B")).toBe("");
  expect(ecrireTexte(a, { quoi: "titre" }, " \u200B")).toBe(a);
});
