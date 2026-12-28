// Les prises d'une photo sur sa page : quatre coins pour sa taille, une poignée
// pour la déplacer au clavier, un bouton pour la recadrer. Le corps de la photo
// n'est pas ici : `saisirPhoto.ts` le déplace, dans les deux rendus.
//
// Du DOM au-dessus des deux rendus, comme `ObjetLibreCalque`, et la même
// règle : un geste, un pas d'annulation. Les comptes sont dans `cadre.ts`.

import { useEffect, useRef, useState } from "react";
import type { Rect } from "./album";
import {
  COINS,
  deplacerCadre,
  fenetre,
  reperesTouches,
  SANS_REPERES,
  taillerCadre,
  tailleDuCadre,
  tailleMax,
  tailleMin,
  tirerCoin,
  type Cadre,
  type Coin,
  type Lieu,
  type Reperes,
} from "./cadre";
import { cheminSvg, traceDe, type Contour } from "./contour";
import { t } from "./i18n";
import { angleEcran, centre, tourner } from "./scene";

/** Un pas de flèche, en millimètres ; ⇧ en fait cinq. */
export const PAS_MM = 1;

export function CadreCalque({
  lieu,
  reperes = SANS_REPERES,
  contour = null,
  cadre,
  enGeste = false,
  mm,
  vue,
  tactile = false,
  poignee = true,
  recadre = false,
  onRecadrer,
  onPrendre,
  onDraft,
  onFin,
}: {
  /** La case, son angle et sa page, en millimètres depuis le coin haut gauche
   *  du parent. */
  lieu: Lieu;
  /** Ce qui attire la photo. */
  reperes?: Reperes;
  /** La forme de la photo : le trait la suit. */
  contour?: Contour | null;
  /** La place montrée : la posée, ou celle du geste. */
  cadre: Cadre | null;
  /** Une main tient la photo, ici ou ailleurs : les repères touchés se tracent. */
  enGeste?: boolean;
  /** Un millimètre en pixels. */
  mm: number;
  /** Ce que l'écran montre du parent : une photo à fond perdu a ses coins
   *  au-delà de la coupe, ses poignées restent en deçà. */
  vue: Rect;
  /** Au doigt : des prises de 44 points, dans le style de celles des ajouts. */
  tactile?: boolean;
  /** La poignée de déplacement : inutile quand le corps de la photo la vaut et
   *  que le clavier a d'autres boutons, ou quand la photo tient sa page. */
  poignee?: boolean;
  /** La photo se recadre : ses prises de taille se retirent. */
  recadre?: boolean;
  /** Entrer dans le recadrage, ou en sortir. */
  onRecadrer?: () => void;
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
    const suivant = g.coin
      ? tirerCoin(g.depart, g.coin, px / mm, py / mm, lieu, reperes)
      : deplacerCadre(g.depart, px / mm, py / mm, lieu, reperes);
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

  const { rect, angle, page } = lieu;
  const f = fenetre(cadre, lieu);
  const c = centre(f);
  /** Un point du repère de la photo, en pixels du parent, tenu en vue. */
  const poser = (x: number, y: number, marge: number) => {
    const p = tourner({ x, y }, c, angle);
    const tenir = (v: number, a: number, l: number) =>
      Math.min(Math.max(v * mm, a * mm + marge), (a + l) * mm - marge);
    return { left: tenir(p.x, vue.x, vue.w), top: tenir(p.y, vue.y, vue.h) };
  };
  const marge = tactile ? 22 : 7;
  // Au doigt, les prises d'une petite photo s'écartent d'elle : il reste de quoi
  // la prendre au milieu.
  const recul = (cote: number) => (tactile ? Math.max(0, (88 - cote * mm) / 2) / mm : 0);
  const [rx, ry] = [recul(f.w), recul(f.h)];
  const coin = (k: Coin) =>
    poser(
      k === "hg" || k === "bg" ? f.x - rx : f.x + f.w + rx,
      k === "hg" || k === "hd" ? f.y - ry : f.y + f.h + ry,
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

  const touches = tenu || enGeste ? reperesTouches(cadre, lieu, reperes) : { x: [], y: [] };

  return (
    <div
      className={
        "cadre-calque" +
        (tactile ? " tactile" : "") +
        (tenu ? " tenu" : "") +
        (recadre ? " recadre" : "")
      }
      onClick={(e) => e.stopPropagation()}
      onDoubleClick={(e) => e.stopPropagation()}
    >
      {(cadre || tenu) && boite(rect, "cadre-case")}
      {!tactile &&
        (contour ? (
          <svg
            className="cadre-photo decoupee"
            viewBox={`0 0 ${f.w} ${f.h}`}
            style={{
              left: f.x * mm,
              top: f.y * mm,
              width: f.w * mm,
              height: f.h * mm,
              transform: angle === 0 ? undefined : `rotate(${angleEcran(angle)}deg)`,
            }}
            aria-hidden="true"
          >
            <path d={cheminSvg(traceDe(contour, { x: 0, y: 0, w: f.w, h: f.h }))} />
          </svg>
        ) : (
          boite(f, "cadre-photo")
        ))}
      {touches.x.map((x) => (
        <span
          key={`x${x}`}
          className="cadre-repere"
          style={{ left: x * mm, top: page.y * mm, height: page.h * mm, width: 1 }}
        />
      ))}
      {touches.y.map((y) => (
        <span
          key={`y${y}`}
          className="cadre-repere"
          style={{ top: y * mm, left: page.x * mm, width: page.w * mm, height: 1 }}
        />
      ))}
      {!recadre && COINS.map((k) => (
        // La glissière de taille porte le nom et le clavier : quatre arrêts
        // de plus n'apprendraient rien à VoiceOver.
        <span key={k} className={`cadre-prise cadre-prise-${k}`} style={coin(k)} {...main(k)} />
      ))}
      {poignee && !recadre && (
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
            const n = PAS_MM * (e.shiftKey ? 5 : 1);
            onFin(deplacerCadre(cadre, sens[0] * n, sens[1] * n, lieu));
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
      {onRecadrer && (
        <button
          type="button"
          className="cadre-prise cadre-recadrer"
          style={poser(c.x, f.y + f.h, 11)}
          aria-label={t("retouche.recadrer")}
          title={t(recadre ? "cadre.recadrer.fini" : "retouche.recadrer")}
          aria-pressed={recadre}
          onPointerDown={(e) => e.stopPropagation()}
          onClick={onRecadrer}
        >
          <svg viewBox="0 0 16 16" width="14" height="14" aria-hidden="true">
            <path
              d="M4.5 1.5v10h10M1.5 4.5h10v10"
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

/** La taille de la photo sans viser un coin, et le retour à sa place d'origine. */
export function TailleDansCase({
  cadre,
  pose,
  lieu,
  nom,
  onDraft,
  onFin,
}: {
  /** La place montrée, geste compris. */
  cadre: Cadre | null;
  /** La place écrite dans l'album : celle d'où part la glissière. */
  pose: Cadre | null;
  lieu: Lieu;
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
  const [min, max] = [tailleMin(lieu), tailleMax(lieu)];
  // Une case à la taille du minimum, sur une surface qui est la sienne.
  if (min >= max) return null;
  const taille = tailleDuCadre(cadre, lieu);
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
          max={max}
          step={1}
          value={taille}
          aria-label={nom ?? t("cadre.taille.nom")}
          aria-valuetext={t("cadre.taille.valeur", { n: taille })}
          onPointerDown={() => {
            enMain.current = true;
            dernier.current = undefined;
          }}
          onChange={(e) => {
            const c = taillerCadre(pose, Number(e.target.value), lieu);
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
