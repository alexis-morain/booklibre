// L'album portable (schéma 7) vu de la fenêtre. Le moteur tient seul
// l'identité (`album_id`) et la table des empreintes (`photos`) : la fenêtre
// ne les calcule pas, mais elle doit les lui rendre intactes à chaque
// écriture, sans quoi l'album changerait d'identité ou perdrait ses
// empreintes à la première retouche. Et le dossier des photos ne voyage pas
// dans l'album : il arrive à part, dans `OpenedAlbum.racine`.

import { describe, expect, it } from "vitest";
import fixture from "./geometrie.fixture.json";
import type { Album } from "./album";
import { Dump, setGeometrie } from "./geometrie";
import { moveSpread, placePhoto, setFondDePage } from "./edits";

setGeometrie(fixture as unknown as Dump);

const ID = "73e33a95-2335-4393-8ba6-67066d4931f3";
const PHOTOS = {
  "a.jpg": "a".repeat(64),
  "sous/b.jpg": "b".repeat(64),
};

function album(): Album {
  return {
    version: 7,
    album_id: ID,
    title: "t",
    trim_mm: fixture.trim_mm,
    bleed_mm: fixture.bleed_mm,
    spreads: [
      { template: "full1", slots: [{ src: "a.jpg", focal: [0.5, 0.42] }] },
      { template: "full1", slots: [{ src: "sous/b.jpg", focal: [0.5, 0.42] }] },
    ],
    photos: { ...PHOTOS },
  };
}

describe("l'album portable dans la fenêtre", () => {
  it("garde l'identité et les empreintes à travers les retouches", () => {
    let a = album();
    a = setFondDePage(a, 0, "gauche", "#f3ead8");
    a = moveSpread(a, 0, 1);
    a = placePhoto(a, 0, 0, { src: "a.jpg", focal: [0.5, 0.5] });
    expect(a.album_id).toBe(ID);
    expect(a.photos).toEqual(PHOTOS);
  });

  it("n'envoie au moteur ni `root` ni aucun chemin absolu", () => {
    const texte = JSON.stringify(setFondDePage(album(), 1, "droite", "#1a1a1a"));
    expect(texte).not.toContain('"root"');
    const chaines: string[] = [];
    const parcourir = (v: unknown): void => {
      if (typeof v === "string") chaines.push(v);
      else if (Array.isArray(v)) v.forEach(parcourir);
      else if (v && typeof v === "object")
        Object.entries(v).forEach(([k, x]) => {
          chaines.push(k);
          parcourir(x);
        });
    };
    parcourir(JSON.parse(texte));
    for (const s of chaines) {
      expect(s.startsWith("/") || /^[A-Za-z]:[\\/]/.test(s) || s.includes("/Users/")).toBe(false);
    }
  });
});
