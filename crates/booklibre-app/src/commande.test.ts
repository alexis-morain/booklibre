// La commande, sans DOM : les livres ouverts, le prix, ce que dit chaque état
// et la machine du parcours. Vitest tourne en anglais par défaut : chaque cas
// pose sa langue.

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import {
  type Attente,
  type CommandeVue,
  type LivreOuvert,
  type Parcours,
  type Payee,
  FINITIONS,
  aRelire,
  abandonnable,
  attentePrete,
  avancer,
  avancerAttente,
  bornesInterieures,
  emailPlausible,
  etapeVisible,
  jalonsAtteints,
  livresDuFormat,
  livresPour,
  motAttente,
  nomFinition,
  pageDejaOuverte,
  part,
  paysEnAttente,
  paysOuverts,
  paysPropose,
  phraseAttente,
  phraseCommande,
  phraseErreur,
  type Prix,
  phraseErreurPrix,
  guichetDesPrix,
  phrasePayee,
  prixEnClair,
  refusDePages,
  relaisDe,
  retirable,
  visibles,
} from "./commande";
import { setLangue } from "./i18n";

afterEach(() => setLangue("en"));

const RIGIDE: LivreOuvert = { format: "carre-21", finition: "rigide", pages: { min: 24, max: 300 }, pays: ["FR", "DE"] };
const SOUPLE: LivreOuvert = { format: "carre-21", finition: "souple", pages: { min: 20, max: 300 }, pays: ["FR"] };
const A4: LivreOuvert = { format: "portrait-a4", finition: "souple", pages: { min: 20, max: 300 }, pays: ["ES"] };
const LIVRES = [SOUPLE, RIGIDE, A4];

const commande = (x: Partial<CommandeVue> = {}): CommandeVue => ({
  id: "0123456789abcdef",
  mode: "sandbox",
  date: "2026-12-23",
  format: "carre-21",
  finition: "rigide",
  pays: "FR",
  pages: 48,
  etat: "attente_fichier",
  payable: null,
  commandes: [],
  suite: "deposer",
  ...x,
});
const FIN = "2026-12-24T10:30:00.000Z";
const payee = (etat: string, fichier: Payee["fichier"] = "lu"): Payee => ({ etat, fichier });

describe("ce que le relais ouvre", () => {
  it("aucun relais compilé, une liste vide et des livres ne se confondent pas", () => {
    expect(relaisDe(null)).toEqual({ etat: "absent" });
    expect(relaisDe([])).toEqual({ etat: "injoignable" });
    expect(relaisDe(LIVRES)).toEqual({ etat: "joignable", livres: LIVRES });
  });

  it("n'offre ni une reliure inconnue ni un livre sans pays", () => {
    const inconnue = { ...RIGIDE, finition: "cuir" } as unknown as LivreOuvert;
    expect(relaisDe([inconnue, { ...RIGIDE, pays: [] }])).toEqual({ etat: "injoignable" });
    expect(relaisDe([inconnue, A4])).toEqual({ etat: "joignable", livres: [A4] });
  });

  it("ne garde que le format de l'album, et rien pour un format que personne n'imprime", () => {
    expect(livresDuFormat(relaisDe(LIVRES), "carre-21")).toEqual([SOUPLE, RIGIDE]);
    expect(livresDuFormat(relaisDe(LIVRES), "carre-30")).toEqual([]);
    expect(livresDuFormat({ etat: "injoignable" }, "carre-21")).toEqual([]);
    expect(livresDuFormat(null, "carre-21")).toEqual([]);
  });

  it("les pays viennent des livres, nommés et triés dans la langue", () => {
    expect(paysOuverts(LIVRES, "fr").map((p) => p.nom)).toEqual(["Allemagne", "Espagne", "France"]);
    expect(paysOuverts(LIVRES, "en").map((p) => p.nom)).toEqual(["France", "Germany", "Spain"]);
  });

  it("les reliures d'un pays, la plus courante d'abord", () => {
    expect(livresPour(LIVRES, "FR").map((l) => l.finition)).toEqual(["rigide", "souple"]);
    expect(livresPour(LIVRES, "DE").map((l) => l.finition)).toEqual(["rigide"]);
  });

  it("propose le pays du système s'il est ouvert, le premier sinon", () => {
    const ouverts = [{ code: "DE" }, { code: "FR" }];
    expect(paysPropose(ouverts, "fr-FR")).toBe("FR");
    expect(paysPropose(ouverts, "fr-CA")).toBe("DE");
    expect(paysPropose(ouverts, "fr")).toBe("DE");
    expect(paysPropose([], "fr-FR")).toBe("");
  });

  it("nomme chaque reliure dans les deux langues", () => {
    for (const l of ["fr", "en"] as const) {
      setLangue(l);
      for (const f of FINITIONS) expect(nomFinition(f)).not.toMatch(/^commande\./);
    }
  });
});

