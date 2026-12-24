// L'onglet Commandes de l'iPhone (8f, 8g) : les commandes passées depuis cet
// appareil, avec la même carte que l'écran Commander de l'ordinateur. On n'y
// commande pas encore (i6), donc l'état vide mène aux albums, jamais à un
// bouton sans suite.

import { useCallback, useEffect, useState, type ReactNode } from "react";
import { relaisRelire } from "./bridge";
import { aRelire, type CommandeVue, retirable } from "./commande";
import { CarteCommande, RELECTURE_MS } from "./CommandeView";
import { t } from "./i18n";
import { Ecran } from "./IphoneView";

/** Livrée, annulée, remboursée : Peecho n'y touche plus. */
const PAYEES_FINIES = ["DELIVERED", "CANCELLED", "REFUNDED"];

/** Une commande à laquelle plus rien n'arrivera. Un état inconnu est encore
 *  en cours : mieux vaut le montrer en haut que le ranger trop tôt. */
export function terminee(c: CommandeVue): boolean {
  if (c.commandes.length === 0) return retirable(c);
  return c.payable === null && c.commandes.every((p) => PAYEES_FINIES.includes(p.etat));
}

/** Les commandes telles quelles, sans rien qui les lise : l'écran testable. */
export function CommandesIphoneVue({
  commandes,
  panne,
  onglets,
  onAlbums,
}: {
  /** `null` tant que la première lecture n'est pas revenue. */
  commandes: CommandeVue[] | null;
  panne: boolean;
  onglets: ReactNode;
  onAlbums: () => void;
}) {
  const sections = [
    { cle: "iphone.cmd.encours" as const, liste: (commandes ?? []).filter((c) => !terminee(c)) },
    { cle: "iphone.cmd.terminees" as const, liste: (commandes ?? []).filter(terminee) },
  ].filter((s) => s.liste.length > 0);
  return (
    <Ecran onglets={onglets}>
      <h1 className="iphone-titre grand">{t("iphone.onglet.commandes")}</h1>
      {panne && (
        <p className="iphone-panne" role="alert">
          {t("iphone.cmd.panne")}
        </p>
      )}
      {commandes !== null && sections.length === 0 && !panne && (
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
            {s.liste.map((c) => (
              <CarteCommande key={c.id} c={c} />
            ))}
          </ul>
        </section>
      ))}
      {sections.length > 0 && <p className="iphone-doux">{t("iphone.cmd.pied")}</p>}
    </Ecran>
  );
}

export function CommandesIphone({ onglets, onAlbums }: { onglets: ReactNode; onAlbums: () => void }) {
  const [commandes, setCommandes] = useState<CommandeVue[] | null>(null);
  const [panne, setPanne] = useState(false);

  const relire = useCallback(async () => {
    try {
      const r = await relaisRelire();
      setCommandes(r.commandes);
      setPanne(r.erreur !== null);
    } catch {
      setCommandes((v) => v ?? []);
      setPanne(true);
    }
  }, []);

  useEffect(() => void relire(), [relire]);
  // Ce qui bouge seul se relit tant que l'onglet est ouvert, comme sur Mac.
  const bouge = aRelire(commandes ?? []).length > 0;
  useEffect(() => {
    if (!bouge) return;
    const id = window.setInterval(() => void relire(), RELECTURE_MS);
    return () => window.clearInterval(id);
  }, [bouge, relire]);

  return <CommandesIphoneVue commandes={commandes} panne={panne} onglets={onglets} onAlbums={onAlbums} />;
}
