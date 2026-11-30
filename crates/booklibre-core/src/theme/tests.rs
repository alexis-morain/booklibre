use super::*;
use crate::model::{Album, Cover, FormatDate, Size};

fn json(a: &Album) -> serde_json::Value {
    serde_json::to_value(a).unwrap()
}

/// Un thème d'essai complet : palette qui alterne, couverture, légendes,
/// rythme, deux faces nommées.
const ESSAI_CLAIR: &str = r##"
# Un thème d'essai : il ne vit que dans les tests.
nom.fr = "Essai clair"
nom.en = "Light trial"
police.texte = "Essai Texte"
police.titres = "Essai Titres"
couverture.fond = "#f3ead8"
pages.fonds = ["#f3ead8", "#e8efe6", "#1a1a1a"]
pages.regle = "alterne"
legendes = "lieu"
densite = "aeree"
ornements = ["filet-flare", "fleuron-lierre"]
stickers = ["etoile", "ruban-bleu"]
"##;

const ESSAI_SOBRE: &str = r##"
nom.fr = "Essai sobre"
nom.en = "Plain trial"
pages.fonds = ["#222222"]
"##;

fn theme(fichier: &str, src: &str) -> Theme {
    lire_theme(fichier, src).unwrap_or_else(|e| panic!("{e}"))
}

fn clair() -> Theme {
    theme("essai-clair.toml", ESSAI_CLAIR)
}

fn sobre() -> Theme {
    theme("essai-sobre.toml", ESSAI_SOBRE)
}

fn police(nom: &str) -> Police {
    Police {
        fichier: format!("objet-{nom}.ttf"),
        postscript: nom.into(),
        nom: nom.into(),
    }
}

fn faces() -> Faces {
    Faces {
        texte: Some(Police {
            fichier: "police.ttf".into(),
            postscript: "EssaiTexte".into(),
            nom: "Essai Texte".into(),
        }),
        titres: Some(police("EssaiTitres")),
    }
}

/// Un album sans aucun des champs que le thème pose : cinq planches, dont la
/// quatrième est prise en main et la cinquième verrouillée.
fn album() -> Album {
    let mut a = Album::new(
        "Corse",
        std::path::Path::new("."),
        Size { w: 210.0, h: 210.0 },
    );
    for i in 0..5 {
        a.spreads.push(Spread {
            template: "duo".into(),
            edited: i == 3,
            locked: i == 4,
            ..Spread::vide()
        });
    }
    a
}

// ---------------------------------------------------------------------------
// Le fichier : refusé à la fabrication, avec de quoi corriger
// ---------------------------------------------------------------------------

fn refuse(fichier: &str, src: &str) -> RefusTheme {
    lire_theme(fichier, src).expect_err("devait être refusé")
}

/// **Le refus nomme le fichier, le champ et la raison**, parce que celui qui
/// le lit est un contributeur devant un build rouge.
#[test]
fn un_theme_mal_forme_est_refuse_avec_fichier_champ_et_raison() {
    let nom = "nom.fr = \"A\"\nnom.en = \"A\"\n";
    let cas: Vec<(&str, String, &str, &str)> = vec![
        (
            "x.toml",
            format!("{nom}vitesse = \"1\"\n"),
            "vitesse",
            "champ inconnu",
        ),
        (
            "x.toml",
            format!("{nom}couverture.fond = \"#F3EAD8\"\n"),
            "couverture.fond",
            "hors de #rrggbb",
        ),
        (
            "x.toml",
            format!("{nom}couverture.fond = \"#fff\"\n"),
            "couverture.fond",
            "hors de #rrggbb",
        ),
        (
            "x.toml",
            format!("{nom}pages.fonds = [\"#ffffff\", \"rouge\"]\n"),
            "pages.fonds",
            "hors de #rrggbb",
        ),
        (
            "Mon_Theme.toml",
            nom.to_string(),
            "id",
            "hors de [a-z0-9-]+",
        ),
        ("x y.toml", nom.to_string(), "id", "hors de [a-z0-9-]+"),
        ("x.txt", nom.to_string(), "id", "<id>.toml"),
        (
            "x.toml",
            format!("{nom}ornements = [\"filet-flare\", \"celui-la-n-existe-pas\"]\n"),
            "ornements",
            "celui-la-n-existe-pas",
        ),
        (
            "x.toml",
            format!("{nom}pages.fonds = []\n"),
            "pages.fonds",
            "0 couleur(s)",
        ),
        (
            "x.toml",
            format!(
                "{nom}pages.fonds = [\"#000000\",\"#111111\",\"#222222\",\"#333333\",\
                 \"#444444\",\"#555555\",\"#666666\"]\n"
            ),
            "pages.fonds",
            "7 couleur(s)",
        ),
        (
            "x.toml",
            format!("{nom}pages.regle = \"uni\"\n"),
            "pages.regle",
            "sans palette",
        ),
        (
            "x.toml",
            format!("{nom}pages.fonds = [\"#000000\"]\npages.regle = \"spirale\"\n"),
            "pages.regle",
            "uni, alterne ou aucun",
        ),
        (
            "x.toml",
            format!("{nom}legendes = \"tout\"\n"),
            "legendes",
            "date, lieu",
        ),
        (
            "x.toml",
            format!("{nom}densite = \"vite\"\n"),
            "densite",
            "aeree",
        ),
        (
            "x.toml",
            format!("{nom}carnet = \"k4w5\"\n"),
            "carnet",
            "k3w5 ou k5w6",
        ),
        (
            "x.toml",
            format!("{nom}carnet = \"oui\"\n"),
            "carnet",
            "k3w5 ou k5w6",
        ),
        (
            "x.toml",
            format!("{nom}carnet = [\"k3w5\"]\n"),
            "carnet",
            "chaîne est attendue",
        ),
        (
            "x.toml",
            format!("{nom}stickers = [\"Étoile\"]\n"),
            "stickers",
            "[a-z0-9-]+",
        ),
        (
            "x.toml",
            "nom.en = \"A\"\n".to_string(),
            "nom.fr",
            "obligatoire",
        ),
        (
            "x.toml",
            "nom.fr = \"A\"\nnom.en = \"\"\n".to_string(),
            "nom.en",
            "obligatoire",
        ),
        (
            "x.toml",
            format!("{nom}nom.fr = \"B\"\n"),
            "nom.fr",
            "deux fois",
        ),
        (
            "x.toml",
            format!("{nom}police.texte = Georgia\n"),
            "police.texte",
            "valeur illisible",
        ),
        (
            "x.toml",
            format!("{nom}ornements = \"filet-flare\"\n"),
            "ornements",
            "liste est attendue",
        ),
        (
            "x.toml",
            format!("{nom}ornements = [\"filet-flare\",]\n"),
            "ornements",
            "élément vide",
        ),
        (
            "x.toml",
            format!("{nom}n'importe quoi\n"),
            "?",
            "ligne illisible",
        ),
    ];
    for (fichier, src, champ, raison) in cas {
        let r = refuse(fichier, &src);
        let m = r.to_string();
        assert_eq!(r.champ, champ, "{fichier} : {m}");
        assert!(r.raison.contains(raison), "{m}");
        assert!(m.contains(fichier), "le fichier est nommé : {m}");
        assert!(m.contains(&format!("« {champ} »")), "{m}");
    }
}

