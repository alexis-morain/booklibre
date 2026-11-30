//! Spread composition: turn each chapter's photo run into a sequence of
//! templated spreads. Deterministic, tuned by simple rules on count,
//! orientation and score, and constrained by the linter's hard counters:
//! a portrait never lands in a landscape cell, faces stay clear of crop
//! edges, near-duplicates never share a spread, chapters open strong.
//!
//! One hard rule: no image ever crosses the fold. A photo printed across the
//! double page loses its middle to the binding, so the widest an image gets
//! is one full page.

use crate::analyze;
use crate::audit::{
    ASPECT_BETRAYAL, DUP_HAMMING, DUP_PHASH, FACE_MARGIN, FACE_MIN_SHARE, MIN_EFFECTIVE_PPI,
    OPENING_MIN_PHOTOS, SCENE_SPREAD_COLOR, SCENE_SPREAD_SECONDS,
};
use crate::gabarit;
use crate::model::{Album, Slot, Spread};
use crate::pdf::{self, Rect, SpreadGeometry};
use crate::pipeline::{Chapter, Photo};
use crate::print;

/// Score above which a photo qualifies for a page of its own,
/// expressed as a quantile of the chapter's scores.
const FEATURE_QUANTILE: f64 = 0.9;

/// A cover-crop that throws away more than this much of the frame is a
/// butchered photo: give it margins instead of a full page.
const MIN_VISIBLE: f64 = 0.72;

/// A chapter opens on a photo from this top quantile of its own scores.
/// Same bar as the linter's ouverture_faible counter.
const OPENING_QUANTILE: f64 = 0.75;

/// How far ahead the forced promotion may pull a full-page photo from.
const FULL_SEARCH_WINDOW: usize = 4;
/// How far ahead the chunker may regroup photos of the same aspect class,
/// so extreme formats (18,5:9 des téléphones) still find a partner.
const GROUP_WINDOW: usize = 8;
/// Never a fourth spread of the same template family in a row.
const REPEAT_LIMIT: usize = 3;
/// Les planches que la famille carnet peut prendre : de deux à quatre photos
/// (le banc n'en retient aucune de six, et huit cases penchées ne se lisent
/// plus). Une photo seule reste droite : un panorama ou un grand format s'y
/// prête mieux, et un carnet d'une photo n'est pas une disposition.
const CARNET_MIN: usize = 2;
const CARNET_MAX: usize = 4;

/// How much of the album the composer puts on a spread.
///
/// The same photos, the same rules, three paces. This exists because the
/// GO/NO-GO milestone asks a stranger whether they would show the draft as
/// it is, and « too crowded » and « too empty » are the two answers a single
/// fixed rhythm cannot both avoid. Offering the choice at the first build
/// costs one screen and settles the question with the person who owns the
/// photos, instead of with an average taste nobody has.
///
/// Every variant stays inside the linter's guarantees: none of them lets a
/// run of spreads without a breathing page reach `audit::FLAT_RUN`, and none
/// changes a single rule about faces, resolution or duplicates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Densite {
    /// Few photos per spread, a breathing page often. A book to linger on:
    /// for a given number of spreads, fewer photos make it in, each bigger.
    Aeree,
    /// The pace the composer has always had, and the one the counters were
    /// tuned against.
    #[default]
    Equilibree,
    /// Mosaics of six and eight carry the album: far more of the folder
    /// reaches the page, each photo smaller.
    ///
    /// **Not offered yet.** Measured on the three test sets, this pace ends
    /// with four cells under the resolution floor on corse-2013, against a
    /// tolerance of three: a bigger photo budget admits frames whose only
    /// printable home is a small cell, and the composer has no way to give
    /// them one without breaking the rule that keeps near-duplicates off a
    /// spread. It stays in the type, out of [`Densite::offertes`], until
    /// that is solved rather than tuned around.
    Dense,
}

impl Densite {
    /// Photos per spread, cycled through so the book keeps changing pace.
    /// Mosaics of six and eight land often enough to be a rhythm, rarely
    /// enough to stay a surprise.
    pub fn rhythm(self) -> &'static [usize] {
        match self {
            Densite::Aeree => &[1, 2, 2, 3, 1, 2, 4, 2, 1, 3],
            Densite::Equilibree => &[2, 3, 4, 2, 6, 3, 2, 8, 4, 3],
            Densite::Dense => &[3, 4, 6, 3, 8, 4, 6, 8, 4, 6],
        }
    }

    /// After this many spreads without a breathing page, promote one. Held
    /// under the linter's `FLAT_RUN` by the test below, which is what makes
    /// the rhythm a guarantee rather than an intention.
    pub fn force_full_after(self) -> usize {
        match self {
            Densite::Aeree => 3,
            Densite::Equilibree => 5,
            Densite::Dense => 6,
        }
    }

    /// Never two breathing pages closer than this: an album where every
    /// other spread is a solo has no rhythm either.
    pub fn min_break_spacing(self) -> usize {
        match self {
            Densite::Aeree => 2,
            Densite::Equilibree => 4,
            Densite::Dense => 5,
        }
    }

    /// Average photos per spread this rhythm produces, times ten. The photo
    /// budget in `build` leans on it to hit the requested number of spreads.
    pub fn photos_per_spread_x10(self) -> usize {
        let r = self.rhythm();
        r.iter().sum::<usize>() * 10 / r.len()
    }

    pub fn id(self) -> &'static str {
        match self {
            Densite::Aeree => "aeree",
            Densite::Equilibree => "equilibree",
            Densite::Dense => "dense",
        }
    }

    pub fn nom(self) -> &'static str {
        match self {
            Densite::Aeree => "Aérée",
            Densite::Equilibree => "Équilibrée",
            Densite::Dense => "Dense",
        }
    }

    /// One sentence, for the screen that asks. Says what changes for the
    /// reader, not what changes in the code.
    pub fn about(self) -> &'static str {
        match self {
            Densite::Aeree => "Une ou deux photos par double page, souvent une seule en grand. Moins de photos retenues, chacune plus grande.",
            Densite::Equilibree => "Deux à quatre photos, avec des mosaïques de temps en temps. Le rythme par défaut.",
            Densite::Dense => "Des mosaïques de quatre à huit photos. Beaucoup plus de photos retenues, plus petites.",
        }
    }

    pub fn par_id(id: &str) -> Option<Self> {
        [Densite::Aeree, Densite::Equilibree, Densite::Dense]
            .into_iter()
            .find(|d| d.id() == id)
    }

    /// Every pace the engine can compose at, the CLI included.
    pub fn toutes() -> [Densite; 3] {
        [Densite::Aeree, Densite::Equilibree, Densite::Dense]
    }

    /// The paces the creation screen offers. A pace only reaches this list
    /// once it passes the linter on the three reference sets: see
    /// [`Densite::Dense`] for the one that does not.
    pub fn offertes() -> &'static [Densite] {
        &[Densite::Aeree, Densite::Equilibree]
    }

    /// Whether this is the pace an album gets when nobody chose. Keeps the
    /// field off album.json until it carries something, so the file stays
    /// diffable across the schema change.
    pub fn is_default(&self) -> bool {
        *self == Densite::default()
    }
}

/// Average photos per spread of the default pace, times ten. Kept as a
/// constant because it is what every caller that does not care about the
/// density reads.
pub const PHOTOS_PER_SPREAD_X10: usize = 32;

