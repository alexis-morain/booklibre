//! La lecture d'une tuile vectorielle (Mapbox Vector Tile 2.1), écrite à la
//! main : le strict protobuf qu'elle demande, et rien d'autre.
//!
//! **Une tuile est une donnée non fiable** : elle vient du réseau, puis d'un
//! dossier d'album que n'importe qui a pu fabriquer. Rien ici n'alloue sur la
//! foi d'un nombre lu (chaque point a coûté au moins deux octets), aucun
//! indice n'est suivi sans être vérifié, et tout ce qui déborde est un refus,
//! jamais une panique.

/// La valeur d'un attribut ; ce que le dessin ne lit pas reste `Autre`.
#[derive(Debug, Clone, PartialEq)]
pub enum Valeur {
    Texte(String),
    Nombre(f64),
    Vrai(bool),
    Autre,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Genre {
    /// Un nom à poser (K3) : un chemin d'un seul point.
    Point,
    Ligne,
    Surface,
}

#[derive(Debug, Clone)]
pub struct Objet {
    pub genre: Genre,
    attributs: Vec<(u32, u32)>,
    /// Les lignes, ou les anneaux d'une surface (sans leur point de retour),
    /// dans le repère de la tuile, `y` vers le bas.
    pub chemins: Vec<Vec<(i32, i32)>>,
}

#[derive(Debug, Clone)]
pub struct Couche {
    pub nom: String,
    pub etendue: u32,
    cles: Vec<String>,
    valeurs: Vec<Valeur>,
    pub objets: Vec<Objet>,
}

impl Couche {
    pub fn valeur(&self, o: &Objet, cle: &str) -> Option<&Valeur> {
        o.attributs
            .iter()
            .find(|(c, _)| self.cles.get(*c as usize).is_some_and(|k| k == cle))
            .and_then(|&(_, v)| self.valeurs.get(v as usize))
    }

    /// Un attribut texte, vide s'il manque.
    pub fn texte(&self, o: &Objet, cle: &str) -> &str {
        match self.valeur(o, cle) {
            Some(Valeur::Texte(t)) => t,
            _ => "",
        }
    }

    pub fn nombre(&self, o: &Objet, cle: &str) -> Option<f64> {
        match self.valeur(o, cle) {
            Some(Valeur::Nombre(n)) => Some(*n),
            Some(Valeur::Vrai(b)) => Some(f64::from(u8::from(*b))),
            _ => None,
        }
    }
}

/// Une coordonnée au-delà n'est pas d'une tuile : l'étendue d'usage est 4096.
const COORDONNEE_MAX: i64 = 1 << 20;

enum Champ<'a> {
    Entier(u64),
    Fixe64([u8; 8]),
    Fixe32([u8; 4]),
    Octets(&'a [u8]),
}

struct Lecteur<'a>(&'a [u8]);

impl<'a> Lecteur<'a> {
    fn entier(&mut self) -> Result<u64, String> {
        let mut v = 0u64;
        for i in 0..10 {
            let (&o, reste) = self.0.split_first().ok_or("tuile coupée")?;
            self.0 = reste;
            v |= u64::from(o & 0x7f) << (7 * i).min(63);
            if o & 0x80 == 0 {
                return Ok(v);
            }
        }
        Err("entier trop long".into())
    }

    fn prendre(&mut self, n: u64) -> Result<&'a [u8], String> {
        let n = usize::try_from(n).map_err(|_| "longueur impossible")?;
        if n > self.0.len() {
            return Err("tuile coupée".into());
        }
        let (a, b) = self.0.split_at(n);
        self.0 = b;
        Ok(a)
    }

    /// Le champ suivant, ou `None` à la fin.
    fn champ(&mut self) -> Result<Option<(u64, Champ<'a>)>, String> {
        if self.0.is_empty() {
            return Ok(None);
        }
        let e = self.entier()?;
        let c = match e & 7 {
            0 => Champ::Entier(self.entier()?),
            1 => Champ::Fixe64(self.prendre(8)?.try_into().expect("huit octets")),
            2 => {
                let n = self.entier()?;
                Champ::Octets(self.prendre(n)?)
            }
            5 => Champ::Fixe32(self.prendre(4)?.try_into().expect("quatre octets")),
            _ => return Err("type de champ inconnu".into()),
        };
        Ok(Some((e >> 3, c)))
    }
}

