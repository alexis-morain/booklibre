// Les écrans de l'iPhone (i3) : choisir des photos, puis le format et le
// thème, regarder l'album se composer, le trouver composé. Maquettes 2a à 2d.
// « Feuilleter » et un toucher sur une planche ouvrent la liseuse (i4a,
// `LiseuseView.tsx`), « Retoucher » ouvre la retouche au doigt (i4b,
// `RetoucheView.tsx`). Aucun bouton ne mène à l'éditeur d'ordinateur.
//
// Les tailles sont en `rem` : sur iPhone, la racine suit la taille de texte
// choisie dans Réglages (`styles.css`, `html.iphone`).

import { useCallback, useEffect, useRef, useState, type CSSProperties, type ReactNode } from "react";
import { slotsFor, spreadGeometry, type Album } from "./album";
import {
  accueilLister,
  arrivageAbandonner,
  arrivageAnnuler,
  arrivageChoisir,
  arrivageReprendre,
  formatsImprimables,
  listFormats,
  survolDossier,
  type Arrivage,
  type EchecArrivage,
  type FormatPreset,
  type LigneAccueil,
  type Miniature,
  type ReponseArrivage,
  type SourcePhotos,
} from "./bridge";
import { Couverture, ListeAlbums } from "./AccueilListe";
import { useVentes } from "./GestesCommande";
import { t } from "./i18n";
import { pagesDuLivre } from "./envoi";
import {
  faitsDeComposition,
  formatParTaille,
  motifEnClair,
  nomCourt,
  noteDuTheme,
  phraseArrivage,
  type ChoixRetenu,
  relireChoix,
  retenirChoix,
} from "./iphone";
import { albumId } from "./recents";
import { CommandesIphone } from "./CommandesIphone";
import { CompteIphone, type PanneauIphone } from "./CompteIphone";
import { formatsOfferts } from "./nouvelAlbum";
import { type Onglet, OngletsIphone } from "./OngletsIphone";
import { badgesDe, useReleve } from "./photos";
import { MiniCouverture, MiniSpread } from "./PlanchesView";
import { buildStage } from "./progression";
import { largeurCollee } from "./scene";
import type { Theme } from "./theme";
import { TutoIphone, noterTutoVu, tutoAMontrer, tutoVu } from "./TutoIphone";
import { nomDuTheme } from "./ThemeChoix";
import { useThemes } from "./useThemes";

/** VoiceOver lit la progression, mais pas à chaque photo. */
const ANNONCE_MS = 5000;

/** Un écran : la barre du haut, le corps qui défile, le bas qui reste. */
export function Ecran({
  gauche,
  titre,
  titreRepete,
  droite,
  bas,
  onglets,
  children,
}: {
  gauche?: ReactNode;
  titre?: string;
  /** La barre redit le titre du corps, sorti par le haut : VoiceOver l'a déjà. */
  titreRepete?: boolean;
  droite?: ReactNode;
  bas?: ReactNode;
  /** La barre d'onglets, au premier niveau seulement. */
  onglets?: ReactNode;
  children: ReactNode;
}) {
  return (
    <main className={"iphone-ecran" + (onglets ? " a-onglets" : "")}>
      <header className="iphone-nav">
        {gauche}
        {titre && (
          <span className="iphone-nav-titre" dir="auto" aria-hidden={titreRepete || undefined}>
            {titre}
          </span>
        )}
        {droite && <span className="iphone-nav-fin">{droite}</span>}
      </header>
      <div className="iphone-corps">{children}</div>
      {bas && <footer className="iphone-bas">{bas}</footer>}
      {onglets}
    </main>
  );
}

/** Le bouton de retour, qui nomme l'écran où il mène. */
export function Retour({ vers, onRetour }: { vers: string; onRetour: () => void }) {
  return (
    <button className="iphone-nav-bouton iphone-retour" onClick={onRetour}>
      <svg viewBox="0 0 12 20" width="12" height="20" aria-hidden="true">
        <path d="M 10 2 L 2 10 L 10 18" fill="none" stroke="currentColor" strokeWidth="2" />
      </svg>
      {vers}
    </button>
  );
}

/** Un titre encore sous l'écran (corps très grand, écran couché) n'est pas
 *  « passé » : la barre ne le répète que s'il est parti par le haut. */
export function sortiParLeHaut(visible: boolean, haut: number, ecran: number): boolean {
  return !visible && haut < ecran / 2;
}

