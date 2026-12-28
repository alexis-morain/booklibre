// Les deux faces de la couverture sur iPhone, dessinées aux cotes du moteur
// (`cover.rs::draw_front`, `quatrieme.ts`) : l'écran montre ce que le livre
// imprimera, à une autre échelle.

import type { CSSProperties } from "react";
import {
  corpsPremiere,
  PT_MM,
  SUBTITLE_PT_AT_210,
  TITLE_INSET,
  TITLE_PT_AT_210,
  titreDuLivre,
  type Album,
  type Rect,
  type Slot,
} from "./album";
import { couleurValide, encreSurFond } from "./couleur";
import { fenetre } from "./cadre";
import { afficher, pile } from "./font";
import { premiereSurPhoto } from "./premiere";
import { filtreDe, useReglages } from "./reglages";
import { couvertureDe, poseQuatrieme, type Face } from "./textes";
import { useVignette } from "./useVignette";

const fondDe = (album: Album) => {
  const f = album.cover?.fond;
  return f && couleurValide(f) ? f : undefined;
};

/** Une boîte en millimètres, en parts du plat. */
const partDe = (r: Rect, w: number, h: number): CSSProperties => ({
  inset: "auto",
  left: `${(r.x / w) * 100}%`,
  top: `${(r.y / h) * 100}%`,
  width: `${(r.w / w) * 100}%`,
  height: `${(r.h / h) * 100}%`,
});

export function PhotoCadree({ slot, style }: { slot: Slot; style?: CSSProperties }) {
  useReglages();
  const url = useVignette(slot.src);
  const [x, y] = [`${slot.focal[0] * 100}%`, `${slot.focal[1] * 100}%`];
  const zoom = slot.zoom ?? 1;
  return (
    <span className="iphone-photo-cadree" style={style}>
      {url && (
        <img
          src={url}
          alt=""
          draggable={false}
          style={{
            objectPosition: `${x} ${y}`,
            transform: zoom > 1.001 ? `scale(${zoom})` : undefined,
            transformOrigin: `${x} ${y}`,
            filter: filtreDe(slot.src),
          }}
        />
      )}
    </span>
  );
}

export function ApercuPremiere({ album, face }: { album: Album; face: Face }) {
  const { w, h } = album.trim_mm;
  const cover = couvertureDe(album);
  const fond = fondDe(album);
  const titre = titreDuLivre(album);
  const sous = cover.subtitle ?? "";
  const corps = (pt: number, texte: string, famille?: string) =>
    corpsPremiere(pt, w, (mm) => face.mesure(texte, mm, famille));
  const x = w * TITLE_INSET;
  const y = h * (1 - TITLE_INSET);
  const sur = premiereSurPhoto({ w, h }, titre, sous, cover.photo ?? undefined, face.mesure, face.titres);
  const lignes = [
    { texte: sous, y, corps: corps(SUBTITLE_PT_AT_210, sous), famille: undefined, sur: sur.sousTitre },
    {
      texte: titre,
      // L'écart au sous-titre est celui du corps plein, même réduit.
      y: sous ? y - TITLE_PT_AT_210 * (w / 210) * PT_MM * 1.25 : y,
      corps: corps(TITLE_PT_AT_210, titre, face.titres),
      famille: face.titres,
      sur: sur.titre,
    },
  ];
  return (
    <span className="iphone-face" style={{ aspectRatio: `${w} / ${h}`, background: fond }}>
      {cover.photo && <PhotoCadree slot={cover.photo} style={partDe(fenetre({ x: 0, y: 0, w, h }, 0, cover.photo.cadre), w, h)} />}
      <svg viewBox={`0 0 ${w} ${h}`} aria-hidden="true">
        {lignes.map((l, i) => (
          <g key={i} fontSize={l.corps} fontFamily={pile(l.famille)}>
            {l.sur && (
              <text x={x + 0.45} y={l.y + 0.45} fill="#171410">
                {afficher(l.texte)}
              </text>
            )}
            <text x={x} y={l.y} fill={l.sur ? "#fcf7f0" : encreSurFond(fond)}>
              {afficher(l.texte)}
            </text>
          </g>
        ))}
      </svg>
    </span>
  );
}

export function ApercuQuatrieme({ album, face }: { album: Album; face: Face }) {
  const { w, h } = album.trim_mm;
  const cover = couvertureDe(album);
  const fond = fondDe(album);
  const q = poseQuatrieme(album, cover, face);
  return (
    <span className="iphone-face" style={{ aspectRatio: `${w} / ${h}`, background: fond }}>
      {q.photo && cover.back_photo && (
        <PhotoCadree
          slot={cover.back_photo.photo}
          style={partDe({ ...q.photo, y: h - q.photo.y - q.photo.h }, w, h)}
        />
      )}
      <svg viewBox={`0 0 ${w} ${h}`} aria-hidden="true">
        <g
          fontSize={q.taillePt * PT_MM}
          fontFamily={pile(face.quatrieme)}
          fill={encreSurFond(fond)}
        >
          {q.lignes.map((l, i) => (
            <text key={i} x={l.x} y={h - l.y}>
              {afficher(l.texte)}
            </text>
          ))}
        </g>
      </svg>
    </span>
  );
}
