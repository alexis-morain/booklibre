// Les vignettes de Planches portent ce que la page imprime (retour du 29/12) :
// une carte posée, un titre d'ouverture, une légende. Les photos restent les
// images du DOM ; le reste se peint par-dessus, sans papier ni photo.

import { renderToStaticMarkup } from "react-dom/server";
import { beforeAll, describe, expect, it } from "vitest";
import type { Album, Objet, Spread } from "./album";
import { spreadGeometry } from "./album";
import fixture from "./geometrie.fixture.json";
import { type Dump, setGeometrie } from "./geometrie";
import { peindre } from "./SceneCanvas";
import { sceneOf } from "./scene";
import { SpreadView } from "./SpreadView";
import { allegee, couchesDe } from "./VignetteObjets";

beforeAll(() => setGeometrie(fixture as unknown as Dump));

const photo = { src: "a.jpg", focal: [0.5, 0.5] as [number, number], caption: "Au marché" };
const titre: Objet = { type: "texte", texte: "Tokyo", chapitre: true, x: 18, y: 35, w: 180, h: 30, taille_pt: 62 };
const aplat: Objet = { type: "forme", x: 0, y: 0, w: 50, h: 50, couleur: "#112233" } as Objet;
const planche = (plus: Partial<Spread> = {}): Spread => ({ template: "solo", slots: [photo], ...plus });
const album = (s: Spread): Album => ({ version: 9, title: "t", trim_mm: { w: 210, h: 210 }, bleed_mm: 3, spreads: [s] });

const peints = (s: Spread, couche?: "sous" | "sur") => {
  const g = spreadGeometry(album(s));
  const appels: string[] = [];
  const ctx = new Proxy({} as CanvasRenderingContext2D, {
    get: (_, nom) =>
      nom === "fillText"
        ? (mot: string) => appels.push(mot)
        : nom === "fillRect"
          ? () => appels.push("aplat")
          : () => undefined,
    set: () => true,
  });
  const c = { paper: "", ink: "", inkSoft: "", accent: "", voile: "", vide: "", police: "x" };
  peindre(ctx, sceneOf(s, g, (t, mm) => t.length * mm * 0.5), g, 1, 1, c, { fidele: true, couche });
  return appels;
};

describe("ce qu'une vignette ajoute à ses photos", () => {
  it("peint légendes et textes au-dessus, aplats dessous, et ni papier ni photo", () => {
    const s = planche({ caption: "Tokyo", objets: [aplat, titre] });
    expect(peints(s, "sur")).toEqual(["Au marché", "Tokyo"]);
    expect(peints(s, "sous")).toEqual(["aplat"]);
  });

  it("ne monte rien pour une planche de photos nues", () => {
    const nue = planche({ slots: [{ ...photo, caption: undefined }] });
    expect(couchesDe(nue)).toEqual({ sous: false, sur: false });
    expect(couchesDe(planche())).toEqual({ sous: false, sur: true });
    expect(couchesDe({ ...nue, objets: [aplat] })).toEqual({ sous: true, sur: false });
    expect(couchesDe({ ...nue, caption: "Kyoto" }).sur).toBe(true);
  });

  it("sur iPhone, seules les planches qui portent un objet se peignent", () => {
    expect(couchesDe(planche(), true).sur).toBe(false);
    expect(couchesDe(planche({ objets: [titre] }), true).sur).toBe(true);
    const s = planche({ caption: "Kyoto", objets: [titre] });
    const scene = sceneOf(s, spreadGeometry(album(s)), (t, mm) => t.length * mm * 0.5);
    const roles = allegee(scene).objects.map((o) => o.role.role);
    expect(roles).toContain("free_text");
    expect(roles).not.toContain("photo_caption");
    expect(roles).not.toContain("chapter_caption");
  });
});

describe("l'invitation à nommer un chapitre", () => {
  const rendre = (s: Spread) =>
    renderToStaticMarkup(<SpreadView album={album(s)} spread={s} planche={0} onSpreadCaption={() => {}} />);

  it("se tait quand un bloc porte déjà le titre", () => {
    expect(rendre(planche())).toContain("ghost");
    expect(rendre(planche({ caption: "Tokyo", objets: [titre] }))).not.toContain("ghost");
  });
});
