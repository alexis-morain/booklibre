// The scene's own arithmetic, without a canvas and without the engine.
//
// The exhaustive comparison lives in `parity.test.ts`: nine spreads, six
// page shapes, against the engine's golden dump. What is tested here is what
// the fixture cannot show — the hit test that replaces the `<div>` a canvas
// takes away, and the two rules the assembler applies on top of the dump.

import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";
import fixture from "./geometrie.fixture.json";
import {
  Album,
  imageSpan,
  PHOTO_CAPTION_DROP_MM,
  slidingRoom,
  Spread,
  spreadGeometry,
} from "./album";
import { Dump, setGeometrie } from "./geometrie";
import { enOrdreDeLecture, nomDObjet } from "./SceneProxies";
import { setLangue } from "./i18n";
import { setStickers } from "./sticker";
import {
  FIL,
  angleEcran,
  avecRecadrage,
  boiteExterne,
  emprise,
  versRepereCase,
  contains,
  corners,
  coteDe,
  coteDuGlisse,
  decalage,
  depthOfCell,
  encreDePage,
  fondA,
  distanceToTrim,
  gaucheCollee,
  hitTest,
  caseAuPoint,
  depotSurLaPage,
  horsMarge,
  pageDePose,
  recouvre,
  replier,
  retenirAuPli,
  SceneObject,
  estLibre,
  sceneOf,
  sousLeDoigt,
  touche,
  traverseLePli,
} from "./scene";
import { Habit, Objet } from "./album";
import { avecHabit, habilleesDe, pageDe } from "./cadre";

setGeometrie(fixture as unknown as Dump);

const g = spreadGeometry({
  trim_mm: fixture.trim_mm,
  bleed_mm: fixture.bleed_mm,
} as Album);

/** A width proportional to the glyph count: enough to give captions ink,
 *  and no font file in sight. */
const mesure = (s: string, tailleMm: number) => s.length * tailleMm * 0.5;

function planche(template: string, n: number): Spread {
  return {
    template,
    slots: Array.from({ length: n }, (_, i) => ({
      src: `${i}.jpg`,
      focal: [0.5, 0.42] as [number, number],
    })),
  };
}

describe("two boxes one over the other", () => {
  it("says yes to an overlap, no to a tangency", () => {
    const a = { x: 0, y: 0, w: 10, h: 10 };
    expect(recouvre(a, 0, { x: 9, y: 9, w: 10, h: 10 }, 0)).toBe(true);
    // Deux boîtes qui se touchent par un bord ne se recouvrent pas : une
    // photo posée bord à bord avec un bloc laisse les deux entiers.
    expect(recouvre(a, 0, { x: 10, y: 0, w: 10, h: 10 }, 0)).toBe(false);
    expect(recouvre(a, 0, { x: 0, y: 10, w: 10, h: 10 }, 0)).toBe(false);
    expect(recouvre(a, 0, { x: 20, y: 20, w: 10, h: 10 }, 0)).toBe(false);
  });

  it("is symmetric, and sees one box entirely inside the other", () => {
    const grande = { x: 0, y: 0, w: 100, h: 100 };
    const petite = { x: 40, y: 40, w: 5, h: 5 };
    expect(recouvre(grande, 0, petite, 0)).toBe(true);
    expect(recouvre(petite, 0, grande, 0)).toBe(true);
  });

  it("reads the angle, and needs the second box's own normals", () => {
    const photo = { x: 100, y: 100, w: 60, h: 40 };
    // Droit il dégage la photo de deux millimètres ; tourné, son coin y entre.
    const frole = { x: 162, y: 95, w: 40, h: 40 };
    expect(recouvre(frole, 0, photo, 0)).toBe(false);
    expect(recouvre(frole, 45, photo, 0)).toBe(true);
    // Le piège de la séparation d'axes : un carré tourné posé au coin de la
    // photo la manque, et seules ses propres normales le disent — sur celles
    // de la photo, les deux projections se chevauchent en x comme en y.
    const coin = { x: 160, y: 140, w: 20, h: 20 };
    expect(recouvre(coin, 45, photo, 0)).toBe(false);
    expect(recouvre(photo, 0, coin, 45)).toBe(false);
  });
});

describe("what sits under a point", () => {
  it("answers nothing for bare paper", () => {
    const scene = sceneOf(planche("duo_portrait", 2), g, mesure);
    // The gutter runs down the middle of a two-cell spread and belongs to
    // no object: the click that lands there deselects, it does not select.
    expect(hitTest(scene, g.w / 2, g.h / 2)).toBeNull();
    // And nothing at all lies outside the media box.
    expect(hitTest(scene, -10, -10)).toBeNull();
  });

  it("answers the photograph under the pointer", () => {
    const scene = sceneOf(planche("duo_portrait", 2), g, mesure);
    const first = scene.objects[0].rect;
    const at = hitTest(scene, first.x + first.w / 2, first.y + first.h / 2);
    expect(at).toBe(0);
    expect(scene.objects[at!].role).toMatchObject({ role: "photo", cell: 0 });
  });

  it("reads from the front: a caption laid over a photograph wins", () => {
    const spread = planche("full1", 1);
    spread.slots[0].caption = "la traversée";
    const scene = sceneOf(spread, g, mesure);
    // A full-bleed photograph covers the whole media box, so its caption —
    // painted after it — sits over it. The reader sees the caption there,
    // and so must the hit test.
    const legende = scene.objects[1];
    expect(legende.role.role).toBe("photo_caption");
    const at = hitTest(scene, legende.rect.x + 1, legende.rect.y + 1);
    expect(at).toBe(1);
  });

  it("is the paint order read backwards, whatever the reading order says", () => {
    const spread = planche("quad", 4);
    spread.caption = "un chapitre";
    const scene = sceneOf(spread, g, mesure);
    // The chapter caption is last painted and last read here; what the hit
    // test uses is the depth, and the depth is the index.
    const dernier = scene.objects.length - 1;
    const r = scene.objects[dernier].rect;
    expect(hitTest(scene, r.x + 0.5, r.y + 0.5)).toBe(dernier);
  });

  it("holds a point on its own edge", () => {
    const r = { x: 10, y: 20, w: 30, h: 40 };
    expect(contains(r, 10, 20)).toBe(true);
    expect(contains(r, 40, 60)).toBe(true);
    expect(contains(r, 40.001, 60)).toBe(false);
  });
});

describe("cells and depths", () => {
  it("translates a cell into a depth, and says so when there is none", () => {
    const scene = sceneOf(planche("quad", 4), g, mesure);
    expect(depthOfCell(scene, 2)).toBe(2);
    expect(depthOfCell(scene, 9)).toBeNull();
  });

  it("keeps the reading rank of a caption behind its own photograph", () => {
    const spread = planche("duo", 2);
    spread.slots[0].caption = "la plage";
    const scene = sceneOf(spread, g, mesure);
    expect(scene.objects.map((o) => o.role.role)).toEqual([
      "photo",
      "photo",
      "photo_caption",
    ]);
    expect(scene.objects.map((o) => o.reading)).toEqual([0, 1, 2]);
  });
});

