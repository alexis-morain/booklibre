// L'écran Envoi rendu, sans navigateur : ce qu'une personne qui fait un
// album lit sans ouvrir un repli (A2). Les mots de l'imprimeur restent sous
// « Pour les imprimeurs » ; sans relais compilé, rien n'annonce la commande.

import { renderToStaticMarkup } from "react-dom/server";
import { afterEach, describe, expect, it } from "vitest";
import type { Album, Spread } from "./album";
import type { Defaut, Printer, PrevolReport } from "./bridge";
import type { CommandeVue, LivreOuvert, Relais } from "./commande";
import { CarteCommande } from "./CommandeView";
import { EnvoiPage, EnvoiPageProps } from "./EnvoiView";
import { Porte } from "./envoi";
import { Lang, setLangue } from "./i18n";
import type { Panneau } from "./apercu";
import type { ApercuControle } from "./useApercu";

afterEach(() => setLangue("en"));

const album = {
  version: 3,
  title: "Corse",
  trim_mm: { w: 210, h: 210 },
  bleed_mm: 3,
  spreads: [{ template: "solo", slots: [] } as unknown as Spread],
  cover: { title: "Corse" },
  colophon: { photos: 1 },
} as unknown as Album;

const base = {
  pdf_x: "x4",
  espace: "rgb",
  bleed_mm: { haut: 0, bas: 0, exterieur: 0 },
  safe_mm: 10,
  pages_simples: true,
  dos: { mode: "fourni" },
  pages_min: 24,
  pages_max: 300,
  pas_pagination: 2,
  min_ppi: 250,
  certitude: "provisoire",
} as const;

const PRINTERS: Printer[] = [
  {
    ...base,
    id: "peecho",
    nom: "Peecho",
    fichiers: "un",
    reserves: ["leur zone sûre est une recommandation à fourchette, avant commande"],
    formats: ["carre-21", "portrait-a4", "paysage-a4"],
  },
  { ...base, id: "generique", nom: "Imprimeur local", fichiers: "un", reserves: [], formats: [] },
];

// Un verdict vert, et l'avertissement qu'un album légendé porte toujours.
const zoneSure: Defaut = {
  regle: "zone_sure",
  bloquant: false,
  planche: 3,
  cause: "la légende tombe à 7,0 mm de la coupe, sous la zone sûre de 10,0 mm",
  remede: "rentrez-la",
  phrase: { cause: "zone_sure.legende", remede: "zone_sure.rentrer", valeurs: { mm: "7,0" } },
};

const REPORT: PrevolReport = {
  album: "Corse",
  profil: "peecho",
  ok: true,
  bloquants: 0,
  avertissements: 1,
  fiche: {
    imprimeur: "Peecho",
    format_page_mm: [210, 210],
    planches: 48,
    pages_interieur: 96,
    pages_fichier: 98,
    fond_perdu_mm: { haut: 0, bas: 0, exterieur: 0 },
    zone_sure_mm: 10,
    feuille_couverture_mm: [210, 210],
    espace: "rgb",
    output_intent: "sRGB IEC61966-2.1",
    conformite: "x4",
    fichiers: "un",
    dos_mm: 12.48,
    grammage_g_m2: 150,
    resolution_cible_dpi: 300,
  },
  reserves: ["leur zone sûre est une recommandation à fourchette"],
  notes: ["le PDF se déclare PDF/X-4 en RVB, intention de sortie sRGB"],
  defauts: [zoneSure],
};

const LIVRES: LivreOuvert[] = [
  { format: "carre-21", finition: "rigide", pages: { min: 24, max: 300 }, pays: ["FR"] },
];
const FRANCE: Relais = { etat: "joignable", livres: LIVRES };

