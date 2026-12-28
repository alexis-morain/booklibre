// Le thème comme donnée (T-s1), côté écran : les thèmes compilés du moteur, et
// le miroir pur de `theme.rs::appliquer_theme` / `retirer_theme`.
//
// **Les thèmes viennent du moteur, jamais d'une copie** : un thème est un
// fichier `assets/themes/<id>.toml`, compilé, validé à la fabrication. L'app
// les lit par `--dump-themes` (commande `themes`, `/__dev/themes`), comme le
// pack d'ornements, donc une seconde liste ne peut pas dériver.
//
// **Poser copie, retirer compare.** Les valeurs du thème sont copiées dans les
// champs que l'album a déjà ; `album.theme` n'en garde que le nom, pour
// l'écran, et le rendu ne le lit jamais. Retirer remet à l'absence chaque champ
// dont la valeur actuelle est égale à celle que le thème poserait, quel que
// soit l'état `edited` de la planche : une seule règle. Le détail et ses
// conséquences sont dans la doc du module Rust, et la parité est tenue par
// `theme.fixture.json`, que le moteur écrit et que les deux côtés relisent.
//
// Poser ne recompose pas : `densite` est posée, la prochaine composition la
// lira. `legendes` pose le réglage, pas les mots sous les photos.
//
// Les faces entrent **déjà résolues** (`Faces`) : une face est un fichier copié
// à côté d'`album.json`, un effet de bord que ces fonctions n'ont pas. La
// résolution est une affaire du moteur.

import type { Album, Cover, Legendes, Police, Spread } from "./album";
import { type Cle, t } from "./i18n";

export type Regle = "uni" | "alterne" | "aucun";
export type LegendesTheme = "date" | "lieu" | "date_lieu" | "rien";
export type Densite = "aeree" | "equilibree" | "dense";

/** Un thème, tel que `--dump-themes` l'écrit (miroir de `theme.rs::Theme`). */
export type Theme = {
  id: string;
  nom_fr: string;
  nom_en: string;
  police_texte?: string;
  police_titres?: string;
  couverture_fond?: string;
  pages_fonds?: string[];
  pages_regle?: Regle;
  legendes?: LegendesTheme;
  densite?: Densite;
  ornements?: string[];
  stickers?: string[];
  /** Le style de carnet que le thème demande au Composer (`k5w6`), absent
   *  sinon. Lu par le sélecteur de dispositions pour poser le style du thème. */
  carnet?: string;
};

/** Les faces d'un thème, résolues (miroir de `theme.rs::Faces`). `null` ou
 *  absente : rien n'est posé ni retiré pour ce champ. */
export type Faces = { texte?: Police | null; titres?: Police | null };

let themesPosees: Theme[] = [];
const abonnes = new Set<() => void>();

/** Poser les thèmes. Appelé une fois par `bridge.ts`, au démarrage. */
export function setThemes(t: Theme[]): void {
  themesPosees = t;
  abonnes.forEach((cb) => cb());
}

/** Être prévenu quand la liste arrive (`useSyncExternalStore`) : l'écran de
 *  création peut s'afficher avant que le moteur ait répondu. */
export function surLesThemes(cb: () => void): () => void {
  abonnes.add(cb);
  return () => {
    abonnes.delete(cb);
  };
}

export function themes(): Theme[] {
  return themesPosees;
}

export function themeDe(id: string): Theme | undefined {
  return themesPosees.find((t) => t.id === id);
}

/** La règle effective : celle du thème, `uni` pour une palette sans règle,
 *  `aucun` sans palette. */
function regle(t: Theme): Regle {
  const fonds = t.pages_fonds ?? [];
  if (fonds.length === 0) return "aucun";
  return t.pages_regle ?? "uni";
}

/** La couleur que la planche `i` reçoit, ou `undefined`. */
export function fondDeLaPlanche(t: Theme, i: number): string | undefined {
  const fonds = t.pages_fonds ?? [];
  switch (regle(t)) {
    case "aucun":
      return undefined;
    case "uni":
      return fonds[0];
    case "alterne":
      return fonds[i % fonds.length];
  }
}

function coupe<T extends object, K extends keyof T>(o: T, k: K): T {
  const c = { ...o };
  delete c[k];
  return c;
}

function sansFonds(s: Spread, couleur: string): Spread {
  let r = s;
  if (r.fond_gauche === couleur) r = coupe(r, "fond_gauche");
  if (r.fond_droite === couleur) r = coupe(r, "fond_droite");
  return r;
}

function couvertureVide(c: Cover): boolean {
  return (
    !c.title &&
    !c.subtitle &&
    !c.photo &&
    !c.back_text &&
    !c.fond &&
    !c.back_photo &&
    !c.back_police &&
    c.back_taille_pt === undefined &&
    !c.title_police &&
    c.title_taille_pt === undefined &&
    !c.subtitle_police &&
    c.subtitle_taille_pt === undefined
  );
}

/** Poser `theme` sur `album`. Pure : l'entrée n'est pas modifiée. Miroir de
 *  `theme.rs::appliquer_theme`. */
