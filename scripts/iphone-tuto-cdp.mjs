#!/usr/bin/env node
// La présentation de la première ouverture et l'aide de la première retouche.
//
//   BOOKLIBRE_ALBUM=<copie jetable> CHROME=… node scripts/iphone-tuto-cdp.mjs [captures/]
//
// La liste des albums est rendue vide par interception. Il fait un geste de
// retouche dans l'album, puis le rend comme il l'a trouvé.

import { copyFileSync, rmSync } from "node:fs";
import { join } from "node:path";
import { attendre, capturer, cdp, epreuves, intercepter, juge, jusqua, lire, ouvrirIphone, q, toucher } from "./cdp-iphone.mjs";

const fichier = join(process.env.BOOKLIBRE_ALBUM ?? "", "album.json");
const depart = fichier + ".avant-tuto";
copyFileSync(fichier, depart);

const CAS = {
  "16": {},
  se: { sens: "petit" },
  "se-en": { sens: "petit", langue: "en-US" },
  ax1: { corps: 28 },
  "se-ax3": { sens: "petit", corps: 40 },
  "se-ax3-en": { sens: "petit", corps: 40, langue: "en-US" },
};

let liste = [];
intercepter(({ requestId }) =>
  cdp("Fetch.fulfillRequest", {
    requestId,
    responseCode: 200,
    responseHeaders: [{ name: "content-type", value: "application/json" }],
    body: Buffer.from(JSON.stringify(liste)).toString("base64"),
  }).catch(() => {}),
);

const tuto = `!!${q(".iphone-tuto")}`;
const cta = q(".iphone-cta");
const passer = `[...document.querySelectorAll(".iphone-nav button")].find(b=>/^(Passer|Skip|Fermer|Close)$/.test(b.textContent.trim()))`;
const ouvrir = async (reglage) => {
  await ouvrirIphone(reglage);
  await jusqua(`!!${q(".iphone-album-tete")}`, "la fiche");
};
// Au harnais l'app s'ouvre sur un album : le retour mène à l'accueil.
const accueil = async (reglage) => {
  await ouvrir(reglage);
  await toucher(q(".iphone-nav button"));
  await jusqua(`!!${q(".iphone-tuto, .iphone-onglets")}`, "l'accueil");
  await attendre(500);
};
const mesurer = async (nom) => {
  await attendre(300);
  await capturer(nom);
  const faux = await lire(`(()=>{const l=[];
    const boite=e=>e.getBoundingClientRect();
    for(const e of document.querySelectorAll(".iphone-tuto *,.iphone-nav *,.iphone-cta")){
      if(e.closest("svg")||e.matches(".sr-seul"))continue;
      const r=boite(e);if(r.width<2)continue;
      if(r.left<-1||r.right>innerWidth+1||(e.children.length===0&&e.scrollWidth>e.clientWidth+1&&getComputedStyle(e).display!=="inline"))l.push("large "+e.textContent.slice(0,30));
    }
    const p=${passer};if(!p)l.push("pas de Passer");
    else{const r=boite(p);if(r.width<43.5||r.height<43.5||r.top<0||r.bottom>innerHeight)l.push("Passer "+[r.width,r.height,r.top])}
    // Rien ne se recouvre dans la barre.
    const barre=[...document.querySelector(".iphone-nav").children].map(boite).sort((a,b)=>a.left-b.left);
    barre.forEach((r,k)=>{if(k&&r.left<barre[k-1].right-1)l.push("barre recouverte")});
    const c=boite(${cta});if(c.height<43.5||c.bottom>innerHeight+1)l.push("suite "+[c.height,c.bottom]);
    // Un titre caché sous la barre, ou un texte qu'aucun défilement ne montre.
    const corps=document.querySelector(".iphone-corps"),t=document.querySelector(".iphone-tuto");
    corps.scrollTo(0,9999);
    if(boite(t.lastElementChild).bottom>boite(corps).bottom+1)l.push("fin hors d'atteinte");
    corps.scrollTo(0,0);
    if(document.activeElement!==t.querySelector("h1"))l.push("focus "+document.activeElement.tagName);
    return l})()`);
  juge(nom, faux.length === 0, faux);
};

