// The edit operations are the only code that rewrites an album; they must
// never produce a spread whose template cannot hold its photos, and they
// must leave the input untouched (the undo stack stores references).

import { describe, expect, it } from "vitest";
import { Album, Objet, Slot, Spread, spreadGeometry, templateCapacity } from "./album";
import fixture from "./geometrie.fixture.json";
import { Dump, setGeometrie } from "./geometrie";

// The catalogue lives in the engine's dump; unit tests run without the
// binary, so they load the committed fixture. The parity test (which does
// run the binary) asserts the fixture is the engine's current output.
setGeometrie(fixture as unknown as Dump);

/** Le texte d'un objet dont on sait que c'est un bloc. Les tests d'ici n'en
 *  posent pas d'autre ; la levée est là pour que la lecture soit sûre, pas
 *  pour couvrir un cas. */
const texteDe = (o: Objet): string => {
  if (o.type !== "texte") throw new Error(`objet « ${o.type} », attendu un bloc`);
  return o.texte;
};
import {
  addBlocker,
  addObjet,
  addOrnement,
  addPhoto,
  addSticker,
  changeTemplate,
  daterLegendes,
  dedaterLegendes,
  duplicateObjet,
  duplicateSpread,
  insertSpread,
  movePhoto,
  moveBlocker,
  moveSpread,
  photoEnPageUne,
  nudgeObjet,
  pasteObjet,
  placePhoto,
  removeObjet,
  removePhoto,
  removeSpread,
  hasGarde,
  renameAlbum,
  rescuePhoto,
  restoreSpread,
  setReglage,
  setSlotCaption,
  setSlotCrop,
  setCover,
  setFond,
  setFondDePage,
  setFondDeToutesLesPages,
  setGarde,
  setObjet,
  setObjetTexte,
  setSpreadText,
  swapPhotos,
  templateChoices,
  toggleLock,
  triEntries,
} from "./edits";
import { corners, recouvre } from "./scene";

function slot(n: number): Slot {
  return { src: `p${n}.jpg`, focal: [0.5, 0.5] };
}

function spread(template: string, count: number): Spread {
  return {
    template,
    slots: Array.from({ length: count }, (_, i) => slot(i)),
  };
}

function album(...spreads: Spread[]): Album {
  return {
    version: 1,
    title: "test",
    trim_mm: { w: 210, h: 210 },
    bleed_mm: 3,
    spreads,
  };
}

/** Every spread must exactly fill its template: holes never render. */
function assertSound(a: Album) {
  for (const s of a.spreads) {
    expect(s.slots.length).toBe(templateCapacity(s.template));
  }
}

describe("removePhoto", () => {
  it("walks an octo down to a six, dropping the tail photo too", () => {
    const a = album(spread("octo", 8));
    const b = removePhoto(a, 0, 2);
    expect(b.spreads[0].template).toBe("six");
    expect(b.spreads[0].slots.map((s) => s.src)).toEqual([
      "p0.jpg", "p1.jpg", "p3.jpg", "p4.jpg", "p5.jpg", "p6.jpg",
    ]);
    assertSound(b);
  });

  it("keeps the verso side when the family has one", () => {
    const b = removePhoto(album(spread("six_verso", 6), spread("quad", 4)), 1, 0);
    expect(b.spreads[1].template).toBe("trio");
    const c = removePhoto(album(spread("quad", 4)), 0, 0);
    expect(c.spreads[0].template).toBe("trio");
  });

  it("deletes an emptied spread", () => {
    const a = album(spread("solo", 1), spread("duo", 2));
    const b = removePhoto(a, 0, 0);
    expect(b.spreads).toHaveLength(1);
    expect(b.spreads[0].template).toBe("duo");
  });

  it("never mutates its input", () => {
    const a = album(spread("quad", 4));
    const before = JSON.stringify(a);
    removePhoto(a, 0, 1);
    expect(JSON.stringify(a)).toBe(before);
  });
});

describe("changeTemplate", () => {
  it("truncates when the target holds fewer photos", () => {
    const b = changeTemplate(album(spread("quad", 4)), 0, "duo");
    expect(b.spreads[0].slots).toHaveLength(2);
    assertSound(b);
  });

  it("refuses a template the photos cannot fill", () => {
    const a = album(spread("duo", 2));
    expect(changeTemplate(a, 0, "quad")).toBe(a);
  });

  it("only offers templates the count can fill", () => {
    for (const [t, cap] of templateChoices(spread("trio", 3))) {
      expect(t === "trio" || cap <= 3).toBe(true);
    }
  });
});

describe("swapPhotos", () => {
  it("swaps sources and focals together", () => {
    const a = album(spread("duo", 2));
    a.spreads[0].slots[1].focal = [0.1, 0.9];
    const b = swapPhotos(a, 0, 0, 1);
    expect(b.spreads[0].slots[0].src).toBe("p1.jpg");
    expect(b.spreads[0].slots[0].focal).toEqual([0.1, 0.9]);
    expect(b.spreads[0].slots[1].src).toBe("p0.jpg");
  });
});

describe("rescuePhoto", () => {
  const back = { src: "back.jpg", focal: [0.5, 0.42] as [number, number] };

  it("lands on the anchor spread when it can grow", () => {
    const a = album(spread("vide", 0), spread("trio", 3), spread("duo", 2));
    const r = rescuePhoto(a, back, 1);
    expect(r?.at).toBe(1);
    expect(r?.album.spreads[1].template).toBe("quad");
    expect(r?.album.spreads[1].slots[3].src).toBe("back.jpg");
    r && assertSound(r.album);
  });

  it("spills to a neighbour when the anchor is full", () => {
    const a = album(spread("vide", 0), spread("quad", 4), spread("duo", 2));
    const r = rescuePhoto(a, back, 1);
    expect(r?.at).toBe(2);
    expect(r?.album.spreads[2].template).toBe("trio");
    r && assertSound(r.album);
  });

  it("never lands on page one, even from there", () => {
    // Sauver une photo depuis le tri, le livre ouvert sur sa première
    // planche, la posait juste derrière la couverture.
    const a = album(spread("vide", 0), spread("duo", 2));
    const r = rescuePhoto(a, back, 0);
    expect(r?.at).toBe(1);
    expect(r?.album.spreads[0].slots).toHaveLength(0);
    // Une première planche qui porte déjà des photos (un album d'avant) ne
    // grandit pas non plus.
    const avant = album(spread("solo", 1), spread("quad", 4));
    expect(rescuePhoto(avant, back, 0)).toBeNull();
  });

  it("gives up when the whole neighbourhood is full", () => {
    const a = album(spread("quad", 4), spread("quad", 4), spread("quad", 4));
    expect(rescuePhoto(a, back, 1)).toBeNull();
  });
});

