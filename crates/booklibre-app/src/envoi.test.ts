// L'écran Envoi, sans DOM : quel imprimeur il nomme, quelles portes il ouvre,
// et ce que chaque défaut du contrôle demande. Vitest tourne sans
// `navigator`, langue anglaise par défaut : chaque cas pose la sienne.

import { afterEach, describe, expect, it } from "vitest";
import type { Album } from "./album";
import type { Defaut, FormatPreset, Printer } from "./bridge";
import { FR, EN, setLangue } from "./i18n";
import codes from "./moteur.codes.json";
import {
  DESTINATIONS,
  PROFIL_ENVOI,
  PROFIL_LIBRE,
  actionsDefaut,
  destinationDe,
  formatEnCm,
  imprimeurAffiche,
  porteEffective,
  porteOuverte,
  portesOffertes,
  libelleDestination,
  ouvertureDuFeuilletage,
  exportSeul,
  phraseSimple,
  ppiDe,
  aVousDeVoir,
  groupesDefauts,
  grouperParPhrase,
  pagesEnClair,
  libelleAcquittement,
  verdictPret,
  boutonEnvoi,
} from "./envoi";
import type { PageSousSeuil } from "./bridge";

afterEach(() => setLangue("en"));

const profil = (id: string, nom: string, fichiers: "un" | "deux"): Printer => ({
  id,
  nom,
  pdf_x: "x4",
  espace: "rgb",
  bleed_mm: { haut: 3, bas: 3, exterieur: 3 },
  safe_mm: 7,
  fichiers,
  pages_simples: true,
  dos: { mode: "fourni" },
  pages_min: 24,
  pages_max: 800,
  pas_pagination: 2,
  min_ppi: 250,
  certitude: "confirme",
  reserves: [],
  formats: id === "peecho" ? ["carre-21", "portrait-a4", "paysage-a4"] : [],
});

/** Les quatre profils du moteur, dans son ordre. */
const PROFILS: Printer[] = [
  profil("peecho", "Peecho", "un"),
  profil("prodigi", "Prodigi", "un"),
  profil("lulu", "Lulu", "deux"),
  profil("generique", "Imprimeur local (PDF sans contrainte)", "un"),
];

describe("imprimeurAffiche", () => {
  it("ne nomme que Peecho, ou le PDF sans contrainte quand on l'a choisi", () => {
    expect(PROFIL_ENVOI).toBe("peecho");
    expect(PROFIL_LIBRE).toBe("generique");
    expect(imprimeurAffiche(PROFILS, "peecho")?.id).toBe("peecho");
    expect(imprimeurAffiche(PROFILS, "generique")?.id).toBe("generique");
  });

  it("ne montre jamais Prodigi ni Lulu, qui restent au moteur et à la CLI", () => {
    // Un profil hérité d'ailleurs retombe sur l'imprimeur de l'écran.
    expect(imprimeurAffiche(PROFILS, "prodigi")?.id).toBe("peecho");
    expect(imprimeurAffiche(PROFILS, "lulu")?.id).toBe("peecho");
  });

  it("attend la liste plutôt que d'inventer un imprimeur", () => {
    expect(imprimeurAffiche(null, "peecho")).toBeNull();
  });
});

describe("les formats que Peecho ne fait pas", () => {
  const formats = [
    { name: "carre-21", w: 210, h: 210 },
    { name: "carre-30", w: 300, h: 300 },
  ] as FormatPreset[];

  it("sortent en PDF sans contrainte, comme une taille libre", () => {
    expect(exportSeul(PROFILS, formats, { w: 210, h: 210 })).toBe(false);
    expect(exportSeul(PROFILS, formats, { w: 300, h: 300 })).toBe(true);
    expect(exportSeul(PROFILS, formats, { w: 240, h: 180 })).toBe(true);
  });

  it("ne se décident pas avant que le moteur ait répondu", () => {
    expect(exportSeul(null, formats, { w: 300, h: 300 })).toBe(false);
    expect(exportSeul(PROFILS, [], { w: 300, h: 300 })).toBe(false);
  });
});

