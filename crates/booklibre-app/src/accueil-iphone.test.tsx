// Les trois onglets de l'iPhone (i4a) : la liste, les commandes, le compte. En
// rendu statique, plus la logique pure qui les nourrit.

import { renderToStaticMarkup } from "react-dom/server";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { ListeAlbums, mesurer, phraseDedans, phraseEffacement, phrasePhotos, quand } from "./AccueilListe";
import type { LigneAccueil } from "./bridge";
import type { CommandeVue } from "./commande";
import { CommandesIphoneVue, SuiviIphoneVue, terminee } from "./CommandesIphone";
import { CompteIphone } from "./CompteIphone";
import { setLangue } from "./i18n";
import { ongletVoisin, OngletsIphone } from "./OngletsIphone";
import { cleDeLaPremiere, coupeDeLaPremiere } from "./premieres";

beforeEach(() => setLangue("fr"));
afterEach(() => setLangue("en"));

/** Les espaces insécables d'`Intl` changent d'une version d'ICU à l'autre. */
const plat = (s: string) => s.replace(/[\u00a0\u202f]/g, " ");

const ligne = (p: Partial<LigneAccueil> = {}): LigneAccueil => ({
  id: "a",
  dossier: "/a",
  titre: "Kyoto",
  format: [210, 210],
  pages: 48,
  photos: 89,
  fond: null,
  modifie: 1_766_500_000,
  vignette: true,
  probleme: null,
  ...p,
});
const liste = (lignes: LigneAccueil[]) =>
  plat(renderToStaticMarkup(<ListeAlbums lignes={lignes} onOuvrir={() => {}} onSupprime={() => {}} />));

describe("les nombres et les dates", () => {
  it("s'accordent et se séparent comme dans la langue", () => {
    expect([0, 1, 2, 1284].map((n) => plat(phrasePhotos(n)))).toEqual([
      "0 photo",
      "1 photo",
      "2 photos",
      "1 284 photos",
    ]);
    setLangue("en");
    expect([0, 1, 1284].map(phrasePhotos)).toEqual(["0 photos", "1 photo", "1,284 photos"]);
  });

  it("comptent les jours du calendrier, pas des tranches de 24 heures", () => {
    const maintenant = new Date(2026, 11, 24, 0, 30).getTime();
    const le = (...d: [number, number, number, number]) => new Date(...d).getTime() / 1000;
    expect(quand(le(2026, 11, 24, 0), maintenant)).toBe("aujourd’hui");
    expect(quand(le(2026, 11, 23, 23), maintenant)).toBe("hier");
    expect(plat(quand(le(2026, 11, 18, 12), maintenant))).toBe("il y a 6 jours");
    expect(quand(le(2026, 11, 17, 12), maintenant)).toBe("17 décembre 2026");
    // Une horloge en avance donne une date, jamais « dans 2 jours ».
    expect(quand(le(2026, 11, 26, 12), maintenant)).toBe("26 décembre 2026");
  });

  it("disent ce qui s'efface, copies comprises", () => {
    expect(phraseEffacement({ copies: 0, octets: 0, dedans: 0 })).toContain("restent sur l’iPhone");
    expect(plat(phraseEffacement({ copies: 1, octets: 20_000, dedans: 0 }))).toContain("La copie de 1 photo faite pour lui s’efface aussi (1 Mo)");
    expect(plat(phraseEffacement({ copies: 1284, octets: 3.24e9, dedans: 0 }))).toContain("1 284 photos faites pour lui s’effacent aussi (3,2 Go)");
  });
});

describe("la confirmation de suppression", () => {
  it("dit qu'un autre album est rangé dedans, au lieu de l'emporter", () => {
    setLangue("fr");
    const e = { copies: 0, octets: 0 };
    expect(phraseDedans({ ...e, dedans: 0 })).toBeNull();
    expect(phraseDedans({ ...e, dedans: 1 })).toContain("Un autre album");
    expect(phraseDedans({ ...e, dedans: 3 })).toContain("3 autres albums");
  });

  it("n'écoute plus la mesure d'un album qu'on a lâché", async () => {
    const dits: string[] = [];
    const rendre: Record<string, (copies: number) => void> = {};
    const demande = (id: string) =>
      new Promise<{ copies: number; octets: number; dedans: number }>((r) => {
        rendre[id] = (copies) => r({ copies, octets: 0, dedans: 0 });
      });
    const lacher = mesurer("a", (e) => dits.push(`a${e.copies}`), () => dits.push("a raté"), demande);
    lacher();
    mesurer("b", (e) => dits.push(`b${e.copies}`), () => dits.push("b raté"), demande);
    rendre.b(2);
    rendre.a(1);
    await new Promise((r) => setTimeout(r));
    expect(dits).toEqual(["b2"]);
  });
});

