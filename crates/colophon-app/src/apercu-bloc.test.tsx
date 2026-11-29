// « Partager un aperçu » dans Envoi, rendu sans navigateur : les cinq états
// (rien, en cours, en ligne, géré ailleurs, erreur), le consentement d'avant
// la première publication (A23), et ce que l'écran ne montre jamais.

import { renderToStaticMarkup } from "react-dom/server";
import { afterEach, describe, expect, it } from "vitest";
import { ApercuBloc } from "./ApercuBloc";
import type { Panneau } from "./apercu";
import { Lang, setLangue } from "./i18n";
import type { ApercuControle } from "./useApercu";

afterEach(() => setLangue("en"));

const ID = "0123456789abcdef0123456789abcdef";
const URL = `https://share-sandbox.booklibre.app/${ID}`;
const DATE = "2026-12-28T10:00:00.000Z";

const controle = (panneau: Panneau, extra: Partial<ApercuControle> = {}): ApercuControle => ({
  panneau,
  planches: 32,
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
  ...extra,
});

const rendu = (lang: Lang, c: ApercuControle) => {
  setLangue(lang);
  return renderToStaticMarkup(<ApercuBloc c={c} />);
};

const texte = (html: string) =>
  html
    .replace(/<[^>]+>/g, " ")
    .replace(/&#x27;|&#39;/g, "'")
    .replace(/&amp;/g, "&")
    .replace(/\s+/g, " ");

const AUCUN = { genre: "aucun" } as const;
const EN_LIGNE: Panneau = { genre: "gere", url: URL, expire_le: DATE, injoignable: false };
const AILLEURS: Panneau = { genre: "ailleurs", url: URL, expire_le: DATE };

describe("avant la première publication (A23)", () => {
  it("dit qui verra quoi, où, combien de temps, et ce que supprimer ne défait pas (français)", () => {
    const t = texte(rendu("fr", controle(AUCUN)));
    expect(t).toContain("Toute personne qui a le lien verra ces 32 planches, légendes, dates et lieux compris.");
    expect(t).toContain("notre hébergeur, Cloudflare");
    expect(t).toContain("30 jours");
    expect(t).toContain("pas la copie que quelqu’un a déjà vue");
    expect(t).toContain("Aucune photo d’origine ne part");
    expect(t).toContain("Partager un aperçu");
  });

  it("le dit aussi en anglais", () => {
    const t = texte(rendu("en", controle(AUCUN)));
    expect(t).toContain("Anyone who has the link will see these 32 spreads, captions, dates and places included.");
    expect(t).toContain("Cloudflare");
    expect(t).toContain("30 days");
    expect(t).toContain("not a copy someone has already seen");
  });

  it("ne promet rien sur l'Europe : l'emplacement du bucket est automatique", () => {
    for (const l of ["fr", "en"] as const) expect(texte(rendu(l, controle(AUCUN)))).not.toMatch(/Europe/i);
  });

  it("le bouton est secondaire, jamais l'action principale de l'écran", () => {
    const html = rendu("fr", controle(AUCUN));
    expect(html).toMatch(/<button type="button" class="btn-second"[^>]*>Partager un aperçu<\/button>/);
    expect(html).not.toContain('class="cta"');
  });

  it("grise le bouton et dit pourquoi au-delà de 120 planches", () => {
    const html = rendu("fr", controle(AUCUN, { tropDePlanches: true, planches: 130 }));
    expect(html).toMatch(/<button[^>]*class="btn-second"[^>]*disabled=""[^>]*aria-describedby="apercu-trop"/);
    expect(texte(html)).toContain("au plus 120 planches");
  });

  it("dit que l'aperçu n'existe plus quand le serveur l'a oublié", () => {
    expect(texte(rendu("fr", controle(AUCUN, { avis: "apercu.disparu" })))).toContain("expiré ou il a été supprimé");
  });
});

describe("pendant l'envoi", () => {
  it("dit où on en est, image par image, et offre d'annuler", () => {
    const html = rendu("fr", controle({ genre: "travail", quoi: "partage", progres: { fait: 3, total: 34 } }));
    expect(texte(html)).toContain("Envoi de l’aperçu : image 3 sur 34");
    expect(html).toContain('<progress value="3" max="34"');
    expect(texte(html)).toContain("Annuler");
    // Plus de consentement : il a déjà été lu pour y arriver.
    expect(texte(html)).not.toContain("Toute personne qui a le lien");
  });

  it("dit la préparation avant la première image, et la suppression sans annuler", () => {
    expect(texte(rendu("fr", controle({ genre: "travail", quoi: "maj", progres: null })))).toContain("Préparation des planches…");
    const sup = texte(rendu("fr", controle({ genre: "travail", quoi: "suppression", progres: null })));
    expect(sup).toContain("Suppression de l’aperçu…");
    expect(sup).not.toContain("Annuler");
  });
});

describe("en ligne, géré d'ici", () => {
  it("montre le lien, l'expiration du serveur, Copier, Mettre à jour et Supprimer", () => {
    const html = rendu("fr", controle(EN_LIGNE));
    expect(html).toContain(`value="${URL}"`);
    const t = texte(html);
    expect(t).toContain("Valable jusqu’au 28 décembre 2026.");
    expect(t).toContain("Copier le lien");
    expect(t).toContain("Mettre à jour l’aperçu");
    expect(t).toContain("Supprimer l’aperçu");
    // Pas de consentement une seconde fois.
    expect(t).not.toContain("Toute personne qui a le lien verra");
  });

  it("dit qu'un jeton perdu laisse l'aperçu en ligne jusqu'à son expiration (A23)", () => {
    expect(texte(rendu("fr", controle(EN_LIGNE)))).toContain("le lien resterait en ligne jusqu’à sa date d’expiration");
    expect(texte(rendu("en", controle(EN_LIGNE)))).toContain("the link would stay online until its expiry date");
  });

  it("Copier devient « Lien copié », et le serveur injoignable se dit", () => {
    expect(texte(rendu("fr", controle(EN_LIGNE, { copie: true })))).toContain("Lien copié");
    const ko = { ...EN_LIGNE, injoignable: true } as Panneau;
    expect(texte(rendu("fr", controle(ko)))).toContain("Le serveur ne répond pas");
  });

  it("la suppression passe par une confirmation qui dit ce qu'elle ne défait pas", () => {
    const html = rendu("fr", controle(EN_LIGNE, { confirmation: true }));
    expect(html).toContain('role="dialog"');
    expect(texte(html)).toContain("Supprimer l’aperçu ?");
    expect(texte(html)).toContain("en garde le souvenir, ou une capture");
    expect(texte(html)).toContain("Garder");
    // Fermée, elle n'est pas là.
    expect(rendu("fr", controle(EN_LIGNE))).not.toContain('role="dialog"');
  });
});

describe("un lien venu d'un autre ordinateur", () => {
  it("montre le lien et dit qu'il se gère ailleurs, sans mise à jour ni suppression", () => {
    const html = rendu("fr", controle(AILLEURS));
    const t = texte(html);
    expect(html).toContain(`value="${URL}"`);
    expect(t).toContain("Il se gère depuis l’ordinateur et le dossier d’où il a été partagé");
    expect(t).toContain("Copier le lien");
    expect(t).not.toContain("Mettre à jour");
    expect(t).not.toContain("Supprimer");
    expect(t).not.toContain("resterait en ligne");
  });
});

describe("une erreur", () => {
  it("dit la raison en une phrase, offre de réessayer et de fermer, et garde le code sous « Détail »", () => {
    const html = rendu("fr", controle({ genre: "erreur", code: "plafond_installation", quoi: "partage" }));
    const t = texte(html);
    expect(t).toContain("Vous avez atteint le nombre d’aperçus en ligne depuis cet ordinateur");
    expect(t).toContain("Réessayer");
    expect(t).toContain("Fermer");
    expect(html).toContain('role="alert"');
    expect(html).toMatch(/<details[^>]*><summary>[^<]*<\/summary><pre>plafond_installation<\/pre>/);
  });

  it("une suppression qui échoue ne se « réessaie » pas depuis l'erreur", () => {
    const t = texte(rendu("fr", controle({ genre: "erreur", code: "reseau", quoi: "suppression" })));
    expect(t).not.toContain("Réessayer");
    expect(t).toContain("Fermer");
  });

  it("ne montre jamais ce que le serveur écrit, seulement une phrase de l'app", () => {
    const html = rendu("en", controle({ genre: "erreur", code: "autre", quoi: "maj" }));
    expect(texte(html)).toContain("The preview failed. Try again.");
  });
});

describe("ce que le bloc ne montre jamais", () => {
  const etats: [string, Panneau][] = [
    ["rien", AUCUN],
    ["en ligne", EN_LIGNE],
    ["ailleurs", AILLEURS],
    ["travail", { genre: "travail", quoi: "partage", progres: { fait: 1, total: 4 } }],
    ["erreur", { genre: "erreur", code: "reseau", quoi: "partage" }],
  ];
  const MOTS: Record<Lang, RegExp[]> = {
    fr: [/fond perdu/i, /\bppi\b/i, /\bdpi\b/i, /\bjeton\b/i, /Colophon/, /pr[ée]vol/i],
    en: [/bleed/i, /\bppi\b/i, /\bdpi\b/i, /\btoken\b/i, /Colophon/, /preflight/i],
  };
  for (const lang of ["fr", "en"] as const) {
    for (const [nom, p] of etats) {
      it(`${nom} (${lang}) : aucun mot d'imprimeur, de jeton ni l'ancien nom`, () => {
        // Hors du détail technique, que l'erreur garde fermé.
        const t = texte(rendu(lang, controle(p)).replace(/<details[\s\S]*?<\/details>/g, " "));
        for (const m of MOTS[lang]) expect(t, String(m)).not.toMatch(m);
        // Le jeton n'est jamais une donnée de ce bloc : seule sa mention dans la phrase de perte le nomme, sans valeur.
        expect(t).not.toMatch(/[0-9a-f]{64}/);
      });
    }
  }

  it("n'a pas d'action principale : pas de .cta, une seule famille de boutons secondaires", () => {
    for (const [, p] of etats) expect(rendu("fr", controle(p))).not.toContain('class="cta"');
  });
});