/// C-s2 : un thème peut demander la famille carnet, par l'un de ses deux
/// styles ; sans le champ, il ne la demande pas.
#[test]
fn un_theme_demande_le_carnet_par_un_style_de_la_famille() {
    let t = theme(
        "c.toml",
        "nom.fr = \"C\"\nnom.en = \"C\"\ncarnet = \"k5w6\"\n",
    );
    assert_eq!(t.carnet.as_deref(), Some("k5w6"));
    assert_eq!(clair().carnet, None);
    // Additif : sans carnet, le JSON du thème est celui d'avant.
    assert!(!serde_json::to_string(&clair()).unwrap().contains("carnet"));
}

/// C-s2, D7 : Vacances au moins, et chaque autre thème pour une raison. Les
/// deux thèmes `aeree` (Mariage, Naissance) gardent leur calme : une ou deux
/// photos par double page, pas de carnet que personne n'a pris.
#[test]
fn les_themes_qui_demandent_le_carnet_sont_ceux_du_rythme_equilibre() {
    let demandes: Vec<(&str, Option<&str>)> = themes()
        .iter()
        .map(|t| (t.id.as_str(), t.carnet.as_deref()))
        .collect();
    for (id, k) in &demandes {
        let t = par_id(id).unwrap();
        match id {
            &"mariage" | &"naissance" => {
                assert_eq!(*k, None, "{id} garde son calme");
                assert_eq!(t.densite, Some(Densite::Aeree));
            }
            _ => {
                assert!(k.is_some(), "{id} demande le carnet : {demandes:?}");
                assert_eq!(t.densite, Some(Densite::Equilibree));
            }
        }
    }
    assert_eq!(par_id("vacances").unwrap().carnet.as_deref(), Some("k5w6"));
}

#[test]
fn deux_themes_au_meme_identifiant_sont_refuses() {
    let e = lire_themes(&[("a.toml", ESSAI_SOBRE), ("a.toml", ESSAI_SOBRE)]).unwrap_err();
    assert!(e.raison.contains("deux thèmes"), "{e}");
}

#[test]
fn un_theme_d_essai_se_lit_en_entier() {
    let t = clair();
    assert_eq!(t.id, "essai-clair");
    assert_eq!(
        (t.nom_fr.as_str(), t.nom_en.as_str()),
        ("Essai clair", "Light trial")
    );
    assert_eq!(t.police_texte.as_deref(), Some("Essai Texte"));
    assert_eq!(t.police_titres.as_deref(), Some("Essai Titres"));
    assert_eq!(t.couverture_fond.as_deref(), Some("#f3ead8"));
    assert_eq!(t.pages_fonds.len(), 3);
    assert_eq!(t.pages_regle, Some(Regle::Alterne));
    assert_eq!(t.legendes, Some(LegendesTheme::Lieu));
    assert_eq!(t.densite, Some(Densite::Aeree));
    assert_eq!(t.ornements, ["filet-flare", "fleuron-lierre"]);
    assert_eq!(t.stickers, ["etoile", "ruban-bleu"]);
    // Rien d'autre que `nom` n'est obligatoire.
    let n = theme("nu.toml", "nom.fr = \"Nu\"\nnom.en = \"Bare\"\n");
    assert_eq!(n.pages_fonds, Vec::<String>::new());
    assert_eq!(n.regle(), Regle::Aucun);
    // Une palette sans règle est unie.
    assert_eq!(sobre().regle(), Regle::Uni);
    // Une liste vide est permise pour les propositions, pas pour la palette.
    let v = theme("v.toml", "nom.fr = \"V\"\nnom.en = \"V\"\nornements = []\n");
    assert!(v.ornements.is_empty());
}

/// Les thèmes livrés se lisent tous, et **le dossier et la liste compilée
/// disent la même chose** : un `.toml` oublié dans `FICHIERS` serait un thème
/// qui n'existe pas, malgré son fichier.
#[test]
fn les_themes_livres_sont_conformes_et_tous_compiles() {
    let dossier = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/themes");
    let mut sur_disque: Vec<String> = std::fs::read_dir(&dossier)
        .expect("assets/themes existe")
        .filter_map(Result::ok)
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".toml"))
        .collect();
    sur_disque.sort();
    let compiles: Vec<&str> = FICHIERS.iter().map(|(n, _)| *n).collect();
    if let Some(m) = ecart_dossier(&sur_disque, &compiles) {
        panic!("{m}");
    }
    for (nom, src) in FICHIERS {
        let sur_le_disque = std::fs::read_to_string(dossier.join(nom)).unwrap();
        // Comparés en valeurs, pas en octets : Windows extrait en CRLF.
        assert_eq!(
            src.replace("\r\n", "\n"),
            sur_le_disque.replace("\r\n", "\n"),
            "{nom}"
        );
    }
    // Lus pour de bon : un refus panique ici avec son message.
    let t = themes();
    assert_eq!(t.len(), FICHIERS.len());
    assert!(par_id("celui-la-n-existe-pas").is_none());
}

// ---------------------------------------------------------------------------
// Poser
// ---------------------------------------------------------------------------

#[test]
fn poser_copie_les_valeurs_dans_les_champs_de_l_album() {
    let avant = album();
    let a = appliquer_theme(&avant, &clair(), &faces());
    assert_eq!(a.theme.as_deref(), Some("essai-clair"));
    assert_eq!(a.police, faces().texte);
    assert_eq!(a.police_titres, faces().titres);
    assert_eq!(
        a.cover.as_ref().and_then(|c| c.fond.as_deref()),
        Some("#f3ead8")
    );
    assert_eq!(a.densite, Densite::Aeree);
    let l = a.legendes.expect("des légendes");
    assert_eq!(l.contenu, Mention::Lieu);
    // « alterne » : une couleur par planche, en tournant, les deux pages d'une
    // planche ensemble. Les planches 3 (`edited`) et 4 (`locked`) sont celles de
    // l'utilisateur.
    let fonds: Vec<_> = a.spreads.iter().map(|s| s.fond_gauche.clone()).collect();
    assert_eq!(
        fonds,
        [
            Some("#f3ead8".to_string()),
            Some("#e8efe6".to_string()),
            Some("#1a1a1a".to_string()),
            None,
            None
        ]
    );
    assert!(a.spreads.iter().all(|s| s.fond_gauche == s.fond_droite));
    // Pure : l'album d'entrée n'a pas bougé.
    assert_eq!(json(&avant), json(&album()));
}