/** Le titre d'un écran qui en remplace un autre : il prend le focus, sans quoi
 *  VoiceOver resterait sur un bouton disparu. */
export function Titre({
  children,
  onVisible,
}: {
  children: ReactNode;
  /** Faux quand le titre est sorti du corps par le haut, vrai sinon. */
  onVisible?: (visible: boolean) => void;
}) {
  const ref = useRef<HTMLHeadingElement>(null);
  useEffect(() => ref.current?.focus(), []);
  useEffect(() => {
    const el = ref.current;
    if (!el || !onVisible) return;
    const io = new IntersectionObserver((es) => {
      const e = es[es.length - 1];
      onVisible(!sortiParLeHaut(e.isIntersecting, e.boundingClientRect.top, window.innerHeight));
    });
    io.observe(el);
    return () => io.disconnect();
  }, [onVisible]);
  return (
    <h1 ref={ref} tabIndex={-1} className="iphone-titre" dir="auto">
      {children}
    </h1>
  );
}

export function Jauge({ pct, libelle, compte }: { pct: number; libelle: string; compte?: string }) {
  const dit = compte ? `${libelle}, ${compte}` : libelle;
  const dernier = useRef(dit);
  dernier.current = dit;
  const [annonce, setAnnonce] = useState("");
  useEffect(() => {
    const m = setInterval(() => setAnnonce(dernier.current), ANNONCE_MS);
    return () => clearInterval(m);
  }, []);
  return (
    <div className="iphone-jauge">
      <div
        className="iphone-jauge-rail"
        role="progressbar"
        aria-label={libelle}
        aria-valuemin={0}
        aria-valuemax={100}
        aria-valuenow={Math.round(pct)}
        aria-valuetext={dit}
      >
        <i style={{ width: `${pct}%` }} />
      </div>
      <p className="iphone-jauge-texte" aria-hidden="true">
        <span>{libelle}</span>
        {compte && <span className="iphone-doux">{compte}</span>}
      </p>
      <p className="sr-seul" aria-live="polite">
        {annonce}
      </p>
    </div>
  );
}

/** Les photos qui manquent, nommées : la personne croit les avoir ajoutées. */
export function Absentes({ echecs }: { echecs: EchecArrivage[] }) {
  if (echecs.length === 0) return null;
  return (
    <details className="iphone-absentes">
      <summary>
        {t(echecs.length === 1 ? "iphone.absentes.une" : "iphone.absentes", { n: echecs.length })}
      </summary>
      <ul>
        {echecs.map((e, i) => (
          <li key={i}>
            <strong>{e.nom}</strong> <span>{motifEnClair(e.motif)}</span>
          </li>
        ))}
      </ul>
    </details>
  );
}

/** Le choix d'un format : cinq pages dessinées à l'échelle les unes des autres. */
export function Formats({
  formats,
  choisi,
  onChoisir,
}: {
  formats: FormatPreset[];
  choisi: string;
  onChoisir: (nom: string) => void;
}) {
  const plusGrand = Math.max(1, ...formats.flatMap((f) => [f.w, f.h]));
  return (
    <div className="iphone-formats" role="radiogroup" aria-label={t("iphone.format")}>
      {formats.map((f) => (
        <label key={f.name} className="iphone-format">
          <input
            type="radio"
            name="iphone-format"
            checked={f.name === choisi}
            onChange={() => onChoisir(f.name)}
          />
          <span className="iphone-format-place" aria-hidden="true">
            <span
              className="iphone-format-page"
              style={{
                width: `calc(${f.w / plusGrand} * var(--cote))`,
                height: `calc(${f.h / plusGrand} * var(--cote))`,
              }}
            />
          </span>
          <span className="iphone-format-nom">{nomCourt(f.name)}</span>
        </label>
      ))}
    </div>
  );
}

