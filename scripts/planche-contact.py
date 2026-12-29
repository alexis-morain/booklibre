#!/usr/bin/env python3
"""La planche-contact de « Transformer cette page », par le vrai PDF.

    planche-contact.py ALBUM TRAVAIL SORTIE.jpg PLANCHES [GRAINE]

ALBUM est un dossier d'album composé, jamais modifié ; TRAVAIL un dossier jeté
et refait ; PLANCHES des numéros à partir de 1, « 3,7,12 ». Chaque ligne montre
la planche d'avant puis ses six variantes. Demande Pillow et pdftoppm.
"""
import glob
import json
import pathlib
import shutil
import subprocess
import sys

from PIL import Image, ImageDraw, ImageFont

BOOKLIBRE = pathlib.Path(__file__).parent.parent / "target/release/booklibre"
LARGEUR, BLANC, COLONNES = 520, 12, 4


def main(album, travail, sortie, planches, graine="0"):
    shutil.rmtree(travail, ignore_errors=True)
    shutil.copytree(album, travail, ignore=shutil.ignore_patterns("*.pdf", "export.json"))
    lignes = json.loads(
        subprocess.run([BOOKLIBRE, "--transformer", graine, "-o", travail],
                       check=True, capture_output=True, text=True).stdout)
    fichier = pathlib.Path(travail, "album.json")
    contenu = json.loads(fichier.read_text())
    rangs, spreads = [], []
    for p in (int(x) - 1 for x in planches.split(",")):
        rang = [(f"planche {p + 1}, avant", len(spreads))]
        spreads.append(contenu["spreads"][p])
        for v in lignes[p]["variantes"]:
            rang.append((v["style"], len(spreads)))
            spreads.append(v["spread"])
        rangs.append(rang)
    contenu["spreads"] = spreads
    fichier.write_text(json.dumps(contenu))
    subprocess.run([BOOKLIBRE, "--print", "--profil", "generique", "-o", travail],
                   check=True, capture_output=True)
    subprocess.run(["pdftoppm", "-r", "50", "-png", f"{travail}/album-print.pdf",
                    f"{travail}/pg"], check=True)
    # Le profil générique met la couverture en première et dernière pages.
    pages = [Image.open(f).convert("RGB") for f in sorted(glob.glob(f"{travail}/pg*.png"))[1:-1]]
    assert len(pages) == len(spreads), f"{len(pages)} pages pour {len(spreads)} planches"
    haut = round(pages[0].height * LARGEUR / pages[0].width)
    police = ImageFont.load_default(15)
    pas = haut + 32
    total = sum(((len(r) - 1) // COLONNES + 1) * pas + 18 for r in rangs) + BLANC
    toile = Image.new("RGB", (COLONNES * (LARGEUR + BLANC) + BLANC, total), "#d4d4d2")
    trait, y = ImageDraw.Draw(toile), BLANC
    for rang in rangs:
        for n, (nom, k) in enumerate(rang):
            x, yy = BLANC + n % COLONNES * (LARGEUR + BLANC), y + n // COLONNES * pas
            trait.text((x, yy), nom, fill="black", font=police)
            toile.paste(pages[k].resize((LARGEUR, haut), Image.LANCZOS), (x, yy + 20))
        y += ((len(rang) - 1) // COLONNES + 1) * pas + 18
    toile.save(sortie, quality=88)


if __name__ == "__main__":
    if len(sys.argv) not in (5, 6):
        sys.exit(__doc__)
    main(*sys.argv[1:])
