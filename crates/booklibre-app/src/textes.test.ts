// Ce qu'un texte du livre a de place, mesuré et jamais compté ; et la frappe
// que l'iPhone retrouve.

import { beforeEach, describe, expect, it, vi } from "vitest";
import type { Album, Cover, Slot, Spread } from "./album";
import {
  CAPTION_SIZE_MM,
  MARGE_PLI_MM,
  PHOTO_CAPTION_SIZE_MM,
  PT_MM,
  slotsFor,
  spreadGeometry,
  SUBTITLE_PT_AT_210,
  TITRE_MAX,
} from "./album";
import fixture from "./geometrie.fixture.json";
import { reduire } from "./premiere";
import { Dump, setGeometrie } from "./geometrie";
import { sceneOf } from "./scene";
import {
  chapitrePossible,
  cibleDe,
  conclure,
  ecrireTexte,
  faireTenir,
  juger,
  legendePossible,
  lireTexte,
  nettoyer,
  placeDe,
  relireBrouillon,
  retenirBrouillon,
  tient,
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
    expect(p.x).toBe(r.x);
    expect(p.x + p.w).toBeCloseTo(g.w / 2 - MARGE_PLI_MM, 6);
    const c = placeDe(a, { quoi: "chapitre", planche: 0 })!;
    expect(c.x < g.w / 2 ? c.x + c.w < g.w / 2 : c.x + c.w < g.w).toBe(true);
    expect(placeDe(a, { quoi: "titre" })).toBeNull();
  });
});