/// Ce qu'un objet décodé pèse de plus que ses octets : le compte de mémoire
/// que [`lire`] décrémente, pour que deux octets répétés n'en prennent pas trente.
fn compter(memoire: &mut usize, octets: usize) -> Result<(), String> {
    *memoire = memoire
        .checked_sub(octets)
        .ok_or("tuile trop lourde une fois lue")?;
    Ok(())
}

fn zigzag(v: u64) -> i64 {
    (v >> 1) as i64 ^ -((v & 1) as i64)
}

fn texte(o: &[u8]) -> Result<String, String> {
    String::from_utf8(o.to_vec()).map_err(|_| "texte illisible".into())
}

/// Les couches `voulues` de la tuile ; les autres sont sautées sans être lues.
/// Zéro octet est une tuile vide : c'est ce que le service rend où il n'a rien.
/// `memoire` est ce que la lecture peut encore prendre, en octets.
pub fn lire(octets: &[u8], voulues: &[&str], memoire: &mut usize) -> Result<Vec<Couche>, String> {
    let mut l = Lecteur(octets);
    let mut couches = Vec::new();
    while let Some((n, c)) = l.champ()? {
        if let (3, Champ::Octets(o)) = (n, c) {
            couches.extend(couche(o, voulues, memoire)?);
        }
    }
    Ok(couches)
}

/// La même tuile, réduite aux couches `voulues`, octet pour octet.
pub fn filtrer(octets: &[u8], voulues: &[&str]) -> Result<Vec<u8>, String> {
    let mut l = Lecteur(octets);
    let mut sortie = Vec::new();
    loop {
        let avant = l.0;
        let Some((n, c)) = l.champ()? else {
            return Ok(sortie);
        };
        if let (3, Champ::Octets(o)) = (n, c) {
            if voulues.contains(&nom_de(o)?.as_str()) {
                sortie.extend(&avant[..avant.len() - l.0.len()]);
            }
        }
    }
}

fn nom_de(couche: &[u8]) -> Result<String, String> {
    let mut nom = String::new();
    let mut l = Lecteur(couche);
    while let Some((n, c)) = l.champ()? {
        if let (1, Champ::Octets(o)) = (n, c) {
            nom = texte(o)?;
        }
    }
    Ok(nom)
}

fn couche(octets: &[u8], voulues: &[&str], memoire: &mut usize) -> Result<Option<Couche>, String> {
    let nom = nom_de(octets)?;
    if !voulues.contains(&nom.as_str()) {
        return Ok(None);
    }
    compter(memoire, size_of::<Couche>())?;
    let mut s = Couche {
        nom,
        etendue: 4096,
        cles: Vec::new(),
        valeurs: Vec::new(),
        objets: Vec::new(),
    };
    let mut l = Lecteur(octets);
    while let Some((n, c)) = l.champ()? {
        match (n, c) {
            (2, Champ::Octets(o)) => s.objets.extend(objet(o, memoire)?),
            (3, Champ::Octets(o)) => {
                compter(memoire, size_of::<String>() + o.len())?;
                s.cles.push(texte(o)?);
            }
            (4, Champ::Octets(o)) => {
                compter(memoire, size_of::<Valeur>() + o.len())?;
                s.valeurs.push(valeur(o)?);
            }
            (5, Champ::Entier(e)) => {
                s.etendue = u32::try_from(e)
                    .ok()
                    .filter(|e| (1..=65_536).contains(e))
                    .ok_or("étendue impossible")?
            }
            _ => {}
        }
    }
    Ok(Some(s))
}

