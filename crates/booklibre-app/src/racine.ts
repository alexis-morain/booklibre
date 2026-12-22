// Le dossier de photos de l'album ouvert, tel que l'écran le dit.
//
// Le dossier n'est pas écrit dans l'album (schéma 7) : le moteur le retrouve
// à l'ouverture (`booklibre_core::portable` : `lieu.json`, puis le dossier de
// l'album et ses parents, par l'empreinte des photos) et le rend dans
// `OpenedAlbum.racine`.
//
// `introuvable` : aucune photo de l'album nulle part ; l'aperçu tourne sur les
// vignettes, l'export pleine résolution ne marchera pas.
// `incomplet` : le dossier est trouvé, mais des photos de l'album n'y sont pas.
// `a-revoir` : la version Mac App Store ne peut plus le lire (pas de
// marque-page, ou un marque-page que le système ne résout plus) ; il passe
// devant : sous le bac à sable, « introuvable » peut n'être qu'un accès fermé.
//
// Les trois ont la même issue, un bouton qui rouvre le choix du dossier : le
// moteur n'accepte que celui qui porte les photos, par leur empreinte.

import type { OpenedAlbum } from "./album";
import { t } from "./i18n";

export type EtatRacine = "present" | "introuvable" | "incomplet" | "a-revoir";

export function etatRacine(
  o: Pick<OpenedAlbum, "root_present" | "dossier_a_revoir" | "manquantes">,
): EtatRacine {
  if (o.dossier_a_revoir) return "a-revoir";
  if (!o.root_present) return "introuvable";
  return (o.manquantes ?? 0) > 0 ? "incomplet" : "present";
}

/** Pourquoi le dossier rechoisi n'est pas celui de l'album, en phrase :
 *  le moteur refuse par un code (`portable::juger_dossier_choisi`), traduit
 *  ici. Null pour toute autre erreur, qui garde la phrase générique. */
export function refusRevoir(erreur: string): string | null {
  const m = /refus-revoir:manquantes:(\d+):(\d+)/.exec(erreur);
  if (m) return t("racine.revoir.manquantes", { n: m[1], total: m[2] });
  return null;
}
