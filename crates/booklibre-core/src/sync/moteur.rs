//! Ce qui part, ce qui arrive, et qui décide quand deux appareils divergent.
//!
//! À côté d'`album.json`, `synchro.json` retient la dernière version commune à
//! cette machine et au serveur : son numéro et l'empreinte de son contenu. Il
//! suffit à dire qui a changé depuis. Il est jetable : sans lui, un album
//! présent des deux côtés est comparé, puis montré comme un désaccord s'il
//! diffère. Il vit dans le dossier de l'album et non dans les données de l'app
//! pour qu'une copie du dossier porte sa propre histoire : deux copies d'un
//! même album se disputent alors une version, au lieu de s'écraser.

use super::client::{panne, Client, Ecriture, Place, Tete, Verdict, VersionEnPlace};
use super::enveloppe::{self, Enveloppe};
use super::transport::{Condition, Depot, Panne, PHOTO_MAX};
use super::{local, Erreur, Res};
use crate::confinement::Racine;
use crate::export::{hex_sha256, sha256_du_fichier};
use crate::model::Album;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use unicode_normalization::UnicodeNormalization;

pub const FICHIER: &str = "synchro.json";
/// Un lot tient dans la demi-heure que vit une adresse d'envoi.
const LOT_PHOTOS: usize = 20;
const LOT_OCTETS: u64 = 200_000_000;
const LOT_ADRESSES: usize = 20;
const TOURS: usize = 4;
/// Ce que le serveur admet par album : au-delà, la réponse ne vient pas de lui.
const PHOTOS_MAX: usize = 2_000;
/// Le double de l'espace d'un compte : un album peut montrer deux fois la même
/// photo sous deux noms, qui ne compte là-bas qu'une fois.
const RECEPTION_MAX: u64 = 10_000_000_000;
/// Ce qu'une réception laisse toujours libre sur le disque.
const MARGE_DISQUE: u64 = 300_000_000;
/// Une photo plus grande ne se lit pas : la borne que `image` met déjà aux JPEG
/// et aux PNG (512 Mio une fois décodée), et que le décodeur du système n'a pas.
/// Quelques octets suffisent à annoncer une image qui viderait la mémoire.
const PIXELS_MAX: u64 = 512 * 1024 * 1024 / 3;
/// Un `.partiel` de cet âge n'est plus celui de personne.
const PARTIEL_VIEUX: std::time::Duration = std::time::Duration::from_secs(24 * 3600);
/// Un `.partiel` écrit depuis moins longtemps sert peut-être encore : sur un
/// disque partagé, le processus qu'il nomme vit sur une autre machine. Le réseau
/// muet se coupe bien avant.
const PARTIEL_NEUF: std::time::Duration = std::time::Duration::from_secs(600);
/// Les versions écartées gardées à côté de l'album. Au-delà, la plus vieille
/// laisse la place.
const COPIES_MAX: usize = 20;
const COPIE: &str = "album.ecarte-";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Etat {
    format: u32,
    /// Le compte, haché avec l'album : le dossier ne dit pas à qui il est.
    compte: String,
    album_id: String,
    version: u64,
    /// Quand le serveur a enregistré cette version. Le numéro seul ne suffit
    /// pas : un compte effacé puis recréé repart de 1.
    enregistree: Option<String>,
    empreinte: String,
    /// L'heure de la dernière synchro réussie.
    date: String,
}

fn lire_etat(dir: &Path, compte: &str, id: &str) -> Option<Etat> {
    let e: Etat = serde_json::from_str(&fs::read_to_string(dir.join(FICHIER)).ok()?).ok()?;
    (e.format == 1 && e.compte == compte && e.album_id == id).then_some(e)
}

/// La date de la dernière synchro de cet album, si ce compte l'a déjà faite.
pub fn derniere_synchro(client: &Client, dir: &Path) -> Res<Option<String>> {
    let id = album_id_du_disque(dir)?;
    Ok(lire_etat(dir, &compte(client, &id)?, &id).map(|e| e.date))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sens {
    Envoi,
    Reception,
}

/// Où en est un transfert.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Progres {
    pub sens: Sens,
    pub photos: usize,
    pub sur: usize,
    /// Les octets passés de la photo en cours.
    pub octets: u64,
}

/// Ce que l'appelant entend et comment il arrête.
pub struct Suivi<'a> {
    pub dire: &'a (dyn Fn(Progres) + Sync),
    pub arret: &'a AtomicBool,
    /// Demandé avant de recevoir dans ce dossier, puis de nouveau juste avant
    /// d'y écrire : l'appelant répond faux si l'album est ouvert chez lui, et
    /// sinon n'en laisse plus rien ouvrir ni écrire jusqu'au retour. Le
    /// marqueur d'[`crate::ouvert`] ne dit que les autres processus, et
    /// l'iPhone n'en pose pas.
    pub reserver: &'a (dyn Fn(&Path) -> bool + Sync),
}

impl Suivi<'_> {
    /// Rien, ici ni ailleurs, ne tient cet album en mémoire.
    fn remplacable(&self, dir: &Path) -> Res<()> {
        if (self.reserver)(dir) && crate::ouvert::ouvert_ailleurs(dir).is_none() {
            Ok(())
        } else {
            Err(Erreur::OuvertAilleurs)
        }
    }

    fn verifier(&self) -> Res<()> {
        if self.arret.load(Ordering::Relaxed) {
            Err(Erreur::Interrompu)
        } else {
            Ok(())
        }
    }
}

/// Deux versions différentes du même album. Rien n'est écrit tant que la
/// personne n'a pas choisi.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Desaccord {
    pub album_id: String,
    /// La version du serveur montrée à la personne : c'est contre elle, et
    /// aucune autre, que vaut son choix.
    pub serveur: VersionEnPlace,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Issue {
    AJour,
    Envoye {
        version: u64,
    },
    Recu(Recu),
    Conflit(Desaccord),
    /// Retiré du serveur depuis un autre appareil. L'album d'ici reste.
    SupprimeAilleurs,
    /// Synchronisé un jour, et le serveur n'en sait plus rien (données
    /// effacées). Le renvoyer demande un geste.
    AbsentDuServeur,
    /// Ce compte n'a jamais eu cet album : il n'y entre que sur un geste
    /// ([`Client::renvoyer`]), même s'il se synchronisait avec un autre.
    JamaisEnvoye,
}

/// Un album reçu et écrit.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Recu {
    pub version: u64,
    /// Les fichiers posés dans le dossier des photos, avec leur taille.
    pub posees: Vec<(String, u64)>,
    /// Reçues sous un autre nom : le leur était pris par une autre photo, ou
    /// ne s'écrit pas sur ce système. (nom d'origine, nom d'ici)
    pub renommees: Vec<(String, String)>,
    /// Les polices que cette machine n'a pas : l'album s'affiche avec une autre.
    pub polices_absentes: Vec<String>,
    /// Les photos dont la vignette n'a pas pu être faite.
    pub sans_vignette: usize,
}

/// Une version écartée à la suite d'un choix.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choix {
    pub issue: Issue,
    /// La version non retenue est gardée 30 jours sur le serveur.
    pub gardee_sur_serveur: bool,
}

