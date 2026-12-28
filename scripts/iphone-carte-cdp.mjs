#!/usr/bin/env node
// La carte au doigt : la poser, la glisser, l'agrandir, l'ouvrir, cadrer à deux
// doigts, déplacer une épingle, régler un lieu, en ajouter, en retirer, écrire
// un titre, et la retrouver après une page tuée. Puis les mêmes écrans sur un
// petit iPhone, en très grand texte, en anglais.
//
//   BOOKLIBRE_ALBUM=<copie jetable> CHROME=… node scripts/iphone-carte-cdp.mjs [captures/]
//
// Les photos de l'album doivent dire où elles ont été prises (deux lieux au
// moins). `sans-lieu` les retire toutes : c'est la carte vide. `ensemble` met la carte
// sur une planche qui porte une photo assombrie et le titre du chapitre en grand.
//
// **Il écrit dans l'album**, puis le rend comme il l'a trouvé.

import { copyFileSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { attendre, bouton, capturer, cdp, clavier, doigt, epreuves, juge, jusqua, lire, mesurer, ouvrirIphone, q, toucher } from "./cdp-iphone.mjs";

const fichier = join(process.env.BOOKLIBRE_ALBUM ?? "", "album.json");
const depart = fichier + ".avant-carte";
copyFileSync(fichier, depart);
const relire = () => JSON.parse(readFileSync(fichier, "utf8"));
const ecrit = async (test, essais = 100) => {
  for (let i = 0; i < essais; i++) {
    try {
      if (test(relire())) return true;
    } catch {
      // Lu pendant qu'il s'écrit.
    }
    await attendre(200);
  }
  return false;
};
const nomme = (s) => `[...document.querySelectorAll("button,input,select")].find(b=>b.getAttribute("aria-label")===${JSON.stringify(s)})`;
const ligne = (s) => `[...document.querySelectorAll(".iphone-carte label")].find(l=>l.textContent.trim().startsWith(${JSON.stringify(s)})).querySelector("input,select")`;
const choix = (s) => `[...document.querySelectorAll(".iphone-ajouts button")].find(b=>b.querySelector("span").firstChild.textContent===${JSON.stringify(s)})`;
const fermer = `document.querySelector("[role=dialog] button[aria-label], [role=dialog] header button")`;
const ok = q(".iphone-carte .iphone-nav-ok");
const boite = (sel) => lire(`(()=>{const r=${sel}.getBoundingClientRect();return {x:r.x+r.width/2,y:r.y+r.height/2,w:r.width,h:r.height}})()`);
/** Un geste en huit pas, d'un ou de deux doigts. */
const geste = async (de, a, fin = "touchEnd", milieu) => {
  await doigt("touchStart", de.slice(0, 1));
  if (de.length > 1) await doigt("touchStart", de);
  for (let i = 1; i <= 8; i++) {
    await doigt("touchMove", de.map(([x, y], k) => [x + ((a[k][0] - x) * i) / 8, y + ((a[k][1] - y) * i) / 8]));
    await attendre(16);
  }
  if (milieu) await milieu();
  await doigt(fin, []);
  await attendre(700);
};
const glisser = async (sel, dx, dy, ...r) => {
  await lire(`void ${sel}.scrollIntoView({block:"nearest"})`);
  const { x, y } = await boite(sel);
  await geste([[x, y]], [[x + dx, y + dy]], ...r);
};
/** Écrire dans un champ, clavier sorti. */
const taper = async (sel, texte, h, capture) => {
  await toucher(sel);
  await clavier(h);
  await attendre(300);
  await lire(`${sel}.select()`);
  await cdp("Input.insertText", { text: texte });
  if (capture) await mesurer(capture);
};
const valider = async () => {
  for (const type of ["keyDown", "keyUp"]) await cdp("Input.dispatchKeyEvent", { type, key: "Enter", code: "Enter", windowsVirtualKeyCode: 13 });
  await attendre(300);
  await clavier(0);
  await attendre(300);
};
const choisir = async (sel, v) => {
  await lire(`void (()=>{const s=${sel};Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype,"value").set.call(s,${JSON.stringify(v)});s.dispatchEvent(new Event("change",{bubbles:true}))})()`);
  await attendre(500);
};

try {
  const album = relire();
  album.spreads.splice(0, 1, { template: "vide", slots: [] }, { template: "vide", slots: [], objets: [{ x: 14, y: 14, w: 180, h: 180, type: "carte", debut: 0, fin: 5 }] });
  const pose = JSON.stringify(album, null, 2);
  const nue = JSON.stringify({ ...album, spreads: album.spreads.slice(0, 1).concat(album.spreads.slice(0, 1)) }, null, 2);

  await cdp("Page.enable");
  const CAS = { "": {}, se: { sens: "petit" }, "se-en": { sens: "petit", langue: "en-US" }, ax1: { corps: 28 }, "se-ax3": { sens: "petit", corps: 40 }, "sans-lieu": { nue: true }, ensemble: { ensemble: true } };
  const seul = process.env.CAS?.split(",");
  for (const [cas, reglage] of Object.entries(CAS)) {
    if (seul && !seul.includes(cas || "iphone")) continue;
    const mot = (fr, an) => (reglage.langue === "en-US" ? an : fr);
    const h = reglage.sens === "petit" ? 260 : 336;
    const nom = (s) => `${cas || "iphone"} ${s}`;
    const carte = (a = relire()) => a.spreads[0].objets?.[0];
    const regl = (a) => carte(a)?.reglages ?? {};
    const defaire = () => toucher(`document.querySelector(".iphone-nav-pas button")`);
    /** Le geste change la carte d'un pas, et annuler rend celle d'avant. */
    const unPas = async (quoi, faire, test) => {
      await attendre(400);
      const avant = JSON.stringify(carte());
      await faire();
      juge(nom(quoi), await ecrit((a) => JSON.stringify(carte(a)) !== avant && test(carte(a), JSON.parse(avant))), carte());
      await defaire();
      juge(nom(quoi + ", annulé d'un pas"), await ecrit((a) => JSON.stringify(carte(a)) === avant), [avant, carte()]);
    };
    await lire(`sessionStorage.clear()`).catch(() => {});
    await cdp("Page.navigate", { url: "about:blank" });
    await attendre(1200);
    writeFileSync(fichier, reglage.nue ? nue : pose);
    await ouvrirIphone(reglage);
    await jusqua(`!!${q(".iphone-album-tete")}`, "la fiche");
    await toucher(bouton(mot("Retoucher", "Edit")));
    await jusqua(`!!${q(".iphone-retouche-planche canvas")}`, "la planche");
    while (await lire(`!document.querySelector(".iphone-retouche-titre").textContent.trim().endsWith(" 1")`))
      await toucher(`document.querySelectorAll(".iphone-voisines button")[0]`);

    if (reglage.ensemble) {
      const n = relire().spreads.findIndex((s) => s.slots.length === 1);
      const la = (a = relire()) => a.spreads[n];
      const bloc = (a) => la(a).objets?.find((o) => o.type === "texte");
      const posee = (a) => la(a).objets?.find((o) => o.type === "carte");
      const garde = (a) => la(a).slots[0].voile === true && bloc(a)?.chapitre === true && la(a).caption === bloc(a).texte;
      while (await lire(`!document.querySelector(".iphone-retouche-titre").textContent.trim().endsWith(" ${n + 1}")`))
        await toucher(`document.querySelectorAll(".iphone-voisines button")[1]`);
      const ajouter = async (quoi) => {
        await toucher(bouton("Ajouter"));
        await toucher(choix(quoi));
      };
      await ajouter("Carte");
      juge(nom("la carte se pose"), await ecrit((a) => !!posee(a)), la());
      await toucher(bouton("Terminé"));

      await toucher(q(".iphone-retouche-case"));
      await toucher(bouton("Plus"));
      await toucher(bouton("Assombrir le bas"));
      juge(nom("la photo s'assombrit"), await ecrit((a) => la(a).slots[0].voile === true && !!posee(a)), la());
      await mesurer(nom("01 voile"));

      await ajouter("Texte");
      await clavier(h);
      await cdp("Input.insertText", { text: "Le port de Calvi" });
      await toucher(q(".iphone-nav-ok"));
      await clavier(0);
      await jusqua(`!!${q(".iphone-calque-objet")}`, "le texte en main");
      await toucher(bouton("Réglages"));
      await toucher(nomme("Titre du chapitre"));
      juge(nom("le texte devient le titre du chapitre"), await ecrit((a) => garde(a) && la(a).caption === "Le port de Calvi"), la());
      await toucher(fermer);
      await toucher(bouton("Terminé"));
      await mesurer(nom("02 les trois"));

      const carteSurPage = `[...document.querySelectorAll(".iphone-retouche-objet")].find(b=>/^Carte/.test(b.getAttribute("aria-label")))`;
      // Le titre passe devant son milieu : on la prend par un coin.
      const coin = await boite(carteSurPage);
      await doigt("touchStart", [[coin.x - coin.w / 2 + 16, coin.y - coin.h / 2 + 16]]);
      await doigt("touchEnd", []);
      await jusqua(`!!${q(".iphone-calque-objet")}`, "la carte en main");
      const avant = JSON.stringify(la());
      const x = posee(relire()).x;
      await glisser(q(".iphone-calque-objet"), 14, 10);
      juge(nom("la carte se glisse, le reste ne bouge pas"), await ecrit((a) => posee(a).x !== x && garde(a)), la());
      await defaire();
      juge(nom("un pas la rend"), await ecrit((a) => JSON.stringify(la(a)) === avant), [avant, la()]);
      await toucher(`[...document.querySelectorAll(".iphone-outils button")].find(b=>b.textContent.trim()==="Modifier")`);
      await jusqua(`!!${q(".iphone-carte .carte-poignee")}`, "l'écran de la carte");
      await toucher(ligne("Cadre"));
      juge(nom("la carte se règle, le reste ne bouge pas"), await ecrit((a) => posee(a).reglages?.cadre === true && garde(a)), la());
      await toucher(ok);
      for (const [quoi, test] of [
        ["le cadre s'annule", (a) => !posee(a).reglages?.cadre && garde(a)],
        ["puis le titre", (a) => !bloc(a)?.chapitre && la(a).slots[0].voile === true && !!posee(a)],
        ["puis le texte", (a) => !bloc(a) && la(a).slots[0].voile === true && !!posee(a)],
        ["puis le voile", (a) => !la(a).slots[0].voile && !!posee(a)],
        ["puis la carte", (a) => !posee(a)],
      ]) {
        await defaire();
        juge(nom(quoi), await ecrit(test), la());
      }
      continue;
    }

    // ---- la poser ------------------------------------------------------------
    await toucher(bouton(mot("Ajouter", "Add")));
    await mesurer(nom("01 ajouter"));
    await toucher(choix(mot("Carte", "Map")));
    juge(nom("la carte se pose"), await ecrit((a) => carte(a)?.type === "carte" && carte(a).source === "photos"), relire().spreads[0]);

    if (reglage.nue) {
      await jusqua(`!!${q(".iphone-carte")}`, "l'écran de la carte vide");
      juge(nom("elle dit pourquoi elle est vide"), await lire(`!!${q(".iphone-carte-raison")}`));
      await mesurer(nom("02 vide"));
      for (const ville of ["Ajaccio", "Bastia"]) {
        await taper(q(".carte-ajout input"), ville, h);
        await jusqua(`!!${q(".carte-villes button")}`, "les villes");
        await toucher(q(".carte-villes button"));
        await clavier(0);
      }
      juge(nom("deux lieux ajoutés"), await ecrit((a) => regl(a).ajoutes?.length === 2), carte());
      await jusqua(`!!${q(".iphone-carte .carte-cadreur svg path")}`, "la carte dessinée");
      juge(nom("elle ne se dit plus vide"), await lire(`!${q(".iphone-carte-raison")}`));
      await mesurer(nom("03 deux lieux"));
      continue;
    }

    juge(nom("elle est prise en main"), await lire(`!!${q(".iphone-calque-objet")}`));
    await attendre(1500);
    await mesurer(nom("02 carte choisie"));
    await unPas("elle se glisse", () => glisser(q(".iphone-calque-objet"), -30, 12), (c, a) => c.x !== a.x);
    await unPas("elle change de taille, proportions gardées", () => glisser(q(".iphone-prise.agrandir"), -40, -40), (c, a) => Math.abs(c.w - a.w) > 5 && Math.abs(c.w / c.h - a.w / a.h) < 0.02);
    const tenue = JSON.stringify(carte());
    await glisser(q(".iphone-calque-objet"), -30, 12, "touchCancel");
    juge(nom("un geste coupé n'a pas eu lieu"), JSON.stringify(carte()) === tenue, carte());

    // ---- sa feuille de taille et de place -------------------------------------
    // La barre est sous la feuille : on la ferme pour annuler.
    const feuille = () => toucher(bouton(mot("Réglages", "Settings")));
    await feuille();
    await mesurer(nom("03 feuille"));
    await toucher(fermer);
    await unPas("un bouton la réduit", async () => {
      await feuille();
      await toucher(nomme(mot("Plus petit", "Smaller")));
      await toucher(fermer);
    }, (c, a) => c.w < a.w);
    await unPas("un bouton la pousse", async () => {
      await feuille();
      await toucher(nomme(mot("Vers la gauche", "Move left")));
      await toucher(fermer);
    }, (c, a) => c.x < a.x);

    // ---- son écran -------------------------------------------------------------
    await toucher(q(".iphone-calque-objet"));
    await jusqua(`document.querySelectorAll(".iphone-carte .carte-poignee").length>1`, "les épingles");
    await mesurer(nom("04 ecran"));
    const vue = q(".iphone-carte .carte-cadreur");
    const id = await lire(`${q(".carte-poignee")}.dataset.poignee`);
    const poignee = q(`[data-poignee="${id}"]`);
    juge(nom("l'aperçu est assez grand"), (await boite(vue)).h > 200, await boite(vue));

    const c = await boite(vue);
    // Loin des épingles : le bord gauche, à mi-hauteur.
    const fond = [c.x - c.w / 2 + 14, c.y + c.h / 2 - 14];
    await unPas("le fond cadre", () => geste([fond], [[fond[0] + 40, fond[1] - 40]]), (o) => !!o.reglages?.cadrage);
    const pince = [fond, [c.x + c.w / 2 - 14, c.y - c.h / 2 + 14]];
    const serre = [[c.x - 30, c.y + 30], [c.x + 30, c.y - 30]];
    await toucher(nomme(mot("Rapprocher", "Zoom in")));
    juge(nom("un bouton rapproche"), await ecrit((a) => !!regl(a).cadrage), carte());
    await attendre(1200);
    await unPas("deux doigts éloignent", () => geste(pince, serre), (o, a) => o.reglages.cadrage.demi_km > a.reglages.cadrage.demi_km * 1.3);
    await defaire();
    await ecrit((a) => !regl(a).cadrage);
    await attendre(1200);
    const calme = JSON.stringify(carte());
    await geste(pince, serre, "touchCancel");
    juge(nom("un pincement coupé n'a pas eu lieu"), JSON.stringify(carte()) === calme && (await lire(`!${q(".carte-cadreur.en-geste")}`)), carte());
    await geste([fond], [[fond[0] + 40, fond[1]]], "touchEnd", () => lire(`document.dispatchEvent(new Event("visibilitychange"))`));
    await attendre(500);
    juge(nom("l'app quittée coupe le geste"), JSON.stringify(carte()) === calme, carte());

    await unPas("une épingle se déplace", () => glisser(poignee, 24, -18, "touchEnd", () => (cas ? null : capturer(nom("05 epingle glissee")))), (o) => !!o.reglages?.lieux?.[id]?.position);

    // ---- un lieu ----------------------------------------------------------------
    await attendre(800);
    await toucher(poignee);
    juge(nom("toucher l'épingle ouvre le lieu"), await lire(`!!${q(".carte-lieu.ouvert")}`));
    await mesurer(nom("06 lieu"));
    const lieu = (o) => o.reglages?.lieux?.[id] ?? {};
    const det = (s) => `[...document.querySelectorAll(".carte-lieu-details button")].find(b=>b.textContent.trim()===${JSON.stringify(s)}||b.getAttribute("aria-label")===${JSON.stringify(s)})`;
    await unPas("une note", async () => {
      await taper(q(".carte-lieu-details input[type=text]"), "Trois nuits au port", h, nom("07 note au clavier"));
      await valider();
    }, (o) => lieu(o).note === "Trois nuits au port");
    const selects = `document.querySelectorAll(".carte-lieu-details select")`;
    await unPas("le côté du nom", () => choisir(`${selects}[0]`, "gauche"), (o) => lieu(o).cote === "gauche");
    await unPas("sa forme", () => choisir(`${selects}[1]`, "disque"), (o) => lieu(o).forme === "disque");
    await unPas("sa taille", () => glisser(q(".carte-lieu-details input[type=range]"), 60, 0), (o) => lieu(o).taille_mm > 0);
    await unPas("sa couleur", () => lire(`void (()=>{const e=${q(".carte-lieu-details input[type=color]")};e.value="#1f5f8b";e.dispatchEvent(new Event("change",{bubbles:true}))})()`), (o) => lieu(o).couleur === "#1f5f8b");
    await unPas("un bouton le descend dans la liste", () => toucher(det(mot("Descendre", "Move later"))), (o) => o.reglages.ordre?.[1] === id || o.reglages.ordre?.length > 0);
    await toucher(det(mot("Vers la droite", "Move right")));
    juge(nom("un bouton déplace l'épingle"), await ecrit((a) => !!lieu(carte(a)).position), carte());
    await attendre(800);
    await mesurer(nom("08 bas du lieu"));
    await toucher(det(mot("Rendre sa position", "Put it back")));
    juge(nom("sa position se rend"), await ecrit((a) => !lieu(carte(a)).position), carte());
    await unPas("il se masque", () => toucher(`document.querySelector(".carte-lieu.ouvert .carte-lieu-case input")`), (o) => lieu(o).masque === true);

    // ---- en ajouter ---------------------------------------------------------------
    await taper(q(".carte-ajout input"), "Corte", h);
    await jusqua(`!!${q(".carte-villes button")}`, "les villes");
    await mesurer(nom("09 recherche"));
    await toucher(q(".carte-villes button"));
    juge(nom("une ville s'ajoute"), await ecrit((a) => regl(a).ajoutes?.length === 1), carte());
    await clavier(0);
    await attendre(1000);
    await toucher(bouton(mot("Placer un lieu sur l’aperçu", "Place one on the preview")));
    await mesurer(nom("10 placer"));
    await geste([[c.x, c.y + 20]], [[c.x + 10, c.y + 24]]);
    juge(nom("un lieu se pose sur l'aperçu"), await ecrit((a) => regl(a).ajoutes?.length === 2), carte());
    await attendre(1000);
    await mesurer(nom("11 lieu pose"));
    await toucher(det(mot("Supprimer", "Delete")));
    juge(nom("il se supprime"), await ecrit((a) => regl(a).ajoutes?.length === 1), carte());

    // ---- la carte entière -----------------------------------------------------------
    await taper(nomme(mot("Titre", "Title")), "Notre Corse", h, nom("12 titre"));
    await valider();
    await taper(nomme(mot("Sous-titre", "Subtitle")), "Automne 2013", h);
    await valider();
    juge(nom("titre et sous-titre"), await ecrit((a) => regl(a).titre === "Notre Corse" && regl(a).sous_titre === "Automne 2013"), regl());
    await unPas("le cadre", () => toucher(ligne(mot("Cadre", "Frame"))), (o) => o.reglages.cadre === true);
    await unPas("l'échelle", () => toucher(ligne(mot("Échelle", "Scale"))), (o) => o.reglages.echelle === true);
    await toucher(ligne(mot("Relier les lieux", "Link the places")));
    juge(nom("le trajet"), await ecrit((a) => regl(a).relier === true), regl());
    await choisir(ligne(mot("Tracé", "Line")), "courbe").catch((e) => juge(nom("le tracé"), false, String(e)));
    juge(nom("le trajet se courbe"), await ecrit((a) => regl(a).trajet?.courbe === true), regl());
    await mesurer(nom("13 trajet"));
    await toucher(`document.querySelectorAll(".iphone-carte .carte-palette")[3]`);
    juge(nom("les encres"), await ecrit((a) => !!regl(a).palette), regl());
    await mesurer(nom("14 encres"));

    // ---- une page tuée par iOS --------------------------------------------------------
    await toucher(poignee);
    await cdp("Page.reload");
    await attendre(1500);
    await jusqua(`document.querySelectorAll(".iphone-carte .carte-poignee").length>1`, "la carte rouverte");
    juge(nom("la carte et son lieu se retrouvent"), await lire(`!!${q(".carte-lieu.ouvert")}`));
    await toucher(ok);
    juge(nom("OK rend la planche"), await lire(`!!${q(".iphone-calque-objet")}`));
    await attendre(800);
    await mesurer(nom("15 planche"));
    await toucher(bouton(mot("Retirer", "Remove")));
    juge(nom("elle se retire"), await ecrit((a) => !a.spreads[0].objets?.length), relire().spreads[0]);
    await defaire();
    juge(nom("et revient avec ses réglages"), await ecrit((a) => regl(a).titre === "Notre Corse"), carte());

    // ---- la carte d'un voyage ------------------------------------------------------------
    await toucher(`document.querySelectorAll(".iphone-voisines button")[1]`);
    await toucher(q(".iphone-retouche-objet"));
    await toucher(bouton(mot("Modifier", "Edit")));
    await jusqua(`!!${q(".iphone-carte")}`, "la carte du voyage");
    juge(nom("un voyage garde ses étapes, et le dit"), await lire(`!${q(".carte-ajout")} && document.querySelector(".iphone-carte").textContent.includes(${JSON.stringify(mot("suit les étapes du voyage", "follows the steps of the journey"))})`));
    await mesurer(nom("16 voyage"));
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
