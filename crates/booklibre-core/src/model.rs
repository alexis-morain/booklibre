//! Album data model. `album.json` is the project's interchange format:
//! human-readable, diffable, hand-repairable.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Album {
    pub version: u32,
    /// L'identité de l'album (schéma 7) : un UUID v4, posé à la création ou à
    /// la migration, et que rien ne change ensuite — un album déplacé, copié
    /// ou synchronisé reste le même album. La clé de `lieu.json`
    /// ([`crate::portable`]). Absent d'un fichier d'avant le 7, posé à la
    /// première écriture.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub album_id: String,
    pub title: String,
    /// Le dossier des photos **sur cette machine**, en mémoire seulement.
    ///
    /// **Jamais écrit** (schéma 7, `skip_serializing`) : un chemin absolu est
    /// celui d'une machine, faux partout ailleurs. Il vit dans `lieu.json` à
    /// côté d'`album.json`, et il est posé ici par la résolution de
    /// [`crate::portable::lire`], la seule porte qui lit un album. Lu dans un
    /// fichier de schéma 6 ou moins, il est ce que la migration recopie dans
    /// `lieu.json` avant de le retirer.
    #[serde(default, skip_serializing)]
    pub root: String,
    /// Trim size of a single page, in millimetres.
    pub trim_mm: Size,
    pub bleed_mm: f64,
    pub spreads: Vec<Spread>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cover: Option<Cover>,
    /// The pace the album was composed at, chosen at the first build. Kept
    /// in the file so a recomposition keeps it: an album that changed
    /// density halfway would rebuild itself around spreads the user pinned
    /// under the other pace. Absent on albums composed before the choice
    /// existed, and read as the default.
    #[serde(default, skip_serializing_if = "crate::layout::Densite::is_default")]
    pub densite: crate::layout::Densite,
    /// What the composition knew about the album, kept for the colophon
    /// page. Stored rather than recomputed: the counts, the span, the towns
    /// and the cameras all cost a full reopen of every original, and the
    /// facts do not change when the album is edited. Absent on albums
    /// composed before the page existed, and the page is then simply not
    /// offered.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub colophon: Option<crate::colophon::Faits>,
    /// Non-destructive adjustments, keyed by `Slot::src`. A property of the
    /// photograph, never of the cell: a photo on a spread and on the cover is
    /// adjusted once, a recomposition that rebuilds the spreads cannot lose
    /// it, and `reprise` — which reads `spreads` only — stays blind to it by
    /// construction. Applied where pixels are resolved (screen and export),
    /// never written to an original. An identity entry leaves the table at
    /// the edit that produced it, so absence means « no adjustment ».
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub reglages: std::collections::BTreeMap<String, Reglage>,
    /// The face the whole book is set in — captions, chapter titles,
    /// half-title, colophon, cover and spine. Absent means the face this
    /// crate ships, which is what every album composed before the picker
    /// existed says, and it needs no migration to say it: like `reglages`
    /// and `colophon` before it, the field is additive and absence is a
    /// meaning rather than a gap. It moved no schema, and the bump to 3 that
    /// came later is not its: an additive field never needs one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub police: Option<Police>,
    /// Ce que la machine écrit sous chaque photo : sa date, son lieu, ou les
    /// deux (1.2-b). Absent veut dire rien, et c'est ce que dit tout album
    /// d'avant : additif comme `police`, sans montée de schéma. Les mots
    /// eux-mêmes sont posés sur les cases, [`Slot::mention`], par
    /// [`crate::legende::poser_mentions`] et par rien d'autre.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub legendes: Option<Legendes>,
    /// La page « Le voyage en chiffres » (P-s6) est demandée, dans un album de
    /// voyage : une planche `texte` en fin de livre, dérivée du voyage et
    /// reposée par la composition. Additif, absent quand faux.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub chiffres: bool,
    /// L'aperçu partageable de cet album (A-s2) : le lien public et l'instant
    /// où le serveur le retire. Additif comme `police`, sans montée de schéma.
    /// **Ni l'identifiant ni le jeton de gestion n'y sont jamais** : ils vivent
    /// dans les données de l'app (`apercus.json`) et ne voyagent pas avec le
    /// dossier. Un dossier copié porte donc le lien, et pas le droit de le
    /// mettre à jour ni de le supprimer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub apercu: Option<Apercu>,
    /// Les pays pour lesquels une page d'ouverture a été refusée (`JP`, ou
    /// `JP-2` au second séjour) : l'app ne la propose plus. Additif, sans
    /// montée de schéma : une version qui l'ignore la proposera de nouveau.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pays_refuses: Vec<String>,
    /// La face des titres (T-s1) : les légendes de chapitre, le titre de la
    /// couverture et celui du dos. Absente, ils sont dans la face du livre,
    /// [`Album::police`], et le PDF est celui d'avant à l'octet. Additive comme
    /// `police`, sans montée de schéma : une version qui ne la connaît pas
    /// l'ignore et la perd à l'enregistrement, les titres retombent dans la
    /// face du livre. Son fichier suit la grammaire des faces d'objet
    /// (`objet-*.ttf`, [`crate::font::fichier_objet_valide`]) : le nom du livre
    /// n'a que deux valeurs, et ce fichier-ci doit pouvoir coexister avec elles.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub police_titres: Option<Police>,
    /// Le corps des légendes, pour tout le livre. Absent veut dire normal, et
    /// le PDF est celui d'avant à l'octet. Additif, sans montée de schéma : une
    /// version qui ne le connaît pas l'ignore et le perd à l'enregistrement,
    /// les légendes retombent au corps normal. Une taille venue d'une version
    /// plus récente se lit normale : elle n'empêche jamais un album de s'ouvrir.
    #[serde(
        default,
        deserialize_with = "taille_legendes_lue",
        skip_serializing_if = "TailleLegendes::est_normale"
    )]
    pub taille_legendes: TailleLegendes,
    /// La face des légendes, celles des photos et celle de la planche. Absente,
    /// les premières sont dans la face du livre et la seconde dans celle des
    /// titres, comme avant. Même grammaire de fichier et même compatibilité que
    /// [`Album::police_titres`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub police_legendes: Option<Police>,
    /// Le nom du thème posé sur cet album (T-s1), pour l'écran et rien
    /// d'autre : les valeurs du thème sont **copiées** dans les champs de
    /// l'album ([`crate::theme::appliquer_theme`]), et **le rendu ne lit
    /// jamais ce champ**. Additif, sans montée de schéma : un album à thème
    /// s'ouvre, s'enregistre et s'exporte dans une version qui ne connaît pas
    /// les thèmes, qui perd le nom et garde les valeurs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub theme: Option<String>,
    /// L'identité de chaque photo que l'album cite (schéma 7) : `src` relatif
    /// → SHA-256 de l'original, en hexadécimal minuscule. Couvre toute photo
    /// citée par `album.json` (cases, couverture, quatrième, réglages) **et**
    /// par `curation.json` (la réserve comprise). Obligatoire à l'écriture,
    /// facultative à la lecture : une entrée vide ou fausse se recalcule et
    /// se dit ([`crate::portable`]), jamais un refus.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub photos: std::collections::BTreeMap<String, String>,
}

/// Le lien d'un aperçu publié, tel que le serveur l'a rendu.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Apercu {
    pub url: String,
    pub expire_le: String,
}

/// Le corps des légendes d'un livre : trois tailles nommées, jamais un nombre
/// libre. Les corps, la descente sous la photo et l'encombrement en découlent
/// ([`CorpsLegendes`]), pour la scène, le PDF, le prévol et l'écran.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TailleLegendes {
    #[default]
    Normale,
    Grande,
    TresGrande,
}

impl TailleLegendes {
    pub const TOUTES: [Self; 3] = [Self::Normale, Self::Grande, Self::TresGrande];

    // La signature est celle que `skip_serializing_if` demande.
    #[allow(clippy::trivially_copy_pass_by_ref)]
    pub fn est_normale(&self) -> bool {
        *self == Self::Normale
    }

    /// Les corps que cette taille demande.
    pub fn corps(self) -> CorpsLegendes {
        CorpsLegendes(match self {
            Self::Normale => 0,
            Self::Grande => 4,
            // 7 et non 8 : à 14 points la boîte d'encre tient entre deux
            // photos d'une page de 210, dont l'intervalle fait 7 mm.
            Self::TresGrande => 7,
        })
    }
}

