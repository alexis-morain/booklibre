// La retouche au doigt (i4b, maquettes 4a à 4e et 6b). Toucher choisit une
// photo, un outil agit : rien n'agit sans que son nom soit écrit.
//
// Aucune règle d'édition ici : chaque geste est un appel à `edits.ts`, la
// même fonction que l'ordinateur, et passe par le même historique.

import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type CSSProperties,
  type ReactNode,
} from "react";
import { flushSync } from "react-dom";
import {
  carnetsFor,
  GARDE_TEMPLATE,
  slotsFor,
  spreadGeometry,
  titreDuLivre,
  type Album,
  type Objet,
  type Rect,
} from "./album";
import {
  avecCadreDePhoto,
  casesDe,
  emprisesDe,
  deplacerCadre,
  lieuxDe,
  pleinePage,
  reperesDe,
  SANS_REPERES,
  tailleDuCadre,
  tailleMax,
  tailleMin,
  taillerCadre,
  type Cadre,
} from "./cadre";
import { CadreCalque, PAS_MM } from "./CadreCalque";
import { saisirPhoto, type Saisie } from "./saisirPhoto";
import {
  carteInfos,
  gabaritsCompatibles,
  photoFiche,
  reserveClassee,
  type Candidat,
  type FichePhoto,
  type Printer,
} from "./bridge";
import { chapitreDe, chapitres } from "./chapitres";
import { ChoixPhoto, CouvertureCorps } from "./CouvertureRetouche";
import { Dialogue } from "./Dialogue";
import {
  addCarte,
  changeTemplate,
  estPageDeTexte,
  gardesDePose,
  habillerPhoto,
  moveBlocker,
  movePhoto,
  pageDeCarte,
  photoEnPageUne,
  removeObjet,
  removePhoto,
  setObjet,
  setCover,
  setSlotCadre, setSlotVoile,
  setSlotCrop,
  setStyleLegendes,
  swapPhotos,
  templateChoices,
} from "./edits";
import { famillesLegendes, measureMm, substituer } from "./font";
import { choixOfferts, cleDeForme, faceFor, formeDe, styleCarnetDe, type Choix } from "./gabarit";
import { langue, t, type Cle } from "./i18n";
import { IcoAnnuler, IcoRetablir } from "./icons";
import { corpsDuTexte, Ecran } from "./IphoneView";
import { aideRetoucheVue, noterAideRetoucheVue } from "./TutoIphone";
import { badgesDe, phraseDAlerte, useReleve } from "./photos";
import { modeleDe, plancheAOuvrir, poserOuverture, type Sejour } from "./ouverture";
import { FormulaireOuverture } from "./OuvertureView";
import { LigneAction } from "./LigneAction";
import { nomDObjet, ObjetsPlanche } from "./ObjetsPlanche";
import { MiniSpread } from "./PlanchesView";
import { avecCadre, avecPhotoQuatrieme, cadreQuatrieme, sansPhotoQuatrieme } from "./quatrieme";
import { Recadrage } from "./Recadrage";
import {
  alerteDAjout,
  CalqueTactile,
  ChoixAjout,
  GrilleDessins,
  PoliceObjet,
  ReglagesObjet,
  seModifie,
} from "./AjoutsIphone";
import { carteDe, type InfosCarte } from "./carte";
import { CarteIphone } from "./CarteIphone";
import { habitPorte } from "./cadre";
import { HabitIphone } from "./HabitIphone";
import { couvrePresque, ecrireObjet, pageLibre, poseDe, poserDessin } from "./objetTactile";
import { alerteDeCandidat, poser } from "./reserve";
import {
  couperAuMilieu,
  couvertureChangee,
  endroitValide,
  outilDeStyle,
  permuterEntre,
  plancheChangee,
  styleDe,
  surLaCouverture,
  type Endroit,
  type Outil,
  type Pas,
} from "./retouche";
import { largeurCollee, sceneOf, sousLeDoigt } from "./scene";
import { SceneCanvas } from "./SceneCanvas";
import { chapitrePossible, cibleDe, couvertureDe, ecrireTexte, legendePossible, panneauDe } from "./textes";
import { TexteLibreView } from "./TexteLibreView";
import { StyleLegendes } from "./StyleLegendes";
import { StyleTexteCouverture } from "./TexteCouverture";
import { ApercuLegende, faceDe, TexteView } from "./TexteView";
import type { EcrireCarte } from "./useCarte";
import { useVignette } from "./useVignette";

const BANDEAU_MS = 4000;
const APPUI_MS = 450;
/** En deçà, le doigt tremble ; au-delà, il glisse. */
const SEUIL = 10;

/** Les outils où l'on essaie : annuler les laisse ouverts. */
const GARDES: readonly (Outil | null)[] = ["disposition", "allure", "reglages", "police", "carte", "styleLegendes"];

type Bandeau = { texte: string; annulable: boolean; cle: number };

