// Le bandeau discret qui dit que l'IA travaille sur l'album ouvert (D6). Il
// ne prend pas le focus et ne bloque rien : la personne continue d'éditer.

import { t } from "./i18n";

export function BandeauIA({ actif }: { actif: boolean }) {
  if (!actif) return null;
  return (
    <div className="bandeau-ia" role="status">
      <span className="bandeau-ia-point" aria-hidden="true" />
      {t("ia.bandeau")}
    </div>
  );
}
