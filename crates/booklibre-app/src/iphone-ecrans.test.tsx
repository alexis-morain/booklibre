// Les écrans de l'iPhone en rendu statique, comme le reste du dépôt : de vrais
// groupes de radios, une jauge que VoiceOver lit, des échecs nommés.

import { renderToStaticMarkup } from "react-dom/server";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { setLangue } from "./i18n";
import { Absentes, Composition, Formats, Themes } from "./IphoneView";

beforeEach(() => setLangue("fr"));
afterEach(() => setLangue("en"));

describe("le format et le thème", () => {
  it("sont deux groupes de radios, un seul choix coché chacun", () => {
    const formats = renderToStaticMarkup(
      <Formats
        formats={[
          { name: "carre-21", label: "", w: 210, h: 210 },
          { name: "portrait-a4", label: "", w: 210, h: 297 },
        ] as never}
        choisi="carre-21"
        onChoisir={() => {}}
      />,
    );
    expect(formats).toContain('role="radiogroup" aria-label="Format"');
    expect(formats.match(/checked=""/g)).toHaveLength(1);
    expect(formats).toContain("A4 portrait");

    const themes = renderToStaticMarkup(
      <Themes
        themes={[{ id: "vacances", nom_fr: "Vacances", nom_en: "Holidays" }]}
        choisi={null}
        photos={[]}
        onChoisir={() => {}}
      />,
    );
    expect(themes.match(/type="radio"/g)).toHaveLength(2);
    expect(themes.indexOf("Sans thème")).toBeLessThan(themes.indexOf("Vacances"));
  });
});

describe("la composition", () => {
  const rendre = (lignes: string[], estDate = true) =>
    renderToStaticMarkup(
      <Composition
        lignes={lignes}
        photos={20}
        titre="Juin 2019"
        estDate={estDate}
        sousTitre="Carré 21 · Sans thème"
        onAnnuler={() => {}}
      />,
    );

  it("d'un album recomposé ne prétend pas avoir copié des photos", () => {
    const html = renderToStaticMarkup(
      <Composition
        lignes={[]}
        photos={null}
        titre="Corse"
        estDate={false}
        sousTitre="Carré 21 · Vacances"
        onAnnuler={() => {}}
      />,
    );
    expect(html).toContain("Corse");
    expect(html).not.toContain("Photos copiées");
    expect(html).not.toContain("Nouvel album");
  });

  it("se lit comme une progression et ne coche que ce qui est fait", () => {
    const html = rendre(["scan: 20 photos", "analyze: 10/20"]);
    expect(html).toContain('role="progressbar"');
    expect(html).toContain('aria-valuenow="38"');
    expect(html).toContain("Photos copiées dans l’app");
    expect(html).not.toContain("Rangées par date");
    expect(rendre(["chapters: 1 chapitres"])).toContain("1 chapitre<");
  });

  it("ne dit pas que le titre vient des dates quand il n'y en a pas", () => {
    expect(rendre([])).toContain("Le titre vient des dates");
    expect(rendre([], false)).not.toContain("Le titre vient des dates");
  });
});

describe("les photos absentes", () => {
  it("se nomment, avec leur motif", () => {
    expect(renderToStaticMarkup(<Absentes echecs={[]} />)).toBe("");
    const html = renderToStaticMarkup(
      <Absentes echecs={[{ nom: "IMG_1.WEBP", motif: "format-non-lu" }]} />,
    );
    expect(html).toContain("1 photo n’a pas pu être copiée");
    expect(html).toContain("IMG_1.WEBP");
    expect(html).toContain("format que Booklibre ne lit pas");
  });
});
