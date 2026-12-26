import { describe, expect, it } from "vitest";
import { centreDe, mesurer, planchePourRetoucher, rangPres } from "./enMain";

const CARRE = { page: [210, 210] as [number, number], planche: [426, 216] as [number, number] };

describe("la place du livre", () => {
  it("montre la couverture entière, et le bord de la première planche", () => {
    const m = mesurer({ l: 393, h: 420 }, CARRE.page, CARRE.planche);
    expect(m.couv.l).toBeLessThanOrEqual(393 * 0.72 + 1);
    expect(m.couv.h).toBeLessThanOrEqual(420);
    // Le bord gauche de la planche suivante, vu de la couverture.
    const bord = 393 / 2 + centreDe(1, m) - m.planche.l / 2;
    expect(bord).toBeLessThan(393 - 12);
    expect(bord).toBeGreaterThan(393 / 2 + m.couv.l / 2);
  });

  it("laisse dépasser la planche suivante, quel que soit le format", () => {
    for (const planche of [[426, 216], [426, 303], [600, 216]] as [number, number][]) {
      for (const h of [220, 420, 600]) {
        const m = mesurer({ l: 393, h }, [planche[0] / 2, planche[1]], planche);
        expect(m.planche.h).toBeLessThanOrEqual(h);
        const bord = 393 / 2 + centreDe(3, m) - centreDe(2, m) - m.planche.l / 2;
        expect(bord).toBeLessThan(393 - 10);
        expect(m.planche.l / m.planche.h).toBeCloseTo(planche[0] / planche[1], 1);
      }
    }
  });

  it("garde aux feuilles leur rapport dans une place minuscule ou nulle", () => {
    const m = mesurer({ l: 0, h: 0 }, CARRE.page, CARRE.planche);
    expect(m.couv).toEqual({ l: 0, h: 0 });
    expect(rangPres(0, m, 4)).toBe(0);
  });
});

describe("le rang sous les yeux", () => {
  const m = mesurer({ l: 393, h: 420 }, CARRE.page, CARRE.planche);
  it("est celui du centre le plus proche", () => {
    for (let r = 0; r <= 5; r++) {
      expect(rangPres(centreDe(r, m), m, 5)).toBe(r);
      expect(rangPres(centreDe(r, m) + 40, m, 5)).toBe(r);
    }
    expect(rangPres((centreDe(1, m) + centreDe(2, m)) / 2 + 5, m, 5)).toBe(2);
  });
  it("ne sort jamais du livre", () => {
    expect(rangPres(-300, m, 5)).toBe(0);
    expect(rangPres(1e6, m, 5)).toBe(5);
    expect(rangPres(1e6, m, 0)).toBe(0);
  });
});

describe("« Retoucher »", () => {
  const vide = { slots: [] };
  const photo = { slots: [{}] };
  it("ouvre la planche regardée, même sans photo", () => {
    expect(planchePourRetoucher(1, [vide, vide, photo])).toBe(1);
  });
  it("ouvre, depuis la couverture, la première planche qui a une photo", () => {
    expect(planchePourRetoucher(-1, [vide, vide, photo])).toBe(2);
    expect(planchePourRetoucher(-1, [vide])).toBe(0);
  });
  it("suit un album qui a perdu des planches", () => {
    expect(planchePourRetoucher(9, [photo, photo])).toBe(1);
  });
});
