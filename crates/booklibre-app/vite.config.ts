import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import { execFileSync } from "node:child_process";
import { cpSync, readdirSync, readFileSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { basename, dirname, join } from "node:path";
import type { Plugin, ViteDevServer } from "vite";
import { creerFauxApercu } from "./src/apercu-faux";

// @ts-expect-error process is a nodejs global
const host = process.env.TAURI_DEV_HOST;
// @ts-expect-error process is a nodejs global
const devAlbum: string | undefined = process.env.BOOKLIBRE_ALBUM;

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
          "peecho";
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
      server.middlewares.use("/__dev/relais", relaisDev());
      server.middlewares.use("/__dev/apercu", apercuDev());
      // Le PDF d'une commande au harnais : `booklibre --preparer`, sous le profil
      // Peecho, dans un `commandes/` du répertoire temporaire vidé à chaque
      // fois, comme celui du dossier de données de la fenêtre. Le dos est
      // celui de la fenêtre à peu près : nu en souple sous 98 pages.
      server.middlewares.use("/__dev/preparer-commande", (req, res) => {
        if (req.method !== "POST") {
          res.statusCode = 405;
          res.end("POST seulement");
          return;
        }
        const commandes = join(tmpdir(), "booklibre-donnees", "commandes");
        const dest = join(commandes, "Album – Peecho");
        console.log(`[preparer-commande] ${dest}`);
        rmSync(commandes, { recursive: true, force: true });
        const repondre = (out: string) => {
          res.setHeader("Content-Type", "application/json");
          const { cover, spreads } = JSON.parse(read("album.json").toString());
          const souple = /souple/.test(req.url ?? "");
          const dos = {
            porte: !souple || spreads.length * 2 + 2 >= 98,
            texte: cover?.title ?? "",
            fond: "#ffffff",
            encre: "#1a1a1a",
          };
          res.end(JSON.stringify({ dossier: basename(dest), ...JSON.parse(out), dos }));
        };
        try {
          repondre(
            execFileSync(engineBinary, ["--preparer", dest, "--profil", "peecho", "-o", dir], {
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
      // En POST, l'album de l'écran (C-s4) : un réglage redessine avant que
      // l'écriture automatique l'ait posé sur le disque.
      server.middlewares.use("/__dev/cartes", (req, res) => {
        const repondre = (input?: string) => {
          try {
            res.setHeader("Content-Type", "application/json");
            const args = ["--dump-cartes", "-o", dir];
            if (input !== undefined) args.push("--album-stdin");
            res.end(
              execFileSync(engineBinary, args, {
                encoding: "utf8",
                input,
                maxBuffer: 64 * 1024 * 1024,
              }),
            );
          } catch (e) {
            res.statusCode = 500;
            res.end(String(e));
          }
        };
        if (req.method !== "POST") return repondre();
        let body = "";
        req.on("data", (c) => (body += c));
        req.on("end", () => repondre(body));
      });
      // Ce que le panneau Carte demande d'une carte (C-s4) : `{album, demande}`.
      server.middlewares.use("/__dev/carte-infos", (req, res) => {
        let body = "";
        req.on("data", (c) => (body += c));
        req.on("end", () => {
          try {
            const { album, demande } = JSON.parse(body);
            res.setHeader("Content-Type", "application/json");
            res.end(
              execFileSync(
                engineBinary,
                ["--carte-infos", JSON.stringify(demande), "--album-stdin", "-o", dir],
                { encoding: "utf8", input: JSON.stringify(album), maxBuffer: 16 * 1024 * 1024 },
              ),
            );
          } catch (e) {
            res.statusCode = 500;
            res.end(String(e));
          }
        });
      });
      // Le téléchargement d'un fond de carte, rejoué sans réseau (K3) : douze
      // pas, puis les relevés du dossier `fonds-factices` de l'album. Sans ce
      // dossier, la panne de réseau.
      server.middlewares.use("/__dev/carte-fond", (req, res) => {
        const pas = Number(new URL(req.url ?? "", "http://x").searchParams.get("pas"));
        setTimeout(() => {
          try {
            if (pas === 12) cpSync(join(dir, "fonds-factices"), join(dir, "cartes"), { recursive: true });
          } catch {
            res.statusCode = 500;
          }
          res.end();
        }, 150);
      });
      // Les villes que le panneau propose quand on ajoute un lieu (K1).
      server.middlewares.use("/__dev/lieux", (req, res) => {
        const demande = new URL(req.url ?? "", "http://x").searchParams;
        const args = [`--chercher-lieux=${demande.get("texte") ?? ""}`, `--pres=${demande.get("pres") ?? "[]"}`];
        try {
          res.setHeader("Content-Type", "application/json");
          res.end(execFileSync(engineBinary, args, { encoding: "utf8" }));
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
        const profil = new URL(req.url ?? "", "http://x").searchParams.get("profil") ?? "peecho";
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
      // Le jour et le pays de chaque photo posée, pour les pages d'ouverture.
      server.middlewares.use("/__dev/reperes", (_req, res) => {
        try {
          res.setHeader("Content-Type", "application/json");
          res.end(execFileSync(engineBinary, ["--reperes", "-o", dir], { encoding: "utf8" }));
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
 * Le faux relais, pour le harnais : les commandes Tauri `relais_*` rejouées
 * en mémoire. Aucun secret, aucun réseau, rien sur le disque, et la page de
 * paiement n'ouvre rien. Les prix sont inventés.
 *
 * - `POST /__dev/relais/suivant {id?, etat?, payable?, commandes?, suite?}`
 *   pose ces champs sur la dernière commande (ou celle nommée).
 * - `POST /__dev/relais/panne` : `{"livres": true}` fait échouer la liste,
 *   `{"vide": true}` n'ouvre aucun livre, `{"absent": true}` rejoue un build
 *   sans relais, `{"refus": {"payer": "page_deja_ouverte"}}` fait refuser une
 *   action par ce mot, une fois, `{"lent": 3000}` retarde les envois.
 */
function relaisDev() {
  type Commande = Record<string, unknown> & { id: string; etat: string };
  const commandes: Commande[] = [];
  let panne: { livres?: boolean; vide?: boolean; absent?: boolean; horsTaxe?: boolean; refus?: Record<string, string>; lent?: number } = {};
  const vue = () => [...commandes].reverse();
  const trouver = (id: string) => {
    const c = commandes.find((x) => x.id === id);
    if (!c) throw new Error("etat");
    return c;
  };
  const dans24h = () => new Date(Date.now() + 24 * 3600 * 1000).toISOString();
  const PAYS = ["FR", "DE", "BE", "ES"];
  const LIVRES = [
    ["carre-21", "rigide", 24, 300],
    ["carre-21", "rigide-luxe", 20, 480],
    ["carre-21", "souple", 20, 300],
    ["carre-29", "rigide", 24, 300],
    ["portrait-a4", "rigide", 24, 300],
    ["portrait-a4", "rigide-luxe", 24, 480],
    ["portrait-a4", "souple", 20, 300],
    ["portrait-a4", "souple-luxe", 20, 480],
    ["paysage-a4", "rigide", 24, 300],
    ["paysage-a4", "rigide-luxe", 24, 480],
    ["paysage-a4", "souple", 20, 300],
    ["portrait-lettre", "rigide", 24, 300],
    ["paysage-lettre", "rigide", 24, 300],
    ["portrait-a5", "rigide", 24, 300],
    ["portrait-a5", "rigide-luxe", 20, 480],
    ["portrait-a5", "souple", 20, 300],
    ["paysage-a5", "rigide", 24, 300],
    ["paysage-a5", "souple", 20, 300],
  ].map(([format, finition, min, max]) => ({ format, finition, pages: { min, max }, pays: PAYS }));
  let choix: Record<string, unknown> = {};
  const actions: Record<string, (b: any) => unknown> = {
    livres: () => {
      if (panne.absent) return null;
      if (panne.livres) throw new Error("reseau");
      return panne.vide ? [] : LIVRES;
    },
    // La Belgique et l'Espagne : pays sans TTC.
    prix: (b) => {
      choix = b;
      const livre = 1700 + b.pages * 14;
      const tva = panne.horsTaxe ? null : ({ FR: 550, DE: 700 }[b.pays as string] ?? null);
      return {
        livre_ht_centimes: livre,
        port_ht_centimes: 900,
        tva_pb: tva,
        prix_ttc_centimes: tva === null ? null : Math.round((livre + 900) * (1 + tva / 10000)),
      };
    },
    dos: (b) => (b.texte.length > 60 ? "caracteres" : b.texte.length > 50 ? "longueur" : null),
    attente: (b) => {
      if (!/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(String(b.email ?? ""))) throw new Error("email");
      if (PAYS.includes(b.pays)) throw new Error("pays_ouvert");
      return null;
    },
    panne: (b) => (panne = b),
    creer: (b) => {
      const c = {
        id: `faux${Date.now().toString(36)}`,
        mode: "sandbox",
        date: new Date().toISOString().slice(0, 10),
        format: choix.format,
        finition: choix.finition,
        pays: b.pays,
        pages: choix.pages,
        etat: "attente_fichier",
        payable: null,
        commandes: [],
        suite: "deposer",
      };
      commandes.push(c);
      return c;
    },
    envoyer: (b) => {
      Object.assign(trouver(b.id), { etat: "fichier_fige", suite: "page" });
      return null;
    },
    payer: (b) => {
      Object.assign(trouver(b.id), { etat: "page_ouverte", payable: dans24h(), suite: "rouvrir" });
      return null;
    },
    abandonner: (b) => {
      Object.assign(trouver(b.id), { etat: "abandonnee", suite: null });
      return vue();
    },
    retirer: (b) => {
      commandes.splice(commandes.indexOf(trouver(b.id)), 1);
      return vue();
    },
    relire: () => ({ commandes: vue(), erreur: null }),
    suivant: (b) => Object.assign(b.id ? trouver(b.id) : commandes[commandes.length - 1], b),
  };
  return (req: any, res: any) => {
    const action = (req.url ?? "").replace(/^\//, "").split("?")[0];
    let corps = "";
    req.on("data", (c: Buffer) => (corps += c));
    req.on("end", async () => {
      try {
        const faire = actions[action];
        if (!faire) throw new Error(`action inconnue : ${action}`);
        if (action === "envoyer" && panne.lent) await new Promise((r) => setTimeout(r, panne.lent));
        const refus = panne.refus?.[action];
        if (refus) {
          delete panne.refus![action];
          throw new Error(refus);
        }
        const r = faire(corps ? JSON.parse(corps) : {});
        res.setHeader("Content-Type", "application/json");
        res.end(JSON.stringify(r ?? null));
      } catch (e: any) {
        res.statusCode = 500;
        res.end(String(e?.message ?? e));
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
