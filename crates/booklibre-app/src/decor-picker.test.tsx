// Le panneau « Décor » (S-s2, puis fusion avec les ornements) : un seul panneau,
// stickers du thème d'abord, puis les autres stickers, puis les ornements. En
// rendu statique comme le reste du dépôt : l'ordre, un nom vocal par dessin en
// FR et en EN, l'état vide honnête, et rien qui ne soit atteignable au clavier.

import { renderToStaticMarkup } from "react-dom/server";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { actifs } from "./AProposView";
import { setLangue } from "./i18n";
import { DecorPanel } from "./DecorPicker";
import { Ornement, setOrnements } from "./ornement";
import { setStickers, Sticker } from "./sticker";
import { setThemes } from "./theme";

const dessin = {
  viewbox: [0, 0, 10, 10] as [number, number, number, number],
  chemins: [
    {
      evenodd: false,
      fill: "#d9534f",
      segments: [{ op: "vers" as const, x: 0, y: 0 }, { op: "ligne" as const, x: 10, y: 10 }, { op: "ferme" as const }],
    },
  ],
};
const st = (pack: string, id: string, fr: string, en: string): Sticker => ({
  pack,
  id,
  titre_fr: fr,
  titre_en: en,
  licence: "CC0-1.0",
  auteur: "Booklibre",
  source: "https://booklibre.app/",
  dessin,
});
const orn = (id: string, famille: Ornement["famille"], fr: string, en: string): Ornement => ({
  id,
  famille,
  titre_fr: fr,
  titre_en: en,
  licence: "CC0-1.0",
  auteur: "personne",
  source: "https://example.invalid/",
  dessin: { viewbox: [0, 0, 20, 10], chemins: [{ evenodd: false, segments: [{ op: "vers", x: 0, y: 0 }, { op: "ligne", x: 20, y: 10 }, { op: "ferme" }] }] },
});
const ORNEMENTS = [
  orn("f1", "fleuron", "Fleuron un", "Fleuron one"),
  orn("r1", "filet", "Filet un", "Rule one"),
];
const CATALOGUE = [
  st("p", "etoile", "Étoile", "Star"),
  st("p", "palmier", "Palmier", "Palm tree"),
  st("p", "coeur", "Cœur", "Heart"),
];

beforeEach(() => setLangue("fr"));
afterEach(() => {
  setStickers([]);
  setOrnements([]);
  setThemes([]);
  setLangue("fr");
});

const rendre = (theme?: string) =>
  renderToStaticMarkup(
    <DecorPanel themeId={theme} onPickSticker={() => {}} onPickOrnement={() => {}} />,
  );

