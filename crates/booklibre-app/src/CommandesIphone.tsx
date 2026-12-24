// L'onglet Commandes de l'iPhone (8f, 8g) : les commandes passées depuis cet
// appareil, avec la même carte que l'écran Commander de l'ordinateur. On n'y
// commande pas encore (i6), donc l'état vide mène aux albums, jamais à un
// bouton sans suite.

import { useCallback, useEffect, useState, type ReactNode } from "react";
import { relaisRelire } from "./bridge";
import { aRelire, type IntentionVue } from "./commande";
import { CarteCommande } from "./CommandeView";
import { t, useLangue } from "./i18n";
import { Ecran } from "./IphoneView";

const FINIES = ["echec_remboursee", "annulee", "purgee", "abandonnee"];
/** Expédiée, annulée, commande de test : Cloudprinter n'y touche plus. */
const CODES_FINIS = [100, 500, 501];

/** Une commande à laquelle plus rien n'arrivera. Un état inconnu est encore
 *  en cours : mieux vaut le montrer en haut que le ranger trop tôt. */
export function terminee(i: IntentionVue): boolean {
  if (FINIES.includes(i.etat)) return true;
  return i.etat === "commandee" && i.dernier_code !== null && CODES_FINIS.includes(i.dernier_code);
}

/** Les commandes telles quelles, sans rien qui les lise : l'écran testable. */
export function CommandesIphoneVue({
  intentions,
  panne,
  onglets,
  onAlbums,
}: {
  /** `null` tant que la première lecture n'est pas revenue. */
  intentions: IntentionVue[] | null;
  panne: boolean;
  onglets: ReactNode;
  onAlbums: () => void;
}) {
  const lang = useLangue();
  const sections = [
    { cle: "iphone.cmd.encours" as const, liste: (intentions ?? []).filter((i) => !terminee(i)) },
    { cle: "iphone.cmd.terminees" as const, liste: (intentions ?? []).filter(terminee) },
  ].filter((s) => s.liste.length > 0);
  return (
    <Ecran onglets={onglets}>
      <h1 className="iphone-titre grand">{t("iphone.onglet.commandes")}</h1>
      {panne && (
        <p className="iphone-panne" role="alert">
          {t("iphone.cmd.panne")}
        </p>
      )}
      {intentions !== null && sections.length === 0 && !panne && (
        <div className="iphone-vide">
          <h2 className="iphone-accroche">{t("iphone.cmd.vide")}</h2>
          <p>{t("iphone.cmd.vide.texte")}</p>
          <p className="iphone-doux">{t("iphone.cmd.vide.pdf")}</p>
          <button className="iphone-secondaire" onClick={onAlbums}>
            {t("iphone.cmd.albums")}
          </button>
        </div>
      )}
      {sections.map((s) => (
        <section key={s.cle} className="iphone-commandes">
          <h2 className="iphone-section">{t(s.cle)}</h2>
          <ul>
            {s.liste.map((i) => (
              <CarteCommande key={i.id} i={i} langue={lang} />
            ))}
          </ul>
        </section>
      ))}
      {sections.length > 0 && <p className="iphone-doux">{t("iphone.cmd.pied")}</p>}
    </Ecran>
  );
}

export function CommandesIphone({ onglets, onAlbums }: { onglets: ReactNode; onAlbums: () => void }) {
  const [intentions, setIntentions] = useState<IntentionVue[] | null>(null);
  const [panne, setPanne] = useState(false);

  const relire = useCallback(async () => {
    try {
      const r = await relaisRelire();
      setIntentions(r.intentions);
      setPanne(r.erreur !== null);
    } catch {
      setIntentions((v) => v ?? []);
      setPanne(true);
    }
  }, []);

  useEffect(() => void relire(), [relire]);
  // Ce qui bouge seul se relit tant que l'onglet est ouvert, comme sur Mac.
  const bouge = aRelire(intentions ?? []).length > 0;
  useEffect(() => {
    if (!bouge) return;
    const id = window.setInterval(() => void relire(), 5000);
    return () => window.clearInterval(id);
  }, [bouge, relire]);

  return <CommandesIphoneVue intentions={intentions} panne={panne} onglets={onglets} onAlbums={onAlbums} />;
}
