// La synchro à l'écran (S-s6) : le même contenu dans un panneau sur Mac et PC
// (Fichier → Synchronisation…) et dans l'onglet Compte de l'iPhone.
//
// Rien ici ne s'ouvre seul : pas de proposition au lancement, pas de bandeau.
// Chaque phrase dit ce qui part, ou ce qui reste. Une version ne se remplace
// jamais sans que la personne ait vu les deux.

import { useCallback, useEffect, useId, useRef, useState, type ReactNode } from "react";
import { confirmDialog } from "./bridge";
import { Dialogue } from "./Dialogue";
import { t } from "./i18n";
import { surIphone } from "./iphone";
import {
  chiffres,
  enRefus,
  mener,
  nombre,
  oublierLaSuite,
  oublierLePassage,
  phraseDuRefus,
  place,
  quand,
  synchro,
  useSuite,
  type AlbumDistant,
  type AlbumIci,
  type CompteSynchro,
  type Cote,
  type EtatSynchro,
  type Passage,
  type PhotosAVoir,
  type Refus,
  type Suite,
} from "./synchro";
import "./synchro.css";

/** Le délai entre deux codes : le serveur en refuse un plus tôt. */
const RENVOI_S = 60;

const datee = (nom: string | null, date: string | null, cle: "synchro.versions.date" | "synchro.ailleurs.detail") => {
  const d = quand(date);
  const appareil = nom || t("synchro.appareil.inconnu");
  return d ? t(cle, { appareil, date: d }) : appareil;
};

export function Alerte({ children }: { children: ReactNode }) {
  return (
    <p className="synchro-alerte" role="alert">
      {children}
    </p>
  );
}

// ---- se connecter ------------------------------------------------------------------

/** Le champ des six chiffres : il part tout seul au sixième. */
export function ChampCode({
  onComplet,
  occupe,
  bouton,
}: {
  onComplet: (code: string) => Promise<boolean>;
  occupe: boolean;
  /** Le geste demande un bouton : la suppression ne part jamais seule. */
  bouton?: string;
}) {
  const [code, setCode] = useState("");
  const champ = useRef<HTMLInputElement>(null);
  const id = useId();
  useEffect(() => champ.current?.focus(), []);
  const partir = async (c: string) => {
    if (c.length !== 6 || occupe) return;
    if (!(await onComplet(c))) {
      setCode("");
      champ.current?.focus();
    }
  };
  return (
    <form
      className="synchro-form"
      onSubmit={(e) => {
        e.preventDefault();
        void partir(code);
      }}
    >
      <label htmlFor={id}>{t("synchro.code")}</label>
      <input
        ref={champ}
        id={id}
        type="text"
        className="synchro-champ code"
        inputMode="numeric"
        autoComplete="one-time-code"
        value={code}
        readOnly={occupe}
        onChange={(e) => {
          const c = chiffres(e.target.value);
          setCode(c);
          if (!bouton && c.length === 6) void partir(c);
        }}
      />
      {bouton && (
        <button type="submit" className="cta small synchro-danger" disabled={occupe || code.length !== 6}>
          {bouton}
        </button>
      )}
    </form>
  );
}

/** Le compte à rebours avant qu'un autre code puisse partir. */
export function Renvoi({ onRenvoyer, occupe }: { onRenvoyer: () => Promise<boolean>; occupe: boolean }) {
  const [fin, setFin] = useState(() => Date.now() + RENVOI_S * 1000);
  const [reste, setReste] = useState(RENVOI_S);
  useEffect(() => {
    const maj = () => setReste(Math.max(0, Math.ceil((fin - Date.now()) / 1000)));
    maj();
    const h = setInterval(maj, 500);
    return () => clearInterval(h);
  }, [fin]);
  return (
    <button
      type="button"
      className="link"
      disabled={reste > 0 || occupe}
      onClick={() =>
        void onRenvoyer().then((parti) => {
          if (parti) setFin(Date.now() + RENVOI_S * 1000);
        })
      }
    >
      {reste > 0 ? t("synchro.code.renvoyer.dans", { n: reste }) : t("synchro.code.renvoyer")}
    </button>
  );
}

