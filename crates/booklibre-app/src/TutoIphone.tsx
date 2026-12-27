// La présentation de l'iPhone : trois écrans à la première ouverture, relisibles
// depuis Compte. Elle n'annonce que ce que l'app fait : ni commande ni synchro.
// Aucun mouvement : passer d'un écran à l'autre se fait sec, pour tout le monde.

import { useEffect, useRef, useState, type ReactNode } from "react";
import { t, type Cle } from "./i18n";
import { Ecran, Retour } from "./IphoneView";

const CLE_TUTO = "booklibre.tuto";
const CLE_AIDE = "booklibre.aide-retouche";

/** Sans stockage qui s'écrive, on ne saurait pas s'en souvenir : mieux vaut se
 *  taire que de revenir à chaque ouverture. */
function lu(cle: string): boolean {
  try {
    if (localStorage.getItem(cle) !== null) return true;
    localStorage.setItem(`${cle}.essai`, "vu");
    const tenu = localStorage.getItem(`${cle}.essai`) !== null;
    localStorage.removeItem(`${cle}.essai`);
    return !tenu;
  } catch {
    return true;
  }
}

function noter(cle: string) {
  try {
    localStorage.setItem(cle, "vu");
  } catch {
    /* rien à faire : `lu` se taira à la prochaine ouverture */
  }
}

export const tutoVu = () => lu(CLE_TUTO);
export const noterTutoVu = () => noter(CLE_TUTO);
export const aideRetoucheVue = () => lu(CLE_AIDE);
export const noterAideRetoucheVue = () => noter(CLE_AIDE);

/** `null` : la liste des albums n'est pas encore lue, on ne décide de rien. */
export function tutoAMontrer(vu: boolean, albums: number | null): boolean {
  return !vu && albums === 0;
}

export const ETAPES: { titre: Cle; texte: Cle; dessin: ReactNode }[] = [
  {
    titre: "tuto.photos.titre",
    texte: "tuto.photos.texte",
    dessin: (
      <>
        {[0, 1, 2, 3, 4, 5].map((i) => {
          const x = 30 + (i % 3) * 62;
          const y = 14 + Math.floor(i / 3) * 62;
          const choisie = i === 0 || i === 2 || i === 4;
          return (
            <g key={i}>
              <rect x={x} y={y} width="56" height="56" className={choisie ? "photo" : "vide"} />
              {choisie && (
                <>
                  <circle cx={x + 44} cy={y + 44} r="8" className="marque" />
                  <path d={`m${x + 40} ${y + 44} 3 3 5-6`} className="coche" />
                </>
              )}
            </g>
          );
        })}
      </>
    ),
  },
  {
    titre: "tuto.album.titre",
    texte: "tuto.album.texte",
    dessin: (
      <>
        <rect x="16" y="22" width="208" height="104" className="page" />
        <rect x="26" y="32" width="84" height="84" className="photo" />
        <rect x="130" y="32" width="84" height="38" className="photo" />
        <rect x="130" y="76" width="39" height="40" className="photo" />
        <rect x="175" y="76" width="39" height="40" className="photo" />
        <path d="M120 22v104" className="pli" />
      </>
    ),
  },
  {
    titre: "tuto.retouche.titre",
    texte: "tuto.retouche.texte",
    dessin: (
      <>
        <rect x="16" y="22" width="208" height="104" className="page" />
        <rect x="26" y="32" width="84" height="84" className="photo" />
        <rect x="130" y="32" width="84" height="84" className="photo" />
        <path d="M120 22v104" className="pli" />
        <rect x="130" y="32" width="84" height="84" className="choisie" />
        <circle cx="172" cy="74" r="14" className="doigt" />
      </>
    ),
  },
];

export function TutoIphone({
  relecture = false,
  onFin,
}: {
  /** Ouvert depuis Compte : le dernier bouton referme au lieu de commencer. */
  relecture?: boolean;
  onFin: () => void;
}) {
  const [i, setI] = useState(0);
  const titre = useRef<HTMLHeadingElement>(null);
  // Le titre prend le focus à chaque écran : VoiceOver le lit sans chercher.
  useEffect(() => {
    titre.current?.focus();
  }, [i]);
  const fin = () => {
    noterTutoVu();
    onFin();
  };
  const etape = ETAPES[i];
  const dernier = i === ETAPES.length - 1;
  return (
    <Ecran
      gauche={i > 0 && <Retour vers={t("tuto.precedent")} onRetour={() => setI(i - 1)} />}
      droite={
        <button className="iphone-nav-bouton" onClick={fin}>
          {t(relecture ? "tuto.fermer" : "tuto.passer")}
        </button>
      }
      bas={
        <button className="iphone-cta" onClick={dernier ? fin : () => setI(i + 1)}>
          {t(!dernier ? "tuto.suivant" : relecture ? "tuto.terminer" : "tuto.commencer")}
        </button>
      }
    >
      <div className="iphone-tuto" key={i}>
        <svg viewBox="0 0 240 148" className="iphone-tuto-dessin" aria-hidden="true">
          {etape.dessin}
        </svg>
        <p className="iphone-tuto-compte">{t("iphone.compte", { i: i + 1, n: ETAPES.length })}</p>
        <h1 ref={titre} tabIndex={-1} className="iphone-titre">
          {t(etape.titre)}
        </h1>
        <p>{t(etape.texte)}</p>
      </div>
    </Ecran>
  );
}
