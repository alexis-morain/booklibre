// Recadrer au doigt (i4b, maquette 4c) : la case ne bouge pas, la photo passe
// dessous. Une photo de couverture y change aussi de taille ; celle d'une
// planche le fait sur sa page (`RetoucheView`). Rien ne s'écrit avant « OK »,
// qui fait un seul pas d'annulation.

import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import { cropWindow, imageSpan, ZOOM_MAX, ZOOM_MIN, type Rect, type Slot } from "./album";
import { detectedFocal } from "./bridge";
import { t } from "./i18n";
import { Ecran } from "./IphoneView";
import { filtreDe, useReglages } from "./reglages";
import { glisser, memeCadre, ramener, zoomer, type Cadre } from "./retouche";
import { useVignette } from "./useVignette";
import { borner, deplacerCadre, fenetre, surface, type Cadre as Place } from "./cadre";
import { CadreCalque, PAS_MM, TailleDansCase } from "./CadreCalque";

/** Un pas de VoiceOver : un dixième de la case. */
const PAS = 0.1;

export function Recadrage({
  slot,
  rect: caseEntiere,
  placeFixe = false,
  onAnnuler,
  onOk,
}: {
  slot: Slot;
  /** La case entière, en millimètres. Penchée sur la planche, elle se redresse ici :
   *  le doigt pousse droit. */
  rect: Rect;
  /** La photo garde sa place et sa taille : on ne fait que la recadrer. */
  placeFixe?: boolean;
  onAnnuler: () => void;
  /** Le cadrage, et la place de la photo dans sa case (`null` : pleine). */
  onOk: (c: Cadre, place: Place | null) => void;
}) {
  useReglages();
  const url = useVignette(slot.src);
  const depart: Cadre = { focal: slot.focal, zoom: slot.zoom ?? 1 };
  const [cadre, setCadre] = useState<Cadre>(depart);
  const entiere: Rect = { x: 0, y: 0, w: caseEntiere.w, h: caseEntiere.h };
  const lieu = surface(entiere);
  const placeDepart = borner(slot.cadre, lieu);
  const [posee, setPosee] = useState<Place | null>(placeDepart);
  /** `undefined` : aucun geste de taille en cours. */
  const [enGeste, setEnGeste] = useState<Place | null | undefined>(undefined);
  const placee = enGeste === undefined ? posee : enGeste;
  /** Un coin ou la poignée est tenu : la photo ne se recadre pas dessous. */
  const prise = useRef(false);
  const finirPlace = (c: Place | null | undefined) => {
    prise.current = false;
    if (c !== undefined) setPosee(c);
    setEnGeste(undefined);
  };
  /** Ce que la photo remplit : tout le recadrage se compte dedans. */
  const rect = fenetre(placee, lieu);
  const cadreRef = useRef(cadre);
  cadreRef.current = cadre;
  const [taille, setTaille] = useState<{ w: number; h: number } | null>(null);
  const scene = useRef<HTMLDivElement>(null);
  const [place, setPlace] = useState({ w: 0, h: 0 });

  useLayoutEffect(() => {
    const el = scene.current;
    if (!el) return;
    const mesurer = () => setPlace({ w: el.clientWidth, h: el.clientHeight });
    mesurer();
    const ro = new ResizeObserver(mesurer);
    ro.observe(el);
    return () => ro.disconnect();
  }, []);

  // ---- les doigts ----
  const doigts = useRef(new Map<number, { x: number; y: number }>());
  /** Le cadre d'avant le geste : ce qu'un geste coupé rend. */
  const avant = useRef<Cadre | null>(null);

  /** Avance à chaque réglage : un cadrage automatique qui répond après l'un
   *  d'eux arrive trop tard. */
  const reglage = useRef(0);
  /** Où il en était quand le doigt s'est posé : un geste coupé n'a pas eu lieu. */
  const reglageAvant = useRef(0);
  /** Un numéro ne resert jamais, même après un geste coupé. */
  const serie = useRef(0);
  const avancer = () => (reglage.current = ++serie.current);
  // L'écran en remplace un autre : son titre prend le focus.
  const racine = useRef<HTMLDivElement>(null);
  useEffect(() => {
    racine.current?.focus({ preventScroll: true });
    return () => {
      reglage.current = -1;
    };
  }, []);

  const abandonner = useCallback(() => {
    if (avant.current) {
      setCadre(avant.current);
      reglage.current = reglageAvant.current;
    }
    avant.current = null;
    doigts.current.clear();
  }, []);

  // Un appel, un changement d'app : le geste n'a pas fini, il n'a pas eu lieu.
  useEffect(() => {
    const cache = () => document.hidden && abandonner();
    document.addEventListener("visibilitychange", cache);
    window.addEventListener("blur", abandonner);
    window.addEventListener("resize", abandonner);
    return () => {
      document.removeEventListener("visibilitychange", cache);
      window.removeEventListener("blur", abandonner);
      window.removeEventListener("resize", abandonner);
    };
  }, [abandonner]);

  const mm =
    place.w > 0 && place.h > 0
      ? Math.min((place.w * 0.8) / entiere.w, (place.h * 0.8) / entiere.h)
      : 0;

  const pousser = (dxMm: number, dyMm: number) => {
    if (!taille) return;
    avancer();
    setCadre((c) => {
      const ici = ramener(c, rect, taille.w, taille.h);
      return ramener(glisser(ici, rect, taille.w, taille.h, dxMm, dyMm), rect, taille.w, taille.h);
    });
  };

  const poser = (e: React.PointerEvent<HTMLDivElement>) => {
    if (e.pointerType === "mouse" && e.button !== 0) return;
    if (prise.current || doigts.current.size >= 2) return;
    if (doigts.current.size === 0) {
      avant.current = cadreRef.current;
      reglageAvant.current = reglage.current;
    }
    e.currentTarget.setPointerCapture(e.pointerId);
    doigts.current.set(e.pointerId, { x: e.clientX, y: e.clientY });
  };
  const bouger = (e: React.PointerEvent) => {
    const ancien = doigts.current.get(e.pointerId);
    if (!ancien || mm <= 0) return;
    const la = { x: e.clientX, y: e.clientY };
    const autre = [...doigts.current].find(([id]) => id !== e.pointerId)?.[1];
    doigts.current.set(e.pointerId, la);
    // Sans la photo, rien à régler : ni le cadre, ni son zoom.
    if (!taille) return;
    if (!autre) {
      pousser((la.x - ancien.x) / mm, (la.y - ancien.y) / mm);
      return;
    }
    // Deux doigts : l'écart agrandit, le milieu déplace.
    const ecart = (p: { x: number; y: number }) => Math.hypot(p.x - autre.x, p.y - autre.y);
    const f = ecart(la) / Math.max(1, ecart(ancien));
    setCadre((c) => zoomer(c, f));
    pousser((la.x - ancien.x) / 2 / mm, (la.y - ancien.y) / 2 / mm);
  };
  const lever = (e: React.PointerEvent) => {
    doigts.current.delete(e.pointerId);
    if (doigts.current.size === 0) avant.current = null;
  };

  // ---- le dessin ----
  let image: React.CSSProperties | undefined;
  if (taille && mm > 0) {
    const s = imageSpan(rect, taille.w, taille.h, cadre.zoom);
    const [x0, y0] = cropWindow(rect, taille.w, taille.h, cadre.focal, cadre.zoom);
    image = {
      width: s.x * mm,
      height: s.y * mm,
      left: -(x0 / taille.w) * s.x * mm,
      top: -(y0 / taille.h) * s.y * mm,
      filter: filtreDe(slot.src),
    };
  }

  const auto = () => {
    const demande = avancer();
    void detectedFocal(slot.src)
      .catch(() => [0.5, 0.42] as [number, number])
      .then((focal) => {
        const cadre = { focal, zoom: 1 };
        // Un doigt est posé : s'il est coupé, on revient au cadrage demandé.
        if (avant.current && reglageAvant.current === demande) avant.current = cadre;
        if (reglage.current === demande) setCadre(cadre);
      });
  };

  const placer = (x: number, y: number) =>
    setPosee((p) => p && deplacerCadre(p, x * PAS_MM * 5, y * PAS_MM * 5, lieu));
  const pas = (x: number, y: number) => pousser(x * rect.w * PAS, y * rect.h * PAS);

  return (
    <div
      ref={racine}
      className="iphone-recadrage"
      role="group"
      aria-label={t("retouche.recadrer")}
      tabIndex={-1}
    >
      <Ecran
        gauche={
          <button className="iphone-nav-bouton" onClick={onAnnuler}>
            {t("iphone.annuler")}
          </button>
        }
        titre={t("retouche.recadrer")}
        droite={
          <button
            className="iphone-nav-bouton iphone-nav-ok"
            onClick={() =>
              memeCadre(cadre, depart) && String(posee) === String(placeDepart)
                ? onAnnuler()
                : onOk(cadre, posee)
            }
          >
            {t("retouche.ok")}
          </button>
        }
        bas={
          <div className="iphone-recadrage-bas">
            <p>{t(placeFixe ? "retouche.recadrer.aide.planche" : "retouche.recadrer.aide")}</p>
            {!placeFixe && (
              <TailleDansCase
                cadre={placee}
                pose={posee}
                lieu={lieu}
                onDraft={setEnGeste}
                onFin={finirPlace}
              />
            )}
            <div className="iphone-recadrage-boutons">
              <button
                onClick={() => {
                  avancer();
                  setCadre((c) => ({ ...c, focal: [0.5, 0.5] }));
                }}
              >
                {t("retouche.recadrer.centrer")}
              </button>
              <button onClick={auto}>{t("retouche.recadrer.auto")}</button>
            </div>
          </div>
        }
      >
        <div
          ref={scene}
          className="iphone-recadrage-scene"
          onPointerDown={poser}
          onPointerMove={bouger}
          onPointerUp={lever}
          onPointerCancel={abandonner}
        >
          <div style={{ position: "relative", width: entiere.w * mm, height: entiere.h * mm }}>
            <div
              className="iphone-recadrage-case"
              style={{ left: rect.x * mm, top: rect.y * mm, width: rect.w * mm, height: rect.h * mm }}
            >
              {url && (
                <>
                  <img
                    className="dehors"
                    src={url}
                    alt=""
                    draggable={false}
                    style={image}
                    onLoad={(e) =>
                      setTaille({
                        w: e.currentTarget.naturalWidth,
                        h: e.currentTarget.naturalHeight,
                      })
                    }
                  />
                  <span className="dedans" aria-hidden="true">
                    <img src={url} alt="" draggable={false} style={image} />
                  </span>
                </>
              )}
              <span className="tiers" aria-hidden="true" />
              {/* Un vrai curseur : VoiceOver l'augmente et le diminue d'un
                  balayage, ce qu'un rôle posé sur l'image ne garantit pas. */}
              <input
                className="iphone-recadrage-zoom"
                type="range"
                min={ZOOM_MIN * 100}
                max={ZOOM_MAX * 100}
                step={10}
                value={Math.round(cadre.zoom * 100)}
                aria-label={t("retouche.recadrer.zoom")}
                aria-valuetext={t("retouche.recadrer.zoom.valeur", {
                  n: Math.round(cadre.zoom * 100),
                })}
                onChange={(e) => {
                  const zoom = Number(e.target.value) / 100;
                  avancer();
                  setCadre((c) => ({ ...c, zoom }));
                }}
              />
            </div>
            {mm > 0 && !placeFixe && (
              <CadreCalque
                tactile
                lieu={lieu}
                cadre={placee}
                poignee={placee !== null}
                mm={mm}
                vue={{
                  x: (entiere.w - place.w / mm) / 2,
                  y: (entiere.h - place.h / mm) / 2,
                  w: place.w / mm,
                  h: place.h / mm,
                }}
                onPrendre={() => (prise.current = doigts.current.size === 0)}
                onDraft={setEnGeste}
                onFin={finirPlace}
              />
            )}
          </div>
        </div>
        <div className="iphone-recadrage-pas">
          <button onClick={() => pas(-1, 0)}>{t("retouche.recadrer.gauche")}</button>
          <button onClick={() => pas(1, 0)}>{t("retouche.recadrer.droite")}</button>
          <button onClick={() => pas(0, -1)}>{t("retouche.recadrer.haut")}</button>
          <button onClick={() => pas(0, 1)}>{t("retouche.recadrer.bas")}</button>
          {posee && (
            <>
              <button onClick={() => placer(-1, 0)}>{t("cadre.pas.gauche")}</button>
              <button onClick={() => placer(1, 0)}>{t("cadre.pas.droite")}</button>
              <button onClick={() => placer(0, -1)}>{t("cadre.pas.haut")}</button>
              <button onClick={() => placer(0, 1)}>{t("cadre.pas.bas")}</button>
            </>
          )}
        </div>
      </Ecran>
    </div>
  );
}
