//! A22 : ce qui part dans un aperçu est un JPEG que le Worker acceptera, et
//! que rien de caché n'accompagne.
//!
//! Le navigateur écrit ce qu'il veut dans un JPEG : un JFIF en `APP0`, parfois
//! un profil ou des métadonnées. [`nettoyer`] retire **tout** segment `APPn` et
//! `COM` de sa sortie, puis lui applique la validation que le Worker applique
//! au PUT (A7, `booklibre-relais/src/apercu/jpeg.ts`) : une marche stricte des
//! segments, sans décoder un pixel. Un refus arrête l'envoi, avec sa raison.
//!
//! **Une seule marche, deux usages.** [`valider`] refuse un `APPn` ou un `COM` ;
//! [`nettoyer`] les saute. Les deux partagent la marche, donc ne peuvent pas
//! s'accorder sur un fichier que le Worker refuserait. Le corpus adverse du
//! Worker (`fixtures/`, `ORIGINE.md`) est rejoué ici, raison par raison.

/// Les limites du Worker (`jpeg.ts`).
pub const COTE_MIN: u32 = 16;
pub const COTE_MAX: u32 = 2400;
pub const PIXELS_MAX: u32 = 6_000_000;
pub const RAPPORT_MAX: u32 = 4;
pub const SOCIAL_L: u32 = 1200;
pub const SOCIAL_H: u32 = 630;
/// Un progressif redéfinit des tables à chaque scan : on borne, on n'interdit pas.
pub const DQT_MAX: u32 = 16;
pub const DHT_MAX: u32 = 64;
pub const SCANS_MAX: u32 = 64;
/// Le poids d'une image que le Worker accepte.
pub const IMAGE_MAX: usize = 800_000;

/// Pourquoi un JPEG est refusé : les mêmes mots que le Worker, qui les rend
/// dans `{"erreur":"jpeg_invalide","raison":…}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Raison {
    PasJpeg,
    SoiMultiple,
    AppSegment,
    Commentaire,
    SofInterdit,
    Arithmetique,
    Dnl,
    RstHorsScan,
    MarqueurInconnu,
    Structure,
    SegmentTronque,
    SofPrecision,
    SofComposantes,
    SofMultiple,
    SansSof,
    SansSos,
    DimensionNulle,
    DimensionsHorsLimites,
    PixelsTropNombreux,
    RapportHorsLimites,
    DqtInvalide,
    DhtInvalide,
    TropDeTables,
    ScanVide,
    SocialTaille,
    EoiAbsent,
    OctetsApresEoi,
}

impl Raison {
    pub fn as_str(self) -> &'static str {
        match self {
            Raison::PasJpeg => "pas_jpeg",
            Raison::SoiMultiple => "soi_multiple",
            Raison::AppSegment => "app_segment",
            Raison::Commentaire => "commentaire",
            Raison::SofInterdit => "sof_interdit",
            Raison::Arithmetique => "arithmetique",
            Raison::Dnl => "dnl",
            Raison::RstHorsScan => "rst_hors_scan",
            Raison::MarqueurInconnu => "marqueur_inconnu",
            Raison::Structure => "structure",
            Raison::SegmentTronque => "segment_tronque",
            Raison::SofPrecision => "sof_precision",
            Raison::SofComposantes => "sof_composantes",
            Raison::SofMultiple => "sof_multiple",
            Raison::SansSof => "sans_sof",
            Raison::SansSos => "sans_sos",
            Raison::DimensionNulle => "dimension_nulle",
            Raison::DimensionsHorsLimites => "dimensions_hors_limites",
            Raison::PixelsTropNombreux => "pixels_trop_nombreux",
            Raison::RapportHorsLimites => "rapport_hors_limites",
            Raison::DqtInvalide => "dqt_invalide",
            Raison::DhtInvalide => "dht_invalide",
            Raison::TropDeTables => "trop_de_tables",
            Raison::ScanVide => "scan_vide",
            Raison::SocialTaille => "social_taille",
            Raison::EoiAbsent => "eoi_absent",
            Raison::OctetsApresEoi => "octets_apres_eoi",
        }
    }
}

