// Ce qu'une photo à contour et un aplat demandent au DOM : un tracé SVG au
// repère de leur boîte. Le canvas trace les mêmes chemins (`SceneCanvas`), le
// moteur aussi (`pdf.rs::contour_op`).

import { cheminSvg, traceDe, type Contour } from "./contour";

const chemin = (w: number, h: number, contour?: Contour | null) =>
  contour ? cheminSvg(traceDe(contour, { x: 0, y: 0, w, h })) : `M0 0H${w}V${h}H0Z`;

type Boite = {
  /** La taille en millimètres : l'échelle du tracé. */
  w: number;
  h: number;
  contour?: Contour | null;
  /** Où la boîte se pose, et sa rotation. */
  style: React.CSSProperties;
};

/** Le bord blanc, sous la photo : un trait de deux fois sa largeur, dont la
 *  moitié du dedans disparaît sous elle. */
export function BordBlanc({ w, h, contour, style, bordMm }: Boite & { bordMm: number }) {
  return (
    <svg
      className="photo-bord"
      viewBox={`0 0 ${w} ${h}`}
      preserveAspectRatio="none"
      style={style}
      aria-hidden="true"
    >
      <path d={chemin(w, h, contour)} fill="#fff" stroke="#fff" strokeWidth={2 * bordMm} />
    </svg>
  );
}

/** Un aplat uni. Seul son tracé prend la souris, pas ses coins coupés. */
export function Aplat({
  w,
  h,
  contour,
  style,
  couleur,
  className,
  onClick,
}: Boite & {
  couleur: string;
  className: string;
  onClick?: (e: React.MouseEvent) => void;
}) {
  return (
    <svg
      className={className}
      viewBox={`0 0 ${w} ${h}`}
      preserveAspectRatio="none"
      style={{ ...style, pointerEvents: "none" }}
      onClick={onClick}
      aria-hidden="true"
    >
      <path
        d={chemin(w, h, contour)}
        fill={couleur}
        style={onClick && { pointerEvents: "auto" }}
      />
    </svg>
  );
}
