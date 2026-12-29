// Le pont vers l'IA branché sur l'éditeur (D6, I-s2). La coquille relaie
// chaque demande du serveur MCP par l'événement `mcp-demande` ; ici, une file
// unique les traite une à une (`pontIA.ts::traiter`) sur l'histoire même de
// l'éditeur, écrit l'album quand il change, répond par `mcp_repondre`, et
// émet `mcp-geste` pour chaque geste appliqué pour l'IA.
//
// La lecture de l'histoire passe par une mise à jour d'état forcée
// (`flushSync`) : c'est la seule façon de voir la dernière retouche de la
// main, même pas encore dessinée, et de poser le geste de l'IA dessus ou de
// le refuser dans le même souffle. Un geste de la main qui arrive ensuite se
// construit sur l'album de l'IA (`apply` lit toujours le dernier état).

import { useEffect, useRef, useState } from "react";
import { flushSync } from "react-dom";
import type { Album } from "./album";
import { inTauri } from "./bridge";
import { langue, t } from "./i18n";
import { chargeDuGeste, traiter, type Demande, type Histoire, type Reponse, type Traite } from "./pontIA";

/** Combien de temps le bandeau reste après la dernière demande. */
const BANDEAU_MS = 4000;

type Options = {
  /** Le `setHist` de l'éditeur. */
  setHist: (f: (h: Histoire | null) => Histoire | null) => void;
  /** L'histoire telle que l'écran la montre (la dernière rendue). */
  courante: () => Histoire | null;
  /** Le dossier de l'album à l'écran, tel que la coquille l'a ouvert. */
  dossier: () => string | null;
  /** Écrire tout de suite le dernier album ; vrai quand le disque le porte. */
  ecrire: () => Promise<boolean>;
  /** Combien de pas l'historique garde. */
  cap: number;
  /** Après un changement de l'album par l'IA (la sélection le suit, comme après ⌘Z). */
  apresGeste: (avant: Album | undefined, apres: Album) => void;
  /** La ligne d'état. */
  dire: (texte: string) => void;
};

/** Vrai tant que l'IA travaille sur l'album (le bandeau). */
export function usePontIA(o: Options): boolean {
  const [actif, setActif] = useState(false);
  const opts = useRef(o);
  opts.current = o;

  useEffect(() => {
    if (!inTauri) return;
    let fin = false;
    let off: (() => void) | null = null;
    let file: Promise<void> = Promise.resolve();
    let minuterie: ReturnType<typeof setTimeout> | null = null;

    const repondre = async (id: number, demande: Demande, expire: number, dossierApp: string) => {
      const o = opts.current;
      const { invoke } = await import("@tauri-apps/api/core");
      const dire = (reponse: Reponse) => invoke("mcp_repondre", { id, reponse }).catch(() => {});
      // Ce que React a encore à dessiner (une ouverture d'album, une retouche
      // venue d'une tâche) passe d'abord : l'état rendu est alors le dernier.
      await new Promise((r) => setTimeout(r, 0));
      // Le serveur a déjà reçu le refus de la coquille : rien ne s'applique.
      if (Date.now() > expire) return;
      // L'album que la coquille vient d'ouvrir n'est pas encore à l'écran.
      if (o.dossier() !== dossierApp) {
        await dire({ ok: false, code: "window_busy" });
        return;
      }
      setActif(true);
      if (minuterie !== null) clearTimeout(minuterie);
      // Une boîte : TypeScript ne suit pas l'affectation faite dans la mise à jour.
      const boite: { r?: Traite } = {};
      const avant = o.courante()?.album;
      flushSync(() =>
        o.setHist((h) => {
          boite.r = traiter(h, demande, o.cap);
          return boite.r.h;
        }),
      );
      const r = boite.r;
      let reponse: Reponse = r ? r.reponse : { ok: false, code: "no_album" };
      // Le filet : l'histoire rendue doit porter ce que la mise à jour a
      // calculé. Sinon React l'a rejouée sur un autre état (une retouche
      // encore en attente) : le serveur relit et recommence.
      if (r?.change && o.courante()?.album !== r.change.album) {
        await dire(demande.type === "poser" ? { ok: true, etat: "conflit" } : { ok: false, code: "window_busy" });
        return;
      }
      // Le geste est à l'écran : la réponse part tout de suite, l'écriture
      // suit, et la demande suivante l'attend (la file).
      let aEcrire = false;
      if (r?.change) {
        const { sens } = r.change;
        o.apresGeste(avant, r.change.album);
        const charge = chargeDuGeste(r.change, langue() === "fr" ? "fr" : "en");
        const libelle = charge.libelle;
        const cle = sens === "poser" ? "ia.geste" : sens === "annuler" ? "ia.annule" : "ia.refait";
        o.dire(t(cle, { libelle }));
        aEcrire = true;
        const { emit } = await import("@tauri-apps/api/event");
        void emit("mcp-geste", charge);
      } else if (demande.type === "enregistrer" && reponse.ok) {
        if (!(await o.ecrire())) reponse = { ok: false, code: "write_failed" };
      }
      await dire(reponse);
      // Le dernier album, pas celui de l'IA : une retouche de la main venue
      // entre-temps part avec lui.
      if (aEcrire) await o.ecrire();
      minuterie = setTimeout(() => setActif(false), BANDEAU_MS);
    };

    void (async () => {
      const { listen } = await import("@tauri-apps/api/event");
      type Charge = { id: number; demande: Demande; expire: number; dossier_app: string };
      const stop = await listen<Charge>("mcp-demande", (e) => {
        const { id, demande, expire, dossier_app: dossierApp } = e.payload;
        // Une file unique : la demande suivante attend que celle-ci ait répondu
        // et que son album soit écrit.
        file = file.then(() => repondre(id, demande, expire, dossierApp)).catch(() => {});
      });
      if (fin) stop();
      else off = stop;
    })();

    return () => {
      fin = true;
      off?.();
      if (minuterie !== null) clearTimeout(minuterie);
    };
  }, []);

  return actif;
}
