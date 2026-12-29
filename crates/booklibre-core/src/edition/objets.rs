//! Les gestes des objets libres : blocs de texte, ornements, stickers. Port de
//! la section « les objets libres » d'`edits.ts`, geste pour geste, avec la
//! géométrie de `scene.ts` dont ils dépendent (le pli, la marge, la naissance
//! hors des photos), **réutilisée** de [`crate::scene`] là où le moteur l'avait
//! déjà (`recouvre`, `hors_marge`, `corners`) et ajoutée là-bas sinon
//! (`retenir_au_pli`, `cote_de`, `tailler`).
//!
//! Comme en TypeScript, ces gestes ne **décident** pas qu'une boîte a le droit
//! d'être là : le pli et la coupe se jugent à l'appelant (la souris, le
//! collage), qui les fait passer par [`crate::scene`]. Ils reçoivent donc de
//! quoi poser : la boîte de contenu de la page (`page`), les cases photo à
//! éviter (`photos`) et la géométrie de la planche (`g`), tous en repère moteur
//! (origine en bas à gauche), que [`gardes_de_pose`] calcule d'un album.

use super::{avec_planche, est_blanc_js, fini, planche, touche, ErreurEdition};
use crate::model::{Album, Contenu, Objet, Spread};
use crate::pdf::{self, Point, Rect, SpreadGeometry};
use crate::scene::{self, Cote};

/// La taille de corps d'un bloc neuf. Le corps du titre de couverture, le plus
/// gros que le livre emploie : un bloc se dessine à sa taille d'impression.
pub const OBJET_TAILLE_PT: f64 = 26.0;
/// La part de la largeur de page qu'un bloc neuf occupe.
const OBJET_PART: f64 = 0.6;
/// Le décalage en cascade d'un bloc posé quand la planche en porte déjà.
const OBJET_CASCADE_MM: f64 = 4.0;
/// La part de la largeur de page qu'un ornement ou un sticker neuf occupe.
pub const ORNEMENT_PART: f64 = 1.0 / 3.0;
/// Le côté de la grille des positions candidates de la naissance.
const NAISSANCE_GRILLE: usize = 24;
/// Le décalage d'une copie posée sur la planche de son original.
const COPIE_DECALAGE_MM: f64 = OBJET_CASCADE_MM;

/// Ce que le TypeScript appelle `gardesDePose` : la boîte de contenu de la page
/// où un objet naît, et les cases photo de la planche, **bord et angle d'une
/// case carnet compris**, en repère moteur.
#[derive(Debug, Clone)]
pub struct Gardes {
    pub page: Rect,
    pub photos: Vec<Rect>,
}

/// `gardesDePose` d'`App.tsx`. Le TypeScript passe par le repère de l'écran
/// (origine en haut) puis revient : un double retournement n'est pas toujours
/// l'identité en flottant, et c'est le nombre qu'il écrit dans l'album, donc
/// celui-ci le refait.
pub fn gardes_de_pose(album: &Album, at: usize, droite: bool) -> Result<Gardes, ErreurEdition> {
    let s = planche(album, at)?;
    let g = pdf::geometry(album);
    let page = scene::retourner_boite(&pdf::page_box(droite, &g), &g);
    let photos = if s.slots.is_empty() {
        Vec::new()
    } else {
        pdf::cases_de(s, &g)
            .iter()
            .map(|c| {
                // Le moteur donne son repère ; l'écran, retourné ; la main, de
                // nouveau retourné. Un carnet prend sa boîte tournée, bord compris.
                let ecran = scene::retourner_boite(&c.rect, &g);
                let boite = if c.angle == 0.0 && c.bord_mm == 0.0 {
                    ecran
                } else {
                    scene::emprise(&ecran, c.angle, c.bord_mm)
                };
                scene::retourner_boite(&boite, &g)
            })
            .collect()
    };
    Ok(Gardes { page, photos })
}

/// `pageDePose` : la page où un bloc ou un ornement naît, `Some(droite)`, ou
/// `None` quand la pose vise la page collée dans la couverture et se refuse.
/// Sans page visée, la gauche d'hier, sauf sur la page collée où c'est la
/// droite : rien n'y a été lâché, il n'y a rien à refuser.
///
/// `pages_simples` est ce que le profil d'impression dit de la reliure
/// (`pages_simples` de `printer`) ; sans profil, faux : un profil encore
/// inconnu ne refuse rien.
pub fn page_de_pose(planche: usize, pages_simples: bool, droite: Option<bool>) -> Option<bool> {
    match droite {
        None => Some(page_collee(planche, pages_simples)),
        Some(false) if page_collee(planche, pages_simples) => None,
        Some(d) => Some(d),
    }
}

