// « Partager un aperçu », dans Envoi (A-s2) : les planches de l'album en
// images, derrière un lien qu'on envoie à ses proches avant de commander.
//
// Le bloc se rend sans navigateur (`apercu-bloc.test.tsx`) : il ne tient aucun
// état, `useApercu` le lui donne. Il ne s'affiche que dans un build qui a une
// adresse d'aperçu compilée, hors version App Store (`apercu_offert`), et dans
// la démo, où le bouton ouvre « disponible dans l'app ».
//
// Avant la première publication il dit ce qui part, où, pour combien de temps
// et ce que supprimer ne défait pas (A23). Une action principale par écran :
// ici, des boutons secondaires, et « Supprimer » discret, derrière une
// confirmation.

import { Dialogue } from "./Dialogue";
import { dateEnClair, cleDeRefus } from "./apercu";
import type { ApercuControle } from "./useApercu";
import { type Cle, t, useLangue } from "./i18n";

export function ApercuBloc({ c }: { c: ApercuControle }) {
  const langue = useLangue();
  const p = c.panneau;
  const occupe = p.genre === "travail";
  return (
    <section className="envoi-apercu" aria-labelledby="apercu-titre">
      <h3 id="apercu-titre">{t("apercu.titre")}</h3>

      {p.genre === "aucun" && (
        <>
          <p className="envoi-apercu-intro">{t("apercu.intro")}</p>
          <ul className="envoi-apercu-promesses">
            <li>{t("apercu.consentement.qui", { n: c.planches })}</li>
            <li>{t("apercu.consentement.ou")}</li>
            <li>{t("apercu.consentement.duree")}</li>
            <li>{t("apercu.consentement.supprimer")}</li>
          </ul>
          {c.avis && (
            <p className="envoi-apercu-avis" role="status">
              {t(c.avis)}
            </p>
          )}
          {c.tropDePlanches && (
            <p id="apercu-trop" className="envoi-apercu-avis" role="status">
              {t("apercu.trop", { max: 120 })}
            </p>
          )}
          <button
            type="button"
            className="btn-second"
            onClick={c.partager}
            disabled={c.tropDePlanches}
            aria-describedby={c.tropDePlanches ? "apercu-trop" : undefined}
          >
            {t("apercu.partager")}
          </button>
        </>
      )}

      {p.genre === "travail" && (
        <div className="envoi-apercu-travail">
          <p role="status">
            {p.quoi === "suppression"
              ? t("apercu.suppression.cours")
              : p.progres
                ? t("apercu.envoi", { fait: p.progres.fait, total: p.progres.total })
                : t("apercu.prepare")}
          </p>
          {p.progres && <progress value={p.progres.fait} max={p.progres.total} aria-label={t("apercu.titre")} />}
          {p.quoi !== "suppression" && (
            <button type="button" className="link" onClick={c.annuler}>
              {t("apercu.annuler")}
            </button>
          )}
        </div>
      )}

      {(p.genre === "gere" || p.genre === "ailleurs") && (
        <>
          <p className="envoi-apercu-intro">{t(p.genre === "gere" ? "apercu.en.ligne" : "apercu.ailleurs")}</p>
          <p className="envoi-apercu-lien">
            <input type="text" readOnly value={p.url} aria-label={t("apercu.lien")} onFocus={(e) => e.currentTarget.select()} />
            <button type="button" className="btn-second" onClick={() => c.copier(p.url)} disabled={occupe}>
              {c.copie ? t("apercu.copie") : t("apercu.copier")}
            </button>
          </p>
          <p className="envoi-apercu-expire">
            {t("apercu.expire", { date: dateEnClair(p.expire_le, langue) })}
            {p.genre === "gere" && p.injoignable && ` ${t("apercu.injoignable")}`}
          </p>
          {p.genre === "gere" && (
            <>
              <div className="envoi-apercu-gestes">
                <button type="button" className="btn-second" onClick={c.metteAJour} disabled={c.tropDePlanches}>
                  {t("apercu.maj")}
                </button>
                <button type="button" className="link" onClick={() => c.onConfirmation(true)}>
                  {t("apercu.supprimer")}
                </button>
              </div>
              <p className="envoi-apercu-note">{t("apercu.jeton.perdu")}</p>
            </>
          )}
        </>
      )}

      {p.genre === "erreur" && (
        <div className="envoi-apercu-erreur">
          <p role="alert">{t(cleDeRefus(p.code) as Cle)}</p>
          <details className="fault-detail">
            <summary>{t("erreur.detail")}</summary>
            <pre>{p.code}</pre>
          </details>
          <div className="envoi-apercu-gestes">
            {p.quoi !== "suppression" && (
              <button type="button" className="btn-second" onClick={p.quoi === "maj" ? c.metteAJour : c.partager}>
                {t("apercu.reessayer")}
              </button>
            )}
            <button type="button" className="link" onClick={c.fermerErreur}>
              {t("apercu.fermer")}
            </button>
          </div>
        </div>
      )}

      {c.confirmation && (
        <Dialogue titre={t("apercu.supprimer.titre")} onClose={() => c.onConfirmation(false)} panelClassName="commande-confirmation">
          <p className="commande-confirmation-phrase">{t("apercu.supprimer.texte")}</p>
          <div className="commande-confirmation-gestes">
            <button type="button" className="btn-second" onClick={c.supprimer}>
              {t("apercu.supprimer.oui")}
            </button>
            <button type="button" className="link" onClick={() => c.onConfirmation(false)}>
              {t("apercu.supprimer.non")}
            </button>
          </div>
        </Dialogue>
      )}
    </section>
  );
}
