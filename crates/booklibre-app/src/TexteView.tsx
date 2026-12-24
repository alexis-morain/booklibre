// Écrire un texte du livre sur iPhone (i4c, maquette 5a) : la page au-dessus,
// le champ du système au-dessus du clavier, dans la police du livre. La place
// est mesurée (`textes.ts`) : rien n'est coupé sans que la personne le demande.

import {
  useDeferredValue,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type CSSProperties,
  type ReactNode,
} from "react";
import { spreadGeometry, type Album } from "./album";
import { policeAbsents, type Printer } from "./bridge";
import { ApercuPremiere, ApercuQuatrieme } from "./CouvertureApercu";
import { faceObjetManque, familleObjet, measureMm, pile, substituer } from "./font";
import { t } from "./i18n";
import { Ecran } from "./IphoneView";
import { couperAuMilieu } from "./retouche";
import { sceneOf } from "./scene";
import { SceneCanvas } from "./SceneCanvas";
import {
  aEcrire,
  ecrireTexte,
  emprises,
  faireTenir,
  juger,
  lireTexte,
  nettoyer,
  relireBrouillon,
  retenirBrouillon,
  surPlusieursLignes,
  type Cible,
  type Face,
} from "./textes";

/** La face d'une police de l'album, tant que son fichier est là. */
const familleDe = (p: Album["police_titres"]) =>
  p && !faceObjetManque(p.fichier) ? familleObjet(p) : undefined;

export function faceDe(album: Album, profil: Printer | null): Face {
  return {
    mesure: measureMm,
    titres: familleDe(album.police_titres),
    quatrieme: familleDe(album.cover?.back_police),
    sur: profil?.safe_mm ?? 0,
  };
}

/** L'écran au-dessus du clavier : iOS le pose sur la page sans la réduire, et
 *  seule cette fenêtre-là dit ce qu'il en reste. */
function useAuDessusDuClavier(): CSSProperties {
  const [vue, setVue] = useState<{ top: number; height: number } | null>(null);
  useLayoutEffect(() => {
    const v = window.visualViewport;
    if (!v) return;
    const lire = () => setVue({ top: v.offsetTop, height: v.height });
    lire();
    v.addEventListener("resize", lire);
    v.addEventListener("scroll", lire);
    return () => {
      v.removeEventListener("resize", lire);
      v.removeEventListener("scroll", lire);
    };
  }, []);
  return vue ?? { top: 0, height: "100%" };
}

