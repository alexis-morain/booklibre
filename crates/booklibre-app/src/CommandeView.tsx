// Commander, dans Envoi, sous la porte Booklibre.
//
// Le parcours : un pays, une reliure et son prix ; le PDF, que le moteur
// prépare pour cette reliure ; ce qu'il y a à vérifier avant que rien ne
// parte (les pages sous 250 ppi, le titre du dos, qui vend et qui reçoit
// quoi) ; puis un seul bouton, qui crée la commande, envoie le fichier et
// ouvre la page de paiement de Peecho dans le navigateur du système.
//
// À partir de là, la commande vit dans `commande.json` : son geste suivant
// vient du moteur (`Suite`), le même ici et dans la liste, avant comme après
// une fermeture de l'app. « Payée » ne se dit que quand le relais le dit.
//
// Rien ne s'affiche sans relais compilé. Un relais qui ne répond pas, ou qui
// n'ouvre rien, se dit dans `EnvoiView`, avec le PDF toujours à côté. La
// liste des commandes, elle, se montre dès qu'il y en a une.

import { useCallback, useEffect, useReducer, useRef, useState } from "react";
import { Dialogue } from "./Dialogue";
import type { Album } from "./album";
import { libelleAcquittement, phraseSimple } from "./envoi";
import {
  type Preparation,
  ouvrirPaiement,
  relaisAbandonner,
  relaisAttente,
  relaisCreer,
  relaisEnvoyer,
  relaisLivres,
  relaisPrix,
  relaisRelire,
  relaisRetirer,
  verifierDos,
} from "./bridge";
import {
  type Attente,
  type CommandeVue,
  ETAPES,
  type Finition,
  JALONS,
  type LivreOuvert,
  type Payee,
  type Prix,
  type Progres,
  type Relais,
  type Suite,
  aRelire,
  abandonnable,
  attentePrete,
  avancer,
  avancerAttente,
  bornesInterieures,
  etapeVisible,
  guichetDesPrix,
  jalonsAtteints,
  livresPour,
  motAttente,
  nomDuPays,
  nomFinition,
  pageDejaOuverte,
  part,
  paysEnAttente,
  paysOuverts,
  paysPropose,
  phraseAttente,
  phraseCommande,
  phraseErreur,
  phraseErreurPrix,
  phrasePayee,
  prixEnClair,
  referenceCourte,
  refusDePages,
  relaisDe,
  retirable,
  visibles,
} from "./commande";
import { type Cle, t, useLangue } from "./i18n";

/** Trente secondes entre deux relectures de ce qui attend. */
export const RELECTURE_MS = 30_000;
/** Et cinq au moins entre deux retours sur la fenêtre. */
const RETOUR_MS = 5_000;

const mo = (octets: number) => (octets / 1e6).toFixed(1);

/** Le relais répond-il ? Sans relais compilé, `relaisLivres` rend null sans
 *  un appel ; un échec, lui, est un relais compilé qui ne répond pas, et
 *  l'écran le dit au lieu de se taire. `relais` est null tant que la première
 *  réponse n'est pas venue. */
export function useRelais(): { relais: Relais | null; sonde: boolean; sonder: () => void } {
  const [relais, setRelais] = useState<Relais | null>(null);
  const [sonde, setSonde] = useState(false);
  const vivant = useRef(true);
  const sonder = useCallback(() => {
    setSonde(true);
    relaisLivres().then(
      (l) => {
        if (!vivant.current) return;
        const r = relaisDe(l);
        // La release publique n'en porte aucun : ce n'est pas une panne,
        // mais au harnais comme dans une release de test on doit le voir.
        if (r.etat === "absent") console.info("booklibre : aucun relais compilé, Commander ne s'offre pas");
        setRelais(r);
        setSonde(false);
      },
      () => vivant.current && (setRelais({ etat: "injoignable" }), setSonde(false)),
    );
  }, []);
  useEffect(() => {
    vivant.current = true;
    sonder();
    return () => {
      vivant.current = false;
    };
  }, [sonder]);
  return { relais, sonde, sonder };
}

/** Le prix d'un exemplaire, demandé à chaque choix. */
type EtatPrix = { cle: string; prix: Prix | null; erreur: string | null };

/** Hors du composant : refermer Commander ou Envoi n'oublie pas les prix. */
const guichet = guichetDesPrix((cle) => {
  const [format, finition, pages, pays] = cle.split("|");
  return relaisPrix(format, finition as Finition, Number(pages), pays);
});

