import { describe, expect, it } from "vitest";
import table from "../../booklibre-core/tests/contours.json";
import { CONTOURS, decoupe, cheminSvg, contientContour, lireContour, traceDe } from "./contour";

describe("le contour d'une photo", () => {
  it("retrouve la table du moteur", () => {
    expect(new Set(table.map((l) => l.nom))).toEqual(new Set(CONTOURS));
    for (const { nom, rect, points } of table) {
      const [x, y, w, h] = rect;
      const obtenu = traceDe(lireContour(nom)!, { x, y, w, h }).flatMap(([, ...p]) => p);
      expect(obtenu.length, nom).toBe(points.length);
      obtenu.forEach((p, i) => {
        expect(Math.abs(p[0] - points[i][0]), nom).toBeLessThan(2e-6);
        expect(Math.abs(p[1] - points[i][1]), nom).toBeLessThan(2e-6);
      });
    }
  });

  it("ignore un nom inconnu", () => {
    for (const n of ["", "Arche", "coin", null, undefined, 3]) expect(lireContour(n)).toBeNull();
  });

  it("laisse passer le clic dans le coin vide, bord compris", () => {
    const r = { x: 10, y: 20, w: 60, h: 140 };
    expect(contientContour("arche", r, 11, 21)).toBe(false);
    expect(contientContour("arche:bas", r, 11, 21)).toBe(true);
    expect(contientContour("arche", r, 40, 18)).toBe(false);
    expect(contientContour("arche", r, 40, 18, 3)).toBe(true);
    expect(contientContour("arche", r, 40, 90)).toBe(true);
  });

  it("se découpe en polygone, dans la fenêtre", () => {
    for (const c of CONTOURS) {
      const points = [...decoupe(c, 80, 60).matchAll(/(-?[\d.]+)(?:px|%)? (-?[\d.]+)(?:px|%)?/g)];
      expect(points.length).toBeGreaterThan(30);
      for (const [, x, y] of points) {
        expect(Number(x)).toBeGreaterThanOrEqual(-0.01);
        expect(Number(y)).toBeGreaterThanOrEqual(-0.01);
        expect(Number(x)).toBeLessThanOrEqual(100.01);
        expect(Number(y)).toBeLessThanOrEqual(100.01);
      }
    }
  });

  it("s'écrit en chemin SVG fermé", () => {
    const d = cheminSvg(traceDe("coin:hd", { x: 0, y: 0, w: 10, h: 10 }));
    expect(d).toMatch(/^M0 0L5 0C[\d. ]+L10 10L0 10L0 0Z$/);
  });
});
