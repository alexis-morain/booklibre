// Les textes, stickers et ornements qu'un iPhone pose sur une planche : les
// choisir, les tenir sous le doigt, les régler.
//
// Aucune règle ici : les gestes sont dans `objetTactile.ts`, les packs et leur
// ordre dans `sticker.ts` et `ornement.ts`, la liste des polices est celle de
// l'ordinateur. Chaque glissement a son bouton dans les réglages.

import { useEffect, useRef, useState, type ReactNode } from "react";
import type { Objet, SpreadGeometry } from "./album";
import {
  policeObjetOctets,
  policesDeFamille,
  polices_installees,
  poserPoliceObjet,
  type PoliceOfferte,
} from "./bridge";
import { ENCRE_LIVRE, ENCRE_ORNEMENT, PASTILLES } from "./couleur";
import { chargerFacesObjet, faceObjetManque, oublierFaceObjet } from "./font";
import { t, type Cle } from "./i18n";
import { AlignGlyph } from "./icons";
import { ListePolices } from "./ListePolices";
import {
  auCorps,
  autrePage,
  caler,
  corpsVoisin,
  finDuGeste,
  grandir,
  motTropLarge,
  pivoter,
  poseDe,
  prises,
  suivre,
  type Prise,
} from "./objetTactile";
import { nomDObjet } from "./ObjetsPlanche";
import * as orn from "./ornement";
import { faceReguliere, nomLisible } from "./police";
import type { Pas } from "./retouche";
import { centre, horsMarge } from "./scene";
import * as stk from "./sticker";
import { nomDuTheme } from "./ThemeChoix";

type Texte = Extract<Objet, { type: "texte" }>;

// ---- choisir quoi ajouter ----

const DESSINS = {
  texte: "M 4 6 H 20 M 12 6 V 20 M 8 20 H 16",
  sticker: "M 12 3 L 14.6 9 L 21 9.6 L 16.2 13.9 L 17.6 20.3 L 12 17 L 6.4 20.3 L 7.8 13.9 L 3 9.6 L 9.4 9 Z",
  ornement: "M 2 12 H 8 M 16 12 H 22 M 12 7 L 17 12 L 12 17 L 7 12 Z",
} as const;

export type Ajout = keyof typeof DESSINS;

export function ChoixAjout({ onChoisir }: { onChoisir: (a: Ajout) => void }) {
  return (
    <ul className="iphone-menu iphone-ajouts">
      {(Object.keys(DESSINS) as Ajout[]).map((a) => (
        <li key={a}>
          <button onClick={() => onChoisir(a)}>
            <svg viewBox="0 0 24 24" width="28" height="28" aria-hidden="true">
              <path d={DESSINS[a]} fill="none" stroke="currentColor" strokeWidth="1.6" />
            </svg>
            <span>
              {t(`objet.${a}`)}
              <small>{t(`retouche.ajouter.${a}.note`)}</small>
            </span>
          </button>
        </li>
      ))}
    </ul>
  );
}

// ---- les dessins ----

type Vue = { cle: string; nom: string; rapport: number; pack: string; id: string; dessin: ReactNode };

const deSticker = (s: stk.Sticker): Vue => ({
  cle: `${s.pack}/${s.id}`,
  nom: stk.titre(s),
  rapport: stk.rapport(s.dessin),
  pack: s.pack,
  id: s.id,
  dessin: (
    <svg viewBox={stk.attributViewBox(s.dessin)} aria-hidden="true">
      {s.dessin.chemins.map((c, i) => (
        <path key={i} d={orn.attributD(c)} fill={c.fill} fillRule={c.evenodd ? "evenodd" : "nonzero"} />
      ))}
    </svg>
  ),
});

const dOrnement = (o: orn.Ornement): Vue => ({
  cle: o.id,
  nom: orn.titre(o),
  rapport: orn.rapport(o.dessin),
  pack: orn.PACK_INTERNE,
  id: o.id,
  dessin: (
    <svg viewBox={orn.attributViewBox(o.dessin)} aria-hidden="true">
      {o.dessin.chemins.map((c, i) => (
        <path key={i} d={orn.attributD(c)} fill="currentColor" fillRule={c.evenodd ? "evenodd" : "nonzero"} />
      ))}
    </svg>
  ),
});

