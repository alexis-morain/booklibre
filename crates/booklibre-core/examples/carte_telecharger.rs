//! Outil de développement (K2), jamais livré : télécharge les fonds détaillés
//! que les cartes d'un album demandent, tant que l'app n'a pas son bouton (K3).
//!
//! `cargo run --release -p booklibre-core --example carte_telecharger -- <dossier de l'album>`

use booklibre_core::carte::{self, releve, FondDeCarte};
use std::path::PathBuf;
use std::time::Duration;

fn main() {
    let dir = PathBuf::from(std::env::args().nth(1).expect("le dossier de l'album"));
    let album = booklibre_core::portable::lire(&dir).expect("album.json");
    let transport = booklibre_core::voyage::lien::Reseau::default();
    for c in carte::dessins_de_l_album(&album, &dir) {
        if c.reglages.fond != FondDeCarte::Detaille {
            continue;
        }
        let b = releve::telecharger(
            &dir,
            &c.dessin,
            &transport,
            Duration::from_secs(1),
            &|_, _| true,
        );
        match b {
            Ok(b) => println!(
                "{} : {} tuiles, {} octets reçus, {} gardés",
                b.fichier, b.tuiles, b.octets_recus, b.octets_gardes
            ),
            Err(e) => eprintln!("{e}"),
        }
    }
}
