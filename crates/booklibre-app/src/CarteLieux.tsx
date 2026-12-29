// Les lieux d'une carte, dans le panneau (K1) : la liste, les détails d'un lieu
// (repliés, un seul ouvert à la fois) et l'ajout d'un lieu par son nom.
//
// La recherche vit dans le moteur (`places::chercher_carte`, les villes
// embarquées) : rien ne part de la machine.

import { useEffect, useId, useRef, useState } from "react";
import { champRendu } from "./annulation";
import { chercherLieux } from "./bridge";
import { Choix, Couleur, Ligne, Mesure } from "./CarteChamps";
import {
  COTES,
  Cote,
  FORMES,
  Forme,
  LieuDeCarte,
  ReglageLieu,
  TAILLE_MAX_MM,
  TAILLE_MIN_MM,
  Ville,
} from "./carte";
import { Fleches } from "./Fleches";
import { langue, t } from "./i18n";
import { Chevron } from "./icons";

/** Le nom qu'on montre d'un lieu. */
export const nomDeLieu = (l: LieuDeCarte) => l.renomme || l.nom || t("carte.lieu.sans_nom");

export function Lieux({
  lieux,
  reglages,
  carte,
  ouvert,
  detaillable,
  onOuvrir,
  onEchap,
  onLieu,
  onOrdre,
  onRetirer,
  onPousser,
}: {
  lieux: LieuDeCarte[];
  reglages: Record<string, ReglageLieu>;
  /** La couleur et la taille des épingles de la carte, dont un lieu hérite. */
  carte: { couleur: string; taille: number };
  ouvert: string | null;
  /** Une carte de voyage garde ses repères et ses étapes : ni style, ni ordre. */
  detaillable: boolean;
  onOuvrir: (id: string | null) => void;
  /** Échap dans les détails d'un lieu : le focus retourne à son épingle. */
  onEchap: (id: string) => void;
  onLieu: (id: string, l: ReglageLieu) => void;
  onOrdre: (id: string, pas: -1 | 1) => void;
  onRetirer: (id: string) => void;
  /** Déplacer un lieu d'un pas : des boutons, là où il n'y a pas de flèches. */
  onPousser?: (id: string, x: number, y: number) => void;
}) {
  const liste = useRef<HTMLUListElement>(null);
  useEffect(() => {
    if (ouvert) liste.current?.querySelector(".carte-lieu-details")?.scrollIntoView({ block: "nearest" });
  }, [ouvert]);

  // Une ligne qui change de rang peut perdre le focus : le bouton qui l'a
  // déplacée le reprend, pour que l'appui suivant continue.
  const bouge = useRef<{ id: string; pas: -1 | 1 } | null>(null);
  const rangs = lieux.map((l) => l.id).join("|");
  useEffect(() => {
    const b = bouge.current;
    bouge.current = null;
    if (b) liste.current?.querySelector<HTMLElement>(`[data-ordre="${b.pas}"]`)?.focus();
  }, [rangs]);

  return (
    <ul ref={liste} className="carte-lieux">
      {lieux.map((l, i) => (
        <Lieu
          key={l.id}
          lieu={l}
          reglage={reglages[l.id] ?? {}}
          carte={carte}
          rang={{ premier: i === 0, dernier: i === lieux.length - 1 }}
          ouvert={detaillable && ouvert === l.id}
          onBasculer={detaillable ? () => onOuvrir(ouvert === l.id ? null : l.id) : undefined}
          onEchap={() => onEchap(l.id)}
          onLieu={(r) => onLieu(l.id, r)}
          onOrdre={(pas) => {
            bouge.current = { id: l.id, pas };
            onOrdre(l.id, pas);
          }}
          onRetirer={() => onRetirer(l.id)}
          onPousser={onPousser && l.sur_la_carte ? (x, y) => onPousser(l.id, x, y) : undefined}
        />
      ))}
    </ul>
  );
}