describe("le panneau Décor ouvert", () => {
  it("met le thème d'abord, dans l'ordre du thème, puis les autres stickers, puis les ornements", () => {
    setStickers(CATALOGUE);
    setOrnements(ORNEMENTS);
    setThemes([{ id: "vacances", nom_fr: "Vacances", nom_en: "Holidays", stickers: ["palmier", "coeur"] }]);
    const html = rendre("vacances");
    const pos = (s: string) => html.indexOf(s);
    expect(pos("Thème : Vacances")).toBeGreaterThan(-1);
    expect(pos("Thème : Vacances")).toBeLessThan(pos('aria-label="Palmier"'));
    expect(pos('aria-label="Palmier"')).toBeLessThan(pos('aria-label="Cœur"'));
    expect(pos('aria-label="Cœur"')).toBeLessThan(pos("Autres stickers"));
    expect(pos("Autres stickers")).toBeLessThan(pos('aria-label="Étoile"'));
    expect(pos('aria-label="Étoile"')).toBeLessThan(pos("Ornements : Fleurons"));
    expect(pos("Ornements : Fleurons")).toBeLessThan(pos('aria-label="Fleuron un"'));
    expect(pos('aria-label="Fleuron un"')).toBeLessThan(pos("Ornements : Filets"));
    // Aucun dessin n'apparaît deux fois : trois stickers, deux ornements.
    expect(html.match(/<button/g)).toHaveLength(5);
  });

  it("sans thème : « Stickers », puis les ornements", () => {
    setStickers(CATALOGUE);
    setOrnements(ORNEMENTS);
    const html = rendre();
    expect(html).toContain("Stickers");
    expect(html).not.toContain("Autres stickers");
    expect(html.indexOf("Stickers")).toBeLessThan(html.indexOf("Ornements : Fleurons"));
  });

  it("nomme chaque dessin pour VoiceOver, dans la langue de l'écran", () => {
    setStickers(CATALOGUE);
    setOrnements(ORNEMENTS);
    const fr = rendre();
    expect(fr).toContain('aria-label="Palmier"');
    expect(fr).toContain('title="Palmier"');
    expect(fr).toContain('aria-label="Filet un"');
    setLangue("en");
    const en = rendre();
    expect(en).toContain('aria-label="Palm tree"');
    expect(en).toContain('aria-label="Rule one"');
    expect(en).toContain("Ornaments: ");
    expect(en).toContain("Stickers");
    // Le dessin est décoratif : le bouton porte le nom.
    expect(en).toContain('aria-hidden="true"');
    // Le panneau lui-même se nomme.
    expect(en).toContain('aria-label="Decoration"');
  });

  it("garde les couleurs d'un sticker et l'encre d'un ornement", () => {
    setStickers(CATALOGUE);
    setOrnements(ORNEMENTS);
    const html = rendre();
    expect(html).toContain('fill="#d9534f"');
    expect(html).toContain('fill="currentColor"');
  });

  it("n'est fait que de boutons natifs, atteignables au clavier", () => {
    setStickers(CATALOGUE);
    setOrnements(ORNEMENTS);
    const html = rendre();
    expect(html.match(/<button/g)).toHaveLength(5);
    expect(html).not.toContain("tabindex");
    // Pas de `listbox` : les flèches ne naviguent pas, le rôle ne le promet pas.
    expect(html).not.toContain("listbox");
    expect(html).not.toContain('role="option"');
  });

  it("dit une phrase, jamais une grille vide, quand rien n'est proposé", () => {
    for (const l of ["fr", "en"] as const) {
      setLangue(l);
      const html = rendre();
      expect(html).not.toContain("<button");
      expect(html).toContain("sticker-vide");
      expect(html).toContain("ornement-vide");
      expect(html).not.toContain("sticker.vide");
      expect(html).not.toContain("ornement.vide");
    }
  });

  it("garde la phrase des stickers quand seuls les ornements sont là, et inversement", () => {
    setOrnements(ORNEMENTS);
    const sansStickers = rendre();
    expect(sansStickers).toContain("sticker-vide");
    expect(sansStickers).not.toContain("ornement-vide");
    expect(sansStickers.match(/<button/g)).toHaveLength(2);
    setOrnements([]);
    setStickers(CATALOGUE);
    const sansOrnements = rendre();
    expect(sansOrnements).toContain("ornement-vide");
    expect(sansOrnements).not.toContain("sticker-vide");
    expect(sansOrnements.match(/<button/g)).toHaveLength(3);
  });
});

describe("À propos crédite les packs proposés, et seulement eux", () => {
  const noms = () => actifs().map(([n]) => n);

  it("ne crédite rien quand aucun sticker n'est proposé", () => {
    expect(noms().some((n) => n.includes("Stickers"))).toBe(false);
  });

  it("lit la licence et l'auteur dans les métadonnées du pack", () => {
    setStickers([{ ...CATALOGUE[0], pack: "vacances", licence: "PD", auteur: "Quelqu'un" }]);
    const ligne = actifs().find(([n]) => n.includes("vacances"));
    expect(ligne).toBeDefined();
    expect(ligne![1]()).toContain("PD");
    expect(ligne![1]()).toContain("Quelqu'un");
  });
});
