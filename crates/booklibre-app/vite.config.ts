import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import { execFileSync } from "node:child_process";
import { readdirSync, readFileSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { basename, dirname, join } from "node:path";
import type { Plugin, ViteDevServer } from "vite";
import { creerFauxApercu } from "./src/apercu-faux";

// @ts-expect-error process is a nodejs global
const host = process.env.TAURI_DEV_HOST;
// @ts-expect-error process is a nodejs global
const devAlbum: string | undefined = process.env.BOOKLIBRE_ALBUM;
// Où « Préparer » écrit au harnais : BOOKLIBRE_PREPARER quand il est posé,
// sinon un dossier du répertoire temporaire du système. Jamais à côté de
// l'album, jamais dans `.albums/`.
const devPreparer: string =
  // @ts-expect-error process is a nodejs global
  process.env.BOOKLIBRE_PREPARER ??
  join(tmpdir(), "booklibre-preparer", "Album – Cloudprinter");

/**
 * Dev-only album server. With BOOKLIBRE_ALBUM pointing at a folder built by the
 * CLI, `npm run dev` alone is enough to work on the book view in a browser.
 * It mirrors the two Tauri commands and nothing else.
 */
function albumDevServer(dir: string): Plugin {
  const read = (...p: string[]) => readFileSync(join(dir, ...p));
  // Le dossier des photos sur cette machine : `lieu.json` (schéma 7), sinon
  // le `root` d'un album d'avant. Le moteur le résout de même
  // (`booklibre_core::portable::racine_declaree`).
  const racineDesPhotos = (): string => {
    try {
      return JSON.parse(read("lieu.json").toString()).racine;
    } catch {
      return JSON.parse(read("album.json").toString()).root ?? "";
    }
  };
  const engineBinary = join(__dirname, "../../target/release/booklibre");
  return {
    name: "booklibre-album-dev-server",
    apply: "serve",
    configureServer(server) {
      server.middlewares.use("/__dev/album", (req, res) => {
        // POST mirrors the save_album command: temp file then rename.
        if (req.method === "POST") {
          let body = "";
          req.on("data", (c) => (body += c));
          req.on("end", () => {
            try {
              // Parse first (a broken payload must never touch the file) and
              // re-indent: album.json stays diffable and hand-repairable.
              const pretty = JSON.stringify(JSON.parse(body), null, 2);
              const tmp = join(dir, "album.json.tmp");
              writeFileSync(tmp, pretty);
              renameSync(tmp, join(dir, "album.json"));
              res.end("ok");
            } catch (e) {
              res.statusCode = 500;
              res.end(String(e));
            }
          });
          return;
        }
        try {
          const album = JSON.parse(read("album.json").toString());
          const thumbs = JSON.parse(read("thumbs.json").toString());
          res.setHeader("Content-Type", "application/json");
          res.end(
            JSON.stringify({
              album,
              dir,
              racine: racineDesPhotos(),
              root_present: true,
              dossier_a_revoir: false,
              thumb_srcs: Object.keys(thumbs),
            }),
          );
        } catch (e) {
          res.statusCode = 500;
          res.end(String(e));
        }
      });
      server.middlewares.use("/__dev/curation", (_req, res) => {
        try {
          res.setHeader("Content-Type", "application/json");
          res.end(read("curation.json"));
        } catch {
          // an album built before the export simply has no discard list
          res.setHeader("Content-Type", "application/json");
          res.end("[]");
        }
      });
      // The preflight and the printer list, run by the engine itself. The
      // destination screen is the one view that shows nothing without them,
      // so without this it could only be worked on inside the bundle.
      server.middlewares.use("/__dev/printers", (_req, res) => {
        try {
          res.setHeader("Content-Type", "application/json");
          res.end(execFileSync(engineBinary, ["--profils-json"], { encoding: "utf8" }));
        } catch (e) {
          res.statusCode = 500;
          res.end(String(e));
        }
      });
      server.middlewares.use("/__dev/prevol", (req, res) => {
        const profil =
          new URL(req.url ?? "", "http://x").searchParams.get("profil") ??
          "cloudprinter";
        try {
          // Non-zero exit is the normal answer of a failing preflight: the
          // report is on stdout either way, and it is the report we want.
          // `--sans-fichiers` : l'album seul, comme la commande `preflight`
          // de la fenêtre, jamais les PDF restés à côté de lui.
          const out = execFileSync(
            engineBinary,
            ["--prevol", "--sans-fichiers", "--profil", profil, "-o", dir],
            { encoding: "utf8" },
          );
          res.setHeader("Content-Type", "application/json");
          res.end(out);
        } catch (e: any) {
          if (e?.stdout) {
            res.setHeader("Content-Type", "application/json");
            res.end(e.stdout);
            return;
          }
          res.statusCode = 500;
          res.end(String(e));
        }
      });
      // « Préparer pour Cloudprinter » au harnais : `booklibre --preparer`, le
      // même `export::preparer` que la fenêtre, dans BOOKLIBRE_PREPARER. La
      // réponse a la forme de la commande Tauri : le nom du dossier, jamais
      // son chemin.
      server.middlewares.use("/__dev/relais", relaisDev());
      server.middlewares.use("/__dev/apercu", apercuDev());
      server.middlewares.use("/__dev/preparer", (req, res) => {
        if (req.method !== "POST") {
          res.statusCode = 405;
          res.end("POST seulement");
          return;
        }
        console.log(`[preparer] ${devPreparer}`);
        const profil =
          new URL(req.url ?? "", "http://x").searchParams.get("profil") ??
          "cloudprinter";
        const repondre = (out: string) => {
          const p = JSON.parse(out);
          res.setHeader("Content-Type", "application/json");
          res.end(JSON.stringify({ dossier: basename(devPreparer), ...p }));
        };
        try {
          repondre(
            execFileSync(
              engineBinary,
              ["--preparer", devPreparer, "--profil", profil, "-o", dir],
              { encoding: "utf8", maxBuffer: 32 * 1024 * 1024 },
            ),
          );
        } catch (e: any) {
          // Un bloquant sort en échec, le rapport est sur stdout quand même.
          if (e?.stdout) {
            repondre(e.stdout);
            return;
          }
          res.statusCode = 500;
          res.end(String(e?.stderr || e));
        }
      });
      // « Faire imprimer » au harnais (A1) : le même `--preparer`, pour
      // Cloudprinter, dans un `commandes/` du répertoire temporaire vidé à
      // chaque fois, comme celui du dossier de données de la fenêtre.
      server.middlewares.use("/__dev/preparer-commande", (req, res) => {
        if (req.method !== "POST") {
          res.statusCode = 405;
          res.end("POST seulement");
          return;
        }
        const commandes = join(tmpdir(), "booklibre-donnees", "commandes");
        const dest = join(commandes, "Album – Cloudprinter");
        console.log(`[preparer-commande] ${dest}`);
        rmSync(commandes, { recursive: true, force: true });
        const repondre = (out: string) => {
          res.setHeader("Content-Type", "application/json");
          res.end(JSON.stringify({ dossier: basename(dest), ...JSON.parse(out), commande: true }));
        };
        try {
          repondre(
            execFileSync(engineBinary, ["--preparer", dest, "--profil", "cloudprinter", "-o", dir], {
              encoding: "utf8",
              maxBuffer: 32 * 1024 * 1024,
            }),
          );
        } catch (e: any) {
          if (e?.stdout) {
            repondre(e.stdout);
            return;
          }
          res.statusCode = 500;
          res.end(String(e?.stderr || e));
        }
      });
      // Le pack d'ornements, tel que le moteur le lit : le harnais tire du
      // même endroit que la fenêtre, sinon l'un des deux montrerait un pack
      // que l'autre n'a pas.
      // Le dump dépasse le mégaoctet de tampon par défaut de Node depuis que
      // le pack porte trente-cinq dessins (1,9 Mo) : au-delà, execFileSync
      // lève ENOBUFS et le sélecteur se dit vide.
      server.middlewares.use("/__dev/ornements", (_req, res) => {
        try {
          res.setHeader("Content-Type", "application/json");
          res.end(
            execFileSync(engineBinary, ["--dump-ornements"], {
              encoding: "utf8",
              maxBuffer: 32 * 1024 * 1024,
            }),
          );
        } catch (e) {
          res.statusCode = 500;
          res.end(String(e));
        }
      });
      // Les stickers compilés (S-s1), tels que le moteur les lit.
      // Ce que le sélecteur propose. `BOOKLIBRE_STICKERS_DE_TEST=1` y met le
      // pack d'essai, pour voir le sélecteur plein en développement.
      server.middlewares.use("/__dev/stickers", (_req, res) => {
        try {
          res.setHeader("Content-Type", "application/json");
          res.end(
            execFileSync(
              engineBinary,
              process.env.BOOKLIBRE_STICKERS_DE_TEST
                ? ["--dump-stickers", "--avec-stickers-de-test"]
                : ["--dump-stickers"],
              {
                encoding: "utf8",
                maxBuffer: 32 * 1024 * 1024,
              },
            ),
          );
        } catch (e) {
          res.statusCode = 500;
          res.end(String(e));
        }
      });
      // Tout ce que le moteur connaît, pack d'essai compris : l'écran dessine
      // avec, comme le PDF (S-s2).
      server.middlewares.use("/__dev/stickers-connus", (_req, res) => {
        try {
          res.setHeader("Content-Type", "application/json");
          res.end(
            execFileSync(engineBinary, ["--dump-stickers", "--avec-stickers-de-test"], {
              encoding: "utf8",
              maxBuffer: 32 * 1024 * 1024,
            }),
          );
        } catch (e) {
          res.statusCode = 500;
          res.end(String(e));
        }
      });
      // Les thèmes compilés (T-s1), tels que le moteur les lit.
      server.middlewares.use("/__dev/themes", (_req, res) => {
        try {
          res.setHeader("Content-Type", "application/json");
          res.end(
            execFileSync(engineBinary, ["--dump-themes"], {
              encoding: "utf8",
              maxBuffer: 32 * 1024 * 1024,
            }),
          );
        } catch (e) {
          res.statusCode = 500;
          res.end(String(e));
        }
      });
      // Les dessins des cartes de l'album, tels que le moteur les calcule : le
      // harnais tire du même endroit que la fenêtre.
      server.middlewares.use("/__dev/cartes", (_req, res) => {
        try {
          res.setHeader("Content-Type", "application/json");
          res.end(
            execFileSync(engineBinary, ["--dump-cartes", "-o", dir], {
              encoding: "utf8",
              maxBuffer: 64 * 1024 * 1024,
            }),
          );
        } catch (e) {
          res.statusCode = 500;
          res.end(String(e));
        }
      });
      // The raw geometry dump the editor draws from: the album's own by
      // default, any bare format via ?format=WxH&bleed=N (the creation
      // screen previews formats before an album exists).
      server.middlewares.use("/__dev/geometrie", (req, res) => {
        const url = new URL(req.url ?? "", "http://x");
        const format = url.searchParams.get("format");
        const bleed = url.searchParams.get("bleed");
        try {
          let args: string[];
          if (format) {
            args = ["--dump-geometry", "--format", format];
            if (bleed !== null) args.push("--bleed", bleed);
          } else {
            const album = JSON.parse(read("album.json").toString());
            args = [
              "--dump-geometry",
              "--format",
              `${album.trim_mm.w}x${album.trim_mm.h}`,
              "--bleed",
              String(album.bleed_mm),
            ];
          }
          res.setHeader("Content-Type", "application/json");
          res.end(execFileSync(engineBinary, args, { encoding: "utf8" }));
        } catch (e) {
          res.statusCode = 500;
          res.end(String(e));
        }
      });
      // The proposed spread caption, computed by the engine on the album's
      // own EXIF: the ghost text is visible in a browser, not only in the
      // bundle.
      server.middlewares.use("/__dev/proposition", (req, res) => {
        const q = new URL(req.url ?? "", "http://x").searchParams;
        const planche = q.get("planche") ?? "0";
        const langue = q.get("langue") === "en" ? "en" : "fr";
        try {
          res.setHeader("Content-Type", "application/json");
          res.end(
            execFileSync(
              engineBinary,
              ["--proposition", planche, "--langue", langue, "-o", dir],
              { encoding: "utf8" },
            ),
          );
        } catch (e) {
          res.statusCode = 500;
          res.end(String(e));
        }
      });
      // La réserve classée pour une planche (comptée à partir de 1, comme
      // --proposition), lue sur l'album.json du disque : le harnais
      // enregistre avant de demander. Les vignettes se rouvrent, donc des
      // secondes sur un gros dossier.
      server.middlewares.use("/__dev/reserve", (req, res) => {
        const q = new URL(req.url ?? "", "http://x").searchParams;
        const planche = q.get("planche") ?? "1";
        const cellule = q.get("case");
        const parCase = cellule ? ["--case", cellule] : [];
        try {
          res.setHeader("Content-Type", "application/json");
          res.end(
            execFileSync(engineBinary, ["--reserve", planche, ...parCase, "-o", dir], {
              encoding: "utf8",
            }),
          );
        } catch (e) {
          res.statusCode = 500;
          res.end(String(e));
        }
      });
      // « Remplir les cases vides », lu sur l'album.json du disque comme la
      // réserve : le harnais enregistre avant de demander.
      server.middlewares.use("/__dev/remplir", (_req, res) => {
        try {
          res.setHeader("Content-Type", "application/json");
          res.end(
            execFileSync(engineBinary, ["--remplir", "-o", dir], { encoding: "utf8" }),
          );
        } catch (e) {
          res.statusCode = 500;
          res.end(String(e));
        }
      });
      // La fiche d'une photo, par son src : le moteur lit le fichier et le
      // relevé s'il y en a un. Un src qui n'est pas un nom est refusé là,
      // pas ici.
      server.middlewares.use("/__dev/fiche", (req, res) => {
        const src =
          new URL(req.url ?? "", "http://x").searchParams.get("src") ?? "";
        try {
          res.setHeader("Content-Type", "application/json");
          res.end(
            execFileSync(engineBinary, ["--fiche", src, "-o", dir], {
              encoding: "utf8",
            }),
          );
        } catch (e) {
          res.statusCode = 500;
          res.end(String(e));
        }
      });
      // Ce que l'alerte de qualité lit de chaque photo : taille d'origine,
      // netteté, exposition, et le seuil de flou du dossier.
      server.middlewares.use("/__dev/releve", (_req, res) => {
        try {
          res.setHeader("Content-Type", "application/json");
          res.end(
            execFileSync(engineBinary, ["--releve-album", "-o", dir], {
              encoding: "utf8",
              maxBuffer: 64 * 1024 * 1024,
            }),
          );
        } catch (e) {
          res.statusCode = 500;
          res.end(String(e));
        }
      });
      // La recomposition, comme la commande `recompose_album` : le moteur
      // recompose l'album servi depuis ses photos, au format et au rythme
      // que le panneau a changés, puis le front le relit par GET /__dev/album.
      // Il écrit le vrai album.json : copies jetables, comme pour POST.
      server.middlewares.use("/__dev/recomposer", (req, res) => {
        if (req.method !== "POST") {
          res.statusCode = 405;
          res.end();
          return;
        }
        let body = "";
        req.on("data", (c) => (body += c));
        req.on("end", () => {
          try {
            const choix = JSON.parse(body || "{}") as {
              format?: { w: number; h: number };
              densite?: string;
              langue?: string;
            };
            const args = ["--recomposer", "-o", dir, "--langue", choix.langue ?? "fr"];
            if (choix.format) args.push("--vers", `${choix.format.w}x${choix.format.h}`);
            if (choix.densite) args.push("--rythme", choix.densite);
            execFileSync(engineBinary, args, { encoding: "utf8", maxBuffer: 16 * 1024 * 1024 });
            res.end("ok");
          } catch (e) {
            res.statusCode = 500;
            res.end(String(e));
          }
        });
      });
      // L'aperçu de la couverture, que « Feuilleter » ouvre en premier : le
      // moteur le rend à côté d'`album.json` sous son nom d'aperçu, comme la
      // commande `render_cover_preview`, au profil demandé.
      server.middlewares.use("/__dev/couverture", (req, res) => {
        if (req.method !== "POST") {
          res.statusCode = 405;
          res.end();
          return;
        }
        const profil = new URL(req.url ?? "", "http://x").searchParams.get("profil") ?? "cloudprinter";
        // Un identifiant de profil, jamais un drapeau qu'on glisserait au moteur.
        if (!/^[a-z0-9][a-z0-9_-]*$/.test(profil)) {
          res.statusCode = 400;
          res.end("profil invalide");
          return;
        }
        try {
          execFileSync(engineBinary, ["--cover", "--apercu", "--profil", profil, "-o", dir], {
            encoding: "utf8",
            maxBuffer: 16 * 1024 * 1024,
          });
          res.end("ok");
        } catch (e) {
          res.statusCode = 500;
          res.end(String(e));
        }
      });
      // L'accueil de l'iPhone : les albums rangés à côté de l'album servi, ou
      // ceux de BOOKLIBRE_ALBUMS. En lecture seule : le harnais ne supprime
      // rien sur le disque (`bridge.ts` retire la ligne en mémoire).
      const albums = process.env.BOOKLIBRE_ALBUMS ?? dirname(dir);
      server.middlewares.use("/__dev/accueil", (_req, res) => {
        try {
          res.setHeader("Content-Type", "application/json");
          res.end(
            execFileSync(engineBinary, ["--accueil", albums], {
              encoding: "utf8",
              maxBuffer: 16 * 1024 * 1024,
            }),
          );
        } catch (e) {
          res.statusCode = 500;
          res.end(String(e));
        }
      });
      server.middlewares.use("/__dev/premiere", (req, res) => {
        try {
          const id = new URL(req.url ?? "", "http://x").searchParams.get("id") ?? "";
          if (!id || basename(id) !== id || id === "..") throw new Error("album inconnu");
          const pdf = execFileSync(
            engineBinary,
            ["--accueil-premiere", "-o", join(albums, id)],
            { encoding: "utf8" },
          ).trim();
          res.setHeader("Content-Type", "application/pdf");
          res.end(readFileSync(pdf));
        } catch (e) {
          res.statusCode = 500;
          res.end(String(e));
        }
      });
      // Le survol d'un dossier de photos par l'écran de création : le
      // harnais « choisit » toujours le dossier des photos de l'album servi,
      // son `root`, et le moteur le lit comme la commande `survol_dossier`.
      server.middlewares.use("/__dev/survol", (_req, res) => {
        try {
          res.setHeader("Content-Type", "application/json");
          res.end(
            execFileSync(engineBinary, ["--survol", racineDesPhotos()], {
              encoding: "utf8",
              maxBuffer: 16 * 1024 * 1024,
            }),
          );
        } catch (e) {
          res.statusCode = 500;
          res.end(String(e));
        }
      });
      // La date fiable de chaque photo posée, par src, lue sur l'album.json
      // du disque comme la réserve : le harnais enregistre avant de dater.
      server.middlewares.use("/__dev/dates", (req, res) => {
        const q = new URL(req.url ?? "", "http://x").searchParams;
        const langue = q.get("langue") === "en" ? "en" : "fr";
        try {
          res.setHeader("Content-Type", "application/json");
          res.end(
            execFileSync(engineBinary, ["--dates", "--langue", langue, "-o", dir], {
              encoding: "utf8",
            }),
          );
        } catch (e) {
          res.statusCode = 500;
          res.end(String(e));
        }
      });
      // The templates a spread can switch to, count and orientation both
      // fitting: the engine's one rule. The srcs travel as a JSON array so
      // an unsaved edit filters right.
      server.middlewares.use("/__dev/gabarits", (req, res) => {
        const srcs =
          new URL(req.url ?? "", "http://x").searchParams.get("srcs") ?? "[]";
        try {
          res.setHeader("Content-Type", "application/json");
          res.end(
            execFileSync(engineBinary, ["--gabarits", srcs, "-o", dir], {
              encoding: "utf8",
            }),
          );
        } catch (e) {
          res.statusCode = 500;
          res.end(String(e));
        }
      });
      server.middlewares.use("/__dev/thumb", (req, res) => {
        try {
          const src = new URL(req.url ?? "", "http://x").searchParams.get("src");
          const index = JSON.parse(read("thumbs.json").toString());
          const name = src ? index[src] : undefined;
          if (!name) {
            res.statusCode = 404;
            res.end(`${src} absent de thumbs.json`);
            return;
          }
          res.setHeader("Content-Type", "image/jpeg");
          res.end(read(".cache", "thumbs", name));
        } catch (e) {
          res.statusCode = 500;
          res.end(String(e));
        }
      });
      // The bytes the emitter would embed, so the harness measures what the
      // application measures. Same closed set of two names as the engine —
      // `album.json` is hand-editable, and a harness that joined whatever it
      // says to the album folder would be a file reader.
      server.middlewares.use("/__dev/police", (req, res) => {
        try {
          const fichier = new URL(req.url ?? "", "http://x").searchParams.get("fichier");
          res.setHeader("Content-Type", "font/ttf");
          if (fichier === "police.ttf" || fichier === "police.otf") {
            res.end(read(fichier));
            return;
          }
          // No face chosen, or a name we never write: the engine's own.
          res.end(readFileSync(join(__dirname, "public/fonts/SourceSans3-Regular.ttf")));
        } catch (e) {
          res.statusCode = 500;
          res.end(String(e));
        }
      });
      // La face d'un bloc, sous la grammaire du moteur et rien d'autre :
      // `font::fichier_objet_valide`, réécrite ici parce que le harnais ne
      // doit pas devenir un lecteur de fichiers. Partie ou mal nommée, c'est
      // le même code de refus que la commande.
      server.middlewares.use("/__dev/police-objet", (req, res) => {
        const fichier = new URL(req.url ?? "", "http://x").searchParams.get("fichier") ?? "";
        try {
          if (!/^objet-[A-Za-z0-9-]{1,64}\.(ttf|otf)$/.test(fichier)) throw new Error();
          const octets = read(fichier);
          res.setHeader("Content-Type", "font/ttf");
          res.end(octets);
        } catch {
          res.statusCode = 404;
          res.end("fichier_absent");
        }
      });
      // The faithful preview reads the album's own PDF. Same closed set of
      // two names as the Tauri command: the harness must not become a file
      // reader either.
      //
      // Table jumelle de `nom_apercu` dans `src-tauri/src/lib.rs` : les deux
      // traduisent les deux mêmes mots, et les deux se relisent ensemble. Ce
      // qu'elles rendent est un **aperçu** — la livraison s'appelle
      // `album-print.pdf` et `album-cover.pdf`, et c'est elle seule que le
      // prévol juge.

      server.middlewares.use("/__dev/pdf", (req, res) => {
        try {
          const quoi = new URL(req.url ?? "", "http://x").searchParams.get("quoi");
          const nom =
            quoi === "album"
              ? "album.pdf"
              : quoi === "couverture"
                ? "album-cover.apercu.pdf"
                : null;
          if (!nom) {
            res.statusCode = 404;
            res.end(`aperçu inconnu : ${quoi}`);
            return;
          }
          res.setHeader("Content-Type", "application/pdf");
          res.end(read(nom));
        } catch (e) {
          res.statusCode = 500;
          res.end(String(e));
        }
      });
    },
  };
}

/**
 * `pdf.rs::slots_for` and `album.ts::slotsBottomUp` are the same arithmetic
 * written twice, which is exactly how a preview starts lying about the print.
 * GET /__dev/geometry runs the engine's own dump and diffs it against the
 * TypeScript port. The comparison itself lives in src/parity.ts, shared with
 * the Vitest test that runs without a dev server; loaded through
 * ssrLoadModule so an edit to album.ts is picked up without a restart.
 */
function geometryParity(): Plugin {
  const binary = join(__dirname, "../../target/release/booklibre");

  async function check(server: ViteDevServer) {
    const parity = await server.ssrLoadModule("/src/parity.ts");
    const problems: string[] = [];
    for (const format of parity.PARITY_FORMATS as string[]) {
      const dump = JSON.parse(
        execFileSync(binary, ["--dump-geometry", "--format", format], {
          encoding: "utf8",
        }),
      );
      problems.push(...parity.geometryProblems(dump, format));
    }
    return problems;
  }

  return {
    name: "booklibre-geometry-parity",
    apply: "serve",
    configureServer(server) {
      server.middlewares.use("/__dev/geometry", (_req, res) => {
        check(server).then(
          (problems) => {
            res.setHeader("Content-Type", "application/json");
            res.statusCode = problems.length ? 500 : 200;
            res.end(JSON.stringify({ ok: problems.length === 0, problems }, null, 2));
          },
          (e) => {
            res.statusCode = 500;
            res.end(String(e));
          },
        );
      });
    },
  };
}

/**
 * Le faux relais (S-s3), pour le harnais : les commandes Tauri `relais_*`
 * rejouées en mémoire, sur les réponses relevées au sandbox le 09/10
 * (`docs/mesures-relais/`, hors dépôt). Aucun secret, aucun réseau, rien
 * sur le disque : `commande.json` n'existe pas au harnais. Le paiement
 * n'ouvre rien. `POST /__dev/relais/suivant` force l'état suivant de la
 * dernière intention (ou celui que le corps nomme : `{etat, dernier_code}`),
 * pour piloter l'écran jusqu'à `commandee`. « Abandonner » rejoue la route
 * `/abandon` du relais : 200 sur `attente_fichiers`, `attente_paiement` ou
 * `abandonnee`, 409 `avancee` au-delà. `POST /__dev/relais/abandon` force la
 * réponse du prochain abandon (`{reponse: 200 | 404 | 409 | 502}`), et le
 * paiement d'une intention qui n'attend plus le sien rend le 409 `etat`.
 * `POST /__dev/relais/panne {"pays": true}` fait échouer `pays` comme le
 * sandbox le 13/10 (502), jusqu'à `{"pays": false}` : de quoi voir l'écran
 * dire la panne et « Réessayer ». `{"absent": true}` rend `pays` nul, comme
 * un build sans relais compilé (la release publique) : Envoi sans porte
 * Booklibre, jusqu'à `{"absent": false}`.
 */
function relaisDev() {
  type Intention = {
    id: string;
    mode: "sandbox";
    etat: string;
    dernier_code: number | null;
    niveau: string | null;
    date: string;
  };
  const intentions: Intention[] = [];
  // La réponse forcée du prochain abandon, puis la route reprend la main.
  let abandonForce: 200 | 404 | 409 | 502 | null = null;
  let paysEnPanne = false;
  let relaisAbsent = false;
  const vue = () => [...intentions].reverse();
  const trouver = (id: string) => {
    const i = intentions.find((x) => x.id === id);
    if (!i) throw new Error("commande inconnue");
    return i;
  };
  // La suite que le relais et Cloudprinter ont rendue au banc du 09/10.
  const SUITE_ETATS = ["attente_fichiers", "attente_paiement", "payee", "commandee"];
  const SUITE_CODES = [null, 1, 10, 15, 30, 501];
  const actions: Record<string, (b: any) => unknown> = {
    // La France seule, comme au relais réel.
    pays: () => {
      if (relaisAbsent) return null;
      if (paysEnPanne) throw new Error("relais : injoignable (502)");
      return [{ code: "FR", nom: "France", require_state: false }];
    },
    // Le Worker des tarifs (1.1-f) : une table fixe, sur la règle du
    // sandbox du 20/10 à peu près, sans réseau. `{"absent": true}` le retire
    // aussi, comme un build sans relais.
    // La liste d'attente : un e-mail sans « @ » est refusé comme le relais
    // (400 `email`), le reste réussit ; rien n'est gardé.
    attente: (b) => {
      if (relaisAbsent) throw new Error("reseau");
      if (!/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(String(b.email ?? ""))) throw new Error("email");
      if (b.pays === "FR") throw new Error("pays_ouvert");
      return null;
    },
    "tarifs-offerts": () => !relaisAbsent,
    tarifs: () => {
      if (relaisAbsent) return null;
      const ligne = (de: number, base: number) => {
        const prix: number[] = [];
        for (let p = de; p <= 200; p += 2) prix.push(Math.ceil((base + p * 17) / 50) * 50);
        return { FR: { de, pas: 2, ttc_centimes: prix } };
      };
      return {
        mode: "sandbox",
        genere_le: new Date().toISOString(),
        devise: "EUR",
        pays: ["FR"],
        formats: {
          "carre-21": ligne(24, 3600),
          "carre-30": ligne(22, 4200),
          "portrait-a4": ligne(22, 3300),
          "paysage-a4": ligne(24, 3300),
          "portrait-20x25": ligne(24, 3600),
        },
      };
    },
    panne: (b) => {
      if ("pays" in b) paysEnPanne = b.pays === true;
      if ("absent" in b) relaisAbsent = b.absent === true;
      return { pays: paysEnPanne, absent: relaisAbsent };
    },
    creer: () => {
      const id = `faux${Date.now().toString(36)}`;
      intentions.push({
        id,
        mode: "sandbox",
        etat: "attente_fichiers",
        dernier_code: null,
        niveau: null,
        date: new Date().toISOString().slice(0, 10),
      });
      return {
        id,
        mode: "sandbox",
        grille: [
          { niveau: "cp_ground", transporteur: "Fedex - Regional Economy", prix_ttc_centimes: 4600, delai_jours: 4 },
          { niveau: "cp_fast", transporteur: "FedEx - International Priority", prix_ttc_centimes: 5250, delai_jours: 4 },
        ],
        expire: new Date(Date.now() + 48 * 3600 * 1000).toISOString(),
      };
    },
    envoyer: (b) => {
      const i = trouver(b.id);
      i.etat = "attente_paiement";
      return i;
    },
    payer: (b) => {
      const i = trouver(b.id);
      // Comme le relais : `/paiement` refuse une intention abandonnée.
      if (i.etat !== "attente_paiement") throw new Error("relais : etat (409)");
      i.niveau = b.niveau;
      return null;
    },
    niveau: (b) => {
      trouver(b.id).niveau = b.niveau;
      return null;
    },
    abandon: (b) => {
      if (![200, 404, 409, 502, null].includes(b.reponse ?? null)) throw new Error("reponse : 200, 404, 409 ou 502");
      abandonForce = b.reponse ?? null;
      return { reponse: abandonForce };
    },
    oublier: (b) => {
      const i = trouver(b.id);
      const reponse =
        abandonForce ?? (["attente_fichiers", "attente_paiement", "abandonnee"].includes(i.etat) ? 200 : 409);
      abandonForce = null;
      // Ce que `commande::abandonner` fait de chaque réponse de la route.
      if (reponse === 502) throw new Error("abandon_injoignable");
      if (reponse === 409) {
        if (i.etat === "attente_fichiers" || i.etat === "attente_paiement") i.etat = "payee";
        throw new Error(`abandon_refuse ${i.etat}`);
      }
      intentions.splice(intentions.indexOf(i), 1);
      return vue();
    },
    relire: (b) => {
      if (b.id) trouver(b.id);
      return { intentions: vue(), erreur: null };
    },
    annuler: (b) => {
      const i = trouver(b.id);
      if (i.etat !== "commandee" || (i.dernier_code ?? 0) >= 30) throw new Error("relais : trop_tard (409)");
      i.etat = "annulee";
      return { intentions: vue(), erreur: null };
    },
    suivant: (b) => {
      const i = b.id ? trouver(b.id) : intentions[intentions.length - 1];
      if (!i) throw new Error("aucune intention");
      if (b.etat) {
        i.etat = b.etat;
        if (b.dernier_code !== undefined) i.dernier_code = b.dernier_code;
      } else if (i.etat !== "commandee") {
        i.etat = SUITE_ETATS[Math.min(SUITE_ETATS.indexOf(i.etat) + 1, SUITE_ETATS.length - 1)];
      } else {
        i.dernier_code = SUITE_CODES[Math.min(SUITE_CODES.indexOf(i.dernier_code) + 1, SUITE_CODES.length - 1)];
      }
      return i;
    },
  };
  return (req: any, res: any) => {
    const action = (req.url ?? "").replace(/^\//, "").split("?")[0];
    let corps = "";
    req.on("data", (c: Buffer) => (corps += c));
    req.on("end", () => {
      try {
        const faire = actions[action];
        if (!faire) throw new Error(`action inconnue : ${action}`);
        const r = faire(corps ? JSON.parse(corps) : {});
        res.setHeader("Content-Type", "application/json");
        res.end(JSON.stringify(r ?? null));
      } catch (e: any) {
        const m = String(e?.message ?? e);
        res.statusCode = m.includes("trop_tard") ? 409 : 500;
        res.end(m);
      }
    });
  };
}

/**
 * Le faux Worker d'aperçu (A-s2) : `src/apercu-faux.ts`, branché sur
 * `/__dev/apercu/<action>`. Le corps d'une action est un JSON, celui de
 * `image` les octets du JPEG, avec son nom dans l'en-tête `nom`.
 */
function apercuDev() {
  const faux = creerFauxApercu();
  return (req: any, res: any) => {
    const action = (req.url ?? "").replace(/^\//, "").split("?")[0];
    const morceaux: Buffer[] = [];
    req.on("data", (c: Buffer) => morceaux.push(c));
    req.on("end", () => {
      const r = faux.traiter(action, { nom: req.headers["nom"] as string | undefined }, new Uint8Array(Buffer.concat(morceaux)));
      res.statusCode = r.statut;
      res.setHeader("Content-Type", r.statut === 200 ? "application/json" : "text/plain; charset=utf-8");
      res.end(r.corps);
    });
  };
}

/**
 * Les six faces des thèmes de départ (T-s3), pour l'éditeur dans un navigateur :
 * le serveur de dev les sert, le build de la démo les emporte. **Un lien de
 * build, pas une copie** : les fichiers sont ceux du moteur
 * (`booklibre-core/assets/polices-themes/`), le dépôt n'en porte qu'un
 * exemplaire. L'application Tauri n'en emporte aucune : elle les reçoit du
 * moteur, par la commande `theme_faces`.
 */
function facesDesThemes(emporter: boolean): Plugin {
  const dossier = join(__dirname, "../booklibre-core/assets/polices-themes");
  const fichiers = () => readdirSync(dossier).filter((f) => /^[A-Za-z0-9-]+\.ttf$/.test(f));
  return {
    name: "faces-des-themes",
    configureServer(server) {
      server.middlewares.use("/fonts/themes", (req, res) => {
        const f = decodeURIComponent((req.url ?? "").split("?")[0].replace(/^\//, ""));
        if (!fichiers().includes(f)) {
          res.statusCode = 404;
          res.end("face inconnue");
          return;
        }
        res.setHeader("Content-Type", "font/ttf");
        res.end(readFileSync(join(dossier, f)));
      });
    },
    generateBundle() {
      if (!emporter) return;
      for (const f of fichiers()) {
        this.emitFile({
          type: "asset",
          fileName: `fonts/themes/${f}`,
          source: readFileSync(join(dossier, f)),
        });
      }
    },
  };
}

const DESCRIPTION_DEMO =
  "Try the Booklibre photo book editor in your browser, on a ready-made album. Nothing is saved, nothing to install.";

/**
 * L'icône de l'onglet, pour la démo seulement : la fenêtre Tauri n'en a pas
 * besoin, et le build normal ne doit rien porter de la démo. Le fichier est
 * l'icône 32 px de l'app (celle du site, à l'octet près), servi sous /demo/
 * pour que le navigateur ne la cherche pas à la racine du domaine.
 */
function demoFavicon(): Plugin {
  return {
    name: "demo-favicon",
    apply: "build",
    generateBundle() {
      this.emitFile({
        type: "asset",
        fileName: "favicon.png",
        source: readFileSync(new URL("./src-tauri/icons/32x32.png", import.meta.url)),
      });
    },
    transformIndexHtml: (html) => ({
      html: html.replace("<title>Booklibre</title>", "<title>Booklibre, online demo</title>"),
      tags: [
        {
          tag: "link",
          attrs: { rel: "icon", type: "image/png", sizes: "32x32", href: "/demo/favicon.png" },
          injectTo: "head",
        },
        // La page est publique : un lien partagé doit dire ce qu'il ouvre.
        ...[
          { name: "description", content: DESCRIPTION_DEMO },
          { property: "og:title", content: "Booklibre, online demo" },
          { property: "og:description", content: DESCRIPTION_DEMO },
          { property: "og:url", content: "https://booklibre.app/demo/" },
          { property: "og:image", content: "https://booklibre.app/social.png" },
        ].map((attrs) => ({ tag: "meta", attrs, injectTo: "head" as const })),
        { tag: "link", attrs: { rel: "canonical", href: "https://booklibre.app/demo/" }, injectTo: "head" },
      ],
    }),
  };
}

// https://vite.dev/config/
// `--mode demo` : le build web de la démo en ligne (`scripts/demo.sh`), servi
// sous /demo/. Le drapeau est posé ici, jamais dans un .env : sans lui le build
// normal ne garde rien du mode démo.
export default defineConfig(async ({ mode }) => ({
  ...(mode === "demo"
    ? {
        base: "/demo/",
        define: { "import.meta.env.VITE_DEMO": '"1"' },
        build: { outDir: "dist-demo", emptyOutDir: true },
      }
    : {}),
  plugins: [
    react(),
    geometryParity(),
    ...(devAlbum ? [albumDevServer(devAlbum)] : []),
    ...(mode === "demo" ? [demoFavicon()] : []),
    // Le serveur de dev les sert dans tous les modes ; seul le build démo les emporte.
    facesDesThemes(mode === "demo"),
  ],

  // Vite options tailored for Tauri development and only applied in `tauri dev` or `tauri build`
  //
  // 1. prevent Vite from obscuring rust errors
  clearScreen: false,
  // 2. tauri expects a fixed port, fail if that port is not available
  server: {
    port: 1420,
    strictPort: true,
    host: host || false,
    hmr: host
      ? {
          protocol: "ws",
          host,
          port: 1421,
        }
      : undefined,
    watch: {
      // 3. tell Vite to ignore watching `src-tauri`
      ignored: ["**/src-tauri/**"],
    },
  },
}));
