// Écrire un texte libre sur iPhone : le même écran que les autres textes du
// livre (`TexteView`), la page au-dessus, le champ au-dessus du clavier.

import { useDeferredValue, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { spreadGeometry, type Album } from "./album";
import { policeAbsents, type Printer } from "./bridge";
import { familleObjet, faceObjetManque, pile } from "./font";
import { t } from "./i18n";
import { Ecran } from "./IphoneView";
import { ecrireObjet, pageLibre, poseDe, texteTient } from "./objetTactile";
import { coteDe } from "./scene";
import { ApercuPlanche, Contenir, faceDe, useAuDessusDuClavier } from "./TexteView";

const CLE = "iphone.texteLibre";
type Brouillon = { cle: string; planche: number; index: number | null; depart: string; texte: string };

/** La frappe qu'une page tuée par iOS doit retrouver. */
function retenir(b: Brouillon | null) {
  try {
    if (b) sessionStorage.setItem(CLE, JSON.stringify(b));
    else sessionStorage.removeItem(CLE);
  } catch {
    // Sans stockage, la frappe vit le temps de l'écran.
  }
}
function relire(cle: string, planche: number, index: number | null, depart: string): string | null {
  try {
    const b = JSON.parse(sessionStorage.getItem(CLE) ?? "null") as Brouillon | null;
    return b && b.cle === cle && b.planche === planche && b.index === index && b.depart === depart && typeof b.texte === "string"
      ? b.texte
      : null;
  } catch {
    return null;
  }
}

/** Les blancs de la fin ne s'impriment pas ; rien que des blancs, c'est vide. */
const nettoyer = (s: string) => s.replace(/\s+$/u, "");

export function TexteLibreView({
  album,
  cle,
  planche,
  index,
  profil,
  onAnnuler,
  onEcrire,
}: {
  album: Album;
  cle: string;
  planche: number;
  /** Le texte à réécrire ; `null` en pose un. */
  index: number | null;
  profil: Printer | null;
  onAnnuler: () => void;
  /** Vide : le texte ne reste pas sur la page. */
  onEcrire: (texte: string, droite: boolean) => void;
}) {
  const geom = useMemo(() => spreadGeometry(album), [album]);
  const objet = index === null ? undefined : album.spreads[planche].objets?.[index];
  const bloc = objet?.type === "texte" ? objet : undefined;
  const depart = bloc?.texte ?? "";
  const [texte, setTexte] = useState(() => relire(cle, planche, index, depart) ?? depart);
  const droite = useMemo(
    () => (bloc ? coteDe(poseDe(bloc, geom).rect, geom) === 1 : pageLibre(album, planche, profil)),
    [album, bloc, geom, planche, profil],
  );
  const ecrit = nettoyer(texte);
  const tient = useMemo(
    () => ecrit === "" || texteTient(album, planche, index, droite, ecrit),
    [album, planche, index, droite, ecrit],
  );
  const cadre = useAuDessusDuClavier();
  const champ = useRef<HTMLTextAreaElement>(null);
  useLayoutEffect(() => {
    const el = champ.current;
    if (!el) return;
    el.focus({ preventScroll: true });
    el.setSelectionRange(el.value.length, el.value.length);
  }, []);
  useLayoutEffect(() => {
    const el = champ.current;
    if (!el) return;
    el.style.height = "auto";
    el.style.height = `${el.scrollHeight + 2}px`;
  }, [texte, cadre.height]);

  const vu = useDeferredValue(ecrit);
  const essai = useMemo(
    () => ecrireObjet(album, planche, index, droite, vu),
    [album, planche, index, droite, vu],
  );
  // Le moteur imprime « ? » pour ce que la police du livre ignore : il le dit.
  const [absents, setAbsents] = useState<string[]>([]);
  useEffect(() => {
    if (vu === "") {
      setAbsents([]);
      return;
    }
    let vivant = true;
    const m = window.setTimeout(() => {
      policeAbsents(essai).then(
        (l) => vivant && setAbsents(l.filter((c) => vu.includes(c))),
        () => {},
      );
    }, 300);
    return () => {
      vivant = false;
      window.clearTimeout(m);
    };
  }, [essai, vu]);

  const fermer = (suite: () => void) => {
    retenir(null);
    suite();
  };
  const police = bloc?.police && !faceObjetManque(bloc.police.fichier) ? familleObjet(bloc.police) : undefined;
  const face = useMemo(() => faceDe(album, profil), [album, profil]);
  const fenetre = { x: droite ? geom.w / 2 : 0, y: 0, w: geom.w / 2, h: geom.h };

  return (
    <div className="iphone-texte" style={cadre} role="group" aria-label={t("objet.texte")}>
      <Ecran
        gauche={
          <button className="iphone-nav-bouton" onClick={() => fermer(onAnnuler)}>
            {t("iphone.annuler")}
          </button>
        }
        titre={t("objet.texte")}
        droite={
          <button
            className="iphone-nav-bouton iphone-nav-ok"
            disabled={!tient}
            onClick={() =>
              fermer(() => (ecrit === nettoyer(depart) ? onAnnuler() : onEcrire(ecrit, droite)))
            }
          >
            {t("retouche.ok")}
          </button>
        }
        bas={
          <>
            <label className={`iphone-texte-ou${tient ? "" : " trop"}`} htmlFor="iphone-texte-champ">
              {t(droite ? "ajout.texte.ou.droite" : "ajout.texte.ou.gauche")}
            </label>
            <textarea
              id="iphone-texte-champ"
              ref={champ}
              className="long"
              dir="auto"
              aria-label={t("objet.saisir")}
              rows={1}
              value={texte}
              style={{ fontFamily: pile(police) }}
              autoCapitalize="sentences"
              aria-describedby="iphone-texte-place"
              aria-invalid={!tient || undefined}
              onChange={(e) => {
                const s = e.target.value;
                setTexte(s);
                retenir(s === depart ? null : { cle, planche, index, depart, texte: s });
              }}
            />
            <div id="iphone-texte-place" className="iphone-texte-place">
              {!tient && <p className="iphone-texte-trop">{t("texte.trop.dit")}</p>}
              {absents.length > 0 && (
                <p className="iphone-texte-trop">
                  {t("texte.absents", { signes: absents.slice(0, 6).join(" ") })}
                </p>
              )}
            </div>
            <div role="status" className="sr-seul">
              {tient ? "" : t("texte.trop.dit")}
            </div>
          </>
        }
      >
        <Contenir rapport={fenetre.w / fenetre.h}>
          {(largeur) => (
            <ApercuPlanche
              album={essai}
              planche={planche}
              fenetre={fenetre}
              largeur={largeur}
              titres={face.titres}
            />
          )}
        </Contenir>
      </Ecran>
    </div>
  );
}
