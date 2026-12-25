// L'iPhone (i3) : ce que ses écrans calculent, sans rien dessiner.

import type { Arrivage, EchecArrivage } from "./bridge";
import { langue, t, type Cle } from "./i18n";

/** L'app iPhone, ou un navigateur qui se fait passer pour elle : c'est ainsi
 *  que ces écrans se travaillent au harnais. */
export function estIphone(agent: string): boolean {
  return /iPhone/.test(agent);
}

/** La démo en ligne ouverte sur un téléphone garde sa propre page. */
export const surIphone =
  import.meta.env.VITE_DEMO !== "1" &&
  typeof navigator !== "undefined" &&
  estIphone(navigator.userAgent);

const CLE_CHOIX = "iphone.choix";
const CLE_ANNULE = "iphone.annule";
type Stockage = Pick<Storage, "getItem" | "setItem" | "removeItem">;

/** Où en est la création : la copie court, le livre se choisit, il se compose ;
 *  ou un album déjà fait se recompose. */
export type ChoixRetenu =
  | { etape: "copie"; jeton: string }
  | { etape: "recomposition"; album: string; titre: string }
  | {
      etape: "livre" | "composition";
      arrivage: Arrivage;
      echecs: EchecArrivage[];
      format: string;
      theme: string | null;
    };

/** iOS peut tuer la page d'une app en arrière-plan et la recharger : la
 *  création y survit, et le Rust finit ce qu'il a commencé. `sessionStorage`,
 *  parce qu'il s'efface avec l'app, comme le dossier sans album qu'elle balaie
 *  au choix suivant. */
export function retenirChoix(c: ChoixRetenu | null, ou: Stockage = globalThis.sessionStorage): void {
  try {
    if (c) ou.setItem(CLE_CHOIX, JSON.stringify(c));
    else ou.removeItem(CLE_CHOIX);
    // Une annulation ne vaut que pour la composition en cours.
    if (c?.etape !== "composition" && c?.etape !== "recomposition") ou.removeItem(CLE_ANNULE);
  } catch {
    // Sans stockage, un rechargement redemande les photos.
  }
}

/** « Annuler », touché juste avant qu'iOS ne recharge la page : la page revenue
 *  ne doit pas prendre l'album absent pour une panne. */
export function retenirAnnulation(ou: Stockage = globalThis.sessionStorage): void {
  try {
    ou.setItem(CLE_ANNULE, "1");
  } catch {
    // Au pire, la page revenue dit que l'album n'est pas là.
  }
}

export function annulationRetenue(ou?: Stockage): boolean {
  try {
    return (ou ?? globalThis.sessionStorage).getItem(CLE_ANNULE) === "1";
  } catch {
    return false;
  }
}

/** Ce qu'une page rechargée doit dire de la composition qu'elle a attendue. */
export function issueDeReprise(r: {
  echec: string | null;
  trouve: boolean;
  annulee: boolean;
}): "reussie" | "annulee" | "echec" | "introuvable" {
  if (r.echec?.includes("annulée")) return "annulee";
  if (r.echec) return "echec";
  if (r.trouve) return "reussie";
  return r.annulee ? "annulee" : "introuvable";
}

export function relireChoix(ou: Stockage = globalThis.sessionStorage): ChoixRetenu | null {
  try {
    const c = JSON.parse(ou.getItem(CLE_CHOIX) ?? "null") as ChoixRetenu | null;
    if (c?.etape === "copie") return typeof c.jeton === "string" ? c : null;
    if (c?.etape === "recomposition") return typeof c.album === "string" ? c : null;
    return typeof c?.arrivage?.dossier === "string" ? c : null;
  } catch {
    return null;
  }
}

/** « 89 photos de juin 2019, sur 4 lieux. » : chaque morceau ne vient que si
 *  les photos le savent. */
export function phraseArrivage(a: Pick<Arrivage, "photos" | "periode" | "lieux">): string {
  const photos = t(a.photos === 1 ? "iphone.photo" : "iphone.photos", { n: a.photos });
  // « d’août », « d’avril », « d’octobre ».
  const elide = langue() === "fr" && /^[aeiouéèêàâîôû]/i.test(a.periode ?? "");
  const periode = a.periode
    ? t(elide ? "iphone.periode.elidee" : "iphone.periode", { periode: a.periode })
    : "";
  const lieux = a.lieux > 1 ? t("iphone.lieux", { n: a.lieux }) : "";
  return `${photos}${periode}${lieux}.`;
}

/** Le motif d'une photo absente : nos codes se traduisent, le reste est déjà
 *  une phrase du système, dans la langue de l'iPhone. */
export function motifEnClair(motif: string): string {
  return motif === "format-non-lu" ? t("iphone.motif.format") : motif;
}

export type Faits = { chapitres: number | null; tri: boolean };

/** Les faits cochés pendant la composition, lus dans les lignes du moteur. */
export function faitsDeComposition(lignes: string[]): Faits {
  let chapitres: number | null = null;
  let tri = false;
  for (const l of lignes) {
    const c = l.match(/^chapters: (\d+)/);
    if (c) chapitres = Number(c[1]);
    // Le découpage en chapitres suit l'éclaircissage, qui se tait quand il
    // n'écarte rien.
    if (c || l.startsWith("thinning:")) tri = true;
  }
  return { chapitres, tri };
}

const FORMATS: Record<string, Cle> = {
  "carre-21": "iphone.format.carre-21",
  "carre-29": "iphone.format.carre-29",
  "carre-30": "iphone.format.carre-30",
  "portrait-a4": "iphone.format.portrait-a4",
  "paysage-a4": "iphone.format.paysage-a4",
  "portrait-lettre": "iphone.format.portrait-lettre",
  "paysage-lettre": "iphone.format.paysage-lettre",
  "portrait-a5": "iphone.format.portrait-a5",
  "paysage-a5": "iphone.format.paysage-a5",
  "portrait-20x25": "iphone.format.portrait-20x25",
};

/** Le nom court d'un format, celui qui tient sous son dessin. */
export function nomCourt(format: string): string {
  const cle = FORMATS[format];
  return cle ? t(cle) : format;
}

const NOTES: Record<string, Cle> = {
  vacances: "iphone.theme.vacances",
  famille: "iphone.theme.famille",
  anniversaire: "iphone.theme.anniversaire",
  naissance: "iphone.theme.naissance",
  mariage: "iphone.theme.mariage",
};

/** Ce qu'un thème change, en une ligne ; rien pour un thème inconnu. */
export function noteDuTheme(id: string | null): string | null {
  if (id === null) return t("theme.aucun.note");
  const cle = NOTES[id];
  return cle ? t(cle) : null;
}

/** Le nom d'un format depuis la taille que l'album garde. */
const FORMATS_PAR_TAILLE: Record<string, string> = {
  "210x210": "carre-21",
  "294x294": "carre-29",
  "300x300": "carre-30",
  "210x297": "portrait-a4",
  "297x210": "paysage-a4",
  "216x280": "portrait-lettre",
  "280x216": "paysage-lettre",
  "148x210": "portrait-a5",
  "210x148": "paysage-a5",
  "203x254": "portrait-20x25",
};

/** Le nom court d'une taille en millimètres, ou la taille elle-même. */
export function formatParTaille([largeur, hauteur]: [number, number]): string {
  const [w, h] = [Math.round(largeur), Math.round(hauteur)];
  return nomCourt(FORMATS_PAR_TAILLE[`${w}x${h}`] ?? "") || `${w} × ${h} mm`;
}
