// L'export du PDF sur iPhone, sa part sans écran (i5) : ce qu'une page
// rechargée par iOS doit retrouver, et les phrases du contrôle dont le geste
// n'existe que sur un ordinateur.

import type { Album } from "./album";
import type { Defaut } from "./bridge";
import { phraseSimple } from "./envoi";
import { t } from "./i18n";
import { phraseDefaut } from "./moteur";

const CLE = "iphone.export";

type Stockage = Pick<Storage, "getItem" | "setItem" | "removeItem">;

/** L'écran d'export ouvert : son album, et le jeton du rendu lancé. */
export interface ExportRetenu {
  album: string;
  jeton: string | null;
}

export function retenirExport(
  e: ExportRetenu | null,
  ou: Stockage = globalThis.sessionStorage,
): void {
  try {
    if (e) ou.setItem(CLE, JSON.stringify(e));
    else ou.removeItem(CLE);
  } catch {
    // Sans stockage, une page rechargée revient à l'album.
  }
}

export function relireExport(ou?: Stockage): ExportRetenu | null {
  try {
    const lu = JSON.parse((ou ?? globalThis.sessionStorage).getItem(CLE) ?? "null");
    if (typeof lu?.album !== "string") return null;
    return { album: lu.album, jeton: typeof lu.jeton === "string" ? lu.jeton : null };
  } catch {
    return null;
  }
}

/** Une photo retirée, et l'album qu'on rendrait. */
export interface Retiree {
  dir: string;
  avant: Album;
  /** L'album né du retrait, `null` tant que l'app ne l'a pas posé. */
  apres: Album | null;
  planche: number;
}

/** Le retrait tel qu'il vaut pour l'album d'aujourd'hui. « Remettre » repose
 *  l'album d'avant tout entier : dès qu'autre chose a changé depuis (une
 *  retouche ouverte par le feuilletage), il l'effacerait, donc il disparaît. */
export function suiteDuRetrait(r: Retiree | null, album: Album): Retiree | null {
  if (!r) return null;
  if (r.apres === null) return album === r.avant ? r : { ...r, apres: album };
  return r.apres === album ? r : null;
}

/** Au retour sur l'écran : un retrait jamais posé ne dit plus rien. */
export const retraitAuRetour = (r: Retiree, album: Album): Retiree | null =>
  r.apres === null ? null : suiteDuRetrait(r, album);

/** Une page de gauche verrouillée garde son côté quand elle perd une photo :
 *  seule la dernière à partir la libère. */
const coincee = (s: Album["spreads"][number]): boolean =>
  !!s.locked && s.template.endsWith("_verso") && s.slots.length > 1;

/** Où la retouche de l'iPhone répare ce défaut, ou `null`. Elle change la
 *  disposition et les photos, rien d'autre : ni légende, ni bloc, ni
 *  couverture. Et rien si la case ne porte plus la photo du rapport. */
export function aRetoucher(d: Defaut, album: Album): { planche: number; cellule: number | null } | null {
  const planche = d.planche === undefined ? undefined : album.spreads[d.planche - 1];
  if (!planche || d.planche === undefined) return null;
  // La page collée : une photo s'en va, un bloc ou un ornement non.
  if (d.regle === "imposition")
    return planche.slots.length > 0 && !planche.objets?.length && !coincee(planche)
      ? { planche: d.planche, cellule: null }
      : null;
  if (!["resolution", "case_carnet", "legende_coupee"].includes(d.regle)) return null;
  const photo = d.case === undefined ? undefined : planche.slots[d.case];
  if (!photo || d.case === undefined || (d.src && d.src !== photo.src)) return null;
  return { planche: d.planche, cellule: d.case };
}

/** Le remède, quand la retouche est offerte. Une planche verrouillée garde sa
 *  disposition : il n'y reste que les photos, et remplacer ne répare que la
 *  définition. */
function remedeRetouche(d: Defaut, album: Album): string | null {
  const ou = aRetoucher(d, album);
  if (!ou) return null;
  if (album.spreads[ou.planche - 1].locked)
    return t(d.regle === "resolution" ? "iphone.export.retouche.verrou" : "iphone.export.retouche.verrou.retirer");
  return t(d.regle === "resolution" ? "iphone.export.retouche.resolution" : "iphone.export.retouche.disposition");
}

/** Les règles que cet écran ne répare pas lui-même : il dit le défaut, puis la
 *  retouche quand elle suffit, sinon de composer à nouveau si ça bloque. */
const CONSTATS = [
  "imposition",
  "legende_coupee",
  "couverture_vide",
  "objet_coupe",
  "objet_pli",
  "case_carnet",
  "contour_inconnu",
  "sticker_inconnu",
  "quatrieme_deborde",
  "quatrieme_resolution",
  "quatrieme_codes",
  "couverture_resolution",
  "carte_fond",
  "carte_vide",
  "legende_reduite",
  "legende_peu_contrastee",
] as const;

/** Ce qui ne va pas, et le geste qu'un iPhone sait faire. Sans album, la
 *  phrase ne promet aucune retouche : aucun bouton ne l'accompagne. */
export function phraseSurIphone(d: Defaut, album?: Album): string {
  const retouche = album ? remedeRetouche(d, album) : null;
  if (d.regle === "police_desaccord") return t("iphone.export.defaut.police");
  if (d.regle === "fond_perdu") return t("iphone.export.defaut.fond_perdu");
  if (d.regle === "resolution")
    return retouche
      ? `${t("iphone.export.defaut.resolution.dit")} ${retouche}`
      : t("iphone.export.defaut.resolution");
  if (d.regle === "format_sans_produit") return t("iphone.commande.format");
  if (d.regle.startsWith("fichier_")) return t("iphone.export.defaut.fichier");
  if (d.regle === "pagination") return t("iphone.export.defaut.pagination");
  const constat = CONSTATS.find((r) => r === d.regle);
  if (constat) {
    const dit = t(`iphone.export.defaut.${constat}`);
    if (retouche) return `${dit} ${retouche}`;
    return d.bloquant ? `${dit} ${t("iphone.export.defaut.recomposer")}` : dit;
  }
  return phraseSimple(d) ?? `${phraseDefaut(d, "cause")} ${phraseDefaut(d, "remede")}`.trim();
}

/** Une annulation n'est pas une panne. */
export const estAnnule = (e: unknown): boolean => String(e).includes("export annulé");
