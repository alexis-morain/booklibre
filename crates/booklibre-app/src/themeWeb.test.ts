// La table des faces du navigateur tient au dossier du moteur et aux thèmes
// livrés : une famille citée par un thème et absente d'ici, ou un fichier
// renommé, rougit ici plutôt qu'en démo.

import { existsSync, readdirSync, readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";
import { adresseDeFaceWeb, FACES_WEB, facesWebDuTheme } from "./themeWeb";
import type { Theme } from "./theme";

const racine = (p: string) => fileURLToPath(new URL(`../../booklibre-core/assets/${p}`, import.meta.url));

describe("les faces des thèmes dans un navigateur", () => {
  it("chaque face de la table est un fichier du moteur, et le moteur n'en a pas d'autre", () => {
    const sur_disque = readdirSync(racine("polices-themes")).filter((f) => f.endsWith(".ttf")).sort();
    expect(Object.values(FACES_WEB).map((f) => f.fichier).sort()).toEqual(sur_disque);
  });

  it("chaque famille que citent les thèmes livrés est servie", () => {
    const tomls = readdirSync(racine("themes")).filter((f) => f.endsWith(".toml"));
    expect(tomls.length).toBeGreaterThanOrEqual(5);
    for (const f of tomls) {
      const src = readFileSync(racine(`themes/${f}`), "utf8");
      for (const m of src.matchAll(/^police\.(?:texte|titres)\s*=\s*"([^"]+)"/gm)) {
        expect(FACES_WEB[m[1].toLowerCase()], `${f} : ${m[1]}`).toBeDefined();
        expect(existsSync(racine(`polices-themes/${FACES_WEB[m[1].toLowerCase()].fichier}`))).toBe(true);
      }
    }
  });

  it("rend des fiches de la grammaire `objet-*` pour les titres, et sert les octets au bon endroit", () => {
    const t: Theme = {
      id: "x",
      nom_fr: "X",
      nom_en: "X",
      police_texte: "EB Garamond",
      police_titres: "Cormorant Garamond",
    };
    const f = facesWebDuTheme(t, "/demo/");
    expect(f.titres?.fichier).toMatch(/^objet-[A-Za-z0-9-]{1,64}\.ttf$/);
    expect(adresseDeFaceWeb(f.titres!.fichier)).toBe("/demo/fonts/themes/CormorantGaramond-SemiBold.ttf");
    expect(adresseDeFaceWeb(f.texte!.fichier)).toBe("/demo/fonts/themes/EBGaramond-Regular.ttf");
    // Deux thèmes ne se partagent jamais un nom : le ⌘Z retrouve la bonne face.
    const g = facesWebDuTheme({ ...t, police_texte: "Nunito" }, "/demo/");
    expect(g.texte?.fichier).not.toBe(f.texte?.fichier);
    expect(adresseDeFaceWeb(f.texte!.fichier)).toBe("/demo/fonts/themes/EBGaramond-Regular.ttf");
    // Une famille inconnue laisse le champ : rien n'est posé ni retiré.
    expect(facesWebDuTheme({ ...t, police_texte: "Comic Papyrus", police_titres: undefined }, "/")).toEqual({});
  });
});
