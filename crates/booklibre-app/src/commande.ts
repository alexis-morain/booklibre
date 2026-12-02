// Ce que Commander décide, hors du DOM : quand le bouton s'affiche, comment
// un prix s'écrit, ce que dit chaque état du relais, et la machine du
// parcours (pays, grille, envoi, confirmation, paiement, attente).
//
// L'app parle au relais d'Alexis par le moteur (S-s3), jamais par le
// webview : le secret de chaque intention reste dans `commande.json`, la
// fenêtre ne reçoit qu'identifiant, mode, état et dernier code, plus la
// grille des prix.
//
// « Commander » n'apparaît jamais grisé. Sans relais joignable (un build de
// release n'en porte aucun tant que le relais réel n'existe pas), sans
// dossier préparé dans cette ouverture d'Envoi ou sans contrôle vert sur ses
// fichiers, rien ne s'affiche : « Préparer » reste la porte.

import type { Preparation } from "./bridge";
import { Cle, Lang, t } from "./i18n";

/** Sandbox ou réel : le relais le déclare dans chaque réponse. */
export type Mode = "sandbox" | "reel";

/** Un État ou une région, quand l'adresse en exige un. */
export type EtatRegion = { code: string; nom: string };

/** Un pays ouvert à la commande, tel que le relais le rend. */
export type Pays = { code: string; nom: string; require_state: boolean; etats?: EtatRegion[] };

/** Un niveau d'expédition : le prix de vente TTC, livraison comprise. */
export type Niveau = {
  niveau: string;
  transporteur: string | null;
  prix_ttc_centimes: number;
  delai_jours: number | null;
};

/** Une intention créée : sa grille, sans secret ni URL de dépôt. */
export type Offre = { id: string; mode: Mode; grille: Niveau[]; expire: string };

/** Une intention gardée, telle que la fenêtre la voit. */
export type IntentionVue = {
  id: string;
  mode: Mode;
  etat: string;
  dernier_code: number | null;
  /** Le niveau d'expédition choisi, gardé dès le choix. */
  niveau: string | null;
  /** Le jour de la création, `AAAA-MM-JJ` ; absent d'un moteur plus ancien
   *  que la fenêtre. */
  date?: string;
};

export type Quel = "interieur" | "couverture";

/** Ce que l'envoi émet : le fichier, les octets partis, le total. */
export type Progres = { fichier: Quel; envoyes: number; total: number };

/** « Commander » s'affiche-t-il ? Le relais joignable, un dossier préparé
 *  dans cette ouverture d'Envoi, et le contrôle relu sur ses fichiers vert.
 *  `preparationNeuve` est nulle quand le dossier date d'une ouverture
 *  précédente. */
export function commandePossible(
  relaisJoignable: boolean,
  preparationNeuve: Preparation | null,
): boolean {
  return relaisJoignable && !!preparationNeuve && preparationNeuve.rapport.ok && !!preparationNeuve.rapport.fiche?.produit;
}

/** « Faire imprimer » a préparé ce dossier pour la commande (A1) : le
 *  parcours s'ouvre de lui-même, sans le bouton « Commander » entre deux.
 *  Un dossier préparé à la main, dans un dossier choisi, garde ce bouton. */
export function commandeDirecte(
  relaisJoignable: boolean,
  preparationNeuve: Preparation | null,
  pagesMax: number | null = null,
): boolean {
  return (
    commandePossible(relaisJoignable, preparationNeuve) &&
    preparationNeuve?.commande === true &&
    tropDePages(preparationNeuve, pagesMax) === null
  );
}

/** Ce que l'écran sait du relais. `absent` : ce build n'en porte aucun
 *  (`relaisPays` rend null sans un appel), rien ne s'affiche. `injoignable` :
 *  il y en a un, et il n'a pas répondu, ou répondu sans un pays où vendre ;
 *  l'écran le dit au lieu de se taire. */
export type Relais = { etat: "absent" } | { etat: "joignable"; pays: Pays[] } | { etat: "injoignable" };

