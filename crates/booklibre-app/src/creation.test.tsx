// La création en trois étapes, en rendu statique : la première étape, l'étape
// retrouvée après un échec, et ce que chaque thème dit et montre.

import { renderToStaticMarkup } from "react-dom/server";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { ApercuThemeGrand } from "./ApercuThemeGrand";
import { type ChoixCreation, Creation, dossierLu, legendesAuChoix, photosDApercu } from "./Creation";
import { clePrix } from "./guichet";
import { type Lang, setLangue } from "./i18n";
import { descriptionDuTheme, setThemes, type Theme } from "./theme";

const T = [
  { id: "mariage", nom_fr: "Mariage", nom_en: "Wedding", couverture_fond: "#f4efe6", pages_fonds: ["#fbf8f2"], pages_regle: "uni", legendes: "rien" },
  { id: "vacances", nom_fr: "Vacances", nom_en: "Holidays", couverture_fond: "#1f5f8b", pages_fonds: [], pages_regle: "aucun", legendes: "lieu", carnet: "k3w5" },
] as unknown as Theme[];

const survol = {
  photos: 300,
  petit: false,
  miniatures: [
    { src: "a", w: 90, h: 160, url: "data:a" },
    { src: "b", w: 160, h: 90, url: "data:b" },
  ],
};

const rendre = (depart: ChoixCreation | null = null) =>
  renderToStaticMarkup(
    <Creation
      dir="/photos"
      titre="Corse"
      onTitre={() => {}}
      nomDossier="photos"
      formats={[{ name: "carre-21", w: 210, h: 210, about: "" }]}
      format="carre-21"
      onFormat={() => {}}
      survol={survol as never}
      parPlanche={3.2}
      depart={depart}
      onChangerDossier={() => {}}
      onAnnuler={() => {}}
      onComposer={() => {}}
    />,
  );

beforeEach(() => {
  // Node 20, celui de la CI, n'a pas de `navigator`.
  vi.stubGlobal("navigator", { language: "fr-FR" });
  setLangue("fr");
  setThemes(T);
});
afterEach(() => {
  setLangue("en");
  vi.unstubAllGlobals();
});

describe("la création", () => {
  it("s'ouvre sur la taille, sans thème, ni prix, ni bouton Composer", () => {
    const h = rendre();
    expect(h).toContain("Étape 1 sur 3");
    expect(h).toContain("Continuer");
    expect(h).not.toContain("theme-creation");
    expect(h).not.toContain("creation-longueur");
    expect(h).not.toContain("Retour");
  });

  it("revient à la dernière étape, avec ses choix, après une composition qui n'a pas abouti", () => {
    const h = rendre({ format: "carre-21", planches: 24, legendes: false, theme: "mariage" });
    expect(h).toContain("Étape 3 sur 3");
    expect(h).toContain("Mariage");
    expect(h).toContain('value="48"');
    // Des pages, jamais un compte de photos.
    expect(h).toContain("48 pages");
    expect(h).not.toMatch(/\d+ photos/);
  });

  it("ne demande les légendes que si le thème n'écrit rien", () => {
    expect(legendesAuChoix(null)).toBe(true);
    expect(legendesAuChoix("mariage")).toBe(true);
    expect(legendesAuChoix("vacances")).toBe(false);
  });

  it("laisse les longueurs ouvertes quand le dossier n'a pas pu être lu", () => {
    expect(dossierLu(null)).toBeNull();
    expect(dossierLu("echec")).toEqual({ photos: Infinity, petit: false });
  });

  it("met la couverture proposée en tête des photos d'aperçu", () => {
    expect(photosDApercu(survol as never)).toEqual(["data:b", "data:a"]);
    expect(photosDApercu(null)).toEqual([]);
  });
});

describe("un thème à la création", () => {
  it("se décrit, chacun autrement, dans les deux langues", () => {
    for (const l of ["fr", "en"] as Lang[]) {
      setLangue(l);
      const dits = [null, "famille", "vacances", "anniversaire", "mariage", "naissance"].map(descriptionDuTheme);
      expect(new Set(dits).size).toBe(6);
      expect(dits.every((d) => d && !d.startsWith("creation."))).toBe(true);
    }
    expect(descriptionDuTheme("inconnu")).toBeNull();
  });

  it("se voit : ses couleurs, ses photos penchées, ses mots", () => {
    const vu = (theme: Theme | null) =>
      renderToStaticMarkup(<ApercuThemeGrand theme={theme} photos={["data:b"]} titre="Corse" ratio={1} />);
    expect(vu(T[1])).toContain("#1f5f8b");
    // Deux photos penchées sur cinq : le Composer n'en penche que quelques-unes.
    expect(vu(T[1]).split(" carnet").length - 1).toBe(2);
    expect(vu(T[1])).toContain("<small");
    expect(vu(T[0])).toContain("#fbf8f2");
    expect(vu(T[0])).not.toContain("carnet");
    expect(vu(null)).not.toContain("<small");
  });
});

it("la clé d'un prix ne porte que la taille, la reliure, les pages et le pays", () => {
  expect(clePrix("carre-21", "rigide", 96, "FR")).toBe("carre-21|rigide|96|FR");
});
