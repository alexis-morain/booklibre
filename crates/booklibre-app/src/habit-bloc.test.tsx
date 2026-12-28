// Les réglages d'allure d'une photo : ce qu'un geste change, ce qu'il garde, et
// ce que le panneau dit à qui ne voit pas les dessins.

import { renderToStaticMarkup } from "react-dom/server";
import { afterEach, describe, expect, it } from "vitest";
import { spreadGeometry, templateCapacity, type Album } from "./album";
import { habilleesDe } from "./cadre";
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

  it("un rond déplacé à la main garde sa place quand il redevient un rectangle", () => {
    let a = habillerPhoto(album(), 0, 0, { contour: "rond" });
    a = setSlotCadre(a, 0, 0, [0.3, 0.3, 0.4, 0.4 * (slot0(a).cadre![3] / slot0(a).cadre![2])]);
    const { cadre } = slot0(a);
    expect(slot0(habillerPhoto(a, 0, 0, { contour: "pilule" })).cadre).toEqual(cadre);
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
