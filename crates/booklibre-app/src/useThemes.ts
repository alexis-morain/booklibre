import { useSyncExternalStore } from "react";
import { surLesThemes, themes, type Theme } from "./theme";

/** Les thèmes du moteur, et l'écran qui se redessine quand ils arrivent. */
export function useThemes(): Theme[] {
  return useSyncExternalStore(surLesThemes, themes, themes);
}