/// Les corps des légendes, en points ajoutés aux corps normaux. Entre deux
/// tailles du livre il y a des paliers : une légende qui n'a pas toute sa place
/// prend le plus grand qui tient, au lieu de retomber d'un coup à la normale.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CorpsLegendes(u8);

impl CorpsLegendes {
    pub const NORMAL: Self = Self(0);
    /// L'écart entre deux paliers, en points. Ceux de la très grande passent
    /// par la grande : l'export de la géométrie n'en décrit qu'une suite.
    const PALIER: usize = 3;

    pub fn est_normal(self) -> bool {
        self == Self::NORMAL
    }

    /// Les points ajoutés : la clé du palier dans l'export de la géométrie.
    pub fn plus_pt(self) -> u8 {
        self.0
    }

    /// Le corps d'une légende de photo.
    pub fn photo_pt(self) -> f64 {
        crate::pdf::PHOTO_CAPTION_SIZE_PT + f64::from(self.0)
    }

    /// Le corps de la légende d'une planche.
    pub fn planche_pt(self) -> f64 {
        crate::pdf::CAPTION_SIZE_PT + f64::from(self.0)
    }

    /// La ligne de base sous le bas de la photo. Elle descend d'autant que les
    /// capitales montent : agrandie, une légende ne touche pas sa photo.
    /// Le moins possible, pour que la plus grande tienne au-dessus de la coupe :
    /// à 0,7, sa boîte d'encre mord sur la photo.
    pub fn descente_mm(self) -> f64 {
        crate::pdf::PHOTO_CAPTION_DROP_MM + f64::from(self.0) * 25.4 / 72.0 * 0.73
    }

    /// Ces corps puis les paliers plus petits, le normal exclu : l'ordre où la
    /// scène les essaie quand la place manque.
    pub fn paliers(self) -> impl Iterator<Item = Self> {
        (1..=self.0).rev().step_by(Self::PALIER).map(Self)
    }
}

fn taille_legendes_lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<TailleLegendes, D::Error> {
    let v = serde_json::Value::deserialize(d)?;
    Ok(serde_json::from_value(v).unwrap_or_default())
}

/// Le réglage « sous les photos » d'un album.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Legendes {
    pub contenu: Mention,
    #[serde(default)]
    pub date: FormatDate,
    /// La langue des mots, celle de l'interface au moment du choix : un
    /// album rouvert dans l'autre langue garde les siens, comme la garde et
    /// le colophon, et une photo posée plus tard parle comme ses voisines.
    #[serde(default)]
    pub langue: crate::langue::Langue,
    /// La météo de l'étape au bout de la mention, dans un album de voyage
    /// (P-s6) : « 31 °C, pluie ». Une composante qu'on ôte ; absente d'un
    /// album d'avant, donc fausse, et jamais écrite quand elle l'est.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub meteo: bool,
}

/// Ce qu'une mention dit d'une photo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mention {
    Date,
    Lieu,
    DateLieu,
}

/// La forme d'une date de mention. Pas de forme numérique : 27/10 se lit à
/// l'envers en anglais américain.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FormatDate {
    /// « 27 octobre 2013 »
    #[default]
    Jour,
    /// « 27 oct. 2013 »
    Court,
    /// « octobre 2013 »
    Mois,
}

/// The face copied beside `album.json`, and who it was when it was chosen.
///
/// Three strings and no path: the file lives in the album's own folder under
/// one of two names, so a moved album carries its face with it and nothing
/// ever has to look for a font on the machine that opens it. The two names
/// are the whole vocabulary — [`crate::font::POLICE_TTF`] and
/// [`crate::font::POLICE_OTF`] — which is also what keeps a hand-repaired
/// `album.json` from naming a file outside the folder.
///
/// The names are kept because they are what a screen says and what a
/// colophon page could print one day. They are never used to *find* a face:
/// looking a font up by name on the opening machine is exactly the bug this
/// whole session exists to prevent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Police {
    /// File name beside `album.json`, never a path.
    pub fichier: String,
    /// PostScript name of the face, as it goes in `/BaseFont`.
    pub postscript: String,
    /// Readable name at the time of the choice, family and style joined.
    pub nom: String,
}

/// One photograph's adjustments: exposure, contrast, black and white.
/// The transform these numbers name is defined once, in [`crate::reglage`],
/// and it is the CSS filter formula — which is what lets the editor show it
/// with one line of style.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Reglage {
    /// Exposure, in stops of the CSS `brightness(2^expo)`, clamped to ±1:
    /// enough to rescue a shot, not a darkroom.
    #[serde(default)]
    pub expo: f64,
    /// Contrast, `contrast(2^contraste)` around the 0,5 pivot, clamped to ±1.
    #[serde(default)]
    pub contraste: f64,
    /// Black and white: luma 709, the coefficients of `grayscale(1)`.
    #[serde(default)]
    pub nb: bool,
}

