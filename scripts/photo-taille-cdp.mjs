#!/usr/bin/env node
// Rétrécir et déplacer une photo dans sa case, à la souris puis au doigt, sur
// une planche et sur les deux couvertures.
//
//   BOOKLIBRE_ALBUM=<copie jetable> npx vite --port <libre>   # crates/booklibre-app
//   BOOKLIBRE_URL=http://localhost:<libre>/ CHROME=<binaire> \
//     node scripts/photo-taille-cdp.mjs [captures/]
//
// **Il écrit dans l'album** : une copie jetable, dont la première planche tient
// deux photos et la couverture une photo devant et une au dos. Chromium n'est
// pas WebKit : l'appareil reste à essayer.

import { readFileSync } from "node:fs";
import {
  attendre,
  bouton,
  capturer,
  cdp,
  doigt,
  epreuves,
  juge,
  jusqua,
  lire,
  ouvrirIphone,
  q,
  toucher,
  URL_APP,
} from "./cdp-iphone.mjs";

const ALBUM = process.env.BOOKLIBRE_ALBUM;
const album = () => JSON.parse(readFileSync(`${ALBUM}/album.json`, "utf8"));
/** L'album s'écrit seul, un instant après le geste. */
const ecrit = async (dit, f) => {
  let v;
  for (let i = 0; i < 40; i++) {
    v = f(album());
    if (v.ok) break;
    await attendre(200);
  }
  juge(dit, v.ok, v.vu);
  return v.vu;
};
const boite = (sel) =>
  lire(`(()=>{const r=(${sel}).getBoundingClientRect();return {x:r.x,y:r.y,w:r.width,h:r.height,cx:r.x+r.width/2,cy:r.y+r.height/2}})()`);
const souris = (type, x, y, plus = {}) =>
  cdp("Input.dispatchMouseEvent", { type, x, y, button: "left", clickCount: 1, buttons: type === "mouseReleased" ? 0 : 1, ...plus });
const glisser = async (x, y, dx, dy) => {
  await cdp("Input.dispatchMouseEvent", { type: "mouseMoved", x, y });
  await souris("mousePressed", x, y);
  for (let k = 1; k <= 8; k++) {
    await souris("mouseMoved", x + (dx * k) / 8, y + (dy * k) / 8);
    await attendre(16);
  }
  await souris("mouseReleased", x + dx, y + dy);
  await attendre(350);
};
const cliquer = async (sel) => {
  const b = await boite(sel);
  await souris("mousePressed", b.cx, b.cy);
  await souris("mouseReleased", b.cx, b.cy);
  await attendre(500);
};
const touche = async (key, code, vk, modifiers = 0) => {
  for (const type of ["keyDown", "keyUp"])
    await cdp("Input.dispatchKeyEvent", { type, key, code, windowsVirtualKeyCode: vk, modifiers });
  await attendre(300);
};
const annuler = () => touche("z", "KeyZ", 90, 4);
const prise = (k, dans = "") => q(`${dans} .cadre-prise-${k}`);
const regler = (sel, v) =>
  lire(`(()=>{const e=${sel};Object.getOwnPropertyDescriptor(HTMLInputElement.prototype,"value").set.call(e,"${v}");
    e.dispatchEvent(new Event("input",{bubbles:true}))})()`);
const cadre = (i, s) => (a) => a.spreads[i].slots[s].cadre;
const proche = (c, d) => !!c && c.every((v, i) => Math.abs(v - d[i]) < 0.02);

// ---- à la souris -------------------------------------------------------------
await cdp("Page.enable");
await cdp("Emulation.setDeviceMetricsOverride", { width: 1440, height: 900, deviceScaleFactor: 2, mobile: false });
await cdp("Emulation.setUserAgentOverride", { userAgent: "Mozilla/5.0 (Macintosh) AppleWebKit/605.1.15", acceptLanguage: "fr-FR" });
await cdp("Page.navigate", { url: URL_APP });
await jusqua(`!!${q(".paper, .cover, .table, .planche")}`, "l'album");
await attendre(1500);
await capturer("00 ouverture");

