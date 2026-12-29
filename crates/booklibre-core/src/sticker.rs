//! Les stickers : des dessins vectoriels en couleur, d'un pack compilé.
//!
//! **Un sticker n'est pas un ornement.** L'ornement garde une seule encre, celle
//! de son objet, que l'utilisateur change ; le sticker porte les siennes, une
//! par chemin, et **elle ne se change jamais** (note S-s0, décision 5 : un
//! thème choisit ses stickers, il ne les repeint pas). Le sticker est admis par
//! `CONTRIBUTING.md` depuis le 29/11, CC0 ou domaine public, posé sur une page
//! comme un ornement et jamais à travers le pli.
//!
//! **Ce module ne dessine rien**, comme `ornement.rs` : il rend un [`Dessin`]
//! normalisé — des chemins absolus, droites et cubiques, chacun avec son
//! `#rrggbb` — et `pdf.rs` comme l'écran le posent. Il réutilise le lecteur de
//! chemins et de manifeste des ornements ; il n'en écrit pas un second.
//!
//! ## Le sous-ensemble, et ce qu'il refuse
//!
//! Celui des ornements, **plus `fill` par chemin et rien d'autre** :
//! `<svg viewBox>`, `<path d fill fill-rule>`, `M m L l H h V v C c Z z`.
//! Contrairement au lecteur d'ornements, qui laisse passer un attribut qu'il ne
//! connaît pas (le `fill` d'un ornement tombe à l'entrée du pack), celui-ci
//! **refuse tout attribut hors de cette liste** : `stroke`, `opacity`, `style`,
//! `transform`, `class`… Refuser, jamais ignorer : un `stroke` ignoré est un
//! contour qui disparaît à l'impression sans que personne l'ait décidé. Le
//! moteur ne lit que des `<path>` — les formes (`circle`, `rect`…) sont
//! converties par le script hors dépôt, avant le pack (note S-s0, décision 3).
//!
//! Un `fill` est exactement `#rrggbb` : ni nom, ni `#rgb`, ni `none`, ni
//! dégradé, ni `currentColor`. Et il est **obligatoire** : SVG peint en noir un
//! chemin sans `fill`, et c'est ce qu'un lecteur ne doit pas deviner.
//!
//! ## Les plafonds
//!
//! 16 Ko de flux compressé et 24 couleurs par sticker (note S-s0, décision 4),
//! refusés **à la fabrication du pack** : un utilisateur ne les rencontre
//! jamais. Le poids mesuré est celui que le PDF écrit ([`crate::pdf`]).

use crate::ornement::{balises, lire_chemin, lire_viewbox, Chemin, Refus, LICENCES};
use std::fmt;
use std::sync::OnceLock;

/// Le pack d'essai de S-s1, qui donne au moteur, au PDF et à l'écran de la
/// matière. **Il n'est pas le pack livré** : celui-là entre en S-s3, avec ses
/// thèmes, et le sélecteur de S-s2 ne doit jamais proposer un sticker dont
/// `pack` vaut ceci. Il reste résoluble : un album qui en porte un s'ouvre et
/// s'exporte.
pub const PACK_DE_TEST: &str = "test";

/// Les plafonds de la note S-s0, décision 4.
pub const PLAFOND_OCTETS: usize = 16 * 1024;
pub const PLAFOND_COULEURS: usize = 24;

/// Le pack livré (S-s3) : 115 dessins CC0 dessinés pour Booklibre. **C'est le
/// seul pack que le sélecteur propose.**
pub const PACK_LIVRE: &str = "booklibre";

/// Les fichiers d'un pack, compilés : `include_str!` veut un chemin littéral, donc
/// la liste des identifiants est écrite une fois ici, et un test la compare au
/// dossier (un `.svg` posé sans être listé ici n'est pas compilé, et le test le dit).
macro_rules! fichiers {
    ($dossier:literal: $($id:literal),+ $(,)?) => {
        &[$((
            concat!($id, ".svg"),
            include_str!(concat!("../assets/stickers/", $dossier, "/", $id, ".svg")),
        )),+]
    };
}

/// Un pack compilé : son nom, son manifeste, `LICENCES.md`, ses fichiers.
pub(crate) type PackCompile = (
    &'static str,
    &'static str,
    &'static str,
    &'static [(&'static str, &'static str)],
);

