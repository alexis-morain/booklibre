// Le titre et le sous-titre de la première, au corps, à la hauteur et dans la
// face que `cover.rs` imprime : l'éditeur, le livre en volume et l'iPhone
// lisent la même mise en place.

import { useMemo, useSyncExternalStore } from "react";
import { surLaPhoto } from "./cadre";
import {
  PT_MM,
  SUBTITLE_PT_AT_210,
  TITLE_INSET,
  TITLE_PT_AT_210,
  titreDuLivre,
  type Album,
  type Cover,
  type Police,
  type Rect,
  type Slot,
} from "./album";
import { faceObjetManque, familleObjet, measureMm, surLaFace, tourDeFace } from "./font";
import type { Measure } from "./scene";
import { tailleReglee } from "./styleCouverture";

/** L'interligne d'un titre sur le sous-titre, en multiples de son corps. */
const TITLE_LEADING = 1.25;
/** Ce que descend un jambage sous sa ligne de base. */
const JAMBAGE = 0.3;

/** Trop large entre les deux retraits, une ligne est réduite à cette place :
 *  `cover.rs::reduire`. En points. */
export function reduire(pt: number, trimW: number, mesure: (pt: number) => number): number {
  const large = mesure(pt);
  const place = trimW * (1 - 2 * TITLE_INSET);
  return large <= place ? pt : (pt * place) / large;
}

/** Les corps imprimés, en points, et les lignes de base, en millimètres depuis
 *  le bas du panneau. */
export interface Premiere {
  titrePt: number;
  titreY: number;
  sousTitrePt: number;
  sousTitreY: number;
}

/** La mise en place : `cover.rs::premiere`, expression pour expression. */
export function premiere(
  panneau: Rect,
  cover: Cover,
  mesureTitre: (pt: number) => number,
  mesureSousTitre: (pt: number) => number,
): Premiere {
  const echelle = panneau.w / 210;
  const titreNominal = TITLE_PT_AT_210 * echelle;
  const sousNominal = SUBTITLE_PT_AT_210 * echelle;
  const titreRegle = tailleReglee(cover, "titre");
  const sousRegle = tailleReglee(cover, "sousTitre");
  const titrePt = reduire(titreRegle ?? titreNominal, panneau.w, mesureTitre);
  const sousTitrePt = reduire(sousRegle ?? sousNominal, panneau.w, mesureSousTitre);
  const y = panneau.y + panneau.h * TITLE_INSET;
  const seul = !cover.subtitle;
  if (titreRegle === undefined && sousRegle === undefined) {
    const titreY = seul ? y : y + titreNominal * PT_MM * TITLE_LEADING;
    return { titrePt, titreY, sousTitrePt, sousTitreY: y };
  }
  const [bas, nominal] = seul ? [titrePt, titreNominal] : [sousTitrePt, sousNominal];
  const base = y + Math.max(0, bas - nominal) * PT_MM * JAMBAGE;
  const partTitre = TITLE_LEADING * (1 - SUBTITLE_PT_AT_210 / TITLE_PT_AT_210);
  const titreY = seul ? base : base + (titrePt * partTitre + sousTitrePt * TITLE_LEADING) * PT_MM;
  return { titrePt, titreY, sousTitrePt, sousTitreY: base };
}

/** La famille d'une police de l'album, tant que son fichier est là ; sinon rien,
 *  la face du livre. */
export const familleDe = (p: Police | undefined) =>
  p && !faceObjetManque(p.fichier) ? familleObjet(p) : undefined;

/** Les faces des deux lignes ; celle du titre vaut aussi pour le dos
 *  (`Cover::police_du_titre`). */
export const famillesPremiere = (album: Album) => ({
  titre: familleDe(album.cover?.title_police ?? album.police_titres),
  sousTitre: familleDe(album.cover?.subtitle_police),
});

/** La mise en place de cet album, mesurée dans les faces données. */
export function poserPremiere(
  album: Album,
  mesure: Measure,
  familles: { titre?: string; sousTitre?: string },
): Premiere {
  const cover = album.cover ?? { title: album.title };
  const { w, h } = album.trim_mm;
  return premiere(
    { x: 0, y: 0, w, h },
    cover,
    (pt) => mesure(titreDuLivre(album), pt * PT_MM, familles.titre),
    (pt) => mesure(cover.subtitle ?? "", pt * PT_MM, familles.sousTitre),
  );
}

/** Le titre et le sous-titre tiennent-ils sur la photo ? Pleine, elle passe
 *  sous eux ; rétrécie, une ligne qui en sort s'imprime à l'encre du papier. */
export function premiereSurPhoto(
  album: Album,
  pose: Premiere,
  mesure: Measure,
  familles: { titre?: string; sousTitre?: string },
  photo: Slot | null | undefined = album.cover?.photo,
): { titre: boolean; sousTitre: boolean } {
  if (!photo) return { titre: false, sousTitre: false };
  const { w, h } = album.trim_mm;
  const sur = (texte: string, pt: number, y: number, famille?: string) => {
    const mm = pt * PT_MM;
    const surface = { x: 0, y: 0, w, h };
    return surLaPhoto(photo, surface, w * TITLE_INSET, h - y, mm, mesure(texte, mm, famille));
  };
  return {
    titre: sur(titreDuLivre(album), pose.titrePt, pose.titreY, familles.titre),
    sousTitre: sur(album.cover?.subtitle ?? "", pose.sousTitrePt, pose.sousTitreY, familles.sousTitre),
  };
}

/** Les faces, la mise en place et l'encre, relues quand une police arrive.
 *  `photo` : celle qu'un geste en cours montre, à la place de l'enregistrée. */
export function usePremiere(album: Album, photo = album.cover?.photo) {
  const tour = useSyncExternalStore(surLaFace, tourDeFace, tourDeFace);
  return useMemo(() => {
    const familles = famillesPremiere(album);
    const pose = poserPremiere(album, measureMm, familles);
    const surPhoto = premiereSurPhoto(album, pose, measureMm, familles, photo);
    return { familles, pose, surPhoto };
  }, [album, photo, tour]);
}
