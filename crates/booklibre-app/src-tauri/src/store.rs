//! C-s1 : Commander dans l'édition Mac App Store (plan du 15/12, D8).
//!
//! La saveur `mas` compile Commander et la liste d'attente hors de France,
//! comme le DMG ; l'aperçu partageable reste dehors (A24, `apercu/tests.rs`),
//! le lecteur Polarsteps aussi. Ces tests lisent `lib.rs` : un `cfg` posé par
//! mégarde sur une commande de Commander la retirerait du Store sans qu'aucun
//! test fonctionnel ne le voie, puisque le gate ne compile pas la saveur.

/// Les commandes du parcours Commander, de la préparation au suivi.
const COMMANDER: &[&str] = &[
    "preparer_pour_commande",
    "montrer_dossier_prepare",
    "relais_livres",
    "relais_prix",
    "verifier_dos",
    "relais_attente",
    "relais_creer",
    "relais_envoyer",
    "ouvrir_paiement",
    "relais_abandonner",
    "relais_retirer",
    "relais_relire",
];

const HORS_STORE: &str = r#"#[cfg(not(feature = "mas"))]"#;

fn source() -> Vec<&'static str> {
    include_str!("lib.rs").lines().collect()
}

/// La ligne de définition de `nom` (`fn nom(` ou `async fn nom(`).
fn definition(lignes: &[&str], nom: &str) -> usize {
    lignes
        .iter()
        .position(|l| {
            let t = l.trim();
            t.starts_with(&format!("fn {nom}(")) || t.starts_with(&format!("async fn {nom}("))
        })
        .unwrap_or_else(|| panic!("{nom} introuvable dans lib.rs"))
}

/// Le corps de la fonction qui commence à `debut`, jusqu'à l'accolade de
/// fermeture en colonne zéro.
fn corps<'a>(lignes: &'a [&'a str], debut: usize) -> &'a [&'a str] {
    let fin = lignes[debut..]
        .iter()
        .position(|l| *l == "}")
        .map(|n| debut + n)
        .expect("fin de fonction");
    &lignes[debut..=fin]
}

#[test]
fn commander_n_est_pas_retire_de_l_edition_app_store() {
    let lignes = source();
    for nom in COMMANDER {
        let i = definition(&lignes, nom);
        let mut j = i;
        while j > 0 && lignes[j - 1].trim().starts_with("#[") {
            j -= 1;
            assert_ne!(
                lignes[j].trim(),
                HORS_STORE,
                "{nom} est hors de l'édition App Store"
            );
        }
        assert!(
            !corps(&lignes, i)
                .iter()
                .any(|l| l.contains(r#"feature = "mas""#)),
            "{nom} se comporte autrement dans l'édition App Store"
        );
    }
}

#[test]
fn le_handler_de_l_edition_app_store_porte_commander() {
    let lignes = source();
    let debut = lignes
        .iter()
        .position(|l| l.contains("generate_handler!["))
        .expect("generate_handler!");
    for nom in COMMANDER {
        let entree = lignes[debut..]
            .iter()
            .position(|l| l.trim() == format!("{nom},"))
            .map(|n| debut + n)
            .unwrap_or_else(|| panic!("{nom} absent de generate_handler!"));
        assert_ne!(
            lignes[entree - 1].trim(),
            HORS_STORE,
            "{nom} dans generate_handler!"
        );
    }
}

/// Les tarifs restent hors du Store (C59) : la question « Comment
/// l'imprimer ? » et l'appel au Worker n'y existent pas, et `mas.sh` refuse
/// un binaire qui porte son adresse.
#[test]
fn les_tarifs_restent_hors_de_l_edition_app_store() {
    let lignes = source();
    for nom in ["tarifs_offerts", "tarifs_lire"] {
        let i = definition(&lignes, nom);
        assert!(
            corps(&lignes, i)
                .iter()
                .any(|l| l.trim() == r#"#[cfg(feature = "mas")]"#),
            "{nom} doit rester muet dans l'édition App Store"
        );
    }
}

/// Le manifeste de confidentialité du Store dit ce que Commander collecte, et
/// ce que dira l'étiquette d'App Store Connect : six types, liés à
/// l'identité, aucun pistage, et pas le paiement (saisi chez Peecho).
#[test]
fn le_manifeste_de_confidentialite_declare_commander() {
    // git rend le fichier en CRLF sur Windows : on compare des contenus.
    let m = include_str!("../PrivacyInfo.xcprivacy").replace("\r\n", "\n");
    for t in [
        "Name",
        "EmailAddress",
        "PhoneNumber",
        "PhysicalAddress",
        "PhotosorVideos",
        "PurchaseHistory",
    ] {
        let cle = format!("<string>NSPrivacyCollectedDataType{t}</string>");
        assert_eq!(m.matches(&cle).count(), 1, "{t}");
    }
    assert_eq!(
        m.matches("<key>NSPrivacyCollectedDataTypeLinked</key>\n      <true/>")
            .count(),
        6
    );
    assert_eq!(
        m.matches("<key>NSPrivacyCollectedDataTypeTracking</key>\n      <false/>")
            .count(),
        6
    );
    assert!(m.contains("<key>NSPrivacyTracking</key>\n  <false/>"));
    assert!(!m.contains("NSPrivacyCollectedDataTypePaymentInfo"));
}