fn compte(client: &Client, id: &str) -> Res<String> {
    let s = client.session()?.ok_or(Erreur::Deconnecte)?;
    Ok(hex_sha256(
        format!(
            "booklibre-synchro\n{}\n{id}\n{}",
            super::bucket(client.mode),
            s.email.trim().to_lowercase()
        )
        .as_bytes(),
    ))
}

/// Le compte connecté, haché : ce qu'une machine peut retenir de lui.
pub fn cle_du_compte(client: &Client) -> Res<String> {
    compte(client, "")
}

/// Une seule synchro à la fois par dossier, d'une fenêtre ou d'un processus à
/// l'autre. Le verrou est sur le dossier lui-même, qui n'en garde rien : le
/// dossier temporaire dépend du processus. Là où un dossier ne se verrouille pas
/// (Windows, certains disques réseau), un fichier temporaire à son nom.
fn verrouiller(dir: &Path) -> Res<fs::File> {
    let vrai = dir.canonicalize().map_err(local)?;
    #[cfg(unix)]
    if let Ok(f) = fs::File::open(&vrai) {
        match f.try_lock() {
            Ok(()) => return Ok(f),
            Err(fs::TryLockError::WouldBlock) => return Err(Erreur::DejaEnCours),
            Err(fs::TryLockError::Error(_)) => {}
        }
    }
    let nom = hex_sha256(vrai.to_string_lossy().as_bytes());
    let f = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(std::env::temp_dir().join(format!("booklibre-synchro-{}.verrou", &nom[..24])))
        .map_err(local)?;
    match f.try_lock() {
        Ok(()) => Ok(f),
        Err(fs::TryLockError::WouldBlock) => Err(Erreur::DejaEnCours),
        Err(fs::TryLockError::Error(e)) => Err(local(e)),
    }
}

fn album_id_du_disque(dir: &Path) -> Res<String> {
    crate::portable::lire_fichier(&dir.join("album.json"))
        .map(|a| a.album_id)
        .map_err(local)
}

struct Local {
    album: Album,
    enveloppe: Enveloppe,
    /// Les empreintes qu'`album.json` portait avant de regarder le dossier.
    ecrites: BTreeMap<String, String>,
    /// Ce qui a changé depuis sans être confirmé. Illisible : `None`, et tout
    /// est à confirmer.
    changees: Option<crate::portable::Changees>,
}

impl Local {
    /// Les photos présentes qui ne sont pas celles que l'album connaissait, avec
    /// leur empreinte d'aujourd'hui. `lieu.json` peut désigner n'importe quel
    /// dossier, et un nom courant (`IMG_0001.jpg`) s'y trouve : sans cette
    /// question, les photos de quelqu'un d'autre partiraient. Ouvrir ou
    /// enregistrer l'album n'y répond pas ([`crate::portable::Changees`]).
    fn a_confirmer(&self) -> Res<BTreeMap<String, String>> {
        let racine = Racine::new(Path::new(&self.album.root));
        let mut v = BTreeMap::new();
        for (src, sha) in &self.enveloppe.photos {
            verifier_nom(src)?;
            if self.album.root.is_empty() || !racine.chemin(src).is_ok_and(|p| p.is_file()) {
                continue;
            }
            let connue = self
                .changees
                .as_ref()
                .is_some_and(|c| c.reconnait(src, self.ecrites.get(src), sha));
            if !connue {
                v.insert(src.clone(), sha.clone());
            }
        }
        Ok(v)
    }

    fn reconnu(&self) -> Res<()> {
        if self.a_confirmer()?.is_empty() {
            Ok(())
        } else {
            Err(Erreur::PhotosNonReconnues)
        }
    }
}

/// Les photos à montrer après [`Erreur::PhotosNonReconnues`] : leur nom, et
/// l'empreinte qui vaudra confirmation.
pub fn photos_a_confirmer(dir: &Path) -> Res<BTreeMap<String, String>> {
    lire_local(dir)?.a_confirmer()
}

/// Le fichier d'une de ces photos, pour la montrer. Aucune autre du dossier ne
/// se demande par là, et une démesurée ne se décode pas pour être vue.
pub fn photo_a_confirmer(dir: &Path, src: &str) -> Res<PathBuf> {
    let ici = lire_local(dir)?;
    ici.a_confirmer()?
        .contains_key(src)
        .then(|| Racine::new(Path::new(&ici.album.root)).chemin(src).ok())
        .flatten()
        .filter(|p| !demesuree(p))
        .ok_or_else(|| Erreur::PhotosIntrouvables(vec![src.to_string()]))
}

/// La personne a vu ces photos et dit que ce sont les siennes. `vues` est ce que
/// [`photos_a_confirmer`] a rendu : une photo changée depuis se redemande.
pub fn confirmer_photos(dir: &Path, vues: &BTreeMap<String, String>) -> Res<()> {
    let _seul = verrouiller(dir)?;
    let ici = lire_local(dir)?;
    crate::portable::confirmer_changees(dir, &ici.album, vues).map_err(local)
}

/// L'album de la machine, tel qu'il partirait.
fn lire_local(dir: &Path) -> Res<Local> {
    let ecrit = crate::portable::lire_fichier(&dir.join("album.json")).map_err(local)?;
    // L'ouverture dans l'app migre et pose les empreintes, devant quelqu'un qui
    // voit les photos. Le faire ici ferait de n'importe quel dossier le bon.
    if ecrit.version < crate::model::SCHEMA || ecrit.album_id.is_empty() {
        return Err(Erreur::AlbumAncien);
    }
    let mut album = crate::portable::lire(dir).map_err(local)?;
    crate::portable::completer(dir, &mut album);
    let enveloppe = enveloppe::preparer(&album)?;
    // Les noms d'ici, tels que l'enveloppe les écrit.
    let ecrites = ecrit
        .photos
        .into_iter()
        .map(|(src, sha)| {
            if cfg!(windows) {
                (src.replace('\\', "/"), sha)
            } else {
                (src, sha)
            }
        })
        .collect();
    Ok(Local {
        album,
        enveloppe,
        ecrites,
        // Après la résolution : elle vient peut-être d'y écrire.
        changees: crate::portable::Changees::lire(dir).ok(),
    })
}

