// La fenêtre des pages d'ouverture, en rendu statique : quatre vrais boutons
// radio, un refus dit en toutes lettres, le titre et le bouton.

import { renderToStaticMarkup } from "react-dom/server";
import { afterEach, beforeAll, describe, expect, it } from "vitest";
import type { Album, Spread } from "./album";
import fixture from "./geometrie.fixture.json";
import { type Dump, setGeometrie } from "./geometrie";
import { setLangue } from "./i18n";
import { OuvertureView } from "./OuvertureView";

beforeAll(() => setGeometrie(fixture as unknown as Dump));
afterEach(() => setLangue("en"));

const planche = (template: string, n: number, plus: Partial<Spread> = {}): Spread => ({
  template,
  slots: Array.from({ length: n }, (_, i) => ({ src: `${template}${i}.jpg`, focal: [0.5, 0.5] as [number, number] })),
  ...plus,
});
const rendre = (...spreads: Spread[]) => {
  const album: Album = { version: 1, title: "t", trim_mm: { w: 210, h: 210 }, bleed_mm: 3, spreads };
  return renderToStaticMarkup(
    <OuvertureView album={album} at={0} profil={null} onPoser={() => {}} onClose={() => {}} />,
  );
};

describe("la fenêtre des pages d'ouverture", () => {
  it("offre les quatre modèles, titre prérempli, et éteint la carte sans lieux", () => {
    setLangue("fr");
    const html = rendre(planche("quad", 4, { caption: "Japon" }));
    expect(html.match(/name="ouverture-modele"/g)).toHaveLength(4);
    expect(html).toContain('value="Japon"');
    expect(html).toContain("Il faut des photos prises dans au moins deux lieux.");
    expect(html).toContain("Deux pages de plus");
    expect(html).toMatch(/<button type="submit" class="cta">/);
  });

  it("attend un titre avant de créer", () => {
    setLangue("en");
    expect(rendre(planche("quad", 4))).toMatch(/<button type="submit" class="cta" disabled="">/);
  });

  it("propose de transformer une planche d'une seule photo", () => {
    setLangue("en");
    expect(rendre(planche("solo", 1, { caption: "Japan" }))).toContain("In place of spread 1");
    expect(rendre(planche("quad", 4, { caption: "Japan" }))).not.toContain("In place of");
  });
});
