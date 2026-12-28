// Les prises d'une photo dans sa case : quatre coins qui la rétrécissent, et,
// dès qu'elle ne remplit plus sa case, une poignée qui l'y déplace. Le reste de
// la photo garde son geste, qui la recadre : ce calque ne prend le pointeur
// que sous ses poignées.
//
// Du DOM au-dessus des deux rendus, comme `ObjetLibreCalque`, et la même
// règle : un geste, un pas d'annulation. Les comptes sont dans `cadre.ts`.

import { useEffect, useRef, useState } from "react";
import type { Rect } from "./album";
import {
  COINS,
  deplacerCadre,
  fenetre,
  taillerCadre,
  tailleDuCadre,
  tailleMin,
  tirerCoin,
  type Cadre,
  type Coin,
} from "./cadre";
import { t } from "./i18n";
import { angleEcran, centre, tourner, versRepereCase } from "./scene";

/** Un pas de flèche, en part de case ; ⇧ en fait cinq. */
export const PAS = 0.01;

export function CadreCalque({
  rect,
  angle = 0,
  cadre,
  mm,
  vue,
  tactile = false,
  onPrendre,
  onDraft,
  onFin,
}: {
  /** La case entière, en millimètres depuis le coin haut gauche du parent. */
  rect: Rect;
  /** L'angle de la case, sens du moteur. */
  angle?: number;
  /** La place montrée : la posée, ou celle du geste. */
  cadre: Cadre | null;
  /** Un millimètre en pixels. */
  mm: number;
  /** Ce que l'écran montre du parent : une photo à fond perdu a ses coins
   *  au-delà de la coupe, ses poignées restent en deçà. */
  vue: Rect;
  /** Au doigt : des prises de 44 points, dans le style de celles des ajouts. */
  tactile?: boolean;
  /** Faux : un autre geste est en cours, celui-ci ne démarre pas. */
  onPrendre?: () => boolean;
  onDraft: (c: Cadre | null) => void;
  /** Le geste a fini sur cette place ; `undefined` : il n'a pas eu lieu. */
  onFin: (c: Cadre | null | undefined) => void;
}) {
  const geste = useRef<{
    id: number;
    coin: Coin | null;
    x: number;
    y: number;
    depart: Cadre | null;
    /** La dernière place calculée : c'est elle qu'on écrit, la prop peut être
     *  d'une image en retard. */
    dernier: Cadre | null | undefined;
  } | null>(null);
  const [tenu, setTenu] = useState(false);
  const finir = useRef(onFin);
  finir.current = onFin;

  // Un appel, un changement d'app, une page tournée au clavier : le geste n'a
  // pas fini, il n'a pas eu lieu.
  useEffect(() => {
    const abandonner = () => {
      if (!geste.current) return;
      geste.current = null;
      setTenu(false);
      finir.current(undefined);
    };
    const cache = () => document.hidden && abandonner();
    window.addEventListener("blur", abandonner);
    window.addEventListener("resize", abandonner);
    document.addEventListener("visibilitychange", cache);
    return () => {
      window.removeEventListener("blur", abandonner);
      window.removeEventListener("resize", abandonner);
      document.removeEventListener("visibilitychange", cache);
      abandonner();
    };
  }, []);

  const prendre = (coin: Coin | null) => (e: React.PointerEvent) => {
    e.stopPropagation();
    if (e.button !== 0 || geste.current || onPrendre?.() === false) return;
    e.currentTarget.setPointerCapture(e.pointerId);
    geste.current = { id: e.pointerId, coin, x: e.clientX, y: e.clientY, depart: cadre, dernier: undefined };
    setTenu(true);
  };
  const suivre = (e: React.PointerEvent) => {
    const g = geste.current;
    if (!g || g.id !== e.pointerId) return;
    const [px, py] = [e.clientX - g.x, e.clientY - g.y];
    if (g.dernier === undefined && Math.abs(px) + Math.abs(py) < 3) return;
    const { dx, dy } = versRepereCase(px / mm, py / mm, angle);
    const suivant = g.coin
      ? tirerCoin(g.depart, g.coin, dx, dy, rect.w, rect.h)
      : g.depart && deplacerCadre(g.depart, dx, dy, rect.w, rect.h);
    g.dernier = suivant;
    onDraft(suivant);
  };
  const lacher = (e: React.PointerEvent) => {
    const g = geste.current;
    if (!g || g.id !== e.pointerId) return;
    geste.current = null;
    setTenu(false);
    onFin(e.type === "pointercancel" ? undefined : g.dernier);
  };
  const main = (coin: Coin | null) => ({
    onPointerDown: prendre(coin),
    onPointerMove: suivre,
    onPointerUp: lacher,
    onPointerCancel: lacher,
  });

  const f = fenetre(rect, angle, cadre);
  const c = centre(f);
  /** Un point du repère de la photo, en pixels du parent, tenu en vue. */
  const poser = (x: number, y: number, marge: number) => {
    const p = tourner({ x, y }, c, angle);
    const tenir = (v: number, a: number, l: number) =>
      Math.min(Math.max(v * mm, a * mm + marge), (a + l) * mm - marge);
    return { left: tenir(p.x, vue.x, vue.w), top: tenir(p.y, vue.y, vue.h) };
  };
  const marge = tactile ? 22 : 7;
  const coin = (k: Coin) =>
    poser(
      k === "hg" || k === "bg" ? f.x : f.x + f.w,
      k === "hg" || k === "hd" ? f.y : f.y + f.h,
      marge,
    );
  // La poignée de déplacement : à cheval sur le bord haut à la souris. Au
  // doigt elle sort de la photo, dessus ou dessous, pour ne pas recouvrir
  // deux coins d'une petite photo.
  const ecart = tactile ? 40 / mm : 0;
  const dessus = !tactile || (f.y - ecart) * mm - 22 >= vue.y * mm;
  const deplacement = poser(c.x, dessus ? f.y - ecart : f.y + f.h + ecart, tactile ? 22 : 11);

  const boite = (r: Rect, classe: string) => (
    <span
      className={classe}
      style={{
        left: r.x * mm,
        top: r.y * mm,
        width: r.w * mm,
        height: r.h * mm,
        transform: angle === 0 ? undefined : `rotate(${angleEcran(angle)}deg)`,
      }}
    />
  );

  return (
    <div
      className={"cadre-calque" + (tactile ? " tactile" : "") + (tenu ? " tenu" : "")}
      onClick={(e) => e.stopPropagation()}
      onDoubleClick={(e) => e.stopPropagation()}
    >
      {(cadre || tenu) && boite(rect, "cadre-case")}
      {!tactile && boite(f, "cadre-photo")}
      {COINS.map((k) => (
        // La glissière de taille porte le nom et le clavier : quatre arrêts
        // de plus n'apprendraient rien à VoiceOver.
        <span key={k} className={`cadre-prise cadre-prise-${k}`} style={coin(k)} {...main(k)} />
      ))}
      {cadre && (
        <button
          type="button"
          className="cadre-prise cadre-deplacer"
          style={deplacement}
          aria-label={t("cadre.deplacer")}
          title={t("cadre.deplacer")}
          // VoiceOver au doigt a des boutons de pas (`Recadrage`) : il ne
          // glisse pas, et une poignée qu'on touche ne ferait rien.
          aria-hidden={tactile || undefined}
          tabIndex={tactile ? -1 : undefined}
          {...main(null)}
          onKeyDown={(e) => {
            const sens = FLECHES[e.key];
            if (!sens || e.altKey || e.metaKey || e.ctrlKey) return;
            e.preventDefault();
            // La flèche déplace la photo : elle ne tourne pas aussi la page.
            e.stopPropagation();
            const n = PAS * (e.shiftKey ? 5 : 1);
            onFin(
              deplacerCadre(cadre, sens[0] * n * rect.w, sens[1] * n * rect.h, rect.w, rect.h, 0),
            );
          }}
        >
          <svg viewBox="0 0 16 16" width="14" height="14" aria-hidden="true">
            <path
              d="M8 1.5v13M1.5 8h13M6 3.5l2-2 2 2M6 12.5l2 2 2-2M3.5 6l-2 2 2 2M12.5 6l2 2-2 2"
              fill="none"
              stroke="currentColor"
              strokeWidth="1.4"
            />
          </svg>
        </button>
      )}
    </div>
  );
}

