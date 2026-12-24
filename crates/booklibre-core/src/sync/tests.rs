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
const R2: &str = "https://compte.eu.r2.cloudflarestorage.com/booklibre-sync-sandbox";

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

fn en_place(v: u64) -> Value {
    json!({"version": v, "device_name": "Mac", "platform": "macos", "saved_at": "2026-12-24T10:00:00Z"})
}

impl Rangement {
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
                        let mut t = en_place(*v);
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
                        let mut r = en_place(v);
                        r["album_id"] = json!(id);
                        r["state"] = json!(etat);
                        r["kept_until"] = Value::Null;
                        r["envelope"] = e.clone();
                        (200, r)
                    }
                }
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
                            json!({"error": "version_conflict", "current": en_place(v)}),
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
                    json!({"album_id": id, "version": n, "saved_at": ""}),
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
                        json!({"error": "version_conflict", "current": en_place(la)}),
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
            autre => panic!("route inconnue : {autre:?}"),
        }
    }
}

impl Transport for Faux {
    fn api(&self, d: &Demande) -> Result<(u16, String), Panne> {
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
        let o = fs::read(d.fichier).unwrap();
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

    fn telecharger(&self, url: &str, vers: &Path, _: u64, avance: Avance) -> Result<u16, Panne> {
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

fn client<'a>(f: &'a Faux, c: &'a dyn Coffre) -> Client<'a> {
    Client {
        transport: f,
        coffre: c,
        mode: Mode::Sandbox,
        dormir: &|_| {},
    }
}

static JAMAIS: AtomicBool = AtomicBool::new(false);
fn suivi() -> Suivi<'static> {
    Suivi {
        dire: &|_| {},
        arret: &JAMAIS,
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
        client(&f, &m).synchroniser(&dir, &suivi()).unwrap_err(),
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
        c.synchroniser(&dir, &suivi()).unwrap(),
        Issue::Envoye { version: 1 }
    );
    // La photo de la réserve ne part pas : personne ne l'a mise dans l'album.
    assert_eq!(f.n().photos.len(), 3);
    assert_eq!(c.synchroniser(&dir, &suivi()).unwrap(), Issue::AJour);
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
    assert_eq!(c.synchroniser(&la, &suivi()).unwrap(), Issue::AJour);

    // Aller et retour : chacun voit le changement de l'autre.
    modifier(&la, "Depuis l'iPhone");
    assert_eq!(
        c.synchroniser(&la, &suivi()).unwrap(),
        Issue::Envoye { version: 2 }
    );
    let depots = f.n().depots;
    assert!(
        matches!(c.synchroniser(&dir, &suivi()).unwrap(), Issue::Recu(r) if r.version == 2 && r.posees.is_empty())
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
    client(&f, &m).synchroniser(&dir, &suivi()).unwrap();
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
    assert!(matches!(
        c.synchroniser(&dir, &suivi()),
        Err(Erreur::HorsLigne(_))
    ));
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
        c.synchroniser(&dir, &suivi()).unwrap(),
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
        c.synchroniser(&dir, &suivi()).unwrap(),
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
    c.synchroniser(&dir, &suivi()).unwrap();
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
    assert_eq!(c.synchroniser(&dir, &suivi()).unwrap(), Issue::AJour);
    assert_eq!(f.n().versions.len(), 1);
    modifier(&dir, "Deux");
    f.perdre_ecriture.store(true, Ordering::Relaxed);
    assert_eq!(c.synchroniser(&dir, &suivi()).unwrap(), Issue::AJour);
    assert_eq!(f.n().versions.len(), 2);
}

/// Un album changé ici et ailleurs, et le désaccord rendu.
fn desaccord(tag: &str, f: &Faux, m: &Memoire) -> (PathBuf, PathBuf, String, Desaccord) {
    let (b, dir, _, id) = album_ecrit(tag);
    let c = client(f, m);
    c.synchroniser(&dir, &suivi()).unwrap();
    f.autre_appareil(&id, |e| e["album"]["title"] = json!("De l'autre"));
    modifier(&dir, "D'ici");
    let avant = etat_du_dossier(&dir);
    let Issue::Conflit(d) = c.synchroniser(&dir, &suivi()).unwrap() else {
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
    assert_eq!(c.synchroniser(&dir, &suivi()).unwrap(), Issue::AJour);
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
    c.synchroniser(&dir, &suivi()).unwrap();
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
    assert_eq!(
        c.synchroniser(&dir, &suivi()).unwrap_err(),
        Erreur::ChangePendant
    );
    assert_eq!(titre(&dir), "Tapé pendant");
    f.libre();
    assert!(matches!(
        c.synchroniser(&dir, &suivi()).unwrap(),
        Issue::Conflit(_)
    ));
}

#[test]
fn une_photo_differente_du_meme_nom_n_est_jamais_ecrasee() {
    let (b, dir, photos, id) = album_ecrit("homonyme");
    let (f, m) = (Faux::default(), connecte());
    let c = client(&f, &m);
    c.synchroniser(&dir, &suivi()).unwrap();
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

    // Le nouveau nom repart une fois, l'autre appareil le prend sans
    // retélécharger, puis plus personne ne bouge.
    assert_eq!(
        c.synchroniser(&b.join("la"), &suivi()).unwrap(),
        Issue::Envoye { version: 2 }
    );
    let lectures = f.n().lectures;
    assert!(matches!(
        c.synchroniser(&dir, &suivi()).unwrap(),
        Issue::Recu(_)
    ));
    assert_eq!(f.n().lectures, lectures);
    assert_eq!(c.synchroniser(&dir, &suivi()).unwrap(), Issue::AJour);
    assert_eq!(
        c.synchroniser(&b.join("la"), &suivi()).unwrap(),
        Issue::AJour
    );
}

#[test]
fn une_photo_alteree_en_route_est_refusee() {
    let (b, dir, _, id) = album_ecrit("alteree");
    let (f, m) = (Faux::default(), connecte());
    let c = client(&f, &m);
    c.synchroniser(&dir, &suivi()).unwrap();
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
    c.synchroniser(&dir, &suivi()).unwrap();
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
    c.synchroniser(&dir, &suivi()).unwrap();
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
    for url in [
        "http://compte.eu.r2.cloudflarestorage.com/booklibre-sync-sandbox/u/1",
        "https://mechant.fr/booklibre-sync-sandbox/u/1",
        "https://mechant.fr?.r2.cloudflarestorage.com/booklibre-sync-sandbox/u/1",
        "https://mechant.fr#.r2.cloudflarestorage.com/booklibre-sync-sandbox/u/1",
        "https://x@y.r2.cloudflarestorage.com/booklibre-sync-sandbox/u/1",
        "https://.r2.cloudflarestorage.com/booklibre-sync-sandbox/u/1",
        "https://c.r2.cloudflarestorage.com:444/booklibre-sync-sandbox/u/1",
        "https://c.r2.cloudflarestorage.com/booklibre-sync-reel/u/1",
        "https://c.r2.cloudflarestorage.com/booklibre-sync-sandbox-2/u/1",
        "https://c.r2.cloudflarestorage.com/booklibre-sync-sandbox/../autre/1",
        "https://c.r2.cloudflarestorage.com/booklibre-sync-sandbox/%2e%2e/autre/1",
    ] {
        assert!(c.adresse_de_photo(url).is_err(), "{url}");
    }
}

#[test]
fn un_album_efface_ailleurs_reste_ici_et_ne_renait_pas_seul() {
    let (_, dir, _, id) = album_ecrit("efface");
    let (f, m) = (Faux::default(), connecte());
    let c = client(&f, &m);
    c.synchroniser(&dir, &suivi()).unwrap();
    f.n().albums.remove(&id);
    f.n().supprimes.insert(id.clone());
    modifier(&dir, "Encore là");
    assert_eq!(
        c.synchroniser(&dir, &suivi()).unwrap(),
        Issue::SupprimeAilleurs
    );
    // Tout effacé du serveur : pareil.
    f.n().supprimes.clear();
    assert_eq!(
        c.synchroniser(&dir, &suivi()).unwrap(),
        Issue::AbsentDuServeur
    );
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
    modifier(&dir, "/ un titre");
    assert_eq!(
        c.synchroniser(&dir, &suivi()).unwrap_err(),
        Erreur::TexteRefuse("/ un titre".into())
    );
    modifier(&dir, "Un titre");
    fs::remove_file(photos.join("b.jpg")).unwrap();
    assert_eq!(
        c.synchroniser(&dir, &suivi()).unwrap_err(),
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
    };
    assert_eq!(
        client(&f, &m).synchroniser(&dir, &s).unwrap_err(),
        Erreur::Interrompu
    );
    assert_eq!(f.n().depots, 1);
}

#[test]
fn un_album_plus_recent_ne_se_recoit_pas() {
    let (b, dir, _, id) = album_ecrit("futur");
    let (f, m) = (Faux::default(), connecte());
    let c = client(&f, &m);
    c.synchroniser(&dir, &suivi()).unwrap();
    f.autre_appareil(&id, |e| {
        e["schema"] = json!(99);
        e["album"]["version"] = json!(99);
    });
    assert_eq!(
        c.synchroniser(&dir, &suivi()).unwrap_err(),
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
    assert_eq!(cles, crate::portable::photos_citees(&dir, &a));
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
    };
    assert_eq!(
        c.synchroniser(&dir, &coupe).unwrap_err(),
        Erreur::Interrompu
    );
    assert!(c.albums().unwrap().albums.is_empty());
    assert_eq!(
        c.synchroniser(&dir, &suivi()).unwrap(),
        Issue::Envoye { version: 1 }
    );
    assert_eq!(c.synchroniser(&dir, &suivi()).unwrap(), Issue::AJour);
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
    assert_eq!(c.synchroniser(&la, &suivi()).unwrap(), Issue::AJour);

    // Changé des deux côtés : un choix, dans chaque sens.
    modifier(&la, "Là-bas");
    modifier(&dir, "Ici");
    assert!(matches!(
        c.synchroniser(&la, &suivi()).unwrap(),
        Issue::Envoye { .. }
    ));
    let Issue::Conflit(d) = c.synchroniser(&dir, &suivi()).unwrap() else {
        panic!("un désaccord attendu")
    };
    let r = c.garder_ici(&dir, &d, &suivi()).unwrap();
    assert!(
        r.gardee_sur_serveur && matches!(r.issue, Issue::Envoye { .. }),
        "{r:?}"
    );
    modifier(&la, "Encore là-bas");
    let Issue::Conflit(d) = c.synchroniser(&la, &suivi()).unwrap() else {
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
        Ecriture::Faite(_)
    ));
    assert_eq!(
        c.synchroniser(&dir, &suivi()).unwrap(),
        Issue::SupprimeAilleurs
    );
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
    let r = Reseau::d_essai(bref);
    let debut = std::time::Instant::now();
    let vers = d.join("recue");
    assert!(matches!(
        r.telecharger(&url, &vers, 10_000, &|_| true),
        Err(Panne::Reseau(_))
    ));
    // Assez lourde pour remplir les tampons du système.
    let lourde = d.join("lourde");
    fs::write(&lourde, vec![0u8; 40_000_000]).unwrap();
    let entetes = BTreeMap::from([("content-length".to_string(), "40000000".to_string())]);
    let depot = Depot {
        url: &url,
        entetes: &entetes,
        fichier: &lourde,
        octets: 40_000_000,
    };
    assert!(matches!(
        r.deposer(&depot, &|_| true),
        Err(Panne::Reseau(_))
    ));
    // « Arrêter » s'entend même quand plus rien n'arrive.
    let r = Reseau::d_essai(std::time::Duration::from_secs(60));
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
        c.synchroniser(&dir, &suivi()).unwrap_err(),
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
        c.synchroniser(&dir, &suivi()).unwrap_err(),
        Erreur::PhotosRefusees(vec![("b.jpg".into(), "hash_mismatch".into())])
    );
    assert!(f.n().albums.is_empty());
}

#[test]
fn deux_noms_que_la_casse_seule_separe_arrivent_tous_les_deux() {
    let (b, dir, photos, id) = album_ecrit("casse");
    let (f, m) = (Faux::default(), connecte());
    let c = client(&f, &m);
    c.synchroniser(&dir, &suivi()).unwrap();
    // Tel qu'un appareil dont le disque distingue la casse l'enverrait.
    {
        let mut r = f.n();
        let v = r.albums.get_mut(&id).unwrap();
        let t = v.1.to_string().replace("b.jpg", "A.JPG");
        v.1 = serde_json::from_str(&t).unwrap();
        let (n, e) = v.clone();
        r.versions.insert((id.clone(), n), (e, "current"));
    }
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