export function RetoucheView({
  album,
  cle,
  endroit: demande,
  sejour,
  profil,
  styleDuTheme,
  passe,
  futur,
  erreur,
  carteVersion,
  onGeste,
  onCarte,
  onAnnuler,
  onRetablir,
  onEndroit,
  onOk,
}: {
  album: Album;
  /** Son dossier : la frappe en cours s'y rattache. */
  cle: string;
  endroit: Endroit;
  /** Le pays que la feuille « Page d'ouverture » annonce. */
  sejour?: Sejour | null;
  profil: Printer | null;
  styleDuTheme?: string | null;
  /** Le geste qu'annuler défait, celui que rétablir refait. */
  passe: Pas | "autre" | null;
  futur: Pas | "autre" | null;
  erreur?: ReactNode;
  /** Change quand les dessins des cartes ont été rechargés. */
  carteVersion: number;
  onGeste: (pas: Pas, edit: (a: Album) => Album) => void;
  /** Régler une carte de cette planche ; rend la carte écrite. */
  onCarte: (planche: number, ...r: Parameters<EcrireCarte>) => ReturnType<EcrireCarte>;
  onAnnuler: () => void;
  onRetablir: () => void;
  onEndroit: (e: Endroit) => void;
  onOk: () => void;
}) {
  const e = endroitValide(album, demande);
  const { planche, cell, outil } = e;
  const spread = album.spreads[planche];
  /** Le texte, le dessin ou la carte choisi. */
  const ajout = e.objet === undefined ? undefined : spread.objets?.[e.objet];
  const geom = useMemo(() => spreadGeometry(album), [album]);
  const releve = useReleve();
  const slot = cell === null ? undefined : spread.slots[cell];

  // Pendant « Permuter », on regarde d'autres planches sans lâcher la photo.
  const [vue, setVue] = useState(planche);
  useEffect(() => setVue(planche), [planche, outil]);
  const montree = outil === "permuter" ? Math.min(vue, album.spreads.length - 1) : planche;

  // ---- le bandeau ----
  const [bandeau, setBandeau] = useState<Bandeau | null>(null);
  const [tenu, setTenu] = useState(false);
  const [aide, setAide] = useState(() => !aideRetoucheVue());
  const dire = useCallback((texte: string, annulable = false) => {
    // Le bouton du bandeau d'avant s'en va avec lui, sans dire qu'il perd le
    // focus : le nouveau bandeau repart de zéro.
    setTenu(false);
    setBandeau((b) => ({ texte, annulable, cle: (b?.cle ?? 0) + 1 }));
  }, []);
  useEffect(() => {
    if (!bandeau || tenu) return;
    const m = window.setTimeout(() => setBandeau(null), BANDEAU_MS);
    return () => window.clearTimeout(m);
  }, [bandeau, tenu]);

  // Sous une feuille, l'écran ne se voit ni ne se lit : le bandeau passe dedans.
  const feuille =
    outil === "disposition" ||
    outil === "plus" ||
    outil === "allure" ||
    outil === "remplacer" ||
    outil === "objets" ||
    outil === "ajouter" ||
    outil === "sticker" ||
    outil === "ornement" ||
    outil === "reglages" ||
    outil === "police" ||
    outil === "styleLegendes" ||
    outil === "photoPremiere" ||
    outil === "photoQuatrieme" ||
    styleDe(outil) !== undefined;
  // VoiceOver tait une zone née remplie : elle est montée avant, au-dessus de
  // l'écran et du recadrage, et ne reçoit la phrase qu'ensuite, une seule fois.
  const [annonce, setAnnonce] = useState<(Bandeau & { dedans: boolean }) | null>(null);
  useEffect(() => setAnnonce(bandeau && { ...bandeau, dedans: feuille }), [bandeau]);
  // La consigne de « Permuter » passe par la même zone (numéro 0, qu'aucun
  // bandeau ne porte) : dans son propre paragraphe, elle naîtrait remplie.
  const consigne = outil === "permuter";
  useEffect(() => {
    if (consigne)
      setAnnonce({ texte: t("retouche.permuter.consigne"), annulable: false, cle: 0, dedans: false });
    else setAnnonce((a) => (a?.cle === 0 ? null : a));
  }, [consigne]);
  const zone = (dedans: boolean) => (
    <div role="status" className="sr-seul">
      {annonce?.dedans === dedans && <span key={annonce.cle}>{annonce.texte}</span>}
    </div>
  );

  const aller = (suite: Partial<Endroit>) => onEndroit({ ...e, ...suite });

  /** Un geste se calcule d'abord : un refus se dit, il ne passe pas inaperçu. */
  const faire = (pas: Pas, edit: (a: Album) => Album, suite: Partial<Endroit>): boolean => {
    const apres = edit(album);
    if (apres === album) {
      dire(t("retouche.refus"));
      return false;
    }
    if (photoEnPageUne(album, apres)) {
      dire(t("page.une.refus"));
      return false;
    }
    if (apres.spreads.length === 0) {
      dire(t("retouche.refus.derniere"));
      return false;
    }
    onGeste(pas, edit);
    if (aide) {
      noterAideRetoucheVue();
      setAide(false);
    }
    // Une planche vidée s'en va : la suivante prend son numéro, il faut le dire.
    const partie = apres.spreads.length < album.spreads.length;
    const otees = pas === "retirer" ? compter(album) - compter(apres) : 1;
    const fait =
      otees > 1 ? t("retouche.fait.retirer.n", { n: otees }) : t(`retouche.fait.${pas}`);
    dire(fait + (partie ? ` ${t("retouche.planche.partie")}` : ""), true);
    aller(suite);
    return true;
  };

  // Annuler montre ce qu'il défait, même si l'on a changé de planche depuis.
  const retour = useRef<{ avant: Album } | null>(null);
  useEffect(() => {
    const r = retour.current;
    if (!r || r.avant === album) return;
    retour.current = null;
    if (couvertureChangee(r.avant, album)) {
      onEndroit({ planche: 0, cell: null, outil: styleDe(outil) ? outil : "couverture" });
      return;
    }
    const vers = plancheChangee(r.avant, album) ?? planche;
    const posesDe = (a: Album) => a.spreads[vers]?.objets?.length ?? 0;
    // Défaire un réglage laisse l'ajout sous le doigt ; en défaire la pose, ou
    // en rendre un, change les rangs.
    const garde = vers === planche && posesDe(r.avant) === posesDe(album);
    const srcDe = (a: Album) => (cell === null ? undefined : a.spreads[vers]?.slots[cell]?.src);
    const memePhoto = vers === planche && srcDe(r.avant) === srcDe(album);
    onEndroit(
      endroitValide(album, {
        planche: vers,
        cell: outil === "styleLegendes" || (outil === "allure" && memePhoto) ? cell : null,
        objet: garde ? e.objet : undefined,
        // La feuille où l'on essaie reste sous le doigt.
        outil: GARDES.includes(outil) ? outil : null,
      }),
    );
  }, [album]);

  // Une feuille ouverte depuis une autre n'a plus de bouton à qui rendre le
  // focus : il revient à la photo choisie, sinon au titre de la planche.
  const racine = useRef<HTMLDivElement>(null);
  const recentrer = () => {
    const la = (s: string) => racine.current?.querySelector<HTMLElement>(s);
    const e = la("[role=dialog]") ?? la(".iphone-calque-objet") ?? la(".iphone-retouche-case.choisie") ?? la(".iphone-retouche-titre");
    e?.focus({ preventScroll: true });
  };
  useEffect(() => {
    if (outil === null && document.activeElement === document.body) recentrer();
  }, [outil]);

  // Un texte ou un recadrage prend tout l'écran : au retour, la quatrième
  // revient sous les yeux, et non la première, tout en haut.
  const outilAvant = useRef(outil);
  useLayoutEffect(() => {
    const avant = outilAvant.current;
    outilAvant.current = outil;
    if (outil === "couverture" && (avant === "quatrieme" || avant === "cadreQuatrieme"))
      racine.current?.querySelector(".iphone-couv-verso")?.scrollIntoView({ block: "start" });
  }, [outil]);

  const defaire = () => {
    // Touché dans le bandeau, le bouton disparaît avec lui.
    if ((document.activeElement as HTMLElement | null)?.closest(".iphone-bandeau")) recentrer();
    retour.current = { avant: album };
    onAnnuler();
    dire(t("retouche.annule"));
  };
  const refaire = () => {
    retour.current = { avant: album };
    onRetablir();
    dire(t("retouche.retabli"));
  };

  const permuter = (vers: number, cible: number, source = cell) => {
    if (source === null) return;
    faire(
      "permuter",
      (a) =>
        vers === planche
          ? swapPhotos(a, planche, source, cible)
          : permuterEntre(a, { planche, cell: source }, { planche: vers, cell: cible }),
      { planche: vers, cell: cible, outil: null },
    );
  };

  const prendre = (o: Outil) => {
    if (cell === null && o !== "disposition") {
      dire(t("retouche.choisir.dabord"));
      return;
    }
    setBandeau(null);
    aller({ outil: o });
  };

  // Le clavier d'iOS ne monte que dans le geste qui le demande : l'écran du
  // champ se monte donc avant que ce geste finisse.
  const ouvrir = (o: Outil | null) => {
    setBandeau(null);
    flushSync(() => aller({ outil: o }));
  };
  const [objetVu, setObjetVu] = useState<number | null>(null);
  const gaucheInterdite = largeurCollee(planche, profil, geom) > 0;
  const regler = (pas: Pas, o: Objet, suite: Partial<Endroit> = {}) =>
    faire(pas, (a) => setObjet(a, planche, e.objet!, o), suite);
  const retirerObjet = (i: number) =>
    faire("objets", (a) => removeObjet(a, planche, i), { outil: null, objet: undefined });
  /** Toucher un ajout le prend en main. */
  const prendreObjet = (i: number) => {
    setBandeau(null);
    aller({ cell: null, objet: i, outil: null });
  };
  const carteEnRoute = useRef(false);
  const apresCarte = useRef<((ou: number, i: InfosCarte | null) => void) | null>(null);
  /** La carte des photos, sur une page entière. Le moteur dit d'abord son
   *  rapport : la pose se fait sur l'album d'après, si l'on est encore là. */
  const poserCarte = async () => {
    if (carteEnRoute.current) return;
    carteEnRoute.current = true;
    const i = await carteInfos(album, { source: "photos", largeur_mm: 180 });
    carteEnRoute.current = false;
    apresCarte.current?.(planche, i);
  };
  useEffect(() => () => void (apresCarte.current = null), []);
  useEffect(() => {
    apresCarte.current = (ou, i) => {
      if (outil !== "ajouter" || planche !== ou) return;
      if (!i) return dire(t("retouche.refus"));
      faire(
        "ajouterCarte",
        (a) => {
          const { page } = gardesDePose(a, a.spreads[planche], pageDeCarte(a, planche, profil));
          return addCarte(a, planche, page, i.rapport ?? 1);
        },
        // Sans deux lieux, elle se pose vide : ses lieux s'ajoutent sur son écran.
        { outil: i.raison ? "carte" : null, cell: null, objet: spread.objets?.length ?? 0 },
      );
    };
  });
  const voirObjets = (i: number | null) => {
    setObjetVu(i);
    ouvrir("objets");
  };
  const face = useMemo(() => faceDe(album, profil), [album, profil]);
  /** Le texte qu'on écrivait en ouvrant le style des légendes. */
  const [dOu, setDOu] = useState<"legende" | "chapitre" | null>(null);
  const reglee = useMemo(
    () => (outil === "styleLegendes" ? cibleDe({ planche, cell, outil: dOu ?? (cell === null ? "chapitre" : "legende") }) : null),
    [outil, planche, cell, dOu],
  );
  const styler = (style: Parameters<typeof setStyleLegendes>[1]) =>
    faire("styleLegendes", (a) => setStyleLegendes(a, style), {});

  const nomDe = (p: Pas | "autre" | null) => t(`retouche.pas.${p ?? "autre"}`);
  const lesPas = (
    <span className="iphone-nav-pas">
      <button
        className="iphone-nav-bouton"
        disabled={passe === null}
        aria-label={passe ? t("retouche.annuler.nom", { geste: nomDe(passe) }) : t("retouche.annuler")}
        onClick={defaire}
      >
        <IcoAnnuler />
        <span>{t("retouche.annuler")}</span>
      </button>
      <button
        className="iphone-nav-bouton"
        disabled={futur === null}
        aria-label={futur ? t("retouche.retablir.nom", { geste: nomDe(futur) }) : t("retouche.retablir")}
        onClick={refaire}
      >
        <IcoRetablir />
        <span>{t("retouche.retablir")}</span>
      </button>
    </span>
  );

  const cible = cibleDe(e);
  // D'où l'on vient, où l'on retourne : la couverture, ou la planche.
  const couverte = surLaCouverture(outil);
  const stylee = styleDe(outil);
  const revenir: Partial<Endroit> = { outil: couverte ? "couverture" : null };
  if (cible) {
    return (
      <>
        {zone(false)}
        <TexteView
          key={JSON.stringify(cible)}
          album={album}
          cle={cle}
          cible={cible}
          profil={profil}
          onAnnuler={() => aller(revenir)}
          onStyle={
            outil === "legende" || outil === "chapitre"
              ? () => {
                  setDOu(outil);
                  aller({ outil: "styleLegendes" });
                }
              : cible.quoi === "titre" || cible.quoi === "sousTitre" || cible.quoi === "quatrieme"
                ? () => aller({ outil: outilDeStyle(cible.quoi) })
                : undefined
          }
          onEcrire={(texte) => {
            const edit = (a: Album) => ecrireTexte(a, cible, texte);
            if (edit(album) === album || !faire(cible.quoi, edit, revenir)) aller(revenir);
          }}
        />
      </>
    );
  }

  if (outil === "texteLibre") {
    const index = e.objet ?? null;
    return (
      <>
        {zone(false)}
        <TexteLibreView
          key={`${planche}/${index}`}
          album={album}
          cle={cle}
          planche={planche}
          index={index}
          profil={profil}
          onAnnuler={() => aller({ outil: null })}
          onEcrire={(texte, droite) => {
            const fait =
              index !== null && texte === ""
                ? retirerObjet(index)
                : faire(
                    index === null ? "ajouterTexte" : "ecrireObjet",
                    (a) => ecrireObjet(a, planche, index, droite, texte),
                    { outil: null, cell: null, objet: index ?? spread.objets?.length ?? 0 },
                  );
            if (!fait) aller({ outil: null });
          }}
        />
      </>
    );
  }

  if (outil === "carte" && ajout?.type === "carte") {
    return (
      <>
        {zone(false)}
        <CarteIphone
          key={`${planche}/${e.objet}`}
          album={album}
          cle={cle}
          planche={planche}
          index={e.objet!}
          objet={ajout}
          version={carteVersion}
          pas={lesPas}
          onReglages={(...r) => onCarte(planche, ...r)}
          onOk={() => aller({ outil: null })}
        />
      </>
    );
  }

  const cover = couvertureDe(album);
  const photoCouv =
    outil === "cadrePremiere"
      ? cover.photo && { slot: cover.photo, rect: panneauDe(album) }
      : outil === "cadreQuatrieme" &&
        cover.back_photo && {
          slot: cover.back_photo.photo,
          rect: cadreQuatrieme(panneauDe(album), cover.back_photo),
        };
  if (photoCouv) {
    const premiere = outil === "cadrePremiere";
    return (
      <>
        {zone(false)}
        <Recadrage
          key={photoCouv.slot.src}
          slot={photoCouv.slot}
          rect={photoCouv.rect}
          onAnnuler={() => aller(revenir)}
          onOk={(k, place) => {
            const photo = avecCadreDePhoto(
              { ...photoCouv.slot, focal: k.focal, zoom: k.zoom },
              place,
            );
            faire(
              "recadrer",
              (a) => {
                const c = couvertureDe(a);
                return setCover(a, premiere ? { ...c, photo } : avecCadre(c, { photo }));
              },
              revenir,
            );
          }}
        />
      </>
    );
  }

  if (outil === "recadrer" && slot && cell !== null) {
    const r = casesDe(spread, geom)[cell];
    if (r) {
      return (
        <>
          {zone(false)}
          <Recadrage
            key={slot.src}
            slot={avecCadreDePhoto(slot, null)}
            rect={r}
            placeFixe
            onAnnuler={() => aller({ outil: null })}
            onOk={(k) => {
              if (
                !faire(
                  "recadrer",
                  (a) => setSlotCrop(a, planche, cell, k.focal, k.zoom),
                  { outil: null },
                )
              )
                aller({ outil: null });
            }}
          />
        </>
      );
    }
  }

  const permute = outil === "permuter";
  // Six photos moins une : aucune disposition n'en tient cinq, une autre part
  // aussi. La règle est celle de l'ordinateur ; ici elle se dit avant.
  const otees =
    outil === "plus" && cell !== null
      ? compter(album) - compter(removePhoto(album, planche, cell))
      : 1;
  const sansPhoto = spread.slots.length === 0;

  const leBandeau = bandeau && (
    <div className="iphone-bandeau">
      <span
        key={bandeau.cle}
        className="iphone-bandeau-corps"
        onFocus={() => setTenu(true)}
        onBlur={() => setTenu(false)}
      >
        <span>{bandeau.texte}</span>
        {bandeau.annulable && passe !== null && (
          <button onClick={defaire}>{t("retouche.annuler")}</button>
        )}
      </span>
    </div>
  );

  return (
    <>
      {zone(false)}
    <div className="iphone-retouche" ref={racine}>
      <Ecran
        gauche={lesPas}
        droite={
          <button className="iphone-nav-bouton iphone-nav-ok" onClick={onOk}>
            {t("retouche.ok")}
          </button>
        }
        bas={
          <>
            {!feuille && leBandeau}
            {!couverte && (
            <div
              className={"iphone-outils" + (ajout ? "" : " cinq")}
              role="toolbar"
              aria-label={ajout ? nomDObjet(ajout) : t("retouche.outils")}
            >
              {ajout ? (
                <>
                  {seModifie(ajout) && (
                    <OutilBouton
                      nom={t("retouche.modifier")}
                      icone={<IcoCrayon />}
                      onClick={() => ouvrir(ecranDe(ajout))}
                    />
                  )}
                  <OutilBouton
                    nom={t("ajout.reglages")}
                    icone={<IcoReglages />}
                    onClick={() => ouvrir("reglages")}
                  />
                  <OutilBouton
                    nom={t("objet.retirer")}
                    icone={<IcoCorbeille />}
                    onClick={() => retirerObjet(e.objet!)}
                  />
                  <OutilBouton
                    nom={t("ajout.termine")}
                    icone={<IcoCoche />}
                    onClick={() => aller({ objet: undefined })}
                  />
                </>
              ) : (
                <>
              <OutilBouton
                nom={t("retouche.outil.ajouter")}
                icone={<IcoPlus />}
                eteint={permute}
                onClick={() => ouvrir("ajouter")}
              />
              <OutilBouton
                nom={t("retouche.permuter")}
                icone={<IcoPermuter />}
                actif={permute}
                eteint={sansPhoto}
                onClick={() => (permute ? aller({ outil: null }) : prendre("permuter"))}
              />
              <OutilBouton
                nom={t("retouche.recadrer")}
                icone={<IcoRecadrer />}
                eteint={sansPhoto || permute}
                onClick={() => prendre("recadrer")}
              />
              <OutilBouton
                nom={t("retouche.disposition")}
                icone={<IcoDisposition />}
                eteint={permute}
                onClick={() => prendre("disposition")}
              />
              {permute ? (
                <OutilBouton
                  nom={t("retouche.arreter")}
                  icone={<IcoCroix />}
                  onClick={() => aller({ outil: null })}
                />
              ) : (
                <OutilBouton
                  nom={t("retouche.plus")}
                  icone={<IcoPoints />}
                  eteint={sansPhoto}
                  onClick={() => prendre("plus")}
                />
              )}
                </>
              )}
            </div>
            )}
          </>
        }
      >
        {erreur}
        <TitrePlanche>
          {couverte ? t("couv.nom") : t("iphone.planche", { n: montree + 1 })}
        </TitrePlanche>
        {couverte ? (
          <>
            <CouvertureCorps
              album={album}
              profil={profil}
              face={face}
              onOutil={ouvrir}
              onRetirerPhoto={() =>
                faire(
                  "photoQuatrieme",
                  (a) => setCover(a, sansPhotoQuatrieme(couvertureDe(a))),
                  revenir,
                )
              }
              onPlacePhoto={(place) =>
                faire(
                  "placeQuatrieme",
                  (a) => setCover(a, avecCadre(couvertureDe(a), place)),
                  revenir,
                )
              }
            />
            <nav className="iphone-voisines" aria-label={t("iphone.planches")}>
              <button onClick={() => onEndroit({ planche: 0, cell: null, outil: null })}>
                {t("couv.vers.planches")}
              </button>
            </nav>
          </>
        ) : (
          <>
        {permute && (
          <p className="iphone-consigne">{t("retouche.permuter.consigne")}</p>
        )}
        <Planche
          key={montree}
          album={album}
          carteVersion={carteVersion}
          planche={montree}
          choisie={montree === planche ? cell : null}
          cibles={permute}
          onChoisir={(c) => {
            if (!permute) aller({ cell: c === cell ? null : c, objet: undefined });
            else if (montree === planche && c === cell) aller({ outil: null });
            else permuter(montree, c);
          }}
          onMenu={permute ? undefined : (c) => aller({ cell: c, outil: "plus", objet: undefined })}
          onGlisser={montree === planche ? (de, vers) => permuter(planche, vers, de) : undefined}
          onPlacer={
            permute || cell === null
              ? undefined
              : (c) => faire("placer", (a) => setSlotCadre(a, planche, cell, c), {})
          }
          onObjet={permute ? undefined : prendreObjet}
          tenu={permute ? undefined : e.objet}
          gaucheInterdite={gaucheInterdite}
          onAjout={(o, mode) =>
            regler(
              mode === "deplacer" ? "deplacerObjet" : mode === "tourner" ? "tournerObjet" : "tailleObjet",
              o,
            )
          }
          onToucher={() => ajout && ouvrir(ecranDe(ajout))}
        />
        {permute ? (
          <>
            <p className="iphone-doux iphone-retouche-aide">{t("retouche.permuter.ruban")}</p>
            <Ruban album={album} profil={profil} montree={montree} onVoir={setVue} />
          </>
        ) : (
          <>
            {ajout && (
              <p className="iphone-consigne">
                {t(`ajout.consigne.${seModifie(ajout) ? ajout.type : "dessin"}` as Cle)}
              </p>
            )}
            {ajout && alerteDAjout(ajout, geom) && (
              <p className="iphone-alerte-ajout">{alerteDAjout(ajout, geom)}</p>
            )}
            {!sansPhoto && !ajout && (
              <p className="iphone-consigne">
                {t(cell !== null ? "retouche.placer.consigne" : aide ? "tuto.aide" : "retouche.choisir")}
              </p>
            )}
            <Lignes
              album={album}
              planche={planche}
              cell={cell}
              releve={releve}
              rect={
                cell === null
                  ? undefined
                  : casesDe(spread, geom)[cell]
              }
              styleDuTheme={styleDuTheme}
              onOutil={ouvrir}
              onObjets={() => voirObjets(null)}
            />
            <nav className="iphone-voisines" aria-label={t("iphone.planches")}>
              <button
                onClick={() =>
                  onEndroit(
                    planche === 0
                      ? { planche: 0, cell: null, outil: "couverture" }
                      : { planche: planche - 1, cell: null, outil: null },
                  )
                }
              >
                {t(planche === 0 ? "couv.nom" : "retouche.precedente")}
              </button>
              <button
                disabled={planche >= album.spreads.length - 1}
                onClick={() => onEndroit({ planche: planche + 1, cell: null, outil: null })}
              >
                {t("retouche.suivante")}
              </button>
            </nav>
          </>
        )}
          </>
        )}
      </Ecran>

      {(outil === "photoPremiere" || outil === "photoQuatrieme") && (
        <Feuille
          titre={t(outil === "photoPremiere" ? "couv.choix" : "couv.choix.quatrieme")}
          onFermer={() => aller(revenir)}
        >
          <ChoixPhoto
            album={album}
            profil={profil}
            face={outil === "photoPremiere" ? "premiere" : "quatrieme"}
            onPrendre={(src) => {
              const premiere = outil === "photoPremiere";
              if (src === (premiere ? cover.photo : cover.back_photo?.photo)?.src) {
                aller(revenir);
                return;
              }
              faire(
                outil,
                (a) => {
                  const c = couvertureDe(a);
                  return setCover(
                    a,
                    premiere
                      ? { ...c, photo: { src, focal: [0.5, 0.42] } }
                      : avecPhotoQuatrieme(c, src),
                  );
                },
                revenir,
              );
            }}
          />
          {zone(true)}
          {leBandeau}
        </Feuille>
      )}

      {outil === "objets" && (
        <Feuille
          titre={t("retouche.ligne.objets")}
          onFermer={() => aller({ outil: null })}
        >
          <ObjetsPlanche
            album={album}
            planche={planche}
            seul={objetVu}
            onChoisir={prendreObjet}
            onRetirer={retirerObjet}
          />
          {zone(true)}
          {leBandeau}
        </Feuille>
      )}

      {outil === "ouverture" && (
        <Feuille titre={t("ouverture.titre")} onFermer={() => aller({ outil: null })}>
          <FormulaireOuverture
            iphone
            album={album}
            at={plancheAOuvrir(album, planche)}
            sejour={sejour?.at === plancheAOuvrir(album, planche) ? sejour : null}
            profil={profil}
            onPoser={(d) =>
              faire("ouverture", (a) => poserOuverture(a, d).album, {
                planche: poserOuverture(album, d).at,
                cell: null,
                objet: undefined,
                outil: null,
              })
            }
          />
          {zone(true)}
          {leBandeau}
        </Feuille>
      )}

      {outil === "ajouter" && (
        <Feuille titre={t("retouche.ajouter.titre")} onFermer={() => aller({ outil: null })}>
          <ChoixAjout
            onChoisir={(a) => {
              setBandeau(null);
              if (a === "carte") return void poserCarte();
              // Le clavier ne monte que dans ce geste.
              flushSync(() =>
                aller({ cell: null, objet: undefined, outil: a === "texte" ? "texteLibre" : a }),
              );
            }}
          />
          {zone(true)}
          {leBandeau}
        </Feuille>
      )}

      {(outil === "sticker" || outil === "ornement") && (
        <Feuille
          key={outil}
          titre={t(outil === "sticker" ? "objet.sticker" : "objet.ornement")}
          onFermer={() => aller({ outil: null })}
        >
          <GrilleDessins
            genre={outil}
            themeId={album.theme}
            onPoser={(pack, id, rapport) =>
              faire(
                outil === "sticker" ? "ajouterSticker" : "ajouterOrnement",
                (a) => poserDessin(a, planche, pageLibre(a, planche, profil), outil, pack, id, rapport),
                { outil: null, cell: null, objet: spread.objets?.length ?? 0 },
              )
            }
          />
          {zone(true)}
          {leBandeau}
        </Feuille>
      )}

      {outil === "reglages" && ajout && (
        <Feuille titre={t("ajout.reglages")} onFermer={() => aller({ outil: null })}>
          <ReglagesObjet
            objet={ajout}
            geom={geom}
            gaucheInterdite={gaucheInterdite}
            onChanger={(pas, o) => regler(pas, o)}
            onPolice={() => ouvrir("police")}
          />
          {zone(true)}
          {leBandeau}
        </Feuille>
      )}

      {outil === "police" && ajout?.type === "texte" && (
        <Feuille key="police" titre={t("ajout.police")} onFermer={() => aller({ outil: "reglages" })}>
          <PoliceObjet objet={ajout} geom={geom} onChanger={(o) => regler("reglerObjet", o)} />
          {zone(true)}
          {leBandeau}
        </Feuille>
      )}

      {outil === "styleLegendes" && (
        <Feuille
          key="styleLegendes"
          titre={t("legendes.style")}
          onFermer={() => {
            setDOu(null);
            ouvrir(dOu === "legende" && cell === null ? null : dOu);
          }}
        >
          <ApercuLegende album={album} cle={cle} cible={reglee} profil={profil} />
          <StyleLegendes
            album={album}
            tactile
            onTaille={(taille) => styler({ taille })}
            onPolice={(police) => styler({ police })}
          />
          {zone(true)}
          {leBandeau}
        </Feuille>
      )}

      {stylee && (
        <Feuille
          key={outil}
          titre={t(`texte.${stylee}`)}
          // Le champ revient, avec la phrase laissée en route.
          onFermer={() => ouvrir(stylee)}
        >
          <StyleTexteCouverture
            album={album}
            cle={cle}
            quoi={stylee}
            profil={profil}
            onCover={(edit) =>
              faire("styleCouverture", (a) => setCover(a, edit(couvertureDe(a))), {})
            }
          />
          {zone(true)}
          {leBandeau}
        </Feuille>
      )}

      {outil === "disposition" && (
        <Feuille titre={t("retouche.disposition")} onFermer={() => aller({ outil: null })}>
          <Dispositions
            album={album}
            planche={planche}
            styleDuTheme={styleDuTheme}
            onChoisir={(c) => {
              if (estLaSienne(c, spread.template)) return;
              faire("disposition", (a) => changeTemplate(a, planche, faceFor(c.template, planche)), {});
            }}
          />
          {zone(true)}
          {leBandeau}
        </Feuille>
      )}

      {outil === "allure" && cell !== null && (
        <Feuille key="allure" titre={t("habit.ouvrir")} onFermer={() => aller({ outil: null })}>
          <HabitIphone
            habit={habitPorte(spread, cell, geom)}
            propre={!!spread.slots[cell].habit}
            onHabiller={(pas, a) => faire(pas, (al) => habillerPhoto(al, planche, cell, a), {})}
          />
          {zone(true)}
          {leBandeau}
        </Feuille>
      )}

      {outil === "plus" && cell !== null && (
        <Feuille titre={t("retouche.photo.n", { n: cell + 1 })} onFermer={() => aller({ outil: null })}>
          <ul className="iphone-menu">
            <li>
              <button onClick={() => prendre("permuter")}>{t("retouche.permuter")}</button>
            </li>
            <li>
              <button onClick={() => prendre("recadrer")}>{t("retouche.recadrer")}</button>
            </li>
            <li>
              <button onClick={() => prendre("allure")}>{t("habit.ouvrir")}</button>
            </li>
            <li>
              <button
                aria-pressed={Boolean(spread.slots[cell]?.voile)}
                onClick={() =>
                  faire("voile", (a) => setSlotVoile(a, planche, cell, !spread.slots[cell]?.voile), {
                    outil: null,
                  })
                }
              >
                {t(spread.slots[cell]?.voile ? "photo.voile.retirer" : "photo.voile")}
              </button>
            </li>
            {spread.slots[cell]?.cadre && (
              <li>
                <button
                  onClick={() =>
                    faire("placer", (a) => setSlotCadre(a, planche, cell, null), { outil: null })
                  }
                >
                  {t("cadre.origine")}
                </button>
              </li>
            )}
            {(spread.slots[cell]?.caption || legendePossible(album, planche, cell)) && (
              <li>
                <button onClick={() => prendre("legende")}>{t("texte.legende")}</button>
              </li>
            )}
            <li>
              <button onClick={() => prendre("remplacer")}>{t("retouche.remplacer")}</button>
            </li>
            {([planche - 1, planche + 1] as const).map((vers) => {
              const p = album.spreads[vers];
              if (!p) return null;
              const bloque = moveBlocker(album, planche, cell, vers);
              // La première planche n'a qu'une page, sans photo ; une carte
              // tient toute la sienne : rien à offrir.
              if (bloque === "target_text" || vers === 0 || porteUneCarte(p)) return null;
              return (
                <li key={vers}>
                  <button
                    disabled={bloque !== null}
                    onClick={() => {
                      const vide = spread.slots.length === 1;
                      const arrivee = vide && vers > planche ? vers - 1 : vers;
                      faire("deplacer", (a) => movePhoto(a, planche, cell, vers), {
                        planche: arrivee,
                        cell: p.slots.length,
                        outil: null,
                      });
                    }}
                  >
                    {t("retouche.deplacer", { n: vers + 1 })}
                    {bloque ? (
                      <small>{t(`retouche.bloque.${bloque}`)}</small>
                    ) : (
                      spread.slots.length === 1 && <small>{t("retouche.retirer.planche")}</small>
                    )}
                  </button>
                </li>
              );
            })}
            <li>
              <button
                onClick={() =>
                  faire("retirer", (a) => removePhoto(a, planche, cell), {
                    cell: null,
                    outil: null,
                  })
                }
              >
                {t("retouche.retirer")}
                <small>
                  {otees > 1
                    ? t("retouche.retirer.note.n", {
                        n: otees,
                        reste: spread.slots.length - 1,
                      })
                    : t("retouche.retirer.note")}
                  {spread.slots.length === 1 && ` ${t("retouche.retirer.planche")}`}
                </small>
              </button>
            </li>
          </ul>
          {zone(true)}
          {leBandeau}
        </Feuille>
      )}

      {outil === "remplacer" && cell !== null && (
        <Feuille titre={t("retouche.remplacer.titre")} onFermer={() => aller({ outil: null })}>
          <Reserve
            album={album}
            planche={planche}
            cell={cell}
            onPrendre={(c) =>
              faire(
                "remplacer",
                (a) => {
                  const r = poser(a, planche, { type: "remplacer", cell }, c);
                  return r.type === "remplacee" ? r.album : a;
                },
                { outil: null },
              )
            }
          />
          {zone(true)}
          {leBandeau}
        </Feuille>
      )}
    </div>
    </>
  );
}

