// Ce que la création sait du dossier choisi. Le compte et les miniatures des
// en-têtes arrivent tout de suite ; huit photos nettes les remplacent dès
// qu'elles sont lues, et leur panne laisse les miniatures en place.

import { useEffect, useState } from "react";
import { photosDossier, survolDossier } from "./bridge";
import type { LectureDossier } from "./Creation";

export function useSurvol(dossier: string | null | undefined): LectureDossier {
  const [survol, setSurvol] = useState<LectureDossier>(null);
  useEffect(() => {
    setSurvol(null);
    if (!dossier) return;
    let vivant = true;
    void (async () => {
      try {
        const lu = await survolDossier(dossier);
        if (!vivant) return;
        setSurvol(lu);
        if (lu.photos === 0) return;
        const nettes = await photosDossier(dossier).catch(() => []);
        if (vivant && nettes.length > 0) setSurvol({ ...lu, miniatures: nettes });
      } catch {
        if (vivant) setSurvol("echec");
      }
    })();
    return () => {
      vivant = false;
    };
  }, [dossier]);
  return survol;
}