describe("what the assembler adds on top of the dump", () => {
  it("gives an empty caption no object at all", () => {
    const spread = planche("duo", 2);
    spread.slots[0].caption = "";
    expect(sceneOf(spread, g, mesure).objects).toHaveLength(2);
  });

  it("renders a template nobody knows as one margined box, silently", () => {
    const scene = sceneOf(planche("gabarit-repare-a-la-main", 3), g, mesure);
    expect(scene.objects).toHaveLength(1);
    expect(scene.objects[0].role.role).toBe("photo");
  });

  it("makes the three text pages one role", () => {
    for (const template of ["garde", "texte", "colophon"]) {
      const spread = planche(template, 0);
      spread.text = "Un été\n\nCalvi, Corse";
      const scene = sceneOf(spread, g, mesure);
      expect(scene.objects).toHaveLength(1);
      const role = scene.objects[0].role;
      expect(role.role).toBe("text");
      // The blank line prints nothing and still takes its turn.
      if (role.role === "text") {
        expect(role.lines.map((l) => l.text)).toEqual(["Un été", "Calvi, Corse"]);
        expect(role.lines[1].dyMm).toBeGreaterThan(0);
      }
    }
  });

  it("gives a text page with nothing written no object", () => {
    const spread = planche("texte", 0);
    spread.text = "";
    expect(sceneOf(spread, g, mesure).objects).toHaveLength(0);
  });
});

// The names the keyboard says out loud. They are built from the role code
// and its parameters — never from a sentence the engine wrote — so the two
// languages each get their own word order instead of one inheriting the
// other's.
describe("what the keyboard calls an object", () => {
  it("names a photograph by its rank and its file", () => {
    setLangue("fr");
    const scene = sceneOf(planche("duo", 2), g, mesure);
    expect(nomDObjet(scene.objects[0], scene)).toBe("Photo 1 sur 2, 0.jpg");
    setLangue("en");
    expect(nomDObjet(scene.objects[1], scene)).toBe("Photo 2 of 2, 1.jpg");
  });

  it("says a photograph's alerts in its name, and only its own", () => {
    setLangue("fr");
    const scene = sceneOf(planche("duo", 2), g, mesure);
    const alertes = new Map([[1, [{ code: "sous_resolution" as const, ppi: 220 }]]]);
    expect(nomDObjet(scene.objects[1], scene, alertes)).toBe(
      "Photo 2 sur 2, 1.jpg, 220 ppi, sous 250",
    );
    expect(nomDObjet(scene.objects[0], scene, alertes)).toBe("Photo 1 sur 2, 0.jpg");
    setLangue("en");
    const deux = new Map([[0, [{ code: "sombre" as const }, { code: "floue" as const }]]]);
    expect(nomDObjet(scene.objects[0], scene, deux)).toBe("Photo 1 of 2, 0.jpg, dark, not sharp");
  });

  it("says a folder out loud to nobody", () => {
    setLangue("fr");
    const spread = planche("solo", 1);
    spread.slots[0].src = "vacances/corse/IMG_0421.jpg";
    const scene = sceneOf(spread, g, mesure);
    expect(nomDObjet(scene.objects[0], scene)).toContain("IMG_0421.jpg");
    expect(nomDObjet(scene.objects[0], scene)).not.toContain("vacances");
  });

  it("names a caption after the photograph it belongs to", () => {
    setLangue("fr");
    const spread = planche("duo", 2);
    spread.slots[1].caption = "la plage";
    const scene = sceneOf(spread, g, mesure);
    const legende = scene.objects[scene.objects.length - 1];
    expect(nomDObjet(legende, scene)).toBe("Légende de la photo 2 : la plage");
  });

  it("has something to say about a chapter with no title", () => {
    setLangue("fr");
    const spread = planche("duo", 2);
    spread.caption = "";
    const scene = sceneOf(spread, g, mesure);
    const chapitre = scene.objects[scene.objects.length - 1];
    expect(nomDObjet(chapitre, scene)).toBe("Titre de chapitre, vide");
  });

  it("names a block of text by its first line, whichever page it is", () => {
    setLangue("fr");
    for (const template of ["garde", "texte", "colophon"]) {
      const spread = planche(template, 0);
      spread.text = "Un été & deux hivers\n\nCalvi";
      const scene = sceneOf(spread, g, mesure);
      expect(nomDObjet(scene.objects[0], scene)).toBe(
        "Bloc de texte : Un été & deux hivers",
      );
    }
  });

  // Une légende de photo vide ne porte aucun objet, là où une légende de
  // chapitre vide en porte un : la première n'aurait rien à dire, la seconde
  // est le seul chemin vers le champ qui la nommera.
  it("gives a photograph caption of no text no object at all", () => {
    const spread = planche("duo", 2);
    spread.slots[0].caption = "";
    const scene = sceneOf(spread, g, mesure);
    expect(scene.objects.filter((o) => o.role.role === "photo_caption")).toHaveLength(0);
  });

  it("counts only the photographs a spread actually shows", () => {
    setLangue("fr");
    // Un album réparé à la main porte quatre photos sous un gabarit qui n'en
    // déclare que deux : le moteur en pose deux, la scène aussi, et le nom
    // ne promet pas un total que la planche ne montre pas.
    const scene = sceneOf(planche("duo", 4), g, mesure);
    const photos = scene.objects.filter((o) => o.role.role === "photo");
    expect(photos).toHaveLength(2);
    expect(nomDObjet(photos[1], scene)).toBe("Photo 2 sur 2, 1.jpg");
  });

  it("names the one box an unknown template falls back to", () => {
    setLangue("fr");
    const scene = sceneOf(planche("gabarit-que-personne-ne-connait", 3), g, mesure);
    expect(scene.objects).toHaveLength(1);
    expect(nomDObjet(scene.objects[0], scene)).toBe("Photo 1 sur 1, 0.jpg");
  });

  it("has nothing special to say about a verso", () => {
    setLangue("fr");
    const spread = planche("full1_verso", 1);
    spread.slots[0].caption = "au dos";
    const scene = sceneOf(spread, g, mesure);
    expect(scene.objects.map((o) => o.role.role)).toEqual([
      "photo",
      "photo_caption",
    ]);
    expect(nomDObjet(scene.objects[1], scene)).toBe(
      "Légende de la photo 1 : au dos",
    );
  });
});