describe("photoEnPageUne", () => {
  it("dit quand une édition pose une photo de plus sur la page 1", () => {
    const a = album(spread("vide", 0), spread("duo", 2));
    expect(photoEnPageUne(a, a)).toBe(false);
    // Grandir la première planche, y déplacer une planche de photos, ou
    // supprimer la planche blanche : trois chemins vers la même page.
    expect(photoEnPageUne(a, addPhoto(a, 0, { src: "x.jpg", focal: [0.5, 0.5] }))).toBe(true);
    expect(photoEnPageUne(a, moveSpread(a, 1, 0))).toBe(true);
    expect(photoEnPageUne(a, removeSpread(a, 0))).toBe(true);
    // Ce qu'elle portait déjà ne compte pas : un album d'avant reste
    // modifiable ailleurs, et retirer une photo de sa page 1 passe.
    const avant = album(spread("duo", 2), spread("duo", 2));
    expect(photoEnPageUne(avant, removePhoto(avant, 0, 0))).toBe(false);
    expect(photoEnPageUne(avant, addPhoto(avant, 1, { src: "x.jpg", focal: [0.5, 0.5] }))).toBe(false);
  });
});

describe("triEntries", () => {
  it("lists discards not shown, plus hand-removed photos", () => {
    const a = album(spread("duo", 2)); // shows p0, p1
    const curation = [
      { src: "gone.jpg", reason: "doublon", kept: "p0.jpg", focal: [0.5, 0.42] as [number, number] },
      { src: "p1.jpg", reason: "hors_budget", focal: [0.5, 0.42] as [number, number] },
    ];
    // p9 was shown at build time (thumb indexed) but is in no spread now
    const thumbs = ["p0.jpg", "p1.jpg", "gone.jpg", "p9.jpg"];
    const entries = triEntries(a, curation, thumbs);
    expect(entries.map((e) => [e.src, e.reason])).toEqual([
      ["gone.jpg", "doublon"],
      ["p9.jpg", "retiree"],
    ]);
  });
});

describe("movePhoto", () => {
  it("moves onto a growable neighbour, both templates follow", () => {
    const a = album(spread("quad", 4), spread("trio", 3));
    const b = movePhoto(a, 0, 0, 1);
    expect(b.spreads[0].template).toBe("trio");
    expect(b.spreads[1].template).toBe("quad");
    expect(b.spreads[1].slots[3].src).toBe("p0.jpg");
    assertSound(b);
  });

  it("refuses when the target has no larger exact template", () => {
    const a = album(spread("duo", 2), spread("quad", 4));
    expect(moveBlocker(a, 0, 0, 1)).toBe("target_full");
    expect(movePhoto(a, 0, 0, 1)).toBe(a);
  });

  it("refuses when the source would sacrifice a bystander", () => {
    // a six losing one photo falls to quad: two photos gone for one move
    const a = album(spread("six", 6), spread("duo", 2));
    expect(moveBlocker(a, 0, 0, 1)).toBe("source_breaks");
    expect(movePhoto(a, 0, 0, 1)).toBe(a);
  });

  it("deletes the source spread when the move empties it", () => {
    const a = album(spread("solo", 1), spread("duo", 2));
    const b = movePhoto(a, 0, 0, 1);
    expect(b.spreads).toHaveLength(1);
    expect(b.spreads[0].template).toBe("trio");
    assertSound(b);
  });
});

describe("addPhoto", () => {
  const neuve = { src: "neuve.jpg", focal: [0.3, 0.2] as [number, number] };

  it("grows a solo into a duo, the photo appended with its focal", () => {
    const a = album(spread("solo", 1), spread("duo", 2));
    const b = addPhoto(a, 0, neuve);
    expect(b.spreads[0].template).toBe("duo");
    expect(b.spreads[0].slots[1]).toEqual(neuve);
    expect(b.spreads[0].edited).toBe(true);
    expect(b.spreads[1]).toBe(a.spreads[1]);
    expect(a.spreads[0].slots).toHaveLength(1);
    assertSound(b);
  });

  it("refuses a full spread and says so", () => {
    const a = album(spread("quad", 4));
    expect(addBlocker(a, 0, "neuve.jpg")).toBe("target_full");
    expect(addPhoto(a, 0, neuve)).toBe(a);
  });

  it("refuses a photo already on the spread", () => {
    const a = album(spread("solo", 1));
    expect(addBlocker(a, 0, "p0.jpg")).toBe("duplicate");
    expect(addPhoto(a, 0, slot(0))).toBe(a);
  });

  it("refuses a page of text, and a spread that is not there", () => {
    const a = album({ ...spread("solo", 1), text: "un mot" });
    expect(addBlocker(a, 0, "neuve.jpg")).toBe("target_text");
    expect(addBlocker(a, 3, "neuve.jpg")).toBe("no_target");
    expect(addPhoto(a, 3, neuve)).toBe(a);
  });
});

describe("the hand-edit badge", () => {
  it("stamps every editing operation, and only them", () => {
    const a = album(spread("quad", 4), spread("duo", 2));
    expect(removePhoto(a, 0, 0).spreads[0].edited).toBe(true);
    expect(changeTemplate(a, 0, "trio").spreads[0].edited).toBe(true);
    expect(swapPhotos(a, 0, 0, 1).spreads[0].edited).toBe(true);
    const moved = movePhoto(a, 0, 0, 1);
    expect(moved.spreads[0].edited).toBe(true);
    expect(moved.spreads[1].edited).toBe(true);
    // locking pins without pretending the spread was edited
    const locked = toggleLock(a, 0);
    expect(locked.spreads[0].locked).toBe(true);
    expect(locked.spreads[0].edited).toBeUndefined();
    expect(toggleLock(locked, 0).spreads[0].locked).toBe(false);
  });
});

describe("setSlotCrop", () => {
  it("clamps focal to [0,1] and zoom to its bounds", () => {
    const a = album(spread("duo", 2));
    const b = setSlotCrop(a, 0, 0, [-0.2, 1.4], 9);
    expect(b.spreads[0].slots[0].focal).toEqual([0, 1]);
    expect(b.spreads[0].slots[0].zoom).toBe(4);
    expect(b.spreads[0].edited).toBe(true);
    // below-fill zoom clamps back to 1, which is the current value: no-op
    expect(setSlotCrop(a, 0, 0, [0.5, 0.5], 0.3)).toBe(a);
  });

  it("is a no-op when nothing changes", () => {
    const a = album(spread("duo", 2));
    expect(setSlotCrop(a, 0, 0, [0.5, 0.5], 1)).toBe(a);
  });
});

describe("captions and text", () => {
  it("sets and clears a photo caption", () => {
    const a = album(spread("duo", 2));
    const b = setSlotCaption(a, 0, 1, "  la plage  ");
    expect(b.spreads[0].slots[1].caption).toBe("la plage");
    expect(b.spreads[0].edited).toBe(true);
    const c = setSlotCaption(b, 0, 1, "   ");
    expect(c.spreads[0].slots[1].caption).toBeUndefined();
  });

  it("writes the free text of a texte spread", () => {
    const a = album(spread("duo", 2));
    const b = insertSpread(a, 0, "texte");
    expect(b.spreads[1].template).toBe("texte");
    expect(b.spreads[1].slots).toHaveLength(0);
    const c = setSpreadText(b, 1, "Un été.\nDeux lignes.");
    expect(c.spreads[1].text).toBe("Un été.\nDeux lignes.");
    assertSound(c);
  });
});