/// Où le texte d'une ouverture se pose, quand il ouvre sur des photos.
#[derive(Debug, Clone, Copy)]
pub enum TexteOuvert {
    /// En tête de la page de gauche, dans une bande de tant de millimètres.
    Tete(u32),
    /// Sur toute la page de gauche : les photos sont à droite.
    Page,
}

#[derive(Clone)]
pub struct Composer {
    /// Runs across the whole album so facing pages keep alternating between
    /// chapters, not just inside one.
    beat: usize,
    /// Spreads since the last breathing page (single photo), across
    /// chapters: flat stretches are an album-wide defect, not a chapter one.
    since_break: usize,
    /// Current template family and how many spreads it has held in a row.
    family_run: (String, usize),
    /// The spread being chosen opens a chapter: it stays on the right-hand
    /// page whatever the beat says, [`Composer::with_flip`] reads it.
    ouverture: bool,
    geom: SpreadGeometry,
    densite: Densite,
    /// Sources left in the reserve because no cell prints them at the floor,
    /// in the order met: the build report says so (1.1-a2).
    pub trop_petites: Vec<String>,
    /// Un voyage importé n'a que des vignettes de 960 px (P-s2) : aucune photo
    /// n'y tient seule sur une page à 250 ppi, et la seule façon de les
    /// imprimer proprement est la mosaïque, dont les cases sont les plus
    /// petites. Quand une photo ne tient seule nulle part, le Composer essaie
    /// donc la plus grosse prise qui tienne avant de la laisser à la réserve.
    /// Faux pour tout autre dossier : leur composition ne bouge pas d'un octet.
    mosaique_de_secours: bool,
    /// Le style de carnet que le thème de l'album demande (`k5w6`), ou `None` :
    /// alors aucune planche n'en prend (C-s2). Lu une fois, à la naissance du
    /// Composer, dans `album.theme` : le rendu, lui, ne lit jamais le thème.
    carnet: Option<String>,
    /// La dernière planche de deux à quatre photos était un carnet : la
    /// suivante reste droite. C'est toute la proportion (une sur deux), et la
    /// raison pour laquelle un carnet ne devient jamais le livre entier.
    dernier_carnet: bool,
}

impl Composer {
    pub fn new(album: &Album) -> Self {
        Self::avec_densite(album, Densite::default())
    }

    pub fn avec_densite(album: &Album, densite: Densite) -> Self {
        Self {
            beat: 0,
            since_break: 0,
            family_run: (String::new(), 0),
            ouverture: false,
            geom: pdf::geometry(album),
            densite,
            trop_petites: Vec::new(),
            mosaique_de_secours: false,
            carnet: album
                .theme
                .as_deref()
                .and_then(crate::theme::par_id)
                .and_then(|t| t.carnet.clone()),
            dernier_carnet: false,
        }
    }

    /// Active la mosaïque de secours (voir le champ).
    pub fn avec_mosaique_de_secours(mut self) -> Self {
        self.mosaique_de_secours = true;
        self
    }

    pub fn compose(
        &mut self,
        chapter: &Chapter,
        caption: Option<String>,
        root: &std::path::Path,
    ) -> Vec<Spread> {
        let mut photos = chapter.photos.clone();
        promote_opening(&mut photos, &|p| self.holds_a_page(p));
        let feature_threshold = quantile(
            &photos
                .iter()
                .map(Photo::effective_score)
                .collect::<Vec<_>>(),
            FEATURE_QUANTILE,
        );

        let mut spreads: Vec<Spread> = Vec::new();
        let mut i = 0;
        'photos: while i < photos.len() {
            let remaining = photos.len() - i;
            let last_was_feature = spreads.last().is_some_and(|s: &Spread| s.slots.len() == 1);

            let mut take = 0usize;
            // A deliberate feature page may go full bleed; a take of one
            // that merely fell out of the chunking stays margined, so a
            // pair of near-twins never prints as two facing full pages.
            let mut feature = false;

            // The chapter opens on a page of its own: the promoted opener.
            if i == 0 && remaining >= OPENING_MIN_PHOTOS && self.holds_a_page(&photos[0]) {
                take = 1;
                feature = true;
            }

            // A standout photo earns a page to itself, with room between
            // two of them: an album alternating solo and grid has no
            // rhythm either.
            if take == 0
                && !last_was_feature
                && remaining != 2
                && self.since_break >= self.densite.min_break_spacing()
                && photos[i].meta.taken_reliable
                && photos[i].effective_score() >= feature_threshold
                && self.holds_a_page(&photos[i])
            {
                take = 1;
                feature = true;
            }

            // The rhythm needs a breathing page: pull the best nearby photo,
            // full bleed when one can hold it. A long flat stretch reads
            // like a spreadsheet.
            if take == 0
                && !last_was_feature
                && remaining != 2
                && self.since_break >= self.densite.force_full_after()
            {
                let end = (i + FULL_SEARCH_WINDOW).min(photos.len());
                let strongest = |range: &mut dyn Iterator<Item = usize>| {
                    range.max_by(|&a, &b| {
                        photos[a]
                            .effective_score()
                            .partial_cmp(&photos[b].effective_score())
                            .unwrap()
                    })
                };
                let best = strongest(&mut (i..end).filter(|&j| self.fits_full(&photos[j])))
                    .or_else(|| strongest(&mut (i..end)));
                if let Some(j) = best {
                    photos[i..=j].rotate_right(1);
                    take = 1;
                    feature = true;
                }
            }

            if take == 0 {
                let hint = chunk_size(&photos[i..], self.beat, self.densite);
                // Fill the spread from the window ahead: photos of the same
                // aspect class, none a near-twin of another. Two 18,5:9
                // shots three photos apart still make a duo_pano, and the
                // twin of a kept photo drifts to a later spread instead of
                // shrinking this one to a parade of solos.
                let end = (i + GROUP_WINDOW.max(hint)).min(photos.len());
                let class0 = aspect_class(&photos[i]);
                let window: Vec<Photo> = photos[i..end].to_vec();
                let mut front: Vec<Photo> = Vec::new();
                let mut back: Vec<Photo> = Vec::new();
                for p in window {
                    let twin = front.iter().any(|q| spread_twins(&p, q));
                    if front.len() < hint && aspect_class(&p) == class0 && !twin {
                        front.push(p);
                    } else {
                        back.push(p);
                    }
                }
                take = front.len();
                front.extend(back);
                photos.splice(i..end, front);

                // A chapter must never compose into a single spread.
                if i == 0 && take == remaining && remaining >= 2 {
                    take = remaining.div_ceil(2);
                }
                // Safety net: never a near-twin pair on one spread.
                take = take.min(dup_prefix(&photos[i..i + take.min(remaining)]));
                take = clamp_take(take, remaining);
            }

            // Template and orientation-true assignment; shrink until it fits.
            // A chapter opens on the right-hand page: the alternation of
            // single pages runs everywhere else.
            self.ouverture = i == 0 && take == 1;
            let (name, order) = loop {
                if take == 1 {
                    let p = &photos[i];
                    if feature && self.fits_full(p) {
                        break (self.with_flip("full1"), vec![0usize]);
                    }
                    if let Some(x) = self.pick(&photos[i..=i]) {
                        break x;
                    }
                    // No solo cell prints this photo cleanly. It still goes
                    // on a page of its own: every other size was refused too,
                    // by the aspect rule or the twin rule. The linter counts
                    // what lands here and the preflight refuses to export it,
                    // which is the escape hatch working as designed.
                    let solo = self.with_flip(solo_family(p));
                    // Unless the page itself prints it under the floor: then
                    // no cell of the catalogue would, and the photo stays in
                    // the reserve, where its alert says so (1.1-a). Measured:
                    // sharing a spread put it in a cell no smaller.
                    if !printable(p, &pdf::slots_for(&solo, 1, &self.geom)[0]) {
                        if self.mosaique_de_secours {
                            if let Some((idx, x)) = self.prise_qui_tient(&photos[i..]) {
                                // Les photos retenues passent en tête, dans
                                // l'ordre où le voyage les donne.
                                let mut reste = photos.split_off(i);
                                let mut tete: Vec<Photo> = Vec::with_capacity(reste.len());
                                for (k, &j) in idx.iter().enumerate() {
                                    tete.push(reste.remove(j - k));
                                }
                                tete.extend(reste);
                                photos.extend(tete);
                                take = idx.len();
                                break x;
                            }
                        }
                        let p = photos.remove(i);
                        self.trop_petites.push(
                            p.path
                                .strip_prefix(root)
                                .unwrap_or(&p.path)
                                .to_string_lossy()
                                .to_string(),
                        );
                        continue 'photos;
                    }
                    break (solo, vec![0]);
                }
                // Le tour du carnet : sous un thème qui le demande, une planche
                // de deux à quatre photos sur deux essaie d'abord la famille ;
                // si aucun carnet ne tient ces photos, le choix droit d'hier
                // reste, à l'octet.
                let carnet = (take >= CARNET_MIN && take <= CARNET_MAX && !self.dernier_carnet)
                    .then(|| self.pick_carnet(&photos[i..i + take]))
                    .flatten();
                match carnet.or_else(|| self.pick(&photos[i..i + take])) {
                    Some(x) => break x,
                    None => take = clamp_take(take - 1, remaining),
                }
            };

            self.ouverture = false;
            let cells = pdf::slots_for(&name, take, &self.geom);
            let slots = (0..take)
                .map(|c| {
                    let p = &photos[i + order[c]];
                    Slot::new(
                        p.path
                            .strip_prefix(root)
                            .unwrap_or(&p.path)
                            .to_string_lossy()
                            .to_string(),
                        face_safe_focal(p, &cells[c]),
                    )
                })
                .collect();
            spreads.push(Spread {
                template: name.clone(),
                slots,
                caption: None,
                text: None,
                edited: false,
                locked: false,
                fond_gauche: None,
                fond_droite: None,
                objets: Vec::new(),
            });

            // Seules les planches que la famille peut prendre comptent pour
            // l'alternance : une photo seule, six ou huit photos n'y touchent pas.
            if self.carnet.is_some() && (CARNET_MIN..=CARNET_MAX).contains(&take) {
                self.dernier_carnet = gabarit::spec(&name).is_some_and(|sp| sp.carnet.is_some());
            }
            let family = name.trim_end_matches("_verso").to_string();
            if self.family_run.0 == family {
                self.family_run.1 += 1;
            } else {
                self.family_run = (family, 1);
            }
            if take == 1 {
                self.since_break = 0;
            } else {
                self.since_break += 1;
            }
            self.beat += 1;
            i += take;
        }

