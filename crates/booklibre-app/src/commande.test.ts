// La commande, sans DOM : quand « Commander » s'affiche, le prix, les états
// du relais, la confirmation et la machine du parcours. Vitest tourne en
// anglais par défaut : chaque cas pose sa langue.

import { afterEach, describe, expect, it } from "vitest";
import type { Preparation, PrevolReport } from "./bridge";
import {
  IntentionVue,
  Offre,
  Parcours,
  Pays,
  Attente,
  attentePrete,
  avancerAttente,
  emailPlausible,
  motAttente,
  paysEnAttente,
  phraseAttente,
  aRelire,
  abandonnable,
  annulable,
  annulableIntention,
  avancer,
  commandeDirecte,
  commandePossible,
  formatInvendable,
  formatPrix,
  ignorable,
  niveauChoisi,
  nomNiveau,
  part,
  dejaPayee,
  etapeVisible,
  etapesDuParcours,
  jalonsAtteints,
  livreEnFrance,
  paiementRecu,
  prixAPartirDe,
  referenceCourte,
  payable,
  phraseConfirmation,
  phraseErreur,
  pagesInvendables,
  tropDePages,
  phraseEtat,
  phraseIntention,
  phraseLivraison,
  prixDeCentimes,
  refusDefinitif,
  relaisDe,
  relaisIndisponible,
  visibles,
} from "./commande";
import { setLangue, t } from "./i18n";

afterEach(() => setLangue("en"));

const preparation = (ok: boolean): Preparation => ({
  dossier: "Album – Cloudprinter",
  fichiers: ["album-print.pdf", "album-cover.pdf"],
  rapport: {
    ok,
    bloquants: ok ? 0 : 1,
    defauts: [],
    fiche: { produit: "photobook_cw_s210_s_fc" },
  } as unknown as PrevolReport,
});

const intention = (
  etat: string,
  dernier_code: number | null = null,
  niveau: string | null = null,
): IntentionVue => ({
  id: "zNRsXsjGDfnOhog10i579Q",
  mode: "sandbox",
  etat,
  dernier_code,
  niveau,
});

// La grille de la mesure S-s1 du 09/10.
const OFFRE: Offre = {
  id: "zNRsXsjGDfnOhog10i579Q",
  mode: "sandbox",
  grille: [
    { niveau: "cp_ground", transporteur: "Fedex - Regional Economy", prix_ttc_centimes: 4600, delai_jours: 4 },
    { niveau: "cp_fast", transporteur: "FedEx - International Priority", prix_ttc_centimes: 5250, delai_jours: 4 },
  ],
  expire: "2026-10-11T16:20:51Z",
};

const PAYS: Pays[] = [
  { code: "DE", nom: "Germany", require_state: false },
  { code: "FR", nom: "France", require_state: false },
  { code: "ES", nom: "Spain", require_state: true, etats: [{ code: "M", nom: "Madrid" }] },
];

describe("le relais", () => {
  // Le 13/10, le sandbox a rendu 502 en 25,8 s pendant une heure, et l'écran
  // n'affichait rien : un échec de `relaisPays` se rangeait avec l'absence de
  // relais compilé.
  it("sépare l'absence de relais compilé d'un relais qui ne répond pas", () => {
    expect(relaisDe(null)).toEqual({ etat: "absent" });
    expect(relaisDe(PAYS)).toEqual({ etat: "joignable", pays: PAYS });
    // Un relais qui répond sans aucun pays ne sait rien vendre : comme une panne.
    expect(relaisDe([])).toEqual({ etat: "injoignable" });
  });

  it("dit la panne là où Commander se serait offert, et seulement là", () => {
    const panne = { etat: "injoignable" } as const;
    expect(relaisIndisponible(panne, preparation(true))).toBe(true);
    expect(relaisIndisponible(panne, preparation(false))).toBe(false);
    expect(relaisIndisponible(panne, null)).toBe(false);
    // Sans relais compilé, rien, comme avant.
    expect(relaisIndisponible({ etat: "absent" }, preparation(true))).toBe(false);
    expect(relaisIndisponible({ etat: "joignable", pays: PAYS }, preparation(true))).toBe(false);
    // Un format sans produit ne se commande pas, panne ou non.
    const sansProduit = preparation(true);
    sansProduit.rapport.fiche = { ...sansProduit.rapport.fiche, produit: undefined };
    expect(relaisIndisponible(panne, sansProduit)).toBe(false);
  });

  it("a sa phrase et son geste dans les deux langues", () => {
    setLangue("fr");
    expect(t("commande.indisponible")).toContain("indisponible");
    expect(t("commande.reessayer")).toBe("Réessayer");
    setLangue("en");
    expect(t("commande.reessayer")).toBe("Try again");
  });
});

describe("commandePossible", () => {
  it("demande un relais joignable, un dossier de cette ouverture et un contrôle vert", () => {
    expect(commandePossible(true, preparation(true))).toBe(true);
  });

  it("reste faux sans relais, quoi qu'il arrive", () => {
    expect(commandePossible(false, preparation(true))).toBe(false);
    expect(commandePossible(false, preparation(false))).toBe(false);
    expect(commandePossible(false, null)).toBe(false);
  });

  it("reste faux avec un relais, sans dossier neuf ou sur un contrôle rouge", () => {
    expect(commandePossible(true, null)).toBe(false);
    expect(commandePossible(true, preparation(false))).toBe(false);
  });

  it("reste faux sur un format que l'imprimeur ne vend pas, même vert", () => {
    const p = preparation(true);
    const sansProduit = { ...p, rapport: { ...p.rapport, fiche: { ...p.rapport.fiche, produit: undefined } } };
    expect(commandePossible(true, sansProduit)).toBe(false);
    expect(formatInvendable(true, sansProduit)).toBe(true);
    expect(formatInvendable(true, p)).toBe(false);
    expect(formatInvendable(false, sansProduit)).toBe(false);
    expect(formatInvendable(true, null)).toBe(false);
  });
});