describe("les pages", () => {
  it("dit les pages intérieures : deux de moins que le PDF, qui porte la couverture", () => {
    expect(bornesInterieures(RIGIDE)).toEqual({ min: 22, max: 298 });
  });

  it("refuse juste sous et juste au-dessus des bornes, avec le remède", () => {
    setLangue("fr");
    expect(refusDePages(RIGIDE, 22)).toBeNull();
    expect(refusDePages(RIGIDE, 298)).toBeNull();
    expect(refusDePages(RIGIDE, 20)).toContain("fait 20 pages, et cette reliure en demande au moins 22");
    expect(refusDePages(RIGIDE, 300)).toContain("fait 300 pages, et cette reliure en prend au plus 298");
  });
});

describe("le prix", () => {
  const HT = { livre_ht_centimes: 2372, port_ht_centimes: 900 };

  it("est un total estimé quand le relais rend un TTC : la page de paiement a le dernier mot", () => {
    const TTC = { ...HT, prix_ttc_centimes: 3452, tva_pb: 900 };
    setLangue("fr");
    expect(prixEnClair(TTC, "fr")).toEqual({
      principal: "Total estimé : 34,52 €, livraison et TVA comprises",
      detail: "Le montant définitif est celui de la page de paiement.",
    });
    setLangue("en");
    expect(prixEnClair(TTC, "en")).toEqual({
      principal: "Estimated total: €34.52, delivery and VAT included",
      detail: "The final amount is the one on the payment page.",
    });
    // Le montant est celui du relais, jamais refait depuis un taux.
    expect(prixEnClair({ ...TTC, tva_pb: 0 }, "en").principal).toContain("€34.52");
  });

  it("sans TTC, dit les deux montants hors taxes et la TVA à venir : ni total, ni zéro", () => {
    setLangue("fr");
    const { principal, detail } = prixEnClair({ ...HT, prix_ttc_centimes: null, tva_pb: null }, "fr");
    expect(principal).toBe("Livre 23,72 € HT + livraison 9,00 € HT");
    expect(detail).toBe("Ce n’est pas le total : la TVA s’ajoute sur la page de paiement.");
    expect(principal + detail).not.toMatch(/TTC|estimé|(^|\D)0,00|32,72/);
    // Un taux connu n'autorise pas à calculer le total.
    expect(prixEnClair({ ...HT, prix_ttc_centimes: null, tva_pb: 2100 }, "fr").principal).toBe(principal);
    setLangue("en");
    const en = prixEnClair({ ...HT, prix_ttc_centimes: null, tva_pb: null }, "en");
    expect(en.principal).toBe("Book €23.72 + delivery €9.00, excluding VAT");
    expect(en.detail).toBe("This is not the total: VAT is added on the payment page.");
  });
});

