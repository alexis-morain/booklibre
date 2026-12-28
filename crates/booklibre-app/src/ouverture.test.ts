// Les quatre modèles d'ouverture : rien ne se perd, rien ne sort de la page,
// rien ne se coupe, dans chaque format du catalogue.

import { execFileSync } from "node:child_process";
import { existsSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { beforeAll, describe, expect, it } from "vitest";
import { type Album, blocTitre, boiteDePage, type Slot, type Spread, spreadGeometry, templateCapacity } from "./album";
import { contraste, CONTRASTE_MIN, PAPIER, versRgb } from "./couleur";
import fixture from "./geometrie.fixture.json";
import { type Dump, setGeometrie, setGeometrieFormat } from "./geometrie";
import {
  carteDuVoyage,
  couleurDOuverture,
  type Demande,
  MODELES,
  lireOuverture,
  modeleDe,
  modeleParDefaut,
  nomSansDate,
  periode,
  photosOffertes,
  poserOuverture,
  lieuxDuPays,
  nomDuPays,
  refus,
  refuserPays,
  type Reperes,
  sejours,
  sejoursAProposer,
  transformable,
} from "./ouverture";
import { boiteExterne } from "./scene";

// Le moteur donne la géométrie des autres formats ; sans lui (poste sans build),
// le carré du fixture suffit.
const BINARY = fileURLToPath(new URL("../../../target/debug/booklibre", import.meta.url));
const FORMATS: [number, number][] = [[210, 210]];
if (existsSync(BINARY)) {
  for (const f of ["carre-30", "portrait-a4", "paysage-a4", "portrait-a5", "paysage-a5", "paysage-28x21", "portrait-20x25"]) {
    const d: Dump = JSON.parse(
      execFileSync(BINARY, ["--dump-geometry", "--format", f], { encoding: "utf8", maxBuffer: 16 * 1024 * 1024 }),
    );
    setGeometrieFormat(d);
    FORMATS.push([d.trim_mm.w, d.trim_mm.h]);
  }
}

beforeAll(() => setGeometrie(fixture as unknown as Dump));

let numero = 0;
const slot = (): Slot => ({ src: `p${numero++}.jpg`, focal: [0.5, 0.5] });
const planche = (template: string, n: number, plus: Partial<Spread> = {}): Spread => ({
  template,
  slots: Array.from({ length: n }, slot),
  ...plus,
});
const album = (w: number, h: number, ...spreads: Spread[]): Album => ({
  version: 1,
  title: "test",
  trim_mm: { w, h },
  bleed_mm: 3,
  spreads,
});
const srcs = (a: Album) => a.spreads.flatMap((s) => s.slots.map((x) => x.src)).sort();
const mesure = (s: string, mm: number) => s.length * mm * 0.55;

const demande = (a: Album, at: number, plus: Partial<Demande> = {}): Demande => ({
  at,
  mode: "inserer",
  modele: "couleur",
  titre: "Japon",
  dates: "7–16 juin 2019",
  recit: "",
  photo: photosOffertes(a, at)[0] ?? null,
  couleur: "#14213d",
  carte: { rapport: 1.3, mer: "#14213d" },
  collee: false,
  ...plus,
});

const LONG = "République démocratique du Congo et Anticonstitutionnellement";

describe("poser une ouverture", () => {
  for (const [w, h] of FORMATS)
    for (const modele of MODELES)
      for (const titre of ["Japon", LONG])
        it(`${modele}, ${w} × ${h}, « ${titre.slice(0, 12)} » : tout tient dans sa page`, () => {
          const a = album(w, h, planche("quad", 4, { caption: "Avant" }), planche("trio", 3, { caption: titre }));
          const avant = JSON.stringify(a);
          const r = poserOuverture(a, demande(a, 1, { modele, titre, recit: "Trois semaines à pied. ".repeat(12) }), mesure);
          expect(JSON.stringify(a)).toBe(avant);
          expect(srcs(r.album)).toEqual(srcs(a));
          for (const s of r.album.spreads) expect(s.slots).toHaveLength(templateCapacity(s.template));

          const s = r.album.spreads[r.at];
          expect(modeleDe(s)).toBe(modele);
          expect(s.caption).toBe(titre);
          expect(blocTitre(s)).toBe(0);
          // Le chapitre n'est pas nommé deux fois.
          expect(r.album.spreads.filter((x) => x.caption === titre)).toHaveLength(1);

          const g = spreadGeometry(r.album);
          const boites = s.objets!.map((o) => boiteExterne(o, 0));
          for (const [i, o] of s.objets!.entries()) {
            const page = boiteDePage(o.x + o.w / 2 > g.w / 2, g);
            expect(o.x).toBeGreaterThanOrEqual(page.x - 0.01);
            expect(o.x + o.w).toBeLessThanOrEqual(page.x + page.w + 0.01);
            expect(o.y).toBeGreaterThanOrEqual(page.y - 0.01);
            expect(o.y + o.h).toBeLessThanOrEqual(page.y + page.h + 0.01);
            for (const [j, b] of boites.entries()) {
              if (j <= i) continue;
              const separees =
                b.x >= boites[i].x + boites[i].w - 0.01 ||
                boites[i].x >= b.x + b.w - 0.01 ||
                b.y >= boites[i].y + boites[i].h - 0.01 ||
                boites[i].y >= b.y + b.h - 0.01;
              expect(separees, `${i} et ${j}`).toBe(true);
            }
          }
        });

  it("un autre nom laisse le sien au chapitre qui suit", () => {
    const a = album(210, 210, planche("quad", 4, { caption: "Tokyo" }));
    const r = poserOuverture(a, demande(a, 0), mesure);
    expect(r.album.spreads.map((s) => s.caption)).toEqual(["Japon", "Tokyo"]);
  });

  it("la date écrite par la composition ne fait pas un autre chapitre", () => {
    expect(nomSansDate("Kyoto, 9 June 2019")).toBe("Kyoto");
    expect(nomSansDate("Tokyo, 7 juin – 8 juin 2019")).toBe("Tokyo");
    expect(nomSansDate("Le soir, à Arashiyama")).toBe("Le soir, à Arashiyama");
    expect(nomSansDate("9 juin 2019")).toBe("9 juin 2019");
    const a = album(210, 210, planche("quad", 4, { caption: "Kyoto, 9 June 2019" }));
    const r = poserOuverture(a, demande(a, 0, { titre: "Kyoto" }), mesure);
    expect(r.album.spreads.map((s) => s.caption)).toEqual(["Kyoto", undefined]);
  });

  it("transformer garde le nombre de planches et la photo", () => {
    const a = album(210, 210, planche("solo", 1, { caption: "Japon" }), planche("duo", 2));
    const r = poserOuverture(a, demande(a, 0, { mode: "transformer" }), mesure);
    expect(r.album.spreads).toHaveLength(2);
    expect(srcs(r.album)).toEqual(srcs(a));
  });

  it("transformer change de modèle sans empiler les blocs", () => {
    const a = album(210, 210, planche("solo", 1, { caption: "Japon" }));
    const un = poserOuverture(a, demande(a, 0, { mode: "transformer" }), mesure).album;
    const deux = poserOuverture(un, demande(un, 0, { mode: "transformer", modele: "titre" }), mesure).album;
    expect(deux.spreads[0].objets).toHaveLength(2);
    expect(modeleDe(deux.spreads[0])).toBe("titre");
    // La couleur du premier modèle s'en va avec lui.
    expect(deux.spreads[0].fond_gauche).toBeUndefined();
    expect(lireOuverture(deux.spreads[0], spreadGeometry(deux))).toEqual({
      modele: "titre", titre: "Japon", dates: "7–16 juin 2019", recit: "",
    });
  });

  it.each(MODELES.flatMap((de) => MODELES.map((vers) => [de, vers] as const)))(
    "une ouverture « %s » devient « %s » sans en ajouter une seconde",
    (de, vers) => {
      const a = album(210, 210, planche("quad", 4, { caption: "Avant" }), planche("trio", 3, { caption: "Japon" }), planche("quad", 4));
      const un = poserOuverture(a, demande(a, 1, { modele: de }), mesure);
      const d = demande(un.album, un.at, { mode: "transformer", modele: vers });
      const deux = poserOuverture(un.album, d, mesure);
      expect(deux.at).toBe(un.at);
      expect(deux.album.spreads).toHaveLength(un.album.spreads.length);
      expect(modeleDe(deux.album.spreads[deux.at])).toBe(vers);
      expect(deux.album.spreads.filter((s) => s.caption === "Japon")).toHaveLength(1);
      // Seule une carte rend sa photo, à la réserve.
      const rendue = vers === "carte" && de !== "carte" ? 1 : 0;
      expect(srcs(deux.album)).toHaveLength(srcs(a).length - rendue);
      expect(new Set(srcs(deux.album)).size).toBe(srcs(deux.album).length);
    },
  );

  it("la carte d'un voyage importé garde ses étapes", () => {
    const carte = (debut: number, fin: number) => ({ type: "carte" as const, debut, fin, x: 0, y: 0, w: 90, h: 90 });
    const a = album(
      210, 210,
      planche("vide", 0, { objets: [carte(0, 9), carte(0, 3)] }),
      planche("quad", 4),
      planche("vide", 0, { objets: [carte(3, 6)] }),
      planche("quad", 4),
      planche("quad", 4),
    );
    expect(carteDuVoyage(a, 0, 2)).toEqual({ debut: 0, fin: 3 });
    expect(carteDuVoyage(a, 2, 4)).toEqual({ debut: 3, fin: 6 });
    expect(carteDuVoyage(a, 4, 5)).toEqual({ debut: 0, fin: 9 });
    expect(carteDuVoyage(album(210, 210, planche("quad", 4)), 0, 1)).toBeNull();
    const source = { debut: 3, fin: 6 };
    const r = poserOuverture(a, demande(a, 2, { modele: "carte", carte: { rapport: 1, mer: "#14213d", source } }), mesure);
    const posee = r.album.spreads[r.at].objets!.find((o) => o.type === "carte")!;
    expect(posee).toMatchObject(source);
    expect(posee).not.toHaveProperty("source");
  });

  it("une planche à plusieurs photos ou à blocs libres ne se transforme pas", () => {
    expect(transformable(planche("duo", 2), "couleur", spreadGeometry(album(210, 210)))).toBe(false);
    const bloc = { type: "texte" as const, texte: "note", x: 10, y: 10, w: 30, h: 10, taille_pt: 10 };
    expect(transformable(planche("solo", 1, { objets: [bloc] }), "couleur", spreadGeometry(album(210, 210)))).toBe(false);
    expect(transformable(planche("solo", 1), "couleur", spreadGeometry(album(210, 210)))).toBe(true);
  });

  it("une planche vidée de sa seule photo s'en va, et l'ouverture prend sa place", () => {
    const a = album(210, 210, planche("solo", 1), planche("duo", 2));
    const r = poserOuverture(a, demande(a, 0), mesure);
    expect(r.album.spreads).toHaveLength(2);
    expect(srcs(r.album)).toEqual(srcs(a));
    expect(modeleDe(r.album.spreads[r.at])).toBe("couleur");
  });
});

describe("ce qui est proposé", () => {
  it("le modèle du chapitre d'avant", () => {
    const a = album(210, 210, planche("quad", 4, { caption: "Japon" }), planche("quad", 4, { caption: "Corée" }));
    expect(modeleParDefaut(a, 0)).toBe("couleur");
    const r = poserOuverture(a, demande(a, 0, { modele: "photo" }), mesure).album;
    expect(modeleParDefaut(r, r.spreads.length - 1)).toBe("photo");
  });

  it("les photos du chapitre seulement, jamais d'une planche figée", () => {
    const a = album(
      210, 210,
      planche("quad", 4, { caption: "A" }),
      planche("quad", 4, { locked: true }),
      planche("quad", 4, { caption: "B" }),
    );
    expect(new Set(photosOffertes(a, 0).map((p) => p.planche))).toEqual(new Set([0]));
  });

  it("jamais la photo dont le départ emporterait un nom de chapitre", () => {
    const a = album(210, 210, planche("solo", 1, { caption: "Tokyo" }), planche("duo", 2));
    expect(photosOffertes(a, 0).map((p) => p.planche)).toEqual([1, 1]);
  });

  it("un modèle impossible dit pourquoi", () => {
    const d = { at: 0, photo: null, carte: null, collee: false };
    expect(refus({ ...d, modele: "carte" })).toBe("ouverture.refus.lieux");
    expect(refus({ ...d, modele: "photo" })).toBe("ouverture.refus.photo");
    expect(refus({ ...d, modele: "couleur", collee: true })).toBe("ouverture.refus.collee");
  });

  it("les dates, du premier au dernier jour", () => {
    expect(periode(["2019-06-16", "2019-06-07"], "fr")).toMatch(/^7\s?–\s?16 juin 2019$/);
    expect(periode(["2019-06-07"], "fr")).toBe("7 juin 2019");
    expect(periode(["2019-06-07", "2019-07-02"], "en")).toMatch(/7 June\s?–\s?2 July 2019/);
    expect(periode([], "fr")).toBe("");
  });

  it("la couleur porte toujours un texte clair", () => {
    for (const teintes of [["#f4e9c8"], ["#ffffff", "#eeeeee"], ["#e8b04a", "#1d4e6b"], []]) {
      const c = versRgb(couleurDOuverture(teintes))!;
      expect(contraste(c, PAPIER), teintes.join()).toBeGreaterThanOrEqual(CONTRASTE_MIN);
    }
    expect(couleurDOuverture(["#e8b04a", "#1d4e6b"])).toBe("#1d4e6b");
  });
});

describe("la proposition par pays", () => {
  const livre = (...pays: (string | null)[][]) => {
    const reperes: Reperes = {};
    const a = album(
      210,
      210,
      ...pays.map((p) => {
        const s = planche(p.length === 1 ? "full1" : p.length === 2 ? "duo" : "trio", p.length);
        s.slots.forEach((x, i) => {
          if (p[i]) reperes[x.src] = { pays: p[i]!, jour: "2019-06-07" };
        });
        return s;
      }),
    );
    return { a, reperes };
  };
  const dits = (a: Album, r: Reperes) => sejoursAProposer(a, r).map((s) => [s.cle, s.at, s.fin]);

  it("propose une page par pays, à la planche où il commence", () => {
    const { a, reperes } = livre(["FR", "FR"], ["FR", "FR"], ["IT", null, "IT"], ["IT", "IT"], ["CH", "CH"], ["CH", "CH"]);
    expect(dits(a, reperes)).toEqual([["FR", 0, 2], ["IT", 2, 4], ["CH", 4, 6]]);
  });

  it("ne dit rien sans position", () => {
    const { a, reperes } = livre([null, null], [null, null, null]);
    expect(dits(a, reperes)).toEqual([]);
    expect(dits(a, {})).toEqual([]);
  });

  it("une frontière proche ou une escale ne fait pas un pays", () => {
    const { a, reperes } = livre(["FR", "FR"], ["FR", "CH", "CH"], ["CH", "FR"], ["FR", "FR"]);
    expect(sejours(a, reperes).map((x) => [x.cle, x.at, x.fin])).toEqual([["FR", 0, 4]]);
  });

  it("un pays visité deux fois a deux ouvertures, refusées chacune", () => {
    const { a, reperes } = livre(["FR", "FR"], ["FR", "FR"], ["IT", "IT"], ["IT", "IT"], ["FR", "FR"], ["FR", "FR"]);
    expect(dits(a, reperes).map((x) => x[0])).toEqual(["FR", "IT", "FR-2"]);
    expect(dits(refuserPays(a, "FR"), reperes).map((x) => x[0])).toEqual(["IT", "FR-2"]);
  });

  it("une planche à cheval reste au pays qui y a le plus de photos", () => {
    const { a, reperes } = livre(["FR", "FR"], ["FR", "FR"], ["FR", "FR", "IT"], ["IT", "IT"], ["IT", "IT"]);
    expect(dits(a, reperes)[1]).toEqual(["IT", 3, 5]);
  });

  it("le premier pays s'annonce en tête, après la page blanche, même si le livre s'ouvre sans position", () => {
    const { a, reperes } = livre([], [null, null], ["FR", "FR"], ["FR", "FR"], ["JP", "JP"], ["JP", "JP"]);
    expect(dits(a, reperes)).toEqual([["FR", 1, 4], ["JP", 4, 6]]);
  });

  it("l'ouverture passe devant la carte du pays qu'un voyage importé a posée", () => {
    const { a, reperes } = livre(["FR", "FR"], ["FR", "FR"], ["IT", "IT"], ["IT", "IT"]);
    const carte = planche("vide", 0, { objets: [{ type: "carte", debut: 2, fin: 4, x: 0, y: 0, w: 100, h: 100 }] });
    a.spreads.splice(2, 0, carte);
    expect(dits(a, reperes)[1]).toEqual(["IT", 2, 5]);
    const s = sejours(a, reperes)[1];
    const pose = poserOuverture(a, demande(a, s.at, { modele: "photo" }), mesure);
    expect(dits(pose.album, reperes).map((x) => x[0])).toEqual(["FR"]);
  });

  it("un livre d'un seul pays n'en change pas : rien à proposer", () => {
    const { a, reperes } = livre([], [null, null], ["JP", "JP"], ["JP", "JP"]);
    expect(dits(a, reperes)).toEqual([]);
  });

  it.each(MODELES)("l'ouverture « %s » posée, le pays n'est plus proposé et les autres restent", (modele) => {
    const { a, reperes } = livre(["FR", "FR", "FR"], ["FR", "FR", "FR"], ["IT", "IT", "IT"], ["IT", "IT", "IT"]);
    for (const cle of ["FR", "IT"]) {
      const s = sejours(a, reperes).find((x) => x.cle === cle)!;
      const pose = poserOuverture(a, demande(a, s.at, { modele }), mesure);
      expect(pose.album).not.toBe(a);
      expect(dits(pose.album, reperes).map((x) => x[0])).toEqual(cle === "FR" ? ["IT"] : ["FR"]);
    }
  });

  it("dit les pays dans la langue de l'app", () => {
    expect(nomDuPays("JP", "fr")).toBe("Japon");
    expect(nomDuPays("DE", "en")).toBe("Germany");
    expect(nomDuPays("HK", "fr")).toBe("Hong Kong");
    expect(nomDuPays("?", "fr")).toBe("?");
  });

  it("la carte d'un pays ne garde que ses lieux", () => {
    const reperes: Reperes = { a: { pays: "FR", lat: 45.9, lon: 6.1 }, b: { pays: "IT", lat: 45.5, lon: 9.2 } };
    const lieux = [
      { id: "annecy", lat: 45.9, lon: 6.13 },
      { id: "milan", lat: 45.46, lon: 9.19 },
    ];
    expect(lieuxDuPays(lieux, reperes, "IT")).toEqual({ annecy: { masque: true } });
    expect(lieuxDuPays([lieux[1]], reperes, "IT")).toBeUndefined();
  });
});
