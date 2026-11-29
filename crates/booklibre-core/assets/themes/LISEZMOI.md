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
densite = "aeree"              # aeree | equilibree | dense
ornements = ["filet-flare"]    # identifiants du pack d'ornements
stickers = ["etoile"]          # identifiants, validés en forme seulement
```

Les couleurs sont en `#rrggbb` minuscules. Seuls `nom.fr` et `nom.en` sont
obligatoires.