// L'ordre où l'application prononce une planche. Il ne se lit nulle part
// ailleurs : le DOM peint dans l'ordre du flux d'impression, et la couche
// d'accessibilité est le seul endroit où ces deux ordres peuvent diverger.
describe("the order a spread is read in", () => {
  it("reads the pictures, then their captions, then what belongs to the spread", () => {
    const spread = planche("quad", 4);
    spread.slots[1].caption = "la plage";
    spread.slots[3].caption = "le port";
    spread.caption = "Calvi";
    const scene = sceneOf(spread, g, mesure);
    expect(enOrdreDeLecture(scene).map(({ o }) => o.role.role)).toEqual([
      "photo",
      "photo",
      "photo",
      "photo",
      "photo_caption",
      "photo_caption",
      "chapter_caption",
    ]);
    // Et une légende se lit après la photo qu'elle nomme, pas après la
    // première venue : les rangs suivent les cases.
    const legendes = enOrdreDeLecture(scene)
      .map(({ o }) => o.role)
      .filter((r) => r.role === "photo_caption");
    expect(legendes.map((r) => (r as { cell: number }).cell)).toEqual([1, 3]);
  });

  it("reads the chapter title after the block of text", () => {
    const spread = planche("texte", 0);
    spread.text = "Première ligne.";
    spread.caption = "Un chapitre";
    const scene = sceneOf(spread, g, mesure);
    expect(enOrdreDeLecture(scene).map(({ o }) => o.role.role)).toEqual([
      "text",
      "chapter_caption",
    ]);
  });

  it("keeps the reading rank a strictly increasing count", () => {
    const spread = planche("quad", 4);
    spread.slots.forEach((s, i) => (s.caption = `légende ${i}`));
    spread.caption = "Calvi";
    const rangs = enOrdreDeLecture(sceneOf(spread, g, mesure)).map(
      ({ o }) => o.reading,
    );
    expect(rangs).toEqual([...rangs].sort((a, b) => a - b));
    expect(new Set(rangs).size).toBe(rangs.length);
  });
});

// A gesture in flight is the same scene with one framing not yet written
// down. Both renderers read it, so it lives with the scene rather than
// inside either of them.
describe("a crop still being made", () => {
  it("reframes one cell and leaves every other object alone", () => {
    const spread = planche("duo", 2);
    spread.slots[0].caption = "la plage";
    const scene = sceneOf(spread, g, mesure);
    const pendant = avecRecadrage(scene, 1, [0.2, 0.8], 2.5);
    expect(pendant.objects[1].role).toMatchObject({
      role: "photo",
      cell: 1,
      focal: [0.2, 0.8],
      zoom: 2.5,
    });
    // Same rectangles, same order, same everything else: a crop moves what
    // shows inside a cell, never the cell.
    expect(pendant.objects.map((o) => o.rect)).toEqual(
      scene.objects.map((o) => o.rect),
    );
    expect(pendant.objects[0].role).toEqual(scene.objects[0].role);
    expect(pendant.objects[2].role).toEqual(scene.objects[2].role);
  });

  it("leaves the scene it was given untouched", () => {
    const scene = sceneOf(planche("duo", 2), g, mesure);
    avecRecadrage(scene, 0, [0, 0], 4);
    expect(scene.objects[0].role).toMatchObject({ focal: [0.5, 0.42], zoom: 1 });
  });
});

// ---- le fond de page (F-s1) ---------------------------------------------

describe("le fond de chaque page sur la scène", () => {
  it("se lit comme le moteur : minuscules, ou rien quand il est illisible", () => {
    const p = planche("duo", 2);
    p.fond_gauche = "#1A1A1A";
    p.fond_droite = "noir";
    const scene = sceneOf(p, g, mesure);
    expect(scene.fondGauche).toBe("#1a1a1a");
    expect("fondDroite" in scene).toBe(false);
    const sans = sceneOf(planche("duo", 2), g, mesure);
    expect("fondGauche" in sans || "fondDroite" in sans).toBe(false);
  });

  it("s'arrête au pli : la page se lit à l'abscisse de son centre", () => {
    const p = planche("duo", 2);
    p.fond_gauche = "#000000";
    p.fond_droite = "#f3ead8";
    const scene = sceneOf(p, g, mesure);
    expect(fondA(scene, g.w / 2 - 0.01, g)).toBe("#000000");
    expect(fondA(scene, g.w / 2, g)).toBe("#f3ead8");
    expect(fondA(scene, 0, g)).toBe("#000000");
    expect(fondA(scene, g.w, g)).toBe("#f3ead8");
  });

  it("garde la scène d'avant sans fond, à l'identique", () => {
    const p = planche("duo", 2);
    p.objets = [bloc({ x: 20 }), bloc({ x: 250 })];
    const avant = JSON.stringify(sceneOf(p, g, mesure));
    expect(avant).not.toContain("fond");
  });

  it("change l'encre par défaut d'un bloc et d'un ornement, jamais celle qu'on a choisie", () => {
    const p = planche("duo", 2);
    p.fond_gauche = "#000000";
    p.objets = [
      bloc({ x: 20 }),
      bloc({ x: 250 }),
      bloc({ x: 20, couleur: "#202020" }),
      { x: 20, y: 100, w: 40, h: 4, type: "ornement", pack: "colophon", id: "filet-losange" } as Objet,
    ];
    const libres = sceneOf(p, g, mesure).objects.filter((o) => estCouleur(o));
    const encres = libres.map((o) => (o.role as { couleur: string }).couleur);
    // Le papier sur le noir, l'encre du livre sur la page sans fond, la
    // couleur choisie telle quelle, et l'ornement noir passe au papier.
    expect(encres).toEqual(["#fcf7f0", "#333029", "#202020", "#fcf7f0"]);
  });

  it("encreDePage rend l'encre donnée sans fond, la plus lisible avec", () => {
    const p = planche("duo", 2);
    p.fond_gauche = "#000000";
    p.fond_droite = "#f3ead8";
    const scene = sceneOf(p, g, mesure);
    expect(encreDePage(scene, 10, g, "#404040")).toBe("#fcf7f0");
    expect(encreDePage(scene, g.w - 10, g, "#404040")).toBe("#404040");
    expect(encreDePage(sceneOf(planche("duo", 2), g, mesure), 10, g, "#404040")).toBe("#404040");
  });
});

function estCouleur(o: SceneObject): boolean {
  return o.role.role === "free_text" || o.role.role === "ornement";
}

// ---- les objets libres, et l'angle qu'ils apportent ---------------------
//
// Ce que la fixture de parité épingle, c'est l'accord avec le moteur. Ce qui
// se teste ici est ce qu'elle ne peut pas montrer : qu'un clic atteint une
// boîte tournée, que la coupe se mesure sur des coins et pas sur un
// rectangle, et que le signe de la rotation est pris une fois pour toutes.

function bloc(o: Partial<Objet> = {}): Objet {
  return {
    x: 20,
    y: 20,
    w: 60,
    h: 20,
    type: "texte",
    texte: "un bloc",
    taille_pt: 11,
    ...o,
  } as Objet;
}

