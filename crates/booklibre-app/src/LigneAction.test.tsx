import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import type { Album } from "./album";
import fixture from "./geometrie.fixture.json";
import { setGeometrie, type Dump } from "./geometrie";
import { setLangue } from "./i18n";
import { LigneAction } from "./LigneAction";
import { ObjetsPlanche } from "./ObjetsPlanche";

setGeometrie(fixture as unknown as Dump);
setLangue("fr");

describe("une ligne et son verbe", () => {
  it("dit à VoiceOver ce que le verbe change", () => {
    const h = renderToStaticMarkup(
      <LigneAction nom="Titre" verbe="Modifier" onAction={() => {}}>
        Corse
      </LigneAction>,
    );
    expect(h).toContain('aria-label="Modifier : Titre"');
    expect(h).toContain("Corse");
  });

  it("sans geste, ne montre pas de bouton", () => {
    expect(renderToStaticMarkup(<LigneAction nom="Dos">12 mm</LigneAction>)).not.toContain("<button");
  });
});

describe("ce qui est posé sur une planche", () => {
  const boite = { x: 10, y: 10, w: 20, h: 10, angle: 0 };
  const album = {
    trim_mm: fixture.trim_mm,
    bleed_mm: fixture.bleed_mm,
    spreads: [
      {
        template: "vide",
        slots: [],
        objets: [
          { ...boite, type: "texte", texte: "Première\nbaignade", taille_pt: 12 },
          { ...boite, x: 300, type: "sticker", pack: "p", id: "i" },
        ],
      },
    ],
  } as unknown as Album;
  const rendre = (seul: number | null) =>
    renderToStaticMarkup(<ObjetsPlanche album={album} planche={0} seul={seul} onChoisir={() => {}} onRetirer={() => {}} />);

  it("se nomme, se situe et se retire", () => {
    const h = rendre(null);
    expect(h).toContain("Retirer : Texte « Première baignade »");
    expect(h).toContain("Page de gauche");
    expect(h).toContain("Page de droite");
    expect(h).toContain("Modifier : Sticker");
    expect(h).not.toContain("ordinateur");
  });

  it("touché, il est seul sur la feuille", () => {
    const h = rendre(1);
    expect(h.match(/<li/g)).toHaveLength(1);
    expect(h).toContain("Sticker");
  });
});
