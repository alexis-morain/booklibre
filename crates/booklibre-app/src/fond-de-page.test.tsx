// Le fond de page dans l'éditeur (F-s2) : de quelle photo viennent les teintes
// d'une page, quels côtés s'offrent, ce que la palette dit de chaque pastille,
// et qu'un choix, y compris « toutes les pages », est un seul pas.

import { renderToStaticMarkup } from "react-dom/server";
import { afterEach, describe, expect, it } from "vitest";
import { Album, Slot, Spread, slotsFor, spreadGeometry } from "./album";
import { setFondDePage, setFondDeToutesLesPages } from "./edits";
import { FondDePage } from "./FondDePage";
import { FondPanneau } from "./FondAuPointeur";
import { FOND_CREME } from "./fond";
import { cibleParDefaut, cotesOfferts, fondDeLaCible, photoDeLaPage } from "./fondPage";
import fixture from "./geometrie.fixture.json";
import { Dump, setGeometrie } from "./geometrie";
import { setLangue, t } from "./i18n";
import { PaletteFond } from "./PaletteFond";

setGeometrie(fixture as unknown as Dump);
afterEach(() => setLangue("en"));

const slot = (i: number): Slot => ({ src: `p${i}.jpg`, focal: [0.5, 0.5] });
const spread = (template: string, n: number): Spread => ({
  template,
  slots: Array.from({ length: n }, (_, i) => slot(i)),
});
const album = (...spreads: Spread[]): Album => ({
  version: 3,
  title: "test",
  root: "/tmp",
  trim_mm: { w: 210, h: 210 },
  bleed_mm: 3,
  spreads,
});

describe("photoDeLaPage : d'où viennent les teintes d'une page", () => {
  const a = album(spread("duo", 2));
  const g = spreadGeometry(a);
  const rects = slotsFor("duo", 2, g);
  const gauche = rects.findIndex((r) => r.x + r.w / 2 < g.w / 2);
  const droite = rects.findIndex((r) => r.x + r.w / 2 >= g.w / 2);

  it("prend la photo de la page visée", () => {
    expect(gauche).toBeGreaterThanOrEqual(0);
    expect(droite).toBeGreaterThanOrEqual(0);
    expect(photoDeLaPage(a.spreads[0], "gauche", g)).toBe(`p${gauche}.jpg`);
    expect(photoDeLaPage(a.spreads[0], "droite", g)).toBe(`p${droite}.jpg`);
  });

  it("prend la plus grande case de la page", () => {
    const b = album(spread("trio", 3));
    const gb = spreadGeometry(b);
    const rs = slotsFor("trio", 3, gb);
    const area = (i: number) => rs[i].w * rs[i].h;
    for (const cote of ["gauche", "droite"] as const) {
      const idx = rs
        .map((r, i) => ({ i, r }))
        .filter(({ r }) => (r.x + r.w / 2 < gb.w / 2) === (cote === "gauche"))
        .sort((x, y) => area(y.i) - area(x.i))[0]?.i;
      if (idx !== undefined) expect(photoDeLaPage(b.spreads[0], cote, gb)).toBe(`p${idx}.jpg`);
    }
  });

  it("« les deux » prend la plus grande case de la planche", () => {
    const b = album(spread("trio", 3));
    const gb = spreadGeometry(b);
    const rs = slotsFor("trio", 3, gb);
    const plus = rs.reduce((m, r, i) => (r.w * r.h > rs[m].w * rs[m].h ? i : m), 0);
    expect(photoDeLaPage(b.spreads[0], "les-deux", gb)).toBe(`p${plus}.jpg`);
  });

  it("à défaut de photo sur la page, prend celle de la planche", () => {
    const b = album(spread("solo", 1));
    const gb = spreadGeometry(b);
    const r = slotsFor("solo", 1, gb)[0];
    const surGauche = r.x + r.w / 2 < gb.w / 2;
    const autre = surGauche ? "droite" : "gauche";
    expect(photoDeLaPage(b.spreads[0], autre, gb)).toBe("p0.jpg");
  });

  it("sans photo du tout, aucune teinte", () => {
    const b = album({ template: "vide", slots: [] });
    expect(photoDeLaPage(b.spreads[0], "gauche", spreadGeometry(b))).toBeNull();
    expect(photoDeLaPage(b.spreads[0], "les-deux", spreadGeometry(b))).toBeNull();
  });
});

