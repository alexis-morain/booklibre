// L'étape « Pages et prix » de la création, sur ordinateur et sur iPhone : la
// longueur du livre, puis ce que coûterait le livre imprimé.
//
// Rien ne se calcule ici : les livres, leurs bornes et leurs prix viennent du
// relais (`guichet.ts`). Il reçoit un format, une reliure, un nombre de pages et
// un pays ; ni photo, ni titre. Sans relais compilé, l'écran ne parle pas de
// prix ; sans réponse, il le dit et la composition reste ouverte.

import { type ReactNode, useState } from "react";
import { useRelais } from "./CommandeView";
import {
  bornesInterieures,
  type Finition,
  livresDuFormat,
  livresPour,
  nomDuPays,
  nomFinition,
  paysOuverts,
  paysPropose,
  prixDeCentimes,
  prixEnClair,
  type Prix,
} from "./commande";
import { clePrix, usePrix } from "./guichet";
import { type Lang, t, useLangue } from "./i18n";
import {
  estimerLivre,
  type Longueur,
  longueursOffertes,
  pagesSaisies,
  PLANCHES_MAX,
  PLANCHES_MIN,
} from "./nouvelAlbum";

export type Dossier = { photos: number; petit: boolean };

/** Le total d'un prix, ou rien quand le relais ne sait pas le dire. */
const total = (p: Prix | null | undefined, l: Lang) =>
  p && p.prix_ttc_centimes !== null ? prixDeCentimes(p.prix_ttc_centimes, l) : null;

export function LongueurPrix({
  dossier,
  parPlanche,
  format,
  planches,
  onPlanches,
  children,
}: {
  dossier: Dossier;
  parPlanche: number;
  /** Le nom moteur du format choisi. */
  format: string;
  planches: number;
  onPlanches: (n: number) => void;
  /** Sous la longueur : le rappel du livre choisi, sur l'ordinateur. */
  children?: ReactNode;
}) {
  const langue = useLangue();
  const { relais, sonde, sonder } = useRelais();
  const livres = livresDuFormat(relais, format);
  const ouverts = paysOuverts(livres, langue);
  const [paysChoisi, setPays] = useState<string | null>(null);
  const [finitionChoisie, setFinition] = useState<Finition | null>(null);
  const pays = ouverts.some((p) => p.code === paysChoisi)
    ? paysChoisi!
    : paysPropose(ouverts, navigator.language);
  const reliures = livresPour(livres, pays);
  const livre = reliures.find((l) => l.finition === finitionChoisie) ?? reliures[0];

  const estimer = (n: number) => estimerLivre({ ...dossier, planches: n, parPlanche });
  const estimation = estimer(planches);
  /** Hors des bornes de la reliure, le relais refuserait : on ne demande pas. */
  const cle = (pages: number) => {
    if (!livre) return null;
    const { min, max } = bornesInterieures(livre);
    return pages < min || pages > max ? null : clePrix(format, livre.finition, pages, pays);
  };
  const longueurs = dossier.petit ? [] : longueursOffertes(dossier.photos, parPlanche);

  return (
    <div className="longueur">
      <div className="longueur-livre">
        {dossier.petit ? (
          <p className="longueur-petit">
            {t("creation.pages.petit", { n: dossier.photos, pages: estimation.pages })}
          </p>
        ) : (
          <>
            <div className="longueur-choix" role="radiogroup" aria-label={t("creation.pages.groupe")}>
              {longueurs.map((l) => (
                <LigneLongueur
                  key={l.role}
                  longueur={l}
                  photos={estimer(l.planches).photos}
                  cle={cle(l.planches * 2)}
                  langue={langue}
                  choisie={l.planches === planches}
                  onChoisir={() => onPlanches(l.planches)}
                />
              ))}
            </div>
            <PagesExactes planches={planches} onPlanches={onPlanches} />
          </>
        )}
        {children}
      </div>

      {relais?.etat !== "absent" && (
        <section className="longueur-prix" aria-labelledby="longueur-prix-titre">
          <h2 id="longueur-prix-titre">{t("creation.prix.titre")}</h2>
          <p>{t("creation.prix.explique")}</p>
          {relais === null && <p role="status">{t("commande.prix.lecture")}</p>}
          {relais?.etat === "injoignable" && (
            <p role="status">
              {t("creation.prix.injoignable")}{" "}
              <button type="button" className="link" disabled={sonde} onClick={sonder}>
                {t("commande.reessayer")}
              </button>
            </p>
          )}
          {relais?.etat === "joignable" && !livre && <p>{t("creation.prix.format")}</p>}
          {livre && (
            <>
              {ouverts.length > 1 && (
                <label className="longueur-pays">
                  <span>{t("commande.pays")}</span>
                  <select value={pays} onChange={(e) => setPays(e.target.value)}>
                    {ouverts.map((p) => (
                      <option key={p.code} value={p.code}>
                        {p.nom}
                      </option>
                    ))}
                  </select>
                </label>
              )}
              <div className="longueur-reliures" role="radiogroup" aria-label={t("creation.reliure")}>
                {reliures.map((l) => (
                  <label key={l.finition}>
                    <input
                      type="radio"
                      name="creation-reliure"
                      checked={l.finition === livre.finition}
                      onChange={() => setFinition(l.finition)}
                    />
                    <span>
                      {nomFinition(l.finition)}{" "}
                      <small>{t("commande.finition.pages", bornesInterieures(l))}</small>
                    </span>
                  </label>
                ))}
              </div>
              <DetailPrix
                cle={cle(estimation.pages)}
                pages={estimation.pages}
                bornes={bornesInterieures(livre)}
                petit={dossier.petit}
                pays={nomDuPays(pays, langue)}
                langue={langue}
              />
            </>
          )}
        </section>
      )}
    </div>
  );
}

