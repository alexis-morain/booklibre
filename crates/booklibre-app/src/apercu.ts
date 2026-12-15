// L'aperçu partageable (A-s2), sa part qui ne touche ni au DOM ni au réseau :
// comment les planches du PDF d'aperçu deviennent des images JPEG, sous quel
// plafond de poids, dans quel ordre elles partent, et ce que le panneau d'Envoi
// en dit. Le moteur Rust nettoie et valide chaque image avant l'envoi
// (`booklibre-core::apercu::jpeg`) ; la fenêtre ne fait que les fabriquer.
//
// **Ce qui part vient du PDF d'aperçu, jamais d'un original** : chaque planche
// est la page du PDF que `raster.ts` dessine, rognée à la coupe ; la couverture
// est l'avant découpé dans la feuille de couverture (`lecture.ts::decoupeAvant`,
// sans fond perdu). Aucune photographie n'est lue ici, et aucune vignette.

import { garderEtiquette } from "./pontIA";
import { type Album, type CoverSheet, coverSheet } from "./album";
import type { Printer } from "./bridge";
import { PAPIER, versHex } from "./couleur";
import { type Decoupe, decoupeAvant, partDe } from "./lecture";

/** La largeur d'une planche, à la coupe, en pixels : environ 2 000, sous les
 *  2 400 que le serveur accepte. */
export const LARGEUR_PX = 2000;
/** Le poids qu'une image ne dépasse pas : celui du serveur. */
export const PLAFOND_OCTETS = 800_000;
/** L'image des liens qu'on colle dans une conversation, exactement. */
export const SOCIAL_L = 1200;
export const SOCIAL_H = 630;
/** Le plus de planches qu'un aperçu porte (le serveur refuse au-delà). */
export const PLANCHES_MAX = 120;
/** Les points de code d'un titre que le serveur accepte. */
export const TITRE_MAX = 120;

/** Les qualités essayées, de la plus fine à la plus serrée, puis les échelles :
 *  une photo très détaillée coûte du poids, et la planche s'en sort d'abord
 *  par la qualité, ensuite par la taille. */
export const QUALITES = [0.82, 0.74, 0.66, 0.58, 0.5] as const;
export const ECHELLES = [1, 0.85, 0.7, 0.55] as const;

// ---- le titre ------------------------------------------------------------------

// eslint-disable-next-line no-control-regex
const CONTROLES = /[\u0000-\u001f\u007f-\u009f]/g;
const BIDI = /[‪-‮⁦-⁩]/g;

/** Le titre tel que le serveur l'accepte : NFC, sans contrôle ni marque de
 *  direction, au plus 120 points de code (un point de code, pas une unité
 *  UTF-16). Un titre qui s'efface entièrement devient « Album ». */
export function titrePourLeServeur(titre: string): string {
  const net = titre.normalize("NFC").replace(CONTROLES, " ").replace(BIDI, "").replace(/\s+/g, " ").trim();
  const points = [...net].slice(0, TITRE_MAX).join("").trim();
  // Une coupure peut laisser une composition à moitié : on normalise encore.
  const final = points.normalize("NFC");
  return final === "" ? "Album" : final;
}

// ---- les noms, la géométrie ---------------------------------------------------------

/** Les images d'un aperçu de `planches` planches, dans l'ordre d'envoi : la
 *  couverture, l'image des liens, puis chaque planche. */
export function nomsDesImages(planches: number): string[] {
  return ["couverture", "social", ...Array.from({ length: planches }, (_, i) => String(i))];
}

/** Ce que le PDF d'aperçu porte autour d'une planche : le fond perdu en haut,
 *  en bas et aux deux bords extérieurs, aucun au pli. La coupe, en fractions
 *  de la page du PDF. */
export function rognageAuTrim(trim: { w: number; h: number }, fondPerdu: number): Decoupe {
  const largeur = 2 * trim.w + 2 * fondPerdu;
  const hauteur = trim.h + 2 * fondPerdu;
  return { x: fondPerdu / largeur, y: fondPerdu / hauteur, w: (2 * trim.w) / largeur, h: trim.h / hauteur };
}

/** La largeur CSS à demander à `raster.ts::rasteriser` pour que la planche, à
 *  la coupe, mesure `cible` pixels : le tirage multiplie par le rapport de
 *  pixels de l'écran, qu'on lui reprend ici pour que l'image ne dépende pas de
 *  l'écran de qui la fabrique. */