impl std::fmt::Display for Raison {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Ce que la marche rend : les dimensions, et la sortie nettoyée si on l'a
/// demandée.
struct Marche {
    largeur: u32,
    hauteur: u32,
    sortie: Option<Vec<u8>>,
}

fn marcher(b: &[u8], social: bool, nettoyer: bool) -> Result<Marche, Raison> {
    let n = b.len();
    if n < 4 || b[0] != 0xff || b[1] != 0xd8 {
        return Err(Raison::PasJpeg);
    }
    let mut sortie: Option<Vec<u8>> = nettoyer.then(|| Vec::with_capacity(n));
    // Ce qui a déjà été recopié : tout ce qui précède `copie`.
    let mut copie = 0usize;
    let mut pos = 2usize;
    let mut dims: Option<(u32, u32, u8)> = None;
    let mut scans = 0u32;
    let mut dqt = 0u32;
    let mut dht = 0u32;
    loop {
        if pos + 2 > n {
            return Err(Raison::EoiAbsent);
        }
        if b[pos] != 0xff {
            return Err(Raison::Structure);
        }
        let m = b[pos + 1];
        if m == 0xd9 {
            if pos + 2 != n {
                return Err(Raison::OctetsApresEoi);
            }
            let Some((l, h, _)) = dims else {
                return Err(Raison::SansSof);
            };
            if scans == 0 {
                return Err(Raison::SansSos);
            }
            if let Some(s) = sortie.as_mut() {
                s.extend_from_slice(&b[copie..n]);
            }
            return Ok(Marche {
                largeur: l,
                hauteur: h,
                sortie,
            });
        }
        if m == 0xd8 {
            return Err(Raison::SoiMultiple);
        }
        if m == 0xff {
            return Err(Raison::Structure);
        }
        let app = (0xe0..=0xef).contains(&m);
        let com = m == 0xfe;
        if (app || com) && !nettoyer {
            return Err(if app {
                Raison::AppSegment
            } else {
                Raison::Commentaire
            });
        }
        if m == 0xcc {
            return Err(Raison::Arithmetique);
        }
        if m == 0xdc {
            return Err(Raison::Dnl);
        }
        if (0xd0..=0xd7).contains(&m) {
            return Err(Raison::RstHorsScan);
        }
        let sof = matches!(m, 0xc0..=0xc2);
        let permis = sof || matches!(m, 0xc4 | 0xdb | 0xdd | 0xda) || app || com;
        if !permis {
            // SOF3, 5 à 7, 9 à B, D à F ; C8 et tout le reste est réservé.
            let autre_sof = (0xc3..=0xcf).contains(&m) && m != 0xc4 && m != 0xc8;
            return Err(if autre_sof {
                Raison::SofInterdit
            } else {
                Raison::MarqueurInconnu
            });
        }
        if pos + 4 > n {
            return Err(Raison::SegmentTronque);
        }
        let len = (usize::from(b[pos + 2]) << 8) | usize::from(b[pos + 3]);
        if len < 2 || pos + 2 + len > n {
            return Err(Raison::SegmentTronque);
        }
        if app || com {
            // Nettoyage : le segment ne passe pas dans la sortie.
            if let Some(s) = sortie.as_mut() {
                s.extend_from_slice(&b[copie..pos]);
            }
            pos += 2 + len;
            copie = pos;
            continue;
        }
        let c = pos + 4; // début de la charge
        if sof {
            if dims.is_some() {
                return Err(Raison::SofMultiple);
            }
            if len < 8 {
                return Err(Raison::SegmentTronque);
            }
            if b[c] != 8 {
                return Err(Raison::SofPrecision);
            }
            let nf = b[c + 5];
            if nf != 1 && nf != 3 {
                return Err(Raison::SofComposantes);
            }
            if len != 8 + 3 * usize::from(nf) {
                return Err(Raison::Structure);
            }
            // L'échantillonnage de chaque composante (1 à 4) et sa table (≤ 3).
            for k in 0..usize::from(nf) {
                let hv = b[c + 7 + 3 * k];
                let tq = b[c + 8 + 3 * k];
                if !(1..=4).contains(&(hv >> 4)) || !(1..=4).contains(&(hv & 15)) || tq > 3 {
                    return Err(Raison::Structure);
                }
            }
            let h = (u32::from(b[c + 1]) << 8) | u32::from(b[c + 2]);
            let l = (u32::from(b[c + 3]) << 8) | u32::from(b[c + 4]);
            if l == 0 || h == 0 {
                return Err(Raison::DimensionNulle);
            }
            if l < COTE_MIN || h < COTE_MIN || l > COTE_MAX || h > COTE_MAX {
                return Err(Raison::DimensionsHorsLimites);
            }
            if l * h > PIXELS_MAX {
                return Err(Raison::PixelsTropNombreux);
            }
            if l.max(h) > RAPPORT_MAX * l.min(h) {
                return Err(Raison::RapportHorsLimites);
            }
            if social && (l != SOCIAL_L || h != SOCIAL_H) {
                return Err(Raison::SocialTaille);
            }
            dims = Some((l, h, nf));
        } else if m == 0xdd {
            if len != 4 {
                return Err(Raison::Structure);
            }
        } else if m == 0xdb {
            // 8 bits seulement : un octet Pq/Tq (0 à 3) puis 64 valeurs, par
            // table, sans reste.
            dqt += 1;
            if dqt > DQT_MAX {
                return Err(Raison::TropDeTables);
            }
            if (len - 2) % 65 != 0 || len == 2 {
                return Err(Raison::DqtInvalide);
            }
            let mut t = c;
            while t < c + len - 2 {
                if b[t] > 3 {
                    return Err(Raison::DqtInvalide);
                }
                t += 65;
            }
        } else if m == 0xc4 {
            dht += 1;
            if dht > DHT_MAX {
                return Err(Raison::TropDeTables);
            }
            let fin = c + len - 2;
            let mut t = c;
            if t == fin {
                return Err(Raison::DhtInvalide);
            }
            while t < fin {
                if t + 17 > fin || b[t] > 0x13 || (b[t] & 0x0f) > 3 {
                    return Err(Raison::DhtInvalide);
                }
                let somme: usize = b[t + 1..t + 17].iter().map(|v| usize::from(*v)).sum();
                if !(1..=256).contains(&somme) {
                    return Err(Raison::DhtInvalide);
                }
                t += 17 + somme;
            }
            if t != fin {
                return Err(Raison::DhtInvalide);
            }
        } else if m == 0xda {
            let Some((_, _, nf)) = dims else {
                return Err(Raison::SansSof);
            };
            // Un SOS de longueur 2 au bout du fichier n'a pas d'octet `Ns` :
            // 0 refuse en `structure`, comme le `undefined` du Worker.
            let ns = b.get(c).copied().unwrap_or(0);
            if ns < 1 || ns > nf || len != 6 + 2 * usize::from(ns) {
                return Err(Raison::Structure);
            }
            scans += 1;
            if scans > SCANS_MAX {
                return Err(Raison::TropDeTables);
            }
            // Les données du scan : jusqu'au premier marqueur qui n'est ni
            // FF00 ni RSTn.
            let mut i = pos + 2 + len;
            loop {
                if i + 1 >= n {
                    return Err(Raison::EoiAbsent);
                }
                if b[i] != 0xff {
                    i += 1;
                    continue;
                }
                let s = b[i + 1];
                if s == 0x00 || (0xd0..=0xd7).contains(&s) {
                    i += 2;
                    continue;
                }
                if s == 0xff {
                    return Err(Raison::Structure);
                }
                break;
            }
            if i == pos + 2 + len {
                return Err(Raison::ScanVide);
            }
            pos = i;
            continue;
        }
        pos += 2 + len;
    }
}

/// Le verdict du Worker sur `b` : `(largeur, hauteur)`, ou la raison du refus.
/// `social` : l'image sociale, qui fait exactement 1 200 × 630.
pub fn valider(b: &[u8], social: bool) -> Result<(u32, u32), Raison> {
    marcher(b, social, false).map(|m| (m.largeur, m.hauteur))
}

/// Un JPEG sorti du navigateur, sans un segment `APPn` ni `COM`, et validé
/// comme le Worker le fera. Un fichier que le Worker refuserait pour une autre
/// raison est refusé ici avec la même.
pub fn nettoyer(b: &[u8], social: bool) -> Result<Vec<u8>, Raison> {
    let m = marcher(b, social, true)?;
    let sortie = m.sortie.expect("la marche de nettoyage rend sa sortie");
    // La sortie est elle-même passée au crible : ce qui part est ce que le
    // Worker lira, octet pour octet.
    valider(&sortie, social)?;
    Ok(sortie)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;

    #[derive(Deserialize)]
    struct Cas {
        fichier: String,
        attendu: String,
        #[serde(default)]
        social: bool,
        largeur: Option<u32>,
        hauteur: Option<u32>,
    }

    fn corpus() -> Vec<(Cas, Vec<u8>)> {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/apercu/fixtures");
        let cas: Vec<Cas> =
            serde_json::from_str(&std::fs::read_to_string(dir.join("cas.json")).unwrap()).unwrap();
        cas.into_iter()
            .map(|c| {
                let o = std::fs::read(dir.join(&c.fichier)).unwrap();
                (c, o)
            })
            .collect()
    }

    /// A22 : le corpus adverse du Worker, rejoué contre le validateur Rust.
    /// Chaque cas rend la raison que le Worker rend, et les valides leurs
    /// dimensions.
    #[test]
    fn le_corpus_du_worker() {
        let tout = corpus();
        assert!(tout.len() >= 20, "le corpus est là : {}", tout.len());
        for (c, o) in &tout {
            let v = valider(o, c.social);
            if c.attendu == "ok" {
                assert_eq!(
                    v,
                    Ok((c.largeur.unwrap(), c.hauteur.unwrap())),
                    "{}",
                    c.fichier
                );
            } else {
                assert_eq!(
                    v.map_err(|r| r.as_str()),
                    Err(c.attendu.as_str()),
                    "{}",
                    c.fichier
                );
            }
        }
    }

    /// Un SOS de longueur 2 posé au bout du fichier : la charge est vide et
    /// le nombre de composantes n'existe pas. Le Worker lit `undefined` et
    /// rend `structure` ; ici, pas de panique, la même raison.
    #[test]
    fn un_sos_vide_au_bout_du_fichier_rend_structure() {
        let (_, o) = corpus()
            .into_iter()
            .find(|(c, _)| c.fichier == "valide-baseline.jpg")
            .unwrap();
        let sos = o.windows(2).position(|w| w == [0xff, 0xda]).unwrap();
        let mut b = o[..sos].to_vec();
        b.extend_from_slice(&[0xff, 0xda, 0x00, 0x02]);
        assert_eq!(valider(&b, false), Err(Raison::Structure));
        assert_eq!(nettoyer(&b, false), Err(Raison::Structure));
    }

    /// Le nettoyage ôte tout `APPn` et `COM` : ce que le navigateur écrirait
    /// de trop devient un JPEG que le Worker accepte. Tout autre refus du
    /// corpus reste le même, avec la même raison.
    #[test]
    fn nettoyer_retire_les_segments_et_garde_les_autres_refus() {
        for (c, o) in &corpus() {
            let n = nettoyer(o, c.social);
            match c.attendu.as_str() {
                "ok" => assert_eq!(
                    n.as_deref(),
                    Ok(o.as_slice()),
                    "{} passe tel quel",
                    c.fichier
                ),
                "app_segment" | "commentaire" => {
                    let propre = n.unwrap_or_else(|r| panic!("{} : {r}", c.fichier));
                    assert!(valider(&propre, c.social).is_ok(), "{}", c.fichier);
                    assert!(propre.len() < o.len(), "{} a perdu son segment", c.fichier);
                    // Ni APP ni COM nulle part : on remarche la sortie.
                    assert!(!contient_segment_meta(&propre), "{}", c.fichier);
                }
                autre => assert_eq!(
                    n.map_err(|r| r.as_str()),
                    Err(autre),
                    "{} garde son refus",
                    c.fichier
                ),
            }
        }
    }

    /// Cherche un `APPn` ou un `COM` avant le premier scan : les seuls
    /// endroits où un encodeur en écrit.
    fn contient_segment_meta(b: &[u8]) -> bool {
        let mut pos = 2;
        while pos + 4 <= b.len() && b[pos] == 0xff {
            let m = b[pos + 1];
            if (0xe0..=0xef).contains(&m) || m == 0xfe {
                return true;
            }
            if m == 0xda {
                return false;
            }
            pos += 2 + ((usize::from(b[pos + 2]) << 8) | usize::from(b[pos + 3]));
        }
        false
    }

    /// Un JPEG de navigateur typique : JFIF, puis un commentaire, puis un
    /// profil, mêlés aux tables.
    #[test]
    fn un_jfif_un_commentaire_et_un_profil_s_en_vont() {
        let (_, base) = corpus()
            .into_iter()
            .find(|(c, _)| c.fichier == "valide-baseline.jpg")
            .unwrap();
        let mut sale = vec![0xff, 0xd8];
        sale.extend_from_slice(&[0xff, 0xe0, 0, 7, b'J', b'F', b'I', b'F', 0]);
        sale.extend_from_slice(&[0xff, 0xfe, 0, 4, b'h', b'i']);
        sale.extend_from_slice(&[0xff, 0xe2, 0, 5, 1, 2, 3]);
        sale.extend_from_slice(&base[2..]);
        assert_eq!(valider(&sale, false), Err(Raison::AppSegment));
        assert_eq!(nettoyer(&sale, false).unwrap(), base);
    }

    #[test]
    fn un_segment_dont_la_longueur_deborde_est_refuse_meme_au_nettoyage() {
        let mut b = vec![0xff, 0xd8, 0xff, 0xe1, 0xff, 0xff, 1, 2, 3];
        b.extend_from_slice(&[0xff, 0xd9]);
        assert_eq!(nettoyer(&b, false), Err(Raison::SegmentTronque));
    }

    #[test]
    fn le_poids_est_celui_du_worker() {
        assert_eq!(IMAGE_MAX, 800_000);
    }
}
