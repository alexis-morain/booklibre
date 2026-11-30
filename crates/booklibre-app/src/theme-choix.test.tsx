// Le choix du thème (T-s2), en rendu statique comme le reste du dépôt (ni jsdom
// ni testing-library) : les gestes sont des fonctions pures, testées dans
// `theme.test.ts` ; ici, que le groupe est un vrai groupe de radios, que
// chaque choix se nomme, que l'état est dit, en français et en anglais.

import { renderToStaticMarkup } from "react-dom/server";
import { afterEach, describe, expect, it } from "vitest";
import { setLangue, t } from "./i18n";
import type { Theme } from "./theme";
import { nomDuTheme, ThemeChoix } from "./ThemeChoix";

afterEach(() => setLangue("en"));

const T: Theme[] = [
  { id: "mariage", nom_fr: "Mariage", nom_en: "Wedding" },
  { id: "vacances", nom_fr: "Vacances", nom_en: "Holidays" },
];

const rendre = (choisi: string | null) =>
  renderToStaticMarkup(
    <ThemeChoix nom="g" themes={T} choisi={choisi} onChoisir={() => {}} apercu={(th) => <i>{th?.id ?? "aucun"}</i>} />,
  );

describe("le groupe de choix du thème", () => {
  it("offre « Sans thème » d'abord, puis chaque thème, en boutons radio d'un même groupe", () => {
    setLangue("fr");
    const html = rendre(null);
    expect(html).toContain('role="radiogroup"');
    expect(html.match(/type="radio"/g)).toHaveLength(3);
    expect(html.match(/name="g"/g)).toHaveLength(3);
    expect(html.indexOf("Sans thème")).toBeLessThan(html.indexOf("Mariage"));
    expect(html.indexOf("Mariage")).toBeLessThan(html.indexOf("Vacances"));
  });

  it("annonce l'état : un seul choix coché, « Sans thème » sans thème posé", () => {
    expect(rendre(null).match(/checked=""/g)).toHaveLength(1);
    const h = rendre("vacances");
    expect(h.match(/checked=""/g)).toHaveLength(1);
    // Le coché est celui de Vacances : son aria-label précède l'attribut.
    expect(h).toMatch(/aria-label="Holidays"[^>]*\/>|checked=""[^>]*aria-label="Holidays"/);
  });

  it("nomme chaque choix dans la langue de l'interface, aperçu compris", () => {
    setLangue("en");
    expect(nomDuTheme(T[0])).toBe("Wedding");
    expect(rendre(null)).toContain('aria-label="No theme"');
    setLangue("fr");
    expect(nomDuTheme(T[0])).toBe("Mariage");
    expect(rendre(null)).toContain('aria-label="Sans thème"');
    expect(rendre(null)).toContain("<i>mariage</i>");
  });

  it("ne dit « Colophon » nulle part dans ses chaînes", () => {
    for (const l of ["fr", "en"] as const) {
      setLangue(l);
      for (const cle of ["theme.titre", "theme.intro", "theme.aucun", "theme.aucun.note", "theme.pose", "theme.retire", "theme.densite", "erreur.theme", "setup.theme", "setup.theme.note"] as const) {
        const s = t(cle, { nom: "x", rythme: "x" });
        expect(s, `${l} ${cle}`).not.toMatch(/colophon/i);
        expect(s, `${l} ${cle}`).not.toBe(cle);
      }
    }
  });
});
