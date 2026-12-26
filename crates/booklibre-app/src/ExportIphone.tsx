// Exporter le PDF depuis l'iPhone (i5) : le contrôle, le rendu, le partage.
//
// `ExportIphone` tient l'état ; `ExportIphoneVue` le dessine et se rend sans
// navigateur. iOS recharge parfois la page pendant que le rendu continue : le
// jeton du rendu est retenu, et la page revenue l'attend au lieu d'en lancer
// un second.

import { type ReactNode, useCallback, useEffect, useRef, useState } from "react";
import { type Album } from "./album";
import {
  cancelExport,
  type Defaut,
  type Exporte,
  exporterIphone,
  exporterIphoneReprendre,
  partagerExport,
  preflight,
  type PrevolReport,
} from "./bridge";
import {
  actionsDefaut,
  boutonEnvoi,
  formatEnCm,
  groupesDefauts,
  libelleAcquittement,
  pagesDuLivre,
  ppiDe,
  PROFIL_LIBRE,
  verdictPret,
} from "./envoi";
import {
  aRetoucher,
  estAnnule,
  phraseSurIphone,
  relireExport,
  retenirExport,
  type Retiree,
  retraitAuRetour,
  suiteDuRetrait,
} from "./export-iphone";
import { formatOctets } from "./fiche";
import { t } from "./i18n";
import { Ecran, formatDe, Jauge, Retour, Titre } from "./IphoneView";
import { LazyThumb } from "./TriView";

export type EtapeExport =
  | { etape: "controle" }
  | { etape: "rendu"; fait: number; total: number; annule?: boolean }
  | { etape: "pret"; exporte: Exporte; partage: boolean };

export interface ExportIphoneProps {
  album: Album;
  /** Le dossier de l'album : un export retenu ne vaut que pour lui. */
  dir: string;
  /** L'erreur de l'app, au-dessus de tout. */
  erreur: ReactNode;
  /** Écrit l'album : le contrôle et le rendu lisent le disque. */
  ecrire: () => Promise<boolean>;
  onAlbum: () => void;
  /** Ouvre la planche (à partir de 1) en feuilletage, ou la couverture. */
  onVoir: (planche: number | null) => void;
  /** Ouvre la retouche sur la planche (à partir de 1) et sa case ; « OK » ramène ici. */
  onRetoucher: (planche: number, cellule: number | null) => void;
  /** L'album sans la photo de cette case, sans l'appliquer. */
  sansPhoto: (planche: number, cellule: number) => Album;
  /** Pose l'album ; le contrôle qui suit l'enregistre et dit un échec. */
  appliquer: (suivant: Album) => void;
}

/** La dernière photo retirée ici. « Voir » démonte l'écran : sans cette mémoire,
 *  « Remettre » aurait disparu au retour du feuilletage. */
let derniereRetiree: Retiree | null = null;

/** Retirer une photo que le contrôle signale, et la remettre. */
export function useRetrait({
  album,
  dir,
  sansPhoto,
  appliquer,
}: Pick<ExportIphoneProps, "album" | "dir" | "sansPhoto" | "appliquer">) {
  const [notee, poser] = useState(() =>
    derniereRetiree?.dir === dir ? retraitAuRetour(derniereRetiree, album) : null,
  );
  const noter = (r: Retiree | null) => {
    derniereRetiree = r;
    poser(r);
  };
  const retiree = suiteDuRetrait(notee, album);
  useEffect(() => {
    if (retiree !== notee) noter(retiree);
  });
  return {
    /** La planche dont une photo vient d'être retirée. */
    planche: retiree?.planche ?? null,
    retirer: (planche: number, cellule: number) => {
      noter({ dir, avant: album, apres: null, planche });
      appliquer(sansPhoto(planche, cellule));
    },
    remettre: () => {
      if (retiree) appliquer(retiree.avant);
      noter(null);
    },
    oublier: () => noter(null),
  };
}

