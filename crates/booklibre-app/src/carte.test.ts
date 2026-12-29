// La carte dans la scène et dans les deux rendus (P-s5).
//
// La parité complète avec le moteur est celle de `parity.test.ts`, sur la
// fixture : un objet `carte` tourné y est posé exprès (planche 10, 23°), donc
// la boîte, l'angle et l'identité sont comparés au dump du moteur sur six
// formats. Ce fichier tient ce que la fixture ne peut pas dire : la forme de
// la boîte retournée, ce que `estLibre` accepte, et les attributs que le DOM
// pose, les mêmes valeurs que `peindreCarte` pose au canvas.

import { describe, expect, it } from "vitest";
import fixture from "./geometrie.fixture.json";
import sceneFixture from "./scene.fixture.json";
import { Album, Objet, Spread, spreadGeometry } from "./album";
import {
  ajouterCartes,
  attributsCalque,
  Calque,
  carteDe,
  cleReglages,
  DessinCarte,
  peindreCarte,
  setCartes,
} from "./carte";
import { Dump, setGeometrie } from "./geometrie";
import { estLibre, sceneOf } from "./scene";

setGeometrie(fixture as unknown as Dump);
const g = spreadGeometry({ trim_mm: fixture.trim_mm, bleed_mm: fixture.bleed_mm } as Album);
const mesure = (s: string, mm: number) => s.length * mm * 0.5;

const carte: Objet = { x: 120, y: 40, w: 84, h: 50.4, angle: 23, type: "carte", debut: 2, fin: 9 };
const planche: Spread = { template: "vide", slots: [], objets: [carte] };

describe("la carte dans la scène", () => {
  it("porte son identité, sa boîte retournée et son angle, sans dessin", () => {
    const [o] = sceneOf(planche, g, mesure).objects;
    expect(o.role).toEqual({ role: "carte", index: 0, debut: 2, fin: 9 });
    expect(o.angle).toBe(23);
    // Le repère moteur est en bas à gauche, celui de la scène en haut.
    expect(o.rect).toEqual({ x: 120, y: g.h - (40 + 50.4), w: 84, h: 50.4 });
    expect(estLibre(o.role)).toBe(true);
  });

  it("est dans la fixture du moteur avec le même angle et les mêmes plages", () => {
    const parFormat = Object.values(sceneFixture as unknown as Record<string, any[][]>);
    for (const scenes of parFormat) {
      const cartes = scenes.flatMap((s: any) => s.objects).filter((o: any) => o.role.role === "carte");
      expect(cartes).toHaveLength(1);
      expect(cartes[0].angle).toBe(23);
      expect([cartes[0].role.debut, cartes[0].role.fin]).toEqual([2, 9]);
    }
  });

  it("une plage sans dessin n'en a pas, et se retrouve par sa source", () => {
    setCartes([]);
    expect(carteDe({ debut: 2, fin: 9 })).toBeUndefined();
    setCartes([{ debut: 2, fin: 9, largeur_mm: 84, dessin: { viewbox: [0, 0, 100, 50], niveau: "monde", calques: [] } }]);
    expect(carteDe({ debut: 2, fin: 9 })?.viewbox[2]).toBe(100);
    expect(carteDe({ debut: 2, fin: 8 })).toBeUndefined();
    expect(carteDe({ source: "photos" })).toBeUndefined();
    setCartes([]);
  });
});

describe("ajouter un dessin d'essai", () => {
  it("remplace celui de la même carte à la même largeur, et garde les autres", () => {
    const d = (w: number, largeur_mm = 84) => ({
      debut: 2,
      fin: 9,
      largeur_mm,
      dessin: { viewbox: [0, 0, w, 50] as [number, number, number, number], niveau: "monde" as const, calques: [] },
    });
    setCartes([d(100), d(200, 180)]);
    ajouterCartes([d(300)]);
    expect(carteDe({ debut: 2, fin: 9 }, 84)?.viewbox[2]).toBe(300);
    expect(carteDe({ debut: 2, fin: 9 }, 180)?.viewbox[2]).toBe(200);
    setCartes([]);
  });
});

