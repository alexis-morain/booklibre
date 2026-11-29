// Le faux Worker d'aperçu, pour le harnais : les commandes Tauri `apercu_*`
// rejouées en mémoire, sur le contrat du Worker `booklibre-apercu` (création,
// révision, PUT d'image, publication, lecture, suppression). Aucun réseau,
// rien sur le disque, aucun jeton : le harnais n'a pas d'`apercus.json`.
//
// Ce qu'il tient du contrat : un titre de 1 à 120 points de code sans
// contrôle, de 1 à 120 planches, des images nommées `couverture`, `social` ou
// un rang, 800 000 octets au plus, un JPEG qui commence par FFD8 et finit par
// FFD9, la publication refusée tant qu'il manque une image, trente jours
// d'expiration, un 404 unique pour un aperçu expiré ou supprimé. Ce qu'il ne
// fait pas : nettoyer ni valider les segments d'un JPEG, c'est le moteur Rust
// qui le fait (`booklibre-core::apercu::jpeg`), et il n'y est pas.
//
// Piloté par `POST /__dev/apercu/panne {"reseau": true, "plafond": true,
// "absent": true}` et `POST /__dev/apercu/expirer`.

export type ReponseFaux = { statut: number; corps: string };

const IMAGE_MAX = 800_000;
const VIE_MS = 30 * 24 * 3600 * 1000;
const HOTE_PAGE = "share-sandbox.booklibre.app";

function hex(n: number): string {
  let s = "";
  for (let i = 0; i < n; i++) s += Math.floor(Math.random() * 16).toString(16);
  return s;
}

type Apercu = { id: string; revisionCourante: string | null; expire_le: string | null; planches: number };
type EnCours = { revision: string; planches: number; recues: Set<string> };

export function creerFauxApercu(maintenant: () => number = Date.now) {
  let apercu: Apercu | null = null;
  let enCours: EnCours | null = null;
  const panne = { reseau: false, plafond: false, absent: false };

  const erreur = (code: string): ReponseFaux => ({ statut: 500, corps: code });
  const ok = (v: unknown = null): ReponseFaux => ({ statut: 200, corps: JSON.stringify(v) });

  const vue = (gere: boolean, extra: Partial<{ url: string; expire_le: string; disparu: boolean; injoignable: boolean }> = {}) => ({
    gere,
    url: extra.url ?? null,
    expire_le: extra.expire_le ?? null,
    disparu: extra.disparu ?? false,
    injoignable: extra.injoignable ?? false,
  });

  const noms = (planches: number) => new Set(["couverture", "social", ...Array.from({ length: planches }, (_, i) => String(i))]);

  const actions: Record<string, (corps: any, entetes: Record<string, string | undefined>, octets: Uint8Array) => ReponseFaux> = {
    offert: () => ok(!panne.absent),

    etat: () => {
      if (!apercu) return ok(vue(false));
      if (panne.reseau) return ok(vue(true, { injoignable: true }));
      if (apercu.expire_le && Date.parse(apercu.expire_le) <= maintenant()) {
        apercu = null;
        return ok(vue(false, { disparu: true }));
      }
      return apercu.revisionCourante
        ? ok(vue(true, { url: `https://${HOTE_PAGE}/${apercu.id}`, expire_le: apercu.expire_le! }))
        : ok(vue(true));
    },

    preparer: (b) => {
      if (panne.reseau) return erreur("reseau");
      const titre = b?.titre;
      const planches = b?.planches;
      // eslint-disable-next-line no-control-regex
      if (typeof titre !== "string" || titre === "" || [...titre].length > 120 || /[\u0000-\u001f\u007f-\u009f]/.test(titre)) return erreur("titre");
      if (!Number.isInteger(planches) || planches < 1 || planches > 120) return erreur("planches");
      if (panne.plafond && !apercu) return erreur("plafond_installation");
      apercu ??= { id: hex(32), revisionCourante: null, expire_le: null, planches };
      enCours = { revision: hex(32), planches, recues: new Set() };
      return ok();
    },

    image: (_b, entetes, octets) => {
      if (panne.reseau) return erreur("reseau");
      if (!enCours) return erreur("aucun_brouillon");
      const nom = entetes.nom ?? "";
      if (!noms(enCours.planches).has(nom)) return erreur("image_inconnue");
      if (octets.length > IMAGE_MAX) return erreur("image_trop_grosse");
      if (octets.length < 4 || octets[0] !== 0xff || octets[1] !== 0xd8 || octets[octets.length - 2] !== 0xff || octets[octets.length - 1] !== 0xd9) {
        return erreur("jpeg_pas_jpeg");
      }
      enCours.recues.add(nom);
      return ok();
    },

    publier: () => {
      if (panne.reseau) return erreur("reseau");
      if (!enCours || !apercu) return erreur("aucun_brouillon");
      const attendus = noms(enCours.planches);
      if (enCours.recues.size !== attendus.size || [...attendus].some((n) => !enCours!.recues.has(n))) return erreur("images_incompletes");
      apercu.revisionCourante = enCours.revision;
      apercu.planches = enCours.planches;
      apercu.expire_le = new Date(maintenant() + VIE_MS).toISOString();
      enCours = null;
      return ok(vue(true, { url: `https://${HOTE_PAGE}/${apercu.id}`, expire_le: apercu.expire_le }));
    },

    annuler: () => {
      enCours = null;
      return ok();
    },

    supprimer: () => {
      if (panne.reseau) return erreur("reseau");
      apercu = null;
      enCours = null;
      return ok();
    },

    // Le serveur a oublié l'aperçu : expiré, ou supprimé d'ailleurs.
    expirer: () => {
      apercu = null;
      enCours = null;
      return ok();
    },

    panne: (b) => {
      for (const k of ["reseau", "plafond", "absent"] as const) if (k in (b ?? {})) panne[k] = b[k] === true;
      return ok({ ...panne });
    },
  };

  return {
    /** Une commande, avec ses en-têtes et son corps. Le corps d'une commande
     *  JSON est un JSON ; celui d'une image, ses octets. */
    traiter(action: string, entetes: Record<string, string | undefined>, corps: Uint8Array): ReponseFaux {
      const faire = actions[action];
      if (!faire) return { statut: 404, corps: `action inconnue : ${action}` };
      let json: unknown = {};
      if (action !== "image" && corps.length > 0) {
        try {
          json = JSON.parse(new TextDecoder().decode(corps));
        } catch {
          return erreur("corps");
        }
      }
      return faire(json, entetes, corps);
    },
  };
}
