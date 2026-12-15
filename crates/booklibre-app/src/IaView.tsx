// L'onglet IA : ce qu'une IA branchée sur Booklibre peut faire et ne fait pas,
// le texte à copier pour chaque IA, une demande d'exemple, et si l'IA est
// passée dans cette séance. Booklibre n'écrit dans la configuration d'aucune
// autre application : tout se copie, la personne colle.
//
// `IaPage` se rend sans navigateur, tout lui est passé ; `IaView` va chercher
// le chemin du serveur, écoute les gestes et tient le presse-papiers.

import { useEffect, useRef, useState } from "react";
import { CLIENTS_IA, type Plateforme } from "./ia-clients";
import {
  configDe,
  inviteExemple,
  nomDe,
  ouColler,
  plateforme,
  serveurMcp,
  useGesteIa,
  type GesteIa,
  type Serveur,
} from "./ia";
import { t, useLangue } from "./i18n";
import { saveurMas } from "./saveur";

/** L'identifiant du bouton Copier de la demande d'exemple. */
const INVITE = "invite";

export function IaPage({
  titre,
  serveur,
  plateforme: p,
  geste,
  copie,
  onCopier,
}: {
  /** Le titre de l'album ouvert, cité dans la demande d'exemple. */
  titre: string;
  /** `undefined` : recherche en cours ; `null` : serveur introuvable. */
  serveur: Serveur | null | undefined;
  plateforme: Plateforme;
  /** Le dernier geste de l'IA dans cette séance, s'il y en a eu un. */
  geste: GesteIa | null;
  /** Le bouton qui vient de copier, pour dire « Copié ». */
  copie: string | null;
  onCopier: (id: string, texte: string) => void;
}) {
  const invite = inviteExemple(titre);
  const annuler = p === "windows" ? "Ctrl+Z" : "⌘Z";
  const bouton = (id: string, texte: string, aria: string) => (
    <button className="btn-second ia-copier" aria-label={aria} onClick={() => onCopier(id, texte)}>
      {t(copie === id ? "ia.copie" : "ia.copier")}
    </button>
  );
  return (
    <div className="ia">
      <div className="ia-colonne">
        <h2>{t("ia.titre")}</h2>
        <p className="ia-intro">{t("ia.intro")}</p>

        <div className="ia-etat" role="status">
          {geste ? (
            <>
              <span className="tag pret">{t("ia.connectee")}</span>
              {geste.libelle && (
                <span className="ia-dernier">{t("ia.connectee.dernier", { libelle: geste.libelle })}</span>
              )}
            </>
          ) : (
            <span className="ia-attente">{t("ia.attente")}</span>
          )}
        </div>

        <div className="ia-listes">
          <section>
            <h3>{t("ia.peut.titre")}</h3>
            <ul>
              <li>{t("ia.peut.composer")}</li>
              <li>{t("ia.peut.relire")}</li>
              <li>{t("ia.peut.legendes")}</li>
              <li>{t("ia.peut.mise")}</li>
              <li>{t("ia.peut.exporter")}</li>
            </ul>
          </section>
          <section>
            <h3>{t("ia.pas.titre")}</h3>
            <ul>
              <li>{t("ia.pas.commander")}</li>
              <li>{t("ia.pas.apercu")}</li>
            </ul>
            <p className="ia-note">{t("ia.pas.reseau")}</p>
            {saveurMas() && <p className="ia-note ia-mas">{t("ia.mas")}</p>}
          </section>
        </div>
        <p className="ia-ouvert">{t("ia.ouvert", { annuler })}</p>

        <section className="ia-brancher">
          <h3>{t("ia.brancher.titre")}</h3>
          {serveur === undefined ? (
            <p className="ia-note">{t("ia.chargement")}</p>
          ) : serveur === null ? (
            <div className="encart ia-introuvable">
              <p>{t("ia.introuvable")}</p>
              <p>
                {/* Sur Mac hors App Store, la cause attendue est une app
                    transloquée (lancée depuis le disque d'installation ou
                    Téléchargements, #205). Le contrat ne la distingue pas d'un
                    autre échec : la phrase est donc au conditionnel, pour ne
                    pas égarer qui est déjà dans Applications. L'App Store
                    installe dans Applications et ne transloque jamais : le
                    conseil n'y aurait pas de sens (I-s4). */}
                <small>
                  {t(p === "mac" && !saveurMas() ? "ia.introuvable.mac" : "ia.introuvable.detail")}
                </small>
              </p>
            </div>
          ) : (
            <>
              <p className="ia-note">{t("ia.brancher.intro")}</p>
              <p className="ia-note ia-chemin">
                {t("ia.chemin", { chemin: [serveur.commande, ...serveur.args].join(" ") })}
              </p>
              {CLIENTS_IA.map((c) => {
                const config = configDe(c, serveur, p);
                const nom = nomDe(c);
                return (
                  <article key={c.id} className="ia-client">
                    <header>
                      <h4>{nom}</h4>
                      {bouton(c.id, config, t("ia.copier.aria", { nom }))}
                    </header>
                    <p>{ouColler(c, p)}</p>
                    <pre className="ia-code">
                      <code>{config}</code>
                    </pre>
                    {c.aVerifier && <p className="ia-note ia-a-confirmer">{t("ia.aconfirmer")}</p>}
                  </article>
                );
              })}
              <p className="ia-note ia-exclus">{t("ia.exclus")}</p>
            </>
          )}
        </section>

        <section className="ia-invite">
          <header>
            <h3>{t("ia.invite.titre")}</h3>
            {bouton(INVITE, invite, t("ia.invite.aria"))}
          </header>
          <pre className="ia-code ia-code-texte">
            <code>{invite}</code>
          </pre>
        </section>
      </div>
    </div>
  );
}

export function IaView({ titre }: { titre: string }) {
  useLangue();
  const geste = useGesteIa();
  const [serveur, setServeur] = useState<Serveur | null | undefined>(undefined);
  const [copie, setCopie] = useState<string | null>(null);
  const minuterie = useRef<number | undefined>(undefined);

  useEffect(() => {
    let vivant = true;
    void serveurMcp().then((s) => {
      if (vivant) setServeur(s);
    });
    return () => {
      vivant = false;
      window.clearTimeout(minuterie.current);
    };
  }, []);

  const onCopier = (id: string, texte: string) => {
    // Sans presse-papiers (fenêtre non sécurisée), `writeText` lèverait avant
    // le `.catch` : la promesse rejetée garde le chemin d'échec unique.
    const ecrire = navigator.clipboard?.writeText
      ? navigator.clipboard.writeText(texte)
      : Promise.reject(new Error("presse-papiers indisponible"));
    void ecrire
      .then(() => {
        setCopie(id);
        window.clearTimeout(minuterie.current);
        minuterie.current = window.setTimeout(() => setCopie(null), 2000);
      })
      .catch(() => setCopie(null));
  };

  return (
    <IaPage
      titre={titre}
      serveur={serveur}
      plateforme={plateforme()}
      geste={geste}
      copie={copie}
      onCopier={onCopier}
    />
  );
}