export function largeurDeTirage(
  trim: { w: number; h: number },
  fondPerdu: number,
  cible: number,
  rapportPixels: number,
): number {
  const dpr = Math.min(rapportPixels || 1, 2);
  return (cible * (2 * trim.w + 2 * fondPerdu)) / (2 * trim.w) / dpr;
}

/** La taille d'une planche à la coupe, en pixels entiers, pour la largeur
 *  cible. */
export function tailleDePlanche(trim: { w: number; h: number }, cible = LARGEUR_PX): { w: number; h: number } {
  return { w: cible, h: Math.round((cible * trim.h) / (2 * trim.w)) };
}

/** L'avant de la couverture, à la coupe : le panneau avant sans fond perdu,
 *  tel que le livre fermé le montre (`decoupeAvant(…, 0)`). `null` sans profil. */
export function decoupeDeCouverture(album: Album, printer: Printer | null): { feuille: CoverSheet; part: Decoupe } | null {
  if (!printer) return null;
  const feuille = coverSheet(album, printer);
  return { feuille, part: decoupeAvant(feuille, printer, 0) };
}

/** Où poser un avant de couverture dans l'image des liens : centré, aussi
 *  grand que possible dans une marge de 8 %. */
export function placerSocial(
  src: { w: number; h: number },
  cadre: { l: number; h: number } = { l: SOCIAL_L, h: SOCIAL_H },
  marge = 0.08,
): { dx: number; dy: number; dw: number; dh: number } {
  const maxL = cadre.l * (1 - 2 * marge);
  const maxH = cadre.h * (1 - 2 * marge);
  const echelle = Math.min(maxL / src.w, maxH / src.h);
  const dw = Math.round(src.w * echelle);
  const dh = Math.round(src.h * echelle);
  return { dx: Math.round((cadre.l - dw) / 2), dy: Math.round((cadre.h - dh) / 2), dw, dh };
}

// ---- le poids ----------------------------------------------------------------------------

/**
 * Le premier JPEG sous le plafond : la qualité baisse d'abord, puis l'échelle,
 * en recommençant les qualités à chaque échelle. `encoder` dessine et encode ;
 * il n'est appelé qu'autant qu'il faut. Une image qui ne tient dans aucune
 * combinaison lève `image_trop_grosse`.
 */
export async function encoderSousPlafond(
  encoder: (qualite: number, echelle: number) => Promise<Uint8Array>,
  plafond: number = PLAFOND_OCTETS,
): Promise<Uint8Array> {
  for (const echelle of ECHELLES) {
    for (const q of QUALITES) {
      const octets = await encoder(q, echelle);
      if (octets.length <= plafond) return octets;
    }
  }
  throw new Error("image_trop_grosse");
}

// ---- l'ordre d'envoi et la progression ------------------------------------------------------

export type Progres = { fait: number; total: number };

/**
 * Fabrique et envoie les images l'une après l'autre. La progression ne compte
 * que ce qui est parti : une nouvelle tentative d'envoi (le moteur en fait
 * trois, sans rien dire à la fenêtre) ne la fait jamais reculer, et une image
 * fabriquée mais pas encore reçue ne compte pas. `annule` est relu avant
 * chaque image ; la première erreur arrête tout. Rend faux quand on a annulé.
 */
export async function envoyerLesImages(
  noms: string[],
  produire: (nom: string) => Promise<Uint8Array>,
  envoyer: (nom: string, octets: Uint8Array) => Promise<void>,
  progres: (p: Progres) => void,
  annule: () => boolean = () => false,
): Promise<boolean> {
  progres({ fait: 0, total: noms.length });
  let fait = 0;
  for (const nom of noms) {
    if (annule()) return false;
    await envoyer(nom, await produire(nom));
    fait += 1;
    progres({ fait, total: noms.length });
  }
  return true;
}

// ---- le fil d'un partage --------------------------------------------------------------------------

/** Ce que le fil d'un partage demande au monde : les mêmes cinq temps pour
 *  « Partager » et « Mettre à jour », que le moteur distingue seul (une
 *  création, ou une révision au même lien). */
