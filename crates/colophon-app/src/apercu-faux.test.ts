// Le faux Worker d'aperçu du harnais : le contrat rejoué en mémoire. S'il
// dérive, le harnais enseigne à l'écran un comportement que le vrai Worker n'a
// pas.

import { describe, expect, it } from "vitest";
import { creerFauxApercu } from "./apercu-faux";

const jpeg = (n = 100) => {
  const o = new Uint8Array(n);
  o[0] = 0xff;
  o[1] = 0xd8;
  o[n - 2] = 0xff;
  o[n - 1] = 0xd9;
  return o;
};
const json = (v: unknown) => new TextEncoder().encode(JSON.stringify(v));
const noms = (n: number) => ["couverture", "social", ...Array.from({ length: n }, (_, i) => String(i))];

describe("le faux Worker d'aperçu", () => {
  function nouveau() {
    let t = Date.parse("2026-11-28T10:00:00.000Z");
    const f = creerFauxApercu(() => t);
    const appeler = (action: string, corps: unknown = {}, nom?: string) =>
      f.traiter(action, { nom }, action === "image" ? (corps as Uint8Array) : json(corps));
    const lire = (r: { corps: string }) => JSON.parse(r.corps);
    return { f, appeler, lire, avancer: (ms: number) => (t += ms) };
  }

  it("offre l'aperçu, sauf `absent`", () => {
    const { appeler, lire } = nouveau();
    expect(lire(appeler("offert"))).toBe(true);
    appeler("panne", { absent: true });
    expect(lire(appeler("offert"))).toBe(false);
  });

  it("rejoue création, images, publication, relecture, mise à jour et suppression", () => {
    const { appeler, lire } = nouveau();
    expect(lire(appeler("etat"))).toMatchObject({ gere: false, url: null });
    expect(appeler("preparer", { titre: "Corse", planches: 2 }).statut).toBe(200);
    // Une publication à qui il manque des images est refusée, comme le Worker.
    expect(appeler("publier").corps).toBe("images_incompletes");
    for (const n of noms(2)) expect(appeler("image", jpeg(), n).statut).toBe(200);
    const p = lire(appeler("publier"));
    expect(p.url).toMatch(/^https:\/\/share-sandbox\.booklibre\.app\/[0-9a-f]{32}$/);
    expect(p.expire_le).toBe("2026-12-28T10:00:00.000Z");
    expect(lire(appeler("etat"))).toMatchObject({ gere: true, url: p.url });

    // La mise à jour garde le lien et repousse l'expiration.
    appeler("preparer", { titre: "Corse", planches: 2 });
    for (const n of noms(2)) appeler("image", jpeg(), n);
    expect(lire(appeler("publier")).url).toBe(p.url);

    expect(appeler("supprimer").statut).toBe(200);
    expect(lire(appeler("etat"))).toMatchObject({ gere: false, url: null });
  });

  it("l'expiration repart à trente jours à chaque mise à jour", () => {
    const { appeler, lire, avancer } = nouveau();
    appeler("preparer", { titre: "T", planches: 1 });
    for (const n of noms(1)) appeler("image", jpeg(), n);
    const premier = lire(appeler("publier")).expire_le;
    avancer(10 * 24 * 3600 * 1000);
    appeler("preparer", { titre: "T", planches: 1 });
    for (const n of noms(1)) appeler("image", jpeg(), n);
    const second = lire(appeler("publier")).expire_le;
    expect(Date.parse(second) - Date.parse(premier)).toBe(10 * 24 * 3600 * 1000);
  });

  it("un aperçu expiré est un aperçu disparu : 404 unique, le jeton oublié", () => {
    const { appeler, lire, avancer } = nouveau();
    appeler("preparer", { titre: "T", planches: 1 });
    for (const n of noms(1)) appeler("image", jpeg(), n);
    appeler("publier");
    avancer(31 * 24 * 3600 * 1000);
    expect(lire(appeler("etat"))).toMatchObject({ gere: false, disparu: true });
    expect(lire(appeler("etat"))).toMatchObject({ gere: false, disparu: false });
  });

  it("refuse ce que le Worker refuserait : titre, planches, nom, poids, forme", () => {
    const { appeler } = nouveau();
    expect(appeler("preparer", { titre: "", planches: 2 }).corps).toBe("titre");
    expect(appeler("preparer", { titre: "a\u0007", planches: 2 }).corps).toBe("titre");
    expect(appeler("preparer", { titre: "x".repeat(121), planches: 2 }).corps).toBe("titre");
    expect(appeler("preparer", { titre: "T", planches: 0 }).corps).toBe("planches");
    expect(appeler("preparer", { titre: "T", planches: 121 }).corps).toBe("planches");
    expect(appeler("image", jpeg(), "0").corps).toBe("aucun_brouillon");
    appeler("preparer", { titre: "T", planches: 2 });
    expect(appeler("image", jpeg(), "2").corps).toBe("image_inconnue");
    expect(appeler("image", jpeg(), "03").corps).toBe("image_inconnue");
    expect(appeler("image", jpeg(800_001), "0").corps).toBe("image_trop_grosse");
    expect(appeler("image", new Uint8Array(100), "0").corps).toBe("jpeg_pas_jpeg");
    expect(appeler("image", jpeg(800_000), "0").statut).toBe(200);
  });

  it("rejoue les pannes : réseau, plafond d'installation", () => {
    const { appeler, lire } = nouveau();
    appeler("panne", { plafond: true });
    expect(appeler("preparer", { titre: "T", planches: 1 }).corps).toBe("plafond_installation");
    appeler("panne", { plafond: false, reseau: true });
    expect(appeler("preparer", { titre: "T", planches: 1 }).corps).toBe("reseau");
    appeler("panne", { reseau: false });
    expect(appeler("preparer", { titre: "T", planches: 1 }).statut).toBe(200);
    for (const n of noms(1)) appeler("image", jpeg(), n);
    appeler("publier");
    appeler("panne", { reseau: true });
    // Injoignable : on garde le jeton, la fenêtre garde ce que l'album dit.
    expect(lire(appeler("etat"))).toMatchObject({ gere: true, injoignable: true, url: null });
  });

  it("`expirer` fait oublier l'aperçu au serveur, `annuler` abandonne le brouillon", () => {
    const { appeler, lire } = nouveau();
    appeler("preparer", { titre: "T", planches: 1 });
    appeler("annuler");
    expect(appeler("image", jpeg(), "0").corps).toBe("aucun_brouillon");
    appeler("preparer", { titre: "T", planches: 1 });
    for (const n of noms(1)) appeler("image", jpeg(), n);
    appeler("publier");
    appeler("expirer");
    expect(lire(appeler("etat"))).toMatchObject({ gere: false });
  });

  it("ne rend jamais d'identifiant ni de jeton : une vue, un lien, une date (A19)", () => {
    const { appeler, lire } = nouveau();
    appeler("preparer", { titre: "T", planches: 1 });
    for (const n of noms(1)) appeler("image", jpeg(), n);
    const publie = lire(appeler("publier"));
    const etat = lire(appeler("etat"));
    for (const v of [publie, etat]) {
      expect(Object.keys(v).sort()).toEqual(["disparu", "expire_le", "gere", "injoignable", "url"]);
    }
    expect(JSON.stringify(appeler("preparer", { titre: "T", planches: 1 }))).not.toMatch(/jeton|token/i);
  });

  it("une action inconnue est un 404, un corps illisible une erreur", () => {
    const { f } = nouveau();
    expect(f.traiter("nimporte", {}, new Uint8Array()).statut).toBe(404);
    expect(f.traiter("preparer", {}, new TextEncoder().encode("{pas du json")).corps).toBe("corps");
  });
});
