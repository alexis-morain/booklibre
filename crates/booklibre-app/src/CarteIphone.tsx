// L'écran d'une carte sur iPhone (K1) : l'aperçu en haut, tout ce qui se règle
// dessous. Les champs, les lieux et l'aperçu sont ceux du panneau de
// l'ordinateur (`CartePanneau`), et `useCarte` écrit pour les deux. Ici, il n'y
// a que la mise en page du doigt, et un bouton pour chaque glissement.

import { useEffect, useRef, useState, type ReactNode } from "react";
import type { Album } from "./album";
import { Rangee } from "./AjoutsIphone";
import { carteDe } from "./carte";
import { Cadreur, PAS_POIGNEE } from "./CarteCadreur";
import { AjoutLieu, Lieux } from "./CarteLieux";
import { Encres, Epingles, Habillage, NomsEtTrait, Trajet } from "./CarteReglages";
import { Fleches, Signe } from "./Fleches";
import { t } from "./i18n";
import { Ecran } from "./IphoneView";
import { useAuDessusDuClavier } from "./TexteView";
import { cadragePousse, cadrageZoome, PAS_ZOOM, useCarte, type EcrireCarte, type ObjetCarte } from "./useCarte";

const CLE = "iphone.carte";

/** Le lieu ouvert, qu'une page tuée par iOS doit retrouver. */
function retenir(ou: string, lieu: string | null) {
  try {
    sessionStorage.setItem(CLE, JSON.stringify({ ou, lieu }));
  } catch {
    // Sans stockage, la carte se rouvre sans lieu ouvert.
  }
}
function relire(ou: string): string | null {
  try {
    const b = JSON.parse(sessionStorage.getItem(CLE) ?? "null");
    return b?.ou === ou && typeof b.lieu === "string" ? b.lieu : null;
  } catch {
    return null;
  }
}