/** « Sans thème » puis les thèmes du moteur, chacun sur une photo choisie. */
export function Themes({
  themes,
  choisi,
  photos,
  onChoisir,
}: {
  themes: Theme[];
  choisi: string | null;
  photos: Miniature[];
  onChoisir: (id: string | null) => void;
}) {
  return (
    <div className="iphone-themes" role="radiogroup" aria-label={t("iphone.theme")}>
      {[null, ...themes].map((th, i) => {
        const id = th?.id ?? null;
        const note = noteDuTheme(id);
        const photo = photos.length > 0 ? photos[i % photos.length] : undefined;
        return (
          <label key={id ?? "aucun"} className="iphone-theme">
            <input
              type="radio"
              name="iphone-theme"
              checked={id === choisi}
              onChange={() => onChoisir(id)}
            />
            <span
              className={"iphone-theme-vignette" + (th?.carnet ? " carnet" : "")}
              style={{ background: th?.pages_fonds?.[0] }}
              aria-hidden="true"
            >
              {photo && <img src={photo.url} alt="" />}
            </span>
            <span className="iphone-theme-texte">
              <span className="iphone-theme-nom">{th ? nomDuTheme(th) : t("theme.aucun")}</span>
              {note && <span className="iphone-note">{note}</span>}
            </span>
            <span className="iphone-rond" aria-hidden="true" />
          </label>
        );
      })}
    </div>
  );
}

function Coche({ fait }: { fait: boolean }) {
  return (
    <svg className="iphone-coche" viewBox="0 0 20 20" aria-hidden="true">
      {fait && (
        <path d="M 4 10.5 L 8.5 15 L 16 6" fill="none" stroke="currentColor" strokeWidth="1.8" />
      )}
    </svg>
  );
}

/** L'album qui se compose (2c). Trois faits, cochés quand le moteur les dit. */
export function Composition({
  lignes,
  photos,
  titre,
  estDate,
  sousTitre,
  onAnnuler,
}: {
  lignes: string[];
  /** `null` : un album recomposé, dont les photos sont là depuis longtemps. */
  photos: number | null;
  titre: string;
  /** Le titre vient-il des dates des photos ? */
  estDate: boolean;
  sousTitre: string;
  onAnnuler: () => void;
}) {
  const { pct, label } = buildStage(lignes);
  const { chapitres, tri } = faitsDeComposition(lignes);
  const faits: { nom: string; fait: boolean; compte?: string }[] = [
    { nom: t("iphone.fait.copiees"), fait: photos !== null, compte: String(photos) },
    {
      nom: t("iphone.fait.rangees"),
      fait: chapitres !== null,
      compte:
        chapitres === null
          ? undefined
          : t(chapitres === 1 ? "iphone.chapitre" : "iphone.chapitres", { n: chapitres }),
    },
    { nom: t("iphone.fait.doublons"), fait: tri },
  ];
  return (
    <Ecran
      titre={photos !== null ? t("iphone.nouvel") : undefined}
      gauche={
        <button className="iphone-nav-bouton" onClick={onAnnuler}>
          {t("iphone.annuler")}
        </button>
      }
      bas={<p className="iphone-note">{t("iphone.ouverte")}</p>}
    >
      <Titre>{titre}</Titre>
      <p className="iphone-doux iphone-sous">
        {sousTitre && `${sousTitre}.`}
        {photos !== null && estDate && ` ${t("iphone.titre.note")}`}
      </p>
      <Jauge pct={pct} libelle={label.charAt(0).toUpperCase() + label.slice(1)} />
      <ul className="iphone-faits">
        {faits
          .filter((f) => f.fait)
          .map((f) => (
            <li key={f.nom}>
              <Coche fait />
              <span>{f.nom}</span>
              {f.compte && <span className="iphone-doux">{f.compte}</span>}
            </li>
          ))}
      </ul>
    </Ecran>
  );
}

/** Une composition, ou une recomposition, que le Rust a pu poursuivre seul. */
export type Reprise = Exclude<ChoixRetenu, { etape: "copie" }>;

export type Creation = {
  dossier: string;
  format: string;
  titre: string;
  theme: string | null;
};

