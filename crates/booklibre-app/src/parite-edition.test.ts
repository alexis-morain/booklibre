// Les vecteurs de parité des gestes d'édition (V2-s1).
//
// `edits.ts` et `booklibre-core::edition` portent les mêmes gestes, et deux
// copies d'une même règle dérivent en silence. Ce fichier rejoue chaque geste
// TypeScript sur des albums de fixture, avec plusieurs jeux d'arguments, refus
// compris, et écrit ce qu'il obtient dans `crates/booklibre-core/tests/parite/
// <geste>.json`. Le test Rust `tests/parite.rs` rejoue les mêmes vecteurs sur
// `edition` et exige l'égalité JSON.
//
// Deux modes :
//  - par défaut, **vérification** : si les vecteurs committés diffèrent de ce
//    que produit le TypeScript d'aujourd'hui, le test échoue. Modifier un
//    geste de `edits.ts` sans écrire à nouveau les vecteurs casse le gate.
//  - `PARITE_ECRIRE=1` (`npm run parite`) : écrit les vecteurs.
//
// Ce que le vecteur dit d'un cas :
//  - `sortie` : ce que le TypeScript rend, que le Rust doit égaler ;
//  - `inchange: true` : le TypeScript rend l'album d'entrée, et le Rust doit
//    rendre `Ok` avec le même album (déjà dans l'état demandé) ;
//  - `erreur: "<code>"` : le TypeScript rend l'album d'entrée (ou `null`)
//    parce que la demande n'a pas de sens ; le Rust doit refuser avec ce code
//    (`ErreurEdition::code`). Le TypeScript ne nomme pas toujours la cause,
//    c'est ce fichier qui dit laquelle le Rust doit nommer.
//
// Normalisation, la seule, et documentée : le TypeScript écrit des valeurs que
// serde omet parce qu'elles sont celles par défaut (`locked: false`,
// `edited: false`, `zoom: 1`, une chaîne vide de couverture). `canon` les
// retire des deux côtés ; rien d'autre n'est touché. Les nombres se comparent
// comme des f64 (`1` et `1.0` sont le même nombre), côté Rust.

