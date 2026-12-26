#!/usr/bin/env node
// Les écrans de l'iPhone à 393 × 852 et 852 × 393 : rien ne déborde, la marge
// est la même partout, et tourner l'appareil garde la page, au repos comme au
// milieu d'un geste.
//
//   BOOKLIBRE_ALBUM=<copie jetable> npm run dev    # dans crates/booklibre-app
//   CHROME=<binaire Chromium> node scripts/iphone-rotation-cdp.mjs [captures/]
//
// Sans dépendance : le script lance son propre Chromium sans fenêtre et lui
// parle en CDP. Il n'écrit rien dans l'album. Il ne remplace pas l'appareil :
// Chromium n'est pas WebKit, et la fluidité se juge au doigt.

import {
  attendre,
  bouton,
  capturer,
  cdp,
  doigt,
  epreuves,
  intercepter,
  juge,
  jusqua,
  lire,
  ouvrirIphone,
  q,
  SENS,
  toucher,
  tourner,
} from "./cdp-iphone.mjs";

const MARGE = 20;

/** Ce qui dépasse, hors du rail « Supprimer… » (caché exprès, il se découvre
 *  en balayant) et des pages voisines de la liseuse, hors écran elles aussi. */
const MESURE = `(()=>{
  const cote=${"${COTE}"}, W=innerWidth, H=innerHeight, dehors=[];
  const nom=e=>e.tagName.toLowerCase()+"."+String(e.className.baseVal??e.className);
  for(const e of document.querySelectorAll("#root *, .raccourcis-panel, .raccourcis-panel *")){
    if(e.closest(".iphone-rang-suppr,.liseuse-place[aria-hidden=true],.en-main-rail,.en-main-bande,[hidden],.vh,.sr-only,.sr-seul"))continue;
    if(e.matches(".liseuse-rail"))continue; // translaté : ses pages sont jugées, pas lui
    const s=getComputedStyle(e); if(s.visibility==="hidden"||s.opacity==="0")continue;
    const r=e.getBoundingClientRect(); if(!r.width||!r.height)continue;
    if(r.left<-1||r.right>W+1)dehors.push(nom(e)+" "+Math.round(r.left)+"→"+Math.round(r.right));
    // Ce qui se lit ou se touche reste dans la zone sûre.
    // Un bouton d'icône fait 44 px autour d'un dessin de 20 : 12 px de cible débordent.
    else if(e.matches("button,a,input,h1,h2,p,canvas,button svg")&&
      (r.left<cote-1-(e.matches(".iphone-nav-bouton,.iphone-rang-plus")?12:0)||r.right>W-cote+1+(e.matches(".iphone-nav-bouton,.iphone-rang-plus")?12:0)))
      dehors.push("zone sûre : "+nom(e)+" "+Math.round(r.left)+"→"+Math.round(r.right));
  }
  const defile=[...document.querySelectorAll("#root *")].filter(e=>e.scrollWidth>e.clientWidth+1&&
    /auto|scroll/.test(getComputedStyle(e).overflowX)&&!e.matches(".iphone-rang,.en-main-bande")).map(nom);
  return {dehors:[...new Set(dehors)].slice(0,8),defile:[...new Set(defile)].slice(0,5),
    page:document.documentElement.scrollWidth-W};
})()`;
const mesurer = async (nom, sens) => {
  const m = await lire(MESURE.replace("${COTE}", String(SENS[sens].cote)));
  juge(`${nom}, ${sens} : rien ne déborde`, !m.dehors.length && !m.defile.length && m.page <= 0, m);
  await capturer(`${nom}-${sens}`);
};
/** Le bord gauche de ce qui commence une ligne, sur la marge commune. */
const marge = async (nom, sens, sels) => {
  const attendu = Math.max(MARGE, SENS[sens].cote);
  const x = await lire(`${JSON.stringify(sels)}.map(s=>{const e=document.querySelector(s);
    return [s,e?Math.round(e.getBoundingClientRect().left):null]})`);
  juge(`${nom}, ${sens} : la marge de ${attendu}`, x.every(([, v]) => v === attendu), x);
};
const TOUR = ["portrait", "gauche", "droit", "portrait"];