function SeConnecter({ onConnecte }: { onConnecte: () => void }) {
  const [email, setEmail] = useState("");
  const [defi, setDefi] = useState<string | null>(null);
  const [occupe, setOccupe] = useState(false);
  const [refus, setRefus] = useState<Refus | null>(null);
  const id = useId();

  const tenter = async (f: () => Promise<void>) => {
    setOccupe(true);
    setRefus(null);
    try {
      await f();
      return true;
    } catch (e) {
      setRefus(enRefus(e));
      return false;
    } finally {
      setOccupe(false);
    }
  };
  const demander = () => tenter(async () => setDefi(await synchro.code(email)));

  return (
    <section className="synchro-bloc">
      {defi === null ? (
        <>
          <p className="synchro-accroche">{t("synchro.accroche")}</p>
          <p>{t("synchro.sans")}</p>
          <form
            className="synchro-form"
            onSubmit={(e) => {
              e.preventDefault();
              if (email.trim()) void demander();
            }}
          >
            <label htmlFor={id}>{t("synchro.email")}</label>
            <input
              id={id}
              type="email"
              className="synchro-champ"
              autoComplete="email"
              autoCapitalize="none"
              autoCorrect="off"
              spellCheck={false}
              required
              value={email}
              onChange={(e) => setEmail(e.target.value)}
            />
            <button type="submit" className="cta small" disabled={occupe || !email.trim()}>
              {t("synchro.code.recevoir")}
            </button>
          </form>
          <p className="signaler-note">
            {t("synchro.conditions")}{" "}
            <button type="button" className="synchro-lien" onClick={() => void synchro.page().catch(() => {})}>
              {t("synchro.conditions.lire")}
            </button>
          </p>
        </>
      ) : (
        <>
          <p role="status">
            {occupe ? t("synchro.code.verifie") : t("synchro.code.envoye", { email: email.trim() })}
          </p>
          <ChampCode
            occupe={occupe}
            onComplet={async (code) => {
              const ok = await tenter(() => synchro.connecter(email, defi, code));
              if (ok) onConnecte();
              return ok;
            }}
          />
          <div className="synchro-gestes">
            <Renvoi onRenvoyer={demander} occupe={occupe} />
            <button
              type="button"
              className="link"
              disabled={occupe}
              onClick={() => {
                setDefi(null);
                setRefus(null);
              }}
            >
              {t("synchro.code.adresse")}
            </button>
          </div>
        </>
      )}
      {refus && <Alerte>{phraseDuRefus(refus)}</Alerte>}
    </section>
  );
}

// ---- ce qui part (Y55) -------------------------------------------------------------

export function Accord({ onAccepter }: { onAccepter: () => void }) {
  return (
    <section className="synchro-bloc">
      <h3>{t("synchro.accord.titre")}</h3>
      <p>{t("synchro.accord.quoi")}</p>
      <p>{t("synchro.accord.ou")}</p>
      <p>{t("synchro.accord.temps")}</p>
      <p>{t("synchro.accord.effacer")}</p>
      <div className="synchro-gestes">
        <button className="cta small" onClick={onAccepter}>
          {t("synchro.accord.oui")}
        </button>
        <button className="link" onClick={() => void synchro.page().catch(() => {})}>
          {t("synchro.conditions.lire")}
        </button>
      </div>
    </section>
  );
}

// ---- les albums --------------------------------------------------------------------

/** Un titre se laisse vide : la ligne garde un nom. */
const titreDit = (titre: string) => titre.trim() || t("synchro.sans.titre");

/** Ce que le dernier passage dit d'un album, une phrase par fait. */
export function phrasesDuPassage(p: Passage): string[] {
  const s: string[] = [];
  if (p.etat === "refus") s.push(phraseDuRefus(p.refus ?? { code: "inattendu" }));
  else if (p.etat === "recu" && p.photos > 0)
    s.push(p.photos === 1 ? t("synchro.etat.recu.photo") : t("synchro.etat.recu.photos", { n: nombre(p.photos) }));
  else s.push(t(`synchro.etat.${p.etat}`));
  if (p.gardee !== null && p.etat !== "refus" && p.etat !== "deux_versions")
    s.push(t(p.gardee || p.etat !== "recu" ? "synchro.etat.gardee" : "synchro.etat.gardee.ici"));
  if (p.renommees > 0)
    s.push(p.renommees === 1 ? t("synchro.etat.renommee") : t("synchro.etat.renommees", { n: nombre(p.renommees) }));
  if (p.polices.length > 0) s.push(t("synchro.etat.polices", { noms: p.polices.join(", ") }));
  return s;
}

