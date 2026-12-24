//! Commander depuis Envoi, côté app : ce que l'app garde des commandes
//! qu'elle a ouvertes au relais, et les gestes qui les font avancer.
//!
//! **Le secret vit ici, et nulle part ailleurs.** Chaque commande garde son
//! secret de lecture, l'URL de dépôt de son PDF tant qu'il n'est pas parti et
//! l'adresse de sa page de paiement tant qu'elle vit, dans `commande.json`, au
//! dossier de données de l'app, en `0600` sur Unix. C'est ce qui reprend une
//! commande après la fermeture de l'app. La fenêtre ne relit jamais ce
//! fichier : elle reçoit des [`CommandeVue`], où rien de cela n'a de champ.
//! Rien de ce module n'écrit au journal une valeur ni le nom du fichier : le
//! rapport de Signaler cite le journal.
//!
//! **Une seule écriture à la fois.** Toute lecture-modification-écriture du
//! fichier passe par [`modifier`], sous le verrou que tient `AppState` ; une
//! relecture au relais ne réécrit jamais un cliché pris avant ses appels
//! réseau, elle relit le fichier sous le verrou et ne pose que les champs de
//! la commande relue ([`relire`]).

use booklibre_core::chrono::{DateTime, Utc};
use booklibre_core::cover::DosFourni;
use booklibre_core::export::LIVRAISON_INTERIEUR;
use booklibre_core::livres::{adresse_de_paiement, Finition};
use booklibre_core::relais::{
    televerser, Abandon, Etat, Fichier, Mode, Page, Payee, Relais, Secret, Televersement,
};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

/// Le nom du fichier, au dossier de données de l'app.
pub const FICHIER: &str = "commande.json";
/// Où l'app prépare le livre qu'on commande, au dossier de données.
pub const PREPARATIONS: &str = "commandes";

/// Une adresse qui porte un jeton : son `Debug` la tait.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Adresse(String);

impl std::fmt::Debug for Adresse {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("***")
    }
}

/// De quoi poser le PDF, encore après une fermeture de l'app.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Depot {
    /// Le nom du dossier préparé, sous [`PREPARATIONS`].
    pub dossier: String,
    pub fichier: Fichier,
    pub televersement: Televersement,
    pub expire: String,
}

/// Ce que l'app garde d'une commande.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CommandeGardee {
    pub id: String,
    pub secret: Secret,
    pub mode: Mode,
    /// Le jour de la création, `AAAA-MM-JJ`.
    pub date: String,
    pub format: String,
    pub finition: Finition,
    pub pays: String,
    /// Les pages intérieures, celles que l'acheteur feuillette.
    pub pages: u32,
    pub dos: DosFourni,
    /// Le dernier état que le relais a rendu.
    pub etat: String,
    /// Le PDF est arrivé entier au dépôt.
    #[serde(default)]
    pub depose: bool,
    #[serde(default)]
    pub depot: Option<Depot>,
    /// La page de paiement, que le relais ne rend qu'une fois.
    #[serde(default)]
    pub page: Option<Adresse>,
    /// La fin de cette page.
    #[serde(default)]
    pub expire: Option<String>,
    #[serde(default)]
    pub commandes: Vec<Payee>,
}

/// Le contenu de `commande.json`. Les commandes de l'ancien parcours y
/// étaient rangées sous un autre nom : elles ne se lisent plus.
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Stock {
    #[serde(default)]
    pub livres: Vec<CommandeGardee>,
}

/// Le geste qui fait avancer une commande pas encore payée.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Suite {
    /// Envoyer le PDF, puis ouvrir la page.
    Deposer,
    /// Le PDF ou son URL de dépôt n'est plus là : il faut recommencer.
    Perdue,
    /// Demander une page de paiement au relais.
    Page,
    /// Rouvrir la page gardée.
    Rouvrir,
}

/// Une commande, telle que la fenêtre la voit : ni secret, ni URL.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CommandeVue {
    pub id: String,
    pub mode: Mode,
    pub date: String,
    pub format: String,
    pub finition: Finition,
    pub pays: String,
    pub pages: u32,
    pub etat: String,
    /// La fin de la page de paiement, tant qu'elle peut encore être payée.
    pub payable: Option<String>,
    pub commandes: Vec<Payee>,
    pub suite: Option<Suite>,
}

/// Les états d'une commande payée, que plus aucune page ne concerne.
fn payee(etat: &str) -> bool {
    matches!(etat, "commandee" | "terminee" | "arretee")
}

/// Les états que plus rien ne fait bouger. `expiree` et `abandonnee` n'en
/// sont pas : un paiement de la dernière minute peut encore y arriver.
fn terminal(etat: &str) -> bool {
    matches!(etat, "terminee" | "arretee" | "purgee")
}

/// `quand` est-il encore devant ? Une date illisible est passée.
fn devant(quand: Option<&str>, maintenant: DateTime<Utc>) -> bool {
    quand
        .and_then(|q| DateTime::parse_from_rfc3339(q).ok())
        .is_some_and(|q| q > maintenant)
}

impl Depot {
    fn dossier(&self, dir: &Path) -> PathBuf {
        dir.join(PREPARATIONS).join(&self.dossier)
    }

    /// L'URL court encore et le PDF est toujours là, à sa taille. Son contenu,
    /// le dépôt le juge : il refuse un autre MD5.
    fn possible(&self, dir: &Path, maintenant: DateTime<Utc>) -> bool {
        devant(Some(&self.expire), maintenant)
            && std::fs::metadata(self.dossier(dir).join(LIVRAISON_INTERIEUR))
                .is_ok_and(|m| m.len() == self.fichier.octets)
    }
}

impl CommandeGardee {
    fn page_vive(&self, maintenant: DateTime<Utc>) -> bool {
        !payee(&self.etat) && devant(self.expire.as_deref(), maintenant)
    }

    /// Ce qu'on peut faire d'elle, ou rien.
    pub fn suite(&self, dir: &Path, maintenant: DateTime<Utc>) -> Option<Suite> {
        match self.etat.as_str() {
            "attente_fichier" if !self.depose => Some(
                match self
                    .depot
                    .as_ref()
                    .is_some_and(|d| d.possible(dir, maintenant))
                {
                    true => Suite::Deposer,
                    false => Suite::Perdue,
                },
            ),
            "attente_fichier" | "fichier_fige" | "creation_page" => Some(Suite::Page),
            "page_ouverte" if self.page_vive(maintenant) => Some(match self.page {
                Some(_) => Suite::Rouvrir,
                None => Suite::Page,
            }),
            _ => None,
        }
    }

