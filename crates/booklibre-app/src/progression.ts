import { t } from "./i18n";

/**
 * The engine's progress lines, read into a bar and a stage label. The
 * analysis phase streams counts, so the bar moves all along the longest
 * stretch instead of freezing at « analyse ».
 */
export function buildStage(lines: string[]): { pct: number; label: string } {
  let pct = 2;
  let label = t("stage.lecture");
  for (const l of lines) {
    let p = 0;
    let lab = "";
    const count = l.match(/^analyze: (\d+)\/(\d+)/);
    if (l.startsWith("scan:")) {
      p = 4;
      lab = t("stage.scan");
    } else if (count) {
      const [, i, n] = count;
      p = 5 + (65 * Number(i)) / Math.max(1, Number(n));
      lab = t("stage.analyse.n", { i, n });
    } else if (l.startsWith("analyze:")) {
      p = 70;
      lab = t("stage.analyse");
    } else if (l.startsWith("junk:") || l.startsWith("note:")) {
      p = 72;
      lab = t("stage.parasites");
    } else if (l.startsWith("dedup:")) {
      p = 76;
      lab = t("stage.dedup");
    } else if (l.startsWith("thinning:")) {
      p = 80;
      lab = t("stage.eclaircissage");
    } else if (l.startsWith("chapters:")) {
      p = 84;
      lab = t("stage.chapitres");
    } else if (l.startsWith("layout:")) {
      p = 88;
      lab = t("stage.layout");
    } else if (l.startsWith("pinned:")) {
      p = 90;
      lab = t("stage.pinned");
    } else if (l.startsWith("curation:")) {
      p = 92;
      lab = t("stage.curation");
    } else if (l.startsWith("pdf:")) {
      p = 96;
      lab = t("stage.pdf");
    }
    if (p >= pct) {
      pct = p;
      label = lab;
    }
  }
  return { pct, label };
}
