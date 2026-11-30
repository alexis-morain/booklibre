#!/usr/bin/env python3
"""Les quatre coins d'une case carnet inclinée, mesurés sur le papier (C-s1).

Une case carnet porte un angle et un bord blanc, et ne se rogne jamais : tout
le prévol, le linter et l'éditeur la mesurent par sa fenêtre, son angle autour
du centre et son bord. Si l'émetteur la posait ailleurs que la géométrie ne le
dit, le prévol jurerait qu'elle est au large de la coupe alors qu'elle n'y est
pas. Le raster est le seul juge : il lit ce qui est imprimé.

On pose deux cases (une rouge, une bleue, penchées en sens inverse) sur un
fond de page gris, on exporte, on rasterise à dix pixels par millimètre, et on
compare chaque **coin de la photo** à celui que la géométrie annonce, calculé
ici à la main (jamais par `scene::corners`, qui mesurerait le code par
lui-même). On vérifie aussi le bord : blanc juste hors de la fenêtre, fond de
page au-delà.

Usage : scripts/carnet-encre.py [chemin du binaire]
Prérequis : macOS (sips) et Pillow, comme `ornement-encre.py`. Sort non nul au
premier écart.
"""

import json
import math
import os
import subprocess
import sys
import tempfile

from PIL import Image

BIN = sys.argv[1] if len(sys.argv) > 1 else "target/release/booklibre"
FORMAT = "carre-21"
PROFIL = "lulu"
TOLERANCE_MM = 0.5
PX_PAR_MM = 10
# L'essai de C-s1, hors famille, puis deux dispositions de la famille retenue au
# banc (C-s2) : les deux styles, et des cellules de formes différentes.
TEMPLATES = ["g_1x1q_1x1q_k4w5", "g_1x1l_1x1l_k5w6", "g_1x1q_1x1c_k3w5"]
FOND = (0x99, 0xAA, 0xBB)
COULEURS = [(220, 20, 20), (20, 20, 220)]

geo = json.loads(subprocess.check_output([BIN, "--dump-geometry", "--format", FORMAT]))
media, trim, bleed = geo["media"], geo["trim_mm"], geo["bleed_mm"]


def coins(x, y, w, h, angle):
    """Les quatre coins d'une boîte tournée autour de son centre, repère moteur."""
    cx, cy, a = x + w / 2, y + h / 2, math.radians(angle)
    pts = [(x, y), (x + w, y), (x + w, y + h), (x, y + h)]
    return [
        (
            cx + (px - cx) * math.cos(a) - (py - cy) * math.sin(a),
            cy + (px - cx) * math.sin(a) + (py - cy) * math.cos(a),
        )
        for px, py in pts
    ]