export function CarteIphone({
  album,
  cle,
  planche,
  index,
  objet,
  version,
  pas,
  onReglages,
  onOk,
}: {
  album: Album;
  /** Son dossier : ce qui était ouvert s'y rattache. */
  cle: string;
  planche: number;
  /** Le rang de la carte sur sa planche. */
  index: number;
  objet: ObjetCarte;
  /** Change quand les dessins des cartes ont été rechargés. */
  version: number;
  /** Annuler et rétablir. */
  pas: ReactNode;
  onReglages: EcrireCarte;
  onOk: () => void;
}) {
  const ou = `${cle}/${planche}/${index}`;
  const [ouvert, setOuvert] = useState<string | null>(() => relire(ou));
  useEffect(() => retenir(ou, ouvert), [ou, ouvert]);
  const carte = useCarte({ album, objet, onReglages, onAjoute: setOuvert });
  const { source, desPhotos, reglages, infos, abandons, forme, relie, cadrage } = carte;
  const [pose, setPose] = useState(false);
  const cadre = useAuDessusDuClavier();
  const ecran = useRef<HTMLDivElement>(null);
  useEffect(() => ecran.current?.focus({ preventScroll: true }), []);
  // Le clavier monte, l'écran rétrécit : le champ où l'on écrit reste en vue.
  useEffect(() => {
    const champ = document.activeElement;
    if (champ instanceof HTMLInputElement && ecran.current?.contains(champ)) champ.scrollIntoView({ block: "nearest" });
  }, [cadre.height]);
  // L'app passe derrière : iOS peut la tuer là. Le champ en cours s'écrit
  // comme quand on le quitte.
  useEffect(() => {
    const cacher = () => {
      const champ = document.activeElement;
      if (document.hidden && champ instanceof HTMLElement && ecran.current?.contains(champ)) champ.blur();
    };
    document.addEventListener("visibilitychange", cacher);
    return () => document.removeEventListener("visibilitychange", cacher);
  }, []);

  const dessin = infos?.raison ? undefined : carteDe(objet, objet.w);
  const poserLa = (point: [number, number] | undefined, depuis?: ObjetCarte) => {
    setPose(false);
    if (point) carte.poser(point, depuis);
  };
  const lieux = infos?.lieux ?? [];
  const section = (titre: string, contenu: ReactNode) => (
    <fieldset className="carte-champ">
      <legend className="iphone-section">{titre}</legend>
      {contenu}
    </fieldset>
  );

  return (
    <div ref={ecran} className="iphone-carte" style={cadre} role="group" aria-label={t("carte.panneau")} tabIndex={-1}>
      <Ecran
        gauche={pas}
        droite={
          <button className="iphone-nav-bouton iphone-nav-ok" onClick={onOk}>
            {t("retouche.ok")}
          </button>
        }
      >
        {infos?.raison && (
          <p className="iphone-carte-raison" role="status">
            {infos.raison === "carte_vide.photos" || infos.raison === "carte_vide.un_lieu"
              ? t(`carte.iphone.${infos.raison}`)
              : t(`carte.raison.${infos.raison}`)}
          </p>
        )}
        <Cadreur
          tactile
          objet={objet}
          version={version}
          cadrage={cadrage}
          manuel={reglages.cadrage != null}
          vide={infos?.raison != null}
          abandons={abandons}
          lieux={desPhotos ? lieux : []}
          ouvert={ouvert}
          goutte={forme === "goutte" || forme === "goutte_numerotee"}
          pose={pose}
          onLieu={setOuvert}
          onDeplacer={carte.deplacer}
          onPoser={poserLa}
          onCadrage={carte.cadrer}
        />
        {pose && (
          <button type="button" className="iphone-secondaire" onClick={() => poserLa([0.5, 0.5], objet)}>
            {t("carte.iphone.milieu")}
          </button>
        )}
        {dessin && cadrage && !pose && (
          <Rangee nom={t("carte.iphone.cadrage")}>
            <button
              type="button"
              aria-label={t("carte.iphone.loin")}
              onClick={() => carte.cadrer((c) => cadrageZoome(c, 1 / PAS_ZOOM))}
            >
              <Signe d="M 5 12 H 19" />
            </button>
            <button
              type="button"
              aria-label={t("carte.iphone.pres")}
              onClick={() => carte.cadrer((c) => cadrageZoome(c, PAS_ZOOM))}
            >
              <Signe d="M 5 12 H 19 M 12 5 V 19" />
            </button>
            <Fleches onPousser={(x, y) => carte.cadrer((c) => cadragePousse(c, dessin, x, y))} />
          </Rangee>
        )}

        {section(
          t("carte.lieux"),
          <>
            <p className="iphone-doux">
              {"source" in source
                ? t("carte.source.photos")
                : t("carte.source.voyage", { de: source.debut + 1, a: source.fin })}
              {lieux.length > 0 && <> · {t("carte.lieux.n", { n: lieux.filter((l) => !l.masque).length })}</>}
            </p>
            {!desPhotos && <p>{t("carte.iphone.voyage")}</p>}
            {lieux.length > 0 && (
              <Lieux
                key={abandons}
                lieux={lieux}
                reglages={reglages.lieux ?? {}}
                carte={{ couleur: carte.couleurEpingle, taille: carte.taille }}
                ouvert={ouvert}
                detaillable={desPhotos}
                onOuvrir={setOuvert}
                onEchap={() => setOuvert(null)}
                onLieu={carte.reglerLieu}
                onOrdre={carte.ordonner}
                onRetirer={carte.retirer}
                onPousser={(id, x, y) => carte.deplacer(id, x * PAS_POIGNEE, y * PAS_POIGNEE)}
              />
            )}
            {reglages.ordre && (
              <button type="button" className="link carte-auto" onClick={carte.rendreOrdre}>
                {t("carte.ordre.rendre")}
              </button>
            )}
            {desPhotos && (
              <AjoutLieu
                pose={infos?.raison ? undefined : pose}
                onPose={setPose}
                pres={carte.pres}
                onVille={carte.ajouterVille}
              />
            )}
          </>,
        )}
        {section(t("carte.palette"), <Encres carte={carte} />)}
        {section(t("carte.epingles"), <Epingles carte={carte} />)}
        <NomsEtTrait carte={carte} />
        {relie && section(t("carte.trajet"), <Trajet carte={carte} />)}
        {section(t("carte.habillage"), <Habillage carte={carte} />)}
      </Ecran>
    </div>
  );
}
