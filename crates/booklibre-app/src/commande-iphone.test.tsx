// Commander depuis l'iPhone : ce que l'écran retient, ce qu'il grise, l'envoi
// qui reprend au retour, et aucun mot d'ordinateur.

import { renderToStaticMarkup } from "react-dom/server";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Album } from "./album";
import type { Defaut, Preparation, PrevolReport } from "./bridge";
import type { CommandeVue, LivreOuvert } from "./commande";
import { CommandeOuverteVue, LivraisonVue, VerificationVue } from "./CommanderIphone";
import {
  envoyerEnReprenant,
  phraseErreurIphone,
  refusIphone,
  phrasePreparation,
  relireCommande,
  retenirCommande,
} from "./commande-iphone";
import { DESTINATIONS } from "./envoi";
import { phraseSurIphone } from "./export-iphone";
import { type Cle, setLangue, t } from "./i18n";

beforeEach(() => setLangue("fr"));
afterEach(() => setLangue("en"));

const ORDINATEUR = /\bMac\b|ordinateur|computer|navigateur|browser|clic|click|menu/i;
const rien = () => {};
const cta = (html: string) => html.match(/<button class="iphone-cta"[^>]*>/)?.[0] ?? "";

const album = {
  version: 8,
  title: "Corse",
  trim_mm: { w: 210, h: 210 },
  bleed_mm: 3,
  spreads: Array.from({ length: 24 }, () => ({ template: "vide", slots: [] })),
} as unknown as Album;
const livre = (finition: LivreOuvert["finition"], min = 24, max = 200): LivreOuvert => ({
  format: "carre-21",
  finition,
  pages: { min, max },
  pays: ["FR", "BE"],
});
const vert = { ok: true, defauts: [], acquittement: [] } as unknown as PrevolReport;
const prix = {
  prix: { prix_ttc_centimes: 5120, livre_ht_centimes: 0, port_ht_centimes: 0, tva_pb: 2000 },
  erreur: null,
};

describe("la livraison", () => {
  const rendre = (p: Partial<Parameters<typeof LivraisonVue>[0]> = {}) =>
    renderToStaticMarkup(
      <LivraisonVue
        album={album}
        mode="sandbox"
        erreur={null}
        panne={null}
        etat={{
          quoi: "choix",
          livres: [livre("rigide"), livre("souple")],
          pays: "FR",
          finition: "rigide",
        }}
        refus={null}
        report={vert}
        prix={prix}
        retiree={null}
        onAlbum={rien}
        onSonder={rien}
        onReessayer={rien}
        onPays={rien}
        onFinition={rien}
        onVoir={rien}
      onRetoucher={rien}
        onRetirer={rien}
        onRemettre={rien}
        onPreparer={rien}
        {...p}
      />,
    );

  it("montre le pays, les reliures, le prix du relais et qui vend", () => {
    const html = rendre();
    expect(html).toContain("Belgique");
    expect(html.match(/type="radio"/g)).toHaveLength(2);
    expect(html).toContain("51,20 €");
    expect(html).toContain("Peecho");
    expect(cta(html)).not.toContain("disabled");
    expect(html).not.toMatch(ORDINATEUR);
  });

  it("dit la version d'essai, et seulement elle", () => {
    expect(rendre()).toContain("la commande est un test");
    expect(rendre({ mode: "reel" })).not.toContain("la commande est un test");
  });

  it("n'avance ni sans prix, ni sans contrôle vert, ni avec trop peu de pages", () => {
    expect(cta(rendre({ prix: null }))).toContain("disabled");
    expect(cta(rendre({ report: null }))).toContain("disabled");
    expect(cta(rendre({ report: { ...vert, ok: false } }))).toContain("disabled");
    expect(cta(rendre({ refus: "trop court" }))).toContain("disabled");
  });

  it("sans relais, se relance ; format fermé, le dit sans bouton mort", () => {
    const muet = rendre({ etat: { quoi: "injoignable", sonde: false } });
    expect(muet).toContain('role="alert"');
    expect(cta(muet)).not.toContain("disabled");
    const ferme = rendre({ etat: { quoi: "format" } });
    expect(ferme).toContain("Exportez le PDF");
    expect(cta(ferme)).toBe("");
  });
});

