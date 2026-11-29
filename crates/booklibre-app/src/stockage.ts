// Les réglages vivent dans `localStorage` sous des clés `booklibre.*`. Avant le
// renommage (N-s2) elles s'appelaient `colophon.*` : un utilisateur qui a déjà
// choisi sa langue, sa veille ou sa liste d'albums récents ne doit pas les
// perdre. On lit donc la clé neuve, sinon l'ancienne, et on recopie celle-ci
// sous le nouveau nom (l'ancienne reste, pour qui reviendrait à une version
// d'avant).

/** La valeur de `cle`, sinon celle de `ancienne` (recopiée sous `cle`), sinon `null`. */
export function lireCle(cle: string, ancienne: string): string | null {
  if (typeof localStorage === "undefined") return null;
  const v = localStorage.getItem(cle);
  if (v !== null) return v;
  const vieille = localStorage.getItem(ancienne);
  if (vieille !== null) {
    try {
      localStorage.setItem(cle, vieille);
    } catch {
      /* un stockage plein ne coûte que la recopie */
    }
  }
  return vieille;
}
