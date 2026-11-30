// Les stickers côté écran : ce que l'app en fait, et ce qu'elle refuse
// d'en inventer. Même découpage qu'`ornement.test.ts` : un catalogue posé à la
// main pour la traduction en tracé et en peinture, et un dernier `describe`
// qui lance le moteur et se saute sans le binaire.

import { execFileSync } from "node:child_process";
import { existsSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { afterEach, beforeAll, describe, expect, it, vi } from "vitest";
import { setLangue } from "./i18n";
import { setThemes } from "./theme";
import {
  attributViewBox,
  PACK_DE_TEST,
  peindre,
  rapport,
  attributions,
  groupes,
  setStickers,
  setStickersConnus,
  Sticker,
  stickerDe,
  stickers,
  surStickers,
  titre,
} from "./sticker";

const COEUR: Sticker = {
  pack: "test",
  id: "coeur",
  titre_fr: "Cœur",
  titre_en: "Heart",
  licence: "CC0-1.0",
  auteur: "personne",
  source: "https://example.invalid/",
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
          { op: "courbe", x1: 13, y1: 16, x2: 9, y2: 22, x: 10, y: 30 },
          { op: "ferme" },
        ],
      },
    ],
  },
};

afterEach(() => {
  setStickers([]);
  setStickersConnus([]);
  setThemes([]);
  setLangue("fr");
  vi.unstubAllGlobals();
});

describe("le catalogue", () => {
  it("cherche par pack ET identifiant : le pack fait partie de l'identité", () => {
    setStickers([COEUR]);
    expect(stickerDe("test", "coeur")).toBe(COEUR);
    expect(stickerDe("autre", "coeur")).toBeUndefined();
    // Un `album.json` se répare à la main : un nom inconnu est un état
    // atteignable, pas une erreur.
    expect(stickerDe("test", "inexistant")).toBeUndefined();
  });

  it("est vide tant que rien ne l'a posé, et ne jette pas", () => {
    expect(stickers()).toEqual([]);
    expect(stickerDe("test", "coeur")).toBeUndefined();
  });

  it("dit son titre dans la langue de l'écran", () => {
    setLangue("fr");
    expect(titre(COEUR)).toBe("Cœur");
    setLangue("en");
    expect(titre(COEUR)).toBe("Heart");
  });

  it("nomme le pack d'essai comme le moteur (sticker.rs::PACK_DE_TEST)", () => {
    expect(PACK_DE_TEST).toBe("test");
  });
});

const ETOILE: Sticker = { ...COEUR, pack: "etoiles", id: "etoile", titre_fr: "Étoile", titre_en: "Star", licence: "PD", auteur: "Autre" };
const PALMIER: Sticker = { ...COEUR, id: "palmier", titre_fr: "Palmier", titre_en: "Palm" };

describe("le connu et le proposé sont deux listes", () => {
  it("dessine tout ce que le moteur connaît, sans le proposer", () => {
    // Le pack d'essai : connu du moteur (prévol, PDF), jamais proposé.
    setStickers([]);
    setStickersConnus([COEUR]);
    expect(stickerDe("test", "coeur")).toBe(COEUR);
    expect(stickers()).toEqual([]);
  });

  it("retombe sur les proposés quand la liste connue n'est pas arrivée", () => {
    setStickers([COEUR]);
    expect(stickerDe("test", "coeur")).toBe(COEUR);
  });

  it("prévient les planches quand le connu arrive", () => {
    const vu = vi.fn();
    const off = surStickers(vu);
    setStickersConnus([COEUR]);
    expect(vu).toHaveBeenCalledTimes(1);
    off();
  });
});

describe("groupes : le thème de l'album d'abord, puis le reste", () => {
  const themes = [
    { id: "vacances", nom_fr: "Vacances", nom_en: "Holidays", stickers: ["palmier", "inexistant", "coeur"] },
    { id: "mariage", nom_fr: "Mariage", nom_en: "Wedding" },
  ];

  it("range les stickers du thème dans l'ordre du thème, sans doublon dans le reste", () => {
    setStickers([COEUR, ETOILE, PALMIER]);
    setThemes(themes);
    const g = groupes("vacances");
    expect(g.map((x) => x.cle)).toEqual(["theme", "tous"]);
    expect(g[0].theme?.id).toBe("vacances");
    expect(g[0].stickers.map((s) => s.id)).toEqual(["palmier", "coeur"]);
    expect(g[1].stickers.map((s) => s.id)).toEqual(["etoile"]);
  });

  it("sans thème, ou thème sans sticker : un seul groupe, tous", () => {
    setStickers([COEUR, ETOILE]);
    setThemes(themes);
    for (const id of [undefined, "mariage", "inconnu"]) {
      const g = groupes(id);
      expect(g.map((x) => x.cle)).toEqual(["tous"]);
      expect(g[0].stickers).toHaveLength(2);
    }
  });

  it("ne rend aucun groupe vide, et aucun groupe sans sticker", () => {
    expect(groupes("vacances")).toEqual([]);
    setStickers([COEUR]);
    setThemes(themes);
    // Le thème nomme des stickers que le pack n'a pas : pas de groupe titré vide.
    expect(groupes("vacances").map((x) => x.cle)).toEqual(["theme"]);
    setStickers([ETOILE]);
    expect(groupes("vacances").map((x) => x.cle)).toEqual(["tous"]);
  });
});

