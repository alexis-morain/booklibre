#!/usr/bin/env python3
"""L'app répond-elle en serveur MCP ? (I-s1)

    serveur-mcp-sonde.py [--outils N] [--sortie-max MS] -- <commande> [args…]

    serveur-mcp-sonde.py --outils 52 -- target/release/booklibre-app --mcp

Lance la commande comme le ferait une IA (stdio, une ligne JSON-RPC par
message, tubes hérités), lui envoie `initialize`, `notifications/initialized`
et `tools/list`, vérifie le nom du serveur et les outils dont l'onglet IA
parle, puis **ferme stdin** et exige une sortie à 0 en moins de
`--sortie-max` millisecondes (1000 par défaut ; Claude Code tue au bout de
300 ms sous Windows, le temps mesuré s'affiche). `--outils N` exige en plus
exactement N outils.

C'est l'essai de l'exécutable de l'app tel qu'il part (sous-système windows
compris), que le gate et la release lancent. Les tests de
`crates/booklibre-mcp/tests/serveur.rs` parlent au binaire `booklibre-mcp`,
outil par outil ; celle-ci ne refait pas leur travail. Bibliothèque standard
seulement.
"""

import argparse
import json
import subprocess
import sys
import threading
import time

ESSENTIELS = ("list_albums", "view_spread", "apply_edits", "export_pdf")


def echouer(message: str) -> None:
    print(f"serveur-mcp-sonde : {message}", file=sys.stderr)
    sys.exit(1)


def main() -> None:
    p = argparse.ArgumentParser()
    p.add_argument("--outils", type=int)
    p.add_argument("--delai", type=float, default=30.0)
    p.add_argument("--sortie-max", type=int, default=1000)
    p.add_argument("commande", nargs=argparse.REMAINDER)
    args = p.parse_args()
    commande = args.commande[1:] if args.commande[:1] == ["--"] else args.commande
    if not commande:
        echouer("aucune commande (… -- <commande> [args])")

    proc = subprocess.Popen(
        commande,
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
        encoding="utf-8",
    )
    # Un serveur muet ne doit pas bloquer la release : tout passe sous délai.
    minuteur = threading.Timer(args.delai, proc.kill)
    minuteur.start()

    def envoyer(message: dict) -> None:
        proc.stdin.write(json.dumps(message) + "\n")
        proc.stdin.flush()

    def lire(ident: int) -> dict:
        for ligne in proc.stdout:
            ligne = ligne.strip()
            if not ligne:
                continue
            m = json.loads(ligne)
            if m.get("id") == ident:
                if "error" in m:
                    echouer(f"erreur à la requête {ident} : {m['error']}")
                if not isinstance(m.get("result"), dict):
                    echouer(f"réponse sans résultat à la requête {ident} : {ligne[:200]}")
                return m["result"]
        echouer(f"le serveur s'est tu avant de répondre à la requête {ident}"
                f" : {proc.stderr.read()[-2000:]}")
        return {}

    sortie_ms = None
    try:
        envoyer({
            "jsonrpc": "2.0", "id": 1, "method": "initialize",
            "params": {
                "protocolVersion": "2025-06-18",
                "capabilities": {},
                "clientInfo": {"name": "booklibre-sonde", "version": "1"},
            },
        })
        init = lire(1)
        nom = init.get("serverInfo", {}).get("name", "")
        if "booklibre" not in nom:
            echouer(f"serverInfo.name inattendu : {nom!r}")
        envoyer({"jsonrpc": "2.0", "method": "notifications/initialized"})
        envoyer({"jsonrpc": "2.0", "id": 2, "method": "tools/list", "params": {}})
        outils = [o["name"] for o in lire(2).get("tools", [])]
        # Le client s'en va : stdin se ferme, le serveur doit partir seul.
        debut = time.monotonic()
        proc.stdin.close()
        proc.wait(timeout=10)
        sortie_ms = (time.monotonic() - debut) * 1000
    except subprocess.TimeoutExpired:
        proc.kill()
        echouer("le serveur ne part pas dans les 10 s qui suivent la fermeture de stdin")
    finally:
        minuteur.cancel()
        if proc.poll() is None:
            proc.kill()

    if proc.returncode != 0:
        echouer(f"sortie {proc.returncode} à la fermeture de stdin : {proc.stderr.read()[-2000:]}")
    if sortie_ms > args.sortie_max:
        echouer(f"sortie en {sortie_ms:.0f} ms après la fermeture de stdin, {args.sortie_max} au plus")

    manquants = [o for o in ESSENTIELS if o not in outils]
    if manquants:
        echouer(f"outils absents : {', '.join(manquants)}")
    if args.outils is not None and len(outils) != args.outils:
        echouer(f"{len(outils)} outils, {args.outils} attendus")
    print(f"serveur-mcp-sonde : {nom} {init.get('serverInfo', {}).get('version', '?')},"
          f" {len(outils)} outils, sortie en {sortie_ms:.0f} ms après la fermeture de stdin")


if __name__ == "__main__":
    main()