describe("les côtés offerts", () => {
  it("trois positions, « les deux » d'abord proposé", () => {
    expect(cotesOfferts(2, { pages_simples: false })).toEqual(["gauche", "droite", "les-deux"]);
    expect(cotesOfferts(0, null)).toEqual(["gauche", "droite", "les-deux"]);
    expect(cibleParDefaut(cotesOfferts(2, null))).toBe("les-deux");
  });

  it("la page collée dans la couverture n'est pas offerte : la première planche n'a que sa droite", () => {
    expect(cotesOfferts(0, { pages_simples: true })).toEqual(["droite"]);
    expect(cibleParDefaut(["droite"])).toBe("droite");
    expect(cotesOfferts(1, { pages_simples: true })).toEqual(["gauche", "droite", "les-deux"]);
  });
});

describe("fondDeLaCible : ce que la palette montre comme posé", () => {
  const base: Spread = { template: "duo", slots: [] };
  it("une page : sa couleur, ou null pour le blanc papier", () => {
    const s = { ...base, fond_gauche: "#1A1A1A" };
    expect(fondDeLaCible(s, "gauche")).toBe("#1a1a1a");
    expect(fondDeLaCible(s, "droite")).toBeNull();
  });
  it("les deux : la couleur commune, sinon indéterminé (rien n'est pressé)", () => {
    expect(fondDeLaCible({ ...base, fond_gauche: "#000000", fond_droite: "#000000" }, "les-deux")).toBe("#000000");
    expect(fondDeLaCible(base, "les-deux")).toBeNull();
    expect(fondDeLaCible({ ...base, fond_gauche: "#000000" }, "les-deux")).toBeUndefined();
    expect(fondDeLaCible({ ...base, fond_gauche: "#000000", fond_droite: "#f3ead8" }, "les-deux")).toBeUndefined();
  });
  it("une valeur illisible vaut le blanc papier, comme au moteur", () => {
    expect(fondDeLaCible({ ...base, fond_gauche: "noir" }, "gauche")).toBeNull();
  });
});

describe("un choix de fond est un seul pas d'annulation", () => {
  const a = album(spread("duo", 2), spread("solo", 1));
  const pile: Album[] = [];
  const appliquer = (edit: (x: Album) => Album, x: Album) => {
    const suivant = edit(x);
    if (suivant !== x) pile.push(x);
    return suivant;
  };

  it("poser, changer, retirer : un pas chacun, ⌘Z rend l'album d'avant", () => {
    pile.length = 0;
    const b = appliquer((x) => setFondDePage(x, 0, "droite", "#1a1a1a"), a);
    const c = appliquer((x) => setFondDePage(x, 0, "droite", "#f3ead8"), b);
    const d = appliquer((x) => setFondDePage(x, 0, "droite", null), c);
    expect(pile).toEqual([a, b, c]);
    expect("fond_droite" in d.spreads[0]).toBe(false);
  });

  it("« toutes les pages » : un pas, quel que soit le nombre de planches", () => {
    pile.length = 0;
    const b = appliquer((x) => setFondDeToutesLesPages(x, "#1a1a1a"), a);
    expect(pile).toEqual([a]);
    expect(b.spreads.every((s) => s.fond_gauche === "#1a1a1a" && s.fond_droite === "#1a1a1a")).toBe(true);
    appliquer((x) => setFondDeToutesLesPages(x, null), b);
    expect(pile).toEqual([a, b]);
  });
});

