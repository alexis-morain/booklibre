// La page d'un album sur iPhone, « le livre en main » : la couverture puis les
// planches glissent au milieu de l'écran, une bande de vignettes sert de
// repère, les gestes sont sous le pouce.
//
// Aucun rendu nouveau. La couverture est celle de l'accueil (`premieres.ts`),
// une planche est peinte par le canvas de la retouche (`SceneCanvas`), posée
// sur sa vignette (`MiniSpread`) qui la remplace tant que le doigt bouge.
// Trois feuilles montées au plus. `enMain.ts` compte, ce fichier suit le doigt.

import {
  memo,
  useCallback,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type CSSProperties,
  type PointerEvent as PointeurReact,
  type ReactNode,
} from "react";
import { Couverture } from "./AccueilListe";
import { spreadGeometry, type Album } from "./album";
import { casesDe } from "./cadre";
import { accueilLister, type LigneAccueil } from "./bridge";
import { chapitreDe, chapitres } from "./chapitres";
import { centreDe, mesurer, pasDe, planchePourRetoucher, rangPres, type Mesures } from "./enMain";
import { pagesDuLivre } from "./envoi";
import { famillesLegendes, measureMm, substituer } from "./font";
import { useVentes } from "./GestesCommande";
import { t } from "./i18n";
import { corpsDuTexte, Ecran, formatDe, Retour, Titre } from "./IphoneView";
import {
  avancerRessort,
  Calme,
  pasDuBalayage,
  resistance,
  vitesseDe,
  type Ressort,
  type Trace,
} from "./liseuse";
import { badgesDe, imagePrete, neGarderQue, useReleve } from "./photos";
import { MiniCouverture, MiniSpread } from "./PlanchesView";
import { albumId } from "./recents";
import { largeurCollee, sceneOf } from "./scene";
import { SceneCanvas } from "./SceneCanvas";

type Profil = { pages_simples: boolean } | null;

/** En deçà, le doigt touche ; au-delà, il glisse. */
const TOUCHER_PT = 10;
/** Une photo illisible ne retient pas la planche plus longtemps. */
const PATIENCE_PHOTOS_MS = 1500;
/** Le clic que le navigateur fabrique à la fin d'un glissement arrive avant. */
const CLIC_MS = 400;

const reduit = () => window.matchMedia("(prefers-reduced-motion: reduce)").matches;