describe("la limite de pages du relais", () => {
  // La limite est celle du moteur (`Tarifs.pages_max`) : les tests la passent, aucune constante ici.
  const MAX = 200;
  const avecPages = (pages: number, commande = false): Preparation => {
    const p = preparation(true);
    return { ...p, commande, rapport: { ...p.rapport, fiche: { ...p.rapport.fiche, pages_interieur: pages } } };
  };

  it("passe à 200 pages et se ferme à 201", () => {
    expect(pagesInvendables(200, MAX)).toBeNull();
    expect(pagesInvendables(201, MAX)).toBe(201);
    expect(pagesInvendables(488, MAX)).toBe(488);
    expect(pagesInvendables(undefined, MAX)).toBeNull();
    // Tant que la limite n'est pas lue, rien ne se grise (le relais refusera, et la phrase le dit).
    expect(pagesInvendables(488, null)).toBeNull();
    expect(tropDePages(avecPages(200), MAX)).toBeNull();
    expect(tropDePages(avecPages(490), MAX)).toBe(490);
    expect(tropDePages(null, MAX)).toBeNull();
  });

  it("n'ouvre pas le parcours de lui-même sur un livre trop long, et le rouvre sous la limite", () => {
    expect(commandeDirecte(true, avecPages(198, true), MAX)).toBe(true);
    expect(commandeDirecte(true, avecPages(202, true), MAX)).toBe(false);
    expect(commandeDirecte(true, avecPages(198, true), MAX)).toBe(true);
  });

  it("dit la limite avant le clic, dans les deux langues, avec les nombres du moteur", () => {
    setLangue("fr");
    expect(t("commande.trop.pages", { n: 488, max: MAX })).toBe(
      "Ce livre fait 488 pages. La commande dans Booklibre va jusqu’à 200 pages : retirez des planches, ou exportez le PDF pour le faire imprimer ailleurs.",
    );
    setLangue("en");
    expect(t("commande.trop.pages", { n: 488, max: MAX })).toBe(
      "This book has 488 pages. Ordering in Booklibre goes up to 200 pages: remove some spreads, or export the PDF to have it printed elsewhere.",
    );
  });
});

describe("commandeDirecte", () => {
  const pourCommande = (ok: boolean): Preparation => ({ ...preparation(ok), commande: true });

  it("ouvre le parcours sans « Commander » sur une préparation faite par « Faire imprimer »", () => {
    expect(commandeDirecte(true, pourCommande(true))).toBe(true);
  });

  it("garde « Commander » pour un dossier préparé à la main, et rien sans relais ni vert", () => {
    expect(commandeDirecte(true, preparation(true))).toBe(false);
    expect(commandeDirecte(false, pourCommande(true))).toBe(false);
    expect(commandeDirecte(true, pourCommande(false))).toBe(false);
    expect(commandeDirecte(true, null)).toBe(false);
    const p = pourCommande(true);
    const sansProduit = { ...p, rapport: { ...p.rapport, fiche: { ...p.rapport.fiche, produit: undefined } } };
    expect(commandeDirecte(true, sansProduit)).toBe(false);
  });
});

describe("les phrases du parcours", () => {
  const CLES = [
    "commande.explique.preparation",
    "commande.explique.envoi",
    "commande.explique.paiement",
    "commande.sandbox.bandeau",
  ] as const;

  it("disent chaque étape en une ligne, dans les deux langues, sans mot technique", () => {
    for (const langue of ["fr", "en"] as const) {
      setLangue(langue);
      for (const c of CLES) {
        const s = t(c);
        expect(s, c).not.toBe(c);
        expect(s, c).not.toMatch(/PDF\/X|ppi|dpi|fond perdu|bleed|sRGB/i);
      }
    }
    setLangue("fr");
    expect(t("commande.explique.envoi")).toBe("Vos fichiers partent chez l’imprimeur. Rien n’est encore payé.");
    expect(t("commande.sandbox.bandeau")).toBe("Mode test : aucun livre ne sera imprimé ni facturé.");
    expect(t("commande.explique.paiement")).toContain("Stripe");
  });
});

describe("le prix", () => {
  it("s'écrit au centime, dans la langue de l'écran", () => {
    expect(formatPrix("20.9584", "EUR", "fr")).toBe("20,96 €");
    expect(formatPrix("20.9584", "EUR", "en")).toBe("€20.96");
    expect(formatPrix("11.8333", "EUR", "fr")).toBe("11,83 €");
    expect(formatPrix("1234.5", "EUR", "fr")).toBe("1 234,50 €");
  });

  it("de la grille vient en centimes entiers, sans flottant", () => {
    expect(prixDeCentimes(4600, "fr")).toBe("46,00 €");
    expect(prixDeCentimes(5250, "en")).toBe("€52.50");
    expect(prixDeCentimes(1005, "fr")).toBe("10,05 €");
    expect(prixDeCentimes(29, "fr")).toBe("0,29 €");
  });

  it("porte le nom du niveau, et le transporteur quand il est dit", () => {
    setLangue("fr");
    expect(nomNiveau(OFFRE.grille[0])).toBe("Standard · Fedex - Regional Economy");
    expect(nomNiveau({ ...OFFRE.grille[1], transporteur: null })).toBe("Express");
    expect(nomNiveau({ niveau: "cp_jamais_vu", transporteur: null, prix_ttc_centimes: 1, delai_jours: null })).toBe(
      "cp_jamais_vu",
    );
  });
});

