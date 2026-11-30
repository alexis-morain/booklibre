#!/usr/bin/env python3
"""Tire les six instances statiques des faces des thèmes de départ (T-s3).

Provenance. Chaque face est une instance d'une police variable du dépôt
github.com/google/fonts, licence OFL 1.1, aucun Reserved Font Name déclaré :
  CG.ttf   ofl/cormorantgaramond/CormorantGaramond[wght].ttf
  EBG.ttf  ofl/ebgaramond/EBGaramond[wght].ttf
  FR.ttf   ofl/fraunces/Fraunces[SOFT,WONK,opsz,wght].ttf
  NU.ttf   ofl/nunito/Nunito[wght].ttf
  CA.ttf   ofl/caveat/Caveat[wght].ttf
  WS.ttf   ofl/worksans/WorkSans[wght].ttf
Tirées le 29/11/2026 avec fontTools (varLib.instancer, updateFontNames=True) ;
le commit de google/fonts n'a pas été relevé ce jour-là : la date et les axes
ci-dessous sont la référence. Axes fixés : Cormorant wght 600, EB Garamond
wght 400, Fraunces wght 600 / opsz 72 / SOFT 50 / WONK 0, Nunito wght 400,
Caveat wght 700, Work Sans wght 400. Les `.ttf` sortent dans `static/`, d'où
ils vont dans `crates/booklibre-core/assets/polices-themes/` avec leur
`<famille>.OFL.txt` (copié de `ofl/<famille>/OFL.txt`). Le `Nunito-Bold` du
tirage n'est pas livré.

Usage : poser les six sources variables à côté du script sous les noms
ci-dessus, `mkdir static`, `python3 instancier-polices.py` (pip install
fonttools). Le script imprime, par face, `fsType`, le poids embarqué et les
caractères français manquants (aucun attendu).
"""
import sys
from fontTools.ttLib import TTFont
from fontTools.varLib import instancer
jobs = [("CG.ttf","CormorantGaramond-SemiBold",{"wght":600}),("EBG.ttf","EBGaramond-Regular",{"wght":400}),
        ("FR.ttf","Fraunces-SemiBold",{"wght":600,"opsz":72,"SOFT":50,"WONK":0}),("NU.ttf","Nunito-Regular",{"wght":400}),
        ("NU.ttf","Nunito-Bold",{"wght":700}),("CA.ttf","Caveat-Bold",{"wght":700}),("WS.ttf","WorkSans-Regular",{"wght":400})]
FR = "àâäæçéèêëîïôœùûüÿÀÂÆÇÉÈÊËÎÏÔŒÙÛÜŸ«»’“”–—…€"
for src, name, axes in jobs:
    f = TTFont(src); s = instancer.instantiateVariableFont(f, axes, updateFontNames=True)
    out = f"static/{name}.ttf"; s.save(out)
    g = TTFont(out); cmap = g.getBestCmap()
    manque = [c for c in FR if ord(c) not in cmap]
    # poids après le tri du moteur : tables gardées seulement
    keep = {"head","hhea","hmtx","maxp","cmap","name","OS/2","post","glyf","loca","cvt ","fpgm","prep"}
    w = sum(g.reader.tables[t].length for t in g.reader.tables if t in keep)
    print(f"{name:28s} fsType={g['OS/2'].fsType} glyf={'glyf' in g} fichier={len(open(out,'rb').read())//1024}Ko embarqué≈{w//1024}Ko manque={''.join(manque) or '-'} ps={g['name'].getDebugName(6)}")
