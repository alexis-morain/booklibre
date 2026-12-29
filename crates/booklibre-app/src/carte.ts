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
  role: "nom" | "numero" | "note" | "titre" | "sous_titre" | "echelle" | "credit" | "ville" | "sommet" | "mer";
  texte: string;
  x: number;
  y: number;
  corps_mm: number;
  encre: string;
  /** Le halo qui le détache d'un fond détaillé (K3), au trait de `HALO` corps. */
  halo?: string;
};

/** L'épaisseur d'un halo, pour un corps de 1. Miroir de `carte::HALO`. */
export const HALO = 0.28;
/** Au-delà de ce corps, il ne s'épaissit plus. Miroir de `HALO_CORPS_MAX_MM`. */
export const HALO_CORPS_MAX_MM = 3;
const traitDuHalo = (t: TexteCarte) => Math.min(t.corps_mm, HALO_CORPS_MAX_MM) * HALO;

/** `viewbox` est `[0, 0, largeur, hauteur]` en mm, `y` vers le bas. */
export type DessinCarte = {
  viewbox: [number, number, number, number];
  niveau: string;
  calques: Calque[];
  /** Les numéros et les noms des épingles, déjà placés par le moteur. */
  textes?: TexteCarte[];
  /** Les noms sans place, tus par le moteur (il les compte, l'écran n'en sait rien de plus). */
  noms_tus?: number;
  /** Le fond détaillé (K2), un JPEG en `data:` : sous tous les calques, étiré à
   *  la vue. */
  image?: string;
  /** Pourquoi le fond détaillé demandé n'y est pas. */
  fond_refus?: RefusDeFond;
};

/** Miroir de `carte::Refus`. */
export type RefusDeFond = "monde" | "pole" | "absent" | "trop_grossier" | "illisible";

/** D'où une carte tire ses lieux : la plage d'étapes d'un voyage (`fin`
 *  exclue), ou les photos de l'album. Aplatie comme dans `album.json`. Miroir
 *  de `model.rs::SourceCarte`. */
export type SourceCarte = { debut: number; fin: number } | { source: "photos" };

/** Les réglages d'une carte, tels qu'`album.json` les écrit : un réglage par
 *  défaut est absent. Miroir de `carte::ReglagesCarte`. */
export type ReglagesCarte = {
  palette?: Palette;
  forme?: Forme;
  taille_mm?: number;
  couleur_epingle?: string;
  noms?: boolean;
  relier?: boolean;
  cadrage?: { lat: number; lon: number; demi_km: number };
  lieux?: Record<string, ReglageLieu>;
  /** Les lieux que l'auteur a ajoutés (K1), sous un identifiant `ajout:N`. */
  ajoutes?: { id: string; nom?: string; lat: number; lon: number }[];
  /** L'ordre des lieux, par identifiant : il porte les numéros et le trajet. */
  ordre?: string[];
  titre?: string;
  sous_titre?: string;
  cadre?: boolean;
  echelle?: boolean;
  trajet?: ReglageTrajet;
  /** Le fond (K2) : embarqué, sauf à le demander détaillé. */
  fond?: "embarque" | "detaille";
  /** Ce que le fond détaillé montre (K3) : tout, sauf ce qu'on éteint. */
  relief?: boolean;
  routes?: boolean;
  villes?: boolean;
  sommets?: boolean;
  /** La langue des noms du fond, celle de l'écran quand il a été choisi. */
  langue_fond?: "fr" | "en";
};

/** Ce que l'auteur a fait d'un lieu. Miroir de `carte::ReglageLieu`. */
export type ReglageLieu = {
  masque?: boolean;
  nom?: string;
  position?: Position;
  forme?: Forme;
  couleur?: string;
  taille_mm?: number;
  note?: string;
  cote?: Cote;
};

/** Le dessin du trajet. Miroir de `carte::ReglageTrajet`. */
export type ReglageTrajet = {
  courbe?: boolean;
  /** Absent : plein au sol, pointillé en vol. */
  pointille?: boolean;
  couleur?: string;
  epaisseur_mm?: number;
};

/** Une position en degrés. */
export type Position = { lat: number; lon: number };

/** Le cadrage d'une carte : son centre et la moitié de son plus grand côté,
 *  en kilomètres au centre. Miroir de `carte::Cadrage`. */
export type Cadrage = { lat: number; lon: number; demi_km: number };