describe("les états de Cloudprinter", () => {
  it("ont chacun leur phrase, l'inconnu compris", () => {
    setLangue("fr");
    const codes = [null, 1, 5, 7, 10, 15, 30, 45, 100, 500, 501];
    const phrases = codes.map((c) => phraseEtat(c));
    // Une phrase par famille : 5 et 7, 10 et 15, 30 et 45 se rejoignent.
    expect(new Set(phrases).size).toBe(8);
    expect(phraseEtat(501)).toContain("sandbox");
    expect(phraseEtat(8)).toContain("8");
    setLangue("en");
    expect(phraseEtat(100)).not.toBe("commande.etat.expediee");
  });

  it("s'annulent sous 30 seulement", () => {
    for (const c of [null, 1, 5, 10, 15, 29]) expect(annulable(c), String(c)).toBe(true);
    for (const c of [30, 45, 100, 500, 501]) expect(annulable(c), String(c)).toBe(false);
  });
});

describe("les états du relais", () => {
  const ETATS = [
    "attente_fichiers",
    "attente_paiement",
    "payee",
    "commandee",
    "remboursement_en_cours",
    "echec_remboursee",
    "annulation_en_cours",
    "annulee",
    "purgee",
    "abandonnee",
  ];

  it("ont chacun leur phrase, en français et en anglais", () => {
    for (const langue of ["fr", "en"] as const) {
      setLangue(langue);
      const phrases = ETATS.map((e) => phraseIntention(intention(e)));
      expect(new Set(phrases).size, langue).toBe(10);
      for (const p of phrases) expect(p, langue).not.toMatch(/^commande\./);
    }
  });

  it("disent « remboursé » quand la commande n'a pas pu partir", () => {
    setLangue("fr");
    expect(phraseIntention(intention("echec_remboursee"))).toContain("remboursé");
    setLangue("en");
    expect(phraseIntention(intention("echec_remboursee"))).toContain("refunded");
  });

  it("donnent la référence et l'état chez Cloudprinter une fois commandée", () => {
    setLangue("fr");
    const p = phraseIntention(intention("commandee", 501));
    expect(p).toContain("zNRsXsjGDfnOhog10i579Q");
    expect(p).toContain(phraseEtat(501));
  });

  it("disent un état inconnu d'une phrase neutre, sans lever", () => {
    setLangue("fr");
    expect(() => phraseIntention(intention("expiree"))).not.toThrow();
    expect(phraseIntention(intention("expiree"))).toContain("expiree");
    expect(phraseIntention(intention("__proto__"))).toContain("__proto__");
  });

  it("offrent Annuler sur une commande passée sous 30, et nulle part ailleurs", () => {
    expect(annulableIntention(intention("commandee", null))).toBe(true);
    expect(annulableIntention(intention("commandee", 15))).toBe(true);
    expect(annulableIntention(intention("commandee", 30))).toBe(false);
    for (const e of ETATS.filter((x) => x !== "commandee")) {
      expect(annulableIntention(intention(e, 1)), e).toBe(false);
    }
  });

  it("se relisent tant qu'elles bougent seules, et la liste tait celle que le parcours tient", () => {
    const toutes = ETATS.map((e, i) => ({ ...intention(e), id: String(i) }));
    expect(aRelire(toutes)).toEqual(["1", "2", "4", "6"]);
    expect(visibles(toutes, null)).toHaveLength(10);
    expect(visibles(toutes, "0").map((i) => i.id)).not.toContain("0");
    expect(visibles(toutes, "0")).toHaveLength(9);
  });

  it("offrent Payer en attente de paiement avec un niveau, et Abandonner avant tout paiement", () => {
    expect(payable(intention("attente_paiement", null, "cp_ground"))).toBe(true);
    expect(payable(intention("attente_paiement"))).toBe(false);
    for (const e of ETATS.filter((x) => x !== "attente_paiement")) {
      expect(payable(intention(e, null, "cp_ground")), e).toBe(false);
    }
    // Aucune heure : le relais seul dit si la page de paiement peut encore
    // être payée. Une intention que le relais a abandonnée sans que l'app
    // l'ait oubliée s'oublie par le même geste (la route rend 200 de nouveau).
    expect(ETATS.filter((e) => abandonnable(intention(e)))).toEqual([
      "attente_fichiers",
      "attente_paiement",
      "abandonnee",
    ]);
  });

  it("disent l'état abandonnée en deux langues, sans promettre plus que le relais", () => {
    setLangue("fr");
    expect(phraseIntention(intention("abandonnee"))).toMatch(/^Abandonnée/);
    expect(phraseIntention(intention("abandonnee"))).toContain("fermée");
    setLangue("en");
    expect(phraseIntention(intention("abandonnee"))).toMatch(/^Given up/);
    expect(phraseIntention(intention("abandonnee"))).toContain("closed");
  });

  it("dit le refus du nombre de pages au lieu de la phrase brute du relais", () => {
    setLangue("fr");
    const brut = "relais : pages (400)";
    // Le filet : la même phrase que l'avertissement d'avant le clic quand les nombres sont connus.
    expect(phraseErreur(brut, 488, 200)).toBe(
      "Ce livre fait 488 pages. La commande dans Booklibre va jusqu’à 200 pages : retirez des planches, ou exportez le PDF pour le faire imprimer ailleurs.",
    );
    expect(phraseErreur(brut)).not.toContain("relais");
    expect(phraseErreur(brut)).toContain("trop de pages");
    setLangue("en");
    expect(phraseErreur(brut, 488, 200)).toContain("This book has 488 pages. Ordering in Booklibre goes up to 200 pages");
    // Un autre refus qui contient le mot « pages » garde sa phrase.
    setLangue("fr");
    expect(phraseErreur("201 pages sont sous 250 ppi", 488, 200)).toContain("La commande a échoué");
  });

  it("ne promettent « rien n'a été payé » qu'après la confirmation du relais", () => {
    setLangue("fr");
    expect(t("commandes.abandonner.note")).not.toMatch(/débité|payé\./);
    expect(t("commandes.abandonnee")).toContain("confirme");
    expect(phraseErreur("abandon_injoignable")).toContain("gardée");
    expect(phraseErreur("abandon_refuse payee")).toContain("gardée");
    expect(phraseErreur("abandon_envoi_en_cours")).toContain("partent encore");
    // Le second abandon concurrent a sa phrase, pas celle de l'envoi.
    expect(phraseErreur("abandon_en_cours")).toContain("déjà");
    expect(phraseErreur("abandon_en_cours")).not.toContain("fichiers");
    setLangue("en");
    expect(t("commandes.abandonnee")).toContain("confirms");
    expect(phraseErreur("abandon_injoignable")).toContain("kept");
    expect(phraseErreur("abandon_en_cours")).toContain("already");
    expect(phraseErreur("abandon_en_cours")).not.toContain("files");
  });

  it("disent en deux langues qu'abandonner demande d'abord au relais", () => {
    setLangue("fr");
    expect(t("commandes.abandonner.note")).toContain("relais");
    expect(t("commandes.abandonnee")).toContain("24 h");
    setLangue("en");
    expect(t("commandes.abandonner.note")).toContain("relay");
    expect(t("commandes.abandonnee")).toContain("24 hours");
    expect(t("commandes.payer")).toBe("Pay");
  });
});

