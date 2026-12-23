//! Printer profiles, as data.
//!
//! Every supplier differs on every field: bleed per edge, colour space, one
//! file or two, who computes the spine, how many pages the binding accepts.
//! None of that is ever hard-coded in the renderer: a profile is a value the
//! export and the preflight both read.
//!
//! Some numbers are confirmed by the supplier, others are our own reading of
//! their specification while the pre-sales answer is pending. That difference
//! is carried in the data ([`Certitude`]) rather than buried in a comment, so
//! the spec sheet handed to a human can say which is which.

use serde::Serialize;

/// How much we trust a field. A provisional value is usable, printable, and
/// flagged everywhere it shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Certitude {
    /// Written down by the supplier, in their specification or in a mail.
    Confirme,
    /// Our reading, pending their answer. Bounded by measurement on the first
    /// printed album if the answer keeps not coming.
    Provisoire,
}

/// The PDF conformance a supplier asks for. X-1a is deliberately absent: it
/// would force our own CMYK conversion, the trap identified early on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum PdfX {
    /// PDF/X-4:2010. Live transparency allowed, RGB allowed with an intent.
    X4,
    /// No conformance asked: a plain PDF is accepted.
    Aucun,
}

/// Working colour space of the delivered file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Espace {
    /// sRGB, converted by the printer's own RIP.
    Rgb,
    /// Coated FOGRA39, the European sheet-fed standard.
    Fogra39,
}

impl Espace {
    /// The OutputIntent identifier that goes in the PDF.
    pub fn output_intent(self) -> &'static str {
        match self {
            Espace::Rgb => "sRGB IEC61966-2.1",
            Espace::Fogra39 => "Coated FOGRA39 (ISO 12647-2:2004)",
        }
    }
}

/// Bleed per edge, in millimetres. There is none on the spine side: a spread
/// has no edge there, and a page cut out of one stops at the fold.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct Bleed {
    pub haut: f64,
    pub bas: f64,
    /// Outer edge, away from the binding.
    pub exterieur: f64,
}

impl Bleed {
    pub const fn uniforme(mm: f64) -> Self {
        Self {
            haut: mm,
            bas: mm,
            exterieur: mm,
        }
    }

    pub const fn aucun() -> Self {
        Self::uniforme(0.0)
    }

    pub fn max(&self) -> f64 {
        self.haut.max(self.bas).max(self.exterieur)
    }
}

/// How the interior and the cover are delivered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Fichiers {
    /// One PDF, cover included as its first and last pages.
    Un,
    /// Interior and cover as two separate PDFs. The cover is one wide page:
    /// back + spine + front.
    Deux,
}

/// Who works out the spine width, and from what.
#[derive(Debug, Clone, Copy, Serialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum Dos {
    /// The supplier builds the cover and needs no spine from us.
    Fourni,
    /// We compute it: `feuilles × mm_par_feuille + constante`, where a sheet
    /// is two pages. The constant covers the boards and the glue.
    Calcule {
        mm_par_feuille: f64,
        constante_mm: f64,
        certitude: Certitude,
    },
}

#[derive(Debug, Clone, Serialize)]
pub struct PrinterProfile {
    pub id: &'static str,
    pub nom: &'static str,
    pub pdf_x: PdfX,
    pub espace: Espace,
    pub bleed_mm: Bleed,
    /// Keep-clear margin inside the trim. Text or a face closer than this to
    /// the cut is at the mercy of the trimming tolerance.
    pub safe_mm: f64,
    pub fichiers: Fichiers,
    /// The supplier reads one page of the PDF as one page of the book.
    ///
    /// False is the ordinary case: the interior travels as spreads and the
    /// press imposes them. True is a supplier who binds the file as it comes,
    /// and the export then cuts each composed spread in two on its way out —
    /// [`crate::imposition`]. The album is composed in spreads either way:
    /// what changes is the frame the emitter writes in, never the book.
    pub pages_simples: bool,
    /// Chaque page du fichier mesure exactement la page finie.
    ///
    /// L'album garde ses trois millimètres de débord ; l'export les laisse
    /// hors de la feuille ([`crate::imposition::feuille`]). Pour qui refuse
    /// tout fond perdu **et** ne rogne rien : une feuille plus grande y
    /// serait réduite, ou coupée d'un côté différent à chaque page.
    pub rogne_exacte: bool,
    pub dos: Dos,
    pub pages_min: usize,
    pub pages_max: usize,
    /// Pages must be a multiple of this: a folded signature has no odd count.
    pub pas_pagination: usize,
    /// Effective resolution the supplier refuses to print below.
    pub min_ppi: f64,
    /// Overall trust in the profile, worst of its fields.
    pub certitude: Certitude,
    /// What still has to be confirmed, in words, for the spec sheet.
    pub reserves: &'static [&'static str],
    /// Les formats que l'app sait commander chez lui, sous leur nom de
    /// [`crate::format::FORMATS`] et dans son ordre. Vide : rien n'est dit, et
    /// le prévol se tait sur le format.
    pub formats: &'static [&'static str],
    /// Les deux coins du bas de la quatrième où l'imprimeur pose ses codes.
    pub codes_quatrieme: Option<CodesQuatrieme>,
    /// Le dos mesuré chez qui le fabrique lui-même, quand on le connaît.
    pub dos_mesure: Option<DosMesure>,
}

