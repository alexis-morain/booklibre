// L'aperçu d'une carte qu'on cadre à la main, et les poignées de ses lieux :
// le même au panneau de l'ordinateur et à l'écran de l'iPhone.
//
// **Rien ne se dessine ici.** L'aperçu est le dessin du moteur (`carteDe`), le
// même que la planche et le PDF ; un geste ne fait que le déplacer, puis
// demande le vrai.

import { useEffect, useId, useRef, useState } from "react";
import { nomDeLieu } from "./CarteLieux";
import { Dessin } from "./CarteReglages";
import { Cadrage, carteDe, LieuDeCarte } from "./carte";
import { plateforme } from "./ia";
import { t } from "./i18n";
import { cadrageDeplace, cadragePince, cadragePousse, cadrageZoome, kmParMm, PAS_ZOOM, type ObjetCarte } from "./useCarte";

/**
 * L'aperçu du cadrage : le dessin du moteur, qu'on glisse pour déplacer et
 * qu'on roule pour rapprocher. Pendant le geste, seul l'aperçu bouge (une
 * transformation) ; au relâcher, un seul pas d'annulation et le vrai dessin.
 * Au clavier : les flèches déplacent d'un dixième, + et − rapprochent.
 *
 * Par-dessus, une poignée par lieu (K1), quand la carte en a de déplaçables :
 * on la tire, ou ses flèches la poussent ; Entrée ouvre ses détails. Avec
 * `pose`, le clic ne cadre plus : il donne un point.
 *
 * `tactile` (l'iPhone) : deux doigts rapprochent, un point se pose au lever, et
 * un geste coupé par iOS n'a pas eu lieu.
 */
