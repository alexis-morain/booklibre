//! L'album tel qu'il voyage.
//!
//! `{schema, refs, album}` : l'`album.json` sans ce qui est propre à une
//! machine (`root`) ni ce qui est propre à un partage (`apercu`), et les
//! empreintes des photos qu'il montre. Les photos mises de côté
//! (`curation.json`), les réglages d'une photo hors des pages et les fichiers de
//! police ne voyagent pas.

use super::{local, Erreur, Res};
use crate::model::{Album, Police, SCHEMA};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

/// Les photos que les pages et la couverture montrent : les seules qui
/// voyagent. Un réglage peut nommer une photo qu'on ne voit nulle part dans
/// l'album ; s'il l'emmenait, un album reçu ferait partir n'importe quelle
/// image du dossier sans que personne ne l'ait vue.
pub fn montrees(a: &Album) -> BTreeSet<String> {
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

/// Retire ce qui parle d'une photo que l'album ne montre pas.
fn sans_hors_page(a: &mut Album) -> BTreeSet<String> {
    let montrees = montrees(a);
    a.reglages.retain(|src, _| montrees.contains(src));
    a.photos.retain(|src, _| montrees.contains(src));
    montrees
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
    let sans: Vec<String> = sans_hors_page(&mut a)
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
    let mut a: Album = serde_json::from_value(v.clone()).map_err(|_| mauvais("album illisible"))?;
    if a.album_id != id {
        return Err(mauvais("un autre album"));
    }
    if a.photos
        .values()
        .any(|s| !crate::portable::empreinte_valide(s))
    {
        return Err(mauvais("empreinte de photo"));
    }
    // Écarté sans refus : une version d'avant cette règle en portait.
    // Le nom d'une photo citée sans empreinte n'a pas été vérifié : il ne se
    // montre pas.
    if sans_hors_page(&mut a)
        .iter()
        .any(|s| !a.photos.contains_key(s))
    {
        return Err(mauvais("photo sans empreinte"));
    }
    if polices(&a).iter().any(|(p, livre)| {
        let bonne = if *livre {
            [crate::font::POLICE_TTF, crate::font::POLICE_OTF].contains(&p.fichier.as_str())
        } else {
            crate::font::fichier_objet_valide(&p.fichier)
        };
        !bonne
    }) {
        return Err(mauvais("nom de police"));
    }
    Ok(a)
}

/// Les polices que l'album nomme ; `true` pour celle du livre, qui a ses deux
/// noms à elle.
pub(super) fn polices(album: &Album) -> Vec<(Police, bool)> {
    let mut toutes: Vec<(Police, bool)> = album.police.iter().map(|p| (p.clone(), true)).collect();
    // Les titres, les objets, la quatrième : par le JSON, pour n'en oublier
    // aucune.
    if let Ok(mut v) = serde_json::to_value(album) {
        if let Some(o) = v.as_object_mut() {
            o.remove("police");
        }
        chercher_polices(&v, &mut toutes);
    }
    toutes
}

fn chercher_polices(v: &Value, dans: &mut Vec<(Police, bool)>) {
    if let Ok(p) = serde_json::from_value::<Police>(v.clone()) {
        dans.push((p, false));
        return;
    }
    match v {
        Value::Array(l) => l.iter().for_each(|v| chercher_polices(v, dans)),
        Value::Object(o) => o.values().for_each(|v| chercher_polices(v, dans)),
        _ => {}
    }
}

/// Où la personne écrit ; `*`, tout rang d'une liste ou toute clé. La même liste
/// que le serveur (`TEXTES_LIBRES`), à changer des deux côtés, le serveur
/// déployé d'abord.
const LIBRES: [&str; 18] = [
    "title",
    "cover/title",
    "cover/subtitle",
    "cover/back_text",
    "cover/photo/caption",
    "cover/photo/mention",
    "cover/back_photo/photo/caption",
    "cover/back_photo/photo/mention",
    "spreads/*/caption",
    "spreads/*/text",
    "spreads/*/slots/*/caption",
    "spreads/*/slots/*/mention",
    "spreads/*/objets/*/texte",
    "spreads/*/objets/*/reglages/lieux/*/nom",
    "spreads/*/objets/*/reglages/lieux/*/note",
    "spreads/*/objets/*/reglages/ajoutes/*/nom",
    "spreads/*/objets/*/reglages/titre",
    "spreads/*/objets/*/reglages/sous_titre",
];

/// La première valeur de l'album, hors texte de la personne, que le serveur
/// prendrait pour l'adresse d'un fichier. Sa règle, recopiée : la dire ici
/// permet de montrer laquelle.
fn texte_refuse(v: &Value) -> Option<String> {
    chercher_refuse(v, &mut Vec::new())
}

fn chercher_refuse<'a>(v: &'a Value, ou: &mut Vec<&'a str>) -> Option<String> {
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
    let mut entrer = |cle: &'a str, v: &'a Value| {
        ou.push(cle);
        let r = chercher_refuse(v, ou);
        ou.pop();
        r
    };
    match v {
        Value::String(s) => (refuse(s) && !libre(ou)).then(|| s.clone()),
        Value::Array(l) => l.iter().find_map(|v| entrer("*", v)),
        Value::Object(o) => o.iter().find_map(|(k, v)| {
            if refuse(k) {
                Some(k.clone())
            } else {
                entrer(k, v)
            }
        }),
        _ => None,
    }
}

fn libre(ou: &[&str]) -> bool {
    LIBRES.iter().any(|l| {
        let l: Vec<&str> = l.split('/').collect();
        l.len() == ou.len() && l.iter().zip(ou).all(|(l, o)| *l == "*" || l == o)
    })
}
