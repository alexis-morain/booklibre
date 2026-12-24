// Le feuilletage de l'iPhone (i4a) : une page à la fois debout, la double page
// couché. Ce qui s'affiche est l'image du PDF (`raster.ts`), jamais un second
// rendu de la planche. `liseuse.ts` décide (les vues, le balayage, le zoom),
// ce fichier suit le doigt et ne garde montées que les pages voisines.

import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import type { PointerEvent as PointeurReact, ReactNode } from "react";
import { coverSheet, slotsFor, spreadGeometry } from "./album";
import type { Album } from "./album";
import { chapitreDe, chapitres } from "./chapitres";
import type { Decoupe } from "./lecture";
import { decoupeAvant, partDe } from "./lecture";
import { barreEtat, orientationLibre } from "./bridge";
import { t } from "./i18n";
import { pagesDuLivre } from "./impression";
import {
  Calme,
  ECHELLE_DOUBLE,
  ECHELLE_MAX,
  SANS_ZOOM,
  lieuVu,
  pagesVues,
  pasDuBalayage,
  rangDe,
  rangSurLaRegle,
  resistance,
  retenir,
  vues,
  zoomerSur,
} from "./liseuse";
import type { Lieu, Zoom } from "./liseuse";
import { rasteriser, rasterPret } from "./raster";
import type { Raster } from "./raster";
import { legendeImprimee } from "./scene";

type Profil = Parameters<typeof coverSheet>[1];

/** Un toucher : moins de 10 points et de 300 ms. Deux touchers à moins de
 *  280 ms en font un double. */
const TOUCHER_PT = 10;
const TOUCHER_MS = 300;
const DOUBLE_MS = 280;
/** La netteté rendue sous un zoom ; au-delà, la mémoire coûte plus que l'œil
 *  n'y gagne. */
const NETTETE_MAX = 2.5;
/** L'écran a trois points par point ; la page à plat se tire à deux, la page
 *  agrandie à trois. */
const DENSITE_ZOOM = 3;
/** Plus de traits que cela ne se distinguent plus sur la largeur d'un iPhone. */
const TRAITS_MAX = 60;

/** Les photos et les mots d'une page, pour VoiceOver. */
export function decrirePage(album: Album, lieu: Lieu, debout: boolean): string {
  if (lieu.planche < 0) return t("iphone.lire.couverture.nom", { titre: album.title });
  const g = spreadGeometry(album);
  const planche = album.spreads[lieu.planche];
  const [n, suivante] = pagesVues(lieu, debout);
  const mots: string[] = [
    suivante === undefined
      ? t("iphone.lire.page.nom", { n })
      : t("iphone.lire.pages.nom", { a: n, b: suivante }),
  ];
  const chapitre = chapitreDe(chapitres(album), lieu.planche);
  if (chapitre) mots.push(chapitre.titre);
  const ici = (x: number) => !debout || x > g.w / 2 === (lieu.cote === "droite");
  const rects = slotsFor(planche.template, planche.slots.length, g);
  const cases = planche.slots.flatMap((slot, i) => {
    const r = rects[i];
    return r && ici(r.x + r.w / 2) ? [{ slot, r }] : [];
  });
  if (cases.length === 1) mots.push(t("iphone.photo"));
  if (cases.length > 1) mots.push(t("iphone.photos", { n: cases.length }));
  for (const { slot, r } of cases) {
    const legende = legendeImprimee(slot, r, g);
    if (legende) mots.push(t("iphone.lire.legende", { legende }));
  }
  if (planche.text) mots.push(planche.text);
  for (const o of planche.objets ?? []) {
    if (o.type === "texte" && ici(o.x + o.w / 2)) mots.push(o.texte);
  }
  if (mots.length === 1) mots.push(t("iphone.lire.vide"));
  return mots.join(", ");
}

/** Une page (debout), une double page (couché) ou l'avant de la couverture :
 *  une part de l'image du PDF, dessinée une fois. */
