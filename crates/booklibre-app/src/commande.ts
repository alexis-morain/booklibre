// Ce que Commander décide, hors du DOM : ce qui est ouvert, comment un prix
// s'écrit, ce que dit chaque état du relais, et la machine du parcours
// (livraison, préparation, vérification, commande).
//
// Peecho vend et livre le livre ; le relais dépose le PDF et ouvre la page de
// paiement. L'app parle au relais par le moteur, jamais par le webview : le
// secret de chaque commande et l'adresse de sa page de paiement restent dans
// `commande.json`, la fenêtre ne reçoit ni l'un ni l'autre.
//
// Rien ici ne recopie une règle : les livres ouverts, leurs pages et leurs
// pays viennent du relais, le titre du dos se juge dans le moteur.

import { Cle, Lang, t } from "./i18n";

/** Sandbox ou réel : le relais le déclare dans chaque réponse. */
export type Mode = "sandbox" | "reel";

/** Les reliures que l'app sait nommer, de la plus courante à la plus rare. */
export const FINITIONS = ["rigide", "rigide-luxe", "souple", "souple-luxe"] as const;
export type Finition = (typeof FINITIONS)[number];

/** Un livre ouvert à la commande. `pages` compte celles du PDF, première et
 *  quatrième de couverture comprises ; `pays` porte des codes ISO. */
export type LivreOuvert = { format: string; finition: Finition; pages: { min: number; max: number }; pays: string[] };

/** Le prix d'un exemplaire, en centimes. `null` au TTC : le relais ne sait
 *  pas ce que la page de paiement ajoutera, et l'app ne le calcule pas. */
export type Prix = {
  prix_ttc_centimes: number | null;
  livre_ht_centimes: number;
  port_ht_centimes: number;
  tva_pb: number | null;
};

/** Une commande payée sur la page de Peecho. `etat` est le leur, tel quel. */
export type Payee = { etat: string; fichier: "en_attente" | "lu" | null };

/** Le geste qui fait avancer une commande pas encore payée
 *  (`commande.rs::Suite`). */
export type Suite = "deposer" | "perdue" | "page" | "rouvrir";

/** Une commande gardée, telle que la fenêtre la voit. */
export type CommandeVue = {
  id: string;
  mode: Mode;
  date: string;
  format: string;
  finition: Finition;
  pays: string;
  /** Les pages intérieures. */
  pages: number;
  etat: string;
  /** La fin de la page de paiement tant qu'elle peut encore être payée. */
  payable: string | null;
  commandes: Payee[];
  suite: Suite | null;
};

/** Ce que l'envoi émet : les octets partis, le total. */
export type Progres = { envoyes: number; total: number };

/** Ce que l'écran sait du relais. `absent` : ce build n'en porte aucun
 *  (`relaisLivres` rend null sans un appel), rien ne s'affiche.
 *  `injoignable` : il n'a pas répondu, ou il n'ouvre aucun livre en ce
 *  moment ; l'écran le dit au lieu de se taire. */
export type Relais = { etat: "absent" } | { etat: "joignable"; livres: LivreOuvert[] } | { etat: "injoignable" };

/** La réponse de `relaisLivres`, rangée. Une reliure que l'app ne sait pas
 *  nommer ne s'offre pas. Son échec est `{ etat: "injoignable" }`, que
 *  l'appelant pose lui-même. */
export function relaisDe(livres: LivreOuvert[] | null): Relais {
  if (livres === null) return { etat: "absent" };
  const connus = livres.filter((l) => FINITIONS.includes(l.finition) && l.pays.length > 0);
  return connus.length > 0 ? { etat: "joignable", livres: connus } : { etat: "injoignable" };
}

/** Le nom d'une reliure. */
export function nomFinition(f: Finition): string {
  return t(`commande.finition.${f}`);
}

/** Le nom d'un pays dans la langue de l'écran ; son code à défaut. */
export function nomDuPays(code: string, langue: Lang): string {
  try {
    return new Intl.DisplayNames([langue], { type: "region" }).of(code) ?? code;
  } catch {
    return code;
  }
}

/** Les livres ouverts dans ce format. Vide : le format ne se commande pas. */
export function livresDuFormat(relais: Relais | null, format: string): LivreOuvert[] {
  return relais?.etat === "joignable" ? relais.livres.filter((l) => l.format === format) : [];
}

