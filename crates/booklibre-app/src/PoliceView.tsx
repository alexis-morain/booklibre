// Thème et police de l'album. Le thème : un choix posé d'un coup, sur tout album,
// ancien ou neuf (T-s2). La police : une face pour tout le livre, copiée à côté
// d'`album.json` pour qu'il voyage.
//
// Elle partageait son panneau avec le format jusqu'à la session C3 ; le
// format vit désormais dans Recomposer (`RecomposerView.tsx`), et le
// changement de format sans recomposer derrière son lien (`BasculeView.tsx`).
// Changer de police ne bouge pas une planche, pas une photo, pas un
// recadrage : seules les chasses changent, donc les coupures de ligne, et au
// rendu seulement.
//
// Rien n'est écrit ici sauf le fichier de la police, qui est le seul octet
// que le moteur doit poser à côté de l'album. Le reste passe par
// l'historique d'édition : ⌘Z l'annule, ⌘S la grave.
//
// La liste des polices vit dans `ListePolices.tsx`, partagée avec le popover
// d'un bloc.

import { useLayoutEffect, useMemo, useRef } from "react";
import { Album, Police, TailleLegendes } from "./album";
import { ApercuTheme } from "./ApercuTheme";
import { changerDeTheme, themeDe, type Theme } from "./theme";
import { NoteCarnet, ThemeChoix } from "./ThemeChoix";
import { PoliceEtat, PoliceOfferte } from "./bridge";
import { Dialogue } from "./Dialogue";
import { t } from "./i18n";
import { ListePolices } from "./ListePolices";
import { nomLisible } from "./police";
import { StyleLegendes } from "./StyleLegendes";

export function PoliceView({
  polices,
  policeAlbum,
  policeInfo,
  absents,
  filtre,
  onFiltre,
  onPolice,
  onRendrePolice,
  album,
  themes,
  onTheme,
  onRecomposer,
  surLegendes = false,
  onTailleLegendes,
  onPoliceLegendes,
  onClose,
}: {
  polices: PoliceOfferte[];
  policeAlbum: Police | null;
  policeInfo: PoliceEtat | null;
  /** The album's characters this face cannot draw, from the engine. */
  absents: string[];
  filtre: string;
  onFiltre: (v: string) => void;
  onPolice: (p: PoliceOfferte) => void;
  onRendrePolice: () => void;
  /** L'album tel que l'éditeur le tient : les aperçus de thème sont faits de lui. */
  album: Album;
  themes: Theme[];
  /** Un pas d'annulation : poser ce thème, ou « Sans thème » (`null`). */
  onTheme: (id: string | null) => void;
  /** Ouvrir Recomposer : le geste explicite qui donne le carnet d'un thème tout de suite. */
  onRecomposer: () => void;
  /** Ouvert depuis les légendes : leur section vient sous les yeux. */
  surLegendes?: boolean;
  onTailleLegendes: (v: TailleLegendes | null) => void;
  onPoliceLegendes: (p: Police | null) => void;
  onClose: () => void;
}) {
  // Chaque choix, sur l'album lui-même : le résultat exact de `changerDeTheme`,
  // celui que le choix produirait. Calculé une fois par album et par liste.
  const candidats = useMemo(() => {
    const ancien = album.theme ? themeDe(album.theme) : undefined;
    const de = new Map<string | null, Album>();
    for (const th of [null, ...themes]) {
      de.set(
        th?.id ?? null,
        changerDeTheme(
          album,
          ancien ? { theme: ancien, faces: {} } : null,
          th ? { theme: th, faces: {} } : null,
        ),
      );
    }
    return de;
  }, [album, themes]);

  const legendes = useRef<HTMLElement>(null);
  useLayoutEffect(() => {
    if (surLegendes) legendes.current?.scrollIntoView({ block: "start" });
  }, [surLegendes]);

  return (
    <Dialogue titre={t("bar.format")} onClose={onClose} className="bascule" panelClassName="bascule-panel">
        {themes.length > 0 && (
          <section className="theme-section" aria-labelledby="theme-titre">
            <h3 id="theme-titre" className="theme-titre">
              {t("theme.titre")}
            </h3>
            <p className="bascule-intro">{t("theme.intro")}</p>
            {/* Poser un thème ne recompose pas : son carnet vient à la prochaine
                composition. Dit, avec le geste pour l'avoir maintenant. */}
            {album.theme && themeDe(album.theme)?.carnet && <NoteCarnet onRecomposer={onRecomposer} />}
            <ThemeChoix
              nom="theme-album"
              themes={themes}
              choisi={album.theme && themeDe(album.theme) ? album.theme : null}
              onChoisir={onTheme}
              apercu={(th) => (
                <ApercuTheme album={candidats.get(th?.id ?? null) ?? album} theme={th} />
              )}
            />
          </section>
        )}

        <p className="bascule-intro">{t("police.intro")}</p>

        {/* Ce dans quoi le livre sort, et ce qu'il pèse. Le poids est dit
            plutôt que subi : une face du système sortie de sa collection peut
            faire des mégaoctets, et l'album les porte. */}
        <p className="police-courante">
          {policeAlbum ? (
            <>
              <strong>{nomLisible(policeAlbum)}</strong>

              {policeInfo && !policeInfo.manquante && (
                <span className="police-poids">
                  {" · "}
                  {t("police.poids", { ko: Math.round(policeInfo.octets / 1024) })}
                </span>
              )}
              <button className="link police-rendre" onClick={onRendrePolice}>
                {t("police.rendre")}
              </button>
            </>
          ) : (
            <strong>{t("police.projet")}</strong>
          )}
        </p>
        {policeInfo?.manquante && (
          <p className="bascule-alerte">{t("police.manquante")}</p>
        )}
        {absents.length > 0 && (
          <p className="bascule-alerte">{phraseAbsents(absents)}</p>
        )}

        {polices.length > 0 && (
          <ListePolices
            polices={polices}
            projet={{
              libelle: t("police.projet"),
              note: t("police.projet.note"),
              choisi: !policeAlbum,
              onChoisir: onRendrePolice,
            }}
            estChoisie={(p) => policeAlbum?.postscript === p.postscript}
            onVoix={onPolice}
            onFace={onPolice}
            filtre={filtre}
            onFiltre={onFiltre}
          />
        )}

        <section ref={legendes} className="police-legendes" aria-labelledby="police-legendes">
          <h3 id="police-legendes" className="police-legendes-titre">
            {t("legendes.style")}
          </h3>
          <StyleLegendes album={album} onTaille={onTailleLegendes} onPolice={onPoliceLegendes} />
        </section>
    </Dialogue>
  );
}


/** « Cette police ne dessine pas N caractères… », la liste entre guillemets,
 *  coupée à douze : au-delà, le nombre dit tout. */
export function phraseAbsents(absents: readonly string[]): string {
  const liste =
    absents.slice(0, 12).map((c) => `« ${c} »`).join(", ") +
    (absents.length > 12 ? "…" : "");
  return absents.length === 1
    ? t("police.absents.un", { liste })
    : t("police.absents", { n: absents.length, liste });
}
