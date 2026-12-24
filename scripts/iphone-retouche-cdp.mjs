#!/usr/bin/env node
// La retouche au doigt (i4b), de bout en bout : chaque geste fait, annulé,
// rétabli, la page tuée puis reprise.
//
//   BOOKLIBRE_ALBUM=<copie jetable> npm run dev    # dans crates/booklibre-app
//   CHROME=<binaire Chromium> node scripts/iphone-retouche-cdp.mjs [captures/]
//
// **Il écrit dans l'album** : une copie jetable, jamais un vrai. Il ne remplace
// pas l'appareil : Chromium n'est pas WebKit, et le doigt se juge au doigt.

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
} from "./cdp-iphone.mjs";

const cases = `document.querySelectorAll(".iphone-retouche-case")`;
const photo = (i) => `${cases}[${i}]`;
const pasDe = () =>
  lire(`[...document.querySelectorAll(".iphone-nav-pas button")].map(b=>b.disabled?null:b.getAttribute("aria-label"))`);
/** Ce que l'écran montre : le nombre de photos et leurs vignettes. */
const vues = () => lire(`${q(".iphone-lignes")}?.innerText ?? ""`);
const ici = () => lire(`JSON.parse(sessionStorage.getItem("iphone.retouche")||"null")?.endroit`);
const bandeau = () => lire(`${q(".iphone-bandeau-corps > span")}?.textContent ?? null`);
const deborde = () =>
  lire(`[...document.querySelectorAll(".iphone-retouche *,.iphone-recadrage button")].filter(e=>{
    if(e.closest(".iphone-ruban,.sr-seul,.iphone-recadrage-pas,.iphone-recadrage-case"))return false;
    const r=e.getBoundingClientRect();return r.width&&(r.left<-1||r.right>innerWidth+1)})
    .map(e=>e.tagName+"."+(e.className.baseVal??e.className)).slice(0,6)`);
const petites = () =>
  lire(`[...document.querySelectorAll("button")].filter(b=>{const r=b.getBoundingClientRect();
    return r.width>1&&!b.closest(".iphone-recadrage-pas")&&!b.matches(".iphone-retouche-case")&&(r.width<43.5||r.height<43.5)})
    .map(b=>b.textContent+" "+b.className)`);
const voir = async (nom) => {
  await attendre(500);
  await capturer(nom);
  const [d, p] = [await deborde(), await petites()];
  juge(`${nom} : rien ne déborde`, d.length === 0, d);
  juge(`${nom} : 44 points partout`, p.length === 0, p);
};

await cdp("Page.enable");
await ouvrirIphone();
await jusqua(`!!${q(".iphone-album-tete")}`, "la fiche");
await attendre(1000);
await voir("0 fiche");
await toucher(bouton("Retoucher"));
await jusqua(`!!${q(".iphone-retouche-planche canvas")}`, "la planche");
// Une planche à deux photos au moins.
for (let i = 0; i < 12 && (await lire(`${cases}.length`)) < 2; i++) await toucher(bouton("Planche suivante"));
await voir("1 planche");
await toucher(photo(0));
juge("toucher choisit", (await lire(`${photo(0)}.getAttribute("aria-pressed")`)) === "true");
await voir("2 choisie");

// ---- permuter --------------------------------------------------------------
await toucher(bouton("Permuter"));
await voir("3 permuter");
await toucher(photo(1));
juge("permuter le dit", (await bandeau()) === "Photos permutées.", await bandeau());
juge("permuter se nomme", (await pasDe())[0] === "Annuler : Permuter les photos", await pasDe());
await voir("4 bandeau");
await toucher(bouton("Annuler"));
juge("annuler, puis rétablir offert", (await pasDe())[1] === "Rétablir : Permuter les photos", await pasDe());
await toucher(bouton("Rétablir"));
juge("rétabli", (await pasDe())[0] === "Annuler : Permuter les photos", await pasDe());

// ---- glisser une photo sur une autre ---------------------------------------
{
  const c = (i) => lire(`(()=>{const r=${photo(i)}.getBoundingClientRect();return [r.x+r.width/2,r.y+r.height/2]})()`);
  const [a, b] = [await c(0), await c(1)];
  await doigt("touchStart", [a]);
  for (let k = 1; k <= 10; k++) {
    await doigt("touchMove", [[a[0] + ((b[0] - a[0]) * k) / 10, a[1] + ((b[1] - a[1]) * k) / 10]]);
    await attendre(16);
    if (k === 7) await capturer("5 en vol");
  }
  await doigt("touchEnd", []);
  await attendre(400);
  juge("glisser permute", (await bandeau()) === "Photos permutées.", await bandeau());
  await toucher(bouton("Annuler"));
}

