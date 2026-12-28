#!/usr/bin/env node
// Ajouter au doigt un texte, un sticker, un ornement : poser, glisser, élargir,
// tourner, régler, rouvrir en touchant, retirer, annuler. Puis les mêmes écrans
// sur un petit iPhone, en très grand texte, en anglais.
//
//   BOOKLIBRE_ALBUM=<copie jetable> CHROME=… node scripts/iphone-ajouts-cdp.mjs [captures/]
//
// **Il écrit dans l'album**, puis le rend comme il l'a trouvé.

import { copyFileSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { attendre, bouton, capturer, cdp, champ, clavier, doigt, ecrire, epreuves, juge, jusqua, lire, mesurer, ouvrirIphone, q, toucher } from "./cdp-iphone.mjs";

const fichier = join(process.env.BOOKLIBRE_ALBUM ?? "", "album.json");
const depart = fichier + ".avant-ajouts";
copyFileSync(fichier, depart);
const relire = () => JSON.parse(readFileSync(fichier, "utf8"));
const ecrit = async (test) => {
  // Après un rechargement, le serveur de dev sert ses photos avant d'écrire.
  for (let i = 0; i < 250; i++) {
    try {
      if (test(relire())) return true;
    } catch {
      // Lu pendant qu'il s'écrit.
    }
    await attendre(200);
  }
  return false;
};
const ok = q(".iphone-texte .iphone-nav-ok");
const nomme = (s) => `[...document.querySelectorAll("button")].find(b=>b.getAttribute("aria-label")===${JSON.stringify(s)})`;
const choix = (s) => `[...document.querySelectorAll(".iphone-ajouts button")].find(b=>b.querySelector("span").firstChild.textContent===${JSON.stringify(s)})`;
const fermer = `document.querySelector("[role=dialog] button[aria-label], [role=dialog] header button")`;
const centreDe = (s) => lire(`(()=>{const r=${q(s)}.getBoundingClientRect();return [r.x+r.width/2,r.y+r.height/2]})()`);
/** Glisser d'un point, en plusieurs pas, comme une main. */
const glisser = async (sel, dx, dy, milieu) => {
  await lire(`void ${q(sel)}.scrollIntoView({block:"nearest"})`);
  const [x, y] = await centreDe(sel);
  await doigt("touchStart", [[x, y]]);
  for (let i = 1; i <= 8; i++) {
    await doigt("touchMove", [[x + (dx * i) / 8, y + (dy * i) / 8]]);
    await attendre(16);
  }
  if (milieu) await capturer(milieu);
  await doigt("touchEnd", []);
  await attendre(500);
};

try {
  const album = relire();
  const p = album.spreads.findIndex((s) => s.slots.length === 4);
  // La quatrième photo montre des personnes : ses captures iraient au dépôt.
  album.spreads[p].slots[3].src = album.spreads[p].slots[0].src;
  delete album.spreads[p].objets;
  album.spreads.splice(p + 1, 0, { template: "texte", slots: [], text: "Un matin sans vent." });
  const pose = JSON.stringify(album, null, 2);

  await cdp("Page.enable");
  const CAS = { "": {}, se: { sens: "petit" }, "se-en": { sens: "petit", langue: "en-US" }, ax1: { corps: 28 }, "se-ax3": { sens: "petit", corps: 40 }, "se-ax3-en": { sens: "petit", corps: 40, langue: "en-US" } };
  const seul = process.env.CAS?.split(",");
  for (const [cas, reglage] of Object.entries(CAS)) {
    if (seul && !seul.includes(cas || "iphone")) continue;
    const mot = (fr, an) => (reglage.langue === "en-US" ? an : fr);
    const h = reglage.sens === "petit" ? 260 : 336;
    const nom = (s) => `${cas || "iphone"} ${s}`;
    const objets = () => relire().spreads[p].objets ?? [];
    const defaire = () => toucher(bouton(mot("Annuler", "Undo")));
    await lire(`sessionStorage.clear()`).catch(() => {});
    await cdp("Page.navigate", { url: "about:blank" });
    await attendre(1200);
    writeFileSync(fichier, pose);
    await ouvrirIphone(reglage);
    await jusqua(`!!${q(".iphone-album-tete")}`, "la fiche");
    await toucher(bouton(mot("Retoucher", "Edit")));
    await jusqua(`!!${q(".iphone-retouche-planche canvas")}`, "la planche");
    // La retouche s'ouvre sur la première planche qui a des photos.
    while (await lire(`!document.querySelector(".iphone-retouche-titre").textContent.trim().endsWith(" 1")`))
      await toucher(`document.querySelectorAll(".iphone-voisines button")[0]`);
    for (let i = 0; i < p; i++) await toucher(`document.querySelectorAll(".iphone-voisines button")[1]`);
    await mesurer(nom("01 barre"));

    // ---- un texte ----------------------------------------------------------
    await toucher(bouton(mot("Ajouter", "Add")));
    await mesurer(nom("02 ajouter"));
    await toucher(choix(mot("Texte", "Text")));
    juge(nom("le champ a le focus"), await lire(`document.activeElement===${champ}`));
    await clavier(h);
    await mesurer(nom("03 vide"));
    await ecrire("  ");
    await toucher(ok);
    await attendre(800);
    juge(nom("un texte vide ne reste pas"), objets().length === 0, objets());
    await clavier(0);
    await toucher(bouton(mot("Ajouter", "Add")));
    await toucher(choix(mot("Texte", "Text")));
    await clavier(h);
    await ecrire("Première baignade");
    await mesurer(nom("04 frappe"));
    await toucher(ok);
    await clavier(0);
    juge(nom("le texte s'écrit"), await ecrit((a) => a.spreads[p].objets?.[0]?.texte === "Première baignade"), objets());
    juge(nom("il est pris en main"), await lire(`!!${q(".iphone-calque-objet")}`));
    await mesurer(nom("05 pose"));

    let avant = objets()[0];
    await glisser(".iphone-calque-objet", 30, 40, nom("06 glisse"));
    juge(nom("il se glisse"), await ecrit((a) => a.spreads[p].objets[0].x > avant.x && a.spreads[p].objets[0].y < avant.y), [avant, objets()[0]]);
    await defaire();
    juge(nom("un geste, une annulation"), await ecrit((a) => a.spreads[p].objets[0].x === avant.x && a.spreads[p].objets[0].y === avant.y), [avant, objets()[0]]);
    juge(nom("il reste en main après l'annulation"), await lire(`!!${q(".iphone-calque-objet")}`));
    await glisser(".iphone-prise.elargir", -25, 0);
    juge(nom("il s'élargit"), await ecrit((a) => Math.abs(a.spreads[p].objets[0].w - avant.w) > 5), [avant, objets()[0]]);
    await glisser(".iphone-prise.tourner", 40, 15);
    juge(nom("il se tourne"), await ecrit((a) => Math.abs(a.spreads[p].objets[0].angle ?? 0) > 3), objets()[0]);
    await mesurer(nom("07 tourne"));
    await defaire();
    await ecrit((a) => !a.spreads[p].objets[0].angle);

    // ---- ses réglages ------------------------------------------------------
    await toucher(bouton(mot("Réglages", "Settings")));
    await mesurer(nom("08 reglages"));
    avant = objets()[0];
    await toucher(nomme(mot("Plus grand", "Larger")));
    juge(nom("sa taille"), await ecrit((a) => a.spreads[p].objets[0].taille_pt > avant.taille_pt), objets()[0]);
    await toucher(nomme(mot("Terracotta", "Terracotta")));
    juge(nom("sa couleur"), await ecrit((a) => !!a.spreads[p].objets[0].couleur), objets()[0]);
    await toucher(`document.querySelectorAll(".iphone-reglage button[aria-pressed]")[2]`);
    juge(nom("son alignement"), await ecrit((a) => a.spreads[p].objets[0].alignement === "droite"), objets()[0]);
    for (const [fr, an] of [["Moins large", "Narrower"], ["Tourner vers la gauche", "Rotate left"], ["Vers le bas", "Move down"]]) {
      const o = JSON.stringify(objets()[0]);
      await toucher(nomme(mot(fr, an)));
      juge(nom(fr), await ecrit((a) => JSON.stringify(a.spreads[p].objets[0]) !== o), objets()[0]);
    }
    await mesurer(nom("09 bas des reglages"));
    avant = objets()[0];
    await toucher(bouton(mot("Passer sur l’autre page", "Move to the other page")));
    juge(nom("l'autre page"), await ecrit((a) => Math.abs(a.spreads[p].objets[0].x - avant.x) > 100), objets()[0]);
    await toucher(`document.querySelector(".iphone-reglage .large:not([aria-pressed])")`);
    await attendre(500);
    await mesurer(nom("10 police"));
    await toucher(fermer);
    await toucher(fermer);

    // ---- le rouvrir en le touchant, le vider ---------------------------------
    await toucher(bouton(mot("Terminé", "Deselect")));
    juge(nom("il se pose"), await lire(`!${q(".iphone-calque-objet")}`));
    await mesurer(nom("11 termine"));
    await toucher(q(".iphone-retouche-objet"));
    juge(nom("un toucher le reprend"), await lire(`!!${q(".iphone-calque-objet")}`));
    await toucher(q(".iphone-calque-objet"));
    juge(nom("un second l'ouvre"), (await lire(`${champ}?.value ?? null`)) === "Première baignade");
    if (!cas) {
      await ecrire("Phrase en cours");
      await cdp("Page.reload");
      await attendre(1500);
      await jusqua(`!!${champ}`, "le champ repris");
      juge("la frappe se retrouve", (await lire(`${champ}.value`)) === "Phrase en cours", await lire(`${champ}.value`));
    }
    await ecrire("");
    await toucher(ok);
    juge(nom("vidé, il s'en va"), await ecrit((a) => !a.spreads[p].objets?.length), objets());
    if (cas) {
      await defaire();
      juge(nom("annuler le rend"), await ecrit((a) => a.spreads[p].objets?.length === 1), objets());
    }

    // ---- un sticker, un ornement ---------------------------------------------
    for (const [genre, fr, an] of [["sticker", "Sticker", "Sticker"], ["ornement", "Ornement", "Ornament"]]) {
      const n = objets().length;
      if (await lire(`!!${bouton(mot("Terminé", "Deselect"))}`)) await toucher(bouton(mot("Terminé", "Deselect")));
      await toucher(bouton(mot("Ajouter", "Add")));
      await toucher(choix(mot(fr, an)));
      await attendre(500);
      await mesurer(nom(`12 grille ${genre}`));
      await toucher(`document.querySelectorAll(".iphone-dessins button")[${genre === "sticker" ? 4 : 1}]`);
      juge(nom(`${genre} posé`), await ecrit((a) => a.spreads[p].objets?.[n]?.type === genre), objets());
      const o = objets()[n];
      await glisser(".iphone-prise.agrandir", 25, 25);
      juge(nom(`${genre} agrandi, proportions gardées`), await ecrit((a) => { const v = a.spreads[p].objets[n]; return v.w !== o.w && Math.abs(v.w / v.h - o.w / o.h) < 0.02; }), [o, objets()[n]]);
      await glisser(".iphone-calque-objet", 0, 30);
      await glisser(".iphone-prise.tourner", 30, 10);
      juge(nom(`${genre} tourné`), await ecrit((a) => !!a.spreads[p].objets[n].angle), objets()[n]);
      await mesurer(nom(`13 ${genre}`));
      await toucher(q(".iphone-calque-objet"));
      await mesurer(nom(`14 reglages ${genre}`));
      await toucher(fermer);
      if (genre === "ornement") {
        await toucher(bouton(mot("Retirer", "Remove")));
        juge(nom("l'ornement se retire"), await ecrit((a) => a.spreads[p].objets?.length === n), objets());
        await defaire();
        juge(nom("et revient"), await ecrit((a) => a.spreads[p].objets?.length === n + 1), objets());
      }
    }

    // ---- une page sans photo -------------------------------------------------
    await toucher(`document.querySelectorAll(".iphone-voisines button")[1]`);
    juge(nom("une page de texte reçoit un ajout"), await lire(`!${bouton(mot("Ajouter", "Add"))}.disabled`));
    await toucher(bouton(mot("Ajouter", "Add")));
    await toucher(choix("Sticker"));
    await toucher(`document.querySelectorAll(".iphone-dessins button")[0]`);
    juge(nom("il s'y pose"), await ecrit((a) => a.spreads[p + 1].objets?.length === 1));
    await mesurer(nom("15 page de texte"));
  }
} catch (e) {
  await capturer("erreur");
  juge("jusqu'au bout", false, String(e));
} finally {
  copyFileSync(depart, fichier);
  rmSync(depart);
}
for (const e of epreuves) console.log(e.ok ? "ok" : "ÉCHEC", e.nom);
process.exit(epreuves.every((e) => e.ok) ? 0 : 1);