describe("la confirmation", () => {
  it("dit le prix et le mode en toutes lettres", () => {
    setLangue("fr");
    expect(phraseConfirmation("46,00 €", "sandbox")).toBe(
      "Commander pour 46,00 €, livraison comprise, en sandbox : la page de paiement est un test, rien ne sera débité ni imprimé.",
    );
    expect(phraseConfirmation("46,00 €", "reel")).toBe(
      "Commander pour 46,00 €, livraison comprise : vous paierez par carte sur la page de Stripe, qui s’ouvre dans votre navigateur.",
    );
  });

  it("dit le 409 et les refus connus du relais avec leur phrase", () => {
    setLangue("fr");
    expect(phraseErreur(new Error("relais : trop_tard (409)"))).toBe(
      "La production a commencé, l’annulation n’est plus possible.",
    );
    expect(phraseErreur("relais : devis_expire (409)")).toContain("expiré");
    expect(phraseErreur("relais : commander_indisponible (503)")).toContain("indisponible");
    expect(phraseErreur(new Error("relais injoignable : dns"))).toContain("injoignable");
    expect(phraseErreur("relais : trop_de_sessions (429)")).toContain("tentatives");
  });

  it("sépare un refus définitif d'un refus qui se réessaie, et tait le second envoi", () => {
    for (const c of ["devis_expire", "intention_expiree", "trop_de_sessions"]) {
      expect(refusDefinitif(new Error(`relais : ${c} (409)`)), c).toBe(true);
    }
    // Un paiement rouvert sur une intention abandonnée entre-temps : le
    // relais répond 409 `etat`, et le parcours recommence au pays.
    expect(refusDefinitif(new Error("relais : etat (409)"))).toBe(true);
    setLangue("fr");
    expect(phraseErreur(new Error("relais : etat (409)"))).toContain("ne peut plus être payée");
    setLangue("en");
    expect(phraseErreur(new Error("relais : etat (409)"))).toContain("can no longer be paid");
    expect(refusDefinitif("relais : stripe (502)")).toBe(false);
    expect(refusDefinitif("relais injoignable : dns")).toBe(false);
    expect(ignorable("envoi_en_cours")).toBe(true);
    expect(ignorable("relais : fichiers (422)")).toBe(false);
  });

  it("tient pour payée une intention que le webhook a déjà fait avancer", () => {
    // « Rouvrir » une seconde après avoir payé : le relais répond `etat (409)`
    // sur une `payee`, et ce n'est pas un refus.
    for (const e of ["payee", "commandee", "annulation_en_cours", "annulee", "remboursement_en_cours", "echec_remboursee"]) {
      expect(dejaPayee(e)).toBe(true);
    }
    for (const e of ["attente_fichiers", "attente_paiement", "abandonnee", "purgee"]) {
      expect(dejaPayee(e)).toBe(false);
    }
  });

  it("prend le paiement déjà reçu pour une bonne nouvelle, et Stripe muet pour un refus qui se réessaie", () => {
    // Le relais refuse d'ouvrir une seconde session sur une session payée.
    const recu = new Error("relais : paiement_recu (409)");
    expect(paiementRecu(recu)).toBe(true);
    expect(refusDefinitif(recu)).toBe(false);
    expect(paiementRecu("relais : etat (409)")).toBe(false);
    setLangue("fr");
    expect(t("commande.attente.recu")).toBe("Paiement reçu. La commande se confirme, cela prend quelques secondes.");
    const muet = new Error("relais : stripe_injoignable (502)");
    expect(refusDefinitif(muet)).toBe(false);
    expect(paiementRecu(muet)).toBe(false);
    expect(phraseErreur(muet)).toBe("Stripe ne répond pas, réessayez dans un instant.");
    setLangue("en");
    expect(t("commande.attente.recu")).toBe("Payment received. The order is being confirmed; this takes a few seconds.");
    expect(phraseErreur(muet)).toBe("Stripe is not answering, try again in a moment.");
  });
});

