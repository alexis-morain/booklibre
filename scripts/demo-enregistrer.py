#!/usr/bin/env python3
"""Enregistre les réponses du harnais pour la démo en ligne (`scripts/demo.sh`).

Lance le serveur de dev de l'app sur une COPIE de l'album composé (le harnais
écrit le vrai album.json : jamais l'original), demande une à une les réponses
GET que la démo rejouera, de façon déterministe : on énumère les planches, les
cases, les photos, les formats, on ne crawle pas. Écrit `demo-data/` et son
manifeste. Dépend de Pillow (vignettes) et de node (le serveur).

Deux albums en entrée, le même livre composé deux fois, en français puis en
anglais (`booklibre --langue`) : mêmes photos, mêmes planches, seuls les mots
que la composition écrit diffèrent (titre, chapitres, dates, colophon). La
démo sert celui de la langue de l'interface ; vignettes, fiches et réserves
sont communes. Deux albums qui ne posent pas les mêmes photos aux mêmes
places sont refusés.

Ce qui ne sort JAMAIS d'ici :
- un chemin de cette machine (JSON scrutés avant la fin, échec sinon) ;
- l'EXIF ou le GPS d'une image (JPEG réencodés sans métadonnées, le profil
  couleur excepté) ; le GPS des fiches est arrondi à deux décimales (~1 km) ;
- une police du système : un album dont la face n'est pas celle du moteur est
  refusé, le moteur n'a que Source Sans 3 (SIL OFL 1.1) à offrir.
"""

import argparse
import io
import json
import os
import shutil
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.parse
import urllib.request
from pathlib import Path

PORT = 1420
PLAFOND = 25 * 1024 * 1024  # Cloudflare Workers assets : 25 MiB par fichier
RACINE = Path(__file__).resolve().parent.parent
APP = RACINE / "crates" / "booklibre-app"


def cle_de_route(chemin: str, params: dict[str, str]) -> str:
    """Jumelle de `demo.ts::cleDeRoute` : le chemin, puis `k=v` triés."""
    paires = sorted(params.items())
    return "\n".join([chemin] + [f"{k}={v}" for k, v in paires])


class Harnais:
    def __init__(self, album: Path):
        self.album = album
        self.proc: subprocess.Popen | None = None

    def __enter__(self):
        env = dict(os.environ, BOOKLIBRE_ALBUM=str(self.album))
        self.proc = subprocess.Popen(
            ["npx", "vite", "--port", str(PORT), "--strictPort"],
            cwd=APP, env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
        )
        for _ in range(120):
            if self.proc.poll() is not None:
                sys.exit("le serveur de dev s'est arrêté au démarrage (port 1420 pris ?)")
            try:
                self.demander("/__dev/album")
                return self
            except (urllib.error.URLError, ConnectionError):
                time.sleep(0.5)
        sys.exit("le serveur de dev ne répond pas")

    def __exit__(self, *_):
        if self.proc:
            self.proc.terminate()
            try:
                self.proc.wait(10)
            except subprocess.TimeoutExpired:
                self.proc.kill()

    def demander(self, chemin: str, params: dict[str, str] | None = None, methode="GET") -> bytes:
        q = "?" + urllib.parse.urlencode(params, quote_via=urllib.parse.quote) if params else ""
        req = urllib.request.Request(f"http://localhost:{PORT}{chemin}{q}", method=methode,
                                     data=b"" if methode == "POST" else None)
        with urllib.request.urlopen(req, timeout=300) as r:
            return r.read()


def vignette_web(octets: bytes, px: int, qualite: int) -> bytes:
    from PIL import Image

    im = Image.open(io.BytesIO(octets))
    icc = im.info.get("icc_profile")
    im = im.convert("RGB")
    im.thumbnail((px, px))
    sortie = io.BytesIO()
    # Aucun `exif=` : Pillow n'en écrit pas. Le profil couleur, lui, est gardé :
    # le retirer déplacerait les couleurs.
    im.save(sortie, "JPEG", quality=qualite, optimize=True, progressive=True,
            **({"icc_profile": icc} if icc else {}))
    return sortie.getvalue()


