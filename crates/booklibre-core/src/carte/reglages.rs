//! Les réglages du dessin d'une carte (C-s3a) et **le seul chemin du rendu** :
//! [`rendre`].
//!
//! [`ReglagesCarte`] est ce que `Contenu::Carte` porte : sérialisable, additif
//! (un réglage par défaut ne s'écrit pas, `{}` est la carte d'avant), et son
//! [`Default`] est le comportement d'avant C-s3. Les lieux ajoutés, déplacés et
//! habillés (K1) sont ce que garde le schéma 9.
//!
//! [`rendre`] est ce que le PDF (`pdf::carte_op`) et l'écran (`--dump-cartes`,
//! commande `cartes`, `carte.ts`) lisent, l'un comme l'autre : itinéraire,
//! réglages, page, et un seul [`Dessin`] qui porte déjà ses encres.

use super::epingles::{Autour, Forme, Reglages as ReglagesEpingles};
use super::geometrie::envelopper;
use super::itineraire::Lieu;
use super::{dessiner_cadre, habillage, Dessin, Erreur, Itineraire, Niveau, Palette, Role, Style};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

/// Le diamètre d'une épingle par défaut, en mm à l'impression (C-s2).
pub const TAILLE_MM: f64 = 6.0;
/// Les bornes d'une taille d'épingle : un fichier réparé à la main ne fait
/// jamais une épingle invisible ni une épingle qui mange la carte.
pub const TAILLE_MIN_MM: f64 = 2.0;
pub const TAILLE_MAX_MM: f64 = 20.0;

/// Une taille d'épingle dans ses bornes ; `None` si ce n'est pas un nombre.
pub(super) fn borner_taille(mm: f64) -> Option<f64> {
    mm.is_finite()
        .then(|| mm.clamp(TAILLE_MIN_MM, TAILLE_MAX_MM))
}

fn taille_par_defaut() -> f64 {
    TAILLE_MM
}
fn est_taille_par_defaut(v: &f64) -> bool {
    *v == TAILLE_MM
}
fn vrai() -> bool {
    true
}
fn est_vrai(b: &bool) -> bool {
    *b
}
fn est_faux(b: &bool) -> bool {
    !*b
}
fn est_par_defaut<T: Default + PartialEq>(v: &T) -> bool {
    *v == T::default()
}

/// D'où vient le fond de la carte (K2).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FondDeCarte {
    /// Natural Earth, dans l'app.
    #[default]
    Embarque,
    /// OpenStreetMap et le relief, téléchargés dans le dossier de l'album
    /// ([`super::releve`]). Le fichier absent, le fond embarqué, avec la raison.
    Detaille,
}