#[test]
fn la_regle_uni_pose_la_premiere_couleur_partout() {
    let a = appliquer_theme(&album(), &sobre(), &Faces::default());
    let fonds: Vec<_> = a.spreads.iter().map(|s| s.fond_droite.clone()).collect();
    let p = Some("#222222".to_string());
    assert_eq!(fonds, [p.clone(), p.clone(), p, None, None]);
    // Un thème qui ne dit rien d'un champ n'y touche pas.
    assert!(a.cover.is_none() && a.police.is_none() && a.legendes.is_none());
    assert_eq!(a.densite, Densite::default());
}

/// **`aucun` ne touche aucun fond**, ni à la pose ni au retrait : la palette
/// est proposée, rien n'est posé.
#[test]
fn la_regle_aucun_ne_touche_aucun_fond() {
    let t = theme(
        "propose.toml",
        "nom.fr = \"P\"\nnom.en = \"P\"\npages.fonds = [\"#222222\", \"#333333\"]\npages.regle = \"aucun\"\n",
    );
    let mut a = album();
    a.spreads[0].fond_gauche = Some("#222222".into());
    let apres = appliquer_theme(&a, &t, &Faces::default());
    assert_eq!(json(&apres)["spreads"], json(&a)["spreads"]);
    assert_eq!(apres.theme.as_deref(), Some("propose"));
    let retire = retirer_theme(&apres, &t, &Faces::default());
    assert_eq!(retire.spreads[0].fond_gauche.as_deref(), Some("#222222"));
}

/// **Les planches de l'utilisateur gardent leurs fonds**, `edited` ou `locked`,
/// qu'elles en aient ou non.
#[test]
fn les_planches_edited_ou_locked_gardent_leurs_fonds() {
    let mut a = album();
    a.spreads[3].fond_gauche = Some("#ff0000".into());
    a.spreads[4].fond_droite = Some("#00ff00".into());
    let apres = appliquer_theme(&a, &sobre(), &Faces::default());
    for i in [3, 4] {
        assert_eq!(
            json(&apres)["spreads"][i],
            json(&a)["spreads"][i],
            "planche {i} intacte"
        );
    }
    assert_eq!(apres.spreads[0].fond_gauche.as_deref(), Some("#222222"));
}

#[test]
fn une_face_que_l_appelant_n_a_pas_posee_n_est_pas_ecrite() {
    let a = appliquer_theme(&album(), &clair(), &Faces::default());
    assert!(a.police.is_none() && a.police_titres.is_none());
    // Et un thème qui ne nomme pas de face n'écrit pas celle qu'on lui donne.
    let b = appliquer_theme(&album(), &sobre(), &faces());
    assert!(b.police.is_none() && b.police_titres.is_none());
}

#[test]
fn poser_garde_la_forme_et_la_langue_des_legendes_de_l_album() {
    let mut a = album();
    a.legendes = Some(Legendes {
        contenu: Mention::Date,
        date: FormatDate::Mois,
        langue: crate::langue::Langue::En,
        meteo: true,
    });
    let b = appliquer_theme(&a, &clair(), &Faces::default());
    let l = b.legendes.unwrap();
    assert_eq!(l.contenu, Mention::Lieu);
    assert_eq!(l.date, FormatDate::Mois);
    assert_eq!(l.langue, crate::langue::Langue::En);
    assert!(l.meteo);
    // « rien » est un choix : il retire les légendes.
    let rien = theme(
        "rien.toml",
        "nom.fr = \"R\"\nnom.en = \"R\"\nlegendes = \"rien\"\n",
    );
    assert!(appliquer_theme(&a, &rien, &Faces::default())
        .legendes
        .is_none());
}

/// Une couverture existante garde ses autres champs ; une couverture absente
/// est créée vide, et son titre retombe sur celui de l'album.
#[test]
fn la_couverture_creee_pour_le_fond_retombe_sur_le_titre_de_l_album() {
    let a = appliquer_theme(&album(), &clair(), &Faces::default());
    let c = a.cover.as_ref().expect("créée pour porter le fond");
    assert!(c.title.is_empty() && c.photo.is_none());
    assert_eq!(crate::cover::titre_du_livre(&a), "Corse");

    let mut b = album();
    b.cover = Some(Cover {
        title: "Mon titre".into(),
        subtitle: "sous-titre".into(),
        ..Default::default()
    });
    let b = appliquer_theme(&b, &clair(), &Faces::default());
    let c = b.cover.as_ref().unwrap();
    assert_eq!(
        (c.title.as_str(), c.subtitle.as_str()),
        ("Mon titre", "sous-titre")
    );
    assert_eq!(c.fond.as_deref(), Some("#f3ead8"));
}

// ---------------------------------------------------------------------------
// Retirer
// ---------------------------------------------------------------------------

/// **Poser puis retirer rend l'album d'avant**, à l'égalité structurelle près
/// du fichier entier, pour un album dont les champs du thème étaient absents.
#[test]
fn poser_puis_retirer_rend_l_album_d_avant() {
    for t in [clair(), sobre()] {
        let avant = album();
        let pose = appliquer_theme(&avant, &t, &faces());
        assert_ne!(
            json(&pose),
            json(&avant),
            "{} : le thème a posé quelque chose",
            t.id
        );
        let apres = retirer_theme(&pose, &t, &faces());
        assert_eq!(json(&apres), json(&avant), "{}", t.id);
        assert!(apres.cover.is_none(), "la couverture créée est repartie");
    }
}

/// **Une valeur que l'utilisateur a changée depuis reste** : une seule règle,
/// la comparaison de valeur.
#[test]
fn retirer_garde_ce_que_l_utilisateur_a_change() {
    let t = clair();
    let mut a = appliquer_theme(&album(), &t, &faces());
    a.cover.as_mut().unwrap().fond = Some("#123456".into());
    a.cover.as_mut().unwrap().title = "Un titre".into();
    a.spreads[1].fond_gauche = Some("#abcdef".into()); // la droite reste au thème
    a.police = Some(police("Autre"));
    a.densite = Densite::Dense;
    a.legendes = Some(Legendes {
        contenu: Mention::DateLieu,
        ..a.legendes.unwrap()
    });
    let b = retirer_theme(&a, &t, &faces());
    assert_eq!(b.cover.as_ref().unwrap().fond.as_deref(), Some("#123456"));
    assert_eq!(b.spreads[1].fond_gauche.as_deref(), Some("#abcdef"));
    assert!(
        b.spreads[1].fond_droite.is_none(),
        "la droite était au thème"
    );
    assert_eq!(b.police, Some(police("Autre")));
    assert_eq!(b.densite, Densite::Dense);
    assert_eq!(b.legendes.unwrap().contenu, Mention::DateLieu);
    // Ce qui n'a pas été touché est parti.
    assert!(b.police_titres.is_none());
    assert!(b.theme.is_none());
    assert!(b.spreads[0].fond_gauche.is_none() && b.spreads[2].fond_gauche.is_none());
}

