// Écrire un texte du livre sur iPhone (i4c, maquette 5a) : la page au-dessus,
// le champ du système au-dessus du clavier, dans la police du livre. La place
// est mesurée (`textes.ts`) : rien n'est coupé sans que la personne le demande.

import {
  useDeferredValue,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type CSSProperties,
  type ReactNode,
} from "react";
import { spreadGeometry, textAnchor, type Album, type Rect } from "./album";
import { policeAbsents, type Printer } from "./bridge";
import { ApercuPremiere, ApercuQuatrieme } from "./CouvertureApercu";
import { faceObjetManque, familleObjet, famillesLegendes, measureMm, pile, substituer } from "./font";
import { t } from "./i18n";
import { Ecran } from "./IphoneView";
import { couperAuMilieu } from "./retouche";
import { sceneOf } from "./scene";
import { SceneCanvas } from "./SceneCanvas";
import {
  aEcrire,
  conclure,
  ecrireTexte,
  emprises,
  faceImprimee,
  faireTenir,
  imprimer,
  juger,
  jugerSignes,
  lireTexte,
  nettoyer,
  placeDe,
  relireBrouillon,
  retenirBrouillon,
  surPlusieursLignes,
  type Cible,
  type Connus,
  type Face,
} from "./textes";

/** La face d'une police de l'album, tant que son fichier est là. */
const familleDe = (p: Album["police_titres"]) =>
  p && !faceObjetManque(p.fichier) ? familleObjet(p) : undefined;

export function faceDe(album: Album, profil: Printer | null): Face {
  const [planche, legendes] = famillesLegendes(album);
  return {
    mesure: measureMm,
    titres: familleDe(album.police_titres),
    planche,
    legendes,
    quatrieme: familleDe(album.cover?.back_police),
    sur: profil?.safe_mm ?? 0,
  };
}

/** L'écran au-dessus du clavier : iOS le pose sur la page sans la réduire, et
 *  seule cette fenêtre-là dit ce qu'il en reste. */
export function useAuDessusDuClavier(): CSSProperties {
  const [vue, setVue] = useState<{ top: number; height: number } | null>(null);
  useLayoutEffect(() => {
    const v = window.visualViewport;
    if (!v) return;
    const lire = () => setVue({ top: v.offsetTop, height: v.height });
    lire();
    v.addEventListener("resize", lire);
    v.addEventListener("scroll", lire);
    return () => {
      v.removeEventListener("resize", lire);
      v.removeEventListener("scroll", lire);
    };
  }, []);
  if (!vue) return { top: 0, height: "100%" };
  // Clavier sorti, la barre d'accueil est dessous : sa marge ne sert plus.
  const clavier = vue.height < window.innerHeight - 100;
  return { ...vue, "--vue": `${vue.height}px`, "--sous": clavier ? "0px" : undefined } as CSSProperties;
}