// ---- la liste de l'accueil : dix albums, pires titres compris ---------------
const jour = 86400;
const auj = Math.floor(Date.now() / 1000);
const LISTE = [
  "Notre très long voyage en famille à travers la Patagonie, la Terre de Feu et les canaux chiliens",
  "رحلتنا إلى المغرب 2019",
  "Donaudampfschifffahrtsgesellschaftskapitänsmütze",
  "",
  "Kyoto, avril",
  "👨‍👩‍👧‍👦🎄 京都の春",
  "L",
  "Album abîmé",
  "Portugal",
  "Noël",
].map((titre, i) => ({
  id: "a" + i,
  dossier: "/nulle/part/a" + i,
  titre,
  format: titre === "Album abîmé" ? null : [[210, 210], [297, 210], [203.2, 254]][i % 3],
  pages: i ? 48 : 200,
  photos: i === 1 ? 1 : 1284,
  fond: null,
  modifie: auj - i * 40 * jour,
  probleme: titre === "Album abîmé" ? "album.json illisible" : null,
}));
intercepter(({ requestId, request }) =>
  cdp("Fetch.fulfillRequest", {
    requestId,
    responseCode: request.url.endsWith("/__dev/accueil") ? 200 : 404,
    responseHeaders: [{ name: "content-type", value: "application/json" }],
    body: Buffer.from(
      request.url.endsWith("/__dev/accueil") ? JSON.stringify(LISTE) : "{}",
    ).toString("base64"),
  }).catch(() => {}),
);

await cdp("Page.enable");
await cdp("Fetch.enable", {
  patterns: [{ urlPattern: "*/__dev/accueil" }, { urlPattern: "*/__dev/premiere*" }],
});
await ouvrirIphone();

// ---- la fiche --------------------------------------------------------------
await jusqua(`!!${q(".iphone-album-tete")}`, "la fiche de l'album");
await attendre(1500);
for (const s of TOUR) {
  await tourner(s);
  await mesurer("fiche", s);
  await marge("fiche", s, [".iphone-album-tete"]);
}
/** La feuille regardée, son nom, et ce qui la sépare du milieu. */
const enMain = () =>
  lire(`(()=>{const b=${q(".en-main-ouvrir")},c=${q(".en-main-scene")}.getBoundingClientRect(),
    l=[...document.querySelectorAll(".en-main-bande button")],
    f=[...document.querySelectorAll(".en-main-feuille")].map(e=>{const r=e.getBoundingClientRect();
      return Math.round(r.left+r.width/2-c.left-c.width/2)});
    return {ou:b.getAttribute("aria-label"),rang:l.findIndex(x=>x.getAttribute("aria-current")),
      ecart:f.reduce((a,x)=>Math.abs(x)<Math.abs(a)?x:a,1e4),montees:f.length}})()`);
const auMilieu = (selecteur) =>
  lire(`(()=>{const r=${q(selecteur)}.getBoundingClientRect();return [r.x+r.width/2,r.y+r.height/2]})()`);
