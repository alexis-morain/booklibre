//! Le prévol en anglais, depuis les codes du moteur (écart 26 de V2-s3).
//!
//! Ces deux tables sont la copie en Rust de `PHRASES_EN` et `TEXTES_EN` de
//! `crates/booklibre-app/src/moteur.ts`, la seule autre place où ces phrases
//! s'écrivent en anglais : **un mot changé d'un côté se change de l'autre**. Ce
//! qui les tient honnêtes ici est le test de `en.rs` : chaque code de
//! `prevol::PHRASES` a sa phrase, chaque trou d'une phrase est une valeur que
//! le moteur donne pour ce code, et chaque note ou réserve du moteur a sa
//! traduction.

/// Les phrases du prévol, par code. Les trous (`{n}`) sont les valeurs que le
/// moteur pose dans `phrase.valeurs`, déjà formatées.
pub const PHRASES_EN: &[(&str, &str)] = &[
    ("format_sans_produit", "{imprimeur} does not print this format: none of its books measures {w_mm} × {h_mm} mm"),
    ("format_sans_produit.choisir", "choose one of the formats it prints in Format"),
    ("pagination.multiple", "the file has {pages} pages, and {imprimeur} only binds page counts in multiples of {pas}"),
    ("pagination.bornes", "the file has {pages} pages, outside {imprimeur}’s range ({min} to {max})"),
    ("pagination.decocher_colophon", "untick the colophon page in Send: it counts as two pages, and without it the count comes out right"),
    ("pagination.decocher_garde", "untick the half-title in Send: it counts as two pages, and without it the count comes out right"),
    ("pagination.ajouter", "add spreads or choose an airier pace: a spread counts as two pages, and at least {planches_min} are needed"),
    ("pagination.ajuster", "add or remove spreads: a spread counts as two pages, and between {planches_min} and {planches_max} are needed"),
    ("imposition.objet", "{imprimeur} binds one PDF page per book page, and the left page of the first spread is not printed: it holds one object that would be lost"),
    ("imposition.objets", "{imprimeur} binds one PDF page per book page, and the left page of the first spread is not printed: it holds {objets} objects that would be lost"),
    ("imposition.garde", "move what is on the left page, or add the half-title in Send: it goes first, and its left page stays blank"),
    ("fond_perdu", "the album is composed with {album_mm} mm of bleed, {imprimeur} asks for {requis_mm}"),
    ("fond_perdu.recomposer", "recompose the album at the profile’s bleed: the bleed is set when the album is composed"),
    ("espace", "{imprimeur} prints in CMYK {intent} and Booklibre only exports RGB"),
    ("espace.choisir", "choose a profile that accepts RGB, or ask the printer to convert"),
    ("conformite", "{imprimeur} asks for PDF/X-4 and the file does not declare itself as such: the fonts are embedded, but the OutputIntent and the XMP metadata are still missing"),
    ("conformite.choisir", "choose a profile without PDF/X conformance, or ask the printer whether they accept a plain RGB PDF"),
    ("resolution", "{src} would print at {ppi} ppi in this cell, {imprimeur} requires {min_ppi}"),
    ("resolution.case", "put it in a smaller cell, replace it, or remove it"),
    ("zone_sure", "the caption sits {marge_mm} mm from the trim, {imprimeur} keeps {sure_mm} mm clear"),
    ("zone_sure.retirer", "remove this spread’s caption if you would rather not take the risk: its place comes from the format’s margin, so shortening it changes nothing and another layout hardly ever does"),
    ("zone_sure.gabarit", "change the layout or remove this caption: its photo’s place puts it there, and shortening it does not move it"),
    ("legende_coupee", "the caption runs {depasse_mm} mm past the trim: it would be cut off, or missing from the book"),
    ("legende_coupee.gabarit", "change the layout, or remove this caption"),
    ("legende_reduite", "the caption is too long for its place: it prints at {corps_pt} pt instead of {nominal_pt}"),
    ("legende_reduite.raccourcir", "shorten this caption"),
    ("legende_peu_contrastee", "{n} text(s) are hard to read on the page background: lowest contrast {ratio}:1, 4.5:1 expected"),
    ("legende_peu_contrastee.fond", "change the page background, or the colour of the text"),
    ("objet_coupe", "free object no. {n} runs {depasse_mm} mm past the trim: the cut goes through it"),
    ("objet_coupe.deplacer", "move the object inside the page, or make it smaller"),
    ("objet_coupe.raccourcir", "shorten the text of the block, or set it smaller"),
    ("objet_pli", "free object no. {n} straddles the fold: the binding will cut it in two"),
    ("objet_pli.glisser", "slide the object to one side of the fold: the editor stops it there on its own"),
    ("police_desaccord", "the album says its typeface is “{annoncee}”, but the folder holds “{trouvee}”: the book would print in a typeface nobody chose"),
    ("police_desaccord.rechoisir", "choose the typeface again, or the theme, in the Typeface panel: the file is put back"),
    ("carte_fond", "map no. {n} will print with the simple background: its detailed background is not downloaded for this framing"),
    ("carte_fond.telecharger", "download it in the map panel, or choose the simple background"),
    ("carte_fond.sans", "map no. {n} will print with the simple background: there is no detailed background for the whole world or near the poles"),
    ("carte_fond.resserrer", "tighten the map’s framing, or choose the simple background"),
    ("carte_vide", "map no. {n} draws nothing: the voyage cannot be found, or no longer has these steps"),
    ("carte_vide.supprimer", "delete the map, or put voyage.json back beside the photos"),
    ("carte_vide.photos", "map no. {n} draws nothing: no photo in the album is dated and located"),
    ("carte_vide.un_lieu", "map no. {n} has a single place: every located photo in the album was taken in the same spot"),
    ("carte_vide.masques", "map no. {n} draws nothing: all its places are hidden"),
    ("carte_vide.remettre", "show a place again in the map panel, or delete the map"),
    ("carte_vide.situer", "add places in the map panel, or delete the map"),
    ("case_carnet", "photo no. {n} of this spread, tilted with its white border, runs {sort_mm} mm past its page: the cut or the binding would reach it"),
    ("case_carnet.vide", "photo no. {n} of this spread has no room left: its {bord_mm} mm white border fills its cell"),
    ("case_carnet.reduire", "reduce the white border, or choose a layout with fewer photos"),
    ("case_carnet.rentrer", "bring the photo back inside the page, or change the spread’s layout"),
    ("contour_inconnu", "photo no. {n} asks for the shape “{nom}”, which this Booklibre does not know: it will print whole"),
    ("contour_inconnu.objet", "free object no. {n} asks for the shape “{nom}”, which this Booklibre does not know: it will print as a rectangle"),
    ("contour_inconnu.choisir", "choose another shape, or open this album with a newer Booklibre"),
    ("sticker_inconnu", "sticker no. {n} (“{pack} / {id}”) does not exist in this Booklibre: it would not be printed"),
    ("sticker_inconnu.supprimer", "delete the sticker, or open this album with a newer Booklibre"),
    ("couverture_resolution", "{src} would print at {ppi} ppi on the {w_mm} × {h_mm} mm cover, {imprimeur} requires {min_ppi}"),
    ("couverture_resolution.choisir", "choose a higher-resolution photo for the cover"),
    ("couverture_vide.titre", "the cover has no photo: it would print blank, with only its title"),
    ("couverture_vide.dossier", "the cover has no photo: it would print blank, with only the folder’s name"),
    ("couverture_vide.choisir", "choose a photo in Cover"),
    ("quatrieme_deborde", "{n} line(s) of the back cover do not fit on the page: they leave the panel, run onto the photo or do not print"),
    ("quatrieme_deborde.raccourcir", "shorten the back-cover text, or make it or its photo smaller"),
    ("quatrieme_codes", "the back-cover text sits under the codes {imprimeur} prints at the foot of the page"),
    ("quatrieme_codes.raccourcir", "shorten the back-cover text, or make it smaller"),
    ("quatrieme_codes_photo", "{imprimeur} prints its codes at the foot of the back cover, and they will cover a corner of the photo"),
    ("quatrieme_codes_photo.degager", "move the back-cover photo up, or make it smaller"),
    ("quatrieme_zone_sure", "the back-cover text or photo enters the {sure_mm} mm safety margin {imprimeur} asks for"),
    ("quatrieme_zone_sure.reduire", "make the back-cover text smaller, or break the overlong word"),
    ("quatrieme_resolution", "{src} would print at {ppi} ppi on the back cover, {imprimeur} requires {min_ppi}"),
    ("quatrieme_resolution.choisir", "choose a higher-resolution photo for the back cover, or a smaller frame"),
    ("dos_nu", "the spine is {dos_mm} mm wide: under {min_mm} mm it carries no title, so it will come out bare"),
    ("dos_nu.ajouter", "add spreads: the spine thickens with the book, and the title goes on it by itself"),
    ("dos", "spine width calculated at {dos_mm} mm with a provisional coefficient, not confirmed by {imprimeur}"),
    ("dos.confirmer", "confirm the formula with the printer before a print run, or measure it on the first album received"),
    ("fichier.illisible", "{fichier} sits next to the album and cannot be read: {pourquoi}"),
    ("fichier.page", "{fichier} has {n} page, {imprimeur} expects {attendues}"),
    ("fichier.pages", "{fichier} has {n} pages, {imprimeur} expects {attendues}"),
    ("fichier.taille", "{fichier}: page {page} measures {w_mm} × {h_mm} mm, {imprimeur} expects {attendu_w_mm} × {attendu_h_mm}"),
    ("fichier_profil", "{fichier} was rendered for the {rendu} profile, but the file is expected by {profil} ({imprimeur}): it is another printer’s book"),
    ("fichier_profil.inconnu", "{fichier} was rendered for another printer, but the file is expected by {profil} ({imprimeur})"),
    ("fichier_perime.album", "{fichier} was rendered from another version of the album: fingerprint {avant} at render time, {maintenant} today"),
    ("fichier_perime.octets", "{fichier} is {octets} bytes, the render wrote {rendu}: the file has been replaced since"),
    ("fichier.refaire", "run {commande} --profil {profil} again to remake it, or remove it from the folder"),
];

