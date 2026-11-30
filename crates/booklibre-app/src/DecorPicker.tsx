// Le panneau « Décor » : les stickers et les ornements dans **un seul**
// panneau, un seul bouton de la barre contextuelle (à côté de « Bloc de
// texte »), une seule entrée du menu d'une page. Il remplace les deux
// sélecteurs d'avant, `StickerPicker` (S-s2) et `OrnementPicker` (6.3 s2), dont
// il reprend les règles une à une.
//
// **L'ordre** : les stickers du thème de l'album d'abord, dans l'ordre où le
// thème les nomme, puis les autres stickers, puis les ornements par famille
// (fleurons, filets, séparateurs). Le dessin en couleur passe avant le dessin à
// l'encre : c'est ce que quelqu'un qui cherche « un décor » veut d'abord, et un
// ornement prend la couleur qu'on lui règle après la pose. L'ordre vit dans
// `sticker.ts::groupes` et `ornement.ts::parFamille`, pas dans les manifestes :
// une PR de données ne déplace pas les groupes sous la main de quelqu'un.
//
// **Il montre des dessins, pas des noms** — en couleur pour un sticker (il garde
// les siennes), à l'encre pour un ornement —, et chaque bouton se nomme pour
// VoiceOver par le titre du pack, en FR ou en EN. Tout est bouton natif : Tab,
// Espace et Entrée suffisent, et Échap referme et rend le focus au bouton. Un
// groupe de boutons, pas un `listbox` : les flèches n'y naviguent pas, donc le
// rôle ne le promet pas. Un pack vide rend une phrase, jamais une grille vide :
// celle des stickers, celle des ornements, chacune à sa place.
//
// **Où il s'ouvre** : `placerPanneau` (`popover.ts`) le pose en position fixe,
// tout entier dans la fenêtre, sous le bouton ou retourné au-dessus, et le
// fait défiler en interne quand la fenêtre est plus petite que lui. La même
// grille s'ouvre au point d'un clic droit (`PanneauAuPointeur`).
//
// **Le focus après la pose reste au corps de la page, exprès.** Un bouton qui le
// garderait ferait renvoyer les flèches par le gestionnaire global d'`App` (un
// `BUTTON` focalisé garde ses touches), et le proxy de l'objet posé les
// prendrait pour marcher d'une case à l'autre au lieu de pousser l'objet.

import { forwardRef, useEffect, useRef, useState } from "react";
import { t } from "./i18n";
import {
  attributD,
  attributViewBox,
  Ornement,
  parFamille,
  titre as titreOrnement,
  titreDeFamille,
} from "./ornement";
import { usePanneauPlace } from "./panneauFixe";
import { groupes, Sticker, titre as titreSticker, useStickers } from "./sticker";
import { nomDuTheme } from "./ThemeChoix";

/** La grille : stickers puis ornements. */
export const DecorPanel = forwardRef<
  HTMLDivElement,
  {
    onPickSticker: (s: Sticker) => void;
    onPickOrnement: (o: Ornement) => void;
    /** Le thème de l'album, s'il en a un. */
    themeId?: string;
    style?: React.CSSProperties;
    className?: string;
  }
>(function DecorPanel({ onPickSticker, onPickOrnement, themeId, style, className }, ref) {
  // Le pack de stickers arrive après le premier rendu : le panneau se refait
  // avec lui. Celui des ornements est posé une fois au démarrage.
  useStickers();
  const lesStickers = groupes(themeId);
  const lesOrnements = parFamille();
  const avecTheme = lesStickers.some((g) => g.cle === "theme");
  return (
    <div
      ref={ref}
      className={"decor-panel" + (className ? ` ${className}` : "")}
      role="group"
      aria-label={t("decor.ajouter")}
      style={style}
    >
      {lesStickers.length === 0 ? (
        <p className="orn-vide sticker-vide">{t("sticker.vide")}</p>
      ) : (
        lesStickers.map((g) => {
          const nom =
            g.cle === "theme" && g.theme
              ? t("sticker.groupe.theme", { nom: nomDuTheme(g.theme) })
              : t(avecTheme ? "decor.groupe.autres" : "decor.groupe.stickers");
          return (
            <div className="orn-groupe" key={g.cle} role="group" aria-label={nom}>
              <h4 className="orn-groupe-nom">{nom}</h4>
              <div className="orn-groupe-cases">
                {g.stickers.map((s) => (
                  <button
                    key={`${s.pack}/${s.id}`}
                    className="orn-option stk-option"
                    title={titreSticker(s)}
                    aria-label={titreSticker(s)}
                    onClick={() => onPickSticker(s)}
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
      {/* Un moteur plus vieux que l'app ne rend aucun ornement, et c'est un
          état atteignable : une phrase, jamais une grille vide. */}
      {lesOrnements.length === 0 ? (
        <p className="orn-vide ornement-vide">{t("ornement.vide")}</p>
      ) : (
        lesOrnements.map(([famille, dedans], i) => {
          const nom = t("decor.groupe.ornements", { famille: titreDeFamille(famille) });
          return (
            <div
              className={"orn-groupe" + (i === 0 ? " orn-groupe-premier" : "")}
              key={famille}
              role="group"
              aria-label={nom}
            >
              <h4 className="orn-groupe-nom">{nom}</h4>
              <div className="orn-groupe-cases">
                {dedans.map((o) => (
                  <button
                    key={o.id}
                    className="orn-option"
                    title={titreOrnement(o)}
                    aria-label={titreOrnement(o)}
                    onClick={() => onPickOrnement(o)}
                  >
                    <svg
                      className="orn-dessin"
                      aria-hidden="true"
                      viewBox={attributViewBox(o.dessin)}
                      preserveAspectRatio="xMidYMid meet"
                    >
                      {o.dessin.chemins.map((chemin, j) => (
                        <path
                          key={j}
                          d={attributD(chemin)}
                          fill="currentColor"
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
});

/** Le bouton « Décor » et son panneau, dans la colonne des propriétés. */
export function DecorPicker({
  onPickSticker,
  onPickOrnement,
  themeId,
}: {
  onPickSticker: (s: Sticker) => void;
  onPickOrnement: (o: Ornement) => void;
  themeId?: string;
}) {
  const [open, setOpen] = useState(false);
  const root = useRef<HTMLDivElement>(null);
  const declencheur = useRef<HTMLButtonElement>(null);
  const panneau = useRef<HTMLDivElement>(null);
  const style = usePanneauPlace(
    panneau,
    () => root.current?.getBoundingClientRect() ?? null,
    open,
    { aDroite: true },
  );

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
        title={t("decor.ajouter.titre")}
        aria-expanded={open}
      >
        {t("decor.ajouter")}
      </button>
      {open && (
        <DecorPanel
          ref={panneau}
          style={style}
          themeId={themeId}
          onPickSticker={(s) => {
            setOpen(false);
            onPickSticker(s);
          }}
          onPickOrnement={(o) => {
            setOpen(false);
            onPickOrnement(o);
          }}
        />
      )}
    </div>
  );
}