export function TexteView({
  album,
  cle,
  cible,
  profil,
  onAnnuler,
  onEcrire,
}: {
  album: Album;
  /** L'album, pour que la frappe reprise soit la sienne. */
  cle: string;
  cible: Cible;
  profil: Printer | null;
  onAnnuler: () => void;
  onEcrire: (texte: string) => void;
}) {
  const depart = lireTexte(album, cible);
  const [texte, setTexte] = useState(() => relireBrouillon(cle, cible) ?? depart);
  const champ = useRef<HTMLTextAreaElement>(null);
  const face = useMemo(() => faceDe(album, profil), [album, profil]);
  const v = useMemo(() => juger(album, cible, texte, face), [album, cible, texte, face]);
  const inchange = texte === depart;
  const vide = nettoyer(cible, texte) === "";
  const sansTitre = cible.quoi === "titre" && vide;
  const pret = inchange || (v.tient && !sansTitre);
  const cadre = useAuDessusDuClavier();

  const changer = (s: string) => {
    setTexte(s);
    retenirBrouillon(cle, cible, s === depart ? null : s);
  };
  const finir = () => {
    if (!pret) return;
    retenirBrouillon(cle, cible, null);
    if (inchange) onAnnuler();
    else onEcrire(aEcrire(album, cible, texte, face));
  };

  // Le clavier ne monte que si le champ prend le focus dans le geste même qui
  // ouvre l'écran : avant la peinture, donc, pas après.
  useLayoutEffect(() => {
    const el = champ.current;
    if (!el) return;
    el.focus({ preventScroll: true });
    el.setSelectionRange(el.value.length, el.value.length);
  }, []);
  // Le champ grandit avec son texte ; la feuille de style le borne.
  useLayoutEffect(() => {
    const el = champ.current;
    if (!el) return;
    el.style.height = "auto";
    el.style.height = `${el.scrollHeight + 2}px`;
  }, [texte, cadre.height]);

  // Ce que la police du livre ne sait pas écrire s'imprimerait « ? ».
  const [absents, setAbsents] = useState<string[]>([]);
  useEffect(() => {
    let vivant = true;
    const m = window.setTimeout(() => {
      policeAbsents(ecrireTexte(album, cible, texte)).then(
        (l) => vivant && setAbsents(l.filter((c) => texte.includes(c))),
        () => {},
      );
    }, 250);
    return () => {
      vivant = false;
      window.clearTimeout(m);
    };
  }, [album, texte]);

  const vu = useDeferredValue(texte);
  const essai = useMemo(
    () => ecrireTexte(album, cible, aEcrire(album, cible, vu, face)),
    [album, cible, vu, face],
  );
  const mention =
    cible.quoi === "legende" ? album.spreads[cible.planche]?.slots[cible.cell]?.mention : undefined;
  const famille =
    cible.quoi === "titre" || cible.quoi === "chapitre"
      ? face.titres
      : cible.quoi === "quatrieme"
        ? face.quatrieme
        : undefined;
  const nom = t(`texte.${cible.quoi}`);

  return (
    <div className="iphone-texte" style={cadre} role="group" aria-label={nom}>
      <Ecran
        gauche={
          <button
            className="iphone-nav-bouton"
            onClick={() => {
              retenirBrouillon(cle, cible, null);
              onAnnuler();
            }}
          >
            {t("iphone.annuler")}
          </button>
        }
        titre={nom}
        droite={
          <button className="iphone-nav-bouton iphone-nav-ok" disabled={!pret} onClick={finir}>
            {t("retouche.ok")}
          </button>
        }
        bas={
          <>
            <label className="iphone-texte-ou" htmlFor="iphone-texte-champ">
              {cible.quoi === "legende"
                ? t("texte.legende.ou", { n: cible.cell + 1, planche: cible.planche + 1 })
                : cible.quoi === "chapitre"
                  ? t("texte.chapitre.ou", { planche: cible.planche + 1 })
                  : t(`texte.${cible.quoi}.ou`)}
            </label>
            <textarea
              id="iphone-texte-champ"
              ref={champ}
              className={surPlusieursLignes(cible) ? "long" : undefined}
              dir="auto"
              rows={1}
              value={texte}
              style={{ fontFamily: pile(famille) }}
              enterKeyHint={surPlusieursLignes(cible) ? "enter" : "done"}
              autoCapitalize="sentences"
              aria-describedby="iphone-texte-place"
              aria-invalid={!pret || undefined}
              onChange={(e) => changer(e.target.value)}
              onKeyDown={(e) => {
                // La touche qui valide un mot proposé n'est pas « OK ».
                if (e.key !== "Enter" || e.nativeEvent.isComposing || surPlusieursLignes(cible)) return;
                e.preventDefault();
                finir();
              }}
            />
            <div id="iphone-texte-place" className="iphone-texte-place">
              {!v.tient ? (
                <p className="iphone-texte-trop">
                  {t(surPlusieursLignes(cible) ? "texte.trop.page" : "texte.trop", {
                    dehors: couperAuMilieu(v.dehors.trim().replace(/\s+/g, " "), 40),
                  })}
                </p>
              ) : sansTitre ? (
                <p className="iphone-texte-trop">{t("texte.titre.vide")}</p>
              ) : (
                v.reste !== null && (
                  <p className="iphone-doux">
                    {vide
                      ? t("texte.place", { n: v.reste })
                      : v.reste < 2
                        ? t("texte.reste.zero")
                        : t("texte.reste", { n: v.reste })}
                  </p>
                )
              )}
              {mention && !vide && !nettoyer(cible, texte).endsWith(mention) && (
                <p className="iphone-doux">{t("texte.mention", { mention })}</p>
              )}
              {absents.length > 0 && (
                <p className="iphone-texte-trop">
                  {t("texte.absents", { signes: absents.slice(0, 6).join(" ") })}
                </p>
              )}
            </div>
            {!v.tient && (
              <button
                className="iphone-second"
                onClick={() => {
                  changer(faireTenir(album, cible, texte, face));
                  champ.current?.focus({ preventScroll: true });
                }}
              >
                {t("texte.garder")}
              </button>
            )}
            {/* Le changement d'état se dit ; chaque lettre, non. */}
            <div role="status" className="sr-seul">
              {!v.tient ? t("texte.trop.dit") : ""}
            </div>
          </>
        }
      >
        <Contenir rapport={rapportDe(album, cible)}>
          {(largeur) =>
            cible.quoi === "titre" || cible.quoi === "sousTitre" ? (
              <ApercuPremiere album={essai} face={face} />
            ) : cible.quoi === "quatrieme" ? (
              <ApercuQuatrieme album={essai} face={face} />
            ) : (
              <ApercuPlanche album={essai} cible={cible} largeur={largeur} titres={face.titres} />
            )
          }
        </Contenir>
      </Ecran>
    </div>
  );
}

