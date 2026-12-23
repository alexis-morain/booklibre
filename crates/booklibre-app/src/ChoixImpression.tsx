// « Comment l'imprimer ? » (1.1-f).
//
// `ChoixImpression` est la question elle-même, posée sur l'accueil tant
// qu'elle n'a pas de réponse et rangée dans les Préférences ensuite : les
// deux disent la même chose avec les mêmes boutons. Le pays vient de la
// table des tarifs, donc il ne se demande qu'après « Par Booklibre » : rien
// ne part avant (C59). Les noms des pays sont ceux du système
// (`Intl.DisplayNames`), rien de géolocalisé.

import { useEffect, useState } from "react";
import { nomDuPays } from "./commande";
import { t, useLangue } from "./i18n";
import {
  chargerOffre,
  questionAPoser,
  setImpression,
  useImpression,
  useOffre,
  useTarifs,
} from "./impression";
import { saveurMas } from "./saveur";

const AUTRE = "autre";

export function ChoixImpression() {
  const langue = useLangue();
  const choix = useImpression();
  const tarifs = useTarifs();
  const CHOIX: ["moi-meme" | "booklibre", string, string][] = [
    ["moi-meme", t("impression.moi"), t("impression.moi.note")],
    ["booklibre", t("impression.booklibre"), t("impression.booklibre.note")],
  ];
  const pays = tarifs.etat === "lus" ? tarifs.tarifs.pays : [];
  return (
    <div className="impression">
      <div className="prefs-langues" role="radiogroup" aria-label={t("impression.question")}>
        {CHOIX.map(([id, nom, note]) => (
          <button
            key={id}
            role="radio"
            aria-checked={choix?.choix === id}
            className={"prefs-langue" + (choix?.choix === id ? " active" : "")}
            title={note}
            onClick={() => setImpression({ choix: id, pays: id === "booklibre" ? (choix?.pays ?? null) : null })}
          >
            {nom}
          </button>
        ))}
      </div>
      {choix?.choix === "booklibre" && (
        <div className="impression-pays">
          {tarifs.etat === "lecture" && <p className="signaler-note">{t("impression.lecture")}</p>}
          {tarifs.etat === "indisponible" && <p className="signaler-note">{t("impression.indisponible")}</p>}
          {tarifs.etat === "lus" && (
            <label>
              {t("impression.pays")}{" "}
              <select
                value={choix.pays === null ? (pays.length ? "" : AUTRE) : pays.includes(choix.pays) ? choix.pays : AUTRE}
                onChange={(e) => setImpression({ choix: "booklibre", pays: e.target.value === AUTRE ? null : e.target.value })}
              >
                <option value="" disabled>
                  —
                </option>
                {pays.map((p) => (
                  <option key={p} value={p}>
                    {nomDuPays(p, langue)}
                  </option>
                ))}
                <option value={AUTRE}>{t("impression.pays.autre")}</option>
              </select>
            </label>
          )}
          {tarifs.etat === "lus" && choix.pays !== null && !pays.includes(choix.pays) && (
            <p className="signaler-note">{t("impression.pays.pas.livre")}</p>
          )}
        </div>
      )}
    </div>
  );
}

/**
 * La question sur l'accueil : elle paraît quand ce build a des tarifs, hors
 * App Store, et que personne n'a répondu ; une fois ouverte elle reste le
 * temps de choisir le pays. « Moi-même » la referme.
 */
export function QuestionAccueil() {
  const offre = useOffre();
  const choix = useImpression();
  const [ouverte, setOuverte] = useState(false);
  useEffect(() => {
    void chargerOffre();
  }, []);
  useEffect(() => {
    if (questionAPoser(offre, choix, saveurMas())) setOuverte(true);
  }, [offre, choix]);
  if (!ouverte || choix?.choix === "moi-meme") return null;
  return (
    <section className="accueil-impression" aria-labelledby="accueil-impression-titre">
      <h2 className="recents-title" id="accueil-impression-titre">
        {t("impression.question")}
      </h2>
      <ChoixImpression />
      <p className="signaler-note">{t("impression.plus.tard")}</p>
    </section>
  );
}
