// Commander depuis l'iPhone (i6) : le pays, la reliure et son prix, le PDF
// préparé, la vérification, l'envoi, puis la page de paiement de Peecho dans
// l'app. La machine (`avancer`) et les règles sont celles de l'ordinateur.
//
// `CommanderIphone` tient l'état ; chaque étape se dessine dans son composant,
// rendu sans navigateur par les tests.

import { type ReactNode, useCallback, useEffect, useReducer, useRef, useState } from "react";
import type { Album } from "./album";
import {
  cancelExport,
  creerIphone,
  creerIphoneReprendre,
  listFormats,
  ouvrirConfidentialite,
  type Preparation,
  preflight,
  preparerIphone,
  preparerIphoneReprendre,
  type PrevolReport,
  relaisPrix,
  verifierDos,
} from "./bridge";
import {
  avancer,
  type CommandeVue,
  type Finition,
  guichetDesPrix,
  livresDuFormat,
  livresPour,
  type LivreOuvert,
  type Mode,
  nomDuPays,
  nomFinition,
  type Parcours,
  paysOuverts,
  paysPropose,
  phraseErreurPrix,
  type Prix,
  prixEnClair,
  part,
} from "./commande";
import {
  phrasePreparation,
  refusIphone,
  relireCommande,
  retenirCommande,
} from "./commande-iphone";
import { CarteCommande, useRelais } from "./CommandeView";
import {
  formatDe as formatDuMoteur,
  groupesDefauts,
  libelleAcquittement,
  pagesDuLivre,
  PROFIL_ENVOI,
} from "./envoi";
import { DefautsIphone, type ExportIphoneProps, Fait, useRetrait } from "./ExportIphone";
import { estAnnule, phraseSurIphone } from "./export-iphone";
import { EtatGestes, type Gestes, QuestionGestes, useGestes, useVentes } from "./GestesCommande";
import { t, useLangue } from "./i18n";
import { Ecran, formatDe, Jauge, Retour, Titre } from "./IphoneView";


/** Hors du composant : refermer l'écran n'oublie pas les prix. */
const guichet = guichetDesPrix((cle) => {
  const [format, finition, pages, pays] = cle.split("|");
  return relaisPrix(format, finition as Finition, Number(pages), pays);
});

export interface PrixVu {
  prix: Prix | null;
  erreur: string | null;
}

/** L'étape où une page rechargée par iOS reprend. */
function depart(dir: string): Parcours {
  const r = relireCommande();
  if (r?.album !== dir) return { etape: "repos" };
  if (r.id) return { etape: "commande", id: r.id };
  if (r.jeton && r.pays && r.finition)
    return { etape: "preparation", pays: r.pays, finition: r.finition };
  return { etape: "repos" };
}

