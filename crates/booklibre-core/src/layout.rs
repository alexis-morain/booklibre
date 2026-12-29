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

/// How far past the take the chunker may look for a photo that fits better:
/// what it skips stays ahead, in order, for the next spread.
const MARGE_DE_CHOIX: usize = 3;
/// Combien de photos de plus que demandé une planche peut prendre pour laisser
/// moins de blanc, et ce que chacune lui coûte.
const PLUS_SERRE: usize = 2;
const POIDS_D_UNE_DE_PLUS: f64 = 0.05;
/// Jusqu'où une planche va chercher des photos qui ne se ressemblent pas.
const VUE: usize = PRISE_MAX * 2;
/// Combien de photos fortes essaient d'ouvrir un chapitre après la promue.
const OUVERTURES_ESSAYEES: usize = 12;
/// The most photos a spread carries.
const PRISE_MAX: usize = 8;
/// Une frise revient au plus toutes les quatre planches : une page penchée se
/// remarque, deux de suite lassent.
const FRISE_ESPACEMENT: usize = 4;
/// What a bare share of the pages costs against the crops: a montage that
/// fills the paper beats a tighter fit floating in white.
const POIDS_DU_BLANC: f64 = 0.8;
/// What the previous spread's template costs when it comes back at once ; it
/// fades over the five spreads that follow.
const POIDS_DU_DEJA_VU: f64 = 0.25;
/// What a page given to one photo costs when no breathing is due.
const POIDS_DU_GRAND: f64 = 0.15;
/// Never a fourth spread of the same template family in a row.
const REPEAT_LIMIT: usize = 3;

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
    /// Montages of four to eight carry the book (Alexis, 29/12) ; the
    /// breathing comes from a page of one photo facing them, not from a
    /// spread left half empty.
    pub fn rhythm(self) -> &'static [usize] {
        match self {
            Densite::Aeree => &[1, 2, 2, 3, 1, 2, 4, 2, 1, 3],
            Densite::Equilibree => &[5, 6, 4, 7, 6, 8, 5, 6, 7, 4],
            Densite::Dense => &[7, 8, 6, 8, 7, 8, 6, 8, 8, 7],
        }
    }

    /// After this many spreads without a breathing page, promote one. Held
    /// under the linter's `FLAT_RUN` by the test below, which is what makes
    /// the rhythm a guarantee rather than an intention.
    pub fn force_full_after(self) -> usize {
        match self {
            Densite::Aeree => 3,
            Densite::Equilibree => 4,
            Densite::Dense => 6,
        }
    }

    /// Never two breathing pages closer than this: an album where every
    /// other spread is a solo has no rhythm either.
    pub fn min_break_spacing(self) -> usize {
        match self {
            Densite::Aeree => 2,
            Densite::Equilibree => 3,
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
            Densite::Equilibree => "Des montages de quatre à huit photos, et de temps en temps une photo en grand. Le rythme par défaut.",
            Densite::Dense => "Des montages de six à huit photos. Encore plus de photos retenues, plus petites.",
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

    /// The one pace the app composes at. The others stay in the type to read
    /// the albums already composed at them, and for the CLI's `--densite`.
    pub fn offertes() -> &'static [Densite] {
        &[Densite::Equilibree]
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
pub const PHOTOS_PER_SPREAD_X10: usize = 58;

/// Où le texte d'une ouverture se pose, quand il ouvre sur des photos.
#[derive(Debug, Clone, Copy)]
pub enum TexteOuvert {
    /// En tête de la page de gauche, dans une bande de tant de millimètres.
    Tete(u32),
    /// Sur toute la page de gauche : les photos sont à droite.
    Page,
}

/// Une disposition droite et ses cases sur le format de l'album.
struct Montage {
    nom: &'static str,
    /// La famille, le verso replié.
    famille: &'static str,
    cases: Vec<Rect>,
    /// La case qui tient une page à elle seule, celle de droite s'il y en a deux.
    grande: Option<usize>,
    /// La plus grande case, la première à taille égale : celle que le linter
    /// lit à l'ouverture d'un chapitre.
    tete: usize,
    /// La part des deux pages que les photos ne couvrent pas.
    blanc: f64,
}

/// Ce que [`Composer::choisir`] doit respecter en plus des photos.
#[derive(Clone, Copy, PartialEq)]
enum Souhait {
    /// Le meilleur montage, une grande page seulement si elle s'impose.
    Libre,
    /// Une page pour la photo la plus forte.
    Respiration,
    /// La première photo tient seule la page de droite : un chapitre s'ouvre.
    Ouverture,
    /// Le repli d'une ouverture, quand la photo ne tient pas une page : la
    /// plus grande case de la planche.
    Tete,
}

/// Une planche en cours : ses photos, son gabarit, et quelle photo va où.
struct Planche {
    photos: Vec<Photo>,
    nom: String,
    ordre: Vec<usize>,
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
    /// alors aucune frise n'est posée (C-s2). Lu une fois, à la naissance du
    /// Composer, dans `album.theme` : le rendu, lui, ne lit jamais le thème.
    carnet: Option<String>,
    /// Le dossier est petit, ou c'est un voyage : chaque photo entre au livre,
    /// même celle que rien n'accompagne. Ailleurs, une photo qui reste seule
    /// et ressemble à une autre du chapitre attend dans la réserve : elle ne
    /// vaut pas une demi-planche blanche.
    garde_tout: bool,
    /// La part du rythme à tenir, en centièmes : moins de cent quand le
    /// dossier n'a pas de quoi remplir le livre demandé à pleine cadence. Les
    /// planches portent alors moins de photos, jamais de page vide.
    cadence: usize,
    /// Planches posées depuis la dernière frise.
    depuis_frise: usize,
    /// Les cinq dernières familles, la plus récente en tête.
    deja_vues: Vec<String>,
    /// Les montages droits que le Composer essaie, rangés par nombre de
    /// photos, cases calculées une fois pour ce format.
    montages: std::sync::Arc<Vec<Vec<Montage>>>,
}

impl Composer {
    pub fn new(album: &Album) -> Self {
        Self::avec_densite(album, Densite::default())
    }

    pub fn avec_densite(album: &Album, densite: Densite) -> Self {
        let geom = pdf::geometry(album);
        Self {
            beat: 0,
            since_break: 0,
            family_run: (String::new(), 0),
            ouverture: false,
            geom,
            densite,
            trop_petites: Vec::new(),
            mosaique_de_secours: false,
            carnet: album
                .theme
                .as_deref()
                .and_then(crate::theme::par_id)
                .and_then(|t| t.carnet.clone()),
            garde_tout: false,
            cadence: 100,
            depuis_frise: FRISE_ESPACEMENT / 2,
            deja_vues: Vec::new(),
            montages: std::sync::Arc::new(montages_de(&geom)),
        }
    }

    /// Aucune photo ne reste de côté (voir le champ).
    pub fn avec_toutes_les_photos(mut self) -> Self {
        self.garde_tout = true;
        self
    }

    /// Ralentit le rythme (voir le champ).
    pub fn a_la_cadence(mut self, centiemes: usize) -> Self {
        self.cadence = centiemes;
        self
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
        let assez = photos.len() >= OPENING_MIN_PHOTOS;
        promote_opening(&mut photos, &|p| self.holds_a_page(p));
        if !assez {
            return self.composer_suite(photos, caption, root).0;
        }
        // La photo promue peut ne tenir aucune grande case à côté des autres,
        // ou ne plus être dans le quartile haut une fois les jumelles mises de
        // côté : les plus fortes essaient à sa place, et la première qui ouvre
        // vraiment le chapitre l'emporte.
        let mut fortes: Vec<usize> = (1..photos.len()).collect();
        fortes.sort_by(|&a, &b| note(&photos[b]).total_cmp(&note(&photos[a])));
        fortes.truncate(photos.len().div_ceil(4).min(OUVERTURES_ESSAYEES));
        let mut premier: Option<(Self, Vec<Spread>)> = None;
        for tete in std::iter::once(0).chain(fortes) {
            let mut essai = self.clone();
            let mut suite = photos.clone();
            suite[..=tete].rotate_right(1);
            let (spreads, ouvre) = essai.composer_suite(suite, caption.clone(), root);
            if ouvre {
                *self = essai;
                return spreads;
            }
            premier.get_or_insert((essai, spreads));
        }
        let (essai, spreads) = premier.expect("la photo promue a été essayée");
        *self = essai;
        spreads
    }

    /// Compose ces photos, la première en ouverture. Rend aussi si le chapitre
    /// s'ouvre sur une de ses plus fortes, à la mesure du linter
    /// (`ouverture_faible`).
    fn composer_suite(
        &mut self,
        mut photos: Vec<Photo>,
        caption: Option<String>,
        root: &std::path::Path,
    ) -> (Vec<Spread>, bool) {
        let en_tout = photos.len();
        let feature_threshold = quantile(
            &photos
                .iter()
                .map(Photo::effective_score)
                .collect::<Vec<_>>(),
            FEATURE_QUANTILE,
        );

        let mut planches: Vec<Planche> = Vec::new();
        // Une première photo que rien n'accompagne laisse ouvrir la suivante,
        // et rejoint une planche une fois le chapitre composé.
        let mut attente: Vec<Photo> = Vec::new();
        while !photos.is_empty() || !attente.is_empty() {
            if photos.is_empty() {
                let p = attente.remove(0);
                if !self.rejoindre(&mut planches, &p) {
                    self.poser_seule(p, &mut planches, root);
                }
                continue;
            }
            let debut = planches.is_empty();
            let mut prise = chunk_size(photos.len(), self.beat, self.densite, self.cadence);
            // A chapter never composes into a single spread while it has
            // enough to fill two.
            if debut && prise == photos.len() && prise >= 4 {
                prise = prise.div_ceil(2);
            }

            // Le rythme aéré garde ses photos seules.
            if prise == 1 && photos.len() > 1 && self.holds_a_page(&photos[0]) {
                let p = photos.remove(0);
                let nom = self.page_seule(&p, debut);
                self.noter(&nom);
                planches.push(Planche {
                    photos: vec![p],
                    nom,
                    ordre: vec![0],
                });
                continue;
            }
            prise = prise.max(2);

            let souhait = if debut && en_tout >= OPENING_MIN_PHOTOS {
                Souhait::Ouverture
            } else if self.since_break >= self.densite.force_full_after()
                || (self.since_break >= self.densite.min_break_spacing()
                    && photos
                        .iter()
                        .take(prise)
                        .any(|p| p.meta.taken_reliable && p.effective_score() >= feature_threshold))
            {
                Souhait::Respiration
            } else {
                Souhait::Libre
            };

            let choix = (souhait != Souhait::Ouverture)
                .then(|| self.frise(&photos))
                .flatten()
                .or_else(|| self.prochaine(&photos, prise, souhait))
                .or_else(|| {
                    (souhait == Souhait::Ouverture)
                        .then(|| self.prochaine(&photos, prise, Souhait::Tete))
                        .flatten()
                })
                .or_else(|| {
                    (souhait != Souhait::Libre)
                        .then(|| self.prochaine(&photos, prise, Souhait::Libre))
                        .flatten()
                });
            let choix = match choix {
                None if self.mosaique_de_secours && !photos.is_empty() => {
                    self.prise_qui_tient(&photos)
                }
                c => c,
            };
            if let Some((rangs, (nom, ordre))) = choix {
                let prises = retirer(&mut photos, &rangs);
                self.noter(&nom);
                planches.push(Planche {
                    photos: prises,
                    nom,
                    ordre,
                });
                continue;
            }

            // Nobody ahead shares a spread with this photo. It joins one
            // already laid out rather than facing a blank page.
            let p = photos.remove(0);
            if planches.is_empty() && !photos.is_empty() {
                attente.push(p);
            } else if !self.rejoindre(&mut planches, &p) {
                self.poser_seule(p, &mut planches, root);
            }
        }

        let notes: Vec<f64> = planches
            .iter()
            .flat_map(|pl| pl.photos.iter().map(note))
            .collect();
        let ouvre = notes.len() < OPENING_MIN_PHOTOS
            || planches.first().is_some_and(|pl| {
                let cells = pdf::slots_for(&pl.nom, pl.photos.len(), &self.geom);
                note(&pl.photos[pl.ordre[plus_grande(&cells)]])
                    >= quantile(&notes, OPENING_QUANTILE)
            });
        let mut spreads: Vec<Spread> = planches
            .into_iter()
            .map(|pl| {
                let cells = pdf::slots_for(&pl.nom, pl.photos.len(), &self.geom);
                let slots = pl
                    .ordre
                    .iter()
                    .zip(&cells)
                    .map(|(&k, c)| {
                        let p = &pl.photos[k];
                        Slot::new(relatif(p, root), face_safe_focal(p, c))
                    })
                    .collect();
                Spread {
                    template: pl.nom,
                    slots,
                    caption: None,
                    text: None,
                    edited: false,
                    locked: false,
                    fond_gauche: None,
                    fond_droite: None,
                    objets: Vec::new(),
                }
            })
            .collect();
        if let (Some(c), Some(first)) = (&caption, spreads.first_mut()) {
            first.caption = Some(c.clone());
        }
        (spreads, ouvre)
    }

    /// Le compte du rythme après une planche.
    fn noter(&mut self, nom: &str) {
        let famille = nom.trim_end_matches("_verso").to_string();
        if self.family_run.0 == famille {
            self.family_run.1 += 1;
        } else {
            self.family_run = (famille.clone(), 1);
        }
        self.deja_vues.insert(0, famille);
        self.deja_vues.truncate(5);
        let spec = gabarit::spec(nom);
        if spec.is_some_and(gabarit::respire) {
            self.since_break = 0;
        } else {
            self.since_break += 1;
        }
        if spec.is_some_and(|sp| gabarit::frise(sp).is_some()) {
            self.depuis_frise = 0;
        } else {
            self.depuis_frise += 1;
        }
        self.beat += 1;
    }

    /// La page d'une photo que rien n'accompagne : à fond perdu quand le
    /// recadrage la respecte, dans ses marges sinon.
    fn page_seule(&mut self, p: &Photo, ouverture: bool) -> String {
        self.ouverture = ouverture;
        let nom = if self.fits_full(p) {
            self.with_flip("full1")
        } else {
            self.pick(std::slice::from_ref(p))
                .map_or_else(|| self.with_flip(solo_family(p)), |(nom, _)| nom)
        };
        self.ouverture = false;
        nom
    }

    /// Les photos de la prochaine planche et son montage. La première photo en
    /// est toujours ; les suivantes viennent dans l'ordre, et on n'en saute
    /// que ce qu'il faut pour que toutes tiennent (jumelles, formats mêlés).
    fn prochaine(&self, photos: &[Photo], prise: usize, souhait: Souhait) -> Option<Choix> {
        // Les photos à venir qui ne se ressemblent pas, dans l'ordre : une
        // jumelle attend une planche plus loin.
        let dispo = distinctes(&photos[..photos.len().min(VUE)]);
        // La taille demandée, puis les voisines, la plus grande d'abord.
        let mut tailles: Vec<usize> = (2..=PRISE_MAX.min(dispo.len())).collect();
        tailles.sort_by_key(|&n| (n.abs_diff(prise), std::cmp::Reverse(n)));
        // Jamais une photo seule laissée derrière, tant qu'une autre taille
        // tient ; à défaut, mieux vaut elle que la première.
        let seule = |n: usize| photos.len() - n == 1 && photos.len() > 2;
        let (reste, propres): (Vec<usize>, Vec<usize>) =
            tailles.into_iter().partition(|&n| seule(n));
        let mut retenu: Option<(f64, Choix)> = None;
        for n in propres.into_iter().chain(reste) {
            // Une ou deux photos de plus passent devant la taille demandée
            // quand elles remplissent mieux le papier : des panoramas côte à
            // côte laissent la moitié de la planche blanche, empilés non.
            // Elles ne vident pas pour autant ce qui suffisait à deux planches.
            let vide = n >= crate::pipeline::MIN_CHAPTER_PHOTOS && n == photos.len();
            if retenu.is_some() && (seule(n) || vide || n < prise || n > prise + PLUS_SERRE) {
                continue;
            }
            let fenetre = (n + MARGE_DE_CHOIX).min(dispo.len());
            let mut meilleur: Option<(f64, Choix)> = None;
            for_each_prise(fenetre, n, &mut |choisis, sautees| {
                let rangs: Vec<usize> = choisis.iter().map(|&k| dispo[k]).collect();
                let chunk: Vec<&Photo> = rangs.iter().map(|&j| &photos[j]).collect();
                if let Some((score, nom, ordre)) = self.choisir(&chunk, souhait) {
                    let score = score + 0.02 * sautees as f64;
                    if meilleur.as_ref().is_none_or(|m| score < m.0) {
                        meilleur = Some((score, (rangs, (nom, ordre))));
                    }
                }
                // Les photos dans l'ordre, quand elles tiennent, passent
                // devant tout mélange plus serré.
                sautees == 0 && meilleur.is_some()
            });
            if let Some((score, c)) = meilleur {
                let score = score + POIDS_D_UNE_DE_PLUS * n.saturating_sub(prise) as f64;
                if retenu.as_ref().is_none_or(|r| score < r.0) {
                    retenu = Some((score, c));
                }
            }
        }
        retenu.map(|(_, c)| c)
    }

    /// Le meilleur montage droit pour ces photos, et sa note : les recadrages,
    /// le blanc laissé, et ce que les planches d'avant ont déjà montré.
    fn choisir(&self, chunk: &[&Photo], souhait: Souhait) -> Option<(f64, String, Vec<usize>)> {
        let vedette = match souhait {
            Souhait::Libre => None,
            Souhait::Ouverture | Souhait::Tete => Some(0),
            Souhait::Respiration => (0..chunk.len())
                .filter(|&k| self.holds_a_page(chunk[k]))
                .max_by(|&a, &b| {
                    chunk[a]
                        .effective_score()
                        .total_cmp(&chunk[b].effective_score())
                }),
        };
        if souhait != Souhait::Libre && vedette.is_none() {
            return None;
        }
        let bloquee = (self.family_run.1 >= REPEAT_LIMIT).then_some(self.family_run.0.as_str());
        let mut best: Option<(f64, &Montage, Vec<usize>)> = None;
        for m in self.montages.get(chunk.len())? {
            if bloquee == Some(m.famille) {
                continue;
            }
            // Deux pleines pages ne laissent aucune marge au titre du chapitre.
            if matches!(souhait, Souhait::Ouverture | Souhait::Tete) && m.famille == "g_p_p" {
                continue;
            }
            let trouve = match vedette {
                None => assign_refs(chunk, &m.cases),
                Some(v) if souhait == Souhait::Tete => assign_avec(chunk, &m.cases, m.tete, v),
                Some(v) => {
                    let Some(grande) = m.grande else { continue };
                    if souhait == Souhait::Ouverture && m.cases[grande].x < self.geom.media_w / 2.0
                    {
                        continue;
                    }
                    assign_avec(chunk, &m.cases, grande, v)
                }
            };
            let Some((ordre, ecart)) = trouve else {
                continue;
            };
            let mut score = ecart / chunk.len() as f64 + POIDS_DU_BLANC * m.blanc;
            if let Some(k) = self.deja_vues.iter().position(|f| f == m.famille) {
                score += POIDS_DU_DEJA_VU / (k + 1) as f64;
            }
            if vedette.is_none() && m.grande.is_some() {
                score += POIDS_DU_GRAND;
            }
            // À note égale, la page chargée change de côté d'une planche à
            // l'autre.
            if m.nom.ends_with("_verso") != (self.beat % 2 == 1) {
                score += 0.001;
            }
            if best.as_ref().is_none_or(|b| score < b.0) {
                best = Some((score, m, ordre));
            }
        }
        best.map(|(score, m, ordre)| (score, m.nom.to_string(), ordre))
    }

    /// Sous un thème qui penche ses photos, la frise : six photos dans l'ordre
    /// du temps, reliées par un pointillé, et la plus forte des autres en face.
    fn frise(&self, photos: &[Photo]) -> Option<Choix> {
        let style = self.carnet.as_deref()?;
        if self.depuis_frise < FRISE_ESPACEMENT {
            return None;
        }
        let suffixe = format!("_{style}_fil");
        // Les premières photos qui ne se ressemblent pas, dans l'ordre.
        let rangs = distinctes(&photos[..photos.len().min(VUE)]);
        let mut best: Option<(f64, Choix)> = None;
        for n in [7usize, 8] {
            if rangs.len() < n || photos.len() - n == 1 {
                continue;
            }
            let rangs = &rangs[..n];
            for base in gabarit::frises() {
                if base.capacite != n || !base.nom.ends_with(&suffixe) {
                    continue;
                }
                let nom = self.with_flip(base.nom);
                let Some(page) = gabarit::spec(&nom).and_then(gabarit::frise) else {
                    continue;
                };
                let cells = pdf::slots_for(&nom, n, &self.geom);
                let face: Vec<usize> = (0..n).filter(|c| !page.contains(c)).collect();
                // Les photos d'en face se suivent aussi : une ou deux
                // voisines, prises n'importe où dans la suite.
                for d in 0..=n - face.len() {
                    let en_face = d..d + face.len();
                    let mut ordre = vec![0usize; n];
                    for (c, k) in face.iter().zip(en_face.clone()) {
                        ordre[*c] = k;
                    }
                    for (c, k) in page.clone().zip((0..n).filter(|k| !en_face.contains(k))) {
                        ordre[c] = k;
                    }
                    let Some(ecart) = (0..n)
                        .map(|c| tient(&photos[rangs[ordre[c]]], &cells[c]))
                        .sum::<Option<f64>>()
                    else {
                        continue;
                    };
                    let force: f64 = en_face
                        .map(|k| photos[rangs[k]].effective_score())
                        .sum::<f64>()
                        / face.len() as f64;
                    let score = ecart / n as f64 - 0.05 * force;
                    if best.as_ref().is_none_or(|b| score < b.0) {
                        best = Some((score, (rangs.to_vec(), (nom.clone(), ordre))));
                    }
                }
            }
        }
        best.map(|(_, c)| c)
    }

    /// Une photo que nulle planche ne prend : la réserve si elle ressemble à
    /// une autre du chapitre, une page pour elle sinon.
    fn poser_seule(&mut self, p: Photo, planches: &mut Vec<Planche>, root: &std::path::Path) {
        if !self.garde_tout
            && planches
                .iter()
                .flat_map(|pl| &pl.photos)
                .any(|q| spread_twins(&p, q))
        {
            return;
        }
        let nom = self.page_seule(&p, planches.is_empty());
        // Unless the page itself prints it under the floor: then no cell
        // of the catalogue would, and the photo stays in the reserve,
        // where its alert says so (1.1-a).
        if !printable(&p, &pdf::slots_for(&nom, 1, &self.geom)[0]) {
            self.trop_petites.push(relatif(&p, root));
            return;
        }
        self.noter(&nom);
        planches.push(Planche {
            photos: vec![p],
            nom,
            ordre: vec![0],
        });
    }

    /// Ajoute une photo restée seule à une planche déjà faite du chapitre, la
    /// plus proche d'abord. Faux quand aucune ne peut la prendre.
    fn rejoindre(&self, planches: &mut [Planche], p: &Photo) -> bool {
        for k in (0..planches.len()).rev() {
            let pl = &planches[k];
            let fil = gabarit::spec(&pl.nom).is_some_and(|s| gabarit::frise(s).is_some());
            if fil || pl.photos.len() >= PRISE_MAX || pl.photos.iter().any(|q| spread_twins(p, q)) {
                continue;
            }
            let mut chunk: Vec<&Photo> = pl.photos.iter().collect();
            chunk.push(p);
            // L'ouverture garde sa grande photo ; ailleurs, le montage libre.
            let souhaits: &[Souhait] = if k == 0 {
                &[Souhait::Ouverture, Souhait::Tete]
            } else {
                &[Souhait::Libre]
            };
            if let Some((_, nom, ordre)) = souhaits.iter().find_map(|&s| self.choisir(&chunk, s)) {
                let pl = &mut planches[k];
                pl.photos.push(p.clone());
                pl.nom = nom;
                pl.ordre = ordre;
                return true;
            }
        }
        false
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
        self.noter(&nom);
        Some(spread)
    }

    /// Une prise de quatre photos de même orientation, cherchée dans les seize
    /// suivantes, que `quad` (paysage) ou `quad_portrait` tient à 250 ppi : les
    /// cases de 94 × 126 mm et de 121 × 90 mm sont les seules assez petites pour
    /// une vignette de 960 px de côté court. Rend les rangs retenus (le premier
    /// est la photo de tête) et le gabarit. Sans quasi-doublons, et sans laisser
    /// une photo seule derrière.
    fn prise_qui_tient(&self, photos: &[Photo]) -> Option<Choix> {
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

/// Une prise dans les photos à venir : leurs rangs, puis le gabarit et quelle
/// photo de la prise va dans chaque case.
type Choix = (Vec<usize>, (String, Vec<usize>));

/// La plus grande case d'une planche, la première à taille égale : celle que
/// l'œil prend d'abord, et que le linter lit à l'ouverture d'un chapitre.
pub(crate) fn plus_grande(cases: &[Rect]) -> usize {
    let aire = |c: usize| cases[c].w * cases[c].h;
    (1..cases.len()).fold(0, |m, c| if aire(c) > aire(m) * 1.01 { c } else { m })
}

/// Ce que vaut une photo pour ouvrir, étoiles comprises : la mesure du linter.
fn note(p: &Photo) -> f64 {
    p.analysis.score() * crate::audit::rating_factor(p.meta.rating)
}

/// Le chemin d'une photo dans son dossier.
fn relatif(p: &Photo, root: &std::path::Path) -> String {
    p.path
        .strip_prefix(root)
        .unwrap_or(&p.path)
        .to_string_lossy()
        .to_string()
}

/// Retire ces rangs (croissants) et rend leurs photos ; les autres gardent
/// leur ordre.
fn retirer(photos: &mut Vec<Photo>, rangs: &[usize]) -> Vec<Photo> {
    rangs
        .iter()
        .enumerate()
        .map(|(deja, &j)| photos.remove(j - deja))
        .collect()
}

/// Toutes les prises de `n` rangs parmi `fenetre`, le premier compris, de
/// celle qui n'en saute aucun à celles qui sautent le plus loin. `f` rend vrai
/// pour arrêter.
fn for_each_prise(fenetre: usize, n: usize, f: &mut dyn FnMut(&[usize], usize) -> bool) {
    let mut rangs: Vec<usize> = (0..n).collect();
    loop {
        if f(&rangs, rangs[n - 1] + 1 - n) {
            return;
        }
        // La combinaison suivante, le rang 0 fixe.
        let Some(k) = (1..n).rev().find(|&k| rangs[k] < fenetre - n + k) else {
            return;
        };
        rangs[k] += 1;
        for j in k + 1..n {
            rangs[j] = rangs[j - 1] + 1;
        }
    }
}

/// Les montages droits qui remplissent deux pages, rangés par nombre de
/// photos : le catalogue, les gabarits retenus au banc et les montages.
fn montages_de(g: &SpreadGeometry) -> Vec<Vec<Montage>> {
    let mut out: Vec<Vec<Montage>> = (0..=PRISE_MAX).map(|_| Vec::new()).collect();
    let papier = (g.media_w - 2.0 * g.bleed) * (g.media_h - 2.0 * g.bleed);
    for sp in gabarit::offerts() {
        if !(2..=PRISE_MAX).contains(&sp.capacite) || !gabarit::montage_droit(sp) {
            continue;
        }
        let cases = pdf::slots_for(sp.nom, sp.capacite, g);
        let (a, b) = gabarit::par_page(sp);
        let grande = if b == 1 {
            Some(a)
        } else {
            (a == 1).then_some(0)
        };
        let couvert: f64 = cases.iter().map(|c| c.w * c.h).sum();
        let tete = plus_grande(&cases);
        out[sp.capacite].push(Montage {
            tete,
            nom: sp.nom,
            famille: sp.nom.trim_end_matches("_verso"),
            cases,
            grande,
            blanc: (1.0 - couvert / papier).max(0.0),
        });
    }
    out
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
    let scores: Vec<f64> = photos.iter().map(note).collect();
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
    assign_refs(&chunk.iter().collect::<Vec<_>>(), cells)
}

fn assign_refs(chunk: &[&Photo], cells: &[Rect]) -> Option<(Vec<usize>, f64)> {
    let n = cells.len();
    if chunk.len() != n {
        return None;
    }
    let mut ci: Vec<usize> = (0..n).collect();
    ci.sort_by(|&a, &b| (cells[a].w / cells[a].h).total_cmp(&(cells[b].w / cells[b].h)));
    let mut pi: Vec<usize> = (0..n).collect();
    pi.sort_by(|&a, &b| {
        chunk[a]
            .analysis
            .aspect()
            .total_cmp(&chunk[b].analysis.aspect())
    });
    let mut order = vec![0usize; n];
    let mut score = 0.0;
    for (&c, &p) in ci.iter().zip(&pi) {
        score += tient(chunk[p], &cells[c])?;
        order[c] = p;
    }
    Some((order, score))
}

/// [`assign`], la photo `vedette` d'abord posée dans la case `grande`.
fn assign_avec(
    chunk: &[&Photo],
    cells: &[Rect],
    grande: usize,
    vedette: usize,
) -> Option<(Vec<usize>, f64)> {
    if chunk.len() != cells.len() {
        return None;
    }
    let ecart = tient(chunk[vedette], &cells[grande])?;
    let photos: Vec<usize> = (0..chunk.len()).filter(|&k| k != vedette).collect();
    let places: Vec<usize> = (0..cells.len()).filter(|&c| c != grande).collect();
    let (ordre, score) = assign_refs(
        &photos.iter().map(|&k| chunk[k]).collect::<Vec<_>>(),
        &places.iter().map(|&c| cells[c]).collect::<Vec<_>>(),
    )?;
    let mut order = vec![vedette; chunk.len()];
    for (c, k) in places.iter().zip(ordre) {
        order[*c] = photos[k];
    }
    Some((order, score + ecart))
}

/// Ce que coûte cette photo dans cette case, ou `None` quand elle n'y va pas :
/// orientation trahie, trop peu de points, visage contre un bord coupé.
fn tient(p: &Photo, cell: &Rect) -> Option<f64> {
    let a = p.analysis.aspect();
    let ca = cell.w / cell.h;
    ((a / ca).max(ca / a) <= ASPECT_BETRAYAL && printable(p, cell) && face_feasible(p, cell))
        .then(|| (a / ca).ln().abs())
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

/// Les rangs de ces photos sans jumelle devant elles, la première comprise.
fn distinctes(photos: &[Photo]) -> Vec<usize> {
    let mut rangs: Vec<usize> = Vec::new();
    for (j, p) in photos.iter().enumerate() {
        if rangs.iter().all(|&k| !spread_twins(p, &photos[k])) {
            rangs.push(j);
        }
    }
    rangs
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

fn quantile(scores: &[f64], q: f64) -> f64 {
    if scores.is_empty() {
        return f64::MAX;
    }
    let mut sorted = scores.to_vec();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let idx = ((sorted.len() as f64 - 1.0) * q).round() as usize;
    sorted[idx]
}

/// How many photos the next spread aims for. The end of a chapter is cut in
/// even shares, so it never trails off on a spread of one or two.
fn chunk_size(remaining: usize, beat: usize, densite: Densite, cadence: usize) -> usize {
    let rhythm = densite.rhythm();
    let plein = rhythm[beat % rhythm.len()];
    let take = ((plein * cadence + 50) / 100).clamp(plein.min(2), PRISE_MAX);
    if remaining <= take {
        remaining
    } else if take > 2 && remaining < take + 4 {
        remaining.div_ceil(2)
    } else {
        take
    }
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
    // Un centième de pixel de plus que ce que le linter exige : posée pile sur
    // la marge, une fenêtre passait dessous à l'arrondi.
    let m = FACE_MARGIN * visible + 0.01;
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

    /// Une empreinte à 32 bits au moins de toutes les autres, jusqu'à 128.
    fn hadamard(n: u64) -> u64 {
        let n = n % 128;
        (0..64u64).fold(0, |h, b| {
            h | (u64::from(((n & 63 & b).count_ones() as u64 + (n >> 6)) % 2 == 1) << b)
        })
    }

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
                // Une ligne de Hadamard : 32 bits d'écart, toujours.
                dhash: hadamard(n),
                phash: hadamard(n),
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
        photos[4] = photo(4, 400, 400);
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

    /// 1.1-a2 : un chapitre fait seulement de photos de 400 px ne produit
    /// aucune planche, et toutes ses photos sont comptées comme écartées.
    #[test]
    fn un_chapitre_de_photos_trop_petites_ne_produit_rien_et_les_compte() {
        let photos: Vec<Photo> = (0..4).map(|n| photo(n, 400, 400)).collect();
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
    /// et se lisait comme une fin (vu sur l'album de la démo, planche 11). Sa
    /// grande photo tient seule la page de droite, d'autres remplissent l'autre.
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
            let cases = pdf::slots_for(
                &ouverture.template,
                ouverture.slots.len(),
                &pdf::geometry(&album),
            );
            let tete = cases[plus_grande(&cases)];
            assert!(
                tete.x > cases.iter().map(|c| c.x).fold(f64::MAX, f64::min),
                "chapitre {k} s'ouvre à gauche : {}",
                ouverture.template
            );
            assert_eq!(
                gabarit::par_page(gabarit::spec(&ouverture.template).unwrap()).1,
                1
            );
            assert!(ouverture.slots.len() > 1, "la page d'en face est remplie");
        }
    }

    #[test]
    fn la_fin_d_un_chapitre_se_partage_en_parts_egales() {
        let d = Densite::Equilibree;
        // Le premier temps vaut cinq.
        assert_eq!(chunk_size(20, 0, d, 100), 5);
        assert_eq!(chunk_size(6, 0, d, 100), 3);
        assert_eq!(chunk_size(8, 0, d, 100), 4);
        assert_eq!(chunk_size(5, 0, d, 100), 5);
        assert_eq!(chunk_size(1, 0, d, 100), 1);
        // Un dossier qui n'a pas de quoi remplir le livre ralentit, sans
        // jamais tomber à une photo par planche.
        assert_eq!(chunk_size(20, 0, d, 50), 3);
        assert_eq!(chunk_size(20, 0, d, 35), 2);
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

    /// Un chapitre de `n` photos de 4:3, assez grandes pour toute case, prises
    /// à une heure d'écart : aucune scène commune.
    fn chapitre_paysage(n: u64) -> Chapter {
        let photos: Vec<Photo> = (0..n)
            .map(|k| {
                let mut p = photo(k, 4000, 3000);
                p.meta.taken += chrono::Duration::hours(k as i64);
                p
            })
            .collect();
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

    /// Sous un thème carnet, une frise revient de loin en loin : six photos qui
    /// se suivent dans le temps, au style du thème, les autres planches droites.
    #[test]
    fn un_theme_carnet_pose_des_frises_dans_l_ordre_du_temps() {
        let album = album_au_theme(Some("vacances"));
        let spreads =
            Composer::new(&album).compose(&chapitre_paysage(80), None, std::path::Path::new("/"));
        let mut derniere: Option<usize> = None;
        let mut frises = 0;
        for (i, s) in spreads.iter().enumerate() {
            let Some(page) = gabarit::spec(&s.template).and_then(gabarit::frise) else {
                assert!(!s.template.contains("_k"), "{}", s.template);
                continue;
            };
            frises += 1;
            assert!(s.template.contains("_k5w6_fil"), "{} : style", s.template);
            assert!(derniere.is_none_or(|d| i - d > FRISE_ESPACEMENT));
            derniere = Some(i);
            let srcs: Vec<&str> = s.slots[page].iter().map(|sl| sl.src.as_str()).collect();
            assert_eq!(srcs.len(), 6);
            assert!(srcs.windows(2).all(|w| w[0] < w[1]), "{srcs:?}");
        }
        assert!(
            frises >= 2,
            "{frises} frises sur {} planches",
            spreads.len()
        );
    }

    /// Aucune planche à moitié vide, à toutes les tailles de chapitre et à
    /// toutes les densités qui ne demandent pas de blanc ; chaque photo une
    /// fois et une seule.
    #[test]
    fn aucune_planche_ne_garde_une_page_vide() {
        for densite in [Densite::Equilibree, Densite::Dense] {
            for n in 2..40u64 {
                let album = album_au_theme(None);
                let spreads = Composer::avec_densite(&album, densite)
                    .avec_toutes_les_photos()
                    .compose(&chapitre_paysage(n), None, std::path::Path::new("/"));
                let mut srcs: Vec<&str> = Vec::new();
                for s in &spreads {
                    let (a, b) = gabarit::par_page(gabarit::spec(&s.template).unwrap());
                    assert!(a > 0 && b > 0, "{n} photos : {}", s.template);
                    srcs.extend(s.slots.iter().map(|sl| sl.src.as_str()));
                }
                srcs.sort_unstable();
                srcs.dedup();
                assert_eq!(srcs.len(), n as usize, "{n} photos");
                assert_eq!(
                    spreads.iter().map(|s| s.slots.len()).sum::<usize>(),
                    n as usize
                );
            }
        }
    }

    /// Une photo que rien n'accompagne et qui ressemble à une autre attend
    /// dans la réserve ; un petit dossier ou un voyage la garde quand même.
    #[test]
    fn une_jumelle_restee_seule_attend_sauf_dans_un_petit_dossier() {
        let mut ch = chapitre_paysage(3);
        ch.photos[2].analysis = ch.photos[0].analysis.clone();
        let album = album_au_theme(None);
        let compte = |c: &mut Composer| {
            c.compose(&ch, None, std::path::Path::new("/"))
                .iter()
                .map(|s| s.slots.len())
                .sum::<usize>()
        };
        assert_eq!(compte(&mut Composer::new(&album)), 2);
        assert_eq!(
            compte(&mut Composer::new(&album).avec_toutes_les_photos()),
            3
        );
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
}
