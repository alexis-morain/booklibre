// Un thème sur les vraies photos de l'album (T-s2) : la couverture et une
// planche, telles que l'album les porterait une fois le thème posé.
//
// **Ni maquette ni image figée.** `album` est celui que `changerDeTheme` rend
// (le même calcul que le choix), la planche est dessinée par le rendu de scène
// de l'éditeur (`sceneOf` puis `SceneCanvas`, dans la face des titres que le
// PDF embarquera), et ses photos sont les vignettes de l'album. La couverture,
// elle, n'a pas de scène : c'est une vignette DOM à la manière de
// `CoverView` — photo, fond du thème, titre dans la face des titres — et le
// dit : un aperçu, pas la feuille d'impression.

import { useEffect, useMemo, useRef, useState, useSyncExternalStore } from "react";
import { Album, spreadGeometry } from "./album";
import { encreLisible, ENCRE_LIVRE } from "./couleur";
import { famillesLegendes, measureMm, pile } from "./font";
import { t } from "./i18n";
import { SceneCanvas } from "./SceneCanvas";
import { sceneOf } from "./scene";
import type { Theme } from "./theme";
import {
  chargerFacesApercu,
  familleApercu,
  surLesApercus,
  tourDesApercus,
} from "./themeApercu";
import { cachedThumb, loadThumb } from "./thumbs";

/** La planche que l'aperçu montre : la première qui a deux photos ou plus, à
 *  défaut la première qui en a une. */
export function plancheDApercu(album: Album): number {
  const deux = album.spreads.findIndex((s) => s.slots.length >= 2);
  if (deux !== -1) return deux;
  return Math.max(
    0,
    album.spreads.findIndex((s) => s.slots.length >= 1),
  );
}

function useVignette(src: string | undefined): string | undefined {
  const [url, setUrl] = useState<string | undefined>(() => (src ? cachedThumb(src) : undefined));
  useEffect(() => {
    if (!src) return;
    let vivant = true;
    if (!cachedThumb(src)) setUrl(undefined);
    loadThumb(src).then(
      (u) => vivant && setUrl(u),
      () => {},
    );
    return () => {
      vivant = false;
    };
  }, [src]);
  return url;
}

export function ApercuTheme({
  album,
  theme,
  largeur = 200,
}: {
  /** L'album avec ce thème posé (ou sans thème : le sien, retiré). */
  album: Album;
  /** Le thème dont on dessine les faces ; `null` : celles du livre. */
  theme: Theme | null;
  /** La largeur de la planche, en pixels CSS. */
  largeur?: number;
}) {
  // Les faces du thème ne sont lues qu'ici, à la demande, et jamais posées à
  // côté de l'album : un regard n'écrit rien.
  useEffect(() => {
    if (theme) chargerFacesApercu(theme);
  }, [theme]);
  const tour = useSyncExternalStore(surLesApercus, tourDesApercus);
  const titres = theme?.police_titres ? familleApercu(theme, "titres") : undefined;
  const texte = theme?.police_texte ? familleApercu(theme, "texte") : undefined;
  const chargeeTitres = tour >= 0 && !!titres && document.fonts.check(`12px "${titres}"`);
  const chargeeTexte = tour >= 0 && !!texte && document.fonts.check(`12px "${texte}"`);
  // L'album pose sa face de titres, mais elle est « du thème » : à l'écran de
  // l'aperçu, c'est la face d'aperçu du thème qu'on dessine.
  const familleTitres = chargeeTitres ? titres : undefined;
  const familleTexte = chargeeTexte ? texte : undefined;

  // Un thème ne porte pas de face de légendes : celle du livre reste devant.
  const familleLegendes = famillesLegendes(album)[1];

  const i = plancheDApercu(album);
  const spread = album.spreads[i];
  const geom = useMemo(() => spreadGeometry(album), [album]);
  const mm = largeur / geom.w;
  const scene = useMemo(
    () =>
      spread
        ? sceneOf(
            spread,
            geom,
            (s, mmTaille, famille) => measureMm(s, mmTaille, famille ?? familleTexte),
            familleLegendes ?? familleTitres,
            familleLegendes,
          )
        : null,
    // `tour` : une face qui arrive refait la mesure.
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [spread, geom, familleTitres, familleLegendes, familleTexte, tour],
  );
  const canvas = useRef<HTMLCanvasElement | null>(null);

  const cover = album.cover;
  const fond = cover?.fond;
  const photo = useVignette(cover?.photo?.src ?? spread?.slots[0]?.src);
  const encre = encreLisible(fond, ENCRE_LIVRE);
  const ratio = album.trim_mm.w / album.trim_mm.h;
  const hauteurCouv = 96;

  return (
    <div className="apercu-theme">
      <figure className="apercu-theme-couv" aria-label={t("theme.apercu.couverture")}>
        <div
          className="apercu-theme-feuille"
          style={{
            width: hauteurCouv * ratio,
            height: hauteurCouv,
            background: fond ?? "var(--paper)",
          }}
        >
          {photo ? (
            <img className="apercu-theme-photo" src={photo} alt="" />
          ) : (
            <span className="apercu-theme-photo aplat" />
          )}
          <span
            className="apercu-theme-titre"
            style={{ color: encre, fontFamily: familleTitres ? pile(familleTitres) : undefined }}
          >
            {cover?.title || album.title}
          </span>
        </div>
      </figure>
      {scene && (
        <figure
          className="apercu-theme-planche"
          aria-label={t("theme.apercu.planche")}
          // La face du texte du thème devient celle que le canvas lit ; la boîte
          // est celle de la planche, le canvas s'y pose.
          style={
            {
              width: geom.w * mm,
              height: geom.h * mm,
              ...(familleTexte ? { "--font-book": pile(familleTexte) } : {}),
            } as React.CSSProperties
          }
        >
          <SceneCanvas scene={scene} geom={geom} mm={mm} canvasRef={canvas} />
        </figure>
      )}
    </div>
  );
}

