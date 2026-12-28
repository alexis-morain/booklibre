//! Le client contre un faux serveur, qui tient les règles du vrai : versions
//! conditionnelles, photos réclamées, empreintes vérifiées, versions écartées.

use super::client::*;
use super::coffre::{self, Coffre, Jeton, Session, Trousseau};
use super::moteur::*;
use super::transport::*;
use super::{enveloppe, reel_valide, url_pour, Erreur, Res};
use crate::export::{hex_sha256, sha256_du_fichier};
use crate::model::Album;
use crate::portable::tests::{album_et_photos, base, photo};
use crate::relais::Mode;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

const JETON: &str = "bls1_0123456789abcdefghijklmnop";
const R2: &str =
    "https://c1ff7348bd271fe738eea4467e6d4d88.eu.r2.cloudflarestorage.com/booklibre-sync-sandbox";

#[derive(Default)]
struct Memoire(Mutex<Option<Vec<u8>>>, AtomicBool);

impl Coffre for Memoire {
    fn lire(&self) -> Res<Option<Vec<u8>>> {
        Ok(self.0.lock().unwrap().clone())
    }
    fn poser(&self, v: &[u8]) -> Res<()> {
        if self.1.load(Ordering::Relaxed) {
            return Err(Erreur::Trousseau("fermé".into()));
        }
        *self.0.lock().unwrap() = Some(v.to_vec());
        Ok(())
    }
    fn vider(&self) -> Res<()> {
        *self.0.lock().unwrap() = None;
        Ok(())
    }
}

#[derive(Default)]
struct Rangement {
    photos: BTreeMap<String, Vec<u8>>,
    /// upload_id → (empreinte, taille, octets déposés)
    envois: BTreeMap<String, (String, u64, Option<Vec<u8>>)>,
    /// album → (version en place, enveloppe)
    albums: BTreeMap<String, (u64, Value)>,
    supprimes: BTreeSet<String>,
    versions: BTreeMap<(String, u64), (Value, &'static str)>,
    prochain: u64,
    /// Change quand le compte repart de zéro : les numéros, eux, recommencent.
    ere: u64,
    journal: Vec<String>,
    depots: usize,
    lectures: usize,
}

type Interception = Box<dyn Fn(&str) -> Option<(u16, String)> + Send + Sync>;

#[derive(Default)]
struct Faux {
    r: Mutex<Rangement>,
    /// Couper le réseau au n-ième dépôt ou téléchargement, tant que ce nombre
    /// de coupures n'est pas épuisé.
    coupe_depot: Mutex<Option<(usize, usize)>>,
    coupe_lecture: Mutex<Option<(usize, usize)>>,
    /// Exécuter la prochaine écriture d'album, et perdre sa réponse.
    perdre_ecriture: AtomicBool,
    alterer: AtomicBool,
    intercepter: Mutex<Option<Interception>>,
}

impl Faux {
    fn n(&self) -> std::sync::MutexGuard<'_, Rangement> {
        self.r.lock().unwrap()
    }
    fn intercepte(&self, f: impl Fn(&str) -> Option<(u16, String)> + Send + Sync + 'static) {
        *self.intercepter.lock().unwrap() = Some(Box::new(f));
    }
    fn libre(&self) {
        *self.intercepter.lock().unwrap() = None;
    }
    /// Le compte supprimé, puis recréé avec la même adresse.
    fn compte_neuf(&self) {
        let mut r = self.n();
        *r = Rangement {
            ere: r.ere + 1,
            ..Rangement::default()
        };
    }
    /// Un nom de photo tel qu'un autre système l'aurait envoyé.
    fn renommer(&self, id: &str, de: &str, vers: &str) {
        let mut r = self.n();
        let v = r.albums.get_mut(id).unwrap();
        v.1 = serde_json::from_str(&v.1.to_string().replace(de, vers)).unwrap();
        let (n, e) = v.clone();
        r.versions.insert((id.into(), n), (e, "current"));
    }
    /// Une version écrite par un autre appareil.
    fn autre_appareil(&self, id: &str, f: impl FnOnce(&mut Value)) {
        let mut r = self.n();
        let (v, mut e) = r.albums[id].clone();
        f(&mut e);
        r.versions.get_mut(&(id.into(), v)).unwrap().1 = "replaced";
        r.versions
            .insert((id.into(), v + 1), (e.clone(), "current"));
        r.albums.insert(id.into(), (v + 1, e));
    }
}

fn coupe(c: &Mutex<Option<(usize, usize)>>, n: usize) -> bool {
    let mut c = c.lock().unwrap();
    match *c {
        Some((a, reste)) if n >= a && reste > 0 => {
            *c = Some((a, reste - 1));
            true
        }
        _ => false,
    }
}

impl Rangement {
    fn heure(&self) -> String {
        format!("2026-12-24T10:00:{:02}.000Z", self.ere)
    }
    fn en_place(&self, v: u64) -> Value {
        json!({"version": v, "device_name": "Mac", "platform": "macos", "saved_at": self.heure()})
    }
    fn accepte(&self, e: &Value) -> Result<(), (u16, Value)> {
        let refs: BTreeSet<&str> = e["refs"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap())
            .collect();
        let cles: Vec<&String> = e.as_object().unwrap().keys().collect();
        assert_eq!(cles, ["album", "refs", "schema"], "enveloppe fermée");
        assert_eq!(
            refs.len(),
            e["refs"].as_array().unwrap().len(),
            "refs sans doublon"
        );
        assert_eq!(e["schema"], e["album"]["version"]);
        assert!(e["album"].get("root").is_none() && e["album"].get("apercu").is_none());
        crate::portable::tests::sans_chemin_absolu(&e["album"].to_string());
        for v in e["album"]["photos"]
            .as_object()
            .into_iter()
            .flat_map(|o| o.values())
        {
            assert!(refs.contains(v.as_str().unwrap()), "refs_incomplete");
        }
        let manque: Vec<&str> = refs
            .into_iter()
            .filter(|s| !self.photos.contains_key(*s))
            .collect();
        if manque.is_empty() {
            Ok(())
        } else {
            Err((
                409,
                json!({"error": "photos_manquantes", "missing": manque}),
            ))
        }
    }

    fn numero(&self, id: &str) -> u64 {
        self.versions
            .keys()
            .filter(|(a, _)| a == id)
            .map(|(_, v)| *v)
            .max()
            .unwrap_or(0)
            + 1
    }

    fn traiter(&mut self, d: &Demande) -> (u16, Value) {
        let corps: Value = d
            .corps
            .as_deref()
            .map(|c| serde_json::from_str(c).unwrap())
            .unwrap_or(Value::Null);
        let (chemin, question) = d.chemin.split_once('?').unwrap_or((&d.chemin, ""));
        let m: Vec<&str> = chemin.trim_start_matches("/v1/").split('/').collect();
        if d.jeton
            .is_none_or(|j| j.en_tete() != format!("Bearer {JETON}"))
        {
            return (401, json!({"error": "unauthenticated"}));
        }
        match (d.methode, m.as_slice()) {
            (Methode::Post, ["photos", "begin"]) => {
                let mut places = vec![];
                for p in corps["photos"].as_array().unwrap() {
                    let sha = p["sha256"].as_str().unwrap().to_string();
                    let octets = p["size"].as_u64().unwrap();
                    if self.photos.contains_key(&sha) {
                        places.push(json!({"sha256": sha, "state": "present"}));
                        continue;
                    }
                    // Un envoi en cours est repris.
                    let deja = self
                        .envois
                        .iter()
                        .find(|(_, e)| e.0 == sha && e.1 == octets)
                        .map(|(k, _)| k.clone());
                    let id = deja.unwrap_or_else(|| {
                        self.prochain += 1;
                        format!("{:032x}", self.prochain)
                    });
                    self.envois
                        .entry(id.clone())
                        .or_insert((sha.clone(), octets, None));
                    places.push(json!({
                        "sha256": sha, "state": "upload", "upload_id": id, "url": format!("{R2}/u/c/{id}?X-Amz-Signature=s"),
                        "headers": {"content-length": octets.to_string(), "content-type": "application/octet-stream"},
                        "expires_at": "2026-12-24T10:30:00Z",
                    }));
                }
                (200, json!({"photos": places, "quota": {}}))
            }
            (Methode::Post, ["photos", "commit"]) => {
                let mut res = vec![];
                for id in corps["upload_ids"].as_array().unwrap() {
                    let id = id.as_str().unwrap();
                    let r = match self.envois.get(id).cloned() {
                        None => json!({"upload_id": id, "state": "unknown"}),
                        Some((_, _, None)) => json!({"upload_id": id, "state": "not_uploaded"}),
                        Some((sha, _, Some(o))) => {
                            self.envois.remove(id);
                            if hex_sha256(&o) == sha {
                                self.photos.insert(sha.clone(), o);
                                json!({"upload_id": id, "state": "ready", "sha256": sha})
                            } else {
                                json!({"upload_id": id, "state": "rejected", "reason": "hash_mismatch"})
                            }
                        }
                    };
                    res.push(r);
                }
                (200, json!({"results": res, "quota": {}}))
            }
            (Methode::Post, ["photos", "urls"]) => {
                let (mut urls, mut missing) = (vec![], vec![]);
                for s in corps["sha256"].as_array().unwrap() {
                    let s = s.as_str().unwrap();
                    if self.photos.contains_key(s) {
                        urls.push(json!({"sha256": s, "url": format!("{R2}/a/c/p/{s}?X-Amz-Signature=s")}));
                    } else {
                        missing.push(s);
                    }
                }
                (
                    200,
                    json!({"urls": urls, "missing": missing, "expires_at": ""}),
                )
            }
            (Methode::Get, ["albums"]) => {
                let albums: Vec<Value> = self
                    .albums
                    .iter()
                    .map(|(id, (v, e))| {
                        let mut t = self.en_place(*v);
                        t["album_id"] = json!(id);
                        t["title"] = e["album"]["title"].clone();
                        t
                    })
                    .collect();
                let deleted: Vec<Value> = self
                    .supprimes
                    .iter()
                    .map(|id| json!({"album_id": id, "version": 1, "deleted_at": ""}))
                    .collect();
                (200, json!({"albums": albums, "deleted": deleted}))
            }
            (Methode::Get, ["albums", id]) => {
                let v = question
                    .strip_prefix("version=")
                    .map(|v| v.parse().unwrap())
                    .or(self.albums.get(*id).map(|a| a.0));
                match v.and_then(|v| self.versions.get(&(id.to_string(), v)).map(|x| (v, x))) {
                    None => (404, json!({"error": "not_found"})),
                    Some((v, (e, etat))) => {
                        let mut r = self.en_place(v);
                        r["album_id"] = json!(id);
                        r["state"] = json!(etat);
                        r["kept_until"] = Value::Null;
                        r["envelope"] = e.clone();
                        (200, r)
                    }
                }
            }
            (Methode::Get, ["albums", id, "versions"]) => {
                let versions: Vec<Value> = self
                    .versions
                    .iter()
                    .filter(|((a, _), _)| a == id)
                    .map(|((_, v), (_, etat))| {
                        let mut t = self.en_place(*v);
                        t["state"] = json!(etat);
                        t["kept_until"] = Value::Null;
                        t
                    })
                    .collect();
                (200, json!({"album_id": id, "versions": versions}))
            }
            (Methode::Put, ["albums", id]) => {
                let la = self.albums.get(*id).map(|a| a.0);
                match (d.condition, la) {
                    (Condition::Absent, None) => {}
                    (Condition::Version(_), None) => return (404, json!({"error": "not_found"})),
                    (Condition::Version(n), Some(v)) if n == v => {}
                    (Condition::Aucune, _) => {
                        return (428, json!({"error": "precondition_required"}))
                    }
                    (_, Some(v)) => {
                        return (
                            412,
                            json!({"error": "version_conflict", "current": self.en_place(v)}),
                        )
                    }
                }
                if let Err(e) = self.accepte(&corps) {
                    return e;
                }
                let n = self.numero(id);
                if let Some(v) = la {
                    self.versions.get_mut(&(id.to_string(), v)).unwrap().1 = "replaced";
                }
                self.supprimes.remove(*id);
                self.versions
                    .insert((id.to_string(), n), (corps.clone(), "current"));
                self.albums.insert(id.to_string(), (n, corps));
                (
                    if la.is_none() { 201 } else { 200 },
                    json!({"album_id": id, "version": n, "saved_at": self.heure()}),
                )
            }
            (Methode::Post, ["albums", id, "ecarter"]) => {
                let la = self.albums[*id].0;
                if let Some(v) = corps["version"].as_u64() {
                    if v == la {
                        return (409, json!({"error": "version_is_current"}));
                    }
                    self.versions.get_mut(&(id.to_string(), v)).unwrap().1 = "discarded";
                    return (
                        200,
                        json!({"album_id": id, "version": v, "state": "discarded", "kept_until": ""}),
                    );
                }
                if d.condition != Condition::Version(la) {
                    return (
                        412,
                        json!({"error": "version_conflict", "current": self.en_place(la)}),
                    );
                }
                if let Err(e) = self.accepte(&corps["envelope"]) {
                    return e;
                }
                let n = self.numero(id);
                self.versions.insert(
                    (id.to_string(), n),
                    (corps["envelope"].clone(), "discarded"),
                );
                (
                    201,
                    json!({"album_id": id, "version": n, "state": "discarded", "kept_until": ""}),
                )
            }
            (Methode::Delete, ["session" | "sessions"]) => (204, Value::Null),
            (Methode::Delete, ["albums", id]) => {
                assert_eq!(d.condition, Condition::Version(self.albums[*id].0));
                self.albums.remove(*id);
                self.supprimes.insert(id.to_string());
                (204, Value::Null)
            }
            autre => panic!("route inconnue : {autre:?}"),
        }
    }
}

impl Transport for Faux {
    fn api(&self, d: &Demande, arret: Option<&AtomicBool>) -> Result<(u16, String), Panne> {
        if arret.is_some_and(|a| a.load(Ordering::Relaxed)) {
            return Err(Panne::Arret);
        }
        self.n()
            .journal
            .push(format!("{:?} {}", d.methode, d.chemin));
        if let Some(f) = &*self.intercepter.lock().unwrap() {
            if let Some(r) = f(&d.chemin) {
                return if r.0 == 0 {
                    Err(Panne::Reseau(r.1))
                } else {
                    Ok(r)
                };
            }
        }
        let (s, v) = self.n().traiter(d);
        if d.methode == Methode::Put
            && s < 300
            && self.perdre_ecriture.swap(false, Ordering::Relaxed)
        {
            return Err(Panne::Reseau("réponse perdue".into()));
        }
        Ok((s, v.to_string()))
    }

    fn deposer(&self, d: &Depot, avance: Avance) -> Result<u16, Panne> {
        let n = {
            let mut r = self.n();
            r.depots += 1;
            r.depots
        };
        if !avance(1) {
            return Err(Panne::Arret);
        }
        if coupe(&self.coupe_depot, n) {
            return Err(Panne::Reseau("coupé".into()));
        }
        let o = d.contenu.to_vec();
        assert_eq!(d.entetes["content-length"], o.len().to_string());
        let id = d
            .url
            .split('/')
            .next_back()
            .unwrap()
            .split('?')
            .next()
            .unwrap();
        self.n().envois.get_mut(id).unwrap().2 = Some(o);
        Ok(200)
    }