    /// Pose ce que le relais vient de rendre. Une commande payée ne redevient
    /// jamais impayée : une relecture en retard ne la défait pas. L'adresse de
    /// paiement et le dépôt s'effacent dès qu'ils ne servent plus.
    fn poser(&mut self, e: &Etat, maintenant: DateTime<Utc>) {
        if terminal(&self.etat) && !payee(&e.etat) || payee(&self.etat) && !payee(&e.etat) {
            return;
        }
        self.etat = e.etat.clone();
        self.commandes = e.commandes.clone();
        if e.expire.is_some() {
            self.expire = e.expire.clone();
        }
        self.nettoyer(maintenant);
    }

    fn nettoyer(&mut self, maintenant: DateTime<Utc>) {
        if self.etat != "page_ouverte" || !self.page_vive(maintenant) {
            self.page = None;
        }
        if self.etat != "attente_fichier" {
            self.depot = None;
        }
    }

    /// Plus rien à payer ni à suivre : elle peut quitter la liste.
    fn retirable(&self, maintenant: DateTime<Utc>) -> bool {
        terminal(&self.etat)
            || matches!(self.etat.as_str(), "expiree" | "abandonnee" | "bloquee")
                && !self.page_vive(maintenant)
    }
}

impl Stock {
    /// Lit `commande.json` dans `dir`. Absent, le stock est vide.
    pub fn lire(dir: &Path) -> Result<Stock, String> {
        match std::fs::read_to_string(dir.join(FICHIER)) {
            Ok(t) => serde_json::from_str(&t).map_err(|e| format!("commandes illisibles : {e}")),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Stock::default()),
            Err(e) => Err(format!("commandes illisibles : {e}")),
        }
    }

    /// Écrit `commande.json` dans `dir` : un fichier temporaire créé en
    /// `0600`, puis renommé. Le fichier n'existe jamais lisible par
    /// d'autres, même un instant.
    pub fn ecrire(&self, dir: &Path) -> Result<(), String> {
        let texte = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        ecrire_prive(dir, FICHIER, &texte).map_err(|e| format!("écriture des commandes : {e}"))
    }

    fn trouver(&self, id: &str, mode: Option<Mode>) -> Option<&CommandeGardee> {
        self.livres
            .iter()
            .find(|c| c.id == id && Some(c.mode) == mode)
    }

    fn changer(&mut self, id: &str, f: impl FnOnce(&mut CommandeGardee)) {
        if let Some(c) = self.livres.iter_mut().find(|c| c.id == id) {
            f(c);
        }
    }

    /// Ce que la fenêtre a le droit de voir, la plus récente d'abord, et
    /// seulement les commandes du relais compilé : debug et release
    /// partagent ce fichier, et un bundle réel n'a rien à dire d'une
    /// commande du sandbox. Sans relais, rien.
    pub fn vue(
        &self,
        mode: Option<Mode>,
        dir: &Path,
        maintenant: DateTime<Utc>,
    ) -> Vec<CommandeVue> {
        self.livres
            .iter()
            .rev()
            .filter(|c| Some(c.mode) == mode)
            .map(|c| CommandeVue {
                id: c.id.clone(),
                mode: c.mode,
                date: c.date.clone(),
                format: c.format.clone(),
                finition: c.finition,
                pays: c.pays.clone(),
                pages: c.pages,
                etat: c.etat.clone(),
                payable: c.expire.clone().filter(|_| c.page_vive(maintenant)),
                commandes: c.commandes.clone(),
                suite: c.suite(dir, maintenant),
            })
            .collect()
    }

    /// Retire de la liste une commande dont plus rien n'est à attendre.
    pub fn retirer(&mut self, id: &str, maintenant: DateTime<Utc>) {
        self.livres
            .retain(|c| c.id != id || !c.retirable(maintenant));
    }
}

/// Écrit `fichier` dans `dir` : un fichier temporaire créé en `0600`, puis
/// renommé. Le fichier n'existe jamais lisible par d'autres, même un instant.
/// Partagé par `commande.json` et `apercus.json` : deux fichiers qui gardent
/// un secret, une seule manière de l'écrire.
pub fn ecrire_prive(dir: &Path, fichier: &str, texte: &str) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    // Un nom par écriture : deux écritures ne partagent jamais leur
    // fichier temporaire.
    static RANG: AtomicU64 = AtomicU64::new(0);
    let tmp = dir.join(format!(
        "{fichier}.{}.{}.tmp",
        std::process::id(),
        RANG.fetch_add(1, Ordering::Relaxed)
    ));
    let mut o = std::fs::OpenOptions::new();
    o.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        o.mode(0o600);
    }
    let ecrit = (|| {
        use std::io::Write;
        let mut f = o.open(&tmp)?;
        f.write_all(texte.as_bytes())?;
        drop(f);
        std::fs::rename(&tmp, dir.join(fichier))
    })();
    // Un échec ne laisse pas traîner son fichier temporaire.
    ecrit.map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        e.to_string()
    })
}

/// Lit, change et réécrit `commande.json` sous `verrou`. Toute écriture efface
/// au passage les adresses de paiement périmées.
pub fn modifier<T>(
    verrou: &Mutex<()>,
    dir: &Path,
    f: impl FnOnce(&mut Stock) -> Result<T, String>,
) -> Result<T, String> {
    let _tenu = verrou.lock().unwrap_or_else(|e| e.into_inner());
    let mut s = Stock::lire(dir)?;
    let r = f(&mut s)?;
    let maintenant = Utc::now();
    s.livres.iter_mut().for_each(|c| c.nettoyer(maintenant));
    s.ecrire(dir)?;
    Ok(r)
}

/// Le relais compilé, son mode, et le fichier où ses commandes se gardent.
pub struct Comptoir<'a> {
    pub verrou: &'a Mutex<()>,
    pub dir: &'a Path,
    pub relais: Relais<'a>,
    pub mode: Option<Mode>,
    /// Les commandes dont le PDF part ou dont la page s'ouvre.
    pub envois: &'a EnCours,
    /// Les commandes dont l'abandon attend le relais.
    pub abandons: &'a EnCours,
}