const rendu = (lang: Lang, relais: Relais | null, porte: Porte | null, profil = "peecho", extra: Partial<EnvoiPageProps> = {}) => {
  setLangue(lang);
  const props: EnvoiPageProps = {
    album,
    printers: PRINTERS,
    profil,
    onProfil: () => {},
    onJump: () => {},
    onCouverture: () => {},
    onFormat: () => {},
    onVoir: () => {},
    onRemplacer: () => {},
    onRetirer: () => {},
    reserveVide: false,
    onExport: () => {},
    exportSeul: false,
    exporting: false,
    exporte: false,
    dirty: false,
    colophonPossible: true,
    colophonActif: true,
    onColophon: () => {},
    gardeActif: true,
    onGarde: () => {},
    policeManquante: false,
    absents: [],
    onFeuilleter: () => {},
    onFond: () => {},
    progresExport: null,
    report: REPORT,
    running: false,
    error: null,
    relais,
    sonde: false,
    sonder: () => {},
    porte,
    onPorte: () => {},
    onPreparerLivre: async () => null,
    format: "carre-21",
    livres: relais?.etat === "joignable" ? LIVRES : [],
    finition: relais?.etat === "joignable" ? "rigide" : null,
    onFinition: () => {},
    ...extra,
  };
  return renderToStaticMarkup(<EnvoiPage {...props} />);
};

/** Le texte qu'on lit sans rien ouvrir : les replis retirés, puis les balises
 *  (les attributs avec elles : un `title` ne se lit qu'au survol). */
