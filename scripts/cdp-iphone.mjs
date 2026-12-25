// Un Chromium sans fenêtre, réglé en iPhone 16, piloté en CDP et sans
// dépendance : ce que partagent les épreuves des écrans de l'iPhone
// (`iphone-rotation-cdp.mjs`, `iphone-retouche-cdp.mjs`).

import { spawn } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

export const URL_APP = process.env.BOOKLIBRE_URL ?? "http://localhost:1420/";
const CHROME =
  process.env.CHROME ?? "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome";
export const CAPTURES = process.argv[2];
const PORT = Number(process.env.CDP_PORT ?? 9347);

export const attendre = (ms) => new Promise((r) => setTimeout(r, ms));
export const epreuves = [];
export const juge = (nom, ok, detail) => {
  epreuves.push({ nom, ok: !!ok, detail });
  if (!ok) console.error("ÉCHEC", nom, JSON.stringify(detail));
};

// ---- le navigateur ---------------------------------------------------------
const profil = mkdtempSync(join(tmpdir(), "booklibre-cdp-"));
const chrome = spawn(
  CHROME,
  [
    "--headless=new",
    `--remote-debugging-port=${PORT}`,
    `--user-data-dir=${profil}`,
    "--no-first-run",
    "--disable-gpu",
    "about:blank",
  ],
  { stdio: "ignore" },
);
process.on("exit", () => {
  chrome.kill("SIGKILL");
  try {
    rmSync(profil, { recursive: true, force: true, maxRetries: 5 });
  } catch {
    // Un fichier encore tenu : le dossier temporaire du système s'en charge.
  }
});

let cible;
for (let i = 0; i < 50 && !cible; i++) {
  await attendre(200);
  const l = await fetch(`http://127.0.0.1:${PORT}/json/list`)
    .then((r) => r.json())
    .catch(() => []);
  cible = l.find((x) => x.type === "page");
}
if (!cible) throw new Error("Chromium ne répond pas : " + CHROME);

const ws = new WebSocket(cible.webSocketDebuggerUrl);
let suite = 0;
const enCours = new Map();
let surRequete = () => {};
ws.addEventListener("message", (e) => {
  const m = JSON.parse(e.data);
  if (m.method === "Fetch.requestPaused") surRequete(m.params);
  // « Quitter la page ? » : iOS ne le demande pas, il tue.
  if (m.method === "Page.javascriptDialogOpening")
    void cdp("Page.handleJavaScriptDialog", { accept: true }).catch(() => {});
  const p = enCours.get(m.id);
  if (!p) return;
  enCours.delete(m.id);
  if (m.error) p.rej(new Error(m.error.message));
  else p.res(m.result);
});
await new Promise((res, rej) => {
  ws.addEventListener("open", res);
  ws.addEventListener("error", rej);
});
export const cdp = (method, params = {}) =>
  new Promise((res, rej) => {
    const id = ++suite;
    enCours.set(id, { res, rej });
    ws.send(JSON.stringify({ id, method, params }));
    setTimeout(() => enCours.delete(id) && rej(new Error(method + " : 30 s " + JSON.stringify(params).slice(0, 300))), 30000);
  });
export const lire = async (expression) => {
  const r = await cdp("Runtime.evaluate", {
    expression,
    returnByValue: true,
    awaitPromise: true,
  });
  if (r.exceptionDetails)
    throw new Error(r.exceptionDetails.exception?.description ?? r.exceptionDetails.text);
  return r.result.value;
};
export const jusqua = async (expression, quoi, s = 60) => {
  for (let i = 0; i < s * 5; i++) {
    if (await lire(expression)) return;
    await attendre(200);
  }
  throw new Error("jamais vu : " + quoi);
};

// ---- l'appareil : un iPhone 16, ses marges sûres dans les trois sens --------
export const SENS = {
  portrait: { l: 393, h: 852, type: "portraitPrimary", angle: 0, haut: 59, bas: 34, cote: 0 },
  gauche: { l: 852, h: 393, type: "landscapePrimary", angle: 90, haut: 0, bas: 21, cote: 59 },
  // Un iPhone SE : ni encoche, ni barre d'accueil.
  petit: { l: 375, h: 667, type: "portraitPrimary", angle: 0, haut: 20, bas: 0, cote: 0 },
  droit: { l: 852, h: 393, type: "landscapeSecondary", angle: 270, haut: 0, bas: 21, cote: 59 },
};
export const tourner = async (nom) => {
  const s = SENS[nom];
  await cdp("Emulation.setSafeAreaInsetsOverride", {
    insets: { top: s.haut, bottom: s.bas, left: s.cote, right: s.cote },
  });
  await cdp("Emulation.setDeviceMetricsOverride", {
    width: s.l,
    height: s.h,
    deviceScaleFactor: 2,
    mobile: true,
    screenOrientation: { type: s.type, angle: s.angle },
  });
  await attendre(700);
};
export const doigt = (type, pts) =>
  cdp("Input.dispatchTouchEvent", {
    type,
    touchPoints: pts.map(([x, y], id) => ({ x, y, id })),
  });
export const toucher = async (sel) => {
  const c = await lire(`(()=>{const e=${sel};e.scrollIntoView({block:"center"});
    const r=e.getBoundingClientRect();return [r.x+r.width/2,r.y+r.height/2]})()`);
  await doigt("touchStart", [c]);
  await doigt("touchEnd", []);
  await attendre(600);
};

export const intercepter = (f) => {
  surRequete = f;
};
export const q = (s) => `document.querySelector(${JSON.stringify(s)})`;
export const bouton = (texte) =>
  `[...document.querySelectorAll("button")].find(b=>b.textContent.trim()===${JSON.stringify(texte)})`;

/** L'image de l'écran, dans le dossier donné au script. */
export const capturer = async (nom) => {
  if (!CAPTURES) return;
  mkdirSync(CAPTURES, { recursive: true });
  const { data } = await cdp("Page.captureScreenshot", { format: "jpeg", quality: 80 });
  writeFileSync(join(CAPTURES, nom.replaceAll(" ", "-") + ".jpg"), Buffer.from(data, "base64"));
};

let corpsPose = null;
/** L'app, comme un iPhone tenu debout l'ouvre. */
export const ouvrirIphone = async ({ sens = "portrait", langue = "fr-FR", corps = 17 } = {}) => {
  // Le corps qu'iOS donne à `-apple-system-body` : 17 d'usine, 28 en AX1,
  // 40 en AX3. Chromium ne connaît pas cette police.
  if (corpsPose) await cdp("Page.removeScriptToEvaluateOnNewDocument", { identifier: corpsPose });
  corpsPose = (
    await cdp("Page.addScriptToEvaluateOnNewDocument", {
      source: `document.addEventListener("DOMContentLoaded",()=>document.documentElement.style.setProperty("font-size","${corps}px","important"))`,
    })
  ).identifier;
  await cdp("Emulation.setUserAgentOverride", {
    userAgent:
      "Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15 Mobile/15E148",
    acceptLanguage: langue,
  });
  await cdp("Emulation.setTouchEmulationEnabled", { enabled: true, maxTouchPoints: 5 });
  await tourner(sens);
  await cdp("Page.navigate", { url: URL_APP });
};
