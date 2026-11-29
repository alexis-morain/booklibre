// Le fond d'une page dans le panneau de la planche (F-s2) : la palette de la
// couverture (`PalettePastilles`) devant un sélecteur de cible — page de
// gauche, page de droite, les deux —, puis deux gestes pour tout l'album.
//
// Chaque choix est un pas d'annulation, « toutes les pages » comprises : c'est
// `App` qui les applique par `edits.ts`. Les teintes viennent de la photo de la
// page visée (`fondPage.ts::photoDeLaPage`).

import { useState } from "react";
import { Album, Spread, spreadGeometry } from "./album";
import type { CoteDuFond } from "./edits";
import { aUnFond, cibleParDefaut, cotesOfferts, fondDeLaCible, photoDeLaPage } from "./fondPage";
import { t } from "./i18n";
import { PalettePastilles } from "./PaletteFond";

const CLE_CIBLE = {
  gauche: "fond.cible.gauche",
  droite: "fond.cible.droite",
  "les-deux": "fond.cible.deux",
} as const;

export function FondDePage({
  album,
  spread,
  index,
  reliure,
  onFond,
  onToutes,
}: {
  album: Album;
  spread: Spread;
  index: number;
  reliure: { pages_simples: boolean } | null | undefined;
  /** Un pas d'annulation sur la cible ; `null` retire le fond. */
  onFond: (cote: CoteDuFond, couleur: string | null) => void;
  /** Un pas d'annulation sur toutes les pages ; `null` retire tous les fonds. */
  onToutes: (couleur: string | null) => void;
}) {
  const cotes = cotesOfferts(index, reliure);
  const [choix, setChoix] = useState<CoteDuFond>("les-deux");
  const cible = cotes.includes(choix) ? choix : cibleParDefaut(cotes);
  const pose = fondDeLaCible(spread, cible);
  const src = photoDeLaPage(spread, cible, spreadGeometry(album));
  const unFondAilleurs = album.spreads.some(aUnFond);
  const nom = `fond-cible-${index}`;

  return (
    <section className="props-fond" aria-label={t("fond.page.titre")}>
      <h3 className="props-titre">{t("fond.page.titre")}</h3>
      <div className="fond-cibles" role="radiogroup" aria-label={t("fond.cible.titre")}>
        {cotes.map((c) => (
          <label key={c} className={"fond-cible" + (c === cible ? " actif" : "")}>
            <input type="radio" name={nom} checked={c === cible} onChange={() => setChoix(c)} />
            {t(CLE_CIBLE[c])}
          </label>
        ))}
      </div>
      <PalettePastilles
        src={src}
        pose={pose}
        onFond={(f) => onFond(cible, f)}
        titre={t("fond.page.titre")}
        phrase={t("fond.page.phrase")}
      />
      <div className="fond-toutes">
        <button
          type="button"
          className="btn-second"
          disabled={!pose}
          title={pose ? undefined : t("fond.toutes.aide")}
          onClick={() => pose && onToutes(pose)}
        >
          {t("fond.toutes")}
        </button>
        <button
          type="button"
          className="btn-second"
          disabled={!unFondAilleurs}
          onClick={() => onToutes(null)}
        >
          {t("fond.toutes.retirer")}
        </button>
      </div>
    </section>
  );
}