/** Ce qu'ouvre un toucher sur un ajout déjà choisi. */
const ecranDe = (o: Objet): Outil => (o.type === "texte" ? "texteLibre" : o.type === "carte" ? "carte" : "reglages");

const compter = (a: Album) => a.spreads.reduce((n, s) => n + s.slots.length, 0);

const porteUneCarte = (s: Album["spreads"][number]) =>
  s.objets?.some((o) => o.type === "carte") ?? false;

/** Le numéro de la planche. Il prend le focus à l'arrivée et quand on change
 *  de planche, sans quoi VoiceOver resterait sur un bouton disparu. */
function TitrePlanche({ children }: { children: string }) {
  const ref = useRef<HTMLHeadingElement>(null);
  useEffect(() => {
    ref.current?.focus({ preventScroll: true });
  }, [children]);
  return (
    <h1 ref={ref} className="iphone-retouche-titre" tabIndex={-1}>
      {children}
    </h1>
  );
}

/** Un appui long ou un glissement finit par un clic, là où le doigt se lève :
 *  sur la feuille que l'appui vient d'ouvrir, il la refermerait. Il ne va
 *  nulle part. Le toucher suivant, lui, compte. */
let oublierLeClic: (() => void) | null = null;
function avalerLeClic() {
  oublierLeClic?.();
  const clic = (ev: Event) => {
    ev.preventDefault();
    ev.stopPropagation();
    fin();
  };
  const leve = () => window.setTimeout(fin, 300);
  const fin = () => {
    window.removeEventListener("click", clic, true);
    window.removeEventListener("pointerdown", fin, true);
    window.removeEventListener("pointerup", leve, true);
    window.removeEventListener("pointercancel", leve, true);
    if (oublierLeClic === fin) oublierLeClic = null;
  };
  oublierLeClic = fin;
  window.addEventListener("click", clic, true);
  window.addEventListener("pointerdown", fin, true);
  window.addEventListener("pointerup", leve, true);
  window.addEventListener("pointercancel", leve, true);
}

