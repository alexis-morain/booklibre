// La taille et la police d'un texte de la couverture : la rangée de
// l'ordinateur et la feuille de l'iPhone. Les règles sont dans
// `styleCouverture.ts` ; chaque geste est une couverture neuve, un pas
// d'annulation.

import { useMemo, useState } from "react";
import type { Album, Cover, Police } from "./album";
import { Rangee } from "./AjoutsIphone";
import { Signe } from "./Fleches";
import { policesDeFamille, poserPoliceObjet, type PoliceOfferte, type Printer } from "./bridge";
import { ChoixPolice } from "./ChoixPolice";
import { ApercuPremiere, ApercuQuatrieme } from "./CouvertureApercu";
import { faceObjetManque, oublierFaceObjet } from "./font";
import { langue, t } from "./i18n";
import { ListePolices } from "./ListePolices";
import { faceReguliere, nomLisible } from "./police";
import { poserPremiere } from "./premiere";
import {
  avecPolice,
  avecTaille,
  policeDe,
  tailleDuFormat,
  tailleReglee,
  tailleVoisine,
  TAILLES,
  type TexteCouverture,
} from "./styleCouverture";
import { Contenir, faceDe } from "./TexteView";
import { aEcrire, couvertureDe, ecrireTexte, lireTexte, relireBrouillon, tient } from "./textes";

const enPoints = (pt: number) =>
  String(Math.round(pt * 10) / 10).replace(".", langue() === "fr" ? "," : ".");

/** Ce qu'un texte sans police à lui suit : le titre a celle des titres. */
const suivie = (quoi: TexteCouverture) =>
  quoi === "titre"
    ? { libelle: t("couverture.police.titres"), note: t("couverture.police.titres.note") }
    : { libelle: t("couverture.q.police.livre"), note: t("couverture.q.police.livre.note") };

/** La taille réglée est plus grande que ce qui tient : ce que le livre imprime. */
const reduit = (pt: number, imprimee: number | undefined) =>
  imprimee !== undefined && imprimee < pt - 0.05
    ? t("couverture.taille.reduite", { pt: enPoints(imprimee) })
    : null;

export function TexteReglages({
  quoi,
  cover,
  trimW,
  imprimee,
  polices,
  onPolices,
  onCover,
}: {
  quoi: TexteCouverture;
  cover: Cover;
  trimW: number;
  /** Le corps que le livre imprimera, quand il peut être réduit. */
  imprimee?: number;
  polices: PoliceOfferte[];
  /** Les faces de la machine, lues à la première ouverture de la liste. */
  onPolices: () => void;
  onCover: (c: Cover) => void;
}) {
  const [liste, setListe] = useState(false);
  const [filtre, setFiltre] = useState("");
  const [erreur, setErreur] = useState<string | null>(null);
  const police = policeDe(cover, quoi);
  const offerte = police ? polices.find((p) => p.postscript === police.postscript) : undefined;
  const defaut = tailleDuFormat(quoi, trimW);
  const taille = tailleReglee(cover, quoi);
  const note = reduit(taille ?? defaut, imprimee);

  const poser = async (p: PoliceOfferte | null) => {
    if (!p) return;
    setErreur(null);
    try {
      const posee = await poserPoliceObjet(p.rang);
      if (faceObjetManque(posee.fichier)) oublierFaceObjet(posee.fichier);
      setListe(false);
      if (police?.fichier === posee.fichier) return;
      onCover(avecPolice(cover, quoi, posee));
    } catch (e) {
      setErreur(String(e));
    }
  };

  return (
    <>
      <button
        type="button"
        className="link"
        aria-expanded={liste}
        onClick={() => {
          if (!liste) onPolices();
          setListe(!liste);
        }}
      >
        {t("ajout.police")} : {police ? (offerte?.famille ?? nomLisible(police)) : suivie(quoi).libelle}
      </button>
      <label className="cover-q-groupe">
        <span className="cover-q-libelle">{t("couverture.q.texte.taille")}</span>
        <select
          value={taille === undefined ? "" : String(taille)}
          onChange={(e) =>
            onCover(avecTaille(cover, quoi, e.target.value === "" ? null : Number(e.target.value)))
          }
        >
          <option value="">{t("couverture.q.texte.taille.format", { pt: enPoints(defaut) })}</option>
          {TAILLES[quoi].map((pt) => (
            <option key={pt} value={String(pt)}>
              {t("couverture.q.texte.taille.pt", { pt: enPoints(pt) })}
            </option>
          ))}
          {taille !== undefined && !TAILLES[quoi].includes(taille) && (
            <option value={String(taille)}>
              {t("couverture.q.texte.taille.pt", { pt: enPoints(taille) })}
            </option>
          )}
        </select>
      </label>
      {note && <span className="cover-q-note">{note}</span>}
      {police && faceObjetManque(police.fichier) && (
        <p className="cover-q-alerte">{t("couverture.police.manque")}</p>
      )}
      {erreur && <p className="cover-q-alerte">{erreur}</p>}
      {liste && (
        <div className="cover-q-polices">
          <ListePolices
            polices={polices}
            projet={{
              ...suivie(quoi),
              choisi: !police,
              onChoisir: () => {
                setListe(false);
                if (police) onCover(avecPolice(cover, quoi, null));
              },
            }}
            estChoisie={(p, genre) =>
              !!police &&
              (genre === "voix" ? p.famille === offerte?.famille : p.postscript === police.postscript)
            }
            onVoix={(p) =>
              void policesDeFamille(p.famille).then(
                (faces) => poser(faceReguliere(faces)),
                (e) => setErreur(String(e)),
              )
            }
            onFace={(p) => void poser(p)}
            filtre={filtre}
            onFiltre={setFiltre}
          />
        </div>
      )}
    </>
  );
}