/// L'épaisseur du dos que l'imprimeur annonce, relevée à quelques comptes de
/// pages. Entre deux relevés elle s'interpole ; au-delà, on ne sait pas.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct DosMesure {
    /// `(pages du fichier, millimètres)`, par pages croissantes.
    pub points: &'static [(usize, f64)],
    /// L'épaisseur à partir de laquelle le titre s'y imprime, comprise.
    pub titre_min_mm: f64,
}

impl DosMesure {
    pub fn mm(&self, pages: usize) -> Option<f64> {
        self.points.windows(2).find_map(|w| {
            let ((p0, m0), (p1, m1)) = (w[0], w[1]);
            (p0..=p1)
                .contains(&pages)
                .then(|| m0 + (m1 - m0) * (pages - p0) as f64 / (p1 - p0) as f64)
        })
    }

    /// Hors des relevés, le dos sort nu : rien ne dit qu'un titre y tient.
    pub fn porte_titre(&self, pages: usize) -> bool {
        self.mm(pages).is_some_and(|mm| mm >= self.titre_min_mm)
    }
}

/// Les coins du bas de la quatrième que l'imprimeur couvre, `[largeur,
/// hauteur]` en millimètres depuis chaque coin de la page finie.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct CodesQuatrieme {
    pub gauche_mm: [f64; 2],
    pub droite_mm: [f64; 2],
}

impl PrinterProfile {
    /// Spine width in millimetres for a given page count and paper weight.
    /// `None` when the supplier builds the cover themselves.
    pub fn dos_mm(&self, pages: usize, grammage: f64) -> Option<f64> {
        match self.dos {
            Dos::Fourni => None,
            Dos::Calcule {
                mm_par_feuille,
                constante_mm,
                ..
            } => {
                // A sheet is two pages; the reference weight of the coefficient
                // is 150 g/m², so a heavier paper thickens the spine pro rata.
                let feuilles = pages as f64 / 2.0;
                Some(feuilles * mm_par_feuille * (grammage / GRAMMAGE_REFERENCE) + constante_mm)
            }
        }
    }

    /// Les pages du fichier pour un intérieur de `pages` : la couverture en
    /// ajoute deux chez qui relie un seul fichier.
    pub fn pages_fichier(&self, pages: usize) -> usize {
        pages + if self.fichiers == Fichiers::Un { 2 } else { 0 }
    }

    /// Page count accepted by the binding, parity included.
    pub fn pagination_ok(&self, pages: usize) -> bool {
        pages >= self.pages_min && pages <= self.pages_max && pages % self.pas_pagination == 0
    }

    /// Une commande peut partir chez lui depuis un dossier préparé : il relie
    /// deux fichiers, ou on lui connaît des formats ouverts.
    pub fn se_prepare(&self) -> bool {
        self.fichiers == Fichiers::Deux || !self.formats.is_empty()
    }

    pub fn tous() -> &'static [PrinterProfile] {
        PROFILS
    }

    pub fn par_id(id: &str) -> Option<&'static PrinterProfile> {
        PROFILS.iter().find(|p| p.id == id)
    }

    /// Le profil qu'un album neuf vise sans qu'on le lui dise : celui de la
    /// CLI (`--profil`), du serveur MCP et d'Envoi. Le Composer le lit pour
    /// savoir si la première page de gauche s'imprimera (1.1-d).
    pub fn defaut() -> &'static PrinterProfile {
        Self::par_id(PROFIL_DEFAUT).expect("le profil par défaut est dans la liste")
    }
}

