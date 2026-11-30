// « Couleur du fond… » au clic droit sur une page : la palette du fond de page
// (`PalettePastilles`, celle du panneau de la planche) ouverte au pointeur,
// pour **la page cliquée** — la gauche ou la droite, jamais les deux. Pas de
// « Appliquer à toutes les pages » ici : ce geste-là reste dans le panneau de
// la planche, où l'on voit ce qu'on fait pour tout l'album.
//
// Un choix est un pas d'annulation (`edits.ts::setFondDePage`), donc ⌘Z. Le
// panneau se ferme après le choix, et le focus revient d'où il venait. Au
// clavier : touche Menu ou Maj+F10 sur la planche ouvre le menu, « Couleur du
// fond… » ouvre ce panneau, dont le premier bouton prend le focus.

import { forwardRef } from "react";
import { Album, Spread, spreadGeometry } from "./album";
import type { CoteDuFond } from "./edits";
import { fondDeLaCible, photoDeLaPage } from "./fondPage";
import { t } from "./i18n";
import { PalettePastilles } from "./PaletteFond";
import { PanneauAuPointeur } from "./PanneauAuPointeur";

/** La largeur de ce panneau : huit pastilles et « Autre… » sur deux lignes. */
const LARGEUR = 300;

/** Le panneau : le titre de la page, sa palette. */
export const FondPanneau = forwardRef<
  HTMLDivElement,
  {
    album: Album;
    spread: Spread;
    cote: Exclude<CoteDuFond, "les-deux">;
    /** Un pas d'annulation ; `null` retire le fond (le blanc papier). */
    onFond: (couleur: string | null) => void;
    style?: React.CSSProperties;
  }
>(function FondPanneau({ album, spread, cote, onFond, style }, ref) {
  const titre = t(cote === "droite" ? "fond.au.pointeur.droite" : "fond.au.pointeur.gauche");
  return (
    <div ref={ref} className="decor-panel fond-au-pointeur" role="group" aria-label={titre} style={style}>
      <h4 className="orn-groupe-nom">{titre}</h4>
      <PalettePastilles
        src={photoDeLaPage(spread, cote, spreadGeometry(album))}
        pose={fondDeLaCible(spread, cote)}
        onFond={onFond}
        titre={titre}
        phrase={t("fond.page.phrase")}
      />
    </div>
  );
});

export function FondAuPointeur({
  album,
  spread,
  cote,
  point,
  onFond,
  onFermer,
}: {
  album: Album;
  spread: Spread;
  cote: Exclude<CoteDuFond, "les-deux">;
  point: { x: number; y: number };
  onFond: (couleur: string | null) => void;
  onFermer: () => void;
}) {
  return (
    <PanneauAuPointeur point={point} largeur={LARGEUR} onFermer={onFermer} rendreLeFocus>
      {(ref, style) => (
        <FondPanneau
          ref={ref}
          album={album}
          spread={spread}
          cote={cote}
          style={style}
          onFond={(c) => {
            onFond(c);
            onFermer();
          }}
        />
      )}
    </PanneauAuPointeur>
  );
}
