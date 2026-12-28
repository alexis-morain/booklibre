// Les réglages d'allure d'une photo : ce qu'un geste change, ce qu'il garde, et
// ce que le panneau dit à qui ne voit pas les dessins.

import { renderToStaticMarkup } from "react-dom/server";
import { afterEach, describe, expect, it } from "vitest";
import { spreadGeometry, templateCapacity, type Album } from "./album";
import { habilleesDe, type Cadre } from "./cadre";
import { habillerPhoto, setSlotCadre } from "./edits";
import fixture from "./geometrie.fixture.json";
import { setGeometrie, type Dump } from "./geometrie";
import { HabitBloc } from "./HabitBloc";
import { setLangue } from "./i18n";

setGeometrie(fixture as unknown as Dump);
afterEach(() => setLangue("en"));

const carnet = Object.entries((fixture as unknown as Dump).templates).find(([, g]) => g.carnet)![0];
const album = (template = "duo", n = 2): Album => ({
  version: 3,
  title: "test",
  trim_mm: { w: 210, h: 210 },
  bleed_mm: 3,
  spreads: [
    {
      template,
      slots: Array.from({ length: n }, (_, i) => ({ src: `p${i}.jpg`, focal: [0.5, 0.5] as [number, number] })),
    },
  ],
});
const case0 = (a: Album) => habilleesDe(a.spreads[0], spreadGeometry(a))[0];
const slot0 = (a: Album) => a.spreads[0].slots[0];

