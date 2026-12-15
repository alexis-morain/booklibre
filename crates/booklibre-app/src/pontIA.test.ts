// Le pont vers l'IA, côté app : la fixture du protocole rejouée pas à pas
// (la fausse app du serveur parle la même), puis les deux promesses de D6 :
// un geste de la main et un geste de l'IA mêlés ne se perdent pas, et ⌘Z
// défait le geste de l'IA.

import { beforeEach, describe, expect, it } from "vitest";
import type { Album } from "./album";
import { avecApercuPartout } from "./apercu";
import fixture from "./pont.fixture.json";
import { gesteIa, gesteRecu, lireGeste, oublierGestes } from "./ia";
import { chargeDuGeste, etiquetteDe, oublierRevisions, traiter, type Demande, type Histoire } from "./pontIA";

const CAP = 50;

/** `App.apply` : un geste de la main, construit sur le dernier album. */
function main(h: Histoire, edit: (a: Album) => Album): Histoire {
  return { album: edit(h.album), past: [...h.past.slice(-(CAP - 1)), h.album], future: [] };
}

/** `App.undo`, ce que fait ⌘Z. */
function cmdZ(h: Histoire): Histoire {
  if (h.past.length === 0) return h;
  return { album: h.past[h.past.length - 1], past: h.past.slice(0, -1), future: [h.album, ...h.future] };
}

const album = (titre: string) => ({ title: titre }) as unknown as Album;

/** Une pose de l'IA, telle que le serveur l'envoie. */
function poser(revision: number, a: Album, outil = "rename_album"): Demande {
  return {
    type: "poser",
    revision,
    album: a,
    outil,
    resume: `${outil} {}`,
    libelle: { fr: "titre de l’album", en: "album title" },
  };
}

beforeEach(() => oublierRevisions());

describe("le pont vers l'IA", () => {
  it("rejoue la fixture du protocole, réponse pour réponse", () => {
    let h: Histoire | null = { album: fixture.depart as unknown as Album, past: [], future: [] };
    for (const pas of fixture.demandes) {
      if ("main" in pas) {
        h = main(h!, () => JSON.parse(JSON.stringify(pas.main)) as Album);
        continue;
      }
      // Ce qui arrive du canal est du JSON neuf : un objet à chaque fois.
      const d = JSON.parse(JSON.stringify(pas.demande)) as Demande;
      const r = traiter(h, d, CAP);
      expect(JSON.parse(JSON.stringify(r.reponse)), JSON.stringify(pas.demande)).toEqual(pas.reponse);
      h = r.h;
    }
  });

  it("sans album ouvert, rien ne se fait", () => {
    expect(traiter(null, { type: "lire" }, CAP).reponse).toEqual({ ok: false, code: "no_album" });
  });

  it("une pose mal formée se refuse sans rien toucher", () => {
    const h: Histoire = { album: album("A"), past: [], future: [] };
    const r = traiter(h, { type: "poser", revision: 1, album: album("B") }, CAP);
    expect(r.reponse).toEqual({ ok: false, code: "bad_request" });
    expect(r.h).toBe(h);
  });

  it("un geste de la main et un geste de l'IA mêlés ne se perdent pas", () => {
    let h: Histoire = { album: album("Départ"), past: [], future: [] };
    // L'IA lit…
    const lu = traiter(h, { type: "lire" }, CAP).reponse;
    // …la personne retouche pendant que l'IA calcule…
    h = main(h, (a) => ({ ...a, title: "Main" }));
    // …la pose de l'IA, faite sur l'album lu, est refusée : rien de la main ne part.
    const refus = traiter(h, poser(lu.revision as number, album("IA sur l'ancien")), CAP);
    expect(refus.reponse).toEqual({ ok: true, etat: "conflit" });
    expect(refus.h).toBe(h);
    // Le serveur relit et recommence sur l'album de la main.
    const relu = traiter(h, { type: "lire" }, CAP).reponse;
    const base = relu.album as Album;
    const r = traiter(h, poser(relu.revision as number, { ...base, subtitle: "IA" } as Album), CAP);
    expect(r.reponse.etat).toBe("applique");
    h = r.h!;
    expect(h.album.title).toBe("Main");
    expect((h.album as unknown as { subtitle: string }).subtitle).toBe("IA");
    // Et un geste de la main après celui de l'IA se construit dessus.
    h = main(h, (a) => ({ ...a, title: "Main encore" }));
    expect(h.album.title).toBe("Main encore");
    expect((h.album as unknown as { subtitle: string }).subtitle).toBe("IA");
    expect(h.past).toHaveLength(3);
  });

  it("⌘Z défait le geste de l'IA, et ⌘⇧Z le refait avec son étiquette", () => {
    let h: Histoire = { album: album("Départ"), past: [], future: [] };
    const avant = h.album;
    const lu = traiter(h, { type: "lire" }, CAP).reponse;
    h = traiter(h, poser(lu.revision as number, album("IA")), CAP).h!;
    expect(etiquetteDe(h.album)?.libelle.fr).toBe("titre de l’album");
    h = cmdZ(h);
    expect(h.album).toBe(avant);
    // Le serveur voit le pas défait comme un pas de l'IA, qu'il peut refaire.
    const r = traiter(h, { type: "refaire" }, CAP);
    expect(r.reponse.ok).toBe(true);
    expect(r.h!.album.title).toBe("IA");
    expect(r.change?.sens).toBe("refaire");
  });

  it("un pas de l'IA garde son étiquette quand le lien d'aperçu est posé partout", () => {
    let h: Histoire = { album: album("Départ"), past: [], future: [] };
    const lu = traiter(h, { type: "lire" }, CAP).reponse;
    h = traiter(h, poser(lu.revision as number, album("IA")), CAP).h!;
    h = avecApercuPartout(h, { url: "https://share.booklibre.app/" + "0".repeat(32), expire_le: "2027-01-01" });
    expect(etiquetteDe(h.album)?.outil).toBe("rename_album");
    expect(traiter(h, { type: "annuler" }, CAP).reponse.ok).toBe(true);
  });

  it("chaque geste appliqué émet une charge que l'onglet IA lit comme « connectée »", () => {
    const h: Histoire = { album: album("Départ"), past: [], future: [] };
    const lu = traiter(h, { type: "lire" }, CAP).reponse;
    const r = traiter(h, poser(lu.revision as number, album("IA")), CAP);
    const charge = chargeDuGeste(r.change!, "fr");
    expect(charge).toEqual({ outil: "rename_album", libelle: "titre de l’album" });
    oublierGestes();
    gesteRecu(lireGeste(JSON.parse(JSON.stringify(charge))));
    expect(gesteIa()).toEqual(charge);
    const defait = traiter(r.h, { type: "annuler" }, CAP);
    expect(chargeDuGeste(defait.change!, "en")).toEqual({ outil: "undo", libelle: "album title" });
  });

  it("l'historique garde au plus `cap` pas, comme l'éditeur", () => {
    let h: Histoire = { album: album("0"), past: [], future: [] };
    for (let i = 1; i <= 5; i++) {
      const lu = traiter(h, { type: "lire" }, 3).reponse;
      h = traiter(h, poser(lu.revision as number, album(String(i))), 3).h!;
    }
    expect(h.past).toHaveLength(3);
    const r = traiter(h, { type: "historique" }, 3).reponse;
    expect((r.etapes as unknown[]).length).toBe(3);
  });
});
