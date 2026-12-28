# Étiquettes de confidentialité, iPhone et Mac (proposition)

**Une seule étiquette vaut pour toute la fiche**, iPhone et Mac ensemble : elle décrit la réunion des
deux. Chemins depuis `crates/`. Core = `booklibre-core/src`, app = `booklibre-app`.

## Sans synchro (la construction publique d'aujourd'hui)

Réponse d'entrée : **oui, des données sont collectées**. Suivi : **non** partout. Lié à l'identité : **oui**.
Ce sont les sept types déjà déclarés pour le Mac : **rien à changer** pour ajouter l'iPhone.

| Type | iPhone | Mac | Usage | Preuve |
|---|---|---|---|---|
| Photos ou vidéos | oui | oui | Fonctionnalité | le PDF de l'album est déposé : Core `relais.rs`, `televerser` |
| Historique d'achat | oui | oui | Fonctionnalité | format, reliure, pages, pays : `relais.rs`, `Demande` ; état relu par `etat` |
| Autre contenu de l'utilisateur | oui | oui | Fonctionnalité | titre du dos : `relais.rs`, `page` (corps `dos`) |
| Adresse e-mail | sur la page de Peecho | aussi la liste d'attente | Fonctionnalité ; Publicité ou marketing du développeur | `relais.rs`, `liste_attente`. Aucun écran iPhone n'y mène : `CommanderIphone.tsx` ne l'appelle pas |
| Nom, adresse, téléphone | sur la page de Peecho | idem | Fonctionnalité | jamais saisis dans l'app ni dans `Demande`. Gardés par prudence, comme sur le Mac |

Pas cochés, et pourquoi :

- **Informations de paiement** : saisies chez Peecho, sans accès pour l'app (`plugins/photos-ios/ios/Sources/Paiement.swift`, `SFSafariViewController`).
- **Localisation** : le pays se choisit dans une liste ; la position des photos sert aux noms de villes, sur l'appareil. Le pays seul n'est pas une position.
- **Identifiants, données d'utilisation, diagnostics** : aucun envoi. « Signaler » ouvre une page GitHub que la personne relit et publie elle-même.
- **Aperçu partageable, Polarsteps** : absents de la saveur `mas` ; `scripts/ios-store.sh` et `scripts/mas.sh` refusent un binaire qui porte leurs adresses.

`PrivacyInfo.xcprivacy` porte les mêmes sept types ; `src-tauri/src/store.rs` le teste.

## Quand la synchro ouvrira (`--avec-synchro`)

La synchro n'est dans une version publiée que si `BOOKLIBRE_SYNC_REEL` est compilée (Core `sync/mod.rs`,
`SYNC_URL`). À reprendre alors sur l'étiquette **et** le manifeste, avant la première build qui la porte :

| Type | À faire | Preuve |
|---|---|---|
| Adresse e-mail | déjà cochée ; collectée dans l'app elle-même | Core `sync/client.rs`, `demander_code`, `connecter` |
| Photos ou vidéos | déjà cochée ; les fichiers des photos montrées partent, plus seulement un PDF | `sync/moteur.rs`, `sync/client.rs` (`/v1/photos/begin`) |
| Autre contenu de l'utilisateur | déjà coché ; légendes et mise en page | `sync/enveloppe.rs` |
| **Position précise** | **à ajouter**, sauf si l'EXIF est retiré avant l'envoi | les photos partent avec leur empreinte d'origine, donc avec le GPS qu'elles portent |
| **Identifiant d'utilisateur** | **à trancher** : un compte existe | `sync/client.rs`, `connecter` |
| **Autres données** | **à trancher** : nom et plateforme de l'appareil | `sync/client.rs`, `device_name`, `platform` |

Suppression du compte : elle est dans l'app (`SynchroView.tsx`, `synchro.supprimer`, puis
`DELETE /v1/account`), comme l'exige la règle 5.1.1(v).

## Politique de confidentialité

La page `booklibre.app/privacy` parle de « votre ordinateur », de « votre navigateur » et de la version
« du Mac App Store ». Elle doit nommer l'iPhone avant l'envoi : photos choisies dans le sélecteur du
système, copies gardées dans l'app, page de Peecho ouverte dans l'app, mêmes appels au relais.
