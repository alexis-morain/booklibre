// Les légendes de tout le livre : leur corps et leur face. Le même réglage sur
// l'ordinateur (« Thème et police ») et sur iPhone (depuis une légende).

import type { Album, Police, TailleLegendes } from "./album";
import { ChoixPolice } from "./ChoixPolice";
import { t } from "./i18n";

const TAILLES = [
  [null, "legendes.taille.normale"],
  ["grande", "legendes.taille.grande"],
  ["tres_grande", "legendes.taille.tres_grande"],
] as const;

export function StyleLegendes({
  album,
  tactile,
  onTaille,
  onPolice,
}: {
  album: Album;
  tactile?: boolean;
  onTaille: (v: TailleLegendes | null) => void;
  onPolice: (p: Police | null) => void;
}) {
  // Une valeur que cette version ne connaît pas se lit normale, comme au PDF.
  const taille = TAILLES.find(([id]) => id === album.taille_legendes)?.[0] ?? null;
  const choix = (
    <ChoixPolice
      police={album.police_legendes}
      livre={{ libelle: t("objet.police.livre"), note: t("legendes.police.livre.note") }}
      onPolice={onPolice}
    />
  );
  return (
    <>
      <h3 id="legendes-taille" className="theme-titre">
        {t("legendes.taille")}
      </h3>
      <div
        className={tactile ? "iphone-langues iphone-tailles" : "prefs-langues"}
        role="radiogroup"
        aria-labelledby="legendes-taille"
      >
        {TAILLES.map(([id, cle]) => (
          <button
            key={cle}
            role="radio"
            aria-checked={taille === id}
            className={
              tactile ? "iphone-langue" : "prefs-langue" + (taille === id ? " active" : "")
            }
            onClick={() => taille !== id && onTaille(id)}
          >
            {t(cle)}
          </button>
        ))}
      </div>
      <p className={tactile ? "iphone-doux" : "police-note"}>{t("legendes.taille.note")}</p>
      <h3 className="theme-titre">{t("ajout.police")}</h3>
      {tactile ? <div className="iphone-polices">{choix}</div> : choix}
    </>
  );
}
