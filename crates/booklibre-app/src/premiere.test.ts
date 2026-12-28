import { describe, expect, it } from "vitest";
import { PT_MM, type Album, type Cover } from "./album";
import { famillesPremiere, premiere, reduire } from "./premiere";

const large = (n: number) => (pt: number) => n * pt * 0.2;
const panneau = { x: 0, y: 0, w: 210, h: 210 };
const poser = (c: Partial<Cover>) => {
  const cover = { title: "Corse", ...c };
  return premiere(panneau, cover, large(cover.title.length), large((cover.subtitle ?? "").length));
};

describe("la mise en place de la première", () => {
  it("réduit un titre trop long à la place entre les retraits", () => {
    expect(reduire(26, 210, large(5))).toBe(26);
    for (const w of [148, 210, 300]) {
      expect(large(64)(reduire(26, w, large(64)))).toBeCloseTo(Math.min(w * 0.82, 64 * 26 * 0.2), 9);
    }
  });
  it("sans réglage, garde les corps et l'écart du format", () => {
    const p = poser({ subtitle: "Été" });
    expect([p.titrePt, p.sousTitrePt]).toEqual([26, 12]);
    expect(p.titreY - p.sousTitreY).toBeCloseTo(26 * PT_MM * 1.25, 9);
    expect(p.sousTitreY).toBeCloseTo(18.9, 9);
  });
  it("un grand sous-titre pousse le titre, et ne descend pas dans la marge", () => {
    const nu = poser({ subtitle: "Été" });
    const p = poser({ subtitle: "Été", subtitle_taille_pt: 48 });
    expect(p.titreY - p.sousTitreY).toBeGreaterThan(48 * PT_MM);
    expect(p.sousTitreY).toBeGreaterThan(nu.sousTitreY);
  });
  it("tient une taille de fichier dans ses bornes", () => {
    expect(poser({ title_taille_pt: 900 }).titrePt).toBe(120);
    expect(poser({ title_taille_pt: 1 }).titrePt).toBe(10);
  });
});

describe("les faces de la première", () => {
  const face = (nom: string) => ({ fichier: `objet-${nom}.ttf`, postscript: nom, nom });
  it("le titre suit celle des titres, le sous-titre celle du livre", () => {
    const album = { title: "a", police_titres: face("Titres"), cover: { title: "a" } } as Album;
    expect(famillesPremiere(album).titre).toContain("Titres");
    expect(famillesPremiere(album).sousTitre).toBeUndefined();
    const cover = { title: "a", title_police: face("Lora"), subtitle_police: face("Inter") };
    const f = famillesPremiere({ ...album, cover });
    expect(f.titre).toContain("Lora");
    expect(f.sousTitre).toContain("Inter");
  });
});
