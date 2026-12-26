// L'export du PDF sur iPhone : ce qu'il retient, ce qu'il dit, ce qu'il grise.

import { renderToStaticMarkup } from "react-dom/server";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import type { Album } from "./album";
import type { Defaut, PrevolReport } from "./bridge";
import { type EtapeExport, ExportIphoneVue } from "./ExportIphone";
import {
  aRetoucher,
  estAnnule,
  phraseSurIphone,
  relireExport,
  retenirExport,
  retraitAuRetour,
  suiteDuRetrait,
} from "./export-iphone";
import { setLangue } from "./i18n";

beforeEach(() => setLangue("fr"));
afterEach(() => setLangue("en"));

const album = {
  version: 8,
  title: "Corse",
  trim_mm: { w: 210, h: 210 },
  bleed_mm: 3,
  spreads: [
    { template: "vide", slots: [] },
    { template: "solo", slots: [{ src: "a.jpg", focal: [0.5, 0.5] }] },
  ],
} as unknown as Album;

const petite: Defaut = {
  regle: "resolution",
  bloquant: false,
  planche: 2,
  case: 0,
  src: "a.jpg",
  cause: "180 ppi",
  remede: "remplacez-la",
  phrase: { cause: "resolution.case", remede: "resolution.changer", valeurs: { ppi: "180" } },
} as unknown as Defaut;

const rapport = (r: Partial<PrevolReport>): PrevolReport =>
  ({ ok: true, defauts: [], acquittement: [], ...r }) as unknown as PrevolReport;

const rien = () => {};
const rendre = (p: Partial<Parameters<typeof ExportIphoneVue>[0]> = {}) =>
  renderToStaticMarkup(
    <ExportIphoneVue
      album={album}
      etape={{ etape: "controle" } as EtapeExport}
      report={rapport({})}
      panne={null}
      erreur={null}
      coche={false}
      retiree={null}
      onCoche={rien}
      onAlbum={rien}
      onVoir={rien}
      onRetoucher={rien}
      onRetirer={rien}
      onRemettre={rien}
      onReessayer={rien}
      onExporter={rien}
      onAnnuler={rien}
      onPartager={rien}
      {...p}
    />,
  );
const bouton = (html: string) => html.match(/<button class="iphone-cta"[^>]*>/)?.[0] ?? "";

describe("le contrôle", () => {
  it("n'offre pas d'exporter tant qu'il n'a rien rendu", () => {
    expect(bouton(rendre({ report: null }))).toContain("disabled");
  });

  it("vert, il ouvre l'export et ne demande rien", () => {
    const html = rendre();
    expect(bouton(html)).not.toContain("disabled");
    expect(html).not.toContain('type="checkbox"');
    expect(html).toContain("2 planches");
  });

  it("une photo trop petite se nomme, se voit, se retire, et demande la case", () => {
    const report = rapport({
      defauts: [petite],
      acquittement: [{ fichier: "interieur", page: 3, ppi: 180 }],
    });
    const html = rendre({ report });
    expect(html).toContain("Planche 2");
    expect(html).toMatch(/aria-label="Voir[^"]*[Pp]lanche 2/);
    expect(html).toMatch(/aria-label="Retirer[^"]*[Pp]lanche 2/);
    expect(bouton(html)).toContain("disabled");
    expect(bouton(html)).toContain('aria-describedby="export-requis"');
    expect(html).toMatch(/type="checkbox"[\s\S]*page 3/);
    expect(bouton(rendre({ report, coche: true }))).not.toContain("disabled");
  });

  it("un refus grise l'export, et aucune case ne le lève", () => {
    const refus = { ...petite, regle: "objet_pli", bloquant: true, src: undefined } as Defaut;
    const html = rendre({ report: rapport({ ok: false, defauts: [refus] }), coche: true });
    expect(html).toContain("Un défaut empêche l’export.");
    expect(bouton(html)).toContain("disabled");
    expect(html).not.toContain('type="checkbox"');
  });

  it("arrêté, il dit pourquoi et se relance", () => {
    const html = rendre({ report: null, panne: { titre: "Panne", detail: "disque plein" } });
    expect(html).toContain('role="alert"');
    expect(html).toContain("disque plein");
    expect(bouton(html)).not.toContain("disabled");
    expect(html).toContain("Réessayer");
  });

  it("une photo retirée se remet", () => {
    expect(rendre({ retiree: 4 })).toContain("Photo retirée de la planche 4.");
    expect(rendre()).not.toContain("Remettre");
  });
});

