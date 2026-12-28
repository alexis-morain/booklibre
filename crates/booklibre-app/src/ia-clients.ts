// Les IA que l'onglet IA sait brancher, et rien d'autre. C'est la seule liste :
// pour en ajouter une, ou corriger un fichier qui a changé de place, on touche
// ce fichier, sans une ligne de vue ni de traduction ailleurs.
//
// Source : plans/2026-12-15-liste-ia-mcp.md (I-s0, docs officielles lues le
// 15/12/2026). Chaque entrée dit comment l'IA déclare un serveur MCP local
// (stdio) : une ligne à lancer, ou un bloc à coller. La commande et ses
// arguments viennent de `mcp_chemin_serveur` ; l'échappement se fait dans
// `ia.ts::configDe`, jamais ici.
//
// `aVerifier: true` : la note d'I-s0 dit « à vérifier sur une vraie machine »
// (chemin ou détail déduit, pas lu dans la doc de l'éditeur). L'onglet le
// signale d'une ligne discrète dans le bloc.

import claude from "./logos-ia/claude.svg";
import claudeCode from "./logos-ia/claude-code.svg";
import openai from "./logos-ia/openai.svg";
import codex from "./logos-ia/codex.svg";
import cursor from "./logos-ia/cursor.svg";
import githubCopilot from "./logos-ia/github-copilot.svg";
import lmStudio from "./logos-ia/lm-studio.svg";
import geminiCli from "./logos-ia/gemini-cli.svg";
import windsurf from "./logos-ia/windsurf.svg";
import zed from "./logos-ia/zed.svg";
import goose from "./logos-ia/goose.svg";
import autre from "./logos-ia/autre.svg";

export type Plateforme = "mac" | "windows";

/** Un texte dans les deux langues de l'interface. */
export type Texte2 = { fr: string; en: string };

export type FormeConfig =
  /** Une ligne à lancer dans un terminal. `{commande}` devient le chemin
   *  cité, `{args}` les arguments cités (une ligne qui finit par ` -- ` sans
   *  argument perd ses deux tirets). */
  | { genre: "commande"; modele: string }
  /** `{ mcpServers: { booklibre: { command, args } } }`, avec `"type":
   *  "stdio"` en tête quand l'IA le demande. */
  | { genre: "json-mcpServers"; avecType: boolean }
  /** Zed : `context_servers`, avec `env` vide. */
  | { genre: "json-context_servers" }
  /** Codex, et ChatGPT qui partage sa configuration. */
  | { genre: "toml-codex" }
  | { genre: "yaml-goose" };

export type ClientIa = {
  id: string;
  /** Le nom affiché ; une chaîne quand c'est un nom de produit. */
  nom: string | Texte2;
  /** Son logo, embarqué (`logos-ia/`, licences à côté) : rien ne se charge
   *  du réseau. */
  logo: string;
  /** Une conversation seule, sans terminal ni accès aux fichiers : l'IA ne
   *  peut pas écrire son réglage, elle guide la personne. */
  guideSeulement?: boolean;
  forme: FormeConfig;
  /** Où coller, en une ou deux phrases. `{fichier}` devient le fichier de
   *  la plate-forme. */
  ou: Texte2;
  /** Le fichier où coller, par plate-forme ; absent quand on passe par
   *  l'interface de l'IA. */
  fichier?: Record<Plateforme, string>;
  /** La page de documentation qui fait foi. */
  source: string;
  aVerifier: boolean;
};