export type Fil = {
  rendre: () => Promise<{ cle: number; couverture: boolean } | null>;
  preparer: (titre: string, planches: number) => Promise<void>;
  /** La fabrique des images, pour le PDF d'aperçu de cette clé. */
  produire: (cle: number) => (nom: string) => Promise<Uint8Array>;
  envoyer: (nom: string, octets: Uint8Array) => Promise<void>;
  publier: () => Promise<VueApercu>;
  /** Abandonne le brouillon ouvert, sans rien supprimer en ligne. */
  abandonner: () => Promise<void>;
  progres: (p: Progres | null) => void;
  annule: () => boolean;
};

/**
 * Le partage, dans l'ordre : l'album et ses deux PDF d'aperçu à jour, un
 * brouillon ouvert chez le serveur, les images une à une, la publication. Rien
 * n'est ouvert chez le serveur tant que les PDF ne sont pas là, ni publié tant
 * qu'une image manque. Une erreur ou une annulation après l'ouverture du
 * brouillon l'abandonne. Rend la vue publiée, ou `null` si la personne a
 * annulé ; une erreur est un code (`Error.message`).
 */
export async function partager(album: Pick<Album, "title" | "spreads">, fil: Fil): Promise<VueApercu | null> {
  fil.progres(null);
  const r = await fil.rendre();
  if (!r) throw new Error("autre");
  if (!r.couverture) throw new Error("couverture");
  const planches = album.spreads.length;
  await fil.preparer(titrePourLeServeur(album.title), planches);
  try {
    const fini = await envoyerLesImages(nomsDesImages(planches), fil.produire(r.cle), fil.envoyer, fil.progres, fil.annule);
    if (!fini) {
      await fil.abandonner().catch(() => {});
      return null;
    }
    return await fil.publier();
  } catch (e) {
    await fil.abandonner().catch(() => {});
    throw e;
  }
}

// ---- fabriquer une image -------------------------------------------------------------------------

/** Le peu qu'on demande à un canvas : de quoi dessiner, et s'encoder. Le vrai
 *  `HTMLCanvasElement` convient ; un test en passe un faux. */
export type ToileLike = {
  width: number;
  height: number;
  getContext(type: "2d"): ContexteLike | null;
  toBlob(rappel: (b: Blob | null) => void, type?: string, qualite?: number): void;
};
export type ContexteLike = {
  fillStyle: string | CanvasGradient | CanvasPattern;
  fillRect(x: number, y: number, w: number, h: number): void;
  drawImage(
    src: never,
    sx: number,
    sy: number,
    sw: number,
    sh: number,
    dx: number,
    dy: number,
    dw: number,
    dh: number,
  ): void;
  imageSmoothingQuality?: "low" | "medium" | "high";
};

/** Ce que fabriquer une image demande au monde, et que les tests remplacent. */
export type Atelier = {
  /** Une page d'un des deux PDF du dossier : jamais un autre fichier. */
  rasteriser(
    quoi: "album" | "couverture",
    page: number,
    cle: number,
    largeurCss: number,
  ): Promise<{ source: ToileLike; width: number; height: number }>;
  creerToile(w: number, h: number): ToileLike;
  rapportPixels: number;
};

const PAPIER_HEX = versHex(PAPIER);

function dessiner(atelier: Atelier, w: number, h: number, peindre: (c: ContexteLike) => void): ToileLike {
  const toile = atelier.creerToile(w, h);
  const c = toile.getContext("2d");
  if (!c) throw new Error("le contexte 2d de l'image est indisponible");
  // Un JPEG n'a pas de transparence : le papier d'abord, jamais du noir.
  c.fillStyle = PAPIER_HEX;
  c.fillRect(0, 0, w, h);
  c.imageSmoothingQuality = "high";
  peindre(c);
  return toile;
}

function miseALEchelle(atelier: Atelier, toile: ToileLike, echelle: number): ToileLike {
  const w = Math.max(16, Math.round(toile.width * echelle));
  const h = Math.max(16, Math.round(toile.height * echelle));
  return dessiner(atelier, w, h, (c) => c.drawImage(toile as never, 0, 0, toile.width, toile.height, 0, 0, w, h));
}

/** Un canvas, en JPEG, à une qualité et une échelle. */
export function encoderToile(atelier: Atelier, toile: ToileLike): (q: number, echelle: number) => Promise<Uint8Array> {
  return async (q, echelle) => {
    const source = echelle === 1 ? toile : miseALEchelle(atelier, toile, echelle);
    const blob = await new Promise<Blob | null>((ok) => source.toBlob(ok, "image/jpeg", q));
    if (!blob) throw new Error("image_illisible");
    return new Uint8Array(await blob.arrayBuffer());
  };
}