/// `gaucheCollee` : ce point de la planche tombe-t-il sur la page collée dans la
/// couverture ? `x` en millimètres de la planche, fond perdu compris.
pub fn gauche_collee(planche: usize, pages_simples: bool, x: f64, g: &SpreadGeometry) -> bool {
    page_collee(planche, pages_simples) && x < g.media_w / 2.0
}

fn page_collee(planche: usize, pages_simples: bool) -> bool {
    planche == 0 && pages_simples
}

fn objet_de(planche: &Spread, index: usize, at: usize) -> Result<&Objet, ErreurEdition> {
    planche
        .objets
        .get(index)
        .ok_or(ErreurEdition::ObjetInconnu {
            planche: at,
            index,
            total: planche.objets.len(),
        })
}

fn objet_fini(o: &Objet) -> Result<(), ErreurEdition> {
    fini(o.x, "x")?;
    fini(o.y, "y")?;
    fini(o.w, "w")?;
    fini(o.h, "h")?;
    fini(o.angle, "angle")
}

fn rect_de(o: &Objet) -> Rect {
    Rect {
        x: o.x,
        y: o.y,
        w: o.w,
        h: o.h,
    }
}

fn dans_boite(contenu: Contenu, r: Rect) -> Objet {
    Objet {
        x: r.x,
        y: r.y,
        w: r.w,
        h: r.h,
        angle: 0.0,
        contenu,
        couleur: None,
        police: None,
    }
}

fn rect_fini(r: &Rect, quoi: &'static str) -> Result<(), ErreurEdition> {
    for v in [r.x, r.y, r.w, r.h] {
        fini(v, quoi)?;
    }
    Ok(())
}

/// Poser un objet au bout de la pile de la planche, la planche marquée éditée.
fn empiler_brut(album: &Album, at: usize, objet: Objet) -> Album {
    let mut s = album.spreads[at].clone();
    s.objets.push(objet);
    avec_planche(album, at, Some(touche(s)))
}

/// `addObjet` : poser un bloc de texte vide sur une planche.
///
/// **Il naît dans la boîte de contenu de la page**, centré, à 60 % de sa
/// largeur : jamais à cheval sur le pli, jamais hors de la marge, par
/// construction. Chaque bloc suivant descend d'un cran vers la droite, comme une
/// fenêtre dupliquée, et le cran s'arrête au bord de la boîte. Il évite les
/// cases photo quand l'appelant les donne ; sans photo, il ne bouge pas d'un
/// millimètre. `a` est le point du clic droit, repère moteur, quand le bloc naît
/// du menu : son coin haut gauche s'y pose.
pub fn add_objet(
    album: &Album,
    at: usize,
    page: &Rect,
    photos: &[Rect],
    a: Option<Point>,
) -> Result<Album, ErreurEdition> {
    let s = planche(album, at)?;
    rect_fini(page, "page")?;
    let h = (OBJET_TAILLE_PT / (72.0 / 25.4)) * 1.35 * 3.0;
    let r = naissance(page, page.w * OBJET_PART, h, s.objets.len(), photos, a)?;
    Ok(empiler_brut(
        album,
        at,
        dans_boite(
            Contenu::Texte {
                texte: String::new(),
                taille_pt: OBJET_TAILLE_PT,
                interligne_mm: None,
                alignement: Default::default(),
                chapitre: false,
            },
            r,
        ),
    ))
}

/// `addOrnement` : poser un ornement du pack sur une planche, au tiers de la
/// page, hors des cases photo. **La boîte garde le rapport du dessin dès la
/// naissance** (`rapport` : largeur sur hauteur du `viewBox`), donc le pli et la
/// coupe mesurent exactement ce qui s'imprime.
// Huit arguments, ceux d'`edits.ts` dans le même ordre : un port ne réorganise pas
// la signature qu'il garde en parité.
#[allow(clippy::too_many_arguments)]
pub fn add_ornement(
    album: &Album,
    at: usize,
    page: &Rect,
    pack: &str,
    id: &str,
    rapport: f64,
    photos: &[Rect],
    a: Option<Point>,
) -> Result<Album, ErreurEdition> {
    let contenu = Contenu::Ornement {
        pack: pack.into(),
        id: id.into(),
    };
    add_dessin(album, at, page, contenu, rapport, photos, a)
}