/// L'identifiant du profil par défaut, en toutes lettres pour `clap`.
pub const PROFIL_DEFAUT: &str = "peecho";

/// Reference paper weight of the spine coefficients, in g/m².
pub const GRAMMAGE_REFERENCE: f64 = 150.0;

/// Default paper weight until a profile carries its own catalogue.
pub const GRAMMAGE_DEFAUT: f64 = 150.0;

static PROFILS: &[PrinterProfile] = &[
    // Second supplier: a single file, and it builds the spine itself.
    // Bornes et marge relevées sur leur guide « Hardcover photo books, file
    // set up guidelines » (8 pages, éd. 14/08/2026), confirmées par mail.
    PrinterProfile {
        id: "prodigi",
        nom: "Prodigi",
        pdf_x: PdfX::X4,
        espace: Espace::Rgb,
        // Ils fabriquent le fond perdu eux-mêmes et refusent les traits de
        // coupe : « do not add bleed or cut marks ».
        bleed_mm: Bleed::aucun(),
        // 10 mm depuis le bord, pas le quart de pouce supposé jusqu'ici.
        safe_mm: 10.0,
        fichiers: Fichiers::Un,
        pages_simples: true,
        rogne_exacte: false,
        dos: Dos::Fourni,
        // Bornes du SKU carré BOOK-FE-8_3-SQ-HARD-G (210 × 210), comptées sur
        // le PDF entier, couverture comprise.
        pages_min: 24,
        pages_max: 500,
        pas_pagination: 2,
        min_ppi: 250.0,
        certitude: Certitude::Provisoire,
        reserves: &[
            "bornes du SKU carré 210 × 210 : le 294 × 294 s'arrête à 298 pages, un autre produit aura d'autres bornes",
            "profil de repli, jamais commandé : l'intérieur sort désormais page par page, mais aucun album n'est encore passé par leur presse",
            "ils refusent tout fond perdu et l'album en porte trois millimètres sur les bords extérieurs : leur massicot les prendra, la page finie est la même",
            "ils recommandent un contrôle X-4 en FOGRA39 tout en demandant des images RVB : notre intention de sortie reste sRGB",
        ],
        formats: &[],
        codes_quatrieme: None,
        dos_mesure: None,
    },
    // Couverture rigide, un seul fichier, vendu par Peecho sur sa page de
    // paiement. Cotes de sa notice et du bac à sable, le 23/12/2026.
    PrinterProfile {
        id: "peecho",
        nom: "Peecho",
        pdf_x: PdfX::X4,
        espace: Espace::Rgb,
        // Sa notice refuse le fond perdu et les traits de coupe.
        bleed_mm: Bleed::aucun(),
        safe_mm: 10.0,
        fichiers: Fichiers::Un,
        pages_simples: true,
        rogne_exacte: true,
        // Il fabrique le dos et n'attend de nous qu'un titre et ses couleurs
        // ([`crate::cover::dos_fourni`]).
        dos: Dos::Fourni,
        // Comptées sur le PDF entier, couverture comprise. Celles du rigide ;
        // chaque reliure a les siennes ([`crate::livres`]).
        pages_min: 24,
        pages_max: 300,
        pas_pagination: 2,
        // Il demande 300 ppi, la résolution de sortie (`print::PRINT_DPI`). Ce
        // champ-ci est le plancher sous lequel l'auteur tranche, et il reste
        // celui des autres : `build` choisit la couverture d'un album neuf sur
        // le plus exigeant des profils, et 300 changerait la composition.
        min_ppi: 250.0,
        certitude: Certitude::Provisoire,
        reserves: &[
            "aucun livre imprimé encore reçu de cet imprimeur : la rogne et le dos restent à juger sur un exemplaire",
            "il fabrique le dos lui-même : 8 mm à 24 pages, 10 à 48, 13 à 100, 28 à 300, mesurés dans son bac à sable",
        ],
        formats: &["carre-21", "portrait-a4", "paysage-a4"],
        codes_quatrieme: Some(CodesQuatrieme {
            gauche_mm: [20.0, 25.0],
            droite_mm: [50.0, 25.0],
        }),
        // Le titre y tient dès 8 mm, donc dès le plus mince de ses livres.
        dos_mesure: Some(DosMesure {
            points: &[(24, 8.0), (48, 10.0), (100, 13.0), (300, 28.0)],
            titre_min_mm: 8.0,
        }),
    },
    // Kept as a comparison point: symmetric bleed and CMYK, the opposite of
    // Prodigi on every field, which is exactly why the profile is data.
    PrinterProfile {
        id: "lulu",
        nom: "Lulu",
        pdf_x: PdfX::X4,
        espace: Espace::Fogra39,
        bleed_mm: Bleed::uniforme(3.0),
        safe_mm: 12.7,
        fichiers: Fichiers::Deux,
        pages_simples: false,
        rogne_exacte: false,
        dos: Dos::Calcule {
            mm_par_feuille: 0.2,
            constante_mm: 0.0,
            certitude: Certitude::Provisoire,
        },
        pages_min: 32,
        pages_max: 800,
        pas_pagination: 2,
        min_ppi: 250.0,
        certitude: Certitude::Provisoire,
        reserves: &[
            "profil non testé : aucune commande passée chez eux",
            "cotes du cartonné inconnues, faute de gabarit : la feuille sortie ici est une couverture souple à plat et non un boîtier",
        ],
        formats: &[],
        codes_quatrieme: None,
        dos_mesure: None,
    },
    // The one that owes nothing to anybody: the file you hand to the printer
    // down the street. Loosest constraints, no conformance demanded.
    PrinterProfile {
        id: "generique",
        nom: "Imprimeur local (PDF sans contrainte)",
        pdf_x: PdfX::Aucun,
        espace: Espace::Rgb,
        bleed_mm: Bleed::uniforme(3.0),
        safe_mm: 5.0,
        fichiers: Fichiers::Un,
        pages_simples: false,
        rogne_exacte: false,
        dos: Dos::Fourni,
        pages_min: 2,
        pages_max: 1000,
        pas_pagination: 2,
        min_ppi: 250.0,
        certitude: Certitude::Confirme,
        reserves: &[],
        formats: &[],
        codes_quatrieme: None,
        dos_mesure: None,
    },
];

