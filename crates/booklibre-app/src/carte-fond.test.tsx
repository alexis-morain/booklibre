// Le fond détaillé dans le panneau (K3) : ce que l'encart dit avant tout clic.

import { renderToStaticMarkup } from "react-dom/server";
import { beforeAll, describe, expect, it } from "vitest";
import type { Album } from "./album";
import type { InfosCarte, ReglagesCarte } from "./carte";
import { molettePourLaCarte } from "./CarteCadreur";
import { Fond } from "./CarteFond";
import { setLangue, t } from "./i18n";
import { etatFond } from "./fond-carte";
import type { Carte } from "./useCarte";

const rendu = (reglages: ReglagesCarte, infos: Partial<InfosCarte> | null, album: Partial<Album> = {}) =>
  renderToStaticMarkup(
    <Fond
      album={{ spreads: [], ...album } as unknown as Album}
      carte={
        { reglages, infos, demande: { source: "photos", largeur_mm: 9 }, fondsLus: etatFond().recus } as unknown as Carte
      }
      onColophon={() => {}}
    />,
  );
const colophon = {} as Album["colophon"];

beforeAll(() => setLangue("fr"));

describe("le fond d'une carte", () => {
  it("sans moteur, rien à choisir ; simple, rien à télécharger", () => {
    expect(rendu({}, null)).toBe("");
    const html = rendu({}, {});
    expect(html).toContain(t("carte.fond.detaille"));
    expect(html).not.toContain("<button");
    expect(html).not.toContain("checkbox");
  });

  it("dit les deux services avant le bouton", () => {
    const html = rendu({ fond: "detaille" }, { fond_refus: "absent" });
    for (const s of ["OpenFreeMap", "Terrain Tiles", "adresse IP"]) expect(html).toContain(s);
    expect(html.indexOf("adresse IP")).toBeLessThan(html.indexOf(t("carte.fond.telecharger") + "</button>"));
    expect(html.match(/type="checkbox"/g)).toHaveLength(4);
  });

  it("sans fond possible, la raison et pas de bouton", () => {
    for (const r of ["monde", "pole"] as const) {
      const html = rendu({ fond: "detaille" }, { fond_refus: r });
      expect(html).toContain(t(`carte.fond.refus.${r}`));
      expect(html).not.toContain("<button");
    }
  });

  it("propose la page de colophon une fois le fond là, à un album qui sait l'écrire", () => {
    const bouton = t("carte.fond.colophon.ajouter");
    expect(rendu({ fond: "detaille" }, {}, { colophon })).toContain(bouton);
    expect(rendu({ fond: "detaille" }, {})).not.toContain(bouton);
    expect(rendu({ fond: "detaille" }, { fond_refus: "absent" }, { colophon })).not.toContain(bouton);
  });
});

describe("la molette sur l'aperçu", () => {
  it("seule, elle fait défiler le panneau ; avec ⌘ ou Ctrl, elle rapproche", () => {
    expect(molettePourLaCarte({ metaKey: false, ctrlKey: false })).toBe(false);
    expect(molettePourLaCarte({ metaKey: true, ctrlKey: false })).toBe(true);
    expect(molettePourLaCarte({ metaKey: false, ctrlKey: true })).toBe(true);
  });
});