describe("le parcours", () => {
  const suite = (p: Parcours, ...es: Parameters<typeof avancer>[1][]) => es.reduce(avancer, p);

  it("va du bouton au paiement, dans l'ordre du contrat", () => {
    let p: Parcours = avancer({ etape: "repos" }, { type: "commander", pays: PAYS });
    expect(p).toMatchObject({ etape: "pays", choisi: "FR", region: null });
    p = suite(p, { type: "offre", offre: OFFRE });
    expect(p).toMatchObject({ etape: "grille", niveau: "cp_ground" });
    p = suite(p, { type: "niveau", niveau: "cp_fast" }, { type: "envoyer" });
    expect(p.etape).toBe("envoi");
    p = suite(p, { type: "progres", progres: { fichier: "interieur", envoyes: 47_490_052, total: 94_980_105 } });
    if (p.etape !== "envoi") throw new Error(p.etape);
    expect(part(p.progres.interieur)).toBeCloseTo(0.5, 3);
    expect(part(p.progres.couverture)).toBe(0);
    p = suite(p, { type: "envoye" });
    expect(p.etape).toBe("confirmation");
    if (p.etape !== "confirmation") throw new Error(p.etape);
    expect(niveauChoisi(p).prix_ttc_centimes).toBe(5250);
    p = suite(p, { type: "payer" }, { type: "ouvert" });
    expect(p.etape).toBe("attente");
    // Encore en attente : rien ne bouge ; payée : la liste prend le relais.
    expect(avancer(p, { type: "etat", intention: intention("attente_paiement") })).toBe(p);
    expect(avancer(p, { type: "etat", intention: { ...intention("payee"), id: "autre" } })).toBe(p);
    expect(suite(p, { type: "etat", intention: intention("payee") })).toEqual({ etape: "repos" });
  });

  it("choisit le premier pays sans la France, et l'État quand il en faut un", () => {
    const p = avancer({ etape: "repos" }, { type: "commander", pays: [PAYS[0], PAYS[2]] });
    expect(p).toMatchObject({ choisi: "DE", region: null });
    expect(avancer(p, { type: "pays", code: "ES" })).toMatchObject({ choisi: "ES", region: "M" });
    expect(avancer(p, { type: "pays", code: "XX" })).toBe(p);
    expect(avancer({ etape: "repos" }, { type: "commander", pays: [] })).toEqual({ etape: "repos" });
  });

  it("rouvre ce qu'un échec ou un retour a laissé, sans renvoyer les fichiers", () => {
    const grille = suite({ etape: "repos" }, { type: "commander", pays: PAYS }, { type: "offre", offre: OFFRE });
    const envoi = avancer(grille, { type: "envoyer" });
    expect(avancer(envoi, { type: "echec" }).etape).toBe("grille");
    expect(avancer(envoi, { type: "retour" })).toBe(envoi);
    const confirmation = avancer(envoi, { type: "envoye" });
    const pret = avancer(confirmation, { type: "retour" });
    expect(pret.etape).toBe("pret");
    expect(avancer(pret, { type: "confirmer" }).etape).toBe("confirmation");
    const paiement = avancer(confirmation, { type: "payer" });
    expect(avancer(paiement, { type: "echec" }).etape).toBe("pret");
    // En attente, on peut rouvrir la page de paiement, ou fermer sans rien
    // oublier : l'intention reste dans la liste.
    const attente = avancer(paiement, { type: "ouvert" });
    expect(avancer(attente, { type: "payer" }).etape).toBe("paiement");
    expect(avancer(attente, { type: "fermer" })).toEqual({ etape: "repos" });
    expect(avancer(pret, { type: "fermer" })).toBe(pret);
    expect(avancer(grille, { type: "retour" })).toEqual({ etape: "repos" });
    // L'étape `pret` a sa sortie.
    expect(avancer(pret, { type: "retour" })).toEqual({ etape: "repos" });
  });

  it("mène un paiement déjà reçu à l'attente reçue, sans page à rouvrir", () => {
    const confirmation = suite(
      { etape: "repos" },
      { type: "commander", pays: PAYS },
      { type: "offre", offre: OFFRE },
      { type: "envoyer" },
      { type: "envoye" },
    );
    const recue = suite(confirmation, { type: "payer" }, { type: "recu" });
    expect(recue).toMatchObject({ etape: "attente", recu: true, niveau: "cp_ground" });
    // Une attente ordinaire n'est pas reçue.
    expect(suite(confirmation, { type: "payer" }, { type: "ouvert" })).not.toHaveProperty("recu", true);
    // Plus de page à rouvrir : « payer » n'en sort pas.
    expect(avancer(recue, { type: "payer" })).toBe(recue);
    // La relecture suit le chemin existant : encore en attente, rien ne
    // bouge ; payée, la liste prend le relais.
    expect(avancer(recue, { type: "etat", intention: intention("attente_paiement") })).toBe(recue);
    expect(avancer(recue, { type: "etat", intention: intention("payee") })).toEqual({ etape: "repos" });
    expect(avancer(recue, { type: "fermer" })).toEqual({ etape: "repos" });
    // Reçu n'a de sens qu'au paiement.
    expect(avancer(confirmation, { type: "recu" })).toBe(confirmation);
  });

  it("mène un refus définitif du paiement à l'erreur, d'où l'on recommence au pays", () => {
    const confirmation = suite(
      { etape: "repos" },
      { type: "commander", pays: PAYS },
      { type: "offre", offre: OFFRE },
      { type: "envoyer" },
      { type: "envoye" },
    );
    const paiement = avancer(confirmation, { type: "payer" });
    const erreur = avancer(paiement, { type: "echec", definitif: "Le prix a expiré." });
    expect(erreur).toEqual({ etape: "erreur", phrase: "Le prix a expiré." });
    // Rien d'autre n'en sort : ni payer, ni confirmer, ni un état relu.
    for (const e of [{ type: "payer" }, { type: "confirmer" }, { type: "envoye" }] as const) {
      expect(avancer(erreur, e), e.type).toBe(erreur);
    }
    const repris = avancer(erreur, { type: "recommencer", pays: PAYS });
    expect(repris).toMatchObject({ etape: "pays", choisi: "FR" });
    expect(avancer(erreur, { type: "retour" })).toEqual({ etape: "repos" });
    // Recommencer n'a de sens que depuis l'erreur.
    expect(avancer(paiement, { type: "recommencer", pays: PAYS })).toBe(paiement);
  });

  // A1 : « Faire imprimer » mène à Stripe en trois gestes.
  const FRANCE: Pays[] = [{ code: "FR", nom: "France", require_state: false }];

  it("saute l'étape pays quand il n'y a qu'un pays sans région", () => {
    expect(avancer({ etape: "repos" }, { type: "commander", pays: FRANCE })).toMatchObject({
      etape: "pays",
      choisi: "FR",
      saute: true,
    });
    // Plusieurs pays, ou un seul qui demande un État : on choisit.
    expect(avancer({ etape: "repos" }, { type: "commander", pays: PAYS })).toMatchObject({ saute: false });
    expect(avancer({ etape: "repos" }, { type: "commander", pays: [PAYS[2]] })).toMatchObject({
      saute: false,
      region: "M",
    });
  });

  it("revient au choix du pays si les prix n'ont pas pu venir, sans boucler", () => {
    const p = avancer({ etape: "repos" }, { type: "commander", pays: FRANCE });
    const rate = avancer(p, { type: "echec" });
    expect(rate).toMatchObject({ etape: "pays", choisi: "FR", saute: false });
  });

  it("rappelle la livraison dans la grille, et « Changer » ramène au pays sans le resauter", () => {
    const grille = suite({ etape: "repos" }, { type: "commander", pays: FRANCE }, { type: "offre", offre: OFFRE });
    expect(grille).toMatchObject({
      etape: "grille",
      livraison: { pays: FRANCE, choisi: "FR", region: null },
    });
    const change = avancer(grille, { type: "changer" });
    expect(change).toEqual({ etape: "pays", pays: FRANCE, choisi: "FR", region: null, saute: false });
    // Changer n'a de sens que dans la grille.
    const envoi = avancer(grille, { type: "envoyer" });
    expect(avancer(envoi, { type: "changer" })).toBe(envoi);
    expect(avancer({ etape: "repos" }, { type: "changer" })).toEqual({ etape: "repos" });
  });

  it("dit la livraison en une ligne, la région quand il y en a une", () => {
    setLangue("fr");
    expect(phraseLivraison({ pays: FRANCE, choisi: "FR", region: null })).toBe("Livraison : France");
    expect(phraseLivraison({ pays: PAYS, choisi: "ES", region: "M" })).toBe("Livraison : Spain, Madrid");
    setLangue("en");
    expect(phraseLivraison({ pays: FRANCE, choisi: "FR", region: null })).toBe("Delivery: France");
    // Un code que la liste ne nomme pas reste un code.
    expect(phraseLivraison({ pays: FRANCE, choisi: "XX", region: null })).toBe("Delivery: XX");
  });

  it("enchaîne l'envoi des fichiers et la confirmation sans geste entre deux", () => {
    const confirmation = suite(
      { etape: "repos" },
      { type: "commander", pays: FRANCE },
      { type: "offre", offre: OFFRE },
      { type: "envoyer" },
      { type: "envoye" },
    );
    expect(confirmation).toMatchObject({ etape: "confirmation", niveau: "cp_ground" });
    // Le prix rappelé sur le bouton est celui que la confirmation dira.
    setLangue("fr");
    expect(t("commande.continuer", { prix: "46,00 €" })).toBe("Continuer vers le paiement · 46,00 €");
    setLangue("en");
    expect(t("commande.continuer", { prix: "€46.00" })).toBe("Continue to payment · €46.00");
  });

  it("ignore un événement qui ne concerne pas l'étape", () => {
    const repos: Parcours = { etape: "repos" };
    for (const e of [
      { type: "offre", offre: OFFRE },
      { type: "envoye" },
      { type: "payer" },
      { type: "ouvert" },
      { type: "progres", progres: { fichier: "interieur", envoyes: 1, total: 2 } },
    ] as const) {
      expect(avancer(repos, e), e.type).toBe(repos);
    }
    const p = avancer(repos, { type: "commander", pays: PAYS });
    expect(avancer(p, { type: "offre", offre: { ...OFFRE, grille: [] } })).toBe(p);
  });
});

