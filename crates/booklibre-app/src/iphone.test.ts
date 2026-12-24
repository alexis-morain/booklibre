import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { setLangue } from "./i18n";
import {
  annulationRetenue,
  estIphone,
  faitsDeComposition,
  issueDeReprise,
  motifEnClair,
  nomCourt,
  noteDuTheme,
  phraseArrivage,
  relireChoix,
  retenirAnnulation,
  retenirChoix,
  type ChoixRetenu,
} from "./iphone";
import { buildStage } from "./progression";
import { memeAlbum } from "./recents";

const LIGNES = [
  "scan: 20 photos",
  "analyze: 10/20",
  "analyze: 20/20",
  "dedup: 2 doublons",
  "chapters: 3 chapitres",
];

beforeEach(() => setLangue("fr"));
afterEach(() => setLangue("en"));

describe("les écrans de l'iPhone", () => {
  it("ne se montrent qu'à un iPhone", () => {
    expect(estIphone("Mozilla/5.0 (iPhone; CPU iPhone OS 18_7 like Mac OS X)")).toBe(true);
    expect(estIphone("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7)")).toBe(false);
  });

  it("disent ce qui est arrivé, sans inventer de date ni de lieu", () => {
    expect(phraseArrivage({ photos: 89, periode: "juin 2019", lieux: 4 })).toBe(
      "89 photos de juin 2019, sur 4 lieux.",
    );
    expect(phraseArrivage({ photos: 1, periode: "août 2024", lieux: 1 })).toBe(
      "1 photo d’août 2024.",
    );
    expect(phraseArrivage({ photos: 5, periode: null, lieux: 0 })).toBe("5 photos.");
  });

  it("traduisent leur motif et laissent passer la phrase du système", () => {
    expect(motifEnClair("format-non-lu")).toBe("format que Booklibre ne lit pas");
    expect(motifEnClair("Connexion perdue.")).toBe("Connexion perdue.");
  });

  it("cochent les faits quand le moteur les dit", () => {
    expect(faitsDeComposition(LIGNES.slice(0, 4))).toEqual({ chapitres: null, tri: false });
    expect(faitsDeComposition(LIGNES)).toEqual({ chapitres: 3, tri: true });
  });

  it("gardent le nom d'un format ou d'un thème inconnu sans mentir", () => {
    expect(nomCourt("carre-21")).toBe("Carré 21");
    expect(nomCourt("autre")).toBe("autre");
    expect(noteDuTheme("autre")).toBeNull();
    expect(noteDuTheme(null)).not.toBeNull();
  });
});

describe("un choix de photos", () => {
  const boite = new Map<string, string>();
  const ou = {
    getItem: (k: string) => boite.get(k) ?? null,
    setItem: (k: string, v: string) => void boite.set(k, v),
    removeItem: (k: string) => void boite.delete(k),
  };

  it("survit à un rechargement de la page, avec son étape et ses réglages", () => {
    const livre = {
      etape: "composition",
      arrivage: { dossier: "/Photos/2019-06", photos: 20 },
      echecs: [{ nom: "a.heic", motif: "format-non-lu" }],
      format: "portrait-a4",
      theme: "vacances",
    } as ChoixRetenu;
    expect(relireChoix(ou)).toBeNull();
    const autres = [
      { etape: "copie", jeton: "1" },
      { etape: "recomposition", album: "/Albums/corse-1", titre: "Corse" },
    ] as ChoixRetenu[];
    for (const c of [livre, ...autres]) {
      retenirChoix(c, ou);
      expect(relireChoix(ou)).toEqual(c);
    }
    retenirChoix(null, ou);
    expect(relireChoix(ou)).toBeNull();
  });

  it("retient une annulation le temps de la composition, pas au-delà", () => {
    const c = { etape: "recomposition", album: "/Albums/corse-1", titre: "Corse" } as ChoixRetenu;
    expect(annulationRetenue(ou)).toBe(false);
    retenirChoix(c, ou);
    retenirAnnulation(ou);
    retenirChoix(c, ou);
    expect(annulationRetenue(ou)).toBe(true);
    retenirChoix(null, ou);
    expect(annulationRetenue(ou)).toBe(false);
  });

  it("dit un échec avant de rouvrir l'album d'avant, et jamais une annulation", () => {
    const issue = (echec: string | null, trouve: boolean, annulee: boolean) =>
      issueDeReprise({ echec, trouve, annulee });
    expect(issue(null, true, false)).toBe("reussie");
    expect(issue("disque plein", true, false)).toBe("echec");
    expect(issue("composition annulée", true, false)).toBe("annulee");
    expect(issue(null, false, true)).toBe("annulee");
    expect(issue(null, false, false)).toBe("introuvable");
  });

  it("illisible, se redemande", () => {
    for (const v of ["{", "{}", '{"etape":"livre"}', '{"etape":"copie"}', '{"etape":"recomposition"}']) {
      ou.setItem("iphone.choix", v);
      expect(relireChoix(ou)).toBeNull();
    }
  });
});

describe("un album récent", () => {
  it("se reconnaît sur iPhone quand le conteneur change d'adresse", () => {
    const [a, b] = ["/App/A1/Documents/Albums/juin-1", "/App/B2/Documents/Albums/juin-1"];
    expect(memeAlbum(a, b, true)).toBe(true);
    expect(memeAlbum(a, b, false)).toBe(false);
    expect(memeAlbum(a, "/App/B2/Documents/Albums/mai-1", true)).toBe(false);
  });
});

describe("la progression de la composition", () => {
  it("suit le compte des photos et ne recule jamais", () => {
    let avant = 0;
    for (let i = 0; i <= LIGNES.length; i += 1) {
      const { pct } = buildStage(LIGNES.slice(0, i));
      expect(pct).toBeGreaterThanOrEqual(avant);
      avant = pct;
    }
    expect(buildStage(LIGNES.slice(0, 2)).pct).toBeCloseTo(37.5);
  });
});
