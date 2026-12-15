//! Le serveur MCP, servi par l'app elle-même (I-s1).
//!
//! Lancée avec `--mcp`, l'app ne démarre rien de Tauri — ni fenêtre, ni
//! updater, ni marqueur `.booklibre-ouvert` — et sert `booklibre_mcp` sur
//! stdin et stdout jusqu'à la fermeture de stdin (`main.rs`). Aucun second
//! binaire dans le bundle : le serveur partage le code et les données que
//! l'app embarque déjà (un sidecar ajoutait 16 Mo au DMG, mesure d'I-s0).
//!
//! L'app ne se lance jamais elle-même en serveur : c'est l'IA de la personne
//! qui le fait, avec la commande que l'onglet IA lui donne à copier.

use serde::Serialize;
use std::path::Path;

/// L'argument qui fait de l'app un serveur MCP.
pub const DRAPEAU: &str = "--mcp";

/// Ce qu'une IA doit lancer : `commande` avec `args`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandeServeur {
    pub commande: String,
    pub args: Vec<String>,
}

/// Les arguments du serveur si `--mcp` est le **premier** argument (sans
/// lui), sinon rien. `args` ne porte pas le nom du programme. Le premier
/// seulement : un lancement de l'app qui porterait ce mot ailleurs (un
/// fichier, un enrobage) doit rester l'app, avec sa fenêtre.
pub fn arguments_mcp(args: impl IntoIterator<Item = String>) -> Option<Vec<String>> {
    let mut args = args.into_iter();
    match args.next() {
        Some(premier) if premier == DRAPEAU => Some(args.collect()),
        _ => None,
    }
}

/// Une app lancée depuis un dossier en quarantaine (un DMG monté, un
/// Téléchargements) tourne depuis une copie temporaire que macOS efface : son
/// chemin ne survivrait pas au prochain démarrage, et une IA configurée avec
/// lui ne trouverait plus rien.
fn translocation(chemin: &Path) -> bool {
    chemin
        .components()
        .any(|c| c.as_os_str() == "AppTranslocation")
}

/// La commande qui lance en serveur l'exécutable `exe`.
fn commande_pour(exe: &Path) -> Option<CommandeServeur> {
    if !exe.is_absolute() || translocation(exe) {
        return None;
    }
    Some(CommandeServeur {
        commande: exe.to_string_lossy().into_owned(),
        args: vec![DRAPEAU.to_string()],
    })
}

/// La commande qui lance l'app installée en serveur MCP, ou rien : app
/// lancée depuis une copie temporaire de macOS. L'édition App Store l'offre
/// aussi (I-s4) : lancé par l'IA, le même exécutable signé tourne sous le même
/// bac à sable, dans le même conteneur que la fenêtre (voir [`bac`]).
#[tauri::command]
pub fn mcp_chemin_serveur() -> Option<CommandeServeur> {
    commande_pour(&std::env::current_exe().ok()?)
}

/// Ce que le serveur doit savoir du bac à sable : rien hors de l'édition App
/// Store ; dedans, les marque-pages de l'app (`signet`).
pub fn bac() -> Option<std::sync::Arc<dyn booklibre_mcp::BacASable>> {
    #[cfg(all(target_os = "macos", feature = "mas"))]
    {
        Some(std::sync::Arc::new(sous_bac::Marques::default()))
    }
    #[cfg(not(all(target_os = "macos", feature = "mas")))]
    {
        None
    }
}

/// Le bac à sable du Store, vu du serveur : il relit les marque-pages que la
/// fenêtre a posés (`root.bookmark`, portée app). Même exécutable, même
/// identité, donc ils se résolvent ; rien d'autre ne s'ouvre. Les accès
/// restent ouverts jusqu'à la fin du processus, que l'IA arrête en fermant
/// stdin.
#[cfg(all(target_os = "macos", feature = "mas"))]
mod sous_bac {
    use crate::signet;
    use std::path::Path;
    use std::sync::Mutex;

    #[derive(Default)]
    pub struct Marques {
        ouverts: Mutex<Vec<signet::Acces>>,
    }

    impl booklibre_mcp::BacASable for Marques {
        fn ouvrir_photos(&self, album: &Path) -> bool {
            match signet::ouvrir(album) {
                Some(a) => {
                    if let Ok(mut o) = self.ouverts.lock() {
                        o.push(a);
                    }
                    true
                }
                None => false,
            }
        }