/** La feuille de l'iPhone : le résultat en tête, phrase en cours comprise. */
export function StyleTexteCouverture({
  album,
  cle,
  quoi,
  profil,
  onCover,
}: {
  album: Album;
  /** L'album, pour retrouver la frappe qui attend. */
  cle: string;
  quoi: TexteCouverture;
  profil: Printer | null;
  onCover: (edit: (c: Cover) => Cover) => void;
}) {
  const face = useMemo(() => faceDe(album, profil), [album, profil]);
  const essai = useMemo(() => {
    const brouillon = relireBrouillon(cle, album, { quoi });
    return brouillon === null
      ? album
      : ecrireTexte(album, { quoi }, aEcrire(album, { quoi }, brouillon, face));
  }, [album, cle, quoi, face]);
  const cover = couvertureDe(essai);
  const { w, h } = album.trim_mm;
  const reglee = tailleReglee(cover, quoi);
  const pt = reglee ?? tailleDuFormat(quoi, w);
  const pose = poserPremiere(essai, face.mesure, { titre: face.titres, sousTitre: face.sousTitre });
  const imprimee = quoi === "titre" ? pose.titrePt : quoi === "sousTitre" ? pose.sousTitrePt : pt;
  const note = reduit(pt, imprimee);
  const police = policeDe(cover, quoi);
  // Réduite, la ligne remplit déjà sa place : plus grand ne changerait rien, et
  // plus petit part de ce qui s'imprime.
  const moins = tailleVoisine(quoi, imprimee, -1);
  const plus = note ? null : tailleVoisine(quoi, pt, 1);
  const bouton = (nom: string, d: string, vers: number | null) => (
    <button
      aria-label={nom}
      disabled={vers === null}
      onClick={() => onCover((c) => avecTaille(c, quoi, vers))}
    >
      <Signe d={d} />
    </button>
  );
  return (
    <>
      <div className="iphone-apercu-legende iphone-apercu-couv">
        <Contenir rapport={w / h}>
          {() =>
            quoi === "quatrieme" ? (
              <ApercuQuatrieme album={essai} face={face} />
            ) : (
              <ApercuPremiere album={essai} face={face} />
            )
          }
        </Contenir>
      </div>
      <Rangee nom={t("ajout.taille")} valeur={t("ajout.taille.pt", { n: enPoints(pt) })}>
        {bouton(t("ajout.plus.petit"), "M 5 12 H 19", moins)}
        {bouton(t("ajout.plus.grand"), "M 5 12 H 19 M 12 5 V 19", plus)}
        <button
          className="large"
          disabled={reglee === undefined}
          onClick={() => onCover((c) => avecTaille(c, quoi, null))}
        >
          {t("couverture.taille.format")}
        </button>
      </Rangee>
      {note && <p className="iphone-doux">{note}</p>}
      {quoi === "quatrieme" && !tient(essai, { quoi }, lireTexte(essai, { quoi }), face) && (
        <p className="iphone-alerte-ajout">{t("texte.trop.dit")}</p>
      )}
      <h3 className="theme-titre">{t("ajout.police")}</h3>
      {police && faceObjetManque(police.fichier) && (
        <p className="iphone-alerte-ajout">{t("couverture.police.manque")}</p>
      )}
      <div className="iphone-polices">
        <ChoixPolice
          police={police}
          livre={suivie(quoi)}
          onPolice={(p: Police | null) => onCover((c) => avecPolice(c, quoi, p))}
        />
      </div>
    </>
  );
}