/// `addSticker` : la naissance d'un ornement, pour un sticker d'un pack. Il n'a
/// pas de couleur : il garde les siennes.
// Huit arguments, ceux d'`edits.ts` dans le même ordre : un port ne réorganise pas
// la signature qu'il garde en parité.
#[allow(clippy::too_many_arguments)]
pub fn add_sticker(
    album: &Album,
    at: usize,
    page: &Rect,
    pack: &str,
    id: &str,
    rapport: f64,
    photos: &[Rect],
    a: Option<Point>,
) -> Result<Album, ErreurEdition> {
    let contenu = Contenu::Sticker {
        pack: pack.into(),
        id: id.into(),
    };
    add_dessin(album, at, page, contenu, rapport, photos, a)
}

/// `addCarte` : poser la carte des photos de l'album sur une page (C-s4). **Elle
/// prend la page entière** : la plus grande boîte au rapport du dessin qui tient
/// dans `page` (la boîte de contenu de la page visée), centrée, comme la page
/// « Destinations » de la composition. Le rapport arrive en nombre : le dessin
/// dépend des photos sur le disque, que le geste ne lit pas.
pub fn add_carte(
    album: &Album,
    at: usize,
    page: &Rect,
    rapport: f64,
) -> Result<Album, ErreurEdition> {
    planche(album, at)?;
    if !(rapport.is_finite() && rapport > 0.0) {
        return Err(ErreurEdition::RapportInvalide(rapport));
    }
    rect_fini(page, "page")?;
    let w = page.w.min(page.h * rapport);
    let h = w / rapport;
    let r = Rect {
        x: page.x + (page.w - w) / 2.0,
        y: page.y + (page.h - h) / 2.0,
        w,
        h,
    };
    Ok(empiler_brut(
        album,
        at,
        dans_boite(Contenu::carte_des_photos(), r),
    ))
}

/// `tenirDansSaPage` : une boîte qui vient de changer de forme, ramenée dans la
/// boîte de contenu de sa page, ou dans la place qu'elle prenait déjà au-delà
/// (`avant` : une carte tirée à la main dans la marge y reste). Trop grande, elle
/// rétrécit autour de son centre ; puis elle se translate. Tournée, c'est son
/// emprise qui compte.
fn tenir_dans_sa_page(r: &Rect, avant: &Rect, angle: f64, page: &Rect) -> Rect {
    let a = scene::emprise(avant, angle, 0.0);
    let (x0, y0) = (page.x.min(a.x), page.y.min(a.y));
    let x1 = (page.x + page.w).max(a.x + a.w);
    let y1 = (page.y + page.h).max(a.y + a.h);
    let mut b = Rect {
        x: r.x,
        y: r.y,
        w: r.w,
        h: r.h,
    };
    let mut e = scene::emprise(&b, angle, 0.0);
    let k = 1.0_f64.min((x1 - x0) / e.w).min((y1 - y0) / e.h);
    if k < 1.0 {
        b.x += (b.w * (1.0 - k)) / 2.0;
        b.y += (b.h * (1.0 - k)) / 2.0;
        b.w *= k;
        b.h *= k;
        e = scene::emprise(&b, angle, 0.0);
    }
    if e.x + e.w > x1 {
        b.x -= e.x + e.w - x1;
    } else if e.x < x0 {
        b.x += x0 - e.x;
    }
    if e.y + e.h > y1 {
        b.y -= e.y + e.h - y1;
    } else if e.y < y0 {
        b.y += y0 - e.y;
    }
    b
}

