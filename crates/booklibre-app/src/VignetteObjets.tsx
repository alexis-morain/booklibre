// Ce qu'une vignette de planche porte en plus de ses photos : légendes, titre
// de chapitre, textes, cartes, ornements, stickers, aplats. Le même peintre que
// l'éditeur et les ouvertures (`SceneCanvas`), au corps imprimé ; les photos
// restent les images de `MiniSpread`, déjà réduites et mises en cache.

import { memo, useLayoutEffect, useMemo, useRef, useState, useSyncExternalStore } from "react";
import { type Album, type Spread, spreadGeometry } from "./album";
import { famillesLegendes, measureMm, substituer, surLaFace, tourDeFace } from "./font";
import { SceneCanvas } from "./SceneCanvas";
import { type Scene, sceneOf } from "./scene";

export type Couche = "sous" | "sur";

/** Quelles couches cette planche demande : aucune pour des photos nues, qui
 *  sont le gros d'un album et ne coûtent donc rien de plus. Sur l'iPhone, une
 *  légende ne se lirait pas et la page de texte a sa propre taille : seuls les
 *  objets posés comptent. */
export function couchesDe(s: Spread, legere = false): Record<Couche, boolean> {
  const objets = s.objets ?? [];
  const ecrits = !!s.caption || !!s.text?.trim() || s.slots.some((x) => x.caption);
  return {
    sous: objets.some((o) => o.type === "forme"),
    sur: objets.some((o) => o.type !== "forme") || (!legere && ecrits),
  };
}

/** Les seuls objets posés, pour la vignette de l'iPhone. */
export const allegee = (s: Scene): Scene => ({
  ...s,
  objects: s.objects.filter((o) => !["text", "photo_caption", "chapter_caption"].includes(o.role.role)),
});

// Le dessin d'une carte se lit à la peinture et arrive après elle (`App`, à la
// suite d'une annulation par exemple) : la vignette se repeint alors.
let tourCartes = 0;
const auxCartes = new Set<() => void>();
export function cartesRedessinees(): void {
  tourCartes++;
  auxCartes.forEach((f) => f());
}
const surLesCartes = (f: () => void) => {
  auxCartes.add(f);
  return () => void auxCartes.delete(f);
};
const lireTourCartes = () => tourCartes;

/** Retenue : la grille se redessine à chaque clic, le canvas seulement quand la
 *  planche, l'album ou une police change. */
export const VignetteObjets = memo(function VignetteObjets({
  album,
  spread,
  couche,
  legere,
}: {
  album: Album;
  spread: Spread;
  couche: Couche;
  legere: boolean;
}) {
  const boite = useRef<HTMLSpanElement>(null);
  const canvas = useRef<HTMLCanvasElement>(null);
  const [largeur, setLargeur] = useState(0);
  // Une face qui arrive déplace les lignes.
  const tour = useSyncExternalStore(surLaFace, tourDeFace, tourDeFace);

  useSyncExternalStore(surLesCartes, lireTourCartes, lireTourCartes);

  useLayoutEffect(() => {
    const el = boite.current;
    if (!el) return;
    setLargeur(el.clientWidth);
    const ro = new ResizeObserver(([e]) => setLargeur(e.contentRect.width));
    ro.observe(el);
    return () => ro.disconnect();
  }, []);

  // WebKit garde les pixels d'un canvas retiré jusqu'au ramasse-miettes.
  const pret = largeur > 0;
  useLayoutEffect(() => {
    const c = canvas.current;
    return () => {
      if (c) c.width = c.height = 0;
    };
  }, [pret]);

  const geom = useMemo(() => spreadGeometry(album), [album]);
  const scene = useMemo(() => {
    const s = substituer(sceneOf(spread, geom, measureMm, ...famillesLegendes(album)));
    return legere ? allegee(s) : s;
    // `tour` : les largeurs mesurées changent avec les polices chargées.
  }, [spread, geom, album, legere, tour]);
  return (
    <span ref={boite} className="mini-objets" aria-hidden="true">
      {pret && <SceneCanvas scene={scene} geom={geom} mm={largeur / geom.w} fidele couche={couche} canvasRef={canvas} />}
    </span>
  );
});
