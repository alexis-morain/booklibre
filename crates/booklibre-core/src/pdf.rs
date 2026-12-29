//! PDF renderer built directly on lopdf. One spread per PDF page.
//! Images are embedded as JPEG (DCTDecode passthrough), cover-cropped
//! into their slot via a clip rectangle, anchored on the focal point.

use crate::couleur;
use crate::font;
use crate::model::{Album, Alignement, Spread};
use crate::pdfx;
use anyhow::{Context, Result};
use lopdf::{dictionary, Document, Object, Stream};
use std::path::Path;

const MM_TO_PT: f64 = 72.0 / 25.4;

/// Whether the writer's output may call itself PDF/X. Defined once, in
/// [`crate::pdfx`] next to the declaration it describes, and re-exported here
/// because `pdf::EMITS_PDF_X` is what the preflight has always read.
pub use crate::pdfx::EMITS_PDF_X;

/// Geometry of one slot on the spread's media box, in millimetres,
/// origin bottom-left, bleed included.
#[derive(Debug, Clone, Copy, serde::Serialize)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

#[derive(Clone, Copy)]
pub struct SpreadGeometry {
    pub media_w: f64,
    pub media_h: f64,
    /// White margin of margined templates, scaled to the page.
    pub margin: f64,
    /// Gap between two images, including across the fold.
    pub gutter: f64,
    /// Bleed on every side. The trimmed spread is the media inset by this
    /// much: anything that must survive the cut is measured from there,
    /// never from the media edge.
    pub bleed: f64,
    /// Le corps des légendes du livre : la place d'une légende en dépend.
    pub legendes: crate::model::CorpsLegendes,
}

/// The two boxes a page needs: the sheet, and the finished piece inside it.
/// `trim` is `[x0, y0, x1, y1]` in millimetres, and it is asymmetric on a
/// cover, where the bleed differs edge by edge.
pub(crate) struct Boxes {
    pub media: [f64; 2],
    pub trim: [f64; 4],
}

/// Une face où un document pose du texte, et les glyphes qu'il y a dessinés.
///
/// Les deux voyagent ensemble parce qu'ils se répondent : `/W` et
/// `/ToUnicode` décrivent exactement les glyphes dessinés, et seule la face
/// qui les a dessinés sait leur chasse.
pub(crate) struct FaceEcrite {
    /// Ce qui l'a demandée : le nom du fichier à côté d'`album.json` pour la
    /// face d'un bloc, vide pour celle du livre. Le même fichier demandé deux
    /// fois est une seule face.
    cle: String,
    /// Empruntée pour la face du projet, ouverte une fois par processus ;
    /// possédée pour une face lue dans le dossier de l'album. Une copie par
    /// document coûterait 430 ko de memcpy à chaque feuille rendue.
    face: std::borrow::Cow<'static, font::Embarquee>,
    utilises: font::Utilises,
}

/// Les faces où un document pose son texte, dans l'ordre du fichier.
///
/// **La première est la face du livre, sous `/F1`.** Un album dont aucun
/// bloc ne demande sa face n'en a jamais d'autre : son PDF est celui d'avant,
/// à l'octet. Toute autre face s'ajoute la première fois qu'un bloc la
/// demande et devient `/F2`, `/F3`, dans cet ordre. C'est l'album qui décide
/// de l'ordre, donc deux exports restent identiques.
///
/// Passer la table à chaque émetteur est aussi ce qui fait compter la
/// couverture comme le reste : elle écrit son flux hors du writer.
pub(crate) struct Ecrivain {
    faces: Vec<FaceEcrite>,
    /// Le dossier d'`album.json`, où la face d'un bloc a été copiée. `None`
    /// pour un writer sans album : tout bloc sort alors dans la face du livre.
    dir: Option<std::path::PathBuf>,
    /// Les faces de bloc cherchées et introuvables : un bloc de dix lignes ne
    /// relit pas dix fois le disque pour apprendre la même chose.
    manquantes: Vec<String>,
}

impl Ecrivain {
    /// The face this crate ships. Test-only since the album's folder reaches
    /// every writer: in production the face is always resolved from the
    /// album, and « no face chosen » is one of that resolution's answers.
    #[cfg(test)]
    pub(crate) fn incorporee() -> Self {
        Self::depuis(font::face_projet(), None)
    }

    /// Un writer sur la face qu'un album a choisie, et le dossier où sont
    /// les faces de ses blocs. Le `Cow` est tout l'intérêt : la face du projet
    /// s'ouvre une fois par processus et s'emprunte, celle d'un album se lit
    /// une fois par document et se possède.
    pub(crate) fn depuis(
        face: std::borrow::Cow<'static, font::Embarquee>,
        dir: Option<&Path>,
    ) -> Self {
        Self {
            faces: vec![FaceEcrite {
                cle: String::new(),
                face,
                utilises: font::Utilises::default(),
            }],
            dir: dir.map(Path::to_path_buf),
            manquantes: Vec::new(),
        }
    }

    /// Le numéro de ressource d'un texte : `1` pour la face du livre, que
    /// `None` demande, et où retombe un bloc dont la face a quitté le dossier.
    /// Jamais un export qui échoue. Une face demandée pour la première fois
    /// se lit ici et prend le numéro suivant.
    pub(crate) fn ressource(&mut self, police: Option<&crate::model::Police>) -> usize {
        let Some(police) = police else { return 1 };
        if let Some(i) = self
            .faces
            .iter()
            .skip(1)
            .position(|f| f.cle == police.fichier)
        {
            return i + 2;
        }
        if self.manquantes.contains(&police.fichier) {
            return 1;
        }
        let Some(dir) = &self.dir else { return 1 };
        let choix = font::face_objet(dir, police);
        if choix.defaut.is_some() {
            self.manquantes.push(police.fichier.clone());
            return 1;
        }
        self.faces.push(FaceEcrite {
            cle: police.fichier.clone(),
            face: choix.face,
            utilises: font::Utilises::default(),
        });
        self.faces.len()
    }

    /// La face où un bloc sera dessiné, s'il en a une à lui **déjà résolue**
    /// par [`Self::ressource`] ; `None` le renvoie à celle du livre. En
    /// lecture seule, pour mesurer une scène pendant que le writer est
    /// emprunté.
    fn face_propre(&self, police: Option<&crate::model::Police>) -> Option<&font::Embarquee> {
        let police = police?;
        self.faces
            .iter()
            .skip(1)
            .find(|f| f.cle == police.fichier)
            .map(|f| &*f.face)
    }

    /// Le nombre de faces que porte le document jusqu'ici, `/F1` comprise.
    fn nombre(&self) -> usize {
        self.faces.len()
    }

    /// How wide a string sets in **this document's** face.
    ///
    /// Every line break the renderers decide goes through here rather than
    /// through [`font::text_width_mm`], which knows only the face this crate
    /// ships. Measuring in one face and drawing in another is the two-
    /// geometries trap with a font in it, and it shows up as a title running
    /// past the guillotine.
    pub(crate) fn largeur_mm(&self, s: &str, size_pt: f64) -> f64 {
        self.faces[0].face.largeur_mm(s, size_pt)
    }

    /// La même mesure dans la face `k` du document, comptée depuis 1 comme
    /// `/Fk` ; un numéro qu'aucune face ne porte vaut celle du livre, comme
    /// au dessin. La quatrième, qui peut avoir sa face, se coupe ici.
    pub(crate) fn largeur_mm_dans(&self, k: usize, s: &str, size_pt: f64) -> f64 {
        let k = if (1..=self.faces.len()).contains(&k) {
            k
        } else {
            1
        };
        self.faces[k - 1].face.largeur_mm(s, size_pt)
    }

    /// Les glyphes d'un texte dans la face `k` (comptée depuis 1, comme
    /// `/Fk`), notés à mesure qu'ils se dessinent : le fichier décrit ce qu'il
    /// montre et rien d'autre. Un numéro qu'aucune face ne porte vaut celle
    /// du livre : un appelant ne fait pas paniquer le writer en demandant une
    /// face jamais résolue.
    fn poser(&mut self, k: usize, s: &str) -> (usize, String) {
        let k = if (1..=self.faces.len()).contains(&k) {
            k
        } else {
            1
        };
        let f = &mut self.faces[k - 1];
        let glyphes = f.face.glyphes(s);
        let mut hex = String::with_capacity(glyphes.len() * 4);
        for (gid, c) in glyphes {
            f.utilises.noter(gid, c);
            hex.push_str(&format!("{gid:04X}"));
        }
        (k, hex)
    }
}

/// One run of text at a baseline, in millimetres, dans la face `face` du
/// document : `1` pour celle du livre, qui porte tout sauf les blocs.
///
/// The single place a string turns into content operators. Under Identity-H a
/// string is glyph ids, two bytes each, so it is written as a hex string:
/// there is no encoding left between the byte in the stream and the glyph the
/// reader draws, and nothing to escape.
pub(crate) fn text_op(
    content: &mut String,
    ecrivain: &mut Ecrivain,
    face: usize,
    x_mm: f64,
    y_mm: f64,
    size_pt: f64,
    rgb: [f64; 3],
    s: &str,
) {
    if s.is_empty() {
        return;
    }
    let (k, hex) = ecrivain.poser(face, s);
    if hex.is_empty() {
        return;
    }
    let (x, y) = (x_mm * MM_TO_PT, y_mm * MM_TO_PT);
    let (r, g, b) = (rgb[0], rgb[1], rgb[2]);
    content.push_str(&format!(
        "BT /F{k} {size_pt} Tf {r} {g} {b} rg {x:.2} {y:.2} Td <{hex}> Tj ET\n"
    ));
}

/// Set one line whose baseline is turned.
///
/// **`Td` is left alone for upright text.** An album that carries no turned
/// object has to produce the byte-for-byte PDF it produced before free
/// objects existed, and the cheapest way to guarantee that is for the upright
/// path to be the same code it always was. Above zero degrees the placement
/// moves to `Tm`, which is the text matrix rather than the graphics one: no
/// `q`/`Q` to balance, and nothing outside the `BT`/`ET` pair is disturbed.
///
/// `x_mm`/`y_mm` are the baseline's origin **already turned** — the caller
/// owns the centre it turns around, because the centre is a property of the
/// object and not of a line.
pub(crate) fn text_op_tourne(
    content: &mut String,
    ecrivain: &mut Ecrivain,
    face: usize,
    x_mm: f64,
    y_mm: f64,
    angle_deg: f64,
    size_pt: f64,
    rgb: [f64; 3],
    s: &str,
) {
    if angle_deg == 0.0 {
        text_op(content, ecrivain, face, x_mm, y_mm, size_pt, rgb, s);
        return;
    }
    if s.is_empty() {
        return;
    }
    let (k, hex) = ecrivain.poser(face, s);
    if hex.is_empty() {
        return;
    }
    let (x, y) = (x_mm * MM_TO_PT, y_mm * MM_TO_PT);
    let (r, g, b) = (rgb[0], rgb[1], rgb[2]);
    let rot = coefficients_rotation(angle_deg);
    content.push_str(&format!(
        "BT /F{k} {size_pt} Tf {r} {g} {b} rg {rot} {x:.2} {y:.2} Tm <{hex}> Tj ET\n"
    ));
}

/// The four linear coefficients of a rotation, as a content stream writes
/// them: `cos sin -sin cos`.
///
/// **One turn, written once.** A line of text turns through the text matrix
/// and an ornament through the graphics matrix — two operators, one rotation
/// — and the day the two disagree it is because someone duplicated this. The
/// test compares an ornament's `cm` with a block's `Tm` at the same angle, so
/// a second implementation would fail before it shipped.
pub(crate) fn coefficients_rotation(angle_deg: f64) -> String {
    let (sin, cos) = angle_deg.to_radians().sin_cos();
    format!("{cos:.5} {sin:.5} {msin:.5} {cos:.5}", msin = -sin)
}

/// La rotation d'un objet autour du centre de sa boîte, en `cm`, ou rien à
/// l'angle zéro. **Écrite une fois** pour l'ornement, le sticker et la case
/// carnet : une case penchée tourne comme tout ce qui tourne.
fn poser_rotation(content: &mut String, rect: &Rect, angle_deg: f64) {
    if angle_deg == 0.0 {
        return;
    }
    let c = crate::scene::centre(rect);
    let (cx, cy) = (c.x * MM_TO_PT, c.y * MM_TO_PT);
    let (sin, cos) = angle_deg.to_radians().sin_cos();
    let (e, f) = (cx - cos * cx + sin * cy, cy - sin * cx - cos * cy);
    content.push_str(&format!(
        "{} {e:.2} {f:.2} cm\n",
        coefficients_rotation(angle_deg)
    ));
}

/// Le début commun d'un dessin de pack, ornement ou sticker : `q`, la rotation
/// autour du centre de la boîte, puis la matrice qui range le `viewBox` dans
/// la boîte. **Écrit une fois** : une seconde copie serait une seconde façon
/// de poser une boîte, et la parité scène/PDF ne tiendrait plus. Ce que
/// l'appelant écrit ensuite (la couleur, les chemins, `Q`) n'est pas d'ici.
fn poser_dessin(content: &mut String, viewbox: [f64; 4], rect: &Rect, angle_deg: f64) {
    let [minx, miny, vw, vh] = viewbox;
    let (x0, y0) = (rect.x * MM_TO_PT, rect.y * MM_TO_PT);
    let (w, h) = (rect.w * MM_TO_PT, rect.h * MM_TO_PT);
    let (sx, sy) = (w / vw, h / vh);

    content.push_str("q\n");
    // The turn first, the placement second: a content stream premultiplies,
    // so the matrix written last is the one applied first to a point.
    poser_rotation(content, rect, angle_deg);
    // The `viewBox` runs y downward and a page runs it upward, which is the
    // whole of the `-sy`: one flip, in the placement matrix, so that not a
    // single coordinate below has to know about it.
    content.push_str(&format!(
        "{sx:.5} 0 0 {msy:.5} {e:.3} {f:.3} cm\n",
        msy = -sy,
        e = x0 - minx * sx,
        f = y0 + h + miny * sy,
    ));
}

/// Draw one ornament: the pack's own paths, mapped from its `viewBox` into
/// the box the reader drew, turned once around that box's centre.
///
/// **Paths, never an image.** The measured cost of the vector route is 767
/// compressed bytes for a rule; a raster fallback would need a second image
/// path in this file — Flate, an `/SMask`, a colour, and a fresh PDF/A-2b
/// verification — for a need the vector already covers.
///
/// Un seul remplissage, dans la couleur de l'objet, noir par défaut. Le
/// `fill` de l'actif tombe à l'entrée du pack : la couleur est celle de
/// l'objet, jamais celle du dessin. Elle s'écrit `r g b rg`, donc `0 0 0 rg`
/// pour le noir et jamais `0 g`, exprès : ce document déclare un espace de
/// couleur et un OutputIntent, et faire entrer DeviceGray par un fleuron
/// mettrait un second espace devant veraPDF sans rien acheter.
pub(crate) fn ornement_op(
    content: &mut String,
    dessin: &crate::ornement::Dessin,
    rect: &Rect,
    angle_deg: f64,
    rgb: [f64; 3],
) {
    use crate::ornement::Segment;
    poser_dessin(content, dessin.viewbox, rect, angle_deg);
    content.push_str(&format!(
        "{r} {g} {b} rg\n",
        r = rgb[0],
        g = rgb[1],
        b = rgb[2]
    ));
    for chemin in &dessin.chemins {
        for seg in &chemin.segments {
            match seg {
                Segment::Vers { x, y } => content.push_str(&format!("{x:.4} {y:.4} m\n")),
                Segment::Ligne { x, y } => content.push_str(&format!("{x:.4} {y:.4} l\n")),
                Segment::Courbe {
                    x1,
                    y1,
                    x2,
                    y2,
                    x,
                    y,
                } => content.push_str(&format!(
                    "{x1:.4} {y1:.4} {x2:.4} {y2:.4} {x:.4} {y:.4} c\n"
                )),
                Segment::Ferme => content.push_str("h\n"),
            }
        }
        content.push_str(if chemin.evenodd { "f*\n" } else { "f\n" });
    }
    content.push_str("Q\n");
}

/// Le tracé d'un contour sur `rect`, fermé. Ce qu'on en fait (`S`, `f`, `W n`)
/// n'est pas d'ici.
fn contour_op(content: &mut String, contour: crate::contour::Contour, rect: &Rect) {
    use crate::contour::Pas;
    let mut ecrire = |points: &[[f64; 2]], op: &str| {
        for p in points {
            content.push_str(&format!("{:.4} {:.4} ", p[0] * MM_TO_PT, p[1] * MM_TO_PT));
        }
        content.push_str(op);
        content.push('\n');
    };
    for pas in contour.trace(rect) {
        match pas {
            Pas::Aller(p) => ecrire(&[p], "m"),
            Pas::Droite(p) => ecrire(&[p], "l"),
            Pas::Courbe(a, b, p) => ecrire(&[a, b, p], "c"),
        }
    }
    ecrire(&[], "h");
}

/// Un chemin d'ornement ou de carte, en opérateurs de construction : `m`, `l`,
/// `c`, `h`. Le remplissage ou le trait que l'appelant pose ensuite n'est pas
/// d'ici.
fn chemin_op(content: &mut String, chemin: &crate::ornement::Chemin) {
    use crate::ornement::Segment;
    for seg in &chemin.segments {
        match seg {
            Segment::Vers { x, y } => content.push_str(&format!("{x:.4} {y:.4} m\n")),
            Segment::Ligne { x, y } => content.push_str(&format!("{x:.4} {y:.4} l\n")),
            Segment::Courbe {
                x1,
                y1,
                x2,
                y2,
                x,
                y,
            } => content.push_str(&format!(
                "{x1:.4} {y1:.4} {x2:.4} {y2:.4} {x:.4} {y:.4} c\n"
            )),
            Segment::Ferme => content.push_str("h\n"),
        }
    }
}

/// Les chemins d'un sticker, chacun dans sa couleur : `r g b rg` quand la
/// couleur change, les opérateurs de construction, `f` ou `f*`.
///
/// **`rg` et jamais `g`**, comme l'ornement : ce document déclare un espace de
/// couleur et un OutputIntent, et un second espace (DeviceGray) mettrait un
/// second sujet devant veraPDF. La couleur est celle du chemin, **jamais celle
/// de l'objet** (S-s0, décision 5) : un sticker ne se repeint pas.
///
/// Écrit une fois, pour la page **et** pour le plafond d'octets du pack : le
/// poids qu'on mesure est celui qu'on imprime.
pub(crate) fn sticker_chemins(dessin: &crate::sticker::Dessin) -> String {
    let mut content = String::new();
    let mut courante: Option<&str> = None;
    for peint in &dessin.chemins {
        if courante != Some(peint.fill.as_str()) {
            // Un `fill` du pack est `#rrggbb` (le lecteur le refuse sinon).
            let [r, g, b] = crate::couleur::parse(&peint.fill).unwrap_or([0.0; 3]);
            content.push_str(&format!("{r:.4} {g:.4} {b:.4} rg\n"));
            courante = Some(peint.fill.as_str());
        }
        chemin_op(&mut content, &peint.chemin);
        content.push_str(if peint.chemin.evenodd { "f*\n" } else { "f\n" });
    }
    content
}

/// Le poids d'un sticker une fois compressé comme le PDF le compresse : ce que
/// le plafond de 16 Ko du pack mesure.
pub(crate) fn octets_de_sticker(d: &crate::sticker::Dessin) -> usize {
    let mut flux = lopdf::Stream::new(lopdf::Dictionary::new(), sticker_chemins(d).into_bytes());
    // Un flux que la compression n'allège pas reste tel quel, et c'est alors
    // sa taille brute qu'on lit : le plafond ne gagne rien à une illusion.
    let _ = flux.compress();
    flux.content.len()
}

/// Draw one sticker: the pack's coloured paths, mapped from the `viewBox` into
/// the box the reader drew, turned once around its centre. The same placement
/// as an ornament ([`poser_dessin`]), the paint being the only difference.
pub(crate) fn sticker_op(
    content: &mut String,
    dessin: &crate::sticker::Dessin,
    rect: &Rect,
    angle_deg: f64,
) {
    poser_dessin(content, dessin.viewbox, rect, angle_deg);
    content.push_str(&sticker_chemins(dessin));
    content.push_str("Q\n");
}

/// Draw one map: the layers of a [`crate::carte::Dessin`], mapped from its
/// own millimetres into the box the reader drew, turned once around that
/// box's centre and **clipped to it**.
///
/// The ornament's emitter only fills. A map also strokes (coasts, borders,
/// the route), dashes (the flights) and clips, so this is the one place that
/// writes `S`, `d` and `W n`. Stroke widths and dashes are the drawing's
/// millimetres, and the placement matrix scales them with the box: a map
/// drawn at half its size has half-width lines, which is what "the box is the
/// ink" asks for.
///
/// `image` is the page's name for the detailed background (K2), if any: it
/// goes under every layer, stretched to the view.
///
/// Colours are `r g b rg` and `r g b RG`, like an ornament's: this document
/// declares one colour space and an OutputIntent, and DeviceGray would be a
/// second one in front of veraPDF.
pub(crate) fn carte_op(
    content: &mut String,
    dessin: &crate::carte::Dessin,
    rect: &Rect,
    angle_deg: f64,
    image: Option<&str>,
) {
    use crate::carte::Style;
    let [minx, miny, vw, vh] = dessin.viewbox;
    let (x0, y0) = (rect.x * MM_TO_PT, rect.y * MM_TO_PT);
    let (w, h) = (rect.w * MM_TO_PT, rect.h * MM_TO_PT);
    let (sx, sy) = (w / vw, h / vh);

    content.push_str("q\n");
    if angle_deg != 0.0 {
        let c = crate::scene::centre(rect);
        let (cx, cy) = (c.x * MM_TO_PT, c.y * MM_TO_PT);
        let (sin, cos) = angle_deg.to_radians().sin_cos();
        let (e, f) = (cx - cos * cx + sin * cy, cy - sin * cx - cos * cy);
        content.push_str(&format!(
            "{} {e:.2} {f:.2} cm\n",
            coefficients_rotation(angle_deg)
        ));
    }
    content.push_str(&format!(
        "{sx:.5} 0 0 {msy:.5} {e:.3} {f:.3} cm\n",
        msy = -sy,
        e = x0 - minx * sx,
        f = y0 + h + miny * sy,
    ));
    // Everything below is cut at the box: a stroke at the edge of the map
    // must not spill past the ink the box promised.
    content.push_str(&format!(
        "{minx:.3} {miny:.3} {vw:.3} {vh:.3} re W n\n1 J 1 j\n"
    ));
    if let Some(nom) = image {
        content.push_str(&format!(
            "q {vw:.3} 0 0 {:.3} {minx:.3} {:.3} cm /{nom} Do Q\n",
            -vh,
            miny + vh
        ));
    }
    for calque in &dessin.calques {
        let [r, g, b] = crate::couleur::parse(&calque.encre).unwrap_or(ORNEMENT_INK);
        match calque.style {
            Style::Remplir => {
                content.push_str(&format!("{r} {g} {b} rg\n"));
                if let Some(c) = calque.contour_mm {
                    content.push_str(&format!("{r} {g} {b} RG\n{c:.4} w\n"));
                }
                for chemin in &calque.chemins {
                    chemin_op(content, chemin);
                    let op = match (calque.contour_mm.is_some(), chemin.evenodd) {
                        (true, false) => "B",
                        (true, true) => "B*",
                        (false, false) => "f",
                        (false, true) => "f*",
                    };
                    content.push_str(op);
                    content.push('\n');
                }
            }
            Style::Tracer {
                epaisseur_mm,
                pointille,
            } => {
                content.push_str(&format!("{r} {g} {b} RG\n{epaisseur_mm:.4} w\n"));
                match pointille {
                    Some([plein, vide]) => {
                        content.push_str(&format!("[{plein:.4} {vide:.4}] 0 d\n"))
                    }
                    None => content.push_str("[] 0 d\n"),
                }
                for chemin in &calque.chemins {
                    chemin_op(content, chemin);
                    content.push_str("S\n");
                }
            }
        }
    }
    content.push_str("Q\n");
}

/// The numbers and names a map carries (`Dessin::textes`, C-s2), in the
/// album's face, after [`carte_op`] has drawn its layers.
///
/// Each text sits at the box's own scale: a position in the drawing's
/// millimetres goes through the same box-to-page map as a path, the size
/// grows or shrinks with the box, and the box's angle turns the line once
/// around the box's centre, as a free block's lines are. Nothing is decided
/// here: the engine placed every text, and the screen reads the same ones.
pub(crate) fn carte_textes_op(
    content: &mut String,
    ecrivain: &mut Ecrivain,
    dessin: &crate::carte::Dessin,
    rect: &Rect,
    angle_deg: f64,
) {
    let [_, _, vw, vh] = dessin.viewbox;
    let (sx, sy) = (rect.w / vw, rect.h / vh);
    let centre = crate::scene::centre(rect);
    for t in &dessin.textes {
        let [r, g, b] = crate::couleur::parse(&t.encre).unwrap_or(ORNEMENT_INK);
        let p = crate::scene::tourner(
            Point {
                x: rect.x + t.x * sx,
                // Le dessin descend, la page monte : le même retournement que
                // `poser_dessin`.
                y: rect.y + rect.h - t.y * sy,
            },
            centre,
            angle_deg,
        );
        text_op_tourne(
            content,
            ecrivain,
            1,
            p.x,
            p.y,
            angle_deg,
            t.corps_mm * sx * 72.0 / 25.4,
            [r, g, b],
            &t.texte,
        );
    }
}

/// A resolved image ready to embed: raw JPEG bytes plus pixel size.
pub struct JpegAsset {
    pub data: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub focal: [f64; 2],
    /// Manual zoom past the cover fill, 1.0 = exact fill.
    pub zoom: f64,
    /// The source profile, only when it is not sRGB (`icc::a_declarer`):
    /// the pixels are in that space and the PDF says so. `None` is
    /// `DeviceRGB`, read as sRGB by the OutputIntent, as before.
    pub icc: Option<std::sync::Arc<[u8]>>,
}

impl JpegAsset {
    /// La même image, son bas assombri dans la fenêtre `rect` ([`crate::reglage::voiler`]).
    fn voilee(&self, rect: &Rect) -> Result<Self> {
        let img = image::load_from_memory_with_format(&self.data, image::ImageFormat::Jpeg)
            .context("voile d'une photo")?;
        let mut rgb = img.to_rgb8();
        let (_, haut, _, hauteur) = crop_window(
            rect,
            f64::from(self.width),
            f64::from(self.height),
            self.focal,
            self.zoom,
        );
        crate::reglage::voiler(&mut rgb, haut, hauteur);
        let mut data = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut data, 95).encode_image(&rgb)?;
        Ok(Self {
            data,
            width: self.width,
            height: self.height,
            focal: self.focal,
            zoom: self.zoom,
            icc: self.icc.clone(),
        })
    }
}

pub fn geometry(album: &Album) -> SpreadGeometry {
    // 14 mm on a 210 mm page, kept proportional so a 30 × 30 album does not
    // get a hairline margin and an A4 a fat one.
    // The two A5 keep those 14 mm: in proportion they would drop to 9.9, and
    // the caption to 4.9 mm of the cut.
    let margin = if crate::format::nom(album.trim_mm).ends_with("-a5") {
        14.0
    } else {
        album.trim_mm.w.min(album.trim_mm.h) * (14.0 / 210.0)
    };
    SpreadGeometry {
        media_w: album.trim_mm.w * 2.0 + album.bleed_mm * 2.0,
        media_h: album.trim_mm.h + album.bleed_mm * 2.0,
        margin,
        gutter: margin / 2.0,
        bleed: album.bleed_mm,
        legendes: album.taille_legendes.corps(),
    }
}

/// The whole of one page, bleed included. Nothing ever spans both: an image
/// across the fold is swallowed by the binding.
pub(crate) fn full_page(right: bool, g: &SpreadGeometry) -> Rect {
    let half = g.media_w / 2.0;
    Rect {
        x: if right { half } else { 0.0 },
        y: 0.0,
        w: half,
        h: g.media_h,
    }
}

/// Le nom d'une taille de légende, tel que l'album l'écrit.
fn nom_de(t: crate::model::TailleLegendes) -> String {
    serde_json::to_value(t)
        .ok()
        .and_then(|v| v.as_str().map(String::from))
        .unwrap_or_default()
}

/// One content box as the dump carries it: `[x, y, w, h]`, engine frame.
fn let_page(r: Rect) -> serde_json::Value {
    serde_json::json!([r.x, r.y, r.w, r.h])
}

/// The margined content box of one page. Half a gutter is kept on the fold
/// side so two facing images do not kiss across the binding.
pub(crate) fn page_box(right: bool, g: &SpreadGeometry) -> Rect {
    let half = g.media_w / 2.0;
    let w = half - g.margin - g.gutter / 2.0;
    Rect {
        x: if right {
            half + g.gutter / 2.0
        } else {
            g.margin
        },
        y: g.margin,
        w,
        h: g.media_h - 2.0 * g.margin,
    }
}

/// Cells of a grid inside a box, in reading order: top row first, left to right.
pub(crate) fn grid(b: Rect, cols: usize, rows: usize, gap: f64) -> Vec<Rect> {
    let cw = (b.w - (cols - 1) as f64 * gap) / cols as f64;
    let ch = (b.h - (rows - 1) as f64 * gap) / rows as f64;
    let mut out = Vec::with_capacity(cols * rows);
    for r in 0..rows {
        // y grows upward, so the first row sits at the top
        let y = b.y + (rows - 1 - r) as f64 * (ch + gap);
        for c in 0..cols {
            out.push(Rect {
                x: b.x + c as f64 * (cw + gap),
                y,
                w: cw,
                h: ch,
            });
        }
    }
    out
}

/// A cell of the given aspect ratio, centered in a box.
pub(crate) fn fitted(b: Rect, aspect: f64) -> Rect {
    let w = b.w.min(b.h * aspect);
    let h = w / aspect;
    Rect {
        x: b.x + (b.w - w) / 2.0,
        y: b.y + (b.h - h) / 2.0,
        w,
        h,
    }
}