export function GrilleDessins({
  genre,
  themeId,
  onPoser,
}: {
  genre: "sticker" | "ornement";
  themeId?: string;
  onPoser: (pack: string, id: string, rapport: number) => void;
}) {
  // Le pack de stickers arrive après le premier rendu.
  stk.useStickers();
  const lesStickers = genre === "sticker" ? stk.groupes(themeId) : [];
  const avecTheme = lesStickers.some((g) => g.cle === "theme");
  const groupes: { nom: string; vues: Vue[] }[] =
    genre === "sticker"
      ? lesStickers.map((g) => ({
          nom:
            g.cle === "theme" && g.theme
              ? t("sticker.groupe.theme", { nom: nomDuTheme(g.theme) })
              : t(avecTheme ? "decor.groupe.autres" : "decor.groupe.stickers"),
          vues: g.stickers.map(deSticker),
        }))
      : orn.parFamille().map(([f, dedans]) => ({ nom: orn.titreDeFamille(f), vues: dedans.map(dOrnement) }));
  if (groupes.length === 0) return <p>{t(genre === "sticker" ? "sticker.vide" : "ornement.vide")}</p>;
  return (
    <>
      {groupes.map((g) => (
        <section key={g.nom} className="iphone-dessins" aria-label={g.nom}>
          {/* Un seul groupe : le titre de la feuille le dit déjà. */}
          {groupes.length > 1 && <h3>{g.nom}</h3>}
          <ul className={genre}>
            {g.vues.map((v) => (
              <li key={v.cle}>
                <button aria-label={v.nom} onClick={() => onPoser(v.pack, v.id, v.rapport)}>
                  {v.dessin}
                </button>
              </li>
            ))}
          </ul>
        </section>
      ))}
    </>
  );
}

// ---- sous le doigt ----

/** En deçà, on touche ; au-delà, on glisse. */
const SEUIL = 5;

/** L'ajout choisi, son contour et ses prises, par-dessus la planche. Le geste
 *  montre un brouillon, et ne vaut un pas d'annulation qu'au lever. */
export function CalqueTactile({
  objet,
  vu,
  geom,
  mm,
  gaucheInterdite,
  onBrouillon,
  onFini,
  onToucher,
}: {
  objet: Objet;
  /** Celui que la planche montre : le brouillon pendant un geste. */
  vu: Objet;
  geom: SpreadGeometry;
  mm: number;
  gaucheInterdite: boolean;
  onBrouillon: (o: Objet | null) => void;
  onFini: (o: Objet, mode: Prise["mode"]) => void;
  onToucher: () => void;
}) {
  const calque = useRef<HTMLDivElement>(null);
  const corps = useRef<HTMLButtonElement>(null);
  const geste = useRef<{ id: number; prise: Prise; x: number; y: number; dernier: Objet | null } | null>(null);
  const [mode, setMode] = useState<Prise["mode"] | null>(null);
  // Le clic qui suit un glissement n'est pas un toucher.
  const glisse = useRef(false);

  useEffect(() => corps.current?.focus({ preventScroll: true }), []);

  const lacher = () => {
    geste.current = null;
    setMode(null);
    onBrouillon(null);
  };
  useEffect(() => {
    const arret = () => geste.current && lacher();
    document.addEventListener("visibilitychange", arret);
    window.addEventListener("resize", arret);
    return () => {
      document.removeEventListener("visibilitychange", arret);
      window.removeEventListener("resize", arret);
    };
  });

  const saisir = (m: Prise["mode"], coin: number) => (ev: React.PointerEvent) => {
    if (!ev.isPrimary || (ev.pointerType === "mouse" && ev.button !== 0)) return;
    const b = calque.current!.getBoundingClientRect();
    const c = centre(poseDe(objet, geom).rect);
    ev.currentTarget.setPointerCapture(ev.pointerId);
    glisse.current = false;
    geste.current = {
      id: ev.pointerId,
      x: ev.clientX,
      y: ev.clientY,
      dernier: null,
      prise: {
        mode: m,
        coin,
        objet,
        geom,
        gaucheInterdite,
        centre: { x: b.left + c.x * mm, y: b.top + c.y * mm },
        depart: { x: ev.clientX, y: ev.clientY },
      },
    };
  };
  const bouger = (ev: React.PointerEvent) => {
    const g = geste.current;
    if (!g || g.id !== ev.pointerId) return;
    const [dx, dy] = [ev.clientX - g.x, ev.clientY - g.y];
    if (!g.dernier && Math.hypot(dx, dy) < SEUIL) return;
    glisse.current = true;
    const k = g.prise.mode === "tourner" ? 1 : 1 / mm;
    g.dernier = suivre(g.prise, { x: dx * k, y: dy * k });
    setMode(g.prise.mode);
    onBrouillon(g.dernier);
  };
  const lever = (ev: React.PointerEvent) => {
    const g = geste.current;
    if (!g || g.id !== ev.pointerId) return;
    const fin = g.dernier && finDuGeste(objet, g.dernier);
    lacher();
    if (fin) onFini(fin, g.prise.mode);
  };
  const doigt = (m: Prise["mode"], coin = -1) => ({
    onPointerDown: saisir(m, coin),
    onPointerMove: bouger,
    onPointerUp: lever,
    onPointerCancel: lacher,
    onContextMenu: (ev: React.MouseEvent) => ev.preventDefault(),
  });

  const { rect, angle } = poseDe(vu, geom);
  return (
    <div ref={calque} className={"iphone-calque" + (mode ? " geste" : "")}>
      <button
        ref={corps}
        className="iphone-calque-objet"
        style={{
          left: rect.x * mm,
          top: rect.y * mm,
          width: rect.w * mm,
          height: rect.h * mm,
          transform: angle ? `rotate(${-angle}deg)` : undefined,
        }}
        aria-label={t("retouche.action.nom", {
          verbe: t(objet.type === "texte" ? "retouche.modifier" : "ajout.reglages"),
          nom: nomDObjet(objet),
        })}
        onClick={() => !glisse.current && onToucher()}
        {...doigt("deplacer")}
      />
      {/* Les réglages font les mêmes gestes : VoiceOver ne voit pas les prises. */}
      {prises({ rect, angle }, mm, geom, objet.type === "texte" ? "texte" : "dessin").map((p) => (
        <span
          key={p.mode + (p.mode === "elargir" ? p.coin : "")}
          className={`iphone-prise ${p.mode}`}
          aria-hidden="true"
          style={{ left: p.x, top: p.y }}
          {...doigt(p.mode, p.coin)}
        >
          {p.mode === "tourner" && (
            <svg viewBox="0 0 24 24" width="14" height="14">
              <path d="M 19 12 A 7 7 0 1 1 15 5.7 M 15 1.5 V 6.2 H 10.5" fill="none" stroke="currentColor" strokeWidth="2.4" />
            </svg>
          )}
        </span>
      ))}
    </div>
  );
}