/** La réponse de `relaisPays`, rangée. Son échec est `{ etat: "injoignable" }`,
 *  que l'appelant pose lui-même. */
export function relaisDe(pays: Pays[] | null): Relais {
  if (pays === null) return { etat: "absent" };
  return pays.length > 0 ? { etat: "joignable", pays } : { etat: "injoignable" };
}

/** La panne se dit là où Commander se serait offert, et seulement là : un
 *  dossier de cette ouverture, vert, d'un format que l'imprimeur vend. */
export function relaisIndisponible(relais: Relais, preparationNeuve: Preparation | null): boolean {
  return relais.etat === "injoignable" && commandePossible(true, preparationNeuve);
}

/** Le relais répond et le dossier est vert, mais l'imprimeur n'a aucun
 *  produit à ces cotes (un 28 × 21, une taille libre) : l'écran le dit au
 *  lieu de proposer Commander, qui finirait sur un refus du relais. */
export function formatInvendable(
  relaisJoignable: boolean,
  preparationNeuve: Preparation | null,
): boolean {
  return relaisJoignable && !!preparationNeuve && preparationNeuve.rapport.ok && !preparationNeuve.rapport.fiche?.produit;
}

/** Un montant de l'API (« 11.8333 ») en dix-millièmes, sans flottant qui
 *  dérive dans une somme. */
function enUnites(montant: string): number {
  const [ent, dec = ""] = montant.trim().split(".");
  const signe = ent.startsWith("-") ? -1 : 1;
  return signe * (Math.abs(Number(ent)) * 10000 + Number((dec + "0000").slice(0, 4)));
}

/** Un montant arrondi au centime, dans la langue de l'écran. */
export function formatPrix(montant: string, devise: string, langue: Lang): string {
  return new Intl.NumberFormat(langue === "fr" ? "fr-FR" : "en-GB", {
    style: "currency",
    currency: devise,
  })
    .format(Math.round(enUnites(montant) / 100) / 100)
    .replace(/\u202f|\u00a0/g, " ");
}

/** Un prix de la grille, en centimes entiers, écrit en euros. */
export function prixDeCentimes(centimes: number, langue: Lang): string {
  const c = Math.round(centimes);
  return formatPrix(`${Math.floor(c / 100)}.${String(c % 100).padStart(2, "0")}`, "EUR", langue);
}

/** Les niveaux d'expédition que Cloudprinter nomme. Un niveau inconnu
 *  garde son code : le relais le rend tel quel. */
const NIVEAUX: Record<string, Cle> = {
  cp_postal: "commande.niveau.cp_postal",
  cp_ground: "commande.niveau.cp_ground",
  cp_saver: "commande.niveau.cp_saver",
  cp_fast: "commande.niveau.cp_fast",
};

/** Le nom d'un niveau, puis le transporteur quand le relais le dit. */
export function nomNiveau(n: Niveau): string {
  const nom = Object.prototype.hasOwnProperty.call(NIVEAUX, n.niveau) ? t(NIVEAUX[n.niveau]) : n.niveau;
  return n.transporteur ? `${nom} · ${n.transporteur}` : nom;
}

/** Une phrase par état, du numéro que `orders/info` rend dans `state`. */
export function phraseEtat(code: number | null): string {
  if (code === null) return t("commande.etat.aucun");
  if (code === 1) return t("commande.etat.nouvelle");
  if (code >= 5 && code <= 7) return t("commande.etat.verification");
  if (code >= 10 && code <= 15) return t("commande.etat.fichiers");
  if (code >= 30 && code <= 45) return t("commande.etat.rendu");
  if (code === 100) return t("commande.etat.expediee");
  if (code === 500) return t("commande.etat.annulee");
  if (code === 501) return t("commande.etat.sandbox");
  return t("commande.etat.inconnu", { code });
}

