//! Le client du relais marchand : ce que l'app demande au relais d'Alexis
//! pour commander un album, et rien d'autre.
//!
//! **L'app ne tient aucune clé.** Le relais chiffre le livre, garde le fichier
//! et ouvre la page de paiement de Peecho, qui vend et livre. L'app ne reçoit,
//! par commande, qu'un identifiant et un **secret de lecture** ([`Secret`])
//! qui part dans `Authorization: Bearer`, jamais dans une URL.
//!
//! **Tout passe par le trait [`Transport`]**, qu'un faux remplace en test :
//! aucun test du gate ne touche le réseau.
//!
//! **Le PDF monte directement au dépôt**, par l'URL PUT que la création rend,
//! avec les en-têtes signés qu'elle rend à côté (dont `Content-MD5`, que R2
//! vérifie). Un seul PUT, en flux, avec sa longueur annoncée : c'est ce qui
//! fait que l'ETag rendu est le MD5, et on le compare.

use crate::cover::DosFourni;
use crate::export::{md5_du_fichier, LIVRAISON_INTERIEUR};
use crate::livres::Finition;
pub use crate::prevol::{PageSousSeuil, QuelFichier};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;
use std::time::Duration;

/// L'adresse du relais sandbox.
const SANDBOX: &str = "https://booklibre-relais-sandbox.alexis-c1f.workers.dev";

/// L'adresse du relais pour un build de debug ou de release : le sandbox en
/// debug ; en release, le sandbox si la compilation l'a demandé (`sandbox`,
/// le produit final qu'on teste à la carte de test), sinon le relais réel
/// `reel` qu'elle a reçu, et **rien** sans l'un ni l'autre. Une fonction
/// plutôt que des `cfg` : le gate tourne en debug, et c'est ainsi qu'un test
/// y tient aussi la valeur de la release.
pub const fn url_pour(
    debug: bool,
    sandbox: bool,
    reel: Option<&'static str>,
) -> Option<&'static str> {
    if debug || sandbox {
        Some(SANDBOX)
    } else {
        reel
    }
}

/// Le mode des intentions que ce relais rend : sandbox pour le sandbox, réel
/// pour le relais réel, aucun sans relais. L'app ne liste que celles-là :
/// debug et release partagent `commande.json`, et une intention du sandbox
/// rangée sous un autre mode sortirait de la liste dès sa création.
pub const fn mode_pour(debug: bool, sandbox: bool, reel: Option<&'static str>) -> Option<Mode> {
    match url_pour(debug, sandbox, reel) {
        None => None,
        Some(_) if debug || sandbox => Some(Mode::Sandbox),
        Some(_) => Some(Mode::Reel),
    }
}

/// `BOOKLIBRE_RELAIS_SANDBOX` : absent, ou `1` exactement. Toute autre valeur
/// arrête le build, comme une adresse réelle refusée : un `0` qui
/// brancherait quand même le sandbox serait le piège.
pub const fn sandbox_valide(v: Option<&'static str>) -> Result<bool, &'static str> {
    match v {
        None => Ok(false),
        Some(v) if v.len() == 1 && v.as_bytes()[0] == b'1' => Ok(true),
        Some(_) => Err("BOOKLIBRE_RELAIS_SANDBOX : 1, ou ne pas la poser"),
    }
}

/// Un seul relais par build : le sandbox et le réel à la fois arrêtent la
/// compilation, plutôt que de laisser l'un gagner en silence.
pub const fn relais_unique(sandbox: bool, reel: Option<&'static str>) -> Result<(), &'static str> {
    if sandbox && reel.is_some() {
        Err("BOOKLIBRE_RELAIS_SANDBOX et BOOKLIBRE_RELAIS_REEL : l'un ou l'autre")
    } else {
        Ok(())
    }
}

/// Une adresse de relais réel : `https://` puis un hôte seul, sans chemin
/// (pas même `/`), port, identifiants, requête ni fragment ; des étiquettes
/// non vides de lettres, chiffres et tirets. Une fonction `const` : la
/// compilation la juge, et une adresse refusée arrête le build ([`REEL`]).
pub const fn reel_valide(reel: Option<&'static str>) -> Result<Option<&'static str>, &'static str> {
    let Some(url) = reel else {
        return Ok(None);
    };
    match hote_seul(url) {
        Ok(()) => Ok(Some(url)),
        Err(RefusHote::Forme) => Err("BOOKLIBRE_RELAIS_REEL : https:// suivi d'un hôte"),
        Err(RefusHote::EtiquetteVide) => Err("BOOKLIBRE_RELAIS_REEL : étiquette vide dans l'hôte"),
        Err(RefusHote::Caractere) => {
            Err("BOOKLIBRE_RELAIS_REEL : un hôte seul, sans chemin, port, identifiants ni requête")
        }
    }
}

/// Pourquoi une adresse n'est pas un hôte seul en `https://`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefusHote {
    /// Pas de `https://`, ou rien derrière.
    Forme,
    EtiquetteVide,
    /// Un chemin, un port, des identifiants, une requête, un fragment.
    Caractere,
}

/// `https://` puis un hôte seul : la règle de [`reel_valide`], partagée avec
/// le Worker d'aperçu (`apercu::reel_valide`), qui lui donne son propre
/// message.
pub const fn hote_seul(url: &str) -> Result<(), RefusHote> {
    let o = url.as_bytes();
    let prefixe = b"https://";
    if o.len() <= prefixe.len() {
        return Err(RefusHote::Forme);
    }
    let mut i = 0;
    while i < prefixe.len() {
        if o[i] != prefixe[i] {
            return Err(RefusHote::Forme);
        }
        i += 1;
    }
    // `i` est au premier octet de l'hôte. Un point ne commence ni ne finit
    // l'hôte, et ne suit pas un autre point.
    let mut precedent_point = true;
    while i < o.len() {
        let c = o[i];
        if c == b'.' {
            if precedent_point {
                return Err(RefusHote::EtiquetteVide);
            }
            precedent_point = true;
        } else if c.is_ascii_alphanumeric() || c == b'-' {
            precedent_point = false;
        } else {
            return Err(RefusHote::Caractere);
        }
        i += 1;
    }
    if precedent_point {
        return Err(RefusHote::EtiquetteVide);
    }
    Ok(())
}

/// Le relais réel que la compilation a reçu par `BOOKLIBRE_RELAIS_REEL`, jugé
/// par [`reel_valide`] : une adresse refusée fait échouer le build, ici, à
/// l'évaluation de la constante. La CI publique ne la pose pas : les builds
/// publiés n'ont aucun relais. Cargo relit la variable à chaque build
/// (`option_env!` entre dans les dépendances du crate) : la changer
/// recompile le moteur.
pub const REEL: Option<&str> = match reel_valide(option_env!("BOOKLIBRE_RELAIS_REEL")) {
    Ok(r) => r,
    Err(raison) => panic!("{}", raison),
};

/// Une release branchée sur le sandbox, par `BOOKLIBRE_RELAIS_SANDBOX=1` à la
/// compilation : le produit final à tester, paiement à la carte de test. La
/// CI publique ne la pose pas plus que le relais réel.
pub const SANDBOX_EN_RELEASE: bool = match sandbox_valide(option_env!("BOOKLIBRE_RELAIS_SANDBOX")) {
    Ok(s) => match relais_unique(s, REEL) {
        Ok(()) => s,
        Err(raison) => panic!("{}", raison),
    },
    Err(raison) => panic!("{}", raison),
};

/// L'adresse du relais compilé (décision 3). Sans adresse, l'app n'offre pas
/// Commander.
pub const RELAIS_URL: Option<&str> = url_pour(cfg!(debug_assertions), SANDBOX_EN_RELEASE, REEL);

/// Le mode du relais compilé.
pub const RELAIS_MODE: Option<Mode> = mode_pour(cfg!(debug_assertions), SANDBOX_EN_RELEASE, REEL);

/// Les seuls en-têtes de la réponse de création que le PUT recopie. Le relais
/// n'est pas cru sur parole : `Host`, `Authorization`, `Cookie`,
/// `Transfer-Encoding`, `Content-Length` ou tout autre nom est ignoré.
const ENTETES_PERMIS: [&str; 2] = ["content-md5", "content-type"];

/// L'hôte de tout dépôt R2.
const HOTE_R2: &str = ".r2.cloudflarestorage.com";

/// Une progression émise au plus tous les `PAS_DE_PROGRESSION` octets.
const PAS_DE_PROGRESSION: u64 = 1 << 20;

// ---- le secret ---------------------------------------------------------------

/// Le secret de lecture d'une commande. Il ouvre son état, sa page de paiement
/// et son abandon : `Debug` et `Display` rendent `***`. Il se
/// sérialise, parce que `commande.json` doit le garder, et c'est le seul
/// fichier qui le reçoit ; ce que la fenêtre voit n'en porte aucun champ.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Secret(String);

impl Secret {
    pub fn new(valeur: impl Into<String>) -> Self {
        Secret(valeur.into())
    }

    /// La valeur, pour un test qui lit ce que le transport a reçu.
    #[cfg(test)]
    pub(crate) fn valeur(&self) -> &str {
        &self.0
    }

    /// Retire le secret d'un texte venu d'ailleurs avant qu'il entre dans une
    /// [`Erreur`], sur le modèle de `Cle::masquer`.
    pub(crate) fn masquer(&self, texte: &str) -> String {
        if self.0.is_empty() {
            texte.to_string()
        } else {
            texte.replace(&self.0, "***")
        }
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("***")
    }
}

impl fmt::Display for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("***")
    }
}

// ---- le transport ------------------------------------------------------------

