// Le fil de l'aperçu partageable, côté fenêtre (A-s2) : ce que « Partager »,
// « Mettre à jour » et « Supprimer » font, dans l'ordre, et ce que le panneau
// d'Envoi en montre. La part pure est dans `apercu.ts`, la part visible dans
// `ApercuBloc.tsx`.
//
// **Rien ne part sans un geste** (A20). Le panneau, en s'ouvrant, relit l'état
// par `apercuEtat` : le moteur ne fait aucun appel tant que cette installation
// n'a créé aucun aperçu de cet album. Tout le reste est un bouton.

import { useCallback, useEffect, useRef, useState } from "react";
import type { Album } from "./album";
import {
  type Atelier,
  type Geste,
  type LienApercu,
  type Panneau,
  type Travail,
  type VueApercu,
  PLANCHES_MAX,
  etatDuPanneau,
  fabriquerImage,
  partager,
} from "./apercu";
import {
  type Printer,
  apercuAnnuler,
  apercuEtat,
  apercuImage,
  apercuOffert,
  apercuPreparer,
  apercuPublier,
  apercuSupprimer,
} from "./bridge";
import { demoRefus } from "./demo";
import { forgetPdfs, rasteriser } from "./raster";

/** Ce que l'écran d'Envoi sait faire d'un aperçu. `null` hors des builds qui
 *  l'offrent : le bloc ne s'affiche pas. */
export type ApercuControle = {
  panneau: Panneau;
  planches: number;
  /** Plus de planches que le serveur n'en prend. */
  tropDePlanches: boolean;
  /** Une phrase à dire sans erreur : l'aperçu n'existe plus, par exemple. */
  avis: "apercu.disparu" | null;
  partager: () => void;
  metteAJour: () => void;
  supprimer: () => void;
  annuler: () => void;
  copier: (url: string) => void;
  copie: boolean;
  fermerErreur: () => void;
  confirmation: boolean;
  onConfirmation: (ouverte: boolean) => void;
};

/** Le vrai monde : pdf.js pour les pages, un canvas de la page pour le reste. */
export function atelierReel(): Atelier {
  return {
    rasteriser: async (quoi, page, cle, largeurCss) => {
      const r = await rasteriser(quoi, page, cle, largeurCss);
      return { source: r.source, width: r.source.width, height: r.source.height };
    },
    creerToile: (w, h) => {
      const c = window.document.createElement("canvas");
      c.width = w;
      c.height = h;
      return c;
    },
    rapportPixels: window.devicePixelRatio || 1,
  };
}

function codeDe(e: unknown): string {
  const m = e instanceof Error ? e.message : String(e);
  // Un code est un mot fermé ; tout le reste est un texte qu'on ne montre pas.
  return /^[a-z0-9_]{1,64}$/.test(m) ? m : "autre";
}

export type Entrees = {
  album: Album;
  /** L'imprimeur dont la couverture a été rendue pour cet envoi. */
  printer: Printer | null;
  /** Écrit l'album, rend les deux PDF d'aperçu et rend la clé du PDF ; `null`
   *  si l'album n'a pas pu s'écrire. `couverture` faux : la couverture n'a pas
   *  pu être dessinée. */
  rendre: () => Promise<{ cle: number; couverture: boolean } | null>;
  /** Pose le lien sur l'album, hors de l'historique (`avecApercuPartout`). */
  onLien: (lien: LienApercu | null) => void;
};

export function useApercu({ album, printer, rendre, onLien }: Entrees): ApercuControle | null {
  const [offert, setOffert] = useState(false);
  const [vue, setVue] = useState<VueApercu | null>(null);
  const [travail, setTravail] = useState<Travail>(null);
  const [erreur, setErreur] = useState<{ code: string; quoi: Geste } | null>(null);
  const [avis, setAvis] = useState<"apercu.disparu" | null>(null);
  const [confirmation, setConfirmation] = useState(false);
  const [copie, setCopie] = useState(false);
  const annule = useRef(false);

  // Le panneau s'ouvre : l'état est relu, sans réseau quand cette installation
  // n'a rien créé pour cet album. La démo offre le bouton et n'appelle rien.
  useEffect(() => {
    if (import.meta.env.VITE_DEMO === "1") {
      setOffert(true);
      return;
    }
    let vivant = true;
    (async () => {
      try {
        if (!(await apercuOffert()) || !vivant) return;
        setOffert(true);
        const v = await apercuEtat();
        if (!vivant) return;
        setVue(v);
        if (v.disparu) {
          setAvis("apercu.disparu");
          onLien(null);
        } else if (v.url && v.expire_le) {
          onLien({ url: v.url, expire_le: v.expire_le });
        }
      } catch {
        /* sans réponse, la fenêtre garde ce que l'album dit */
      }
    })();
    return () => {
      vivant = false;
    };
    // Une seule fois par ouverture du panneau.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const publier = useCallback(
    async (quoi: Geste) => {
      if (import.meta.env.VITE_DEMO === "1") {
        demoRefus("apercu");
        return;
      }
      annule.current = false;
      setErreur(null);
      setAvis(null);
      setTravail({ quoi, progres: null });
      try {
        const v = await partager(album, {
          rendre,
          preparer: apercuPreparer,
          produire: (cle) => {
            const ctx = { album, printer, cle, atelier: atelierReel() };
            return (nom) => fabriquerImage(ctx, nom);
          },
          envoyer: apercuImage,
          publier: apercuPublier,
          abandonner: apercuAnnuler,
          progres: (progres) => setTravail({ quoi, progres }),
          annule: () => annule.current,
        });
        if (v) {
          setVue(v);
          if (v.url && v.expire_le) onLien({ url: v.url, expire_le: v.expire_le });
        }
      } catch (e) {
        setErreur({ code: codeDe(e), quoi });
      } finally {
        setTravail(null);
        forgetPdfs();
      }
    },
    [album, printer, rendre, onLien],
  );

  const supprimer = useCallback(async () => {
    setConfirmation(false);
    setErreur(null);
    setTravail({ quoi: "suppression", progres: null });
    try {
      await apercuSupprimer();
      setVue(null);
      onLien(null);
    } catch (e) {
      setErreur({ code: codeDe(e), quoi: "suppression" });
    } finally {
      setTravail(null);
    }
  }, [onLien]);

  const copier = useCallback((url: string) => {
    void navigator.clipboard.writeText(url).then(() => {
      setCopie(true);
      window.setTimeout(() => setCopie(false), 2000);
    });
  }, []);

  if (!offert) return null;
  return {
    panneau: etatDuPanneau(album.apercu ?? null, vue, travail, erreur),
    planches: album.spreads.length,
    tropDePlanches: album.spreads.length > PLANCHES_MAX || album.spreads.length === 0,
    avis,
    partager: () => void publier("partage"),
    metteAJour: () => void publier("maj"),
    supprimer: () => void supprimer(),
    annuler: () => {
      annule.current = true;
    },
    copier,
    copie,
    fermerErreur: () => setErreur(null),
    confirmation,
    onConfirmation: setConfirmation,
  };
}
