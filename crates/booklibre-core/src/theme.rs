//! Le thème comme donnée (T-s1) : un format compilé, refusé à la fabrication
//! quand il est mal formé, et deux fonctions pures qui posent et retirent un
//! thème sur un album.
//!
//! **Un thème est un réglage nommé, jamais un état de l'album.** Le poser
//! *copie* ses valeurs dans les champs que l'album a déjà (`police`,
//! `police_titres`, `cover.fond`, `fond_gauche/droite`, `legendes`, `densite`)
//! et note son nom dans `album.theme`, pour l'écran et rien d'autre. Le rendu
//! ne lit jamais ce nom : un album à thème s'ouvre, s'enregistre et s'exporte
//! dans une version qui ne connaît pas les thèmes, et le PDF ne dépend que des
//! valeurs copiées.
//!
//! ## Le format
//!
//! Un fichier `assets/themes/<id>.toml` par thème, compilé dans le binaire
//! comme le pack d'ornements ([`crate::ornement`]) : l'identifiant est le nom
//! du fichier, grammaire fermée `[a-z0-9-]+`. Le fichier est du TOML lu à la
//! main, trois formes de ligne (`clef = "valeur"`, `clef = ["a", "b"]`,
//! commentaire) et **refuse au lieu d'ignorer** : un champ inconnu, une
//! couleur hors `#rrggbb`, une palette vide ou de plus de six, un ornement que
//! le pack ne connaît pas font échouer le test des thèmes livrés avec un
//! message qui nomme le fichier, le champ et la raison — c'est le contributeur
//! qui le lit, jamais l'utilisateur.
//!
//! | champ | rôle |
//! |---|---|
//! | `nom.fr`, `nom.en` | seuls obligatoires |
//! | `police.texte`, `police.titres` | une famille de police, **par son nom** |
//! | `couverture.fond` | `#rrggbb` |
//! | `pages.fonds` | une palette de 1 à 6 `#rrggbb` |
//! | `pages.regle` | `uni` (la première partout), `alterne` (une couleur par planche, en tournant), `aucun` (la palette est proposée, aucun fond n'est posé) |
//! | `legendes` | `date`, `lieu`, `date-lieu` ou `rien` |
//! | `densite` | `aeree`, `equilibree` ou `dense` |
//! | `ornements`, `stickers` | identifiants proposés en premier, dans l'ordre |
//!
//! Marges et style de légende n'y sont pas : l'album n'a pas de champ pour
//! eux, et ce format n'en invente pas.
//!
//! ## Ce que « poser » ne fait pas
//!
//! - **Il ne recompose pas.** `densite` est posée ; c'est la prochaine
//!   composition qui la lira. De même `legendes` pose le réglage, pas les mots
//!   sous les photos ([`crate::legende::poser_mentions`], que l'appelant lance).
//! - **Il ne touche pas aux planches que l'utilisateur a prises en main**
//!   (`edited` ou `locked`) : elles gardent leurs fonds.
//! - **Il ne copie pas de police.** Une face est un fichier à côté d'`album.json` :
//!   la résoudre est un effet de bord, donc une fonction à part
//!   ([`poser_polices`]) dont le résultat, [`Faces`], entre ici déjà fait.
//!   Ces deux fonctions restent pures.
//!
//! ## Retirer
//!
//! Une seule règle : **la comparaison de valeur**. Chaque champ que le thème
//! pose, et dont la valeur actuelle est égale à celle que le thème poserait,
//! retourne à son absence ; une valeur différente est celle de l'utilisateur et
//! reste. Pas de mémoire, pas de résolution cachée. Trois conséquences, voulues :
//!
//! - retirer rend l'absence, **pas la valeur d'avant** : un album qui avait
//!   déjà une police avant le thème n'en a plus après ; l'aller-retour est
//!   exact pour un album dont ces champs étaient absents ;
//! - une planche qui avait, avant le thème, **exactement** la couleur que le
//!   thème pose la perd au retrait (cas rare, accepté, figé par un test) ;
//! - le retrait ignore `edited` : seule la valeur décide. Changer de thème est
//!   retirer l'ancien puis poser le nouveau.

use crate::layout::Densite;
use crate::model::{Album, Cover, Legendes, Mention, Police, Spread};
use std::fmt;
use std::sync::OnceLock;