/// Un fichier à poser par PUT : où, avec quels en-têtes signés, et combien
/// d'octets il fait.
pub struct Envoi<'a> {
    pub url: &'a str,
    pub entetes: &'a BTreeMap<String, String>,
    pub chemin: &'a Path,
    pub octets: u64,
}

/// La seule porte vers le réseau. Un statut HTTP, même 4xx, n'est pas une
/// erreur à ce niveau ; une erreur de transport est un texte.
pub trait Transport {
    /// Un GET, rendu en statut et corps.
    fn get(&self, url: &str, bearer: Option<&Secret>) -> Result<(u16, String), String>;
    /// Un POST JSON, rendu en statut et corps.
    fn post_json(
        &self,
        url: &str,
        bearer: Option<&Secret>,
        corps: &Value,
    ) -> Result<(u16, String), String>;
    /// Un PUT du fichier en flux, `Content-Length` annoncé. Rend le statut et
    /// l'ETag. `progression` reçoit les octets déjà partis.
    fn put_fichier(
        &self,
        envoi: &Envoi<'_>,
        progression: &dyn Fn(u64),
    ) -> Result<(u16, Option<String>), String>;
    /// Un PUT d'octets en mémoire avec son type, `Authorization: Bearer`
    /// (l'aperçu partageable, `apercu`). Par défaut le transport ne sait pas :
    /// seuls le réseau et les faux de l'aperçu s'en servent.
    fn put_octets(
        &self,
        _url: &str,
        _bearer: &Secret,
        _type_mime: &str,
        _octets: &[u8],
    ) -> Result<(u16, String), String> {
        Err("PUT d'octets non pris en charge".to_string())
    }
    /// Un DELETE, `Authorization: Bearer`.
    fn delete(&self, _url: &str, _bearer: &Secret) -> Result<(u16, String), String> {
        Err("DELETE non pris en charge".to_string())
    }
}

/// Le transport réel, synchrone, TLS par rustls : le même `ureq` que
/// `commande` et `depot`.
pub struct Reseau {
    /// Les appels JSON : quatre-vingt-dix secondes en tout, parce que l'ouverture
    /// d'une page de paiement en prend jusqu'à soixante au relais.
    json: ureq::Agent,
    /// Les PUT : pas de délai global, 95 Mo sur une ligne lente dépassent
    /// n'importe quel chiffre qu'on choisirait. La connexion se borne.
    envoi: ureq::Agent,
}

impl Default for Reseau {
    fn default() -> Self {
        // Un `User-Agent` qui dit Booklibre sur chaque appel : Cloudflare
        // refuse (1010) les clients qui n'en portent pas un reconnaissable.
        let json = ureq::Agent::config_builder()
            .user_agent(crate::voyage::lien::agent_utilisateur())
            .http_status_as_error(false)
            .timeout_global(Some(Duration::from_secs(90)))
            .build()
            .into();
        let envoi = ureq::Agent::config_builder()
            .user_agent(crate::voyage::lien::agent_utilisateur())
            .http_status_as_error(false)
            .timeout_connect(Some(Duration::from_secs(30)))
            .build()
            .into();
        Reseau { json, envoi }
    }
}

/// Lit un fichier en signalant les octets lus, par paliers, sur un canal :
/// le corps part dans le fil de l'envoi.
struct Compteur<R> {
    lecteur: R,
    lus: u64,
    signale: u64,
    /// La longueur annoncée : le transport s'arrête dessus sans demander la
    /// lecture vide qui dirait la fin.
    total: u64,
    canal: std::sync::mpsc::Sender<u64>,
}

impl<R: std::io::Read> std::io::Read for Compteur<R> {
    fn read(&mut self, tampon: &mut [u8]) -> std::io::Result<usize> {
        let n = self.lecteur.read(tampon)?;
        self.lus += n as u64;
        if self.lus != self.signale
            && (self.lus - self.signale >= PAS_DE_PROGRESSION || self.lus >= self.total || n == 0)
        {
            self.signale = self.lus;
            let _ = self.canal.send(self.lus);
        }
        Ok(n)
    }
}

fn texte_de(
    r: Result<ureq::http::Response<ureq::Body>, ureq::Error>,
) -> Result<(u16, String), String> {
    let mut r = r.map_err(|e| e.to_string())?;
    let statut = r.status().as_u16();
    let texte = r.body_mut().read_to_string().map_err(|e| e.to_string())?;
    Ok((statut, texte))
}

impl Transport for Reseau {
    fn get(&self, url: &str, bearer: Option<&Secret>) -> Result<(u16, String), String> {
        let mut req = self.json.get(url);
        if let Some(s) = bearer {
            req = req.header("Authorization", format!("Bearer {}", s.0));
        }
        texte_de(req.call())
    }

    fn post_json(
        &self,
        url: &str,
        bearer: Option<&Secret>,
        corps: &Value,
    ) -> Result<(u16, String), String> {
        let mut req = self
            .json
            .post(url)
            .header("Content-Type", "application/json");
        if let Some(s) = bearer {
            req = req.header("Authorization", format!("Bearer {}", s.0));
        }
        texte_de(req.send(corps.to_string()))
    }

    fn put_fichier(
        &self,
        envoi: &Envoi<'_>,
        progression: &dyn Fn(u64),
    ) -> Result<(u16, Option<String>), String> {
        let fichier = std::fs::File::open(envoi.chemin).map_err(|e| e.to_string())?;
        // Le compteur est possédé par le corps, qui part dans un autre fil :
        // les octets lus reviennent par un canal, relevé ici pendant l'envoi.
        let (canal, rx) = std::sync::mpsc::channel::<u64>();
        let corps = Compteur {
            lecteur: fichier,
            lus: 0,
            signale: 0,
            total: envoi.octets,
            canal,
        };
        let mut req = self
            .envoi
            .put(envoi.url)
            .header("Content-Length", envoi.octets.to_string());
        for (nom, valeur) in envoi.entetes {
            req = req.header(nom.as_str(), valeur.as_str());
        }
        let r = std::thread::scope(|s| {
            let envoi = s.spawn(move || req.send(ureq::SendBody::from_owned_reader(corps)));
            // Le corps meurt avec la requête : le canal se ferme, le relevé
            // finit.
            for n in rx.iter() {
                progression(n);
            }
            envoi.join().map_err(|_| "envoi interrompu".to_string())
        })?;
        let mut r = r.map_err(|e| e.to_string())?;
        let statut = r.status().as_u16();
        let etag = r
            .headers()
            .get("etag")
            .and_then(|v| v.to_str().ok())
            .map(str::to_string);
        let _ = r.body_mut().read_to_string();
        Ok((statut, etag))
    }

    fn put_octets(
        &self,
        url: &str,
        bearer: &Secret,
        type_mime: &str,
        octets: &[u8],
    ) -> Result<(u16, String), String> {
        texte_de(
            self.json
                .put(url)
                .header("Authorization", format!("Bearer {}", bearer.0))
                .header("Content-Type", type_mime)
                .send(octets),
        )
    }

    fn delete(&self, url: &str, bearer: &Secret) -> Result<(u16, String), String> {
        texte_de(
            self.json
                .delete(url)
                .header("Authorization", format!("Bearer {}", bearer.0))
                .call(),
        )
    }
}

// ---- les erreurs -------------------------------------------------------------

/// Ce qui empêche un geste. Aucune ne recopie le secret ni une URL de dépôt :
/// tout texte venu de dehors passe par un masque.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Erreur {
    /// Le relais répond hors 2xx, avec le champ `erreur` de son corps, et
    /// rien d'autre (`illisible` quand le corps ne le porte pas).
    Relais { statut: u16, erreur: String },
    /// Le réseau, avant tout statut.
    Reseau(String),
    /// Un corps 2xx que l'app ne sait pas lire.
    Reponse(String),
    /// Le dépôt refuse le PUT d'un fichier.
    Depot { fichier: &'static str, statut: u16 },
    /// L'ETag que le dépôt rend n'est pas le MD5 du fichier envoyé.
    Etag {
        fichier: &'static str,
        md5: String,
        etag: Option<String>,
    },
    /// Un fichier du dossier préparé ne se lit pas.
    Fichier(String),
    /// L'URL de dépôt rendue n'est pas une URL R2 en https, sans port ni
    /// identifiants. Rien n'est envoyé.
    UrlDeDepot { fichier: &'static str },
    /// Des pages sont sous le plancher et la case qui les nomme n'est pas
    /// cochée.
    AcquittementManquant,
}

impl Erreur {
    /// Le code du relais, quand c'est lui qui refuse : `livre_ferme`, `pays`…
    pub fn code(&self) -> Option<&str> {
        match self {
            Erreur::Relais { erreur, .. } => Some(erreur),
            _ => None,
        }
    }
}

impl Erreur {
    /// L'erreur d'une commande en un mot, que l'écran traduit : le code du
    /// relais quand il refuse, sinon ce qui a manqué. Rien d'autre ne part à
    /// la fenêtre, ni texte de transport ni adresse.
    pub fn mot(&self) -> &str {
        match self {
            Erreur::Relais { erreur, .. } => erreur,
            Erreur::Reseau(_) => "reseau",
            Erreur::Reponse(_) => "reponse",
            Erreur::Depot { .. } | Erreur::Etag { .. } | Erreur::UrlDeDepot { .. } => "depot",
            Erreur::Fichier(_) => "fichier_local",
            Erreur::AcquittementManquant => "acquittement_manquant",
        }
    }
}

/// Le refus d'une inscription à la liste d'attente, en un mot que l'écran
/// traduit : les cinq champs du relais (`email`, `pays`, `langue`, `source`,
/// `corps`), `pays_ouvert` (on peut déjà y commander), `plus_tard` (limiteur
/// 429, plafond du jour 503) et `reseau` pour tout le reste.
pub fn code_d_attente(e: &Erreur) -> &'static str {
    match e {
        Erreur::Relais {
            statut: 400,
            erreur,
        } => {
            match ["email", "pays", "langue", "source", "corps", "pays_ouvert"]
                .into_iter()
                .find(|c| c == erreur)
            {
                Some(c) => c,
                None => "reseau",
            }
        }
        Erreur::Relais {
            statut: 429 | 503, ..
        } => "plus_tard",
        _ => "reseau",
    }
}

