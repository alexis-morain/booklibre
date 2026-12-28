#!/usr/bin/env node
// Les mêmes gestes, à la souris et au clavier sur l'écran d'ordinateur puis au
// doigt sur celui de l'iPhone : les deux `album.json` sont identiques à l'octet.
//
//   BOOKLIBRE_ALBUM=<copie jetable> npm run dev    # dans crates/booklibre-app
//   BOOKLIBRE_ALBUM=<la même> CHROME=… node scripts/iphone-identite-cdp.mjs
//
// **Il écrit dans l'album**, puis le rend comme il l'a trouvé.

import { copyFileSync, readFileSync, rmSync } from "node:fs";
import { join } from "node:path";
import {
  attendre, bouton, capturer, cdp, epreuves, juge, jusqua, lire, ouvrirIphone, q, toucher, URL_APP,
} from "./cdp-iphone.mjs";

const dossier = process.env.BOOKLIBRE_ALBUM;
if (!dossier) throw new Error("BOOKLIBRE_ALBUM : le dossier de la copie jetable");
const fichier = join(dossier, "album.json");
const depart = fichier + ".avant-identite";
copyFileSync(fichier, depart);
const lu = () => JSON.parse(readFileSync(fichier, "utf8"));

// La première planche à trois photos au moins, suivie d'une planche à photos ; à
// deux photos si l'album n'en a pas de plus fournie.
const album = lu();
const P = [3, 2].map((n) => album.spreads.findIndex((s, i) => i > 0 && s.slots.length >= n)).find((i) => i > 0) ?? -1;
if (P < 0) throw new Error("aucune planche à deux photos");

const pret = async (sel) => {
  await jusqua(`!!${sel}`, sel);
  await attendre(800);
};
const ecrit = async () => {
  // Attendre l'écriture elle-même, puis qu'elle se taise.
  let vu = readFileSync(depart, "utf8");
  for (let k = 0, calme = 0; k < 100 && calme < 8; k++) {
    await attendre(300);
    const lu = readFileSync(fichier, "utf8");
    calme = lu === vu ? calme + (lu === readFileSync(depart, "utf8") ? 0 : 1) : 0;
    vu = lu;
  }
  return vu;
};
const neuf = async () => {
  await lire(`sessionStorage.clear()`).catch(() => {});
  await cdp("Page.navigate", { url: "about:blank" });
  await attendre(1500);
  copyFileSync(depart, fichier);
};

// ---- l'ordinateur ----------------------------------------------------------
const TOUCHES = { Backspace: 8, ArrowRight: 39 };
const touche = async (key, modifiers = 0) => {
  const text = key.length === 1 ? key : undefined;
  const base = { key, modifiers, windowsVirtualKeyCode: TOUCHES[key] ?? key.toUpperCase().charCodeAt(0) };
  await cdp("Input.dispatchKeyEvent", { type: "keyDown", text, ...base });
  await cdp("Input.dispatchKeyEvent", { type: "keyUp", ...base });
  await attendre(700);
};
const souris = (type, [x, y]) =>
  cdp("Input.dispatchMouseEvent", { type, x, y, button: "left", buttons: type === "mouseReleased" ? 0 : 1, clickCount: 1 });
const centre = (i) =>
  lire(`(()=>{const p=[...document.querySelectorAll(".scene-proxy")].filter(e=>/photo/i.test(e.getAttribute("aria-label")))[${i}];
    const r=p.getBoundingClientRect();return [r.x+r.width/2,r.y+r.height/2]})()`);
const cliquer = async (c) => {
  await souris("mousePressed", c);
  await souris("mouseReleased", c);
  await attendre(500);
};
const ordinateur = async (nom, geste) => {
  const qui = "ordinateur";
  await neuf();
  await cdp("Emulation.setTouchEmulationEnabled", { enabled: false });
  await cdp("Emulation.setUserAgentOverride", {
    userAgent: "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15",
    acceptLanguage: "fr-FR",
  });
  await cdp("Emulation.setDeviceMetricsOverride", { width: 1500, height: 950, deviceScaleFactor: 1, mobile: false });
  await cdp("Page.navigate", { url: URL_APP });
  // La première planche n'a pas toujours de photo.
  await pret(bouton("Exporter le PDF"));
  // De la couverture ou de la première planche, jusqu'à la nôtre.
  for (let i = 0; i < P + 1; i++) {
    const srcs = await lire(`[...document.querySelectorAll(".scene-proxy")].filter(e=>/photo/i.test(e.getAttribute("aria-label"))).length`);
    if (srcs === album.spreads[P].slots.length) break;
    await touche("ArrowRight");
  }
  await capturer(`${nom}-${qui}-avant`);
  await geste();
  await capturer(`${nom}-${qui}-apres`);
  return ecrit();
};