export function CommanderIphone({
  album,
  dir,
  erreur,
  ecrire,
  onAlbum,
  onVoir,
  onRetoucher,
  sansPhoto,
  appliquer,
}: ExportIphoneProps) {
  const langue = useLangue();
  const mode = useVentes();
  const pages = pagesDuLivre(album);
  const { relais, sonde, sonder } = useRelais();
  const [format, setFormat] = useState<string | null>(null);
  const [parcours, envoyer] = useReducer(avancer, dir, depart);
  const [report, setReport] = useState<PrevolReport | null>(null);
  const [preparation, setPreparation] = useState<Preparation | null>(null);
  const [rendu, setRendu] = useState({ fait: 0, total: 0, annule: false });
  const [prix, setPrix] = useState<(PrixVu & { cle: string }) | null>(null);
  const [essai, setEssai] = useState(0);
  const [panne, setPanne] = useState<string | null>(null);
  const [acquitte, setAcquitte] = useState(false);
  const [dos, setDos] = useState("");
  const [refusDos, setRefusDos] = useState<"caracteres" | "longueur" | null>(null);
  const retrait = useRetrait({ album, dir, sansPhoto, appliquer });
  const vivant = useRef(true);
  useEffect(() => {
    vivant.current = true;
    return () => {
      vivant.current = false;
    };
  }, []);

  const surEnvoi = useCallback(
    (id: string, part: boolean) => retenirCommande({ album: dir, id, envoi: part }),
    [dir],
  );
  const g = useGestes(surEnvoi);

  const { w, h } = album.trim_mm;
  useEffect(() => {
    let courant = true;
    listFormats().then(
      (f) => courant && setFormat(formatDuMoteur(f, { w, h }) ?? ""),
      () => courant && setFormat(""),
    );
    return () => {
      courant = false;
    };
  }, [w, h]);
  const livres = livresDuFormat(relais, format ?? "");

  // Le parcours s'ouvre dès que les livres sont connus, sur le dernier choix.
  const auRepos = parcours.etape === "repos";
  useEffect(() => {
    if (!auRepos || livres.length === 0) return;
    const r = relireCommande();
    const garde = r?.album === dir ? r : null;
    const ouverts = paysOuverts(livres, langue);
    const pays = ouverts.find((p) => p.code === garde?.pays)?.code;
    envoyer({ type: "commander", livres, pays: pays ?? paysPropose(ouverts, navigator.language) });
    if (pays && livresPour(livres, pays).some((l) => l.finition === garde?.finition))
      envoyer({ type: "finition", finition: garde!.finition! });
  }, [auRepos, livres.length]);

  const choix = parcours.etape === "repos" || parcours.etape === "commande" ? null : parcours;
  const pays = choix?.pays;
  const finition = choix?.finition;
  useEffect(() => {
    if (parcours.etape === "livraison") retenirCommande({ album: dir, pays, finition });
  }, [dir, parcours.etape, pays, finition]);

  // Le contrôle est celui de la reliure choisie, sur l'album enregistré.
  const enLivraison = parcours.etape === "livraison";
  useEffect(() => {
    if (!enLivraison || !finition) return;
    let courant = true;
    setReport(null);
    void (async () => {
      try {
        if (!(await ecrire())) throw new Error(t("iphone.export.non_enregistre"));
        const r = await preflight(PROFIL_ENVOI, finition);
        if (courant) setReport(r);
      } catch {
        if (courant) setPanne(t("envoi.prevol.echec"));
      }
    })();
    return () => {
      courant = false;
    };
  }, [album, ecrire, enLivraison, finition, essai]);

  const livre = livresPour(livres, pays ?? "").find((l) => l.finition === finition);
  const refus = livre ? refusIphone(livre, pages) : null;
  const cle = livre && !refus && pays ? [format, livre.finition, pages, pays].join("|") : null;
  useEffect(() => {
    if (cle === null) return;
    return guichet.suivre(
      cle,
      (p) => setPrix({ cle, prix: p, erreur: null }),
      (e) => setPrix({ cle, prix: null, erreur: phraseErreurPrix(e) }),
    );
  }, [cle, essai]);
  const cePrix = prix !== null && prix.cle === cle ? prix : null;

  const verifiable = parcours.etape === "verification" && preparation?.dos.porte === true;
  useEffect(() => {
    if (!verifiable) return;
    let courant = true;
    verifierDos(dos).then((r) => courant && setRefusDos(r), () => {});
    return () => {
      courant = false;
    };
  }, [dos, verifiable]);

  // Le moteur oublie une annulation demandée avant que le rendu commence : elle
  // se redemande tant qu'il avance.
  const annulee = useRef(false);
  const progres = useCallback((fait: number, total: number) => {
    if (annulee.current) void cancelExport();
    if (vivant.current) setRendu((r) => ({ ...r, fait, total }));
  }, []);

  /** Vrai quand le livre est prêt à vérifier. */
  const suivre = useCallback(async (attendue: Promise<Preparation | null>): Promise<boolean> => {
    try {
      const p = await attendue;
      if (!vivant.current) return false;
      if (!p) {
        envoyer({ type: "revenir" });
        return false;
      }
      if (!p.rapport.ok) {
        const quoi = p.rapport.defauts.filter((d) => d.bloquant).map((d) => phraseSurIphone(d, album));
        setPanne([t("commande.err.controle"), ...quoi].join(" "));
        envoyer({ type: "revenir" });
        return false;
      }
      setPreparation(p);
      setAcquitte(false);
      setRefusDos(null);
      setDos(p.dos.texte);
      envoyer({ type: "prepare" });
      return true;
    } catch (e) {
      if (!vivant.current) return false;
      if (!estAnnule(e)) setPanne(phrasePreparation(e));
      envoyer({ type: "revenir" });
      return false;
    }
  }, [album]);

  /** De la commande créée jusqu'à sa page de paiement. Ce qui se crée est noté
   *  d'abord : une page rechargée le retrouve au lieu d'en créer une autre. */
  const mener = (
    ou: { pays?: string; finition?: Finition; jeton: string },
    creer: () => Promise<CommandeVue | null>,
  ) =>
    g.tenter(t("commande.creation"), async () => {
      retenirCommande({ album: dir, ...ou, creation: true });
      const c = await creer().catch((e) => {
        retenirCommande({ album: dir, ...ou });
        throw e;
      });
      if (!c) return retenirCommande({ album: dir, ...ou });
      retenirCommande({ album: dir, id: c.id, envoi: true });
      g.ajouter(c);
      envoyer({ type: "creee", id: c.id });
      await g.poursuivre(c.id, c.suite);
    });

  // Une page revenue reprend ce que le moteur faisait sans elle.
  const reprise = useRef(false);
  const jeton = useRef("");
  useEffect(() => {
    if (reprise.current) return;
    reprise.current = true;
    const r = relireCommande();
    if (parcours.etape === "preparation" && r?.jeton) {
      const { pays, finition, jeton: j, creation } = r;
      jeton.current = j;
      void suivre(preparerIphoneReprendre(j, progres)).then((pret) => {
        if (pret && creation) void mener({ pays, finition, jeton: j }, () => creerIphoneReprendre(j));
      });
    }
    if (parcours.etape !== "commande") return;
    const { id } = parcours;
    void g.relire(id).then((liste) => {
      const c = liste.find((x) => x.id === id);
      if (r?.envoi && c?.suite && vivant.current) g.continuer(c);
    });
  });

  const preparer = () => {
    if (!choix) return;
    setPanne(null);
    retrait.oublier();
    annulee.current = false;
    jeton.current = crypto.randomUUID();
    retenirCommande({ album: dir, pays, finition, jeton: jeton.current });
    setRendu({ fait: 0, total: 0, annule: false });
    envoyer({ type: "preparer" });
    void suivre(preparerIphone(jeton.current, album.title, choix.finition, progres));
  };

  const commander = () => {
    if (parcours.etape !== "verification") return;
    const titre = preparation?.dos.porte ? dos : "";
    const { pays, finition } = parcours;
    const j = jeton.current;
    void mener({ pays, finition, jeton: j }, () => creerIphone(j, pays, langue, titre, acquitte));
  };

  const fermer = () => {
    retrait.oublier();
    retenirCommande(null);
    onAlbum();
  };

  if (parcours.etape === "commande") {
    const { id } = parcours;
    return (
      <>
        <CommandeOuverteVue
          commande={g.commandes?.find((c) => c.id === id) ?? null}
          lue={g.commandes !== null}
          g={g}
          onAlbum={fermer}
        />
        <QuestionGestes g={g} />
      </>
    );
  }

  if (parcours.etape === "preparation") {
    return (
      <Ecran
        titre={t("iphone.commande")}
        bas={
          <button
            className="iphone-secondaire"
            disabled={rendu.annule}
            onClick={() => {
              annulee.current = true;
              setRendu((r) => ({ ...r, annule: true }));
              void cancelExport();
            }}
          >
            {rendu.annule ? t("iphone.export.annulation") : t("iphone.annuler")}
          </button>
        }
      >
        <Titre key="preparation">{t("commande.preparation")}</Titre>
        <Jauge
          pct={rendu.total ? (100 * rendu.fait) / rendu.total : 0}
          libelle={t("iphone.export.photos")}
          compte={rendu.total ? t("iphone.compte", { i: rendu.fait, n: rendu.total }) : undefined}
        />
        <p className="iphone-doux">{t("iphone.commande.preparation.note")}</p>
      </Ecran>
    );
  }

  if (parcours.etape === "verification" && preparation) {
    return (
      <VerificationVue
        album={album}
        mode={mode}
        pays={parcours.pays}
        finition={parcours.finition}
        prix={cePrix}
        preparation={preparation}
        dos={dos}
        refusDos={refusDos}
        acquitte={acquitte}
        g={g}
        onDos={setDos}
        onAcquitte={setAcquitte}
        onRetour={() => envoyer({ type: "revenir" })}
        onCommander={commander}
      />
    );
  }

  return (
    <LivraisonVue
      album={album}
      mode={mode}
      erreur={erreur}
      panne={panne}
      etat={
        parcours.etape === "livraison"
          ? { quoi: "choix", livres, pays: parcours.pays, finition: parcours.finition }
          : relais === null || format === null || (relais.etat === "joignable" && livres.length > 0)
            ? { quoi: "lecture" }
            : relais.etat === "joignable"
              ? { quoi: "format" }
              : { quoi: "injoignable", sonde }
      }
      refus={refus}
      report={report}
      prix={cePrix}
      retiree={retrait.planche}
      onAlbum={fermer}
      onSonder={sonder}
      onReessayer={() => {
        if (cePrix?.erreur && cle) guichet.oublier(cle);
        setPrix(null);
        setPanne(null);
        setEssai((n) => n + 1);
      }}
      onPays={(code) => {
        setPanne(null);
        envoyer({ type: "pays", livres, code });
      }}
      onFinition={(f) => {
        setPanne(null);
        envoyer({ type: "finition", finition: f });
      }}
      onVoir={onVoir}
      onRetoucher={(planche, cellule) => {
        // « Remettre » rendrait l'album d'avant la retouche.
        retrait.oublier();
        onRetoucher(planche, cellule);
      }}
      onRetirer={(planche, cellule) => {
        setPanne(null);
        retrait.retirer(planche, cellule);
      }}
      onRemettre={() => {
        setPanne(null);
        retrait.remettre();
      }}
      onPreparer={preparer}
    />
  );
}

