// Régler une carte choisie (C-s4, K1), sans dire à quoi l'écran ressemble : le
// panneau de l'ordinateur (`CartePanneau`) et l'écran de l'iPhone
// (`CarteIphone`) passent tous deux par ici.
//
// **Chaque réglage est un pas d'annulation**, et un seul : un geste continu ne
// s'écrit qu'à sa fin. Tous passent par `file-reglages.ts`, chacun son tour.
// C'est `App` qui applique, par `edits.ts::setCarte`, miroir de
// `edition::set_carte`.

import { useEffect, useRef, useState } from "react";
import type { Album, Objet } from "./album";
import { carteInfos } from "./bridge";
import {
  Cadrage,
  DemandeCarte,
  DessinCarte,
  Forme,
  InfosCarte,
  LieuDeCarte,
  Palette,
  Position,
  ReglageLieu,
  ReglagesCarte,
  ReglageTrajet,
  SourceCarte,
  TAILLE_DEFAUT_MM,
  Ville,
} from "./carte";
import { ajouterLieu, normaliserReglages, ordreDeplace, reglerLieu } from "./edits";
import { fileDeReglages } from "./file-reglages";
import { useFondCarte } from "./fond-carte";

export type ObjetCarte = Extract<Objet, { type: "carte" }>;

/** Un pas d'annulation, sur cette carte-là : le moteur a répondu entre-temps et
 *  son rang a pu changer. `rapport` est celui du dessin réglé. Rend la carte
 *  écrite, déjà affichée. */
export type EcrireCarte = (carte: Objet, r: ReglagesCarte, rapport: number | undefined) => Objet | undefined;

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

/** Kilomètres par millimètre de ce dessin, avec ce cadrage. */
export const kmParMm = (c: Cadrage, d: DessinCarte) => (2 * c.demi_km) / Math.max(d.viewbox[2], d.viewbox[3]);

/** Un cadrage pris à deux doigts : `echelle` autour du milieu, puis `dx`, `dy`
 *  millimètres du dessin, comme l'aperçu l'a montré. */
export function cadragePince(c: Cadrage, d: DessinCarte, echelle: number, dx: number, dy: number): Cadrage {
  const z = cadrageZoome(c, 1 / echelle);
  return cadrageDeplace(z, dx, dy, kmParMm(z, d));
}

/** Un cadrage poussé d'un dixième du dessin vers ce côté (−1, 0 ou 1). */
export const cadragePousse = (c: Cadrage, d: DessinCarte, x: number, y: number): Cadrage => {
  const pas = Math.max(d.viewbox[2], d.viewbox[3]) / 10;
  return cadrageDeplace(c, -x * pas, -y * pas, kmParMm(c, d));
};

/** Un appui sur « + » ou « − ». */
export const PAS_ZOOM = 0.8;

/** Autour de quoi chercher une ville : les lieux que la carte montre, sinon le
 *  centre de son cadrage. Miroir de `booklibre-mcp::ops::pres_de`. */
export function presDe(lieux: LieuDeCarte[], cadrage: Cadrage | undefined): [number, number][] {
  const montres = lieux.filter((l) => !l.masque).map((l): [number, number] => [l.lat, l.lon]);
  return montres.length || !cadrage ? montres : [[cadrage.lat, cadrage.lon]];
}

const borne01 = (v: number) => Math.max(0, Math.min(1, v));
const arrondi = (v: number) => Math.round(v * 1000) / 1000;

export type Carte = ReturnType<typeof useCarte>;

