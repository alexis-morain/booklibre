// Le panneau d'une carte choisie (C-s4) : ses encres, ses épingles, ses
// lieux, son cadrage. Il vit dans la colonne des propriétés, à la place de la
// photo choisie, parce qu'une carte choisie n'a pas de photo. Ce qu'un réglage
// écrit est dans `useCarte`, partagé avec l'iPhone.

import { useEffect, useRef, useState } from "react";
import type { Album } from "./album";
import { Cadreur } from "./CarteCadreur";
import { Fond } from "./CarteFond";
import { AjoutLieu, Lieux } from "./CarteLieux";
import { Encres, Epingles, Habillage, NomsEtTrait, Trajet } from "./CarteReglages";
import { t } from "./i18n";
import { useCarte, type EcrireCarte, type ObjetCarte } from "./useCarte";

export function CartePanneau({
  album,
  objet,
  version,
  onReglages,
  onColophon,
}: {
  album: Album;
  objet: ObjetCarte;
  /** Change quand les dessins des cartes ont été rechargés. */
  version: number;
  onReglages: EcrireCarte;
  /** Ajouter la page de colophon, ou les mentions qui lui manquent (K3). */
  onColophon?: () => void;
}) {
  const [ouvert, setOuvert] = useState<string | null>(null);
  const carte = useCarte({ album, objet, onReglages, onAjoute: setOuvert });
  const { source, desPhotos, reglages, infos, abandons, forme, relie } = carte;
  const [pose, setPose] = useState(false);
  // De l'épingle à ses détails par Entrée, et retour par Échap.
  const panneau = useRef<HTMLElement>(null);
  const [vise, setVise] = useState<{ id: string } | null>(null);
  useEffect(() => {
    if (vise) panneau.current?.querySelector<HTMLElement>(".carte-lieu-details input")?.focus();
  }, [vise]);
  // Après `Ligne`, qui rend d'abord son texte : quitter le champ avant l'écrirait.
  const versPoignee = (id: string) =>
    requestAnimationFrame(() =>
      panneau.current?.querySelector<HTMLElement>(`[data-poignee="${CSS.escape(id)}"]`)?.focus(),
    );

  return (
    <section ref={panneau} className="carte-panneau" aria-label={t("carte.panneau")}>
      <h3 className="props-titre">{t("carte.panneau")}</h3>
      <p className="props-aide">
        {"source" in source
          ? t("carte.source.photos")
          : t("carte.source.voyage", { de: source.debut + 1, a: source.fin })}
        {infos && infos.lieux.length > 0 && (
          <> · {t("carte.lieux.n", { n: infos.lieux.filter((l) => !l.masque).length })}</>
        )}
      </p>

      {infos?.raison && (
        <div className="encart qual" role="status">
          <p>{t(`carte.raison.${infos.raison}`)}</p>
        </div>
      )}

      <Cadreur
        objet={objet}
        version={version}
        cadrage={carte.cadrage}
        manuel={reglages.cadrage != null}
        vide={infos?.raison != null}
        abandons={abandons}
        lieux={desPhotos ? (infos?.lieux ?? []) : []}
        ouvert={ouvert}
        goutte={forme === "goutte" || forme === "goutte_numerotee"}
        pose={pose}
        onLieu={(id, auClavier) => {
          setOuvert(id);
          if (auClavier) setVise({ id });
        }}
        onDeplacer={carte.deplacer}
        onPoser={(point, depuis) => {
          setPose(false);
          if (point) carte.poser(point, depuis);
        }}
        onCadrage={carte.cadrer}
      />

      {(desPhotos || (infos && infos.lieux.length > 0)) && (
        <fieldset className="carte-champ">
          <legend className="props-titre">{t("carte.lieux")}</legend>
          {infos && infos.lieux.length > 0 && (
            <Lieux
              key={abandons}
              lieux={infos.lieux}
              reglages={reglages.lieux ?? {}}
              carte={{ couleur: carte.couleurEpingle, taille: carte.taille }}
              ouvert={ouvert}
              detaillable={desPhotos}
              onOuvrir={setOuvert}
              onEchap={versPoignee}
              onLieu={carte.reglerLieu}
              onOrdre={carte.ordonner}
              onRetirer={carte.retirer}
            />
          )}
          {reglages.ordre && (
            <button type="button" className="link carte-auto" onClick={carte.rendreOrdre}>
              {t("carte.ordre.rendre")}
            </button>
          )}
          {desPhotos && (
            <AjoutLieu
              pose={infos?.raison ? undefined : pose}
              onPose={setPose}
              pres={carte.pres}
              onVille={carte.ajouterVille}
            />
          )}
        </fieldset>
      )}

      <Fond album={album} carte={carte} onColophon={onColophon} />

      <fieldset className="carte-champ">
        <legend className="props-titre">{t("carte.palette")}</legend>
        <Encres carte={carte} />
      </fieldset>

      <fieldset className="carte-champ">
        <legend className="props-titre">{t("carte.epingles")}</legend>
        <Epingles carte={carte} />
      </fieldset>

      <NomsEtTrait carte={carte} />

      {relie && (
        <details className="carte-pli">
          <summary>{t("carte.trajet")}</summary>
          <Trajet carte={carte} />
        </details>
      )}

      <details className="carte-pli">
        <summary>{t("carte.habillage")}</summary>
        <Habillage carte={carte} />
      </details>
    </section>
  );
}