describe("les deux portes", () => {
  it("n'offrent que le PDF sans relais compilé, ou tant que le relais n'a pas répondu", () => {
    expect(portesOffertes(null)).toEqual(["pdf"]);
    expect(portesOffertes({ etat: "absent" })).toEqual(["pdf"]);
  });

  it("offrent les deux dès qu'un relais est compilé, même en panne", () => {
    expect(portesOffertes({ etat: "joignable", livres: [] })).toEqual(["pdf", "booklibre"]);
    expect(portesOffertes({ etat: "injoignable" })).toEqual(["pdf", "booklibre"]);
  });

  it("ouvrent sur Booklibre quand le relais répond, sur le PDF sinon, et gardent le choix fait", () => {
    const joignable = { etat: "joignable" as const, livres: [] };
    expect(porteEffective(null, joignable)).toBe("booklibre");
    expect(porteEffective(null, { etat: "injoignable" })).toBe("pdf");
    expect(porteEffective("pdf", joignable)).toBe("pdf");
    expect(porteEffective("booklibre", { etat: "injoignable" })).toBe("booklibre");
    // Une porte qui n'existe plus ne reste pas choisie.
    expect(porteEffective("booklibre", { etat: "absent" })).toBe("pdf");
    expect(porteEffective("booklibre", null)).toBe("pdf");
  });
});

describe("porteOuverte", () => {
  it("reste au PDF sous le profil sans contrainte, tant qu'on n'a pas choisi l'autre porte", () => {
    const joignable = { etat: "joignable" as const, livres: [] };
    expect(porteOuverte(null, joignable, PROFIL_LIBRE)).toBe("pdf");
    expect(porteOuverte("booklibre", joignable, PROFIL_LIBRE)).toBe("booklibre");
    expect(porteOuverte(null, joignable, PROFIL_ENVOI)).toBe("booklibre");
  });
});

describe("le livre en clair", () => {
  it("dit le format en centimètres, à la virgule de la langue", () => {
    setLangue("fr");
    expect(formatEnCm([210, 210])).toBe("21 × 21 cm");
    expect(formatEnCm([203.2, 254])).toBe("20,3 × 25,4 cm");
    setLangue("en");
    expect(formatEnCm([203.2, 254])).toBe("20.3 × 25.4 cm");
    expect(formatEnCm([297, 210])).toBe("29.7 × 21 cm");
  });
});

describe("actionsDefaut", () => {
  // Planche 10, case 1 : IMG_2217, la photo que le prévol nomme.
  const album = {
    spreads: Array.from({ length: 12 }, (_, i) => ({
      template: "g",
      slots:
        i === 9
          ? [
              { src: "IMG_2216.jpg", focal: [0.5, 0.5] },
              { src: "IMG_2217.jpg", focal: [0.5, 0.5] },
            ]
          : [],
    })),
  } as unknown as Album;
  const resolution: Defaut = {
    regle: "resolution",
    bloquant: true,
    planche: 10,
    case: 1,
    src: "IMG_2217.jpg",
    cause: "IMG_2217.jpg imprimerait à 130 ppi dans cette case, Peecho exige 250",
    remede: "mettez-la dans une case plus petite, remplacez-la, ou retirez-la",
  };

  it("voir, remplacer et retirer quand la réserve a des photos", () => {
    expect(actionsDefaut(resolution, album, false)).toEqual(["voir", "remplacer", "retirer"]);
  });

  it("retirer reste quand la réserve est vide", () => {
    expect(actionsDefaut(resolution, album, true)).toEqual(["voir", "retirer"]);
  });

  it("n'invente rien pour un défaut sans case", () => {
    const { case: _, ...sansCase } = resolution;
    expect(actionsDefaut(sansCase, album, false)).toEqual([]);
  });

  it("ne donne aucune action neuve à une autre règle", () => {
    const pli: Defaut = { ...resolution, regle: "objet_pli" };
    expect(actionsDefaut(pli, album, false)).toEqual([]);
  });

  it("se tait quand la case ne porte plus la photo du rapport", () => {
    // Le rapport lit le disque : après une édition non enregistrée, la case
    // 1 peut porter une autre photo, et retirer viserait la mauvaise.
    expect(actionsDefaut({ ...resolution, case: 0 }, album, false)).toEqual([]);
  });
});

