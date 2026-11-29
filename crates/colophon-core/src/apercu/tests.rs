use super::*;
use std::cell::RefCell;
use std::collections::VecDeque;

const ID: &str = "0123456789abcdef0123456789abcdef";
const JETON: &str = "f0e1d2c3b4a5968778695a4b3c2d1e0ff0e1d2c3b4a5968778695a4b3c2d1e0f";
const REV: &str = "abcdefabcdefabcdefabcdefabcdefab";
const INSTALLATION: &str = "9b1deb4d-3b7d-4bad-9bdd-2b0d7b3dcb6d";

/// Ce que le faux a reçu : méthode, URL, bearer, type, corps.
#[derive(Debug, Clone)]
struct Recu {
    methode: &'static str,
    url: String,
    bearer: Option<String>,
    type_mime: Option<String>,
    corps: Vec<u8>,
}

/// Un faux Worker : une réponse par appel, dans l'ordre, et tout ce qu'il a
/// reçu. Une réponse `Err` est une coupure de transport.
struct Faux {
    reponses: RefCell<VecDeque<Result<(u16, String), String>>>,
    recu: RefCell<Vec<Recu>>,
}

impl Faux {
    fn new(r: Vec<Result<(u16, String), String>>) -> Self {
        Faux {
            reponses: RefCell::new(r.into()),
            recu: RefCell::new(Vec::new()),
        }
    }
    fn ok(r: Vec<(u16, &str)>) -> Self {
        Self::new(r.into_iter().map(|(s, t)| Ok((s, t.to_string()))).collect())
    }
    fn prendre(
        &self,
        methode: &'static str,
        url: &str,
        bearer: Option<&Secret>,
        type_mime: Option<&str>,
        corps: Vec<u8>,
    ) -> Result<(u16, String), String> {
        self.recu.borrow_mut().push(Recu {
            methode,
            url: url.to_string(),
            bearer: bearer.map(|s| s.valeur().to_string()),
            type_mime: type_mime.map(str::to_string),
            corps,
        });
        self.reponses
            .borrow_mut()
            .pop_front()
            .expect("une réponse était prévue")
    }
    fn appels(&self) -> Vec<Recu> {
        self.recu.borrow().clone()
    }
}

impl Transport for Faux {
    fn get(&self, url: &str, bearer: Option<&Secret>) -> Result<(u16, String), String> {
        self.prendre("GET", url, bearer, None, Vec::new())
    }
    fn post_json(
        &self,
        url: &str,
        bearer: Option<&Secret>,
        corps: &Value,
    ) -> Result<(u16, String), String> {
        self.prendre("POST", url, bearer, None, corps.to_string().into_bytes())
    }
    fn put_fichier(
        &self,
        _: &crate::relais::Envoi<'_>,
        _: &dyn Fn(u64),
    ) -> Result<(u16, Option<String>), String> {
        unreachable!("l'aperçu ne pose aucun fichier du disque")
    }
    fn put_octets(
        &self,
        url: &str,
        bearer: &Secret,
        type_mime: &str,
        octets: &[u8],
    ) -> Result<(u16, String), String> {
        self.prendre("PUT", url, Some(bearer), Some(type_mime), octets.to_vec())
    }
    fn delete(&self, url: &str, bearer: &Secret) -> Result<(u16, String), String> {
        self.prendre("DELETE", url, Some(bearer), None, Vec::new())
    }
}

fn api<'a>(t: &'a Faux, mode: Mode) -> Apercus<'a> {
    Apercus {
        base: "https://api.exemple/",
        mode,
        transport: t,
        attente: Duration::ZERO,
    }
}

fn jeton() -> Secret {
    Secret::new(JETON)
}

fn fixture(nom: &str) -> Vec<u8> {
    std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("src/apercu/fixtures")
            .join(nom),
    )
    .unwrap()
}

fn page(id: &str) -> String {
    format!("https://share-sandbox.booklibre.app/{id}")
}