impl Comptoir<'_> {
    fn garde(&self, id: &str) -> Result<CommandeGardee, String> {
        let _tenu = self.verrou.lock().unwrap_or_else(|e| e.into_inner());
        Stock::lire(self.dir)?
            .trouver(id, self.mode)
            .cloned()
            .ok_or_else(|| "inconnue".to_string())
    }

    fn changer(&self, id: &str, f: impl FnOnce(&mut CommandeGardee)) -> Result<(), String> {
        modifier(self.verrou, self.dir, |s| {
            s.changer(id, f);
            Ok(())
        })
    }

    /// Pose le PDF de la commande `id`. Un échec la laisse telle quelle : on
    /// réessaie tant que son URL de dépôt vit. Un second appel pendant le
    /// premier rend `envoi_en_cours` sans rien toucher.
    pub fn deposer(&self, id: &str, progression: &dyn Fn(u64, u64)) -> Result<(), String> {
        let _jeton = self.envois.prendre(id).ok_or("envoi_en_cours")?;
        let c = self.garde(id)?;
        if c.depose {
            return Ok(());
        }
        let d = c
            .depot
            .filter(|d| d.possible(self.dir, Utc::now()))
            .ok_or("depot_perdu")?;
        televerser(
            self.relais.transport,
            &d.televersement,
            &d.dossier(self.dir),
            &d.fichier,
            &|envoyes| progression(envoyes, d.fichier.octets),
        )
        .map_err(|e| {
            journal(Evenement::EnvoiEchoue);
            e.mot().to_string()
        })?;
        journal(Evenement::FichierEnvoye);
        self.changer(id, |c| c.depose = true)
    }

    /// Ouvre la page de paiement de `id` dans le navigateur du système. La
    /// page gardée se rouvre telle quelle ; sinon le relais en ouvre une. S'il
    /// en a déjà ouvert une dont l'adresse est perdue, `page_deja_ouverte` :
    /// en demander une autre laisse les deux payables, et c'est `remplacer`,
    /// que seule la personne prévenue donne.
    pub fn payer(
        &self,
        id: &str,
        remplacer: bool,
        ouvrir: impl FnOnce(&str) -> Result<(), String>,
    ) -> Result<(), String> {
        let _jeton = self.envois.prendre(id).ok_or("envoi_en_cours")?;
        let c = self.garde(id)?;
        let adresse = match c.page.as_ref().filter(|_| c.page_vive(Utc::now())) {
            Some(a) if !remplacer => a.0.clone(),
            _ => self.nouvelle_page(&c, remplacer)?,
        };
        ouvrir(&adresse).map_err(|_| "navigateur")?;
        journal(Evenement::PaiementOuvert);
        Ok(())
    }

    fn nouvelle_page(&self, c: &CommandeGardee, remplacer: bool) -> Result<String, String> {
        let rendue = self
            .relais
            .page(&c.id, &c.secret, &c.dos, remplacer)
            .map_err(|e| e.mot().to_string())?;
        match rendue {
            Page::Ouverte { url, expire } => {
                let sure = adresse_de_paiement(&url, self.mode == Some(Mode::Sandbox));
                self.changer(&c.id, |c| {
                    c.etat = "page_ouverte".into();
                    c.expire = Some(expire);
                    c.page = sure.clone().map(Adresse);
                })?;
                sure.ok_or_else(|| {
                    journal(Evenement::PaiementRefuse);
                    "adresse_refusee".to_string()
                })
            }
            Page::DejaOuverte { expire } => {
                self.changer(&c.id, |c| {
                    c.etat = "page_ouverte".into();
                    c.expire = expire.or(c.expire.take());
                })?;
                Err("page_deja_ouverte".into())
            }
            Page::Fichier => {
                self.changer(&c.id, |c| c.depose = false)?;
                Err("fichier".into())
            }
        }
    }

    /// Relit au relais la commande `id`, ou toutes celles qui peuvent encore
    /// bouger, et pose ce qu'il rend. Les appels réseau se font hors du
    /// verrou ; l'écriture relit le fichier sous lui et ne touche que les
    /// commandes relues : une commande créée pendant ce temps survit. Rend la
    /// première erreur de lecture, en un mot. Seules les commandes du mode du
    /// relais compilé partent : un secret ne va jamais au relais de l'autre.
    pub fn relire(&self, id: Option<&str>) -> Result<Option<String>, String> {
        let a_lire: Vec<CommandeGardee> = {
            let _tenu = self.verrou.lock().unwrap_or_else(|e| e.into_inner());
            Stock::lire(self.dir)?
                .livres
                .into_iter()
                .filter(|c| Some(c.mode) == self.mode)
                .filter(|c| id.map_or(!terminal(&c.etat), |id| c.id == id))
                .collect()
        };
        if a_lire.is_empty() {
            return Ok(None);
        }
        let lus: Vec<_> = a_lire
            .iter()
            .map(|c| (&c.id, self.relais.etat(&c.id, &c.secret)))
            .collect();
        let mut erreur = None;
        modifier(self.verrou, self.dir, |s| {
            for (id, lu) in lus {
                match lu {
                    Ok(e) => s.changer(id, |c| c.poser(&e, Utc::now())),
                    Err(e) => {
                        erreur.get_or_insert(e.mot().to_string());
                    }
                }
            }
            Ok(())
        })?;
        Ok(erreur)
    }

    /// « Abandonner » : le relais d'abord. Sur son accord, ou s'il ne connaît
    /// pas la commande, l'app l'oublie, sauf quand une page peut encore être
    /// payée : elle reste alors `abandonnee`, parce qu'un livre abandonné puis
    /// payé est commandé. Refusé pendant l'envoi de son fichier et pendant un
    /// autre abandon d'elle. Une panne ne change rien : rien n'est prouvé.
    ///
    /// L'oubli se fait sous le verrou, et seulement si l'état n'a pas bougé
    /// depuis la lecture d'avant l'appel : une relecture qui a posé
    /// `commandee` entre-temps garde la commande.
    pub fn abandonner(&self, id: &str) -> Result<(), String> {
        let _abandon = self.abandons.prendre(id).ok_or("abandon_en_cours")?;
        // Le marqueur d'envoi reste pris jusqu'à l'oubli : aucun envoi ne
        // démarre entre.
        let _envoi = self.envois.prendre(id).ok_or("envoi_en_cours")?;
        let c = self.garde(id)?;
        let expire = match self.relais.abandonner(&c.id, &c.secret) {
            Ok(Abandon::Fait { expire }) => expire,
            Ok(Abandon::Inconnue) => None,
            Ok(Abandon::Avancee(etat)) => {
                self.changer(id, |c| {
                    c.poser(
                        &Etat {
                            etat,
                            mode: c.mode,
                            expire: None,
                            commandes: c.commandes.clone(),
                        },
                        Utc::now(),
                    )
                })?;
                return Err("avancee".into());
            }
            Err(e) => return Err(e.mot().to_string()),
        };
        modifier(self.verrou, self.dir, |s| {
            let maintenant = Utc::now();
            let mut bouge = false;
            s.changer(id, |x| {
                bouge = x.etat != c.etat;
                if !bouge {
                    x.etat = "abandonnee".into();
                    x.expire = expire.or(x.expire.take());
                }
            });
            if bouge {
                return Ok(Err("avancee".to_string()));
            }
            s.retirer(id, maintenant);
            Ok(Ok(()))
        })?
    }
}