/// Les thèmes compilés : `(nom de fichier, contenu)`. Un thème de plus est une
/// ligne de plus ici — `include_str!` veut un chemin littéral — et le test des
/// thèmes livrés refuse un `.toml` du dossier qui n'y figure pas, comme une
/// ligne ici dont le fichier a disparu.
const FICHIERS: &[(&str, &str)] = &[
    (
        "mariage.toml",
        include_str!("../assets/themes/mariage.toml"),
    ),
    (
        "anniversaire.toml",
        include_str!("../assets/themes/anniversaire.toml"),
    ),
    (
        "vacances.toml",
        include_str!("../assets/themes/vacances.toml"),
    ),
    (
        "naissance.toml",
        include_str!("../assets/themes/naissance.toml"),
    ),
    (
        "famille.toml",
        include_str!("../assets/themes/famille.toml"),
    ),
];

/// Les six faces que le binaire porte pour les thèmes de départ (T-s3), par
/// **nom de famille**, écrit ici une seule fois : celui que les `.toml` citent.
/// Des instances statiques OFL 1.1 (`scripts/instancier-polices.py`, licences
/// dans `assets/polices-themes/`). Résolues **avant** les faces de la machine :
/// c'est ce qui fait qu'un même album à thème rend le même PDF sous macOS,
/// Windows et Linux. Le filtre gras/italique ne s'y applique pas : Cormorant
/// SemiBold et Caveat Bold se disent grasses, et c'est leur dessin.
pub const FACES_EMBARQUEES: &[(&str, &[u8])] = &[
    (
        "Cormorant Garamond",
        include_bytes!("../assets/polices-themes/CormorantGaramond-SemiBold.ttf"),
    ),
    (
        "EB Garamond",
        include_bytes!("../assets/polices-themes/EBGaramond-Regular.ttf"),
    ),
    (
        "Fraunces",
        include_bytes!("../assets/polices-themes/Fraunces-SemiBold.ttf"),
    ),
    (
        "Nunito",
        include_bytes!("../assets/polices-themes/Nunito-Regular.ttf"),
    ),
    (
        "Caveat",
        include_bytes!("../assets/polices-themes/Caveat-Bold.ttf"),
    ),
    (
        "Work Sans",
        include_bytes!("../assets/polices-themes/WorkSans-Regular.ttf"),
    ),
];

/// Les octets de la face embarquée d'une famille, majuscules indifférentes.
pub fn face_embarquee(famille: &str) -> Option<&'static [u8]> {
    FACES_EMBARQUEES
        .iter()
        .find(|(f, _)| f.eq_ignore_ascii_case(famille))
        .map(|(_, d)| *d)
}

pub const PALETTE_MIN: usize = 1;
pub const PALETTE_MAX: usize = 6;
/// La longueur maximale d'un identifiant de thème ou de sticker.
pub const ID_MAX: usize = 48;

/// Comment la palette de pages se répartit sur les planches.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Regle {
    Uni,
    Alterne,
    Aucun,
}

/// Ce que le thème veut pour « sous les photos ».
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LegendesTheme {
    Date,
    Lieu,
    DateLieu,
    Rien,
}

impl LegendesTheme {
    /// La mention que cette valeur pose, `None` pour « rien ».
    fn mention(self) -> Option<Mention> {
        match self {
            LegendesTheme::Date => Some(Mention::Date),
            LegendesTheme::Lieu => Some(Mention::Lieu),
            LegendesTheme::DateLieu => Some(Mention::DateLieu),
            LegendesTheme::Rien => None,
        }
    }
}

/// Un thème, tel que le fichier le dit et une fois validé.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Theme {
    pub id: String,
    pub nom_fr: String,
    pub nom_en: String,
    /// Une famille de police, par son nom (`Georgia`). Jamais un fichier : la
    /// résolution est [`poser_polices`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub police_texte: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub police_titres: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub couverture_fond: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pages_fonds: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pages_regle: Option<Regle>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub legendes: Option<LegendesTheme>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub densite: Option<Densite>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ornements: Vec<String>,
    /// Identifiants du pack exposé, proposés en premier dans l'ordre ; un test vérifie
    /// que chacun existe (`les_stickers_des_themes_existent_et_le_pack_est_range`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stickers: Vec<String>,
    /// Le style de carnet que le thème demande au Composer (C-s2), `k<degrés>w<mm>`
    /// parmi ceux de `gabarit::CARNET_STYLES`. **Une consigne de composition, pas
    /// une valeur copiée dans l'album** : le Composer la lit par `album.theme`,
    /// le rendu jamais. Absent, le Composer ne choisit aucun carnet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub carnet: Option<String>,
}

