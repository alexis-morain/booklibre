// The « sombre » badge, once a réglage stands between the photograph and the
// print. Two things are held here: that the corrected mean is the mean of the
// corrected photograph and not the correction of its mean, and that the badge
// itself reads that number rather than the raw one.
//
// The first is pure arithmetic on a histogram. The second has to go through
// `badgesDe`, because that is where the mistake would be made, and `badgesDe`
// samples a canvas — so this file lends it one. Vitest runs in node here: no
// DOM, no canvas package, and a stub of twenty lines is cheaper than either.

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { DARK_MEAN_LUMA, Rect, Reglage } from "./album";
import { badgesDe } from "./photos";
import { transfert } from "./reglage";
import { PETITE_PX, taillePetite } from "./petite";
import { cachedPetite, loadPetite, moyenneCorrigee, resetThumbs } from "./thumbs";

const fetchThumb = vi.hoisted(() => vi.fn());
vi.mock("./bridge", async (vrai) => ({ ...(await vrai<object>()), fetchThumb }));

const IDENTITE: Reglage = { expo: 0, contraste: 0, nb: false };

/** A histogram from (luminance, count) pairs. */
function histo(...cases: [number, number][]): Uint32Array {
  const out = new Uint32Array(256);
  for (const [k, n] of cases) out[k] = n;
  return out;
}

/** The mean of a histogram: the corrected mean under the identity, which is
 *  the transfer that transfers nothing. */
const moyenne = (h: Uint32Array) => moyenneCorrigee(h, IDENTITE);

describe("la moyenne corrigée", () => {
  it("est la moyenne du transfert, jamais le transfert de la moyenne", () => {
    // Bimodal, and both ends clip once lifted: the shadows land on 0, the
    // highlights on 1. Between its clamps the transfer is affine and would
    // commute with the mean — the clipping is what makes the shortcut wrong,
    // and clipping is exactly what rescuing a photograph does.
    const h = histo([26, 1], [230, 1]);
    const r: Reglage = { expo: 0.5, contraste: 0.5, nb: false };

    const parLaDistribution = moyenneCorrigee(h, r);
    const parLaMoyenne = transfert(moyenne(h) / 255, r.expo, r.contraste) * 255;

    expect(parLaDistribution).toBeCloseTo(127.5, 3);
    expect(parLaMoyenne).toBeCloseTo(203.2, 1);
    expect(Math.abs(parLaDistribution - parLaMoyenne)).toBeGreaterThan(1);
  });

  it("rend la moyenne brute quand le réglage ne règle rien", () => {
    const h = histo([10, 3], [200, 1]);
    expect(moyenneCorrigee(h, IDENTITE)).toBeCloseTo((10 * 3 + 200) / 4, 9);
  });

  it("ne bouge pas sous le noir et blanc seul, sur un gris exact", () => {
    // Greying mixes the three channels into the luminance they average, so
    // on an already-grey photograph it preserves the mean exactly. The
    // transfer of `nb` alone is the identity, and the badge must not move.
    const gris = histo([40, 100], [90, 60], [150, 36]);
    expect(moyenneCorrigee(gris, { expo: 0, contraste: 0, nb: true })).toBe(
      moyenne(gris),
    );
  });

  it("est vide sur un histogramme vide plutôt que NaN", () => {
    expect(moyenneCorrigee(new Uint32Array(256), IDENTITE)).toBe(0);
  });
});

// ---- the badge itself ----------------------------------------------------

const TAILLE = 64;

/** Lends `thumbs.ts` a canvas that returns one flat grey, so a test can put a
 *  photograph of a known luminance in front of the badge. */
function poserCanvas(luma: number): void {
  const data = new Uint8ClampedArray(TAILLE * TAILLE * 4);
  for (let i = 0; i < data.length; i += 4) {
    data[i] = luma;
    data[i + 1] = luma;
    data[i + 2] = luma;
    data[i + 3] = 255;
  }
  (globalThis as any).document = {
    createElement: () => ({
      width: 0,
      height: 0,
      getContext: () => ({
        drawImage: () => {},
        getImageData: () => ({ data }),
      }),
    }),
  };
}

/** Enough of an `<img>` for the badges: they read three properties. */
const image = () =>
  ({ complete: true, naturalWidth: 800, naturalHeight: 600 }) as HTMLImageElement;

