// Le choix du thème (T-s2), en rendu statique comme le reste du dépôt (ni jsdom
// ni testing-library) : les gestes sont des fonctions pures, testées dans
// `theme.test.ts` ; ici, que le groupe est un vrai groupe de radios, que
// chaque choix se nomme, que l'état est dit, en français et en anglais.

import { renderToStaticMarkup } from "react-dom/server";
import { afterEach, describe, expect, it } from "vitest";
import { setLangue, t } from "./i18n";
import type { Theme } from "./theme";
import { BoutonTheme, nomDuTheme, NoteCarnet, ThemeChoix } from "./ThemeChoix";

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
      for (const cle of ["theme.titre", "theme.intro", "theme.aucun", "theme.aucun.note", "theme.pose", "theme.retire", "erreur.theme", "creation.theme.titre", "creation.theme.intro", "creation.theme.aucun"] as const) {
        const s = t(cle, { nom: "x" });
        expect(s, `${l} ${cle}`).not.toMatch(/colophon/i);
        expect(s, `${l} ${cle}`).not.toBe(cle);
      }
    }
  });
});

// « Si je reprends un ancien album je ne peux pas modifier le thème » : le choix
// vivait dans un panneau nommé « Police », caché derrière la barre latérale
// (repliée sous 1180 px), et rien ne disait « thème » hors de lui. Il a
// désormais un bouton dans la barre du haut, sur tout album, qui dit le thème
// posé — ou qu'il n'y en a pas.
describe("le bouton Thème de la barre du haut", () => {
  const rendreBouton = (theme: string | undefined) =>
    renderToStaticMarkup(<BoutonTheme themeId={theme} themes={T} onClick={() => {}} />);

  it("dit le thème posé, dans la langue de l'interface", () => {
    setLangue("fr");
    expect(rendreBouton("vacances")).toContain("Thème : Vacances");
    setLangue("en");
    expect(rendreBouton("vacances")).toContain("Theme: Holidays");
  });

  it("sur un ancien album, sans thème, propose d'en choisir un", () => {
    setLangue("fr");
    expect(rendreBouton(undefined)).toContain("Choisir un thème");
    setLangue("en");
    expect(rendreBouton(undefined)).toContain("Choose a theme");
  });

  it("traite un nom que ce build ne connaît pas comme « pas de thème », sans l'écrire", () => {
    setLangue("fr");
    const h = rendreBouton("inconnu");
    expect(h).toContain("Choisir un thème");
    expect(h).not.toContain("inconnu");
  });

  it("est un bouton natif, nommé par son titre", () => {
    setLangue("fr");
    const h = rendreBouton(undefined);
    expect(h).toMatch(/^<button/);
    expect(h).toContain('title="Changer le thème et la police de cet album"');
  });
});

describe("la note du carnet", () => {
  it("dit que le carnet vient à la prochaine composition, et offre de recomposer", () => {
    setLangue("fr");
    const h = renderToStaticMarkup(<NoteCarnet onRecomposer={() => {}} />);
    expect(h).toContain("le carnet vient à la prochaine composition");
    expect(h).toContain("Recomposer pour l’avoir…");
    expect(h).toContain("<button");
    setLangue("en");
    const en = renderToStaticMarkup(<NoteCarnet onRecomposer={() => {}} />);
    expect(en).toContain("scrapbook look comes with the next composition");
    expect(en).toContain("Recompose to get it…");
  });
});
