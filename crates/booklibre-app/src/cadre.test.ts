import { describe, expect, it } from "vitest";
import type { Album, Slot, SpreadGeometry } from "./album";
import {
  avecCadreDePhoto,
  avecHabit,
  aLaPlaceDe,
  borner,
  bornerHabit,
  deplacerCadre,
  fenetre,
  ordreDePeinture,
  pleines,
  pageDe,
  pleinePage,
  reperesDe,
  reperesTouches,
  surface,
  surLaPhoto,
  tailleDuCadre,
  tailleMax,
  tailleMin,
  taillerCadre,
  tirerCoin,
  type Cadre,
  type Lieu,
} from "./cadre";
import { pincer } from "./saisirPhoto";
import { emprise, tourner } from "./scene";
import { poserPremiere, premiereSurPhoto } from "./premiere";

const proche = (a: number[] | null, b: number[]) => {
  expect(a).not.toBeNull();
  a!.forEach((v, i) => expect(v).toBeCloseTo(b[i], 3));
};
const MOITIE: Cadre = [0.25, 0.25, 0.5, 0.5];

const RECT = { x: 0, y: 0, w: 100, h: 100 };
/** Une surface de 100 × 100 : la page est la case, comme en couverture. */
const SEULE = surface(RECT);
/** Une case de 80 × 40 dans une page de 200 × 200. */
const LIEU: Lieu = {
  rect: { x: 60, y: 80, w: 80, h: 40 },
  angle: 0,
  page: { x: 0, y: 0, w: 200, h: 200 },
};
const boite = (c: Cadre | null, lieu: Lieu) => {
  const f = fenetre(c, lieu);
  return [f.x, f.y, f.w, f.h];
};

describe("la place d'une photo sur sa page", () => {
  it("lit tout sans jamais échouer", () => {
    for (const c of [null, undefined, [NaN, 0, 1, 1], [0, 0, 0, 1], [0, 0, 1], "x", [0, 0, 1, 1]])
      expect(borner(c as Cadre, SEULE)).toBeNull();
    proche(borner([0.9, -1, 0.5, 0.5], SEULE), [0.5, 0, 0.5, 0.5]);
    // Trop petit : agrandi en proportion jusqu'à 20 mm.
    proche(borner([0, 0, 0.1, 0.1], SEULE), [0, 0, 0.2, 0.2]);
  });

  it("sort de sa case et la dépasse, pas de sa page", () => {
    proche(boite([-0.5, -1, 1, 1], LIEU), [20, 40, 80, 40]);
    proche(boite([9, 9, 1, 1], LIEU), [120, 160, 80, 40]);
    const grand = borner([0, 0, 9, 9], LIEU);
    proche(boite(grand, LIEU).slice(2), [200, 100]);
    expect(borner(grand, LIEU)).toEqual(grand);
  });

  it("penchée, bute par ses coins", () => {
    const lieu = { ...LIEU, angle: 12 };
    for (const c of [[-9, -9, 1, 1], [9, 9, 1.4, 1.4], [0, 0, 9, 9]] as Cadre[]) {
      const e = emprise(fenetre(c, lieu), 12, 0);
      expect(Math.min(e.x, e.y)).toBeGreaterThan(-1e-6);
      expect(Math.max(e.x + e.w, e.y + e.h)).toBeLessThan(200 + 1e-6);
    }
  });

  it("garde l'angle d'une case penchée, la fenêtre tourne autour de la case", () => {
    const lieu = { rect: RECT, angle: 90, page: { x: -50, y: -50, w: 200, h: 200 } };
    proche(boite([0, 0, 0.5, 0.5], lieu), [0, 50, 50, 50]);
  });

  it("s'arrête au pli", () => {
    const g = { w: 426, h: 216, margin: 12, gutter: 4, bleed: 3 } as SpreadGeometry;
    const x = (r: number, w = 100) => {
      const p = pageDe({ x: r, y: 10, w, h: 50 }, g);
      return [p.x, p.w];
    };
    expect(x(20)).toEqual([0, 213]);
    expect(x(213)).toEqual([213, 213]);
    expect(x(150)).toEqual([0, 426]);
  });

  it("peint la plus petite dessus dès qu'une main en a posé une", () => {
    const f = [30, 120, 120].map((w) => ({ x: 0, y: 0, w, h: 80 }));
    const s = { src: "a.jpg", focal: [0.5, 0.5] } as Slot;
    expect(ordreDePeinture([s, s, s], f)).toEqual([0, 1, 2]);
    expect(ordreDePeinture([s, s, { ...s, cadre: MOITIE }], f)).toEqual([1, 2, 0]);
  });

  it("rend une clé absente quand la photo est pleine", () => {
    const s = { src: "a.jpg", focal: [0.5, 0.5], cadre: MOITIE } as Slot;
    expect("cadre" in avecCadreDePhoto(s, null)).toBe(false);
  });
});

