// Un album qui porte un sticker s'ouvre et se dessine (S-s1) : la planche
// rend le `<svg>` du sticker avec les couleurs du catalogue, ne se laisse pas
// repeindre par la couleur de l'objet, et ne jette pas devant un nom que le
// catalogue ne porte pas. Rendu côté serveur, comme `fond-de-page.test.tsx` :
// ce que la fenêtre dessinerait, sans fenêtre.

import { renderToStaticMarkup } from "react-dom/server";
import { afterEach, beforeAll, describe, expect, it } from "vitest";
import { Album, Objet, Spread } from "./album";
import fixture from "./geometrie.fixture.json";
import { Dump, setGeometrie } from "./geometrie";
import { setLangue } from "./i18n";
import { setStickers, setStickersConnus, Sticker } from "./sticker";
import { SpreadView } from "./SpreadView";

const COEUR: Sticker = {
  pack: "test",
  id: "coeur",
  titre_fr: "Cœur",
  titre_en: "Heart",
  licence: "CC0-1.0",
  auteur: "a",
  source: "s",
  dessin: {
    viewbox: [0, 0, 100, 88],
    chemins: [
      {
        evenodd: false,
        fill: "#d9534f",
        segments: [
          { op: "vers", x: 50, y: 88 },
          { op: "ligne", x: 0, y: 26 },
          { op: "ferme" },
        ],
      },
      {
        evenodd: true,
        fill: "#f08a9b",
        segments: [
          { op: "vers", x: 20, y: 14 },
          { op: "ligne", x: 10, y: 30 },
          { op: "ferme" },
        ],
      },
    ],
  },
};

const sticker = (o: Partial<Objet> = {}): Objet =>
  ({
    x: 40,
    y: 60,
    w: 40,
    h: 35.2,
    type: "sticker",
    pack: "test",
    id: "coeur",
    ...o,
  }) as Objet;

const album = (objets: Objet[]): { album: Album; spread: Spread } => {
  const spread: Spread = { template: "vide", slots: [], objets };
  return {
    album: {
      version: 5,
      title: "t",
      root: "/tmp",
      trim_mm: { w: 210, h: 210 },
      bleed_mm: 3,
      spreads: [spread],
    },
    spread,
  };
};

const rendre = (objets: Objet[], choisi: number | null = null) => {
  const { album: a, spread } = album(objets);
  return renderToStaticMarkup(
    <SpreadView
      album={a}
      spread={spread}
      planche={0}
      objet={choisi}
      onObjetSelect={() => {}}
      onObjet={() => {}}
      onObjetSupprimer={() => {}}
      onObjetReglage={() => {}}
    />,
  );
};

beforeAll(() => {
  setGeometrie(fixture as unknown as Dump);
  setLangue("fr");
});
afterEach(() => {
  setStickers([]);
  setStickersConnus([]);
  setLangue("fr");
});

describe("une planche qui porte un sticker", () => {
  it("le dessine, chaque chemin dans sa couleur", () => {
    setStickers([COEUR]);
    const html = rendre([sticker()]);
    expect(html).toContain("objet-sticker");
    expect(html).toContain('viewBox="0 0 100 88"');
    expect(html).toContain('fill="#d9534f"');
    expect(html).toContain('fill="#f08a9b"');
    expect(html).toContain('fill-rule="evenodd"');
  });

  it("ne le repeint pas de la couleur de l'objet", () => {
    setStickers([COEUR]);
    const html = rendre([sticker({ couleur: "#00ff00" })]);
    expect(html).not.toContain("#00ff00");
    expect(html).toContain('fill="#d9534f"');
  });

  it("tourne avec son angle", () => {
    setStickers([COEUR]);
    expect(rendre([sticker({ angle: 12.5 })])).toContain("rotate(");
  });

  it("montre une boîte de remplacement devant un sticker que le catalogue ne porte pas", () => {
    // Catalogue vide, ou nom faux : l'album s'ouvre, et le sticker ne se
    // volatilise pas — un cadre pointillé « Sticker absent » à sa place, qu'on
    // peut voir, choisir et supprimer. Le PDF, lui, ne dessine rien, et c'est
    // le prévol qui le dit (`sticker_inconnu`).
    for (const o of [sticker(), sticker({ id: "inconnu" }), sticker({ pack: "futur" })]) {
      const html = rendre([o]);
      expect(html).not.toContain("<svg");
      expect(html).toContain("objet-sticker-absent");
      expect(html).toContain("Sticker absent");
      expect(html).toContain("saisissable");
    }
    expect(rendre([sticker({ id: "inconnu", angle: 20 })])).toContain("rotate(");
    expect(rendre([sticker({ id: "inconnu" })], 0)).toContain("choisi");
  });

  it("dessine un sticker connu du moteur mais jamais proposé (pack d'essai), comme le PDF", () => {
    setStickers([]);
    setStickersConnus([COEUR]);
    const html = rendre([sticker()]);
    expect(html).toContain('fill="#d9534f"');
    expect(html).not.toContain("Sticker absent");
  });

  it("se choisit sans jeter, avec sa prise (calque de geste)", () => {
    setStickers([COEUR]);
    const html = rendre([sticker()], 0);
    expect(html).toContain("choisi");
  });
});
