// Les cartes d'un album de voyage, tenues une fois par album ouvert, et le seul
// endroit qui sait transformer leur dessin en tracé.
//
// **Le dessin vient du moteur, jamais d'un second calcul.** `carte::dessiner`
// est celui du PDF : le moteur le rend par plage d'étapes (`--dump-cartes`,
// commande `cartes`), et l'écran ne projette rien, ne simplifie rien, ne
// découpe rien. Une côte que l'écran montre est une côte que le papier
// imprime, parce qu'il n'y a qu'un dessin.
//
// Comme pour `ornement.ts`, **un seul tracé pour les deux rendus** : le DOM pose
// des `<path d>`, le canvas des `Path2D` construits sur la même chaîne
// (`attributD`). La scène, elle, ne sait que la plage : la parité Rust/TypeScript
// porte sur la boîte, l'angle et l'identité.

import { attributD, Chemin } from "./ornement";

/** Comment un calque se pose, en mm **à la taille du dessin** : la mise à
 *  l'échelle de la boîte (`viewBox`, ou `ctx.scale`) les met à la taille de
 *  la page, épaisseurs et tirets compris. Miroir de `carte::Style`. */
export type StyleCalque =
  | { style: "remplir" }
  | { style: "tracer"; epaisseur_mm: number; pointille?: [number, number] | null };

export type Calque = {
  role: string;
  style: StyleCalque;
  /** `#rrggbb`, celle de la palette (`carte::Encres`, C-s3a) : le moteur l'a
   *  déjà résolue, l'écran ne choisit aucune encre. Une palette qui a une mer
   *  la pose en premier calque (`fond`), sous tout le reste. */
  encre: string;
  /** Le contour de même encre d'un calque rempli : recolle les moitiés d'un
   *  polygone coupé à l'antiméridien. */
  contour_mm?: number;
  chemins: Chemin[];
};

/** Un numéro ou un nom posé par le moteur (`carte::Texte`, C-s2) : le début
 *  de sa ligne de base et son corps, en mm du dessin, dans la police de
 *  l'album. Absent d'une carte de voyage. */
export type TexteCarte = {
  role: "nom" | "numero";
  texte: string;
  x: number;
  y: number;
  corps_mm: number;
  encre: string;
};

/** `viewbox` est `[0, 0, largeur, hauteur]` en mm, `y` vers le bas. */
export type DessinCarte = {
  viewbox: [number, number, number, number];
  niveau: string;
  calques: Calque[];
  /** Les numéros et les noms des épingles, déjà placés par le moteur. */
  textes?: TexteCarte[];
  /** Les noms sans place, tus par le moteur (il les compte, l'écran n'en sait rien de plus). */
  noms_tus?: number;
};

/** D'où une carte tire ses lieux : la plage d'étapes d'un voyage (`fin`
 *  exclue), ou les photos de l'album. Aplatie comme dans `album.json`. Miroir
 *  de `model.rs::SourceCarte`. */
export type SourceCarte = { debut: number; fin: number } | { source: "photos" };

/** Les réglages d'une carte, tels qu'`album.json` les écrit : un réglage par
 *  défaut est absent. Miroir de `carte::ReglagesCarte`. */
export type ReglagesCarte = {
  palette?: "papier" | "encre_noire" | "sepia" | "nuit" | "theme";
  forme?: "goutte" | "disque" | "disque_numerote";
  taille_mm?: number;
  couleur_epingle?: string;
  noms?: boolean;
  relier?: boolean;
  cadrage?: { lat: number; lon: number; demi_km: number };
  lieux?: Record<string, { masque?: boolean; nom?: string }>;
};

/** Le cadrage d'une carte : son centre et la moitié de son plus grand côté,
 *  en kilomètres au centre. Miroir de `carte::Cadrage`. */
export type Cadrage = { lat: number; lon: number; demi_km: number };

