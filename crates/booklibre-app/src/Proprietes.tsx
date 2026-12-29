// Le panneau de propriétés du Livre, à droite de la planche, comme la page
// d'une base : ce que l'application sait de la planche (chapitre,
// disposition, moment, état, qualité), puis la photo choisie et ses réglages.
// Rien n'est calculé ici qui ne l'était déjà : le chapitre vient de
// `chapitres.ts`, la qualité de la règle des cases (`badgesDe`), la
// disposition du sélecteur de gabarit, les glissières de `ReglageBloc`. On a
// déplacé et habillé, on n'a pas recodé.

import { useEffect, useState } from "react";
import { Album, Objet, Spread, spreadGeometry, templateCapacity } from "./album";
import { FichePhoto as Fiche, photoFiche } from "./bridge";
import { Chapitre } from "./chapitres";
import { libelleGabarit } from "./gabarit";
import { langue, t } from "./i18n";
import { LockGlyph } from "./PlanchesView";
import { MiniThumb } from "./MiniThumb";
import { DecorPicker } from "./DecorPicker";
import { Ornement } from "./ornement";
import { Sticker } from "./sticker";
import { FondDePage } from "./FondDePage";
import type { Allure, CoteDuFond } from "./edits";
import { HabitBloc } from "./HabitBloc";
import { Alerte, phraseDAlerte, detailDAlerte } from "./photos";
import { legendeQualite, motDeLigne } from "./qualite";
import { ReglageBloc } from "./ReglageBloc";
import { TailleDansCase } from "./CadreCalque";
import { poserBrouillonCadre, poserBrouillonHabit, useCadreEnGeste } from "./brouillonCadre";
import { bornerHabit, habitPorte, lieuxDe, type Cadre } from "./cadre";
import { Reglage } from "./album";
import { TemplatePicker } from "./TemplatePicker";
import { useAlertesDeLaPlanche } from "./LegendeQualite";
import { CartePanneau } from "./CartePanneau";
import type { InfosCarte, ReglagesCarte } from "./carte";

/** La fiche d'une photo, lue une fois par photo ; rien tant qu'elle n'est pas
 *  là ou si le moteur ne la lit pas : le panneau n'invente pas ce qu'il ignore. */
function useFiche(src: string | null): Fiche | null {
  const [fiche, setFiche] = useState<{ src: string; f: Fiche } | null>(null);
  useEffect(() => {
    if (!src) return;
    let vivant = true;
    photoFiche(src).then(
      (f) => vivant && setFiche({ src, f }),
      () => {},
    );
    return () => {
      vivant = false;
    };
  }, [src]);
  return src && fiche?.src === src ? fiche.f : null;
}

const lieu = () => (langue() === "fr" ? "fr-FR" : "en-GB");

/** Le moment d'une planche : la prise de vue de sa première photo, si le
 *  fichier la dit vraiment. Une date venue du disque ne vaut rien ici. */
function momentDe(f: Fiche | null): string | null {
  if (!f || !f.taken_reliable) return null;
  const d = new Date(f.taken);
  if (Number.isNaN(d.getTime())) return null;
  return new Intl.DateTimeFormat(lieu(), {
    day: "numeric",
    month: "short",
    hour: "2-digit",
    minute: "2-digit",
  }).format(d);
}

function dateCourte(f: Fiche): string | null {
  if (!f.taken_reliable) return null;
  const d = new Date(f.taken);
  if (Number.isNaN(d.getTime())) return null;
  return new Intl.DateTimeFormat(lieu(), { day: "numeric", month: "short", year: "numeric" }).format(d);
}

