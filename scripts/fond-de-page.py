#!/usr/bin/env python3
"""Le fond de page, lu sur le papier et dans le fichier (F-s1).

Les tests Rust lisent le flux de contenu : ce qu'ils disent, c'est que
l'opérateur est là, au bon rang, aux bonnes bornes. Ils ne disent pas ce que
voit le lecteur. Cette sonde fait les deux dernières mesures :

  1. **le fichier** passe PDF/A-2b (veraPDF) et le prévol Cloudprinter ne
     gagne aucun défaut à cause d'un fond de page (le même album sans fond sert
     de témoin) ;
  2. **le raster** : sur une planche à gauche noire, à droite crème, l'aplat
     couvre sa page fond perdu compris sur les trois bords extérieurs, change
     de couleur au pli et pas ailleurs, et l'encre par défaut d'un bloc et d'un
     ornement posés sur le noir est claire — la légende ne disparaît pas.

Le mutant : la même planche, sans le fond, doit rendre un papier blanc et une
encre sombre. Une sonde qui ne se prouve pas mordante ne mesure rien.

Usage : scripts/fond-de-page.py [chemin du binaire]
Prérequis : macOS (sips) et Pillow, comme `pdf-png.py`. veraPDF est facultatif
et son absence est annoncée. Sort non nul au premier écart.
"""

import copy
import json
import os
import shutil
import subprocess
import sys
import tempfile

from PIL import Image

BIN = sys.argv[1] if len(sys.argv) > 1 else "target/release/booklibre"
FORMAT = "carre-21"
# `lulu` rend des planches doubles sans couverture dedans : la page 1 du
# fichier est la planche entière, dans le repère de `--dump-geometry`.
PROFIL = "lulu"
PX_PAR_MM = 4

NOIR = (0x00, 0x00, 0x00)
CREME = (0xF3, 0xEA, 0xD8)

geo = json.loads(subprocess.check_output([BIN, "--dump-geometry", "--format", FORMAT]))
media = geo["media"]
trim = geo["trim_mm"]
bleed = geo["bleed_mm"]
PLI = media["w"] / 2

BLOC_G = {"x": 40.0, "y": 100.0, "w": 90.0, "h": 20.0}
BLOC_D = {"x": 260.0, "y": 100.0, "w": 90.0, "h": 20.0}
ORNEMENT_G = {"x": 40.0, "y": 60.0, "w": 100.0, "h": 5.0}


def bloc(boite):
    return {
        **boite,
        "type": "texte",
        "texte": "Fond de page",
        "taille_pt": 28.0,
    }


def album(avec_fonds):
    planche = {
        "template": "vide",
        "slots": [],
        "objets": [
            bloc(BLOC_G),
            bloc(BLOC_D),
            {
                **ORNEMENT_G,
                "type": "ornement",
                "pack": "colophon",
                "id": "filet-losange",
            },
        ],
    }
    if avec_fonds:
        planche["fond_gauche"] = "#000000"
        planche["fond_droite"] = "#f3ead8"
    return {
        "version": 3,
        "title": "fond de page",
        "root": ".",
        "trim_mm": {"w": trim["w"], "h": trim["h"]},
        "bleed_mm": bleed,
        # La première planche est celle de la couverture intérieure : la
        # nôtre est la deuxième, comme dans un livre.
        "spreads": [{"template": "vide", "slots": []}, planche],
    }


def poser(td, nom, contenu):
    dossier = os.path.join(td, nom)
    os.makedirs(dossier)
    with open(os.path.join(dossier, "album.json"), "w", encoding="utf-8") as f:
        json.dump(contenu, f)
    return dossier


def rendre(dossier):
    r = subprocess.run(
        [BIN, "--print", "--profil", PROFIL, "-o", dossier],
        capture_output=True,
        text=True,
    )
    if r.returncode != 0:
        print(f"fond-de-page : le tirage a refusé\n{r.stderr}", file=sys.stderr)
        sys.exit(1)
    pdfs = sorted(n for n in os.listdir(dossier) if n.endswith(".pdf"))
    tirage = [n for n in pdfs if "print" in n] or pdfs
    if not tirage:
        print("fond-de-page : aucun PDF produit", file=sys.stderr)
        sys.exit(1)
    return os.path.join(dossier, tirage[0])


def rasteriser(pdf, td, nom):
    """La première page du fichier, sur fond blanc, en RVB."""
    png = os.path.join(td, f"{nom}.png")
    subprocess.check_call(
        ["sips", "-s", "format", "png", "-Z", str(int(media["w"] * PX_PAR_MM)),
         pdf, "--out", png],
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
    )
    brut = Image.open(png)
    fond = Image.new("RGB", brut.size, (255, 255, 255))
    fond.paste(brut, mask=brut.split()[-1] if brut.mode == "RGBA" else None)
    return fond


def rendre_la_planche_de_fond(dossier, td, nom):
    """sips ne rasterise que la première page : l'album de tirage n'a donc
    qu'une planche, celle à fond."""
    return rasteriser(rendre(dossier), td, nom)


def proche(a, b, tol=6):
    return all(abs(x - y) <= tol for x, y in zip(a, b))


def luminance(p):
    return 0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2]


def pixel(im, x_mm, y_mm_haut):
    """Un pixel, en millimètres depuis le coin haut-gauche de la feuille."""
    x = min(im.width - 1, max(0, int(x_mm * im.width / media["w"])))
    y = min(im.height - 1, max(0, int(y_mm_haut * im.height / media["h"])))
    return im.getpixel((x, y))