describe("free objects on the scene", () => {
  it("sit on top of everything a template produced", () => {
    const p = planche("duo", 2);
    p.caption = "Corse, 2013";
    p.objets = [bloc(), bloc({ x: 200 })];
    const scene = sceneOf(p, g, mesure);
    const roles = scene.objects.map((o) => o.role.role);
    expect(roles.slice(-2)).toEqual(["free_text", "free_text"]);
    expect(roles.indexOf("free_text")).toBeGreaterThan(
      roles.lastIndexOf("chapter_caption"),
    );
    // Leur index pointe dans `spread.objets`, comme `cell` pointe dans
    // `spread.slots` : c'est par là qu'une modification repart.
    const libres = scene.objects.filter((o) => o.role.role === "free_text");
    expect(libres.map((o) => (o.role as { index: number }).index)).toEqual([0, 1]);
    // Et la lecture continue au-delà du gabarit, sans trou ni doublon.
    expect(scene.objects.map((o) => o.reading)).toEqual(
      scene.objects.map((_, i) => i),
    );
  });

  it("prints the chapter's name once when a block carries it", () => {
    const p = planche("duo", 2);
    p.caption = "Corse, 2013";
    p.objets = [bloc({ chapitre: true } as Partial<Objet>)];
    const roles = sceneOf(p, g, mesure).objects.map((o) => o.role.role);
    expect(roles).not.toContain("chapter_caption");
    expect(roles).toContain("free_text");
  });

  it("carry the box the reader drew, flipped into the screen's frame", () => {
    const p = planche("duo", 2);
    p.objets = [bloc({ x: 20, y: 20, w: 60, h: 20 })];
    const objets = sceneOf(p, g, mesure).objects;
    const o = objets[objets.length - 1];
    // Le moteur pose l'origine en bas à gauche, l'écran en haut à gauche :
    // c'est la seule conversion que ce fichier fasse, et elle se lit ici.
    expect(o.rect).toEqual({ x: 20, y: g.h - 40, w: 60, h: 20 });
  });

  it("keep the engine's angle unflipped, and hand the flip to a renderer", () => {
    const p = planche("duo", 2);
    p.objets = [bloc({ angle: 30 })];
    const objets = sceneOf(p, g, mesure).objects;
    expect(objets[objets.length - 1].angle).toBe(30);
    // Le sens trigonométrique du moteur est le sens horaire d'un écran : la
    // négation est prise une fois, ici, et trois rendus la lisent.
    expect(angleEcran(30)).toBe(-30);
  });
});

describe("what sits under a point, once boxes can turn", () => {
  it("reaches a turned box where the upright one would miss", () => {
    // Une boîte plate et large, tournée d'un quart de tour : le point qui la
    // manquait droite tombe dedans tournée, et l'inverse.
    const o: SceneObject = {
      rect: { x: 100, y: 100, w: 80, h: 10 },
      angle: 0,
      reading: 0,
      role: { role: "photo", cell: 0, src: "a", focal: [0.5, 0.5], zoom: 1 },
    };
    const dehors = { x: 142, y: 130 };
    const dedans = { x: 175, y: 104 };
    expect(touche(o, dehors.x, dehors.y)).toBe(false);
    expect(touche(o, dedans.x, dedans.y)).toBe(true);

    const tourne = { ...o, angle: 90 };
    expect(touche(tourne, dehors.x, dehors.y)).toBe(true);
    expect(touche(tourne, dedans.x, dedans.y)).toBe(false);
  });

  it("still answers the topmost object, turned or not", () => {
    const p = planche("duo", 2);
    p.objets = [bloc({ x: 20, y: 20, w: 60, h: 20, angle: 20 })];
    const scene = sceneOf(p, g, mesure);
    const libre = scene.objects.length - 1;
    const c = {
      x: scene.objects[libre].rect.x + 30,
      y: scene.objects[libre].rect.y + 10,
    };
    // Le centre d'une boîte est dans la boîte quel que soit l'angle : c'est
    // le point fixe de la rotation.
    expect(hitTest(scene, c.x, c.y)).toBe(libre);
  });
});

describe("une case carnet sur la scène (C-s1)", () => {
  // Le dump porte trois carnets d'essai hors de tout sélecteur ; la parité
  // compare la scène entière, ici on lit ce qu'elle dit d'une case penchée.
  const carnet = "g_1x1q_1x1q_k4w5";

  it("pose l'angle du moteur, non retourné, et le bord blanc sur le rôle", () => {
    const photos = sceneOf(planche(carnet, 2), g, mesure).objects.filter(
      (o) => o.role.role === "photo",
    );
    expect(photos.map((o) => o.angle)).toEqual([4, -4]);
    for (const o of photos) {
      expect(o.role.role === "photo" && o.role.bordMm).toBe(5);
    }
  });

  it("garde le rectangle de la fenêtre, celui du dump : la case réelle", () => {
    const dump = (fixture as unknown as Dump).templates[carnet];
    const photos = sceneOf(planche(carnet, 2), g, mesure).objects;
    expect(photos[0].rect.w).toBe(dump.slots[0][2]);
    expect(photos[0].rect.h).toBe(dump.slots[0][3]);
  });

  it("n'ajoute ni angle ni bord à une case droite", () => {
    for (const o of sceneOf(planche("duo", 2), g, mesure).objects) {
      expect(o.angle).toBe(0);
      expect(o.role.role === "photo" && "bordMm" in o.role).toBe(false);
    }
  });

  it("accroche la légende sous l'enveloppe tournée, bord compris", () => {
    const spread = planche(carnet, 2);
    spread.slots[0].caption = "la plage";
    const scene = sceneOf(spread, g, mesure);
    const photo = scene.objects[0];
    const legende = scene.objects.find((o) => o.role.role === "photo_caption");
    if (legende?.role.role !== "photo_caption") throw new Error("pas de légende");
    const bas = Math.max(...corners(boiteExterne(photo.rect, 5), photo.angle).map((p) => p.y));
    expect(legende.role.at.y).toBeCloseTo(bas + PHOTO_CAPTION_DROP_MM, 9);
    // Plus bas que le bas de la fenêtre : sinon elle s'imprimerait dans le bord.
    expect(legende.role.at.y).toBeGreaterThan(photo.rect.y + photo.rect.h + 5);
  });

  it("mesure la coupe sur la boîte tournée avec son bord", () => {
    const photo = sceneOf(planche(carnet, 2), g, mesure).objects[0];
    const nue = distanceToTrim(photo.rect, photo.angle, g);
    const avecBord = distanceToTrim(boiteExterne(photo.rect, 5), photo.angle, g);
    expect(avecBord).toBeLessThan(nue);
    expect(avecBord).toBeGreaterThan(0);
  });
});

