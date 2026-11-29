// L'aperçu partageable, sa part pure (A-s2) : les images, leur poids, leur
// ordre, la progression, ce que le panneau dit, et le lien dans l'album.

import { describe, expect, it } from "vitest";
import type { Album } from "./album";
import {
  ECHELLES,
  LARGEUR_PX,
  PLAFOND_OCTETS,
  QUALITES,
  SOCIAL_H,
  SOCIAL_L,
  adresseAffichable,
  avecApercu,
  avecApercuPartout,
  cleDeRefus,
  dateEnClair,
  encoderSousPlafond,
  envoyerLesImages,
  etatDuPanneau,
  fabriquerImage,
  largeurDeTirage,
  nomsDesImages,
  partager,
  placerSocial,
  rognageAuTrim,
  tailleDePlanche,
  titrePourLeServeur,
  type Atelier,
  type ContexteLike,
  type Fil,
  type ToileLike,
  type VueApercu,
} from "./apercu";
import type { Printer } from "./bridge";

const ID = "0123456789abcdef0123456789abcdef";
const URL = `https://share-sandbox.booklibre.app/${ID}`;
const DATE = "2026-12-28T10:00:00.000Z";

const album = (n = 2): Album =>
  ({
    version: 3,
    title: "Corse",
    root: "/p",
    trim_mm: { w: 210, h: 210 },
    bleed_mm: 3,
    spreads: Array.from({ length: n }, () => ({ template: "solo", slots: [] })),
    cover: { title: "Corse" },
  }) as unknown as Album;

// Un profil à la feuille de couverture simple : 3 mm de fond perdu, un dos nu.
const PRINTER = {
  id: "cloudprinter",
  dos: { mode: "fourni" },
  bleed_mm: { haut: 3, bas: 3, exterieur: 3, dos: 3 },
  rempli_mm: 0,
  debord_mm: 0,
} as unknown as Printer;

// ---- les faux : un canvas qui note ce qu'on lui demande ---------------------------------

type Appel = { src: unknown; args: number[] };

class ToileFausse implements ToileLike {
  appels: Appel[] = [];
  remplissages: string[] = [];
  constructor(
    public width: number,
    public height: number,
    private poids: (w: number, h: number, q: number) => number,
  ) {}
  getContext(): ContexteLike {
    const t = this;
    return {
      set fillStyle(v: unknown) {
        t.remplissages.push(String(v));
      },
      get fillStyle() {
        return "";
      },
      fillRect() {},
      drawImage(src: never, ...args: number[]) {
        t.appels.push({ src, args });
      },
    } as unknown as ContexteLike;
  }
  toBlob(rappel: (b: Blob | null) => void, _type?: string, q = 0.9) {
    rappel(new Blob([new Uint8Array(this.poids(this.width, this.height, q))]));
  }
}

function atelier(
  poids: (w: number, h: number, q: number) => number = () => 1000,
  dpr = 2,
): { a: Atelier; tirages: { quoi: string; page: number; cle: number; largeur: number }[]; toiles: ToileFausse[] } {
  const tirages: { quoi: string; page: number; cle: number; largeur: number }[] = [];
  const toiles: ToileFausse[] = [];
  const a: Atelier = {
    rapportPixels: dpr,
    creerToile: (w, h) => {
      const t = new ToileFausse(w, h, poids);
      toiles.push(t);
      return t;
    },
    rasteriser: async (quoi, page, cle, largeur) => {
      tirages.push({ quoi, page, cle, largeur });
      // Ce que `raster.ts` rend : la largeur CSS fois le rapport de pixels, et
      // la forme de la page du PDF (planche : 2w+2b sur h+2b ; feuille de
      // couverture : 420 × 216 ici).
      const width = Math.round(largeur * Math.min(dpr, 2));
      const rapport = quoi === "album" ? (2 * 210 + 6) / (210 + 6) : 420 / 216;
      return { source: new ToileFausse(width, Math.round(width / rapport), poids), width, height: Math.round(width / rapport) };
    },
  };
  return { a, tirages, toiles };
}

// ---- le titre -----------------------------------------------------------------------------------

