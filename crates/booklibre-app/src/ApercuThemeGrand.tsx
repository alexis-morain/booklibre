// Le grand aperçu d'un thème pendant la création : la couverture et une ou deux
// planches, sur les miniatures du dossier. L'album n'existe pas encore, donc
// pas de scène : ce sont les couleurs, les polices, les photos penchées et les
// mots sous les photos du thème, sur un arrangement d'exemple, et l'écran le
// dit. La planche composée se voit ensuite dans « Thème et police »
// (`ApercuTheme.tsx`).
//
// Tout est en proportions de la largeur offerte (`cqw`) : le même dessin sert la
// fenêtre et l'iPhone.

import { useEffect, useSyncExternalStore, type CSSProperties } from "react";
import { encreLisible, ENCRE_LIVRE } from "./couleur";
import { pile } from "./font";
import { t } from "./i18n";
import { fondDeLaPlanche, type Theme } from "./theme";
import {
  chargerFacesApercu,
  familleApercu,
  surLesApercus,
  tourDesApercus,
} from "./themeApercu";

/** Une case de l'arrangement d'exemple, en pourcents de la planche. */
type Case = { x: number; y: number; w: number; h: number; angle: number };

const A_DEUX: Case[] = [
  { x: 7, y: 17, w: 36, h: 60, angle: -2.5 },
  { x: 57, y: 17, w: 36, h: 60, angle: 2 },
];
/** Droites, même avec un thème qui penche : le Composer n'en penche que
 *  quelques-unes, et l'aperçu ne doit pas promettre le contraire. */
const A_TROIS: Case[] = [
  { x: 5, y: 11, w: 40, h: 72, angle: 0 },
  { x: 59, y: 8, w: 32, h: 35, angle: 0 },
  { x: 59, y: 53, w: 32, h: 35, angle: 0 },
];

/** Ce qui s'écrit sous les photos avec ce thème : la nature du texte, pas une
 *  fausse date. */
function motSousPhoto(theme: Theme | null): string | null {
  const l = theme?.legendes;
  return l && l !== "rien" ? t(`creation.apercu.${l}`) : null;
}

function useFamille(theme: Theme | null, quoi: "titres" | "texte"): string | undefined {
  const tour = useSyncExternalStore(surLesApercus, tourDesApercus, tourDesApercus);
  const posee = quoi === "titres" ? theme?.police_titres : theme?.police_texte;
  if (!theme || !posee || tour === 0) return undefined;
  const famille = familleApercu(theme, quoi);
  return document.fonts.check(`12px "${famille}"`) ? pile(famille) : undefined;
}

export function ApercuThemeGrand({
  theme,
  photos,
  titre,
  ratio,
  bref = false,
}: {
  theme: Theme | null;
  /** Les miniatures du dossier : la première est la couverture. */
  photos: string[];
  titre: string;
  /** Largeur sur hauteur d'une page du format choisi. */
  ratio: number;
  /** La couverture et une planche, sans la grande : l'iPhone, et le rappel. */
  bref?: boolean;
}) {
  useEffect(() => {
    if (theme) chargerFacesApercu(theme);
  }, [theme]);
  const titres = useFamille(theme, "titres");
  const texte = useFamille(theme, "texte");
  const mot = motSousPhoto(theme);
  const fond = theme?.couverture_fond;
  const [couverture, ...reste] = photos;
  const photo = (i: number) => (reste.length > 0 ? reste[i % reste.length] : couverture);

  const planche = (cases: Case[], i: number, debut: number) => {
    const page = theme ? fondDeLaPlanche(theme, i) : undefined;
    return (
      <div
        className="apercu-grand-planche"
        style={{ aspectRatio: 2 * ratio, background: page ?? "var(--paper)", color: encreLisible(page, ENCRE_LIVRE) }}
      >
        {cases.map((c, k) => {
          const src = photo(debut + k);
          return (
            <span
              key={k}
              className={"apercu-grand-case" + (theme?.carnet && c.angle !== 0 ? " carnet" : "")}
              style={
                {
                  left: `${c.x}%`,
                  top: `${c.y}%`,
                  width: `${c.w}%`,
                  height: `${c.h}%`,
                  "--angle": `${c.angle}deg`,
                } as CSSProperties
              }
            >
              {src ? <img src={src} alt="" /> : <span className="aplat" />}
              {mot && <small style={{ fontFamily: texte }}>{mot}</small>}
            </span>
          );
        })}
      </div>
    );
  };

  return (
    <div
      className={"apercu-grand" + (bref ? " bref" : "")}
      role="img"
      aria-label={t("creation.apercu.nom")}
      // Un format debout serait trop haut à pleine largeur : le tout reste sous
      // 460 pixels.
      style={{ maxWidth: bref ? undefined : Math.min(460, 460 * ratio * 1.1) }}
    >
      {!bref && planche(A_TROIS, 1, 2)}
      <div className="apercu-grand-rang">
        <div
          className="apercu-grand-couv"
          style={{ aspectRatio: ratio, background: fond ?? "var(--paper)" }}
        >
          {couverture ? <img src={couverture} alt="" /> : <span className="aplat" />}
          <span
            className="apercu-grand-titre"
            style={{ color: encreLisible(fond, ENCRE_LIVRE), fontFamily: titres }}
          >
            {titre}
          </span>
        </div>
        {planche(A_DEUX, 0, 0)}
      </div>
    </div>
  );
}
