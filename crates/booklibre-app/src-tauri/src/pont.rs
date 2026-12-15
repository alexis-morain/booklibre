//! Le pont vers le serveur MCP, côté coquille (D6, I-s2).
//!
//! L'album qui s'ouvre ouvre une écoute locale (`booklibre_core::pont`) et
//! en écrit l'adresse et le jeton dans son marqueur `.booklibre-ouvert` ;
//! l'album qui se ferme la ferme. Chaque demande du serveur est relayée à la
//! fenêtre par l'événement `mcp-demande` ; la fenêtre la traite sur l'histoire
//! de l'éditeur (`usePontIA.ts`) et rend sa réponse par `mcp_repondre`. Une
//! demande à la fois (`TOUR`) : la file unique des gestes de l'IA.
//!
//! Pas de pont dans l'édition Mac App Store : le serveur n'y est pas livré, et
//! le marqueur y reste celui d'avant (I-s4 en décidera).
#![cfg_attr(feature = "mas", allow(dead_code))]

use booklibre_core::{ouvert, pont};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter};

/// Combien de temps la fenêtre a pour répondre : moins que ce que le serveur
/// attend, pour qu'il reçoive ce refus plutôt que son propre délai.
const DELAI_FENETRE: Duration = Duration::from_secs(6);

/// L'émission vers la fenêtre, posée au démarrage. Une fermeture plutôt que
/// l'`AppHandle` : le code de fenêtre de Tauri n'est alors lié que par
/// `installer`, que les tests n'atteignent pas (sous Windows, un binaire de
/// test qui le lie ne se charge pas : `STATUS_ENTRYPOINT_NOT_FOUND`, comctl32).
type Emettre = Box<dyn Fn(Value) -> bool + Send + Sync>;
static EMETTRE: OnceLock<Emettre> = OnceLock::new();
static ATTENTES: OnceLock<Mutex<HashMap<u64, mpsc::Sender<Value>>>> = OnceLock::new();
static PROCHAINE: AtomicU64 = AtomicU64::new(1);
static TOUR: Mutex<()> = Mutex::new(());
static OUVERT: Mutex<Option<Ouvert>> = Mutex::new(None);

struct Ouvert {
    ecoute: Arc<pont::Ecoute>,
    arret: Arc<AtomicBool>,
    /// Le numéro de cette ouverture : une connexion acceptée pour un album
    /// fermé depuis ne relaie plus rien.
    generation: u64,
}

static GENERATION: AtomicU64 = AtomicU64::new(1);

fn attentes() -> &'static Mutex<HashMap<u64, mpsc::Sender<Value>>> {
    ATTENTES.get_or_init(|| Mutex::new(HashMap::new()))
}

/// La fenêtre à qui relayer, donnée au démarrage.
pub fn installer(app: AppHandle) {
    let _ = EMETTRE.set(Box::new(move |charge| {
        app.emit_to("main", "mcp-demande", charge).is_ok()
    }));
}

/// Pose le marqueur de `dir`, avec un pont neuf quand il s'ouvre. Un pont qui
/// ne s'ouvre pas laisse le marqueur d'avant : le serveur refusera d'écrire,
/// comme avant le pont, et le journal le dit.
pub fn poser(dir: &Path) -> std::io::Result<()> {
    fermer();
    #[cfg(not(feature = "mas"))]
    match ouvrir() {
        Ok(acces) => match ouvrir_pour(dir, acces) {
            Ok(()) => return Ok(()),
            Err(e) => {
                fermer();
                booklibre_core::log::line(&format!("pont vers l'IA : {e}"));
            }
        },
        Err(e) => booklibre_core::log::line(&format!("pont vers l'IA : {e}")),
    }
    ouvert::poser(dir)
}

/// Retire le marqueur de `dir` et ferme le pont.
pub fn retirer(dir: &Path) {
    ouvert::retirer(dir);
    fermer();
}