export const CLIENTS_IA: ClientIa[] = [
  {
    id: "claude-desktop",
    logo: claude,
    guideSeulement: true,
    nom: "Claude Desktop",
    forme: { genre: "json-mcpServers", avecType: false },
    ou: {
      fr: "Réglages → Développeur → Modifier la config. Collez le bloc dans {fichier}, enregistrez, puis quittez complètement Claude et relancez-le.",
      en: "Settings → Developer → Edit Config. Paste the block into {fichier}, save, then quit Claude completely and start it again.",
    },
    fichier: {
      mac: "~/Library/Application Support/Claude/claude_desktop_config.json",
      windows: "%APPDATA%\\Claude\\claude_desktop_config.json",
    },
    source: "https://modelcontextprotocol.io/docs/develop/connect-local-servers",
    aVerifier: false,
  },
  {
    id: "claude-code",
    logo: claudeCode,
    nom: "Claude Code",
    forme: { genre: "commande", modele: "claude mcp add --transport stdio --scope user booklibre -- {commande} {args}" },
    ou: {
      fr: "Lancez cette ligne une fois dans un terminal : Booklibre sera là dans toutes vos sessions.",
      en: "Run this line once in a terminal: Booklibre will be there in every session.",
    },
    source: "https://code.claude.com/docs/en/mcp",
    aVerifier: false,
  },
  {
    id: "chatgpt",
    logo: openai,
    nom: { fr: "ChatGPT (app de bureau)", en: "ChatGPT (desktop app)" },
    forme: { genre: "toml-codex" },
    ou: {
      fr: "Dans l’app de bureau : Réglages → MCP servers → Add server → STDIO, avec la commande et l’argument ci-dessous. L’app partage sa configuration avec Codex : vous pouvez aussi ajouter ce bloc à {fichier}. OpenAI présente ce réglage comme celui de Codex.",
      en: "In the desktop app: Settings → MCP servers → Add server → STDIO, with the command and argument below. The app shares its configuration with Codex: you can also add this block to {fichier}. OpenAI presents this setting as the Codex one.",
    },
    fichier: {
      mac: "~/.codex/config.toml",
      windows: "%USERPROFILE%\\.codex\\config.toml",
    },
    source: "https://developers.openai.com/codex/mcp",
    aVerifier: true,
  },
  {
    id: "codex",
    logo: codex,
    nom: "Codex",
    forme: { genre: "toml-codex" },
    ou: {
      fr: "Ajoutez ce bloc à la fin de {fichier}. Il laisse cinq minutes à chaque geste : un export PDF dépasse la minute prévue par défaut.",
      en: "Add this block at the end of {fichier}. It gives each gesture five minutes: a PDF export takes longer than the default minute.",
    },
    fichier: {
      mac: "~/.codex/config.toml",
      windows: "%USERPROFILE%\\.codex\\config.toml",
    },
    source: "https://developers.openai.com/codex/mcp",
    aVerifier: false,
  },
  {
    id: "cursor",
    logo: cursor,
    nom: "Cursor",
    forme: { genre: "json-mcpServers", avecType: true },
    ou: {
      fr: "Collez le bloc dans {fichier} (créez le fichier s’il n’existe pas), puis rechargez Cursor.",
      en: "Paste the block into {fichier} (create the file if it does not exist), then reload Cursor.",
    },
    fichier: {
      mac: "~/.cursor/mcp.json",
      windows: "%USERPROFILE%\\.cursor\\mcp.json",
    },
    source: "https://cursor.com/docs/mcp",
    aVerifier: true,
  },
  {
    id: "vscode",
    logo: githubCopilot,
    nom: "VS Code (Copilot)",
    forme: { genre: "json-mcpServers", avecType: true },
    ou: {
      fr: "Palette de commandes → « MCP: Add Server », ou collez le bloc dans {fichier}.",
      en: "Command Palette → “MCP: Add Server”, or paste the block into {fichier}.",
    },
    fichier: {
      mac: "~/.copilot/mcp-config.json",
      windows: "%USERPROFILE%\\.copilot\\mcp-config.json",
    },
    source: "https://code.visualstudio.com/docs/agent-customization/mcp-servers",
    aVerifier: true,
  },
  {
    id: "lm-studio",
    logo: lmStudio,
    guideSeulement: true,
    nom: "LM Studio",
    forme: { genre: "json-mcpServers", avecType: false },
    ou: {
      fr: "Onglet Program → Install → Edit mcp.json. Collez le bloc dans le fichier qui s’ouvre et enregistrez.",
      en: "Program tab → Install → Edit mcp.json. Paste the block into the file that opens and save.",
    },
    source: "https://lmstudio.ai/docs/app/mcp",
    aVerifier: false,
  },
  {
    id: "gemini-cli",
    logo: geminiCli,
    nom: "Gemini CLI",
    forme: { genre: "commande", modele: "gemini mcp add -s user booklibre {commande} -- {args}" },
    ou: {
      fr: "Lancez cette ligne une fois dans un terminal. Booklibre ne se dit connecté que dans un dossier de confiance.",
      en: "Run this line once in a terminal. Booklibre only shows as connected in a trusted folder.",
    },
    source: "https://github.com/google-gemini/gemini-cli/blob/main/docs/tools/mcp-server.md",
    aVerifier: false,
  },
  {
    id: "windsurf",
    logo: windsurf,
    nom: "Windsurf (Devin Desktop)",
    forme: { genre: "json-mcpServers", avecType: false },
    ou: {
      fr: "Cascade → MCP → Open MCP config file. Collez le bloc dans le fichier ({fichier}) et enregistrez.",
      en: "Cascade → MCP → Open MCP config file. Paste the block into the file ({fichier}) and save.",
    },
    fichier: {
      mac: "~/.config/devin/mcp_config.json",
      windows: "%APPDATA%\\devin\\mcp_config.json",
    },
    source: "https://docs.devin.ai/windsurf/plugins/cascade/mcp",
    aVerifier: false,
  },
  {
    id: "zed",
    logo: zed,
    nom: "Zed",
    forme: { genre: "json-context_servers" },
    ou: {
      fr: "Commande « zed: open settings file ». Ajoutez la clé context_servers au fichier ({fichier}) et enregistrez.",
      en: "Command “zed: open settings file”. Add the context_servers key to the file ({fichier}) and save.",
    },
    fichier: {
      mac: "~/.config/zed/settings.json",
      windows: "%APPDATA%\\Zed\\settings.json",
    },
    source: "https://zed.dev/docs/ai/mcp",
    aVerifier: true,
  },
  {
    id: "goose",
    logo: goose,
    nom: "Goose",
    forme: { genre: "yaml-goose" },
    ou: {
      fr: "Extensions → Add custom extension → Standard IO, avec la commande et l’argument ci-dessous ; ou ajoutez ce bloc à {fichier}.",
      en: "Extensions → Add custom extension → Standard IO, with the command and argument below; or add this block to {fichier}.",
    },
    fichier: {
      mac: "~/.config/goose/config.yaml",
      windows: "%APPDATA%\\Block\\goose\\config\\config.yaml",
    },
    source: "https://goose-docs.ai/docs/guides/config-files",
    aVerifier: false,
  },
  {
    id: "autre",
    logo: autre,
    nom: { fr: "Autre IA", en: "Another AI" },
    forme: { genre: "json-mcpServers", avecType: false },
    ou: {
      fr: "JetBrains AI Assistant, Kiro, Cline, BoltAI, Warp et la plupart des autres lisent ce bloc : collez-le dans leur réglage MCP.",
      en: "JetBrains AI Assistant, Kiro, Cline, BoltAI, Warp and most others read this block: paste it into their MCP setting.",
    },
    source: "https://modelcontextprotocol.io/docs/develop/connect-local-servers",
    aVerifier: false,
  },
];
