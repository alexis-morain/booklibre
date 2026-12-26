// La liste des albums de l'iPhone (i4a, maquettes 1b à 1d) : le dernier modifié
// en grand, les autres en lignes, chacun avec la couverture rendue par le
// moteur. Une ligne glisse vers la gauche et découvre « Supprimer » : c'est un
// défilement du système, donc il suit le doigt et s'interrompt. Le bouton « … »
// fait la même chose pour qui ne balaie pas.

import { type CSSProperties, useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import {
  accueilEffacement,
  accueilSupprimer,
  type Effacement,
  type LigneAccueil,
} from "./bridge";
import { Dialogue } from "./Dialogue";
import { langue, t } from "./i18n";
import { formatParTaille } from "./iphone";
import { COTE_EN_MAIN_PX, premiere } from "./premieres";

/** « 1 photo », « 1 284 photos » : le pluriel et l'espace de la langue. */
export function phrasePhotos(n: number): string {
  return t(pluriel(n) === "one" ? "iphone.liste.photos.une" : "iphone.liste.photos.plusieurs", {
    n: nombre(n),
  });
}
const nombre = (n: number) => new Intl.NumberFormat(langue()).format(n);
/** « 312 Mo » ou « 312 MB ». Sous un mégaoctet, on dit un. */
const poids = (octets: number) =>
  new Intl.NumberFormat(langue(), {
    style: "unit",
    unit: octets >= 1e9 ? "gigabyte" : "megabyte",
    maximumFractionDigits: octets >= 1e9 ? 1 : 0,
  }).format(octets >= 1e9 ? octets / 1e9 : Math.max(1, octets / 1e6));
const pluriel = (n: number) => new Intl.PluralRules(langue()).select(n);

/** « aujourd'hui », « hier », « il y a 3 jours », puis la date. */
export function quand(secondes: number, maintenant = Date.now()): string {
  const d = new Date(secondes * 1000);
  const minuit = (x: Date) => Date.UTC(x.getFullYear(), x.getMonth(), x.getDate());
  const jours = Math.round((minuit(new Date(maintenant)) - minuit(d)) / 86_400_000);
  if (jours >= 0 && jours < 7)
    return new Intl.RelativeTimeFormat(langue(), { numeric: "auto" }).format(-jours, "day");
  return new Intl.DateTimeFormat(langue(), { day: "numeric", month: "long", year: "numeric" }).format(d);
}

const faits = (l: LigneAccueil) =>
  [l.format ? formatParTaille(l.format) : "", t("iphone.liste.pages", { n: nombre(l.pages) })]
    .filter(Boolean)
    .join(" · ");

/** La première de couverture telle que le moteur la rend, sur un papier qui
 *  l'attend. */
export function Couverture({ ligne, grande }: { ligne: LigneAccueil; grande?: boolean }) {
  const [image, setImage] = useState<string | null>(null);
  useEffect(() => {
    let vivant = true;
    const montrer = (u: string) => vivant && setImage(u);
    premiere(ligne).then(montrer, () => vivant && setImage(null));
    // La petite d'abord, la nette par-dessus : rien ne reste blanc.
    if (grande) premiere(ligne, COTE_EN_MAIN_PX).then(montrer, () => {});
    return () => {
      vivant = false;
    };
  }, [ligne.id, ligne.modifie, ligne.vignette, grande]);
  const [w, h] = ligne.format ?? [1, 1];
  return (
    <span
      className="iphone-couv"
      aria-hidden="true"
      style={{ "--part": Math.min(1, w / h) } as CSSProperties}
    >
      <span
        className="iphone-couv-papier"
        style={{
          aspectRatio: `${w} / ${h}`,
          background: ligne.fond ?? undefined,
        }}
      >
        {image && <img src={image} alt="" draggable={false} />}
      </span>
    </span>
  );
}

function Ligne({
  ligne,
  honneur,
  onOuvrir,
  onSupprimer,
}: {
  ligne: LigneAccueil;
  honneur: boolean;
  onOuvrir: () => void;
  onSupprimer: () => void;
}) {
  const rail = useRef<HTMLLIElement>(null);
  const basculer = () => {
    const el = rail.current;
    if (!el) return;
    const doux = !matchMedia("(prefers-reduced-motion: reduce)").matches;
    el.scrollTo({ left: el.scrollLeft > 8 ? 0 : el.scrollWidth, behavior: doux ? "smooth" : "auto" });
  };
  const casse = ligne.probleme !== null;
  const titre = ligne.titre || t("iphone.titre.defaut");
  return (
    <li ref={rail} className={honneur ? "iphone-rang honneur" : "iphone-rang"}>
      <div className="iphone-rang-corps">
        <button type="button" className="iphone-rang-ouvrir" disabled={casse} onClick={onOuvrir}>
          <Couverture ligne={ligne} />
          <span className="iphone-rang-texte">
            <span className="iphone-rang-titre" dir="auto">
              {titre}
            </span>
            {casse ? (
              <span className="iphone-rang-doux">{t("iphone.liste.illisible")}</span>
            ) : (
              <>
                <span className="iphone-rang-doux">{faits(ligne)}</span>
                {honneur && (
                  <>
                    <span className="iphone-rang-doux">{phrasePhotos(ligne.photos)}</span>
                    <span className="iphone-rang-doux">
                      {t("iphone.liste.ouvert", { quand: quand(ligne.modifie) })}
                    </span>
                  </>
                )}
              </>
            )}
          </span>
        </button>
        <button
          type="button"
          className="iphone-rang-plus"
          aria-label={t("iphone.liste.actions", { titre })}
          onClick={basculer}
        >
          <svg viewBox="0 0 24 24" width="22" height="22" aria-hidden="true" fill="currentColor">
            <circle cx="5" cy="12" r="1.8" />
            <circle cx="12" cy="12" r="1.8" />
            <circle cx="19" cy="12" r="1.8" />
          </svg>
        </button>
      </div>
      <button type="button" className="iphone-rang-suppr" onClick={onSupprimer}>
        {t("iphone.liste.supprimer")}
      </button>
    </li>
  );
}

/** Ce que la confirmation dit de ce qui s'efface, copies de photos comprises. */
export function phraseEffacement(e: Effacement): string {
  if (e.copies === 0) return t("iphone.suppr.restent");
  return t(pluriel(e.copies) === "one" ? "iphone.suppr.copies.une" : "iphone.suppr.copies.plusieurs", {
    n: nombre(e.copies),
    poids: poids(e.octets),
  });
}

/** Pourquoi l'album ne se supprime pas : un autre, invisible dans la liste, partirait avec. */
export function phraseDedans(e: Effacement): string | null {
  if (e.dedans === 0) return null;
  return t(pluriel(e.dedans) === "one" ? "iphone.suppr.dedans.un" : "iphone.suppr.dedans.plusieurs", {
    n: nombre(e.dedans),
  });
}

/** Demande ce qu'une suppression emporte ; la fonction rendue fait taire la réponse. */
export function mesurer(
  id: string,
  dire: (e: Effacement) => void,
  rater: () => void,
  demande: (id: string) => Promise<Effacement> = accueilEffacement,
): () => void {
  let vivant = true;
  demande(id).then(
    (e) => vivant && dire(e),
    () => vivant && rater(),
  );
  return () => {
    vivant = false;
  };
}

export function ListeAlbums({
  lignes,
  onOuvrir,
  onSupprime,
}: {
  lignes: LigneAccueil[];
  onOuvrir: (l: LigneAccueil) => void;
  onSupprime: (l: LigneAccueil) => void;
}) {
  const [cible, setCible] = useState<LigneAccueil | null>(null);
  const [efface, setEfface] = useState<Effacement | null>(null);
  const [court, setCourt] = useState(false);
  const [erreur, setErreur] = useState(false);

  const demander = (l: LigneAccueil) => {
    setCible(l);
    setEfface(null);
    setErreur(false);
  };
  // La mesure peut arriver après « Annuler » : elle ne parle que de son album,
  // jamais de celui qu'on a désigné entre-temps.
  useEffect(() => (cible ? mesurer(cible.id, setEfface, () => setErreur(true)) : undefined), [cible]);
  const supprimer = async () => {
    if (!cible || court) return;
    setCourt(true);
    setErreur(false);
    try {
      await accueilSupprimer(cible.id);
      onSupprime(cible);
      setCible(null);
    } catch {
      setErreur(true);
    } finally {
      setCourt(false);
    }
  };

  const retenu = efface && phraseDedans(efface);
  const premier = lignes.findIndex((l) => l.probleme === null);

  return (
    <>
      <ul className="iphone-liste">
        {lignes.map((l, i) => (
          <Ligne
            key={l.id}
            ligne={l}
            honneur={i === premier}
            onOuvrir={() => onOuvrir(l)}
            onSupprimer={() => demander(l)}
          />
        ))}
      </ul>
      {cible && createPortal(
        <Dialogue
          titre={t("iphone.suppr.titre", { titre: cible.titre || t("iphone.titre.defaut") })}
          className="iphone-suppr-fond"
          panelClassName="iphone-suppr"
          onClose={() => !court && setCible(null)}
        >
          {retenu ? (
            <p>{retenu}</p>
          ) : (
            <>
              <p>{t("iphone.suppr.album")}</p>
              {efface && <p>{phraseEffacement(efface)}</p>}
              <p>{t("iphone.suppr.definitif")}</p>
            </>
          )}
          {erreur && (
            <p className="iphone-panne" role="alert">
              {t("iphone.suppr.erreur")}
            </p>
          )}
          {!retenu && (
            <button
              type="button"
              className="iphone-suppr-oui"
              disabled={court || !efface}
              onClick={() => void supprimer()}
            >
              {t(court ? "iphone.suppr.encours" : "iphone.suppr.oui")}
            </button>
          )}
          <button type="button" className="iphone-lien" disabled={court} onClick={() => setCible(null)}>
            {t(retenu ? "iphone.suppr.compris" : "iphone.annuler")}
          </button>
        </Dialogue>,
        document.body,
      )}
    </>
  );
}