/** Les dix états du relais. */
const ETATS: Record<string, Cle> = {
  attente_fichiers: "commande.relais.attente_fichiers",
  attente_paiement: "commande.relais.attente_paiement",
  payee: "commande.relais.payee",
  commandee: "commande.relais.commandee",
  remboursement_en_cours: "commande.relais.remboursement_en_cours",
  echec_remboursee: "commande.relais.echec_remboursee",
  annulation_en_cours: "commande.relais.annulation_en_cours",
  annulee: "commande.relais.annulee",
  purgee: "commande.relais.purgee",
  abandonnee: "commande.relais.abandonnee",
};

/** La phrase d'une intention : son état au relais, et, une fois commandée,
 *  sa référence et l'état chez Cloudprinter. Un état que l'app ne connaît
 *  pas a une phrase neutre, jamais une exception. */
export function phraseIntention(i: IntentionVue): string {
  if (!Object.prototype.hasOwnProperty.call(ETATS, i.etat)) return t("commande.relais.inconnu", { etat: i.etat });
  const phrase = t(ETATS[i.etat], { reference: i.id });
  return i.etat === "commandee" ? `${phrase} ${phraseEtat(i.dernier_code)}` : phrase;
}

/** « Annuler » tant que la production n'a pas commencé : sous 30. Un état
 *  jamais lu laisse essayer, Cloudprinter répond 409 s'il est trop tard. */
export function annulable(code: number | null): boolean {
  return code === null || code < 30;
}

/** « Annuler » s'offre sur une commande passée, sous 30. */
export function annulableIntention(i: IntentionVue): boolean {
  return i.etat === "commandee" && annulable(i.dernier_code);
}

/** Les états qui bougent seuls dans les secondes qui viennent : l'écran les
 *  relit toutes les cinq secondes tant qu'il est ouvert. */
export function enAttente(etat: string): boolean {
  return ["attente_paiement", "payee", "remboursement_en_cours", "annulation_en_cours"].includes(etat);
}

/** Les intentions à relire maintenant. */
export function aRelire(intentions: IntentionVue[]): string[] {
  return intentions.filter((i) => enAttente(i.etat)).map((i) => i.id);
}

/** Les intentions que l'écran liste : toutes, sauf celle que le parcours
 *  tient en ce moment (`enCours`), qui se montre déjà là-haut. */
export function visibles(intentions: IntentionVue[], enCours: string | null): IntentionVue[] {
  return intentions.filter((i) => i.id !== enCours);
}

/** « Payer » s'offre dans la liste sur une intention qui attend son
 *  paiement et dont on connaît le niveau choisi. */
export function payable(i: IntentionVue): boolean {
  return i.etat === "attente_paiement" && !!i.niveau;
}

/** « Abandonner » s'offre tant que rien n'est payé, sans heure : le moteur
 *  demande au relais, qui expire chez Stripe toute page de paiement ouverte
 *  avant d'abandonner, et n'oublie que sur sa réponse. Une intention que le
 *  relais a déjà abandonnée s'oublie par le même geste. */
export function abandonnable(i: IntentionVue): boolean {
  return ["attente_fichiers", "attente_paiement", "abandonnee"].includes(i.etat);
}

/** La confirmation : le prix et le mode en toutes lettres. */
export function phraseConfirmation(prix: string, mode: Mode): string {
  return t(mode === "sandbox" ? "commande.confirmer.sandbox" : "commande.confirmer.reel", {
    prix,
  });
}

/** Les pages du livre, quand elles dépassent ce que le relais vend ; `null`
 *  sinon, ou tant que la limite n'est pas connue (le relais refuse alors, et
 *  `phraseErreur` le dit). `max` est `Tarifs.pages_max`, qui vient du code
 *  (`tarifs::PAGES_MAX`) : jamais une constante d'ici. Au plus `max` passe,
 *  `max + 1` ne passe pas. L'export du PDF n'a pas de limite. */
export function pagesInvendables(pages: number | undefined | null, max: number | null | undefined): number | null {
  return typeof pages === "number" && typeof max === "number" && pages > max ? pages : null;
}

/** Le dossier préparé, par ses pages intérieures (le compte que Commander
 *  montre), contre la limite du relais. */
export function tropDePages(preparationNeuve: Preparation | null, max: number | null | undefined): number | null {
  return pagesInvendables(preparationNeuve?.rapport.fiche?.pages_interieur, max);
}

