// Les écrans de l'iPhone en rendu statique, comme le reste du dépôt : de vrais
// groupes de radios, une jauge que VoiceOver lit, des échecs nommés.

import type { ReactNode } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import type { Album } from "./album";
import fixture from "./geometrie.fixture.json";
import { type Dump, setGeometrie } from "./geometrie";
import { setLangue, t } from "./i18n";
import { encreSurFond } from "./couleur";
import { IphoneAlbum } from "./AlbumIphone";
import {
  Absentes,
  Composition,
  corpsDuTexte,
  Ecran,
  Formats,
  sortiParLeHaut,
  Themes,
} from "./IphoneView";

setGeometrie(fixture as unknown as Dump);
beforeEach(() => setLangue("fr"));
afterEach(() => setLangue("en"));

describe("le format et le thème", () => {
  it("sont deux groupes de radios, un seul choix coché chacun", () => {
    const formats = renderToStaticMarkup(
      <Formats
        formats={[
          { name: "carre-21", label: "", w: 210, h: 210 },
          { name: "portrait-a4", label: "", w: 210, h: 297 },
        ] as never}
        choisi="carre-21"
        onChoisir={() => {}}
      />,
    );
    expect(formats).toContain('role="radiogroup" aria-label="Format"');
    expect(formats.match(/checked=""/g)).toHaveLength(1);
    expect(formats).toContain("A4 portrait");

    const themes = renderToStaticMarkup(
      <Themes
        themes={[{ id: "vacances", nom_fr: "Vacances", nom_en: "Holidays" }]}
        choisi={null}
        photos={[]}
        onChoisir={() => {}}
      />,
    );
    expect(themes.match(/type="radio"/g)).toHaveLength(2);
    expect(themes.indexOf("Sans thème")).toBeLessThan(themes.indexOf("Vacances"));
  });
});

describe("la composition", () => {
  const rendre = (lignes: string[], estDate = true) =>
    renderToStaticMarkup(
      <Composition
        lignes={lignes}
        photos={20}
        titre="Juin 2019"
        estDate={estDate}
        sousTitre="Carré 21 · Sans thème"
        onAnnuler={() => {}}
      />,
    );

  it("d'un album recomposé ne prétend pas avoir copié des photos", () => {
    const html = renderToStaticMarkup(
      <Composition
        lignes={[]}
        photos={null}
        titre="Corse"
        estDate={false}
        sousTitre="Carré 21 · Vacances"
        onAnnuler={() => {}}
      />,
    );
    expect(html).toContain("Corse");
    expect(html).not.toContain("Photos copiées");
    expect(html).not.toContain("Nouvel album");
  });

  it("se lit comme une progression et ne coche que ce qui est fait", () => {
    const html = rendre(["scan: 20 photos", "analyze: 10/20"]);
    expect(html).toContain('role="progressbar"');
    expect(html).toContain('aria-valuenow="38"');
    expect(html).toContain("Photos copiées dans l’app");
    expect(html).not.toContain("Rangées par date");
    expect(rendre(["chapters: 1 chapitres"])).toContain("1 chapitre<");
  });

  it("ne dit pas que le titre vient des dates quand il n'y en a pas", () => {
    expect(rendre([])).toContain("Le titre vient des dates");
    expect(rendre([], false)).not.toContain("Le titre vient des dates");
  });
});

describe("les photos absentes", () => {
  it("se nomment, avec leur motif", () => {
    expect(renderToStaticMarkup(<Absentes echecs={[]} />)).toBe("");
    const html = renderToStaticMarkup(
      <Absentes echecs={[{ nom: "IMG_1.WEBP", motif: "format-non-lu" }]} />,
    );
    expect(html).toContain("1 photo n’a pas pu être copiée");
    expect(html).toContain("IMG_1.WEBP");
    expect(html).toContain("format que Booklibre ne lit pas");
  });
});

describe("la barre d'un écran", () => {
  it("un titre qu'elle répète n'est pas relu par VoiceOver, et garde son sens d'écriture", () => {
    const barre = (repete: boolean) =>
      renderToStaticMarkup(
        <Ecran titre="رحلتنا" titreRepete={repete}>
          {null}
        </Ecran>,
      );
    expect(barre(true)).toContain('class="iphone-nav-titre" dir="auto" aria-hidden="true"');
    expect(barre(false)).not.toContain("aria-hidden");
  });
});