/// Les commandes sur lesquelles un geste est en cours : l'envoi de leurs
/// fichiers, ou leur abandon. Un second geste de la même sorte sur la même
/// commande est refusé sans rien toucher.
#[derive(Default)]
pub struct EnCours(Mutex<HashSet<String>>);

/// Le marqueur d'un geste en cours ; il se retire en tombant.
pub struct Jeton<'a> {
    en_cours: &'a EnCours,
    id: String,
}

impl EnCours {
    pub fn prendre(&self, id: &str) -> Option<Jeton<'_>> {
        let mut g = self.0.lock().unwrap_or_else(|e| e.into_inner());
        g.insert(id.to_string()).then(|| Jeton {
            en_cours: self,
            id: id.to_string(),
        })
    }
}

impl Drop for Jeton<'_> {
    fn drop(&mut self) {
        self.en_cours
            .0
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(&self.id);
    }
}

/// Ce que la commande écrit au journal. Des phrases fixes : aucune valeur,
/// aucun nom de fichier, rien qu'un rapport de Signaler ne puisse citer.
#[derive(Debug, Clone, Copy)]
pub enum Evenement {
    CommandeCreee,
    FichierEnvoye,
    EnvoiEchoue,
    PaiementOuvert,
    PaiementRefuse,
}

