// Le sélecteur de stickers (S-s2) : un sélecteur à part de celui des
// ornements, avec le même popover, le même geste et les mêmes refus.
//
// **Rangé par thème, puis tous.** Le thème de l'album passe d'abord, dans
// l'ordre où il nomme ses stickers ; le reste suit, sans doublon. Sans thème,
// un seul groupe. L'ordre vit dans `sticker.ts::groupes`, pas dans le
// manifeste : une PR de données ne déplace pas les groupes sous la main de
// quelqu'un.
//
// **Il montre des dessins, pas des noms**, en couleur (un sticker garde les
// siennes), et chaque bouton se nomme pour VoiceOver par le titre du pack, en
// FR ou en EN. Tout est bouton natif : Tab, Espace et Entrée suffisent, et
// Échap referme et rend le focus au bouton. Un groupe de boutons, pas un
// `listbox` : les flèches n'y naviguent pas, donc le rôle ne le promet pas. Un pack vide rend une phrase, jamais une grille vide.

import { useEffect, useRef, useState } from "react";
import { t } from "./i18n";
import { attributD, attributViewBox } from "./ornement";
import { usePanneauFixe } from "./panneauFixe";
import { groupes, Sticker, titre, useStickers } from "./sticker";
import { nomDuTheme } from "./ThemeChoix";

/** La grille des stickers proposés, rangée par thème. */
export function StickerPanel({
  onPick,
  themeId,
  style,
  className,
}: {
  onPick: (s: Sticker) => void;
  /** Le thème de l'album, s'il en a un. */
  themeId?: string;
  style?: React.CSSProperties;
  className?: string;
}) {
  // Le pack arrive après le premier rendu : le panneau se refait avec lui.
  useStickers();
  const liste = groupes(themeId);
  return (
    <div
      className={"orn-panel stk-panel" + (className ? ` ${className}` : "")}
      role="group"
      aria-label={t("sticker.ajouter")}
      style={style}
    >
      {liste.length === 0 ? (
        <p className="orn-vide sticker-vide">{t("sticker.vide")}</p>
      ) : (
        liste.map((g) => {
          const nom =
            g.cle === "theme" && g.theme
              ? t("sticker.groupe.theme", { nom: nomDuTheme(g.theme) })
              : t("sticker.groupe.tous");
          return (
            <div className="orn-groupe" key={g.cle} role="group" aria-label={nom}>
              <h4 className="orn-groupe-nom">{nom}</h4>
              <div className="orn-groupe-cases">
                {g.stickers.map((s) => (
                  <button
                    key={`${s.pack}/${s.id}`}
                    className="orn-option stk-option"
                    title={titre(s)}
                    aria-label={titre(s)}
                    onClick={() => onPick(s)}
                  >
                    <svg
                      className="orn-dessin"
                      aria-hidden="true"
                      viewBox={attributViewBox(s.dessin)}
                      preserveAspectRatio="xMidYMid meet"
                    >
                      {s.dessin.chemins.map((chemin, i) => (
                        <path
                          key={i}
                          d={attributD(chemin)}
                          fill={chemin.fill}
                          fillRule={chemin.evenodd ? "evenodd" : "nonzero"}
                        />
                      ))}
                    </svg>
                  </button>
                ))}
              </div>
            </div>
          );
        })
      )}
    </div>
  );
}

export function StickerPicker({
  onPick,
  themeId,
}: {
  onPick: (s: Sticker) => void;
  themeId?: string;
}) {
  const [open, setOpen] = useState(false);
  const root = useRef<HTMLDivElement>(null);
  const declencheur = useRef<HTMLButtonElement>(null);
  const fixe = usePanneauFixe(root, open);

  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      e.stopPropagation();
      setOpen(false);
      // Le bouton focalisé disparaît avec le panneau : le focus revient au
      // déclencheur, pas au corps de la page. Pas pour un clic dehors.
      declencheur.current?.focus();
    };
    const onDown = (e: MouseEvent) => {
      if (!root.current?.contains(e.target as Node)) setOpen(false);
    };
    window.addEventListener("keydown", onKey, true);
    window.addEventListener("mousedown", onDown);
    return () => {
      window.removeEventListener("keydown", onKey, true);
      window.removeEventListener("mousedown", onDown);
    };
  }, [open]);

  return (
    <div className="orn" ref={root}>
      <button
        ref={declencheur}
        className="link"
        onClick={() => setOpen((o) => !o)}
        title={t("sticker.ajouter.titre")}
        aria-expanded={open}
      >
        {t("sticker.ajouter")}
      </button>
      {open && (
        <StickerPanel
          style={fixe}
          themeId={themeId}
          onPick={(s) => {
            setOpen(false);
            onPick(s);
          }}
        />
      )}
    </div>
  );
}
