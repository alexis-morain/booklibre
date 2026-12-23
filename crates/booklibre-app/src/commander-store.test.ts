import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

/**
 * C-s1 (plan du 15/12, D8) : l'édition Mac App Store commande aussi. Le
 * parcours Commander et la liste d'attente ne lisent jamais la saveur : ils
 * s'affichent dès que le shell rend un relais (`relais_livres`), et c'est
 * `mas.sh` qui décide d'en compiler un. L'aperçu et les tarifs, eux, restent
 * gardés par `saveurMas()` dans `bridge.ts` et `impression.ts`.
 */
const lire = (f: string) => readFileSync(new URL(`./${f}`, import.meta.url), "utf8");

describe("Commander dans l'édition App Store", () => {
  it.each(["CommandeView.tsx", "commande.ts", "EnvoiView.tsx", "envoi.ts"])(
    "%s ne lit pas la saveur",
    (f) => {
      const src = lire(f);
      expect(src).not.toMatch(/saveurMas|VITE_BOOKLIBRE_MAS/);
    },
  );

  it("les appels du relais ne lisent pas la saveur", () => {
    const src = lire("bridge.ts");
    const debut = src.indexOf("function relaisAppel");
    const fin = src.indexOf("export const relaisRelire");
    expect(debut).toBeGreaterThan(0);
    expect(fin).toBeGreaterThan(debut);
    const bloc = src.slice(debut, fin);
    // Les tarifs sont dans ce bloc mais gardés ailleurs (`impression.ts`).
    expect(bloc).not.toMatch(/saveurMas|VITE_BOOKLIBRE_MAS/);
  });

  it("l'aperçu reste hors de l'édition App Store", () => {
    const src = lire("bridge.ts");
    const i = src.indexOf("export async function apercuOffert");
    expect(src.slice(i, i + 200)).toContain("if (saveurMas()) return false;");
  });
});
