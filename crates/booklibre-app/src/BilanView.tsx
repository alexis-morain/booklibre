// The end-of-composition screen: what was read, what was kept, what was set
// aside and why. It is the moment the user decides whether to trust the
// machine, and until recently all they had was a progress bar that vanished.

import { useState } from "react";
import { BuildBilan } from "./bridge";
import { Album, Discard } from "./album";
import { t } from "./i18n";
import { REASON_KEYS, reasonLabel } from "./reasons";
import { cancelBuild } from "./bridge";
import { Originaux } from "./VoyageOriginaux";
import { petitesRestantes } from "./voyage-originaux";
import { lignesBilanVoyage, RapportVoyage } from "./voyage";

export function BilanView({
  bilan,
  album,
  curation,
  voyageImporte = null,
  onOriginaux,
  onOpen,
  onTri,
}: {
  bilan: BuildBilan;
  album: Album;
  curation: Discard[];
  /** Le rapport de l'import du voyage que ce bilan compose, s'il y en a un. */
  voyageImporte?: RapportVoyage | null;
  /** Les photos du voyage ont changé (P-s8) : l'album se relit. Absent hors de
   *  l'app, et le bloc « Photos d'origine » ne se dessine pas. */
  onOriginaux?: () => Promise<void>;
  onOpen: () => void;
  onTri: () => void;
}) {
  const spreads = album.spreads.length;
  // Les photos de la réserve que des originaux viennent de rendre assez grandes.
  const [revenues, setRevenues] = useState(0);
  const tropPetites = petitesRestantes(bilan.trop_petites ?? 0, revenues);
  const counts = new Map<string, number>();
  for (const d of curation) {
    counts.set(d.reason, (counts.get(d.reason) ?? 0) + 1);
  }
  const reasons = REASON_KEYS.map((key) => ({
    key,
    label: reasonLabel(key),
    count: counts.get(key) ?? 0,
  })).filter((r) => r.count > 0);
  const setAside = curation.length;
  const pct = Math.round(
    (100 * bilan.photos_kept) / Math.max(1, bilan.photos_scanned),
  );

  return (
    <div className="empty">
      <div className="empty-block">
        <p className="kicker">Booklibre</p>
        <div className="setup bilan">
          <h1 className="setup-heading">{t("bilan.titre", { titre: album.title })}</h1>
          <p className="bilan-lead">
            <strong>{bilan.photos_scanned}</strong> {t("bilan.lues")}{" "}
            <strong>{bilan.photos_kept}</strong>{" "}
            {bilan.chapters > 1
              ? t("bilan.gardees", {
                  pct,
                  planches: spreads,
                  chapitres: bilan.chapters,
                })
              : t("bilan.gardees.chapitre.un", { pct, planches: spreads })}
          </p>

          {tropPetites > 0 && (
            <p className="bilan-lead">
              {tropPetites === 1
                ? t("bilan.trop_petites.un")
                : t("bilan.trop_petites", { n: tropPetites })}
              {/* Un voyage importé par son lien n'a que des vignettes. */}
              {voyageImporte && <> {t("bilan.trop_petites.lien")}</>}
              {/* Un voyage dit ses étapes sans photo en une phrase, plus bas. */}
              {!bilan.voyage &&
                (bilan.chapitres_vides ?? [])
                  .filter((titre) => titre !== "")
                  .map((titre) => (
                    <span key={titre}> {t("bilan.chapitre_vide", { titre })}</span>
                  ))}
            </p>
          )}

          {bilan.voyage && (
            <section className="bilan-voyage" aria-label={t("bilan.voyage.titre")}>
              <h2 className="bilan-choix-titre">{t("bilan.voyage.titre")}</h2>
              <ul className="bilan-voyage-lignes">
                {lignesBilanVoyage(bilan.voyage, voyageImporte, bilan.chapitres_vides ?? []).map((l) => (
                  <li key={l.cle}>{t(l.cle, l.params)}</li>
                ))}
              </ul>
            </section>
          )}

          {bilan.voyage && onOriginaux && (
            <Originaux onChange={onOriginaux} onAnnuler={() => void cancelBuild()} onRevenues={setRevenues} />
          )}

          {setAside > 0 && (
            <ul className="bilan-reasons">
              {reasons.map((r) => (
                <li key={r.key}>
                  <span className="bilan-count">{r.count}</span>
                  <span className="bilan-label">{r.label}</span>
                </li>
              ))}
            </ul>
          )}

          <p className="setup-hint">
            {setAside > 0 || !toutesDansLAlbum(bilan)
              ? t("bilan.hint.ecartees")
              : t("bilan.hint.toutes")}
          </p>

          <p className="setup-actions">
            <button className="cta" autoFocus onClick={onOpen}>
              {t("bilan.ouvrir")}
            </button>
            {setAside > 0 && (
              <button className="link" onClick={onTri}>
                {t("bilan.revue", { n: setAside })}
              </button>
            )}
          </p>
        </div>
      </div>
    </div>
  );
}

/** « Toutes les photos du dossier sont dans l'album » ne se dit que si c'est
 *  vrai : aucune photo n'est restée à la réserve ni n'a été écartée. La
 *  curation seule ne le dit pas (celle d'un voyage a pu ne pas être lue). */
export function toutesDansLAlbum(b: BuildBilan): boolean {
  return b.photos_kept >= b.photos_scanned && (b.trop_petites ?? 0) === 0;
}
