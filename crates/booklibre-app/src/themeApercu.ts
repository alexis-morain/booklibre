// Les faces d'un thème, pour **regarder** avant de choisir (T-s2).
//
// Un aperçu ne pose rien : les octets viennent de `theme_face_octets` (ou du
// site, dans un navigateur), jamais d'un fichier écrit à côté de l'album.
// Chaque face s'enregistre une fois, sous une famille interne à ce module
// (`booklibre-theme-<id>-titres`), qui ne peut résoudre qu'à ces octets : même
// règle que `font.ts`, pour la même raison — ne jamais nommer une police
// installée. Les mêmes six faces que l'export embarque.

import { themeFaceOctets } from "./bridge";
import type { Theme } from "./theme";

export type Quoi = "texte" | "titres";

/** La famille interne d'une face de thème. */
export function familleApercu(theme: Theme, quoi: Quoi): string {
  return `booklibre-theme-${theme.id}-${quoi}`;
}

const posees = new Map<string, Promise<boolean>>();
const abonnes = new Set<() => void>();
let tour = 0;

/** Un compteur qui ne fait que croître : ce qui se redessine quand une face arrive. */
export function tourDesApercus(): number {
  return tour;
}

export function surLesApercus(cb: () => void): () => void {
  abonnes.add(cb);
  return () => {
    abonnes.delete(cb);
  };
}

/** Enregistrer la face d'un thème, une fois. Vrai quand elle est posée ; faux
 *  quand le thème n'en a pas ou que le navigateur la refuse (l'aperçu garde
 *  alors la face du livre). */
export function chargerFaceApercu(theme: Theme, quoi: Quoi): Promise<boolean> {
  const famille = familleApercu(theme, quoi);
  const deja = posees.get(famille);
  if (deja) return deja;
  const p = (async () => {
    if (typeof document === "undefined") return false;
    const octets = await themeFaceOctets(theme, quoi === "titres");
    if (!octets) return false;
    try {
      const face = await new FontFace(famille, octets, {
        featureSettings: '"liga" 0, "clig" 0, "kern" 0',
      }).load();
      document.fonts.add(face);
      tour += 1;
      abonnes.forEach((cb) => cb());
      return true;
    } catch {
      return false;
    }
  })();
  posees.set(famille, p);
  return p;
}

/** Les faces d'un thème, qu'il en nomme une ou deux : lance les chargements. */
export function chargerFacesApercu(theme: Theme): void {
  void chargerFaceApercu(theme, "titres");
  void chargerFaceApercu(theme, "texte");
}
