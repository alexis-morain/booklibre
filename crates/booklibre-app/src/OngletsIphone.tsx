// La barre d'onglets de l'iPhone (i4a, maquettes 1a à 1d) : trois racines, et
// seulement au premier niveau. Elle flotte au-dessus de la liste ; la marge
// basse des écrans qui la portent lui laisse sa place (`styles.css`,
// `.iphone-ecran.a-onglets`).

import { useRef, type KeyboardEvent, type ReactNode } from "react";
import { t, type Cle } from "./i18n";

export type Onglet = "albums" | "commandes" | "compte";

export const ONGLETS: readonly Onglet[] = ["albums", "commandes", "compte"];

const NOMS: Record<Onglet, Cle> = {
  albums: "iphone.onglet.albums",
  commandes: "iphone.onglet.commandes",
  compte: "iphone.onglet.compte",
};

const TRACES: Record<Onglet, ReactNode> = {
  albums: (
    <>
      <path d="M12 6.5C10 5 7 4.5 3.5 4.8v13.4c3.5-.3 6.500.2 8.500 1.700" />
      <path d="M12 6.500c2-1.500 5-2 8.500-1.700v13.400c-3.500-.3-6.500.2-8.500 1.700z" />
    </>
  ),
  commandes: (
    <>
      <path d="M12 3.500 20 7.500v9l-8 4-8-4v-9z" />
      <path d="M4 7.500l8 4 8-4M12 11.500v9" />
    </>
  ),
  compte: (
    <>
      <circle cx="12" cy="8.500" r="3.700" />
      <path d="M4.500 20c.8-3.700 3.800-5.700 7.500-5.700s6.700 2 7.500 5.700" />
    </>
  ),
};

/** L'onglet voisin d'une touche fléchée, `null` si la touche n'en est pas une. */
export function ongletVoisin(actif: Onglet, touche: string): Onglet | null {
  const i = ONGLETS.indexOf(actif);
  const n = ONGLETS.length;
  if (touche === "ArrowRight") return ONGLETS[(i + 1) % n];
  if (touche === "ArrowLeft") return ONGLETS[(i + n - 1) % n];
  if (touche === "Home") return ONGLETS[0];
  if (touche === "End") return ONGLETS[n - 1];
  return null;
}

export function OngletsIphone({ actif, onChoisir }: { actif: Onglet; onChoisir: (o: Onglet) => void }) {
  const barre = useRef<HTMLDivElement>(null);
  const clavier = (e: KeyboardEvent) => {
    const suivant = ongletVoisin(actif, e.key);
    if (!suivant) return;
    e.preventDefault();
    onChoisir(suivant);
    barre.current?.querySelector<HTMLElement>(`[data-onglet="${suivant}"]`)?.focus();
  };
  return (
    <div
      ref={barre}
      className="iphone-onglets"
      role="tablist"
      aria-label={t("iphone.onglets")}
      onKeyDown={clavier}
    >
      {ONGLETS.map((o) => (
        <button
          key={o}
          type="button"
          role="tab"
          data-onglet={o}
          aria-selected={o === actif}
          tabIndex={o === actif ? 0 : -1}
          className="iphone-onglet"
          onClick={() => onChoisir(o)}
        >
          <svg viewBox="0 0 24 24" width="26" height="26" aria-hidden="true">
            {TRACES[o]}
          </svg>
          <span>{t(NOMS[o])}</span>
        </button>
      ))}
    </div>
  );
}
