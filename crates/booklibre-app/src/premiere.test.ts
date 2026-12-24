import { describe, expect, it } from "vitest";
import { corpsPremiere, PT_MM } from "./album";

describe("le corps du titre de première", () => {
  const mesure = (n: number) => (mm: number) => n * mm * 0.5;
  it("garde la taille exacte d'un titre qui tient", () => {
    expect(corpsPremiere(26, 210, mesure(5))).toBe(26 * PT_MM);
    expect(corpsPremiere(26, 148, mesure(5))).toBe(26 * PT_MM * (148 / 210));
  });
  it("réduit un titre trop long à la place entre les retraits", () => {
    for (const w of [148, 210, 300]) {
      const mm = corpsPremiere(26, w, mesure(64));
      expect(mesure(64)(mm)).toBeCloseTo(w * 0.82, 9);
    }
  });
});