function UneVersion({ titre, c, autre, choisie, onChoisir, nom, occupe }: {
  titre: string;
  c: Cote;
  autre: Cote;
  choisie: boolean;
  onChoisir: () => void;
  nom: string;
  occupe: boolean;
}) {
  return (
    <label className={"synchro-version" + (choisie ? " choisie" : "")}>
      <input type="radio" name={nom} checked={choisie} onChange={onChoisir} disabled={occupe} />
      <span>
        <strong>{titre}</strong>
        <span>{datee(c.appareil, c.date, "synchro.versions.date")}</span>
        <span>{t("synchro.versions.contenu", { pages: nombre(c.pages), photos: nombre(c.photos) })}</span>
        {c.titre !== autre.titre && <span>{t("synchro.versions.titres", { titre: titreDit(c.titre) })}</span>}
      </span>
    </label>
  );
}

/** Le choix entre deux versions. Aucune n'est cochée d'avance. */
export function DeuxVersions({ p, occupe, onChoisir }: {
  p: Passage;
  occupe: boolean;
  onChoisir: (ici: boolean) => void;
}) {
  const [choix, setChoix] = useState<boolean | null>(null);
  const nom = useId();
  const v = p.versions;
  if (!v) return null;
  return (
    <fieldset className="synchro-versions">
      <legend>{t("synchro.versions.titre", { titre: titreDit(p.titre) })}</legend>
      <UneVersion titre={t("synchro.versions.ici")} c={v.ici} autre={v.serveur} nom={nom}
        choisie={choix === true} onChoisir={() => setChoix(true)} occupe={occupe} />
      <UneVersion titre={t("synchro.versions.serveur")} c={v.serveur} autre={v.ici} nom={nom}
        choisie={choix === false} onChoisir={() => setChoix(false)} occupe={occupe} />
      <p>
        {v.differentes === 0
          ? t("synchro.versions.reglages")
          : v.differentes === 1
            ? t("synchro.versions.differente")
            : t("synchro.versions.differentes", { n: nombre(v.differentes) })}{" "}
        {t("synchro.versions.note")}
      </p>
      <button
        type="button"
        className="cta small"
        disabled={choix === null || occupe}
        onClick={() => choix !== null && onChoisir(choix)}
      >
        {t("synchro.versions.garder")}
      </button>
    </fieldset>
  );
}

/** Combien de photos se montrent d'un coup : chacune se décode. */
const PAR_LOT = 12;

function UnePhoto({ id, src, vue, onLue }: {
  id: string;
  src: string;
  /** Affichée, impossible à afficher, ou pas encore lue. */
  vue: boolean | undefined;
  onLue: (src: string, vue: boolean) => void;
}) {
  const [url, setUrl] = useState<string | null>(null);
  useEffect(() => {
    let la = true;
    let u: string | null = null;
    synchro
      .photoVue(id, src)
      .then((o) => {
        if (!la) return;
        u = URL.createObjectURL(new Blob([o], { type: "image/jpeg" }));
        setUrl(u);
      })
      .catch(() => la && onLue(src, false));
    return () => {
      la = false;
      if (u) URL.revokeObjectURL(u);
    };
  }, [id, src, onLue]);
  return (
    <li>
      {url && vue !== false ? (
        <img src={url} alt="" onLoad={() => onLue(src, true)} onError={() => onLue(src, false)} />
      ) : (
        <span className="synchro-sans-image">
          {t(vue === false ? "synchro.photos.sans_apercu" : "synchro.photos.lire")}
        </span>
      )}
      <span className="synchro-detail" dir="auto">{src}</span>
    </li>
  );
}