/// `setCarte` : les réglages d'une carte (C-s4), normalisés
/// ([`crate::carte::ReglagesCarte::normalise`]). Quand le dessin change de forme
/// (un lieu masqué déplace le cadrage automatique), `rapport` est le nouveau :
/// la boîte le prend **autour du même centre et à la même surface**, puis rentre
/// dans sa page si elle en sort ([`tenir_dans_sa_page`]) : elle ne traverse
/// jamais le pli. Les mêmes réglages et le même rapport : l'album est rendu tel
/// quel.
pub fn set_carte(
    album: &Album,
    at: usize,
    index: usize,
    reglages: &crate::carte::ReglagesCarte,
    rapport: Option<f64>,
) -> Result<Album, ErreurEdition> {
    let s = planche(album, at)?;
    let o = objet_de(s, index, at)?;
    let Contenu::Carte { source, .. } = &o.contenu else {
        return Err(ErreurEdition::PasUneCarte { planche: at, index });
    };
    if let Some(r) = rapport {
        if !(r.is_finite() && r > 0.0) {
            return Err(ErreurEdition::RapportInvalide(r));
        }
    }
    let mut suite = o.clone();
    suite.contenu = Contenu::Carte {
        source: source.clone(),
        reglages: reglages.clone().normalise(),
    };
    if let Some(r) = rapport {
        if (o.w / o.h - r).abs() > 1e-9 {
            let aire = o.w * o.h;
            let (cx, cy) = (o.x + o.w / 2.0, o.y + o.h / 2.0);
            suite.w = (aire * r).sqrt();
            suite.h = (aire / r).sqrt();
            suite.x = cx - suite.w / 2.0;
            suite.y = cy - suite.h / 2.0;
            let g = pdf::geometry(album);
            let droite = scene::cote_de(&rect_de(o), &g) == Cote::Droite;
            let page = gardes_de_pose(album, at, droite)?.page;
            let tenue = tenir_dans_sa_page(&rect_de(&suite), &rect_de(o), o.angle, &page);
            (suite.x, suite.y, suite.w, suite.h) = (tenue.x, tenue.y, tenue.w, tenue.h);
        }
    }
    if suite == *o {
        return Ok(album.clone());
    }
    let mut s = s.clone();
    s.objets[index] = suite;
    Ok(avec_planche(album, at, Some(touche(s))))
}

fn add_dessin(
    album: &Album,
    at: usize,
    page: &Rect,
    contenu: Contenu,
    rapport: f64,
    photos: &[Rect],
    a: Option<Point>,
) -> Result<Album, ErreurEdition> {
    let s = planche(album, at)?;
    if !(rapport.is_finite() && rapport > 0.0) {
        return Err(ErreurEdition::RapportInvalide(rapport));
    }
    rect_fini(page, "page")?;
    // Le tiers commande, sauf quand la hauteur qui en découle sortirait de la
    // page : alors c'est la hauteur qui commande et la largeur suit.
    let mut w = page.w * ORNEMENT_PART;
    let mut h = w / rapport;
    if h > page.h {
        h = page.h;
        w = h * rapport;
    }
    let r = naissance(page, w, h, s.objets.len(), photos, a)?;
    Ok(empiler_brut(album, at, dans_boite(contenu, r)))
}

/// Où une boîte neuve se pose : à sa place d'hier, ou à la position libre la
/// plus proche quand elle y recouvrirait une photo. **Aucune position libre :
/// c'est la place d'hier qui sert**, et on pose quand même.
fn naissance(
    page: &Rect,
    w: f64,
    h: f64,
    rang: usize,
    photos: &[Rect],
    a: Option<Point>,
) -> Result<Rect, ErreurEdition> {
    for p in photos {
        rect_fini(p, "photos")?;
    }
    let cran = rang as f64 * OBJET_CASCADE_MM;
    let depart = match a {
        Some(a) => {
            fini(a.x, "point.x")?;
            fini(a.y, "point.y")?;
            Rect {
                x: page.x.max((page.x + page.w - w).min(a.x)),
                y: page.y.max((page.y + page.h - h).min(a.y - h)),
                w,
                h,
            }
        }
        None => Rect {
            x: (page.x + (page.w - w) / 2.0 + cran).min(page.x + page.w - w),
            y: (page.y + (page.h - h) / 2.0 - cran).max(page.y),
            w,
            h,
        },
    };
    Ok(hors_des_photos(depart, 0.0, page, photos))
}