// ---- l'iPhone --------------------------------------------------------------
const cases = `document.querySelectorAll(".iphone-retouche-case")`;
const iphone = async (nom, geste) => {
  const qui = "iphone";
  await neuf();
  await ouvrirIphone();
  await pret(q(".iphone-album-tete"));
  await capturer(`${nom}-iphone-fiche`);
  await toucher(bouton("Retoucher"));
  await pret(q(".iphone-retouche-planche canvas"));
  while ((await lire(`JSON.parse(sessionStorage.getItem("iphone.retouche")).endroit.planche`)) < P)
    await toucher(bouton("Planche suivante"));
  await capturer(`${nom}-${qui}-avant`);
  await geste();
  await capturer(`${nom}-${qui}-apres`);
  return ecrit();
};
const plus = (debut) =>
  `[...document.querySelectorAll(".iphone-menu button")].find(b=>b.textContent.startsWith(${JSON.stringify(debut)}))`;

const GESTES = {
  permuter: [
    async () => {
      const [a, b] = [await centre(0), await centre(1)];
      await souris("mousePressed", a);
      for (let k = 1; k <= 8; k++) {
        await cdp("Input.dispatchMouseEvent", { type: "mouseMoved", x: a[0] + ((b[0] - a[0]) * k) / 8, y: a[1] + ((b[1] - a[1]) * k) / 8, button: "left", buttons: 1 });
        await attendre(30);
      }
      await attendre(600);
      await souris("mouseReleased", b);
    },
    async () => {
      await toucher(`${cases}[0]`);
      await toucher(bouton("Permuter"));
      await toucher(`${cases}[1]`);
    },
  ],
  recadrer: [
    async () => {
      await cliquer(await centre(0));
      await touche("+");
    },
    async () => {
      await toucher(`${cases}[0]`);
      await toucher(bouton("Recadrer"));
      await pret(`${q(".iphone-recadrage-case .dedans img")}?.style.width`);
      await lire(`${q(".iphone-recadrage-zoom")}.focus()`);
      await touche("ArrowRight");
      await toucher(bouton("OK"));
    },
  ],
  disposition: [
    async () => touche("g"),
    async () => {
      await toucher(bouton("Disposition"));
      await pret(q(".iphone-dispositions button.prise"));
      await toucher(`(()=>{const l=[...document.querySelectorAll(".iphone-dispositions button")];
        return l[(l.findIndex(b=>b.className==="prise")+1)%l.length]})()`);
    },
  ],
  deplacer: [
    async () => {
      await cliquer(await centre(0));
      await touche("ArrowRight", 4 | 8);
    },
    async () => {
      await toucher(`${cases}[0]`);
      await toucher(bouton("Plus"));
      await toucher(plus(`Déplacer vers la planche ${P + 2}`));
    },
  ],
  remplacer: [
    async () => {
      await cliquer(await centre(0));
      await cliquer(
        await lire(`(()=>{const e=${bouton("Remplacer")};e.scrollIntoView({block:"center"});
          const r=e.getBoundingClientRect();return [r.x+r.width/2,r.y+r.height/2]})()`),
      );
      await pret(q(".choix-option"));
      await lire(`${q(".choix-option")}.click()`);
    },
    async () => {
      await toucher(`${cases}[0]`);
      await toucher(bouton("Plus"));
      await toucher(plus("Remplacer"));
      await pret(q(".iphone-reserve button"));
      await toucher(q(".iphone-reserve button"));
    },
  ],
  allure: [
    async () => {
      await cliquer(await centre(0));
      await pret(q(".habit-formes"));
      await lire(`${q('.habit-forme[aria-label="Arche"]')}.click()`);
      await attendre(500);
      // Deux demi-crans au clavier : un cran du doigt.
      for (const i of [0, 1]) {
        await lire(`document.querySelectorAll(".habit-bloc input[type=range]")[${i}].focus()`);
        await touche("ArrowRight");
        await touche("ArrowRight");
      }
    },
    async () => {
      await toucher(`${cases}[0]`);
      await toucher(bouton("Plus"));
      await toucher(plus("Forme"));
      for (const nom of ["Arche", "Pencher vers la droite", "Bord plus large"])
        await toucher(q(`[role=dialog] button[aria-label="${nom}"]`));
    },
  ],
  retirer: [
    async () => {
      await cliquer(await centre(0));
      await touche("Backspace");
    },
    async () => {
      await toucher(`${cases}[0]`);
      await toucher(bouton("Plus"));
      await toucher(plus("Retirer"));
    },
  ],
};

try {
  await cdp("Page.enable");
  const origine = readFileSync(depart, "utf8");
  for (const [nom, [mac, tel]] of Object.entries(GESTES)) {
    const a = await ordinateur(nom, mac);
    const b = await iphone(nom, tel);
    juge(`${nom} : l'ordinateur a écrit`, a !== origine && JSON.stringify(JSON.parse(a)) !== JSON.stringify(album));
    const [x, y] = [JSON.parse(a), JSON.parse(b)];
    juge(`${nom} : identique à l'octet`, a === b, [x.spreads.slice(P, P + 2), y.spreads.slice(P, P + 2)]);
  }
} finally {
  copyFileSync(depart, fichier);
  rmSync(depart);
}
for (const e of epreuves) console.log(e.ok ? "ok" : "ÉCHEC", e.nom);
process.exit(epreuves.every((e) => e.ok) ? 0 : 1);
