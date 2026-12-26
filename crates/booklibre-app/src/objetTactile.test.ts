// Ce qu'un doigt fait d'un texte ou d'un dessin posé sur une planche, sans
// écran : la pose, les bornes, le texte vide, et l'aller-retour entre le repère
// du fichier et celui de l'écran.

import { describe, expect, it } from "vitest";
import type { Album, Objet, Spread } from "./album";
import { PT_MM, spreadGeometry } from "./album";
import { addOrnement, addSticker, gardesDePose } from "./edits";
import fixture from "./geometrie.fixture.json";
import { Dump, setGeometrie } from "./geometrie";
import {
  auCorps,
  avecPose,
  autrePage,
  corpsVoisin,
  couvrePresque,
  ecrireObjet,
  finDuGeste,
  grandir,
  hauteurDuTexte,
  pageLibre,
  pivoter,
  poseDe,
  poserDessin,
  prises,
  suivre,
  type Prise,
} from "./objetTactile";
import { corners, horsMarge, traverseLePli } from "./scene";

setGeometrie(fixture as unknown as Dump);
const f = fixture as unknown as { trim_mm: { w: number; h: number }; bleed_mm: number };
const mesure = (s: string, mm: number) => s.length * mm * 0.5;
const album = (s: Partial<Spread> = {}) =>
  ({
    version: 8,
    title: "Corse",
    trim_mm: f.trim_mm,
    bleed_mm: f.bleed_mm,
    spreads: [{ template: "duo_paysage", slots: [], ...s }],
  }) as unknown as Album;
const g = spreadGeometry(album());
const objets = (a: Album) => a.spreads[0].objets ?? [];
const pose1 = (texte = "Bonjour") => ecrireObjet(album(), 0, null, false, texte, mesure);
type Texte = Extract<Objet, { type: "texte" }>;
const bloc = (a: Album, i = 0) => objets(a)[i] as Texte;
const prise = (o: Objet, mode: Prise["mode"], plus: Partial<Prise> = {}): Prise => ({
  mode,
  coin: 2,
  objet: o,
  geom: g,
  gaucheInterdite: false,
  centre: { x: 0, y: 0 },
  depart: { x: 0, y: 0 },
  ...plus,
});

describe("écrire un texte sur la page", () => {
  it("naît sur sa page, dans la marge, à la hauteur de ses lignes", () => {
    const o = bloc(pose1());
    const p = poseDe(o, g);
    expect(o.texte).toBe("Bonjour");
    expect(o.h).toBeCloseTo(hauteurDuTexte(o, mesure));
    expect(p.rect.x + p.rect.w).toBeLessThan(g.w / 2);
    expect(horsMarge(p.rect, 0, g)).toBe(false);
  });

  it("naît sur la page de droite quand on la demande", () => {
    const o = bloc(ecrireObjet(album(), 0, null, true, "Bonjour", mesure));
    expect(o.x).toBeGreaterThan(g.w / 2);
  });

  it("ne laisse rien d'un texte vide, neuf ou vidé", () => {
    const a = album();
    expect(ecrireObjet(a, 0, null, false, "", mesure)).toBe(a);
    expect(ecrireObjet(pose1(), 0, 0, false, "", mesure).spreads[0].objets).toBeUndefined();
  });

  it("grandit vers le bas quand le texte s'allonge, son haut en place", () => {
    const a = pose1();
    const b = ecrireObjet(a, 0, 0, false, "un\ndeux\ntrois", mesure);
    expect(poseDe(bloc(b), g).rect.y).toBeCloseTo(poseDe(bloc(a), g).rect.y);
    expect(bloc(b).h).toBeGreaterThan(bloc(a).h);
  });

  it("réduit le corps plutôt que de sortir de la page", () => {
    const long = "Le sentier longe la mer ".repeat(60).trim();
    const o = bloc(pose1(long));
    const { page } = gardesDePose(album(), album().spreads[0], false);
    expect(o.taille_pt).toBeLessThan(26);
    expect(o.h).toBeLessThanOrEqual(page.h + 1e-6);
    expect(o.y).toBeGreaterThanOrEqual(page.y - 1e-6);
  });
});

describe("la pose, entre le fichier et l'écran", () => {
  it("fait l'aller et le retour sans rien perdre", () => {
    const o = { ...bloc(pose1()), angle: 30 };
    const r = avecPose(o, poseDe(o, g), g);
    expect(r.y).toBeCloseTo(o.y);
    expect(r).toMatchObject({ x: o.x, w: o.w, h: o.h, angle: 30 });
  });

  it("n'écrit pas un angle nul", () => {
    const o = bloc(pose1());
    expect("angle" in avecPose({ ...o, angle: 12 }, { ...poseDe(o, g), angle: 0 }, g)).toBe(false);
  });
});

