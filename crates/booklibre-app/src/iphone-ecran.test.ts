// L'app iPhone se tient debout ; seul le feuilletage tourne. Les demandes au
// système partent à la file : fermer juste après avoir ouvert finit debout.

import { readFileSync } from "node:fs";
import { afterAll, beforeAll, describe, expect, it, vi } from "vitest";

const appels: string[] = [];
let premier = true;

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(async (cmd: string, args?: Record<string, unknown>) => {
    // La première demande traîne puis échoue : les suivantes l'attendent.
    if (premier) {
      premier = false;
      await new Promise((r) => setTimeout(r, 20));
      appels.push(`${cmd} ${JSON.stringify(args)}`);
      throw new Error("pas de fenêtre à orienter");
    }
    appels.push(`${cmd} ${JSON.stringify(args)}`);
  }),
}));

describe("l'orientation de l'iPhone", () => {
  beforeAll(() => {
    vi.resetModules();
    vi.stubGlobal("window", { __TAURI_INTERNALS__: {} });
    vi.stubGlobal("navigator", { userAgent: "Mozilla/5.0 (iPhone; CPU iPhone OS 26_5)", language: "fr-FR" });
  });
  afterAll(() => vi.unstubAllGlobals());

  it("garde l'ordre des demandes, même quand l'une traîne et échoue", async () => {
    const b = await import("./bridge");
    b.orientationLibre(true);
    b.barreEtat(true);
    b.barreEtat(false);
    b.orientationLibre(false);
    await vi.waitFor(() => expect(appels).toHaveLength(4));
    expect(appels).toEqual([
      'orientation {"libre":true}',
      'barre_etat {"cachee":true}',
      'barre_etat {"cachee":false}',
      'orientation {"libre":false}',
    ]);
  });

  it("n'est libérée que par le feuilletage, qui la rend en partant", () => {
    const lire = (f: string) => readFileSync(new URL(f, import.meta.url), "utf8");
    const liseuse = lire("./LiseuseView.tsx");
    expect(liseuse).toMatch(
      /orientationLibre\(true\);\s*return \(\) => orientationLibre\(false\);\s*\}, \[\]\)/,
    );
    for (const f of ["./App.tsx", "./IphoneView.tsx", "./OngletsIphone.tsx", "./main.tsx"])
      expect(lire(f), f).not.toContain("orientationLibre(true)");
    expect(lire("./main.tsx")).toContain("orientationLibre(false)");
  });

  it("est debout dès la fenêtre, avant que la page ne se charge", () => {
    const swift = readFileSync(
      new URL("../src-tauri/plugins/photos-ios/ios/Sources/PhotosIos.swift", import.meta.url),
      "utf8",
    );
    expect(swift).toMatch(/override func load\(webview: WKWebView\) \{[^}]*orienter\(libre: false\)/);
  });
});
