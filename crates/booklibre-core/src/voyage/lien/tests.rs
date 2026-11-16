//! Les tests du lecteur du lien. Aucun ne touche le réseau : un faux
//! transport rend des réponses écrites à la main (fixture synthétique, D14).

use super::*;
use serde_json::json;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

const V62: &str = include_str!("../fixtures/synthetique-v62.json");

fn fixture() -> Value {
    serde_json::from_str(V62).unwrap()
}

fn jpeg(l: u32, h: u32) -> Vec<u8> {
    let img = image::RgbImage::from_pixel(l, h, image::Rgb([120, 80, 40]));
    let mut out = std::io::Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Jpeg).unwrap();
    out.into_inner()
}

/// Un transport qui rend ce qu'on lui a posé et note chaque appel.
struct Faux {
    reponses: HashMap<String, (u16, Vec<u8>)>,
    appels: Mutex<Vec<String>>,
}

impl Faux {
    fn avec_voyage(json: &Value) -> Self {
        let mut f = Faux {
            reponses: HashMap::new(),
            appels: Mutex::new(Vec::new()),
        };
        for s in json["steps"].as_array().into_iter().flatten() {
            for m in s["media"].as_array().into_iter().flatten() {
                if m["type"] == 0 {
                    f.reponses.insert(
                        m["large_thumbnail_path"].as_str().unwrap().to_string(),
                        (200, jpeg(12, 8)),
                    );
                }
            }
        }
        f
    }
    fn api(mut self, id: u64, jeton: Option<&str>, statut: u16, corps: Vec<u8>) -> Self {
        self.reponses.insert(url_api(id, jeton), (statut, corps));
        self
    }
}

fn url_api(id: u64, jeton: Option<&str>) -> String {
    let mut u = format!("{API}/trips/{id}?polarsteps_api_version={VERSION_API}");
    if let Some(j) = jeton {
        u.push_str(&format!("&s={j}"));
    }
    u
}

impl Transport for Faux {
    fn get(&self, url: &str, _plafond: u64) -> Result<Reponse, String> {
        self.appels.lock().unwrap().push(url.to_string());
        match self.reponses.get(url) {
            Some((statut, corps)) => Ok(Reponse {
                statut: *statut,
                corps: corps.clone(),
            }),
            None => Err("pas de route".into()),
        }
    }
}