describe("titrePourLeServeur", () => {
  it("rend un titre que le serveur accepte : NFC, sans contrôle ni direction, 120 points de code", () => {
    // « é » décomposé devient un seul point de code.
    expect(titrePourLeServeur("Café")).toBe("Café");
    expect(titrePourLeServeur("a\u0007b‮c")).toBe("a bc");
    expect(titrePourLeServeur("  Corse   2013 \n")).toBe("Corse 2013");
    expect([...titrePourLeServeur("😀".repeat(200))]).toHaveLength(120);
    expect(titrePourLeServeur("x".repeat(200))).toHaveLength(120);
    expect(titrePourLeServeur("")).toBe("Album");
    expect(titrePourLeServeur(" ‮\u0000 ")).toBe("Album");
    for (const t of ["Café", "😀".repeat(200), "à".repeat(100)]) {
      const r = titrePourLeServeur(t);
      expect(r.normalize("NFC")).toBe(r);
      expect([...r].length).toBeLessThanOrEqual(120);
    }
  });
});

// ---- la géométrie --------------------------------------------------------------------------------

describe("la planche, rognée à la coupe", () => {
  it("garde 2w sur h : le fond perdu s'en va, au pli il n'y en a pas", () => {
    const d = rognageAuTrim({ w: 210, h: 210 }, 3);
    expect(d.x).toBeCloseTo(3 / 426, 10);
    expect(d.w).toBeCloseTo(420 / 426, 10);
    expect(d.y).toBeCloseTo(3 / 216, 10);
    expect(d.h).toBeCloseTo(210 / 216, 10);
    // Une planche sans fond perdu est la page entière.
    expect(rognageAuTrim({ w: 100, h: 50 }, 0)).toEqual({ x: 0, y: 0, w: 1, h: 1 });
  });

  it("demande à raster.ts la largeur qui donne 2 000 px à la coupe, quel que soit l'écran", () => {
    for (const dpr of [1, 2, 3]) {
      const css = largeurDeTirage({ w: 210, h: 210 }, 3, LARGEUR_PX, dpr);
      const px = css * Math.min(dpr, 2);
      // La page entière, à la coupe : 2 000 px sur 420 mm.
      expect((px * 420) / 426).toBeCloseTo(LARGEUR_PX, 6);
    }
  });

  it("donne à une planche 2 000 px de large et sa hauteur au prorata", () => {
    expect(tailleDePlanche({ w: 210, h: 210 })).toEqual({ w: 2000, h: 1000 });
    expect(tailleDePlanche({ w: 203.2, h: 254 })).toEqual({ w: 2000, h: 1250 });
    // Aucun format du catalogue ne dépasse les 2 400 px du serveur.
    expect(tailleDePlanche({ w: 148, h: 210 }).h).toBeLessThanOrEqual(2400);
  });

  it("centre l'avant de la couverture dans l'image des liens, avec une marge", () => {
    const o = placerSocial({ w: 1000, h: 1000 });
    expect(o.dh).toBe(Math.round(SOCIAL_H * 0.84));
    expect(o.dw).toBe(o.dh);
    expect(o.dx).toBe(Math.round((SOCIAL_L - o.dw) / 2));
    expect(o.dy).toBe(Math.round((SOCIAL_H - o.dh) / 2));
    const large = placerSocial({ w: 3000, h: 1000 });
    expect(large.dw).toBeLessThanOrEqual(SOCIAL_L * 0.84 + 1);
    expect(large.dx).toBeGreaterThan(0);
  });

  it("nomme une couverture, une image des liens, puis chaque planche", () => {
    expect(nomsDesImages(3)).toEqual(["couverture", "social", "0", "1", "2"]);
  });
});

// ---- le poids ---------------------------------------------------------------------------------------

