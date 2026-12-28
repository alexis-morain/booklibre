// Le même réglage pour les trois textes de la couverture, et ce que les deux
// écrans en montrent.

import { renderToStaticMarkup } from "react-dom/server";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { Album, Cover } from "./album";
import { CoverView } from "./CoverView";
import { CouvertureCorps } from "./CouvertureRetouche";
import geometrie from "./geometrie.fixture.json";
import { setGeometrie } from "./geometrie";
import { setLangue } from "./i18n";
import sceneAlbum from "./scene.album.json";
import {
  avecPolice,
  avecTaille,
  tailleDuFormat,
  tailleReglee,
  tailleVoisine,
  TAILLES,
  BORNES,
} from "./styleCouverture";
import { StyleTexteCouverture } from "./TexteCouverture";
import { faceDe } from "./TexteView";

// Sans fenêtre, rien ne se mesure : la moitié du corps par lettre.
vi.mock("./font", async (vrai) => ({
  ...(await vrai<typeof import("./font")>()),
  measureMm: (texte: string, mm: number) => texte.length * mm * 0.5,
}));

const TEXTES = ["titre", "sousTitre", "quatrieme"] as const;
const lora = { fichier: "objet-Lora.ttf", postscript: "Lora", nom: "Lora" };
const album = (cover: Partial<Cover>) =>
  ({
    ...(sceneAlbum as unknown as Album),
    trim_mm: { w: 210, h: 210 },
    cover: { title: "Corse", ...cover },
  }) as Album;

beforeEach(() => {
  setGeometrie(geometrie as unknown as Parameters<typeof setGeometrie>[0]);
  setLangue("fr");
});

describe("les réglages", () => {
  it("retirer un réglage retire sa clé, et ne touche pas aux voisins", () => {
    const c: Cover = { title: "Corse" };
    for (const q of TEXTES) {
      expect(avecTaille(avecTaille(c, q, 14), q, null)).toEqual(c);
      expect(avecPolice(avecPolice(c, q, lora), q, null)).toEqual(c);
    }
    expect(avecTaille(avecPolice(c, "titre", lora), "sousTitre", 14)).toEqual({
      title: "Corse",
      title_police: lora,
      subtitle_taille_pt: 14,
    });
  });
  it("n'offre que des tailles que le moteur garde", () => {
    for (const q of TEXTES) {
      const [min, max] = BORNES[q];
      for (const pt of TAILLES[q]) expect(pt >= min && pt <= max, `${q} ${pt}`).toBe(true);
    }
  });
  it("borne une taille de fichier, ignore ce qui n'en est pas une", () => {
    expect(tailleReglee({ title: "" }, "titre")).toBeUndefined();
    expect(tailleReglee({ title: "", title_taille_pt: "x" as never }, "titre")).toBeUndefined();
    expect(tailleReglee({ title: "", subtitle_taille_pt: 500 }, "sousTitre")).toBe(60);
    expect(tailleDuFormat("titre", 420)).toBe(52);
  });
  it("va à la taille voisine, et s'arrête au bout", () => {
    expect(tailleVoisine("titre", 26, 1)).toBe(32);
    expect(tailleVoisine("titre", 37, -1)).toBe(32);
    expect(tailleVoisine("titre", 120, 1)).toBeNull();
    expect(tailleVoisine("titre", 14, -1)).toBeNull();
  });
});

describe("sur iPhone", () => {
  const feuille = (a: Album, quoi: (typeof TEXTES)[number]) =>
    renderToStaticMarkup(
      <StyleTexteCouverture album={a} cle="a" quoi={quoi} profil={null} onCover={() => {}} />,
    );
  it("dit la taille réglée, et celle qui s'imprime quand elle ne tient pas", () => {
    expect(feuille(album({ title_taille_pt: 32 }), "titre")).toContain("32 points");
    expect(feuille(album({ title_taille_pt: 32 }), "titre")).not.toContain("Trop large");
    const long = feuille(album({ title: "Un très long été en Corse", title_taille_pt: 120 }), "titre");
    expect(long).toContain("120 points");
    expect(long).toContain("Trop large");
  });
  it("offre la taille et la place de la photo de quatrième, quand il y en a une", () => {
    const corps = (a: Album) =>
      renderToStaticMarkup(
        <CouvertureCorps
          album={a}
          profil={null}
          face={faceDe(a, null)}
          onOutil={() => {}}
          onRetirerPhoto={() => {}}
          onPlacePhoto={() => {}}
        />,
      );
    expect(corps(album({}))).not.toContain("radiogroup");
    const avec = corps(
      album({ back_photo: { photo: { src: "a.jpg", focal: [0.5, 0.5] }, position: "bas" } }),
    );
    const choisis = [...avec.matchAll(/aria-checked="true"[^>]*>([^<]+)/g)].map((m) => m[1]);
    expect(choisis).toEqual(["Moyenne", "En bas"]);
  });
});

describe("sur l'ordinateur", () => {
  it("règle les trois textes, et montre la taille du titre", () => {
    const html = renderToStaticMarkup(
      <CoverView
        album={album({ subtitle: "Été", title_taille_pt: 40, title_police: lora })}
        printer={null}
        onCover={() => {}}
        onFond={() => {}}
        onReglage={() => {}}
      />,
    );
    expect(html.match(/Taille du texte/g)).toHaveLength(3);
    expect(html).toMatch(/<option value="40" selected="">/);
    expect(html).toMatch(/cover-ligne" style="[^"]*Lora/);
    expect(html).toMatch(/cover-spine-title|cover-front/);
  });
});
