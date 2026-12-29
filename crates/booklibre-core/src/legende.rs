//! The proposed spread caption: what the machine may say about a spread
//! whose caption is empty, and nothing else. Same doctrine as `places` and
//! `colophon`: never invent, never impose, stay silent in doubt. The
//! proposal only speaks when it adds to what the chapter line already says:
//! the spread's town when it diverges from the chapter's, the spread's day
//! when the chapter covers several. Never a path, never a coordinate: the
//! words come from the gazetteer and `Langue::date`, nowhere else.
//!
//! It also holds the one wording of a photo's own date (`date_de`), which
//! the caption editor proposes and the « Dater » button writes.

use crate::confinement::Racine;
use crate::langue::Langue;
use crate::meta;
use crate::model::{Album, FormatDate, Legendes, Mention};
use crate::places;
use chrono::NaiveDate;
use std::collections::BTreeMap;
use std::path::Path;

/// The caption proposed for one spread, or None: silence is a full answer.
/// Reads the EXIF of the chapter's originals on the spot; there is no
/// analysis cache to reread (`.cache` only holds thumbnails), and a chapter's
/// worth of EXIF headers costs nothing next to opening one original.
pub fn proposition(album: &Album, planche: usize, langue: Langue) -> Option<String> {
    let spread = album.spreads.get(planche)?;
    // A captioned spread needs nothing; a photo-less one has nothing to say.
    if spread.caption.is_some() || spread.slots.is_empty() {
        return None;
    }

    // The chapter is what the reader sees: it runs from the last captioned
    // spread up to the next one. Spreads before any caption still form a
    // segment, with an empty title.
    let start = album.spreads[..planche]
        .iter()
        .rposition(|s| s.caption.is_some())
        .unwrap_or(0);
    let end = album.spreads[planche + 1..]
        .iter()
        .position(|s| s.caption.is_some())
        .map(|i| planche + 1 + i)
        .unwrap_or(album.spreads.len());
    let titre = album.spreads[start].caption.as_deref().unwrap_or("");

    let racine = Racine::new(Path::new(&album.root));
    let faits = |spreads: &[crate::model::Spread]| {
        let mut points = Vec::new();
        let mut jours: Vec<NaiveDate> = Vec::new();
        for s in spreads {
            for slot in &s.slots {
                let Ok(chemin) = racine.chemin(&slot.src) else {
                    continue;
                };
                let m = meta::read(&chemin);
                if let Some(gps) = m.gps {
                    points.push(gps);
                }
                if m.taken_reliable {
                    jours.push(m.taken.date());
                }
            }
        }
        (points, jours)
    };

    let (points_p, jours_p) = faits(std::slice::from_ref(spread));
    let (points_c, jours_c) = faits(&album.spreads[start..end]);

    let place_p = places::place_of(&points_p).map(|c| c.name);
    let place_c = places::place_of(&points_c).map(|c| c.name);
    let jour_p = jour_unique(&jours_p);
    let bornes_c = bornes(&jours_c);

    texte(place_p, place_c, titre, jour_p, bornes_c, langue)
}

/// The capture date of one photo, worded for a caption, or None when the
/// date is not trusted (a screenshot, a forward: the mtime is a copy date)
/// or the original is gone. The one wording of a photo's date: the caption
/// editor proposes it, the « Dater » button writes it.
pub fn date_de(root: &Path, src: &str, langue: Langue) -> Option<String> {
    date_sous(&Racine::new(root), src, langue)
}

/// [`date_de`] sous une racine déjà canonisée, pour tout un album.
fn date_sous(racine: &Racine, src: &str, langue: Langue) -> Option<String> {
    let path = racine.chemin(src).ok()?;
    if !path.is_file() {
        return None;
    }
    let m = meta::read(&path);
    m.taken_reliable.then(|| langue.date(m.taken.date(), true))
}

