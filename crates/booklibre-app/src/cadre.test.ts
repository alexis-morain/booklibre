import { describe, expect, it } from "vitest";
import type { Album, Slot } from "./album";
import {
  avecCadreDePhoto,
  borner,
  deplacerCadre,
  fenetre,
  surLaPhoto,
  tailleDuCadre,
  tailleMin,
  taillerCadre,
  tirerCoin,
  type Cadre,
} from "./cadre";
import { poserPremiere, premiereSurPhoto } from "./premiere";

const proche = (a: number[] | null, b: number[]) => {
  expect(a).not.toBeNull();
  a!.forEach((v, i) => expect(v).toBeCloseTo(b[i], 3));
};
const MOITIE: Cadre = [0.25, 0.25, 0.5, 0.5];

describe("le cadre d'une photo dans sa case", () => {
  it("lit tout sans jamais échouer", () => {
    for (const c of [null, undefined, [NaN, 0, 1, 1], [0, 0, 0, 1], [0, 0, 1], "x", [0, 0, 1, 1]])
      expect(borner(c as Cadre, 100, 100)).toBeNull();
    proche(borner([0.9, -1, 0.5, 0.5], 100, 100), [0.5, 0, 0.5, 0.5]);
    // Trop petit : agrandi en proportion jusqu'à 20 mm.
    proche(borner([0, 0, 0.1, 0.1], 100, 100), [0, 0, 0.2, 0.2]);
  });

  it("garde l'angle d'une case penchée, la fenêtre tourne autour de la case", () => {
    const r = { x: 0, y: 0, w: 100, h: 100 };
    expect(fenetre(r, 12, MOITIE)).toMatchObject({ w: 50, h: 50 });
    // Le quart haut gauche passe à un autre coin.
    const f = fenetre(r, 90, [0, 0, 0.5, 0.5]);
    proche([f.x, f.y, f.w, f.h], [0, 50, 50, 50]);
  });

  it("rend une clé absente quand la photo est pleine", () => {
    const s = { src: "a.jpg", focal: [0.5, 0.5], cadre: MOITIE } as Slot;
    expect("cadre" in avecCadreDePhoto(s, null)).toBe(false);
  });
});

describe("tirer un coin", () => {
  it("rétrécit vers le coin opposé, proportions gardées", () => {
    proche(tirerCoin(null, "bd", -100, -50, 200, 100), [0, 0, 0.5, 0.5]);
    proche(tirerCoin(null, "hg", 100, 50, 200, 100), [0.5, 0.5, 0.5, 0.5]);
    proche(tirerCoin(null, "hd", -100, 50, 200, 100), [0, 0.5, 0.5, 0.5]);
    proche(tirerCoin(null, "bg", 100, -50, 200, 100), [0.5, 0, 0.5, 0.5]);
  });
  it("s'aimante à la taille pleine et ne sort pas de la case", () => {
    expect(tirerCoin([0, 0, 0.5, 0.5], "bd", 48, 48, 100, 100)).toBeNull();
    expect(tirerCoin([0, 0, 0.5, 0.5], "bd", 900, 900, 100, 100)).toBeNull();
    proche(tirerCoin(MOITIE, "bd", 900, 900, 100, 100), [0.25, 0.25, 0.75, 0.75]);
  });
  it("s'arrête à 20 mm", () => {
    proche(tirerCoin(null, "bd", -900, -900, 100, 100), [0, 0, 0.2, 0.2]);
  });
});

describe("déplacer et régler", () => {
  it("tient la photo dans la case et l'aimante au centre, un axe à la fois", () => {
    proche(deplacerCadre([0, 0, 0.5, 0.5], 24, 10, 100, 100), [0.25, 0.1, 0.5, 0.5]);
    proche(deplacerCadre(MOITIE, 900, -900, 100, 100), [0.5, 0, 0.5, 0.5]);
  });
  it("sort du centre à la flèche", () => {
    proche(deplacerCadre(MOITIE, 1, 0, 100, 100, 0), [0.26, 0.25, 0.5, 0.5]);
  });
  it("règle la taille autour du centre", () => {
    proche(taillerCadre(null, 50, 200, 100), MOITIE);
    expect(taillerCadre(MOITIE, 100, 200, 100)).toBeNull();
    expect(tailleDuCadre(MOITIE, 200, 100)).toBe(50);
    expect(tailleMin(200, 100)).toBe(20);
    expect(tailleMin(15, 15)).toBe(100);
  });
});

describe("le titre de la première", () => {
  const trim = { w: 210, h: 210 };
  const mesure = (s: string, mm: number) => s.length * mm * 0.5;
  const photo = (cadre?: Cadre) => ({ src: "a.jpg", focal: [0.5, 0.5], cadre }) as Slot;
  it("n'est en blanc que sur la photo", () => {
    const dit = (photo?: Slot, title_taille_pt?: number) => {
      const cover = { title: "Été", subtitle: "Corse", photo, title_taille_pt };
      const album = { title: "Été", trim_mm: trim, cover } as Album;
      return premiereSurPhoto(album, poserPremiere(album, mesure, {}), mesure, {});
    };
    expect(dit(photo())).toEqual({ titre: true, sousTitre: true });
    expect(dit(undefined)).toEqual({ titre: false, sousTitre: false });
    expect(dit(photo([0.2, 0.1, 0.6, 0.6]))).toEqual({ titre: false, sousTitre: false });
    // Agrandi, le titre sort de la photo que le sous-titre ne quitte pas.
    const bas = photo([0, 0.65, 0.35, 0.35]);
    expect(dit(bas)).toEqual({ titre: true, sousTitre: true });
    expect(dit(bas, 110)).toEqual({ titre: false, sousTitre: true });
    expect(surLaPhoto(photo([0, 0.3, 0.7, 0.7]), { x: 0, y: 0, ...trim }, 19, 190, 7, 40)).toBe(true);
  });
});