    fn telecharger(&self, url: &str, vers: &Path, max: u64, avance: Avance) -> Result<u16, Panne> {
        let sha = url
            .split('/')
            .next_back()
            .unwrap()
            .split('?')
            .next()
            .unwrap();
        let (n, mut o) = {
            let mut r = self.n();
            r.lectures += 1;
            (r.lectures, r.photos[sha].clone())
        };
        if o.len() as u64 > max {
            return Err(Panne::TropLourd);
        }
        if coupe(&self.coupe_lecture, n) {
            // Une moitié de photo reste sur le disque, comme en vrai.
            fs::write(vers, &o[..o.len() / 2]).unwrap();
            return Err(Panne::Reseau("coupé".into()));
        }
        if !avance(1) {
            return Err(Panne::Arret);
        }
        if self.alterer.load(Ordering::Relaxed) {
            o[0] ^= 1;
        }
        fs::write(vers, o).unwrap();
        Ok(200)
    }
}

fn connecte() -> Memoire {
    let m = Memoire::default();
    let s = Session {
        email: "essai@exemple.fr".into(),
        jeton: Jeton::lire(JETON).unwrap(),
    };
    coffre::garder(&m, &s).unwrap();
    m
}

fn sans_accord<'a>(f: &'a Faux, c: &'a dyn Coffre) -> Client<'a> {
    Client {
        transport: f,
        coffre: c,
        mode: Mode::Sandbox,
        dormir: &|_| {},
        arret: None,
        figee: None,
        accord: None,
        libres: &|_| None,
    }
}

/// Le même, l'accord donné pour le compte connecté.
fn client<'a>(f: &'a Faux, c: &'a dyn Coffre) -> Client<'a> {
    let sans = sans_accord(f, c);
    let cle = cle_du_compte(&sans).ok();
    sans.avec_accord(cle)
}

impl Client<'_> {
    /// Synchroniser, avec le geste qu'un premier envoi demande.
    fn mener(&self, dir: &Path, s: &Suivi) -> Res<Issue> {
        match self.synchroniser(dir, s)? {
            Issue::JamaisEnvoye => self.renvoyer(dir, s),
            i => Ok(i),
        }
    }
}

static JAMAIS: AtomicBool = AtomicBool::new(false);
fn suivi() -> Suivi<'static> {
    Suivi {
        dire: &|_| {},
        arret: &JAMAIS,
        reserver: &|_| true,
    }
}

/// Un album écrit sur le disque : dossier de travail, album, photos, identifiant.
fn album_ecrit(tag: &str) -> (PathBuf, PathBuf, PathBuf, String) {
    let b = base(&format!("sync-{tag}"));
    let (dir, photos, album) = album_et_photos(&b);
    crate::build::write_album_json(&dir, &album).unwrap();
    let id = crate::portable::lire(&dir).unwrap().album_id;
    (b, dir, photos, id)
}

fn modifier(dir: &Path, titre: &str) {
    let mut a = crate::portable::lire(dir).unwrap();
    a.title = titre.into();
    crate::build::write_album_json(dir, &a).unwrap();
}

fn titre(dir: &Path) -> String {
    crate::portable::lire(dir).unwrap().title
}

/// Chaque fichier d'un dossier et son empreinte.
fn etat_du_dossier(d: &Path) -> BTreeMap<String, String> {
    walkdir::WalkDir::new(d)
        .into_iter()
        .flatten()
        .filter(|e| e.file_type().is_file())
        .map(|e| {
            (
                e.path()
                    .strip_prefix(d)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/"),
                sha256_du_fichier(e.path()).unwrap(),
            )
        })
        .collect()
}

#[test]
fn la_version_publiee_n_a_pas_de_serveur() {
    assert_eq!(url_pour(false, false, None), None);
    assert_eq!(url_pour(true, false, None), Some(super::SANDBOX));
    let reel = Some("https://sync.booklibre.app");
    assert_eq!(url_pour(false, false, reel), reel);
    assert_eq!(url_pour(false, true, reel), Some(super::SANDBOX));
    assert!(reel_valide(reel).is_ok());
    for faux in [
        "http://sync.booklibre.app",
        "https://a.b/c",
        "https://a@b.c",
        "https://",
    ] {
        assert!(reel_valide(Some(faux)).is_err(), "{faux}");
    }
}

#[test]
fn un_jeton_ne_se_montre_pas() {
    let s = Session {
        email: "essai@exemple.fr".into(),
        jeton: Jeton::lire(JETON).unwrap(),
    };
    let d = Demande {
        methode: Methode::Get,
        chemin: "/v1/quota".into(),
        jeton: Some(&s.jeton),
        condition: Condition::Aucune,
        corps: None,
    };
    let vu = format!("{s:?} {d:?}");
    assert!(!vu.contains("0123456789"), "{vu}");
    assert!(!vu.contains("essai@"), "{vu}");
    for faux in ["", "abc", "bls1_court", "bls1_0123456789abcdef\r\nX: y"] {
        assert!(Jeton::lire(faux).is_none(), "{faux:?}");
    }
}

#[test]
fn se_connecter_garde_le_jeton_au_trousseau_et_nulle_part_ailleurs() {
    let f = Faux::default();
    f.intercepte(|c| match c {
        "/v1/auth/start" => Some((202, json!({"challenge_id": "d"}).to_string())),
        "/v1/auth/verify" => Some((
            200,
            json!({"token": JETON, "new_account": true}).to_string(),
        )),
        _ => None,
    });
    let m = Memoire::default();
    let c = client(&f, &m);
    assert_eq!(c.albums().unwrap_err(), Erreur::Deconnecte);
    let defi = c.demander_code("essai@exemple.fr", "fr").unwrap();
    assert!(
        c.connecter(
            "essai@exemple.fr",
            &defi,
            "123456",
            "Mac",
            "2026-12-23",
            "fr"
        )
        .unwrap()
        .new_account
    );
    assert_eq!(c.session().unwrap().unwrap().email, "essai@exemple.fr");
    assert!(c.albums().unwrap().albums.is_empty());
    assert!(c.deconnecter().unwrap());
    assert!(c.session().unwrap().is_none());

    // Un trousseau qui refuse : pas de session, et celle du serveur est fermée.
    m.1.store(true, Ordering::Relaxed);
    let e = c.connecter("essai@exemple.fr", "d", "123456", "Mac", "2026-12-23", "fr");
    assert!(matches!(e, Err(Erreur::Trousseau(_))));
    assert_eq!(f.n().journal.last().unwrap(), "Delete /v1/session");
}

#[test]
fn les_refus_de_connexion_se_distinguent() {
    let m = Memoire::default();
    for (statut, corps, attendu) in [
        (400, json!({"error": "invalid_code"}), Erreur::CodeInvalide),
        (
            400,
            json!({"error": "terms_not_accepted", "terms_version": "v2"}),
            Erreur::ConditionsAAccepter("v2".into()),
        ),
        (
            429,
            json!({"error": "too_many_requests"}),
            Erreur::TropDeDemandes,
        ),
        (
            503,
            json!({"error": "unavailable"}),
            Erreur::ServeurIndisponible,
        ),
        (
            403,
            json!({"error": "account_suspended"}),
            Erreur::CompteSuspendu,
        ),
    ] {
        let f = Faux::default();
        f.intercepte(move |_| Some((statut, corps.to_string())));
        let e = client(&f, &m)
            .connecter("a@b.fr", "d", "1", "Mac", "v", "fr")
            .unwrap_err();
        assert_eq!(e, attendu);
        assert_eq!(f.n().journal.len(), 1, "un code ne se rejoue pas");
    }
}

#[test]
fn un_401_vide_le_trousseau_et_laisse_l_album() {
    let (b, dir, _, _) = album_ecrit("401");
    let (f, m) = (Faux::default(), connecte());
    let avant = etat_du_dossier(&b);
    f.intercepte(|_| Some((401, json!({"error": "unauthenticated"}).to_string())));
    assert_eq!(
        client(&f, &m).mener(&dir, &suivi()).unwrap_err(),
        Erreur::Deconnecte
    );
    assert!(m.lire().unwrap().is_none());
    let apres = etat_du_dossier(&b);
    assert_eq!(avant["album/album.json"], apres["album/album.json"]);
}

#[test]
fn se_deconnecter_hors_ligne_vide_quand_meme_le_trousseau() {
    let (f, m) = (Faux::default(), connecte());
    f.intercepte(|_| Some((0, "hors ligne".into())));
    let c = client(&f, &m);
    // Partout : sans réponse, la session reste pour recommencer.
    assert!(matches!(c.deconnecter_partout(), Err(Erreur::HorsLigne(_))));
    assert!(c.session().unwrap().is_some());
    assert!(!c.deconnecter().unwrap());
    assert!(c.session().unwrap().is_none());
}

#[test]
fn un_album_part_puis_arrive_entier_ailleurs() {
    let (b, dir, photos, id) = album_ecrit("aller");
    let (f, m) = (Faux::default(), connecte());
    let c = client(&f, &m);
    assert_eq!(
        c.mener(&dir, &suivi()).unwrap(),
        Issue::Envoye { version: 1 }
    );
    // La photo de la réserve ne part pas : personne ne l'a mise dans l'album.
    assert_eq!(f.n().photos.len(), 3);
    assert_eq!(c.mener(&dir, &suivi()).unwrap(), Issue::AJour);
    assert!(derniere_synchro(&c, &dir).unwrap().is_some());

    let (la, ses_photos) = (b.join("ailleurs"), b.join("ailleurs/photos"));
    let r = c.recevoir(&id, &la, &ses_photos, &suivi()).unwrap();
    assert_eq!((r.version, r.posees.len(), r.sans_vignette), (1, 3, 0));
    assert!(r.renommees.is_empty() && r.polices_absentes.is_empty());
    for n in ["a.jpg", "b.jpg", "sous/c.jpg"] {
        assert_eq!(
            fs::read(photos.join(n)).unwrap(),
            fs::read(ses_photos.join(n)).unwrap()
        );
    }
    let index: BTreeMap<String, String> =
        serde_json::from_str(&fs::read_to_string(la.join("thumbs.json")).unwrap()).unwrap();
    assert!(index.contains_key("a.jpg") && index.contains_key("sous/c.jpg"));
    assert_eq!(c.mener(&la, &suivi()).unwrap(), Issue::AJour);

    // Aller et retour : chacun voit le changement de l'autre.
    modifier(&la, "Depuis l'iPhone");
    assert_eq!(
        c.mener(&la, &suivi()).unwrap(),
        Issue::Envoye { version: 2 }
    );
    let depots = f.n().depots;
    assert!(
        matches!(c.mener(&dir, &suivi()).unwrap(), Issue::Recu(r) if r.version == 2 && r.posees.is_empty())
    );
    assert_eq!(titre(&dir), "Depuis l'iPhone");
    assert_eq!(f.n().depots, depots, "aucune photo ne repart");
    // Rien de la réserve n'est perdu d'un côté ni inventé de l'autre.
    assert!(dir.join("curation.json").exists() && !la.join("curation.json").exists());
}

#[test]
fn ce_que_l_etat_ecrit_ne_dit_ni_le_compte_ni_le_jeton() {
    let (_, dir, _, _) = album_ecrit("etat");
    let (f, m) = (Faux::default(), connecte());
    client(&f, &m).mener(&dir, &suivi()).unwrap();
    for e in walkdir::WalkDir::new(&dir)
        .into_iter()
        .flatten()
        .filter(|e| e.file_type().is_file())
    {
        let o = String::from_utf8_lossy(&fs::read(e.path()).unwrap()).into_owned();
        assert!(
            !o.contains("bls1_") && !o.contains("essai@"),
            "{:?}",
            e.path()
        );
    }
}

#[test]
fn une_coupure_a_l_envoi_reprend_ou_elle_en_etait() {
    let (_, dir, _, _) = album_ecrit("coupe-envoi");
    let (f, m) = (Faux::default(), connecte());
    let c = client(&f, &m);
    // Le réseau tombe à la deuxième photo et ne revient pas.
    *f.coupe_depot.lock().unwrap() = Some((2, 99));
    assert!(matches!(c.mener(&dir, &suivi()), Err(Erreur::HorsLigne(_))));
    assert!(
        f.n().albums.is_empty(),
        "un album ne part pas sans ses photos"
    );
    assert_eq!(f.n().photos.len(), 1);
    assert!(!dir.join(FICHIER).exists());
    // Il revient : la première ne repart pas.
    *f.coupe_depot.lock().unwrap() = None;
    let avant = f.n().depots;
    assert_eq!(
        c.mener(&dir, &suivi()).unwrap(),
        Issue::Envoye { version: 1 }
    );
    assert_eq!(f.n().depots - avant, 2);
}

#[test]
fn une_coupure_breve_ne_se_voit_pas() {
    let (b, dir, _, id) = album_ecrit("breve");
    let (f, m) = (Faux::default(), connecte());
    let c = client(&f, &m);
    *f.coupe_depot.lock().unwrap() = Some((2, 1));
    *f.coupe_lecture.lock().unwrap() = Some((2, 1));
    assert_eq!(
        c.mener(&dir, &suivi()).unwrap(),
        Issue::Envoye { version: 1 }
    );
    let r = c
        .recevoir(&id, &b.join("la"), &b.join("la/photos"), &suivi())
        .unwrap();
    assert_eq!(r.posees.len(), 3);
}

#[test]
fn une_coupure_a_la_reception_ne_laisse_ni_album_ni_moitie_de_photo() {
    let (b, dir, _, id) = album_ecrit("coupe-recu");
    let (f, m) = (Faux::default(), connecte());
    let c = client(&f, &m);
    c.mener(&dir, &suivi()).unwrap();
    let (la, ph) = (b.join("la"), b.join("la/photos"));
    *f.coupe_lecture.lock().unwrap() = Some((2, 99));
    assert!(matches!(
        c.recevoir(&id, &la, &ph, &suivi()),
        Err(Erreur::HorsLigne(_))
    ));
    assert!(!la.join("album.json").exists());
    assert_eq!(
        etat_du_dossier(&ph).len(),
        1,
        "une photo entière, aucun morceau"
    );
    *f.coupe_lecture.lock().unwrap() = None;
    let avant = f.n().lectures;
    c.recevoir(&id, &la, &ph, &suivi()).unwrap();
    assert_eq!(
        f.n().lectures - avant,
        2,
        "la photo reçue ne se redemande pas"
    );
}

#[test]
fn une_reponse_perdue_n_est_pas_un_desaccord() {
    let (_, dir, _, _) = album_ecrit("perdue");
    let (f, m) = (Faux::default(), connecte());
    let c = client(&f, &m);
    f.perdre_ecriture.store(true, Ordering::Relaxed);
    assert_eq!(c.mener(&dir, &suivi()).unwrap(), Issue::AJour);
    assert_eq!(f.n().versions.len(), 1);
    modifier(&dir, "Deux");
    f.perdre_ecriture.store(true, Ordering::Relaxed);
    assert_eq!(c.mener(&dir, &suivi()).unwrap(), Issue::AJour);
    assert_eq!(f.n().versions.len(), 2);
}