// ---- A21 : l'URL publique -----------------------------------------------------------

/// A21 : exactement le préfixe du mode et 32 chiffres hexadécimaux minuscules.
#[test]
fn l_url_publique_est_exactement_celle_du_mode() {
    assert!(url_publique(Mode::Sandbox, &page(ID)));
    assert!(url_publique(
        Mode::Reel,
        &format!("https://share.booklibre.app/{ID}")
    ));
    let mauvaises = [
        // l'hôte de l'autre mode
        format!("https://share.booklibre.app/{ID}"),
        // un autre hôte, dont un qui commence comme le bon
        format!("https://share-sandbox.booklibre.app.evil.example/{ID}"),
        format!("https://share-sandbox.booklibre.app@evil.example/{ID}"),
        format!("https://evil.example/{ID}"),
        // http, un chemin, une requête, un fragment, une barre de fin
        format!("http://share-sandbox.booklibre.app/{ID}"),
        format!("https://share-sandbox.booklibre.app/a/{ID}"),
        format!("https://share-sandbox.booklibre.app/{ID}?x=1"),
        format!("https://share-sandbox.booklibre.app/{ID}#x"),
        format!("https://share-sandbox.booklibre.app/{ID}/"),
        format!("https://share-sandbox.booklibre.app:8443/{ID}"),
        // des majuscules, trop court, trop long, pas hexadécimal, vide
        page(&ID.to_uppercase()),
        page(&ID[..31]),
        page(&format!("{ID}0")),
        page(&format!("{}g", &ID[..31])),
        page(""),
        "https://share-sandbox.booklibre.app/".to_string(),
        String::new(),
        // des blancs et des contrôles autour
        format!(" {}", page(ID)),
        format!("{} ", page(ID)),
        format!("{}\n", page(ID)),
    ];
    for m in &mauvaises {
        assert!(!url_publique(Mode::Sandbox, m), "{m:?} a passé");
    }
}

