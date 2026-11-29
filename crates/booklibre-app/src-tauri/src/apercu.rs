//! L'aperçu partageable, côté app (A-s2) : ce que l'app garde des aperçus
//! qu'elle a mis en ligne, et le fil des gestes qui les créent, les mettent à
//! jour et les retirent.
//!
//! **Le jeton vit ici, et nulle part ailleurs (A19).** Chaque aperçu garde son
//! identifiant, son jeton de gestion, son mode et la clé de l'album dans
//! `apercus.json`, au dossier de données de l'app, à côté de `commande.json` :
//! `0600` sur Unix, écriture atomique, sous le verrou que tient `AppState`
//! pour les deux fichiers. Ni l'identifiant ni le jeton n'entrent dans
//! `album.json`, dans `export.json`, dans le rapport de Signaler ni dans la
//! démo ; la fenêtre ne reçoit qu'une [`Vue`] : l'état, l'adresse publique,
//! l'expiration. Un dossier d'album copié ailleurs porte le lien (la clé
//! `apercu` d'`album.json`) et pas le droit de le gérer.
//!
//! **Les appels réseau ne partent que d'un geste (A20)** : « Partager »,
//! « Mettre à jour », « Supprimer », et la relecture de l'état quand le
//! panneau d'Envoi s'ouvre sur un aperçu que cette installation a créé. Aucun
//! n'est appelé au lancement ni à l'ouverture d'un album : sans aperçu connu
//! d'ici, [`etat`] ne fait aucun appel.
//!
//! La clé d'un album est l'empreinte du chemin de son dossier : un album copié
//! ou déplacé n'a plus de jeton, et le panneau le dit plutôt que de laisser
//! croire qu'on peut le gérer.

use crate::commande::ecrire_prive;
use booklibre_core::apercu::{Apercus, Erreur};
use booklibre_core::relais::{Mode, Secret};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Mutex;

/// Le nom du fichier, au dossier de données de l'app.
pub const FICHIER: &str = "apercus.json";

/// Ce que l'app garde d'un aperçu. Le `Debug` du jeton rend `***`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Gardee {
    pub id: String,
    pub jeton: Secret,
    /// Sandbox ou réel : un jeton ne part jamais vers l'API de l'autre mode.
    pub mode: Mode,
    /// La clé de l'album ([`cle_d_album`]).
    pub album: String,
}

/// Le contenu de `apercus.json`.
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Stock {
    /// L'identifiant d'installation (un UUID v4), tiré à la première
    /// création. Le Worker n'en garde que l'empreinte, pour borner le nombre
    /// d'aperçus actifs ; il ne prouve rien.
    #[serde(default)]
    pub installation: Option<String>,
    #[serde(default)]
    pub apercus: Vec<Gardee>,
}

impl Stock {
    /// Lit `apercus.json` dans `dir`. Absent, le stock est vide.
    pub fn lire(dir: &Path) -> Result<Stock, String> {
        match std::fs::read_to_string(dir.join(FICHIER)) {
            Ok(t) => serde_json::from_str(&t).map_err(|e| format!("aperçus illisibles : {e}")),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Stock::default()),
            Err(e) => Err(format!("aperçus illisibles : {e}")),
        }
    }

    pub fn ecrire(&self, dir: &Path) -> Result<(), String> {
        let texte = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        ecrire_prive(dir, FICHIER, &texte).map_err(|e| format!("écriture des aperçus : {e}"))
    }

    /// L'aperçu de cet album dans ce mode, s'il y en a un.
    pub fn trouver(&self, album: &str, mode: Mode) -> Option<&Gardee> {
        self.apercus
            .iter()
            .find(|g| g.album == album && g.mode == mode)
    }

    /// Pose un aperçu : celui de cet album dans ce mode, s'il existait, est
    /// remplacé.
    pub fn poser(&mut self, g: Gardee) {
        self.apercus
            .retain(|x| !(x.album == g.album && x.mode == g.mode));
        self.apercus.push(g);
    }

    pub fn oublier(&mut self, album: &str, mode: Mode) {
        self.apercus
            .retain(|x| !(x.album == album && x.mode == mode));
    }
}

/// Lit, change et réécrit `apercus.json` sous `verrou` : celui de
/// `commande::modifier`, le même pour les deux fichiers.
pub fn modifier<T>(
    verrou: &Mutex<()>,
    dir: &Path,
    f: impl FnOnce(&mut Stock) -> Result<T, String>,
) -> Result<T, String> {
    let _tenu = verrou.lock().unwrap_or_else(|e| e.into_inner());
    let mut s = Stock::lire(dir)?;
    let r = f(&mut s)?;
    s.ecrire(dir)?;
    Ok(r)
}

/// Lit `apercus.json` sous `verrou`.
fn lire_sous(verrou: &Mutex<()>, dir: &Path) -> Result<Stock, String> {
    let _tenu = verrou.lock().unwrap_or_else(|e| e.into_inner());
    Stock::lire(dir)
}