/** Ce qui est à l'écran, ce qui ne peut pas s'y voir, ce qui reste dessous. */
export function comptePhotos(noms: string[], montrees: number, lues: Record<string, boolean>) {
  const la = noms.slice(0, montrees);
  const illisibles = la.filter((src) => lues[src] === false).length;
  return { reste: noms.length - la.length, illisibles, vues: la.length - illisibles };
}

/** Les photos que l'album ne reconnaît pas. Elles se montrent, avec leur
 *  dossier : un nom seul ne dit pas de qui elles sont. */
export function PhotosAConfirmer({ id, titre, vues, occupe, onConfirmer }: {
  id: string;
  titre: string;
  vues: PhotosAVoir;
  occupe: boolean;
  onConfirmer: () => void;
}) {
  const [montrees, setMontrees] = useState(PAR_LOT);
  const [lues, setLues] = useState<Record<string, boolean>>({});
  const onLue = useCallback((src: string, vue: boolean) => setLues((l) => ({ ...l, [src]: vue })), []);
  const noms = Object.keys(vues.photos);
  const n = nombre(noms.length);
  const la = noms.slice(0, montrees);
  const { reste, illisibles, vues: affichees } = comptePhotos(noms, montrees, lues);
  return (
    <section className="synchro-photos">
      <h3>{t("synchro.photos.titre", { titre })}</h3>
      <p>
        {noms.length === 1 ? t("synchro.photos.une") : t("synchro.photos.corps", { n })}
      </p>
      {!surIphone && <p className="synchro-detail">{t("synchro.photos.dossier", { dossier: vues.dossier })}</p>}
      <ul>
        {la.map((src) => (
          <UnePhoto key={src} id={id} src={src} vue={lues[src]} onLue={onLue} />
        ))}
      </ul>
      {reste > 0 && (
        <button type="button" className="link" onClick={() => setMontrees(montrees + 2 * PAR_LOT)}>
          {t("synchro.photos.autres", { n: nombre(reste) })}
        </button>
      )}
      {illisibles > 0 && (
        <p role="status">
          {illisibles === 1
            ? t("synchro.photos.illisibles.un")
            : t("synchro.photos.illisibles", { n: nombre(illisibles) })}
        </p>
      )}
      {reste > 0 && <p>{t("synchro.photos.reste", { vues: nombre(affichees), n })}</p>}
      <p>{t("synchro.photos.sinon")}</p>
      <button
        type="button"
        className="cta small"
        // On ne répond pas de photos qui ne sont pas encore à l'écran.
        disabled={occupe || la.some((src) => lues[src] === undefined)}
        onClick={onConfirmer}
      >
        {noms.length === 1
          ? t("synchro.photos.oui.un")
          : affichees < noms.length
            ? t("synchro.photos.oui.reste", { n, reste: nombre(noms.length - affichees) })
            : t("synchro.photos.oui", { n })}
      </button>
    </section>
  );
}

function PhotosInconnues({ p, occupe, onConfirmer }: {
  p: Passage;
  occupe: boolean;
  onConfirmer: (vues: PhotosAVoir) => void;
}) {
  const [vues, setVues] = useState<PhotosAVoir | null>(null);
  const [refus, setRefus] = useState<Refus | null>(null);
  useEffect(() => {
    let la = true;
    synchro.photos(p.id).then(
      (v) => la && setVues(v),
      (e) => la && setRefus(enRefus(e)),
    );
    return () => {
      la = false;
    };
  }, [p.id]);
  if (refus) return <Alerte>{phraseDuRefus(refus)}</Alerte>;
  if (!vues) return <p role="status">{t("synchro.photos.lecture", { titre: titreDit(p.titre) })}</p>;
  // Le bon dossier est revenu depuis.
  if (Object.keys(vues.photos).length === 0) return <p role="status">{t("synchro.photos.rien", { titre: titreDit(p.titre) })}</p>;
  return (
    <PhotosAConfirmer id={p.id} titre={titreDit(p.titre)} vues={vues} occupe={occupe} onConfirmer={() => onConfirmer(vues)} />
  );
}

