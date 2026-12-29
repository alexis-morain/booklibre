// Les réglages d'une carte entière, champ par champ : ce que le panneau de
// l'ordinateur et l'écran de l'iPhone montrent tous deux, chacun dans sa mise en
// page. Ils ne décident de rien : `useCarte` écrit.

import { useId, type CSSProperties } from "react";
import {
  attributsCalque,
  attributsHalo,
  attributViewBox,
  DessinCarte,
  EPAISSEUR_MAX_MM,
  EPAISSEUR_MIN_MM,
  FORMES,
  PALETTES,
  type Palette,
  TAILLE_MAX_MM,
  TAILLE_MIN_MM,
} from "./carte";
import { Choix, Couleur, Ligne, Mesure } from "./CarteChamps";
import { t } from "./i18n";
import { attributD } from "./ornement";
import type { Carte } from "./useCarte";

/** L'épaisseur du trajet tant que rien ne la règle, à peu près celle du dessin. */
const TRAJET_MM = 0.5;

export function Encres({ carte: { palette, infos, reglages, regler } }: { carte: Carte }) {
  // Le même réglage : sur un fond détaillé, la Sépia est une gravure.
  const nom = (p: Palette) =>
    t(p === "sepia" && reglages.fond === "detaille" ? "carte.palette.sepia.detaille" : `carte.palette.${p}`);
  return (
    <>
      <div className="carte-palettes" role="radiogroup" aria-label={t("carte.palette")}>
        {PALETTES.map((p) => {
          const n = infos?.nuanciers.find((x) => x.palette === p);
          const actif = p === palette;
          return (
            <button
              key={p}
              type="button"
              role="radio"
              aria-checked={actif}
              className={"carte-palette" + (actif ? " actif" : "")}
              title={nom(p)}
              aria-label={nom(p)}
              onClick={() => !actif && regler(() => ({ palette: p }))}
              onKeyDown={(e) => {
                const pas = e.key === "ArrowRight" || e.key === "ArrowDown" ? 1 : e.key === "ArrowLeft" || e.key === "ArrowUp" ? -1 : 0;
                if (!pas) return;
                e.preventDefault();
                const k = (PALETTES.indexOf(p) + pas + PALETTES.length) % PALETTES.length;
                regler(() => ({ palette: PALETTES[k] }));
                const voisin = e.currentTarget.parentElement?.children[k] as HTMLElement | undefined;
                voisin?.focus();
              }}
              tabIndex={actif ? 0 : -1}
            >
              <svg viewBox="0 0 40 28" aria-hidden="true">
                <rect width="40" height="28" fill={n?.mer ?? "var(--paper)"} />
                <path d="M6 22 C 8 12, 16 6, 24 9 S 36 14, 34 24 Z" fill={n?.terre ?? "var(--table)"} />
                <circle cx="24" cy="14" r="3.2" fill={n?.epingle ?? "var(--ink)"} />
              </svg>
            </button>
          );
        })}
      </div>
      <p className="props-aide carte-palette-nom">{nom(palette)}</p>
    </>
  );
}

export function Epingles({ carte: { forme, abandons, taille, couleurEpingle, reglages, regler } }: { carte: Carte }) {
  const ids = useId();
  return (
    <>
      <div className="fond-cibles" role="radiogroup" aria-label={t("carte.forme")}>
        {FORMES.map((f) => (
          <label key={f} className={"fond-cible" + (f === forme ? " actif" : "")}>
            <input
              type="radio"
              name={`${ids}-forme`}
              checked={f === forme}
              onChange={() => regler(() => ({ forme: f }))}
            />
            {t(`carte.forme.${f}`)}
          </label>
        ))}
      </div>
      <Mesure
        key={abandons}
        libelle={t("carte.taille")}
        valeur={taille}
        min={TAILLE_MIN_MM}
        max={TAILLE_MAX_MM}
        pas={0.5}
        onCommit={(v) => regler(() => ({ taille_mm: v }))}
      />
      <Couleur
        libelle={t("carte.couleur")}
        valeur={couleurEpingle}
        rendre={{ texte: t("carte.couleur.palette"), actif: reglages.couleur_epingle != null }}
        onCommit={(c) => regler(() => ({ couleur_epingle: c }))}
      />
    </>
  );
}

export function NomsEtTrait({ carte: { noms, relie, regler } }: { carte: Carte }) {
  return (
    <div className="carte-bascules">
      <label className="carte-bascule">
        <input type="checkbox" checked={noms} onChange={(e) => {
            const oui = e.target.checked;
            regler(() => ({ noms: oui }));
          }} />
        {t("carte.noms")}
      </label>
      <label className="carte-bascule">
        <input type="checkbox" checked={relie} onChange={(e) => {
            const oui = e.target.checked;
            regler(() => ({ relier: oui }));
          }} />
        {t("carte.relier")}
      </label>
    </div>
  );
}

