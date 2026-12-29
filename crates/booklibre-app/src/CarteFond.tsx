// Le fond d'une carte (K3) : simple ou détaillé, ce que le détaillé montre, et
// l'encart qui le télécharge. **Choisir ne télécharge rien** : le réseau attend
// le bouton, et l'encart dit d'abord à qui l'on s'adresse.

import { useEffect, useId, useRef, useState } from "react";
import type { Album } from "./album";
import { colophonCompleter } from "./bridge";
import { BASCULES } from "./carte";
import { hasColophon } from "./edits";
import { annuler, oublierEchec, telecharger, useFondCarte } from "./fond-carte";
import { langue, t } from "./i18n";
import type { Carte } from "./useCarte";

export function Fond({
  album,
  carte,
  onColophon,
}: {
  album: Album;
  carte: Carte;
  /** Ajouter la page de colophon, ou ses mentions quand elle est déjà là. */
  onColophon?: () => void;
}) {
  const ids = useId();
  const { reglages, infos, regler } = carte;
  const detaille = reglages.fond === "detaille";
  const champ = useRef<HTMLFieldSetElement>(null);
  // Sans moteur (la démo), il n'y a pas de fond à proposer.
  if (!infos) return null;
  return (
    <fieldset ref={champ} className="carte-champ">
      <legend className="props-titre">{t("carte.fond")}</legend>
      <div className="fond-cibles" role="radiogroup" aria-label={t("carte.fond")}>
        {(["embarque", "detaille"] as const).map((f) => (
          <label key={f} className={"fond-cible" + ((f === "detaille") === detaille ? " actif" : "")}>
            <input
              type="radio"
              name={`${ids}-fond`}
              checked={(f === "detaille") === detaille}
              onChange={() =>
                // Les noms du fond suivent la langue de l'écran au moment du choix.
                regler(() => (f === "detaille" ? { fond: f, langue_fond: langue() } : { fond: f, langue_fond: undefined }))
              }
            />
            {t(`carte.fond.${f}`)}
          </label>
        ))}
      </div>
      {detaille && (
        <>
          <div className="carte-bascules" role="group" aria-label={t("carte.fond.montrer")}>
            {BASCULES.map((b) => (
              <label key={b} className="carte-bascule">
                <input
                  type="checkbox"
                  checked={reglages[b] !== false}
                  onChange={(e) => {
                    const oui = e.target.checked;
                    regler(() => ({ [b]: oui }));
                  }}
                />
                {t(`carte.fond.${b}`)}
              </label>
            ))}
          </div>
          {!infos.raison && (
            <Telechargement
              carte={carte}
              album={album}
              versChoix={() => champ.current?.querySelector<HTMLElement>("input:checked")?.focus()}
            />
          )}
          {!infos.raison && !infos.fond_refus && onColophon && <Mentions album={album} onColophon={onColophon} />}
        </>
      )}
    </fieldset>
  );
}

function Telechargement({ carte, album, versChoix }: { carte: Carte; album: Album; versChoix: () => void }) {
  const { infos, demande, fondsLus } = carte;
  const etat = useFondCarte();
  // Le fond vient d'arriver, les infos pas encore : l'encart ne repropose rien.
  const enCours = etat.enCours ?? (etat.recus !== fondsLus ? { faites: 1, total: 1 } : null);
  const refus = infos?.fond_refus;
  const sansFond = refus === "monde" || refus === "pole";
  const cle = JSON.stringify(demande);
  // Un échec est celui d'une carte et de son cadrage : ailleurs, il ne dit rien.
  useEffect(() => oublierEchec, [cle]);

  // Le bouton pressé disparaît : le clavier passe à celui qui prend sa place.
  const zone = useRef<HTMLDivElement>(null);
  const dedans = useRef(false);
  const vue = enCours ? "cours" : refus ? "refus" : "la";
  useEffect(() => {
    if (!dedans.current) return;
    const bouton = zone.current?.querySelector<HTMLElement>("button");
    if (bouton) bouton.focus();
    else {
      dedans.current = false;
      versChoix();
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [vue]);

  return (
    <div
      ref={zone}
      onFocus={() => (dedans.current = true)}
      onBlur={(e) => {
        // Un bouton retiré part sans destination ; un départ voulu en a une.
        if (e.relatedTarget) dedans.current = false;
      }}
    >
      <p className="hors-vue" role="status">
        {enCours ? t("carte.fond.en_cours") : etat.echec ? t(`carte.fond.echec.${etat.echec}`) : ""}
      </p>
      {enCours ? (
        <div className="encart qual">
          <p>{t("carte.fond.en_cours")}</p>
          <progress
            className="carte-progres"
            max={enCours.total || undefined}
            value={enCours.total ? enCours.faites : undefined}
            aria-label={t("carte.fond.en_cours")}
          />
          {enCours.total > 1 && (
            <p>
              <small>{t("carte.fond.tuiles", { n: enCours.faites, total: enCours.total })}</small>
            </p>
          )}
          <div className="encart-gestes">
            <button type="button" onClick={annuler}>
              {t("carte.fond.annuler")}
            </button>
          </div>
        </div>
      ) : refus ? (
        <div className="encart qual">
          <p>{etat.echec ? t(`carte.fond.echec.${etat.echec}`) : t(`carte.fond.refus.${refus}`)}</p>
          {!sansFond && (
            <>
              <p>
                <small>{t("carte.fond.services")}</small>
              </p>
              <div className="encart-gestes">
                <button type="button" onClick={() => void telecharger(album, demande)}>
                  {t(etat.echec ? "carte.fond.reessayer" : "carte.fond.telecharger")}
                </button>
              </div>
            </>
          )}
        </div>
      ) : null}
    </div>
  );
}

/** Le détail des mentions que demandent les licences du fond va au colophon :
 *  proposé quand la page n'y est pas, ou ne les porte pas encore. */
function Mentions({ album, onColophon }: { album: Album; onColophon: () => void }) {
  const la = hasColophon(album);
  const [manquent, setManquent] = useState(false);
  useEffect(() => {
    if (!la) return;
    let vivant = true;
    colophonCompleter(album).then((c) => vivant && setManquent(c != null));
    return () => {
      vivant = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [la, album.spreads]);
  // Un album d'avant le colophon n'a pas de quoi l'écrire.
  if (la ? !manquent : !album.colophon) return null;
  return (
    <div className="encart qual">
      <p>{t(la ? "carte.fond.colophon.manque" : "carte.fond.colophon")}</p>
      <div className="encart-gestes">
        <button type="button" onClick={onColophon}>
          {t(la ? "carte.fond.colophon.completer" : "carte.fond.colophon.ajouter")}
        </button>
      </div>
    </div>
  );
}