/**
 * L'aperçu d'un thème **avant la première composition** (écran de création) :
 * il n'y a pas encore d'album, donc pas de scène. La couverture reprend la
 * miniature que l'écran propose déjà, sur le fond et dans la face de titres
 * du thème ; la planche, deux miniatures du dossier sur le fond de page. Ce
 * sont les photos du dossier choisi (celles que les fichiers embarquent, comme
 * le reste de l'écran), pas une maquette ; la planche composée, elle, se dessine
 * dès la composition par `ApercuTheme`, dans le panneau Police.
 */
export function ApercuThemeCreation({
  theme,
  photos,
  titre,
  ratio,
}: {
  theme: Theme | null;
  /** Les miniatures du dossier : la première est la couverture, les suivantes la planche. */
  photos: { url: string; ratio: number }[];
  titre: string;
  /** Largeur sur hauteur d'une page du format choisi. */
  ratio: number;
}) {
  useEffect(() => {
    if (theme) chargerFacesApercu(theme);
  }, [theme]);
  const tour = useSyncExternalStore(surLesApercus, tourDesApercus);
  const titres = theme?.police_titres ? familleApercu(theme, "titres") : undefined;
  const famille = tour >= 0 && titres && document.fonts.check(`12px "${titres}"`) ? titres : undefined;
  const fond = theme?.couverture_fond;
  const page = theme?.pages_fonds?.[0];
  const hauteur = 96;
  const [couverture, ...reste] = photos;
  const planche = reste.slice(0, 2);
  return (
    <div className="apercu-theme">
      <figure className="apercu-theme-couv" aria-label={t("theme.apercu.couverture")}>
        <div
          className="apercu-theme-feuille"
          style={{ width: hauteur * ratio, height: hauteur, background: fond ?? "var(--paper)" }}
        >
          {couverture ? (
            <img className="apercu-theme-photo" src={couverture.url} alt="" />
          ) : (
            <span className="apercu-theme-photo aplat" />
          )}
          <span
            className="apercu-theme-titre"
            style={{
              color: encreLisible(fond, ENCRE_LIVRE),
              fontFamily: famille ? pile(famille) : undefined,
            }}
          >
            {titre}
          </span>
        </div>
      </figure>
      <figure className="apercu-theme-planche" aria-label={t("theme.apercu.planche")}>
        <div
          className="apercu-theme-double"
          style={{ height: hauteur, width: 2 * hauteur * ratio, background: page ?? "var(--paper)" }}
        >
          {[0, 1].map((k) => (
            <span key={k} className="apercu-theme-case">
              {planche[k] ? (
                <img src={planche[k].url} alt="" />
              ) : (
                <span className="aplat" />
              )}
            </span>
          ))}
        </div>
      </figure>
    </div>
  );
}
