import type { ReactNode } from "react";
import { t } from "./i18n";

type Action = { verbe: string; onAction: () => void };

/** Une ligne qui dit ce que la planche porte et, à côté, le verbe qui la
 *  change. Lu seul, un « Modifier » ne dit pas quoi : son nom le précise. */
export function LigneAction({
  nom,
  children,
  verbe,
  onAction,
  autre,
  retirer,
}: {
  nom: string;
  children?: ReactNode;
  verbe?: string;
  onAction?: () => void;
  autre?: Action;
  retirer?: Action;
}) {
  const actions = [verbe && onAction ? { verbe, onAction } : null, autre, retirer].filter(
    (a): a is Action => !!a,
  );
  return (
    <div className="iphone-ligne-action">
      <dt>{nom}</dt>
      <dd>
        {children && <span className="iphone-ligne-valeur">{children}</span>}
        {actions.length > 0 && (
          <span className="iphone-ligne-verbes">
            {actions.map((a) => (
              <button key={a.verbe} aria-label={t("retouche.action.nom", { verbe: a.verbe, nom })} onClick={a.onAction}>
                {a.verbe}
              </button>
            ))}
          </span>
        )}
      </dd>
    </div>
  );
}
