// L'onglet IA : ce qu'une IA branchée sur Booklibre peut faire et ne fait pas,
// et trois étapes pour la brancher : choisir son IA, lui coller un texte qui
// lui fait faire le réglage, lui demander quelque chose. Le réglage à la main
// reste, replié. Booklibre n'écrit dans la configuration d'aucune autre
// application : tout se copie, la personne colle, son IA écrit.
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
  texteInstallation,
  useGesteIa,
  type GesteIa,
  type Serveur,
} from "./ia";
import { t, useLangue } from "./i18n";
import { saveurMas } from "./saveur";

/** Les trois boutons Copier : le texte pour l'IA, le réglage seul, la demande. */
const TEXTE = "texte";
const CONFIG = "config";
const INVITE = "invite";

export function IaPage({
  titre,
  serveur,
  plateforme: p,
  geste,
  choix,
  copie,
  echec = null,
  onChoisir,
  onCopier,
}: {
  /** Le titre de l'album ouvert, cité dans la demande d'exemple. */
  titre: string;
  /** `undefined` : recherche en cours ; `null` : serveur introuvable. */
  serveur: Serveur | null | undefined;
  plateforme: Plateforme;
  /** Le dernier geste de l'IA dans cette séance, s'il y en a eu un. */
  geste: GesteIa | null;
  /** L'IA choisie : on ne montre que son réglage. */
  choix: string;
  /** Le bouton qui vient de copier, pour dire « Copié ». */
  copie: string | null;
  /** Le bouton dont le presse-papiers n'a pas voulu : on le dit à côté. */
  echec?: string | null;
  onChoisir: (id: string) => void;
  onCopier: (id: string, texte: string) => void;
}) {
  const invite = inviteExemple(titre);
  const annuler = p === "windows" ? "Ctrl+Z" : "⌘Z";
  const client = CLIENTS_IA.find((c) => c.id === choix) ?? CLIENTS_IA[0];
  const nom = nomDe(client);
  const bouton = (id: string, texte: string, aria: string, libelle: "ia.copier" | "ia.copier.texte") => (
    <>
      <button className="btn-second ia-copier" aria-label={aria} onClick={() => onCopier(id, texte)}>
        {t(copie === id ? "ia.copie" : libelle)}
      </button>
      {echec === id && (
        <p className="ia-echec" role="alert">
          {t("ia.copie.echec")}
        </p>
      )}
    </>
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

        {serveur === undefined ? (
          <p className="ia-note ia-etape">{t("ia.chargement")}</p>
        ) : serveur === null ? (
          <div className="encart ia-introuvable ia-etape">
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
            <fieldset className="ia-etape ia-choix">
              <legend>{t("ia.choisir")}</legend>
              <div className="ia-grille">
                {CLIENTS_IA.map((c) => (
                  <label key={c.id} className="ia-carte">
                    <input
                      type="radio"
                      name="ia-client"
                      value={c.id}
                      checked={c.id === client.id}
                      onChange={() => onChoisir(c.id)}
                    />
                    {/* Le nom est écrit à côté : le logo n'a rien à dire de plus. */}
                    <img src={c.logo} alt="" width={22} height={22} />
                    <span>{nomDe(c)}</span>
                  </label>
                ))}
              </div>
              <p className="ia-note ia-exclus">{t("ia.exclus")}</p>
            </fieldset>

            <section className="ia-etape">
              <header>
                <h3>{client.id === "autre" ? t("ia.coller.autre") : t("ia.coller", { nom })}</h3>
                {bouton(
                  TEXTE,
                  texteInstallation(client, serveur, p),
                  t("ia.copier.texte.aria", { nom }),
                  "ia.copier.texte",
                )}
              </header>
              <p className="ia-note">
                {client.guideSeulement ? t("ia.coller.guide", { nom }) : t("ia.coller.detail")}
              </p>
              <pre className="ia-code ia-code-texte">{texteInstallation(client, serveur, p)}</pre>
              {client.aVerifier && <p className="ia-note ia-a-confirmer">{t("ia.aconfirmer")}</p>}

              <details className="ia-main">
                <summary>{t("ia.main")}</summary>
                <p>{ouColler(client, p)}</p>
                {client.forme.genre !== "commande" && <p>{t("ia.main.garder")}</p>}
                <pre className="ia-code">
                  <code>{configDe(client, serveur, p)}</code>
                </pre>
                {bouton(CONFIG, configDe(client, serveur, p), t("ia.copier.aria", { nom }), "ia.copier")}
                <p className="ia-note ia-chemin">
                  {t("ia.chemin", { chemin: [serveur.commande, ...serveur.args].join(" ") })}
                </p>
              </details>
            </section>
          </>
        )}

        {/* Sans serveur, il n'y a rien à demander : l'étape 3 attend les deux autres. */}
        {serveur && (
          <section className="ia-etape">
            <header>
              <h3>{t("ia.invite.titre")}</h3>
              {bouton(INVITE, invite, t("ia.invite.aria"), "ia.copier")}
            </header>
            <pre className="ia-code ia-code-texte">{invite}</pre>
            <p className="ia-ouvert">{t("ia.ouvert", { annuler })}</p>
          </section>
        )}

        {/* Le bouton garde son nom accessible quand il dit « Copié » : c'est
            cette ligne qui l'annonce. */}
        <p className="sr-seul" aria-live="polite">
          {copie ? t("ia.copie.annonce") : ""}
        </p>

        <div className="ia-listes ia-etape">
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
      </div>
    </div>
  );
}

export function IaView({ titre }: { titre: string }) {
  useLangue();
  const geste = useGesteIa();
  const [serveur, setServeur] = useState<Serveur | null | undefined>(undefined);
  const [copie, setCopie] = useState<string | null>(null);
  const [echec, setEchec] = useState<string | null>(null);
  const [choix, setChoix] = useState(CLIENTS_IA[0].id);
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
        setEchec(null);
        window.clearTimeout(minuterie.current);
        minuterie.current = window.setTimeout(() => setCopie(null), 2000);
      })
      .catch(() => {
        setCopie(null);
        setEchec(id);
      });
  };

  return (
    <IaPage
      titre={titre}
      serveur={serveur}
      plateforme={plateforme()}
      geste={geste}
      choix={choix}
      copie={copie}
      echec={echec}
      onChoisir={(id) => {
        setChoix(id);
        setCopie(null);
        setEchec(null);
      }}
      onCopier={onCopier}
    />
  );
}