/** A cell far above the resolution floor, so only darkness is under test. */
const CASE: Rect = { x: 0, y: 0, w: 40, h: 30 };

/** The relevé that knows the photograph, big and sharp, so only darkness
 *  is under test: without it no case carries any alert (`photos.test.ts`). */
const connue = (src: string) => ({
  photos: { [src]: { largeur: 4000, hauteur: 3000, nettete: 500, exposition: 0.5 } },
  seuil_flou: null,
});

const badgeSombre = (src: string, r?: Reglage) =>
  badgesDe(src, image(), CASE, 1, 1, r, connue(src)).alertes.some(
    (a) => a.code === "sombre",
  );

describe("le badge « sombre »", () => {
  beforeEach(() => resetThumbs());
  afterEach(() => {
    delete (globalThis as any).document;
  });

  it("tombe quand l'exposition porte la photographie au-dessus du seuil", () => {
    poserCanvas(50); // under DARK_MEAN_LUMA: a night shot
    expect(badgeSombre("nuit.jpg")).toBe(true);

    // +0,5 EV: 50 becomes about 70, over the threshold. The photograph will
    // print light enough, so the badge has nothing left to warn about.
    const rattrapee: Reglage = { expo: 0.5, contraste: 0, nb: false };
    expect(moyenneCorrigee(histo([50, 1]), rattrapee)).toBeGreaterThan(
      DARK_MEAN_LUMA,
    );
    expect(badgeSombre("nuit.jpg", rattrapee)).toBe(false);

    // « Rendre à l'original » drops the réglage, and the badge comes back
    // from the same cache, without a reload.
    expect(badgeSombre("nuit.jpg")).toBe(true);
    expect(badgeSombre("nuit.jpg", IDENTITE)).toBe(true);
  });

  it("ne se laisse pas rattraper par un réglage qui n'en fait pas assez", () => {
    poserCanvas(30);
    expect(badgeSombre("cave.jpg", { expo: 0.5, contraste: 0, nb: false })).toBe(
      true,
    );
  });

  it("ne bouge pas quand la photographie est claire", () => {
    poserCanvas(180);
    expect(badgeSombre("jour.jpg")).toBe(false);
    expect(badgeSombre("jour.jpg", { expo: -0.2, contraste: 0, nb: false })).toBe(
      false,
    );
  });
});

// ---- the phone's small thumbnails ----------------------------------------