/// **Le cas accepté, figé** : une planche qui avait déjà, avant le thème,
/// exactement la couleur du thème la perd au retrait. Aucune mémoire ne dit
/// qu'elle était à l'utilisateur ; la valeur décide.
#[test]
fn une_planche_qui_avait_deja_la_couleur_du_theme_la_perd_au_retrait() {
    let mut avant = album();
    avant.spreads[0].fond_gauche = Some("#222222".into());
    let pose = appliquer_theme(&avant, &sobre(), &Faces::default());
    let apres = retirer_theme(&pose, &sobre(), &Faces::default());
    assert!(apres.spreads[0].fond_gauche.is_none());
    assert_ne!(json(&apres), json(&avant));
}

/// Le retrait ignore `edited` : seule la valeur décide. Une planche prise en
/// main après la pose, qui porte encore la couleur du thème, la perd ; celle
/// dont l'utilisateur a changé la couleur la garde.
#[test]
fn le_retrait_ignore_edited_et_ne_lit_que_la_valeur() {
    let mut a = appliquer_theme(&album(), &sobre(), &Faces::default());
    a.spreads[0].edited = true; // porte encore #222222
    a.spreads[1].edited = true;
    a.spreads[1].fond_droite = Some("#999999".into());
    let b = retirer_theme(&a, &sobre(), &Faces::default());
    assert!(b.spreads[0].fond_gauche.is_none() && b.spreads[0].fond_droite.is_none());
    assert!(b.spreads[1].fond_gauche.is_none());
    assert_eq!(b.spreads[1].fond_droite.as_deref(), Some("#999999"));
    assert!(b.spreads[0].edited, "retirer ne touche jamais edited");
}

/// Retirer un thème d'un album qui n'en a jamais eu ne casse rien.
#[test]
fn retirer_un_theme_jamais_pose_ne_change_rien_que_le_nom() {
    let avant = album();
    let b = retirer_theme(&avant, &clair(), &faces());
    assert_eq!(json(&b), json(&avant));
}

/// Changer de thème est retirer puis poser : rien de l'ancien ne reste.
#[test]
fn changer_de_theme_est_retirer_puis_poser() {
    let a = appliquer_theme(&album(), &clair(), &faces());
    let b = appliquer_theme(
        &retirer_theme(&a, &clair(), &faces()),
        &sobre(),
        &Faces::default(),
    );
    assert_eq!(b.theme.as_deref(), Some("essai-sobre"));
    assert!(b.police.is_none() && b.police_titres.is_none());
    assert!(b.cover.is_none() && b.legendes.is_none());
    assert_eq!(b.densite, Densite::default());
    assert_eq!(b.spreads[1].fond_gauche.as_deref(), Some("#222222"));
}

// ---------------------------------------------------------------------------
// Un album à thème dans un build qui ne connaît pas les thèmes
// ---------------------------------------------------------------------------

/// Ce que la version d'avant lit de `album.json` : aucun des deux champs
/// additifs, et pas de `deny_unknown_fields`, comme le vrai modèle.
#[derive(serde::Deserialize)]
struct AlbumDAvant {
    title: String,
    spreads: Vec<Spread>,
    police: Option<Police>,
    cover: Option<Cover>,
    densite: Densite,
}

#[test]
fn un_album_a_theme_est_relu_par_le_modele_d_avant() {
    let a = appliquer_theme(&album(), &clair(), &faces());
    let texte = serde_json::to_string(&a).unwrap();
    assert!(texte.contains("\"theme\":\"essai-clair\""));
    let ancien: AlbumDAvant = serde_json::from_str(&texte).expect("ignore ce qu'il ne connaît pas");
    assert_eq!(ancien.title, "Corse");
    assert_eq!(ancien.spreads[0].fond_gauche.as_deref(), Some("#f3ead8"));
    assert_eq!(ancien.police, faces().texte);
    assert_eq!(ancien.cover.unwrap().fond.as_deref(), Some("#f3ead8"));
    assert_eq!(ancien.densite, Densite::Aeree);
    // Le schéma n'a pas bougé : aucun champ de ce fichier ne demande une montée.
    assert_eq!(a.version, crate::model::SCHEMA);
    // Et le modèle d'aujourd'hui relit ce qu'il a écrit, à l'identique.
    let relu: Album = serde_json::from_str(&texte).unwrap();
    assert_eq!(json(&relu), json(&a));
}

/// **Le rendu ne lit jamais `album.theme`** : le même album, avec et sans le
/// nom, écrit le même PDF à l'octet.
#[test]
fn le_rendu_ne_lit_jamais_le_nom_du_theme() {
    use chrono::{Local, TimeZone};
    let stamp = Local.with_ymd_and_hms(2026, 11, 29, 11, 0, 0).unwrap();
    let rendre = |a: &Album| {
        let mut w = crate::pdf::PdfWriter::with_stamp(a, std::path::Path::new("."), stamp);
        for s in &a.spreads {
            w.add_spread(s, &[]).unwrap();
        }
        let p = std::env::temp_dir().join(format!(
            "booklibre-theme-{}-{:?}.pdf",
            std::process::id(),
            std::thread::current().id()
        ));
        w.save(&p).unwrap();
        let o = std::fs::read(&p).unwrap();
        let _ = std::fs::remove_file(&p);
        o
    };
    let mut a = appliquer_theme(&album(), &sobre(), &Faces::default());
    a.spreads
        .iter_mut()
        .for_each(|s| s.caption = Some("Chapitre".into()));
    let avec = rendre(&a);
    a.theme = None;
    let sans = rendre(&a);
    assert!(avec == sans, "le nom du thème a changé le PDF");
    // Et la sonde mord : le fond posé, lui, change le PDF.
    a.spreads.iter_mut().for_each(|s| s.fond_gauche = None);
    assert!(rendre(&a) != sans, "les fonds ne se voient pas dans le PDF");
}

// ---------------------------------------------------------------------------
// Les faces, le seul effet de bord
// ---------------------------------------------------------------------------

fn installee(chemin: std::path::PathBuf, famille: &str) -> crate::font::Installee {
    let data = std::fs::read(&chemin).unwrap();
    let mut face = crate::font::Face::parse(&data, 0).unwrap();
    face.famille = famille.into();
    crate::font::Installee { chemin, face }
}

