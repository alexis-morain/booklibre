//! Les palettes de la carte (C-s3a) : **la seule table des encres**.
//!
//! Chaque calque et chaque texte d'une carte prend son encre ici, et nulle
//! part ailleurs : le PDF la lit dans le dessin, l'écran aussi. Une palette se
//! nomme ([`Palette`], ce que l'album écrira) et se résout en [`Encres`], la
//! table complète, une fois l'accent de l'album connu.
//!
//! - **Papier** est la carte d'avant C-s3 : ses encres sont celles de P-s4 et
//!   C-s2 au caractère près, et elle ne pose aucun fond. Défaut : les
//!   empreintes d'or et le PDF des cartes de voyage ne bougent pas d'un octet.
//! - **Encre noire**, **Sépia**, **Nuit** : des tables fixes. Nuit pose un
//!   fond (la mer est sombre), Atlas aussi (K3 : elle est bleue), Encre noire
//!   laisse la page faire la mer.
//! - **Thème** : dérivée de l'accent de l'album, c'est-à-dire **la couleur de
//!   couverture copiée dans l'album** (`album.cover.fond`, que le thème T-s1 y
//!   pose). Le rendu ne lit jamais `album.theme` ; sans couleur de couverture,
//!   Thème est Papier.
//!
//! Les noms et les numéros passent par [`crate::couleur::encre_lisible`] : un
//! nom se lit sur la terre et sur la mer, un numéro sur son épingle, quelle
//! que soit la couleur d'épingle choisie.

use super::epingles::RoleTexte;
use super::Role;
use crate::couleur::{contraste, encre_lisible, parse, CONTRASTE_MIN};
use serde::{Deserialize, Serialize};

/// Une palette, par son nom : ce que l'album écrit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Palette {
    #[default]
    Papier,
    Atlas,
    EncreNoire,
    Sepia,
    Nuit,
    Theme,
}

impl Palette {
    pub const TOUTES: [Palette; 6] = [
        Palette::Papier,
        Palette::Atlas,
        Palette::EncreNoire,
        Palette::Sepia,
        Palette::Nuit,
        Palette::Theme,
    ];

    /// La table complète. `accent` : la couleur de couverture de l'album, que
    /// seule la palette Thème lit.
    pub fn encres(self, accent: Option<[f64; 3]>) -> Encres {
        match self {
            Palette::Papier => Encres::papier(),
            Palette::Atlas => Encres::fixe(
                Some("#d5ecf2"),
                [
                    "#e6dfae", "#93c2db", "#5b9fc4", "#7a4b6a", "#3f7ea3", "#b3261e", "#b3261e",
                ],
                "#262626",
            ),
            Palette::EncreNoire => Encres::fixe(
                None,
                [
                    "#ececec", "#ffffff", "#9b9b9b", "#8a8a8a", "#1a1a1a", "#1a1a1a", "#1a1a1a",
                ],
                "#1a1a1a",
            ),
            Palette::Sepia => Encres::fixe(
                Some("#f4ead4"),
                [
                    "#e3d2ab", "#cdb892", "#a58a5e", "#a1865f", "#6b4f2f", "#7a3b1c", "#7a3b1c",
                ],
                "#3a2916",
            ),
            Palette::Nuit => Encres::fixe(
                Some("#14213d"),
                [
                    "#25344f", "#14213d", "#3d5a80", "#52668c", "#8da9c4", "#f2b33d", "#f2b33d",
                ],
                "#f1f5f9",
            ),
            Palette::Theme => match accent {
                Some(a) => Encres::du_theme(a),
                None => Encres::papier(),
            },
        }
    }

    /// L'encre d'un calque dans cette palette, sans accent.
    pub fn encre(self, role: Role) -> String {
        self.encres(None).encre(role).to_string()
    }
}

/// Une palette résolue : une encre par calque et par texte, `#rrggbb`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Encres {
    /// La mer, quand la palette en pose une ; sinon la page fait la mer.
    pub fond: Option<String>,
    pub terre: String,
    pub lacs: String,
    pub rivieres: String,
    pub frontieres: String,
    pub cotes: String,
    /// Le tracé, le vol et les repères d'étape.
    pub trace: String,
    pub epingles: String,
    pub nom: String,
    pub numero: String,
}

/// Le blanc et le noir de secours des textes : l'un des deux se lit toujours.
const BLANC: [f64; 3] = [1.0, 1.0, 1.0];
const NOIR_ENCRE: [f64; 3] = [0.102, 0.102, 0.102];

/// `#rrggbb`, minuscules.
pub fn hex(c: [f64; 3]) -> String {
    let o = |v: f64| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{:02x}{:02x}{:02x}", o(c[0]), o(c[1]), o(c[2]))
}

/// `a` mêlé à `b`, `t` de `b`.
fn melange(a: [f64; 3], b: [f64; 3], t: f64) -> [f64; 3] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

/// `c` assombri pas à pas vers le noir jusqu'à tenir `seuil` contre `fond`.
fn assombrir_jusqu_a(c: [f64; 3], fond: [f64; 3], seuil: f64) -> [f64; 3] {
    let mut t = 0.0;
    let mut x = c;
    while contraste(x, fond) < seuil && t < 1.0 {
        t += 0.05;
        x = melange(c, [0.0; 3], t);
    }
    x
}