describe("les petites vignettes de l'iPhone", () => {
  /** Ce qui a été demandé au disque, dans l'ordre, et de quoi y répondre. */
  let demandes: { src: string; rendre: () => void; rater: () => void }[];
  /** Combien de réductions le Worker laisse sans réponse. */
  let muets = 0;
  const demandees = () => demandes.map((d) => d.src);
  const souffler = () => new Promise((r) => setTimeout(r, 0));

  beforeEach(() => {
    resetThumbs();
    demandes = [];
    fetchThumb.mockImplementation(
      (src: string) =>
        new Promise<ArrayBuffer>((oui, non) =>
          demandes.push({
            src,
            rendre: () => oui(new ArrayBuffer(4)),
            rater: () => non(new Error("illisible")),
          }),
        ),
    );
    vi.stubGlobal(
      "Worker",
      class {
        onmessage?: (e: { data: object }) => void;
        terminate() {}
        postMessage({ id }: { id: number }) {
          if (muets > 0) return void muets--;
          this.onmessage?.({ data: { id, blob: new Blob(["x"]) } });
        }
      },
    );
  });
  afterEach(() => {
    muets = 0;
    vi.useRealTimers();
    vi.unstubAllGlobals();
  });

  it("gardent la forme de la photo et n'agrandissent jamais", () => {
    expect(taillePetite(1600, 1200)).toEqual([PETITE_PX, 360]);
    expect(taillePetite(1200, 1600)).toEqual([360, PETITE_PX]);
    expect(taillePetite(300, 200)).toEqual([300, 200]);
    expect(taillePetite(5000, 1)).toEqual([PETITE_PX, 1]);
  });

  it("deux de front, la plus proche de l'écran d'abord, là où il est rendu", async () => {
    let ecran = 0;
    // Dans l'ordre où React les monte : ce qui est hors de l'écran compris.
    ["a", "b", "c", "d", "e"].forEach((s, i) => void loadPetite(s, () => Math.abs(i - ecran)).catch(() => {}));
    await souffler();
    expect(demandees()).toEqual(["a", "b"]);
    ecran = 4; // la page a défilé
    demandes[0].rendre();
    await souffler();
    expect(cachedPetite("a")).toMatch(/^blob:/);
    expect(demandees()).toEqual(["a", "b", "e"]);
  });

  it("une planche démontée passe après celles qui sont à l'écran", async () => {
    for (const s of ["a", "b"]) void loadPetite(s).catch(() => {});
    void loadPetite("partie", () => Infinity).catch(() => {});
    void loadPetite("là", () => 300).catch(() => {});
    await souffler();
    demandes[0].rendre();
    await souffler();
    demandes[1].rendre();
    await souffler();
    expect(demandees()).toEqual(["a", "b", "là", "partie"]);
  });

  it("une planche remontée reprend son rang", async () => {
    for (const s of ["a", "b"]) void loadPetite(s).catch(() => {});
    void loadPetite("revenue", () => Infinity).catch(() => {});
    void loadPetite("loin", () => 300).catch(() => {});
    void loadPetite("revenue", () => 0).catch(() => {});
    await souffler();
    demandes[0].rendre();
    await souffler();
    expect(demandees()).toEqual(["a", "b", "revenue"]);
  });

  it("une même photo ne se demande qu'une fois", async () => {
    expect(loadPetite("a")).toBe(loadPetite("a"));
    await souffler();
    demandes[0].rendre();
    await souffler();
    await loadPetite("a");
    expect(demandees()).toEqual(["a"]);
  });

  it("une photo illisible laisse la place, et peut se redemander", async () => {
    const a = loadPetite("a");
    void loadPetite("b").catch(() => {});
    void loadPetite("c").catch(() => {});
    await souffler();
    demandes[0].rater();
    await expect(a).rejects.toThrow("illisible");
    await souffler();
    expect(demandees()).toEqual(["a", "b", "c"]);
    demandes[1].rendre();
    await souffler();
    void loadPetite("a").catch(() => {});
    await souffler();
    expect(demandees()).toEqual(["a", "b", "c", "a"]);
  });

  it("une image de l'album quitté n'entre pas dans le suivant", async () => {
    const a = loadPetite("a");
    await souffler();
    resetThumbs();
    demandes[0].rendre();
    await expect(a).rejects.toThrow();
    expect(cachedPetite("a")).toBeUndefined();
  });

  it("changer d'album rend les places, même si rien ne répond plus", async () => {
    const quittees = Promise.allSettled(["a", "b", "c"].map((s) => loadPetite(s)));
    await souffler();
    resetThumbs();
    void loadPetite("d").catch(() => {});
    void loadPetite("e").catch(() => {});
    void loadPetite("f").catch(() => {});
    await souffler();
    expect(demandees()).toEqual(["a", "b", "d", "e"]);
    // Une réponse en retard ne rend pas une place de plus.
    demandes[0].rendre();
    demandes[1].rendre();
    expect((await quittees).map((q) => q.status)).toEqual(["rejected", "rejected", "rejected"]);
    await souffler();
    expect(demandees()).toEqual(["a", "b", "d", "e"]);
  });

  it("une lecture qui ne finit jamais rend sa place", async () => {
    vi.useFakeTimers();
    const a = loadPetite("a").catch((e: Error) => e);
    void loadPetite("b").catch(() => {});
    void loadPetite("c").catch(() => {});
    await vi.advanceTimersByTimeAsync(0);
    expect(demandees()).toEqual(["a", "b"]);
    await vi.advanceTimersByTimeAsync(10_000);
    expect(await a).toBeInstanceOf(Error);
    expect(demandees()).toEqual(["a", "b", "c"]);
  });

  it("un Worker muet est remplacé, et la photo arrive", async () => {
    vi.useFakeTimers();
    muets = 1;
    void loadPetite("a").catch(() => {});
    await vi.advanceTimersByTimeAsync(0);
    demandes[0].rendre();
    await vi.advanceTimersByTimeAsync(10_000);
    expect(demandees()).toEqual(["a", "a"]);
    demandes[1].rendre();
    await vi.advanceTimersByTimeAsync(0);
    expect(cachedPetite("a")).toMatch(/^blob:/);
  });
});