await cliquer(`document.querySelectorAll(".ruler-tick")[1]`);
await jusqua(`document.querySelectorAll(".paper .slot").length===2`, "la planche à deux photos");
const photo = (i) => `document.querySelectorAll(".paper .slot")[${i}]`;
await cliquer(photo(0));
await jusqua(`!!${prise("bd")}`, "les quatre coins");
juge("quatre coins, pas de poignée sur une photo pleine", (await lire(`document.querySelectorAll(".cadre-prise").length`)) === 4);
await capturer("01 planche choisie");
const pleine = await boite(photo(0));
let p = await boite(prise("bd"));
await glisser(p.cx, p.cy, -pleine.w * 0.4, -pleine.h * 0.4);
let c = await ecrit("un coin rétrécit, le coin opposé reste", (a) => {
  const v = cadre(1, 0)(a);
  return { vu: v, ok: proche(v, [0, 0, 0.6, 0.6]) && v[2] === v[3] };
});
await capturer("02 planche retrecie");
const d = await boite(q(".cadre-deplacer"));
await glisser(d.cx, d.cy, pleine.w * 0.19, pleine.h * 0.1);
c = await ecrit("la poignée déplace, l'aimant prend le centre en largeur", (a) => {
  const v = cadre(1, 0)(a);
  return { vu: v, ok: !!v && v[0] === 0.2 && Math.abs(v[1] - 0.1) < 0.02 };
});
await capturer("03 planche deplacee");

// Glisser la photo rétrécie la recadre encore, sans toucher à sa place.
const avant = album().spreads[1].slots[0];
await lire(`document.activeElement?.blur()`);
let f = await boite(q(".cadre-photo"));
await cdp("Input.dispatchMouseEvent", { type: "mouseWheel", x: f.cx, y: f.cy, deltaX: 0, deltaY: -200 });
await attendre(700);
await glisser(f.cx, f.cy, 30, 20);
await ecrit("glisser la photo recadre encore, à la même place", (a) => {
  const v = a.spreads[1].slots[0];
  return { vu: v, ok: v.zoom > 1 && String(v.focal) !== String(avant.focal) && String(v.cadre) === String(avant.cadre) };
});
await annuler();
await annuler();
await annuler();
await ecrit("⌘Z défait un geste par pas", (a) => ({ vu: a.spreads[1].slots[0], ok: proche(cadre(1, 0)(a), [0, 0, 0.6, 0.6]) }));
await annuler();
await ecrit("⌘Z rend la photo pleine, clé absente", (a) => ({ vu: a.spreads[1].slots[0], ok: !("cadre" in a.spreads[1].slots[0]) }));

// La glissière et le bouton du panneau.
if (!(await lire(`!!${q(".cadre-prise")}`))) await cliquer(photo(0));
await capturer("03b avant glissiere");
await regler(q(".props .cadre-taille input"), 50);
await ecrit("la glissière rétrécit autour du centre", (a) => ({ vu: cadre(1, 0)(a), ok: proche(cadre(1, 0)(a), [0.25, 0.25, 0.5, 0.5]) }));
await lire(`${q(".cadre-deplacer")}.focus()`);
const planche = await lire(`[...document.querySelectorAll(".ruler-tick")].findIndex(e=>e.classList.contains("current"))`);
await touche("ArrowRight", "ArrowRight", 39);
await ecrit("la flèche déplace d'un pas", (a) => ({ vu: cadre(1, 0)(a), ok: proche(cadre(1, 0)(a), [0.26, 0.25, 0.5, 0.5]) && cadre(1, 0)(a)[0] === 0.26 }));
juge("et ne tourne pas la page", planche === (await lire(`[...document.querySelectorAll(".ruler-tick")].findIndex(e=>e.classList.contains("current"))`)));
await capturer("04 planche glissiere");
await cliquer(bouton("Taille d’origine"));
await ecrit("« Taille d'origine » rend la case entière", (a) => ({ vu: cadre(1, 0)(a), ok: !cadre(1, 0)(a) }));