impl Theme {
    /// La règle effective des pages : celle du fichier, `uni` quand il donne une
    /// palette sans règle, `aucun` sans palette.
    fn regle(&self) -> Regle {
        if self.pages_fonds.is_empty() {
            Regle::Aucun
        } else {
            self.pages_regle.unwrap_or(Regle::Uni)
        }
    }

    /// La couleur que la planche `i` reçoit, `None` quand le thème n'en pose pas.
    fn fond_de_la_planche(&self, i: usize) -> Option<&str> {
        match self.regle() {
            Regle::Aucun => None,
            Regle::Uni => self.pages_fonds.first().map(String::as_str),
            Regle::Alterne => self
                .pages_fonds
                .get(i % self.pages_fonds.len())
                .map(String::as_str),
        }
    }
}

/// Les faces déjà résolues d'un thème : le résultat de [`poser_polices`], ou ce
/// qu'un appelant sait d'ailleurs. `None` : le thème n'en nomme pas, ou la
/// face n'a pas pu être posée, et le champ de l'album n'est alors ni écrit ni
/// retiré.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Faces {
    #[serde(default)]
    pub texte: Option<Police>,
    #[serde(default)]
    pub titres: Option<Police>,
}

// ---------------------------------------------------------------------------
// Poser et retirer
// ---------------------------------------------------------------------------

/// Poser `theme` sur `album` : copier ses valeurs dans les champs de l'album
/// et noter son nom. Pure : l'album d'entrée n'est pas touché.
///
/// Les planches `edited` ou `locked` gardent leurs fonds ; les autres reçoivent
/// celui que la règle donne à leur rang. Un thème qui ne dit rien d'un champ
/// n'y touche pas.
pub fn appliquer_theme(album: &Album, theme: &Theme, faces: &Faces) -> Album {
    let mut a = album.clone();
    if theme.police_texte.is_some() {
        if let Some(p) = &faces.texte {
            a.police = Some(p.clone());
        }
    }
    if theme.police_titres.is_some() {
        if let Some(p) = &faces.titres {
            a.police_titres = Some(p.clone());
        }
    }
    if let Some(c) = &theme.couverture_fond {
        a.cover.get_or_insert_with(Cover::default).fond = Some(c.clone());
    }
    for (i, s) in a.spreads.iter_mut().enumerate() {
        if s.edited || s.locked {
            continue;
        }
        if let Some(c) = theme.fond_de_la_planche(i) {
            s.fond_gauche = Some(c.to_string());
            s.fond_droite = Some(c.to_string());
        }
    }
    match theme.legendes {
        Some(LegendesTheme::Rien) => a.legendes = None,
        Some(l) => {
            let contenu = l.mention().expect("hors rien");
            // Seul le contenu est du thème : la forme de la date, la langue et
            // la météo restent ce que l'album avait.
            a.legendes = Some(match a.legendes {
                Some(ex) => Legendes { contenu, ..ex },
                None => Legendes {
                    contenu,
                    date: Default::default(),
                    langue: Default::default(),
                    meteo: false,
                },
            });
        }
        None => {}
    }
    if let Some(d) = theme.densite {
        a.densite = d;
    }
    a.theme = Some(theme.id.clone());
    a
}

/// Reposer les **fonds de page** du thème sur un album, et rien d'autre (T-s2).
///
/// C'est ce que la recomposition rend à un album à thème : elle reconstruit les
/// planches non épinglées, qui perdent leurs fonds. Mêmes règles que
/// [`appliquer_theme`] pour les fonds (`uni`, `alterne`, `aucun`, rang de la
/// planche dans le livre), mêmes planches épargnées (`edited` ou `locked`).
/// Pure : l'album d'entrée n'est pas touché. Le rendu ne lit jamais
/// `album.theme` : seule la composition en passe par là.
pub fn reposer_fonds(album: &Album, theme: &Theme) -> Album {
    let mut a = album.clone();
    for (i, s) in a.spreads.iter_mut().enumerate() {
        if s.pinned() {
            continue;
        }
        if let Some(c) = theme.fond_de_la_planche(i) {
            s.fond_gauche = Some(c.to_string());
            s.fond_droite = Some(c.to_string());
        }
    }
    a
}