/// Every template the composer can emit, with the number of photos it
/// holds. Derived from the generated catalogue (`gabarit::catalogue`): the
/// list is data, and this is a view of it, kept for every caller that
/// walks names and capacities.
pub static TEMPLATES: std::sync::LazyLock<Vec<(&'static str, usize)>> =
    std::sync::LazyLock::new(|| {
        crate::gabarit::catalogue()
            .iter()
            .map(|s| (s.nom, s.capacite))
            .collect()
    });

pub use crate::gabarit::{CELL_CARRE, CELL_ETROIT, CELL_LANDSCAPE, CELL_PANO, CELL_PORTRAIT};

/// How many photos a template holds. Resolves through `gabarit::spec`, so
/// a generated name outside the offered list still answers exactly.
pub fn template_capacity(name: &str) -> usize {
    crate::gabarit::spec(name).map(|s| s.capacite).unwrap_or(1)
}

/// The template family for a photo count, with its capacity. Counts without
/// an exact template (5, 7) drop to the largest one below: a grid with a hole
/// in it is worse than one photo fewer.
pub fn template_for_count(n: usize) -> Option<(&'static str, usize)> {
    Some(match n {
        0 => return None,
        1 => ("solo", 1),
        2 => ("duo", 2),
        3 => ("trio", 3),
        4 | 5 => ("quad", 4),
        6 | 7 => ("six", 6),
        _ => ("octo", 8),
    })
}

/// Where a spread lands after losing photos: the fallback template for what
/// remains, keeping the `_verso` side when the family has one. This is the
/// single copy of the rule; the front end ports it and `dump_geometry`
/// exposes the table so the parity check catches any drift.
pub fn fallback_template(current: &str, remaining: usize) -> Option<(String, usize)> {
    let (family, capacity) = template_for_count(remaining)?;
    let verso = format!("{family}_verso");
    let keep_verso = current.ends_with("_verso") && TEMPLATES.iter().any(|(t, _)| *t == verso);
    Some((
        if keep_verso {
            verso
        } else {
            family.to_string()
        },
        capacity,
    ))
}

/// Every template's geometry for one page format, as JSON. Feeds the parity
/// check against the TypeScript port: two hand-written copies of the same
/// arithmetic drift silently otherwise.
pub fn dump_geometry(album: &Album) -> serde_json::Value {
    let g = geometry(album);
    // The dump speaks for the offered list, not just the historical
    // catalogue: a retained generated template must reach the editor's
    // picker and previews through the same single source.
    let offerts: Vec<(&'static str, usize)> = crate::gabarit::offerts()
        .iter()
        .map(|s| (s.nom, s.capacite))
        .collect();
    // Les carnets d'essai (C-s1) parlent aussi, hors de `ordre` : ils ne sont
    // dans aucun sélecteur, mais l'éditeur doit savoir les dessiner, et la
    // parité les compare.
    let carnets: Vec<(&'static str, usize)> = crate::gabarit::CARNETS_D_ESSAI
        .iter()
        .filter_map(|nom| crate::gabarit::spec(nom).map(|s| (s.nom, s.capacite)))
        .collect();
    // Tous les paliers de légendes, et une valeur par palier agrandi, sous les
    // points qu'il ajoute.
    let paliers = || crate::model::TailleLegendes::TresGrande.corps().paliers();
    let agrandies = |f: &dyn Fn(&SpreadGeometry) -> serde_json::Value| {
        paliers()
            .map(|legendes| {
                let g = SpreadGeometry { legendes, ..g };
                (legendes.plus_pt().to_string(), f(&g))
            })
            .collect::<serde_json::Map<_, _>>()
    };
    let templates: serde_json::Map<String, serde_json::Value> = offerts
        .iter()
        .chain(carnets.iter())
        .map(|(name, n)| {
            let rects = slots_for(name, *n, &g);
            // Ce que chaque case prend sur la page : la fenêtre pour une case
            // droite, l'enveloppe tournée bord compris pour une case carnet.
            let emprises = |k: usize| -> Vec<Rect> {
                cases_for(name, k, &g)
                    .iter()
                    .map(crate::gabarit::Case::emprise)
                    .collect()
            };
            let at = caption_anchor(name, &emprises(*n), &g);
            let slots: Vec<[f64; 4]> = rects.iter().map(|r| [r.x, r.y, r.w, r.h]).collect();
            // The caption anchor moves with the rectangles, and a spread may
            // hold fewer photos than its template's capacity: one anchor per
            // count, index = photo count (0 falls back like slots_for does).
            let captions: Vec<[f64; 2]> = (0..=*n)
                .map(|k| {
                    let a = caption_anchor(name, &emprises(k), &g);
                    [a.x, a.y]
                })
                .collect();
            // Les mêmes ancres, une légende agrandie : la place libre n'est
            // pas toujours la même.
            let agrandies = agrandies(&|g| {
                serde_json::json!((0..=*n)
                    .map(|k| caption_anchor(name, &emprises(k), g))
                    .map(|a| [a.x, a.y])
                    .collect::<Vec<_>>())
            });
            let mut t = serde_json::json!({
                "slots": slots,
                "caption": [at.x, at.y],
                "captions": captions,
                "captions_agrandies": agrandies,
                "legende": crate::gabarit::spec(name).map_or(0.0, |s| s.legende),
            });
            // Le carnet, et lui seul : les gabarits droits ne gagnent aucun
            // champ, donc le dump d'avant reste celui d'avant.
            if crate::gabarit::spec(name).is_some_and(|s| s.carnet.is_some()) {
                // Par case : un bord trop large pour sa cellule est réduit, et
                // l'éditeur dessine ce que le PDF imprime.
                let cs = cases_for(name, *n, &g);
                let angles: Vec<f64> = cs.iter().map(|c| c.angle).collect();
                let bords: Vec<f64> = cs.iter().map(|c| c.bord_mm).collect();
                t["carnet"] = serde_json::json!({ "angles": angles, "bords": bords });
                // La frise dit quelles cases son pointillé relie.
                if let Some(f) = crate::gabarit::spec(name).and_then(crate::gabarit::frise) {
                    t["carnet"]["fil"] = serde_json::json!([f.start, f.end]);
                }
            }
            (name.to_string(), t)
        })
        .collect();

    // The catalogue's own order: a JSON map sorts its keys, and the picker
    // shows families in catalogue order, so the order travels separately.
    let ordre: Vec<serde_json::Value> = offerts
        .iter()
        .map(|(name, n)| serde_json::json!([name, n]))
        .collect();

    // Fixed anchors and type constants the editor used to redeclare. All in
    // millimetres (or ratios), converted here once.
    const PT_MM: f64 = 0.352778;
    let texte = text_anchor(&g);
    let colophon = colophon_anchor(&g);
    let garde = crate::garde::anchor(&g);
    // La légende d'un gabarit que le catalogue ne connaît pas : sa seule case
    // est celle de `slots_for`, quel que soit le nombre de photos.
    let inconnu = caption_anchor("", &slots_for("", 1, &g), &g);
    let anchors = serde_json::json!({
        "legende_inconnu": [inconnu.x, inconnu.y],
        "legende_inconnu_agrandie": agrandies(&|g| {
            let a = caption_anchor("", &slots_for("", 1, g), g);
            serde_json::json!([a.x, a.y])
        }),
        "texte": [texte.x, texte.y],
        "colophon": [colophon.x, colophon.y],
        "garde": [garde.x, garde.y],
        "garde_place": crate::garde::place(&g),
    });
    let constantes = serde_json::json!({
        "caption_size_mm": CAPTION_SIZE_PT * PT_MM,
        "caption_safe": CAPTION_SAFE,
        "caption_retrait": CAPTION_RETRAIT,
        "caption_marge_mm": CAPTION_MARGE_MM,
        "photo_caption_size_mm": PHOTO_CAPTION_SIZE_PT * PT_MM,
        "photo_caption_drop_mm": PHOTO_CAPTION_DROP_MM,
        // Exacts, pas arrondis : la page monte et rapetisse d'après eux.
        "text_size_mm": TEXT_SIZE_PT * 25.4 / 72.0,
        "text_leading_mm": TEXT_LEADING_MM,
        "colophon_size_mm": crate::colophon::SIZE_PT * 25.4 / 72.0,
        "colophon_leading_mm": crate::colophon::LEADING_MM,
        "marge_pli_mm": MARGE_PLI_MM,
        "texte_marge_mm": crate::colophon::MARGE_COUPE_MM,
        "garde_titre_mm": crate::garde::TITRE_PT * PT_MM,
        "garde_titre_min_mm": crate::garde::TITRE_PT_MIN * PT_MM,
        "garde_ligne_mm": crate::garde::LIGNE_PT * PT_MM,
        "garde_ligne_leading_mm": crate::garde::LIGNE_LEADING_MM,
        "garde_apres_titre_mm": crate::garde::APRES_TITRE_MM,
        "titre_max": crate::garde::TITRE_MAX,
        "spine_text_min_mm": crate::cover::SPINE_TEXT_MIN_MM,
        "title_pt_at_210": crate::cover::TITLE_PT_AT_210,
        "subtitle_pt_at_210": crate::cover::SUBTITLE_PT_AT_210,
        "title_inset": crate::cover::TITLE_INSET,
        "title_taille_min_pt": crate::cover::TITLE_TAILLE_MIN_PT,
        "title_taille_max_pt": crate::cover::TITLE_TAILLE_MAX_PT,
        "subtitle_taille_min_pt": crate::cover::SUBTITLE_TAILLE_MIN_PT,
        "subtitle_taille_max_pt": crate::cover::SUBTITLE_TAILLE_MAX_PT,
        "back_text_pt_at_210": crate::cover::BACK_TEXT_PT_AT_210,
        "grammage_reference": crate::printer::GRAMMAGE_REFERENCE,
        "grammage_defaut": crate::printer::GRAMMAGE_DEFAUT,
        "min_effective_ppi": crate::audit::MIN_EFFECTIVE_PPI,
        "thumb_size": crate::thumb::THUMB_SIZE,
    });

    // The half-title layout under a synthetic measure both sides can run:
    // the shrink formula and the line rhythm are the algorithm under test,
    // the embedded face stays the renderer's business.
    let garde_mesure = |s: &str, pt: f64| s.chars().count() as f64 * pt * 0.2;
    let garde_samples: Vec<serde_json::Value> = [
        "Corse\n\nDu 27 octobre au 3 novembre 2013\nCalvi, Bastia",
        "Un titre bien trop long pour tenir sur la page de garde sans fondre\n\nLigne",
        "Seul",
    ]
    .iter()
    .map(|text| {
        let place = crate::garde::place(&g);
        let lignes: Vec<serde_json::Value> =
            crate::garde::mise_en_page_avec(text, place, garde_mesure)
                .into_iter()
                .map(|l| serde_json::json!([l.texte, l.taille_pt, l.dy_mm]))
                .collect();
        serde_json::json!({ "texte": text, "place": place, "lignes": lignes })
    })
    .collect();

    // Le corps des lignes de la première : une qui tient, deux qui débordent.
    let premiere_samples: Vec<serde_json::Value> = [
        ("Corse", crate::cover::TITLE_PT_AT_210),
        (
            "Un titre de soixante signes qui ne tient pas sur une page",
            crate::cover::TITLE_PT_AT_210,
        ),
        (
            "Un sous-titre bien trop long pour la page, avec les prénoms de toute la bande",
            crate::cover::SUBTITLE_PT_AT_210,
        ),
    ]
    .iter()
    .map(|&(texte, pt)| {
        let corps = crate::cover::corps_premiere(pt, album.trim_mm.w, |t| garde_mesure(texte, t));
        serde_json::json!([texte, pt, corps])
    })
    .collect();

    // La première dont une taille est réglée : plus grande, plus petite, hors
    // bornes, réduite, sans sous-titre.
    let couverture_samples: Vec<serde_json::Value> = [
        ("Corse", "Septembre", None, None),
        ("Corse", "Septembre", Some(72.0), None),
        ("Corse", "Septembre", Some(14.0), Some(40.0)),
        ("Corse", "Septembre", Some(400.0), Some(1.0)),
        (
            "Un titre long, trop large en grand",
            "Été",
            Some(90.0),
            Some(9.0),
        ),
        ("Corse", "", Some(100.0), None),
    ]
    .iter()
    .map(|&(titre, sous_titre, t, s)| {
        let cover = crate::model::Cover {
            title: titre.into(),
            subtitle: sous_titre.into(),
            title_taille_pt: t,
            subtitle_taille_pt: s,
            ..Default::default()
        };
        let panneau = Rect {
            x: 0.0,
            y: 0.0,
            w: album.trim_mm.w,
            h: album.trim_mm.h,
        };
        let p = crate::cover::premiere(
            &panneau,
            &cover,
            |pt| garde_mesure(titre, pt),
            |pt| garde_mesure(sous_titre, pt),
        );
        serde_json::json!({
            "cover": cover,
            "titre": [p.titre_pt, p.titre_y],
            "sous_titre": [p.sous_titre_pt, p.sous_titre_y],
        })
    })
    .collect();

    // La pose d'un bloc, page de texte et colophon : court, long, trop large,
    // trop haut.
    let pose_samples: Vec<serde_json::Value> =
        [(32.2, 90.0), (46.0, 90.0), (32.2, 400.0), (271.4, 20.0)]
            .iter()
            .flat_map(|&(dernier, large)| {
                [false, true].map(|est_colophon| {
                    let (at, echelle) = crate::colophon::pose(&g, est_colophon, dernier, large);
                    serde_json::json!([est_colophon, dernier, large, at.x, at.y, echelle])
                })
            })
            .collect();

    // The wrapping of a free block under the same synthetic measure. It is
    // here for the reason the half-title samples are here: where a line breaks
    // is a function of the face, and the parity run has no face — so the
    // *algorithm* is what travels, replayed on both sides under a measure
    // neither of them owns. The committed scene fixture pins everything about
    // a free object that a measure cannot move (its box, its angle, its
    // alignment, its index); this pins the one thing it can.
    let libre_samples: Vec<serde_json::Value> = [
        // Ordinary wrap; a hard newline that must survive it; a blank
        // paragraph that keeps its turn; a word wider than the box; and each
        // of the three alignments, because the offset a line is set at is
        // computed from the same measure and is just as much the algorithm.
        (
            "un bloc droit qui revient à la ligne tout seul",
            40.0,
            11.0,
            Alignement::Gauche,
        ),
        (
            "deux lignes\ndont la seconde est nettement plus longue",
            40.0,
            11.0,
            Alignement::Centre,
        ),
        ("avant\n\naprès", 40.0, 11.0, Alignement::Droite),
        (
            "court anticonstitutionnellement court",
            25.0,
            9.0,
            Alignement::Centre,
        ),
        ("mot", 100.0, 12.0, Alignement::Droite),
    ]
    .iter()
    .map(|(texte, largeur, taille_pt, alignement)| {
        let (lignes, trop_large) =
            crate::scene::replier(texte, *largeur, *taille_pt, &garde_mesure);
        let dx: Vec<f64> = lignes
            .iter()
            .map(|l| crate::scene::decalage(*alignement, *largeur, garde_mesure(l, *taille_pt)))
            .collect();
        serde_json::json!({
            "texte": texte,
            "largeur": largeur,
            "taille_pt": taille_pt,
            "alignement": alignement,
            "lignes": lignes,
            "dx": dx,
            "trop_large": trop_large,
        })
    })
    .collect();

    // La quatrième (1.2-d) sous la même mesure synthétique : le cadre aux neuf
    // poses, la bande, les lignes, ce qui ne tient pas. L'éditeur la dessine
    // depuis son port, et c'est ici que les deux se comparent.
    let quatrieme_samples: Vec<serde_json::Value> = {
        use crate::model::{PhotoQuatrieme, PositionQuatrieme as P, TailleQuatrieme as T};
        let panneau = Rect {
            x: 0.0,
            y: 0.0,
            w: album.trim_mm.w,
            h: album.trim_mm.h,
        };
        let mut poses: Vec<Option<PhotoQuatrieme>> = vec![None];
        for position in [P::Haut, P::Centre, P::Bas] {
            for taille in [T::Petite, T::Moyenne, T::Grande] {
                poses.push(Some(PhotoQuatrieme {
                    photo: crate::model::Slot::new("x.jpg".into(), [0.5, 0.5]),
                    position,
                    taille,
                }));
            }
        }
        let textes = [
            "Pour Marie.\n\nEt pour la suite.",
            "Trois semaines de septembre sur la côte est, entre les calanques et les villages",
            &"ligne\n".repeat(40),
        ];
        poses
            .iter()
            .flat_map(|pose| textes.iter().map(move |t| (pose.clone(), *t)))
            .map(|(pose, texte)| {
                let c = crate::model::Cover {
                    back_text: texte.to_string(),
                    back_photo: pose.clone(),
                    ..Default::default()
                };
                let taille = crate::cover::taille_quatrieme(&c, album.trim_mm.w);
                let q = crate::cover::quatrieme(&panneau, 7.0, &c, taille, &garde_mesure);
                let r = |r: &Rect| serde_json::json!([r.x, r.y, r.w, r.h]);
                serde_json::json!({
                    "texte": texte,
                    "photo": pose.map(|p| serde_json::json!({"position": p.position, "taille": p.taille})),
                    "taille_pt": taille,
                    "cadre": q.cadre.as_ref().map(r),
                    "bande": r(&q.bande),
                    "lignes": q.lignes.iter().map(|l| serde_json::json!([l.texte, l.x, l.y, l.largeur])).collect::<Vec<_>>(),
                    "coupees": q.coupees,
                    "trop_large": q.trop_large,
                    "ecarts": q.ecarts(&panneau, 7.0),
                })
            })
            .collect()
    };

    // Count -> [template, capacity], for every count a spread can reach.
    let fallbacks: serde_json::Map<String, serde_json::Value> = (1..=9usize)
        .filter_map(|n| {
            template_for_count(n).map(|(t, cap)| (n.to_string(), serde_json::json!([t, cap])))
        })
        .collect();

    // Crop windows over fixed samples: the manual-crop arithmetic (focal +
    // zoom) is written twice too, and a drift here silently shifts every
    // recadrage between the preview and the print.
    let crop_samples: Vec<serde_json::Value> = CROP_SAMPLES
        .iter()
        .map(|(rw, rh, iw, ih, fx, fy, zoom)| {
            let rect = Rect {
                x: 0.0,
                y: 0.0,
                w: *rw,
                h: *rh,
            };
            let (x0, y0, vw, vh) = crop_window(&rect, *iw, *ih, [*fx, *fy], *zoom);
            serde_json::json!({
                "rect": [rw, rh], "image": [iw, ih], "focal": [fx, fy],
                "zoom": zoom, "window": [x0, y0, vw, vh],
            })
        })
        .collect();

    // The cover sheet, per supplier and per book thickness. The editor draws
    // that sheet from the same profile data, so the width of the spine it
    // shows and the width the printer receives are one arithmetic, checked
    // here rather than believed.
    let covers: Vec<serde_json::Value> = crate::printer::PrinterProfile::tous()
        .iter()
        .flat_map(|p| {
            [12usize, 48, 96].into_iter().map(move |spreads| {
                let mut a = album.clone();
                a.spreads = vec![
                    Spread {
                        template: "vide".into(),
                        slots: vec![],
                        caption: None,
                        text: None,
                        edited: false,
                        locked: false,
                        fond_gauche: None,
                        fond_droite: None,
                        objets: Vec::new(),
                    };
                    spreads
                ];
                let c = crate::cover::geometry(&a, p);
                let photo = crate::cover::photo_rect_du_profil(&a, p);
                serde_json::json!({
                    "profil": p.id,
                    "spreads": spreads,
                    // The profile's own numbers travel with the expected
                    // sheet, so the port is fed from the engine instead of
                    // from a table someone keeps in step by hand. That table
                    // existed, and the day the spine coefficient moved it
                    // failed as a parity break — pointing at the port, which
                    // was right, instead of at itself.
                    "profil_cotes": {
                        "dos": p.dos,
                        "ext": p.bleed_mm.exterieur,
                        "haut": p.bleed_mm.haut,
                        "bas": p.bleed_mm.bas,
                        "fichiers": p.fichiers,
                    },
                    "sheet": [c.media_w, c.media_h],
                    // La surface où la photo de première s'imprime chez ce
                    // fournisseur : le choix de la photo y mesure ses ppi.
                    "photo": [photo.w, photo.h],
                    "spine": c.spine_mm(),
                    "panels": [
                        [c.back.x, c.back.w],
                        [c.front.x, c.front.w],
                    ],
                })
            })
        })
        .collect();

    serde_json::json!({
        "trim_mm": { "w": album.trim_mm.w, "h": album.trim_mm.h },
        "bleed_mm": album.bleed_mm,
        "media": { "w": g.media_w, "h": g.media_h, "margin": g.margin, "gutter": g.gutter },
        "ordre": ordre,
        "templates": templates,
        "fallbacks": fallbacks,
        "anchors": anchors,
        "constantes": constantes,
        // Les points que chaque taille ajoute, puis les cotes de chaque palier.
        "tailles_legendes": crate::model::TailleLegendes::TOUTES
            .iter()
            .map(|t| (nom_de(*t), t.corps().plus_pt().into()))
            .collect::<serde_json::Map<_, _>>(),
        "cotes_legendes": paliers()
            .chain([crate::model::CorpsLegendes::NORMAL])
            .map(|t| {
                let cotes = serde_json::json!({
                    "photo_mm": t.photo_pt() * PT_MM,
                    "planche_mm": t.planche_pt() * PT_MM,
                    "descente_mm": t.descente_mm(),
                });
                (t.plus_pt().to_string(), cotes)
            })
            .collect::<serde_json::Map<_, _>>(),
        "garde_samples": garde_samples,
        "pose_samples": pose_samples,
        "premiere_samples": premiere_samples,
        "couverture_samples": couverture_samples,
        "libre_samples": libre_samples,
        "quatrieme_samples": quatrieme_samples,
        // La boîte de contenu de chaque page. L'éditeur y pose un bloc libre
        // neuf, donc il doit la lire là où elle est calculée plutôt que
        // recomposer une marge de son côté.
        "pages": [
            let_page(page_box(false, &g)),
            let_page(page_box(true, &g)),
        ],
        "crop_windows": crop_samples,
        "covers": covers,
    })
}

/// (rect w, rect h, image w, image h, focal x, focal y, zoom): the shapes a
/// real album mixes: portrait in landscape cell, pano, off-center focal,
/// zoomed, and the degenerate zoom below 1 that must clamp to the fill.
const CROP_SAMPLES: &[(f64, f64, f64, f64, f64, f64, f64)] = &[
    (100.0, 100.0, 2000.0, 1000.0, 0.5, 0.5, 1.0),
    (100.0, 100.0, 2000.0, 1000.0, 0.0, 0.42, 1.0),
    (160.0, 90.0, 1000.0, 1500.0, 0.5, 0.2, 1.0),
    (100.0, 100.0, 2000.0, 1000.0, 0.5, 0.5, 1.6),
    (60.0, 120.0, 3000.0, 2000.0, 0.8, 0.3, 2.5),
    (100.0, 50.0, 1200.0, 1200.0, 0.25, 0.9, 0.5),
];

/// A point on the spread's media box, in millimetres, origin bottom-left.
#[derive(Debug, Clone, Copy, serde::Serialize)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

/// Nominal size of the caption box, used to test whether a candidate spot is
/// clear. Generous on purpose: a caption half over a photo is still unreadable.
/// Chapter captions: 9 pt.
pub const CAPTION_SIZE_PT: f64 = 9.0;

/// The ground a caption actually covers. `at` is the baseline: type rises by
/// about the cap height above it and drops by the descender below.
///
/// This used to be a margin-proportional proxy nearly three times the type
/// size. The slack cost nothing while the anchors floated in the bleed; once
/// they moved in to clear the trim, the proxy started reading a caption as
/// covered where the printed line runs clear of every photo.
fn caption_box(at: Point, g: &SpreadGeometry) -> Rect {
    let corps = g.legendes.planche_pt();
    let size = corps / MM_TO_PT;
    Rect {
        x: at.x,
        y: at.y - size * 0.3,
        w: g.margin * 3.5 * (corps / CAPTION_SIZE_PT),
        h: size * 1.35,
    }
}

/// The first caption spot no image covers, tried in reading order, or None
/// when every candidate is covered. The linter counts the None case: it means
/// the caption will print over a photo.
///
/// En bas, une photo peut occuper la hauteur que l'imprimeur demande : la
/// légende reprend alors, sur la même page, la hauteur d'avant
/// ([`CAPTION_SAFE`]), qui passe dessous. De même si la photo est plus loin sur
/// la ligne que la boîte réservée : une longue légende l'atteindrait.
pub fn caption_anchor_free(rects: &[Rect], g: &SpreadGeometry) -> Option<Point> {
    let libre = |at: &Point| {
        let b = caption_box(*at, g);
        rects.iter().all(|r| !overlaps(r, &b))
    };
    let ligne = |at: Point| Rect {
        w: g.media_w / 2.0 - MARGE_PLI_MM - caption_marge(CAPTION_RETRAIT, g),
        ..caption_box(at, g)
    };
    let en_bas = |at: Point| {
        let repli = Point {
            y: g.bleed + g.margin * CAPTION_SAFE,
            ..at
        };
        let atteinte = rects
            .iter()
            .any(|r| overlaps(r, &ligne(at)) && !overlaps(r, &ligne(repli)));
        [at, repli]
            .into_iter()
            .skip(usize::from(atteinte))
            .find(libre)
    };
    let [gauche, droite, hauts @ ..] = caption_candidates(g);
    en_bas(gauche)
        .or_else(|| en_bas(droite))
        .or_else(|| hauts.into_iter().find(libre))
}

fn caption_candidates(g: &SpreadGeometry) -> [Point; 4] {
    let half = g.media_w / 2.0;
    // Measured from the trimmed edge, not from the media: a caption placed
    // 5 mm from the media edge comes back from the press 5 mm minus the bleed
    // from the cut, and every supplier's safe zone rejects it.
    let low = caption_marge(CAPTION_SAFE, g);
    let high = g.media_h - g.bleed - g.margin * 0.75;
    let left = caption_marge(CAPTION_RETRAIT, g);
    let right = half + MARGE_PLI_MM;
    [
        Point { x: left, y: low },
        Point { x: right, y: low },
        Point { x: left, y: high },
        Point { x: right, y: high },
    ]
}

/// Où commence une légende, et l'échelle de son corps, pour qu'aucune encre ne
/// passe à moins de [`MARGE_PLI_MM`] du pli, ni à moins de [`caption_marge`] du
/// bord extérieur : sous une photo à fond perdu, le massicot emporterait son
/// premier mot.
///
/// La légende reste sur la page où elle commence. Son début ne recule que s'il
/// est hors de cette bande ; alors sa fin ne passe ni là où elle finissait ni
/// `limite_mm` (le bord droit de sa photo), selon le plus loin des deux, pour ne
/// pas entrer chez sa voisine. Elle tient sur une ligne : ce qui ne tient pas
/// rapetisse, et le prévol le dit (`legende_reduite`). Une légende déjà dans la
/// bande ne change pas ; celle de planche y est ancrée ([`caption_candidates`]).
pub fn caption_pose(x: f64, large_mm: f64, limite_mm: f64, g: &SpreadGeometry) -> (f64, f64) {
    let pli = g.media_w / 2.0;
    let retrait = caption_marge(CAPTION_RETRAIT, g);
    let (debut, bord) = if x <= pli - MARGE_PLI_MM {
        (x.max(retrait), pli - MARGE_PLI_MM)
    } else {
        (x.max(pli + MARGE_PLI_MM), g.media_w - retrait)
    };
    let fin = if debut > x {
        limite_mm.max(x + large_mm).min(bord)
    } else {
        bord
    };
    if large_mm <= fin - debut {
        return (debut, 1.0);
    }
    (debut, (fin - debut) / large_mm)
}

/// Where the chapter caption goes, driven by the template's signed caption
/// height. A declared band (positive) hangs the baseline under the lifted
/// frame, like a photo caption under its slot; a declared overlay (negative)
/// prints at the reading-order spot without hunting; zero keeps the historic
/// rule: the first spot no image covers, because a caption printed over a
/// full-bleed photo is unreadable and moving it costs nothing next to adding
/// a plaque behind it.
pub fn caption_anchor(template: &str, rects: &[Rect], g: &SpreadGeometry) -> Point {
    caption_anchor_of(crate::gabarit::spec(template), rects, g)
}

/// `caption_anchor` for a spec already in hand (tests build synthetic ones).
pub fn caption_anchor_of(
    spec: Option<&crate::gabarit::Spec>,
    rects: &[Rect],
    g: &SpreadGeometry,
) -> Point {
    let declared = spec.map_or(0.0, |s| s.legende);
    let c = caption_candidates(g);
    // A band at the head of the page holds text, not the caption: the
    // caption hunts a free spot like it does without a band.
    let en_tete = spec.is_some_and(|s| s.en_tete);
    if declared > 0.0 && !en_tete {
        // The band under the frame: the interpreter lifted the slots, the
        // baseline drops under the lowest one like a photo caption does.
        let bas = rects.iter().map(|r| r.y).fold(f64::INFINITY, f64::min);
        if bas.is_finite() {
            // On the page that carries the frame: a spread whose photos are
            // all on the right hangs its band there, not on the empty left
            // page — the one the single-page cut drops on the first spread
            // (1.1-d). Anything with a photo on the left keeps its anchor.
            let a_droite = rects.iter().all(|r| r.x >= g.media_w / 2.0);
            let x = if a_droite { c[1].x } else { c[0].x };
            return Point {
                x,
                y: bas - g.legendes.descente_mm(),
            };
        }
    }
    if declared < 0.0 {
        return c[0];
    }
    caption_anchor_free(rects, g).unwrap_or(c[0])
}

/// The signed caption height of a spread, in millimetres: positive means the
/// caption sits clear of every photo (a declared band, or a free margin spot
/// found), negative means it prints over one (a declared overlay, or every
/// candidate covered). One number instead of two rules: the linter's caption
/// counters read its sign.
pub fn caption_height(template: &str, rects: &[Rect], g: &SpreadGeometry) -> f64 {
    caption_height_of(crate::gabarit::spec(template), rects, g)
}

/// `caption_height` for a spec already in hand (tests build synthetic ones).
pub fn caption_height_of(
    spec: Option<&crate::gabarit::Spec>,
    rects: &[Rect],
    g: &SpreadGeometry,
) -> f64 {
    let declared = spec.map_or(0.0, |s| s.legende);
    if declared != 0.0 {
        return declared;
    }
    // Au corps normal : une légende agrandie qui ne trouve pas sa place y
    // revient (`Scene`), et n'est donc pas pour autant posée sur une photo.
    let g = &SpreadGeometry {
        legendes: crate::model::CorpsLegendes::NORMAL,
        ..*g
    };
    // The hunt's verdict, carried as the ground the caption box covers.
    let h = CAPTION_SIZE_PT / MM_TO_PT * 1.35;
    match caption_anchor_free(rects, g) {
        Some(_) => h,
        None => -h,
    }
}

/// Share of the margin a text keeps, at the very least, from the trimmed edge:
/// 7 mm on a 210 mm page, clear of a trimming tolerance. A chapter caption sits
/// higher, at [`caption_marge`], and comes down to this line only to pass under
/// a photo. Short of the zone the suppliers keep (Peecho and Prodigi 10, Lulu
/// 12.7), so their preflight then warns.
pub const CAPTION_SAFE: f64 = 0.5;

/// Part de la marge gardée entre une légende et le bord extérieur de la page, à
/// gauche comme à droite, sans descendre sous [`CAPTION_MARGE_MM`].
pub const CAPTION_RETRAIT: f64 = 0.57;

/// Ce que Peecho et Prodigi demandent de garder libre au bord de la page.
pub const CAPTION_MARGE_MM: f64 = 10.0;

/// La place d'une légende depuis le bord de la feuille : sa part de la marge du
/// format, jamais moins que [`CAPTION_MARGE_MM`] à l'intérieur de la coupe.
pub fn caption_marge(part: f64, g: &SpreadGeometry) -> f64 {
    g.bleed + (g.margin * part).max(CAPTION_MARGE_MM)
}

/// Photo captions: 7 pt, baseline this far under the slot's bottom edge.
pub const PHOTO_CAPTION_SIZE_PT: f64 = 7.0;
pub const PHOTO_CAPTION_DROP_MM: f64 = 3.4;

/// Free-text pages: 11 pt, fixed leading, lines as typed.
pub const TEXT_SIZE_PT: f64 = 11.0;
pub const TEXT_LEADING_MM: f64 = 6.4;

/// Caption grey, and the slightly warmer, darker ink of a text page. Both
/// were picked against paper, not against a screen.
pub const INK: [f64; 3] = [0.25, 0.25, 0.25];
pub const TEXT_INK: [f64; 3] = [0.2, 0.19, 0.16];

/// L'encre d'un ornement dont l'objet n'en nomme aucune : le noir de tous
/// les ornements imprimés avant que les objets aient une couleur.
pub const ORNEMENT_INK: [f64; 3] = [0.0, 0.0, 0.0];

/// Les fonds de page d'un flux, et l'encre qui s'y pose (F-s1).
///
/// Un flux est une planche (deux pages, le pli à `pli_mm`) ou une page seule
/// (une feuille d'imprimeur qui relie page par page) : dans le second cas le
/// pli est rejeté à un bord, `media_w` pour une page de gauche, 0 pour une page
/// de droite, et l'aplat de la page unique couvre toute la feuille, fond perdu
/// du côté du pli compris quand l'imposition en donne un. Un seul type pour
/// les deux : l'émetteur ne sait pas lequel il écrit.
///
/// **Sans fond, il ne fait rien du tout** : pas un opérateur, et l'encre qu'on
/// lui demande est celle qu'on lui donne. C'est ce qui rend le PDF d'un album
/// sans fond celui d'avant, à l'octet.
pub(crate) struct Fonds {
    gauche: Option<[f64; 3]>,
    droite: Option<[f64; 3]>,
    /// L'abscisse du pli dans le repère du flux, en millimètres.
    pli_mm: f64,
    media_mm: [f64; 2],
    /// Le pointillé d'une frise, dans le repère du flux.
    fil: Vec<Point>,
}

/// Le pointillé d'une frise : des points ronds de ce diamètre, à ce pas, en
/// millimètres. Redits dans `scene.ts`, que `scene.test.ts` compare à ceux-ci.
pub const FIL_MM: f64 = 0.7;
pub const FIL_PAS_MM: f64 = 2.4;

impl Fonds {
    /// Les deux pages d'une planche, le pli au milieu de la feuille.
    pub(crate) fn planche(spread: &Spread, g: &SpreadGeometry) -> Self {
        use crate::imposition::Cote;
        Fonds {
            gauche: spread.fond_rgb(Cote::Gauche),
            droite: spread.fond_rgb(Cote::Droite),
            pli_mm: g.media_w / 2.0,
            media_mm: [g.media_w, g.media_h],
            fil: Vec::new(),
        }
    }

    /// Une page seule, sur sa feuille.
    pub(crate) fn page(spread: &Spread, cote: crate::imposition::Cote, media_mm: [f64; 2]) -> Self {
        use crate::imposition::Cote;
        let fond = spread.fond_rgb(cote);
        match cote {
            Cote::Gauche => Fonds {
                gauche: fond,
                droite: None,
                pli_mm: media_mm[0],
                media_mm,
                fil: Vec::new(),
            },
            Cote::Droite => Fonds {
                gauche: None,
                droite: fond,
                pli_mm: 0.0,
                media_mm,
                fil: Vec::new(),
            },
        }
    }

    /// Les aplats, en tête du flux : un par page qui a un fond, avant tout ce
    /// que produit le gabarit et avant les objets libres.
    ///
    /// Arrondis **par excès** au centième de point sur les bords extérieurs,
    /// comme celui de la couverture : arrondi au plus proche, un aplat pouvait
    /// s'arrêter à quelques millièmes du bord, et un filet de blanc au couteau
    /// est exactement ce que le fond perdu empêche. **Au pli, l'arrondi est
    /// au plus proche et à dix-millième de point, le même nombre des deux
    /// côtés** : ni recouvrement ni fente, et l'aplat s'arrête au pli.
    fn aplats(&self, content: &mut String) {
        let pt = |mm: f64| mm * 72.0 / 25.4;
        let haut = |mm: f64| (pt(mm) * 100.0).ceil() / 100.0;
        let [mw, mh] = self.media_mm;
        let pli = (pt(self.pli_mm.clamp(0.0, mw)) * 10000.0).round() / 10000.0;
        let bord = haut(mw);
        let nombre = |v: f64| {
            if v == 0.0 {
                "0".to_string()
            } else {
                format!("{v:.4}")
            }
        };
        for (fond, x0, x1) in [
            (self.gauche, 0.0, if self.pli_mm >= mw { bord } else { pli }),
            (
                self.droite,
                if self.pli_mm <= 0.0 { 0.0 } else { pli },
                bord,
            ),
        ] {
            let Some([r, v, b]) = fond else { continue };
            content.push_str(&format!(
                "q {r} {v} {b} rg {} 0 {} {:.2} re f Q\n",
                nombre(x0),
                nombre(x1 - x0),
                haut(mh)
            ));
        }
    }

    /// Le pointillé de la scène, glissé de `dx_mm` vers le repère du flux.
    fn avec_fil(mut self, fil: &[Point], dx_mm: f64) -> Self {
        self.fil = fil
            .iter()
            .map(|p| Point {
                x: p.x + dx_mm,
                y: p.y,
            })
            .collect();
        self
    }

    /// Le pointillé, après les aplats et sous tout le reste. Un tiret presque
    /// nul à bouts ronds : un point.
    fn pointille(&self, content: &mut String) {
        let Some(premier) = self.fil.first() else {
            return;
        };
        let [r, v, b] = self.encre(INK, premier.x);
        content.push_str(&format!(
            "q {r:.4} {v:.4} {b:.4} RG {:.4} w 1 J 1 j [0.01 {:.4}] 0 d\n",
            FIL_MM * MM_TO_PT,
            FIL_PAS_MM * MM_TO_PT
        ));
        for (i, p) in self.fil.iter().enumerate() {
            content.push_str(&format!(
                "{:.4} {:.4} {}\n",
                p.x * MM_TO_PT,
                p.y * MM_TO_PT,
                if i == 0 { "m" } else { "l" }
            ));
        }
        content.push_str("S Q\n");
    }

    /// L'encre d'un texte par défaut posé à l'abscisse `x_mm` : celle qu'on
    /// donne tant que la page n'a pas de fond, sinon celle des deux, elle ou
    /// le blanc papier, qui s'y lit ([`couleur::encre_lisible`]). Une encre
    /// que l'utilisateur a choisie ne passe jamais ici.
    pub(crate) fn encre(&self, par_defaut: [f64; 3], x_mm: f64) -> [f64; 3] {
        self.fond_a(x_mm).map_or(par_defaut, |f| {
            couleur::encre_lisible(f, par_defaut, crate::cover::PAPER)
        })
    }

    /// Le fond de la page où tombe l'abscisse `x_mm`, s'il y en a un.
    pub(crate) fn fond_a(&self, x_mm: f64) -> Option<[f64; 3]> {
        if x_mm < self.pli_mm {
            self.gauche
        } else {
            self.droite
        }
    }
}

/// What a page of text keeps clear of the fold, on either page: a softcover is
/// glued along it, and swallows more than the half gutter the photographs
/// keep ([`page_box`], which this does not touch).
pub const MARGE_PLI_MM: f64 = 10.0;

/// Where a `texte` spread's first baseline sits: [`MARGE_PLI_MM`] into the
/// recto page, at 62 % of the height. The editor mirrors this anchor.
pub fn text_anchor(g: &SpreadGeometry) -> Point {
    Point {
        x: g.media_w / 2.0 + MARGE_PLI_MM,
        y: g.media_h * 0.62,
    }
}

/// Where the colophon's first line sits: same left margin as a text page,
/// but low on the recto, under the whole empty page. It is the last thing in
/// the book and it should read like it: quiet, at the foot, not a statement.
pub fn colophon_anchor(g: &SpreadGeometry) -> Point {
    Point {
        x: g.media_w / 2.0 + MARGE_PLI_MM,
        y: g.media_h * 0.30,
    }
}

/// The part of an image a cover-crop into `rect` shows, in image pixels:
/// `(x0, y0, vw, vh)`, top-left origin. Same arithmetic as the renderer;
/// the composer and the linter reason about face cuts with it. `zoom` is
/// the manual magnification past the cover fill (1.0 = exact fill, never
/// below: a gap inside a slot is not a crop, it is a hole).
///
/// `focal` is **a point of the image**, as a fraction of its width and
/// height: the window centres on it, and only the image borders may move it
/// off centre. That is what makes a crop survive a change of ratio — the
/// point is a property of the photograph, not of the cell it landed in.
/// Before schema 2 the same field meant a fraction of the leftover room,
/// which is cell-dependent and therefore destroyed manual work on a format
/// switch; `model::migrate_focal` converts one into the other.
pub fn crop_window(
    rect: &Rect,
    iw: f64,
    ih: f64,
    focal: [f64; 2],
    zoom: f64,
) -> (f64, f64, f64, f64) {
    let s = (rect.w / iw).max(rect.h / ih) * zoom.max(1.0);
    let vw = rect.w / s;
    let vh = rect.h / s;
    let x0 = (focal[0].clamp(0.0, 1.0) * iw - vw / 2.0).clamp(0.0, (iw - vw).max(0.0));
    let y0 = (focal[1].clamp(0.0, 1.0) * ih - vh / 2.0).clamp(0.0, (ih - vh).max(0.0));
    (x0, y0, vw, vh)
}

pub(crate) fn overlaps(a: &Rect, b: &Rect) -> bool {
    a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h
}

/// Slot rectangles for a template, on the given spread geometry.
///
/// This answers a question about a **template** — what would these cells be —
/// which is what the composer asks of a candidate it has not chosen yet, and
/// what the geometry dump asks of a catalogue with no album in hand. For what
/// a **spread** actually holds, ask [`crate::scene::Scene::of`]: it is the one
/// derivation the emitter, the print pass, the linter and the preflight
/// share.
/// The `_verso` variants mirror the layout onto the other page; alternating
/// them is what keeps a long album from reading like a spreadsheet.
pub fn slots_for(template: &str, n: usize, g: &SpreadGeometry) -> Vec<Rect> {
    match crate::gabarit::spec(template) {
        Some(spec) => crate::gabarit::slots(spec, n, g),
        // An album.json repaired by hand may name a template the catalogue
        // does not know: one margined box, the honest fallback of always.
        None => {
            let mut v = vec![page_box(false, g)];
            v.truncate(n.max(1));
            v
        }
    }
}

/// Les cases d'un gabarit, angle et bord compris : `slots_for` pour un carnet.
/// Pour tout autre gabarit, ou un nom que le catalogue ne connaît pas, ce sont
/// les rectangles de `slots_for`, droits et sans bord.
pub fn cases_for(template: &str, n: usize, g: &SpreadGeometry) -> Vec<crate::gabarit::Case> {
    match crate::gabarit::spec(template) {
        Some(spec) => crate::gabarit::cases(spec, n, g),
        None => slots_for(template, n, g)
            .into_iter()
            .map(|rect| crate::gabarit::Case {
                rect,
                angle: 0.0,
                bord_mm: 0.0,
            })
            .collect(),
    }
}

/// Les cases d'une planche telles qu'elles s'impriment : celles de son gabarit
/// ([`cases_for`]), chacune à la fenêtre de sa photo ([`crate::cadre`]) et avec son
/// habit ([`crate::habit`]).
pub fn cases_de(spread: &crate::model::Spread, g: &SpreadGeometry) -> Vec<crate::gabarit::Case> {
    let mut cases = cases_for(&spread.template, spread.slots.len(), g);
    for (case, slot) in cases.iter_mut().zip(&spread.slots) {
        *case = crate::habit::habiller(case, slot.cadre, slot.habit.as_ref(), g);
    }
    cases
}

/// Slot colors of the template sheets, shared with scripts/pdf-png.py:
/// the raster check knows which color belongs in which cell.
pub const SHEET_PALETTE: [[u8; 3]; 8] = [
    [200, 30, 40],
    [30, 120, 200],
    [30, 160, 60],
    [230, 160, 30],
    [130, 60, 180],
    [20, 170, 170],
    [230, 90, 140],
    [90, 90, 30],
];

/// One PDF per template, every slot filled with its palette color. The
/// PDF → PNG non-regression rasterizes these and checks each cell shows
/// its color where the geometry says: it bites on placement and clipping
/// in the real renderer, where the geometry parity only checks arithmetic.
pub fn render_template_sheets(album: &Album, dir: &Path) -> Result<Vec<std::path::PathBuf>> {
    use crate::model::{Slot, Spread};
    std::fs::create_dir_all(dir)?;
    let mut out = Vec::new();
    // The offered list, not just the historical catalogue: a retained
    // generated template is exportable, so its real render is checked too.
    for (name, n) in crate::gabarit::offerts()
        .iter()
        .map(|s| (&s.nom, &s.capacite))
    {
        if *n == 0 {
            continue; // photo-less templates have no cells to check
        }
        let spread = Spread {
            template: (*name).to_string(),
            slots: (0..*n)
                .map(|i| Slot::new(format!("{i}"), [0.5, 0.5]))
                .collect(),
            caption: None,
            text: None,
            edited: false,
            locked: false,
            fond_gauche: None,
            fond_droite: None,
            objets: Vec::new(),
        };
        let assets: Vec<JpegAsset> = (0..*n)
            .map(|i| solid_jpeg(SHEET_PALETTE[i], 160, 120))
            .collect::<Result<_>>()?;
        let mut writer = PdfWriter::new(album, dir);
        writer.add_spread(&spread, &assets)?;

        let path = dir.join(format!("{name}.pdf"));
        writer.save(&path)?;
        out.push(path);
    }
    Ok(out)
}

/// Ce qui identifie le dessin d'une carte : sa source, ses réglages, la
/// largeur de sa boîte.
type CleCarte = (crate::model::SourceCarte, crate::carte::ReglagesCarte, f64);

fn solid_jpeg(rgb: [u8; 3], w: u32, h: u32) -> Result<JpegAsset> {
    let img = image::RgbImage::from_pixel(w, h, image::Rgb(rgb));
    let mut data = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut data, 95)
        .encode_image(&img)
        .context("encodage de l'aplat")?;
    Ok(JpegAsset {
        data,
        width: w,
        height: h,
        focal: [0.5, 0.5],
        zoom: 1.0,
        icc: None,
    })
}

pub struct PdfWriter {
    doc: Document,
    page_ids: Vec<Object>,
    pages_id: lopdf::ObjectId,
    /// Un par face d'[`Ecrivain`], dans son ordre. Le premier se réserve à la
    /// construction, les autres à la première page qui utilise leur face. Tous
    /// s'écrivent à `save` : une police composite ne se décrit qu'une fois la
    /// dernière planche dessinée et son jeu de glyphes fermé.
    font_ids: Vec<lopdf::ObjectId>,
    pub(crate) ecrivain: Ecrivain,
    /// The refusal code of a face named by the album and not found, or
    /// `None`. Carried rather than logged: the screen has to say it.
    police_defaut: Option<&'static str>,
    /// La face des légendes de planche, copie de [`Album::police_planche`] :
    /// `dessiner` n'a pas l'album sous la main.
    police_planche: Option<crate::model::Police>,
    /// La face des légendes de photo, copie de [`Album::police_legendes`].
    police_legendes: Option<crate::model::Police>,
    geom: SpreadGeometry,
    /// Les sources des cartes de l'album (le voyage, l'itinéraire des photos,
    /// l'accent), lues une fois et seulement pour ce qu'une carte demande : un
    /// album sans carte ne touche pas le disque ici.
    sources_cartes: crate::carte::Sources,
    /// Les dessins déjà calculés, par source, réglages et largeur : une carte
    /// posée sur deux planches ne se dessine qu'une fois.
    cartes: Vec<(CleCarte, Option<std::sync::Arc<crate::carte::Dessin>>)>,
    /// Les fonds détaillés déjà dans le fichier (K2) : une carte coupée en deux
    /// pages, ou posée deux fois, n'y met son image qu'une fois.
    fonds_de_carte: Vec<(
        std::sync::Arc<crate::carte::detail::Raster>,
        lopdf::ObjectId,
    )>,
    /// One `ICCBased` stream per distinct source profile, keyed by its bytes:
    /// 188 photos from one phone share one profile object.
    profils: std::collections::BTreeMap<std::sync::Arc<[u8]>, lopdf::ObjectId>,

    bleed_mm: f64,
    /// Goes into `/Info`, into `dc:title`, and nowhere else.
    title: String,
    /// Read once at the top of the render so every date in the file names the
    /// same instant, however long the render takes.
    stamp: chrono::DateTime<chrono::Local>,
}

/// Fill in the text face, once the document knows every glyph it drew.
///
/// A composite font: `/Type0` under Identity-H, whose descendant is a
/// `/CIDFontType2`. The code in the content stream **is** the glyph id, so
/// nothing on the way to the reader depends on an encoding table, and a
/// caption can carry any character the face can draw rather than the 224 a
/// single-byte encoding allowed.
///
/// The face goes in whole, so its name takes no subset prefix and the
/// descriptor carries no `/CIDSet`: both would announce a subset that does
/// not exist. Only `/W` and `/ToUnicode` are restricted to the glyphs drawn —
/// they describe the document, not the face.
fn embed_font(doc: &mut Document, font_id: lopdf::ObjectId, ecrite: &FaceEcrite) {
    let face = &ecrite.face;
    let m = face.metrics();
    let nom = face.postscript().to_string();

    // Length1 is the size of the face before compression; a reader needs it to
    // unpack the stream back into a font file.
    let file_id = doc.add_object(Stream::new(
        dictionary! { "Length1" => face.octets().len() as i64 },
        face.octets().to_vec(),
    ));

    let descriptor_id = doc.add_object(dictionary! {
        "Type" => "FontDescriptor",
        "FontName" => nom.as_str(),
        // Nonsymbolic: the face draws the standard Latin set. Under
        // Identity-H the flag steers no glyph lookup — the code is the glyph
        // — but a descriptor still has to declare one.
        "Flags" => 32,
        "FontBBox" => m.bbox.iter().map(|v| Object::Integer(i64::from(*v))).collect::<Vec<_>>(),
        "ItalicAngle" => m.italic_angle,
        "Ascent" => i64::from(m.ascent),
        "Descent" => i64::from(m.descent),
        "CapHeight" => i64::from(m.cap_height),
        // Nominal stem width for a regular weight. Required by the spec,
        // consulted by no renderer that has the glyphs themselves.
        "StemV" => 80,
        "FontFile2" => Object::Reference(file_id),
    });

    let descendant_id = doc.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "CIDFontType2",
        "BaseFont" => nom.as_str(),
        // Identity ordering: the CID is the glyph id, which is the whole
        // point of Identity-H and what makes `/CIDToGIDMap /Identity` true.
        "CIDSystemInfo" => dictionary! {
            "Registry" => Object::string_literal("Adobe"),
            "Ordering" => Object::string_literal("Identity"),
            "Supplement" => 0,
        },
        "FontDescriptor" => Object::Reference(descriptor_id),
        "DW" => 1000,
        "W" => largeurs(ecrite),
        "CIDToGIDMap" => "Identity",
    });

    let tounicode_id = doc.add_object(Stream::new(
        dictionary! {},
        tounicode(&ecrite.utilises).into_bytes(),
    ));

    doc.objects.insert(
        font_id,
        Object::Dictionary(dictionary! {
            "Type" => "Font",
            "Subtype" => "Type0",
            "BaseFont" => nom.as_str(),
            "Encoding" => "Identity-H",
            "DescendantFonts" => vec![Object::Reference(descendant_id)],
            "ToUnicode" => Object::Reference(tounicode_id),
        }),
    );
}

