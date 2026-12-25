//! Les photos choisies sur l'iPhone (i3), rangées dans l'app.
//!
//! Sur un ordinateur, les photos ont un dossier avant Booklibre. Sur
//! l'iPhone, elles n'en ont pas : le sélecteur du système rend des fichiers
//! un par un. Le greffon Swift les copie dans un dossier d'attente, et ce
//! module en fait un vrai dossier, `Documents/Photos/<dossier>`, que `scan`
//! lit ensuite comme n'importe quel autre. Le moteur n'apprend rien
//! d'Apple Photos, et tout se teste ici sans iPhone.
//!
//! Les fichiers sont **déplacés à l'octet**, jamais réencodés : un HEIC reste
//! un HEIC, avec son EXIF. La date annoncée est relue par [`crate::meta`]
//! dans le fichier rangé, pas reprise de ce que le système en disait.
//!
//! Un dossier rangé porte [`MARQUE`] tant qu'aucun album n'en est sorti : une
//! app fermée entre le choix et la composition laisserait sinon des centaines
//! de mégaoctets que personne ne réclame. [`balayer`] les retire au choix
//! suivant ; [`adopter`] ôte la marque, et plus rien ici ne touche au dossier.

use crate::langue::Langue;
use chrono::{Datelike, NaiveDate};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Le fichier caché d'un dossier rangé dont aucun album n'est encore sorti.
/// `scan` ignore les fichiers cachés.
pub const MARQUE: &str = ".arrivage";

/// Le fichier caché qui nomme, en JSON, les copies que [`ranger`] a posées, et
/// leur taille : un fichier remplacé depuis n'est plus une copie. Il
/// reste après l'adoption : c'est lui, et jamais l'allure d'un nom, qui
/// distingue une copie d'une photo que la personne a déposée à côté.
const LISTE: &str = ".copies";

/// Le nom du dossier quand aucune photo ne porte de date sûre.
const SANS_DATE: &str = "photos";

/// La longueur, en octets, qu'un nom d'origine garde au plus : APFS refuse
/// un nom de plus de 255 octets, et le rang et l'extension comptent aussi.
const NOM_MAX: usize = 200;

/// Une photo dans le dossier d'attente.
#[derive(Debug, Clone, Deserialize)]
pub struct Arrivee {
    /// Le fichier copié.
    pub chemin: PathBuf,
    /// Son nom dans la photothèque ou dans Fichiers, avec son extension.
    pub nom: String,
}

/// Une photo choisie qui n'est pas dans le dossier, et pourquoi. Nommée,
/// jamais seulement comptée : la personne croit l'avoir ajoutée.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Echec {
    pub nom: String,
    pub motif: String,
}

/// Le motif d'une photo d'un format que [`crate::scan`] n'admet pas. Un code,
/// que l'interface traduit.
pub const FORMAT_NON_LU: &str = "format-non-lu";

/// Ce que l'écran « Quel livre ? » annonce, et le dossier à composer.
#[derive(Debug, Clone, Serialize)]
pub struct Arrivage {
    pub dossier: PathBuf,
    pub photos: usize,
    /// « Juin 2019 », ou rien sans date sûre : l'interface dit alors le titre
    /// par défaut.
    pub titre: Option<String>,
    /// « juin 2019 », le même, dans une phrase.
    pub periode: Option<String>,
    /// Combien de communes différentes les photos situées nomment.
    pub lieux: usize,
    /// Les photos dont la date vient de l'EXIF.
    pub datees: usize,
    pub echecs: Vec<Echec>,
}

/// Le nom d'un fichier importé : le rang, puis le nom d'origine.
///
/// `originalFilename` collisionne massivement dans une bibliothèque — dix ans
/// d'iPhone rendent plusieurs `IMG_0001.HEIC` —, et un suffixe « (1) »
/// rejouerait exactement le dégât que la session 5.1 passe son temps à
/// réparer sur les exports Google. Le rang donne un ordre de chemin stable,
/// aucune collision possible, et deux imports du même album rendent les mêmes
/// noms.
pub fn nom_de_fichier(rang: usize, nom_origine: &str) -> String {
    // Le nom vient de la bibliothèque, donc d'ailleurs : un séparateur de
    // chemin dedans écrirait hors du dossier d'import.
    let propre: String = nom_origine
        .chars()
        .map(|c| {
            if c == '/' || c == '\\' || c == '\0' {
                '_'
            } else {
                c
            }
        })
        .collect();
    let propre = propre.trim().trim_start_matches('.');
    let propre = if propre.is_empty() {
        "photo.jpg"
    } else {
        propre
    };
    format!("{:04}-{propre}", rang + 1)
}

/// Un nom trop long perd la fin de son radical, jamais son extension.
fn raccourci(nom: &str) -> String {
    if nom.len() <= NOM_MAX {
        return nom.to_string();
    }
    let (radical, ext) = match nom.rsplit_once('.') {
        Some((r, e)) if e.len() <= 10 => (r, format!(".{e}")),
        _ => (nom, String::new()),
    };
    let mut fin = (NOM_MAX - ext.len()).min(radical.len());
    while !radical.is_char_boundary(fin) {
        fin -= 1;
    }
    format!("{}{ext}", &radical[..fin])
}

/// La période, dans une phrase : « juin 2019 », « juin – août 2019 »,
/// « décembre 2019 – janvier 2020 ».
fn periode(debut: NaiveDate, fin: NaiveDate, langue: Langue) -> String {
    let (d, f) = (langue.mois(debut), langue.mois(fin));
    if d == f {
        d
    } else if debut.year() == fin.year() {
        let seul = d.rsplit_once(' ').map_or(d.as_str(), |(m, _)| m);
        format!("{seul} \u{2013} {f}")
    } else {
        format!("{d} \u{2013} {f}")
    }
}