/// Les réglages d'une carte. `Default` : la carte d'avant C-s3.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReglagesCarte {
    #[serde(default, skip_serializing_if = "est_par_defaut")]
    pub palette: Palette,
    /// La forme des épingles d'une carte des photos (une carte de voyage garde
    /// ses repères).
    #[serde(default, skip_serializing_if = "est_par_defaut")]
    pub forme: Forme,
    /// Le diamètre de la tête, en mm à l'impression, borné à
    /// [`TAILLE_MIN_MM`]..[`TAILLE_MAX_MM`] au rendu.
    #[serde(
        default = "taille_par_defaut",
        skip_serializing_if = "est_taille_par_defaut"
    )]
    pub taille_mm: f64,
    /// `#rrggbb`, pour les épingles, le tracé, le vol et les repères ; absente,
    /// celle de la palette. Illisible, ignorée.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub couleur_epingle: Option<String>,
    /// Les noms des lieux.
    #[serde(default = "vrai", skip_serializing_if = "est_vrai")]
    pub noms: bool,
    /// Relier les lieux (D6) ; absent, l'itinéraire décide (un voyage est
    /// relié, des photos ne le sont pas).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relier: Option<bool>,
    /// Le cadrage manuel ; absent, le cadrage automatique.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cadrage: Option<Cadrage>,
    /// Ce que l'auteur a fait d'un lieu, par son identifiant stable
    /// (`itineraire::Lieu::id`).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub lieux: BTreeMap<String, ReglageLieu>,
    /// Les lieux que l'auteur a ajoutés (K1), dans l'ordre où il les a posés.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ajoutes: Vec<LieuAjoute>,
    /// L'ordre des lieux, par leur identifiant (K1) : il porte la numérotation
    /// et le trajet. Vide, celui des photos, puis les lieux ajoutés. Un lieu
    /// qu'il ne nomme pas suit celui qui le précède naturellement.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ordre: Vec<String>,
    /// Le titre et le sous-titre, écrits dans un coin de la carte (K1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub titre: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sous_titre: Option<String>,
    /// Un cadre à deux filets (K1).
    #[serde(default, skip_serializing_if = "est_faux")]
    pub cadre: bool,
    /// L'échelle graphique (K1) ; jamais sur une carte du monde, où un
    /// kilomètre n'a pas la même longueur partout.
    #[serde(default, skip_serializing_if = "est_faux")]
    pub echelle: bool,
    /// Le dessin du trajet (K1).
    #[serde(default, skip_serializing_if = "est_par_defaut")]
    pub trajet: ReglageTrajet,
    /// Le fond (K2).
    #[serde(default, skip_serializing_if = "est_par_defaut")]
    pub fond: FondDeCarte,
    /// Ce que le fond détaillé montre (K3) ; sans effet sur l'embarqué.
    #[serde(default = "vrai", skip_serializing_if = "est_vrai")]
    pub relief: bool,
    #[serde(default = "vrai", skip_serializing_if = "est_vrai")]
    pub routes: bool,
    /// Les noms des villes et des mers.
    #[serde(default = "vrai", skip_serializing_if = "est_vrai")]
    pub villes: bool,
    #[serde(default = "vrai", skip_serializing_if = "est_vrai")]
    pub sommets: bool,
    /// La langue des noms du fond : celle de l'écran quand il a été choisi. Un
    /// album ne note pas la sienne ([`crate::langue`]).
    #[serde(default, skip_serializing_if = "est_par_defaut")]
    pub langue_fond: crate::langue::Langue,
}

impl Default for ReglagesCarte {
    fn default() -> Self {
        ReglagesCarte {
            palette: Palette::Papier,
            forme: Forme::Goutte,
            taille_mm: TAILLE_MM,
            couleur_epingle: None,
            noms: true,
            relier: None,
            cadrage: None,
            lieux: BTreeMap::new(),
            ajoutes: Vec::new(),
            ordre: Vec::new(),
            titre: None,
            sous_titre: None,
            cadre: false,
            echelle: false,
            trajet: ReglageTrajet::default(),
            fond: FondDeCarte::Embarque,
            relief: true,
            routes: true,
            villes: true,
            sommets: true,
            langue_fond: Default::default(),
        }
    }
}

/// Une position donnée à la main, en degrés.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Position {
    pub lat: f64,
    pub lon: f64,
}

/// Un lieu ajouté à la carte par l'auteur (K1). Son identifiant commence par
/// [`PREFIXE_AJOUT`] ; ses réglages (nom, forme, note, position déplacée)
/// vivent dans [`ReglagesCarte::lieux`], comme ceux d'un lieu des photos.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LieuAjoute {
    pub id: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub nom: String,
    pub lat: f64,
    pub lon: f64,
}

/// Ce qui distingue l'identifiant d'un lieu ajouté (`ajout:3`).
pub const PREFIXE_AJOUT: &str = "ajout:";

/// Le côté d'une épingle où son étiquette se pose ; absent, le moteur choisit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Cote {
    Droite,
    Gauche,
    Dessus,
    Dessous,
}

/// L'épaisseur d'un trajet réglé, en mm à l'impression : ses bornes.
pub const EPAISSEUR_MIN_MM: f64 = 0.1;
pub const EPAISSEUR_MAX_MM: f64 = 3.0;