function Feuille({
  cle,
  quoi,
  page,
  largeurDuPdf,
  densite,
  decoupe,
  calme,
}: {
  cle: number;
  quoi: "album" | "couverture";
  page: number;
  /** La largeur CSS à tirer pour la page entière du PDF. */
  largeurDuPdf: number;
  densite?: number;
  decoupe: Decoupe;
  /** Dessiner bloque l'image suivante : on attend que la page ne bouge plus. */
  calme: Calme;
}) {
  const ref = useRef<HTMLCanvasElement>(null);
  const [panne, setPanne] = useState(false);
  const { x, y, w, h } = decoupe;
  useEffect(() => {
    let vivant = true;
    const canvas = ref.current;
    const montrer = (r: Raster) => {
      const ctx = canvas?.getContext("2d");
      if (!vivant || !canvas || !ctx) return;
      const p = partDe(r.source, { x, y, w, h });
      canvas.width = p.sw;
      canvas.height = p.sh;
      ctx.drawImage(r.source, p.sx, p.sy, p.sw, p.sh, 0, 0, p.sw, p.sh);
      setPanne(false);
    };
    const pret = rasterPret(quoi, page, cle, largeurDuPdf, densite);
    if (pret) montrer(pret);
    else {
      const pause = calme.patience();
      pause()
        // Une page déjà quittée ne se dessine pas.
        .then(() => (vivant ? rasteriser(quoi, page, cle, largeurDuPdf, { densite, pause }) : null))
        .then(
          (r) => r && montrer(r),
          () => vivant && setPanne(true),
        );
    }
    return () => {
      vivant = false;
    };
  }, [quoi, page, cle, largeurDuPdf, densite, calme, x, y, w, h]);
  // WebKit garde les pixels d'un canvas retiré jusqu'au ramasse-miettes : on
  // les lui rend tout de suite.
  useEffect(() => {
    const canvas = ref.current;
    return () => {
      if (canvas) canvas.width = canvas.height = 0;
    };
  }, []);
  return (
    <>
      <canvas ref={ref} aria-hidden="true" />
      {panne && <p className="liseuse-panne">{t("iphone.lire.panne")}</p>}
    </>
  );
}

const reduit = () => window.matchMedia("(prefers-reduced-motion: reduce)").matches;

/** Un ressort amorti, interruptible : il part de la position et de la vitesse
 *  du doigt. `k` en 1/s². */
type Ressort = { v: number; but: number };
const RAIDEUR = 320;
const FROTTEMENT = 2 * Math.sqrt(RAIDEUR);

type Valeurs = { pos: number; e: number; x: number; y: number };
type Axe = keyof Valeurs;
const FINI: Record<Axe, number> = { pos: 0.4, e: 0.002, x: 0.4, y: 0.4 };