const visible = (html: string) =>
  html
    .replace(/<details[\s\S]*?<\/details>/g, " ")
    .replace(/<[^>]+>/g, " ")
    .replace(/&#x27;|&#39;/g, "'")
    .replace(/&amp;/g, "&")
    .replace(/\s+/g, " ");

/** Le bouton de la porte ouverte ; vide quand il n'y en a pas. */
const bouton = (html: string) => html.match(/<button class="envoi-exporter"[^>]*>/)?.[0] ?? "";

const LISTE_NOIRE: Record<Lang, RegExp[]> = {
  fr: [/fond perdu/i, /zone s[ûu]re/i, /PDF\/X/i, /sRGB/i, /\bRVB\b/, /CMJN/, /\bppi\b/i, /\bdpi\b/i, /output intent/i, /imposition/i, /pr[ée]vol/i, /profil/i],
  en: [/bleed/i, /safe (zone|area)/i, /PDF\/X/i, /sRGB/i, /\bRGB\b/, /CMYK/, /\bppi\b/i, /\bdpi\b/i, /output intent/i, /imposition/i, /preflight/i, /profile/i],
};

describe("Envoi, pour quelqu'un qui fait un album", () => {
  for (const lang of ["fr", "en"] as const) {
    for (const porte of ["booklibre", "pdf"] as const) {
      it(`ne montre aucun mot d'imprimeur hors d'un repli (${lang}, porte ${porte})`, () => {
        const html = rendu(lang, FRANCE, porte);
        const texte = visible(html);
        for (const mot of LISTE_NOIRE[lang]) expect(texte, String(mot)).not.toMatch(mot);
      });
    }

    it(`garde la fiche sous « Pour les imprimeurs », fermé, et sous la porte PDF seulement (${lang})`, () => {
      const pdf = rendu(lang, FRANCE, "pdf");
      expect(pdf).toMatch(/<details class="envoi-imprimeurs"><summary>/);
      expect(pdf).toMatch(lang === "fr" ? /extérieur 0,0 mm/ : /outer 0,0 mm/);
      expect(rendu(lang, FRANCE, "booklibre")).not.toContain("envoi-imprimeurs");
    });
  }

  it("dit le verdict vert en une ligne, et le livre en trois", () => {
    const texte = visible(rendu("fr", FRANCE, "booklibre"));
    expect(texte).toContain("Votre livre est prêt.");
    expect(texte).toContain("21 × 21 cm");
    expect(texte).toContain("96 pages");
    expect(texte).toContain("Couverture rigide");
    expect(texte).toContain("Feuilleter");
  });

  it("offre deux portes, une seule choisie, et dit qui vend et livre", () => {
    const html = rendu("fr", FRANCE, "booklibre");
    expect(html).toContain('role="radiogroup"');
    expect(html.match(/role="radio"/g)).toHaveLength(2);
    expect(html.match(/aria-checked="true"/g)).toHaveLength(1);
    const texte = visible(html);
    expect(texte).toContain("Télécharger le PDF");
    expect(texte).toContain("Faire imprimer et livrer");
    expect(texte).toContain("Vendu et livré par Peecho, partenaire de Booklibre.");
    expect(bouton(html)).not.toContain("disabled");
  });

  it("dit la commande indisponible quand le relais ne répond pas, le PDF à côté", () => {
    for (const lang of ["fr", "en"] as const) {
      const html = rendu(lang, { etat: "injoignable" }, "booklibre");
      const texte = visible(html);
      expect(texte).toContain(lang === "fr" ? "La commande est indisponible pour le moment." : "Ordering is unavailable for now.");
      expect(texte).toContain(lang === "fr" ? "Réessayer" : "Try again");
      expect(texte).toContain(lang === "fr" ? "Télécharger le PDF" : "Download the PDF");
      expect(bouton(html)).toBe("");
    }
  });

  it("un format que personne n'ouvre le dit, et mène au format et au PDF", () => {
    const html = rendu("fr", FRANCE, "booklibre", "peecho", { format: "carre-30", livres: [], finition: null });
    const texte = visible(html);
    expect(texte).toContain("Ce format ne se commande pas en ce moment.");
    expect(texte).toContain("Changer de format");
    expect(bouton(html)).toBe("");
    expect(html).not.toContain('class="rassurance"');
  });

  it("un format hors du catalogue sort en PDF sans contrainte, sans retour à l'imprimeur", () => {
    for (const lang of ["fr", "en"] as const) {
      const retour = lang === "fr" ? "Revenir à Peecho" : "Back to Peecho";
      const hors = rendu(lang, FRANCE, "pdf", "generique", { exportSeul: true });
      expect(visible(hors)).toContain(lang === "fr" ? "Ce format sort en PDF sans contrainte" : "This format comes out as a PDF without constraints");
      expect(hors).not.toContain(retour);
      expect(bouton(hors)).not.toContain("disabled");
      expect(rendu(lang, FRANCE, "pdf", "generique")).toContain(retour);
    }
  });

  it("range les pages de début et de fin dans un repli", () => {
    const html = rendu("fr", FRANCE, "pdf");
    expect(html).toMatch(/<details class="envoi-colophon"><summary>Pages de début et de fin<\/summary>/);
    expect(visible(html)).not.toContain("Imprimer la page de garde");
  });

  it("met les défauts au-dessus des portes, avec leurs gestes", () => {
    const resolution: Defaut = {
      regle: "couverture_vide",
      bloquant: true,
      cause: "la couverture n'a pas de photo",
      remede: "choisissez-en une",
    };
    const html = rendu("fr", FRANCE, "booklibre", "peecho", {
      report: { ...REPORT, ok: false, bloquants: 1, defauts: [resolution] },
    });
    expect(html.indexOf("envoi-defauts")).toBeGreaterThan(-1);
    expect(html.indexOf("envoi-defauts")).toBeLessThan(html.indexOf('role="radiogroup"'));
    expect(visible(html)).toContain("Choisir une autre photo");
  });
});

// 1.1-c : une photo sous 250 ppi ne grise plus rien.
describe("à vous de voir", () => {
  const sous: Defaut = {
    regle: "resolution",
    bloquant: false,
    planche: 3,
    case: 0,
    src: "3.jpg",
    cause: "3.jpg imprimerait à 180 ppi dans cette case, Peecho exige 250",
    remede: "mettez-la dans une case plus petite, remplacez-la, ou retirez-la",
  };
  const AVEC: PrevolReport = {
    ...REPORT,
    avertissements: 2,
    defauts: [sous, zoneSure],
    acquittement: [{ fichier: "interieur", page: 5, ppi: 180 }],
  };

  it("dit le livre prêt, compte la photo à vous de voir, et la range sous sa tête", () => {
    const texte = visible(rendu("fr", FRANCE, "pdf", "peecho", { report: AVEC }));
    expect(texte).toContain("Votre livre est prêt. Une photo est à vous de voir.");
    expect(texte).toContain("À vous de voir");
  });

  it("par la porte PDF, laisse le bouton actif, et la confirmation nomme les pages", () => {
    expect(bouton(rendu("fr", FRANCE, "pdf", "peecho", { report: AVEC }))).not.toContain("disabled");
    const html = rendu("fr", FRANCE, "pdf", "peecho", { report: AVEC, confirmation: true });
    expect(html).toContain('role="dialog"');
    const texte = visible(html);
    expect(texte).toContain("Ces pages risquent d’imprimer floues : la page 5.");
    expect(texte).toContain("Exporter quand même");
    expect(texte).toContain("Revenir");
  });

  it("grise toujours sur ce que l'imprimeur refuse", () => {
    const refus: Defaut = { regle: "format_sans_produit", bloquant: true, cause: "x", remede: "y" };
    const html = rendu("fr", FRANCE, "pdf", "peecho", {
      report: { ...AVEC, ok: false, bloquants: 1, defauts: [refus, sous] },
    });
    expect(bouton(html)).toContain("disabled");
  });
});

describe("des avertissements répétés", () => {
  const phrase = { cause: "zone_sure", remede: "zone_sure.gabarit", valeurs: { marge_mm: "7.6", imprimeur: "Peecho", sure_mm: "10.0" } };
  const legendes = [4, 7, 12].map((planche): Defaut => ({ ...zoneSure, planche, phrase }));

  for (const [lang, tete, saut] of [["fr", "3 planches", "Planche 7"], ["en", "3 spreads", "Spread 7"]] as const) {
    it(`tiennent sur une ligne, avec un bouton par planche (${lang})`, () => {
      const html = rendu(lang, FRANCE, "pdf", "peecho", {
        report: { ...REPORT, avertissements: 3, defauts: legendes },
      });
      expect(html.match(/class="envoi-defaut[ "]/g)).toHaveLength(1);
      expect(visible(html)).toContain(tete);
      expect(html.match(/class="envoi-defaut-saut"/g)).toHaveLength(3);
      expect(html).toContain(`aria-label="${saut}"`);
      // Le remède, le même partout, ne se dit qu'une fois sous « Détails ».
      expect(html.match(/class="envoi-defaut-remede"/g)).toHaveLength(1);
    });
  }
});