/** Les pays où l'un de ces livres se livre, triés par leur nom. */
export function paysOuverts(livres: LivreOuvert[], langue: Lang): { code: string; nom: string }[] {
  return [...new Set(livres.flatMap((l) => l.pays))]
    .map((code) => ({ code, nom: nomDuPays(code, langue) }))
    .sort((a, b) => a.nom.localeCompare(b.nom, langue));
}

/** Les livres qui se livrent dans ce pays, dans l'ordre des reliures. */
export function livresPour(livres: LivreOuvert[], pays: string): LivreOuvert[] {
  return livres
    .filter((l) => l.pays.includes(pays))
    .sort((a, b) => FINITIONS.indexOf(a.finition) - FINITIONS.indexOf(b.finition));
}

/** Le pays proposé d'abord : celui des réglages du système s'il est ouvert,
 *  sinon le premier de la liste. */
export function paysPropose(ouverts: { code: string }[], locale: string): string {
  const region = /[-_]([A-Za-z]{2})\b/.exec(locale)?.[1]?.toUpperCase();
  return ouverts.find((p) => p.code === region)?.code ?? ouverts[0]?.code ?? "";
}

/** Peecho relie la couverture avec l'intérieur : ses bornes comptent deux
 *  pages de plus que celles du livre qu'on feuillette. */
const PLATS = 2;

/** Les pages intérieures que ce livre accepte. */
export function bornesInterieures(l: LivreOuvert): { min: number; max: number } {
  return { min: l.pages.min - PLATS, max: l.pages.max - PLATS };
}

/** Pourquoi ce livre ne prend pas ce nombre de pages ; `null` s'il le prend. */
export function refusDePages(l: LivreOuvert, interieures: number): string | null {
  const { min, max } = bornesInterieures(l);
  if (interieures < min) return t("commande.pages.peu", { n: interieures, min });
  if (interieures > max) return t("commande.pages.trop", { n: interieures, max });
  return null;
}

/** Un prix en centimes entiers, écrit en euros. */
export function prixDeCentimes(centimes: number, langue: Lang): string {
  return new Intl.NumberFormat(langue === "fr" ? "fr-FR" : "en-GB", { style: "currency", currency: "EUR" })
    .format(Math.round(centimes) / 100)
    .replace(/\u202f|\u00a0/g, " ");
}

/** Ce que l'écran dit d'un prix. Avec un TTC, c'est lui le prix. Sans, le
 *  livre et la livraison hors taxes, et la TVA que la page de paiement
 *  ajoute : jamais un total que personne n'a calculé. */
export function prixEnClair(p: Prix, langue: Lang): { principal: string; detail: string } {
  const e = (c: number) => prixDeCentimes(c, langue);
  if (p.prix_ttc_centimes !== null) {
    return { principal: t("commande.prix.ttc", { prix: e(p.prix_ttc_centimes) }), detail: t("commande.prix.ttc.detail") };
  }
  return {
    principal: t("commande.prix.ht", { livre: e(p.livre_ht_centimes), port: e(p.port_ht_centimes) }),
    detail: t("commande.prix.ht.detail"),
  };
}

/** Un choix se pose avant de partir au relais. */
const PRIX_DELAI_MS = 400;
/** Un prix reçu sert une heure (le relais garde le sien un jour) ; un refus,
 *  la minute où le relais rendrait le même. */
const PRIX_GARDE_MS = 3_600_000;
const REFUS_GARDE_MS = 60_000;

/** Les prix, demandés avec retenue : le relais en compte 300 par jour et par
 *  connexion. Une rafale de choix ne fait qu'une demande, la même demande ne
 *  repart pas tant que sa réponse sert, et rien ne réessaie seul. */