/** Le rail : sa position suit le doigt, puis un ressort qu'un doigt rattrape. */
function useRail(dernier: number, depart: number, m: Mesures | null, onRang: (r: number) => void) {
  const [rangVoulu, setRang] = useState(depart);
  const rang = Math.max(0, Math.min(dernier, rangVoulu));
  /** La feuille du milieu : elle et ses deux voisines sont montées. */
  const [milieu, setMilieu] = useState(rang);
  const [calme] = useState(() => new Calme());
  const rail = useRef<HTMLDivElement>(null);
  const pos = useRef(0);
  const ressort = useRef<Ressort | null>(null);
  const image = useRef(0);
  const vif = useRef({ rang, m, dernier });
  vif.current = { rang, m, dernier };
  const geste = useRef<{ id: number; x0: number; pos0: number; vol: boolean; trace: Trace } | null>(
    null,
  );
  const glisse = useRef(false);
  const sansClic = useRef(0);

  const peindre = useCallback(() => {
    const { m, dernier } = vif.current;
    if (!m) return;
    if (rail.current) rail.current.style.transform = `translate3d(${-pos.current}px,0,0)`;
    setMilieu(rangPres(pos.current, m, dernier));
  }, []);
  const arreter = useCallback(() => {
    cancelAnimationFrame(image.current);
    ressort.current = null;
  }, []);
  useEffect(() => arreter, [arreter]);

  /** `vitesse` : celle du doigt, en points par milliseconde. */
  const aller = useCallback(
    (vers: number, vitesse = 0) => {
      const { m, dernier } = vif.current;
      const r = Math.max(0, Math.min(dernier, vers));
      if (r !== vif.current.rang) {
        vif.current.rang = r;
        setRang(r);
        onRang(r);
      }
      if (!m) return;
      const but = centreDe(r, m);
      arreter();
      // Loin dans le livre, on y est : traverser quarante planches blanches ne
      // dirait rien.
      if (reduit() || Math.abs(r - rangPres(pos.current, m, dernier)) > 1) {
        pos.current = but;
        peindre();
        calme.reposer();
        return;
      }
      calme.bouger();
      ressort.current = { but, v: -vitesse * 1000 };
      let avant = performance.now();
      const pas = (maintenant: number) => {
        const s = ressort.current;
        if (!s) return;
        // Une image en retard ne fait pas exploser le ressort.
        const dt = Math.min(0.032, Math.max(0, (maintenant - avant) / 1000));
        avant = maintenant;
        const suite = avancerRessort(pos.current, s, dt, 0.4);
        pos.current = suite ?? s.but;
        peindre();
        if (suite !== null) image.current = requestAnimationFrame(pas);
        else {
          ressort.current = null;
          calme.reposer();
        }
      };
      image.current = requestAnimationFrame(pas);
    },
    [arreter, calme, onRang, peindre],
  );

  // La place change, ou le livre : la même feuille, sans animation.
  useLayoutEffect(() => {
    if (!m) return;
    arreter();
    geste.current = null;
    pos.current = centreDe(vif.current.rang, m);
    peindre();
    calme.reposer();
  }, [m, dernier, arreter, calme, peindre]);

  const poser = (ev: PointeurReact<HTMLElement>) => {
    if (!ev.isPrimary || !m || (ev.pointerType === "mouse" && ev.button !== 0)) return;
    // Un doigt posé arrête tout : la feuille en vol se rattrape.
    const vol = ressort.current !== null;
    arreter();
    calme.bouger();
    glisse.current = false;
    sansClic.current = 0;
    geste.current = {
      id: ev.pointerId,
      x0: ev.clientX,
      pos0: pos.current,
      vol,
      trace: [{ x: ev.clientX, y: 0, t: performance.now() }],
    };
  };
  const bouger = (ev: PointeurReact<HTMLElement>) => {
    const g = geste.current;
    if (!g || !m || g.id !== ev.pointerId) return;
    if (!glisse.current) {
      if (Math.abs(ev.clientX - g.x0) < TOUCHER_PT) return;
      glisse.current = true;
      ev.currentTarget.setPointerCapture(ev.pointerId);
      // La feuille part d'où elle est, sans rattraper les dix points d'attente.
      g.x0 = ev.clientX;
    }
    g.trace.push({ x: ev.clientX, y: 0, t: performance.now() });
    if (g.trace.length > 6) g.trace.shift();
    const brut = g.pos0 - (ev.clientX - g.x0);
    const fin = centreDe(dernier, m);
    pos.current =
      brut < 0
        ? -resistance(-brut, m.planche.l)
        : brut > fin
          ? fin + resistance(brut - fin, m.planche.l)
          : brut;
    peindre();
  };
  const lever = (ev: PointeurReact<HTMLElement>) => {
    const g = geste.current;
    if (!g || !m || g.id !== ev.pointerId) return;
    geste.current = null;
    const r = vif.current.rang;
    if (ev.type === "pointercancel") return aller(r);
    if (!glisse.current) {
      // Il avait arrêté une feuille en vol : elle finit son chemin, et ce
      // toucher n'ouvre rien.
      if (g.vol) {
        sansClic.current = performance.now();
        aller(r);
      } else calme.reposer();
      return;
    }
    sansClic.current = performance.now();
    const { vx } = vitesseDe(g.trace, performance.now());
    // Compté depuis la feuille d'où l'on part, pas depuis le doigt : une
    // feuille rattrapée à mi-chemin a déjà fait la moitié du sien.
    const ecart = centreDe(r, m) - pos.current;
    aller(r + pasDuBalayage(ecart, vx, pasDe(ecart < 0 ? r + 1 : r, m)), vx);
  };
  return {
    rang,
    milieu,
    calme,
    rail,
    aller,
    /** Vrai pour le clic qui finit un glissement, faux pour un vrai toucher. */
    clicDeGeste: () => performance.now() - sansClic.current < CLIC_MS,
    gestes: { onPointerDown: poser, onPointerMove: bouger, onPointerUp: lever, onPointerCancel: lever },
  };
}

const PageCollee = ({ mm, total }: { mm: number; total: number }) =>
  mm > 0 ? (
    <span className="mini-collee" style={{ width: `${(mm / total) * 100}%` }} aria-hidden="true" />
  ) : null;

/** Une planche en grand : sa vignette tout de suite, puis la planche peinte
 *  quand rien ne bouge et que ses photos sont là. */