// ---- A3 : le parcours à étapes, la frise du suivi ---------------------------

describe("etapeVisible", () => {
  const suite = (p: Parcours, ...es: Parameters<typeof avancer>[1][]) => es.reduce(avancer, p);
  const FRANCE: Pays[] = [{ code: "FR", nom: "France", require_state: false }];

  it("ne montre aucune étape au repos, « Votre livre » pendant la préparation, « Suivi » après un paiement", () => {
    expect(etapeVisible({ etape: "repos" })).toBeNull();
    expect(etapeVisible({ etape: "repos" }, { preparation: true })).toBe("livre");
    expect(etapeVisible({ etape: "repos" }, { suivi: true })).toBe("suivi");
  });

  it("fait correspondre chaque état de la machine à une étape, sans en ajouter un", () => {
    const pays = avancer({ etape: "repos" }, { type: "commander", pays: PAYS });
    expect(etapeVisible(pays)).toBe("livraison");
    // Un seul pays : rien à choisir, la grille se demande, c'est déjà le prix.
    expect(etapeVisible(avancer({ etape: "repos" }, { type: "commander", pays: FRANCE }))).toBe("prix");
    const grille = suite(pays, { type: "offre", offre: OFFRE });
    expect(etapeVisible(grille)).toBe("prix");
    const envoi = suite(grille, { type: "envoyer" });
    expect(etapeVisible(envoi)).toBe("fichiers");
    const confirmation = suite(envoi, { type: "envoye" });
    expect(etapeVisible(confirmation)).toBe("paiement");
    expect(etapeVisible(suite(confirmation, { type: "retour" }))).toBe("paiement");
    const paiement = suite(confirmation, { type: "payer" });
    expect(etapeVisible(paiement)).toBe("paiement");
    expect(etapeVisible(suite(paiement, { type: "ouvert" }))).toBe("paiement");
    expect(etapeVisible(suite(paiement, { type: "recu" }))).toBe("suivi");
    expect(etapeVisible({ etape: "erreur", phrase: "x" })).toBe("paiement");
  });
});