/** Ce qui mérite d'être dit d'un ajout avant l'impression. */
export function alerteDAjout(o: Objet, g: SpreadGeometry): string | null {
  if (o.type === "texte" && o.police && faceObjetManque(o.police.fichier)) return t("objet.police.manque");
  if (o.type === "texte" && motTropLarge(o)) return t("objet.trop.large");
  const { rect, angle } = poseDe(o, g);
  return horsMarge(rect, angle, g) ? t("objet.marge") : null;
}

// ---- les réglages ----

type Bouton = { nom: string; signe: ReactNode; vers: Objet | null; pas: Pas };

function Rangee({ nom, valeur, children }: { nom: string; valeur?: string; children: ReactNode }) {
  return (
    <div className="iphone-reglage" role="group" aria-label={nom}>
      <p>
        {nom}
        {valeur && <span className="iphone-doux">{valeur}</span>}
      </p>
      <div>{children}</div>
    </div>
  );
}

const COTES = ["gauche", "centre", "droite"] as const;
/** Un appui sur une flèche, en millimètres. */
const PAS_MM = 5;

export function ReglagesObjet({
  objet,
  geom,
  gaucheInterdite,
  onChanger,
  onPolice,
}: {
  objet: Exclude<Objet, { type: "carte" }>;
  geom: SpreadGeometry;
  gaucheInterdite: boolean;
  onChanger: (pas: Pas, o: Objet) => void;
  onPolice: () => void;
}) {
  const o = objet;
  const bouton = (b: Bouton) => (
    <button
      key={b.nom}
      aria-label={b.nom}
      disabled={!b.vers || finDuGeste(o, b.vers) === null && !(o.type === "texte" && (b.vers as Texte).taille_pt !== o.taille_pt)}
      onClick={() => b.vers && onChanger(b.pas, b.vers)}
    >
      {b.signe}
    </button>
  );
  const corps = (sens: 1 | -1) => {
    if (o.type !== "texte") return grandir(o, sens === 1 ? 1.2 : 1 / 1.2, geom);
    const pt = corpsVoisin(o.taille_pt, sens);
    return pt === null ? null : auCorps(o, pt, geom);
  };
  const large = (sens: 1 | -1) =>
    suivre(
      {
        mode: "elargir",
        coin: 2,
        objet: o,
        geom,
        gaucheInterdite,
        centre: { x: 0, y: 0 },
        depart: { x: 0, y: 0 },
      },
      versAxe(o.angle ?? 0, sens * PAS_MM * 2),
    );
  const pousser = (x: number, y: number) =>
    suivre(
      { mode: "deplacer", coin: -1, objet: o, geom, gaucheInterdite, centre: { x: 0, y: 0 }, depart: { x: 0, y: 0 } },
      { x: x * PAS_MM, y: y * PAS_MM },
    );
  const couleur = o.type === "sticker" ? undefined : o.couleur?.toLowerCase();
  const pastille = PASTILLES.find((p) => (p.hex ?? undefined) === couleur);
  const defaut = o.type === "texte" ? ENCRE_LIVRE : ENCRE_ORNEMENT;
  // Sans couleur, un ornement est noir : une seule pastille le dit.
  const offertes = PASTILLES.filter((p) => o.type === "texte" || p.cle !== "noir");
  const nomDe = (p: (typeof PASTILLES)[number]) =>
    t(`objet.couleur.${p.hex === null && o.type !== "texte" ? "noir" : p.cle}` as Cle);
  return (
    <div className="iphone-reglages">
      <Rangee
        nom={t("ajout.taille")}
        valeur={o.type === "texte" ? t("ajout.taille.pt", { n: Math.round(o.taille_pt * 10) / 10 }) : undefined}
      >
        {bouton({ nom: t("ajout.plus.petit"), signe: <Signe d="M 5 12 H 19" />, vers: corps(-1), pas: "tailleObjet" })}
        {bouton({ nom: t("ajout.plus.grand"), signe: <Signe d="M 5 12 H 19 M 12 5 V 19" />, vers: corps(1), pas: "tailleObjet" })}
      </Rangee>
      {o.type === "texte" && (
        <>
          <Rangee nom={t("objet.alignement")}>
            {COTES.map((c) => (
              <button
                key={c}
                aria-label={t(`objet.alignement.${c}`)}
                aria-pressed={(o.alignement ?? "gauche") === c}
                onClick={() => (o.alignement ?? "gauche") !== c && onChanger("reglerObjet", { ...o, alignement: c })}
              >
                <AlignGlyph cote={c} />
              </button>
            ))}
          </Rangee>
          <Rangee nom={t("ajout.police")}>
            <button className="large" onClick={onPolice}>
              {o.police ? nomLisible(o.police) : t("objet.police.livre")}
              <Signe d="M 9 5 L 16 12 L 9 19" />
            </button>
          </Rangee>
        </>
      )}
      {o.type !== "sticker" && (
        <Rangee nom={t("objet.couleur")} valeur={pastille ? nomDe(pastille) : t("objet.couleur.autre")}>
          <span className="iphone-pastilles">
            {offertes.map((p) => (
              <button
                key={p.cle}
                aria-label={nomDe(p)}
                aria-pressed={p === pastille}
                onClick={() => {
                  if (p === pastille) return;
                  const { couleur: _, ...sans } = o;
                  onChanger("reglerObjet", p.hex === null ? sans : { ...o, couleur: p.hex });
                }}
              >
                <span style={{ background: p.hex ?? defaut }} />
              </button>
            ))}
          </span>
        </Rangee>
      )}
      {o.type === "texte" && (
        <Rangee nom={t("ajout.largeur")}>
          {bouton({ nom: t("ajout.moins.large"), signe: <Signe d="M 2 12 H 9 M 6 8 L 10 12 L 6 16 M 22 12 H 15 M 18 8 L 14 12 L 18 16" />, vers: large(-1), pas: "tailleObjet" })}
          {bouton({ nom: t("ajout.plus.large"), signe: <Signe d="M 3 12 H 21 M 7 8 L 3 12 L 7 16 M 17 8 L 21 12 L 17 16" />, vers: large(1), pas: "tailleObjet" })}
        </Rangee>
      )}
      <Rangee nom={t("ajout.angle")} valeur={t("ajout.degres", { n: Math.round(o.angle ?? 0) })}>
        {bouton({ nom: t("ajout.tourner.gauche"), signe: <Signe d="M 5 12 A 7 7 0 1 0 9 5.7 M 9 1.5 V 6.2 H 13.5" />, vers: pivoter(o, 1, geom), pas: "tournerObjet" })}
        {bouton({ nom: t("ajout.tourner.droite"), signe: <Signe d="M 19 12 A 7 7 0 1 1 15 5.7 M 15 1.5 V 6.2 H 10.5" />, vers: pivoter(o, -1, geom), pas: "tournerObjet" })}
      </Rangee>
      <Rangee nom={t("ajout.position")}>
        {bouton({ nom: t("ajout.vers.gauche"), signe: <Signe d="M 20 12 H 4 M 10 6 L 4 12 L 10 18" />, vers: pousser(-1, 0), pas: "deplacerObjet" })}
        {bouton({ nom: t("ajout.vers.droite"), signe: <Signe d="M 4 12 H 20 M 14 6 L 20 12 L 14 18" />, vers: pousser(1, 0), pas: "deplacerObjet" })}
        {bouton({ nom: t("ajout.vers.haut"), signe: <Signe d="M 12 20 V 4 M 6 10 L 12 4 L 18 10" />, vers: pousser(0, -1), pas: "deplacerObjet" })}
        {bouton({ nom: t("ajout.vers.bas"), signe: <Signe d="M 12 4 V 20 M 6 14 L 12 20 L 18 14" />, vers: pousser(0, 1), pas: "deplacerObjet" })}
      </Rangee>
      {!gaucheInterdite && (
        <button className="iphone-second" onClick={() => onChanger("deplacerObjet", autrePage(o, geom))}>
          {t("ajout.autre.page")}
        </button>
      )}
    </div>
  );
}