describe("spread manipulation", () => {
  it("moves a spread and stamps it edited", () => {
    const a = album(spread("solo", 1), spread("duo", 2), spread("trio", 3));
    const b = moveSpread(a, 0, 2);
    expect(b.spreads.map((s) => s.template)).toEqual(["duo", "trio", "solo"]);
    expect(b.spreads[2].edited).toBe(true);
  });

  it("duplicates right after itself, without the lock", () => {
    const a = album(spread("duo", 2));
    a.spreads[0].locked = true;
    const b = duplicateSpread(a, 0);
    expect(b.spreads).toHaveLength(2);
    expect(b.spreads[1].template).toBe("duo");
    expect(b.spreads[1].locked).toBe(false);
    expect(b.spreads[1].edited).toBe(true);
  });

  it("a duplicate stays in the same chapter", () => {
    const a = album(spread("duo", 2));
    a.spreads[0].caption = "Tokyo";
    const b = duplicateSpread(a, 0);
    expect(b.spreads.map((s) => s.caption)).toEqual(["Tokyo", undefined]);
  });

  it("inserts a breathing page and removes it again", () => {
    const a = album(spread("duo", 2));
    const b = insertSpread(a, 0, "vide");
    expect(b.spreads[1].template).toBe("vide");
    expect(removeSpread(b, 1).spreads).toHaveLength(1);
  });

  it("inserts before a spread with at - 1, the first one included", () => {
    const a = album(spread("solo", 1), spread("duo", 2));
    expect(insertSpread(a, 1 - 1, "vide").spreads.map((s) => s.template)).toEqual([
      "solo",
      "vide",
      "duo",
    ]);
    expect(insertSpread(a, 0 - 1, "vide").spreads.map((s) => s.template)).toEqual([
      "vide",
      "solo",
      "duo",
    ]);
  });
});

describe("placePhoto", () => {
  it("replaces the case's photo, keeping the drawer photo's focal", () => {
    const a = album(spread("duo", 2));
    const b = placePhoto(a, 0, 1, { src: "new.jpg", focal: [0.3, 0.6] });
    expect(b.spreads[0].slots[1].src).toBe("new.jpg");
    expect(b.spreads[0].slots[1].focal).toEqual([0.3, 0.6]);
    expect(b.spreads[0].edited).toBe(true);
    assertSound(b);
  });

  it("refuses a photo already on the spread", () => {
    const a = album(spread("duo", 2));
    expect(placePhoto(a, 0, 1, { src: "p0.jpg", focal: [0.5, 0.5] })).toBe(a);
  });
});

describe("restoreSpread", () => {
  it("gives back the composer's spread, badge and lock dropped", () => {
    const origin = spread("duo", 2);
    const abimee: Spread = {
      ...spread("solo", 1),
      edited: true,
      locked: true,
      caption: "ma légende",
    };
    const a = album(abimee);
    const b = restoreSpread(a, 0, origin);
    expect(b.spreads[0].template).toBe("duo");
    expect(b.spreads[0].slots).toHaveLength(2);
    expect(b.spreads[0].edited).toBe(false);
    expect(b.spreads[0].locked).toBe(false);
    expect(b.spreads[0].caption).toBeUndefined();
    // The undo stack holds references: the input never moves.
    expect(a.spreads[0].template).toBe("solo");
    assertSound(b);
  });

  it("leaves an album alone when the index is past the end", () => {
    const a = album(spread("duo", 2));
    expect(restoreSpread(a, 4, spread("solo", 1))).toBe(a);
  });
});

describe("moveBlocker", () => {
  it("refuses a page of text: a photo landing there would swallow it", () => {
    const a = album(spread("duo", 2), spread("solo", 1));
    const avec = {
      ...a,
      spreads: [
        ...a.spreads,
        { template: "texte", slots: [], text: "Le premier soir" },
      ],
    };
    expect(moveBlocker(avec, 0, 0, 2)).toBe("target_text");
    // The breathing page has nothing to lose: dropping a photo on it is what
    // it is for, and it becomes a solo.
    const vide = {
      ...a,
      spreads: [...a.spreads, { template: "vide", slots: [] }],
    };
    expect(moveBlocker(vide, 0, 0, 2)).toBeNull();
    expect(movePhoto(vide, 0, 0, 2).spreads[2].template).toBe("solo");
  });
});

describe("setGarde", () => {
  const garde: Spread = {
    template: "garde",
    slots: [],
    text: "Corse 2013\n\nDu 21 au 29 octobre 2013\nCalvi",
  };

  it("opens the book and nowhere else", () => {
    const a = album(spread("duo", 2), spread("trio", 3));
    const b = setGarde(a, garde);
    expect(b.spreads[0].template).toBe("garde");
    expect(b.spreads).toHaveLength(3);
    expect(hasGarde(b)).toBe(true);
    // Twice over is still once: the page is put back, not stacked.
    expect(setGarde(b, garde).spreads).toHaveLength(3);
  });

  it("takes it away without touching anything else", () => {
    const a = setGarde(album(spread("duo", 2)), garde);
    const b = setGarde(a, null);
    expect(hasGarde(b)).toBe(false);
    expect(b.spreads).toHaveLength(1);
    // An album that never had one is returned as it stands.
    expect(setGarde(b, null)).toBe(b);
  });

  it("follows a rename, on the title line and nowhere else", () => {
    const a = setGarde(album(spread("duo", 2)), garde);
    const b = renameAlbum(a, "Corse, novembre 2013");
    expect(b.spreads[0].text).toBe(
      "Corse, novembre 2013\n\nDu 21 au 29 octobre 2013\nCalvi",
    );
    // And the album it was renamed from is untouched: the undo stack holds it.
    expect(a.spreads[0].text).toBe(garde.text);
  });

  it("prints the cover's title when the cover has one of its own", () => {
    const a = setGarde(album(spread("duo", 2)), garde);
    const b = setCover(a, { title: "Un été", subtitle: "octobre 2013" });
    expect(b.spreads[0].text).toBe(
      "Un été\n\nDu 21 au 29 octobre 2013\nCalvi",
    );
    // Renaming the album no longer moves that line: the book is called what
    // its cover says, and the cover was given a name of its own.
    expect(renameAlbum(b, "Corse 2013").spreads[0].text).toBe(b.spreads[0].text);
    // A cover left blank hands the page back to the album's name.
    expect(setCover(b, { title: "  " }).spreads[0].text).toBe(
      "test\n\nDu 21 au 29 octobre 2013\nCalvi",
    );
  });
});

describe("renameAlbum", () => {
  it("drags along a cover that never had a title of its own", () => {
    const a = { ...album(spread("duo", 2)), cover: { title: "test" } };
    const b = renameAlbum(a, "  Corse 2013 ");
    expect(b.title).toBe("Corse 2013");
    expect(b.cover?.title).toBe("Corse 2013");
  });

  it("leaves a cover its own title", () => {
    const a = {
      ...album(spread("duo", 2)),
      cover: { title: "Un été", subtitle: "juillet" },
    };
    const b = renameAlbum(a, "Corse 2013");
    expect(b.title).toBe("Corse 2013");
    expect(b.cover?.title).toBe("Un été");
  });

  it("refuses an empty name rather than leaving the book nameless", () => {
    const a = album(spread("duo", 2));
    expect(renameAlbum(a, "   ")).toBe(a);
    expect(renameAlbum(a, "test")).toBe(a);
  });
});