/// Every placed photo's trusted date, by source, for dating all the
/// captions in one step. A photo without an entry is one the status line
/// counts as having no trusted date.
pub fn dates_fiables(album: &Album, langue: Langue) -> BTreeMap<String, String> {
    let racine = Racine::new(Path::new(&album.root));
    let mut dates = BTreeMap::new();
    for slot in album.spreads.iter().flat_map(|s| &s.slots) {
        if dates.contains_key(&slot.src) {
            continue;
        }
        if let Some(d) = date_sous(&racine, &slot.src, langue) {
            dates.insert(slot.src.clone(), d);
        }
    }
    dates
}

/// Ce qu'une photo posée sait de son jour et de son pays, pour les pages
/// d'ouverture. Un champ absent est un champ que rien ne dit.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize)]
pub struct Repere {
    /// Le jour, seulement s'il est fiable ; sinon celui de l'étape d'un voyage
    /// importé, dont les photos n'ont souvent plus de date.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub jour: Option<NaiveDate>,
    /// Le code ISO du pays : celui de la ville la plus proche, sinon celui de
    /// l'étape d'un voyage importé.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pays: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lat: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lon: Option<f64>,
}

/// Le repère de chaque photo posée, par source : de quoi écrire les dates
/// d'une page d'ouverture, et proposer une page quand le pays change. Les
/// jours sont ceux de [`dates_fiables`], en jours plutôt qu'en mots.
pub fn reperes(album: &Album) -> BTreeMap<String, Repere> {
    let racine = Racine::new(Path::new(&album.root));
    type LieuEtJour = (f64, f64, Option<String>, Option<NaiveDate>);
    let etapes: BTreeMap<String, LieuEtJour> = crate::voyage::lire(Path::new(&album.root))
        .map(|v| {
            v.etapes
                .into_iter()
                .flat_map(|e| {
                    let jour = crate::voyage::composition::jour_local(&e);
                    let l = e.lieu;
                    // `00` : la source ne nomme aucun pays.
                    let pays = l.code_pays.filter(|c| c.len() == 2 && c != "00");
                    e.photos
                        .into_iter()
                        .map(move |p| (p.fichier, (l.lat, l.lon, pays.clone(), jour)))
                })
                .collect()
        })
        .unwrap_or_default();
    let mut lus = BTreeMap::new();
    for slot in album.spreads.iter().flat_map(|s| &s.slots) {
        if lus.contains_key(&slot.src) {
            continue;
        }
        let Some(path) = racine.chemin(&slot.src).ok().filter(|p| p.is_file()) else {
            continue;
        };
        let m = meta::read(&path);
        let etape = etapes.get(&slot.src);
        let mut r = Repere {
            jour: m
                .taken_reliable
                .then(|| m.taken.date())
                .or_else(|| etape.and_then(|e| e.3)),
            ..Repere::default()
        };
        if let Some((lat, lon)) = m.gps {
            (r.lat, r.lon) = (Some(lat), Some(lon));
            r.pays = places::nearest(lat, lon).map(|(c, _)| c.country.to_uppercase());
        } else if let Some((lat, lon, pays, _)) = etape {
            (r.lat, r.lon) = (Some(*lat), Some(*lon));
            r.pays = pays.as_ref().map(|p| p.to_uppercase());
        }
        if r != Repere::default() {
            lus.insert(slot.src.clone(), r);
        }
    }
    lus
}

/// Ce que le réglage « sous les photos » écrit sous une photo, ou None
/// (1.2-b). Rien n'est inventé : une date seulement si elle est fiable, un
/// lieu seulement si le gazetteer en nomme un à moins de
/// [`places::MAX_KM`]. Demandés ensemble et connus à moitié, on écrit la
/// moitié connue.
pub fn mention(root: &Path, src: &str, reglage: &Legendes) -> Option<String> {
    mention_sous(&Racine::new(root), src, reglage)
}

/// [`mention`] sous une racine déjà canonisée, pour tout un album.
fn mention_sous(racine: &Racine, src: &str, reglage: &Legendes) -> Option<String> {
    let path = racine.chemin(src).ok()?;
    if !path.is_file() {
        return None;
    }
    let m = meta::read(&path);
    let jour = m.taken_reliable.then(|| m.taken.date());
    let lieu = m
        .gps
        .and_then(|(lat, lon)| places::nearest(lat, lon))
        .map(|(c, _)| c.name);
    texte_de_mention(jour, lieu, reglage)
}

