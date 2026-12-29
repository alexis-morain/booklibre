//! Outil de développement (K3), jamais livré : la Corse et Kyoto dans chaque
//! style, un PDF par carte, pour les yeux. Télécharge les deux relevés s'ils
//! manquent au dossier.
//!
//! `cargo run -p booklibre-core --example carte_rendre -- <dossier>`

use booklibre_core::carte::{self, releve, Cadrage, FondDeCarte, LieuAjoute, ReglagesCarte};
use booklibre_core::model::{Album, Contenu, Objet, Size, SourceCarte, Spread};
use std::path::PathBuf;
use std::time::Duration;

/// Un nom, une latitude, une longitude.
type Lieu = (&'static str, f64, f64);

fn main() {
    let dir = PathBuf::from(std::env::args().nth(1).expect("un dossier"));
    let corse: &[Lieu] = &[
        ("Bastia", 42.697, 9.451),
        ("Calvi", 42.567, 8.757),
        ("Corte", 42.306, 9.149),
        ("Porto", 42.266, 8.695),
        ("Ajaccio", 41.919, 8.738),
        ("Porto-Vecchio", 41.591, 9.279),
        ("Bonifacio", 41.387, 9.159),
    ];
    let kyoto: &[Lieu] = &[
        ("Kinkaku-ji", 35.0394, 135.7292),
        ("Gion", 35.0037, 135.7751),
        ("Fushimi Inari", 34.9671, 135.7727),
        ("Arashiyama", 35.0094, 135.6668),
    ];
    let cas = [
        ("corse", "Corse", corse, (42.16, 9.08, 112.0)),
        ("kyoto", "Kyoto", kyoto, (35.005, 135.735, 9.0)),
    ];
    for (nom, titre, lieux, (lat, lon, demi_km)) in cas {
        for palette in carte::Palette::TOUTES {
            let reglages = ReglagesCarte {
                palette,
                fond: FondDeCarte::Detaille,
                cadrage: Some(Cadrage { lat, lon, demi_km }),
                titre: Some(titre.into()),
                echelle: true,
                cadre: true,
                ajoutes: (1..)
                    .zip(lieux)
                    .map(|(i, l)| LieuAjoute {
                        id: format!("ajout:{i}"),
                        nom: l.0.into(),
                        lat: l.1,
                        lon: l.2,
                    })
                    .collect(),
                ..Default::default()
            };
            let mut album = Album::new(nom, &dir, Size { w: 210.0, h: 297.0 });
            let source = SourceCarte::Photos;
            let dessiner = |a: &Album, w: f64| {
                carte::Sources::de(a, &dir)
                    .dessin(&source, &reglages, w)
                    .expect("un dessin")
            };
            let w = 180f64.min(265.0 * dessiner(&album, 180.0).rapport());
            let d = dessiner(&album, w);
            let objet = Objet {
                couleur: None,
                police: None,
                x: 15.0,
                y: 15.0,
                w,
                h: w / d.rapport(),
                angle: 0.0,
                contenu: Contenu::Carte {
                    source: source.clone(),
                    reglages: reglages.clone(),
                },
            };
            if d.fond_refus == Some(carte::Refus::Absent) {
                let t = booklibre_core::voyage::lien::Reseau::default();
                let b = releve::telecharger(&dir, &d, &t, Duration::from_secs(1), &|_, _| true);
                println!("{nom} : {b:?}");
            }
            album.spreads.push(Spread {
                template: "vide".into(),
                slots: vec![],
                caption: None,
                text: None,
                edited: false,
                locked: false,
                fond_gauche: None,
                fond_droite: None,
                objets: vec![objet],
            });
            let mut w =
                booklibre_core::pdf::PdfWriter::with_stamp(&album, &dir, chrono::Local::now());
            w.add_spread(&album.spreads[0], &[]).unwrap();
            let p = serde_json::to_string(&palette).unwrap();
            w.save(&dir.join(format!("{nom}-{}.pdf", p.trim_matches('"'))))
                .unwrap();
        }
    }
}