describe("le composant FondDePage", () => {
  const a = album(spread("duo", 2), spread("solo", 1));
  const rendu = (spreadIndex = 0, reliure: { pages_simples: boolean } | null = null, alb = a) =>
    renderToStaticMarkup(
      <FondDePage
        album={alb}
        spread={alb.spreads[spreadIndex]}
        index={spreadIndex}
        reliure={reliure}
        onFond={() => {}}
        onToutes={() => {}}
      />,
    ).replace(/&#x27;|&rsquo;/g, "’");

  it("offre les trois cibles, une seule choisie", () => {
    setLangue("fr");
    const h = rendu();
    expect(h).toContain(t("fond.cible.gauche"));
    expect(h).toContain(t("fond.cible.droite"));
    expect(h).toContain(t("fond.cible.deux"));
    expect(h.match(/type="radio"/g)).toHaveLength(3);
    expect(h.match(/checked=""/g)).toHaveLength(1);
  });

  it("la première planche en pages simples n'offre que sa page", () => {
    setLangue("fr");
    const h = rendu(0, { pages_simples: true });
    expect(h.match(/type="radio"/g)).toHaveLength(1);
    expect(h).not.toContain(t("fond.cible.gauche"));
  });

  it("ses pastilles disent leur couleur et leur état", () => {
    setLangue("fr");
    const h = rendu();
    for (const cle of ["fond.nom.papier", "fond.nom.creme", "fond.nom.noir"] as const) {
      expect(h).toContain(`aria-label="${t(cle)}"`);
    }
    // Aucun fond posé : seul le blanc papier est pressé.
    expect(h.match(/aria-pressed="true"/g)).toHaveLength(1);
    expect(h).toMatch(/aria-pressed="true"[^>]*aria-label="blanc papier"|aria-label="blanc papier"[^>]*aria-pressed="true"/);
  });

  it("annonce la pastille posée", () => {
    setLangue("fr");
    const posee = setFondDePage(a, 0, "les-deux", "#1a1a1a");
    const h = rendu(0, null, posee);
    expect(h).toMatch(/aria-pressed="true"[^>]*aria-label="noir"|aria-label="noir"[^>]*aria-pressed="true"/);
    expect(h).not.toMatch(/aria-pressed="true"[^>]*aria-label="blanc papier"/);
  });

  it("deux pages de fonds différents : aucune pastille n'est pressée", () => {
    setLangue("fr");
    const mixte = setFondDePage(a, 0, "gauche", "#1a1a1a");
    const h = rendu(0, null, mixte);
    expect(h.match(/aria-pressed="true"/g)).toBeNull();
  });

  it("« Appliquer à toutes » sans couleur choisie est grisé et dit pourquoi ; « Retirer » aussi sans fond", () => {
    setLangue("fr");
    const h = rendu();
    expect(h).toContain(t("fond.toutes"));
    expect(h).toContain(t("fond.toutes.retirer"));
    expect(h).toMatch(new RegExp(`<button[^>]*disabled=""[^>]*>${t("fond.toutes.retirer")}`));
    expect(h).toMatch(new RegExp(`<button[^>]*disabled=""[^>]*>${t("fond.toutes")}`));
  });

  it("avec un fond posé, les deux boutons sont actifs", () => {
    setLangue("fr");
    const posee = setFondDePage(a, 0, "les-deux", "#1a1a1a");
    const h = rendu(0, null, posee);
    expect(h).not.toMatch(new RegExp(`<button[^>]*disabled=""[^>]*>${t("fond.toutes")}`));
    expect(h).not.toMatch(new RegExp(`<button[^>]*disabled=""[^>]*>${t("fond.toutes.retirer")}`));
  });

  it("parle anglais aussi, sans le nom d'avant", () => {
    setLangue("en");
    const h = rendu();
    expect(h).toContain(t("fond.cible.deux"));
    expect(h).not.toContain("Colophon");
  });
});

describe("la palette de la couverture est celle d'avant", () => {
  it("garde son groupe, sa phrase et ses huit pastilles possibles", () => {
    setLangue("fr");
    const h = renderToStaticMarkup(
      <PaletteFond album={{ ...album(), cover: { title: "t", fond: "#1a1a1a" } }} onFond={() => {}} />,
    );
    expect(h).toContain(`aria-label="${t("fond.titre")}"`);
    expect(h).toContain(t("fond.phrase"));
    expect(h).toMatch(/aria-pressed="true"[^>]*aria-label="noir"|aria-label="noir"[^>]*aria-pressed="true"/);
  });
});

// « Couleur du fond… » au clic droit sur une page : la palette du fond de page,
// pour la page cliquée seulement, dans un panneau posé au pointeur. Les gestes
// (`setFondDePage`) sont ceux du panneau de la planche : un pas d'annulation.
describe("le fond de la page cliquée (menu contextuel)", () => {
  const a = album({ ...spread("duo", 2), fond_droite: FOND_CREME });

  it("nomme la page cliquée, en FR et en EN", () => {
    setLangue("fr");
    const fr = renderToStaticMarkup(
      <FondPanneau album={a} spread={a.spreads[0]} cote="droite" onFond={() => {}} />,
    );
    expect(fr).toContain("Fond de la page de droite");
    const gauche = renderToStaticMarkup(
      <FondPanneau album={a} spread={a.spreads[0]} cote="gauche" onFond={() => {}} />,
    );
    expect(gauche).toContain("Fond de la page de gauche");
    setLangue("en");
    const en = renderToStaticMarkup(
      <FondPanneau album={a} spread={a.spreads[0]} cote="droite" onFond={() => {}} />,
    );
    expect(en).toContain("Right page background");
  });

  it("montre la couleur posée sur CETTE page comme choisie, pas celle de l'autre", () => {
    const droite = renderToStaticMarkup(
      <FondPanneau album={a} spread={a.spreads[0]} cote="droite" onFond={() => {}} />,
    );
    expect(droite).toContain(`aria-pressed="true" class="fond-pastille actif" style="background:${FOND_CREME}"`);
    const gauche = renderToStaticMarkup(
      <FondPanneau album={a} spread={a.spreads[0]} cote="gauche" onFond={() => {}} />,
    );
    // La page de gauche n'a pas de fond : c'est le blanc papier qui est pressé.
    expect(gauche).not.toContain(`class="fond-pastille actif" style="background:${FOND_CREME}"`);
    expect(gauche).toMatch(/fond-pastille actif papier/);
  });

  it("offre les mêmes gestes que le panneau de la planche, sans « toutes les pages »", () => {
    const html = renderToStaticMarkup(
      <FondPanneau album={a} spread={a.spreads[0]} cote="droite" onFond={() => {}} />,
    );
    expect(html).toContain("fond-autre");
    expect(html).not.toContain("fond-toutes");
    // Chaque pastille est un bouton natif, nommé.
    expect(html).toContain('aria-label="');
  });
});

describe("le fond au clavier : les deux pages s'offrent", () => {
  const a2 = album({ ...spread("duo", 2), fond_gauche: FOND_CREME });
  const rendre = (cotes?: ("gauche" | "droite")[], cote: "gauche" | "droite" = "droite") =>
    renderToStaticMarkup(
      <FondPanneau album={a2} spread={a2.spreads[0]} cote={cote} cotes={cotes} onFond={() => {}} />,
    );

  it("ouvert au clavier, propose page de gauche et page de droite, la page visée cochée", () => {
    setLangue("fr");
    const h = rendre(["gauche", "droite"]);
    expect(h.match(/type="radio"/g)).toHaveLength(2);
    expect(h).toContain("Page de gauche");
    expect(h).toContain("Page de droite");
    expect(h).toMatch(/checked=""[^>]*\/?>\s*Page de droite|Page de droite[^<]*<input[^>]*checked/);
  });

  it("à la souris, aucun sélecteur : la page cliquée est la page visée", () => {
    expect(rendre()).not.toContain('type="radio"');
    expect(rendre(["droite"])).not.toContain('type="radio"');
  });

  it("montre le fond de la page choisie, pas de l'autre", () => {
    const g = rendre(["gauche", "droite"], "gauche");
    expect(g).toContain(`aria-pressed="true" class="fond-pastille actif" style="background:${FOND_CREME}"`);
  });
});