impl Client<'_> {
    /// Met un album de la machine d'accord avec le serveur, dans le sens où il
    /// a changé. Changé des deux côtés, il rend [`Issue::Conflit`].
    pub fn synchroniser(&self, dir: &Path, suivi: &Suivi) -> Res<Issue> {
        let c = self.sous(suivi.arret)?;
        let _seul = verrouiller(dir)?;
        c.accorder(dir, suivi)
    }

    fn accorder(&self, dir: &Path, suivi: &Suivi) -> Res<Issue> {
        let ici = lire_local(dir)?;
        let id = ici.album.album_id.clone();
        let etat = lire_etat(dir, &compte(self, &id)?, &id);
        let liste = self.albums()?;
        let tete = liste.albums.iter().find(|t| t.album_id == id);
        let Some(tete) = tete else {
            if liste.deleted.iter().any(|d| d.album_id == id) {
                return Ok(Issue::SupprimeAilleurs);
            }
            if etat.is_some() {
                return Ok(Issue::AbsentDuServeur);
            }
            return Ok(Issue::JamaisEnvoye);
        };
        let Some(e) = etat else {
            return self.comparer(dir, &ici, Some(en_place(tete)));
        };
        let change_ici = e.empreinte != ici.enveloppe.empreinte;
        let meme = e.version == tete.version
            && e.enregistree.is_some()
            && e.enregistree == tete.qui.saved_at;
        if meme && change_ici {
            return self.envoyer(dir, &ici, Condition::Version(e.version), suivi);
        }
        if meme {
            return Ok(Issue::AJour);
        }
        if !change_ici && e.version < tete.version {
            // La version d'ici est-elle bien une aïeule de celle du serveur ?
            let trace = self
                .versions(&id)?
                .into_iter()
                .find(|t| t.version == e.version);
            // Absente de la liste, elle est trop vieille ou d'un compte recréé :
            // rien ne le dit, la personne choisit.
            if trace.is_some_and(|t| t.qui.saved_at.is_some() && t.qui.saved_at == e.enregistree) {
                return self
                    .remplacer(dir, &ici, &en_place(tete), suivi)
                    .map(Issue::Recu);
            }
        }
        self.comparer(dir, &ici, Some(en_place(tete)))
    }

    /// Envoie un album que ce compte n'a pas, ou n'a plus, sur demande de la
    /// personne.
    pub fn renvoyer(&self, dir: &Path, suivi: &Suivi) -> Res<Issue> {
        let c = self.sous(suivi.arret)?;
        let _seul = verrouiller(dir)?;
        c.envoyer(dir, &lire_local(dir)?, Condition::Absent, suivi)
    }

    /// Retire tous les albums du serveur. Ceux des machines ne bougent pas. Le
    /// serveur garde encore 30 jours ce qu'il retire : seule la suppression du
    /// compte efface aussitôt. Rend le nombre d'albums retirés.
    pub fn tout_retirer(&self) -> Res<usize> {
        let jamais = AtomicBool::new(false);
        let c = self.sous(&jamais)?;
        let mut n = 0;
        for _ in 0..TOURS {
            let albums = c.albums()?.albums;
            if albums.is_empty() {
                return Ok(n);
            }
            for t in albums {
                // Écrit entre-temps par un autre appareil : le tour suivant.
                if let Ecriture::Faite { .. } = c.supprimer_album(&t.album_id, t.version)? {
                    n += 1;
                }
            }
        }
        if c.albums()?.albums.is_empty() {
            Ok(n)
        } else {
            Err(Erreur::ServeurIndisponible)
        }
    }

    /// `d` parle-t-il encore de la version en place ? Le numéro et l'heure : un
    /// compte recréé reprend les mêmes numéros. Sinon, ce qu'il en est.
    fn perime(&self, dir: &Path, ici: &Local, d: &Desaccord) -> Res<Option<Issue>> {
        let tete = self
            .albums()?
            .albums
            .iter()
            .find(|t| t.album_id == d.album_id)
            .map(en_place);
        match tete {
            Some(t) if memes(&t, &d.serveur) => Ok(None),
            t => self.comparer(dir, ici, t).map(Some),
        }
    }

    /// Les deux côtés ont bougé, ou une réponse s'est perdue : même contenu,
    /// c'est réglé ; sinon la personne choisit.
    fn comparer(&self, dir: &Path, ici: &Local, serveur: Option<VersionEnPlace>) -> Res<Issue> {
        let Some(serveur) = serveur else {
            return Ok(Issue::SupprimeAilleurs);
        };
        let id = &ici.album.album_id;
        let v = self.album(id, Some(serveur.version))?;
        // Un album illisible ici (plus récent) reste un désaccord à dire comme tel.
        let la = enveloppe::preparer(&enveloppe::ouvrir(&v.envelope, id)?)?;
        if la.empreinte == ici.enveloppe.empreinte {
            self.noter(dir, id, (v.version, v.qui.saved_at), &la.empreinte)?;
            return Ok(Issue::AJour);
        }
        Ok(Issue::Conflit(Desaccord {
            album_id: id.clone(),
            serveur,
        }))
    }

    fn noter(
        &self,
        dir: &Path,
        id: &str,
        (version, enregistree): (u64, Option<String>),
        empreinte: &str,
    ) -> Res<()> {
        let e = Etat {
            format: 1,
            compte: compte(self, id)?,
            album_id: id.to_string(),
            version,
            enregistree,
            empreinte: empreinte.to_string(),
            date: chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
        };
        crate::portable::ecrire_atomique(
            dir,
            FICHIER,
            &serde_json::to_string_pretty(&e).map_err(local)?,
        )
        .map_err(local)
    }

    // --- Envoyer ---

    /// Le serveur dit lui-même quelles photos lui manquent : l'album part
    /// d'abord, et revient tant qu'il en réclame. Une photo déjà rangée ne
    /// coûte donc ni annonce ni octet.
    fn deposer_album(
        &self,
        ici: &Local,
        suivi: &Suivi,
        ecrire: &dyn Fn() -> Res<Ecriture>,
    ) -> Res<Ecriture> {
        // Le seul passage vers le serveur : la question se pose ici, pas dans
        // l'écran.
        if self.accord.as_ref() != Some(&cle_du_compte(self)?) {
            return Err(Erreur::AccordManquant);
        }
        ici.reconnu()?;
        for _ in 0..TOURS {
            suivi.verifier()?;
            match ecrire()? {
                Ecriture::PhotosManquantes(m) => self.envoyer_photos(ici, &m, suivi)?,
                e => return Ok(e),
            }
        }
        Err(Erreur::ServeurIndisponible)
    }

    fn envoyer(&self, dir: &Path, ici: &Local, si: Condition, suivi: &Suivi) -> Res<Issue> {
        let id = &ici.album.album_id;
        let e = self.deposer_album(ici, suivi, &|| self.ecrire(id, &ici.enveloppe.corps, si))?;
        match e {
            Ecriture::Faite { version, saved_at } => {
                self.noter(dir, id, (version, saved_at), &ici.enveloppe.empreinte)?;
                Ok(Issue::Envoye { version })
            }
            Ecriture::Conflit(c) => self.comparer(dir, ici, c),
            Ecriture::Introuvable => Ok(Issue::SupprimeAilleurs),
            Ecriture::PhotosManquantes(_) => Err(Erreur::ServeurIndisponible),
        }
    }

    fn envoyer_photos(&self, ici: &Local, manquent: &[String], suivi: &Suivi) -> Res<()> {
        let par_sha: BTreeMap<&String, &String> = ici
            .enveloppe
            .photos
            .iter()
            .map(|(src, sha)| (sha, src))
            .collect();
        let racine = Racine::new(Path::new(&ici.album.root));
        let mut a_faire: Vec<Envoi> = Vec::new();
        let (mut perdues, mut lourdes) = (Vec::new(), Vec::new());
        for sha in manquent.iter().collect::<BTreeSet<_>>() {
            // Le serveur ne réclame que ce que l'album cite.
            let src = par_sha
                .get(sha)
                .ok_or_else(|| Erreur::ReponseDangereuse("photo que l'album ne cite pas".into()))?;
            // Un album venu d'ailleurs peut citer n'importe quel nom, et dire où
            // chercher : seule une photo part.
            verifier_nom(src)?;
            let trouve = (!ici.album.root.is_empty())
                .then(|| racine.chemin(src).ok())
                .flatten()
                .and_then(|p| {
                    fs::metadata(&p)
                        .ok()
                        .filter(|m| m.is_file())
                        .map(|m| (p, m.len()))
                });
            match trouve {
                None => perdues.push(src.to_string()),
                // Aucun autre appareil ne la recevrait.
                Some((p, o)) if o > PHOTO_MAX || demesuree(&p) => {
                    lourdes.push((src.to_string(), "too_large".into()))
                }
                Some((chemin, octets)) => a_faire.push(Envoi {
                    sha: sha.clone(),
                    src: src.to_string(),
                    chemin,
                    octets,
                }),
            }
        }
        if !perdues.is_empty() {
            return Err(Erreur::PhotosIntrouvables(perdues));
        }
        if !lourdes.is_empty() {
            return Err(Erreur::PhotosRefusees(lourdes));
        }
        let sur = a_faire.len();
        let mut faites = 0;
        let mut refusees = Vec::new();
        while !a_faire.is_empty() {
            let mut lot = Vec::new();
            let mut poids = 0;
            while let Some(e) = a_faire.last() {
                if !lot.is_empty() && (lot.len() == LOT_PHOTOS || poids + e.octets > LOT_OCTETS) {
                    break;
                }
                poids += e.octets;
                lot.extend(a_faire.pop());
            }
            let n = lot.len();
            refusees.extend(self.envoyer_lot(lot, faites, sur, suivi)?);
            faites += n;
        }
        if refusees.is_empty() {
            Ok(())
        } else {
            Err(Erreur::PhotosRefusees(refusees))
        }
    }

    /// Un lot, repris jusqu'à ce que chaque photo soit rangée ou refusée. Rend
    /// les refusées. Une coupure laisse les photos rangées rangées.
    fn envoyer_lot(
        &self,
        mut reste: Vec<Envoi>,
        faites: usize,
        sur: usize,
        suivi: &Suivi,
    ) -> Res<Vec<(String, String)>> {
        let mut refusees = Vec::new();
        let total = reste.len();
        let mut derniere = Erreur::ServeurIndisponible;
        for tour in 0..TOURS {
            if tour > 0 {
                self.attendre(super::client::ATTENTES[0]);
            }
            let annonce: Vec<(String, u64)> =
                reste.iter().map(|e| (e.sha.clone(), e.octets)).collect();
            let mut envois: BTreeMap<String, String> = BTreeMap::new();
            for p in self.annoncer(&annonce)? {
                match p {
                    Place::Present { sha256 } => reste.retain(|e| e.sha != sha256),
                    Place::Upload {
                        sha256,
                        upload_id,
                        url,
                        headers,
                    } => {
                        suivi.verifier()?;
                        // L'adresse signée partirait sans demander à qui.
                        self.session_tenue()?;
                        let Some(i) = reste.iter().position(|e| e.sha == sha256) else {
                            return Err(Erreur::ReponseDangereuse("photo non annoncée".into()));
                        };
                        let e = &reste[i];
                        let Some(contenu) = e.contenu() else {
                            refusees.push((reste.swap_remove(i).src, "hash_mismatch".into()));
                            continue;
                        };
                        let photos = faites + total - reste.len() + envois.len();
                        let avance = |octets| {
                            (suivi.dire)(Progres {
                                sens: Sens::Envoi,
                                photos,
                                sur,
                                octets,
                            });
                            !suivi.arret.load(Ordering::Relaxed)
                        };
                        let r = self.transport.deposer(
                            &Depot {
                                url: &url,
                                entetes: &entetes_de_depot(&headers, e.octets)?,
                                contenu,
                            },
                            &avance,
                        );
                        match r {
                            Ok(200..=299) => {
                                envois.insert(upload_id, sha256);
                            }
                            // Une adresse expirée ou un dépôt qui flanche : une
                            // annonce neuve au tour suivant.
                            Ok(_) => derniere = Erreur::ServeurIndisponible,
                            Err(Panne::Reseau(m)) => derniere = Erreur::HorsLigne(m),
                            Err(p) => return Err(panne(p)),
                        }
                    }
                }
            }
            if !envois.is_empty() {
                let ids: Vec<String> = envois.keys().cloned().collect();
                for (id, verdict) in self.ranger(&ids)? {
                    let Some(sha) = envois.get(&id) else { continue };
                    match verdict {
                        Verdict::Ready => reste.retain(|e| &e.sha != sha),
                        Verdict::Rejected { reason } => {
                            if let Some(i) = reste.iter().position(|e| &e.sha == sha) {
                                refusees.push((reste.swap_remove(i).src, reason));
                            }
                        }
                        _ => derniere = Erreur::ServeurIndisponible,
                    }
                }
            }
            if reste.is_empty() {
                return Ok(refusees);
            }
        }
        Err(derniere)
    }

    // --- Choisir ---

    /// La personne garde la version de cette machine. Celle du serveur est
    /// écartée, et s'y retrouve 30 jours.
    pub fn garder_ici(&self, dir: &Path, d: &Desaccord, suivi: &Suivi) -> Res<Choix> {
        let c = self.sous(suivi.arret)?;
        let _seul = verrouiller(dir)?;
        c.imposer(dir, d, suivi)
    }

    fn imposer(&self, dir: &Path, d: &Desaccord, suivi: &Suivi) -> Res<Choix> {
        let ici = lire_local(dir)?;
        verifier_album(&ici, d)?;
        if let Some(issue) = self.perime(dir, &ici, d)? {
            return Ok(Choix {
                issue,
                gardee_sur_serveur: false,
            });
        }
        let issue = self.envoyer(dir, &ici, Condition::Version(d.serveur.version), suivi)?;
        let gardee = matches!(issue, Issue::Envoye { .. })
            // La version est déjà remplacée, donc gardée : un raté ici ne
            // défait pas le choix.
            && self.ecarter_version(&d.album_id, d.serveur.version).unwrap_or(false);
        Ok(Choix {
            issue,
            gardee_sur_serveur: gardee,
        })
    }

    /// La personne prend la version du serveur. Celle d'ici est d'abord mise à
    /// l'abri : dans un fichier à côté de l'album, et sur le serveur s'il y a
    /// la place.
    pub fn garder_serveur(&self, dir: &Path, d: &Desaccord, suivi: &Suivi) -> Res<Choix> {
        let c = self.sous(suivi.arret)?;
        let _seul = verrouiller(dir)?;
        c.ceder(dir, d, suivi)
    }

    fn ceder(&self, dir: &Path, d: &Desaccord, suivi: &Suivi) -> Res<Choix> {
        let ici = lire_local(dir)?;
        verifier_album(&ici, d)?;
        if let Some(issue) = self.perime(dir, &ici, d)? {
            return Ok(Choix {
                issue,
                gardee_sur_serveur: false,
            });
        }
        let ecart = self.deposer_album(&ici, suivi, &|| {
            self.ecarter_enveloppe(&d.album_id, &ici.enveloppe.corps, d.serveur.version)
        });
        let gardee = match ecart {
            Ok(Ecriture::Faite { .. }) => true,
            // Le serveur a encore bougé : le choix ne valait plus.
            Ok(Ecriture::Conflit(c)) => {
                return Ok(Choix {
                    issue: self.comparer(dir, &ici, c)?,
                    gardee_sur_serveur: false,
                })
            }
            Ok(_) => {
                return Ok(Choix {
                    issue: Issue::SupprimeAilleurs,
                    gardee_sur_serveur: false,
                })
            }
            // Pas la place, ou des photos qui ne partent pas : la copie locale
            // suffit à ne rien perdre.
            Err(
                Erreur::QuotaPlein { .. }
                | Erreur::PhotosRefusees(_)
                | Erreur::PhotosIntrouvables(_)
                | Erreur::PhotosNonReconnues,
            ) => false,
            Err(e) => return Err(e),
        };
        let recu = self.remplacer(dir, &ici, &d.serveur, suivi)?;
        Ok(Choix {
            issue: Issue::Recu(recu),
            gardee_sur_serveur: gardee,
        })
    }

    // --- Recevoir ---

    /// Reçoit un album que la machine n'a pas. `dir` n'en porte aucun ; un
    /// essai coupé se reprend dans le même dossier. `photos` est le dossier
    /// des originaux.
    pub fn recevoir(&self, id: &str, dir: &Path, photos: &Path, suivi: &Suivi) -> Res<Recu> {
        encore_libre(dir)?;
        fs::create_dir_all(dir).map_err(local)?;
        fs::create_dir_all(photos).map_err(local)?;
        let c = self.sous(suivi.arret)?;
        let _seul = verrouiller(dir)?;
        suivi.remplacable(dir)?;
        encore_libre(dir)?;
        c.poser(id, None, dir, photos, None, suivi)
    }

    /// Remplace l'album d'ici par `version`, et par aucune autre. Une copie de
    /// l'`album.json` d'ici reste toujours à côté.
    fn remplacer(
        &self,
        dir: &Path,
        ici: &Local,
        version: &VersionEnPlace,
        suivi: &Suivi,
    ) -> Res<Recu> {
        if ici.album.root.is_empty() || !Path::new(&ici.album.root).is_dir() {
            return Err(Erreur::PhotosIntrouvables(
                ici.enveloppe.photos.keys().cloned().collect(),
            ));
        }
        suivi.remplacable(dir)?;
        self.poser(
            &ici.album.album_id,
            Some(version),
            dir,
            Path::new(&ici.album.root),
            Some(ici),
            suivi,
        )
    }

    /// Photos, polices et vignettes, puis `album.json`, puis l'état : une
    /// coupure laisse l'album d'avant entier ou le nouveau complet, et les
    /// photos reçues ne se redemandent pas.
    fn poser(
        &self,
        id: &str,
        version: Option<&VersionEnPlace>,
        dir: &Path,
        racine: &Path,
        ici: Option<&Local>,
        suivi: &Suivi,
    ) -> Res<Recu> {
        let v = self.album(id, version.map(|t| t.version))?;
        if version.is_some_and(|t| t.qui.saved_at != v.qui.saved_at) {
            // Le compte a été recréé entre la question et la réponse.
            return Err(Erreur::ChangePendant);
        }
        let mut album = enveloppe::ouvrir(&v.envelope, id)?;
        // Tous les noms avant le premier octet : une réponse dangereuse ne
        // laisse rien derrière elle.
        for src in album.photos.keys() {
            verifier_nom(src)?;
        }
        if album.photos.values().collect::<BTreeSet<_>>().len() > PHOTOS_MAX {
            return Err(Erreur::ReponseDangereuse("trop de photos".into()));
        }
        let empreinte = enveloppe::preparer(&album)?.empreinte;
        let mut recu = Recu {
            version: v.version,
            ..Recu::default()
        };
        let rien = BTreeMap::new();
        let connues = ici.map_or(&rien, |i| &i.enveloppe.photos);
        let noms = self.recevoir_photos(&album.photos, racine, connues, &mut recu, suivi)?;
        enveloppe::renommer(&mut album, &mut |s| noms.get(s).cloned());
        album.root = racine.to_string_lossy().into_owned();
        suivi.verifier()?;
        recu.sans_vignette = vignettes(dir, racine, &album, suivi)?;
        suivi.verifier()?;
        // Le plus long est fait, et rien de l'album d'ici n'a bougé. La suite
        // est courte, ne s'arrête plus, et se défait si elle rate.
        let la = ici.map(|i| encore(dir, i, suivi)).transpose()?;
        if la.is_some() {
            mettre_de_cote(dir)?;
        } else {
            // Un album a pu naître ici pendant la réception.
            encore_libre(dir)?;
        }
        let faces = [crate::font::POLICE_TTF, crate::font::POLICE_OTF]
            .map(|n| (n, fs::read(dir.join(n)).ok()));
        let fin = || -> Res<Vec<String>> {
            // L'index garde les photos des deux albums tant que le nouveau
            // n'est pas en place, et se resserre ensuite.
            let deux: Vec<&Album> = [&album]
                .into_iter()
                .chain(la.as_ref().map(|l| &l.album))
                .collect();
            indexer(dir, racine, &deux)?;
            let absentes = polices(dir, &album);
            // Poser une police a pu demander de lire toutes celles du système.
            let la = ici.map(|i| encore(dir, i, suivi)).transpose()?;
            let mut neuf = album.clone();
            if let Some(la) = la {
                // Ce qui ne voyage pas : le lien d'aperçu, et les réglages des
                // photos que l'album ne montre pas.
                neuf.apercu = la.album.apercu;
                let montrees = enveloppe::montrees(&neuf);
                for (src, r) in la.album.reglages {
                    if !montrees.contains(&src) {
                        neuf.reglages.entry(src).or_insert(r);
                    }
                }
            } else {
                suivi.remplacable(dir)?;
                encore_libre(dir)?;
            }
            crate::build::write_album_json(dir, &neuf).map_err(local)?;
            Ok(absentes)
        };
        match fin() {
            Ok(a) => recu.polices_absentes = a,
            Err(e) => {
                if ici.is_some() {
                    remettre(dir, racine, &faces);
                }
                return Err(e);
            }
        }
        crate::portable::oublier_changees(dir, &album.photos);
        if ici.is_some() {
            // Un index trop large ne gêne rien : l'album, lui, est en place.
            let _ = indexer(dir, racine, &[&album]);
        }
        self.noter(dir, id, (v.version, v.qui.saved_at), &empreinte)?;
        Ok(recu)
    }

    /// Pose les photos qui manquent, sans jamais toucher à un fichier présent.
    /// Rend les noms changés.
    fn recevoir_photos(
        &self,
        photos: &BTreeMap<String, String>,
        racine: &Path,
        connues: &BTreeMap<String, String>,
        recu: &mut Recu,
        suivi: &Suivi,
    ) -> Res<BTreeMap<String, String>> {
        balayer_partiels(racine);
        let mut noms = BTreeMap::new();
        let mut a_prendre: Vec<(String, String)> = Vec::new();
        // `A.jpg` et `a.jpg` sont un seul fichier sur Mac et sous Windows, et
        // `é` s'écrit de deux façons.
        let mut pris: BTreeSet<String> = BTreeSet::new();
        for (src, sha) in photos {
            suivi.verifier()?;
            let nom = match placer(racine, src, sha, &pris)? {
                Sort::Deja(n) => n,
                Sort::APoser(n) => {
                    // La même photo est peut-être ici sous un autre nom : elle
                    // le garde, sauf si l'album la montre deux fois.
                    let jumelle = connues
                        .iter()
                        .filter(|(c, s)| *s == sha && !photos.contains_key(*c))
                        .map(|(c, _)| c)
                        .find(|c| {
                            !pris.contains(&cle(c))
                                && Racine::new(racine)
                                    .chemin(c)
                                    .is_ok_and(|p| sha256_du_fichier(&p).ok().as_ref() == Some(sha))
                        });
                    match jumelle {
                        Some(c) => c.clone(),
                        None => {
                            a_prendre.push((n.clone(), sha.clone()));
                            n
                        }
                    }
                }
            };
            // Déjà ici, aucun `installer` ne la jugera, et ses vignettes la
            // décoderaient. Son fichier reste : il est peut-être à la personne.
            if Racine::new(racine)
                .chemin(&nom)
                .is_ok_and(|p| demesuree(&p))
            {
                return Err(Erreur::ReponseDangereuse("photo démesurée".into()));
            }
            pris.insert(cle(&nom));
            if &nom != src {
                recu.renommees.push((src.clone(), nom.clone()));
                noms.insert(src.clone(), nom);
            }
        }
        let sur = a_prendre.len();
        let mut faites = 0;
        let mut budget = RECEPTION_MAX;
        for lot in a_prendre.chunks(LOT_ADRESSES) {
            let mut reste: Vec<&(String, String)> = lot.iter().collect();
            let mut derniere = Erreur::ServeurIndisponible;
            for tour in 0..TOURS {
                if tour > 0 {
                    self.attendre(super::client::ATTENTES[0]);
                }
                let shas: BTreeSet<String> = reste.iter().map(|(_, s)| s.clone()).collect();
                let adresses = self.adresses(&shas.into_iter().collect::<Vec<_>>())?;
                let absentes: Vec<String> = reste
                    .iter()
                    .filter(|(_, s)| !adresses.contains_key(s))
                    .map(|(n, _)| n.clone())
                    .collect();
                if !absentes.is_empty() {
                    return Err(Erreur::PhotosIntrouvables(absentes));
                }
                let mut encore = Vec::new();
                for p in reste {
                    let (nom, sha) = p;
                    suivi.verifier()?;
                    let tmp = partiel(racine, sha);
                    let avance = |octets| {
                        (suivi.dire)(Progres {
                            sens: Sens::Reception,
                            photos: faites,
                            sur,
                            octets,
                        });
                        !suivi.arret.load(Ordering::Relaxed)
                    };
                    // Les tailles ne sont pas annoncées : chaque photo a pour
                    // borne ce qui reste, sur le disque et de ce qu'un album
                    // peut peser.
                    let place =
                        (self.libres)(racine).map_or(u64::MAX, |l| l.saturating_sub(MARGE_DISQUE));
                    let max = PHOTO_MAX.min(budget).min(place);
                    if place == 0 {
                        return Err(Erreur::DisquePlein);
                    }
                    let r = self
                        .transport
                        .telecharger(&adresses[sha], &tmp, max, &avance);
                    let bonne =
                        matches!(r, Ok(200)) && sha256_du_fichier(&tmp).ok().as_ref() == Some(sha);
                    if bonne {
                        let o = installer(racine, &tmp, nom, sha)?;
                        budget = budget.saturating_sub(o);
                        recu.posees.push((nom.clone(), o));
                        faites += 1;
                        continue;
                    }
                    let _ = fs::remove_file(&tmp);
                    match r {
                        Err(Panne::Reseau(m)) => derniere = Erreur::HorsLigne(m),
                        Err(Panne::TropLourd) if max == place => return Err(Erreur::DisquePlein),
                        Err(e) => return Err(panne(e)),
                        Ok(200) => derniere = Erreur::ReponseDangereuse("photo altérée".into()),
                        Ok(_) => derniere = Erreur::ServeurIndisponible,
                    }
                    encore.push(p);
                }
                reste = encore;
                if reste.is_empty() {
                    break;
                }
            }
            if !reste.is_empty() {
                return Err(derniere);
            }
        }
        Ok(noms)
    }
}

