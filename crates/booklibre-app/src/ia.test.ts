// L'onglet IA, sa logique pure : la réponse de `mcp_chemin_serveur` lue sans
// confiance, le texte à copier pour chaque IA (commande et arguments), le
// chemin cité sans danger, l'invite d'exemple, l'écoute tolérante des gestes
// et l'absence de l'onglet là où il n'a pas de sens.

import { afterEach, describe, expect, it, vi } from "vitest";
import { CLIENTS_IA, type ClientIa } from "./ia-clients";
import {
  citer,
  configDe,
  fichierDe,
  gesteRecu,
  gesteIa,
  iaOfferte,
  inviteExemple,
  lireGeste,
  lireServeur,
  nomDe,
  ouColler,
  oublierGestes,
  plateformeDe,
  texteInstallation,
  type Serveur,
} from "./ia";
import { setLangue } from "./i18n";

afterEach(() => {
  setLangue("en");
  vi.unstubAllEnvs();
  oublierGestes();
});

const MAC: Serveur = { commande: "/Applications/Booklibre.app/Contents/MacOS/Booklibre", args: ["--mcp"] };
const WIN: Serveur = { commande: "C:\\Program Files\\Booklibre\\Booklibre.exe", args: ["--mcp"] };
const client = (id: string): ClientIa => CLIENTS_IA.find((c) => c.id === id)!;