/// Un album changé ici et ailleurs, et le désaccord rendu.
fn desaccord(tag: &str, f: &Faux, m: &Memoire) -> (PathBuf, PathBuf, String, Desaccord) {
    let (b, dir, _, id) = album_ecrit(tag);
    let c = client(f, m);
    c.mener(&dir, &suivi()).unwrap();
    f.autre_appareil(&id, |e| e["album"]["title"] = json!("De l'autre"));
    modifier(&dir, "D'ici");
    let avant = etat_du_dossier(&dir);
    let Issue::Conflit(d) = c.mener(&dir, &suivi()).unwrap() else {
        panic!("un désaccord attendu")
    };
    assert_eq!(d.serveur.version, 2);
    assert_eq!(d.serveur.qui.device_name.as_deref(), Some("Mac"));
    assert_eq!(etat_du_dossier(&dir), avant, "rien d'écrit avant le choix");
    assert_eq!(f.n().albums[&id].0, 2);
    (b, dir, id, d)
}

#[test]
fn garder_sa_version_ecarte_celle_du_serveur() {
    let (f, m) = (Faux::default(), connecte());
    let (_, dir, id, d) = desaccord("ici", &f, &m);
    let c = client(&f, &m);
    let r = c.garder_ici(&dir, &d, &suivi()).unwrap();
    assert_eq!(r.issue, Issue::Envoye { version: 3 });
    assert!(r.gardee_sur_serveur);
    assert_eq!(titre(&dir), "D'ici");
    let n = f.n();
    assert_eq!(n.albums[&id].1["album"]["title"], "D'ici");
    assert_eq!(n.versions[&(id.clone(), 2)].1, "discarded");
}

#[test]
fn garder_celle_du_serveur_met_la_sienne_a_l_abri() {
    let (f, m) = (Faux::default(), connecte());
    let (_, dir, id, d) = desaccord("serveur", &f, &m);
    let c = client(&f, &m);
    let r = c.garder_serveur(&dir, &d, &suivi()).unwrap();
    assert!(matches!(&r.issue, Issue::Recu(r) if r.version == 2));
    assert!(r.gardee_sur_serveur);
    assert_eq!(titre(&dir), "De l'autre");
    assert_eq!(
        f.n().versions[&(id.clone(), 3)].0["album"]["title"],
        "D'ici"
    );
    let copie = fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .find(|e| e.file_name().to_string_lossy().starts_with("album.ecarte-"))
        .expect("la copie locale");
    assert!(fs::read_to_string(copie.path()).unwrap().contains("D'ici"));
    assert_eq!(c.mener(&dir, &suivi()).unwrap(), Issue::AJour);
}

#[test]
fn un_choix_ne_vaut_que_contre_la_version_montree() {
    let (f, m) = (Faux::default(), connecte());
    let (_, dir, id, d) = desaccord("bouge", &f, &m);
    f.autre_appareil(&id, |e| e["album"]["title"] = json!("Encore l'autre"));
    let c = client(&f, &m);
    for r in [
        c.garder_ici(&dir, &d, &suivi()),
        c.garder_serveur(&dir, &d, &suivi()),
    ] {
        assert!(matches!(r.unwrap().issue, Issue::Conflit(d) if d.serveur.version == 3));
    }
    assert_eq!(titre(&dir), "D'ici");
}

#[test]
fn un_album_change_pendant_la_reception_n_est_pas_ecrase() {
    let (_, dir, _, id) = album_ecrit("pendant");
    let (f, m) = (Faux::default(), connecte());
    let c = client(&f, &m);
    c.mener(&dir, &suivi()).unwrap();
    f.autre_appareil(&id, |e| e["album"]["title"] = json!("De l'autre"));
    // La personne tape pendant que l'album descend.
    let d2 = dir.clone();
    let fait = AtomicBool::new(false);
    let cible = format!("/v1/albums/{id}");
    f.intercepte(move |ch| {
        if ch.starts_with(&cible) && !fait.swap(true, Ordering::Relaxed) {
            modifier(&d2, "Tapé pendant");
        }
        None
    });
    assert_eq!(c.mener(&dir, &suivi()).unwrap_err(), Erreur::ChangePendant);
    assert_eq!(titre(&dir), "Tapé pendant");
    f.libre();
    assert!(matches!(
        c.mener(&dir, &suivi()).unwrap(),
        Issue::Conflit(_)
    ));
}

#[test]
fn une_photo_differente_du_meme_nom_n_est_jamais_ecrasee() {
    let (b, dir, photos, id) = album_ecrit("homonyme");
    let (f, m) = (Faux::default(), connecte());
    let c = client(&f, &m);
    c.mener(&dir, &suivi()).unwrap();
    let ph = b.join("la/photos");
    photo(&ph.join("a.jpg"), 200);
    let sienne = fs::read(ph.join("a.jpg")).unwrap();
    let r = c.recevoir(&id, &b.join("la"), &ph, &suivi()).unwrap();
    assert_eq!(fs::read(ph.join("a.jpg")).unwrap(), sienne);
    let (avant, apres) = &r.renommees[0];
    assert_eq!(avant, "a.jpg");
    assert_eq!(
        fs::read(ph.join(apres)).unwrap(),
        fs::read(photos.join("a.jpg")).unwrap()
    );
    let a = crate::portable::lire(&b.join("la")).unwrap();
    assert_eq!(&a.spreads[0].slots[0].src, apres);

    // Le nom d'ici n'est pas un changement : plus personne ne bouge.
    assert_eq!(c.mener(&b.join("la"), &suivi()).unwrap(), Issue::AJour);
    assert_eq!(c.mener(&dir, &suivi()).unwrap(), Issue::AJour);
}

#[test]
fn une_photo_alteree_en_route_est_refusee() {
    let (b, dir, _, id) = album_ecrit("alteree");
    let (f, m) = (Faux::default(), connecte());
    let c = client(&f, &m);
    c.mener(&dir, &suivi()).unwrap();
    f.alterer.store(true, Ordering::Relaxed);
    let e = c.recevoir(&id, &b.join("la"), &b.join("la/photos"), &suivi());
    assert!(matches!(e, Err(Erreur::ReponseDangereuse(_))));
    assert!(etat_du_dossier(&b.join("la")).is_empty());
}

/// L'enveloppe du serveur avec `a.jpg` renommée partout.
fn piege(f: &Faux, id: &str, nom: &str) {
    let mut n = f.n();
    let (v, e) = n.albums[id].clone();
    let brut = e.to_string().replace("\"a.jpg\"", &json!(nom).to_string());
    n.versions.insert(
        (id.into(), v),
        (serde_json::from_str(&brut).unwrap(), "current"),
    );
}

#[test]
fn un_nom_de_photo_ne_sort_pas_du_dossier() {
    let (b, dir, _, id) = album_ecrit("sortie");
    let (f, m) = (Faux::default(), connecte());
    let c = client(&f, &m);
    c.mener(&dir, &suivi()).unwrap();
    for nom in [
        "../a.jpg",
        "x/../../a.jpg",
        "..\\a.jpg",
        "/tmp/a.jpg",
        "x//a.jpg",
        "./a.jpg",
        "a.jpg/",
        "a.command",
        "a",
        ".zshrc",
    ] {
        piege(&f, &id, nom);
        let la = b.join("la");
        let e = c.recevoir(&id, &la, &la.join("photos"), &suivi());
        assert!(
            matches!(e, Err(Erreur::ReponseDangereuse(_))),
            "{nom} : {e:?}"
        );
        assert!(etat_du_dossier(&la).is_empty(), "{nom}");
    }
    // Un nom d'un autre système arrive, sous un nom qui s'écrit partout.
    piege(&f, &id, "x\\a.jpg");
    let la = b.join("la");
    let r = c.recevoir(&id, &la, &la.join("photos"), &suivi()).unwrap();
    assert!(r.renommees[0].1.starts_with("photo-"));
}

#[cfg(unix)]
#[test]
fn un_dossier_lie_n_emmene_pas_une_photo_dehors() {
    let (b, dir, _, id) = album_ecrit("lien");
    let (f, m) = (Faux::default(), connecte());
    let c = client(&f, &m);
    c.mener(&dir, &suivi()).unwrap();
    let (dehors, ph) = (b.join("dehors"), b.join("la/photos"));
    fs::create_dir_all(&dehors).unwrap();
    fs::create_dir_all(&ph).unwrap();
    std::os::unix::fs::symlink(&dehors, ph.join("sous")).unwrap();
    let r = c.recevoir(&id, &b.join("la"), &ph, &suivi()).unwrap();
    assert!(etat_du_dossier(&dehors).is_empty());
    assert!(r
        .renommees
        .iter()
        .any(|(a, n)| a == "sous/c.jpg" && !n.contains('/')));
}

#[test]
fn une_adresse_hors_du_stockage_est_refusee() {
    let (f, m) = (Faux::default(), connecte());
    let c = client(&f, &m);
    assert!(c.adresse_de_photo(&format!("{R2}/u/c/1?s=1")).is_ok());
    let hote = super::HOTE_PHOTOS;
    for suite in [
        "booklibre-sync-reel/u/1",
        "booklibre-sync-sandbox-2/u/1",
        "booklibre-sync-sandbox/../autre/1",
        "booklibre-sync-sandbox/%2e%2e/autre/1",
        "booklibre-sync-sandbox/",
    ] {
        let url = format!("https://{hote}/{suite}");
        assert!(c.adresse_de_photo(&url).is_err(), "{url}");
    }
    for debut in [
        "http://",
        "https://x@",
        "https://x.",
        "https://mechant.fr?",
        "https://mechant.fr#",
    ] {
        let url = format!("{debut}{hote}/booklibre-sync-sandbox/u/1");
        assert!(c.adresse_de_photo(&url).is_err(), "{url}");
    }
    for url in [
        // Le même hébergeur, le même nom de bucket, un autre compte.
        "https://0123456789abcdef0123456789abcdef.eu.r2.cloudflarestorage.com/booklibre-sync-sandbox/u/1",
        // Le bon compte, hors de l'Europe.
        "https://c1ff7348bd271fe738eea4467e6d4d88.r2.cloudflarestorage.com/booklibre-sync-sandbox/u/1",
        "https://c1ff7348bd271fe738eea4467e6d4d88.eu.r2.cloudflarestorage.com:444/booklibre-sync-sandbox/u/1",
        "https://mechant.fr/booklibre-sync-sandbox/u/1",
        "https://.r2.cloudflarestorage.com/booklibre-sync-sandbox/u/1",
    ] {
        assert!(c.adresse_de_photo(url).is_err(), "{url}");
    }
}

#[test]
fn un_album_efface_ailleurs_reste_ici_et_ne_renait_pas_seul() {
    let (_, dir, _, id) = album_ecrit("efface");
    let (f, m) = (Faux::default(), connecte());
    let c = client(&f, &m);
    c.mener(&dir, &suivi()).unwrap();
    f.n().albums.remove(&id);
    f.n().supprimes.insert(id.clone());
    modifier(&dir, "Encore là");
    assert_eq!(c.mener(&dir, &suivi()).unwrap(), Issue::SupprimeAilleurs);
    // Tout effacé du serveur : pareil.
    f.n().supprimes.clear();
    assert_eq!(c.mener(&dir, &suivi()).unwrap(), Issue::AbsentDuServeur);
    assert!(f.n().albums.is_empty());
    assert_eq!(titre(&dir), "Encore là");
    assert!(matches!(
        c.renvoyer(&dir, &suivi()).unwrap(),
        Issue::Envoye { .. }
    ));
}

#[test]
fn ce_qui_empeche_un_album_de_partir_se_nomme() {
    let (_, dir, photos, _) = album_ecrit("empeche");
    let (f, m) = (Faux::default(), connecte());
    let c = client(&f, &m);
    let mut a: Album = crate::portable::lire(&dir).unwrap();
    a.theme = Some("/Users/x/theme".into());
    assert_eq!(
        enveloppe::preparer(&a).err(),
        Some(Erreur::TexteRefuse("/Users/x/theme".into()))
    );
    fs::remove_file(photos.join("b.jpg")).unwrap();
    assert_eq!(
        c.mener(&dir, &suivi()).unwrap_err(),
        Erreur::PhotosIntrouvables(vec!["b.jpg".into()])
    );
    assert!(f.n().albums.is_empty());
}

#[test]
fn arreter_arrete() {
    let (_, dir, _, _) = album_ecrit("arret");
    let (f, m) = (Faux::default(), connecte());
    let arret = AtomicBool::new(false);
    let s = Suivi {
        dire: &|p| {
            assert_eq!((p.sens, p.sur), (Sens::Envoi, 3));
            arret.store(true, Ordering::Relaxed);
        },
        arret: &arret,
        reserver: &|_| true,
    };
    assert_eq!(
        client(&f, &m).mener(&dir, &s).unwrap_err(),
        Erreur::Interrompu
    );
    assert_eq!(f.n().depots, 1);
}

#[test]
fn un_album_plus_recent_ne_se_recoit_pas() {
    let (b, dir, _, id) = album_ecrit("futur");
    let (f, m) = (Faux::default(), connecte());
    let c = client(&f, &m);
    c.mener(&dir, &suivi()).unwrap();
    f.autre_appareil(&id, |e| {
        e["schema"] = json!(99);
        e["album"]["version"] = json!(99);
    });
    assert_eq!(
        c.mener(&dir, &suivi()).unwrap_err(),
        Erreur::AlbumTropRecent
    );
    let e = c.recevoir(&id, &b.join("la"), &b.join("la/photos"), &suivi());
    assert_eq!(e.unwrap_err(), Erreur::AlbumTropRecent);
}

#[test]
fn recevoir_ne_remplace_pas_un_album() {
    let (_, dir, photos, id) = album_ecrit("occupe");
    let (f, m) = (Faux::default(), connecte());
    let e = client(&f, &m).recevoir(&id, &dir, &photos, &suivi());
    assert_eq!(e.unwrap_err(), Erreur::DossierOccupe);
}

#[test]
fn les_photos_de_l_enveloppe_sont_celles_que_l_album_cite() {
    let (_, dir, _, _) = album_ecrit("citees");
    let mut a: Album = crate::portable::lire(&dir).unwrap();
    a.reglages.insert(
        "r.jpg".into(),
        serde_json::from_value(json!({"expo": 0.5, "contraste": 0.0, "nb": false})).unwrap(),
    );
    fs::remove_file(dir.join("curation.json")).unwrap();
    crate::portable::completer(&dir, &mut a);
    let e = enveloppe::preparer(&a).unwrap();
    let cles: BTreeSet<String> = e.photos.keys().cloned().collect();
    let mut citees = crate::portable::photos_citees(&dir, &a);
    // Citée par un réglage seul : personne ne la voit dans l'album.
    assert!(citees.remove("r.jpg"));
    assert_eq!(cles, citees);
}