        fn marquer(&self, album: &Path, photos: &Path) -> Result<(), String> {
            signet::poser(album, photos)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    fn v(args: &[&str]) -> Vec<String> {
        args.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn sans_drapeau_l_app_demarre_comme_avant() {
        assert_eq!(arguments_mcp(v(&[])), None);
        assert_eq!(arguments_mcp(v(&["--racine", "/a"])), None);
        assert_eq!(arguments_mcp(v(&["--mcpx"])), None);
    }

    #[test]
    fn le_drapeau_est_retire_et_le_reste_passe_au_serveur() {
        assert_eq!(arguments_mcp(v(&["--mcp"])), Some(vec![]));
        assert_eq!(
            arguments_mcp(v(&["--mcp", "--racine", "/a"])),
            Some(v(&["--racine", "/a"]))
        );
    }

    #[test]
    fn le_drapeau_ailleurs_qu_en_tete_laisse_l_app_demarrer() {
        assert_eq!(arguments_mcp(v(&["--racine", "/a", "--mcp"])), None);
        assert_eq!(arguments_mcp(v(&["/Users/x/--mcp"])), None);
    }

    #[test]
    fn la_commande_est_l_executable_avec_mcp() {
        let exe = std::env::temp_dir().join("Booklibre.app/Contents/MacOS/booklibre-app");
        assert_eq!(
            commande_pour(&exe),
            Some(CommandeServeur {
                commande: exe.to_string_lossy().into_owned(),
                args: v(&["--mcp"]),
            })
        );
    }

    #[test]
    fn le_contrat_json_est_commande_et_args() {
        let c = CommandeServeur {
            commande: "/x/booklibre-app".into(),
            args: v(&["--mcp"]),
        };
        assert_eq!(
            serde_json::to_value(&c).unwrap(),
            serde_json::json!({"commande": "/x/booklibre-app", "args": ["--mcp"]})
        );
    }

    #[test]
    fn une_app_transloquee_ou_un_chemin_relatif_ne_donnent_rien() {
        let t = std::env::temp_dir()
            .join("AppTranslocation/ABCD/d/Booklibre.app/Contents/MacOS/booklibre-app");
        assert_eq!(commande_pour(&t), None);
        assert_eq!(commande_pour(Path::new("booklibre-app")), None);
    }

    #[cfg(not(feature = "mas"))]
    #[test]
    fn hors_store_la_commande_est_l_executable_courant() {
        let c = mcp_chemin_serveur().expect("une commande");
        assert_eq!(PathBuf::from(&c.commande), std::env::current_exe().unwrap());
        assert_eq!(c.args, v(&["--mcp"]));
    }

    #[cfg(feature = "mas")]
    #[test]
    fn la_variante_app_store_l_offre_aussi() {
        let c = mcp_chemin_serveur().expect("une commande");
        assert_eq!(PathBuf::from(&c.commande), std::env::current_exe().unwrap());
        assert_eq!(c.args, v(&["--mcp"]));
    }

    #[test]
    fn le_bac_a_sable_n_existe_que_dans_l_edition_app_store() {
        assert_eq!(
            bac().is_some(),
            cfg!(all(target_os = "macos", feature = "mas"))
        );
    }

    /// Le serveur sous bac à sable n'a pas un droit de plus que la fenêtre :
    /// c'est le même exécutable, signé une fois, avec ces droits-là. Aucun app
    /// group : le socket du pont vit dans le dossier temporaire du conteneur,
    /// commun aux deux instances (`booklibre_core::lieu_du_pont`).
    #[test]
    fn aucun_app_group_dans_les_droits_du_store() {
        let texte = fs::read_to_string(src_tauri().join("entitlements.mas.plist")).unwrap();
        assert!(!texte.contains("application-groups"));
        assert!(!texte.contains("inherit"));
    }

    fn src_tauri() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
    }

    #[test]
    fn aucun_binaire_a_cote_dans_le_bundle() {
        // Le serveur est l'app : aucune configuration n'embarque de sidecar.
        for nom in [
            "tauri.conf.json",
            "tauri.release.conf.json",
            "tauri.appstore.conf.json",
        ] {
            let texte = fs::read_to_string(src_tauri().join(nom)).unwrap();
            let conf: serde_json::Value = serde_json::from_str(&texte).unwrap();
            assert!(
                conf["bundle"].get("externalBin").is_none(),
                "{nom} ne doit pas porter externalBin"
            );
        }
    }

    #[test]
    fn le_gate_et_la_release_essaient_l_app_en_serveur() {
        let racine = src_tauri().join("../../..");
        for fichier in [".github/workflows/release.yml", "scripts/check.sh"] {
            let texte = fs::read_to_string(racine.join(fichier)).unwrap();
            assert!(
                texte.contains("serveur-mcp-sonde.py") && texte.contains("--mcp"),
                "{fichier} : l'essai de l'app en --mcp"
            );
        }
    }
}