describe("habillerPhoto", () => {
  it("change un réglage et garde les autres", () => {
    let a = habillerPhoto(album(), 0, 0, { contour: "arche" });
    a = habillerPhoto(a, 0, 0, { angle: 4 });
    a = habillerPhoto(a, 0, 0, { bord_mm: 3 });
    expect(slot0(a).habit).toEqual({ angle: 4, bord_mm: 3, contour: "arche" });
    a = habillerPhoto(a, 0, 0, { contour: null });
    expect(slot0(a).habit).toEqual({ angle: 4, bord_mm: 3 });
    expect(slot0(habillerPhoto(a, 0, 0, null)).habit).toBeUndefined();
  });

  it("part de l'inclinaison d'une disposition déjà penchée", () => {
    const n = templateCapacity(carnet);
    const a = album(carnet, n);
    const avant = case0(a);
    const apres = case0(habillerPhoto(a, 0, 0, { contour: "arche" }));
    expect(apres.angle).toBeCloseTo(avant.angle, 6);
    expect(apres.bordMm).toBeCloseTo(avant.bordMm, 6);
  });

  it("le rond est rond, et rend sa place en partant, même après un bord", () => {
    const depart = album();
    let a = habillerPhoto(depart, 0, 0, { contour: "rond" });
    expect(case0(a).rect.w).toBeCloseTo(case0(a).rect.h, 1);
    a = habillerPhoto(a, 0, 0, { bord_mm: 4 });
    a = habillerPhoto(a, 0, 0, { bord_mm: 0 });
    a = habillerPhoto(a, 0, 0, { contour: null });
    expect(slot0(a)).toEqual(slot0(depart));
  });

  it("la place revient quel que soit le bord ou l'inclinaison réglés entre-temps", () => {
    for (const reglage of [{ bord_mm: 20 }, { angle: 15 }, { angle: -45, bord_mm: 10 }]) {
      const depart = album();
      let a = habillerPhoto(depart, 0, 0, { contour: "rond" });
      a = habillerPhoto(a, 0, 0, reglage);
      a = habillerPhoto(a, 0, 0, { contour: "arche" });
      expect(slot0(a).cadre).toBeUndefined();
      a = habillerPhoto(habillerPhoto(depart, 0, 0, reglage), 0, 0, { contour: "rond" });
      a = habillerPhoto(a, 0, 0, { bord_mm: 0, angle: 0 });
      a = habillerPhoto(a, 0, 0, { contour: null });
      expect(slot0(a).cadre).toBeUndefined();
    }
  });

  it("un rond à peine déplacé ou réduit à la main garde sa place", () => {
    const rond = habillerPhoto(album(), 0, 0, { contour: "rond" });
    const [x, y, w, h] = slot0(rond).cadre!;
    for (const main of [
      [x + 0.01, y, w, h],
      [x + w * 0.05, y + h * 0.05, w * 0.9, h * 0.9],
    ] as Cadre[]) {
      const a = setSlotCadre(rond, 0, 0, main);
      const { cadre } = slot0(a);
      expect(slot0(habillerPhoto(a, 0, 0, { contour: "pilule" })).cadre).toEqual(cadre);
    }
  });

  it("une photo déjà placée retrouve la place choisie avant le rond", () => {
    const placee = setSlotCadre(album(), 0, 0, [0.05, 0.05, 0.9, 0.9]);
    const a = habillerPhoto(placee, 0, 0, { contour: "rond" });
    expect(case0(a).rect.w).toBeCloseTo(case0(a).rect.h, 1);
    expect(slot0(habillerPhoto(a, 0, 0, { contour: null }))).toEqual(slot0(placee));
  });

  it("toutes les dispositions : un rond est carré et la coupe ne l'entame pas", () => {
    for (const nom of Object.keys((fixture as unknown as Dump).templates)) {
      const depart = album(nom, templateCapacity(nom));
      const g = spreadGeometry(depart);
      depart.spreads[0].slots.forEach((_, i) => {
        const a = habillerPhoto(depart, 0, i, { contour: "rond" });
        const { rect: r } = habilleesDe(a.spreads[0], g)[i];
        expect(Math.abs(r.w - r.h), nom).toBeLessThan(0.1);
        expect(Math.min(r.x, r.y, g.w - r.x - r.w, g.h - r.y - r.h), nom).toBeGreaterThan(g.bleed - 0.05);
        expect(habillerPhoto(a, 0, i, null).spreads[0].slots[i], nom).toEqual(depart.spreads[0].slots[i]);
      });
    }
  });

  it("une photo sans case ne fait rien tomber", () => {
    expect(() => habillerPhoto(album("duo", 5), 0, 4, { contour: "rond" })).not.toThrow();
  });

  it("le réglage que la disposition donne déjà ne s'écrit pas", () => {
    const a = album(carnet, templateCapacity(carnet));
    expect(habillerPhoto(a, 0, 0, { contour: null })).toBe(a);
  });

  it("rien à changer : le même album, donc aucun pas d'annulation", () => {
    const a = album();
    expect(habillerPhoto(a, 0, 0, { contour: null })).toBe(a);
    expect(habillerPhoto(a, 0, 0, null)).toBe(a);
    expect(habillerPhoto(a, 0, 9, { angle: 3 })).toBe(a);
  });
});

describe("HabitBloc", () => {
  const rendre = (habit = {}, propre = false) =>
    renderToStaticMarkup(
      <HabitBloc habit={habit} pose={habit} propre={propre} onDraft={() => {}} onHabiller={() => {}} />,
    );

  it("nomme chaque forme et dit laquelle est choisie", () => {
    setLangue("fr");
    const html = rendre({ contour: "rond" }, true);
    expect(html.match(/class="habit-forme"/g)).toHaveLength(9);
    expect(html).toMatch(/aria-pressed="true" aria-label="Rond"/);
    expect(html.match(/aria-pressed="true"/g)).toHaveLength(1);
    expect(html).not.toContain("habit.");
    expect(html).toContain("Rendre l’allure de la disposition");
  });

  it("dit de quel côté la photo penche, sans rien à rendre quand rien n'est changé", () => {
    expect(rendre({ angle: -3.5 })).toContain('aria-valuetext="3.5° to the right"');
    expect(rendre({ angle: 2 })).toContain('aria-valuetext="2° to the left"');
    expect(rendre()).toContain('aria-valuetext="straight"');
    expect(rendre()).not.toContain("Back to the layout");
  });

  it("la glissière reste fine, et s'élargit pour une photo posée plus loin", () => {
    expect(rendre({ angle: 3 })).toContain('min="-15" max="15"');
    expect(rendre({ angle: -40 })).toContain('min="-40" max="40"');
  });
});