describe("ppiDe", () => {
  it("lit la résolution dans la cause du moteur", () => {
    const d = {
      regle: "resolution",
      bloquant: true,
      cause: "IMG_2217.jpg imprimerait à 130 ppi dans cette case, Peecho exige 250",
      remede: "",
    };
    expect(ppiDe(d)).toBe(130);
    expect(ppiDe({ ...d, cause: "autre chose" })).toBeNull();
  });
});

const defaut = (regle: string, extra: Partial<Defaut> = {}): Defaut => ({
  regle,
  bloquant: true,
  cause: "la cause du moteur",
  remede: "le remède du moteur",
  ...extra,
});

describe("une destination par règle", () => {
  it("chaque règle du moteur mène quelque part, et la table n'en invente aucune", () => {
    expect(Object.keys(DESTINATIONS).sort()).toEqual([...codes.regles].sort());
  });

  it("une planche mène à la planche, la couverture à la couverture", () => {
    expect(destinationDe(defaut("resolution", { planche: 4, case: 1 }))).toBe("planche");
    expect(destinationDe(defaut("objet_pli", { planche: 2 }))).toBe("planche");
    for (const r of ["couverture_resolution", "couverture_vide", "dos", "dos_nu"]) {
      expect(destinationDe(defaut(r)), r).toBe("couverture");
    }
  });

  it("le format et la pagination mènent au panneau Format", () => {
    expect(destinationDe(defaut("format_sans_produit"))).toBe("format");
    expect(destinationDe(defaut("pagination"))).toBe("format");
  });

  it("une page à décocher se décoche ici, plus bas dans Envoi", () => {
    const d = defaut("pagination", {
      phrase: { cause: "pagination.bornes", remede: "pagination.decocher_colophon" },
    });
    expect(destinationDe(d)).toBe("ici");
  });

  it("les fichiers se refont en préparant à nouveau", () => {
    for (const r of ["fichier_couverture", "fichier_interieur", "fichier_profil", "fichier_perime", "conformite", "espace"]) {
      expect(destinationDe(defaut(r)), r).toBe("preparer");
    }
  });

  it("une règle d'un moteur plus récent n'a pas de destination inventée", () => {
    expect(destinationDe(defaut("regle_future"))).toBeNull();
  });

  it("une ligne sans planche se nomme par sa destination, plus jamais « L'album »", () => {
    setLangue("fr");
    expect(libelleDestination(defaut("couverture_resolution"))).toBe("Couverture");
    expect(libelleDestination(defaut("format_sans_produit"))).toBe("Recomposer");
    expect(libelleDestination(defaut("fichier_couverture"))).toBe("Fichiers");
    expect(libelleDestination(defaut("resolution", { planche: 4 }))).toBe("Planche 4");
    // Une règle de planche nomme toujours la sienne.
    for (const r of codes.regles) {
      const d = defaut(r, DESTINATIONS[r] === "planche" ? { planche: 1 } : {});
      expect(libelleDestination(d), r).not.toBe("L’album");
    }
    setLangue("en");
    expect(libelleDestination(defaut("couverture_resolution"))).toBe("Cover");
  });
});