def boite_px(im, b, marge=0.0):
    """Une boîte du moteur (origine en bas) en pixels du raster (origine en haut)."""
    k = im.width / media["w"]
    return (
        int((b["x"] - marge) * k),
        int((media["h"] - b["y"] - b["h"] - marge) * k),
        int((b["x"] + b["w"] + marge) * k),
        int((media["h"] - b["y"] + marge) * k),
    )


def extremes(im, b):
    """La plus claire et la plus sombre des luminances dans une boîte."""
    vignette = im.crop(boite_px(im, b)).convert("L")
    return vignette.getextrema()


echecs = []


def verifier(ok, quoi):
    print(("  ok   " if ok else "  FAIL ") + quoi)
    if not ok:
        echecs.append(quoi)


with tempfile.TemporaryDirectory() as td:
    # Pour que la page 1 du fichier soit la planche à fond, l'album du tirage
    # n'a qu'une planche : celle-là. (L'album complet sert au prévol.)
    seule = lambda a: {**a, "spreads": [a["spreads"][1]]}
    avec = album(True)
    sans = album(False)

    # -- 1. le fichier ------------------------------------------------------
    pdf_avec = rendre(poser(td, "tirage-avec", seule(avec)))
    if shutil.which("verapdf"):
        r = subprocess.run(
            ["verapdf", "-f", "2b", "--format", "text", pdf_avec],
            capture_output=True,
            text=True,
        )
        verifier(r.stdout.startswith("PASS"), "un album à fonds passe PDF/A-2b (veraPDF)")
    else:
        print("  saut : veraPDF absent (brew install verapdf), PDF/A-2b non mesuré")

    def regles(contenu, nom):
        dossier = poser(td, nom, contenu)
        r = subprocess.run(
            [BIN, "--prevol", "--profil", "cloudprinter", "-o", dossier],
            capture_output=True,
            text=True,
        )
        # Sort non nul sur un bloquant : le rapport est sur la sortie standard
        # dans les deux cas.
        rapport = json.loads(r.stdout[r.stdout.index("{"):])
        return sorted(
            (d["regle"], d.get("planche"), d["bloquant"]) for d in rapport["defauts"]
        )

    r_avec, r_sans = regles(avec, "prevol-avec"), regles(sans, "prevol-sans")
    verifier(
        r_avec == r_sans,
        "le prévol Cloudprinter ne gagne aucun défaut à cause du fond"
        + ("" if r_avec == r_sans else f" : {r_avec} contre {r_sans}"),
    )

    # -- 2. le raster -------------------------------------------------------
    im = rendre_la_planche_de_fond(poser(td, "r-avec", seule(avec)), td, "avec")
    k = im.width / media["w"]

    # Le fond perdu : les trois bords extérieurs, à 0,5 mm de la feuille.
    verifier(proche(pixel(im, 0.5, media["h"] / 2), NOIR), "fond perdu à gauche : noir")
    verifier(proche(pixel(im, 0.5, 0.5), NOIR), "fond perdu en haut à gauche : noir")
    verifier(
        proche(pixel(im, 0.5, media["h"] - 0.5), NOIR), "fond perdu en bas à gauche : noir"
    )
    verifier(
        proche(pixel(im, media["w"] - 0.5, media["h"] / 2), CREME),
        "fond perdu à droite : crème",
    )
    verifier(
        proche(pixel(im, media["w"] - 0.5, 0.5), CREME), "fond perdu en haut à droite : crème"
    )
    verifier(
        proche(pixel(im, media["w"] - 0.5, media["h"] - 0.5), CREME),
        "fond perdu en bas à droite : crème",
    )
    # Le pli : la couleur change à lui et nulle part ailleurs.
    verifier(proche(pixel(im, PLI - 1.0, 20.0), NOIR), "un millimètre avant le pli : noir")
    verifier(proche(pixel(im, PLI + 1.0, 20.0), CREME), "un millimètre après le pli : crème")
    verifier(proche(pixel(im, PLI - 40.0, 20.0), NOIR), "la page de gauche reste noire")
    verifier(proche(pixel(im, PLI + 40.0, 20.0), CREME), "la page de droite reste crème")

    # L'encre par défaut : claire sur le noir, sombre sur le crème.
    bas_g, haut_g = extremes(im, BLOC_G)
    bas_d, haut_d = extremes(im, BLOC_D)
    verifier(haut_g > 200, f"le bloc sur le noir s'imprime clair (max {haut_g})")
    verifier(bas_d < 100, f"le bloc sur le crème s'imprime sombre (min {bas_d})")
    bas_o, haut_o = extremes(im, ORNEMENT_G)
    verifier(haut_o > 200, f"l'ornement par défaut sur le noir s'imprime clair (max {haut_o})")

    # -- le mutant : sans fond, la planche est blanche et l'encre sombre ----
    mut = rendre_la_planche_de_fond(poser(td, "r-sans", seule(sans)), td, "sans")
    verifier(
        proche(pixel(mut, 0.5, media["h"] / 2), (255, 255, 255)),
        "mutant : sans fond, le bord de la feuille reste blanc",
    )
    verifier(
        extremes(mut, BLOC_G)[0] < 100,
        "mutant : sans fond, l'encre du bloc de gauche est sombre",
    )
    verifier(
        not proche(pixel(mut, PLI - 40.0, 20.0), NOIR),
        "mutant : la sonde sait voir qu'il n'y a pas de fond",
    )

if echecs:
    print(f"fond-de-page : {len(echecs)} écart(s)", file=sys.stderr)
    sys.exit(1)
print("fond-de-page : aplat, pli, fond perdu et encre lus sur le papier")