fn majuscule(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|p| p.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}

/// Crée `base/nom`, ou `base/nom-2`, `base/nom-3`… si le nom est pris. Jamais
/// un dossier existant : deux choix du même mois sont deux dossiers, et un
/// album ne reçoit pas les photos d'un autre.
fn dossier_neuf(base: &Path, nom: &str) -> io::Result<PathBuf> {
    fs::create_dir_all(base)?;
    let mut n = 1usize;
    loop {
        let d = if n == 1 {
            base.join(nom)
        } else {
            base.join(format!("{nom}-{n}"))
        };
        match fs::create_dir(&d) {
            Ok(()) => return Ok(d),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => n += 1,
            Err(e) => return Err(e),
        }
    }
}

/// Déplace, ou copie puis ôte quand l'attente est sur un autre volume.
fn deplacer(de: &Path, vers: &Path) -> io::Result<()> {
    if fs::rename(de, vers).is_ok() {
        return Ok(());
    }
    if let Err(e) = fs::copy(de, vers) {
        // Pas de moitié de photo dans le dossier.
        let _ = fs::remove_file(vers);
        return Err(e);
    }
    let _ = fs::remove_file(de);
    Ok(())
}

/// Range les photos arrivées dans un dossier neuf de `base`
/// (`Documents/Photos`), dans l'ordre du choix, et dit ce qu'elles sont.
///
/// Le dossier se nomme d'après la plus ancienne date sûre (`2019-06`) : un
/// nom qui se trie, sans accent, le même dans les deux langues. Le titre du
/// livre, lui, est rendu à part.
///
/// Une photo qui échoue est nommée et n'arrête pas les autres. `None` quand
/// aucune n'est rangée : pas de dossier vide laissé derrière.
pub fn ranger(
    base: &Path,
    arrivees: &[Arrivee],
    mut echecs: Vec<Echec>,
    langue: Langue,
) -> io::Result<(Option<Arrivage>, Vec<Echec>)> {
    let mut admises: Vec<(&Arrivee, crate::meta::PhotoMeta)> = Vec::new();
    for a in arrivees {
        // L'extension du nom rangé est celle que `scan` lira.
        if crate::scan::admise(Path::new(&nom_de_fichier(0, &raccourci(&a.nom)))) {
            admises.push((a, crate::meta::read(&a.chemin)));
        } else {
            echecs.push(Echec {
                nom: a.nom.clone(),
                motif: FORMAT_NON_LU.into(),
            });
        }
    }
    if admises.is_empty() {
        return Ok((None, echecs));
    }
    let premiere = admises
        .iter()
        .filter(|(_, m)| m.taken_reliable)
        .map(|(_, m)| m.taken.date())
        .min();
    let nom = premiere.map_or(SANS_DATE.to_string(), |d| d.format("%Y-%m").to_string());
    let dossier = dossier_neuf(base, &nom)?;
    fs::write(dossier.join(MARQUE), b"")?;
    let noms: Vec<String> = admises
        .iter()
        .enumerate()
        .map(|(rang, (a, _))| nom_de_fichier(rang, &raccourci(&a.nom)))
        .collect();
    // Avant la première photo : un arrêt au milieu laisse des copies connues.
    let tailles = admises.iter().map(|(a, _)| fs::metadata(&a.chemin));
    let copies = noms.iter().zip(tailles);
    let copies = copies.filter_map(|(n, m)| Some((n.as_str(), m.ok()?.len())));
    noter_copies(&dossier, copies)?;

    let mut rangees = Vec::new();
    for ((a, _), nom) in admises.iter().zip(&noms) {
        let cible = dossier.join(nom);
        match deplacer(&a.chemin, &cible) {
            Ok(()) => rangees.push(cible),
            Err(e) => echecs.push(Echec {
                nom: a.nom.clone(),
                motif: e.to_string(),
            }),
        }
    }
    if rangees.is_empty() {
        fs::remove_dir_all(&dossier)?;
        return Ok((None, echecs));
    }

    // Relu dans les fichiers rangés : c'est ce que le moteur composera.
    let metas: Vec<_> = rangees.iter().map(|p| crate::meta::read(p)).collect();
    let dates: Vec<NaiveDate> = metas
        .iter()
        .filter(|m| m.taken_reliable)
        .map(|m| m.taken.date())
        .collect();
    let periode = dates
        .iter()
        .min()
        .zip(dates.iter().max())
        .map(|(d, f)| periode(*d, *f, langue));
    let lieux: BTreeSet<&str> = metas
        .iter()
        .filter_map(|m| m.gps)
        .filter_map(|(lat, lon)| crate::places::nearest(lat, lon))
        .map(|(ville, _)| ville.name)
        .collect();
    let arrivage = Arrivage {
        dossier,
        photos: rangees.len(),
        titre: periode.as_deref().map(majuscule),
        periode,
        lieux: lieux.len(),
        datees: dates.len(),
        echecs: echecs.clone(),
    };
    Ok((Some(arrivage), echecs))
}

/// Un album est sorti de ce dossier : ses photos sont à la personne, ce
/// module n'y touchera plus.
pub fn adopter(dossier: &Path) {
    let _ = fs::remove_file(dossier.join(MARQUE));
}

pub(crate) fn noter_copies<'a>(
    d: &Path,
    copies: impl IntoIterator<Item = (&'a str, u64)>,
) -> io::Result<()> {
    let liste: BTreeMap<_, _> = copies.into_iter().collect();
    fs::write(d.join(LISTE), serde_json::to_vec(&liste)?)
}