/** Une longueur le long d'un objet tourné, en repère d'écran. */
const versAxe = (angle: number, l: number) => {
  const a = (-angle * Math.PI) / 180;
  return { x: Math.cos(a) * l, y: Math.sin(a) * l };
};

const Signe = ({ d }: { d: string }) => (
  <svg viewBox="0 0 24 24" width="22" height="22" aria-hidden="true">
    <path d={d} fill="none" stroke="currentColor" strokeWidth="1.8" />
  </svg>
);

/** La police d'un texte, dans la liste de l'ordinateur : les faces que le
 *  moteur sait embarquer dans le PDF, et la raison du refus pour les autres. */
export function PoliceObjet({
  objet,
  geom,
  onChanger,
}: {
  objet: Texte;
  geom: SpreadGeometry;
  onChanger: (o: Objet) => void;
}) {
  const [polices, setPolices] = useState<PoliceOfferte[] | null>(null);
  const [filtre, setFiltre] = useState("");
  const [panne, setPanne] = useState(false);
  const vivant = useRef(true);
  useEffect(() => {
    vivant.current = true;
    polices_installees().then(
      (p) => vivant.current && setPolices(p),
      () => vivant.current && setPolices([]),
    );
    return () => {
      vivant.current = false;
    };
  }, []);
  // Deux choix de suite : seul le dernier se pose.
  const tour = useRef(0);
  const poser = async (choisir: () => Promise<PoliceOfferte | null>) => {
    const moi = ++tour.current;
    setPanne(false);
    try {
      const face = await choisir();
      if (!face) throw new Error("sans face");
      const police = await poserPoliceObjet(face.rang);
      if (faceObjetManque(police.fichier)) oublierFaceObjet(police.fichier);
      // La boîte suit ses lignes : elles se mesurent dans la face neuve.
      await chargerFacesObjet([police.fichier], policeObjetOctets);
      if (vivant.current && moi === tour.current && objet.police?.fichier !== police.fichier)
        onChanger(caler({ ...objet, police }, geom));
    } catch {
      if (vivant.current && moi === tour.current) setPanne(true);
    }
  };
  if (!polices) return <p className="iphone-doux">{t("ajout.police.attente")}</p>;
  const sienne = polices.find((p) => p.postscript === objet.police?.postscript);
  return (
    <div className="iphone-polices">
      {panne && (
        <p role="alert" className="iphone-texte-trop">
          {t("ajout.police.panne")}
        </p>
      )}
      <ListePolices
        polices={polices}
        projet={{
          libelle: t("objet.police.livre"),
          note: t("objet.police.livre.note"),
          choisi: !objet.police,
          onChoisir: () => {
            tour.current++;
            if (!objet.police) return;
            const { police: _, ...sans } = objet;
            onChanger(caler(sans, geom));
          },
        }}
        estChoisie={(p, genre) =>
          !!objet.police &&
          (genre === "voix" ? p.famille === sienne?.famille : p.postscript === objet.police.postscript)
        }
        onVoix={(p) => void poser(async () => faceReguliere(await policesDeFamille(p.famille)))}
        onFace={(p) => void poser(async () => p)}
        filtre={filtre}
        onFiltre={setFiltre}
      />
    </div>
  );
}
