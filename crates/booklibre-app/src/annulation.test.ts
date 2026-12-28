import { describe, expect, it } from "vitest";
import { annulationTapee } from "./annulation";

const touche = (key: string, m: Partial<Record<"metaKey" | "ctrlKey" | "shiftKey" | "altKey", boolean>> = {}) => ({
  key,
  metaKey: false,
  ctrlKey: false,
  shiftKey: false,
  altKey: false,
  ...m,
});

describe("l'annulation au clavier", () => {
  it("⌘Z et Ctrl+Z annulent, avec Maj ils rétablissent", () => {
    for (const m of [{ metaKey: true }, { ctrlKey: true }]) {
      expect(annulationTapee(touche("z", m))).toBe("annuler");
      // Avec Maj, le navigateur rend une majuscule.
      expect(annulationTapee(touche("Z", { ...m, shiftKey: true }))).toBe("retablir");
    }
  });

  it("rien d'autre n'annule", () => {
    expect(annulationTapee(touche("z"))).toBeNull();
    expect(annulationTapee(touche("z", { metaKey: true, altKey: true }))).toBeNull();
    expect(annulationTapee(touche("s", { metaKey: true }))).toBeNull();
  });
});
