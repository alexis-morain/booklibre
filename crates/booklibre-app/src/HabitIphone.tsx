// L'allure d'une photo sur sa page, au doigt : les réglages de `HabitBloc.tsx`,
// en boutons. Un appui, un pas d'annulation ; les comptes sont dans `edits.ts`.

import { Rangee } from "./AjoutsIphone";
import type { Habit } from "./album";
import { BORD_MAX_MM } from "./cadre";
import { lireContour } from "./contour";
import type { Allure } from "./edits";
import { Signe } from "./Fleches";
import { direInclinaison, FORMES, GlypheForme, nombre, nomDeForme, PENCHE_DEG, versLaDroite } from "./HabitBloc";
import { t } from "./i18n";
import type { Pas } from "./retouche";

/** Le cran suivant : un demi-degré venu de l'ordinateur retombe sur un nombre
 *  rond. `null` : la butée. Une photo posée au-delà ne peut qu'en revenir. */
export function cranSuivant(v: number, sens: 1 | -1, min: number, max: number): number | null {
  const n = sens === 1 ? Math.floor(v + 1e-6) + 1 : Math.ceil(v - 1e-6) - 1;
  return (sens === 1 ? n > max : n < min) ? null : n;
}

export function HabitIphone({
  habit,
  propre,
  onHabiller,
}: {
  /** Ce que la photo porte, l'allure de sa disposition comprise. */
  habit: Habit;
  /** Elle a une allure à elle : on peut lui rendre celle de sa disposition. */
  propre: boolean;
  onHabiller: (pas: Pas, a: Allure | null) => void;
}) {
  const forme = lireContour(habit.contour);
  const angle = versLaDroite(habit.angle ?? 0);
  const bord = habit.bord_mm ?? 0;
  const cran = (nom: string, d: string, vers: number | null, poser: (n: number) => void) => (
    // Pas `disabled` : à la butée, le bouton perdrait le focus sous VoiceOver.
    <button aria-label={nom} aria-disabled={vers === null} onClick={() => vers !== null && poser(vers)}>
      <Signe d={d} />
    </button>
  );
  const pencher = (n: number) => onHabiller("pencherPhoto", { angle: versLaDroite(n) });
  const border = (n: number) => onHabiller("borderPhoto", { bord_mm: n });
  return (
    <div>
      <Rangee nom={t("habit.forme")} valeur={nomDeForme(forme)}>
        {FORMES.map((c) => (
          <button
            key={c ?? "droite"}
            aria-label={nomDeForme(c)}
            aria-pressed={forme === c}
            // Un contour inconnu se montre rectangle, et s'enlève quand même.
            onClick={() => (habit.contour ?? null) !== c && onHabiller("formePhoto", { contour: c })}
          >
            <GlypheForme contour={c} />
          </button>
        ))}
      </Rangee>
      <Rangee nom={t("habit.inclinaison")} valeur={angle === 0 ? "0°" : direInclinaison(angle)}>
        {cran(
          t("habit.pencher.gauche"),
          "M 5 12 A 7 7 0 1 0 9 5.7 M 9 1.5 V 6.2 H 13.5",
          cranSuivant(angle, -1, -PENCHE_DEG, PENCHE_DEG),
          pencher,
        )}
        {cran(
          t("habit.pencher.droite"),
          "M 19 12 A 7 7 0 1 1 15 5.7 M 15 1.5 V 6.2 H 10.5",
          cranSuivant(angle, 1, -PENCHE_DEG, PENCHE_DEG),
          pencher,
        )}
      </Rangee>
      <Rangee nom={t("habit.bord")} valeur={`${nombre(bord)} mm`}>
        {cran(t("habit.bord.moins"), "M 5 12 H 19", cranSuivant(bord, -1, 0, BORD_MAX_MM), border)}
        {cran(t("habit.bord.plus"), "M 5 12 H 19 M 12 5 V 19", cranSuivant(bord, 1, 0, BORD_MAX_MM), border)}
      </Rangee>
      {propre && (
        <button
          className="iphone-secondaire"
          onClick={(e) => {
            // Le bouton s'en va avec l'allure : le focus passe à la feuille.
            e.currentTarget.closest<HTMLElement>("[role=dialog]")?.focus({ preventScroll: true });
            onHabiller("allurePhoto", null);
          }}
        >
          {t("habit.origine")}
        </button>
      )}
    </div>
  );
}