describe("setReglage", () => {
  it("stores by source and clamps to the bounds", () => {
    const a = album(spread("duo", 2));
    const b = setReglage(a, "p0.jpg", { expo: 3, contraste: -2, nb: true });
    expect(b.reglages).toEqual({
      "p0.jpg": { expo: 1, contraste: -1, nb: true },
    });
    // Pure: the input album is what the undo stack keeps.
    expect(a.reglages).toBeUndefined();
  });

  it("never marks a spread edited: adjusting a photo is not editing a spread", () => {
    const a = album(spread("duo", 2));
    const b = setReglage(a, "p0.jpg", { expo: 0.5, contraste: 0, nb: false });
    expect(b.spreads[0].edited).toBeUndefined();
    expect(b.spreads).toBe(a.spreads);
  });

  it("drops the identity entry, and the empty table with it", () => {
    const a = album(spread("duo", 2));
    const regle = setReglage(a, "p0.jpg", { expo: 0.5, contraste: 0, nb: false });
    const rendu = setReglage(regle, "p0.jpg", { expo: 0, contraste: 0, nb: false });
    expect(rendu.reglages).toBeUndefined();
    // Setting the identity on an untouched photo is a no-op, not a step.
    expect(setReglage(a, "p0.jpg", { expo: 0, contraste: 0, nb: false })).toBe(a);
  });

  it("an unchanged value is a no-op, so no empty undo step", () => {
    const a = setReglage(album(spread("duo", 2)), "p0.jpg", {
      expo: 0.5,
      contraste: 0,
      nb: false,
    });
    expect(setReglage(a, "p0.jpg", { expo: 0.5, contraste: 0, nb: false })).toBe(a);
  });

  it("leaves the other photos' entries alone", () => {
    let a = album(spread("duo", 2));
    a = setReglage(a, "p0.jpg", { expo: 0.5, contraste: 0, nb: false });
    a = setReglage(a, "p1.jpg", { expo: 0, contraste: 0, nb: true });
    a = setReglage(a, "p0.jpg", { expo: 0, contraste: 0, nb: false });
    expect(a.reglages).toEqual({ "p1.jpg": { expo: 0, contraste: 0, nb: true } });
  });
});

// ---- les objets libres ---------------------------------------------------

/** La boîte de contenu d'une page de gauche, en repère moteur. */
const PAGE = { x: 14, y: 14, w: 185, h: 188 };

describe("addObjet", () => {
  it("pose un bloc dans la page, jamais à cheval sur le pli", () => {
    const a = album(spread("duo", 2));
    const b = addObjet(a, 0, PAGE);
    const o = b.spreads[0].objets![0];
    expect(o.type).toBe("texte");
    expect(texteDe(o)).toBe("");
    // Il naît au corps du titre de couverture : à 12 pt, dessiné à sa taille
    // d'impression, il se lisait à peine à l'écran.
    expect(o.type === "texte" && o.taille_pt).toBe(26);
    // Il tient tout entier dans la boîte de contenu, donc du bon côté du pli
    // et à l'intérieur de la marge, par construction.
    expect(o.x).toBeGreaterThanOrEqual(PAGE.x);
    expect(o.x + o.w).toBeLessThanOrEqual(PAGE.x + PAGE.w);
    expect(o.y).toBeGreaterThanOrEqual(PAGE.y);
    expect(o.y + o.h).toBeLessThanOrEqual(PAGE.y + PAGE.h);
    // Et la planche est estampillée : une pose à la main survit à une
    // recomposition, comme n'importe quelle retouche.
    expect(b.spreads[0].edited).toBe(true);
  });

  it("décale chaque bloc suivant, sans jamais le pousser dehors", () => {
    let a: Album = album(spread("duo", 2));
    for (let i = 0; i < 12; i += 1) a = addObjet(a, 0, PAGE);
    const objets = a.spreads[0].objets!;
    expect(objets).toHaveLength(12);
    expect(objets[1].x).toBeGreaterThan(objets[0].x);
    expect(objets[1].y).toBeLessThan(objets[0].y);
    for (const o of objets) {
      expect(o.x + o.w).toBeLessThanOrEqual(PAGE.x + PAGE.w + 1e-9);
      expect(o.y).toBeGreaterThanOrEqual(PAGE.y - 1e-9);
    }
  });

  it("laisse l'album d'entrée intact, comme toute mutation", () => {
    const a = album(spread("duo", 2));
    const b = addObjet(a, 0, PAGE);
    expect(a.spreads[0].objets).toBeUndefined();
    expect(b.spreads[0].objets).toHaveLength(1);
  });
});

describe("setObjet", () => {
  it("écrit la boîte et l'angle qu'un geste vient de rendre", () => {
    const a = addObjet(album(spread("duo", 2)), 0, PAGE);
    const avant = a.spreads[0].objets![0];
    const b = setObjet(a, 0, 0, { ...avant, x: 40, y: 50, angle: 17.5 });
    const apres = b.spreads[0].objets![0];
    expect([apres.x, apres.y, apres.angle]).toEqual([40, 50, 17.5]);
    // L'entrée n'a pas bougé : la pile d'annulation garde des références.
    expect(a.spreads[0].objets![0].angle).toBeUndefined();
  });

  it("ne fabrique rien pour un index qui n'existe pas", () => {
    const a = addObjet(album(spread("duo", 2)), 0, PAGE);
    const o = a.spreads[0].objets![0];
    expect(setObjet(a, 0, 4, o)).toBe(a);
    expect(setObjet(a, 9, 0, o)).toBe(a);
  });
});

describe("setObjetTexte", () => {
  it("écrit le texte, et rend le même album quand rien ne change", () => {
    const a = addObjet(album(spread("duo", 2)), 0, PAGE);
    const b = setObjetTexte(a, 0, 0, "une phrase");
    expect(texteDe(b.spreads[0].objets![0])).toBe("une phrase");
    expect(setObjetTexte(b, 0, 0, "une phrase")).toBe(b);
  });

  it("garde un bloc vidé de son texte", () => {
    // Vider n'est pas supprimer : quelqu'un qui vient d'effacer sa phrase
    // s'attend à retrouver sa boîte, pas à la voir disparaître sous sa main.
    const a = setObjetTexte(addObjet(album(spread("duo", 2)), 0, PAGE), 0, 0, "x");
    const b = setObjetTexte(a, 0, 0, "");
    expect(b.spreads[0].objets).toHaveLength(1);
    expect(texteDe(b.spreads[0].objets![0])).toBe("");
  });
});