/// La table des mentions par src, pour les photos que l'app nomme : celles
/// de l'album et celles de la réserve, qui peuvent y entrer. Une photo sans
/// entrée est une photo sous laquelle rien ne s'écrit.
pub fn mentions(album: &Album, reglage: &Legendes, srcs: &[String]) -> BTreeMap<String, String> {
    if let Some(table) = mentions_du_voyage(album, reglage) {
        return table;
    }
    let racine = Racine::new(Path::new(&album.root));
    let mut table = BTreeMap::new();
    let posees = album.spreads.iter().flat_map(|s| &s.slots).map(|s| &s.src);
    for src in posees.chain(srcs.iter()) {
        if table.contains_key(src) {
            continue;
        }
        if let Some(t) = mention_sous(&racine, src, reglage) {
            table.insert(src.clone(), t);
        }
    }
    table
}

/// Dans le dossier d'un voyage (`voyage.json`, P-s2), la mention d'une photo
/// est celle de son **étape** : sa date locale et son lieu, dérivés des
/// données de l'étape, jamais de l'EXIF ni du gazetteer d'une vignette qui n'en
/// porte pas. Elle s'écrit sous la première photo posée de chaque étape, dans
/// l'ordre du livre, et nulle part ailleurs. `None` : ce n'est pas un dossier
/// de voyage, la règle d'avant s'applique à l'identique.
fn mentions_du_voyage(album: &Album, r: &Legendes) -> Option<BTreeMap<String, String>> {
    use crate::voyage::composition::{lecture, mention, Lecture};
    let Lecture::Voyage(v) = lecture(Path::new(&album.root)) else {
        return None;
    };
    let etape_de: BTreeMap<&str, usize> = v
        .etapes
        .iter()
        .enumerate()
        .flat_map(|(i, e)| e.photos.iter().map(move |p| (p.fichier.as_str(), i)))
        .collect();
    let mut vues = std::collections::BTreeSet::new();
    let mut table = BTreeMap::new();
    // Une mention que le bloc de titre d'une ouverture porte déjà ne s'écrit pas
    // une seconde fois sous la photo.
    let ecrites: std::collections::BTreeSet<&str> = album
        .spreads
        .iter()
        .flat_map(|s| &s.objets)
        .filter_map(|o| match &o.contenu {
            crate::model::Contenu::Texte { texte, .. } => Some(texte.as_str()),
            _ => None,
        })
        .collect();
    let g = crate::pdf::geometry(album);
    for spread in &album.spreads {
        let rects = crate::pdf::slots_for(&spread.template, spread.slots.len(), &g);
        // Le nom du chapitre pend sous la photo la plus basse de la page de
        // gauche : la mention, au même endroit, s'y superposerait. Quand les
        // deux pages portent des photos, elle va sous la première de droite.
        let a_droite = |k: usize| rects.get(k).is_some_and(|r| r.x >= g.media_w / 2.0);
        let des_deux_cotes = spread.chapitre_en_legende().is_some()
            && (0..spread.slots.len()).any(a_droite)
            && (0..spread.slots.len()).any(|k| !a_droite(k));
        let mut choisis = Vec::new();
        for (k, slot) in spread.slots.iter().enumerate() {
            let Some(&i) = etape_de.get(slot.src.as_str()) else {
                continue;
            };
            if vues.contains(&i) || choisis.iter().any(|&(j, _)| j == i) {
                if !(des_deux_cotes && a_droite(k)) {
                    continue;
                }
                // Une case de droite remplace le choix fait à gauche, une fois.
                match choisis.iter().position(|&(j, kk)| j == i && !a_droite(kk)) {
                    Some(at) => choisis[at].1 = k,
                    None => continue,
                }
                continue;
            }
            choisis.push((i, k));
        }
        for (i, k) in choisis {
            vues.insert(i);
            if let Some(m) = mention(&v.etapes[i], r).filter(|m| !ecrites.contains(m.as_str())) {
                table.insert(spread.slots[k].src.clone(), m);
            }
        }
    }
    Some(table)
}

