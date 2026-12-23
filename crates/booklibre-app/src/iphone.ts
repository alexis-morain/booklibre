// L'iPhone (i3) : ce que ses écrans calculent, sans rien dessiner.

import type { Arrivage } from "./bridge";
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

const CLE_ARRIVAGE = "iphone.arrivage";
type Stockage = Pick<Storage, "getItem" | "setItem" | "removeItem">;

/** iOS peut tuer la page d'une app en arrière-plan et la recharger : le choix
 *  de photos y survit. `sessionStorage`, parce qu'il s'efface avec l'app, comme
 *  le dossier sans album qu'elle balaie au choix suivant. */
export function retenirArrivage(a: Arrivage | null, ou: Stockage = globalThis.sessionStorage): void {
  try {
    if (a) ou.setItem(CLE_ARRIVAGE, JSON.stringify(a));
    else ou.removeItem(CLE_ARRIVAGE);
  } catch {
    // Sans stockage, un rechargement redemande les photos.
  }
}

export function relireArrivage(ou: Stockage = globalThis.sessionStorage): Arrivage | null {
  try {
    const a = JSON.parse(ou.getItem(CLE_ARRIVAGE) ?? "null") as Arrivage | null;
    return typeof a?.dossier === "string" ? a : null;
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
  "carre-30": "iphone.format.carre-30",
  "portrait-a4": "iphone.format.portrait-a4",
  "paysage-a4": "iphone.format.paysage-a4",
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
