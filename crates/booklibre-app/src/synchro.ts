// La synchro, côté fenêtre (S-s6) : les appels à la coquille, ce qu'ils
// rendent, et le passage en cours. Aucun appel réseau ne part d'ici : la
// coquille parle au serveur, la CSP ne connaît pas son adresse (Y53).
//
// Le passage vit hors du panneau : le fermer, ou changer d'onglet sur
// l'iPhone, n'arrête rien et ne perd pas ce qu'il y avait à dire.

import { useSyncExternalStore } from "react";
import { inTauri } from "./bridge";
import { langue, t, type Cle } from "./i18n";

export type Refus = { code: string; n?: number; texte?: string };

export type AlbumIci = {
  /** Le nom de son dossier. */
  id: string;
  album_id: string;
  titre: string;
  actif: boolean;
  derniere: string | null;
};

export type EtatSynchro = {
  email: string | null;
  accord: boolean;
  albums: AlbumIci[];
  wifi_seulement: boolean;
  /** Le serveur d'essai, qui peut être vidé. */
  essai: boolean;
};

export type AlbumDistant = {
  album_id: string;
  titre: string;
  appareil: string | null;
  date: string | null;
};

export type CompteSynchro = {
  pris: number;
  limite: number;
  appareils: { nom: string; plateforme: string; dernier: string; courant: boolean }[];
  ailleurs: AlbumDistant[];
  /** Les albums que le serveur garde, par `album_id`. */
  gardes: string[];
  derniere: string | null;
  efface_le: string | null;
};

export type Cote = {
  appareil: string | null;
  date: string | null;
  titre: string;
  pages: number;
  photos: number;
};

export type Passage = {
  id: string;
  album_id: string;
  dir: string;
  titre: string;
  etat: "a_jour" | "envoye" | "recu" | "deux_versions" | "retire" | "absent" | "refus";
  refus?: Refus;
  versions?: { ici: Cote; serveur: Cote; differentes: number };
  photos: number;
  renommees: number;
  polices: string[];
  gardee: boolean | null;
};

/** Les photos que l'album ne reconnaît pas : nom → empreinte montrée. */
export type PhotosAVoir = { dossier: string; photos: Record<string, string> };

export type Bilan = { passages: Passage[]; arret: Refus | null };
export type Avance = { titre: string; envoi: boolean; photos: number; sur: number };

async function appel<T>(commande: string, args?: Record<string, unknown>): Promise<T> {
  if (!inTauri) throw { code: "absente" } satisfies Refus;
  const { invoke } = await import("@tauri-apps/api/core");
  return invoke<T>(commande, args);
}

export const synchro = {
  offerte: () => (inTauri ? appel<boolean>("synchro_offerte") : Promise.resolve(false)),
  etat: () => appel<EtatSynchro>("synchro_etat"),
  code: (email: string) => appel<string>("synchro_code", { email, langue: langue() }),
  connecter: (email: string, defi: string, code: string) =>
    appel<void>("synchro_connecter", { email, defi, code, langue: langue() }),
  compte: () => appel<CompteSynchro>("synchro_compte"),
  accorder: () => appel<void>("synchro_accorder"),
  activer: (id: string, actif: boolean) => appel<void>("synchro_activer", { id, actif }),
  wifi: (seulement: boolean) => appel<void>("synchro_wifi", { seulement }),
  lancer: () => appel<Bilan>("synchro_lancer"),
  choisir: (id: string, ici: boolean) => appel<Passage>("synchro_choisir", { id, ici }),
  photos: (id: string) => appel<PhotosAVoir>("synchro_photos", { id }),
  photoVue: (id: string, src: string) => appel<ArrayBuffer>("synchro_photo_vue", { id, src }),
  confirmer: (id: string, vues: Record<string, string>) => appel<void>("synchro_confirmer", { id, vues }),
  renvoyer: (id: string) => appel<Passage>("synchro_renvoyer", { id }),
  recevoir: (albumId: string) => appel<Passage>("synchro_recevoir", { albumId }),
  retirer: (albumId: string | null) => appel<number>("synchro_retirer", { albumId }),
  arreter: () => appel<void>("synchro_arreter"),
  deconnecter: (partout: boolean) => appel<boolean>("synchro_deconnecter", { partout }),
  suppressionCode: () => appel<string>("synchro_suppression_code", { langue: langue() }),
  supprimerCompte: (defi: string, code: string) =>
    appel<void>("synchro_supprimer_compte", { defi, code }),
  page: () => appel<void>("synchro_page", { langue: langue() }),
};

/** Ce qu'une commande a levé : un code, ou un message brut de Tauri. */
export function enRefus(e: unknown): Refus {
  if (e && typeof e === "object" && typeof (e as Refus).code === "string") return e as Refus;
  return { code: "local", texte: String(e) };
}