describe("la vérification", () => {
  const preparation = (acquittement: object[] = [], porte = true) =>
    ({
      dossier: "d",
      fichiers: ["a.pdf"],
      rapport: { ...vert, acquittement },
      dos: { porte, texte: "Corse", fond: "#fff", encre: "#000" },
    }) as unknown as Preparation;
  const rendre = (p: Partial<Parameters<typeof VerificationVue>[0]> = {}) =>
    renderToStaticMarkup(
      <VerificationVue
        album={album}
        mode="sandbox"
        pays="FR"
        finition="rigide"
        prix={prix}
        preparation={preparation()}
        dos="Corse"
        refusDos={null}
        acquitte={false}
        g={{ occupe: null, envoi: null, erreur: null }}
        onDos={rien}
        onAcquitte={rien}
        onRetour={rien}
        onCommander={rien}
        {...p}
      />,
    );

  it("redit le livre, qui vend, ce qui part et quand", () => {
    const html = rendre();
    for (const dit of ["Carré 21, 48 pages", "Couverture rigide", "France", "51,20 €", "vous vend ce livre", "dès l’ouverture"])
      expect(html).toContain(dit);
    expect(html).not.toMatch(ORDINATEUR);
    expect(cta(html)).not.toContain("disabled");
  });

  it("demande la case des pages sous le plancher", () => {
    const p = preparation([{ fichier: "interieur", page: 3, ppi: 180 }]);
    expect(cta(rendre({ preparation: p }))).toContain("disabled");
    expect(cta(rendre({ preparation: p, acquitte: true }))).not.toContain("disabled");
  });

  it("refuse un dos trop long, et n'en demande pas à un livre mince", () => {
    expect(cta(rendre({ refusDos: "longueur" }))).toContain("disabled");
    expect(rendre({ preparation: preparation([], false) })).not.toContain('type="text"');
  });

  it("n'ouvre pas deux commandes d'un double toucher", () => {
    const html = rendre({ g: { occupe: "Création…", envoi: null, erreur: null } });
    expect(cta(html)).toContain("disabled");
    expect(html).not.toContain("iphone-retour");
  });
});

describe("la commande créée", () => {
  const c: CommandeVue = {
    id: "0123456789abcdef",
    mode: "sandbox",
    date: "2026-12-24",
    format: "carre-21",
    finition: "rigide",
    pays: "FR",
    pages: 48,
    etat: "fichier_fige",
    payable: null,
    commandes: [],
    suite: "page",
  };
  const rendre = (p: object = {}, commande: CommandeVue | null = c) =>
    renderToStaticMarkup(
      <CommandeOuverteVue
        commande={commande}
        lue
        g={{ occupe: null, envoi: null, erreur: null, continuer: () => undefined, abandonner: () => undefined, retirer: async () => true, ...p }}
        onAlbum={rien}
      />,
    );

  it("montre l'envoi en octets, et demande de rester", () => {
    const html = rendre({ envoi: { id: c.id, progres: { envoyes: 25e6, total: 50e6 } } });
    expect(html).toContain('aria-valuenow="50"');
    expect(html).toContain("Gardez Booklibre à l’écran");
    expect(html).not.toContain("iphone-retour");
  });

  it("offre le geste que le moteur donne, et le suivi une fois payée", () => {
    expect(rendre()).toContain("Ouvrir la page de paiement");
    const payee = { ...c, etat: "payee", suite: null, commandes: [{ etat: "SHIPPED", fichier: "lu" as const }] };
    const html = rendre({}, payee);
    expect(html).toContain('class="jalons"');
    expect(html).not.toContain("Ouvrir la page de paiement");
  });

  it("disparue, elle le dit", () => {
    expect(rendre({}, null)).toContain("n’est plus sur cet iPhone");
  });
});

/** Une page que le test quitte et rouvre. */
function fausse() {
  const page = Object.assign(new EventTarget(), { hidden: false });
  return {
    page: page as unknown as Document,
    cacher: (h: boolean) => {
      page.hidden = h;
      page.dispatchEvent(new Event("visibilitychange"));
    },
  };
}
const attendre = () => new Promise((r) => setTimeout(r, 0));

describe("l'envoi", () => {
  it("coupé pendant qu'on avait quitté l'app, repart au retour et pas avant", async () => {
    const { page, cacher } = fausse();
    const envoyer = vi.fn(async () => {
      if (envoyer.mock.calls.length > 1) return;
      cacher(true);
      throw "reseau";
    });
    const fini = envoyerEnReprenant(envoyer, page);
    await attendre();
    expect(envoyer).toHaveBeenCalledTimes(1);
    cacher(false);
    await fini;
    expect(envoyer).toHaveBeenCalledTimes(2);
  });

  it("repart aussi si l'échec arrive après le retour", async () => {
    const { page, cacher } = fausse();
    const envoyer = vi.fn(async () => {
      if (envoyer.mock.calls.length > 1) return;
      cacher(true);
      cacher(false);
      throw "depot";
    });
    await envoyerEnReprenant(envoyer, page);
    expect(envoyer).toHaveBeenCalledTimes(2);
  });

  it("coupé app ouverte, ou refusé, il le dit sans recommencer", async () => {
    const { page, cacher } = fausse();
    const coupe = vi.fn().mockRejectedValue("reseau");
    await expect(envoyerEnReprenant(coupe, page)).rejects.toBe("reseau");
    expect(coupe).toHaveBeenCalledTimes(1);
    const refuse = vi.fn(async () => {
      cacher(true);
      throw "depot_perdu";
    });
    await expect(envoyerEnReprenant(refuse, page)).rejects.toBe("depot_perdu");
  });
});