struct Envoi {
    sha: String,
    src: String,
    chemin: PathBuf,
    octets: u64,
}

impl Envoi {
    /// La photo en mémoire, si elle a toujours l'empreinte et la taille
    /// annoncées. Le serveur refuserait une autre, mais après l'avoir reçue.
    fn contenu(&self) -> Option<Arc<Vec<u8>>> {
        let mut o = Vec::with_capacity(self.octets as usize + 1);
        fs::File::open(&self.chemin)
            .ok()?
            .take(self.octets + 1)
            .read_to_end(&mut o)
            .ok()?;
        (o.len() as u64 == self.octets && hex_sha256(&o) == self.sha).then(|| Arc::new(o))
    }
}

fn en_place(t: &Tete) -> VersionEnPlace {
    VersionEnPlace {
        version: t.version,
        qui: t.qui.clone(),
    }
}

/// La même version : son numéro et l'heure où le serveur l'a enregistrée.
fn memes(a: &VersionEnPlace, b: &VersionEnPlace) -> bool {
    a.version == b.version && a.qui.saved_at == b.qui.saved_at
}

/// L'album d'ici, s'il est toujours celui qu'on a lu au départ : la réception a
/// pu durer, et ce qui a été tapé entre-temps ne se perd pas.
fn encore(dir: &Path, ici: &Local, suivi: &Suivi) -> Res<Local> {
    suivi.remplacable(dir)?;
    let la = lire_local(dir)?;
    if la.enveloppe.empreinte == ici.enveloppe.empreinte {
        Ok(la)
    } else {
        Err(Erreur::ChangePendant)
    }
}

