// Le titre et le sous-titre de la première à l'écran, au corps et dans la face
// que `cover.rs` imprime. Le corps sort en part de la largeur du plat (`cqw`) :
// le même style sert l'éditeur de couverture et le livre d'Envoi.

import { CSSProperties, useSyncExternalStore } from "react";
import {
  Album,
  corpsPremiere,
  PT_MM,
  Slot,
  SUBTITLE_PT_AT_210,
  TITLE_INSET,
  TITLE_PT_AT_210,
} from "./album";
import { surLaPhoto } from "./cadre";
import {
  faceObjetManque,
  familleObjet,
  measureMm,
  pile,
  surLaFace,
  tourDeFace,
} from "./font";

export function useStylePremiere(
  album: Album,
  titre: string,
  sousTitre = "",
  photo: Slot | undefined = album.cover?.photo ?? undefined,
): {
  titre: CSSProperties;
  sousTitre: CSSProperties;
  /** Quelles lignes s'impriment en blanc, sur la photo (`premiereSurPhoto`). */
  surPhoto: { titre: boolean; sousTitre: boolean };
} {
  useSyncExternalStore(surLaFace, tourDeFace, tourDeFace);
  const w = album.trim_mm.w;
  const police = album.police_titres;
  // La face des titres (T-s2) ; le sous-titre reste dans la face du livre.
  const famille = police && !faceObjetManque(police.fichier) ? familleObjet(police) : undefined;
  const taille = (pt: number, texte: string, f?: string) =>
    `${(100 * corpsPremiere(pt, w, (mm) => measureMm(texte, mm, f))) / w}cqw`;
  return {
    surPhoto: premiereSurPhoto(album.trim_mm, titre, sousTitre, photo, measureMm, famille),
    titre: {
      fontFamily: famille && pile(famille),
      fontSize: taille(TITLE_PT_AT_210, titre, famille),
    },
    sousTitre: { fontSize: taille(SUBTITLE_PT_AT_210, sousTitre) },
  };
}

/** Le titre et le sous-titre tiennent-ils sur la photo ? Pleine, elle passe
 *  sous eux ; rétrécie, une ligne qui en sort s'imprime à l'encre du papier.
 *  Les lignes de base sont celles de `cover.rs::draw_front`. */
export function premiereSurPhoto(
  trim: { w: number; h: number },
  titre: string,
  sousTitre: string,
  photo: Slot | undefined,
  mesure: (texte: string, mm: number, famille?: string) => number,
  famille?: string,
): { titre: boolean; sousTitre: boolean } {
  if (!photo) return { titre: false, sousTitre: false };
  const { w, h } = trim;
  const base = h * (1 - TITLE_INSET);
  const sur = (pt: number, texte: string, y: number, f?: string) => {
    const corps = corpsPremiere(pt, w, (mm) => mesure(texte, mm, f));
    const surface = { x: 0, y: 0, w, h };
    return surLaPhoto(photo, surface, w * TITLE_INSET, y, corps, mesure(texte, corps, f));
  };
  const ecart = sousTitre ? TITLE_PT_AT_210 * (w / 210) * PT_MM * 1.25 : 0;
  return {
    titre: sur(TITLE_PT_AT_210, titre, base - ecart, famille),
    sousTitre: sur(SUBTITLE_PT_AT_210, sousTitre, base),
  };
}