        if let (Some(c), Some(first)) = (&caption, spreads.first_mut()) {
            first.caption = Some(c.clone());
        }
        spreads
    }

    /// La géométrie d'une planche de cet album, pour qui pose du texte à côté
    /// de ce que le Composer a posé (P-s2).
    pub fn geometrie(&self) -> &SpreadGeometry {
        &self.geom
    }

    /// Combien de photos de ce chapitre `compose` poserait, essai à blanc sur
    /// un clone : le rythme et la réserve du vrai Composer ne bougent pas.
    /// Zéro, et l'étape se traite comme une étape sans photo (P-s2).
    pub fn photos_posables(&self, chapter: &Chapter, root: &std::path::Path) -> usize {
        let mut essai = self.clone();
        let posees: usize = essai
            .compose(chapter, None, root)
            .iter()
            .map(|s| s.slots.len())
            .sum();
        if posees > 0 {
            return posees;
        }
        // `compose` seul ne tient pas des photos d'orientations mêlées ; une
        // ouverture avec texte les tient en grilles séparées, une par page.
        for texte in [TexteOuvert::Tete(40), TexteOuvert::Page] {
            let mut photos = chapter.photos.clone();
            let mut essai = self.clone();
            essai.promouvoir_ouverture(&mut photos);
            let barre = Self::barre_d_ouverture(&photos);
            if let Some(o) = essai.ouverture_avec_texte(&mut photos, barre, root, texte) {
                return o.slots.len();
            }
        }
        0
    }

    /// Fait passer en tête la photo qui doit ouvrir le chapitre, comme
    /// `compose` le fait avant de découper (P-s2).
    pub fn promouvoir_ouverture(&self, photos: &mut [Photo]) {
        promote_opening(photos, &|p| self.holds_a_page(p));
    }

    /// La barre que la première photo d'un chapitre doit tenir pour le
    /// linter (`ouverture_faible`) : le quartile haut des scores, quand le
    /// chapitre a de quoi en avoir un.
    pub fn barre_d_ouverture(photos: &[Photo]) -> Option<f64> {
        (photos.len() >= OPENING_MIN_PHOTOS).then(|| {
            quantile(
                &photos
                    .iter()
                    .map(|p| p.analysis.score())
                    .collect::<Vec<_>>(),
                OPENING_QUANTILE,
            )
        })
    }

    /// Une ouverture dont le **texte est à gauche, les photos à droite**.
    /// `Tete(mm)` : une bande de `mm` millimètres en tête des deux pages porte
    /// le texte (que l'appelant pose), les photos sont dessous, à gauche et à
    /// droite (`g_<grille>_<grille>_t<mm>`). `Page` : le texte prend toute la
    /// page de gauche, les photos sont à droite (`g_v_<grille>`). Les gabarits
    /// sont des générés que `gabarit::spec` reconstruit de leur nom, aucun
    /// n'entre au catalogue. La plus grande prise qui convient, avec les règles
    /// d'`assign` (orientation, 250 ppi, visages) et la barre du linter pour la
    /// première case ; `None` quand aucune ne convient.
    pub fn ouverture_avec_texte(
        &mut self,
        photos: &mut Vec<Photo>,
        barre: Option<f64>,
        root: &std::path::Path,
        texte: TexteOuvert,
    ) -> Option<Spread> {
        const RATIOS: [char; 6] = ['q', 'l', 'c', 'f', 'e', 'n'];
        // Une page porte une grille de petites cases (une vignette de 960 px
        // ne tient à 250 ppi que dans une case de moins de dix centimètres) ;
        // la page de droite peut rester vide. `(code de dimensions, cases)`.
        const GRILLES: [(&str, usize); 4] = [("1x1", 1), ("2x1", 2), ("1x2", 2), ("2x2", 4)];
        let mut meilleur: Option<(f64, String, Vec<usize>, Vec<usize>)> = None;
        let mut candidats: Vec<(usize, Vec<String>)> = Vec::new();
        match texte {
            // Le bloc en tête de la page de gauche, les photos dessous et à
            // droite.
            TexteOuvert::Tete(_) => {
                for (gd, gn) in GRILLES {
                    for rl in RATIOS {
                        let gauche = format!("{gd}{rl}");
                        // Jamais de page de droite vide : le texte et les
                        // photos remplissent la planche.
                        for (dd, dn) in GRILLES {
                            if gn + dn <= 8 {
                                let droites: Vec<String> = RATIOS
                                    .iter()
                                    .map(|rr| format!("g_{gauche}_{dd}{rr}"))
                                    .collect();
                                candidats.push((gn + dn, droites));
                            }
                        }
                    }
                }
            }
            // Le texte tient toute la page de gauche : les photos sont à
            // droite, une page d'une grille de petites cases.
            TexteOuvert::Page => {
                for (dd, dn) in GRILLES {
                    let droites: Vec<String> =
                        RATIOS.iter().map(|rr| format!("g_v_{dd}{rr}")).collect();
                    candidats.push((dn, droites));
                }
            }
        }
        // Quatre photos au plus d'abord, huit en repli : les tailles que le
        // découpeur sait poser.
        for n in [4usize, 3, 2, 1, 8, 6] {
            if n > photos.len() || photos.len() - n == 1 {
                continue;
            }
            // Les n premières photos, puis, quand elles ne tiennent aucune case
            // (orientations mêlées, résolution), une prise de n photos de même
            // orientation cherchée dans les seize premières, sans jumeaux.
            let mut prises: Vec<Vec<usize>> = Vec::new();
            if dup_prefix(&photos[..n]) >= n {
                prises.push((0..n).collect());
            }
            let paysage = |p: &Photo| p.analysis.aspect() >= 1.0;
            let mut meme: Vec<usize> = Vec::new();
            for (j, p) in photos.iter().enumerate().take(16) {
                if paysage(p) == paysage(&photos[0])
                    && !meme.iter().any(|&k| spread_twins(p, &photos[k]))
                {
                    meme.push(j);
                    if meme.len() == n {
                        break;
                    }
                }
            }
            if meme.len() == n && !prises.contains(&meme) {
                prises.push(meme);
            }
            for idx in prises {
                let chunk: Vec<Photo> = idx.iter().map(|&j| photos[j].clone()).collect();
                let chunk = &chunk[..];
                for (cap, noms) in candidats.iter().filter(|(c, _)| *c == n) {
                    debug_assert_eq!(*cap, n);
                    for base in noms {
                        let nom = match texte {
                            TexteOuvert::Tete(mm) => format!("{base}_t{mm}"),
                            TexteOuvert::Page => base.clone(),
                        };
                        let cells = pdf::slots_for(&nom, n, &self.geom);
                        if cells.len() != n {
                            continue;
                        }
                        let Some((order, score)) = assign(chunk, &cells) else {
                            continue;
                        };
                        if barre.is_some_and(|b| chunk[order[0]].analysis.score() < b) {
                            continue;
                        }
                        if meilleur.as_ref().is_none_or(|m| score < m.0) {
                            meilleur = Some((score, nom, order, idx.clone()));
                        }
                    }
                }
                if meilleur.is_some() {
                    break;
                }
            }
            if meilleur.is_some() {
                break;
            }
        }
        let (_, nom, order, idx) = meilleur?;
        let n = idx.len();
        let cells = pdf::slots_for(&nom, n, &self.geom);
        let slots = (0..n)
            .map(|c| {
                let p = &photos[idx[order[c]]];
                Slot::new(
                    p.path
                        .strip_prefix(root)
                        .unwrap_or(&p.path)
                        .to_string_lossy()
                        .to_string(),
                    face_safe_focal(p, &cells[c]),
                )
            })
            .collect();
        let mut pris = idx.clone();
        pris.sort_unstable_by(|a, b| b.cmp(a));
        for j in pris {
            photos.remove(j);
        }
        let spread = Spread {
            template: nom.clone(),
            slots,
            caption: None,
            text: None,
            edited: false,
            locked: false,
            fond_gauche: None,
            fond_droite: None,
            objets: Vec::new(),
        };
        let family = nom.trim_end_matches("_verso").to_string();
        if self.family_run.0 == family {
            self.family_run.1 += 1;
        } else {
            self.family_run = (family, 1);
        }
        self.since_break += 1;
        self.beat += 1;
        // Une ouverture de deux à quatre photos est une planche droite que
        // l'alternance du carnet compte : la suivante peut prendre son tour.
        if self.carnet.is_some() && (CARNET_MIN..=CARNET_MAX).contains(&n) {
            self.dernier_carnet = false;
        }
        Some(spread)
    }

    /// Une prise de quatre photos de même orientation, cherchée dans les seize
    /// suivantes, que `quad` (paysage) ou `quad_portrait` tient à 250 ppi : les
    /// cases de 94 × 126 mm et de 121 × 90 mm sont les seules assez petites pour
    /// une vignette de 960 px de côté court. Rend les rangs retenus (le premier
    /// est la photo de tête) et le gabarit. Sans quasi-doublons, et sans laisser
    /// une photo seule derrière.
    fn prise_qui_tient(&self, photos: &[Photo]) -> Option<(Vec<usize>, (String, Vec<usize>))> {
        let paysage = |p: &Photo| p.analysis.aspect() >= 1.0;
        let sens = paysage(&photos[0]);
        let mut idx: Vec<usize> = Vec::new();
        for (j, p) in photos.iter().enumerate().take(16) {
            if paysage(p) == sens && !idx.iter().any(|&k| spread_twins(p, &photos[k])) {
                idx.push(j);
                if idx.len() == 4 {
                    break;
                }
            }
        }
        if idx.len() < 4 || photos.len() - 4 == 1 {
            return None;
        }
        let chunk: Vec<Photo> = idx.iter().map(|&j| photos[j].clone()).collect();
        self.pick(&chunk).map(|x| (idx, x))
    }

    /// Template name for a family, flipped onto the other page on odd beats
    /// when a verso variant exists, except on a chapter's opening spread.
    fn with_flip(&self, base: &str) -> String {
        let verso = format!("{base}_verso");
        // `spec` et non `pdf::TEMPLATES` : le catalogue historique y répond
        // pareil, et le verso d'un carnet ne vit que dans les offerts.
        if !self.ouverture && self.beat % 2 == 1 && gabarit::spec(&verso).is_some() {
            verso
        } else {
            base.to_string()
        }
    }

    /// Whether a photo can carry a page on its own without printing under
    /// the floor. Checked against the margined solo cell, the smaller of the
    /// two a promoted photo can land in: passing here means passing either.
    ///
    /// This is what keeps a phone snapshot with a high score out of a
    /// chapter opening. Without it the counter that catches the result
    /// (`sous_resolution`) fires on the densest pace, where a bigger photo
    /// budget lets more small frames through.
    fn holds_a_page(&self, p: &Photo) -> bool {
        let cell = pdf::slots_for("solo", 1, &self.geom)[0];
        printable(p, &cell)
    }

    /// Full bleed only when the crop keeps most of the frame, prints at a
    /// clean resolution, and no face ends up against an edge.
    fn fits_full(&self, p: &Photo) -> bool {
        fits_full_cell(p, &pdf::slots_for("full1", 1, &self.geom)[0])
    }

    /// Le meilleur carnet du style du thème pour ces photos : même règle
    /// d'affectation que `pick` (orientation vraie, 250 ppi sur la **fenêtre**,
    /// visages à l'abri), mêmes cases que le PDF dessine. `None` sans thème
    /// carnet, ou quand aucune disposition de la famille ne les tient. La
    /// famille retenue au banc (`gabarit::RETENUS_CARNET`) est la seule liste.
    fn pick_carnet(&self, chunk: &[Photo]) -> Option<(String, Vec<usize>)> {
        let style = self.carnet.as_deref()?;
        let suffixe = format!("_{style}");
        let mut best: Option<(f64, String, Vec<usize>)> = None;
        for nom in gabarit::RETENUS_CARNET {
            if !nom.ends_with(&suffixe) {
                continue;
            }
            let Some(sp) = gabarit::spec(nom) else {
                continue;
            };
            if sp.capacite != chunk.len() {
                continue;
            }
            let name = self.with_flip(nom);
            let cells = pdf::slots_for(&name, chunk.len(), &self.geom);
            if let Some((order, score)) = assign(chunk, &cells) {
                if best.as_ref().is_none_or(|b| score < b.0) {
                    best = Some((score, name, order));
                }
            }
        }
        best.map(|(_, name, order)| (name, order))
    }

    /// Best template for the chunk: the valid assignment (orientation-true,
    /// printable, faces keepable) with the tightest aspect fit. A family
    /// already three spreads old only wins when nothing else is valid.
    fn pick(&self, chunk: &[Photo]) -> Option<(String, Vec<usize>)> {
        let blocked = (self.family_run.1 >= REPEAT_LIMIT).then(|| self.family_run.0.clone());
        let mut best: Option<(f64, String, Vec<usize>)> = None;
        let mut best_blocked: Option<(f64, String, Vec<usize>)> = None;
        for base in families_for(chunk.len()) {
            let name = self.with_flip(base);
            let cells = pdf::slots_for(&name, chunk.len(), &self.geom);
            if let Some((order, score)) = assign(chunk, &cells) {
                let slot = if blocked.as_deref() == Some(*base) {
                    &mut best_blocked
                } else {
                    &mut best
                };
                if slot.as_ref().is_none_or(|b| score < b.0) {
                    *slot = Some((score, name, order));
                }
            }
        }
        best.or(best_blocked).map(|(_, name, order)| (name, order))
    }
}