/** La planche entière, dessinée par le rendu de l'éditeur, et un bouton par
 *  photo posé dessus. */
function Planche({
  album,
  carteVersion,
  planche,
  choisie,
  cibles,
  onChoisir,
  onMenu,
  onGlisser,
  onPlacer,
  onObjet,
  tenu,
  gaucheInterdite,
  onAjout,
  onToucher,
}: {
  album: Album;
  carteVersion: number;
  planche: number;
  choisie: number | null;
  /** Chaque photo est une place possible pour celle qu'on tient. */
  cibles: boolean;
  onChoisir: (cell: number) => void;
  onMenu?: (cell: number) => void;
  onGlisser?: (de: number, vers: number) => void;
  /** La photo choisie a changé de place ou de taille ; `null` : celle de sa case. */
  onPlacer?: (cadre: Cadre | null) => void;
  onObjet?: (i: number) => void;
  /** L'ajout pris en main, ce qu'un geste en fait, et ce qu'un toucher ouvre. */
  tenu?: number;
  gaucheInterdite: boolean;
  onAjout: (o: Objet, mode: "deplacer" | "elargir" | "agrandir" | "tourner") => void;
  onToucher: () => void;
}) {
  const boite = useRef<HTMLDivElement>(null);
  const canvas = useRef<HTMLCanvasElement | null>(null);
  const [largeur, setLargeur] = useState(0);
  const [brouillon, setBrouillon] = useState<Objet | null>(null);
  const pose = album.spreads[planche];
  const ajout = tenu === undefined ? undefined : pose.objets?.[tenu];
  /** La photo choisie pendant son geste ; `undefined` : aucun. */
  const [placee, setPlacee] = useState<Cadre | null | undefined>(undefined);
  const spread = useMemo(() => {
    if (brouillon)
      return { ...pose, objets: pose.objets?.map((o, i) => (i === tenu ? brouillon : o)) };
    if (placee === undefined || choisie === null) return pose;
    return {
      ...pose,
      slots: pose.slots.map((s, i) => (i === choisie ? avecCadreDePhoto(s, placee) : s)),
    };
  }, [pose, brouillon, tenu, placee, choisie]);
  const geom = useMemo(() => spreadGeometry(album), [album]);
  // Les textes comme le livre les imprime.
  const [famillePlanche, familleLegendes] = famillesLegendes(album);
  const scene = useMemo(
    () => substituer(sceneOf(spread, geom, measureMm, famillePlanche, familleLegendes)),
    // Le dessin d'une carte se lit à la peinture : une scène neuve la redemande.
    [spread, geom, famillePlanche, familleLegendes, carteVersion],
  );
  const mm = largeur / geom.w;

  useLayoutEffect(() => {
    const el = boite.current;
    if (!el) return;
    const mesurer = () => setLargeur(el.clientWidth);
    mesurer();
    const ro = new ResizeObserver(mesurer);
    ro.observe(el);
    return () => ro.disconnect();
  }, []);

  const prises = emprisesDe(spread, geom);
  const boites = spread.slots.map((_, i) => prises[i] ?? null);

  // ---- la photo choisie : un doigt la déplace, deux la redimensionnent ----
  const photo = choisie === null || !onPlacer || ajout ? undefined : pose.slots[choisie];
  const lieu = photo ? lieuxDe(pose, geom)[choisie!] : undefined;
  const reperes = lieu
    ? reperesDe(lieu, geom, boites.filter((b, i): b is Rect => b !== null && i !== choisie))
    : SANS_REPERES;
  const deplacable = lieu !== undefined && !pleinePage(photo?.cadre, lieu);
  const saisie = useRef<Saisie | null>(null);
  useEffect(() => () => saisie.current?.abandonner(), [choisie, planche]);
  const finirPlace = (c: Cadre | null | undefined) => {
    saisie.current = null;
    setPlacee(undefined);
    if (c !== undefined) onPlacer?.(c);
  };
  const saisir = (ev: React.PointerEvent) => {
    if (!lieu || mm <= 0 || saisie.current || (ev.pointerType === "mouse" && ev.button !== 0)) return;
    saisie.current = saisirPhoto(ev, {
      depart: photo?.cadre ?? null,
      lieu,
      reperes,
      mm,
      seuil: SEUIL,
      seul: deplacable && geste.current?.de === choisie,
      onBrouillon: setPlacee,
      onFin: finirPlace,
    });
  };
  const pousser = (x: number, y: number) =>
    lieu && onPlacer?.(deplacerCadre(photo?.cadre ?? null, x * PAS_MM * 5, y * PAS_MM * 5, lieu));
  const grandir = (de: number) => {
    if (!lieu) return;
    const n = tailleDuCadre(photo?.cadre, lieu) + de;
    onPlacer?.(
      taillerCadre(photo?.cadre, Math.min(Math.max(n, tailleMin(lieu)), tailleMax(lieu)), lieu),
    );
  };

  // ---- toucher, tenir, glisser ----
  const geste = useRef<{ id: number; de: number; x: number; y: number; appui: number } | null>(null);
  const [vol, setVol] = useState<{ de: number; dx: number; dy: number; sur: number | null } | null>(
    null,
  );
  const lacher = useCallback(() => {
    if (geste.current) window.clearTimeout(geste.current.appui);
    geste.current = null;
    setVol(null);
  }, []);
  useEffect(() => {
    const cache = () => document.hidden && lacher();
    // Un second doigt, où qu'il se pose : ce n'est plus un toucher.
    const second = (ev: PointerEvent) => {
      if (!geste.current || ev.pointerId === geste.current.id) return;
      lacher();
      avalerLeClic();
    };
    document.addEventListener("visibilitychange", cache);
    window.addEventListener("blur", lacher);
    window.addEventListener("resize", lacher);
    window.addEventListener("pointerdown", second, true);
    return () => {
      document.removeEventListener("visibilitychange", cache);
      window.removeEventListener("blur", lacher);
      window.removeEventListener("resize", lacher);
      window.removeEventListener("pointerdown", second, true);
      if (geste.current) window.clearTimeout(geste.current.appui);
    };
  }, [lacher]);

  const sous = (x: number, y: number) => {
    const b = boite.current?.getBoundingClientRect();
    return b && mm > 0 ? sousLeDoigt(scene, (x - b.left) / mm, (y - b.top) / mm) : null;
  };
  const caseSous = (x: number, y: number): number | null => {
    const vu = sous(x, y);
    return vu && "cell" in vu ? vu.cell : null;
  };
  // Un toucher dans la boîte de la photo `i` peut tomber dans un coin découpé :
  // il va à ce qu'on y voit. Le clavier et VoiceOver n'ont pas de point.
  const choisirAu = (ev: React.MouseEvent, i: number) => {
    const vu = ev.detail === 0 ? null : sous(ev.clientX, ev.clientY);
    if (vu && "objet" in vu && onObjet) onObjet(vu.objet);
    else onChoisir(vu && "cell" in vu ? vu.cell : i);
  };

  const poserDoigt = (ev: React.PointerEvent<HTMLButtonElement>, i: number) => {
    if (ev.pointerType === "mouse" && ev.button !== 0) return;
    if (!ev.isPrimary) return;
    ev.currentTarget.setPointerCapture(ev.pointerId);
    const de = caseSous(ev.clientX, ev.clientY) ?? i;
    geste.current = {
      id: ev.pointerId,
      de,
      x: ev.clientX,
      y: ev.clientY,
      appui: window.setTimeout(() => {
        if (!onMenu || !geste.current) return;
        avalerLeClic();
        lacher();
        onMenu(de);
      }, APPUI_MS),
    };
  };
  const bougerDoigt = (ev: React.PointerEvent) => {
    const g = geste.current;
    if (!g || g.id !== ev.pointerId) return;
    const dx = ev.clientX - g.x;
    const dy = ev.clientY - g.y;
    if (!vol && Math.hypot(dx, dy) < SEUIL) return;
    window.clearTimeout(g.appui);
    if (!vol) avalerLeClic();
    // La photo choisie se déplace : `saisirPhoto` la tient.
    if (!onGlisser || (deplacable && g.de === choisie)) return;
    const sur = caseSous(ev.clientX, ev.clientY);
    setVol({ de: g.de, dx, dy, sur: sur === g.de ? null : sur });
  };
  const leverDoigt = (ev: React.PointerEvent) => {
    if (geste.current?.id !== ev.pointerId) return;
    const v = vol;
    lacher();
    if (v && v.sur !== null) onGlisser?.(v.de, v.sur);
  };

  const pc = (v: number, total: number) => `${(v / total) * 100}%`;
  const place = (r: Rect): CSSProperties => ({
    left: pc(r.x, geom.w),
    top: pc(r.y, geom.h),
    width: pc(r.w, geom.w),
    height: pc(r.h, geom.h),
  });

  // Par-dessus une photo, un objet la rendrait intouchable : elle passe d'abord,
  // et la ligne « Ajouts » mène à lui. Une forme, peinte dessous, se touche
  // dessous : son bouton vient avant ceux des photos.
  const boutonObjet = (o: Objet, i: number) =>
    !onObjet ||
    i === tenu ||
    (o.type !== "forme" && couvrePresque(poseDe(o, geom).rect, boites)) ? null : (
      <button
        key={`objet-${i}`}
        className={
          o.type === "forme"
            ? "iphone-retouche-case"
            : "iphone-retouche-objet" + (o.type === "carte" && !carteDe(o) ? " vide" : "")
        }
        style={{
          ...place(poseDe(o, geom).rect),
          transform: o.angle ? `rotate(${-o.angle}deg)` : undefined,
        }}
        aria-label={nomDObjet(o)}
        onClick={() => onObjet(i)}
      />
    );

  // Changer de planche ou permuter depuis le bas de l'écran remonte à la
  // planche. Des accolades : un moteur récent rend une promesse, que React
  // prendrait pour un nettoyage.
  useEffect(() => {
    boite.current?.scrollIntoView({ block: "nearest" });
  }, [cibles, tenu]);

  return (
    <div className="iphone-retouche-table">
      <div
        ref={boite}
        className={
          "iphone-retouche-planche" + (cibles ? " cibles" : "") + (lieu ? " tient-une-photo" : "")
        }
        onPointerDown={saisir}
        style={{ aspectRatio: `${geom.w} / ${geom.h}` }}
      >
        {largeur > 0 && <SceneCanvas scene={scene} geom={geom} mm={mm} fidele canvasRef={canvas} />}
        <span className="iphone-retouche-pli" aria-hidden="true" />
        {spread.objets?.map((o, i) => o.type === "forme" && boutonObjet(o, i))}
        {spread.slots.map((s, i) => {
          const r = boites[i];
          if (!r) return null;
          const tenue = choisie === i;
          const nom = t("retouche.photo.de", { n: i + 1, total: spread.slots.length });
          return (
            <button
              key={`${i}-${s.src}`}
              className={
                "iphone-retouche-case" +
                (tenue ? " choisie" : "") +
                (vol?.sur === i ? " survolee" : "")
              }
              style={place(r)}
              aria-pressed={cibles ? undefined : tenue}
              aria-label={
                cibles
                  ? tenue
                    ? t("retouche.permuter.source", { photo: nom })
                    : t("retouche.permuter.cible", { photo: nom, planche: planche + 1 })
                  : nom
              }
              onPointerDown={(ev) => poserDoigt(ev, i)}
              onPointerMove={bougerDoigt}
              onPointerUp={leverDoigt}
              onPointerCancel={lacher}
              onContextMenu={(ev) => ev.preventDefault()}
              onClick={(ev) => choisirAu(ev, i)}
            />
          );
        })}
        {spread.objets?.map((o, i) => o.type !== "forme" && boutonObjet(o, i))}
        {ajout && mm > 0 && (
          <CalqueTactile
            key={`ajout-${tenu}`}
            objet={ajout}
            vu={brouillon ?? ajout}
            geom={geom}
            mm={mm}
            gaucheInterdite={gaucheInterdite}
            onBrouillon={setBrouillon}
            onFini={onAjout}
            onToucher={onToucher}
          />
        )}
        {lieu && mm > 0 && !vol && (
          <CadreCalque
            key={`cadre-${choisie}`}
            tactile
            poignee={false}
            lieu={lieu}
            reperes={reperes}
            cadre={(placee === undefined ? photo?.cadre : placee) ?? null}
            enGeste={placee !== undefined}
            mm={mm}
            vue={{ x: 0, y: 0, w: geom.w, h: geom.h }}
            onDraft={setPlacee}
            onFin={finirPlace}
          />
        )}
        {vol && boites[vol.de] && (
          <PhotoEnVol
            src={spread.slots[vol.de].src}
            style={{ ...place(boites[vol.de]!), transform: `translate(${vol.dx}px, ${vol.dy}px)` }}
          />
        )}
      </div>
      {lieu && (
        <div className="iphone-recadrage-pas">
          {deplacable && (
            <>
              <button onClick={() => pousser(-1, 0)}>{t("cadre.pas.gauche")}</button>
              <button onClick={() => pousser(1, 0)}>{t("cadre.pas.droite")}</button>
              <button onClick={() => pousser(0, -1)}>{t("cadre.pas.haut")}</button>
              <button onClick={() => pousser(0, 1)}>{t("cadre.pas.bas")}</button>
            </>
          )}
          <button onClick={() => grandir(10)}>{t("cadre.pas.grand")}</button>
          <button onClick={() => grandir(-10)}>{t("cadre.pas.petit")}</button>
        </div>
      )}
    </div>
  );
}

