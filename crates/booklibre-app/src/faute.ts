import { t } from "./i18n";

/** Une erreur dite à la personne : une phrase d'abord, le détail brut replié
 *  derrière. Un `String(e)` ne paraît jamais seul à l'écran. */
export type Fault = { quoi: string; detail: string };

/** Le refus d'ouvrir un album qu'une synchro reçoit est déjà une phrase : elle
 *  passe devant celle de l'appelant (« A-t-il été déplacé ? » serait faux). */
export function fault(quoi: string, e: unknown): Fault {
  const refus = t("synchro.ouvrir.reception");
  return { quoi: e === refus ? refus : quoi, detail: String(e) };
}