describe("la case sous un point, sur une case penchée (C-s2)", () => {
  // `caseAuPoint` est ce que le geste d'échange et le recadrage lisent
  // (SpreadView::caseSous). C-s1 l'avait préparée sans qu'aucune disposition
  // l'offre ; la famille de C-s2 l'offre, et le test regarde une case penchée
  // et encadrée, pas une fenêtre droite.
  const nom = "g_1x1l_1x1l_k5w6";

  it("trouve la case au centre, et sur son bord blanc", () => {
    const scene = sceneOf(planche(nom, 2), g, mesure);
    for (const cell of [0, 1]) {
      const o = scene.objects.find((x) => x.role.role === "photo" && x.role.cell === cell)!;
      const c = { x: o.rect.x + o.rect.w / 2, y: o.rect.y + o.rect.h / 2 };
      expect(caseAuPoint(scene, c.x, c.y)).toBe(cell);
      // Un point du bord blanc : au-delà de la fenêtre, avant la boîte
      // externe, dans le repère de la case (donc tourné avec elle).
      const th = (-o.angle * Math.PI) / 180;
      const dx = o.rect.w / 2 + 3;
      const p = {
        x: c.x + dx * Math.cos(th) + 0 * Math.sin(th),
        y: c.y - dx * Math.sin(th),
      };
      expect(caseAuPoint(scene, p.x, p.y), `bord de la case ${cell}`).toBe(cell);
    }
  });

  it("ne prend pas pour la case le coin de sa boîte droite, que la rotation a quitté", () => {
    const scene = sceneOf(planche(nom, 2), g, mesure);
    const o = scene.objects.find((x) => x.role.role === "photo" && x.role.cell === 0)!;
    const e = emprise(o.rect, o.angle, o.role.role === "photo" ? o.role.bordMm ?? 0 : 0);
    expect(caseAuPoint(scene, e.x + 0.2, e.y + 0.2)).toBeNull();
    expect(caseAuPoint(scene, e.x + e.w - 0.2, e.y + e.h - 0.2)).toBeNull();
  });

  it("rend la case du dessus quand deux cases se recouvrent un peu", () => {
    const d = structuredClone(fixture) as unknown as Dump;
    const t = d.templates[nom];
    const [x, y, w, h] = t.slots[0];
    // La seconde fenêtre mord sur la première : l'ordre est la profondeur.
    t.slots[1] = [x + w - 8, y, w, h];
    setGeometrie(d);
    try {
      const scene = sceneOf(planche(nom, 2), g, mesure);
      expect(caseAuPoint(scene, x + w - 4, y + h / 2)).toBe(1);
      expect(caseAuPoint(scene, x + 4, y + h / 2)).toBe(0);
    } finally {
      setGeometrie(fixture as unknown as Dump);
    }
  });
});

describe("le geste d'écran ramené dans le repère d'une case penchée", () => {
  it("est l'identité à l'angle zéro, au bit", () => {
    expect(versRepereCase(3.7, -2.1, 0)).toEqual({ dx: 3.7, dy: -2.1 });
  });

  it("revient à l'écran par la rotation de la case", () => {
    for (const angle of [4, -4, 15, 37, -90, 123]) {
      const { dx, dy } = versRepereCase(10, 4, angle);
      // Ce que le navigateur fait de la case : rotate(angleEcran(angle)).
      const th = (angleEcran(angle) * Math.PI) / 180;
      const ex = dx * Math.cos(th) - dy * Math.sin(th);
      const ey = dx * Math.sin(th) + dy * Math.cos(th);
      expect(ex).toBeCloseTo(10, 9);
      expect(ey).toBeCloseTo(4, 9);
      expect(Math.hypot(dx, dy)).toBeCloseTo(Math.hypot(10, 4), 9);
    }
  });

  it("à 90° (case couchée vers la gauche), un geste vers le bas pousse vers la droite de la case", () => {
    // angle moteur +90 = antihoraire : à l'écran la case tourne de -90° CSS.
    // Son axe x (droite de la case) pointe vers le haut de l'écran : un geste
    // vers le bas de l'écran est un geste vers la gauche dans la case.
    const { dx, dy } = versRepereCase(0, 10, 90);
    expect(dx).toBeCloseTo(-10, 9);
    expect(dy).toBeCloseTo(0, 9);
  });
});

describe("une fenêtre minuscule ne fait sortir aucun NaN", () => {
  it("de la scène, ni de la marge de glissement", () => {
    const d = structuredClone(fixture) as unknown as Dump;
    d.templates["g_1x1q_1x1q_k4w5"].slots = [
      [10, 10, 1, 1],
      [30, 10, 1, 1],
    ];
    d.templates["g_1x1q_1x1q_k4w5"].carnet = { angles: [4, -4], bords: [0.5, 0.5] };
    setGeometrie(d);
    try {
      const sc = sceneOf(planche("g_1x1q_1x1q_k4w5", 2), g, mesure);
      for (const o of sc.objects) {
        for (const v of [o.rect.x, o.rect.y, o.rect.w, o.rect.h, o.angle]) {
          expect(Number.isFinite(v)).toBe(true);
        }
      }
      for (const cellule of [
        { w: 1, h: 1 },
        { w: 0, h: 0 },
      ]) {
        const room = slidingRoom(cellule, 4000, 3000, 1);
        expect(Number.isFinite(room.x) && Number.isFinite(room.y)).toBe(true);
        const span = imageSpan(cellule, 4000, 3000, 1);
        expect(Number.isFinite(span.x) && Number.isFinite(span.y)).toBe(true);
      }
    } finally {
      setGeometrie(fixture as unknown as Dump);
    }
  });
});

describe("the distance to the guillotine, with an angle", () => {
  it("returns the upright numbers untouched at zero degrees", () => {
    // Les coins d'une boîte droite sont ceux du rectangle, au bit près :
    // sans ça, un objet droit mesurerait autre chose qu'avant l'angle.
    const r = { x: 11.2, y: 18.2, w: 87.3, h: 140.6 };
    const c = corners(r, 0);
    expect(c[0]).toEqual({ x: r.x, y: r.y });
    expect(c[2]).toEqual({ x: r.x + r.w, y: r.y + r.h });
    const avant = Math.min(
      r.x - g.bleed,
      r.y - g.bleed,
      g.w - g.bleed - (r.x + r.w),
      g.h - g.bleed - (r.y + r.h),
    );
    expect(distanceToTrim(r, 0, g)).toBe(avant);
  });

  it("sees a corner cross the cut that the upright box cleared", () => {
    const r = { x: 100, y: 4, w: 120, h: 8 };
    expect(distanceToTrim(r, 0, g)).toBeGreaterThan(0);
    expect(distanceToTrim(r, 30, g)).toBeLessThan(0);
  });

  it("stops a turned corner at the fold the upright box cleared", () => {
    const pli = g.w / 2;
    const r = { x: pli - 55, y: 100, w: 50, h: 40 };
    expect(traverseLePli(r, 0, g)).toBe(false);
    expect(traverseLePli(r, 45, g)).toBe(true);
  });
});

