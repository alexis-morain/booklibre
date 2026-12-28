#!/usr/bin/env node
// La retouche au doigt (i4b) là où elle casse : petit iPhone, très grand texte,
// anglais, chapitre de 78 signes. Chaque écran se capture et se mesure.
//
//   BOOKLIBRE_ALBUM=<copie jetable> CHROME=… node scripts/iphone-retouche-tailles-cdp.mjs [captures/]
//
// **Il écrit dans l'album**, puis le rend comme il l'a trouvé.

import { copyFileSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { attendre, capturer, cdp, doigt, epreuves, juge, jusqua, lire, ouvrirIphone, q, toucher, tourner } from "./cdp-iphone.mjs";

const fichier = join(process.env.BOOKLIBRE_ALBUM ?? "", "album.json");
const depart = fichier + ".avant-tailles";
copyFileSync(fichier, depart);

const CAS = {
  se: { sens: "petit" },
  "se-en": { sens: "petit", langue: "en-US" },
  ax1: { corps: 28 },
  "se-ax3": { sens: "petit", corps: 40 },
  "se-ax3-en": { sens: "petit", corps: 40, langue: "en-US" },
};
const CHAPITRE = "Le grand tour de la presqu'île par le sentier des douaniers, sous la pluie fine";

const cases = `document.querySelectorAll(".iphone-retouche-case")`;
const outil = (noms) => `[...document.querySelectorAll(".iphone-outils button")].find(b=>/^(${noms})/.test(b.textContent.trim()))`;
const mesurer = async (nom) => {
  await attendre(700);
  await capturer(nom);
  const faux = await lire(`(()=>{const l=[];
    const vis=e=>{const r=e.getBoundingClientRect();return r.width>1&&r.height>1};
    for(const e of document.querySelectorAll(".iphone-retouche *,.iphone-recadrage *,[role=dialog] *")){
      if(e.closest(".iphone-ruban,.sr-seul,.iphone-recadrage-pas,.iphone-recadrage-case,canvas,svg")||!vis(e))continue;
      const r=e.getBoundingClientRect();
      if(r.left<-1||r.right>innerWidth+1)l.push("sort "+e.tagName+"."+e.className+" "+e.textContent.slice(0,30));
      // Un mot plus large que sa boîte est un mot coupé.
      const st=getComputedStyle(e);
      if(e.children.length===0&&e.textContent.trim()&&(e.scrollWidth>e.clientWidth+1||e.tagName==="BUTTON"&&e.scrollHeight>e.clientHeight+1)&&st.display!=="inline"&&st.textOverflow!=="ellipsis")
        l.push("coupe "+e.className+" "+e.textContent.slice(0,30));
    }
    for(const b of document.querySelectorAll("button")){const r=b.getBoundingClientRect();
      if(vis(b)&&!b.closest(".iphone-recadrage-pas,[inert]")&&!b.matches(".iphone-retouche-case")&&(r.width<43.5||r.height<43.5))l.push("petit "+b.textContent+" "+b.className)}
    // Deux textes de la barre l'un sur l'autre, ou un bouton sur le livre.
    const chair=e=>{const g=document.createRange();g.selectNodeContents(e);return g.getBoundingClientRect()};
    const barre=[...document.querySelectorAll(".iphone-nav > *, .liseuse-haut > *")].filter(vis).concat([...document.querySelectorAll(".liseuse-feuille")].filter(vis));
    barre.forEach((x,i)=>barre.slice(i+1).forEach(y=>{
      if(x.matches(".liseuse-feuille")&&y.matches(".liseuse-feuille"))return;
      const [r,s]=[x,y].map(e=>e.matches(".liseuse-feuille")?e.getBoundingClientRect():chair(e));
      if(Math.min(r.right,s.right)-Math.max(r.left,s.left)>1&&Math.min(r.bottom,s.bottom)-Math.max(r.top,s.top)>1)
        l.push("chevauche "+x.textContent.slice(0,20)+" / "+(y.textContent.slice(0,20)||y.className))}));
    // Ce qu'on retouche reste sous les yeux.
    const v=document.querySelector(".iphone-recadrage-scene")??document.querySelector(".iphone-retouche-planche");
    if(v&&!document.querySelector("[role=dialog]")){const r=v.getBoundingClientRect(),c=v.closest(".iphone-corps").getBoundingClientRect();
      const vu=Math.min(r.bottom,c.bottom)-Math.max(r.top,c.top);
      if(vu<Math.min(150,r.height-2))l.push("hors de vue : "+Math.round(vu)+" sur "+Math.round(r.height))}
    return [...new Set(l)].slice(0,8)})()`);
  juge(nom, faux.length === 0, faux);
};

try {
  await cdp("Page.enable");
  for (const [cas, reglage] of Object.entries(CAS)) {
    await lire(`sessionStorage.clear()`).catch(() => {});
    await cdp("Page.navigate", { url: "about:blank" });
    await attendre(1200);
    const album = JSON.parse(readFileSync(depart, "utf8"));
    const p = album.spreads.findIndex((s) => s.slots.length >= 3);
    album.spreads[p].caption = CHAPITRE;
    album.spreads[p].edited = true;
    writeFileSync(fichier, JSON.stringify(album));

    await ouvrirIphone(reglage);
    await jusqua(`!!${q(".iphone-album-tete")}`, "la fiche");
    await toucher(`[...document.querySelectorAll("button")].find(b=>/^(Retoucher|Edit|Retouch)/.test(b.textContent.trim()))`);
    await jusqua(`!!${q(".iphone-retouche-planche canvas")}`, "la planche");
    while ((await lire(`JSON.parse(sessionStorage.getItem("iphone.retouche")).endroit.planche`)) < p)
      await toucher(`document.querySelectorAll(".iphone-voisines button")[1] ?? [...document.querySelectorAll("button")].find(b=>/suivante|Next/.test(b.getAttribute("aria-label")??b.textContent))`);
    await mesurer(`${cas} 1 planche`);
    await toucher(`${cases}[0]`);
    await mesurer(`${cas} 2 choisie`);
    // Du bas de l'écran, un outil ramène à la planche.
    await lire(`${q(".iphone-retouche .iphone-corps")}.scrollTo(0,9999)`);
    await attendre(300);
    await capturer(`${cas} 3 bas`);
    await toucher(outil("Permuter|Swap"));
    await mesurer(`${cas} 4 permuter`);
    await toucher(`${cases}[1]`);
    await mesurer(`${cas} 5 bandeau`);
    await toucher(`${cases}[0]`);
    await toucher(outil("Recadrer|Crop"));
    await mesurer(`${cas} 6 recadrer`);
    await toucher(`[...document.querySelectorAll(".iphone-recadrage button")].find(b=>/^(Annuler|Cancel)$/.test(b.textContent.trim()))`);
    const c = await lire(`(()=>{const r=${cases}[0].getBoundingClientRect();return [r.x+r.width/2,r.y+r.height/2]})()`);
    await doigt("touchStart", [c]);
    await attendre(700);
    await doigt("touchEnd", []);
    await mesurer(`${cas} 7 menu`);
    await toucher(`[...document.querySelectorAll("[role=dialog] button")].find(b=>/^(Fermer|Close)/.test(b.textContent.trim()))`);
    await toucher(`[...document.querySelectorAll(".iphone-outils button")].find(b=>/^(Disposition|Layout)/.test(b.textContent.trim()))`);
    await jusqua(`!!${q(".iphone-dispositions button")}`, "les dispositions");
    await mesurer(`${cas} 8 disposition`);
  }
  // Couché, « Retoucher » vit dans la liseuse.
  await cdp("Page.navigate", { url: "about:blank" });
  await attendre(1200);
  await lire(`1`);
  for (const [nom, reglage] of [["couche", {}], ["couche-ax3", { corps: 40 }]]) {
    await ouvrirIphone(reglage);
    await lire(`sessionStorage.clear()`).catch(() => {});
    await ouvrirIphone(reglage);
    await jusqua(`!!${q(".en-main-bande button")}`, "la bande");
    await toucher(`document.querySelectorAll(".en-main-bande button")[3]`);
    await toucher(q(".en-main-ouvrir"));
    await jusqua(`!!${q(".liseuse-retoucher")}`, "la liseuse");
    await mesurer(`${nom} debout`);
    await tourner("gauche");
    await mesurer(`${nom} 9 liseuse`);
  }
} finally {
  copyFileSync(depart, fichier);
  rmSync(depart);
}
for (const e of epreuves) console.log(e.ok ? "ok" : "ÉCHEC", e.nom);
process.exit(epreuves.every((e) => e.ok) ? 0 : 1);