/// `/W`, the advance of every glyph the document drew, in the 1000-unit em.
///
/// Consecutive glyphs share one run — `first [w w w]` — which is the compact
/// form and, more usefully, the stable one: the same album always yields the
/// same array, because the glyphs come out of an ordered set.
fn largeurs(ecrite: &FaceEcrite) -> Vec<Object> {
    let mut out: Vec<Object> = Vec::new();
    let mut run: Vec<Object> = Vec::new();
    let mut debut = 0u16;
    let mut precedent: Option<u16> = None;
    for (gid, _) in ecrite.utilises.iter() {
        if precedent.is_some_and(|p| gid == p + 1) {
            run.push(Object::Integer(i64::from(ecrite.face.avance(gid))));
        } else {
            if !run.is_empty() {
                out.push(Object::Integer(i64::from(debut)));
                out.push(Object::Array(std::mem::take(&mut run)));
            }
            debut = gid;
            run.push(Object::Integer(i64::from(ecrite.face.avance(gid))));
        }
        precedent = Some(gid);
    }
    if !run.is_empty() {
        out.push(Object::Integer(i64::from(debut)));
        out.push(Object::Array(run));
    }
    out
}

/// The `ToUnicode` CMap: what each glyph the document drew means.
///
/// Without it a reader can show the page and copy nothing out of it, and
/// PDF/A would be a claim rather than a fact. The mapping is exact because it
/// was recorded as the text was drawn, never guessed by walking the face's
/// character map backwards.
fn tounicode(utilises: &font::Utilises) -> String {
    let mut out = String::from(
        "/CIDInit /ProcSet findresource begin\n\
         12 dict begin\n\
         begincmap\n\
         /CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n\
         /CMapName /Adobe-Identity-UCS def\n\
         /CMapType 2 def\n\
         1 begincodespacerange\n\
         <0000> <FFFF>\n\
         endcodespacerange\n",
    );
    // A bfchar block holds at most 100 entries; past that the file is not a
    // CMap any more, whatever it looks like.
    let entrees: Vec<(u16, char)> = utilises.iter().collect();
    for bloc in entrees.chunks(100) {
        out.push_str(&format!("{} beginbfchar\n", bloc.len()));
        for (gid, c) in bloc {
            let mut cible = String::new();
            // UTF-16BE, so a character outside the basic plane comes out as
            // its surrogate pair rather than as a truncated code point.
            for unite in c.encode_utf16(&mut [0u16; 2]) {
                cible.push_str(&format!("{unite:04X}"));
            }
            out.push_str(&format!("<{gid:04X}> <{cible}>\n"));
        }
        out.push_str("endbfchar\n");
    }
    out.push_str(
        "endcmap\n\
         CMapName currentdict /CMap defineresource pop\n\
         end\n\
         end\n",
    );
    out
}

impl PdfWriter {
    /// `dir` is the album's own folder — the one holding `album.json`, never
    /// the folder of photographs. That is where a chosen face was copied,
    /// and an album whose two folders happen to coincide is the only place
    /// the confusion would not show.
    pub fn new(album: &Album, dir: &Path) -> Self {
        Self::with_stamp(album, dir, pdfx::stamp())
    }

    /// The writer with its declared instant pinned. Everything else in a PDF
    /// this crate emits is a pure function of the album and its assets, so
    /// two writers given the same stamp produce the same bytes — which is how
    /// a change to the emitter proves it changed nothing.
    pub fn with_stamp(album: &Album, dir: &Path, stamp: chrono::DateTime<chrono::Local>) -> Self {
        let mut doc = Document::with_version(pdfx::PDF_VERSION);
        let pages_id = doc.new_object_id();
        let font_id = doc.new_object_id();
        // An album that chose no face touches no disk here: `police` absent
        // means the face this crate ships, and it is read once per process.
        // Jugée contre la fiche : un fichier qui n'est plus la face annoncée ne
        // s'embarque pas en silence (`verifier_la_face`).
        let choix = font::face_album_fiche(dir, album.police.as_ref());
        Self {
            doc,
            page_ids: Vec::new(),
            pages_id,
            font_ids: vec![font_id],
            ecrivain: Ecrivain::depuis(choix.face, Some(dir)),
            police_defaut: choix.defaut,
            police_planche: album.police_planche().cloned(),
            police_legendes: album.police_legendes.clone(),
            geom: geometry(album),
            sources_cartes: crate::carte::Sources::de(album, dir),
            cartes: Vec::new(),
            fonds_de_carte: Vec::new(),
            profils: std::collections::BTreeMap::new(),
            bleed_mm: album.bleed_mm,
            title: album.title.clone(),
            stamp,
        }
    }

    /// Le dessin de rendu d'une carte de l'album, ou `None` quand sa source ne
    /// donne rien (voyage illisible, plage hors du voyage, photos sans
    /// itinéraire) : le prévol le dit.
    fn dessin_de_carte(
        &mut self,
        source: &crate::model::SourceCarte,
        reglages: &crate::carte::ReglagesCarte,
        largeur_mm: f64,
    ) -> Option<std::sync::Arc<crate::carte::Dessin>> {
        if let Some((_, d)) = self
            .cartes
            .iter()
            .find(|((s, r, w), _)| s == source && r == reglages && *w == largeur_mm)
        {
            return d.clone();
        }
        let d = self
            .sources_cartes
            .dessin(source, reglages, largeur_mm)
            .ok()
            .map(std::sync::Arc::new);
        self.cartes
            .push(((source.clone(), reglages.clone(), largeur_mm), d.clone()));
        d
    }

    /// Le nom et l'objet de l'image d'un fond détaillé, écrite à la première
    /// demande.
    fn fond_de_carte(
        &mut self,
        r: &std::sync::Arc<crate::carte::detail::Raster>,
    ) -> (String, lopdf::ObjectId) {
        let i = self
            .fonds_de_carte
            .iter()
            .position(|(x, _)| std::sync::Arc::ptr_eq(x, r))
            .unwrap_or_else(|| {
                let id = self.doc.add_object(Stream::new(
                    dictionary! {
                        "Type" => "XObject",
                        "Subtype" => "Image",
                        "Width" => i64::from(r.largeur),
                        "Height" => i64::from(r.hauteur),
                        "ColorSpace" => "DeviceRGB",
                        "BitsPerComponent" => 8,
                        "Filter" => "DCTDecode",
                    },
                    r.jpeg.clone(),
                ));
                self.fonds_de_carte.push((r.clone(), id));
                self.fonds_de_carte.len() - 1
            });
        (format!("Carte{i}"), self.fonds_de_carte[i].1)
    }