export function Trajet({ carte: { trajet, abandons, couleurEpingle, reglerTrajet } }: { carte: Carte }) {
  return (
    <div className="carte-champ">
      <Choix<"droit" | "courbe">
        libelle={t("carte.trajet.trace")}
        valeur={trajet.courbe ? "courbe" : "droit"}
        options={[
          ["droit", t("carte.trajet.droit")],
          ["courbe", t("carte.trajet.courbe")],
        ]}
        onCommit={(v) => reglerTrajet({ courbe: v === "courbe" })}
      />
      <Choix<"auto" | "plein" | "pointille">
        libelle={t("carte.trajet.trait")}
        valeur={trajet.pointille == null ? "auto" : trajet.pointille ? "pointille" : "plein"}
        options={[
          ["auto", t("carte.trajet.auto")],
          ["plein", t("carte.trajet.plein")],
          ["pointille", t("carte.trajet.pointille")],
        ]}
        onCommit={(v) => reglerTrajet({ pointille: v === "auto" ? undefined : v === "pointille" })}
      />
      <Mesure
        key={abandons}
        libelle={t("carte.trajet.epaisseur")}
        valeur={trajet.epaisseur_mm ?? TRAJET_MM}
        min={EPAISSEUR_MIN_MM}
        max={EPAISSEUR_MAX_MM}
        pas={0.1}
        onCommit={(v) => reglerTrajet({ epaisseur_mm: v === TRAJET_MM ? undefined : v })}
      />
      <Couleur
        libelle={t("carte.trajet.couleur")}
        valeur={trajet.couleur ?? couleurEpingle}
        rendre={{ texte: t("carte.trajet.couleur.epingles"), actif: trajet.couleur != null }}
        onCommit={(couleur) => reglerTrajet({ couleur })}
      />
    </div>
  );
}

export function Habillage({ carte: { reglages, abandons, regler } }: { carte: Carte }) {
  return (
    <div key={abandons} className="carte-champ">
      <label className="carte-choix">
        <span className="reglage-libelle">{t("carte.titre")}</span>
        <Ligne valeur={reglages.titre ?? ""} nom={t("carte.titre")} onCommit={(titre) => regler(() => ({ titre }))} />
      </label>
      <label className="carte-choix">
        <span className="reglage-libelle">{t("carte.sous_titre")}</span>
        <Ligne
          valeur={reglages.sous_titre ?? ""}
          nom={t("carte.sous_titre")}
          onCommit={(sous_titre) => regler(() => ({ sous_titre }))}
        />
      </label>
      <div className="carte-bascules">
        <label className="carte-bascule">
          <input type="checkbox" checked={reglages.cadre ?? false} onChange={(e) => {
              const cadre = e.target.checked;
              regler(() => ({ cadre }));
            }} />
          {t("carte.cadre")}
        </label>
        <label className="carte-bascule">
          <input type="checkbox" checked={reglages.echelle ?? false} onChange={(e) => {
              const echelle = e.target.checked;
              regler(() => ({ echelle }));
            }} />
          {t("carte.echelle")}
        </label>
      </div>
    </div>
  );
}

/** Le dessin du moteur ; `style` le bouge pendant un geste. */
export function Dessin({ dessin, style }: { dessin: DessinCarte; style?: CSSProperties }) {
  return (
    <svg viewBox={attributViewBox(dessin)} preserveAspectRatio="none" aria-hidden="true">
      <g style={style}>
        {dessin.image && (
          <image href={dessin.image} x={dessin.viewbox[0]} y={dessin.viewbox[1]} width={dessin.viewbox[2]} height={dessin.viewbox[3]} preserveAspectRatio="none" />
        )}
        {dessin.calques.map((c, k) => (
          <g key={k} strokeLinejoin="round" strokeLinecap="round" {...attributsCalque(c)}>
            {c.chemins.map((ch, i) => (
              <path key={i} d={attributD(ch)} fillRule={ch.evenodd ? "evenodd" : "nonzero"} />
            ))}
          </g>
        ))}
        {dessin.textes?.map((x, k) => (
          <text key={k} x={x.x} y={x.y} fontSize={x.corps_mm} fill={x.encre} {...attributsHalo(x)} style={{ fontFamily: "var(--font-book)" }}>
            {x.texte}
          </text>
        ))}
      </g>
    </svg>
  );
}