function PhotoEnVol({ src, style }: { src: string; style: CSSProperties }) {
  const url = useVignette(src);
  return <img className="iphone-retouche-vol" src={url} alt="" style={style} />;
}

/** Les planches en ruban, pour aller chercher une photo plus loin. */
function Ruban({
  album,
  profil,
  montree,
  onVoir,
}: {
  album: Album;
  profil: { pages_simples: boolean } | null;
  montree: number;
  onVoir: (i: number) => void;
}) {
  const geom = spreadGeometry(album);
  const ici = useRef<HTMLButtonElement>(null);
  // Le ruban seul défile : `scrollIntoView` emporterait aussi l'écran, et la
  // planche sortirait de la vue en très grand texte.
  useEffect(() => {
    const b = ici.current;
    const ruban = b?.closest("ul");
    if (!b || !ruban) return;
    const [r, u] = [b.getBoundingClientRect(), ruban.getBoundingClientRect()];
    ruban.scrollLeft += r.left + r.width / 2 - (u.left + u.width / 2);
  }, []);
  return (
    <ul className="iphone-ruban" aria-label={t("iphone.planches")}>
      {album.spreads.map((s, i) => (
        <li
          key={i}
          style={
            s.text === undefined
              ? undefined
              : ({ "--corps": `${corpsDuTexte(s.text, geom.h / geom.w)}cqw` } as CSSProperties)
          }
        >
          <button
            ref={i === montree ? ici : undefined}
            aria-current={i === montree || undefined}
            aria-label={t("iphone.planche", { n: i + 1 })}
            onClick={() => onVoir(i)}
          >
            <MiniSpread
              album={album}
              spread={s}
              fonds
              legere
              colleeMm={largeurCollee(i, profil, geom)}
            />
            <span aria-hidden="true">{i + 1}</span>
          </button>
        </li>
      ))}
    </ul>
  );
}

