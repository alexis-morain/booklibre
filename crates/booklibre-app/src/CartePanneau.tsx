// Le panneau d'une carte choisie (C-s4) : ses encres, ses épingles, ses
// lieux, son cadrage. Il vit dans la colonne des propriétés, à la place de la
// photo choisie, parce qu'une carte choisie n'a pas de photo.
//
// **Chaque réglage est un pas d'annulation**, et un seul : un geste continu
// (glissière, glisser, molette) ne s'écrit qu'à sa fin, comme le recadrage et
// les glissières de `ReglageBloc`. C'est `App` qui applique, par
// `edits.ts::setCarte`, miroir de `edition::set_carte`.
//
// **Le panneau ne dessine rien lui-même.** L'aperçu du cadrage est le dessin
// du moteur (`carteDe`), le même que la planche et le PDF ; le panneau ne fait
// que le déplacer pendant un geste, puis demande le vrai.

import { useEffect, useId, useRef, useState } from "react";
import type { Album, Objet } from "./album";
import { carteInfos } from "./bridge";
import { Choix, Couleur, Ligne, Mesure } from "./CarteChamps";
import { AjoutLieu, Lieux, nomDeLieu } from "./CarteLieux";
import {
  attributsCalque,
  attributViewBox,
  Cadrage,
  carteDe,
  EPAISSEUR_MAX_MM,
  EPAISSEUR_MIN_MM,
  FORMES,
  Forme,
  InfosCarte,
  LieuDeCarte,
  Palette,
  PALETTES,
  Position,
  ReglagesCarte,
  ReglageTrajet,
  SourceCarte,
  TAILLE_DEFAUT_MM,
  TAILLE_MAX_MM,
  TAILLE_MIN_MM,
} from "./carte";
import { ajouterLieu, normaliserReglages, ordreDeplace, reglerLieu } from "./edits";
import { fileDeReglages } from "./file-reglages";
import { t } from "./i18n";
import { attributD } from "./ornement";

type ObjetCarte = Extract<Objet, { type: "carte" }>;

/** Les bornes d'un cadrage à la main : celles que le serveur MCP tient. */
const DEMI_KM_MIN = 1;
const DEMI_KM_MAX = 20000;
/** L'épaisseur du trajet tant que rien ne la règle, à peu près celle du dessin. */
const TRAJET_MM = 0.5;

/** La source d'un objet carte, sans le reste. */
export function sourceDe(o: ObjetCarte): SourceCarte {
  return "source" in o && o.source === "photos"
    ? { source: "photos" }
    : { debut: (o as { debut: number }).debut, fin: (o as { fin: number }).fin };
}

/** Un cadrage déplacé de `dx`, `dy` millimètres du dessin (vers la droite,
 *  vers le bas), à `kmParMm` kilomètres par millimètre : le contenu suit la
 *  main, donc le centre part à l'opposé. */
export function cadrageDeplace(c: Cadrage, dx: number, dy: number, kmParMm: number): Cadrage {
  const lat = Math.max(-85, Math.min(85, c.lat + (dy * kmParMm) / 110.574));
  const parDegre = 111.32 * Math.max(0.05, Math.cos((c.lat * Math.PI) / 180));
  let lon = c.lon - (dx * kmParMm) / parDegre;
  lon = ((((lon + 180) % 360) + 360) % 360) - 180;
  return { lat: arrondi(lat), lon: arrondi(lon), demi_km: c.demi_km };
}

/** Un cadrage agrandi (`facteur` < 1) ou éloigné (> 1), borné. */
export function cadrageZoome(c: Cadrage, facteur: number): Cadrage {
  const demi = Math.max(DEMI_KM_MIN, Math.min(DEMI_KM_MAX, c.demi_km * facteur));
  return { ...c, demi_km: arrondi(demi) };
}

/** Autour de quoi chercher une ville : les lieux que la carte montre, sinon le
 *  centre de son cadrage. Miroir de `booklibre-mcp::ops::pres_de`. */
export function presDe(lieux: LieuDeCarte[], cadrage: Cadrage | undefined): [number, number][] {
  const montres = lieux.filter((l) => !l.masque).map((l): [number, number] => [l.lat, l.lon]);
  return montres.length || !cadrage ? montres : [[cadrage.lat, cadrage.lon]];
}