describe("la carte des photos dans la scène (C-s3b)", () => {
  const vue = (w: number): DessinCarte => ({ viewbox: [0, 0, w, 50], niveau: "region", calques: [] });

  it("porte sa source et ses réglages, et retrouve le dessin de la largeur la plus proche", () => {
    const photos: Objet = {
      x: 120, y: 40, w: 84, h: 50.4, type: "carte", source: "photos",
      reglages: { palette: "sepia" },
    };
    const [o] = sceneOf({ template: "vide", slots: [], objets: [photos] }, g, mesure).objects;
    expect(o.role).toEqual({ role: "carte", index: 0, source: "photos", reglages: { palette: "sepia" } });
    setCartes([
      { source: "photos", reglages: { palette: "sepia" }, largeur_mm: 84, dessin: vue(84) },
      { source: "photos", reglages: { palette: "sepia" }, largeur_mm: 180, dessin: vue(180) },
      { source: "photos", largeur_mm: 84, dessin: vue(1) },
    ]);
    if (o.role.role !== "carte") throw new Error("une carte");
    expect(carteDe(o.role, 84)?.viewbox[2]).toBe(84);
    expect(carteDe(o.role, 170)?.viewbox[2]).toBe(180);
    // Sans réglage : le dessin sans réglage, jamais celui d'une autre palette.
    expect(carteDe({ source: "photos" }, 84)?.viewbox[2]).toBe(1);
    setCartes([]);
  });

  it("lit un réglage écrit à sa valeur par défaut comme un réglage absent", () => {
    expect(cleReglages({ palette: "papier", taille_mm: 6, noms: true, lieux: {} })).toBe(cleReglages(undefined));
    expect(cleReglages({ noms: false })).not.toBe(cleReglages({}));
    expect(cleReglages({ relier: false })).not.toBe(cleReglages({}));
    expect(cleReglages({ lieux: { a: { masque: false } } })).toBe(cleReglages({}));
    expect(cleReglages({ cadre: false, echelle: false, ajoutes: [], ordre: [], trajet: { courbe: false } })).toBe(cleReglages({}));
    expect(cleReglages({ trajet: { pointille: false } })).not.toBe(cleReglages({}));
    expect(cleReglages({ lieux: { a: { cote: "gauche" } } })).not.toBe(cleReglages({}));
    expect(cleReglages({ ordre: ["a", "b"] })).not.toBe(cleReglages({ ordre: ["b", "a"] }));
    expect(cleReglages({ taille_mm: 9, palette: "nuit" })).toBe(cleReglages({ palette: "nuit", taille_mm: 9 }));
  });
});

describe("les noms et les numéros d'une carte des photos (C-s2)", () => {
  it("viennent du dessin du moteur, qui en reste le seul auteur", () => {
    setCartes([
      {
        source: "photos",
        largeur_mm: 180,
        dessin: {
          viewbox: [0, 0, 180, 100],
          niveau: "region",
          calques: [],
          textes: [{ role: "nom", texte: "Tokyo · 3", x: 40, y: 20, corps_mm: 3.2, encre: "#2f2a24" }],
          noms_tus: 1,
        },
      },
    ]);
    const d = carteDe({ source: "photos" });
    expect(d?.textes?.[0].texte).toBe("Tokyo · 3");
    expect(d?.noms_tus).toBe(1);
    setCartes([]);
  });

  it("une carte de voyage n'a aucun texte, et le canvas n'en écrit aucun", () => {
    const appels: string[] = [];
    const ctx = new Proxy({} as CanvasRenderingContext2D, {
      get: (_, nom) => (nom === "fillText" ? (t: string) => appels.push(t) : () => undefined),
      set: () => true,
    });
    const sans = { viewbox: [0, 0, 10, 10] as [number, number, number, number], niveau: "ville", calques: [] };
    peindreCarte(ctx, sans, { x: 0, y: 0, w: 10, h: 10 });
    expect(appels).toEqual([]);
    peindreCarte(
      ctx,
      { ...sans, textes: [{ role: "nom", texte: "Kyoto", x: 1, y: 2, corps_mm: 3, encre: "#000" }] },
      { x: 0, y: 0, w: 10, h: 10 },
    );
    expect(appels).toEqual(["Kyoto"]);
  });
});

