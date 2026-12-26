// L'onglet Compte de l'iPhone : ce qui existe aujourd'hui, et rien d'autre.
// La synchronisation n'y est que si ce build a un serveur à qui parler.

import { useEffect, useState, type ReactNode } from "react";
import { LANGUES, setLangue, t, useLangue, type Cle } from "./i18n";
import { Ecran } from "./IphoneView";
import { synchro } from "./synchro";
import { SynchroContenu } from "./SynchroView";

export type PanneauIphone = "stockage" | "signaler" | "apropos";

const LIGNES: { id: PanneauIphone; cle: Cle }[] = [
  { id: "stockage", cle: "iphone.compte.stockage" },
  { id: "signaler", cle: "iphone.compte.signaler" },
  { id: "apropos", cle: "iphone.compte.apropos" },
];

const Chevron = () => (
  <svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
    <path d="m9 6 6 6-6 6" />
  </svg>
);

export function CompteIphone({
  onglets,
  onPanneau,
  onPresentation,
  onOuvrir,
  onRecu,
}: {
  onglets: ReactNode;
  onPanneau: (p: PanneauIphone) => void;
  /** Relire les trois écrans de la première ouverture. */
  onPresentation: () => void;
  onOuvrir: (dossier: string) => void;
  onRecu: () => void;
}) {
  const lang = useLangue();
  const [offerte, setOfferte] = useState(false);
  useEffect(() => {
    void synchro.offerte().then(setOfferte, () => {});
  }, []);
  return (
    <Ecran onglets={onglets}>
      <h1 className="iphone-titre grand">{t("iphone.onglet.compte")}</h1>
      {offerte ? (
        <>
          <h2 className="iphone-section">{t("synchro.titre")}</h2>
          <p>{t("iphone.compte.synchro.prive")}</p>
          <SynchroContenu onOuvrir={onOuvrir} onRecu={onRecu} />
        </>
      ) : (
        <p>{t("iphone.compte.prive")}</p>
      )}
      <h2 className="iphone-section" id="iphone-compte-langue">
        {t("iphone.compte.langue")}
      </h2>
      <div className="iphone-langues" role="radiogroup" aria-labelledby="iphone-compte-langue">
        {LANGUES.map(([id, nom]) => (
          <button
            key={id}
            role="radio"
            aria-checked={lang === id}
            className="iphone-langue"
            lang={id}
            onClick={() => setLangue(id)}
          >
            {nom}
          </button>
        ))}
      </div>
      <ul className="iphone-reglages">
        <li>
          <button className="iphone-relire" onClick={onPresentation}>
            <span>{t("iphone.compte.tuto")}</span>
            <Chevron />
          </button>
        </li>
        {LIGNES.map(({ id, cle }) => (
          <li key={id}>
            <button onClick={() => onPanneau(id)}>
              <span>{t(cle)}</span>
              <Chevron />
            </button>
          </li>
        ))}
      </ul>
    </Ecran>
  );
}
