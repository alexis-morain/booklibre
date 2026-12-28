// La main sur une photo choisie : la glisser la déplace sur sa page, deux
// doigts l'agrandissent et la portent. Un geste, une écriture.
//
// Les écouteurs vivent sur la fenêtre, pas sur la photo : une photo posée passe
// devant les plus grandes, donc son élément change de rang au milieu du geste,
// et un élément déplacé dans le DOM perd la capture du pointeur.

import {
  deplacerCadre,
  tailleDuCadre,
  tailleMax,
  tailleMin,
  taillerCadre,
  type Cadre,
  type Lieu,
  type Reperes,
} from "./cadre";

/** À moins de trois centièmes de sa taille d'origine, la photo la reprend. */
const CRAN_PLEIN = 3;

type Doigt = { x: number; y: number };

/** Le cadre `base` sous deux doigts passés de `avant` à `ici`. */
export function pincer(
  base: Cadre | null,
  avant: [Doigt, Doigt],
  ici: [Doigt, Doigt],
  mm: number,
  lieu: Lieu,
  reperes?: Reperes,
): Cadre | null {
  const ecart = ([a, b]: [Doigt, Doigt]) => Math.max(1, Math.hypot(a.x - b.x, a.y - b.y));
  const milieu = ([a, b]: [Doigt, Doigt]) => ({ x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 });
  const brut = (tailleDuCadre(base, lieu) * ecart(ici)) / ecart(avant);
  const taille = Math.abs(brut - 100) < CRAN_PLEIN ? 100 : brut;
  const tenue = Math.min(Math.max(taille, tailleMin(lieu)), tailleMax(lieu));
  const [m0, m] = [milieu(avant), milieu(ici)];
  return deplacerCadre(
    taillerCadre(base, tenue, lieu),
    (m.x - m0.x) / mm,
    (m.y - m0.y) / mm,
    lieu,
    reperes,
  );
}

export interface Saisie {
  abandonner: () => void;
}

export function saisirPhoto(
  e: { pointerId: number; clientX: number; clientY: number; pointerType: string },
  {
    depart,
    lieu,
    reperes,
    mm,
    seuil,
    seul = true,
    onBrouillon,
    onFin,
  }: {
    depart: Cadre | null;
    lieu: Lieu;
    reperes: Reperes;
    /** Un millimètre en pixels. */
    mm: number;
    /** Ce qu'un pointeur parcourt, en pixels, avant que ce soit un geste. */
    seuil: number;
    /** Faux : un doigt seul ne déplace rien, il en attend un second. */
    seul?: boolean;
    onBrouillon: (c: Cadre | null) => void;
    /** Le geste a fini sur cette place ; `undefined` : il n'a pas eu lieu. */
    onFin: (c: Cadre | null | undefined) => void;
  },
): Saisie {
  const doigts = new Map<number, Doigt>([[e.pointerId, { x: e.clientX, y: e.clientY }]]);
  let origine: Doigt = { x: e.clientX, y: e.clientY };
  let base = depart;
  let pince: [Doigt, Doigt] | null = null;
  let bouge = false;
  let dernier: Cadre | null | undefined;

  const montrer = (c: Cadre | null) => {
    dernier = c;
    onBrouillon(c);
  };
  const bouger = (ev: PointerEvent) => {
    if (!doigts.has(ev.pointerId)) return;
    doigts.set(ev.pointerId, { x: ev.clientX, y: ev.clientY });
    if (pince) {
      montrer(pincer(base, pince, [...doigts.values()] as [Doigt, Doigt], mm, lieu, reperes));
      return;
    }
    if (!seul) return;
    if (!bouge) {
      const [ex, ey] = [ev.clientX - origine.x, ev.clientY - origine.y];
      const parcouru = Math.hypot(ex, ey);
      if (parcouru < seuil) return;
      bouge = true;
      // Partir du seuil, pas d'ici : la photo ne saute pas, et une main partie
      // vite ne la laisse pas en arrière.
      origine = {
        x: origine.x + (ex / parcouru) * seuil,
        y: origine.y + (ey / parcouru) * seuil,
      };
    }
    const [dx, dy] = [ev.clientX - origine.x, ev.clientY - origine.y];
    montrer(deplacerCadre(base, dx / mm, dy / mm, lieu, reperes));
  };
  const second = (ev: PointerEvent) => {
    if (ev.pointerType !== "touch" || doigts.has(ev.pointerId)) return;
    // Le deuxième doigt est à la photo, où qu'il se pose.
    ev.stopPropagation();
    if (doigts.size >= 2) return;
    doigts.set(ev.pointerId, { x: ev.clientX, y: ev.clientY });
    base = dernier === undefined ? base : dernier;
    pince = [...doigts.values()] as [Doigt, Doigt];
    bouge = true;
  };
  const lever = (ev: PointerEvent) => {
    if (doigts.has(ev.pointerId)) finir(ev.type === "pointerup");
  };
  const touche = (ev: KeyboardEvent) => {
    if (ev.key !== "Escape" || !bouge) return;
    ev.preventDefault();
    ev.stopPropagation();
    finir(false);
  };
  const abandonner = () => finir(false);
  const cache = () => document.hidden && abandonner();
  let fini = false;
  const finir = (ecrire: boolean) => {
    if (fini) return;
    fini = true;
    window.removeEventListener("pointermove", bouger);
    window.removeEventListener("pointerdown", second, true);
    window.removeEventListener("pointerup", lever);
    window.removeEventListener("pointercancel", lever);
    window.removeEventListener("keydown", touche, true);
    window.removeEventListener("blur", abandonner);
    window.removeEventListener("resize", abandonner);
    document.removeEventListener("visibilitychange", cache);
    if (bouge) sansClic();
    onFin(ecrire ? dernier : undefined);
  };
  window.addEventListener("pointermove", bouger);
  window.addEventListener("pointerdown", second, true);
  window.addEventListener("pointerup", lever);
  window.addEventListener("pointercancel", lever);
  window.addEventListener("keydown", touche, true);
  window.addEventListener("blur", abandonner);
  window.addEventListener("resize", abandonner);
  document.addEventListener("visibilitychange", cache);
  return { abandonner };
}

/** Le clic qui ferme un glissement ne choisit ni ne lâche rien. */
function sansClic() {
  const avaler = (ev: MouseEvent) => {
    ev.stopPropagation();
    ev.preventDefault();
    oublier();
  };
  const oublier = () => window.removeEventListener("click", avaler, true);
  window.addEventListener("click", avaler, true);
  window.setTimeout(oublier, 100);
}