/// Full bleed only when the crop keeps most of the frame, prints at a clean
/// resolution, and no face ends up against an edge.
fn fits_full_cell(p: &Photo, cell: &Rect) -> bool {
    let a = p.analysis.aspect();
    let ca = cell.w / cell.h;
    (a / ca).min(ca / a) >= MIN_VISIBLE && printable(p, cell) && face_feasible(p, cell)
}

/// Template families able to hold a chunk of this size.
fn families_for(n: usize) -> &'static [&'static str] {
    match n {
        1 => &[
            "solo_etroit",
            "solo",
            "solo_carre",
            "solo_paysage",
            "solo_pano",
        ],
        2 => &[
            "duo",
            "duo_portrait",
            "duo_paysage",
            "duo_etroit",
            "duo_pano",
        ],
        3 => &["trio", "trio_portrait"],
        4 => &["quad", "quad_portrait", "quad_etroit", "quad_pano"],
        6 => &["six"],
        8 => &["octo"],
        _ => &[],
    }
}

/// Effective print resolution of this photo in this cell stays above the
/// floor the linter checks.
fn printable(p: &Photo, cell: &Rect) -> bool {
    print::PRINT_DPI / print::print_scale(cell, p.orig.0, p.orig.1) >= MIN_EFFECTIVE_PPI
}