    /// `Some(code)` when the album named a face this document could not use
    /// and fell back to the project's. Never a silent export: the caller
    /// says it, in words, on the screen that asked for the file.
    pub fn police_defaut(&self) -> Option<&'static str> {
        self.police_defaut
    }

    /// One spread, drawn from its scene.
    ///
    /// The emitter walks [`crate::scene::Scene`] rather than rebuilding the
    /// rectangles and re-deciding, for the fourth time in this crate, that
    /// `garde`, `texte` and `colophon` are special. The scene comes out in
    /// paint order, so this loop is a translation and nothing else: same
    /// objects, same order, same bytes.
    ///
    /// The ink stays here. What colour a caption prints in is a rendering
    /// decision, not a property of the spread, and the scene is deliberately
    /// silent about it.
    pub fn add_spread(&mut self, spread: &Spread, assets: &[JpegAsset]) -> Result<()> {
        self.verifier_la_face()?;
        let scene = self.scene_de(spread);
        let fonds = Fonds::planche(spread, &self.geom).avec_fil(&scene.fil, 0.0);
        let (content, xobjects) = self.dessiner(&scene.objects, assets, &spread.objets, &fonds)?;
        let b = self.bleed_mm;
        self.add_page(
            Boxes {
                media: [self.geom.media_w, self.geom.media_h],
                trim: [b, b, self.geom.media_w - b, self.geom.media_h - b],
            },
            content,
            xobjects,
        );
        Ok(())
    }

    /// One spread's scene, laid out in **this document's** faces.
    ///
    /// The half-title fits its title by shrinking it, so the scene the emitter
    /// draws from has to be the one measured in the face the emitter is about
    /// to set the page in. Un bloc qui a sa face s'y replie : elle se résout
    /// ici d'abord, pour que les lignes se coupent dans la face qui les
    /// dessine.
    fn scene_de(&mut self, spread: &Spread) -> crate::scene::Scene {
        for objet in &spread.objets {
            self.ecrivain.ressource(objet.police_texte());
        }
        // La légende de chapitre s'imprime dans la face des titres (T-s1) : sa
        // face se résout ici, comme celle d'un bloc, pour que la scène la mesure
        // là où `dessiner` la posera. Le même ordre de résolution qu'au dessin.
        let titres = if spread.chapitre_en_legende().is_some_and(|c| !c.is_empty()) {
            self.police_planche.clone()
        } else {
            None
        };
        if let Some(p) = &titres {
            self.ecrivain.ressource(Some(p));
        }
        // Et celle des légendes de photo, seulement si la planche en imprime :
        // une face que rien n'utilise ne s'embarque pas.
        let legendes = self.police_legendes.clone().filter(|_| {
            spread.slots.iter().any(|s| {
                [&s.caption, &s.mention]
                    .into_iter()
                    .flatten()
                    .any(|t| !t.is_empty())
            })
        });
        if let Some(p) = &legendes {
            self.ecrivain.ressource(Some(p));
        }
        let ecrivain = &self.ecrivain;
        let face_titres = ecrivain.face_propre(titres.as_ref());
        let mesure_titres = |s: &str, pt: f64| face_titres.map_or(0.0, |f| f.largeur_mm(s, pt));
        let face_legendes = ecrivain.face_propre(legendes.as_ref());
        let mesure_legendes = |s: &str, pt: f64| face_legendes.map_or(0.0, |f| f.largeur_mm(s, pt));
        crate::scene::Scene::of_avec_legendes(
            spread,
            &self.geom,
            &|s, pt| ecrivain.largeur_mm(s, pt),
            &|o| ecrivain.face_propre(o.police_texte()),
            face_titres.map(|_| &mesure_titres as &dyn Fn(&str, f64) -> f64),
            face_legendes.map(|_| &mesure_legendes as &dyn Fn(&str, f64) -> f64),
        )
    }

    /// Lay a run of scene objects down as a content stream.
    ///
    /// Every page this crate writes from a scene comes through here — the
    /// whole spread of a supplier who imposes it, and each half of one for a
    /// supplier who does not. The objects arrive in paint order and already in
    /// the coordinates of the page being written, so this loop is a
    /// translation and nothing else, exactly as it was when it lived inside
    /// [`Self::add_spread`].
    ///
    /// `libres` est la liste des objets libres de la planche : la scène nomme
    /// un bloc par son indice, et sa face comme sa couleur vivent sur l'objet.
    fn dessiner(
        &mut self,
        objets: &[crate::scene::Object],
        assets: &[JpegAsset],
        libres: &[crate::model::Objet],
        fonds: &Fonds,
    ) -> Result<(String, lopdf::Dictionary)> {
        use crate::scene::Role;
        let mut content = String::new();
        fonds.aplats(&mut content);
        fonds.pointille(&mut content);
        let mut xobjects = dictionary! {};

        for object in objets {
            // La page d'un objet est celle de son centre : rien ne franchit le
            // pli, et c'est elle qui dit sur quel fond son encre se pose.
            let milieu = object.rect.x + object.rect.w / 2.0;
            match &object.role {
                Role::Photo {
                    cell,
                    bord_mm,
                    voile,
                    contour,
                    ..
                } => {
                    // A spread whose thumbnails went missing is refused by the
                    // caller, never drawn short: this only guards the index.
                    let Some(asset) = assets.get(*cell) else {
                        continue;
                    };
                    let voilee;
                    let asset = if *voile {
                        voilee = asset.voilee(&object.rect)?;
                        &voilee
                    } else {
                        asset
                    };
                    if let Some(contour) = contour {
                        // Le bord est un trait de deux fois sa largeur sous la
                        // photo : la moitié du dedans disparaît dessous. Puis
                        // le contour rogne, dans la rotation, comme `re W n`.
                        content.push_str("q\n");
                        poser_rotation(&mut content, &object.rect, object.angle);
                        if *bord_mm > 0.0 {
                            content
                                .push_str(&format!("1 1 1 RG {:.2} w\n", 2.0 * bord_mm * MM_TO_PT));
                            contour_op(&mut content, *contour, &object.rect);
                            content.push_str("S\n");
                        }
                        contour_op(&mut content, *contour, &object.rect);
                        content.push_str("W n\n");
                        self.draw_image(&mut content, &mut xobjects, *cell, asset, &object.rect);
                        content.push_str("Q\n");
                    } else if object.angle == 0.0 && *bord_mm == 0.0 {
                        self.draw_image(&mut content, &mut xobjects, *cell, asset, &object.rect);
                    } else {
                        // Une case carnet (C-s1) : tournée une fois autour du
                        // centre de sa fenêtre, son bord blanc peint d'abord,
                        // puis la photo, rognée **dans** la rotation par le
                        // même `re W n` qu'une case droite. Rien ne la rogne
                        // à la coupe : elle n'y va jamais.
                        content.push_str("q\n");
                        poser_rotation(&mut content, &object.rect, object.angle);
                        if *bord_mm > 0.0 {
                            let b = crate::scene::boite_externe(&object.rect, *bord_mm);
                            content.push_str(&format!(
                                "1 1 1 rg {:.2} {:.2} {:.2} {:.2} re f\n",
                                b.x * MM_TO_PT,
                                b.y * MM_TO_PT,
                                b.w * MM_TO_PT,
                                b.h * MM_TO_PT
                            ));
                        }
                        self.draw_image(&mut content, &mut xobjects, *cell, asset, &object.rect);
                        content.push_str("Q\n");
                    }
                }
                // Photo captions: under the slot's bottom edge, left-aligned
                // on the slot, in the captions' face when the album has one. Printed as typed, never
                // truncated: the editor is the place that signals overflow.
                Role::PhotoCaption {
                    text, at, size_pt, ..
                } => {
                    let face = self.ecrivain.ressource(self.police_legendes.as_ref());
                    text_op(
                        &mut content,
                        &mut self.ecrivain,
                        face,
                        at.x,
                        at.y,
                        *size_pt,
                        fonds.encre(INK, milieu),
                        text,
                    );
                }
                // The three pages of text, now one role: the half-title's two
                // sizes, the text page's regular leading and the colophon's
                // quieter one all reach here as lines already placed.
                Role::Text { at, lines } => {
                    for l in lines {
                        text_op(
                            &mut content,
                            &mut self.ecrivain,
                            1,
                            at.x,
                            at.y - l.dy_mm,
                            l.size_pt,
                            fonds.encre(TEXT_INK, milieu),
                            &l.text,
                        );
                    }
                }
                Role::ChapterCaption { text, at, size_pt } => {
                    // [`Album::police_planche`] ; absente, celle du livre.
                    let face = if text.is_empty() {
                        1
                    } else {
                        self.ecrivain.ressource(self.police_planche.as_ref())
                    };
                    text_op(
                        &mut content,
                        &mut self.ecrivain,
                        face,
                        at.x,
                        at.y,
                        *size_pt,
                        fonds.encre(INK, milieu),
                        text,
                    );
                }
                // A free block: laid out upright inside its box by the scene,
                // then turned once around the box's centre. The lines know
                // nothing about the angle, which is why the same three numbers
                // draw it here, on the canvas and in the DOM. Face et couleur
                // sont celles de l'objet, la face et l'encre du livre par défaut.
                Role::FreeText {
                    index, at, lines, ..
                } => {
                    let libre = libres.get(*index);
                    let face = self
                        .ecrivain
                        .ressource(libre.and_then(|o| o.police_texte()));
                    // Une couleur choisie ne bouge jamais ; seule l'encre par
                    // défaut suit le fond de sa page.
                    let rgb = libre
                        .and_then(|o| o.rgb())
                        .unwrap_or_else(|| fonds.encre(TEXT_INK, milieu));
                    let centre = crate::scene::centre(&object.rect);
                    for l in lines {
                        let p = crate::scene::tourner(
                            crate::pdf::Point {
                                x: at.x + l.dx_mm,
                                y: at.y - l.dy_mm,
                            },
                            centre,
                            object.angle,
                        );
                        text_op_tourne(
                            &mut content,
                            &mut self.ecrivain,
                            face,
                            p.x,
                            p.y,
                            object.angle,
                            l.size_pt,
                            rgb,
                            &l.text,
                        );
                    }
                }
                // Un aplat uni, le seul objet sous les photos.
                Role::Forme { index, contour } => {
                    let [r, g, b] = libres
                        .get(*index)
                        .and_then(|o| o.rgb())
                        .unwrap_or(crate::model::Contenu::APLAT);
                    content.push_str(&format!("q {r:.4} {g:.4} {b:.4} rg\n"));
                    poser_rotation(&mut content, &object.rect, object.angle);
                    match contour {
                        Some(c) => contour_op(&mut content, *c, &object.rect),
                        None => content.push_str(&format!(
                            "{:.4} {:.4} {:.4} {:.4} re\n",
                            object.rect.x * MM_TO_PT,
                            object.rect.y * MM_TO_PT,
                            object.rect.w * MM_TO_PT,
                            object.rect.h * MM_TO_PT
                        )),
                    }
                    content.push_str("f Q\n");
                }
                // An ornament: the pack's paths, mapped into the box. A name
                // that no pack answers draws nothing and fails nothing — an
                // `album.json` is repairable by hand, so an unknown id is a
                // state someone can reach, and it must never cost an export.
                Role::Ornement { index, id, .. } => {
                    if let Some(o) = crate::ornement::par_id(id) {
                        let rgb = libres
                            .get(*index)
                            .and_then(|o| o.rgb())
                            .unwrap_or_else(|| fonds.encre(ORNEMENT_INK, milieu));
                        ornement_op(&mut content, &o.dessin, &object.rect, object.angle, rgb);
                    }
                }
                // A sticker: the pack's coloured paths. Its own colours, never
                // the object's, and no ink adapted to the page's ground — a
                // sticker is what it was drawn as. An unknown name draws
                // nothing and fails nothing, like an ornament.
                Role::Sticker { pack, id, .. } => {
                    if let Some(s) = crate::sticker::par_id(pack, id) {
                        sticker_op(&mut content, &s.dessin, &object.rect, object.angle);
                    }
                }
                // A map: its layers, redrawn from the voyage next to the
                // photographs. A voyage that cannot be read, or a range it
                // does not hold, draws nothing and fails nothing — the file is
                // repairable by hand, and the preflight is where it is said.
                Role::Carte { index, .. } => {
                    let Some(crate::model::Contenu::Carte { source, reglages }) =
                        libres.get(*index).map(|o| &o.contenu)
                    else {
                        continue;
                    };
                    if let Some(d) = self.dessin_de_carte(source, reglages, object.rect.w) {
                        let image = d.raster.as_ref().map(|r| {
                            let (nom, id) = self.fond_de_carte(r);
                            xobjects.set(nom.as_bytes(), Object::Reference(id));
                            nom
                        });
                        carte_op(
                            &mut content,
                            &d,
                            &object.rect,
                            object.angle,
                            image.as_deref(),
                        );
                        carte_textes_op(
                            &mut content,
                            &mut self.ecrivain,
                            &d,
                            &object.rect,
                            object.angle,
                        );
                    }
                }
            }
        }
        Ok((content, xobjects))
    }

    /// One page of a spread, for a supplier who binds page by page.
    ///
    /// The album is composed exactly as it always was: the scene is the same
    /// scene, and [`crate::imposition`] cuts it. What lands here is the half
    /// that belongs on this sheet, in the sheet's own coordinates.
    pub fn add_page_simple(
        &mut self,
        album: &Album,
        spread: &Spread,
        assets: &[JpegAsset],
        cote: crate::imposition::Cote,
        profil: &crate::printer::PrinterProfile,
    ) -> Result<()> {
        let scene = self.scene_de(spread);
        let objets = crate::imposition::page(&scene, cote, &self.geom);
        let f = crate::imposition::page_simple(album, cote);
        let fil = crate::imposition::fil(&scene, cote, &self.geom);
        let fonds = Fonds::page(spread, cote, [f.media_w, f.media_h]).avec_fil(fil.0, fil.1);
        let (mut content, xobjects) = self.dessiner(&objets, assets, &spread.objets, &fonds)?;
        // À la rogne exacte, la page est dessinée comme ailleurs puis glissée
        // d'un bloc : le coin de la page finie vient à l'origine, et le débord
        // tombe hors de la feuille, qui le coupe.
        if profil.rogne_exacte {
            let pt = |mm: f64| -mm * 72.0 / 25.4;
            content = format!(
                "q 1 0 0 1 {:.4} {:.4} cm\n{content}Q\n",
                pt(f.trim[0]),
                pt(f.trim[1])
            );
        }
        let f = crate::imposition::feuille(album, profil, cote);
        self.add_page(
            Boxes {
                media: [f.media_w, f.media_h],
                trim: f.trim,
            },
            content,
            xobjects,
        );
        Ok(())
    }

    /// The blank verso that closes a page-by-page interior.
    ///
    /// A page with no ink, and not the absence of a page: the block has to
    /// come out even, and a book whose last leaf is missing its back is a book
    /// bound one page short.
    pub fn add_page_blanche(
        &mut self,
        album: &Album,
        cote: crate::imposition::Cote,
        profil: &crate::printer::PrinterProfile,
    ) {
        let f = crate::imposition::feuille(album, profil, cote);
        self.add_page(
            Boxes {
                media: [f.media_w, f.media_h],
                trim: f.trim,
            },
            String::new(),
            dictionary! {},
        );
    }

    /// Cover-crop one image into `rect`: scale to fill (times the manual
    /// zoom), anchor on the focal point, clip to the rectangle. The one place
    /// that arithmetic exists on the Rust side; `album.ts::cropWindow` is its
    /// port, and the parity check compares the two.
    pub(crate) fn draw_image(
        &mut self,
        content: &mut String,
        xobjects: &mut lopdf::Dictionary,
        index: usize,
        asset: &JpegAsset,
        rect: &Rect,
    ) {
        // The pixels stay in their source space and the file names it; the
        // RIP converts. sRGB or no profile keeps `DeviceRGB`, byte for byte.
        let espace = match &asset.icc {
            None => Object::Name(b"DeviceRGB".to_vec()),
            Some(profil) => {
                let doc = &mut self.doc;
                let id = *self.profils.entry(profil.clone()).or_insert_with(|| {
                    doc.add_object(Stream::new(
                        dictionary! { "N" => 3, "Alternate" => "DeviceRGB" },
                        profil.to_vec(),
                    ))
                });
                Object::Array(vec![
                    Object::Name(b"ICCBased".to_vec()),
                    Object::Reference(id),
                ])
            }
        };
        let img_id = self.doc.add_object(Stream::new(
            dictionary! {
                "Type" => "XObject",
                "Subtype" => "Image",
                "Width" => asset.width as i64,
                "Height" => asset.height as i64,
                "ColorSpace" => espace,
                "BitsPerComponent" => 8,
                "Filter" => "DCTDecode",
            },
            asset.data.clone(),
        ));
        let name = format!("Im{index}");
        xobjects.set(name.as_bytes(), Object::Reference(img_id));

        let (x, y, w, h) = (
            rect.x * MM_TO_PT,
            rect.y * MM_TO_PT,
            rect.w * MM_TO_PT,
            rect.h * MM_TO_PT,
        );
        let iw = asset.width as f64;
        let ih = asset.height as f64;
        let s = (w / iw).max(h / ih) * asset.zoom.max(1.0);
        let dw = iw * s;
        let dh = ih * s;
        let fx = asset.focal[0].clamp(0.0, 1.0);
        let fy = asset.focal[1].clamp(0.0, 1.0);
        let dx = x - (dw - w) * fx;
        // focal y is from top of the image; PDF y grows upward
        let dy = y - (dh - h) * (1.0 - fy);
        content.push_str(&format!(
            "q {x:.2} {y:.2} {w:.2} {h:.2} re W n {dw:.2} 0 0 {dh:.2} {dx:.2} {dy:.2} cm /{name} Do Q\n"
        ));
    }

    /// One page, its boxes and its content. Every page in every file Booklibre
    /// writes goes through here, spread or cover: the TrimBox is not
    /// something a second code path can forget.
    pub(crate) fn add_page(&mut self, boxes: Boxes, content: String, xobjects: lopdf::Dictionary) {
        let content_id = self
            .doc
            .add_object(Stream::new(dictionary! {}, content.into_bytes()));
        // Toutes les faces que le document connaît, celles de la page
        // comprises : une face se résout avant l'ajout de la première page
        // qui l'utilise. Un album sans face de bloc ne liste que `/F1`.
        while self.font_ids.len() < self.ecrivain.nombre() {
            self.font_ids.push(self.doc.new_object_id());
        }
        let mut polices = dictionary! {};
        for (i, id) in self.font_ids.iter().enumerate() {
            polices.set(format!("F{}", i + 1), Object::Reference(*id));
        }
        let resources = dictionary! {
            "XObject" => xobjects,
            "Font" => polices,
        };
        let pt = |v: f64| Object::Real((v * MM_TO_PT) as f32);
        let page_id = self.doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => Object::Reference(self.pages_id),
            "MediaBox" => vec![0.into(), 0.into(), pt(boxes.media[0]), pt(boxes.media[1])],
            "BleedBox" => vec![0.into(), 0.into(), pt(boxes.media[0]), pt(boxes.media[1])],
            "TrimBox" => vec![pt(boxes.trim[0]), pt(boxes.trim[1]), pt(boxes.trim[2]), pt(boxes.trim[3])],
            "Resources" => resources,
            "Contents" => Object::Reference(content_id),
        });
        self.page_ids.push(Object::Reference(page_id));
    }

    /// Refuser d'écrire un livre dans une autre face que celle que l'album
    /// annonce (T-s2) : `police.ttf` ne porte plus la face de la fiche, et le PDF
    /// sortirait dans une police que personne n'a choisie. Un fichier absent reste
    /// le repli dit à l'écran (`police_defaut`) ; un désaccord, lui, s'arrête.
    fn verifier_la_face(&self) -> Result<()> {
        anyhow::ensure!(
            self.police_defaut != Some(font::REFUS_DESACCORD),
            "la police de l'album ne correspond plus à son fichier (police_desaccord) : \
             rechoisissez la police, ou le thème, dans le panneau Police"
        );
        Ok(())
    }

    pub fn save(mut self, out: &Path) -> Result<()> {
        self.verifier_la_face()?;
        let count = self.page_ids.len() as i64;
        self.doc.objects.insert(
            self.pages_id,
            Object::Dictionary(dictionary! {
                "Type" => "Pages",
                "Kids" => self.page_ids,
                "Count" => count,
            }),
        );
        // Les jeux de glyphes sont fermés : chaque face peut se décrire, `/W`
        // et `/ToUnicode` nomment ce que le document y dessine. Une face
        // résolue après la dernière page n'a pas d'identifiant, elle reste
        // dehors.
        for (id, ecrite) in self.font_ids.iter().zip(&self.ecrivain.faces) {
            embed_font(&mut self.doc, *id, ecrite);
        }
        // Colour, standard, dates and identity, all at once: a file that
        // carries some of them and not the others fails a supplier's
        // preflight exactly as loudly as one that carries none.
        let d = pdfx::declare(&mut self.doc, &self.title, self.stamp)?;
        let catalog_id = self.doc.add_object(dictionary! {
            "Type" => "Catalog",
            "Pages" => Object::Reference(self.pages_id),
            "OutputIntents" => d.output_intents,
            "Metadata" => Object::Reference(d.metadata),
        });
        self.doc.trailer.set("Root", catalog_id);
        self.doc.trailer.set("Info", Object::Reference(d.info));
        self.doc.trailer.set("ID", d.id);
        self.doc.compress();
        // The binary comment rides in the version string because that is the
        // only thing lopdf writes above the first object. Splicing it into the
        // finished bytes instead would shift every offset the cross-reference
        // table has already recorded, and produce a file that opens nowhere.
        self.doc.version = pdfx::header_line();
        self.doc.save(out).context("write pdf")?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Size, Slot};

    /// Un nom PDF, rendu comme du texte. lopdf rend les noms en octets, et
    /// tous ceux que ce fichier vérifie sont de l'ASCII par construction :
    /// ils sortent de nos propres dictionnaires, jamais d'un fichier lu.
    fn nom(o: &Object) -> &str {
        std::str::from_utf8(o.as_name().expect("un nom")).expect("de l'ASCII")
    }

    /// Le voile se fond dans les pixels du PDF, compté dans la **fenêtre**
    /// que la case montre, et une planche sans voile n'en sait rien.
    #[test]
    fn le_voile_se_fond_dans_la_fenetre_montree() {
        let mut data = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut data, 95)
            .encode_image(&image::RgbImage::from_pixel(100, 400, image::Rgb([255; 3])))
            .unwrap();
        // Une case carrée sur une photo quatre fois plus haute que large,
        // cadrée tout en haut : seules les cent premières lignes se voient.
        let asset = JpegAsset {
            data,
            width: 100,
            height: 400,
            focal: [0.5, 0.0],
            zoom: 1.0,
            icc: None,
        };
        let v = asset
            .voilee(&Rect {
                x: 0.0,
                y: 0.0,
                w: 50.0,
                h: 50.0,
            })
            .unwrap();
        assert_eq!((v.width, v.height), (100, 400));
        let img = image::load_from_memory(&v.data).unwrap().to_rgb8();
        let gris = |y: u32| i32::from(img.get_pixel(50, y).0[0]);
        assert!(gris(10) > 250, "{}", gris(10));
        assert!((gris(60) - 163).abs() < 8, "{}", gris(60));
        assert!((gris(95) - 71).abs() < 4, "{}", gris(95));
    }

    /// Les A5 gardent les 14 mm du carré 21 et leur légende à 7 mm du
    /// rognage ; tous les autres formats restent en proportion.
    #[test]
    fn la_marge_des_a5_ne_descend_pas() {
        for &(nom, w, h, _) in crate::format::FORMATS {
            let a = Album::new("t", std::path::Path::new("."), Size { w, h });
            let g = geometry(&a);
            let attendue = match nom {
                "portrait-a5" | "paysage-a5" => 14.0,
                _ => w.min(h) * (14.0 / 210.0),
            };
            assert_eq!(g.margin, attendue, "{nom}");
        }
    }

    /// Un `focal` est un point de l'image, donc la fenêtre se centre dessus
    /// quel que soit le ratio de la cellule. C'est tout 3.1 : une bascule de
    /// format ne doit pas déplacer ce que l'œil a cadré. Deux cellules de
    /// ratios opposés, même `focal`, même centre — au zoom 2, où les deux axes
    /// ont du jeu et où rien n'est donc borné.
    #[test]
    fn la_fenetre_se_centre_sur_le_meme_point_quel_que_soit_le_ratio() {
        let (iw, ih) = (4000.0, 3000.0);
        let focal = [0.62, 0.38];
        for (w, h) in [(300.0, 200.0), (200.0, 300.0)] {
            let rect = Rect {
                x: 0.0,
                y: 0.0,
                w,
                h,
            };
            let (x0, y0, vw, vh) = crop_window(&rect, iw, ih, focal, 2.0);
            assert!(
                (x0 + vw / 2.0 - focal[0] * iw).abs() < 0.5,
                "centre x {} attendu {}",
                x0 + vw / 2.0,
                focal[0] * iw
            );
            assert!(
                (y0 + vh / 2.0 - focal[1] * ih).abs() < 0.5,
                "centre y {} attendu {}",
                y0 + vh / 2.0,
                focal[1] * ih
            );
        }
    }

    /// Un point contre le bord ne fait pas sortir la fenêtre de l'image : elle
    /// s'ancre au bord, et le point cesse d'être au centre. Le bornage est la
    /// seule chose qui a le droit de déplacer le cadrage.
    #[test]
    fn le_point_au_bord_ancre_la_fenetre_sans_la_sortir() {
        let (iw, ih) = (4000.0, 3000.0);
        let rect = Rect {
            x: 0.0,
            y: 0.0,
            w: 300.0,
            h: 200.0,
        };
        for focal in [[0.0, 0.0], [1.0, 1.0]] {
            let (x0, y0, vw, vh) = crop_window(&rect, iw, ih, focal, 2.0);
            assert!(x0 >= 0.0 && x0 + vw <= iw + 0.5, "x0 {x0} vw {vw}");
            assert!(y0 >= 0.0 && y0 + vh <= ih + 0.5, "y0 {y0} vh {vh}");
        }
    }

    /// One number carries the caption verdict: declared values pass through
    /// sign first, and the zero case keeps the historic hunt (positive on a
    /// free spot, negative when every candidate is covered).
    #[test]
    fn la_hauteur_signee_porte_le_verdict() {
        let g = SpreadGeometry {
            media_w: 426.0,
            media_h: 216.0,
            margin: 14.0,
            gutter: 7.0,
            bleed: 3.0,
            legendes: crate::model::CorpsLegendes::NORMAL,
        };
        assert!(caption_height_of(None, &[], &g) > 0.0);
        let tout = [Rect {
            x: 0.0,
            y: 0.0,
            w: g.media_w,
            h: g.media_h,
        }];
        assert!(caption_height_of(None, &tout, &g) < 0.0);
        let duo = crate::gabarit::spec("duo").unwrap();
        let bande = crate::gabarit::Spec {
            legende: 8.0,
            ..duo.clone()
        };
        let sur = crate::gabarit::Spec {
            legende: -6.0,
            ..duo.clone()
        };
        assert_eq!(caption_height_of(Some(&bande), &tout, &g), 8.0);
        assert_eq!(caption_height_of(Some(&sur), &[], &g), -6.0);
    }

    /// The anchor follows the sign: a band hangs the baseline under the
    /// lifted frame, an overlay takes the reading-order spot without
    /// hunting, zero still hunts.
    #[test]
    fn l_ancre_suit_le_signe() {
        let g = SpreadGeometry {
            media_w: 426.0,
            media_h: 216.0,
            margin: 14.0,
            gutter: 7.0,
            bleed: 3.0,
            legendes: crate::model::CorpsLegendes::NORMAL,
        };
        let duo = crate::gabarit::spec("duo").unwrap();

        let bande = crate::gabarit::Spec {
            legende: 8.0,
            ..duo.clone()
        };
        let rects = crate::gabarit::slots(&bande, 2, &g);
        let bas = rects.iter().map(|r| r.y).fold(f64::INFINITY, f64::min);
        let at = caption_anchor_of(Some(&bande), &rects, &g);
        assert!((at.y - (bas - PHOTO_CAPTION_DROP_MM)).abs() < 1e-9);

        // A photo over the first candidate spot: the hunt moves to the next
        // one, the declared overlay stays put.
        let bas_gauche = [Rect {
            x: 0.0,
            y: 0.0,
            w: g.media_w / 2.0,
            h: g.media_h / 2.0,
        }];
        let sur = crate::gabarit::Spec {
            legende: -6.0,
            ..duo.clone()
        };
        let chasse = caption_anchor_of(None, &bas_gauche, &g);
        let surimpression = caption_anchor_of(Some(&sur), &bas_gauche, &g);
        assert!(chasse.x > surimpression.x);
    }

    /// The colour spaces of a duo's two images, each given a profile or
    /// none, plus how many profile streams the file holds besides the
    /// OutputIntent's.
    fn espaces_du_duo(profils: [Option<&[u8]>; 2]) -> (Vec<Object>, usize) {
        let mut album = Album::new(
            "Duo",
            std::path::Path::new("."),
            Size { w: 210.0, h: 210.0 },
        );
        album.spreads.push(Spread {
            template: "duo".into(),
            slots: vec![
                Slot::new("a.jpg".into(), [0.5, 0.5]),
                Slot::new("b.jpg".into(), [0.5, 0.5]),
            ],
            caption: None,
            text: None,
            edited: false,
            locked: false,
            fond_gauche: None,
            fond_droite: None,
            objets: Vec::new(),
        });
        let assets: Vec<JpegAsset> = profils
            .iter()
            .map(|p| JpegAsset {
                icc: p.map(std::sync::Arc::from),
                ..solid_jpeg([200, 30, 40], 160, 120).unwrap()
            })
            .collect();
        let mut w = PdfWriter::new(&album, std::path::Path::new("."));
        w.add_spread(&album.spreads[0], &assets).unwrap();
        let path = std::env::temp_dir().join(format!(
            "booklibre-icc-{}-{:?}.pdf",
            std::process::id(),
            std::thread::current().id()
        ));
        w.save(&path).unwrap();
        let doc = Document::load(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        let mut espaces = Vec::new();
        let mut profils_du_fichier = 0;
        for o in doc.objects.values() {
            let Ok(s) = o.as_stream() else { continue };
            if s.dict.get(b"Subtype").map(nom).ok() == Some("Image") {
                espaces.push(s.dict.get(b"ColorSpace").unwrap().clone());
            } else if s.dict.get(b"Alternate").is_ok() {
                profils_du_fichier += 1;
            }
        }
        (espaces, profils_du_fichier)
    }

    /// A profile goes in as `ICCBased`, once per distinct profile however
    /// many images carry it; no profile stays `DeviceRGB` and adds nothing.
    #[test]
    fn un_profil_s_ecrit_une_fois_et_se_nomme_iccbased() {
        let (p3, autre): (&[u8], &[u8]) = (b"profil p3", b"autre profil");
        let iccbased = |o: &Object| {
            let a = o.as_array().ok()?;
            (nom(&a[0]) == "ICCBased").then(|| a[1].as_reference().unwrap())
        };

        let (e, n) = espaces_du_duo([Some(p3), Some(p3)]);
        assert_eq!(n, 1, "deux images, un profil : un seul flux");
        assert_eq!(iccbased(&e[0]).unwrap(), iccbased(&e[1]).unwrap());

        let (e, n) = espaces_du_duo([Some(p3), Some(autre)]);
        assert_eq!(n, 2);
        assert_ne!(iccbased(&e[0]).unwrap(), iccbased(&e[1]).unwrap());

        let (e, n) = espaces_du_duo([None, None]);
        assert_eq!(n, 0);
        assert!(e
            .iter()
            .all(|o| o.as_name().map(|b| b == b"DeviceRGB").unwrap_or(false)));
    }

    /// Write a one-spread album and hand back its bytes plus the reopened
    /// document. Everything below reads the file the writer actually
    /// produced, never the structures it held in memory: the declaration is
    /// only worth what survives serialisation.
    fn written() -> (Vec<u8>, Document) {
        written_at(chrono::Local::now())
    }

    /// The same album at a pinned instant. Splitting the stamp out is what
    /// makes byte identity testable: it is the one field of a Booklibre PDF
    /// that is not a function of the album.
    fn written_at(stamp: chrono::DateTime<chrono::Local>) -> (Vec<u8>, Document) {
        written_avec(stamp, None)
    }

    /// Le même encore, la première photo dans `cadre`.
    fn written_avec(
        stamp: chrono::DateTime<chrono::Local>,
        cadre: Option<[f64; 4]>,
    ) -> (Vec<u8>, Document) {
        let mut album = Album::new(
            "Été & cie",
            std::path::Path::new("."),
            Size { w: 210.0, h: 210.0 },
        );
        album.spreads.push(Spread {
            template: "duo".into(),
            slots: vec![
                Slot {
                    src: "a.jpg".into(),
                    focal: [0.5, 0.5],
                    zoom: 1.0,
                    caption: Some("la plage".into()),
                    mention: None,
                    cadre,
                    voile: false,
                    habit: None,
                },
                Slot::new("b.jpg".into(), [0.5, 0.5]),
            ],
            caption: Some("Corse, 2013".into()),
            text: None,
            edited: false,
            locked: false,
            fond_gauche: None,
            fond_droite: None,
            objets: Vec::new(),
        });
        let assets = vec![
            solid_jpeg([200, 30, 40], 160, 120).unwrap(),
            solid_jpeg([30, 120, 200], 160, 120).unwrap(),
        ];
        // Un album de test ne choisit aucune face : le dossier n'est
        // jamais lu, et le writer prend celle du projet.
        let mut w = PdfWriter::with_stamp(&album, std::path::Path::new("."), stamp);
        w.add_spread(&album.spreads[0], &assets).unwrap();
        let path = std::env::temp_dir().join(format!(
            "booklibre-pdfx-{}-{:?}-{}.pdf",
            std::process::id(),
            std::thread::current().id(),
            stamp.timestamp_nanos_opt().unwrap_or_default()
        ));
        w.save(&path).expect("écriture");
        let bytes = std::fs::read(&path).unwrap();
        let doc = Document::load(&path).expect("relecture");
        let _ = std::fs::remove_file(&path);
        (bytes, doc)
    }

    /// Two exports of the same album at the same instant are the same file,
    /// byte for byte. Everything a Booklibre PDF holds is a pure function of
    /// the album and its assets except the declared instant, so pinning that
    /// pins the bytes.
    ///
    /// This is the measuring instrument the scene port needs: a refactor of
    /// the emitter that leaves this diff empty displaced nothing, which no
    /// count of green counters can say as plainly.
    #[test]
    fn deux_exports_au_meme_instant_sont_le_meme_fichier() {
        use chrono::{Local, TimeZone};
        let t = Local.with_ymd_and_hms(2026, 8, 20, 11, 0, 0).unwrap();
        let (a, _) = written_at(t);
        let (b, _) = written_at(t);
        assert_eq!(a.len(), b.len(), "longueurs différentes");
        assert!(a == b, "deux exports au même instant diffèrent");

        // And the test is not vacuous: move the instant, the file moves.
        let (c, _) = written_at(Local.with_ymd_and_hms(2026, 8, 20, 11, 0, 1).unwrap());
        assert!(a != c, "l'horodatage ne se lit pas dans le fichier");
    }

    /// The probe of the load-bearing claim of 6.2: **an album that carries no
    /// free object produces the PDF it produced before free objects existed**,
    /// byte for byte.
    ///
    /// It cannot be a self-contained assertion — the reference lives on the
    /// other side of the change — so it is a bench, run on both trees, and the
    /// two files are compared outside. Ignored by default for that reason, and
    /// not because it is slow.
    #[test]
    #[ignore]
    fn banc_octets_d_un_album_sans_objet_libre() {
        use chrono::{Local, TimeZone};
        let t = Local.with_ymd_and_hms(2026, 9, 4, 11, 0, 0).unwrap();
        let (bytes, _) = written_at(t);
        let out = std::env::var("BOOKLIBRE_OCTETS")
            .unwrap_or_else(|_| "/tmp/booklibre-octets.pdf".to_string());
        std::fs::write(&out, &bytes).unwrap();
        println!("{} octets écrits dans {out}", bytes.len());
    }

    /// Un cadre qui couvre la case, ou illisible, est une photo pleine : le
    /// fichier est celui d'un album sans la clé, à l'octet. Rétrécie, la photo
    /// se découpe dans sa fenêtre.
    #[test]
    fn un_cadre_plein_imprime_les_memes_octets() {
        use chrono::{Local, TimeZone};
        let t = Local.with_ymd_and_hms(2026, 9, 4, 11, 0, 0).unwrap();
        let (sans, _) = written_at(t);
        for plein in [[0.0, 0.0, 1.0, 1.0], [f64::NAN, 0.0, 0.5, 0.5]] {
            assert_eq!(sans, written_avec(t, Some(plein)).0, "{plein:?}");
        }
        assert_ne!(sans, written_avec(t, Some([0.25, 0.25, 0.5, 0.5])).0);
    }

    /// Trois planches sans fond de page : un duo légendé, une page de texte,
    /// et une planche à bloc libre et ornement (légende de chapitre comprise).
    /// `fond_de` pose le fond de chacune, pour que le même album serve les
    /// deux preuves : l'octet d'avant, et ce que le fond change.
    fn trois_planches(fond_de: impl Fn(usize, &mut Spread)) -> Vec<Spread> {
        let mut planches = vec![
            Spread {
                template: "duo".into(),
                slots: vec![
                    Slot {
                        src: "a.jpg".into(),
                        focal: [0.5, 0.5],
                        zoom: 1.0,
                        caption: Some("la plage".into()),
                        mention: None,
                        cadre: None,
                        voile: false,
                        habit: None,
                    },
                    Slot::new("b.jpg".into(), [0.5, 0.5]),
                ],
                caption: Some("Corse, 2013".into()),
                ..Spread::vide()
            },
            Spread {
                template: "texte".into(),
                text: Some("Un soir d'été,\nla mer.".into()),
                ..Spread::vide()
            },
            Spread {
                caption: Some("Fin du chapitre".into()),
                fond_gauche: None,
                fond_droite: None,
                objets: vec![bloc_libre(0.0), ornement_libre(0.0)],
                ..Spread::vide()
            },
        ];
        for (i, p) in planches.iter_mut().enumerate() {
            fond_de(i, p);
        }
        planches
    }

    /// Les flux de contenu de ces planches, page après page, et la taille du
    /// fichier entier. Les flux ne portent ni date ni producteur : leur
    /// empreinte est la même sous tous les fuseaux et sur les trois OS.
    fn flux_de_planches(planches: Vec<Spread>) -> (Vec<String>, usize) {
        use chrono::{Local, TimeZone};
        let mut album = Album::new("t", std::path::Path::new("."), Size { w: 210.0, h: 210.0 });
        album.spreads = planches;
        let assets = vec![
            solid_jpeg([200, 30, 40], 160, 120).unwrap(),
            solid_jpeg([30, 120, 200], 160, 120).unwrap(),
        ];
        let stamp = Local.with_ymd_and_hms(2026, 11, 29, 11, 0, 0).unwrap();
        let mut w = PdfWriter::with_stamp(&album, std::path::Path::new("."), stamp);
        for p in &album.spreads {
            w.add_spread(p, &assets).unwrap();
        }
        ecrit_et_relit(w)
    }

    /// Le fichier que l'écrivain produit, relu : le flux de chaque page, et sa
    /// taille. Ce que dit le fichier, jamais ce que l'écrivain tenait en main.
    fn ecrit_et_relit(w: PdfWriter) -> (Vec<String>, usize) {
        let path = std::env::temp_dir().join(format!(
            "booklibre-fonds-{}-{:?}.pdf",
            std::process::id(),
            std::thread::current().id()
        ));
        w.save(&path).unwrap();
        let taille = std::fs::metadata(&path).unwrap().len() as usize;
        let doc = Document::load(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        let flux_des_pages = doc
            .get_pages()
            .values()
            .map(|p| {
                let id = doc
                    .get_dictionary(*p)
                    .unwrap()
                    .get(b"Contents")
                    .unwrap()
                    .as_reference()
                    .unwrap();
                String::from_utf8_lossy(&flux(&doc, id)).into_owned()
            })
            .collect();
        (flux_des_pages, taille)
    }

    /// **Sans fond de page, le PDF est celui de `main`, à l'octet.** Le chiffre
    /// est relevé sur `main` (d35e3fe), avant la première ligne de F-s1, puis
    /// repris quand la page de texte s'est écartée du pli ([`MARGE_PLI_MM`]), puis
    /// quand la légende de planche s'est mise à 10 mm de la coupe : les flux de trois planches (un duo légendé, une page de texte, un bloc et
    /// un ornement libres), plus la taille du fichier. Un album qui n'a pas
    /// choisi de couleur ne doit rien voir changer, et la planche à fond qui
    /// suit le prouve mordante.
    #[test]
    fn sans_fond_de_page_le_pdf_est_celui_d_avant_a_l_octet() {
        let (flux, taille) = flux_de_planches(trois_planches(|_, _| {}));
        assert_eq!(
            (
                crate::export::empreinte(flux.join("\u{1}").as_bytes()),
                taille
            ),
            (EMPREINTE_FLUX_SANS_FOND, TAILLE_SANS_FOND)
        );
    }

    /// L'empreinte d'un PDF **hors métadonnées** : chaque objet, dans l'ordre
    /// des numéros, dictionnaire puis flux décompressé (`/Length` écarté), sans
    /// `/Info`, sans le paquet XMP ni `/ID`. Ce que ces trois-là portent est
    /// l'heure, le fuseau et la version du producteur, c'est-à-dire tout sauf
    /// l'album ; tout le reste (pages, ressources, `/BaseFont`, polices
    /// embarquées, profils) y est.
    fn empreinte_du_fichier(path: &std::path::Path) -> String {
        let doc = Document::load(path).unwrap();
        let info = doc
            .trailer
            .get(b"Info")
            .ok()
            .and_then(|o| o.as_reference().ok());
        let mut h = crate::export::Sha256::new();
        for (id, obj) in &doc.objects {
            if Some(*id) == info {
                continue;
            }
            let ligne = match obj {
                Object::Stream(st) => {
                    let mut d = st.dict.clone();
                    // Le XMP porte la date ; la table des renvois (`/XRef`)
                    // recopie `/ID`, tiré de la date dans le fuseau local :
                    // hachée, elle ferait dépendre l'empreinte du fuseau de
                    // la machine (la CI en UTC, le Mac à Paris).
                    if matches!(
                        d.get(b"Type").ok().and_then(|t| t.as_name().ok()),
                        Some(b"Metadata" | b"XRef")
                    ) {
                        continue;
                    }
                    d.remove(b"Length");
                    let corps = st
                        .decompressed_content()
                        .unwrap_or_else(|_| st.content.clone());
                    h.update(format!("{id:?}|{d:?}|{}|", corps.len()).as_bytes());
                    h.update(&corps);
                    continue;
                }
                autre => format!("{id:?}|{autre:?}"),
            };
            h.update(ligne.as_bytes());
        }
        h.finish().iter().map(|b| format!("{b:02x}")).collect()
    }

    /// Le PDF d'essai d'un thème : l'album synthétique des tests de fond de
    /// page, le thème posé avec ses faces **embarquées** (aucune face de la
    /// machine consultée), écrit dans un dossier neuf.
    fn pdf_du_theme(theme: &crate::theme::Theme) -> String {
        ecrire_pdf_du_theme(Some(theme), None).0
    }

    /// Le même, sans thème possible : l'empreinte et la taille du fichier.
    /// `garder` : un dossier où copier le PDF avant de défaire le dossier de travail.
    fn ecrire_pdf_du_theme(
        theme: Option<&crate::theme::Theme>,
        garder: Option<&std::path::Path>,
    ) -> (String, u64) {
        use chrono::{Local, TimeZone};
        let dir = std::env::temp_dir().join(format!(
            "booklibre-pdf-theme-{}-{}-{:?}",
            std::process::id(),
            theme.map_or("sans", |t| t.id.as_str()),
            std::thread::current().id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut album = Album::new("Thème", &dir, Size { w: 210.0, h: 210.0 });
        album.spreads = trois_planches(|_, _| {});
        let album = match theme {
            Some(t) => {
                let faces = crate::theme::poser_polices(&dir, t, &[]).unwrap();
                crate::theme::appliquer_theme(&album, t, &faces)
            }
            None => album,
        };
        let assets = vec![
            solid_jpeg([200, 30, 40], 160, 120).unwrap(),
            solid_jpeg([30, 120, 200], 160, 120).unwrap(),
        ];
        let stamp = Local.with_ymd_and_hms(2026, 11, 29, 11, 0, 0).unwrap();
        let mut w = PdfWriter::with_stamp(&album, &dir, stamp);
        for p in &album.spreads {
            w.add_spread(p, &assets).unwrap();
        }
        let sortie = dir.join("essai.pdf");
        w.save(&sortie).unwrap();
        let e = empreinte_du_fichier(&sortie);
        let taille = std::fs::metadata(&sortie).unwrap().len();
        if let Some(g) = garder {
            std::fs::copy(
                &sortie,
                g.join(format!("{}.pdf", theme.map_or("sans", |t| t.id.as_str()))),
            )
            .unwrap();
        }
        let _ = std::fs::remove_dir_all(&dir);
        (e, taille)
    }

    /// Le relevé de `docs/mesures/2026-11-29-les-themes.json` : par face, le
    /// fichier, ce que le moteur en embarque et son SHA-256 ; par thème, le
    /// poids que le thème ajoute au PDF d'essai par rapport à « sans thème ».
    /// `cargo test -p booklibre-core --lib --release banc_poids_des_themes --
    /// --ignored --nocapture`, la sortie dans `BOOKLIBRE_MESURES`.
    #[test]
    #[ignore]
    fn banc_poids_des_themes() {
        let sha = |o: &[u8]| {
            let mut h = crate::export::Sha256::new();
            h.update(o);
            h.finish()
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect::<String>()
        };
        let (_, sans) = ecrire_pdf_du_theme(None, None);
        let fichiers = [
            "Cormorant Garamond:CormorantGaramond-SemiBold.ttf",
            "EB Garamond:EBGaramond-Regular.ttf",
            "Fraunces:Fraunces-SemiBold.ttf",
            "Nunito:Nunito-Regular.ttf",
            "Caveat:Caveat-Bold.ttf",
            "Work Sans:WorkSans-Regular.ttf",
        ];
        let mut faces = Vec::new();
        for f in fichiers {
            let (famille, nom) = f.split_once(':').unwrap();
            let octets = crate::theme::face_embarquee(famille).unwrap();
            let (_, gardes) = crate::font::extraire_pour_objet_depuis(octets, 0).unwrap();
            faces.push(format!(
                "    {{\"famille\": \"{famille}\", \"fichier\": \"{nom}\", \"octets_fichier\": {}, \"octets_embarques\": {}, \"sha256\": \"{}\"}}",
                octets.len(),
                gardes.len(),
                sha(octets)
            ));
        }
        let mut themes = Vec::new();
        for t in crate::theme::themes() {
            let (_, avec) = ecrire_pdf_du_theme(Some(t), None);
            themes.push(format!(
                "    {{\"id\": \"{}\", \"octets_pdf\": {avec}, \"octets_ajoutes\": {}}}",
                t.id,
                avec as i64 - sans as i64
            ));
        }
        let json = format!(
            "{{\n  \"date\": \"2026-11-29\",\n  \"album_d_essai\": \"trois planches (duo légendé, page de texte, bloc et ornement libres), 210x210, deux JPEG unis\",\n  \"note\": \"octets_ajoutes est net : sous un thème qui remplace la face du livre et celle des titres, la face par défaut (Source Sans 3, 430 Ko) n'est plus écrite dans ce PDF d'essai, d'où un solde négatif pour les faces légères. Les polices sont écrites entières, compressées par le flux.\",\n  \"octets_pdf_sans_theme\": {sans},\n  \"faces\": [\n{}\n  ],\n  \"themes\": [\n{}\n  ]\n}}\n",
            faces.join(",\n"),
            themes.join(",\n")
        );
        let out = std::env::var("BOOKLIBRE_MESURES")
            .unwrap_or_else(|_| "/tmp/booklibre-mesures-themes.json".into());
        std::fs::write(&out, json).unwrap();
        println!("écrit dans {out}");
    }

    /// Les empreintes figées des cinq thèmes de départ : **le même PDF sous
    /// macOS, Windows et Linux** (D5), parce que les faces sont dans le
    /// binaire. Une empreinte qui bouge est un thème, une face ou le rendu qui
    /// a changé : on le relit avant de la remplacer
    /// (`BOOKLIBRE_AFFICHER=1 cargo test -p booklibre-core --lib
    /// les_themes_de_depart_rendent_le_meme_pdf_partout -- --nocapture`).
    const EMPREINTES_THEMES: [(&str, &str); 5] = [
        (
            "anniversaire",
            "2741b2ad2e67e220a9d732a775325f2d661f50e524414b47171d928921e162cd",
        ),
        (
            "famille",
            "809880106662c0ea6ac773399537f2244a1fd7e1ca15488571fb4cc1bec3a26e",
        ),
        (
            "mariage",
            "e11b80f91f87e07ceddf2f00fd5292976d45a7a463d05c4ba9663d5f5c1d2300",
        ),
        (
            "naissance",
            "80bff7067fd2fc1f5d32008fe98a0f8d3ce641bd87d82aeb361e3c59446f7b54",
        ),
        (
            "vacances",
            "36557eab4385b9ae6ff7671a64f6698979f1c70a205c0478d485dedc15b4b80b",
        ),
    ];

    #[test]
    fn les_themes_de_depart_rendent_le_meme_pdf_partout() {
        let mut vus = Vec::new();
        for (id, attendue) in EMPREINTES_THEMES {
            let t = crate::theme::par_id(id).unwrap();
            let e = pdf_du_theme(t);
            // Même processus, même résultat : l'empreinte ne dépend ni du
            // chemin du dossier ni de l'instant.
            assert_eq!(e, pdf_du_theme(t), "{id} : deux écritures diffèrent");
            vus.push((id, e.clone()));
            if std::env::var_os("BOOKLIBRE_AFFICHER").is_some() {
                println!("(\"{id}\", \"{e}\"),");
            } else {
                assert_eq!(e, attendue, "{id} : l'empreinte du PDF a changé");
            }
        }
        // Cinq thèmes, cinq fichiers : la sonde distingue les thèmes.
        let mut distincts: Vec<&String> = vus.iter().map(|(_, e)| e).collect();
        distincts.sort();
        distincts.dedup();
        assert_eq!(distincts.len(), 5);
    }

    /// L'empreinte du PDF de fixture d'i1, hors `/Info`, XMP et `/ID` comme
    /// celles des thèmes. Relevée sur le Mac ; la CI la tient sur les trois OS,
    /// `scripts/ios-test-core.sh` sur le simulateur iOS.
    const EMPREINTE_FIXTURE_I1: &str =
        "67f82f09f2b2c2a1d2ccf5543ac8bae2d23524bdab6fa7cb14efa76d21d6d4c1";

    /// **Le même album donne le même PDF partout, iOS compris** (i1). Un vrai
    /// export 300 dpi (`render_print_pdf`) d'un dossier d'album : deux photos
    /// JPEG lues sur le disque, rééchantillonnées pour l'impression, la face
    /// du thème Mariage posée à côté d'`album.json` et embarquée, une page de
    /// texte, un bloc libre et un ornement. Rien n'y passe par ImageIO : ce
    /// que ce test tient, c'est que le moteur pur rend les mêmes octets sur
    /// chaque plate-forme.
    ///
    /// L'empreinte laisse la date de côté (elle suit le fuseau de la machine) ;
    /// les octets entiers se comparent d'une plate-forme à l'autre sur une même
    /// machine : `BOOKLIBRE_PDF_DETERMINISME=<dossier>` y copie le fichier sous
    /// le nom du système, et `SOURCE_DATE_EPOCH` fixe la date.
    #[test]
    fn le_pdf_de_fixture_est_le_meme_partout() {
        let ecrire = |n: u32| {
            let dir = std::env::temp_dir()
                .join(format!("booklibre-fixture-i1-{}-{n}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            let photos = dir.join("photos");
            std::fs::create_dir_all(&photos).unwrap();
            for (nom, graine) in [("a.jpg", 3u32), ("b.jpg", 11)] {
                let img = image::RgbImage::from_fn(2400, 1800, |x, y| {
                    image::Rgb([
                        ((x * 255 / 2399) ^ graine) as u8,
                        ((y * 255 / 1799) + graine) as u8,
                        (((x + y) / 17 * graine) % 256) as u8,
                    ])
                });
                image::DynamicImage::ImageRgb8(img)
                    .save_with_format(photos.join(nom), image::ImageFormat::Jpeg)
                    .unwrap();
            }
            let mut album = Album::new("Fixture i1", &photos, Size { w: 210.0, h: 210.0 });
            album.bleed_mm = 3.0;
            album.spreads = trois_planches(|_, _| {});
            let t = crate::theme::par_id("mariage").unwrap();
            let faces = crate::theme::poser_polices(&dir, t, &[]).unwrap();
            let mut album = crate::theme::appliquer_theme(&album, t, &faces);
            // Schéma 7 : la racine des photos va dans `lieu.json`, pas dans
            // `album.json` ; l'identité est fixe pour que le PDF le soit.
            album.album_id = "00000000-0000-4000-8000-000000000001".into();
            crate::build::write_album_json(&dir, &album).unwrap();
            let out = dir.join("album-print.pdf");
            let profil = crate::printer::PrinterProfile::par_id("generique").unwrap();
            crate::print::render_print_pdf(&dir, profil, &out, &|_| {}, &|| false).unwrap();
            (dir, out)
        };
        let (d1, pdf) = ecrire(1);
        let (d2, encore) = ecrire(2);
        let e = empreinte_du_fichier(&pdf);
        assert_eq!(e, empreinte_du_fichier(&encore), "deux exports diffèrent");
        if let Some(garder) = std::env::var_os("BOOKLIBRE_PDF_DETERMINISME") {
            let garder = std::path::PathBuf::from(garder);
            std::fs::create_dir_all(&garder).unwrap();
            std::fs::copy(
                &pdf,
                garder.join(format!("fixture-{}.pdf", std::env::consts::OS)),
            )
            .unwrap();
        }
        let _ = std::fs::remove_dir_all(&d1);
        let _ = std::fs::remove_dir_all(&d2);
        if std::env::var_os("BOOKLIBRE_AFFICHER").is_some() {
            println!("EMPREINTE_FIXTURE_I1 = \"{e}\"");
        } else {
            assert_eq!(
                e, EMPREINTE_FIXTURE_I1,
                "l'empreinte du PDF de fixture a changé"
            );
        }
    }

    /// **Chaque album à thème passe PDF/A-2b** (veraPDF), là où veraPDF est
    /// installé : le gate sur le Mac. Ailleurs le test le dit et passe son
    /// tour, comme `scripts/fond-de-page.py` ; les cinq fichiers de l'essai
    /// se valident en une seconde ou deux.
    #[test]
    fn chaque_album_a_theme_passe_pdf_a_2b() {
        let Some(vera) = [
            "verapdf",
            "/opt/homebrew/bin/verapdf",
            "/usr/local/bin/verapdf",
        ]
        .into_iter()
        .find(|c| {
            std::process::Command::new(c)
                .arg("--version")
                .output()
                .is_ok_and(|o| o.status.success())
        }) else {
            eprintln!("saut : veraPDF absent, PDF/A-2b des thèmes non mesuré");
            return;
        };
        let g = std::env::temp_dir().join(format!("booklibre-pdfa-themes-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&g);
        std::fs::create_dir_all(&g).unwrap();
        for t in crate::theme::themes() {
            ecrire_pdf_du_theme(Some(t), Some(&g));
            let f = g.join(format!("{}.pdf", t.id));
            let r = std::process::Command::new(vera)
                .args(["-f", "2b", "--format", "text"])
                .arg(&f)
                .output()
                .unwrap();
            let sortie = String::from_utf8_lossy(&r.stdout);
            assert!(sortie.starts_with("PASS"), "{} : {sortie}", t.id);
        }
        let _ = std::fs::remove_dir_all(&g);
    }

    /// **Un sticker de chaque thème, dans un même PDF, passe PDF/A-2b** : le
    /// premier que chaque thème propose, posé sur la première planche. Là où
    /// veraPDF est installé, comme `chaque_album_a_theme_passe_pdf_a_2b` ; et
    /// partout, chaque sticker écrit bien de la couleur (`rg`, jamais `g`).
    #[test]
    fn un_sticker_de_chaque_theme_passe_pdf_a_2b() {
        use crate::model::{Contenu, Objet};
        let objet = |id: &str, i: usize| Objet {
            couleur: None,
            police: None,
            x: 20.0 + 35.0 * i as f64,
            y: 120.0,
            w: 30.0,
            h: 30.0,
            angle: if i % 2 == 0 { 0.0 } else { 12.0 },
            contenu: Contenu::Sticker {
                pack: crate::sticker::PACK_LIVRE.into(),
                id: id.into(),
            },
        };
        let objets: Vec<Objet> = crate::theme::themes()
            .iter()
            .enumerate()
            .map(|(i, t)| objet(&t.stickers[0], i))
            .collect();
        assert_eq!(objets.len(), 5);
        for o in &objets {
            let flux = flux_avec_objet(o.clone());
            assert!(flux.lines().any(|l| l.ends_with(" rg")), "{o:?} : {flux}");
            assert!(!flux.lines().any(|l| l.ends_with(" g")), "{o:?} : gris");
        }

        let Some(vera) = [
            "verapdf",
            "/opt/homebrew/bin/verapdf",
            "/usr/local/bin/verapdf",
        ]
        .into_iter()
        .find(|c| {
            std::process::Command::new(c)
                .arg("--version")
                .output()
                .is_ok_and(|o| o.status.success())
        }) else {
            eprintln!("saut : veraPDF absent, PDF/A-2b des stickers non mesuré");
            return;
        };
        use chrono::{Local, TimeZone};
        let dir =
            std::env::temp_dir().join(format!("booklibre-pdfa-stickers-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut album = Album::new("Stickers", &dir, Size { w: 210.0, h: 210.0 });
        album.spreads = trois_planches(|_, _| {});
        album.spreads[0].objets = objets;
        let assets = vec![
            solid_jpeg([200, 30, 40], 160, 120).unwrap(),
            solid_jpeg([30, 120, 200], 160, 120).unwrap(),
        ];
        let stamp = Local.with_ymd_and_hms(2026, 11, 29, 11, 0, 0).unwrap();
        let mut w = PdfWriter::with_stamp(&album, &dir, stamp);
        for p in &album.spreads {
            w.add_spread(p, &assets).unwrap();
        }
        let f = dir.join("stickers.pdf");
        w.save(&f).unwrap();
        let r = std::process::Command::new(vera)
            .args(["-f", "2b", "--format", "text"])
            .arg(&f)
            .output()
            .unwrap();
        let sortie = String::from_utf8_lossy(&r.stdout);
        assert!(sortie.starts_with("PASS"), "{sortie}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Un album dont une planche est un carnet : deux cases penchées, bord
    /// blanc de 5 mm, une légende, un fond de page, et la planche droite
    /// d'à côté.
    fn album_carnet(dir: &std::path::Path) -> Album {
        let mut album = Album::new("Carnet", dir, Size { w: 210.0, h: 210.0 });
        album.spreads = trois_planches(|_, _| {});
        album.spreads[0] = Spread {
            template: "g_1x1c_1x1c_k4w5".into(),
            slots: vec![
                Slot {
                    caption: Some("la plage".into()),
                    ..Slot::new("a.jpg".into(), [0.5, 0.5])
                },
                Slot::new("b.jpg".into(), [0.5, 0.5]),
            ],
            fond_gauche: Some("#f1e9d8".into()),
            ..Spread::vide()
        };
        album
    }

    fn deux_pastilles() -> Vec<JpegAsset> {
        vec![
            solid_jpeg([200, 30, 40], 160, 120).unwrap(),
            solid_jpeg([30, 120, 200], 160, 120).unwrap(),
        ]
    }

    /// C-s1 : une case carnet s'écrit **tournée une fois autour de son centre**
    /// (`cm`), son bord blanc d'abord et sa photo rognée par un clip tourné
    /// ensuite ; une case droite n'écrit ni l'un ni l'autre.
    #[test]
    fn une_case_carnet_s_ecrit_tournee_avec_son_bord_blanc() {
        use chrono::{Local, TimeZone};
        let album = album_carnet(std::path::Path::new("."));
        let stamp = Local.with_ymd_and_hms(2026, 11, 29, 11, 0, 0).unwrap();
        let mut w = PdfWriter::with_stamp(&album, std::path::Path::new("."), stamp);
        for p in &album.spreads {
            w.add_spread(p, &deux_pastilles()).unwrap();
        }
        let (flux, _) = ecrit_et_relit(w);
        let carnet = &flux[0];
        // Un tour dans chaque sens, écrit par la même fonction que le texte et
        // l'ornement.
        for angle in [4.0, -4.0] {
            let rot = coefficients_rotation(angle);
            assert!(
                carnet
                    .lines()
                    .any(|l| l.starts_with(&rot) && l.ends_with(" cm")),
                "pas de rotation à {angle}° dans : {carnet}"
            );
        }
        let blancs = carnet
            .lines()
            .filter(|l| l.starts_with("1 1 1 rg "))
            .count();
        assert_eq!(blancs, 2, "un bord blanc par case : {carnet}");
        // Le bord se peint avant la photo, et la photo est rognée à l'intérieur
        // de la rotation.
        let ordre = |motif: &str| carnet.find(motif).unwrap_or_else(|| panic!("{motif}"));
        assert!(ordre("1 1 1 rg") < ordre("re W n"));
        assert!(ordre("re W n") < ordre("/Im0 Do"));
        assert_eq!(carnet.matches(" Do").count(), 2);
        // Une planche droite n'écrit pas de bord.
        assert!(!flux[1].contains("1 1 1 rg"), "{}", flux[1]);
    }

    /// **L'export simple tient aussi pour un nom extrême** : l'aplat blanc d'une
    /// case dont le bord demandé dépasse la cellule, une fois tourné, tient dans
    /// la boîte de contenu de sa page. Lu dans le flux, pas dans la scène.
    #[test]
    fn le_bord_blanc_d_un_nom_extreme_ne_sort_pas_de_la_page_dans_le_pdf() {
        use chrono::{Local, TimeZone};
        let mut album = album_carnet(std::path::Path::new("."));
        album.spreads[0].template = "g_9x9c_9x9c_k15w20".into();
        let g = geometry(&album);
        let stamp = Local.with_ymd_and_hms(2026, 11, 29, 11, 0, 0).unwrap();
        let mut w = PdfWriter::with_stamp(&album, std::path::Path::new("."), stamp);
        w.add_spread(&album.spreads[0], &deux_pastilles()).unwrap();
        let (flux, _) = ecrit_et_relit(w);
        let lignes: Vec<&str> = flux[0].lines().collect();
        let mut vus = 0;
        for (i, l) in lignes.iter().enumerate() {
            let Some(r) = l.strip_prefix("1 1 1 rg ") else {
                continue;
            };
            let n: Vec<f64> = r
                .trim_end_matches(" re f")
                .split(' ')
                .map(|v| v.parse().unwrap())
                .collect();
            // La matrice de rotation écrite juste avant (`a b c d e f cm`).
            let cm: Vec<f64> = lignes[i - 1]
                .trim_end_matches(" cm")
                .split(' ')
                .map(|v| v.parse().unwrap())
                .collect();
            let (x, y, bw, bh) = (n[0], n[1], n[2], n[3]);
            let page = page_box(x + bw / 2.0 > g.media_w * MM_TO_PT / 2.0, &g);
            for (px, py) in [(x, y), (x + bw, y), (x + bw, y + bh), (x, y + bh)] {
                let (qx, qy) = (
                    cm[0] * px + cm[2] * py + cm[4],
                    cm[1] * px + cm[3] * py + cm[5],
                );
                let (qx, qy) = (qx / MM_TO_PT, qy / MM_TO_PT);
                assert!(
                    qx >= page.x - 0.05
                        && qx <= page.x + page.w + 0.05
                        && qy >= page.y - 0.05
                        && qy <= page.y + page.h + 0.05,
                    "coin ({qx:.2}, {qy:.2}) hors de {page:?}"
                );
            }
            vus += 1;
        }
        assert!(vus >= 1, "aucun aplat blanc lu : {}", flux[0]);
    }

    /// Un bord de zéro millimètre n'écrit pas d'aplat blanc : seul l'angle
    /// reste.
    #[test]
    fn un_carnet_sans_bord_n_ecrit_pas_d_aplat_blanc() {
        use chrono::{Local, TimeZone};
        let mut album = album_carnet(std::path::Path::new("."));
        album.spreads[0].template = "g_1x1c_1x1c_k4w0".into();
        let stamp = Local.with_ymd_and_hms(2026, 11, 29, 11, 0, 0).unwrap();
        let mut w = PdfWriter::with_stamp(&album, std::path::Path::new("."), stamp);
        w.add_spread(&album.spreads[0], &deux_pastilles()).unwrap();
        let (flux, _) = ecrit_et_relit(w);
        assert!(!flux[0].contains("1 1 1 rg"), "{}", flux[0]);
        assert!(flux[0].contains(&coefficients_rotation(4.0)));
    }

    /// **Une case inclinée passe PDF/A-2b** (veraPDF), là où veraPDF est
    /// installé : le gate sur le Mac. Le blanc s'écrit `1 1 1 rg`, dans
    /// l'espace que le document déclare, jamais en gris.
    #[test]
    fn un_album_a_cases_inclinees_passe_pdf_a_2b() {
        use chrono::{Local, TimeZone};
        let Some(vera) = [
            "verapdf",
            "/opt/homebrew/bin/verapdf",
            "/usr/local/bin/verapdf",
        ]
        .into_iter()
        .find(|c| {
            std::process::Command::new(c)
                .arg("--version")
                .output()
                .is_ok_and(|o| o.status.success())
        }) else {
            eprintln!("saut : veraPDF absent, PDF/A-2b du carnet non mesuré");
            return;
        };
        let dir =
            std::env::temp_dir().join(format!("booklibre-pdfa-carnet-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let album = album_carnet(&dir);
        let stamp = Local.with_ymd_and_hms(2026, 11, 29, 11, 0, 0).unwrap();
        let mut w = PdfWriter::with_stamp(&album, &dir, stamp);
        for p in &album.spreads {
            w.add_spread(p, &deux_pastilles()).unwrap();
        }
        let f = dir.join("carnet.pdf");
        w.save(&f).unwrap();
        let r = std::process::Command::new(vera)
            .args(["-f", "2b", "--format", "text"])
            .arg(&f)
            .output()
            .unwrap();
        let sortie = String::from_utf8_lossy(&r.stdout);
        assert!(sortie.starts_with("PASS"), "{sortie}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Chaque contour, droit et penché avec son bord, et un aplat uni : le blanc
    /// puis la photo, tous deux au tracé du contour, l'aplat sous les photos.
    /// Avec veraPDF, le fichier passe PDF/A-2b.
    #[test]
    fn les_contours_s_impriment_et_passent_pdf_a_2b() {
        use crate::contour::Contour;
        use chrono::{Local, TimeZone};
        let dir =
            std::env::temp_dir().join(format!("booklibre-pdfa-contours-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut album = album_carnet(&dir);
        let forme: crate::model::Objet = serde_json::from_value(serde_json::json!({
            "type": "forme", "contour": "pilule", "x": 20, "y": 20, "w": 80, "h": 40,
            "angle": 8, "couleur": "#c96f4a"
        }))
        .unwrap();
        album.spreads = Contour::TOUS
            .iter()
            .map(|c| {
                let habit = |angle, bord_mm| {
                    Some(crate::habit::Habit {
                        angle,
                        bord_mm,
                        contour: Some(c.nom().into()),
                    })
                };
                let mut s = Spread {
                    template: "duo".into(),
                    slots: vec![
                        Slot::new("a.jpg".into(), [0.5, 0.5]),
                        Slot::new("b.jpg".into(), [0.5, 0.5]),
                    ],
                    objets: vec![forme.clone()],
                    ..Spread::vide()
                };
                s.slots[0].habit = habit(0.0, 0.0);
                s.slots[1].habit = habit(-6.0, 3.0);
                s
            })
            .collect();
        let stamp = Local.with_ymd_and_hms(2026, 12, 28, 11, 0, 0).unwrap();
        let mut w = PdfWriter::with_stamp(&album, &dir, stamp);
        for p in &album.spreads {
            w.add_spread(p, &deux_pastilles()).unwrap();
        }
        let f = dir.join("contours.pdf");
        w.save(&f).unwrap();
        let mut w = PdfWriter::with_stamp(&album, &dir, stamp);
        for p in &album.spreads {
            w.add_spread(p, &deux_pastilles()).unwrap();
        }
        let (flux, _) = ecrit_et_relit(w);
        for (page, c) in flux.iter().zip(Contour::TOUS) {
            let ordre = |m: &str| page.find(m).unwrap_or_else(|| panic!("{m} : {page}"));
            assert_eq!(page.matches(" Do").count(), 2, "{}", c.nom());
            assert!(page.matches(" c\n").count() >= 3, "{} : {page}", c.nom());
            assert!(ordre(" rg") < ordre("/Im0 Do"), "l'aplat passe dessous");
            let entre = &page[ordre("/Im0 Do")..ordre("/Im1 Do")];
            assert!(entre.contains("1 1 1 RG"), "le bord blanc : {entre}");
        }
        if let Ok(r) = std::process::Command::new("verapdf")
            .args(["-f", "2b", "--format", "text"])
            .arg(&f)
            .output()
        {
            let sortie = String::from_utf8_lossy(&r.stdout);
            assert!(sortie.starts_with("PASS"), "{sortie}");
        } else {
            eprintln!("saut : veraPDF absent, PDF/A-2b des contours non mesuré");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// C-s2 : **chaque disposition de la famille carnet** (les 70 retenues au
    /// banc), sur un album d'une planche chacune, passe PDF/A-2b. Sauté et
    /// annoncé sans veraPDF installé : le gate sur le Mac.
    #[test]
    fn la_famille_carnet_passe_pdf_a_2b() {
        use chrono::{Local, TimeZone};
        let Some(vera) = [
            "verapdf",
            "/opt/homebrew/bin/verapdf",
            "/usr/local/bin/verapdf",
        ]
        .into_iter()
        .find(|c| {
            std::process::Command::new(c)
                .arg("--version")
                .output()
                .is_ok_and(|o| o.status.success())
        }) else {
            eprintln!("saut : veraPDF absent, PDF/A-2b de la famille carnet non mesuré");
            return;
        };
        let dir =
            std::env::temp_dir().join(format!("booklibre-pdfa-famille-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut album = Album::new("Famille carnet", &dir, Size { w: 210.0, h: 210.0 });
        album.spreads = crate::gabarit::RETENUS_CARNET
            .iter()
            .map(|nom| {
                let n = crate::gabarit::spec(nom).unwrap().capacite;
                Spread {
                    template: (*nom).into(),
                    slots: (0..n)
                        .map(|i| Slot::new(format!("{i}.jpg"), [0.5, 0.5]))
                        .collect(),
                    ..Spread::vide()
                }
            })
            .collect();
        let assets: Vec<JpegAsset> = (0..4)
            .map(|i| solid_jpeg([40 + 50 * i as u8, 120, 200 - 40 * i as u8], 160, 120).unwrap())
            .collect();
        let stamp = Local.with_ymd_and_hms(2026, 11, 30, 11, 0, 0).unwrap();
        let mut w = PdfWriter::with_stamp(&album, &dir, stamp);
        for p in &album.spreads {
            w.add_spread(p, &assets[..p.slots.len()]).unwrap();
        }
        let f = dir.join("famille.pdf");
        w.save(&f).unwrap();
        let r = std::process::Command::new(vera)
            .args(["-f", "2b", "--format", "text"])
            .arg(&f)
            .output()
            .unwrap();
        let sortie = String::from_utf8_lossy(&r.stdout);
        assert!(sortie.starts_with("PASS"), "{sortie}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// La sonde mord : changer d'un point une couleur de fond, ou la face des
    /// titres, change l'empreinte.
    #[test]
    fn l_empreinte_d_un_theme_voit_un_point_de_couleur_et_la_face_des_titres() {
        let t = crate::theme::par_id("famille").unwrap().clone();
        let base = pdf_du_theme(&t);
        let mut fond = t.clone();
        fond.pages_fonds[0] = "#faf5eb".into(); // un point de bleu
        assert_ne!(
            pdf_du_theme(&fond),
            base,
            "un point de couleur ne se voit pas"
        );
        let mut titres = t.clone();
        titres.police_titres = Some("Cormorant Garamond".into());
        assert_ne!(
            pdf_du_theme(&titres),
            base,
            "la face des titres ne se voit pas"
        );
        let mut texte = t.clone();
        texte.police_texte = Some("Nunito".into());
        assert_ne!(
            pdf_du_theme(&texte),
            base,
            "la face du texte ne se voit pas"
        );
    }

    /// Un aplat de tête de flux : `q r g b rg x 0 w h re f Q`.
    #[derive(Debug, Clone, PartialEq)]
    struct Aplat {
        rgb: [f64; 3],
        x: f64,
        w: f64,
        h: f64,
    }

    /// Les aplats qui ouvrent un flux, dans l'ordre, et le reste du flux.
    fn aplats_de(flux: &str) -> (Vec<Aplat>, String) {
        let mut aplats = Vec::new();
        let mut reste = flux;
        while let Some((ligne, suite)) = reste.split_once('\n') {
            let t: Vec<&str> = ligne.split_whitespace().collect();
            if t.len() != 12 || t[0] != "q" || t[4] != "rg" || t[9] != "re" || t[10] != "f" {
                break;
            }
            let n = |i: usize| t[i].parse::<f64>().unwrap();
            assert_eq!(n(6), 0.0, "l'aplat part du bas de la feuille : {ligne}");
            aplats.push(Aplat {
                rgb: [n(1), n(2), n(3)],
                x: n(5),
                w: n(7),
                h: n(8),
            });
            reste = suite;
        }
        (aplats, reste.to_string())
    }

    /// Le pli de la planche et sa feuille, en points.
    fn feuille_en_points() -> (f64, f64, f64) {
        let g = geometry(&Album::new(
            "t",
            std::path::Path::new("."),
            Size { w: 210.0, h: 210.0 },
        ));
        (
            g.media_w / 2.0 * MM_TO_PT,
            g.media_w * MM_TO_PT,
            g.media_h * MM_TO_PT,
        )
    }

    fn avec_fonds(gauche: Option<&str>, droite: Option<&str>) -> Vec<String> {
        flux_de_planches(trois_planches(|i, p| {
            if i == 0 {
                p.fond_gauche = gauche.map(str::to_string);
                p.fond_droite = droite.map(str::to_string);
            }
        }))
        .0
    }

    /// Le fond de la page de gauche, seul : un aplat du bord gauche au pli,
    /// fond perdu compris en haut, en bas et à gauche, et **rien** à droite
    /// du pli. La règle est lue dans le fichier, pas dans l'arithmétique.
    #[test]
    fn un_fond_a_gauche_seul_s_arrete_au_pli() {
        let (pli, _, haut) = feuille_en_points();
        let flux = avec_fonds(Some("#1a1a1a"), None);
        let (aplats, _) = aplats_de(&flux[0]);
        assert_eq!(aplats.len(), 1, "{}", flux[0]);
        let a = &aplats[0];
        assert_eq!(a.rgb, [26.0 / 255.0; 3]);
        assert_eq!(a.x, 0.0, "il part du bord, fond perdu compris");
        assert!(
            (a.w - pli).abs() < 1e-3,
            "il s'arrête au pli : {} contre {pli}",
            a.w
        );
        assert!(a.h >= haut && a.h - haut < 0.02, "{} contre {haut}", a.h);
        // Les autres planches n'ont rien demandé.
        assert!(aplats_de(&flux[1]).0.is_empty() && aplats_de(&flux[2]).0.is_empty());
    }

    /// Le fond de la page de droite, seul : il part du pli, exactement, et
    /// court jusqu'au bord de la feuille, fond perdu compris.
    #[test]
    fn un_fond_a_droite_seul_part_du_pli() {
        let (pli, feuille, haut) = feuille_en_points();
        let flux = avec_fonds(None, Some("#f3ead8"));
        let (aplats, _) = aplats_de(&flux[0]);
        assert_eq!(aplats.len(), 1, "{}", flux[0]);
        let a = &aplats[0];
        assert!((a.x - pli).abs() < 1e-3, "{} contre le pli {pli}", a.x);
        let bord = a.x + a.w;
        assert!(
            bord >= feuille - 1e-3 && bord - feuille < 0.02,
            "{bord} contre {feuille}"
        );
        assert!(a.h >= haut && a.h - haut < 0.02);
    }

    /// Les deux pages, deux couleurs : deux aplats, chacun à sa page, qui se
    /// touchent au pli sans se recouvrir ni laisser de fente.
    #[test]
    fn deux_fonds_se_touchent_au_pli_sans_se_recouvrir() {
        let (pli, feuille, _) = feuille_en_points();
        let flux = avec_fonds(Some("#1a1a1a"), Some("#f3ead8"));
        let (aplats, _) = aplats_de(&flux[0]);
        assert_eq!(aplats.len(), 2, "{}", flux[0]);
        assert_eq!(aplats[0].rgb, [26.0 / 255.0; 3], "la gauche d'abord");
        assert_eq!(aplats[1].rgb, [243.0 / 255.0, 234.0 / 255.0, 216.0 / 255.0]);
        let (g, d) = (&aplats[0], &aplats[1]);
        assert_eq!(g.x, 0.0);
        assert!(
            (g.x + g.w - d.x).abs() < 1e-9,
            "même nombre des deux côtés du pli"
        );
        assert!((d.x - pli).abs() < 1e-3);
        assert!(d.x + d.w >= feuille - 1e-3);
    }

    /// Une valeur hors `#rrggbb` est ignorée : le flux est celui d'un album
    /// sans fond, à l'octet, et l'album s'exporte.
    #[test]
    fn un_fond_de_page_illisible_rend_la_planche_sans_fond() {
        let sans = flux_de_planches(trois_planches(|_, _| {})).0;
        for gate in ["terracotta", "#abc", "#12345g", ""] {
            let flux = avec_fonds(Some(gate), Some(gate));
            assert_eq!(flux, sans, "{gate:?}");
        }
    }

    /// Un fond clair ne change **rien d'autre** que l'aplat : l'encre par
    /// défaut tient 4,5:1 sur du crème, donc tout ce qui suit l'aplat est le
    /// flux d'un album sans fond, caractère pour caractère.
    #[test]
    fn apres_l_aplat_le_flux_est_celui_d_avant() {
        let sans = flux_de_planches(trois_planches(|_, _| {})).0;
        let avec = avec_fonds(Some("#f3ead8"), Some("#f3ead8"));
        let (aplats, reste) = aplats_de(&avec[0]);
        assert_eq!(aplats.len(), 2);
        assert_eq!(reste, sans[0]);
        assert_eq!(avec[1], sans[1]);
        assert_eq!(avec[2], sans[2]);
    }

    /// L'encre de chaque ligne de texte d'un flux, dans l'ordre : le triplet
    /// qui précède `rg` sur les lignes `BT … Tj ET`.
    fn encres_de(flux: &str) -> Vec<String> {
        flux.lines()
            .filter(|l| l.starts_with("BT"))
            .map(|l| {
                let t: Vec<&str> = l.split_whitespace().collect();
                let i = t.iter().position(|s| *s == "rg").unwrap();
                format!("{} {} {}", t[i - 3], t[i - 2], t[i - 1])
            })
            .collect()
    }

    fn encre(rgb: [f64; 3]) -> String {
        format!("{} {} {}", rgb[0], rgb[1], rgb[2])
    }

    /// Une planche à un bloc libre de chaque côté du pli, sans couleur, et un
    /// ornement à gauche (sans couleur non plus).
    fn planche_de_blocs(couleur_gauche: Option<&str>) -> Spread {
        let mut gauche = bloc_libre(0.0);
        gauche.couleur = couleur_gauche.map(str::to_string);
        let mut droite = bloc_libre(0.0);
        droite.x = 250.0;
        Spread {
            objets: vec![gauche, droite],
            ..Spread::vide()
        }
    }

    /// **Sur un fond noir, l'encre par défaut est lisible.** Le gris de
    /// légende, l'encre de texte et le noir d'un ornement cèdent au blanc
    /// papier ; une couleur que l'utilisateur a choisie ne bouge jamais, et
    /// la page voisine, sans fond, garde son encre d'avant.
    #[test]
    fn sur_un_fond_noir_l_encre_par_defaut_est_lisible() {
        let papier = encre(crate::cover::PAPER);
        // Page de gauche noire : le bloc de gauche passe au papier, celui de
        // droite (fond blanc) garde son encre.
        let mut p = planche_de_blocs(None);
        p.fond_gauche = Some("#000000".into());
        let (flux, _) = flux_de_planches(vec![p]);
        assert_eq!(encres_de(&flux[0]), [papier.clone(), encre(TEXT_INK)]);

        // Une couleur choisie n'est jamais changée, même illisible.
        let mut p = planche_de_blocs(Some("#202020"));
        p.fond_gauche = Some("#000000".into());
        let (flux, _) = flux_de_planches(vec![p]);
        let choisie = encre(crate::couleur::parse("#202020").unwrap());
        assert_eq!(encres_de(&flux[0]), [choisie, encre(TEXT_INK)]);

        // Les deux pages noires : tout est au papier.
        let mut p = planche_de_blocs(None);
        p.fond_gauche = Some("#000000".into());
        p.fond_droite = Some("#000000".into());
        let (flux, _) = flux_de_planches(vec![p]);
        assert_eq!(encres_de(&flux[0]), [papier.clone(), papier.clone()]);

        // Les légendes d'une planche photo, et son texte : même règle.
        let (flux, _) = flux_de_planches(trois_planches(|_, p| {
            p.fond_gauche = Some("#000000".into());
            p.fond_droite = Some("#000000".into());
        }));
        for (i, f) in flux.iter().enumerate() {
            let encres = encres_de(f);
            assert!(!encres.is_empty());
            assert!(
                encres.iter().all(|e| *e == papier),
                "planche {i} : {encres:?}"
            );
        }
    }

    /// L'ornement sans couleur est noir : sur du noir il passe au papier, sur
    /// du crème il reste noir.
    #[test]
    fn un_ornement_par_defaut_suit_le_fond() {
        let flux_de = |fond: Option<&str>| {
            let mut p = Spread {
                objets: vec![ornement_libre(0.0)],
                ..Spread::vide()
            };
            p.fond_gauche = fond.map(str::to_string);
            flux_de_planches(vec![p]).0.remove(0)
        };
        let papier = encre(crate::cover::PAPER);
        assert!(flux_de(Some("#000000")).contains(&format!("{papier} rg")));
        assert!(flux_de(Some("#f3ead8")).contains("0 0 0 rg"));
        assert!(flux_de(None).contains("0 0 0 rg"));
    }

    /// Une imposition page par page : chaque page porte son aplat, sur toute
    /// sa feuille, et son encre suit son fond.
    #[test]
    fn en_pages_simples_chaque_page_porte_son_aplat_et_son_encre() {
        use crate::imposition::{page_simple, Cote};
        let mut album = Album::new("t", std::path::Path::new("."), Size { w: 210.0, h: 210.0 });
        let mut p = planche_de_blocs(None);
        p.fond_gauche = Some("#000000".into());
        p.fond_droite = Some("#f3ead8".into());
        album.spreads.push(p);
        let stamp =
            chrono::TimeZone::with_ymd_and_hms(&chrono::Local, 2026, 11, 29, 11, 0, 0).unwrap();
        let mut w = PdfWriter::with_stamp(&album, std::path::Path::new("."), stamp);
        let cp = crate::printer::PrinterProfile::par_id("prodigi").unwrap();
        for cote in [Cote::Gauche, Cote::Droite] {
            w.add_page_simple(&album, &album.spreads[0], &[], cote, cp)
                .unwrap();
        }
        let (flux, _) = ecrit_et_relit(w);
        let f = page_simple(&album, Cote::Gauche);
        let (feuille, haut) = (f.media_w * MM_TO_PT, f.media_h * MM_TO_PT);
        for (i, (rgb, encre_attendue)) in [
            ([0.0; 3], encre(crate::cover::PAPER)),
            (
                [243.0 / 255.0, 234.0 / 255.0, 216.0 / 255.0],
                encre(TEXT_INK),
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let (aplats, reste) = aplats_de(&flux[i]);
            assert_eq!(aplats.len(), 1, "page {i} : {}", flux[i]);
            let a = &aplats[0];
            assert_eq!(a.rgb, rgb);
            assert_eq!(a.x, 0.0, "toute la feuille");
            assert!(
                a.w >= feuille && a.w - feuille < 0.02,
                "{} contre {feuille}",
                a.w
            );
            assert!(a.h >= haut && a.h - haut < 0.02);
            assert_eq!(encres_de(&reste), [encre_attendue], "page {i}");
        }
    }

    const EMPREINTE_FLUX_SANS_FOND: [u8; 16] = [
        49, 152, 148, 203, 118, 252, 247, 71, 184, 72, 95, 81, 68, 179, 247, 224,
    ];
    const TAILLE_SANS_FOND: usize = 215_842;

    /// The content stream of a spread that carries one free object, so a test
    /// can read what the emitter actually wrote.
    fn flux_avec_objet(objet: crate::model::Objet) -> String {
        let mut album = Album::new("t", std::path::Path::new("."), Size { w: 210.0, h: 210.0 });
        album.spreads.push(Spread {
            template: "texte".into(),
            slots: vec![],
            caption: None,
            text: None,
            edited: false,
            locked: false,
            fond_gauche: None,
            fond_droite: None,
            objets: vec![objet],
        });
        let mut w = PdfWriter::new(&album, std::path::Path::new("."));
        w.add_spread(&album.spreads[0], &[]).unwrap();
        let path = std::env::temp_dir().join(format!(
            "booklibre-libre-{}-{:?}.pdf",
            std::process::id(),
            std::thread::current().id()
        ));
        w.save(&path).unwrap();
        let doc = Document::load(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        let pages: Vec<_> = doc.get_pages().values().copied().collect();
        let contents = doc
            .get_dictionary(pages[0])
            .unwrap()
            .get(b"Contents")
            .unwrap()
            .as_reference()
            .unwrap();
        String::from_utf8_lossy(&flux(&doc, contents)).into_owned()
    }

    // --- la carte (P-s5) ---------------------------------------------------------

    /// Un voyage de trois étapes, écrit dans un dossier neuf : `voyage.json`
    /// à côté de photos que personne n'a besoin de voir.
    fn dossier_de_voyage(nom: &str) -> std::path::PathBuf {
        use crate::voyage::{Etape, Lieu, Provenance, Voyage, VERSION};
        let dir =
            std::env::temp_dir().join(format!("booklibre-pdf-carte-{nom}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let etapes = [
            ("Paris", 48.86, 2.35),
            ("Lyon", 45.76, 4.84),
            ("Marseille", 43.30, 5.37),
        ]
        .into_iter()
        .enumerate()
        .map(|(i, (n, lat, lon))| Etape {
            nom: n.into(),
            recit: None,
            debut: chrono::DateTime::parse_from_rfc3339(&format!("2025-06-{:02}T12:00:00Z", i + 1))
                .unwrap()
                .with_timezone(&chrono::Utc),
            fin: None,
            fuseau: "UTC".into(),
            lieu: Lieu {
                lat,
                lon,
                localite: None,
                pays: None,
                code_pays: Some("FR".into()),
            },
            meteo: None,
            photos: vec![],
        })
        .collect();
        let v = Voyage {
            version: VERSION,
            titre: "t".into(),
            resume: None,
            debut: None,
            fin: None,
            fuseau: None,
            distance_km: None,
            pays: vec![],
            etapes,
            segments: vec![],
            trace: vec![],
            videos_ignorees: 0,
            couverture: None,
            provenance: Provenance {
                source: "test".into(),
                reference: None,
                format: None,
            },
        };
        crate::voyage::ecrire(&dir, &v).unwrap();
        dir
    }

    fn carte_libre(angle: f64, fin: usize) -> crate::model::Objet {
        crate::model::Objet {
            couleur: None,
            police: None,
            x: 20.0,
            y: 40.0,
            w: 120.0,
            h: 80.0,
            angle,
            contenu: crate::model::Contenu::carte_de_voyage(0, fin),
        }
    }

    /// La planche d'une carte seule, écrite en PDF depuis `racine` : le flux du
    /// contenu, la MediaBox, et le PDF lui-même.
    fn pdf_de_carte(
        racine: &std::path::Path,
        objet: crate::model::Objet,
    ) -> (String, Vec<f64>, Vec<u8>) {
        let mut album = Album::new("t", racine, Size { w: 210.0, h: 210.0 });
        album.spreads.push(Spread {
            template: "vide".into(),
            slots: vec![],
            caption: None,
            text: None,
            edited: false,
            locked: false,
            fond_gauche: None,
            fond_droite: None,
            objets: vec![objet],
        });
        let stamp =
            chrono::TimeZone::with_ymd_and_hms(&chrono::Local, 2026, 11, 14, 12, 0, 0).unwrap();
        let mut w = PdfWriter::with_stamp(&album, std::path::Path::new("."), stamp);
        w.add_spread(&album.spreads[0], &[]).unwrap();
        let path = std::env::temp_dir().join(format!(
            "booklibre-carte-{}-{:?}.pdf",
            std::process::id(),
            std::thread::current().id()
        ));
        w.save(&path).unwrap();
        let octets = std::fs::read(&path).unwrap();
        let doc = Document::load(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        let page = doc.get_pages().values().copied().next().unwrap();
        let media: Vec<f64> = doc
            .get_dictionary(page)
            .unwrap()
            .get(b"MediaBox")
            .unwrap()
            .as_array()
            .unwrap()
            .iter()
            .map(|v| {
                v.as_float()
                    .map(f64::from)
                    .or_else(|_| v.as_i64().map(|i| i as f64))
                    .unwrap()
            })
            .collect();
        let contents = doc
            .get_dictionary(page)
            .unwrap()
            .get(b"Contents")
            .unwrap()
            .as_reference()
            .unwrap();
        (
            String::from_utf8_lossy(&flux(&doc, contents)).into_owned(),
            media,
            octets,
        )
    }

    /// Les opérateurs qui déposent de l'encre : un remplissage, un trait, les
    /// deux. C'est la mesure que ce test peut faire sans rasteriser ; la
    /// rasterisation est `scripts/carte-encre.py`, dans le gate.
    fn operateurs_d_encre(flux: &str) -> usize {
        flux.lines()
            .filter(|l| matches!(l.trim(), "f" | "f*" | "S" | "B" | "B*"))
            .count()
    }

    /// **L'encre se mesure, et distingue une carte d'une carte vide.** Le même
    /// objet, les mêmes cotes : avec son voyage à côté, des centaines de
    /// remplissages et de traits ; sans voyage, la page est blanche et la
    /// MediaBox identique. Un test qui ne regarderait que les cotes passerait
    /// sur les deux, c'est la leçon de la planche blanche du 21/09.
    #[test]
    fn une_carte_depose_de_l_encre_et_une_carte_vide_aucune_aux_memes_cotes() {
        let dir = dossier_de_voyage("encre");
        let (avec, media_avec, _) = pdf_de_carte(&dir, carte_libre(0.0, 3));
        let (sans, media_sans, _) = pdf_de_carte(&dir.join("absent"), carte_libre(0.0, 3));
        assert_eq!(media_avec, media_sans, "les cotes sont les mêmes");
        assert!(
            operateurs_d_encre(&avec) > 10,
            "une carte peint :\n{}",
            &avec[..avec.len().min(600)]
        );
        assert_eq!(
            operateurs_d_encre(&sans),
            0,
            "une carte vide ne peint rien :\n{sans}"
        );
        // Une plage que le voyage n'a pas : vide aussi.
        let (hors, _, _) = pdf_de_carte(&dir, carte_libre(0.0, 0));
        assert_eq!(operateurs_d_encre(&hors), 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Le trait, le pointillé et la découpe sont dans le flux : épaisseur et
    /// tiret du dessin, mis à l'échelle de la boîte par la matrice de pose, et
    /// un cadre de découpe `W n` avant la première forme. Le pointillé ne sert
    /// qu'au vol : sans vol, aucun `d` à tirets.
    #[test]
    fn la_carte_trace_pointille_et_decoupe() {
        let dir = dossier_de_voyage("trait");
        let (flux, _, _) = pdf_de_carte(&dir, carte_libre(0.0, 3));
        let decoupe = flux
            .find("re W n")
            .expect("la carte est découpée à sa boîte");
        assert!(
            flux.find(" m\n").unwrap() > decoupe,
            "la découpe précède la première forme"
        );
        assert!(
            flux.contains(" RG\n") && flux.contains(" w\n"),
            "des traits colorés, d'une épaisseur"
        );
        assert!(flux.contains("[] 0 d"), "les traits pleins le disent");
        assert!(flux.contains(" rg\n"), "des remplissages");
        // Paris-Lyon-Marseille, un jour chacun : du sol, aucun vol, aucun tiret.
        assert!(
            !flux
                .lines()
                .any(|l| l.starts_with('[') && !l.starts_with("[]")),
            "pas de pointillé sans vol"
        );
        // Le contour de la terre : `B`, pas `f`, c'est ce qui recolle les moitiés.
        assert!(
            flux.lines().any(|l| l == "B"),
            "la terre se remplit et se contourne"
        );
        let (q, qq) = (
            flux.lines().filter(|l| *l == "q").count(),
            flux.lines().filter(|l| *l == "Q").count(),
        );
        assert_eq!(q, qq, "q/Q équilibrés");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Un vol se pointille : le tiret est celui du calque, en millimètres du
    /// dessin.
    #[test]
    fn un_vol_porte_son_pointille() {
        let dir = dossier_de_voyage("vol");
        // Même voyage, mais Marseille devient Tokyo : un jour pour 9 700 km.
        let mut v = crate::voyage::lire(&dir).unwrap();
        v.etapes[2].lieu = crate::voyage::Lieu {
            lat: 35.68,
            lon: 139.69,
            localite: None,
            pays: None,
            code_pays: None,
        };
        crate::voyage::ecrire(&dir, &v).unwrap();
        let (flux, _, _) = pdf_de_carte(&dir, carte_libre(0.0, 3));
        assert!(
            flux.lines().any(|l| l.starts_with("[1.2000 0.9000] 0 d")),
            "le vol est pointillé :\n{}",
            flux.lines()
                .filter(|l| l.ends_with(" d"))
                .collect::<Vec<_>>()
                .join("\n")
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Écrit dans `BOOKLIBRE_CARTE_PDF` le PDF d'une carte du Pacifique (la
    /// couture du monde tombe sur l'Afrique et l'Europe : la terre y est coupée
    /// en deux moitiés qui se touchent), pour le lire dans un vrai lecteur :
    /// `pdftoppm`, pas notre moteur. Les PNG sont l'affaire de l'œil.
    #[test]
    #[ignore = "écrit un PDF pour le lecteur : BOOKLIBRE_CARTE_PDF=<dossier>"]
    fn le_pdf_du_pacifique_pour_le_lecteur() {
        let Ok(sortie) = std::env::var("BOOKLIBRE_CARTE_PDF") else {
            return;
        };
        let dir = dossier_de_voyage("pacifique");
        let mut v = crate::voyage::lire(&dir).unwrap();
        for (e, (lat, lon)) in
            v.etapes
                .iter_mut()
                .zip([(34.05, -118.24), (-17.80, 177.42), (-36.85, 174.76)])
        {
            e.lieu = crate::voyage::Lieu {
                lat,
                lon,
                localite: None,
                pays: None,
                code_pays: None,
            };
        }
        crate::voyage::ecrire(&dir, &v).unwrap();
        let obj = crate::model::Objet {
            x: 6.0,
            y: 8.0,
            w: 400.0,
            h: 400.0 / 2.0,
            ..carte_libre(0.0, 3)
        };
        let (_, _, octets) = pdf_de_carte(&dir, obj);
        std::fs::create_dir_all(&sortie).unwrap();
        std::fs::write(std::path::Path::new(&sortie).join("pacifique.pdf"), octets).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Une carte tournée pose **la même matrice** qu'un bloc et qu'un ornement
    /// au même angle (`coefficients_rotation`), puis la découpe : la boîte
    /// tourne, et ce qui la déborde est coupé avec elle.
    #[test]
    fn une_carte_tournee_pose_la_meme_matrice_qu_un_ornement() {
        const ANGLE: f64 = 23.0;
        let dir = dossier_de_voyage("tourne");
        let (flux, _, _) = pdf_de_carte(&dir, carte_libre(ANGLE, 3));
        let coef = coefficients_rotation(ANGLE);
        let rot = flux.find(&format!("{coef} ")).expect("la carte tourne");
        assert!(
            rot < flux.find("re W n").unwrap(),
            "elle tourne avant de se découper"
        );
        // Droite, aucune matrice de rotation.
        let (droite, _, _) = pdf_de_carte(&dir, carte_libre(0.0, 3));
        assert!(!droite.contains(&coef));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Le même album, deux écritures : le même fichier, octet pour octet.
    #[test]
    fn une_carte_s_exporte_deterministe() {
        let dir = dossier_de_voyage("determinisme");
        let a = pdf_de_carte(&dir, carte_libre(11.0, 3)).2;
        let b = pdf_de_carte(&dir, carte_libre(11.0, 3)).2;
        assert_eq!(a, b);
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn bloc_libre(angle: f64) -> crate::model::Objet {
        crate::model::Objet {
            couleur: None,
            police: None,
            x: 40.0,
            y: 60.0,
            w: 80.0,
            h: 30.0,
            angle,
            contenu: crate::model::Contenu::Texte {
                texte: "un bloc".into(),
                taille_pt: 12.0,
                interligne_mm: Some(6.0),
                alignement: crate::model::Alignement::Gauche,
                chapitre: false,
            },
        }
    }

    /// Decision 4 of the 6.2 prompt, read back out of the file. An upright
    /// block places its lines with `Td` — the operator every album has always
    /// been written with, which is why no existing PDF moved — and a turned
    /// one with `Tm`, the *text* matrix rather than the graphics one, so
    /// nothing outside the `BT`/`ET` pair is disturbed and there is no `q`/`Q`
    /// to balance.
    #[test]
    fn un_bloc_droit_garde_td_un_bloc_tourne_passe_a_tm() {
        let droit = flux_avec_objet(bloc_libre(0.0));
        assert!(
            droit.contains(" Td "),
            "un bloc droit doit rester en Td :\n{droit}"
        );
        assert!(
            !droit.contains(" Tm "),
            "un bloc droit n'écrit pas de matrice"
        );

        let tourne = flux_avec_objet(bloc_libre(30.0));
        assert!(
            tourne.contains(" Tm "),
            "un bloc tourné doit poser sa matrice :\n{tourne}"
        );
        assert!(
            !tourne.contains(" Td "),
            "et ne pas garder le placement droit"
        );
        // The matrix is the rotation, not decoration: cos 30° = 0.86603,
        // sin 30° = 0.5, and the anti-diagonal carries the sign.
        assert!(
            tourne.contains("0.86603 0.50000 -0.50000 0.86603"),
            "matrice inattendue :\n{tourne}"
        );
        // And the probe bites: the two files are not the same file.
        assert_ne!(droit, tourne);
    }

    fn ornement_libre(angle: f64) -> crate::model::Objet {
        crate::model::Objet {
            couleur: None,
            police: None,
            x: 40.0,
            y: 60.0,
            w: 80.0,
            h: 30.0,
            angle,
            contenu: crate::model::Contenu::Ornement {
                pack: crate::ornement::PACK_INTERNE.into(),
                id: "filet-losange".into(),
            },
        }
    }

    /// **Une seule rotation dans le projet.** Un bloc tourne par la matrice de
    /// texte, un ornement par celle du graphique — deux opérateurs, et les
    /// mêmes quatre coefficients. Si les deux divergent un jour, c'est que
    /// quelqu'un a réécrit la rotation à côté, et c'est ce test qui le dit.
    #[test]
    fn un_ornement_tourne_pose_la_meme_matrice_qu_un_bloc_tourne() {
        const ANGLE: f64 = -46.0;
        let bloc = flux_avec_objet(bloc_libre(ANGLE));
        let orn = flux_avec_objet(ornement_libre(ANGLE));
        let coef = coefficients_rotation(ANGLE);
        assert_eq!(coef, "0.69466 -0.71934 0.71934 0.69466", "cos/sin de -46°");
        assert!(bloc.contains(&format!("{coef} ")), "le bloc :\n{bloc}");
        assert!(orn.contains(&format!("{coef} ")), "l'ornement :\n{orn}");
        // Le bloc pose sa matrice en `Tm`, l'ornement en `cm` : c'est la
        // seule chose qui les sépare, et l'assertion le dit plutôt que de
        // laisser croire que les deux flux sont interchangeables.
        assert!(bloc.contains(" Tm ") && !bloc.contains(" cm"));
        assert!(orn.contains(" cm") && !orn.contains(" Tm "));
    }

    /// Un ornement droit n'écrit **qu'une** matrice, celle du placement : la
    /// rotation ne s'invite pas à zéro degré, exactement comme `Td` reste `Td`
    /// pour un bloc droit.
    #[test]
    fn un_ornement_droit_ne_pose_que_sa_matrice_de_placement() {
        let flux = flux_avec_objet(ornement_libre(0.0));
        assert_eq!(
            flux.matches(" cm").count(),
            1,
            "une seule matrice :\n{flux}"
        );
        // Le `viewBox` du losange est 100 x 5 et la boîte 80 x 30 mm : le
        // dessin est bien mis à l'échelle des deux côtés, et le `y` du SVG
        // descend là où celui de la page monte, d'où l'échelle négative.
        assert!(
            flux.contains("2.26772 0 0 -17.00787"),
            "échelle inattendue :\n{flux}"
        );
        assert!(flux.contains("0 0 0 rg"), "un ornement est noir :\n{flux}");
        assert!(flux.contains("\nf\n"), "et rempli :\n{flux}");
    }

    /// **L'encre d'un ornement tombe dans sa boîte**, parce que sa boîte est
    /// son encre : le `viewBox` s'y étale exactement, coin à coin. C'est
    /// l'invariant sur lequel reposent le prévol et le pli, qui ne mesurent
    /// jamais que le rectangle.
    #[test]
    fn l_encre_d_un_ornement_tient_dans_sa_boite() {
        let flux = flux_avec_objet(ornement_libre(0.0));
        let dessin = &crate::ornement::par_id("filet-losange").unwrap().dessin;
        let [minx, miny, vw, vh] = dessin.viewbox;
        // Les points du flux sont en unités de `viewBox` ; on refait le
        // chemin inverse à la main, sans réutiliser le code de l'émetteur.
        let m: Vec<f64> = flux
            .lines()
            .find(|l| l.ends_with(" cm"))
            .unwrap()
            .split_whitespace()
            .take(6)
            .map(|n| n.parse().unwrap())
            .collect();
        let boite = Rect {
            x: 40.0,
            y: 60.0,
            w: 80.0,
            h: 30.0,
        };
        for (vx, vy) in [(minx, miny), (minx + vw, miny + vh)] {
            let x = (m[0] * vx + m[2] * vy + m[4]) / MM_TO_PT;
            let y = (m[1] * vx + m[3] * vy + m[5]) / MM_TO_PT;
            assert!(
                x >= boite.x - 0.01 && x <= boite.x + boite.w + 0.01,
                "x = {x} hors de la boîte"
            );
            assert!(
                y >= boite.y - 0.01 && y <= boite.y + boite.h + 0.01,
                "y = {y} hors de la boîte"
            );
        }
    }

    /// Un identifiant qu'aucun pack ne connaît ne dessine rien et ne fait rien
    /// échouer : un `album.json` se répare à la main, donc cet état est
    /// atteignable, et **jamais un échec silencieux à l'export** ne veut pas
    /// dire « jamais un export qui échoue pour une faute de frappe ».
    #[test]
    fn un_ornement_inconnu_ne_casse_pas_l_export() {
        let mut o = ornement_libre(0.0);
        o.contenu = crate::model::Contenu::Ornement {
            pack: "colophon".into(),
            id: "celui-la-n-existe-pas".into(),
        };
        assert!(flux_avec_objet(o).trim().is_empty());
    }

    fn sticker_libre(id: &str, angle: f64) -> crate::model::Objet {
        crate::model::Objet {
            couleur: None,
            police: None,
            x: 40.0,
            y: 60.0,
            w: 50.0,
            h: 60.0,
            angle,
            contenu: crate::model::Contenu::Sticker {
                pack: crate::sticker::PACK_DE_TEST.into(),
                id: id.into(),
            },
        }
    }

    /// **Un sticker peint chaque chemin dans sa couleur**, en `r g b rg`, et
    /// ne ré-écrit la couleur que quand elle change. Le palmier : marron,
    /// marron foncé, vert, marron foncé — quatre changements. Jamais `g` :
    /// DeviceGray mettrait un second espace devant veraPDF.
    #[test]
    fn un_sticker_peint_chaque_chemin_dans_sa_couleur_en_rg() {
        let flux = flux_avec_objet(sticker_libre("palmier", 0.0));
        let rg: Vec<&str> = flux.lines().filter(|l| l.ends_with(" rg")).collect();
        assert_eq!(
            rg,
            [
                "0.6039 0.4196 0.2706 rg",
                "0.4196 0.2902 0.1843 rg",
                "0.3529 0.6431 0.4118 rg",
                "0.4196 0.2902 0.1843 rg",
            ],
            "{flux}"
        );
        assert_eq!(
            flux.matches("\nf\n").count(),
            4,
            "un remplissage par chemin"
        );
        assert!(
            flux.lines().all(|l| !l.ends_with(" g")),
            "jamais DeviceGray :\n{flux}"
        );
        assert!(flux.trim_end().ends_with('Q'), "q ... Q équilibrés");
        assert_eq!(flux.matches("q\n").count(), flux.matches("Q\n").count());
    }

    /// **La couleur de l'objet ne s'applique jamais à un sticker** (S-s0,
    /// décision 5) : un fichier qui en porte une, écrit à la main, rend le
    /// même flux que sans. Un cœur rouge teinté en vert n'est plus un cœur.
    #[test]
    fn la_couleur_de_l_objet_ne_repeint_pas_un_sticker() {
        let sans = flux_avec_objet(sticker_libre("coeur", 0.0));
        let mut o = sticker_libre("coeur", 0.0);
        o.couleur = Some("#00ff00".into());
        let avec = flux_avec_objet(o);
        assert_eq!(sans, avec);
        assert!(!avec.contains("0 1 0 rg"));
    }

    /// Même rotation que le bloc et l'ornement (`coefficients_rotation`), et
    /// à zéro degré **une seule** matrice, celle du placement.
    #[test]
    fn un_sticker_pose_la_meme_matrice_qu_un_ornement() {
        const ANGLE: f64 = -46.0;
        let coef = coefficients_rotation(ANGLE);
        let tourne = flux_avec_objet(sticker_libre("coeur", ANGLE));
        assert!(tourne.contains(&format!("{coef} ")), "{tourne}");
        assert_eq!(tourne.matches(" cm").count(), 2);
        let droit = flux_avec_objet(sticker_libre("coeur", 0.0));
        assert_eq!(droit.matches(" cm").count(), 1, "{droit}");
    }

    /// **L'encre d'un sticker tombe dans sa boîte** : le `viewBox` s'étale
    /// exactement, coin à coin, comme celui d'un ornement.
    #[test]
    fn l_encre_d_un_sticker_tient_dans_sa_boite() {
        let flux = flux_avec_objet(sticker_libre("coeur", 0.0));
        let dessin = &crate::sticker::par_id("test", "coeur").unwrap().dessin;
        let [minx, miny, vw, vh] = dessin.viewbox;
        let m: Vec<f64> = flux
            .lines()
            .find(|l| l.ends_with(" cm"))
            .unwrap()
            .split_whitespace()
            .take(6)
            .map(|n| n.parse().unwrap())
            .collect();
        let (bx, by, bw, bh) = (40.0, 60.0, 50.0, 60.0);
        for (vx, vy) in [(minx, miny), (minx + vw, miny + vh)] {
            let x = (m[0] * vx + m[2] * vy + m[4]) / MM_TO_PT;
            let y = (m[1] * vx + m[3] * vy + m[5]) / MM_TO_PT;
            assert!(x >= bx - 0.01 && x <= bx + bw + 0.01, "x = {x}");
            assert!(y >= by - 0.01 && y <= by + bh + 0.01, "y = {y}");
        }
    }

    /// Un sticker qu'aucun pack ne porte — identifiant faux, ou pack faux —
    /// ne dessine rien et **ne fait rien échouer** (un `album.json` se répare à
    /// la main) : le rendu est vide. Mais ce silence-là ne doit pas atteindre
    /// le papier : **le prévol le dit, et il bloque** (`sticker_inconnu`), pour
    /// les deux formes de l'inconnu.
    #[test]
    fn un_sticker_inconnu_ne_casse_pas_l_export_et_le_previol_le_dit() {
        let inconnus = [
            sticker_libre("celui-la-n-existe-pas", 0.0),
            crate::model::Objet {
                contenu: crate::model::Contenu::Sticker {
                    pack: "un-autre-pack".into(),
                    id: "coeur".into(),
                },
                ..sticker_libre("coeur", 0.0)
            },
        ];
        for o in inconnus {
            // Le rendu ne plante pas et n'écrit rien.
            assert!(flux_avec_objet(o.clone()).trim().is_empty());

            // Le prévol, lui, le signale, sur la planche où il est posé.
            let mut album = Album::new("t", std::path::Path::new("."), Size { w: 210.0, h: 210.0 });
            album.spreads.push(Spread {
                objets: vec![o],
                ..Spread::vide()
            });
            let r = crate::prevol::check(
                &album,
                crate::printer::PrinterProfile::par_id("generique").unwrap(),
                &std::collections::HashMap::new(),
                &crate::prevol::FichiersPoses::default(),
            );
            let d: Vec<_> = r
                .defauts
                .iter()
                .filter(|d| d.regle == "sticker_inconnu")
                .collect();
            assert_eq!(d.len(), 1, "{:?}", r.defauts);
            assert!(d[0].bloquant);
            assert_eq!(d[0].planche, Some(1));
        }
    }

    /// A free object reaches the page. Stated on its own because the byte
    /// identity test next door proves the *absence* of a change, and a pair
    /// of tests where one proves nothing moved is worth little without the
    /// other proving something can.
    #[test]
    fn un_objet_libre_atteint_la_page() {
        let sans = {
            let mut album = Album::new("t", std::path::Path::new("."), Size { w: 210.0, h: 210.0 });
            album.spreads.push(Spread {
                template: "texte".into(),
                slots: vec![],
                caption: None,
                text: None,
                edited: false,
                locked: false,
                fond_gauche: None,
                fond_droite: None,
                objets: vec![],
            });
            let mut w = PdfWriter::new(&album, std::path::Path::new("."));
            w.add_spread(&album.spreads[0], &[]).unwrap();
            let path = std::env::temp_dir().join(format!(
                "booklibre-sans-{}-{:?}.pdf",
                std::process::id(),
                std::thread::current().id()
            ));
            w.save(&path).unwrap();
            let doc = Document::load(&path).unwrap();
            let _ = std::fs::remove_file(&path);
            let pages: Vec<_> = doc.get_pages().values().copied().collect();
            let c = doc
                .get_dictionary(pages[0])
                .unwrap()
                .get(b"Contents")
                .unwrap()
                .as_reference()
                .unwrap();
            String::from_utf8_lossy(&flux(&doc, c)).into_owned()
        };
        assert!(
            sans.trim().is_empty(),
            "une planche vide ne dessine rien : {sans:?}"
        );
        assert!(!flux_avec_objet(bloc_libre(0.0)).trim().is_empty());
    }

    /// Un album dans `dir`, une planche portant `objets`, écrit et relu.
    fn ecrit_objets(dir: &std::path::Path, objets: Vec<crate::model::Objet>) -> Document {
        let mut album = Album::new("t", std::path::Path::new("."), Size { w: 210.0, h: 210.0 });
        album.spreads.push(Spread {
            template: "texte".into(),
            slots: vec![],
            caption: None,
            text: None,
            edited: false,
            locked: false,
            fond_gauche: None,
            fond_droite: None,
            objets,
        });
        let mut w = PdfWriter::new(&album, dir);
        w.add_spread(&album.spreads[0], &[]).unwrap();
        let path = dir.join("objets.pdf");
        w.save(&path).unwrap();
        let doc = Document::load(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        doc
    }

    /// Les noms `/Fk` que la première page déclare, dans l'ordre.
    fn ressources_de_police(doc: &Document) -> Vec<String> {
        let (_, page_id) = doc.get_pages().into_iter().next().expect("une page");
        let resources = doc
            .get_page_resources(page_id)
            .unwrap()
            .0
            .expect("des ressources");
        let fonts = resources.get(b"Font").unwrap().as_dict().unwrap();
        fonts
            .iter()
            .map(|(k, _)| String::from_utf8_lossy(k).into_owned())
            .collect()
    }

    /// Les `FontFile2` du document, par leur nom de base.
    fn faces_embarquees(doc: &Document) -> Vec<String> {
        let mut out: Vec<String> = doc
            .objects
            .values()
            .filter_map(|o| o.as_dict().ok())
            .filter(|d| d.get(b"FontFile2").is_ok())
            .map(|d| nom(d.get(b"FontName").unwrap()).to_string())
            .collect();
        out.sort();
        out
    }

    fn dossier_objets(nom: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("booklibre-{nom}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// **Preuve inversée de la couleur.** Un bloc coloré dans la police du
    /// livre ne change que son `rg` : même flux au caractère près ailleurs,
    /// aucune `/F2`, une seule face embarquée. Et la sonde mord : la couleur
    /// se lit bien dans le flux.
    #[test]
    fn un_bloc_colore_ne_change_que_son_rg() {
        let dir = dossier_objets("colore");
        let noir = flux_avec_objet(bloc_libre(0.0));
        let colore = crate::model::Objet {
            couleur: Some("#ff0000".into()),
            ..bloc_libre(0.0)
        };
        let rouge = flux_avec_objet(colore.clone());
        let [r, g, b] = TEXT_INK;
        assert!(
            noir.contains(&format!(" Tf {r} {g} {b} rg ")),
            "l'encre du livre par défaut :\n{noir}"
        );
        assert!(
            rouge.contains(" Tf 1 0 0 rg "),
            "la couleur de l'objet :\n{rouge}"
        );
        assert_eq!(
            noir.replace(&format!("{r} {g} {b} rg"), "1 0 0 rg"),
            rouge,
            "rien d'autre ne bouge"
        );

        let doc = ecrit_objets(&dir, vec![colore]);
        assert_eq!(ressources_de_police(&doc), ["F1"]);
        assert_eq!(faces_embarquees(&doc), [font::FONT_NAME]);

        // Une couleur gâtée à la main retombe sur l'encre du livre.
        let gatee = crate::model::Objet {
            couleur: Some("rouge".into()),
            ..bloc_libre(0.0)
        };
        assert_eq!(flux_avec_objet(gatee), noir);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Un ornement prend la couleur de son objet, en `r g b rg` comme le noir
    /// qu'il avait : jamais `g`, le document ne déclare qu'un espace.
    #[test]
    fn un_ornement_prend_la_couleur_de_son_objet() {
        let o = crate::model::Objet {
            couleur: Some("#336699".into()),
            ..ornement_libre(0.0)
        };
        let flux = flux_avec_objet(o);
        let [r, g, b] = crate::couleur::parse("#336699").unwrap();
        assert!(flux.contains(&format!("\n{r} {g} {b} rg\n")), "{flux}");
        assert!(!flux.contains("0 0 0 rg"), "{flux}");
        assert!(!flux.contains(" g\n"), "jamais DeviceGray : {flux}");
    }

    /// Un bloc qui porte sa police la fait entrer dans le fichier : `/F2`
    /// sur la page, dans le flux, et un second `FontFile2` à son nom. Deux
    /// blocs dans la même face la partagent, il n'y a pas de `/F3` ; le texte
    /// du livre, lui, reste en `/F1`.
    #[test]
    fn un_bloc_dans_sa_police_ajoute_une_face_au_fichier() {
        let dir = dossier_objets("deux-faces");
        let nom = "objet-BooklibreTest-Regular.ttf";
        std::fs::write(dir.join(nom), font::tests::face_latin1()).unwrap();
        let police = crate::model::Police {
            fichier: nom.into(),
            postscript: "BooklibreTest-Regular".into(),
            nom: "Booklibre Test Regular".into(),
        };
        let propre = crate::model::Objet {
            police: Some(police),
            ..bloc_libre(0.0)
        };
        let doc = ecrit_objets(&dir, vec![bloc_libre(0.0), propre.clone(), propre]);
        assert_eq!(ressources_de_police(&doc), ["F1", "F2"]);
        let mut attendu = vec![
            "BooklibreTest-Regular".to_string(),
            font::FONT_NAME.to_string(),
        ];
        attendu.sort();
        assert_eq!(faces_embarquees(&doc), attendu);

        let (_, page_id) = doc.get_pages().into_iter().next().unwrap();
        let c = doc
            .get_dictionary(page_id)
            .unwrap()
            .get(b"Contents")
            .unwrap()
            .as_reference()
            .unwrap();
        let contenu = String::from_utf8_lossy(&flux(&doc, c)).into_owned();
        assert_eq!(contenu.matches("/F1 ").count(), 1, "{contenu}");
        assert_eq!(contenu.matches("/F2 ").count(), 2, "{contenu}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Un album d'une planche à légende de chapitre, dont les titres sont dans
    /// la face `police_titres` (T-s1) : le document, et le flux de sa page.
    fn ecrit_legende(
        dir: &std::path::Path,
        police_titres: Option<crate::model::Police>,
    ) -> (Document, String) {
        let mut album = Album::new("t", std::path::Path::new("."), Size { w: 210.0, h: 210.0 });
        album.police_titres = police_titres;
        album.spreads.push(Spread {
            caption: Some("Fin du chapitre".into()),
            ..Spread::vide()
        });
        let mut w = PdfWriter::new(&album, dir);
        w.add_spread(&album.spreads[0], &[]).unwrap();
        let path = dir.join("legende.pdf");
        w.save(&path).unwrap();
        let doc = Document::load(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        let (_, page_id) = doc.get_pages().into_iter().next().unwrap();
        let c = doc
            .get_dictionary(page_id)
            .unwrap()
            .get(b"Contents")
            .unwrap()
            .as_reference()
            .unwrap();
        let contenu = String::from_utf8_lossy(&flux(&doc, c)).into_owned();
        (doc, contenu)
    }

    /// **La face des titres (T-s1)** : la légende de chapitre passe dans `/F2`,
    /// la face du livre garde `/F1`. Absente, introuvable ou hors grammaire,
    /// la légende reste dans la face du livre et l'export ne casse pas ; et sans
    /// elle le document n'a qu'une face.
    #[test]
    fn la_legende_de_chapitre_suit_la_face_des_titres() {
        let dir = dossier_objets("titres");
        let nom = "objet-BooklibreTest-Regular.ttf";
        std::fs::write(dir.join(nom), font::tests::face_latin1()).unwrap();
        let police = crate::model::Police {
            fichier: nom.into(),
            postscript: "BooklibreTest-Regular".into(),
            nom: "Booklibre Test Regular".into(),
        };
        let (doc, flux) = ecrit_legende(&dir, Some(police));
        assert_eq!(ressources_de_police(&doc), ["F1", "F2"]);
        assert_eq!(flux.matches("/F2 ").count(), 1, "{flux}");
        assert_eq!(flux.matches("/F1 ").count(), 0, "{flux}");

        for fichier in ["objet-Disparue.ttf", "../police.ttf"] {
            let police = crate::model::Police {
                fichier: fichier.into(),
                postscript: "Disparue".into(),
                nom: "Disparue".into(),
            };
            let (doc, flux) = ecrit_legende(&dir, Some(police));
            assert_eq!(ressources_de_police(&doc), ["F1"], "{fichier}");
            assert_eq!(flux.matches("/F1 ").count(), 1, "{fichier} : {flux}");
        }

        let (doc, flux) = ecrit_legende(&dir, None);
        assert_eq!(ressources_de_police(&doc), ["F1"]);
        assert_eq!(flux.matches("/F1 ").count(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// La face et le corps des légendes : `/F2` pour la photo et la planche, au
    /// corps choisi. La face des légendes passe devant celle des titres, et sa
    /// disparition ne casse pas l'export.
    #[test]
    fn les_legendes_suivent_leur_face_et_leur_taille() {
        use crate::model::{Police, TailleLegendes};
        let dir = dossier_objets("legendes");
        let nom = "objet-BooklibreTest-Regular.ttf";
        std::fs::write(dir.join(nom), font::tests::face_latin1()).unwrap();
        let police = |fichier: &str| Police {
            fichier: fichier.into(),
            postscript: "BooklibreTest-Regular".into(),
            nom: "Booklibre Test Regular".into(),
        };
        let flux_de = |taille, legendes: Option<Police>, titres: Option<Police>| {
            let mut album = Album::new("t", std::path::Path::new("."), Size { w: 210.0, h: 210.0 });
            album.taille_legendes = taille;
            album.police_legendes = legendes;
            album.police_titres = titres;
            let mut slot = crate::model::Slot::new("a.jpg".into(), [0.5, 0.5]);
            slot.caption = Some("Calvi".into());
            album.spreads.push(Spread {
                template: "duo".into(),
                slots: vec![slot],
                caption: Some("Corse".into()),
                ..Spread::vide()
            });
            let mut w = PdfWriter::new(&album, &dir);
            let scene = w.scene_de(&album.spreads[0]);
            let textes: Vec<_> = scene
                .objects
                .into_iter()
                .filter(|o| !matches!(o.role, crate::scene::Role::Photo { .. }))
                .collect();
            let fonds = Fonds::planche(&album.spreads[0], &w.geom);
            let (contenu, _) = w.dessiner(&textes, &[], &[], &fonds).unwrap();
            contenu
        };
        let avant = flux_de(TailleLegendes::Normale, None, None);
        assert!(
            avant.contains("/F1 7 Tf") && avant.contains("/F1 9 Tf"),
            "{avant}"
        );
        let grand = flux_de(TailleLegendes::TresGrande, None, None);
        assert!(
            grand.contains("/F1 14 Tf") && grand.contains("/F1 16 Tf"),
            "{grand}"
        );
        let face = flux_de(
            TailleLegendes::Normale,
            Some(police(nom)),
            Some(police("objet-Autre.ttf")),
        );
        assert!(
            face.contains("/F2 7 Tf") && face.contains("/F2 9 Tf"),
            "{face}"
        );
        let perdue = flux_de(
            TailleLegendes::Normale,
            Some(police("objet-Disparue.ttf")),
            None,
        );
        assert_eq!(perdue, avant);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Une police de bloc effacée du dossier, ou nommée hors grammaire, ne
    /// fait pas échouer l'export : le bloc sort dans la face du livre, `/F1`
    /// seule, comme la police de l'album absente en 6.1.
    #[test]
    fn une_police_de_bloc_absente_sort_dans_celle_du_livre() {
        let dir = dossier_objets("bloc-sans-face");
        for fichier in ["objet-Disparue.ttf", "../police.ttf"] {
            let police = crate::model::Police {
                fichier: fichier.into(),
                postscript: "Disparue".into(),
                nom: "Disparue".into(),
            };
            let bloc = crate::model::Objet {
                police: Some(police),
                ..bloc_libre(0.0)
            };
            let doc = ecrit_objets(&dir, vec![bloc]);
            assert_eq!(ressources_de_police(&doc), ["F1"], "{fichier}");
            assert_eq!(faces_embarquees(&doc), [font::FONT_NAME], "{fichier}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Le fichier de veraPDF pour A-s1 : une planche, le livre en Source
    /// Sans, un bloc dans une vraie face du Mac, coloré, un autre tourné, et
    /// un ornement coloré. `BOOKLIBRE_FACE` choisit la face (Helvetica Neue
    /// Bold par défaut).
    /// `cargo test -p booklibre-core --release banc_deux_faces -- --ignored --nocapture`
    /// puis `verapdf -f 2b --format text /tmp/booklibre-deux-faces.pdf`.
    #[test]
    #[ignore]
    fn banc_deux_faces() {
        let voulue =
            std::env::var("BOOKLIBRE_FACE").unwrap_or_else(|_| "Helvetica Neue Bold".into());
        let Some(installee) = font::installed()
            .into_iter()
            .find(|i| i.face.embeddable() && i.face.nom == voulue)
        else {
            println!("aucune face acceptée ne s'appelle « {voulue} »");
            return;
        };
        let dir = dossier_objets("banc-deux-faces");
        let police = crate::build::poser_police_objet(&dir, &installee).expect("posée");
        let bloc = |angle: f64, couleur: &str, texte: &str| crate::model::Objet {
            couleur: Some(couleur.into()),
            police: Some(police.clone()),
            contenu: crate::model::Contenu::Texte {
                texte: texte.into(),
                taille_pt: 14.0,
                interligne_mm: None,
                alignement: crate::model::Alignement::Centre,
                chapitre: false,
            },
            ..bloc_libre(angle)
        };
        let mut album = Album::new(
            "Deux faces",
            std::path::Path::new("."),
            Size { w: 210.0, h: 210.0 },
        );
        album.spreads.push(Spread {
            template: "duo".into(),
            slots: vec![
                Slot {
                    src: "a.jpg".into(),
                    focal: [0.5, 0.5],
                    zoom: 1.0,
                    caption: Some("la plage".into()),
                    mention: None,
                    cadre: None,
                    voile: false,
                    habit: None,
                },
                Slot::new("b.jpg".into(), [0.5, 0.5]),
            ],
            caption: Some("Corse, 2013".into()),
            text: None,
            edited: false,
            locked: false,
            fond_gauche: None,
            fond_droite: None,
            objets: vec![
                bloc(0.0, "#c0604a", "Zażółć gęślą jaźń, un été à l'Île-Rousse"),
                crate::model::Objet {
                    x: 250.0,
                    ..bloc(-20.0, "#ffffff", "Calvi, au matin")
                },
                crate::model::Objet {
                    couleur: Some("#7f7f7f".into()),
                    ..ornement_libre(10.0)
                },
            ],
        });
        let assets = vec![
            solid_jpeg([200, 30, 40], 160, 120).unwrap(),
            solid_jpeg([30, 120, 200], 160, 120).unwrap(),
        ];
        let mut w = PdfWriter::new(&album, &dir);
        w.add_spread(&album.spreads[0], &assets).unwrap();
        let out = "/tmp/booklibre-deux-faces.pdf";
        w.save(std::path::Path::new(out)).unwrap();
        let doc = Document::load(out).unwrap();
        println!(
            "{out} : {:?}, {:?}",
            ressources_de_police(&doc),
            faces_embarquees(&doc)
        );
        assert_eq!(ressources_de_police(&doc), ["F1", "F2"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The header says 1.6 and the line under it carries the binary marker.
    /// Both are structural: a validator reads them before anything else.
    #[test]
    fn the_file_opens_on_a_pdf_x_header() {
        let (bytes, _) = written();
        assert!(bytes.starts_with(b"%PDF-1.6\n"), "{:?}", &bytes[..12]);
        let second = &bytes[9..];
        assert_eq!(second[0], b'%', "pas de commentaire sous l'en-tête");
        let high = second[1..9].iter().take_while(|b| **b >= 128).count();
        assert!(high >= 4, "{high} octets hauts, il en faut quatre");
    }

    /// The colour the file was made for travels inside it: two intents, one
    /// profile, and the profile is the sRGB asset rather than a name.
    #[test]
    fn the_output_intent_carries_the_profile() {
        let (_, doc) = written();
        let catalog = doc.catalog().expect("catalogue");
        let intents = catalog.get(b"OutputIntents").unwrap().as_array().unwrap();
        let subtypes: Vec<&str> = intents
            .iter()
            .map(|o| nom(o.as_dict().unwrap().get(b"S").unwrap()))
            .collect();
        assert!(subtypes.contains(&"GTS_PDFX"), "{subtypes:?}");
        assert!(subtypes.contains(&"GTS_PDFA1"), "{subtypes:?}");

        // Both point at the same stream: PDF/A refuses a file whose intents
        // disagree on the destination.
        let profiles: Vec<lopdf::ObjectId> = intents
            .iter()
            .map(
                |o| match o.as_dict().unwrap().get(b"DestOutputProfile").unwrap() {
                    Object::Reference(id) => *id,
                    other => panic!("profil non référencé : {other:?}"),
                },
            )
            .collect();
        assert_eq!(profiles[0], profiles[1]);

        let stream = doc.get_object(profiles[0]).unwrap().as_stream().unwrap();
        assert_eq!(stream.dict.get(b"N").unwrap().as_i64().unwrap(), 3);
        let icc = stream.decompressed_content().unwrap();
        assert_eq!(
            icc,
            crate::icc::ICC_DATA,
            "le profil embarqué n'est pas l'asset"
        );
    }

    /// The XMP packet is in the file, readable without unpacking a filter,
    /// and names the level the printer's preflight looks for.
    #[test]
    fn the_metadata_names_the_standard() {
        let (_, doc) = written();
        let catalog = doc.catalog().unwrap();
        let id = match catalog.get(b"Metadata").unwrap() {
            Object::Reference(id) => *id,
            other => panic!("métadonnées non référencées : {other:?}"),
        };
        let stream = doc.get_object(id).unwrap().as_stream().unwrap();
        assert!(
            stream.dict.get(b"Filter").is_err(),
            "le paquet XMP est compressé"
        );
        let xmp = String::from_utf8(stream.content.clone()).expect("XMP en UTF-8");
        assert!(xmp.contains("<pdfxid:GTS_PDFXVersion>PDF/X-4</pdfxid:GTS_PDFXVersion>"));
        assert!(xmp.contains("<pdfaid:part>2</pdfaid:part>"));
        // The album's own title, escaped, not the file name.
        assert!(xmp.contains("Été &amp; cie"), "{xmp}");
    }

    /// The `/F1` of the first page, whatever it turns out to be.
    fn police(doc: &Document) -> lopdf::Dictionary {
        let pages = doc.get_pages();
        let (_, page_id) = pages.iter().next().expect("une page");
        let page_id = *page_id;
        let resources = doc
            .get_page_resources(page_id)
            .unwrap()
            .0
            .expect("des ressources");
        let fonts = resources.get(b"Font").unwrap().as_dict().unwrap();
        let id = match fonts.get(b"F1").unwrap() {
            Object::Reference(id) => *id,
            other => panic!("police non référencée : {other:?}"),
        };
        doc.get_object(id).unwrap().as_dict().unwrap().clone()
    }

    /// The bytes of a stream, whether or not the writer compressed it.
    fn flux(doc: &Document, id: lopdf::ObjectId) -> Vec<u8> {
        let stream = doc.get_object(id).unwrap().as_stream().unwrap();
        stream
            .decompressed_content()
            .unwrap_or_else(|_| stream.content.clone())
    }

    /// `/W`, flattened back into the advance of each glyph it names.
    fn chasses_declarees(descendant: &lopdf::Dictionary) -> std::collections::BTreeMap<u16, i64> {
        let mut out = std::collections::BTreeMap::new();
        let w = descendant.get(b"W").unwrap().as_array().unwrap();
        let mut i = 0;
        while i < w.len() {
            let debut = w[i].as_i64().unwrap() as u16;
            let run = w[i + 1].as_array().unwrap();
            for (n, v) in run.iter().enumerate() {
                out.insert(debut + n as u16, v.as_i64().unwrap());
            }
            i += 2;
        }
        out
    }

    /// The face goes in as a composite: `/Type0` under Identity-H over a
    /// `/CIDFontType2`. The code in the content stream is the glyph id, so
    /// nothing between us and the reader depends on an encoding table — which
    /// is what lets a caption carry any character the face can draw.
    ///
    /// It also goes in whole, so it wears no subset prefix and declares no
    /// `/CIDSet`: both would announce a subset that does not exist.
    #[test]
    fn la_police_du_fichier_est_un_composite_identity_h() {
        let (_, doc) = written();
        let f = police(&doc);
        assert_eq!(nom(f.get(b"Subtype").unwrap()), "Type0");
        assert_eq!(nom(f.get(b"Encoding").unwrap()), "Identity-H");
        assert!(
            f.get(b"ToUnicode").is_ok(),
            "sans ToUnicode, la page ne se copie pas"
        );

        let base = nom(f.get(b"BaseFont").unwrap()).to_string();
        assert_eq!(base, font::FONT_NAME, "la face se nomme elle-même");
        assert!(
            !base.contains('+'),
            "préfixe de sous-ensemble sur une face entière : {base}"
        );

        let d = match &f.get(b"DescendantFonts").unwrap().as_array().unwrap()[0] {
            Object::Reference(id) => doc.get_object(*id).unwrap().as_dict().unwrap().clone(),
            other => panic!("descendant non référencé : {other:?}"),
        };
        assert_eq!(nom(d.get(b"Subtype").unwrap()), "CIDFontType2");
        assert_eq!(nom(d.get(b"CIDToGIDMap").unwrap()), "Identity");
        let cid = d.get(b"CIDSystemInfo").unwrap().as_dict().unwrap();
        assert_eq!(cid.get(b"Ordering").unwrap().as_str().unwrap(), b"Identity");

        let descr = match d.get(b"FontDescriptor").unwrap() {
            Object::Reference(id) => doc.get_object(*id).unwrap().as_dict().unwrap().clone(),
            other => panic!("descripteur non référencé : {other:?}"),
        };
        assert!(
            descr.get(b"FontFile2").is_ok(),
            "la face n'est pas dans le fichier"
        );
        assert!(
            descr.get(b"CIDSet").is_err(),
            "un CIDSet annonce un sous-ensemble"
        );
    }

    /// What was measured is what is declared. The engine set the album's type
    /// on these advances, and `/W` carries the same numbers: a reader that
    /// trusts the table and an engine that trusted `hmtx` place the same
    /// glyphs in the same spots.
    #[test]
    fn les_chasses_declarees_sont_celles_qui_ont_mesure() {
        let (_, doc) = written();
        let f = police(&doc);
        let d = match &f.get(b"DescendantFonts").unwrap().as_array().unwrap()[0] {
            Object::Reference(id) => doc.get_object(*id).unwrap().as_dict().unwrap().clone(),
            other => panic!("{other:?}"),
        };
        let declarees = chasses_declarees(&d);
        let face = font::Embarquee::incorporee().expect("face ouverte");

        // La légende de la planche, mesurée d'un côté, déclarée de l'autre.
        let ligne = "la plage";
        let em: i64 = face
            .glyphes(ligne)
            .iter()
            .map(|(gid, _)| {
                *declarees
                    .get(gid)
                    .unwrap_or_else(|| panic!("glyphe {gid} hors /W"))
            })
            .sum();
        let large = em as f64 / 1000.0 * PHOTO_CAPTION_SIZE_PT * 25.4 / 72.0;
        assert!(
            (large - font::text_width_mm(ligne, PHOTO_CAPTION_SIZE_PT)).abs() < 1e-9,
            "{large} contre {}",
            font::text_width_mm(ligne, PHOTO_CAPTION_SIZE_PT)
        );

        // Et `/W` ne porte que ce qui a été dessiné : la face en a deux mille.
        assert!(
            declarees.len() < 100,
            "{} glyphes déclarés",
            declarees.len()
        );

        // Les tranches sortent dans l'ordre des glyphes. Ce n'est pas de
        // l'esthétique : un ensemble non ordonné rendrait un `/W` différent
        // d'un export à l'autre, et deux exports du même album doivent être
        // le même fichier. La reproductibilité l'attrape aussi — mesuré le
        // 29/08 en remplaçant la carte ordonnée par une carte de hachage,
        // les deux tests tombent — mais elle le dit par un fichier qui
        // diffère, là où ceci nomme la règle.
        let w = d.get(b"W").unwrap().as_array().unwrap();
        let debuts: Vec<i64> = w.iter().step_by(2).map(|v| v.as_i64().unwrap()).collect();
        assert!(
            debuts.windows(2).all(|p| p[0] < p[1]),
            "/W dans le désordre : {debuts:?}"
        );
    }

    /// Every glyph the file draws can say which character it is, so the page
    /// can be read back out of the print. Without that, PDF/A would be a
    /// claim rather than a fact.
    #[test]
    fn chaque_glyphe_dessine_sait_dire_son_caractere() {
        let (_, doc) = written();
        let f = police(&doc);
        let id = match f.get(b"ToUnicode").unwrap() {
            Object::Reference(id) => *id,
            other => panic!("{other:?}"),
        };
        let cmap = String::from_utf8(flux(&doc, id)).expect("un CMap est du texte");
        assert!(cmap.contains("begincmap") && cmap.contains("endcmap"));
        assert!(
            cmap.contains("<0000> <FFFF>"),
            "l'espace de codes des deux octets"
        );

        let face = font::Embarquee::incorporee().expect("face ouverte");
        // La légende de planche porte une accentuée : elle doit se relire.
        for (gid, c) in face.glyphes("Corse, 2013") {
            let attendu = format!("<{gid:04X}> <{:04X}>", c as u32);
            assert!(
                cmap.contains(&attendu),
                "{c} manque au ToUnicode : {attendu}"
            );
        }
    }

    /// The wave's first visible gain: a caption the old single-byte encoding
    /// could only print as `?` now draws its own glyphs. The engine measured
    /// them, the file carries them, and the reader can copy them back.
    #[test]
    fn une_legende_hors_winansi_se_dessine_au_lieu_de_se_perdre() {
        let face = font::Embarquee::incorporee().expect("face ouverte");
        let mot = "Zażółć";
        let poses = face.glyphes(mot);
        assert_eq!(poses.len(), mot.chars().count());
        let interro = face.glyphes("?")[0].0;
        for (gid, c) in &poses {
            assert_ne!(
                *gid, interro,
                "{c} tombe encore sur le point d'interrogation"
            );
        }
        // Et la mesure suit le dessin, sinon la coupure de ligne mentirait.
        assert!(font::text_width_mm(mot, 10.0) > font::text_width_mm("Za", 10.0));
    }

    /// Une carte des photos (C-s2) : ses épingles sont un calque comme un autre
    /// pour `carte_op`, et ses noms et numéros sont ceux du dessin, écrits dans
    /// la face de l'album, tournés avec la boîte. Une carte de voyage, elle, n'a
    /// aucun texte : le flux ne change pas d'un octet.
    #[test]
    fn les_noms_et_numeros_d_une_carte_sont_ceux_du_dessin() {
        use crate::carte::{Forme, Itineraire, ReglagesEpingles};
        let t = chrono::DateTime::parse_from_rfc3339("2024-05-01T12:00:00Z")
            .unwrap()
            .with_timezone(&chrono::Utc);
        let lieu = |nom: &str, lat: f64, lon: f64, photos: usize| crate::carte::itineraire::Lieu {
            id: nom.into(),
            nom: nom.into(),
            lat,
            lon,
            photos,
            debut: t,
            fin: None,
        };
        let it = Itineraire {
            lieux: vec![
                lieu("Lisbonne", 38.72, -9.14, 30),
                lieu("Porto", 41.15, -8.61, 25),
            ],
            ..Default::default()
        };
        let face = font::face_projet();
        let mesure = |s: &str, pt: f64| face.largeur_mm(s, pt);
        let sans = crate::carte::dessiner(&it, 0..2).unwrap();
        let d = sans.clone().avec_epingles(
            &it,
            150.0,
            &ReglagesEpingles {
                forme: Forme::DisqueNumerote,
                ..Default::default()
            },
            &mesure,
        );
        assert_eq!(d.textes.len(), 4, "deux numéros, deux noms");
        let rect = Rect {
            x: 20.0,
            y: 30.0,
            w: 150.0,
            h: 150.0 * d.viewbox[3] / d.viewbox[2],
        };
        let mut ecr = Ecrivain::depuis(face.clone(), None);

        let (mut a, mut b) = (String::new(), String::new());
        carte_textes_op(&mut a, &mut ecr, &sans, &rect, 0.0);
        assert_eq!(a, "", "une carte de voyage n'écrit aucun texte");
        carte_textes_op(&mut b, &mut ecr, &d, &rect, 0.0);
        assert_eq!(b.matches("BT ").count(), 4);
        for t in &d.textes {
            let hex: String = face
                .glyphes(&t.texte)
                .iter()
                .map(|(g, _)| format!("{g:04X}"))
                .collect();
            assert!(b.contains(&format!("<{hex}> Tj")), "{} manque", t.texte);
        }
        // Le dessin compte ses y vers le bas, la page vers le haut : un nom
        // tombe à la hauteur de son épingle, pas à son reflet.
        let sy = rect.h / d.viewbox[3];
        for (ligne, t) in b.split("BT ").skip(1).zip(&d.textes) {
            let td = ligne.split(" Td").next().unwrap();
            let y: f64 = td.rsplit(' ').next().unwrap().parse().unwrap();
            let attendu = (rect.y + rect.h - t.y * sy) * 72.0 / 25.4;
            assert!(
                (y - attendu).abs() < 0.01,
                "{} : {y} au lieu de {attendu}",
                t.texte
            );
        }
        // Le corps suit la boîte : à demi-largeur, deux fois plus petit.
        let demi = Rect {
            w: rect.w / 2.0,
            h: rect.h / 2.0,
            ..rect
        };
        let mut c = String::new();
        carte_textes_op(&mut c, &mut ecr, &d, &demi, 0.0);
        let corps = |s: &str| -> f64 {
            let i = s.find(" Tf").unwrap();
            s[..i].rsplit(' ').next().unwrap().parse().unwrap()
        };
        assert!((corps(&b) / corps(&c) - 2.0).abs() < 1e-3);
        // Tournée, la ligne passe par la matrice de texte, comme un bloc libre.
        let mut r = String::new();
        carte_textes_op(&mut r, &mut ecr, &d, &rect, 30.0);
        assert!(r.contains(&coefficients_rotation(30.0)) && r.contains(" Tm "));
    }

    /// **L'écran et le PDF lisent le même dessin, palette comprise** (C-s3a).
    /// Le flux de `carte_op` pose, calque après calque, exactement l'encre que
    /// le dessin porte (celle que `carte.ts` lit du dump) ; la mer de Nuit est
    /// peinte la première, sous la terre.
    #[test]
    fn la_palette_du_dessin_est_celle_du_flux() {
        use crate::carte::{Itineraire, Palette, ReglagesCarte};
        let t = chrono::DateTime::parse_from_rfc3339("2024-05-01T12:00:00Z")
            .unwrap()
            .with_timezone(&chrono::Utc);
        let lieu = |nom: &str, lat: f64, lon: f64| crate::carte::itineraire::Lieu {
            id: nom.into(),
            nom: nom.into(),
            lat,
            lon,
            photos: 3,
            debut: t,
            fin: None,
        };
        let it = Itineraire {
            lieux: vec![lieu("Lisbonne", 38.72, -9.14), lieu("Porto", 41.15, -8.61)],
            des_photos: true,
            ..Default::default()
        };
        let rect = Rect {
            x: 10.0,
            y: 10.0,
            w: 150.0,
            h: 150.0,
        };
        let rgb = |s: &str| {
            let [r, g, b] = crate::couleur::parse(s).unwrap();
            format!("{r} {g} {b}")
        };
        for palette in Palette::TOUTES {
            let r = ReglagesCarte {
                palette,
                ..Default::default()
            };
            let d =
                crate::carte::dessin_d_une_carte(&it, 0..2, &r, crate::carte::COTE_MM, None, None)
                    .unwrap();
            let mut flux = String::new();
            carte_op(&mut flux, &d, &rect, 0.0, None);
            let lues: Vec<&str> = flux
                .lines()
                .filter(|l| l.ends_with(" rg") || l.ends_with(" RG"))
                .map(|l| &l[..l.len() - 3])
                .collect();
            let attendues: Vec<String> = d
                .calques
                .iter()
                .flat_map(|c| {
                    let n = match (c.style, c.contour_mm) {
                        (crate::carte::Style::Remplir, Some(_)) => 2,
                        _ => 1,
                    };
                    std::iter::repeat_n(rgb(&c.encre), n)
                })
                .collect();
            assert_eq!(lues, attendues, "{palette:?}");
            if palette == Palette::Nuit {
                assert_eq!(lues[0], rgb("#14213d"), "la mer d'abord");
            }
        }
    }

    /// The face pulled out of its file describes itself exactly like the one
    /// read from it. Session 4 will embed extracted faces; it inherits no
    /// unknown about how they enter a PDF.
    #[test]
    fn la_face_extraite_donne_le_meme_composite() {
        let sortie = font::Face::extraire(font::FONT_DATA, 0).expect("extraction");
        assert_ne!(
            sortie.len(),
            font::FONT_DATA.len(),
            "l'extraction n'a rien retiré"
        );

        let depuis = |octets: Vec<u8>| {
            let mut doc = Document::with_version(pdfx::PDF_VERSION);
            let id = doc.new_object_id();
            let face = font::Embarquee::depuis(octets, 0).expect("face ouverte");
            let mut ecrivain = Ecrivain::depuis(std::borrow::Cow::Owned(face), None);
            let mut content = String::new();
            text_op(
                &mut content,
                &mut ecrivain,
                1,
                0.0,
                0.0,
                10.0,
                INK,
                "Corse, 2013",
            );
            embed_font(&mut doc, id, &ecrivain.faces[0]);
            (doc, id, content)
        };
        let (a, ia, ca) = depuis(font::FONT_DATA.to_vec());
        let (b, ib, cb) = depuis(sortie);

        assert_eq!(ca, cb, "les mêmes glyphes, aux mêmes places");
        let sans_flux = |doc: &Document, id: lopdf::ObjectId| {
            let f = doc.get_object(id).unwrap().as_dict().unwrap().clone();
            let d = match &f.get(b"DescendantFonts").unwrap().as_array().unwrap()[0] {
                Object::Reference(r) => doc.get_object(*r).unwrap().as_dict().unwrap().clone(),
                other => panic!("{other:?}"),
            };
            (
                nom(f.get(b"Encoding").unwrap()).to_string(),
                nom(f.get(b"BaseFont").unwrap()).to_string(),
                chasses_declarees(&d),
            )
        };
        assert_eq!(sans_flux(&a, ia), sans_flux(&b, ib));
    }

    /// The same one-spread album, in a folder of its own, set in whatever
    /// face that folder carries. `police` is what `album.json` would say.
    fn ecrit_dans(
        dir: &std::path::Path,
        police: Option<crate::model::Police>,
    ) -> (Document, Option<&'static str>) {
        let mut album = Album::new(
            "Été & cie",
            std::path::Path::new("."),
            Size { w: 210.0, h: 210.0 },
        );
        album.police = police;
        album.spreads.push(Spread {
            template: "duo".into(),
            slots: vec![
                Slot {
                    src: "a.jpg".into(),
                    focal: [0.5, 0.5],
                    zoom: 1.0,
                    caption: Some("la plage".into()),
                    mention: None,
                    cadre: None,
                    voile: false,
                    habit: None,
                },
                Slot::new("b.jpg".into(), [0.5, 0.5]),
            ],
            caption: Some("Corse, 2013".into()),
            text: None,
            edited: false,
            locked: false,
            fond_gauche: None,
            fond_droite: None,
            objets: Vec::new(),
        });
        let assets = vec![
            solid_jpeg([200, 30, 40], 160, 120).unwrap(),
            solid_jpeg([30, 120, 200], 160, 120).unwrap(),
        ];
        let mut w = PdfWriter::new(&album, dir);
        let defaut = w.police_defaut();
        w.add_spread(&album.spreads[0], &assets).unwrap();
        let path = dir.join("album.pdf");
        w.save(&path).expect("écriture");
        (Document::load(&path).expect("relecture"), defaut)
    }

    /// **The file copied beside the album is the file inside the PDF.**
    ///
    /// Not « the same face », not « the same metrics »: the same bytes. The
    /// album's folder holds one face, the emitter embeds one face, and if
    /// those two ever diverge the book prints in something nobody chose. The
    /// name follows the same rule — the face names itself, and Source Sans 3
    /// is nowhere in the file.
    #[test]
    fn les_octets_poses_a_cote_de_lalbum_sont_ceux_du_fichier() {
        let dir = std::env::temp_dir().join(format!("booklibre-police-pdf-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        // Une vraie face du fichier de test, extraite comme le fait l'app.
        let (nom, octets) = font::extraire_pour_album(font::FONT_DATA, 0).expect("extraction");
        std::fs::write(dir.join(nom), &octets).unwrap();
        let choix = crate::model::Police {
            fichier: nom.to_string(),
            postscript: "SourceSans3-Regular".into(),
            nom: "Source Sans 3 Regular".into(),
        };

        let (doc, defaut) = ecrit_dans(&dir, Some(choix));
        assert!(defaut.is_none(), "la face est là, rien à signaler");
        let f = police(&doc);
        let descendant = match &f.get(b"DescendantFonts").unwrap().as_array().unwrap()[0] {
            Object::Reference(r) => doc.get_object(*r).unwrap().as_dict().unwrap().clone(),
            other => panic!("{other:?}"),
        };
        let descr = match descendant.get(b"FontDescriptor").unwrap() {
            Object::Reference(r) => doc.get_object(*r).unwrap().as_dict().unwrap().clone(),
            other => panic!("{other:?}"),
        };
        let file_id = match descr.get(b"FontFile2").unwrap() {
            Object::Reference(r) => *r,
            other => panic!("{other:?}"),
        };
        assert_eq!(
            flux(&doc, file_id),
            octets,
            "le FontFile2 n'est pas le fichier posé à côté de l'album"
        );
        // Et l'extraction a bien retiré quelque chose : sans ça l'égalité
        // ci-dessus serait vraie pour la mauvaise raison.
        assert_ne!(octets.len(), font::FONT_DATA.len());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// **A face named and gone does not fail, and does not lie.** The album
    /// comes out in the face this crate ships, and the writer carries the
    /// reason so the screen can say it. Never a silent export failure, and
    /// never a book printed in a face nobody chose without knowing.
    #[test]
    fn une_police_effacee_a_la_main_sort_quand_meme_et_se_dit() {
        let dir =
            std::env::temp_dir().join(format!("booklibre-police-absente-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let (doc, defaut) = ecrit_dans(
            &dir,
            Some(crate::model::Police {
                fichier: font::POLICE_TTF.into(),
                postscript: "HelveticaNeue".into(),
                nom: "Helvetica Neue".into(),
            }),
        );
        assert_eq!(defaut, Some(font::REFUS_FICHIER_ABSENT));
        let f = police(&doc);
        assert_eq!(
            nom(f.get(b"BaseFont").unwrap()),
            font::FONT_NAME,
            "la face du projet, nommée d'après elle-même"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// `/Info` answers the trapping question and dates the file, and the
    /// trailer identifies it. PDF/X refuses a file missing any of the three.

    #[test]
    fn the_information_dictionary_is_complete() {
        let (_, doc) = written();
        let info = match doc.trailer.get(b"Info").unwrap() {
            Object::Reference(id) => doc.get_object(*id).unwrap().as_dict().unwrap(),
            other => panic!("Info non référencé : {other:?}"),
        };
        assert_eq!(nom(info.get(b"Trapped").unwrap()), "False");
        let created = info.get(b"CreationDate").unwrap().as_str().unwrap();
        assert!(
            created.starts_with(b"D:"),
            "{:?}",
            String::from_utf8_lossy(created)
        );
        assert_eq!(info.get(b"ModDate").unwrap().as_str().unwrap(), created);

        let ids = doc.trailer.get(b"ID").unwrap().as_array().unwrap();
        assert_eq!(ids.len(), 2);
        assert_eq!(
            ids[0].as_str().unwrap().len(),
            16,
            "identifiant de 16 octets"
        );
    }

    /// Every page says where the knife goes, and the trim never leaves the
    /// sheet. This is the one geometric rule PDF/X adds to the others, and
    /// the whole point of the bleed the composer lays down.
    #[test]
    fn every_page_marks_its_trim() {
        let (_, doc) = written();
        for (_, page_id) in doc.get_pages() {
            let page = doc.get_object(page_id).unwrap().as_dict().unwrap();
            let nums = |k: &[u8]| -> Vec<f64> {
                page.get(k)
                    .unwrap_or_else(|_| panic!("{} absent", String::from_utf8_lossy(k)))
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|o| o.as_float().unwrap() as f64)
                    .collect()
            };
            let media = nums(b"MediaBox");
            let trim = nums(b"TrimBox");
            assert!(
                trim[0] > media[0] && trim[1] > media[1],
                "le fond perdu est nul"
            );
            assert!(
                trim[2] < media[2] && trim[3] < media[3],
                "trim {trim:?} media {media:?}"
            );
        }
    }

    #[test]
    fn fallback_walks_down_the_families() {
        assert_eq!(fallback_template("quad", 3), Some(("trio".into(), 3)));
        assert_eq!(fallback_template("trio", 2), Some(("duo".into(), 2)));
        assert_eq!(fallback_template("duo", 1), Some(("solo".into(), 1)));
        assert_eq!(fallback_template("solo", 0), None);
        // no 7- or 5-photo template: the spread drops one more
        assert_eq!(fallback_template("octo", 7), Some(("six".into(), 6)));
        assert_eq!(fallback_template("six", 5), Some(("quad".into(), 4)));
    }

    #[test]
    fn fallback_keeps_the_verso_side_when_it_exists() {
        assert_eq!(
            fallback_template("six_verso", 3),
            Some(("trio_verso".into(), 3))
        );
        // quad has no verso variant: fall back to the plain family
        assert_eq!(fallback_template("six_verso", 4), Some(("quad".into(), 4)));
    }

    #[test]
    fn every_fallback_target_is_a_known_template() {
        for n in 1..=9 {
            let (t, cap) = template_for_count(n).unwrap();
            assert!(cap <= n, "capacity {cap} exceeds the {n} photos left");
            assert_eq!(template_capacity(t), cap);
        }
    }
}