describe("déplacer", () => {
  it("suit le doigt : descendre à l'écran baisse le y du fichier", () => {
    const o = bloc(pose1());
    const r = suivre(prise(o, "deplacer"), { x: 5, y: 10 }, mesure);
    expect(r.x).toBeCloseTo(o.x + 5);
    expect(r.y).toBeCloseTo(o.y - 10);
  });

  it("bute au pli, puis saute sur l'autre page", () => {
    const o = bloc(pose1());
    for (const dx of [0, 20, 40, 60, 80, 120, 180]) {
      const r = suivre(prise(o, "deplacer"), { x: dx, y: 0 }, mesure);
      expect(traverseLePli(poseDe(r, g).rect, 0, g)).toBe(false);
    }
    expect(suivre(prise(o, "deplacer"), { x: 180, y: 0 }, mesure).x).toBeGreaterThan(g.w / 2);
  });

  it("ne va pas sur la page collée dans la couverture", () => {
    const o = bloc(ecrireObjet(album(), 0, null, true, "Bonjour", mesure));
    const r = suivre(prise(o, "deplacer", { gaucheInterdite: true }), { x: -300, y: 0 }, mesure);
    expect(r.x).toBeGreaterThanOrEqual(g.w / 2 - 1e-6);
  });

  it("ne perd jamais l'objet hors de la planche", () => {
    const r = poseDe(suivre(prise(bloc(pose1()), "deplacer"), { x: -999, y: 999 }, mesure), g).rect;
    expect(r.x + r.w / 2).toBeCloseTo(0);
    expect(r.y + r.h / 2).toBeCloseTo(g.h);
  });
});

describe("élargir un texte", () => {
  const long = () => bloc(pose1("Le sentier longe la mer jusqu'à la tour"));

  it("replie les lignes et cale la hauteur, le bord opposé en place", () => {
    const o = long();
    const r = suivre(prise(o, "elargir", { coin: 2 }), { x: -40, y: 25 }, mesure) as Texte;
    expect(r.w).toBeCloseTo(o.w - 40);
    expect(r.x).toBeCloseTo(o.x);
    expect(r.h).toBeCloseTo(hauteurDuTexte(r, mesure));
    expect(r.h).toBeGreaterThan(o.h);
    const l = suivre(prise(o, "elargir", { coin: 3 }), { x: 40, y: 0 }, mesure);
    expect(l.x + l.w).toBeCloseTo(o.x + o.w);
  });

  it("garde une largeur qu'un doigt sait reprendre, sans se retourner", () => {
    const o = long();
    const r = suivre(prise(o, "elargir"), { x: -900, y: 0 }, mesure);
    expect(r.w).toBeCloseTo(15);
    expect(r.x).toBeCloseTo(o.x);
  });

  it("ne dépasse pas une page", () => {
    const r = suivre(prise(long(), "elargir"), { x: 900, y: 0 }, mesure);
    expect(r.w).toBeLessThanOrEqual(g.w / 2 + 1e-6);
    expect(traverseLePli(poseDe(r, g).rect, 0, g)).toBe(false);
  });

  it("s'élargit le long de ses propres bords une fois tourné", () => {
    const o = { ...long(), angle: 90 };
    // À 90° dans le sens du fichier, la droite du texte regarde vers le haut.
    const r = suivre(prise(o, "elargir"), { x: 0, y: -10 }, mesure);
    expect(r.w).toBeCloseTo(o.w + 10);
  });
});

describe("agrandir un dessin", () => {
  const dessin = (rapport: number) => {
    const { page } = gardesDePose(album(), album().spreads[0], false);
    return objets(addSticker(album(), 0, page, "voyage", "x", rapport))[0];
  };

  it("garde la forme du dessin", () => {
    for (const rapport of [0.5, 1, 20]) {
      const o = dessin(rapport);
      const r = suivre(prise(o, "agrandir"), { x: 12, y: 3 }, mesure);
      expect(r.w / r.h).toBeCloseTo(rapport);
      expect(r.w).toBeGreaterThan(o.w);
    }
  });

  it("reste sur sa page même agrandi sans fin", () => {
    const r = suivre(prise(dessin(1), "agrandir"), { x: 900, y: 900 }, mesure);
    expect(r.w).toBeLessThanOrEqual(g.w / 2 + 1e-6);
    expect(traverseLePli(poseDe(r, g).rect, 0, g)).toBe(false);
  });

  it("par bouton, grandit autour de son centre", () => {
    const o = dessin(1);
    const r = grandir(o, 1.2, g);
    expect(r.w).toBeCloseTo(o.w * 1.2);
    expect(r.x + r.w / 2).toBeCloseTo(o.x + o.w / 2);
    expect(r.y + r.h / 2).toBeCloseTo(o.y + o.h / 2);
  });
});