describe("la liste des IA", () => {
  it("suit la note d'I-s0 : onze IA dans son ordre, puis « Autre IA »", () => {
    setLangue("fr");
    expect(CLIENTS_IA.map(nomDe)).toEqual([
      "Claude Desktop",
      "Claude Code",
      "ChatGPT (app de bureau)",
      "Codex",
      "Cursor",
      "VS Code (Copilot)",
      "LM Studio",
      "Gemini CLI",
      "Windsurf (Devin Desktop)",
      "Zed",
      "Goose",
      "Autre IA",
    ]);
    expect(new Set(CLIENTS_IA.map((c) => c.id)).size).toBe(CLIENTS_IA.length);
  });

  it("ne garde « à vérifier » que là où la note le dit", () => {
    expect(CLIENTS_IA.filter((c) => c.aVerifier).map((c) => c.id)).toEqual([
      "chatgpt",
      "cursor",
      "vscode",
      "zed",
    ]);
  });

  it("chaque entrée a sa source en https, et un fichier quand sa phrase en cite un", () => {
    for (const c of CLIENTS_IA) {
      expect(c.source).toMatch(/^https:\/\//);
      for (const l of ["fr", "en"] as const) {
        if (c.ou[l].includes("{fichier}")) expect(c.fichier).toBeDefined();
      }
      if (c.forme.genre === "commande") expect(c.forme.modele).toContain("{commande}");
    }
  });
});

describe("la réponse de mcp_chemin_serveur", () => {
  it("se lit commande et arguments", () => {
    expect(lireServeur({ commande: MAC.commande, args: ["--mcp"] })).toEqual(MAC);
  });

  it("null, vide, commande absente ou vide : introuvable", () => {
    for (const r of [null, undefined, "x", {}, { args: ["--mcp"] }, { commande: "" }, { commande: "  " }, { commande: 3 }])
      expect(lireServeur(r)).toBeNull();
  });

  it("des arguments absents ou mal formés ne font pas tomber la commande", () => {
    expect(lireServeur({ commande: "/a" })).toEqual({ commande: "/a", args: [] });
    expect(lireServeur({ commande: "/a", args: ["--mcp", 4, null] })).toEqual({ commande: "/a", args: ["--mcp"] });
    expect(lireServeur({ commande: "/a", args: "--mcp" })).toEqual({ commande: "/a", args: [] });
  });
});

describe("le texte à copier", () => {
  it("Claude Desktop : un bloc mcpServers qui se relit, commande et arguments", () => {
    const t = configDe(client("claude-desktop"), MAC, "mac");
    expect(JSON.parse(t)).toEqual({ mcpServers: { booklibre: { command: MAC.commande, args: ["--mcp"] } } });
  });

  it("Cursor et VS Code : le type stdio en plus", () => {
    for (const id of ["cursor", "vscode"])
      expect(JSON.parse(configDe(client(id), MAC, "mac"))).toEqual({
        mcpServers: { booklibre: { type: "stdio", command: MAC.commande, args: ["--mcp"] } },
      });
  });

  it("Zed : context_servers, avec env vide", () => {
    expect(JSON.parse(configDe(client("zed"), MAC, "mac"))).toEqual({
      context_servers: { booklibre: { command: MAC.commande, args: ["--mcp"], env: {} } },
    });
  });

  it("un chemin Windows garde ses barres une fois le JSON relu", () => {
    const t = configDe(client("autre"), WIN, "windows");
    expect(t).toContain("C:\\\\Program Files");
    expect(JSON.parse(t).mcpServers.booklibre.command).toBe(WIN.commande);
  });

  it("Claude Code : chemin puis --mcp, après les deux tirets", () => {
    expect(configDe(client("claude-code"), MAC, "mac")).toBe(
      `claude mcp add --transport stdio --scope user booklibre -- ${MAC.commande} --mcp`,
    );
    expect(configDe(client("claude-code"), WIN, "windows")).toBe(
      `claude mcp add --transport stdio --scope user booklibre -- "${WIN.commande}" --mcp`,
    );
  });

  it("Gemini CLI : les arguments qui commencent par un tiret derrière --, comme sa doc", () => {
    expect(configDe(client("gemini-cli"), MAC, "mac")).toBe(
      `gemini mcp add -s user booklibre ${MAC.commande} -- --mcp`,
    );
    expect(configDe(client("gemini-cli"), { commande: "/a", args: [] }, "mac")).toBe(
      "gemini mcp add -s user booklibre /a",
    );
  });

  it("un chemin à motif de remplacement ($&, $$) passe tel quel", () => {
    expect(configDe(client("claude-code"), { commande: "/a/$&$$/x", args: ["--mcp"] }, "mac")).toBe(
      "claude mcp add --transport stdio --scope user booklibre -- '/a/$&$$/x' --mcp",
    );
  });

  it("un chemin à espaces sur Mac est cité", () => {
    expect(configDe(client("claude-code"), { commande: "/Users/a b/Booklibre", args: ["--mcp"] }, "mac")).toBe(
      "claude mcp add --transport stdio --scope user booklibre -- '/Users/a b/Booklibre' --mcp",
    );
  });

  it("Codex et ChatGPT : un TOML en chaîne littérale, avec cinq minutes par outil", () => {
    expect(configDe(client("codex"), MAC, "mac")).toBe(
      `[mcp_servers.booklibre]\ncommand = '${MAC.commande}'\nargs = ["--mcp"]\ntool_timeout_sec = 300`,
    );
    // Littérale : les barres de Windows restent telles quelles.
    expect(configDe(client("codex"), WIN, "windows")).toContain(`command = '${WIN.commande}'`);
    expect(configDe(client("chatgpt"), MAC, "mac")).toBe(configDe(client("codex"), MAC, "mac"));
  });

  it("Codex : un chemin à apostrophe passe en chaîne échappée", () => {
    const s = { commande: "C:\\Users\\l'ami \"x\"\\Booklibre.exe", args: ["--mcp"] };
    expect(configDe(client("codex"), s, "windows")).toContain(
      'command = "C:\\\\Users\\\\l\'ami \\"x\\"\\\\Booklibre.exe"',
    );
  });

  it("Goose : la clé extensions, cmd et args cités", () => {
    const y = configDe(client("goose"), { commande: "/Users/l'ami/Booklibre", args: ["--mcp"] }, "mac");
    expect(y).toContain("cmd: '/Users/l''ami/Booklibre'");
    expect(y).toContain("args: ['--mcp']");
    expect(y).toMatch(/^extensions:\n {2}booklibre:\n {4}type: stdio/);
  });
});

describe("le texte à coller dans son IA", () => {
  it("porte la configuration exacte de chaque IA, dans les deux langues, sans trou laissé vide", () => {
    for (const l of ["fr", "en"] as const) {
      setLangue(l);
      for (const c of CLIENTS_IA)
        for (const [s, p] of [[MAC, "mac"], [WIN, "windows"]] as const) {
          const t = texteInstallation(c, s, p);
          expect(t).toContain(configDe(c, s, p));
          expect(t).toContain("list_albums");
          expect(t).toContain(ouColler(c, p));
          expect(t).not.toMatch(/\{(nom|fichier|ou|commande|args)\}/);
        }
    }
  });

  it("nomme l'IA et son fichier, et protège les serveurs déjà là", () => {
    setLangue("fr");
    const t = texteInstallation(client("cursor"), MAC, "mac");
    expect(t).toContain("Voici le réglage pour Cursor.");
    expect(t).toContain("Ajoute cette entrée à ~/.cursor/mcp.json");
    expect(t).toContain("Fais d’abord une copie du fichier. Garde tous les autres serveurs");
  });

  it("une commande : rien à éditer, et une entrée déjà là se retire d'abord", () => {
    setLangue("en");
    const t = texteInstallation(client("claude-code"), MAC, "mac");
    expect(t).toContain("Run this command in a terminal:");
    expect(t).toContain("already registered, remove it");
    expect(t).not.toContain("copy of the file");
  });
});

describe("les logos", () => {
  it("un par IA, embarqué, jamais une adresse du réseau", () => {
    for (const c of CLIENTS_IA) {
      expect(c.logo).toBeTruthy();
      expect(c.logo).not.toMatch(/^https?:/);
    }
  });
});

describe("citer un chemin pour un terminal", () => {
  it("laisse un chemin sans caractère spécial tel quel", () => {
    expect(citer(MAC.commande, "mac")).toBe(MAC.commande);
  });

  it("met entre apostrophes sur Mac, et n'y laisse rien s'échapper", () => {
    expect(citer("/Users/a b/x", "mac")).toBe("'/Users/a b/x'");
    expect(citer("/Users/l'ami/$x", "mac")).toBe("'/Users/l'\\''ami/$x'");
  });

  it("met entre guillemets sous Windows", () => {
    expect(citer(WIN.commande, "windows")).toBe(`"${WIN.commande}"`);
  });
});

describe("où coller", () => {
  it("cite le fichier de la plate-forme, dans la langue de l'interface", () => {
    setLangue("fr");
    expect(ouColler(client("claude-desktop"), "mac")).toContain(
      "~/Library/Application Support/Claude/claude_desktop_config.json",
    );
    setLangue("en");
    expect(ouColler(client("claude-desktop"), "windows")).toContain(
      "%APPDATA%\\Claude\\claude_desktop_config.json",
    );
    expect(ouColler(client("claude-desktop"), "windows")).toMatch(/^Settings/);
  });

  it("rend le fichier seul, ou rien quand l'IA ouvre le sien", () => {
    expect(fichierDe(client("cursor"), "mac")).toBe("~/.cursor/mcp.json");
    expect(fichierDe(client("lm-studio"), "mac")).toBeNull();
  });

  it("nomme « Autre IA » dans les deux langues", () => {
    setLangue("fr");
    expect(nomDe(client("autre"))).toBe("Autre IA");
    setLangue("en");
    expect(nomDe(client("autre"))).toBe("Another AI");
  });
});

describe("l'invite d'exemple", () => {
  it("nomme l'album, en français et en anglais", () => {
    setLangue("fr");
    expect(inviteExemple("Corse")).toContain("« Corse »");
    setLangue("en");
    expect(inviteExemple("Corse")).toContain("“Corse”");
  });
});

describe("la plate-forme", () => {
  it("se lit dans l'agent du navigateur", () => {
    expect(plateformeDe("Mozilla/5.0 (Windows NT 10.0; Win64; x64)")).toBe("windows");
    expect(plateformeDe("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7)")).toBe("mac");
    expect(plateformeDe("")).toBe("mac");
  });
});

describe("les gestes de l'IA", () => {
  it("un événement bien formé est lu, libellé compris", () => {
    expect(lireGeste({ outil: "set_caption", libelle: "Légende de la planche 4" })).toEqual({
      outil: "set_caption",
      libelle: "Légende de la planche 4",
    });
  });

  it("un événement mal formé dit quand même que l'IA est là, sans libellé inventé", () => {
    expect(lireGeste({ outil: "set_caption" })).toEqual({ outil: "set_caption", libelle: "" });
    expect(lireGeste(null)).toEqual({ outil: "", libelle: "" });
    expect(lireGeste("x")).toEqual({ outil: "", libelle: "" });
  });

  it("le dernier geste reçu est retenu, et rien avant le premier", () => {
    expect(gesteIa()).toBeNull();
    gesteRecu({ outil: "a", libelle: "un" });
    gesteRecu({ outil: "b", libelle: "deux" });
    expect(gesteIa()).toEqual({ outil: "b", libelle: "deux" });
  });
});

describe("où l'onglet existe", () => {
  it("partout, version App Store comprise, sauf dans la démo", () => {
    expect(iaOfferte()).toBe(true);
    vi.stubEnv("VITE_BOOKLIBRE_MAS", "1");
    expect(iaOfferte()).toBe(true);
    vi.unstubAllEnvs();
    vi.stubEnv("VITE_DEMO", "1");
    expect(iaOfferte()).toBe(false);
  });
});