export function Cadreur({
  objet,
  version,
  cadrage,
  manuel,
  vide,
  abandons,
  lieux,
  ouvert,
  goutte,
  pose,
  tactile = false,
  onLieu,
  onDeplacer,
  onPoser,
  onCadrage,
}: {
  objet: ObjetCarte;
  version: number;
  cadrage: Cadrage | undefined;
  manuel: boolean;
  /** Le moteur n'a rien à dessiner : l'ancien dessin ne vaut plus. */
  vide: boolean;
  /** Change quand un réglage est abandonné : l'aperçu du geste s'efface. */
  abandons: number;
  lieux: LieuDeCarte[];
  ouvert: string | null;
  /** Les épingles sont des gouttes : leur tête est au-dessus du point. */
  goutte: boolean;
  /** Le prochain clic pose un lieu. */
  pose: boolean;
  tactile?: boolean;
  onLieu: (id: string, auClavier: boolean) => void;
  /** En fractions du dessin. */
  onDeplacer: (id: string, du: number, dv: number, depuis?: ObjetCarte) => void;
  /** Le point cliqué, en fractions du dessin ; `undefined` : la pose s'annule. */
  onPoser: (point: [number, number] | undefined, depuis?: ObjetCarte) => void;
  /** Ce que le geste fait du cadrage du moment ; `undefined` rend l'automatique.
   *  `depuis` : la carte du début d'un geste qui a duré. */
  onCadrage: (f: ((c: Cadrage) => Cadrage) | undefined, depuis?: ObjetCarte) => void;
}) {
  void version;
  // Entre deux dessins, le précédent reste : retirer l'aperçu lui ferait perdre
  // le focus, et la flèche suivante pousserait la carte sur la page.
  const frais = carteDe(objet, objet.w);
  const garde = useRef(frais);
  if (frais || vide) garde.current = frais;
  const dessin = garde.current;
  const boite = useRef<HTMLDivElement>(null);
  const [geste, setGeste] = useState<{ dx: number; dy: number; echelle: number } | null>(null);
  const depart = useRef<{ x: number; y: number; ici: Point; id: number; carte: ObjetCarte } | null>(null);
  /** Les deux doigts qui rapprochent. */
  const pince = useRef<Pince | null>(null);
  const molette = useRef<{ facteur: number; minuterie: number; carte: ObjetCarte } | null>(null);
  const aide = useId();

  // Le placement se fait ici : au clavier, Entrée pose au milieu.
  useEffect(() => {
    if (pose) boite.current?.focus();
  }, [pose]);

  useGesteCoupe(tactile, () => {
    depart.current = pince.current = null;
    setGeste(null);
  });

  // La molette seule fait défiler le panneau, qui passe sous la main :
  // rapprocher se demande, ⌘ sur Mac, Ctrl partout. Posée à la main, parce que
  // React ne laisse pas retenir la molette, et Ctrl agrandirait la fenêtre.
  const rouler = useRef<(e: WheelEvent) => void>(() => {});
  rouler.current = (e) => {
    if (!cadrage || !dessin || !molettePourLaCarte(e)) return;
    e.preventDefault();
    const facteur = (molette.current?.facteur ?? 1) * Math.exp(e.deltaY * 0.002);
    const carte = molette.current?.carte ?? objet;
    if (molette.current) window.clearTimeout(molette.current.minuterie);
    const minuterie = window.setTimeout(() => {
      molette.current = null;
      finir((c) => cadrageZoome(c, facteur), carte);
    }, 260);
    molette.current = { facteur, minuterie, carte };
    setGeste({ dx: 0, dy: 0, echelle: 1 / facteur });
  };
  const visible = !!dessin;
  useEffect(() => {
    const el = boite.current;
    if (!el) return;
    const surMolette = (e: WheelEvent) => rouler.current(e);
    el.addEventListener("wheel", surMolette, { passive: false });
    return () => el.removeEventListener("wheel", surMolette);
  }, [visible]);

  // Une carte redessinée efface le geste en cours d'affichage.
  useEffect(() => setGeste(null), [dessin, abandons]);

  if (!dessin) {
    return <div className="carte-cadreur vide" aria-hidden="true" />;
  }
  const [, , vw, vh] = dessin.viewbox;
  /** Millimètres du dessin par pixel de l'aperçu. */
  const mmParPx = () => vw / (boite.current?.clientWidth || 1);

  const deplace = (dx: number, dy: number) => (c: Cadrage) => cadrageDeplace(c, dx, dy, kmParMm(c, dessin));
  /** Un geste en butée ne change rien : le dessin ne viendra pas effacer
   *  l'aperçu, il faut le faire ici. */
  const finir = (f: (c: Cadrage) => Cadrage, depuis?: ObjetCarte) => {
    if (cadrage && JSON.stringify(f(cadrage)) === JSON.stringify(cadrage)) setGeste(null);
    onCadrage(f, depuis);
  };

  const apercu = (
      <div
        ref={boite}
        className={"carte-cadreur" + (geste ? " en-geste" : "") + (pose ? " en-pose" : "")}
        // Le rapport du dessin, à 260 px de haut au plus : la boîte rétrécit
        // en largeur plutôt que d'écraser la carte.
        // Au doigt, la hauteur vient de l'écran (`--carte-h`).
        style={{
          aspectRatio: `${vw} / ${vh}`,
          width: tactile
            ? `min(100%, calc(var(--carte-h) * ${vw / vh}))`
            : `min(100%, ${Math.round((260 * vw) / vh)}px)`,
        }}
        role="application"
        tabIndex={cadrage ? 0 : -1}
        aria-label={t("carte.cadrage")}
        aria-describedby={aide}
        onPointerDown={(e) => {
          if (!cadrage || e.button !== 0) return;
          if (tactile && !e.isPrimary) {
            // Un second doigt, le premier déjà sur le fond : ils pincent.
            const d = depart.current;
            if (!d || pose || pince.current) return;
            e.currentTarget.setPointerCapture(e.pointerId);
            const r = e.currentTarget.getBoundingClientRect();
            const doigts = new Map([
              [d.id, d.ici],
              [e.pointerId, { x: e.clientX, y: e.clientY }],
            ]);
            const milieu = { x: r.x + r.width / 2, y: r.y + r.height / 2 };
            pince.current = { doigts, milieu, debut: entre(doigts), carte: d.carte };
            depart.current = null;
            setGeste({ dx: 0, dy: 0, echelle: 1 });
            return;
          }
          if (pose && !tactile) {
            const r = e.currentTarget.getBoundingClientRect();
            onPoser([(e.clientX - r.x) / r.width, (e.clientY - r.y) / r.height], objet);
            return;
          }
          e.currentTarget.setPointerCapture(e.pointerId);
          const ici = { x: e.clientX, y: e.clientY };
          depart.current = { ...ici, ici, id: e.pointerId, carte: objet };
          if (!pose) setGeste({ dx: 0, dy: 0, echelle: 1 });
        }}
        onPointerMove={(e) => {
          const p = pince.current;
          if (p?.doigts.has(e.pointerId)) {
            p.doigts.set(e.pointerId, { x: e.clientX, y: e.clientY });
            return setGeste(gesteDePince(p));
          }
          if (!depart.current || depart.current.id !== e.pointerId) return;
          depart.current.ici = { x: e.clientX, y: e.clientY };
          if (pose) return;
          setGeste({ dx: e.clientX - depart.current.x, dy: e.clientY - depart.current.y, echelle: 1 });
        }}
        onPointerUp={(e) => {
          const p = pince.current;
          if (p?.doigts.has(e.pointerId)) {
            // Un doigt levé finit le geste ; l'autre ne tient plus rien.
            pince.current = null;
            const g = gesteDePince(p);
            const k = mmParPx();
            if (Math.abs(g.echelle - 1) < 0.01 && Math.hypot(g.dx, g.dy) < 3) return setGeste(null);
            return finir((c) => cadragePince(c, dessin, g.echelle, g.dx * k, g.dy * k), p.carte);
          }
          const d = depart.current;
          if (d && d.id !== e.pointerId) return;
          depart.current = null;
          if (!d || !cadrage) return;
          if (pose) {
            const r = e.currentTarget.getBoundingClientRect();
            const [u, v] = [(e.clientX - r.x) / r.width, (e.clientY - r.y) / r.height];
            // Sorti de l'aperçu, le doigt y renonce.
            if (u >= 0 && u <= 1 && v >= 0 && v <= 1) onPoser([u, v], d.carte);
            return;
          }
          const dx = (e.clientX - d.x) * mmParPx();
          const dy = (e.clientY - d.y) * mmParPx();
          if (Math.hypot(dx, dy) < 0.5) {
            setGeste(null);
            return;
          }
          finir(deplace(dx, dy), d.carte);
        }}
        onPointerCancel={() => {
          depart.current = pince.current = null;
          setGeste(null);
        }}
        onKeyDown={(e) => {
          if (!cadrage || e.metaKey || e.ctrlKey || e.altKey) return;
          if (pose && e.key === "Escape") {
            e.stopPropagation();
            return onPoser(undefined);
          }
          if (pose && e.key === "Enter") return onPoser([0.5, 0.5], objet);
          const deplacer: Record<string, [number, number]> = {
            ArrowLeft: [-1, 0],
            ArrowRight: [1, 0],
            ArrowUp: [0, -1],
            ArrowDown: [0, 1],
          };
          const f = deplacer[e.key]
            ? (c: Cadrage) => cadragePousse(c, dessin, ...deplacer[e.key])
            : e.key === "+" || e.key === "="
              ? (c: Cadrage) => cadrageZoome(c, PAS_ZOOM)
              : e.key === "-"
                ? (c: Cadrage) => cadrageZoome(c, 1 / PAS_ZOOM)
                : null;
          if (!f) return;
          // La touche s'arrête ici : à la fenêtre, une flèche pousse aussi
          // l'objet choisi, donc la carte entière.
          e.preventDefault();
          e.stopPropagation();
          finir(f);
        }}
      >
        <Dessin
          dessin={dessin}
          style={
            geste
              ? {
                  transform: `translate(${geste.dx * mmParPx()}px, ${geste.dy * mmParPx()}px) scale(${geste.echelle})`,
                  transformOrigin: `${vw / 2}px ${vh / 2}px`,
                }
              : undefined
          }
        />
        {!geste &&
          !pose &&
          lieux.map(
            (l) =>
              l.sur_la_carte && (
                <Poignee
                  key={l.id}
                  id={l.id}
                  nom={nomDeLieu(l)}
                  ou={l.sur_la_carte}
                  goutte={goutte}
                  tactile={tactile}
                  actif={l.id === ouvert}
                  carte={objet}
                  abandons={abandons}
                  onOuvrir={(auClavier) => onLieu(l.id, auClavier)}
                  onDeplacer={(du, dv, depuis) => onDeplacer(l.id, du, dv, depuis)}
                />
              ),
          )}
      </div>
  );
  return (
    <div className="carte-cadrage">
      {tactile ? <div className="iphone-carte-vue">{apercu}</div> : apercu}
      <p id={aide} className="props-aide carte-cadrage-aide">
        {tactile
          ? t(pose ? "carte.iphone.pose" : lieux.length ? "carte.iphone.aide.lieux" : "carte.iphone.aide")
          : t(pose ? "carte.ajout.pose.aide" : lieux.length ? "carte.cadrage.aide.lieux" : "carte.cadrage.aide", {
              touche: plateforme() === "mac" ? "⌘" : "Ctrl",
            })}
      </p>
      <button type="button" className="link carte-auto" disabled={!manuel} onClick={() => onCadrage(undefined)}>
        {t("carte.cadrage.auto")}
      </button>
    </div>
  );
}