/// Rotate the earliest top-quartile photo to the front of the chapter, so
/// the opening spread carries it. Everything else keeps its order.
fn promote_opening(photos: &mut [Photo], holds_a_page: &dyn Fn(&Photo) -> bool) {
    if photos.len() < OPENING_MIN_PHOTOS {
        return;
    }
    // The linter's opening counter scores the same way, stars included
    // (`audit::rating_factor`): both must judge the same candidates.
    let scores: Vec<f64> = photos
        .iter()
        .map(|p| p.analysis.score() * crate::audit::rating_factor(p.meta.rating))
        .collect();
    let bar = quantile(&scores, OPENING_QUANTILE);
    // Strong first, big enough to print alone second. A 2 Mpx frame at the
    // top of the quantile makes a fine mosaic cell and a poor opening page,
    // so the search prefers one that can hold a page, but the chapter opens
    // strong whatever happens: on a big page format a whole chapter can fail
    // to hold one, and the linter counts a weak opening as a hard defect.
    let chosen = (0..photos.len())
        .find(|&j| scores[j] >= bar && holds_a_page(&photos[j]))
        .or_else(|| (0..photos.len()).find(|&j| scores[j] >= bar));
    match chosen {
        Some(0) | None => {}
        Some(j) => photos[..=j].rotate_right(1),
    }
}

/// Coarse aspect classes for the chunk regrouping: étroit, portrait,
/// carré, paysage, pano. Photos of one class always share a template.
fn aspect_class(p: &Photo) -> u8 {
    let a = p.analysis.aspect();
    if a < 0.6 {
        0
    } else if a < 0.95 {
        1
    } else if a <= 1.15 {
        2
    } else if a <= 1.6 {
        3
    } else {
        4
    }
}

/// The margined single-photo family nearest to a photo's aspect. Last
/// resort when even the solo cells fail their checks: something must hold
/// the photo, and the linter will say what it cost.
fn solo_family(p: &Photo) -> &'static str {
    solo_pour_aspect(p.analysis.aspect())
}

/// `solo_family` pour un aspect seul : la réserve en a besoin pour une
/// planche vide qu'elle remplit, sans `Photo` en main.
pub(crate) fn solo_pour_aspect(a: f64) -> &'static str {
    let cells = [
        ("solo_etroit", pdf::CELL_ETROIT),
        ("solo", pdf::CELL_PORTRAIT),
        ("solo_carre", pdf::CELL_CARRE),
        ("solo_paysage", pdf::CELL_LANDSCAPE),
        ("solo_pano", pdf::CELL_PANO),
    ];
    cells
        .into_iter()
        .min_by(|x, y| {
            (a / x.1)
                .ln()
                .abs()
                .partial_cmp(&(a / y.1).ln().abs())
                .unwrap()
        })
        .unwrap()
        .0
}

/// Photos to cells by matching sorted aspects: the 1-D pairing that
/// minimizes the worst mismatch. None when any pair betrays an orientation,
/// prints too soft, or pins a face against a cropped edge. On success also
/// returns the total mismatch, for ranking template candidates.
fn assign(chunk: &[Photo], cells: &[Rect]) -> Option<(Vec<usize>, f64)> {
    let n = cells.len();
    if chunk.len() != n {
        return None;
    }
    let mut ci: Vec<usize> = (0..n).collect();
    ci.sort_by(|&a, &b| {
        (cells[a].w / cells[a].h)
            .partial_cmp(&(cells[b].w / cells[b].h))
            .unwrap()
    });
    let mut pi: Vec<usize> = (0..n).collect();
    pi.sort_by(|&a, &b| {
        chunk[a]
            .analysis
            .aspect()
            .partial_cmp(&chunk[b].analysis.aspect())
            .unwrap()
    });
    let mut order = vec![0usize; n];
    let mut score = 0.0;
    for k in 0..n {
        let (c, p) = (ci[k], pi[k]);
        let cell = &cells[c];
        let a = chunk[p].analysis.aspect();
        let ca = cell.w / cell.h;
        if (a / ca).max(ca / a) > ASPECT_BETRAYAL {
            return None;
        }
        if !printable(&chunk[p], cell) {
            return None;
        }
        if !face_feasible(&chunk[p], cell) {
            return None;
        }
        score += (a / ca).ln().abs();
        order[c] = p;
    }
    Some((order, score))
}

