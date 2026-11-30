// Les faces des thèmes dans un navigateur (T-s2) : le serveur de dev et la
// démo en ligne n'ont pas le moteur, donc pas `theme_faces`. Les six faces
// embarquées (T-s3) sont servies sous `fonts/themes/` (`vite.config.ts` :
// un lien de build vers `booklibre-core/assets/polices-themes/`, pas une
// copie), et ce module en fait les mêmes `Faces` que le moteur rendrait, sans
// rien écrire : dans la démo, rien n'est gardé.
//
// **Les noms de fichier ne sont pas ceux du moteur.** Une face posée par le
// moteur s'appelle `police.ttf` ou `objet-<nom>.ttf` dans le dossier de
// l'album ; ici la face du texte porte son propre nom (`police-<nom>.ttf`),
// pour qu'un ⌘Z vers l'autre thème retrouve ses octets sans qu'une table
// soit remise à jour entre deux. Ces fiches ne quittent jamais le navigateur.

import type { Police } from "./album";
import type { Faces, Theme } from "./theme";

/** Une face embarquée : son fichier sous `fonts/themes/`, par famille (en
 *  minuscules, comme `theme::face_embarquee` compare). Le test de ce module
 *  tient la liste au dossier du moteur et aux thèmes livrés. */
export const FACES_WEB: Record<string, { fichier: string; nom: string }> = {
  "cormorant garamond": { fichier: "CormorantGaramond-SemiBold.ttf", nom: "Cormorant Garamond" },
  "eb garamond": { fichier: "EBGaramond-Regular.ttf", nom: "EB Garamond" },
  fraunces: { fichier: "Fraunces-SemiBold.ttf", nom: "Fraunces" },
  nunito: { fichier: "Nunito-Regular.ttf", nom: "Nunito" },
  caveat: { fichier: "Caveat-Bold.ttf", nom: "Caveat" },
  "work sans": { fichier: "WorkSans-Regular.ttf", nom: "Work Sans" },
};

/** Les fichiers de l'album que ce module sait servir : nom posé dans l'album →
 *  adresse. Rempli par `facesWebDuTheme`, lu par le pont. */
const adresses = new Map<string, string>();

/** L'adresse d'une famille embarquée, pour un aperçu qui ne pose rien. */
export function adresseDeFamilleWeb(famille: string, base: string): string | undefined {
  const f = FACES_WEB[famille.toLowerCase()];
  return f ? `${base}fonts/themes/${f.fichier}` : undefined;
}

/** L'adresse d'une face que ce module a posée, ou `undefined`. */
export function adresseDeFaceWeb(fichier: string): string | undefined {
  return adresses.get(fichier);
}

function police(fichier: string, source: string, nom: string): Police {
  const stem = source.replace(/\.ttf$/, "");
  return { fichier, postscript: stem, nom };
}

/** Les `Faces` d'un thème dans un navigateur : celles que le thème nomme et que
 *  la liste porte, rien d'autre (une famille inconnue laisse le champ intact,
 *  comme le moteur). */
export function facesWebDuTheme(theme: Theme, base: string): Faces {
  const faces: Faces = {};
  const de = (famille: string | undefined, nommer: (stem: string) => string): Police | null => {
    const f = famille ? FACES_WEB[famille.toLowerCase()] : undefined;
    if (!f) return null;
    const stem = f.fichier.replace(/\.ttf$/, "");
    const fichier = nommer(stem);
    adresses.set(fichier, `${base}fonts/themes/${f.fichier}`);
    return police(fichier, f.fichier, f.nom);
  };
  const texte = de(theme.police_texte, (s) => `police-${s}.ttf`);
  const titres = de(theme.police_titres, (s) => `objet-${s}.ttf`);
  if (texte) faces.texte = texte;
  if (titres) faces.titres = titres;
  return faces;
}