describe("a block that wraps to its box", () => {
  it("breaks at words and loses nothing", () => {
    const { lignes, tropLarge } = replier("un deux trois quatre", 30, 4, mesure);
    expect(lignes.length).toBeGreaterThan(1);
    for (const l of lignes) expect(mesure(l, 4)).toBeLessThanOrEqual(30);
    expect(lignes.join(" ")).toBe("un deux trois quatre");
    expect(tropLarge).toBe(false);
  });

  it("reports a word wider than the box instead of cutting it", () => {
    const { lignes, tropLarge } = replier("court anticonstitutionnel", 30, 4, mesure);
    expect(tropLarge).toBe(true);
    expect(lignes).toContain("anticonstitutionnel");
  });

  it("keeps a blank paragraph, because it is spacing", () => {
    const { lignes } = replier("un\n\ntrois", 100, 4, mesure);
    expect(lignes).toEqual(["un", "", "trois"]);
  });

  it("says so when the set text is taller than its box", () => {
    const p = planche("duo", 2);
    p.objets = [bloc({ h: 60, texte: "un\ndeux" }), bloc({ h: 4, texte: "un\ndeux\ntrois" })];
    const [tient, deborde] = sceneOf(p, g, mesure).objects.slice(-2);
    expect((tient.role as { overflow: boolean }).overflow).toBe(false);
    expect((deborde.role as { overflow: boolean }).overflow).toBe(true);
    // Et rien n'a été retiré pour autant : ce qui déborde s'imprime.
    expect((deborde.role as { lines: unknown[] }).lines).toHaveLength(3);
  });

  it("offsets a line by its alignment, once, for every renderer", () => {
    expect(decalage("gauche", 40, 6)).toBe(0);
    expect(decalage("centre", 40, 6)).toBe(17);
    expect(decalage("droite", 40, 6)).toBe(34);
  });
});

describe("the two guards a gesture applies", () => {
  const pli = () => g.w / 2;

  it("names the side an object is on by its centre", () => {
    expect(coteDe({ x: 10, y: 10, w: 40, h: 20 }, g)).toBe(-1);
    expect(coteDe({ x: g.w - 60, y: 10, w: 40, h: 20 }, g)).toBe(1);
  });

  it("holds an object back at the fold instead of refusing the gesture", () => {
    // Le pli est dur, mais on bute : le geste continue de suivre la main.
    const trop = { x: pli() - 10, y: 100, w: 50, h: 20 };
    const tenu = retenirAuPli(trop, 0, g, -1);
    expect(tenu.x + tenu.w).toBeCloseTo(pli(), 9);
    expect(tenu.y).toBe(trop.y);
    expect(tenu.w).toBe(trop.w);
    // De l'autre côté, la butée pousse dans l'autre sens.
    const tenuD = retenirAuPli(trop, 0, g, 1);
    expect(tenuD.x).toBeCloseTo(pli(), 9);
  });

  it("measures the fold on the corners, so a turned object is held too", () => {
    // Droite, elle dégage le pli de 5 mm ; tournée, un coin le franchit.
    const r = { x: pli() - 55, y: 100, w: 50, h: 40 };
    expect(retenirAuPli(r, 0, g, -1)).toBe(r);
    const tenu = retenirAuPli(r, 45, g, -1);
    expect(tenu.x).toBeLessThan(r.x);
    expect(traverseLePli(tenu, 45, g)).toBe(false);
  });

  it("lets a dragged object cross to the page its centre reaches", () => {
    // Retenu du côté de départ, un bloc né à gauche ne passait jamais à
    // droite : la main le pousse au-delà du pli, il saute sur l'autre page.
    // Centre 5 mm au-delà du pli, la boîte encore à cheval dessus.
    const passe = { x: pli() - 20, y: 100, w: 50, h: 20 };
    expect(coteDuGlisse(passe, g, false)).toBe(1);
    const tenu = retenirAuPli(passe, 0, g, coteDuGlisse(passe, g, false));
    expect(tenu.x).toBeCloseTo(pli(), 9);
    // Sur la page collée, la gauche ne reçoit rien : il reste à droite.
    const recule = { x: pli() - 45, y: 100, w: 50, h: 20 };
    expect(coteDuGlisse(recule, g, false)).toBe(-1);
    expect(coteDuGlisse(recule, g, true)).toBe(1);
  });

  it("leaves an object that already clears the fold exactly where it is", () => {
    const r = { x: 20, y: 20, w: 40, h: 20 };
    expect(retenirAuPli(r, 0, g, -1)).toBe(r);
    expect(retenirAuPli(r, 30, g, -1)).toBe(r);
  });

  it("warns about the safety margin without refusing anything", () => {
    // Bien à l'intérieur : rien à dire.
    const dedans = { x: 60, y: 60, w: 40, h: 20 };
    expect(horsMarge(dedans, 0, g)).toBe(false);
    // Collé à la coupe : la pastille s'allume, et c'est tout ce qui arrive.
    const dehors = { x: g.bleed, y: 60, w: 40, h: 20 };
    expect(horsMarge(dehors, 0, g)).toBe(true);
    // Et l'angle compte, ici comme partout : une boîte qui tient droite peut
    // franchir la zone sûre d'un coin une fois tournée.
    const juste = { x: 60, y: g.bleed + g.margin * 0.6, w: 80, h: 6 };
    expect(horsMarge(juste, 0, g)).toBe(false);
    expect(horsMarge(juste, 25, g)).toBe(true);
  });
});

// A-s2 : un bloc qui a sa face se replie dans sa face. La mesure reçoit la
// famille, et c'est la seule chose qui change : Vitest n'a pas de fonte, donc
// la mesure synthétique rend une chasse par famille pour que la coupure le
// prouve.
describe("a block set in its own face", () => {
  const police = {
    fichier: "objet-HelveticaNeue-Bold.ttf",
    postscript: "HelveticaNeue-Bold",
    nom: "Helvetica Neue Bold",
  };
  const bloc = (extra: Partial<Objet>): Objet =>
    ({
      x: 20,
      y: 20,
      w: 40,
      h: 30,
      type: "texte",
      texte: "Calvi Corse été",
      taille_pt: 12,
      ...extra,
    }) as Objet;

  it("hands its family to every measure of its lines, and only of its lines", () => {
    const familles: (string | undefined)[][] = [[], []];
    const espion = (s: string, tailleMm: number, famille?: string) => {
      familles[famille ? 1 : 0].push(famille);
      return mesure(s, tailleMm);
    };
    const spread: Spread = {
      ...planche("solo", 1),
      slots: [{ src: "0.jpg", focal: [0.5, 0.5], caption: "Une légende" }],
      objets: [bloc({ police }), bloc({})],
    };
    const scene = sceneOf(spread, g, espion);
    expect(familles[1].length).toBeGreaterThan(0);
    expect(new Set(familles[1])).toEqual(new Set(["booklibre-objet-HelveticaNeue-Bold"]));
    const libres = scene.objects.filter((o) => o.role.role === "free_text");
    expect(libres.map((o) => (o.role as { famille?: string }).famille)).toEqual([
      "booklibre-objet-HelveticaNeue-Bold",
      undefined,
    ]);
  });

  it("breaks its lines on its face's widths", () => {
    // La face du bloc est deux fois plus large : la même boîte coupe plus tôt.
    const large = (s: string, tailleMm: number, famille?: string) =>
      mesure(s, tailleMm) * (famille ? 2 : 1);
    const spread: Spread = { ...planche("solo", 0), objets: [bloc({ police }), bloc({})] };
    const [dans, sans] = sceneOf(spread, g, large).objects.map(
      (o) => (o.role as { lines: unknown[] }).lines.length,
    );
    expect(dans).toBeGreaterThan(sans);
  });

  it("carries the colour it prints in, the book's ink by default", () => {
    const orn: Objet = { x: 80, y: 20, w: 40, h: 4, type: "ornement", pack: "colophon", id: "f" };
    const spread: Spread = {
      ...planche("solo", 0),
      objets: [bloc({ couleur: "#b04a1f" }), bloc({}), orn, { ...orn, couleur: "#999999" }],
    };
    const couleurs = sceneOf(spread, g, mesure).objects.map(
      (o) => (o.role as { couleur?: string }).couleur,
    );
    expect(couleurs).toEqual(["#b04a1f", "#333029", "#000000", "#999999"]);
  });
});

