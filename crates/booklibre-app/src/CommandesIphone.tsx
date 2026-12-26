// L'onglet Commandes de l'iPhone (8f, 8g) et le suivi d'une commande (8c) :
// les commandes passées depuis cet appareil, une ligne chacune, qui s'ouvre
// sur la même carte et les mêmes gestes que l'écran Commander. L'état vide
// mène aux albums : c'est d'un album qu'on commande.

import { useEffect, useRef, useState, type ReactNode } from "react";
import { type CommandeVue, nomFinition, phraseCommande, phrasePayee, referenceCourte, retirable } from "./commande";
import { CarteCommande, dateDite } from "./CommandeView";
import { EtatGestes, type Gestes, QuestionGestes, useGestes } from "./GestesCommande";
import { t, useLangue } from "./i18n";
import { Ecran, Retour, Titre } from "./IphoneView";

/** Livrée, annulée, remboursée : Peecho n'y touche plus. */
const PAYEES_FINIES = ["DELIVERED", "CANCELLED", "REFUNDED"];

/** Une commande à laquelle plus rien n'arrivera. Un état inconnu est encore
 *  en cours : mieux vaut le montrer en haut que le ranger trop tôt. */
export function terminee(c: CommandeVue): boolean {
  if (c.commandes.length === 0) return retirable(c);
  // Le relais a cessé de la suivre, quel que soit le dernier état de Peecho.
  if (c.payable === null && ["terminee", "arretee", "purgee"].includes(c.etat)) return true;
  return c.payable === null && c.commandes.every((p) => PAYEES_FINIES.includes(p.etat));
}

type GestesVue = Pick<Gestes, "occupe" | "envoi" | "erreur" | "continuer" | "abandonner" | "retirer">;

/** Une commande dans la liste : le livre, où il en est, de quand elle date. */
function Ligne({
  c,
  envoi,
  rappelee,
  onOuvrir,
}: {
  c: CommandeVue;
  envoi: boolean;
  /** On revient de son suivi : elle reprend le focus. */
  rappelee: boolean;
  onOuvrir: () => void;
}) {
  const langue = useLangue();
  const ref = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    if (rappelee) ref.current?.focus();
  }, [rappelee]);
  const phrases = c.commandes.map(phrasePayee);
  // La phrase d'une page encore payable est longue : le suivi la dit en entier.
  if (c.payable !== null && c.etat !== "abandonnee") phrases.push(t("iphone.cmd.attente"));
  else if (phrases.length === 0 || c.payable !== null) phrases.push(phraseCommande(c, langue));
  return (
    <li>
      <button ref={ref} className="iphone-cmd-ligne" onClick={onOuvrir}>
        <span className="iphone-cmd-corps">
          <span className="iphone-cmd-nom">
            {nomFinition(c.finition)} · {t("envoi.livre.pages", { n: c.pages })}
          </span>
          {(envoi ? [t("commande.envoi")] : phrases).map((p, k) => (
            <span key={k}>{p}</span>
          ))}
          <span className="iphone-cmd-date">
            {[dateDite(c.date, langue), referenceCourte(c.id), c.mode === "sandbox" && t("commande.badge.test")]
              .filter(Boolean)
              .join(" · ")}
          </span>
        </span>
        <svg viewBox="0 0 12 20" width="9" height="15" aria-hidden="true">
          <path d="M 2 2 L 10 10 L 2 18" fill="none" stroke="currentColor" strokeWidth="2" />
        </svg>
      </button>
    </li>
  );
}

/** Les commandes telles quelles, sans rien qui les lise : l'écran testable. */
export function CommandesIphoneVue({
  commandes,
  panne,
  gestes: g,
  rappelee = null,
  onglets,
  onAlbums,
  onOuvrir,
}: {
  /** `null` tant que la première lecture n'est pas revenue. */
  commandes: CommandeVue[] | null;
  panne: boolean;
  gestes?: GestesVue;
  rappelee?: string | null;
  onglets: ReactNode;
  onAlbums: () => void;
  onOuvrir: (id: string) => void;
}) {
  const sections = [
    { cle: "iphone.cmd.encours" as const, liste: (commandes ?? []).filter((c) => !terminee(c)) },
    { cle: "iphone.cmd.terminees" as const, liste: (commandes ?? []).filter(terminee) },
  ].filter((s) => s.liste.length > 0);
  return (
    <Ecran onglets={onglets}>
      <h1 className="iphone-titre grand">{t("iphone.onglet.commandes")}</h1>
      {panne && <Panne />}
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
        <section key={s.cle} className="iphone-cmd-liste">
          <h2 className="iphone-section">{t(s.cle)}</h2>
          <ul>
            {s.liste.map((c) => (
              <Ligne
                key={c.id}
                c={c}
                envoi={g?.envoi?.id === c.id}
                rappelee={rappelee === c.id}
                onOuvrir={() => onOuvrir(c.id)}
              />
            ))}
          </ul>
        </section>
      ))}
      {sections.length > 0 && <p className="iphone-doux">{t("iphone.cmd.pied")}</p>}
    </Ecran>
  );
}

function Panne() {
  return (
    <p className="iphone-panne" role="alert">
      {t("iphone.cmd.panne")}
    </p>
  );
}

/** Le suivi d'une commande (8c) : sa frise, debout, et ses gestes. */
export function SuiviIphoneVue({
  c,
  panne,
  gestes: g,
  onglets,
  onRetour,
}: {
  c: CommandeVue;
  panne: boolean;
  gestes: GestesVue;
  onglets: ReactNode;
  onRetour: () => void;
}) {
  return (
    <Ecran
      // Un geste en cours finit ici : la page de paiement s'ouvrirait sinon
      // par-dessus un autre écran.
      gauche={g.occupe ? undefined : <Retour vers={t("iphone.onglet.commandes")} onRetour={onRetour} />}
      titre={t("commande.etape.suivi")}
      onglets={g.occupe ? undefined : onglets}
    >
      <Titre>{t("iphone.commande.suivi")}</Titre>
      {panne && <Panne />}
      <EtatGestes g={g} />
      <div className="iphone-commandes iphone-suivi">
        <ul>
          <CarteCommande
            c={c}
            envoi={g.envoi?.id === c.id ? g.envoi.progres : null}
            occupe={g.occupe !== null}
            onSuite={() => g.continuer(c)}
            onAbandonner={() => g.abandonner(c.id)}
            onRetirer={() => void g.retirer(c.id)}
          />
        </ul>
      </div>
      <p className="iphone-doux">{t("iphone.cmd.pied")}</p>
    </Ecran>
  );
}

export function CommandesIphone({ onglets, onAlbums }: { onglets: ReactNode; onAlbums: () => void }) {
  const g = useGestes();
  const { relire } = g;
  const [ouverte, setOuverte] = useState<string | null>(null);
  const [rappelee, setRappelee] = useState<string | null>(null);
  useEffect(() => void relire(), [relire]);
  // Une commande retirée n'est plus dans la liste : son suivi se referme seul.
  const c = g.commandes?.find((x) => x.id === ouverte);
  return (
    <>
      {c ? (
        <SuiviIphoneVue
          c={c}
          panne={g.panne}
          gestes={g}
          onglets={onglets}
          onRetour={() => {
            setRappelee(c.id);
            setOuverte(null);
          }}
        />
      ) : (
        <CommandesIphoneVue
          commandes={g.commandes}
          panne={g.panne}
          gestes={g}
          rappelee={rappelee}
          onglets={onglets}
          onAlbums={onAlbums}
          onOuvrir={setOuverte}
        />
      )}
      <QuestionGestes g={g} />
    </>
  );
}