/** Une version d'essai le dit à chaque étape où l'on pourrait croire acheter. */
function Essai({ mode }: { mode: Mode | null }) {
  return mode === "sandbox" ? <p className="iphone-encart">{t("iphone.commande.essai")}</p> : null;
}

export type EtatLivraison =
  | { quoi: "lecture" }
  | { quoi: "format" }
  | { quoi: "injoignable"; sonde: boolean }
  | { quoi: "choix"; livres: LivreOuvert[]; pays: string; finition: Finition };

export function LivraisonVue({
  album,
  mode,
  erreur,
  panne,
  etat,
  refus,
  report,
  prix,
  retiree,
  onAlbum,
  onSonder,
  onReessayer,
  onPays,
  onFinition,
  onVoir,
  onRetoucher,
  onRetirer,
  onRemettre,
  onPreparer,
}: {
  album: Album;
  mode: Mode | null;
  erreur: ReactNode;
  panne: string | null;
  etat: EtatLivraison;
  /** Pourquoi la reliure choisie ne prend pas ce nombre de pages. */
  refus: string | null;
  report: PrevolReport | null;
  prix: PrixVu | null;
  retiree: number | null;
  onAlbum: () => void;
  onSonder: () => void;
  onReessayer: () => void;
  onPays: (code: string) => void;
  onFinition: (f: Finition) => void;
  onVoir: (planche: number | null) => void;
  onRetoucher: (planche: number, cellule: number | null) => void;
  onRetirer: (planche: number, cellule: number) => void;
  onRemettre: () => void;
  onPreparer: () => void;
}) {
  const langue = useLangue();
  const choix = etat.quoi === "choix" ? etat : null;
  // Le nombre de pages est déjà dit sous la reliure.
  const defauts = (report?.defauts ?? []).filter((d) => !(refus && d.regle === "pagination"));
  const { refuses, aVoir } = groupesDefauts(defauts);
  const dit = prix?.prix ? prixEnClair(prix.prix, langue) : null;
  return (
    <Ecran
      gauche={<Retour vers={t("iphone.export.album")} onRetour={onAlbum} />}
      titre={t("iphone.commande")}
      bas={
        choix ? (
          <button
            className="iphone-cta"
            disabled={!!refus || !dit || report?.ok !== true}
            onClick={onPreparer}
          >
            {t("commande.preparer")}
          </button>
        ) : etat.quoi === "injoignable" ? (
          <button className="iphone-cta" disabled={etat.sonde} onClick={onSonder}>
            {t("iphone.liste.reessayer")}
          </button>
        ) : undefined
      }
    >
      <Titre key="livraison">{t("commande.titre")}</Titre>
      {erreur}
      <Essai mode={mode} />
      {panne && (
        <div className="iphone-panne" role="alert">
          <p>{panne}</p>
          {choix && !report && (
            <button className="iphone-lien" onClick={onReessayer}>
              {t("iphone.liste.reessayer")}
            </button>
          )}
        </div>
      )}
      {etat.quoi === "lecture" && (
        <p className="iphone-doux" role="status">
          {t("iphone.commande.lecture")}
        </p>
      )}
      {etat.quoi === "format" && <p role="status">{t("iphone.commande.format")}</p>}
      {etat.quoi === "injoignable" && (
        <p className="iphone-panne" role="alert">
          {t("commande.err.reseau")}
        </p>
      )}
      {choix && (
        <>
          <label className="iphone-commande-pays">
            <span>{t("commande.pays")}</span>
            <select value={choix.pays} onChange={(e) => onPays(e.target.value)}>
              {paysOuverts(choix.livres, langue).map((p) => (
                <option key={p.code} value={p.code}>
                  {p.nom}
                </option>
              ))}
            </select>
          </label>

          <h2 className="iphone-section">{t("iphone.commande.livre")}</h2>
          <p className="iphone-commande-livre">
            {t("iphone.commande.livre.dit", { format: formatDe(album), n: pagesDuLivre(album) })}
          </p>
          <p className="iphone-doux" role="status">
            {report
              ? refuses.length === 0
                ? !refus && aVoir.length === 0 && t("iphone.commande.verifie")
                : refuses.length === 1
                  ? t("iphone.commande.ko.un")
                  : t("iphone.commande.ko", { n: refuses.length })
              : !panne && t("envoi.controle")}
          </p>
          <DefautsIphone
            defauts={defauts}
            album={album}
            retiree={retiree}
            onVoir={onVoir}
            onRetoucher={onRetoucher}
            onRetirer={onRetirer}
            onRemettre={onRemettre}
          />

          <h2 className="iphone-section" id="iphone-reliure">
            {t("commande.reliure")}
          </h2>
          <div role="radiogroup" aria-labelledby="iphone-reliure" className="iphone-reliures">
            {livresPour(choix.livres, choix.pays).map((l) => {
              const choisie = l.finition === choix.finition;
              return (
                <label key={l.finition} className="iphone-reliure">
                  <input
                    type="radio"
                    name="iphone-reliure"
                    checked={choisie}
                    onChange={() => onFinition(l.finition)}
                  />
                  <span className="iphone-reliure-nom">{nomFinition(l.finition)}</span>
                </label>
              );
            })}
          </div>
          <div className="iphone-commande-prix" role="status">
            {refus ? (
              <p>{refus}</p>
            ) : dit ? (
              <>
                <p className="iphone-commande-montant">{dit.principal}</p>
                <p className="iphone-note">
                  {dit.detail} {t("commande.prix.exemplaire")}
                </p>
              </>
            ) : prix?.erreur ? (
              <p>{prix.erreur}</p>
            ) : (
              <p className="iphone-doux">{t("commande.prix.lecture")}</p>
            )}
          </div>
          {!refus && prix?.erreur && (
            <button className="iphone-lien" onClick={onReessayer}>
              {t("iphone.liste.reessayer")}
            </button>
          )}
          <p className="iphone-note">{t("commande.vendeur")}</p>
          {/* L'iPhone montre la page dans l'app et journalise lui-même un échec. */}
          <button className="iphone-lien" onClick={() => void ouvrirConfidentialite().catch(() => {})}>
            {t("apropos.confidentialite")}
          </button>
        </>
      )}
    </Ecran>
  );
}

