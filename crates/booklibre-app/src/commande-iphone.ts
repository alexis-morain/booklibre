// Commander depuis l'iPhone, sa part sans écran (i6) : ce qu'une page
// rechargée par iOS doit retrouver, l'envoi qui repart au retour dans l'app,
// et les phrases dont le geste n'existe que sur un ordinateur.

import {
  bornesInterieures,
  FINITIONS,
  type Finition,
  type LivreOuvert,
  motErreur,
  phraseErreur,
} from "./commande";
import { t } from "./i18n";

const CLE = "iphone.commande";

type Stockage = Pick<Storage, "getItem" | "setItem" | "removeItem">;

/** L'écran Commander ouvert : son album, ses choix, et où il en est. */
export interface CommandeRetenue {
  album: string;
  pays?: string;
  finition?: Finition;
  /** Le jeton de la préparation lancée. */
  jeton?: string;
  /** La commande se créait : la page revenue attend sa réponse. */
  creation?: boolean;
  /** La commande créée. */
  id?: string;
  /** Son fichier partait : la page revenue reprend l'envoi. */
  envoi?: boolean;
}

export function retenirCommande(
  c: CommandeRetenue | null,
  ou: Stockage = globalThis.sessionStorage,
): void {
  try {
    if (c) ou.setItem(CLE, JSON.stringify(c));
    else ou.removeItem(CLE);
  } catch {
    // Sans stockage, une page rechargée revient à l'album ; la commande, elle,
    // est gardée par le moteur et reste dans l'onglet Commandes.
  }
}

export function relireCommande(ou?: Stockage): CommandeRetenue | null {
  try {
    const lu = JSON.parse((ou ?? globalThis.sessionStorage).getItem(CLE) ?? "null");
    if (typeof lu?.album !== "string") return null;
    const texte = (v: unknown) => (typeof v === "string" ? v : undefined);
    return {
      album: lu.album,
      pays: texte(lu.pays),
      finition: FINITIONS.find((f) => f === lu.finition),
      jeton: texte(lu.jeton),
      creation: lu.creation === true,
      id: texte(lu.id),
      envoi: lu.envoi === true,
    };
  } catch {
    return null;
  }
}

type Page = Pick<Document, "hidden" | "addEventListener" | "removeEventListener">;

/** Les refus d'un envoi que la mise en pause de l'app explique. */
const COUPURES = ["reseau", "reponse", "depot"];

/** Envoie, et recommence au retour dans l'app si la coupure vient de ce qu'on
 *  l'a quittée. Une coupure app ouverte se dit : la personne est là. */
export async function envoyerEnReprenant(
  envoyer: () => Promise<void>,
  page: Page = document,
): Promise<void> {
  for (;;) {
    let quittee = page.hidden;
    const noter = () => {
      quittee ||= page.hidden;
    };
    page.addEventListener("visibilitychange", noter);
    try {
      return await envoyer();
    } catch (e) {
      if (!quittee || !COUPURES.includes(motErreur(e))) throw e;
    } finally {
      page.removeEventListener("visibilitychange", noter);
    }
    await visible(page);
  }
}

function visible(page: Page): Promise<void> {
  if (!page.hidden) return Promise.resolve();
  return new Promise((fini) => {
    const voir = () => {
      if (page.hidden) return;
      page.removeEventListener("visibilitychange", voir);
      fini();
    };
    page.addEventListener("visibilitychange", voir);
  });
}

/** Un refus, dit pour un iPhone, où la page de paiement s'ouvre dans l'app. */
export function phraseErreurIphone(e: unknown): string {
  return motErreur(e) === "navigateur" ? t("iphone.commande.err.page") : phraseErreur(e);
}

/** Pourquoi le livre n'a pas pu être préparé. */
export const phrasePreparation = (e: unknown): string =>
  t(
    String(e).includes("envoi_en_cours")
      ? "iphone.commande.err.envoi"
      : "iphone.commande.err.preparation",
  );

/** Pourquoi cette reliure ne prend pas ce livre, avec un geste d'iPhone. */
export function refusIphone(l: LivreOuvert, n: number): string | null {
  const { min, max } = bornesInterieures(l);
  if (n < min) return t("iphone.commande.peu", { n, min });
  if (n > max) return t("iphone.commande.trop", { n, max });
  return null;
}
