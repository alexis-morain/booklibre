// A20, côté fenêtre : l'aperçu n'appelle personne sans un geste. Les seuls
// appels sont ceux de `useApercu`, que seul Envoi monte ; ni le lancement ni
// l'ouverture d'un album n'en font un. Un test de texte, parce qu'aucun test de
// comportement ne peut prouver une absence d'appel dans un code qu'il ne lance
// pas.

import { readFileSync, readdirSync } from "node:fs";
import { describe, expect, it } from "vitest";

const src = (nom: string) => readFileSync(new URL(`./${nom}`, import.meta.url), "utf8");
const fichiers = readdirSync(new URL("./", import.meta.url)).filter((f) => /\.(ts|tsx)$/.test(f) && !/\.test\./.test(f));

const APPELS = ["apercuOffert", "apercuEtat", "apercuPreparer", "apercuImage", "apercuPublier", "apercuAnnuler", "apercuSupprimer"];

describe("l'aperçu n'appelle personne sans geste (A20)", () => {
  it("seul le pont les déclare et seul useApercu les appelle", () => {
    for (const f of fichiers) {
      if (f === "bridge.ts" || f === "useApercu.ts") continue;
      const t = src(f);
      for (const a of APPELS) expect(t.includes(a), `${f} : ${a}`).toBe(false);
    }
  });

  it("useApercu n'est monté que par l'écran d'Envoi", () => {
    const monteurs = fichiers.filter((f) => /useApercu\(/.test(src(f)) && f !== "useApercu.ts");
    expect(monteurs).toEqual(["EnvoiView.tsx"]);
  });

  it("dans le hook, la relecture de l'état est dans l'effet d'ouverture, et chaque écriture derrière un geste", () => {
    const t = src("useApercu.ts");
    // L'état se relit une fois, dans le seul `useEffect`.
    expect(t.match(/useEffect\(/g)).toHaveLength(1);
    const effet = t.slice(t.indexOf("useEffect("), t.indexOf("const publier"));
    expect(effet).toContain("apercuEtat()");
    expect(effet).toContain("apercuOffert()");
    for (const a of ["apercuPreparer", "apercuImage", "apercuPublier", "apercuSupprimer"]) {
      expect(effet.includes(a), `${a} dans l'effet`).toBe(false);
    }
    // Les gestes : `partager`/`metteAJour`/`supprimer` ne sont que des
    // fonctions rendues à l'écran, appelées par un bouton.
    expect(t).toContain('partager: () => void publier("partage")');
    expect(t).toContain('metteAJour: () => void publier("maj")');
    expect(t).toContain("supprimer: () => void supprimer()");
  });

  it("ni App ni main n'y touchent au lancement", () => {
    for (const f of ["App.tsx", "main.tsx"]) {
      const t = src(f);
      expect(t).not.toMatch(/apercu(Etat|Offert|Preparer|Publier|Supprimer)/);
    }
  });

  it("la démo ouvre « disponible dans l'app » au lieu d'appeler, la condition écrite en clair", () => {
    const t = src("useApercu.ts");
    expect(t).toContain('import.meta.env.VITE_DEMO === "1"');
    expect(t).toContain('demoRefus("apercu")');
  });

  it("la CSP du webview ne nomme aucun hôte d'aperçu", () => {
    const conf = readFileSync(new URL("../src-tauri/tauri.conf.json", import.meta.url), "utf8");
    const csp = JSON.parse(conf).app.security.csp as string;
    expect(csp).toContain("connect-src 'self' ipc: http://ipc.localhost;");
    expect(csp).not.toMatch(/booklibre|share-/);
  });
});