export function TexteView({
  album,
  cle,
  cible,
  profil,
  onAnnuler,
  onEcrire,
  onStyle,
}: {
  album: Album;
  /** L'album, pour que la frappe reprise soit la sienne. */
  cle: string;
  cible: Cible;
  profil: Printer | null;
  onAnnuler: () => void;
  onEcrire: (texte: string) => void;
  /** La taille et la police des légendes ; la frappe attend son retour. */
  onStyle?: () => void;
}) {
  const depart = lireTexte(album, cible);
  const [texte, setTexte] = useState(() => relireBrouillon(cle, album, cible) ?? depart);
  const champ = useRef<HTMLTextAreaElement>(null);
  // Ce que la police du livre ne sait pas écrire s'imprime « ? » : le moteur le
  // dit de chaque signe nouveau, et la place se mesure sur ce qu'il imprimera.
  const [connus, setConnus] = useState<Connus>(() => new Map());
  useEffect(() => {
    let vivant = true;
    jugerSignes(album, cible, texte, connus, policeAbsents)?.then(
      (c) => vivant && setConnus(c),
      () => {},
    );
    return () => {
      vivant = false;
    };
  }, [album, texte, connus]);
  const absents = [...new Set(texte)].filter((c) => connus.get(c));
  const nue = useMemo(() => faceDe(album, profil), [album, profil]);
  const face = useMemo(() => faceImprimee(nue, connus), [nue, connus]);
  const v = useMemo(() => juger(album, cible, texte, face), [album, cible, texte, face]);
  const inchange = texte === depart;
  const vide = nettoyer(cible, texte) === "";
  const sansTitre = cible.quoi === "titre" && vide;
  const pret = inchange || (v.tient && !sansTitre);
  const cadre = useAuDessusDuClavier();

  const changer = (s: string) => {
    setTexte(s);
    retenirBrouillon(cle, album, cible, s === depart ? null : s);
  };
  // Ce qu'un « OK » en attente du moteur doit retrouver : le même texte, sur un
  // écran encore ouvert.
  const enCours = useRef<string | null>(null);
  enCours.current = texte;
  useEffect(
    () => () => {
      enCours.current = null;
    },
    [],
  );
  const conclut = useRef(false);
  const finir = async () => {
    if (!pret || conclut.current) return;
    if (inchange) {
      retenirBrouillon(cle, album, cible, null);
      onAnnuler();
      return;
    }
    conclut.current = true;
    const fin = await conclure(album, cible, texte, nue, connus, policeAbsents).catch(() => ({
      connus,
      ecrit: aEcrire(album, cible, texte, face),
    }));
    conclut.current = false;
    if (enCours.current !== texte) return;
    if (fin.ecrit === null) {
      setConnus(fin.connus);
      return;
    }
    enCours.current = null;
    retenirBrouillon(cle, album, cible, null);
    onEcrire(fin.ecrit);
  };

  // Le clavier ne monte que si le champ prend le focus dans le geste même qui
  // ouvre l'écran : avant la peinture, donc, pas après.
  useLayoutEffect(() => {
    const el = champ.current;
    if (!el) return;
    el.focus({ preventScroll: true });
    el.setSelectionRange(el.value.length, el.value.length);
  }, []);
  // Le champ grandit avec son texte ; la feuille de style le borne.
  useLayoutEffect(() => {
    const el = champ.current;
    if (!el) return;
    el.style.height = "auto";
    el.style.height = `${el.scrollHeight + 2}px`;
  }, [texte, cadre.height]);

  const vu = useDeferredValue(texte);
  const essai = useMemo(
    () => ecrireTexte(album, cible, imprimer(connus, aEcrire(album, cible, vu, face))),
    [album, cible, vu, face, connus],
  );
  const mention =
    cible.quoi === "legende" ? album.spreads[cible.planche]?.slots[cible.cell]?.mention : undefined;
  const famille =
    cible.quoi === "titre"
      ? face.titres
      : cible.quoi === "chapitre"
        ? face.planche
        : cible.quoi === "legende"
          ? face.legendes
          : cible.quoi === "quatrieme"
            ? face.quatrieme
            : undefined;
  const nom = t(`texte.${cible.quoi}`);
  const fenetre = useMemo(() => cadreDe(album, cible), [album, cible]);

  return (
    <div className="iphone-texte" style={cadre} role="group" aria-label={nom}>
      <Ecran
        gauche={
          <button
            className="iphone-nav-bouton"
            onClick={() => {
              retenirBrouillon(cle, album, cible, null);
              onAnnuler();
            }}
          >
            {t("iphone.annuler")}
          </button>
        }
        titre={cible.quoi === "page" ? t("couv.texte") : nom}
        droite={
          <button className="iphone-nav-bouton iphone-nav-ok" disabled={!pret} onClick={finir}>
            {t("retouche.ok")}
          </button>
        }
        bas={
          <>
            <div className="iphone-texte-tete">
              <label className={`iphone-texte-ou${v.tient ? "" : " trop"}`} htmlFor="iphone-texte-champ">
                {cible.quoi === "legende"
                  ? t("texte.legende.ou", { n: cible.cell + 1, planche: cible.planche + 1 })
                  : cible.quoi === "chapitre"
                    ? t("texte.chapitre.ou", { planche: cible.planche + 1 })
                    : t(`texte.${cible.quoi}.ou`)}
              </label>
              {onStyle && (
                <button className="iphone-texte-style" onClick={onStyle}>
                  {t("legendes.style.bouton")}
                </button>
              )}
            </div>
            <textarea
              id="iphone-texte-champ"
              ref={champ}
              className={surPlusieursLignes(cible) ? "long" : undefined}
              dir="auto"
              aria-label={nom}
              rows={1}
              value={texte}
              style={{ fontFamily: pile(famille) }}
              enterKeyHint={surPlusieursLignes(cible) ? "enter" : "done"}
              autoCapitalize="sentences"
              aria-describedby="iphone-texte-place"
              aria-invalid={!pret || undefined}
              onChange={(e) => changer(e.target.value)}
              onKeyDown={(e) => {
                // La touche qui valide un mot proposé n'est pas « OK ».
                if (e.key !== "Enter" || e.nativeEvent.isComposing || surPlusieursLignes(cible)) return;
                e.preventDefault();
                finir();
              }}
            />
            <div id="iphone-texte-place" className="iphone-texte-place">
              {!v.tient ? (
                <p className="iphone-texte-trop">
                  {t(surPlusieursLignes(cible) ? "texte.trop.page" : "texte.trop", {
                    dehors: couperAuMilieu(v.dehors.trim().replace(/\s+/g, " "), 40),
                  })}
                </p>
              ) : sansTitre ? (
                <p className="iphone-texte-trop">{t("texte.titre.vide")}</p>
              ) : (
                v.reste !== null && (
                  <p className="iphone-doux">
                    {vide
                      ? t("texte.place", { n: v.reste })
                      : v.reste < 2
                        ? t("texte.reste.zero")
                        : t("texte.reste", { n: v.reste })}
                  </p>
                )
              )}
              {mention && !vide && !nettoyer(cible, texte).endsWith(mention) && (
                <p className="iphone-doux">{t("texte.mention", { mention })}</p>
              )}
              {absents.length > 0 && (
                <p className="iphone-texte-trop">
                  {t("texte.absents", { signes: absents.slice(0, 6).join(" ") })}
                </p>
              )}
            </div>
            {!v.tient && (
              <button
                className="iphone-secondaire"
                onClick={() => {
                  changer(faireTenir(album, cible, texte, face));
                  champ.current?.focus({ preventScroll: true });
                }}
              >
                {t("texte.garder")}
              </button>
            )}
            {/* Le changement d'état se dit ; chaque lettre, non. */}
            <div role="status" className="sr-seul">
              {!v.tient ? t("texte.trop.dit") : ""}
            </div>
          </>
        }
      >
        <Contenir rapport={fenetre.w / fenetre.h}>
          {(largeur) =>
            cible.quoi === "titre" || cible.quoi === "sousTitre" ? (
              <ApercuPremiere album={essai} face={face} />
            ) : cible.quoi === "quatrieme" ? (
              <ApercuQuatrieme album={essai} face={face} />
            ) : (
              <ApercuPlanche
                album={essai}
                planche={"planche" in cible ? cible.planche : 0}
                cell={cible.quoi === "legende" ? cible.cell : undefined}
                fenetre={fenetre}
                largeur={largeur}
                face={face}
              />
            )
          }
        </Contenir>
      </Ecran>
    </div>
  );
}