function rapportDe(album: Album, c: Cible): number {
  if (c.quoi === "titre" || c.quoi === "sousTitre" || c.quoi === "quatrieme")
    return album.trim_mm.w / album.trim_mm.h;
  const g = spreadGeometry(album);
  return g.w / g.h;
}

/** Le plus grand cadre de ce rapport qui tient dans la place laissée. */
function Contenir({
  rapport,
  children,
}: {
  rapport: number;
  children: (largeur: number) => ReactNode;
}) {
  const boite = useRef<HTMLDivElement>(null);
  const [largeur, setLargeur] = useState(0);
  useLayoutEffect(() => {
    const el = boite.current;
    if (!el) return;
    const mesurer = () => setLargeur(Math.floor(Math.min(el.clientWidth, el.clientHeight * rapport)));
    mesurer();
    const ro = new ResizeObserver(mesurer);
    ro.observe(el);
    return () => ro.disconnect();
  }, [rapport]);
  return (
    <div ref={boite} className="iphone-texte-vue" aria-hidden="true">
      {/* En dessous, on n'y lit plus rien : la place est au champ. */}
      {largeur >= 60 && (
        <div className="iphone-texte-page" style={{ width: largeur, height: largeur / rapport }}>
          {children(largeur)}
        </div>
      )}
    </div>
  );
}

function ApercuPlanche({
  album,
  cible,
  largeur,
  titres,
}: {
  album: Album;
  cible: Cible;
  largeur: number;
  titres?: string;
}) {
  const canvas = useRef<HTMLCanvasElement | null>(null);
  const planche = "planche" in cible ? cible.planche : 0;
  const geom = useMemo(() => spreadGeometry(album), [album]);
  const spread = album.spreads[planche];
  const scene = useMemo(
    () => substituer(sceneOf(spread, geom, measureMm, titres)),
    [spread, geom, titres],
  );
  const r = cible.quoi === "legende" ? emprises(album, planche, geom)[cible.cell] : null;
  const pc = (v: number, total: number) => `${(v / total) * 100}%`;
  return (
    <>
      <SceneCanvas scene={scene} geom={geom} mm={largeur / geom.w} canvasRef={canvas} />
      <span className="iphone-retouche-pli" />
      {r && (
        <span
          className="iphone-texte-case"
          style={{
            left: pc(r.x, geom.w),
            top: pc(r.y, geom.h),
            width: pc(r.w, geom.w),
            height: pc(r.h, geom.h),
          }}
        />
      )}
    </>
  );
}
