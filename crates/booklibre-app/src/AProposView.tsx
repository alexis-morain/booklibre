// À propos. What the software is, under which licence, and what travels
// inside it that belongs to somebody else.
//
// Three of those are obligations, not courtesies. The Source Sans 3 face
// ships under the SIL Open Font License, the sRGB profile under the ICC's own
// redistribution terms, and the GeoNames gazetteer under CC BY 4.0, whose one
// condition is that the source be credited. An attribution dropped by
// inattention is a licence violation, so it is written here, in the binary,
// where nobody can lose it.

import { useEffect, useState } from "react";
import { aboutData, AboutData, ouvrirConfidentialite } from "./bridge";
import { Dialogue } from "./Dialogue";
import { Cle, t } from "./i18n";
import { ornements } from "./ornement";
import { attributions, useStickers } from "./sticker";

/** The assets the engine embeds, each with the terms it travels under.
 *  Names and licences are proper nouns; descriptions translate, and so does
 *  the one licence line that carries a sentence. */
const ACTIFS: [string, () => string, Cle][] = [
  ["Source Sans 3", () => "SIL Open Font License 1.1, Adobe", "apropos.police.quoi"],
  ["Cormorant Garamond", () => "SIL Open Font License 1.1, The Cormorant Project Authors", "apropos.policesthemes.quoi"],
  ["EB Garamond", () => "SIL Open Font License 1.1, The EB Garamond Project Authors", "apropos.policesthemes.quoi"],
  ["Fraunces", () => "SIL Open Font License 1.1, The Fraunces Project Authors", "apropos.policesthemes.quoi"],
  ["Nunito", () => "SIL Open Font License 1.1, The Nunito Project Authors", "apropos.policesthemes.quoi"],
  ["Caveat", () => "SIL Open Font License 1.1, The Caveat Project Authors", "apropos.policesthemes.quoi"],
  ["Work Sans", () => "SIL Open Font License 1.1, The Work Sans Project Authors", "apropos.policesthemes.quoi"],
  ["sRGB2014.icc", () => t("apropos.icc.licence"), "apropos.icc.quoi"],
  [
    "GeoNames cities5000",
    () => "Creative Commons Attribution 4.0",
    "apropos.geonames.quoi",
  ],
  // Le fond des cartes d'un voyage est toujours dans le moteur (l'actif
  // embarqué) : la courtoisie « Made with Natural Earth » qu'il demande sans
  // l'exiger.
  ["Natural Earth", () => t("apropos.carte.licence"), "apropos.carte.quoi"],
];

/** Where the software lives and who answers. Written out, not linked: the
 *  only addresses this window opens are fixed in Rust, and a mail address
 *  copied by hand is all a contact needs. */
export const SITE = "booklibre.app";
export const CONTACT = "hello@booklibre.app";

/** The ornament pack is credited only when it is there.
 *
 *  An engine older than this window sends no pack, and that state is
 *  reachable: crediting an absent pack would be a lie in the one screen whose
 *  whole job is to tell the truth about what travels inside. Its per-asset
 *  detail lives in `assets/ornements/LICENCES.md`, generated, and never
 *  restated by hand. */
export function actifs(): [string, () => string, Cle][] {
  const liste = ACTIFS.slice();
  if (ornements().length > 0) {
    liste.push([
      "Ornements typographiques",
      () => t("apropos.ornements.licence"),
      "apropos.ornements.quoi",
    ]);
  }
  // Les stickers : une ligne par pack **proposé**, licence et auteur lus de
  // ses métadonnées. Le pack d'essai n'est jamais proposé, donc jamais crédité.
  for (const a of attributions()) {
    liste.push([
      t("apropos.stickers.nom", { pack: a.pack }),
      () => `${a.licences.join(", ")}, ${a.auteurs.join(", ")}`,
      "apropos.stickers.quoi",
    ]);
  }
  return liste;
}

export function AProposView({
  onClose,
  onErreur,
}: {
  onClose: () => void;
  onErreur: (e: unknown) => void;
}) {
  const [data, setData] = useState<AboutData | null>(null);
  const [notices, setNotices] = useState(false);
  // Le pack arrive après le premier rendu : les crédits se refont avec lui.
  useStickers();

  useEffect(() => {
    aboutData().then(setData, () => setData(null));
  }, []);

  return (
    <Dialogue titre={t("apropos.titre")} onClose={onClose} panelClassName="apropos-panel">

        <p className="apropos-version">
          {t("apropos.version", { version: data?.version ?? "…" })}{" "}
          <strong>{t("apropos.licence")}</strong>.
        </p>
        <p className="apropos-quoi">{t("apropos.quoi")}</p>
        <p className="apropos-contact">
          {t("apropos.site")} {SITE} · {t("apropos.contact")} {CONTACT}
        </p>

        <h3>{t("apropos.actifs")}</h3>
        <ul className="apropos-actifs">
          {actifs().map(([nom, licence, quoi]) => (
            <li key={nom}>
              <span className="apropos-actif-nom">{nom}</span>
              <span className="apropos-actif-licence">{licence()}</span>
              <span className="apropos-actif-quoi">{t(quoi)}</span>
            </li>
          ))}
        </ul>
        <p className="apropos-attribution">{t("apropos.attribution")}</p>

        <p className="apropos-actions">
          {/* Ce que l'app fait de vos données, sur le site : rien. La revue du
              Mac App Store (5.1.1) veut ce lien dans l'app, et il ne coûte
              rien au DMG. */}
          <button className="link" onClick={() => ouvrirConfidentialite().catch(onErreur)}>
            {t("apropos.confidentialite")}
          </button>{" "}
          <button className="link" onClick={() => setNotices((n) => !n)}>
            {notices ? t("apropos.notices.masquer") : t("apropos.notices.voir")}
          </button>
        </p>
        {notices && (
          <pre className="apropos-notices">
            {data?.notices?.trim() || t("apropos.notices.absentes")}
          </pre>
        )}
    </Dialogue>
  );
}
