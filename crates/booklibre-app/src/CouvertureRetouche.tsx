// La couverture sur iPhone (i4c, maquette 5b) : la première en grand, ce qui
// s'y écrit, sa photo, puis la quatrième. Chaque ligne dit ce qu'elle porte et
// ce que son bouton fait ; rien à enregistrer, tout s'écrit à mesure.

import { useMemo } from "react";
import {
  coverSheet,
  SPINE_TEXT_MIN_MM,
  surfacePhotoCouverture,
  titreDuLivre,
  type Album,
} from "./album";
import type { Printer } from "./bridge";
import { fenetre, surface } from "./cadre";
import { ApercuPremiere, ApercuQuatrieme } from "./CouvertureApercu";
import { langue, t, type Cle } from "./i18n";
import { alerteDeCouverture, phraseDAlerte, useReleve } from "./photos";
import { LigneAction } from "./LigneAction";
import type { avecCadre } from "./quatrieme";
import type { Outil } from "./retouche";
import { couvertureDe, type Face } from "./textes";
import { LazyThumb } from "./TriView";

export function CouvertureCorps({
  album,
  profil,
  face,
  onOutil,
  onRetirerPhoto,
  onPlacePhoto,
}: {
  album: Album;
  profil: Printer | null;
  face: Face;
  onOutil: (o: Outil) => void;
  /** Retirer la photo de la quatrième. */
  onRetirerPhoto: () => void;
  /** Sa taille ou sa position, un pas d'annulation. */
  onPlacePhoto: (place: Parameters<typeof avecCadre>[1]) => void;
}) {
  const cover = couvertureDe(album);
  const releve = useReleve();
  const alerte =
    cover.photo && profil
      ? alerteDeCouverture(
          cover.photo.src,
          fenetre(cover.photo.cadre, surface({ x: 0, y: 0, ...surfacePhotoCouverture(album, profil) })),
          profil.min_ppi,
          releve,
        )
      : null;
  const dos = profil ? coverSheet(album, profil).spine?.[1] : undefined;
  const mm = dos?.toFixed(1).replace(".", langue() === "fr" ? "," : ".");
  const verso = cover.back_text ?? "";
  const verbe = (rempli: boolean) => t(rempli ? "retouche.modifier" : "retouche.ajouter");
  return (
    <>
      <div className="iphone-retouche-table iphone-couv-table" aria-hidden="true">
        <ApercuPremiere album={album} face={face} />
      </div>
      <dl className="iphone-lignes">
        <LigneAction nom={t("texte.titre")} verbe={verbe(true)} onAction={() => onOutil("titre")}>
          <span dir="auto">{titreDuLivre(album)}</span>
        </LigneAction>
        <LigneAction
          nom={t("texte.sousTitre")}
          verbe={verbe(!!cover.subtitle)}
          onAction={() => onOutil("sousTitre")}
        >
          {cover.subtitle ? <span dir="auto">{cover.subtitle}</span> : t("retouche.ligne.aucun")}
        </LigneAction>
        <LigneAction
          nom={t("couv.photo")}
          verbe={t(cover.photo ? "couv.changer" : "couv.choisir")}
          onAction={() => onOutil("photoPremiere")}
          autre={
            cover.photo && { verbe: t("retouche.recadrer"), onAction: () => onOutil("cadrePremiere") }
          }
        >
          {!cover.photo
            ? t("couv.photo.manque")
            : alerte
              ? phraseDAlerte(alerte, "couverture")
              : null}
        </LigneAction>
        {profil && (
          <LigneAction nom={t("couv.dos")}>
            {mm === undefined
              ? t("couv.dos.imprimeur")
              : t(dos! >= SPINE_TEXT_MIN_MM ? "couv.dos.titre" : "couv.dos.mince", { mm })}
          </LigneAction>
        )}
      </dl>
      <h2 className="iphone-couv-verso">{t("couv.quatrieme")}</h2>
      <div className="iphone-retouche-table iphone-couv-table" aria-hidden="true">
        <ApercuQuatrieme album={album} face={face} />
      </div>
      <dl className="iphone-lignes">
        <LigneAction
          nom={t("couv.texte")}
          verbe={verbe(verso !== "")}
          onAction={() => onOutil("quatrieme")}
        >
          {verso ? (
            <span dir="auto" className="iphone-ligne-extrait">
              {verso}
            </span>
          ) : (
            t("retouche.ligne.aucun")
          )}
        </LigneAction>
        <LigneAction
          nom={t("couv.photo")}
          verbe={t(cover.back_photo ? "couv.changer" : "retouche.ajouter")}
          onAction={() => onOutil("photoQuatrieme")}
          autre={
            cover.back_photo && {
              verbe: t("retouche.recadrer"),
              onAction: () => onOutil("cadreQuatrieme"),
            }
          }
          retirer={
            cover.back_photo && { verbe: t("couv.retirer"), onAction: onRetirerPhoto }
          }
        >
          {cover.back_photo ? null : t("retouche.ligne.aucune")}
        </LigneAction>
      </dl>
      {cover.back_photo && (
        <>
          <Choix
            nom="couverture.q.taille"
            valeurs={["petite", "moyenne", "grande"]}
            courante={cover.back_photo.taille ?? "moyenne"}
            onChoisir={(taille) => onPlacePhoto({ taille })}
          />
          <Choix
            nom="couverture.q.position"
            valeurs={["haut", "centre", "bas"]}
            courante={cover.back_photo.position ?? "haut"}
            onChoisir={(position) => onPlacePhoto({ position })}
          />
        </>
      )}
    </>
  );
}

