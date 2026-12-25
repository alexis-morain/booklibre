// Ce que l'ordinateur a posé sur une planche (i4c, maquette 6a) : l'iPhone le
// montre, dit pourquoi il ne le modifie pas, et sait le retirer.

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
  onRetirer,
}: {
  album: Album;
  planche: number;
  /** Celui qu'on a touché ; sans lui, tous. */
  seul: number | null;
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
      <p>{t(montres.length === 1 ? "objet.pourquoi" : "objet.pourquoi.n")}</p>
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
              <button aria-label={t("objet.retirer.nom", { nom })} onClick={() => onRetirer(i)}>
                {t("objet.retirer")}
              </button>
            </li>
          );
        })}
      </ul>
    </>
  );
}