function LigneLongueur({
  longueur,
  photos,
  cle,
  langue,
  choisie,
  onChoisir,
}: {
  longueur: Longueur;
  photos: number;
  cle: string | null;
  langue: Lang;
  choisie: boolean;
  onChoisir: () => void;
}) {
  const { etat } = usePrix(cle);
  const prix = total(etat?.prix, langue);
  return (
    <label className={"longueur-ligne" + (choisie ? " actif" : "")}>
      <input type="radio" name="creation-longueur" checked={choisie} onChange={onChoisir} />
      <span className="longueur-nom">{t(`creation.longueur.${longueur.role}`)}</span>
      <span className="longueur-prix-ligne">{prix}</span>
      <small>{t("creation.longueur.contenu", { pages: longueur.planches * 2, n: photos })}</small>
    </label>
  );
}

/** Le nombre exact, en pages : le champ garde ce qu'on tape, et ne parle au
 *  reste de l'écran que quand c'est un nombre que le moteur prend. */
function PagesExactes({ planches, onPlanches }: { planches: number; onPlanches: (n: number) => void }) {
  const [saisie, setSaisie] = useState<string | null>(null);
  return (
    <label className="longueur-exact">
      <span>{t("creation.pages.exact")}</span>
      <input
        className="setup-input narrow"
        type="number"
        inputMode="numeric"
        min={PLANCHES_MIN * 2}
        max={PLANCHES_MAX * 2}
        step={2}
        value={saisie ?? String(planches * 2)}
        onChange={(e) => {
          setSaisie(e.target.value);
          const n = pagesSaisies(e.target.value);
          if (n !== null) onPlanches(n);
        }}
        onBlur={() => setSaisie(null)}
      />
    </label>
  );
}

function DetailPrix({
  cle,
  pages,
  bornes,
  petit,
  pays,
  langue,
}: {
  cle: string | null;
  pages: number;
  bornes: { min: number; max: number };
  petit: boolean;
  pays: string;
  langue: Lang;
}) {
  const { etat, reessayer } = usePrix(cle);
  if (cle === null) {
    const court = pages < bornes.min;
    return (
      <p className="longueur-refus" role="status">
        {court
          ? t(petit ? "creation.prix.peu.petit" : "creation.prix.peu", { n: pages, min: bornes.min })
          : t("creation.prix.trop", { n: pages, max: bornes.max })}
      </p>
    );
  }
  if (etat?.erreur) {
    return (
      <p role="status">
        {etat.erreur}{" "}
        <button type="button" className="link" onClick={reessayer}>
          {t("commande.reessayer")}
        </button>
      </p>
    );
  }
  const p = etat?.prix;
  if (!p) return <p role="status">{t("commande.prix.lecture")}</p>;
  const e = (c: number) => prixDeCentimes(c, langue);
  const ttc = p.prix_ttc_centimes;
  return (
    <div role="status">
      {ttc === null ? (
        <>
          <p className="longueur-total">{prixEnClair(p, langue).principal}</p>
          <p>{t("commande.prix.ht.detail")}</p>
        </>
      ) : (
        <dl className="longueur-detail">
          <dt>{t("creation.prix.livre", { n: pages })}</dt>
          <dd>{e(p.livre_ht_centimes)}</dd>
          <dt>{t("creation.prix.port", { pays })}</dt>
          <dd>{e(p.port_ht_centimes)}</dd>
          <dt>{t("creation.prix.tva")}</dt>
          <dd>{e(ttc - p.livre_ht_centimes - p.port_ht_centimes)}</dd>
          <dt className="longueur-total">{t("creation.prix.total")}</dt>
          <dd className="longueur-total">{e(ttc)}</dd>
        </dl>
      )}
      <p className="longueur-note">{t("creation.prix.note")}</p>
    </div>
  );
}
