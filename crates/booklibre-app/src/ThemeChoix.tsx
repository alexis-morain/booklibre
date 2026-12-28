// Le choix d'un thème : « Sans thème » puis les thèmes du moteur, un groupe de
// boutons radio. Natif exprès : les flèches, l'état annoncé et le nom
// accessible viennent du navigateur, pas de nous. Le même composant sert la
// création et le panneau Police ; ce qui change est l'aperçu de chaque choix.

import type { ReactNode } from "react";
import { langue, t } from "./i18n";
import { themeDe, type Theme } from "./theme";

export function nomDuTheme(theme: Theme): string {
  return langue() === "en" ? theme.nom_en : theme.nom_fr;
}

/** Les couleurs d'un thème, en petites pages : la couverture d'abord. */
export function CouleursTheme({ theme }: { theme: Theme | null }) {
  return (
    <span className="theme-couleurs" aria-hidden="true">
      {[theme?.couverture_fond, ...(theme?.pages_fonds ?? [])].map((c, i) => (
        <span key={i} style={{ background: c }} />
      ))}
    </span>
  );
}

export function ThemeChoix({
  nom,
  themes,
  choisi,
  onChoisir,
  apercu,
  court = false,
}: {
  /** Identifie le groupe : deux groupes sur un écran ne se partagent pas. */
  nom: string;
  themes: Theme[];
  /** L'identifiant du thème posé, `null` sans thème. */
  choisi: string | null;
  onChoisir: (id: string | null) => void;
  /** L'aperçu d'un choix (`null` : « Sans thème »). */
  apercu?: (theme: Theme | null) => ReactNode;
  /** Le nom seul : l'écran décrit à côté le choix en cours. */
  court?: boolean;
}) {
  const ligne = (theme: Theme | null) => {
    const id = theme?.id ?? null;
    const actif = id === choisi;
    const libelle = theme ? nomDuTheme(theme) : t("theme.aucun");
    return (
      <div key={id ?? "aucun"} className="theme-ligne">
        <label className={"theme-choix" + (actif ? " actif" : "")}>
          <input
            type="radio"
            name={nom}
            checked={actif}
            onChange={() => onChoisir(id)}
            aria-label={libelle}
          />
          <span className="theme-choix-nom">{libelle}</span>
          {!theme && !court && <span className="theme-choix-note">{t("theme.aucun.note")}</span>}
          {apercu && <span className="theme-choix-apercu">{apercu(theme)}</span>}
        </label>
      </div>
    );
  };
  return (
    // Un conteneur neutre, pas une liste : `role="radiogroup"` sur un `<ul>` casse
    // la sémantique de liste, et les radios natifs portent déjà leur groupe.
    <div className="theme-liste" role="radiogroup" aria-label={t("theme.groupe")}>
      {ligne(null)}
      {themes.map((th) => ligne(th))}
    </div>
  );
}

/**
 * Le bouton de la barre du haut qui ouvre « Thème et police » : il dit le
 * thème posé, ou propose d'en choisir un quand l'album n'en a pas — un album
 * d'avant les thèmes, ou « Sans thème ». Un nom que ce build ne connaît pas
 * (album d'un Booklibre plus récent) se lit comme « pas de thème » et ne
 * s'affiche pas : on ne montre jamais un identifiant à qui ne l'a pas écrit.
 * Sur tout album, pas seulement à la création.
 */
export function BoutonTheme({
  themeId,
  themes,
  onClick,
}: {
  themeId: string | undefined;
  themes: Theme[];
  onClick: () => void;
}) {
  const theme = themeId ? themes.find((x) => x.id === themeId) ?? themeDe(themeId) : undefined;
  return (
    <button className="link bar-theme" onClick={onClick} title={t("theme.bouton.titre")}>
      {theme ? t("theme.bouton", { nom: nomDuTheme(theme) }) : t("theme.bouton.aucun")}
    </button>
  );
}

/** La phrase du carnet sous la liste des thèmes : il vient à la composition, et
 *  Recomposer est le geste explicite pour l'avoir tout de suite (son panneau
 *  dit déjà que ⌘Z n'y revient pas). */
export function NoteCarnet({ onRecomposer }: { onRecomposer: () => void }) {
  return (
    <div className="encart theme-carnet">
      <p>{t("theme.carnet.note")}</p>
      <button type="button" className="btn-second" onClick={onRecomposer}>
        {t("theme.carnet.recomposer")}
      </button>
    </div>
  );
}