/// La clé d'un album : l'empreinte de son dossier, jamais le chemin lui-même
/// (le fichier n'a aucune raison de dire où vivent les albums).
pub fn cle_d_album(dir: &Path) -> String {
    let chemin = dir.canonicalize().unwrap_or_else(|_| dir.to_path_buf());
    booklibre_core::export::empreinte(chemin.to_string_lossy().as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Un UUID v4 en minuscules, tiré de ce que la bibliothèque standard tient de
/// l'aléa du système (`RandomState`). L'identifiant d'installation n'est pas
/// un secret : le Worker n'en garde qu'une empreinte et ne s'en sert que pour
/// compter, donc le workspace ne gagne pas de crate pour l'écrire.
fn uuid_v4() -> String {
    use std::hash::{BuildHasher, Hasher};
    let tirage = |graine: u64| {
        let mut h = std::collections::hash_map::RandomState::new().build_hasher();
        h.write_u64(graine);
        h.write_u128(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos()),
        );
        h.finish()
    };
    let mut o = [0u8; 16];
    o[..8].copy_from_slice(&tirage(1).to_be_bytes());
    o[8..].copy_from_slice(&tirage(2).to_be_bytes());
    o[6] = (o[6] & 0x0f) | 0x40;
    o[8] = (o[8] & 0x3f) | 0x80;
    let h: String = o.iter().map(|b| format!("{b:02x}")).collect();
    format!(
        "{}-{}-{}-{}-{}",
        &h[0..8],
        &h[8..12],
        &h[12..16],
        &h[16..20],
        &h[20..32]
    )
}

/// L'identifiant d'installation, tiré et gardé à la première demande.
fn installation(verrou: &Mutex<()>, dir: &Path) -> Result<String, String> {
    modifier(verrou, dir, |s| {
        Ok(s.installation.get_or_insert_with(uuid_v4).clone())
    })
}

// ---- ce que la fenêtre voit ------------------------------------------------------------

/// L'état d'un aperçu pour la fenêtre : ni identifiant, ni jeton.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Vue {
    /// Cette installation tient le jeton de l'aperçu de cet album.
    pub gere: bool,
    /// L'adresse publique, jugée (A21), quand le serveur l'a rendue.
    pub url: Option<String>,
    pub expire_le: Option<String>,
    /// Le serveur ne connaît plus cet aperçu : expiré ou supprimé. Le jeton a
    /// été oublié.
    pub disparu: bool,
    /// Le serveur n'a pas répondu : la fenêtre garde ce que l'album dit.
    pub injoignable: bool,
}

impl Vue {
    fn rien() -> Self {
        Vue {
            gere: false,
            url: None,
            expire_le: None,
            disparu: false,
            injoignable: false,
        }
    }
}

/// Relit l'état de l'aperçu de cet album quand le panneau d'Envoi s'ouvre.
///
/// **Sans aperçu connu de cette installation, aucun appel** : l'album copié
/// d'ailleurs porte un lien, pas un jeton, et la fenêtre en tire seule
/// « géré depuis un autre ordinateur ». Un 404 est la réponse unique du
/// serveur à un aperçu expiré, supprimé ou inconnu : le jeton est oublié.
pub fn etat(verrou: &Mutex<()>, dir: &Path, api: &Apercus<'_>, album: &str) -> Result<Vue, String> {
    let Some(g) = lire_sous(verrou, dir)?.trouver(album, api.mode).cloned() else {
        return Ok(Vue::rien());
    };
    match api.lire_etat(&g.id, &g.jeton) {
        Ok(e) => Ok(Vue {
            gere: true,
            url: e.url.filter(|_| e.etat == "publie"),
            expire_le: e.expire_le.filter(|_| e.etat == "publie"),
            disparu: false,
            injoignable: false,
        }),
        Err(Erreur::Serveur { statut: 404, .. }) => {
            modifier(verrou, dir, |s| {
                s.oublier(album, api.mode);
                Ok(())
            })?;
            Ok(Vue {
                disparu: true,
                ..Vue::rien()
            })
        }
        Err(Erreur::Reseau(_)) => Ok(Vue {
            gere: true,
            injoignable: true,
            ..Vue::rien()
        }),
        Err(e) => Err(e.code()),
    }
}

// ---- le fil d'une publication ---------------------------------------------------------------

/// Une publication en cours : le brouillon que le serveur a ouvert, et les
/// images qu'il a déjà reçues. Tenue par l'app (`AppState`), jamais par la
/// fenêtre : la révision ne se rejoue pas d'ailleurs.
#[derive(Debug)]
pub struct EnCours {
    pub album: String,
    pub id: String,
    pub revision: String,
    pub planches: usize,
    pub recues: BTreeSet<String>,
}

impl EnCours {
    /// Les noms que le brouillon attend : la couverture, l'image sociale et
    /// une image par planche.
    fn attendus(&self) -> BTreeSet<String> {
        ["couverture".to_string(), "social".to_string()]
            .into_iter()
            .chain((0..self.planches).map(|i| i.to_string()))
            .collect()
    }
}