/** Les codes du relais qui ont leur phrase ; le reste voyage tel quel. */

const ERREURS: [string, Cle][] = [
  ["abandon_envoi_en_cours", "commande.abandon.envoi"],
  ["abandon_en_cours", "commande.abandon.double"],
  ["abandon_injoignable", "commande.abandon.injoignable"],
  ["abandon_refuse", "commande.abandon.refuse"],
  ["trop_tard", "commande.annuler.tard"],
  ["etat (409)", "commande.paiement.etat"],
  ["stripe_injoignable", "commande.paiement.stripe"],
  ["devis_expire", "commande.devis.expire"],
  ["intention_expiree", "commande.devis.expire"],
  ["trop_de_sessions", "commande.sessions"],
  ["commander_indisponible", "commande.indisponible"],
  ["trop_de_demandes", "commande.indisponible"],
  ["autre papier", "commande.papier"],
];

/** Un refus du paiement qui ne se rattrape pas en réessayant : le parcours
 *  doit recommencer. */
export function refusDefinitif(e: unknown): boolean {
  const s = String(e);
  return ["devis_expire", "intention_expiree", "trop_de_sessions", "etat (409)"].some((c) => s.includes(c));
}

/** La session de paiement est déjà payée : le relais n'en ouvre pas
 *  d'autre. Ce n'est pas un refus, la commande se confirme seule. */
export function paiementRecu(e: unknown): boolean {
  return String(e).includes("paiement_recu");
}

/** L'intention a été payée, quoi qu'il en soit advenu depuis : un `etat
 *  (409)` au paiement n'est alors pas un refus, le webhook est passé avant. */
export function dejaPayee(etat: string): boolean {
  return !["attente_fichiers", "attente_paiement", "abandonnee", "purgee"].includes(etat);
}

/** Le second envoi d'une intention dont les fichiers partent déjà : le
 *  moteur le refuse sans rien toucher, et l'écran n'en dit rien. */
export function ignorable(e: unknown): boolean {
  return String(e).includes("envoi_en_cours");
}

/** Une erreur de commande, dite. */
export function phraseErreur(e: unknown, pages?: number, max?: number | null): string {
  const s = String(e);
  // « relais : pages (400) » : le relais refuse le nombre de pages. Le code est
  // cherché en entier : « pages » seul se lit aussi dans « 201 pages sont sous
  // 250 ppi », un autre refus.
  if (s.includes("relais : pages (")) {
    return pages && max ? t("commande.trop.pages", { n: pages, max }) : t("commande.err.pages.sans");
  }
  for (const [code, cle] of ERREURS) if (s.includes(code)) return t(cle);
  return t("commande.erreur", { erreur: s.replace(/^Error: /, "") });
}

// ---- le parcours ------------------------------------------------------------

/** Où livrer, tel qu'on l'a choisi : la grille le rappelle, et « Changer »
 *  y revient. */
export type Livraison = { pays: Pays[]; choisi: string; region: string | null };

/** La livraison rappelée dans la grille, en une ligne. Un code que la
 *  liste du relais ne nomme pas reste un code. */
export function phraseLivraison(l: Livraison): string {
  const p = l.pays.find((x) => x.code === l.choisi);
  const pays = p?.nom ?? l.choisi;
  if (l.region === null) return t("commande.livraison", { pays });
  const region = p?.etats?.find((r) => r.code === l.region)?.nom ?? l.region;
  return t("commande.livraison.region", { pays, region });
}

/** Où en est le parcours de Commander. `saute` : un seul pays, sans région,
 *  rien à choisir ; l'écran demande la grille tout de suite. */
export type Parcours =
  | { etape: "repos" }
  | ({ etape: "pays"; saute: boolean } & Livraison)
  | { etape: "grille"; offre: Offre; niveau: string; livraison?: Livraison }
  | {
      etape: "envoi";
      offre: Offre;
      niveau: string;
      progres: Record<Quel, { envoyes: number; total: number }>;
      livraison?: Livraison;
    }
  | { etape: "confirmation"; offre: Offre; niveau: string }
  | { etape: "pret"; offre: Offre; niveau: string }
  | { etape: "paiement"; offre: Offre; niveau: string }
  | { etape: "attente"; offre: Offre; niveau: string; recu?: boolean }
  | { etape: "erreur"; phrase: string };