fn rgb(s: &str) -> [f64; 3] {
    parse(s).expect("encre de la table")
}

/// L'encre d'un numéro posé sur une épingle de cette couleur.
pub(super) fn numero_sur(epingle: [f64; 3]) -> String {
    hex(encre_lisible(epingle, BLANC, NOIR_ENCRE))
}

impl Encres {
    /// La carte d'avant C-s3 : P-s4 pour les calques, C-s2 pour les textes.
    pub fn papier() -> Encres {
        Encres {
            fond: None,
            terre: "#f1ead8".into(),
            lacs: "#cfe3ee".into(),
            rivieres: "#8fb4cc".into(),
            frontieres: "#b9a98f".into(),
            cotes: "#6b7f8c".into(),
            trace: "#c0392b".into(),
            epingles: "#c0392b".into(),
            nom: "#2f2a24".into(),
            numero: "#ffffff".into(),
        }
    }

    /// `[terre, lacs, rivières, frontières, côtes, tracé, épingles]`, et un nom.
    fn fixe(fond: Option<&str>, c: [&str; 7], nom: &str) -> Encres {
        let mut e = Encres {
            fond: fond.map(Into::into),
            terre: c[0].into(),
            lacs: c[1].into(),
            rivieres: c[2].into(),
            frontieres: c[3].into(),
            cotes: c[4].into(),
            trace: c[5].into(),
            epingles: c[6].into(),
            nom: nom.into(),
            numero: String::new(),
        };
        e.numero = e.numero_sur(rgb(&e.epingles));
        e
    }

    /// La table dérivée d'un accent : la terre en est un lavis, les traits des
    /// mélanges, l'épingle l'accent assombri jusqu'à se voir sur la terre.
    fn du_theme(a: [f64; 3]) -> Encres {
        let terre = melange(a, BLANC, 0.86);
        let epingle = assombrir_jusqu_a(a, terre, 3.0);
        let nom = assombrir_jusqu_a(melange(a, [0.0; 3], 0.55), terre, CONTRASTE_MIN);
        let mut e = Encres {
            fond: None,
            terre: hex(terre),
            lacs: hex(melange(a, BLANC, 0.70)),
            rivieres: hex(melange(a, BLANC, 0.45)),
            frontieres: hex(melange(melange(a, [0.5; 3], 0.5), BLANC, 0.35)),
            cotes: hex(melange(a, [0.0; 3], 0.35)),
            trace: hex(epingle),
            epingles: hex(epingle),
            nom: String::new(),
            numero: String::new(),
        };
        e.nom = hex(e.nom_lisible(nom));
        e.numero = e.numero_sur(epingle);
        e
    }

    /// Le nom doit se lire sur la terre et sur la mer : l'encre voulue tant
    /// qu'elle y tient, sinon le blanc ou le noir qui s'y lit le mieux.
    fn nom_lisible(&self, voulue: [f64; 3]) -> [f64; 3] {
        let terre = rgb(&self.terre);
        let mer = self.fond.as_deref().map(rgb).unwrap_or(BLANC);
        let pire = |c: [f64; 3]| contraste(c, terre).min(contraste(c, mer));
        if pire(voulue) >= CONTRASTE_MIN {
            voulue
        } else if pire(BLANC) >= pire(NOIR_ENCRE) {
            BLANC
        } else {
            NOIR_ENCRE
        }
    }

    /// Le numéro posé dans une épingle de cette couleur : le blanc tant qu'il
    /// s'y lit, sinon l'encre la plus contrastée.
    fn numero_sur(&self, epingle: [f64; 3]) -> String {
        numero_sur(epingle)
    }

    /// La même table, l'épingle d'une autre couleur (`#rrggbb`), et le tracé,
    /// le vol et les repères avec elle. Une couleur illisible ne change rien.
    pub fn avec_epingle(mut self, couleur: Option<&str>) -> Encres {
        if let Some(c) = couleur.and_then(parse) {
            self.epingles = hex(c);
            self.trace = hex(c);
            self.numero = self.numero_sur(c);
        }
        self
    }

    pub fn encre(&self, role: Role) -> &str {
        match role {
            Role::Fond => self.fond.as_deref().unwrap_or("#ffffff"),
            Role::Terre => &self.terre,
            Role::Lacs => &self.lacs,
            Role::Rivieres => &self.rivieres,
            Role::Frontieres => &self.frontieres,
            Role::Cotes => &self.cotes,
            Role::Trace | Role::Vol | Role::Reperes => &self.trace,
            Role::Epingles => &self.epingles,
            Role::Cadre | Role::Echelle | Role::Detail => &self.nom,
        }
    }

    pub fn texte(&self, role: RoleTexte) -> &str {
        match role {
            RoleTexte::Nom
            | RoleTexte::Note
            | RoleTexte::Titre
            | RoleTexte::SousTitre
            | RoleTexte::Echelle
            | RoleTexte::Credit
            | RoleTexte::Ville
            | RoleTexte::Sommet
            | RoleTexte::Mer => &self.nom,
            RoleTexte::Numero => &self.numero,
        }
    }
}

#[cfg(test)]
mod tests;
