// Les champs du panneau Carte : chacun garde son brouillon pendant le geste et
// ne s'écrit qu'à sa fin, en un seul pas d'annulation.

import { useEffect, useRef, useState } from "react";
import { t } from "./i18n";

/** Une mesure en millimètres, à la glissière : elle s'écrit au relâcher, de la
 *  souris comme de la touche. Le brouillon reste affiché jusqu'à ce que la
 *  carte le porte : sinon l'appui suivant repartirait de l'ancienne valeur. */
export function Mesure({
  libelle,
  nom = libelle,
  valeur,
  min,
  max,
  pas,
  onCommit,
}: {
  libelle: string;
  /** Le nom dit par une technologie d'assistance. */
  nom?: string;
  valeur: number;
  min: number;
  max: number;
  pas: number;
  onCommit: (v: number) => void;
}) {
  const [brouillon, setBrouillon] = useState<number | null>(null);
  const enGeste = useRef(false);
  /** La dernière valeur demandée, écrite ou en route. */
  const demandee = useRef(valeur);
  if (brouillon === null) demandee.current = valeur;
  useEffect(() => setBrouillon((b) => (b === valeur ? null : b)), [valeur]);
  const v = brouillon ?? valeur;
  const demander = (n: number) => {
    if (n !== demandee.current) onCommit(n);
    else if (n === valeur) setBrouillon(null);
    demandee.current = n;
  };
  const fin = () => {
    enGeste.current = false;
    if (brouillon !== null) demander(brouillon);
  };
  const dit = t("carte.taille.v", { v: v.toLocaleString() });
  return (
    <label className="reglage-champ carte-taille">
      <span className="reglage-libelle">{libelle}</span>
      <input
        type="range"
        min={min}
        max={max}
        step={pas}
        value={v}
        aria-label={nom}
        aria-valuetext={dit}
        onPointerDown={() => {
          enGeste.current = true;
        }}
        onPointerUp={fin}
        onKeyDown={() => {
          enGeste.current = true;
        }}
        onKeyUp={fin}
        onBlur={fin}
        onChange={(e) => {
          const n = Number(e.target.value);
          setBrouillon(n);
          // Ni souris ni touche : une technologie d'assistance.
          if (!enGeste.current) demander(n);
        }}
      />
      <span className="reglage-valeur typed">{dit}</span>
    </label>
  );
}

/** Une couleur, et le lien qui rend celle dont elle hérite. Le sélecteur natif
 *  s'écrit à sa fermeture (son événement `change`), pas à chaque teinte
 *  survolée. */
export function Couleur({
  libelle,
  nom = libelle,
  valeur,
  rendre,
  onCommit,
}: {
  libelle: string;
  nom?: string;
  valeur: string;
  /** Le texte du lien, et s'il a quelque chose à rendre. */
  rendre: { texte: string; actif: boolean };
  onCommit: (c: string | undefined) => void;
}) {
  const ref = useRef<HTMLInputElement>(null);
  const rappel = useRef(onCommit);
  rappel.current = onCommit;
  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    const surChange = () => rappel.current(el.value.toLowerCase());
    el.addEventListener("change", surChange);
    return () => el.removeEventListener("change", surChange);
  }, []);
  // La couleur de la palette arrive après le premier rendu : elle se pose dans
  // le champ en place. Le recréer lui retirerait son écouteur.
  useEffect(() => {
    if (ref.current) ref.current.value = valeur;
  }, [valeur]);
  return (
    <div className="carte-couleur">
      <label className="carte-bascule">
        <input ref={ref} type="color" defaultValue={valeur} aria-label={nom} />
        {libelle}
      </label>
      <button type="button" className="link" disabled={!rendre.actif} onClick={() => onCommit(undefined)}>
        {rendre.texte}
      </button>
    </div>
  );
}

/** Une ligne de texte, écrite en quittant le champ ou par Entrée ; Échap rend
 *  ce qui était écrit. */
export function Ligne({
  valeur,
  nom,
  placeholder,
  className,
  autoFocus,
  onCommit,
}: {
  valeur: string;
  nom: string;
  placeholder?: string;
  className?: string;
  autoFocus?: boolean;
  onCommit: (v: string | undefined) => void;
}) {
  const [texte, setTexte] = useState(valeur);
  useEffect(() => setTexte(valeur), [valeur]);
  return (
    <input
      type="text"
      className={className}
      value={texte}
      placeholder={placeholder}
      aria-label={nom}
      autoFocus={autoFocus}
      onChange={(e) => setTexte(e.target.value)}
      onBlur={() => {
        if (texte.trim() !== valeur.trim()) onCommit(texte.trim() === "" ? undefined : texte);
      }}
      onKeyDown={(e) => {
        if (e.key === "Enter") e.currentTarget.blur();
        if (e.key === "Escape") {
          const champ = e.currentTarget;
          setTexte(valeur);
          requestAnimationFrame(() => champ.blur());
        }
      }}
    />
  );
}

/** Un choix dans une liste fermée. */
export function Choix<V extends string>({
  libelle,
  nom = libelle,
  valeur,
  options,
  onCommit,
}: {
  libelle: string;
  nom?: string;
  valeur: V;
  options: [V, string][];
  onCommit: (v: V) => void;
}) {
  return (
    <label className="carte-choix">
      <span className="reglage-libelle">{libelle}</span>
      <select value={valeur} aria-label={nom} onChange={(e) => onCommit(e.target.value as V)}>
        {options.map(([v, texte]) => (
          <option key={v} value={v}>
            {texte}
          </option>
        ))}
      </select>
    </label>
  );
}