export function useCarte({
  album,
  objet,
  onReglages,
  onAjoute,
}: {
  album: Album;
  objet: ObjetCarte;
  onReglages: EcrireCarte;
  /** Un lieu va s'écrire : son identifiant, pour ouvrir ses détails. */
  onAjoute: (id: string) => void;
}) {
  const source = sourceDe(objet);
  const reglages = normaliserReglages(objet.reglages);
  const [infos, setInfos] = useState<InfosCarte | null>(null);
  const demande: DemandeCarte = { ...source, reglages, largeur_mm: objet.w };
  const cle = JSON.stringify(demande);
  // Un fond arrivé change ce que la carte peut dessiner (K3).
  const { recus } = useFondCarte();
  const [fondsLus, setFondsLus] = useState(recus);

  useEffect(() => {
    let vivant = true;
    carteInfos(album, demande).then((i) => {
      if (!vivant) return;
      setInfos(i);
      setFondsLus(recus);
    });
    return () => {
      vivant = false;
    };
    // `cle` porte la source, les réglages et la largeur ; l'album entier ne
    // compte que pour la source des photos, qui change avec les photos.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [cle, album.spreads, recus]);

  /** Écrire des réglages : le moteur donne d'abord le rapport du dessin qu'ils
   *  font (un lieu masqué peut le changer), puis un seul pas, chacun son tour. */
  const actuel = useRef({ album, objet, onReglages, onAjoute });
  actuel.current = { album, objet, onReglages, onAjoute };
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

  const interroger = (r: ReglagesCarte, point?: [number, number]) => {
    const o = actuel.current.objet;
    return carteInfos(actuel.current.album, { ...sourceDe(o), reglages: r, largeur_mm: o.w, point });
  };
  const ajouter = (nom: string, ou: (r: ReglagesCarte) => Promise<Position | undefined>, depuis?: ObjetCarte) =>
    regler(async (r) => {
      const p = await ou(r);
      if (!p) return {};
      const { id, reglages } = ajouterLieu(r, nom, p);
      actuel.current.onAjoute(id);
      return reglages;
    }, depuis);

  const palette: Palette = reglages.palette ?? "papier";
  const couleurEpingle: string =
    reglages.couleur_epingle ?? infos?.nuanciers.find((x) => x.palette === palette)?.epingle ?? "#1a1a1a";

  return {
    source,
    /** Une carte de voyage garde ses étapes : rien ne s'y ajoute, rien n'y bouge. */
    desPhotos: "source" in source,
    reglages,
    demande,
    infos,
    /** `EtatFond.recus` au moment où `infos` a été lu. */
    fondsLus,
    abandons,
    palette,
    forme: (reglages.forme ?? "goutte") as Forme,
    relie: reglages.relier ?? infos?.relie_par_defaut ?? true,
    noms: reglages.noms ?? true,
    taille: reglages.taille_mm ?? TAILLE_DEFAUT_MM,
    couleurEpingle,
    trajet: (reglages.trajet ?? {}) as ReglageTrajet,
    cadrage: reglages.cadrage ?? infos?.cadrage,
    pres: presDe(infos?.lieux ?? [], reglages.cadrage ?? infos?.cadrage),

    regler,
    reglerTrajet: (x: ReglageTrajet) => regler((r) => ({ trajet: { ...r.trajet, ...x } })),
    /** Ce que le geste fait du cadrage du moment ; `undefined` rend l'automatique. */
    cadrer: (f: ((c: Cadrage) => Cadrage) | undefined, depuis?: ObjetCarte) =>
      regler(async (r) => {
        if (!f) return { cadrage: undefined };
        // Sans cadrage à la main, on part de l'automatique de ces réglages-là,
        // pas de celui qu'on affiche : il peut dater d'avant « automatique ».
        const c = r.cadrage ?? (await interroger(r))?.cadrage;
        return c ? { cadrage: f(c) } : {};
      }, depuis),

    reglerLieu: (id: string, l: ReglageLieu) => regler((r) => reglerLieu(r, id, l)),
    ordonner: (id: string, pas: -1 | 1) =>
      regler(async (r) => {
        const ids = (await interroger(r))?.lieux.map((l) => l.id);
        return ids ? { ordre: ordreDeplace(ids, id, pas) } : {};
      }),
    rendreOrdre: () => regler(() => ({ ordre: undefined })),
    retirer: (id: string) => regler((r) => ({ ajoutes: r.ajoutes?.filter((a) => a.id !== id) })),
    ajouterVille: (v: Ville) => ajouter(v.name, async () => ({ lat: v.lat, lon: v.lon })),
    /** Un lieu sans nom à ce point, en fractions du dessin. */
    poser: (point: [number, number], depuis?: ObjetCarte) =>
      ajouter("", async (r) => (await interroger(r, point))?.position, depuis),
    /** Un lieu tiré de `du`, `dv` (fractions du dessin) : le moteur dit où il
     *  tombe avec les réglages du moment, puis quelle position c'est. */
    deplacer: (id: string, du: number, dv: number, depuis?: ObjetCarte) =>
      regler(async (r) => {
        const de = (await interroger(r))?.lieux.find((l) => l.id === id)?.sur_la_carte;
        const position = de && (await interroger(r, [borne01(de[0] + du), borne01(de[1] + dv)]))?.position;
        if (position) return reglerLieu(r, id, { position });
        // Rien ne s'écrira : la poignée tirée doit revenir d'elle-même.
        setAbandons((n) => n + 1);
        return {};
      }, depuis),
  };
}
