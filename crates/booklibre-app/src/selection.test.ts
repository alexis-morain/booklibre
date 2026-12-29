// Ce qui reste choisi après Annuler, Rétablir ou un geste de l'IA.

import { describe, expect, it } from "vitest";
import type { Album, Objet, Spread } from "./album";
import { caseSuivie, objetSuivi } from "./selection";

const p = (...noms: string[]): Spread => ({
  template: "duo",
  slots: noms.map((n) => ({ src: `${n}.jpg`, focal: [0.5, 0.5] as [number, number] })),
});
const livre = (...spreads: Spread[]) => ({ spreads }) as Pick<Album, "spreads">;
const texte = (mot: string): Objet => ({ type: "texte", texte: mot, x: 0, y: 0, w: 50, h: 10, taille_pt: 12 });

describe("la photo choisie", () => {
  it("le reste quand seul son réglage change", () => {
    const avant = livre(p("a", "b"));
    const apres = livre({ ...p("a", "b"), slots: p("a", "b").slots.map((s) => ({ ...s, zoom: 2 })) });
    expect(caseSuivie(avant, apres, 0, 1)).toBe(1);
  });

  it("est suivie quand elle change de case, et la case garde le choix quand sa photo est remplacée", () => {
    expect(caseSuivie(livre(p("a", "b")), livre(p("b", "a")), 0, 1)).toBe(0);
    expect(caseSuivie(livre(p("a", "b")), livre(p("a", "c")), 0, 1)).toBe(1);
  });

  it("tombe quand la photo quitte la planche", () => {
    expect(caseSuivie(livre(p("a", "b")), livre(p("a")), 0, 1)).toBeNull();
    expect(caseSuivie(livre(p("a", "b")), livre(p("a", "c", "d")), 0, 1)).toBeNull();
  });

  it("tombe quand une autre planche prend la place de la sienne", () => {
    const [un, deux] = [p("a", "b"), p("c", "d")];
    expect(caseSuivie(livre(un, deux), livre(deux, un), 0, 1)).toBeNull();
    expect(caseSuivie(livre(un, deux), livre(deux), 0, 1)).toBeNull();
    expect(caseSuivie(livre(un), livre(), 0, 1)).toBeNull();
  });

  it("tombe quand la photo est ailleurs dans le livre : une autre planche a pris l'indice", () => {
    // Une ouverture « Kyoto » insérée devant Kyoto a pris x à la planche suivante.
    expect(caseSuivie(livre(p("x"), p("y")), livre(p("y"), p("x")), 0, 0)).toBeNull();
    // Deux photos échangées d'une planche à l'autre.
    expect(caseSuivie(livre(p("a", "b"), p("c", "d")), livre(p("a", "c"), p("b", "d")), 0, 1)).toBeNull();
  });

  it("rien de choisi reste rien", () => {
    expect(caseSuivie(livre(p("a")), livre(p("a")), 0, null)).toBeNull();
  });
});

describe("le bloc choisi", () => {
  const avec = (...objets: Objet[]) => livre({ ...p("a"), objets });

  it("le reste quand il change", () => {
    expect(objetSuivi(avec(texte("a"), texte("b")), avec(texte("a"), texte("c")), 0, 1)).toBe(1);
  });

  it("est suivi quand un autre bloc part ou revient devant lui", () => {
    const b = texte("b");
    expect(objetSuivi(avec(texte("a"), b), avec({ ...b }), 0, 1)).toBe(0);
    expect(objetSuivi(avec(b), avec(texte("a"), { ...b }), 0, 0)).toBe(1);
  });

  it("change de rang avec lui", () => {
    const [a, b] = [texte("a"), texte("b")];
    expect(objetSuivi(avec(a, b), avec(b, a), 0, 1)).toBe(0);
  });

  it("ne passe pas au bloc d'une autre planche venue au même rang", () => {
    const [ouverture, kyoto] = [{ ...p("x"), objets: [texte("Kyoto")] }, { ...p("y"), objets: [texte("Le soir")] }];
    expect(objetSuivi(livre(ouverture, p("y")), livre(kyoto, p("x")), 0, 0)).toBeNull();
  });

  it("tombe quand il disparaît", () => {
    expect(objetSuivi(avec(texte("a"), texte("b")), avec(texte("a")), 0, 1)).toBeNull();
    expect(objetSuivi(avec(texte("a")), livre(p("a")), 0, 0)).toBeNull();
  });
});