#[cfg(not(feature = "mas"))]
fn ouvrir_pour(dir: &Path, acces: (Arc<pont::Ecoute>, String)) -> std::io::Result<()> {
    let (ecoute, jeton) = acces;
    let arret = Arc::new(AtomicBool::new(false));
    let generation = GENERATION.fetch_add(1, Ordering::SeqCst);
    // Le dossier de l'album, tel que le système le nomme : chaque demande doit
    // nommer celui-là (un marqueur recopié avec son dossier n'y mène pas).
    let dossier = dir.canonicalize()?;
    // Et tel que la fenêtre le reçoit (`OpenedAlbum::dir`) : elle n'applique
    // rien tant que l'album à l'écran n'est pas celui-là.
    let pour_la_fenetre = dir.to_string_lossy().into_owned();
    let marque = pont::Acces {
        adresse: ecoute.adresse(),
        jeton: jeton.clone(),
    };
    let (e, a) = (ecoute.clone(), arret.clone());
    std::thread::spawn(move || {
        pont::servir(
            e,
            jeton,
            a,
            Arc::new(move |d| relayer(generation, &dossier, &pour_la_fenetre, d)),
        )
    });
    *OUVERT.lock().unwrap_or_else(|e| e.into_inner()) = Some(Ouvert {
        ecoute,
        arret,
        generation,
    });
    ouvert::poser_avec(dir, Some(&marque))
}

#[cfg(not(feature = "mas"))]
fn ouvrir() -> std::io::Result<(Arc<pont::Ecoute>, String)> {
    Ok((Arc::new(pont::Ecoute::ouvrir()?), pont::jeton()?))
}

fn fermer() {
    if let Some(o) = OUVERT.lock().unwrap_or_else(|e| e.into_inner()).take() {
        o.arret.store(true, Ordering::SeqCst);
        o.ecoute.reveiller();
    }
}

fn maintenant_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn refus(code: &str) -> Value {
    json!({"ok": false, "code": code})
}

/// Ce qu'une demande doit prouver avant d'atteindre la fenêtre : l'album
/// qu'elle vise est celui que cette ouverture tient, et il l'est encore ; son
/// schéma n'est pas plus récent que celui de l'app ; un album posé se lit
/// comme un album. Le dossier visé vient du serveur, qui l'a lu à côté du
/// marqueur : un marqueur recopié dans un autre dossier n'édite pas l'album
/// ouvert.
fn verifier(
    generation: u64,
    courante: Option<u64>,
    dossier: &Path,
    demande: &Value,
) -> Result<(), Value> {
    if courante != Some(generation) {
        return Err(refus("no_album"));
    }
    let vise = demande["dossier"]
        .as_str()
        .and_then(|d| Path::new(d).canonicalize().ok());
    if vise.as_deref() != Some(dossier) {
        return Err(refus("wrong_album"));
    }
    if demande["schema"]
        .as_u64()
        .is_none_or(|v| v > booklibre_core::model::SCHEMA as u64)
    {
        return Err(refus("schema_too_new"));
    }
    if demande["type"] == json!("poser")
        && serde_json::from_value::<booklibre_core::model::Album>(demande["album"].clone()).is_err()
    {
        return Err(refus("bad_request"));
    }
    Ok(())
}

/// Une demande du serveur, relayée à la fenêtre, une à la fois. Le délai
/// court dès la réception, attente de son tour comprise : `expire` (ms depuis
/// 1970) dit à la fenêtre quand le serveur aura reçu le refus, et passé ce
/// moment elle n'applique plus rien.
fn relayer(generation: u64, dossier: &Path, pour_la_fenetre: &str, demande: Value) -> Value {
    let recue = std::time::Instant::now();
    let expire = maintenant_ms() + DELAI_FENETRE.as_millis() as u64;
    let courante = OUVERT
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .map(|o| o.generation);
    if let Err(r) = verifier(generation, courante, dossier, &demande) {
        return r;
    }
    let _tour = loop {
        match TOUR.try_lock() {
            Ok(g) => break g,
            Err(std::sync::TryLockError::Poisoned(e)) => break e.into_inner(),
            Err(std::sync::TryLockError::WouldBlock) => {
                if recue.elapsed() >= DELAI_FENETRE {
                    return refus("window_busy");
                }
                std::thread::sleep(Duration::from_millis(10));
            }
        }
    };
    let Some(emettre) = EMETTRE.get() else {
        return json!({"ok": false, "code": "no_album"});
    };
    let id = PROCHAINE.fetch_add(1, Ordering::SeqCst);
    let (tx, rx) = mpsc::channel();
    attentes()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(id, tx);
    let envoye = emettre(
        json!({"id": id, "demande": demande, "expire": expire, "dossier_app": pour_la_fenetre}),
    );
    let reste = DELAI_FENETRE.saturating_sub(recue.elapsed());
    let reponse = match envoye {
        false => json!({"ok": false, "code": "no_album"}),
        true => rx.recv_timeout(reste).unwrap_or_else(|_| {
            json!({"ok": false, "code": "window_busy",
                   "message": "the Booklibre window did not take the request in time"})
        }),
    };
    attentes()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .remove(&id);
    reponse
}

