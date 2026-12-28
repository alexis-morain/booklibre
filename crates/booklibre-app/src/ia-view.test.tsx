// L'onglet IA rendu sans navigateur : chemin rempli, chemin introuvable,
// recherche en cours, IA connectée ou pas encore, deux langues, deux
// plates-formes. La vue ne lit rien d'elle-même : tout lui est passé.

import { renderToStaticMarkup } from "react-dom/server";
import { afterEach, describe, expect, it, vi } from "vitest";
import { IaPage } from "./IaView";
import { CLIENTS_IA } from "./ia-clients";
import { Lang, setLangue } from "./i18n";
import { nomDe } from "./ia";
import type { GesteIa, Serveur } from "./ia";
import type { Plateforme } from "./ia-clients";

afterEach(() => setLangue("en"));

const MAC = "/Applications/Booklibre.app/Contents/MacOS/Booklibre";
const SERVEUR: Serveur = { commande: MAC, args: ["--mcp"] };

function rendu(
  lang: Lang,
  o: { serveur?: Serveur | null | undefined; geste?: GesteIa | null; plateforme?: Plateforme; copie?: string | null; echec?: string | null; choix?: string } = {},
): string {
  // `serveur: undefined` est un état (la recherche), pas un oubli : pas de défaut.
  const serveur = "serveur" in o ? o.serveur : SERVEUR;
  const { geste = null, plateforme = "mac", copie = null, echec = null, choix = "claude-desktop" } = o;
  setLangue(lang);
  return renderToStaticMarkup(
    <IaPage
      titre="Corse"
      serveur={serveur}
      plateforme={plateforme}
      geste={geste}
      choix={choix}
      copie={copie}
      echec={echec}
      onChoisir={() => {}}
      onCopier={() => {}}
    />,
  );
}

