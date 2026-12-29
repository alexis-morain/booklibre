/**
 * La retouche sur iPhone, sans écran : ce qu'un geste fait à l'album, comment
 * il se nomme, et ce qu'une page tuée par iOS doit retrouver.
 *
 * Aucune règle d'édition ne vit ici. Un geste d'iPhone est un appel aux
 * fonctions d'`edits.ts` que la fenêtre d'ordinateur appelle aussi : c'est ce
 * qui rend l'`album.json` identique des deux côtés, à l'octet.
 */
import type { TexteCouverture } from "./styleCouverture";
import type { Album } from "./album";
import { placePhoto } from "./edits";
import { ROOM_EPSILON } from "./photos";
import { ZOOM_MAX, ZOOM_MIN, cropWindow, imageSpan, slidingRoom } from "./album";

const SUR_LA_PLANCHE = [
  "permuter",
  "recadrer",
  "disposition",
  "remplacer",
  "plus",
  "allure",
  "legende",
  "chapitre",
  "ouverture",
  "page",
  "objets",
  "ajouter",
  "texteLibre",
  "sticker",
  "ornement",
  "reglages",
  "police",
  "carte",
  "styleLegendes",
] as const;

/** La couverture se retouche comme une planche, avant la première. */
const SUR_LA_COUVERTURE = [
  "couverture",
  "titre",
  "sousTitre",
  "quatrieme",
  "photoPremiere",
  "photoQuatrieme",
  "cadrePremiere",
  "cadreQuatrieme",
  "styleTitre",
  "styleSousTitre",
  "styleQuatrieme",
] as const;

/** Le texte de couverture dont un outil règle la taille et la police. */
const STYLES: Partial<Record<Outil, TexteCouverture>> = {
  styleTitre: "titre",
  styleSousTitre: "sousTitre",
  styleQuatrieme: "quatrieme",
};
export const styleDe = (o: Outil | null): TexteCouverture | undefined => (o ? STYLES[o] : undefined);
export const outilDeStyle = (quoi: TexteCouverture) =>
  ({ titre: "styleTitre", sousTitre: "styleSousTitre", quatrieme: "styleQuatrieme" })[quoi] as Outil;

export type Outil = (typeof SUR_LA_PLANCHE)[number] | (typeof SUR_LA_COUVERTURE)[number];

const OUTILS: readonly Outil[] = [...SUR_LA_PLANCHE, ...SUR_LA_COUVERTURE];

/** Les outils qui n'ont de sens que sur une photo choisie. */
const SUR_PHOTO: readonly Outil[] = ["permuter", "recadrer", "remplacer", "allure", "legende"];

export const surLaCouverture = (o: Outil | null): boolean =>
  (SUR_LA_COUVERTURE as readonly (Outil | null)[]).includes(o);

/** Les outils qui n'ont de sens que sur un ajout choisi. */
const SUR_OBJET: readonly Outil[] = ["reglages", "police", "carte"];

/** Où en est la retouche : la planche, la photo ou l'ajout choisi, jamais les
 *  deux, et l'outil ouvert. */
export interface Endroit {
  planche: number;
  cell: number | null;
  outil: Outil | null;
  /** Le rang d'un texte ou d'un dessin posé sur la planche. */
  objet?: number;
}

/** Ramène un endroit à ce que l'album porte vraiment. Une annulation peut
 *  retirer la planche ou la photo qu'on tenait. */
export function endroitValide(album: Album, e: Endroit): Endroit {
  if (surLaCouverture(e.outil)) return { planche: 0, cell: null, outil: e.outil };
  const planche = Math.max(0, Math.min(album.spreads.length - 1, e.planche));
  const n = album.spreads[planche]?.slots.length ?? 0;
  const cell = planche === e.planche && e.cell !== null && e.cell < n ? e.cell : null;
  const pose = e.objet === undefined ? undefined : album.spreads[planche]?.objets?.[e.objet];
  const tenu = planche === e.planche && cell === null && !!pose;
  const perdu =
    !!e.outil &&
    ((cell === null && SUR_PHOTO.includes(e.outil)) ||
      (!tenu && SUR_OBJET.includes(e.outil)) ||
      (e.outil === "police" && pose?.type !== "texte") ||
      (e.outil === "carte" && pose?.type !== "carte") ||
      // Un texte à réécrire qui n'est plus là n'en devient pas un neuf.
      (e.outil === "texteLibre" && e.objet !== undefined && !(tenu && pose.type === "texte")));
  const endroit: Endroit = { planche, cell, outil: perdu ? null : e.outil };
  return tenu ? { ...endroit, objet: e.objet } : endroit;
}

const CLE = "iphone.retouche";

/** iOS tue la page quand il manque de mémoire. L'album s'écrit seul ; ceci
 *  garde le reste : la planche ouverte et l'outil en main. */
export function retenirRetouche(album: string, endroit: Endroit | null) {
  try {
    if (endroit) sessionStorage.setItem(CLE, JSON.stringify({ album, endroit }));
    else sessionStorage.removeItem(CLE);
  } catch {
    // Sans stockage, on rouvre l'album sur sa fiche.
  }
}

export function relireRetouche(): { album: string; endroit: Endroit } | null {
  try {
    const lu = JSON.parse(sessionStorage.getItem(CLE) ?? "null");
    const e = lu?.endroit;
    if (typeof lu?.album !== "string" || !Number.isInteger(e?.planche) || e.planche < 0) return null;
    return {
      album: lu.album,
      endroit: {
        planche: e.planche,
        cell: Number.isInteger(e.cell) && e.cell >= 0 ? e.cell : null,
        outil: OUTILS.includes(e.outil) ? e.outil : null,
        ...(Number.isInteger(e.objet) && e.objet >= 0 ? { objet: e.objet } : {}),
      },
    };
  } catch {
    return null;
  }
}