const Planche = memo(function Planche({
  album,
  i,
  largeur,
  profil,
  calme,
}: {
  album: Album;
  i: number;
  largeur: number;
  profil: Profil;
  calme: Calme;
}) {
  const spread = album.spreads[i];
  const geom = useMemo(() => spreadGeometry(album), [album]);
  const canvas = useRef<HTMLCanvasElement | null>(null);
  const [pret, setPret] = useState(false);
  const [famillePlanche, familleLegendes] = famillesLegendes(album);
  const scene = useMemo(
    () => (pret ? substituer(sceneOf(spread, geom, measureMm, famillePlanche, familleLegendes)) : null),
    [pret, spread, geom, famillePlanche, familleLegendes],
  );
  useEffect(() => {
    let vivant = true;
    const pause = calme.patience();
    let garde: ReturnType<typeof setTimeout>;
    void pause()
      .then(() => {
        if (!vivant) return;
        const photos = Promise.all(spread.slots.map((s) => imagePrete(s.src)));
        return Promise.race([
          photos,
          new Promise((r) => (garde = setTimeout(r, PATIENCE_PHOTOS_MS))),
        ]);
      })
      .then(() => (vivant ? pause() : undefined))
      .then(() => {
        if (vivant) setPret(true);
      });
    return () => {
      vivant = false;
      clearTimeout(garde);
    };
  }, [spread, calme]);
  // WebKit garde les pixels d'un canvas retiré jusqu'au ramasse-miettes.
  useEffect(() => {
    if (!pret) return;
    const c = canvas.current;
    return () => {
      if (c) c.width = c.height = 0;
    };
  }, [pret]);
  const collee = largeurCollee(i, profil, geom);
  return (
    <>
      <MiniSpread album={album} spread={spread} fonds legere colleeMm={collee} />
      {scene && (
        <span className="en-main-nette">
          <SceneCanvas scene={scene} geom={geom} mm={largeur / geom.w} fidele canvasRef={canvas} />
          <PageCollee mm={collee} total={geom.w} />
          <span className="iphone-retouche-pli" />
        </span>
      )}
    </>
  );
});

/** Une planche de la bande. */
const Vignette = memo(function Vignette({
  album,
  i,
  profil,
  courante,
  nom,
  onVoir,
}: {
  album: Album;
  i: number;
  profil: Profil;
  courante: boolean;
  nom: string;
  onVoir: (rang: number) => void;
}) {
  const geom = spreadGeometry(album);
  const s = album.spreads[i];
  return (
    <li
      style={
        {
          "--rapport": geom.w / geom.h,
          ...(s.text !== undefined && { "--corps": `${corpsDuTexte(s.text, geom.h / geom.w)}cqw` }),
        } as CSSProperties
      }
    >
      <button aria-current={courante || undefined} aria-label={nom} onClick={() => onVoir(i + 1)}>
        <MiniSpread album={album} spread={s} fonds legere colleeMm={largeurCollee(i, profil, geom)} />
      </button>
    </li>
  );
});

const Icone = ({ d }: { d: string }) => (
  <svg viewBox="0 0 24 24" width="24" height="24" aria-hidden="true">
    <path d={d} fill="none" stroke="currentColor" strokeWidth="1.6" strokeLinejoin="round" />
  </svg>
);