/// La même liste que le serveur (`booklibre-sync`, `TEXTES_LIBRES`).
#[test]
fn le_texte_de_la_personne_n_est_pas_un_chemin() {
    let (_, dir, _, _) = album_ecrit("texte-libre");
    let a: Album = crate::portable::lire(&dir).unwrap();
    for s in [
        "/ un titre",
        "\\o/",
        "chez moi : /Users/camille",
        "C:\\Photos",
    ] {
        let case = json!({ "src": "a.jpg", "focal": [0.5, 0.5], "caption": s, "mention": s });
        let mut v = serde_json::to_value(&a).unwrap();
        v["title"] = json!(s);
        v["cover"] = json!({
            "title": s, "subtitle": s, "back_text": s,
            "photo": case, "back_photo": { "photo": case }
        });
        v["spreads"][0]["caption"] = json!(s);
        v["spreads"][0]["text"] = json!(s);
        v["spreads"][0]["slots"] = json!([case]);
        v["spreads"][0]["objets"] = json!([
            { "x": 0.0, "y": 0.0, "w": 9.0, "h": 9.0, "type": "texte", "texte": s, "taille_pt": 9.0 },
            { "x": 0.0, "y": 0.0, "w": 9.0, "h": 9.0, "type": "carte", "source": "photos",
              "reglages": {
                  "titre": s, "sous_titre": s,
                  "lieux": { "3038789": { "nom": s, "note": s } },
                  "ajoutes": [{ "id": "ajout:1", "nom": s, "lat": 42.3, "lon": 9.15 }]
              } }
        ]);
        let b: Album = serde_json::from_value(v.clone()).unwrap();
        let e = enveloppe::preparer(&b).map(|e| e.corps["album"].to_string());
        assert_eq!(e.unwrap().matches(&json!(s).to_string()).count(), 18, "{s}");
        for (ou, quoi) in [
            ("/theme", json!(s)),
            ("/spreads/0/fond_gauche", json!(s)),
            ("/spreads/0/objets/0/couleur", json!(s)),
            (
                "/spreads/0/objets/1/reglages/lieux",
                json!({ s: { "nom": "x" } }),
            ),
        ] {
            let (parent, cle) = ou.rsplit_once('/').unwrap();
            let mut v = v.clone();
            v.pointer_mut(parent).unwrap()[cle] = quoi;
            let b: Album = serde_json::from_value(v).unwrap();
            assert!(
                matches!(enveloppe::preparer(&b), Err(Erreur::TexteRefuse(t)) if t == s),
                "{ou} {s}"
            );
        }
    }
}

#[test]
fn une_photo_citee_sans_empreinte_ne_montre_pas_son_nom() {
    let (_, dir, _, _) = album_ecrit("sans-empreinte");
    let a: Album = crate::portable::lire(&dir).unwrap();
    let mut v = serde_json::to_value(&a).unwrap();
    let o = v.as_object_mut().unwrap();
    o.remove("root");
    o.remove("apercu");
    assert!(enveloppe::ouvrir(&json!({ "album": v }), &a.album_id).is_ok());
    v["photos"] = json!({});
    let e = enveloppe::ouvrir(&json!({ "album": v }), &a.album_id).unwrap_err();
    assert_eq!(e, Erreur::ReponseDangereuse("photo sans empreinte".into()));
}

#[test]
fn une_panne_ne_dit_que_sa_nature() {
    let secret = "https://exemple.invalid/x?X-Amz-Signature=abc";
    for e in [
        ureq::Error::BadUri(secret.into()),
        ureq::Error::Io(std::io::Error::other(secret)),
        ureq::Error::Other(secret.into()),
    ] {
        let dit = nature(&e);
        assert!(!dit.is_empty() && !dit.contains("exemple"), "{dit}");
    }
}

/// Le vrai trousseau du système : `cargo test -- --ignored trousseau`.
#[test]
#[ignore = "écrit dans le trousseau de la machine"]
fn le_trousseau_du_systeme_garde_et_rend() {
    let t = Trousseau::essai("Booklibre synchro (test automatique)");
    t.vider().unwrap();
    assert_eq!(t.lire().unwrap(), None);
    t.poser(b"un").unwrap();
    t.poser(b"deux").unwrap();
    assert_eq!(t.lire().unwrap().as_deref(), Some(&b"deux"[..]));
    t.vider().unwrap();
    t.vider().unwrap();
    assert_eq!(t.lire().unwrap(), None);
}

/// De bout en bout contre le vrai serveur d'essai, avec des photos d'essai.
/// Il faut le jeton d'un compte jetable, dans l'environnement :
/// `BOOKLIBRE_SYNC_JETON_ESSAI=… cargo test --lib -- --ignored serveur_d_essai`.
#[test]
#[ignore = "réseau : le serveur d'essai et un compte jetable"]
fn le_serveur_d_essai_de_bout_en_bout() {
    let jeton = std::env::var("BOOKLIBRE_SYNC_JETON_ESSAI").expect("un jeton d'essai");
    let m = Memoire::default();
    let s = Session {
        email: "jetable@essai.invalid".into(),
        jeton: Jeton::lire(&jeton).expect("jeton mal formé"),
    };
    coffre::garder(&m, &s).unwrap();
    let r = Reseau::new(super::SANDBOX);
    let c = Client::new(&r, &m, Mode::Sandbox);
    let cle = cle_du_compte(&c).unwrap();
    let c = c.avec_accord(Some(cle));

    let (b, dir, photos, id) = album_ecrit("essai");
    // Une photo d'iPhone et une photo lourde, pour couper au milieu.
    let heic =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/heic/iphone-orientation-6.heic");
    fs::copy(heic, photos.join("i.heic")).unwrap();
    let mut n = 1u32;
    image::RgbImage::from_fn(2000, 1500, |_, _| {
        n = n.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        image::Rgb([(n >> 24) as u8, (n >> 16) as u8, (n >> 8) as u8])
    })
    .save(photos.join("lourde.png"))
    .unwrap();
    let mut a = crate::portable::lire(&dir).unwrap();
    let mut p = a.spreads[0].clone();
    p.slots[0].src = "i.heic".into();
    a.spreads.push(p.clone());
    p.slots[0].src = "lourde.png".into();
    a.spreads.push(p);
    crate::build::write_album_json(&dir, &a).unwrap();

    // Couper l'envoi au milieu de la photo lourde.
    let arret = AtomicBool::new(false);
    let coupe = Suivi {
        dire: &|p| {
            if p.octets > 2_000_000 {
                arret.store(true, Ordering::Relaxed);
            }
        },
        arret: &arret,
        reserver: &|_| true,
    };
    assert_eq!(c.mener(&dir, &coupe).unwrap_err(), Erreur::Interrompu);
    assert!(c.albums().unwrap().albums.is_empty());
    assert_eq!(
        c.mener(&dir, &suivi()).unwrap(),
        Issue::Envoye { version: 1 }
    );
    assert_eq!(c.mener(&dir, &suivi()).unwrap(), Issue::AJour);
    let q = c.quota().unwrap();
    println!("espace : {q:?}");
    assert_eq!(q.photos, 5);

    // La réception, coupée au milieu elle aussi.
    let (la, ph) = (b.join("la"), b.join("la/photos"));
    arret.store(false, Ordering::Relaxed);
    assert_eq!(
        c.recevoir(&id, &la, &ph, &coupe).unwrap_err(),
        Erreur::Interrompu
    );
    assert!(!la.join("album.json").exists());
    let recu = c.recevoir(&id, &la, &ph, &suivi()).unwrap();
    println!("reçu : {recu:?}");
    for n in ["a.jpg", "b.jpg", "sous/c.jpg", "i.heic", "lourde.png"] {
        assert_eq!(
            fs::read(photos.join(n)).unwrap(),
            fs::read(ph.join(n)).unwrap(),
            "{n}"
        );
    }
    assert_eq!(c.mener(&la, &suivi()).unwrap(), Issue::AJour);

    // Changé des deux côtés : un choix, dans chaque sens.
    modifier(&la, "Là-bas");
    modifier(&dir, "Ici");
    assert!(matches!(
        c.mener(&la, &suivi()).unwrap(),
        Issue::Envoye { .. }
    ));
    let Issue::Conflit(d) = c.mener(&dir, &suivi()).unwrap() else {
        panic!("un désaccord attendu")
    };
    let r = c.garder_ici(&dir, &d, &suivi()).unwrap();
    assert!(
        r.gardee_sur_serveur && matches!(r.issue, Issue::Envoye { .. }),
        "{r:?}"
    );
    modifier(&la, "Encore là-bas");
    let Issue::Conflit(d) = c.mener(&la, &suivi()).unwrap() else {
        panic!("un désaccord attendu")
    };
    let r = c.garder_serveur(&la, &d, &suivi()).unwrap();
    assert!(
        r.gardee_sur_serveur && matches!(r.issue, Issue::Recu(_)),
        "{r:?}"
    );
    assert_eq!(titre(&la), "Ici");
    for t in c.versions(&id).unwrap() {
        println!("version {} {}", t.version, t.state);
    }

    // Retiré du serveur : l'album reste ici, et ne remonte pas seul.
    let v = c.albums().unwrap().albums[0].version;
    assert!(matches!(
        c.supprimer_album(&id, v).unwrap(),
        Ecriture::Faite { .. }
    ));
    assert_eq!(c.mener(&dir, &suivi()).unwrap(), Issue::SupprimeAilleurs);
    println!("appareils : {}", c.appareils().unwrap().len());
    println!("dernière synchro : {:?}", c.signaler_vie().unwrap());
    // La session fermée, le même jeton ne vaut plus rien.
    assert!(c.deconnecter().unwrap());
    coffre::garder(&m, &s).unwrap();
    assert_eq!(c.albums().unwrap_err(), Erreur::Deconnecte);
    assert!(m.lire().unwrap().is_none());
}

/// Un serveur qui rend la moitié d'une photo, puis se tait sans raccrocher.
fn serveur_muet() -> String {
    use std::io::{Read, Write};
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/photo", l.local_addr().unwrap());
    std::thread::spawn(move || {
        let mut gardees = Vec::new();
        for s in l.incoming() {
            let mut s = s.unwrap();
            let mut b = [0u8; 1024];
            let n = s.read(&mut b).unwrap();
            if b[..n].starts_with(b"GET") {
                s.write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 1000\r\n\r\n")
                    .unwrap();
                s.write_all(&[7; 500]).unwrap();
            }
            // Ouverte et muette : rien n'est lu ni écrit de plus.
            gardees.push(s);
        }
    });
    url
}

#[test]
fn un_reseau_muet_ne_bloque_ni_l_envoi_ni_la_reception() {
    let d = crate::portable::tests::base("synchro-muet");
    let url = serveur_muet();
    let bref = std::time::Duration::from_millis(600);
    let r = Reseau::d_essai("http://127.0.0.1", bref);
    let debut = std::time::Instant::now();
    let vers = d.join("recue");
    assert!(matches!(
        r.telecharger(&url, &vers, 10_000, &|_| true),
        Err(Panne::Reseau(_))
    ));
    let entetes = BTreeMap::from([("content-length".to_string(), "40000000".to_string())]);
    let depot = Depot {
        url: &url,
        entetes: &entetes,
        // Assez lourde pour remplir les tampons du système.
        contenu: std::sync::Arc::new(vec![0; 40_000_000]),
    };
    assert!(matches!(
        r.deposer(&depot, &|_| true),
        Err(Panne::Reseau(_))
    ));
    // « Arrêter » s'entend même quand plus rien n'arrive.
    let r = Reseau::d_essai("http://127.0.0.1", std::time::Duration::from_secs(60));
    assert_eq!(
        r.telecharger(&url, &vers, 10_000, &|_| false),
        Err(Panne::Arret)
    );
    assert_eq!(r.deposer(&depot, &|_| false), Err(Panne::Arret));
    assert!(debut.elapsed().as_secs() < 20, "{:?}", debut.elapsed());
}

#[test]
fn seule_une_photo_inchangee_part() {
    let (_, dir, photos, _) = album_ecrit("fuite");
    let (f, m) = (Faux::default(), connecte());
    let c = client(&f, &m);
    // Un album venu d'ailleurs, qui cite une clé privée.
    fs::write(photos.join("id_ed25519"), b"secret").unwrap();
    let mut a = crate::portable::lire(&dir).unwrap();
    let avant = a.clone();
    a.spreads[0].slots[0].src = "id_ed25519".into();
    crate::build::write_album_json(&dir, &a).unwrap();
    assert!(matches!(
        c.mener(&dir, &suivi()).unwrap_err(),
        Erreur::ReponseDangereuse(_)
    ));
    assert_eq!(f.n().depots, 0);

    // Même taille, même date, autres octets : le cache des empreintes n'y voit
    // rien, l'envoi si.
    crate::build::write_album_json(&dir, &avant).unwrap();
    let b = photos.join("b.jpg");
    let date = fs::metadata(&b).unwrap().modified().unwrap();
    let mut o = fs::read(&b).unwrap();
    *o.last_mut().unwrap() ^= 1;
    fs::write(&b, o).unwrap();
    fs::File::options()
        .write(true)
        .open(&b)
        .unwrap()
        .set_modified(date)
        .unwrap();
    assert_eq!(
        c.mener(&dir, &suivi()).unwrap_err(),
        Erreur::PhotosRefusees(vec![("b.jpg".into(), "hash_mismatch".into())])
    );
    assert!(f.n().albums.is_empty());
}

#[test]
fn deux_noms_que_la_casse_seule_separe_arrivent_tous_les_deux() {
    let (b, dir, photos, id) = album_ecrit("casse");
    let (f, m) = (Faux::default(), connecte());
    let c = client(&f, &m);
    c.mener(&dir, &suivi()).unwrap();
    // Tel qu'un appareil dont le disque distingue la casse l'enverrait.
    f.renommer(&id, "b.jpg", "A.JPG");
    let (la, ph) = (b.join("la"), b.join("la/photos"));
    let recu = c.recevoir(&id, &la, &ph, &suivi()).unwrap();
    assert_eq!(recu.renommees.len(), 1, "{recu:?}");
    let recues: Vec<Vec<u8>> = recu
        .posees
        .iter()
        .map(|(n, _)| fs::read(ph.join(n)).unwrap())
        .collect();
    for n in ["a.jpg", "b.jpg"] {
        assert!(recues.contains(&fs::read(photos.join(n)).unwrap()), "{n}");
    }
}

#[test]
fn deux_ecritures_du_meme_nom_arrivent_toutes_les_deux() {
    let (b, dir, _, id) = album_ecrit("unicode");
    let (f, m) = (Faux::default(), connecte());
    let c = client(&f, &m);
    c.mener(&dir, &suivi()).unwrap();
    f.renommer(&id, "\"a.jpg", "\"\u{e9}.jpg");
    f.renommer(&id, "\"b.jpg", "\"e\u{301}.jpg");
    let recu = c
        .recevoir(&id, &b.join("la"), &b.join("la/photos"), &suivi())
        .unwrap();
    assert_eq!(
        (recu.renommees.len(), recu.posees.len()),
        (1, 3),
        "{recu:?}"
    );
}