describe("encoderSousPlafond", () => {
  it("baisse la qualité d'abord, puis l'échelle, et s'arrête au premier JPEG assez léger", async () => {
    const vus: [number, number][] = [];
    const r = await encoderSousPlafond(async (q, e) => {
      vus.push([q, e]);
      // 900 Ko à q = 0,82, et 100 Ko de moins à chaque cran.
      return new Uint8Array(Math.round(900_000 - (0.82 - q) * 1_250_000 - (1 - e) * 2_000_000));
    });
    expect(r.length).toBeLessThanOrEqual(PLAFOND_OCTETS);
    expect(vus[0]).toEqual([QUALITES[0], 1]);
    expect(vus.every(([, e]) => e === 1)).toBe(true);
    expect(vus.length).toBeGreaterThan(1);
  });

  it("passe à l'échelle suivante quand la qualité ne suffit pas, et recommence les qualités", async () => {
    const vus: [number, number][] = [];
    const r = await encoderSousPlafond(async (q, e) => {
      vus.push([q, e]);
      return new Uint8Array(e === 1 ? 900_000 : 100_000);
    });
    expect(r.length).toBe(100_000);
    expect(vus).toHaveLength(QUALITES.length + 1);
    expect(vus[QUALITES.length]).toEqual([QUALITES[0], ECHELLES[1]]);
  });

  it("lève image_trop_grosse quand rien ne tient", async () => {
    await expect(encoderSousPlafond(async () => new Uint8Array(PLAFOND_OCTETS + 1))).rejects.toThrow("image_trop_grosse");
  });
});

// ---- fabriquer ------------------------------------------------------------------------------------------

describe("fabriquerImage : le PDF d'aperçu, jamais l'original", () => {
  it("rastérise une planche du PDF d'album, rognée à la coupe, à 2 000 × 1 000", async () => {
    const { a, tirages, toiles } = atelier();
    const ctx = { album: album(), printer: PRINTER, cle: 42, atelier: a };
    const jpeg = await fabriquerImage(ctx, "1");
    expect(jpeg.length).toBe(1000);
    // La planche d'indice 1 est la page 2 du PDF.
    expect(tirages).toEqual([{ quoi: "album", page: 2, cle: 42, largeur: expect.any(Number) }]);
    const sortie = toiles[0];
    expect([sortie.width, sortie.height]).toEqual([2000, 1000]);
    // Le papier d'abord (un JPEG n'a pas de transparence), puis la page
    // rognée : elle part du fond perdu et en garde 420 × 210.
    expect(sortie.remplissages.length).toBeGreaterThan(0);
    const [sx, sy, sw, sh, dx, dy, dw, dh] = sortie.appels[0].args;
    const largeurPage = (tirages[0].largeur * 2 * 426) / 426;
    expect(sx / largeurPage).toBeCloseTo(3 / 426, 2);
    expect(sw / largeurPage).toBeCloseTo(420 / 426, 2);
    expect(sy).toBeGreaterThan(0);
    expect(sh).toBeGreaterThan(0);
    expect([dx, dy, dw, dh]).toEqual([0, 0, 2000, 1000]);
  });

  it("rastérise la couverture dans le PDF de couverture, découpée à l'avant", async () => {
    const { a, tirages, toiles } = atelier();
    const ctx = { album: album(), printer: PRINTER, cle: 7, atelier: a };
    await fabriquerImage(ctx, "couverture");
    expect(tirages.map((t) => [t.quoi, t.page])).toEqual([["couverture", 1]]);
    const [sx, sy, sw, sh] = toiles[0].appels[0].args;
    // L'avant est la moitié droite de la feuille, sans le fond perdu.
    expect(sx).toBeGreaterThan(0);
    expect(sw).toBeLessThan(tirages[0].largeur * 2 * 0.6);
    expect(sy).toBeGreaterThan(0);
    expect(sh).toBeGreaterThan(0);
  });

  it("compose l'image des liens à 1 200 × 630, l'avant centré sur le papier", async () => {
    const { a, toiles, tirages } = atelier();
    const ctx = { album: album(), printer: PRINTER, cle: 7, atelier: a };
    await fabriquerImage(ctx, "social");
    const sortie = toiles[toiles.length - 1];
    expect([sortie.width, sortie.height]).toEqual([SOCIAL_L, SOCIAL_H]);
    const [, , sw, sh, dx, dy, dw, dh] = sortie.appels[0].args;
    expect(Math.abs(dx + dw / 2 - SOCIAL_L / 2)).toBeLessThanOrEqual(1);
    expect(Math.abs(dy + dh / 2 - SOCIAL_H / 2)).toBeLessThanOrEqual(1);
    expect(dw / dh).toBeCloseTo(sw / sh, 1);
    expect(tirages.every((t) => t.quoi === "couverture")).toBe(true);
  });

  it("n'ouvre jamais que les deux PDF du dossier, quelle que soit l'image", async () => {
    const { a, tirages } = atelier();
    const ctx = { album: album(3), printer: PRINTER, cle: 1, atelier: a };
    for (const nom of nomsDesImages(3)) await fabriquerImage(ctx, nom);
    expect(new Set(tirages.map((t) => t.quoi))).toEqual(new Set(["album", "couverture"]));
    // Un tirage par image, et pas un de plus : la couverture sert deux fois.
    expect(tirages).toHaveLength(5);
  });

  it("serre l'image quand elle dépasse 800 Ko, jusqu'à ce qu'elle tienne", async () => {
    // 0,5 octet par pixel et par unité de qualité : 2000×1000×0,82×0,5 = 820 Ko.
    const { a } = atelier((w, h, q) => Math.round(w * h * q * 0.5));
    const jpeg = await fabriquerImage({ album: album(), printer: PRINTER, cle: 1, atelier: a }, "0");
    expect(jpeg.length).toBeLessThanOrEqual(PLAFOND_OCTETS);
    expect(jpeg.length).toBeGreaterThan(0);
  });

  it("sans imprimeur, la couverture ne se découpe pas", async () => {
    const { a } = atelier();
    await expect(fabriquerImage({ album: album(), printer: null, cle: 1, atelier: a }, "couverture")).rejects.toThrow("couverture");
  });
});