/// La position libre la plus proche de `depart`, cherchée sur une grille dans la
/// boîte de page. Sans photo ou déjà libre, `depart` ; sans place libre, `depart`
/// aussi. `angle_photos` vaut zéro : une case ne se tourne jamais ici.
///
/// Les boîtes sont en repère moteur et [`scene::recouvre`] tourne dans ce
/// repère : l'angle y entre tel quel. L'app (`edits.ts::horsDesPhotos`) nie le
/// sien pour la même raison, `recouvre` de `scene.ts` tournant dans le repère de
/// l'écran : avant le correctif de V2-s3, un bloc de +30° y était jugé comme un
/// bloc de -30° (écart 15 de `docs/mcp-v2-notes.md`).
fn hors_des_photos(depart: Rect, angle: f64, page: &Rect, photos: &[Rect]) -> Rect {
    if photos.is_empty() {
        return depart;
    }
    let (w, h) = (depart.w, depart.h);
    let libre = |r: &Rect| !photos.iter().any(|p| scene::recouvre(r, angle, p, 0.0));
    if libre(&depart) {
        return depart;
    }
    let jeu_x = (page.w - w).max(0.0);
    let jeu_y = (page.h - h).max(0.0);
    let mut candidats: Vec<Rect> = Vec::with_capacity(NAISSANCE_GRILLE * NAISSANCE_GRILLE);
    for i in 0..NAISSANCE_GRILLE {
        for j in 0..NAISSANCE_GRILLE {
            let t = i as f64 / (NAISSANCE_GRILLE - 1) as f64;
            let u = j as f64 / (NAISSANCE_GRILLE - 1) as f64;
            candidats.push(Rect {
                x: page.x + jeu_x * t,
                y: page.y + jeu_y * u,
                w,
                h,
            });
        }
    }
    let loin = |r: &Rect| (r.x - depart.x).powi(2) + (r.y - depart.y).powi(2);
    // Un tri stable, comme `Array.prototype.sort`.
    candidats.sort_by(|a, b| loin(a).total_cmp(&loin(b)));
    candidats.into_iter().find(libre).unwrap_or(depart)
}

/// Une copie n'est jamais le titre du chapitre : une planche n'en a qu'un.
pub(super) fn sans_titre(mut o: Objet) -> Objet {
    if let Contenu::Texte { chapitre, .. } = &mut o.contenu {
        *chapitre = false;
    }
    o
}

/// Un décalage de copie : vers le bas à droite à l'écran, comme la cascade.
fn decaler(o: &Objet) -> Objet {
    let o = &sans_titre(o.clone());
    Objet {
        x: o.x + COPIE_DECALAGE_MM,
        y: o.y - COPIE_DECALAGE_MM,
        ..o.clone()
    }
}

/// `empiler` : poser un objet au-dessus de tout, retenu au pli du côté où il se
/// tenait avant de bouger.
fn empiler(album: &Album, at: usize, objet: Objet, cote: Cote, g: &SpreadGeometry) -> Album {
    let tenu = scene::retenir_au_pli(&rect_de(&objet), objet.angle, g, cote);
    empiler_brut(album, at, Objet { x: tenu.x, ..objet })
}

/// `pasteObjet` : coller un objet reçu du presse-papier sur une planche.
///
/// **Sur sa propre planche (`de == Some(at)`) il est décalé de 4 mm**, pour
/// qu'on voie la copie ; ailleurs il garde sa place. Puis il passe par les gardes
/// de la naissance : hors des photos (`cases`) quand la page a de la place, et
/// retenu au pli du côté où il se tenait. `boite_page` est la boîte de contenu de
/// la page où l'objet se tient.
pub fn paste_objet(
    album: &Album,
    at: usize,
    colle: &Objet,
    de: Option<usize>,
    cases: &[Rect],
    boite_page: &Rect,
    g: &SpreadGeometry,
) -> Result<Album, ErreurEdition> {
    planche(album, at)?;
    objet_fini(colle)?;
    rect_fini(boite_page, "page")?;
    for c in cases {
        rect_fini(c, "cases")?;
    }
    let decale = if de == Some(at) {
        decaler(colle)
    } else {
        sans_titre(colle.clone())
    };
    let libre = hors_des_photos(rect_de(&decale), decale.angle, boite_page, cases);
    let cote = scene::cote_de(&rect_de(colle), g);
    Ok(empiler(
        album,
        at,
        Objet {
            x: libre.x,
            y: libre.y,
            ..decale
        },
        cote,
        g,
    ))
}

/// `duplicateObjet` : dupliquer un objet sur sa planche, la copie décalée de
/// 4 mm, au-dessus de tout, retenue au pli. Elle ne fuit pas les photos : un
/// bloc posé sur une photo exprès se duplique à côté de lui.
pub fn duplicate_objet(
    album: &Album,
    at: usize,
    index: usize,
    g: &SpreadGeometry,
) -> Result<Album, ErreurEdition> {
    let objet = objet_de(planche(album, at)?, index, at)?;
    let cote = scene::cote_de(&rect_de(objet), g);
    Ok(empiler(album, at, decaler(objet), cote, g))
}