describe("des avertissements réunis, sous « Détails »", () => {
  const reduite = (planche: number, corps_pt: string): Defaut => ({
    regle: "legende_reduite",
    bloquant: false,
    planche,
    cause: `la légende est trop longue pour sa place : elle s'imprime en ${corps_pt} pt au lieu de 7`,
    remede: "raccourcissez cette légende",
    phrase: { cause: "legende_reduite", remede: "legende_reduite.raccourcir", valeurs: { corps_pt, nominal_pt: "7" } },
  });

  it("gardent la mesure de chaque planche, et disent celle qui est touchée deux fois", () => {
    const html = rendu("fr", FRANCE, "pdf", "peecho", {
      report: { ...REPORT, avertissements: 3, defauts: [reduite(3, "6.0"), reduite(9, "4.1"), reduite(9, "4.1")] },
    });
    const causes = [...html.matchAll(/class="envoi-defaut-cause">([\s\S]*?)<\/span>/g)].map((m) => m[1]);
    expect(causes).toHaveLength(3);
    expect(causes[0]).toMatch(/^Planche 3.*6[.,]0/);
    expect(causes[1]).toMatch(/^Planche 9.*4[.,]1/);
    expect(html).toContain('aria-label="Planche 9, 2 fois"');
    expect(visible(html)).toContain("9 × 2");
  });
});

describe("Comment ça se passe", () => {
  // Signaler ouvre une issue GitHub publique : quelqu'un y citerait sa
  // commande. L'encadré n'y mène donc nulle part (A4, décision 10).
  for (const lang of ["fr", "en"] as const) {
    it(`ne mène jamais à Signaler (${lang})`, () => {
      const html = rendu(lang, FRANCE, "booklibre");
      const encadre = html.match(/<aside class="rassurance"[\s\S]*?<\/aside>/)?.[0];
      expect(encadre).toBeDefined();
      expect(encadre).not.toMatch(/<button|<a /);
      expect(encadre).not.toMatch(/Signaler|Report a problem|Une question|A question/);
    });
  }
});