/** Ce que l'aperçu cadre : la couverture entière, la page du texte, ou le bas
 *  de la photo d'assez près pour lire sa légende. En millimètres de planche. */
function cadreDe(album: Album, c: Cible): Rect {
  if (c.quoi === "titre" || c.quoi === "sousTitre" || c.quoi === "quatrieme")
    return { x: 0, y: 0, ...album.trim_mm };
  const g = spreadGeometry(album);
  if (c.quoi === "page")
    return { x: textAnchor(g).x < g.w / 2 ? 0 : g.w / 2, y: 0, w: g.w / 2, h: g.h };
  const place = placeDe(album, c);
  if (!place) return { x: 0, y: 0, w: g.w, h: g.h };
  const w = Math.min(g.w, Math.max(place.w + 16, g.w * 0.28));
  const h = Math.min(g.h, w * 0.6);
  const dans = (v: number, max: number) => Math.max(0, Math.min(v, max));
  return { x: dans(place.x - 8, g.w - w), y: dans(place.y + 6 - h, g.h - h), w, h };
}

/** Le plus grand cadre de ce rapport qui tient dans la place laissée. */
export function Contenir({
  rapport,
  children,
}: {
  rapport: number;
  children: (largeur: number) => ReactNode;
}) {
  const boite = useRef<HTMLDivElement>(null);
  const [largeur, setLargeur] = useState(0);
  useLayoutEffect(() => {
    const el = boite.current;
    if (!el) return;
    const mesurer = () => setLargeur(Math.floor(Math.min(el.clientWidth, el.clientHeight * rapport)));
    mesurer();
    const ro = new ResizeObserver(mesurer);
    ro.observe(el);
    return () => ro.disconnect();
  }, [rapport]);
  return (
    <div ref={boite} className="iphone-texte-vue" aria-hidden="true">
      {/* En dessous, on n'y lit plus rien : la place est au champ. */}
      {largeur >= 60 && (
        <div className="iphone-texte-page" style={{ width: largeur, height: largeur / rapport }}>
          {children(largeur)}
        </div>
      )}
    </div>
  );
}