/// Un compte recréé avec la même adresse repart de la version 1 : ce n'est pas
/// la version 1 que cette machine connaît.
#[test]
fn un_compte_recree_ne_fait_rien_ecraser() {
    for change in [false, true] {
        let (b, dir, _, id) = album_ecrit(if change { "recree-c" } else { "recree" });
        let (f, m) = (Faux::default(), connecte());
        let c = client(&f, &m);
        c.mener(&dir, &suivi()).unwrap();
        let (la, ph) = (b.join("la"), b.join("la/photos"));
        c.recevoir(&id, &la, &ph, &suivi()).unwrap();
        f.compte_neuf();
        modifier(&dir, "Travail de A");
        assert_eq!(c.mener(&dir, &suivi()).unwrap(), Issue::AbsentDuServeur);
        c.renvoyer(&dir, &suivi()).unwrap();
        if change {
            modifier(&la, "Travail de B");
        }
        let avant = titre(&la);
        // Même numéro, puis un numéro plus grand : la personne choisit.
        for _ in 0..2 {
            let i = c.mener(&la, &suivi()).unwrap();
            assert!(matches!(i, Issue::Conflit(_)), "{i:?}");
            f.autre_appareil(&id, |e| e["album"]["subtitle"] = json!("plus loin"));
        }
        assert_eq!(titre(&la), avant);
        assert_eq!(f.n().albums[&id].1["album"]["title"], "Travail de A");
    }
}

/// La version d'ici n'est plus dans la liste du serveur : trop vieille, ou d'un
/// compte recréé depuis. Rien ne le dit, la personne choisit.
#[test]
fn une_version_oubliee_du_serveur_est_un_desaccord() {
    let (_, dir, _, id) = album_ecrit("oubliee");
    let (f, m) = (Faux::default(), connecte());
    let c = client(&f, &m);
    c.mener(&dir, &suivi()).unwrap();
    f.autre_appareil(&id, |e| e["album"]["title"] = json!("Ailleurs"));
    f.n().versions.remove(&(id.clone(), 1));
    assert!(matches!(
        c.mener(&dir, &suivi()).unwrap(),
        Issue::Conflit(_)
    ));
    assert_ne!(titre(&dir), "Ailleurs");
}

/// `album.json` ne s'écrit qu'une fois l'index des vignettes posé : sans lui,
/// l'app refuse d'ouvrir l'album.
#[test]
fn une_reception_coupee_a_la_fin_se_reprend() {
    let (b, dir, _, id) = album_ecrit("coupee-fin");
    let (f, m) = (Faux::default(), connecte());
    let c = client(&f, &m);
    c.mener(&dir, &suivi()).unwrap();
    let (la, ph) = (b.join("la"), b.join("la/photos"));
    fs::create_dir_all(la.join("thumbs.json")).unwrap();
    assert!(c.recevoir(&id, &la, &ph, &suivi()).is_err());
    assert!(!la.join("album.json").exists());
    fs::remove_dir(la.join("thumbs.json")).unwrap();
    c.recevoir(&id, &la, &ph, &suivi()).unwrap();
    assert!(la.join("thumbs.json").is_file());
    assert_eq!(c.mener(&la, &suivi()).unwrap(), Issue::AJour);

    // La même coupure sur un album déjà là le laisse tel quel.
    let avant = titre(&la);
    modifier(&dir, "Suite");
    c.mener(&dir, &suivi()).unwrap();
    let index = fs::read(la.join("thumbs.json")).unwrap();
    fs::remove_file(la.join("thumbs.json")).unwrap();
    fs::create_dir(la.join("thumbs.json")).unwrap();
    assert!(c.mener(&la, &suivi()).is_err());
    assert_eq!(titre(&la), avant);
    fs::remove_dir(la.join("thumbs.json")).unwrap();
    fs::write(la.join("thumbs.json"), index).unwrap();
    assert!(matches!(c.mener(&la, &suivi()).unwrap(), Issue::Recu(_)));
    assert_eq!(titre(&la), "Suite");
}

/// Un nom changé à l'arrivée n'est pas une modification : ni désaccord, ni
/// photo en double chez l'autre.
#[test]
fn un_nom_change_a_l_arrivee_n_est_pas_un_changement() {
    let (b, dir, photos, id) = album_ecrit("renomme");
    let (f, m) = (Faux::default(), connecte());
    let c = client(&f, &m);
    c.mener(&dir, &suivi()).unwrap();
    let (la, ph) = (b.join("la"), b.join("la/photos"));
    fs::create_dir_all(&ph).unwrap();
    fs::write(ph.join("a.jpg"), b"autre").unwrap();
    let recu = c.recevoir(&id, &la, &ph, &suivi()).unwrap();
    assert_eq!(recu.renommees.len(), 1);
    assert_eq!(c.mener(&la, &suivi()).unwrap(), Issue::AJour);
    assert_eq!(c.mener(&dir, &suivi()).unwrap(), Issue::AJour);
    // Seul A change : B reçoit, sans désaccord ni photo de plus.
    modifier(&dir, "Deux");
    c.mener(&dir, &suivi()).unwrap();
    let avant = etat_du_dossier(&ph);
    assert!(matches!(c.mener(&la, &suivi()).unwrap(), Issue::Recu(_)));
    assert_eq!((titre(&la), etat_du_dossier(&ph)), ("Deux".into(), avant));
    // Puis B change : A garde ses noms et ses fichiers.
    modifier(&la, "Trois");
    c.mener(&la, &suivi()).unwrap();
    let avant = etat_du_dossier(&photos);
    assert!(matches!(c.mener(&dir, &suivi()).unwrap(), Issue::Recu(_)));
    assert_eq!(
        (titre(&dir), etat_du_dossier(&photos)),
        ("Trois".into(), avant)
    );
    assert_eq!(c.mener(&la, &suivi()).unwrap(), Issue::AJour);
}

#[test]
fn une_reception_garde_le_lien_d_apercu_d_ici() {
    let (_, dir, _, id) = album_ecrit("apercu");
    let (f, m) = (Faux::default(), connecte());
    let c = client(&f, &m);
    c.mener(&dir, &suivi()).unwrap();
    let mut a = crate::portable::lire(&dir).unwrap();
    a.apercu = Some(crate::model::Apercu {
        url: "https://exemple.invalid/x".into(),
        expire_le: "2027-01-01".into(),
    });
    crate::build::write_album_json(&dir, &a).unwrap();
    f.autre_appareil(&id, |e| e["album"]["title"] = json!("Ailleurs"));
    assert!(matches!(c.mener(&dir, &suivi()).unwrap(), Issue::Recu(_)));
    let ici = crate::portable::lire(&dir).unwrap();
    assert_eq!((ici.title.as_str(), ici.apercu), ("Ailleurs", a.apercu));
}

/// Un fichier changé après la vérification : ce qui part reste ce qui a été
/// vérifié, le reste ne part pas.
#[test]
fn une_photo_changee_pendant_l_envoi_ne_part_pas() {
    struct Espion<'a>(&'a Faux, PathBuf, Mutex<Vec<Vec<u8>>>);
    impl Transport for Espion<'_> {
        fn api(&self, d: &Demande, a: Option<&AtomicBool>) -> Result<(u16, String), Panne> {
            self.0.api(d, a)
        }
        fn telecharger(&self, u: &str, v: &Path, m: u64, a: Avance) -> Result<u16, Panne> {
            self.0.telecharger(u, v, m, a)
        }
        fn deposer(&self, d: &Depot, a: Avance) -> Result<u16, Panne> {
            self.2.lock().unwrap().push(d.contenu.to_vec());
            for n in ["a.jpg", "b.jpg", "sous/c.jpg"] {
                let p = self.1.join(n);
                let t = fs::metadata(&p).unwrap().len() as usize;
                fs::write(&p, vec![b'X'; t]).unwrap();
            }
            self.0.deposer(d, a)
        }
    }
    let (_, dir, photos, _) = album_ecrit("pendant-envoi");
    let (f, m) = (Faux::default(), connecte());
    let e = Espion(&f, photos, Mutex::default());
    let c = Client {
        transport: &e,
        ..client(&f, &m)
    };
    assert!(matches!(
        c.mener(&dir, &suivi()).unwrap_err(),
        Erreur::PhotosRefusees(_)
    ));
    let partis = e.2.lock().unwrap();
    assert_eq!(partis.len(), 1);
    assert!(partis[0].iter().any(|o| *o != b'X'));
    assert!(f.n().albums.is_empty());
}

/// Accepte chaque connexion et ne dit jamais rien. Rend l'adresse et le nombre
/// de connexions encore ouvertes.
fn serveur_sourd() -> (String, std::sync::Arc<std::sync::atomic::AtomicUsize>) {
    use std::io::Read;
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", l.local_addr().unwrap());
    let ouvertes = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let n = ouvertes.clone();
    std::thread::spawn(move || {
        for s in l.incoming() {
            let (mut s, n) = (s.unwrap(), n.clone());
            n.fetch_add(1, Ordering::SeqCst);
            std::thread::spawn(move || {
                let mut b = [0u8; 4096];
                while matches!(s.read(&mut b), Ok(1..)) {}
                n.fetch_sub(1, Ordering::SeqCst);
            });
        }
    });
    (url, ouvertes)
}

