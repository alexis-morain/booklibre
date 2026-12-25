// La synchro à l'écran : ce que chaque état dit, et ce qui ne part pas seul.
import { readFileSync } from "node:fs";
import { renderToStaticMarkup } from "react-dom/server";
import { afterEach, describe, expect, it } from "vitest";
import { FR, setLangue, type Cle } from "./i18n";
import { chiffres, enRefus, mener, oublierLePassage, phraseDuRefus, place, quand, refusSansCompte, useSuite, type Passage } from "./synchro";
import { Accord, DeuxVersions, LeCompte, LigneAlbum, PhotosAConfirmer, comptePhotos, phrasesDuPassage } from "./SynchroView";

const passage = (p: Partial<Passage>): Passage => ({
  id: "corse",
  album_id: "a1",
  dir: "/d/corse",
  titre: "Corse",
  etat: "a_jour",
  photos: 0,
  renommees: 0,
  polices: [],
  gardee: null,
  ...p,
});
const cote = { appareil: "Mac", date: "2026-12-24T10:00:00Z", titre: "Corse", pages: 24, photos: 60 };
const rien = () => {};

afterEach(() => setLangue("fr"));

describe("les refus", () => {
  /** Les codes viennent de Rust : un code sans phrase s'afficherait en
   *  « réponse inattendue ». */
  it("chaque code de la coquille a sa phrase", () => {
    const rust = readFileSync(new URL("../src-tauri/src/synchro.rs", import.meta.url), "utf8");
    const codes = new Set([...rust.matchAll(/Refus::(?:simple|avec)\(\s*"([a-z_]+)"/g)].map((m) => m[1]));
    expect(codes.size).toBeGreaterThan(15);
    for (const c of codes) expect(FR[`synchro.refus.${c}` as Cle], c).toBeTruthy();
    for (const c of codes) if (c !== "inattendu") expect(phraseDuRefus({ code: c })).not.toBe(FR["synchro.refus.inattendu"]);
  });

  it("nomme la photo, au singulier comme au pluriel", () => {
    expect(phraseDuRefus({ code: "photos_introuvables", n: 1, texte: "a.jpg" })).toContain("La photo a.jpg");
    expect(phraseDuRefus({ code: "photos_introuvables", n: 3, texte: "a.jpg" })).toContain("3 photos");
  });

  it("sans compte, seul « déconnecté » se dit : un refus plus ancien se tait", () => {
    expect(refusSansCompte({ code: "deconnecte" })?.code).toBe("deconnecte");
    for (const code of ["hors_ligne", "texte_refuse", "inattendu"]) expect(refusSansCompte({ code })).toBeNull();
    expect(refusSansCompte(null)).toBeNull();
  });

  it("un message brut reste lisible", () => {
    expect(phraseDuRefus(enRefus("disque plein"))).toContain("disque plein");
    expect(phraseDuRefus({ code: "constructor" })).toBe(FR["synchro.refus.inattendu"]);
  });
});

describe("les petits formats", () => {
  it("un code collé garde ses six chiffres", () => {
    expect(chiffres(" 123 456 ")).toBe("123456");
    expect(chiffres("12a3-4567890")).toBe("123456");
  });
  it("une taille se compte comme le serveur, dans la langue", () => {
    expect(place(5_000_000_000)).toBe("5\u00a0Go");
    expect(place(1_240_000_000)).toBe("1,2\u00a0Go");
    setLangue("en");
    expect(place(1_240_000_000)).toBe("1.2\u00a0GB");
  });
  it("une date illisible ne s'affiche pas", () => {
    expect(quand("hier")).toBe("");
    expect(quand(null)).toBe("");
  });
});

describe("un album", () => {
  const ligne = (p: Passage | undefined, garde: boolean) =>
    renderToStaticMarkup(
      <LigneAlbum
        a={{ id: "corse", album_id: "a1", titre: "Corse", actif: false, derniere: null }}
        p={p}
        garde={garde}
        occupe={false}
        onActiver={rien}
        onRetirer={rien}
        onRenvoyer={rien}
      />,
    );
  it("jamais synchronisé : décoché, rien à effacer", () => {
    const h = ligne(undefined, false);
    expect(h).toContain("Jamais synchronisé");
    expect(h).not.toContain("checked");
    expect(h).not.toContain("Effacer du serveur");
  });
  it("supprimé ailleurs : il est entier ici, et ne repart que sur un geste", () => {
    const h = ligne(passage({ etat: "retire" }), false);
    expect(h).toContain("Il est entier ici");
    expect(h).toContain("Le renvoyer");
  });
  it("dit où est gardée la version écartée", () => {
    expect(phrasesDuPassage(passage({ etat: "envoye", gardee: true })).join()).toContain("30 jours sur le serveur");
    expect(phrasesDuPassage(passage({ etat: "recu", gardee: false })).join()).toContain("dossier de l’album");
    expect(phrasesDuPassage(passage({ etat: "refus", gardee: false, refus: { code: "hors_ligne" } }))).toHaveLength(1);
  });
});

it("un album effacé du serveur perd son dernier résultat, les autres le gardent", async () => {
  const Vus = () => <>{Object.keys(useSuite().passages).join()}</>;
  await mener(async () => [passage({}), passage({ album_id: "a2" })]);
  expect(renderToStaticMarkup(<Vus />)).toBe("a1,a2");
  oublierLePassage("a1");
  expect(renderToStaticMarkup(<Vus />)).toBe("a2");
});

it("deux versions : aucune n'est cochée d'avance, et le bouton attend", () => {
  const h = renderToStaticMarkup(
    <DeuxVersions
      p={passage({
        etat: "deux_versions",
        versions: { ici: cote, serveur: { ...cote, appareil: null, titre: "Corse 2013" }, differentes: 2 },
      })}
      occupe={false}
      onChoisir={rien}
    />,
  );
  expect(h).not.toContain("checked");
  expect(h).toMatch(/disabled=""[^>]*>Garder cette version/);
  expect(h).toContain("2 doubles pages diffèrent");
  expect(h).toContain("Titre : Corse 2013");
  expect(h).toContain("Autre appareil");
});

it("des photos inconnues : leur dossier, leurs noms, et combien ne se voient pas encore", () => {
  const photos = Object.fromEntries(Array.from({ length: 30 }, (_, i) => [`IMG_${100 + i}.jpg`, "f".repeat(64)]));
  const h = renderToStaticMarkup(
    <PhotosAConfirmer id="corse" titre="Corse" vues={{ dossier: "/Users/x/Privé", photos }} occupe={false} onConfirmer={rien} />,
  );
  expect(h).toContain("/Users/x/Privé");
  expect(h).toContain("IMG_100.jpg");
  expect(h).not.toContain("IMG_129.jpg");
  expect(h).toContain("Voir les autres (18)");
  expect(h).toContain("Rien ne part avant votre réponse");
  // On ne confirme pas sans le savoir ce qui n'est pas à l'écran, ni avant
  // que les images y soient.
  expect(h).toContain("Photos affichées : 12 sur 30");
  expect(h).toMatch(/disabled=""[^>]*>Envoyer les 30 photos \(non affichées : 18\)/);
});

it("une photo sans aperçu ne compte pas parmi les affichées", () => {
  const noms = Array.from({ length: 30 }, (_, i) => `${i}`);
  expect(comptePhotos(noms, 12, { 0: false, 1: true, 2: false, 20: false })).toEqual({ reste: 18, illisibles: 2, vues: 10 });
  expect(comptePhotos(noms.slice(0, 5), 12, { 0: false })).toEqual({ reste: 0, illisibles: 1, vues: 4 });
});

/** Y55 : ce qui part, où, combien de temps, comment l'effacer. */
it("l'accord dit tout avant le premier envoi", () => {
  const h = renderToStaticMarkup(<Accord onAccepter={rien} />);
  for (const mot of ["photos d’origine", "lieu de prise de vue", "Cloudflare", "Union européenne", "6 mois", "Tout effacer du serveur"])
    expect(h).toContain(mot);
});

it("le compte dit l'espace, l'appareil et la date d'effacement", () => {
  const h = renderToStaticMarkup(
    <LeCompte
      c={{
        pris: 4_990_000_000,
        limite: 5_000_000_000,
        appareils: [{ nom: "Mac", plateforme: "macos", dernier: "2026-12-24T10:00:00Z", courant: true }],
        ailleurs: [],
        gardes: [],
        derniere: "2026-12-24T10:00:00Z",
        efface_le: "2027-06-22T10:00:00Z",
      }}
    />,
  );
  expect(h).toContain("Espace plein");
  expect(h).toContain("cet appareil");
  expect(h).toContain("22 juin 2027");
});