// Le miroir de `scene.rs::un_sticker_est_un_objet_de_scene_qui_ne_porte_que_son_identite`
// (S-s1) : une boîte, un angle, un index, une identité — pack compris — et
// **aucune encre**, ni celle de l'objet ni celle que la page imposerait.
describe("un sticker dans la scène", () => {
  const sticker: Objet = {
    x: 20,
    y: 30,
    w: 40,
    h: 35,
    angle: 12.5,
    type: "sticker",
    pack: "test",
    id: "coeur",
    couleur: "#00ff00",
  };

  it("ne porte que son identité, jamais une couleur", () => {
    const p: Spread = { ...planche("duo", 2), objets: [sticker] };
    const objs = sceneOf(p, g, mesure).objects;
    const o = objs[objs.length - 1];
    expect(o.role).toEqual({ role: "sticker", index: 0, pack: "test", id: "coeur" });
    expect(o.angle).toBe(12.5);
    expect(o.rect).toEqual({ x: 20, y: g.h - (30 + 35), w: 40, h: 35 });
    expect(estLibre(o.role)).toBe(true);
  });

  it("ne change pas d'encre sur un fond noir : un sticker n'est pas repeint", () => {
    const p: Spread = { ...planche("duo", 2), fond_gauche: "#000000", objets: [{ ...sticker, couleur: undefined, x: 10 }] };
    const objs = sceneOf(p, g, mesure).objects;
    const o = objs[objs.length - 1];
    expect(o.role).toEqual({ role: "sticker", index: 0, pack: "test", id: "coeur" });
  });

  it("se nomme à voix haute, et dit un nom que le catalogue ne porte pas", () => {
    const p: Spread = { ...planche("duo", 2), objets: [sticker] };
    const scene = sceneOf(p, g, mesure);
    const o = scene.objects[scene.objects.length - 1];
    setLangue("fr");
    // Catalogue vide : le sticker est inconnu, et il se dit quand même.
    expect(nomDObjet(o, scene)).toBe("Sticker absent du pack");
    setStickers([
      {
        pack: "test",
        id: "coeur",
        titre_fr: "Cœur",
        titre_en: "Heart",
        licence: "CC0-1.0",
        auteur: "a",
        source: "s",
        dessin: { viewbox: [0, 0, 1, 1], chemins: [] },
      },
    ]);
    expect(nomDObjet(o, scene)).toBe("Sticker : Cœur");
    setLangue("en");
    expect(nomDObjet(o, scene)).toBe("Sticker: Heart");
    setLangue("fr");
    setStickers([]);
  });
});

// Le miroir de `scene.rs::la_mention_suit_la_legende_sans_se_repeter` et de
// `pas_de_place_pas_de_mention` (1.2-b) : mêmes cas, mêmes chaînes.
describe("la mention sous une photo", () => {
  const legendes = (s: Spread) =>
    sceneOf(s, g, mesure).objects.flatMap((o) =>
      o.role.role === "photo_caption" ? [[o.role.cell, o.role.text]] : [],
    );

  it("suit la légende tapée, sans se répéter", () => {
    const s = planche("duo", 2);
    s.slots[0].mention = "Calvi, 27 octobre 2013";
    s.slots[1].mention = "27 octobre 2013";
    s.slots[1].caption = "la plage";
    expect(legendes(s)).toEqual([
      [0, "Calvi, 27 octobre 2013"],
      [1, "la plage · 27 octobre 2013"],
    ]);
    s.slots[1].caption = "la plage · 27 octobre 2013";
    expect(legendes(s)[1][1]).toBe("la plage · 27 octobre 2013");
    s.slots[1].caption = "27 octobre 2013";
    expect(legendes(s)[1][1]).toBe("27 octobre 2013");
  });

  it("ne s'imprime pas sous une photo à fond perdu, la légende tapée reste", () => {
    const s = planche("full1", 1);
    s.slots[0].mention = "Calvi";
    expect(legendes(s)).toEqual([]);
    s.slots[0].caption = "la plage";
    expect(legendes(s)).toEqual([[0, "la plage"]]);
  });
});

// 1.1-d : sans faux-titre, la moitié gauche de la première planche est la
// page collée dans la couverture chez qui relie page par page. Une seule
// condition, celle du prévol : la première planche, et un profil en pages
// simples. Le dépôt et la pose la lisent tous les deux.
describe("la page collée dans la couverture", () => {
  const cp = { pages_simples: true };
  const lulu = { pages_simples: false };

  it("n'existe que sur la première planche, chez qui relie page par page", () => {
    expect(gaucheCollee(0, cp, 10, g)).toBe(true);
    expect(gaucheCollee(0, cp, g.w / 2 + 1, g)).toBe(false);
    expect(gaucheCollee(1, cp, 10, g)).toBe(false);
    expect(gaucheCollee(0, lulu, 10, g)).toBe(false);
    // Le profil encore inconnu ne refuse rien : ce serait un rejet sans raison.
    expect(gaucheCollee(0, null, 10, g)).toBe(false);
  });

  it("refuse un dépôt qu'on y lâche, jamais sur la page de droite", () => {
    expect(gaucheCollee(0, cp, g.w / 4, g)).toBe(true);
    expect(gaucheCollee(0, cp, (3 * g.w) / 4, g)).toBe(false);
  });

  it("envoie à droite la pose sans page, refuse la pose qui la vise", () => {
    // Le bouton de la barre ne vise aucune page : il pose à gauche, sauf
    // sur la page collée, où il pose à droite.
    expect(pageDePose(0, cp)).toBe(true);
    expect(pageDePose(2, cp)).toBe(false);
    expect(pageDePose(0, lulu)).toBe(false);
    // Le clic droit vise une page : la gauche collée refuse, la droite passe.
    expect(pageDePose(0, cp, false)).toBe(null);
    expect(pageDePose(0, cp, true)).toBe(true);
    expect(pageDePose(3, cp, false)).toBe(false);
  });
});