impl Reglage {
    /// The adjustment that adjusts nothing. Never stored: an identity entry
    /// leaves the table at the edit that produced it.
    pub fn est_identite(&self) -> bool {
        self.expo == 0.0 && self.contraste == 0.0 && !self.nb
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Size {
    pub w: f64,
    pub h: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Spread {
    pub template: String,
    pub slots: Vec<Slot>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub caption: Option<String>,
    /// Free text of a `texte` spread. Lines are printed as typed: the editor
    /// signals overlong lines, nothing is ever wrapped or cut silently.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// Touched by hand in the editor. A recomposition never rebuilds it.
    #[serde(default, skip_serializing_if = "is_false")]
    pub edited: bool,
    /// Pinned by the user without being edited. Same recomposition shield.
    #[serde(default, skip_serializing_if = "is_false")]
    pub locked: bool,
    /// Free objects, the first thing this file has ever stored that no
    /// template can produce (wave 6.2). **Their order is their depth**, like
    /// every other depth in this project: object *n* prints over object
    /// *n − 1*, and all of them print over what the template produced.
    ///
    /// The field is additive and absent when empty, so an album that carries
    /// none is byte-identical to one written before free objects existed —
    /// the precedent is `Album::police`. **The schema moved anyway**, at 6.4,
    /// and not to convert anything: 3 is what tells a build that knows
    /// nothing of free objects to refuse the file rather than open it and
    /// drop them at the next save. See [`SCHEMA`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub objets: Vec<Objet>,
    /// Le fond de la page de gauche, `#rrggbb` ; absent, le blanc du papier
    /// (F-s1). Additif comme [`Cover::fond`] et sans montée de schéma : une
    /// version plus ancienne l'ignore et le perd à l'enregistrement, la page
    /// retombe en blanc, perte bénigne et visible. Il se lit par
    /// [`Spread::fond_rgb`] et rien d'autre.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fond_gauche: Option<String>,
    /// Le fond de la page de droite, mêmes règles que [`Spread::fond_gauche`].
    /// Une page n'a que le sien : l'aplat s'arrête au pli.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fond_droite: Option<String>,
}

impl Spread {
    /// Le fond que la page `cote` demande, s'il se lit. **La seule porte** :
    /// la même règle que [`Cover::fond_rgb`], dont elle partage la lecture.
    /// Une valeur hors `#rrggbb` vaut « pas de fond » et se signale au
    /// journal ; elle n'empêche ni l'ouverture ni l'export.
    pub fn fond_rgb(&self, cote: crate::imposition::Cote) -> Option<[f64; 3]> {
        use crate::imposition::Cote;
        let (f, ou) = match cote {
            Cote::Gauche => (self.fond_gauche.as_deref()?, "page de gauche"),
            Cote::Droite => (self.fond_droite.as_deref()?, "page de droite"),
        };
        fond_lu(f, ou)
    }

    /// Les fonds illisibles de la planche, signalés au journal sans rien
    /// changer : l'appel de l'ouverture d'un album (`load_album`).
    pub fn signaler_fonds(&self) {
        use crate::imposition::Cote;
        let _ = self.fond_rgb(Cote::Gauche);
        let _ = self.fond_rgb(Cote::Droite);
    }

    /// Rend à chaque photo la taille de sa case : ce que fait toute disposition
    /// nouvelle, un cadre ne vaut que dans la case où la main l'a posé.
    pub fn photos_pleines(&mut self) {
        for s in &mut self.slots {
            s.cadre = None;
            s.voile = false;
            s.habit = None;
        }
    }

    /// Une planche sans rien : ni photo, ni légende, ni texte.
    pub fn vide() -> Self {
        Spread {
            template: "vide".into(),
            slots: Vec::new(),
            caption: None,
            text: None,
            edited: false,
            locked: false,
            fond_gauche: None,
            fond_droite: None,
            objets: Vec::new(),
        }
    }

    /// Le rang du bloc qui porte le titre du chapitre, s'il y en a un.
    pub fn bloc_titre(&self) -> Option<usize> {
        self.objets
            .iter()
            .position(|o| matches!(o.contenu, Contenu::Texte { chapitre: true, .. }))
    }

    /// Le nom du chapitre tel que la petite légende l'imprime : rien quand un
    /// bloc le porte déjà en grand. **Qui dessine ou mesure la légende passe
    /// par ici**, qui cherche le nom du chapitre lit `caption`.
    pub fn chapitre_en_legende(&self) -> Option<&str> {
        self.caption
            .as_deref()
            .filter(|_| self.bloc_titre().is_none())
    }

    /// Survives a recomposition untouched.
    pub fn pinned(&self) -> bool {
        self.edited || self.locked
    }
}

/// One free object on a spread: a box, an angle, and what fills it.
///
/// The box is in the engine's own frame — millimetres, origin bottom-left of
/// the media box — like every rectangle this crate computes. It is stored
/// rather than derived because nothing else can produce it: a template owns
/// its slots, and this is precisely what no template owns.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Objet {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    /// Degrees, counter-clockwise, **around the rectangle's centre**. An
    /// angle and an origin, never an arbitrary matrix: everything that
    /// measures this object has to be able to recover its four corners, and
    /// a matrix would let a shear in through the same door.
    ///
    /// Absent = 0, so an album whose objects are all upright is byte-identical
    /// to one written before the field existed.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub angle: f64,
    /// What the object is: a block of text, or an ornament taken from the
    /// pack. The tag that tells them apart has been in the file since the
    /// first free object, so an ornament costs no migration.
    #[serde(flatten)]
    pub contenu: Contenu,
    /// L'encre du texte d'un bloc, ou de l'unique remplissage d'un ornement,
    /// en `#rrggbb`. Une chaîne plutôt que trois nombres : le fichier se
    /// répare à la main, et une couleur s'y lit comme on la tape partout.
    /// Elle se lit à un seul endroit, [`crate::couleur::parse`]. Une chaîne
    /// qui ne dit rien de sensé retombe sur le défaut, l'export ne casse pas.
    ///
    /// Absente, c'est l'encre d'avant le champ : l'encre de texte du livre
    /// pour un bloc, le noir pour un ornement. Un album qui n'en porte aucune
    /// écrit donc le PDF d'avant, à l'octet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub couleur: Option<String>,
    /// La face propre d'un bloc, copiée à côté d'`album.json` comme celle du
    /// livre. Absente, c'est la face de l'album. Elle ne vaut que pour un
    /// bloc : un ornement n'en porte pas, et une police écrite là à la main
    /// est ignorée, pas refusée.
    ///
    /// On stocke la face résolue, jamais un drapeau. Gras et italique sont
    /// des faces à part entière, donc le PDF n'invente jamais un glyphe, et
    /// l'état gras d'un bloc se relit dans la face où il est posé. Le nom de
    /// fichier obéit à une grammaire fermée,
    /// [`crate::font::fichier_objet_valide`], jugée avant tout chemin.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub police: Option<Police>,
}

/// What fills a free object.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Contenu {
    /// A block of text the reader placed. Unlike the three text *pages*,
    /// which print their lines as typed, a block has a width the reader drew,
    /// and a width is what a block means: it wraps at word boundaries, in its
    /// own face ([`Objet::police`]) or the album's. Nothing is wrapped in
    /// silence: what does not fit
    /// runs past the bottom, the scene says so, and a single word wider than
    /// the box is reported rather than cut.
    Texte {
        texte: String,
        taille_pt: f64,
        /// Absent = the natural leading of that size (1.35 x), the ratio this
        /// engine has drawn a line box with since the first caption.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        interligne_mm: Option<f64>,
        #[serde(default, skip_serializing_if = "Alignement::est_defaut")]
        alignement: Alignement,
        /// Ce bloc est le titre du chapitre que sa planche ouvre, en grand
        /// (O1). [`Spread::caption`] reste le nom du chapitre, et les gestes
        /// d'édition tiennent les deux ensemble ; la petite légende ne
        /// s'imprime plus ([`Spread::chapitre_en_legende`]). Absent = non.
        #[serde(default, skip_serializing_if = "is_false")]
        chapitre: bool,
    },
    /// A typographic ornament: a fleuron closing a chapter, a rule parting
    /// two blocks. **The content carries the identity, never the drawing**:
    /// no scale, no mirror. The box already holds the size and the angle, and
    /// one more field would be a second source of truth for a geometry
    /// [`Objet`] owns. Its colour is the object's, [`Objet::couleur`], shared
    /// with the block.
    ///
    /// `pack` travels beside `id` so a second pack can arrive one day without
    /// identifiers having to be unique across packs.
    Ornement { pack: String, id: String },
    /// A sticker: a coloured drawing from a sticker pack (S-s1). Like the
    /// ornament, **the content carries the identity and nothing else** — the
    /// box keeps the `viewBox`'s aspect ratio, the angle is the object's. Unlike
    /// the ornament, **its colours are its own**: [`Objet::couleur`] never
    /// applies to it (S-s0, decision 5). A sticker may sit on a photograph,
    /// never across the fold.
    Sticker { pack: String, id: String },
    /// Un aplat uni, la seule chose qui passe **sous** les photos : il fait le
    /// fond d'un sujet ou d'un tirage. `contour` est le nom d'un contour
    /// ([`crate::contour`]) ; absent ou inconnu, la boîte entière. Sa couleur
    /// est [`Objet::couleur`], [`Contenu::APLAT`] quand elle manque.
    Forme {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        contour: Option<String>,
    },
    /// Une carte (P-s5, C-s3b) : sa **source** (les étapes `debut..fin` du
    /// `voyage.json` à côté des photos, ou l'itinéraire tiré des photos de
    /// l'album) et ses **réglages**. **Le contenu ne porte rien d'autre** :
    /// jamais un chemin, jamais une projection, jamais la liste des lieux. Le
    /// dessin se recalcule, de façon déterministe, depuis la source, les
    /// réglages et l'actif embarqué ([`crate::carte::dessin_d_une_carte`]),
    /// comme celui d'un ornement se relit du pack. La boîte garde le rapport
    /// du dessin, pour la même raison.
    ///
    /// La source est **aplatie** : une carte de voyage s'écrit
    /// `{"type":"carte","debut":0,"fin":3}`, à l'octet comme avant C-s3b, et
    /// une carte des photos `{"type":"carte","source":"photos"}`. Des réglages
    /// par défaut ne s'écrivent pas.
    Carte {
        #[serde(flatten)]
        source: SourceCarte,
        #[serde(
            default,
            skip_serializing_if = "crate::carte::ReglagesCarte::est_defaut"
        )]
        reglages: crate::carte::ReglagesCarte,
    },
}

/// D'où une carte tire ses lieux (C-s3b).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "SourceBrute", into = "SourceBrute")]
pub enum SourceCarte {
    /// Les étapes `debut..fin` du `voyage.json` (P-s5). `fin` est exclue,
    /// comme dans une plage Rust.
    Voyage { debut: usize, fin: usize },
    /// L'itinéraire tiré des photos placées dans l'album, datées et situées
    /// ([`crate::carte::itineraire_des_photos`]).
    Photos,
}

impl SourceCarte {
    /// La plage d'une carte de voyage ; `None` pour une carte des photos.
    pub fn plage(&self) -> Option<(usize, usize)> {
        match *self {
            SourceCarte::Voyage { debut, fin } => Some((debut, fin)),
            SourceCarte::Photos => None,
        }
    }
}