/** `c` est-elle la disposition de la planche ? Le recto et son verso sont une
 *  seule entrée : on compare la forme, pas le nom du gabarit. */
function estLaSienne(c: Choix, template: string): boolean {
  const f = formeDe(template);
  return f ? c.cle === cleDeForme(f) : c.template === template;
}

/** Les dispositions qui tiennent les photos de la planche, ni plus ni moins. */
function useDispositions(
  album: Album,
  planche: number,
  styleDuTheme: string | null | undefined,
): Choix[] | null {
  const spread = album.spreads[planche];
  const cle = spread.slots.map((s) => s.src).join("\n");
  // `null` dans `notes` : le moteur ne sait pas juger, on offre le catalogue.
  const [notes, setNotes] = useState<{ cle: string; notes: [string, number][] | null } | null>(
    null,
  );
  useEffect(() => {
    if (cle === "") return;
    let vivant = true;
    gabaritsCompatibles(cle.split("\n")).then(
      (n) => vivant && setNotes({ cle, notes: n }),
      () => vivant && setNotes({ cle, notes: null }),
    );
    return () => {
      vivant = false;
    };
  }, [cle]);
  if (!notes || notes.cle !== cle) return null;
  return choixOfferts(
    notes.notes ?? templateChoices(spread).map(([nom]) => [nom, 1] as [string, number]),
    spread.template,
    styleCarnetDe(spread.template, styleDuTheme),
  ).filter((c) => c.capacite === spread.slots.length);
}