export function LigneAlbum({ a, p, garde, occupe, onActiver, onRetirer, onRenvoyer, onOuvrir }: {
  a: AlbumIci;
  p?: Passage;
  /** Le serveur en a une copie. */
  garde: boolean;
  occupe: boolean;
  onActiver: (actif: boolean) => void;
  onRetirer: () => void;
  onRenvoyer: () => void;
  onOuvrir?: () => void;
}) {
  const phrases = p
    ? phrasesDuPassage(p)
    : [a.derniere ? t("synchro.derniere", { date: quand(a.derniere) }) : t("synchro.jamais")];
  const parti = p?.etat === "retire" || p?.etat === "absent";
  return (
    <li className="synchro-ligne">
      <label>
        <input
          type="checkbox"
          checked={a.actif}
          disabled={occupe}
          onChange={(e) => onActiver(e.target.checked)}
        />
        <span>
          <span className="synchro-nom" dir="auto">{titreDit(a.titre)}</span>
          <span className={"synchro-detail" + (p?.etat === "refus" ? " refus" : "")}>
            {phrases.map((s, i) => (i < phrases.length - 1 && !s.endsWith(".") ? `${s}.` : s)).join(" ")}
          </span>
        </span>
      </label>
      {(parti || garde || (onOuvrir && p?.etat === "recu")) && (
        <span className="synchro-ligne-gestes">
          {onOuvrir && p?.etat === "recu" && (
            <button className="link" onClick={onOuvrir} aria-label={`${t("synchro.ouvrir")} ${titreDit(a.titre)}`}>
              {t("synchro.ouvrir")}
            </button>
          )}
          {parti ? (
            <button className="link" disabled={occupe} onClick={onRenvoyer} aria-label={`${t("synchro.renvoyer")} ${titreDit(a.titre)}`}>
              {t("synchro.renvoyer")}
            </button>
          ) : (
            garde && (
              <button className="link danger" disabled={occupe} onClick={onRetirer} aria-label={`${t("synchro.serveur.retirer")} ${titreDit(a.titre)}`}>
                {t("synchro.serveur.retirer")}
              </button>
            )
          )}
        </span>
      )}
    </li>
  );
}

function Distant({ d, occupe, onRecevoir }: { d: AlbumDistant; occupe: boolean; onRecevoir: () => void }) {
  return (
    <li className="synchro-ligne">
      <span>
        <span className="synchro-nom" dir="auto">{titreDit(d.titre)}</span>
        <span className="synchro-detail">{datee(d.appareil, d.date, "synchro.ailleurs.detail")}</span>
      </span>
      <span className="synchro-ligne-gestes">
        <button className="link" disabled={occupe} onClick={onRecevoir} aria-label={`${t("synchro.recevoir")} ${titreDit(d.titre)}`}>
          {t("synchro.recevoir")}
        </button>
      </span>
    </li>
  );
}

export function Avancement({ suite }: { suite: Suite }) {
  const a = suite.avance;
  const phrase = a
    ? t(a.envoi ? "synchro.envoi" : "synchro.reception", { titre: titreDit(a.titre), n: nombre(a.photos), sur: nombre(a.sur) })
    : t("synchro.prepare");
  // Un transfert lancé du bas de la liste : sa progression paraît plus haut.
  const bloc = useRef<HTMLDivElement>(null);
  // Les accolades comptent : sous Windows, `scrollIntoView` rend une promesse,
  // que React prendrait pour un nettoyage.
  useEffect(() => {
    bloc.current?.scrollIntoView({ block: "nearest" });
  }, []);
  return (
    <div className="synchro-avance" ref={bloc}>
      <p>{phrase}</p>
      <progress aria-label={phrase} {...(a && a.sur > 0 ? { value: a.photos, max: a.sur } : {})} />
      <button className="link" onClick={() => void synchro.arreter()}>
        {t("synchro.arreter")}
      </button>
    </div>
  );
}

// ---- le compte ---------------------------------------------------------------------