describe("la face des titres (T-s2)", () => {
  // Même règle que `scene.rs::la_legende_de_chapitre_se_mesure_dans_la_face_des_titres` :
  // une mesure double dans la face des titres, et seule l'encre de la légende
  // de chapitre en est changée.
  const large = (s: string, tailleMm: number, famille?: string) =>
    mesure(s, tailleMm) * (famille ? 2 : 1);
  const chapitre = (o: ReturnType<typeof sceneOf>) =>
    o.objects.find((x) => x.role.role === "chapter_caption")!;

  it("mesure la légende de chapitre dans la face des titres, et le dit au rendu", () => {
    const p = { ...planche("duo", 2), caption: "Corse, 2013" };
    const sans = sceneOf(p, g, large);
    const avec = sceneOf(p, g, large, "booklibre-objet-Titres");
    expect(chapitre(avec).rect.w).toBeCloseTo(2 * chapitre(sans).rect.w, 9);
    expect(chapitre(avec).role).toMatchObject({ famille: "booklibre-objet-Titres" });
    expect("famille" in chapitre(sans).role).toBe(false);
    expect(avec.objects.length).toBe(sans.objects.length);
  });

  it("sans face des titres, la scène est celle d'avant", () => {
    const p = { ...planche("duo", 2), caption: "Corse, 2013" };
    expect(sceneOf(p, g, large, undefined)).toEqual(sceneOf(p, g, large));
  });
});

// Déposer sur le bord blanc d'une case carnet inclinée. Le canvas le fait
// (`caseAuPoint` lit la boîte avec son bord) ; le DOM ne le faisait pas : le bord
// est un `box-shadow`, que le pointeur ne touche pas, donc le dépôt tombait sur
// la page et rien ne se passait. `depotSurLaPage` est la décision que les deux
// rendus partagent désormais, lue sur la scène.
describe("déposer sur une page : la décision des deux rendus", () => {
  const nom = "g_1x1l_1x1l_k5w6";
  const scene = () => sceneOf(planche(nom, 2), g, mesure);
  /** Un point du bord blanc de la case : hors de sa fenêtre, dans sa boîte externe. */
  const surLeBord = (cell: number) => {
    const o = scene().objects.find((x) => x.role.role === "photo" && x.role.cell === cell)!;
    const c = { x: o.rect.x + o.rect.w / 2, y: o.rect.y + o.rect.h / 2 };
    const th = (-o.angle * Math.PI) / 180;
    const dx = o.rect.w / 2 + 3;
    return { x: c.x + dx * Math.cos(th), y: c.y - dx * Math.sin(th), o };
  };
  const photo = JSON.stringify({ src: "nouvelle.jpg", focal: [0.3, 0.6] });

  it("échange avec la case dont on touche le bord blanc", () => {
    const { x, y } = surLeBord(1);
    expect(depotSurLaPage(scene(), x, y, { glisse: "0" })).toEqual({ type: "echanger", from: 0, cell: 1 });
  });

  it("place une photo de la réserve dans la case dont on touche le bord blanc", () => {
    const { x, y } = surLeBord(0);
    expect(depotSurLaPage(scene(), x, y, { reserve: photo })).toEqual({
      type: "placer",
      cell: 0,
      photo: { src: "nouvelle.jpg", focal: [0.3, 0.6] },
    });
  });

  it("donne au focal le défaut du dépôt quand la réserve n'en dit pas", () => {
    const { x, y } = surLeBord(0);
    const r = depotSurLaPage(scene(), x, y, { reserve: JSON.stringify({ src: "a.jpg" }) });
    expect(r).toEqual({ type: "placer", cell: 0, photo: { src: "a.jpg", focal: [0.5, 0.42] } });
  });

  it("ne fait rien sur le papier nu, ni pour une case sur elle-même, ni pour un dépôt qu'on ne comprend pas", () => {
    const { x, y } = surLeBord(1);
    expect(depotSurLaPage(scene(), -5, -5, { glisse: "0" })).toBeNull();
    expect(depotSurLaPage(scene(), x, y, { glisse: "1" })).toBeNull();
    expect(depotSurLaPage(scene(), x, y, { glisse: "x" })).toBeNull();
    expect(depotSurLaPage(scene(), x, y, { reserve: "pas du json" })).toBeNull();
    expect(depotSurLaPage(scene(), x, y, { reserve: JSON.stringify({ focal: [0, 0] }) })).toBeNull();
    expect(depotSurLaPage(scene(), x, y, {})).toBeNull();
  });
});

describe("une photo découpée et un aplat (pages créatives, P1)", () => {
  const spread = planche("solo", 1);
  spread.slots[0].cadre = [0.25, 0.25, 0.5, 0.5];
  spread.slots[0].habit = { angle: 0, bord_mm: 0, contour: "rond" };
  spread.objets = [{ type: "forme", x: 0, y: 0, w: g.w, h: g.h }];
  const scene = sceneOf(spread, g, mesure);
  const photo = scene.objects.find((o) => o.role.role === "photo")!;

  it("peint l'aplat avant la photo", () => {
    expect(scene.objects.map((o) => o.role.role).slice(0, 2)).toEqual(["forme", "photo"]);
  });

  it("laisse le coin coupé à ce qui est dessous", () => {
    const { x, y, w, h } = photo.rect;
    const sous = (px: number, py: number) => scene.objects[hitTest(scene, px, py)!].role.role;
    expect(sous(x + w / 2, y + h / 2)).toBe("photo");
    expect(sous(x + 1, y + 1)).toBe("forme");
  });

  it("sous le doigt : la photo, la forme dans le coin coupé, sinon rien", () => {
    const { x, y, w, h } = photo.rect;
    expect(sousLeDoigt(scene, x + w / 2, y + h / 2)).toEqual({ cell: 0 });
    expect(sousLeDoigt(scene, x + 1, y + 1)).toEqual({ objet: 0 });
    const seule = sceneOf({ ...spread, objets: [] }, g, mesure);
    expect(sousLeDoigt(seule, x + 1, y + 1)).toBeNull();
  });

  it("penche et borde sans sortir de la page ni changer de proportions", () => {
    const de = (habit?: Habit) => habilleesDe({ ...planche("solo", 1), slots: [avecHabit(planche("solo", 1).slots[0], habit)] }, g)[0];
    const droite = de();
    const penchee = de({ angle: 9, bord_mm: 4, contour: "arche" });
    expect(penchee).toMatchObject({ angle: 9, bordMm: 4, contour: "arche" });
    expect(penchee.rect.w / penchee.rect.h).toBeCloseTo(droite.rect.w / droite.rect.h, 6);
    const e = emprise(penchee.rect, 9, 4);
    const page = pageDe(droite.rect, g);
    expect(e.x).toBeGreaterThanOrEqual(page.x - 1e-6);
    expect(e.x + e.w).toBeLessThanOrEqual(page.x + page.w + 1e-6);
  });
});

describe("le pointillé d'une frise", () => {
  it("a le diamètre et le pas du PDF", () => {
    const source = readFileSync(
      fileURLToPath(new URL("../../booklibre-core/src/pdf.rs", import.meta.url)),
      "utf8",
    );
    const constante = (nom: string) =>
      Number(source.match(new RegExp(`pub const ${nom}: f64 = ([\\d.]+)`))?.[1]);
    expect(FIL.mm).toBe(constante("FIL_MM"));
    expect(FIL.pas).toBe(constante("FIL_PAS_MM"));
  });
});
