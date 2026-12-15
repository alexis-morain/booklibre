// Les IA que l'onglet IA sait brancher, et rien d'autre. C'est la seule liste :
// pour en ajouter une, ou corriger un fichier qui a changé de place, on touche
// ce fichier, sans une ligne de vue ni de traduction ailleurs.
//
// Chaque entrée dit comment l'IA déclare un serveur MCP local (stdio) : une
// ligne de commande à lancer, ou un bloc JSON à coller dans un fichier. Le
// chemin du serveur, `{chemin}`, est rempli par l'onglet avec celui que rend
// la commande `mcp_chemin_serveur`.
//
// `aVerifier: true` : l'entrée vient de la mémoire, pas encore d'une
// documentation officielle relue (la liste vérifiée est l'affaire d'I-s0).
// Le marqueur ne change rien à l'écran ; un test le tient pour qu'on ne
// l'oublie pas.

export type Plateforme = "mac" | "windows";

/** Un texte dans les deux langues de l'interface. */
export type Texte2 = { fr: string; en: string };

export type FormeConfig =
  /** Une ligne à lancer dans un terminal. `{chemin}` est le chemin cité. */
  | { genre: "commande"; modele: string }
  /** Un bloc JSON : `{ <cle>: { booklibre: { command } } }`, plus
   *  `"type": "stdio"` quand l'IA le demande. */
  | { genre: "json"; cle: "mcpServers" | "servers"; avecType: boolean };

export type ClientIa = {
  id: string;
  /** Le nom du produit, qui ne se traduit pas. */
  nom: string;
  forme: FormeConfig;
  /** Où coller, en une ou deux phrases. `{fichier}` est remplacé par le
   *  fichier de la plate-forme quand l'entrée en donne un. */
  ou: Texte2;
  fichier?: Record<Plateforme, string>;
  /** La page de documentation qui fait foi. */
  source: string;
  aVerifier: boolean;
};

export const CLIENTS_IA: ClientIa[] = [
  {
    id: "claude-desktop",
    nom: "Claude Desktop",
    forme: { genre: "json", cle: "mcpServers", avecType: false },
    ou: {
      fr: "Réglages → Développeur → Modifier la configuration. Collez le bloc dans {fichier}, enregistrez, puis quittez et rouvrez Claude.",
      en: "Settings → Developer → Edit Config. Paste the block into {fichier}, save, then quit and reopen Claude.",
    },
    fichier: {
      mac: "~/Library/Application Support/Claude/claude_desktop_config.json",
      windows: "%APPDATA%\\Claude\\claude_desktop_config.json",
    },
    source: "https://modelcontextprotocol.io/quickstart/user",
    aVerifier: true,
  },
  {
    id: "claude-code",
    nom: "Claude Code",
    forme: { genre: "commande", modele: "claude mcp add --scope user booklibre -- {chemin}" },
    ou: {
      fr: "Lancez cette ligne une fois dans un terminal. Booklibre sera là dans toutes vos sessions.",
      en: "Run this line once in a terminal. Booklibre will be there in every session.",
    },
    source: "https://docs.anthropic.com/en/docs/claude-code/mcp",
    aVerifier: true,
  },
  {
    id: "cursor",
    nom: "Cursor",
    forme: { genre: "json", cle: "mcpServers", avecType: false },
    ou: {
      fr: "Collez le bloc dans {fichier} (créez le fichier s’il n’existe pas), puis rechargez Cursor.",
      en: "Paste the block into {fichier} (create the file if it does not exist), then reload Cursor.",
    },
    fichier: {
      mac: "~/.cursor/mcp.json",
      windows: "%USERPROFILE%\\.cursor\\mcp.json",
    },
    source: "https://docs.cursor.com/context/model-context-protocol",
    aVerifier: true,
  },
  {
    id: "vscode",
    nom: "VS Code",
    forme: { genre: "json", cle: "servers", avecType: true },
    ou: {
      fr: "Palette de commandes → « MCP: Open User Configuration ». Collez le bloc dans le fichier qui s’ouvre et enregistrez.",
      en: "Command Palette → “MCP: Open User Configuration”. Paste the block into the file that opens and save.",
    },
    source: "https://code.visualstudio.com/docs/copilot/chat/mcp-servers",
    aVerifier: true,
  },
  {
    id: "lm-studio",
    nom: "LM Studio",
    forme: { genre: "json", cle: "mcpServers", avecType: false },
    ou: {
      fr: "Onglet Program → Install → Edit mcp.json. Collez le bloc et enregistrez.",
      en: "Program tab → Install → Edit mcp.json. Paste the block and save.",
    },
    source: "https://lmstudio.ai/docs/app/plugins/mcp",
    aVerifier: true,
  },
];