function Lieu({
  lieu,
  reglage,
  carte,
  rang,
  ouvert,
  onBasculer,
  onEchap,
  onLieu,
  onOrdre,
  onRetirer,
  onPousser,
}: {
  lieu: LieuDeCarte;
  reglage: ReglageLieu;
  carte: { couleur: string; taille: number };
  rang: { premier: boolean; dernier: boolean };
  ouvert: boolean;
  onBasculer?: () => void;
  onEchap: () => void;
  onLieu: (l: ReglageLieu) => void;
  onOrdre: (pas: -1 | 1) => void;
  onRetirer: () => void;
  onPousser?: (x: number, y: number) => void;
}) {
  const details = useId();
  const nom = nomDeLieu(lieu);
  const commeLaCarte = t("carte.comme");
  return (
    <li className={"carte-lieu" + (lieu.masque ? " masque" : "") + (ouvert ? " ouvert" : "")}>
      <label className="carte-lieu-case">
        <input
          type="checkbox"
          checked={!lieu.masque}
          onChange={(e) => onLieu({ masque: !e.target.checked })}
          aria-label={t("carte.lieu.montrer", { nom })}
        />
      </label>
      <Ligne
        className="carte-lieu-nom"
        valeur={lieu.renomme ?? ""}
        placeholder={lieu.nom || t("carte.lieu.sans_nom")}
        nom={t("carte.lieu.nom", { nom: lieu.nom || t("carte.lieu.sans_nom") })}
        // Un lieu posé d'un clic n'a pas encore de nom : on l'écrit d'abord.
        autoFocus={ouvert && !lieu.nom && !lieu.renomme}
        onCommit={(n) => onLieu({ nom: n })}
      />
      {lieu.ajoute ? (
        <span />
      ) : (
        <span className="carte-lieu-photos typed" title={t("carte.lieu.photos", { n: lieu.photos })}>
          {lieu.photos}
        </span>
      )}
      {onBasculer && (
        <button
          type="button"
          className="link carte-lieu-plus"
          aria-expanded={ouvert}
          aria-controls={ouvert ? details : undefined}
          aria-label={t("carte.lieu.details", { nom })}
          title={t("carte.lieu.details", { nom })}
          onClick={onBasculer}
        >
          <Chevron dir={ouvert ? "up" : "down"} />
        </button>
      )}
      {ouvert && (
        <div
          id={details}
          className="carte-lieu-details"
          role="group"
          aria-label={nom}
          onKeyDown={(e) => {
            if (e.key !== "Escape") return;
            e.stopPropagation();
            onEchap();
          }}
        >
          <label className="carte-choix">
            <span className="reglage-libelle">{t("carte.lieu.note")}</span>
            <Ligne
              valeur={reglage.note ?? ""}
              nom={t("carte.lieu.note.de", { nom })}
              placeholder={t("carte.lieu.note.aide")}
              onCommit={(note) => onLieu({ note })}
            />
          </label>
          <Choix<Cote | "">
            libelle={t("carte.lieu.cote")}
            valeur={reglage.cote ?? ""}
            options={[["", t("carte.auto")], ...COTES.map((c): [Cote, string] => [c, t(`carte.cote.${c}`)])]}
            onCommit={(c) => onLieu({ cote: c || undefined })}
          />
          <Choix<Forme | "">
            libelle={t("carte.lieu.forme")}
            valeur={reglage.forme ?? ""}
            options={[["", commeLaCarte], ...FORMES.map((f): [Forme, string] => [f, t(`carte.forme.${f}`)])]}
            onCommit={(f) => onLieu({ forme: f || undefined })}
          />
          <Mesure
            libelle={t("carte.taille")}
            nom={t("carte.lieu.taille", { nom })}
            valeur={reglage.taille_mm ?? carte.taille}
            min={TAILLE_MIN_MM}
            max={TAILLE_MAX_MM}
            pas={0.5}
            onCommit={(v) => onLieu({ taille_mm: v === carte.taille ? undefined : v })}
          />
          <Couleur
            libelle={t("carte.lieu.couleur")}
            nom={t("carte.lieu.couleur.de", { nom })}
            valeur={reglage.couleur ?? carte.couleur}
            rendre={{ texte: commeLaCarte, actif: reglage.couleur != null }}
            onCommit={(couleur) => onLieu({ couleur })}
          />
          {onPousser && (
            <div className="iphone-reglage" role="group" aria-label={t("ajout.position")}>
              <p>{t("ajout.position")}</p>
              <div>
                <Fleches onPousser={onPousser} />
              </div>
            </div>
          )}
          <div className="carte-lieu-actions">
            {/* `aria-disabled` et non `disabled` : en butée, le focus reste. */}
            {([-1, 1] as const).map((pas) => {
              const butee = pas < 0 ? rang.premier : rang.dernier;
              const texte = t(pas < 0 ? "carte.lieu.monter" : "carte.lieu.descendre");
              return (
                <button
                  key={pas}
                  type="button"
                  className="link"
                  data-ordre={pas}
                  aria-disabled={butee}
                  onClick={() => !butee && onOrdre(pas)}
                >
                  {texte}
                </button>
              );
            })}
            {reglage.position && (
              <button type="button" className="link" onClick={() => onLieu({ position: undefined })}>
                {t("carte.lieu.origine")}
              </button>
            )}
            {lieu.ajoute && (
              <button type="button" className="link" onClick={onRetirer}>
                {t("carte.lieu.supprimer")}
              </button>
            )}
          </div>
        </div>
      )}
    </li>
  );
}