// Une photo penchée : la main suit la case, pas l'écran.
await cliquer(`document.querySelectorAll(".ruler-tick")[2]`);
await attendre(700);
await cliquer(photo(0));
p = await boite(prise("bd"));
const o = await boite(prise("hg"));
await glisser(p.cx, p.cy, (o.cx - p.cx) * 0.4, (o.cy - p.cy) * 0.4);
await ecrit("case penchée : même geste", (a) => ({ vu: [a.spreads[2].template, cadre(2, 0)(a)], ok: proche(cadre(2, 0)(a), [0, 0, 0.6, 0.6]) }));
const o2 = await boite(prise("hg"));
juge("case penchée : le coin opposé n'a pas bougé", Math.hypot(o2.cx - o.cx, o2.cy - o.cy) < 2, [o, o2]);
await capturer("05 carnet retreci");

// ---- la couverture, à la souris -----------------------------------------------
await cliquer(q(".ruler-cover"));
await jusqua(`!!${prise("bd", ".cover-front")}`, "les coins de la première");
await attendre(500);
await capturer("06 couverture");
const face = await boite(q(".cover-front"));
p = await boite(prise("bg", ".cover-front"));
await glisser(p.cx, p.cy, face.w * 0.4, -face.h * 0.4);
await ecrit("première : un coin rétrécit", (a) => ({ vu: a.cover.photo, ok: proche(a.cover.photo.cadre, [0.4, 0, 0.6, 0.6]) }));
juge("première : le titre passe à l'encre du papier", await lire(`${q(".cover-title-input")}.classList.contains("hors-photo")`));
const dc = await boite(q(".cover-front .cadre-deplacer"));
await glisser(dc.cx, dc.cy, -face.w * 0.19, face.h * 0.1);
await ecrit("première : la poignée déplace", (a) => ({ vu: a.cover.photo.cadre, ok: a.cover.photo.cadre[0] === 0.2 && a.cover.photo.cadre[1] > 0.05 }));
const dos = await boite(q(".cover-back-cadre"));
p = await boite(prise("bd", ".cover-back"));
await glisser(p.cx, p.cy, -dos.w * 0.3, -dos.h * 0.3);
await ecrit("quatrième : un coin rétrécit", (a) => ({ vu: a.cover.back_photo.photo, ok: proche(a.cover.back_photo.photo.cadre, [0, 0, 0.7, 0.7]) }));
await capturer("07 couverture retrecie");
await cdp("Input.dispatchMouseEvent", { type: "mouseMoved", x: 5, y: 5 });
await attendre(400);
await capturer("08 couverture au repos");
await cliquer(`[...document.querySelectorAll(".lateral-item")].find((e) => /^Planches/.test(e.textContent))`);
await attendre(900);
await capturer("09 vignettes");

// ---- au doigt --------------------------------------------------------------------
const tirer = async (x, y, dx, dy, fin = "touchEnd") => {
  await doigt("touchStart", [[x, y]]);
  for (let k = 1; k <= 8; k++) {
    await doigt("touchMove", [[x + (dx * k) / 8, y + (dy * k) / 8]]);
    await attendre(16);
  }
  await doigt(fin, []);
  await attendre(250);
};
await cdp("Page.navigate", { url: "about:blank" });
await ouvrirIphone();
await jusqua(`!!${q(".iphone-album-tete")}`, "la fiche");
await attendre(1000);
await toucher(bouton("Retoucher"));
await jusqua(`!!${q(".iphone-retouche-planche canvas")}`, "la planche");
for (let i = 0; i < 12 && (await lire(`document.querySelectorAll(".iphone-retouche-case").length`)) < 2; i++)
  await toucher(bouton("Planche suivante"));
await toucher(`document.querySelectorAll(".iphone-retouche-case")[0]`);
await toucher(bouton("Recadrer"));
await jusqua(`!!${q(".iphone-recadrage-case .dedans img")}?.style.width`, "la photo à recadrer");
await capturer("10 iphone recadrer");
const petites = await lire(`[...document.querySelectorAll(".cadre-prise,.iphone-recadrage-bas button,.iphone-recadrage-bas input")]
  .map(b=>[b.className,b.getBoundingClientRect()]).filter(([,r])=>r.width<43.5||r.height<43.5).map(([c,r])=>[c,r.width,r.height])`);