describe("le rendu et le fichier", () => {
  it("montre sa progression, et ne s'annule qu'une fois", () => {
    const html = rendre({ etape: { etape: "rendu", fait: 12, total: 48 } });
    expect(html).toContain('aria-valuenow="25"');
    expect(html).toContain("Annuler");
    const annule = rendre({ etape: { etape: "rendu", fait: 12, total: 48, annule: true } });
    expect(annule).toMatch(/<button[^>]*disabled/);
  });

  it("ne dit « parti » qu'une fois partagé", () => {
    const exporte = { nom: "Corse.pdf", octets: 95_000_000, secondes: 0 };
    const html = rendre({ etape: { etape: "pret", exporte, partage: false } });
    expect(html).toContain("Corse.pdf");
    expect(html).toContain("1 s");
    expect(html).not.toContain("est parti");
    expect(rendre({ etape: { etape: "pret", exporte, partage: true } })).toContain("est parti");
  });
});

describe("la page rechargée par iOS", () => {
  const stock = () => {
    const m = new Map<string, string>();
    return {
      getItem: (k: string) => m.get(k) ?? null,
      setItem: (k: string, v: string) => void m.set(k, v),
      removeItem: (k: string) => void m.delete(k),
    };
  };
  it("retrouve l'album et le jeton, et oublie ce qu'on lui dit d'oublier", () => {
    const s = stock();
    retenirExport({ album: "/a", jeton: "j" }, s);
    expect(relireExport(s)).toEqual({ album: "/a", jeton: "j" });
    retenirExport(null, s);
    expect(relireExport(s)).toBeNull();
    s.setItem("iphone.export", "{");
    expect(relireExport(s)).toBeNull();
  });
});

describe("les phrases", () => {
  it("ne renvoient jamais à un geste d'ordinateur", () => {
    for (const langue of ["fr", "en"] as const) {
      setLangue(langue);
      for (const regle of ["police_desaccord", "fond_perdu", "resolution", "objet_pli"]) {
        expect(phraseSurIphone({ ...petite, regle } as Defaut)).not.toMatch(
          /\bMac\b|ordinateur|computer|clic|click|menu|case plus petite|remplacez|smaller cell|replace it/i,
        );
      }
    }
  });
  it("une annulation n'est pas une panne", () => {
    expect(estAnnule("export annulé")).toBe(true);
    expect(estAnnule(new Error("disque plein"))).toBe(false);
  });
});