const borne01 = (v: number) => Math.max(0, Math.min(1, v));
const arrondi = (v: number) => Math.round(v * 1000) / 1000;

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
  /** Un pas d'annulation, sur cette carte-là : le moteur a répondu entre-temps
   *  et son rang a pu changer. `rapport` est celui du dessin réglé.
   *  Rend la carte écrite, déjà affichée. */
  onReglages: (carte: Objet, r: ReglagesCarte, rapport: number | undefined) => Objet | undefined;
}) {
  const source = sourceDe(objet);
  const reglages = normaliserReglages(objet.reglages);
  const [infos, setInfos] = useState<InfosCarte | null>(null);
  const cle = JSON.stringify([source, reglages, objet.w]);

  useEffect(() => {
    let vivant = true;
    carteInfos(album, { ...source, reglages, largeur_mm: objet.w }).then((i) => {
      if (vivant) setInfos(i);
    });
    return () => {
      vivant = false;
    };
    // `cle` porte la source, les réglages et la largeur ; l'album entier ne
    // compte que pour la source des photos, qui change avec les photos.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [cle, album.spreads]);

  /** Écrire des réglages : le moteur donne d'abord le rapport du dessin qu'ils
   *  font (un lieu masqué peut le changer), puis un seul pas, chacun son tour. */
  const actuel = useRef({ album, objet, onReglages });
  actuel.current = { album, objet, onReglages };
  /** Un réglage abandonné : les champs qui gardent un brouillon repartent de la carte. */
  const [abandons, setAbandons] = useState(0);
  const [regler] = useState(() =>
    fileDeReglages<ObjetCarte>({
      lire: () => actuel.current.objet,
      rapport: async (o, r) =>
        (await carteInfos(actuel.current.album, { ...sourceDe(o), reglages: r, largeur_mm: o.w }))?.rapport,
      // Le réglage suivant de la file lit la carte écrite. Panneau fermé, plus
      // aucun rendu ne la donnera : on la retient ici.
      ecrire: (o, r, rapport) => {
        const ecrite = actuel.current.onReglages(o, r, rapport);
        if (ecrite?.type !== "carte") return undefined;
        return (actuel.current.objet = ecrite);
      },
      abandonner: () => setAbandons((n) => n + 1),
    }),
  );

  const ids = useId();
  const palette: Palette = reglages.palette ?? "papier";
  const forme: Forme = reglages.forme ?? "goutte";
  const relie = reglages.relier ?? infos?.relie_par_defaut ?? true;
  const noms = reglages.noms ?? true;
  const taille = reglages.taille_mm ?? TAILLE_DEFAUT_MM;
  const couleurEpingle =
    reglages.couleur_epingle ?? infos?.nuanciers.find((x) => x.palette === palette)?.epingle ?? "#1a1a1a";
  const trajet = reglages.trajet ?? {};
  const reglerTrajet = (x: ReglageTrajet) => regler((r) => ({ trajet: { ...r.trajet, ...x } }));

  // Une carte de voyage garde ses étapes : rien ne s'y ajoute, rien n'y bouge.
  const desPhotos = "source" in source;
  const [ouvert, setOuvert] = useState<string | null>(null);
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
  const interroger = (r: ReglagesCarte, point?: [number, number]) => {
    const o = actuel.current.objet;
    return carteInfos(actuel.current.album, { ...sourceDe(o), reglages: r, largeur_mm: o.w, point });
  };
  const ajouter = (nom: string, ou: (r: ReglagesCarte) => Promise<Position | undefined>, depuis?: ObjetCarte) =>
    regler(async (r) => {
      const p = await ou(r);
      if (!p) return {};
      const { id, reglages } = ajouterLieu(r, nom, p);
      setOuvert(id);
      return reglages;
    }, depuis);
  /** Un lieu tiré de `du`, `dv` (fractions du dessin) : le moteur dit où il
   *  tombe avec les réglages du moment, puis quelle position c'est. */
  const deplacer = (id: string, du: number, dv: number, depuis?: ObjetCarte) =>
    regler(async (r) => {
      const de = (await interroger(r))?.lieux.find((l) => l.id === id)?.sur_la_carte;
      const position = de && (await interroger(r, [borne01(de[0] + du), borne01(de[1] + dv)]))?.position;
      if (position) return reglerLieu(r, id, { position });
      // Rien ne s'écrira : la poignée tirée doit revenir d'elle-même.
      setAbandons((n) => n + 1);
      return {};
    }, depuis);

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
        cadrage={reglages.cadrage ?? infos?.cadrage}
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
        onDeplacer={deplacer}
        onPoser={(point, depuis) => {
          setPose(false);
          if (point) ajouter("", async (r) => (await interroger(r, point))?.position, depuis);
        }}
        onCadrage={(f, depuis) =>
          regler(async (r) => {
            if (!f) return { cadrage: undefined };
            // Sans cadrage à la main, on part de l'automatique de ces réglages-là,
            // pas de celui qu'on affiche : il peut dater d'avant « automatique ».
            const o = actuel.current.objet;
            const c =
              r.cadrage ??
              (await carteInfos(actuel.current.album, { ...sourceDe(o), reglages: r, largeur_mm: o.w }))?.cadrage;
            return c ? { cadrage: f(c) } : {};
          }, depuis)
        }
      />

      {(desPhotos || (infos && infos.lieux.length > 0)) && (
        <fieldset className="carte-champ">
          <legend className="props-titre">{t("carte.lieux")}</legend>
          {infos && infos.lieux.length > 0 && (
            <Lieux
              key={abandons}
              lieux={infos.lieux}
              reglages={reglages.lieux ?? {}}
              carte={{ couleur: couleurEpingle, taille }}
              ouvert={ouvert}
              detaillable={desPhotos}
              onOuvrir={setOuvert}
              onEchap={versPoignee}
              onLieu={(id, l) => regler((r) => reglerLieu(r, id, l))}
              onOrdre={(id, pas) =>
                regler(async (r) => {
                  const ids = (await interroger(r))?.lieux.map((l) => l.id);
                  return ids ? { ordre: ordreDeplace(ids, id, pas) } : {};
                })
              }
              onRetirer={(id) => regler((r) => ({ ajoutes: r.ajoutes?.filter((a) => a.id !== id) }))}
            />
          )}
          {reglages.ordre && (
            <button type="button" className="link carte-auto" onClick={() => regler(() => ({ ordre: undefined }))}>
              {t("carte.ordre.rendre")}
            </button>
          )}
          {desPhotos && (
            <AjoutLieu
              pose={infos?.raison ? undefined : pose}
              onPose={setPose}
              pres={presDe(infos?.lieux ?? [], reglages.cadrage ?? infos?.cadrage)}
              onVille={(v) => ajouter(v.name, async () => ({ lat: v.lat, lon: v.lon }))}
            />
          )}
        </fieldset>
      )}

      <fieldset className="carte-champ">
        <legend className="props-titre">{t("carte.palette")}</legend>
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
                title={t(`carte.palette.${p}`)}
                aria-label={t(`carte.palette.${p}`)}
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
        <p className="props-aide carte-palette-nom">{t(`carte.palette.${palette}`)}</p>
      </fieldset>

      <fieldset className="carte-champ">
        <legend className="props-titre">{t("carte.epingles")}</legend>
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
      </fieldset>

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

      {relie && (
        <details className="carte-pli">
          <summary>{t("carte.trajet")}</summary>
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
        </details>
      )}

      <details className="carte-pli">
        <summary>{t("carte.habillage")}</summary>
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
  /** Kilomètres par millimètre du dessin. */
  const kmParMm = (c: Cadrage) => (2 * c.demi_km) / Math.max(vw, vh);
  /** Millimètres du dessin par pixel de l'aperçu. */
  const mmParPx = () => vw / (boite.current?.clientWidth || 1);

  const deplace = (dx: number, dy: number) => (c: Cadrage) => cadrageDeplace(c, dx, dy, kmParMm(c));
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
        <svg viewBox={attributViewBox(dessin)} preserveAspectRatio="none" aria-hidden="true">
          <g
            style={
              geste
                ? {
                    transform: `translate(${geste.dx * mmParPx()}px, ${geste.dy * mmParPx()}px) scale(${geste.echelle})`,
                    transformOrigin: `${vw / 2}px ${vh / 2}px`,
                  }
                : undefined
            }
          >
            {dessin.calques.map((c, k) => (
              <g key={k} strokeLinejoin="round" strokeLinecap="round" {...attributsCalque(c)}>
                {c.chemins.map((ch, i) => (
                  <path key={i} d={attributD(ch)} fillRule={ch.evenodd ? "evenodd" : "nonzero"} />
                ))}
              </g>
            ))}
            {dessin.textes?.map((x, k) => (
              <text key={k} x={x.x} y={x.y} fontSize={x.corps_mm} fill={x.encre} style={{ fontFamily: "var(--font-book)" }}>
                {x.texte}
              </text>
            ))}
          </g>
        </svg>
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
