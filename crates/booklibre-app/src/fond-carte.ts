// Le téléchargement du fond détaillé d'une carte (K3), hors de React : il
// continue panneau fermé, et la carte rouverte retrouve sa progression. Un seul
// à la fois. Rien ne part tant que `telecharger` n'est pas appelé, d'un clic.

import { useSyncExternalStore } from "react";
import type { Album } from "./album";
import { annulerFondDeCarte, telechargerFondDeCarte } from "./bridge";
import type { DemandeCarte } from "./carte";

/** Pourquoi rien n'est arrivé : les mots de `releve::Erreur::genre`. */
export const ECHECS = ["monde", "pole", "reseau", "indisponible", "statut", "trop_gros", "format", "disque"] as const;
export type Echec = (typeof ECHECS)[number];

export interface EtatFond {
  /** `total` vaut 0 tant que le moteur n'a pas compté les tuiles. */
  enCours: { faites: number; total: number } | null;
  echec: Echec | null;
  /** Combien de fonds sont arrivés : change quand les infos sont à relire. */
  recus: number;
}

let etat: EtatFond = { enCours: null, echec: null, recus: 0 };
let tour = 0;
const abonnes = new Set<() => void>();
const poser = (x: Partial<EtatFond>) => {
  etat = { ...etat, ...x };
  abonnes.forEach((f) => f());
};

export const etatFond = () => etat;
export function abonnerFond(f: () => void): () => void {
  abonnes.add(f);
  return () => void abonnes.delete(f);
}
export const useFondCarte = () => useSyncExternalStore(abonnerFond, etatFond, etatFond);

/** Un genre que l'écran sait dire : un mot inconnu se dit comme une réponse illisible. */
const echecDe = (e: unknown): Echec | "annule" => {
  const genre = (e as { genre?: string } | null)?.genre;
  return genre === "annule" ? genre : (ECHECS.find((x) => x === genre) ?? "format");
};

export async function telecharger(album: Album, demande: DemandeCarte): Promise<void> {
  if (etat.enCours) return;
  const moi = ++tour;
  poser({ enCours: { faites: 0, total: 0 }, echec: null });
  try {
    await telechargerFondDeCarte(album, demande, (faites, total) => {
      if (moi === tour) poser({ enCours: { faites, total } });
    });
    if (moi === tour) poser({ enCours: null, recus: etat.recus + 1 });
  } catch (e) {
    if (moi !== tour) return;
    const echec = echecDe(e);
    poser({ enCours: null, echec: echec === "annule" ? null : echec });
  }
}

/** Annuler se voit tout de suite : une requête déjà partie finit seule, et le
 *  moteur n'écrit rien. */
export function annuler(): void {
  if (!etat.enCours) return;
  tour++;
  poser({ enCours: null });
  void annulerFondDeCarte();
}

export const oublierEchec = () => {
  if (etat.echec) poser({ echec: null });
};

/** La page de colophon qui a gagné ses mentions, si personne n'y a touché
 *  pendant que le moteur les cherchait. */
export function colophonComplete(album: Album, lu: Album, [i, text]: [number, string]): Album {
  const s = album.spreads[i];
  if (!s || s.template !== "colophon" || s.text !== lu.spreads[i]?.text || s.text === text) return album;
  return { ...album, spreads: album.spreads.map((x, k) => (k === i ? { ...x, text } : x)) };
}