describe("etapesDuParcours", () => {
  const suite = (p: Parcours, ...es: Parameters<typeof avancer>[1][]) => es.reduce(avancer, p);
  const grille = suite({ etape: "repos" }, { type: "commander", pays: PAYS }, { type: "offre", offre: OFFRE });

  it("rend les six étapes dans l'ordre : passées, la courante, futures", () => {
    const pas = etapesDuParcours(grille)!;
    expect(pas.map((x) => x.etape)).toEqual(["livre", "livraison", "prix", "fichiers", "paiement", "suivi"]);
    expect(pas.map((x) => x.etat)).toEqual(["passee", "passee", "courante", "future", "future", "future"]);
    expect(etapesDuParcours({ etape: "repos" })).toBeNull();
  });

  it("n'offre un retour que là où la machine l'accepte : la livraison depuis la grille", () => {
    const pas = etapesDuParcours(grille)!;
    expect(pas.find((x) => x.etape === "livraison")!.retour).toEqual({ type: "changer" });
    expect(avancer(grille, pas.find((x) => x.etape === "livraison")!.retour!)).toMatchObject({ etape: "pays" });
    for (const x of pas.filter((x) => x.etape !== "livraison")) expect(x.retour, x.etape).toBeNull();
    // Les fichiers partis, plus de retour : la machine ne revient pas en arrière.
    const envoi = suite(grille, { type: "envoyer" });
    for (const x of etapesDuParcours(envoi)!) expect(x.retour, x.etape).toBeNull();
    const pret = suite(envoi, { type: "envoye" }, { type: "retour" });
    for (const x of etapesDuParcours(pret)!) expect(x.retour, x.etape).toBeNull();
  });

  it("coche tout jusqu'au suivi", () => {
    const pas = etapesDuParcours({ etape: "repos" }, { suivi: true })!;
    expect(pas.map((x) => x.etat)).toEqual(["passee", "passee", "passee", "passee", "passee", "courante"]);
  });
});

describe("jalonsAtteints", () => {
  it("place la commande sur la frise d'après l'état du relais et le code de Cloudprinter", () => {
    expect(jalonsAtteints(intention("attente_fichiers"))).toBe(0);
    expect(jalonsAtteints(intention("attente_paiement"))).toBe(0);
    expect(jalonsAtteints(intention("payee"))).toBe(1);
    expect(jalonsAtteints(intention("commandee", null))).toBe(1);
    expect(jalonsAtteints(intention("commandee", 10))).toBe(1);
    expect(jalonsAtteints(intention("commandee", 30))).toBe(2);
    expect(jalonsAtteints(intention("commandee", 45))).toBe(2);
    expect(jalonsAtteints(intention("commandee", 100))).toBe(3);
  });

  it("ne pose aucun jalon sur un état inconnu ou hors du chemin", () => {
    for (const etat of ["dans_les_limbes", "annulee", "echec_remboursee", "remboursement_en_cours", "abandonnee", "purgee"]) {
      expect(jalonsAtteints(intention(etat)), etat).toBe(0);
    }
    // Annulée chez Cloudprinter, terminée au sandbox, un code que leur doc ne nomme pas.
    for (const code of [500, 501, 77]) expect(jalonsAtteints(intention("commandee", code)), String(code)).toBe(0);
  });

  it("n'atteint jamais « Livrée » : aucun état ne le dit", () => {
    for (const code of [null, 1, 5, 10, 15, 30, 45, 100, 500, 501]) {
      expect(jalonsAtteints(intention("commandee", code))).toBeLessThan(4);
    }
  });
});

