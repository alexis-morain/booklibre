#!/usr/bin/env node
// La forme, l'inclinaison et le bord d'une photo, au doigt : poser, changer,
// retirer, annuler sans perdre la feuille, retrouver la page qu'iOS a tuée.
// Puis la même feuille en petit iPhone, en très grand texte et en anglais.
//
//   BOOKLIBRE_ALBUM=<copie jetable> CHROME=… node scripts/iphone-habit-cdp.mjs [captures/]
//
// **Il écrit dans l'album**, puis le rend comme il l'a trouvé.

import { copyFileSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import {
  attendre, bouton, capturer, cdp, epreuves, juge, jusqua, lire, mesurer, ouvrirIphone, q, toucher,
} from "./cdp-iphone.mjs";

const fichier = join(process.env.BOOKLIBRE_ALBUM ?? "", "album.json");
const depart = fichier + ".avant-habit";
copyFileSync(fichier, depart);
const P = JSON.parse(readFileSync(depart, "utf8")).spreads.findIndex((s, i) => i > 0 && s.slots.length >= 2);
if (P < 0) throw new Error("aucune planche à deux photos");

const dans = (nom) => q(`[role=dialog] button[aria-label="${nom}"]`);
const dit = () => lire(`[...document.querySelectorAll("[role=dialog] .iphone-reglage p .iphone-doux")].map(e=>e.textContent)`);
const pas = () => lire(`document.querySelector(".iphone-nav-pas button")?.getAttribute("aria-label")`);
const ici = () => lire(`JSON.parse(sessionStorage.getItem("iphone.retouche")).endroit`);
const ouvrir = async (reglage) => {
  await lire(`sessionStorage.clear()`).catch(() => {});
  await cdp("Page.navigate", { url: "about:blank" });
  await attendre(1200);
  // Une photo sans allure à elle, quoi qu'un essai d'avant y ait laissé.
  const album = JSON.parse(readFileSync(depart, "utf8"));
  for (const slot of album.spreads[P].slots) {
    delete slot.habit;
    delete slot.cadre;
  }
  writeFileSync(fichier, JSON.stringify(album));
  await ouvrirIphone(reglage);
  await jusqua(`!!${q(".iphone-album-tete")}`, "la fiche");
  await toucher(`[...document.querySelectorAll("button")].find(b=>/^(Retoucher|Edit|Retouch)/.test(b.textContent.trim()))`);
  await jusqua(`!!${q(".iphone-retouche-planche canvas")}`, "la planche");
  for (let i = 0; i < 40 && (await ici()).planche < P; i++)
    await toucher(`[...document.querySelectorAll("button")].find(b=>/suivante|Next/.test(b.getAttribute("aria-label")??b.textContent))`);
  await toucher(`document.querySelectorAll(".iphone-retouche-case")[0]`);
  await toucher(`[...document.querySelectorAll(".iphone-outils button")].find(b=>/^(Plus|More)$/.test(b.textContent.trim()))`);
  await toucher(`[...document.querySelectorAll(".iphone-menu button")].find(b=>/^(Forme|Shape)/.test(b.textContent))`);
  await jusqua(`!!${q("[role=dialog] .iphone-reglage")}`, "la feuille");
};

try {
  await cdp("Page.enable");
  await ouvrir();
  const avant = await dit();
  await mesurer("1 feuille");
  await toucher(dans("Arche"));
  juge("l'arche est posée", (await dit())[0] === "Arche", await dit());
  juge("la forme se nomme", (await pas()) === "Annuler : Changer la forme de la photo", await pas());
  for (let i = 0; i < 3; i++) await toucher(dans("Pencher vers la droite"));
  for (let i = 0; i < 4; i++) await toucher(dans("Bord plus large"));
  const pose = await dit();
  juge("penchée et bordée", pose[1].includes("vers la droite") && pose[2] !== avant[2], pose);
  await mesurer("2 arche penchée bordée");

  await toucher(`${q("[role=dialog] .iphone-bandeau button")}`);
  juge("annuler garde la feuille et la photo", (await ici()).outil === "allure" && (await ici()).cell === 0, await ici());
  juge("annuler défait un seul cran", (await dit())[2] !== pose[2] && (await dit())[1] === pose[1], await dit());

  await toucher(dans("Rond"));
  juge("le rond est posé", (await dit())[0] === "Rond", await dit());
  await mesurer("3 rond");
  await attendre(2500);
  // La page d'avant répond encore un instant : la marque la reconnaît.
  await lire(`void(window.avantMort=1)`);
  await cdp("Page.reload");
  await jusqua(`!window.avantMort&&!!${q("[role=dialog] .iphone-reglage")}`, "la feuille, après la page tuée");
  juge("la page tuée rend la feuille", (await dit())[0] === "Rond", await dit());

  await toucher(bouton("Rendre l’allure de la disposition"));
  juge("le focus reste dans la feuille", await lire(`!!document.activeElement?.closest("[role=dialog]")`));
  await attendre(2500);
  const rendue = JSON.parse(readFileSync(fichier, "utf8")).spreads[P].slots[0];
  juge("la place d'avant le rond revient, page tuée comprise", !rendue.cadre && !rendue.habit, rendue);
  juge("l'allure de la disposition revient", JSON.stringify(await dit()) === JSON.stringify(avant), [await dit(), avant]);
  await capturer("4 rendue");
  await toucher(bouton("Fermer"));
  juge("fermer rend la photo", (await ici()).outil === null && (await ici()).cell === 0, await ici());

  for (const [cas, reglage] of Object.entries({
    se: { sens: "petit" },
    ax1: { corps: 28 },
    "se-ax3": { sens: "petit", corps: 40 },
    "se-ax3-en": { sens: "petit", corps: 40, langue: "en-US" },
  })) {
    await ouvrir(reglage);
    await mesurer(`${cas} feuille`);
    await toucher(`document.querySelectorAll("[role=dialog] .iphone-reglage button")[8]`);
    await mesurer(`${cas} coin et bandeau`);
  }
} finally {
  await cdp("Page.navigate", { url: "about:blank" }).catch(() => {});
  await attendre(1200);
  copyFileSync(depart, fichier);
  rmSync(depart);
}
for (const e of epreuves) console.log(e.ok ? "ok" : "ÉCHEC", e.nom);
process.exit(epreuves.every((e) => e.ok) ? 0 : 1);