fn valeur(octets: &[u8]) -> Result<Valeur, String> {
    let mut l = Lecteur(octets);
    let mut v = Valeur::Autre;
    while let Some((n, c)) = l.champ()? {
        v = match (n, c) {
            (1, Champ::Octets(o)) => Valeur::Texte(texte(o)?),
            (2, Champ::Fixe32(o)) => Valeur::Nombre(f64::from(f32::from_le_bytes(o))),
            (3, Champ::Fixe64(o)) => Valeur::Nombre(f64::from_le_bytes(o)),
            (4, Champ::Entier(e)) => Valeur::Nombre(e as i64 as f64),
            (5, Champ::Entier(e)) => Valeur::Nombre(e as f64),
            (6, Champ::Entier(e)) => Valeur::Nombre(zigzag(e) as f64),
            (7, Champ::Entier(e)) => Valeur::Vrai(e != 0),
            _ => v,
        };
    }
    Ok(v)
}

/// Un objet ; `None` pour un genre que la norme ne nomme pas.
fn objet(octets: &[u8], memoire: &mut usize) -> Result<Option<Objet>, String> {
    let (mut genre, mut geometrie, mut attributs) = (0, &[][..], Vec::new());
    let mut l = Lecteur(octets);
    while let Some((n, c)) = l.champ()? {
        match (n, c) {
            (2, Champ::Octets(o)) => {
                let mut p = Lecteur(o);
                while !p.0.is_empty() {
                    compter(memoire, size_of::<(u32, u32)>())?;
                    let (c, v) = (p.entier()?, p.entier()?);
                    let u = |v| u32::try_from(v).map_err(|_| "indice impossible");
                    attributs.push((u(c)?, u(v)?));
                }
            }
            (3, Champ::Entier(e)) => genre = e,
            (4, Champ::Octets(o)) => geometrie = o,
            _ => {}
        }
    }
    let genre = match genre {
        1 => Genre::Point,
        2 => Genre::Ligne,
        3 => Genre::Surface,
        _ => return Ok(None),
    };
    compter(memoire, size_of::<Objet>())?;
    Ok(Some(Objet {
        genre,
        attributs,
        chemins: chemins(
            geometrie,
            if genre == Genre::Point { 1 } else { 2 },
            memoire,
        )?,
    }))
}

