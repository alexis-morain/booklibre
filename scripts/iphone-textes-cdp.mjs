#!/usr/bin/env node
// Écrire dans le livre au doigt (i4c) : légende, chapitre, couverture, objets
// de l'ordinateur ; ce qui tient, ce qui déborde, ce qu'une page tuée retrouve.
// Puis les mêmes écrans sur un petit iPhone, en très grand texte, en anglais.
//
//   BOOKLIBRE_ALBUM=<copie jetable> CHROME=… node scripts/iphone-textes-cdp.mjs [captures/]
//
// Le clavier est simulé : la fenêtre visible perd la hauteur qu'il prend.
// **Il écrit dans l'album**, puis le rend comme il l'a trouvé.

import { copyFileSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { attendre, bouton, capturer, cdp, champ, clavier, ecrire, epreuves, juge, jusqua, lire, mesurer, ouvrirIphone, q, toucher } from "./cdp-iphone.mjs";

const fichier = join(process.env.BOOKLIBRE_ALBUM ?? "", "album.json");
const depart = fichier + ".avant-textes";
copyFileSync(fichier, depart);
const relire = () => JSON.parse(readFileSync(fichier, "utf8"));

const LONGUE = "Le sentier des douaniers longe la mer jusqu'à la tour génoise, puis il remonte dans le maquis où l'on perd le balisage deux fois avant de retrouver la crique et le petit bateau bleu.";
const place = () => lire(`${q(".iphone-texte-place")}?.textContent ?? null`);
const okGrise = () => lire(`${q(".iphone-texte .iphone-nav-ok")}.disabled`);
const ligne = (nom, verbe) =>
  `[...document.querySelectorAll(".iphone-ligne-action")].filter(l=>l.querySelector("dt").textContent===${JSON.stringify(nom)}).flatMap(l=>[...l.querySelectorAll("button")]).find(b=>${verbe ? `b.textContent===${JSON.stringify(verbe)}` : "true"})`;
const ok = q(".iphone-texte .iphone-nav-ok");
const attendreEcrit = async (test) => {
  for (let i = 0; i < 40; i++) {
    try {
      if (test(relire())) return true;
    } catch {
      // Lu pendant qu'il s'écrit.
    }
    await attendre(200);
  }
  return false;
};
const fiche = async () => jusqua(`!!${q(".iphone-album-tete")}`, "la fiche");

try {
  const album = relire();
  // Le banc choisit la photo de couverture : la copie part sans.
  delete album.cover?.photo;
  // Une photo au bas d'une page, avec marge ; un texte et un ornement posés par
  // l'ordinateur ; une page de texte et un faux-titre.
  const p = album.spreads.findIndex((s) => s.slots.length === 4);
  // La quatrième photo montre des personnes : ses captures iraient au dépôt.
  album.spreads[p].slots[3].src = album.spreads[p].slots[0].src;
  album.spreads[p].objets = [
    { x: 20, y: 6, w: 60, h: 12, angle: 0, type: "texte", texte: "Première baignade", taille_pt: 12 },
    { x: 250, y: 6, w: 20, h: 12, angle: 8, type: "ornement", pack: "colophon", id: "filet" },
  ];
  album.spreads.splice(p + 1, 0, { template: "texte", slots: [], text: "Un matin sans vent." });
  const pose = JSON.stringify(album, null, 2);

  await cdp("Page.enable");
  const CAS = { "": {}, se: { sens: "petit" }, "se-en": { sens: "petit", langue: "en-US" }, ax1: { corps: 28 }, "se-ax3": { sens: "petit", corps: 40 }, "se-ax3-en": { sens: "petit", corps: 40, langue: "en-US" } };
  const seul = process.env.CAS?.split(",");
  for (const [cas, reglage] of Object.entries(CAS)) {
    if (seul && !seul.includes(cas || "iphone")) continue;
    const en = reglage.langue === "en-US";
    const mot = (fr, an) => (en ? an : fr);
    const h = reglage.sens === "petit" ? 260 : 336;
    const nom = (s) => `${cas || "iphone"} ${s}`;
    await lire(`sessionStorage.clear()`).catch(() => {});
    await cdp("Page.navigate", { url: "about:blank" });
    await attendre(1200);
    writeFileSync(fichier, pose);
    await ouvrirIphone(reglage);
    await fiche();

    // ---- la légende --------------------------------------------------------
    await toucher(bouton(mot("Retoucher", "Edit")));
    await jusqua(`!!${q(".iphone-retouche-planche canvas")}`, "la planche");
    for (let i = 0; i < p; i++) await toucher(`document.querySelectorAll(".iphone-voisines button")[1]`);
    await mesurer(nom("01 planche"));
    // La dernière photo qui a de la place dessous.
    let n = -1;
    for (let i = 3; i >= 0 && n < 0; i--) {
      await toucher(`document.querySelectorAll(".iphone-retouche-case")[${i}]`);
      if (await lire(`!!${ligne(mot("Légende", "Caption"))}`)) n = i;
    }
    juge(nom("une photo se légende"), n >= 0, n);
    await mesurer(nom("02 lignes"));
    await toucher(ligne(mot("Légende", "Caption")));
    juge(nom("le champ a le focus"), await lire(`document.activeElement===${champ}`));
    await clavier(h);
    await mesurer(nom("03 legende vide"));
    juge(nom("la place se dit avant d'écrire"), /\d/.test((await place()) ?? ""), await place());
    await ecrire("La crique au matin 🌊");
    await mesurer(nom("04 legende"));
    await ecrire(LONGUE);
    await mesurer(nom("05 trop long"));
    juge(nom("175 signes : OK attend"), await okGrise());
    await toucher(bouton(mot("Garder ce qui tient", "Keep what fits")));
    const tenu = await lire(`${champ}.value`);
    juge(nom("ce qui tient reste"), !(await okGrise()) && LONGUE.startsWith(tenu) && tenu.length > 10, tenu);
    await toucher(ok);
    juge(nom("la légende s'écrit"), await attendreEcrit((a) => a.spreads[p].slots[n].caption === tenu), relire().spreads[p].slots[n].caption);

    // Le menu de la photo mène au même écran.
    await clavier(0);
    await toucher(bouton(mot("Plus", "More")));
    await toucher(`[...document.querySelectorAll(".iphone-menu button")].find(b=>b.textContent===${JSON.stringify(mot("Légende", "Caption"))})`);
    juge(nom("« Plus » mène à la légende"), (await lire(`${champ}?.value ?? null`)) === tenu);
    await toucher(bouton(mot("Annuler", "Cancel")));

    // ---- la taille et la police de toutes les légendes ---------------------
    // La phrase commencée attend le retour, et se voit dans l'aperçu.
    const style = bouton(mot("Taille et police", "Size and font"));
    const taille = (fr, an) => `[...document.querySelectorAll("[role=dialog] [role=radio]")].find(b=>b.textContent===${JSON.stringify(mot(fr, an))})`;
    await toucher(ligne(mot("Légende", "Caption")));
    await clavier(h);
    await ecrire("Phrase en attente");
    await mesurer(nom("05b bouton style"));
    await clavier(0);
    await toucher(style);
    await jusqua(`!!${q(".iphone-apercu-legende canvas")}`, "l'aperçu de la légende");
    juge(nom("la taille du livre est cochée"), await lire(`${taille("Normale", "Normal")}.getAttribute("aria-checked")==="true"`));
    await mesurer(nom("05c style normale"));
    for (const [id, fr, an] of [["grande", "Grande", "Large"], ["tres_grande", "Très grande", "Extra large"]]) {
      await toucher(taille(fr, an));
      juge(nom(`${id} s'écrit`), await attendreEcrit((a) => a.taille_legendes === id), relire().taille_legendes);
      juge(nom(`${id} est cochée`), await lire(`${taille(fr, an)}.getAttribute("aria-checked")==="true"`));
      await mesurer(nom(`05d style ${id}`));
    }
    await toucher(`document.querySelector("[role=dialog] .raccourcis-head button")`);
    juge(nom("la phrase commencée est revenue"), (await lire(`${champ}?.value ?? null`)) === "Phrase en attente", await lire(`${champ}?.value ?? null`));
    await toucher(bouton(mot("Annuler", "Cancel")));
    await mesurer(nom("05e planche tres grande"));
    // Deux pas : un par taille, et la clé s'en va avec le premier.
    const defaire = q(`.iphone-nav button[aria-label^="${mot("Annuler", "Undo")} :"], .iphone-nav button[aria-label^="${mot("Annuler", "Undo")}:"]`);
    await toucher(defaire);
    juge(nom("annuler rend la taille d'avant"), await attendreEcrit((a) => a.taille_legendes === "grande"), relire().taille_legendes);
    await toucher(defaire);
    juge(nom("annuler encore rend le livre normal"), await attendreEcrit((a) => !("taille_legendes" in a)), relire().taille_legendes);
    if (!(await lire(`!!${ligne(mot("Légende", "Caption"))}`))) await toucher(`document.querySelectorAll(".iphone-retouche-case")[${n}]`);

    if (!cas) {
      // ---- légende vidée : plus de champ dans le fichier --------------------
      await toucher(ligne("Légende"));
      await ecrire("");
      await toucher(ok);
      juge("légende vidée, champ absent", await attendreEcrit((a) => !("caption" in a.spreads[p].slots[n])), relire().spreads[p].slots[n]);
      await toucher(bouton("Annuler"));
      juge("annuler la rend", await attendreEcrit((a) => a.spreads[p].slots[n].caption === tenu));
      // Annuler ramène à la planche, sans photo choisie.
      await toucher(`document.querySelectorAll(".iphone-retouche-case")[${n}]`);

      // ---- une page tuée en pleine frappe -----------------------------------
      await toucher(ligne("Légende"));
      await ecrire("Phrase en cours");
      await cdp("Page.reload");
      await attendre(1500);
      await jusqua(`!!${champ}`, "le champ repris");
      juge("la frappe se retrouve", (await lire(`${champ}.value`)) === "Phrase en cours", await lire(`${champ}.value`));
      await toucher(bouton("Annuler"));
      await toucher(ligne("Légende"));
      juge("annuler oublie la frappe", (await lire(`${champ}.value`)) === tenu, await lire(`${champ}.value`));
      await toucher(bouton("Annuler"));

      // ---- la composition d'un mot (accent, dictée) -------------------------
      await toucher(ligne("Légende"));
      await lire(`${champ}.select()`);
      await cdp("Input.imeSetComposition", { text: "Forê", selectionStart: 4, selectionEnd: 4 });
      await cdp("Input.insertText", { text: "Forêt" });
      await attendre(300);
      juge("un mot composé arrive entier", (await lire(`${champ}.value`)) === "Forêt", await lire(`${champ}.value`));
      await toucher(bouton("Annuler"));
    }

    // ---- le chapitre -------------------------------------------------------
    await toucher(ligne(mot("Chapitre", "Chapter")));
    await clavier(h);
    await ecrire(mot("Vers le sud", "Heading south"));
    await mesurer(nom("06 chapitre"));
    await toucher(ok);
    juge(nom("le chapitre s'écrit"), await attendreEcrit((a) => a.spreads[p].caption === mot("Vers le sud", "Heading south")), relire().spreads[p].caption);

    // ---- les objets de l'ordinateur ----------------------------------------
    await clavier(0);
    await toucher(ligne(mot("Ajouts", "Extras")));
    await mesurer(nom("07 objets"));
    await toucher(`document.querySelector(".iphone-objets li button:last-of-type")`);
    juge(nom("un objet se retire"), await attendreEcrit((a) => a.spreads[p].objets?.length === 1), relire().spreads[p].objets);
    await mesurer(nom("08 retire"));

    // ---- la page de texte --------------------------------------------------
    await toucher(`document.querySelectorAll(".iphone-voisines button")[1]`);
    await toucher(ligne(mot("Texte de la page", "Page text")));
    await clavier(h);
    await ecrire(LONGUE + "\n\n" + LONGUE);
    await mesurer(nom("09 page"));
    juge(nom("la page se replie seule"), !(await okGrise()), await place());
    await toucher(ok);
    await clavier(0);
    juge(nom("la page s'écrit"), await attendreEcrit((a) => a.spreads[p + 1].text?.includes("douaniers")));

    // ---- la couverture -----------------------------------------------------
    for (let i = 0; i <= p + 1; i++) await toucher(`document.querySelectorAll(".iphone-voisines button")[0]`);
    await jusqua(`!!${q(".iphone-couv-table")}`, "la couverture");
    await mesurer(nom("10 couverture"));
    await toucher(ligne(mot("Titre", "Title")));
    await clavier(h);
    await ecrire("");
    juge(nom("un titre vide ne part pas"), await okGrise(), await place());
    await ecrire("Zażółć gęślą jaźń");
    await mesurer(nom("11 titre"));
    await toucher(ok);
    juge(nom("le titre s'écrit"), await attendreEcrit((a) => a.title === "Zażółć gęślą jaźń" || a.cover?.title === "Zażółć gęślą jaźń"), [relire().title, relire().cover]);
    await toucher(ligne(mot("Sous-titre", "Subtitle")));
    await ecrire(mot("Octobre 2013", "October 2013"));
    await mesurer(nom("12 sous-titre"));
    await toucher(ok);
    await clavier(0);

    // ---- la taille et la police d'un texte de couverture -------------------
    const plusGrand = `document.querySelector('[role=dialog] button[aria-label="${mot("Plus grand", "Larger")}"]')`;
    const fermerStyle = `document.querySelector("[role=dialog] .raccourcis-head button")`;
    for (const [fr, an, cle] of [["Titre", "Title", "title_taille_pt"], ["Sous-titre", "Subtitle", "subtitle_taille_pt"], ["Texte", "Text", "back_taille_pt"]]) {
      await toucher(ligne(mot(fr, an)));
      if (cle === "back_taille_pt") await ecrire("Phrase en attente");
      const frappe = await lire(`${champ}.value`);
      await toucher(bouton(mot("Taille et police", "Size and font")));
      juge(nom(`${fr} : l'aperçu est là`), await lire(`!!${q(".iphone-apercu-couv .iphone-face")}`));
      await toucher(plusGrand);
      juge(nom(`${fr} : la taille s'écrit`), await attendreEcrit((x) => x.cover?.[cle] > 0), relire().cover);
      await mesurer(nom(`12b style ${fr}`));
      // Le bandeau du geste ne couvre pas le bouton qu'on rappuie.
      juge(nom(`${fr} : « Plus grand » reste sous le doigt`), await lire(`(()=>{const b=${plusGrand};const r=b.getBoundingClientRect();
        return b.contains(document.elementFromPoint(r.x+r.width/2,r.y+r.height/2))&&b.contains(document.elementFromPoint(r.x+r.width/2,r.bottom-3))})()`));
      await toucher(fermerStyle);
      juge(nom(`${fr} : la frappe est revenue`), (await lire(`${champ}?.value ?? null`)) === frappe, await lire(`${champ}?.value ?? null`));
      await toucher(bouton(mot("Annuler", "Cancel")));
    }
    await mesurer(nom("12c couverture stylee"));
    await toucher(ligne("Photo", mot("Choisir", "Choose")));
    await attendre(900);
    await mesurer(nom("13 choix"));
    await toucher(`document.querySelectorAll(".iphone-choix-photo button")[0]`);
    juge(nom("la photo s'écrit"), await attendreEcrit((a) => !!a.cover?.photo?.src), relire().cover);
    await mesurer(nom("14 couverture"));
    await toucher(ligne("Photo", mot("Recadrer", "Crop")));
    juge(nom("la photo se recadre"), await lire(`!!${q(".iphone-recadrage")}`));
    await attendre(600);
    await capturer(nom("15 recadrer"));
    await toucher(`[...document.querySelectorAll(".iphone-recadrage button")].find(b=>/^(Annuler|Cancel)$/.test(b.textContent.trim()))`);
    await toucher(ligne(mot("Texte", "Text")));
    await clavier(h);
    await ecrire(LONGUE);
    await mesurer(nom("16 quatrieme"));
    await toucher(ok);
    await clavier(0);
    juge(nom("la quatrième s'écrit"), await attendreEcrit((a) => a.cover?.back_text === LONGUE), relire().cover);
    const haut = await lire(`${q(".iphone-couv-verso")}.getBoundingClientRect().top / innerHeight`);
    juge(nom("après « OK », la quatrième est sous les yeux"), haut >= 0 && haut < 0.5, haut);
    await mesurer(nom("17 quatrieme posee"));

    // ---- la photo de la quatrième : sa taille, sa place --------------------
    const parmi = (fr, an) => `[...document.querySelectorAll("[role=radio]")].find(b=>b.textContent===${JSON.stringify(mot(fr, an))})`;
    await toucher(ligne("Photo", mot("Ajouter", "Add")));
    await attendre(900);
    await toucher(`document.querySelectorAll(".iphone-choix-photo button")[0]`);
    juge(nom("la photo de quatrième s'écrit"), await attendreEcrit((a) => !!a.cover?.back_photo), relire().cover);
    await toucher(parmi("Petite", "Small"));
    juge(nom("sa taille s'écrit"), await attendreEcrit((a) => a.cover?.back_photo?.taille === "petite"), relire().cover);
    await toucher(parmi("En bas", "Bottom"));
    juge(nom("sa place s'écrit"), await attendreEcrit((a) => a.cover?.back_photo?.position === "bas"), relire().cover);
    await mesurer(nom("17b photo de quatrieme"));

    if (!cas) {
      await toucher(ligne("Titre"));
      await clavier(h);
      await ecrire("كورسيكا في الخريف");
      await mesurer("iphone 18 titre arabe");
      juge("un titre arabe se lit de droite à gauche", await lire(`${champ}.matches(":dir(rtl)")`));
      // Les signes que la police ignore viennent du moteur : au simulateur.
      await toucher(bouton("Annuler"));
      await clavier(0);
      const avant = relire();
      await toucher(q(".iphone-retouche .iphone-nav-ok"));
      await fiche();
      await mesurer("iphone 19 fiche");
      juge("sortir n'écrit rien de plus", JSON.stringify(relire()) === JSON.stringify(avant));
      await toucher(bouton("Couverture"));
      juge("la fiche mène à la couverture", await lire(`!!${q(".iphone-couv-table")}`));
    }
  }

  // ---- le pire album : tout ce qu'un ordinateur a pu écrire de trop ----------
  const pire = structuredClone(album);
  pire.title = "Zoé, Bartholomé & Aleksandra : Llanfairpwllgwyngyll, Saint-Rémy-de-Provence et retour par les gorges du Verdon";
  pire.cover = {
    title: pire.title,
    subtitle: "Du samedi 5 juillet au dimanche 17 août 2025, à vélo, en train et beaucoup à pied",
    back_text: `${LONGUE} 🌊\n\n`.repeat(6),
  };
  pire.spreads[p].caption = LONGUE;
  pire.spreads[p].slots.forEach((s, i) => (s.caption = i % 2 ? "على الطريق الساحلي نحو البرج القديم ثم العودة مساءً إلى المرفأ" : LONGUE));
  pire.spreads[p].objets = Array.from({ length: 14 }, (_, i) => ({
    x: 10 + i * 27, y: 4, w: 24, h: 8, angle: 0, type: "texte", taille_pt: 9,
    texte: ["https://www.saint-remy-de-provence-tourisme.example.com/randonnees/2025", "J", "", "Première\nbaignade"][i % 4],
  }));
  pire.spreads[p + 1].text = `${LONGUE}\n`.repeat(20);
  for (const [cas, reglage] of Object.entries({ pire: {}, "pire-ax3": { sens: "petit", corps: 40 } })) {
    if (seul && !seul.includes(cas)) continue;
    const nom = (s) => `${cas} ${s}`;
    await lire(`sessionStorage.clear()`).catch(() => {});
    await cdp("Page.navigate", { url: "about:blank" });
    await attendre(1200);
    writeFileSync(fichier, JSON.stringify(pire, null, 2));
    await ouvrirIphone(reglage);
    await fiche();
    await mesurer(nom("01 fiche"));
    await toucher(bouton("Retoucher"));
    await jusqua(`!!${q(".iphone-retouche-planche canvas")}`, "la planche");
    for (let i = 0; i < p; i++) await toucher(`document.querySelectorAll(".iphone-voisines button")[1]`);
    for (let i = 3; i >= 0; i--) {
      await toucher(`document.querySelectorAll(".iphone-retouche-case")[${i}]`);
      if (await lire(`!!${ligne("Légende")}`)) break;
    }
    await mesurer(nom("02 lignes"));
    await toucher(ligne("Légende"));
    await clavier(reglage.sens ? 260 : 336);
    await mesurer(nom("03 legende"));
    juge(nom("un texte déjà trop long s'ouvre entier"), (await lire(`${champ}.value.length`)) > 60);
    await toucher(bouton("Annuler"));
    await clavier(0);
    await toucher(ligne("Ajouts"));
    await mesurer(nom("04 objets"));
    juge(nom("quatorze objets se listent"), (await lire(`document.querySelectorAll(".iphone-objets li").length`)) === 14);
    await toucher(`[...document.querySelectorAll("[role=dialog] button")].find(b=>/^(OK|Fermer|Terminé)$/.test(b.textContent.trim()))`);
    await toucher(`document.querySelectorAll(".iphone-voisines button")[1]`);
    await mesurer(nom("05 page"));
    await toucher(ligne("Texte de la page"));
    await clavier(reglage.sens ? 260 : 336);
    await mesurer(nom("06 page ouverte"));
    await toucher(bouton("Annuler"));
    await clavier(0);
    for (let i = 0; i <= p + 1; i++) await toucher(`document.querySelectorAll(".iphone-voisines button")[0]`);
    await jusqua(`!!${q(".iphone-couv-table")}`, "la couverture");
    await mesurer(nom("07 couverture"));
    await lire(`void(${q(".iphone-couv-verso")}.scrollIntoView())`);
    await mesurer(nom("08 verso"));
    await toucher(ligne("Titre"));
    await clavier(reglage.sens ? 260 : 336);
    await mesurer(nom("09 titre"));
    await toucher(bouton("Annuler"));
    await clavier(0);
    juge(nom("regarder n'écrit rien"), JSON.stringify(relire()) === JSON.stringify(pire));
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
