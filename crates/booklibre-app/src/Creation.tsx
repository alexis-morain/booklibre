// La création d'un album sur ordinateur, en trois étapes : le dossier, le titre
// et la taille ; le thème, seul sur sa page ; la longueur et le prix. Chaque
// étape a déjà sa réponse : « Continuer » deux fois puis « Composer » suffit à
// qui ne veut rien choisir.

import { useEffect, useRef, useState } from "react";
import { ApercuThemeGrand } from "./ApercuThemeGrand";
import type { FormatPreset, Survol } from "./bridge";
import { FormatCard } from "./FormatCard";
import { t } from "./i18n";
import { type Dossier, LongueurPrix } from "./LongueurPrix";
import { couvertureProposee, planchesConseillees } from "./nouvelAlbum";
import { descriptionDuTheme, themeDe } from "./theme";
import { CouleursTheme, nomDuTheme, ThemeChoix } from "./ThemeChoix";
import { useThemes } from "./useThemes";
import VisionneuseFormat from "./VisionneuseFormat";

export type LectureDossier = Survol | "echec" | null;

export type ChoixCreation = {
  format: string;
  planches: number;
  legendes: boolean;
  theme: string | null;
};

/** La densité du moteur, tant que lui-même ne l'a pas dite. */
export const PAR_PLANCHE = 3.2;

/** Ce que l'étape des pages sait du dossier. Illisible, il n'a pas de compte :
 *  les longueurs restent offertes, sans plafond. */
export function dossierLu(survol: LectureDossier): Dossier | null {
  if (survol === null) return null;
  if (survol === "echec") return { photos: Infinity, petit: false };
  return { photos: survol.photos, petit: survol.petit };
}

/** Les miniatures pour l'aperçu d'un thème : la couverture proposée d'abord. */
export function photosDApercu(survol: LectureDossier): string[] {
  const miniatures = survol !== null && survol !== "echec" ? survol.miniatures : [];
  const couverture = couvertureProposee(miniatures);
  if (!couverture) return [];
  return [couverture, ...miniatures.filter((m) => m !== couverture)].map((m) => m.url);
}

/** « Dates et lieux sous les photos » ne se demande que si le thème n'écrit
 *  rien lui-même. */
export function legendesAuChoix(theme: string | null): boolean {
  const l = theme ? themeDe(theme)?.legendes : undefined;
  return l === undefined || l === "rien";
}

