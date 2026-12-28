// Les prix du relais, demandés une fois pour toute l'app : la création d'un
// album, Commander sur ordinateur et Commander sur iPhone partagent ce guichet.
// Le relais compte 300 demandes par jour et par connexion ; une taille déjà
// chiffrée à la création ne se redemande pas au moment de commander.

import { useCallback, useEffect, useState } from "react";
import { relaisPrix } from "./bridge";
import { type Finition, guichetDesPrix, phraseErreurPrix, type Prix } from "./commande";

/** Hors des composants : refermer un écran n'oublie pas les prix. */
export const guichet = guichetDesPrix((cle) => {
  const [format, finition, pages, pays] = cle.split("|");
  return relaisPrix(format, finition as Finition, Number(pages), pays);
});

/** Ce qui fait un prix. `pages` compte les pages intérieures. */
export function clePrix(format: string, finition: Finition, pages: number, pays: string): string {
  return [format, finition, pages, pays].join("|");
}

export type EtatPrix = { cle: string; prix: Prix | null; erreur: string | null };

/** Le prix de cette clé, ou `null` tant qu'il n'est pas là. Une clé `null` ne
 *  demande rien. */
export function usePrix(cle: string | null): { etat: EtatPrix | null; reessayer: () => void } {
  const [etat, setEtat] = useState<EtatPrix | null>(null);
  const [essai, setEssai] = useState(0);
  useEffect(() => {
    if (cle === null) return;
    return guichet.suivre(
      cle,
      (prix) => setEtat({ cle, prix, erreur: null }),
      (e) => setEtat({ cle, prix: null, erreur: phraseErreurPrix(e) }),
    );
  }, [cle, essai]);
  const reessayer = useCallback(() => {
    if (cle) guichet.oublier(cle);
    setEtat(null);
    setEssai((n) => n + 1);
  }, [cle]);
  return { etat: etat?.cle === cle ? etat : null, reessayer };
}