describe("la première gardée", () => {
  it("se refait quand l'album change ou quand sa vignette arrive", () => {
    const cles = [ligne(), ligne({ modifie: 2 }), ligne({ vignette: false })].map(cleDeLaPremiere);
    expect(new Set(cles).size).toBe(3);
  });
});

describe("la liste des albums", () => {
  it("met le premier en grand et ne donne le compte des photos qu'à lui", () => {
    const html = liste([ligne(), ligne({ id: "b", titre: "Corse", photos: 12 })]);
    expect(html.match(/iphone-rang honneur/g)).toHaveLength(1);
    expect(html).toContain("89 photos");
    expect(html).not.toContain("12 photos");
  });

  it("un album illisible en tête laisse l'honneur au premier qui s'ouvre", () => {
    const html = liste([ligne({ id: "a", probleme: "x" }), ligne({ id: "b" }), ligne({ id: "c" })]);
    expect(html.match(/<li class="[^"]*"/g)).toEqual([
      '<li class="iphone-rang"',
      '<li class="iphone-rang honneur"',
      '<li class="iphone-rang"',
    ]);
  });

  it("donne à chaque titre son sens de lecture et nomme son bouton", () => {
    const html = liste([ligne({ titre: "رحلة" }), ligne({ id: "b", titre: "" })]);
    expect(html.match(/dir="auto"/g)).toHaveLength(2);
    expect(html).toContain('aria-label="Actions pour رحلة"');
    expect(html).not.toContain('aria-label="Actions pour "');
  });

  it("garde un album illisible : il ne s'ouvre pas, il se supprime", () => {
    const html = liste([ligne({ probleme: "illisible", format: null })]);
    expect(html).toContain("Cet album ne s’ouvre pas");
    expect(html).toMatch(/class="iphone-rang-ouvrir" disabled=""/);
    expect(html).toContain("Supprimer…");
    expect(html).not.toContain("honneur");
  });
});

it("la première se coupe à sa taille finie, quel que soit le fond perdu", () => {
  const c = coupeDeLaPremiere([216, 303], [210, 297]);
  expect(c.w * 216).toBeCloseTo(210);
  expect(c.h * 303).toBeCloseTo(297);
  expect(c.x * 216).toBeCloseTo(3);
  expect(c.y * 303).toBeCloseTo(3);
  expect(coupeDeLaPremiere([210, 210], [210, 210])).toEqual({ x: 0, y: 0, w: 1, h: 1 });
});

describe("la barre d'onglets", () => {
  it("se parcourt aux flèches, en boucle, et laisse les autres touches", () => {
    expect(ongletVoisin("albums", "ArrowRight")).toBe("commandes");
    expect(ongletVoisin("albums", "ArrowLeft")).toBe("compte");
    expect(ongletVoisin("compte", "ArrowRight")).toBe("albums");
    expect(ongletVoisin("commandes", "Home")).toBe("albums");
    expect(ongletVoisin("commandes", "End")).toBe("compte");
    expect(ongletVoisin("commandes", "Enter")).toBeNull();
  });

  it("n'a qu'un onglet choisi et un seul arrêt de tabulation", () => {
    const html = renderToStaticMarkup(<OngletsIphone actif="commandes" onChoisir={() => {}} />);
    expect(html.match(/role="tab"/g)).toHaveLength(3);
    expect(html.match(/aria-selected="true"/g)).toHaveLength(1);
    expect(html.match(/tabindex="0"/gi)).toHaveLength(1);
  });
});