/// Two photos that must never share a spread: near in hash, or two frames
/// of the same scene minutes apart (pose series flip every gradient but
/// keep the palette). Mirrors the linter's doublon_planche rule.
fn spread_twins(a: &Photo, b: &Photo) -> bool {
    analyze::hamming(a.analysis.dhash, b.analysis.dhash) <= DUP_HAMMING
        || analyze::hamming(a.analysis.phash, b.analysis.phash) <= DUP_PHASH
        || (a.meta.taken_reliable
            && b.meta.taken_reliable
            && (a.meta.taken - b.meta.taken).num_seconds().abs() <= SCENE_SPREAD_SECONDS
            && analyze::color_distance(&a.analysis.colorsig, &b.analysis.colorsig)
                <= SCENE_SPREAD_COLOR)
}

/// Length of the longest prefix free of same-spread near-duplicates.
fn dup_prefix(chunk: &[Photo]) -> usize {
    for j in 1..chunk.len() {
        for k in 0..j {
            if spread_twins(&chunk[j], &chunk[k]) {
                return j;
            }
        }
    }
    chunk.len().max(1)
}

/// Clamp a take to the sizes a template can hold, never leaving a lonely
/// photo behind.
fn clamp_take(mut take: usize, remaining: usize) -> usize {
    take = take.min(remaining).max(1);
    while !matches!(take, 1 | 2 | 3 | 4 | 6 | 8) {
        take -= 1;
    }
    if take > 1 && remaining - take == 1 {
        take -= 1;
        while !matches!(take, 1 | 2 | 3 | 4 | 6 | 8) {
            take -= 1;
        }
    }
    take.max(1)
}

fn quantile(scores: &[f64], q: f64) -> f64 {
    if scores.is_empty() {
        return f64::MAX;
    }
    let mut sorted = scores.to_vec();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let idx = ((sorted.len() as f64 - 1.0) * q).round() as usize;
    sorted[idx]
}

/// How many photos the next spread absorbs. Only counts a template can lay
/// out come back, and a lonely leftover is never created.
fn chunk_size(rest: &[Photo], beat: usize, densite: Densite) -> usize {
    let remaining = rest.len();
    match remaining {
        0..=4 => return remaining.max(1),
        5 => return 3, // 3 + 2 beats 4 + 1
        7 => return 4, // 4 + 3
        _ => {}
    }
    let rhythm = densite.rhythm();
    let mut take = rhythm[beat % rhythm.len()].min(remaining);
    if remaining - take == 1 {
        take -= 1;
    }
    while !matches!(take, 1 | 2 | 3 | 4 | 6 | 8) {
        take -= 1;
    }
    take
}

/// The visible window a cell cuts out of a photo: image size and window
/// size, in thumbnail pixels.
fn window(p: &Photo, cell: &Rect) -> (f64, f64, f64, f64) {
    let iw = f64::from(p.analysis.width);
    let ih = f64::from(p.analysis.height);
    let s = (cell.w / iw).max(cell.h / ih);
    (iw, ih, cell.w / s, cell.h / s)
}

/// Significant face extent along one axis, in pixels: (lo, hi).
fn face_extent(p: &Photo, horizontal: bool) -> Option<(f64, f64)> {
    face_extent_dims(
        &p.faces,
        f64::from(p.analysis.width),
        f64::from(p.analysis.height),
        horizontal,
    )
}

/// `face_extent` on raw dimensions and boxes: the bench reasons from the
/// audit's measurements instead of a pipeline `Photo`, same arithmetic.
pub(crate) fn face_extent_dims(
    faces: &[[f64; 4]],
    iw: f64,
    ih: f64,
    horizontal: bool,
) -> Option<(f64, f64)> {
    let mut lo = f64::MAX;
    let mut hi = f64::MIN;
    for b in faces {
        if b[2] < FACE_MIN_SHARE {
            continue;
        }
        let (a0, a1) = if horizontal {
            (b[0] * iw, (b[0] + b[2]) * iw)
        } else {
            (b[1] * ih, (b[1] + b[3]) * ih)
        };
        lo = lo.min(a0);
        hi = hi.max(a1);
    }
    (lo <= hi).then_some((lo, hi))
}

/// Window offset along one axis that keeps the faces clear of the cropped
/// edges, and whether it fully can. Anchoring the window on an image border
/// un-crops that border, which is why an edge face can still be safe.
pub(crate) fn safe_offset(
    total: f64,
    visible: f64,
    extent: Option<(f64, f64)>,
    desired: f64,
) -> (f64, bool) {
    let span = (total - visible).max(0.0);
    if span < 0.5 {
        return (0.0, true);
    }
    let Some((lo, hi)) = extent else {
        return (desired.clamp(0.0, span), true);
    };
    let m = FACE_MARGIN * visible;
    let min_x0 = hi + m - visible; // window must reach past the faces' end
    let max_x0 = lo - m; // and start before their beginning
    if min_x0.max(0.0) <= max_x0.min(span) {
        (desired.clamp(min_x0.max(0.0), max_x0.min(span)), true)
    } else if min_x0 <= 0.0 {
        (0.0, true) // border anchored: the left edge is not cropped at all
    } else if max_x0 >= span {
        (span, true) // same on the other border
    } else {
        // Faces wider than the window: center on them, the cut is counted.
        (((min_x0 + max_x0) / 2.0).clamp(0.0, span), false)
    }
}

/// Can this photo sit in this cell without a face against a cropped edge?
fn face_feasible(p: &Photo, cell: &Rect) -> bool {
    if p.faces.is_empty() {
        return true;
    }
    let (iw, ih, vw, vh) = window(p, cell);
    safe_offset(iw, vw, face_extent(p, true), 0.0).1
        && safe_offset(ih, vh, face_extent(p, false), 0.0).1
}

/// The face-safe image point along one axis, given the point the photograph
/// asks for. Both the composer ([`face_safe_focal`]) and the bench
/// (`banc::place`) come through here: the conversion between a point of the
/// image and a window offset is written **once**, or the two drift and the
/// bench stops predicting what the composer will do.
///
/// Returns the point, and whether the faces could be kept clear of the cut.
pub(crate) fn safe_focal_axis(
    total: f64,
    visible: f64,
    extent: Option<(f64, f64)>,
    point: f64,
) -> (f64, bool) {
    let span = (total - visible).max(0.0);
    if span < 0.5 {
        // The whole axis shows: no offset moves anything, so the point the
        // photograph asks for is kept as it stands. It is not dead data any
        // more — a later change of ratio opens room, and it is this point
        // that must fill it.
        return (point, true);
    }
    let (x0, ok) = safe_offset(total, visible, extent, point * total - visible / 2.0);
    ((x0 + visible / 2.0) / total, ok)
}