export function IphoneAlbum({
  album,
  dir,
  depart,
  profil,
  erreur,
  proposition,
  onAlbums,
  onPlanche,
  onLire,
  onRetoucher,
  onCouverture,
  onExporter,
  onCommander,
}: {
  album: Album;
  /** Son dossier : la couverture est celle de l'accueil, rendue par le moteur. */
  dir: string;
  /** La planche où l'on revient ; -1 pour la couverture. */
  depart: number;
  /** L'imprimeur : chez qui relie page par page, la première page de gauche
   *  est collée dans la couverture. */
  profil: Profil;
  erreur: ReactNode;
  /** Un pays à annoncer. */
  proposition?: ReactNode;
  onAlbums: () => void;
  /** La planche regardée a changé. */
  onPlanche: (i: number) => void;
  onLire: (i: number) => void;
  onRetoucher: (i: number) => void;
  onCouverture: () => void;
  onExporter: () => void;
  onCommander: () => void;
}) {
  const releve = useReleve();
  const ventes = useVentes();
  const geom = useMemo(() => spreadGeometry(album), [album]);
  // `null` : pas encore lue, ou l'accueil ne connaît pas l'album.
  const [ligne, setLigne] = useState<LigneAccueil | null>(null);
  useEffect(() => {
    let vivant = true;
    accueilLister().then(
      (l) => vivant && setLigne(l.find((x) => x.id === albumId(dir) && !x.probleme) ?? null),
      () => vivant && setLigne(null),
    );
    return () => {
      vivant = false;
    };
  }, [dir, album]);
  // L'à-peu-près d'abord : la vraie, rendue par le moteur, se pose dessus.
  const couverture = (grande: boolean) => (
    <span className="en-main-couv">
      <MiniCouverture album={album} />
      {ligne && <Couverture ligne={ligne} grande={grande} />}
    </span>
  );

  // ---- la place ----
  const scene = useRef<HTMLDivElement>(null);
  const [place, setPlace] = useState({ l: 0, h: 0 });
  useLayoutEffect(() => {
    const el = scene.current;
    if (!el) return;
    const lire = () =>
      setPlace((p) =>
        p.l === el.clientWidth && p.h === el.clientHeight
          ? p
          : { l: el.clientWidth, h: el.clientHeight },
      );
    lire();
    const vue = new ResizeObserver(lire);
    vue.observe(el);
    return () => vue.disconnect();
  }, []);
  const { w: pw, h: ph } = album.trim_mm;
  const m = useMemo(
    () => (place.l > 0 ? mesurer(place, [pw, ph], [geom.w, geom.h]) : null),
    [place, pw, ph, geom.w, geom.h],
  );

  const versApp = useRef(onPlanche);
  versApp.current = onPlanche;
  const dernier = album.spreads.length;
  const { rang, milieu, calme, rail, aller, clicDeGeste, gestes } = useRail(
    dernier,
    depart + 1,
    m,
    useCallback((r: number) => versApp.current(r - 1), []),
  );
  const regardee = rang - 1;

  // Les grandes photos des planches quittées ne restent pas en mémoire.
  useEffect(() => {
    const vues = album.spreads.slice(Math.max(0, milieu - 3), milieu + 2);
    neGarderQue(new Set(vues.flatMap((s) => s.slots.map((x) => x.src))));
  }, [album, milieu]);

  // ---- ce qui se dit ----
  // Les alertes que le relevé sait sans lire de pixels : trop petite, floue.
  const dits = useMemo(
    () =>
      album.spreads.map((s, i) => {
        const rects = casesDe(s, geom);
        const n = s.slots.filter(
          (x, c) =>
            rects[c] &&
            badgesDe(x.src, null, rects[c], 1, x.zoom ?? 1, undefined, releve).alertes.length > 0,
        ).length;
        const revoir = n === 0 ? null : n === 1 ? t("enmain.revoir.une") : t("enmain.revoir", { n });
        const nom = s.caption
          ? t("iphone.planche.chapitre", { n: i + 1, chapitre: s.caption })
          : t("iphone.planche", { n: i + 1 });
        return { revoir, nom: revoir ? `${nom}, ${revoir}` : nom };
      }),
    [album, geom, releve],
  );
  const lieux = useMemo(() => chapitres(album), [album]);
  const ici = regardee < 0 ? null : dits[regardee];
  const nomCouverture = t("iphone.lire.couverture.nom", { titre: album.title });
  const ou = ici?.nom ?? nomCouverture;
  const lieu = regardee < 0 ? null : chapitreDe(lieux, regardee)?.titre;
  const aRetoucher = planchePourRetoucher(regardee, album.spreads);

  // ---- la bande suit ----
  const bande = useRef<HTMLUListElement>(null);
  const bandePosee = useRef(false);
  useEffect(() => {
    const ul = bande.current;
    const b = ul?.querySelector("[aria-current]");
    if (!ul || !b) return;
    const [r, u] = [b.getBoundingClientRect(), ul.getBoundingClientRect()];
    ul.scrollBy({
      left: r.left + r.width / 2 - (u.left + u.width / 2),
      behavior: bandePosee.current && !reduit() ? "smooth" : "instant",
    });
    bandePosee.current = true;
  }, [rang, place.l]);

  const feuille = m && (rang === 0 ? m.couv : m.planche);
  const feuilles: ReactNode[] = [];
  if (m)
    for (let r = Math.max(0, milieu - 1); r <= Math.min(dernier, milieu + 1); r++) {
      const f = r === 0 ? m.couv : m.planche;
      feuilles.push(
        <div
          key={r}
          className="en-main-feuille"
          style={{ left: centreDe(r, m) - f.l / 2, width: f.l, height: f.h, marginTop: -f.h / 2 }}
        >
          {r === 0 ? (
            couverture(true)
          ) : (
            <Planche album={album} i={r - 1} largeur={f.l} profil={profil} calme={calme} />
          )}
        </div>,
      );
    }

  return (
    <Ecran
      classe="en-main"
      gauche={<Retour vers={t("iphone.albums")} onRetour={onAlbums} />}
      droite={
        <button
          className="iphone-nav-bouton en-main-partage"
          aria-label={t("iphone.export")}
          onClick={onExporter}
        >
          <Icone d="M12 15V3M8 7l4-4 4 4M7 11H5v10h14V11h-2" />
        </button>
      }
      bas={
        <div className="iphone-outils en-main-outils">
          <button
            aria-label={t("enmain.retoucher", { n: aRetoucher + 1 })}
            onClick={() => onRetoucher(aRetoucher)}
          >
            <Icone d="M4 20l1-4L16 5l3 3L8 19z" />
            <span>{t("retouche.entrer")}</span>
          </button>
          <button onClick={onCouverture}>
            <Icone d="M6 3h12v18H6zM9 3v18M12 8h3" />
            <span>{t("iphone.lire.couverture")}</span>
          </button>
          {ventes !== null && (
            <button onClick={onCommander}>
              <Icone d="M5 8h14l-1 13H6zM9 8a3 3 0 016 0" />
              <span>{t("iphone.commande")}</span>
            </button>
          )}
        </div>
      }
    >
      {erreur}
      <div className="iphone-album-tete">
        <Titre>{album.title}</Titre>
        <p className="iphone-doux">
          {formatDe(album)}
          {" · "}
          {t("iphone.pages", { n: pagesDuLivre(album) })}
        </p>
      </div>
      {proposition}
      <div
        className="en-main-livre"
        onKeyDown={(ev) => {
          const vers = { ArrowRight: rang + 1, ArrowLeft: rang - 1, Home: 0, End: dernier }[ev.key];
          if (vers === undefined) return;
          ev.preventDefault();
          ev.stopPropagation();
          aller(vers);
        }}
      >
        <div
          className="en-main-scene"
          ref={scene}
          {...gestes}
          onClick={(ev) => {
            // Le bord d'une voisine : elle vient. Le bouton, lui, est au milieu.
            if (!feuille || clicDeGeste() || (ev.target as Element).closest("button")) return;
            const b = ev.currentTarget.getBoundingClientRect();
            const x = ev.clientX - b.left - b.width / 2;
            if (Math.abs(x) > feuille.l / 2) aller(rang + Math.sign(x));
          }}
        >
          <div className="en-main-rail" ref={rail} aria-hidden="true">
            {feuilles}
          </div>
          {/* Un seul bouton, immobile au milieu : VoiceOver et le clavier le
              gardent quand la planche change dessous. */}
          <button
            className="en-main-ouvrir"
            style={feuille ? { width: feuille.l, height: feuille.h } : undefined}
            aria-label={t("enmain.lire", { ou })}
            onClick={() => !clicDeGeste() && onLire(regardee)}
          />
        </div>
        <p className="en-main-legende" aria-hidden="true">
          {lieu && <span dir="auto">{lieu}</span>}
          {ici?.revoir && <span className="en-main-revoir">{ici.revoir}</span>}
        </p>
        <p className="sr-seul" role="status">
          {ou}
        </p>
        <ul className="en-main-bande" ref={bande} aria-label={t("iphone.planches")}>
          <li style={{ "--rapport": pw / ph } as CSSProperties}>
            <button
              aria-current={rang === 0 || undefined}
              aria-label={nomCouverture}
              onClick={() => aller(0)}
            >
              {couverture(false)}
            </button>
          </li>
          {album.spreads.map((_, i) => (
            <Vignette
              key={i}
              album={album}
              i={i}
              profil={profil}
              courante={i === regardee}
              nom={dits[i].nom}
              onVoir={aller}
            />
          ))}
        </ul>
      </div>
    </Ecran>
  );
}
