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
import {
  attributsCalque,
  attributViewBox,
  Cadrage,
  carteDe,
  FORMES,
  Forme,
  InfosCarte,
  Palette,
  PALETTES,
  ReglagesCarte,
  SourceCarte,
  TAILLE_DEFAUT_MM,
  TAILLE_MAX_MM,
  TAILLE_MIN_MM,
} from "./carte";
import { normaliserReglages } from "./edits";
import { fileDeReglages } from "./file-reglages";
import { t } from "./i18n";
import { attributD } from "./ornement";

type ObjetCarte = Extract<Objet, { type: "carte" }>;

/** Les bornes d'un cadrage à la main : celles que le serveur MCP tient. */
const DEMI_KM_MIN = 1;
const DEMI_KM_MAX = 20000;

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

  return (
    <section className="carte-panneau" aria-label={t("carte.panneau")}>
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
        <Taille
          key={abandons}
          valeur={reglages.taille_mm ?? TAILLE_DEFAUT_MM}
          onCommit={(v) => regler(() => ({ taille_mm: v }))}
        />
        <div className="carte-couleur">
          <Couleur
            valeur={reglages.couleur_epingle ?? infos?.nuanciers.find((x) => x.palette === palette)?.epingle ?? "#1a1a1a"}
            onCommit={(c) => regler(() => ({ couleur_epingle: c }))}
          />
          <button
            type="button"
            className="link"
            disabled={reglages.couleur_epingle == null}
            onClick={() => regler(() => ({ couleur_epingle: undefined }))}
          >
            {t("carte.couleur.palette")}
          </button>
        </div>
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

      {infos && infos.lieux.length > 0 && (
        <fieldset className="carte-champ">
          <legend className="props-titre">{t("carte.lieux")}</legend>
          <ul key={abandons} className="carte-lieux">
            {infos.lieux.map((l) => (
              <Lieu
                key={l.id}
                lieu={l}
                onMasque={(masque) =>
                  regler((r) => ({
                    lieux: { ...r.lieux, [l.id]: { ...r.lieux?.[l.id], masque } },
                  }))
                }
                onNom={(nom) =>
                  regler((r) => ({
                    lieux: {
                      ...r.lieux,
                      [l.id]: { ...r.lieux?.[l.id], nom: nom.trim() === "" ? undefined : nom },
                    },
                  }))
                }
              />
            ))}
          </ul>
        </fieldset>
      )}
    </section>
  );
}

/** La taille des épingles : elle s'écrit au relâcher, de la glissière comme de
 *  la touche. Le brouillon reste affiché jusqu'à ce que la carte le porte :
 *  sinon l'appui suivant repartirait de l'ancienne taille. */
function Taille({ valeur, onCommit }: { valeur: number; onCommit: (v: number) => void }) {
  const [brouillon, setBrouillon] = useState<number | null>(null);
  const enGeste = useRef(false);
  /** La dernière taille demandée, écrite ou en route. */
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
  return (
    <label className="reglage-champ carte-taille">
      <span className="reglage-libelle">{t("carte.taille")}</span>
      <input
        type="range"
        min={TAILLE_MIN_MM}
        max={TAILLE_MAX_MM}
        step={0.5}
        value={v}
        aria-label={t("carte.taille")}
        aria-valuetext={t("carte.taille.v", { v: v.toLocaleString() })}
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
      <span className="reglage-valeur typed">{t("carte.taille.v", { v: v.toLocaleString() })}</span>
    </label>
  );
}

/** La couleur des épingles : le sélecteur natif, écrit à sa fermeture (son
 *  événement `change`), pas à chaque teinte survolée. */
function Couleur({ valeur, onCommit }: { valeur: string; onCommit: (c: string) => void }) {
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
    <label className="carte-bascule">
      <input ref={ref} type="color" defaultValue={valeur} aria-label={t("carte.couleur")} />
      {t("carte.couleur")}
    </label>
  );
}

function Lieu({
  lieu,
  onMasque,
  onNom,
}: {
  lieu: { id: string; nom: string; renomme?: string; photos: number; masque: boolean };
  onMasque: (masque: boolean) => void;
  onNom: (nom: string) => void;
}) {
  const [texte, setTexte] = useState(lieu.renomme ?? "");
  useEffect(() => setTexte(lieu.renomme ?? ""), [lieu.renomme]);
  const ecrire = () => {
    if (texte.trim() !== (lieu.renomme ?? "").trim()) onNom(texte);
  };
  return (
    <li className={"carte-lieu" + (lieu.masque ? " masque" : "")}>
      <input
        type="checkbox"
        checked={!lieu.masque}
        onChange={(e) => onMasque(!e.target.checked)}
        aria-label={t(lieu.masque ? "carte.lieu.montrer" : "carte.lieu.masquer", { nom: lieu.renomme ?? lieu.nom })}
      />
      <input
        type="text"
        className="carte-lieu-nom"
        value={texte}
        placeholder={lieu.nom}
        aria-label={t("carte.lieu.nom", { nom: lieu.nom })}
        onChange={(e) => setTexte(e.target.value)}
        onBlur={ecrire}
        onKeyDown={(e) => {
          if (e.key === "Enter") (e.target as HTMLInputElement).blur();
          if (e.key === "Escape") {
            setTexte(lieu.renomme ?? "");
            requestAnimationFrame(() => (e.target as HTMLInputElement).blur());
          }
        }}
      />
      <span className="carte-lieu-photos typed" title={t("carte.lieu.photos", { n: lieu.photos })}>
        {lieu.photos}
      </span>
    </li>
  );
}

/**
 * L'aperçu du cadrage : le dessin du moteur, qu'on glisse pour déplacer et
 * qu'on roule pour rapprocher. Pendant le geste, seul l'aperçu bouge (une
 * transformation) ; au relâcher, un seul pas d'annulation et le vrai dessin.
 * Au clavier : les flèches déplacent d'un dixième, + et − rapprochent.
 */
function Cadreur({
  objet,
  version,
  cadrage,
  manuel,
  vide,
  abandons,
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
        className={"carte-cadreur" + (geste ? " en-geste" : "")}
        // Le rapport du dessin, à 260 px de haut au plus : la boîte rétrécit
        // en largeur plutôt que d'écraser la carte.
        style={{ aspectRatio: `${vw} / ${vh}`, width: `min(100%, ${Math.round((260 * vw) / vh)}px)` }}
        role="application"
        tabIndex={cadrage ? 0 : -1}
        aria-label={t("carte.cadrage")}
        aria-describedby={aide}
        onPointerDown={(e) => {
          if (!cadrage || e.button !== 0) return;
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
      </div>
      <p id={aide} className="props-aide carte-cadrage-aide">
        {t("carte.cadrage.aide")}
      </p>
      <button type="button" className="link carte-auto" disabled={!manuel} onClick={() => onCadrage(undefined)}>
        {t("carte.cadrage.auto")}
      </button>
    </div>
  );
}
