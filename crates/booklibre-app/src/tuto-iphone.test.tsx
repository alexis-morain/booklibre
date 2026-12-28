// La présentation de l'iPhone : quand elle se montre, et ce qu'elle promet.

import { renderToStaticMarkup } from "react-dom/server";
import { afterEach, describe, expect, it, vi } from "vitest";
import { CompteIphone } from "./CompteIphone";
import { setLangue, t } from "./i18n";
import {
  aideRetoucheVue,
  ETAPES,
  noterAideRetoucheVue,
  noterTutoVu,
  TutoIphone,
  tutoAMontrer,
  tutoVu,
} from "./TutoIphone";

afterEach(() => {
  vi.unstubAllGlobals();
  setLangue("fr");
});

describe("la présentation", () => {
  it("attend de savoir qu'il n'y a aucun album, et ne revient jamais", () => {
    expect(tutoAMontrer(false, null)).toBe(false);
    expect(tutoAMontrer(false, 2)).toBe(false);
    expect(tutoAMontrer(false, 0)).toBe(true);
    expect(tutoAMontrer(true, 0)).toBe(false);
  });

  it("se souvient d'elle et de l'aide séparément", () => {
    const m = new Map<string, string>();
    vi.stubGlobal("localStorage", {
      getItem: (k: string) => m.get(k) ?? null,
      setItem: (k: string, v: string) => void m.set(k, v),
      removeItem: (k: string) => void m.delete(k),
    });
    expect([tutoVu(), aideRetoucheVue()]).toEqual([false, false]);
    noterTutoVu();
    expect([tutoVu(), aideRetoucheVue()]).toEqual([true, false]);
    noterAideRetoucheVue();
    expect(aideRetoucheVue()).toBe(true);
    expect([...m.keys()]).toEqual(["booklibre.tuto", "booklibre.aide-retouche"]);
  });

  it("se tait quand le stockage refuse", () => {
    vi.stubGlobal("localStorage", {
      getItem: () => {
        throw new Error("refusé");
      },
    });
    expect(tutoVu()).toBe(true);
  });

  it("se tait quand le stockage se lit sans s'écrire", () => {
    vi.stubGlobal("localStorage", {
      getItem: () => null,
      setItem: () => {
        throw new Error("plein");
      },
    });
    expect([tutoVu(), aideRetoucheVue()]).toEqual([true, true]);
  });

  it("se tait quand le stockage oublie sans rien dire", () => {
    vi.stubGlobal("localStorage", { getItem: () => null, setItem: () => {}, removeItem: () => {} });
    expect([tutoVu(), aideRetoucheVue()]).toEqual([true, true]);
  });

  it("montre toujours une sortie, et se referme depuis Compte", () => {
    setLangue("fr");
    expect(renderToStaticMarkup(<TutoIphone onFin={() => {}} />)).toContain(">Passer<");
    expect(renderToStaticMarkup(<TutoIphone relecture onFin={() => {}} />)).toContain(">Fermer<");
    expect(
      renderToStaticMarkup(
        <CompteIphone onglets={null} onPanneau={() => {}} onPresentation={() => {}} onOuvrir={() => {}} onRecu={() => {}} />,
      ),
    ).toContain("Revoir la présentation");
  });

  it.each(["fr", "en"] as const)("trois écrans, sans commande ni synchronisation (%s)", (l) => {
    setLangue(l);
    expect(ETAPES).toHaveLength(3);
    const mots = ETAPES.map((e) => `${t(e.titre)} ${t(e.texte)}`).join(" ");
    expect(mots).not.toMatch(/command|imprim|synchro|order|print|sync|PDF|Mac/i);
    // Le bouton cité est celui de l'album.
    expect(mots).toContain(t("retouche.entrer"));
    expect(mots).toContain(t("retouche.annuler"));
  });
});
