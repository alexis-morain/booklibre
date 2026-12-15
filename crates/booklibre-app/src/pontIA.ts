// Le pont vers l'IA (D6, I-s2) : ce que l'app fait d'une demande du serveur
// MCP quand elle tient l'album ouvert. Pur : une demande, l'histoire de
// l'éditeur, et ce qui en sort (la nouvelle histoire, la réponse). La coquille
// Tauri porte le canal (`src-tauri/src/pont.rs`), `usePontIA.ts` le branche
// sur l'éditeur.
//
// Le geste lui-même est calculé par le serveur, avec le noyau Rust que la
// parité tient égal à `edits.ts` : l'app reçoit l'album d'après et l'adopte
// comme un pas de son historique, étiqueté. Elle le refuse (`conflit`) si
// l'album a bougé depuis que le serveur l'a lu : la personne a retouché
// entre-temps, et le serveur recommence sur l'album d'après sa retouche. La
// révision d'un album est l'identité de l'objet : un ⌘Z qui ramène l'album lu
// le ramène sous la même révision.
//
// Le protocole est dans `pont.fixture.json`, que `pontIA.test.ts` rejoue et
// que la fausse app du serveur (`booklibre-mcp/tests/pont.rs`) parle.

import type { Album } from "./album";

export type Histoire = { album: Album; past: Album[]; future: Album[] };

export type Libelle = { fr: string; en: string };

/** Ce qu'un pas de l'IA laisse dans l'historique. */
export type Etiquette = { outil: string; resume: string; libelle: Libelle };

export type Demande = { type?: unknown; [cle: string]: unknown };
export type Reponse = { ok: boolean; [cle: string]: unknown };

const etiquettes = new WeakMap<object, Etiquette>();
const revisions = new WeakMap<object, number>();
let prochaine = 1;

/** La révision d'un album : un numéro par objet, donné à la première lecture. */
export function revisionDe(a: Album): number {
  let r = revisions.get(a);
  if (r === undefined) {
    r = prochaine++;
    revisions.set(a, r);
  }
  return r;
}

/** L'étiquette du pas de l'IA qui a fait cet album ; rien pour la main. */
export function etiquetteDe(a: Album): Etiquette | undefined {
  return etiquettes.get(a);
}

/** Un album recréé hors de l'historique (le lien d'aperçu posé partout) garde
 *  l'étiquette du pas de l'IA qui l'avait fait. */
export function garderEtiquette(de: Album, vers: Album): Album {
  const e = etiquettes.get(de);
  if (e && vers !== de) etiquettes.set(vers, e);
  return vers;
}

/** Ce que l'événement `mcp-geste` porte (l'onglet IA le lit, `ia.ts::lireGeste`) :
 *  l'outil (`undo`, `redo` pour un pas défait ou refait) et le libellé dans la
 *  langue de l'interface. */
export function chargeDuGeste(
  change: NonNullable<Traite["change"]>,
  langue: "fr" | "en",
): { outil: string; libelle: string } {
  const { etiquette, sens } = change;
  const outil = sens === "poser" ? etiquette.outil : sens === "annuler" ? "undo" : "redo";
  return { outil, libelle: etiquette.libelle[langue] };
}

/** Pour les tests : les révisions repartent de 1. */
export function oublierRevisions(): void {
  prochaine = 1;
}

/** Ce qu'une demande produit. `change` : l'album à l'écran n'est plus le même
 *  (à écrire, et à dire). */
export type Traite = {
  h: Histoire | null;
  reponse: Reponse;
  change?: { album: Album; etiquette: Etiquette; sens: "poser" | "annuler" | "refaire" };
};

const estTexte = (v: unknown): v is string => typeof v === "string";

function etiquetteValide(d: Demande): Etiquette | null {
  const l = d.libelle as Record<string, unknown> | undefined;
  if (!estTexte(d.outil) || !estTexte(d.resume) || !l || !estTexte(l.fr) || !estTexte(l.en)) {
    return null;
  }
  return { outil: d.outil, resume: d.resume, libelle: { fr: l.fr, en: l.en } };
}

function etape(a: Album): Record<string, unknown> {
  const e = etiquetteDe(a);
  return e ? { ia: true, outil: e.outil, resume: e.resume } : { ia: false, outil: null, resume: null };
}

/** Une demande sur l'histoire de l'éditeur. `cap` : combien de pas l'historique garde. */
export function traiter(h: Histoire | null, d: Demande, cap: number): Traite {
  if (!h) return { h, reponse: { ok: false, code: "no_album" } };
  switch (d.type) {
    case "lire":
      return { h, reponse: { ok: true, revision: revisionDe(h.album), album: h.album } };
    case "poser": {
      const etiquette = etiquetteValide(d);
      const album = d.album;
      if (!etiquette || typeof d.revision !== "number" || !album || typeof album !== "object") {
        return { h, reponse: { ok: false, code: "bad_request" } };
      }
      if (revisionDe(h.album) !== d.revision) return { h, reponse: { ok: true, etat: "conflit" } };
      const pose = album as Album;
      etiquettes.set(pose, etiquette);
      return {
        h: { album: pose, past: [...h.past.slice(-(cap - 1)), h.album], future: [] },
        reponse: { ok: true, etat: "applique", revision: revisionDe(pose) },
        change: { album: pose, etiquette, sens: "poser" },
      };
    }
    case "annuler": {
      if (h.past.length === 0) return { h, reponse: { ok: false, code: "nothing_to_undo" } };
      const e = etiquetteDe(h.album);
      if (!e) return { h, reponse: { ok: false, code: "last_change_by_hand" } };
      const vise = etape(h.album);
      const n: Histoire = {
        album: h.past[h.past.length - 1],
        past: h.past.slice(0, -1),
        future: [h.album, ...h.future],
      };
      return {
        h: n,
        reponse: { ok: true, etape: vise, peut_annuler: n.past.length, peut_refaire: n.future.length },
        change: { album: n.album, etiquette: e, sens: "annuler" },
      };
    }
    case "refaire": {
      if (h.future.length === 0) return { h, reponse: { ok: false, code: "nothing_to_redo" } };
      const e = etiquetteDe(h.future[0]);
      if (!e) return { h, reponse: { ok: false, code: "next_redo_by_hand" } };
      const vise = etape(h.future[0]);
      const n: Histoire = {
        album: h.future[0],
        past: [...h.past.slice(-(cap - 1)), h.album],
        future: h.future.slice(1),
      };
      return {
        h: n,
        reponse: { ok: true, etape: vise, peut_annuler: n.past.length, peut_refaire: n.future.length },
        change: { album: n.album, etiquette: e, sens: "refaire" },
      };
    }
    case "historique": {
      // Le pas i mène de past[i] à l'état d'après : past[i + 1], ou l'album.
      const faits = h.past.map((_, i) => (i + 1 < h.past.length ? h.past[i + 1] : h.album));
      const etapes = [
        ...faits.map((a) => ({ ...etape(a), etat: "applique" })),
        ...h.future.map((a) => ({ ...etape(a), etat: "annule" })),
      ];
      return { h, reponse: { ok: true, etapes, garde: cap } };
    }
    case "enregistrer":
      // L'écriture elle-même est celle de l'éditeur : `usePontIA` la fait.
      return { h, reponse: { ok: true } };
    default:
      return { h, reponse: { ok: false, code: "unknown_request" } };
  }
}
