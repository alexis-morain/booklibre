// Le corps et la face des légendes de tout le livre : ce que le réglage écrit,
// ce qu'il montre, et ce qu'une valeur inconnue devient.

import { renderToStaticMarkup } from "react-dom/server";
import { beforeEach, describe, expect, it } from "vitest";
import { cotesLegendes, spreadGeometry, type Album, type Police } from "./album";
import { setStyleLegendes } from "./edits";
import { famillesLegendes } from "./font";
import geometrie from "./geometrie.fixture.json";
import { setGeometrie } from "./geometrie";
import { sceneOf } from "./scene";
import sceneAlbum from "./scene.album.json";
import { StyleLegendes } from "./StyleLegendes";

const album = { ...(sceneAlbum as unknown as Album), trim_mm: { w: 210, h: 210 } } as Album;
const face = (nom: string): Police => ({ fichier: `objet-${nom}.ttf`, postscript: nom, nom });

beforeEach(() => setGeometrie(geometrie as unknown as Parameters<typeof setGeometrie>[0]));

describe("setStyleLegendes", () => {
  it("écrit une clé additive, et la retire en revenant à la normale", () => {
    const grand = setStyleLegendes(album, { taille: "grande" });
    expect(grand.taille_legendes).toBe("grande");
    expect(grand.spreads).toBe(album.spreads);
    expect(JSON.stringify(setStyleLegendes(grand, { taille: null }))).toBe(JSON.stringify(album));
  });

  it("change la taille sans la police, et l'inverse", () => {
    const a = setStyleLegendes(setStyleLegendes(album, { taille: "tres_grande" }), {
      police: face("Lora"),
    });
    expect([a.taille_legendes, a.police_legendes?.nom]).toEqual(["tres_grande", "Lora"]);
    const sans = setStyleLegendes(a, { police: null });
    expect("police_legendes" in sans).toBe(false);
    expect(sans.taille_legendes).toBe("tres_grande");
  });

  it("ne fait pas un pas d'annulation pour rien", () => {
    expect(setStyleLegendes(album, { taille: null, police: null })).toBe(album);
    const a = setStyleLegendes(album, { police: face("Lora") });
    expect(setStyleLegendes(a, { police: face("Lora") })).toBe(a);
  });
});

describe("la face des légendes", () => {
  it("sans elle, les chapitres gardent la face des titres", () => {
    const [planche, photos] = famillesLegendes({ police_titres: face("Titres") });
    expect(planche).toContain("Titres");
    expect(photos).toBeUndefined();
  });
  it("vaut pour les photos et les chapitres", () => {
    const [planche, photos] = famillesLegendes({
      police_titres: face("Titres"),
      police_legendes: face("Lora"),
    });
    expect(planche).toBe(photos);
    expect(photos).toContain("Lora");
  });
});

describe("la taille à l'écran", () => {
  const mesure = (s: string, mm: number) => s.length * mm * 0.5;
  const plusGrand = (a: Album) =>
    Math.max(
      ...a.spreads.flatMap((s) =>
        sceneOf(s, spreadGeometry(a), mesure).objects.map((o) =>
          o.role.role === "photo_caption" ? o.role.sizeMm : 0,
        ),
      ),
    );
  it("agrandit les légendes de photo", () => {
    const n = plusGrand(album);
    const g = plusGrand(setStyleLegendes(album, { taille: "grande" }));
    const t = plusGrand(setStyleLegendes(album, { taille: "tres_grande" }));
    expect(n).toBeGreaterThan(0);
    expect(g).toBeGreaterThan(n);
    expect(t).toBeGreaterThan(g);
  });
  it("une valeur inconnue se lit normale", () => {
    const g = spreadGeometry({ ...album, taille_legendes: "geante" as never });
    expect(g.legendes).toBeUndefined();
    expect(cotesLegendes(g)).toEqual(cotesLegendes(spreadGeometry(album)));
  });
});

describe("StyleLegendes", () => {
  const rendu = (a: Album) =>
    renderToStaticMarkup(
      <StyleLegendes album={a} tactile onTaille={() => {}} onPolice={() => {}} />,
    );
  const coche = (html: string) => /aria-checked="true"[^>]*>([^<]+)/.exec(html)?.[1];
  it("coche la taille du livre", () => {
    expect(coche(rendu(album))).toBe("Normal");
    expect(coche(rendu({ ...album, taille_legendes: "grande" }))).toBe("Large");
    expect(coche(rendu({ ...album, taille_legendes: "geante" as never }))).toBe("Normal");
  });
});