export function Proprietes({
  album,
  spread,
  index,
  onCover,
  chapitre,
  selected,
  onTemplate,
  onLock,
  onReglage,
  onCadre,
  onVoile,
  onHabiller,
  onInformations,
  onRemplacer,
  onRetirer,
  onAjouterObjet,
  onAjouterOrnement,
  onAjouterSticker,
  onAjouterCarte,
  ajoutCarte,
  objet,
  carteVersion,
  onCarte,
  onColophon,
  onSupprimer,
  reliure,
  onFondDePage,
  onFondToutes,
}: {
  album: Album;
  spread: Spread | null;
  index: number;
  onCover: boolean;
  chapitre: Chapitre | null;
  /** La case choisie sur la planche, ou rien. */
  selected: number | null;
  onTemplate: (template: string) => void;
  onLock?: () => void;
  onReglage: (src: string, reglage: Reglage) => void;
  /** La place de la photo dans sa case, un pas d'annulation. */
  onCadre: (cell: number, cadre: Cadre | null) => void;
  /** Assombrir le bas de la photo sous un texte. */
  onVoile: (cell: number, voile: boolean) => void;
  /** La forme, l'inclinaison et le bord blanc de la photo ; `null` lui rend
   *  l'allure de sa disposition. */
  onHabiller: (cell: number, allure: Allure | null) => void;
  onInformations: () => void;
  onRemplacer: (cell: number, point: { x: number; y: number }) => void;
  onRetirer: (cell: number) => void;
  onAjouterObjet?: () => void;
  onAjouterOrnement?: (o: Ornement) => void;
  onAjouterSticker?: (s: Sticker) => void;
  /** Poser la carte des photos (C-s4) ; absent quand le moteur ne répond pas. */
  onAjouterCarte?: () => void;
  /** Pourquoi la carte des photos ne dessinerait rien, ou `null` : elle se pose. */
  ajoutCarte?: { raison: NonNullable<InfosCarte["raison"]> | null };
  /** L'objet libre choisi sur la planche, ou rien. */
  objet?: number | null;
  /** Change quand les dessins des cartes ont été rechargés. */
  carteVersion?: number;
  /** Les réglages de cette carte, un pas d'annulation (C-s4). Rend la carte écrite. */
  onCarte?: (carte: Objet, r: ReglagesCarte, rapport: number | undefined) => Objet | undefined;
  /** La page de colophon ou ses mentions, demandées par une carte (K3). */
  onColophon?: () => void;
  /** Supprimer la planche affichée, comme le menu et la vue Planches : un
   *  pas d'annulation, ⌘Z la ramène (retours du 30/10). */
  onSupprimer?: () => void;
  /** Le profil d'impression : la première page de gauche est collée chez qui
   *  relie page par page, et n'a pas de fond. */
  reliure?: { pages_simples: boolean } | null;
  /** Le fond d'une page, un pas d'annulation (F-s2). */
  onFondDePage?: (cote: CoteDuFond, couleur: string | null) => void;
  /** Le fond de toutes les pages, un seul pas. */
  onFondToutes?: (couleur: string | null) => void;
}) {
  const alertes = useAlertesDeLaPlanche(album, onCover ? -1 : index);
  const slot = spread && selected !== null ? (spread.slots[selected] ?? null) : null;
  const premiere = spread?.slots[0]?.src ?? null;
  const fichePremiere = useFiche(premiere);
  const fichePhoto = useFiche(slot?.src ?? null);
  const moment = momentDe(fichePremiere);
  const enGeste = useCadreEnGeste("planche");

  if (onCover || !spread) {
    return (
      <aside className="props" aria-label={t("props.aria")}>
        <h2>{t("props.couverture")}</h2>
        <p className="props-aide">{t("contexte.couverture")}</p>
      </aside>
    );
  }

  const lignes = legendeQualite([alertes]);
  const photoSpread = templateCapacity(spread.template) > 0;
  const alertesDeLaCase: Alerte[] = selected !== null ? (alertes[selected] ?? []) : [];
  const lieuChoisi =
    selected !== null
      ? lieuxDe(spread, spreadGeometry(album))[selected]
      : undefined;
  // L'allure que la glissière tenue montre, sinon celle de l'album.
  const tenue = slot && enGeste(slot);
  const enHabit =
    slot && tenue && selected !== null
      ? tenue.habit !== slot.habit
        ? bornerHabit(tenue.habit ?? {})
        : habitPorte(spread, selected, spreadGeometry(album))
      : null;
  const carte = objet != null ? spread.objets?.[objet] : undefined;
  const carteChoisie = carte?.type === "carte" && objet != null && onCarte ? carte : null;

  return (
    <aside className="props" aria-label={t("props.aria")}>
      <h2>{t("props.planche", { n: index + 1 })}</h2>

      <dl className="props-liste">
        <div className="props-ligne">
          <dt>{t("props.chapitre")}</dt>
          <dd>
            {chapitre ? (
              <span className="tag chap" title={chapitre.titre}>{chapitre.titre}</span>
            ) : (
              <span className="props-aucun">{t("props.aucun")}</span>
            )}
          </dd>
        </div>
        <div className="props-ligne">
          <dt>{t("props.disposition")}</dt>
          <dd>
            {photoSpread ? (
              <TemplatePicker album={album} spread={spread} index={index} onPick={onTemplate} />
            ) : (
              libelleGabarit(spread.template)
            )}
          </dd>
        </div>
        {moment && (
          <div className="props-ligne">
            <dt>{t("props.moment")}</dt>
            <dd className="typed">{moment}</dd>
          </div>
        )}
        <div className="props-ligne">
          <dt>{t("props.etat")}</dt>
          <dd className="props-etat">
            {!spread.edited && !spread.locked && (
              <span className="tag">{t("props.etat.auto")}</span>
            )}
            {spread.edited && <span className="tag main">{t("props.etat.editee")}</span>}
            {spread.locked && <span className="tag main">{t("props.etat.figee")}</span>}
            {onLock && (
              <button
                className="link props-figer"
                onClick={onLock}
                aria-pressed={spread.locked ?? false}
                title={spread.locked ? t("table.figee") : t("table.figer")}
              >
                <LockGlyph open={!spread.locked} />
                {spread.locked ? t("props.etat.liberer") : t("props.etat.figer")}
              </button>
            )}
          </dd>
        </div>
        <div className="props-ligne">
          <dt>{t("props.qualite")}</dt>
          <dd className="props-etat">
            {lignes.length === 0 ? (
              <span className="props-aucun">{t("props.qualite.rien")}</span>
            ) : (
              lignes.map((l) => (
                <span key={l.code} className="tag qual">
                  {motDeLigne(l)}
                </span>
              ))
            )}
          </dd>
        </div>
      </dl>

      <hr className="props-filet" />

      {carteChoisie && (
        <>
          <CartePanneau
            key={`${index}-${objet}`}
            album={album}
            objet={carteChoisie}
            version={carteVersion ?? 0}
            onReglages={onCarte!}
            onColophon={onColophon}
          />
          <hr className="props-filet" />
        </>
      )}

      {onFondDePage && onFondToutes && (
        <>
          <FondDePage
            album={album}
            spread={spread}
            index={index}
            reliure={reliure}
            onFond={onFondDePage}
            onToutes={onFondToutes}
          />
          <hr className="props-filet" />
        </>
      )}

      {slot && selected !== null ? (
        <section className="props-photo" aria-label={t("props.photo")}>
          <div className="props-photo-tete">
            <MiniThumb src={slot.src} />
            <div className="props-photo-nom">
              <b title={fichePhoto?.nom ?? slot.src}>{fichePhoto?.nom ?? slot.src}</b>
              {fichePhoto && (
                <small className="typed">
                  {[dateCourte(fichePhoto), t("fiche.dimensions.v", { l: fichePhoto.largeur, h: fichePhoto.hauteur })]
                    .filter(Boolean)
                    .join(" · ")}
                </small>
              )}
            </div>
          </div>

          {alertesDeLaCase.length > 0 && (
            <div className="encart qual" role="group" aria-label={t("props.qualite")}>
              <div>
                {alertesDeLaCase.map((a) => (
                  <p key={a.code}>
                    {phraseDAlerte(a)}
                    {detailDAlerte(a) && <small className="typed"> {detailDAlerte(a)}</small>}
                  </p>
                ))}
                <div className="encart-gestes">
                  <button
                    onClick={(e) => {
                      const r = e.currentTarget.getBoundingClientRect();
                      onRemplacer(selected, { x: r.left, y: r.bottom });
                    }}
                  >
                    {t("props.photo.remplacer")}
                  </button>
                  <button onClick={() => onRetirer(selected)}>{t("props.photo.retirer")}</button>
                </div>
              </div>
            </div>
          )}

          <div className="props-photo-gestes">
            <button className="link" onClick={onInformations} title="⌘I">
              {t("props.photo.infos")}
            </button>
            {alertesDeLaCase.length === 0 && (
              <>
                <button
                  className="link"
                  onClick={(e) => {
                    const r = e.currentTarget.getBoundingClientRect();
                    onRemplacer(selected, { x: r.left, y: r.bottom });
                  }}
                >
                  {t("props.photo.remplacer")}
                </button>
                <button className="link" onClick={() => onRetirer(selected)}>
                  {t("props.photo.retirer")}
                </button>
              </>
            )}
          </div>

          <h3 className="props-titre">{t("props.reglages")}</h3>
          <ReglageBloc src={slot.src} onCommit={onReglage} />
          <label className="reglage-champ reglage-nb" title={t("photo.voile.aide")}>
            <input
              type="checkbox"
              checked={Boolean(slot.voile)}
              onChange={(e) => onVoile(selected, e.target.checked)}
            />
            <span className="reglage-libelle">{t("photo.voile")}</span>
          </label>
          {enHabit && (
            <>
              <h3 className="props-titre">{t("habit.titre")}</h3>
              <HabitBloc
                key={`habit-${index}-${selected}`}
                habit={enHabit}
                pose={habitPorte(spread, selected, spreadGeometry(album))}
                propre={Boolean(slot.habit)}
                onDraft={poserBrouillonHabit}
                onHabiller={(a) => onHabiller(selected, a)}
              />
            </>
          )}
          {lieuChoisi && (
            <TailleDansCase
              key={`${index}-${selected}`}
              cadre={enGeste(slot).cadre ?? null}
              pose={slot.cadre ?? null}
              lieu={lieuChoisi}
              onDraft={(c) => poserBrouillonCadre("planche", c)}
              onFin={(c) => {
                if (c !== undefined) onCadre(selected, c);
                poserBrouillonCadre("planche", undefined);
              }}
            />
          )}
        </section>
      ) : carteChoisie ? null : (
        <p className="props-aide">{t("props.photo.aucune")}</p>
      )}

      {(onAjouterObjet || onAjouterOrnement || onAjouterSticker || onAjouterCarte) && (
        <>
          <hr className="props-filet" />
          <h3 className="props-titre">{t("props.ajouter")}</h3>
          <div className="props-ajouter">
            {onAjouterObjet && (
              <button className="btn-second" onClick={onAjouterObjet} title={t("objet.ajouter.titre")}>
                {t("objet.ajouter")}
              </button>
            )}
            {onAjouterCarte && ajoutCarte && (
              <button
                className="btn-second"
                onClick={onAjouterCarte}
                aria-describedby={ajoutCarte.raison !== null ? "carte-ajout-raison" : undefined}
                title={t("carte.ajouter.titre")}
              >
                {t("carte.ajouter")}
              </button>
            )}
            {onAjouterOrnement && onAjouterSticker && (
              <DecorPicker
                onPickOrnement={onAjouterOrnement}
                onPickSticker={onAjouterSticker}
                themeId={album.theme}
              />
            )}
          </div>
          {onAjouterCarte && ajoutCarte?.raison && (
            <p id="carte-ajout-raison" className="props-aide">
              {t(`carte.raison.${ajoutCarte.raison}`)}
            </p>
          )}
        </>
      )}

      {onSupprimer && (
        <>
          <hr className="props-filet" />
          <button
            className="btn-second props-supprimer"
            onClick={onSupprimer}
            title={t("planche.supprimer", { n: index + 1 })}
          >
            {t("props.supprimer")}
          </button>
        </>
      )}
    </aside>
  );
}
