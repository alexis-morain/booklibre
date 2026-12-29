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
  /** La carte, à son cadrage, dont parlent `enCours` et `echec` (`zoneDe`). */
  zone: string | null;
  /** Combien de fonds sont arrivés : change quand les infos sont à relire. */
  recus: number;
}

let etat: EtatFond = { enCours: null, echec: null, zone: null, recus: 0 };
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

/** Le morceau de monde qu'une carte demande : ni ses couleurs, ni ses noms, ni
 *  sa taille sur la page n'y changent rien. */
export function zoneDe(album: Album, { reglages: r = {}, largeur_mm: _l, point: _p, ...source }: DemandeCarte): string {
  const lieux = Object.entries(r.lieux ?? {}).flatMap(([id, l]) =>
    l.masque || l.position ? [[id, !!l.masque, l.position]] : [],
  );
  const ajoutes = (r.ajoutes ?? []).map((a) => [a.lat, a.lon]);
  return JSON.stringify([album.album_id ?? album.title, source, r.cadrage, lieux, ajoutes, r.relier, r.trajet?.courbe, r.ordre]);
}

/** Un genre que l'écran sait dire : un mot inconnu se dit comme une réponse illisible. */
const echecDe = (e: unknown): Echec | "annule" => {
  const genre = (e as { genre?: string } | null)?.genre;
  return genre === "annule" ? genre : (ECHECS.find((x) => x === genre) ?? "format");
};

export async function telecharger(album: Album, demande: DemandeCarte): Promise<void> {
  if (etat.enCours) return;
  const moi = ++tour;
  poser({ enCours: { faites: 0, total: 0 }, echec: null, zone: zoneDe(album, demande) });
  try {
    await telechargerFondDeCarte(album, demande, (faites, total) => {
      if (moi === tour) poser({ enCours: { faites, total } });
    });
    // Annulé trop tard, le fichier est écrit : l'écran le dit, plutôt que de
    // reproposer un fond que l'impression prendra.
    poser({ recus: etat.recus + 1, ...(moi === tour && { enCours: null }) });
  } catch (e) {
    if (moi !== tour) return;
    const echec = echecDe(e);
    poser({ enCours: null, echec: echec === "annule" ? null : echec });
  }
}

/** Annuler se voit tout de suite : une requête déjà partie finit seule, et le
 *  moteur n'écrit rien, sauf si l'écriture avait commencé. */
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