export type Evenement =
  | { type: "commander"; pays: Pays[] }
  | { type: "pays"; code: string }
  | { type: "region"; code: string }
  | { type: "offre"; offre: Offre }
  | { type: "niveau"; niveau: string }
  | { type: "changer" }
  | { type: "envoyer" }
  | { type: "progres"; progres: Progres }
  | { type: "envoye" }
  | { type: "confirmer" }
  | { type: "fermer" }
  | { type: "payer" }
  | { type: "ouvert" }
  | { type: "recu" }
  | { type: "echec"; definitif?: string }
  | { type: "recommencer"; pays: Pays[] }
  | { type: "retour" }
  | { type: "etat"; intention: IntentionVue };

const SANS_PROGRES = { envoyes: 0, total: 0 };

function paysChoisi(pays: Pays[], code: string): { choisi: string; region: string | null } {
  const p = pays.find((x) => x.code === code);
  return { choisi: code, region: p?.require_state ? (p.etats?.[0]?.code ?? null) : null };
}

/** La machine du parcours. Un événement qui ne concerne pas l'étape ne
 *  change rien : l'écran peut en recevoir un en retard sans casser. */
export function avancer(p: Parcours, e: Evenement): Parcours {
  switch (e.type) {
    case "recommencer":
      return p.etape === "erreur" ? avancer({ etape: "repos" }, { type: "commander", pays: e.pays }) : p;
    case "commander": {
      if (p.etape !== "repos" || e.pays.length === 0) return p;
      // La France d'abord quand elle est ouverte, sinon le premier.
      const code = e.pays.some((x) => x.code === "FR") ? "FR" : e.pays[0].code;
      const saute = e.pays.length === 1 && !e.pays[0].require_state;
      return { etape: "pays", pays: e.pays, ...paysChoisi(e.pays, code), saute };
    }
    case "pays":
      return p.etape === "pays" && p.pays.some((x) => x.code === e.code)
        ? { ...p, ...paysChoisi(p.pays, e.code) }
        : p;
    case "region":
      return p.etape === "pays" ? { ...p, region: e.code } : p;
    case "offre":
      return p.etape === "pays" && e.offre.grille.length > 0
        ? {
            etape: "grille",
            offre: e.offre,
            niveau: e.offre.grille[0].niveau,
            livraison: { pays: p.pays, choisi: p.choisi, region: p.region },
          }
        : p;
    case "changer":
      // Retour au pays, qui ne se resaute pas : on vient le changer.
      return p.etape === "grille" && p.livraison ? { etape: "pays", ...p.livraison, saute: false } : p;
    case "niveau":
      return p.etape === "grille" && p.offre.grille.some((n) => n.niveau === e.niveau)
        ? { ...p, niveau: e.niveau }
        : p;
    case "envoyer":
      return p.etape === "grille"
        ? {
            etape: "envoi",
            offre: p.offre,
            niveau: p.niveau,
            progres: { interieur: SANS_PROGRES, couverture: SANS_PROGRES },
            livraison: p.livraison,
          }
        : p;
    case "progres":
      return p.etape === "envoi"
        ? { ...p, progres: { ...p.progres, [e.progres.fichier]: { envoyes: e.progres.envoyes, total: e.progres.total } } }
        : p;
    case "envoye":
      return p.etape === "envoi" ? { etape: "confirmation", offre: p.offre, niveau: p.niveau } : p;
    case "fermer":
      // L'attente se referme sans rien oublier : l'intention reste dans la
      // liste, avec « Payer » et son suivi.
      return p.etape === "attente" ? { etape: "repos" } : p;
    case "confirmer":
      return p.etape === "pret" ? { etape: "confirmation", offre: p.offre, niveau: p.niveau } : p;
    case "payer":
      // Une attente reçue n'a plus de page à rouvrir.
      return p.etape === "confirmation" || (p.etape === "attente" && !p.recu)
        ? { etape: "paiement", offre: p.offre, niveau: p.niveau }
        : p;
    case "ouvert":
      return p.etape === "paiement" ? { etape: "attente", offre: p.offre, niveau: p.niveau } : p;
    case "recu":
      // Le relais dit la session déjà payée : on attend la confirmation,
      // relue toutes les cinq secondes comme une attente ordinaire.
      return p.etape === "paiement" ? { etape: "attente", offre: p.offre, niveau: p.niveau, recu: true } : p;
    case "echec":
      // L'envoi raté revient à la grille, où « Envoyer » réessaie ; un
      // paiement raté revient au bouton qui le rouvre.
      // Un refus définitif (`refusDefinitif`) mène à l'étape d'erreur, d'où
      // l'on recommence.
      if (p.etape === "envoi") return { etape: "grille", offre: p.offre, niveau: p.niveau, livraison: p.livraison };
      // Les prix ne sont pas venus : le pays se montre, avec « Voir les
      // prix » pour réessayer, au lieu de redemander sans fin.
      if (p.etape === "pays") return p.saute ? { ...p, saute: false } : p;
      if (p.etape === "paiement") {
        return e.definitif !== undefined
          ? { etape: "erreur", phrase: e.definitif }
          : { etape: "pret", offre: p.offre, niveau: p.niveau };
      }
      return p;
    case "retour":
      // Les fichiers partis restent partis : refermer la confirmation garde
      // le bouton qui la rouvre. Avant l'envoi, on repart de zéro ; pendant,
      // rien ne s'interrompt.
      if (p.etape === "confirmation") return { etape: "pret", offre: p.offre, niveau: p.niveau };
      return ["pays", "grille", "pret", "erreur"].includes(p.etape) ? { etape: "repos" } : p;
    case "etat":
      // Le paiement a abouti ou échoué : la liste des commandes prend le
      // relais, le parcours se referme.
      return p.etape === "attente" && e.intention.id === p.offre.id && e.intention.etat !== "attente_paiement"
        ? { etape: "repos" }
        : p;
  }
}