juge("iphone : 44 points partout", petites.length === 0, petites);
const dit = () => lire(`+${q(".iphone-recadrage-bas input")}.value`);
const zoom = () => lire(`+${q(".iphone-recadrage-zoom")}.value`);
const entiere = await boite(q(".iphone-recadrage-case"));
p = await boite(prise("bd"));
await tirer(p.cx, p.cy, -entiere.w * 0.4, -entiere.h * 0.4);
juge("iphone : un coin rétrécit", Math.abs((await dit()) - 60) <= 2, await dit());
juge("iphone : sans recadrer", (await zoom()) === 100, await zoom());
await capturer("11 iphone retrecie");
p = await boite(prise("bd"));
await tirer(p.cx, p.cy, 40, 40, "touchCancel");
juge("iphone : un geste coupé n'a pas eu lieu", Math.abs((await dit()) - 60) <= 2, await dit());
f = await boite(q(".iphone-recadrage-case"));
await doigt("touchStart", [[f.cx - 20, f.cy], [f.cx + 20, f.cy]]);
for (let k = 1; k <= 6; k++) await doigt("touchMove", [[f.cx - 20 - k * 4, f.cy], [f.cx + 20 + k * 4, f.cy]]);
await doigt("touchEnd", []);
await attendre(250);
juge("iphone : pincer agrandit encore la photo, pas son cadre", (await zoom()) > 150 && Math.abs((await dit()) - 60) <= 2, [await zoom(), await dit()]);
const di = await boite(q(".cadre-deplacer"));
await tirer(di.cx, di.cy, entiere.w * 0.19, entiere.h * 0.19);
await capturer("12 iphone deplacee");
juge("iphone : rien d'écrit avant OK", !cadre(1, 0)(album()));
await toucher(bouton("OK"));
await ecrit("iphone : OK écrit la place et le cadrage", (a) => ({ vu: a.spreads[1].slots[0], ok: proche(cadre(1, 0)(a), [0.2, 0.2, 0.6, 0.6]) && a.spreads[1].slots[0].zoom > 1.5 }));
await capturer("13 iphone planche");
await toucher(bouton("Annuler"));
await ecrit("iphone : un seul pas d'annulation", (a) => ({ vu: a.spreads[1].slots[0], ok: !cadre(1, 0)(a) && !(a.spreads[1].slots[0].zoom > 1) }));

// La couverture, au doigt.
if (process.env.EXPLORER) console.log(await lire(process.env.EXPLORER));
for (let i = 0; i < 12 && !(await lire(`!!${q(".iphone-couv-table")}`)); i++)
  await toucher(`[...document.querySelectorAll("button")].find(b=>/^(Planche précédente|Couverture)$/.test(b.getAttribute("aria-label")??b.textContent.trim()))`);
await capturer("14 iphone couverture");
const recadrages = `[...document.querySelectorAll("button")].filter(b=>/Recadrer/.test(b.textContent))`;
for (const [i, nom] of ["première", "quatrième"].entries()) {
  await toucher(`${recadrages}[${i}]`);
  await jusqua(`!!${q(".iphone-recadrage-case .dedans img")}?.style.width`, "la photo de couverture");
  const e = await boite(q(".iphone-recadrage-bas input"));
  const v = await dit();
  await regler(q(".iphone-recadrage-bas input"), v === 50 ? 60 : 50);
  await attendre(300);
  await capturer(`15 iphone ${i}`);
  juge(`iphone, ${nom} : la glissière règle`, (await dit()) !== v && e.h >= 43.5, [v, await dit()]);
  await toucher(bouton("OK"));
  await ecrit(`iphone, ${nom} : OK écrit`, (a) => {
    const s = i === 0 ? a.cover.photo : a.cover.back_photo.photo;
    return { vu: s, ok: Math.abs(Math.max(s.cadre?.[2] ?? 1, s.cadre?.[3] ?? 1) - (v === 50 ? 0.6 : 0.5)) < 0.01 };
  });
  await capturer(`16 iphone couverture ${i}`);
}

const rates = epreuves.filter((e) => !e.ok);
console.log(JSON.stringify({ passees: epreuves.length - rates.length, rates }, null, 1));
process.exit(rates.length ? 1 : 0);