import { readFileSync, readdirSync, writeFileSync, mkdirSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";
import { Album, Cover, Objet, Rect, Reglage, Slot, Spread, spreadGeometry } from "./album";
import {
  CoteDuFond,
  addBlocker,
  addObjet,
  addOrnement,
  addPhoto,
  addSticker,
  addCarte,
  setCarte,
  changeTemplate,
  daterLegendes,
  dedaterLegendes,
  duplicateObjet,
  duplicateSpread,
  estDatee,
  gardesDePose,
  growTemplate,
  hasColophon,
  hasGarde,
  insertSpread,
  legendeDatee,
  legendeDedatee,
  moveBlocker,
  movePhoto,
  moveSpread,
  nudgeObjet,
  pasteObjet,
  photoEnPageUne,
  placePhoto,
  poserDansCase,
  removeObjet,
  removePhoto,
  removeSpread,
  renameAlbum,
  rescuePhoto,
  restoreSpread,
  setColophon,
  setCover,
  setFond,
  setFondDePage,
  setFondDeToutesLesPages,
  setGarde,
  setObjet,
  setObjetTexte,
  setReglage,
  setSlotCadre,
  setSlotHabit,
  setSlotVoile,
  setSlotCaption,
  setSlotCrop,
  setSpreadCaption,
  setSpreadText,
  spreadOf,
  swapPhotos,
  templateChoices,
  toggleLock,
  triEntries,
} from "./edits";
import { ObjetColle } from "./pressePapier";
import { PoseObjet, tailler } from "./ObjetLibreCalque";
import {
  Cote,
  coteDe,
  gaucheCollee,
  horsMarge,
  pageDePose,
  retenirAuPli,
} from "./scene";
import fixture from "./geometrie.fixture.json";
import { Dump, setGeometrie } from "./geometrie";

setGeometrie(fixture as unknown as Dump);

const DOSSIER = fileURLToPath(new URL("../../booklibre-core/tests/parite/", import.meta.url));
const ECRIRE = process.env.PARITE_ECRIRE === "1";

// ---- les albums de fixture --------------------------------------------------

const NOMS = ["corse", "mauritanie", "atelier", "objets"] as const;
const lire = (nom: string): Album =>
  JSON.parse(readFileSync(`${DOSSIER}albums/${nom}.json`, "utf8")) as Album;
const ALBUMS: Record<string, Album> = Object.fromEntries(NOMS.map((n) => [n, lire(n)]));

/** Les valeurs que serde omet parce qu'elles sont celles par défaut. */
// eslint-disable-next-line @typescript-eslint/no-explicit-any
function canon<T>(x: T): T {
  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  const a: any = JSON.parse(JSON.stringify(x));
  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  const slot = (s: any) => {
    if (s && s.zoom === 1) delete s.zoom;
  };
  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  const planche = (sp: any) => {
    if (sp.locked === false) delete sp.locked;
    if (sp.edited === false) delete sp.edited;
    // eslint-disable-next-line @typescript-eslint/no-explicit-any
    (sp.slots ?? []).forEach(slot);
  };
  if (a && a.spreads) {
    a.spreads.forEach(planche);
    if (a.cover) {
      slot(a.cover.photo);
      slot(a.cover.back_photo?.photo);
      if (a.cover.subtitle === "") delete a.cover.subtitle;
      if (a.cover.back_text === "") delete a.cover.back_text;
    }
  } else if (a && a.slots) {
    planche(a);
  }
  if (a && a.album) a.album = canon(a.album);
  return a;
}

for (const n of NOMS) {
  it(`la fixture ${n} est déjà canonique`, () => {
    expect(canon(ALBUMS[n])).toEqual(ALBUMS[n]);
  });
}

// ---- le modèle d'un cas -----------------------------------------------------

/** Ce qu'un geste rend, avant d'être écrit dans le vecteur. */
type Res = { v?: unknown; refus?: boolean };
// eslint-disable-next-line @typescript-eslint/no-explicit-any
type Args = Record<string, any>;
type Cas = {
  /** Un album de fixture, par son nom. */
  album?: string;
  /** Ou un album donné en toutes lettres (une entrée construite). */
  entree?: Album;
  args?: Args;
  /** Le code que le Rust doit rendre : le TypeScript refuse ce cas. */
  erreur?: string;
  note?: string;
};
type Geste = {
  nom: string;
  ts: string;
  run: (a: Album, args: Args) => Res;
  cas: Cas[];
};

/** Un geste qui rend un album : refusé quand il rend celui qu'on lui a donné. */
const alb = (a: Album, r: Album): Res => (r === a ? { refus: true } : { v: canon(r) });

const photo = (src: string, focal: [number, number] = [0.5, 0.42]): Slot => ({ src, focal });
const A = ALBUMS.atelier;
const C = ALBUMS.corse;
const M = ALBUMS.mauritanie;
const TEXTE_VIDE = { ...A.spreads[0], template: "texte", slots: [], text: "" } as typeof A.spreads[0];
const GARDE_VIDE = { ...A.spreads[0], template: "garde", slots: [], text: "" } as typeof A.spreads[0];

/** L'atelier, dont la planche `at` n'a gardé que `n` photos : une planche à
 *  cases vides, que le moteur ne produit pas mais qu'un album réparé à la main
 *  porte. */
const atelierTronque = (at: number, n: number): Album => {
  const a: Album = JSON.parse(JSON.stringify(A));
  a.spreads[at].slots = a.spreads[at].slots.slice(0, n);
  return a;
};

/** L'atelier, la première photo de son trio rétrécie. */
const VOILE: Album = setSlotVoile(A, 4, 0, true);
const HABILLE: Album = setSlotHabit(A, 4, 0, { angle: 5, bord_mm: 2, contour: "rond" });
const ENCADRE: Album = setSlotCadre(A, 4, 0, [0.25, 0.25, 0.5, 0.5]);

// ---- les gestes -------------------------------------------------------------

const GESTES: Geste[] = [];
const geste = (nom: string, ts: string, run: Geste["run"], cas: Cas[]) =>
  GESTES.push({ nom, ts, run, cas });

geste("remove_photo", "removePhoto", (a, g) => alb(a, removePhoto(a, g.at, g.slot)), [
  { entree: ENCADRE, args: { at: 4, slot: 1 }, note: "autre disposition : photos pleines" },
  { entree: VOILE, args: { at: 4, slot: 1 }, note: "autre disposition : plus de voile" },
  { album: "atelier", args: { at: 1, slot: 2 }, note: "octo vers six, la photo de queue tombe aussi" },
  { album: "atelier", args: { at: 2, slot: 0 }, note: "six_verso, cinq restantes : quad" },
  { album: "atelier", args: { at: 3, slot: 1 }, note: "quad vers trio" },
  { album: "atelier", args: { at: 4, slot: 2 } },
  { album: "atelier", args: { at: 6, slot: 0 }, note: "une planche vidée quitte l'album" },
  { album: "atelier", args: { at: 8, slot: 1 }, note: "carnet : duo vers solo" },
  { album: "corse", args: { at: 1, slot: 0 } },
  { album: "corse", args: { at: 4, slot: 2 }, note: "trio_verso vers duo : pas de duo_verso" },
  { album: "corse", args: { at: 7, slot: 0 }, note: "trio_portrait_verso vers duo" },
  { album: "mauritanie", args: { at: 4, slot: 3 } },
  { album: "mauritanie", args: { at: 6, slot: 0 }, note: "planche figée : retirer la marque quand même" },
  { album: "atelier", args: { at: 99, slot: 0 }, erreur: "spread_out_of_range" },
  { album: "atelier", args: { at: 3, slot: 9 }, erreur: "slot_out_of_range" },
  { album: "atelier", args: { at: 0, slot: 0 }, erreur: "slot_out_of_range", note: "une planche vide n'a pas de case" },
]);

geste("change_template", "changeTemplate", (a, g) => alb(a, changeTemplate(a, g.at, g.template)), [
  { entree: ENCADRE, args: { at: 4, template: "trio_verso" }, note: "autre disposition : photos pleines" },
  { album: "atelier", args: { at: 3, template: "duo" }, note: "plus petit : la queue tombe" },
  { album: "atelier", args: { at: 3, template: "quad_portrait" }, note: "même capacité" },
  { album: "atelier", args: { at: 1, template: "six" } },
  { album: "atelier", args: { at: 1, template: "g_v_1x3q" } },
  { album: "atelier", args: { at: 2, template: "six" }, note: "recto après verso" },
  { album: "atelier", args: { at: 8, template: "solo_pano" } },
  { album: "corse", args: { at: 5, template: "quad_etroit" } },
  { album: "mauritanie", args: { at: 6, template: "duo" }, note: "planche figée" },
  { album: "atelier", args: { at: 5, template: "duo" }, erreur: undefined, note: "déjà ce gabarit : inchangé" },
  { album: "atelier", args: { at: 5, template: "quad" }, erreur: "template_too_large" },
  { album: "atelier", args: { at: 6, template: "duo" }, erreur: "template_too_large" },
  { album: "atelier", args: { at: 99, template: "duo" }, erreur: "spread_out_of_range" },
]);

geste("grow_template", "growTemplate", (_a, g) => ({ v: growTemplate(g.current, g.count) }), [
  ...(
    [
      ["solo", 0], ["solo_verso", 1], ["duo", 1], ["trio_verso", 2], ["trio", 2], ["quad", 3],
      ["quad", 4], ["six_verso", 5], ["six", 5], ["six", 6], ["six", 7], ["octo", 8], ["octo", 9],
      ["trio_portrait_verso", 2], ["texte", 0], ["vide", 0], ["g_v_1x3q_verso", 2],
    ] as [string, number][]
  ).map(([current, count]): Cas => ({ args: { current, count } })),
]);

geste(
  "template_choices",
  "templateChoices",
  (a, g) => ({ v: templateChoices(a.spreads[g.at]) }),
  [
    { album: "atelier", args: { at: 0 }, note: "une planche vide ne choisit que le sien" },
    { album: "atelier", args: { at: 6 } },
    { album: "atelier", args: { at: 5 } },
    { album: "atelier", args: { at: 4 } },
    { album: "atelier", args: { at: 3 } },
    { album: "atelier", args: { at: 8 }, note: "un carnet" },
    { album: "corse", args: { at: 9 }, note: "le colophon" },
    { album: "mauritanie", args: { at: 5 }, note: "une page de texte" },
  ],
);

geste("add_blocker", "addBlocker", (a, g) => ({ v: addBlocker(a, g.at, g.src) }), [
  { album: "atelier", args: { at: 0, src: "neuve.jpg" }, note: "une planche vide peut grandir" },
  { album: "atelier", args: { at: 4, src: "neuve.jpg" } },
  { album: "atelier", args: { at: 3, src: "neuve.jpg" }, note: "quad, aucun gabarit à cinq" },
  { album: "atelier", args: { at: 3, src: "p14.jpg" }, note: "le doublon passe avant la planche pleine" },
  { album: "atelier", args: { at: 1, src: "neuve.jpg" } },
  { album: "atelier", args: { at: 99, src: "neuve.jpg" } },
  { entree: { ...A, spreads: [TEXTE_VIDE] }, args: { at: 0, src: "neuve.jpg" }, note: "une page de texte vide refuse (écarts 24-25)" },
  { album: "mauritanie", args: { at: 5, src: "neuve.jpg" }, note: "une page de texte" },
  { album: "mauritanie", args: { at: 0, src: "neuve.jpg" }, note: "le faux-titre porte du texte" },
  { album: "corse", args: { at: 9, src: "neuve.jpg" }, note: "le colophon porte du texte" },
  { album: "corse", args: { at: 2, src: "neuve.jpg" } },
]);

geste("add_photo", "addPhoto", (a, g) => alb(a, addPhoto(a, g.at, g.photo)), [
  { entree: ENCADRE, args: { at: 4, photo: photo("neuve.jpg") }, note: "autre disposition : photos pleines" },
  { album: "atelier", args: { at: 0, photo: photo("neuve.jpg") }, note: "la planche vide devient un solo" },
  { album: "atelier", args: { at: 4, photo: photo("neuve.jpg", [0.2, 0.7]) } },
  { album: "atelier", args: { at: 5, photo: photo("neuve.jpg") } },
  { album: "atelier", args: { at: 6, photo: photo("neuve.jpg") } },
  { album: "atelier", args: { at: 2, photo: photo("neuve.jpg") }, erreur: "target_full", note: "six, pas de gabarit à sept" },
  { album: "corse", args: { at: 2, photo: photo("neuve.jpg") }, note: "solo_paysage_verso devient un duo" },
  { album: "corse", args: { at: 4, photo: photo("neuve.jpg", [0.5, 0.5]) }, note: "trio_verso vers quad" },
  { album: "atelier", args: { at: 3, photo: photo("neuve.jpg") }, erreur: "target_full" },
  { album: "atelier", args: { at: 3, photo: photo("p15.jpg") }, erreur: "duplicate" },
  { album: "mauritanie", args: { at: 5, photo: photo("neuve.jpg") }, erreur: "target_text" },
  { album: "atelier", args: { at: 99, photo: photo("neuve.jpg") }, erreur: "no_target" },
  {
    entree: { ...A, spreads: [A.spreads[4], TEXTE_VIDE] },
    args: { at: 1, photo: photo("neuve.jpg") },
    erreur: "target_text",
    note: "une page de texte vide reste une page de texte (écarts 24-25)",
  },
  {
    entree: { ...A, spreads: [A.spreads[4], GARDE_VIDE] },
    args: { at: 1, photo: photo("neuve.jpg") },
    erreur: "target_text",
    note: "une garde vide aussi",
  },
]);

geste("move_blocker", "moveBlocker", (a, g) => ({ v: moveBlocker(a, g.from, g.slot, g.to) }), [
  { album: "atelier", args: { from: 5, slot: 0, to: 6 } },
  { album: "atelier", args: { from: 3, slot: 0, to: 4 } },
  { album: "atelier", args: { from: 6, slot: 0, to: 4 }, note: "la planche de départ est vidée" },
  { album: "atelier", args: { from: 2, slot: 0, to: 3 }, note: "l'arrivée est pleine" },
  { album: "atelier", args: { from: 2, slot: 0, to: 5 }, note: "six vers cinq : la source casse" },
  { album: "atelier", args: { from: 1, slot: 0, to: 5 }, note: "huit vers sept : la source casse" },
  { album: "atelier", args: { from: 3, slot: 0, to: 3 } },
  { album: "atelier", args: { from: 3, slot: 7, to: 4 } },
  { album: "atelier", args: { from: 3, slot: 0, to: 99 } },
  { album: "atelier", args: { from: 99, slot: 0, to: 3 } },
  { album: "mauritanie", args: { from: 4, slot: 0, to: 5 }, note: "vers une page de texte" },
  { album: "mauritanie", args: { from: 4, slot: 0, to: 1 }, note: "la page blanche peut recevoir" },
  { album: "corse", args: { from: 5, slot: 3, to: 2 } },
  {
    entree: { ...A, spreads: [A.spreads[5], TEXTE_VIDE] },
    args: { from: 0, slot: 0, to: 1 },
    note: "une page de texte vide refuse aussi",
  },
]);

geste("move_photo", "movePhoto", (a, g) => alb(a, movePhoto(a, g.from, g.slot, g.to)), [
  { entree: ENCADRE, args: { from: 4, slot: 0, to: 5 }, note: "autre disposition : photos pleines" },
  { album: "atelier", args: { from: 5, slot: 0, to: 6 }, note: "vers l'avant, duo vers solo" },
  { album: "atelier", args: { from: 4, slot: 1, to: 5 }, note: "vers l'avant" },
  { album: "atelier", args: { from: 6, slot: 0, to: 4 }, note: "vers l'arrière, la planche de départ est retirée" },
  { album: "atelier", args: { from: 3, slot: 3, to: 4 } },
  { album: "atelier", args: { from: 8, slot: 0, to: 0 }, note: "vers la planche vide" },
  { album: "corse", args: { from: 5, slot: 0, to: 2 }, note: "vers un solo verso" },
  { album: "corse", args: { from: 4, slot: 1, to: 1 } },
  { album: "corse", args: { from: 3, slot: 0, to: 8 }, erreur: "target_full" },
  { album: "atelier", args: { from: 2, slot: 0, to: 5 }, erreur: "source_breaks" },
  { album: "atelier", args: { from: 1, slot: 0, to: 6 }, erreur: "source_breaks" },
  { album: "mauritanie", args: { from: 4, slot: 0, to: 5 }, erreur: "target_text" },
  { album: "atelier", args: { from: 3, slot: 0, to: 3 }, erreur: "no_target" },
  { album: "atelier", args: { from: 3, slot: 9, to: 4 }, erreur: "slot_out_of_range" },
  { album: "atelier", args: { from: 3, slot: 0, to: 99 }, erreur: "spread_out_of_range" },
  { album: "atelier", args: { from: 99, slot: 0, to: 3 }, erreur: "spread_out_of_range" },
  {
    entree: { ...A, spreads: [A.spreads[5], TEXTE_VIDE] },
    args: { from: 0, slot: 0, to: 1 },
    erreur: "target_text",
    note: "vers une page de texte vide (écarts 24-25)",
  },
]);

const CURATION = [
  { src: "p0.jpg", reason: "doublon", kept: "p1.jpg", focal: [0.5, 0.42] },
  { src: "x1.jpg", reason: "doublon", kept: "p0.jpg", focal: [0.3, 0.3] },
  { src: "x2.jpg", reason: "parasite", focal: [0.5, 0.42] },
];
geste(
  "tri_entries",
  "triEntries",
  (a, g) => ({ v: triEntries(a, g.curation, g.thumbs) }),
  [
    { album: "atelier", args: { curation: CURATION, thumbs: ["p0.jpg", "x1.jpg", "x2.jpg", "y1.jpg", "p5.jpg", "y2.jpg"] } },
    { album: "atelier", args: { curation: [], thumbs: [] } },
    { album: "atelier", args: { curation: [], thumbs: ["z.jpg", "p23.jpg"] } },
    { album: "corse", args: { curation: CURATION, thumbs: ["x1.jpg", "a.jpg"] } },
  ],
);

geste("spread_of", "spreadOf", (a, g) => ({ v: spreadOf(a, g.src) }), [
  { album: "atelier", args: { src: "p14.jpg" } },
  { album: "atelier", args: { src: "p0.jpg" } },
  { album: "atelier", args: { src: "p28.jpg" } },
  { album: "atelier", args: { src: "absente.jpg" } },
  { album: "corse", args: { src: "2013-10-27_154830_L1110814.jpg" } },
]);

geste(
  "rescue_photo",
  "rescuePhoto",
  (a, g) => {
    const r = rescuePhoto(a, g.photo, g.anchor);
    return r ? { v: { album: canon(r.album), at: r.at } } : { refus: true };
  },
  [
    { album: "atelier", args: { photo: photo("neuve.jpg"), anchor: 4 }, note: "sur l'ancre" },
    { album: "atelier", args: { photo: photo("neuve.jpg"), anchor: 3 }, note: "l'ancre est pleine : la suivante" },
    { album: "atelier", args: { photo: photo("neuve.jpg"), anchor: 6 }, note: "dernière avant la fin" },
    { album: "atelier", args: { photo: photo("neuve.jpg"), anchor: 8 }, note: "à la fin du livre : la précédente" },
    { album: "atelier", args: { photo: photo("neuve.jpg"), anchor: 0 }, erreur: "no_room", note: "depuis la page 1, la recherche part de la suivante" },
    { album: "corse", args: { photo: photo("neuve.jpg"), anchor: 0 }, note: "jamais sur la page 1" },
    { album: "corse", args: { photo: photo("neuve.jpg"), anchor: 5 }, note: "quad plein, voisine" },
    { album: "mauritanie", args: { photo: photo("neuve.jpg", [0.1, 0.9]), anchor: 1 }, note: "une page blanche devient un solo" },
    { album: "atelier", args: { photo: photo("neuve.jpg"), anchor: 99 }, erreur: "no_room" },
    {
      entree: { ...A, spreads: [A.spreads[3], A.spreads[3], A.spreads[3]] },
      args: { photo: photo("neuve.jpg"), anchor: 1 },
      erreur: "no_room",
      note: "tout le voisinage est plein",
    },
    {
      entree: { ...A, spreads: [A.spreads[4], TEXTE_VIDE, A.spreads[4]] },
      args: { photo: photo("neuve.jpg"), anchor: 1 },
      note: "l'ancre est une page de texte vide : la suivante (écarts 24-25)",
    },
    {
      entree: { ...A, spreads: [A.spreads[4], TEXTE_VIDE, GARDE_VIDE] },
      args: { photo: photo("neuve.jpg"), anchor: 1 },
      erreur: "no_room",
      note: "toutes les voisines sont des pages de texte",
    },
  ],
);

geste(
  "photo_en_page_une",
  "photoEnPageUne",
  (a, g) => ({ v: photoEnPageUne(a, g.apres) }),
  [
    { album: "atelier", args: { apres: A }, note: "rien ne change" },
    { album: "atelier", args: { apres: canon(addPhoto(A, 0, photo("neuve.jpg"))) }, note: "une photo arrive en page 1" },
    { album: "atelier", args: { apres: canon(movePhoto(A, 3, 0, 4)) }, note: "la page 1 ne bouge pas" },
    { album: "corse", args: { apres: C }, note: "rien" },
    { album: "corse", args: { apres: canon(removeSpread(C, 0)) }, note: "la planche 0 est retirée, la suivante prend sa place" },
    { album: "atelier", args: { apres: { ...A, spreads: [] } }, note: "aucune planche" },
  ],
);

geste("swap_photos", "swapPhotos", (a, g) => alb(a, swapPhotos(a, g.at, g.a, g.b)), [
  { entree: ENCADRE, args: { at: 4, a: 0, b: 2 }, note: "le cadre reste à sa place" },
  { entree: VOILE, args: { at: 4, a: 0, b: 2 }, note: "le voile reste à sa place" },
  { entree: HABILLE, args: { at: 4, a: 0, b: 2 }, note: "l'habit reste à sa place" },
  { album: "atelier", args: { at: 3, a: 0, b: 2 } },
  { album: "atelier", args: { at: 1, a: 0, b: 7 }, note: "les points focaux voyagent" },
  { album: "corse", args: { at: 6, a: 1, b: 2 }, note: "planche figée" },
  { album: "atelier", args: { at: 3, a: 1, b: 0 }, note: "la case 1 a un focal et un zoom" },
  { album: "atelier", args: { at: 3, a: 2, b: 2 }, note: "la même case : inchangé" },
  { album: "atelier", args: { at: 3, a: 0, b: 9 }, erreur: "slot_out_of_range" },
  { album: "atelier", args: { at: 3, a: 9, b: 0 }, erreur: "slot_out_of_range" },
  { album: "atelier", args: { at: 99, a: 0, b: 1 }, erreur: "spread_out_of_range" },
]);

geste(
  "set_slot_crop",
  "setSlotCrop",
  (a, g) => alb(a, setSlotCrop(a, g.at, g.slot, g.focal, g.zoom)),
  [
    { album: "atelier", args: { at: 3, slot: 0, focal: [0.2, 0.8], zoom: 2 } },
    { album: "atelier", args: { at: 3, slot: 0, focal: [-0.5, 1.5], zoom: 9 }, note: "bornés à [0, 1] et 4" },
    { album: "atelier", args: { at: 3, slot: 0, focal: [1.7, -0.3], zoom: 2 }, note: "x au-dessus de 1, y sous 0 : bornés à 1 et 0" },
    { album: "atelier", args: { at: 3, slot: 1, focal: [0.95, 0.5], zoom: 2 }, note: "un point focal à 0,95 reste tel quel (aucun plafond à 0,9)" },
    { album: "atelier", args: { at: 3, slot: 1, focal: [0.1, 0.9], zoom: 1 }, note: "le zoom 1 quitte le fichier" },
    { album: "atelier", args: { at: 3, slot: 1, focal: [0.1, 0.9], zoom: 0.4 }, note: "sous 1, le zoom vaut 1" },
    { album: "atelier", args: { at: 3, slot: 1, focal: [0.4, 0.4], zoom: 2.5 } },
    { album: "mauritanie", args: { at: 2, slot: 0, focal: [0.5, 0.42], zoom: 1 }, note: "retirer le zoom 1,5" },
    { album: "mauritanie", args: { at: 2, slot: 0, focal: [0.5, 0.42], zoom: 1.5 }, note: "ni le focal ni le zoom ne bougent" },
    { album: "atelier", args: { at: 3, slot: 1, focal: [0.1, 0.9], zoom: 2 }, note: "la même valeur : inchangé" },
    { album: "atelier", args: { at: 3, slot: 0, focal: [0.5, 0.5], zoom: 1 }, note: "la case est déjà là : inchangé" },
    { album: "corse", args: { at: 6, slot: 2, focal: [0.9, 0.1], zoom: 3 }, note: "planche figée" },
    { album: "atelier", args: { at: 3, slot: 9, focal: [0.5, 0.5], zoom: 2 }, erreur: "slot_out_of_range" },
    { album: "atelier", args: { at: 99, slot: 0, focal: [0.5, 0.5], zoom: 2 }, erreur: "spread_out_of_range" },
  ],
);

geste(
  "set_slot_cadre",
  "setSlotCadre",
  (a, g) => alb(a, setSlotCadre(a, g.at, g.slot, g.cadre)),
  [
    { album: "atelier", args: { at: 3, slot: 0, cadre: [0.25, 0.1, 0.5, 0.5] } },
    { album: "atelier", args: { at: 3, slot: 0, cadre: [-2, 0.9, 0.5, 0.5] }, note: "tenu dans la page" },
    { album: "atelier", args: { at: 3, slot: 0, cadre: [-0.02, 0.4, 0.8, 0.8] }, note: "sorti de sa case" },
    { album: "atelier", args: { at: 3, slot: 0, cadre: [0, 0, 6, 6] }, note: "pas plus grand que la page" },
    { album: "atelier", args: { at: 3, slot: 0, cadre: [0.1, 0.1, 0.01, 0.01] }, note: "agrandi jusqu'au plancher" },
    { album: "atelier", args: { at: 8, slot: 1, cadre: [0.5, 0.5, 0.5, 0.5] }, note: "une case carnet, dans son repère" },
    { album: "atelier", args: { at: 8, slot: 1, cadre: [3, -3, 1.2, 1.2] }, note: "une case carnet, contre le bord de sa page" },
    { album: "atelier", args: { at: 3, slot: 0, cadre: [0, 0, 1, 1] }, note: "pleine déjà : inchangé" },
    { album: "atelier", args: { at: 3, slot: 0, cadre: null }, note: "pleine déjà : inchangé" },
    { entree: HABILLE, args: { at: 4, slot: 0, cadre: [0.1, 0.2, 0.6, 0.6] }, note: "une photo habillée" },
    { entree: HABILLE, args: { at: 4, slot: 0, cadre: [4, -4, 1.4, 1.4] }, note: "une photo habillée, contre le bord de sa page" },
    { entree: ENCADRE, args: { at: 4, slot: 0, cadre: null }, note: "la taille d'origine retire la clé" },
    { entree: ENCADRE, args: { at: 4, slot: 0, cadre: [0.25, 0.25, 0.5, 0.5] }, note: "la même valeur : inchangé" },
    { album: "atelier", args: { at: 3, slot: 9, cadre: null }, erreur: "slot_out_of_range" },
    { album: "atelier", args: { at: 99, slot: 0, cadre: null }, erreur: "spread_out_of_range" },
  ],
);

geste("set_slot_voile", "setSlotVoile", (a, g) => alb(a, setSlotVoile(a, g.at, g.slot, g.voile)), [
  { album: "atelier", args: { at: 3, slot: 0, voile: true } },
  { album: "atelier", args: { at: 3, slot: 0, voile: false }, note: "déjà clair : inchangé" },
  { entree: VOILE, args: { at: 4, slot: 0, voile: false }, note: "la clé s'en va" },
  { album: "atelier", args: { at: 3, slot: 9, voile: true }, erreur: "slot_out_of_range" },
  { album: "atelier", args: { at: 99, slot: 0, voile: true }, erreur: "spread_out_of_range" },
]);

geste("set_slot_habit", "setSlotHabit", (a, g) => alb(a, setSlotHabit(a, g.at, g.slot, g.habit)), [
  { album: "atelier", args: { at: 3, slot: 0, habit: { angle: -4, bord_mm: 3, contour: "arche" } } },
  { album: "atelier", args: { at: 3, slot: 0, habit: { contour: "coin:hg" } }, note: "un contour seul" },
  { album: "atelier", args: { at: 3, slot: 0, habit: { angle: 90, bord_mm: 99 } }, note: "tenu dans ses bornes" },
  { album: "atelier", args: { at: 3, slot: 0, habit: {} }, note: "une case droite n'a rien à redresser : inchangé" },
  { album: "atelier", args: { at: 8, slot: 1, habit: {} }, note: "redresse une case carnet" },
  { album: "atelier", args: { at: 3, slot: 0, habit: null }, note: "aucun habit déjà : inchangé" },
  { entree: HABILLE, args: { at: 4, slot: 0, habit: null }, note: "la clé s'en va" },
  { entree: HABILLE, args: { at: 4, slot: 0, habit: { angle: 5, bord_mm: 2, contour: "rond" } }, note: "le même : inchangé" },
  { album: "atelier", args: { at: 3, slot: 0, habit: { contour: "etoile" } }, erreur: "unknown_contour" },
  { album: "atelier", args: { at: 3, slot: 9, habit: null }, erreur: "slot_out_of_range" },
  { album: "atelier", args: { at: 99, slot: 0, habit: null }, erreur: "spread_out_of_range" },
]);

const reglage = (expo: number, contraste: number, nb: boolean): Reglage => ({ expo, contraste, nb });
geste("set_reglage", "setReglage", (a, g) => alb(a, setReglage(a, g.src, g.reglage)), [
  { album: "atelier", args: { src: "p0.jpg", reglage: reglage(0.5, 0, false) } },
  { album: "atelier", args: { src: "p0.jpg", reglage: reglage(3, -3, true) }, note: "borné à ±1" },
  { album: "atelier", args: { src: "p0.jpg", reglage: reglage(0, 0, true) }, note: "noir et blanc seul" },
  { album: "atelier", args: { src: "p0.jpg", reglage: reglage(0, 0, false) }, note: "l'identité sans entrée : inchangé" },
  { album: "mauritanie", args: { src: "2019-03-10_210002_IMG_1009.heic", reglage: reglage(0, 0, false) }, note: "l'identité retire l'entrée, et la table avec elle" },
  { album: "mauritanie", args: { src: "2019-03-10_210002_IMG_1009.heic", reglage: reglage(0.25, -0.1, false) }, note: "la même valeur : inchangé" },
  { album: "mauritanie", args: { src: "2019-03-10_210002_IMG_1009.heic", reglage: reglage(-0.75, 0.5, true) }, note: "remplace" },
  { album: "mauritanie", args: { src: "2019-02-25_103107_20190225_103108.jpg", reglage: reglage(0.1, 0, false) }, note: "une deuxième entrée" },
  { album: "mauritanie", args: { src: "2019-03-10_210002_IMG_1009.heic", reglage: reglage(1.5, 0, false) }, note: "borné" },
  { album: "corse", args: { src: "absente.jpg", reglage: reglage(0.2, 0.2, false) }, note: "une source qui n'est pas dans l'album" },
]);

geste("place_photo", "placePhoto", (a, g) => alb(a, placePhoto(a, g.at, g.slot, g.photo)), [
  { entree: ENCADRE, args: { at: 4, slot: 0, photo: photo("neuve.jpg") }, note: "le cadre reste à sa place" },
  { entree: VOILE, args: { at: 4, slot: 0, photo: photo("neuve.jpg") }, note: "le voile reste à sa place" },
  { album: "atelier", args: { at: 3, slot: 0, photo: photo("neuve.jpg", [0.3, 0.3]) } },
  { album: "atelier", args: { at: 3, slot: 2, photo: photo("p14.jpg") }, erreur: "duplicate" },
  { album: "atelier", args: { at: 3, slot: 0, photo: photo("p14.jpg", [0.9, 0.9]) }, note: "la même photo à la même place : le focal change" },
  { album: "corse", args: { at: 6, slot: 1, photo: photo("neuve.jpg") }, note: "planche figée" },
  { album: "mauritanie", args: { at: 2, slot: 0, photo: photo("2019-02-25_103030_20190225_103030.jpg") }, note: "une photo d'une autre planche" },
  { album: "atelier", args: { at: 3, slot: 9, photo: photo("neuve.jpg") }, erreur: "slot_out_of_range" },
  { album: "atelier", args: { at: 99, slot: 0, photo: photo("neuve.jpg") }, erreur: "spread_out_of_range" },
]);

geste(
  "poser_dans_case",
  "poserDansCase",
  (a, g) => alb(a, poserDansCase(a, g.at, g.cellule, g.photo, g.gabarit)),
  [
    { album: "atelier", args: { at: 0, cellule: 0, photo: photo("neuve.jpg"), gabarit: "solo" }, note: "une planche vide prend le gabarit du moteur" },
    { album: "atelier", args: { at: 0, cellule: 0, photo: photo("neuve.jpg"), gabarit: "duo_portrait" } },
    { album: "atelier", args: { at: 0, cellule: 0, photo: photo("neuve.jpg"), gabarit: "vide" }, erreur: "slot_not_empty", note: "un gabarit sans case" },
    { album: "atelier", args: { at: 0, cellule: 1, photo: photo("neuve.jpg"), gabarit: "solo" }, erreur: "slot_not_empty" },
    { album: "atelier", args: { at: 5, cellule: 0, photo: photo("neuve.jpg"), gabarit: "solo" }, erreur: "slot_not_empty", note: "la planche n'est pas vide" },
    { album: "atelier", args: { at: 0, cellule: 0, photo: photo("neuve.jpg") }, erreur: "slot_not_empty", note: "sans gabarit, une planche vide ne se remplit pas" },
    { entree: atelierTronque(4, 2), args: { at: 4, cellule: 2, photo: photo("neuve.jpg") }, note: "la case vide d'un trio de deux photos" },
    { entree: atelierTronque(4, 2), args: { at: 4, cellule: 1, photo: photo("neuve.jpg") }, erreur: "slot_not_empty", note: "la case est prise" },
    { entree: atelierTronque(4, 2), args: { at: 4, cellule: 3, photo: photo("neuve.jpg") }, erreur: "slot_not_empty", note: "au-delà de la première case vide" },
    { album: "atelier", args: { at: 3, cellule: 4, photo: photo("neuve.jpg") }, erreur: "slot_not_empty", note: "au-delà de la capacité" },
    { album: "mauritanie", args: { at: 6, cellule: 4, photo: photo("neuve.jpg") }, erreur: "spread_locked" },
    { album: "mauritanie", args: { at: 5, cellule: 0, photo: photo("neuve.jpg"), gabarit: "solo" }, erreur: "text_spread" },
    { album: "mauritanie", args: { at: 1, cellule: 0, photo: photo("neuve.jpg"), gabarit: "solo" }, note: "la page blanche" },
    { album: "mauritanie", args: { at: 7, cellule: 0, photo: photo("neuve.jpg"), gabarit: "solo" }, erreur: "slot_not_empty", note: "ce n'est pas une planche vide" },
    { album: "atelier", args: { at: 99, cellule: 0, photo: photo("neuve.jpg") }, erreur: "spread_out_of_range" },
  ],
);

geste(
  "set_slot_caption",
  "setSlotCaption",
  (a, g) => alb(a, setSlotCaption(a, g.at, g.slot, g.caption)),
  [
    { album: "atelier", args: { at: 3, slot: 0, caption: "Bonjour" } },
    { album: "atelier", args: { at: 3, slot: 0, caption: "  Bonjour \n " }, note: "rognée" },
    { album: "atelier", args: { at: 3, slot: 0, caption: "  x　﻿" }, note: "les blancs de JavaScript : l'insécable, le cadratin, l'idéographique, le BOM" },
    { album: "atelier", args: { at: 3, slot: 0, caption: "\u0085x\u0085" }, note: "U+0085 n'est pas un blanc de JavaScript" },
    { album: "atelier", args: { at: 3, slot: 0, caption: "   " }, erreur: undefined, note: "une légende absente reste absente : inchangé" },
    { album: "mauritanie", args: { at: 4, slot: 1, caption: "" }, note: "efface" },
    { album: "mauritanie", args: { at: 4, slot: 1, caption: "Atar · 28 février 2019" }, note: "la même : inchangé" },
    { album: "mauritanie", args: { at: 4, slot: 1, caption: " Atar · 28 février 2019 " }, note: "la même, une fois rognée : inchangé" },
    { album: "corse", args: { at: 6, slot: 0, caption: "Figée" }, note: "planche figée" },
    { album: "atelier", args: { at: 3, slot: 9, caption: "x" }, erreur: "slot_out_of_range" },
    { album: "atelier", args: { at: 99, slot: 0, caption: "x" }, erreur: "spread_out_of_range" },
  ],
);

const nul = (c: string | null | undefined) => c ?? undefined;
const LEGENDES: [string | null, string][] = [
  [null, "3 nov. 2013"], ["", "3 nov. 2013"], ["Calvi", "3 nov. 2013"],
  ["Calvi · 3 nov. 2013", "3 nov. 2013"], ["3 nov. 2013", "3 nov. 2013"],
  ["Calvi · 3 nov. 2013 · 3 nov. 2013", "3 nov. 2013"], ["x3 nov. 2013", "3 nov. 2013"],
  ["Calvi · 4 nov. 2013", "3 nov. 2013"], [" · 3 nov. 2013", "3 nov. 2013"], ["é · ñ", "ñ"],
];
const cas2 = (): Cas[] => LEGENDES.map(([caption, date]) => ({ args: { caption, date } }));
geste("est_datee", "estDatee", (_a, g) => ({ v: estDatee(nul(g.caption), g.date) }), cas2());
geste("legende_datee", "legendeDatee", (_a, g) => ({ v: legendeDatee(nul(g.caption), g.date) }), cas2());
geste("legende_dedatee", "legendeDedatee", (_a, g) => ({ v: legendeDedatee(nul(g.caption), g.date) }), cas2());

/** Une date par photo de l'album, `n` jours après le 1er mars 2020 ; `sauf` en
 *  retire quelques-unes. */
const datesDe = (a: Album, sauf: string[] = []): Record<string, string> => {
  const out: Record<string, string> = {};
  a.spreads.flatMap((s) => s.slots).forEach((s, i) => {
    if (!sauf.includes(s.src)) out[s.src] = `${1 + (i % 28)} mars 2020`;
  });
  return out;
};
const MD = datesDe(M);
const MD_MAURITANIE: Record<string, string> = {
  ...MD,
  "2019-02-25_104845_20190225_104845.jpg": "28 février 2019",
};
const EN: Record<string, string> = Object.fromEntries(
  Object.entries(MD_MAURITANIE).map(([k, v]) => [k, v.replace("mars", "March").replace("février", "February")]),
);
const datee = (a: Album, d: Record<string, string>, p?: number[]) =>
  daterLegendes(a, d, p).album;

geste(
  "dater_legendes",
  "daterLegendes",
  (a, g) => {
    const r = daterLegendes(a, g.dates, g.planches, g.autres);
    return {
      v: { album: canon(r.album), datees: r.datees, sansDate: r.sansDate },
    };
  },
  [
    { album: "mauritanie", args: { dates: MD_MAURITANIE } },
    { album: "mauritanie", args: { dates: MD_MAURITANIE, planches: [2, 4] }, note: "deux planches" },
    { album: "mauritanie", args: { dates: MD_MAURITANIE, planches: [99, 3] }, note: "une planche qui n'existe pas est ignorée" },
    { album: "mauritanie", args: { dates: datesDe(M, ["2019-02-25_103107_20190225_103108.jpg"]) }, note: "une photo sans date fiable" },
    { album: "mauritanie", args: { dates: { ...MD, "2019-02-25_103107_20190225_103108.jpg": "" } }, note: "une date vide vaut une date absente" },
    { album: "mauritanie", args: { dates: {} }, note: "aucune date" },
    { album: "mauritanie", args: { dates: MD_MAURITANIE, planches: [] }, note: "aucune planche visée" },
    { entree: datee(M, MD_MAURITANIE), args: { dates: MD_MAURITANIE }, note: "déjà datées : rien ne change, mais elles comptent" },
    { entree: datee(M, EN), args: { dates: MD_MAURITANIE, autres: [EN] }, note: "datées dans l'autre langue : la date se remplace" },
    { entree: datee(M, EN), args: { dates: MD_MAURITANIE, autres: [] }, note: "sans la table de l'autre langue, la date s'ajoute" },
    { album: "corse", args: { dates: datesDe(C) } },
    { album: "atelier", args: { dates: datesDe(A) } },
  ],
);

geste(
  "dedater_legendes",
  "dedaterLegendes",
  (a, g) => {
    const r = dedaterLegendes(a, g.dates, g.planches, g.autres);
    return { v: { album: canon(r.album), retirees: r.retirees } };
  },
  [
    { entree: datee(M, MD_MAURITANIE), args: { dates: MD_MAURITANIE } },
    { entree: datee(M, MD_MAURITANIE), args: { dates: MD_MAURITANIE, planches: [4] } },
    { entree: datee(M, MD_MAURITANIE), args: { dates: MD_MAURITANIE, planches: [99] } },
    { entree: datee(M, EN), args: { dates: MD_MAURITANIE, autres: [EN] }, note: "la date de l'autre langue" },
    { entree: datee(M, EN), args: { dates: MD_MAURITANIE }, note: "sans l'autre langue, rien" },
    { album: "mauritanie", args: { dates: MD_MAURITANIE }, note: "la légende « Atar · 28 février 2019 » porte une date" },
    { album: "mauritanie", args: { dates: {} } },
    { album: "corse", args: { dates: datesDe(C) }, note: "rien de daté" },
  ],
);

geste(
  "set_spread_caption",
  "setSpreadCaption",
  (a, g) => alb(a, setSpreadCaption(a, g.at, g.caption)),
  [
    { album: "corse", args: { at: 4, caption: "Corse, jour 2" } },
    { album: "corse", args: { at: 4, caption: "  Rognée  " } },
    { album: "corse", args: { at: 4, caption: "" }, note: "efface" },
    { album: "corse", args: { at: 4, caption: "Calvi" }, note: "la même : inchangé" },
    { album: "corse", args: { at: 3, caption: "   " }, note: "pas de légende, un blanc : inchangé" },
    { album: "corse", args: { at: 6, caption: "Figée" } },
    { album: "mauritanie", args: { at: 5, caption: "La nuit" } },
    { album: "corse", args: { at: 99, caption: "x" }, erreur: "spread_out_of_range" },
  ],
);

geste("set_spread_text", "setSpreadText", (a, g) => alb(a, setSpreadText(a, g.at, g.text)), [
  { album: "mauritanie", args: { at: 5, text: "Un autre texte.\nSur deux lignes." } },
  { album: "mauritanie", args: { at: 5, text: "  espaces gardés  \n" }, note: "le texte n'est pas rogné" },
  { album: "mauritanie", args: { at: 5, text: "" }, note: "vide est une valeur" },
  { album: "mauritanie", args: { at: 5, text: "Le désert, la nuit.\nUne seule lampe." }, note: "le même : inchangé" },
  { album: "atelier", args: { at: 6, text: "" }, note: "pas de texte et rien : inchangé" },
  { album: "atelier", args: { at: 6, text: "sur une planche de photos" }, note: "le geste ne vérifie pas le gabarit" },
  { album: "mauritanie", args: { at: 0, text: "Mauritanie\n\nautre" }, note: "le faux-titre" },
  { album: "atelier", args: { at: 99, text: "x" }, erreur: "spread_out_of_range" },
]);

geste("move_spread", "moveSpread", (a, g) => alb(a, moveSpread(a, g.from, g.to)), [
  { album: "atelier", args: { from: 1, to: 4 } },
  { album: "atelier", args: { from: 6, to: 1 } },
  { album: "atelier", args: { from: 0, to: 8 } },
  { album: "atelier", args: { from: 5, to: 4 }, note: "voisines" },
  { album: "corse", args: { from: 6, to: 2 }, note: "la planche figée est marquée éditée" },
  { album: "mauritanie", args: { from: 9, to: 0 }, note: "le colophon en tête" },
  { album: "atelier", args: { from: 3, to: 3 }, note: "la même place : inchangé" },
  { album: "atelier", args: { from: 3, to: 99 }, erreur: "spread_out_of_range" },
  { album: "atelier", args: { from: 99, to: 3 }, erreur: "spread_out_of_range" },
]);

geste("duplicate_spread", "duplicateSpread", (a, g) => alb(a, duplicateSpread(a, g.at)), [
  { entree: ENCADRE, args: { at: 4 }, note: "la copie garde ses cadres" },
  {
    entree: {
      ...A,
      spreads: [
        {
          ...A.spreads[0],
          caption: "Japon",
          objets: [{ type: "texte", x: 20, y: 30, w: 80, h: 20, texte: "Japon", taille_pt: 30, chapitre: true } as Objet],
        },
      ],
    },
    args: { at: 0 },
    note: "la copie d'une ouverture garde ses mots, pas le chapitre",
  },
  { album: "atelier", args: { at: 3 } },
  { album: "atelier", args: { at: 0 } },
  { album: "atelier", args: { at: 8 } },
  { album: "corse", args: { at: 6 }, note: "la copie d'une planche figée ne l'est pas" },
  { album: "mauritanie", args: { at: 7 }, note: "les objets libres suivent" },
  { album: "mauritanie", args: { at: 9 }, note: "le colophon deux fois" },
  { album: "atelier", args: { at: 99 }, erreur: "spread_out_of_range" },
]);

geste("insert_spread", "insertSpread", (a, g) => alb(a, insertSpread(a, g.at, g.kind)), [
  { album: "atelier", args: { at: 3, kind: "vide" } },
  { album: "atelier", args: { at: 3, kind: "texte" } },
  { album: "atelier", args: { at: -1, kind: "texte" }, note: "-1 : en tête du livre" },
  { album: "atelier", args: { at: 8, kind: "vide" }, note: "à la fin" },
  { album: "atelier", args: { at: 99, kind: "texte" }, note: "au-delà de la fin : à la fin" },
  { album: "atelier", args: { at: -4, kind: "vide" }, note: "très négatif : depuis la fin, comme splice" },
  { album: "atelier", args: { at: -100, kind: "texte" }, note: "au-delà du début : en tête" },
  { album: "corse", args: { at: 0, kind: "texte" } },
  { album: "mauritanie", args: { at: 8, kind: "texte" }, note: "avant le colophon" },
]);

geste("remove_spread", "removeSpread", (a, g) => alb(a, removeSpread(a, g.at)), [
  { album: "atelier", args: { at: 0 } },
  { album: "atelier", args: { at: 8 } },
  { album: "corse", args: { at: 6 }, note: "une planche figée se retire" },
  { album: "mauritanie", args: { at: 9 }, note: "le colophon" },
  { album: "atelier", args: { at: 99 }, erreur: "spread_out_of_range" },
]);

geste("toggle_lock", "toggleLock", (a, g) => alb(a, toggleLock(a, g.at)), [
  { album: "atelier", args: { at: 3 } },
  { album: "corse", args: { at: 6 }, note: "déverrouille" },
  { album: "atelier", args: { at: 5 }, note: "une planche éditée : le badge reste" },
  { album: "mauritanie", args: { at: 6 } },
  { album: "atelier", args: { at: 99 }, erreur: "spread_out_of_range" },
]);

const ORIGINE: Spread = { template: "quad", slots: [photo("o1.jpg"), photo("o2.jpg"), photo("o3.jpg"), photo("o4.jpg")], edited: true, locked: true, caption: "Origine" };
const ORIGINE_SIMPLE: Spread = { template: "solo", slots: [photo("o1.jpg")] };
geste("restore_spread", "restoreSpread", (a, g) => alb(a, restoreSpread(a, g.at, g.origine)), [
  { album: "atelier", args: { at: 3, origine: ORIGINE }, note: "badge et cadenas retirés" },
  { album: "corse", args: { at: 6, origine: ORIGINE_SIMPLE } },
  { album: "mauritanie", args: { at: 7, origine: ORIGINE }, note: "les objets de l'origine, et pas les siens" },
  { album: "atelier", args: { at: 99, origine: ORIGINE }, erreur: "spread_out_of_range" },
]);

const couv = (c: Partial<Cover> & { title: string }): Cover => c;
geste("set_cover", "setCover", (a, g) => alb(a, setCover(a, g.cover)), [
  { album: "corse", args: { cover: couv({ title: "Corse, automne 2013", subtitle: "Du 27 octobre au 3 novembre 2013" }) } },
  { album: "mauritanie", args: { cover: couv({ title: "Mauritanie, 2019" }) }, note: "la première ligne du faux-titre suit" },
  { album: "mauritanie", args: { cover: couv({ title: "   " }) }, note: "un titre vide : le faux-titre reprend celui de l'album" },
  { album: "mauritanie", args: { cover: couv({ title: "  Un été  " }) }, note: "le titre du livre est celui de la couverture, tel quel (non rogné, comme cover::titre_du_livre)" },
  { album: "atelier", args: { cover: couv({ title: "Atelier !", photo: photo("p0.jpg", [0.3, 0.6]), fond: "#112233" }) }, note: "un album sans couverture en reçoit une" },
  { album: "corse", args: { cover: couv({ title: "Corse", photo: { ...photo("2013-10-27_154830_L1110814.jpg"), zoom: 1 } }) }, note: "zoom 1 ne s'écrit pas" },
  { album: "corse", args: { cover: couv({ title: "Corse", back_text: "Quatrième.", back_photo: { photo: photo("p.jpg"), position: "bas", taille: "grande" }, back_taille_pt: 11 }) } },
  { album: "corse", args: { cover: couv({ title: "Corse", subtitle: "", back_text: "" }) }, note: "les chaînes vides ne s'écrivent pas" },
  { album: "mauritanie", args: { cover: M.cover as Cover }, note: "la même couverture" },
]);

geste("set_fond", "setFond", (a, g) => alb(a, setFond(a, g.fond)), [
  { album: "corse", args: { fond: "#AABBCC" }, note: "rangé en minuscules" },
  { album: "corse", args: { fond: "#f3ead8" } },
  { album: "atelier", args: { fond: "#102030" }, note: "un album sans couverture en reçoit une" },
  { album: "atelier", args: { fond: null }, note: "pas de fond et pas de couverture : inchangé" },
  { album: "corse", args: { fond: null }, note: "pas de fond : inchangé" },
  { album: "mauritanie", args: { fond: null }, note: "retire le fond" },
  { album: "mauritanie", args: { fond: "#1A1A1A" }, note: "la même couleur : inchangé" },
  { album: "mauritanie", args: { fond: "#ffffff" } },
  { album: "corse", args: { fond: "red" }, erreur: "invalid_color" },
  { album: "corse", args: { fond: "#abc" }, erreur: "invalid_color" },
  { album: "corse", args: { fond: "#abcdeg" }, erreur: "invalid_color" },
  { album: "corse", args: { fond: "" }, erreur: "invalid_color" },
]);

const cote = (c: string) => c as CoteDuFond;
geste(
  "set_fond_de_page",
  "setFondDePage",
  (a, g) => alb(a, setFondDePage(a, g.at, cote(g.cote), g.couleur)),
  [
    { album: "corse", args: { at: 2, cote: "gauche", couleur: "#FFAA00" } },
    { album: "corse", args: { at: 2, cote: "droite", couleur: "#ffaa00" } },
    { album: "corse", args: { at: 2, cote: "les-deux", couleur: "#ffaa00" } },
    { album: "corse", args: { at: 2, cote: "les-deux", couleur: null }, note: "pas de fond : inchangé" },
    { album: "mauritanie", args: { at: 4, cote: "les-deux", couleur: null }, note: "retire le fond de gauche" },
    { album: "mauritanie", args: { at: 4, cote: "gauche", couleur: "#F3EAD8" }, note: "la même couleur : inchangé" },
    { album: "mauritanie", args: { at: 4, cote: "les-deux", couleur: "#f3ead8" }, note: "la droite change, la gauche non" },
    { album: "mauritanie", args: { at: 4, cote: "droite", couleur: "#000000" } },
    { album: "mauritanie", args: { at: 6, cote: "gauche", couleur: "#000" }, erreur: "invalid_color", note: "une planche figée avec une mauvaise couleur" },
    { album: "mauritanie", args: { at: 6, cote: "gauche", couleur: "#000000" } },
    { album: "corse", args: { at: 99, cote: "gauche", couleur: "#000000" }, erreur: "spread_out_of_range" },
    { album: "corse", args: { at: 2, cote: "gauche", couleur: "jaune" }, erreur: "invalid_color" },
  ],
);

geste(
  "set_fond_de_toutes_les_pages",
  "setFondDeToutesLesPages",
  (a, g) => alb(a, setFondDeToutesLesPages(a, g.couleur)),
  [
    { album: "corse", args: { couleur: "#101010" } },
    { album: "corse", args: { couleur: null }, note: "aucun fond : inchangé" },
    { album: "mauritanie", args: { couleur: null }, note: "retire le seul fond" },
    { album: "mauritanie", args: { couleur: "#f3ead8" }, note: "une planche l'a déjà à gauche" },
    { album: "atelier", args: { couleur: "#ABCDEF" } },
    { entree: { ...A, spreads: [] }, args: { couleur: "#ABCDEF" }, note: "aucune planche : inchangé" },
    { album: "corse", args: { couleur: "bleu" }, erreur: "invalid_color" },
  ],
);

geste("rename_album", "renameAlbum", (a, g) => alb(a, renameAlbum(a, g.title)), [
  { album: "corse", args: { title: "Corse 2013" }, note: "la couverture suit" },
  { album: "mauritanie", args: { title: "Mauritanie 2019" }, note: "la couverture et le faux-titre suivent" },
  { album: "atelier", args: { title: "Atelier 2" }, note: "sans couverture" },
  { album: "corse", args: { title: "  Corse rognée \n" } },
  { album: "corse", args: { title: " Corse　" } },
  { album: "corse", args: { title: "corse-2013" }, note: "le même titre : inchangé" },
  {
    entree: setCover(M, { title: "Un autre titre" }),
    args: { title: "Mauritanie, le retour" },
    note: "la couverture a son propre titre : elle ne suit pas, le faux-titre non plus",
  },
  {
    entree: setCover(M, { title: "   " }),
    args: { title: "Mauritanie bis" },
    note: "une couverture au titre blanc ne suit pas, mais le titre du livre est celui de l'album",
  },
  { album: "corse", args: { title: "" }, erreur: "empty_title" },
  { album: "corse", args: { title: " \t\n" }, erreur: "empty_title" },
]);

const GARDE2: Spread = { template: "garde", slots: [], text: "Titre neuf\n\nLignes" };
const COLOPHON2: Spread = { template: "colophon", slots: [], text: "Colophon\n\nautre" };
geste("set_garde", "setGarde", (a, g) => alb(a, setGarde(a, g.spread)), [
  { album: "mauritanie", args: { spread: GARDE2 }, note: "remplace le faux-titre, en tête" },
  { album: "corse", args: { spread: GARDE2 }, note: "ajoute en tête" },
  { album: "mauritanie", args: { spread: null }, note: "retire" },
  { album: "corse", args: { spread: null }, note: "pas de faux-titre : inchangé" },
  { album: "atelier", args: { spread: GARDE2 } },
]);

geste("set_colophon", "setColophon", (a, g) => alb(a, setColophon(a, g.spread)), [
  { album: "corse", args: { spread: null }, note: "retire" },
  { album: "corse", args: { spread: COLOPHON2 }, note: "remplace, en queue" },
  { album: "atelier", args: { spread: COLOPHON2 }, note: "ajoute en queue" },
  { album: "atelier", args: { spread: null }, note: "pas de colophon : inchangé" },
  { album: "mauritanie", args: { spread: null } },
]);

geste("has_garde", "hasGarde", (a) => ({ v: hasGarde(a) }), [
  { album: "mauritanie" }, { album: "corse" }, { album: "atelier" },
]);
geste("has_colophon", "hasColophon", (a) => ({ v: hasColophon(a) }), [
  { album: "mauritanie" }, { album: "corse" }, { album: "atelier" },
]);

// ---- les objets libres (V2-s2) ----------------------------------------------
//
// `edits.ts` ne décide pas qu'une boîte a le droit d'être là : la souris et le
// collage le font passer par `scene.ts` avant. Les gestes reçoivent donc la
// boîte de la page, les cases photo et la géométrie de la planche, que ce
// fichier calcule comme `App.tsx` (`gardesDePose`). Les rectangles sont écrits
// dans les arguments du vecteur, en repère moteur ; la géométrie `g`, elle, se
// déduit de l'album des deux côtés (`spreadGeometry` / `pdf::geometry`).

const OB = ALBUMS.objets;
/** Ce que `gardesDePose` rend de la planche `at` de l'album `nom`. */
const gd = (nom: string, at: number, droite: boolean) => {
  const a = ALBUMS[nom];
  const { page, photos } = gardesDePose(a, a.spreads[at], droite);
  return { page, photos };
};
const PAGE_G = gd("objets", 1, false).page;
const PAGE_D = gd("objets", 1, true).page;
const rectP = (x: number, y: number, w: number, h: number): Rect => ({ x, y, w, h });
const bloc = (x: number, y: number, w: number, h: number, texte = "", extra: Partial<Objet> = {}) =>
  ({ x, y, w, h, type: "texte", texte, taille_pt: 26, ...extra }) as Objet;
const objetsSur = (at: number, objets: Objet[], base: Album = OB): Album => {
  const a: Album = JSON.parse(JSON.stringify(base));
  a.spreads[at].objets = objets;
  return a;
};
/** Un bloc qui porte le titre du chapitre (O1). */
const titre = (texte: string) => bloc(20, 30, 80, 20, texte, { chapitre: true } as Partial<Objet>);
const chapitre = (at: number, nom: string, objets: Objet[]): Album => {
  const a = objetsSur(at, objets);
  a.spreads[at].caption = nom;
  return a;
};
const g = (a: Album) => spreadGeometry(a);

geste("set_spread_caption_titre", "setSpreadCaption", (a, p) => alb(a, setSpreadCaption(a, p.at, p.caption)), [
  { entree: chapitre(1, "Corse", [bloc(1, 1, 9, 9, "x"), titre("Corse")]), args: { at: 1, caption: " Japon " }, note: "le bloc titre suit" },
  { entree: chapitre(1, "Corse", [titre("Corse")]), args: { at: 1, caption: "" }, note: "vidé des deux côtés" },
]);

geste(
  "add_objet",
  "addObjet",
  (a, p) => alb(a, addObjet(a, p.at, p.page, p.photos, p.a)),
  [
    { album: "objets", args: { at: 1, page: PAGE_G, photos: [] }, note: "naît au centre, à 60 % de la largeur" },
    { album: "objets", args: { at: 1, page: PAGE_D, photos: [] }, note: "page de droite" },
    { album: "objets", args: { at: 5, page: PAGE_G, photos: [] }, note: "trois objets : le cran de la cascade" },
    { album: "objets", args: { at: 1, page: PAGE_G }, note: "sans liste de photos" },
    { album: "objets", args: { at: 1, ...gd("objets", 1, false) }, note: "un duo : la case de gauche est sous le centre" },
    { album: "objets", args: { at: 1, ...gd("objets", 1, true) }, note: "un duo, page de droite" },
    { album: "objets", args: { at: 2, ...gd("objets", 2, false) }, note: "un quad dont les photos remplissent la page : la grille cherche, sinon la place d'hier" },
    { album: "objets", args: { at: 2, ...gd("objets", 2, true) } },
    { album: "objets", args: { at: 3, ...gd("objets", 3, false) }, note: "un carnet : l'emprise inclinée, bord compris" },
    { album: "objets", args: { at: 3, ...gd("objets", 3, true) } },
    { album: "objets", args: { at: 4, ...gd("objets", 4, false) }, note: "solo : la photo couvre la page de gauche" },
    { album: "objets", args: { at: 1, page: PAGE_G, photos: [PAGE_G] }, note: "aucune position libre : la place d'hier sert, et on pose" },
    { album: "objets", args: { at: 1, page: PAGE_G, photos: [rectP(60, 60, 60, 60)] }, note: "une photo sous le centre : la plus proche position libre" },
    { album: "objets", args: { at: 1, page: PAGE_G, photos: [], a: { x: 100, y: 150 } }, note: "le coin haut gauche au clic" },
    { album: "objets", args: { at: 1, page: PAGE_G, photos: [], a: { x: 500, y: -20 } }, note: "un clic hors page : ramené dedans" },
    { album: "objets", args: { at: 1, page: PAGE_G, photos: [rectP(90, 100, 40, 40)], a: { x: 95, y: 150 } }, note: "un clic sur une photo" },
    {
      entree: objetsSur(1, Array.from({ length: 14 }, (_, i) => bloc(10 + i, 10, 20, 10, `n${i}`))),
      args: { at: 1, page: PAGE_G, photos: [] },
      note: "quatorze objets : le cran s'arrête au bord de la boîte",
    },
    { album: "objets", args: { at: 5, page: PAGE_G, photos: [] }, note: "une planche figée : posée quand même, marquée éditée" },
    { album: "objets", args: { at: 99, page: PAGE_G, photos: [] }, erreur: "spread_out_of_range" },
  ],
);

const FLEURON = 12 / 17;
geste(
  "add_ornement",
  "addOrnement",
  (a, p) => alb(a, addOrnement(a, p.at, p.page, p.pack, p.id, p.rapport, p.photos, p.a)),
  [
    { album: "objets", args: { at: 1, page: PAGE_G, pack: "colophon", id: "fleuron-lierre", rapport: FLEURON, photos: [] }, note: "au tiers de la page, au rapport du dessin" },
    { album: "objets", args: { at: 1, page: PAGE_D, pack: "colophon", id: "filet-flare", rapport: 20, photos: [] }, note: "un filet à 20:1 naît long et fin" },
    { album: "objets", args: { at: 1, page: PAGE_G, pack: "colophon", id: "x", rapport: 1 / 20, photos: [] }, note: "plus haut que la page : la hauteur commande" },
    { album: "objets", args: { at: 1, page: PAGE_G, pack: "colophon", id: "x", rapport: 1, photos: [] } },
    { album: "objets", args: { at: 1, page: PAGE_G, pack: "colophon", id: "x", rapport: 1 } },
    { album: "objets", args: { at: 5, page: PAGE_G, pack: "colophon", id: "separateur-vague", rapport: 4, photos: [] }, note: "la cascade compte les objets déjà là, quels qu'ils soient" },
    { album: "objets", args: { at: 2, ...gd("objets", 2, false), pack: "colophon", id: "fleuron-rose", rapport: FLEURON } },
    { album: "objets", args: { at: 3, ...gd("objets", 3, true), pack: "colophon", id: "fleuron-rose", rapport: 1 } },
    { album: "objets", args: { at: 1, page: PAGE_G, pack: "colophon", id: "fleuron-rose", rapport: FLEURON, photos: [], a: { x: 40, y: 190 } }, note: "au clic" },
    { album: "objets", args: { at: 1, page: PAGE_G, pack: "colophon", id: "fleuron-rose", rapport: FLEURON, photos: [PAGE_G] }, note: "aucune place libre" },
    { album: "objets", args: { at: 99, page: PAGE_G, pack: "colophon", id: "x", rapport: 1, photos: [] }, erreur: "spread_out_of_range" },
  ],
);

geste(
  "add_sticker",
  "addSticker",
  (a, p) => alb(a, addSticker(a, p.at, p.page, p.pack, p.id, p.rapport, p.photos, p.a)),
  [
    { album: "objets", args: { at: 1, page: PAGE_G, pack: "booklibre", id: "coeur", rapport: 100 / 88, photos: [] } },
    { album: "objets", args: { at: 1, page: PAGE_D, pack: "booklibre", id: "palmier", rapport: 1.2, photos: [] }, note: "page de droite" },
    { album: "objets", args: { at: 2, ...gd("objets", 2, true), pack: "booklibre", id: "etoile", rapport: 1 }, note: "avec les photos du quad" },
    { album: "objets", args: { at: 3, ...gd("objets", 3, false), pack: "booklibre", id: "etoile", rapport: 0.9 }, note: "le carnet" },
    { album: "objets", args: { at: 1, ...gd("objets", 1, false), pack: "booklibre", id: "etoile", rapport: 0.9, a: { x: 30, y: 100 } } },
    { album: "objets", args: { at: 1, page: PAGE_G, pack: "booklibre", id: "grand", rapport: 0.1, photos: [] }, note: "un sticker haut et fin" },
    { album: "objets", args: { at: 5, page: PAGE_D, pack: "booklibre", id: "coeur", rapport: 1.1, photos: [] } },
    { album: "objets", args: { at: 7, page: PAGE_G, pack: "booklibre", id: "coeur", rapport: 1.1, photos: [] }, erreur: "spread_out_of_range" },
  ],
);

const colle = (o: Objet, de?: number): ObjetColle => (de === undefined ? o : { ...o, de });
const BLOC = bloc(20, 30, 80, 20, "Atar");
geste(
  "paste_objet",
  "pasteObjet",
  (a, p) => alb(a, pasteObjet(a, p.at, p.colle, p.cases, p.page, g(a))),
  [
    { album: "objets", args: { at: 1, colle: colle(BLOC, 1), cases: [], page: PAGE_G }, note: "sur sa propre planche : décalé de 4 mm" },
    { album: "objets", args: { at: 1, colle: colle(BLOC, 2), cases: [], page: PAGE_G }, note: "ailleurs : il garde sa place" },
    { album: "objets", args: { at: 1, colle: colle(BLOC), cases: [], page: PAGE_G }, note: "sans planche d'origine" },
    { album: "objets", args: { at: 2, colle: colle(BLOC, 2), cases: [], page: PAGE_G }, note: "au-dessus de tout" },
    { album: "objets", args: { at: 1, colle: colle(bloc(60, 60, 80, 30, "x"), 0), ...gd("objets", 1, false), cases: gd("objets", 1, false).photos }, note: "sur une photo : la plus proche position libre" },
    { album: "objets", args: { at: 1, colle: colle(bloc(60, 60, 80, 30, "x"), 0), cases: [PAGE_G], page: PAGE_G }, note: "aucune place libre : il reste où il était" },
    { album: "objets", args: { at: 1, colle: colle(bloc(190, 60, 40, 20, "x"), 0), cases: [], page: PAGE_G }, note: "centre à 210, à gauche du pli, mais à cheval : retenu à gauche" },
    { album: "objets", args: { at: 1, colle: colle(bloc(200, 60, 60, 20, "x"), 0), cases: [], page: PAGE_D }, note: "centre à 230, à droite : retenu à droite" },
    { album: "objets", args: { at: 1, colle: colle(bloc(150, 60, 60, 20, "x"), 1), cases: [], page: PAGE_G }, note: "le décalage pousse au-delà du pli : retenu" },
    { album: "objets", args: { at: 1, colle: colle(bloc(213, 60, 0, 20, "x"), 0), cases: [], page: PAGE_D }, note: "centre exactement sur le pli : à droite" },
    { album: "objets", args: { at: 4, colle: colle(bloc(190, 80, 60, 20, "x", { angle: 45 }), 4), cases: [], page: PAGE_D }, note: "tourné à 45° : les coins franchissent le pli" },
    { album: "objets", args: { at: 4, colle: colle(bloc(100, 100, 80, 10, "x", { angle: 30 }), 4), ...gd("objets", 4, false), cases: gd("objets", 4, false).photos }, note: "tourné, sur la photo" },
    { album: "objets", args: { at: 1, colle: colle(bloc(100, 100, 80, 10, "x", { angle: -30, couleur: "#112233" }), 0), cases: [rectP(100, 100, 25, 15)], page: PAGE_G }, note: "tourné, une photo au bord de la boîte" },
    { album: "objets", args: { at: 1, colle: colle(bloc(100, 100, 80, 10, "x", { angle: 30 }), 0), cases: [rectP(100, 125, 25, 15)], page: PAGE_G }, note: "tourné de +30° : la photo du dessus ne le touche pas (le bloc penche vers le haut à droite, pas à gauche) : il ne bouge pas" },
    { album: "objets", args: { at: 1, colle: colle(bloc(100, 100, 80, 10, "x", { angle: 30 }), 0), cases: [rectP(100, 80, 25, 15)], page: PAGE_G }, note: "tourné de +30° : la photo du dessous le recouvre vraiment (coin gauche abaissé) : il est déplacé" },
    { album: "objets", args: { at: 1, colle: colle({ x: 20, y: 30, w: 40, h: 40, type: "ornement", pack: "colophon", id: "fleuron-rose", couleur: "#445566" } as Objet, 3), cases: [], page: PAGE_G }, note: "un ornement" },
    { album: "objets", args: { at: 1, colle: colle({ x: 230, y: 30, w: 30, h: 26, type: "sticker", pack: "booklibre", id: "coeur" } as Objet, 3), cases: [], page: PAGE_D }, note: "un sticker, page de droite" },
    { album: "objets", args: { at: 1, colle: colle(titre("Atar"), 0), cases: [], page: PAGE_G }, note: "un titre collé ailleurs est un simple texte" },
    { album: "objets", args: { at: 99, colle: colle(BLOC, 1), cases: [], page: PAGE_G }, erreur: "spread_out_of_range" },
  ],
);

geste("duplicate_objet", "duplicateObjet", (a, p) => alb(a, duplicateObjet(a, p.at, p.index, g(a))), [
  { entree: chapitre(1, "Corse", [titre("Corse")]), args: { at: 1, index: 0 }, note: "la copie n'est pas le titre" },
  { album: "objets", args: { at: 2, index: 0 }, note: "décalée de 4 mm, au-dessus de tout" },
  { album: "objets", args: { at: 2, index: 1 }, note: "tourné de 15°, à droite" },
  { album: "objets", args: { at: 2, index: 2 }, note: "un ornement tourné de 30°" },
  { album: "objets", args: { at: 2, index: 3 }, note: "un sticker" },
  { album: "objets", args: { at: 4, index: 0 }, note: "tourné à 45°, sur le pli : la copie est retenue du côté de l'original" },
  { album: "objets", args: { at: 4, index: 1 }, note: "tourné à 90°" },
  { album: "objets", args: { at: 5, index: 2 }, note: "une planche figée" },
  {
    entree: objetsSur(1, [bloc(168, 100, 40, 20, "près du pli")]),
    args: { at: 1, index: 0 },
    note: "la copie décalée franchirait le pli : butée à gauche",
  },
  {
    entree: objetsSur(1, [bloc(214, 100, 40, 20, "près du pli")]),
    args: { at: 1, index: 0 },
    note: "à droite du pli, rien à retenir",
  },
  { album: "objets", args: { at: 2, index: 9 }, erreur: "object_out_of_range" },
  { album: "objets", args: { at: 1, index: 0 }, erreur: "object_out_of_range", note: "une planche sans objet" },
  { album: "objets", args: { at: 99, index: 0 }, erreur: "spread_out_of_range" },
]);

geste("nudge_objet", "nudgeObjet", (a, p) => alb(a, nudgeObjet(a, p.at, p.index, p.dx, p.dy, g(a))), [
  { album: "objets", args: { at: 2, index: 0, dx: 1, dy: 0 }, note: "un millimètre à droite" },
  { album: "objets", args: { at: 2, index: 0, dx: -5, dy: 3 } },
  { album: "objets", args: { at: 2, index: 0, dx: 0, dy: -1 }, note: "vers le bas du fichier" },
  { album: "objets", args: { at: 2, index: 0, dx: 0, dy: 0 }, note: "rien à pousser : le même album" },
  { entree: objetsSur(1, [bloc(133, 100, 80, 20, "au butoir")]), args: { at: 1, index: 0, dx: 5, dy: 0 }, note: "déjà au butoir du pli : le même album" },
  { album: "objets", args: { at: 2, index: 0, dx: 200, dy: 0 }, note: "à gauche, le pli bute" },
  { album: "objets", args: { at: 2, index: 0, dx: 200, dy: 7 }, note: "au butoir en x, mais y bouge : un pas" },
  { album: "objets", args: { at: 2, index: 1, dx: -200, dy: 0 }, note: "tourné à 15°, à droite : butée" },
  { album: "objets", args: { at: 2, index: 1, dx: 4.5, dy: -2.5 }, note: "tourné" },
  { album: "objets", args: { at: 2, index: 2, dx: 3, dy: 3 }, note: "un ornement tourné de 30°" },
  { album: "objets", args: { at: 4, index: 0, dx: 1, dy: 0 }, note: "tourné à 45°, déjà sur le pli : un appui le ramène" },
  { album: "objets", args: { at: 4, index: 0, dx: 0, dy: 0 }, note: "tourné à 45°, déjà sur le pli, sans appui" },
  { album: "objets", args: { at: 4, index: 1, dx: 0.1, dy: 0.2 }, note: "90°" },
  { album: "objets", args: { at: 5, index: 2, dx: -0.5, dy: 0.5 }, note: "planche figée" },
  { album: "objets", args: { at: 2, index: 9, dx: 1, dy: 0 }, erreur: "object_out_of_range" },
  { album: "objets", args: { at: 99, index: 0, dx: 1, dy: 0 }, erreur: "spread_out_of_range" },
]);

geste("set_objet", "setObjet", (a, p) => alb(a, setObjet(a, p.at, p.index, p.objet)), [
  { album: "objets", args: { at: 2, index: 0, objet: bloc(20, 30, 80, 20, "Atar", { angle: 17.5 }) }, note: "tourné" },
  { album: "objets", args: { at: 2, index: 0, objet: bloc(40, 50, 120, 60, "Atar", { taille_pt: 12, alignement: "centre", interligne_mm: 6 } as Partial<Objet>) }, note: "boîte, corps, alignement" },
  { album: "objets", args: { at: 2, index: 0, objet: BLOC }, note: "le même objet : posé et marqué quand même" },
  { album: "objets", args: { at: 2, index: 3, objet: { x: 10, y: 10, w: 20, h: 3, type: "ornement", pack: "colophon", id: "filet-flare", couleur: "#aa0000" } }, note: "un sticker devient un ornement" },
  { album: "objets", args: { at: 2, index: 2, objet: bloc(0, 0, 10, 10, "t", { couleur: "#00ff00" }) }, note: "un ornement devient un bloc" },
  { album: "objets", args: { at: 2, index: 0, objet: bloc(150, 30, 200, 20, "à cheval") }, note: "rien n'est contrôlé : pas de pli, pas de marge" },
  { album: "objets", args: { at: 2, index: 0, objet: bloc(20, 30, 0.5, 0.5, "minuscule") }, note: "pas de taille minimale ici" },
  { album: "objets", args: { at: 5, index: 1, objet: bloc(1, 2, 3, 4, "figée") }, note: "planche figée" },
  { album: "objets", args: { at: 2, index: 0, objet: titre("Le  Japon,\n2026 ") }, note: "devient le titre : le chapitre prend son texte, sur une ligne" },
  { entree: chapitre(1, "Corse", [bloc(20, 30, 80, 20, "")]), args: { at: 1, index: 0, objet: titre("") }, note: "un bloc vide prend le nom du chapitre" },
  { entree: chapitre(1, "Corse", [titre("Corse")]), args: { at: 1, index: 0, objet: titre(" ") }, note: "un titre vidé : plus de chapitre" },
  { entree: chapitre(1, "Corse", [titre("Corse"), bloc(20, 60, 80, 20, "Bastia")]), args: { at: 1, index: 1, objet: titre("Bastia") }, note: "un seul titre : l'autre bloc perd le rôle" },
  { entree: chapitre(1, "Corse", [titre("Corse")]), args: { at: 1, index: 0, objet: bloc(20, 30, 80, 20, "Corse") }, note: "le rôle rendu : le nom du chapitre reste" },
  { album: "objets", args: { at: 2, index: 7, objet: BLOC }, erreur: "object_out_of_range" },
  { album: "objets", args: { at: 1, index: 0, objet: BLOC }, erreur: "object_out_of_range", note: "planche sans objet" },
  { album: "objets", args: { at: 99, index: 0, objet: BLOC }, erreur: "spread_out_of_range" },
]);

// ---- la carte (C-s4) ---------------------------------------------------------

/** L'album « objets » portant deux cartes sur sa planche 1 : celle des photos,
 *  sans réglage, et une carte de voyage en sépia avec un lieu sans réglage
 *  (un fichier réparé à la main). */
const AVEC_CARTES: Album = (() => {
  const a: Album = JSON.parse(JSON.stringify(ALBUMS.objets));
  a.spreads[1].objets = [
    ...(a.spreads[1].objets ?? []),
    { x: 120, y: 30, w: 80, h: 50, type: "carte", source: "photos" },
    { x: 20, y: 40, w: 90, h: 45, type: "carte", debut: 0, fin: 3, reglages: { palette: "sepia", lieux: { "@1.00,2.00": {} } } },
  ];
  return a;
})();
/** Une carte des photos seule sur une planche vide. */
const CARTE_SEULE = (r: { x: number; y: number; w: number; h: number; angle?: number }): Album => {
  const a: Album = JSON.parse(JSON.stringify(ALBUMS.objets));
  a.spreads = [{ template: "vide", slots: [], objets: [{ ...r, type: "carte", source: "photos" }] }];
  return a;
};
const N1 = (ALBUMS.objets.spreads[1].objets ?? []).length;

geste("add_carte", "addCarte", (a, p) => alb(a, addCarte(a, p.at, p.page, p.rapport)), [
  { album: "objets", args: { at: 1, page: PAGE_G, rapport: 1.6 }, note: "plus large que haute : la largeur de la page" },
  { album: "objets", args: { at: 1, page: PAGE_D, rapport: 0.5 }, note: "plus haute que large : la hauteur de la page" },
  { album: "objets", args: { at: 2, page: PAGE_D, rapport: 1 }, note: "sur une planche qui porte déjà des objets" },
  { album: "objets", args: { at: 1, page: PAGE_G, rapport: 0 }, erreur: "invalid_ratio" },
  { album: "objets", args: { at: 99, page: PAGE_G, rapport: 1 }, erreur: "spread_out_of_range" },
]);

geste("set_carte", "setCarte", (a, p) => alb(a, setCarte(a, p.at, p.index, p.reglages, p.rapport)), [
  { entree: AVEC_CARTES, args: { at: 1, index: N1, reglages: { palette: "nuit", forme: "disque_numerote", taille_mm: 9 } } },
  {
    entree: AVEC_CARTES,
    args: { at: 1, index: N1, reglages: { palette: "papier", taille_mm: 6, noms: true, couleur_epingle: "#aa3300", lieux: { "JP:Kyoto@35.02,135.75": { masque: true }, "@1.00,2.00": { nom: "  " }, "@3.00,4.00": { masque: false } } } },
    note: "les défauts, un nom blanc et un lieu sans réglage disparaissent",
  },
  { entree: AVEC_CARTES, args: { at: 1, index: N1, reglages: { relier: false, noms: false, cadrage: { lat: 35, lon: 135.5, demi_km: 40 } } } },
  {
    entree: AVEC_CARTES,
    args: {
      at: 1,
      index: N1,
      reglages: {
        titre: "Notre été",
        sous_titre: "2013",
        cadre: true,
        echelle: true,
        trajet: { courbe: true, pointille: false, couleur: "#112233", epaisseur_mm: 0.8 },
        ajoutes: [{ id: "ajout:1", nom: "Corte", lat: 42.3, lon: 9.15 }, { id: "ajout:2", lat: 42, lon: 9 }],
        ordre: ["ajout:2", "@1.00,2.00"],
        lieux: {
          "ajout:2": { nom: "La cabane", note: "Deux nuits" },
          "@1.00,2.00": { position: { lat: 1.5, lon: 2.5 }, forme: "goutte_numerotee", couleur: "#445566", taille_mm: 8, cote: "gauche" },
        },
      },
    },
    note: "tout ce que K1 règle",
  },
  {
    entree: AVEC_CARTES,
    args: {
      at: 1,
      index: N1,
      reglages: {
        titre: "  ",
        sous_titre: "",
        cadre: false,
        trajet: { courbe: false },
        ajoutes: [{ id: "ajout:1", nom: "a", lat: 1, lon: 2 }, { id: "ajout:1", nom: "b", lat: 3, lon: 4 }, { id: "x", lat: 5, lon: 6 }],
        ordre: ["ajout:1", "ajout:1", "ajout:9", "@1.00,2.00"],
        lieux: { "ajout:9": { nom: "parti" }, "@1.00,2.00": { note: " " } },
      },
    },
    note: "les blancs, les doublons et ce qui nommait un ajout parti s'élaguent",
  },
  { entree: AVEC_CARTES, args: { at: 1, index: N1, reglages: {}, rapport: 2 }, note: "un autre rapport, de la place autour : même centre, même surface" },
  { entree: CARTE_SEULE(PAGE_D), args: { at: 0, index: 0, reglages: {}, rapport: 1.3 }, note: "pleine page de droite : elle rétrécit, le pli n'est pas franchi" },
  { entree: CARTE_SEULE(PAGE_G), args: { at: 0, index: 0, reglages: {}, rapport: 2.1 }, note: "pleine page de gauche, le rapport le plus large du moteur" },
  { entree: CARTE_SEULE(PAGE_D), args: { at: 0, index: 0, reglages: {}, rapport: 0.5 }, note: "pleine page, plus haute que large" },
  { entree: CARTE_SEULE({ x: 213, y: 0, w: 213, h: 216 }), args: { at: 0, index: 0, reglages: {}, rapport: 1.5 }, note: "à fond perdu : la place déjà prise reste permise" },
  { entree: CARTE_SEULE({ x: 230, y: 60, w: 100, h: 80, angle: 30 }), args: { at: 0, index: 0, reglages: {}, rapport: 2 }, note: "tournée : c'est l'emprise qui bute" },
  { entree: AVEC_CARTES, args: { at: 1, index: N1, reglages: {}, rapport: 1.6 }, note: "le rapport de la boîte : inchangé" },
  { entree: AVEC_CARTES, args: { at: 1, index: N1 + 1, reglages: { palette: "sepia", lieux: { "@1.00,2.00": {} } } }, note: "les réglages bruts du fichier : le lieu sans réglage s'élague quand même" },
  { entree: AVEC_CARTES, args: { at: 1, index: N1, reglages: { palette: "papier", noms: true } }, note: "rien que des défauts, sur une carte sans réglage : inchangé" },
  { entree: AVEC_CARTES, args: { at: 1, index: N1, reglages: {}, rapport: -1 }, erreur: "invalid_ratio" },
  { album: "objets", args: { at: 2, index: 0, reglages: {} }, erreur: "not_a_map" },
  { album: "objets", args: { at: 2, index: 9, reglages: {} }, erreur: "object_out_of_range" },
  { album: "objets", args: { at: 99, index: 0, reglages: {} }, erreur: "spread_out_of_range" },
]);

geste("set_objet_texte", "setObjetTexte", (a, p) => alb(a, setObjetTexte(a, p.at, p.index, p.texte)), [
  { album: "objets", args: { at: 2, index: 0, texte: "Nouakchott" } },
  { album: "objets", args: { at: 2, index: 0, texte: "" }, note: "vide est une valeur" },
  { album: "objets", args: { at: 2, index: 0, texte: "Atar" }, note: "le même texte : inchangé" },
  { album: "objets", args: { at: 2, index: 1, texte: "deux\nlignes" }, note: "un bloc tourné" },
  { album: "objets", args: { at: 4, index: 0, texte: "À cheval, é, 日本" } },
  { album: "objets", args: { at: 5, index: 0, texte: "" }, note: "planche figée" },
  { album: "objets", args: { at: 2, index: 2, texte: "x" }, erreur: "not_a_text_block", note: "un ornement" },
  { album: "objets", args: { at: 2, index: 3, texte: "x" }, erreur: "not_a_text_block", note: "un sticker" },
  { album: "objets", args: { at: 2, index: 6, texte: "x" }, erreur: "object_out_of_range" },
  { album: "objets", args: { at: 99, index: 0, texte: "x" }, erreur: "spread_out_of_range" },
]);

geste("remove_objet", "removeObjet", (a, p) => alb(a, removeObjet(a, p.at, p.index)), [
  { album: "objets", args: { at: 2, index: 0 }, note: "les suivants remontent d'un rang" },
  { album: "objets", args: { at: 2, index: 1 } },
  { album: "objets", args: { at: 2, index: 3 }, note: "le dernier" },
  { album: "objets", args: { at: 5, index: 0 }, note: "planche figée" },
  { entree: objetsSur(1, [bloc(1, 2, 3, 4, "seul")]), args: { at: 1, index: 0 }, note: "le dernier objet : la liste disparaît" },
  { album: "objets", args: { at: 2, index: 4 }, erreur: "object_out_of_range" },
  { album: "objets", args: { at: 1, index: 0 }, erreur: "object_out_of_range", note: "planche sans objet" },
  { album: "objets", args: { at: 99, index: 0 }, erreur: "spread_out_of_range" },
]);

// ---- les gardes de pose, la page collée, la géométrie de la scène ------------

const dePose = (nom: string): Cas[] =>
  ALBUMS[nom].spreads.flatMap((_, at) => [false, true].map((droite) => ({ album: nom, args: { at, droite } })));
geste(
  "gardes_de_pose",
  "gardesDePose",
  (a, p) => {
    const { page, photos } = gardesDePose(a, a.spreads[p.at], p.droite);
    return { v: { page, photos } };
  },
  [
    ...dePose("objets"),
    { entree: ENCADRE, args: { at: 4, droite: false }, note: "la photo rétrécie libère sa case" },
    ...[1, 2, 3, 7, 8].flatMap((at) =>
      [false, true].map((droite) => ({ album: "atelier", args: { at, droite } })),
    ),
    { album: "corse", args: { at: 1, droite: false } },
    { album: "mauritanie", args: { at: 7, droite: true } },
  ],
);

const profil = (ps: boolean) => (ps ? { pages_simples: true } : null);
geste(
  "page_de_pose",
  "pageDePose",
  (_a, p) => ({ v: pageDePose(p.planche, profil(p.pages_simples), p.droite ?? undefined) }),
  [0, 1].flatMap((planche) =>
    [false, true].flatMap((ps) =>
      [null, false, true].map((droite) => ({ args: { planche, pages_simples: ps, droite } })),
    ),
  ),
);

geste(
  "gauche_collee",
  "gaucheCollee",
  (a, p) => ({ v: gaucheCollee(p.planche, profil(p.pages_simples), p.x, g(a)) }),
  [0, 1].flatMap((planche) =>
    [false, true].flatMap((ps) =>
      [0, 100, 212.99, 213, 300].map((x) => ({ args: { planche, pages_simples: ps, x } })),
    ),
  ),
);

geste("cote_de", "coteDe", (a, p) => ({ v: coteDe(p.rect, g(a)) }), [
  { args: { rect: rectP(10, 10, 40, 20) } },
  { args: { rect: rectP(300, 10, 40, 20) } },
  { args: { rect: rectP(193, 10, 40, 20) }, note: "le centre exactement sur le pli" },
  { args: { rect: rectP(192.99, 10, 40, 20) } },
  { args: { rect: rectP(-10, 0, 5, 5) } },
]);

const COTES: Record<string, Cote> = { gauche: -1, droite: 1 };
const pli = (rect: Rect, angle: number, cote: string, note?: string): Cas => ({
  args: { rect, angle, cote },
  ...(note ? { note } : {}),
});
geste("retenir_au_pli", "retenirAuPli", (a, p) => ({ v: retenirAuPli(p.rect, p.angle, g(a), COTES[p.cote]) }), [
  pli(rectP(10, 10, 40, 20), 0, "gauche", "rien à ramener"),
  pli(rectP(180, 10, 60, 20), 0, "gauche", "à cheval, retenu à gauche"),
  pli(rectP(180, 10, 60, 20), 0, "droite", "à cheval, retenu à droite"),
  pli(rectP(300, 10, 40, 20), 0, "gauche", "tenu à gauche mais arrivé à droite : ramené"),
  pli(rectP(5, 10, 40, 20), 0, "droite", "tenu à droite mais arrivé à gauche : ramené"),
  pli(rectP(193, 10, 40, 20), 0, "gauche", "juste au bord"),
  pli(rectP(173, 10, 40, 20), 0, "gauche", "la coupe tangente au pli : rien"),
  pli(rectP(213, 10, 40, 20), 0, "droite", "tangente à droite : rien"),
  pli(rectP(170, 60, 40, 20), 45, "gauche", "tourné à 45° : les coins franchissent"),
  pli(rectP(100, 60, 80, 10), 30, "gauche", "tourné à 30°, dedans"),
  pli(rectP(150, 60, 80, 10), 30, "gauche"),
  pli(rectP(190, 80, 60, 20), 45, "droite"),
  pli(rectP(190, 80, 60, 20), 90, "droite"),
  pli(rectP(190, 80, 60, 20), -90, "gauche"),
  pli(rectP(200, 80, 60, 20), 17.5, "droite"),
  pli(rectP(200, 80, 60, 20), 180, "gauche"),
  pli(rectP(200, 80, 60, 20), 33, "droite"),
]);

geste("hors_marge", "horsMarge", (a, p) => ({ v: horsMarge(p.rect, p.angle, g(a)) }), [
  { args: { rect: rectP(20, 20, 40, 20), angle: 0 }, note: "dedans" },
  { args: { rect: rectP(5, 20, 40, 20), angle: 0 }, note: "dans la bande de la marge" },
  { args: { rect: rectP(10.5, 20, 40, 20), angle: 0 }, note: "juste à la limite de la zone sûre" },
  { args: { rect: rectP(10, 20, 40, 20), angle: 0 }, note: "pile sur la limite" },
  { args: { rect: rectP(-5, 20, 40, 20), angle: 0 }, note: "dans le fond perdu" },
  { args: { rect: rectP(20, 190, 40, 30), angle: 0 }, note: "haut" },
  { args: { rect: rectP(20, 20, 80, 10), angle: 25 }, note: "tourné" },
  { args: { rect: rectP(14, 100, 80, 10), angle: 25 }, note: "tourné, un coin hors zone" },
  { args: { rect: rectP(100, 100, 80, 10), angle: 90 } },
]);

const pose = (rect: Rect, angle: number): PoseObjet => ({ rect, angle });
const taille = (p: PoseObjet, coin: number, dx: number, dy: number, rapport?: number, note?: string): Cas => ({
  args: { pose: p, coin, dx, dy, ...(rapport === undefined ? {} : { rapport }) },
  ...(note ? { note } : {}),
});
const R40 = pose(rectP(40, 60, 80, 30), 0);
geste(
  "tailler",
  "tailler",
  (_a, p) => ({ v: tailler(p.pose, p.coin, p.dx, p.dy, p.rapport) }),
  [
    taille(R40, 2, 10, 6, undefined, "la poignée en bas à droite, repère écran"),
    taille(R40, 0, -10, -6, undefined, "en haut à gauche"),
    taille(R40, 1, 7, -3),
    taille(R40, 3, -4, 9),
    taille(R40, 2, -200, -200, undefined, "écrasée : la butée de 4 mm"),
    taille(R40, 2, -78, 0, undefined, "tout juste à la butée en largeur"),
    taille(R40, 2, 0, 0, undefined, "rien ne bouge"),
    taille(pose(rectP(40, 60, 80, 30), 33), 2, 5, 5),
    taille(pose(rectP(40, 60, 80, 30), 33), 0, -12, 7),
    taille(pose(rectP(40, 60, 80, 30), 90), 2, 20, 0),
    taille(pose(rectP(40, 60, 80, 30), -45), 3, 8, -11),
    taille(pose(rectP(40, 60, 80, 30), 180), 1, 8, -11),
    taille(pose(rectP(40, 60, 80, 30), 17.5), 1, -30, 14),
    taille(pose(rectP(40, 60, 12, 17), 0), 2, 12, 12, 12 / 17, "à rapport imposé"),
    taille(pose(rectP(40, 60, 12, 17), 0), 2, 30, 0, 12 / 17),
    taille(pose(rectP(40, 60, 12, 17), 0), 2, 0, 30, 12 / 17),
    taille(pose(rectP(40, 60, 12, 17), 0), 2, -200, -200, 12 / 17, "écrasée à rapport imposé"),
    taille(pose(rectP(0, 0, 60, 3), 0), 2, 4, 1, 20, "un filet à 20:1"),
    taille(pose(rectP(0, 0, 60, 3), 0), 0, -200, -200, 20, "un filet écrasé : la butée porte sur le grand côté"),
    taille(pose(rectP(40, 60, 12, 17), 37), 1, 9, -11, 12 / 17),
    taille(pose(rectP(40, 60, 12, 17), -120), 3, -9, 11, 12 / 17),
  ],
);

// ---- la fabrique des fichiers ----------------------------------------------

type Vecteur = {
  id: string;
  album?: string;
  entree?: Album;
  args?: Args;
  note?: string;
  inchange?: true;
  erreur?: string;
  sortie?: unknown;
};

function vecteursDe(g: Geste): Vecteur[] {
  return g.cas.map((c, i): Vecteur => {
    const entree = c.entree ? canon(c.entree) : c.album ? ALBUMS[c.album] : undefined;
    // Un geste sans album (`grow_template`, les légendes) ne lit pas celui qu'on
    // lui passe, et le vecteur n'en nomme aucun.
    const lu = entree ?? A;
    const avant = JSON.stringify(lu);
    const res = g.run(lu, c.args ?? {});
    // Un geste ne touche jamais son entrée : la pile d'annulation en garde
    // des références.
    expect(JSON.stringify(lu), `${g.nom}-${i + 1} a modifié son entrée`).toBe(avant);
    const v: Vecteur = { id: `${g.nom}-${i + 1}` };
    if (c.album) v.album = c.album;
    else if (entree) v.entree = entree;
    if (c.args) v.args = c.args;
    if (c.note) v.note = c.note;
    if (c.erreur) {
      expect(res.refus, `${v.id} : le TypeScript devrait refuser`).toBe(true);
      v.erreur = c.erreur;
    } else if (res.refus) {
      v.inchange = true;
    } else {
      expect(res.v, `${v.id} : une sortie`).not.toBeUndefined();
      v.sortie = res.v;
    }
    return v;
  });
}

/** Un fichier : une ligne par vecteur, pour que le diff se lise. */
function fichierDe(g: Geste): string {
  const lignes = vecteursDe(g).map((v) => "  " + JSON.stringify(v));
  return `{"geste":${JSON.stringify(g.nom)},"ts":${JSON.stringify(g.ts)},"vecteurs":[\n${lignes.join(",\n")}\n]}\n`;
}

describe("les vecteurs de parité des gestes d'édition", () => {
  const attendus = new Map(GESTES.map((g) => [`${g.nom}.json`, fichierDe(g)]));

  it("nomme chaque geste une seule fois", () => {
    expect(attendus.size).toBe(GESTES.length);
  });

  if (ECRIRE) {
    it("écrit les vecteurs", () => {
      mkdirSync(DOSSIER, { recursive: true });
      for (const f of readdirSync(DOSSIER).filter((n) => n.endsWith(".json"))) {
        if (!attendus.has(f)) throw new Error(`vecteur orphelin : ${f}`);
      }
      for (const [nom, texte] of attendus) writeFileSync(DOSSIER + nom, texte);
    });
    return;
  }

  for (const [nom, texte] of attendus) {
    it(`${nom} : les vecteurs committés sont ce que produit edits.ts`, () => {
      let committe: string;
      try {
        // Une extraction Windows peut rendre des CRLF : seul le contenu compte.
        committe = readFileSync(DOSSIER + nom, "utf8").replace(/\r\n/g, "\n");
      } catch {
        throw new Error(`${nom} manque : \`npm run parite\` l'écrit`);
      }
      expect(committe, "`npm run parite` réécrit les vecteurs").toBe(texte);
    });
  }

  it("n'a aucun vecteur orphelin", () => {
    const sur_disque = readdirSync(DOSSIER).filter((n) => n.endsWith(".json"));
    expect(sur_disque.sort()).toEqual([...attendus.keys()].sort());
  });
});