function Dispositions({
  album,
  planche,
  styleDuTheme,
  onChoisir,
}: {
  album: Album;
  planche: number;
  styleDuTheme?: string | null;
  onChoisir: (c: Choix) => void;
}) {
  const spread = album.spreads[planche];
  const geom = spreadGeometry(album);
  const offerts = useDispositions(album, planche, styleDuTheme);
  // `choixOfferts` met la disposition courante en tête : tant que la feuille est
  // ouverte, l'ordre du départ tient, sinon chaque choix s'échapperait du doigt.
  const ordre = useRef<string[]>([]);
  if (offerts && ordre.current.length === 0) ordre.current = offerts.map((c) => c.cle);
  const rang = (c: Choix) => {
    const i = ordre.current.indexOf(c.cle);
    return i < 0 ? ordre.current.length : i;
  };
  const choix = offerts && [...offerts].sort((a, b) => rang(a) - rang(b));
  const n = spread.slots.length;
  if (spread.locked) return <p className="iphone-doux">{t("retouche.disposition.verrou")}</p>;
  if (porteUneCarte(spread) && n === 0)
    return <p className="iphone-doux">{t("retouche.disposition.carte")}</p>;
  if (estPageDeTexte(spread)) return <p className="iphone-doux">{t("retouche.disposition.texte")}</p>;
  if (n === 0) return <p className="iphone-doux">{t("retouche.disposition.vide")}</p>;
  if (!choix) return <p className="iphone-doux">{t("retouche.disposition.attente")}</p>;
  return (
    <>
      <p className="iphone-doux">
        {n === 1 ? t("retouche.disposition.une") : t("retouche.disposition.n", { n })}
      </p>
      {choix.length <= 1 && <p>{t("retouche.disposition.seule")}</p>}
      <ul className="iphone-dispositions">
        {choix.map((c) => {
          const prise = estLaSienne(c, spread.template);
          const face = prise ? spread.template : faceFor(c.template, planche);
          return (
            <li key={c.cle}>
              <button
                className={prise ? "prise" : undefined}
                aria-label={prise ? t("retouche.choisie", { nom: c.libelle }) : c.libelle}
                onClick={() => onChoisir(c)}
              >
                <svg viewBox={`0 0 ${geom.w} ${geom.h}`} aria-hidden="true">
                  <rect className="feuille" width={geom.w} height={geom.h} />
                  <path className="pli" d={`M ${geom.w / 2} 0 V ${geom.h}`} />
                  {slotsFor(face, n, geom).map((r, i) => {
                    const a = carnetsFor(face, n, geom)[i]?.angle ?? 0;
                    return (
                      <rect
                        key={i}
                        className="photo"
                        x={r.x}
                        y={r.y}
                        width={r.w}
                        height={r.h}
                        transform={a ? `rotate(${-a} ${r.x + r.w / 2} ${r.y + r.h / 2})` : undefined}
                      />
                    );
                  })}
                </svg>
                <span>{c.libelle}</span>
              </button>
            </li>
          );
        })}
      </ul>
    </>
  );
}

/** Les photos qu'aucune planche ne montre, pour prendre la place d'une autre. */
function Reserve({
  album,
  planche,
  cell,
  onPrendre,
}: {
  album: Album;
  planche: number;
  cell: number;
  onPrendre: (c: Candidat) => void;
}) {
  const [candidats, setCandidats] = useState<Candidat[] | "panne" | null>(null);
  useEffect(() => {
    let vivant = true;
    reserveClassee(album, planche, cell).then(
      (r) => vivant && setCandidats(r.candidats),
      () => vivant && setCandidats("panne"),
    );
    return () => {
      vivant = false;
    };
  }, [album, planche, cell]);
  if (candidats === null) return <p className="iphone-doux">{t("retouche.remplacer.attente")}</p>;
  if (candidats === "panne") return <p>{t("retouche.remplacer.panne")}</p>;
  if (candidats.length === 0) return <p>{t("retouche.remplacer.vide")}</p>;
  return (
    <>
      <p className="iphone-doux">{t("retouche.remplacer.aide")}</p>
      <ul className="iphone-reserve">
        {candidats.map((c, i) => (
          <li key={c.src}>
            <CandidatBouton c={c} n={i + 1} onPrendre={onPrendre} />
          </li>
        ))}
      </ul>
    </>
  );
}

function CandidatBouton({
  c,
  n,
  onPrendre,
}: {
  c: Candidat;
  n: number;
  onPrendre: (c: Candidat) => void;
}) {
  const url = useVignette(c.src);
  const alerte = alerteDeCandidat(c);
  return (
    <button onClick={() => onPrendre(c)}>
      <img
        src={url}
        alt={t("retouche.photo.n", { n })}
        style={{ objectPosition: `${c.focal[0] * 100}% ${c.focal[1] * 100}%` }}
      />
      <span>{t(`retouche.raison.${c.raison}`)}</span>
      {alerte && <small>{phraseDAlerte(alerte, "reserve")}</small>}
    </button>
  );
}

