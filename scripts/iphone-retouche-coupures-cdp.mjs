#!/usr/bin/env node
// La retouche au doigt (i4b) quand quelque chose la coupe : une écriture qui
// échoue, un refus sous une feuille, une rotation ou un second doigt en plein
// glissement, et où va le focus quand un écran s'en va.
//
//   BOOKLIBRE_ALBUM=<copie jetable> CHROME=… node scripts/iphone-retouche-coupures-cdp.mjs [captures/]
//
// **Il écrit dans l'album**, puis le rend comme il l'a trouvé.

import { copyFileSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { attendre, bouton, capturer, cdp, doigt, epreuves, intercepter, juge, jusqua, lire, ouvrirIphone, q, toucher, tourner } from "./cdp-iphone.mjs";

const fichier = join(process.env.BOOKLIBRE_ALBUM ?? "", "album.json");
const depart = fichier + ".avant-coupures";
copyFileSync(fichier, depart);

const cases = `document.querySelectorAll(".iphone-retouche-case")`;
const photo = (i) => `${cases}[${i}]`;
const centre = (i) => lire(`(()=>{const r=${photo(i)}.getBoundingClientRect();return [r.x+r.width/2,r.y+r.height/2]})()`);
const bandeau = () => lire(`${q(".iphone-bandeau-corps > span")}?.textContent ?? null`);
const muet = () => lire(`!!${q(".iphone-bandeau")}?.closest("[inert]")`);
const actif = () => lire(`(e=>e.tagName+"."+e.className)(document.activeElement)`);
const entree = (debut) => `[...document.querySelectorAll(".iphone-menu button")].find(b=>b.textContent.startsWith(${JSON.stringify(debut)}))`;
/** Le toucher ne donne pas le focus partout ; VoiceOver, si. */
const activer = (sel) => lire(`(()=>{const b=${sel};b.focus();b.click()})()`);
const entamer = async () => {
  const [a, b] = [await centre(0), await centre(1)];
  await doigt("touchStart", [a]);
  for (let k = 1; k <= 8; k++)
    await doigt("touchMove", [[a[0] + ((b[0] - a[0]) * k) / 8, a[1] + ((b[1] - a[1]) * k) / 8]]);
  await jusqua(`!!${q(".iphone-retouche-vol")}`, "la photo en vol");
  return b;
};

try {
  // Une planche de six photos, prises aux planches voisines, en tête.
  const album = JSON.parse(readFileSync(fichier, "utf8"));
  const six = album.spreads.flatMap((s) => s.slots).slice(-6);
  const i = album.spreads.findIndex((s) => s.slots.length === 4);
  album.spreads.splice(i, 0, { ...album.spreads[i], template: "six", slots: six });
  writeFileSync(fichier, JSON.stringify(album, null, 2));

  await cdp("Page.enable");
  await ouvrirIphone();
  await jusqua(`!!${bouton("Retoucher")}`, "la fiche");
  await toucher(bouton("Retoucher"));
  await jusqua(`!!${q(".iphone-retouche-planche canvas")}`, "la planche");

  // ---- un refus sous une feuille -------------------------------------------
  await toucher(photo(0));
  await toucher(bouton("Plus"));
  await toucher(entree("Retirer"));
  juge("un refus se lit sur la feuille", (await bandeau())?.startsWith("La page 1") && !(await muet()), [await bandeau(), await muet()]);
  await capturer("1 refus");
  await toucher(bouton("Fermer"));

  // ---- six photos moins une ------------------------------------------------
  while ((await lire(`${cases}.length`)) !== 6) await toucher(bouton("Planche suivante"));
  await toucher(photo(0));
  await toucher(bouton("Plus"));
  juge("ce qui part se dit avant", (await lire(`${entree("Retirer")}.textContent`)).includes("2 photos partent"), await lire(`${entree("Retirer")}.textContent`));
  await capturer("2 six");
  await toucher(bouton("Fermer"));
  // VoiceOver tait une zone d'annonce née remplie : on note ce que dit celle-ci.
  await lire(`void(()=>{window.zone=document.querySelector("[role=status]");window.dits=[];
    new MutationObserver(l=>l.forEach(m=>m.addedNodes.forEach(n=>window.dits.push(n.textContent)))).observe(window.zone,{childList:true})})()`);
  await toucher(bouton("Plus"));
  await toucher(entree("Retirer"));
  juge("la zone restée montée le dit", await lire(`window.zone.isConnected && window.dits.join()==="2 photos retirées."`), await lire(`window.dits`));
  juge("et après", (await bandeau()) === "2 photos retirées.", await bandeau());
  juge("il en reste quatre", (await lire(`${cases}.length`)) === 4);

  // ---- annuler depuis le bandeau -------------------------------------------
  await activer(q(".iphone-bandeau button"));
  await attendre(600);
  juge("annulé", (await lire(`${cases}.length`)) === 6 && (await bandeau()) === "Changement annulé.", await bandeau());
  juge("le focus ne se perd pas avec le bandeau", (await actif()) !== "BODY.", await actif());
  await attendre(5500);
  juge("le bandeau s'en va", (await bandeau()) === null, await bandeau());

  // ---- le focus d'une feuille à l'autre, et au recadrage -------------------
  await toucher(photo(0));
  await activer(bouton("Plus"));
  await attendre(500);
  await activer(entree("Remplacer"));
  await attendre(500);
  await activer(bouton("Fermer"));
  await attendre(500);
  juge("le focus revient à la photo", (await actif()).includes("choisie"), await actif());
  await activer(bouton("Recadrer"));
  await attendre(500);
  juge("le recadrage prend le focus", (await actif()).includes("iphone-recadrage"), await actif());
  await lire(`(()=>{const i=${q(".iphone-recadrage input[type=range]")};
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype,"value").set.call(i,"150");i.dispatchEvent(new Event("input",{bubbles:true}))})()`);
  await attendre(300);
  await lire(`void(window.dits=[])`);
  await toucher(bouton("OK"));
  juge("le recadrage se dit au retour", await lire(`window.zone.isConnected && window.dits.join()==="Photo recadrée."`), await lire(`window.dits`));

  // ---- la consigne de « Permuter » se dit aussi ----------------------------
  await lire(`void(window.dits=[])`);
  await toucher(bouton("Permuter"));
  juge("la consigne se dit dans la zone restée montée", await lire(`window.zone.isConnected && window.dits.length===1 && window.dits[0]===${q(".iphone-consigne")}.textContent`), await lire(`window.dits`));
  await toucher(bouton("Arrêter"));
  juge("et s'en va avec l'outil", await lire(`window.zone.textContent===""`), await lire(`window.zone.textContent`));

  // ---- la disposition se dit sur sa feuille --------------------------------
  while ((await lire(`${cases}.length`)) !== 2) await toucher(bouton("Planche suivante"));
  await toucher(bouton("Disposition"));
  await jusqua(`!!${q(".iphone-dispositions button:not(.prise)")}`, "les dispositions");
  await toucher(q(".iphone-dispositions button:not(.prise)"));
  juge("la disposition se dit sur la feuille", (await bandeau()) === "Disposition changée." && !(await muet()), await bandeau());
  await capturer("3 disposition");
  await lire(`void(window.dits=[])`);
  await toucher(bouton("Fermer"));
  juge("et ne se redit pas dessous", await lire(`window.dits.length===0`), await lire(`window.dits`));
  await toucher(bouton("Disposition"));
  await toucher(q(".iphone-dispositions button:not(.prise)"));
  await toucher(q(".iphone-bandeau button"));
  juge("annuler laisse la feuille ouverte", await lire(`!!${q(".iphone-dispositions")}`));
  await toucher(bouton("Fermer"));

  // ---- un glissement coupé -------------------------------------------------
  const pas = () => lire(`${q(".iphone-nav-pas button")}.disabled`);
  const avant = await pas();
  await entamer();
  await tourner("gauche");
  juge("tourner lâche la photo", !(await lire(`!!${q(".iphone-retouche-vol")}`)));
  await doigt("touchEnd", []);
  await tourner("portrait");
  juge("et ne permute pas", (await pas()) === avant && (await bandeau()) !== "Photos permutées.", await bandeau());
  const b = await entamer();
  await doigt("touchStart", [b, [200, 760]]);
  juge("un second doigt lâche la photo", !(await lire(`!!${q(".iphone-retouche-vol")}`)));
  await doigt("touchEnd", []);
  await attendre(500);
  juge("et ne permute pas non plus", (await pas()) === avant && (await bandeau()) !== "Photos permutées.", await bandeau());

  // ---- l'écriture échoue ---------------------------------------------------
  let refuse = true;
  let ecritures = 0;
  intercepter(({ requestId, request }) => {
    if (request.method !== "POST") return cdp("Fetch.continueRequest", { requestId }).catch(() => {});
    ecritures++;
    if (!refuse) return cdp("Fetch.continueRequest", { requestId }).catch(() => {});
    return cdp("Fetch.fulfillRequest", { requestId, responseCode: 500, body: Buffer.from("disque plein").toString("base64") }).catch(() => {});
  });
  await cdp("Fetch.enable", { patterns: [{ urlPattern: "*/__dev/album*" }] });
  await toucher(photo(0));
  await toucher(bouton("Permuter"));
  await toucher(photo(1));
  await jusqua(`!!${q(".iphone-corps > .fault[role=alert]")}`, "l'alerte");
  await capturer("4 pas enregistre");
  const n = ecritures;
  // Partir sans rien toucher d'autre.
  await lire(`(()=>{Object.defineProperty(document,"hidden",{value:true,configurable:true});document.dispatchEvent(new Event("visibilitychange"))})()`);
  await attendre(1500);
  juge("cacher l'app retente", ecritures > n, [n, ecritures]);
  await lire(`delete document.hidden`);
  await toucher(bouton("OK"));
  await jusqua(`!!${bouton("Retoucher")}`, "la fiche");
  juge("la fiche le dit aussi", await lire(`!!${q(".iphone-corps > .fault[role=alert]")}`));
  await capturer("5 fiche");
  refuse = false;
  await toucher(bouton("Réessayer"));
  await jusqua(`!${q(".iphone-corps > .fault[role=alert]")}`, "l'alerte partie");
  juge("réessayer enregistre", JSON.parse(readFileSync(fichier, "utf8")).spreads.length === album.spreads.length);
} finally {
  copyFileSync(depart, fichier);
  rmSync(depart);
}
for (const e of epreuves) console.log(e.ok ? "ok" : "ÉCHEC", e.nom);
process.exit(epreuves.every((e) => e.ok) ? 0 : 1);
