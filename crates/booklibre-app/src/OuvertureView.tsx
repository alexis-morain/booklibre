// La fenêtre « Page d'ouverture » : quatre modèles dessinés avec les photos du
// chapitre, un titre, des dates, et un bouton.
//
// Les vignettes ne sont pas des maquettes : chacune est la planche que
// `poserOuverture` rendrait, peinte par le canvas de l'éditeur. Ce qu'on voit
// est ce qui se pose.

import { useEffect, useMemo, useRef, useState } from "react";
import { type Album, spreadGeometry } from "./album";
import { carteInfos, dessinerCartesDEssai, joursFiables, type Printer } from "./bridge";
import { Dialogue } from "./Dialogue";
import { famillesLegendes, measureMm } from "./font";
import { cotesOfferts } from "./fondPage";
import { type Cle, langue, t } from "./i18n";
import {
  couleurDOuverture,
  type Demande,
  finDuChapitre,
  lireOuverture,
  type Mode,
  type Modele,
  MODELES,
  modeleParDefaut,
  nomSansDate,
  periode,
  photosOffertes,
  type Place,
  poserOuverture,
  refus,
  transformable,
} from "./ouverture";
import { PalettePastilles, teintesDeLaPhoto } from "./PaletteFond";
import { imageDe, surImage } from "./photos";
import { ditAjout } from "./planches";
import { sceneOf } from "./scene";
import { SceneCanvas } from "./SceneCanvas";

const LARGEUR_VIGNETTE = 232;
/** Deux de front dans une feuille d'iPhone. */
const LARGEUR_IPHONE = 140;

type Props = {
  album: Album;
  /** La planche que l'ouverture précède, ou devient. */
  at: number;
  profil: Printer | null;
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
export function FormulaireOuverture({ album, at, profil, onPoser, iphone }: Props & { iphone?: boolean }) {
  const source = album.spreads[at];
  const places = useMemo(() => photosOffertes(album, at), [album, at]);
  const geom = useMemo(() => spreadGeometry(album), [album]);
  // La planche est déjà une ouverture : la fenêtre la reprend telle qu'elle est.
  const [deja] = useState(() => (source ? lireOuverture(source, geom) : null));
  const [voulu, setVoulu] = useState<Modele | null>(null);
  const [mode, setMode] = useState<Mode>(
    (deja || !places.length) && transformable(source, deja?.modele ?? "couleur", geom) ? "transformer" : "inserer",
  );
  const [titre, setTitre] = useState(nomSansDate(source?.caption ?? ""));
  const [datesEcrites, setDatesEcrites] = useState<string | null>(deja ? deja.dates : null);
  const [datesLues, setDatesLues] = useState("");
  const [recit, setRecit] = useState(deja?.recit ?? "");
  const [choisie, setChoisie] = useState<Place | null>(places[0] ?? null);
  const [couleurChoisie, setCouleurChoisie] = useState<string | null>(
    deja?.modele === "couleur" ? (source.fond_gauche ?? null) : null,
  );
  const [carte, setCarte] = useState<Demande["carte"]>(null);
  const [tour, setTour] = useState(0);

  // Les dates du chapitre, du premier au dernier jour de ses photos.
  useEffect(() => {
    let vivant = true;
    void joursFiables(album).then((jours) => {
      if (!vivant) return;
      const srcs = album.spreads.slice(at, finDuChapitre(album, at)).flatMap((s) => s.slots.map((x) => x.src));
      setDatesLues(periode(srcs.flatMap((s) => jours[s] ?? []), langue()));
    });
    return () => void (vivant = false);
  }, [album, at]);

  // La carte des photos : son rapport et la couleur de sa mer.
  useEffect(() => {
    let vivant = true;
    void carteInfos(album, { source: "photos", largeur_mm: 180, reglages: { palette: "nuit" } }).then((i) => {
      if (!vivant || !i || i.raison || !i.rapport) return;
      const mer = i.nuanciers.find((n) => n.palette === "nuit")?.mer;
      if (mer) setCarte({ rapport: i.rapport, mer });
    });
    return () => void (vivant = false);
  }, [album]);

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
  const propose = useMemo(() => modeleParDefaut(album, at), [album, at]);
  const modele = [voulu, propose, ...MODELES].find((m): m is Modele => m !== null && refusDe(m) === null) ?? null;
  const peutTransformer = modele !== null && transformable(source, modele, geom);
  const demande = modele && demandeDe(modele);
  const futur = demande && poserOuverture(album, demande);
  const pret = titre.trim() !== "" && demande !== null;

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
              placeholder={t("ouverture.nom.exemple")}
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

        {modele !== null && modele !== "carte" && demande?.mode === "inserer" && places.length > 1 && (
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
          <p className="signaler-note" role="status">
            {demande?.mode === "transformer" && !places.length && `${t("ouverture.transformer", { n: at + 1 })}. `}
            {futur && ditAjout(album.spreads.length, futur.album.spreads.length, profil)}
            {demande?.mode === "inserer" && modele !== "carte" && photo && album.spreads[photo.planche].slots.length > 1
              ? ` ${t("ouverture.photo.quitte", { n: photo.planche + 1 })}`
              : ""}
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