try {
  await cdp("Page.enable");
  await cdp("Fetch.enable", { patterns: [{ urlPattern: "*/__dev/accueil" }] });
  for (const [cas, reglage] of Object.entries(CAS)) {
    await ouvrir(reglage);
    await lire(`(localStorage.clear(),sessionStorage.clear())`);
    await accueil(reglage);
    juge(`${cas} montré à la première ouverture`, await lire(tuto));
    for (const n of [1, 2, 3]) {
      await mesurer(`${cas} ${n}`);
      if (n < 3) await toucher(cta);
    }
    if (cas === "16") {
      await toucher(q(".iphone-nav button"));
      juge("retour à l'écran précédent", /2/.test(await lire(`${q(".iphone-tuto-compte")}.textContent`)));
      await toucher(cta);
    }
    await toucher(cta);
    await attendre(300);
    juge(`${cas} fini, focus sur la suite`, await lire(`!${tuto}&&document.activeElement===${cta}`));
    await capturer(`${cas} 4 accueil`);
  }

  await accueil({});
  juge("jamais remontré", !(await lire(tuto)));
  await toucher(`document.querySelector("[data-onglet=compte]")`);
  await capturer("compte");
  await toucher(q(".iphone-relire"));
  juge("relu depuis Compte", await lire(tuto));
  await mesurer("relecture");
  await toucher(passer);
  await attendre(300);
  juge("refermé, focus rendu", await lire(`!${tuto}&&document.activeElement===${q(".iphone-relire")}`));

  await lire(`localStorage.clear()`);
  await accueil({});
  await toucher(passer);
  await accueil({});
  juge("passé, jamais remontré", !(await lire(tuto)));

  liste = [{ id: "a", dossier: "/nulle/part/a", titre: "Corse", format: [210, 210], pages: 48, photos: 9, fond: null, modifie: 1, probleme: null }];
  await lire(`localStorage.clear()`);
  await accueil({});
  juge("pas à qui a déjà un album", !(await lire(tuto)));
  // Supprimer son dernier album ne fait pas de lui un nouveau.
  await toucher(q(".iphone-rang-suppr"));
  await jusqua(`!!${q(".iphone-suppr-oui")}&&!${q(".iphone-suppr-oui")}.disabled`, "le dialogue");
  await toucher(q(".iphone-suppr-oui"));
  await jusqua(`!${q(".iphone-suppr")}&&!${q(".iphone-rang-suppr")}`, "la suppression");
  await attendre(400);
  juge("pas après son dernier album supprimé", !(await lire(tuto)));
  juge(
    "la suppression se dit",
    await lire(`[...document.querySelectorAll("[role=status]")].some(e=>/Album supprimé/.test(e.textContent))`),
  );
  liste = [];
  await accueil({});
  juge("ni à l'ouverture suivante", !(await lire(tuto)));

  // ---- l'aide de la première retouche ----
  const consigne = `${q(".iphone-consigne")}?.textContent??""`;
  const retoucher = async (reglage) => {
    await ouvrir(reglage);
    await toucher(`[...document.querySelectorAll("button")].find(b=>/^(Retoucher|Edit|Retouch)/.test(b.textContent.trim()))`);
    await jusqua(`!!${q(".iphone-retouche-planche canvas")}`, "la planche");
    while ((await lire(`document.querySelectorAll(".iphone-retouche-case").length`)) < 2)
      await toucher(`[...document.querySelectorAll(".iphone-voisines button")].at(-1)`);
    await attendre(500);
  };
  for (const [nom, r] of [["aide", {}], ["aide-se-ax3", { sens: "petit", corps: 40 }]]) {
    await retoucher(r);
    juge(`${nom} montrée`, /Annuler/.test(await lire(consigne)), await lire(consigne));
    await capturer(nom);
    await lire(`sessionStorage.clear()`);
  }
  await retoucher({});
  const cas = (i) => `document.querySelectorAll(".iphone-retouche-case")[${i}]`;
  await toucher(cas(0));
  await toucher(`[...document.querySelectorAll(".iphone-outils button")].find(b=>b.textContent.trim().startsWith("Permuter"))`);
  await toucher(cas(1));
  await attendre(400);
  juge("le geste est fait", await lire(`localStorage.getItem("booklibre.aide-retouche")==="vu"`));
  await lire(`sessionStorage.clear()`);
  await retoucher({});
  const apres = await lire(consigne);
  juge("l'aide est partie", apres.length > 0 && !/Annuler/.test(apres), apres);
} finally {
  copyFileSync(depart, fichier);
  rmSync(depart);
}
for (const e of epreuves) console.log(e.ok ? "ok" : "ÉCHEC", e.nom);
process.exit(epreuves.every((e) => e.ok) ? 0 : 1);