def alleger_pdf(octets: bytes, qualite: int) -> bytes:
    """Réencode les JPEG du PDF d'aperçu, comme les vignettes : le moteur les y
    passe tels quels, et 85 photos de 1600 px font plus de 25 Mio. Même taille
    en pixels, même espace couleur : seul le débit baisse. Demande pikepdf."""
    try:
        import pikepdf
        from PIL import Image
    except ImportError:
        sys.exit("le PDF d'aperçu dépasse 25 Mio : pikepdf est nécessaire pour l'alléger (pip install pikepdf)")
    pdf = pikepdf.open(io.BytesIO(octets))
    for obj in pdf.objects:
        if not isinstance(obj, pikepdf.Stream) or obj.get("/Subtype") != "/Image" or obj.get("/Filter") != "/DCTDecode":
            continue
        brut = obj.read_raw_bytes()
        im = Image.open(io.BytesIO(brut))
        if im.mode != "RGB":
            continue
        sortie = io.BytesIO()
        im.save(sortie, "JPEG", quality=qualite, optimize=True, progressive=True)
        if len(sortie.getvalue()) < len(brut):
            obj.write(sortie.getvalue(), filter=pikepdf.Name.DCTDecode)
    sortie = io.BytesIO()
    pdf.save(sortie, compress_streams=True, object_stream_mode=pikepdf.ObjectStreamMode.generate)
    return sortie.getvalue()


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("album", type=Path, help="dossier de l'album composé en français")
    ap.add_argument("album_en", type=Path, help="dossier du même album composé en anglais")
    ap.add_argument("sortie", type=Path, help="dossier d'écriture de demo-data/")
    # 1200 px suffit à une pleine page sur un écran Retina de 1440 px, et la
    # démo charge toutes les vignettes à l'arrivée : en 1600, 25 Mo.
    ap.add_argument("--px", type=int, default=1200)
    ap.add_argument("--qualite", type=int, default=72)
    a = ap.parse_args()

    albums = {"fr": a.album.resolve(), "en": a.album_en.resolve()}
    for album_dir in albums.values():
        if not (album_dir / "album.json").is_file():
            sys.exit(f"{album_dir} n'est pas un album composé (album.json absent)")
    composition = {
        l: [(p["template"], [c["src"] for c in p["slots"]]) for p in json.loads((d / "album.json").read_text())["spreads"]]
        for l, d in albums.items()
    }
    if composition["fr"] != composition["en"]:
        sys.exit("les deux albums ne posent pas les mêmes photos aux mêmes places : ce n'est pas le même livre")
    sortie = a.sortie.resolve()
    if sortie.exists():
        shutil.rmtree(sortie)
    sortie.mkdir(parents=True)

    for album_dir in albums.values():
        if json.loads((album_dir / "album.json").read_text()).get("police"):
            sys.exit("cet album porte une police choisie : la démo n'embarque que la face du moteur (Source Sans 3)")

    # Le harnais écrit album.json : on lui donne une copie, `.cache/` comprise.
    tmp = Path(tempfile.mkdtemp(prefix="demo-album-"))
    copies = {l: tmp / f"album-{l}" for l in albums}
    for l, d in albums.items():
        shutil.copytree(d, copies[l])
    interdits = [str(Path.home()), str(tmp), *map(str, albums.values())]

    routes: dict[str, dict] = {}
    octets_total = 0

    def poser(chemin: str, params: dict[str, str], nom: str, donnees: bytes, type_: str,
              langue: str | None = None) -> None:
        """`langue` : une réponse qui existe dans les deux langues du livre,
        l'interface choisit la sienne (`demo.ts::repondre`)."""
        nonlocal octets_total
        if len(donnees) > PLAFOND:
            sys.exit(f"{nom} pèse {len(donnees) / 2**20:.1f} Mio : au-dessus du plafond de 25 Mio par fichier")
        cible = sortie / nom
        cible.parent.mkdir(parents=True, exist_ok=True)
        cible.write_bytes(donnees)
        octets_total += len(donnees)
        cle = cle_de_route(chemin, params)
        if langue is None:
            routes[cle] = {"f": nom, "t": type_}
        else:
            route = routes.setdefault(cle, {"f": nom, "t": type_, "langues": {}})
            route["langues"][langue] = nom
            if langue == "en":
                route["f"] = nom

    def poser_json(chemin, params, nom, valeur, langue=None) -> None:
        poser(chemin, params, nom, json.dumps(valeur, ensure_ascii=False, separators=(",", ":")).encode(),
              "application/json", langue)

    def ce_qui_change_avec_la_langue(h: Harnais, l: str) -> dict:
        """L'album d'ouverture, les légendes proposées, les deux PDF : ce que
        la composition a écrit dans la langue du livre."""
        def json_de(chemin, params=None):
            return json.loads(h.demander(chemin, params))

        # L'album d'ouverture : ni le dossier de la copie ni celui des photos.
        ouvert = json_de("/__dev/album")
        ouvert["dir"] = "demo"
        ouvert["racine"] = "demo"
        ouvert["album"].pop("root", None)
        poser_json("/__dev/album", {}, f"album-{l}.json", ouvert, l)
        for i, p in enumerate(ouvert["album"]["spreads"], 1):
            if p["slots"]:
                poser_json("/__dev/proposition", {"planche": str(i), "langue": l}, f"proposition/{i}-{l}.json",
                           json_de("/__dev/proposition", {"planche": str(i), "langue": l}))
        # L'aperçu fidèle : le PDF de l'album, puis celui de la couverture (rendu à la demande).
        pdf_album = h.demander("/__dev/pdf", {"quoi": "album"})
        if len(pdf_album) > PLAFOND:
            avant = len(pdf_album)
            pdf_album = alleger_pdf(pdf_album, a.qualite)
            print(f"PDF d'aperçu ({l}) allégé : {avant / 2**20:.1f} -> {len(pdf_album) / 2**20:.1f} Mio")
        poser("/__dev/pdf", {"quoi": "album"}, f"album-{l}.pdf", pdf_album, "application/pdf", l)
        h.demander("/__dev/couverture", {"profil": "cloudprinter"}, "POST")
        poser("/__dev/pdf", {"quoi": "couverture"}, f"couverture-{l}.pdf",
              h.demander("/__dev/pdf", {"quoi": "couverture"}), "application/pdf", l)
        print(f"livre en {l} : « {ouvert['album']['title']} »")
        return ouvert

    try:
        with Harnais(copies["en"]) as h:
            ce_qui_change_avec_la_langue(h, "en")
        with Harnais(copies["fr"]) as h:
            def json_de(chemin, params=None):
                return json.loads(h.demander(chemin, params))

            def enregistrer(chemin, params, nom):
                poser_json(chemin, params or {}, nom, json_de(chemin, params))

            ouvert = ce_qui_change_avec_la_langue(h, "fr")
            alb = ouvert["album"]
            srcs = ouvert["thumb_srcs"]
            planches = alb["spreads"]
            print(f"album : {len(planches)} planches, {len(srcs)} photos")

            for chemin, nom in [("/__dev/curation", "curation.json"), ("/__dev/geometrie", "geometrie.json"),
                                ("/__dev/cartes", "cartes.json"), ("/__dev/ornements", "ornements.json"), ("/__dev/stickers", "stickers.json"), ("/__dev/stickers-connus", "stickers-connus.json"),
                                ("/__dev/themes", "themes.json"),
                                ("/__dev/printers", "printers.json"), ("/__dev/releve", "releve.json")]:
                enregistrer(chemin, None, nom)
            # La géométrie du format de l'album, par la requête du panneau Format.
            fmt = f"{alb['trim_mm']['w']:g}x{alb['trim_mm']['h']:g}"
            enregistrer("/__dev/geometrie", {"format": fmt, "bleed": f"{alb['bleed_mm']:g}"}, "geometrie-format.json")
            for langue in ("fr", "en"):
                enregistrer("/__dev/dates", {"langue": langue}, f"dates-{langue}.json")

            # La face du moteur, celle que le moteur embarque : jamais une face du système.
            poser("/__dev/police", {}, "SourceSans3-Regular.ttf", h.demander("/__dev/police"), "font/ttf")

            # Les planches : légende proposée, réserve (de la planche, puis de chaque case),
            # gabarits compatibles avec les photos qu'elle porte.
            for i, p in enumerate(planches, 1):
                if not p["slots"]:
                    continue
                enregistrer("/__dev/reserve", {"planche": str(i)}, f"reserve/{i}.json")
                for k in range(1, len(p["slots"]) + 1):
                    enregistrer("/__dev/reserve", {"planche": str(i), "case": str(k)}, f"reserve/{i}-{k}.json")
                liste = json.dumps([s["src"] for s in p["slots"]], ensure_ascii=False, separators=(",", ":"))
                enregistrer("/__dev/gabarits", {"srcs": liste}, f"gabarits/{i}.json")
            print("planches : enregistrées")

            for n, src in enumerate(srcs, 1):
                fiche = json_de("/__dev/fiche", {"src": src})
                if fiche.get("gps"):
                    fiche["gps"] = [round(c, 2) for c in fiche["gps"]]
                poser_json("/__dev/fiche", {"src": src}, f"fiche/{n:04d}.json", fiche)
                brut = h.demander("/__dev/thumb", {"src": src})
                poser("/__dev/thumb", {"src": src}, f"thumb/{n:04d}.jpg", vignette_web(brut, a.px, a.qualite), "image/jpeg")
            print(f"photos : {len(srcs)} vignettes et fiches")

    finally:
        shutil.rmtree(tmp, ignore_errors=True)

    (sortie / "manifest.json").write_text(json.dumps({"version": 1, "routes": routes}, ensure_ascii=False))

    # Aucun chemin de cette machine, ni dans un JSON ni dans un PDF.
    for f in sortie.rglob("*"):
        if f.suffix in (".json", ".pdf"):
            contenu = f.read_bytes()
            for chaine in interdits:
                if chaine.encode() in contenu:
                    sys.exit(f"{f.relative_to(sortie)} contient un chemin de cette machine : {chaine}")
    print(f"demo-data : {len(routes)} réponses, {octets_total / 2**20:.1f} Mio")


if __name__ == "__main__":
    main()
