import { afterEach, describe, expect, it } from "vitest";
import { setLangue } from "./i18n";
import { refusSupprimer } from "./StockageView";

afterEach(() => setLangue("fr"));

describe("un album que Stockage refuse d'effacer", () => {
  it("dit combien d'albums partiraient avec lui", () => {
    setLangue("fr");
    expect(refusSupprimer("refus-supprimer:dedans:1")).toMatch(/^Un autre album est rangé/);
    expect(refusSupprimer("refus-supprimer:dedans:12")).toMatch(/^12 autres albums/);
    setLangue("en");
    expect(refusSupprimer("refus-supprimer:dedans:1")).toMatch(/^Another album/);
    expect(refusSupprimer("refus-supprimer:dedans:3")).toMatch(/^3 other albums/);
  });

  it("dit qu'un sous-dossier ne se lit pas, avec la raison", () => {
    setLangue("fr");
    const phrase = refusSupprimer("refus-supprimer:illisible:accès refusé : x");
    expect(phrase).toMatch(/ne se lit pas/);
    expect(phrase).toContain("(accès refusé : x)");
  });

  it("laisse toute autre erreur telle quelle", () => {
    expect(refusSupprimer("suppression de corse : occupé")).toBe("suppression de corse : occupé");
  });
});