describe("les demandes de prix", () => {
  const PRIX = { prix_ttc_centimes: 2839, livre_ht_centimes: 1900, port_ht_centimes: 791, tva_pb: 550 } as Prix;
  beforeEach(() => void vi.useFakeTimers());
  afterEach(() => void vi.useRealTimers());

  it("une seule demande pour une rafale de choix, la dernière", async () => {
    const demander = vi.fn(async (_: string) => PRIX);
    const g = guichetDesPrix(demander);
    const recu = vi.fn();
    g.suivre("FR", recu, recu)();
    g.suivre("DE", recu, recu)();
    g.suivre("ES", recu, recu);
    await vi.advanceTimersByTimeAsync(1000);
    expect(demander.mock.calls).toEqual([["ES"]]);
    expect(recu.mock.calls).toEqual([[PRIX]]);
  });

  it("revenir au même choix, même en vol, ne redemande pas avant une heure", async () => {
    const demander = vi.fn((_: string) => new Promise<Prix>((r) => setTimeout(() => r(PRIX), 5000)));
    const g = guichetDesPrix(demander);
    const parti = vi.fn();
    const recu = vi.fn();
    const quitter = g.suivre("FR", parti, parti);
    await vi.advanceTimersByTimeAsync(1000);
    quitter();
    g.suivre("FR", recu, recu);
    await vi.advanceTimersByTimeAsync(10_000);
    expect(parti).not.toHaveBeenCalled();
    expect(recu.mock.calls).toEqual([[PRIX]]);
    g.suivre("FR", recu, recu);
    await vi.advanceTimersByTimeAsync(0);
    expect(recu).toHaveBeenCalledTimes(2);
    expect(demander).toHaveBeenCalledTimes(1);
    await vi.advanceTimersByTimeAsync(3_600_000);
    g.suivre("FR", recu, recu);
    await vi.advanceTimersByTimeAsync(1000);
    expect(demander).toHaveBeenCalledTimes(2);
  });

  it("un refus ne se redemande jamais seul ; le geste de l'acheteur, si", async () => {
    const demander = vi.fn((_: string): Promise<Prix> => Promise.reject("trop_de_demandes"));
    const g = guichetDesPrix(demander);
    const refus = vi.fn();
    g.suivre("FR", refus, refus);
    await vi.advanceTimersByTimeAsync(30_000);
    g.suivre("FR", refus, refus);
    await vi.advanceTimersByTimeAsync(3_600_000);
    expect(refus.mock.calls).toEqual([["trop_de_demandes"], ["trop_de_demandes"]]);
    expect(demander).toHaveBeenCalledTimes(1);
    g.oublier("FR");
    g.suivre("FR", refus, refus);
    await vi.advanceTimersByTimeAsync(1000);
    expect(demander).toHaveBeenCalledTimes(2);
  });

  it("trop de demandes se dit pour le prix, dans les deux langues, avec le PDF à côté", () => {
    for (const l of ["fr", "en"] as const) {
      setLangue(l);
      const p = phraseErreurPrix("trop_de_demandes");
      expect(p).toContain("PDF");
      expect(p).not.toBe(phraseErreur("trop_de_demandes"));
      expect(phraseErreurPrix("reseau")).toBe(phraseErreur("reseau"));
    }
  });
});