export function Liseuse({
  album,
  cle,
  couverture,
  profil,
  depart,
  erreur,
  onFermer,
  onLieu,
  onRetoucher,
}: {
  album: Album;
  /** La clé du rendu, `null` tant que le PDF se prépare. */
  cle: number | null;
  /** Faux quand la couverture n'a pas pu être rendue. */
  couverture: boolean;
  /** `null` tant que les profils ne sont pas lus. */
  profil: Profil | null;
  depart: Lieu;
  erreur?: ReactNode;
  onFermer: () => void;
  onLieu: (l: Lieu) => void;
  onRetoucher?: (l: Lieu) => void;
}) {
  const [debout, setDebout] = useState(
    () => window.matchMedia("(orientation: portrait)").matches,
  );
  const [taille, setTaille] = useState({ l: 0, h: 0, cote: 0 });
  const [lieu, setLieu] = useState(depart);
  const [nu, setNu] = useState(false);
  const [nettete, setNettete] = useState(1);

  const gaucheUne = useMemo(() => {
    const s = album.spreads[0];
    if (!s) return false;
    const g = spreadGeometry(album);
    const rects = slotsFor(s.template, s.slots.length, g);
    return (
      s.slots.some((_, i) => rects[i] && rects[i].x + rects[i].w / 2 < g.w / 2) ||
      (s.objets ?? []).some((o) => o.x + o.w / 2 < g.w / 2)
    );
  }, [album]);
  const suite = useMemo(
    () => vues(album.spreads.length, debout, gaucheUne),
    [album.spreads.length, debout, gaucheUne],
  );
  const rang = rangDe(suite, lieu, debout);
  const [fenetre, setFenetre] = useState<[number, number]>([rang - 1, rang + 1]);

  const table = useRef<HTMLDivElement>(null);
  const rail = useRef<HTMLDivElement>(null);
  const valeurs = useRef<Valeurs>({ pos: 0, e: 1, x: 0, y: 0 });
  const ressorts = useRef<Partial<Record<Axe, Ressort>>>({});
  const image = useRef(0);
  // Les gestes lisent l'état du jour sans se réabonner à chaque page.
  const vif = useRef({ rang, suite, debout, lieu, l: taille.l });
  vif.current = { rang, suite, debout, lieu, l: taille.l };

  // ---- la place ------------------------------------------------------------
  useLayoutEffect(() => {
    const el = table.current;
    if (!el) return;
    const mesurer = () => {
      const style = getComputedStyle(el);
      const cote = Math.max(parseFloat(style.paddingLeft) || 0, parseFloat(style.paddingRight) || 0);
      setTaille({ l: el.clientWidth, h: el.clientHeight, cote });
    };
    mesurer();
    const vue = new ResizeObserver(mesurer);
    vue.observe(el);
    const sens = window.matchMedia("(orientation: portrait)");
    const tourner = () => setDebout(sens.matches);
    sens.addEventListener("change", tourner);
    return () => {
      vue.disconnect();
      sens.removeEventListener("change", tourner);
    };
  }, []);

  // Le seul écran qui tourne : sorti d'ici, par quelque bouton que ce soit,
  // l'app revient debout.
  useEffect(() => {
    orientationLibre(true);
    return () => orientationLibre(false);
  }, []);

  // Couché, l'heure et la batterie tomberaient sur la page et le compteur.
  useEffect(() => {
    if (debout) return;
    barreEtat(true);
    return () => barreEtat(false);
  }, [debout]);

  const [pw, ph] = [album.trim_mm.w, album.trim_mm.h];
  // Debout, la marge commune (20 de chaque côté) et la place de l'étiquette ; couché, les
  // commandes ont leur colonne de chaque côté (`.couchee .liseuse-table`), jamais la page.
  const boite = debout
    ? { l: Math.max(0, taille.l - 40), h: Math.max(0, taille.h - 56) }
    : { l: Math.max(0, taille.l - 2 * taille.cote), h: Math.max(0, taille.h - 24) };
  const tenir = (l: number, h: number) => {
    const k = Math.min(boite.l / l, boite.h / h);
    return { l: Math.floor(l * k), h: Math.floor(h * k) };
  };
  const seule = tenir(pw, ph);
  const page = debout ? seule : tenir(2 * pw, ph);
  const tailleDe = (v: Lieu) => (v.planche < 0 ? seule : page);

  // ---- le mouvement --------------------------------------------------------
  const peindre = useCallback(() => {
    const { pos, e, x, y } = valeurs.current;
    if (rail.current) rail.current.style.transform = `translate3d(${-pos}px,0,0)`;
    // L'étiquette du chapitre et la page agrandie se partageraient la place :
    // `data-zoom` efface l'étiquette le temps du zoom.
    table.current?.toggleAttribute("data-zoom", e > 1.01);
    const feuille = rail.current?.querySelector<HTMLElement>("[data-courante]");
    if (feuille) {
      feuille.style.transform = e === 1 ? "" : `translate3d(${x}px,${y}px,0) scale(${e})`;
    }
  }, []);

  const [calme] = useState(() => new Calme());
  const poser = useCallback(() => {
    if (doigts.current.size === 0) calme.reposer();
    const { rang: r, l } = vif.current;
    setFenetre([r - 1, r + 1]);
    setNettete(Math.min(NETTETE_MAX, Math.max(1, Math.ceil(valeurs.current.e * 2) / 2)));
    if (l > 0 && !ressorts.current.pos) valeurs.current.pos = r * l;
  }, [calme]);

  const lancer = useCallback(
    (buts: Partial<Valeurs>, vitesses: Partial<Valeurs> = {}) => {
      for (const axe of Object.keys(buts) as Axe[]) {
        if (reduit()) {
          valeurs.current[axe] = buts[axe]!;
          delete ressorts.current[axe];
        } else {
          ressorts.current[axe] = { but: buts[axe]!, v: (vitesses[axe] ?? 0) * 1000 };
        }
      }
      if (reduit()) {
        peindre();
        poser();
        return;
      }
      calme.bouger();
      cancelAnimationFrame(image.current);
      let avant = performance.now();
      const pas = (maintenant: number) => {
        // Un appel en retard ne fait pas exploser le ressort.
        const dt = Math.min(0.032, Math.max(0, (maintenant - avant) / 1000));
        avant = maintenant;
        for (const axe of Object.keys(ressorts.current) as Axe[]) {
          const r = ressorts.current[axe]!;
          // Quatre sous-pas : stable même à 30 images par seconde.
          for (let i = 0; i < 4; i++) {
            const a = -RAIDEUR * (valeurs.current[axe] - r.but) - FROTTEMENT * r.v;
            r.v += (a * dt) / 4;
            valeurs.current[axe] += (r.v * dt) / 4;
          }
          const f = FINI[axe];
          if (Math.abs(valeurs.current[axe] - r.but) < f && Math.abs(r.v) < f * 60) {
            valeurs.current[axe] = r.but;
            delete ressorts.current[axe];
          }
        }
        peindre();
        if (Object.keys(ressorts.current).length > 0) image.current = requestAnimationFrame(pas);
        else poser();
      };
      image.current = requestAnimationFrame(pas);
    },
    [calme, peindre, poser],
  );
  useEffect(() => () => cancelAnimationFrame(image.current), []);

  const arreter = useCallback(() => {
    cancelAnimationFrame(image.current);
    ressorts.current = {};
  }, []);

  const aller = useCallback(
    (vers: number, vitesse: number | null) => {
      const { suite: s, debout: d, lieu: avant, l } = vif.current;
      const r = Math.max(0, Math.min(s.length - 1, vers));
      const nouveau = lieuVu(s[r], avant, d);
      if (r !== vif.current.rang) {
        // La page quittée se remet à plat avant de sortir.
        Object.assign(valeurs.current, SANS_ZOOM);
        peindre();
      }
      vif.current.rang = r;
      vif.current.lieu = nouveau;
      setLieu(nouveau);
      onLieu(nouveau);
      if (l <= 0) return;
      if (vitesse === null) {
        arreter();
        valeurs.current.pos = r * l;
        peindre();
        poser();
        return;
      }
      const ou = valeurs.current.pos / l;
      setFenetre([Math.min(r - 1, Math.floor(ou)), Math.max(r + 1, Math.ceil(ou))]);
      lancer({ pos: r * l }, { pos: -vitesse });
    },
    [arreter, lancer, onLieu, peindre, poser],
  );

  // L'appareil tourne, ou la place change : la même page, sans animation.
  const recaler = useCallback(() => {
    if (taille.l <= 0) return;
    arreter();
    // Un doigt resté posé mesurait l'ancienne largeur : son geste finit là.
    geste.current = null;
    doigts.current.clear();
    clearTimeout(seulToucher.current);
    valeurs.current = { pos: vif.current.rang * taille.l, ...SANS_ZOOM };
    peindre();
    poser();
  }, [taille.l, arreter, peindre, poser]);
  useLayoutEffect(recaler, [recaler, taille.h, debout]);
  // D'un paysage à l'autre, ni la taille ni le sens ne changent.
  useEffect(() => {
    window.addEventListener("orientationchange", recaler);
    return () => window.removeEventListener("orientationchange", recaler);
  }, [recaler]);
  // La page courante change de nœud : elle reprend sa transformation.
  useLayoutEffect(peindre);

  // ---- les gestes ----------------------------------------------------------
  const doigts = useRef(new Map<number, { x: number; y: number }>());
  const geste = useRef<{
    mode: "tourner" | "glisser" | "pincer";
    x0: number;
    y0: number;
    t0: number;
    pos0: number;
    z0: Zoom;
    ecart0: number;
    bouge: boolean;
    /** Les derniers points, pour la vitesse au relâchement. */
    trace: { x: number; y: number; t: number }[];
  } | null>(null);
  const dernierToucher = useRef<{ t: number; x: number; y: number } | null>(null);
  const seulToucher = useRef(0);
  useEffect(() => () => clearTimeout(seulToucher.current), []);

  const zoom = (): Zoom => {
    const { e, x, y } = valeurs.current;
    return { e, x, y };
  };
  /** Un point de l'écran, depuis le centre de la table. */
  const centre = (x: number, y: number) => {
    const b = table.current!.getBoundingClientRect();
    return { x: x - b.left - b.width / 2, y: y - b.top - b.height / 2 };
  };
  const ouvrirGeste = (bouge: boolean) => {
    const pts = [...doigts.current.values()];
    if (pts.length === 0) return;
    const [a, b = a] = pts;
    const m = { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 };
    geste.current = {
      mode: pts.length > 1 ? "pincer" : valeurs.current.e > 1.01 ? "glisser" : "tourner",
      x0: m.x,
      y0: m.y,
      t0: performance.now(),
      pos0: valeurs.current.pos,
      z0: zoom(),
      ecart0: Math.hypot(a.x - b.x, a.y - b.y),
      bouge,
      trace: [{ ...m, t: performance.now() }],
    };
  };

  const surDoigt = (ev: PointeurReact<HTMLDivElement>) => {
    if (doigts.current.size >= 2 || taille.l <= 0) return;
    ev.currentTarget.setPointerCapture(ev.pointerId);
    doigts.current.set(ev.pointerId, { x: ev.clientX, y: ev.clientY });
    // Un doigt posé arrête tout : la page en vol se rattrape.
    arreter();
    calme.bouger();
    if (doigts.current.size === 2) {
      valeurs.current.pos = vif.current.rang * taille.l;
      clearTimeout(seulToucher.current);
    }
    ouvrirGeste(doigts.current.size === 2);
  };

  const surMouvement = (ev: PointeurReact<HTMLDivElement>) => {
    const g = geste.current;
    if (!g || !doigts.current.has(ev.pointerId)) return;
    doigts.current.set(ev.pointerId, { x: ev.clientX, y: ev.clientY });
    const pts = [...doigts.current.values()];
    const [a, b = a] = pts;
    const m = { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 };
    const [dx, dy] = [m.x - g.x0, m.y - g.y0];
    if (!g.bouge && Math.hypot(dx, dy) < TOUCHER_PT) return;
    g.bouge = true;
    g.trace.push({ ...m, t: performance.now() });
    if (g.trace.length > 6) g.trace.shift();
    const v = valeurs.current;
    if (g.mode === "tourner") {
      const fin = (suite.length - 1) * taille.l;
      const brut = g.pos0 - dx;
      v.pos =
        brut < 0
          ? -resistance(-brut, taille.l)
          : brut > fin
            ? fin + resistance(brut - fin, taille.l)
            : brut;
    } else {
      let z = g.z0;
      if (g.mode === "pincer" && g.ecart0 > 0) {
        const voulu = (g.z0.e * Math.hypot(a.x - b.x, a.y - b.y)) / g.ecart0;
        const e =
          voulu > ECHELLE_MAX
            ? ECHELLE_MAX + (voulu - ECHELLE_MAX) * 0.2
            : voulu < 1
              ? 1 - (1 - voulu) * 0.4
              : voulu;
        const c = centre(g.x0, g.y0);
        z = zoomerSur(g.z0, e, c.x, c.y);
      }
      z = { e: z.e, x: z.x + dx, y: z.y + dy };
      const tenu = retenir(z, tailleDe(vif.current.lieu), taille);
      // Au-delà du bord, la page suit encore, au tiers.
      const mou = z.e > 1 ? 0.33 : 1;
      v.e = z.e;
      v.x = tenu.x + (z.x - tenu.x) * mou;
      v.y = tenu.y + (z.y - tenu.y) * mou;
    }
    peindre();
  };

  const surRelache = (ev: PointeurReact<HTMLDivElement>) => {
    const g = geste.current;
    if (!doigts.current.delete(ev.pointerId) || !g) return;
    // Un doigt levé du pincement : l'autre continue à déplacer la page.
    if (doigts.current.size > 0) {
      ouvrirGeste(true);
      return;
    }
    geste.current = null;
    const fin = performance.now();
    const annule = ev.type === "pointercancel";
    if (!g.bouge && !annule) {
      if (fin - g.t0 < TOUCHER_MS) toucher(ev.clientX, ev.clientY, fin);
      // Le doigt avait arrêté une page en vol : elle finit son chemin.
      lancer({ pos: vif.current.rang * taille.l });
      return;
    }
    const recents = g.trace.filter((p) => fin - p.t < 100);
    const p0 = recents[0];
    const p1 = recents[recents.length - 1];
    const dt = p0 && p1 ? p1.t - p0.t : 0;
    const vx = dt > 0 ? (p1.x - p0.x) / dt : 0;
    const vy = dt > 0 ? (p1.y - p0.y) / dt : 0;
    if (g.mode === "tourner") {
      const { rang: r } = vif.current;
      const ecart = r * taille.l - valeurs.current.pos;
      const pas = annule
        ? 0
        : pasDuBalayage(ev.clientX - g.x0, vx, taille.l) || pasDuBalayage(ecart, 0, taille.l);
      // Un coup sec en arrière ramène la page, même partie loin.
      const revient = Math.abs(vx) > 0.3 && Math.sign(vx) !== Math.sign(ev.clientX - g.x0);
      aller(r + (revient ? 0 : pas), vx);
      return;
    }
    const z = zoom();
    const but =
      z.e < 1.05
        ? SANS_ZOOM
        : retenir({ e: z.e, x: z.x + vx * 140, y: z.y + vy * 140 }, tailleDe(lieu), taille);
    lancer({ ...but }, g.mode === "glisser" ? { x: vx, y: vy } : {});
  };

  const toucher = (x: number, y: number, quand: number) => {
    const d = dernierToucher.current;
    if (d && quand - d.t < DOUBLE_MS && Math.hypot(d.x - x, d.y - y) < 40) {
      dernierToucher.current = null;
      clearTimeout(seulToucher.current);
      const c = centre(x, y);
      lancer({
        ...(valeurs.current.e > 1.01
          ? SANS_ZOOM
          : retenir(
              zoomerSur(SANS_ZOOM, ECHELLE_DOUBLE, c.x, c.y),
              tailleDe(vif.current.lieu),
              taille,
            )),
      });
      return;
    }
    dernierToucher.current = { t: quand, x, y };
    if (!debout) {
      seulToucher.current = window.setTimeout(() => setNu((n) => !n), DOUBLE_MS);
    }
  };

  // ---- ce qui se dit -------------------------------------------------------
  // Le compte du livre, celui de la fiche et de l'accueil : la dernière page
  // imprimée est blanche et ne se feuillette pas.
  const total = pagesDuLivre(album);
  // Debout comme couché, on compte des pages : deux unités pour un même livre
  // feraient deux longueurs.
  const [n, suivante] = pagesVues(lieu, debout);
  const ou =
    lieu.planche < 0
      ? t("iphone.lire.couverture")
      : suivante === undefined
        ? t("iphone.lire.page", { n, total })
        : t("iphone.lire.pages", { a: n, b: suivante, total });
  // VoiceOver part de l'endroit lu, pas d'un bouton disparu avec la fiche.
  const titre = useRef<HTMLHeadingElement>(null);
  useEffect(() => titre.current?.focus({ preventScroll: true }), []);
  const chapitre = chapitreDe(chapitres(album), lieu.planche);

  // ---- la règle ------------------------------------------------------------
  const nbTraits = Math.min(TRAITS_MAX, album.spreads.length + 1);
  const traitVu = Math.min(
    nbTraits - 1,
    Math.floor(((lieu.planche + 1) / (album.spreads.length + 1)) * nbTraits),
  );
  const surRegle = (ev: PointeurReact<HTMLDivElement>) => {
    if (ev.type === "pointerdown") ev.currentTarget.setPointerCapture(ev.pointerId);
    else if (!ev.currentTarget.hasPointerCapture(ev.pointerId)) return;
    const b = ev.currentTarget.getBoundingClientRect();
    const k = rangSurLaRegle(ev.clientX - b.left, b.width, album.spreads.length + 1) - 1;
    if (k === vif.current.lieu.planche) return;
    const cote = k < 0 || (k === 0 && !gaucheUne) ? "droite" : "gauche";
    aller(rangDe(suite, { planche: k, cote }, debout), null);
  };

  const decoupes = useMemo(() => {
    const g = spreadGeometry(album);
    const [b, w, h] = [g.bleed, g.w, g.h];
    const demi = (w - 2 * b) / 2;
    const y = b / h;
    const hh = (h - 2 * b) / h;
    return {
      gauche: { x: b / w, y, w: demi / w, h: hh },
      droite: { x: (b + demi) / w, y, w: demi / w, h: hh },
      double: { x: b / w, y, w: (2 * demi) / w, h: hh },
      avant: profil && decoupeAvant(coverSheet(album, profil), profil, 0),
    };
  }, [album, profil]);

  const feuilles: ReactNode[] = [];
  for (let r = Math.max(0, fenetre[0]); r <= Math.min(suite.length - 1, fenetre[1]); r++) {
    const v = suite[r];
    const courante = r === rang;
    const dim = tailleDe(v);
    const net = courante ? nettete : 1;
    const estCouverture = v.planche < 0;
    const decoupe = estCouverture
      ? decoupes.avant
      : debout
        ? decoupes[v.cote]
        : decoupes.double;
    const rendue = cle !== null && dim.l > 0 && (!estCouverture || couverture) ? decoupe : null;
    feuilles.push(
      <div
        key={`${debout ? "d" : "c"}${r}`}
        className="liseuse-place"
        style={{ left: r * taille.l, width: taille.l }}
        aria-hidden={!courante}
      >
        <div
          className={`liseuse-feuille${!debout && !estCouverture ? " double" : ""}`}
          data-courante={courante ? "" : undefined}
          style={{ width: dim.l, height: dim.h }}
          role="img"
          aria-label={decrirePage(album, v, debout)}
          aria-busy={!rendue}
        >
          {rendue && cle !== null ? (
            <Feuille
              cle={cle}
              quoi={estCouverture ? "couverture" : "album"}
              page={estCouverture ? 1 : v.planche + 1}
              largeurDuPdf={Math.round((dim.l * net) / rendue.w)}
              densite={net > 1 ? DENSITE_ZOOM : undefined}
              decoupe={rendue}
              calme={calme}
            />
          ) : (
            estCouverture && (
              <p className="liseuse-panne" dir="auto">
                {album.title}
              </p>
            )
          )}
        </div>
      </div>,
    );
  }

  return (
    <main
      className={`liseuse${debout ? "" : " couchee"}${nu && !debout ? " nue" : ""}`}
      onKeyDown={(ev) => {
        if (ev.key === "Escape") onFermer();
        else if (ev.target instanceof HTMLInputElement) return;
        else if (ev.key === "ArrowRight") aller(vif.current.rang + 1, 0);
        else if (ev.key === "ArrowLeft") aller(vif.current.rang - 1, 0);
        else return;
        ev.preventDefault();
        ev.stopPropagation();
      }}
    >
      <header className="liseuse-haut">
        <button
          className="iphone-nav-bouton liseuse-fermer"
          aria-label={t("iphone.lire.fermer")}
          onClick={onFermer}
        >
          <svg viewBox="0 0 24 24" width="24" height="24" aria-hidden="true">
            <path d="M 6 6 L 18 18 M 18 6 L 6 18" stroke="currentColor" strokeWidth="2" />
          </svg>
        </button>
        <h1 className="liseuse-ou" ref={titre} tabIndex={-1}>
          {debout || lieu.planche < 0 ? (
            ou
          ) : (
            <>
              {/* Couché, la colonne est étroite : les nombres au-dessus de leur
                  total (3c), la phrase entière pour VoiceOver. */}
              <span className="sr-seul">{ou}</span>
              <strong aria-hidden="true">
                {n}
                {suivante !== undefined && (
                  <>
                    –<wbr />
                    {suivante}
                  </>
                )}
              </strong>
              <span aria-hidden="true">{t("iphone.lire.surtotal", { total })}</span>
            </>
          )}
        </h1>
        {onRetoucher && lieu.planche >= 0 && lieu.planche < album.spreads.length && (
          <button className="iphone-nav-bouton liseuse-retoucher" onClick={() => onRetoucher(lieu)}>
            {t("retouche.entrer")}
          </button>
        )}
      </header>
      {erreur}
      <div
        className="liseuse-table"
        ref={table}
        onPointerDown={surDoigt}
        onPointerMove={surMouvement}
        onPointerUp={surRelache}
        onPointerCancel={surRelache}
      >
        <div className="liseuse-rail" ref={rail}>
          {feuilles}
        </div>
        {cle === null && !erreur && (
          <p className="liseuse-attente" role="status">
            {t("iphone.lire.attente")}
          </p>
        )}
        {debout && chapitre && (
          <p
            className="liseuse-chapitre"
            style={{ top: `calc(50% + ${page.h / 2 - 28 + 18}px)` }}
            aria-hidden="true"
          >
            <span className="tag chap" dir="auto">
              {chapitre.titre}
            </span>
          </p>
        )}
      </div>
      <div
        className="liseuse-regle"
        onPointerDown={surRegle}
        onPointerMove={surRegle}
      >
        {/* Un vrai réglage : VoiceOver y balaie vers le haut ou le bas pour
            changer de page. Le doigt, lui, passe par la règle dessinée. */}
        <input
          type="range"
          min={0}
          max={suite.length - 1}
          step={1}
          value={rang}
          aria-label={t("iphone.lire.regle")}
          aria-valuetext={ou}
          onChange={(ev) => aller(Number(ev.currentTarget.value), null)}
        />
        <div className="liseuse-traits" aria-hidden="true">
          {Array.from({ length: nbTraits }, (_, i) => (
            <span key={i} className={i === traitVu ? "vu" : undefined} />
          ))}
        </div>
      </div>
    </main>
  );
}