fn dossier(nom: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("booklibre-voyage-{nom}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

fn reglages() -> Reglages {
    Reglages {
        limites: Limites {
            reponse: 1 << 20,
            etapes: 100,
            photos: 100,
            photo: 1 << 20,
            total: 1 << 24,
            trace: 1000,
        },
        pause: Duration::ZERO,
        attente: Duration::ZERO,
        simultanes: SIMULTANES,
    }
}

fn format_attendu<T: std::fmt::Debug>(r: Result<T, Erreur>) -> String {
    match r {
        Err(Erreur::Format(m)) => m,
        autre => panic!("attendu Erreur::Format, reçu {autre:?}"),
    }
}

// ---- l'adresse ---------------------------------------------------------------

#[test]
fn l_adresse_se_lit_avec_et_sans_jeton() {
    let a = analyser_url("https://www.polarsteps.com/quelquun/1234567-un-voyage-invente").unwrap();
    assert_eq!(
        a,
        Lien {
            id: 1234567,
            jeton: None
        }
    );
    let b = analyser_url("https://polarsteps.com/quelquun/4242-un-voyage?s=ab12-CD_34").unwrap();
    assert_eq!(
        b,
        Lien {
            id: 4242,
            jeton: Some("ab12-CD_34".into())
        }
    );
    let c = analyser_url("  https://www.polarsteps.com/q/4242?utm=x&s=zz9  ").unwrap();
    assert_eq!(
        c,
        Lien {
            id: 4242,
            jeton: Some("zz9".into())
        }
    );
}

#[test]
fn l_adresse_refuse_ce_qui_n_est_pas_un_voyage_polarsteps() {
    for mauvaise in [
        "http://www.polarsteps.com/q/4242-v",
        "https://www.polarsteps.com.evil.example/q/4242-v",
        "https://evil.example/www.polarsteps.com/q/4242-v",
        "https://user@www.polarsteps.com/q/4242-v",
        "https://www.polarsteps.com:8443/q/4242-v",
        "https://www.polarsteps.com/q",
        "https://www.polarsteps.com/q/abc-v",
        "https://www.polarsteps.com/q/4242-v?s=a b",
        "https://www.polarsteps.com/q/4242-v?s=%0d%0aX",
        "https://www.polarsteps.com/q/4242-v?s=",
        "https://www.polarsteps.com/q/99999999999999999999-v",
        "polarsteps.com/q/4242-v",
        "",
    ] {
        assert!(
            matches!(analyser_url(mauvaise), Err(Erreur::Url(_))),
            "{mauvaise:?} aurait dû être refusée"
        );
    }
}

#[test]
fn l_agent_dit_qui_l_envoie() {
    let ua = agent_utilisateur();
    assert_eq!(
        ua,
        format!(
            "Booklibre/{} (+https://booklibre.app)",
            env!("CARGO_PKG_VERSION")
        )
    );
}

// ---- la conversion -----------------------------------------------------------

#[test]
fn la_conversion_v62_remplit_le_modele() {
    let c = convertir(&fixture(), 4242, &limites_larges()).unwrap();
    let v = c.voyage;
    assert_eq!(v.version, 1);
    assert_eq!(v.titre, "Voyage synthétique");
    assert_eq!(
        v.resume.as_deref(),
        Some("Trois étapes écrites à la main 🌍")
    );
    assert_eq!(v.fuseau.as_deref(), Some("Europe/Paris"));
    assert_eq!(v.distance_km, Some(3210.5));
    assert_eq!(v.provenance.source, "polarsteps-lien");
    assert_eq!(v.provenance.reference.as_deref(), Some("4242"));
    assert_eq!(v.provenance.format.as_deref(), Some("api-62"));
    assert_eq!(v.etapes.len(), 3);

    let lyon = &v.etapes[0];
    assert_eq!(lyon.nom, "Lyon");
    assert_eq!(
        lyon.recit.as_deref(),
        Some("Départ 🎒 par la gare de Perrache."),
        "les émojis restent dans voyage.json"
    );
    assert_eq!(lyon.fuseau, "Europe/Paris");
    assert_eq!(lyon.lieu.code_pays.as_deref(), Some("FR"));
    assert_eq!(lyon.lieu.localite.as_deref(), Some("Lyon"));
    assert_eq!(
        lyon.meteo.as_ref().unwrap().condition.as_deref(),
        Some("rain")
    );
    assert_eq!(lyon.meteo.as_ref().unwrap().temperature, Some(12.5));
    assert_eq!(v.videos_ignorees, 1);
    assert_eq!(
        v.couverture.as_deref(),
        Some("e001-p01-aaaaaaaa.jpg"),
        "la couverture du voyage chez la source"
    );

    // Le nom choisi par la personne l'emporte sur le nom d'affichage.
    assert_eq!(v.etapes[1].nom, "Arrivée à Tunis");
    // Une condition inconnue est gardée telle quelle ; la température absente
    // ne devient pas zéro.
    let tunis = v.etapes[1].meteo.as_ref().unwrap();
    assert_eq!(tunis.condition.as_deref(), Some("tornado-of-frogs"));
    assert_eq!(tunis.temperature, None);
    // Ni condition ni température : pas de météo du tout.
    assert!(v.etapes[2].meteo.is_none());
    assert!(v.etapes[2].recit.is_none());
}

#[test]
fn les_photos_suivent_l_ordre_du_media_et_les_noms_sont_stables() {
    let c = convertir(&fixture(), 4242, &limites_larges()).unwrap();
    let lyon = &c.voyage.etapes[0];
    let noms: Vec<&str> = lyon.photos.iter().map(|p| p.fichier.as_str()).collect();
    // `order` 0 puis 1, alors que la réponse les donne à l'envers.
    assert_eq!(noms, ["e001-p01-aaaaaaaa.jpg", "e001-p02-bbbbbbbb.jpg"]);
    assert_eq!(
        c.voyage.etapes[1].photos[0].fichier,
        "e002-p01-dddddddd.jpg"
    );
    assert_eq!(c.a_prendre.len(), 3, "la vidéo n'est pas à prendre");
    assert!(c.a_prendre[0].url.ends_with("/a1.jpg"));
    // Deux conversions, les mêmes noms.
    let bis = convertir(&fixture(), 4242, &limites_larges()).unwrap();
    assert_eq!(bis.voyage.etapes[0].photos, lyon.photos);
}

#[test]
fn un_uuid_de_media_ne_sort_jamais_du_dossier() {
    let mut j = fixture();
    j["steps"][0]["media"][1]["uuid"] = json!("../../etc/passwd");
    let c = convertir(&j, 4242, &limites_larges()).unwrap();
    for p in c.voyage.etapes.iter().flat_map(|e| &e.photos) {
        assert!(
            !p.fichier.contains('/') && !p.fichier.contains(".."),
            "{}",
            p.fichier
        );
        assert!(p.fichier.starts_with('e') && p.fichier.ends_with(".jpg"));
    }
}

#[test]
fn les_pays_se_recomptent_depuis_les_etapes() {
    let c = convertir(&fixture(), 4242, &limites_larges()).unwrap();
    // `country_count` vaut 0 dans la réponse, comme sur le tour du monde mesuré.
    assert_eq!(c.voyage.pays, ["FR", "TN"]);
    assert_eq!(c.voyage.bilan().pays, 2);

    let mut j = fixture();
    j["country_count"] = json!(99);
    j["steps"][2]["location"]["country_code"] = json!("it");
    let c = convertir(&j, 4242, &limites_larges()).unwrap();
    assert_eq!(
        c.voyage.pays,
        ["FR", "TN", "IT"],
        "le compteur de la source est ignoré, les codes sont mis en majuscules"
    );

    // Le voyage réel mesuré rend « 00 » pour un lieu sans pays (en mer, en vol) :
    // ce n'est pas un pays.
    j["steps"][1]["location"]["country_code"] = json!("00");
    let c = convertir(&j, 4242, &limites_larges()).unwrap();
    assert_eq!(c.voyage.pays, ["FR", "IT"]);
}

#[test]
fn les_segments_gardent_le_mode_et_decodent_la_polyligne() {
    let v = convertir(&fixture(), 4242, &limites_larges())
        .unwrap()
        .voyage;
    // Le trajet prévu (`future_directions`) n'est pas un trajet fait.
    assert_eq!(v.segments.len(), 2);
    let vol = &v.segments[0];
    assert_eq!(vol.mode.as_deref(), Some("flight"));
    assert_eq!((vol.de, vol.a), (Some(0), Some(1)));
    assert_eq!(vol.polyligne.len(), 3);
    assert!(
        (vol.polyligne[0].lat - 38.5).abs() < 1e-9 && (vol.polyligne[0].lon + 120.2).abs() < 1e-9
    );
    assert!(
        (vol.polyligne[2].lat - 43.252).abs() < 1e-9
            && (vol.polyligne[2].lon + 126.453).abs() < 1e-9
    );
    // Le mode « none » ne dit rien ; une route illisible n'invente pas de points.
    let deuxieme = &v.segments[1];
    assert_eq!(deuxieme.mode, None);
    assert_eq!((deuxieme.de, deuxieme.a), (Some(1), None));
    assert!(deuxieme.polyligne.is_empty());
}

#[test]
fn la_trace_vient_des_zelda_steps() {
    let v = convertir(&fixture(), 4242, &limites_larges())
        .unwrap()
        .voyage;
    assert_eq!(v.trace.len(), 4);
    assert_eq!(v.trace[2].lat, 36.8);
    let b = v.bilan();
    assert!(b.trace_presente);
    assert_eq!(b.points_de_trace, 4);
}

#[test]
fn la_variante_70_sans_trace_se_signale() {
    let mut j = fixture();
    j.as_object_mut().unwrap().remove("zelda_steps");
    j["visited_countries"] = json!(["FR", "TN"]);
    j["most_recent_zelda_step"] = json!(null);
    let v = convertir(&j, 4242, &limites_larges()).unwrap().voyage;
    assert!(v.trace.is_empty());
    let b = v.bilan();
    assert!(!b.trace_presente);
    assert_eq!(b.points_de_trace, 0);
    assert!(b.to_string().contains("trace : absente"));
}

#[test]
fn ni_l_utilisateur_ni_les_compagnons_ne_sortent() {
    let c = convertir(&fixture(), 4242, &limites_larges()).unwrap();
    let texte = serde_json::to_string(&c.voyage).unwrap();
    for piege in ["PIEGE", "777", "778", "user", "buddies", "likes"] {
        assert!(
            !texte.contains(piege),
            "« {piege} » est sorti dans voyage.json : {texte}"
        );
    }
}

#[test]
fn bilan_des_photos_sous_le_repere() {
    let dir = dossier("bilan");
    let faux = Faux::avec_voyage(&fixture()).api(4242, None, 200, V62.as_bytes().to_vec());
    let v = importer(
        "https://www.polarsteps.com/q/4242-v",
        &dir,
        &faux,
        &reglages(),
        &|_, _| {},
    )
    .unwrap();
    let b = v.bilan();
    assert_eq!(
        (b.etapes, b.etapes_sans_photo, b.etapes_avec_meteo),
        (3, 1, 2)
    );
    assert_eq!(
        (b.photos, b.photos_sous_seuil, b.videos_ignorees),
        (3, 3, 1)
    );
    assert_eq!(v.etapes[0].photos[0].largeur, 12);
    assert_eq!(v.etapes[0].photos[0].hauteur, 8);
    let _ = std::fs::remove_dir_all(&dir);
}

// ---- le format inconnu : un échec franc, jamais un voyage à moitié rempli ----

#[test]
fn un_format_inconnu_est_refuse_franchement() {
    let cas: Vec<(&str, Box<dyn Fn(&mut Value)>)> = vec![
        ("pas un objet", Box::new(|j| *j = json!([1, 2]))),
        (
            "steps absent",
            Box::new(|j| {
                j.as_object_mut().unwrap().remove("steps");
            }),
        ),
        (
            "steps n'est plus une liste",
            Box::new(|j| j["steps"] = json!({"a": 1})),
        ),
        ("id d'un autre voyage", Box::new(|j| j["id"] = json!(1))),
        (
            "titre absent",
            Box::new(|j| {
                j.as_object_mut().unwrap().remove("name");
                j.as_object_mut().unwrap().remove("display_name");
            }),
        ),
        (
            "étape sans start_time",
            Box::new(|j| {
                j["steps"][1].as_object_mut().unwrap().remove("start_time");
            }),
        ),
        (
            "start_time devenu un nombre",
            Box::new(|j| j["steps"][1]["start_time"] = json!(1714730400)),
        ),
        (
            "étape sans lieu",
            Box::new(|j| {
                j["steps"][0].as_object_mut().unwrap().remove("location");
            }),
        ),
        (
            "latitude hors du monde",
            Box::new(|j| j["steps"][0]["location"]["lat"] = json!(123.0)),
        ),
        (
            "étape sans fuseau",
            Box::new(|j| {
                j["steps"][0].as_object_mut().unwrap().remove("timezone_id");
            }),
        ),
        (
            "étape sans nom",
            Box::new(|j| {
                let e = j["steps"][0].as_object_mut().unwrap();
                e.remove("name");
                e.remove("display_name");
            }),
        ),
        (
            "media n'est plus une liste",
            Box::new(|j| j["steps"][0]["media"] = json!("x")),
        ),
        (
            "photo sans vignette",
            Box::new(|j| {
                j["steps"][0]["media"][0]
                    .as_object_mut()
                    .unwrap()
                    .remove("large_thumbnail_path");
            }),
        ),
        (
            "type de média inconnu",
            Box::new(|j| j["steps"][0]["media"][0]["type"] = json!(7)),
        ),
        (
            "vignette hors de Polarsteps",
            Box::new(|j| {
                j["steps"][0]["media"][0]["large_thumbnail_path"] =
                    json!("https://evil.example/a.jpg")
            }),
        ),
        (
            "vignette en http",
            Box::new(|j| {
                j["steps"][0]["media"][0]["large_thumbnail_path"] =
                    json!("http://media.prod.polarsteps.com/a.jpg")
            }),
        ),
        (
            "vignette qui ne dit pas son format",
            Box::new(|j| {
                j["steps"][0]["media"][0]["large_thumbnail_path"] =
                    json!("https://media.prod.polarsteps.com/a")
            }),
        ),
        (
            "point de trace sans heure",
            Box::new(|j| {
                j["zelda_steps"][1].as_object_mut().unwrap().remove("time");
            }),
        ),
        (
            "zelda_steps n'est plus une liste",
            Box::new(|j| j["zelda_steps"] = json!("x")),
        ),
    ];
    for (nom, mutation) in cas {
        let mut j = fixture();
        mutation(&mut j);
        match convertir(&j, 4242, &limites_larges()) {
            Err(Erreur::Format(m)) => {
                let phrase = Erreur::Format(m).to_string();
                assert!(phrase.contains("passe par l'export"), "{nom} : {phrase}");
            }
            autre => panic!(
                "{nom} : attendu Erreur::Format, reçu {:?}",
                autre.map(|c| c.voyage.titre)
            ),
        }
    }
}

#[test]
fn un_format_inconnu_n_ecrit_rien() {
    let dir = dossier("format");
    let mut j = fixture();
    j["steps"][1].as_object_mut().unwrap().remove("start_time");
    let faux = Faux::avec_voyage(&fixture()).api(4242, None, 200, serde_json::to_vec(&j).unwrap());
    let r = importer(
        "https://www.polarsteps.com/q/4242-v",
        &dir,
        &faux,
        &reglages(),
        &|_, _| {},
    );
    format_attendu(r);
    // Ni photo téléchargée, ni voyage.json.
    assert_eq!(
        faux.appels.lock().unwrap().len(),
        1,
        "seule la demande du voyage est partie"
    );
    assert!(!dir.join("voyage.json").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn une_reponse_qui_n_est_pas_du_json_est_un_format_inconnu() {
    let dir = dossier("pasjson");
    let faux =
        Faux::avec_voyage(&fixture()).api(4242, None, 200, b"<html>maintenance</html>".to_vec());
    format_attendu(importer(
        "https://www.polarsteps.com/q/4242-v",
        &dir,
        &faux,
        &reglages(),
        &|_, _| {},
    ));
    let _ = std::fs::remove_dir_all(&dir);
}

// ---- les plafonds ------------------------------------------------------------

#[test]
fn la_reponse_trop_grosse_est_refusee() {
    let dir = dossier("plafond-reponse");
    let corps = V62.as_bytes().to_vec();
    let faux = Faux::avec_voyage(&fixture()).api(4242, None, 200, corps.clone());
    let mut r = reglages();
    r.limites.reponse = corps.len() as u64 - 1;
    let e = importer(
        "https://www.polarsteps.com/q/4242-v",
        &dir,
        &faux,
        &r,
        &|_, _| {},
    )
    .unwrap_err();
    assert_eq!(e, Erreur::TropGros("la réponse du voyage"));
    // Pile à la taille, elle passe.
    r.limites.reponse = corps.len() as u64;
    importer(
        "https://www.polarsteps.com/q/4242-v",
        &dir,
        &faux,
        &r,
        &|_, _| {},
    )
    .unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn la_photo_trop_grosse_est_refusee() {
    let dir = dossier("plafond-photo");
    let faux = Faux::avec_voyage(&fixture()).api(4242, None, 200, V62.as_bytes().to_vec());
    let taille = jpeg(12, 8).len() as u64;
    let mut r = reglages();
    r.limites.photo = taille - 1;
    let e = importer(
        "https://www.polarsteps.com/q/4242-v",
        &dir,
        &faux,
        &r,
        &|_, _| {},
    )
    .unwrap_err();
    assert_eq!(e, Erreur::TropGros("une photo"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn le_total_des_photos_est_plafonne() {
    let dir = dossier("plafond-total");
    let faux = Faux::avec_voyage(&fixture()).api(4242, None, 200, V62.as_bytes().to_vec());
    let taille = jpeg(12, 8).len() as u64;
    let mut r = reglages();
    r.limites.total = taille * 2;
    let e = importer(
        "https://www.polarsteps.com/q/4242-v",
        &dir,
        &faux,
        &r,
        &|_, _| {},
    )
    .unwrap_err();
    assert_eq!(e, Erreur::TropGros("le total des photos"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn trop_d_etapes_ou_de_photos_ou_de_points_sont_refuses_avant_toute_photo() {
    let mut l = limites_larges();
    l.etapes = 2;
    assert_eq!(
        convertir(&fixture(), 4242, &l).err(),
        Some(Erreur::TropGros("le nombre d'étapes"))
    );
    let mut l = limites_larges();
    l.photos = 2;
    assert_eq!(
        convertir(&fixture(), 4242, &l).err(),
        Some(Erreur::TropGros("le nombre de photos"))
    );
    let mut l = limites_larges();
    l.trace = 3;
    assert_eq!(
        convertir(&fixture(), 4242, &l).err(),
        Some(Erreur::TropGros("la trace"))
    );
}

// ---- le réseau et le disque --------------------------------------------------

#[test]
fn le_jeton_part_tel_quel_et_ne_reste_nulle_part() {
    let dir = dossier("jeton");
    let jeton = "Zx-9_secretJETON";
    let faux = Faux::avec_voyage(&fixture()).api(4242, Some(jeton), 200, V62.as_bytes().to_vec());
    let v = importer(
        &format!("https://www.polarsteps.com/q/4242-v?s={jeton}"),
        &dir,
        &faux,
        &reglages(),
        &|_, _| {},
    )
    .unwrap();
    assert_eq!(faux.appels.lock().unwrap()[0], url_api(4242, Some(jeton)));
    // Les photos sont publiques : aucun jeton ne les accompagne.
    assert!(faux.appels.lock().unwrap()[1..]
        .iter()
        .all(|u| !u.contains(jeton)));
    let ecrit = std::fs::read_to_string(dir.join("voyage.json")).unwrap();
    assert!(!ecrit.contains(jeton) && !serde_json::to_string(&v).unwrap().contains(jeton));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn les_statuts_se_disent() {
    let dir = dossier("statuts");
    for (statut, attendu) in [(404u16, true), (403, true), (500, false)] {
        let faux = Faux::avec_voyage(&fixture()).api(4242, None, statut, b"{}".to_vec());
        let e = importer(
            "https://www.polarsteps.com/q/4242-v",
            &dir,
            &faux,
            &reglages(),
            &|_, _| {},
        )
        .unwrap_err();
        assert_eq!(
            e,
            Erreur::Statut {
                statut,
                quoi: "voyage"
            }
        );
        assert_eq!(e.to_string().contains("lien de partage"), attendu, "{e}");
    }
    // Une photo qui répond 403 arrête l'import : pas de voyage à moitié rempli.
    let mut faux = Faux::avec_voyage(&fixture()).api(4242, None, 200, V62.as_bytes().to_vec());
    faux.reponses.insert(
        "https://media.prod.polarsteps.com/user_images/steps/large_thumb/u_777/b2.jpg".into(),
        (403, vec![]),
    );
    let e = importer(
        "https://www.polarsteps.com/q/4242-v",
        &dir,
        &faux,
        &reglages(),
        &|_, _| {},
    )
    .unwrap_err();
    assert_eq!(
        e,
        Erreur::Statut {
            statut: 403,
            quoi: "une photo"
        }
    );
    assert!(!dir.join("voyage.json").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn une_photo_qui_n_est_pas_une_image_est_refusee() {
    let dir = dossier("pasimage");
    let mut faux = Faux::avec_voyage(&fixture()).api(4242, None, 200, V62.as_bytes().to_vec());
    faux.reponses.insert(
        "https://media.prod.polarsteps.com/user_images/steps/large_thumb/u_777/a1.jpg".into(),
        (200, b"<html>".to_vec()),
    );
    let e = importer(
        "https://www.polarsteps.com/q/4242-v",
        &dir,
        &faux,
        &reglages(),
        &|_, _| {},
    )
    .unwrap_err();
    assert!(matches!(e, Erreur::Photo(_)), "{e:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn l_import_ecrit_les_photos_et_un_voyage_json_qui_se_relit() {
    let dir = dossier("complet");
    let faux = Faux::avec_voyage(&fixture()).api(4242, None, 200, V62.as_bytes().to_vec());
    let progres = RefCell::new(Vec::new());
    // Un seul fil : l'ordre des appels est celui de la liste.
    let un_fil = Reglages {
        simultanes: 1,
        ..reglages()
    };
    let v = importer(
        "https://www.polarsteps.com/q/4242-v",
        &dir,
        &faux,
        &un_fil,
        &|f, t| progres.borrow_mut().push((f, t)),
    )
    .unwrap();
    assert_eq!(*progres.borrow(), [(1, 3), (2, 3), (3, 3)]);
    for p in v.etapes.iter().flat_map(|e| &e.photos) {
        assert!(dir.join(&p.fichier).is_file(), "{}", p.fichier);
    }
    assert!(!std::fs::read_dir(&dir).unwrap().any(|e| e
        .unwrap()
        .file_name()
        .to_string_lossy()
        .ends_with(".part")));
    // L'aller-retour : ce qui est écrit, relu, est le voyage rendu.
    assert_eq!(crate::voyage::lire(&dir).unwrap(), v);
    // La demande du voyage, puis les trois photos, dans l'ordre.
    let appels = faux.appels.lock().unwrap();
    assert_eq!(appels.len(), 4);
    assert_eq!(appels[0], url_api(4242, None));
    assert!(
        appels[1].ends_with("/a1.jpg")
            && appels[2].ends_with("/b2.jpg")
            && appels[3].ends_with("/d4.jpg")
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn reprendre_un_import_ne_retelecharge_pas_les_photos_deja_la() {
    let dir = dossier("reprise");
    let faux = Faux::avec_voyage(&fixture()).api(4242, None, 200, V62.as_bytes().to_vec());
    let un = importer(
        "https://www.polarsteps.com/q/4242-v",
        &dir,
        &faux,
        &reglages(),
        &|_, _| {},
    )
    .unwrap();
    let faux2 = Faux::avec_voyage(&fixture()).api(4242, None, 200, V62.as_bytes().to_vec());
    let deux = importer(
        "https://www.polarsteps.com/q/4242-v",
        &dir,
        &faux2,
        &reglages(),
        &|_, _| {},
    )
    .unwrap();
    assert_eq!(un, deux);
    assert_eq!(
        faux2.appels.lock().unwrap().len(),
        1,
        "seule la demande du voyage repart"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn la_pause_separe_les_requetes() {
    let dir = dossier("pause");
    let faux = Faux::avec_voyage(&fixture()).api(4242, None, 200, V62.as_bytes().to_vec());
    let mut r = reglages();
    r.simultanes = 1;
    r.pause = Duration::from_millis(40);
    let t0 = std::time::Instant::now();
    importer(
        "https://www.polarsteps.com/q/4242-v",
        &dir,
        &faux,
        &r,
        &|_, _| {},
    )
    .unwrap();
    // 4 requêtes sur un fil, 3 pauses entre elles.
    assert!(
        t0.elapsed() >= Duration::from_millis(120),
        "{:?}",
        t0.elapsed()
    );
    let _ = std::fs::remove_dir_all(&dir);
}

fn limites_larges() -> Limites {
    reglages().limites
}

// ---- le vrai réseau : à la main -----------------------------------------------

/// `BOOKLIBRE_LIEN_POLARSTEPS=<url> BOOKLIBRE_LIEN_VERS=/tmp/... cargo test -p
/// booklibre-core --release lien_reel -- --ignored --nocapture`
#[test]
#[ignore]
fn lien_reel() {
    let url = std::env::var("BOOKLIBRE_LIEN_POLARSTEPS").expect("BOOKLIBRE_LIEN_POLARSTEPS");
    let vers =
        std::path::PathBuf::from(std::env::var("BOOKLIBRE_LIEN_VERS").expect("BOOKLIBRE_LIEN_VERS"));
    assert!(
        vers.starts_with(std::env::temp_dir()) || vers.starts_with("/tmp"),
        "écrire hors du dépôt, sous /tmp"
    );
    let v = importer(
        &url,
        &vers,
        &Reseau::default(),
        &Reglages::default(),
        &|f, t| {
            if f % 100 == 0 || f == t {
                eprintln!("photo {f}/{t}");
            }
        },
    )
    .unwrap();
    println!("{}", v.bilan());
}

#[test]
fn sans_cover_photo_la_couverture_est_celle_que_la_premiere_etape_met_en_avant() {
    let mut j = fixture();
    j.as_object_mut().unwrap().remove("cover_photo");
    let v = convertir(&j, 4242, &limites_larges()).unwrap().voyage;
    assert_eq!(v.couverture.as_deref(), Some("e001-p02-bbbbbbbb.jpg"));
    // Ni l'un ni l'autre : pas de couverture, la composition choisit.
    j["steps"][0]
        .as_object_mut()
        .unwrap()
        .remove("cover_media_uuid");
    let v = convertir(&j, 4242, &limites_larges()).unwrap().voyage;
    assert_eq!(v.couverture, None);
}

// ---- la nouvelle tentative et l'annulation (P-s3) ----------------------------

/// Un transport qui joue d'abord des échecs scénarisés pour une adresse, puis
/// laisse le faux répondre. `Err` est une panne de réseau, `Ok(statut)` un
/// statut sans corps.
struct Capricieux {
    faux: Faux,
    avant: Mutex<HashMap<String, Vec<Result<u16, String>>>>,
}

impl Capricieux {
    fn new(faux: Faux) -> Self {
        Capricieux {
            faux,
            avant: Mutex::new(HashMap::new()),
        }
    }
    fn d_abord(self, url: &str, issues: Vec<Result<u16, String>>) -> Self {
        self.avant.lock().unwrap().insert(url.to_string(), issues);
        self
    }
    fn appels_de(&self, url: &str) -> usize {
        self.faux
            .appels
            .lock()
            .unwrap()
            .iter()
            .filter(|a| *a == url)
            .count()
    }
}

impl Transport for Capricieux {
    fn get(&self, url: &str, plafond: u64) -> Result<Reponse, String> {
        let prochaine = {
            let mut avant = self.avant.lock().unwrap();
            avant
                .get_mut(url)
                .filter(|v| !v.is_empty())
                .map(|v| v.remove(0))
        };
        match prochaine {
            Some(issue) => {
                self.faux.appels.lock().unwrap().push(url.to_string());
                issue.map(|statut| Reponse {
                    statut,
                    corps: Vec::new(),
                })
            }
            None => self.faux.get(url, plafond),
        }
    }
}

const ADRESSE: &str = "https://www.polarsteps.com/q/4242-v";

fn voyage_en_ligne() -> Faux {
    Faux::avec_voyage(&fixture()).api(4242, None, 200, V62.as_bytes().to_vec())
}

#[test]
fn un_5xx_ou_un_429_ou_une_panne_se_retente_puis_passe() {
    let dir = dossier("retente");
    let api = url_api(4242, None);
    let t = Capricieux::new(voyage_en_ligne()).d_abord(&api, vec![Ok(503), Ok(429)]);
    importer(ADRESSE, &dir, &t, &reglages(), &|_, _| {}).unwrap();
    assert_eq!(t.appels_de(&api), 3, "deux échecs puis la bonne réponse");
    let _ = std::fs::remove_dir_all(&dir);

    let dir = dossier("retente-reseau");
    let t = Capricieux::new(voyage_en_ligne())
        .d_abord(&api, vec![Err("connexion coupée".into()), Ok(500)]);
    importer(ADRESSE, &dir, &t, &reglages(), &|_, _| {}).unwrap();
    assert_eq!(t.appels_de(&api), 3);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn une_photo_se_retente_comme_le_voyage() {
    let dir = dossier("retente-photo");
    let faux = voyage_en_ligne();
    let photo = fixture()["steps"][0]["media"][0]["large_thumbnail_path"]
        .as_str()
        .unwrap()
        .to_string();
    let t = Capricieux::new(faux).d_abord(&photo, vec![Ok(502)]);
    importer(ADRESSE, &dir, &t, &reglages(), &|_, _| {}).unwrap();
    assert_eq!(t.appels_de(&photo), 2);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn trois_essais_au_plus_puis_l_erreur_du_dernier() {
    let dir = dossier("trois-essais");
    let api = url_api(4242, None);
    let t =
        Capricieux::new(voyage_en_ligne()).d_abord(&api, vec![Ok(503), Ok(503), Ok(503), Ok(503)]);
    let e = importer(ADRESSE, &dir, &t, &reglages(), &|_, _| {}).unwrap_err();
    assert_eq!(
        e,
        Erreur::Statut {
            statut: 503,
            quoi: "voyage"
        }
    );
    assert_eq!(e.genre(), "indisponible");
    assert_eq!(t.appels_de(&api), ESSAIS as usize);

    let t = Capricieux::new(voyage_en_ligne()).d_abord(&api, vec![Err("réseau".into()); 5]);
    let e = importer(ADRESSE, &dir, &t, &reglages(), &|_, _| {}).unwrap_err();
    assert_eq!(e.genre(), "reseau");
    assert_eq!(t.appels_de(&api), ESSAIS as usize);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn jamais_de_nouvelle_tentative_sur_un_4xx_ni_un_format_inconnu() {
    let dir = dossier("pas-de-retente");
    let api = url_api(4242, None);
    for statut in [400u16, 401, 403, 404, 410] {
        let t = Capricieux::new(voyage_en_ligne()).d_abord(&api, vec![Ok(statut), Ok(200)]);
        let e = importer(ADRESSE, &dir, &t, &reglages(), &|_, _| {}).unwrap_err();
        assert_eq!(
            e,
            Erreur::Statut {
                statut,
                quoi: "voyage"
            }
        );
        assert_eq!(t.appels_de(&api), 1, "{statut} ne se redemande pas");
    }
    // Un format inconnu : une seule demande, l'échec franc.
    let faux =
        Faux::avec_voyage(&fixture()).api(4242, None, 200, b"<html>maintenance</html>".to_vec());
    let e = importer(ADRESSE, &dir, &faux, &reglages(), &|_, _| {}).unwrap_err();
    assert_eq!(e.genre(), "format");
    assert_eq!(faux.appels.lock().unwrap().len(), 1);
    // Une photo refusée en 403 : une seule demande pour elle.
    let photo = fixture()["steps"][0]["media"][0]["large_thumbnail_path"]
        .as_str()
        .unwrap()
        .to_string();
    let t = Capricieux::new(voyage_en_ligne()).d_abord(&photo, vec![Ok(403)]);
    importer(ADRESSE, &dir, &t, &reglages(), &|_, _| {}).unwrap_err();
    assert_eq!(t.appels_de(&photo), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn l_attente_double_a_chaque_echec() {
    let dir = dossier("attente");
    let api = url_api(4242, None);
    let t = Capricieux::new(voyage_en_ligne()).d_abord(&api, vec![Ok(503), Ok(503)]);
    let mut r = reglages();
    r.attente = Duration::from_millis(30);
    let t0 = std::time::Instant::now();
    importer(ADRESSE, &dir, &t, &r, &|_, _| {}).unwrap();
    // 30 ms puis 60 ms avant les deux nouvelles tentatives.
    assert!(
        t0.elapsed() >= Duration::from_millis(90),
        "{:?}",
        t0.elapsed()
    );
    let _ = std::fs::remove_dir_all(&dir);
}

// ---- les photos en parallèle (décision d'Alexis du 15/11) ---------------------

/// La fixture, et `n` photos dans sa première étape (noms `m<k>.jpg`).
fn voyage_de(n: usize) -> Value {
    let mut j = fixture();
    let medias: Vec<Value> = (0..n)
        .map(|k| {
            json!({
                "uuid": format!("{:08x}-0000-4000-8000-000000000000", k + 1),
                "type": 0,
                "order": k,
                "large_thumbnail_path": format!("https://media.prod.polarsteps.com/user_images/steps/large_thumb/u_777/m{k}.jpg"),
            })
        })
        .collect();
    j["steps"][0]["media"] = Value::Array(medias);
    j
}

fn url_photo(k: usize) -> String {
    format!("https://media.prod.polarsteps.com/user_images/steps/large_thumb/u_777/m{k}.jpg")
}

/// Un transport qui mesure : requêtes de photos en vol (au départ de chacune),
/// maximum observé, et réponses scénarisées par adresse. Chaque photo dure un
/// peu, et pas la même durée : elles finissent dans le désordre.
struct Mesure {
    faux: Faux,
    delai_ms: u64,
    en_vol: AtomicUsize,
    max: AtomicUsize,
    departs: AtomicUsize,
    /// (rang de départ, requêtes en vol dont elle, au départ)
    journal: Mutex<Vec<(usize, usize)>>,
    /// Les statuts à rendre d'abord pour une adresse.
    scenario: Mutex<HashMap<String, Vec<u16>>>,
    /// Un délai de plus pour une adresse.
    lent: Mutex<HashMap<String, u64>>,
    /// Le nombre de départs au moment du premier 429 rendu.
    departs_au_429: AtomicUsize,
}

impl Mesure {
    fn new(json: &Value, delai_ms: u64) -> Self {
        Mesure {
            faux: Faux::avec_voyage(json).api(4242, None, 200, serde_json::to_vec(json).unwrap()),
            delai_ms,
            en_vol: AtomicUsize::new(0),
            max: AtomicUsize::new(0),
            departs: AtomicUsize::new(0),
            journal: Mutex::new(Vec::new()),
            scenario: Mutex::new(HashMap::new()),
            lent: Mutex::new(HashMap::new()),
            departs_au_429: AtomicUsize::new(usize::MAX),
        }
    }
    fn avec(self, url: String, statuts: Vec<u16>) -> Self {
        self.scenario.lock().unwrap().insert(url, statuts);
        self
    }
    fn lent(self, url: String, ms: u64) -> Self {
        self.lent.lock().unwrap().insert(url, ms);
        self
    }
    fn max(&self) -> usize {
        self.max.load(Ordering::SeqCst)
    }
}

impl Transport for Mesure {
    fn get(&self, url: &str, plafond: u64) -> Result<Reponse, String> {
        if url.starts_with(API) {
            return self.faux.get(url, plafond);
        }
        let vol = self.en_vol.fetch_add(1, Ordering::SeqCst) + 1;
        self.max.fetch_max(vol, Ordering::SeqCst);
        let rang = self.departs.fetch_add(1, Ordering::SeqCst);
        self.journal.lock().unwrap().push((rang, vol));
        let k: u64 = url
            .rsplit('/')
            .next()
            .and_then(|n| {
                n.trim_start_matches('m')
                    .trim_end_matches(".jpg")
                    .parse()
                    .ok()
            })
            .unwrap_or(0);
        let en_plus = self.lent.lock().unwrap().get(url).copied().unwrap_or(0);
        std::thread::sleep(Duration::from_millis(self.delai_ms + (k * 7) % 5 + en_plus));
        let scenarise = {
            let mut sc = self.scenario.lock().unwrap();
            sc.get_mut(url)
                .filter(|v| !v.is_empty())
                .map(|v| v.remove(0))
        };
        let r = match scenarise {
            Some(statut) => {
                if statut == 429 {
                    let _ = self.departs_au_429.compare_exchange(
                        usize::MAX,
                        self.departs.load(Ordering::SeqCst),
                        Ordering::SeqCst,
                        Ordering::SeqCst,
                    );
                }
                self.faux.appels.lock().unwrap().push(url.to_string());
                Ok(Reponse {
                    statut,
                    corps: Vec::new(),
                })
            }
            None => self.faux.get(url, plafond),
        };
        self.en_vol.fetch_sub(1, Ordering::SeqCst);
        r
    }
}

fn lire_dossier(dir: &std::path::Path) -> Vec<(String, Vec<u8>)> {
    let mut v: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| {
            let e = e.unwrap();
            (
                e.file_name().to_string_lossy().to_string(),
                std::fs::read(e.path()).unwrap(),
            )
        })
        .collect();
    v.sort();
    v
}

#[test]
fn quatre_photos_en_vol_au_plus_jamais_cinq() {
    let j = voyage_de(24);
    let dir = dossier("vol-4");
    let t = Mesure::new(&j, 10);
    importer(ADRESSE, &dir, &t, &reglages(), &|_, _| {}).unwrap();
    assert_eq!(t.max(), 4, "quatre en parallèle, pas plus, pas moins");
    let _ = std::fs::remove_dir_all(&dir);

    // Le nombre vient des réglages.
    let dir = dossier("vol-2");
    let t = Mesure::new(&j, 10);
    importer(
        ADRESSE,
        &dir,
        &t,
        &Reglages {
            simultanes: 2,
            ..reglages()
        },
        &|_, _| {},
    )
    .unwrap();
    assert_eq!(t.max(), 2);
    let _ = std::fs::remove_dir_all(&dir);

    // Zéro n'arrête rien : au moins un fil.
    let dir = dossier("vol-0");
    let t = Mesure::new(&j, 1);
    importer(
        ADRESSE,
        &dir,
        &t,
        &Reglages {
            simultanes: 0,
            ..reglages()
        },
        &|_, _| {},
    )
    .unwrap();
    assert_eq!(t.max(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn le_parallele_rend_le_meme_dossier_octet_pour_octet_et_une_progression_qui_ne_recule_pas() {
    let j = voyage_de(24);
    let total = convertir(&j, 4242, &limites_larges())
        .unwrap()
        .a_prendre
        .len();

    let seq = dossier("meme-seq");
    let v1 = importer(
        ADRESSE,
        &seq,
        &Mesure::new(&j, 0),
        &Reglages {
            simultanes: 1,
            ..reglages()
        },
        &|_, _| {},
    )
    .unwrap();

    let par = dossier("meme-par");
    let progres = RefCell::new(Vec::new());
    let v2 = importer(ADRESSE, &par, &Mesure::new(&j, 6), &reglages(), &|f, t| {
        progres.borrow_mut().push((f, t))
    })
    .unwrap();

    assert_eq!(v1, v2);
    let (a, b) = (lire_dossier(&seq), lire_dossier(&par));
    assert!(a.iter().any(|(n, _)| n == "voyage.json") && a.len() == total + 1);
    assert_eq!(a, b, "mêmes noms, mêmes octets, voyage.json compris");
    let attendu: Vec<_> = (1..=total).map(|n| (n, total)).collect();
    assert_eq!(*progres.borrow(), attendu, "n monte de un en un jusqu'à N");
    let _ = std::fs::remove_dir_all(&seq);
    let _ = std::fs::remove_dir_all(&par);
}

#[test]
fn annuler_en_plein_vol_ne_laisse_aucun_fichier_partiel_et_la_reprise_finit() {
    let j = voyage_de(40);
    let total = convertir(&j, 4242, &limites_larges())
        .unwrap()
        .a_prendre
        .len();
    let dir = dossier("annule-vol");
    let t = Mesure::new(&j, 8);
    let faites = std::cell::Cell::new(0usize);
    let e = importer_annulable(
        ADRESSE,
        &dir,
        &t,
        &reglages(),
        &|f, _| faites.set(f),
        &|| faites.get() >= 3,
    )
    .unwrap_err();
    assert_eq!(e, Erreur::Annule);
    assert!(
        !dir.join("voyage.json").exists(),
        "pas de voyage à moitié écrit"
    );
    let depart = t.departs.load(Ordering::SeqCst);
    assert!(
        depart < total,
        "{depart} départs sur {total} : l'annulation doit arrêter les départs"
    );
    let restes = lire_dossier(&dir);
    assert!(
        !restes.iter().any(|(n, _)| n.ends_with(".part")),
        "aucun .part"
    );
    for (n, _) in &restes {
        assert!(
            image::image_dimensions(dir.join(n)).is_ok(),
            "{n} est un fichier entier"
        );
    }
    // La reprise ne redemande que ce qui manque, et rend le dossier du séquentiel.
    let la = restes.len();
    let t2 = Mesure::new(&j, 0);
    let v = importer(ADRESSE, &dir, &t2, &reglages(), &|_, _| {}).unwrap();
    assert_eq!(t2.departs.load(Ordering::SeqCst), total - la);
    let ref_dir = dossier("annule-ref");
    let vref = importer(
        ADRESSE,
        &ref_dir,
        &Mesure::new(&j, 0),
        &Reglages {
            simultanes: 1,
            ..reglages()
        },
        &|_, _| {},
    )
    .unwrap();
    assert_eq!(v, vref);
    assert_eq!(lire_dossier(&dir), lire_dossier(&ref_dir));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&ref_dir);
}

#[test]
fn une_erreur_definitive_est_celle_de_la_premiere_photo_de_la_liste_comme_au_sequentiel() {
    let j = voyage_de(24);
    // Deux photos refusées : la 9e échoue la première à l'arrivée, la 5e (lente) est la première de la liste.
    for fils in [1, 4] {
        let dir = dossier("erreur-def");
        let t = Mesure::new(&j, 6)
            .avec(url_photo(5), vec![404])
            .lent(url_photo(5), 60)
            .avec(url_photo(9), vec![403]);
        let e = importer(
            ADRESSE,
            &dir,
            &t,
            &Reglages {
                simultanes: fils,
                ..reglages()
            },
            &|_, _| {},
        )
        .unwrap_err();
        assert_eq!(
            e,
            Erreur::Statut {
                statut: 404,
                quoi: "une photo"
            },
            "{fils} fil(s)"
        );
        assert_eq!(e.genre(), "statut");
        assert!(!dir.join("voyage.json").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn un_429_ralentit_tout_le_monde_une_requete_en_vol_au_plus() {
    let j = voyage_de(30);
    let dir = dossier("429");
    // La 4e photo : un 429, puis la bonne réponse à la nouvelle tentative.
    let t = Mesure::new(&j, 8).avec(url_photo(3), vec![429]);
    importer(ADRESSE, &dir, &t, &reglages(), &|_, _| {}).unwrap();
    let au_429 = t.departs_au_429.load(Ordering::SeqCst);
    assert!(au_429 < usize::MAX, "le 429 a bien été rendu");
    assert!(t.max() >= 3, "avant le 429, le parallèle tourne");
    // Passé un court délai de latence du signal, plus qu'une requête en vol.
    let tard: Vec<_> = t
        .journal
        .lock()
        .unwrap()
        .iter()
        .filter(|(rang, _)| *rang >= au_429 + 8)
        .copied()
        .collect();
    assert!(
        tard.len() >= 10,
        "assez de départs après le 429 pour juger : {}",
        tard.len()
    );
    assert!(
        tard.iter().all(|(_, vol)| *vol == 1),
        "après un 429, une requête à la fois : {tard:?}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn le_disque_plein_se_nomme() {
    let plein = std::io::Error::from(std::io::ErrorKind::StorageFull);
    assert_eq!(disque(&plein), Erreur::DisquePlein);
    assert_eq!(
        disque(&std::io::Error::from_raw_os_error(28)),
        Erreur::DisquePlein
    );
    assert_eq!(
        disque(&std::io::Error::from(std::io::ErrorKind::PermissionDenied)).genre(),
        "disque"
    );
    assert_eq!(Erreur::Url("x".into()).genre(), "url");
    assert_eq!(
        Erreur::Statut {
            statut: 404,
            quoi: "voyage"
        }
        .genre(),
        "prive"
    );
    assert_eq!(
        Erreur::Statut {
            statut: 404,
            quoi: "une photo"
        }
        .genre(),
        "statut"
    );
}