describe("removeObjet", () => {
  it("fait remonter d'un rang ce qui suivait, donc d'une profondeur", () => {
    let a: Album = album(spread("duo", 2));
    a = addObjet(a, 0, PAGE);
    a = addObjet(a, 0, PAGE);
    a = addObjet(a, 0, PAGE);
    a = setObjetTexte(a, 0, 0, "un");
    a = setObjetTexte(a, 0, 1, "deux");
    a = setObjetTexte(a, 0, 2, "trois");
    const b = removeObjet(a, 0, 1);
    expect(b.spreads[0].objets!.map(texteDe)).toEqual(["un", "trois"]);
  });

  it("retire le champ quand le dernier objet s'en va", () => {
    // Absent, pas vide : un album sans objet libre doit rester identique à
    // l'octet à celui d'avant que les objets libres existent.
    const a = addObjet(album(spread("duo", 2)), 0, PAGE);
    expect(removeObjet(a, 0, 0).spreads[0].objets).toBeUndefined();
  });
});

// ---- la naissance, et ce qu'elle évite ------------------------------------

describe("la naissance devant des photos", () => {
  it("ne bouge pas d'un millimètre quand la planche n'en donne aucune", () => {
    // C'est la preuve que rien n'a changé pour l'appelant qui n'a pas de
    // rectangle sous la main : la liste absente et la liste vide rendent la
    // position d'avant, exactement.
    const a = album(spread("duo", 2));
    const sans = addObjet(a, 0, PAGE).spreads[0].objets![0];
    const vide = addObjet(a, 0, PAGE, []).spreads[0].objets![0];
    expect([vide.x, vide.y]).toEqual([sans.x, sans.y]);
  });

  it("glisse à la position libre la plus proche quand une photo est au centre", () => {
    const a = album(spread("duo", 2));
    const sans = addObjet(a, 0, PAGE).spreads[0].objets![0];
    const photo = { x: 40, y: 90, w: 120, h: 40 };
    expect(recouvre(sans, 0, photo, 0)).toBe(true);
    const pose = addObjet(a, 0, PAGE, [photo]).spreads[0].objets![0];
    expect(recouvre(pose, 0, photo, 0)).toBe(false);
    // Elle reste dans la boîte de page : glisser hors marge pour éviter une
    // photo échangerait un défaut contre un autre.
    expect(pose.x).toBeGreaterThanOrEqual(PAGE.x - 1e-9);
    expect(pose.x + pose.w).toBeLessThanOrEqual(PAGE.x + PAGE.w + 1e-9);
    expect(pose.y).toBeGreaterThanOrEqual(PAGE.y - 1e-9);
    expect(pose.y + pose.h).toBeLessThanOrEqual(PAGE.y + PAGE.h + 1e-9);
    // La plus proche, et pas la première venue : la photo fait 40 mm de haut,
    // donc le bloc se pose juste au-dessus ou juste au-dessous d'elle.
    const ecart = Math.min(
      Math.abs(pose.y + pose.h - photo.y),
      Math.abs(pose.y - (photo.y + photo.h)),
    );
    expect(ecart).toBeLessThan(PAGE.h / 24);
  });

  it("garde la position d'aujourd'hui quand aucune n'est libre", () => {
    // Refuser serait un cul-de-sac : on pose quand même, au même endroit
    // qu'avant, et c'est la ligne de statut qui le dit.
    const a = album(spread("duo", 2));
    const sans = addObjet(a, 0, PAGE).spreads[0].objets![0];
    const pose = addObjet(a, 0, PAGE, [PAGE]).spreads[0].objets![0];
    expect([pose.x, pose.y]).toEqual([sans.x, sans.y]);
  });
});

describe("addOrnement", () => {
  const ID = { pack: "colophon", id: "fleuron-01" };

  it("naît au tiers de la page et garde le rapport de son dessin", () => {
    const a = addOrnement(album(spread("duo", 2)), 0, PAGE, ID.pack, ID.id, 12 / 17);
    const o = a.spreads[0].objets![0];
    expect(o.type).toBe("ornement");
    if (o.type !== "ornement") throw new Error("attendu un ornement");
    expect([o.pack, o.id]).toEqual([ID.pack, ID.id]);
    expect(o.w).toBeCloseTo(PAGE.w / 3, 9);
    expect(o.w / o.h).toBeCloseTo(12 / 17, 4);
    expect(a.spreads[0].edited).toBe(true);
  });

  it("laisse la hauteur commander quand le tiers ne tiendrait pas", () => {
    // Un dessin très haut : au tiers de la largeur il déborderait la page,
    // donc c'est la hauteur qui donne la mesure et la largeur qui suit. La
    // boîte garde son rapport dans les deux cas — « la boîte est l'encre »
    // n'a pas d'exception, pas même à la première image.
    const a = addOrnement(album(spread("duo", 2)), 0, PAGE, "p", "haut", 1 / 20);
    const o = a.spreads[0].objets![0];
    expect(o.h).toBeCloseTo(PAGE.h, 9);
    expect(o.w / o.h).toBeCloseTo(1 / 20, 4);
  });

  it("évite les photos comme un bloc, et cascade comme lui", () => {
    let a: Album = album(spread("duo", 2));
    a = addOrnement(a, 0, PAGE, "p", "un", 2);
    a = addOrnement(a, 0, PAGE, "p", "deux", 2);
    const [un, deux] = a.spreads[0].objets!;
    expect(deux.x).toBeGreaterThan(un.x);
    const photo = { x: PAGE.x, y: 80, w: PAGE.w, h: 60 };
    const seul = addOrnement(album(spread("duo", 2)), 0, PAGE, "p", "un", 2, [
      photo,
    ]).spreads[0].objets![0];
    expect(recouvre(seul, 0, photo, 0)).toBe(false);
  });
});

describe("addSticker", () => {
  it("naît comme un ornement, au tiers de la page, avec pack et identifiant", () => {
    const a = addSticker(album(spread("duo", 2)), 0, PAGE, "vacances", "palmier", 100 / 88);
    const o = a.spreads[0].objets![0];
    if (o.type !== "sticker") throw new Error("attendu un sticker");
    expect([o.pack, o.id]).toEqual(["vacances", "palmier"]);
    expect(o.w).toBeCloseTo(PAGE.w / 3, 9);
    expect(o.w / o.h).toBeCloseTo(100 / 88, 4);
    expect(o.couleur).toBeUndefined();
    expect(a.spreads[0].edited).toBe(true);
  });

  it("évite les photos", () => {
    const photo = { x: PAGE.x, y: 80, w: PAGE.w, h: 60 };
    const o = addSticker(album(spread("duo", 2)), 0, PAGE, "p", "i", 1, [photo]).spreads[0]
      .objets![0];
    expect(recouvre(o, 0, photo, 0)).toBe(false);
  });
});