#[test]
fn poser_polices_copie_les_faces_nommees_a_cote_de_l_album() {
    let dir = std::env::temp_dir().join(format!("booklibre-theme-faces-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let source = dir.join("source.ttf");
    std::fs::write(&source, crate::font::tests::face_latin1()).unwrap();
    let ins = vec![installee(source, "Essai Texte")];
    let t = theme(
        "deux.toml",
        "nom.fr = \"D\"\nnom.en = \"D\"\npolice.texte = \"essai texte\"\npolice.titres = \"Essai Texte\"\n",
    );
    let f = poser_polices(&dir, &t, &ins).unwrap();
    let texte = f.texte.expect("face du texte");
    let titres = f.titres.expect("face des titres");
    assert_eq!(texte.fichier, crate::font::POLICE_TTF);
    assert!(
        crate::font::fichier_objet_valide(&titres.fichier),
        "{}",
        titres.fichier
    );
    assert!(dir.join(&texte.fichier).is_file() && dir.join(&titres.fichier).is_file());

    // Une famille introuvable n'est pas une erreur : la face reste absente.
    let t2 = theme(
        "absente.toml",
        "nom.fr = \"A\"\nnom.en = \"A\"\npolice.texte = \"Nulle Part\"\n",
    );
    assert_eq!(poser_polices(&dir, &t2, &ins).unwrap(), Faces::default());
    let _ = std::fs::remove_dir_all(&dir);
}

/// **Décrire n'écrit rien et dit la même chose que poser** : c'est ce qui permet
/// de retirer un thème sans poser sa face à côté de l'album (T-s2), où elle
/// écraserait `police.ttf`, la face que la personne a peut-être choisie. Les
/// cinq thèmes livrés, sans aucune face installée.
#[test]
fn decrire_les_polices_est_poser_les_polices_sans_ecrire() {
    for t in themes() {
        let dir = std::env::temp_dir().join(format!(
            "booklibre-theme-decrire-{}-{}",
            t.id,
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let vues = decrire_polices(t, &[]).unwrap();
        assert_eq!(
            std::fs::read_dir(&dir).unwrap().count(),
            0,
            "{} : décrire n'écrit rien",
            t.id
        );
        let posees = poser_polices(&dir, t, &[]).unwrap();
        assert_eq!(vues, posees, "{}", t.id);
        assert!(vues.texte.is_some() || t.police_texte.is_none(), "{}", t.id);
        assert!(
            vues.titres.is_some() || t.police_titres.is_none(),
            "{}",
            t.id
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}

// ---------------------------------------------------------------------------
// La parité avec l'écran
// ---------------------------------------------------------------------------

/// Les cas que `theme.ts` doit rejouer. **Le moteur écrit la fixture, les deux
/// côtés la relisent** : ce test rougit quand le Rust change sans que la
/// fixture suive (`BOOKLIBRE_REGENERER=1 cargo test -p booklibre-core --lib
/// theme::tests::la_fixture_de_parite`), et `theme.test.ts` rougit quand le
/// miroir TypeScript s'écarte de ce que le moteur a écrit.
#[test]
fn la_fixture_de_parite_est_celle_du_moteur() {
    let t_clair = clair();
    let t_sobre = sobre();
    let t_rien = theme(
        "rien.toml",
        "nom.fr = \"R\"\nnom.en = \"R\"\ncouverture.fond = \"#222222\"\nlegendes = \"rien\"\ndensite = \"equilibree\"\n",
    );
    let t_propose = theme(
        "propose.toml",
        "nom.fr = \"P\"\nnom.en = \"P\"\npages.fonds = [\"#222222\", \"#333333\"]\npages.regle = \"aucun\"\n",
    );

    // Un album qui a déjà tout ce que le thème pose, d'une autre main.
    let mut habite = album();
    habite.title = "Habité".into();
    habite.police = Some(police("Ancienne"));
    habite.densite = Densite::Dense;
    habite.legendes = Some(Legendes {
        contenu: Mention::Date,
        date: FormatDate::Court,
        langue: crate::langue::Langue::En,
        meteo: true,
    });
    habite.cover = Some(Cover {
        title: "Un titre".into(),
        fond: Some("#abcdef".into()),
        ..Default::default()
    });
    habite.spreads[0].fond_gauche = Some("#ABCDEF".into());
    habite.spreads[3].fond_droite = Some("#ff0000".into());

    let pose_clair = appliquer_theme(&album(), &t_clair, &faces());
    // Ce que l'utilisateur a fait depuis la pose, pour le retrait.
    let mut retouche = pose_clair.clone();
    retouche.cover.as_mut().unwrap().fond = Some("#123456".into());
    retouche.spreads[1].fond_gauche = Some("#abcdef".into());
    retouche.densite = Densite::Dense;
    retouche.police = Some(police("Autre"));
    retouche.spreads[0].edited = true;

    let cas: Vec<(&str, Album, &Theme, Faces, Album)> = vec![
        ("alterne", album(), &t_clair, faces(), pose_clair.clone()),
        (
            "uni_sans_faces",
            album(),
            &t_sobre,
            Faces::default(),
            pose_clair.clone(),
        ),
        (
            "album_habite",
            habite.clone(),
            &t_clair,
            faces(),
            habite.clone(),
        ),
        (
            "retrait_apres_retouches",
            album(),
            &t_clair,
            faces(),
            retouche,
        ),
        (
            "rien_et_equilibree",
            habite.clone(),
            &t_rien,
            Faces::default(),
            appliquer_theme(&habite, &t_rien, &Faces::default()),
        ),
        (
            "propose_sans_pose",
            album(),
            &t_propose,
            Faces::default(),
            album(),
        ),
    ];
    let fixture: Vec<serde_json::Value> = cas
        .iter()
        .map(|(nom, album, theme, faces, a_retirer)| {
            serde_json::json!({
                "nom": nom,
                "theme": theme,
                "faces": faces,
                "album": album,
                "applique": appliquer_theme(album, theme, faces),
                "a_retirer": a_retirer,
                "retire": retirer_theme(a_retirer, theme, faces),
            })
        })
        .collect();
    let ecrit = serde_json::to_string_pretty(&fixture).unwrap() + "\n";
    let chemin = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../booklibre-app/src/theme.fixture.json");
    if std::env::var_os("BOOKLIBRE_REGENERER").is_some() {
        std::fs::write(&chemin, &ecrit).unwrap();
        return;
    }
    let committee = std::fs::read_to_string(&chemin)
        .expect("theme.fixture.json absente : BOOKLIBRE_REGENERER=1 la réécrit");
    // Comparé en valeurs, pas en octets : la copie extraite sous Windows
    // peut porter des fins de ligne CRLF sans que la fixture ait changé.
    let committee: serde_json::Value =
        serde_json::from_str(&committee).expect("theme.fixture.json illisible");
    assert!(
        committee == serde_json::Value::Array(fixture),
        "theme.fixture.json n'est plus celle du moteur : BOOKLIBRE_REGENERER=1 cargo test -p booklibre-core --lib theme::tests::la_fixture_de_parite"
    );
}

// ---------------------------------------------------------------------------
// Les thèmes de départ (T-s3)
// ---------------------------------------------------------------------------

/// Ce que dit le test des thèmes livrés quand le dossier et `FICHIERS`
/// divergent : **le fichier** qui manque d'un côté, nommé.
fn ecart_dossier(sur_disque: &[String], compiles: &[&str]) -> Option<String> {
    let mut m = Vec::new();
    for f in sur_disque {
        if !compiles.contains(&f.as_str()) {
            m.push(format!(
                "assets/themes/{f} n'est pas inscrit dans theme::FICHIERS (ajouter sa ligne include_str!)"
            ));
        }
    }
    for f in compiles {
        if !sur_disque.iter().any(|d| d == f) {
            m.push(format!("theme::FICHIERS cite {f}, absent de assets/themes"));
        }
    }
    (!m.is_empty()).then(|| m.join(" ; "))
}

#[test]
fn un_toml_pose_sans_etre_inscrit_est_nomme() {
    let disque = vec!["mariage.toml".to_string(), "oublie.toml".to_string()];
    let m = ecart_dossier(&disque, &["mariage.toml"]).expect("écart");
    assert!(m.contains("assets/themes/oublie.toml"), "{m}");
    assert!(!m.contains("mariage"), "{m}");
    let m = ecart_dossier(&disque[..1], &["mariage.toml", "fantome.toml"]).expect("écart");
    assert!(m.contains("fantome.toml"), "{m}");
    assert!(ecart_dossier(&disque, &["mariage.toml", "oublie.toml"]).is_none());
}

const DEPART: [&str; 5] = [
    "mariage",
    "anniversaire",
    "vacances",
    "naissance",
    "famille",
];

/// Chaque identifiant de sticker d'un thème existe dans le pack **exposé** (jamais
/// le pack d'essai), sans doublon, et chaque sticker exposé est proposé par au
/// moins un thème : un dessin que nul thème ne range ne serait trouvé que dans
/// « Tous les stickers ».
#[test]
fn les_stickers_des_themes_existent_et_le_pack_est_range() {
    let exposes = crate::sticker::exposes();
    let mut rattaches = std::collections::HashSet::new();
    for t in themes() {
        let mut vus = std::collections::HashSet::new();
        for id in &t.stickers {
            assert!(
                exposes.iter().any(|s| &s.id == id),
                "{} : le sticker « {id} » n'est pas dans le pack exposé",
                t.id
            );
            assert!(vus.insert(id), "{} : « {id} » deux fois", t.id);
            rattaches.insert(id.as_str());
        }
    }
    for s in &exposes {
        assert!(
            rattaches.contains(s.id.as_str()),
            "le sticker « {} » n'est rangé par aucun thème",
            s.id
        );
    }
}

fn hex_de(c: &str) -> [f64; 3] {
    crate::couleur::parse(c).unwrap_or_else(|| panic!("couleur {c}"))
}

#[test]
fn les_cinq_themes_de_depart_sont_livres_et_contrastes() {
    let mut ids: Vec<&str> = themes().iter().map(|t| t.id.as_str()).collect();
    ids.sort();
    let mut attendu = DEPART.to_vec();
    attendu.sort();
    assert_eq!(ids, attendu);
    for t in themes() {
        assert!(
            t.stickers.len() >= 29,
            "{} : {} stickers, une trentaine au départ",
            t.id,
            t.stickers.len()
        );
        assert!(
            (3..=6).contains(&t.ornements.len()),
            "{} : {} ornements",
            t.id,
            t.ornements.len()
        );
        assert!(
            t.police_texte.is_some() && t.police_titres.is_some(),
            "{}",
            t.id
        );
        assert!(
            !t.pages_fonds.is_empty() && t.couverture_fond.is_some(),
            "{}",
            t.id
        );
        for f in &t.pages_fonds {
            let fond = hex_de(f);
            // Très pâle, et l'encre par défaut s'y lit.
            assert!(
                crate::couleur::luminance(fond) > 0.8,
                "{} : {f} trop soutenu",
                t.id
            );
            let c = crate::couleur::contraste(fond, crate::pdf::TEXT_INK);
            assert!(
                c >= crate::couleur::CONTRASTE_MIN,
                "{} : {f} contraste {c:.2}",
                t.id
            );
        }
        // Le titre de couverture : l'encre ou le papier, celle qui se lit.
        let fond = hex_de(t.couverture_fond.as_deref().unwrap());
        let encre = crate::couleur::encre_lisible(fond, crate::pdf::TEXT_INK, crate::cover::PAPER);
        let c = crate::couleur::contraste(fond, encre);
        assert!(
            c >= crate::couleur::CONTRASTE_MIN,
            "{} : couverture {c:.2}",
            t.id
        );
        // Le noir des règles : « alterne » a plus d'une couleur, « uni » une.
        match t.pages_regle {
            Some(Regle::Alterne) => assert!(t.pages_fonds.len() > 1, "{}", t.id),
            _ => {}
        }
        // « dense » n'est pas offerte.
        assert!(
            t.densite.map_or(true, |d| Densite::offertes().contains(&d)),
            "{}",
            t.id
        );
    }
}

/// D5 : une machine sans aucune face installée résout toutes les familles des
/// cinq thèmes, parce que les six faces sont dans le binaire.
#[test]
fn sans_face_installee_les_cinq_themes_resolvent_toutes_leurs_familles() {
    for t in themes() {
        let dir = std::env::temp_dir().join(format!(
            "booklibre-theme-embarquees-{}-{}",
            std::process::id(),
            t.id
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let f = poser_polices(&dir, t, &[]).unwrap();
        let texte = f.texte.unwrap_or_else(|| panic!("{} : texte", t.id));
        let titres = f.titres.unwrap_or_else(|| panic!("{} : titres", t.id));
        assert!(dir.join(&texte.fichier).is_file() && dir.join(&titres.fichier).is_file());
        assert!(
            crate::font::fichier_objet_valide(&titres.fichier),
            "{}",
            titres.fichier
        );
        // La face posée est lisible par le moteur d'écriture.
        crate::font::Embarquee::depuis(std::fs::read(dir.join(&texte.fichier)).unwrap(), 0)
            .unwrap_or_else(|c| panic!("{} texte : {c}", t.id));
        crate::font::Embarquee::depuis(std::fs::read(dir.join(&titres.fichier)).unwrap(), 0)
            .unwrap_or_else(|c| panic!("{} titres : {c}", t.id));
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// Les faces embarquées passent avant celles de la machine : une « EB
/// Garamond » installée ne change pas le fichier posé.
#[test]
fn les_faces_embarquees_passent_avant_les_installees() {
    let dir = std::env::temp_dir().join(format!("booklibre-theme-avant-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let source = dir.join("source.ttf");
    std::fs::write(&source, crate::font::tests::face_latin1()).unwrap();
    let ins = vec![installee(source, "EB Garamond")];
    let t = par_id("mariage").unwrap();
    let f = poser_polices(&dir, t, &ins).unwrap();
    let posee = std::fs::read(dir.join(&f.texte.unwrap().fichier)).unwrap();
    let face = crate::font::Face::parse(&posee, 0).unwrap();
    assert_eq!(face.postscript, "EBGaramond-Regular");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Chaque famille citée par un thème est dans la table, une seule fois, et
/// chaque face de la table a sa licence à côté.
#[test]
fn les_six_faces_sont_dans_la_table_avec_leur_licence() {
    assert_eq!(FACES_EMBARQUEES.len(), 6);
    for t in themes() {
        for nom in [&t.police_texte, &t.police_titres].into_iter().flatten() {
            assert!(face_embarquee(nom).is_some(), "{} cite {nom}", t.id);
        }
    }
    let dossier = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/polices-themes");
    for (famille, octets) in FACES_EMBARQUEES {
        let face = crate::font::Face::parse(octets, 0).unwrap();
        assert!(face.embeddable(), "{famille}");
        assert!(
            ["àâçéèêëîïôœùûüÿ«»’–—…€"]
                .iter()
                .all(|cs| cs
                    .chars()
                    .all(|c| crate::font::Embarquee::depuis(octets.to_vec(), 0)
                        .unwrap()
                        .glyphes(&c.to_string())
                        .iter()
                        .all(|(_, o)| *o == c))),
            "{famille} : jeu français incomplet"
        );
    }
    for lic in [
        "cormorantgaramond",
        "ebgaramond",
        "fraunces",
        "nunito",
        "caveat",
        "worksans",
    ] {
        assert!(dossier.join(format!("{lic}.OFL.txt")).is_file(), "{lic}");
    }
}

// ---------------------------------------------------------------------------
// Reposer les fonds (T-s2) : ce qu'une recomposition rend à l'album à thème
// ---------------------------------------------------------------------------

/// **Mêmes règles que `appliquer_theme`, sur les fonds seuls** : `alterne` donne
/// la couleur `i % n` à la planche `i`, les planches prises en main ou
/// verrouillées gardent les leurs, et rien d'autre ne bouge.
#[test]
fn reposer_les_fonds_suit_la_regle_et_epargne_les_planches_gardees() {
    let mut a = album();
    a.spreads[3].fond_gauche = Some("#123456".into());
    let r = reposer_fonds(&a, &clair());
    for (i, c) in ["#f3ead8", "#e8efe6", "#1a1a1a"].iter().enumerate() {
        assert_eq!(r.spreads[i].fond_gauche.as_deref(), Some(*c));
        assert_eq!(r.spreads[i].fond_droite.as_deref(), Some(*c));
    }
    assert_eq!(
        r.spreads[3].fond_gauche.as_deref(),
        Some("#123456"),
        "éditée"
    );
    assert_eq!(r.spreads[3].fond_droite, None);
    assert_eq!(r.spreads[4].fond_gauche, None, "verrouillée");
    // Rien d'autre que les fonds : ni police, ni couverture, ni nom de thème.
    let mut sans = r.clone();
    for s in sans.spreads.iter_mut() {
        s.fond_gauche = None;
        s.fond_droite = None;
    }
    sans.spreads[3].fond_gauche = Some("#123456".into());
    assert_eq!(json(&sans), json(&a));
    // Et c'est exactement ce que `appliquer_theme` pose sur les planches.
    let pose = appliquer_theme(&a, &clair(), &Faces::default());
    assert_eq!(
        json(&r)["spreads"],
        json(&pose)["spreads"],
        "les fonds reposés sont ceux de la pose"
    );
}

/// `uni` pose la première couleur partout, `aucun` n'en pose aucune.
#[test]
fn reposer_les_fonds_uni_et_aucun() {
    let a = album();
    let r = reposer_fonds(&a, &sobre());
    assert!(r.spreads[..3]
        .iter()
        .all(|s| s.fond_gauche.as_deref() == Some("#222222")));
    let sans_palette = theme(
        "vide.toml",
        "nom.fr = \"V\"\nnom.en = \"V\"\npolice.texte = \"X\"\n",
    );
    assert_eq!(json(&reposer_fonds(&a, &sans_palette)), json(&a));
}

/// La création lit le thème **avant** la première composition : rythme et
/// mots sous les photos, dans la langue de l'interface sauf réglage demandé.
#[test]
fn la_creation_lit_la_densite_et_les_legendes_du_theme() {
    use crate::langue::Langue;
    let c = pour_la_creation(&clair(), None, Langue::En);
    assert_eq!(c.densite, Some(Densite::Aeree));
    let l = c.legendes.expect("le thème demande « lieu »");
    assert_eq!(
        (l.contenu, l.langue, l.meteo),
        (Mention::Lieu, Langue::En, false)
    );
    assert!(c.legendes_de_voyage_par_defaut);

    // Une case déjà cochée garde sa forme de date et sa langue : seul le contenu change.
    let deja = Legendes {
        contenu: Mention::Date,
        date: FormatDate::Court,
        langue: Langue::Fr,
        meteo: true,
    };
    let l = pour_la_creation(&clair(), Some(deja), Langue::En)
        .legendes
        .unwrap();
    assert_eq!(
        (l.contenu, l.date, l.langue, l.meteo),
        (Mention::Lieu, FormatDate::Court, Langue::Fr, true)
    );

    // Un thème sans réglage de légendes laisse celui de l'écran.
    let s = pour_la_creation(&sobre(), Some(deja), Langue::En);
    assert_eq!((s.densite, s.legendes), (None, Some(deja)));

    let rien = theme(
        "rien.toml",
        "nom.fr = \"R\"\nnom.en = \"R\"\nlegendes = \"rien\"\n",
    );
    let r = pour_la_creation(&rien, Some(deja), Langue::Fr);
    assert!(r.legendes.is_none() && !r.legendes_de_voyage_par_defaut);
}

// ---------------------------------------------------------------------------
// ⌘Z d'un changement de thème : la fiche revient, le fichier doit suivre (T-s2)
// ---------------------------------------------------------------------------

/// Écrit le livre d'un album (une planche vide) et rend les octets du PDF.
fn pdf_du_livre(dir: &std::path::Path, a: &Album) -> anyhow::Result<Vec<u8>> {
    let mut w = crate::pdf::PdfWriter::new(a, dir);
    w.add_spread(&a.spreads[0], &[])?;
    let out = dir.join("essai.pdf");
    w.save(&out)?;
    Ok(std::fs::read(out)?)
}

fn contient(octets: &[u8], mot: &str) -> bool {
    octets.windows(mot.len()).any(|w| w == mot.as_bytes())
}

/// **Thème X → thème Y → ⌘Z → l'export sort en X ; ⌘⇧Z → en Y.** Sans la
/// réparation, la fiche A et les octets B : le prévol bloque (`police_desaccord`),
/// le rendu refuse, rien ne sort dans une autre face que celle annoncée. Avec
/// elle, la copie nommée par son contenu remet le fichier, et le PDF est celui
/// du thème que la fiche annonce. Un accord ne change rien.
#[test]
fn un_desaccord_de_face_est_signale_refuse_puis_repare_dans_les_deux_sens() {
    let dir =
        std::env::temp_dir().join(format!("booklibre-theme-desaccord-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let x = par_id("mariage").unwrap();
    let y = par_id("vacances").unwrap();
    let fx = poser_polices(&dir, x, &[]).unwrap().texte.unwrap();
    let fy = poser_polices(&dir, y, &[]).unwrap().texte.unwrap();
    assert_ne!(fx.postscript, fy.postscript);

    let mut a = Album::new(
        "Essai",
        std::path::Path::new("."),
        Size { w: 210.0, h: 210.0 },
    );
    a.spreads.push(Spread::vide());
    crate::build::write_album_json(&dir, &a).unwrap();
    let profil = crate::printer::PrinterProfile::par_id("cloudprinter").unwrap();
    let regles = |a: &Album| -> Vec<(&'static str, bool)> {
        crate::build::write_album_json(&dir, a).unwrap();
        crate::prevol::prevol_album(&dir, profil)
            .unwrap()
            .defauts
            .iter()
            .filter(|d| d.regle == "police_desaccord")
            .map(|d| (d.regle, d.bloquant))
            .collect()
    };

    // Le fichier porte Y, la fiche dit Y : accord, rien ne change.
    a.police = Some(fy.clone());
    assert!(regles(&a).is_empty());
    assert_eq!(
        crate::font::reparer_la_face(&dir, a.police.as_ref()).unwrap(),
        false
    );
    assert!(contient(&pdf_du_livre(&dir, &a).unwrap(), &fy.postscript));

    // ⌘Z : la fiche dit X, les octets sont Y.
    a.police = Some(fx.clone());
    assert_eq!(
        regles(&a),
        vec![("police_desaccord", true)],
        "le prévol bloque"
    );
    let refus = pdf_du_livre(&dir, &a).expect_err("le rendu refuse");
    assert!(format!("{refus}").contains("police_desaccord"), "{refus}");
    // Réparation : la copie de X remet le fichier ; le PDF sort en X.
    assert!(crate::font::reparer_la_face(&dir, a.police.as_ref()).unwrap());
    assert!(regles(&a).is_empty());
    let pdf = pdf_du_livre(&dir, &a).unwrap();
    assert!(contient(&pdf, &fx.postscript) && !contient(&pdf, &fy.postscript));

    // ⌘⇧Z : la fiche dit Y, les octets sont X ; la copie de Y le remet.
    a.police = Some(fy.clone());
    assert_eq!(regles(&a), vec![("police_desaccord", true)]);
    assert!(crate::font::reparer_la_face(&dir, a.police.as_ref()).unwrap());
    let pdf = pdf_du_livre(&dir, &a).unwrap();
    assert!(contient(&pdf, &fy.postscript) && !contient(&pdf, &fx.postscript));

    // Une fiche dont aucune copie ne porte la face : rien n'est inventé.
    let mut inconnue = fx.clone();
    inconnue.postscript = "Inconnue-Regular".into();
    a.police = Some(inconnue);
    assert!(!crate::font::reparer_la_face(&dir, a.police.as_ref()).unwrap());
    assert_eq!(regles(&a), vec![("police_desaccord", true)]);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Poser un thème est tout ou rien : une seconde face qui échoue ne laisse pas la
/// première posée (`police.ttf` écrasé sans pas d'annulation qui le dise).
#[test]
fn poser_un_theme_est_tout_ou_rien() {
    let dir = std::env::temp_dir().join(format!("booklibre-theme-atomique-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let source = dir.join("source.ttf");
    std::fs::write(&source, crate::font::tests::face_latin1()).unwrap();
    let bonne = installee(source.clone(), "Essai Texte");
    // Une face « installée » dont le fichier a disparu : la lecture échoue.
    let disparue = dir.join("disparue.ttf");
    std::fs::write(&disparue, crate::font::tests::face_latin1()).unwrap();
    let perdue = installee(disparue.clone(), "Essai Titres");
    std::fs::remove_file(&disparue).unwrap();
    let t = theme(
        "deux.toml",
        "nom.fr = \"D\"\nnom.en = \"D\"\npolice.texte = \"Essai Texte\"\npolice.titres = \"Essai Titres\"\n",
    );
    assert!(poser_polices_atomique(&dir, &t, &[bonne.clone(), perdue]).is_err());
    let restes: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(
        restes,
        vec!["source.ttf".to_string()],
        "le disque est intact : {restes:?}"
    );
    // Et quand tout va bien, tout est posé.
    let t_texte = theme(
        "un.toml",
        "nom.fr = \"U\"\nnom.en = \"U\"\npolice.texte = \"Essai Texte\"\n",
    );
    let f = poser_polices_atomique(&dir, &t_texte, &[bonne]).unwrap();
    assert!(dir.join(&f.texte.unwrap().fichier).is_file());
    assert!(!dir.join(".theme-0.tmp").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Relecture CodeRabbit : `--theme` pose des faces dans le dossier de l'album
/// avant la composition ; si elle échoue, le dossier doit redevenir ce qu'il
/// était. L'instantané ne prend que les fichiers de face (`police*`, `objet-*`),
/// jamais `album.json` ni une photo.
#[test]
fn les_faces_d_un_dossier_se_restaurent_telles_qu_avant() {
    let dir = std::env::temp_dir().join(format!("booklibre-faces-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("police.ttf"), b"avant").unwrap();
    std::fs::write(dir.join("objet-X.ttf"), b"x").unwrap();
    std::fs::write(dir.join("album.json"), b"{}").unwrap();
    // Un fichier de face illisible (un dossier du même nom) est protégé : ni
    // retiré, ni écrasé.
    std::fs::create_dir_all(dir.join("police-illisible.ttf")).unwrap();
    let avant = instantane_des_polices(&dir);
    assert_eq!(avant.len(), 3, "ni album.json ni une photo");

    // Le thème a écrasé la face du texte, posé une autre, retiré une troisième.
    std::fs::write(dir.join("police.ttf"), b"apres").unwrap();
    std::fs::write(dir.join("objet-Y.ttf"), b"y").unwrap();
    std::fs::remove_file(dir.join("objet-X.ttf")).unwrap();
    std::fs::write(dir.join("album.json"), b"{\"neuf\":1}").unwrap();

    restaurer_les_polices(&dir, &avant);
    assert_eq!(std::fs::read(dir.join("police.ttf")).unwrap(), b"avant");
    assert_eq!(std::fs::read(dir.join("objet-X.ttf")).unwrap(), b"x");
    assert!(!dir.join("objet-Y.ttf").exists());
    assert!(
        dir.join("police-illisible.ttf").exists(),
        "l'illisible reste"
    );
    // Le reste du dossier n'est pas son affaire.
    assert_eq!(
        std::fs::read(dir.join("album.json")).unwrap(),
        b"{\"neuf\":1}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
