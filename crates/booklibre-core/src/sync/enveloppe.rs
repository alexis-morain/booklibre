//! L'album tel qu'il voyage.
//!
//! `{schema, refs, album}` : l'`album.json` sans ce qui est propre à une
//! machine (`root`) ni ce qui est propre à un partage (`apercu`), et les
//! empreintes de ses photos. Les photos mises de côté (`curation.json`) et les
//! fichiers de police ne voyagent pas.

use super::{local, Erreur, Res};
use crate::model::{Album, SCHEMA};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

/// Les photos que les pages et la couverture montrent.
pub(super) fn montrees(a: &Album) -> BTreeSet<String> {
    let mut s = BTreeSet::new();
    let mut copie = a.clone();
    copie.reglages.clear();
    copie.photos.clear();
    renommer(&mut copie, &mut |src| {
        s.insert(src.to_string());
        None
    });
    s
}

/// Les photos qui voyagent : les montrées, et celles qui portent un réglage.
pub(super) fn citees(a: &Album) -> BTreeSet<String> {
    let mut s = montrees(a);
    s.extend(a.reglages.keys().cloned());
    s
}

/// Passe sur chaque nom de photo de l'album, et remplace ceux pour lesquels
/// `f` en rend un autre. La même liste que
/// [`crate::portable::photos_citees`] moins `curation.json` : un test les
/// compare.
pub(super) fn renommer(a: &mut Album, f: &mut dyn FnMut(&str) -> Option<String>) {
    let mut un = |src: &mut String| {
        if !src.is_empty() {
            if let Some(n) = f(src) {
                *src = n;
            }
        }
    };
    for sl in a.spreads.iter_mut().flat_map(|sp| &mut sp.slots) {
        un(&mut sl.src);
    }
    if let Some(c) = &mut a.cover {
        if let Some(p) = &mut c.photo {
            un(&mut p.src);
        }
        if let Some(q) = &mut c.back_photo {
            un(&mut q.photo.src);
        }
    }
    a.reglages = std::mem::take(&mut a.reglages)
        .into_iter()
        .map(|(mut k, v)| {
            un(&mut k);
            (k, v)
        })
        .collect();
    a.photos = std::mem::take(&mut a.photos)
        .into_iter()
        .map(|(mut k, v)| {
            un(&mut k);
            (k, v)
        })
        .collect();
}

pub struct Enveloppe {
    pub corps: Value,
    /// L'empreinte du contenu : deux albums qui disent la même chose l'ont
    /// égale, quel que soit l'appareil. Le nom d'une photo n'y compte pas : il
    /// change quand il est déjà pris à l'arrivée.
    pub empreinte: String,
    /// Photo → empreinte, pour ce que l'album cite.
    pub photos: BTreeMap<String, String>,
}

/// Prépare l'album. Une photo montrée sans empreinte arrête tout : l'album
/// arriverait avec un trou que personne n'a vu.
pub fn preparer(album: &Album) -> Res<Enveloppe> {
    let mut a = album.clone();
    a.root = String::new();
    a.apercu = None;
    // Un nom écrit sous Windows se lit partout.
    if cfg!(windows) {
        renommer(&mut a, &mut |s| {
            s.contains('\\').then(|| s.replace('\\', "/"))
        });
    }
    let montrees = montrees(&a);
    let citees = citees(&a);
    a.photos.retain(|src, _| citees.contains(src));
    let sans: Vec<String> = montrees
        .into_iter()
        .filter(|s| !a.photos.contains_key(s))
        .collect();
    if !sans.is_empty() {
        return Err(Erreur::PhotosIntrouvables(sans));
    }
    let v = serde_json::to_value(&a).map_err(local)?;
    if let Some(t) = texte_refuse(&v) {
        return Err(Erreur::TexteRefuse(t));
    }
    let refs: BTreeSet<&String> = a.photos.values().collect();
    let corps = json!({ "schema": a.version, "refs": refs, "album": v });
    Ok(Enveloppe {
        empreinte: empreinte(&a)?,
        photos: a.photos,
        corps,
    })
}

/// L'empreinte de l'album où chaque photo porte, au lieu de son nom, celle de
/// ses octets et son rang parmi ses copies conformes.
fn empreinte(a: &Album) -> Res<String> {
    let mut noms: BTreeMap<String, String> = BTreeMap::new();
    let mut copies: BTreeMap<&String, usize> = BTreeMap::new();
    let mut neutre = a.clone();
    renommer(&mut neutre, &mut |src| {
        if let Some(n) = noms.get(src) {
            return Some(n.clone());
        }
        let sha = a.photos.get(src)?;
        let rang = copies.entry(sha).or_default();
        *rang += 1;
        let n = format!("{sha}#{rang}");
        noms.insert(src.to_string(), n.clone());
        Some(n)
    });
    let v = serde_json::to_value(&neutre).map_err(local)?;
    Ok(crate::export::hex_sha256(v.to_string().as_bytes()))
}

/// Lit une enveloppe du serveur, sans rien écrire.
pub fn ouvrir(corps: &Value, id: &str) -> Res<Album> {
    let v = &corps["album"];
    let mauvais = |m: &str| Erreur::ReponseDangereuse(m.into());
    if crate::build::refuser_schema_futur(v).is_err() || v["version"].as_u64() > Some(SCHEMA as u64)
    {
        return Err(Erreur::AlbumTropRecent);
    }
    // Le serveur n'accepte que ce schéma, et une migration a besoin d'un
    // dossier : un album plus ancien ne vient pas de lui.
    if v["version"].as_u64() != Some(SCHEMA as u64) {
        return Err(mauvais("schéma de l'album"));
    }
    if v.get("root").is_some() || v.get("apercu").is_some() {
        return Err(mauvais("champ propre à une machine"));
    }
    let a: Album = serde_json::from_value(v.clone()).map_err(|_| mauvais("album illisible"))?;
    if a.album_id != id {
        return Err(mauvais("un autre album"));
    }
    if a.photos
        .values()
        .any(|s| !crate::portable::empreinte_valide(s))
    {
        return Err(mauvais("empreinte de photo"));
    }
    if let Some(s) = montrees(&a).iter().find(|s| !a.photos.contains_key(*s)) {
        return Err(Erreur::PhotosIntrouvables(vec![s.clone()]));
    }
    for p in [&a.police, &a.police_titres].into_iter().flatten() {
        if !fichier_seul(&p.fichier) {
            return Err(mauvais("nom de police"));
        }
    }
    Ok(a)
}

fn fichier_seul(n: &str) -> bool {
    !n.is_empty() && !n.contains(['/', '\\', ':']) && !n.starts_with('.')
}

/// Le premier texte de l'album que le serveur prendrait pour l'adresse d'un
/// fichier. Sa règle, recopiée : la dire ici permet de montrer lequel.
fn texte_refuse(v: &Value) -> Option<String> {
    let refuse = |s: &str| {
        let b = s.as_bytes();
        s.starts_with(['/', '\\'])
            || s.contains("/Users/")
            || s.contains("/home/")
            || s.contains(":\\")
            || (b.len() > 2
                && b[0].is_ascii_alphabetic()
                && b[1] == b':'
                && matches!(b[2], b'/' | b'\\'))
    };
    match v {
        Value::String(s) => refuse(s).then(|| s.clone()),
        Value::Array(l) => l.iter().find_map(texte_refuse),
        Value::Object(o) => o.iter().find_map(|(k, v)| {
            if refuse(k) {
                Some(k.clone())
            } else {
                texte_refuse(v)
            }
        }),
        _ => None,
    }
}
