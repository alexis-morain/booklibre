import { describe, expect, it } from "vitest";
import {
  arrondiDizaine,
  couvertureProposee,
  estimerLivre,
  formatsOfferts,
  longueursOffertes,
  pagesSaisies,
  planchesConseillees,
} from "./nouvelAlbum";

describe("les formats offerts", () => {
  const tous = [
    { name: "carre-21", w: 210, h: 210, about: "" },
    { name: "paysage-28x21", w: 280, h: 210, about: "" },
    { name: "carre-30", w: 300, h: 300, about: "" },
  ];

  it("ne gardent que les imprimables, dans l'ordre du moteur", () => {
    expect(formatsOfferts(tous, ["carre-30", "carre-21"]).map((f) => f.name)).toEqual([
      "carre-21",
      "carre-30",
    ]);
  });

  it("restent tous quand le moteur n'a pas encore répondu", () => {
    expect(formatsOfferts(tous, null)).toEqual(tous);
  });
});

describe("l'estimation du livre", () => {
  it("annonce ce que le Composer pose, pas ce qu'il vise", () => {
    expect(estimerLivre({ photos: 572, petit: false, planches: 48, parPlanche: 3.2 })).toEqual({
      photos: 80,
      planches: 48,
      pages: 96,
    });
  });

  it("s'arrête aux planches que le dossier remplit", () => {
    const e = estimerLivre({ photos: 100, petit: false, planches: 48, parPlanche: 3.2 });
    expect(e.planches).toBe(32);
    expect(e.pages).toBe(64);
    expect(e.photos).toBe(50);
  });

  it("prend tout un petit dossier, quelles que soient les planches demandées", () => {
    expect(estimerLivre({ photos: 13, petit: true, planches: 48, parPlanche: 3.2 })).toEqual({
      photos: 13,
      planches: 5,
      pages: 10,
    });
  });

  it("ne compte rien pour un dossier vide", () => {
    expect(estimerLivre({ photos: 0, petit: true, planches: 48, parPlanche: 3.2 })).toEqual({
      photos: 0,
      planches: 0,
      pages: 0,
    });
  });
});

describe("les longueurs offertes", () => {
  const de = (photos: number) => longueursOffertes(photos, 3.2).map((l) => [l.role, l.planches]);

  it("sont trois pour un gros dossier, la conseillée au milieu", () => {
    expect(de(500)).toEqual([["courte", 24], ["conseillee", 48], ["longue", 72]]);
  });

  it("perdent la longue, puis la courte, quand les photos ne suivent pas", () => {
    expect(de(160)).toEqual([["courte", 24], ["conseillee", 48]]);
    expect(de(45)).toEqual([["conseillee", 15]]);
  });

  it("gardent la conseillée quand le dossier n'a pas de compte", () => {
    expect(planchesConseillees(Infinity, 3.2)).toBe(48);
    expect(de(Infinity)).toHaveLength(3);
  });
});

describe("le nombre de pages tapé", () => {
  it("devient des planches, une page impaire comptant la planche entière", () => {
    expect(pagesSaisies("96")).toBe(48);
    expect(pagesSaisies("97")).toBe(49);
  });

  it("n'est rien tant que le moteur le refuserait", () => {
    for (const x of ["", "9", "15", "401", "24.5", "abc"]) expect(pagesSaisies(x), x).toBeNull();
  });
});

describe("l'arrondi à la dizaine", () => {
  it("arrondit au plus proche, sauf sous vingt où le chiffre exact parle mieux", () => {
    expect(arrondiDizaine(153)).toBe(150);
    expect(arrondiDizaine(155)).toBe(160);
    expect(arrondiDizaine(24)).toBe(20);
    expect(arrondiDizaine(13)).toBe(13);
    expect(arrondiDizaine(0)).toBe(0);
  });
});

describe("la couverture proposée", () => {
  const v = (src: string, w: number, h: number) => ({ src, w, h, url: `data:${src}` });

  it("prend la première miniature paysage ou carrée", () => {
    expect(couvertureProposee([v("a", 120, 160), v("b", 160, 120), v("c", 160, 160)])?.src).toBe(
      "b",
    );
  });

  it("se rabat sur la première quand toutes sont en portrait", () => {
    expect(couvertureProposee([v("a", 120, 160), v("b", 90, 160)])?.src).toBe("a");
  });

  it("ne propose rien sans miniature", () => {
    expect(couvertureProposee([])).toBeNull();
  });
});