/// Le nom d'une copie : l'empreinte de son texte. Deux albums qui ne diffèrent
/// que par ce qui ne voyage pas ont ainsi deux copies.
fn nom_de_copie(texte: &[u8]) -> String {
    format!("{COPIE}{}.json", &hex_sha256(texte)[..12])
}

/// Copie l'`album.json` d'ici sous le nom de son contenu, et ne garde que les
/// [`COPIES_MAX`] dernières. Un fichier dont le nom ne dit pas le contenu n'est
/// pas à la synchro : elle ne le compte ni ne l'efface.
fn mettre_de_cote(dir: &Path) -> Res<()> {
    let texte = fs::read_to_string(dir.join("album.json")).map_err(local)?;
    let nom = nom_de_copie(texte.as_bytes());
    crate::portable::ecrire_atomique(dir, &nom, &texte).map_err(local)?;
    let mut autres: Vec<_> = fs::read_dir(dir)
        .map_err(local)?
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .filter(|e| {
            let n = e.file_name();
            let n = n.to_string_lossy();
            *n != *nom
                && n.starts_with(COPIE)
                && fs::read(e.path()).is_ok_and(|t| *n == *nom_de_copie(&t))
        })
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .collect();
    autres.sort();
    let trop = (autres.len() + 1).saturating_sub(COPIES_MAX);
    for (_, p) in autres.into_iter().take(trop) {
        let _ = fs::remove_file(p);
    }
    Ok(())
}