/// `nudgeObjet` : pousser un objet au clavier, en millimètres du repère du
/// fichier (y vers le haut). Le pli bute comme à la souris, du côté où l'objet se
/// tenait avant l'appui ; la marge ne fait qu'avertir, et c'est l'appelant qui
/// le dit ([`scene::hors_marge`]). Au butoir, rien ne bouge et l'album rendu est
/// le même : un appui qui ne déplace rien n'est pas un pas d'annulation.
pub fn nudge_objet(
    album: &Album,
    at: usize,
    index: usize,
    dx: f64,
    dy: f64,
    g: &SpreadGeometry,
) -> Result<Album, ErreurEdition> {
    let objet = objet_de(planche(album, at)?, index, at)?;
    fini(dx, "dx")?;
    fini(dy, "dy")?;
    let bouge = Objet {
        x: objet.x + dx,
        y: objet.y + dy,
        ..objet.clone()
    };
    let tenu = scene::retenir_au_pli(
        &rect_de(&bouge),
        objet.angle,
        g,
        scene::cote_de(&rect_de(objet), g),
    );
    if tenu.x == objet.x && bouge.y == objet.y {
        return Ok(album.clone());
    }
    set_objet(album, at, index, Objet { x: tenu.x, ..bouge })
}

/// `setObjet` : remplacer un objet libre, boîte et angle compris. Le seul chemin
/// par lequel un geste atterrit : glisser, redimensionner et tourner rendent tous
/// une boîte, et c'est celle-là qu'on écrit. **Rien n'y est contrôlé**, comme en
/// TypeScript, sauf qu'un nombre qui n'en est pas un est refusé : ni taille
/// minimale, ni pli, ni marge.
///
/// Un bloc titre emporte le nom du chapitre, et une planche n'en a qu'un : un
/// autre bloc qui tenait le rôle le perd. Un bloc encore vide qui prend le rôle
/// prend le nom que la planche porte déjà. Un bloc qui le rend laisse le nom,
/// et la petite légende s'imprime de nouveau.
pub fn set_objet(
    album: &Album,
    at: usize,
    index: usize,
    mut objet: Objet,
) -> Result<Album, ErreurEdition> {
    let s = planche(album, at)?;
    objet_de(s, index, at)?;
    objet_fini(&objet)?;
    let mut s = s.clone();
    let titre = s.bloc_titre();
    if let Contenu::Texte {
        chapitre: true,
        texte,
        ..
    } = &mut objet.contenu
    {
        let nom = nom_de_chapitre(texte);
        match &s.caption {
            Some(c) if nom.is_none() && titre != Some(index) => *texte = c.clone(),
            _ => s.caption = nom,
        }
        s.objets = s.objets.into_iter().map(sans_titre).collect();
    }
    s.objets[index] = objet;
    Ok(avec_planche(album, at, Some(touche(s))))
}

/// `nomDeChapitre` : le texte d'un bloc titre lu comme un nom de chapitre, sur
/// une ligne. Vide, il n'y a pas de chapitre.
fn nom_de_chapitre(texte: &str) -> Option<String> {
    let mots: Vec<&str> = texte
        .split(est_blanc_js)
        .filter(|m| !m.is_empty())
        .collect();
    (!mots.is_empty()).then(|| mots.join(" "))
}

/// `setObjetTexte` : le texte d'un bloc. Vide est une valeur : un bloc sans texte
/// reste un objet qu'on peut déplacer et dans lequel on reviendra taper. Un
/// ornement n'a pas de texte, et lui en poser un est refusé. Le même texte :
/// l'album est rendu tel quel.
pub fn set_objet_texte(
    album: &Album,
    at: usize,
    index: usize,
    texte: &str,
) -> Result<Album, ErreurEdition> {
    let objet = objet_de(planche(album, at)?, index, at)?;
    let Contenu::Texte { texte: actuel, .. } = &objet.contenu else {
        return Err(ErreurEdition::PasUnBloc { planche: at, index });
    };
    if actuel == texte {
        return Ok(album.clone());
    }
    let mut suite = objet.clone();
    if let Contenu::Texte { texte: t, .. } = &mut suite.contenu {
        *t = texte.to_string();
    }
    set_objet(album, at, index, suite)
}

/// `removeObjet` : retirer un objet libre. Les objets qui le suivaient remontent
/// d'un rang, donc d'une profondeur : leur ordre est leur profondeur.
pub fn remove_objet(album: &Album, at: usize, index: usize) -> Result<Album, ErreurEdition> {
    let s = planche(album, at)?;
    objet_de(s, index, at)?;
    let mut s = s.clone();
    s.objets.remove(index);
    Ok(avec_planche(album, at, Some(touche(s))))
}
