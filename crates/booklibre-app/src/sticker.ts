// Les stickers compilés dans le moteur, tenus une fois pour la vie de la
// fenêtre.
//
// **Même principe qu'`ornement.ts`, et pour la même raison** : le catalogue
// vient du moteur (`--dump-stickers`, commande `stickers`, `/__dev/stickers`),
// jamais d'une copie, et le dessin arrive déjà normalisé — absolu, droites et
// cubiques, `y` vers le bas. Le tracé d'un chemin est celui d'`ornement.ts`
// (`attributD`) : le DOM pose un `<path d>`, le canvas un `Path2D` sur la même
// chaîne, donc deux images d'un sticker ne peuvent pas différer.
//
// **Ce qui change d'un ornement** : chaque chemin porte sa couleur (`fill`,
// `#rrggbb`), et elle n'est **jamais** celle de l'objet. Un sticker ne se
// repeint pas, et aucune encre ne suit le fond de la page.

import { langue } from "./i18n";
import { attributD, Chemin } from "./ornement";

/** Un chemin et sa couleur. */
export type CheminPeint = Chemin & { fill: string };

/** `[min_x, min_y, largeur, hauteur]`, repère du SVG, `y` vers le bas. */
export type Dessin = { viewbox: [number, number, number, number]; chemins: CheminPeint[] };

export type Sticker = {
  /** Le pack **et** l'identifiant font l'identité : un second pack peut
   *  réutiliser un identifiant. */
  pack: string;
  id: string;
  titre_fr: string;
  titre_en: string;
  licence: string;
  auteur: string;
  source: string;
  dessin: Dessin;
};

/** Le pack d'essai de S-s1, miroir de `sticker.rs::PACK_DE_TEST`. Le
 *  sélecteur de S-s2 ne doit jamais proposer un sticker qui en vient ; il reste
 *  résoluble, parce qu'un album qui en porte un doit se dessiner. */
export const PACK_DE_TEST = "test";

let catalogue: Sticker[] = [];

/** Poser le catalogue. Appelé une fois par `bridge.ts`, au démarrage. */
export function setStickers(s: Sticker[]): void {
  catalogue = s;
}

export function stickers(): Sticker[] {
  return catalogue;
}

/** Un sticker par son pack et son identifiant, ou `undefined`.
 *
 *  **Un nom inconnu n'est pas une erreur** : un `album.json` se répare à la
 *  main, donc cet état est atteignable. Le moteur ne dessine rien et n'échoue
 *  pas ; l'écran fait pareil. */
export function stickerDe(pack: string, id: string): Sticker | undefined {
  return catalogue.find((s) => s.pack === pack && s.id === id);
}

/** Le titre d'un sticker dans la langue de l'écran (il voyage dans le pack,
 *  comme celui d'un ornement). */
export function titre(s: Sticker): string {
  return langue() === "fr" ? s.titre_fr : s.titre_en;
}

export function attributViewBox(d: Dessin): string {
  return d.viewbox.join(" ");
}

/** Le rapport largeur/hauteur du dessin, que la boîte d'un sticker garde.
 *  Miroir de `sticker.rs::Dessin::rapport`. */
export function rapport(d: Dessin): number {
  return d.viewbox[2] / d.viewbox[3];
}

/** `attributD` d'un chemin peint, ré-exporté pour qu'un appelant de sticker
 *  n'ait pas à importer deux modules pour un seul tracé. */
export const tracé = (c: CheminPeint): string => attributD(c);

/** Peindre un sticker dans un rectangle du canvas, en millimètres et origine
 *  en haut à gauche — le repère de la scène. Chaque chemin dans sa couleur ;
 *  la rotation est posée par l'appelant. */
export function peindre(
  ctx: CanvasRenderingContext2D,
  dessin: Dessin,
  boite: { x: number; y: number; w: number; h: number },
): void {
  const [minx, miny, vw, vh] = dessin.viewbox;
  ctx.save();
  ctx.translate(boite.x, boite.y);
  ctx.scale(boite.w / vw, boite.h / vh);
  ctx.translate(-minx, -miny);
  for (const chemin of dessin.chemins) {
    ctx.fillStyle = chemin.fill;
    ctx.fill(new Path2D(attributD(chemin)), chemin.evenodd ? "evenodd" : "nonzero");
  }
  ctx.restore();
}