describe("tirer un coin", () => {
  it("garde le coin opposé et les proportions, dans les deux sens", () => {
    proche(boite(tirerCoin(null, "bd", -40, -20, LIEU), LIEU), [60, 80, 40, 20]);
    proche(boite(tirerCoin(null, "bd", 40, 20, LIEU), LIEU), [60, 80, 120, 60]);
    proche(boite(tirerCoin(null, "hg", -40, -20, LIEU), LIEU), [20, 60, 120, 60]);
    proche(boite(tirerCoin(null, "hd", 40, -20, LIEU), LIEU), [60, 60, 120, 60]);
    proche(boite(tirerCoin(null, "bg", -40, 20, LIEU), LIEU), [20, 80, 120, 60]);
  });
  it("s'arrête au bord de la page et à 20 mm", () => {
    proche(boite(tirerCoin(null, "bd", 900, 900, LIEU), LIEU), [60, 80, 140, 70]);
    proche(boite(tirerCoin(null, "bd", -900, -900, LIEU), LIEU), [60, 80, 40, 20]);
  });
  it("reprend sa taille d'origine quand elle en est tout près", () => {
    expect(tirerCoin([0, 0, 0.5, 0.5], "bd", 49, 49, SEULE)).toBeNull();
    expect(tirerCoin([0, 0, 0.5, 0.5], "bd", 900, 900, SEULE)).toBeNull();
  });
  it("penchée, le coin opposé ne bouge pas", () => {
    const lieu = { ...LIEU, angle: 10 };
    const coin = (c: Cadre | null) => {
      const f = fenetre(c, lieu);
      const p = tourner({ x: f.x, y: f.y }, { x: f.x + f.w / 2, y: f.y + f.h / 2 }, 10);
      return [p.x, p.y];
    };
    const c = tirerCoin(null, "bd", 20, 15, lieu);
    expect(c![2]).toBeGreaterThan(1);
    expect(coin(c)[0]).toBeCloseTo(coin(null)[0], 1);
    expect(coin(c)[1]).toBeCloseTo(coin(null)[1], 1);
  });
});

describe("déplacer et régler", () => {
  const g = { w: 400, h: 200, bleed: 3, margin: 12 };
  it("déplace d'autant de millimètres que la main, dans la page", () => {
    proche(boite(deplacerCadre(null, 17, -31, LIEU), LIEU), [77, 49, 80, 40]);
    proche(boite(deplacerCadre(null, 900, -900, LIEU), LIEU), [120, 0, 80, 40]);
    // Le repère penché de la case ne penche pas le chemin de la main.
    const lieu = { ...LIEU, angle: 10 };
    const [x, y] = boite(deplacerCadre(null, 20, 0, lieu), lieu);
    expect(x).toBeCloseTo(80, 2);
    expect(y).toBeCloseTo(80, 2);
  });
  it("se colle au bord, au milieu, à la marge et à une voisine", () => {
    const voisine = { x: 100, y: 5, w: 50, h: 21 };
    const r = reperesDe(LIEU, g, [voisine]);
    // À 4 mm du bord extérieur, le fond perdu l'emporte ; au pli, 2 mm.
    expect(boite(deplacerCadre(null, -56, 0, LIEU, r), LIEU)[0]).toBeCloseTo(0, 2);
    expect(boite(deplacerCadre(null, 56, 0, LIEU, r), LIEU)[0]).toBeCloseTo(116, 2);
    expect(boite(deplacerCadre(null, -44, 0, LIEU, r), LIEU)[0]).toBeCloseTo(15, 2);
    expect(boite(deplacerCadre(null, 0, -53, LIEU, r), LIEU)[1]).toBeCloseTo(26, 2);
    // Revenue chez elle, elle n'a plus de cadre.
    expect(deplacerCadre([0.1, 0.1, 1, 1], -7, -3, LIEU, r)).toBeNull();
    expect(reperesTouches(null, LIEU, r).x).toContain(100);
  });
  it("sort d'un repère à la flèche", () => {
    proche(boite(deplacerCadre(null, 1, 0, LIEU), LIEU), [61, 80, 80, 40]);
  });
  it("règle la taille autour du centre", () => {
    proche(taillerCadre(null, 50, LIEU), MOITIE);
    expect(taillerCadre(MOITIE, 100, LIEU)).toBeNull();
    expect(tailleDuCadre(MOITIE, LIEU)).toBe(50);
    expect(tailleMin(LIEU)).toBe(50);
    expect(tailleMax(LIEU)).toBe(250);
    expect(tailleMax(SEULE)).toBe(100);
    expect(pleinePage(null, LIEU)).toBe(false);
    expect(pleinePage(null, SEULE)).toBe(true);
  });
  it("suit deux doigts : l'écart fait la taille, le milieu la place", () => {
    const [a, b] = [{ x: 100, y: 100 }, { x: 200, y: 100 }];
    const loin = [{ x: 60, y: 120 }, { x: 260, y: 120 }] as [typeof a, typeof b];
    // 2 px par mm : le milieu a glissé de 5 mm à droite et 10 mm en bas.
    proche(boite(pincer(null, [a, b], loin, 2, LIEU), LIEU), [25, 70, 160, 80]);
    expect(pincer(null, [a, b], [a, { x: 201, y: 100 }], 1000, LIEU)).toBeNull();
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

describe("l'habit d'une photo (le port de habit.rs, la parité tient les cotes)", () => {
  const photo: Slot = { src: "a.jpg", focal: [0.5, 0.5] };

  it("reste dans ses bornes et omet ses zéros", () => {
    expect(bornerHabit({ angle: 90, bord_mm: -3 })).toEqual({ angle: 45 });
    expect(bornerHabit({ angle: NaN, bord_mm: 50, contour: "rond" })).toEqual({ bord_mm: 20, contour: "rond" });
  });

  it("appartient à la place, et une disposition nouvelle le retire", () => {
    const place = avecHabit(photo, { angle: 5 });
    expect(aLaPlaceDe({ ...photo, src: "b.jpg" }, place)).toEqual({ ...photo, src: "b.jpg", habit: { angle: 5 } });
    expect(aLaPlaceDe(place, photo)).toEqual(photo);
    expect(pleines([place])).toEqual([photo]);
  });
});
