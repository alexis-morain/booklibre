/** Ce qu'une touche demande à l'historique : ⌘Z ou Ctrl+Z annule, avec Maj
 *  rétablit. */
export function annulationTapee(
  e: Pick<KeyboardEvent, "key" | "metaKey" | "ctrlKey" | "shiftKey" | "altKey">,
): "annuler" | "retablir" | null {
  if (!(e.metaKey || e.ctrlKey) || e.altKey || e.key.toLowerCase() !== "z") return null;
  return e.shiftKey ? "retablir" : "annuler";
}

/** Le champ a-t-il sa propre annulation ? Oui, sauf s'il vient de vider son
 *  texte dans l'album (`champRendu`) : il n'a plus rien à défaire, et ⌘Z doit
 *  défaire ce qu'il a ajouté. */
export function tientSonAnnulation(el: Element | null): boolean {
  return el !== null && /^(INPUT|SELECT|TEXTAREA)$/.test(el.tagName) && !(el as HTMLElement).dataset?.rendu;
}

/** La marque de `tientSonAnnulation`, à poser dans `dataset`. */
export const champRendu = (rendu: boolean): { rendu?: string } => (rendu ? { rendu: "oui" } : {});