export function LeCompte({ c }: { c: CompteSynchro }) {
  const plein = c.limite > 0 && c.pris >= c.limite * 0.99;
  const espace = t("synchro.espace", { pris: place(c.pris), limite: place(c.limite) });
  return (
    <>
      {plein && (
        <div className="synchro-alerte" role="alert">
          <strong>{t("synchro.espace.plein")}</strong> {t("synchro.espace.faire")}
        </div>
      )}
      <p className="synchro-espace">
        <span>{espace}</span>
        <progress aria-label={t("synchro.espace.aria")} aria-valuetext={espace} value={Math.min(c.pris, c.limite)} max={c.limite || 1} />
      </p>
      {c.efface_le && <p className="signaler-note">{t("synchro.efface", { date: quand(c.efface_le, false) })}</p>}
      <h4>{t("synchro.appareils")}</h4>
      <ul className="synchro-appareils">
        {c.appareils.map((a, i) => (
          <li key={i}>
            <span dir="auto">{a.nom}</span>{" "}
            <span className="synchro-detail">
              {a.courant ? t("synchro.appareil.ici") : t("synchro.appareil.vu", { date: quand(a.dernier, false) })}
            </span>
          </li>
        ))}
      </ul>
    </>
  );
}

function Supprimer({ email, onFini, onGarder }: {
  email: string;
  onFini: () => void;
  onGarder: () => void;
}) {
  const [defi, setDefi] = useState<string | null>(null);
  const [occupe, setOccupe] = useState(false);
  const [refus, setRefus] = useState<Refus | null>(null);
  const titre = useRef<HTMLHeadingElement>(null);
  useEffect(() => titre.current?.focus(), []);
  const tenter = async (f: () => Promise<void>) => {
    setOccupe(true);
    setRefus(null);
    try {
      await f();
      return true;
    } catch (e) {
      setRefus(enRefus(e));
      return false;
    } finally {
      setOccupe(false);
    }
  };
  const demander = () => tenter(async () => setDefi(await synchro.suppressionCode()));
  return (
    <section className="synchro-bloc">
      <h3 ref={titre} tabIndex={-1}>{t("synchro.supprimer.titre")}</h3>
      <p>{t("synchro.supprimer.corps")}</p>
      {defi === null ? (
        <p>{t("synchro.supprimer.code", { email })}</p>
      ) : (
        <>
          <p role="status">{t("synchro.code.envoye", { email })}</p>
          <ChampCode
            occupe={occupe}
            bouton={t("synchro.supprimer.valider")}
            onComplet={async (code) => {
              const ok = await tenter(() => synchro.supprimerCompte(defi, code));
              if (ok) onFini();
              return ok;
            }}
          />
        </>
      )}
      {refus && <Alerte>{phraseDuRefus(refus)}</Alerte>}
      <div className="synchro-gestes">
        <button className="link" disabled={occupe} onClick={onGarder}>
          {t("synchro.supprimer.garder")}
        </button>
        {defi === null ? (
          <button className="link danger" disabled={occupe} onClick={() => void demander()}>
            {t("synchro.supprimer.recevoir")}
          </button>
        ) : (
          <Renvoi onRenvoyer={demander} occupe={occupe} />
        )}
      </div>
    </section>
  );
}

// ---- le tout -----------------------------------------------------------------------