// ---- l'ordre, la progression, le fil --------------------------------------------------------------------------

describe("envoyerLesImages", () => {
  it("envoie dans l'ordre et ne compte que ce qui est parti", async () => {
    const vus: string[] = [];
    const p: number[] = [];
    const fini = await envoyerLesImages(
      nomsDesImages(2),
      async (n) => new Uint8Array([n.length]),
      async (n) => void vus.push(n),
      (x) => p.push(x.fait),
    );
    expect(fini).toBe(true);
    expect(vus).toEqual(["couverture", "social", "0", "1"]);
    expect(p).toEqual([0, 1, 2, 3, 4]);
  });

  it("ne fait jamais reculer la progression quand une image se rejoue", async () => {
    // Le moteur rejoue un PUT jusqu'à trois fois sans que la fenêtre le voie :
    // du côté de la fenêtre, une image lente est une promesse qui tarde.
    const p: number[] = [];
    let essais = 0;
    await envoyerLesImages(
      ["a", "b", "c"],
      async () => new Uint8Array(1),
      async (n) => {
        if (n === "b") {
          essais += 1;
          await new Promise((r) => setTimeout(r, 5));
        }
      },
      (x) => p.push(x.fait),
    );
    expect(essais).toBe(1);
    for (let i = 1; i < p.length; i++) expect(p[i]).toBeGreaterThanOrEqual(p[i - 1]);
    expect(p[p.length - 1]).toBe(3);
  });

  it("s'arrête sur la première erreur", async () => {
    const vus: string[] = [];
    await expect(
      envoyerLesImages(
        ["a", "b", "c"],
        async () => new Uint8Array(1),
        async (n) => {
          vus.push(n);
          if (n === "b") throw new Error("reseau");
        },
        () => {},
      ),
    ).rejects.toThrow("reseau");
    expect(vus).toEqual(["a", "b"]);
  });

  it("s'arrête quand on annule, avant l'image suivante", async () => {
    const vus: string[] = [];
    let stop = false;
    const fini = await envoyerLesImages(
      ["a", "b", "c"],
      async () => new Uint8Array(1),
      async (n) => {
        vus.push(n);
        stop = true;
      },
      () => {},
      () => stop,
    );
    expect(fini).toBe(false);
    expect(vus).toEqual(["a"]);
  });
});

