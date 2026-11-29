// Le miroir TypeScript du thème, tenu à ce que le moteur a écrit.
//
// `theme.fixture.json` est écrite par `theme.rs` (voir son test de parité) : les
// mêmes albums, les mêmes thèmes, ce que le moteur en fait. Si ce test
// rougit, c'est le port qui est faux, le moteur écrit le PDF.

import { execFileSync } from "node:child_process";
import { existsSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";
import type { Album } from "./album";
import fixture from "./theme.fixture.json";
import {
  appliquerTheme,
  fondDeLaPlanche,
  retirerTheme,
  setThemes,
  themeDe,
  themes,
  type Faces,
  type Theme,
} from "./theme";

type Cas = {
  nom: string;
  theme: Theme;
  faces: Faces;
  album: Album;
  applique: Album;
  a_retirer: Album;
  retire: Album;
};

const CAS = fixture as unknown as Cas[];

describe("le thème, miroir du moteur", () => {
  it.each(CAS.map((c) => [c.nom, c] as const))("pose comme le moteur : %s", (_n, c) => {
    expect(appliquerTheme(c.album, c.theme, c.faces)).toEqual(c.applique);
  });

  it.each(CAS.map((c) => [c.nom, c] as const))("retire comme le moteur : %s", (_n, c) => {
    expect(retirerTheme(c.a_retirer, c.theme, c.faces)).toEqual(c.retire);
  });

  it("la fixture couvre ce qu'elle prétend : pose, retouches, rien, sans pose", () => {
    expect(CAS.map((c) => c.nom)).toEqual([
      "alterne",
      "uni_sans_faces",
      "album_habite",
      "retrait_apres_retouches",
      "rien_et_equilibree",
      "propose_sans_pose",
    ]);
    // La sonde mord : poser change l'album, et les planches de l'utilisateur
    // n'ont pas bougé.
    const [alterne] = CAS;
    expect(alterne.applique).not.toEqual(alterne.album);
    expect(alterne.applique.spreads[3]).toEqual(alterne.album.spreads[3]);
    expect(alterne.applique.spreads[4]).toEqual(alterne.album.spreads[4]);
  });

  it("ne modifie jamais ses entrées", () => {
    const c = CAS[0];
    const avant = JSON.stringify(c.album);
    appliquerTheme(c.album, c.theme, c.faces);
    retirerTheme(c.a_retirer, c.theme, c.faces);
    expect(JSON.stringify(c.album)).toBe(avant);
  });

  it("alterne la palette en tournant, uni la première, aucun rien", () => {
    const t: Theme = { id: "x", nom_fr: "X", nom_en: "X", pages_fonds: ["#111111", "#222222"] };
    expect([0, 1, 2, 3].map((i) => fondDeLaPlanche(t, i))).toEqual(Array(4).fill("#111111"));
    const a: Theme = { ...t, pages_regle: "alterne" };
    expect([0, 1, 2, 3].map((i) => fondDeLaPlanche(a, i))).toEqual(["#111111", "#222222", "#111111", "#222222"]);
    const n: Theme = { ...t, pages_regle: "aucun" };
    expect(fondDeLaPlanche(n, 0)).toBeUndefined();
    expect(fondDeLaPlanche({ id: "y", nom_fr: "Y", nom_en: "Y" }, 0)).toBeUndefined();
  });

  it("tient la liste que bridge.ts pose", () => {
    const t = CAS[0].theme;
    setThemes([t]);
    expect(themes()).toEqual([t]);
    expect(themeDe(t.id)).toEqual(t);
    expect(themeDe("absent")).toBeUndefined();
    setThemes([]);
  });
});

// Le dump du moteur se lit comme le type : sauté sans binaire, comme `parity.test.ts`.
const BINAIRE = fileURLToPath(new URL("../../../target/release/booklibre", import.meta.url));
describe.skipIf(!existsSync(BINAIRE))("les thèmes que le moteur envoie", () => {
  it("se lisent en tableau (vide tant qu'aucun thème réel n'est livré)", () => {
    const dump = JSON.parse(execFileSync(BINAIRE, ["--dump-themes"], { encoding: "utf8" }));
    expect(Array.isArray(dump)).toBe(true);
    for (const t of dump as Theme[]) {
      expect(typeof t.id).toBe("string");
      expect(typeof t.nom_fr).toBe("string");
    }
  });
});