/// Le dessin du trajet (K1). `Default` : droit, plein au sol et pointillé en
/// vol, à l'encre des épingles.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ReglageTrajet {
    /// Chaque ligne droite entre deux lieux devient un arc. Un vol en est déjà
    /// un, et le relevé d'un traceur garde sa route.
    #[serde(default, skip_serializing_if = "est_faux")]
    pub courbe: bool,
    /// Pointillé partout, ou plein partout ; absent, plein au sol et pointillé
    /// en vol.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pointille: Option<bool>,
    /// `#rrggbb` ; absente ou illisible, celle des épingles.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub couleur: Option<String>,
    /// En mm à l'impression, bornée au rendu ; absente, celle du dessin.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub epaisseur_mm: Option<f64>,
}

impl ReglageTrajet {
    /// Le trait du trajet sur ce dessin : pointillé, couleur, épaisseur.
    fn regler(&self, mut d: Dessin, largeur_mm: f64) -> Dessin {
        let k = largeur_mm / d.viewbox[2];
        let choisie = self.couleur.as_deref().and_then(crate::couleur::parse);
        for c in &mut d.calques {
            if !matches!(c.role, Role::Trace | Role::Vol) {
                continue;
            }
            if let Style::Tracer {
                epaisseur_mm,
                pointille,
            } = &mut c.style
            {
                if let Some(e) = self.epaisseur_mm.filter(|e| e.is_finite()) {
                    *epaisseur_mm = e.clamp(EPAISSEUR_MIN_MM, EPAISSEUR_MAX_MM) / k;
                }
                // Le pointillé du vol, à l'échelle de l'épaisseur.
                let tirets = [3.0 * *epaisseur_mm, 2.25 * *epaisseur_mm];
                *pointille = match self.pointille {
                    Some(oui) => oui.then_some(tirets),
                    None if self.epaisseur_mm.is_some() => pointille.map(|_| tirets),
                    None => *pointille,
                };
            }
            if let Some(rgb) = choisie {
                c.encre = super::palette::hex(rgb);
                c.encre_choisie = true;
            }
        }
        d
    }
}

/// Un cadrage à la main : un centre, et la moitié du plus grand côté de la
/// carte, en kilomètres au centre.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Cadrage {
    pub lat: f64,
    pub lon: f64,
    pub demi_km: f64,
}

impl Cadrage {
    /// Le niveau que ce cadrage dessine, par la diagonale d'un carré de ce
    /// côté : les seuils de [`super::dessiner`].
    pub fn niveau(&self) -> Niveau {
        let diagonale = 2.0 * self.demi_km * std::f64::consts::SQRT_2;
        if diagonale < super::VILLE_KM {
            Niveau::Ville
        } else if diagonale < super::REGION_KM {
            Niveau::Region
        } else {
            Niveau::Monde
        }
    }
}

/// Ce que l'auteur a fait d'un lieu.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ReglageLieu {
    /// Masqué : ni épingle, ni nom, ni place dans le cadrage automatique (le
    /// domicile ne se montre pas).
    #[serde(default, skip_serializing_if = "est_faux")]
    pub masque: bool,
    /// Le nom affiché à la place de celui de GeoNames ; vide ou absent, celui
    /// de GeoNames.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nom: Option<String>,
    /// Sa place sur la carte quand l'auteur l'a déplacé (K1) ; absente, celle
    /// de ses photos (ou celle où il a été ajouté).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<Position>,
    /// La forme, la couleur et la taille de son épingle ; absentes, celles de
    /// la carte.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub forme: Option<Forme>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub couleur: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub taille_mm: Option<f64>,
    /// Une note, sous le nom.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// Le côté de l'étiquette ; absent, le moteur choisit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cote: Option<Cote>,
}

impl ReglageLieu {
    /// L'auteur a placé ou habillé ce lieu (K1) : il garde son épingle à lui, au
    /// lieu de se fondre dans un groupe où sa forme, sa couleur et sa note se
    /// perdraient. Renommer ne suffit pas : un groupe porte déjà un nom.
    pub(super) fn est_habille(&self) -> bool {
        self.position.is_some()
            || self.forme.is_some()
            || self.couleur.is_some()
            || self.taille_mm.is_some()
            || self.note.is_some()
            || self.cote.is_some()
    }
}