describe("les commandes", () => {
  const c = (etat: string, ...payees: string[]): CommandeVue => ({
    id: etat,
    mode: "reel",
    date: "2026-12-20",
    format: "carre-21",
    finition: "rigide",
    pays: "FR",
    pages: 48,
    etat,
    payable: null,
    commandes: payees.map((p) => ({ etat: p, fichier: "lu" })),
    suite: null,
  });
  const vue = (commandes: CommandeVue[] | null, panne = false) =>
    renderToStaticMarkup(
      <CommandesIphoneVue commandes={commandes} panne={panne} onglets={null} onAlbums={() => {}} onOuvrir={() => {}} />,
    );

  it("sont finies quand plus rien ne peut leur arriver, et un état inconnu ne l'est pas", () => {
    expect(["terminee", "arretee", "purgee", "expiree", "abandonnee"].map((e) => terminee(c(e)))).toEqual(Array(5).fill(true));
    expect(["DELIVERED", "CANCELLED", "REFUNDED"].map((p) => terminee(c("payee", p)))).toEqual([true, true, true]);
    expect(["PAID", "IN_PRODUCTION", "SHIPPED", "INEDIT"].map((p) => terminee(c("payee", p)))).toEqual(Array(4).fill(false));
    // Deux paiements, un seul livré ; une page encore payable ; un état inconnu.
    expect(terminee(c("payee", "DELIVERED", "PAID"))).toBe(false);
    expect(terminee({ ...c("abandonnee"), payable: "2026-12-24T10:30:00.000Z" })).toBe(false);
    expect(terminee(c("inedit"))).toBe(false);
    // Le relais ne la suit plus, même restée à « expédiée ».
    expect(terminee(c("terminee", "SHIPPED"))).toBe(true);
  });

  it("absentes, mènent aux albums ; pas encore lues, ne disent rien", () => {
    expect(vue([])).toContain("Voir mes albums");
    expect(vue(null)).not.toContain("Aucune commande");
    // Une panne n'est pas « aucune commande ».
    expect(vue([], true)).not.toContain("Aucune commande");
    expect(vue([], true)).toContain('role="alert"');
  });

  it("se rangent en deux sections, une section vide n'existe pas", () => {
    const deux = vue([c("payee", "PAID"), c("abandonnee")]);
    expect(deux.indexOf("En cours")).toBeGreaterThan(-1);
    expect(deux.indexOf("Terminées")).toBeGreaterThan(deux.indexOf("En cours"));
    expect(vue([c("payee", "PAID")])).not.toContain("Terminées");
    expect(vue([c("payee", "PAID")])).toContain("depuis cet iPhone");
  });

  it("tiennent chacune en une ligne qui s'ouvre, sans geste, avec l'état de Peecho", () => {
    const html = vue([{ ...c("page_ouverte"), suite: "page" }, c("payee", "SHIPPED"), c("terminee")]);
    expect(html.match(/<button/g)).toHaveLength(3);
    expect(html).not.toContain("Abandonner");
    expect(html).toContain("Expédiée par Peecho");
  });

  it("s'ouvrent sur leur suivi : la frise d'une payée, les gestes de celle qui attend", () => {
    const rien = () => undefined;
    const suivi = (x: CommandeVue, occupe: string | null = null) =>
      renderToStaticMarkup(
        <SuiviIphoneVue
          c={x}
          panne={false}
          gestes={{ occupe, envoi: null, erreur: null, continuer: rien, abandonner: rien, retirer: async () => true }}
          onglets={<nav>onglets</nav>}
          onRetour={rien}
        />,
      );
    const payee = suivi(c("payee", "IN_PRODUCTION"));
    expect(payee.match(/class="jalon-point"/g)).toHaveLength(4);
    expect(payee.match(/ atteint/g)).toHaveLength(2);
    expect(payee).toContain("orders@booklibre.app");
    const attente = suivi({ ...c("page_ouverte"), suite: "page" });
    expect(attente).not.toContain("jalons");
    expect(attente).toContain("commandes-gestes");
    // Un envoi en cours ne se quitte pas : la page de paiement s'ouvre ici.
    expect(attente).toContain("onglets</nav>");
    expect(attente).toContain("iphone-retour");
    const envoi = suivi({ ...c("attente_fichier"), suite: "deposer" }, "Envoi");
    expect(envoi).not.toContain("onglets</nav>");
    expect(envoi).not.toContain("iphone-retour");
  });
});

it("le compte ne promet ni synchronisation ni e-mail", () => {
  for (const lang of ["fr", "en"] as const) {
    setLangue(lang);
    const html = renderToStaticMarkup(<CompteIphone onglets={null} onPanneau={() => {}} onPresentation={() => {}} onOuvrir={() => {}} onRecu={() => {}} />);
    expect(html).not.toMatch(/synchro|sync|e-mail|<input/i);
    expect(html.match(/aria-checked="true"/g)).toHaveLength(1);
    // Aucune clé brute : une phrase manquante se verrait ici.
    expect(html).not.toContain("iphone.compte.");
  }
});