/** Le pays d'une ville, dans la langue de l'app ; son code à défaut. */
function pays(code: string): string {
  try {
    return new Intl.DisplayNames([langue()], { type: "region" }).of(code) ?? code;
  } catch {
    return code;
  }
}

/** Ajouter un lieu : son nom, parmi les villes embarquées, ou un point de
 *  l'aperçu (`pose`). */
export function AjoutLieu({
  pose,
  onPose,
  pres,
  onVille,
}: {
  /** Le prochain clic sur l'aperçu pose un lieu ; absent, il n'y a pas d'aperçu. */
  pose: boolean | undefined;
  onPose: (oui: boolean) => void;
  /** Les villes proches de ces points passent devant. */
  pres: [number, number][];
  onVille: (v: Ville) => void;
}) {
  const [texte, setTexte] = useState("");
  /** Le texte est devenu un lieu : ⌘Z défait le lieu, pas la frappe. */
  const [rendu, setRendu] = useState(false);
  const [reponse, setReponse] = useState<{ texte: string; villes: Ville[] } | null>(null);
  const champ = useRef<HTMLInputElement>(null);
  const cherche = texte.trim();
  const autour = useRef(pres);
  autour.current = pres;
  useEffect(() => {
    if (!cherche) return setReponse(null);
    let vivant = true;
    const minuterie = window.setTimeout(() => {
      chercherLieux(cherche, autour.current).then((villes) => vivant && setReponse({ texte: cherche, villes }));
    }, 150);
    return () => {
      vivant = false;
      window.clearTimeout(minuterie);
    };
  }, [cherche]);
  const choisir = (v: Ville) => {
    onVille(v);
    setTexte("");
    setRendu(true);
    champ.current?.focus();
  };
  return (
    <div className="carte-ajout">
      <input
        ref={champ}
        type="search"
        value={texte}
        placeholder={t("carte.ajout.chercher")}
        aria-label={t("carte.ajout.chercher")}
        data-rendu={champRendu(rendu).rendu}
        onChange={(e) => {
          setTexte(e.target.value);
          setRendu(false);
        }}
        onKeyDown={(e) => {
          // Entrée prend la première ville, si la réponse est celle du texte écrit.
          if (e.key === "Enter" && reponse?.texte === cherche && reponse.villes[0]) choisir(reponse.villes[0]);
          if (e.key === "Escape") setTexte("");
        }}
      />
      {cherche && reponse && (
        <ul className="carte-villes" aria-label={t("carte.ajout.villes")}>
          {reponse.villes.map((v) => (
            <li key={`${v.name}@${v.lat},${v.lon}`}>
              <button type="button" onClick={() => choisir(v)}>
                <span>{v.name}</span> <span className="carte-ville-pays">{pays(v.country)}</span>
              </button>
            </li>
          ))}
        </ul>
      )}
      <p className="props-aide carte-cadrage-aide" role="status">
        {cherche && reponse?.texte === cherche && !reponse.villes.length ? t("carte.ajout.rien") : ""}
      </p>
      {pose !== undefined && (
        <button type="button" className="link carte-auto" aria-pressed={pose} onClick={() => onPose(!pose)}>
          {t(pose ? "carte.ajout.pose.annuler" : "carte.ajout.pose")}
        </button>
      )}
    </div>
  );
}