/// Ajoute à la liste de `d` des copies posées après coup (`sync`), sans oublier
/// celles qui y sont déjà.
pub fn ajouter_copies(d: &Path, copies: &[(String, u64)]) -> io::Result<()> {
    let mut liste: BTreeMap<String, u64> = fs::read(d.join(LISTE))
        .ok()
        .and_then(|o| serde_json::from_slice(&o).ok())
        .unwrap_or_default();
    liste.extend(copies.iter().cloned());
    noter_copies(d, liste.iter().map(|(n, t)| (n.as_str(), *t)))
}

/// Les copies que [`ranger`] a posées dans `d` et qui y sont encore, d'après
/// [`LISTE`]. Tout le reste est à la personne, qui voit ce dossier dans l'app
/// Fichiers et peut y déposer ce qu'elle veut. Sans liste lisible, aucune.
pub fn copies_rangees(d: &Path) -> Vec<PathBuf> {
    let liste: BTreeMap<String, u64> = fs::read(d.join(LISTE))
        .ok()
        .and_then(|o| serde_json::from_slice(&o).ok())
        .unwrap_or_default();
    liste
        .iter()
        // Un nom, jamais un chemin : la liste est à portée de main.
        .filter(|(n, _)| Path::new(n).file_name() == Some(n.as_ref()))
        .map(|(n, taille)| (d.join(n), *taille))
        .filter(|(p, taille)| {
            fs::symlink_metadata(p).is_ok_and(|m| m.is_file() && m.len() == *taille)
        })
        .map(|(p, _)| p)
        .collect()
}

/// Efface les copies de `d`, puis leur liste, puis sa marque, puis `d` s'il est vide. Un arrêt
/// au milieu laisse la marque : [`balayer`] finira.
fn effacer_copies(d: &Path) -> io::Result<()> {
    for f in copies_rangees(d) {
        fs::remove_file(f)?;
    }
    let _ = fs::remove_file(d.join(LISTE));
    adopter(d);
    // Refusé tant qu'il reste un fichier de la personne : c'est voulu.
    let _ = fs::remove_dir(d);
    Ok(())
}

/// Les albums de `albums`, à toute profondeur : l'app Fichiers permet de les
/// ranger dans des sous-dossiers, que la liste ne montre pas.
fn tous_les_albums(albums: &Path) -> io::Result<Vec<PathBuf>> {
    if !albums.exists() {
        return Ok(Vec::new());
    }
    let mut v = Vec::new();
    for e in walkdir::WalkDir::new(albums) {
        let p = e?.into_path();
        for nom in ["album.json", "album.json.bak", crate::portable::LIEU] {
            if porte(&p.join(nom))? {
                v.push(p);
                break;
            }
        }
    }
    Ok(v)
}

/// Vrai si `p` est un fichier, ou un lien, même cassé : le dossier est alors
/// celui d'un album, abîmé peut-être, et le reste de ce qu'il porte compte. Ne
/// confond pas « absent » et « interdit » : un dossier se liste parfois sans se
/// laisser traverser, et l'album qu'il porte passerait pour absent.
fn porte(p: &Path) -> io::Result<bool> {
    match fs::symlink_metadata(p) {
        Ok(m) => Ok(!m.is_dir()),
        Err(e)
            if matches!(
                e.kind(),
                io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
            ) =>
        {
            Ok(false)
        }
        Err(e) => Err(e),
    }
}

/// Où sont les photos de `album`, ou `None` quand on ne le sait pas. Le
/// `lieu.json` d'un autre album ne compte pas, comme à l'ouverture.
fn racine_de(album: &Path) -> Option<PathBuf> {
    if let Some(l) = crate::portable::lire_lieu(album) {
        let id = fs::read_to_string(album.join("album.json"))
            .ok()
            .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
            .and_then(|v| Some(v.get("album_id")?.as_str()?.to_string()));
        if id.is_some_and(|id| id != l.album_id) {
            return None;
        }
    }
    crate::portable::racine_declaree(album)
}

/// Ôte un dossier rangé dont aucun album n'est sorti. Rend faux, sans rien
/// ôter, pour tout ce qui n'est pas un enfant direct de `base` portant la
/// marque, et pour un dossier qu'un album de `albums` déclare.
pub fn abandonner(base: &Path, albums: &Path, dossier: &Path) -> io::Result<bool> {
    let reel = |p: &Path| fs::canonicalize(p).ok();
    let (Some(b), Some(d)) = (reel(base), reel(dossier)) else {
        return Ok(false);
    };
    if d.parent() != Some(b.as_path()) || !d.join(MARQUE).is_file() {
        return Ok(false);
    }
    let declare = tous_les_albums(albums)?
        .iter()
        .filter_map(|p| crate::portable::racine_declaree(p))
        .filter_map(|r| reel(&r))
        .any(|r| r.starts_with(&d) || d.starts_with(&r));
    if declare {
        adopter(&d);
        return Ok(false);
    }
    effacer_copies(&d)?;
    Ok(true)
}

/// Le dossier de copies que supprimer l'album `album` rend inutile, ou `None`
/// s'il faut le garder.
///
/// La confirmation et l'effacement lisent tous deux cette réponse. Elle n'est
/// jamais autre chose qu'un enfant direct de `base`, donc jamais un dossier
/// que la personne a choisi ailleurs ; et un autre album qui y puise, ou dont
/// on ne sait pas où sont les photos, suffit à le garder.
pub fn copies_de(base: &Path, albums: &Path, album: &Path) -> Option<PathBuf> {
    let reel = |p: &Path| fs::canonicalize(p).ok();
    let base = reel(base)?;
    let album = reel(album)?;
    let d = reel(&racine_de(&album)?)?;
    if d.parent() != Some(base.as_path()) || !d.is_dir() {
        return None;
    }
    let sert_ailleurs = tous_les_albums(albums)
        .ok()?
        .iter()
        .filter(|p| reel(p).as_ref() != Some(&album))
        .any(|p| match racine_de(p) {
            None => true,
            // Un dossier de photos qui n'existe plus ne sert à personne ici.
            Some(r) => reel(&r).is_some_and(|r| r.starts_with(&d) || d.starts_with(&r)),
        });
    (!sert_ailleurs).then_some(d)
}

