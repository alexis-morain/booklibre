import { beforeEach, describe, expect, it, vi } from "vitest";
import type { Album } from "./album";
import type { DemandeCarte } from "./carte";

const pont = vi.hoisted(() => ({
  telechargerFondDeCarte: vi.fn(),
  annulerFondDeCarte: vi.fn(async () => {}),
}));
vi.mock("./bridge", () => pont);
import { annuler, colophonComplete, etatFond, oublierEchec, telecharger, zoneDe } from "./fond-carte";

const album = { spreads: [] } as unknown as Album;
const demande: DemandeCarte = { source: "photos", largeur_mm: 100 };

beforeEach(() => {
  annuler();
  oublierEchec();
  vi.clearAllMocks();
});

describe("le téléchargement d'un fond de carte (K3)", () => {
  it("dit où il en est, puis qu'il est arrivé", async () => {
    let finir = () => {};
    let progres: (f: number, t: number) => void = () => {};
    pont.telechargerFondDeCarte.mockImplementation((_a, _d, p) => {
      progres = p;
      return new Promise<void>((r) => (finir = r));
    });
    const { recus } = etatFond();
    const fini = telecharger(album, demande);
    progres(3, 12);
    expect(etatFond().enCours).toEqual({ faites: 3, total: 12 });
    // Un second clic n'en lance pas un second.
    await telecharger(album, demande);
    expect(pont.telechargerFondDeCarte).toHaveBeenCalledTimes(1);
    finir();
    await fini;
    expect(etatFond()).toMatchObject({ enCours: null, echec: null, recus: recus + 1 });
  });

  it("garde la raison d'un échec, et se tait d'une annulation", async () => {
    pont.telechargerFondDeCarte.mockRejectedValueOnce({ genre: "reseau", detail: "x" });
    await telecharger(album, demande);
    expect(etatFond()).toMatchObject({ enCours: null, echec: "reseau" });
    pont.telechargerFondDeCarte.mockRejectedValueOnce({ genre: "annule", detail: "x" });
    await telecharger(album, demande);
    expect(etatFond()).toMatchObject({ enCours: null, echec: null });
    pont.telechargerFondDeCarte.mockRejectedValueOnce("inattendu");
    await telecharger(album, demande);
    expect(etatFond().echec).toBe("format");
  });

  it("annuler rend la main tout de suite, et le progrès tardif ne compte plus", async () => {
    let finir: (e: unknown) => void = () => {};
    let progres: (f: number, t: number) => void = () => {};
    pont.telechargerFondDeCarte.mockImplementationOnce((_a, _d, p) => {
      progres = p;
      return new Promise<void>((_, non) => (finir = non));
    });
    const { recus } = etatFond();
    const fini = telecharger(album, demande);
    annuler();
    expect(pont.annulerFondDeCarte).toHaveBeenCalledTimes(1);
    progres(5, 12);
    finir({ genre: "annule" });
    await fini;
    expect(etatFond()).toMatchObject({ enCours: null, echec: null, recus });
  });

  it("annulé quand le fichier était déjà écrit, il compte comme reçu", async () => {
    let finir = () => {};
    pont.telechargerFondDeCarte.mockImplementationOnce(() => new Promise<void>((r) => (finir = r)));
    const { recus } = etatFond();
    const fini = telecharger(album, demande);
    annuler();
    finir();
    await fini;
    expect(etatFond()).toMatchObject({ enCours: null, echec: null, recus: recus + 1 });
  });

  it("la zone suit le cadrage et les lieux, pas les couleurs ni les noms", () => {
    const zone = (reglages: DemandeCarte["reglages"], a = album) => zoneDe(a, { ...demande, reglages });
    expect(zone({ palette: "nuit", lieux: { x: { nom: "Ici" } } })).toBe(zone({}));
    for (const r of [
      { cadrage: { lat: 1, lon: 2, demi_km: 3 } },
      { lieux: { x: { masque: true } } },
      { ajoutes: [{ id: "ajout:1", nom: "Ici", lat: 1, lon: 2 }] },
    ])
      expect(zone(r)).not.toBe(zone({}));
    // Le cadre englobe le tracé : le relier, le courber ou le réordonner le change.
    const courbe = { trajet: { courbe: true } };
    expect(zone({ relier: false })).not.toBe(zone({}));
    expect(zone(courbe)).not.toBe(zone({}));
    expect(zone({ ...courbe, ordre: ["b", "a"] })).not.toBe(zone(courbe));
    // Même cadrée à la main, la carte garde le rapport de ses lieux.
    const cadrage = { lat: 1, lon: 2, demi_km: 3 };
    expect(zone({ cadrage, lieux: { x: { masque: true } } })).not.toBe(zone({ cadrage }));
    // L'élargir sur la page ne demande pas d'autres tuiles.
    expect(zoneDe(album, { ...demande, largeur_mm: demande.largeur_mm + 40 })).toBe(zoneDe(album, demande));
    expect(zone({}, { ...album, album_id: "autre" })).not.toBe(zone({}));
  });
});

describe("les mentions ajoutées à la page de colophon", () => {
  const avec = (text: string) =>
    ({ spreads: [{ template: "texte" }, { template: "colophon", slots: [], text }] }) as unknown as Album;
  it("s'écrivent sur la page lue, jamais sur une page retouchée depuis", () => {
    const lu = avec("Pour Jeanne");
    expect(colophonComplete(lu, lu, [1, "Pour Jeanne\n© OSM"]).spreads[1].text).toBe("Pour Jeanne\n© OSM");
    const retouche = avec("Pour Paul");
    expect(colophonComplete(retouche, lu, [1, "Pour Jeanne\n© OSM"])).toBe(retouche);
    expect(colophonComplete(lu, lu, [0, "x"])).toBe(lu);
  });
});
