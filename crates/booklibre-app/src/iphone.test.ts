import { afterEach, beforeEach, describe, expect, it } from "vitest";
import type { Arrivage } from "./bridge";
import { setLangue } from "./i18n";
import {
  estIphone,
  faitsDeComposition,
  motifEnClair,
  nomCourt,
  noteDuTheme,
  phraseArrivage,
  relireArrivage,
  retenirArrivage,
} from "./iphone";
import { buildStage } from "./progression";

const LIGNES = [
  "scan: 20 photos",
  "analyze: 10/20",
  "analyze: 20/20",
  "dedup: 2 doublons",
  "chapters: 3 chapitres",
];

beforeEach(() => setLangue("fr"));
afterEach(() => setLangue("en"));

describe("les écrans de l'iPhone", () => {
  it("ne se montrent qu'à un iPhone", () => {
    expect(estIphone("Mozilla/5.0 (iPhone; CPU iPhone OS 18_7 like Mac OS X)")).toBe(true);
    expect(estIphone("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7)")).toBe(false);
  });

  it("disent ce qui est arrivé, sans inventer de date ni de lieu", () => {
    expect(phraseArrivage({ photos: 89, periode: "juin 2019", lieux: 4 })).toBe(
      "89 photos de juin 2019, sur 4 lieux.",
    );
    expect(phraseArrivage({ photos: 1, periode: "août 2024", lieux: 1 })).toBe(
      "1 photo d’août 2024.",
    );
    expect(phraseArrivage({ photos: 5, periode: null, lieux: 0 })).toBe("5 photos.");
  });

  it("traduisent leur motif et laissent passer la phrase du système", () => {
    expect(motifEnClair("format-non-lu")).toBe("format que Booklibre ne lit pas");
    expect(motifEnClair("Connexion perdue.")).toBe("Connexion perdue.");
  });

  it("cochent les faits quand le moteur les dit", () => {
    expect(faitsDeComposition(LIGNES.slice(0, 4))).toEqual({ chapitres: null, tri: false });
    expect(faitsDeComposition(LIGNES)).toEqual({ chapitres: 3, tri: true });
  });

  it("gardent le nom d'un format ou d'un thème inconnu sans mentir", () => {
    expect(nomCourt("carre-21")).toBe("Carré 21");
    expect(nomCourt("autre")).toBe("autre");
    expect(noteDuTheme("autre")).toBeNull();
    expect(noteDuTheme(null)).not.toBeNull();
  });
});

describe("un choix de photos", () => {
  const boite = new Map<string, string>();
  const ou = {
    getItem: (k: string) => boite.get(k) ?? null,
    setItem: (k: string, v: string) => void boite.set(k, v),
    removeItem: (k: string) => void boite.delete(k),
  };

  it("survit à un rechargement de la page, pas à la composition", () => {
    const a = { dossier: "/Photos/2019-06", photos: 20 } as Arrivage;
    expect(relireArrivage(ou)).toBeNull();
    retenirArrivage(a, ou);
    expect(relireArrivage(ou)).toEqual(a);
    retenirArrivage(null, ou);
    expect(relireArrivage(ou)).toBeNull();
  });

  it("illisible, se redemande", () => {
    ou.setItem("iphone.arrivage", "{");
    expect(relireArrivage(ou)).toBeNull();
  });
});

describe("la progression de la composition", () => {
  it("suit le compte des photos et ne recule jamais", () => {
    let avant = 0;
    for (let i = 0; i <= LIGNES.length; i += 1) {
      const { pct } = buildStage(LIGNES.slice(0, i));
      expect(pct).toBeGreaterThanOrEqual(avant);
      avant = pct;
    }
    expect(buildStage(LIGNES.slice(0, 2)).pct).toBeCloseTo(37.5);
  });
});