export function ExportIphone({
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
  const [etape, setEtape] = useState<EtapeExport>(() =>
    relireExport()?.jeton ? { etape: "rendu", fait: 0, total: 0 } : { etape: "controle" },
  );
  const [report, setReport] = useState<PrevolReport | null>(null);
  const [panne, setPanne] = useState<{ titre: string; detail: string } | null>(null);
  const [coche, setCoche] = useState(false);
  const retrait = useRetrait({ album, dir, sansPhoto, appliquer });
  const jeton = useRef<string | null>(null);
  const vivant = useRef(true);
  useEffect(() => {
    vivant.current = true;
    return () => {
      vivant.current = false;
    };
  }, []);

  const [essai, setEssai] = useState(0);
  useEffect(() => {
    let courant = true;
    setReport(null);
    setCoche(false);
    void (async () => {
      try {
        // Un échec d'écriture jugerait l'album d'avant.
        if (!(await ecrire())) throw new Error(t("iphone.export.non_enregistre"));
        const r = await preflight(PROFIL_LIBRE);
        if (!courant) return;
        setReport(r);
        // Seul l'échec d'un contrôle s'efface : un rendu raté reste à lire.
        setPanne((p) => (p?.titre === t("envoi.prevol.echec") ? null : p));
      } catch (e) {
        if (courant) setPanne({ titre: t("envoi.prevol.echec"), detail: String(e) });
      }
    })();
    return () => {
      courant = false;
    };
  }, [album, ecrire, essai]);

  const progres = useCallback((fait: number, total: number) => {
    if (vivant.current)
      setEtape((e) => (e.etape === "rendu" ? { ...e, fait, total } : e));
  }, []);

  const partager = useCallback(async () => {
    if (!jeton.current) return;
    try {
      const donne = await partagerExport(jeton.current);
      if (donne && vivant.current)
        setEtape((e) => (e.etape === "pret" ? { ...e, partage: true } : e));
    } catch (e) {
      if (vivant.current) setPanne({ titre: t("iphone.export.partage.echec"), detail: String(e) });
    }
  }, []);

  const suivre = useCallback(
    async (rendu: Promise<Exporte | null>, ouvrir: boolean) => {
      try {
        const exporte = await rendu;
        if (!vivant.current) return;
        if (!exporte) {
          // L'app elle-même a été fermée : il n'y a plus de rendu à attendre.
          retenirExport({ album: dir, jeton: null });
          setEtape({ etape: "controle" });
          return;
        }
        setEtape({ etape: "pret", exporte, partage: false });
        if (ouvrir) void partager();
      } catch (e) {
        if (!vivant.current) return;
        retenirExport({ album: dir, jeton: null });
        setEtape({ etape: "controle" });
        if (!estAnnule(e)) setPanne({ titre: t("erreur.export"), detail: String(e) });
      }
    },
    [dir, partager],
  );

  const reprise = useRef(false);
  useEffect(() => {
    if (reprise.current) return;
    reprise.current = true;
    const retenu = relireExport();
    if (retenu?.album === dir && retenu.jeton) {
      jeton.current = retenu.jeton;
      void suivre(exporterIphoneReprendre(retenu.jeton, progres), false);
    } else {
      retenirExport({ album: dir, jeton: null });
      setEtape({ etape: "controle" });
    }
  }, [dir, progres, suivre]);

  const exporter = () => {
    setPanne(null);
    retrait.oublier();
    jeton.current = crypto.randomUUID();
    retenirExport({ album: dir, jeton: jeton.current });
    setEtape({ etape: "rendu", fait: 0, total: 0 });
    void suivre(exporterIphone(jeton.current, album.title, progres), true);
  };

  return (
    <ExportIphoneVue
      album={album}
      etape={etape}
      report={report}
      panne={panne}
      erreur={erreur}
      coche={coche}
      retiree={retrait.planche}
      onCoche={setCoche}
      onAlbum={() => {
        retrait.oublier();
        onAlbum();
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
      onReessayer={() => {
        setPanne(null);
        setEssai((n) => n + 1);
      }}
      onExporter={exporter}
      onAnnuler={() => {
        setEtape((e) => (e.etape === "rendu" ? { ...e, annule: true } : e));
        void cancelExport();
      }}
      onPartager={() => {
        setPanne(null);
        void partager();
      }}
    />
  );
}

export function ExportIphoneVue({
  album,
  etape,
  report,
  panne,
  erreur,
  coche,
  retiree,
  onCoche,
  onAlbum,
  onVoir,
  onRetoucher,
  onRetirer,
  onRemettre,
  onReessayer,
  onExporter,
  onAnnuler,
  onPartager,
}: {
  album: Album;
  etape: EtapeExport;
  report: PrevolReport | null;
  panne: { titre: string; detail: string } | null;
  erreur: ReactNode;
  coche: boolean;
  /** La planche dont une photo vient d'être retirée. */
  retiree: number | null;
  onCoche: (c: boolean) => void;
  onAlbum: () => void;
  onVoir: (planche: number | null) => void;
  onRetoucher: (planche: number, cellule: number | null) => void;
  onRetirer: (planche: number, cellule: number) => void;
  onRemettre: () => void;
  onReessayer: () => void;
  onExporter: () => void;
  onAnnuler: () => void;
  onPartager: () => void;
}) {
  const alerte = panne && (
    <div className="iphone-panne" role="alert">
      <p>{panne.titre}</p>
      <details>
        <summary>{t("erreur.detail")}</summary>
        <p className="iphone-export-detail">{panne.detail}</p>
      </details>
    </div>
  );

  if (etape.etape === "rendu") {
    const { fait, total, annule } = etape;
    return (
      <Ecran
        titre={t("iphone.export")}
        bas={
          <button className="iphone-secondaire" onClick={onAnnuler} disabled={annule}>
            {annule ? t("iphone.export.annulation") : t("iphone.annuler")}
          </button>
        }
      >
        <Titre key="rendu">{t("iphone.export.rendu")}</Titre>
        <Jauge
          pct={total ? (100 * fait) / total : 0}
          libelle={t("iphone.export.photos")}
          compte={total ? t("iphone.compte", { i: fait, n: total }) : undefined}
        />
        <p className="iphone-doux">{t("iphone.export.rendu.note")}</p>
      </Ecran>
    );
  }

  if (etape.etape === "pret") {
    const { exporte, partage } = etape;
    return (
      <Ecran
        gauche={<Retour vers={t("iphone.export.album")} onRetour={onAlbum} />}
        titre={t("iphone.export")}
        bas={
          <button className="iphone-cta" onClick={onPartager}>
            {t("iphone.export.partager")}
          </button>
        }
      >
        <Titre key="pret">{t("iphone.export.pret")}</Titre>
        {alerte}
        <dl className="iphone-export-faits">
          <Fait nom={t("iphone.export.fichier")}>{exporte.nom}</Fait>
          <Fait nom={t("iphone.export.poids")}>{formatOctets(exporte.octets)}</Fait>
          <Fait nom={t("iphone.export.duree")}>
            {t("iphone.export.secondes", { n: Math.max(1, exporte.secondes) })}
          </Fait>
        </dl>
        <p className="iphone-doux" role="status">
          {partage ? t("iphone.export.partage") : t("iphone.export.ou")}
        </p>
      </Ecran>
    );
  }

  const { refuses, aVoir } = groupesDefauts(report?.defauts ?? []);
  const pages = report?.acquittement ?? [];
  const bouton = boutonEnvoi(report?.ok === true, pages);
  const aCocher = bouton.confirmer && !coche;
  const titre = !report
    ? panne
      ? t("iphone.export.arrete")
      : t("envoi.controle")
    : refuses.length > 0
      ? refuses.length === 1
        ? t("iphone.export.ko.un")
        : t("iphone.export.ko", { n: refuses.length })
      : verdictPret(aVoir.length);
  return (
    <Ecran
      gauche={<Retour vers={t("iphone.export.album")} onRetour={onAlbum} />}
      titre={t("iphone.export")}
      bas={
        !report && panne ? (
          <button className="iphone-cta" onClick={onReessayer}>
            {t("iphone.liste.reessayer")}
          </button>
        ) : (
          <>
            <button
              className="iphone-cta"
              onClick={onExporter}
              disabled={!bouton.actif || aCocher}
              aria-describedby={bouton.actif && aCocher ? "export-requis" : undefined}
            >
              {t("iphone.export.bouton")}
            </button>
            {bouton.actif && aCocher && (
              <p id="export-requis" className="iphone-note">
                {t("envoi.acquittement.requis")}
              </p>
            )}
          </>
        )
      }
    >
      <Titre key="controle">{titre}</Titre>
      {erreur}
      {alerte}
      <DefautsIphone
        defauts={report?.defauts ?? []}
        album={album}
        retiree={retiree}
        onVoir={onVoir}
        onRetoucher={onRetoucher}
        onRetirer={onRetirer}
        onRemettre={onRemettre}
      />
      {bouton.actif && bouton.confirmer && (
        <label className="iphone-export-coche">
          <input type="checkbox" checked={coche} onChange={(e) => onCoche(e.target.checked)} />
          <span>{libelleAcquittement(pages)}</span>
        </label>
      )}
      <dl className="iphone-export-faits">
        <Fait nom={t("iphone.export.format")}>
          {formatDe(album)}
          <br />
          <span className="iphone-doux">{formatEnCm([album.trim_mm.w, album.trim_mm.h])}</span>
        </Fait>
        <Fait nom={t("iphone.export.interieur")}>
          {t("iphone.export.compte", { n: album.spreads.length, p: pagesDuLivre(album) })}
        </Fait>
        <Fait nom={t("iphone.export.fichier")}>{t("iphone.export.un_pdf")}</Fait>
      </dl>
    </Ecran>
  );
}

/** Ce que le contrôle a trouvé, avec les gestes qu'un iPhone offre. */
export function DefautsIphone({
  defauts,
  album,
  retiree,
  onVoir,
  onRetoucher,
  onRetirer,
  onRemettre,
}: {
  defauts: Defaut[];
  album: Album;
  /** La planche dont une photo vient d'être retirée. */
  retiree: number | null;
  onVoir: (planche: number | null) => void;
  onRetoucher: (planche: number, cellule: number | null) => void;
  onRetirer: (planche: number, cellule: number) => void;
  onRemettre: () => void;
}) {
  const { refuses, aVoir, avertissements } = groupesDefauts(defauts);
  return (
    <>
      {retiree !== null && (
        <div className="iphone-encart iphone-export-retiree" role="status">
          <span>{t("iphone.export.retiree", { n: retiree })}</span>
          <button className="iphone-lien" onClick={onRemettre}>
            {t("iphone.export.remettre")}
          </button>
        </div>
      )}
      {[...refuses, ...aVoir].map((d, i) => (
        <DefautIphone
          key={`${d.regle}-${d.planche}-${d.case}-${i}`}
          defaut={d}
          album={album}
          onVoir={onVoir}
          onRetoucher={onRetoucher}
          onRetirer={onRetirer}
        />
      ))}
      {avertissements.length > 0 && (
        <details className="iphone-export-remarques">
          <summary>
            {avertissements.length === 1
              ? t("iphone.export.remarque")
              : t("iphone.export.remarques", { n: avertissements.length })}
          </summary>
          <ul>
            {avertissements.map((d, i) => (
              <li key={i}>
                {d.planche !== undefined && <b>{t("envoi.defaut.planche", { n: d.planche })} </b>}
                {phraseSurIphone(d)}
              </li>
            ))}
          </ul>
        </details>
      )}
    </>
  );
}

export function Fait({ nom, children }: { nom: string; children: ReactNode }) {
  return (
    <div>
      <dt>{nom}</dt>
      <dd dir="auto">{children}</dd>
    </div>
  );
}

function DefautIphone({
  defaut: d,
  album,
  onVoir,
  onRetoucher,
  onRetirer,
}: {
  defaut: Defaut;
  album: Album;
  onVoir: (planche: number | null) => void;
  onRetoucher: (planche: number, cellule: number | null) => void;
  onRetirer: (planche: number, cellule: number) => void;
}) {
  const ppi = ppiDe(d);
  const couverture = d.regle.startsWith("couverture") || d.regle.startsWith("quatrieme");
  const lieu =
    d.planche !== undefined
      ? ppi !== null && ppi !== undefined
        ? t("envoi.resolution.ou", { n: d.planche, ppi })
        : t("envoi.defaut.planche", { n: d.planche })
      : couverture
        ? t("envoi.ou.couverture")
        : t("envoi.defaut.album");
  // Remplacer se fait en retouche, qui a la réserve : ici, la photo s'enlève.
  const ou = aRetoucher(d, album);
  const retirable = actionsDefaut(d, album, true).includes("retirer");
  return (
    <section className="iphone-export-defaut" aria-label={lieu}>
      {d.src && (
        <div className="iphone-export-vignette" aria-hidden="true">
          <LazyThumb src={d.src} />
        </div>
      )}
      <div>
        <b>{lieu}</b>
        <p>{phraseSurIphone(d, album)}</p>
        <div className="iphone-export-gestes">
          {(d.planche !== undefined || couverture) && (
            <button
              className="iphone-lien"
              aria-label={`${t("envoi.resolution.voir")}, ${lieu}`}
              onClick={() => onVoir(d.planche ?? null)}
            >
              {t("envoi.resolution.voir")}
            </button>
          )}
          {ou && (
            <button
              className="iphone-lien"
              aria-label={`${t("retouche.entrer")}, ${lieu}`}
              onClick={() => onRetoucher(ou.planche, ou.cellule)}
            >
              {t("retouche.entrer")}
            </button>
          )}
          {retirable && (
            <button
              className="iphone-lien"
              aria-label={`${t("envoi.resolution.retirer")}, ${lieu}`}
              onClick={() => onRetirer(d.planche!, d.case!)}
            >
              {t("envoi.resolution.retirer")}
            </button>
          )}
        </div>
      </div>
    </section>
  );
}