describe("dix stickers sur une planche, du début à la fin, sans cul-de-sac", () => {
  const g = spreadGeometry(album());

  it("pose, déplace au clavier, tourne, retaille, supprime", () => {
    const base = album(spread("duo", 2));
    let a = base;
    const ids = ["coeur", "ballon", "palmier", "etoile", "ruban", "fleur", "soleil", "vague", "nuage", "lune"];
    // Poser : chaque pose ajoute, rien ne refuse, et chaque pas est une édition.
    ids.forEach((id, i) => {
      const suivant = addSticker(a, 0, PAGE, "vacances", id, 1.1);
      expect(suivant).not.toBe(a);
      expect(suivant.spreads[0].objets).toHaveLength(i + 1);
      a = suivant;
    });
    expect(a.spreads[0].objets!.every((o) => o.type === "sticker")).toBe(true);
    expect(base.spreads[0].objets).toBeUndefined();

    // Déplacer au clavier : un pas bouge, un pas contre le pli ne fait rien
    // mais ne casse rien.
    const avant = a.spreads[0].objets![3];
    const poussé = nudgeObjet(a, 0, 3, 1, 0, g);
    expect(poussé.spreads[0].objets![3].x).toBeCloseTo(avant.x + 1, 9);
    expect(nudgeObjet(a, 0, 99, 1, 0, g)).toBe(a);

    // Tourner et retailler : un seul chemin, `setObjet`, boîte et angle.
    const o = a.spreads[0].objets![0];
    a = setObjet(a, 0, 0, { ...o, angle: 30 });
    expect(a.spreads[0].objets![0].angle).toBe(30);
    const t = a.spreads[0].objets![0];
    a = setObjet(a, 0, 0, { ...t, w: t.w * 1.5, h: t.h * 1.5 });
    expect(a.spreads[0].objets![0].w / a.spreads[0].objets![0].h).toBeCloseTo(t.w / t.h, 9);

    // Dupliquer et coller passent par le code des objets libres.
    a = duplicateObjet(a, 0, 0, g);
    expect(a.spreads[0].objets).toHaveLength(11);
    a = pasteObjet(a, 0, { ...a.spreads[0].objets![1], de: 0 }, [], PAGE, g);
    expect(a.spreads[0].objets).toHaveLength(12);

    // Supprimer, jusqu'à la planche nue : l'album redevient celui d'avant.
    while (a.spreads[0].objets?.length) a = removeObjet(a, 0, 0);
    expect(a.spreads[0].objets).toBeUndefined();
  });
});

// ---- copier, coller, dupliquer, pousser ------------------------------------

describe("copier, coller, dupliquer, pousser un objet", () => {
  const g = spreadGeometry(album());
  const pli = g.w / 2;
  const bloc: Objet = {
    x: 40,
    y: 120,
    w: 60,
    h: 16,
    type: "texte",
    texte: "une phrase",
    taille_pt: 12,
  };
  const avec = (...objets: Objet[]): Album => ({
    ...album(spread("duo", 2), spread("duo", 2)),
    spreads: [
      { ...spread("duo", 2), objets },
      spread("duo", 2),
    ],
  });

  describe("pasteObjet", () => {
    it("décale de 4 mm un objet collé sur sa propre planche", () => {
      const a = avec(bloc);
      const b = pasteObjet(a, 0, { ...bloc, de: 0 }, [], PAGE, g);
      const [orig, colle] = b.spreads[0].objets!;
      expect(orig).toBe(bloc);
      // Vers le bas à droite à l'écran, comme la cascade de la naissance :
      // le repère du fichier a son y vers le haut.
      expect(colle.x).toBeCloseTo(bloc.x + 4, 9);
      expect(colle.y).toBeCloseTo(bloc.y - 4, 9);
      expect(texteDe(colle)).toBe("une phrase");
      // Le champ d'origine ne va pas dans album.json.
      expect(colle).not.toHaveProperty("de");
      expect(b.spreads[0].edited).toBe(true);
    });

    it("pose à la même place sur une autre planche", () => {
      const a = avec(bloc);
      const b = pasteObjet(a, 1, { ...bloc, de: 0 }, [], PAGE, g);
      const colle = b.spreads[1].objets![0];
      expect([colle.x, colle.y]).toEqual([bloc.x, bloc.y]);
      expect(b.spreads[0].objets).toHaveLength(1);
    });

    it("bute au pli au lieu de passer sur l'autre page", () => {
      // Collé tout contre le pli, le décalage le ferait franchir : il bute.
      const contre = { ...bloc, x: pli - bloc.w - 1 };
      const b = pasteObjet(avec(contre), 0, { ...contre, de: 0 }, [], PAGE, g);
      const colle = b.spreads[0].objets![1];
      expect(colle.x + colle.w).toBeCloseTo(pli, 9);
    });

    it("évite les photos comme une naissance", () => {
      const photo = { x: PAGE.x, y: 100, w: PAGE.w, h: 50 };
      const b = pasteObjet(avec(), 0, { ...bloc, de: 1 }, [photo], PAGE, g);
      expect(recouvre(b.spreads[0].objets![0], 0, photo, 0)).toBe(false);
    });

    it("ne fait rien hors de l'album", () => {
      const a = avec(bloc);
      expect(pasteObjet(a, 7, { ...bloc, de: 0 }, [], PAGE, g)).toBe(a);
    });
  });

  describe("duplicateObjet", () => {
    it("pose une copie décalée de 4 mm, au-dessus de tout", () => {
      const autre = { ...bloc, x: 120, texte: "autre" };
      const a = avec(bloc, autre);
      const b = duplicateObjet(a, 0, 0, g);
      const objets = b.spreads[0].objets!;
      expect(objets).toHaveLength(3);
      expect(texteDe(objets[2])).toBe("une phrase");
      expect(objets[2].x).toBeCloseTo(bloc.x + 4, 9);
      expect(objets[2].y).toBeCloseTo(bloc.y - 4, 9);
      expect(a.spreads[0].objets).toHaveLength(2);
    });

    it("ne fabrique rien pour un index qui n'existe pas", () => {
      const a = avec(bloc);
      expect(duplicateObjet(a, 0, 3, g)).toBe(a);
    });
  });

  describe("nudgeObjet", () => {
    it("pousse d'un millimètre, dans le repère du fichier", () => {
      const b = nudgeObjet(avec(bloc), 0, 0, 1, 0, g);
      expect(b.spreads[0].objets![0].x).toBeCloseTo(bloc.x + 1, 9);
      const c = nudgeObjet(avec(bloc), 0, 0, 0, -1, g);
      expect(c.spreads[0].objets![0].y).toBeCloseTo(bloc.y - 1, 9);
    });

    it("pousse de cinq quand on le lui demande", () => {
      const b = nudgeObjet(avec(bloc), 0, 0, -5, 5, g);
      const o = b.spreads[0].objets![0];
      expect([o.x, o.y]).toEqual([bloc.x - 5, bloc.y + 5]);
    });

    it("bute au pli, et rend le même album quand il n'y a plus rien à gagner", () => {
      const contre = { ...bloc, x: pli - bloc.w - 2 };
      const a = avec(contre);
      const b = nudgeObjet(a, 0, 0, 5, 0, g);
      const o = b.spreads[0].objets![0];
      expect(o.x + o.w).toBeCloseTo(pli, 9);
      // Au butoir, un appui de plus n'est pas un pas d'annulation.
      expect(nudgeObjet(b, 0, 0, 1, 0, g)).toBe(b);
    });

    it("bute aussi sur un objet tourné, par ses coins", () => {
      // Droite, elle dégagerait le pli de 2 mm ; tournée de 45°, un coin le
      // franchit déjà, et la poussée la ramène.
      const tourne = { ...bloc, w: 20, h: 60, x: pli - 22, angle: 45 };
      const b = nudgeObjet(avec(tourne), 0, 0, 1, 0, g);
      const o = b.spreads[0].objets![0];
      expect(Math.max(...corners(o, 45).map((p) => p.x))).toBeCloseTo(pli, 9);
    });
  });
});