/// Ce que la création règle **avant** la première composition (T-s2), pour que
/// la densité et les mots sous les photos comptent dès le premier album : le
/// rythme du thème, et le réglage « sous les photos » que le thème demande.
///
/// `demandees` est ce que l'écran de création a déjà choisi (la case « Dates et
/// lieux ») : seul le *contenu* est du thème, la forme de la date, la langue et
/// la météo restent les siens, et la langue est celle de l'interface quand rien
/// n'a été réglé. `Rien` est un choix : plus de réglage, et la composition d'un
/// voyage ne remet pas le sien (troisième valeur).
pub struct Creation {
    pub densite: Option<Densite>,
    pub legendes: Option<Legendes>,
    pub legendes_de_voyage_par_defaut: bool,
}

pub fn pour_la_creation(
    theme: &Theme,
    demandees: Option<Legendes>,
    langue: crate::langue::Langue,
) -> Creation {
    let (legendes, voyage) = match theme.legendes {
        None => (demandees, true),
        Some(LegendesTheme::Rien) => (None, false),
        Some(l) => {
            let contenu = l.mention().expect("hors rien");
            let base = demandees.unwrap_or(Legendes {
                contenu,
                date: Default::default(),
                langue,
                meteo: false,
            });
            (Some(Legendes { contenu, ..base }), true)
        }
    };
    Creation {
        densite: theme.densite,
        legendes,
        legendes_de_voyage_par_defaut: voyage,
    }
}

/// Retirer `theme` de `album` : chaque champ que le thème pose et qui vaut
/// encore ce qu'il poserait retourne à son absence ; une valeur différente est
/// à l'utilisateur et reste. Voir la doc du module : une seule règle, la
/// comparaison de valeur, et `edited` n'y entre pas.
pub fn retirer_theme(album: &Album, theme: &Theme, faces: &Faces) -> Album {
    let mut a = album.clone();
    if theme.police_texte.is_some() && faces.texte.is_some() && a.police == faces.texte {
        a.police = None;
    }
    if theme.police_titres.is_some() && faces.titres.is_some() && a.police_titres == faces.titres {
        a.police_titres = None;
    }
    if let (Some(c), Some(cover)) = (&theme.couverture_fond, a.cover.as_mut()) {
        if cover.fond.as_ref() == Some(c) {
            cover.fond = None;
        }
        if cover.est_vide() {
            a.cover = None;
        }
    }
    for (i, s) in a.spreads.iter_mut().enumerate() {
        retirer_fonds(s, theme.fond_de_la_planche(i));
    }
    match theme.legendes {
        Some(l) => {
            if let (Some(m), Some(ex)) = (l.mention(), a.legendes) {
                if ex.contenu == m {
                    a.legendes = None;
                }
            }
        }
        None => {}
    }
    if theme.densite == Some(a.densite) {
        a.densite = Densite::default();
    }
    a.theme = None;
    a
}

fn retirer_fonds(s: &mut Spread, pose: Option<&str>) {
    let Some(c) = pose else { return };
    if s.fond_gauche.as_deref() == Some(c) {
        s.fond_gauche = None;
    }
    if s.fond_droite.as_deref() == Some(c) {
        s.fond_droite = None;
    }
}

// ---------------------------------------------------------------------------
// Les faces : le seul effet de bord
// ---------------------------------------------------------------------------

/// Résoudre les noms de famille du thème en faces **posées** à côté d'`album.json`
/// (`dir`), prêtes pour [`appliquer_theme`] et [`retirer_theme`].
///
/// Une famille d'abord cherchée parmi les six faces que le binaire porte
/// ([`FACES_EMBARQUEES`], sans filtre gras/italique), puis seulement parmi
/// `installees`, ce que la machine porte ([`crate::font::installed`]). Pour
/// une famille installée, la face retenue est la première,
/// dans l'ordre reçu, qui s'embarque et qui n'est ni grasse ni italique. La
/// face du texte devient `police.ttf|otf` ([`crate::build::poser_police`]),
/// celle des titres un fichier `objet-*` ([`crate::build::poser_police_objet`]),
/// la grammaire que `album.police_titres` exige.
///
/// **Une famille introuvable ou refusée n'est pas une erreur** : la face reste
/// `None`, et le champ de l'album n'est ni posé ni retiré. Une erreur d'écriture
/// sur le disque, elle, remonte.
pub fn poser_polices(
    dir: &std::path::Path,
    theme: &Theme,
    installees: &[crate::font::Installee],
) -> anyhow::Result<Faces> {
    resoudre_polices(Some(dir), theme, installees)
}