/// Pose sur chaque case la mention que [`Album::legendes`] demande, et
/// l'ôte partout quand il n'en demande aucune. La seule écriture de
/// `Slot::mention` du moteur : la composition et la recomposition
/// l'appellent, l'app pose la même table par la commande `mentions_photos`.
/// Aucune planche n'en devient `edited` : ce ne sont pas des mots de la main.
pub fn poser_mentions(album: &mut Album) {
    let table = match &album.legendes {
        Some(r) => mentions(album, r, &[]),
        None => BTreeMap::new(),
    };
    for slot in album.spreads.iter_mut().flat_map(|s| s.slots.iter_mut()) {
        slot.mention = table.get(&slot.src).cloned();
    }
}

/// La règle d'écriture, pure pour se tester sans photos.
pub(crate) fn texte_de_mention(
    jour: Option<NaiveDate>,
    lieu: Option<&str>,
    r: &Legendes,
) -> Option<String> {
    let date = jour.map(|d| match r.date {
        FormatDate::Jour => r.langue.date(d, true),
        FormatDate::Court => r.langue.date_courte(d),
        FormatDate::Mois => r.langue.mois(d),
    });
    match (r.contenu, lieu, date) {
        (Mention::Date, _, d) => d,
        (Mention::Lieu, l, _) => l.map(str::to_string),
        (Mention::DateLieu, Some(l), Some(d)) => Some(format!("{l}, {d}")),
        (Mention::DateLieu, Some(l), None) => Some(l.to_string()),
        (Mention::DateLieu, None, d) => d,
    }
}

/// The day every trusted date of the spread agrees on. A spread shot across
/// midnight has no single day, and the proposal stays quiet about dates.
fn jour_unique(jours: &[NaiveDate]) -> Option<NaiveDate> {
    let first = *jours.first()?;
    jours.iter().all(|d| *d == first).then_some(first)
}

fn bornes(jours: &[NaiveDate]) -> Option<(NaiveDate, NaiveDate)> {
    let first = *jours.first()?;
    Some(
        jours
            .iter()
            .fold((first, first), |(lo, hi), d| (lo.min(*d), hi.max(*d))),
    )
}