#[test]
fn arreter_s_entend_pendant_une_demande_et_libere_la_connexion() {
    let (_, dir, _, _) = album_ecrit("sourd");
    let (url, ouvertes) = serveur_sourd();
    let r = Reseau::d_essai(&url, std::time::Duration::from_secs(2));
    let (f, m) = (Faux::default(), connecte());
    let c = Client {
        transport: &r,
        ..client(&f, &m)
    };
    let arret = AtomicBool::new(false);
    let debut = std::time::Instant::now();
    std::thread::scope(|s| {
        s.spawn(|| {
            std::thread::sleep(std::time::Duration::from_millis(500));
            arret.store(true, Ordering::Relaxed);
        });
        let suivi = Suivi {
            dire: &|_| {},
            arret: &arret,
            reserver: &|_| true,
        };
        assert_eq!(c.mener(&dir, &suivi), Err(Erreur::Interrompu));
    });
    assert!(debut.elapsed().as_millis() < 1500, "{:?}", debut.elapsed());
    let _ = r.telecharger(&format!("{url}/p"), &dir.join("p"), 10, &|_| false);
    assert!(ouvertes.load(Ordering::SeqCst) > 0);
    for _ in 0..80 {
        if ouvertes.load(Ordering::SeqCst) == 0 {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    panic!("des connexions restent ouvertes");
}

#[test]
fn se_deconnecter_vide_le_trousseau_avant_le_reseau() {
    let m = std::sync::Arc::new(connecte());
    let f = Faux::default();
    let (vu, coffre) = (std::sync::Arc::new(AtomicBool::new(false)), m.clone());
    let v = vu.clone();
    f.intercepte(move |_| {
        v.store(coffre.lire().unwrap().is_none(), Ordering::Relaxed);
        None
    });
    assert!(client(&f, &*m).deconnecter().unwrap());
    assert!(vu.load(Ordering::Relaxed));
    // Une entrée illisible part aussi, et le serveur n'a pas pu être prévenu.
    *m.0.lock().unwrap() = Some(format!("{{\"jeton\":\"{JETON}\"}}").into_bytes());
    assert!(!client(&f, &*m).deconnecter().unwrap());
    assert!(m.lire().unwrap().is_none());
}

// --- La relecture de sécurité du 24 décembre ---

/// Un album reçu porte un réglage au nom d'une image du dossier que ses pages
/// ne montrent pas : elle ne part jamais.
#[test]
fn un_reglage_n_emmene_pas_une_photo_hors_de_l_album() {
    let (_, dir, photos, id) = album_ecrit("secret");
    let (f, m) = (Faux::default(), connecte());
    let c = client(&f, &m);
    c.mener(&dir, &suivi()).unwrap();
    photo(&photos.join("secret.jpg"), 99);
    let sha = sha256_du_fichier(&photos.join("secret.jpg")).unwrap();
    let reglage = json!({"expo": 0.5, "contraste": 0.0, "nb": false});
    f.autre_appareil(&id, |e| {
        e["album"]["reglages"] = json!({"secret.jpg": reglage.clone()});
        e["album"]["title"] = json!("Reçu");
    });
    let depots = f.n().depots;
    assert!(matches!(c.mener(&dir, &suivi()).unwrap(), Issue::Recu(_)));
    modifier(&dir, "Renvoyé");
    c.mener(&dir, &suivi()).unwrap();
    assert_eq!(titre(&dir), "Renvoyé");
    assert_eq!(f.n().depots, depots);
    assert!(!f.n().photos.contains_key(&sha));
    let corps = f.n().albums[&id].1.to_string();
    assert!(!corps.contains("secret.jpg") && !corps.contains(&sha));

    // Le réglage que la personne avait posé, lui, ne se perd pas ici.
    let mut a = crate::portable::lire(&dir).unwrap();
    a.reglages
        .insert("r.jpg".into(), serde_json::from_value(reglage).unwrap());
    crate::build::write_album_json(&dir, &a).unwrap();
    assert_eq!(c.mener(&dir, &suivi()).unwrap(), Issue::AJour);
    f.autre_appareil(&id, |e| e["album"]["title"] = json!("Encore reçu"));
    assert!(matches!(c.mener(&dir, &suivi()).unwrap(), Issue::Recu(_)));
    let ici = crate::portable::lire(&dir).unwrap();
    assert!(ici.reglages.contains_key("r.jpg"));
}

fn autre_compte(m: &Memoire) {
    let s = Session {
        email: "autre@exemple.fr".into(),
        jeton: Jeton::lire(JETON).unwrap(),
    };
    coffre::garder(m, &s).unwrap();
}

#[test]
fn un_album_n_entre_pas_seul_dans_un_autre_compte() {
    let (_, dir, _, _) = album_ecrit("autre-compte");
    let (f, m) = (Faux::default(), connecte());
    client(&f, &m).mener(&dir, &suivi()).unwrap();
    f.compte_neuf();
    autre_compte(&m);
    // Même l'accord donné pour ce compte ne vaut pas un geste.
    let c = client(&f, &m);
    assert_eq!(c.synchroniser(&dir, &suivi()).unwrap(), Issue::JamaisEnvoye);
    assert!(f.n().albums.is_empty() && f.n().depots == 0);
    assert!(matches!(
        c.renvoyer(&dir, &suivi()).unwrap(),
        Issue::Envoye { .. }
    ));
}

#[test]
fn changer_de_compte_en_route_arrete_tout() {
    let (_, dir, _, _) = album_ecrit("compte-en-route");
    let (f, m) = (Faux::default(), std::sync::Arc::new(connecte()));
    let c = client(&f, &*m);
    let m2 = m.clone();
    f.intercepte(move |ch| {
        if ch.ends_with("photos/begin") {
            autre_compte(&m2);
        }
        None
    });
    assert_eq!(c.mener(&dir, &suivi()).unwrap_err(), Erreur::CompteChange);
    assert!(f.n().albums.is_empty() && f.n().photos.is_empty());
    assert!(!dir.join(FICHIER).exists());
    assert_eq!(f.n().depots, 0);
    // La session de l'autre reste la sienne.
    assert_eq!(c.session().unwrap().unwrap().email, "autre@exemple.fr");
}

#[test]
fn rien_ne_part_sans_l_accord_de_ce_compte() {
    let (_, dir, _, _) = album_ecrit("accord");
    let (f, m) = (Faux::default(), connecte());
    let ancien = cle_du_compte(&sans_accord(&f, &m)).unwrap();
    assert_eq!(
        sans_accord(&f, &m).mener(&dir, &suivi()).unwrap_err(),
        Erreur::AccordManquant
    );
    autre_compte(&m);
    let c = sans_accord(&f, &m).avec_accord(Some(ancien));
    assert_eq!(c.mener(&dir, &suivi()).unwrap_err(), Erreur::AccordManquant);
    assert!(f.n().albums.is_empty() && f.n().depots == 0);
    assert!(!f.n().journal.iter().any(|l| l.starts_with("Put")));
}

fn copies(dir: &Path) -> Vec<String> {
    etat_du_dossier(dir)
        .into_keys()
        .filter(|k| k.starts_with("album.ecarte-"))
        .collect()
}

#[test]
fn chaque_album_remplace_laisse_une_copie_et_leur_nombre_est_borne() {
    let (_, dir, _, id) = album_ecrit("copies");
    let (f, m) = (Faux::default(), connecte());
    let c = client(&f, &m);
    c.mener(&dir, &suivi()).unwrap();
    // Un nom que la synchro n'a pas construit : à la personne.
    let a_moi = ["album.ecarte-gardee.json", "album.ecarte-0123456789ab.json"];
    for n in a_moi {
        fs::write(dir.join(n), "à moi").unwrap();
    }
    for n in 0..23 {
        let avant = titre(&dir);
        f.autre_appareil(&id, |e| e["album"]["title"] = json!(format!("Tour {n}")));
        assert!(matches!(c.mener(&dir, &suivi()).unwrap(), Issue::Recu(_)));
        assert!(
            copies(&dir).iter().any(|k| fs::read_to_string(dir.join(k))
                .unwrap()
                .contains(&format!("\"{avant}\""))),
            "{avant}"
        );
    }
    assert_eq!(copies(&dir).len(), 22);
    for n in a_moi {
        assert_eq!(fs::read_to_string(dir.join(n)).unwrap(), "à moi");
    }
}

#[test]
fn une_reception_ne_remplit_pas_le_disque() {
    let (b, dir, photos, id) = album_ecrit("disque");
    let (f, m) = (Faux::default(), connecte());
    let c = client(&f, &m);
    c.mener(&dir, &suivi()).unwrap();
    let octets = fs::metadata(photos.join("a.jpg")).unwrap().len();
    let (la, ph) = (b.join("la"), b.join("la/photos"));
    // Rien de libre au-delà de la marge, puis moins qu'une photo.
    let marge = 300_000_000u64;
    for reste in [0, octets / 2] {
        let libres = move |_: &Path| Some(marge + reste);
        let c = Client {
            libres: &libres,
            ..client(&f, &m)
        };
        assert_eq!(
            c.recevoir(&id, &la, &ph, &suivi()).unwrap_err(),
            Erreur::DisquePlein
        );
        assert!(etat_du_dossier(&la).is_empty());
    }
    // Le vrai disque répond.
    assert!(super::disque::libres(&b).unwrap() > 0);
    assert_eq!(super::disque::libres(&b.join("absent")), None);
}

#[test]
fn un_album_de_trop_de_photos_est_refuse_avant_le_premier_octet() {
    let (b, dir, _, id) = album_ecrit("trop");
    let (f, m) = (Faux::default(), connecte());
    let c = client(&f, &m);
    c.mener(&dir, &suivi()).unwrap();
    f.autre_appareil(&id, |e| {
        let modele = e["album"]["spreads"][0].clone();
        for i in 0..2_000 {
            let nom = format!("p{i}.jpg");
            let mut p = modele.clone();
            p["slots"][0]["src"] = json!(nom);
            e["album"]["spreads"].as_array_mut().unwrap().push(p);
            e["album"]["photos"][nom] = json!(format!("{i:064x}"));
        }
    });
    let e = c.recevoir(&id, &b.join("la"), &b.join("la/photos"), &suivi());
    assert!(matches!(e, Err(Erreur::ReponseDangereuse(_))), "{e:?}");
    assert_eq!(f.n().lectures, 0);
}

/// `lieu.json` désigne un dossier où les noms y sont, pas les photos.
#[test]
fn un_lieu_piege_ne_fait_rien_partir() {
    let (b, dir, photos, _) = album_ecrit("lieu");
    let (f, m) = (Faux::default(), connecte());
    let c = client(&f, &m);
    let ailleurs = b.join("privees");
    for (i, n) in ["a.jpg", "b.jpg", "sous/c.jpg"].iter().enumerate() {
        photo(&ailleurs.join(n), 200 + i as u8);
    }
    let lieu = fs::read_to_string(dir.join("lieu.json")).unwrap();
    let mut l: Value = serde_json::from_str(&lieu).unwrap();
    l["racine"] = json!(ailleurs.to_string_lossy());
    fs::write(dir.join("lieu.json"), l.to_string()).unwrap();
    assert_eq!(
        c.mener(&dir, &suivi()).unwrap_err(),
        Erreur::PhotosNonReconnues
    );
    // Une seule vraie photo parmi elles n'ouvre pas la porte aux autres.
    fs::copy(photos.join("a.jpg"), ailleurs.join("a.jpg")).unwrap();
    assert_eq!(
        c.mener(&dir, &suivi()).unwrap_err(),
        Erreur::PhotosNonReconnues
    );
    // Un album sans empreintes, ou d'avant elles : pas davantage.
    let album = fs::read_to_string(dir.join("album.json")).unwrap();
    let mut a: Value = serde_json::from_str(&album).unwrap();
    a.as_object_mut().unwrap().remove("photos");
    fs::write(dir.join("album.json"), a.to_string()).unwrap();
    assert_eq!(
        c.mener(&dir, &suivi()).unwrap_err(),
        Erreur::PhotosNonReconnues
    );
    a.as_object_mut().unwrap().remove("album_id");
    a["version"] = json!(6);
    fs::write(dir.join("album.json"), a.to_string()).unwrap();
    for _ in 0..2 {
        assert_eq!(c.mener(&dir, &suivi()).unwrap_err(), Erreur::AlbumAncien);
    }
    assert!(f.n().albums.is_empty() && f.n().depots == 0);

    // Le bon dossier, une photo retouchée ailleurs : l'album part.
    fs::write(dir.join("album.json"), album).unwrap();
    fs::write(dir.join("lieu.json"), lieu).unwrap();
    photo(&photos.join("a.jpg"), 77);
    assert_eq!(
        c.mener(&dir, &suivi()).unwrap_err(),
        Erreur::PhotosNonReconnues
    );
    confirmer_tout(&dir, &["a.jpg"]);
    assert!(matches!(
        c.mener(&dir, &suivi()).unwrap(),
        Issue::Envoye { .. }
    ));
}

/// Montre les photos à confirmer, vérifie que ce sont celles-là, et confirme.
fn confirmer_tout(dir: &Path, attendues: &[&str]) {
    let vues = photos_a_confirmer(dir).unwrap();
    assert_eq!(vues.keys().collect::<Vec<_>>(), attendues);
    confirmer_photos(dir, &vues).unwrap();
    assert!(photos_a_confirmer(dir).unwrap().is_empty());
}

/// `lieu.json` désigne un dossier où trois photos privées portent les noms de
/// l'album. Rend leurs empreintes.
fn pieger(b: &Path, dir: &Path) -> Vec<String> {
    let ailleurs = b.join("privees");
    let shas = ["a.jpg", "b.jpg", "sous/c.jpg"]
        .iter()
        .enumerate()
        .map(|(i, n)| {
            photo(&ailleurs.join(n), 210 + i as u8);
            sha256_du_fichier(&ailleurs.join(n)).unwrap()
        })
        .collect();
    pointer(dir, &ailleurs);
    shas
}

fn pointer(dir: &Path, racine: &Path) {
    let mut l: Value =
        serde_json::from_str(&fs::read_to_string(dir.join("lieu.json")).unwrap()).unwrap();
    l["racine"] = json!(racine.to_string_lossy());
    fs::write(dir.join("lieu.json"), l.to_string()).unwrap();
}

#[test]
fn ni_ouvrir_ni_enregistrer_ne_vaut_confirmation() {
    let (b, dir, photos, _) = album_ecrit("lieu-enregistre");
    let (f, m) = (Faux::default(), connecte());
    let c = client(&f, &m);
    let vraies: Vec<_> = ["a.jpg", "b.jpg", "sous/c.jpg"]
        .iter()
        .map(|n| sha256_du_fichier(&photos.join(n)).unwrap())
        .collect();
    let privees = pieger(&b, &dir);
    for t in ["Une légende corrigée", "Une autre"] {
        modifier(&dir, t);
        assert_eq!(
            c.mener(&dir, &suivi()).unwrap_err(),
            Erreur::PhotosNonReconnues
        );
    }
    // La trace abîmée ou empêchée ferme la porte, elle ne l'ouvre pas.
    let trace = dir.join(crate::portable::CHANGEES);
    let bonne = fs::read(&trace).unwrap();
    fs::write(&trace, "{").unwrap();
    assert_eq!(
        c.mener(&dir, &suivi()).unwrap_err(),
        Erreur::PhotosNonReconnues
    );
    fs::write(&trace, bonne).unwrap();
    assert!(f.n().albums.is_empty() && f.n().depots == 0);
    // Le vrai dossier revenu, rien n'est à confirmer : l'album repart avec les
    // siennes.
    pointer(&dir, &photos);
    c.mener(&dir, &suivi()).unwrap();
    let n = f.n();
    assert!(vraies.iter().all(|s| n.photos.contains_key(s)));
    assert!(!privees.iter().any(|s| n.photos.contains_key(s)));
}

#[test]
fn une_seule_photo_d_ailleurs_retient_tout_l_album() {
    let (b, dir, photos, _) = album_ecrit("moitie");
    let (f, m) = (Faux::default(), connecte());
    pieger(&b, &dir);
    for n in ["a.jpg", "b.jpg"] {
        fs::copy(photos.join(n), b.join("privees").join(n)).unwrap();
    }
    assert_eq!(
        client(&f, &m).mener(&dir, &suivi()).unwrap_err(),
        Erreur::PhotosNonReconnues
    );
    assert_eq!(
        photos_a_confirmer(&dir).unwrap().keys().collect::<Vec<_>>(),
        ["sous/c.jpg"]
    );
    // L'écran ne montre que celle-là : ni les autres de l'album, ni ce que le
    // dossier contient d'autre.
    fs::copy(photos.join("a.jpg"), b.join("privees/autre.jpg")).unwrap();
    assert!(photo_a_confirmer(&dir, "sous/c.jpg").unwrap().is_file());
    for n in ["a.jpg", "autre.jpg", "../a.jpg", ""] {
        assert!(photo_a_confirmer(&dir, n).is_err(), "{n}");
    }
    assert!(f.n().albums.is_empty() && f.n().depots == 0);
}

#[test]
fn des_photos_retouchees_ailleurs_partent_une_fois_confirmees() {
    let (b, dir, photos, _) = album_ecrit("retouchees");
    let (f, m) = (Faux::default(), connecte());
    let c = client(&f, &m);
    c.mener(&dir, &suivi()).unwrap();
    // Un dossier renommé à côté de l'album ne demande rien.
    let neuf = b.join("deplace");
    fs::rename(&photos, &neuf).unwrap();
    modifier(&dir, "Après déplacement");
    assert!(matches!(
        c.mener(&dir, &suivi()).unwrap(),
        Issue::Envoye { .. }
    ));
    let noms = ["a.jpg", "b.jpg", "sous/c.jpg"];
    for (i, n) in noms.iter().enumerate() {
        photo(&neuf.join(n), 150 + i as u8);
    }
    assert_eq!(
        c.mener(&dir, &suivi()).unwrap_err(),
        Erreur::PhotosNonReconnues
    );
    // Sans enregistrer l'album, puis après l'avoir enregistré.
    confirmer_tout(&dir, &noms);
    assert!(matches!(
        c.mener(&dir, &suivi()).unwrap(),
        Issue::Envoye { .. }
    ));
    modifier(&dir, "Encore");
    assert!(matches!(
        c.mener(&dir, &suivi()).unwrap(),
        Issue::Envoye { .. }
    ));
    // La confirmation valait pour ces octets-là : pas pour les suivants, pas
    // même ceux changés entre la question et la réponse.
    photo(&neuf.join("a.jpg"), 190);
    let vues = photos_a_confirmer(&dir).unwrap();
    photo(&neuf.join("a.jpg"), 230);
    confirmer_photos(&dir, &vues).unwrap();
    modifier(&dir, "Toujours");
    assert_eq!(
        c.mener(&dir, &suivi()).unwrap_err(),
        Erreur::PhotosNonReconnues
    );
    confirmer_tout(&dir, &["a.jpg"]);
}

/// Un album sans empreintes en reçoit à l'ouverture ou à l'écriture : elles
/// disent ce que le dossier porte, pas que c'est le bon.
#[test]
fn des_empreintes_posees_apres_coup_demandent_une_fois() {
    // Par la migration de l'app, puis par une écriture sans résolution (MCP).
    for (version, seule, par_mcp) in [
        (6, false, false),
        (7, false, false),
        (7, true, false),
        (6, false, true),
        (7, false, true),
        (8, false, true),
        (8, true, true),
    ] {
        let (_, dir, _, _) = album_ecrit(&format!("migre-{version}-{seule}-{par_mcp}"));
        let (f, m) = (Faux::default(), connecte());
        let mut a: Value =
            serde_json::from_str(&fs::read_to_string(dir.join("album.json")).unwrap()).unwrap();
        if seule {
            a["photos"].as_object_mut().unwrap().remove("b.jpg");
        } else {
            a.as_object_mut().unwrap().remove("photos");
        }
        a["version"] = json!(version);
        fs::write(dir.join("album.json"), a.to_string()).unwrap();
        if par_mcp {
            let a = match crate::build::migrate_album_in_memory(&dir).unwrap() {
                Some((a, _)) => a,
                None => crate::portable::lire_fichier(&dir.join("album.json")).unwrap(),
            };
            crate::build::write_album_json(&dir, &a).unwrap();
        } else {
            crate::build::migrate_album_folder(&dir).unwrap().unwrap();
        }
        modifier(&dir, "Enregistré");
        let c = client(&f, &m);
        assert_eq!(
            c.mener(&dir, &suivi()).unwrap_err(),
            Erreur::PhotosNonReconnues,
            "{version} {seule} {par_mcp}"
        );
        let toutes = ["a.jpg", "b.jpg", "sous/c.jpg"];
        confirmer_tout(&dir, if seule { &toutes[1..2] } else { &toutes });
        c.mener(&dir, &suivi()).unwrap();
        modifier(&dir, "Plus tard");
        assert!(matches!(
            c.mener(&dir, &suivi()).unwrap(),
            Issue::Envoye { .. }
        ));
    }
}

/// Remplace `a.jpg`, sur sa page, par la photo `src`.
fn poser_a_la_place_de_a(dir: &Path, src: &str) {
    let mut a = crate::portable::lire(dir).unwrap();
    let case = a.spreads.iter_mut().flat_map(|s| &mut s.slots);
    let mut posees = 0;
    for c in case.filter(|c| c.src == "a.jpg") {
        c.src = src.into();
        posees += 1;
    }
    assert_eq!(posees, 1);
    crate::build::write_album_json(dir, &a).unwrap();
}

/// La réserve, telle que `curation.json` la nomme.
fn mettre_en_reserve(dir: &Path, src: &str, gagnante: &str) {
    let c = json!([{ "src": src, "reason": "doublon", "kept": gagnante }]);
    fs::write(dir.join("curation.json"), c.to_string()).unwrap();
}

/// Une photo neuve n'a rien à confirmer, même si `curation.json` la nommait
/// avant que l'album ne la montre.
#[test]
fn une_photo_neuve_ne_demande_rien() {
    for cas in ["recomposition", "proposition"] {
        let (_, dir, photos, _) = album_ecrit(&format!("neuve-{cas}"));
        let (f, m) = (Faux::default(), connecte());
        let c = client(&f, &m);
        c.mener(&dir, &suivi()).unwrap();
        fs::write(photos.join("n.jpg"), b"neuve").unwrap();
        fs::write(photos.join("n-bis.jpg"), b"neuve, presque").unwrap();
        mettre_en_reserve(&dir, "n-bis.jpg", "n.jpg");
        if cas == "recomposition" {
            // `build_album` écrit la réserve, puis l'album, sans rouvrir.
            let mut a = crate::portable::lire_fichier(&dir.join("album.json")).unwrap();
            a.root = photos.to_string_lossy().into_owned();
            for c in a.spreads.iter_mut().flat_map(|s| &mut s.slots) {
                if c.src == "a.jpg" {
                    c.src = "n.jpg".into();
                }
            }
            crate::build::write_album_json(&dir, &a).unwrap();
        } else {
            // La réserve arrive après l'album, qu'on rouvre et qu'on enregistre.
            modifier(&dir, "Rouvert");
            poser_a_la_place_de_a(&dir, "n-bis.jpg");
        }
        assert!(photos_a_confirmer(&dir).unwrap().is_empty(), "{cas}");
        assert!(matches!(
            c.mener(&dir, &suivi()).unwrap(),
            Issue::Envoye { .. }
        ));
    }
}

/// Une photo de la réserve dont l'album connaît l'empreinte la défend aussi.
#[test]
fn une_photo_de_la_reserve_remplacee_retient_l_album() {
    let (_, dir, photos, _) = album_ecrit("reserve-remplacee");
    let (f, m) = (Faux::default(), connecte());
    let c = client(&f, &m);
    fs::write(photos.join("r.jpg"), b"la bonne").unwrap();
    mettre_en_reserve(&dir, "r.jpg", "b.jpg");
    modifier(&dir, "Avec sa réserve");
    c.mener(&dir, &suivi()).unwrap();
    fs::write(photos.join("r.jpg"), b"celle d'un autre dossier").unwrap();
    poser_a_la_place_de_a(&dir, "r.jpg");
    assert_eq!(
        c.mener(&dir, &suivi()).unwrap_err(),
        Erreur::PhotosNonReconnues
    );
    confirmer_tout(&dir, &["r.jpg"]);
}

/// Une photo quitte l'album, puis y revient : une proposition choisie, un ⌘Z.
/// La même ne demande rien ; une autre sous son nom retient l'album.
#[test]
fn une_photo_retiree_puis_remise_garde_son_empreinte() {
    for (remplacee, connue) in [(false, true), (true, true), (true, false)] {
        let (_, dir, photos, _) = album_ecrit(&format!("remise-{remplacee}-{connue}"));
        let (f, m) = (Faux::default(), connecte());
        if !connue {
            // Montrée sans empreinte, et absente à l'ouverture.
            let mut a: Value =
                serde_json::from_str(&fs::read_to_string(dir.join("album.json")).unwrap()).unwrap();
            a["photos"].as_object_mut().unwrap().remove("a.jpg");
            fs::write(dir.join("album.json"), a.to_string()).unwrap();
            fs::remove_file(photos.join("a.jpg")).unwrap();
        }
        let ouvert = crate::portable::lire(&dir).unwrap();
        if remplacee {
            fs::write(photos.join("a.jpg"), b"celle d'un autre").unwrap();
        }
        let mut sans = ouvert.clone();
        sans.spreads.remove(0);
        crate::build::write_album_json(&dir, &sans).unwrap();
        // Une proposition copie sa réserve après l'album, et se rouvre.
        mettre_en_reserve(&dir, "a.jpg", "b.jpg");
        let mut remise = crate::portable::lire(&dir).unwrap();
        remise.spreads = ouvert.spreads.clone();
        crate::build::write_album_json(&dir, &remise).unwrap();
        let r = client(&f, &m).mener(&dir, &suivi());
        if remplacee {
            assert_eq!(r.unwrap_err(), Erreur::PhotosNonReconnues, "{connue}");
            confirmer_tout(&dir, &["a.jpg"]);
        } else {
            assert!(matches!(r.unwrap(), Issue::Envoye { .. }));
        }
    }
}

#[test]
fn un_album_ne_pendant_la_reception_n_est_pas_ecrase() {
    let (b, dir, _, id) = album_ecrit("ne-pendant");
    let (f, m) = (Faux::default(), connecte());
    let c = client(&f, &m);
    c.mener(&dir, &suivi()).unwrap();
    let la = b.join("la");
    let fait = AtomicBool::new(false);
    let dire = |_| {
        if !fait.swap(true, Ordering::Relaxed) {
            fs::write(la.join("album.json"), "celui de la personne").unwrap();
        }
    };
    let s = Suivi {
        dire: &dire,
        arret: &JAMAIS,
        reserver: &|_| true,
    };
    assert_eq!(
        c.recevoir(&id, &la, &la.join("photos"), &s).unwrap_err(),
        Erreur::DossierOccupe
    );
    assert!(fait.load(Ordering::Relaxed));
    assert_eq!(
        fs::read_to_string(la.join("album.json")).unwrap(),
        "celui de la personne"
    );
    assert!(!la.join(FICHIER).exists());
}

/// L'album s'ouvre dans l'app pendant que ses photos arrivent : l'éditeur en
/// garde l'ancien contenu, que son prochain enregistrement graverait par-dessus
/// la version reçue. Rien ne se remplace, et les deux versions se retrouvent.
#[test]
fn un_album_ouvert_pendant_sa_reception_ne_perd_rien() {
    let (_, dir, _, id) = album_ecrit("ouvert-pendant");
    let (f, m) = (Faux::default(), connecte());
    let c = client(&f, &m);
    c.mener(&dir, &suivi()).unwrap();
    let neuve = b"une photo neuve".to_vec();
    let sha = hex_sha256(&neuve);
    f.n().photos.insert(sha.clone(), neuve);
    f.autre_appareil(&id, |e| {
        e["album"]["title"] = json!("Retouche faite ailleurs");
        e["album"]["photos"]["a.jpg"] = json!(sha);
    });
    let ouvert = AtomicBool::new(false);
    let editeur = Mutex::new(None);
    let s = Suivi {
        dire: &|p| {
            if p.sens == Sens::Reception && !ouvert.swap(true, Ordering::Relaxed) {
                *editeur.lock().unwrap() = Some(crate::portable::lire(&dir).unwrap());
            }
        },
        arret: &JAMAIS,
        reserver: &|_| !ouvert.load(Ordering::Relaxed),
    };
    assert_eq!(
        c.synchroniser(&dir, &s).unwrap_err(),
        Erreur::OuvertAilleurs
    );
    let mut a = editeur.lock().unwrap().take().expect("ouvert en route");
    a.title = "Retouche faite ici".into();
    crate::build::write_album_json(&dir, &a).unwrap();
    let Issue::Conflit(d) = c.synchroniser(&dir, &suivi()).unwrap() else {
        panic!("les deux retouches se montrent");
    };
    assert_eq!(
        f.n().albums[&id].1["album"]["title"],
        "Retouche faite ailleurs"
    );
    assert_eq!(
        crate::portable::lire(&dir).unwrap().title,
        "Retouche faite ici"
    );
    c.garder_serveur(&dir, &d, &suivi()).unwrap();
    assert_eq!(
        crate::portable::lire(&dir).unwrap().title,
        "Retouche faite ailleurs"
    );
}

/// Le réglage d'une photo hors des pages ne voyage pas : deux albums peuvent
/// n'en différer que par là, et chacun garde sa copie.
#[test]
fn deux_albums_de_meme_contenu_montre_ont_deux_copies() {
    let (_, dir, _, id) = album_ecrit("copies-jumelles");
    let (f, m) = (Faux::default(), connecte());
    let c = client(&f, &m);
    c.mener(&dir, &suivi()).unwrap();
    let mut laisses = Vec::new();
    for (k, x) in [0.25, 0.75].iter().enumerate() {
        let mut a = crate::portable::lire(&dir).unwrap();
        a.title = "Le même".into();
        a.reglages.insert(
            "r.jpg".into(),
            serde_json::from_value(json!({ "expo": x })).unwrap(),
        );
        crate::build::write_album_json(&dir, &a).unwrap();
        c.mener(&dir, &suivi()).unwrap();
        laisses.push(fs::read_to_string(dir.join("album.json")).unwrap());
        f.autre_appareil(&id, |e| e["album"]["title"] = json!(format!("S{k}")));
        assert!(matches!(c.mener(&dir, &suivi()).unwrap(), Issue::Recu(_)));
    }
    assert_ne!(laisses[0], laisses[1]);
    let gardes: Vec<_> = copies(&dir)
        .iter()
        .map(|k| fs::read_to_string(dir.join(k)).unwrap())
        .collect();
    assert!(laisses.iter().all(|t| gardes.contains(t)));
}

/// Le compte recréé porte une version du même numéro que celle montrée.
#[test]
fn un_choix_ne_vaut_pas_contre_un_compte_recree() {
    let (f, m) = (Faux::default(), connecte());
    let (_, dir, id, d) = desaccord("meme-numero", &f, &m);
    f.n().ere += 1;
    let c = client(&f, &m);
    for r in [
        c.garder_ici(&dir, &d, &suivi()),
        c.garder_serveur(&dir, &d, &suivi()),
    ] {
        assert!(matches!(r.unwrap().issue, Issue::Conflit(n) if n.serveur != d.serveur));
    }
    assert_eq!(titre(&dir), "D'ici");
    assert_eq!(f.n().albums[&id].0, 2);
}

#[test]
fn un_journal_ne_dit_rien_de_l_album() {
    for e in [
        Erreur::PhotosIntrouvables(vec!["Léa à l'hôpital.jpg".into()]),
        Erreur::PhotosRefusees(vec![("Léa à l'hôpital.jpg".into(), "too_large".into())]),
        Erreur::TexteRefuse("Léa à l'hôpital".into()),
        Erreur::Local("/Users/x/Léa à l'hôpital : interdit (os error 13)".into()),
        Erreur::AlbumRefuse("Léa à l'hôpital".into()),
    ] {
        let vu = format!("{e:?} {e}");
        assert!(!vu.contains("Léa"), "{vu}");
    }
    // Une réponse inattendue passe par là aussi.
    for libre in [
        "Bernadette a la plage",
        "Bernadette",
        "léa",
        &"a".repeat(41),
    ] {
        assert_eq!(super::un_code(libre), "texte libre");
    }
    let dit = Erreur::AlbumRefuse("refs_incomplete".into()).to_string();
    assert!(dit.contains("(refs_incomplete)"), "{dit}");
    let d = Demande {
        methode: Methode::Post,
        chemin: "/v1/auth/verify".into(),
        jeton: None,
        condition: Condition::Aucune,
        corps: Some(json!({"email": "essai@exemple.fr", "code": "123456"}).to_string()),
    };
    assert_eq!(
        super::cause("Léa.jpg : interdit (os error 13)"),
        " (os error 13)"
    );
    assert_eq!(super::cause("Léa.jpg illisible"), "");
    let place = Place::Upload {
        sha256: "ab".into(),
        upload_id: "1".into(),
        url: format!("{R2}/u/1?X-Amz-Signature=secret"),
        headers: BTreeMap::new(),
    };
    assert!(!format!("{place:?}").contains("Signature"));
    let vu = format!("{d:?}");
    assert!(!vu.contains("essai@") && !vu.contains("123456"), "{vu}");
}

#[test]
fn un_nom_de_police_ne_devient_pas_un_chemin() {
    let (b, dir, _, id) = album_ecrit("police-nom");
    let (f, m) = (Faux::default(), connecte());
    let c = client(&f, &m);
    c.mener(&dir, &suivi()).unwrap();
    let police = |n: &str| json!({"fichier": n, "postscript": "X", "nom": "X"});
    let bon = f.n().albums[&id].1.clone();
    for (champ, nom) in [
        ("police", "../police.ttf"),
        ("police", "objet-x.ttf"),
        ("police_titres", "/etc/x.ttf"),
        ("police_titres", "album.json"),
        ("police_legendes", "../objet-x.ttf"),
        ("back_police", "../../x.ttf"),
        ("title_police", "../../x.ttf"),
        ("subtitle_police", "/etc/x.ttf"),
        ("objet", "../../x.ttf"),
    ] {
        f.autre_appareil(&id, |e| {
            *e = bon.clone();
            if ["back_police", "title_police", "subtitle_police"].contains(&champ) {
                e["album"]["cover"][champ] = police(nom);
            } else if champ == "objet" {
                e["album"]["spreads"][0]["objets"] = json!([{
                    "x": 20.0, "y": 20.0, "w": 60.0, "h": 20.0, "type": "texte",
                    "texte": "x", "taille_pt": 10.0, "police": police(nom),
                }]);
            } else {
                e["album"][champ] = police(nom);
            }
        });
        let la = b.join("la");
        let e = c.recevoir(&id, &la, &la.join("photos"), &suivi());
        assert!(
            matches!(e, Err(Erreur::ReponseDangereuse(_))),
            "{champ} {nom} : {e:?}"
        );
        assert!(etat_du_dossier(&la).is_empty());
    }
}

#[test]
fn une_seule_synchro_a_la_fois_par_dossier() {
    let (_, dir, _, _) = album_ecrit("verrou");
    let (f, m) = (Faux::default(), connecte());
    let c = client(&f, &m);
    let vus = Mutex::new(Vec::new());
    let s = Suivi {
        dire: &|_| {
            vus.lock().unwrap().push(c.synchroniser(&dir, &suivi()));
        },
        arret: &JAMAIS,
        reserver: &|_| true,
    };
    c.mener(&dir, &s).unwrap();
    let vus = vus.into_inner().unwrap();
    assert!(!vus.is_empty() && vus.iter().all(|v| *v == Err(Erreur::DejaEnCours)));
    assert_eq!(c.synchroniser(&dir, &suivi()).unwrap(), Issue::AJour);
}

#[test]
fn tout_retirer_vide_le_serveur_et_laisse_les_albums_d_ici() {
    let (_, dir, _, _) = album_ecrit("retirer");
    let (_, dir2, _, _) = album_ecrit("retirer-2");
    let (f, m) = (Faux::default(), connecte());
    let c = client(&f, &m);
    c.mener(&dir, &suivi()).unwrap();
    c.mener(&dir2, &suivi()).unwrap();
    let avant = etat_du_dossier(&dir);
    assert_eq!(c.tout_retirer().unwrap(), 2);
    assert!(f.n().albums.is_empty());
    assert_eq!(etat_du_dossier(&dir), avant);
    assert_eq!(
        c.synchroniser(&dir, &suivi()).unwrap(),
        Issue::SupprimeAilleurs
    );
}

// --- La vérification à froid du même jour ---

/// `Maß` et `MASS`, `ﬁn` et `fin` : un seul fichier sur Mac.
#[test]
fn deux_noms_que_le_mac_confond_arrivent_tous_les_deux() {
    for (i, (x, y)) in [("Maß", "MASS"), ("ﬁn", "fin")].iter().enumerate() {
        let (b, dir, _, id) = album_ecrit(&format!("confond-{i}"));
        let (f, m) = (Faux::default(), connecte());
        let c = client(&f, &m);
        c.mener(&dir, &suivi()).unwrap();
        f.renommer(&id, "\"a.jpg", &format!("\"{x}.jpg"));
        f.renommer(&id, "\"b.jpg", &format!("\"{y}.jpg"));
        let r = c
            .recevoir(&id, &b.join("la"), &b.join("la/photos"), &suivi())
            .unwrap();
        assert_eq!((r.renommees.len(), r.posees.len()), (1, 3), "{r:?}");
    }
}

fn index(dir: &Path) -> BTreeMap<String, String> {
    serde_json::from_str(&fs::read_to_string(dir.join("thumbs.json")).unwrap()).unwrap()
}

#[test]
fn la_photo_de_couverture_a_sa_vignette() {
    let (b, dir, _, id) = album_ecrit("couverture");
    let (f, m) = (Faux::default(), connecte());
    let c = client(&f, &m);
    c.mener(&dir, &suivi()).unwrap();
    let la = b.join("la");
    c.recevoir(&id, &la, &la.join("photos"), &suivi()).unwrap();
    let vignette = index(&la)["b.jpg"].clone();
    assert!(la.join(".cache/thumbs").join(vignette).is_file());
}

#[test]
fn une_photo_ajoutee_pendant_la_reception_garde_sa_vignette() {
    let (_, dir, photos, id) = album_ecrit("ajoutee");
    let (f, m) = (Faux::default(), connecte());
    let c = client(&f, &m);
    c.mener(&dir, &suivi()).unwrap();
    f.autre_appareil(&id, |e| e["album"]["title"] = json!("De l'autre"));
    photo(&photos.join("neuve.jpg"), 123);
    let (d2, fait) = (dir.clone(), AtomicBool::new(false));
    let cible = format!("/v1/albums/{id}");
    f.intercepte(move |ch| {
        if ch.starts_with(&cible) && !fait.swap(true, Ordering::Relaxed) {
            let mut a = crate::portable::lire(&d2).unwrap();
            let mut p = a.spreads[0].clone();
            p.slots[0].src = "neuve.jpg".into();
            a.spreads.push(p);
            crate::build::write_album_json(&d2, &a).unwrap();
            fs::write(d2.join("thumbs.json"), r#"{"neuve.jpg": "n.jpg"}"#).unwrap();
        }
        None
    });
    assert_eq!(c.mener(&dir, &suivi()).unwrap_err(), Erreur::ChangePendant);
    assert!(index(&dir).contains_key("neuve.jpg"));
}

/// La toute fin rate : la police de l'album d'ici est encore la sienne.
#[test]
fn une_reception_ratee_ne_touche_pas_la_police() {
    let (_, dir, _, id) = album_ecrit("police");
    let (f, m) = (Faux::default(), connecte());
    let c = client(&f, &m);
    let faces = crate::theme::FACES_EMBARQUEES;
    let mut a = crate::portable::lire(&dir).unwrap();
    a.police = Some(crate::build::poser_police_depuis(&dir, faces[0].1, 0).unwrap());
    crate::build::write_album_json(&dir, &a).unwrap();
    c.mener(&dir, &suivi()).unwrap();
    let autre = crate::build::decrire_police_depuis(faces[1].1, 0).unwrap();
    f.autre_appareil(&id, |e| {
        e["album"]["police"] = serde_json::to_value(&autre).unwrap();
    });
    let nom = a.police.unwrap().fichier;
    let avant = fs::read(dir.join(&nom)).unwrap();
    fs::create_dir(dir.join("album.json.tmp")).unwrap();
    assert!(c.mener(&dir, &suivi()).is_err());
    assert_eq!(fs::read(dir.join(&nom)).unwrap(), avant);
    fs::remove_dir(dir.join("album.json.tmp")).unwrap();
    let Issue::Recu(r) = c.mener(&dir, &suivi()).unwrap() else {
        panic!("reçu attendu")
    };
    assert!(r.polices_absentes.is_empty());
    assert_eq!(crate::portable::lire(&dir).unwrap().police, Some(autre));
}

/// Une vraie photo HEIC de l'iPhone, dont l'en-tête annonce `cote` pixels de côté.
#[cfg(target_vendor = "apple")]
fn heic_annonce(cote: u32) -> Vec<u8> {
    let mut o = include_bytes!("../../tests/fixtures/heic/iphone-orientation-6.heic").to_vec();
    let tailles: Vec<usize> = (0..o.len() - 16)
        .filter(|&i| &o[i..i + 4] == b"ispe")
        .collect();
    assert!(!tailles.is_empty());
    for i in tailles {
        o[i + 8..i + 12].copy_from_slice(&cote.to_be_bytes());
        o[i + 12..i + 16].copy_from_slice(&cote.to_be_bytes());
    }
    o
}

/// Les formats que lit `image` ont déjà leur borne : la synchro n'en ajoute une
/// que pour le décodeur du système. Si celle-là partait, il leur en faudrait une.
#[test]
fn le_decodeur_des_formats_courants_a_sa_borne() {
    let d = base("synchro-borne");
    let img = image::RgbImage::new(8, 8);
    for nom in ["grand.jpg", "grand.png"] {
        let p = d.join(nom);
        img.save(&p).unwrap();
        let mut o = fs::read(&p).unwrap();
        if nom.ends_with("png") {
            o[16..20].copy_from_slice(&60_000u32.to_be_bytes());
            o[20..24].copy_from_slice(&60_000u32.to_be_bytes());
            let somme = crc32(&o[12..29]);
            o[29..33].copy_from_slice(&somme.to_be_bytes());
        } else {
            let i = o.windows(2).position(|m| m == [0xff, 0xc0]).unwrap();
            o[i + 5..i + 7].copy_from_slice(&60_000u16.to_be_bytes());
            o[i + 7..i + 9].copy_from_slice(&60_000u16.to_be_bytes());
        }
        fs::write(&p, o).unwrap();
        let r = image::open(&p).map(|_| ());
        assert!(
            matches!(r, Err(image::ImageError::Limits(_))),
            "{nom} : {r:?}"
        );
    }
}

fn crc32(octets: &[u8]) -> u32 {
    !octets.iter().fold(!0u32, |c, o| {
        (0..8).fold(c ^ u32::from(*o), |c, _| {
            (c >> 1) ^ (0xedb8_8320 & (c & 1).wrapping_neg())
        })
    })
}

/// Un HEIC ou un RAW de quelques octets peut annoncer une image qui viderait la
/// mémoire de l'iPhone à l'ouverture de l'album.
#[cfg(target_vendor = "apple")]
#[test]
fn une_photo_demesuree_n_arrive_pas() {
    let (b, dir, photos, id) = album_ecrit("demesuree");
    let (f, m) = (Faux::default(), connecte());
    let c = client(&f, &m);
    c.mener(&dir, &suivi()).unwrap();
    let avant = sha256_du_fichier(&photos.join("a.jpg")).unwrap();
    for (cote, recue) in [(60_000, false), (4_000, true)] {
        let o = heic_annonce(cote);
        let sha = hex_sha256(&o);
        f.n().photos.insert(sha.clone(), o);
        let bon = f.n().albums[&id].1.clone();
        f.autre_appareil(&id, |e| {
            let t = e
                .to_string()
                .replace("a.jpg", "a.heic")
                .replace(&avant, &sha);
            *e = serde_json::from_str(&t).unwrap();
        });
        let la = b.join(format!("la-{cote}"));
        let r = c.recevoir(&id, &la, &la.join("photos"), &suivi());
        if recue {
            r.unwrap();
        } else {
            assert_eq!(
                r.unwrap_err(),
                Erreur::ReponseDangereuse("photo démesurée".into())
            );
            assert!(!la.join("album.json").exists() && !la.join("photos/a.heic").exists());
        }
        f.autre_appareil(&id, |e| *e = bon);
    }
}

/// Celle qui est déjà dans le dossier, sous ce nom ou un autre, ne passe pas par
/// le téléchargement : elle se juge quand même, et reste à la personne.
#[cfg(target_vendor = "apple")]
#[test]
fn une_photo_demesuree_deja_la_ne_se_decode_pas() {
    let (b, dir, photos, id) = album_ecrit("demesuree-la");
    let (f, m) = (Faux::default(), connecte());
    let c = client(&f, &m);
    c.mener(&dir, &suivi()).unwrap();
    let o = heic_annonce(14_000);
    let sha = hex_sha256(&o);
    f.n().photos.insert(sha.clone(), o.clone());
    let avant = sha256_du_fichier(&photos.join("a.jpg")).unwrap();
    f.autre_appareil(&id, |e| {
        let t = e
            .to_string()
            .replace("a.jpg", "a.heic")
            .replace(&avant, &sha);
        *e = serde_json::from_str(&t).unwrap();
    });
    let la = b.join("la");
    fs::create_dir_all(la.join("photos")).unwrap();
    fs::write(la.join("photos/a.heic"), &o).unwrap();
    assert_eq!(
        c.recevoir(&id, &la, &la.join("photos"), &suivi())
            .unwrap_err(),
        Erreur::ReponseDangereuse("photo démesurée".into())
    );
    assert!(!la.join("album.json").exists());
    assert_eq!(fs::read(la.join("photos/a.heic")).unwrap(), o);

    // À confirmer, elle ne se décode pas non plus pour être montrée.
    fs::write(photos.join("p.heic"), heic_annonce(100)).unwrap();
    let mut a = crate::portable::lire(&dir).unwrap();
    a.spreads[0].slots[0].src = "p.heic".into();
    crate::build::write_album_json(&dir, &a).unwrap();
    fs::write(photos.join("p.heic"), &o).unwrap();
    assert!(photos_a_confirmer(&dir).unwrap().contains_key("p.heic"));
    assert!(photo_a_confirmer(&dir, "p.heic").is_err());
}

/// Partie, elle ne se recevrait nulle part : la personne l'apprend ici.
#[cfg(target_vendor = "apple")]
#[test]
fn une_photo_demesuree_ne_part_pas() {
    let (_, dir, photos, _) = album_ecrit("demesuree-ici");
    let (f, m) = (Faux::default(), connecte());
    let c = client(&f, &m);
    fs::write(photos.join("grand.heic"), heic_annonce(60_000)).unwrap();
    let mut a = crate::portable::lire(&dir).unwrap();
    a.spreads[0].slots[0].src = "grand.heic".into();
    crate::build::write_album_json(&dir, &a).unwrap();
    assert_eq!(
        c.renvoyer(&dir, &suivi()).unwrap_err(),
        Erreur::PhotosRefusees(vec![("grand.heic".into(), "too_large".into())])
    );
    assert!(f.n().albums.is_empty() && f.n().depots == 0);
}

/// L'édition de l'App Store et celle du site n'ont pas le même dossier
/// temporaire : le verrou est sur l'album.
#[cfg(unix)]
#[test]
fn le_verrou_est_sur_le_dossier_de_l_album() {
    let (_, dir, _, _) = album_ecrit("verrou-commun");
    let (f, m) = (Faux::default(), connecte());
    let c = client(&f, &m);
    let autre = fs::File::open(&dir).unwrap();
    autre.try_lock().unwrap();
    assert_eq!(c.mener(&dir, &suivi()).unwrap_err(), Erreur::DejaEnCours);
    drop(autre);
    c.mener(&dir, &suivi()).unwrap();
}

/// Ce qu'une réception tuée a laissé part à la suivante ; rien d'autre.
#[test]
fn les_morceaux_abandonnes_sont_otes() {
    let (b, dir, _, id) = album_ecrit("morceaux");
    let (f, m) = (Faux::default(), connecte());
    let c = client(&f, &m);
    c.mener(&dir, &suivi()).unwrap();
    let (la, ph) = (b.join("la"), b.join("la/photos"));
    fs::create_dir_all(&ph).unwrap();
    // Aucun système ne donne ce numéro de processus.
    let (mort, vivant) = (i32::MAX as u32, std::process::id());
    let nom = |sha: &str, pid: u32| ph.join(format!(".booklibre-{sha}-{pid}.partiel"));
    let sha = "0123456789abcdef";
    let vieux = nom("fedcba9876543210", vivant);
    let gardes = [
        // Peut-être à une autre machine, sur un disque partagé.
        nom("aaaaaaaaaaaaaaaa", mort),
        nom(sha, vivant),
        nom("pas-une-empreinte", mort),
        nom("0123", mort),
        ph.join("notes.partiel"),
    ];
    for p in gardes.iter().chain([&nom(sha, mort), &vieux]) {
        fs::write(p, b"x").unwrap();
    }
    for (p, age) in [
        (&vieux, 25 * 3600),
        (&nom(sha, mort), 700),
        (&gardes[1], 700),
    ] {
        fs::File::options()
            .write(true)
            .open(p)
            .unwrap()
            .set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(age))
            .unwrap();
    }
    c.recevoir(&id, &la, &ph, &suivi()).unwrap();
    assert!(!nom(sha, mort).exists() && !vieux.exists());
    assert!(gardes.iter().all(|p| p.exists()));
}

/// Un serveur, ou un réseau, qui passe un octet de temps en temps n'est jamais
/// muet : sans débit minimal, la synchro resterait prise.
#[test]
fn un_reseau_au_compte_gouttes_ne_tient_pas_la_synchro() {
    use std::io::{Read, Write};
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/photo", l.local_addr().unwrap());
    std::thread::spawn(move || {
        for s in l.incoming() {
            let mut s = s.unwrap();
            std::thread::spawn(move || {
                let mut b = [0u8; 1024];
                let n = s.read(&mut b).unwrap();
                let recoit = b[..n].starts_with(b"GET");
                if recoit {
                    let _ = s.write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 100000\r\n\r\n");
                }
                loop {
                    let va = if recoit {
                        s.write_all(&[7; 10]).is_ok()
                    } else {
                        s.read(&mut b).is_ok_and(|n| n > 0)
                    };
                    if !va {
                        return;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(100));
                }
            });
        }
    });
    let s = std::time::Duration::from_secs;
    let r = Reseau::d_essai("http://127.0.0.1", s(30)).fenetre(s(1));
    let lent = || Panne::Reseau("le réseau est trop lent".into());
    let vers = base("synchro-gouttes").join("recue");
    let debut = std::time::Instant::now();
    assert_eq!(
        r.telecharger(&url, &vers, 1_000_000, &|_| true),
        Err(lent())
    );
    let depot = Depot {
        url: &url,
        entetes: &BTreeMap::from([("content-length".to_string(), "40000000".to_string())]),
        contenu: std::sync::Arc::new(vec![0; 40_000_000]),
    };
    assert_eq!(r.deposer(&depot, &|_| true), Err(lent()));
    assert!(debut.elapsed() < s(15), "{:?}", debut.elapsed());
}