/// The slot focal for a photo in a cell: the face anchor, nudged so every
/// significant face keeps its margin from the cropped edges. A point of the
/// image, like every focal since schema 2.
fn face_safe_focal(p: &Photo, cell: &Rect) -> [f64; 2] {
    let base = p.focal.unwrap_or_else(crate::model::default_focal);
    let (iw, ih, vw, vh) = window(p, cell);
    [
        safe_focal_axis(iw, vw, face_extent(p, true), base[0]).0,
        safe_focal_axis(ih, vh, face_extent(p, false), base[1]).0,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn photo(n: u64, w: u32, h: u32) -> Photo {
        Photo {
            path: std::path::PathBuf::from(format!("p{n:02}.jpg")),
            meta: crate::meta::PhotoMeta {
                taken: chrono::NaiveDate::from_ymd_opt(2013, 10, 27)
                    .unwrap()
                    .and_hms_opt(10, 0, 0)
                    .unwrap()
                    + chrono::Duration::minutes(10 * n as i64),
                taken_reliable: true,
                orientation: 1,
                gps: None,
                model: None,
                rating: None,
                make: None,
                lens: None,
                f_number: None,
                exposure_time: None,
                iso: None,
                focal_mm: None,
            },
            analysis: crate::analyze::Analysis {
                // Far apart, so no two of them are twins.
                dhash: (n + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15),
                phash: (n + 1).wrapping_mul(0xC2B2_AE3D_27D4_EB4F),
                colorsig: [0; 12],
                sharpness: 50.0,
                exposure: 1.0,
                width: w.min(1600),
                height: h * w.min(1600) / w,
            },
            orig: (w, h),
            faces: Vec::new(),
            focal: None,
        }
    }

    /// 1.1-a : une photo trop petite pour toute case, seule de sa forme dans
    /// sa fenêtre, partait en page solo par le dernier recours, à 130 ppi.
    /// Elle reste désormais dans la réserve ; les autres sont toutes posées.
    #[test]
    fn une_photo_sous_le_seuil_meme_seule_ne_prend_pas_de_page() {
        let mut photos: Vec<Photo> = (0..9).map(|n| photo(n, 4000, 3000)).collect();
        photos[4] = photo(4, 960, 960);
        let chapter = Chapter {
            start: photos[0].meta.taken,
            end: photos[8].meta.taken,
            photos,
        };
        let album = Album::new(
            "t",
            std::path::Path::new("/"),
            crate::model::Size { w: 210.0, h: 210.0 },
        );
        let mut composer = Composer::new(&album);
        let spreads = composer.compose(&chapter, None, std::path::Path::new("/"));
        let posees: Vec<&str> = spreads
            .iter()
            .flat_map(|s| s.slots.iter().map(|sl| sl.src.as_str()))
            .collect();
        assert!(!posees.contains(&"p04.jpg"), "{posees:?}");
        assert_eq!(posees.len(), 8);
        // 1.1-a2 : et il le dit, pour que le bilan le dise.
        assert_eq!(composer.trop_petites, vec!["p04.jpg".to_string()]);
    }

    /// 1.1-a2 : un chapitre fait seulement de photos de 960 px ne produit
    /// aucune planche, et toutes ses photos sont comptées comme écartées.
    #[test]
    fn un_chapitre_de_photos_trop_petites_ne_produit_rien_et_les_compte() {
        let photos: Vec<Photo> = (0..4).map(|n| photo(n, 960, 960)).collect();
        let chapter = Chapter {
            start: photos[0].meta.taken,
            end: photos[3].meta.taken,
            photos,
        };
        let album = Album::new(
            "t",
            std::path::Path::new("/"),
            crate::model::Size { w: 210.0, h: 210.0 },
        );
        let mut composer = Composer::new(&album);
        let spreads = composer.compose(&chapter, None, std::path::Path::new("/"));
        assert!(
            spreads.is_empty(),
            "{:?}",
            spreads.iter().map(|s| &s.template).collect::<Vec<_>>()
        );
        assert_eq!(composer.trop_petites.len(), 4);
    }

    /// Le même dernier recours garde une photo qui tient sa page : seules les
    /// règles de forme l'y ont menée, pas sa taille.
    #[test]
    fn une_photo_qui_tient_sa_page_garde_le_dernier_recours() {
        let mut photos: Vec<Photo> = (0..9).map(|n| photo(n, 4000, 3000)).collect();
        photos[4] = photo(4, 4000, 4000);
        let chapter = Chapter {
            start: photos[0].meta.taken,
            end: photos[8].meta.taken,
            photos,
        };
        let album = Album::new(
            "t",
            std::path::Path::new("/"),
            crate::model::Size { w: 210.0, h: 210.0 },
        );
        let spreads = Composer::new(&album).compose(&chapter, None, std::path::Path::new("/"));
        let posees = spreads.iter().flat_map(|s| s.slots.iter()).count();
        assert_eq!(posees, 9);
    }

    /// Un chapitre s'ouvre sur la page de droite. L'alternance gauche-droite
    /// des pages seules courait aussi sur les ouvertures : un chapitre sur
    /// deux s'ouvrait à gauche, son titre en pied, la page d'en face blanche,
    /// et se lisait comme une fin (vu sur l'album de la démo, planche 11).
    #[test]
    fn un_chapitre_s_ouvre_toujours_sur_la_page_de_droite() {
        let album = Album::new(
            "t",
            std::path::Path::new("/"),
            crate::model::Size { w: 210.0, h: 210.0 },
        );
        let mut composer = Composer::new(&album);
        for (k, taille) in [9u64, 7, 10, 8, 9, 11].into_iter().enumerate() {
            let photos: Vec<Photo> = (0..taille)
                .map(|n| photo(100 * k as u64 + n, 4000, 3000))
                .collect();
            let chapter = Chapter {
                start: photos[0].meta.taken,
                end: photos[photos.len() - 1].meta.taken,
                photos,
            };
            let spreads = composer.compose(&chapter, None, std::path::Path::new("/"));
            let ouverture = &spreads[0];
            assert_eq!(
                ouverture.slots.len(),
                1,
                "chapitre {k} : {}",
                ouverture.template
            );
            assert!(
                !ouverture.template.ends_with("_verso"),
                "chapitre {k} s'ouvre à gauche : {}",
                ouverture.template
            );
        }
    }

    #[test]
    fn clamp_take_never_leaves_a_lonely_photo() {
        assert_eq!(clamp_take(4, 5), 3);
        assert_eq!(clamp_take(5, 8), 4);
        // taking 2 of 3 would leave a lonely photo: drop to 1, leaving 2
        assert_eq!(clamp_take(2, 3), 1);
        assert_eq!(clamp_take(1, 1), 1);
        // 8 of 9 would leave a lonely photo too: 6 + 3 instead
        assert_eq!(clamp_take(8, 9), 6);
    }

    /// La conversion point d'image ↔ décalage de fenêtre n'est écrite qu'ici,
    /// donc elle se teste ici. Sans jeu le point demandé est conservé tel
    /// quel ; avec du jeu et sans visage la fenêtre se centre dessus ; contre
    /// le bord elle s'ancre, et le point rendu est celui du centre ancré.
    #[test]
    fn safe_focal_axis_convertit_dans_les_deux_sens() {
        assert_eq!(safe_focal_axis(1000.0, 1000.0, None, 0.73).0, 0.73);

        let (pt, ok) = safe_focal_axis(1000.0, 400.0, None, 0.5);
        assert!(ok);
        assert!((pt - 0.5).abs() < 1e-9, "centré : {pt}");

        let (pt, ok) = safe_focal_axis(1000.0, 400.0, None, 0.0);
        assert!(ok);
        assert!((pt - 0.2).abs() < 1e-9, "ancré au bord : {pt}");
    }

    #[test]
    fn safe_offset_anchors_on_borders() {
        // Face against the left image border, window half the image: anchor
        // at 0, the left edge stops being cropped.
        let (x0, ok) = safe_offset(1000.0, 500.0, Some((0.0, 100.0)), 250.0);
        assert!(ok);
        assert_eq!(x0, 0.0);
        // Face in the middle: the window slides to keep the margin.
        let (x0, ok) = safe_offset(1000.0, 500.0, Some((400.0, 600.0)), 0.0);
        assert!(ok);
        assert!(x0 >= 100.0 + 0.04 * 500.0 && x0 <= 400.0 - 0.04 * 500.0);
        // Faces wider than the window: impossible, centered on them.
        let (_, ok) = safe_offset(1000.0, 300.0, Some((100.0, 900.0)), 0.0);
        assert!(!ok);
    }

    #[test]
    fn quantile_matches_the_audit() {
        let s = [1.0, 2.0, 3.0, 4.0];
        assert_eq!(quantile(&s, 0.75), 3.0);
    }

    /// Un chapitre de `n` photos de 4:3, assez grandes pour toute case.
    fn chapitre_paysage(n: u64) -> Chapter {
        let photos: Vec<Photo> = (0..n).map(|k| photo(k, 4000, 3000)).collect();
        Chapter {
            start: photos[0].meta.taken,
            end: photos[photos.len() - 1].meta.taken,
            photos,
        }
    }

    fn album_au_theme(theme: Option<&str>) -> Album {
        let mut album = Album::new(
            "t",
            std::path::Path::new("/"),
            crate::model::Size { w: 210.0, h: 210.0 },
        );
        album.theme = theme.map(String::from);
        album
    }

    fn gabarits(theme: Option<&str>, n: u64) -> Vec<(String, usize)> {
        let album = album_au_theme(theme);
        Composer::new(&album)
            .compose(&chapitre_paysage(n), None, std::path::Path::new("/"))
            .into_iter()
            .map(|s| (s.template, s.slots.len()))
            .collect()
    }

    /// C-s2 : sans thème, ou sous un thème qui ne demande pas le carnet, le
    /// Composer compose **exactement** ce qu'il composait avant la famille.
    #[test]
    fn sans_demande_de_carnet_le_composer_ne_pose_aucun_carnet_et_ne_bouge_pas() {
        let sans = gabarits(None, 40);
        assert!(sans.iter().all(|(t, _)| !t.contains("_k")), "{sans:?}");
        for theme in ["mariage", "naissance", "un-theme-inconnu"] {
            assert_eq!(gabarits(Some(theme), 40), sans, "{theme}");
        }
    }

    /// C-s2 : sous un thème carnet, une planche sur deux parmi celles de deux à
    /// quatre photos prend un carnet, au style du thème, jamais deux de suite ;
    /// une photo seule, six ou huit photos restent droites.
    #[test]
    fn un_theme_carnet_pose_un_carnet_sur_deux_planches_de_deux_a_quatre_photos() {
        let droit = gabarits(None, 60);
        let carnet = gabarits(Some("vacances"), 60);
        assert_eq!(
            droit.iter().map(|(_, n)| n).collect::<Vec<_>>(),
            carnet.iter().map(|(_, n)| n).collect::<Vec<_>>(),
            "le carnet change le gabarit, jamais le découpage"
        );
        let mut dernier = false;
        let mut carnets = 0;
        let mut eligibles = 0;
        for (nom, n) in &carnet {
            let est = nom.contains("_k");
            if !(2..=4).contains(n) {
                assert!(!est, "{nom} ({n} photos) ne doit pas être un carnet");
                continue;
            }
            eligibles += 1;
            if est {
                assert!(
                    nom.ends_with("_k5w6") || nom.contains("_k5w6_"),
                    "{nom} : style"
                );
                assert!(!dernier, "deux carnets de suite : {carnet:?}");
                carnets += 1;
            }
            dernier = est;
        }
        assert!(
            eligibles >= 6,
            "le jeu d'essai ne porte pas assez de planches"
        );
        assert!(
            carnets >= eligibles / 3,
            "{carnets} carnets sur {eligibles}"
        );
        assert!(carnets < eligibles, "jamais tout le livre en carnet");
    }

    /// Une planche dont aucun carnet ne tient les photos (ici des panoramas :
    /// la famille n'a ni cellule panorama ni cellule étroite) garde son
    /// gabarit droit, et le tour du carnet n'est pas perdu.
    #[test]
    fn une_planche_que_le_carnet_ne_tient_pas_reste_droite() {
        let panos: Vec<Photo> = (0..24).map(|k| photo(k, 6000, 2000)).collect();
        let chapter = Chapter {
            start: panos[0].meta.taken,
            end: panos[23].meta.taken,
            photos: panos,
        };
        let album = album_au_theme(Some("vacances"));
        let spreads = Composer::new(&album).compose(&chapter, None, std::path::Path::new("/"));
        assert!(!spreads.is_empty());
        assert!(
            spreads.iter().all(|s| !s.template.contains("_k")),
            "{:?}",
            spreads.iter().map(|s| &s.template).collect::<Vec<_>>()
        );
    }

    /// Un carnet composé reste dans la règle de tout gabarit offert : chaque
    /// photo y est posée sans trahir sa case (écart ≤ 1,4).
    #[test]
    fn un_carnet_compose_ne_trahit_aucune_case() {
        let album = album_au_theme(Some("vacances"));
        let g = pdf::geometry(&album);
        let photos: Vec<Photo> = (0..40)
            .map(|k| {
                if k % 3 == 0 {
                    photo(k, 3000, 4000)
                } else {
                    photo(k, 4000, 3000)
                }
            })
            .collect();
        let chapter = Chapter {
            start: photos[0].meta.taken,
            end: photos[39].meta.taken,
            photos: photos.clone(),
        };
        let spreads = Composer::new(&album).compose(&chapter, None, std::path::Path::new("/"));
        let mut vus = 0;
        for s in spreads.iter().filter(|s| s.template.contains("_k")) {
            let cases = pdf::slots_for(&s.template, s.slots.len(), &g);
            for (sl, c) in s.slots.iter().zip(&cases) {
                let p = photos
                    .iter()
                    .find(|p| p.path.to_string_lossy() == sl.src)
                    .unwrap();
                let a = p.analysis.aspect();
                let ca = c.w / c.h;
                assert!((a / ca).max(ca / a) <= ASPECT_BETRAYAL, "{}", s.template);
                vus += 1;
            }
        }
        assert!(vus > 0, "aucun carnet composé");
    }

    /// Relecture CodeRabbit : une ouverture à texte (voyage) de deux à quatre
    /// photos est une planche droite que l'alternance doit compter, sinon
    /// carnet → droite → droite.
    #[test]
    fn une_ouverture_a_texte_compte_dans_l_alternance_du_carnet() {
        let album = album_au_theme(Some("vacances"));
        let mut composer = Composer::new(&album);
        composer.dernier_carnet = true;
        let chapter = chapitre_paysage(12);
        let mut photos = chapter.photos.clone();
        let barre = Composer::barre_d_ouverture(&photos);
        let spread = composer
            .ouverture_avec_texte(
                &mut photos,
                barre,
                std::path::Path::new("/"),
                TexteOuvert::Page,
            )
            .expect("douze photos 4:3 s'ouvrent sur une page de texte");
        assert!(
            (CARNET_MIN..=CARNET_MAX).contains(&spread.slots.len()),
            "{}",
            spread.slots.len()
        );
        assert!(
            !composer.dernier_carnet,
            "l'ouverture droite n'a pas remis le tour"
        );
    }
}