/// Combien d'autres albums sont rangés dans le dossier de `album`. L'app
/// Fichiers permet de glisser un album dans un autre, et la liste ne montre
/// alors que celui du dessus. Un dossier lié ne compte pas : effacer celui du
/// dessus ôte le lien, jamais l'album qu'il désigne. Un vrai dossier compte
/// toujours, même si son `album.json` est un lien ou n'est plus qu'une copie de
/// secours : le reste de l'album partirait avec lui.
pub fn albums_dedans(album: &Path) -> io::Result<usize> {
    Ok(tous_les_albums(album)?
        .iter()
        .filter(|p| p.as_path() != album && !passe_par_un_lien(album, p))
        .count())
}

/// Vrai si l'un des dossiers entre `album` (exclu) et `dedans` (compris) est un
/// lien symbolique.
fn passe_par_un_lien(album: &Path, dedans: &Path) -> bool {
    let lien = |p: &Path| p.symlink_metadata().is_ok_and(|m| m.is_symlink());
    dedans.ancestors().take_while(|p| *p != album).any(lien)
}

/// Efface l'album `album`, et ses copies de photos si plus rien n'y puise
/// ([`copies_de`]). Rend le dossier dont les copies sont parties avec lui. Un
/// fichier que la personne y a déposé reste, et le dossier avec.
///
/// Les copies reprennent leur [`MARQUE`] avant que l'album parte : un arrêt
/// entre les deux laisse un dossier que [`balayer`] saura ramasser, jamais un
/// album sans ses photos.
///
/// Refuse, sans rien ôter, tant qu'un autre album est rangé dans son dossier
/// ([`albums_dedans`]) : il partirait avec lui.
pub fn supprimer(base: &Path, albums: &Path, album: &Path) -> io::Result<Option<PathBuf>> {
    let dedans = albums_dedans(album)?;
    if dedans > 0 {
        return Err(io::Error::other(format!(
            "{dedans} autre(s) album(s) dans son dossier"
        )));
    }
    let copies = copies_de(base, albums, album);
    if let Some(d) = &copies {
        fs::write(d.join(MARQUE), b"")?;
    }
    if let Err(e) = fs::remove_dir_all(album) {
        if album.join("album.json").is_file() {
            if let Some(d) = &copies {
                adopter(d);
            }
        }
        return Err(e);
    }
    if let Some(d) = &copies {
        // L'album est parti : la suppression a eu lieu. La marque reste, et le
        // prochain balayage reprend les copies.
        if let Err(e) = effacer_copies(d) {
            crate::log::line(&format!("copies de photos à reprendre : {e}"));
        }
    }
    Ok(copies)
}