// ---- recadrer --------------------------------------------------------------
await toucher(photo(0));
await toucher(bouton("Recadrer"));
await jusqua(`!!${q(".iphone-recadrage-case .dedans img")}?.style.width`, "la photo à recadrer");
await voir("6 recadrer");
{
  const [x, y] = await lire(`(()=>{const r=${q(".iphone-recadrage-case")}.getBoundingClientRect();return [r.x+r.width/2,r.y+r.height/2]})()`);
  await doigt("touchStart", [[x - 30, y], [x + 30, y]]);
  for (let k = 1; k <= 8; k++) await doigt("touchMove", [[x - 30 - k * 5, y], [x + 30 + k * 5, y]]);
  await doigt("touchEnd", []);
  const zoom = () => lire(`+${q(".iphone-recadrage-zoom")}.value`);
  const z = await zoom();
  juge("pincer agrandit", z > 150, z);
  // Un geste coupé rend le cadre d'avant.
  await doigt("touchStart", [[x - 30, y], [x + 30, y]]);
  await doigt("touchMove", [[x - 90, y], [x + 90, y]]);
  await doigt("touchCancel", []);
  await attendre(200);
  juge("un geste coupé n'a pas eu lieu", Math.abs((await zoom()) - z) < 1, [z, await zoom()]);
}
await voir("7 recadree");
await toucher(bouton("OK"));
juge("recadrer se nomme", (await pasDe())[0] === "Annuler : Recadrer la photo", await pasDe());

// ---- disposition -----------------------------------------------------------
await toucher(bouton("Disposition"));
await jusqua(`!!${q(".iphone-dispositions")}`, "les dispositions");
await voir("8 disposition");
if (await lire(`!!${q(".iphone-dispositions button:not(.prise)")}`)) {
  await toucher(q(".iphone-dispositions button:not(.prise)"));
  juge("disposition se nomme", (await pasDe())[0] === "Annuler : Changer la disposition", await pasDe());
  await voir("9 disposition changee");
}
await toucher(bouton("Fermer"));

// ---- appui long, remplacer, déplacer, retirer ------------------------------
{
  const c = await lire(`(()=>{const r=${photo(0)}.getBoundingClientRect();return [r.x+r.width/2,r.y+r.height/2]})()`);
  await doigt("touchStart", [c]);
  await attendre(700);
  await doigt("touchEnd", []);
  await attendre(400);
}
juge("l'appui long ouvre le menu", await lire(`!!${q(".iphone-menu")}`));
await voir("10 menu");
await toucher(bouton("Remplacer…"));
await jusqua(`!!${q(".iphone-reserve button")}`, "les photos disponibles");
await attendre(1500);
await voir("11 remplacer");
if (await lire(`!!${q(".iphone-reserve button")}`)) {
  await toucher(q(".iphone-reserve button"));
  juge("remplacer se nomme", (await pasDe())[0] === "Annuler : Remplacer la photo", await pasDe());
} else await toucher(bouton("Fermer"));

// ---- permuter avec une autre planche ---------------------------------------
if (!(await ici()).cell && (await ici()).cell !== 0) await toucher(photo(0));
{
  const avant = await ici();
  await toucher(bouton("Permuter"));
  await toucher(`document.querySelectorAll(".iphone-ruban button")[${avant.planche + 1}]`);
  for (let v = avant.planche + 1; (await lire(`${cases}.length`)) === 0; v++)
    await toucher(`document.querySelectorAll(".iphone-ruban button")[${v + 1}]`);
  await voir("12 autre planche");
  await toucher(photo(0));
  juge("permuter d'une planche à l'autre", (await bandeau()) === "Photos permutées.", await bandeau());
  juge("on suit la photo", (await ici()).planche !== avant.planche, [avant, await ici()]);
}

// ---- la page tuée ----------------------------------------------------------
const lignes = await vues();
await toucher(bouton("Permuter"));
const avantMort = await ici();
await attendre(4000);
await lire(`window.vieille=1`);
await cdp("Page.reload");
await jusqua(`!window.vieille`, "une page neuve");
await jusqua(`!!${q(".iphone-retouche-planche canvas")}`, "la retouche reprise");
juge("la planche et l'outil reviennent", JSON.stringify(await ici()) === JSON.stringify(avantMort), [avantMort, await ici()]);
await voir("13 reprise");
await toucher(bouton("Arrêter"));
for (let i = 0; i < 100 && (await vues()).slice(0, 60) !== lignes.slice(0, 60); i++) await attendre(200);
juge("aucun geste terminé perdu", (await vues()).slice(0, 60) === lignes.slice(0, 60), [lignes, await vues()]);

await toucher(bouton("Plus"));
const retirer = `[...document.querySelectorAll(".iphone-menu button")].find(b=>b.textContent.startsWith("Retirer"))`;
await toucher(retirer);
juge("retirer se nomme", (await pasDe())[0] === "Annuler : Retirer la photo", await pasDe());
await voir("14 retiree");
await toucher(bouton("Annuler"));
await toucher(bouton("OK"));
juge("OK rend la fiche", await lire(`!!${q(".iphone-album-tete")}`));

console.log(JSON.stringify(epreuves.map((e) => [e.ok ? "ok" : "ÉCHEC", e.nom]), null, 0).replaceAll("],[", "]\n["));
process.exit(epreuves.every((e) => e.ok) ? 0 : 1);
