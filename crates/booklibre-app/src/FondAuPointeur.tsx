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

import { forwardRef, useState } from "react";
import { Album, Spread, spreadGeometry } from "./album";
import type { CoteDuFond } from "./edits";
import { fondDeLaCible, photoDeLaPage } from "./fondPage";
import { t } from "./i18n";
import { PalettePastilles } from "./PaletteFond";
import { PanneauAuPointeur } from "./PanneauAuPointeur";

type Cote = Exclude<CoteDuFond, "les-deux">;

/** La largeur de ce panneau : huit pastilles et « Autre… » sur deux lignes. */
const LARGEUR = 300;

/** Le panneau : le titre de la page, sa palette. */
export const FondPanneau = forwardRef<
  HTMLDivElement,
  {
    album: Album;
    spread: Spread;
    cote: Cote;
    /** Les pages offertes au choix : ouvert au clavier, le menu n'a pas de
     *  pointeur pour dire laquelle, donc le panneau les propose. Une seule ou
     *  rien (à la souris) : pas de sélecteur. */
    cotes?: Cote[];
    /** Un pas d'annulation ; `null` retire le fond (le blanc papier). */
    onFond: (couleur: string | null, cote: Cote) => void;
    style?: React.CSSProperties;
  }
>(function FondPanneau({ album, spread, cote: depart, cotes, onFond, style }, ref) {
  const [choix, setChoix] = useState<Cote>(depart);
  const choisir = cotes && cotes.length > 1;
  const cote = choisir && cotes.includes(choix) ? choix : depart;
  const titre = t(cote === "droite" ? "fond.au.pointeur.droite" : "fond.au.pointeur.gauche");
  return (
    <div ref={ref} className="decor-panel fond-au-pointeur" role="group" aria-label={titre} style={style}>
      <h4 className="orn-groupe-nom">{titre}</h4>
      {choisir && (
        <div className="fond-cibles" role="radiogroup" aria-label={t("fond.cible.titre")}>
          {cotes.map((c) => (
            <label key={c} className={"fond-cible" + (c === cote ? " actif" : "")}>
              <input type="radio" name="fond-au-pointeur-cote" checked={c === cote} onChange={() => setChoix(c)} />
              {t(c === "droite" ? "fond.cible.droite" : "fond.cible.gauche")}
            </label>
          ))}
        </div>
      )}
      <PalettePastilles
        src={photoDeLaPage(spread, cote, spreadGeometry(album))}
        pose={fondDeLaCible(spread, cote)}
        onFond={(c) => onFond(c, cote)}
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
  cotes,
  point,
  origine,
  onFond,
  onFermer,
}: {
  album: Album;
  spread: Spread;
  cote: Cote;
  cotes?: Cote[];
  point: { x: number; y: number };
  origine?: HTMLElement | null;
  onFond: (couleur: string | null, cote: Cote) => void;
  onFermer: () => void;
}) {
  return (
    <PanneauAuPointeur point={point} largeur={LARGEUR} onFermer={onFermer} rendreLeFocus origine={origine}>
      {(ref, style) => (
        <FondPanneau
          ref={ref}
          album={album}
          spread={spread}
          cote={cote}
          cotes={cotes}
          style={style}
          onFond={(c, k) => {
            onFond(c, k);
            onFermer();
          }}
        />
      )}
    </PanneauAuPointeur>
  );
}