/// Un relieur qui n'existe pas, pour les tests : deux fichiers, et un bloc
/// coupé page par page. Aucun profil réel ne tient les deux à la fois, et le
/// prévol comme l'export les croisent.
#[cfg(test)]
pub(crate) fn relieur() -> &'static PrinterProfile {
    static RELIEUR: std::sync::LazyLock<PrinterProfile> =
        std::sync::LazyLock::new(|| PrinterProfile {
            id: "relieur",
            nom: "Relieur",
            espace: Espace::Rgb,
            safe_mm: 7.0,
            pages_simples: true,
            pages_min: 24,
            dos: Dos::Calcule {
                mm_par_feuille: 0.135,
                constante_mm: 6.0,
                certitude: Certitude::Confirme,
            },
            ..PrinterProfile::par_id("lulu").unwrap().clone()
        });
    &RELIEUR
}

/// Les formats que l'écran de création offre : ceux des livres que l'app
/// commande. Les autres, et la taille libre, restent à la ligne de commande.
pub fn formats_imprimables() -> Vec<&'static str> {
    PrinterProfile::defaut().formats.to_vec()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Le dos relevé s'interpole entre deux points et ne s'extrapole jamais.
    #[test]
    fn le_dos_releve_s_interpole_et_ne_s_extrapole_pas() {
        let d = PrinterProfile::par_id("peecho")
            .unwrap()
            .dos_mesure
            .unwrap();
        for (pages, mm) in [(24, 8.0), (36, 9.0), (48, 10.0), (100, 13.0), (300, 28.0)] {
            assert!((d.mm(pages).unwrap() - mm).abs() < 1e-9, "{pages}");
        }
        assert_eq!((d.mm(22), d.mm(302)), (None, None));
        assert!(d.porte_titre(24) && !d.porte_titre(22));
    }

    /// Nothing about a supplier lives in code: every profile answers the
    /// same questions, and they genuinely disagree.
    #[test]
    fn profiles_disagree_on_every_field() {
        let pe = PrinterProfile::par_id("peecho").unwrap();
        let pr = PrinterProfile::par_id("prodigi").unwrap();
        let lu = PrinterProfile::par_id("lulu").unwrap();

        // Bleed: refused outright, or asked for on every outer edge.
        assert_eq!(pr.bleed_mm.max(), 0.0);
        assert!(lu.bleed_mm.exterieur > 0.0);

        // The sheet: the album's own bleed left on it, or the bare page.
        assert!(pe.rogne_exacte && !pr.rogne_exacte);

        // And how the interior is bound.
        assert!(pr.pages_simples, "Prodigi coupe le bloc page par page");
        assert!(!lu.pages_simples, "Lulu impose nos planches lui-même");

        // Files, colour space, spine: all different.
        assert_eq!(pr.fichiers, Fichiers::Un);
        assert_eq!(lu.fichiers, Fichiers::Deux);
        assert_eq!(lu.espace, Espace::Fogra39);
        assert_eq!(pr.espace, Espace::Rgb);
        assert!(pr.dos_mm(80, GRAMMAGE_DEFAUT).is_none());
        assert!(lu.dos_mm(80, GRAMMAGE_DEFAUT).is_some());
    }

    /// The spine grows with the page count and with the paper.
    #[test]
    fn spine_follows_pages_and_paper() {
        let lu = PrinterProfile::par_id("lulu").unwrap();
        // 80 pages = 40 sheets at 0.2 mm.
        let d = lu.dos_mm(80, 150.0).unwrap();
        assert!((d - 40.0 * 0.2).abs() < 1e-9, "{d}");
        // Twice the pages is thicker, heavier paper is thicker.
        assert!(lu.dos_mm(160, 150.0).unwrap() > d);
        assert!(lu.dos_mm(80, 200.0).unwrap() > d);
    }

    /// Un identifiant que cette version ne connaît pas n'est aucun profil :
    /// à qui l'a lu de retomber sur le défaut, qui est Peecho.
    #[test]
    fn le_profil_par_defaut_est_peecho() {
        assert_eq!(PrinterProfile::defaut().id, "peecho");
        assert!(PrinterProfile::par_id("un-imprimeur-d-avant").is_none());
    }

    /// Prodigi's guide is the authority on its own file: 10 mm of safe area,
    /// 24 to 500 pages on the square SKU, no bleed of ours. A profile that
    /// drifts from the guide passes files their press will refuse.
    #[test]
    fn prodigi_matches_its_published_guide() {
        let pr = PrinterProfile::par_id("prodigi").unwrap();
        assert_eq!(pr.safe_mm, 10.0, "marge de sécurité du guide");
        assert_eq!(pr.bleed_mm.max(), 0.0, "ils refusent notre fond perdu");
        assert!(!pr.pagination_ok(22), "sous les 24 pages du guide");
        assert!(pr.pagination_ok(24));
        assert!(pr.pagination_ok(500));
        assert!(!pr.pagination_ok(502), "au-dessus des 500 pages du guide");
        assert!(!pr.pagination_ok(25), "pagination impaire");
    }

    /// Les zones sûres sont celles des fournisseurs. La règle avertit au lieu
    /// de bloquer, donc le champ porte leur chiffre et jamais un chiffre
    /// choisi pour la faire taire.
    #[test]
    fn les_zones_sures_sont_celles_des_fournisseurs() {
        let z = |id: &str| PrinterProfile::par_id(id).unwrap().safe_mm;
        assert_eq!(z("peecho"), 10.0, "leur notice");
        assert_eq!(z("prodigi"), 10.0, "leur guide");
        assert_eq!(z("lulu"), 12.7, "le demi-pouce");
    }

    /// A binding refuses an odd page count and anything out of its range.
    #[test]
    fn pagination_bounds_are_enforced() {
        let pe = PrinterProfile::par_id("peecho").unwrap();
        assert!(pe.pagination_ok(96));
        assert!(!pe.pagination_ok(97), "pagination impaire");
        assert!(!pe.pagination_ok(22), "sous le minimum");
        assert!(pe.pagination_ok(24));
        assert!(pe.pagination_ok(300));
        assert!(!pe.pagination_ok(302), "au-dessus du plafond");
    }

    /// A provisional profile says what it is waiting for. Silence would let a
    /// guessed spine reach a print run.
    #[test]
    fn provisional_profiles_carry_their_reservations() {
        for p in PrinterProfile::tous() {
            if p.certitude == Certitude::Provisoire {
                assert!(
                    !p.reserves.is_empty(),
                    "{} ne dit pas ce qu'il attend",
                    p.id
                );
            }
        }
    }
}