export function Creation({
  dir,
  titre,
  onTitre,
  nomDossier,
  formats,
  format,
  onFormat,
  survol,
  parPlanche,
  depart = null,
  onChangerDossier,
  onAnnuler,
  onComposer,
}: {
  dir: string;
  titre: string;
  onTitre: (t: string) => void;
  nomDossier: string;
  formats: FormatPreset[];
  format: string;
  onFormat: (nom: string) => void;
  survol: LectureDossier;
  parPlanche: number;
  /** Les choix d'une composition qui n'a pas abouti : on y revient. */
  depart?: ChoixCreation | null;
  onChangerDossier: () => void;
  onAnnuler: () => void;
  onComposer: (c: ChoixCreation) => void;
}) {
  const [etape, setEtape] = useState<1 | 2 | 3>(depart ? 3 : 1);
  const [legendes, setLegendes] = useState(depart?.legendes ?? false);
  // « Sans thème » d'abord (T-s2) : un thème est un choix, jamais un défaut.
  const [theme, setTheme] = useState<string | null>(depart?.theme ?? null);
  const [choisies, setChoisies] = useState<number | null>(depart?.planches ?? null);
  const themes = useThemes();

  // L'étape remplace la précédente : son titre prend le focus, sans quoi un
  // lecteur d'écran resterait sur un bouton disparu. Pas à l'ouverture, où le
  // champ du titre l'a déjà.
  const tete = useRef<HTMLHeadingElement>(null);
  const premiere = useRef(true);
  useEffect(() => {
    if (premiere.current) premiere.current = false;
    else tete.current?.focus();
  }, [etape]);

  const chosen = formats.find((f) => f.name === format);
  const ratio = chosen ? chosen.w / chosen.h : 1;
  const titreVu = titre.trim() || nomDossier;
  const dossier = dossierLu(survol);
  const vide = dossier?.photos === 0;
  const planches = choisies ?? planchesConseillees(dossier?.photos ?? Infinity, parPlanche);
  const themePose = theme ? (themeDe(theme) ?? null) : null;
  const photos = photosDApercu(survol);
  const apercu = (bref: boolean) => (
    <ApercuThemeGrand
      theme={themePose}
      photos={photos}
      titre={titreVu || t("compo.album.defaut")}
      ratio={ratio}
      bref={bref}
    />
  );

  return (
    <form
      className={`creation etape-${etape}`}
      onSubmit={(e) => {
        e.preventDefault();
        if (vide) return;
        if (etape === 1) setEtape(2);
        else if (etape === 2) setEtape(3);
        else
          onComposer({
            format,
            planches,
            legendes: legendes && legendesAuChoix(theme),
            theme: themePose?.id ?? null,
          });
      }}
    >
      <header className="creation-tete">
        <p className="setup-hint">{t("creation.etape", { i: etape })}</p>
        <h1 className="setup-heading" ref={tete} tabIndex={-1}>
          {t(etape === 1 ? "setup.nouvel" : etape === 2 ? "creation.theme.titre" : "creation.pages.titre")}
        </h1>
      </header>

      {etape === 1 && (
        <div className="setup-layout">
          <div className="setup">
            <p className="setup-folder">
              <code>{dir}</code>
              <button type="button" className="link" onClick={onChangerDossier}>
                {t("setup.changer.dossier")}
              </button>
            </p>
            <label className="setup-field">
              <span className="setup-label">{t("setup.titre")}</span>
              <input
                className="setup-input"
                value={titre}
                onChange={(e) => onTitre(e.target.value)}
                placeholder={nomDossier}
                autoFocus
              />
            </label>
            <div className="setup-field">
              <span className="setup-label">{t("setup.format")}</span>
              <div className="format-cards">
                {formats.map((f) => (
                  <FormatCard
                    key={f.name}
                    f={f}
                    active={f.name === format}
                    onPick={() => onFormat(f.name)}
                  />
                ))}
              </div>
            </div>
          </div>
          {chosen && <LivreAVenir format={chosen} titre={titreVu} survol={survol} />}
        </div>
      )}

      {etape === 2 && (
        <div className="creation-theme">
          <div className="creation-theme-choix">
            <p className="setup-hint">{t("creation.theme.intro")}</p>
            <ThemeChoix
              nom="theme-creation"
              themes={themes}
              choisi={theme}
              onChoisir={setTheme}
              court
              apercu={(th) => <CouleursTheme theme={th} />}
            />
            {legendesAuChoix(theme) && (
              <label className="setup-case">
                <input
                  type="checkbox"
                  checked={legendes}
                  onChange={(e) => setLegendes(e.target.checked)}
                />
                <span>
                  <span className="setup-case-nom">{t("setup.legendes")}</span>
                  <span className="setup-case-note">{t("setup.legendes.note")}</span>
                </span>
              </label>
            )}
          </div>
          <div className="creation-theme-vue">
            {apercu(false)}
            <div aria-live="polite">
              <h2 className="creation-theme-nom">
                {themePose ? nomDuTheme(themePose) : t("theme.aucun")}
              </h2>
              <p className="creation-theme-texte">{descriptionDuTheme(theme)}</p>
            </div>
            <p className="setup-hint">
              {t(photos.length ? "creation.theme.exemple" : "creation.theme.exemple.vide")}
            </p>
          </div>
        </div>
      )}

      {etape === 3 && (
        <div className="creation-pages">
          {dossier ? (
            <LongueurPrix
              dossier={dossier}
              parPlanche={parPlanche}
              format={format}
              planches={planches}
              onPlanches={setChoisies}
            >
              <div className="creation-rappel">
                {apercu(true)}
                <p className="setup-hint">
                  {[titreVu, themePose ? nomDuTheme(themePose) : t("theme.aucun")]
                    .filter(Boolean)
                    .join(" · ")}
                </p>
              </div>
            </LongueurPrix>
          ) : (
            <p role="status">{t("setup.dossier.lecture")}</p>
          )}
        </div>
      )}

      <p className="setup-actions">
        <button className="cta" type="submit" disabled={vide}>
          {t(etape === 3 ? "setup.composer" : "creation.continuer")}
        </button>
        {etape > 1 && (
          <button type="button" className="link" onClick={() => setEtape(etape === 3 ? 2 : 1)}>
            {t("creation.retour")}
          </button>
        )}
        <button type="button" className="link" onClick={onAnnuler}>
          {t("setup.annuler")}
        </button>
      </p>
    </form>
  );
}

/**
 * The right column of the first step, drawn as soon as a folder is chosen: a
 * small cover (the photo we would propose, the title as it is typed), the
 * format viewer filled with the folder's own miniatures, and how many
 * photographs were found.
 */
export function LivreAVenir({
  format,
  titre,
  survol,
}: {
  format: FormatPreset;
  titre: string;
  survol: LectureDossier;
}) {
  const lu = survol !== null && survol !== "echec" ? survol : null;
  const miniatures = lu?.miniatures ?? [];
  const couverture = couvertureProposee(miniatures);
  const interieur = miniatures
    .filter((v) => v !== couverture)
    .map((v) => ({ url: v.url, ratio: v.w / v.h }));
  return (
    <aside className="setup-livre" aria-label={t("setup.livre.nom")}>
      <CouvertureProposee format={format} url={couverture?.url ?? null} titre={titre} />
      <VisionneuseFormat format={format} vignettes={interieur} titre={titre} />
      <ul className="setup-chiffres" role="status">
        {survol === null && <li>{t("setup.dossier.lecture")}</li>}
        {lu && lu.photos === 0 && <li>{t("setup.dossier.vide")}</li>}
        {lu && lu.photos > 0 && (
          <li>
            {t(lu.photos === 1 ? "setup.dossier.photo" : "setup.dossier.photos", { n: lu.photos })}
          </li>
        )}
      </ul>
    </aside>
  );
}

/** The front cover, small, at the format's proportions: the proposed photo
 *  over the title. The screen says « aperçu »: the Composer picks its own. */
function CouvertureProposee({
  format,
  url,
  titre,
}: {
  format: FormatPreset;
  url: string | null;
  titre: string;
}) {
  const h = 150;
  const w = (format.w / format.h) * h;
  return (
    <figure className="setup-couverture">
      <div className="setup-couverture-plat" style={{ width: w, height: h }}>
        {url ? (
          <img className="setup-couverture-photo" src={url} alt="" />
        ) : (
          <span className="setup-couverture-photo aplat" />
        )}
        <span className="setup-couverture-titre">{titre || t("compo.album.defaut")}</span>
      </div>
      <figcaption className="setup-hint">{t("setup.couverture.apercu")}</figcaption>
    </figure>
  );
}