/// Le dossier d'une réception ne porte toujours aucun album.
fn encore_libre(dir: &Path) -> Res<()> {
    if dir.join("album.json").symlink_metadata().is_ok() {
        Err(Erreur::DossierOccupe)
    } else {
        Ok(())
    }
}

/// La fin d'une réception a raté : l'album d'ici est resté, sa police et son
/// index reviennent.
fn remettre(dir: &Path, racine: &Path, faces: &[(&str, Option<Vec<u8>>)]) {
    for (nom, avant) in faces {
        let p = dir.join(nom);
        if fs::read(&p).ok() == *avant {
            continue;
        }
        let _ = match avant {
            Some(o) => fs::write(&p, o),
            None => fs::remove_file(&p),
        };
    }
    // Relu : c'est peut-être un changement de la personne qui a tout arrêté.
    if let Ok(la) = lire_local(dir) {
        let _ = indexer(dir, racine, &[&la.album]);
    }
}

fn verifier_album(ici: &Local, d: &Desaccord) -> Res<()> {
    if ici.album.album_id == d.album_id {
        Ok(())
    } else {
        Err(Erreur::DossierOccupe)
    }
}

/// Les en-têtes signés d'un dépôt : ces deux-là, et la taille est la nôtre.
fn entetes_de_depot(
    recus: &BTreeMap<String, String>,
    octets: u64,
) -> Res<BTreeMap<String, String>> {
    let mut e = BTreeMap::new();
    for (k, v) in recus {
        let k = k.to_ascii_lowercase();
        let bon = match k.as_str() {
            "content-length" => *v == octets.to_string(),
            "content-type" => v == "application/octet-stream",
            _ => false,
        };
        if !bon {
            return Err(Erreur::ReponseDangereuse("en-tête de dépôt".into()));
        }
        e.insert(k, v.clone());
    }
    e.insert("content-length".into(), octets.to_string());
    Ok(e)
}