/// Les fichiers de face d'un dossier d'album (`police*`, `objet-*`, en `.ttf` ou
/// `.otf`) avec leurs octets : ce qu'il faut garder avant qu'un thème en pose
/// d'autres, pour pouvoir remettre le dossier tel qu'il était si la composition
/// qui suit échoue (la CLI, `--theme`). Ni `album.json` ni une photo.
pub fn instantane_des_polices(dir: &std::path::Path) -> Vec<(std::path::PathBuf, Option<Vec<u8>>)> {
    let Ok(lecture) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    // Un fichier illisible est consigné sans octets : la restauration ne le
    // retire pas et ne l'écrase pas.
    let mut out: Vec<(std::path::PathBuf, Option<Vec<u8>>)> = lecture
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| est_un_fichier_de_face(p))
        .map(|p| {
            let octets = std::fs::read(&p).ok();
            (p, octets)
        })
        .collect();
    out.sort();
    out
}

/// Remet les fichiers de face du dossier tels que `avant` les décrit : retire
/// ceux qui n'y étaient pas, réécrit ceux qui y étaient. Au mieux : une erreur
/// d'écriture n'en cache pas une autre, l'appelant a déjà son échec à dire.
pub fn restaurer_les_polices(
    dir: &std::path::Path,
    avant: &[(std::path::PathBuf, Option<Vec<u8>>)],
) {
    if let Ok(lecture) = std::fs::read_dir(dir) {
        for p in lecture.filter_map(Result::ok).map(|e| e.path()) {
            if est_un_fichier_de_face(&p) && !avant.iter().any(|(q, _)| *q == p) {
                let _ = std::fs::remove_file(&p);
            }
        }
    }
    for (p, octets) in avant {
        if let Some(octets) = octets {
            let _ = std::fs::write(p, octets);
        }
    }
}

fn est_un_fichier_de_face(p: &std::path::Path) -> bool {
    let nom = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
    (nom.starts_with("police") || nom.starts_with("objet-"))
        && (nom.ends_with(".ttf") || nom.ends_with(".otf"))
}

/// [`poser_polices`] **tout ou rien** : les deux faces s'écrivent d'abord dans un
/// dossier temporaire à côté de l'album, puis se renomment à leur place. Une
/// erreur (face illisible, disque plein) laisse le disque tel qu'il était, sans
/// pas d'annulation qui le dirait : c'est ce que l'écran appelle pour *poser* un
/// thème (T-s2).
pub fn poser_polices_atomique(
    dir: &std::path::Path,
    theme: &Theme,
    installees: &[crate::font::Installee],
) -> anyhow::Result<Faces> {
    let stage = dir.join(format!(".theme-{}.tmp", std::process::id()));
    let _ = std::fs::remove_dir_all(&stage);
    std::fs::create_dir_all(&stage)?;
    let faire = || -> anyhow::Result<Faces> {
        let faces = resoudre_polices(Some(&stage), theme, installees)?;
        // Tout est écrit : il ne reste que des renommages.
        for e in std::fs::read_dir(&stage)? {
            let e = e?;
            std::fs::rename(e.path(), dir.join(e.file_name()))?;
        }
        // La face du texte a deux noms possibles : l'autre n'a plus lieu d'être.
        if let Some(t) = &faces.texte {
            let autre = if t.fichier == crate::font::POLICE_TTF {
                crate::font::POLICE_OTF
            } else {
                crate::font::POLICE_TTF
            };
            let _ = std::fs::remove_file(dir.join(autre));
        }
        Ok(faces)
    };
    let r = faire();
    let _ = std::fs::remove_dir_all(&stage);
    r
}

/// [`poser_polices`] **sans rien écrire** : les mêmes fiches, le disque intact.
/// C'est ce qui permet de retirer un thème (comparer les valeurs) sans poser sa
/// face à côté de l'album, où elle écraserait celle que la personne a choisie.
pub fn decrire_polices(
    theme: &Theme,
    installees: &[crate::font::Installee],
) -> anyhow::Result<Faces> {
    resoudre_polices(None, theme, installees)
}

