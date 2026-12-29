// Où s'ouvre un popover ancré à un objet de la planche : sous lui, au-dessus
// quand le bas de la fenêtre est proche, et jamais hors de la fenêtre.

import { describe, expect, it } from "vitest";
import {
  enveloppe,
  largeurLegende,
  placerAGauche,
  placerLegende,
  placerPanneau,
  placerSous,
  styleFixeAGauche,
} from "./popover";

const FENETRE = { w: 900, h: 620 };

describe("largeurLegende", () => {
  it("prend la largeur de la case quand elle tient", () => {
    expect(largeurLegende(360)).toBe(360);
  });

  it("ne dépasse jamais 420 px", () => {
    expect(largeurLegende(700)).toBe(420);
  });

  it("ne descend jamais sous 320 px : le champ s'y lit, le bouton aussi", () => {
    expect(largeurLegende(90)).toBe(320);
  });

  it("mais tient dans une fenêtre étroite", () => {
    expect(largeurLegende(700, 300)).toBe(284);
  });
});

describe("placerLegende", () => {
  const photo = { left: 100, top: 100, right: 400, bottom: 300 };
  const taille = { w: 320, h: 70 };
  const croise = (p: { top: number }, b: { top: number; bottom: number }) => p.top < b.bottom && p.top + taille.h > b.top;

  it("s'ouvre sous la photo quand rien n'y est écrit", () => {
    expect(placerLegende(photo, null, taille, FENETRE)).toEqual({ left: 100, top: 308 });
  });

  it("s'ouvre sous la légende imprimée, jamais dessus", () => {
    const texte = { left: 100, top: 306, right: 190, bottom: 322 };
    expect(placerLegende(photo, texte, taille, FENETRE)).toEqual({ left: 100, top: 330 });
  });

  it("passe au-dessus de la photo quand la légende la mène trop bas", () => {
    const basse = { left: 100, top: 300, right: 400, bottom: 520 };
    const texte = { left: 100, top: 526, right: 190, bottom: 542 };
    expect(placerLegende(basse, texte, taille, FENETRE)).toEqual({ left: 100, top: 300 - 70 - 8 });
  });

  it("sur une photo qui remplit la fenêtre, prend le bout que la légende n'occupe pas", () => {
    const pleine = { left: 0, top: 20, right: 900, bottom: 600 };
    const enBas = { left: 20, top: 570, right: 200, bottom: 590 };
    const enHaut = { left: 20, top: 30, right: 200, bottom: 50 };
    expect(placerLegende(pleine, enBas, taille, FENETRE).top).toBe(8);
    const p = placerLegende(pleine, enHaut, taille, FENETRE);
    expect(croise(p, enHaut)).toBe(false);
    expect(p.top + taille.h).toBeLessThanOrEqual(FENETRE.h - 8);
  });
});

describe("placerSous", () => {
  const ancre = { left: 100, top: 100, right: 400, bottom: 300 };

  it("s'ouvre sous l'objet, aligné sur son bord gauche", () => {
    expect(placerSous(ancre, { w: 300, h: 46 }, FENETRE)).toEqual({
      left: 100,
      top: 308,
    });
  });

  it("passe au-dessus quand le bas de la fenêtre est proche", () => {
    const bas = { left: 100, top: 400, right: 400, bottom: 590 };
    expect(placerSous(bas, { w: 300, h: 46 }, FENETRE)).toEqual({
      left: 100,
      top: 400 - 46 - 8,
    });
  });

  it("recule pour tenir dans la largeur de la fenêtre", () => {
    const droite = { left: 700, top: 100, right: 880, bottom: 300 };
    expect(placerSous(droite, { w: 420, h: 46 }, FENETRE).left).toBe(900 - 420 - 8);
  });

  it("ne sort jamais par la gauche", () => {
    const gauche = { left: -40, top: 100, right: 60, bottom: 300 };
    expect(placerSous(gauche, { w: 240, h: 46 }, FENETRE).left).toBe(8);
  });

  it("prend le haut de la barre contextuelle pour bas, pas celui de la fenêtre", () => {
    // Sous l'objet il tiendrait dans la fenêtre (308 + 46 + 8 < 620), mais il
    // recouvrirait la barre, qui commence à 340 : il passe au-dessus.
    expect(placerSous(ancre, { w: 300, h: 46 }, FENETRE, 340).top).toBe(100 - 46 - 8);
    // Assez de place au-dessus de la barre : il reste dessous.
    expect(placerSous(ancre, { w: 300, h: 46 }, FENETRE, 400).top).toBe(308);
  });

  it("ne sort jamais par le haut quand il passe au-dessus", () => {
    const haute = { left: 100, top: 20, right: 400, bottom: 600 };
    expect(placerSous(haute, { w: 300, h: 80 }, FENETRE).top).toBe(8);
  });
});

describe("enveloppe", () => {
  it("rend le rectangle droit qui contient tous les points", () => {
    expect(
      enveloppe([
        { x: 10, y: 0 },
        { x: 20, y: 10 },
        { x: 10, y: 20 },
        { x: 0, y: 10 },
      ]),
    ).toEqual({ left: 0, top: 0, right: 20, bottom: 20 });
  });
});

describe("placerAGauche", () => {
  it("s'ouvre sous le bouton, bord droit sur le sien", () => {
    const r = placerAGauche({ left: 1253, top: 165, right: 1394, bottom: 192 }, { w: 1440, h: 900 });
    expect(r).toEqual({ top: 198, right: 46, maxHeight: 694 });
  });

  it("ne descend jamais sous 120 px de haut", () => {
    expect(placerAGauche({ left: 0, top: 0, right: 100, bottom: 880 }, { w: 400, h: 900 }).maxHeight).toBe(120);
  });
});