export function guichetDesPrix(demander: (cle: string) => Promise<Prix>) {
  const gardes = new Map<string, { reponse: Promise<Prix>; fin: number }>();
  const garder = (cle: string) => {
    const g = { reponse: demander(cle), fin: Infinity };
    gardes.set(cle, g);
    g.reponse.then(
      () => (g.fin = Date.now() + PRIX_GARDE_MS),
      () => (g.fin = Date.now() + REFUS_GARDE_MS),
    );
    return g;
  };
  return {
    /** Rend de quoi se désintéresser de la réponse, et ne pas la demander si
     *  elle n'est pas encore partie. */
    suivre(cle: string, recu: (p: Prix) => void, refus: (e: unknown) => void): () => void {
      let vivant = true;
      const lire = (g: { reponse: Promise<Prix> }) =>
        void g.reponse.then(
          (p) => vivant && recu(p),
          (e) => vivant && refus(e),
        );
      const valable = () => {
        const g = gardes.get(cle);
        return g && Date.now() < g.fin ? g : null;
      };
      const connu = valable();
      if (connu) {
        lire(connu);
        return () => void (vivant = false);
      }
      // Relu à l'échéance : un autre endroit de l'écran a pu le demander.
      const minuterie = setTimeout(() => lire(valable() ?? garder(cle)), PRIX_DELAI_MS);
      return () => {
        vivant = false;
        clearTimeout(minuterie);
      };
    },
    /** « Réessayer » : la prochaine demande part. */
    oublier(cle: string) {
      gardes.delete(cle);
    },
  };
}

// ---- le suivi -----------------------------------------------------------------

/** Une page de paiement qui peut encore être payée, ou un paiement dont le
 *  fichier est en route : ce que l'écran relit tant qu'il est ouvert. Le
 *  reste se relit à l'ouverture d'Envoi. */
export function aRelire(commandes: CommandeVue[]): string[] {
  return commandes
    .filter((c) => c.payable !== null || c.commandes.some((p) => p.fichier === "en_attente"))
    .map((c) => c.id);
}

/** Les commandes que l'écran liste : toutes, sauf celle que le parcours
 *  tient en ce moment, qui se montre déjà là-haut. */
export function visibles(commandes: CommandeVue[], enCours: string | null): CommandeVue[] {
  return commandes.filter((c) => c.id !== enCours);
}

/** « Abandonner » s'offre tant que rien n'est payé et que le relais
 *  l'accepte. Une page ouverte reste payable jusqu'à son heure : la phrase de
 *  la commande le dit. */
export function abandonnable(c: CommandeVue): boolean {
  return ["attente_fichier", "fichier_fige", "page_ouverte"].includes(c.etat);
}

/** « Retirer de la liste » : ce que plus rien ne fait bouger
 *  (`commande.rs::retirer`). */
export function retirable(c: CommandeVue): boolean {
  return (
    ["terminee", "arretee", "purgee"].includes(c.etat) ||
    (["expiree", "abandonnee", "bloquee"].includes(c.etat) && c.payable === null)
  );
}

/** Une heure de fin, dite dans la langue et le fuseau de l'écran. */
export function heureDite(iso: string, langue: Lang): string {
  return new Intl.DateTimeFormat(langue === "fr" ? "fr-FR" : "en-GB", {
    day: "numeric",
    month: "long",
    hour: "2-digit",
    minute: "2-digit",
  }).format(new Date(iso));
}

const SUITES: Record<Suite, Cle> = {
  deposer: "commande.suite.deposer",
  perdue: "commande.suite.perdue",
  page: "commande.suite.page",
  rouvrir: "commande.suite.attente",
};

/** Où en est une commande que personne n'a payée, à ce que dit le relais.
 *  Jamais « payée » : sans signal, la preuve d'achat est l'e-mail de Peecho, et le contact
 *  est Booklibre, qui ne sait rien du paiement. */
export function phraseCommande(c: CommandeVue, langue: Lang): string {
  if (c.etat === "abandonnee") {
    return c.payable
      ? t("commande.etat.abandonnee.payable", { heure: heureDite(c.payable, langue) })
      : t("commande.etat.abandonnee");
  }
  if (c.etat === "expiree" || (c.etat === "page_ouverte" && c.payable === null)) return t("commande.etat.expiree");
  if (c.etat === "bloquee") return t("commande.etat.bloquee");
  if (c.etat === "purgee") return t("commande.etat.purgee");
  if (c.etat === "terminee") return t("commande.etat.terminee");
  if (c.etat === "arretee") return t("commande.etat.arretee");
  if (c.payable) return t("commande.suite.attente", { heure: heureDite(c.payable, langue) });
  return c.suite ? t(SUITES[c.suite], { heure: "" }) : t("commande.etat.cours");
}

/** Où en est une commande payée. Peecho annulée ou remboursée d'abord ; puis
 *  la fabrication, que rien ne précède sans le fichier ; tant qu'il n'est pas
 *  lu, « fichier en route », sans délai promis. */
