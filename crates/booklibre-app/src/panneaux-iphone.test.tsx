// Stockage, Signaler et À propos viennent de l'ordinateur : ce qu'ils montrent
// sur l'iPhone doit y être vrai, et leurs liens doivent s'y ouvrir.

import { readFileSync } from "node:fs";
import { renderToStaticMarkup } from "react-dom/server";
import { afterAll, beforeAll, describe, expect, it, vi } from "vitest";

describe("les panneaux partagés, sur l'iPhone", () => {
  beforeAll(() => {
    vi.resetModules();
    vi.stubGlobal("navigator", { userAgent: "Mozilla/5.0 (iPhone; CPU iPhone OS 26_5)", language: "fr-FR" });
  });
  afterAll(() => vi.unstubAllGlobals());

  it("le stockage n'offre ni dossier à ouvrir, ni la phrase du Mac sur les photos", async () => {
    const { StockageView } = await import("./StockageView");
    const { setLangue, t } = await import("./i18n");
    setLangue("fr");
    const vu = renderToStaticMarkup(<StockageView ouvertId={null} onSupprime={() => {}} onClose={() => {}} />);
    expect(vu).not.toContain(t("stockage.ouvrir.dossier"));
    expect(vu).not.toContain("reste intact");
    expect(vu).toContain("onglet Albums");
  });

  it("les liens web passent par Safari dans l'app, jamais par un processus", () => {
    const rust = readFileSync("src-tauri/src/lib.rs", "utf8").replace(/\r\n/g, "\n");
    const [, ios] = rust.split('#[cfg(target_os = "ios")]\nfn navigateur(');
    const corps = ios.slice(0, ios.indexOf("\n}\n"));
    expect(corps).toContain("PhotosIos");
    expect(corps).not.toContain("Command::new");
  });

  it("leurs boutons font 44 points et leur texte suit le réglage du système", () => {
    const css = readFileSync("src/styles.css", "utf8");
    const bloc = (sel: string) => css.slice(css.indexOf(sel), css.indexOf("}", css.indexOf(sel)));
    const panneaux = ".iphone :is(.stockage-panel, .signaler-panel, .apropos-panel)";
    expect(bloc(`${panneaux} button {`)).toContain("min-height: 44px");
    expect(bloc(`${panneaux} {`)).toMatch(/--fs-13: [\d.]+rem/);
  });
});