/** Le niveau choisi dans la grille d'un parcours. */
export function niveauChoisi(p: { offre: Offre; niveau: string }): Niveau {
  return p.offre.grille.find((n) => n.niveau === p.niveau) ?? p.offre.grille[0];
}

/** La part d'un fichier déjà partie, de 0 à 1. */
export function part(x: { envoyes: number; total: number }): number {
  return x.total > 0 ? Math.min(1, x.envoyes / x.total) : 0;
}

// ---- le parcours à étapes (A3) ----------------------------------------------

/** Les six étapes que le parcours montre en tête. La machine (`avancer`)
 *  garde ses états ; ceci n'est que leur habit. */
export type Etape = "livre" | "livraison" | "prix" | "fichiers" | "paiement" | "suivi";

export const ETAPES: Etape[] = ["livre", "livraison", "prix", "fichiers", "paiement", "suivi"];

/** Ce que l'écran sait en plus de la machine : la préparation des fichiers
 *  tourne (avant tout état du parcours), ou un paiement vient d'aboutir et
 *  la commande se suit. */
export type Contexte = { preparation?: boolean; suivi?: boolean };

/** L'étape qu'un état du parcours montre. Null au repos, quand rien n'est en
 *  cours : le parcours ne s'affiche pas. Un seul pays sans région n'a rien à
 *  choisir et demande la grille tout de suite : c'est déjà le prix. */
export function etapeVisible(p: Parcours, ctx: Contexte = {}): Etape | null {
  switch (p.etape) {
    case "repos":
      return ctx.suivi ? "suivi" : ctx.preparation ? "livre" : null;
    case "pays":
      return p.saute ? "prix" : "livraison";
    case "grille":
      return "prix";
    case "envoi":
      return "fichiers";
    case "attente":
      return p.recu ? "suivi" : "paiement";
    case "confirmation":
    case "pret":
    case "paiement":
    case "erreur":
      return "paiement";
  }
}