impl fmt::Display for Erreur {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Erreur::Relais { statut, erreur } => write!(f, "relais : {erreur} ({statut})"),
            Erreur::Reseau(e) => write!(f, "relais injoignable : {e}"),
            Erreur::Reponse(e) => write!(f, "réponse du relais illisible : {e}"),
            Erreur::Depot { fichier, statut } => {
                write!(f, "le dépôt refuse {fichier} : statut {statut}")
            }
            Erreur::Etag { fichier, md5, etag } => write!(
                f,
                "le dépôt rend pour {fichier} l'ETag {}, pas le MD5 {md5}",
                etag.as_deref().unwrap_or("(aucun)")
            ),
            Erreur::Fichier(e) => write!(f, "dossier préparé illisible : {e}"),
            Erreur::UrlDeDepot { fichier } => write!(
                f,
                "le relais rend pour {fichier} une adresse de dépôt refusée"
            ),
            Erreur::AcquittementManquant => {
                write!(f, "des pages sont sous {SEUIL_PPI} ppi : cochez la case qui les nomme pour commander")
            }
        }
    }
}

impl std::error::Error for Erreur {}

// ---- ce que le relais rend ---------------------------------------------------

/// Sandbox ou réel, déclaré par le relais dans chaque réponse.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Sandbox,
    Reel,
}

/// Les pages qu'un livre accepte, en pages du PDF, couverture comprise.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bornes {
    pub min: u32,
    pub max: u32,
}

/// Un livre ouvert à la commande, et les pays où il se livre (codes ISO : leur
/// nom vient de l'app).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LivreOuvert {
    pub format: String,
    pub finition: Finition,
    pub pages: Bornes,
    pub pays: Vec<String>,
}

/// Le prix d'un exemplaire, en centimes. `None` au TTC et à la TVA : le relais
/// ne sait pas ce que la page de paiement ajoutera, et l'app ne le calcule
/// pas. Un zéro n'est jamais une absence.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Prix {
    pub prix_ttc_centimes: Option<u32>,
    pub livre_ht_centimes: u32,
    pub port_ht_centimes: u32,
    pub tva_pb: Option<u32>,
}

/// Une URL PUT et les en-têtes qu'elle a signés. L'URL porte une signature :
/// son `Debug` la tait, et elle ne va que dans `commande.json`, où un dépôt
/// interrompu la reprend.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Televersement {
    url: String,
    #[serde(default)]
    entetes: BTreeMap<String, String>,
}

impl fmt::Debug for Televersement {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Televersement")
            .field("url", &"***")
            .field("entetes", &self.entetes)
            .finish()
    }
}

/// Une commande, telle que sa création la rend.
#[derive(Debug, Clone, Deserialize)]
pub struct Commande {
    pub id: String,
    pub secret: Secret,
    pub mode: Mode,
    pub televersement: Televersement,
    /// L'heure où l'URL de dépôt cesse de valoir.
    pub televersement_expire: String,
}

/// Ce que `POST /v1/checkouts/{id}/page` rend de lisible. L'adresse porte un
/// jeton : `Debug` la tait.
#[derive(Clone, PartialEq, Eq)]
pub enum Page {
    /// 200 : l'adresse, que le relais ne rendra pas deux fois.
    Ouverte { url: String, expire: String },
    /// 409 `page_deja_ouverte` : en ouvrir une autre laisserait les deux
    /// payables jusqu'à `expire`.
    DejaOuverte { expire: Option<String> },
    /// 422 `fichier` : le PDF est à redéposer.
    Fichier,
}

impl fmt::Debug for Page {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Page::Ouverte { expire, .. } => write!(f, "Ouverte(***, {expire})"),
            Page::DejaOuverte { expire } => write!(f, "DejaOuverte({expire:?})"),
            Page::Fichier => f.write_str("Fichier"),
        }
    }
}

/// Une commande payée chez Peecho.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Payee {
    /// L'état de Peecho, tel quel : un état inconnu se dit « en cours ».
    pub etat: String,
    /// `en_attente`, `lu`, ou rien quand elle a été annulée avant la lecture.
    #[serde(default)]
    pub fichier: Option<String>,
}

/// L'état d'une commande, relu.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Etat {
    /// `attente_fichier`, `page_ouverte`, `commandee`… Une chaîne et pas une
    /// `enum` : un état que l'app ne connaît pas encore se lit quand même, et
    /// l'écran le dit d'une phrase neutre.
    pub etat: String,
    pub mode: Mode,
    /// La fin de la dernière page de paiement.
    #[serde(default)]
    pub expire: Option<String>,
    /// Les commandes payées, la plus ancienne d'abord.
    #[serde(default)]
    pub commandes: Vec<Payee>,
}

/// Ce que `POST /v1/checkouts/{id}/abandon` rend, réponse par réponse du
/// contrat. Tout le reste est une [`Erreur`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Abandon {
    /// 200. La page ouverte, elle, reste payable jusqu'à `expire`.
    Fait { expire: Option<String> },
    /// 409 `avancee` : payée ou au-delà, avec l'état que le relais a relu.
    Avancee(String),
    /// 404 : commande inconnue du relais (ou secret faux).
    Inconnue,
}

/// Un état du relais : court, en minuscules ASCII et tirets bas.
fn etat_lisible(etat: &str) -> bool {
    !etat.is_empty() && etat.len() <= 64 && etat.chars().all(|c| c.is_ascii_lowercase() || c == '_')
}

// ---- ce que l'app demande ----------------------------------------------------

/// Un fichier déclaré : son MD5 et sa taille.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fichier {
    pub md5: String,
    pub octets: u64,
}

impl Fichier {
    /// Le PDF du dossier préparé, lu une fois.
    pub fn du_dossier(dossier: &Path) -> Result<Fichier, Erreur> {
        let chemin = dossier.join(LIVRAISON_INTERIEUR);
        let erreur = |e: String| Erreur::Fichier(format!("{LIVRAISON_INTERIEUR} : {e}"));
        let octets = std::fs::metadata(&chemin)
            .map_err(|e| erreur(e.to_string()))?
            .len();
        let md5 = md5_du_fichier(&chemin).map_err(|e| erreur(format!("{e:#}")))?;
        Ok(Fichier { md5, octets })
    }
}

/// Ce qu'une commande chiffre. Le relais refuse une clé qu'il ne connaît pas.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Demande {
    pub format: String,
    pub finition: Finition,
    /// Les pages du PDF ([`pages_du_pdf`]).
    pub pages: u32,
    pub pays: String,
    /// La langue de la page de paiement, deux lettres.
    pub langue: String,
    #[serde(flatten)]
    pub fichier: Fichier,
    /// Les pages sous le plancher que l'auteur a acquittées en cochant la
    /// case (1.1-c). Absent quand il n'y en a pas.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub acquittement: Option<Acquittement>,
}

/// Le relais compte les pages du PDF, première et quatrième comprises ;
/// l'acheteur, celles qu'il feuillette.
pub const fn pages_du_pdf(interieures: u32) -> u32 {
    interieures + 2
}

/// La version du libellé de la case, archivé mot pour mot dans
/// `docs/acquittement-v1.md`. Changer un mot du libellé, c'est changer de
/// version.
pub const ACQUITTEMENT_VERSION: u32 = 1;

/// Le plancher que le relais acquitte : le `min_ppi` du profil Peecho.
pub const SEUIL_PPI: u32 = 250;

/// Ce que l'auteur a reconnu en cochant : des pages du livre et leur ppi, le
/// seuil, l'heure. Construit ici depuis le rapport de prévol relu sur le
/// dossier préparé, jamais depuis la fenêtre, qui n'envoie qu'un booléen :
/// aucun nom de photo, aucun chemin, aucune légende ne peut y entrer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Acquittement {
    pub version: u32,
    pub seuil_ppi: u32,
    /// UTC à la seconde, `AAAA-MM-JJTHH:MM:SSZ` : l'heure où la déclaration
    /// cochée part au relais.
    pub coche_le: String,
    /// `[page, ppi]`, triées.
    pub interieur: Vec<[u32; 2]>,
    pub couverture: Vec<[u32; 2]>,
}

/// L'acquittement des `pages`, quand il y en a. Sans pages, rien, case cochée
/// ou non. Avec, la case est exigée.
pub fn acquittement_pour(
    pages: &[PageSousSeuil],
    seuil_ppi: u32,
    acquitte: bool,
    coche_le: &str,
) -> Result<Option<Acquittement>, Erreur> {
    if pages.is_empty() {
        return Ok(None);
    }
    if !acquitte {
        return Err(Erreur::AcquittementManquant);
    }
    let de = |q: QuelFichier| {
        pages
            .iter()
            .filter(|p| p.fichier == q)
            .map(|p| [p.page, p.ppi])
            .collect()
    };
    Ok(Some(Acquittement {
        version: ACQUITTEMENT_VERSION,
        seuil_ppi,
        coche_le: coche_le.to_string(),
        interieur: de(QuelFichier::Interieur),
        couverture: de(QuelFichier::Couverture),
    }))
}