const texte = (html: string) =>
  html
    .replace(/<[^>]+>/g, " ")
    .replace(/&#x27;|&#39;/g, "'")
    .replace(/&quot;/g, '"')
    .replace(/&amp;/g, "&")
    .replace(/\s+/g, " ");

describe("ce que l'IA fait et ne fait pas", () => {
  it("le dit en français", () => {
    const t = texte(rendu("fr"));
    expect(t).toContain("Composer un album depuis un dossier de photos");
    expect(t).toContain("Relire l’album planche par planche");
    expect(t).toContain("Corriger les légendes");
    expect(t).toContain("Choisir un thème");
    expect(t).toContain("Exporter le PDF");
    expect(t).toContain("Commander ou payer un livre");
    expect(t).toContain("Publier un aperçu en ligne");
    expect(t).toContain("n’ouvre aucune connexion");
    expect(t).toContain("laisser l’album ouvert");
    expect(t).toContain("⌘Z annule");
  });

  it("le dit en anglais", () => {
    const t = texte(rendu("en"));
    expect(t).toContain("Compose an album from a folder of photos");
    expect(t).toContain("Order or pay for a book");
    expect(t).toContain("opens no connection");
    expect(t).toContain("⌘Z undoes");
  });

  it("dit Ctrl+Z sous Windows", () => {
    expect(texte(rendu("fr", { plateforme: "windows" }))).toContain("Ctrl+Z annule");
  });
});

describe("le chemin du serveur", () => {
  it("rempli : une carte par IA avec son logo, et le réglage de la seule IA choisie", () => {
    const h = rendu("fr");
    const t = texte(h);
    for (const c of CLIENTS_IA) expect(t).toContain(nomDe(c));
    expect(h.match(/type="radio"/g)).toHaveLength(CLIENTS_IA.length);
    expect(h.match(/<img /g)).toHaveLength(CLIENTS_IA.length);
    expect(h.match(/checked=""/g)).toHaveLength(1);
    expect(t).not.toContain("claude mcp add");
    expect(t).toContain(`"command": "${MAC}"`);
    expect(t).toContain(`Ce que votre IA lance : ${MAC} --mcp`);
    expect(t).toContain("ChatGPT dans le navigateur et Perplexity");
    expect(t).toContain("~/Library/Application Support/Claude/claude_desktop_config.json");
    // Le texte pour l'IA, le réglage à la main, la demande d'exemple.
    expect(h.match(/aria-label="Copier /g)).toHaveLength(3);
    expect(t).not.toContain("introuvable");
  });

  it("changer d'IA change le texte et le réglage", () => {
    const t = texte(rendu("fr", { choix: "claude-code" }));
    expect(t).toContain("2. Collez ce texte dans Claude Code");
    expect(t).toContain(`claude mcp add --transport stdio --scope user booklibre -- ${MAC} --mcp`);
    expect(t).not.toContain("mcpServers");
    expect(texte(rendu("fr", { choix: "autre" }))).toContain("2. Collez ce texte dans votre IA");
  });

  it("une IA de conversation seule guide, les autres règlent elles-mêmes", () => {
    expect(texte(rendu("fr", { choix: "claude-desktop" }))).toContain("elle vous guide pas à pas");
    const t = texte(rendu("fr", { choix: "codex" }));
    expect(t).toContain("fait le réglage elle-même");
    expect(t).not.toContain("elle vous guide pas à pas");
  });

  it("sous Windows, cite le fichier de Windows", () => {
    expect(texte(rendu("en", { plateforme: "windows" }))).toContain("%APPDATA%\\Claude\\claude_desktop_config.json");
  });

  it("absent : la phrase, aucune étape à suivre", () => {
    for (const lang of ["fr", "en"] as const) {
      const h = rendu(lang, { serveur: null });
      const t = texte(h);
      expect(t).toContain(lang === "fr" ? "Serveur introuvable dans cette version" : "Server not found in this version");
      expect(t).not.toContain("mcpServers");
      expect(t).not.toContain("claude mcp add");
      expect(h).not.toContain("<pre");
      expect(h).not.toContain("radio");
    }
  });

  it("absent sur Mac : si l'app vient du disque ou de Téléchargements, la glisser dans Applications et la relancer", () => {
    const fr = texte(rendu("fr", { serveur: null, plateforme: "mac" }));
    expect(fr).toContain("Serveur introuvable");
    expect(fr).toContain("Si vous avez lancé Booklibre depuis le disque d’installation ou Téléchargements");
    expect(fr).toContain("glissez Booklibre dans le dossier Applications, puis relancez-la");
    const en = texte(rendu("en", { serveur: null, plateforme: "mac" }));
    expect(en).toContain("If you opened Booklibre from the install disk or Downloads");
    expect(en).toContain("drag Booklibre into the Applications folder, then open it again");
  });

  it("absent sous Windows : pas de dossier Applications", () => {
    const t = texte(rendu("fr", { serveur: null, plateforme: "windows" }));
    expect(t).toContain("Serveur introuvable");
    expect(t).not.toContain("Applications");
  });

  it("pendant la recherche : ni configuration, ni « introuvable »", () => {
    const t = texte(rendu("fr", { serveur: undefined }));
    expect(t).toContain("Recherche du serveur");
    expect(t).not.toContain("introuvable");
    expect(t).not.toContain("mcpServers");
  });

  it("le bouton de ce qu'on vient de copier dit « Copié »", () => {
    const h = rendu("fr", { copie: "texte" });
    expect(h.match(/>Copié</g)).toHaveLength(1);
    expect(h).toContain("Texte copié.");
  });

  it("une copie refusée le dit à côté du bouton, une fois", () => {
    const h = rendu("fr", { echec: "invite" });
    expect(h.match(/role="alert"/g)).toHaveLength(1);
    expect(texte(h)).toContain("copiez-le à la main");
    expect(rendu("fr")).not.toContain('role="alert"');
  });
});

describe("les indications à confirmer", () => {
  it("une ligne discrète pour chaque IA que la note n'a pas pu vérifier, et pas plus", () => {
    for (const c of CLIENTS_IA)
      expect(rendu("fr", { choix: c.id }).includes("ia-a-confirmer")).toBe(c.aVerifier);
    expect(texte(rendu("en", { choix: "zed" }))).toContain("not yet tried on a real machine");
  });
});

describe("l'invite d'exemple", () => {
  it("nomme l'album ouvert, dans les deux langues", () => {
    expect(texte(rendu("fr"))).toContain("ouvre mon album « Corse »");
    expect(texte(rendu("en"))).toContain("open my album “Corse”");
  });
});

describe("l'IA connectée", () => {
  it("rien n'est passé : la phrase d'attente, jamais « connectée »", () => {
    const t = texte(rendu("fr"));
    expect(t).toContain("Aucun geste de votre IA");
    expect(t).not.toContain("connectée");
  });

  it("un geste passé : connectée, et le dernier geste nommé", () => {
    const t = texte(rendu("fr", { geste: { outil: "set_caption", libelle: "Légende de la planche 4" } }));
    expect(t).toContain("Votre IA est connectée");
    expect(t).toContain("Dernier geste : Légende de la planche 4");
    expect(texte(rendu("en", { geste: { outil: "x", libelle: "" } }))).toContain("Your AI is connected");
    expect(texte(rendu("en", { geste: { outil: "x", libelle: "" } }))).not.toContain("Last gesture");
  });
});

describe("la version App Store", () => {
  afterEach(() => vi.unstubAllEnvs());

  it("dit quels dossiers l'IA peut lire, dans les deux langues", () => {
    expect(texte(rendu("fr"))).not.toContain("version App Store");
    vi.stubEnv("VITE_BOOKLIBRE_MAS", "1");
    expect(texte(rendu("fr"))).toContain(
      "ne lit que les dossiers de photos déjà ouverts dans Booklibre",
    );
    expect(texte(rendu("en"))).toContain("only read photo folders you have already opened in Booklibre");
  });

  it("ne conseille pas le dossier Applications, que l'App Store garantit", () => {
    expect(texte(rendu("fr", { serveur: null }))).toContain("dossier Applications");
    vi.stubEnv("VITE_BOOKLIBRE_MAS", "1");
    const t = texte(rendu("fr", { serveur: null }));
    expect(t).not.toContain("dossier Applications");
    expect(t).toContain("Serveur introuvable");
  });
});
