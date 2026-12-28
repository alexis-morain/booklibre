# Les thèmes

Un thème est un réglage nommé : un fichier `<id>.toml` ici, compilé dans le
binaire (`src/theme.rs`, liste `FICHIERS`). L'identifiant est le nom du
fichier, en `[a-z0-9-]+`. Format, champs et règles de pose : la doc du module
`theme`. Un fichier mal formé fait échouer `cargo test -p booklibre-core theme`
avec le fichier, le champ et la raison ; rien n'est ignoré en silence.

Exemple :

```toml
nom.fr = "Carnet"
nom.en = "Notebook"
police.texte = "Georgia"
police.titres = "Georgia"
couverture.fond = "#f3ead8"
pages.fonds = ["#f3ead8", "#e8efe6"]
pages.regle = "alterne"        # uni | alterne | aucun
legendes = "lieu"              # date | lieu | date-lieu | rien
ornements = ["filet-flare"]    # identifiants du pack d'ornements
stickers = ["etoile"]          # identifiants, validés en forme seulement
carnet = "k3w5"                # k3w5 (doux) | k5w6 (marqué) : le Composer pose des photos penchées
```

`carnet` demande la famille de dispositions carnet (`gabarit::RETENUS_CARNET`) :
le Composer en prend une planche sur deux parmi celles de deux à quatre photos,
là où elle passe. Sans ce champ, il n'en choisit aucune ; l'utilisateur peut
toujours la prendre dans le sélecteur de dispositions.

`densite` se lit encore, mais aucun thème ne le pose : l'app ne compose qu'à un
rythme.

Les couleurs sont en `#rrggbb` minuscules. Seuls `nom.fr` et `nom.en` sont
obligatoires.