describe("le fond détaillé d'une carte (K2)", () => {
  const dessin = {
    viewbox: [0, 0, 90, 180] as [number, number, number, number],
    niveau: "region",
    calques: [],
    image: "data:image/jpeg;base64,AAAA",
    textes: [{ role: "nom" as const, texte: "Corte", x: 1, y: 2, corps_mm: 3, encre: "#000" }],
  };
  const peindre = (image: (url: string) => CanvasImageSource | null) => {
    const appels: unknown[][] = [];
    const ctx = new Proxy({} as CanvasRenderingContext2D, {
      get: (_, nom) =>
        nom === "drawImage" || nom === "fillText"
          ? (...a: unknown[]) => appels.push([nom, ...a])
          : () => undefined,
      set: () => true,
    });
    peindreCarte(ctx, dessin, { x: 0, y: 0, w: 45, h: 90 }, "sans-serif", image);
    return appels;
  };

  it("l'image couvre la boîte du dessin, sous les noms", () => {
    const decodee = {} as CanvasImageSource;
    const demandees: string[] = [];
    const appels = peindre((url) => (demandees.push(url), decodee));
    expect(demandees).toEqual([dessin.image]);
    expect(appels[0]).toEqual(["drawImage", decodee, 0, 0, 90, 180]);
    expect(appels[1][0]).toBe("fillText");
  });

  it("tant qu'elle n'est pas décodée, le reste se peint sans elle", () => {
    expect(peindre(() => null).map((a) => a[0])).toEqual(["fillText"]);
  });

  it("le réglage distingue deux dessins, et son défaut ne s'écrit pas", () => {
    expect(cleReglages({ fond: "detaille" })).not.toBe(cleReglages({}));
    expect(cleReglages({ fond: "embarque" })).toBe(cleReglages({}));
  });
});

describe("les attributs d'un calque", () => {
  const base = { role: "x", chemins: [] };
  it("remplit sans trait, ou avec le contour de même encre qui recolle les moitiés", () => {
    const terre: Calque = { ...base, style: { style: "remplir" }, encre: "#f1ead8", contour_mm: 0.12 };
    expect(attributsCalque(terre)).toEqual({ fill: "#f1ead8", stroke: "#f1ead8", strokeWidth: 0.12 });
    expect(attributsCalque({ ...terre, contour_mm: undefined })).toEqual({ fill: "#f1ead8", stroke: "none" });
  });
  it("trace en mm du dessin, et pointille le vol", () => {
    const vol: Calque = {
      ...base,
      style: { style: "tracer", epaisseur_mm: 0.4, pointille: [1.2, 0.9] },
      encre: "#c0392b",
    };
    expect(attributsCalque(vol)).toEqual({
      fill: "none",
      stroke: "#c0392b",
      strokeWidth: 0.4,
      strokeDasharray: "1.2 0.9",
    });
    const sol = { ...vol, style: { style: "tracer" as const, epaisseur_mm: 0.5, pointille: null } };
    expect(attributsCalque(sol).strokeDasharray).toBeUndefined();
  });
});

describe("la palette d'une carte (C-s3a)", () => {
  it("le canvas pose l'encre de chaque calque dans l'ordre du dessin, la mer d'abord", () => {
    const remplis: string[] = [];
    let encre = "";
    const ctx = new Proxy({} as CanvasRenderingContext2D, {
      get: (_, nom) => (nom === "fill" ? () => remplis.push(encre) : () => undefined),
      set: (_, nom, v) => {
        if (nom === "fillStyle") encre = v as string;
        return true;
      },
    });
    const carre = {
      segments: [
        { op: "vers", x: 0, y: 0 },
        { op: "ligne", x: 10, y: 0 },
        { op: "ligne", x: 10, y: 10 },
        { op: "ferme" },
      ],
    };
    const nuit = {
      viewbox: [0, 0, 10, 10] as [number, number, number, number],
      niveau: "region",
      calques: [
        { role: "fond", style: { style: "remplir" as const }, encre: "#14213d", chemins: [carre] },
        { role: "terre", style: { style: "remplir" as const }, encre: "#25344f", chemins: [carre] },
      ] as unknown as Calque[],
      textes: [{ role: "nom" as const, texte: "Kyoto", x: 1, y: 1, corps_mm: 2, encre: "#f1f5f9" }],
    };
    globalThis.Path2D ??= class {} as unknown as typeof Path2D;
    peindreCarte(ctx, nuit, { x: 0, y: 0, w: 10, h: 10 });
    expect(remplis).toEqual(["#14213d", "#25344f"]);
    expect(encre).toBe("#f1f5f9");
    expect(attributsCalque(nuit.calques[0]).fill).toBe("#14213d");
  });
});
