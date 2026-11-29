import { afterEach, describe, expect, it } from "vitest";
import { lireCle } from "./stockage";

function poser(depart: Record<string, string>): Record<string, string> {
  const sac = { ...depart };
  (globalThis as { localStorage?: unknown }).localStorage = {
    getItem: (c: string) => sac[c] ?? null,
    setItem: (c: string, v: string) => {
      sac[c] = v;
    },
  };
  return sac;
}

afterEach(() => {
  delete (globalThis as { localStorage?: unknown }).localStorage;
});

describe("lireCle", () => {
  it("lit la clé neuve quand elle existe, sans toucher à l'ancienne", () => {
    const sac = poser({ "booklibre.langue": "en", "colophon.langue": "fr" });
    expect(lireCle("booklibre.langue", "colophon.langue")).toBe("en");
    expect(sac["colophon.langue"]).toBe("fr");
  });

  it("lit l'ancienne clé et la recopie sous le nouveau nom", () => {
    const sac = poser({ "colophon.langue": "fr" });
    expect(lireCle("booklibre.langue", "colophon.langue")).toBe("fr");
    expect(sac["booklibre.langue"]).toBe("fr");
    expect(sac["colophon.langue"]).toBe("fr");
  });

  it("rend null quand aucune des deux n'existe, ou sans stockage", () => {
    poser({});
    expect(lireCle("booklibre.langue", "colophon.langue")).toBeNull();
    delete (globalThis as { localStorage?: unknown }).localStorage;
    expect(lireCle("booklibre.langue", "colophon.langue")).toBeNull();
  });
});