// --- Les fichiers reçus ---

fn extension(src: &str) -> Option<String> {
    let e = Path::new(src).extension()?.to_str()?.to_ascii_lowercase();
    let bonne = ["jpg", "jpeg", "png", "heic", "heif", "tif", "tiff"].contains(&e.as_str())
        || crate::heic::RAW.contains(&e.as_str());
    bonne.then_some(e)
}

/// Un nom du serveur n'est accepté que s'il reste sous le dossier et finit
/// comme une photo.
fn verifier_nom(src: &str) -> Res<()> {
    let reste_dedans = Path::new(src)
        .components()
        .all(|c| matches!(c, Component::Normal(_)))
        && !src
            .split(['/', '\\'])
            .any(|p| p.is_empty() || p == "." || p == "..");
    if reste_dedans && src.len() <= 1024 && extension(src).is_some() {
        Ok(())
    } else {
        Err(Erreur::ReponseDangereuse("nom de photo".into()))
    }
}

/// Ce nom s'écrit-il tel quel sur les trois systèmes ?
fn nom_portable(src: &str) -> bool {
    src.split('/').all(|p| {
        let base = p
            .split('.')
            .next()
            .unwrap_or("")
            .trim_end()
            .to_ascii_uppercase();
        let reserve = matches!(base.as_str(), "CON" | "PRN" | "AUX" | "NUL")
            || (base.chars().count() == 4
                && (base.starts_with("COM") || base.starts_with("LPT"))
                && base.ends_with(|c: char| c.is_ascii_digit()));
        !reserve
            && p.len() <= 240
            && !p.starts_with('.')
            && !p.ends_with([' ', '.'])
            && !p
                .chars()
                .any(|c| c.is_control() || "\\:<>\"|?*".contains(c))
    })
}

/// Ce qui fait que deux noms désignent un seul fichier, sur un système au
/// moins. Par la majuscule d'abord : `Maß` et `MASS` n'en font qu'un sur Mac.
fn cle(nom: &str) -> String {
    let grand = nom.nfd().collect::<String>().to_uppercase();
    grand.to_lowercase().nfc().collect()
}

enum Sort {
    /// Le bon fichier est là, sous ce nom.
    Deja(String),
    APoser(String),
}

/// Où va cette photo. Un nom pris par une autre photo, ou qui ne s'écrit pas
/// partout, en reçoit un tiré de l'empreinte : le même sur chaque appareil.
fn placer(racine: &Path, src: &str, sha: &str, pris: &BTreeSet<String>) -> Res<Sort> {
    let ext = extension(src).unwrap_or_default();
    let secours = || {
        let p = Path::new(src);
        let tige = p.file_stem().and_then(|s| s.to_str()).unwrap_or("photo");
        let nom = format!("{tige}-{}.{ext}", &sha[..8]);
        match p.parent().and_then(Path::to_str).filter(|d| !d.is_empty()) {
            Some(d) => format!("{d}/{nom}"),
            None => nom,
        }
    };
    let sobre = format!("photo-{}.{ext}", &sha[..16]);
    let essais = if nom_portable(src) || (!cfg!(windows) && !src.contains('\\')) {
        vec![src.to_string(), secours(), sobre]
    } else {
        vec![sobre]
    };
    for nom in essais {
        if pris.contains(&cle(&nom)) {
            continue;
        }
        let Some(chemin) = sans_lien(racine, &nom)? else {
            continue;
        };
        match chemin.symlink_metadata() {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Sort::APoser(nom)),
            Err(_) => continue,
            Ok(_) => {
                // Présent : le lire passe par le confinement, qui suit un lien
                // et le refuse s'il sort.
                let meme = Racine::new(racine)
                    .chemin(&nom)
                    .ok()
                    .filter(|p| p.is_file())
                    .and_then(|p| sha256_du_fichier(&p).ok())
                    .is_some_and(|s| s == sha);
                if meme {
                    return Ok(Sort::Deja(nom));
                }
            }
        }
    }
    Err(Erreur::Local("aucun nom libre pour une photo reçue".into()))
}

/// Le chemin de `nom`, si aucun dossier du trajet n'est un lien : le
/// confinement ne suit les liens que d'un fichier qui existe, et celui-ci
/// n'existe pas encore. `None` : un lien ou un fichier barre le trajet.
fn sans_lien(racine: &Path, nom: &str) -> Res<Option<PathBuf>> {
    let chemin = crate::confinement::dans(racine, nom)
        .map_err(|_| Erreur::ReponseDangereuse("nom de photo".into()))?;
    let mut p = racine.to_path_buf();
    let morceaux: Vec<&str> = nom.split('/').collect();
    for m in &morceaux[..morceaux.len() - 1] {
        p.push(m);
        match p.symlink_metadata() {
            Ok(d) if d.is_dir() => {}
            Ok(_) => return Ok(None),
            Err(_) => break,
        }
    }
    Ok(Some(chemin))
}