/// Ce que la page dit au dessin : la largeur de la boîte, l'accent de l'album
/// (sa couleur de couverture, pour la palette Thème) et la mesure d'un texte
/// dans sa police, en mm.
pub struct Page<'a> {
    pub largeur_mm: f64,
    pub accent: Option<[f64; 3]>,
    pub mesure: &'a dyn Fn(&str, f64) -> f64,
    /// Où sont les fonds détaillés de l'album ; `None`, il n'y en a pas.
    pub fonds: Option<&'a std::path::Path>,
}

impl ReglagesCarte {
    /// Rien n'est réglé : `{}`, la carte d'avant C-s3, et ce qui ne s'écrit
    /// pas dans `album.json`.
    pub fn est_defaut(&self) -> bool {
        *self == ReglagesCarte::default()
    }

    /// La forme qu'un geste écrit (C-s4), la même que `edits.ts::normaliserReglages` :
    /// un texte vide ou fait de blancs n'en est pas un ; un lieu sans réglage
    /// disparaît de la table ; un lieu ajouté est unique, et ce qui le nommait
    /// (réglages, ordre) part avec lui. Le reste s'écrit déjà sans ses défauts.
    pub fn normalise(mut self) -> Self {
        let dit = |t: &mut Option<String>| {
            if t.as_deref()
                .is_some_and(|n| crate::edition::trim_js(n).is_empty())
            {
                *t = None;
            }
        };
        dit(&mut self.titre);
        dit(&mut self.sous_titre);
        let mut vus = BTreeSet::new();
        self.ajoutes
            .retain(|a| a.id.starts_with(PREFIXE_AJOUT) && vus.insert(a.id.clone()));
        let existe = |id: &str| !id.starts_with(PREFIXE_AJOUT) || vus.contains(id);
        let mut ranges = BTreeSet::new();
        self.ordre
            .retain(|id| existe(id) && ranges.insert(id.clone()));
        for r in self.lieux.values_mut() {
            dit(&mut r.nom);
            dit(&mut r.note);
        }
        self.lieux
            .retain(|id, r| existe(id) && *r != ReglageLieu::default());
        self
    }

    /// Ajoute un lieu, sous le premier numéro libre au-delà des siens. Rend son
    /// identifiant. Miroir de `edits.ts::ajouterLieu`.
    pub fn ajouter(&mut self, nom: &str, p: Position) -> String {
        // Neuf chiffres au plus : au-delà, ce n'est pas un numéro d'ici.
        let numero = |id: &str| {
            let n = id.strip_prefix(PREFIXE_AJOUT)?;
            (n.len() <= 9 && n.bytes().all(|b| b.is_ascii_digit()))
                .then(|| n.parse::<u32>().ok())
                .flatten()
        };
        let max = self.ajoutes.iter().filter_map(|a| numero(&a.id)).max();
        let id = format!("{PREFIXE_AJOUT}{}", max.unwrap_or(0) + 1);
        self.ajoutes.push(LieuAjoute {
            id: id.clone(),
            nom: crate::edition::trim_js(nom).to_string(),
            lat: p.lat,
            lon: p.lon,
        });
        id
    }