/** La molette s'adresse-t-elle à la carte, ou au panneau qui défile ? */
export const molettePourLaCarte = (e: Pick<WheelEvent, "metaKey" | "ctrlKey">) => e.metaKey || e.ctrlKey;

type Point = { x: number; y: number };
interface Pince {
  doigts: Map<number, Point>;
  /** Le milieu de l'aperçu, à l'écran. */
  milieu: Point;
  /** L'écart des doigts et leur milieu, au départ. */
  debut: { ecart: number; x: number; y: number };
  carte: ObjetCarte;
}

const entre = (doigts: Map<number, Point>) => {
  const [a, b] = [...doigts.values()];
  return { ecart: Math.max(1, Math.hypot(a.x - b.x, a.y - b.y)), x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 };
};

/** L'échelle autour du milieu de l'aperçu, et le glissement qui garde sous les
 *  doigts ce qu'ils tenaient. */
function gesteDePince({ doigts, milieu, debut }: Pince) {
  const ici = entre(doigts);
  const echelle = ici.ecart / debut.ecart;
  return {
    echelle,
    dx: ici.x - milieu.x - echelle * (debut.x - milieu.x),
    dy: ici.y - milieu.y - echelle * (debut.y - milieu.y),
  };
}

/** iOS coupe un geste sans prévenir (appel, retour à l'accueil, écran tourné) :
 *  il n'a pas eu lieu. */
