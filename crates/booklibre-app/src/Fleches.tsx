// Quatre boutons pour ce qu'un doigt glisse : une technologie d'assistance n'a
// que ceux-là.

import { t } from "./i18n";

export const Signe = ({ d }: { d: string }) => (
  <svg viewBox="0 0 24 24" width="22" height="22" aria-hidden="true">
    <path d={d} fill="none" stroke="currentColor" strokeWidth="1.8" />
  </svg>
);

const VERS = [
  ["ajout.vers.gauche", "M 20 12 H 4 M 10 6 L 4 12 L 10 18", -1, 0],
  ["ajout.vers.droite", "M 4 12 H 20 M 14 6 L 20 12 L 14 18", 1, 0],
  ["ajout.vers.haut", "M 12 20 V 4 M 6 10 L 12 4 L 18 10", 0, -1],
  ["ajout.vers.bas", "M 12 4 V 20 M 6 14 L 12 20 L 18 14", 0, 1],
] as const;

export function Fleches({
  butee,
  onPousser,
}: {
  /** Ce côté-là ne mène plus nulle part. */
  butee?: (x: number, y: number) => boolean;
  /** Un pas : −1, 0 ou 1 sur chaque axe, vers la droite et vers le bas. */
  onPousser: (x: number, y: number) => void;
}) {
  return (
    <>
      {VERS.map(([cle, d, x, y]) => (
        <button key={cle} type="button" aria-label={t(cle)} disabled={butee?.(x, y)} onClick={() => onPousser(x, y)}>
          <Signe d={d} />
        </button>
      ))}
    </>
  );
}