describe("styleFixeAGauche", () => {
  // Les deux sélecteurs de la colonne des propriétés (dispositions,
  // ornements) se posent par lui : un seul calcul, une seule façon de ne pas
  // être rogné par la colonne qui défile.
  it("pose le panneau en position fixe, sous le bouton, bord droit sur le sien", () => {
    expect(styleFixeAGauche({ left: 1281, top: 430, right: 1358, bottom: 459 }, { w: 1440, h: 900 })).toEqual({
      position: "fixed",
      bottom: "auto",
      left: "auto",
      top: 465,
      right: 82,
      maxHeight: 427,
    });
  });
});

// Un panneau de choix (décor, fond de page) ouvert sous un bouton ou au point
// d'un clic : toute sa surface dans la fenêtre, à une taille lisible, avec un
// défilement interne quand la fenêtre est plus petite que lui. Le défaut
// mesuré : sous un bouton posé en bas de la colonne, il ne lui restait que
// 142 px de haut et il était coupé par le bas de la fenêtre.
describe("placerPanneau", () => {
  const dedans = (p: { left: number; top: number; width: number; maxHeight: number }, h: number, f: { w: number; h: number }) => {
    expect(p.left).toBeGreaterThanOrEqual(8);
    expect(p.left + p.width).toBeLessThanOrEqual(f.w - 8);
    expect(p.top).toBeGreaterThanOrEqual(8);
    expect(p.top + Math.min(h, p.maxHeight)).toBeLessThanOrEqual(f.h - 8);
  };
  const voulu = { w: 560, h: 900 };

  it("prend la largeur voulue quand la fenêtre la porte, la fenêtre sinon", () => {
    const point = { left: 300, top: 300, right: 300, bottom: 300 };
    expect(placerPanneau(point, voulu, { w: 1920, h: 1080 }).width).toBe(560);
    expect(placerPanneau(point, voulu, { w: 400, h: 600 }).width).toBe(400 - 16);
  });

  it("s'ouvre sous le bouton quand il y a la place, bord droit sur le sien", () => {
    const bouton = { left: 1000, top: 100, right: 1100, bottom: 130 };
    const p = placerPanneau(bouton, { w: 560, h: 300 }, { w: 1280, h: 800 }, { aDroite: true });
    expect(p.top).toBe(130 + 6);
    expect(p.left).toBe(1100 - 560);
    expect(p.maxHeight).toBeGreaterThanOrEqual(300);
  });

  it("se retourne au-dessus d'un bouton posé en bas de la colonne", () => {
    // Le cas d'Alexis : bouton à 627 px dans une fenêtre de 800, 142 px dessous.
    const bouton = { left: 1184, top: 611, right: 1242, bottom: 643 };
    const f = { w: 1280, h: 800 };
    const p = placerPanneau(bouton, voulu, f, { aDroite: true });
    expect(p.top + p.maxHeight).toBeLessThanOrEqual(bouton.top - 6);
    expect(p.maxHeight).toBeGreaterThan(400);
    dedans(p, 900, f);
  });

  it("garde une hauteur lisible à 900 × 600 : plus que les 142 px d'avant", () => {
    const bouton = { left: 722, top: 427, right: 782, bottom: 459 };
    const f = { w: 900, h: 600 };
    const p = placerPanneau(bouton, voulu, f, { aDroite: true });
    expect(p.maxHeight).toBeGreaterThanOrEqual(240);
    dedans(p, 900, f);
  });

  it("au point d'un clic près du bord droit : sa pleine largeur, rabattue à gauche", () => {
    const f = { w: 1280, h: 800 };
    const clic = { left: 1270, top: 300, right: 1270, bottom: 300 };
    const p = placerPanneau(clic, voulu, f);
    expect(p.width).toBe(560);
    expect(p.left).toBe(1280 - 8 - 560);
    dedans(p, 900, f);
  });

  it("au point d'un clic près du bas : remonte, jamais coupé", () => {
    const f = { w: 1280, h: 800 };
    const clic = { left: 300, top: 790, right: 300, bottom: 790 };
    const p = placerPanneau(clic, voulu, f);
    expect(p.maxHeight).toBeGreaterThanOrEqual(240);
    dedans(p, 900, f);
  });

  it("quand ni dessus ni dessous n'offre une taille lisible, prend la hauteur de la fenêtre", () => {
    const f = { w: 900, h: 500 };
    const milieu = { left: 400, top: 250, right: 400, bottom: 250 };
    const p = placerPanneau(milieu, voulu, f);
    expect(p.maxHeight).toBe(500 - 16);
    expect(p.top).toBe(8);
  });

  it("un panneau court n'est pas étiré : sa hauteur naturelle suffit", () => {
    const f = { w: 1920, h: 1080 };
    const p = placerPanneau({ left: 500, top: 500, right: 500, bottom: 500 }, { w: 300, h: 120 }, f);
    expect(p.maxHeight).toBeGreaterThanOrEqual(120);
    dedans(p, 120, f);
  });

  it("tient à toutes les tailles testées, bouton ou clic, partout dans la fenêtre", () => {
    for (const f of [{ w: 900, h: 600 }, { w: 1280, h: 800 }, { w: 1920, h: 1080 }]) {
      for (let x = 0; x <= f.w; x += f.w / 6) {
        for (let y = 0; y <= f.h; y += f.h / 6) {
          const a = { left: x, top: y, right: x + 60, bottom: y + 32 };
          for (const aDroite of [false, true]) {
            const p = placerPanneau(a, voulu, f, { aDroite });
            dedans(p, 900, f);
            expect(p.maxHeight).toBeGreaterThanOrEqual(Math.min(240, f.h - 16));
          }
        }
      }
    }
  });
});