export const PALETTES = ["papier", "atlas", "encre_noire", "sepia", "nuit", "theme"] as const;
export type Palette = (typeof PALETTES)[number];
/** Ce que l'écran demande au moteur pour une carte, miroir de `DemandeInfos`. */
export type DemandeCarte = SourceCarte & {
  reglages?: ReglagesCarte;
  largeur_mm: number;
  point?: [number, number];
};
/** Les bascules du fond détaillé, dans l'ordre du panneau. */
export const BASCULES = ["relief", "routes", "villes", "sommets"] as const;
export const FORMES = ["goutte", "goutte_numerotee", "disque", "disque_numerote"] as const;
export type Forme = (typeof FORMES)[number];
/** Les bornes de la taille d'une épingle, en mm. Miroir de `carte::reglages`. */
export const TAILLE_MIN_MM = 2;
export const TAILLE_MAX_MM = 20;
export const TAILLE_DEFAUT_MM = 6;
/** Les côtés où une étiquette se pose, et les bornes de l'épaisseur d'un
 *  trajet. Miroirs de `carte::reglages`. */
export const COTES = ["droite", "gauche", "dessus", "dessous"] as const;
export type Cote = (typeof COTES)[number];
export const EPAISSEUR_MIN_MM = 0.1;
export const EPAISSEUR_MAX_MM = 3;
/** Ce qui distingue l'identifiant d'un lieu ajouté. */
export const PREFIXE_AJOUT = "ajout:";

/** Un lieu de la carte, pour la liste du panneau. Miroir de `carte::LieuDeCarte`. */
export type LieuDeCarte = {
  id: string;
  nom: string;
  renomme?: string;
  photos: number;
  masque: boolean;
  /** Ajouté par l'auteur : il se supprime, un lieu des photos se masque. */
  ajoute?: boolean;
  lat: number;
  lon: number;
  /** Où il tombe sur le dessin, en fractions de sa largeur et de sa hauteur. */
  sur_la_carte?: [number, number];
};

/** Une ville de la recherche embarquée. Miroir de `places::City`. */
export type Ville = { name: string; lat: number; lon: number; country: string; population: number };

/** Ce que le moteur dit d'une carte pour le panneau (C-s4). Miroir de
 *  `carte::InfosCarte`. `raison` est la phrase du prévol quand elle ne dessine
 *  rien. */
export type InfosCarte = {
  raison?: "carte_vide" | "carte_vide.photos" | "carte_vide.un_lieu" | "carte_vide.masques";
  rapport?: number;
  cadrage?: Cadrage;
  relie_par_defaut: boolean;
  lieux: LieuDeCarte[];
  /** La position du point demandé (`point`). */
  position?: Position;
  fond_refus?: RefusDeFond;
  nuanciers: { palette: Palette; mer?: string; terre: string; epingle: string }[];
};

/** Ce qui identifie une carte de l'album : sa source et ses réglages. Un objet
 *  `carte` d'`album.json` comme un rôle `carte` de la scène l'est. */
export type IdentiteCarte = SourceCarte & { reglages?: ReglagesCarte };

/** Une carte dessinée par le moteur (`carte::CarteDessinee`) : son identité, la
 *  largeur de la boîte pour laquelle elle l'a été, et le dessin. */
export type CarteDessinee = IdentiteCarte & { largeur_mm: number; dessin: DessinCarte };

let dessins: CarteDessinee[] = [];

/** Ce que serde écrit d'un réglage : sans ses défauts. Un lieu garde la forme
 *  qu'il a (un lieu sans réglage reste une entrée vide). */