/// Les chemins d'au moins `min` points.
fn chemins(octets: &[u8], min: usize, memoire: &mut usize) -> Result<Vec<Vec<(i32, i32)>>, String> {
    let mut l = Lecteur(octets);
    let mut sortie = Vec::new();
    let mut courant: Vec<(i32, i32)> = Vec::new();
    let (mut x, mut y) = (0i64, 0i64);
    let mut clore = |c: &mut Vec<(i32, i32)>| {
        if c.len() >= min {
            sortie.push(std::mem::take(c));
        } else {
            c.clear();
        }
    };
    while !l.0.is_empty() {
        let commande = l.entier()?;
        let (id, n) = (commande & 7, commande >> 3);
        match id {
            // Un nombre de points annoncé trop grand épuise les octets et
            // s'arrête là : rien n'est réservé d'avance.
            1 | 2 => {
                for _ in 0..n {
                    let (dx, dy) = (zigzag(l.entier()?), zigzag(l.entier()?));
                    x = x.saturating_add(dx);
                    y = y.saturating_add(dy);
                    if ![x, y]
                        .iter()
                        .all(|v| (-COORDONNEE_MAX..=COORDONNEE_MAX).contains(v))
                    {
                        return Err("coordonnée hors de la tuile".into());
                    }
                    if id == 1 {
                        compter(memoire, size_of::<Vec<(i32, i32)>>())?;
                        clore(&mut courant);
                    }
                    compter(memoire, size_of::<(i32, i32)>())?;
                    courant.push((x as i32, y as i32));
                }
            }
            7 => {}
            _ => return Err("commande de tracé inconnue".into()),
        }
    }
    clore(&mut courant);
    Ok(sortie)
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    fn lire(octets: &[u8], voulues: &[&str]) -> Result<Vec<Couche>, String> {
        super::lire(octets, voulues, &mut 1_000_000)
    }
    fn chemins(octets: &[u8]) -> Result<Vec<Vec<(i32, i32)>>, String> {
        super::chemins(octets, 2, &mut 1_000_000)
    }

    fn var(mut v: u64) -> Vec<u8> {
        let mut o = Vec::new();
        while v >= 0x80 {
            o.push(v as u8 | 0x80);
            v >>= 7;
        }
        o.push(v as u8);
        o
    }
    fn bloc(n: u64, o: &[u8]) -> Vec<u8> {
        [var(n << 3 | 2), var(o.len() as u64), o.to_vec()].concat()
    }
    fn nombre(n: u64, v: u64) -> Vec<u8> {
        [var(n << 3), var(v)].concat()
    }
    fn zz(v: i64) -> Vec<u8> {
        var(((v << 1) ^ (v >> 63)) as u64)
    }

    /// Un objet d'essai : son genre (2 ligne, 3 surface), sa classe, ses chemins.
    pub type Essai<'a> = (u64, &'a str, Vec<Vec<(i64, i64)>>);

    /// Une couche d'essai, comme le service l'écrit.
    pub fn couche_d_essai(nom: &str, objets: &[Essai]) -> Vec<u8> {
        let mut c = [nombre(15, 2), bloc(1, nom.as_bytes())].concat();
        for (i, (genre, _, chemins)) in objets.iter().enumerate() {
            let mut g = Vec::new();
            let (mut x, mut y) = (0, 0);
            for ch in chemins {
                for (k, &(px, py)) in ch.iter().enumerate() {
                    if k == 0 {
                        g.extend(var(1 << 3 | 1));
                    } else if k == 1 {
                        g.extend(var(((ch.len() - 1) as u64) << 3 | 2));
                    }
                    g.extend([zz(px - x), zz(py - y)].concat());
                    (x, y) = (px, py);
                }
                if *genre == 3 {
                    g.extend(var(1 << 3 | 7));
                }
            }
            let tags = [var(0), var(i as u64)].concat();
            c.extend(bloc(
                2,
                &[bloc(2, &tags), nombre(3, *genre), bloc(4, &g)].concat(),
            ));
        }
        c.extend(bloc(3, b"class"));
        for (_, classe, _) in objets {
            c.extend(bloc(4, &bloc(1, classe.as_bytes())));
        }
        c.extend(nombre(5, 4096));
        bloc(3, &c)
    }

    /// Une couche de noms : la place et les attributs de chacun, un nombre
    /// s'écrit en entier signé.
    pub fn couche_de_noms(nom: &str, points: &[((i64, i64), &[(&str, &str)])]) -> Vec<u8> {
        let mut c = [nombre(15, 2), bloc(1, nom.as_bytes())].concat();
        let (mut cles, mut valeurs, mut rang) = (Vec::new(), Vec::new(), 0u64);
        for ((x, y), attributs) in points {
            let mut tags = Vec::new();
            for (k, v) in *attributs {
                tags.extend([var(rang), var(rang)].concat());
                cles.extend(bloc(3, k.as_bytes()));
                valeurs.extend(match v.parse::<i64>() {
                    Ok(n) => bloc(4, &[var(6 << 3), zz(n)].concat()),
                    Err(_) => bloc(4, &bloc(1, v.as_bytes())),
                });
                rang += 1;
            }
            let g = [var(1 << 3 | 1), zz(*x), zz(*y)].concat();
            c.extend(bloc(
                2,
                &[bloc(2, &tags), nombre(3, 1), bloc(4, &g)].concat(),
            ));
        }
        bloc(3, &[c, cles, valeurs, nombre(5, 4096)].concat())
    }

    #[test]
    fn un_nom_se_lit_avec_sa_place_et_ses_attributs() {
        let o = couche_de_noms(
            "mountain_peak",
            &[
                ((10, 20), &[("name", "Monte Cinto"), ("ele", "2706")]),
                ((-3, 4), &[("name", "Mer Morte"), ("ele", "-430")]),
            ],
        );
        let c = &lire(&o, &["mountain_peak"]).unwrap()[0];
        assert_eq!(c.objets[0].genre, Genre::Point);
        assert_eq!(c.objets[0].chemins, vec![vec![(10, 20)]]);
        assert_eq!(c.texte(&c.objets[0], "name"), "Monte Cinto");
        assert_eq!(c.nombre(&c.objets[0], "ele"), Some(2706.0));
        assert_eq!(c.nombre(&c.objets[1], "ele"), Some(-430.0));
        // Une ligne d'un seul point n'en est toujours pas une.
        let l = couche_d_essai("water", &[(2, "x", vec![vec![(1, 1)]])]);
        assert!(lire(&l, &["water"]).unwrap()[0].objets[0]
            .chemins
            .is_empty());
    }

    fn essai() -> Vec<u8> {
        [
            couche_d_essai("poi", &[(2, "x", vec![vec![(0, 0), (1, 1)]])]),
            couche_d_essai(
                "water",
                &[
                    (3, "ocean", vec![vec![(0, 0), (4096, 0), (4096, 4096)]]),
                    (3, "lake", vec![vec![(10, 10), (20, 10), (20, -64)]]),
                ],
            ),
        ]
        .concat()
    }

    #[test]
    fn une_tuile_se_lit_couche_par_couche() {
        let c = lire(&essai(), &["water"]).unwrap();
        assert_eq!(c.len(), 1);
        assert_eq!((c[0].nom.as_str(), c[0].etendue), ("water", 4096));
        assert_eq!(c[0].objets.len(), 2);
        assert_eq!(c[0].texte(&c[0].objets[1], "class"), "lake");
        assert_eq!(c[0].texte(&c[0].objets[1], "absente"), "");
        assert_eq!(c[0].objets[1].genre, Genre::Surface);
        assert_eq!(
            c[0].objets[1].chemins,
            vec![vec![(10, 10), (20, 10), (20, -64)]]
        );
        assert!(lire(&[], &["water"]).unwrap().is_empty());
    }

    #[test]
    fn une_tuile_filtree_garde_ses_couches_a_l_octet() {
        let eau = filtrer(&essai(), &["water"]).unwrap();
        assert!(essai().ends_with(&eau) && eau.len() < essai().len());
        assert_eq!(lire(&eau, &["water", "poi"]).unwrap().len(), 1);
        assert!(filtrer(b"<html>", &["water"]).is_err());
    }

    #[test]
    fn une_tuile_abimee_se_refuse_sans_paniquer() {
        let bonne = essai();
        // Coupée à chaque octet, puis chaque octet faussé de quatre façons.
        for n in 1..bonne.len() {
            let _ = lire(&bonne[..n], &["water", "poi"]);
        }
        for i in 0..bonne.len() {
            for m in [0x01, 0x07, 0x80, 0xff] {
                let mut o = bonne.clone();
                o[i] ^= m;
                let _ = lire(&o, &["water", "poi"]);
            }
        }
        assert!(lire(&bonne[..bonne.len() - 1], &["water"]).is_err());
        assert!(lire(b"\x1f\x8b\x08\x00", &["water"]).is_err());
        assert!(lire(b"<html>", &["water"]).is_err());
        // Un milliard de points annoncés, deux octets fournis.
        assert!(chemins(&[var(1 << 33 | 2), vec![2, 2]].concat()).is_err());
        // L'écart le plus négatif qui s'écrive : sa valeur absolue n'existe pas.
        assert!(chemins(&[var(1 << 3 | 1), var(u64::MAX), zz(0)].concat()).is_err());
        // Un trait qui part à l'infini.
        assert!(chemins(&[var(1 << 3 | 1), zz(1 << 40), zz(0)].concat()).is_err());
    }

    #[test]
    fn deux_octets_repetes_n_epuisent_pas_la_memoire() {
        // Des valeurs vides, puis des lignes vides : presque rien à écrire,
        // trente fois plus à garder.
        for repete in [bloc(4, &[]), bloc(2, &nombre(3, 2))] {
            let c = [bloc(1, b"water"), repete.repeat(100_000)].concat();
            let e = lire(&bloc(3, &c), &["water"]).unwrap_err();
            assert!(e.contains("trop lourde"), "{e}");
        }
    }

    #[test]
    fn un_indice_d_attribut_hors_table_ne_dit_rien() {
        let o = Objet {
            genre: Genre::Ligne,
            attributs: vec![(9, 9), (0, 9)],
            chemins: vec![],
        };
        let c = Couche {
            nom: "x".into(),
            etendue: 4096,
            cles: vec!["class".into()],
            valeurs: vec![],
            objets: vec![],
        };
        assert_eq!(c.texte(&o, "class"), "");
        assert_eq!(c.nombre(&o, "class"), None);
    }
}