// H-s1 : la date dans la légende, après un point médian, sur la même ligne.
// Les dates viennent du moteur (`dates_fiables`), une photo sans entrée n'a
// pas de date fiable.
describe("daterLegendes et dedaterLegendes", () => {
  /** L'interface a changé de langue depuis que la légende a été datée :
   *  la date de l'autre langue se reconnaît, se retire, et se remplace au
   *  lieu de s'empiler. */
  it("reconnaît la date écrite dans l'autre langue", () => {
    const en = { "p0.jpg": "28 October 2013", "p1.jpg": "29 October 2013" };
    const a = album(spread("duo", 2));
    a.spreads[0].slots[0].caption = "la plage · 28 octobre 2013";
    a.spreads[0].slots[1].caption = "29 octobre 2013";
    const retirees = dedaterLegendes(a, en, undefined, [dates]);
    expect(legendes(retirees.album)).toEqual([["la plage", undefined]]);
    expect(retirees.retirees).toBe(2);
    const redatees = daterLegendes(a, en, undefined, [dates]);
    expect(legendes(redatees.album)).toEqual([["la plage · 28 October 2013", "29 October 2013"]]);
    expect(redatees.datees).toBe(2);
  });

  const D = "28 octobre 2013";
  const dates = { "p0.jpg": D, "p1.jpg": "29 octobre 2013" };
  const legendes = (a: Album) => a.spreads.map((s) => s.slots.map((x) => x.caption));

  it("pose la date seule dans une légende vide", () => {
    const a = album(spread("duo", 2));
    const r = daterLegendes(a, dates);
    expect(r.album.spreads[0].slots[0].caption).toBe(D);
    expect(r.album.spreads[0].slots[1].caption).toBe("29 octobre 2013");
    expect(r.album.spreads[0].edited).toBe(true);
    expect(r.datees).toBe(2);
    expect(r.sansDate).toBe(0);
  });

  it("ajoute « · date » à une légende écrite, et laisse une légende déjà datée", () => {
    const a = album(spread("duo", 2));
    a.spreads[0].slots[0].caption = "la plage";
    a.spreads[0].slots[1].caption = "Calvi · 29 octobre 2013";
    const r = daterLegendes(a, dates);
    expect(legendes(r.album)).toEqual([["la plage · 28 octobre 2013", "Calvi · 29 octobre 2013"]]);
    expect(r.datees).toBe(2);
  });

  it("ne date pas une photo sans date fiable, et la compte", () => {
    const a = album(spread("duo", 2), spread("trio", 3));
    a.spreads[1].slots[2].caption = "le port";
    const r = daterLegendes(a, dates);
    expect(legendes(r.album)[1]).toEqual([D, "29 octobre 2013", "le port"]);
    expect(r.datees).toBe(4);
    expect(r.sansDate).toBe(1);
    // Les planches visées seulement.
    const seule = daterLegendes(a, dates, [1]);
    expect(legendes(seule.album)[0]).toEqual([undefined, undefined]);
    expect(seule.album.spreads[0].edited).toBeUndefined();
    expect(seule.datees).toBe(2);
  });

  it("retire exactement le suffixe « · date », rien d'autre", () => {
    const a = album(spread("trio", 3));
    a.spreads[0].slots[0].caption = "la plage · 28 octobre 2013";
    // Une autre date, ou un point médian écrit à la main, restent.
    a.spreads[0].slots[1].caption = "Calvi · 30 octobre 2013";
    a.spreads[0].slots[2].caption = "nord · sud";
    const r = dedaterLegendes(a, { ...dates, "p2.jpg": "sud" });
    expect(legendes(r.album)).toEqual([["la plage", "Calvi · 30 octobre 2013", "nord"]]);
    expect(r.album.spreads[0].edited).toBe(true);
    expect(r.retirees).toBe(2);
  });

  it("retire la légende entière quand elle vaut la date seule", () => {
    const a = album(spread("duo", 2));
    a.spreads[0].slots[0].caption = D;
    const r = dedaterLegendes(a, dates);
    expect(r.album.spreads[0].slots[0].caption).toBeUndefined();
    expect("caption" in r.album.spreads[0].slots[0]).toBe(false);
    expect(r.retirees).toBe(1);
  });

  it("dater deux fois vaut dater une fois, et retirer rend l'album d'avant", () => {
    const a = album(spread("duo", 2), spread("trio", 3));
    a.spreads[1].slots[2].caption = "le port";
    const une = daterLegendes(a, dates).album;
    const deux = daterLegendes(une, dates);
    // Rien à faire : la même référence, donc aucun pas d'historique vide.
    expect(deux.album).toBe(une);
    expect(legendes(dedaterLegendes(une, dates).album)).toEqual(legendes(a));
  });

  it("tient en un seul pas d'annulation pour tout l'album", () => {
    const a = album(spread("duo", 2), spread("duo", 2), spread("trio", 3));
    const avant = JSON.stringify(a);
    // L'historique d'App empile un album par édition : une fonction, un
    // album rendu, une entrée. L'album d'entrée reste intact, c'est lui que
    // ⌘Z rend.
    const pile: Album[] = [];
    const appliquer = (edit: (x: Album) => Album, x: Album) => {
      const suivant = edit(x);
      if (suivant !== x) pile.push(x);
      return suivant;
    };
    const apres = appliquer((x) => daterLegendes(x, dates).album, a);
    expect(pile).toHaveLength(1);
    expect(pile[0]).toBe(a);
    expect(JSON.stringify(a)).toBe(avant);
    expect(apres.spreads.every((s) => s.edited)).toBe(true);
  });
});

