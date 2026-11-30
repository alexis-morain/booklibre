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
  carnetAVenir,
  changerDeTheme,
  densiteChange,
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

// Changer de thème : un seul pas, retirer l'ancien puis poser le nouveau (T-s2).
describe("changer de thème", () => {
  const police = (n: string) => ({ fichier: `objet-${n}.ttf`, postscript: n, nom: n });
  const A: Theme = {
    id: "a",
    nom_fr: "A",
    nom_en: "A",
    police_titres: "TA",
    couverture_fond: "#111111",
    pages_fonds: ["#aaaaaa", "#bbbbbb"],
    pages_regle: "alterne",
    legendes: "date",
    densite: "aeree",
  };
  const B: Theme = {
    id: "b",
    nom_fr: "B",
    nom_en: "B",
    police_titres: "TB",
    pages_fonds: ["#cccccc"],
    legendes: "lieu",
  };
  const fa: Faces = { titres: police("TA") };
  const fb: Faces = { titres: police("TB") };
  const nu = (): Album =>
    ({
      title: "Corse",
      trim_mm: { w: 210, h: 210 },
      spreads: [0, 1, 2].map((i) => ({ template: "duo", slots: [], edited: i === 2 })),
    }) as unknown as Album;

  it("va de l'un à l'autre : les valeurs de l'ancien partent, celles du nouveau entrent", () => {
    const sous_a = appliquerTheme(nu(), A, fa);
    const sous_b = changerDeTheme(sous_a, { theme: A, faces: fa }, { theme: B, faces: fb });
    expect(sous_b.theme).toBe("b");
    expect(sous_b.police_titres).toEqual(fb.titres);
    expect(sous_b.cover?.fond).toBeUndefined();
    expect(sous_b.densite).toBeUndefined();
    expect(sous_b.legendes?.contenu).toBe("lieu");
    expect(sous_b.spreads.map((s) => s.fond_gauche)).toEqual(["#cccccc", "#cccccc", undefined]);
  });

  it("égale retirer puis poser, au détail près", () => {
    const sous_a = appliquerTheme(nu(), A, fa);
    expect(changerDeTheme(sous_a, { theme: A, faces: fa }, { theme: B, faces: fb })).toEqual(
      appliquerTheme(retirerTheme(sous_a, A, fa), B, fb),
    );
  });

  it("« Sans thème » ne fait que retirer, et revient à l'album d'avant", () => {
    const avant = nu();
    const sous_a = appliquerTheme(avant, A, fa);
    const sans = changerDeTheme(sous_a, { theme: A, faces: fa }, null);
    expect(sans).toEqual(avant);
    // Et d'aucun thème à un thème : poser seulement.
    expect(changerDeTheme(avant, null, { theme: A, faces: fa })).toEqual(sous_a);
  });

  it("aller-retour A → B → A : l'album est celui de la pose de A", () => {
    const sous_a = appliquerTheme(nu(), A, fa);
    const b = changerDeTheme(sous_a, { theme: A, faces: fa }, { theme: B, faces: fb });
    const a = changerDeTheme(b, { theme: B, faces: fb }, { theme: A, faces: fa });
    expect(a).toEqual(sous_a);
  });

  it("garde ce que l'utilisateur a changé : une couleur à lui, une planche prise en main", () => {
    let a = appliquerTheme(nu(), A, fa);
    a = { ...a, cover: { ...a.cover!, fond: "#123456" }, densite: "dense" };
    a.spreads[0] = { ...a.spreads[0], fond_gauche: "#fedcba" };
    const b = changerDeTheme(a, { theme: A, faces: fa }, { theme: B, faces: fb });
    // Couverture et densité de la main : ni retirées, ni écrasées (B n'en dit rien).
    expect(b.cover?.fond).toBe("#123456");
    expect(b.densite).toBe("dense");
    // Le fond de la planche 0 était à lui : B le recouvre seulement parce que la
    // planche n'est pas épinglée, la règle de T-s1 (poser écrase, retirer compare).
    expect(b.spreads[2].fond_gauche).toBeUndefined();
  });

  it("ne modifie pas son entrée", () => {
    const sous_a = appliquerTheme(nu(), A, fa);
    const avant = JSON.stringify(sous_a);
    changerDeTheme(sous_a, { theme: A, faces: fa }, { theme: B, faces: fb });
    expect(JSON.stringify(sous_a)).toBe(avant);
  });

  it("pose la langue de l'interface sur des légendes que le thème fait naître", () => {
    const b = changerDeTheme(nu(), null, { theme: B, faces: fb }, "en");
    expect(b.legendes).toMatchObject({ contenu: "lieu", langue: "en" });
    // Une langue déjà réglée par l'album reste la sienne.
    const deja = { ...nu(), legendes: { contenu: "date", date: "jour", langue: "fr" } } as Album;
    expect(changerDeTheme(deja, null, { theme: B, faces: fb }, "en").legendes?.langue).toBe("fr");
  });

  it("dit si la densité change, pour que l'écran le dise", () => {
    expect(densiteChange(nu(), appliquerTheme(nu(), A, fa))).toBe(true);
    expect(densiteChange(nu(), appliquerTheme(nu(), B, fb))).toBe(false);
  });
});