export const PALETTES = ["papier", "encre_noire", "sepia", "nuit", "theme"] as const;
export type Palette = (typeof PALETTES)[number];
export const FORMES = ["goutte", "disque", "disque_numerote"] as const;
export type Forme = (typeof FORMES)[number];
/** Les bornes de la taille d'une épingle, en mm. Miroir de `carte::reglages`. */
export const TAILLE_MIN_MM = 2;
export const TAILLE_MAX_MM = 20;
export const TAILLE_DEFAUT_MM = 6;

/** Un lieu de la carte, pour la liste du panneau. Miroir de `carte::LieuDeCarte`. */
export type LieuDeCarte = {
  id: string;
  nom: string;
  renomme?: string;
  photos: number;
  masque: boolean;
};

/** Ce que le moteur dit d'une carte pour le panneau (C-s4). Miroir de
 *  `carte::InfosCarte`. `raison` est la phrase du prévol quand elle ne dessine
 *  rien. */
export type InfosCarte = {
  raison?: "carte_vide" | "carte_vide.photos" | "carte_vide.un_lieu" | "carte_vide.masques";
  rapport?: number;
  cadrage?: Cadrage;
  relie_par_defaut: boolean;
  lieux: LieuDeCarte[];
  nuanciers: { palette: Palette; mer?: string; terre: string; epingle: string }[];
};

/** Ce qui identifie une carte de l'album : sa source et ses réglages. Un objet
 *  `carte` d'`album.json` comme un rôle `carte` de la scène l'est. */
export type IdentiteCarte = SourceCarte & { reglages?: ReglagesCarte };

/** Une carte dessinée par le moteur (`carte::CarteDessinee`) : son identité, la
 *  largeur de la boîte pour laquelle elle l'a été, et le dessin. */
export type CarteDessinee = IdentiteCarte & { largeur_mm: number; dessin: DessinCarte };

let dessins: CarteDessinee[] = [];

/** Les réglages sans ce qui vaut le défaut (ce que `album.json` n'écrit pas),
 *  en une chaîne aux clés triées : deux écritures du même réglage (clé omise
 *  ou écrite à sa valeur par défaut, ordre des clés) donnent la même. */
export function cleReglages(r: ReglagesCarte | undefined): string {
  const tries = (o: Record<string, unknown>): Record<string, unknown> =>
    Object.fromEntries(Object.keys(o).sort().map((k) => [k, o[k]]));
  const net: Record<string, unknown> = {};
  const v = r ?? {};
  if (v.palette !== undefined && v.palette !== "papier") net.palette = v.palette;
  if (v.forme !== undefined && v.forme !== "goutte") net.forme = v.forme;
  if (v.taille_mm !== undefined && v.taille_mm !== 6) net.taille_mm = v.taille_mm;
  if (v.couleur_epingle != null) net.couleur_epingle = v.couleur_epingle;
  if (v.noms === false) net.noms = false;
  if (v.relier != null) net.relier = v.relier;
  if (v.cadrage != null) net.cadrage = tries(v.cadrage as Record<string, unknown>);
  const lieux: Record<string, unknown> = {};
  for (const id of Object.keys(v.lieux ?? {}).sort()) {
    const l = v.lieux![id];
    const e: Record<string, unknown> = {};
    if (l.masque) e.masque = true;
    if (l.nom != null) e.nom = l.nom;
    if (Object.keys(e).length) lieux[id] = tries(e);
  }
  if (Object.keys(lieux).length) net.lieux = lieux;
  return JSON.stringify(tries(net));
}

/** La clé de la source d'une carte. */
export function cleSource(s: SourceCarte): string {
  return "source" in s && s.source === "photos" ? "photos" : `${(s as { debut: number }).debut}-${(s as { fin: number }).fin}`;
}

/** Poser les cartes de l'album qui vient de s'ouvrir. */
export function setCartes(liste: CarteDessinee[]): void {
  dessins = Array.isArray(liste) ? liste : [];
}

/** Le dessin d'une carte, ou `undefined` : sa source ne donne rien (voyage
 *  disparu, plage hors du voyage, photos sans itinéraire). **Ce n'est pas une
 *  erreur** — le moteur ne dessine rien non plus, et le prévol le dit
 *  (`carte_vide`). Le dessin est celui de la même source et des mêmes
 *  réglages, à la largeur de boîte la plus proche de `largeurMm` (une boîte
 *  qu'on vient de redimensionner garde son dessin jusqu'au rechargement). */