export function phrasePayee(p: Payee): string {
  if (p.etat === "CANCELLED") return t("commande.payee.annulee");
  if (p.etat === "REFUNDED") return t("commande.payee.remboursee");
  if (p.etat === "IN_PRODUCTION") return t("commande.payee.fabrication");
  if (p.etat === "SHIPPED") return t("commande.payee.expediee");
  if (p.etat === "DELIVERED") return t("commande.payee.livree");
  if (p.fichier === "en_attente") return t("commande.payee.route");
  return p.etat === "PAID" ? t("commande.payee.lue") : t("commande.payee.cours");
}

/** Les quatre jalons de la frise d'une commande payée. */
export type Jalon = "payee" | "fabrication" | "expediee" | "livree";

export const JALONS: Jalon[] = ["payee", "fabrication", "expediee", "livree"];

/** Combien de jalons la commande a passés, de 1 à 4 ; 0 une fois annulée ou
 *  remboursée. Un état inconnu reste à « payée ». */
export function jalonsAtteints(p: Payee): number {
  if (p.etat === "CANCELLED" || p.etat === "REFUNDED") return 0;
  return { IN_PRODUCTION: 2, SHIPPED: 3, DELIVERED: 4 }[p.etat] ?? 1;
}

/** La référence d'une commande, en huit signes : l'identifiant entier reste
 *  au survol. */
export function referenceCourte(id: string): string {
  return id.slice(0, 8);
}

/** La part du fichier déjà partie, de 0 à 1. */
export function part(x: Progres): number {
  return x.total > 0 ? Math.min(1, x.envoyes / x.total) : 0;
}

// ---- les refus ----------------------------------------------------------------

const ERREURS: Record<string, Cle> = {
  reseau: "commande.err.reseau",
  reponse: "commande.err.reseau",
  indisponible: "commande.err.indisponible",
  peecho: "commande.err.indisponible",
  peecho_indisponible: "commande.err.indisponible",
  depot_en_panne: "commande.err.indisponible",
  trop_de_demandes: "commande.err.demandes",
  livre: "commande.err.ferme",
  livre_ferme: "commande.err.ferme",
  pays: "commande.err.ferme",
  pages: "commande.err.pages",
  dos: "commande.err.dos",
  controle: "commande.err.controle",
  acquittement: "commande.err.acquittement",
  acquittement_manquant: "commande.err.acquittement",
  depot: "commande.err.depot",
  fichier: "commande.err.depot",
  fichier_local: "commande.err.perdu",
  depot_perdu: "commande.err.perdu",
  en_cours: "commande.err.cours",
  envoi_en_cours: "commande.err.cours",
  abandon_en_cours: "commande.err.cours",
  essais_epuises: "commande.err.essais",
  etat: "commande.err.avancee",
  avancee: "commande.err.avancee",
  adresse_refusee: "commande.err.adresse",
  navigateur: "commande.err.navigateur",
};

/** Le mot d'un refus, quelle que soit sa forme : une chaîne de `invoke`, une
 *  `Error` du harnais. */
export function motErreur(e: unknown): string {
  return (e instanceof Error ? e.message : String(e)).trim();
}

/** Un refus, dit. Un mot que l'app ne connaît pas a une phrase, jamais son
 *  texte brut. */
export function phraseErreur(e: unknown): string {
  const mot = motErreur(e);
  return t(Object.prototype.hasOwnProperty.call(ERREURS, mot) ? ERREURS[mot] : "commande.err.autre");
}

/** Le refus d'un prix. Trop de demandes n'arrête que lui : les choix restent,
 *  et le PDF s'exporte toujours. */
export function phraseErreurPrix(e: unknown): string {
  return motErreur(e) === "trop_de_demandes" ? t("commande.prix.limite") : phraseErreur(e);
}

/** Une page de paiement est déjà ouverte et son adresse est perdue : en
 *  demander une autre laisserait les deux payables, ce qui se demande. */
export function pageDejaOuverte(e: unknown): boolean {
  return motErreur(e) === "page_deja_ouverte";
}

// ---- le parcours ----------------------------------------------------------------

/** Où en est le parcours. Les gestes en vol (préparer, envoyer, ouvrir la
 *  page) sont à l'écran ; une fois la commande créée, son état au relais dit
 *  le reste (`CommandeVue`). */
export type Parcours =
  | { etape: "repos" }
  | { etape: "livraison"; pays: string; finition: Finition }
  | { etape: "preparation"; pays: string; finition: Finition }
  | { etape: "verification"; pays: string; finition: Finition }
  | { etape: "commande"; id: string };