/// L'heure présente, dans la forme que le relais accepte pour `coche_le`.
pub fn coche_le_maintenant() -> String {
    chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string()
}

// ---- les appels ----------------------------------------------------------------

/// Le relais à l'adresse `base`, et le transport qui le joint.
pub struct Relais<'a> {
    pub base: &'a str,
    pub transport: &'a dyn Transport,
}

/// Le champ `erreur` d'un corps de refus, et rien d'autre.
fn code_d_erreur(texte: &str) -> String {
    champ(texte, "erreur").unwrap_or_else(|| "illisible".to_string())
}

/// Un mot court d'un corps de refus : lettres, chiffres, tirets bas, et ce
/// qu'une date ISO demande en plus.
fn champ(texte: &str, nom: &str) -> Option<String> {
    serde_json::from_str::<Value>(texte)
        .ok()
        .and_then(|v| v[nom].as_str().map(str::to_string))
        .filter(|e| {
            !e.is_empty()
                && e.len() <= 64
                && e.chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | ':' | '.'))
        })
}

fn lire<T: serde::de::DeserializeOwned>(texte: &str, secret: Option<&Secret>) -> Result<T, Erreur> {
    serde_json::from_str(texte).map_err(|e| {
        let m = e.to_string();
        Erreur::Reponse(secret.map_or(m.clone(), |s| s.masquer(&m)))
    })
}

impl Relais<'_> {
    fn url(&self, chemin: &str) -> String {
        format!("{}{chemin}", self.base.trim_end_matches('/'))
    }

    /// Rend le corps d'un 2xx, ou l'erreur typée de tout autre statut.
    fn verdict(
        r: Result<(u16, String), String>,
        secret: Option<&Secret>,
    ) -> Result<String, Erreur> {
        let masque = |t: &str| secret.map_or(t.to_string(), |s| s.masquer(t));
        let (statut, texte) = r.map_err(|e| Erreur::Reseau(masque(&e)))?;
        if (200..300).contains(&statut) {
            Ok(texte)
        } else {
            Err(Erreur::Relais {
                statut,
                erreur: masque(&code_d_erreur(&texte)),
            })
        }
    }

    fn get(&self, chemin: &str, secret: Option<&Secret>) -> Result<String, Erreur> {
        Self::verdict(self.transport.get(&self.url(chemin), secret), secret)
    }

    fn post(&self, chemin: &str, secret: Option<&Secret>, corps: &Value) -> Result<String, Erreur> {
        Self::verdict(
            self.transport.post_json(&self.url(chemin), secret, corps),
            secret,
        )
    }

    /// `GET /v1/checkouts/countries` : les livres ouverts. Un relais qui ne
    /// connaît pas la route (404) n'en ouvre aucun. Un livre que l'app ne sait
    /// pas faire est ignoré, et les autres restent.
    pub fn livres(&self) -> Result<Vec<LivreOuvert>, Erreur> {
        #[derive(Deserialize)]
        struct R {
            livres: Vec<Value>,
        }
        let texte = match self.get("/v1/checkouts/countries", None) {
            Err(Erreur::Relais { statut: 404, .. }) => return Ok(vec![]),
            r => r?,
        };
        Ok(lire::<R>(&texte, None)?
            .livres
            .into_iter()
            .filter_map(|v| serde_json::from_value::<LivreOuvert>(v).ok())
            .filter(|l| crate::livres::livre(&l.format, l.finition).is_some())
            .collect())
    }

    /// `POST /v1/checkouts/prices` : le prix d'un exemplaire de `pages` pages
    /// de PDF.
    pub fn prix(
        &self,
        format: &str,
        finition: Finition,
        pages: u32,
        pays: &str,
    ) -> Result<Prix, Erreur> {
        let corps = json!({ "format": format, "finition": finition, "pages": pages, "pays": pays });
        lire(&self.post("/v1/checkouts/prices", None, &corps)?, None)
    }

    /// `POST /v1/checkouts` : l'URL de dépôt, l'identifiant et le secret.
    pub fn creer(&self, demande: &Demande) -> Result<Commande, Erreur> {
        let corps = serde_json::to_value(demande).map_err(|e| Erreur::Reponse(e.to_string()))?;
        let texte = self.post("/v1/checkouts", None, &corps)?;
        // Le corps porte le secret : une erreur de lecture ne doit pas le
        // recopier, et on ne le connaît qu'une fois lu.
        serde_json::from_str(&texte).map_err(|_| Erreur::Reponse("commande".into()))
    }

    /// `POST /v1/checkouts/{id}/page` : le relais fige le PDF et ouvre la page
    /// de paiement. Le texte du dos et ses couleurs partent chez Peecho ici,
    /// avant tout paiement.
    pub fn page(
        &self,
        id: &str,
        secret: &Secret,
        dos: &DosFourni,
        remplacer: bool,
    ) -> Result<Page, Erreur> {
        #[derive(Deserialize)]
        struct R {
            url: String,
            expire: String,
        }
        let (statut, texte) = self
            .transport
            .post_json(
                &self.url(&format!("/v1/checkouts/{id}/page")),
                Some(secret),
                &json!({ "dos": dos, "remplacer": remplacer }),
            )
            .map_err(|e| Erreur::Reseau(secret.masquer(&e)))?;
        match (statut, code_d_erreur(&texte).as_str()) {
            // Le corps porte l'adresse : l'erreur de lecture ne la cite pas.
            (200, _) => serde_json::from_str::<R>(&texte)
                .map(|R { url, expire }| Page::Ouverte { url, expire })
                .map_err(|_| Erreur::Reponse("page".into())),
            (409, "page_deja_ouverte") => Ok(Page::DejaOuverte {
                expire: champ(&texte, "expire"),
            }),
            (422, "fichier") => Ok(Page::Fichier),
            // Une panne de notre dépôt : le PDF y est toujours, on redemande
            // la page plus tard sans rien renvoyer.
            (503, "fichier") => Err(Erreur::Relais {
                statut,
                erreur: "depot_en_panne".into(),
            }),
            _ => Self::verdict(Ok((statut, texte)), Some(secret))
                .and(Err(Erreur::Reponse(format!("page : statut {statut}")))),
        }
    }

    /// `GET /v1/checkouts/{id}` : l'état, le mode, les commandes payées.
    pub fn etat(&self, id: &str, secret: &Secret) -> Result<Etat, Erreur> {
        lire(
            &self.get(&format!("/v1/checkouts/{id}"), Some(secret))?,
            Some(secret),
        )
    }

    /// `POST /v1/waitlist` : une adresse et un pays hors des pays ouverts,
    /// pour qu'on écrive une fois quand la livraison y ouvre. Aucun secret,
    /// aucune intention : `source` vaut toujours `app`. Un 2xx suffit (le
    /// relais rend 201 aussi pour un couple déjà inscrit, sans le dire).
    pub fn liste_attente(&self, email: &str, pays: &str, langue: &str) -> Result<(), Erreur> {
        let corps = json!({
            "email": email,
            "country": pays,
            "lang": langue,
            "source": "app",
        });
        self.post("/v1/waitlist", None, &corps).map(|_| ())
    }

    /// `POST /v1/checkouts/{id}/abandon`. Un 200 qui ne dit pas `abandonnee`,
    /// un 409 qui n'est pas `avancee` avec un état lisible, tout autre statut
    /// sont des erreurs : rien n'y permet l'oubli.
    pub fn abandonner(&self, id: &str, secret: &Secret) -> Result<Abandon, Erreur> {
        let (statut, texte) = self
            .transport
            .post_json(
                &self.url(&format!("/v1/checkouts/{id}/abandon")),
                Some(secret),
                &json!({}),
            )
            .map_err(|e| Erreur::Reseau(secret.masquer(&e)))?;
        let hors_contrat = || Erreur::Reponse(format!("abandon : réponse hors contrat ({statut})"));
        match statut {
            200 if champ(&texte, "etat").as_deref() == Some("abandonnee") => Ok(Abandon::Fait {
                expire: champ(&texte, "expire"),
            }),
            200 => Err(hors_contrat()),
            409 if code_d_erreur(&texte) == "avancee" => champ(&texte, "etat")
                .filter(|e| etat_lisible(e))
                .map(Abandon::Avancee)
                .ok_or_else(hors_contrat),
            404 => Ok(Abandon::Inconnue),
            _ => Err(Erreur::Relais {
                statut,
                erreur: secret.masquer(&code_d_erreur(&texte)),
            }),
        }
    }
}

/// Pose le PDF du dossier préparé par son URL de dépôt et vérifie que l'ETag
/// rendu est son MD5. `progression` reçoit les octets partis.
pub fn televerser(
    transport: &dyn Transport,
    t: &Televersement,
    dossier: &Path,
    fichier: &Fichier,
    progression: &dyn Fn(u64),
) -> Result<(), Erreur> {
    let nom = LIVRAISON_INTERIEUR;
    let chemin = &dossier.join(nom);
    if !url_de_depot(&t.url) {
        return Err(Erreur::UrlDeDepot { fichier: nom });
    }
    let entetes: BTreeMap<String, String> = t
        .entetes
        .iter()
        .map(|(k, v)| (k.to_ascii_lowercase(), v.clone()))
        .filter(|(k, _)| ENTETES_PERMIS.contains(&k.as_str()))
        .collect();
    let envoi = Envoi {
        url: &t.url,
        entetes: &entetes,
        chemin,
        octets: fichier.octets,
    };
    // Une erreur de transport peut recopier l'URL, qui porte une signature.
    let (statut, etag) = transport
        .put_fichier(&envoi, progression)
        .map_err(|e| Erreur::Reseau(e.replace(&t.url, "<url de dépôt>")))?;
    if !(200..300).contains(&statut) {
        return Err(Erreur::Depot {
            fichier: nom,
            statut,
        });
    }
    let lu = etag
        .as_deref()
        .map(|e| e.trim_matches('"').to_ascii_lowercase());
    if lu.as_deref() != Some(fichier.md5.as_str()) {
        return Err(Erreur::Etag {
            fichier: nom,
            md5: fichier.md5.clone(),
            etag: lu,
        });
    }
    Ok(())
}

