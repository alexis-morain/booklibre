// Juste assez de DOM pour monter un composant avec le vrai React sous vitest,
// sans jsdom : des éléments qui se rangent, et un canvas dont le contexte est
// fourni par le test. À poser avant d'importer `react-dom/client`.

type Noeud = Record<string, unknown> & { childNodes: Noeud[] };

/** Pose `window`, `document` et ce que les vignettes lisent, puis rend un
 *  conteneur pour `createRoot`. */
export function poserFauxDom(ctx?: unknown): Element {
  const document: Record<string, unknown> = { nodeType: 9, addEventListener() {}, removeEventListener() {}, activeElement: null };
  const element = (nom: string): Noeud => {
    const n: Noeud = {
      nodeType: 1,
      nodeName: nom.toUpperCase(),
      tagName: nom.toUpperCase(),
      namespaceURI: "http://www.w3.org/1999/xhtml",
      ownerDocument: document,
      style: { setProperty() {} },
      childNodes: [],
      clientWidth: 100,
      addEventListener() {},
      removeEventListener() {},
      setAttribute() {},
      removeAttribute() {},
      getContext: () => ctx,
      appendChild: (e: Noeud) => (n.childNodes.push(e), e),
      insertBefore: (e: Noeud, avant: Noeud) => (n.childNodes.splice(n.childNodes.indexOf(avant), 0, e), e),
      removeChild: (e: Noeud) => (n.childNodes.splice(n.childNodes.indexOf(e), 1), e),
    };
    return n;
  };
  document.createElement = element;
  document.defaultView = globalThis;
  document.documentElement = element("html");
  // Node 20 (la CI) n'a pas de `navigator` ; les suivants l'ont en lecture seule.
  if (!("navigator" in globalThis)) Object.assign(globalThis, { navigator: { userAgent: "" } });
  Object.assign(globalThis, {
    window: globalThis,
    document,
    HTMLIFrameElement: class {},
    ResizeObserver: class {
      observe() {}
      disconnect() {}
    },
    getComputedStyle: () => ({ getPropertyValue: () => "" }),
  });
  return element("div") as unknown as Element;
}