describe("setFondDePage", () => {
  const deux = () => album(spread("duo", 2), spread("solo", 1));

  it("pose le fond d'une page seule, en un pas, l'album d'avant intact", () => {
    const a = deux();
    const g = setFondDePage(a, 0, "gauche", "#1A1A1A");
    expect(g).not.toBe(a);
    expect(g.spreads[0].fond_gauche).toBe("#1a1a1a");
    expect("fond_droite" in g.spreads[0]).toBe(false);
    // Le pas d'annulation est l'album d'avant, tel quel : ⌘Z le rend.
    expect("fond_gauche" in a.spreads[0]).toBe(false);
    expect(g.spreads[1]).toBe(a.spreads[1]);
    const d = setFondDePage(a, 1, "droite", "#f3ead8");
    expect(d.spreads[1].fond_droite).toBe("#f3ead8");
    expect("fond_gauche" in d.spreads[1]).toBe(false);
  });

  it("« les deux » pose les deux champs d'un seul geste, jamais une valeur à part", () => {
    const b = setFondDePage(deux(), 0, "les-deux", "#1a1a1a");
    expect(b.spreads[0].fond_gauche).toBe("#1a1a1a");
    expect(b.spreads[0].fond_droite).toBe("#1a1a1a");
    expect(Object.keys(b.spreads[0]).filter((k) => k.startsWith("fond"))).toEqual([
      "fond_gauche",
      "fond_droite",
    ]);
    // Un côté déjà posé d'une autre couleur est écrasé, l'autre complété.
    const c = setFondDePage(setFondDePage(deux(), 0, "gauche", "#000000"), 0, "les-deux", "#f3ead8");
    expect([c.spreads[0].fond_gauche, c.spreads[0].fond_droite]).toEqual(["#f3ead8", "#f3ead8"]);
  });

  it("marque la planche : la recomposition ne la reconstruit pas", () => {
    const b = setFondDePage(deux(), 0, "gauche", "#1a1a1a");
    expect(b.spreads[0].edited).toBe(true);
  });

  it("ne pose aucun pas pour la couleur déjà là, ni pour une valeur illisible", () => {
    const b = setFondDePage(deux(), 0, "gauche", "#1a1a1a");
    expect(setFondDePage(b, 0, "gauche", "#1a1a1a")).toBe(b);
    expect(setFondDePage(b, 0, "gauche", "#1A1A1A")).toBe(b);
    const a = deux();
    expect(setFondDePage(a, 0, "gauche", "noir")).toBe(a);
    expect(setFondDePage(a, 0, "gauche", "#abc")).toBe(a);
    expect(setFondDePage(a, 7, "gauche", "#1a1a1a")).toBe(a);
    // Les deux côtés déjà à cette couleur : rien à faire non plus.
    const c = setFondDePage(deux(), 0, "les-deux", "#1a1a1a");
    expect(setFondDePage(c, 0, "les-deux", "#1a1a1a")).toBe(c);
  });

  it("null retire le champ : le blanc papier est l'absence", () => {
    const b = setFondDePage(deux(), 0, "les-deux", "#1a1a1a");
    const c = setFondDePage(b, 0, "gauche", null);
    expect("fond_gauche" in c.spreads[0]).toBe(false);
    expect(c.spreads[0].fond_droite).toBe("#1a1a1a");
    const d = setFondDePage(c, 0, "les-deux", null);
    expect("fond_gauche" in d.spreads[0] || "fond_droite" in d.spreads[0]).toBe(false);
    // Ce qui n'y est pas ne pose aucun pas.
    const a = deux();
    expect(setFondDePage(a, 1, "les-deux", null)).toBe(a);
    expect(setFondDePage(d, 0, "droite", null)).toBe(d);
  });
});

describe("setFondDeToutesLesPages", () => {
  const trois = () => album(spread("duo", 2), spread("solo", 1), spread("duo", 2));

  it("pose la couleur sur les deux pages de chaque planche, en un seul pas", () => {
    const a = trois();
    const pile: Album[] = [];
    const appliquer = (edit: (x: Album) => Album, x: Album) => {
      const suivant = edit(x);
      if (suivant !== x) pile.push(x);
      return suivant;
    };
    const b = appliquer((x) => setFondDeToutesLesPages(x, "#1A1A1A"), a);
    expect(pile).toEqual([a]);
    for (const s of b.spreads) {
      expect([s.fond_gauche, s.fond_droite]).toEqual(["#1a1a1a", "#1a1a1a"]);
      expect(s.edited).toBe(true);
    }
    // L'album d'avant n'a pas bougé : ⌘Z le rend tel quel.
    expect(a.spreads.some((s) => "fond_gauche" in s || "edited" in s)).toBe(false);
  });

  it("écrase les fonds déjà posés, de toute couleur, et complète les autres", () => {
    const a = setFondDePage(trois(), 1, "gauche", "#f3ead8");
    const b = setFondDeToutesLesPages(a, "#000000");
    expect(b.spreads.map((s) => [s.fond_gauche, s.fond_droite])).toEqual([
      ["#000000", "#000000"],
      ["#000000", "#000000"],
      ["#000000", "#000000"],
    ]);
  });

  it("null retire tous les fonds, et rien d'autre", () => {
    const a = setFondDeToutesLesPages(trois(), "#1a1a1a");
    const b = setFondDeToutesLesPages(a, null);
    for (const s of b.spreads) {
      expect("fond_gauche" in s || "fond_droite" in s).toBe(false);
      expect(s.template).toBe(a.spreads[b.spreads.indexOf(s)].template);
      expect(s.slots).toBe(a.spreads[b.spreads.indexOf(s)].slots);
    }
  });

  it("ne pose aucun pas quand tout est déjà ainsi, ou pour une valeur illisible", () => {
    const a = trois();
    expect(setFondDeToutesLesPages(a, null)).toBe(a);
    expect(setFondDeToutesLesPages(a, "noir")).toBe(a);
    expect(setFondDeToutesLesPages(a, "#abc")).toBe(a);
    const b = setFondDeToutesLesPages(a, "#1a1a1a");
    expect(setFondDeToutesLesPages(b, "#1a1a1a")).toBe(b);
    expect(setFondDeToutesLesPages(b, "#1A1A1A")).toBe(b);
  });

  it("ne touche pas aux planches déjà conformes (même référence)", () => {
    const a = setFondDePage(trois(), 0, "les-deux", "#1a1a1a");
    const b = setFondDeToutesLesPages(a, "#1a1a1a");
    expect(b.spreads[0]).toBe(a.spreads[0]);
    expect(b.spreads[1]).not.toBe(a.spreads[1]);
  });

  it("ne touche ni à la couverture ni au reste de l'album", () => {
    const a = { ...trois(), cover: { title: "t", fond: "#f3ead8" } } as Album;
    const b = setFondDeToutesLesPages(a, "#1a1a1a");
    expect(b.cover).toBe(a.cover);
  });
});

describe("setFond", () => {
  it("pose la couleur du fond en un pas d'annulation, l'album d'avant intact", () => {
    const a = setCover(album(spread("duo", 2)), { title: "Corse" });
    const b = setFond(a, "#1a1a1a");
    expect(b).not.toBe(a);
    expect(b.cover?.fond).toBe("#1a1a1a");
    expect(b.cover?.title).toBe("Corse");
    // Le pas d'annulation est l'album d'avant, tel quel : ⌘Z le rend.
    expect(a.cover?.fond).toBeUndefined();
  });

  it("ne pose aucun pas pour la couleur déjà là", () => {
    const b = setFond(setCover(album(spread("duo", 2)), { title: "Corse" }), "#1a1a1a");
    expect(setFond(b, "#1a1a1a")).toBe(b);
    expect(setFond(b, "#1A1A1A")).toBe(b);
  });

  it("retire le champ pour le blanc papier, qui est l'absence", () => {
    const b = setFond(setCover(album(spread("duo", 2)), { title: "Corse" }), "#f3ead8");
    const c = setFond(b, null);
    expect(c.cover).toBeDefined();
    expect("fond" in (c.cover ?? {})).toBe(false);
    expect(setFond(c, null)).toBe(c);
  });

  it("crée la couverture d'un album qui n'en a pas, au titre de l'album", () => {
    const a = album(spread("duo", 2));
    expect(setFond(a, "#1a1a1a").cover).toEqual({ title: a.title, fond: "#1a1a1a" });
  });

  it("refuse une couleur hors #rrggbb", () => {
    const a = album(spread("duo", 2));
    expect(setFond(a, "noir")).toBe(a);
  });
});