export type Contexte = {
  album: Album;
  printer: Printer | null;
  /** La clé du PDF d'aperçu rendu pour cet envoi (`raster.ts::ouvrir`). */
  cle: number;
  atelier: Atelier;
};

/** La page `i` du PDF d'aperçu, rognée à la coupe, à 2 000 px de large. */
async function planche(ctx: Contexte, i: number): Promise<ToileLike> {
  const { album, atelier } = ctx;
  const largeurCss = largeurDeTirage(album.trim_mm, album.bleed_mm, LARGEUR_PX, atelier.rapportPixels);
  const r = await atelier.rasteriser("album", i + 1, ctx.cle, largeurCss);
  const taille = tailleDePlanche(album.trim_mm);
  const p = partDe({ width: r.width, height: r.height }, rognageAuTrim(album.trim_mm, album.bleed_mm));
  return dessiner(atelier, taille.w, taille.h, (c) =>
    c.drawImage(r.source as never, p.sx, p.sy, p.sw, p.sh, 0, 0, taille.w, taille.h),
  );
}

/** L'avant de la couverture, à la coupe. */
async function couverture(ctx: Contexte): Promise<ToileLike> {
  const d = decoupeDeCouverture(ctx.album, ctx.printer);
  if (!d) throw new Error("couverture");
  const { atelier } = ctx;
  // La feuille entière, à la largeur qui donne à l'avant la moitié de celle
  // d'une planche : assez pour une image nette, sans remplir 6 Mpx pour rien.
  const largeurCss = LARGEUR_PX / 2 / d.part.w / Math.min(atelier.rapportPixels || 1, 2);
  const r = await atelier.rasteriser("couverture", 1, ctx.cle, largeurCss);
  const p = partDe({ width: r.width, height: r.height }, d.part);
  return dessiner(atelier, p.sw, p.sh, (c) =>
    c.drawImage(r.source as never, p.sx, p.sy, p.sw, p.sh, 0, 0, p.sw, p.sh),
  );
}

/** L'image des liens : l'avant de la couverture, centré sur le papier. */
async function social(ctx: Contexte): Promise<ToileLike> {
  const avant = await couverture(ctx);
  const o = placerSocial({ w: avant.width, h: avant.height });
  return dessiner(ctx.atelier, SOCIAL_L, SOCIAL_H, (c) =>
    c.drawImage(avant as never, 0, 0, avant.width, avant.height, o.dx, o.dy, o.dw, o.dh),
  );
}

/** Une image de l'aperçu, en JPEG sous le plafond. `nom` : `couverture`,
 *  `social` ou le rang de la planche. */
export async function fabriquerImage(ctx: Contexte, nom: string): Promise<Uint8Array> {
  const toile =
    nom === "couverture" ? await couverture(ctx) : nom === "social" ? await social(ctx) : await planche(ctx, Number(nom));
  return encoderSousPlafond(encoderToile(ctx.atelier, toile));
}

// ---- ce que le panneau dit --------------------------------------------------------------------

/** Ce que la fenêtre sait d'un aperçu de l'album ouvert. */
export type VueApercu = {
  gere: boolean;
  url: string | null;
  expire_le: string | null;
  disparu: boolean;
  injoignable: boolean;
};

/** Le lien que l'album porte (`album.json`), sans identifiant ni jeton. */
export type LienApercu = { url: string; expire_le: string };

export type Panneau =
  | { genre: "aucun" }
  /** Un aperçu en ligne, géré d'ici. */
  | { genre: "gere"; url: string; expire_le: string; injoignable: boolean }
  /** Un lien dans l'album, et pas de jeton ici. */
  | { genre: "ailleurs"; url: string; expire_le: string }
  | { genre: "travail"; quoi: Geste; progres: Progres | null }
  | { genre: "erreur"; code: string; quoi: Geste };

/** Ce que la personne a demandé : partager, mettre à jour au même lien, ou
 *  supprimer. */
export type Geste = "partage" | "maj" | "suppression";

export type Travail = { quoi: Geste; progres: Progres | null } | null;