/// La forme écrite d'une [`SourceCarte`] : `source` absente (ou `"voyage"`)
/// avec `debut` et `fin`, ou `source: "photos"`. Une source inconnue est
/// refusée par son nom ; un fichier qui la porterait vient d'un build plus
/// récent, que la version lue d'abord refuse déjà.
#[derive(Serialize, Deserialize)]
struct SourceBrute {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    source: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    debut: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    fin: Option<usize>,
}

impl TryFrom<SourceBrute> for SourceCarte {
    type Error = String;
    fn try_from(b: SourceBrute) -> Result<Self, String> {
        match b.source.as_deref() {
            None | Some("voyage") => match (b.debut, b.fin) {
                (Some(debut), Some(fin)) => Ok(SourceCarte::Voyage { debut, fin }),
                _ => Err("carte de voyage sans `debut` ni `fin`".into()),
            },
            Some("photos") => Ok(SourceCarte::Photos),
            Some(autre) => Err(format!("source de carte inconnue : `{autre}`")),
        }
    }
}

impl From<SourceCarte> for SourceBrute {
    fn from(s: SourceCarte) -> Self {
        match s {
            SourceCarte::Voyage { debut, fin } => SourceBrute {
                source: None,
                debut: Some(debut),
                fin: Some(fin),
            },
            SourceCarte::Photos => SourceBrute {
                source: Some("photos".into()),
                debut: None,
                fin: None,
            },
        }
    }
}

impl Contenu {
    /// La couleur d'un aplat qui n'en porte pas : le gris des maquettes.
    pub const APLAT: [f64; 3] = [0.85, 0.85, 0.85];

    /// Une carte de voyage, sans réglage : la forme d'avant C-s3b.
    pub fn carte_de_voyage(debut: usize, fin: usize) -> Self {
        Contenu::Carte {
            source: SourceCarte::Voyage { debut, fin },
            reglages: Default::default(),
        }
    }

    /// La carte des photos de l'album, sans réglage.
    pub fn carte_des_photos() -> Self {
        Contenu::Carte {
            source: SourceCarte::Photos,
            reglages: Default::default(),
        }
    }

    /// La plage d'une carte de voyage ; `None` pour tout autre contenu.
    pub fn plage_de_carte(&self) -> Option<(usize, usize)> {
        match self {
            Contenu::Carte { source, .. } => source.plage(),
            _ => None,
        }
    }
}

/// Where a wrapped line sits inside the box it was wrapped to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Alignement {
    #[default]
    Gauche,
    Centre,
    Droite,
}

impl Alignement {
    fn est_defaut(&self) -> bool {
        matches!(self, Alignement::Gauche)
    }
}

impl Objet {
    /// La couleur que l'objet demande, si elle se lit. `None` pour un champ
    /// absent comme pour un champ gâté à la main : l'appelant dessine alors
    /// dans l'encre par défaut de l'objet.
    pub fn rgb(&self) -> Option<[f64; 3]> {
        self.couleur.as_deref().and_then(crate::couleur::parse)
    }

    /// La face que le bloc demande. Un ornement rend `None` quoi que dise son
    /// champ : il ne dessine aucun glyphe, une face n'y veut rien dire.
    pub fn police_texte(&self) -> Option<&Police> {
        match self.contenu {
            Contenu::Texte { .. } => self.police.as_ref(),
            Contenu::Ornement { .. }
            | Contenu::Sticker { .. }
            | Contenu::Forme { .. }
            | Contenu::Carte { .. } => None,
        }
    }

    /// The natural leading of a size, in millimetres: what an absent
    /// `interligne_mm` means. One place says it, so the two renderers and the
    /// emitter cannot each pick their own.
    pub fn interligne(&self) -> f64 {
        match &self.contenu {
            Contenu::Texte {
                taille_pt,
                interligne_mm,
                ..
            } => interligne_mm.unwrap_or(taille_pt / (72.0 / 25.4) * 1.35),
            // An ornament sets no line. Zero rather than an `Option`: every
            // caller of this asks "how far down is the next baseline", and an
            // ornament's answer is "there is no next baseline".
            Contenu::Ornement { .. }
            | Contenu::Sticker { .. }
            | Contenu::Forme { .. }
            | Contenu::Carte { .. } => 0.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Slot {
    /// Path relative to the album root (the scanned folder).
    pub src: String,
    /// Focal point in [0,1]x[0,1], (0,0) = top-left. Cover-crop anchors here.
    pub focal: [f64; 2],
    /// Manual zoom past the cover fill, 1.0 = exact fill. Albums from before
    /// the crop editor carry no field and read as 1.0.
    #[serde(default = "default_zoom", skip_serializing_if = "is_default_zoom")]
    pub zoom: f64,
    /// Caption printed under the photo. Absent = none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub caption: Option<String>,
    /// Les mots que la machine écrit sous la photo, sa date ou son lieu, selon
    /// [`Album::legendes`]. Rangés à part de `caption` : « Rien » les retire
    /// sans toucher une lettre tapée, et `reprise` ne les compte pas comme une
    /// main. Jamais saisis, toujours dérivés de la photo ; la scène les imprime
    /// après la légende ([`crate::scene::legende_imprimee`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mention: Option<String>,
    /// La place de la photo sur sa page quand la main l'a déplacée ou
    /// redimensionnée : `[x, y, w, h]` en fractions de sa case, coin haut
    /// gauche, y vers le bas, hors de `0..1` quand elle en sort.
    /// Absent, elle remplit la case. Additive, sans montée de schéma : une
    /// version plus ancienne l'ignore et la photo y reprend sa taille pleine.
    /// Le cadre appartient à la **place** : deux photos échangées ne
    /// l'emportent pas, une autre disposition le retire ([`Slot::pleine`]). Se
    /// lit par [`crate::cadre::fenetre`], jamais autrement.
    #[serde(
        default,
        deserialize_with = "crate::cadre::lire",
        skip_serializing_if = "Option::is_none"
    )]
    pub cadre: Option<[f64; 4]>,
    /// Le bas de la photo s'assombrit sous un texte posé dessus
    /// ([`crate::reglage::voiler`]). Comme le cadre, il appartient à la
    /// **place** : la même photo ailleurs, couverture comprise, reste claire.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub voile: bool,
    /// L'angle, le bord blanc et le contour choisis pour cette place
    /// ([`crate::habit`]). Absent, ceux de la disposition, et le PDF d'avant à
    /// l'octet. Comme le cadre, une disposition nouvelle le retire.
    #[serde(
        default,
        deserialize_with = "crate::habit::lire",
        skip_serializing_if = "Option::is_none"
    )]
    pub habit: Option<crate::habit::Habit>,
}

impl Slot {
    pub fn new(src: String, focal: [f64; 2]) -> Self {
        Self {
            src,
            focal,
            zoom: 1.0,
            caption: None,
            mention: None,
            cadre: None,
            voile: false,
            habit: None,
        }
    }

    /// La même photo, à la taille de sa case, sans voile ni habit.
    pub fn pleine(self) -> Self {
        Self {
            cadre: None,
            voile: false,
            habit: None,
            ..self
        }
    }

    /// Le contour où l'encre de la photo s'arrête ; `None`, elle est entière.
    pub fn contour(&self) -> Option<crate::contour::Contour> {
        self.habit
            .as_ref()
            .and_then(crate::habit::Habit::contour_lu)
    }

    /// La fenêtre de la photo dans la surface droite `case`, qu'elle ne
    /// quitte pas : une couverture, une quatrième.
    pub fn fenetre(&self, case: &crate::pdf::Rect) -> crate::pdf::Rect {
        crate::cadre::fenetre(case, 0.0, self.cadre, case)
    }
}