/** Un balayage de `dx`, le doigt levé en marche ; `lever` faux le laisse posé. */
const glisser = async (selecteur, dx, lever = true) => {
  const [x, y] = await auMilieu(selecteur);
  await doigt("touchStart", [[x - dx / 2, y]]);
  for (let i = 1; i <= 8; i++) {
    await doigt("touchMove", [[x - dx / 2 + (dx * i) / 8, y]]);
    await attendre(16);
  }
  if (!lever) return;
  await doigt("touchEnd", []);
  await attendre(900);
};
juge("le livre en main : la couverture d'abord", (await enMain()).rang === 0, await enMain());
for (let i = 0; i < 3; i++) await glisser(".en-main-scene", -200);
const tenu = await enMain();
juge(
  "le livre en main : trois balayages, la planche 3 au milieu, trois feuilles montées",
  tenu.rang === 3 && Math.abs(tenu.ecart) <= 1 && tenu.montees <= 3,
  tenu,
);
for (const s of TOUR) {
  await tourner(s);
  await mesurer("planche", s);
  const e = await enMain();
  juge(`le livre en main, ${s} : la planche reste`, e.rang === tenu.rang && Math.abs(e.ecart) <= 1, e);
}
// Rattrapée en vol, elle suit le doigt au lieu de finir seule.
{
  const [x, y] = await auMilieu(".en-main-scene");
  const pas = async (xs) => {
    for (const v of xs) await doigt("touchMove", [[v, y]]);
  };
  await doigt("touchStart", [[x + 60, y]]);
  await pas([x + 30, x, x - 40]);
  await doigt("touchEnd", []);
  await attendre(60);
  await doigt("touchStart", [[x - 60, y]]);
  await pas([x - 30, x, x + 60, x + 120]);
  await attendre(150);
  await pas([x + 121]);
  await doigt("touchEnd", []);
  await attendre(900);
  const e = await enMain();
  juge("le livre en main : un geste en rattrape un autre", Math.abs(e.ecart) <= 1 && e.montees <= 3, e);
  await lire(`document.querySelectorAll(".en-main-bande button")[3].click()`);
  await attendre(900);
}
// Un livre qu'on lit en plein écran se referme là où on le lisait.
await toucher(q(".en-main-ouvrir"));
await jusqua(`!!${q(".liseuse-feuille[data-courante] canvas")}`, "la planche, en plein écran", 400);
await toucher(q(".liseuse-fermer"));
await jusqua(`!!${q(".en-main-ouvrir")}`, "la page de l'album, après la lecture");
juge("la lecture rend la même planche", (await enMain()).rang === tenu.rang, await enMain());
// « Retoucher » ouvre celle-ci et y ramène.
await toucher(bouton("Retoucher"));
await jusqua(`!${q(".en-main-ouvrir")}`, "la retouche");
await attendre(800);
await toucher(bouton("OK"));
await jusqua(`!!${q(".en-main-ouvrir")}`, "la page de l'album, après la retouche");
juge("la retouche rend la même planche", (await enMain()).rang === tenu.rang, await enMain());
await lire(`document.querySelector(".en-main-bande button").click()`);
await attendre(600);
juge("la bande ramène à la couverture", (await enMain()).rang === 0, await enMain());

// ---- l'export --------------------------------------------------------------
await toucher(q(".en-main-partage"));
await jusqua(`!!${q(".iphone-export-faits")}`, "le contrôle");
await jusqua(`${q("h1")}.textContent!=="Contrôle du fichier…"`, "le verdict");
await attendre(800);
for (const s of TOUR) {
  await tourner(s);
  await mesurer("export", s);
}
if (await lire(`!!${q(".iphone-export-coche input")}`)) {
  juge("export : grisé tant que rien n'est coché", await lire(`${q(".iphone-cta")}.disabled`));
  await toucher(q(".iphone-export-coche input"));
}
await toucher(bouton("Exporter le PDF"));
await jusqua(`!!${bouton("Partager le PDF")}`, "le PDF prêt");
for (const s of TOUR) {
  await tourner(s);
  await mesurer("export-pret", s);
}
await toucher(q(".iphone-retour"));
await jusqua(`!!${q(".en-main-ouvrir")}`, "la fiche, après l'export");

// ---- la commande, contre le faux relais du harnais ---------------------------
const relais = (action, corps) =>
  lire(`fetch("/__dev/relais/${action}",{method:"POST",body:${JSON.stringify(JSON.stringify(corps))}}).then(r=>r.status)`);