def mesurer(TEMPLATE):
    """Un album d'une planche carnet : tirage, raster, quatre coins et bord par case."""
    echecs = 0
    t = geo["templates"][TEMPLATE]
    angles, bords = t["carnet"]["angles"], t["carnet"]["bords"]

    with tempfile.TemporaryDirectory() as td:
        dossier = os.path.join(td, "album")
        os.makedirs(dossier)
        for i, rgb in enumerate(COULEURS):
            Image.new("RGB", (1200, 1600), rgb).save(os.path.join(dossier, f"p{i}.jpg"), quality=95)
        album = {
            "version": 6,
            "title": "carnet",
            "root": dossier,
            "trim_mm": {"w": trim["w"], "h": trim["h"]},
            "bleed_mm": bleed,
            "spreads": [
                {
                    "template": TEMPLATE,
                    "slots": [{"src": f"p{i}.jpg", "focal": [0.5, 0.5]} for i in range(2)],
                    "fond_gauche": "#99aabb",
                    "fond_droite": "#99aabb",
                }
            ],
        }
        with open(os.path.join(dossier, "album.json"), "w", encoding="utf-8") as f:
            json.dump(album, f)
        rendu = subprocess.run(
            [BIN, "--print", "--profil", PROFIL, "-o", dossier], capture_output=True, text=True
        )
        if rendu.returncode != 0:
            print(f"carnet-encre : le tirage a refusé\n{rendu.stderr}", file=sys.stderr)
            sys.exit(1)
        pdfs = sorted(n for n in os.listdir(dossier) if n.endswith(".pdf"))
        tirage = [n for n in pdfs if "print" in n] or pdfs
        if not tirage:
            print("carnet-encre : aucun PDF produit", file=sys.stderr)
            sys.exit(1)
        png = os.path.join(td, "planche.png")
        subprocess.check_call(
            ["sips", "-s", "format", "png", "-Z", str(int(media["w"] * PX_PAR_MM)),
             os.path.join(dossier, tirage[0]), "--out", png],
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )
        brut = Image.open(png)
        im = Image.new("RGB", brut.size, (255, 255, 255))
        im.paste(brut, mask=brut.split()[-1] if brut.mode == "RGBA" else None)
        px = im.width / media["w"]

        def pixel(xmm, ymm):
            """Le pixel au point (x, y) du repère moteur."""
            return im.getpixel((min(im.width - 1, int(xmm * px)), min(im.height - 1, int((media["h"] - ymm) * px))))

        def proche(a, b, tol=40):
            return all(abs(u - v) <= tol for u, v in zip(a, b))

        for i, (rgb, angle) in enumerate(zip(COULEURS, angles)):
            bord = bords[i]
            x, y, w, h = t["slots"][i]
            attendus = coins(x, y, w, h, angle)
            cx, cy = x + w / 2, y + h / 2
            # Les pixels de la photo : la couleur de la case, et elle seule, cherchés
            # dans la boîte de la case plus trois millimètres (le reste du papier
            # n'a rien à dire, et le balayer en Python coûterait des minutes).
            xs = [c[0] for c in attendus]
            ys = [c[1] for c in attendus]
            x0, x1 = int((min(xs) - 3) * px), int((max(xs) + 3) * px)
            y0, y1 = int((media["h"] - max(ys) - 3) * px), int((media["h"] - min(ys) + 3) * px)
            zone = im.crop((x0, y0, x1, y1))
            r0, g0, b0 = rgb
            masque = [
                (k % zone.width + x0, k // zone.width + y0)
                for k, (r, g, b) in enumerate(zone.getdata())
                if abs(r - r0) <= 40 and abs(g - g0) <= 40 and abs(b - b0) <= 40
            ]
            if not masque:
                print(f"carnet-encre : la case {i} n'a rien imprimé", file=sys.stderr)
                echecs += 1
                continue
            pires = 0.0
            for (ex, ey) in attendus:
                # Le coin imprimé : le pixel de la photo le plus loin dans la
                # direction du coin attendu, depuis le centre.
                dx, dy = ex - cx, ey - (cy)
                n = math.hypot(dx, dy)
                ux, uy = dx / n, -dy / n  # le raster descend
                xx, yy = max(masque, key=lambda p: p[0] * ux + p[1] * uy)
                mx, my = xx / px, media["h"] - yy / px
                pires = max(pires, math.hypot(mx - ex, my - ey))
            if pires > TOLERANCE_MM:
                print(f"carnet-encre : case {i}, un coin est à {pires:.2f} mm de son attendu", file=sys.stderr)
                echecs += 1
            else:
                print(f"  ok   case {i} à {angle:+.0f}° : quatre coins à {pires:.2f} mm de la géométrie")
            # Le bord : blanc à mi-bord du côté haut de la case (dans son repère),
            # fond de page deux millimètres au-delà.
            a = math.radians(angle)
            nx, ny = -math.sin(a), math.cos(a)  # la normale « haut » de la case tournée
            mi = (cx + nx * (h / 2 + bord / 2), cy + ny * (h / 2 + bord / 2))
            au_dela = (cx + nx * (h / 2 + bord + 2), cy + ny * (h / 2 + bord + 2))
            if not proche(pixel(*mi), (255, 255, 255), 8) or not proche(pixel(*au_dela), FOND, 8):
                print(
                    f"carnet-encre : case {i}, le bord blanc n'est pas où il faut "
                    f"({pixel(*mi)} à mi-bord, {pixel(*au_dela)} au-delà)",
                    file=sys.stderr,
                )
                echecs += 1
            else:
                print(f"  ok   case {i} : bord blanc de {bord:.0f} mm, fond de page au-delà")

    return echecs


echecs = 0
for TEMPLATE in TEMPLATES:
    print(f"{TEMPLATE} :")
    echecs += mesurer(TEMPLATE)

if echecs:
    sys.exit(1)
print(f"carnet-encre : {len(TEMPLATES)} dispositions, deux cases inclinées chacune, coins et bord mesurés au raster")