describe("une légende", () => {
  it("a la largeur de sa case, pas un nombre de signes", () => {
    const a = duo();
    const place = placeDe(a, legende)!.w;
    const parLettre = face.mesure("x", 7 * 0.352778);
    const juste = "x".repeat(Math.floor(place / parLettre));
    expect(tient(a, legende, juste, face)).toBe(true);
    expect(tient(a, legende, juste + "x", face)).toBe(false);
    expect(juger(a, legende, juste, face).reste).toBe(0);
  });

  it("compte la date que le livre ajoute après elle", () => {
    const place = placeDe(duo(), legende)!.w;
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
    let n = 1;
    while (tient(a, c, Array(n + 1).fill("x").join("\n"), face)) n++;
    expect(n).toBeGreaterThan(10);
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
  it("réduit un titre long comme le livre, jusqu'à la borne du moteur", () => {
    const a = album([garde], { cover: { title: "Corse" } });
    expect(tient(a, { quoi: "titre" }, "x".repeat(TITRE_MAX), face)).toBe(true);
    expect(tient(a, { quoi: "titre" }, "x".repeat(TITRE_MAX + 1), face)).toBe(false);
    expect(tient(a, { quoi: "titre" }, "🌊".repeat(TITRE_MAX), face)).toBe(true);
    expect(juger(a, { quoi: "titre" }, "Corse", face).reste).toBe(TITRE_MAX - 5);
    const st: Cible = { quoi: "sousTitre" };
    const court = faireTenir(a, st, LONGUE, face);
    const mm = reduire(SUBTITLE_PT_AT_210 * (trim.w / 210), trim.w, (pt) => face.mesure(court, pt * PT_MM)) * PT_MM;
    expect(mm).toBeLessThan(SUBTITLE_PT_AT_210 * (trim.w / 210) * PT_MM);
    expect(mm).toBeGreaterThanOrEqual(PHOTO_CAPTION_SIZE_MM - 1e-6);
  });
  it("mesure un sous-titre à sa taille et dans sa face", () => {
    const st: Cible = { quoi: "sousTitre" };
    const vus: (string | undefined)[] = [];
    const f = {
      ...face,
      sousTitre: "Lora",
      mesure: (s: string, mm: number, famille?: string) => {
        vus.push(famille);
        return face.mesure(s, mm);
      },
    };
    const reste = (cover: Cover) => juger(album([garde], { cover }), st, "Été", f).reste!;
    // Trop grand, il se réduit jusqu'au même plancher : autant de lettres.
    expect(reste({ title: "a", subtitle_taille_pt: 48 })).toBe(reste({ title: "a" }));
    expect(new Set(vus)).toEqual(new Set(["Lora"]));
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

it("à droite, la légende part de la marge du pli et finit avec sa photo", () => {
  const r = slotsFor("duo_paysage", 2, spreadGeometry(duo()))[1];
  const g = spreadGeometry(duo());
  const p = placeDe(duo(), { ...legende, cell: 1 } as Cible)!;
  expect([p.x, p.x + p.w]).toEqual([g.w / 2 + MARGE_PLI_MM, expect.closeTo(r.x + r.w, 6)]);
});

it("ce que l'écran accepte s'imprime en entier, au corps plein, sur chaque gabarit", () => {
  let vues = 0;
  for (const [nom, par] of Object.entries((fixture as unknown as { templates: Record<string, { slots: unknown[] }> }).templates)) {
    const n = par.slots.length;
    if (n > 0) {
      const base = album([{ template: nom, slots: Array.from({ length: n }, (_, i) => slot(`p${i}`)) }]);
      const g = spreadGeometry(base);
      const cibles: Cible[] = [
        ...base.spreads[0].slots.map((_, cell): Cible => ({ quoi: "legende", planche: 0, cell })),
        { quoi: "chapitre", planche: 0 },
      ];
      for (const c of cibles) {
        if (c.quoi === "legende" ? !legendePossible(base, 0, c.cell) : !chapitrePossible(base, 0)) continue;
        const ecrit = ecrireTexte(base, c, faireTenir(base, c, "x".repeat(400), face));
        const o = sceneOf(ecrit.spreads[0], g, face.mesure).objects.find(
          (o) => o.role.role === "photo_caption" || o.role.role === "chapter_caption",
        );
        if (!o || (o.role.role !== "photo_caption" && o.role.role !== "chapter_caption")) continue;
        vues++;
        expect(o.role.sizeMm).toBeCloseTo(c.quoi === "legende" ? PHOTO_CAPTION_SIZE_MM : CAPTION_SIZE_MM, 9);
        const fin = o.role.at.x + face.mesure(o.role.text, o.role.sizeMm);
        expect(o.role.at.x).toBeGreaterThan(g.bleed);
        expect(fin).toBeLessThan(g.w - g.bleed);
        expect(o.role.at.x < g.w / 2 && fin > g.w / 2).toBe(false);
      }
    }
  }
  expect(vues).toBeGreaterThan(50);
});

it("un titre fait d'un signe invisible est vide", () => {
  const a = duo();
  expect(nettoyer({ quoi: "titre" }, "\u200B")).toBe("");
  expect(ecrireTexte(a, { quoi: "titre" }, " \u200B")).toBe(a);
});

describe("« OK » avant la réponse du moteur", () => {
  // La face écrit un signe absent dix fois plus étroit que le « ? » imprimé.
  const etroite: Face = { mesure: (s, mm) => [...s].reduce((n, c) => n + (c === "ж" ? 0.05 : 0.5), 0) * mm, sur: 5 };
  const texte = "ж".repeat(400);
  it("ne laisse pas passer un texte que ses signes absents rendent trop long", async () => {
    expect(tient(duo(), legende, texte, etroite)).toBe(true);
    const fin = await conclure(duo(), legende, texte, etroite, new Map(), async () => ["ж"]);
    expect(fin.ecrit).toBeNull();
    expect(fin.connus.get("ж")).toBe(true);
  });
  it("écrit les vrais signes quand ils tiennent, sans redemander ce qui est jugé", async () => {
    const absents = vi.fn(async () => ["ж"]);
    const un = await conclure(duo(), legende, "жж", etroite, new Map(), absents);
    const deux = await conclure(duo(), legende, "жжж", etroite, un.connus, absents);
    expect([un.ecrit, deux.ecrit, absents.mock.calls.length]).toEqual(["жж", "жжж", 1]);
  });
});
