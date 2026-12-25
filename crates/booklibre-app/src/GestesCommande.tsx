// Les gestes d'une commande sur iPhone (i6), les mêmes dans l'écran Commander
// et dans l'onglet Commandes : envoyer, ouvrir la page de paiement, abandonner,
// retirer. Le geste suivant vient du moteur (`Suite`), jamais de l'écran.

import { useCallback, useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import {
  ouvrirPaiement,
  relaisAbandonner,
  relaisEnvoyer,
  relaisLivres,
  relaisMode,
  relaisRelire,
  relaisRetirer,
  surPaiementFerme,
} from "./bridge";
import {
  aRelire,
  type CommandeVue,
  type Mode,
  pageDejaOuverte,
  type Progres,
  relaisDe,
  type Suite,
} from "./commande";
import { RELECTURE_MS } from "./CommandeView";
import { envoyerEnReprenant, phraseErreurIphone } from "./commande-iphone";
import { Dialogue } from "./Dialogue";
import { t } from "./i18n";

/** Cinq secondes au moins entre deux relectures au retour dans l'app. */
const RETOUR_MS = 5_000;

/** Ce que l'app sait des ventes. `reel` : elles sont ouvertes au moment où on
 *  le demande. `sandbox` : une version d'essai, qui le dit à l'écran. */
let ventes: Promise<Mode | null> | null = null;

async function lireVentes(): Promise<Mode | null> {
  const mode = await relaisMode();
  if (mode !== "reel") return mode;
  return relaisDe(await relaisLivres()).etat === "joignable" ? mode : null;
}

/** Commander s'offre-t-il ? `null` tant qu'on ne le sait pas, ou jamais. */
export function useVentes(): Mode | null {
  const [mode, setMode] = useState<Mode | null>(null);
  useEffect(() => {
    let vivant = true;
    ventes ??= lireVentes();
    ventes.then(
      (m) => {
        // Des ventes fermées peuvent ouvrir : seule une réponse sûre se garde.
        if (m === null) ventes = null;
        if (vivant) setMode(m);
      },
      () => (ventes = null),
    );
    return () => {
      vivant = false;
    };
  }, []);
  return mode;
}

export type Gestes = ReturnType<typeof useGestes>;

/** `surEnvoi` : le fichier de cette commande part, ou ne part plus. */
export function useGestes(surEnvoi?: (id: string, part: boolean) => void) {
  const [commandes, setCommandes] = useState<CommandeVue[] | null>(null);
  const [panne, setPanne] = useState(false);
  const [envoi, setEnvoi] = useState<{ id: string; progres: Progres } | null>(null);
  const [occupe, setOccupe] = useState<string | null>(null);
  const [erreur, setErreur] = useState<string | null>(null);
  const [question, setQuestion] = useState<{ quoi: "remplacer" | "abandonner"; id: string } | null>(
    null,
  );
  const noter = useRef(surEnvoi);
  noter.current = surEnvoi;

  const relire = useCallback(async (id?: string): Promise<CommandeVue[]> => {
    try {
      const r = await relaisRelire(id);
      setCommandes(r.commandes);
      setPanne(r.erreur !== null);
      return r.commandes;
    } catch {
      setCommandes((v) => v ?? []);
      setPanne(true);
      return [];
    }
  }, []);

  // Ce qui attend se relit seul, dès qu'on revient dans l'app et dès que la
  // page de paiement se referme.
  const enAttente = aRelire(commandes ?? []).join(",");
  useEffect(() => {
    let vivant = true;
    let derniere = Date.now();
    const tout = () => {
      if (document.hidden) return;
      derniere = Date.now();
      void relire();
    };
    const retour = () => Date.now() - derniere > RETOUR_MS && tout();
    let taire = () => {};
    void surPaiementFerme(tout).then((off) => (vivant ? (taire = off) : off()));
    document.addEventListener("visibilitychange", retour);
    const minuterie = enAttente ? window.setInterval(tout, RELECTURE_MS) : undefined;
    return () => {
      vivant = false;
      taire();
      document.removeEventListener("visibilitychange", retour);
      window.clearInterval(minuterie);
    };
  }, [enAttente, relire]);

  /** Vrai quand le geste a abouti ; sinon `erreur` dit pourquoi. */
  const tenter = useCallback(async (quoi: string, geste: () => Promise<void>): Promise<boolean> => {
    setOccupe(quoi);
    setErreur(null);
    try {
      await geste();
      return true;
    } catch (e) {
      setErreur(phraseErreurIphone(e));
      return false;
    } finally {
      setOccupe(null);
    }
  }, []);

  /** Mène une commande jusqu'à sa page de paiement, d'où qu'elle en soit. */
  const poursuivre = useCallback(
    async (id: string, suite: Suite | null, remplacer = false) => {
      try {
        if (suite === "deposer") {
          noter.current?.(id, true);
          setEnvoi({ id, progres: { envoyes: 0, total: 0 } });
          await envoyerEnReprenant(() => relaisEnvoyer(id, (progres) => setEnvoi({ id, progres })));
        }
        setEnvoi(null);
        noter.current?.(id, false);
        setOccupe(t("commande.payer.encours"));
        await ouvrirPaiement(id, remplacer);
      } catch (e) {
        if (!pageDejaOuverte(e)) throw e;
        setQuestion({ quoi: "remplacer", id });
      } finally {
        setEnvoi(null);
        noter.current?.(id, false);
        await relire(id);
      }
    },
    [relire],
  );

  const continuer = (c: Pick<CommandeVue, "id" | "suite">) =>
    void tenter(t("commande.payer.encours"), () => poursuivre(c.id, c.suite));

  const retirer = (id: string) =>
    tenter(t("commandes.retirer"), async () => setCommandes(await relaisRetirer(id)));

  const confirmer = () => {
    if (!question) return;
    const { quoi, id } = question;
    setQuestion(null);
    if (quoi === "remplacer")
      return void tenter(t("commande.payer.encours"), () => poursuivre(id, "page", true));
    void tenter(t("commande.abandon.encours"), async () => {
      try {
        setCommandes(await relaisAbandonner(id));
      } catch (e) {
        await relire(id);
        throw e;
      }
    });
  };

  return {
    commandes,
    panne,
    envoi,
    occupe,
    erreur,
    question,
    relire,
    tenter,
    poursuivre,
    continuer,
    retirer,
    confirmer,
    ajouter: (c: CommandeVue) => setCommandes((l) => [c, ...(l ?? [])]),
    abandonner: (id: string) => setQuestion({ quoi: "abandonner", id }),
    annuler: () => setQuestion(null),
  };
}

/** Où en est le geste en cours, et ce qui l'a arrêté. */
export function EtatGestes({ g }: { g: Pick<Gestes, "occupe" | "envoi" | "erreur"> }) {
  return (
    <>
      {g.occupe && !g.envoi && (
        <p className="iphone-doux" role="status">
          {g.occupe}
        </p>
      )}
      {g.erreur && (
        <p className="iphone-panne" role="alert">
          {g.erreur}
        </p>
      )}
    </>
  );
}

/** Les deux gestes qui se confirment : ouvrir une seconde page payable, et
 *  abandonner une commande. */
export function QuestionGestes({ g }: { g: Pick<Gestes, "question" | "confirmer" | "annuler"> }) {
  if (!g.question) return null;
  const remplacer = g.question.quoi === "remplacer";
  return createPortal(
    <Dialogue
      titre={t(remplacer ? "commande.remplacer.titre" : "iphone.commande.abandon")}
      className="iphone-suppr-fond"
      panelClassName="iphone-suppr"
      onClose={g.annuler}
    >
      <p>{t(remplacer ? "iphone.commande.remplacer" : "commandes.abandonner.note")}</p>
      <button
        type="button"
        className={remplacer ? "iphone-cta" : "iphone-suppr-oui"}
        onClick={g.confirmer}
      >
        {t(remplacer ? "commande.remplacer.oui" : "commandes.abandonner")}
      </button>
      <button type="button" className="iphone-lien" onClick={g.annuler}>
        {t("iphone.annuler")}
      </button>
    </Dialogue>,
    document.body,
  );
}