// « Si je reprends un ancien album je ne peux pas modifier le thème » : la cause
// n'est pas dans ces fonctions (elles ne lisent jamais `album.theme` pour
// refuser), elle est dans l'écran — le choix vivait dans un panneau nommé
// « Police ». Ce test tient la moitié pure : un album d'avant les thèmes, sans
// aucun des champs qu'ils posent, accepte un thème et un autre, sans déplacer
// une photo ni changer une disposition.
describe("un album d'avant les thèmes", () => {
  const ancien = (): Album =>
    ({
      version: 4,
      title: "Japon",
      root: "/photos",
      trim_mm: { w: 210, h: 210 },
      bleed_mm: 3,
      spreads: [
        { template: "duo", slots: [{ src: "a.jpg", focal: [0.5, 0.5] }, { src: "b.jpg", focal: [0.4, 0.6] }], caption: "Kyoto" },
        { template: "g_1x2l_2x1l_k3w5", slots: [{ src: "c.jpg", focal: [0.5, 0.5] }], edited: true },
      ],
      cover: { title: "Japon" },
    }) as unknown as Album;
  const V: Theme = {
    id: "vacances",
    nom_fr: "Vacances",
    nom_en: "Holidays",
    couverture_fond: "#fdf6e3",
    pages_fonds: ["#fffdf7"],
    legendes: "lieu",
    carnet: "k5w6",
  };
  const M: Theme = { id: "mariage", nom_fr: "Mariage", nom_en: "Wedding", pages_fonds: ["#ffffff"] };

  it("prend un thème, puis un autre, puis aucun, sans que l'ancien ait jamais existé", () => {
    const a = ancien();
    expect("theme" in a).toBe(false);
    const sousV = changerDeTheme(a, null, { theme: V, faces: {} });
    expect(sousV.theme).toBe("vacances");
    expect(sousV.cover?.fond).toBe("#fdf6e3");
    const sousM = changerDeTheme(sousV, { theme: V, faces: {} }, { theme: M, faces: {} });
    expect(sousM.theme).toBe("mariage");
    expect(sousM.cover?.fond).toBeUndefined();
    expect(changerDeTheme(sousM, { theme: M, faces: {} }, null)).toEqual(a);
  });

  it("ne déplace jamais une photo et ne change aucune disposition", () => {
    const a = ancien();
    const b = changerDeTheme(a, null, { theme: V, faces: {} });
    expect(b.spreads.map((s) => s.slots)).toEqual(a.spreads.map((s) => s.slots));
    expect(b.spreads.map((s) => s.template)).toEqual(a.spreads.map((s) => s.template));
    expect(b.spreads.length).toBe(a.spreads.length);
    // La planche prise en main garde ses fonds.
    expect(b.spreads[1].fond_gauche).toBeUndefined();
    expect(b.spreads[0].fond_gauche).toBe("#fffdf7");
  });

  it("dit quand le carnet du thème ne viendra qu'à la prochaine composition", () => {
    const a = ancien();
    // Vacances demande le carnet, et l'album n'est pas déjà sous Vacances.
    expect(carnetAVenir(a, V)).toBe(true);
    // Mariage ne le demande pas ; ni « Sans thème ».
    expect(carnetAVenir(a, M)).toBe(false);
    expect(carnetAVenir(a, undefined)).toBe(false);
    // Déjà sous Vacances : rien de neuf à annoncer.
    expect(carnetAVenir({ ...a, theme: "vacances" }, V)).toBe(false);
  });
});