/** De l'accueil à la composition : ce que l'iPhone montre sans album ouvert. */
export function IphoneAccueil({
  building,
  album,
  erreur,
  onPanneau,
  onOublier,
  revision,
  onCreer,
  onReprendre,
  onAnnulerComposition,
  onEffacerErreur,
  onRecent,
}: {
  building: string[] | null;
  /** L'album ouvert, quand c'est lui qui se recompose. */
  album: Album | null;
  /** Le bandeau d'erreur d'App, déjà dessiné. */
  erreur: ReactNode;
  /** Ouvrir un des panneaux du compte. */
  onPanneau: (p: PanneauIphone) => void;
  /** Un album vient d’être supprimé : les récents l’oublient. */
  onOublier: (id: string) => void;
  /** Change quand un panneau d'App a supprimé un album : la liste se relit. */
  revision: number;
  onCreer: (c: Creation) => void;
  /** Une composition partie avant qu'iOS ne recharge la page. */
  onReprendre: (c: Reprise) => void;
  onAnnulerComposition: () => void;
  onEffacerErreur: () => void;
  onRecent: (dir: string) => void;
}) {
  // Ce que faisait la page avant qu'iOS ne la recharge.
  const [retenu] = useState(relireChoix);
  const livre = retenu && "arrivage" in retenu ? retenu : null;
  // `total: 0` : le sélecteur est ouvert, rien n'est encore choisi.
  const [copie, setCopie] = useState<{
    jeton: string;
    fait: number;
    total: number;
  } | null>(null);
  const [arrivage, setArrivage] = useState<Arrivage | null>(livre?.arrivage ?? null);
  const [echecs, setEchecs] = useState<EchecArrivage[]>(livre?.echecs ?? []);
  const [panne, setPanne] = useState<string | null>(null);
  const [format, setFormat] = useState(livre?.format ?? "carre-21");
  const [theme, setTheme] = useState<string | null>(livre?.theme ?? null);
  const [formats, setFormats] = useState<FormatPreset[]>([]);
  const [miniatures, setMiniatures] = useState<Miniature[]>([]);
  const themes = useThemes();
  const [onglet, setOnglet] = useState<Onglet>("albums");
  const [presente, setPresente] = useState(tutoVu);
  const [relecture, setRelecture] = useState(false);
  const [lignes, setLignes] = useState<LigneAccueil[] | null>(null);
  const [listePanne, setListePanne] = useState(false);
  const [statut, setStatut] = useState("");
  const lister = useCallback(() => {
    setListePanne(false);
    accueilLister().then(
      (ls) => {
        setLignes(ls);
        // Qui a déjà un album n'est plus nouveau, même s'il supprime le dernier.
        if (ls.length > 0) {
          noterTutoVu();
          setPresente(true);
        }
      },
      () => setListePanne(true),
    );
  }, []);
  useEffect(lister, [lister, revision]);

  useEffect(() => {
    Promise.all([listFormats(), formatsImprimables()]).then(
      ([tous, offerts]) => setFormats(formatsOfferts(tous, offerts)),
      () => {},
    );
  }, []);

  const repris = useRef(false);
  useEffect(() => {
    if (repris.current) return;
    repris.current = true;
    // Un album ouvert : la page n'a pas été rechargée, il se recompose.
    if (album) return;
    if (retenu?.etape === "copie") void recevoir(retenu.jeton, arrivageReprendre);
    if (retenu?.etape === "composition" || retenu?.etape === "recomposition") onReprendre(retenu);
    // Une fois, au retour de la page.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  // Effacé par `adopt` (App.tsx), quand l'album s'ouvre. Une recomposition
  // est retenue par App, qui l'efface aussi.
  const jetonCopie = copie?.jeton;
  const enComposition = building !== null;
  useEffect(() => {
    if (jetonCopie) retenirChoix({ etape: "copie", jeton: jetonCopie });
    else if (arrivage)
      retenirChoix({
        etape: enComposition ? "composition" : "livre",
        arrivage,
        echecs,
        format,
        theme,
      });
    else if (relireChoix()?.etape !== "recomposition") retenirChoix(null);
  }, [jetonCopie, enComposition, arrivage, echecs, format, theme]);

  const dossier = arrivage?.dossier;
  useEffect(() => {
    setMiniatures([]);
    if (!dossier) return;
    let vivant = true;
    survolDossier(dossier).then(
      (s) => vivant && setMiniatures(s.miniatures),
      () => {},
    );
    return () => {
      vivant = false;
    };
  }, [dossier]);

  const recevoir = async (
    jeton: string,
    demander: (
      jeton: string,
      progres: (fait: number, total: number) => void,
    ) => Promise<ReponseArrivage>,
  ) => {
    if (copie) return;
    onEffacerErreur();
    setPanne(null);
    setEchecs([]);
    setCopie({ jeton, fait: 0, total: 0 });
    try {
      const r = await demander(jeton, (fait, total) => setCopie({ jeton, fait, total }));
      setEchecs(r.echecs);
      if (r.arrivage) {
        setFormat("carre-21");
        setTheme(null);
        setArrivage(r.arrivage);
      } else if (!r.annule) {
        setPanne(t("iphone.aucune"));
      }
    } catch {
      // Le détail est au journal, écrit par la commande.
      setPanne(t("iphone.erreur.copie"));
    } finally {
      setCopie(null);
    }
  };
  const choisir = (source: SourcePhotos) =>
    recevoir(String(Date.now()), (jeton, progres) => arrivageChoisir(source, jeton, progres));

  const renoncer = () => {
    if (arrivage) void arrivageAbandonner(arrivage.dossier).catch(() => {});
    setArrivage(null);
    setEchecs([]);
    onEffacerErreur();
  };

  const titre = arrivage?.titre ?? t("iphone.titre.defaut");

  if (building) {
    const recompose = arrivage ? null : album;
    const nomTheme = themes.find((x) => x.id === (recompose ? recompose.theme : theme));
    const nomFormat = recompose ? formatDe(recompose) : nomCourt(format);
    // Recomposition reprise : seul le titre a survécu à la page.
    const reprise = !arrivage && !album && retenu?.etape === "recomposition" ? retenu : null;
    return (
      <Composition
        lignes={building}
        photos={arrivage?.photos ?? null}
        titre={recompose?.title ?? reprise?.titre ?? titre}
        estDate={!!arrivage?.titre}
        sousTitre={
          reprise
            ? ""
            : [nomFormat, nomTheme ? nomDuTheme(nomTheme) : t("theme.aucun")].join(" · ")
        }
        onAnnuler={onAnnulerComposition}
      />
    );
  }

  if (arrivage) {
    return (
      <Ecran
        titre={t("iphone.nouvel")}
        gauche={
          <button className="iphone-nav-bouton" onClick={renoncer}>
            {t("iphone.annuler")}
          </button>
        }
        bas={
          <button
            className="iphone-cta"
            onClick={() => onCreer({ dossier: arrivage.dossier, format, titre, theme })}
          >
            {t("iphone.composer")}
          </button>
        }
      >
        <Titre>{t("iphone.livre")}</Titre>
        <p className="iphone-doux iphone-sous">{phraseArrivage(arrivage)}</p>
        {erreur}
        <Absentes echecs={echecs} />
        <h2 className="iphone-section">{t("iphone.format")}</h2>
        <Formats formats={formats} choisi={format} onChoisir={setFormat} />
        <p className="iphone-note iphone-formats-note">{t("iphone.format.note")}</p>
        <h2 className="iphone-section">{t("iphone.theme")}</h2>
        <Themes themes={themes} choisi={theme} photos={miniatures} onChoisir={setTheme} />
      </Ecran>
    );
  }

  if (copie && copie.total > 0) {
    return (
      <Ecran
        titre={t("iphone.nouvel")}
        gauche={
          <button className="iphone-nav-bouton" onClick={() => void arrivageAnnuler().catch(() => {})}>
            {t("iphone.annuler")}
          </button>
        }
        bas={<p className="iphone-note">{t("iphone.copie.ouverte")}</p>}
      >
        <Titre>{t("iphone.copie.titre")}</Titre>
        <p className="iphone-doux iphone-sous">{t("iphone.copie.note")}</p>
        <Jauge
          pct={(100 * copie.fait) / copie.total}
          libelle={t("iphone.copie.titre")}
          compte={t("iphone.compte", { i: copie.fait, n: copie.total })}
        />
      </Ecran>
    );
  }

  // Le bouton touché part avec l'écran : le focus va à celui qui fait la suite.
  const finTuto = (suite: string) => () => {
    setPresente(true);
    setRelecture(false);
    requestAnimationFrame(() => document.querySelector<HTMLElement>(suite)?.focus());
  };
  if (relecture) return <TutoIphone relecture onFin={finTuto(".iphone-relire")} />;
  // Une panne ou une copie en cours passent avant la présentation.
  if (onglet === "albums" && !erreur && !panne && !listePanne && !copie && tutoAMontrer(presente, lignes?.length ?? null))
    return <TutoIphone onFin={finTuto(".iphone-cta")} />;

  const barre = <OngletsIphone actif={onglet} onChoisir={setOnglet} />;
  if (onglet === "commandes")
    return <CommandesIphone onglets={barre} onAlbums={() => setOnglet("albums")} />;
  if (onglet === "compte")
    return (
      <CompteIphone onglets={barre} onPanneau={onPanneau} onPresentation={() => setRelecture(true)} />
    );

  const vide = lignes !== null && lignes.length === 0;
  const garnie = lignes !== null && lignes.length > 0;
  return (
    <Ecran
      onglets={barre}
      droite={
        garnie && (
          <button
            className="iphone-nav-bouton iphone-plus"
            aria-label={t("iphone.liste.creer")}
            disabled={!!copie}
            onClick={() => void choisir("phototheque")}
          >
            <svg viewBox="0 0 24 24" width="24" height="24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" aria-hidden="true">
              <path d="M12 5v14M5 12h14" />
            </svg>
          </button>
        )
      }
    >
      <h1 className="iphone-titre grand">{t("iphone.albums")}</h1>
      <p className="sr-seul" role="status">
        {statut}
      </p>
      {panne && (
        <p className="iphone-panne" role="alert">
          {panne}
        </p>
      )}
      <Absentes echecs={echecs} />
      {erreur}
      {listePanne && (
        <div className="iphone-panne" role="alert">
          <p>{t("iphone.liste.panne")}</p>
          <button className="iphone-lien" onClick={lister}>
            {t("iphone.liste.reessayer")}
          </button>
        </div>
      )}
      {garnie && (
        <ListeAlbums
          lignes={lignes}
          onOuvrir={(l) => onRecent(l.dossier)}
          onSupprime={(l) => {
            setLignes((ls) => ls && ls.filter((x) => x.id !== l.id));
            setStatut(t("iphone.suppr.fait"));
            onOublier(l.id);
          }}
        />
      )}
      {(vide || listePanne) && (
        <div className="iphone-vide">
          <h2 className="iphone-accroche">{t("iphone.accueil.titre")}</h2>
          <p>{t("iphone.accueil.texte")}</p>
          <p className="iphone-doux">{t("iphone.accueil.prive")}</p>
          <button className="iphone-cta" disabled={!!copie} onClick={() => void choisir("phototheque")}>
            {t("iphone.accueil.creer")}
          </button>
        </div>
      )}
      {lignes !== null && (
        <button className="iphone-lien" disabled={!!copie} onClick={() => void choisir("fichiers")}>
          {t("iphone.accueil.fichiers")}
        </button>
      )}
    </Ecran>
  );
}

/** L'album composé (2d). */
export function IphoneAlbum({
  album,
  dir,
  secondes,
  profil,
  erreur,
  onAlbums,
  onFeuilleter,
  onExporter,
  onCommander,
  onPlanche,
  onRetoucher,
  onCouverture,
}: {
  album: Album;
  /** Son dossier : la couverture est celle de l'accueil, rendue par le moteur. */
  dir: string;
  secondes: number | null;
  /** L'imprimeur : chez qui relie page par page, la première page de gauche
   *  est collée dans la couverture. */
  profil: { pages_simples: boolean } | null;
  erreur: ReactNode;
  onAlbums: () => void;
  onFeuilleter: () => void;
  onExporter: () => void;
  onCommander: () => void;
  onPlanche: (i: number) => void;
  onRetoucher: () => void;
  onCouverture: () => void;
}) {
  const releve = useReleve();
  const ventes = useVentes();
  const themes = useThemes();
  const geom = spreadGeometry(album);
  const theme = themes.find((x) => x.id === album.theme);
  // `undefined` : pas encore lue ; `null` : l'accueil ne connaît pas l'album.
  const [ligne, setLigne] = useState<LigneAccueil | null | undefined>(undefined);
  useEffect(() => {
    let vivant = true;
    accueilLister().then(
      (l) => vivant && setLigne(l.find((x) => x.id === albumId(dir) && !x.probleme) ?? null),
      () => vivant && setLigne(null),
    );
    return () => {
      vivant = false;
    };
  }, [dir, album]);
  const [titreVu, setTitreVu] = useState(true);
  const couverture = ligne ? (
    <Couverture ligne={ligne} />
  ) : ligne === null ? (
    <MiniCouverture album={album} />
  ) : null;
  // Les alertes que le relevé sait sans lire de pixels : trop petite, floue.
  const aVoir = album.spreads.map((s) => {
    const rects = slotsFor(s.template, s.slots.length, geom);
    return s.slots.filter(
      (slot, c) =>
        rects[c] &&
        badgesDe(slot.src, null, rects[c], 1, slot.zoom ?? 1, undefined, releve).alertes.length > 0,
    ).length;
  });
  return (
    <Ecran
      gauche={<Retour vers={t("iphone.albums")} onRetour={onAlbums} />}
      titre={titreVu ? undefined : album.title}
      titreRepete
    >
      {erreur}
      <div className="iphone-album-tete">
        <div className="iphone-couverture" aria-hidden="true">
          {couverture}
        </div>
        <div className="iphone-album-infos">
          <Titre onVisible={setTitreVu}>{album.title}</Titre>
          <p className="iphone-doux">
            {formatDe(album)}
            {" · "}
            {t("iphone.pages", { n: pagesDuLivre(album) })}
            {theme && (
              <>
                <br />
                {t("theme.bouton", { nom: nomDuTheme(theme) })}
              </>
            )}
          </p>
          <button className="iphone-cta" onClick={onFeuilleter}>
            {t("iphone.feuilleter")}
          </button>
          <button className="iphone-secondaire" onClick={onRetoucher}>
            {t("retouche.entrer")}
          </button>
          <button className="iphone-secondaire" onClick={onCouverture}>
            {t("couv.entrer")}
          </button>
          {ventes !== null && (
            <button className="iphone-secondaire" onClick={onCommander}>
              {t("iphone.commande.bouton")}
            </button>
          )}
          <button className="iphone-secondaire" onClick={onExporter}>
            {t("iphone.export")}
          </button>
        </div>
      </div>
      {secondes !== null && (
        <p className="iphone-encart">
          {secondes <= 1 ? t("iphone.compose.une") : t("iphone.compose", { n: secondes })}
        </p>
      )}
      <ul className="iphone-planches" aria-label={t("iphone.planches")}>
        <li>
          <button
            onClick={onFeuilleter}
            aria-label={t("iphone.lire.couverture.nom", { titre: album.title })}
          >
            <span
              className="iphone-planche-couv"
              style={{ aspectRatio: `${geom.w} / ${geom.h}` }}
              aria-hidden="true"
            >
              {couverture}
            </span>
          </button>
        </li>
        {album.spreads.map((s, i) => {
          const nom = s.caption
            ? t("iphone.planche.chapitre", { n: i + 1, chapitre: s.caption })
            : t("iphone.planche", { n: i + 1 });
          const voir = aVoir[i] > 0 ? t("iphone.avoir", { n: aVoir[i] }) : null;
          return (
            <li
              key={i}
              style={
                s.text === undefined
                  ? undefined
                  : ({ "--corps": `${corpsDuTexte(s.text, geom.h / geom.w)}cqw` } as CSSProperties)
              }
            >
              <button onClick={() => onPlanche(i)} aria-label={voir ? `${nom}, ${voir}` : nom}>
                <MiniSpread
                  album={album}
                  spread={s}
                  fonds
                  legere
                  colleeMm={largeurCollee(i, profil, geom)}
                />
                {(s.caption || voir) && (
                  <span className="iphone-planche-tags">
                    {s.caption && <span className="tag chap">{s.caption}</span>}
                    {voir && <span className="tag qual">{voir}</span>}
                  </span>
                )}
              </button>
            </li>
          );
        })}
      </ul>
    </Ecran>
  );
}

/** Le corps d'une page de texte dans sa vignette, en centièmes de la largeur de
 *  la planche : le plus grand, du faux-titre (4,2) au colophon, où elle tient
 *  entière. Une estimation, en demi-cadratins : c'est un décor, la page se lit
 *  dans la liseuse. `rapport` est la hauteur de la planche sur sa largeur ;
 *  42 % et 80 % sont la boîte de `.iphone-planches .mini-text`. */
export function corpsDuTexte(texte: string, rapport: number): number {
  const lignes = texte.trim().split("\n");
  const tient = (corps: number) => {
    const parLigne = Math.max(1, Math.floor(42 / (0.55 * corps)));
    const n = lignes.reduce((k, l) => k + Math.max(1, Math.ceil(l.length / parLigne)), 0);
    return n * corps * 1.5 <= 80 * rapport;
  };
  let dixiemes = 42;
  while (dixiemes > 6 && !tient(dixiemes / 10)) dixiemes--;
  return dixiemes / 10;
}

/** Le nom court du format d'un album, ou sa taille. */
export const formatDe = (album: Album) => formatParTaille([album.trim_mm.w, album.trim_mm.h]);
