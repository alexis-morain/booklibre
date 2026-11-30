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

import { useSyncExternalStore } from "react";
import { langue } from "./i18n";
import { attributD, Chemin } from "./ornement";
import { Theme, themeDe } from "./theme";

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

/** Le pack d'essai de S-s1, miroir de `sticker.rs::PACK_DE_TEST`. **Il ne
 *  voyage jamais jusqu'ici** : le moteur ne le met ni dans la commande
 *  `stickers`, ni dans `--dump-stickers` sans drapeau de test. Le nom n'est
 *  gardé que pour les tests, qui le lisent avec ce drapeau. */
export const PACK_DE_TEST = "test";

/** Ce que le sélecteur propose : `sticker::exposes()`, jamais le pack d'essai. */
let catalogue: Sticker[] = [];
/** Ce que le moteur connaît (`sticker::catalogue()`), pack d'essai compris :
 *  c'est avec lui que l'écran dessine, parce que le prévol et le PDF le
 *  résolvent aussi, et que l'écran et le PDF doivent être d'accord. */
let connus: Sticker[] = [];
let version = 0;
const abonnes = new Set<() => void>();

function prevenir(): void {
  version += 1;
  for (const cb of abonnes) cb();
}

/** Poser les stickers **proposés**. Appelé une fois par `bridge.ts`, au
 *  démarrage, sans rien bloquer : les planches déjà à l'écran sont prévenues
 *  (`useStickers`) et se redessinent, au lieu de montrer « Sticker absent »
 *  jusqu'au prochain geste. */
export function setStickers(s: Sticker[]): void {
  catalogue = s;
  prevenir();
}

/** Poser tout ce que le moteur connaît, de quoi dessiner. Absent, `stickerDe`
 *  se contente des proposés. */
export function setStickersConnus(s: Sticker[]): void {
  connus = s;
  prevenir();
}

/** S'abonner aux changements du catalogue, à la manière de
 *  `useSyncExternalStore`. */
export function surStickers(cb: () => void): () => void {
  abonnes.add(cb);
  return () => abonnes.delete(cb);
}

/** Un composant qui dessine un sticker lit ceci : il se refait quand le
 *  catalogue arrive. */
export function useStickers(): number {
  return useSyncExternalStore(
    surStickers,
    () => version,
    () => version,
  );
}

/** Les stickers que le sélecteur propose. */
export function stickers(): Sticker[] {
  return catalogue;
}

/** Un sticker par son pack et son identifiant, ou `undefined`, parmi tout ce
 *  que le moteur connaît : même règle que `sticker_inconnu` au prévol.
 *
 *  **Un nom inconnu n'est pas une erreur** : un `album.json` se répare à la
 *  main, donc cet état est atteignable. Le moteur ne dessine rien et n'échoue
 *  pas ; l'écran fait pareil. */
export function stickerDe(pack: string, id: string): Sticker | undefined {
  const egal = (s: Sticker) => s.pack === pack && s.id === id;
  return connus.find(egal) ?? catalogue.find(egal);
}

export type GroupeSticker = {
  cle: "theme" | "tous";
  /** Le thème nommé par un groupe `theme`. */
  theme?: Theme;
  stickers: Sticker[];
};

/** Les stickers proposés, rangés : ceux du thème de l'album d'abord, dans
 *  l'ordre où le thème les nomme, puis tous les autres. Un sticker n'apparaît
 *  qu'une fois, un groupe vide n'existe pas, un identifiant que le pack n'a
 *  pas est passé. Le thème désigne un sticker par son identifiant seul. */
export function groupes(themeId: string | undefined): GroupeSticker[] {
  const theme = themeId === undefined ? undefined : themeDe(themeId);
  const out: GroupeSticker[] = [];
  const pris = new Set<Sticker>();
  if (theme?.stickers?.length) {
    const dedans: Sticker[] = [];
    for (const id of theme.stickers) {
      const s = catalogue.find((c) => c.id === id && !pris.has(c));
      if (s) {
        dedans.push(s);
        pris.add(s);
      }
    }
    if (dedans.length > 0) out.push({ cle: "theme", theme, stickers: dedans });
  }
  const reste = catalogue.filter((s) => !pris.has(s));
  if (reste.length > 0) out.push({ cle: "tous", stickers: reste });
  return out;
}

export type Attribution = { pack: string; licences: string[]; auteurs: string[] };

/** Une ligne par pack proposé, licences et auteurs lus de ses stickers :
 *  ce que À propos écrit vient des métadonnées, jamais d'un texte en dur. */
export function attributions(): Attribution[] {
  const par = new Map<string, Attribution>();
  for (const s of catalogue) {
    let a = par.get(s.pack);
    if (!a) par.set(s.pack, (a = { pack: s.pack, licences: [], auteurs: [] }));
    if (!a.licences.includes(s.licence)) a.licences.push(s.licence);
    if (!a.auteurs.includes(s.auteur)) a.auteurs.push(s.auteur);
  }
  return [...par.values()];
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

/** La boîte de remplacement d'un sticker que le catalogue ne porte pas : un
 *  cadre pointillé et le libellé, dans la boîte de l'objet, pour qu'on le voie,
 *  le choisisse et le supprime. Le PDF n'en dessine rien — c'est le prévol qui
 *  le dit (`sticker_inconnu`). Même repère que [`peindre`], en millimètres. */
export function peindreAbsent(
  ctx: CanvasRenderingContext2D,
  boite: { x: number; y: number; w: number; h: number },
  libelle: string,
): void {
  ctx.save();
  ctx.strokeStyle = "rgba(51, 48, 41, 0.55)";
  ctx.fillStyle = "rgba(51, 48, 41, 0.7)";
  ctx.lineWidth = 0.4;
  ctx.setLineDash([1.5, 1]);
  ctx.strokeRect(boite.x, boite.y, boite.w, boite.h);
  ctx.setLineDash([]);
  ctx.font = "3px sans-serif";
  ctx.textAlign = "center";
  ctx.textBaseline = "middle";
  ctx.fillText(libelle, boite.x + boite.w / 2, boite.y + boite.h / 2, boite.w);
  ctx.restore();
}
