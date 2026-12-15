// L'onglet IA, ce qui n'est pas de la vue : le texte à copier pour brancher
// une IA sur le serveur MCP embarqué, le chemin de ce serveur, l'invite
// d'exemple, et l'écoute des gestes que l'IA fait passer par l'app.
//
// Deux contrats viennent d'ailleurs et ne se changent pas ici : la commande
// Tauri `mcp_chemin_serveur` (chemin absolu du binaire installé, ou rien) et
// l'événement `mcp-geste` ({ outil, libelle }) que l'app émet à chaque geste
// appliqué pour l'IA. L'un comme l'autre peut manquer à une version : l'onglet
// le dit, il ne plante pas.

import { useSyncExternalStore } from "react";
import { inTauri } from "./bridge";
import { langue, t } from "./i18n";
import type { ClientIa, Plateforme } from "./ia-clients";
import { saveurMas } from "./saveur";

/** L'onglet IA n'existe ni dans la version App Store (le serveur n'y est pas
 *  embarqué, I-s4 tranchera), ni dans la démo en ligne (pas de serveur). */
export function iaOfferte(): boolean {
  if (saveurMas()) return false;
  if (import.meta.env.VITE_DEMO === "1") return false;
  return true;
}

export function plateformeDe(agent: string): Plateforme {
  return /Windows/i.test(agent) ? "windows" : "mac";
}

export function plateforme(): Plateforme {
  return plateformeDe(typeof navigator === "undefined" ? "" : navigator.userAgent);
}

/** Un chemin prêt à coller dans un terminal : nu s'il n'a rien à citer,
 *  entre apostrophes sur Mac (rien ne s'y interprète), entre guillemets sous
 *  Windows (un chemin Windows ne contient pas de guillemet). */
export function citer(chemin: string, p: Plateforme): string {
  if (/^[A-Za-z0-9_./:\\-]+$/.test(chemin)) return chemin;
  if (p === "windows") return `"${chemin}"`;
  return `'${chemin.replace(/'/g, "'\\''")}'`;
}

/** Le texte que le bouton Copier met dans le presse-papiers. */
export function configDe(c: ClientIa, chemin: string, p: Plateforme): string {
  const f = c.forme;
  if (f.genre === "commande") return f.modele.replace("{chemin}", citer(chemin, p));
  const serveur = f.avecType ? { type: "stdio", command: chemin } : { command: chemin };
  return JSON.stringify({ [f.cle]: { booklibre: serveur } }, null, 2);
}

export function fichierDe(c: ClientIa, p: Plateforme): string | null {
  return c.fichier?.[p] ?? null;
}

export function ouColler(c: ClientIa, p: Plateforme): string {
  return c.ou[langue()].replace("{fichier}", fichierDe(c, p) ?? "");
}

export function inviteExemple(titre: string): string {
  return t("ia.invite.texte", { titre });
}

/** Le chemin du serveur embarqué. `null` dit « introuvable » : la commande
 *  n'existe pas dans cette version, ou le binaire manque. Au harnais
 *  navigateur, un chemin d'exemple, pour voir la vue remplie. */
export async function cheminServeur(): Promise<string | null> {
  if (!inTauri) return CHEMIN_DU_HARNAIS;
  try {
    const { invoke } = await import("@tauri-apps/api/core");
    const r = await invoke<unknown>("mcp_chemin_serveur");
    return typeof r === "string" && r.trim() !== "" ? r : null;
  } catch {
    return null;
  }
}

const CHEMIN_DU_HARNAIS = "/Applications/Booklibre.app/Contents/MacOS/booklibre-mcp";

// ---- les gestes de l'IA ----------------------------------------------------

export type GesteIa = { outil: string; libelle: string };

/** Un événement se lit sans confiance : un champ absent reste vide, jamais
 *  inventé. Même mal formé, il dit que l'IA est passée. */
export function lireGeste(charge: unknown): GesteIa {
  const o = typeof charge === "object" && charge !== null ? (charge as Record<string, unknown>) : {};
  return {
    outil: typeof o.outil === "string" ? o.outil : "",
    libelle: typeof o.libelle === "string" ? o.libelle : "",
  };
}

let dernier: GesteIa | null = null;
const abonnes = new Set<() => void>();

export function gesteRecu(g: GesteIa) {
  dernier = g;
  abonnes.forEach((f) => f());
}

export function gesteIa(): GesteIa | null {
  return dernier;
}

/** Aux tests : repartir sans geste. */
export function oublierGestes() {
  dernier = null;
  abonnes.forEach((f) => f());
}

export function useGesteIa(): GesteIa | null {
  return useSyncExternalStore(
    (f) => {
      abonnes.add(f);
      return () => abonnes.delete(f);
    },
    () => dernier,
    () => dernier,
  );
}

let ecoute = false;

/** Écoute `mcp-geste` pour toute la séance, une fois. Appelée au montage
 *  d'App, pour qu'un geste fait avant d'ouvrir l'onglet compte aussi. Rien
 *  hors de Tauri ; une écoute refusée se tait, l'onglet dit seulement
 *  qu'aucun geste n'est encore passé. */
export function demarrerEcouteIa() {
  if (ecoute || !inTauri || !iaOfferte()) return;
  ecoute = true;
  void import("@tauri-apps/api/event")
    .then(({ listen }) => listen<unknown>("mcp-geste", (e) => gesteRecu(lireGeste(e.payload))))
    .catch(() => {
      ecoute = false;
    });
}