export function SynchroContenu({ avant, onOuvrir, onRecu }: {
  /** Écrit l'album ouvert ; faux si l'écriture échoue. */
  avant?: () => Promise<boolean>;
  /** Ouvre un album reçu, par son dossier. */
  onOuvrir?: (dir: string) => void;
  /** La liste des albums de l'accueil est à relire. */
  onRecu?: () => void;
}) {
  const suite = useSuite();
  const [etat, setEtat] = useState<EtatSynchro | null>(null);
  const [compte, setCompte] = useState<CompteSynchro | null>(null);
  const [refusCompte, setRefusCompte] = useState<Refus | null>(null);
  const [refus, setRefus] = useState<Refus | null>(null);
  const [note, setNote] = useState<string | null>(null);
  const [supprime, setSupprime] = useState(false);
  const [occupe, setOccupe] = useState(false);
  const pris = occupe || suite.actif;

  const relire = useCallback(async () => {
    try {
      const e = await synchro.etat();
      setEtat(e);
      if (!e.email) {
        setCompte(null);
        return;
      }
      setRefusCompte(null);
      try {
        setCompte(await synchro.compte());
      } catch (err) {
        const r = enRefus(err);
        setRefusCompte(r);
        // Le serveur a fermé la session : le trousseau est déjà vide.
        if (r.code === "deconnecte") {
          setRefus(r);
          setEtat(await synchro.etat());
        }
      }
    } catch (err) {
      setRefus(enRefus(err));
    }
  }, []);
  useEffect(() => {
    void relire();
    if (suite.tour > 0) onRecu?.();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [relire, suite.tour]);

  /** Un geste court : il occupe l'écran, dit son refus, puis relit. */
  const faire = async (f: () => Promise<string | void>) => {
    setOccupe(true);
    setRefus(null);
    setNote(null);
    try {
      setNote((await f()) ?? null);
    } catch (e) {
      setRefus(enRefus(e));
    } finally {
      await relire();
      setOccupe(false);
    }
  };
  const transferer = async (f: Parameters<typeof mener>[0]) => {
    setRefus(null);
    setNote(null);
    if (avant && !(await avant())) return;
    await mener(f);
  };

  if (!etat) return refus ? <Alerte>{phraseDuRefus(refus)}</Alerte> : <p>{t("synchro.lecture")}</p>;

  const messages = (
    <>
      {etat.essai && <p className="synchro-essai">{t("synchro.essai")}</p>}
      {note && <p role="status">{note}</p>}
      {refus && <Alerte>{phraseDuRefus(refus)}</Alerte>}
    </>
  );

  if (!etat.email)
    return (
      <>
        {messages}
        {/* Déconnecté depuis un autre appareil, au milieu d'un passage. Un refus
            plus ancien n'explique pas cet écran : il se tait. */}
        {suite.refus?.code === "deconnecte" && !refus && <Alerte>{phraseDuRefus(suite.refus)}</Alerte>}
        <SeConnecter
          onConnecte={() => {
            oublierLaSuite();
            setNote(null);
            setRefus(null);
            void relire();
          }}
        />
      </>
    );

  if (supprime)
    return (
      <>
        {messages}
        <Supprimer
          email={etat.email}
          onGarder={() => setSupprime(false)}
          onFini={() => {
            setSupprime(false);
            oublierLaSuite();
            setNote(t("synchro.supprime"));
            void relire();
          }}
        />
      </>
    );

  const choisis = etat.albums.some((a) => a.actif);
  const inconnues = Object.values(suite.passages).filter((p) => p.refus?.code === "photos_non_reconnues");
  const conflits = Object.values(suite.passages).filter((p) => p.etat === "deux_versions");

  return (
    <div className="synchro">
      <p className="synchro-connecte">{t("synchro.connecte", { email: etat.email })}</p>
      {messages}
      {suite.refus && !suite.actif && <Alerte>{phraseDuRefus(suite.refus)}</Alerte>}

      {!etat.accord ? (
        <Accord onAccepter={() => void faire(() => synchro.accorder())} />
      ) : (
        <>
          {suite.actif ? (
            <Avancement suite={suite} />
          ) : (
            <div className="synchro-gestes">
              <button className="cta small" disabled={pris || !choisis} onClick={() => void transferer(synchro.lancer)}>
                {t("synchro.lancer")}
              </button>
              {!choisis && etat.albums.length > 0 && <span className="synchro-detail">{t("synchro.lancer.rien")}</span>}
            </div>
          )}
          {surIphone && (
            <label className="synchro-wifi">
              <input
                type="checkbox"
                checked={etat.wifi_seulement}
                disabled={pris}
                onChange={(e) => {
                  const v = e.target.checked;
                  void faire(() => synchro.wifi(v));
                }}
              />
              {t("synchro.wifi")}
            </label>
          )}

          {inconnues.map((p) => (
            <PhotosInconnues
              // Un passage de plus : les photos ont pu changer encore.
              key={`${p.album_id} ${suite.tour}`}
              p={p}
              occupe={pris}
              onConfirmer={(vues) =>
                void transferer(async () => {
                  await synchro.confirmer(p.id, vues.photos);
                  return etat.albums.some((a) => a.id === p.id && a.actif)
                    ? synchro.lancer()
                    : [await synchro.renvoyer(p.id)];
                })
              }
            />
          ))}

          {conflits.map((p) => (
            <DeuxVersions
              key={p.album_id}
              p={p}
              occupe={pris}
              onChoisir={(ici) => void transferer(async () => [await synchro.choisir(p.id, ici)])}
            />
          ))}

          <h3>{t("synchro.albums")}</h3>
          {etat.albums.length === 0 ? (
            <p>{t("synchro.albums.vide")}</p>
          ) : (
            <>
              <p className="signaler-note">{t("synchro.albums.note")}</p>
              <ul className="synchro-liste">
                {etat.albums.map((a) => {
                  const p = suite.passages[a.album_id];
                  return (
                    <LigneAlbum
                      key={a.id}
                      a={a}
                      p={p}
                      garde={compte?.gardes.includes(a.album_id) ?? false}
                      occupe={pris}
                      onActiver={(actif) => void faire(() => synchro.activer(a.id, actif))}
                      onRenvoyer={() => void transferer(async () => [await synchro.renvoyer(a.id)])}
                      onOuvrir={onOuvrir && p ? () => onOuvrir(p.dir) : undefined}
                      onRetirer={() =>
                        void (async () => {
                          if (!(await confirmDialog(t("synchro.serveur.retirer.confirme", { titre: titreDit(a.titre) })))) return;
                          await faire(async () => {
                            await synchro.retirer(a.album_id);
                            oublierLePassage(a.album_id);
                            return t("synchro.serveur.retire", { titre: titreDit(a.titre) });
                          });
                        })()
                      }
                    />
                  );
                })}
              </ul>
            </>
          )}

          {compte && compte.ailleurs.length > 0 && (
            <>
              <h3>{t("synchro.ailleurs")}</h3>
              <ul className="synchro-liste">
                {compte.ailleurs.map((d) => (
                  <Distant
                    key={d.album_id}
                    d={d}
                    occupe={pris}
                    onRecevoir={() => void transferer(async () => [await synchro.recevoir(d.album_id)])}
                  />
                ))}
              </ul>
            </>
          )}
        </>
      )}

      <h3>{t("synchro.compte")}</h3>
      {compte && <LeCompte c={compte} />}
      {refusCompte && !compte && (
        <p>
          {t("synchro.compte.illisible", { raison: phraseDuRefus(refusCompte) })}{" "}
          <button className="synchro-lien" onClick={() => void relire()}>
            {t("synchro.reessayer")}
          </button>
        </p>
      )}
      <div className="synchro-gestes pied">
        <button
          className="link"
          disabled={pris}
          onClick={() =>
            void faire(async () => {
              const prevenu = await synchro.deconnecter(false);
              oublierLaSuite();
              return t(prevenu ? "synchro.deconnecte" : "synchro.deconnecte.serveur");
            })
          }
        >
          {t("synchro.deconnecter")}
        </button>
        <button
          className="link"
          disabled={pris}
          onClick={() =>
            void (async () => {
              if (!(await confirmDialog(t("synchro.deconnecter.partout.confirme")))) return;
              await faire(async () => {
                await synchro.deconnecter(true);
                oublierLaSuite();
                return t("synchro.deconnecte");
              });
            })()
          }
        >
          {t("synchro.deconnecter.partout")}
        </button>
        {compte && compte.gardes.length > 0 && (
          <button
            className="link danger"
            disabled={pris}
            onClick={() =>
              void (async () => {
                const n = compte.ailleurs.length;
                if (!(await confirmDialog(t("synchro.tout.effacer.confirme", { n })))) return;
                await faire(async () => {
                  await synchro.retirer(null);
                  oublierLaSuite();
                  return t("synchro.tout.efface");
                });
              })()
            }
          >
            {t("synchro.tout.effacer")}
          </button>
        )}
        <button className="link danger" disabled={pris} onClick={() => setSupprime(true)}>
          {t("synchro.supprimer")}
        </button>
      </div>
    </div>
  );
}

export function SynchroView({ onClose, ...p }: { onClose: () => void } & Parameters<typeof SynchroContenu>[0]) {
  return (
    <Dialogue titre={t("synchro.titre")} onClose={onClose} panelClassName="synchro-panel">
      <SynchroContenu {...p} />
    </Dialogue>
  );
}
