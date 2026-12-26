// Deux réglages rapprochés ne s'effacent pas (C-s4).

import { describe, expect, it } from "vitest";
import type { ReglagesCarte } from "./carte";
import { fileDeReglages } from "./file-reglages";

type O = { reglages?: ReglagesCarte; x: number };

/** Une carte tenue comme la fenêtre la tient, et un moteur qui répond quand on
 *  le lui dit. */
function banc(depart: ReglagesCarte = {}) {
  const b = {
    objet: { reglages: depart, x: 0 } as O,
    pas: [] as ReglagesCarte[],
    demandes: [] as { r: ReglagesCarte; rendre: (v: number | undefined) => void }[],
  };
  const regler = fileDeReglages<O>({
    lire: () => b.objet,
    rapport: (_o, r) => new Promise((rendre) => b.demandes.push({ r, rendre })),
    ecrire: (o, r) => {
      b.pas.push(r);
      b.objet = { ...o, reglages: r };
    },
  });
  const tour = () => new Promise<void>((r) => setTimeout(r));
  const repondre = async () => {
    await tour();
    b.demandes.shift()!.rendre(1);
    await tour();
  };
  return { b, regler, repondre };
}

describe("la file des réglages d'une carte", () => {
  it("deux bascules avant la réponse du moteur : les deux restent, un pas chacune", async () => {
    const { b, regler, repondre } = banc();
    const tous = [regler(() => ({ noms: false })), regler(() => ({ relier: false }))];
    await repondre();
    await repondre();
    await Promise.all(tous);
    expect(b.pas).toEqual([{ noms: false }, { noms: false, relier: false }]);
  });

  it("deux lieux renommés coup sur coup gardent leurs deux noms", async () => {
    const { b, regler, repondre } = banc();
    const nommer = (id: string, nom: string) =>
      regler((r) => ({ lieux: { ...r.lieux, [id]: { ...r.lieux?.[id], nom } } }));
    nommer("a", "Maison");
    const fin = nommer("b", "Port");
    await repondre();
    await repondre();
    await fin;
    expect(b.objet.reglages?.lieux).toEqual({ a: { nom: "Maison" }, b: { nom: "Port" } });
  });

  it("une carte changée pendant l'attente : la question se repose, rien n'est écrasé", async () => {
    const { b, regler, repondre } = banc({ palette: "nuit" });
    const fin = regler(() => ({ noms: false }));
    await new Promise((r) => setTimeout(r));
    b.objet = { x: 5, reglages: {} }; // ⌘Z a retiré la palette
    await repondre();
    expect(b.pas).toEqual([]);
    await repondre();
    await fin;
    expect(b.objet).toEqual({ x: 5, reglages: { noms: false } });
  });

  it("un moteur qui échoue ne bloque pas les réglages suivants", async () => {
    let n = 0;
    let objet: O = { x: 0 };
    const regler = fileDeReglages<O>({
      lire: () => objet,
      rapport: async () => {
        if (n++ === 0) throw new Error("moteur");
        return 1;
      },
      ecrire: (o, r) => {
        objet = { ...o, reglages: r };
      },
    });
    await expect(regler(() => ({ noms: false }))).rejects.toThrow("moteur");
    await regler(() => ({ relier: false }));
    expect(objet.reglages).toEqual({ relier: false });
  });

  it("une retouche peut attendre le moteur ; une carte changée entre-temps la fait recalculer", async () => {
    const { b, regler, repondre } = banc();
    const vus: (string | undefined)[] = [];
    const fin = regler(async (r) => {
      vus.push(r.palette);
      if (vus.length === 1) b.objet = { x: 1, reglages: { palette: "nuit" } };
      return { noms: false };
    });
    await repondre();
    await repondre();
    await fin;
    expect(vus).toEqual([undefined, "nuit"]);
    expect(b.objet.reglages).toEqual({ palette: "nuit", noms: false });
  });
});