/// Ouvre un brouillon. Sans aperçu connu de cet album : une création, et
/// l'identifiant et le jeton vont dans `apercus.json` **avant** toute image
/// (un brouillon perdu expire de lui-même à deux heures, mais un aperçu publié
/// dont le jeton aurait été perdu resterait en ligne trente jours). Avec un
/// aperçu connu : une révision, au même lien ; si le serveur ne le connaît
/// plus, on en crée un neuf.
pub fn preparer(
    verrou: &Mutex<()>,
    dir: &Path,
    api: &Apercus<'_>,
    album: &str,
    titre: &str,
    planches: usize,
) -> Result<EnCours, String> {
    let connu = lire_sous(verrou, dir)?.trouver(album, api.mode).cloned();
    if let Some(g) = connu {
        match api.reviser(&g.id, &g.jeton, titre, planches) {
            Ok(revision) => {
                return Ok(EnCours {
                    album: album.to_string(),
                    id: g.id,
                    revision,
                    planches,
                    recues: BTreeSet::new(),
                })
            }
            Err(Erreur::Serveur { statut: 404, .. }) => {
                modifier(verrou, dir, |s| {
                    s.oublier(album, api.mode);
                    Ok(())
                })?;
            }
            Err(e) => return Err(e.code()),
        }
    }
    let inst = installation(verrou, dir)?;
    let b = api.creer(titre, &inst, planches).map_err(|e| e.code())?;
    let garde = Gardee {
        id: b.id.clone(),
        jeton: b.jeton,
        mode: api.mode,
        album: album.to_string(),
    };
    modifier(verrou, dir, |s| {
        s.poser(garde);
        Ok(())
    })?;
    Ok(EnCours {
        album: album.to_string(),
        id: b.id,
        revision: b.revision,
        planches,
        recues: BTreeSet::new(),
    })
}

/// Pose une image du brouillon. Le jeton se relit ici : il ne sort pas du
/// fichier.
pub fn image(
    verrou: &Mutex<()>,
    dir: &Path,
    api: &Apercus<'_>,
    en_cours: &mut EnCours,
    nom: &str,
    jpeg: &[u8],
) -> Result<(), String> {
    if !en_cours.attendus().contains(nom) {
        return Err("image_inconnue".into());
    }
    let g = lire_sous(verrou, dir)?
        .trouver(&en_cours.album, api.mode)
        .cloned()
        .ok_or("introuvable")?;
    api.televerser(&g.id, &g.jeton, &en_cours.revision, nom, jpeg)
        .map_err(|e| e.code())?;
    en_cours.recues.insert(nom.to_string());
    Ok(())
}

/// Publie le brouillon : le lien, et l'expiration que **le serveur** a fixée.
pub fn publier(
    verrou: &Mutex<()>,
    dir: &Path,
    api: &Apercus<'_>,
    en_cours: &EnCours,
) -> Result<Vue, String> {
    if en_cours.recues != en_cours.attendus() {
        return Err("images_incompletes".into());
    }
    let g = lire_sous(verrou, dir)?
        .trouver(&en_cours.album, api.mode)
        .cloned()
        .ok_or("introuvable")?;
    let p = api
        .publier(&g.id, &g.jeton, &en_cours.revision)
        .map_err(|e| e.code())?;
    Ok(Vue {
        gere: true,
        url: Some(p.url),
        expire_le: Some(p.expire_le),
        disparu: false,
        injoignable: false,
    })
}

/// Supprime l'aperçu de cet album : le serveur d'abord, l'oubli du jeton
/// seulement sur son 204 ou son 404 (qui dit qu'il n'y a plus rien à
/// supprimer). Une panne laisse tout comme avant.
pub fn supprimer(
    verrou: &Mutex<()>,
    dir: &Path,
    api: &Apercus<'_>,
    album: &str,
) -> Result<(), String> {
    let g = lire_sous(verrou, dir)?
        .trouver(album, api.mode)
        .cloned()
        .ok_or("introuvable")?;
    match api.supprimer(&g.id, &g.jeton) {
        Ok(()) | Err(Erreur::Serveur { statut: 404, .. }) => modifier(verrou, dir, |s| {
            s.oublier(album, api.mode);
            Ok(())
        }),
        Err(e) => Err(e.code()),
    }
}

/// Ce que l'aperçu écrit au journal : des phrases fixes, aucune valeur,
/// rien qu'un rapport de Signaler ne puisse citer.
#[derive(Debug, Clone, Copy)]
pub enum Evenement {
    Publie,
    Echoue,
    Supprime,
}

pub fn journal(e: Evenement) {
    booklibre_core::log::line(match e {
        Evenement::Publie => "aperçu : publié",
        Evenement::Echoue => "aperçu : publication en échec",
        Evenement::Supprime => "aperçu : supprimé",
    });
}

#[cfg(test)]
mod tests;
