// Ce que l'app fait d'un fond de carte arrivé (K3), panneau ouvert ou pas :
// redessiner les cartes, et compléter la page de colophon déjà posée.

import { useCallback, useEffect } from "react";
import type { Album } from "./album";
import { colophonCompleter, rechargerCartes } from "./bridge";
import { hasColophon } from "./edits";
import { abonnerFond, colophonComplete, etatFond } from "./fond-carte";
import { t } from "./i18n";

export function useFondsDeCarte({
  albumDuMoment,
  apply,
  ajouterColophon,
  onDessins,
  onEtat,
}: {
  albumDuMoment: () => Album | null;
  apply: (edit: (a: Album) => Album) => void;
  ajouterColophon: (on: boolean) => Promise<void>;
  onDessins: () => void;
  onEtat: (s: string) => void;
}): () => void {
  /** Les mentions qui manquent à la page posée, en un pas d'annulation. */
  const completer = useCallback(async () => {
    const lu = albumDuMoment();
    if (!lu || !hasColophon(lu)) return false;
    const c = await colophonCompleter(lu);
    // Retouchée pendant la recherche, la page reste telle quelle : ne rien annoncer.
    const la = albumDuMoment();
    if (!c || !la || colophonComplete(la, lu, c) === la) return false;
    apply((a) => colophonComplete(a, lu, c));
    return true;
  }, [albumDuMoment, apply]);

  useEffect(() => {
    let { recus } = etatFond();
    return abonnerFond(() => {
      if (etatFond().recus === recus) return;
      recus = etatFond().recus;
      const album = albumDuMoment();
      if (!album) return;
      void rechargerCartes(album).then((ok) => ok && onDessins());
      void completer().then((oui) => onEtat(t(oui ? "carte.fond.recu.colophon" : "carte.fond.recu")));
    });
  }, [albumDuMoment, completer, onDessins, onEtat]);

  return useCallback(() => {
    const album = albumDuMoment();
    if (!album) return;
    if (!hasColophon(album)) void ajouterColophon(true);
    else void completer().then((oui) => oui && onEtat(t("carte.fond.colophon.complete")));
  }, [albumDuMoment, ajouterColophon, completer, onEtat]);
}