pub fn journal(e: Evenement) {
    booklibre_core::log::line(match e {
        Evenement::CommandeCreee => "commande : ouverte au relais",
        Evenement::FichierEnvoye => "commande : fichier envoyé et vérifié",
        Evenement::EnvoiEchoue => "commande : envoi du fichier en échec",
        Evenement::PaiementOuvert => "commande : paiement ouvert dans le navigateur",
        Evenement::PaiementRefuse => "commande : adresse de paiement refusée",
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use booklibre_core::relais::{Envoi, Transport};
    use serde_json::json;
    use std::cell::RefCell;

    const SECRET: &str = "secret-de-lecture-du-stock-0123456789";
    const JETON: &str = "0b1c2d3e-0000-4000-8000-0123456789ab";
    const SIGNATURE: &str = "X-Amz-Signature=aaa";
    const PDF: &[u8] = b"%PDF-1.7 un livre";
    const SBX: Option<Mode> = Some(Mode::Sandbox);

    fn page(hote: &str) -> String {
        format!("https://{hote}/checkout/print/fr/{JETON}?token={JETON}")
    }

    fn dans(heures: i64) -> String {
        (Utc::now() + booklibre_core::chrono::Duration::hours(heures))
            .to_rfc3339_opts(booklibre_core::chrono::SecondsFormat::Millis, true)
    }

    fn gardee(id: &str, etat: &str) -> CommandeGardee {
        CommandeGardee {
            id: id.into(),
            secret: Secret::new(SECRET),
            mode: Mode::Sandbox,
            date: "2026-12-23".into(),
            format: "carre-21".into(),
            finition: Finition::Rigide,
            pays: "FR".into(),
            pages: 48,
            dos: DosFourni {
                texte: "Japon".into(),
                fond: "#ffffff".into(),
                encre: "#1a1a1a".into(),
            },
            etat: etat.into(),
            depose: false,
            depot: None,
            page: None,
            expire: None,
            commandes: vec![],
        }
    }

    fn a_deposer(id: &str) -> CommandeGardee {
        CommandeGardee {
            depot: Some(Depot {
                dossier: "Japon – Peecho".into(),
                fichier: Fichier {
                    md5: "c1".into(),
                    octets: PDF.len() as u64,
                },
                televersement: serde_json::from_value(json!({
                    "url": format!("https://compte.r2.cloudflarestorage.com/i?{SIGNATURE}"),
                    "entetes": {"content-md5": "x"},
                }))
                .unwrap(),
                expire: dans(1),
            }),
            ..gardee(id, "attente_fichier")
        }
    }

    fn a_payer(id: &str) -> CommandeGardee {
        CommandeGardee {
            page: Some(Adresse(page("test.www.peecho.com"))),
            expire: Some(dans(24)),
            depose: true,
            ..gardee(id, "page_ouverte")
        }
    }

    /// Un dossier de données neuf avec ces commandes, et le PDF préparé.
    fn donnees(nom: &str, livres: Vec<CommandeGardee>) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("booklibre-stock-{nom}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let prepare = dir.join(PREPARATIONS).join("Japon – Peecho");
        std::fs::create_dir_all(&prepare).unwrap();
        std::fs::write(prepare.join(LIVRAISON_INTERIEUR), PDF).unwrap();
        Stock { livres }.ecrire(&dir).unwrap();
        dir
    }

    /// Un relais aux réponses fixées, dans l'ordre, qui retient les chemins
    /// appelés et les corps ; le geste `pendant` s'exécute avant de répondre.
    struct Faux<'a> {
        reponses: RefCell<Vec<Result<(u16, String), String>>>,
        appels: RefCell<Vec<(String, serde_json::Value)>>,
        etag: &'static str,
        pendant: Box<dyn Fn() + 'a>,
    }

    impl<'a> Faux<'a> {
        fn new(reponses: &[(u16, serde_json::Value)]) -> Faux<'a> {
            Faux {
                reponses: RefCell::new(
                    reponses
                        .iter()
                        .rev()
                        .map(|(s, c)| Ok((*s, c.to_string())))
                        .collect(),
                ),
                appels: RefCell::new(vec![]),
                etag: "c1",
                pendant: Box::new(|| {}),
            }
        }
        fn panne() -> Faux<'a> {
            let f = Faux::new(&[]);
            f.reponses
                .borrow_mut()
                .push(Err(format!("dns {SECRET} {SIGNATURE}")));
            f
        }
        fn repondre(&self, url: &str, corps: serde_json::Value) -> Result<(u16, String), String> {
            self.appels.borrow_mut().push((url.into(), corps));
            (self.pendant)();
            self.reponses
                .borrow_mut()
                .pop()
                .expect("une réponse prévue")
        }
        fn appels(&self) -> usize {
            self.appels.borrow().len()
        }
    }

    impl Transport for Faux<'_> {
        fn get(&self, url: &str, _: Option<&Secret>) -> Result<(u16, String), String> {
            self.repondre(url, json!(null))
        }
        fn post_json(
            &self,
            url: &str,
            _: Option<&Secret>,
            corps: &serde_json::Value,
        ) -> Result<(u16, String), String> {
            self.repondre(url, corps.clone())
        }
        fn put_fichier(
            &self,
            envoi: &Envoi<'_>,
            progression: &dyn Fn(u64),
        ) -> Result<(u16, Option<String>), String> {
            assert_eq!(std::fs::read(envoi.chemin).unwrap(), PDF);
            progression(envoi.octets);
            Ok((200, Some(self.etag.into())))
        }
    }

    /// Ce que tient `AppState`.
    #[derive(Default)]
    struct Etats {
        verrou: Mutex<()>,
        envois: EnCours,
        abandons: EnCours,
    }

    impl Etats {
        fn comptoir<'a>(&'a self, dir: &'a Path, t: &'a dyn Transport) -> Comptoir<'a> {
            Comptoir {
                verrou: &self.verrou,
                dir,
                relais: Relais {
                    base: "https://relais.exemple",
                    transport: t,
                },
                mode: SBX,
                envois: &self.envois,
                abandons: &self.abandons,
            }
        }
    }

    fn lue(dir: &Path, id: &str) -> Option<CommandeGardee> {
        Stock::lire(dir).unwrap().trouver(id, SBX).cloned()
    }

    fn jamais(_: &str) -> Result<(), String> {
        panic!("rien ne doit s'ouvrir")
    }

    #[test]
    fn le_stock_s_ecrit_en_0600_et_se_relit() {
        let dir = donnees("0600", vec![a_deposer("a"), a_payer("b")]);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let m = std::fs::metadata(dir.join(FICHIER)).unwrap().permissions();
            assert_eq!(m.mode() & 0o777, 0o600);
        }
        let relu = Stock::lire(&dir).unwrap();
        assert_eq!(relu.livres[0].secret, Secret::new(SECRET));
        assert!(relu.livres[0].depot.is_some() && relu.livres[1].page.is_some());
        let temporaires = std::fs::read_dir(&dir)
            .unwrap()
            .filter(|e| e.as_ref().unwrap().path().extension() == Some("tmp".as_ref()))
            .count();
        assert_eq!(temporaires, 0, "aucun fichier temporaire ne traîne");
        assert!(Stock::lire(&dir.join("ailleurs"))
            .unwrap()
            .livres
            .is_empty());
    }

    #[test]
    fn la_fenetre_ne_voit_ni_secret_ni_adresse() {
        let dir = donnees("vue", vec![a_deposer("a"), a_payer("b")]);
        let s = Stock::lire(&dir).unwrap();
        let vue = serde_json::to_string(&s.vue(SBX, &dir, Utc::now())).unwrap();
        for tu in [SECRET, JETON, SIGNATURE, "Japon"] {
            assert!(!vue.contains(tu), "{tu} dans {vue}");
        }
        for tu in [SECRET, JETON, SIGNATURE] {
            assert!(!format!("{s:?}").contains(tu), "{tu} dans le Debug");
        }
        assert!(
            vue.find("\"b\"").unwrap() < vue.find("\"a\"").unwrap(),
            "la plus récente d'abord"
        );
    }

    #[test]
    fn la_liste_ne_montre_que_le_mode_du_relais_compile() {
        let reel = CommandeGardee {
            mode: Mode::Reel,
            ..gardee("r", "commandee")
        };
        let s = Stock {
            livres: vec![gardee("s", "commandee"), reel],
        };
        let ids = |m| {
            s.vue(m, Path::new("/"), Utc::now())
                .into_iter()
                .map(|v| v.id)
                .collect::<Vec<_>>()
        };
        assert_eq!(ids(SBX), ["s"]);
        assert_eq!(ids(Some(Mode::Reel)), ["r"]);
        assert!(ids(None).is_empty(), "sans relais, rien");
        // Le gate tourne en debug : le relais compilé est le sandbox.
        assert_eq!(booklibre_core::relais::RELAIS_MODE, SBX);
    }

    #[test]
    fn une_commande_de_l_ancien_parcours_est_ignoree() {
        let dir = donnees("ancien", vec![]);
        std::fs::write(
            dir.join(FICHIER),
            format!(
                r#"{{"intentions": [{{"id": "a", "secret": "{SECRET}", "mode": "sandbox",
                    "date": "2026-10-10", "etat": "attente_paiement"}}]}}"#
            ),
        )
        .unwrap();
        assert!(Stock::lire(&dir).unwrap().livres.is_empty());
        // Et rien n'empêche d'en ouvrir une neuve à côté.
        modifier(&Mutex::new(()), &dir, |s| {
            s.livres.push(gardee("b", "attente_fichier"));
            Ok(())
        })
        .unwrap();
        assert_eq!(Stock::lire(&dir).unwrap().livres.len(), 1);
    }

    #[test]
    fn une_ancienne_commande_n_efface_pas_les_neuves_du_meme_fichier() {
        let dir = donnees("mele", vec![a_payer("b")]);
        let f = dir.join(FICHIER);
        let mut v: serde_json::Value = serde_json::from_slice(&std::fs::read(&f).unwrap()).unwrap();
        v["intentions"] = serde_json::json!([{"id": "a", "etat": "attente_paiement"}]);
        std::fs::write(&f, v.to_string()).unwrap();
        let ids = || {
            let s = Stock::lire(&dir).unwrap();
            s.livres.into_iter().map(|c| c.id).collect::<Vec<_>>()
        };
        assert_eq!(ids(), ["b"]);
        modifier(&Mutex::new(()), &dir, |s| {
            s.livres.push(gardee("c", "attente_fichier"));
            Ok(())
        })
        .unwrap();
        assert_eq!(ids(), ["b", "c"]);
    }

    #[test]
    fn le_geste_suivant_se_lit_dans_ce_qui_est_garde() {
        let dir = donnees("suite", vec![]);
        let maintenant = Utc::now();
        let suite = |c: &CommandeGardee| c.suite(&dir, maintenant);
        assert_eq!(suite(&a_deposer("a")), Some(Suite::Deposer));
        // L'URL de dépôt périmée, le PDF parti ou changé : on recommence.
        let mut c = a_deposer("a");
        c.depot.as_mut().unwrap().expire = dans(-1);
        assert_eq!(suite(&c), Some(Suite::Perdue));
        let mut c = a_deposer("a");
        c.depot.as_mut().unwrap().dossier = "Corse".into();
        assert_eq!(suite(&c), Some(Suite::Perdue));
        let mut c = a_deposer("a");
        c.depot.as_mut().unwrap().fichier.octets += 1;
        assert_eq!(suite(&c), Some(Suite::Perdue));
        // Déposé : c'est la page qui manque.
        let mut c = a_deposer("a");
        c.depose = true;
        assert_eq!(suite(&c), Some(Suite::Page));
        assert_eq!(suite(&gardee("a", "fichier_fige")), Some(Suite::Page));
        assert_eq!(suite(&gardee("a", "creation_page")), Some(Suite::Page));
        assert_eq!(suite(&a_payer("a")), Some(Suite::Rouvrir));
        let mut c = a_payer("a");
        c.page = None;
        assert_eq!(suite(&c), Some(Suite::Page), "adresse perdue");
        c.expire = Some(dans(-1));
        assert_eq!(suite(&c), None, "page finie");
        for etat in [
            "commandee",
            "terminee",
            "arretee",
            "expiree",
            "purgee",
            "bloquee",
            "neuf",
        ] {
            assert_eq!(suite(&gardee("a", etat)), None, "{etat}");
        }
    }

    #[test]
    fn un_depot_reprend_puis_la_page_s_ouvre() {
        let dir = donnees("parcours", vec![a_deposer("a")]);
        let t = Faux::new(&[(
            200,
            json!({"etat": "page_ouverte", "url": page("test.www.peecho.com"), "expire": dans(24)}),
        )]);
        let e = Etats::default();
        let k = e.comptoir(&dir, &t);
        let vus = RefCell::new(vec![]);
        k.deposer("a", &|n, total| vus.borrow_mut().push((n, total)))
            .unwrap();
        assert_eq!(*vus.borrow(), [(PDF.len() as u64, PDF.len() as u64)]);
        assert!(lue(&dir, "a").unwrap().depose);
        // Déjà déposé : rien ne repart.
        k.deposer("a", &|_, _| panic!("aucun octet")).unwrap();

        let ouverte = RefCell::new(String::new());
        let noter = |u: &str| {
            *ouverte.borrow_mut() = u.into();
            Ok(())
        };
        k.payer("a", false, noter).unwrap();
        assert_eq!(*ouverte.borrow(), page("test.www.peecho.com"));
        assert_eq!(
            t.appels.borrow()[0].1,
            json!({"dos": {"texte": "Japon", "fond": "#ffffff", "encre": "#1a1a1a"}, "remplacer": false})
        );
        let c = lue(&dir, "a").unwrap();
        assert_eq!(c.etat, "page_ouverte");
        assert!(c.depot.is_none(), "l'URL de dépôt ne sert plus");
        // Rouvrir ne redemande rien au relais.
        ouverte.borrow_mut().clear();
        k.payer("a", false, noter).unwrap();
        assert_eq!(*ouverte.borrow(), page("test.www.peecho.com"));
        assert_eq!(t.appels(), 1);
    }

    #[test]
    fn un_depot_refuse_se_reessaie() {
        let dir = donnees("refus", vec![a_deposer("a")]);
        let t = Faux {
            etag: "autre",
            ..Faux::new(&[])
        };
        let e = Etats::default();
        assert_eq!(
            e.comptoir(&dir, &t).deposer("a", &|_, _| {}),
            Err("depot".into())
        );
        let c = lue(&dir, "a").unwrap();
        assert_eq!(c.suite(&dir, Utc::now()), Some(Suite::Deposer));
        // Le relais ne trouve pas le fichier : il est à redéposer.
        let t = Faux::new(&[(422, json!({"erreur": "fichier", "raison": "md5"}))]);
        let k = e.comptoir(&dir, &t);
        k.deposer("a", &|_, _| {}).unwrap();
        assert_eq!(k.payer("a", false, jamais), Err("fichier".into()));
        assert_eq!(
            lue(&dir, "a").unwrap().suite(&dir, Utc::now()),
            Some(Suite::Deposer)
        );
        // Le dépôt du relais est en panne : le fichier y est, rien ne repart.
        let t = Faux::new(&[(503, json!({"erreur": "fichier", "raison": "copie"}))]);
        let k = e.comptoir(&dir, &t);
        k.deposer("a", &|_, _| {}).unwrap();
        assert_eq!(k.payer("a", false, jamais), Err("depot_en_panne".into()));
        assert_eq!(
            lue(&dir, "a").unwrap().suite(&dir, Utc::now()),
            Some(Suite::Page)
        );
        // Un envoi en vol n'en laisse pas partir un second.
        let _vol = e.envois.prendre("a").unwrap();
        assert_eq!(k.deposer("a", &|_, _| {}), Err("envoi_en_cours".into()));
        assert_eq!(k.payer("a", false, jamais), Err("envoi_en_cours".into()));
    }

    #[test]
    fn une_page_dont_l_adresse_est_perdue_ne_se_remplace_qu_en_le_disant() {
        let dir = donnees("remplacer", vec![gardee("a", "fichier_fige")]);
        let expire = dans(5);
        let t = Faux::new(&[
            (
                409,
                json!({"erreur": "page_deja_ouverte", "expire": expire}),
            ),
            (
                200,
                json!({"url": page("test.www.peecho.com"), "expire": dans(24)}),
            ),
        ]);
        let e = Etats::default();
        let k = e.comptoir(&dir, &t);
        assert_eq!(k.payer("a", false, jamais), Err("page_deja_ouverte".into()));
        assert_eq!(lue(&dir, "a").unwrap().expire, Some(expire));
        k.payer("a", true, |_| Ok(())).unwrap();
        assert_eq!(t.appels.borrow()[1].1["remplacer"], json!(true));
        assert!(lue(&dir, "a").unwrap().page.is_some());
    }

    #[test]
    fn une_adresse_hors_de_la_page_de_peecho_ne_s_ouvre_ni_ne_se_garde() {
        for url in [
            page("www.peecho.com.exemple.fr"),
            page("test.www.peecho.com") + "&suite=1",
            "https://checkout.exemple.com/x".to_string(),
        ] {
            let dir = donnees("adresse", vec![gardee("a", "fichier_fige")]);
            let t = Faux::new(&[(200, json!({"url": url, "expire": dans(24)}))]);
            let e = Etats::default();
            assert_eq!(
                e.comptoir(&dir, &t).payer("a", false, jamais),
                Err("adresse_refusee".into())
            );
            assert!(lue(&dir, "a").unwrap().page.is_none());
        }
        // L'hôte d'essai ne s'ouvre pas depuis un build réel.
        let reel = CommandeGardee {
            mode: Mode::Reel,
            ..gardee("a", "fichier_fige")
        };
        let dir = donnees("adresse-reelle", vec![reel]);
        let t = Faux::new(&[(
            200,
            json!({"url": page("test.www.peecho.com"), "expire": dans(24)}),
        )]);
        let e = Etats::default();
        let k = Comptoir {
            mode: Some(Mode::Reel),
            ..e.comptoir(&dir, &t)
        };
        assert_eq!(k.payer("a", false, jamais), Err("adresse_refusee".into()));
    }

    #[test]
    fn une_page_payee_efface_son_adresse_et_ne_redevient_jamais_impayee() {
        let dir = donnees("payee", vec![a_payer("a")]);
        let t = Faux::new(&[
            (
                200,
                json!({"etat": "commandee", "mode": "sandbox", "expire": dans(20),
                    "commandes": [{"etat": "PAID", "fichier": "en_attente", "payee_le": dans(0)}]}),
            ),
            (
                200,
                json!({"etat": "page_ouverte", "mode": "sandbox", "expire": dans(20), "commandes": []}),
            ),
        ]);
        let e = Etats::default();
        let k = e.comptoir(&dir, &t);
        for _ in 0..2 {
            assert_eq!(k.relire(None).unwrap(), None);
            let c = lue(&dir, "a").unwrap();
            assert_eq!(c.etat, "commandee");
            assert_eq!(c.commandes[0].fichier.as_deref(), Some("en_attente"));
            assert!(c.page.is_none());
        }
        let vue = Stock::lire(&dir).unwrap().vue(SBX, &dir, Utc::now());
        assert_eq!((&vue[0].payable, vue[0].suite), (&None, None));
    }

    #[test]
    fn une_adresse_perimee_s_efface_a_la_premiere_ecriture() {
        let mut c = a_payer("a");
        c.expire = Some(dans(-1));
        let dir = donnees("perimee", vec![c]);
        modifier(&Mutex::new(()), &dir, |_| Ok(())).unwrap();
        assert!(!std::fs::read_to_string(dir.join(FICHIER))
            .unwrap()
            .contains(JETON));
    }

    /// Le défaut de l'écriture perdue : une commande créée pendant qu'une
    /// relecture attend le relais.
    #[test]
    fn une_relecture_lente_ne_perd_pas_une_commande_creee_pendant() {
        let dir = donnees("croisee", vec![a_payer("a"), gardee("f", "terminee")]);
        let e = Etats::default();
        let t = Faux {
            pendant: Box::new(|| {
                modifier(&e.verrou, &dir, |s| {
                    s.livres.push(gardee("b", "attente_fichier"));
                    Ok(())
                })
                .unwrap()
            }),
            ..Faux::new(&[(200, json!({"etat": "expiree", "mode": "sandbox"}))])
        };
        assert_eq!(e.comptoir(&dir, &t).relire(None).unwrap(), None);
        assert_eq!(t.appels(), 1, "une commande finie ne se relit plus");
        assert_eq!(lue(&dir, "a").unwrap().etat, "expiree");
        assert!(lue(&dir, "b").is_some());
    }

    #[test]
    fn une_panne_ne_change_rien_et_ne_cite_rien() {
        let dir = donnees("panne", vec![a_payer("a")]);
        let e = Etats::default();
        assert_eq!(
            e.comptoir(&dir, &Faux::panne()).relire(None).unwrap(),
            Some("reseau".into())
        );
        assert_eq!(
            e.comptoir(&dir, &Faux::panne()).abandonner("a"),
            Err("reseau".into())
        );
        assert_eq!(
            lue(&dir, "a").unwrap().suite(&dir, Utc::now()),
            Some(Suite::Rouvrir)
        );
    }

    #[test]
    fn abandonner_n_oublie_que_ce_qui_ne_peut_plus_etre_paye() {
        let fait = |expire: Option<String>| (200, json!({"etat": "abandonnee", "expire": expire}));
        let inconnue = || (404, json!({"erreur": "introuvable"}));
        let e = Etats::default();
        // Sans page, elle s'oublie.
        for r in [fait(None), inconnue()] {
            let dir = donnees("abandon", vec![a_deposer("a")]);
            e.comptoir(&dir, &Faux::new(&[r])).abandonner("a").unwrap();
            assert!(lue(&dir, "a").is_none());
        }
        // Avec une page encore payable, elle reste, sans son adresse.
        for r in [fait(Some(dans(3))), inconnue()] {
            let dir = donnees("abandon-page", vec![a_payer("a")]);
            let t = Faux::new(&[
                r,
                (
                    200,
                    json!({"etat": "commandee", "mode": "sandbox", "commandes": [{"etat": "PAID"}]}),
                ),
            ]);
            let k = e.comptoir(&dir, &t);
            k.abandonner("a").unwrap();
            let c = lue(&dir, "a").unwrap();
            assert_eq!((c.etat.as_str(), &c.page), ("abandonnee", &None));
            // La retirer attend la fin de la page ; payée, elle est commandée.
            modifier(&e.verrou, &dir, |s| {
                s.retirer("a", Utc::now());
                Ok(())
            })
            .unwrap();
            k.relire(None).unwrap();
            assert_eq!(lue(&dir, "a").unwrap().etat, "commandee");
        }
    }

    #[test]
    fn un_abandon_trop_tard_garde_la_commande() {
        let e = Etats::default();
        let dir = donnees("avancee", vec![a_payer("a")]);
        let t = Faux::new(&[(409, json!({"erreur": "avancee", "etat": "commandee"}))]);
        assert_eq!(e.comptoir(&dir, &t).abandonner("a"), Err("avancee".into()));
        assert_eq!(lue(&dir, "a").unwrap().etat, "commandee");

        // Une relecture a posé « commandee » pendant l'appel.
        let dir = donnees("avancee-pendant", vec![a_payer("a")]);
        let t = Faux {
            pendant: Box::new(|| {
                modifier(&e.verrou, &dir, |s| {
                    s.changer("a", |c| c.etat = "commandee".into());
                    Ok(())
                })
                .unwrap()
            }),
            ..Faux::new(&[(200, json!({"etat": "abandonnee"}))])
        };
        assert_eq!(e.comptoir(&dir, &t).abandonner("a"), Err("avancee".into()));
        assert_eq!(lue(&dir, "a").unwrap().etat, "commandee");
    }

    #[test]
    fn abandonner_attend_l_envoi_et_l_autre_abandon() {
        let dir = donnees("jetons", vec![a_deposer("a")]);
        let e = Etats::default();
        let t = Faux::new(&[(200, json!({"etat": "abandonnee"}))]);
        let k = e.comptoir(&dir, &t);
        let envoi = e.envois.prendre("a").unwrap();
        assert_eq!(k.abandonner("a"), Err("envoi_en_cours".into()));
        drop(envoi);
        let abandon = e.abandons.prendre("a").unwrap();
        assert_eq!(k.abandonner("a"), Err("abandon_en_cours".into()));
        drop(abandon);
        assert_eq!(t.appels(), 0);
        k.abandonner("a").unwrap();
        assert!(
            e.envois.prendre("a").is_some(),
            "le marqueur tombe avec lui"
        );
    }

    #[test]
    fn seule_une_commande_finie_quitte_la_liste() {
        let mut s = Stock {
            livres: [
                "commandee",
                "page_ouverte",
                "attente_fichier",
                "terminee",
                "expiree",
                "purgee",
            ]
            .iter()
            .map(|e| gardee(e, e))
            .collect(),
        };
        for id in s.livres.iter().map(|c| c.id.clone()).collect::<Vec<_>>() {
            s.retirer(&id, Utc::now());
        }
        let ids: Vec<_> = s.livres.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(ids, ["commandee", "page_ouverte", "attente_fichier"]);
    }

    /// L'essai du sandbox, à la main : un livre préparé (`--preparer`) y prend
    /// le chemin de Commander, de la création à la page de paiement, dont
    /// l'adresse va dans `BOOKLIBRE_ESSAI_PAGE`. Rien n'est payé ici.
    #[test]
    #[ignore]
    fn essai_sandbox_jusqu_a_la_page_de_paiement() {
        use booklibre_core::relais::{Demande, Fichier, Reseau, RELAIS_MODE, RELAIS_URL};
        let var = |n: &str| std::env::var(n).unwrap_or_else(|_| panic!("{n} manque"));
        assert_eq!(RELAIS_MODE, SBX, "jamais contre le relais réel");
        let livre = PathBuf::from(var("BOOKLIBRE_ESSAI_LIVRE"));
        let (dir, nom) = (
            livre.parent().unwrap().parent().unwrap().to_path_buf(),
            livre.file_name().unwrap().to_string_lossy().to_string(),
        );
        let reseau = Reseau::default();
        let e = Etats::default();
        let mut k = e.comptoir(&dir, &reseau);
        k.relais.base = RELAIS_URL.unwrap();
        let demande = Demande {
            format: var("BOOKLIBRE_ESSAI_FORMAT"),
            finition: serde_json::from_value(json!(var("BOOKLIBRE_ESSAI_FINITION"))).unwrap(),
            pages: var("BOOKLIBRE_ESSAI_PAGES_PDF").parse().unwrap(),
            pays: "FR".into(),
            langue: "fr".into(),
            fichier: Fichier::du_dossier(&livre).unwrap(),
            acquittement: None,
        };
        let c = k.relais.creer(&demande).unwrap();
        let id = c.id.clone();
        let mut g = gardee(&id, "attente_fichier");
        g.secret = c.secret;
        g.format = demande.format;
        g.finition = demande.finition;
        g.pages = demande.pages - 2;
        g.dos.texte = var("BOOKLIBRE_ESSAI_DOS");
        g.depot = Some(Depot {
            dossier: nom,
            fichier: demande.fichier,
            televersement: c.televersement,
            expire: c.televersement_expire,
        });
        modifier(k.verrou, &dir, |s| {
            s.livres.push(g);
            Ok(())
        })
        .unwrap();
        k.deposer(&id, &|_, _| {}).unwrap();
        let sortie = var("BOOKLIBRE_ESSAI_PAGE");
        k.payer(&id, false, |url| {
            std::fs::write(&sortie, url).map_err(|e| e.to_string())
        })
        .unwrap();
        assert_eq!(k.relire(Some(&id)), Ok(None));
        println!("{id} : {}", lue(&dir, &id).unwrap().etat);
    }
}