describe("retoucher depuis un refus", () => {
  const avec = (p: Partial<Album["spreads"][number]>): Album =>
    ({ ...album, spreads: [album.spreads[0], { ...album.spreads[1], ...p }] }) as Album;
  const defaut = (d: Partial<Defaut>) => ({ ...petite, bloquant: true, ...d }) as Defaut;
  const bloc = [{ contenu: { type: "texte" } }] as unknown as Album["spreads"][number]["objets"];
  // La planche en cause est la première du rapport, la page collée.
  const collee = (p: Partial<Album["spreads"][number]>): Album =>
    ({ ...album, spreads: [{ ...album.spreads[1], ...p }] }) as Album;
  const refus = (d: Defaut, a: Album) => rendre({ album: a, report: rapport({ ok: false, defauts: [d] }) });

  it("mène à la planche et à la case du rapport", () => {
    expect(aRetoucher(petite, album)).toEqual({ planche: 2, cellule: 0 });
    // Un bord de case carnet ne porte pas le nom de sa photo.
    expect(aRetoucher(defaut({ regle: "case_carnet", src: undefined }), album)).toEqual({ planche: 2, cellule: 0 });
    expect(aRetoucher(defaut({ regle: "legende_coupee" }), album)).toEqual({ planche: 2, cellule: 0 });
  });
  it("se tait quand l'album n'est plus celui du rapport", () => {
    expect(aRetoucher({ ...petite, src: "b.jpg" } as Defaut, album)).toBeNull();
    expect(aRetoucher({ ...petite, case: 3 } as Defaut, album)).toBeNull();
    expect(aRetoucher({ ...petite, planche: 9 } as Defaut, album)).toBeNull();
    expect(aRetoucher({ ...petite, planche: undefined } as Defaut, album)).toBeNull();
  });
  it("sort une photo de la page collée, pas un bloc", () => {
    const d = defaut({ regle: "imposition", planche: 1, case: undefined, src: undefined });
    expect(aRetoucher(d, collee({}))).toEqual({ planche: 1, cellule: null });
    expect(aRetoucher(d, collee({ objets: bloc }))).toBeNull();
    expect(aRetoucher(d, collee({ slots: [] }))).toBeNull();
  });
  it("ne promet pas ce que la retouche ne sait pas faire", () => {
    for (const regle of ["objet_pli", "objet_coupe", "quatrieme_deborde", "couverture_resolution", "sticker_inconnu"])
      expect(aRetoucher(defaut({ regle }), album), regle).toBeNull();
    // Une légende de planche n'a pas de case.
    expect(aRetoucher(defaut({ regle: "legende_coupee", case: undefined, src: undefined }), album)).toBeNull();
  });
  it("la phrase et le bouton vont ensemble", () => {
    const cas: [Defaut, Album][] = [
      [petite, album],
      [petite, avec({ locked: true })],
      [petite, avec({ slots: [] })],
      [defaut({ regle: "case_carnet", src: undefined }), album],
      [defaut({ regle: "objet_pli" }), album],
      [defaut({ regle: "imposition", planche: 1, case: undefined, src: undefined }), collee({ objets: bloc })],
    ];
    for (const [langue, mot, geste] of [
      ["fr", "Retoucher", /[Rr]etouchez/],
      ["en", "Edit", /\b[Ee]dit (the spread|it)\b/],
    ] as const) {
      setLangue(langue);
      for (const [d, a] of cas) {
        const offert = aRetoucher(d, a) !== null;
        const dit = phraseSurIphone(d, a);
        expect(geste.test(dit), `${langue} ${d.regle} : ${dit}`).toBe(offert);
        expect(refus(d, a).includes(`>${mot}<`), `${langue} ${d.regle}`).toBe(offert);
        expect(dit).not.toMatch(/\bMac\b|ordinateur|computer|clic|click|menu/i);
      }
    }
  });
  it("une planche verrouillée ne promet pas de changer sa disposition", () => {
    expect(phraseSurIphone(petite, avec({ locked: true }))).toContain("verrouillée");
    expect(phraseSurIphone(petite, avec({ locked: true }))).not.toContain("changer sa disposition");
    expect(phraseSurIphone(petite, album)).toContain("changer sa disposition");
  });
  it("remplacer ne répare que la définition", () => {
    const verrouillee = avec({ locked: true });
    expect(phraseSurIphone(petite, verrouillee)).toContain("remplacer");
    const carnet = phraseSurIphone(defaut({ regle: "case_carnet", src: undefined }), verrouillee);
    expect(carnet).toContain("verrouillée");
    expect(carnet).not.toContain("remplacer");
  });
  it("une page de gauche verrouillée ne se libère qu'à sa dernière photo", () => {
    const d = defaut({ regle: "imposition", planche: 1, case: undefined, src: undefined });
    const une = album.spreads[1].slots;
    const verso = { template: "g_1x1l_v_verso", locked: true };
    expect(aRetoucher(d, collee({ ...verso, slots: [...une, ...une] }))).toBeNull();
    expect(aRetoucher(d, collee({ ...verso, slots: une }))).not.toBeNull();
    expect(aRetoucher(d, collee({ ...verso, locked: false, slots: [...une, ...une] }))).not.toBeNull();
  });
});

describe("remettre une photo retirée", () => {
  const apres = { ...album } as Album;
  const retouche = { ...album } as Album;
  const r = { dir: "/a", avant: album, apres: null, planche: 2 };

  it("vaut pour l'album né du retrait, et pour lui seul", () => {
    expect(suiteDuRetrait(r, album)).toBe(r);
    const pose = suiteDuRetrait(r, apres);
    expect(pose).toEqual({ ...r, apres });
    expect(suiteDuRetrait(pose, apres)).toBe(pose);
    expect(suiteDuRetrait(pose, retouche)).toBeNull();
    expect(suiteDuRetrait(null, album)).toBeNull();
  });
  it("revient du feuilletage, pas d'une retouche", () => {
    const pose = { ...r, apres };
    expect(retraitAuRetour(pose, apres)).toBe(pose);
    expect(retraitAuRetour(pose, retouche)).toBeNull();
    expect(retraitAuRetour(r, retouche)).toBeNull();
  });
});
