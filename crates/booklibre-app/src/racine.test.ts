// L'état du dossier de photos d'un album ouvert, tel que l'écran le dit.
// Trois états et pas deux : sous le bac à sable du Mac App Store, un dossier
// présent mais fermé à l'app (« à revoir ») n'appelle pas la même phrase
// qu'un dossier disparu, et c'est lui qui a un bouton.

import { afterEach, describe, expect, it } from "vitest";
import { etatRacine, refusRevoir } from "./racine";
import { setLangue, t } from "./i18n";

const ouvert = (root_present: boolean, dossier_a_revoir: boolean, manquantes = 0) => ({
  root_present,
  dossier_a_revoir,
  manquantes,
});

afterEach(() => setLangue("en"));

describe("l'état du dossier de photos", () => {
  it("est présent quand tout se lit", () => {
    expect(etatRacine(ouvert(true, false))).toBe("present");
  });

  it("est introuvable quand le dossier a disparu", () => {
    expect(etatRacine(ouvert(false, false))).toBe("introuvable");
  });

  it("est incomplet quand le dossier est là mais des photos y manquent", () => {
    expect(etatRacine(ouvert(true, false, 2))).toBe("incomplet");
    expect(etatRacine(ouvert(false, false, 2))).toBe("introuvable");
  });

  it("est à revoir quand le bac à sable le ferme, qu'il existe ou non", () => {
    expect(etatRacine(ouvert(true, true))).toBe("a-revoir");
    expect(etatRacine(ouvert(false, true))).toBe("a-revoir");
  });

  it("dit pourquoi un dossier rechoisi est refusé, dans la langue de l'interface", () => {
    setLangue("fr");
    expect(refusRevoir("refus-revoir:manquantes:2:3")).toBe(
      "Ce dossier ne porte pas les photos de l’album : 2 sur 3 manquent.",
    );
    setLangue("en");
    expect(refusRevoir("refus-revoir:manquantes:2:3")).toContain("2 of 3");
    // Le nom seul ne refuse plus rien : le dossier se juge par empreinte.
    expect(refusRevoir("refus-revoir:autre-nom:corse-2013")).toBeNull();
    // Tout le reste garde la phrase générique.
    expect(refusRevoir("marque-page refusé par le système")).toBeNull();
  });

  it("le dit dans les deux langues, avec un bouton qui nomme le geste", () => {
    setLangue("fr");
    expect(t("racine.incomplet", { n: 2 })).toContain("2");
    expect(t("racine.introuvable", { dossier: "/x" })).toContain("Retrouver");
    expect(t("racine.a.revoir")).toContain("Booklibre a besoin de revoir le dossier de photos");
    expect(t("racine.a.revoir.bouton")).not.toBe("");
    setLangue("en");
    expect(t("racine.incomplet", { n: 2 })).toContain("2");
    expect(t("racine.a.revoir")).toContain("photo folder");
    expect(t("racine.a.revoir.bouton")).not.toBe("");
  });
});