describe("partager : le fil d'un partage", () => {
  const vue: VueApercu = { gere: true, url: URL, expire_le: DATE, disparu: false, injoignable: false };
  const fil = (journal: string[], surcharge: Partial<Fil> = {}): Fil => ({
    rendre: async () => (journal.push("rendre"), { cle: 9, couverture: true }),
    preparer: async (titre, n) => void journal.push(`preparer ${titre} ${n}`),
    produire: () => async (nom) => new Uint8Array([nom.length]),
    envoyer: async (nom) => void journal.push(`image ${nom}`),
    publier: async () => (journal.push("publier"), vue),
    abandonner: async () => void journal.push("abandonner"),
    progres: () => {},
    annule: () => false,
    ...surcharge,
  });

  it("rend, ouvre le brouillon, envoie, publie : dans cet ordre", async () => {
    const j: string[] = [];
    expect(await partager(album(2), fil(j))).toEqual(vue);
    expect(j).toEqual(["rendre", "preparer Corse 2", "image couverture", "image social", "image 0", "image 1", "publier"]);
  });

  it("n'ouvre rien chez le serveur si l'album ne s'écrit pas ou si la couverture manque", async () => {
    const j: string[] = [];
    await expect(partager(album(), fil(j, { rendre: async () => null }))).rejects.toThrow("autre");
    await expect(partager(album(), fil(j, { rendre: async () => ({ cle: 1, couverture: false }) }))).rejects.toThrow("couverture");
    expect(j).toEqual([]);
  });

  it("abandonne le brouillon sur une erreur d'image, et ne publie pas", async () => {
    const j: string[] = [];
    await expect(
      partager(
        album(2),
        fil(j, {
          envoyer: async (nom) => {
            if (nom === "0") throw new Error("plafond_global");
            j.push(`image ${nom}`);
          },
        }),
      ),
    ).rejects.toThrow("plafond_global");
    expect(j).toContain("abandonner");
    expect(j).not.toContain("publier");
  });

  it("abandonne et rend null quand on annule", async () => {
    const j: string[] = [];
    let n = 0;
    const r = await partager(album(2), fil(j, { envoyer: async () => void n++, annule: () => n >= 1 }));
    expect(r).toBeNull();
    expect(j).toContain("abandonner");
    expect(j).not.toContain("publier");
  });

  it("abandonne aussi quand la publication est refusée", async () => {
    const j: string[] = [];
    await expect(
      partager(album(1), fil(j, { publier: async () => Promise.reject(new Error("images_incompletes")) })),
    ).rejects.toThrow("images_incompletes");
    expect(j[j.length - 1]).toBe("abandonner");
  });
});

// ---- ce que le panneau dit ---------------------------------------------------------------------------------------------

describe("etatDuPanneau", () => {
  const lien = { url: URL, expire_le: DATE };
  const vue = (p: Partial<VueApercu>): VueApercu => ({ gere: false, url: null, expire_le: null, disparu: false, injoignable: false, ...p });

  it("ne dit rien sans lien", () => {
    expect(etatDuPanneau(null, null, null, null)).toEqual({ genre: "aucun" });
    expect(etatDuPanneau(null, vue({}), null, null)).toEqual({ genre: "aucun" });
  });

  it("un aperçu géré d'ici : le lien du serveur l'emporte sur celui du fichier", () => {
    const autre = `https://share-sandbox.booklibre.app/${"f".repeat(32)}`;
    expect(etatDuPanneau(lien, vue({ gere: true, url: autre, expire_le: "2027-01-01T00:00:00.000Z" }), null, null)).toMatchObject({
      genre: "gere",
      url: autre,
    });
  });

  it("un lien dans l'album sans jeton ici : géré ailleurs", () => {
    expect(etatDuPanneau(lien, vue({ gere: false }), null, null)).toEqual({ genre: "ailleurs", ...lien });
    expect(etatDuPanneau(lien, null, null, null)).toEqual({ genre: "ailleurs", ...lien });
  });

  it("le travail l'emporte sur l'erreur, l'erreur sur le lien", () => {
    expect(etatDuPanneau(lien, null, { quoi: "partage", progres: { fait: 1, total: 4 } }, { code: "reseau", quoi: "maj" })).toMatchObject({
      genre: "travail",
    });
    expect(etatDuPanneau(lien, null, null, { code: "reseau", quoi: "maj" })).toEqual({ genre: "erreur", code: "reseau", quoi: "maj" });
  });

  it("un lien d'album qui n'a pas la forme du moteur n'est jamais montré (A21)", () => {
    for (const mauvais of [
      "https://evil.example/" + ID,
      `http://share.booklibre.app/${ID}`,
      `https://share.booklibre.app/${ID}/x`,
      `https://share.booklibre.app/${ID.toUpperCase()}`,
      `https://share.booklibre.app.evil.example/${ID}`,
      "javascript:alert(1)",
      "",
    ]) {
      expect(adresseAffichable(mauvais), mauvais).toBe(false);
      expect(etatDuPanneau({ url: mauvais, expire_le: DATE }, null, null, null)).toEqual({ genre: "aucun" });
    }
    expect(adresseAffichable(`https://share.booklibre.app/${ID}`)).toBe(true);
    expect(adresseAffichable(URL)).toBe(true);
  });

  it("dit la date du serveur en clair, dans la langue", () => {
    expect(dateEnClair(DATE, "fr")).toBe("28 décembre 2026");
    expect(dateEnClair(DATE, "en")).toBe("28 December 2026");
    expect(dateEnClair("pas une date", "fr")).toBe("pas une date");
  });
});