const CODES = [
  "absente",
  "accord",
  "hors_ligne",
  "deconnecte",
  "suspendu",
  "code_invalide",
  "conditions",
  "trop_de_demandes",
  "indisponible",
  "espace_plein",
  "trop_d_albums",
  "trop_recent",
  "photos_introuvables",
  "photos_refusees",
  "texte_refuse",
  "ouvert",
  "change_pendant",
  "interrompu",
  "trousseau",
  "local",
  "a_revoir",
  "deja_en_cours",
  "compte_change",
  "photos_non_reconnues",
  "album_ancien",
  "disque_plein",
  "pas_en_wifi",
  "inattendu",
] as const;

/** « 1 283 » en français, « 1,283 » en anglais. */
export const nombre = (n: number) => n.toLocaleString(langue() === "fr" ? "fr-FR" : "en-GB");

/** Ce que l'écran de connexion dit du dernier passage : l'appareil déconnecté
 *  depuis un autre, au milieu d'un passage. Un autre refus, plus ancien,
 *  n'explique pas cet écran : il se tait. */
export const refusSansCompte = (r: Refus | null | undefined): Refus | null => (r?.code === "deconnecte" ? r : null);

/** La phrase d'un refus. Un code inconnu dit au moins que rien n'a changé. */
export function phraseDuRefus(r: Refus): string {
  const code = (CODES as readonly string[]).includes(r.code) ? r.code : "inattendu";
  const un = (code === "photos_introuvables" || code === "photos_refusees") && r.n === 1;
  return t(`synchro.refus.${code}${un ? ".un" : ""}` as Cle, {
    n: nombre(r.n ?? 0),
    texte: r.texte ?? "",
  });
}

/** « 24 décembre à 17:29 », dans la langue de l'app ; vide si la date n'en est
 *  pas une. */
export function quand(date: string | null | undefined, heure = true): string {
  const d = date ? new Date(date) : null;
  if (!d || Number.isNaN(d.getTime())) return "";
  return d.toLocaleString(langue() === "fr" ? "fr-FR" : "en-GB", {
    day: "numeric",
    month: "long",
    ...(d.getFullYear() === new Date().getFullYear() ? {} : { year: "numeric" }),
    ...(heure ? { hour: "2-digit", minute: "2-digit" } : {}),
  });
}

/** Une taille en décimal, comme le serveur la compte : « 1,2 Go » sur « 5 Go ». */
export function place(octets: number): string {
  const [n, unite] =
    octets >= 1e9 ? [octets / 1e9, langue() === "fr" ? "Go" : "GB"] : [octets / 1e6, langue() === "fr" ? "Mo" : "MB"];
  const valeur = n.toLocaleString(langue() === "fr" ? "fr-FR" : "en-GB", { maximumFractionDigits: n < 10 ? 1 : 0 });
  return `${valeur}\u00a0${unite}`;
}

/** Ce que l'écran garde des six chiffres : un code collé avec des espaces
 *  passe, une lettre non. */
export const chiffres = (s: string) => s.replace(/\D/g, "").slice(0, 6);

// ---- le passage en cours -----------------------------------------------------------

export type Suite = {
  actif: boolean;
  avance: Avance | null;
  /** Le dernier résultat de chaque album, par `album_id`. */
  passages: Record<string, Passage>;
  refus: Refus | null;
  /** Monte à chaque fin : les listes se relisent. */
  tour: number;
};

const NEUVE: Suite = { actif: false, avance: null, passages: {}, refus: null, tour: 0 };
let suite: Suite = NEUVE;
const oreilles = new Set<() => void>();

function poser(p: Partial<Suite>) {
  suite = { ...suite, ...p };
  oreilles.forEach((f) => f());
}

export function useSuite(): Suite {
  return useSyncExternalStore(
    (f) => {
      oreilles.add(f);
      return () => oreilles.delete(f);
    },
    () => suite,
    () => suite,
  );
}

/** Oublie les résultats : un autre compte n'a pas à les voir. */
export function oublierLaSuite() {
  poser({ passages: {}, refus: null, avance: null, tour: suite.tour + 1 });
}

/** Oublie le résultat d'un seul album : effacé du serveur, il n'est plus « À jour ». */
export function oublierLePassage(album: string) {
  poser({ passages: Object.fromEntries(Object.entries(suite.passages).filter(([id]) => id !== album)) });
}

/** Mène un transfert et retient ce qu'il rend. Un seul à la fois. */
export async function mener(geste: () => Promise<Passage[] | Bilan>): Promise<void> {
  if (suite.actif) return;
  poser({ actif: true, avance: null, refus: null });
  let fin: (() => void) | undefined;
  try {
    if (inTauri) {
      const { listen } = await import("@tauri-apps/api/event");
      fin = await listen<Avance>("synchro:progres", (e) => poser({ avance: e.payload }));
    }
    const r = await geste();
    const liste = Array.isArray(r) ? r : r.passages;
    poser({
      passages: { ...suite.passages, ...Object.fromEntries(liste.map((p) => [p.album_id, p])) },
      refus: Array.isArray(r) ? null : r.arret,
    });
  } catch (e) {
    poser({ refus: enRefus(e) });
  } finally {
    fin?.();
    poser({ actif: false, avance: null, tour: suite.tour + 1 });
  }
}