describe("attributions : lues des métadonnées des packs proposés", () => {
  it("une ligne par pack, licences et auteurs sans doublon", () => {
    setStickers([COEUR, PALMIER, ETOILE]);
    const a = attributions();
    expect(a).toEqual([
      { pack: "test", licences: ["CC0-1.0"], auteurs: ["personne"] },
      { pack: "etoiles", licences: ["PD"], auteurs: ["Autre"] },
    ]);
  });

  it("n'invente rien quand rien n'est proposé", () => {
    expect(attributions()).toEqual([]);
  });
});

describe("le catalogue prévient ceux qui le lisent", () => {
  it("notifie à chaque pose, et plus après le désabonnement", () => {
    const vu = vi.fn();
    const off = surStickers(vu);
    setStickers([COEUR]);
    expect(vu).toHaveBeenCalledTimes(1);
    off();
    setStickers([]);
    expect(vu).toHaveBeenCalledTimes(1);
  });
});

describe("rapport et viewBox", () => {
  it("le rapport est celui du viewBox, que la boîte garde", () => {
    expect(rapport(COEUR.dessin)).toBe(100 / 88);
    expect(attributViewBox(COEUR.dessin)).toBe("0 0 100 88");
  });
});

describe("peindre", () => {
  // Un contexte qui note la couleur au moment de chaque remplissage : c'est
  // la seule chose qui distingue un sticker d'un ornement à l'écran.
  function contexte() {
    const remplissages: { fill: string; d: string; regle: string }[] = [];
    const ctx = {
      fillStyle: "" as string,
      save: vi.fn(),
      restore: vi.fn(),
      translate: vi.fn(),
      scale: vi.fn(),
      fill(path: { d: string }, regle: string) {
        remplissages.push({ fill: this.fillStyle, d: path.d, regle });
      },
    };
    return { ctx: ctx as unknown as CanvasRenderingContext2D, remplissages, brut: ctx };
  }

  it("peint chaque chemin dans SA couleur, avec sa règle de remplissage", () => {
    vi.stubGlobal(
      "Path2D",
      class {
        constructor(public d: string) {}
      },
    );
    const { ctx, remplissages } = contexte();
    peindre(ctx, COEUR.dessin, { x: 10, y: 20, w: 50, h: 44 });
    expect(remplissages.map((r) => [r.fill, r.regle])).toEqual([
      ["#d9534f", "nonzero"],
      ["#f08a9b", "evenodd"],
    ]);
    expect(remplissages[0].d).toBe("M50 88 L0 26 Z");
  });

  it("met le viewBox à l'échelle de la boîte, comme l'ornement", () => {
    vi.stubGlobal(
      "Path2D",
      class {
        constructor(public d: string) {}
      },
    );
    const { ctx, brut } = contexte();
    peindre(ctx, COEUR.dessin, { x: 10, y: 20, w: 50, h: 44 });
    expect(brut.translate).toHaveBeenNthCalledWith(1, 10, 20);
    expect(brut.scale).toHaveBeenCalledWith(0.5, 0.5);
    expect(brut.translate).toHaveBeenNthCalledWith(2, -0, -0);
    expect(brut.save).toHaveBeenCalledTimes(1);
    expect(brut.restore).toHaveBeenCalledTimes(1);
  });
});

const BINARY = fileURLToPath(new URL("../../../target/release/booklibre", import.meta.url));

describe.skipIf(!existsSync(BINARY))("le catalogue du moteur", () => {
  // Lu dans `beforeAll` : les `describe` se déroulent à la collecte, même
  // sautés, et le binaire absent y ferait lever `execFileSync`.
  let catalogue: Sticker[] = [];
  beforeAll(() => {
    catalogue = JSON.parse(
      execFileSync(BINARY, ["--dump-stickers", "--avec-stickers-de-test"], {
        encoding: "utf8",
        maxBuffer: 32 * 1024 * 1024,
      }),
    );
  });

  it("arrive dans la forme que ce module suppose", () => {
    expect(catalogue.length).toBeGreaterThan(0);
    for (const s of catalogue) {
      expect(s.pack).not.toBe("");
      expect(s.id).not.toBe("");
      expect(["CC0-1.0", "PD"]).toContain(s.licence);
      expect(s.auteur).not.toBe("");
      expect(s.source).not.toBe("");
      expect(s.titre_fr).not.toBe("");
      expect(s.titre_en).not.toBe("");
      const [, , w, h] = s.dessin.viewbox;
      expect(w).toBeGreaterThan(0);
      expect(h).toBeGreaterThan(0);
      expect(s.dessin.chemins.length).toBeGreaterThan(0);
      // Le plafond de la note S-s0, décision 4.
      expect(new Set(s.dessin.chemins.map((c) => c.fill)).size).toBeLessThanOrEqual(24);
      for (const c of s.dessin.chemins) {
        // Le moteur ne livre que `#rrggbb` en minuscules, un `fill` par chemin.
        expect(c.fill).toMatch(/^#[0-9a-f]{6}$/);
        expect(c.segments[0].op).toBe("vers");
      }
    }
  });

  it("ne donne jamais le pack d'essai sans le drapeau de test", () => {
    const exposes: Sticker[] = JSON.parse(
      execFileSync(BINARY, ["--dump-stickers"], { encoding: "utf8", maxBuffer: 32 * 1024 * 1024 }),
    );
    expect(exposes.some((s) => s.pack === PACK_DE_TEST)).toBe(false);
    expect(catalogue.some((s) => s.pack === PACK_DE_TEST)).toBe(true);
  });

  it("n'a pas deux fois la même identité", () => {
    const ids = catalogue.map((s) => `${s.pack}/${s.id}`);
    expect(new Set(ids).size).toBe(ids.length);
  });
});
