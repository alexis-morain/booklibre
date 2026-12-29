// La fenêtre « Page d'ouverture » : quatre modèles dessinés avec les photos du
// chapitre, un titre, des dates, et un bouton.
//
// Les vignettes ne sont pas des maquettes : chacune est la planche que
// `poserOuverture` rendrait, peinte par le canvas de l'éditeur. Ce qu'on voit
// est ce qui se pose.

import { useEffect, useMemo, useRef, useState } from "react";
import { type Album, spreadGeometry } from "./album";
import { carteInfos, dessinerCartesDEssai, type Printer, reperesPhotos } from "./bridge";
import type { ReglagesCarte, SourceCarte } from "./carte";
import { Dialogue } from "./Dialogue";
import { famillesLegendes, measureMm } from "./font";
import { cotesOfferts } from "./fondPage";
import { type Cle, langue, t } from "./i18n";
import {
  carteDuVoyage,
  chapitreAvant,
  couleurDOuverture,
  type Demande,
  finDuChapitre,
  lieuxDuPays,
  lireOuverture,
  type Mode,
  type Modele,
  MODELES,
  modeleParDefaut,
  nomDuPays,
  nomSansDate,
  periode,
  photosOffertes,
  type Place,
  poserOuverture,
  refus,
  type Reperes,
  type Sejour,
  sejoursAProposer,
  transformable,
} from "./ouverture";
import { PalettePastilles, teintesDeLaPhoto } from "./PaletteFond";
import { imageDe, surImage } from "./photos";
import { ditAjout } from "./planches";
import { sceneOf } from "./scene";
import { SceneCanvas } from "./SceneCanvas";
import { sourceDe } from "./useCarte";

const LARGEUR_VIGNETTE = 232;
/** Deux de front dans une feuille d'iPhone. */
const LARGEUR_IPHONE = 140;
/** Un pays peut tenir tout le livre : le choix reste court. */
const PHOTOS_MAX = 40;

type Props = {
  album: Album;
  /** La planche que l'ouverture précède, ou devient. */
  at: number;
  profil: Printer | null;
  /** Le pays que l'app a proposé d'annoncer : son nom, ses dates, sa carte. */
  sejour?: Sejour | null;
  /** Un pas d'annulation. */
  onPoser: (d: Demande) => void;
};

export function OuvertureView({ onClose, ...props }: Props & { onClose: () => void }) {
  return (
    <Dialogue titre={t("ouverture.titre")} onClose={onClose} panelClassName="ouverture-panel">
      <FormulaireOuverture {...props} />
    </Dialogue>
  );
}