/// A21 : une adresse refusée n'est jamais rendue, par la publication comme par
/// la relecture.
#[test]
fn une_adresse_refusee_n_est_jamais_rendue() {
    for mauvaise in [
        "https://evil.example/0123456789abcdef0123456789abcdef",
        "https://share-sandbox.booklibre.app/0123456789ABCDEF0123456789abcdef",
    ] {
        let corps = format!(r#"{{"url":"{mauvaise}","expire_le":"2026-12-28T10:00:00.000Z"}}"#);
        let t = Faux::ok(vec![(200, &corps)]);
        assert_eq!(
            api(&t, Mode::Sandbox).publier(ID, &jeton(), REV),
            Err(Erreur::Url),
            "{mauvaise}"
        );
        let etat = format!(
            r#"{{"etat":"publie","url":"{mauvaise}","expire_le":"2026-12-28T10:00:00.000Z","revision":"{REV}","planches":3}}"#
        );
        let t = Faux::ok(vec![(200, &etat)]);
        assert_eq!(
            api(&t, Mode::Sandbox).lire_etat(ID, &jeton()),
            Err(Erreur::Url),
            "{mauvaise}"
        );
    }
}

#[test]
fn les_dates_d_expiration_ont_la_forme_du_serveur() {
    assert!(date_valide("2026-12-28T10:00:00.000Z"));
    for mauvaise in [
        "",
        "demain",
        "2026-12-28",
        "2026-12-28T10:00:00.000",
        "<b>2026-12-28T10:00:00.000Z</b>",
        "2026-12-28T10:00:00.000Zzzzzzzzzzzzzzzzzzz",
    ] {
        assert!(!date_valide(mauvaise), "{mauvaise:?}");
    }
}

// ---- le cycle, contre le faux -----------------------------------------------------------

/// Le cycle entier : créer, poser les images, publier, relire, mettre à jour,
/// supprimer. Le jeton ne part qu'en `Bearer`, jamais dans une URL ni un corps.
#[test]
fn le_cycle_entier_contre_un_faux_worker() {
    let corps_creation = format!(
        r#"{{"id":"{ID}","jeton":"{JETON}","revision":"{REV}","brouillon_expire_le":"2026-11-28T12:00:00.000Z"}}"#
    );
    let publie = format!(
        r#"{{"url":"{}","expire_le":"2026-12-28T10:00:00.000Z"}}"#,
        page(ID)
    );
    let etat = format!(
        r#"{{"etat":"publie","url":"{}","expire_le":"2026-12-28T10:00:00.000Z","revision":"{REV}","planches":2}}"#,
        page(ID)
    );
    let rev2 = "11111111111111111111111111111111";
    let t = Faux::ok(vec![
        (201, &corps_creation),
        (200, r#"{"nom":"couverture"}"#),
        (200, r#"{"nom":"social"}"#),
        (200, r#"{"nom":"0"}"#),
        (200, r#"{"nom":"1"}"#),
        (200, &publie),
        (200, &etat),
        (201, &format!(r#"{{"revision":"{rev2}"}}"#)),
        (204, ""),
    ]);
    let a = api(&t, Mode::Sandbox);
    let b = a.creer("Corse 2013", INSTALLATION, 2).unwrap();
    assert_eq!(b.id, ID);
    assert_eq!(b.revision, REV);
    // Le jeton rendu est un Secret : ni Debug ni Display ne le disent.
    assert!(!format!("{b:?}").contains(JETON));
    assert_eq!(format!("{}", b.jeton), "***");

    let jpeg = fixture("valide-baseline.jpg");
    let social = fixture("valide-social.jpg");
    a.televerser(ID, &b.jeton, REV, "couverture", &jpeg)
        .unwrap();
    a.televerser(ID, &b.jeton, REV, "social", &social).unwrap();
    a.televerser(ID, &b.jeton, REV, "0", &jpeg).unwrap();
    a.televerser(ID, &b.jeton, REV, "1", &jpeg).unwrap();
    let p = a.publier(ID, &b.jeton, REV).unwrap();
    assert_eq!(p.url, page(ID));
    assert_eq!(p.expire_le, "2026-12-28T10:00:00.000Z");
    let e = a.lire_etat(ID, &b.jeton).unwrap();
    assert_eq!((e.etat.as_str(), e.planches), ("publie", 2));
    assert_eq!(a.reviser(ID, &b.jeton, "Corse 2013", 2).unwrap(), rev2);
    a.supprimer(ID, &b.jeton).unwrap();

    let vus = t.appels();
    let attendu: Vec<(&str, String)> = vec![
        ("POST", "https://api.exemple/v1/previews".into()),
        (
            "PUT",
            format!("https://api.exemple/v1/previews/{ID}/revisions/{REV}/images/couverture"),
        ),
        (
            "PUT",
            format!("https://api.exemple/v1/previews/{ID}/revisions/{REV}/images/social"),
        ),
        (
            "PUT",
            format!("https://api.exemple/v1/previews/{ID}/revisions/{REV}/images/0"),
        ),
        (
            "PUT",
            format!("https://api.exemple/v1/previews/{ID}/revisions/{REV}/images/1"),
        ),
        (
            "POST",
            format!("https://api.exemple/v1/previews/{ID}/revisions/{REV}/publier"),
        ),
        ("GET", format!("https://api.exemple/v1/previews/{ID}")),
        (
            "POST",
            format!("https://api.exemple/v1/previews/{ID}/revisions"),
        ),
        ("DELETE", format!("https://api.exemple/v1/previews/{ID}")),
    ];
    let reel: Vec<(&str, String)> = vus.iter().map(|r| (r.methode, r.url.clone())).collect();
    assert_eq!(reel, attendu);
    // La création n'a pas de jeton à présenter ; tout le reste le porte.
    assert_eq!(vus[0].bearer, None);
    let creation: Value = serde_json::from_slice(&vus[0].corps).unwrap();
    assert_eq!(
        creation,
        json!({"titre":"Corse 2013","installation":INSTALLATION,"planches":2})
    );
    for r in &vus[1..] {
        assert_eq!(r.bearer.as_deref(), Some(JETON), "{} {}", r.methode, r.url);
        assert!(!r.url.contains(JETON), "le jeton ne va jamais dans une URL");
        assert!(!String::from_utf8_lossy(&r.corps).contains(JETON));
    }
    for r in vus.iter().filter(|r| r.methode == "PUT") {
        assert_eq!(r.type_mime.as_deref(), Some("image/jpeg"));
    }
}

/// Une réponse dont l'identifiant, le jeton ou la révision n'a pas la forme du
/// contrat est refusée : l'identifiant entre dans les chemins suivants.
#[test]
fn une_creation_hors_contrat_est_refusee() {
    for corps in [
        format!(r#"{{"id":"../x","jeton":"{JETON}","revision":"{REV}"}}"#),
        format!(r#"{{"id":"{ID}","jeton":"court","revision":"{REV}"}}"#),
        format!(r#"{{"id":"{ID}","jeton":"{JETON}","revision":"x/y"}}"#),
        format!(
            r#"{{"id":"{}","jeton":"{JETON}","revision":"{REV}"}}"#,
            ID.to_uppercase()
        ),
        r#"{"id":1}"#.to_string(),
    ] {
        let t = Faux::ok(vec![(201, &corps)]);
        let e = api(&t, Mode::Sandbox)
            .creer("T", INSTALLATION, 1)
            .unwrap_err();
        assert!(matches!(e, Erreur::Reponse(_)), "{corps} → {e:?}");
        // Et l'erreur ne recopie pas le jeton.
        assert!(!format!("{e:?}").contains(JETON));
    }
}

#[test]
fn un_identifiant_garde_hors_forme_n_atteint_aucun_chemin() {
    let t = Faux::ok(vec![]);
    let a = api(&t, Mode::Sandbox);
    for id in ["../..", "a/b", "", &ID.to_uppercase()] {
        assert!(a.lire_etat(id, &jeton()).is_err());
        assert!(a.supprimer(id, &jeton()).is_err());
        assert!(a.reviser(id, &jeton(), "T", 1).is_err());
    }
    assert!(t.appels().is_empty(), "rien n'est parti");
}

// ---- les refus du serveur et du réseau -----------------------------------------------------

#[test]
fn les_refus_du_serveur_gardent_leur_code_et_rien_d_autre() {
    let cas = [
        (
            429,
            r#"{"erreur":"plafond_installation"}"#,
            "plafond_installation",
        ),
        (503, r#"{"erreur":"plafond_global"}"#, "plafond_global"),
        (404, r#"{"erreur":"introuvable"}"#, "introuvable"),
        (
            409,
            r#"{"erreur":"images_incompletes"}"#,
            "images_incompletes",
        ),
        (
            422,
            r#"{"erreur":"jpeg_invalide","raison":"app_segment"}"#,
            "jpeg_app_segment",
        ),
        (400, "<html>pas du json</html>", "illisible"),
        // un code qui n'est pas un mot fermé n'est pas relayé
        (
            400,
            r#"{"erreur":"<script>alert(1)</script>"}"#,
            "illisible",
        ),
    ];
    for (statut, corps, code) in cas {
        let t = Faux::ok(vec![(statut, corps)]);
        let e = api(&t, Mode::Sandbox).supprimer(ID, &jeton()).unwrap_err();
        assert_eq!(e.code(), code, "{corps}");
    }
}

#[test]
fn une_coupure_du_reseau_ne_recopie_pas_le_jeton() {
    let t = Faux::new(vec![Err(format!("connexion coupée, Bearer {JETON}"))]);
    let e = api(&t, Mode::Sandbox).supprimer(ID, &jeton()).unwrap_err();
    assert_eq!(e.code(), "reseau");
    assert!(!e.to_string().contains(JETON));
    assert!(!format!("{e:?}").contains(JETON));
}

// ---- les images : refus local, nouvelles tentatives ------------------------------------------

/// A22 : une image que le Worker refuserait n'est pas envoyée, et la raison
/// est celle du corpus.
#[test]
fn une_image_refusee_n_atteint_pas_le_reseau() {
    let t = Faux::ok(vec![]);
    let a = api(&t, Mode::Sandbox);
    for (fichier, raison) in [
        ("hostile-pas-jpeg.jpg", "pas_jpeg"),
        ("hostile-sof3.jpg", "sof_interdit"),
        ("hostile-octet-apres-eoi.jpg", "octets_apres_eoi"),
        ("hostile-65535.jpg", "dimensions_hors_limites"),
    ] {
        let e = a
            .televerser(ID, &jeton(), REV, "0", &fixture(fichier))
            .unwrap_err();
        assert_eq!(e.code(), format!("image_{raison}"), "{fichier}");
    }
    // L'image sociale se juge à sa taille.
    let e = a
        .televerser(ID, &jeton(), REV, "social", &fixture("valide-baseline.jpg"))
        .unwrap_err();
    assert_eq!(e.code(), "image_social_taille");
    assert!(t.appels().is_empty(), "aucun octet n'est parti");
}

/// Un APP1 EXIF venu du navigateur est retiré, et c'est le JPEG propre qui
/// part.
#[test]
fn l_image_envoyee_est_celle_que_le_nettoyage_rend() {
    let t = Faux::ok(vec![(200, "{}")]);
    let sale = fixture("hostile-app1-exif.jpg");
    api(&t, Mode::Sandbox)
        .televerser(ID, &jeton(), REV, "0", &sale)
        .unwrap();
    let envoye = &t.appels()[0].corps;
    assert!(envoye.len() < sale.len());
    assert!(jpeg::valider(envoye, false).is_ok());
}

/// Trois essais sur une coupure, un 5xx ou un 429, le même octet à chaque fois ;
/// jamais sur un 4xx ; et l'issue est celle du dernier essai.
#[test]
fn un_put_se_rejoue_sur_une_coupure_un_5xx_ou_un_429() {
    let jpg = fixture("valide-baseline.jpg");
    let coupure = || Err("Connection reset by peer".to_string());
    // Coupure, 503, puis ok : trois PUT identiques.
    let t = Faux::new(vec![
        coupure(),
        Ok((503, "{}".into())),
        Ok((200, "{}".into())),
    ]);
    api(&t, Mode::Sandbox)
        .televerser(ID, &jeton(), REV, "3", &jpg)
        .unwrap();
    let vus = t.appels();
    assert_eq!(vus.len(), 3);
    assert!(vus
        .iter()
        .all(|r| r.url == vus[0].url && r.corps == vus[0].corps));
    assert!(vus.iter().all(|r| r.bearer.as_deref() == Some(JETON)));

    // 429 deux fois, ok.
    let t = Faux::new(vec![
        Ok((429, "{}".into())),
        Ok((429, "{}".into())),
        Ok((200, "{}".into())),
    ]);
    assert!(api(&t, Mode::Sandbox)
        .televerser(ID, &jeton(), REV, "3", &jpg)
        .is_ok());

    // Trois échecs : on s'arrête, avec le dernier.
    let t = Faux::new(vec![coupure(), coupure(), coupure()]);
    let e = api(&t, Mode::Sandbox)
        .televerser(ID, &jeton(), REV, "3", &jpg)
        .unwrap_err();
    assert_eq!(e.code(), "reseau");
    assert_eq!(t.appels().len(), ESSAIS as usize);
    let t = Faux::ok(vec![(503, r#"{"erreur":"plafond_global"}"#); 3]);
    let e = api(&t, Mode::Sandbox)
        .televerser(ID, &jeton(), REV, "3", &jpg)
        .unwrap_err();
    assert_eq!(e.code(), "plafond_global");
    assert_eq!(t.appels().len(), 3);

    // Un 4xx dit que l'image est à revoir : un seul essai.
    for (statut, corps) in [
        (422, r#"{"erreur":"jpeg_invalide","raison":"structure"}"#),
        (413, r#"{"erreur":"image_trop_grosse"}"#),
        (404, r#"{"erreur":"introuvable"}"#),
        (409, r#"{"erreur":"revision_close"}"#),
    ] {
        let t = Faux::ok(vec![(statut, corps)]);
        assert!(api(&t, Mode::Sandbox)
            .televerser(ID, &jeton(), REV, "3", &jpg)
            .is_err());
        assert_eq!(t.appels().len(), 1, "{statut}");
    }
}

/// L'attente double d'un essai à l'autre : 2 s, puis 4 s en vrai.
#[test]
fn l_attente_double_a_chaque_nouvelle_tentative() {
    let jpg = fixture("valide-baseline.jpg");
    let t = Faux::new(vec![
        Err("coupé".into()),
        Err("coupé".into()),
        Ok((200, "{}".into())),
    ]);
    let mut a = api(&t, Mode::Sandbox);
    a.attente = Duration::from_millis(30);
    let debut = std::time::Instant::now();
    a.televerser(ID, &jeton(), REV, "0", &jpg).unwrap();
    // 30 + 60 ms au moins.
    assert!(
        debut.elapsed() >= Duration::from_millis(90),
        "{:?}",
        debut.elapsed()
    );
}

// ---- le titre, l'adresse compilée ------------------------------------------------------------

#[test]
fn un_titre_que_le_worker_refuserait_n_est_pas_envoye() {
    let t = Faux::ok(vec![]);
    let a = api(&t, Mode::Sandbox);
    for titre in [
        "".to_string(),
        "a\u{0007}b".to_string(),
        "a\u{202e}b".to_string(),
        "x".repeat(121),
    ] {
        assert_eq!(a.creer(&titre, INSTALLATION, 3).unwrap_err(), Erreur::Titre);
    }
    assert_eq!(
        a.creer("ok", INSTALLATION, 0).unwrap_err(),
        Erreur::Planches(0)
    );
    assert_eq!(
        a.creer("ok", INSTALLATION, 121).unwrap_err(),
        Erreur::Planches(121)
    );
    assert!(t.appels().is_empty());
    // 120 points de code, en comptant ce qui pèse plusieurs octets.
    assert!(titre_valide(&"é".repeat(120)).is_ok());
    assert!(titre_valide(&"😀".repeat(120)).is_ok());
}

#[test]
fn l_adresse_compilee_suit_le_patron_du_relais() {
    assert_eq!(url_pour(true, false, None), Some(SANDBOX_API));
    assert_eq!(
        url_pour(true, false, Some("https://x.test")),
        Some(SANDBOX_API)
    );
    assert_eq!(url_pour(false, true, None), Some(SANDBOX_API));
    assert_eq!(
        url_pour(false, false, Some("https://share-api.booklibre.app")),
        Some("https://share-api.booklibre.app")
    );
    assert_eq!(url_pour(false, false, None), None);
    assert_eq!(mode_pour(true, false, None), Some(Mode::Sandbox));
    assert_eq!(mode_pour(false, true, None), Some(Mode::Sandbox));
    assert_eq!(
        mode_pour(false, false, Some("https://x.test")),
        Some(Mode::Reel)
    );
    assert_eq!(mode_pour(false, false, None), None);

    assert_eq!(reel_valide(None), Ok(None));
    assert_eq!(
        reel_valide(Some("https://share-api.booklibre.app")),
        Ok(Some("https://share-api.booklibre.app"))
    );
    for mauvais in [
        "http://share-api.booklibre.app",
        "https://",
        "share-api.booklibre.app",
        "https://share-api.booklibre.app/",
        "https://share-api.booklibre.app:443",
        "https://u:p@share-api.booklibre.app",
        "https://share-api.booklibre.app?x",
        "https://.booklibre.app",
        "https://booklibre..app",
        "https://booklibre.app.",
    ] {
        assert!(reel_valide(Some(mauvais)).is_err(), "{mauvais}");
    }
    assert!(apercu_unique(true, Some("https://x.test")).is_err());
    assert!(apercu_unique(false, Some("https://x.test")).is_ok());
    assert!(apercu_unique(true, None).is_ok());
    // Ce build : le gate tourne en debug, sur le sandbox.
    assert_eq!(APERCU_URL, Some(SANDBOX_API));
    assert_eq!(APERCU_MODE, Some(Mode::Sandbox));
}

// ---- le User-Agent -----------------------------------------------------------------------------

/// Cloudflare refuse (1010) un client sans `User-Agent` reconnaissable : le
/// transport réel en pose un, `Booklibre/<version>`, sur chacun des quatre
/// verbes. Un serveur local lit la requête telle qu'elle part, sans réseau.
#[test]
fn chaque_appel_du_transport_reel_porte_un_user_agent_booklibre() {
    use std::io::{Read, Write};
    let ecoute = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = ecoute.local_addr().unwrap().port();
    let serveur = std::thread::spawn(move || {
        let mut vus = Vec::new();
        for _ in 0..4 {
            let (mut s, _) = ecoute.accept().unwrap();
            let mut tampon = Vec::new();
            let mut morceau = [0u8; 4096];
            // Jusqu'à la fin des en-têtes.
            while !tampon.windows(4).any(|w| w == b"\r\n\r\n") {
                let n = s.read(&mut morceau).unwrap();
                if n == 0 {
                    break;
                }
                tampon.extend_from_slice(&morceau[..n]);
            }
            // Puis le corps annoncé, en entier : sous Windows, fermer un socket
            // qui garde des octets non lus envoie un RST, et le client le reçoit
            // avant la réponse (os error 10053).
            let fin = tampon
                .windows(4)
                .position(|w| w == b"\r\n\r\n")
                .map_or(tampon.len(), |i| i + 4);
            let entetes = String::from_utf8_lossy(&tampon[..fin]).to_string();
            let longueur: usize = entetes
                .lines()
                .find_map(|l| {
                    let (nom, valeur) = l.split_once(':')?;
                    nom.eq_ignore_ascii_case("content-length")
                        .then(|| valeur.trim().parse().unwrap())
                })
                .unwrap_or(0);
            let mut deja = tampon.len() - fin;
            while deja < longueur {
                let n = s.read(&mut morceau).unwrap();
                assert!(n > 0, "corps incomplet");
                deja += n;
            }
            vus.push(entetes);
            s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}")
                .unwrap();
        }
        vus
    });
    let reseau = crate::relais::Reseau::default();
    let base = format!("http://127.0.0.1:{port}/x");
    let s = jeton();
    reseau.get(&base, Some(&s)).unwrap();
    reseau.post_json(&base, Some(&s), &json!({})).unwrap();
    reseau.put_octets(&base, &s, "image/jpeg", b"abc").unwrap();
    reseau.delete(&base, &s).unwrap();
    let vus = serveur.join().unwrap();
    assert_eq!(vus.len(), 4);
    let attendu = format!("user-agent: Booklibre/{}", env!("CARGO_PKG_VERSION"));
    for (requete, verbe) in vus.iter().zip(["GET", "POST", "PUT", "DELETE"]) {
        assert!(requete.starts_with(verbe), "{requete}");
        let minuscule = requete.to_ascii_lowercase();
        assert!(
            minuscule.contains(&attendu.to_ascii_lowercase()),
            "{verbe} sans User-Agent Booklibre :\n{requete}"
        );
        assert!(
            minuscule.contains(&format!("authorization: bearer {JETON}")),
            "{verbe}"
        );
    }
}
