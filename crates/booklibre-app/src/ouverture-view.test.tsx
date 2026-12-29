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
const rendre = (...spreads: Spread[]) => rendreEn(0, ...spreads);
const rendreEn = (at: number, ...spreads: Spread[]) => {
  const album: Album = { version: 1, title: "t", trim_mm: { w: 210, h: 210 }, bleed_mm: 3, spreads };
  return renderToStaticMarkup(
    <OuvertureView album={album} at={at} profil={null} onPoser={() => {}} onClose={() => {}} />,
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

  it("dit que le titre manque, et que l'exemple n'en est pas un", () => {
    setLangue("fr");
    const vide = rendre(planche("quad", 4));
    expect(vide).toContain("Donnez un titre à la page pour la créer.");
    expect(vide).toContain('placeholder="Par exemple : Japon"');
    expect(rendre(planche("quad", 4, { caption: "Japon" }))).not.toContain("Donnez un titre");
  });

  it("dit d'où vient la photo d'une planche qui part avec elle", () => {
    setLangue("fr");
    const retouchee = planche("quad", 4, { edited: true });
    const html = rendreEn(0, retouchee, planche("solo", 1));
    expect(html).toContain("La photo était seule sur la planche 2, qui disparaît.");
    expect(html).toContain("Le livre garde son nombre de pages.");
    expect(html).not.toContain("La photo quitte la planche");
    expect(rendreEn(0, planche("quad", 4))).toContain("La photo quitte la planche 1");
  });

  it("prévient qu'elle coupe un chapitre en cours, pas qu'elle en ouvre un", () => {
    setLangue("fr");
    const tokyo = planche("quad", 4, { caption: "Tokyo" });
    expect(rendreEn(1, tokyo, planche("trio", 3))).toContain("Un nouveau chapitre commence ici, après « Tokyo » (planche 1).");
    expect(rendreEn(1, tokyo, planche("trio", 3, { caption: "Kyoto" }))).not.toContain("nouveau chapitre commence");
    expect(rendreEn(0, planche("quad", 4))).not.toContain("nouveau chapitre commence");
  });

  it("propose de transformer une planche d'une seule photo", () => {
    setLangue("en");
    expect(rendre(planche("solo", 1, { caption: "Japan" }))).toContain("In place of spread 1");
    expect(rendre(planche("quad", 4, { caption: "Japan" }))).not.toContain("In place of");
  });

  it("rouvre une ouverture sur son propre modèle, pas sur celui de la précédente", () => {
    const titre = { type: "texte" as const, texte: "Kyoto", chapitre: true, x: 18, y: 35, w: 180, h: 30, taille_pt: 62 };
    const voilee = planche("full1", 1, { caption: "Nara", objets: [{ ...titre, texte: "Nara" }] });
    voilee.slots[0].voile = true;
    const couleur = planche("full1", 1, { caption: "Kyoto", fond_gauche: "#617080", objets: [titre] });
    const radios = rendreEn(1, voilee, couleur).match(/<input[^>]*name="ouverture-modele"[^>]*>/g)!;
    expect(radios.map((r) => r.includes("checked"))).toEqual([true, false, false, false]);
  });
});