    /// Les lieux ajoutés qu'une carte de cet itinéraire porte : des photos
    /// seulement (un voyage garde ses étapes), à une position qui existe, sous
    /// un identifiant à eux.
    pub(super) fn lieux_ajoutes<'a>(
        &'a self,
        it: &Itineraire,
    ) -> impl Iterator<Item = &'a LieuAjoute> {
        let des_photos = it.des_photos;
        self.ajoutes.iter().enumerate().filter_map(move |(i, a)| {
            (des_photos
                && a.id.starts_with(PREFIXE_AJOUT)
                && a.lat.is_finite()
                && a.lon.is_finite()
                && !self.ajoutes[..i].iter().any(|b| b.id == a.id))
            .then_some(a)
        })
    }

    /// Les lieux de la carte dans son ordre, masqués compris : ceux de
    /// l'itinéraire, puis les lieux ajoutés, à leur place réglée (K1). Une carte
    /// de voyage garde ceux de sa plage tels quels.
    pub(super) fn lieux_de<'a>(&self, it: &'a Itineraire, plage: &Range<usize>) -> Cow<'a, [Lieu]> {
        let fin = plage.end.min(it.lieux.len());
        let base = &it.lieux[plage.start.min(fin)..fin];
        let deplace = |id: &str| {
            self.lieux
                .get(id)
                .and_then(|r| r.position)
                .filter(|p| p.lat.is_finite() && p.lon.is_finite())
        };
        let ajoute = self.lieux_ajoutes(it).next().is_some();
        if !it.des_photos
            || !(ajoute || !self.ordre.is_empty() || base.iter().any(|l| deplace(&l.id).is_some()))
        {
            return Cow::Borrowed(base);
        }
        let mut lieux = base.to_vec();
        lieux.extend(self.lieux_ajoutes(it).map(|a| Lieu {
            id: a.id.clone(),
            nom: a.nom.clone(),
            lat: a.lat,
            lon: a.lon,
            photos: 0,
            debut: Default::default(),
            fin: None,
        }));
        for l in &mut lieux {
            if let Some(p) = deplace(&l.id) {
                (l.lat, l.lon) = (p.lat, p.lon);
            }
            l.lat = l.lat.clamp(-90.0, 90.0);
            l.lon = envelopper(l.lon);
        }
        // Le rang d'un lieu nommé par l'ordre, sinon celui du lieu nommé qui le
        // précède ; à rang égal, l'ordre naturel (le tri est stable).
        let mut dernier = 0;
        let mut rangs: Vec<(usize, Lieu)> = lieux
            .into_iter()
            .map(|l| {
                if let Some(i) = self.ordre.iter().position(|id| *id == l.id) {
                    dernier = i + 1;
                }
                (dernier, l)
            })
            .collect();
        rangs.sort_by_key(|(r, _)| *r);
        Cow::Owned(rangs.into_iter().map(|(_, l)| l).collect())
    }

    /// La carte porte un réglage que K1 a apporté. Les autres gardent leur
    /// dessin à l'octet : ce que K1 corrige du dessin ne vaut que pour elle.
    pub(super) fn est_modifiee(&self) -> bool {
        !self.ajoutes.is_empty()
            || !self.ordre.is_empty()
            || self.titre.is_some()
            || self.sous_titre.is_some()
            || self.cadre
            || self.echelle
            || self.trajet != ReglageTrajet::default()
            || self.lieux.values().any(ReglageLieu::est_habille)
    }

    /// Les réglages des épingles que ceux-ci donnent.
    pub fn epingles(&self) -> ReglagesEpingles {
        ReglagesEpingles {
            forme: self.forme,
            diametre_mm: borner_taille(self.taille_mm).unwrap_or(TAILLE_MM),
            noms: self.noms,
            ..Default::default()
        }
    }

    /// L'itinéraire et la plage tels que les réglages les veulent : relié ou
    /// non, lieux renommés, lieux masqués retirés (les trajets d'un voyage qui
    /// touchent un lieu masqué partent avec lui ; sa trace reste). Sans rien à
    /// changer, l'itinéraire d'entrée lui-même : une carte sans réglage est
    /// celle d'avant.
    pub fn appliquer<'a>(
        &self,
        it: &'a Itineraire,
        plage: Range<usize>,
    ) -> (Cow<'a, Itineraire>, Range<usize>) {
        let renomme = |id: &str| {
            self.lieux
                .get(id)
                .and_then(|r| r.nom.as_deref())
                .map(str::trim)
                .filter(|n| !n.is_empty())
        };
        let masque = |id: &str| self.lieux.get(id).is_some_and(|r| r.masque);
        let remanies = match self.lieux_de(it, &plage) {
            Cow::Owned(l) => Some(l),
            Cow::Borrowed(_) => None,
        };
        let a_changer = self.relier.is_some_and(|r| r != it.relie)
            || self.trajet.courbe
            || remanies.is_some()
            || it
                .lieux
                .iter()
                .any(|l| masque(&l.id) || renomme(&l.id).is_some());
        if !a_changer {
            return (Cow::Borrowed(it), plage);
        }
        let mut sortie = it.clone();
        if let Some(r) = self.relier {
            sortie.relie = r;
        }
        sortie.courbe = self.trajet.courbe;
        // Les lieux que l'auteur a remaniés (des photos : ni trajet, ni trace).
        let (base, plage) = match remanies {
            Some(l) => {
                sortie.remanie = true;
                let n = l.len();
                (Cow::Owned(l), 0..n)
            }
            None => (Cow::Borrowed(&it.lieux[..]), plage),
        };
        // Le nouveau rang de chaque lieu, `None` s'il est masqué.
        let mut rangs = Vec::with_capacity(base.len());
        let mut n = 0;
        for l in base.iter() {
            if masque(&l.id) {
                rangs.push(None);
            } else {
                rangs.push(Some(n));
                n += 1;
            }
        }
        let avant = |i: usize| rangs[..i.min(rangs.len())].iter().flatten().count();
        let plage = avant(plage.start)..avant(plage.end);
        sortie.lieux = base
            .iter()
            .filter(|l| !masque(&l.id))
            .cloned()
            .map(|mut l| {
                if let Some(nom) = renomme(&l.id) {
                    l.nom = nom.to_string();
                }
                l
            })
            .collect();
        let remap = |i: Option<usize>| -> Result<Option<usize>, ()> {
            match i {
                None => Ok(None),
                Some(i) => match rangs.get(i) {
                    Some(Some(j)) => Ok(Some(*j)),
                    Some(None) => Err(()),
                    None => Ok(Some(i)),
                },
            }
        };
        sortie.trajets = it
            .trajets
            .iter()
            .filter_map(|t| {
                let (de, a) = (remap(t.de).ok()?, remap(t.a).ok()?);
                Some(crate::voyage::Segment { de, a, ..t.clone() })
            })
            .collect();
        (Cow::Owned(sortie), plage)
    }
}

