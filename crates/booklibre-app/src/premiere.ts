// Le titre et le sous-titre de la première à l'écran, au corps et dans la face
// que `cover.rs` imprime. Le corps sort en part de la largeur du plat (`cqw`) :
// le même style sert l'éditeur de couverture et le livre d'Envoi.

import { CSSProperties, useSyncExternalStore } from "react";
import { Album, corpsPremiere, SUBTITLE_PT_AT_210, TITLE_PT_AT_210 } from "./album";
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
): { titre: CSSProperties; sousTitre: CSSProperties } {
  useSyncExternalStore(surLaFace, tourDeFace, tourDeFace);
  const w = album.trim_mm.w;
  const police = album.police_titres;
  // La face des titres (T-s2) ; le sous-titre reste dans la face du livre.
  const famille = police && !faceObjetManque(police.fichier) ? familleObjet(police) : undefined;
  const taille = (pt: number, texte: string, f?: string) =>
    `${(100 * corpsPremiere(pt, w, (mm) => measureMm(texte, mm, f))) / w}cqw`;
  return {
    titre: {
      fontFamily: famille && pile(famille),
      fontSize: taille(TITLE_PT_AT_210, titre, famille),
    },
    sousTitre: { fontSize: taille(SUBTITLE_PT_AT_210, sousTitre) },
  };
}