await tourner("portrait");
await relais("panne", { livres: true });
await toucher(bouton("Commander"));
await jusqua(`!!${bouton("Réessayer")}`, "le relais injoignable");
await mesurer("commande-injoignable", "portrait");
await relais("panne", { lent: 6000 });
await toucher(bouton("Réessayer"));
await jusqua(`!!${q(".iphone-commande-montant")}`, "le prix");
await jusqua(`!${q(".iphone-cta")}.disabled`, "la préparation offerte");
for (const s of TOUR) {
  await tourner(s);
  await mesurer("commande-livraison", s);
}
await toucher(q(".iphone-cta"));
await jusqua(`!!${bouton("Envoyer et ouvrir le paiement")}`, "la vérification", 400); // un vrai rendu
for (const s of TOUR) {
  await tourner(s);
  await mesurer("commande-verification", s);
}
if (await lire(`!!${q(".iphone-export-coche input")}`)) {
  juge("commande : grisée tant que rien n'est coché", await lire(`${q(".iphone-cta")}.disabled`));
  await toucher(q(".iphone-export-coche input"));
}
await toucher(bouton("Envoyer et ouvrir le paiement"));
await jusqua(`!!${q("[role=progressbar]")}`, "l'envoi");
for (const s of TOUR) {
  await tourner(s);
  await mesurer("commande-envoi", s);
}
await jusqua(`!!${q(".iphone-commandes li button")}`, "la commande et ses gestes");
for (const s of TOUR) {
  await tourner(s);
  await mesurer("commande-ouverte", s);
}
await relais("panne", {});
await toucher(q(".iphone-retour"));
await jusqua(`!!${q(".en-main-ouvrir")}`, "la fiche, après la commande");

// ---- le feuilletage --------------------------------------------------------
await toucher(q(".en-main-ouvrir"));
await jusqua(`!!${q(".liseuse-feuille[data-courante] canvas")}`, "la page courante");
await jusqua(`${q(".liseuse-feuille[data-courante] canvas")}.width>0`, "la page dessinée");
const etat = () =>
  lire(`(()=>{const f=${q(".liseuse-feuille[data-courante]")}.getBoundingClientRect(),
    t=${q(".liseuse-table")}.getBoundingClientRect();
    return {ou:${q(".liseuse-ou")}?.textContent, rang:+${q(".liseuse input[type=range]")}.value,
      ecart:Math.round(f.left+f.width/2-t.left-t.width/2),
      dedans:f.left>=-1&&f.right<=innerWidth+1&&f.top>=-1&&f.bottom<=innerHeight+1}})()`);
const balayer = async (dx) => {
  const [x, y] = await lire(`[innerWidth/2,innerHeight/2]`);
  await doigt("touchStart", [[x - dx / 2, y]]);
  for (let i = 1; i <= 8; i++) {
    await doigt("touchMove", [[x - dx / 2 + (dx * i) / 8, y]]);
    await attendre(16);
  }
  await doigt("touchEnd", []);
  await attendre(900);
};
for (let i = 0; i < 5; i++) await balayer(-220);
const depart = await etat();
juge("feuilletage : cinq balayages, cinq pages", depart.rang === 5, depart);
for (const s of TOUR) {
  await tourner(s);
  await mesurer("feuilletage", s);
  const e = await etat();
  juge(`feuilletage, ${s} : la page est centrée et entière`, Math.abs(e.ecart) <= 1 && e.dedans, e);
}
const retour = await etat();
juge("feuilletage : la même page après le tour", retour.ou === depart.ou, { depart, retour });

// Le doigt reste posé pendant que l'appareil tourne, dans les deux sens.
for (const [avant, apres] of [
  ["portrait", "gauche"],
  ["gauche", "portrait"],
  ["portrait", "droit"],
  ["droit", "gauche"],
]) {
  await tourner(avant);
  await tourner(apres);
  const attendu = await etat();
  await tourner(avant);
  const [w, h] = [SENS[avant].l, SENS[avant].h];
  await doigt("touchStart", [[w * 0.7, h / 2]]);
  for (let i = 1; i <= 5; i++) await doigt("touchMove", [[w * 0.7 - i * 20, h / 2]]);
  await tourner(apres);
  const pendant = await etat();
  await doigt("touchMove", [[60, 200]]);
  await doigt("touchMove", [[40, 200]]);
  await doigt("touchEnd", []);
  await attendre(900);
  const e = await etat();
  juge(
    `feuilletage, geste en cours, ${avant} → ${apres} : la page reste`,
    e.ou === attendu.ou && Math.abs(e.ecart) <= 1 && Math.abs(pendant.ecart) <= 1 && e.dedans,
    { attendu, pendant, e },
  );
}
// Et le doigt suivant tourne bien la page.
await tourner("portrait");
const a = await etat();
await balayer(-220);
const b = await etat();
juge("feuilletage : le balayage d'après marche", b.rang === a.rang + 1, { a, b });

