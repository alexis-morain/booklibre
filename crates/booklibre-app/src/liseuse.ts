// Le feuilletage de l'iPhone (i4a), sa part pure : quelles vues l'album porte
// selon qu'on le tient debout ou couché, où mène un balayage, où tombe un
// toucher sur la règle. Rien ici ne touche au DOM : `Liseuse.tsx` le dessine.
//
// Debout, une vue est une page ; couché, une planche. La couverture ouvre les
// deux suites. La page de gauche de la première planche est collée dans la
// couverture : elle ne se lit que si un vieil album y a posé quelque chose.

import type { Cote } from "./feuille";

/** Un endroit du livre. `planche` vaut -1 sur la couverture. */
export type Lieu = { planche: number; cote: Cote };

export const COUVERTURE_LUE: Lieu = { planche: -1, cote: "droite" };

/** Les vues d'un livre, dans l'ordre de lecture. */
export function vues(planches: number, debout: boolean, gaucheUne = false): Lieu[] {
  const suite: Lieu[] = [COUVERTURE_LUE];
  for (let k = 0; k < planches; k++) {
    if (!debout) {
      suite.push({ planche: k, cote: "droite" });
      continue;
    }
    if (k > 0 || gaucheUne) suite.push({ planche: k, cote: "gauche" });
    suite.push({ planche: k, cote: "droite" });
  }
  return suite;
}

/** Le rang d'un endroit dans une suite. Couché, le côté ne compte pas ; un
 *  endroit que la suite n'a pas (la page collée) rend sa voisine. */
export function rangDe(suite: Lieu[], lieu: Lieu, debout: boolean): number {
  const exact = suite.findIndex(
    (v) => v.planche === lieu.planche && (!debout || v.cote === lieu.cote),
  );
  if (exact >= 0) return exact;
  const memePlanche = suite.findIndex((v) => v.planche === lieu.planche);
  if (memePlanche >= 0) return memePlanche;
  return lieu.planche < 0 ? 0 : suite.length - 1;
}

/** Tourner l'appareil garde l'endroit : le côté lu debout revient quand on
 *  redresse, tant qu'on n'a pas changé de planche entre-temps. */
export function lieuVu(vue: Lieu, avant: Lieu, debout: boolean): Lieu {
  if (debout || vue.planche !== avant.planche) return vue;
  return avant;
}

/** Le numéro imprimé d'une page : la droite de la première planche est la 1.
 *  La page collée n'en a pas. */
export function numeroDePage(lieu: Lieu): number {
  return lieu.planche * 2 + (lieu.cote === "droite" ? 1 : 0);
}

/** Les numéros des pages qu'on a sous les yeux : une debout, deux couché. La
 *  première planche n'en a qu'une, sa gauche est collée à la couverture. */
export function pagesVues(lieu: Lieu, debout: boolean): [number] | [number, number] {
  const n = numeroDePage(lieu);
  if (debout || lieu.planche === 0) return [n];
  return [lieu.planche * 2, lieu.planche * 2 + 1];
}

/** Au-delà de ce déplacement (en part de la largeur) ou de cette vitesse (en
 *  points par milliseconde), le balayage tourne ; en deçà, la page revient. */
export const PART_DU_TOUR = 0.35;
export const VITESSE_DU_TOUR = 0.3;

/** Où finit un balayage. `dx` est négatif quand le doigt va vers la gauche,
 *  donc vers la suite. La vitesse l'emporte sur la distance : un geste ramené
 *  en arrière d'un coup sec revient, même parti loin. */
export function pasDuBalayage(dx: number, vitesse: number, largeur: number): -1 | 0 | 1 {
  if (Math.abs(vitesse) > VITESSE_DU_TOUR) {
    if (Math.sign(vitesse) !== Math.sign(dx)) return 0;
    return vitesse < 0 ? 1 : -1;
  }
  if (Math.abs(dx) < largeur * PART_DU_TOUR) return 0;
  return dx < 0 ? 1 : -1;
}

/** Un ressort amorti, interruptible : il part de la position et de la vitesse
 *  du doigt. `v` en points par seconde. */
export type Ressort = { v: number; but: number };
/** En 1/s². */
const RAIDEUR = 320;
const FROTTEMENT = 2 * Math.sqrt(RAIDEUR);

/** Avance le ressort de `dt` secondes et rend la nouvelle valeur ; `null`
 *  quand il est arrivé, à moins de `fini` du but et presque sans vitesse. */
export function avancerRessort(
  valeur: number,
  r: Ressort,
  dt: number,
  fini: number,
): number | null {
  // Quatre sous-pas : stable même à 30 images par seconde.
  for (let i = 0; i < 4; i++) {
    r.v += ((-RAIDEUR * (valeur - r.but) - FROTTEMENT * r.v) * dt) / 4;
    valeur += (r.v * dt) / 4;
  }
  return Math.abs(valeur - r.but) < fini && Math.abs(r.v) < fini * 60 ? null : valeur;
}

export type Trace = { x: number; y: number; t: number }[];

/** La vitesse du doigt au relâchement, en points par milliseconde, sur les cent
 *  dernières millisecondes. */
