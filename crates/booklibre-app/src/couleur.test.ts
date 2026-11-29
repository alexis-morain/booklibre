// La couleur d'un objet libre, côté écran : la grammaire du moteur, ses deux
// défauts, et les six pastilles du popover.

import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";
import { Objet } from "./album";
import {
  CONTRASTE_MIN,
  contraste,
  couleurDe,
  couleurValide,
  encreLisible,
  ENCRE_LEGENDE,
  encreSurFond,
  ENCRE_LIVRE,
  luminance,
  PAPIER,
  ENCRE_ORNEMENT,
  PASTILLES,
  TEXT_INK,
  versHex,
} from "./couleur";

/** Une constante `[f64; 3]` de `pdf.rs`, lue dans le source : le miroir se
 *  vérifie contre l'original, pas contre une copie tenue à la main. */
function constanteDuMoteur(nom: string): number[] {
  const source = readFileSync(
    fileURLToPath(new URL("../../booklibre-core/src/pdf.rs", import.meta.url)),
    "utf8",
  );
  const m = source.match(new RegExp(`pub const ${nom}: \\[f64; 3\\] = \\[([^\\]]+)\\]`));
  if (!m) throw new Error(`${nom} introuvable dans pdf.rs`);
  return m[1].split(",").map((v) => Number(v.trim()));
}

describe("versHex", () => {
  it("rend l'encre de texte du livre en #rrggbb, arrondie comme le moteur la relit", () => {
    // 0,2 × 255 = 51 ; 0,19 × 255 = 48,45 ; 0,16 × 255 = 40,8.
    expect(versHex(TEXT_INK)).toBe("#333029");
    expect(ENCRE_LIVRE).toBe("#333029");
  });

  it("borne et complète chaque composante sur deux chiffres", () => {
    expect(versHex([0, 0, 0])).toBe("#000000");
    expect(versHex([1, 1, 1])).toBe("#ffffff");
    expect(versHex([1.2, -0.1, 0.02])).toBe("#ff0005");
  });
});

describe("les encres par défaut sont celles du moteur", () => {
  it("TEXT_INK", () => {
    expect([...TEXT_INK]).toEqual(constanteDuMoteur("TEXT_INK"));
  });

  it("INK, le gris des légendes", () => {
    expect(ENCRE_LEGENDE).toBe(versHex(constanteDuMoteur("INK") as [number, number, number]));
  });

  it("ORNEMENT_INK", () => {
    expect(ENCRE_ORNEMENT).toBe(versHex(constanteDuMoteur("ORNEMENT_INK") as [number, number, number]));
  });
});

describe("couleurValide", () => {
  it.each(["#000000", "#b04a1f", "#B04A1F"])("accepte %s", (c) => {
    expect(couleurValide(c)).toBe(true);
  });

  it.each(["#abc", "rouge", "#12345g", "", "b04a1f", "#b04a1f0"])("refuse %s", (c) => {
    expect(couleurValide(c)).toBe(false);
  });
});

describe("couleurDe", () => {
  const bloc: Objet = { x: 0, y: 0, w: 40, h: 10, type: "texte", texte: "a", taille_pt: 12 };
  const orn: Objet = { x: 0, y: 0, w: 40, h: 4, type: "ornement", pack: "colophon", id: "f" };

  it("rend la couleur posée", () => {
    expect(couleurDe({ ...bloc, couleur: "#b04a1f" })).toBe("#b04a1f");
    expect(couleurDe({ ...orn, couleur: "#999999" })).toBe("#999999");
  });

  it("retombe sur l'encre du livre pour un bloc, le noir pour un ornement", () => {
    expect(couleurDe(bloc)).toBe(ENCRE_LIVRE);
    expect(couleurDe(orn)).toBe("#000000");
  });

  it("retombe sur le défaut quand la chaîne est hors grammaire, comme le PDF", () => {
    expect(couleurDe({ ...bloc, couleur: "rouge" })).toBe(ENCRE_LIVRE);
    expect(couleurDe({ ...orn, couleur: "#abc" })).toBe("#000000");
  });
});

