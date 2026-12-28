//! Les réglages du dessin d'une carte (C-s3a) et **le seul chemin du rendu** :
//! [`rendre`].
//!
//! [`ReglagesCarte`] est ce que `Contenu::Carte` portera (C-s3b) : sérialisable,
//! additif (un réglage par défaut ne s'écrit pas, `{}` est la carte d'avant),
//! et son [`Default`] est le comportement d'avant C-s3. Rien ici ne touche
//! `album.json` : le schéma n'a pas bougé.
//!
//! [`rendre`] est ce que le PDF (`pdf::carte_op`) et l'écran (`--dump-cartes`,
//! commande `cartes`, `carte.ts`) lisent, l'un comme l'autre : itinéraire,
//! réglages, page, et un seul [`Dessin`] qui porte déjà ses encres.

use super::epingles::{Forme, Reglages as ReglagesEpingles};
use super::{dessiner_cadre, Dessin, Erreur, Itineraire, Niveau, Palette};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::BTreeMap;
use std::ops::Range;

/// Le diamètre d'une épingle par défaut, en mm à l'impression (C-s2).
pub const TAILLE_MM: f64 = 6.0;
/// Les bornes d'une taille d'épingle : un fichier réparé à la main ne fait
/// jamais une épingle invisible ni une épingle qui mange la carte.
pub const TAILLE_MIN_MM: f64 = 2.0;
pub const TAILLE_MAX_MM: f64 = 20.0;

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
        }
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
}

/// Ce que la page dit au dessin : la largeur de la boîte, l'accent de l'album
/// (sa couleur de couverture, pour la palette Thème) et la mesure d'un texte
/// dans sa police, en mm.
pub struct Page<'a> {
    pub largeur_mm: f64,
    pub accent: Option<[f64; 3]>,
    pub mesure: &'a dyn Fn(&str, f64) -> f64,
}

impl ReglagesCarte {
    /// Rien n'est réglé : `{}`, la carte d'avant C-s3, et ce qui ne s'écrit
    /// pas dans `album.json`.
    pub fn est_defaut(&self) -> bool {
        *self == ReglagesCarte::default()
    }

    /// La forme qu'un geste écrit (C-s4), la même que `edits.ts::normaliserReglages` :
    /// un lieu sans réglage (ni masqué, ni renommé) disparaît de la table, un
    /// nom vide ou fait de blancs n'en est pas un. Le reste s'écrit déjà sans
    /// ses défauts.
    pub fn normalise(mut self) -> Self {
        for r in self.lieux.values_mut() {
            if r.nom
                .as_deref()
                .is_some_and(|n| crate::edition::trim_js(n).is_empty())
            {
                r.nom = None;
            }
        }
        self.lieux.retain(|_, r| r.masque || r.nom.is_some());
        self
    }

    /// Les réglages des épingles que ceux-ci donnent.
    pub fn epingles(&self) -> ReglagesEpingles {
        ReglagesEpingles {
            forme: self.forme,
            diametre_mm: if self.taille_mm.is_finite() {
                self.taille_mm.clamp(TAILLE_MIN_MM, TAILLE_MAX_MM)
            } else {
                TAILLE_MM
            },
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
        let a_changer = self.relier.is_some_and(|r| r != it.relie)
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
        // Le nouveau rang de chaque lieu, `None` s'il est masqué.
        let mut rangs = Vec::with_capacity(it.lieux.len());
        let mut n = 0;
        for l in &it.lieux {
            if masque(&l.id) {
                rangs.push(None);
            } else {
                rangs.push(Some(n));
                n += 1;
            }
        }
        let avant = |i: usize| rangs[..i.min(rangs.len())].iter().flatten().count();
        let plage = avant(plage.start)..avant(plage.end);
        sortie.lieux = it
            .lieux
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
    let d = dessiner_cadre(&it, plage, r.cadrage.as_ref())?;
    let d = if it.des_photos {
        d.avec_epingles(&it, page.largeur_mm, &r.epingles(), page.mesure)
    } else {
        d.pour_le_rendu()
    };
    let encres = r
        .palette
        .encres(page.accent)
        .avec_epingle(r.couleur_epingle.as_deref());
    Ok(d.peindre(&encres))
}

#[cfg(test)]
mod tests;
