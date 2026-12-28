/** Ce qu'une touche demande à l'historique : ⌘Z ou Ctrl+Z annule, avec Maj
 *  rétablit. */
export function annulationTapee(
  e: Pick<KeyboardEvent, "key" | "metaKey" | "ctrlKey" | "shiftKey" | "altKey">,
): "annuler" | "retablir" | null {
  if (!(e.metaKey || e.ctrlKey) || e.altKey || e.key.toLowerCase() !== "z") return null;
  return e.shiftKey ? "retablir" : "annuler";
}