/// Le fichier d'une réception en cours, dans le dossier des photos pour que la
/// pose soit un simple changement de nom.
fn partiel(racine: &Path, sha: &str) -> PathBuf {
    racine.join(format!(
        ".booklibre-{}-{}.partiel",
        &sha[..16],
        std::process::id()
    ))
}

/// Ôte ce qu'une réception tuée en route a laissé : personne ne le voit, et il
/// peut peser 100 Mo. Celui d'un processus vivant reste, sauf trop vieux, et
/// celui qui vient d'être écrit aussi.
fn balayer_partiels(racine: &Path) {
    for e in fs::read_dir(racine).into_iter().flatten().flatten() {
        let nom = e.file_name();
        let Some((sha, pid)) = nom
            .to_str()
            .and_then(|n| n.strip_prefix(".booklibre-")?.strip_suffix(".partiel"))
            .and_then(|n| n.split_once('-'))
        else {
            continue;
        };
        let Ok(pid) = pid.parse::<u32>() else {
            continue;
        };
        let Ok(m) = e.metadata() else { continue };
        if sha.len() != 16 || !sha.bytes().all(|b| b.is_ascii_hexdigit()) || !m.is_file() {
            continue;
        }
        let Some(age) = m.modified().ok().and_then(|t| t.elapsed().ok()) else {
            continue;
        };
        if age > PARTIEL_VIEUX || (age > PARTIEL_NEUF && !crate::ouvert::pid_vivant(pid)) {
            let _ = fs::remove_file(e.path());
        }
    }
}

/// Le décodeur du système lirait-il là une image démesurée ? Seul l'en-tête se
/// lit. Une taille illisible n'est pas un refus : un RAW que ce système ne
/// connaît pas voyage quand même.
fn demesuree(p: &Path) -> bool {
    crate::heic::systeme_requis(p)
        && crate::heic::dimensions(p).is_ok_and(|(l, h)| u64::from(l) * u64::from(h) > PIXELS_MAX)
}

/// Donne à une photo vérifiée son nom, sans jamais remplacer un fichier.
fn installer(racine: &Path, tmp: &Path, nom: &str, sha: &str) -> Res<u64> {
    let fin = || -> Res<u64> {
        if sha256_du_fichier(tmp).map_err(local)? != sha {
            return Err(Erreur::ReponseDangereuse("photo altérée".into()));
        }
        let vers = sans_lien(racine, nom)?
            .ok_or_else(|| Erreur::Local("le dossier des photos a changé".into()))?;
        if let Some(d) = vers.parent() {
            fs::create_dir_all(d).map_err(local)?;
        }
        // Un lien dur refuse un nom pris, là où `rename` l'écraserait.
        if let Err(e) = fs::hard_link(tmp, &vers) {
            if e.kind() == std::io::ErrorKind::AlreadyExists {
                return Err(local(e));
            }
            // Un disque sans liens durs (exFAT) : une copie, qui refuse aussi.
            let mut neuf = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&vers)
                .map_err(local)?;
            let copie = fs::File::open(tmp)
                .and_then(|mut f| std::io::copy(&mut f, &mut neuf))
                .and_then(|_| neuf.sync_all());
            if let Err(e) = copie {
                drop(neuf);
                // Le nôtre, à moitié écrit : `create_new` vient de le créer.
                let _ = fs::remove_file(&vers);
                return Err(local(e));
            }
        }
        // Sous son nom : c'est l'extension qui choisit le décodeur. Rien ne l'a
        // encore lue, et le lien est le nôtre.
        if demesuree(&vers) {
            fs::remove_file(&vers).map_err(local)?;
            return Err(Erreur::ReponseDangereuse("photo démesurée".into()));
        }
        Ok(fs::metadata(&vers).map_err(local)?.len())
    };
    let r = fin();
    let _ = fs::remove_file(tmp);
    r
}

// --- Ce qu'un album reçu demande encore ---

/// Les vignettes de ce que l'album montre. Rend le nombre de ratées.
fn vignettes(dir: &Path, racine: &Path, album: &Album, suivi: &Suivi) -> Res<usize> {
    let cache = crate::thumb::ThumbCache::new(dir).map_err(local)?;
    let r = Racine::new(racine);
    let mut ratees = 0;
    for src in enveloppe::montrees(album) {
        suivi.verifier()?;
        let faite = r.chemin(&src).ok().is_some_and(|p| {
            let o = crate::meta::read(&p).orientation;
            cache.get(&p, o).is_ok()
        });
        ratees += usize::from(!faite);
    }
    Ok(ratees)
}

/// `thumbs.json`, pour ce que ces albums montrent et ce qui est mis de côté :
/// l'app n'ouvre pas un album sans lui.
fn indexer(dir: &Path, racine: &Path, albums: &[&Album]) -> Res<()> {
    let cache = crate::thumb::ThumbCache::new(dir).map_err(local)?;
    let mut autres: Vec<crate::model::Discard> = fs::read_to_string(dir.join("curation.json"))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    // La couverture peut montrer une photo qui n'est sur aucune page, et
    // l'index ne regarde que les pages.
    for a in albums {
        autres.extend(
            enveloppe::montrees(a)
                .into_iter()
                .map(|src| crate::model::Discard {
                    src,
                    reason: String::new(),
                    kept: None,
                    focal: crate::model::default_focal(),
                }),
        );
    }
    crate::build::write_thumb_index(albums[0], &autres, racine, &cache, dir).map_err(local)?;
    Ok(())
}

/// Repose les polices que l'album nomme, depuis celles de l'app puis celles du
/// système. Rend celles qui manquent encore.
fn polices(dir: &Path, album: &Album) -> Vec<String> {
    let presente = |p: &crate::model::Police| {
        crate::font::lire_a_cote(dir, &p.fichier)
            .and_then(|d| crate::font::Face::parse(&d, 0).ok())
            .is_some_and(|f| f.postscript == p.postscript)
    };
    let mut voulues = enveloppe::polices(album);
    voulues.retain(|(p, _)| !presente(p));
    voulues.dedup_by(|a, b| a.0 == b.0);
    if voulues.is_empty() {
        return Vec::new();
    }
    let installees = crate::font::installed();
    let mut absentes = BTreeSet::new();
    for (p, livre) in voulues {
        let essayer = |data: &[u8], index: u32| {
            let bonne =
                crate::font::Face::parse(data, index).is_ok_and(|f| f.postscript == p.postscript);
            if !bonne {
                return false;
            }
            let r = if livre
                && crate::build::decrire_police_depuis(data, index)
                    .is_ok_and(|q| q.fichier == p.fichier)
            {
                crate::build::poser_police_depuis(dir, data, index)
            } else if !livre {
                crate::build::poser_police_objet_depuis(dir, data, index)
            } else {
                return false;
            };
            r.is_ok() && presente(&p)
        };
        let trouvee = crate::theme::FACES_EMBARQUEES
            .iter()
            .any(|(_, d)| essayer(d, 0))
            || installees
                .iter()
                .filter(|i| i.face.postscript == p.postscript)
                .any(|i| fs::read(&i.chemin).is_ok_and(|d| essayer(&d, i.face.index)));
        if !trouvee {
            absentes.insert(p.nom);
        }
    }
    absentes.into_iter().collect()
}