describe("la phrase simple", () => {
  it("chaque règle a la sienne, en français et en anglais, sans trou à remplir", () => {
    for (const r of codes.regles) {
      const cle = `envoi.simple.${r}`;
      expect(FR, cle).toHaveProperty([cle]);
      expect(EN, cle).toHaveProperty([cle]);
      expect((FR as Record<string, string>)[cle]).not.toMatch(/\{/);
    }
  });

  it("dit le geste, et laisse les ppi, les millimètres et les fichiers aux détails", () => {
    setLangue("fr");
    const d = defaut("couverture_resolution", {
      src: "IMG_1148.heic",
      cause: "IMG_1148.heic imprimerait à 221 ppi sur la couverture de 329 × 348 mm, Peecho exige 250",
    });
    expect(phraseSimple(d)).toBe(
      "Cette photo est trop petite pour la couverture : elle risque d’imprimer floue. Choisissez-en une autre, ou gardez-la.",
    );
    for (const r of codes.regles) {
      const p = phraseSimple(defaut(r))!;
      expect(p, r).not.toMatch(/\d|ppi|mm\b|\.pdf|--/);
    }
    setLangue("en");
    expect(phraseSimple(d)).toBe("This photo is too small for the cover: it may print blurry. Choose another one, or keep it.");
  });

  it("une page décochable se dit pour ce qu'elle est", () => {
    setLangue("fr");
    const d = defaut("pagination", {
      phrase: { cause: "pagination.bornes", remede: "pagination.decocher_colophon" },
    });
    expect(phraseSimple(d)).toContain("colophon");
  });

  it("une règle inconnue n'a pas de phrase simple : l'écran garde celle du moteur", () => {
    expect(phraseSimple(defaut("regle_future"))).toBeNull();
  });
});

describe("Feuilleter", () => {
  it("ouvre sur la couverture quand son aperçu existe, sur la première planche sinon", () => {
    expect(ouvertureDuFeuilletage(true)).toBe("couverture");
    expect(ouvertureDuFeuilletage(false)).toBe("premiere");
  });
});

// 1.1-c : la résolution ne refuse plus, elle est à vous de voir.
describe("à vous de voir", () => {
  const d = (regle: string, bloquant: boolean): Defaut =>
    ({ regle, bloquant, cause: "", remede: "" }) as Defaut;

  it("ne couvre que la résolution, celle des pages et celle de la couverture", () => {
    expect([...codes.a_vous_de_voir].sort()).toEqual(["couverture_resolution", "resolution"]);
    expect(aVousDeVoir(d("resolution", false))).toBe(true);
    expect(aVousDeVoir(d("couverture_resolution", false))).toBe(true);
    expect(aVousDeVoir(d("zone_sure", false))).toBe(false);
    expect(aVousDeVoir(d("pagination", true))).toBe(false);
  });

  it("range les défauts en trois groupes : refusés, à vous de voir, avertissements", () => {
    const g = groupesDefauts([
      d("zone_sure", false),
      d("resolution", false),
      d("pagination", true),
      d("couverture_resolution", false),
    ]);
    expect(g.refuses.map((x) => x.regle)).toEqual(["pagination"]);
    expect(g.aVoir.map((x) => x.regle)).toEqual(["resolution", "couverture_resolution"]);
    expect(g.avertissements.map((x) => x.regle)).toEqual(["zone_sure"]);
  });

  it("réunit les avertissements qui disent la même chose de plusieurs planches", () => {
    const sur = (regle: string, planche: number | undefined, remede: string): Defaut => ({
      regle,
      bloquant: false,
      planche,
      cause: "",
      remede: "",
      phrase: { cause: regle, remede, valeurs: {} },
    });
    const g = grouperParPhrase([
      sur("zone_sure", 4, "zone_sure.gabarit"),
      sur("legende_reduite", 5, "legende_reduite.raccourcir"),
      sur("zone_sure", 7, "zone_sure.gabarit"),
      // Même règle, autre geste : sa ligne à elle.
      sur("zone_sure", 8, "zone_sure.retirer"),
      sur("zone_sure", 9, "zone_sure.gabarit"),
      // Sans planche, ou inconnue de la fenêtre : jamais réunies.
      sur("dos_nu", undefined, "dos_nu.x"),
      sur("dos_nu", undefined, "dos_nu.x"),
      sur("regle_future", 1, "r"),
      sur("regle_future", 2, "r"),
    ]);
    expect(g.map((l) => l.map((d) => d.planche))).toEqual([
      [4, 7, 9], [5], [8], [undefined], [undefined], [1], [2],
    ]);
  });

  it("ne réunit ni deux défauts d'une seule planche, ni deux remèdes écrits différents", () => {
    const sur = (planche: number, remede: string, phrase?: string): Defaut => ({
      regle: "legende_reduite",
      bloquant: false,
      planche,
      cause: "",
      remede,
      phrase: phrase ? { cause: "legende_reduite", remede: phrase, valeurs: {} } : undefined,
    });
    const r = "legende_reduite.raccourcir";
    expect(grouperParPhrase([sur(5, "a", r), sur(5, "a", r)]).map((l) => l.length)).toEqual([1, 1]);
    expect(grouperParPhrase([sur(5, "a", r), sur(5, "a", r), sur(6, "a", r)]).map((l) => l.length)).toEqual([3]);
    // Un moteur d'avant le champ `phrase` : le remède écrit fait foi.
    expect(grouperParPhrase([sur(4, "a"), sur(7, "b"), sur(9, "a")]).map((l) => l.map((d) => d.planche))).toEqual([[4, 9], [7]]);
  });

  const p = (fichier: "interieur" | "couverture", page: number): PageSousSeuil => ({ fichier, page, ppi: 180 });

  it("nomme les pages en clair, en français et en anglais", () => {
    setLangue("fr");
    expect(pagesEnClair([p("interieur", 5)])).toBe("la page 5");
    expect(pagesEnClair([p("interieur", 5), p("interieur", 13)])).toBe("les pages 5 et 13");
    expect(pagesEnClair([p("interieur", 5), p("interieur", 13), p("interieur", 21)])).toBe("les pages 5, 13 et 21");
    expect(pagesEnClair([p("couverture", 1)])).toBe("la couverture");
    expect(pagesEnClair([p("interieur", 5), p("couverture", 1)])).toBe("la couverture et la page 5");
    setLangue("en");
    expect(pagesEnClair([p("interieur", 5)])).toBe("page 5");
    expect(pagesEnClair([p("interieur", 5), p("interieur", 13), p("interieur", 21)])).toBe("pages 5, 13 and 21");
    expect(pagesEnClair([p("interieur", 5), p("couverture", 1)])).toBe("the cover and page 5");
  });

  it("écrit la case au singulier et au pluriel", () => {
    setLangue("fr");
    expect(libelleAcquittement([p("interieur", 5)])).toBe(
      "Je sais que la page 5 risque d’imprimer floue (sous 250 ppi), et j’accepte que sa netteté s’écarte de celle d’un livre photo.",
    );
    expect(libelleAcquittement([p("interieur", 5), p("couverture", 1)])).toBe(
      "Je sais que la couverture et la page 5 risquent d’imprimer floues (sous 250 ppi), et j’accepte que leur netteté s’écarte de celle d’un livre photo.",
    );
    setLangue("en");
    expect(libelleAcquittement([p("interieur", 5), p("interieur", 7)])).toBe(
      "I know pages 5 and 7 may print blurry (under 250 ppi), and I accept that their sharpness falls short of a photo book’s.",
    );
  });

  it("dit prêt, avec le compte des photos à vous de voir", () => {
    setLangue("fr");
    expect(verdictPret(0)).toBe("Votre livre est prêt.");
    expect(verdictPret(1)).toBe("Votre livre est prêt. Une photo est à vous de voir.");
    expect(verdictPret(3)).toBe("Votre livre est prêt. 3 photos sont à vous de voir.");
  });

  it("ne grise le bouton que sur un refus, et confirme des pages sous le plancher", () => {
    const pages = [p("interieur", 5)];
    expect(boutonEnvoi(true, [])).toEqual({ actif: true, confirmer: false });
    expect(boutonEnvoi(true, pages)).toEqual({ actif: true, confirmer: true });
    expect(boutonEnvoi(false, pages)).toEqual({ actif: false, confirmer: false });
  });
});
