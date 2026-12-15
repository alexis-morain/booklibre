// L'onglet IA, sa logique pure : le texte à copier pour chaque IA, le chemin
// cité sans danger dans un terminal, l'invite d'exemple, l'écoute tolérante
// des gestes et l'absence de l'onglet là où il n'a pas de sens.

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
  ouColler,
  oublierGestes,
  plateformeDe,
} from "./ia";
import { setLangue } from "./i18n";

afterEach(() => {
  setLangue("en");
  vi.unstubAllEnvs();
  oublierGestes();
});

const MAC = "/Applications/Booklibre.app/Contents/MacOS/booklibre-mcp";
const WIN = "C:\\Program Files\\Booklibre\\booklibre-mcp.exe";
const client = (id: string): ClientIa => CLIENTS_IA.find((c) => c.id === id)!;

describe("la liste des IA", () => {
  it("commence par les cinq de la consigne, identifiants uniques", () => {
    expect(CLIENTS_IA.map((c) => c.nom)).toEqual([
      "Claude Desktop",
      "Claude Code",
      "Cursor",
      "VS Code",
      "LM Studio",
    ]);
    expect(new Set(CLIENTS_IA.map((c) => c.id)).size).toBe(CLIENTS_IA.length);
  });

  it("porte encore le marqueur « à vérifier » tant que la liste d'I-s0 n'est pas reprise", () => {
    // Le jour où la liste vérifiée entre, ce test tombe avec les marqueurs.
    expect(CLIENTS_IA.every((c) => c.aVerifier)).toBe(true);
  });

  it("chaque entrée a sa source en https, et un fichier quand sa phrase en cite un", () => {
    for (const c of CLIENTS_IA) {
      expect(c.source).toMatch(/^https:\/\//);
      for (const l of ["fr", "en"] as const) {
        if (c.ou[l].includes("{fichier}")) expect(c.fichier).toBeDefined();
      }
      if (c.forme.genre === "commande") expect(c.forme.modele).toContain("{chemin}");
    }
  });
});

describe("le texte à copier", () => {
  it("Claude Desktop : un bloc mcpServers qui se relit, chemin compris", () => {
    const t = configDe(client("claude-desktop"), MAC, "mac");
    expect(JSON.parse(t)).toEqual({ mcpServers: { booklibre: { command: MAC } } });
  });

  it("VS Code : la clé servers et le type stdio", () => {
    const t = configDe(client("vscode"), MAC, "mac");
    expect(JSON.parse(t)).toEqual({ servers: { booklibre: { type: "stdio", command: MAC } } });
  });

  it("un chemin Windows garde ses barres une fois le JSON relu", () => {
    const t = configDe(client("cursor"), WIN, "windows");
    expect(t).toContain("C:\\\\Program Files");
    expect(JSON.parse(t).mcpServers.booklibre.command).toBe(WIN);
  });

  it("Claude Code : une ligne, chemin nu quand il n'a rien à citer", () => {
    expect(configDe(client("claude-code"), MAC, "mac")).toBe(
      `claude mcp add --scope user booklibre -- ${MAC}`,
    );
  });

  it("Claude Code sous Windows : un chemin à espaces entre guillemets", () => {
    expect(configDe(client("claude-code"), WIN, "windows")).toBe(
      `claude mcp add --scope user booklibre -- "${WIN}"`,
    );
  });
});

describe("citer un chemin pour un terminal", () => {
  it("laisse un chemin sans caractère spécial tel quel", () => {
    expect(citer(MAC, "mac")).toBe(MAC);
  });

  it("met entre apostrophes sur Mac, et n'y laisse rien s'échapper", () => {
    expect(citer("/Users/a b/booklibre-mcp", "mac")).toBe("'/Users/a b/booklibre-mcp'");
    expect(citer("/Users/l'ami/$x", "mac")).toBe("'/Users/l'\\''ami/$x'");
  });

  it("met entre guillemets sous Windows", () => {
    expect(citer(WIN, "windows")).toBe(`"${WIN}"`);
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
    expect(fichierDe(client("vscode"), "mac")).toBeNull();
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
  it("partout sauf dans la version App Store et dans la démo", () => {
    expect(iaOfferte()).toBe(true);
    vi.stubEnv("VITE_BOOKLIBRE_MAS", "1");
    expect(iaOfferte()).toBe(false);
    vi.unstubAllEnvs();
    vi.stubEnv("VITE_DEMO", "1");
    expect(iaOfferte()).toBe(false);
  });
});