/// Les textes fixes du moteur (notes du rapport, réserves des profils),
/// reconnus mot pour mot : la clé est le français exact du moteur.
pub const TEXTES_EN: &[(&str, &str)] = &[
    (
        "conformité PDF/X-4 déclarée : polices incorporées, OutputIntent sRGB avec profil ICC, XMP et TrimBox vérifiés à chaque export. Le contrôle indépendant disponible est PDF/A-2b (veraPDF), qui couvre le même socle ; le verdict PDF/X-4 lui-même revient au prévol de l'imprimeur.",
        "PDF/X-4 conformance declared: fonts embedded, sRGB OutputIntent with its ICC profile, XMP and TrimBox checked at every export. The independent check available is PDF/A-2b (veraPDF), which covers the same ground; the PDF/X-4 verdict itself belongs to the printer’s own preflight.",
    ),
    (
        "dossier de photos introuvable : la résolution effective n'a pas pu être vérifiée",
        "photo folder not found: the effective resolution could not be checked",
    ),
    (
        "aucun livre imprimé encore reçu de cet imprimeur : la rogne et le dos restent à juger sur un exemplaire",
        "no printed book received from this printer yet: the trim and the spine are still to be judged on a copy",
    ),
    (
        "il fabrique le dos lui-même, d'une épaisseur propre à chaque livre, lue dans son API",
        "it makes the spine itself, with a thickness of its own for each book, read from its API",
    ),
    (
        "profil non testé : aucune commande passée chez eux",
        "untested profile: no order placed with them",
    ),
    (
        "cotes du cartonné inconnues, faute de gabarit : la feuille sortie ici est une couverture souple à plat et non un boîtier",
        "hardcover dimensions unknown, for lack of a template: the sheet produced here is a flat softcover, not a case",
    ),
    (
        "bornes du SKU carré 210 × 210 : le 294 × 294 s'arrête à 298 pages, un autre produit aura d'autres bornes",
        "bounds of the square 210 × 210 SKU: the 294 × 294 stops at 298 pages, another product will have other bounds",
    ),
    (
        "profil de repli, jamais commandé : l'intérieur sort désormais page par page, mais aucun album n'est encore passé par leur presse",
        "fallback profile, never ordered: the interior now comes out page by page, but no album has gone through their press yet",
    ),
    (
        "ils refusent tout fond perdu et l'album en porte trois millimètres sur les bords extérieurs : leur massicot les prendra, la page finie est la même",
        "they refuse any bleed and the album carries three millimetres on the outer edges: their guillotine will trim them off, and the finished page is the same",
    ),
    (
        "ils recommandent un contrôle X-4 en FOGRA39 tout en demandant des images RVB : notre intention de sortie reste sRGB",
        "they recommend an X-4 check in FOGRA39 while asking for RGB images: our output intent stays sRGB",
    ),
];
