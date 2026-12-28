// Le cadrage à la main du panneau Carte (C-s4) : le contenu suit la main, et
// les bornes sont celles que le moteur et le serveur MCP tiennent.

import { describe, expect, it } from "vitest";
import { cadrageDeplace, cadrageZoome, presDe, sourceDe } from "./CartePanneau";

const KYOTO = { lat: 35, lon: 135.5, demi_km: 40 };

describe("le cadrage à la souris", () => {
  it("glisser vers la droite déplace le centre vers l'ouest", () => {
    const c = cadrageDeplace(KYOTO, 10, 0, 2);
    expect(c.lon).toBeLessThan(KYOTO.lon);
    expect(c.lat).toBe(KYOTO.lat);
    expect(c.demi_km).toBe(40);
  });

  it("glisser vers le bas déplace le centre vers le nord", () => {
    const c = cadrageDeplace(KYOTO, 0, 10, 2);
    expect(c.lat).toBeGreaterThan(KYOTO.lat);
    expect(c.lat - KYOTO.lat).toBeCloseTo(20 / 110.574, 2);
  });

  it("la latitude reste dans le Mercator et la longitude s'enroule", () => {
    expect(cadrageDeplace({ lat: 84, lon: 0, demi_km: 500 }, 0, 100, 50).lat).toBe(85);
    const c = cadrageDeplace({ lat: 0, lon: 179, demi_km: 500 }, -10, 0, 50);
    expect(c.lon).toBeGreaterThanOrEqual(-180);
    expect(c.lon).toBeLessThan(-170);
  });

  it("la molette rapproche et éloigne, dans ses bornes", () => {
    expect(cadrageZoome(KYOTO, 0.5).demi_km).toBe(20);
    expect(cadrageZoome(KYOTO, 1e-6).demi_km).toBe(1);
    expect(cadrageZoome(KYOTO, 1e6).demi_km).toBe(20000);
  });
});

describe("la source d'un objet carte", () => {
  it("photos ou plage d'étapes, sans le reste", () => {
    expect(sourceDe({ type: "carte", source: "photos", x: 0, y: 0, w: 1, h: 1 })).toEqual({ source: "photos" });
    expect(
      sourceDe({ type: "carte", debut: 2, fin: 5, x: 0, y: 0, w: 1, h: 1, reglages: { palette: "nuit" } }),
    ).toEqual({ debut: 2, fin: 5 });
  });
});

describe("autour de quoi chercher une ville", () => {
  const lieu = (id: string, lat: number, masque = false) => ({ id, nom: id, photos: 1, masque, lat, lon: 9 });

  it("les lieux que la carte montre", () => {
    expect(presDe([lieu("a", 42), lieu("b", 48, true)], KYOTO)).toEqual([[42, 9]]);
  });

  it("à défaut le centre du cadrage, sinon rien", () => {
    expect(presDe([lieu("b", 48, true)], KYOTO)).toEqual([[35, 135.5]]);
    expect(presDe([], undefined)).toEqual([]);
  });
});