/// [`abandonner`] tous les dossiers que des choix sans suite ont laissés.
pub fn balayer(base: &Path, albums: &Path) {
    for e in fs::read_dir(base)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
    {
        if let Err(err) = abandonner(base, albums, &e.path()) {
            crate::log::line(&format!("photos sans album : {err}"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(target_vendor = "apple")]
    const HEIC: &[u8] = include_bytes!("../tests/fixtures/heic/iphone-orientation-6.heic");

    struct Bac(PathBuf);
    impl Bac {
        fn neuf(nom: &str) -> Self {
            let d = std::env::temp_dir()
                .join(format!("booklibre-arrivage-{nom}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&d);
            fs::create_dir_all(d.join("attente")).unwrap();
            fs::create_dir_all(d.join("Albums")).unwrap();
            Bac(d)
        }
        fn photos(&self) -> PathBuf {
            self.0.join("Photos")
        }
        fn albums(&self) -> PathBuf {
            self.0.join("Albums")
        }
        fn arrive(&self, i: usize, nom: &str, octets: &[u8]) -> Arrivee {
            let chemin = self.0.join("attente").join(format!("{i}"));
            fs::write(&chemin, octets).unwrap();
            Arrivee {
                chemin,
                nom: nom.into(),
            }
        }
    }
    impl Drop for Bac {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    /// Supprimer un album n'emporte ses copies que si rien d'autre n'y puise.
    #[test]
    fn les_copies_ne_partent_qu_avec_leur_dernier_album() {
        let b = Bac::neuf("copies");
        let copies = b.photos().join("2024-07");
        fs::create_dir_all(&copies).unwrap();
        let album = |nom: &str, racine: Option<&Path>| {
            let d = b.albums().join(nom);
            fs::create_dir_all(&d).unwrap();
            let corps = match racine {
                Some(r) => serde_json::json!({ "root": r }),
                None => serde_json::json!({}),
            };
            fs::write(d.join("album.json"), corps.to_string()).unwrap();
            d
        };
        let un = album("un", Some(&copies));
        let attendu = fs::canonicalize(&copies).unwrap();
        let copies_de = |a: &Path| super::copies_de(&b.photos(), &b.albums(), a);
        assert_eq!(copies_de(&un), Some(attendu.clone()));

        let deux = album("deux", Some(&copies));
        assert_eq!(copies_de(&un), None, "un autre album y puise");
        fs::remove_dir_all(&deux).unwrap();

        let muet = album("muet", None);
        assert_eq!(copies_de(&un), None, "un album qui ne dit pas ses photos");
        fs::remove_dir_all(&muet).unwrap();

        // Ailleurs que dans `Photos`, ou `Photos` lui-même : jamais.
        let ailleurs = b.0.join("a-moi");
        fs::create_dir_all(&ailleurs).unwrap();
        fs::remove_dir_all(&un).unwrap();
        assert_eq!(copies_de(&album("trois", Some(&ailleurs))), None);
        fs::remove_dir_all(b.albums().join("trois")).unwrap();
        assert_eq!(copies_de(&album("quatre", Some(&b.photos()))), None);
        fs::remove_dir_all(b.albums().join("quatre")).unwrap();
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&ailleurs, b.photos().join("lien")).unwrap();
            let lie = album("cinq", Some(&b.photos().join("lien")));
            assert_eq!(copies_de(&lie), None, "un lien qui sort de Photos");
        }
    }

    /// L'album part avec ses copies, sauf si un autre y puise : elles restent
    /// alors entières, sans marque, donc hors d'atteinte du balayage.
    #[test]
    fn supprimer_emporte_les_copies_seulement_avec_le_dernier_album() {
        let b = Bac::neuf("supprimer");
        let copies = b.photos().join("2024-07");
        fs::create_dir_all(&copies).unwrap();
        fs::write(copies.join("0001-a.jpg"), b"a").unwrap();
        noter_copies(&copies, [("0001-a.jpg", 1)]).unwrap();
        for nom in ["un", "deux"] {
            let d = b.albums().join(nom);
            fs::create_dir_all(&d).unwrap();
            let corps = serde_json::json!({ "root": copies });
            fs::write(d.join("album.json"), corps.to_string()).unwrap();
        }
        let supprimer =
            |nom: &str| super::supprimer(&b.photos(), &b.albums(), &b.albums().join(nom)).unwrap();

        assert_eq!(supprimer("un"), None);
        assert!(!b.albums().join("un").exists());
        assert!(copies.join("0001-a.jpg").is_file());
        balayer(&b.photos(), &b.albums());
        assert!(copies.join("0001-a.jpg").is_file(), "« deux » y puise");

        assert!(supprimer("deux").is_some());
        assert!(!copies.exists());
        assert!(b.photos().is_dir());
    }

    /// Un album glissé dans un autre par l'app Fichiers ne se voit pas dans la
    /// liste : il ne part pas sans qu'on l'ait dit.
    #[test]
    fn un_album_qui_en_contient_un_autre_ne_se_supprime_pas() {
        let b = Bac::neuf("imbrique");
        let copies = b.photos().join("2024-07");
        fs::create_dir_all(&copies).unwrap();
        fs::write(copies.join("0001-a.jpg"), b"a").unwrap();
        noter_copies(&copies, [("0001-a.jpg", 1)]).unwrap();
        let dessus = b.albums().join("un");
        let dedans = dessus.join("rangés/deux");
        fs::create_dir_all(&dedans).unwrap();
        let corps = serde_json::json!({ "root": copies }).to_string();
        fs::write(dessus.join("album.json"), &corps).unwrap();
        fs::write(dedans.join("album.json"), &corps).unwrap();
        let mesure = || crate::accueil::effacement(&b.photos(), &b.albums(), &dessus).unwrap();

        assert_eq!(mesure().dedans, 1);
        assert!(supprimer(&b.photos(), &b.albums(), &dessus).is_err());
        assert!(dessus.join("album.json").is_file());
        assert!(dedans.join("album.json").is_file());
        assert!(copies.join("0001-a.jpg").is_file());
        assert!(!copies.join(MARQUE).exists(), "rien n'a commencé");

        fs::rename(&dedans, b.albums().join("deux")).unwrap();
        assert_eq!(mesure().dedans, 0);
        assert!(supprimer(&b.photos(), &b.albums(), &dessus).is_ok());
        assert!(!dessus.exists());
        assert!(b.albums().join("deux/album.json").is_file());
    }

    /// Un lien vers un autre album n'est pas un album rangé là : la
    /// suppression passe, ôte le lien, et laisse l'album qu'il désigne.
    #[cfg(unix)]
    #[test]
    fn un_lien_vers_un_autre_album_ne_retient_pas_la_suppression() {
        let b = Bac::neuf("lien-voisin");
        let corps = serde_json::json!({ "root": b.photos().join("rien") }).to_string();
        let (un, deux) = (b.albums().join("un"), b.albums().join("deux"));
        for d in [&un, &deux] {
            fs::create_dir_all(d).unwrap();
            fs::write(d.join("album.json"), &corps).unwrap();
        }
        std::os::unix::fs::symlink(&deux, un.join("voisin")).unwrap();

        assert_eq!(albums_dedans(&un).unwrap(), 0);
        supprimer(&b.photos(), &b.albums(), &un).unwrap();
        assert!(!un.exists());
        assert_eq!(fs::read_to_string(deux.join("album.json")).unwrap(), corps);
    }

    /// Un vrai dossier dont l'`album.json` est un lien, même cassé, ou n'est plus
    /// que sa copie de secours, porte encore un album : il retient la
    /// suppression.
    #[cfg(unix)]
    #[test]
    fn un_album_abime_ou_lie_retient_la_suppression() {
        for cas in ["lie", "casse", "secours"] {
            let b = Bac::neuf(&format!("abime-{cas}"));
            let (un, dedans) = (b.albums().join("un"), b.albums().join("un/dedans"));
            fs::create_dir_all(&dedans).unwrap();
            fs::write(un.join("album.json"), "{}").unwrap();
            fs::write(dedans.join("curation.json"), "{}").unwrap();
            let ailleurs = b.photos().join("ailleurs.json");
            fs::create_dir_all(b.photos()).unwrap();
            if cas == "lie" {
                fs::write(&ailleurs, "{}").unwrap();
            }
            if cas == "secours" {
                fs::write(dedans.join("album.json.bak"), "{}").unwrap();
            } else {
                std::os::unix::fs::symlink(&ailleurs, dedans.join("album.json")).unwrap();
            }

            assert_eq!(albums_dedans(&un).unwrap(), 1, "{cas}");
            assert!(supprimer(&b.photos(), &b.albums(), &un).is_err(), "{cas}");
            assert!(dedans.join("curation.json").is_file(), "{cas}");
        }
    }

    /// Un sous-dossier illisible peut cacher un album : ni l'annonce ni la
    /// suppression ne font comme s'il était vide. En `0444`, il se liste sans
    /// se laisser traverser.
    #[cfg(unix)]
    #[test]
    fn un_sous_dossier_illisible_arrete_la_suppression() {
        use std::os::unix::fs::PermissionsExt;
        for mode in [0o000, 0o111, 0o444] {
            let b = Bac::neuf(&format!("illisible-dedans-{mode:o}"));
            let un = b.albums().join("un");
            let ferme = un.join("ferme");
            fs::create_dir_all(&ferme).unwrap();
            for f in ["album.json", "curation.json", "ferme/album.json"] {
                fs::write(un.join(f), "{}").unwrap();
            }
            fs::set_permissions(&ferme, fs::Permissions::from_mode(mode)).unwrap();
            // Root lit tout : rien à prouver sous ce compte.
            let mure =
                fs::read_dir(&ferme).is_err() || fs::metadata(ferme.join("album.json")).is_err();
            let annonce = crate::accueil::effacement(&b.photos(), &b.albums(), &un);
            let ote = supprimer(&b.photos(), &b.albums(), &un);
            if un.exists() {
                fs::set_permissions(&ferme, fs::Permissions::from_mode(0o755)).unwrap();
            }
            if mure {
                assert!(annonce.is_err(), "{mode:o}");
                assert!(ote.is_err(), "{mode:o}");
                for f in ["album.json", "curation.json", "ferme/album.json"] {
                    assert!(un.join(f).is_file(), "{mode:o} : {f}");
                }
            }
        }
    }

    /// Ce que la personne a déposé dans le dossier par l'app Fichiers reste,
    /// à la suppression comme au balayage, et n'est pas annoncé.
    #[test]
    fn un_fichier_de_la_personne_ne_part_jamais() {
        let b = Bac::neuf("a-elle");
        for par_balayage in [false, true] {
            let d = b.photos().join("2024-07");
            fs::create_dir_all(d.join("a-moi")).unwrap();
            fs::write(d.join("0001-a.jpg"), b"a").unwrap();
            fs::write(b.photos().join("voisine.jpg"), b"x").unwrap();
            let taille_dossier = fs::metadata(d.join("a-moi")).unwrap().len();
            let liste = [
                ("0001-a.jpg", 1),
                ("../voisine.jpg", 1),
                ("a-moi", taille_dossier),
            ];
            noter_copies(&d, liste).unwrap();
            let a_elle = [
                "2024-07-14.jpg",
                "20240714-plage.jpg",
                "0005-x.jpg",
                "notes.pdf",
                "0002-notes.pdf",
                "vacances.jpg",
                "a-moi/0001-b.jpg",
            ];
            for f in a_elle {
                fs::write(d.join(f), b"x").unwrap();
            }
            let album = b.albums().join("un");
            fs::create_dir_all(&album).unwrap();
            let corps = serde_json::json!({ "root": d });
            fs::write(album.join("album.json"), corps.to_string()).unwrap();
            let e = crate::accueil::effacement(&b.photos(), &b.albums(), &album).unwrap();
            assert_eq!(e.copies, 1);
            if par_balayage {
                fs::remove_dir_all(&album).unwrap();
                fs::write(d.join(MARQUE), b"").unwrap();
                balayer(&b.photos(), &b.albums());
            } else {
                super::supprimer(&b.photos(), &b.albums(), &album).unwrap();
            }
            assert!(!d.join("0001-a.jpg").exists());
            for f in a_elle {
                assert!(d.join(f).is_file(), "{f}");
            }
            assert!(b.photos().join("voisine.jpg").is_file());
            assert!(!d.join(MARQUE).exists() && !d.join(LISTE).exists());
        }
    }

    /// Du choix à la suppression : les copies partent, une photo datée déposée
    /// à côté reste, et un dossier sans liste ne perd rien.
    #[test]
    fn les_copies_rangees_partent_et_elles_seules() {
        let b = Bac::neuf("liste");
        for avec_liste in [true, false] {
            let v = [
                b.arrive(0, "a.jpg", &jpeg("2019:06:08 10:00:00")),
                b.arrive(1, "b.jpg", &jpeg("2019:06:09 10:00:00")),
            ];
            let d = ranger(&b.photos(), &v, vec![], Langue::Fr)
                .unwrap()
                .0
                .unwrap()
                .dossier;
            adopter(&d);
            if !avec_liste {
                fs::remove_file(d.join(LISTE)).unwrap();
            }
            fs::write(d.join("2019-06-14.jpg"), b"x").unwrap();
            let album = b.albums().join("un");
            fs::create_dir_all(&album).unwrap();
            crate::portable::ecrire_lieu(&album, "id", &d).unwrap();
            super::supprimer(&b.photos(), &b.albums(), &album).unwrap();
            let attendu: &[&str] = if avec_liste {
                &["2019-06-14.jpg"]
            } else {
                &["0001-a.jpg", "0002-b.jpg", "2019-06-14.jpg"]
            };
            assert_eq!(noms(&d), attendu);
        }
    }

    /// Une photo de la personne qui porte le nom d'une copie n'en est pas une :
    /// ni celle qui en remplace une, ni celle qui prend la place d'une copie
    /// jamais arrivée.
    #[test]
    fn un_fichier_au_nom_d_une_copie_reste() {
        let b = Bac::neuf("remplacee");
        let mut v = vec![
            b.arrive(0, "a.jpg", &jpeg("2019:06:08 10:00:00")),
            b.arrive(1, "b.jpg", &jpeg("2019:06:09 10:00:00")),
            b.arrive(2, "c.jpg", b"c"),
        ];
        fs::remove_file(&v[2].chemin).unwrap();
        v[2].nom = "absent.jpg".into();
        let (r, echecs) = ranger(&b.photos(), &v, vec![], Langue::Fr).unwrap();
        let d = r.unwrap().dossier;
        assert_eq!(echecs.len(), 1);
        assert_eq!(copies_rangees(&d).len(), 2);
        fs::write(d.join("0001-a.jpg"), b"retouche").unwrap();
        fs::write(d.join("0003-absent.jpg"), b"x").unwrap();
        assert_eq!(copies_rangees(&d), [d.join("0002-b.jpg")]);
        fs::write(d.join("recue.jpg"), b"123").unwrap();
        ajouter_copies(&d, &[("recue.jpg".into(), 3)]).unwrap();
        assert_eq!(
            copies_rangees(&d),
            [d.join("0002-b.jpg"), d.join("recue.jpg")]
        );
        fs::remove_file(d.join("recue.jpg")).unwrap();
        effacer_copies(&d).unwrap();
        assert_eq!(noms(&d), ["0001-a.jpg", "0003-absent.jpg"]);
    }

    /// Un album rangé dans un sous-dossier d'`Albums` puise aussi, et un
    /// `lieu.json` venu d'un autre album ne désigne aucune copie.
    #[test]
    fn un_album_en_sous_dossier_garde_ses_photos() {
        let b = Bac::neuf("profond");
        let d = b.photos().join("2024-07");
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("0001-a.jpg"), b"a").unwrap();
        noter_copies(&d, [("0001-a.jpg", 1)]).unwrap();
        let (un, y) = (b.albums().join("un"), b.albums().join("rangement/y"));
        for a in [&un, &y] {
            fs::create_dir_all(a).unwrap();
            fs::write(a.join("album.json"), r#"{"album_id":"id"}"#).unwrap();
            crate::portable::ecrire_lieu(a, "id", &d).unwrap();
        }
        assert_eq!(
            super::supprimer(&b.photos(), &b.albums(), &un).unwrap(),
            None
        );
        fs::write(d.join(MARQUE), b"").unwrap();
        balayer(&b.photos(), &b.albums());
        assert!(d.join("0001-a.jpg").is_file());
        assert!(copies_de(&b.photos(), &b.albums(), &y).is_some());
        crate::portable::ecrire_lieu(&y, "un-autre", &d).unwrap();
        assert_eq!(copies_de(&b.photos(), &b.albums(), &y), None);
    }

    fn noms(d: &Path) -> Vec<String> {
        crate::scan::scan(d)
            .images
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect()
    }

    fn jpeg(date: &str) -> Vec<u8> {
        use crate::meta::fixture::{jpeg_avec_exif, Ifd, Val};
        jpeg_avec_exif(&[(Ifd::Exif, 0x9003, Val::Ascii(date.into()))])
    }

    fn j(a: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(a, m, d).unwrap()
    }

    /// Le cœur de i3 : le HEIC d'un iPhone arrive à l'octet, et le moteur lit
    /// sa date dans le fichier rangé. Ailleurs que chez Apple, `scan` écarte
    /// le HEIC, donc ce module aussi.
    #[cfg(target_vendor = "apple")]
    #[test]
    fn un_heic_arrive_a_l_octet_et_garde_sa_date() {
        let b = Bac::neuf("heic");
        let a = b.arrive(0, "IMG_4021.HEIC", HEIC);
        let (r, echecs) = ranger(&b.photos(), &[a], vec![], Langue::Fr).unwrap();
        let r = r.unwrap();
        assert!(echecs.is_empty());
        assert_eq!(r.dossier, b.photos().join("2024-07"));
        let f = r.dossier.join("0001-IMG_4021.HEIC");
        assert_eq!(fs::read(&f).unwrap(), HEIC);
        let m = crate::meta::read(&f);
        assert!(m.taken_reliable);
        assert_eq!(
            m.taken,
            chrono::NaiveDateTime::parse_from_str("2024-07-14 18:42:07", "%Y-%m-%d %H:%M:%S")
                .unwrap()
        );
        assert_eq!((r.photos, r.datees), (1, 1));
        assert_eq!(r.titre.as_deref(), Some("Juillet 2024"));
        assert_eq!(r.periode.as_deref(), Some("juillet 2024"));
    }

    /// Dix ans d'iPhone rendent plusieurs `IMG_0001` : chacune garde sa place,
    /// et l'ordre est celui du choix.
    #[test]
    fn les_noms_qui_se_repetent_ne_s_ecrasent_pas() {
        let b = Bac::neuf("noms");
        let v = [
            b.arrive(0, "IMG_0001.JPG", &jpeg("2019:06:08 10:00:00")),
            b.arrive(1, "IMG_0001.JPG", &jpeg("2019:06:02 10:00:00")),
        ];
        let r = ranger(&b.photos(), &v, vec![], Langue::Fr)
            .unwrap()
            .0
            .unwrap();
        assert_eq!(noms(&r.dossier), ["0001-IMG_0001.JPG", "0002-IMG_0001.JPG"]);
        assert!(!v[0].chemin.exists(), "déplacée, pas copiée");
    }

    /// Un second choix du même mois est un second dossier : le premier album
    /// ne reçoit pas les photos du suivant.
    #[test]
    fn un_dossier_pris_n_est_jamais_repris() {
        let b = Bac::neuf("pris");
        for attendu in ["2019-06", "2019-06-2", "2019-06-3"] {
            let a = b.arrive(0, "a.jpg", &jpeg("2019:06:08 10:00:00"));
            let r = ranger(&b.photos(), &[a], vec![], Langue::Fr)
                .unwrap()
                .0
                .unwrap();
            assert_eq!(r.dossier, b.photos().join(attendu));
        }
    }

    /// Une photo que le moteur ne lira pas, ou disparue de l'attente, est
    /// nommée ; les autres passent. Aucune : pas de dossier vide.
    #[test]
    fn un_echec_se_nomme_et_n_arrete_rien() {
        let b = Bac::neuf("echecs");
        let perdue = Arrivee {
            chemin: b.0.join("attente/perdue"),
            nom: "perdue.jpg".into(),
        };
        let v = [
            b.arrive(0, "anim.webp", b"RIFF"),
            perdue.clone(),
            b.arrive(2, "bonne.jpg", &jpeg("2019:06:08 10:00:00")),
        ];
        let avant = vec![Echec {
            nom: "nuage.heic".into(),
            motif: "réseau".into(),
        }];
        let (r, echecs) = ranger(&b.photos(), &v, avant, Langue::Fr).unwrap();
        assert_eq!(r.unwrap().photos, 1);
        let n: Vec<_> = echecs.iter().map(|e| e.nom.as_str()).collect();
        assert_eq!(n, ["nuage.heic", "anim.webp", "perdue.jpg"]);
        assert_eq!(echecs[1].motif, FORMAT_NON_LU);

        let (r, _) = ranger(&b.0.join("Vide"), &[perdue], vec![], Langue::Fr).unwrap();
        assert!(r.is_none());
        assert_eq!(fs::read_dir(b.0.join("Vide")).unwrap().count(), 0);
    }

    /// Sans date sûre, aucun titre inventé depuis la date du fichier.
    #[test]
    fn sans_date_pas_de_titre() {
        let b = Bac::neuf("sans-date");
        let a = b.arrive(0, "capture.png", b"\x89PNG");
        let r = ranger(&b.photos(), &[a], vec![], Langue::Fr)
            .unwrap()
            .0
            .unwrap();
        assert_eq!((r.titre, r.periode, r.datees), (None, None, 0));
        assert_eq!(r.dossier, b.photos().join("photos"));
    }

    #[test]
    fn la_periode_se_dit_dans_les_deux_langues() {
        let p = |a, b, l| periode(a, b, l);
        assert_eq!(p(j(2019, 6, 1), j(2019, 6, 30), Langue::Fr), "juin 2019");
        assert_eq!(
            p(j(2019, 6, 1), j(2019, 8, 3), Langue::Fr),
            "juin \u{2013} août 2019"
        );
        assert_eq!(
            p(j(2019, 12, 30), j(2020, 1, 2), Langue::En),
            "December 2019 \u{2013} January 2020"
        );
        assert_eq!(majuscule("août 2019"), "Août 2019");
    }

    #[test]
    fn un_nom_trop_long_garde_son_extension() {
        let b = Bac::neuf("long");
        let nom = format!("{}.jpg", "é".repeat(300));
        let a = b.arrive(0, &nom, &jpeg("2019:06:08 10:00:00"));
        let r = ranger(&b.photos(), &[a], vec![], Langue::Fr).unwrap().0;
        let n = noms(&r.unwrap().dossier).remove(0);
        assert!(n.len() <= 255 && n.ends_with("é.jpg"), "{n}");
        // L'import de Photos sur Mac, qui partage cette règle, ne coupe rien.
        assert!(nom_de_fichier(0, &nom).ends_with(&nom));
    }

    /// Un choix sans suite s'efface ; un dossier composé, un dossier posé par
    /// la personne et un dossier d'ailleurs, jamais.
    #[test]
    fn seul_un_choix_sans_suite_s_efface() {
        let b = Bac::neuf("abandon");
        let un = || {
            let a = b.arrive(0, "a.jpg", &jpeg("2019:06:08 10:00:00"));
            ranger(&b.photos(), &[a], vec![], Langue::Fr)
                .unwrap()
                .0
                .unwrap()
                .dossier
        };
        let (sans_suite, compose, declare) = (un(), un(), un());
        adopter(&compose);
        let album = b.albums().join("x");
        fs::create_dir_all(&album).unwrap();
        crate::portable::ecrire_lieu(&album, "id", &declare).unwrap();
        let a_la_main = b.photos().join("Vacances");
        fs::create_dir_all(&a_la_main).unwrap();
        let ailleurs = b.0.join("ailleurs");
        fs::create_dir_all(&ailleurs).unwrap();
        fs::write(ailleurs.join(MARQUE), b"").unwrap();

        assert!(!abandonner(&b.photos(), &b.albums(), &ailleurs).unwrap());
        assert!(!abandonner(&b.photos(), &b.albums(), &b.photos().join("../ailleurs")).unwrap());
        assert!(!abandonner(&b.photos(), &b.albums(), &b.photos()).unwrap());
        balayer(&b.photos(), &b.albums());
        assert!(!sans_suite.exists());
        for d in [&compose, &declare, &a_la_main, &ailleurs] {
            assert!(d.exists(), "{d:?}");
        }
    }
}