describe("la page rechargée par iOS", () => {
  it("retrouve ses choix, sa préparation et son envoi, jamais n'importe quoi", () => {
    const m = new Map<string, string>();
    const s = {
      getItem: (k: string) => m.get(k) ?? null,
      setItem: (k: string, v: string) => void m.set(k, v),
      removeItem: (k: string) => void m.delete(k),
    };
    retenirCommande({ album: "/a", pays: "FR", finition: "rigide", jeton: "j" }, s);
    expect(relireCommande(s)).toMatchObject({ album: "/a", pays: "FR", finition: "rigide", jeton: "j", envoi: false });
    retenirCommande({ album: "/a", jeton: "j", creation: true }, s);
    expect(relireCommande(s)).toMatchObject({ jeton: "j", creation: true });
    retenirCommande({ album: "/a", id: "x", envoi: true }, s);
    expect(relireCommande(s)).toMatchObject({ id: "x", envoi: true });
    s.setItem("iphone.commande", '{"album":"/a","finition":"cuir"}');
    expect(relireCommande(s)?.finition).toBeUndefined();
    s.setItem("iphone.commande", "{");
    expect(relireCommande(s)).toBeNull();
    retenirCommande(null, s);
    expect(relireCommande(s)).toBeNull();
  });
});

describe("les phrases", () => {
  it("ne renvoient jamais à un geste d'ordinateur, ni à un ancien prestataire", () => {
    const l = livre("rigide", 26, 42);
    for (const langue of ["fr", "en"] as const) {
      setLangue(langue);
      const dites = [
        refusIphone(l, 10)!,
        refusIphone(l, 60)!,
        phraseErreurIphone("navigateur"),
        ...(["page", "remplacer", "envoi.note", "preparation.note", "essai", "format"] as const).map((x) =>
          t(`iphone.commande.${x}` as Cle),
        ),
        ...["fichier_perime", "format_sans_produit", "pagination", "imposition"].map((regle) =>
          phraseSurIphone({ regle, cause: "", remede: "", bloquant: true } as unknown as Defaut),
        ),
      ];
      for (const dit of dites) expect(dit).not.toMatch(/Stripe|Cloudprinter/i);
      for (const dit of dites) expect(dit).not.toMatch(ORDINATEUR);
    }
  });
  it("sans bouton à côté, aucune règle du contrôle ne demande une retouche", () => {
    const RETOUCHE =
      /disposition|raccourcissez|réduisez|glissez|rentrez|déplacez|cochez|supprimez|choisissez-en une(?! autre, ou composez)|layout|shorten|smaller, or|slide|bring it|\bmove it|\btick\b|delete|remove the|choose one/i;
    // Ces deux-là ne visent que d'autres imprimeurs que ceux de l'iPhone.
    const regles = Object.keys(DESTINATIONS).filter((r) => r !== "conformite" && r !== "espace");
    for (const langue of ["fr", "en"] as const) {
      setLangue(langue);
      for (const regle of regles) {
        const dit = phraseSurIphone({ regle, cause: "", remede: "", bloquant: true } as unknown as Defaut);
        expect(dit, regle).not.toBe("");
        expect(dit, regle).not.toMatch(RETOUCHE);
        expect(dit, regle).not.toMatch(ORDINATEUR);
      }
    }
  });
  it("un envoi en cours donne la vraie raison du refus", () => {
    expect(phrasePreparation("envoi_en_cours")).toContain("en train de partir");
    expect(phrasePreparation("disque")).toContain("n’a pas pu être préparé");
  });
  it("les bornes de pages sont celles du livre qu'on feuillette", () => {
    const l = livre("rigide", 26, 42);
    expect(refusIphone(l, 24)).toBeNull();
    expect(refusIphone(l, 40)).toBeNull();
    expect(refusIphone(l, 23)).toContain("24");
  });
});