export function carteDe(c: IdentiteCarte, largeurMm?: number): DessinCarte | undefined {
  const source = cleSource(c);
  const reglages = cleReglages(c.reglages);
  let meilleur: CarteDessinee | undefined;
  for (const d of dessins) {
    if (cleSource(d) !== source || cleReglages(d.reglages) !== reglages) continue;
    if (
      !meilleur ||
      (largeurMm !== undefined &&
        Math.abs(d.largeur_mm - largeurMm) < Math.abs(meilleur.largeur_mm - largeurMm))
    ) {
      meilleur = d;
    }
  }
  return meilleur?.dessin;
}

/** Le rapport largeur/hauteur que la boîte d'une carte garde. Miroir de
 *  `carte::Dessin::rapport`. */
export function rapportCarte(d: DessinCarte): number {
  return d.viewbox[2] / d.viewbox[3];
}

export function attributViewBox(d: DessinCarte): string {
  return d.viewbox.join(" ");
}

/** Les attributs SVG d'un calque, pour le DOM. Les mêmes valeurs que
 *  `peindre` pose au canvas, et que l'émetteur PDF écrit dans son flux. */
export function attributsCalque(c: Calque): {
  fill: string;
  stroke: string;
  strokeWidth?: number;
  strokeDasharray?: string;
} {
  if (c.style.style === "remplir") {
    return c.contour_mm === undefined
      ? { fill: c.encre, stroke: "none" }
      : { fill: c.encre, stroke: c.encre, strokeWidth: c.contour_mm };
  }
  const p = c.style.pointille;
  return {
    fill: "none",
    stroke: c.encre,
    strokeWidth: c.style.epaisseur_mm,
    strokeDasharray: p ? `${p[0]} ${p[1]}` : undefined,
  };
}

/** Peindre une carte dans un rectangle du canvas, en millimètres et origine en
 *  haut à gauche — le repère de la scène. La rotation est posée par
 *  l'appelant. Tout est **découpé à la boîte** : un trait au bord de la carte
 *  ne déborde pas de l'encre que la boîte promet, ici comme au PDF. */
export function peindreCarte(
  ctx: CanvasRenderingContext2D,
  dessin: DessinCarte,
  boite: { x: number; y: number; w: number; h: number },
  /** La police de l'album, pour les noms et les numéros. */
  police = "sans-serif",
): void {
  const [minx, miny, vw, vh] = dessin.viewbox;
  ctx.save();
  ctx.translate(boite.x, boite.y);
  ctx.scale(boite.w / vw, boite.h / vh);
  ctx.translate(-minx, -miny);
  ctx.beginPath();
  ctx.rect(minx, miny, vw, vh);
  ctx.clip();
  ctx.lineJoin = "round";
  ctx.lineCap = "round";
  for (const c of dessin.calques) {
    const chemins = c.chemins.map((ch) => ({ ch, p: new Path2D(attributD(ch)) }));
    if (c.style.style === "remplir") {
      ctx.fillStyle = c.encre;
      for (const { ch, p } of chemins) ctx.fill(p, ch.evenodd ? "evenodd" : "nonzero");
      if (c.contour_mm !== undefined) {
        ctx.strokeStyle = c.encre;
        ctx.lineWidth = c.contour_mm;
        ctx.setLineDash([]);
        for (const { p } of chemins) ctx.stroke(p);
      }
    } else {
      ctx.strokeStyle = c.encre;
      ctx.lineWidth = c.style.epaisseur_mm;
      ctx.setLineDash(c.style.pointille ?? []);
      for (const { p } of chemins) ctx.stroke(p);
    }
  }
  // Les noms et les numéros : au corps et à la place que le moteur a décidés.
  ctx.textBaseline = "alphabetic";
  for (const t of dessin.textes ?? []) {
    ctx.font = `${t.corps_mm}px ${police}`;
    ctx.fillStyle = t.encre;
    ctx.fillText(t.texte, t.x, t.y);
  }
  ctx.restore();
}