export function vitesseDe(trace: Trace, fin: number): { vx: number; vy: number } {
  const recents = trace.filter((p) => fin - p.t < 100);
  const p0 = recents[0];
  const p1 = recents[recents.length - 1];
  const dt = p0 && p1 ? p1.t - p0.t : 0;
  if (dt <= 0) return { vx: 0, vy: 0 };
  return { vx: (p1.x - p0.x) / dt, vy: (p1.y - p0.y) / dt };
}

/** Au bout du livre, la page résiste au lieu de se bloquer. */
export function resistance(dx: number, largeur: number): number {
  const part = Math.min(Math.abs(dx) / Math.max(1, largeur), 1);
  return Math.sign(dx) * largeur * 0.28 * (1 - Math.pow(1 - part, 2));
}

export const ECHELLE_MAX = 5;
export const ECHELLE_DOUBLE = 2.5;

/** Une page agrandie : son échelle, et le décalage de son centre en points. */
export type Zoom = { e: number; x: number; y: number };
export const SANS_ZOOM: Zoom = { e: 1, x: 0, y: 0 };

type Taille = { l: number; h: number };

/** Garde la page agrandie contre les bords de l'écran : jamais de vide entre
 *  un bord de la page et le bord de l'écran qu'elle pourrait couvrir. */
export function retenir(z: Zoom, page: Taille, ecran: Taille): Zoom {
  if (z.e <= 1) return SANS_ZOOM;
  const e = Math.min(z.e, ECHELLE_MAX);
  const mx = Math.max(0, (page.l * e - ecran.l) / 2);
  const my = Math.max(0, (page.h * e - ecran.h) / 2);
  const borne = (v: number, m: number) => Math.max(-m, Math.min(m, v)) + 0;
  return { e, x: borne(z.x, mx), y: borne(z.y, my) };
}

/** Change d'échelle en laissant immobile le point tenu sous les doigts.
 *  `px`, `py` sont comptés depuis le centre de l'écran. */
export function zoomerSur(z: Zoom, e: number, px: number, py: number): Zoom {
  const k = e / z.e;
  return { e, x: px - (px - z.x) * k, y: py - (py - z.y) * k };
}

/** La planche (ou la couverture, rang 0) sous un doigt posé sur la règle. */
export function rangSurLaRegle(x: number, largeur: number, total: number): number {
  if (total <= 1 || largeur <= 0) return 0;
  return Math.max(0, Math.min(total - 1, Math.floor((x / largeur) * total)));
}

// ---- l'endroit retenu ------------------------------------------------------

type Stockage = Pick<Storage, "getItem" | "setItem" | "removeItem">;
const CLE_LECTURE = "iphone.lecture";

/** Ce qui survit quand iOS tue la page : l'album ouvert, et, s'il se
 *  feuilletait, où l'on en était. */
export type LectureRetenue = { album: string; lieu: Lieu | null };

export function retenirLecture(l: LectureRetenue | null, s: Stockage = sessionStorage): void {
  try {
    if (l) s.setItem(CLE_LECTURE, JSON.stringify(l));
    else s.removeItem(CLE_LECTURE);
  } catch {
    // Un stockage plein coûte la reprise, jamais la lecture.
  }
}

export function relireLecture(s: Stockage = sessionStorage): LectureRetenue | null {
  try {
    const v = JSON.parse(s.getItem(CLE_LECTURE) ?? "null") as LectureRetenue | null;
    if (!v || typeof v.album !== "string" || v.album === "") return null;
    const l = v.lieu;
    const lieu =
      l && Number.isInteger(l.planche) && (l.cote === "gauche" || l.cote === "droite")
        ? { planche: Math.max(-1, l.planche), cote: l.cote }
        : null;
    return { album: v.album, lieu };
  } catch {
    return null;
  }
}

// ---- dessiner sans gêner le doigt ------------------------------------------

/** Le temps sans mouvement avant de dessiner. */
export const REPOS_MS = 120;
/** Au-delà, on dessine quand même : à qui feuillette sans s'arrêter, une page
 *  qui accroche vaut mieux qu'une page blanche. */
export const PATIENCE_MS = 700;

/** Dit quand la page ne bouge plus : ni doigt posé, ni ressort en route. */
export class Calme {
  private occupe = false;
  private minuterie: ReturnType<typeof setTimeout> | undefined;
  private attentes = new Set<() => void>();

  bouger(): void {
    clearTimeout(this.minuterie);
    this.occupe = true;
  }

  reposer(): void {
    if (!this.occupe) return;
    clearTimeout(this.minuterie);
    this.minuterie = setTimeout(() => {
      this.occupe = false;
      for (const suite of [...this.attentes]) suite();
    }, REPOS_MS);
  }

  /** L'attente d'un dessin : tout de suite au repos, sinon au repos suivant.
   *  La patience se compte sur le dessin entier, jamais tranche par tranche. */
  patience(): () => Promise<void> {
    let reste = PATIENCE_MS;
    return () => {
      if (!this.occupe || reste <= 0) return Promise.resolve();
      return new Promise((resolve) => {
        const debut = Date.now();
        const suite = () => {
          clearTimeout(limite);
          this.attentes.delete(suite);
          reste -= Date.now() - debut;
          resolve();
        };
        const limite = setTimeout(suite, reste);
        this.attentes.add(suite);
      });
    };
  }
}