export type Evenement =
  | { type: "commander"; livres: LivreOuvert[]; pays: string }
  | { type: "pays"; livres: LivreOuvert[]; code: string }
  | { type: "finition"; finition: Finition }
  | { type: "preparer" }
  | { type: "prepare" }
  | { type: "revenir" }
  | { type: "creee"; id: string }
  | { type: "fermer" };

/** La reliure gardée si ce pays la reçoit, sinon la première qu'il reçoit. */
function livraison(livres: LivreOuvert[], pays: string, garder: Finition | null, p: Parcours): Parcours {
  const la = livresPour(livres, pays);
  if (la.length === 0) return p;
  const finition = la.some((l) => l.finition === garder) ? garder! : la[0].finition;
  return { etape: "livraison", pays, finition };
}

/** La machine du parcours. Un événement qui ne concerne pas l'étape ne change
 *  rien : l'écran peut en recevoir un en retard sans casser. */
export function avancer(p: Parcours, e: Evenement): Parcours {
  switch (e.type) {
    case "commander":
      return p.etape === "repos" || p.etape === "commande" ? livraison(e.livres, e.pays, null, p) : p;
    case "pays":
      return p.etape === "livraison" ? livraison(e.livres, e.code, p.finition, p) : p;
    case "finition":
      return p.etape === "livraison" ? { ...p, finition: e.finition } : p;
    case "preparer":
      return p.etape === "livraison" ? { ...p, etape: "preparation" } : p;
    case "prepare":
      return p.etape === "preparation" ? { ...p, etape: "verification" } : p;
    case "revenir":
      return p.etape === "preparation" || p.etape === "verification" ? { ...p, etape: "livraison" } : p;
    case "creee":
      return p.etape === "verification" ? { etape: "commande", id: e.id } : p;
    case "fermer":
      // La commande reste dans la liste, avec son geste et son suivi.
      return p.etape === "preparation" ? p : { etape: "repos" };
  }
}

/** Les cinq étapes que le parcours montre en tête. */
export type Etape = "livraison" | "fichiers" | "verification" | "paiement" | "suivi";

export const ETAPES: Etape[] = ["livraison", "fichiers", "verification", "paiement", "suivi"];

/** L'étape à l'écran ; null au repos. Une commande est au paiement tant que
 *  le relais n'en dit pas une payée. */
export function etapeVisible(p: Parcours, commande: CommandeVue | null): Etape | null {
  switch (p.etape) {
    case "repos":
      return null;
    case "livraison":
      return "livraison";
    case "preparation":
      return "fichiers";
    case "verification":
      return "verification";
    case "commande":
      return commande && commande.commandes.length > 0 ? "suivi" : "paiement";
  }
}

// ---- la liste d'attente ------------------------------------------------------
//
// « Votre pays n'est pas dans la liste ? » : une adresse et un pays que le relais n'ouvre pas
// encore (`POST /v1/waitlist`, par le moteur). Le moteur rend un mot de refus
// (`relais::code_d_attente`), l'écran le traduit ; rien ici ne touche le
// réseau.

/** Les pays que la liste d'attente accepte : ISO 3166-1 alpha-2, sans la
 *  France. Statique ; les pays que le relais ouvre déjà en sortent à
 *  l'affichage (`paysEnAttente`). */
const CODES_ATTENTE = (
  "AD AE AF AG AI AL AM AO AQ AR AS AT AU AW AX AZ BA BB BD BE BF BG BH BI BJ BL BM BN BO BQ BR BS BT BV BW BY BZ " +
  "CA CC CD CF CG CH CI CK CL CM CN CO CR CU CV CW CX CY CZ DE DJ DK DM DO DZ EC EE EG EH ER ES ET FI FJ FK FM FO " +
  "GA GB GD GE GF GG GH GI GL GM GN GP GQ GR GS GT GU GW GY HK HM HN HR HT HU ID IE IL IM IN IO IQ IR IS IT JE JM " +
  "JO JP KE KG KH KI KM KN KP KR KW KY KZ LA LB LC LI LK LR LS LT LU LV LY MA MC MD ME MF MG MH MK ML MM MN MO MP " +
  "MQ MR MS MT MU MV MW MX MY MZ NA NC NE NF NG NI NL NO NP NR NU NZ OM PA PE PF PG PH PK PL PM PN PR PS PT PW PY " +
  "QA RE RO RS RU RW SA SB SC SD SE SG SH SI SJ SK SL SM SN SO SR SS ST SV SX SY SZ TC TD TF TG TH TJ TK TL TM TN " +
  "TO TR TT TV TW TZ UA UG UM US UY UZ VA VC VE VG VI VN VU WF WS YE YT ZA ZM ZW"
).split(" ");