export function vueSerde(r: ReglagesCarte | undefined): ReglagesCarte {
  const v = r ?? {};
  const o: ReglagesCarte = {};
  if (v.palette != null && v.palette !== "papier") o.palette = v.palette;
  if (v.forme != null && v.forme !== "goutte") o.forme = v.forme;
  if (v.taille_mm != null && v.taille_mm !== TAILLE_DEFAUT_MM) o.taille_mm = v.taille_mm;
  if (v.couleur_epingle != null) o.couleur_epingle = v.couleur_epingle;
  if (v.noms === false) o.noms = false;
  if (v.relier != null) o.relier = v.relier;
  if (v.cadrage != null) o.cadrage = { lat: v.cadrage.lat, lon: v.cadrage.lon, demi_km: v.cadrage.demi_km };
  const lieux = Object.keys(v.lieux ?? {}).sort();
  if (lieux.length) {
    o.lieux = {};
    for (const id of lieux) {
      const l = v.lieux![id];
      const e: ReglageLieu = {};
      if (l.masque) e.masque = true;
      if (l.nom != null) e.nom = l.nom;
      if (l.position != null) e.position = { lat: l.position.lat, lon: l.position.lon };
      if (l.forme != null) e.forme = l.forme;
      if (l.couleur != null) e.couleur = l.couleur;
      if (l.taille_mm != null) e.taille_mm = l.taille_mm;
      if (l.note != null) e.note = l.note;
      if (l.cote != null) e.cote = l.cote;
      o.lieux[id] = e;
    }
  }
  if (v.ajoutes?.length) {
    o.ajoutes = v.ajoutes.map((a) => ({ id: a.id, ...(a.nom ? { nom: a.nom } : {}), lat: a.lat, lon: a.lon }));
  }
  if (v.ordre?.length) o.ordre = [...v.ordre];
  if (v.titre != null) o.titre = v.titre;
  if (v.sous_titre != null) o.sous_titre = v.sous_titre;
  if (v.cadre) o.cadre = true;
  if (v.echelle) o.echelle = true;
  const trajet: ReglageTrajet = {};
  if (v.trajet?.courbe) trajet.courbe = true;
  if (v.trajet?.pointille != null) trajet.pointille = v.trajet.pointille;
  if (v.trajet?.couleur != null) trajet.couleur = v.trajet.couleur;
  if (v.trajet?.epaisseur_mm != null) trajet.epaisseur_mm = v.trajet.epaisseur_mm;
  if (Object.keys(trajet).length) o.trajet = trajet;
  if (v.fond != null && v.fond !== "embarque") o.fond = v.fond;
  for (const b of BASCULES) if (v[b] === false) o[b] = false;
  if (v.langue_fond === "en") o.langue_fond = "en";
  return o;
}

/** Les réglages sans ce qui vaut le défaut (ce que `album.json` n'écrit pas),
 *  en une chaîne aux clés triées : deux écritures du même réglage (clé omise
 *  ou écrite à sa valeur par défaut, ordre des clés) donnent la même. */
export function cleReglages(r: ReglagesCarte | undefined): string {
  const net = vueSerde(r);
  for (const id of Object.keys(net.lieux ?? {})) {
    if (!Object.keys(net.lieux![id]).length) delete net.lieux![id];
  }
  if (net.lieux && !Object.keys(net.lieux).length) delete net.lieux;
  return JSON.stringify(net, (_, v) =>
    v && typeof v === "object" && !Array.isArray(v)
      ? Object.fromEntries(Object.keys(v).sort().map((k) => [k, v[k]]))
      : v,
  );
}

/** La clé de la source d'une carte. */
export function cleSource(s: SourceCarte): string {
  return "source" in s && s.source === "photos" ? "photos" : `${(s as { debut: number }).debut}-${(s as { fin: number }).fin}`;
}

/** Poser les cartes de l'album qui vient de s'ouvrir. */
export function setCartes(liste: CarteDessinee[]): void {
  dessins = Array.isArray(liste) ? liste : [];
}

/** En ajouter sans retirer celles de l'album : un dessin d'essai se range à côté
 *  des autres, et le prochain rechargement l'oublie. Il remplace celui de la
 *  même carte à la même largeur : un dessin périmé ne reste pas devant. */
export function ajouterCartes(liste: CarteDessinee[]): void {
  if (!Array.isArray(liste)) return;
  const cle = (d: CarteDessinee) => `${cleSource(d)} ${cleReglages(d.reglages)} ${d.largeur_mm}`;
  const neuves = new Set(liste.map(cle));
  dessins = [...dessins.filter((d) => !neuves.has(cle(d))), ...liste];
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

/** Le halo d'un texte, pour le DOM : le trait passe sous l'encre. */
export function attributsHalo(t: TexteCarte) {
  return t.halo
    ? { stroke: t.halo, strokeWidth: traitDuHalo(t), strokeLinejoin: "round" as const, paintOrder: "stroke" }
    : {};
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
  /** L'image d'un fond détaillé, décodée, ou `null` tant qu'elle ne l'est pas. */
  image: (url: string) => CanvasImageSource | null = () => null,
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
  const fond = dessin.image ? image(dessin.image) : null;
  if (fond) ctx.drawImage(fond, minx, miny, vw, vh);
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
    if (t.halo) {
      ctx.strokeStyle = t.halo;
      ctx.lineWidth = traitDuHalo(t);
      ctx.setLineDash([]);
      ctx.strokeText(t.texte, t.x, t.y);
    }
    ctx.fillStyle = t.encre;
    ctx.fillText(t.texte, t.x, t.y);
  }
  ctx.restore();
}