describe("une commande dans la liste", () => {
  const carte = (x: Partial<CommandeVue>) => {
    setLangue("fr");
    const c: CommandeVue = {
      id: "0123456789abcdef",
      mode: "reel",
      date: "2026-12-23",
      format: "carre-21",
      finition: "rigide",
      pays: "FR",
      pages: 48,
      etat: "page_ouverte",
      payable: "2026-12-24T10:30:00.000Z",
      commandes: [],
      suite: "rouvrir",
      ...x,
    };
    const rien = () => {};
    return visible(
      renderToStaticMarkup(
        <CarteCommande c={c} envoi={null} occupe={false} onSuite={rien} onAbandonner={rien} onRetirer={rien} />,
      ),
    );
  };

  it("offre de rouvrir la même page, et d'abandonner", () => {
    const texte = carte({});
    expect(texte).toContain("48 pages");
    expect(texte).toContain("Rouvrir la page de paiement");
    expect(texte).toContain("Abandonner");
    expect(texte).not.toContain("Payée");
  });

  it("payée : le suivi, et plus aucun geste", () => {
    const texte = carte({ etat: "commandee", commandes: [{ etat: "PAID", fichier: "en_attente" }], payable: null, suite: null });
    expect(texte).toContain("Payée, votre fichier est en route vers Peecho.");
    expect(texte).not.toMatch(/Rouvrir|Abandonner|Retirer/);
  });

  it("une page abandonnée encore payable ne se retire pas de la liste", () => {
    expect(carte({ etat: "abandonnee", suite: null })).not.toContain("Retirer");
    expect(carte({ etat: "abandonnee", suite: null, payable: null })).toContain("Retirer de la liste");
  });
});

describe("le livre et son fond", () => {
  it("montre le livre en volume, et les huit pastilles sous lui", () => {
    setLangue("fr");
    const html = rendu("fr", FRANCE, "booklibre");
    expect(html).toContain("livre3d");
    expect(html).toContain("La couleur du fond de la couverture et du dos.");
    expect(html.match(/class="fond-pastille[^"]*"/g)?.length).toBeGreaterThanOrEqual(3);
    expect(visible(html)).toContain("Autre…");
  });
});

describe("Envoi sans relais compilé", () => {
  for (const lang of ["fr", "en"] as const) {
    for (const relais of [null, { etat: "absent" } as Relais]) {
      it(`n'annonce aucune commande (${lang}, ${relais === null ? "relais pas encore lu" : "aucun relais"})`, () => {
        const html = rendu(lang, relais, null);
        expect(html).not.toContain('role="radiogroup"');
        expect(html).not.toContain("Booklibre s");
        expect(html).not.toMatch(/Faire imprimer|Have it printed|à partir de|from €/);
        // Le nom de l'imprimeur ne sort que dans la fiche technique, repliée.
        expect(visible(html)).not.toContain("Peecho");
        expect(visible(html)).not.toMatch(lang === "fr" ? /command/i : /\border/i);
        expect(visible(html)).toContain(lang === "fr" ? "Télécharger le PDF" : "Download the PDF");
      });
    }
  }
});


describe("Envoi et l'aperçu partageable (A-s2)", () => {
  const controle = (panneau: Panneau): ApercuControle => ({
    panneau,
    planches: 1,
    tropDePlanches: false,
    avis: null,
    partager: () => {},
    metteAJour: () => {},
    supprimer: () => {},
    annuler: () => {},
    copier: () => {},
    copie: false,
    fermerErreur: () => {},
    confirmation: false,
    onConfirmation: () => {},
  });

  it("n'affiche rien sans adresse d'aperçu compilée, ni dans la version App Store", () => {
    for (const lang of ["fr", "en"] as const) {
      const html = rendu(lang, FRANCE, "booklibre", "peecho", { apercu: null });
      expect(html).not.toContain("envoi-apercu");
      expect(visible(html)).not.toMatch(/Partager un aperçu|Share a preview/);
      expect(rendu(lang, FRANCE, "pdf")).not.toContain("envoi-apercu");
    }
  });

  it("affiche le bloc sous l'action, sur l'une ou l'autre porte", () => {
    for (const porte of ["booklibre", "pdf"] as const) {
      const html = rendu("fr", FRANCE, porte, "peecho", { apercu: controle({ genre: "aucun" }) });
      expect(html).toContain('class="envoi-apercu"');
      expect(html.indexOf("envoi-actions")).toBeLessThan(html.indexOf("envoi-apercu"));
      expect(visible(html)).toContain("Partager un aperçu");
    }
  });

  it("le bloc n'ajoute aucun mot d'imprimeur à l'écran", () => {
    for (const lang of ["fr", "en"] as const) {
      const texte = visible(rendu(lang, FRANCE, "booklibre", "peecho", { apercu: controle({ genre: "aucun" }) }));
      for (const mot of LISTE_NOIRE[lang]) expect(texte, String(mot)).not.toMatch(mot);
    }
  });
});