/** Les pays à offrir : la liste statique sans ceux que le relais ouvre déjà
 *  (on y commande, pas besoin d'attendre), noms dans la langue de l'écran,
 *  triés selon elle. */
export function paysEnAttente(ouverts: { code: string }[], langue: Lang): { code: string; nom: string }[] {
  const exclus = new Set(ouverts.map((p) => p.code.toUpperCase()));
  let noms: Intl.DisplayNames | null = null;
  try {
    noms = new Intl.DisplayNames([langue], { type: "region" });
  } catch {
    /* un moteur sans DisplayNames laisse les codes */
  }
  const lieux = CODES_ATTENTE.filter((c) => c !== "FR" && !exclus.has(c)).map((code) => ({
    code,
    nom: noms?.of(code) ?? code,
  }));
  return lieux.sort((a, b) => a.nom.localeCompare(b.nom, langue));
}

/** Une forme simple, comme celle du relais : `local@domaine.tld`, sans
 *  espace, 254 signes au plus. Le relais reste juge. */
export function emailPlausible(email: string): boolean {
  const e = email.trim();
  return e.length <= 254 && /^[^\s@]+@[^\s@.]+(\.[^\s@.]+)+$/.test(e);
}

export type MotAttente = "email" | "pays" | "pays_ouvert" | "plus_tard" | "reseau";

const MOTS_ATTENTE: MotAttente[] = ["email", "pays", "pays_ouvert", "plus_tard", "reseau"];

/** Le mot de refus du moteur, quelle que soit la forme de l'échec (chaîne de
 *  `invoke`, `Error` du harnais). Tout ce qu'on ne connaît pas est `reseau`,
 *  y compris `langue`, `source` et `corps`, que l'app ne provoque jamais. */
export function motAttente(e: unknown): MotAttente {
  const s = (e instanceof Error ? e.message : String(e)).trim();
  return MOTS_ATTENTE.find((m) => m === s) ?? "reseau";
}

export type Attente =
  | { etat: "ferme" }
  | { etat: "saisie"; pays: string; email: string; refus?: MotAttente }
  | { etat: "envoi"; pays: string; email: string }
  | { etat: "fait" };

export type EvenementAttente =
  | { type: "ouvrir" }
  | { type: "fermer" }
  | { type: "pays"; code: string }
  | { type: "email"; email: string }
  | { type: "envoyer" }
  | { type: "reussi" }
  | { type: "echec"; mot: MotAttente };

/** L'envoi est-il permis ? Un pays choisi et une adresse plausible. */
export function attentePrete(a: Attente): boolean {
  return a.etat === "saisie" && a.pays !== "" && emailPlausible(a.email);
}

/** La machine de la ligne : fermée, saisie, envoi, fait. Un événement hors
 *  de son état ne change rien. Un échec rend la saisie intacte, avec son
 *  mot ; modifier un champ efface le mot. */
export function avancerAttente(a: Attente, ev: EvenementAttente): Attente {
  switch (ev.type) {
    case "ouvrir":
      return a.etat === "ferme" ? { etat: "saisie", pays: "", email: "" } : a;
    case "fermer":
      return a.etat === "saisie" ? { etat: "ferme" } : a;
    case "pays":
      return a.etat === "saisie" ? { etat: "saisie", pays: ev.code, email: a.email } : a;
    case "email":
      return a.etat === "saisie" ? { etat: "saisie", pays: a.pays, email: ev.email } : a;
    case "envoyer":
      return attentePrete(a) && a.etat === "saisie"
        ? { etat: "envoi", pays: a.pays, email: a.email.trim() }
        : a;
    case "reussi":
      return a.etat === "envoi" ? { etat: "fait" } : a;
    case "echec":
      return a.etat === "envoi" ? { etat: "saisie", pays: a.pays, email: a.email, refus: ev.mot } : a;
  }
}

/** La phrase d'un refus. */
export function phraseAttente(mot: MotAttente): string {
  return t(`attente.erreur.${mot}` as Cle);
}
