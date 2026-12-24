// L'onglet Commandes de l'iPhone (8f, 8g) : les commandes passées depuis cet
// appareil, avec la même carte et les mêmes gestes que l'écran Commander.
// L'état vide mène aux albums : c'est d'un album qu'on commande.

import { useEffect, type ReactNode } from "react";
import { type CommandeVue, retirable } from "./commande";
import { CarteCommande } from "./CommandeView";
import { EtatGestes, type Gestes, QuestionGestes, useGestes } from "./GestesCommande";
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
  gestes: g,
  onglets,
  onAlbums,
}: {
  /** `null` tant que la première lecture n'est pas revenue. */
  commandes: CommandeVue[] | null;
  panne: boolean;
  gestes?: Pick<Gestes, "occupe" | "envoi" | "erreur" | "continuer" | "abandonner" | "retirer">;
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
      {g && <EtatGestes g={g} />}
      {commandes !== null && sections.length === 0 && !panne && (
        <div className="iphone-vide">
          <h2 className="iphone-accroche">{t("iphone.cmd.vide")}</h2>
          <p>{t("iphone.cmd.vide.texte")}</p>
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
              <CarteCommande
                key={c.id}
                c={c}
                envoi={g?.envoi?.id === c.id ? g.envoi.progres : null}
                occupe={g?.occupe != null}
                onSuite={g && (() => g.continuer(c))}
                onAbandonner={g && (() => g.abandonner(c.id))}
                onRetirer={g && (() => g.retirer(c.id))}
              />
            ))}
          </ul>
        </section>
      ))}
      {sections.length > 0 && <p className="iphone-doux">{t("iphone.cmd.pied")}</p>}
    </Ecran>
  );
}

export function CommandesIphone({ onglets, onAlbums }: { onglets: ReactNode; onAlbums: () => void }) {
  const g = useGestes();
  const { relire } = g;
  useEffect(() => void relire(), [relire]);
  return (
    <>
      <CommandesIphoneVue
        commandes={g.commandes}
        panne={g.panne}
        gestes={g}
        onglets={onglets}
        onAlbums={onAlbums}
      />
      <QuestionGestes g={g} />
    </>
  );
}
