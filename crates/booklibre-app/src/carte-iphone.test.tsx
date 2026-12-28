// La carte sur iPhone (K1) : posée par la même règle que l'ordinateur, choisie
// comme les autres ajouts, cadrée à deux doigts, sans rien offrir de trop à une
// carte de voyage.

import { renderToStaticMarkup } from "react-dom/server";
import { beforeAll, describe, expect, it, vi } from "vitest";
import type { Album, Objet } from "./album";
import { ChoixAjout, ReglagesObjet } from "./AjoutsIphone";
import { spreadGeometry } from "./album";
import type { Cadrage, DessinCarte } from "./carte";
import { CarteIphone } from "./CarteIphone";
import { Lieux } from "./CarteLieux";
import { addCarte, pageDeCarte } from "./edits";
import fixture from "./geometrie.fixture.json";
import { type Dump, setGeometrie } from "./geometrie";
import { setLangue, t } from "./i18n";
import { ObjetsPlanche } from "./ObjetsPlanche";
import { cadragePince, kmParMm, type ObjetCarte } from "./useCarte";

setGeometrie(fixture as unknown as Dump);
const album = (slots: unknown[], template: string, objets?: Objet[]) =>
  ({
    version: 9,
    trim_mm: fixture.trim_mm,
    bleed_mm: fixture.bleed_mm,
    spreads: [
      { template: "texte", slots: [] },
      { template, slots, objets },
    ],
  }) as unknown as Album;
const carte: ObjetCarte = { x: 20, y: 20, w: 100, h: 80, type: "carte", source: "photos" } as ObjetCarte;
const voyage = { x: 20, y: 20, w: 100, h: 80, type: "carte", debut: 0, fin: 3 } as ObjetCarte;
const rendu = (objet: ObjetCarte) =>
  renderToStaticMarkup(
    <CarteIphone
      album={album([], "texte", [objet])}
      cle="a"
      planche={1}
      index={0}
      objet={objet}
      version={0}
      pas={null}
      onReglages={() => undefined}
      onOk={() => {}}
    />,
  );

beforeAll(() => {
  setLangue("fr");
  vi.stubGlobal("window", globalThis.window ?? { innerHeight: 800 });
});

describe("poser une carte", () => {
  it("la page entière libre, la droite d'abord, sinon celle des autres ajouts", () => {
    const vide = album([], "texte");
    const g = spreadGeometry(vide);
    expect(pageDeCarte(vide, 1, null)).toBe(true);
    const page = { x: g.w / 2 + 10, y: 10, w: 100, h: 100 };
    const [posee] = addCarte(vide, 1, page, 1).spreads[1].objets!;
    expect(posee).toMatchObject({ type: "carte", source: "photos" });
    expect(posee.x).toBeGreaterThanOrEqual(g.w / 2);
  });

  it("« Ajouter » la propose avec les autres", () => {
    const vu = renderToStaticMarkup(<ChoixAjout onChoisir={() => {}} />);
    expect(vu).toContain(t("objet.carte"));
    expect(vu).toContain(t("retouche.ajouter.carte.note"));
  });
});

describe("choisir une carte", () => {
  it("la liste de la planche l'ouvre, et ne renvoie plus à l'ordinateur", () => {
    const vu = renderToStaticMarkup(
      <ObjetsPlanche album={album([], "texte", [carte])} planche={1} seul={null} onChoisir={() => {}} onRetirer={() => {}} />,
    );
    expect(vu).toContain(t("retouche.modifier"));
    expect(vu).not.toContain("ordinateur");
  });

  it("sa feuille a la taille, l'angle et la position, pas de couleur d'objet", () => {
    const a = album([], "texte", [carte]);
    const vu = renderToStaticMarkup(
      <ReglagesObjet objet={carte} geom={spreadGeometry(a)} gaucheInterdite={false} onChanger={() => {}} onPolice={() => {}} />,
    );
    for (const cle of ["ajout.plus.grand", "ajout.tourner.droite", "ajout.vers.haut", "ajout.autre.page"] as const)
      expect(vu).toContain(t(cle));
    expect(vu).not.toContain(t("objet.couleur"));
  });
});

describe("l'écran de la carte", () => {
  it("offre d'ajouter un lieu à une carte des photos", () => {
    expect(rendu(carte)).toContain(t("carte.ajout.chercher"));
  });

  it("dit à une carte de voyage pourquoi elle garde ses étapes", () => {
    const vu = rendu(voyage);
    expect(vu).not.toContain(t("carte.ajout.chercher"));
    expect(vu).toContain(t("carte.iphone.voyage"));
  });

  it("un lieu ouvert se déplace par boutons, là où l'écran le demande", () => {
    const lieux = [{ id: "p1", nom: "Calvi", lat: 42, lon: 8, photos: 3, masque: false, sur_la_carte: [0.5, 0.5] as [number, number] }];
    const liste = (onPousser?: () => void) =>
      renderToStaticMarkup(
        <Lieux
          lieux={lieux}
          reglages={{}}
          carte={{ couleur: "#000000", taille: 5 }}
          ouvert="p1"
          detaillable
          onOuvrir={() => {}}
          onEchap={() => {}}
          onLieu={() => {}}
          onOrdre={() => {}}
          onRetirer={() => {}}
          onPousser={onPousser}
        />,
      );
    expect(liste(() => {})).toContain(t("ajout.vers.haut"));
    expect(liste()).not.toContain(t("ajout.vers.haut"));
  });
});

describe("cadrer à deux doigts", () => {
  const c: Cadrage = { lat: 0, lon: 0, demi_km: 100 };
  const d = { viewbox: [0, 0, 100, 80] } as DessinCarte;

  it("écarter rapproche, et le lieu sous les doigts y reste", () => {
    // Les doigts tiennent un point 20 mm à droite du centre et doublent.
    const p = cadragePince(c, d, 2, -20, 0);
    expect(p.demi_km).toBe(50);
    // Ce point est à 20 mm × 2 km/mm = 40 km ; il reste 20 mm à droite.
    const km = p.lon * 111.32;
    expect(km + 20 * kmParMm(p, d)).toBeCloseTo(40, 0);
  });

  it("un seul doigt déplace sans changer l'échelle", () => {
    expect(cadragePince(c, d, 1, 10, 0).demi_km).toBe(100);
    expect(cadragePince(c, d, 1, 10, 0).lon).toBeLessThan(0);
  });
});