export function VerificationVue({
  album,
  mode,
  pays,
  finition,
  prix,
  preparation,
  dos,
  refusDos,
  acquitte,
  g,
  onDos,
  onAcquitte,
  onRetour,
  onCommander,
}: {
  album: Album;
  mode: Mode | null;
  pays: string;
  finition: Finition;
  prix: PrixVu | null;
  preparation: Preparation;
  dos: string;
  refusDos: "caracteres" | "longueur" | null;
  acquitte: boolean;
  g: Pick<Gestes, "occupe" | "envoi" | "erreur">;
  onDos: (texte: string) => void;
  onAcquitte: (coche: boolean) => void;
  onRetour: () => void;
  onCommander: () => void;
}) {
  const langue = useLangue();
  const { porte, fond, encre } = preparation.dos;
  const pagesSous = preparation.rapport.acquittement ?? [];
  const aCocher = pagesSous.length > 0 && !acquitte;
  const dit = prix?.prix ? prixEnClair(prix.prix, langue) : null;
  return (
    <Ecran
      gauche={g.occupe ? undefined : <Retour vers={t("commande.etape.livraison")} onRetour={onRetour} />}
      titre={t("iphone.commande")}
      bas={
        <>
          <button
            className="iphone-cta"
            disabled={g.occupe !== null || refusDos !== null || aCocher}
            aria-describedby={aCocher ? "commande-requis" : undefined}
            onClick={onCommander}
          >
            {t("commande.envoyer")}
          </button>
          {aCocher && (
            <p id="commande-requis" className="iphone-note">
              {t("envoi.acquittement.requis")}
            </p>
          )}
        </>
      }
    >
      <Titre key="verification">{t("iphone.commande.pret")}</Titre>
      <EtatGestes g={g} />
      <Essai mode={mode} />
      <dl className="iphone-export-faits">
        <Fait nom={t("iphone.commande.livre")}>
          {t("iphone.commande.livre.dit", { format: formatDe(album), n: pagesDuLivre(album) })}
        </Fait>
        <Fait nom={t("commande.reliure")}>{nomFinition(finition)}</Fait>
        <Fait nom={t("commande.pays")}>{nomDuPays(pays, langue)}</Fait>
      </dl>
      {dit && (
        <div className="iphone-commande-prix">
          <p className="iphone-commande-montant">{dit.principal}</p>
          <p className="iphone-note">{dit.detail}</p>
        </div>
      )}
      {porte ? (
        <div className="iphone-commande-dos">
          <label htmlFor="iphone-dos">{t("commande.dos")}</label>
          <input
            id="iphone-dos"
            type="text"
            value={dos}
            aria-invalid={refusDos !== null || undefined}
            aria-describedby={refusDos ? "iphone-dos-refus iphone-dos-note" : "iphone-dos-note"}
            onChange={(e) => onDos(e.target.value)}
          />
          <div
            className="commande-dos-apercu"
            aria-hidden="true"
            style={{ background: fond, color: encre }}
          >
            {dos}
          </div>
          {refusDos && (
            <p id="iphone-dos-refus" className="iphone-panne" role="alert">
              {t(`commande.dos.${refusDos}`)}
            </p>
          )}
          <p id="iphone-dos-note" className="iphone-note">
            {t("commande.dos.note")}
          </p>
        </div>
      ) : (
        <p className="iphone-note">{t("commande.dos.mince")}</p>
      )}
      {pagesSous.length > 0 && (
        <label className="iphone-export-coche">
          <input
            type="checkbox"
            checked={acquitte}
            onChange={(e) => onAcquitte(e.target.checked)}
          />
          <span>{libelleAcquittement(pagesSous)}</span>
        </label>
      )}
      <p>{t("commande.vendeur")}</p>
      <p>
        {t(porte && dos.trim() !== "" ? "commande.donnees.dos" : "commande.donnees")}{" "}
        {t("commande.donnees.depot")}
      </p>
      <p>{t("iphone.commande.page")}</p>
    </Ecran>
  );
}