/** Ce que chaque état de l'album doit à son geste : « Photos permutées ».
 *  Posé sur l'album d'arrivée, donc lu tel quel par annuler et par rétablir,
 *  sans que l'historique change de forme. */
const NOMS = new WeakMap<Album, Pas>();

/** Les gestes de la retouche, chacun un pas d'annulation. */
export type Pas =
  | "permuter"
  | "recadrer"
  | "voile"
  | "formePhoto"
  | "pencherPhoto"
  | "borderPhoto"
  | "allurePhoto"
  | "disposition"
  | "remplacer"
  | "deplacer"
  | "placer"
  | "retirer"
  | "legende"
  | "styleLegendes"
  | "chapitre"
  | "ouverture"
  | "pays"
  | "page"
  | "titre"
  | "sousTitre"
  | "quatrieme"
  | "photoPremiere"
  | "photoQuatrieme"
  | "styleCouverture"
  | "placeQuatrieme"
  | "objets"
  | "ajouterTexte"
  | "ajouterSticker"
  | "ajouterOrnement"
  | "ajouterCarte"
  | "reglerCarte"
  | "ecrireObjet"
  | "deplacerObjet"
  | "tournerObjet"
  | "tailleObjet"
  | "reglerObjet";

export function nommerPas(album: Album, nom: Pas): Album {
  NOMS.set(album, nom);
  return album;
}

export const nomDuPas = (album: Album | undefined): Pas | null =>
  (album && NOMS.get(album)) ?? null;

/** Un nom de fichier trop long perd son milieu : son début dit l'appareil, sa
 *  fin le numéro et le format. */
export function couperAuMilieu(nom: string, max = 26): string {
  const signes = [...nom];
  if (signes.length <= max) return nom;
  const fin = Math.floor((max - 1) / 2);
  return signes.slice(0, max - 1 - fin).join("") + "…" + signes.slice(-fin).join("");
}

export interface Cadre {
  focal: [number, number];
  zoom: number;
}

type Rect = Parameters<typeof slidingRoom>[0];

const borne = (v: number, a: number, b: number) => Math.max(a, Math.min(b, v));

/** L'image suit le doigt : un glissement vers la droite montre ce qui était
 *  à gauche. `dx` et `dy` sont en millimètres de la case. */
export function glisser(c: Cadre, r: Rect, iw: number, ih: number, dx: number, dy: number): Cadre {
  const jeu = slidingRoom(r, iw, ih, c.zoom);
  const etendue = imageSpan(r, iw, ih, c.zoom);
  return {
    zoom: c.zoom,
    focal: [
      jeu.x > ROOM_EPSILON ? borne(c.focal[0] - dx / etendue.x, 0, 1) : c.focal[0],
      jeu.y > ROOM_EPSILON ? borne(c.focal[1] - dy / etendue.y, 0, 1) : c.focal[1],
    ],
  };
}

export const zoomer = (c: Cadre, facteur: number): Cadre => ({
  focal: c.focal,
  zoom: borne(c.zoom * facteur, ZOOM_MIN, ZOOM_MAX),
});

export const memeCadre = (a: Cadre, b: Cadre) =>
  a.zoom === b.zoom && a.focal[0] === b.focal[0] && a.focal[1] === b.focal[1];

/** Ramène le point de cadrage où la fenêtre est vraiment : près d'un bord, il
 *  vise au-delà, et le doigt tirerait dans le vide avant que la photo suive. */
export function ramener(c: Cadre, r: Rect, iw: number, ih: number): Cadre {
  const jeu = slidingRoom(r, iw, ih, c.zoom);
  const [x0, y0, vw, vh] = cropWindow(r, iw, ih, c.focal, c.zoom);
  return {
    zoom: c.zoom,
    focal: [
      jeu.x > ROOM_EPSILON ? (x0 + vw / 2) / iw : c.focal[0],
      jeu.y > ROOM_EPSILON ? (y0 + vh / 2) / ih : c.focal[1],
    ],
  };
}

type Case = { planche: number; cell: number };

/** Permuter deux photos de deux planches : chacune se pose dans la case de
 *  l'autre, par le geste qui pose déjà une photo. Si l'une des deux poses est
 *  refusée (la photo est déjà sur cette planche), rien n'a lieu. */
export function permuterEntre(album: Album, a: Case, b: Case): Album {
  const pa = album.spreads[a.planche]?.slots[a.cell];
  const pb = album.spreads[b.planche]?.slots[b.cell];
  if (!pa || !pb || a.planche === b.planche) return album;
  const un = placePhoto(album, b.planche, b.cell, pa);
  if (un === album) return album;
  const deux = placePhoto(un, a.planche, a.cell, pb);
  return deux === un ? album : deux;
}

/** La première planche qui diffère, celle qu'une annulation doit montrer. */
export function plancheChangee(avant: Album, apres: Album): number | null {
  const n = Math.max(avant.spreads.length, apres.spreads.length);
  for (let i = 0; i < n; i++) if (avant.spreads[i] !== apres.spreads[i]) return i;
  return null;
}

/** Annuler a-t-il touché la couverture, ou le nom que l'album lui donne ? */
export const couvertureChangee = (avant: Album, apres: Album) =>
  avant.cover !== apres.cover || avant.title !== apres.title;