describe("le lien dans l'album", () => {
  const lien = { url: URL, expire_le: DATE };

  it("se pose, se remplace et se retire sans toucher au reste", () => {
    const a = album();
    const b = avecApercu(a, lien);
    expect(b.apercu).toEqual(lien);
    expect(b.spreads).toBe(a.spreads);
    expect(avecApercu(b, lien)).toBe(b);
    const c = avecApercu(b, { url: URL, expire_le: "2027-01-01T00:00:00.000Z" });
    expect(c.apercu?.expire_le).toBe("2027-01-01T00:00:00.000Z");
    const d = avecApercu(c, null);
    expect("apercu" in d).toBe(false);
    expect(avecApercu(d, null)).toBe(d);
  });

  it("entre dans l'historique entier : annuler ne le retire pas", () => {
    const a0 = album(1);
    const a1 = album(2);
    const a2 = album(3);
    const h = { album: a2, past: [a0, a1], future: [album(4)] };
    const r = avecApercuPartout(h, lien);
    expect(r.album.apercu).toEqual(lien);
    expect(r.past.every((a) => a.apercu?.url === URL)).toBe(true);
    expect(r.future.every((a) => a.apercu?.url === URL)).toBe(true);
    // Ni le nombre d'entrées ni le contenu des planches n'a bougé.
    expect(r.past).toHaveLength(2);
    expect(r.past.map((a) => a.spreads.length)).toEqual([1, 2]);
    // Annuler ramène un livre d'avant qui garde le lien.
    expect(r.past[r.past.length - 1].apercu).toEqual(lien);
    // Rien à changer : le même objet, donc aucun rendu ni aucune écriture.
    expect(avecApercuPartout(r, lien)).toBe(r);
    const sans = avecApercuPartout(r, null);
    expect([sans.album, ...sans.past, ...sans.future].every((a) => !("apercu" in a))).toBe(true);
  });
});

describe("cleDeRefus", () => {
  it("met chaque code du moteur et du serveur en phrase", () => {
    expect(cleDeRefus("reseau")).toBe("apercu.erreur.reseau");
    expect(cleDeRefus("plafond_installation")).toBe("apercu.erreur.installation");
    expect(cleDeRefus("plafond_global")).toBe("apercu.erreur.sature");
    expect(cleDeRefus("plafond_ip")).toBe("apercu.erreur.jour");
    expect(cleDeRefus("jpeg_app_segment")).toBe("apercu.erreur.image");
    expect(cleDeRefus("image_dqt_invalide")).toBe("apercu.erreur.image");
    expect(cleDeRefus("introuvable")).toBe("apercu.erreur.introuvable");
    expect(cleDeRefus("couverture")).toBe("apercu.erreur.couverture");
    expect(cleDeRefus("n_importe_quoi")).toBe("apercu.erreur.autre");
    expect(cleDeRefus("illisible")).toBe("apercu.erreur.autre");
  });
});