/** Un choix parmi trois, dans les mots de l'ordinateur. */
function Choix<V extends string>({
  nom,
  valeurs,
  courante,
  onChoisir,
}: {
  nom: "couverture.q.taille" | "couverture.q.position";
  valeurs: readonly V[];
  courante: V;
  onChoisir: (v: V) => void;
}) {
  return (
    <>
      <h3 id={nom} className="iphone-couv-choix">
        {t(nom)}
      </h3>
      <div className="iphone-langues iphone-tailles" role="radiogroup" aria-labelledby={nom}>
        {valeurs.map((v) => (
          <button
            key={v}
            role="radio"
            aria-checked={v === courante}
            className="iphone-langue"
            onClick={() => v !== courante && onChoisir(v)}
          >
            {t(`${nom}.${v}` as Cle)}
          </button>
        ))}
      </div>
    </>
  );
}

/** Les photos de l'album, pour la première ou la quatrième. Une photo trop
 *  petite s'offre quand même : elle le dit. */
export function ChoixPhoto({
  album,
  profil,
  face,
  onPrendre,
}: {
  album: Album;
  profil: Printer | null;
  face: "premiere" | "quatrieme";
  onPrendre: (src: string) => void;
}) {
  const releve = useReleve();
  const cover = couvertureDe(album);
  const prise = face === "premiere" ? cover.photo?.src : cover.back_photo?.photo.src;
  const srcs = useMemo(
    () => [...new Set(album.spreads.flatMap((s) => s.slots.map((x) => x.src)))],
    [album],
  );
  const surface = face === "premiere" && profil ? surfacePhotoCouverture(album, profil) : null;
  if (srcs.length === 0) return <p>{t("couv.sans.photo")}</p>;
  return (
    <ul className="iphone-reserve iphone-choix-photo">
      {srcs.map((src, i) => {
        const nom = t("retouche.photo.n", { n: i + 1 });
        const alerte =
          surface && profil ? alerteDeCouverture(src, surface, profil.min_ppi, releve) : null;
        return (
          <li key={src}>
            <button
              className={src === prise ? "prise" : undefined}
              aria-label={
                (src === prise ? t("retouche.choisie", { nom }) : nom) +
                (alerte ? `, ${phraseDAlerte(alerte, "couverture")}` : "")
              }
              onClick={() => onPrendre(src)}
            >
              <LazyThumb src={src} />
              {src === prise && <span>{t("couv.choisie")}</span>}
              {alerte && <small>{phraseDAlerte(alerte, "couverture")}</small>}
            </button>
          </li>
        );
      })}
    </ul>
  );
}