fn resoudre_polices(
    dir: Option<&std::path::Path>,
    theme: &Theme,
    installees: &[crate::font::Installee],
) -> anyhow::Result<Faces> {
    let trouve = |nom: &str| {
        installees.iter().find(|i| {
            i.face.famille.eq_ignore_ascii_case(nom)
                && i.face.embeddable()
                && !i.face.gras
                && !i.face.italique
        })
    };
    let mut faces = Faces::default();
    if let Some(nom) = theme.police_texte.as_deref() {
        if let Some(d) = face_embarquee(nom) {
            faces.texte = Some(match dir {
                Some(dir) => crate::build::poser_police_depuis(dir, d, 0)?,
                None => crate::build::decrire_police_depuis(d, 0)?,
            });
        } else if let Some(i) = trouve(nom) {
            faces.texte = Some(match dir {
                Some(dir) => crate::build::poser_police(dir, &i.chemin, i.face.index)?,
                None => {
                    let data = std::fs::read(&i.chemin)?;
                    crate::build::decrire_police_depuis(&data, i.face.index)?
                }
            });
        }
    }
    if let Some(nom) = theme.police_titres.as_deref() {
        if let Some(d) = face_embarquee(nom) {
            faces.titres = Some(match dir {
                Some(dir) => crate::build::poser_police_objet_depuis(dir, d, 0)?,
                None => crate::build::decrire_police_objet(
                    crate::font::extraire_pour_objet_depuis(d, 0),
                )?,
            });
        } else if let Some(i) = trouve(nom) {
            faces.titres = Some(match dir {
                Some(dir) => crate::build::poser_police_objet(dir, i)?,
                None => crate::build::decrire_police_objet(crate::font::extraire_pour_objet(i))?,
            });
        }
    }
    Ok(faces)
}

// ---------------------------------------------------------------------------
// Le fichier
// ---------------------------------------------------------------------------

/// Pourquoi un fichier de thème est refusé. Le fichier, le champ et la raison,
/// parce que celui qui lit ce message est un contributeur.
#[derive(Debug, Clone, PartialEq)]
pub struct RefusTheme {
    pub fichier: String,
    pub champ: String,
    pub raison: String,
}

impl fmt::Display for RefusTheme {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "assets/themes/{} : champ « {} » : {}",
            self.fichier, self.champ, self.raison
        )
    }
}

impl std::error::Error for RefusTheme {}

/// Les thèmes livrés, lus une fois. Réputés conformes, et c'est un test du
/// dépôt qui le prouve : un `expect` ici est un défaut du dépôt, pas un état
/// qu'un utilisateur atteint.
pub fn themes() -> &'static [Theme] {
    static THEMES: OnceLock<Vec<Theme>> = OnceLock::new();
    THEMES.get_or_init(|| lire_themes(FICHIERS).unwrap_or_else(|e| panic!("{e}")))
}

pub fn par_id(id: &str) -> Option<&'static Theme> {
    themes().iter().find(|t| t.id == id)
}

/// Lire des fichiers `(nom, contenu)`. Séparé de [`themes`] pour que les tests
/// de refus puissent lui donner un fichier tordu.
pub fn lire_themes(fichiers: &[(&str, &str)]) -> Result<Vec<Theme>, RefusTheme> {
    let mut out: Vec<Theme> = Vec::with_capacity(fichiers.len());
    for (nom, src) in fichiers {
        let t = lire_theme(nom, src)?;
        if out.iter().any(|o| o.id == t.id) {
            return Err(refus(nom, "id", "deux thèmes portent cet identifiant"));
        }
        out.push(t);
    }
    Ok(out)
}

fn refus(fichier: &str, champ: &str, raison: &str) -> RefusTheme {
    RefusTheme {
        fichier: fichier.into(),
        champ: champ.into(),
        raison: raison.into(),
    }
}