export function CommandeView({
  offre,
  album,
  format,
  livres,
  pages,
  controle,
  preparant,
  progres,
  onFinition,
  onPreparer,
}: {
  /** Le parcours s'offre : la porte Booklibre est ouverte, le relais répond
   *  et le format se commande. La liste, elle, se montre toujours. */
  offre: boolean;
  album: Album;
  format: string;
  /** Les livres ouverts dans ce format. */
  livres: LivreOuvert[];
  /** Les pages intérieures de l'album. */
  pages: number;
  /** Le contrôle de cette reliure : vert, rouge, ou en cours (`null`). */
  controle: boolean | null;
  /** Un export tourne : rien ne se prépare en même temps. */
  preparant: boolean;
  /** La préparation, en pages rendues. */
  progres: { done: number; total: number } | null;
  /** La reliure choisie : Envoi refait son contrôle pour elle. */
  onFinition: (f: Finition) => void;
  /** Prépare le PDF de cette reliure ; null s'il n'a pas pu l'être, ce que la
   *  fenêtre dit elle-même. */
  onPreparer: (f: Finition) => Promise<Preparation | null>;
}) {
  const langue = useLangue();
  const [commandes, setCommandes] = useState<CommandeVue[]>([]);
  const [parcours, envoyer] = useReducer(avancer, { etape: "repos" });
  const [preparation, setPreparation] = useState<Preparation | null>(null);
  const [acquitte, setAcquitte] = useState(false);
  const [dos, setDos] = useState("");
  const [refusDos, setRefusDos] = useState<"caracteres" | "longueur" | null>(null);
  const [prix, setPrix] = useState<EtatPrix | null>(null);
  const [essai, setEssai] = useState(0);
  const [occupe, setOccupe] = useState<string | null>(null);
  const [envoi, setEnvoi] = useState<{ id: string; progres: Progres } | null>(null);
  const [erreur, setErreur] = useState<string | null>(null);
  const [remplacer, setRemplacer] = useState<string | null>(null);

  const relire = useCallback(async (id?: string) => {
    const r = await relaisRelire(id);
    setCommandes(r.commandes);
    return r;
  }, []);

  // À l'ouverture d'Envoi : où en sont les commandes.
  useEffect(() => {
    let vivant = true;
    relaisRelire().then(
      (r) => {
        if (!vivant) return;
        setCommandes(r.commandes);
        if (r.erreur) setErreur(phraseErreur(r.erreur));
      },
      () => {},
    );
    return () => {
      vivant = false;
    };
  }, []);

  // Ce qui attend se relit toutes les trente secondes, et dès qu'on revient
  // du navigateur. L'effet tombe avec la dernière commande en attente.
  const enAttente = aRelire(commandes).join(",");
  useEffect(() => {
    if (!enAttente) return;
    let derniere = Date.now();
    const tout = () => {
      derniere = Date.now();
      for (const id of enAttente.split(",")) relire(id).catch(() => {});
    };
    const retour = () => Date.now() - derniere > RETOUR_MS && tout();
    const minuterie = setInterval(tout, RELECTURE_MS);
    window.addEventListener("focus", retour);
    return () => {
      clearInterval(minuterie);
      window.removeEventListener("focus", retour);
    };
  }, [enAttente, relire]);

  // Le fichier préparé est celui de l'album d'alors : une retouche faite
  // depuis cet écran ramène au choix, d'où il se prépare à nouveau.
  const prepareDe = useRef<Album | null>(null);
  useEffect(() => {
    if (parcours.etape === "verification" && prepareDe.current !== album) envoyer({ type: "revenir" });
  }, [album, parcours.etape]);

  const choix = parcours.etape === "repos" || parcours.etape === "commande" ? null : parcours;
  const offerts = choix ? livresPour(livres, choix.pays) : [];
  const livre = choix ? (offerts.find((l) => l.finition === choix.finition) ?? null) : null;
  const refus = livre ? refusDePages(livre, pages) : null;

  const finition = choix?.finition ?? null;
  useEffect(() => {
    if (finition) onFinition(finition);
    // `onFinition` est refaite à chaque rendu d'Envoi : seule la reliure compte.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [finition]);

  const cle = livre && !refus && choix ? [format, livre.finition, pages, choix.pays].join("|") : null;
  useEffect(() => {
    if (cle === null) return;
    return guichet.suivre(
      cle,
      (x) => setPrix({ cle, prix: x, erreur: null }),
      (e) => setPrix({ cle, prix: null, erreur: phraseErreurPrix(e) }),
    );
  }, [cle, essai]);
  const cePrix = prix !== null && prix.cle === cle ? prix : null;
  const dit = cePrix?.prix ? prixEnClair(cePrix.prix, langue) : null;

  // Le titre du dos se juge dans le moteur, qui a la police de Peecho.
  const porteTitre = preparation?.dos?.porte === true;
  useEffect(() => {
    if (parcours.etape !== "verification" || !porteTitre) return;
    let vivant = true;
    verifierDos(dos).then((r) => vivant && setRefusDos(r), () => {});
    return () => {
      vivant = false;
    };
  }, [dos, parcours.etape, porteTitre]);

  const preparer = async () => {
    if (parcours.etape !== "livraison") return;
    setErreur(null);
    envoyer({ type: "preparer" });
    const p = await onPreparer(parcours.finition);
    if (p === null) return envoyer({ type: "revenir" });
    prepareDe.current = album;
    setPreparation(p);
    setAcquitte(false);
    setRefusDos(null);
    setDos(p.dos?.texte ?? "");
    if (p.rapport.ok) return envoyer({ type: "prepare" });
    const quoi = p.rapport.defauts.filter((d) => d.bloquant).map((d) => phraseSimple(d) ?? d.cause);
    setErreur([t("commande.err.controle"), ...quoi].join(" "));
    envoyer({ type: "revenir" });
  };

  const tenter = async (quoi: string, geste: () => Promise<void>) => {
    setOccupe(quoi);
    setErreur(null);
    try {
      await geste();
    } catch (e) {
      setErreur(phraseErreur(e));
    } finally {
      setOccupe(null);
    }
  };

  /** Mène une commande jusqu'à sa page de paiement, d'où qu'elle en soit. */
  const poursuivre = async (id: string, suite: Suite | null, force = false) => {
    try {
      if (suite === "deposer") {
        setEnvoi({ id, progres: { envoyes: 0, total: 0 } });
        await relaisEnvoyer(id, (p) => setEnvoi({ id, progres: p }));
      }
      setEnvoi(null);
      setOccupe(t("commande.payer.encours"));
      await ouvrirPaiement(id, force);
    } catch (e) {
      if (!pageDejaOuverte(e)) throw e;
      setRemplacer(id);
    } finally {
      setEnvoi(null);
      // Payée entre-temps, ou refusée : l'écran ne garde pas un état périmé.
      await relire(id).catch(() => {});
    }
  };

  const continuer = (c: CommandeVue) => void tenter(t("commande.payer.encours"), () => poursuivre(c.id, c.suite));

  const commander = () => {
    if (parcours.etape !== "verification") return;
    const { pays } = parcours;
    void tenter(t("commande.creation"), async () => {
      const c = await relaisCreer(pays, langue, porteTitre ? dos : "", acquitte);
      setCommandes((liste) => [c, ...liste]);
      envoyer({ type: "creee", id: c.id });
      await poursuivre(c.id, c.suite);
    });
  };

  const abandonner = (id: string) =>
    void tenter(t("commande.abandon.encours"), async () => {
      try {
        setCommandes(await relaisAbandonner(id));
      } catch (e) {
        await relire(id).catch(() => {});
        throw e;
      }
    });

  const retirer = (id: string) =>
    void tenter(t("commandes.retirer"), async () => {
      setCommandes(await relaisRetirer(id));
      if (parcours.etape === "commande" && parcours.id === id) envoyer({ type: "fermer" });
    });

  const ouvrir = () => {
    setErreur(null);
    envoyer({ type: "commander", livres, pays: paysPropose(paysOuverts(livres, langue), navigator.language) });
  };

  const enCours = parcours.etape === "commande" ? (commandes.find((c) => c.id === parcours.id) ?? null) : null;
  const etape = etapeVisible(parcours, enCours);
  const montrer = etape !== null && (offre || parcours.etape === "commande");
  const pagesSous = preparation?.rapport.acquittement ?? [];
  const liste = visibles(commandes, montrer ? (enCours?.id ?? null) : null);

  const carte = (c: CommandeVue) => (
    <CarteCommande
      key={c.id}
      c={c}
      envoi={envoi?.id === c.id ? envoi.progres : null}
      occupe={occupe !== null}
      onSuite={() => continuer(c)}
      onAbandonner={() => abandonner(c.id)}
      onRetirer={() => retirer(c.id)}
    />
  );

  return (
    <>
      {offre && !montrer && (
        <div className="commande-ouvrir">
          <button className="envoi-exporter" disabled={preparant} title={t("commande.commander.titre")} onClick={ouvrir}>
            {t("envoi.faire_imprimer")}
          </button>
        </div>
      )}

      {montrer && (
        <section className="commande" aria-label={t("commande.titre")}>
          <h3>{t("commande.titre")}</h3>

          <ol className="etapes" aria-label={t("commande.etapes")}>
            {ETAPES.map((e, k) => {
              const ici = ETAPES.indexOf(etape!);
              const etat = k < ici ? "passee" : k === ici ? "courante" : "avenir";
              const nom = t(`commande.etape.${e}`);
              const contenu = (
                <>
                  <span className="etape-signe" aria-hidden="true">
                    {etat === "passee" ? "✓" : k + 1}
                  </span>
                  <span className="etape-nom">{nom}</span>
                </>
              );
              return (
                <li
                  key={e}
                  className={"etape " + etat}
                  aria-current={etat === "courante" ? "step" : undefined}
                  aria-label={
                    etat === "passee"
                      ? t("commande.etape.faite", { etape: nom })
                      : etat === "courante"
                        ? t("commande.etape.courante", { etape: nom })
                        : nom
                  }
                >
                  {e === "livraison" && parcours.etape === "verification" ? (
                    <button
                      type="button"
                      title={t("commande.etape.revenir")}
                      disabled={occupe !== null}
                      onClick={() => envoyer({ type: "revenir" })}
                    >
                      {contenu}
                    </button>
                  ) : (
                    <span>{contenu}</span>
                  )}
                </li>
              );
            })}
          </ol>

          {parcours.etape === "livraison" && (
            <>
              <div className="commande-grille">
                <label htmlFor="commande-pays">{t("commande.pays")}</label>
                <select
                  id="commande-pays"
                  value={parcours.pays}
                  onChange={(e) => envoyer({ type: "pays", livres, code: e.target.value })}
                >
                  {paysOuverts(livres, langue).map((p) => (
                    <option key={p.code} value={p.code}>
                      {p.nom}
                    </option>
                  ))}
                </select>
              </div>
              <fieldset className="commande-offres">
                <legend>{t("commande.reliure")}</legend>
                {offerts.map((l) => (
                  <label key={l.finition}>
                    <input
                      type="radio"
                      name="commande-finition"
                      checked={l.finition === parcours.finition}
                      onChange={() => envoyer({ type: "finition", finition: l.finition })}
                    />
                    <span className="commande-offre-nom">{nomFinition(l.finition)}</span>
                    <span className="commande-offre-delai">{t("commande.finition.pages", bornesInterieures(l))}</span>
                  </label>
                ))}
              </fieldset>
              {refus ? (
                <p className="commande-format" role="status">
                  {refus}
                </p>
              ) : (
                <div className="commande-prix" role="status">
                  {dit ? (
                    <>
                      <p className="commande-prix-principal">{dit.principal}</p>
                      <p className="envoi-sub">
                        {dit.detail} {t("commande.prix.exemplaire")}
                      </p>
                    </>
                  ) : cePrix?.erreur ? (
                    <p className="commande-erreur">
                      {cePrix.erreur}{" "}
                      <button
                        className="link"
                        onClick={() => {
                          guichet.oublier(cePrix.cle);
                          setPrix(null);
                          setEssai((n) => n + 1);
                        }}
                      >
                        {t("commande.reessayer")}
                      </button>
                    </p>
                  ) : (
                    <p className="envoi-sub">{t("commande.prix.lecture")}</p>
                  )}
                </div>
              )}
              <p className="commande-explique">{t("commande.vendeur")}</p>
              {controle === false && !refus && (
                <p className="commande-format" role="status">
                  {t("commande.controle.bloque")}
                </p>
              )}
              <div className="commande-gestes">
                <button
                  className="envoi-exporter"
                  disabled={!dit || controle !== true || preparant}
                  onClick={() => void preparer()}
                >
                  {t("commande.preparer")}
                </button>
                <button className="link" onClick={() => envoyer({ type: "fermer" })}>
                  {t("commande.fermer")}
                </button>
              </div>
              <ListeAttente ouverts={paysOuverts(livres, langue)} />
            </>
          )}

          {parcours.etape === "preparation" && (
            <div className="commande-envoi" role="status">
              <div className="commande-barre">
                <label htmlFor="commande-barre-preparation">{t("commande.preparation")}</label>
                <progress
                  id="commande-barre-preparation"
                  max={1}
                  value={progres && progres.total > 0 ? Math.min(1, progres.done / progres.total) : undefined}
                />
              </div>
              <p className="commande-explique">{t("commande.preparation.note")}</p>
            </div>
          )}

          {parcours.etape === "verification" && (
            <>
              <p className="commande-resume">
                <span className="commande-resume-coche" aria-hidden="true">
                  ✓
                </span>
                {[
                  nomFinition(parcours.finition),
                  t("envoi.livre.pages", { n: pages }),
                  nomDuPays(parcours.pays, langue),
                  ...(dit ? [dit.principal] : []),
                ].join(" · ")}
              </p>
              {dit && <p className="envoi-sub">{dit.detail}</p>}

              {preparation?.dos && porteTitre ? (
                <div className="commande-dos">
                  <label htmlFor="commande-dos">{t("commande.dos")}</label>
                  <input
                    id="commande-dos"
                    type="text"
                    value={dos}
                    aria-invalid={refusDos !== null || undefined}
                    aria-describedby={refusDos ? "commande-dos-note commande-dos-refus" : "commande-dos-note"}
                    onChange={(e) => setDos(e.target.value)}
                  />
                  <div
                    className="commande-dos-apercu"
                    aria-hidden="true"
                    style={{ background: preparation.dos.fond, color: preparation.dos.encre }}
                  >
                    {dos}
                  </div>
                  {refusDos && (
                    <p id="commande-dos-refus" className="commande-erreur" role="alert">
                      {t(`commande.dos.${refusDos}`)}
                    </p>
                  )}
                  <p id="commande-dos-note" className="envoi-sub">
                    {t("commande.dos.note")}
                  </p>
                </div>
              ) : (
                <p className="commande-format" role="note">
                  {t("commande.dos.mince")}
                </p>
              )}

              {pagesSous.length > 0 && (
                <label className="envoi-acquittement">
                  <input
                    type="checkbox"
                    className="envoi-acquittement-case"
                    checked={acquitte}
                    onChange={(e) => setAcquitte(e.target.checked)}
                  />
                  {libelleAcquittement(pagesSous)}
                </label>
              )}

              <div className="commande-consentement">
                <p>{t("commande.vendeur")}</p>
                <p>
                  {t(porteTitre && dos.trim() !== "" ? "commande.donnees.dos" : "commande.donnees")}{" "}
                  {t("commande.donnees.depot")}
                </p>
                <p>{t("commande.page.langue")}</p>
              </div>
              <div className="commande-gestes">
                <button
                  className="envoi-exporter"
                  disabled={occupe !== null || refusDos !== null || (pagesSous.length > 0 && !acquitte)}
                  title={pagesSous.length > 0 && !acquitte ? t("envoi.acquittement.requis") : undefined}
                  onClick={commander}
                >
                  {t("commande.envoyer")}
                </button>
                <button className="link" disabled={occupe !== null} onClick={() => envoyer({ type: "revenir" })}>
                  {t("commande.retour")}
                </button>
              </div>
            </>
          )}

          {enCours && (
            <>
              <ul className="commande-encours">{carte(enCours)}</ul>
              <div className="commande-gestes">
                <button className="link" disabled={occupe !== null} onClick={() => envoyer({ type: "fermer" })}>
                  {t("commande.fermer")}
                </button>
              </div>
            </>
          )}
        </section>
      )}

      {occupe && envoi === null && (
        <p className="envoi-sub" role="status">
          {occupe}
        </p>
      )}
      {erreur && (
        <p className="commande-erreur" role="alert">
          {erreur}
        </p>
      )}

      {remplacer !== null && (
        <Dialogue
          titre={t("commande.remplacer.titre")}
          onClose={() => setRemplacer(null)}
          panelClassName="commande-confirmation"
        >
          <p className="commande-confirmation-phrase">{t("commande.remplacer.texte")}</p>
          <div className="commande-confirmation-gestes">
            <button
              className="envoi-exporter"
              onClick={() => {
                const id = remplacer;
                setRemplacer(null);
                void tenter(t("commande.payer.encours"), () => poursuivre(id, "page", true));
              }}
            >
              {t("commande.remplacer.oui")}
            </button>
            <button className="link" onClick={() => setRemplacer(null)}>
              {t("commande.retour")}
            </button>
          </div>
        </Dialogue>
      )}

      {liste.length > 0 && (
        <section className="commandes">
          <h3>{t("commandes.titre")}</h3>
          <ul>{liste.map(carte)}</ul>
        </section>
      )}
    </>
  );
}

/** Une date de création, `AAAA-MM-JJ`, dite dans la langue de l'écran. */
export function dateDite(iso: string, langue: string): string | null {
  if (!/^\d{4}-\d{2}-\d{2}/.test(iso)) return null;
  return new Intl.DateTimeFormat(langue === "fr" ? "fr-FR" : "en-GB", {
    day: "numeric",
    month: "long",
    year: "numeric",
    timeZone: "UTC",
  }).format(new Date(`${iso.slice(0, 10)}T12:00:00Z`));
}

const GESTES: Partial<Record<Suite, Cle>> = {
  deposer: "commandes.deposer",
  page: "commandes.page",
  rouvrir: "commandes.rouvrir",
};

/** Une commande, en carte : sa référence, sa date, « test » en sandbox, ce
 *  qu'elle est ; puis sa phrase et son geste tant que rien n'est payé, et une
 *  frise par paiement ensuite (la page laisse choisir la quantité, et une
 *  page restée ouverte peut être payée deux fois). Sans gestes, elle se lit
 *  seulement : c'est la carte de l'iPhone, d'où l'on ne commande pas encore. */
export function CarteCommande({
  c,
  envoi = null,
  occupe = false,
  onSuite,
  onAbandonner,
  onRetirer,
}: {
  c: CommandeVue;
  /** Son fichier part en ce moment. */
  envoi?: Progres | null;
  occupe?: boolean;
  onSuite?: () => void;
  onAbandonner?: () => void;
  onRetirer?: () => void;
}) {
  const langue = useLangue();
  const date = dateDite(c.date, langue);
  const geste = onSuite && c.suite ? GESTES[c.suite] : undefined;
  return (
    <li className="commande-carte">
      <div className="commande-carte-tete">
        <span className="commandes-ref" title={c.id}>
          {referenceCourte(c.id)}
        </span>
        {date && <span className="commande-carte-date">{date}</span>}
        {c.mode === "sandbox" && <span className="commande-badge">{t("commande.badge.test")}</span>}
      </div>
      <p className="commandes-note">
        {[nomFinition(c.finition), t("envoi.livre.pages", { n: c.pages }), nomDuPays(c.pays, langue)].join(" · ")}
      </p>
      {envoi ? (
        <div className="commande-barre">
          <label htmlFor={`commande-barre-${c.id}`}>{t("commande.envoi")}</label>
          <progress id={`commande-barre-${c.id}`} max={1} value={envoi.total > 0 ? part(envoi) : undefined} />
          {envoi.total > 0 && (
            <span className="commande-barre-mo">
              {t("commande.envoi.mo", { fait: mo(envoi.envoyes), total: mo(envoi.total) })}
            </span>
          )}
        </div>
      ) : (
        <>
          {c.commandes.map((p, k) => (
            <SuiviPayee key={k} p={p} />
          ))}
          {(c.commandes.length === 0 || c.payable !== null) && (
            <p className="commandes-etat" role="status">
              {phraseCommande(c, langue)}
            </p>
          )}
          {(geste || (onAbandonner && abandonnable(c)) || (onRetirer && retirable(c))) && (
            <span className="commandes-gestes">
              {geste && (
                <button className="link" disabled={occupe} onClick={onSuite}>
                  {t(geste)}
                </button>
              )}
              {onAbandonner && abandonnable(c) && (
                <button className="link" disabled={occupe} title={t("commandes.abandonner.note")} onClick={onAbandonner}>
                  {t("commandes.abandonner")}
                </button>
              )}
              {onRetirer && retirable(c) && (
                <button className="link" disabled={occupe} onClick={onRetirer}>
                  {t("commandes.retirer")}
                </button>
              )}
            </span>
          )}
        </>
      )}
    </li>
  );
}

function SuiviPayee({ p }: { p: Payee }) {
  const n = jalonsAtteints(p);
  return (
    <>
      {n > 0 && (
        <ol className="jalons" aria-label={t("commande.jalons")}>
          {JALONS.map((j, k) => (
            <li
              key={j}
              className={"jalon" + (k < n ? " atteint" : "") + (k === n - 1 ? " dernier" : "")}
              aria-current={k === n - 1 ? "step" : undefined}
            >
              <span className="jalon-point" aria-hidden="true">
                {k < n ? "✓" : ""}
              </span>
              <span className="jalon-nom">{t(`commande.jalon.${j}`)}</span>
            </li>
          ))}
        </ol>
      )}
      <p className="commandes-etat" role="status">
        {phrasePayee(p)}
      </p>
    </>
  );
}

/** Ce qui se passe, en faits que le relais et Peecho tiennent : qui vend, qui
 *  encaisse, ce qui part et quand, à qui écrire. Aucun délai ni transporteur,
 *  que personne ne promet. Et aucun lien vers Signaler (A4, décision 10) : il
 *  crée une issue GitHub publique, et quelqu'un y citerait sa commande. */
export function Rassurance() {
  return (
    <aside className="rassurance" aria-label={t("commande.rassure.titre")}>
      <h3>{t("commande.rassure.titre")}</h3>
      <ul>
        <li>{t("commande.vendeur")}</li>
        <li>{t("commande.rassure.paiement")}</li>
        <li>{t("commande.donnees")}</li>
        <li>{t("commande.rassure.contact")}</li>
      </ul>
    </aside>
  );
}

/** « Votre pays n'est pas dans la liste ? » : une adresse et un pays que le
 *  relais n'ouvre pas encore, pour qu'on écrive une fois quand la livraison
 *  y ouvre. Discrète sous le choix du pays, elle s'ouvre en trois champs ;
 *  la logique est `commande.ts::avancerAttente`. */
function ListeAttente({ ouverts }: { ouverts: { code: string }[] }) {
  const langue = useLangue();
  const [a, envoyer] = useReducer(avancerAttente, { etat: "ferme" } as Attente);
  const vivant = useRef(true);
  useEffect(() => {
    vivant.current = true;
    return () => {
      vivant.current = false;
    };
  }, []);
  const pays = paysEnAttente(ouverts, langue);

  const envoi = () => {
    if (!attentePrete(a) || a.etat !== "saisie") return;
    const { pays: code, email } = a;
    envoyer({ type: "envoyer" });
    relaisAttente(email.trim(), code, langue).then(
      () => vivant.current && envoyer({ type: "reussi" }),
      (e) => vivant.current && envoyer({ type: "echec", mot: motAttente(e) }),
    );
  };

  if (a.etat === "ferme") {
    return (
      <p className="attente-invite">
        <button type="button" className="link" onClick={() => envoyer({ type: "ouvrir" })}>
          {t("attente.invite")}
        </button>
      </p>
    );
  }
  if (a.etat === "fait") {
    return (
      <p className="attente-fait" role="status">
        {t("attente.fait")}
      </p>
    );
  }
  const occupe = a.etat === "envoi";
  return (
    <form
      className="attente"
      aria-label={t("attente.groupe")}
      onSubmit={(e) => {
        e.preventDefault();
        envoi();
      }}
    >
      <div className="attente-champs">
        <label htmlFor="attente-pays" className="attente-etiquette">
          {t("attente.pays")}
        </label>
        <select
          id="attente-pays"
          value={a.pays}
          disabled={occupe}
          onChange={(e) => envoyer({ type: "pays", code: e.target.value })}
        >
          <option value="">{t("attente.pays.choisir")}</option>
          {pays.map((p) => (
            <option key={p.code} value={p.code}>
              {p.nom}
            </option>
          ))}
        </select>
        <label htmlFor="attente-email" className="attente-etiquette">
          {t("attente.email")}
        </label>
        <input
          id="attente-email"
          type="email"
          autoComplete="email"
          value={a.email}
          disabled={occupe}
          aria-invalid={a.etat === "saisie" && a.refus === "email" ? true : undefined}
          onChange={(e) => envoyer({ type: "email", email: e.target.value })}
        />
        <button type="submit" className="envoi-exporter" disabled={occupe || !attentePrete(a)}>
          {occupe ? t("attente.envoi") : t("attente.envoyer")}
        </button>
      </div>
      {a.etat === "saisie" && a.refus && (
        <p className="attente-refus" role="alert">
          {phraseAttente(a.refus)}
        </p>
      )}
      <p className="envoi-sub">{t("attente.usage")}</p>
    </form>
  );
}