/// Les packs compilés, comme `ornement::SVG`. Le test du pack refuse un manifeste
/// qui nomme un fichier absent de cette liste.
pub(crate) const PACKS: [PackCompile; 2] = [
    (
        PACK_DE_TEST,
        include_str!("../assets/stickers/test/pack.toml"),
        "",
        fichiers!("test": "coeur", "ballon-rouge", "palmier"),
    ),
    (
        PACK_LIVRE,
        include_str!("../assets/stickers/booklibre/pack.toml"),
        include_str!("../assets/stickers/booklibre/LICENCES.md"),
        fichiers!("booklibre": "coeur", "coeurs-deux", "etoile", "etoiles-trois", "soleil", "lune", "nuage", "arc-en-ciel", "fleur", "tulipe", "branche", "appareil-photo", "cadeau", "noeud", "ballon-rouge", "ballon-bleu", "ballon-jaune", "ballons", "gateau", "part-de-gateau", "cupcake", "bougie", "chapeau-de-fete", "fanions", "confettis", "serpentin", "mirliton", "sucette", "glace", "couronne", "maison", "arbre", "sapin", "chien", "chat", "velo", "cerf-volant", "tasse", "livre", "ballon-de-foot", "pomme", "oiseau", "papillon", "coccinelle", "champignon", "feuille-d-automne", "cadre", "panier", "crayon", "alliances", "bague", "gateau-de-mariage", "colombe", "colombes", "coupes", "champagne", "bouquet", "cloches", "enveloppe", "noeud-papillon", "rose", "couronne-de-fleurs", "coeur-fleche", "bougies-mariage", "petales", "biberon", "tetine", "hochet", "nounours", "poussette", "pieds", "main", "body", "chaussons", "canard", "lapin", "cubes", "epingle", "mobile", "berceau", "palmier", "ile", "valise", "avion", "voilier", "vague", "coquillage", "etoile-de-mer", "poisson", "parasol", "lunettes-de-soleil", "tongs", "montagnes", "tente", "boussole", "repere", "voiture", "ancre", "bouee", "crabe", "billet", "sac-a-dos", "mouettes", "phare", "ananas", "pasteque", "timbre", "adhesif-jaune", "adhesif-sauge", "adhesif-terracotta", "adhesif-bleu", "adhesif-rose", "adhesif-kraft", "adhesif-raye", "adhesif-pois"),
    ),
];

/// Un chemin et sa couleur. `fill` est `#rrggbb` en minuscules, la forme que le
/// lecteur impose ; l'écran le passe tel quel à son canvas.
#[derive(Debug, Clone, serde::Serialize)]
pub struct CheminPeint {
    #[serde(flatten)]
    pub chemin: Chemin,
    pub fill: String,
}

/// Un dessin de sticker : le `viewBox` (`[min_x, min_y, largeur, hauteur]`, `y`
/// vers le bas) et ses chemins peints, dans l'ordre où ils se recouvrent.
#[derive(Debug, Clone, serde::Serialize)]
pub struct Dessin {
    pub viewbox: [f64; 4],
    pub chemins: Vec<CheminPeint>,
}

impl Dessin {
    /// Le rapport largeur/hauteur du `viewBox`, que la boîte d'un sticker garde,
    /// comme celle d'un ornement : la boîte **est** l'encre, donc le pli et la
    /// coupe mesurent ce qui s'imprime.
    pub fn rapport(&self) -> f64 {
        self.viewbox[2] / self.viewbox[3]
    }

    /// Le nombre de couleurs distinctes.
    pub fn couleurs(&self) -> usize {
        let mut v: Vec<&str> = self.chemins.iter().map(|c| c.fill.as_str()).collect();
        v.sort_unstable();
        v.dedup();
        v.len()
    }
}

/// Un sticker du pack : son identité (`pack` **et** `id`), sa provenance, son
/// dessin. L'objet posé n'en garde que `pack` et `id`.
#[derive(Debug, Clone, serde::Serialize)]
pub struct Sticker {
    pub pack: String,
    pub id: String,
    pub titre_fr: String,
    pub titre_en: String,
    /// Identifiant SPDX, ou `PD`. Toujours dans [`LICENCES`].
    pub licence: String,
    pub auteur: String,
    pub source: String,
    pub dessin: Dessin,
}

/// Pourquoi une entrée n'entre pas dans le pack. Les refus de champ, de
/// licence, de fichier et de manifeste sont ceux des ornements, dits pour un
/// sticker ; les deux derniers sont ceux des plafonds.
#[derive(Debug, Clone, PartialEq)]
pub enum RefusPack {
    Champ { id: String, champ: &'static str },
    Licence { id: String, licence: String },
    Fichier { id: String, fichier: String },
    Svg { fichier: String, refus: Refus },
    Doublon(String),
    Manifeste(String),
    Octets { id: String, octets: usize },
    Couleurs { id: String, couleurs: usize },
}

impl fmt::Display for RefusPack {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RefusPack::Champ { id, champ } => write!(f, "le sticker « {id} » n'a pas de {champ}"),
            RefusPack::Licence { id, licence } => write!(
                f,
                "le sticker « {id} » porte la licence « {licence} », hors de {LICENCES:?}"
            ),
            RefusPack::Fichier { id, fichier } => write!(
                f,
                "le sticker « {id} » nomme « {fichier} », qui n'est pas compilé"
            ),
            RefusPack::Svg { fichier, refus } => write!(f, "{fichier} : {refus}"),
            RefusPack::Doublon(id) => write!(f, "deux stickers portent l'identifiant « {id} »"),
            RefusPack::Manifeste(l) => write!(f, "ligne de manifeste illisible : « {l} »"),
            RefusPack::Octets { id, octets } => write!(
                f,
                "le sticker « {id} » pèse {octets} octets compressés, au-dessus de {PLAFOND_OCTETS}"
            ),
            RefusPack::Couleurs { id, couleurs } => write!(
                f,
                "le sticker « {id} » porte {couleurs} couleurs, au-dessus de {PLAFOND_COULEURS}"
            ),
        }
    }
}