/// **Le dessin d'une carte, pour le PDF comme pour l'écran.** Réglages
/// appliqués à l'itinéraire, cadrage, épingles (photos) ou repères (voyage),
/// puis la palette. Réglages par défaut et palette Papier : le dessin d'avant
/// C-s3, à l'octet.
pub fn rendre(
    it: &Itineraire,
    plage: Range<usize>,
    r: &ReglagesCarte,
    page: &Page,
) -> Result<Dessin, Erreur> {
    let (it, plage) = r.appliquer(it, plage);
    let detaille = r.fond == FondDeCarte::Detaille;
    let d = dessiner_cadre(&it, plage, r.cadrage.as_ref(), detaille)?;
    let (d, fond) = if detaille {
        super::detail::poser(d, r, page)
    } else {
        (d, None)
    };
    let d = r.trajet.regler(d, page.largeur_mm);
    let d = if it.des_photos {
        let epingles = r.epingles();
        let boites = super::epingles::boites(&d, &it, page.largeur_mm, &epingles, &r.lieux);
        let d = if r.est_modifiee() {
            super::epingles::trajet_sous_les_pointes(d, &it, &epingles, &r.lieux)
        } else {
            d
        };
        let (d, reserve) = habillage::poser(d, r, page, &boites);
        d.avec_epingles_reglees(
            &it,
            page.largeur_mm,
            &epingles,
            &Autour {
                lieux: &r.lieux,
                reserve: &reserve,
                marge_mm: if r.cadre {
                    habillage::MARGE_CADRE_MM
                } else {
                    0.0
                },
                evite_trajet: r.est_modifiee(),
            },
            page.mesure,
        )
    } else {
        let k = page.largeur_mm / d.viewbox[2];
        let rayon = super::REPERE_RAYON_MM * k;
        let boites: Vec<_> = d
            .reperes
            .iter()
            .map(|p| {
                let (x, y) = (p.x * k, p.y * k);
                (x - rayon, y - rayon, x + rayon, y + rayon)
            })
            .collect();
        habillage::poser(d, r, page, &boites).0.pour_le_rendu()
    };
    let d = match &fond {
        Some(f) => super::noms::poser(d, &f.noms, &f.encres, r, page),
        None => d,
    };
    let encres = r
        .palette
        .encres(page.accent)
        .avec_epingle(r.couleur_epingle.as_deref());
    Ok(d.peindre(&encres))
}

#[cfg(test)]
mod tests;