const FLECHES: Record<string, [number, number]> = {
  ArrowLeft: [-1, 0],
  ArrowRight: [1, 0],
  ArrowUp: [0, -1],
  ArrowDown: [0, 1],
};

/** La taille de la photo dans sa case, sans viser un coin : une glissière et
 *  le retour à la case entière. */
export function TailleDansCase({
  cadre,
  pose,
  w,
  h,
  nom,
  onDraft,
  onFin,
}: {
  /** La place montrée, geste compris. */
  cadre: Cadre | null;
  /** La place écrite dans l'album : celle d'où part la glissière. */
  pose: Cadre | null;
  /** La case, en millimètres. */
  w: number;
  h: number;
  nom?: string;
  onDraft: (c: Cadre | null) => void;
  onFin: (c: Cadre | null | undefined) => void;
}) {
  const enMain = useRef(false);
  const dernier = useRef<Cadre | null | undefined>(undefined);
  const finir = useRef(onFin);
  finir.current = onFin;
  useEffect(
    () => () => {
      if (enMain.current) finir.current(undefined);
    },
    [],
  );
  const min = tailleMin(w, h);
  // Une case à la taille du minimum : rien à rétrécir.
  if (min >= 100) return null;
  const taille = tailleDuCadre(cadre, w, h);
  const lacher = (ecrire: boolean) => {
    if (!enMain.current) return;
    enMain.current = false;
    onFin(ecrire ? dernier.current : undefined);
  };
  return (
    <span className="reglage-bloc cadre-taille">
      <label className="reglage-champ">
        <span className="reglage-libelle">{nom ?? t("cadre.taille")}</span>
        <input
          type="range"
          min={min}
          max={100}
          step={1}
          value={taille}
          aria-label={nom ?? t("cadre.taille.nom")}
          aria-valuetext={t("cadre.taille.valeur", { n: taille })}
          onPointerDown={() => {
            enMain.current = true;
            dernier.current = undefined;
          }}
          onChange={(e) => {
            const c = taillerCadre(pose, Number(e.target.value), w, h);
            // Au clavier rien ne se relâche : chaque pas s'écrit.
            if (!enMain.current) return onFin(c);
            dernier.current = c;
            onDraft(c);
          }}
          onPointerUp={() => lacher(true)}
          onPointerCancel={() => lacher(false)}
        />
        <output className="reglage-valeur typed">{t("cadre.taille.valeur", { n: taille })}</output>
      </label>
      {pose && (
        <button type="button" className="link reglage-rendre" onClick={() => onFin(null)}>
          {t("cadre.origine")}
        </button>
      )}
    </span>
  );
}