/// Traduire un SVG de sticker en [`Dessin`].
pub fn lire_svg(src: &str) -> Result<Dessin, Refus> {
    let mut viewbox: Option<[f64; 4]> = None;
    let mut chemins = Vec::new();

    for (balise, attributs) in balises(src) {
        match balise.as_str() {
            "svg" => {
                // Un seul `<svg>` : un second remplacerait le `viewBox` en
                // gardant les chemins des deux dans le même repère.
                if viewbox.is_some() {
                    return Err(Refus::Balise("svg".into()));
                }
                tout_est_permis(&balise, &attributs, &["viewBox"])?;
                let v = attributs
                    .iter()
                    .find(|(k, _)| k == "viewBox")
                    .map(|(_, v)| v.clone())
                    .ok_or(Refus::PasDeViewBox)?;
                viewbox = Some(lire_viewbox(&v)?);
            }
            "path" => {
                tout_est_permis(&balise, &attributs, &["d", "fill", "fill-rule"])?;
                let valeur = |nom: &str| {
                    attributs
                        .iter()
                        .find(|(k, _)| k == nom)
                        .map(|(_, v)| v.as_str())
                };
                let fill = lire_fill(valeur("fill").ok_or(Refus::FillManquant)?)?;
                let evenodd = match valeur("fill-rule").map(str::trim) {
                    None | Some("nonzero") => false,
                    Some("evenodd") => true,
                    Some(autre) => return Err(Refus::FillRuleIllisible(autre.into())),
                };
                let segments = lire_chemin(valeur("d").unwrap_or_default())?;
                if segments.is_empty() {
                    return Err(Refus::CheminVide);
                }
                chemins.push(CheminPeint {
                    chemin: Chemin { segments, evenodd },
                    fill,
                });
            }
            autre => return Err(Refus::Balise(autre.into())),
        }
    }

    let viewbox = viewbox.ok_or(Refus::PasDeViewBox)?;
    if chemins.is_empty() {
        return Err(Refus::AucunChemin);
    }
    Ok(Dessin { viewbox, chemins })
}

/// Refuser tout attribut hors de la liste : **c'est ici que le sticker diffère
/// du lecteur d'ornements**, qui n'en refuse que deux.
fn tout_est_permis(
    balise: &str,
    attributs: &[(String, String)],
    permis: &[&str],
) -> Result<(), Refus> {
    for (k, _) in attributs {
        if !permis.contains(&k.as_str()) {
            return Err(Refus::Attribut {
                balise: balise.into(),
                attribut: k.clone(),
            });
        }
    }
    Ok(())
}

/// `#rrggbb`, six chiffres hexadécimaux, rendu en minuscules.
fn lire_fill(v: &str) -> Result<String, Refus> {
    let ok = v.len() == 7 && v.starts_with('#') && v[1..].bytes().all(|b| b.is_ascii_hexdigit());
    if ok {
        Ok(v.to_ascii_lowercase())
    } else {
        Err(Refus::FillIllisible(v.into()))
    }
}

/// Lire le manifeste d'un pack et les fichiers qu'il nomme. Séparé de
/// [`catalogue`] pour que les tests de refus puissent lui donner un manifeste
/// tordu sans toucher au pack livré.
pub fn lire_pack(
    nom: &str,
    manifeste: &str,
    fichiers: &[(&str, &str)],
) -> Result<Vec<Sticker>, RefusPack> {
    let entrees =
        crate::ornement::toml_tables(manifeste, "sticker").map_err(RefusPack::Manifeste)?;
    let mut stickers: Vec<Sticker> = Vec::with_capacity(entrees.len());
    for e in entrees {
        let champ = |c: &'static str| -> Result<String, RefusPack> {
            e.get(c)
                .filter(|v| !v.is_empty())
                .cloned()
                .ok_or_else(|| RefusPack::Champ {
                    id: e.get("id").cloned().unwrap_or_default(),
                    champ: c,
                })
        };
        let id = champ("id")?;
        let fichier = champ("fichier")?;
        let licence = champ("licence")?;
        let auteur = champ("auteur")?;
        let source = champ("source")?;
        let titre_fr = champ("titre.fr")?;
        let titre_en = champ("titre.en")?;

        if !LICENCES.contains(&licence.as_str()) {
            return Err(RefusPack::Licence { id, licence });
        }
        if stickers.iter().any(|s| s.id == id) {
            return Err(RefusPack::Doublon(id));
        }
        let Some((_, svg)) = fichiers.iter().find(|(n, _)| *n == fichier) else {
            return Err(RefusPack::Fichier { id, fichier });
        };
        let dessin = lire_svg(svg).map_err(|refus| RefusPack::Svg {
            fichier: fichier.clone(),
            refus,
        })?;
        let couleurs = dessin.couleurs();
        if couleurs > PLAFOND_COULEURS {
            return Err(RefusPack::Couleurs { id, couleurs });
        }
        let octets = crate::pdf::octets_de_sticker(&dessin);
        if octets > PLAFOND_OCTETS {
            return Err(RefusPack::Octets { id, octets });
        }

        stickers.push(Sticker {
            pack: nom.into(),
            id,
            titre_fr,
            titre_en,
            licence,
            auteur,
            source,
            dessin,
        });
    }
    Ok(stickers)
}