/// The book's cover. Absent on albums composed before the cover editor;
/// the interface then seeds it from the album title.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Cover {
    #[serde(default)]
    pub title: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub subtitle: String,
    /// Front-cover photo, cropped like any slot.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub photo: Option<Slot>,
    /// Back-cover text (the quatrième de couverture), optional.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub back_text: String,
    /// La couleur du fond de la couverture et du dos, `#rrggbb` ; absente,
    /// le blanc du papier. Additive comme [`Album::police`] et sans montée de
    /// schéma : une version plus ancienne l'ignore et la perd à
    /// l'enregistrement, et la couverture retombe en blanc, perte bénigne et
    /// visible. Elle se lit par [`Cover::fond_rgb`], jamais autrement.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fond: Option<String>,
    /// La photo encadrée de la quatrième (1.2-d). Additive comme `fond`,
    /// sans montée de schéma : une version plus ancienne la perd à
    /// l'enregistrement, et la quatrième retombe sur son seul texte.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub back_photo: Option<PhotoQuatrieme>,
    /// La face du texte de la quatrième, un fichier `objet-*` comme celle
    /// d'un bloc ; absente, la face du livre.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub back_police: Option<Police>,
    /// La taille du texte de la quatrième, en points d'impression ; absente,
    /// celle que le format donne ([`crate::cover::taille_quatrieme`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub back_taille_pt: Option<f64>,
    /// La face du titre de la première et du dos, un fichier `objet-*` ;
    /// absente, celle des titres ([`Album::police_titres`]), puis du livre.
    /// Additive comme `back_police`, et les trois suivantes de même.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title_police: Option<Police>,
    /// La taille du titre de la première, en points d'impression ; absente,
    /// celle que le format donne ([`crate::cover::premiere`]). Le dos garde
    /// la sienne : sa largeur est celle du livre, pas un choix.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title_taille_pt: Option<f64>,
    /// La face du sous-titre, un fichier `objet-*` ; absente, celle du livre.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subtitle_police: Option<Police>,
    /// La taille du sous-titre, en points d'impression ; absente, celle du
    /// format.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subtitle_taille_pt: Option<f64>,
}

/// La photo de la quatrième : un cadre carré, posé dans la page et jamais à
/// fond perdu, recadré comme une case.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PhotoQuatrieme {
    pub photo: Slot,
    #[serde(default)]
    pub position: PositionQuatrieme,
    #[serde(default)]
    pub taille: TailleQuatrieme,
}

/// Où le cadre se tient dans la hauteur de la quatrième.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PositionQuatrieme {
    #[default]
    Haut,
    Centre,
    Bas,
}

/// La part de la boîte intérieure que le côté du cadre prend.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TailleQuatrieme {
    Petite,
    #[default]
    Moyenne,
    Grande,
}

impl TailleQuatrieme {
    pub fn part(self) -> f64 {
        match self {
            TailleQuatrieme::Petite => 1.0 / 3.0,
            TailleQuatrieme::Moyenne => 0.5,
            TailleQuatrieme::Grande => 2.0 / 3.0,
        }
    }
}

impl Cover {
    /// Une couverture qui ne dit rien : celle que [`Cover::default`] rend. Le
    /// thème en crée une pour porter un fond sur un album qui n'en avait pas,
    /// et la retire quand le fond part ; le titre de couverture retombe alors
    /// sur celui de l'album (`cover::cover_title`).
    pub fn est_vide(&self) -> bool {
        self.title.is_empty()
            && self.subtitle.is_empty()
            && self.photo.is_none()
            && self.back_text.is_empty()
            && self.fond.is_none()
            && self.back_photo.is_none()
            && self.back_police.is_none()
            && self.back_taille_pt.is_none()
            && self.title_police.is_none()
            && self.title_taille_pt.is_none()
            && self.subtitle_police.is_none()
            && self.subtitle_taille_pt.is_none()
    }

    /// Les faces que ses textes nomment, chacune un fichier `objet-*`.
    pub fn polices(&self) -> impl Iterator<Item = &Police> {
        [&self.title_police, &self.subtitle_police, &self.back_police]
            .into_iter()
            .flatten()
    }

    /// La face où son titre s'imprime, sur la première et sur le dos : la
    /// sienne, sinon celle des titres du livre. `None` : la face du livre.
    pub fn police_du_titre<'a>(&'a self, album: &'a Album) -> Option<&'a Police> {
        self.title_police.as_ref().or(album.police_titres.as_ref())
    }

    /// Le fond qu'elle demande, s'il se lit. Une valeur hors `#rrggbb` vaut
    /// « pas de fond » : le fichier se répare à la main, et une couleur gâtée
    /// ne doit jamais empêcher un album de s'ouvrir ni de s'exporter. Elle se
    /// signale au journal, une ligne, sans le chemin de personne.
    pub fn fond_rgb(&self) -> Option<[f64; 3]> {
        fond_lu(self.fond.as_deref()?, "couverture")
    }
}

/// La lecture d'un fond, écrite une fois : la couverture et les deux pages
/// d'une planche passent ici. `ou` dit au journal d'où vient la valeur gâtée.
fn fond_lu(f: &str, ou: &str) -> Option<[f64; 3]> {
    let rgb = crate::couleur::parse(f);
    if rgb.is_none() {
        crate::log::line(&format!("{ou} : fond {f:?} ignoré, #rrggbb attendu"));
    }
    rgb
}

pub fn default_zoom() -> f64 {
    1.0
}

/// The `album.json` schema this build writes.
///
/// 1 read `focal` as a fraction of the leftover room inside the cell, which
/// is cell-dependent: the same number showed a different part of the photo
/// as soon as the format changed, and a bascule therefore destroyed manual
/// work in silence. 2 reads it as a point of the image, which is a property
/// of the photograph and survives any ratio.
///
/// 3 means **this file may carry free objects**. Nothing in it is read
/// differently — the additive fields of [`Spread::objets`] and
/// [`Album::police`] need no conversion, and the 2 → 3 step is a stamp and
/// nothing else. The version buys exactly one thing, and it is worth the
/// bump on its own: a build that does not know free objects now **refuses**
/// such a file instead of opening it and dropping them at the next save.
/// That refusal is [`crate::build::SchemaTropRecent`], and it fires on any
/// version above this one, not on 3 in particular.
///
/// 4 means **this file may carry a map** ([`Contenu::Carte`]), and it is the
/// same kind of step as 3: nothing is read differently, the 3 → 4 step is a
/// stamp, and what the bump buys is the refusal by a build that would
/// otherwise drop the map at the next save.
///
/// 5 means **this file may carry a sticker** ([`Contenu::Sticker`]), the same
/// kind of step again, with one catch: a new variant of [`Contenu`] makes an
/// older build fail to *deserialize* the file, and the 1.3.0 reads everything
/// before it reads `version`, so its error is « album.json illisible : unknown
/// variant `sticker` », not a named refusal. Nothing is lost (the file is not
/// rewritten); the message is just bad. From this build on, `version` is read
/// first ([`crate::build::migrate_album_folder`]), so a future schema is
/// refused by name ([`crate::build::SchemaTropRecent`]) even when it carries
/// what this build cannot deserialize.
///
/// 6 means **this file may carry a carnet case** (C-s1): a layout whose name
/// ends in `_k<degrés>w<mm>` (see [`crate::gabarit::Carnet`]). Nothing is
/// stored and nothing is converted — the tilt and the white border are read
/// from the layout name, like every generated layout — so the 5 → 6 step is
/// a stamp. What the bump buys is that a build which does not know the
/// grammar reads that name as an unknown template and falls back to one
/// margined box, a wrong book in silence; from the S-s1 build on, it refuses
/// the file by name instead.
///
/// 7 means **the file names its photos by identity, never by place** (S-s1):
/// `album_id`, the table [`Album::photos`] (`src` → SHA-256), and no `root`.
/// The folder of the photos is local to each machine, in `lieu.json` beside
/// `album.json` ([`crate::portable`]). The 6 → 7 step is the first since 1 → 2
/// that converts something: it copies `root` into `lieu.json` **before** the
/// field leaves the file, fingerprints every cited photo and draws the id. A
/// build that only knows 6 would read the file without `root`, find no photo
/// and save the loss: the bump makes it refuse instead.
///
/// 8 means **a map may carry a source and settings** (C-s3b): `source:
/// "photos"` (the itinerary of the album's own photos) and `reglages`
/// ([`crate::carte::ReglagesCarte`]). A map of a voyage written before reads
/// as it was, byte for byte, so the step is a stamp
/// ([`crate::build::etape_de_la_carte_des_photos`]). What the bump buys is the
/// refusal by name from a build that would otherwise fail on a missing
/// `debut`, or drop the settings at the next save.
///
/// 9 means **a map may carry places of its own** (K1): added, moved, ordered
/// or styled places, notes, a title, a frame, a scale and a drawn route, all
/// additive in [`crate::carte::ReglagesCarte`]. A map without any of them reads
/// and writes as before, so the step is a stamp
/// ([`crate::build::etape_de_la_carte_modifiable`]); the bump buys the refusal
/// by name from a build that would drop them at the next save. The same number
/// covers a chapter title set as a block, a photo's own dress
/// ([`Slot::habit`]) and the flat shape ([`Contenu::Forme`]): all four ship
/// together, in no published build before.
pub const SCHEMA: u32 = 9;

