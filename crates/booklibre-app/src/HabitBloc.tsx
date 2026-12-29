// L'allure d'une photo sur sa page : sa forme, son inclinaison, son bord blanc.
// Un réglage, un pas d'annulation ; les comptes sont dans `edits.ts`.

import { useEffect, useRef } from "react";
import type { Habit } from "./album";
import { BORD_MAX_MM } from "./cadre";
import { cheminSvg, CONTOURS, lireContour, traceDe, type Contour } from "./contour";
import type { Allure } from "./edits";
import { langue, t } from "./i18n";

export const FORMES: (Contour | null)[] = [null, ...CONTOURS];
/** Au-delà, une photo ne penche plus, elle tombe : la glissière s'arrête là et
 *  garde sa finesse, sauf pour une photo déjà posée plus loin. */
export const PENCHE_DEG = 15;
const VUE = { x: 1.5, y: 1.5, w: 15, h: 19 };

export const nomDeForme = (c: Contour | null) => t(`habit.forme.${c ?? "droite"}`);

/** Le dessin d'une forme, à la taille d'un bouton. */
export function GlypheForme({ contour }: { contour: Contour | null }) {
  // Le rond se montre rond, pas en œuf.
  const r = contour === "rond" ? { x: 1.5, y: 3.5, w: 15, h: 15 } : VUE;
  const d = contour ? cheminSvg(traceDe(contour, r)) : `M${r.x} ${r.y}h${r.w}v${r.h}h${-r.w}Z`;
  return (
    <svg viewBox="0 0 18 22" width="18" height="22" aria-hidden="true">
      <path d={d} fill="currentColor" fillOpacity="0.16" stroke="currentColor" strokeWidth="1.3" />
    </svg>
  );
}

export const nombre = (n: number) =>
  n.toLocaleString(langue(), { maximumFractionDigits: 1 });

/** L'inclinaison telle qu'on la lit : à droite, dans le sens des aiguilles. Le
 *  moteur compte dans l'autre. */
export const versLaDroite = (angle: number) => (angle === 0 ? 0 : -angle);
export const direInclinaison = (n: number) =>
  n === 0
    ? t("habit.inclinaison.droite")
    : t(n > 0 ? "habit.inclinaison.vers.droite" : "habit.inclinaison.vers.gauche", {
        n: nombre(Math.abs(n)),
      });

export function HabitBloc({
  habit,
  pose,
  propre,
  onDraft,
  onHabiller,
}: {
  /** Ce que la photo montre, geste compris. */
  habit: Habit;
  /** Ce qu'elle porte dans l'album : d'où part une glissière. */
  pose: Habit;
  /** Elle a une allure à elle : on peut lui rendre celle de sa disposition. */
  propre: boolean;
  onDraft: (h: Habit | undefined) => void;
  onHabiller: (a: Allure | null) => void;
}) {
  const forme = lireContour(habit.contour);
  const angle = versLaDroite(habit.angle ?? 0);
  const bord = habit.bord_mm ?? 0;
  const butee = Math.max(PENCHE_DEG, Math.ceil(Math.abs(pose.angle ?? 0)));
  return (
    <div className="reglage-bloc habit-bloc">
      <div className="habit-formes" role="group" aria-label={t("habit.forme")}>
        {FORMES.map((c) => (
          <button
            key={c ?? "droite"}
            type="button"
            className="habit-forme"
            aria-pressed={forme === c}
            aria-label={nomDeForme(c)}
            title={nomDeForme(c)}
            onClick={() => onHabiller({ contour: c })}
          >
            <GlypheForme contour={c} />
          </button>
        ))}
      </div>
      <Glissiere
        nom={t("habit.inclinaison")}
        min={-butee}
        max={butee}
        valeur={angle}
        montree={`${nombre(angle)}°`}
        dite={direInclinaison(angle)}
        onDraft={(n) => onDraft(n === null ? undefined : { ...pose, angle: versLaDroite(n) })}
        onFin={(n) => onHabiller({ angle: versLaDroite(n) })}
      />
      <Glissiere
        nom={t("habit.bord")}
        min={0}
        max={BORD_MAX_MM}
        valeur={bord}
        montree={`${nombre(bord)} mm`}
        dite={`${nombre(bord)} mm`}
        onDraft={(n) => onDraft(n === null ? undefined : { ...pose, bord_mm: n })}
        onFin={(n) => onHabiller({ bord_mm: n })}
      />
      {propre && (
        <button type="button" className="link reglage-rendre" onClick={() => onHabiller(null)}>
          {t("habit.origine")}
        </button>
      )}
    </div>
  );
}

/** Une glissière qui n'écrit qu'au relâchement ; au clavier, à chaque pas. */
function Glissiere({
  nom,
  min,
  max,
  valeur,
  montree,
  dite,
  onDraft,
  onFin,
}: {
  nom: string;
  min: number;
  max: number;
  valeur: number;
  montree: string;
  dite: string;
  /** `null` : le geste est fini, ou n'a pas eu lieu. */
  onDraft: (n: number | null) => void;
  onFin: (n: number) => void;
}) {
  const enMain = useRef(false);
  const dernier = useRef<number | null>(null);
  // Toujours les rappels du dernier rendu : le geste en traverse plusieurs.
  const rappels = useRef({ onDraft, onFin });
  rappels.current = { onDraft, onFin };
  const debrancher = useRef(() => {});
  useEffect(
    () => () => {
      debrancher.current();
      if (enMain.current) rappels.current.onDraft(null);
    },
    [],
  );
  const lacher = (ecrire: boolean) => {
    debrancher.current();
    if (!enMain.current) return;
    enMain.current = false;
    if (ecrire && dernier.current !== null) rappels.current.onFin(dernier.current);
    rappels.current.onDraft(null);
  };
  const prendre = () => {
    debrancher.current();
    enMain.current = true;
    dernier.current = null;
    // Sur la fenêtre : le doigt se lève souvent hors de la glissière.
    const leve = () => lacher(true);
    const annule = () => lacher(false);
    window.addEventListener("pointerup", leve);
    window.addEventListener("pointercancel", annule);
    window.addEventListener("blur", leve);
    debrancher.current = () => {
      window.removeEventListener("pointerup", leve);
      window.removeEventListener("pointercancel", annule);
      window.removeEventListener("blur", leve);
      debrancher.current = () => {};
    };
  };
  return (
    <label className="reglage-champ">
      <span className="reglage-libelle">{nom}</span>
      <input
        type="range"
        min={min}
        max={max}
        step={0.5}
        value={valeur}
        aria-label={nom}
        aria-valuetext={dite}
        onPointerDown={prendre}
        onChange={(e) => {
          const n = Number(e.target.value);
          if (!enMain.current) return onFin(n);
          dernier.current = n;
          onDraft(n);
        }}
      />
      <output className="reglage-valeur typed">{montree}</output>
    </label>
  );
}
