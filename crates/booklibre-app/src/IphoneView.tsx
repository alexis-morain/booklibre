// Les écrans de l'iPhone (i3) : choisir des photos, puis le format et le
// thème, regarder l'album se composer, le trouver composé. Maquettes 2a à 2d.
// La page de l'album composé est à part (`AlbumIphone.tsx`). Aucun bouton ne
// mène à l'éditeur d'ordinateur.
//
// Les tailles sont en `rem` : sur iPhone, la racine suit la taille de texte
// choisie dans Réglages (`styles.css`, `html.iphone`).

import { useCallback, useEffect, useRef, useState, type ReactNode } from "react";
import type { Album } from "./album";
import {
  accueilLister,
  arrivageAbandonner,
  arrivageAnnuler,
  arrivageChoisir,
  arrivageReprendre,
  formatsImprimables,
  listDensities,
  listFormats,
  survolDossier,
  type Arrivage,
  type EchecArrivage,
  type FormatPreset,
  type LigneAccueil,
  type ReponseArrivage,
  type SourcePhotos,
} from "./bridge";
import { ListeAlbums } from "./AccueilListe";
import { t } from "./i18n";
import {
  faitsDeComposition,
  formatParTaille,
  motifEnClair,
  nomCourt,
  phraseArrivage,
  type ChoixRetenu,
  type EcranCreation,
  relireChoix,
  retenirChoix,
} from "./iphone";
import { CommandesIphone } from "./CommandesIphone";
import { CompteIphone, type PanneauIphone } from "./CompteIphone";
import { ApercuThemeGrand } from "./ApercuThemeGrand";
import { dossierLu, type LectureDossier, PAR_PLANCHE, photosDApercu } from "./Creation";
import { LongueurPrix } from "./LongueurPrix";
import { formatsOfferts, planchesConseillees } from "./nouvelAlbum";
import { type Onglet, OngletsIphone } from "./OngletsIphone";
import { buildStage } from "./progression";
import { descriptionDuTheme, type Theme } from "./theme";
import { TutoIphone, noterTutoVu, tutoAMontrer, tutoVu } from "./TutoIphone";
import { CouleursTheme, nomDuTheme } from "./ThemeChoix";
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
  classe,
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
  classe?: string;
  children: ReactNode;
}) {
  return (
    <main className={"iphone-ecran" + (onglets ? " a-onglets" : "") + (classe ? ` ${classe}` : "")}>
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

/** « Sans thème » puis les thèmes du moteur, chacun par ses couleurs : la
 *  couverture et les pages. L'aperçu, au-dessus, montre le choix en cours. */
export function Themes({
  themes,
  choisi,
  onChoisir,
}: {
  themes: Theme[];
  choisi: string | null;
  onChoisir: (id: string | null) => void;
}) {
  return (
    <div className="iphone-themes" role="radiogroup" aria-label={t("iphone.theme")}>
      {[null, ...themes].map((th) => {
        const id = th?.id ?? null;
        return (
          <label key={id ?? "aucun"} className="iphone-theme">
            <input
              type="radio"
              name="iphone-theme"
              checked={id === choisi}
              onChange={() => onChoisir(id)}
            />
            <CouleursTheme theme={th} />
            <span className="iphone-theme-nom">{th ? nomDuTheme(th) : t("theme.aucun")}</span>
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
  planches: number;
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
  const [ecran, setEcran] = useState<EcranCreation>(livre?.ecran ?? "taille");
  const [choisies, setChoisies] = useState<number | null>(livre?.planches ?? null);
  const [survol, setSurvol] = useState<LectureDossier>(null);
  const [parPlanche, setParPlanche] = useState(PAR_PLANCHE);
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
    listDensities().then(
      (d) => d[0] && setParPlanche(d[0].photos_par_planche),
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
        ecran,
        planches: choisies,
      });
    else if (relireChoix()?.etape !== "recomposition") retenirChoix(null);
  }, [jetonCopie, enComposition, arrivage, echecs, format, theme, ecran, choisies]);

  const dossier = arrivage?.dossier;
  useEffect(() => {
    setSurvol(null);
    if (!dossier) return;
    let vivant = true;
    survolDossier(dossier).then(
      (s) => vivant && setSurvol(s),
      () => vivant && setSurvol("echec"),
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
        setEcran("taille");
        setChoisies(null);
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
    const formatChoisi = formats.find((f) => f.name === format);
    const themePose = themes.find((x) => x.id === theme) ?? null;
    const dossierDit = dossierLu(survol);
    const planches = choisies ?? planchesConseillees(dossierDit?.photos ?? arrivage.photos, parPlanche);
    const suite = ecran === "taille" ? "theme" : "pages";
    return (
      // Une clé par écran : le corps repart du haut et le titre prend le focus.
      <Ecran
        key={ecran}
        titre={t("iphone.nouvel")}
        gauche={
          ecran === "taille" ? (
            <button className="iphone-nav-bouton" onClick={renoncer}>
              {t("iphone.annuler")}
            </button>
          ) : (
            <Retour
              vers={t(ecran === "pages" ? "iphone.theme" : "iphone.format")}
              onRetour={() => setEcran(ecran === "pages" ? "theme" : "taille")}
            />
          )
        }
        bas={
          <button
            className="iphone-cta"
            onClick={() =>
              ecran === "pages"
                ? onCreer({ dossier: arrivage.dossier, format, titre, theme, planches })
                : setEcran(suite)
            }
          >
            {t(ecran === "pages" ? "iphone.composer" : "creation.continuer")}
          </button>
        }
      >
        {ecran === "taille" && (
          <>
            <Titre>{t("iphone.livre")}</Titre>
            <p className="iphone-doux iphone-sous">{phraseArrivage(arrivage)}</p>
            {erreur}
            <Absentes echecs={echecs} />
            <h2 className="iphone-section">{t("iphone.format")}</h2>
            <Formats formats={formats} choisi={format} onChoisir={setFormat} />
            <p className="iphone-note iphone-formats-note">{t("iphone.format.note")}</p>
          </>
        )}
        {ecran === "theme" && (
          <>
            <Titre>{t("creation.theme.titre")}</Titre>
            <div className="iphone-theme-vue">
              <ApercuThemeGrand
                theme={themePose}
                photos={photosDApercu(survol)}
                titre={titre}
                ratio={formatChoisi ? formatChoisi.w / formatChoisi.h : 1}
                bref
              />
            </div>
            <p className="iphone-doux" aria-live="polite">
              {descriptionDuTheme(theme)}
            </p>
            <Themes themes={themes} choisi={theme} onChoisir={setTheme} />
            <p className="iphone-note">{t("creation.theme.exemple")}</p>
          </>
        )}
        {ecran === "pages" && (
          <>
            <Titre>{t("creation.pages.titre")}</Titre>
            {erreur}
            {dossierDit ? (
              <LongueurPrix
                dossier={dossierDit}
                parPlanche={parPlanche}
                format={format}
                planches={planches}
                onPlanches={setChoisies}
              />
            ) : (
              <p role="status">{t("setup.dossier.lecture")}</p>
            )}
          </>
        )}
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
      <CompteIphone
        onglets={barre}
        onPanneau={onPanneau}
        onPresentation={() => setRelecture(true)}
        onOuvrir={onRecent}
        onRecu={lister}
      />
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

/** Le corps d'une page de texte dans sa vignette, en centièmes de la largeur de
 *  la planche : le plus grand, du faux-titre (4,2) au colophon, où elle tient
 *  entière. Une estimation, en demi-cadratins : c'est un décor, la page se lit
 *  dans la liseuse. `rapport` est la hauteur de la planche sur sa largeur ;
 *  42 % et 80 % sont la boîte de `.en-main-bande .mini-text`. */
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