/** Le retour qu'une étape passée offre d'un clic, quand la machine
 *  l'accepte, et seulement alors : la livraison depuis la grille. Les
 *  fichiers partis, rien ne revient en arrière. */
function retourVers(p: Parcours, e: Etape): Evenement | null {
  if (e !== "livraison") return null;
  const changer: Evenement = { type: "changer" };
  return avancer(p, changer) !== p ? changer : null;
}

export type PasEtape = { etape: Etape; etat: "passee" | "courante" | "future"; retour: Evenement | null };

/** Les six étapes du bandeau, chacune passée, courante ou future, avec le
 *  retour qu'elle offre. Null quand aucune étape n'est visible. */
export function etapesDuParcours(p: Parcours, ctx: Contexte = {}): PasEtape[] | null {
  const ici = etapeVisible(p, ctx);
  if (ici === null) return null;
  const rang = ETAPES.indexOf(ici);
  return ETAPES.map((etape, i) => {
    const etat = i < rang ? "passee" : i === rang ? "courante" : "future";
    return { etape, etat, retour: etat === "passee" ? retourVers(p, etape) : null };
  });
}

/** Les quatre jalons de la frise d'une commande. « Livrée » n'est jamais
 *  atteint : ni le relais ni Cloudprinter ne rendent d'état de livraison,
 *  la frise dit où va la commande sans inventer qu'elle y est arrivée. */
export type Jalon = "payee" | "fabrication" | "expediee" | "livree";

export const JALONS: Jalon[] = ["payee", "fabrication", "expediee", "livree"];

/** Combien de jalons la commande a passés, de 0 à 3. Payée dès `payee` ; en
 *  fabrication quand Cloudprinter rend un état de production (30 à 45) ;
 *  expédiée à 100. Un état inconnu, ou hors du chemin (annulée, remboursée,
 *  abandonnée), n'en pose aucun : la phrase dit le reste. */
export function jalonsAtteints(i: IntentionVue): number {
  if (i.etat === "payee") return 1;
  if (i.etat !== "commandee") return 0;
  const c = i.dernier_code;
  if (c === 100) return 3;
  if (c !== null && c >= 30 && c <= 45) return 2;
  if (c === null || c === 1 || (c >= 5 && c <= 7) || (c >= 10 && c <= 15)) return 1;
  return 0;
}

/** Le moins cher de la grille, en centimes : le « à partir de » de la porte
 *  Booklibre. Null sans grille : l'écran ne dit alors aucun prix. */
export function prixAPartirDe(grille: Niveau[]): number | null {
  return grille.length ? Math.min(...grille.map((n) => n.prix_ttc_centimes)) : null;
}

/** La dernière grille vue pendant cette ouverture de l'app, par produit et
 *  nombre de pages. Demander une grille crée une intention au relais : on
 *  n'en crée jamais une pour afficher un prix, on se souvient de la
 *  dernière. */
const grillesVues = new Map<string, number>();

export function clePrix(produit: string | undefined, pages: number): string | null {
  return produit ? `${produit}|${pages}` : null;
}

export function retenirPrix(cle: string | null, grille: Niveau[]): void {
  const p = prixAPartirDe(grille);
  if (cle !== null && p !== null) grillesVues.set(cle, p);
}

export function prixConnu(cle: string | null): number | null {
  return cle === null ? null : (grillesVues.get(cle) ?? null);
}

/** Le relais n'ouvre que la France : la porte et l'encadré peuvent le dire. */
export function livreEnFrance(pays: Pays[]): boolean {
  return pays.length === 1 && pays[0].code === "FR";
}

/** La référence d'une intention, en huit signes : l'identifiant entier
 *  reste au survol. */
export function referenceCourte(id: string): string {
  return id.slice(0, 8);
}

// ---- la liste d'attente hors de France --------------------------------------
//
// « Pas en France ? » : une adresse et un pays que le relais n'ouvre pas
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
export function paysEnAttente(ouverts: Pays[], langue: Lang): { code: string; nom: string }[] {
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