describe("le prix « à partir de », la livraison et la référence", () => {
  it("prend le moins cher de la grille, et rien sans grille", () => {
    expect(prixAPartirDe(OFFRE.grille)).toBe(4600);
    expect(prixAPartirDe([])).toBeNull();
  });

  it("ne dit « en France » que quand le relais n'ouvre que la France", () => {
    expect(livreEnFrance([{ code: "FR", nom: "France", require_state: false }])).toBe(true);
    expect(livreEnFrance(PAYS)).toBe(false);
    expect(livreEnFrance([])).toBe(false);
  });

  it("raccourcit la référence à huit signes", () => {
    expect(referenceCourte("zNRsXsjGDfnOhog10i579Q")).toBe("zNRsXsjG");
    expect(referenceCourte("abc")).toBe("abc");
  });
});

describe("la liste d'attente hors de France", () => {
  afterEach(() => setLangue("en"));
  const FR_SEUL: Pays[] = [{ code: "FR", nom: "France", require_state: false }];

  it("offre les pays sans la France ni ceux que le relais ouvre, triés dans la langue", () => {
    setLangue("fr");
    const l = paysEnAttente([...FR_SEUL, { code: "BE", nom: "Belgique", require_state: false }], "fr");
    const codes = l.map((p) => p.code);
    expect(paysEnAttente(FR_SEUL, "fr")).toHaveLength(248); // ISO 3166-1 : 249 codes moins la France
    expect(codes).not.toContain("FR");
    expect(codes).not.toContain("BE");
    expect(codes).toContain("DE");
    expect(l.find((p) => p.code === "DE")?.nom).toBe("Allemagne");
    expect(new Set(codes).size).toBe(codes.length);
    expect(l.map((p) => p.nom)).toEqual([...l.map((p) => p.nom)].sort((a, b) => a.localeCompare(b, "fr")));
    expect(paysEnAttente(FR_SEUL, "en").find((p) => p.code === "DE")?.nom).toBe("Germany");
  });

  it("juge l'adresse comme le relais : une forme simple, 254 signes", () => {
    expect(emailPlausible(" a@b.fr ")).toBe(true);
    expect(emailPlausible("prenom.nom+x@sous.domaine.org")).toBe(true);
    for (const mauvais of ["", "a", "a@b", "a@b.", "a b@c.fr", "@c.fr", "a@@c.fr", `${"a".repeat(250)}@b.fr`]) {
      expect(emailPlausible(mauvais), mauvais).toBe(false);
    }
  });

  it("n'envoie qu'avec un pays et une adresse, une fois, puis dit fait", () => {
    let a: Attente = { etat: "ferme" };
    a = avancerAttente(a, { type: "envoyer" });
    expect(a).toEqual({ etat: "ferme" });
    a = avancerAttente(a, { type: "ouvrir" });
    expect(a).toEqual({ etat: "saisie", pays: "", email: "" });
    a = avancerAttente(a, { type: "email", email: " a@b.fr " });
    expect(attentePrete(a)).toBe(false);
    expect(avancerAttente(a, { type: "envoyer" })).toBe(a);
    a = avancerAttente(a, { type: "pays", code: "DE" });
    expect(attentePrete(a)).toBe(true);
    a = avancerAttente(a, { type: "envoyer" });
    expect(a).toEqual({ etat: "envoi", pays: "DE", email: "a@b.fr" });
    // un second clic pendant l'envoi ne fait rien
    expect(avancerAttente(a, { type: "envoyer" })).toBe(a);
    expect(avancerAttente(a, { type: "reussi" })).toEqual({ etat: "fait" });
  });

  it("rend la saisie intacte après un échec, et efface le mot dès qu'on corrige", () => {
    let a: Attente = { etat: "envoi", pays: "DE", email: "a@b.fr" };
    a = avancerAttente(a, { type: "echec", mot: "plus_tard" });
    expect(a).toEqual({ etat: "saisie", pays: "DE", email: "a@b.fr", refus: "plus_tard" });
    a = avancerAttente(a, { type: "email", email: "a@c.fr" });
    expect(a).toEqual({ etat: "saisie", pays: "DE", email: "a@c.fr" });
    expect(avancerAttente(a, { type: "fermer" })).toEqual({ etat: "ferme" });
    expect(avancerAttente({ etat: "fait" }, { type: "ouvrir" })).toEqual({ etat: "fait" });
  });

  it("lit le mot du moteur sous toutes ses formes, et ignore le reste", () => {
    expect(motAttente("plus_tard")).toBe("plus_tard");
    expect(motAttente(new Error("pays_ouvert"))).toBe("pays_ouvert");
    expect(motAttente("email")).toBe("email");
    expect(motAttente("langue")).toBe("reseau");
    expect(motAttente(undefined)).toBe("reseau");
  });

  it("dit chaque refus dans les deux langues", () => {
    for (const l of ["fr", "en"] as const) {
      setLangue(l);
      for (const m of ["email", "pays", "pays_ouvert", "plus_tard", "reseau"] as const) {
        expect(phraseAttente(m)).not.toMatch(/^attente\./);
      }
    }
    setLangue("en");
    expect(phraseAttente("plus_tard")).toContain("try again later");
  });
});
