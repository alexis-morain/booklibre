// Ce qui est posé sur une planche, en liste : un texte ou un dessin s'y choisit
// et s'y retire, une carte s'y retire et dit pourquoi elle se règle ailleurs.

import { spreadGeometry, type Album, type Objet } from "./album";
import { t } from "./i18n";
import { couperAuMilieu } from "./retouche";

export function nomDObjet(o: Objet): string {
  return o.type === "texte" && o.texte.trim()
    ? t("objet.texte.dit", { texte: couperAuMilieu(o.texte.trim().replace(/\s+/g, " "), 40) })
    : t(`objet.${o.type}`);
}

export function ObjetsPlanche({
  album,
  planche,
  seul,
  onChoisir,
  onRetirer,
}: {
  album: Album;
  planche: number;
  /** Celui qu'on a touché ; sans lui, tous. */
  seul: number | null;
  onChoisir: (index: number) => void;
  onRetirer: (index: number) => void;
}) {
  const g = spreadGeometry(album);
  const objets = album.spreads[planche]?.objets ?? [];
  const montres = objets
    .map((o, i) => ({ o, i }))
    .filter(({ i }) => seul === null || !objets[seul] || i === seul);
  if (montres.length === 0) return <p>{t("objet.plus.rien")}</p>;
  return (
    <>
      {montres.some(({ o }) => o.type === "carte") && <p>{t("objet.pourquoi")}</p>}
      <ul className="iphone-menu iphone-objets">
        {montres.map(({ o, i }) => {
          const nom = nomDObjet(o);
          return (
            <li key={i}>
              <span>
                <span dir="auto">{nom}</span>
                <small>
                  {t(o.x + o.w / 2 < g.w / 2 ? "objet.gauche" : "objet.droite")}
                </small>
              </span>
              <span className="iphone-ligne-verbes">
                {o.type !== "carte" && (
                  <button
                    aria-label={t("retouche.action.nom", { verbe: t("retouche.modifier"), nom })}
                    onClick={() => onChoisir(i)}
                  >
                    {t("retouche.modifier")}
                  </button>
                )}
                <button aria-label={t("objet.retirer.nom", { nom })} onClick={() => onRetirer(i)}>
                  {t("objet.retirer")}
                </button>
              </span>
            </li>
          );
        })}
      </ul>
    </>
  );
}