/// One schema-1 `focal`, converted into a schema-2 `focal`.
///
/// A schema-1 focal placed the window at `x0 = (iw - vw) · focal`, so the
/// point of the image that window was centred on is `(x0 + vw/2) / iw`.
/// Written with `r = vw / iw` that is `focal · (1 - r) + r/2`, and `r` needs
/// no pixel count at all — only the two aspect ratios and the zoom:
///
/// ```text
/// rx = min(1, cellule / image) / zoom      ry = min(1, image / cellule) / zoom
/// ```
///
/// A thumbnail therefore answers as well as the original, its aspect ratio
/// being the original's to within one rounded pixel — about 0,03 % on a
/// 1600 px box, which moves a focal by 2·10⁻⁴.
///
/// There is no case to write for a photo with no room: `r` is 1 there, and
/// the formula gives 0,5 — the centre, which is exactly what "the whole axis
/// shows" means. The value stored under schema 1 was dead data; this reads
/// it as what it always meant.
pub fn point_from_room(cell_ratio: f64, image_ratio: f64, focal: [f64; 2], zoom: f64) -> [f64; 2] {
    if !(cell_ratio > 0.0) || !(image_ratio > 0.0) {
        return focal;
    }
    let z = zoom.max(1.0);
    let rx = ((cell_ratio / image_ratio).min(1.0) / z).clamp(0.0, 1.0);
    let ry = ((image_ratio / cell_ratio).min(1.0) / z).clamp(0.0, 1.0);
    [
        focal[0].clamp(0.0, 1.0) * (1.0 - rx) + rx / 2.0,
        focal[1].clamp(0.0, 1.0) * (1.0 - ry) + ry / 2.0,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Absentes, les deux clés des légendes ne s'écrivent pas : un album d'avant
    /// reste le même fichier. Une taille inconnue se lit normale au lieu de
    /// fermer l'album.
    #[test]
    fn les_cles_des_legendes_sont_additives() {
        let mut a = Album::new("t", std::path::Path::new("/p"), Size { w: 210.0, h: 210.0 });
        let v = serde_json::to_value(&a).unwrap();
        assert!(v.get("taille_legendes").is_none() && v.get("police_legendes").is_none());
        a.taille_legendes = TailleLegendes::TresGrande;
        let mut v = serde_json::to_value(&a).unwrap();
        assert_eq!(v["taille_legendes"], "tres_grande");
        let lu: Album = serde_json::from_value(v.clone()).unwrap();
        assert_eq!(lu.taille_legendes, TailleLegendes::TresGrande);
        v["taille_legendes"] = "geante".into();
        let lu: Album = serde_json::from_value(v).unwrap();
        assert!(lu.taille_legendes.est_normale());
        assert_eq!(
            TailleLegendes::Grande
                .corps()
                .paliers()
                .map(CorpsLegendes::plus_pt)
                .collect::<Vec<_>>(),
            [4, 1]
        );
    }

    /// An album.json written before S2 (no zoom, no captions per photo, no
    /// edited/locked flags, no cover) must open unchanged: zoom reads 1.0
    /// and every new field defaults quiet.
    #[test]
    fn pre_s2_album_json_still_opens() {
        let json = r#"{
            "version": 1,
            "title": "corse",
            "root": "/photos/corse",
            "trim_mm": { "w": 210.0, "h": 210.0 },
            "bleed_mm": 3.0,
            "spreads": [{
                "template": "duo",
                "slots": [
                    { "src": "a.jpg", "focal": [0.5, 0.42] },
                    { "src": "b.jpg", "focal": [0.2, 0.5] }
                ],
                "caption": "12 mars 2013"
            }]
        }"#;
        let album: Album = serde_json::from_str(json).expect("ancien album lisible");
        let slot = &album.spreads[0].slots[0];
        assert_eq!(slot.zoom, 1.0);
        assert!(slot.caption.is_none());
        assert!(!album.spreads[0].pinned());
        assert!(album.cover.is_none());

        // And the new fields stay off the file until they carry something:
        // album.json remains diffable across the schema change.
        let out = serde_json::to_string(&album).unwrap();
        assert!(!out.contains("zoom"));
        assert!(!out.contains("edited"));
        assert!(!out.contains("locked"));
        assert!(!out.contains("cover"));
        assert!(!out.contains("reglages"));
        assert!(!out.contains("police"));
    }

    /// The chosen face survives the round trip, an album that chose none
    /// writes no field, and neither of them needs a migration. The precedent
    /// is `reglages`: additive, absent by default, read as « the face of the
    /// project ». A migration here would migrate nothing and age every album
    /// ever composed — which is exactly why the 2 → 3 step of 6.4 converts
    /// nothing either, and only stamps.
    #[test]
    fn la_police_est_additive_et_ne_demande_aucune_migration() {
        let mut album = Album::new("t", std::path::Path::new("/p"), Size { w: 210.0, h: 210.0 });
        assert!(album.police.is_none());

        album.police = Some(Police {
            fichier: crate::font::POLICE_TTF.into(),
            postscript: "HelveticaNeue".into(),
            nom: "Helvetica Neue Regular".into(),
        });
        let back: Album = serde_json::from_str(&serde_json::to_string(&album).unwrap()).unwrap();
        let p = back.police.expect("la police survit");
        assert_eq!(p.fichier, "police.ttf");
        assert_eq!(p.postscript, "HelveticaNeue");
        assert_eq!(back.version, SCHEMA);

        // And an album written before the picker reads as « the project's
        // face », with nothing to repair.
        let ancien: Album = serde_json::from_str(
            r#"{ "version": 2, "title": "t", "root": "/p",
                 "trim_mm": { "w": 210.0, "h": 210.0 }, "bleed_mm": 3.0,
                 "spreads": [] }"#,
        )
        .expect("un album d'avant le sélecteur s'ouvre tel quel");
        assert!(ancien.police.is_none());
    }

    /// Le fond de la couverture est additif : une couverture d'avant se relit
    /// sans lui et n'en écrit pas, une valeur gâtée se lit `None` sans casser
    /// l'ouverture.
    #[test]
    fn le_fond_de_la_couverture_est_additif() {
        let ancien: Cover = serde_json::from_str(r#"{ "title": "Corse" }"#)
            .expect("une couverture d'avant s'ouvre telle quelle");
        assert!(ancien.fond.is_none() && ancien.fond_rgb().is_none());
        assert!(!serde_json::to_string(&ancien).unwrap().contains("fond"));

        let noir = Cover {
            fond: Some("#1a1a1a".into()),
            ..ancien.clone()
        };
        let ecrit = serde_json::to_string(&noir).unwrap();
        assert!(ecrit.contains(r##""fond":"#1a1a1a""##), "{ecrit}");
        let relu: Cover = serde_json::from_str(&ecrit).unwrap();
        assert_eq!(relu.fond.as_deref(), Some("#1a1a1a"));
        assert!(relu.fond_rgb().is_some());

        let gate: Cover = serde_json::from_str(r#"{ "title": "t", "fond": "noir" }"#)
            .expect("une couleur gâtée ne ferme pas l'album");
        assert_eq!(gate.fond_rgb(), None);
        assert_eq!(
            gate.fond.as_deref(),
            Some("noir"),
            "la valeur reste, réparable à la main"
        );
    }

    /// Le fond d'une page (F-s1) est additif comme celui de la couverture et
    /// sans montée de schéma : une planche d'avant se relit sans lui et n'en
    /// écrit pas ; chaque côté se lit et se réécrit seul ; une valeur gâtée se
    /// lit `None` sans casser l'ouverture et reste là, réparable à la main.
    #[test]
    fn le_fond_d_une_page_est_additif() {
        use crate::imposition::Cote::{Droite, Gauche};
        let ancienne: Spread = serde_json::from_str(r#"{ "template": "duo", "slots": [] }"#)
            .expect("une planche d'avant s'ouvre telle quelle");
        assert!(ancienne.fond_gauche.is_none() && ancienne.fond_droite.is_none());
        assert_eq!(ancienne.fond_rgb(Gauche), None);
        assert!(!serde_json::to_string(&ancienne).unwrap().contains("fond"));

        // Gauche seul, droite seul, les deux : chaque champ voyage seul.
        for (g, d) in [
            (Some("#1a1a1a"), None),
            (None, Some("#f3ead8")),
            (Some("#1a1a1a"), Some("#f3ead8")),
        ] {
            let p = Spread {
                fond_gauche: g.map(str::to_string),
                fond_droite: d.map(str::to_string),
                ..ancienne.clone()
            };
            let ecrit = serde_json::to_string(&p).unwrap();
            assert_eq!(ecrit.contains("fond_gauche"), g.is_some(), "{ecrit}");
            assert_eq!(ecrit.contains("fond_droite"), d.is_some(), "{ecrit}");
            let relu: Spread = serde_json::from_str(&ecrit).unwrap();
            assert_eq!(relu.fond_gauche.as_deref(), g);
            assert_eq!(relu.fond_droite.as_deref(), d);
            assert_eq!(relu.fond_rgb(Gauche).is_some(), g.is_some());
            assert_eq!(relu.fond_rgb(Droite).is_some(), d.is_some());
            assert_eq!(
                serde_json::to_string(&relu).unwrap(),
                ecrit,
                "réécrit à l'identique"
            );
        }

        let gatee: Spread = serde_json::from_str(
            r##"{ "template": "duo", "slots": [], "fond_gauche": "noir", "fond_droite": "#abc" }"##,
        )
        .expect("une couleur gâtée ne ferme pas l'album");
        assert_eq!(
            (gatee.fond_rgb(Gauche), gatee.fond_rgb(Droite)),
            (None, None)
        );
        assert_eq!(
            gatee.fond_gauche.as_deref(),
            Some("noir"),
            "la valeur reste"
        );
    }

    /// La couleur et la police d'un objet sont additives comme `album.police` :
    /// absentes, rien ne s'écrit et un objet d'avant se relit tel quel. Une
    /// couleur gâtée à la main se lit `None` sans casser la lecture, et une
    /// police posée sur un ornement se lit mais ne vaut rien.
    #[test]
    fn la_couleur_et_la_police_d_un_objet_sont_additives() {
        let ancien: Objet = serde_json::from_str(
            r#"{ "x": 1.0, "y": 2.0, "w": 30.0, "h": 10.0,
                 "type": "texte", "texte": "Calvi", "taille_pt": 10.0 }"#,
        )
        .expect("un objet d'avant s'ouvre tel quel");
        assert!(ancien.couleur.is_none() && ancien.police.is_none());
        let ecrit = serde_json::to_string(&ancien).unwrap();
        assert!(
            !ecrit.contains("couleur") && !ecrit.contains("police"),
            "{ecrit}"
        );

        let police = Police {
            fichier: "objet-Didot-Bold.ttf".into(),
            postscript: "Didot-Bold".into(),
            nom: "Didot Bold".into(),
        };
        let bloc = Objet {
            couleur: Some("#c0604a".into()),
            police: Some(police.clone()),
            ..ancien.clone()
        };
        let relu: Objet = serde_json::from_str(&serde_json::to_string(&bloc).unwrap()).unwrap();
        assert_eq!(relu, bloc);
        assert_eq!(relu.police_texte(), Some(&police));
        assert!(relu.rgb().is_some());

        let gate = Objet {
            couleur: Some("terracotta".into()),
            ..ancien.clone()
        };
        let relu: Objet = serde_json::from_str(&serde_json::to_string(&gate).unwrap()).unwrap();
        assert_eq!(
            relu.rgb(),
            None,
            "une couleur illisible retombe, elle ne casse rien"
        );

        // Un sticker : l'identité et rien d'autre dans le fichier, le tag est
        // `sticker`, et la couleur de l'objet n'y change rien de ce qu'il lit.
        let sticker = Objet {
            contenu: Contenu::Sticker {
                pack: "test".into(),
                id: "coeur".into(),
            },
            couleur: Some("#00ff00".into()),
            ..ancien.clone()
        };
        let ecrit = serde_json::to_string(&sticker).unwrap();
        assert!(
            ecrit.contains(r#""type":"sticker","pack":"test","id":"coeur""#),
            "{ecrit}"
        );
        let relu: Objet = serde_json::from_str(&ecrit).unwrap();
        assert_eq!(relu, sticker);
        assert_eq!(relu.police_texte(), None);
        assert_eq!(relu.interligne(), 0.0);

        let ornement = Objet {
            contenu: Contenu::Ornement {
                pack: "colophon".into(),
                id: "fleuron-1".into(),
            },
            police: Some(police),
            ..ancien
        };
        let relu: Objet = serde_json::from_str(&serde_json::to_string(&ornement).unwrap()).unwrap();
        assert!(relu.police.is_some(), "le champ se lit");
        assert_eq!(
            relu.police_texte(),
            None,
            "mais un ornement ne dessine aucun glyphe"
        );
    }

    /// The adjustments table survives the round trip, and an album without
    /// one writes no field at all: `reglages` is additive, absence means
    /// « no adjustment », the schema stays at 2.
    /// **Une carte de voyage d'avant C-s3b se relit et se réécrit à l'octet** :
    /// la source est aplatie et des réglages par défaut ne s'écrivent pas.
    #[test]
    fn une_carte_de_voyage_d_avant_se_relit_a_l_identique() {
        let avant = r#"{"x":1.0,"y":2.0,"w":3.0,"h":4.0,"type":"carte","debut":2,"fin":9}"#;
        let o: Objet = serde_json::from_str(avant).unwrap();
        assert_eq!(o.contenu, Contenu::carte_de_voyage(2, 9));
        assert_eq!(serde_json::to_string(&o).unwrap(), avant);
        assert_eq!(o.contenu.plage_de_carte(), Some((2, 9)));
    }

    /// La carte des photos s'écrit `source: "photos"`, ses réglages seulement
    /// quand ils diffèrent du défaut, et se relit telle quelle.
    #[test]
    fn la_carte_des_photos_et_ses_reglages_font_l_aller_retour() {
        let o = Objet {
            x: 1.0,
            y: 2.0,
            w: 3.0,
            h: 4.0,
            angle: 0.0,
            contenu: Contenu::carte_des_photos(),
            couleur: None,
            police: None,
        };
        let ecrit = serde_json::to_string(&o).unwrap();
        assert_eq!(
            ecrit,
            r#"{"x":1.0,"y":2.0,"w":3.0,"h":4.0,"type":"carte","source":"photos"}"#
        );
        assert_eq!(o.contenu.plage_de_carte(), None);

        let mut r = crate::carte::ReglagesCarte {
            palette: crate::carte::Palette::Sepia,
            taille_mm: 9.0,
            relier: Some(true),
            ..Default::default()
        };
        r.lieux.insert(
            "JP:Kyoto@35.02,135.75".into(),
            crate::carte::ReglageLieu {
                masque: true,
                ..Default::default()
            },
        );
        let o = Objet {
            contenu: Contenu::Carte {
                source: SourceCarte::Photos,
                reglages: r.clone(),
            },
            ..o
        };
        let ecrit = serde_json::to_string(&o).unwrap();
        assert!(
            ecrit.contains(r#""reglages":{"palette":"sepia""#),
            "{ecrit}"
        );
        let relu: Objet = serde_json::from_str(&ecrit).unwrap();
        assert_eq!(relu, o);

        // Une carte de voyage garde ses réglages aussi.
        let v: Objet = serde_json::from_str(
            r#"{"x":1,"y":2,"w":3,"h":4,"type":"carte","debut":0,"fin":3,"reglages":{"noms":false}}"#,
        )
        .unwrap();
        let Contenu::Carte { source, reglages } = &v.contenu else {
            panic!("une carte")
        };
        assert_eq!(*source, SourceCarte::Voyage { debut: 0, fin: 3 });
        assert!(!reglages.noms);
    }

    /// Une source inconnue ou une carte de voyage sans plage ne se lit pas :
    /// refus nommés, jamais une carte vide inventée.
    #[test]
    fn une_source_de_carte_inconnue_ou_incomplete_est_refusee() {
        let e = serde_json::from_str::<Objet>(
            r#"{"x":1,"y":2,"w":3,"h":4,"type":"carte","source":"satellite"}"#,
        )
        .unwrap_err();
        assert!(e.to_string().contains("satellite"), "{e}");
        let e =
            serde_json::from_str::<Objet>(r#"{"x":1,"y":2,"w":3,"h":4,"type":"carte","debut":1}"#)
                .unwrap_err();
        assert!(e.to_string().contains("debut"), "{e}");
    }

    #[test]
    fn reglages_round_trip_et_absence_muette() {
        let mut album = Album::new("t", std::path::Path::new("/p"), Size { w: 210.0, h: 210.0 });
        assert!(album.reglages.is_empty());
        album.reglages.insert(
            "a.jpg".into(),
            Reglage {
                expo: 0.5,
                contraste: -0.25,
                nb: true,
            },
        );
        let back: Album = serde_json::from_str(&serde_json::to_string(&album).unwrap()).unwrap();
        let r = back.reglages.get("a.jpg").expect("l'entrée survit");
        assert_eq!(r.expo, 0.5);
        assert_eq!(r.contraste, -0.25);
        assert!(r.nb);
        // A hand-repaired entry may name one field only: the others default.
        let partiel: Reglage = serde_json::from_str(r#"{ "nb": true }"#).unwrap();
        assert_eq!(
            partiel,
            Reglage {
                expo: 0.0,
                contraste: 0.0,
                nb: true
            }
        );
        assert!(Reglage {
            expo: 0.0,
            contraste: 0.0,
            nb: false
        }
        .est_identite());
        assert!(!partiel.est_identite());
    }

    /// La conversion d'un focal de schéma 1 vers le schéma 2 se lit sur la
    /// fenêtre : le point rendu doit être celui sur lequel l'ancienne fenêtre
    /// était centrée. On le vérifie en refaisant les deux arithmétiques à la
    /// main, sans passer par crop_window, pour que les deux se surveillent.
    #[test]
    fn le_focal_migre_tombe_au_centre_de_lancienne_fenetre() {
        let (iw, ih) = (4000.0_f64, 3000.0_f64);
        let (rw, rh) = (300.0_f64, 200.0_f64);
        for zoom in [1.0_f64, 1.6, 3.0] {
            for f in [[0.0, 0.0], [0.42, 0.5], [1.0, 1.0], [0.73, 0.18]] {
                let s = (rw / iw).max(rh / ih) * zoom;
                let (vw, vh) = (rw / s, rh / s);
                // Ce que le schéma 1 montrait.
                let x0 = ((iw - vw) * f[0]).clamp(0.0, (iw - vw).max(0.0));
                let y0 = ((ih - vh) * f[1]).clamp(0.0, (ih - vh).max(0.0));
                let attendu = [(x0 + vw / 2.0) / iw, (y0 + vh / 2.0) / ih];

                let got = point_from_room(rw / rh, iw / ih, f, zoom);
                assert!(
                    (got[0] - attendu[0]).abs() < 1e-9,
                    "zoom {zoom} focal {f:?} : x {} attendu {}",
                    got[0],
                    attendu[0]
                );
                assert!(
                    (got[1] - attendu[1]).abs() < 1e-9,
                    "zoom {zoom} focal {f:?} : y {} attendu {}",
                    got[1],
                    attendu[1]
                );
            }
        }
    }

    /// Sans jeu, la valeur du schéma 1 ne voulait rien dire et n'était lue par
    /// personne. La migration rend le centre, et n'a aucun cas particulier.
    #[test]
    fn sans_jeu_la_migration_rend_le_centre() {
        // Cellule au ratio exact de l'image, zoom 1 : aucun jeu sur aucun axe.
        let got = point_from_room(4.0 / 3.0, 4.0 / 3.0, [0.13, 0.87], 1.0);
        assert!((got[0] - 0.5).abs() < 1e-12, "{got:?}");
        assert!((got[1] - 0.5).abs() < 1e-12, "{got:?}");
    }

    /// Un album neuf porte le schéma courant, jamais un littéral. Sans cette
    /// assertion, `Album::new` peut retomber sur un `1` et une composition
    /// toute neuve se ferait convertir au premier rendu comme si elle portait
    /// l'ancien sens de `focal`.
    #[test]
    fn un_album_neuf_porte_le_schema_courant() {
        let a = Album::new("t", std::path::Path::new("/p"), Size { w: 210.0, h: 210.0 });
        assert_eq!(a.version, SCHEMA);
    }

    /// A manual crop survives the round trip.
    #[test]
    fn zoomed_slot_round_trips() {
        let mut album = Album::new("t", std::path::Path::new("/p"), Size { w: 210.0, h: 210.0 });
        let mut slot = Slot::new("a.jpg".into(), [0.3, 0.6]);
        slot.zoom = 1.8;
        slot.caption = Some("la plage".into());
        album.spreads.push(Spread {
            template: "solo".into(),
            slots: vec![slot],
            caption: None,
            text: None,
            edited: true,
            locked: false,
            fond_gauche: None,
            fond_droite: None,
            objets: Vec::new(),
        });
        let back: Album = serde_json::from_str(&serde_json::to_string(&album).unwrap()).unwrap();
        assert_eq!(back.spreads[0].slots[0].zoom, 1.8);
        assert_eq!(
            back.spreads[0].slots[0].caption.as_deref(),
            Some("la plage")
        );
        assert!(back.spreads[0].edited);
    }
}

fn is_default_zoom(z: &f64) -> bool {
    (*z - 1.0).abs() < 1e-9
}

fn is_false(b: &bool) -> bool {
    !*b
}

fn is_zero(v: &f64) -> bool {
    *v == 0.0
}

/// One photo the curation set aside, and why. `curation.json` holds the
/// full list next to album.json: it is the sorting view's input, everything
/// the album does not show.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Discard {
    /// Path relative to the album root, like `Slot::src`.
    pub src: String,
    /// Machine-readable reason: `rejetee`, `parasite`, `panorama`,
    /// `definition`, `doublon`, `jumeau`, `meme_moment`, `hors_budget`,
    /// `originale_editee`.
    pub reason: String,
    /// The photo that won over this one, when the drop came from a
    /// comparison. Relative to the album root too.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kept: Option<String>,
    /// Focal point, same convention as `Slot::focal`, so a rescued photo is
    /// cropped like any other. Face anchor when one was found.
    #[serde(default = "default_focal")]
    pub focal: [f64; 2],
}

/// Same default as the composer: slightly above centre.
pub fn default_focal() -> [f64; 2] {
    [0.5, 0.42]
}

impl Album {
    pub fn new(title: &str, root: &std::path::Path, trim_mm: Size) -> Self {
        Self {
            // Le schéma courant, jamais un littéral : un album neuf estampillé
            // 1 serait « migré » au premier rendu, donc converti comme s'il
            // portait l'ancien sens de `focal`. Le pire des deux mondes.
            version: SCHEMA,
            // Tirée à la composition, ou à la première écriture
            // ([`crate::portable::preparer_ecriture`]) : un album en mémoire
            // reste une valeur, comparable d'un test à l'autre.
            album_id: String::new(),
            title: title.to_string(),
            root: root.to_string_lossy().to_string(),
            trim_mm,
            bleed_mm: 3.0,
            spreads: Vec::new(),
            cover: None,
            densite: crate::layout::Densite::default(),
            colophon: None,
            reglages: std::collections::BTreeMap::new(),
            police: None,
            legendes: None,
            chiffres: false,
            pays_refuses: Vec::new(),
            apercu: None,
            police_titres: None,
            taille_legendes: TailleLegendes::Normale,
            police_legendes: None,
            theme: None,
            photos: std::collections::BTreeMap::new(),
        }
    }

    /// La face de la légende d'une planche : celle des légendes, sinon celle
    /// des titres, sinon (`None`) celle du livre.
    pub fn police_planche(&self) -> Option<&Police> {
        self.police_legendes
            .as_ref()
            .or(self.police_titres.as_ref())
    }

    /// Portrait, landscape or square page. Drives the template choice.
    pub fn page_aspect(&self) -> f64 {
        self.trim_mm.w / self.trim_mm.h
    }
}
