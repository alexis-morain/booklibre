import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Album } from "./album";
import fixture from "./geometrie.fixture.json";
import { type Dump, setGeometrie } from "./geometrie";
import { setLangue } from "./i18n";
import { decrirePage } from "./LiseuseView";
import {
  COUVERTURE_LUE,
  Calme,
  PATIENCE_MS,
  REPOS_MS,
  SANS_ZOOM,
  avancerRessort,
  lieuVu,
  numeroDePage,
  pagesVues,
  pasDuBalayage,
  rangDe,
  rangSurLaRegle,
  relireLecture,
  resistance,
  retenir,
  retenirLecture,
  vitesseDe,
  vues,
  zoomerSur,
} from "./liseuse";

describe("les vues du livre", () => {
  it("debout, 48 planches font la couverture et les pages 1 à 95", () => {
    const s = vues(48, true);
    expect(s).toHaveLength(96);
    expect(s[0]).toEqual(COUVERTURE_LUE);
    expect(s.slice(1).map(numeroDePage)).toEqual(Array.from({ length: 95 }, (_, i) => i + 1));
  });

  it("couché, une vue par planche après la couverture", () => {
    expect(vues(48, false)).toHaveLength(49);
  });

  it("on compte des pages dans les deux sens, une debout, deux couché", () => {
    expect(pagesVues({ planche: 6, cote: "gauche" }, true)).toEqual([12]);
    expect(pagesVues({ planche: 6, cote: "droite" }, false)).toEqual([12, 13]);
    expect(pagesVues({ planche: 0, cote: "droite" }, false)).toEqual([1]);
  });

  it("la page collée ne se lit que si elle porte quelque chose", () => {
    expect(vues(2, true).some((v) => v.planche === 0 && v.cote === "gauche")).toBe(false);
    expect(vues(2, true, true)[1]).toEqual({ planche: 0, cote: "gauche" });
  });

  it("un album sans planche n'a que sa couverture", () => {
    expect(vues(0, true)).toEqual([COUVERTURE_LUE]);
  });

  it("tourner l'appareil garde la page, aller et retour", () => {
    const debout = vues(10, true);
    const couche = vues(10, false);
    for (const page of debout) {
      const vue = couche[rangDe(couche, page, false)];
      expect(vue.planche).toBe(page.planche);
      const garde = lieuVu(vue, page, false);
      expect(debout[rangDe(debout, garde, true)]).toEqual(page);
    }
  });

  it("un endroit disparu rend la vue la plus proche", () => {
    const s = vues(3, true);
    expect(rangDe(s, { planche: 40, cote: "gauche" }, true)).toBe(s.length - 1);
    expect(s[rangDe(s, { planche: 0, cote: "gauche" }, true)]).toEqual({
      planche: 0,
      cote: "droite",
    });
  });
});

describe("le balayage", () => {
  it("un coup sec tourne, même court", () => {
    expect(pasDuBalayage(-30, -0.9, 390)).toBe(1);
    expect(pasDuBalayage(30, 0.9, 390)).toBe(-1);
  });
  it("ramené d'un coup sec, il revient", () => {
    expect(pasDuBalayage(-250, 0.9, 390)).toBe(0);
  });
  it("lent, c'est la distance qui décide", () => {
    expect(pasDuBalayage(-100, 0, 390)).toBe(0);
    expect(pasDuBalayage(-200, 0, 390)).toBe(1);
  });
  it("au bout, la page résiste et ne part jamais", () => {
    expect(resistance(100, 390)).toBeGreaterThan(0);
    expect(resistance(100, 390)).toBeLessThan(100);
    expect(Math.abs(resistance(-4000, 390))).toBeLessThan(390 / 3);
  });
});

describe("l'agrandissement", () => {
  const page = { l: 390, h: 390 };
  const ecran = { l: 390, h: 700 };
  it("laisse immobile le point sous les doigts", () => {
    const z = zoomerSur(SANS_ZOOM, 2, 100, -50);
    // Le point de la page sous (100, -50) y reste.
    expect((100 - z.x) / z.e).toBeCloseTo(100);
    expect((-50 - z.y) / z.e).toBeCloseTo(-50);
  });
  it("ne découvre jamais le vide à côté de la page", () => {
    expect(retenir({ e: 2, x: 900, y: 900 }, page, ecran)).toEqual({ e: 2, x: 195, y: 40 });
  });
  it("sous la taille d'origine, revient à la taille d'origine", () => {
    expect(retenir({ e: 0.6, x: 20, y: 9 }, page, ecran)).toEqual(SANS_ZOOM);
  });
});

it("la règle va d'un bout à l'autre du livre", () => {
  expect(rangSurLaRegle(-5, 300, 49)).toBe(0);
  expect(rangSurLaRegle(150, 300, 49)).toBe(24);
  expect(rangSurLaRegle(400, 300, 49)).toBe(48);
  expect(rangSurLaRegle(10, 0, 49)).toBe(0);
});