/** Ce que la planche et la photo choisie disent d'elles. Un champ sans valeur
 *  ne s'écrit pas « — » : il se dit, ou il s'en va. */
function Lignes({
  album,
  planche,
  cell,
  rect,
  releve,
  styleDuTheme,
  onOutil,
  onObjets,
}: {
  album: Album;
  planche: number;
  cell: number | null;
  rect?: Rect;
  releve: ReturnType<typeof useReleve>;
  styleDuTheme?: string | null;
  onOutil: (o: Outil) => void;
  onObjets: () => void;
}) {
  const spread = album.spreads[planche];
  const slot = cell === null ? undefined : spread.slots[cell];
  const chapitre = chapitreDe(chapitres(album), planche);
  const disposition = useDispositions(album, planche, styleDuTheme)?.find(
    (c) => estLaSienne(c, spread.template),
  );
  const [fiche, setFiche] = useState<{ src: string; f: FichePhoto } | null>(null);
  const src = slot?.src;
  useEffect(() => {
    if (!src) return;
    let vivant = true;
    photoFiche(src).then(
      (f) => vivant && setFiche({ src, f }),
      () => {},
    );
    return () => {
      vivant = false;
    };
  }, [src]);
  const f = fiche && fiche.src === src ? fiche.f : null;
  const alertes =
    slot && rect
      ? badgesDe(slot.src, null, rect, 1, slot.zoom ?? 1, undefined, releve).alertes
      : [];
  const nomPhoto = src?.split("/").pop() ?? "";
  return (
    <dl className="iphone-lignes">
      {slot &&
        cell !== null &&
        (slot.caption || legendePossible(album, planche, cell) ? (
          <LigneAction
            nom={t("texte.legende")}
            verbe={t(slot.caption ? "retouche.modifier" : "retouche.ajouter")}
            onAction={() => onOutil("legende")}
          >
            {slot.caption ? <span dir="auto">{slot.caption}</span> : t("retouche.ligne.aucune")}
          </LigneAction>
        ) : (
          <Ligne nom={t("texte.legende")}>{t("texte.legende.sans.place")}</Ligne>
        ))}
      {spread.template === GARDE_TEMPLATE ? (
        <LigneAction
          nom={t("texte.titre")}
          verbe={t("retouche.modifier")}
          onAction={() => onOutil("couverture")}
        >
          <span dir="auto">{titreDuLivre(album)}</span>
        </LigneAction>
      ) : (
        estPageDeTexte(spread) && (
          <LigneAction
            nom={t("texte.page")}
            verbe={t(spread.text ? "retouche.modifier" : "retouche.ajouter")}
            onAction={() => onOutil("page")}
          >
            {spread.text ? (
              <span dir="auto" className="iphone-ligne-extrait">
                {spread.text}
              </span>
            ) : (
              t("retouche.ligne.aucun")
            )}
          </LigneAction>
        )
      )}
      {chapitrePossible(album, planche) && (
        <LigneAction
          nom={t("retouche.ligne.chapitre")}
          verbe={t(spread.caption ? "retouche.modifier" : "retouche.chapitre.commencer")}
          onAction={() => onOutil("chapitre")}
        >
          {chapitre ? (
            <span className="tag chap" dir="auto">
              {chapitre.titre}
            </span>
          ) : (
            t("retouche.ligne.aucun")
          )}
        </LigneAction>
      )}
      {cell === null && (
        <LigneAction
          nom={t("ouverture.titre")}
          verbe={t(modeleDe(spread) ? "retouche.modifier" : "ouverture.ligne")}
          onAction={() => onOutil("ouverture")}
        >
          {t("ouverture.ligne.note")}
        </LigneAction>
      )}
      {(spread.objets?.length ?? 0) > 0 && (
        <LigneAction
          nom={t("retouche.ligne.objets")}
          verbe={t("retouche.voir")}
          onAction={onObjets}
        >
          {spread.objets!.length === 1
            ? nomDObjet(spread.objets![0])
            : t("retouche.objets.n", { n: spread.objets!.length })}
        </LigneAction>
      )}
      {spread.slots.length > 0 && (
        <Ligne nom={t("retouche.disposition")}>
          {disposition?.libelle ??
            (spread.slots.length === 1
              ? t("gabarit.photos.une")
              : t("gabarit.photos", { n: spread.slots.length }))}
        </Ligne>
      )}
      {spread.edited && (
        <Ligne nom={t("retouche.ligne.etat")}>
          <span className="tag main">{t("retouche.ligne.main")}</span>
        </Ligne>
      )}
      {slot && (
        <Ligne nom={t("retouche.ligne.photo")}>
          <span aria-label={nomPhoto} role="text">
            {couperAuMilieu(nomPhoto)}
          </span>
          {f && momentDe(f) && <span className="iphone-doux">{momentDe(f)}</span>}
        </Ligne>
      )}
      {slot && (
        <Ligne nom={t("retouche.ligne.qualite")}>
          {alertes.length > 0
            ? alertes.map((a) => <span key={a.code}>{phraseDAlerte(a)}</span>)
            : releve
              ? t("retouche.qualite.bonne")
              : t("retouche.qualite.attente")}
        </Ligne>
      )}
    </dl>
  );
}

function Ligne({ nom, children }: { nom: string; children: ReactNode }) {
  return (
    <div>
      <dt>{nom}</dt>
      <dd>{children}</dd>
    </div>
  );
}

/** « 12 juin 2019, 19 h 12 », l'heure liée par des espaces insécables. */
function momentDe(f: FichePhoto): string | null {
  if (!f.taken_reliable) return null;
  const d = new Date(f.taken);
  if (Number.isNaN(d.getTime())) return null;
  const fr = langue() === "fr";
  const jour = new Intl.DateTimeFormat(fr ? "fr-FR" : "en-GB", {
    day: "numeric",
    month: "short",
    year: "numeric",
  }).format(d);
  const [h, m] = [String(d.getHours()), String(d.getMinutes()).padStart(2, "0")];
  return `${jour}, ${fr ? `${h}\u202fh\u202f${m}` : `${h.padStart(2, "0")}:${m}`}`;
}

/** Une feuille qui monte du bas. La planche reste visible au-dessus. */
function Feuille({
  titre,
  onFermer,
  children,
}: {
  titre: string;
  onFermer: () => void;
  children: ReactNode;
}) {
  return (
    <Dialogue
      titre={titre}
      onClose={onFermer}
      className="iphone-feuille-fond"
      panelClassName="iphone-feuille"
    >
      {children}
    </Dialogue>
  );
}

function OutilBouton({
  nom,
  icone,
  actif,
  eteint,
  onClick,
}: {
  nom: string;
  icone: ReactNode;
  actif?: boolean;
  eteint?: boolean;
  onClick: () => void;
}) {
  return (
    <button
      className={actif ? "actif" : undefined}
      aria-pressed={actif}
      disabled={eteint}
      onClick={onClick}
    >
      {icone}
      <span>{nom}</span>
    </button>
  );
}

const Trait = ({ d }: { d: string }) => (
  <svg viewBox="0 0 24 24" width="24" height="24" aria-hidden="true">
    <path d={d} fill="none" stroke="currentColor" strokeWidth="1.6" />
  </svg>
);
const IcoPermuter = () => <Trait d="M 4 8 H 19 M 15 4 L 19 8 L 15 12 M 20 16 H 5 M 9 12 L 5 16 L 9 20" />;
const IcoRecadrer = () => <Trait d="M 7 2 V 17 H 22 M 2 7 H 17 V 22" />;
const IcoDisposition = () => <Trait d="M 3 4 H 21 V 20 H 3 Z M 12 4 V 20 M 12 12 H 21" />;
const IcoPlus = () => <Trait d="M 12 4 V 20 M 4 12 H 20" />;
const IcoCrayon = () => <Trait d="M 4 20 L 5 15.5 L 16 4.5 L 19.5 8 L 8.5 19 Z M 13.5 7 L 17 10.5" />;
const IcoReglages = () => (
  <Trait d="M 3 7 H 12 M 18 7 H 21 M 3 17 H 6 M 12 17 H 21 M 12 7 A 3 3 0 1 0 18 7 A 3 3 0 1 0 12 7 M 6 17 A 3 3 0 1 0 12 17 A 3 3 0 1 0 6 17" />
);
const IcoCorbeille = () => <Trait d="M 4 7 H 20 M 9 7 V 4 H 15 V 7 M 6 7 L 7 20 H 17 L 18 7 M 10 11 V 16 M 14 11 V 16" />;
const IcoCoche = () => <Trait d="M 4 13 L 9.5 18.5 L 20 6" />;
const IcoCroix = () => <Trait d="M 5 5 L 19 19 M 19 5 L 5 19" />;
const IcoPoints = () => (
  <svg viewBox="0 0 24 24" width="24" height="24" aria-hidden="true">
    <g fill="currentColor">
      <circle cx="5" cy="12" r="1.8" />
      <circle cx="12" cy="12" r="1.8" />
      <circle cx="19" cy="12" r="1.8" />
    </g>
  </svg>
);