// ---- l'accueil -------------------------------------------------------------
await toucher(q(".liseuse-fermer"));
await jusqua(`!!${q(".iphone-retour")}`, "la fiche");
await toucher(q(".iphone-retour"));
await jusqua(`document.querySelectorAll(".iphone-rang").length===${LISTE.length}`, "la liste");
for (const s of TOUR) {
  await tourner(s);
  await mesurer("accueil", s);
  await marge("accueil", s, [".iphone-ecran h1", ".iphone-rang.honneur .iphone-couv"]);
  // Une couverture garde le format du livre : jamais étirée ni écrasée.
  const rapports = await lire(
    `[...document.querySelectorAll(".iphone-couv-papier")].map(e=>{const r=e.getBoundingClientRect();return r.width/r.height})`,
  );
  const faux = LISTE.map(({ id, format }, i) => ({
    id,
    vu: rapports[i],
    attendu: format ? format[0] / format[1] : 1,
  })).filter((c) => !(Math.abs(c.vu / c.attendu - 1) < 0.02));
  juge(`accueil, ${s} : chaque couverture garde son format`, faux.length === 0, faux);
}
// La feuille de l'album d'honneur garde la place de son ombre sans prendre le
// toucher de la ligne suivante.
const dessous = await lire(`(()=>{const l=document.querySelectorAll(".iphone-rang")[1];
  l.scrollIntoView({block:"center"});const r=l.getBoundingClientRect();
  return [2,12,24,40].map(d=>document.elementFromPoint(r.left+120,r.top+d)?.closest(".iphone-rang")===l)})()`);
juge("accueil : la deuxième ligne se touche dès son bord", dessous.every(Boolean), dessous);
for (const nom of ["Commandes", "Compte"]) {
  await tourner("portrait");
  await toucher(
    `[...document.querySelectorAll("[role=tab]")].find(b=>b.textContent.includes("${nom}"))`,
  );
  for (const s of TOUR) {
    await tourner(s);
    await mesurer(nom.toLowerCase(), s);
    await marge(nom.toLowerCase(), s, [".iphone-ecran h1"]);
  }
  if (nom !== "Commandes") continue;
  // ---- le suivi, d'une commande qui attend puis payée ----------------------
  await tourner("portrait");
  await toucher(q(".iphone-cmd-ligne"));
  await jusqua(`!!${q(".iphone-suivi .commandes-gestes")}`, "le suivi, avant le paiement");
  await relais("suivant", {
    etat: "payee",
    payable: null,
    suite: null,
    commandes: [{ etat: "IN_PRODUCTION", fichier: "lu" }],
  });
  await jusqua(`!!${q(".iphone-suivi .jalons")}`, "la frise, relue seule", 400);
  for (const s of TOUR) {
    await tourner(s);
    await mesurer("suivi", s);
  }
  await toucher(q(".iphone-retour"));
  await jusqua(`!!${q(".iphone-cmd-ligne")}`, "la liste, après le suivi");
  juge(
    "suivi : le retour rend le focus à la ligne",
    await lire(`document.activeElement===${q(".iphone-cmd-ligne")}`),
  );
}

const rates = epreuves.filter((e) => !e.ok).length;
console.log(`${epreuves.length - rates}/${epreuves.length} épreuves tenues`);
process.exit(rates ? 1 : 0);