/// The wording rule, pure so it tests without photos. A part is only worth
/// printing when it says something the chapter line does not:
/// - the town, when the spread's photos agree on one that is neither the
///   chapter's own town nor already written in its title (a title may name
///   the town while the chapter's photos disagree: the excursion broke the
///   agreement, not the stay);
/// - the day, when the spread has exactly one and the chapter spans several.
fn texte(
    place_planche: Option<&str>,
    place_chapitre: Option<&str>,
    titre_chapitre: &str,
    jour_planche: Option<NaiveDate>,
    jours_chapitre: Option<(NaiveDate, NaiveDate)>,
    langue: Langue,
) -> Option<String> {
    let place =
        place_planche.filter(|p| place_chapitre != Some(*p) && !titre_chapitre.contains(*p));
    let jour = match (jour_planche, jours_chapitre) {
        (Some(d), Some((lo, hi))) if lo != hi => Some(d),
        _ => None,
    };
    match (place, jour) {
        (Some(p), Some(d)) => Some(format!("{p}, {}", langue.date(d, true))),
        (Some(p), None) => Some(p.to_string()),
        (None, Some(d)) => Some(langue.date(d, true)),
        (None, None) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn j(d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2013, 10, d).unwrap()
    }

    /// Une date se lit sous le dossier des photos et nulle part ailleurs :
    /// un `src` absolu ou qui remonte ne fait lire aucun en-tête.
    #[test]
    fn une_date_ne_se_lit_pas_hors_du_dossier() {
        use crate::meta::fixture::{jpeg_avec_exif, Ifd, Val};
        let base =
            std::env::temp_dir().join(format!("booklibre-legende-evasion-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let root = base.join("photos");
        std::fs::create_dir_all(&root).unwrap();
        let exif = jpeg_avec_exif(&[(Ifd::Exif, 0x9003, Val::Ascii("2013:10:27 10:00:00".into()))]);
        std::fs::write(base.join("dehors.jpg"), &exif).unwrap();
        std::fs::write(root.join("dedans.jpg"), &exif).unwrap();
        let absolu = base.join("dehors.jpg").to_string_lossy().to_string();
        assert!(date_de(&root, "dedans.jpg", Langue::Fr).is_some());
        assert_eq!(date_de(&root, "../dehors.jpg", Langue::Fr), None);
        assert_eq!(date_de(&root, &absolu, Langue::Fr), None);
        let mut album = Album::new("t", &root, crate::model::Size { w: 210.0, h: 210.0 });
        album.spreads.push(crate::model::Spread {
            template: "solo".into(),
            slots: vec![crate::model::Slot::new(absolu.clone(), [0.5, 0.5])],
            caption: None,
            text: None,
            edited: false,
            locked: false,
            fond_gauche: None,
            fond_droite: None,
            objets: Vec::new(),
        });
        assert!(dates_fiables(&album, Langue::Fr).is_empty());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn se_tait_quand_la_planche_dit_comme_son_chapitre() {
        // Même ville, chapitre d'un seul jour : rien à ajouter.
        assert_eq!(
            texte(
                Some("Calvi"),
                Some("Calvi"),
                "Calvi, 27 octobre 2013",
                Some(j(27)),
                Some((j(27), j(27))),
                Langue::Fr
            ),
            None
        );
    }

    #[test]
    fn nomme_l_excursion() {
        // Bonifacio dans un chapitre Porto-Vecchio qui court sur trois jours.
        assert_eq!(
            texte(
                Some("Bonifacio"),
                Some("Porto-Vecchio"),
                "Porto-Vecchio, 27 – 30 octobre 2013",
                Some(j(28)),
                Some((j(27), j(30))),
                Langue::Fr,
            ),
            Some("Bonifacio, 28 octobre 2013".into())
        );
    }

    #[test]
    fn date_seule_quand_le_chapitre_couvre_plusieurs_jours() {
        assert_eq!(
            texte(
                Some("Calvi"),
                Some("Calvi"),
                "Calvi",
                Some(j(29)),
                Some((j(27), j(31))),
                Langue::Fr
            ),
            Some("29 octobre 2013".into())
        );
    }

    #[test]
    fn le_titre_qui_nomme_deja_la_ville_la_fait_taire() {
        // L'excursion a cassé l'accord GPS du chapitre (place_chapitre None),
        // mais le titre imprimé dit déjà « Porto-Vecchio » : le répéter est
        // du bruit.
        assert_eq!(
            texte(
                Some("Porto-Vecchio"),
                None,
                "Porto-Vecchio, octobre 2013",
                Some(j(27)),
                Some((j(27), j(27))),
                Langue::Fr
            ),
            None
        );
    }

    #[test]
    fn ville_seule_quand_le_chapitre_tient_en_un_jour() {
        assert_eq!(
            texte(
                Some("Bonifacio"),
                Some("Calvi"),
                "Calvi, 27 octobre 2013",
                Some(j(27)),
                Some((j(27), j(27))),
                Langue::Fr
            ),
            Some("Bonifacio".into())
        );
    }

    #[test]
    fn silence_sans_gps_ni_pluralite_de_jours() {
        assert_eq!(
            texte(
                None,
                None,
                "",
                Some(j(27)),
                Some((j(27), j(27))),
                Langue::Fr
            ),
            None
        );
        assert_eq!(texte(None, None, "", None, None, Langue::Fr), None);
    }

    #[test]
    fn une_planche_a_cheval_sur_minuit_tait_sa_date() {
        assert_eq!(jour_unique(&[j(27), j(28)]), None);
        assert_eq!(jour_unique(&[j(27), j(27)]), Some(j(27)));
        assert_eq!(jour_unique(&[]), None);
    }

    /// Les interdits de `colophon.rs` : jamais un chemin, jamais une
    /// coordonnée. La chaîne sort du gazetteer et de `Langue::date`, le test
    /// verrouille la forme.
    #[test]
    fn jamais_un_chemin_ni_une_coordonnee() {
        let s = texte(
            Some("Bonifacio"),
            Some("Calvi"),
            "Calvi",
            Some(j(28)),
            Some((j(27), j(30))),
            Langue::Fr,
        )
        .unwrap();
        assert!(!s.contains('/') && !s.contains('\\'));
        assert!(
            !s.contains('.'),
            "une coordonnée décimale n'a rien à faire ici : {s}"
        );
    }

    /// La plomberie entière se tait sur un album dont les originaux
    /// manquent : des meta sans fiabilité ne produisent rien.
    #[test]
    fn silence_quand_les_originaux_manquent() {
        let mut album = Album::new(
            "t",
            Path::new("/nulle/part"),
            crate::model::Size { w: 210.0, h: 210.0 },
        );
        album.spreads.push(crate::model::Spread {
            template: "duo".into(),
            slots: vec![
                crate::model::Slot::new("a.jpg".into(), [0.5, 0.42]),
                crate::model::Slot::new("b.jpg".into(), [0.5, 0.42]),
            ],
            caption: None,
            text: None,
            edited: false,
            locked: false,
            fond_gauche: None,
            fond_droite: None,
            objets: Vec::new(),
        });
        assert_eq!(proposition(&album, 0, Langue::Fr), None);
        // Hors bornes, planche légendée : mêmes silences.
        assert_eq!(proposition(&album, 7, Langue::Fr), None);
    }

    /// Les dates du bouton « Dater » : une par photo posée dont la date est
    /// fiable, écrite par `Langue::date` comme la proposition de la case. Une
    /// photo datée par son seul mtime, ou disparue, n'a pas d'entrée : c'est
    /// elle que la ligne de statut compte.
    #[test]
    fn dates_fiables_ne_rend_que_les_dates_fiables() {
        let dir =
            std::env::temp_dir().join(format!("booklibre-dates-fiables-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        // Un sidecar Takeout date « a.jpg » : 2020-05-10 12:00:00 UTC.
        std::fs::write(dir.join("a.jpg"), b"pas un jpeg").unwrap();
        std::fs::write(
            dir.join("a.jpg.json"),
            r#"{"title":"x","photoTakenTime":{"timestamp":"1589112000","formatted":"x"},"geoData":{"latitude":35.0116,"longitude":135.7681,"altitude":0.0}}"#,
        )
        .unwrap();
        // « b.jpg » n'a que son mtime, « c.jpg » n'existe pas.
        std::fs::write(dir.join("b.jpg"), b"pas un jpeg").unwrap();

        let mut album = Album::new("t", &dir, crate::model::Size { w: 210.0, h: 210.0 });
        album.spreads.push(crate::model::Spread {
            template: "trio".into(),
            slots: ["a.jpg", "b.jpg", "c.jpg"]
                .iter()
                .map(|s| crate::model::Slot::new((*s).into(), [0.5, 0.42]))
                .collect(),
            caption: None,
            text: None,
            edited: false,
            locked: false,
            fond_gauche: None,
            fond_droite: None,
            objets: Vec::new(),
        });

        let lus = reperes(&album);
        assert_eq!(lus.len(), 1, "{lus:?}");
        assert_eq!(lus["a.jpg"].jour.unwrap().to_string(), "2020-05-10");
        // Une position au milieu de Kyoto dit le Japon.
        assert_eq!(lus["a.jpg"].pays.as_deref(), Some("JP"));
        let dates = dates_fiables(&album, Langue::Fr);
        assert_eq!(dates.len(), 1, "{dates:?}");
        assert_eq!(dates.get("a.jpg").map(String::as_str), Some("10 mai 2020"));
        // La même fonction que la proposition de la case, à la lettre.
        assert_eq!(
            date_de(&dir, "a.jpg", Langue::Fr).as_deref(),
            Some("10 mai 2020")
        );
        // Et dans la langue de l'interface qui la demande.
        assert_eq!(
            date_de(&dir, "a.jpg", Langue::En).as_deref(),
            Some("10 May 2020")
        );
        assert_eq!(
            dates_fiables(&album, Langue::En)
                .get("a.jpg")
                .map(String::as_str),
            Some("10 May 2020")
        );
        assert_eq!(date_de(&dir, "b.jpg", Langue::Fr), None);
        assert_eq!(date_de(&dir, "c.jpg", Langue::Fr), None);

        // Un voyage importé dit le jour, dans le fuseau de l'étape, de la photo
        // qui n'a plus le sien ; une date de prise fiable garde le dernier mot.
        std::fs::write(
            dir.join(crate::voyage::FICHIER),
            r#"{"version":1,"titre":"t","debut":"2019-06-07T23:30:00Z","fuseau":"Asia/Tokyo","pays":["JP"],"etapes":[{"nom":"Tokyo","debut":"2019-06-07T23:30:00Z","fuseau":"Asia/Tokyo","lieu":{"lat":35.68,"lon":139.76,"code_pays":"JP"},"photos":[{"fichier":"a.jpg","largeur":9,"hauteur":9},{"fichier":"b.jpg","largeur":9,"hauteur":9}]}],"provenance":{"source":"essai"}}"#,
        )
        .unwrap();
        let lus = reperes(&album);
        assert_eq!(lus["b.jpg"].jour.unwrap().to_string(), "2019-06-08");
        assert_eq!(lus["b.jpg"].pays.as_deref(), Some("JP"));
        assert_eq!(lus["a.jpg"].jour.unwrap().to_string(), "2020-05-10");
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn reglage(contenu: Mention, date: FormatDate, langue: Langue) -> Legendes {
        Legendes {
            contenu,
            date,
            langue,
            meteo: false,
        }
    }

    /// Les quatre réglages devant les quatre états d'une photo : rien n'est
    /// inventé, la moitié connue s'écrit seule.
    #[test]
    fn la_mention_n_ecrit_que_ce_que_la_photo_sait() {
        let dl = reglage(Mention::DateLieu, FormatDate::Jour, Langue::Fr);
        assert_eq!(
            texte_de_mention(Some(j(27)), Some("Calvi"), &dl).as_deref(),
            Some("Calvi, 27 octobre 2013")
        );
        assert_eq!(
            texte_de_mention(None, Some("Calvi"), &dl).as_deref(),
            Some("Calvi")
        );
        assert_eq!(
            texte_de_mention(Some(j(27)), None, &dl).as_deref(),
            Some("27 octobre 2013")
        );
        assert_eq!(texte_de_mention(None, None, &dl), None);

        let d = reglage(Mention::Date, FormatDate::Jour, Langue::Fr);
        assert_eq!(
            texte_de_mention(Some(j(27)), Some("Calvi"), &d).as_deref(),
            Some("27 octobre 2013")
        );
        assert_eq!(
            texte_de_mention(None, Some("Calvi"), &d),
            None,
            "le lieu ne remplace pas la date"
        );

        let l = reglage(Mention::Lieu, FormatDate::Jour, Langue::Fr);
        assert_eq!(
            texte_de_mention(Some(j(27)), Some("Calvi"), &l).as_deref(),
            Some("Calvi")
        );
        assert_eq!(
            texte_de_mention(Some(j(27)), None, &l),
            None,
            "la date ne remplace pas le lieu"
        );
    }

    #[test]
    fn la_mention_suit_son_format_et_sa_langue() {
        let court = reglage(Mention::Date, FormatDate::Court, Langue::Fr);
        assert_eq!(
            texte_de_mention(Some(j(27)), None, &court).as_deref(),
            Some("27 oct. 2013")
        );
        let mois = reglage(Mention::DateLieu, FormatDate::Mois, Langue::En);
        assert_eq!(
            texte_de_mention(Some(j(27)), Some("Calvi"), &mois).as_deref(),
            Some("Calvi, October 2013")
        );
        let jour = reglage(Mention::Date, FormatDate::Jour, Langue::En);
        assert_eq!(
            texte_de_mention(Some(j(27)), None, &jour).as_deref(),
            Some("27 October 2013")
        );
    }

    /// La plomberie, sur de vrais fichiers : une photo datée et placée par
    /// son sidecar, une datée seulement, une qui n'a que son mtime, une qui
    /// n'existe pas. `poser_mentions` écrit la table sur les cases, l'ôte
    /// sans réglage, et ne marque aucune planche.
    #[test]
    fn poser_mentions_ecrit_la_table_et_l_ote() {
        let dir = std::env::temp_dir()
            // Pas « booklibre-mentions-» : c'est le dossier de
            // `build::dossier_test("mentions")`, que ce test effaçait sous
            // lui quand les deux tournaient ensemble.
            .join(format!(
                "booklibre-legende-poser-mentions-{}",
                std::process::id()
            ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        // 2020-05-10 12:00:00 UTC, à Calvi.
        std::fs::write(dir.join("a.jpg"), b"pas un jpeg").unwrap();
        std::fs::write(
            dir.join("a.jpg.json"),
            r#"{"title":"x","photoTakenTime":{"timestamp":"1589112000"},"geoData":{"latitude":42.567,"longitude":8.757,"altitude":0.0}}"#,
        )
        .unwrap();
        std::fs::write(dir.join("b.jpg"), b"pas un jpeg").unwrap();
        std::fs::write(
            dir.join("b.jpg.json"),
            r#"{"title":"x","photoTakenTime":{"timestamp":"1589112000"}}"#,
        )
        .unwrap();
        std::fs::write(dir.join("c.jpg"), b"pas un jpeg").unwrap();

        let mut album = Album::new("t", &dir, crate::model::Size { w: 210.0, h: 210.0 });
        album.spreads.push(crate::model::Spread {
            template: "quad".into(),
            slots: ["a.jpg", "b.jpg", "c.jpg", "d.jpg"]
                .iter()
                .map(|s| crate::model::Slot::new((*s).into(), [0.5, 0.42]))
                .collect(),
            caption: None,
            text: None,
            edited: false,
            locked: false,
            fond_gauche: None,
            fond_droite: None,
            objets: Vec::new(),
        });
        let avant = serde_json::to_string(&album).unwrap();

        // Sans réglage, rien ne s'écrit, et le fichier est celui d'avant.
        poser_mentions(&mut album);
        assert_eq!(serde_json::to_string(&album).unwrap(), avant);

        album.legendes = Some(reglage(Mention::DateLieu, FormatDate::Jour, Langue::Fr));
        poser_mentions(&mut album);
        let m: Vec<Option<&str>> = album.spreads[0]
            .slots
            .iter()
            .map(|s| s.mention.as_deref())
            .collect();
        assert_eq!(
            m,
            [Some("Calvi, 10 mai 2020"), Some("10 mai 2020"), None, None]
        );
        assert!(
            !album.spreads[0].edited,
            "ce ne sont pas des mots de la main"
        );
        assert!(album.spreads[0].slots.iter().all(|s| s.caption.is_none()));

        // La réserve aussi, par la table.
        let table = mentions(
            &album,
            &reglage(Mention::Lieu, FormatDate::Jour, Langue::Fr),
            &["a.jpg".into(), "z.jpg".into()],
        );
        assert_eq!(table.len(), 1, "{table:?}");
        assert_eq!(table.get("a.jpg").map(String::as_str), Some("Calvi"));

        // Rien : tout s'ôte, et le fichier redevient celui d'avant.
        album.legendes = None;
        poser_mentions(&mut album);
        assert_eq!(serde_json::to_string(&album).unwrap(), avant);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// La proposition et la date d'une légende suivent la langue demandée.
    #[test]
    fn la_legende_parle_la_langue_demandee() {
        assert_eq!(
            texte(
                Some("Calvi"),
                Some("Calvi"),
                "Calvi",
                Some(j(29)),
                Some((j(27), j(31))),
                Langue::En
            ),
            Some("29 October 2013".into())
        );
        assert_eq!(
            texte(
                Some("Bonifacio"),
                Some("Porto-Vecchio"),
                "Porto-Vecchio",
                Some(j(28)),
                Some((j(27), j(30))),
                Langue::En,
            ),
            Some("Bonifacio, 28 October 2013".into())
        );
    }
}