describe("la lecture retenue", () => {
  const stock = () => {
    const m = new Map<string, string>();
    return {
      getItem: (k: string) => m.get(k) ?? null,
      setItem: (k: string, v: string) => void m.set(k, v),
      removeItem: (k: string) => void m.delete(k),
    };
  };
  it("se relit telle quelle, puis s'oublie", () => {
    const s = stock();
    retenirLecture({ album: "a", lieu: { planche: 7, cote: "gauche" } }, s);
    expect(relireLecture(s)).toEqual({ album: "a", lieu: { planche: 7, cote: "gauche" } });
    retenirLecture(null, s);
    expect(relireLecture(s)).toBeNull();
  });
  it("un texte gâté ne vaut rien, un endroit gâté ramène à l'album", () => {
    const s = stock();
    s.setItem("iphone.lecture", "{");
    expect(relireLecture(s)).toBeNull();
    s.setItem("iphone.lecture", '{"album":"a","lieu":{"planche":"x"}}');
    expect(relireLecture(s)).toEqual({ album: "a", lieu: null });
  });
});

describe("ce que VoiceOver lit d'une vue", () => {
  setGeometrie(fixture as unknown as Dump);
  const album = {
    title: "Corse",
    trim_mm: fixture.trim_mm,
    bleed_mm: fixture.bleed_mm,
    spreads: Array.from({ length: 9 }, () => ({ template: "vide", slots: [] })),
  } as unknown as Album;

  it("compte des pages, debout comme couché", () => {
    setLangue("fr");
    expect(decrirePage(album, { planche: 6, cote: "droite" }, true)).toMatch(/^Page 13\b/);
    expect(decrirePage(album, { planche: 6, cote: "droite" }, false)).toMatch(/^Pages 12 et 13\b/);
    expect(decrirePage(album, { planche: 0, cote: "droite" }, false)).toMatch(/^Page 1\b/);
    setLangue("en");
  });
});

describe("dessiner sans gêner le doigt", () => {
  beforeEach(() => void vi.useFakeTimers());
  afterEach(() => void vi.useRealTimers());

  /** Une attente, et si elle est passée. */
  const attendre = (tour: () => Promise<void>) => {
    const vu = { passe: false };
    void tour().then(() => (vu.passe = true));
    return vu;
  };

  it("au repos, tout de suite", async () => {
    const vu = attendre(new Calme().patience());
    await vi.advanceTimersByTimeAsync(0);
    expect(vu.passe).toBe(true);
  });

  it("sous un geste, seulement quand la page s'est posée", async () => {
    const calme = new Calme();
    calme.bouger();
    const vu = attendre(calme.patience());
    await vi.advanceTimersByTimeAsync(300);
    expect(vu.passe).toBe(false);
    calme.reposer();
    await vi.advanceTimersByTimeAsync(REPOS_MS - 1);
    expect(vu.passe).toBe(false);
    await vi.advanceTimersByTimeAsync(1);
    expect(vu.passe).toBe(true);
  });

  it("un geste qui reprend avant le repos fait attendre encore", async () => {
    const calme = new Calme();
    calme.bouger();
    const vu = attendre(calme.patience());
    calme.reposer();
    await vi.advanceTimersByTimeAsync(REPOS_MS - 20);
    calme.bouger();
    await vi.advanceTimersByTimeAsync(REPOS_MS);
    expect(vu.passe).toBe(false);
  });

  it("à qui ne s'arrête jamais, la page vient quand même, et d'un trait", async () => {
    const calme = new Calme();
    calme.bouger();
    const tour = calme.patience();
    const premiere = attendre(tour);
    await vi.advanceTimersByTimeAsync(PATIENCE_MS);
    expect(premiere.passe).toBe(true);
    // La patience est celle du dessin : la tranche suivante n'attend plus.
    const seconde = attendre(tour);
    await vi.advanceTimersByTimeAsync(0);
    expect(seconde.passe).toBe(true);
  });
});

describe("le ressort et la vitesse du doigt", () => {
  it("arrive au but sans le dépasser, d'où qu'il parte", () => {
    const r = { v: 0, but: 300 };
    let v: number | null = 0;
    let pas = 0;
    let plusLoin = 0;
    while (v !== null && pas++ < 500) {
      plusLoin = Math.max(plusLoin, v);
      v = avancerRessort(v, r, 1 / 60, 0.4);
    }
    expect(v).toBeNull();
    expect(pas).toBeLessThan(60);
    expect(plusLoin).toBeLessThanOrEqual(300.4);
  });
  it("ne compte que les cent dernières millisecondes", () => {
    const trace = [{ x: 500, y: 0, t: 0 }, { x: 100, y: 0, t: 950 }, { x: 60, y: 10, t: 990 }];
    expect(vitesseDe(trace, 1000)).toEqual({ vx: -1, vy: 0.25 });
    expect(vitesseDe(trace, 2000)).toEqual({ vx: 0, vy: 0 });
  });
});