/** La commande créée : son envoi, puis sa carte et le geste qui la suit. */
export function CommandeOuverteVue({
  commande: c,
  lue,
  g,
  onAlbum,
}: {
  commande: CommandeVue | null;
  /** La liste est revenue du moteur au moins une fois. */
  lue: boolean;
  g: Pick<Gestes, "occupe" | "envoi" | "erreur" | "continuer" | "abandonner" | "retirer">;
  onAlbum: () => void;
}) {
  const retour = <Retour vers={t("iphone.export.album")} onRetour={onAlbum} />;
  if (g.envoi) {
    const { progres } = g.envoi;
    const mo = (o: number) => (o / 1e6).toFixed(1);
    return (
      <Ecran titre={t("iphone.commande")}>
        <Titre key="envoi">{t("iphone.commande.envoi")}</Titre>
        <Jauge
          pct={100 * part(progres)}
          libelle={t("commande.envoi")}
          compte={
            progres.total
              ? t("commande.envoi.mo", { fait: mo(progres.envoyes), total: mo(progres.total) })
              : undefined
          }
        />
        <p className="iphone-doux">{t("iphone.commande.envoi.note")}</p>
      </Ecran>
    );
  }
  return (
    <Ecran gauche={g.occupe ? undefined : retour} titre={t("iphone.commande")}>
      <Titre key="suivi">{t("iphone.commande.suivi")}</Titre>
      <EtatGestes g={g} />
      {c ? (
        <>
          <Essai mode={c.mode} />
          <div className="iphone-commandes">
            <ul>
              <CarteCommande
                c={c}
                occupe={g.occupe !== null}
                onSuite={() => g.continuer(c)}
                onAbandonner={() => g.abandonner(c.id)}
                onRetirer={() => void g.retirer(c.id).then((fait) => fait && onAlbum())}
              />
            </ul>
          </div>
          <p className="iphone-doux">{t("iphone.commande.suivi.note")}</p>
        </>
      ) : (
        lue && !g.occupe && <p>{t("iphone.commande.absente")}</p>
      )}
    </Ecran>
  );
}

