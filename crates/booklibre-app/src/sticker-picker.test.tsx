// Le sélecteur de stickers (S-s2), en rendu statique comme le reste du dépôt :
// l'ordre « thème d'abord, puis le reste », un nom vocal par sticker en FR et
// en EN, l'état vide honnête, et rien qui ne soit atteignable au clavier.

import { renderToStaticMarkup } from "react-dom/server";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { actifs } from "./AProposView";
import { setLangue } from "./i18n";
import { setStickers, Sticker } from "./sticker";
import { StickerPanel } from "./StickerPicker";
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
const CATALOGUE = [
  st("p", "etoile", "Étoile", "Star"),
  st("p", "palmier", "Palmier", "Palm tree"),
  st("p", "coeur", "Cœur", "Heart"),
];

beforeEach(() => setLangue("fr"));
afterEach(() => {
  setStickers([]);
  setThemes([]);
  setLangue("fr");
});

const rendre = (theme?: string) =>
  renderToStaticMarkup(<StickerPanel themeId={theme} onPick={() => {}} />);

describe("le sélecteur ouvert", () => {
  it("met le thème de l'album d'abord, dans l'ordre du thème, puis le reste", () => {
    setStickers(CATALOGUE);
    setThemes([{ id: "vacances", nom_fr: "Vacances", nom_en: "Holidays", stickers: ["palmier", "coeur"] }]);
    const html = rendre("vacances");
    const pos = (s: string) => html.indexOf(s);
    expect(pos("Vacances")).toBeGreaterThan(-1);
    expect(pos("Vacances")).toBeLessThan(pos('aria-label="Palmier"'));
    expect(pos('aria-label="Palmier"')).toBeLessThan(pos('aria-label="Cœur"'));
    expect(pos('aria-label="Cœur"')).toBeLessThan(pos("Tous les stickers"));
    expect(pos("Tous les stickers")).toBeLessThan(pos('aria-label="Étoile"'));
    // Aucun sticker n'apparaît deux fois.
    expect(html.match(/<button/g)).toHaveLength(3);
  });

  it("nomme chaque sticker pour VoiceOver, dans la langue de l'écran", () => {
    setStickers(CATALOGUE);
    const fr = rendre();
    expect(fr).toContain('aria-label="Palmier"');
    expect(fr).toContain('title="Palmier"');
    setLangue("en");
    const en = rendre();
    expect(en).toContain('aria-label="Palm tree"');
    expect(en).toContain("All stickers");
    // Le dessin est décoratif : le bouton porte le nom.
    expect(en).toContain('aria-hidden="true"');
  });

  it("n'est fait que de boutons natifs, atteignables au clavier", () => {
    setStickers(CATALOGUE);
    const html = rendre();
    expect(html.match(/<button/g)).toHaveLength(3);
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
      expect(html).not.toContain("sticker.vide");
    }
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
