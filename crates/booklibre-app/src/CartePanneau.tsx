// Le panneau d'une carte choisie (C-s4) : ses encres, ses épingles, ses
// lieux, son cadrage. Il vit dans la colonne des propriétés, à la place de la
// photo choisie, parce qu'une carte choisie n'a pas de photo. Ce qu'un réglage
// écrit est dans `useCarte`, partagé avec l'iPhone.
//
// **Le panneau ne dessine rien lui-même.** L'aperçu du cadrage est le dessin
// du moteur (`carteDe`), le même que la planche et le PDF ; le panneau ne fait
// que le déplacer pendant un geste, puis demande le vrai.

import { useEffect, useId, useRef, useState } from "react";
import type { Album } from "./album";
import { AjoutLieu, Lieux, nomDeLieu } from "./CarteLieux";
import { Dessin, Encres, Epingles, Habillage, NomsEtTrait, Trajet } from "./CarteReglages";
import { Cadrage, carteDe, LieuDeCarte } from "./carte";
import { t } from "./i18n";
import { cadrageDeplace, cadrageZoome, kmParMm, useCarte, type EcrireCarte, type ObjetCarte } from "./useCarte";

export function CartePanneau({
  album,
  objet,
  version,
  onReglages,
}: {
  album: Album;
  objet: ObjetCarte;
  /** Change quand les dessins des cartes ont été rechargés. */
  version: number;
  onReglages: EcrireCarte;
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

/**
 * L'aperçu du cadrage : le dessin du moteur, qu'on glisse pour déplacer et
 * qu'on roule pour rapprocher. Pendant le geste, seul l'aperçu bouge (une
 * transformation) ; au relâcher, un seul pas d'annulation et le vrai dessin.
 * Au clavier : les flèches déplacent d'un dixième, + et − rapprochent.
 *
 * Par-dessus, une poignée par lieu (K1), quand la carte en a de déplaçables :
 * on la tire, ou ses flèches la poussent ; Entrée ouvre ses détails. Avec
 * `pose`, le clic ne cadre plus : il donne un point.
 */
function Cadreur({
  objet,
  version,
  cadrage,
  manuel,
  vide,
  abandons,
  lieux,
  ouvert,
  goutte,
  pose,
  onLieu,
  onDeplacer,
  onPoser,
  onCadrage,
}: {
  objet: ObjetCarte;
  version: number;
  cadrage: Cadrage | undefined;
  manuel: boolean;
  /** Le moteur n'a rien à dessiner : l'ancien dessin ne vaut plus. */
  vide: boolean;
  /** Change quand un réglage est abandonné : l'aperçu du geste s'efface. */
  abandons: number;
  lieux: LieuDeCarte[];
  ouvert: string | null;
  /** Les épingles sont des gouttes : leur tête est au-dessus du point. */
  goutte: boolean;
  /** Le prochain clic pose un lieu. */
  pose: boolean;
  onLieu: (id: string, auClavier: boolean) => void;
  /** En fractions du dessin. */
  onDeplacer: (id: string, du: number, dv: number, depuis?: ObjetCarte) => void;
  /** Le point cliqué, en fractions du dessin ; `undefined` : la pose s'annule. */
  onPoser: (point: [number, number] | undefined, depuis?: ObjetCarte) => void;
  /** Ce que le geste fait du cadrage du moment ; `undefined` rend l'automatique.
   *  `depuis` : la carte du début d'un geste qui a duré. */
  onCadrage: (f: ((c: Cadrage) => Cadrage) | undefined, depuis?: ObjetCarte) => void;
}) {
  void version;
  // Entre deux dessins, le précédent reste : retirer l'aperçu lui ferait perdre
  // le focus, et la flèche suivante pousserait la carte sur la page.
  const frais = carteDe(objet, objet.w);
  const garde = useRef(frais);
  if (frais || vide) garde.current = frais;
  const dessin = garde.current;
  const boite = useRef<HTMLDivElement>(null);
  const [geste, setGeste] = useState<{ dx: number; dy: number; echelle: number } | null>(null);
  const depart = useRef<{ x: number; y: number; carte: ObjetCarte } | null>(null);
  const molette = useRef<{ facteur: number; minuterie: number; carte: ObjetCarte } | null>(null);
  const aide = useId();

  // Le placement se fait ici : au clavier, Entrée pose au milieu.
  useEffect(() => {
    if (pose) boite.current?.focus();
  }, [pose]);

  // Une carte redessinée efface le geste en cours d'affichage.
  useEffect(() => setGeste(null), [dessin, abandons]);

  if (!dessin) {
    return <div className="carte-cadreur vide" aria-hidden="true" />;
  }
  const [, , vw, vh] = dessin.viewbox;
  /** Millimètres du dessin par pixel de l'aperçu. */
  const mmParPx = () => vw / (boite.current?.clientWidth || 1);

  const deplace = (dx: number, dy: number) => (c: Cadrage) => cadrageDeplace(c, dx, dy, kmParMm(c, dessin));
  /** Un geste en butée ne change rien : le dessin ne viendra pas effacer
   *  l'aperçu, il faut le faire ici. */
  const finir = (f: (c: Cadrage) => Cadrage, depuis?: ObjetCarte) => {
    if (cadrage && JSON.stringify(f(cadrage)) === JSON.stringify(cadrage)) setGeste(null);
    onCadrage(f, depuis);
  };

  return (
    <div className="carte-cadrage">
      <div
        ref={boite}
        className={"carte-cadreur" + (geste ? " en-geste" : "") + (pose ? " en-pose" : "")}
        // Le rapport du dessin, à 260 px de haut au plus : la boîte rétrécit
        // en largeur plutôt que d'écraser la carte.
        style={{ aspectRatio: `${vw} / ${vh}`, width: `min(100%, ${Math.round((260 * vw) / vh)}px)` }}
        role="application"
        tabIndex={cadrage ? 0 : -1}
        aria-label={t("carte.cadrage")}
        aria-describedby={aide}
        onPointerDown={(e) => {
          if (!cadrage || e.button !== 0) return;
          if (pose) {
            const r = e.currentTarget.getBoundingClientRect();
            onPoser([(e.clientX - r.x) / r.width, (e.clientY - r.y) / r.height], objet);
            return;
          }
          e.currentTarget.setPointerCapture(e.pointerId);
          depart.current = { x: e.clientX, y: e.clientY, carte: objet };
          setGeste({ dx: 0, dy: 0, echelle: 1 });
        }}
        onPointerMove={(e) => {
          if (!depart.current) return;
          setGeste({ dx: e.clientX - depart.current.x, dy: e.clientY - depart.current.y, echelle: 1 });
        }}
        onPointerUp={(e) => {
          const d = depart.current;
          depart.current = null;
          if (!d || !cadrage) return;
          const dx = (e.clientX - d.x) * mmParPx();
          const dy = (e.clientY - d.y) * mmParPx();
          if (Math.hypot(dx, dy) < 0.5) {
            setGeste(null);
            return;
          }
          finir(deplace(dx, dy), d.carte);
        }}
        onPointerCancel={() => {
          depart.current = null;
          setGeste(null);
        }}
        onWheel={(e) => {
          if (!cadrage) return;
          const facteur = (molette.current?.facteur ?? 1) * Math.exp(e.deltaY * 0.002);
          const carte = molette.current?.carte ?? objet;
          if (molette.current) window.clearTimeout(molette.current.minuterie);
          const minuterie = window.setTimeout(() => {
            molette.current = null;
            finir((c) => cadrageZoome(c, facteur), carte);
          }, 260);
          molette.current = { facteur, minuterie, carte };
          setGeste({ dx: 0, dy: 0, echelle: 1 / facteur });
        }}
        onKeyDown={(e) => {
          if (!cadrage || e.metaKey || e.ctrlKey || e.altKey) return;
          if (pose && e.key === "Escape") {
            e.stopPropagation();
            return onPoser(undefined);
          }
          if (pose && e.key === "Enter") return onPoser([0.5, 0.5], objet);
          const pas = Math.max(vw, vh) / 10;
          const deplacer: Record<string, [number, number]> = {
            ArrowLeft: [pas, 0],
            ArrowRight: [-pas, 0],
            ArrowUp: [0, pas],
            ArrowDown: [0, -pas],
          };
          const f = deplacer[e.key]
            ? deplace(...deplacer[e.key])
            : e.key === "+" || e.key === "="
              ? (c: Cadrage) => cadrageZoome(c, 0.8)
              : e.key === "-"
                ? (c: Cadrage) => cadrageZoome(c, 1.25)
                : null;
          if (!f) return;
          // La touche s'arrête ici : à la fenêtre, une flèche pousse aussi
          // l'objet choisi, donc la carte entière.
          e.preventDefault();
          e.stopPropagation();
          finir(f);
        }}
      >
        <Dessin
          dessin={dessin}
          style={
            geste
              ? {
                  transform: `translate(${geste.dx * mmParPx()}px, ${geste.dy * mmParPx()}px) scale(${geste.echelle})`,
                  transformOrigin: `${vw / 2}px ${vh / 2}px`,
                }
              : undefined
          }
        />
        {!geste &&
          !pose &&
          lieux.map(
            (l) =>
              l.sur_la_carte && (
                <Poignee
                  key={l.id}
                  id={l.id}
                  nom={nomDeLieu(l)}
                  ou={l.sur_la_carte}
                  goutte={goutte}
                  actif={l.id === ouvert}
                  carte={objet}
                  abandons={abandons}
                  onOuvrir={(auClavier) => onLieu(l.id, auClavier)}
                  onDeplacer={(du, dv, depuis) => onDeplacer(l.id, du, dv, depuis)}
                />
              ),
          )}
      </div>
      <p id={aide} className="props-aide carte-cadrage-aide">
        {t(pose ? "carte.ajout.pose.aide" : lieux.length ? "carte.cadrage.aide.lieux" : "carte.cadrage.aide")}
      </p>
      <button type="button" className="link carte-auto" disabled={!manuel} onClick={() => onCadrage(undefined)}>
        {t("carte.cadrage.auto")}
      </button>
    </div>
  );
}

/** Le pas d'une flèche sur une poignée, en fraction du dessin. */
const PAS_POIGNEE = 0.02;

/** La poignée d'un lieu sur l'aperçu. Le geste n'écrit qu'au relâcher. */
function Poignee({
  id,
  nom,
  ou,
  goutte,
  actif,
  carte,
  abandons,
  onOuvrir,
  onDeplacer,
}: {
  id: string;
  nom: string;
  ou: [number, number];
  goutte: boolean;
  actif: boolean;
  carte: ObjetCarte;
  abandons: number;
  onOuvrir: (auClavier: boolean) => void;
  onDeplacer: (du: number, dv: number, depuis?: ObjetCarte) => void;
}) {
  const [glisse, setGlisse] = useState<{ dx: number; dy: number } | null>(null);
  const depart = useRef<{ x: number; y: number; carte: ObjetCarte } | null>(null);
  // Le moteur a redit où est le lieu (même au même endroit), ou le geste n'a
  // rien donné : la poignée rejoint le point.
  useEffect(() => setGlisse(null), [ou, abandons]);
  return (
    <button
      type="button"
      className={"carte-poignee" + (goutte ? " goutte" : "") + (actif ? " actif" : "") + (glisse ? " en-geste" : "")}
      style={{
        left: `${ou[0] * 100}%`,
        top: `${ou[1] * 100}%`,
        translate: glisse ? `${glisse.dx}px ${glisse.dy}px` : undefined,
      }}
      data-poignee={id}
      aria-label={t("carte.poignee", { nom })}
      title={nom}
      onPointerDown={(e) => {
        e.stopPropagation();
        if (e.button !== 0) return;
        e.currentTarget.setPointerCapture(e.pointerId);
        depart.current = { x: e.clientX, y: e.clientY, carte };
      }}
      onPointerMove={(e) => {
        const d = depart.current;
        if (!d) return;
        e.stopPropagation();
        const [dx, dy] = [e.clientX - d.x, e.clientY - d.y];
        if (glisse || Math.hypot(dx, dy) > 3) setGlisse({ dx, dy });
      }}
      onPointerUp={(e) => {
        e.stopPropagation();
        const d = depart.current;
        depart.current = null;
        const r = e.currentTarget.parentElement!.getBoundingClientRect();
        if (d && glisse) onDeplacer(glisse.dx / r.width, glisse.dy / r.height, d.carte);
      }}
      onPointerCancel={() => {
        depart.current = null;
        setGlisse(null);
      }}
      // `detail` compte les clics de la souris : zéro, c'est Entrée, Espace ou
      // une technologie d'assistance.
      onClick={(e) => !glisse && onOuvrir(e.detail === 0)}
      onKeyDown={(e) => {
        if (e.metaKey || e.ctrlKey || e.altKey) return;
        const vers: Record<string, [number, number]> = {
          ArrowLeft: [-PAS_POIGNEE, 0],
          ArrowRight: [PAS_POIGNEE, 0],
          ArrowUp: [0, -PAS_POIGNEE],
          ArrowDown: [0, PAS_POIGNEE],
        };
        const v = vers[e.key];
        if (!v) return;
        // Ni le cadrage ni l'objet choisi ne bougent avec elle.
        e.preventDefault();
        e.stopPropagation();
        onDeplacer(...v);
      }}
    />
  );
}
