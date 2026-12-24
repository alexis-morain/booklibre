// L'export du PDF sur iPhone, sa part sans écran (i5) : ce qu'une page
// rechargée par iOS doit retrouver, et les phrases du contrôle dont le geste
// n'existe que sur un ordinateur.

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

/** Les règles que seule la retouche répare. Tant que l'iPhone ne l'a pas, il
 *  dit le défaut, et le seul geste d'ici quand le défaut bloque. */
const CONSTATS = [
  "imposition",
  "legende_coupee",
  "couverture_vide",
  "objet_coupe",
  "objet_pli",
  "case_carnet",
  "sticker_inconnu",
  "quatrieme_deborde",
  "quatrieme_resolution",
  "quatrieme_codes",
  "couverture_resolution",
  "carte_vide",
  "legende_reduite",
  "legende_peu_contrastee",
] as const;

/** Ce qui ne va pas, et le geste qu'un iPhone sait faire. */
export function phraseSurIphone(d: Defaut): string {
  if (d.regle === "police_desaccord") return t("iphone.export.defaut.police");
  if (d.regle === "fond_perdu") return t("iphone.export.defaut.fond_perdu");
  if (d.regle === "resolution") return t("iphone.export.defaut.resolution");
  if (d.regle === "format_sans_produit") return t("iphone.commande.format");
  if (d.regle.startsWith("fichier_")) return t("iphone.export.defaut.fichier");
  if (d.regle === "pagination") return t("iphone.export.defaut.pagination");
  const constat = CONSTATS.find((r) => r === d.regle);
  if (constat) {
    const dit = t(`iphone.export.defaut.${constat}`);
    return d.bloquant ? `${dit} ${t("iphone.export.defaut.recomposer")}` : dit;
  }
  return phraseSimple(d) ?? `${phraseDefaut(d, "cause")} ${phraseDefaut(d, "remede")}`.trim();
}

/** Une annulation n'est pas une panne. */
export const estAnnule = (e: unknown): boolean => String(e).includes("export annulé");
