import { describe, expect, it } from "vitest";
import { annulationTapee, champRendu, tientSonAnnulation } from "./annulation";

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

describe("à qui revient l'annulation", () => {
  const champ = (tagName: string, dataset: Record<string, string> = {}) => ({ tagName, dataset }) as unknown as HTMLElement;

  it("un champ garde la sienne, un bouton non", () => {
    for (const n of ["INPUT", "TEXTAREA", "SELECT"]) expect(tientSonAnnulation(champ(n))).toBe(true);
    expect(tientSonAnnulation(champ("BUTTON"))).toBe(false);
    expect(tientSonAnnulation(null)).toBe(false);
  });

  it("une case la laisse à l'album, sauf dans une fenêtre ouverte par-dessus", () => {
    for (const type of ["radio", "checkbox"]) {
      expect(tientSonAnnulation(Object.assign(champ("INPUT"), { type }))).toBe(false);
      expect(tientSonAnnulation(Object.assign(champ("INPUT"), { type, closest: () => ({}) }))).toBe(true);
    }
    expect(tientSonAnnulation(Object.assign(champ("INPUT"), { type: "search" }))).toBe(true);
  });

  it("le champ dont Entrée vient de faire une ville la rend à l'album", () => {
    expect(tientSonAnnulation(champ("INPUT", champRendu(true) as Record<string, string>))).toBe(false);
    expect(champRendu(false)).toEqual({});
  });
});
