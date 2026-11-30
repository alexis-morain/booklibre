// React exige le même nombre de hooks à chaque rendu d'un composant. `App`
// rend l'accueil, la planche vide et le bilan par des `return` anticipés :
// un hook appelé après eux n'existe qu'une fois l'album ouvert, et React
// tombe (erreur minifiée #310) au passage du bilan à l'album. C'est arrivé
// le 15/11 avec `useLimitePages`, posé sous ces `return` par P-s3.
// Pas d'eslint dans l'app : ce test tient la règle pour `App`.
import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

const source = readFileSync(new URL("./App.tsx", import.meta.url), "utf8");

function corpsDeApp(src: string): string[] {
  const lignes = src.split("\n");
  const debut = lignes.findIndex((l) => l.startsWith("export default function App("));
  const fin = lignes.findIndex((l, i) => i > debut && l === "}");
  return lignes.slice(debut, fin);
}

/** Les hooks appelés par `App` après son premier `return` anticipé. */
export function hooksApresRetour(src: string): string[] {
  const corps = corpsDeApp(src);
  const premier = corps.findIndex((l) => /^  if \(.*\) \{$/.test(l) && /^    return/.test(corps[corps.indexOf(l) + 1] ?? ""));
  if (premier < 0) return [];
  return corps
    .slice(premier)
    .filter((l) => !l.trim().startsWith("//") && !l.trim().startsWith("*"))
    .filter((l) => /^  (const .* = )?use[A-Z][A-Za-z]*\(/.test(l))
    .map((l) => l.trim());
}

describe("App et la règle des hooks", () => {
  it("n'appelle aucun hook après un return anticipé", () => {
    expect(hooksApresRetour(source)).toEqual([]);
  });

  it("le test mord : un hook sous le return est vu", () => {
    const fautif = [
      "export default function App() {",
      "  const a = useState(0);",
      "  if (!album || building) {",
      "    return null;",
      "  }",
      "  const limite = useLimitePages();",
      "}",
    ].join("\n");
    expect(hooksApresRetour(fautif)).toEqual(["const limite = useLimitePages();"]);
  });
});

describe("les panneaux ouverts depuis le menu d'une page", () => {
  it("se ferment quand l'album, la planche ou la vue change", () => {
    // App n'est pas montable ici : on tient la dépendance de l'effet qui ferme
    // les deux panneaux (le décor, le fond de la page). Sans l'identité de l'album, un autre album à même
    // indice et même vue gardait la grille et le point de l'ancien.
    const m = source.match(
      /useEffect\(\(\) => \{\s*setDecorAu\(null\);\s*setFondAu\(null\);\s*\}, \[([^\]]*)\]\);/,
    );
    expect(m).not.toBeNull();
    const deps = m![1].split(",").map((d) => d.trim());
    expect(deps).toEqual(expect.arrayContaining(["index", "view", "opened?.dir"]));
  });
});

describe("le clavier d'App voit l'état de chaque panneau qu'il garde", () => {
  it("relit `bascule` : sinon, une fois « Thème et police » fermé, le clavier reste muet", () => {
    // Le gestionnaire de touches rend la main dès qu'un panneau est ouvert
    // (`if (bascule) { … return; }`). Son effet ne se refaisait pas quand
    // `bascule` changeait : après avoir fermé Recomposer ou Thème et police, il
    // gardait la valeur d'avant et avalait toutes les touches (flèches, ⌘Z au
    // clavier, Échap) jusqu'à ce qu'un autre état l'en tire.
    const m = source.match(/window\.addEventListener\("keydown", onKey\);\s*return \(\) => window\.removeEventListener\("keydown", onKey\);\s*\}, \[([^\]]*)\]\);/);
    expect(m).not.toBeNull();
    const deps = m![1].split(",").map((d) => d.trim());
    expect(source).toMatch(/if \(bascule\) \{/);
    expect(deps).toContain("bascule");
  });
});
