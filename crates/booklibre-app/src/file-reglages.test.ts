// Deux réglages rapprochés ne s'effacent pas (C-s4).

import { describe, expect, it } from "vitest";
import type { ReglagesCarte } from "./carte";
import { ajouterLieu, normaliserReglages, ordreDeplace, reglerLieu } from "./edits";
import { fileDeReglages } from "./file-reglages";

type O = { reglages?: ReglagesCarte; x: number };

/** Une carte tenue comme la fenêtre la tient, et un moteur qui répond quand on
 *  le lui dit. */
function banc(depart: ReglagesCarte = {}) {
  const b = {
    objet: { reglages: depart, x: 0 } as O,
    pas: [] as ReglagesCarte[],
    abandons: 0,
    demandes: [] as { r: ReglagesCarte; rendre: (v: number | undefined) => void }[],
  };
  const regler = fileDeReglages<O>({
    lire: () => b.objet,
    rapport: (_o, r) => new Promise((rendre) => b.demandes.push({ r, rendre })),
    ecrire: (o, r) => {
      b.pas.push(r);
      return (b.objet = { ...o, reglages: r });
    },
    abandonner: () => b.abandons++,
  });
  const tour = () => new Promise<void>((r) => setTimeout(r));
  const repondre = async () => {
    await tour();
    b.demandes.shift()!.rendre(1);
    await tour();
  };
  return { b, regler, repondre };
}

describe("les lieux d'une carte (K1)", () => {
  it("un ajout prend un numéro jamais repris à un autre", () => {
    const { id, reglages } = ajouterLieu({}, " Corte ", { lat: 42.3, lon: 9.15 });
    expect(id).toBe("ajout:1");
    expect(reglages.ajoutes).toEqual([{ id: "ajout:1", nom: "Corte", lat: 42.3, lon: 9.15 }]);
    expect(ajouterLieu({ ajoutes: [{ id: "ajout:7", lat: 0, lon: 0 }] }, "", { lat: 1, lon: 1 }).id).toBe("ajout:8");
    // Un album.json retouché à la main : le même numéro que le moteur.
    for (const la of ["ajout:4294967295", "ajout:+5", "ajout:x"])
      expect(ajouterLieu({ ajoutes: [{ id: la, lat: 0, lon: 0 }] }, "", { lat: 1, lon: 1 }).id).toBe("ajout:1");
  });

  it("rendre un réglage à la carte l'efface, sans toucher aux autres", () => {
    const r = { lieux: { a: { note: "x", position: { lat: 1, lon: 2 } }, b: { masque: true } } };
    expect(normaliserReglages({ ...r, ...reglerLieu(r, "a", { position: undefined }) }).lieux).toEqual({
      a: { note: "x" },
      b: { masque: true },
    });
  });

  it("un lieu passe son voisin et s'arrête en butée", () => {
    expect(ordreDeplace(["a", "b", "c"], "b", -1)).toEqual(["b", "a", "c"]);
    expect(ordreDeplace(["a", "b", "c"], "b", 1)).toEqual(["a", "c", "b"]);
    expect(ordreDeplace(["a", "b"], "a", -1)).toEqual(["a", "b"]);
  });

  it("deux ajouts avant la réponse du moteur : deux lieux, un pas chacun", async () => {
    const { b, regler, repondre } = banc();
    const ajout = (nom: string) => regler((r) => ajouterLieu(r, nom, { lat: 1, lon: 1 }).reglages);
    const tous = [ajout("a"), ajout("b")];
    await repondre();
    await repondre();
    await Promise.all(tous);
    expect(b.pas).toHaveLength(2);
    expect(b.objet.reglages?.ajoutes?.map((a) => a.id)).toEqual(["ajout:1", "ajout:2"]);
  });
});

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

  it("une autre carte prend la place pendant l'attente : rien ne s'écrit sur elle", async () => {
    const { b, regler, repondre } = banc();
    const tous = [regler(() => ({ noms: false })), regler(() => ({ relier: false }))];
    await new Promise((r) => setTimeout(r));
    const voisine: O = { x: 5, reglages: {} };
    b.objet = voisine; // planche supprimée, ou ⌘Z
    await repondre();
    await Promise.all(tous);
    expect(b.objet).toBe(voisine);
    expect(b.pas).toEqual([]);
    expect(b.demandes).toEqual([]); // le second n'a même pas interrogé le moteur
    expect(b.abandons).toBe(2);
    const fin = regler(() => ({ noms: false })); // un geste neuf vise la nouvelle
    await repondre();
    await fin;
    expect(b.objet.reglages).toEqual({ noms: false });
  });

  it("⌘Z rend l'objet d'origine : les réglages suivants s'écrivent", async () => {
    const { b, regler, repondre } = banc();
    const origine = b.objet;
    regler(() => ({ palette: "nuit" }));
    await repondre();
    b.objet = origine;
    const tous = [regler(() => ({ noms: false })), regler(() => ({ relier: false }))];
    await repondre();
    await repondre();
    await Promise.all(tous);
    expect(b.objet.reglages).toEqual({ noms: false, relier: false });
    expect(b.abandons).toBe(0);
  });

  it("un geste commencé avant un réglage le suit ; commencé sur une autre carte, non", async () => {
    const { b, regler, repondre } = banc();
    const depart = b.objet;
    regler(() => ({ noms: false }));
    await repondre();
    const fin = regler(() => ({ relier: false }), depart);
    await repondre();
    await fin;
    expect(b.objet.reglages).toEqual({ noms: false, relier: false });
    await regler(() => ({ noms: true }), { x: 9 });
    expect(b.pas).toHaveLength(2);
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
        return (objet = { ...o, reglages: r });
      },
    });
    await expect(regler(() => ({ noms: false }))).rejects.toThrow("moteur");
    await regler(() => ({ relier: false }));
    expect(objet.reglages).toEqual({ relier: false });
  });

  it("une retouche peut attendre le moteur", async () => {
    const { b, regler, repondre } = banc();
    const fin = regler(async () => ({ noms: false }));
    await repondre();
    await fin;
    expect(b.objet.reglages).toEqual({ noms: false });
  });
});
