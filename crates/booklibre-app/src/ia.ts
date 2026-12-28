// L'onglet IA, ce qui n'est pas de la vue : le texte à copier pour brancher
// une IA sur le serveur MCP embarqué, le chemin de ce serveur, l'invite
// d'exemple, et l'écoute des gestes que l'IA fait passer par l'app.
//
// Deux contrats viennent d'ailleurs et ne se changent pas ici : la commande
// Tauri `mcp_chemin_serveur` ({ commande, args } : l'exécutable de l'app
// installée et `--mcp`, ou rien) et
// l'événement `mcp-geste` ({ outil, libelle }) que l'app émet à chaque geste
// appliqué pour l'IA. L'un comme l'autre peut manquer à une version : l'onglet
// le dit, il ne plante pas.

import { invoke } from "@tauri-apps/api/core";
import { useSyncExternalStore } from "react";
import { inTauri } from "./bridge";
import { langue, t } from "./i18n";
import type { ClientIa, Plateforme } from "./ia-clients";

/** L'onglet IA existe partout sauf dans la démo en ligne (pas de serveur).
 *  La version App Store l'offre aussi (I-s4) : l'app y sert le MCP sous son
 *  propre bac à sable. */
export function iaOfferte(): boolean {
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

/** Ce que rend `mcp_chemin_serveur` : l'exécutable à lancer et ses
 *  arguments (l'app elle-même, avec `--mcp`). */
export type Serveur = { commande: string; args: string[] };

/** La réponse lue sans confiance : sans commande, le serveur est
 *  introuvable ; des arguments mal formés se perdent, la commande reste. */
export function lireServeur(r: unknown): Serveur | null {
  if (typeof r !== "object" || r === null) return null;
  const o = r as Record<string, unknown>;
  if (typeof o.commande !== "string" || o.commande.trim() === "") return null;
  const args = Array.isArray(o.args) ? o.args.filter((a): a is string => typeof a === "string") : [];
  return { commande: o.commande, args };
}

/** TOML : une chaîne littérale quand elle le peut (les barres de Windows y
 *  restent telles quelles), sinon une chaîne échappée. */
function chaineToml(v: string): string {
  if (!/['\n\r]/.test(v)) return `'${v}'`;
  return JSON.stringify(v);
}

const chaineYaml = (v: string) => `'${v.replace(/'/g, "''")}'`;

/** Le texte que le bouton Copier met dans le presse-papiers. */
export function configDe(c: ClientIa, s: Serveur, p: Plateforme): string {
  const f = c.forme;
  switch (f.genre) {
    case "commande":
      return f.modele
        // Remplacements par fonction : un `$&` du chemin reste un `$&`.
        .replace("{commande}", () => citer(s.commande, p))
        .replace("{args}", () => s.args.map((a) => citer(a, p)).join(" "))
        .replace(/ -- $/, "")
        .trimEnd();
    case "json-mcpServers": {
      const serveur = f.avecType
        ? { type: "stdio", command: s.commande, args: s.args }
        : { command: s.commande, args: s.args };
      return JSON.stringify({ mcpServers: { booklibre: serveur } }, null, 2);
    }
    case "json-context_servers":
      return JSON.stringify(
        { context_servers: { booklibre: { command: s.commande, args: s.args, env: {} } } },
        null,
        2,
      );
    case "toml-codex":
      return [
        "[mcp_servers.booklibre]",
        `command = ${chaineToml(s.commande)}`,
        `args = [${s.args.map((a) => JSON.stringify(a)).join(", ")}]`,
        "tool_timeout_sec = 300",
      ].join("\n");
    case "yaml-goose":
      return [
        "extensions:",
        "  booklibre:",
        "    type: stdio",
        "    name: booklibre",
        "    enabled: true",
        `    cmd: ${chaineYaml(s.commande)}`,
        `    args: [${s.args.map(chaineYaml).join(", ")}]`,
        "    envs: {}",
        "    timeout: 300",
      ].join("\n");
  }
}

export function nomDe(c: ClientIa): string {
  return typeof c.nom === "string" ? c.nom : c.nom[langue()];
}

export function fichierDe(c: ClientIa, p: Plateforme): string | null {
  return c.fichier?.[p] ?? null;
}

export function ouColler(c: ClientIa, p: Plateforme): string {
  return c.ou[langue()].replace("{fichier}", () => fichierDe(c, p) ?? "");
}

/** Le texte à coller dans l'IA pour qu'elle se branche elle-même. Il porte la
 *  configuration exacte de cette IA, et ce qu'une IA ferait mal sans qu'on le
 *  dise : écraser les serveurs déjà là, buter sur une entrée existante,
 *  télécharger un paquet, se croire branchée sans avoir essayé. Une IA sans
 *  accès à l'ordinateur y trouve de quoi guider la personne. */
export function texteInstallation(c: ClientIa, s: Serveur, p: Plateforme): string {
  const fichier = fichierDe(c, p);
  const geste =
    c.forme.genre === "commande"
      ? t("ia.texte.commande")
      : fichier
        ? t("ia.texte.fichier", { fichier })
        : t("ia.texte.reglage");
  const regles = [
    t(c.forme.genre === "commande" ? "ia.texte.deja.commande" : "ia.texte.deja.fichier"),
    t("ia.texte.rien"),
    t("ia.texte.guide", { ou: ouColler(c, p) }),
    t("ia.texte.verifier"),
  ];
  return [
    c.id === "autre" ? t("ia.texte.debut.autre") : t("ia.texte.debut", { nom: nomDe(c) }),
    "",
    geste,
    "",
    configDe(c, s, p),
    "",
    ...regles.map((r) => `- ${r}`),
  ].join("\n");
}

export function inviteExemple(titre: string): string {
  return t("ia.invite.texte", { titre });
}

/** Le serveur embarqué. `null` dit « introuvable » : la commande n'existe pas
 *  dans cette version, ou ne rend rien. Au harnais navigateur, un exemple,
 *  pour voir la vue remplie. */
export async function serveurMcp(): Promise<Serveur | null> {
  if (!inTauri) return SERVEUR_DU_HARNAIS;
  try {
    return lireServeur(await invoke<unknown>("mcp_chemin_serveur"));
  } catch {
    return null;
  }
}

const SERVEUR_DU_HARNAIS: Serveur = {
  commande: "/Applications/Booklibre.app/Contents/MacOS/Booklibre",
  args: ["--mcp"],
};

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