/// La réponse de la fenêtre à la demande `id`. Une réponse tardive, dont le
/// serveur a déjà reçu le refus, se perd.
#[tauri::command]
pub fn mcp_repondre(id: u64, reponse: Value) {
    if let Some(tx) = attentes()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .remove(&id)
    {
        let _ = tx.send(reponse);
    }
}

/// Les tests qui ouvrent et ferment le pont (il n'y en a qu'un par processus)
/// passent l'un après l'autre.
#[cfg(test)]
pub(crate) static VERROU_DE_TEST: Mutex<()> = Mutex::new(());

#[cfg(test)]
mod tests {
    use super::*;

    fn demande(d: &Path, extra: Value) -> Value {
        let mut v = json!({"type": "lire", "dossier": d.to_string_lossy(),
                           "schema": booklibre_core::model::SCHEMA});
        for (k, x) in extra.as_object().unwrap() {
            v[k] = x.clone();
        }
        v
    }

    #[test]
    fn une_demande_doit_viser_l_album_ouvert_dans_son_schema_et_poser_un_album() {
        let d = std::env::temp_dir().canonicalize().unwrap();
        let ok = |g, c, v: &Value| verifier(g, c, &d, v);
        assert!(ok(3, Some(3), &demande(&d, json!({}))).is_ok());
        // Une connexion d'une ouverture d'avant : rien.
        assert_eq!(
            ok(3, Some(4), &demande(&d, json!({}))).unwrap_err()["code"],
            "no_album"
        );
        assert_eq!(
            ok(3, None, &demande(&d, json!({}))).unwrap_err()["code"],
            "no_album"
        );
        // Un autre dossier, ou aucun.
        let ailleurs = demande(&d.join("nulle-part"), json!({}));
        assert_eq!(
            ok(3, Some(3), &ailleurs).unwrap_err()["code"],
            "wrong_album"
        );
        let sans = json!({"type": "lire", "schema": 1});
        assert_eq!(ok(3, Some(3), &sans).unwrap_err()["code"], "wrong_album");
        // Un serveur d'un schéma plus récent, ou muet sur le sien.
        let neuf = demande(&d, json!({"schema": booklibre_core::model::SCHEMA + 1}));
        assert_eq!(ok(3, Some(3), &neuf).unwrap_err()["code"], "schema_too_new");
        let muet = json!({"type": "lire", "dossier": d.to_string_lossy()});
        assert_eq!(ok(3, Some(3), &muet).unwrap_err()["code"], "schema_too_new");
        // Un album posé qui ne se lit pas comme un album.
        let mal = demande(&d, json!({"type": "poser", "album": {"title": 3}}));
        assert_eq!(ok(3, Some(3), &mal).unwrap_err()["code"], "bad_request");
    }

    /// Le marqueur d'un album ouvert porte le pont, et le pont répond (sans
    /// fenêtre : « pas d'album ») ; fermer l'album ferme le pont.
    #[cfg(not(feature = "mas"))]
    #[test]
    fn le_pont_suit_le_marqueur() {
        let _v = VERROU_DE_TEST.lock().unwrap_or_else(|e| e.into_inner());
        let d = std::env::temp_dir().join(format!("booklibre-pont-app-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        poser(&d).unwrap();
        let m = ouvert::lire(&d).unwrap();
        let acces = m.pont.expect("le marqueur porte le pont");
        let r = pont::demander(
            &acces,
            m.pid,
            &demande(&d, json!({})),
            Duration::from_secs(5),
        )
        .unwrap();
        assert_eq!(r["code"], json!("no_album"), "sans fenêtre : pas d'album");
        // Un autre dossier, même avec le bon jeton (un marqueur recopié) : refusé.
        let autre = demande(&std::env::temp_dir(), json!({}));
        let r = pont::demander(&acces, m.pid, &autre, Duration::from_secs(5)).unwrap();
        assert_eq!(r["code"], json!("wrong_album"));
        retirer(&d);
        assert!(ouvert::lire(&d).is_none());
        // L'écoute fermée ne répond plus.
        let fin = std::time::Instant::now() + Duration::from_secs(5);
        loop {
            let r = pont::demander(
                &acces,
                m.pid,
                &json!({"type": "lire"}),
                Duration::from_secs(1),
            );
            if r.is_err() {
                break;
            }
            assert!(std::time::Instant::now() < fin, "le pont répond encore");
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}