describe("tourner", () => {
  const o = () => bloc(pose1());
  const vers = (x: number, y: number) =>
    suivre(prise(o(), "tourner", { depart: { x: 0, y: -10 } }), { x, y }, mesure).angle ?? 0;

  it("suit le doigt : vers la droite, l'angle du fichier baisse", () => {
    // Du haut vers la droite de l'écran, un quart de tour horaire.
    expect(vers(10, 10)).toBe(-90);
    expect(vers(-10, 10)).toBe(90);
  });

  it("s'aimante au droit, où l'on vise", () => {
    expect(vers(0.3, 0)).toBe(0);
  });

  it("par bouton, va au cran suivant et reste sur sa page", () => {
    expect(pivoter({ ...o(), angle: 7 }, 1, g).angle).toBe(15);
    expect(pivoter({ ...o(), angle: 15 }, -1, g).angle).toBeUndefined();
    const r = pivoter({ ...o(), x: 0.5 * g.w - o().w, angle: 75 }, 1, g);
    expect(traverseLePli(poseDe(r, g).rect, r.angle ?? 0, g)).toBe(false);
  });
});

describe("régler", () => {
  it("change de corps, d'interligne et de hauteur ensemble", () => {
    const o = { ...bloc(pose1("un\ndeux")), interligne_mm: 20 };
    const r = auCorps(o, 13, g, mesure);
    expect(r).toMatchObject({ taille_pt: 13, interligne_mm: 10 });
    expect(r.h).toBeCloseTo(10 + 13 * PT_MM * 1.35);
  });

  it("monte et descend de corps en corps, sans sortir de l'échelle", () => {
    expect(corpsVoisin(26, 1)).toBe(32);
    expect(corpsVoisin(26, -1)).toBe(22);
    expect(corpsVoisin(27.5, -1)).toBe(26);
    expect(corpsVoisin(96, 1)).toBeNull();
    expect(corpsVoisin(6, -1)).toBeNull();
  });

  it("passe sur l'autre page et en revient", () => {
    const o = bloc(pose1());
    const r = autrePage(o, g);
    expect(r.x).toBeCloseTo(o.x + g.w / 2);
    expect(autrePage(r, g).x).toBeCloseTo(o.x);
  });
});

describe("la fin d'un geste", () => {
  it("n'écrit qu'un changement, arrondi au centième", () => {
    const o = bloc(pose1());
    expect(finDuGeste(o, { ...o })).toBeNull();
    expect(finDuGeste(o, { ...o, x: o.x + 1 / 3 })?.x).toBeCloseTo(o.x + 0.33, 2);
  });
});

describe("poser un dessin", () => {
  it("passe par la même pose que l'ordinateur", () => {
    const a = album();
    const { page, photos } = gardesDePose(a, a.spreads[0], false);
    expect(poserDessin(a, 0, false, "sticker", "voyage", "x", 2)).toEqual(
      addSticker(a, 0, page, "voyage", "x", 2, photos),
    );
    expect(poserDessin(a, 0, false, "ornement", "colophon", "y", 2)).toEqual(
      addOrnement(a, 0, page, "colophon", "y", 2, photos),
    );
  });
});

describe("la page où naître", () => {
  it("est celle que les photos laissent libre, et jamais la page collée", () => {
    expect(pageLibre(album(), 0, { pages_simples: true } as never)).toBe(true);
    expect(pageLibre(album(), 0, null)).toBe(false);
  });
});

describe("les prises", () => {
  it("restent sur l'écran et ne se posent pas sur l'objet", () => {
    const mm = 360 / g.w;
    for (const [x, y] of [[0, 0], [30, 80], [g.w / 2 - 40, g.h - 12], [g.w - 40, 0]]) {
      const pose = { rect: { x, y, w: 40, h: 12 }, angle: 0 };
      for (const genre of ["texte", "dessin"] as const) {
        const ps = prises(pose, mm, g, genre);
        expect(ps.map((p) => p.mode)).toContain("tourner");
        for (const p of ps) {
          expect(p.x).toBeGreaterThanOrEqual(0);
          expect(p.x).toBeLessThanOrEqual(360);
        }
      }
    }
  });
});

describe("toucher une photo sous un objet", () => {
  it("ne cède la photo que si l'objet la couvre presque toute", () => {
    const photo = { x: 0, y: 0, w: 100, h: 100 };
    expect(couvrePresque({ x: 20, y: 40, w: 60, h: 10 }, [photo])).toBe(false);
    expect(couvrePresque({ x: 0, y: 0, w: 99, h: 95 }, [photo, null])).toBe(true);
  });
});

it("les coins d'un objet tourné restent hors du pli après un agrandissement", () => {
  const o = { ...bloc(pose1()), angle: 45 };
  const r = suivre(prise(o, "elargir"), { x: 30, y: -30 }, mesure);
  const xs = corners(poseDe(r, g).rect, 45).map((p) => p.x);
  expect(Math.max(...xs)).toBeLessThanOrEqual(g.w / 2 + 1e-6);
});