export function appliquerTheme(album: Album, theme: Theme, faces: Faces = {}): Album {
  let a: Album = { ...album };
  if (theme.police_texte !== undefined && faces.texte) a.police = faces.texte;
  if (theme.police_titres !== undefined && faces.titres) a.police_titres = faces.titres;
  if (theme.couverture_fond !== undefined) {
    a.cover = { ...(a.cover ?? { title: "" }), fond: theme.couverture_fond };
  }
  a.spreads = a.spreads.map((s, i) => {
    if (s.edited || s.locked) return s;
    const c = fondDeLaPlanche(theme, i);
    return c === undefined ? s : { ...s, fond_gauche: c, fond_droite: c };
  });
  if (theme.legendes === "rien") {
    a = coupe(a, "legendes");
  } else if (theme.legendes !== undefined) {
    const contenu = theme.legendes;
    // Seul le contenu est du thème : forme de la date, langue et météo restent
    // ceux de l'album, ou les défauts du moteur (jour, français, sans météo).
    const l: Legendes = a.legendes
      ? { ...a.legendes, contenu }
      : { contenu, date: "jour", langue: "fr" };
    a.legendes = l;
  }
  if (theme.densite !== undefined) {
    if (theme.densite === "equilibree") a = coupe(a, "densite");
    else a.densite = theme.densite;
  }
  a.theme = theme.id;
  return a;
}

function memePolice(a: Police | undefined, b: Police | null | undefined): boolean {
  return !!a && !!b && a.fichier === b.fichier && a.postscript === b.postscript && a.nom === b.nom;
}

/** Retirer `theme` de `album` : une valeur égale à celle que le thème poserait
 *  part, une valeur différente reste. Miroir de `theme.rs::retirer_theme`. */
export function retirerTheme(album: Album, theme: Theme, faces: Faces = {}): Album {
  let a: Album = { ...album };
  if (theme.police_texte !== undefined && memePolice(a.police, faces.texte)) {
    a = coupe(a, "police");
  }
  if (theme.police_titres !== undefined && memePolice(a.police_titres, faces.titres)) {
    a = coupe(a, "police_titres");
  }
  if (theme.couverture_fond !== undefined && a.cover) {
    let c: Cover = a.cover;
    if (c.fond === theme.couverture_fond) c = coupe(c, "fond");
    if (couvertureVide(c)) a = coupe(a, "cover");
    else a.cover = c;
  }
  a.spreads = a.spreads.map((s, i) => {
    const c = fondDeLaPlanche(theme, i);
    return c === undefined ? s : sansFonds(s, c);
  });
  if (
    theme.legendes !== undefined &&
    theme.legendes !== "rien" &&
    a.legendes?.contenu === theme.legendes
  ) {
    a = coupe(a, "legendes");
  }
  if (theme.densite !== undefined && (a.densite ?? "equilibree") === theme.densite) {
    a = coupe(a, "densite");
  }
  a = coupe(a, "theme");
  return a;
}

/** Un thème avec ses faces résolues : ce que `changerDeTheme` lit de chaque côté. */
export type ThemeEtFaces = { theme: Theme; faces: Faces };

/**
 * Passer d'un thème à un autre, ou à « Sans thème » (`null`), **en un seul
 * album** : `retirerTheme(ancien)` puis `appliquerTheme(nouveau)`, donc un seul
 * pas d'annulation pour l'appelant. Pure.
 *
 * Les règles sont celles de T-s1, sans en ajouter : retirer compare les valeurs
 * (ce que l'utilisateur a changé reste), poser écrase les planches non
 * épinglées. « Sans thème » ne fait que retirer.
 *
 * `langue` est celle de l'interface : des légendes que le thème fait naître,
 * parce que l'album n'avait aucun réglage, parlent cette langue-là et non le
 * français que le miroir du moteur prend par défaut. Un réglage que l'album
 * avait déjà garde la sienne.
 */
export function changerDeTheme(
  album: Album,
  ancien: ThemeEtFaces | null,
  nouveau: ThemeEtFaces | null,
  langue?: Legendes["langue"],
): Album {
  const sans = ancien ? retirerTheme(album, ancien.theme, ancien.faces) : album;
  if (!nouveau) return sans;
  const avec = appliquerTheme(sans, nouveau.theme, nouveau.faces);
  if (langue && avec.legendes && !sans.legendes) {
    return { ...avec, legendes: { ...avec.legendes, langue } };
  }
  return avec;
}

/**
 * Le thème qu'on pose demande-t-il le carnet, et l'album n'est-il pas déjà
 * sous ce thème ? Alors le carnet **ne viendra qu'à la prochaine composition** :
 * poser un thème copie des valeurs (police, fonds, rythme), il ne recompose
 * pas, donc il ne penche aucune photo d'une planche déjà composée. L'écran le
 * dit au lieu de le taire, et offre Recomposer. `Theme.carnet` est une
 * consigne de composition lue par le Composer, jamais copiée dans l'album.
 */
export function carnetAVenir(album: Album, nouveau: Theme | undefined): boolean {
  return !!nouveau?.carnet && album.theme !== nouveau.id;
}

const DESCRIPTIONS: Record<string, Cle> = {
  famille: "creation.theme.famille",
  vacances: "creation.theme.vacances",
  anniversaire: "creation.theme.anniversaire",
  mariage: "creation.theme.mariage",
  naissance: "creation.theme.naissance",
};

/** Ce qu'un thème donne, en deux phrases ; rien pour un thème inconnu. */
export function descriptionDuTheme(id: string | null): string | null {
  if (id === null) return t("creation.theme.aucun");
  const cle = DESCRIPTIONS[id];
  return cle ? t(cle) : null;
}
