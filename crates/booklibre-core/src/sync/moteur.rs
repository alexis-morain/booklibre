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
}

impl Suivi<'_> {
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

fn album_id_du_disque(dir: &Path) -> Res<String> {
    crate::portable::lire_fichier(&dir.join("album.json"))
        .map(|a| a.album_id)
        .map_err(local)
}

struct Local {
    album: Album,
    enveloppe: Enveloppe,
}

/// L'album de la machine, tel qu'il partirait.
fn lire_local(dir: &Path) -> Res<Local> {
    if album_id_du_disque(dir)?.is_empty() {
        // D'avant le schéma 7 : l'identité se pose une fois, et s'écrit.
        if crate::ouvert::ouvert_ailleurs(dir).is_some() {
            return Err(Erreur::OuvertAilleurs);
        }
        let a = crate::portable::lire(dir).map_err(local)?;
        crate::build::write_album_json(dir, &a).map_err(local)?;
    }
    let mut album = crate::portable::lire(dir).map_err(local)?;
    crate::portable::completer(dir, &mut album);
    let enveloppe = enveloppe::preparer(&album)?;
    Ok(Local { album, enveloppe })
}

impl Client<'_> {
    /// Met un album de la machine d'accord avec le serveur, dans le sens où il
    /// a changé. Changé des deux côtés, il rend [`Issue::Conflit`].
    pub fn synchroniser(&self, dir: &Path, suivi: &Suivi) -> Res<Issue> {
        self.sous(suivi.arret).accorder(dir, suivi)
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
            return self.envoyer(dir, &ici, Condition::Absent, suivi);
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
            let copie = match trace {
                Some(t) if t.qui.saved_at.is_some() && t.qui.saved_at == e.enregistree => false,
                Some(_) => return self.comparer(dir, &ici, Some(en_place(tete))),
                // Trop vieille pour y être encore : une copie, au cas où.
                None => true,
            };
            return self
                .remplacer(dir, &ici, None, copie, suivi)
                .map(Issue::Recu);
        }
        self.comparer(dir, &ici, Some(en_place(tete)))
    }

    /// Renvoie un album que le serveur n'a plus, sur demande de la personne.
    pub fn renvoyer(&self, dir: &Path, suivi: &Suivi) -> Res<Issue> {
        self.sous(suivi.arret)
            .envoyer(dir, &lire_local(dir)?, Condition::Absent, suivi)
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
                Some((_, o)) if o > PHOTO_MAX => {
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
        self.sous(suivi.arret).imposer(dir, d, suivi)
    }

    fn imposer(&self, dir: &Path, d: &Desaccord, suivi: &Suivi) -> Res<Choix> {
        let ici = lire_local(dir)?;
        verifier_album(&ici, d)?;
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
        self.sous(suivi.arret).ceder(dir, d, suivi)
    }

    fn ceder(&self, dir: &Path, d: &Desaccord, suivi: &Suivi) -> Res<Choix> {
        let ici = lire_local(dir)?;
        verifier_album(&ici, d)?;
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
                | Erreur::PhotosIntrouvables(_),
            ) => false,
            Err(e) => return Err(e),
        };
        let recu = self.remplacer(dir, &ici, Some(d.serveur.version), true, suivi)?;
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
        if dir.join("album.json").symlink_metadata().is_ok() {
            return Err(Erreur::DossierOccupe);
        }
        fs::create_dir_all(dir).map_err(local)?;
        fs::create_dir_all(photos).map_err(local)?;
        self.sous(suivi.arret)
            .poser(id, None, dir, photos, None, &|| Ok(None), suivi)
    }

    /// Remplace l'album d'ici. `version` : celle que la personne a choisie,
    /// sinon la courante. `copie` : garder d'abord l'`album.json` d'ici.
    fn remplacer(
        &self,
        dir: &Path,
        ici: &Local,
        version: Option<u64>,
        copie: bool,
        suivi: &Suivi,
    ) -> Res<Recu> {
        if ici.album.root.is_empty() || !Path::new(&ici.album.root).is_dir() {
            return Err(Erreur::PhotosIntrouvables(
                ici.enveloppe.photos.keys().cloned().collect(),
            ));
        }
        let encore = || {
            if crate::ouvert::ouvert_ailleurs(dir).is_some() {
                return Err(Erreur::OuvertAilleurs);
            }
            // La réception a pu durer : ce qui a été tapé entre-temps ne se
            // perd pas.
            let la = lire_local(dir)?;
            if la.enveloppe.empreinte != ici.enveloppe.empreinte {
                return Err(Erreur::ChangePendant);
            }
            if copie {
                let nom = format!("album.ecarte-{}.json", &ici.enveloppe.empreinte[..12]);
                fs::copy(dir.join("album.json"), dir.join(nom)).map_err(local)?;
            }
            Ok(la.album.apercu)
        };
        encore_ouvrable(dir)?;
        self.poser(
            &ici.album.album_id,
            version,
            dir,
            Path::new(&ici.album.root),
            Some(ici),
            &encore,
            suivi,
        )
    }

    /// Photos, polices et vignettes, puis `album.json`, puis l'état : une
    /// coupure laisse l'album d'avant entier ou le nouveau complet, et les
    /// photos reçues ne se redemandent pas. `encore` dit si l'album peut
    /// toujours s'écrire, et rend le lien d'aperçu d'ici, qui ne voyage pas.
    #[allow(clippy::too_many_arguments)]
    fn poser(
        &self,
        id: &str,
        version: Option<u64>,
        dir: &Path,
        racine: &Path,
        ici: Option<&Local>,
        encore: &dyn Fn() -> Res<Option<crate::model::Apercu>>,
        suivi: &Suivi,
    ) -> Res<Recu> {
        let v = self.album(id, version)?;
        let mut album = enveloppe::ouvrir(&v.envelope, id)?;
        // Tous les noms avant le premier octet : une réponse dangereuse ne
        // laisse rien derrière elle.
        for src in album.photos.keys() {
            verifier_nom(src)?;
        }
        let empreinte = enveloppe::preparer(&album)?.empreinte;
        // Une photo que l'album ne cite pas n'a rien à faire dans le dossier.
        let citees = enveloppe::citees(&album);
        album.photos.retain(|src, _| citees.contains(src));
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
        recu.polices_absentes = polices(dir, &album);
        // L'index garde les photos des deux albums tant que le nouveau n'est
        // pas en place, et se resserre ensuite.
        let mut les_deux = album.clone();
        if let Some(i) = ici {
            les_deux.spreads.extend(i.album.spreads.iter().cloned());
        }
        recu.sans_vignette = vignettes(dir, racine, &album, &les_deux)?;
        suivi.verifier()?;
        album.apercu = encore()?;
        crate::build::write_album_json(dir, &album).map_err(local)?;
        if ici.is_some() {
            // Un index trop large ne gêne rien : l'album, lui, est en place.
            let _ = vignettes(dir, racine, &album, &album);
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
            pris.insert(cle(&nom));
            if &nom != src {
                recu.renommees.push((src.clone(), nom.clone()));
                noms.insert(src.clone(), nom);
            }
        }
        let sur = a_prendre.len();
        let mut faites = 0;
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
                    let r = self
                        .transport
                        .telecharger(&adresses[sha], &tmp, PHOTO_MAX, &avance);
                    let bonne =
                        matches!(r, Ok(200)) && sha256_du_fichier(&tmp).ok().as_ref() == Some(sha);
                    if bonne {
                        let o = installer(racine, &tmp, nom, sha)?;
                        recu.posees.push((nom.clone(), o));
                        faites += 1;
                        continue;
                    }
                    let _ = fs::remove_file(&tmp);
                    match r {
                        Err(Panne::Reseau(m)) => derniere = Erreur::HorsLigne(m),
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

fn verifier_album(ici: &Local, d: &Desaccord) -> Res<()> {
    if ici.album.album_id == d.album_id {
        Ok(())
    } else {
        Err(Erreur::DossierOccupe)
    }
}

fn encore_ouvrable(dir: &Path) -> Res<()> {
    match crate::ouvert::ouvert_ailleurs(dir) {
        Some(_) => Err(Erreur::OuvertAilleurs),
        None => Ok(()),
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

/// Ce qui fait que deux noms désignent un seul fichier, sur un système au moins.
fn cle(nom: &str) -> String {
    nom.nfc().collect::<String>().to_lowercase()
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
        Ok(fs::metadata(&vers).map_err(local)?.len())
    };
    let r = fin();
    let _ = fs::remove_file(tmp);
    r
}

// --- Ce qu'un album reçu demande encore ---

/// `thumbs.json` et ses vignettes : l'app n'ouvre pas un album sans lui.
/// `index` : l'album dont l'index garde les photos.
fn vignettes(dir: &Path, racine: &Path, album: &Album, index: &Album) -> Res<usize> {
    let cache = crate::thumb::ThumbCache::new(dir).map_err(local)?;
    let r = Racine::new(racine);
    let mut ratees = 0;
    for src in enveloppe::montrees(album) {
        let faite = r.chemin(&src).ok().is_some_and(|p| {
            let o = crate::meta::read(&p).orientation;
            cache.get(&p, o).is_ok()
        });
        ratees += usize::from(!faite);
    }
    let ecartees: Vec<crate::model::Discard> = fs::read_to_string(dir.join("curation.json"))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    crate::build::write_thumb_index(index, &ecartees, racine, &cache, dir).map_err(local)?;
    Ok(ratees)
}

/// Repose les polices que l'album nomme, depuis celles de l'app puis celles du
/// système. Rend celles qui manquent encore.
fn polices(dir: &Path, album: &Album) -> Vec<String> {
    let presente = |p: &crate::model::Police| {
        crate::font::lire_a_cote(dir, &p.fichier)
            .and_then(|d| crate::font::Face::parse(&d, 0).ok())
            .is_some_and(|f| f.postscript == p.postscript)
    };
    let livre = album.police.iter().map(|p| (p, true));
    let mut voulues: Vec<(crate::model::Police, bool)> = livre
        .chain(album.police_titres.iter().map(|p| (p, false)))
        .map(|(p, l)| (p.clone(), l))
        .collect();
    // Les objets et la quatrième : par le JSON, pour n'en oublier aucune.
    if let Ok(mut v) = serde_json::to_value(album) {
        if let Some(o) = v.as_object_mut() {
            o.remove("police");
            o.remove("police_titres");
        }
        chercher_polices(&v, &mut voulues);
    }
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

fn chercher_polices(v: &serde_json::Value, dans: &mut Vec<(crate::model::Police, bool)>) {
    if let Ok(p) = serde_json::from_value::<crate::model::Police>(v.clone()) {
        dans.push((p, false));
        return;
    }
    match v {
        serde_json::Value::Array(l) => l.iter().for_each(|v| chercher_polices(v, dans)),
        serde_json::Value::Object(o) => o.values().for_each(|v| chercher_polices(v, dans)),
        _ => {}
    }
}