export function ApercuPlanche({
  album,
  planche,
  cell,
  fenetre,
  largeur,
  face,
}: {
  album: Album;
  planche: number;
  /** La photo dont on écrit la légende : son contour se montre. */
  cell?: number;
  fenetre: Rect;
  largeur: number;
  face: Face;
}) {
  const canvas = useRef<HTMLCanvasElement | null>(null);
  const geom = useMemo(() => spreadGeometry(album), [album]);
  const spread = album.spreads[planche];
  const scene = useMemo(
    () => substituer(sceneOf(spread, geom, measureMm, face.planche, face.legendes)),
    [spread, geom, face.planche, face.legendes],
  );
  const r = cell === undefined ? null : emprises(album, planche, geom)[cell];
  const mm = largeur / fenetre.w;
  return (
    <div
      className="iphone-texte-planche"
      style={{ left: -fenetre.x * mm, top: -fenetre.y * mm }}
    >
      <SceneCanvas scene={scene} geom={geom} mm={mm} fidele canvasRef={canvas} />
      <span className="iphone-retouche-pli" />
      {r && (
        <span
          className="iphone-texte-case"
          style={{ left: r.x * mm, top: r.y * mm, width: r.w * mm, height: r.h * mm }}
        />
      )}
    </div>
  );
}

/** La légende qu'on règle, de près et telle qu'elle s'imprimera, phrase en
 *  cours comprise. Rien quand la planche n'en a pas. */
export function ApercuLegende({
  album,
  cle,
  cible,
  profil,
}: {
  album: Album;
  cle: string;
  cible: Cible | null;
  profil: Printer | null;
}) {
  const face = useMemo(() => faceDe(album, profil), [album, profil]);
  const essai = useMemo(() => {
    const brouillon = cible && relireBrouillon(cle, album, cible);
    return brouillon ? ecrireTexte(album, cible, aEcrire(album, cible, brouillon, face)) : album;
  }, [album, cle, cible, face]);
  if (!cible || !("planche" in cible) || !lireTexte(essai, cible)) return null;
  // De près, et à la même échelle pour les trois tailles : la différence se voit.
  const g = spreadGeometry(essai);
  const place = placeDe(essai, cible);
  if (!place) return null;
  const [w, h] = [Math.min(64, g.w), 22];
  const dans = (v: number, max: number) => Math.max(0, Math.min(v, max));
  const fenetre = { x: dans(place.x - 4, g.w - w), y: dans(place.y + 10 - h, g.h - h), w, h };
  return (
    <div className="iphone-apercu-legende">
      <Contenir rapport={fenetre.w / fenetre.h}>
        {(largeur) => (
          <ApercuPlanche
            album={essai}
            planche={cible.planche}
            fenetre={fenetre}
            largeur={largeur}
            face={face}
          />
        )}
      </Contenir>
    </div>
  );
}