describe("la fiche de l'album", () => {
  const album = {
    version: 6,
    title: "Corse",
    trim_mm: { w: 210, h: 210 },
    bleed_mm: 3,
    spreads: [
      { template: "vide", slots: [] },
      { template: "duo", slots: [{ src: "a.jpg", focal: [0.5, 0.5] }, { src: "b.jpg", focal: [0.5, 0.5] }] },
      { template: "texte", slots: [], text: "Corse" },
      { template: "colophon", slots: [], text: "Composé avec Booklibre. ".repeat(8) },
    ],
  } as unknown as Album;
  const page = (planche = -1, a: Album = album, pages_simples = true, erreur: ReactNode = null) =>
    renderToStaticMarkup(
      <IphoneAlbum
        album={a}
        dir="/nulle/part"
        depart={planche}
        profil={{ pages_simples }}
        erreur={erreur}
        onAlbums={() => {}}
        onPlanche={() => {}}
        onLire={() => {}}
        onRetoucher={() => {}}
        onCouverture={() => {}}
        onExporter={() => {}}
        onCommander={() => {}}
      />,
    );
  const fiche = (pages_simples: boolean, a: Album = album) => {
    const html = page(-1, a, pages_simples);
    return html.slice(html.indexOf("en-main-bande"));
  };

  it("ouvre sur la couverture, première de la bande et cerclée", () => {
    const bande = fiche(true);
    expect(bande.match(/<li/g)).toHaveLength(album.spreads.length + 1);
    expect(bande.match(/aria-current="true"/g)).toHaveLength(1);
    expect(bande.indexOf('aria-current="true"')).toBeLessThan(bande.indexOf("Planche 1"));
  });

  it("revient sur la planche qu'on regardait, et sur la dernière si le livre a raccourci", () => {
    expect(page(1)).toContain('aria-label="Lire en plein écran : Planche 2"');
    expect(page(40)).toContain('aria-label="Lire en plein écran : Planche 4"');
    expect(page(-1)).toContain('aria-label="Lire en plein écran : Couverture, Corse"');
  });

  it("nomme l'export et la planche que « Retoucher » ouvre", () => {
    expect(page()).toContain('aria-label="Exporter"');
    expect(page()).toContain('aria-label="Retoucher, planche 2"');
    expect(page(2)).toContain('aria-label="Retoucher, planche 3"');
  });

  it("a perdu le thème, « Feuilleter » et l'étiquette de lieu, et ne vend rien sans boutique", () => {
    const html = page(1, { ...album, theme: "vacances", spreads: album.spreads.map((s) => ({ ...s, caption: "Bastia" })) } as Album);
    expect(html).not.toMatch(/Feuilleter|Thème|tag chap|Commander/);
    expect(html).toContain("Bastia");
    expect(html.match(/<button/g)!.length).toBe(album.spreads.length + 1 + 5);
  });

  it("dit une panne avant le livre", () => {
    const html = page(-1, album, true, <p role="alert">Disque plein</p>);
    expect(html.indexOf("Disque plein")).toBeLessThan(html.indexOf("en-main-scene"));
  });

  it("grise la page collée chez qui relie page par page, et nulle part ailleurs", () => {
    const collees = (h: string) => h.match(/class="mini-collee"/g)?.length ?? 0;
    expect(collees(fiche(true))).toBe(1);
    expect(collees(fiche(false))).toBe(0);
  });

  it("réduit une page de texte jusqu'à ce qu'elle tienne, par ses lignes autant que par sa longueur", () => {
    const carre = 0.5;
    expect(corpsDuTexte("Corse", carre)).toBe(4.2);
    expect(corpsDuTexte("Composé avec Booklibre. ".repeat(8), carre)).toBeLessThan(4.2);
    // Soixante signes, mais douze lignes : la longueur seule ne le verrait pas.
    expect(corpsDuTexte(Array(12).fill("Corse").join("\n"), carre)).toBeLessThan(2.5);
    expect(corpsDuTexte("mot ".repeat(5000), carre)).toBe(0.6);
  });

  it("montre le fond de chaque page, et une encre qui s'y lit", () => {
    expect(fiche(true)).not.toContain("mini-fond");
    const [a, b, c, d] = album.spreads;
    const html = fiche(true, {
      ...album,
      spreads: [a, { ...b, fond_gauche: "#1a2b3c" }, { ...c, fond_droite: "#101010" }, { ...d, fond_droite: "rouge" }],
    });
    expect(html.match(/class="mini-fond"/g)).toHaveLength(2);
    expect(html).toContain("left:0;background:#1a2b3c");
    expect(html).toContain("right:0;background:#101010");
    expect(html).toContain(`color:${encreSurFond("#101010")}`);
  });

  it("ne répète un titre dans la barre que s'il est sorti par le haut", () => {
    expect(sortiParLeHaut(false, -40, 800)).toBe(true);
    expect(sortiParLeHaut(false, 900, 800)).toBe(false);
    expect(sortiParLeHaut(true, 100, 800)).toBe(false);
  });

  it("ne promet pas de retouche que l'iPhone ne sait pas faire", () => {
    for (const cle of ["iphone.accueil.texte", "iphone.format.note", "iphone.suppr.album"] as const)
      expect(t(cle)).not.toMatch(/retouch|cinq formats|modifi|chang/i);
  });
});