function useGesteCoupe(actif: boolean, arret: () => void) {
  const rappel = useRef(arret);
  rappel.current = arret;
  useEffect(() => {
    if (!actif) return;
    const couper = () => rappel.current();
    document.addEventListener("visibilitychange", couper);
    window.addEventListener("resize", couper);
    return () => {
      document.removeEventListener("visibilitychange", couper);
      window.removeEventListener("resize", couper);
    };
  }, [actif]);
}

/** Le pas d'une flèche sur une poignée, en fraction du dessin. */
export const PAS_POIGNEE = 0.02;

/** La poignée d'un lieu sur l'aperçu. Le geste n'écrit qu'au relâcher. */
function Poignee({
  id,
  nom,
  ou,
  goutte,
  tactile,
  actif,
  carte,
  abandons,
  onOuvrir,
  onDeplacer,
}: {
  id: string;
  nom: string;
  ou: [number, number];
  goutte: boolean;
  tactile: boolean;
  actif: boolean;
  carte: ObjetCarte;
  abandons: number;
  onOuvrir: (auClavier: boolean) => void;
  onDeplacer: (du: number, dv: number, depuis?: ObjetCarte) => void;
}) {
  const [glisse, setGlisse] = useState<{ dx: number; dy: number } | null>(null);
  const depart = useRef<{ x: number; y: number; carte: ObjetCarte } | null>(null);
  // Le moteur a redit où est le lieu (même au même endroit), ou le geste n'a
  // rien donné : la poignée rejoint le point.
  useEffect(() => setGlisse(null), [ou, abandons]);
  useGesteCoupe(tactile, () => {
    depart.current = null;
    setGlisse(null);
  });
  return (
    <button
      type="button"
      className={"carte-poignee" + (goutte ? " goutte" : "") + (actif ? " actif" : "") + (glisse ? " en-geste" : "")}
      style={{
        left: `${ou[0] * 100}%`,
        top: `${ou[1] * 100}%`,
        translate: glisse ? `${glisse.dx}px ${glisse.dy}px` : undefined,
      }}
      data-poignee={id}
      aria-label={t(tactile ? "carte.lieu.details" : "carte.poignee", { nom })}
      title={nom}
      onPointerDown={(e) => {
        e.stopPropagation();
        if (e.button !== 0 || (tactile && !e.isPrimary)) return;
        e.currentTarget.setPointerCapture(e.pointerId);
        depart.current = { x: e.clientX, y: e.clientY, carte };
      }}
      onPointerMove={(e) => {
        const d = depart.current;
        if (!d) return;
        e.stopPropagation();
        const [dx, dy] = [e.clientX - d.x, e.clientY - d.y];
        if (glisse || Math.hypot(dx, dy) > (tactile ? 6 : 3)) setGlisse({ dx, dy });
      }}
      onPointerUp={(e) => {
        e.stopPropagation();
        const d = depart.current;
        depart.current = null;
        const r = e.currentTarget.parentElement!.getBoundingClientRect();
        if (d && glisse) onDeplacer(glisse.dx / r.width, glisse.dy / r.height, d.carte);
      }}
      onPointerCancel={() => {
        depart.current = null;
        setGlisse(null);
      }}
      // `detail` compte les clics de la souris : zéro, c'est Entrée, Espace ou
      // une technologie d'assistance.
      onClick={(e) => !glisse && onOuvrir(e.detail === 0)}
      onKeyDown={(e) => {
        if (e.metaKey || e.ctrlKey || e.altKey) return;
        const vers: Record<string, [number, number]> = {
          ArrowLeft: [-PAS_POIGNEE, 0],
          ArrowRight: [PAS_POIGNEE, 0],
          ArrowUp: [0, -PAS_POIGNEE],
          ArrowDown: [0, PAS_POIGNEE],
        };
        const v = vers[e.key];
        if (!v) return;
        // Ni le cadrage ni l'objet choisi ne bougent avec elle.
        e.preventDefault();
        e.stopPropagation();
        onDeplacer(...v);
      }}
    />
  );
}