/// Une URL de dépôt R2 : `https`, un hôte qui finit par
/// `.r2.cloudflarestorage.com`, ni port ni identifiants.
fn url_de_depot(url: &str) -> bool {
    let Some(reste) = url.strip_prefix("https://") else {
        return false;
    };
    let hote = reste.split(['/', '?', '#']).next().unwrap_or("");
    hote.len() > HOTE_R2.len()
        && hote.ends_with(HOTE_R2)
        && hote
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.')
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    const SECRET: &str = "secret-de-lecture-0123456789abcdefghijkl";
    const BASE: &str = "https://relais.exemple";

    /// Ce que le faux a reçu : méthode, URL, bearer, corps.
    type Recu = (String, String, Option<String>, Value);

    /// Un faux relais : une réponse par appel, dans l'ordre, et tout ce qu'il
    /// a reçu.
    struct Faux {
        reponses: RefCell<Vec<(u16, String)>>,
        recu: RefCell<Vec<Recu>>,
        puts: RefCell<Vec<(String, BTreeMap<String, String>, u64)>>,
        etag: Option<String>,
        statut_put: u16,
    }

    impl Faux {
        fn new(reponses: &[(u16, &str)]) -> Faux {
            Faux {
                reponses: RefCell::new(
                    reponses
                        .iter()
                        .rev()
                        .map(|(s, t)| (*s, t.to_string()))
                        .collect(),
                ),
                recu: RefCell::new(vec![]),
                puts: RefCell::new(vec![]),
                etag: None,
                statut_put: 200,
            }
        }

        fn repondre(
            &self,
            methode: &str,
            url: &str,
            bearer: Option<&Secret>,
            corps: Value,
        ) -> Result<(u16, String), String> {
            self.recu.borrow_mut().push((
                methode.into(),
                url.into(),
                bearer.map(|s| s.0.clone()),
                corps,
            ));
            Ok(self
                .reponses
                .borrow_mut()
                .pop()
                .expect("une réponse prévue"))
        }
    }

    impl Transport for Faux {
        fn get(&self, url: &str, bearer: Option<&Secret>) -> Result<(u16, String), String> {
            self.repondre("GET", url, bearer, Value::Null)
        }
        fn post_json(
            &self,
            url: &str,
            bearer: Option<&Secret>,
            corps: &Value,
        ) -> Result<(u16, String), String> {
            self.repondre("POST", url, bearer, corps.clone())
        }
        fn put_fichier(
            &self,
            envoi: &Envoi<'_>,
            progression: &dyn Fn(u64),
        ) -> Result<(u16, Option<String>), String> {
            let nom = envoi
                .chemin
                .file_name()
                .unwrap()
                .to_string_lossy()
                .to_string();
            self.puts
                .borrow_mut()
                .push((nom, envoi.entetes.clone(), envoi.octets));
            progression(envoi.octets);
            Ok((self.statut_put, self.etag.clone()))
        }
    }

    /// Un transport qui tombe, et dont le message recopie tout ce qu'il a
    /// reçu : le secret, l'URL.
    struct Coupe;
    impl Transport for Coupe {
        fn get(&self, url: &str, bearer: Option<&Secret>) -> Result<(u16, String), String> {
            Err(format!(
                "connexion refusée vers {url} avec Bearer {}",
                bearer.map(|s| s.0.as_str()).unwrap_or("")
            ))
        }
        fn post_json(
            &self,
            url: &str,
            bearer: Option<&Secret>,
            _: &Value,
        ) -> Result<(u16, String), String> {
            self.get(url, bearer)
        }
        fn put_fichier(
            &self,
            envoi: &Envoi<'_>,
            _: &dyn Fn(u64),
        ) -> Result<(u16, Option<String>), String> {
            Err(format!("connexion refusée vers {}", envoi.url))
        }
    }

    fn secret() -> Secret {
        Secret::new(SECRET)
    }

    /// La réponse de création du contrat, URL et secret remplacés.
    fn creation() -> String {
        format!(
            r#"{{"id": "zNRsXsjGDfnOhog10i579Q", "secret": "{SECRET}", "mode": "sandbox",
              "televersement": {{"url": "https://compte.r2.cloudflarestorage.com/depot/i?X-Amz-Signature=aaa",
                "entetes": {{"content-length": "94980105", "content-md5": "J1lHtPmnlYKHgoufZHDT7A=="}}}},
              "televersement_expire": "2026-12-23T15:00:00.000Z",
              "prix": {{"prix_ttc_centimes": 3415, "livre_ht_centimes": 2337, "port_ht_centimes": 900,
                "tva_pb": 550, "devise": "EUR", "indicatif": true}}}}"#
        )
    }

    fn demande() -> Demande {
        Demande {
            format: "carre-21".into(),
            finition: Finition::Rigide,
            pages: pages_du_pdf(48),
            pays: "FR".into(),
            langue: "fr".into(),
            fichier: Fichier {
                md5: "275947b4f9a7958287828b9f6470d3ec".into(),
                octets: 94_980_105,
            },
            acquittement: None,
        }
    }

    fn dos() -> DosFourni {
        DosFourni {
            texte: "Japon, juin 2019".into(),
            fond: "#1a1a1a".into(),
            encre: "#ffffff".into(),
        }
    }

    const ADRESSE: &str = "https://test.www.peecho.com/checkout/print/fr/x?token=jeton-de-page";

    fn page(fichier: QuelFichier, page: u32, ppi: u32) -> PageSousSeuil {
        PageSousSeuil { fichier, page, ppi }
    }

    /// L'acquittement (1.1-c) : des entiers et une date, rien d'autre ; rien
    /// sans case cochée quand il y a des pages ; rien du tout quand il n'y en
    /// a pas.
    #[test]
    fn l_acquittement_se_construit_des_pages_et_de_la_case() {
        // Le seuil du relais est le plancher du profil qu'il commande.
        let cp = crate::printer::PrinterProfile::par_id("peecho").unwrap();
        assert_eq!(cp.min_ppi, f64::from(SEUIL_PPI));
        let i = QuelFichier::Interieur;
        let c = QuelFichier::Couverture;
        let pages = vec![page(i, 5, 180), page(i, 13, 201), page(c, 1, 190)];
        let a = acquittement_pour(&pages, 250, true, "2026-10-20T14:03:12Z")
            .unwrap()
            .unwrap();
        assert_eq!(
            serde_json::to_string(&a).unwrap(),
            r#"{"version":1,"seuil_ppi":250,"coche_le":"2026-10-20T14:03:12Z","interieur":[[5,180],[13,201]],"couverture":[[1,190]]}"#
        );
        assert_eq!(
            acquittement_pour(&pages, 250, false, "x"),
            Err(Erreur::AcquittementManquant)
        );
        assert_eq!(acquittement_pour(&[], 250, false, "x"), Ok(None));
        assert_eq!(acquittement_pour(&[], 250, true, "x"), Ok(None));
        // Un album entier sous le plancher passe : le relais n'a pas de borne.
        let toutes: Vec<PageSousSeuil> = (1..=298).map(|p| page(i, p, 100)).collect();
        assert!(acquittement_pour(&toutes, 250, true, "x")
            .unwrap()
            .is_some());

        // Dans la demande : absent sans acquittement, compact avec.
        let mut d = demande();
        assert!(!serde_json::to_string(&d).unwrap().contains("acquittement"));
        d.acquittement = Some(a);
        let json = serde_json::to_string(&d).unwrap();
        assert!(json.contains(r#""acquittement":{"version":1"#), "{json}");
    }

    /// L'heure de la case, en UTC à la seconde, la forme exacte que le relais
    /// accepte.
    #[test]
    fn l_heure_de_l_acquittement_a_la_forme_du_relais() {
        let t = coche_le_maintenant();
        assert_eq!(t.len(), 20, "{t}");
        assert!(t.ends_with('Z') && t.as_bytes()[10] == b'T', "{t}");
    }

    #[test]
    fn l_adresse_du_relais_est_le_sandbox_en_debug_et_le_reel_compile_en_release() {
        // Sans `BOOKLIBRE_RELAIS_REEL`, la release ne porte rien : c'est ce qui
        // rend Commander inerte dans le bundle publié (décision 3). Le gate
        // tourne en debug, d'où `url_pour`.
        assert_eq!(url_pour(false, false, None), None);
        assert_eq!(mode_pour(false, false, None), None);
        // Avec, la release parle au relais réel, et à lui seul.
        assert_eq!(
            url_pour(false, false, Some("https://relais.exemple.fr")),
            Some("https://relais.exemple.fr")
        );
        assert_eq!(
            mode_pour(false, false, Some("https://relais.exemple.fr")),
            Some(Mode::Reel)
        );
        // Le debug reste au sandbox, variables posées ou non.
        for reel in [None, Some("https://relais.exemple.fr")] {
            for sandbox in [false, true] {
                assert_eq!(url_pour(true, sandbox, reel), Some(SANDBOX));
                assert_eq!(mode_pour(true, sandbox, reel), Some(Mode::Sandbox));
            }
        }
        assert_eq!(
            RELAIS_URL,
            url_pour(cfg!(debug_assertions), SANDBOX_EN_RELEASE, REEL)
        );
    }

    /// Une release branchée sur le sandbox : le produit final, optimisé et
    /// signé, qu'on teste de bout en bout à la carte de test. Ses intentions
    /// sont en mode sandbox, comme le relais les déclare : en mode réel elles
    /// sortiraient de la liste dès leur création (`Stock::vue`).
    #[test]
    fn une_release_peut_parler_au_sandbox_et_le_dit_en_mode_sandbox() {
        assert_eq!(url_pour(false, true, None), Some(SANDBOX));
        assert_eq!(mode_pour(false, true, None), Some(Mode::Sandbox));
        assert_eq!(sandbox_valide(None), Ok(false));
        assert_eq!(sandbox_valide(Some("1")), Ok(true));
        for refusee in ["", "0", "oui", "true", " 1", "11"] {
            assert!(
                sandbox_valide(Some(refusee)).is_err(),
                "{refusee:?} est acceptée"
            );
        }
        // Les deux à la fois : on ne sait plus à qui parle la release.
        assert!(relais_unique(true, Some("https://relais.exemple.fr")).is_err());
        assert!(relais_unique(true, None).is_ok());
        assert!(relais_unique(false, Some("https://relais.exemple.fr")).is_ok());
    }

    #[test]
    fn le_relais_reel_compile_est_https_et_un_hote_seul() {
        assert_eq!(reel_valide(None), Ok(None));
        assert_eq!(
            reel_valide(Some("https://relais.booklibre.fr")),
            Ok(Some("https://relais.booklibre.fr"))
        );
        assert_eq!(
            reel_valide(Some("https://relais-1.exemple")),
            Ok(Some("https://relais-1.exemple"))
        );
        for refusee in [
            "http://relais.booklibre.fr",
            "https://relais.booklibre.fr/",
            "https://relais.booklibre.fr/v1",
            "https://relais.booklibre.fr:8443",
            "https://moi:mdp@relais.booklibre.fr",
            "https://relais.booklibre.fr?x=1",
            "https://relais.booklibre.fr#x",
            "https://",
            "https://.booklibre.fr",
            "https://relais..booklibre.fr",
            "https://relais.booklibre.fr.",
            " https://relais.booklibre.fr",
            "relais.booklibre.fr",
        ] {
            assert!(
                reel_valide(Some(refusee)).is_err(),
                "{refusee:?} est acceptée"
            );
        }
    }

    #[test]
    fn abandonner_rend_les_reponses_de_la_route_et_une_erreur_pour_le_reste() {
        let t = Faux::new(&[
            (
                200,
                r#"{"etat": "abandonnee", "expire": "2026-12-24T14:05:00.000Z"}"#,
            ),
            (200, r#"{"etat": "abandonnee", "expire": null}"#),
            (409, r#"{"erreur": "avancee", "etat": "commandee"}"#),
            (404, r#"{"erreur": "introuvable"}"#),
        ]);
        let r = Relais {
            base: BASE,
            transport: &t,
        };
        let s = secret();
        assert_eq!(
            r.abandonner("abc", &s),
            Ok(Abandon::Fait {
                expire: Some("2026-12-24T14:05:00.000Z".into())
            })
        );
        assert_eq!(r.abandonner("abc", &s), Ok(Abandon::Fait { expire: None }));
        assert_eq!(
            r.abandonner("abc", &s),
            Ok(Abandon::Avancee("commandee".into()))
        );
        assert_eq!(r.abandonner("abc", &s), Ok(Abandon::Inconnue));
        let recu = t.recu.borrow();
        assert_eq!(recu[0].1, "https://relais.exemple/v1/checkouts/abc/abandon");
        assert_eq!(
            (recu[0].2.as_deref(), &recu[0].3),
            (Some(SECRET), &json!({}))
        );

        // Hors contrat : une erreur, jamais une variante qui permettrait
        // l'oubli.
        let hors = [
            (200, r#"{"etat": "page_ouverte"}"#),
            (200, r#"{"etat": 3}"#),
            (409, r#"{"erreur": "etat", "etat": "commandee"}"#),
            (409, r#"{"erreur": "avancee"}"#),
            (409, r#"{"erreur": "avancee", "etat": "payée <b>"}"#),
            (502, "<html>Bad gateway</html>"),
        ];
        for cas in hors {
            let t = Faux::new(&[cas]);
            let r = Relais {
                base: BASE,
                transport: &t,
            };
            assert!(r.abandonner("a", &s).is_err(), "{cas:?}");
        }
    }

    #[test]
    fn un_put_ne_recopie_que_les_entetes_permis() {
        let mut t: Televersement = serde_json::from_str(
            r#"{"url": "https://compte.r2.cloudflarestorage.com/depot/x?X-Amz-Signature=a",
                "entetes": {"Content-MD5": "J1lHtPmnlYKHgoufZHDT7A==", "content-type": "application/pdf",
                  "Host": "ailleurs.exemple", "Authorization": "Bearer vole", "Cookie": "a=b",
                  "Transfer-Encoding": "chunked", "Content-Length": "1", "X-Autre": "y"}}"#,
        )
        .unwrap();
        let d = demande();
        let mut f = Faux::new(&[]);
        f.etag = Some(format!("\"{}\"", d.fichier.md5));
        televerser(&f, &t, Path::new("/dossier"), &d.fichier, &|_| {}).unwrap();
        let recus: Vec<String> = f.puts.borrow()[0].1.keys().cloned().collect();
        assert_eq!(recus, ["content-md5", "content-type"]);

        for url in [
            "http://compte.r2.cloudflarestorage.com/depot/x",
            "https://exemple.fr/depot/x",
            "https://r2.cloudflarestorage.com/depot/x",
            "https://.r2.cloudflarestorage.com/depot/x",
            "https://x.r2.cloudflarestorage.com.exemple.fr/depot/x",
            "https://x.r2.cloudflarestorage.com:8443/depot/x",
            "https://moi:mdp@x.r2.cloudflarestorage.com/depot/x",
            "https://x.r2.cloudflarestorage.com@exemple.fr/depot/x",
            "file:///etc/passwd",
        ] {
            t.url = url.to_string();
            let f = Faux::new(&[]);
            let e = televerser(&f, &t, Path::new("/dossier"), &d.fichier, &|_| {}).unwrap_err();
            assert_eq!(
                e,
                Erreur::UrlDeDepot {
                    fichier: "album-print.pdf"
                },
                "{url}"
            );
            assert!(f.puts.borrow().is_empty(), "{url} a été envoyée");
        }
    }

    #[test]
    fn les_livres_viennent_du_relais_et_l_app_garde_ceux_qu_elle_sait_faire() {
        let t = Faux::new(&[
            (
                200,
                r#"{"mode": "sandbox", "livres": [
                  {"format":"carre-21","finition":"rigide","mm":[210,210],"pages":{"min":24,"max":300},"pays":["FR","DE"]},
                  {"format":"carre-21","finition":"souple-luxe","mm":[210,210],"pages":{"min":20,"max":300},"pays":["US"]},
                  {"format":"carre-21","finition":"cuir","mm":[210,210],"pages":{"min":20,"max":300},"pays":["FR"]},
                  {"format":"portrait-a4","finition":"a-plat","mm":[210,297],"pages":{"min":18,"max":122},"pays":["FR"]},
                  {"format":"carre-29","finition":"souple","mm":[294,294],"pages":{"min":24,"max":300},"pays":["FR"]},
                  {"format":"carre-29","finition":"rigide","mm":[294,294],"pages":{"min":24,"max":300},"pays":["FR"]}]}"#,
            ),
            (200, r#"{"mode": "sandbox", "livres": []}"#),
            (404, r#"{"erreur": "introuvable"}"#),
            (503, r#"{"erreur": "indisponible"}"#),
        ]);
        let r = Relais {
            base: BASE,
            transport: &t,
        };
        let l = r.livres().unwrap();
        assert_eq!(l.len(), 2);
        assert_eq!(
            (l[0].finition, l[1].finition),
            (Finition::Rigide, Finition::Rigide)
        );
        assert_eq!(l[0].pays, ["FR", "DE"]);
        assert_eq!(l[0].pages, Bornes { min: 24, max: 300 });
        assert_eq!(r.livres(), Ok(vec![]));
        assert_eq!(r.livres(), Ok(vec![]), "un relais ancien n'ouvre rien");
        assert!(r.livres().is_err());
        let recu = t.recu.borrow();
        assert_eq!(recu[0].1, "https://relais.exemple/v1/checkouts/countries");
        assert_eq!(recu[0].2, None);
    }

    #[test]
    fn un_prix_sans_ttc_reste_sans_ttc() {
        let t = Faux::new(&[
            (
                200,
                r#"{"prix_ttc_centimes":3415,"livre_ht_centimes":2337,"port_ht_centimes":900,"tva_pb":550,"devise":"EUR","indicatif":true}"#,
            ),
            (
                200,
                r#"{"prix_ttc_centimes":null,"livre_ht_centimes":2337,"port_ht_centimes":900,"tva_pb":null,"devise":"EUR","indicatif":true}"#,
            ),
        ]);
        let r = Relais {
            base: BASE,
            transport: &t,
        };
        let p = r
            .prix("carre-21", Finition::RigideLuxe, pages_du_pdf(48), "FR")
            .unwrap();
        assert_eq!((p.prix_ttc_centimes, p.tva_pb), (Some(3415), Some(550)));
        let p = r.prix("carre-21", Finition::Rigide, 50, "IT").unwrap();
        assert_eq!((p.prix_ttc_centimes, p.tva_pb), (None, None));
        assert_eq!((p.livre_ht_centimes, p.port_ht_centimes), (2337, 900));
        // Vers l'écran, l'absence reste un `null`, jamais un zéro.
        assert!(serde_json::to_value(&p).unwrap()["prix_ttc_centimes"].is_null());
        let recu = t.recu.borrow();
        assert_eq!(recu[0].1, "https://relais.exemple/v1/checkouts/prices");
        assert_eq!(
            recu[0].3,
            json!({"format": "carre-21", "finition": "rigide-luxe", "pages": 50, "pays": "FR"})
        );
    }

    #[test]
    fn les_pages_du_pdf_comptent_les_deux_faces_de_la_couverture() {
        assert_eq!(pages_du_pdf(48), 50);
        // La même conversion que le contrôle, pour chaque livre et ses bornes.
        for l in crate::livres::tous() {
            assert_eq!(l.profil.pages_fichier(22) as u32, pages_du_pdf(22));
            assert!(l.profil.pagination_ok(l.profil.pages_max));
        }
    }

    #[test]
    fn la_liste_d_attente_poste_les_quatre_champs_du_contrat_sans_bearer() {
        let t = Faux::new(&[(201, r#"{"ok": true}"#)]);
        Relais {
            base: BASE,
            transport: &t,
        }
        .liste_attente("a@b.fr", "DE", "fr")
        .unwrap();
        let r = t.recu.borrow();
        assert_eq!(
            (r[0].0.as_str(), r[0].1.as_str(), r[0].2.as_deref()),
            ("POST", "https://relais.exemple/v1/waitlist", None)
        );
        assert_eq!(
            r[0].3,
            json!({"email": "a@b.fr", "country": "DE", "lang": "fr", "source": "app"})
        );
    }

    #[test]
    fn les_refus_de_la_liste_d_attente_deviennent_un_mot_pour_l_ecran() {
        let cas: [(u16, &str, &str); 9] = [
            (400, r#"{"erreur": "email"}"#, "email"),
            (400, r#"{"erreur": "pays"}"#, "pays"),
            (400, r#"{"erreur": "pays_ouvert"}"#, "pays_ouvert"),
            (400, r#"{"erreur": "corps"}"#, "corps"),
            (400, r#"{"erreur": "inconnu"}"#, "reseau"),
            (429, "", "plus_tard"),
            (503, r#"{"erreur": "complet"}"#, "plus_tard"),
            (500, "<html>", "reseau"),
            (404, r#"{"erreur": "introuvable"}"#, "reseau"),
        ];
        for (statut, corps, attendu) in cas {
            let t = Faux::new(&[(statut, corps)]);
            let e = Relais {
                base: BASE,
                transport: &t,
            }
            .liste_attente("a@b.fr", "DE", "en")
            .unwrap_err();
            assert_eq!(code_d_attente(&e), attendu, "{statut} {corps}");
        }
        let e = Relais {
            base: BASE,
            transport: &Coupe,
        }
        .liste_attente("a@b.fr", "DE", "en")
        .unwrap_err();
        assert!(matches!(e, Erreur::Reseau(_)));
        assert_eq!(code_d_attente(&e), "reseau");
    }

    #[test]
    fn la_creation_envoie_la_liste_blanche_du_relais_et_rien_d_autre() {
        let t = Faux::new(&[(201, &creation())]);
        let i = Relais {
            base: "https://relais.exemple/",
            transport: &t,
        }
        .creer(&demande())
        .unwrap();
        assert_eq!(i.id, "zNRsXsjGDfnOhog10i579Q");
        assert_eq!(i.mode, Mode::Sandbox);
        let r = t.recu.borrow();
        assert_eq!(r[0].1, "https://relais.exemple/v1/checkouts");
        assert_eq!(r[0].2, None, "la création n'a pas encore de secret");
        // Exactement les clés du contrat : le relais refuse toute autre.
        assert_eq!(
            r[0].3,
            json!({
                "format": "carre-21", "finition": "rigide", "pages": 50, "pays": "FR",
                "langue": "fr", "md5": "275947b4f9a7958287828b9f6470d3ec", "octets": 94_980_105
            })
        );
    }

    #[test]
    fn le_secret_part_en_bearer_jamais_dans_l_url() {
        let ouverte = format!(
            r#"{{"etat":"page_ouverte","url":"{ADRESSE}","expire":"2026-12-24T14:05:00.000Z"}}"#
        );
        let t = Faux::new(&[
            (200, &ouverte),
            (
                200,
                r#"{"etat":"commandee","mode":"sandbox","expire":null,
                    "commandes":[{"etat":"PAID","fichier":"en_attente","payee_le":"2026-12-23T14:20:00.000Z"},
                                 {"etat":"CANCELLED","fichier":null,"payee_le":"2026-12-23T14:30:00.000Z"}]}"#,
            ),
        ]);
        let r = Relais {
            base: BASE,
            transport: &t,
        };
        let s = secret();
        assert_eq!(
            r.page("abc", &s, &dos(), false).unwrap(),
            Page::Ouverte {
                url: ADRESSE.into(),
                expire: "2026-12-24T14:05:00.000Z".into()
            }
        );
        let e = r.etat("abc", &s).unwrap();
        assert_eq!(e.etat, "commandee");
        assert_eq!(e.commandes[0].fichier.as_deref(), Some("en_attente"));
        assert_eq!(e.commandes[1].fichier, None);
        let recu = t.recu.borrow();
        assert_eq!(recu[0].1, "https://relais.exemple/v1/checkouts/abc/page");
        assert_eq!(recu[1].1, "https://relais.exemple/v1/checkouts/abc");
        for x in recu.iter() {
            assert_eq!(x.2.as_deref(), Some(SECRET));
            assert!(!x.1.contains(SECRET));
        }
        assert_eq!(
            recu[0].3,
            json!({"dos": {"texte": "Japon, juin 2019", "fond": "#1a1a1a", "encre": "#ffffff"},
                   "remplacer": false})
        );
    }

    #[test]
    fn la_page_distingue_deja_ouverte_et_fichier_des_autres_refus() {
        let t = Faux::new(&[
            (
                409,
                r#"{"erreur":"page_deja_ouverte","expire":"2026-12-24T14:05:00.000Z"}"#,
            ),
            (422, r#"{"erreur":"fichier","raison":"absent"}"#),
            (503, r#"{"erreur":"fichier","raison":"copie"}"#),
            (409, r#"{"erreur":"essais_epuises"}"#),
            (503, r#"{"erreur":"peecho_indisponible"}"#),
            (200, "<html>"),
        ]);
        let r = Relais {
            base: BASE,
            transport: &t,
        };
        let s = secret();
        let page = || r.page("a", &s, &dos(), true);
        assert_eq!(
            page(),
            Ok(Page::DejaOuverte {
                expire: Some("2026-12-24T14:05:00.000Z".into())
            })
        );
        assert_eq!(page(), Ok(Page::Fichier));
        assert_eq!(page().unwrap_err().code(), Some("depot_en_panne"));
        assert_eq!(page().unwrap_err().code(), Some("essais_epuises"));
        assert_eq!(page().unwrap_err().code(), Some("peecho_indisponible"));
        assert!(matches!(page(), Err(Erreur::Reponse(_))));
    }

    #[test]
    fn un_refus_devient_le_champ_erreur_du_relais_et_rien_d_autre() {
        let t = Faux::new(&[
            (400, r#"{"erreur": "livre_ferme", "detail": "autre chose"}"#),
            (502, "<html>Bad gateway</html>"),
        ]);
        let r = Relais {
            base: BASE,
            transport: &t,
        };
        assert_eq!(
            r.creer(&demande()).unwrap_err(),
            Erreur::Relais {
                statut: 400,
                erreur: "livre_ferme".into()
            }
        );
        assert_eq!(
            r.etat("a", &secret()).unwrap_err(),
            Erreur::Relais {
                statut: 502,
                erreur: "illisible".into()
            }
        );
        let coupe = Relais {
            base: BASE,
            transport: &Coupe,
        };
        assert!(matches!(coupe.livres(), Err(Erreur::Reseau(_))));
    }

    #[test]
    fn le_secret_ne_fuit_ni_par_debug_ni_par_une_erreur() {
        let s = secret();
        assert_eq!(format!("{s:?}"), "***");
        assert_eq!(s.to_string(), "***");
        let t = Faux::new(&[(201, &creation())]);
        let i = Relais {
            base: BASE,
            transport: &t,
        }
        .creer(&demande())
        .unwrap();
        let vu = format!("{i:?}");
        assert!(!vu.contains(SECRET), "{vu}");
        assert!(
            !vu.contains("X-Amz-Signature"),
            "l'URL de dépôt se tait aussi : {vu}"
        );

        // Le relais recopie le secret dans son refus, le transport dans son
        // message, un corps illisible le porte : aucune erreur ne le cite.
        let echo = format!(r#"{{"erreur": "{SECRET}"}}"#);
        let t = Faux::new(&[
            (400, &echo),
            (200, &format!("pas du json {SECRET}")),
            (200, &format!(r#"{{"url": "{ADRESSE}", "x": "{SECRET}"}}"#)),
            (200, &format!(r#"{{"id": "{SECRET}"}}"#)),
        ]);
        let r = Relais {
            base: BASE,
            transport: &t,
        };
        let mut erreurs = vec![
            r.etat("a", &s).unwrap_err(),
            r.etat("a", &s).unwrap_err(),
            r.page("a", &s, &dos(), false).unwrap_err(),
            r.creer(&demande()).unwrap_err(),
        ];
        let coupe = Relais {
            base: BASE,
            transport: &Coupe,
        };
        erreurs.push(coupe.etat("a", &s).unwrap_err());
        erreurs.push(coupe.page("a", &s, &dos(), false).unwrap_err());
        erreurs.push(
            televerser(
                &Coupe,
                &i.televersement,
                Path::new("/d"),
                &demande().fichier,
                &|_| {},
            )
            .unwrap_err(),
        );
        let ouverte = Page::Ouverte {
            url: ADRESSE.into(),
            expire: "x".into(),
        };
        assert!(!format!("{ouverte:?}").contains("jeton-de-page"));
        for e in &erreurs {
            for interdit in [SECRET, "X-Amz-Signature", "jeton-de-page"] {
                assert!(!format!("{e:?}").contains(interdit), "{e:?}");
                assert!(!e.to_string().contains(interdit), "{e}");
            }
        }
    }

    #[test]
    fn un_put_porte_les_entetes_rendus_et_sa_longueur_et_l_etag_est_compare() {
        let i: Commande = serde_json::from_str(&creation()).unwrap();
        let d = demande();
        let mut t = Faux::new(&[]);
        let poser = |t: &Faux| {
            televerser(
                t,
                &i.televersement,
                Path::new("/nulle/part"),
                &d.fichier,
                &|_| {},
            )
        };
        t.etag = Some("\"275947B4F9A7958287828B9F6470D3EC\"".into());
        poser(&t).unwrap();
        {
            let puts = t.puts.borrow();
            assert_eq!(puts[0].0, "album-print.pdf");
            assert_eq!(
                puts[0].1.get("content-md5").map(String::as_str),
                Some("J1lHtPmnlYKHgoufZHDT7A==")
            );
            // La longueur part une fois, posée par le transport.
            assert!(!puts[0].1.contains_key("content-length"));
            assert_eq!(puts[0].2, 94_980_105);
        }
        // Un autre ETag, aucun, ou celui d'un multipart : refusé.
        for etag in [
            Some("\"00000000000000000000000000000000\""),
            None,
            Some("\"275947b4f9a7958287828b9f6470d3ec-2\""),
        ] {
            t.etag = etag.map(str::to_string);
            assert!(matches!(poser(&t), Err(Erreur::Etag { .. })), "{etag:?}");
        }
        t.statut_put = 403;
        assert_eq!(
            poser(&t).unwrap_err(),
            Erreur::Depot {
                fichier: "album-print.pdf",
                statut: 403
            }
        );
    }

    #[test]
    fn le_fichier_declare_se_lit_du_dossier_prepare() {
        let dir =
            std::env::temp_dir().join(format!("booklibre-relais-demande-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        assert!(matches!(Fichier::du_dossier(&dir), Err(Erreur::Fichier(_))));
        std::fs::write(dir.join(LIVRAISON_INTERIEUR), b"abc").unwrap();
        // Le vecteur de la RFC 1321.
        assert_eq!(
            Fichier::du_dossier(&dir).unwrap(),
            Fichier {
                md5: "900150983cd24fb0d6963f7d28e17f72".into(),
                octets: 3
            }
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Le transport réel, contre un serveur local : le corps est le fichier,
    /// à l'octet, avec sa longueur annoncée (R2 refuse un PUT présigné sans
    /// elle) et l'en-tête signé ; l'ETag de la réponse est relu, et la
    /// progression finit sur le total.
    #[test]
    fn le_put_reel_annonce_sa_longueur_et_envoie_le_fichier_en_flux() {
        use std::io::{BufRead, BufReader, Read, Write};
        let dir = std::env::temp_dir().join(format!("booklibre-relais-put-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let chemin = dir.join(LIVRAISON_INTERIEUR);
        let contenu: Vec<u8> = (0..(3 * PAS_DE_PROGRESSION + 17))
            .map(|i| (i % 251) as u8)
            .collect();
        std::fs::write(&chemin, &contenu).unwrap();

        let ecoute = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = ecoute.local_addr().unwrap().port();
        let serveur = std::thread::spawn(move || {
            let (flux, _) = ecoute.accept().unwrap();
            let mut lecteur = BufReader::new(flux.try_clone().unwrap());
            let mut entetes = vec![];
            loop {
                let mut l = String::new();
                lecteur.read_line(&mut l).unwrap();
                if l == "\r\n" {
                    break;
                }
                entetes.push(l.trim_end().to_string());
            }
            let longueur: usize = entetes
                .iter()
                .find_map(|l| {
                    l.to_ascii_lowercase()
                        .strip_prefix("content-length: ")
                        .map(|v| v.parse().unwrap())
                })
                .expect("Content-Length");
            let mut corps = vec![0u8; longueur];
            lecteur.read_exact(&mut corps).unwrap();
            let mut flux = flux;
            write!(flux, "HTTP/1.1 200 OK\r\nETag: \"cafe\"\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").unwrap();
            (entetes, corps)
        });

        let mut entetes = BTreeMap::new();
        entetes.insert(
            "content-md5".to_string(),
            "J1lHtPmnlYKHgoufZHDT7A==".to_string(),
        );
        let url = format!("http://127.0.0.1:{port}/depot/x");
        let envoi = Envoi {
            url: &url,
            entetes: &entetes,
            chemin: &chemin,
            octets: contenu.len() as u64,
        };
        let vu = RefCell::new(vec![]);
        let (statut, etag) = Reseau::default()
            .put_fichier(&envoi, &|n| vu.borrow_mut().push(n))
            .unwrap();
        let (recu, corps) = serveur.join().unwrap();
        assert_eq!((statut, etag.as_deref()), (200, Some("\"cafe\"")));
        assert!(recu[0].starts_with("PUT /depot/x "), "{recu:?}");
        assert!(
            recu.iter()
                .any(|l| l.eq_ignore_ascii_case(&format!("content-length: {}", contenu.len()))),
            "{recu:?}"
        );
        assert!(
            recu.iter()
                .any(|l| l.eq_ignore_ascii_case("content-md5: J1lHtPmnlYKHgoufZHDT7A==")),
            "{recu:?}"
        );
        assert!(
            !recu
                .iter()
                .any(|l| l.to_ascii_lowercase().starts_with("transfer-encoding")),
            "{recu:?}"
        );
        assert_eq!(corps, contenu);
        let vu = vu.into_inner();
        assert_eq!(vu.last(), Some(&(contenu.len() as u64)));
        assert!(vu.len() >= 3, "une progression par mébioctet : {vu:?}");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Le transport réel pose ce que la route `/abandon` exige, comme toute
    /// route POST du relais : `Content-Type: application/json` (415 sinon),
    /// le corps `{}` (tout autre champ est un 400), et le secret en bearer.
    #[test]
    fn l_abandon_reel_part_en_json_avec_un_corps_vide_et_le_bearer() {
        use std::io::{BufRead, BufReader, Read, Write};
        let ecoute = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = ecoute.local_addr().unwrap().port();
        let serveur = std::thread::spawn(move || {
            let (flux, _) = ecoute.accept().unwrap();
            let mut lecteur = BufReader::new(flux.try_clone().unwrap());
            let mut entetes = vec![];
            loop {
                let mut l = String::new();
                lecteur.read_line(&mut l).unwrap();
                if l == "\r\n" {
                    break;
                }
                entetes.push(l.trim_end().to_string());
            }
            let longueur: usize = entetes
                .iter()
                .find_map(|l| {
                    l.to_ascii_lowercase()
                        .strip_prefix("content-length: ")
                        .map(|v| v.parse().unwrap())
                })
                .unwrap_or(0);
            let mut corps = vec![0u8; longueur];
            lecteur.read_exact(&mut corps).unwrap();
            let reponse = r#"{"etat":"abandonnee","expire":null}"#;
            let mut flux = flux;
            write!(
                flux,
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reponse}",
                reponse.len()
            )
            .unwrap();
            (entetes, String::from_utf8(corps).unwrap())
        });
        let base = format!("http://127.0.0.1:{port}");
        let reseau = Reseau::default();
        let rendu = Relais {
            base: &base,
            transport: &reseau,
        }
        .abandonner("abc", &secret());
        let (recu, corps) = serveur.join().unwrap();
        assert_eq!(rendu, Ok(Abandon::Fait { expire: None }));
        assert!(
            recu[0].starts_with("POST /v1/checkouts/abc/abandon "),
            "{recu:?}"
        );
        assert!(
            recu.iter()
                .any(|l| l.eq_ignore_ascii_case("content-type: application/json")),
            "{recu:?}"
        );
        assert!(
            recu.iter()
                .any(|l| l == &format!("authorization: Bearer {SECRET}")
                    || l == &format!("Authorization: Bearer {SECRET}")),
            "{recu:?}"
        );
        assert_eq!(corps, "{}");
    }

    /// Le banc du sandbox, à la main : les deux lectures seules, livres ouverts
    /// et prix. Il ne crée rien, et ne doit pas en venir à le faire.
    #[test]
    #[ignore]
    fn banc_relais_sandbox() {
        let reseau = Reseau::default();
        let r = Relais {
            base: SANDBOX,
            transport: &reseau,
        };
        let livres = r.livres().unwrap();
        println!("{livres:#?}");
        for l in &livres {
            for pays in &l.pays {
                println!(
                    "{pays} {:?}",
                    r.prix(&l.format, l.finition, l.pages.min, pays)
                );
            }
        }
    }
}