/// `[a-z0-9-]+`, au plus [`ID_MAX`] caractères.
pub fn id_valide(id: &str) -> bool {
    (1..=ID_MAX).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// `#rrggbb`, en minuscules : une donnée que nous écrivons, pas un champ de
/// formulaire, donc une seule graphie.
fn couleur_valide(c: &str) -> bool {
    c.len() == 7
        && c.starts_with('#')
        && c[1..]
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

enum Valeur {
    Chaine(String),
    Liste(Vec<String>),
}

const CHAMPS: [&str; 12] = [
    "nom.fr",
    "nom.en",
    "police.texte",
    "police.titres",
    "couverture.fond",
    "pages.fonds",
    "pages.regle",
    "legendes",
    "densite",
    "ornements",
    "stickers",
    "carnet",
];

/// Une chaîne entre guillemets doubles, sans échappement.
fn chaine(v: &str) -> Option<String> {
    let v = v.strip_prefix('"')?.strip_suffix('"')?;
    (!v.contains('"')).then(|| v.to_string())
}

fn lignes(fichier: &str, src: &str) -> Result<Vec<(String, Valeur)>, RefusTheme> {
    let mut out: Vec<(String, Valeur)> = Vec::new();
    for ligne in src.lines() {
        let l = ligne.trim();
        if l.is_empty() || l.starts_with('#') {
            continue;
        }
        let Some((clef, valeur)) = l.split_once('=') else {
            return Err(refus(fichier, "?", &format!("ligne illisible : « {l} »")));
        };
        let (clef, valeur) = (clef.trim(), valeur.trim());
        if !CHAMPS.contains(&clef) {
            return Err(refus(fichier, clef, "champ inconnu"));
        }
        if out.iter().any(|(k, _)| k == clef) {
            return Err(refus(fichier, clef, "champ écrit deux fois"));
        }
        let v = if let Some(corps) = valeur.strip_prefix('[') {
            let Some(corps) = corps.strip_suffix(']') else {
                return Err(refus(fichier, clef, "liste sans crochet fermant"));
            };
            let mut items = Vec::new();
            for morceau in corps.split(',') {
                let m = morceau.trim();
                if m.is_empty() {
                    // `[]` seul est une liste vide ; une virgule de trop est une faute.
                    if corps.trim().is_empty() {
                        break;
                    }
                    return Err(refus(fichier, clef, "élément vide dans la liste"));
                }
                let Some(s) = chaine(m) else {
                    return Err(refus(
                        fichier,
                        clef,
                        &format!("élément illisible : « {m} » (chaîne entre guillemets attendue)"),
                    ));
                };
                items.push(s);
            }
            Valeur::Liste(items)
        } else if let Some(s) = chaine(valeur) {
            Valeur::Chaine(s)
        } else {
            return Err(refus(
                fichier,
                clef,
                &format!("valeur illisible : « {valeur} » (chaîne entre guillemets ou liste)"),
            ));
        };
        out.push((clef.to_string(), v));
    }
    Ok(out)
}

/// Lire un fichier de thème. `fichier` est son nom, `<id>.toml`.
pub fn lire_theme(fichier: &str, src: &str) -> Result<Theme, RefusTheme> {
    let Some(id) = fichier.strip_suffix(".toml") else {
        return Err(refus(fichier, "id", "le fichier doit s'appeler <id>.toml"));
    };
    if !id_valide(id) {
        return Err(refus(
            fichier,
            "id",
            &format!("identifiant « {id} » hors de [a-z0-9-]+ (1 à {ID_MAX} caractères)"),
        ));
    }
    let paires = lignes(fichier, src)?;
    let get = |c: &str| paires.iter().find(|(k, _)| k == c).map(|(_, v)| v);
    let texte = |c: &str| -> Result<Option<String>, RefusTheme> {
        match get(c) {
            None => Ok(None),
            Some(Valeur::Chaine(s)) => Ok(Some(s.clone())),
            Some(Valeur::Liste(_)) => {
                Err(refus(fichier, c, "une chaîne est attendue, pas une liste"))
            }
        }
    };
    let liste = |c: &str| -> Result<Vec<String>, RefusTheme> {
        match get(c) {
            None => Ok(Vec::new()),
            Some(Valeur::Liste(l)) => Ok(l.clone()),
            Some(Valeur::Chaine(_)) => {
                Err(refus(fichier, c, "une liste est attendue : [\"…\", …]"))
            }
        }
    };
    let nom = |c: &str| -> Result<String, RefusTheme> {
        match texte(c)? {
            Some(s) if !s.trim().is_empty() => Ok(s),
            _ => Err(refus(fichier, c, "obligatoire, et non vide")),
        }
    };
    let police = |c: &str| -> Result<Option<String>, RefusTheme> {
        let Some(s) = texte(c)? else { return Ok(None) };
        if s.trim().is_empty() || s.chars().count() > 80 || s.chars().any(char::is_control) {
            return Err(refus(
                fichier,
                c,
                "un nom de famille de police (1 à 80 caractères, sans caractère de contrôle)",
            ));
        }
        Ok(Some(s))
    };
    let couleur = |c: &str, v: &str| -> Result<(), RefusTheme> {
        if couleur_valide(v) {
            Ok(())
        } else {
            Err(refus(
                fichier,
                c,
                &format!("couleur « {v} » hors de #rrggbb (minuscules)"),
            ))
        }
    };

    let couverture_fond = texte("couverture.fond")?;
    if let Some(c) = &couverture_fond {
        couleur("couverture.fond", c)?;
    }
    let pages_fonds = liste("pages.fonds")?;
    if get("pages.fonds").is_some() && !(PALETTE_MIN..=PALETTE_MAX).contains(&pages_fonds.len()) {
        return Err(refus(
            fichier,
            "pages.fonds",
            &format!(
                "{} couleur(s) : une palette en compte de {PALETTE_MIN} à {PALETTE_MAX}",
                pages_fonds.len()
            ),
        ));
    }
    for c in &pages_fonds {
        couleur("pages.fonds", c)?;
    }
    let pages_regle = match texte("pages.regle")?.as_deref() {
        None => None,
        Some("uni") => Some(Regle::Uni),
        Some("alterne") => Some(Regle::Alterne),
        Some("aucun") => Some(Regle::Aucun),
        Some(autre) => {
            return Err(refus(
                fichier,
                "pages.regle",
                &format!("« {autre} » : uni, alterne ou aucun"),
            ))
        }
    };
    if pages_regle.is_some() && pages_fonds.is_empty() {
        return Err(refus(
            fichier,
            "pages.regle",
            "une règle sans palette (pages.fonds) ne répartit rien",
        ));
    }
    let legendes = match texte("legendes")?.as_deref() {
        None => None,
        Some("date") => Some(LegendesTheme::Date),
        Some("lieu") => Some(LegendesTheme::Lieu),
        Some("date-lieu") => Some(LegendesTheme::DateLieu),
        Some("rien") => Some(LegendesTheme::Rien),
        Some(autre) => {
            return Err(refus(
                fichier,
                "legendes",
                &format!("« {autre} » : date, lieu, date-lieu ou rien"),
            ))
        }
    };
    let densite = match texte("densite")?.as_deref() {
        None => None,
        Some("aeree") => Some(Densite::Aeree),
        Some("equilibree") => Some(Densite::Equilibree),
        Some("dense") => Some(Densite::Dense),
        Some(autre) => {
            return Err(refus(
                fichier,
                "densite",
                &format!("« {autre} » : aeree, equilibree ou dense"),
            ))
        }
    };
    let ornements = liste("ornements")?;
    for o in &ornements {
        if crate::ornement::par_id(o).is_none() {
            return Err(refus(
                fichier,
                "ornements",
                &format!("« {o} » n'est pas dans le pack d'ornements"),
            ));
        }
    }
    let stickers = liste("stickers")?;
    for s in &stickers {
        if !id_valide(s) {
            return Err(refus(
                fichier,
                "stickers",
                &format!("identifiant « {s} » hors de [a-z0-9-]+"),
            ));
        }
    }

    let carnet = texte("carnet")?;
    if let Some(k) = &carnet {
        if crate::gabarit::style_carnet(k).is_none() {
            let styles: Vec<String> = crate::gabarit::CARNET_STYLES
                .iter()
                .map(|&s| crate::gabarit::nom_style_carnet(s))
                .collect();
            return Err(refus(
                fichier,
                "carnet",
                &format!("« {k} » : {}", styles.join(" ou ")),
            ));
        }
    }

    Ok(Theme {
        id: id.to_string(),
        nom_fr: nom("nom.fr")?,
        nom_en: nom("nom.en")?,
        police_texte: police("police.texte")?,
        police_titres: police("police.titres")?,
        couverture_fond,
        pages_fonds,
        pages_regle,
        legendes,
        densite,
        ornements,
        stickers,
        carnet,
    })
}

/// La face du livre et celles des thèmes, pour les tests qui mesurent un texte
/// dans tout ce qu'un album peut porter.
#[cfg(test)]
pub(crate) fn faces_des_tests() -> Vec<(&'static str, crate::font::Embarquee)> {
    let mut faces = vec![(
        "livre",
        crate::font::Embarquee::depuis(crate::font::FONT_DATA.to_vec(), 0).unwrap(),
    )];
    for famille in [
        "Cormorant Garamond",
        "EB Garamond",
        "Fraunces",
        "Nunito",
        "Caveat",
        "Work Sans",
    ] {
        let octets = crate::theme::face_embarquee(famille).expect(famille);
        faces.push((
            famille,
            crate::font::Embarquee::depuis(octets.to_vec(), 0).unwrap(),
        ));
    }
    faces
}

#[cfg(test)]
mod tests;