/** Le contenu de la fenêtre, que la feuille d'iPhone reprend tel quel. */
export function FormulaireOuverture({ album, at, profil, sejour, onPoser, iphone }: Props & { iphone?: boolean }) {
  const source = album.spreads[at];
  const geom = useMemo(() => spreadGeometry(album), [album]);
  // La planche est déjà une ouverture : la fenêtre la reprend telle qu'elle est.
  const [deja] = useState(() => (source ? lireOuverture(source, geom) : null));
  // Une ouverture « Japon » devant « Tokyo » n'a rien à elle : ses photos sont
  // celles du chapitre qui suit.
  const fin = sejour?.fin ?? finDuChapitre(album, deja && album.spreads[at + 1]?.caption ? at + 1 : at);
  const places = useMemo(
    () => photosOffertes(album, at, fin).filter((p) => !deja || p.planche !== at).slice(0, PHOTOS_MAX),
    [album, at, fin, deja],
  );
  const [voulu, setVoulu] = useState<Modele | null>(null);
  const [mode, setMode] = useState<Mode>(
    (deja || !places.length) && transformable(source, deja?.modele ?? "couleur", geom) ? "transformer" : "inserer",
  );
  const [titre, setTitre] = useState(sejour ? nomDuPays(sejour.pays, langue()) : nomSansDate(source?.caption ?? ""));
  const [datesEcrites, setDatesEcrites] = useState<string | null>(deja ? deja.dates : null);
  const [datesLues, setDatesLues] = useState("");
  const [recit, setRecit] = useState(deja?.recit ?? "");
  const [choisie, setChoisie] = useState<Place | null>(places[0] ?? null);
  const [couleurChoisie, setCouleurChoisie] = useState<string | null>(
    deja?.modele === "couleur" ? (source.fond_gauche ?? null) : null,
  );
  const [carte, setCarte] = useState<Demande["carte"]>(null);
  const [tour, setTour] = useState(0);

  // Les dates du chapitre ou du séjour, du premier au dernier jour de ses photos.
  useEffect(() => {
    let vivant = true;
    void reperesPhotos(album).then((reperes) => {
      if (!vivant) return;
      const srcs = sejour?.srcs ?? album.spreads.slice(at, fin).flatMap((s) => s.slots.map((x) => x.src));
      setDatesLues(periode(srcs.flatMap((s) => reperes[s]?.jour ?? []), langue()));
    });
    return () => void (vivant = false);
  }, [album, at, fin, sejour]);

  // La carte des photos, ou celle du voyage importé quand elles n'ont pas de
  // position : son rapport, la couleur de sa mer, et ses seuls lieux quand elle
  // annonce un pays. Une carte déjà posée garde sa source et ses réglages.
  useEffect(() => {
    let vivant = true;
    const posee = deja?.modele === "carte" ? source?.objets?.find((o) => o.type === "carte") : undefined;
    void (async () => {
      let reglages: ReglagesCarte = posee?.reglages ?? { palette: "nuit" };
      let origine: SourceCarte = posee ? sourceDe(posee) : { source: "photos" };
      const infos = (r: ReglagesCarte) => carteInfos(album, { ...origine, largeur_mm: 180, reglages: r });
      let i = await infos(reglages);
      const voyage = !posee && i?.raison ? carteDuVoyage(album, at, fin) : null;
      if (voyage) {
        origine = voyage;
        i = await infos(reglages);
      }
      if (sejour && !posee && i && !i.raison) {
        const lieux = lieuxDuPays(i.lieux, await reperesPhotos(album), sejour.pays);
        if (lieux) i = await infos((reglages = { ...reglages, lieux }));
      }
      if (!vivant || !i || i.raison || !i.rapport) return;
      const mer = i.nuanciers.find((n) => n.palette === (reglages.palette ?? "papier"))?.mer;
      setCarte({ rapport: i.rapport, mer: mer ?? source?.fond_droite ?? "#ffffff", reglages, source: origine });
    })();
    return () => void (vivant = false);
  }, [album, at, fin, deja, sejour, source]);

  // En transformant, la photo est celle de la planche.
  const photo: Place | null =
    mode === "transformer" && source?.slots[0] ? { planche: at, cell: 0, src: source.slots[0].src } : choisie;

  // Une vignette de photo arrive : sa teinte peut se lire.
  const src = photo?.src;
  useEffect(() => surImage((s) => s === src && setTour((n) => n + 1)), [src]);
  const teinte = useMemo(() => {
    if (src) imageDe(src);
    return couleurDOuverture((src && teintesDeLaPhoto(src)) || []);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [src, tour]);

  const dates = datesEcrites ?? datesLues;
  const collee = !cotesOfferts(0, profil).includes("gauche");
  const demandeDe = (modele: Modele): Demande => ({
    at,
    mode: mode === "transformer" && transformable(source, modele, geom) ? mode : "inserer",
    modele,
    titre: titre.trim() || t("ouverture.nom.exemple"),
    dates,
    recit,
    photo,
    couleur: couleurChoisie ?? teinte,
    carte,
    collee,
  });

  const refusDe = (m: Modele) => refus({ at, modele: m, photo, carte, collee });
  const propose = useMemo(() => deja?.modele ?? modeleParDefaut(album, at), [album, at, deja]);
  const modele = [voulu, propose, ...MODELES].find((m): m is Modele => m !== null && refusDe(m) === null) ?? null;
  const peutTransformer = modele !== null && transformable(source, modele, geom);
  const demande = modele && demandeDe(modele);
  const futur = demande && poserOuverture(album, demande);
  // Une page qui ne se poserait pas laisse le bouton éteint : la fenêtre ne se
  // ferme jamais sans avoir rien fait.
  const sansTitre = titre.trim() === "";
  const pret = !sansTitre && futur !== null && futur.album !== album;

  // La photo d'une autre planche, qui n'avait qu'elle et part avec.
  const emporte =
    modele !== "carte" && photo !== null && photo === choisie && album.spreads[photo.planche].slots.length === 1;
  // Au milieu d'un chapitre, l'ouverture en commence un autre : les planches
  // d'avant gardent leur nom.
  const milieu = source && !source.caption ? chapitreAvant(album, at) : null;

  // Un voyage importé a déjà ses pages de carte : on le dit, on n'y touche pas.
  const double =
    1 +
    album.spreads.findIndex(
      (s, i) => i >= at && i < fin && !(i === at && deja) && s.objets?.some((o) => o.type === "carte"),
    );

  // La carte de la vignette se dessine une fois, sur l'album d'essai.
  const [, setCarteDessinee] = useState(false);
  useEffect(() => {
    if (!carte || refusDe("carte")) return;
    let vivant = true;
    const essai = poserOuverture(album, demandeDe("carte"));
    void dessinerCartesDEssai({ ...essai.album, spreads: [essai.album.spreads[essai.at], ...album.spreads] }).then(
      () => vivant && setCarteDessinee(true),
    );
    return () => void (vivant = false);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [album, carte]);

  return (
      <form
        className="ouverture"
        onSubmit={(e) => {
          e.preventDefault();
          if (pret) onPoser({ ...demande!, titre: titre.trim() });
        }}
      >
        <fieldset className="ouverture-modeles">
          <legend>{t("ouverture.modele")}</legend>
          {MODELES.map((m) => {
            const non = refusDe(m);
            return (
              <label key={m} className={"ouverture-modele" + (m === modele ? " actif" : "") + (non ? " eteint" : "")}>
                <input
                  type="radio"
                  name="ouverture-modele"
                  checked={m === modele}
                  disabled={non !== null}
                  aria-describedby={non ? `ouverture-refus-${m}` : undefined}
                  onChange={() => setVoulu(m)}
                />
                <span className="ouverture-nom">{t(`ouverture.modele.${m}` as Cle)}</span>
                {non ? (
                  <span className="ouverture-refus" id={`ouverture-refus-${m}`}>
                    {t(non)}
                  </span>
                ) : (
                  <Vignette album={album} demande={demandeDe(m)} largeur={iphone ? LARGEUR_IPHONE : LARGEUR_VIGNETTE} />
                )}
              </label>
            );
          })}
        </fieldset>

        <div className="ouverture-champs">
          <label>
            <span>{t("ouverture.nom")}</span>
            <input
              type="text"
              value={titre}
              placeholder={t("ouverture.nom.vide")}
              aria-describedby={sansTitre ? "ouverture-fin" : undefined}
              onChange={(e) => setTitre(e.target.value)}
            />
          </label>
          <label>
            <span>{t("ouverture.dates")}</span>
            <input type="text" value={dates} onChange={(e) => setDatesEcrites(e.target.value)} />
          </label>
        </div>

        {modele === "titre" && !(collee && at === 0) && (
          <label className="ouverture-recit">
            <span>{t("ouverture.recit")}</span>
            <textarea rows={3} value={recit} onChange={(e) => setRecit(e.target.value)} />
          </label>
        )}

        {modele !== null && modele !== "carte" && photo === choisie && places.length > 1 && (
          <fieldset className="ouverture-photos">
            <legend>{t("ouverture.photo")}</legend>
            <div>
              {places.map((p) => (
                <PhotoOfferte
                  key={`${p.planche}-${p.cell}`}
                  place={p}
                  choisie={p.src === choisie?.src}
                  onChoisir={() => {
                    setChoisie(p);
                    setCouleurChoisie(null);
                  }}
                />
              ))}
            </div>
          </fieldset>
        )}

        {modele === "couleur" && (
          <div className="ouverture-couleur">
            <span aria-hidden="true">{t("ouverture.couleur")}</span>
          <PalettePastilles
            src={src ?? null}
            pose={demande!.couleur === "#ffffff" ? null : demande!.couleur}
            onFond={(f) => setCouleurChoisie(f ?? "#ffffff")}
            titre={t("ouverture.couleur")}
          />
          </div>
        )}

        {peutTransformer && (places.length > 0 || modele === "carte") && (
          <fieldset className="ouverture-ou">
            <legend>{t("ouverture.ou")}</legend>
            {(["inserer", "transformer"] as const).map((m) => (
              <label key={m}>
                <input type="radio" name="ouverture-ou" checked={demande!.mode === m} onChange={() => setMode(m)} />
                {t(`ouverture.${m}`, { n: at + 1 })}
              </label>
            ))}
          </fieldset>
        )}

        <div className="ouverture-fin">
          <p className="signaler-note" role="status" id="ouverture-fin">
            {sansTitre && modele !== null && <strong>{t("ouverture.sans.titre")} </strong>}
            {demande?.mode === "transformer" && !places.length && `${t("ouverture.transformer", { n: at + 1 })}. `}
            {futur && ditAjout(album.spreads.length, futur.album.spreads.length, profil)}
            {modele !== "carte" && photo && photo === choisie && album.spreads[photo.planche].slots.length > 1
              ? ` ${t("ouverture.photo.quitte", { n: photo.planche + 1 })}`
              : ""}
            {emporte && demande?.mode === "inserer" ? ` ${t("ouverture.photo.emporte", { n: photo!.planche + 1 })}` : ""}
            {milieu
              ? ` ${t("ouverture.milieu", { chapitre: milieu.nom, n: milieu.at + 1 })}`
              : ""}
            {demande?.mode === "transformer" && modele === "carte" && source.slots.length
              ? ` ${t("ouverture.photo.reserve")}`
              : ""}
            {modele === "carte" && double > 0 ? ` ${t("ouverture.carte.double", { n: double })}` : ""}
          </p>
          <button type="submit" className="cta" disabled={!pret}>
            {t("ouverture.poser")}
          </button>
        </div>
      </form>
  );
}

function Vignette({ album, demande, largeur }: { album: Album; demande: Demande; largeur: number }) {
  const geom = useMemo(() => spreadGeometry(album), [album]);
  const { album: futur, at } = poserOuverture(album, demande);
  const canvas = useRef<HTMLCanvasElement | null>(null);
  const mm = largeur / geom.w;
  const scene = sceneOf(futur.spreads[at], geom, measureMm, ...famillesLegendes(album));
  return (
    <span className="ouverture-vignette" aria-hidden="true" style={{ width: largeur, height: geom.h * mm }}>
      <SceneCanvas scene={scene} geom={geom} mm={mm} fidele canvasRef={canvas} />
    </span>
  );
}

function PhotoOfferte({ place, choisie, onChoisir }: { place: Place; choisie: boolean; onChoisir: () => void }) {
  const [, setTour] = useState(0);
  useEffect(() => surImage((s) => s === place.src && setTour((n) => n + 1)), [place.src]);
  const nom = t("ouverture.photo.n", { n: place.planche + 1 });
  return (
    <label className={choisie ? "actif" : undefined} title={nom}>
      <input type="radio" name="ouverture-photo" aria-label={nom} checked={choisie} onChange={onChoisir} />
      <img src={imageDe(place.src)?.src} alt="" />
    </label>
  );
}

/** La proposition : un pays commence, rien ne l'annonce encore. Une à la fois. */
export function PropositionPays({
  sejour,
  onCreer,
  onRefuser,
}: {
  sejour: Sejour;
  onCreer: () => void;
  onRefuser: () => void;
}) {
  const pays = nomDuPays(sejour.pays, langue());
  return (
    <div className="proposition-pays" role="group" aria-label={t("ouverture.pays.groupe")}>
      <p>{t("ouverture.pays", { pays, n: sejour.at + 1 })}</p>
      <button className="link" onClick={onCreer}>
        {t("ouverture.pays.creer")}
      </button>
      <button className="link" onClick={onRefuser}>
        {t("ouverture.pays.refuser")}
      </button>
    </div>
  );
}

/** Les séjours à proposer, relus quand les photos du livre changent. */
export function useSejoursAProposer(album: Album | null, actif: boolean): Sejour[] {
  const [reperes, setReperes] = useState<Reperes>({});
  useEffect(() => {
    if (!album || !actif) return;
    let vivant = true;
    void reperesPhotos(album).then((r) => vivant && setReperes(r));
    return () => void (vivant = false);
  }, [album, actif]);
  return useMemo(() => (album && actif ? sejoursAProposer(album, reperes) : []), [album, actif, reperes]);
}