describe("les pastilles", () => {
  it("sont six, l'encre du livre d'abord, qui retire la couleur", () => {
    expect(PASTILLES).toHaveLength(6);
    expect(PASTILLES[0]).toEqual({ cle: "livre", hex: null });
    expect(PASTILLES.map((p) => p.hex)).toEqual([
      null,
      "#000000",
      "#ffffff",
      "#999999",
      "#4d4d4d",
      "#b04a1f",
    ]);
  });
});

/** Une constante `[f64; 3]` de `cover.rs`, lue dans le source. */
function constanteDeLaCouverture(nom: string): number[] {
  const source = readFileSync(
    fileURLToPath(new URL("../../booklibre-core/src/cover.rs", import.meta.url)),
    "utf8",
  );
  const m = source.match(new RegExp(`const ${nom}: \\[f64; 3\\] = \\[([^\\]]+)\\]`));
  if (!m) throw new Error(`${nom} introuvable dans cover.rs`);
  return m[1].split(",").map((v) => Number(v.trim()));
}

describe("le contraste du texte de couverture, miroir de couleur.rs", () => {
  it("le blanc papier est celui de cover.rs", () => {
    expect([...PAPIER]).toEqual(constanteDeLaCouverture("PAPER"));
  });

  it("les bornes de WCAG", () => {
    expect(luminance([0, 0, 0])).toBe(0);
    expect(luminance([1, 1, 1])).toBeCloseTo(1, 12);
    expect(contraste([0, 0, 0], [1, 1, 1])).toBeCloseTo(21, 9);
    expect(CONTRASTE_MIN).toBe(4.5);
  });

  it.each([
    ["#000000", "papier"],
    ["#1a1a1a", "papier"],
    ["#ffffff", "encre"],
    ["#f3ead8", "encre"],
    ["#777777", "papier"],
    ["#b04a1f", "papier"],
  ])("sur %s, le texte est à l'%s", (fond, qui) => {
    expect(encreSurFond(fond)).toBe(qui === "papier" ? versHex(PAPIER) : ENCRE_LIVRE);
  });

  it("sans fond, ou sur un fond gâté, l'encre du livre", () => {
    expect(encreSurFond(null)).toBe(ENCRE_LIVRE);
    expect(encreSurFond("noir")).toBe(ENCRE_LIVRE);
  });
});

describe("encreLisible, miroir de couleur::encre_lisible", () => {
  it("rend l'encre donnée sans fond, ou sur un fond illisible", () => {
    expect(encreLisible(null, ENCRE_LEGENDE)).toBe(ENCRE_LEGENDE);
    expect(encreLisible(undefined, ENCRE_LEGENDE)).toBe(ENCRE_LEGENDE);
    expect(encreLisible("noir", ENCRE_LEGENDE)).toBe(ENCRE_LEGENDE);
  });

  it("garde l'encre qui tient 4,5:1, passe au papier sinon", () => {
    expect(encreLisible("#f3ead8", ENCRE_LEGENDE)).toBe(ENCRE_LEGENDE);
    expect(encreLisible("#000000", ENCRE_LEGENDE)).toBe(versHex(PAPIER));
    expect(encreLisible("#000000", ENCRE_ORNEMENT)).toBe(versHex(PAPIER));
    // L'encre noire d'un ornement sur du crème tient largement.
    expect(encreLisible("#f3ead8", ENCRE_ORNEMENT)).toBe(ENCRE_ORNEMENT);
  });

  it("encreSurFond en est le cas de l'encre du livre", () => {
    for (const f of ["#000000", "#f3ead8", "#808080", "#1a1a1a", "nope", null]) {
      expect(encreSurFond(f)).toBe(encreLisible(f, ENCRE_LIVRE));
    }
  });
});