describe("ce que dit une commande", () => {
  const ETATS = [
    commande(),
    commande({ suite: "perdue" }),
    commande({ etat: "fichier_fige", suite: "page" }),
    commande({ etat: "creation_page", suite: null }),
    commande({ etat: "page_ouverte", payable: FIN, suite: "rouvrir" }),
    commande({ etat: "page_ouverte", payable: null, suite: null }),
    commande({ etat: "expiree", suite: null }),
    commande({ etat: "abandonnee", suite: null }),
    commande({ etat: "abandonnee", payable: FIN, suite: null }),
    commande({ etat: "bloquee", suite: null }),
    commande({ etat: "purgee", suite: null }),
    commande({ etat: "un_etat_de_demain", suite: null }),
  ];

  it("ne dit jamais « payée » tant que le relais ne le dit pas", () => {
    for (const l of ["fr", "en"] as const) {
      setLangue(l);
      for (const c of ETATS) {
        const p = phraseCommande(c, l);
        expect(p, c.etat).not.toMatch(/^Payée|^Paid|\{|undefined|commande\.[a-z]/);
      }
    }
  });

  it("attend Peecho jusqu'à l'heure de la page, avec un contact", () => {
    setLangue("fr");
    const p = phraseCommande(ETATS[4], "fr");
    expect(p).toContain("En attente de la confirmation de Peecho");
    expect(p).toContain("24 décembre");
    expect(p).toContain("orders@booklibre.app");
  });

  it("n'envoie chez Peecho qu'une commande qu'on sait payée", () => {
    for (const l of ["fr", "en"] as const) {
      setLangue(l);
      for (const c of ETATS) expect(phraseCommande(c, l), c.etat).not.toContain("peecho.com");
      expect(phraseCommande(commande({ etat: "bloquee", suite: null }), l)).toContain("orders@booklibre.app");
      const payees = [phraseCommande(commande({ etat: "arretee", suite: null }), l), phrasePayee(payee("CANCELLED")), phrasePayee(payee("REFUNDED"))];
      for (const p of payees) expect(p).toContain("support@peecho.com");
    }
  });

  it("sans signal, la preuve d'achat est l'e-mail de Peecho", () => {
    for (const [l, dit] of [["fr", "l’e-mail de Peecho est votre preuve d’achat"], ["en", "Peecho’s email is your proof of purchase"]] as const) {
      setLangue(l);
      for (const k of [3, 5, 6, 7, 9, 10, 11]) expect(phraseCommande(ETATS[k], l), ETATS[k].etat).toContain(dit);
    }
  });

  it("une commande abandonnée dont la page vit encore le dit", () => {
    setLangue("fr");
    expect(phraseCommande(ETATS[8], "fr")).toContain("reste payable jusqu’au 24 décembre");
  });

  it("payée : le fichier en route tant qu'il n'est pas lu, puis ce que fait Peecho", () => {
    setLangue("fr");
    expect(phrasePayee(payee("PAID", "en_attente"))).toBe("Payée, votre fichier est en route vers Peecho.");
    expect(phrasePayee(payee("PAID"))).toBe("Payée, Peecho a votre fichier.");
    expect(phrasePayee(payee("IN_PRODUCTION", "en_attente"))).toBe("En production chez Peecho.");
    expect(phrasePayee(payee("SHIPPED"))).toBe("Expédiée par Peecho.");
    expect(phrasePayee(payee("DELIVERED"))).toBe("Livrée.");
    expect(phrasePayee(payee("CANCELLED", "en_attente"))).toContain("Annulée par Peecho");
    expect(phrasePayee(payee("REFUNDED"))).toContain("Remboursée par Peecho");
    expect(phrasePayee(payee("ON_HOLD", null))).toBe("Payée, en cours chez Peecho.");
  });

  it("la frise suit, et s'efface sur une commande annulée", () => {
    const n = ["PAID", "ON_HOLD", "IN_PRODUCTION", "SHIPPED", "DELIVERED", "CANCELLED", "REFUNDED"];
    expect(n.map((e) => jalonsAtteints(payee(e)))).toEqual([1, 1, 2, 3, 4, 0, 0]);
  });
});

describe("les gestes d'une commande", () => {
  it("s'abandonne avant tout paiement, et seulement là", () => {
    const oui = ["attente_fichier", "fichier_fige", "page_ouverte"];
    for (const etat of [...oui, "creation_page", "commandee", "terminee", "expiree", "abandonnee", "bloquee"]) {
      expect(abandonnable(commande({ etat })), etat).toBe(oui.includes(etat));
    }
  });

  it("ne se retire que quand plus rien ne peut arriver", () => {
    expect(retirable(commande({ etat: "terminee" }))).toBe(true);
    expect(retirable(commande({ etat: "abandonnee" }))).toBe(true);
    expect(retirable(commande({ etat: "abandonnee", payable: FIN }))).toBe(false);
    expect(retirable(commande({ etat: "commandee" }))).toBe(false);
    expect(retirable(commande())).toBe(false);
  });

  it("se relit tant que sa page est payable ou que son fichier est en route", () => {
    const l = [
      commande({ id: "a" }),
      commande({ id: "b", etat: "page_ouverte", payable: FIN }),
      commande({ id: "c", etat: "abandonnee", payable: FIN }),
      commande({ id: "d", etat: "commandee", commandes: [payee("PAID", "en_attente")] }),
      commande({ id: "e", etat: "commandee", commandes: [payee("SHIPPED")] }),
    ];
    expect(aRelire(l)).toEqual(["b", "c", "d"]);
    expect(visibles(l, "b").map((c) => c.id)).toEqual(["a", "c", "d", "e"]);
  });

  it("la part envoyée reste entre 0 et 1", () => {
    expect(part({ envoyes: 0, total: 0 })).toBe(0);
    expect(part({ envoyes: 5, total: 10 })).toBe(0.5);
    expect(part({ envoyes: 11, total: 10 })).toBe(1);
  });
});

describe("les refus", () => {
  it("se disent en phrases, même un mot inconnu", () => {
    for (const l of ["fr", "en"] as const) {
      setLangue(l);
      for (const mot of ["reseau", "livre_ferme", "essais_epuises", "adresse_refusee", "constructor", "HTTP 500 <html>"]) {
        const p = phraseErreur(new Error(mot));
        expect(p, mot).not.toContain(mot);
        expect(p, mot).toMatch(/\.$/);
      }
    }
  });

  it("une page déjà ouverte se reconnaît sous ses deux formes", () => {
    expect(pageDejaOuverte("page_deja_ouverte")).toBe(true);
    expect(pageDejaOuverte(new Error("page_deja_ouverte"))).toBe(true);
    expect(pageDejaOuverte("reseau")).toBe(false);
  });
});

describe("le parcours", () => {
  const depart = avancer({ etape: "repos" }, { type: "commander", livres: LIVRES, pays: "FR" });

  it("va du pays à la commande, une étape à la fois", () => {
    expect(depart).toEqual({ etape: "livraison", pays: "FR", finition: "rigide" });
    let p: Parcours = avancer(depart, { type: "finition", finition: "souple" });
    p = avancer(p, { type: "preparer" });
    expect(p).toEqual({ etape: "preparation", pays: "FR", finition: "souple" });
    p = avancer(p, { type: "prepare" });
    expect(p.etape).toBe("verification");
    p = avancer(p, { type: "creee", id: "x" });
    expect(p).toEqual({ etape: "commande", id: "x" });
    expect(avancer(p, { type: "fermer" })).toEqual({ etape: "repos" });
  });

  it("change de reliure quand le pays ne reçoit pas celle qu'on avait", () => {
    const souple = avancer(depart, { type: "finition", finition: "souple" });
    expect(avancer(souple, { type: "pays", livres: LIVRES, code: "DE" })).toEqual({
      etape: "livraison",
      pays: "DE",
      finition: "rigide",
    });
    expect(avancer(souple, { type: "pays", livres: LIVRES, code: "XX" })).toBe(souple);
  });

  it("ignore un événement en retard, et ne se ferme pas pendant la préparation", () => {
    expect(avancer(depart, { type: "prepare" })).toBe(depart);
    expect(avancer(depart, { type: "creee", id: "x" })).toBe(depart);
    const prep = avancer(depart, { type: "preparer" });
    expect(avancer(prep, { type: "fermer" })).toBe(prep);
    expect(avancer(prep, { type: "revenir" })).toEqual(depart);
    expect(avancer({ etape: "repos" }, { type: "commander", livres: [], pays: "FR" })).toEqual({ etape: "repos" });
  });

  it("reste au paiement jusqu'à ce que le relais dise la commande payée", () => {
    const p: Parcours = { etape: "commande", id: "x" };
    expect(etapeVisible({ etape: "repos" }, null)).toBeNull();
    expect(etapeVisible(p, commande({ etat: "page_ouverte", payable: FIN }))).toBe("paiement");
    expect(etapeVisible(p, commande({ etat: "commandee", commandes: [payee("PAID", "en_attente")] }))).toBe("suivi");
  });
});

describe("la liste d'attente", () => {
  afterEach(() => setLangue("en"));
  const FR_SEUL = [{ code: "FR" }];

  it("offre les pays sans la France ni ceux que le relais ouvre, triés dans la langue", () => {
    setLangue("fr");
    const l = paysEnAttente([...FR_SEUL, { code: "BE" }], "fr");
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
