import { describe, expect, it } from "vitest";
import { PIXELS_MAX, cleRaster, densiteTenue } from "./raster";

describe("la densité d'une page tirée", () => {
  it("sans rien demander, celle d'avant : l'écran, deux au plus", () => {
    expect(densiteTenue(1, 2, 393, 393)).toBe(1);
    expect(densiteTenue(3, 2, 393, 393)).toBe(2);
    expect(densiteTenue(0, 2, 393, 393)).toBe(1);
    // Même une page immense : l'ordinateur ne change pas.
    expect(densiteTenue(2, 2, 4000, 4000)).toBe(2);
  });

  it("à trois, la page agrandie prend celle de l'iPhone", () => {
    expect(densiteTenue(3, 3, 393, 393)).toBe(3);
  });

  it("mais jamais plus que ce qu'un canvas d'iOS sait tenir", () => {
    const d = densiteTenue(3, 3, 1600, 1600);
    expect(d).toBeLessThan(3);
    expect(d * 1600 * d * 1600).toBeLessThanOrEqual(PIXELS_MAX + 1);
  });

  it("une page dense et la même à plat ne se prennent pas l'une pour l'autre", () => {
    expect(cleRaster("album", 3, 1, 400, 3)).not.toBe(cleRaster("album", 3, 1, 400));
    expect(cleRaster("album", 3, 1, 400, 2)).toBe(cleRaster("album", 3, 1, 400));
  });
});