/// Tous les stickers compilés, tous packs confondus, lus une fois pour la vie
/// du processus. **Réputés conformes, et un test le prouve** : un `expect` ici
/// est un défaut du dépôt, pas un état qu'un utilisateur atteint.
pub fn catalogue() -> &'static [Sticker] {
    static CATALOGUE: OnceLock<Vec<Sticker>> = OnceLock::new();
    CATALOGUE.get_or_init(|| {
        PACKS
            .iter()
            .flat_map(|(nom, manifeste, _, fichiers)| {
                lire_pack(nom, manifeste, fichiers).expect("le pack livré est conforme")
            })
            .collect()
    })
}

/// Les stickers que l'utilisateur peut voir : le catalogue **moins le pack
/// d'essai**. C'est cette liste, et elle seule, que la commande `stickers`
/// de l'app et `--dump-stickers` rendent ; le moteur, lui, garde le pack
/// d'essai pour ses tests ([`catalogue`], [`par_id`]).
pub fn exposes() -> Vec<&'static Sticker> {
    catalogue()
        .iter()
        .filter(|s| s.pack != PACK_DE_TEST)
        .collect()
}

/// Un sticker par son pack **et** son identifiant, ou `None` : un `album.json`
/// se répare à la main, donc un nom inconnu est un état atteignable, et il ne
/// fait pas tomber un export.
pub fn par_id(pack: &str, id: &str) -> Option<&'static Sticker> {
    catalogue().iter().find(|s| s.pack == pack && s.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;

    const COEUR: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 88"><path fill="#d9534f" d="M50 88L0 26L50 15L100 26Z"/><path fill="#F08A9B" fill-rule="evenodd" d="M20 14L10 30L26 18Z"/></svg>"##;

    fn refus(svg: &str) -> Refus {
        lire_svg(svg).expect_err("devait être refusé")
    }

    fn svg_avec(path_attrs: &str) -> String {
        format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><path {path_attrs} d="M0 0L10 0L10 10Z"/></svg>"##
        )
    }

    #[test]
    fn un_sticker_se_lit_avec_un_fill_par_chemin() {
        let d = lire_svg(COEUR).unwrap();
        assert_eq!(d.viewbox, [0.0, 0.0, 100.0, 88.0]);
        assert_eq!(d.chemins.len(), 2);
        assert_eq!(d.chemins[0].fill, "#d9534f");
        assert!(!d.chemins[0].chemin.evenodd);
        assert_eq!(d.chemins[1].fill, "#f08a9b", "normalisé en minuscules");
        assert!(d.chemins[1].chemin.evenodd);
        assert_eq!(d.couleurs(), 2);
        assert!((d.rapport() - 100.0 / 88.0).abs() < 1e-12);
    }

    #[test]
    fn un_chemin_sans_fill_est_refuse() {
        assert_eq!(refus(&svg_avec("")), Refus::FillManquant);
    }

    #[test]
    fn un_fill_qui_n_est_pas_rrggbb_est_refuse() {
        for v in [
            "red",
            "#abc",
            "none",
            "url(#g)",
            "currentColor",
            "rgb(1,2,3)",
            "#12345g",
            "#1234567",
            "",
        ] {
            assert_eq!(
                refus(&svg_avec(&format!(r#"fill="{v}""#))),
                Refus::FillIllisible(v.into()),
                "{v}"
            );
        }
    }

    #[test]
    fn tout_ce_qui_n_est_pas_d_fill_fill_rule_est_refuse_et_pas_ignore() {
        for a in [
            "stroke",
            "stroke-width",
            "opacity",
            "fill-opacity",
            "style",
            "transform",
            "class",
            "clip-path",
            "filter",
            "display",
        ] {
            let r = refus(&svg_avec(&format!(r##"fill="#000000" {a}="1""##)));
            assert!(
                matches!(&r, Refus::Attribut { balise, attribut } if balise == "path" && attribut == a),
                "{a} : {r:?}"
            );
        }
        let r = refus(
            r##"<svg viewBox="0 0 1 1" width="10"><path fill="#000000" d="M0 0L1 0L1 1Z"/></svg>"##,
        );
        assert!(
            matches!(r, Refus::Attribut { ref balise, .. } if balise == "svg"),
            "{r:?}"
        );
    }

    /// Deux `<svg>` dans un fichier : le second remplacerait le `viewBox` du
    /// premier en gardant les chemins de l'un et de l'autre dans le même repère.
    /// Refusé, jamais ignoré.
    #[test]
    fn un_svg_imbrique_est_refuse() {
        let svg = r##"<svg viewBox="0 0 10 10"><path fill="#000000" d="M0 0L10 0L10 10Z"/><svg viewBox="0 0 100 100"><path fill="#000000" d="M0 0L100 0L100 100Z"/></svg></svg>"##;
        assert_eq!(refus(svg), Refus::Balise("svg".into()));
    }

    /// Un jeton de `viewBox` qui n'est pas un nombre ne se jette pas : `0 0 junk
    /// 100 100` ne devient pas `0 0 100 100`.
    #[test]
    fn un_viewbox_a_jeton_illisible_est_refuse() {
        for v in [
            "0 0 junk 100 100",
            "0 0 10 x",
            "a 0 10 10",
            "0 0 10 10 10",
            "0 0 10",
        ] {
            let svg = format!(
                r##"<svg viewBox="{v}"><path fill="#000000" d="M0 0L10 0L10 10Z"/></svg>"##
            );
            assert_eq!(refus(&svg), Refus::ViewBoxIllisible(v.into()), "{v}");
        }
    }

    #[test]
    fn un_fill_rule_inconnu_est_refuse() {
        assert_eq!(
            refus(&svg_avec(r##"fill="#000000" fill-rule="zigzag""##)),
            Refus::FillRuleIllisible("zigzag".into())
        );
    }

    #[test]
    fn les_formes_et_les_groupes_sont_refuses_le_moteur_ne_lit_que_des_chemins() {
        for balise in [
            "circle", "rect", "ellipse", "polygon", "g", "text", "use", "image",
        ] {
            let svg = format!(
                r##"<svg viewBox="0 0 10 10"><path fill="#000000" d="M0 0L1 0L1 1Z"/><{balise} fill="#000000"/></svg>"##
            );
            assert_eq!(refus(&svg), Refus::Balise(balise.into()), "{balise}");
        }
    }

    #[test]
    fn les_refus_du_lecteur_d_ornements_tiennent_aussi_ici() {
        assert_eq!(
            refus(r##"<svg><path fill="#000000" d="M0 0L1 1Z"/></svg>"##),
            Refus::PasDeViewBox
        );
        assert_eq!(
            refus(r##"<svg viewBox="0 0 1 1"></svg>"##),
            Refus::AucunChemin
        );
        assert_eq!(
            refus(&svg_avec(r##"fill="#000000" d="""##).replace(r#" d="M0 0L10 0L10 10Z""#, "")),
            Refus::CheminVide
        );
        assert_eq!(
            refus(
                r##"<svg viewBox="0 0 1 1"><path fill="#000000" d="M0 0A1 1 0 0 1 1 1Z"/></svg>"##
            ),
            Refus::Commande('A')
        );
        // Un chemin commenté ne revient pas à l'encre.
        assert_eq!(
            refus(
                r##"<svg viewBox="0 0 1 1"><!-- <path fill="#000000" d="M0 0L1 1Z"/> --></svg>"##
            ),
            Refus::AucunChemin
        );
        // `transform` aussi, sur la racine.
        assert!(matches!(
            refus(
                r##"<svg viewBox="0 0 1 1" transform="scale(2)"><path fill="#000000" d="M0 0L1 1Z"/></svg>"##
            ),
            Refus::Attribut { .. }
        ));
    }

    const MANIFESTE: &str = r#"
[[sticker]]
id = "coeur"
fichier = "coeur.svg"
titre.fr = "Cœur"
titre.en = "Heart"
licence = "CC0-1.0"
auteur = "Booklibre"
source = "https://booklibre.app/"
"#;

    fn pack_de(manifeste: &str, svg: &str) -> Result<Vec<Sticker>, RefusPack> {
        lire_pack("test", manifeste, &[("coeur.svg", svg)])
    }

    #[test]
    fn un_pack_conforme_se_lit_et_garde_son_nom() {
        let p = pack_de(MANIFESTE, COEUR).unwrap();
        assert_eq!(p.len(), 1);
        assert_eq!((p[0].pack.as_str(), p[0].id.as_str()), ("test", "coeur"));
    }

    #[test]
    fn le_pack_refuse_licence_champ_fichier_doublon_et_ligne_inconnue() {
        let m = |de: &str, par: &str| MANIFESTE.replace(de, par);
        assert!(matches!(
            pack_de(&m("CC0-1.0", "CC-BY-SA-4.0"), COEUR),
            Err(RefusPack::Licence { .. })
        ));
        assert!(matches!(
            pack_de(&m("auteur = \"Booklibre\"\n", ""), COEUR),
            Err(RefusPack::Champ {
                champ: "auteur",
                ..
            })
        ));
        assert!(matches!(
            lire_pack("test", MANIFESTE, &[]),
            Err(RefusPack::Fichier { .. })
        ));
        assert!(matches!(
            pack_de(&format!("{MANIFESTE}{MANIFESTE}"), COEUR),
            Err(RefusPack::Doublon(_))
        ));
        assert!(matches!(
            pack_de(&m("licence", "licnece"), COEUR),
            Err(RefusPack::Champ {
                champ: "licence",
                ..
            })
        ));
        assert!(matches!(
            pack_de(&format!("{MANIFESTE}ceci n'est pas une ligne\n"), COEUR),
            Err(RefusPack::Manifeste(_))
        ));
        // Le `.svg` hors sous-ensemble est refusé à la fabrication, nommé.
        assert!(matches!(
            pack_de(MANIFESTE, &svg_avec("")),
            Err(RefusPack::Svg {
                refus: Refus::FillManquant,
                ..
            })
        ));
    }

    #[test]
    fn le_plafond_de_couleurs_refuse_le_vingt_cinquieme() {
        let un = |n: usize| {
            let chemins: String = (0..n)
                .map(|i| format!(r##"<path fill="#{i:06x}" d="M0 0L1 0L1 1Z"/>"##))
                .collect();
            format!(r#"<svg viewBox="0 0 1 1">{chemins}</svg>"#)
        };
        assert!(pack_de(MANIFESTE, &un(24)).is_ok(), "24 couleurs passent");
        assert_eq!(
            pack_de(MANIFESTE, &un(25)).unwrap_err(),
            RefusPack::Couleurs {
                id: "coeur".into(),
                couleurs: 25
            }
        );
    }

    #[test]
    fn le_plafond_d_octets_refuse_la_rose() {
        // Des coordonnées qui ne se compressent pas : une rose gravée.
        let mut x: u64 = 0x9e3779b97f4a7c15;
        let mut d = String::from("M0 0");
        for _ in 0..6000 {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            d.push_str(&format!("L{} {}", x % 100_000, (x >> 20) % 100_000));
        }
        d.push('Z');
        let svg =
            format!(r##"<svg viewBox="0 0 100000 100000"><path fill="#000000" d="{d}"/></svg>"##);
        let r = pack_de(MANIFESTE, &svg).unwrap_err();
        assert!(
            matches!(r, RefusPack::Octets { octets, .. } if octets > PLAFOND_OCTETS),
            "{r:?}"
        );
    }

    /// Le banc de S-s3 : lit chaque `.svg` d'un dossier (`BOOKLIBRE_STICKERS_SVG`)
    /// avec **le lecteur du moteur** et écrit, en JSON, ce que le moteur en dit :
    /// accepté (chemins, couleurs, octets compressés) ou refusé (la raison). À
    /// comparer à `verif_sticker.py` du dossier de gestion, qui doit accepter et
    /// refuser les mêmes fichiers. Ignoré par défaut : il lit hors du dépôt.
    #[test]
    #[ignore]
    fn banc_lire_un_dossier_de_stickers() {
        let dossier = std::env::var("BOOKLIBRE_STICKERS_SVG")
            .expect("BOOKLIBRE_STICKERS_SVG : le dossier des .svg à lire");
        let mut noms: Vec<_> = std::fs::read_dir(&dossier)
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.extension().is_some_and(|e| e == "svg"))
            .collect();
        noms.sort();
        let mut sortie = serde_json::Map::new();
        for p in noms {
            let src = std::fs::read_to_string(&p).unwrap();
            let v = match lire_svg(&src) {
                Ok(d) => serde_json::json!({
                    "ok": true,
                    "chemins": d.chemins.len(),
                    "couleurs": d.couleurs(),
                    "octets": crate::pdf::octets_de_sticker(&d),
                }),
                Err(r) => serde_json::json!({ "ok": false, "refus": r.to_string() }),
            };
            sortie.insert(p.file_name().unwrap().to_string_lossy().into(), v);
        }
        println!(
            "BANC {}",
            serde_json::to_string(&serde_json::Value::Object(sortie)).unwrap()
        );
    }

    /// **Le pack d'essai ne sort jamais du moteur vers l'utilisateur** : la
    /// liste que l'app reçoit (`exposes`) ne le contient pas, alors que le
    /// moteur sait toujours le rendre (`catalogue`, `par_id`) pour ses tests.
    #[test]
    fn le_pack_d_essai_n_est_jamais_expose() {
        assert!(catalogue().iter().any(|s| s.pack == PACK_DE_TEST));
        assert!(par_id(PACK_DE_TEST, "coeur").is_some(), "le moteur le rend");
        assert!(
            exposes().iter().all(|s| s.pack != PACK_DE_TEST),
            "la liste exposée contient le pack d'essai"
        );
        // Et ce qui est exposé est exactement le catalogue moins ce pack.
        assert_eq!(
            exposes().len(),
            catalogue()
                .iter()
                .filter(|s| s.pack != PACK_DE_TEST)
                .count()
        );
    }

    // ---- Le pack livré (S-s3) : licence, champ, sous-ensemble -------------------

    fn pack_livre() -> PackCompile {
        *PACKS.iter().find(|p| p.0 == PACK_LIVRE).unwrap()
    }

    /// Le refus *licence* : chaque `.svg` du pack a une ligne de `LICENCES.md`,
    /// chaque ligne a son `.svg`, et la ligne dit ce que le manifeste dit.
    /// Séparé du pack livré pour qu'un cas fabriqué le fasse rougir.
    fn verifier_licences(
        manifeste: &str,
        licences_md: &str,
        fichiers: &[(&str, &str)],
    ) -> Result<(), String> {
        let entrees = crate::ornement::toml_tables(manifeste, "sticker")?;
        let lignes: Vec<Vec<&str>> = licences_md
            .lines()
            .filter(|l| l.starts_with("| `"))
            .map(|l| l.trim_matches('|').split('|').map(str::trim).collect())
            .collect();
        for (nom, _) in fichiers {
            let id = nom.trim_end_matches(".svg");
            let Some(_) = entrees
                .iter()
                .find(|e| e.get("fichier").map(String::as_str) == Some(*nom))
            else {
                return Err(format!("{nom} : un .svg que le manifeste ne nomme pas"));
            };
            let n = lignes.iter().filter(|l| l[0] == format!("`{id}`")).count();
            if n != 1 {
                return Err(format!(
                    "{nom} : {n} ligne(s) dans LICENCES.md, il en faut une"
                ));
            }
        }
        for l in &lignes {
            let id = l[0].trim_matches('`');
            let nom = format!("{id}.svg");
            if !fichiers.iter().any(|(n, _)| *n == nom) {
                return Err(format!("LICENCES.md nomme « {id} », qui n'a pas de .svg"));
            }
            let e = entrees
                .iter()
                .find(|e| e.get("fichier") == Some(&nom))
                .ok_or_else(|| format!("{nom} : pas dans le manifeste"))?;
            if e.get("licence").map(String::as_str) != Some(l[1])
                || e.get("auteur").map(String::as_str) != Some(l[2])
            {
                return Err(format!(
                    "{id} : LICENCES.md et le manifeste se contredisent"
                ));
            }
        }
        Ok(())
    }

    #[test]
    fn le_pack_livre_a_une_ligne_de_licence_par_fichier() {
        let (_, manifeste, md, fichiers) = pack_livre();
        verifier_licences(manifeste, md, fichiers).unwrap();
        assert_eq!(fichiers.len(), 115);
    }

    #[test]
    fn le_refus_de_licence_voit_un_svg_sans_ligne_et_une_ligne_sans_svg() {
        let (_, manifeste, md, fichiers) = pack_livre();
        // Une ligne retirée : le .svg n'a plus de licence.
        let sans = md
            .lines()
            .filter(|l| !l.starts_with("| `coeur` "))
            .collect::<Vec<_>>()
            .join("\n");
        let e = verifier_licences(manifeste, &sans, fichiers).unwrap_err();
        assert!(e.contains("coeur.svg") && e.contains("0 ligne"), "{e}");
        // Une ligne de trop : pas de .svg derrière.
        let en_trop = format!("{md}| `licorne` | CC0-1.0 | Booklibre | dessiné pour Booklibre |\n");
        let e = verifier_licences(manifeste, &en_trop, fichiers).unwrap_err();
        assert!(e.contains("licorne"), "{e}");
        // Une ligne en double.
        let double = format!("{md}| `coeur` | CC0-1.0 | Booklibre | dessiné pour Booklibre |\n");
        assert!(verifier_licences(manifeste, &double, fichiers).is_err());
        // Un .svg que le manifeste ne nomme pas.
        let mut plus = fichiers.to_vec();
        plus.push(("orphelin.svg", ""));
        let e = verifier_licences(manifeste, md, &plus).unwrap_err();
        assert!(e.contains("orphelin.svg"), "{e}");
        // Une ligne qui contredit le manifeste.
        let autre = md.replace("| `coeur` | CC0-1.0 |", "| `coeur` | CC-BY-4.0 |");
        let e = verifier_licences(manifeste, &autre, fichiers).unwrap_err();
        assert!(e.contains("se contredisent"), "{e}");
    }

    /// Ce que l'`include_str!` compile est ce que le dossier contient : un `.svg`
    /// posé sans être inscrit dans [`PACKS`] ne serait ni compilé ni refusé.
    #[test]
    fn les_packs_compiles_sont_exactement_leur_dossier() {
        for (nom, _, _, fichiers) in PACKS {
            let dossier = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("assets/stickers")
                .join(nom);
            let mut sur_disque: Vec<String> = std::fs::read_dir(&dossier)
                .unwrap()
                .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
                .filter(|n| n.ends_with(".svg"))
                .collect();
            sur_disque.sort();
            let mut compiles: Vec<String> = fichiers.iter().map(|(n, _)| n.to_string()).collect();
            compiles.sort();
            assert_eq!(sur_disque, compiles, "{nom}");
        }
    }

    /// Le refus *champ* : id, fichier, titre FR, titre EN, licence, auteur,
    /// source, un à un, sur le manifeste livré.
    #[test]
    fn le_refus_de_champ_voit_chaque_champ_manquant_du_pack_livre() {
        let (nom, manifeste, _, fichiers) = pack_livre();
        assert!(lire_pack(nom, manifeste, fichiers).is_ok());
        // Sous Windows, git peut extraire le manifeste en CRLF : on le
        // tord en LF pour que les retraits de ligne ci-dessous mordent.
        let manifeste = &manifeste.replace("\r\n", "\n");
        assert!(lire_pack(nom, manifeste, fichiers).is_ok());
        let premier = |c: &str| {
            manifeste
                .lines()
                .find(|l| l.starts_with(&format!("{c} = ")))
                .unwrap()
                .to_string()
        };
        for champ in [
            "titre.fr", "titre.en", "licence", "auteur", "source", "fichier", "id",
        ] {
            let ligne = premier(champ);
            let tordu = manifeste.replacen(&format!("{ligne}\n"), "", 1);
            let r = lire_pack(nom, &tordu, fichiers);
            assert!(
                matches!(&r, Err(RefusPack::Champ { champ: c, .. }) if *c == champ),
                "{champ} : {r:?}"
            );
        }
        // Un champ vide vaut un champ absent.
        let vide = manifeste.replacen("titre.en = \"Heart\"", "titre.en = \"\"", 1);
        assert!(matches!(
            lire_pack(nom, &vide, fichiers),
            Err(RefusPack::Champ {
                champ: "titre.en",
                ..
            })
        ));
    }

    /// Les noms vocaux : aucun n'est le miroir de l'identifiant, deux stickers
    /// ne portent pas le même nom (un lecteur d'écran lit le nom, pas la forme).
    #[test]
    fn les_noms_vocaux_du_pack_livre_sont_distincts() {
        let tous = exposes();
        assert_eq!(tous.len(), 115);
        for langue in [0, 1] {
            let mut noms: Vec<&str> = tous
                .iter()
                .map(|s| {
                    if langue == 0 {
                        &s.titre_fr
                    } else {
                        &s.titre_en
                    }
                })
                .map(String::as_str)
                .collect();
            noms.sort_unstable();
            let n = noms.len();
            noms.dedup();
            assert_eq!(
                noms.len(),
                n,
                "deux stickers portent le même nom ({langue})"
            );
        }
        assert!(tous
            .iter()
            .all(|s| s.auteur == "Booklibre" && s.licence == "CC0-1.0"));
    }

    /// Le refus *sous-ensemble*, sur tout le pack : le lecteur du moteur lit
    /// chaque fichier, sous 16 Ko compressés et 24 couleurs.
    #[test]
    fn le_pack_livre_tient_dans_le_sous_ensemble_et_sous_les_plafonds() {
        let (_, _, _, fichiers) = pack_livre();
        for (nom, svg) in fichiers {
            let d = lire_svg(svg).unwrap_or_else(|r| panic!("{nom} : {r}"));
            assert!(d.couleurs() <= PLAFOND_COULEURS, "{nom}");
            assert!(crate::pdf::octets_de_sticker(&d) <= PLAFOND_OCTETS, "{nom}");
            assert!(
                !d.chemins.is_empty() && d.rapport().is_finite() && d.rapport() > 0.0,
                "{nom}"
            );
        }
    }

    #[test]
    fn le_refus_de_sous_ensemble_voit_un_fichier_tordu_du_pack_livre() {
        let (nom, manifeste, _, fichiers) = pack_livre();
        let tordre = |de: &str, par: &str| -> Result<Vec<Sticker>, RefusPack> {
            let (_, coeur) = fichiers.iter().find(|(n, _)| *n == "coeur.svg").unwrap();
            let tordu = coeur.replacen(de, par, 1);
            let mut f = fichiers.to_vec();
            f.iter_mut().find(|(n, _)| *n == "coeur.svg").unwrap().1 = &tordu;
            lire_pack(nom, manifeste, &f)
        };
        assert!(matches!(
            tordre("<path ", "<path stroke=\"#000000\" "),
            Err(RefusPack::Svg {
                refus: Refus::Attribut { .. },
                ..
            })
        ));
        assert!(matches!(
            tordre("fill=\"#d9534f\"", "fill=\"red\""),
            Err(RefusPack::Svg {
                refus: Refus::FillIllisible(_),
                ..
            })
        ));
        assert!(matches!(
            tordre("</svg>", "<circle fill=\"#000000\"/></svg>"),
            Err(RefusPack::Svg {
                refus: Refus::Balise(_),
                ..
            })
        ));
    }

    #[test]
    fn le_catalogue_porte_le_pack_d_essai_et_le_pack_livre() {
        let c = catalogue();
        assert_eq!(c.iter().filter(|s| s.pack == PACK_DE_TEST).count(), 3);
        assert_eq!(c.iter().filter(|s| s.pack == PACK_LIVRE).count(), 115);
        assert_eq!(c.len(), 118);
        for s in c {
            assert!(crate::ornement::LICENCES.contains(&s.licence.as_str()));
        }
        assert!(par_id(PACK_DE_TEST, "palmier").unwrap().dessin.couleurs() >= 3);
        assert!(par_id(PACK_LIVRE, "palmier").is_some());
        assert!(par_id("test", "inconnu").is_none());
        assert!(
            par_id("autre", "coeur").is_none(),
            "le pack fait partie de l'identité"
        );
    }
}
