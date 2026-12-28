#!/usr/bin/env node
// Stockage, Signaler et À propos, ouverts depuis l'onglet Compte : cibles de
// 44 points, texte qui suit le réglage du système, rien qui dépasse, un nom à
// chaque commande. Les trois onglets passent la même mesure, à deux exceptions :
// « Supprimer… » attend hors de l'écran qu'on glisse la ligne (« … » fait de
// même), et les libellés d'onglets gardent leur taille, comme ceux d'iOS.
//
//   BOOKLIBRE_ALBUM=<copie jetable> npm run dev    (dans crates/booklibre-app)
//   CHROME=… node scripts/iphone-panneaux-cdp.mjs [captures/]

import { attendre, capturer, cdp, epreuves, juge, jusqua, lire, ouvrirIphone, q, toucher } from "./cdp-iphone.mjs";

const CAS = {
  "16": {},
  "se-en": { sens: "petit", langue: "en-US" },
  couche: { sens: "gauche" },
  "se-ax3": { sens: "petit", corps: 40 },
};

const mesurer = async (nom, racine, corps = 17) => {
  await attendre(400);
  await capturer(nom);
  const faux = await lire(`(()=>{const l=[],R=document.querySelector(${JSON.stringify(racine)});
    if(!R)return ["absent"];
    const nomDe=e=>(e.getAttribute("aria-label")||(e.getAttribute("aria-labelledby")||"").split(" ").map(i=>document.getElementById(i)?.textContent||"").join(" ")||e.textContent||[...(e.labels||[])].map(x=>x.textContent).join(" ")).trim();
    for(const e of R.querySelectorAll("*")){
      if(e.closest("svg,canvas,.sr-seul"))continue;
      const r=e.getBoundingClientRect();if(r.width<2||r.height<2)continue;
      if(!e.matches(".iphone-rang-suppr")&&(r.left<-1||r.right>innerWidth+1))l.push("sort "+e.className+" "+e.textContent.slice(0,30));
      const texte=[...e.childNodes].some(n=>n.nodeType===3&&n.textContent.trim());
      if(texte&&!e.closest(".iphone-onglet")&&parseFloat(getComputedStyle(e).fontSize)<${corps}*0.6)l.push("petit texte "+getComputedStyle(e).fontSize+" "+e.className+" "+e.textContent.slice(0,30));
      if(!e.matches("button,a,input,textarea,select,summary"))continue;
      if(!nomDe(e))l.push("sans nom "+e.outerHTML.slice(0,80));
      const cible=e.matches("input[type=checkbox],input[type=radio]")&&e.closest("label")?e.closest("label").getBoundingClientRect():r;
      if(cible.width<43.5||cible.height<43.5)l.push("cible "+Math.round(cible.width)+"x"+Math.round(cible.height)+" "+nomDe(e).slice(0,30));
    }
    for(const i of R.querySelectorAll("img:not([alt])"))l.push("image sans alt "+i.className);
    return [...new Set(l)].slice(0,12)})()`);
  juge(nom, faux.length === 0, faux);
};

try {
  await cdp("Page.enable");
  for (const [cas, reglage] of Object.entries(CAS)) {
    await ouvrirIphone(reglage);
    await jusqua(`!!${q(".iphone-album-tete")}`, "la fiche");
    await lire(`(localStorage.clear(),sessionStorage.clear())`);
    await toucher(q(".iphone-nav button"));
    await jusqua(`!!${q(".iphone-tuto, .iphone-onglets")}`, "l'accueil");
    if (await lire(`!!${q(".iphone-tuto")}`))
      await toucher(`[...document.querySelectorAll(".iphone-nav button")].find(b=>/^(Passer|Skip)$/.test(b.textContent.trim()))`);
    for (const onglet of ["albums", "commandes", "compte"]) {
      await toucher(q(`[data-onglet=${onglet}]`));
      await mesurer(`${cas} ${onglet}`, "body", reglage.corps);
    }
    for (const [i, panneau] of ["stockage", "signaler", "apropos"].entries()) {
      await toucher(`[...document.querySelectorAll(".iphone-reglages button")][${i + 1}]`);
      await jusqua(`!!${q(`.${panneau}-panel`)}`, panneau);
      await attendre(800);
      await mesurer(`${cas} ${panneau}`, `.${panneau}-panel`, reglage.corps);
      juge(`${cas} ${panneau} tient à l'écran`, await lire(`(()=>{const r=${q(`.${panneau}-panel`)}.getBoundingClientRect();return r.top>=0&&r.bottom<=innerHeight+1})()`));
      await toucher(q(`.${panneau}-panel .raccourcis-head button`));
      juge(`${cas} ${panneau} se referme`, await lire(`!${q(`.${panneau}-panel`)}`));
    }
  }
} finally {
  const rates = epreuves.filter((e) => !e.ok);
  console.log(`${epreuves.length - rates.length}/${epreuves.length} épreuves tenues`);
  process.exit(rates.length || !epreuves.length ? 1 : 0);
}
