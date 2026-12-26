//! Ce qu'une main pose sur une page, et la façon de le nommer : le catalogue des
//! stickers et des ornements, et la pose d'un bloc, d'un ornement ou d'un
//! sticker **par son identifiant**, comme `poser` d'`App.tsx` : le moteur sait
//! le rapport du dessin et la boîte de la page, l'appelant n'a ni l'un ni l'autre
//! à fournir.
//!
//! Le TypeScript ne vérifie jamais qu'un ornement ou un sticker existe : c'est
//! le sélecteur qui les propose. Une IA écrit un identifiant, donc ces
//! fonctions-ci le vérifient, et refusent un nom que le catalogue ne connaît pas.

use super::objets::{
    add_carte, add_objet, add_ornement, add_sticker, gardes_de_pose, page_de_pose,
};
use super::{planche, ErreurEdition};
use crate::model::Album;
use crate::ornement::{self, PACK_INTERNE};
use crate::pdf::Point;
use crate::sticker::{self, PACK_DE_TEST};
use crate::theme;
use serde::Serialize;

/// Un sticker que l'utilisateur peut poser. Le pack d'essai du moteur n'y est
/// jamais : le sélecteur ne le propose pas.
#[derive(Debug, Clone, Serialize)]
pub struct EntreeSticker {
    pub pack: String,
    pub id: String,
    pub titre_fr: String,
    pub titre_en: String,
    /// Largeur sur hauteur de son dessin : celle que sa boîte garde.
    pub rapport: f64,
    /// Largeur et hauteur naturelles du `viewBox` (unités du dessin).
    pub largeur: f64,
    pub hauteur: f64,
    /// Les thèmes qui le proposent en premier (vide : « tous les stickers »).
    pub themes: Vec<String>,
}

/// Un ornement du pack `colophon`.
#[derive(Debug, Clone, Serialize)]
pub struct EntreeOrnement {
    pub pack: String,
    pub id: String,
    /// `fleuron`, `filet` ou `separateur`.
    pub famille: &'static str,
    pub titre_fr: String,
    pub titre_en: String,
    pub rapport: f64,
    pub largeur: f64,
    pub hauteur: f64,
    pub themes: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Catalogue {
    pub stickers: Vec<EntreeSticker>,
    pub ornements: Vec<EntreeOrnement>,
}

/// Tout ce qu'une IA peut poser sur une planche en dehors du texte : les
/// stickers du pack livré avec les thèmes qui les mettent en avant, les
/// ornements du pack `colophon` (fleurons, filets, séparateurs). L'ordre est
/// celui des packs.
pub fn catalogue() -> Catalogue {
    let themes = theme::themes();
    let de_themes = |id: &str, liste: fn(&theme::Theme) -> &Vec<String>| -> Vec<String> {
        themes
            .iter()
            .filter(|t| liste(t).iter().any(|x| x == id))
            .map(|t| t.id.clone())
            .collect()
    };
    Catalogue {
        stickers: sticker::exposes()
            .into_iter()
            .map(|s| EntreeSticker {
                pack: s.pack.clone(),
                id: s.id.clone(),
                titre_fr: s.titre_fr.clone(),
                titre_en: s.titre_en.clone(),
                rapport: s.dessin.rapport(),
                largeur: s.dessin.viewbox[2],
                hauteur: s.dessin.viewbox[3],
                themes: de_themes(&s.id, |t| &t.stickers),
            })
            .collect(),
        ornements: ornement::pack()
            .iter()
            .map(|o| EntreeOrnement {
                pack: PACK_INTERNE.to_string(),
                id: o.id.clone(),
                famille: o.famille.code(),
                titre_fr: o.titre_fr.clone(),
                titre_en: o.titre_en.clone(),
                rapport: o.dessin.rapport(),
                largeur: o.dessin.viewbox[2],
                hauteur: o.dessin.viewbox[3],
                themes: de_themes(&o.id, |t| &t.ornements),
            })
            .collect(),
    }
}

/// Où un objet neuf se pose : la page visée (`droite`, ou aucune), refusée sur
/// la page collée dans la couverture (`pages_simples` : le profil d'impression
/// relie page par page).
fn cible(
    album: &Album,
    at: usize,
    pages_simples: bool,
    droite: Option<bool>,
) -> Result<super::Gardes, ErreurEdition> {
    planche(album, at)?;
    let droite =
        page_de_pose(at, pages_simples, droite).ok_or(ErreurEdition::PageCollee { planche: at })?;
    gardes_de_pose(album, at, droite)
}

/// `poser(addObjet)` : un bloc de texte vide, sur la page visée.
pub fn poser_bloc(
    album: &Album,
    at: usize,
    pages_simples: bool,
    droite: Option<bool>,
    point: Option<Point>,
) -> Result<Album, ErreurEdition> {
    let g = cible(album, at, pages_simples, droite)?;
    add_objet(album, at, &g.page, &g.photos, point)
}

/// `poser(addCarte)` : la carte des photos, sur la page visée entière (C-s4).
/// **Jamais sur la planche entière** : aucune image ne traverse le pli. Le
/// rapport est celui du dessin (`carte::infos_de_l_album`).
pub fn poser_carte(
    album: &Album,
    at: usize,
    pages_simples: bool,
    droite: Option<bool>,
    rapport: f64,
) -> Result<Album, ErreurEdition> {
    let g = cible(album, at, pages_simples, droite)?;
    add_carte(album, at, &g.page, rapport)
}

/// `poser(addOrnement)` : un ornement du pack `colophon`, par son identifiant.
pub fn poser_ornement(
    album: &Album,
    at: usize,
    id: &str,
    pages_simples: bool,
    droite: Option<bool>,
    point: Option<Point>,
) -> Result<Album, ErreurEdition> {
    let o = ornement::par_id(id).ok_or_else(|| ErreurEdition::OrnementInconnu(id.to_string()))?;
    let g = cible(album, at, pages_simples, droite)?;
    add_ornement(
        album,
        at,
        &g.page,
        PACK_INTERNE,
        &o.id,
        o.dessin.rapport(),
        &g.photos,
        point,
    )
}

/// `poser(addSticker)` : un sticker du pack livré, par son pack et son
/// identifiant. Le pack d'essai du moteur est refusé comme il l'est au sélecteur.
pub fn poser_sticker(
    album: &Album,
    at: usize,
    pack: &str,
    id: &str,
    pages_simples: bool,
    droite: Option<bool>,
    point: Option<Point>,
) -> Result<Album, ErreurEdition> {
    let s = sticker::par_id(pack, id)
        .filter(|s| s.pack != PACK_DE_TEST)
        .ok_or_else(|| ErreurEdition::StickerInconnu {
            pack: pack.to_string(),
            id: id.to_string(),
        })?;
    let g = cible(album, at, pages_simples, droite)?;
    add_sticker(
        album,
        at,
        &g.page,
        &s.pack,
        &s.id,
        s.dessin.rapport(),
        &g.photos,
        point,
    )
}