/**
 * Ce que le panneau montre : le travail en cours, une erreur à dire, l'aperçu
 * géré d'ici, celui d'un autre ordinateur, ou rien. Le lien affiché est
 * celui que le moteur a jugé (`url_publique`) ; celui d'`album.json`, relu d'un
 * fichier qui se répare à la main, est jugé ici une fois de plus.
 */
export function etatDuPanneau(
  lien: LienApercu | null,
  vue: VueApercu | null,
  travail: Travail,
  erreur: { code: string; quoi: Geste } | null,
): Panneau {
  if (travail) return { genre: "travail", ...travail };
  if (erreur) return { genre: "erreur", ...erreur };
  const l = vue?.url && vue.expire_le ? { url: vue.url, expire_le: vue.expire_le } : lien;
  if (!l || !adresseAffichable(l.url)) return { genre: "aucun" };
  return vue?.gere ? { genre: "gere", ...l, injoignable: vue.injoignable } : { genre: "ailleurs", ...l };
}

/** A21, côté fenêtre : un lien lu dans `album.json` se répare à la main, donc
 *  il n'est montré que s'il a la forme que le moteur rend. Sandbox ou réel :
 *  la fenêtre ne connaît pas le mode, elle accepte les deux hôtes. */
export function adresseAffichable(url: string): boolean {
  return /^https:\/\/share(-sandbox)?\.booklibre\.app\/[0-9a-f]{32}$/.test(url);
}

/** Un album, avec ce lien (ou sans) : une copie, pas une édition. Rend le
 *  même objet quand rien ne change, pour ne pas réveiller l'écriture
 *  automatique. */
export function avecApercu(album: Album, lien: LienApercu | null): Album {
  const actuel = album.apercu;
  if (lien === null) {
    if (actuel === undefined) return album;
    const reste = { ...album };
    delete reste.apercu;
    return reste;
  }
  if (actuel && actuel.url === lien.url && actuel.expire_le === lien.expire_le) return album;
  return { ...album, apercu: { url: lien.url, expire_le: lien.expire_le } };
}

/**
 * Pose le lien sur l'album courant **et** sur tout son historique : publier
 * un aperçu n'est pas une retouche du livre, et ⌘Z ne doit ni le retirer ni
 * s'arrêter dessus.
 */
export function avecApercuPartout<H extends { album: Album; past: Album[]; future: Album[] }>(
  h: H,
  lien: LienApercu | null,
): H {
  // Les pas de l'IA gardent leur étiquette (`pontIA.ts`) à travers la copie.
  const album = garderEtiquette(h.album, avecApercu(h.album, lien));
  const past = h.past.map((a) => garderEtiquette(a, avecApercu(a, lien)));
  const future = h.future.map((a) => garderEtiquette(a, avecApercu(a, lien)));
  const inchange =
    album === h.album && past.every((a, i) => a === h.past[i]) && future.every((a, i) => a === h.future[i]);
  return inchange ? h : { ...h, album, past, future };
}

/** La date d'expiration que le serveur a fixée, en clair. */
export function dateEnClair(iso: string, langue: "fr" | "en"): string {
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso;
  return d.toLocaleDateString(langue === "fr" ? "fr-FR" : "en-GB", { day: "numeric", month: "long", year: "numeric" });
}

/** Le code d'un refus (du moteur ou du serveur), en clé de phrase. */
export function cleDeRefus(code: string): string {
  if (code.startsWith("image_") || code.startsWith("jpeg_")) return "apercu.erreur.image";
  switch (code) {
    case "reseau":
      return "apercu.erreur.reseau";
    case "plafond_installation":
      return "apercu.erreur.installation";
    case "plafond_ip":
    case "plafond_revisions":
      return "apercu.erreur.jour";
    case "plafond_global":
      return "apercu.erreur.sature";
    case "introuvable":
      return "apercu.erreur.introuvable";
    case "titre":
    case "planches":
    case "planches_borne":
      return "apercu.erreur.forme";
    case "couverture":
      return "apercu.erreur.couverture";
    case "url":
    case "reponse":
      return "apercu.erreur.reponse";
    case "images_incompletes":
    case "brouillon_expire":
    case "brouillon_concurrent":
    case "publication_concurrente":
    case "revision_close":
    case "aucun_brouillon":
      return "apercu.erreur.interrompu";
    default:
      return "apercu.erreur.autre";
  }
}
