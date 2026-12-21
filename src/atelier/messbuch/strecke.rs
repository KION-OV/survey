//! Frei wählbare Strecken am Modell. Keine geschätzten Koordinaten verwenden.
//! Nur die tatsächlich für die Messart nötigen Komponenten müssen bekannt sein.
use super::{json, Deserialize, Modell, Serialize, Value};
type Lage = [Option<f64>; 3];

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Objekt {
    Achse(String),
    Fenster(String, String),
    Geschoss(String),
    Teil(usize),
    Platte(usize),
    Dach(usize),
    Lauf(usize),
    Detail(usize, usize),
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(deny_unknown_fields)]
pub(crate) struct Stelle {
    pub objekt: Objekt,
    pub nummer: usize,
}
#[derive(Copy, Clone, Debug, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Default)]
pub(crate) enum Art {
    #[default]
    Grundriss,
    Hoehe,
    Raum,
    X,
    Y,
}
impl Art {
    pub fn name(self) -> &'static str {
        match self {
            Self::Grundriss => "Horizontal",
            Self::Hoehe => "Höhe B − A",
            Self::Raum => "Räumlich",
            Self::X => "X · B − A",
            Self::Y => "Y · B − A",
        }
    }
    pub fn wert(self, a: Lage, b: Lage) -> Option<f64> {
        let delta = |n: usize| Some(b[n]? - a[n]?);
        match self {
            Self::Grundriss => Some(delta(0)?.hypot(delta(1)?)),
            Self::Hoehe => delta(2),
            Self::Raum => Some(delta(0)?.hypot(delta(1)?).hypot(delta(2)?)),
            Self::X => delta(0),
            Self::Y => delta(1),
        }
    }
    pub fn vorzeichen(self) -> bool {
        matches!(self, Self::X | Self::Y | Self::Hoehe)
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(deny_unknown_fields)]
pub(crate) struct Strecke {
    pub von: Stelle,
    pub bis: Stelle,
    pub art: Art,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Marke {
    pub name: String,
    pub xyz: Lage,
}
impl Marke {
    fn neu(name: impl Into<String>, p: [f64; 2], z: Option<f64>) -> Self {
        Self {
            name: name.into(),
            xyz: [Some(p[0]), Some(p[1]), z],
        }
    }
    pub fn text(&self) -> String {
        let [x, y, z] = self
            .xyz
            .map(|v| v.map_or_else(|| "offen".into(), |x| format!("{x:.3}").replace('.', ",")));
        format!("X {x} · Y {y} · Z {z} m")
    }
}
#[derive(Serialize)]
pub(crate) struct Bezug<'a> {
    pub name: String,
    pub quelle: &'a str,
    pub punkte: Vec<Marke>,
}
fn ecken(v: &mut Vec<Marke>, p: &[[f64; 2]], z: Option<f64>) {
    v.extend(
        p.iter()
            .enumerate()
            .map(|(i, &p)| Marke::neu(format!("Ecke {}", i + 1), p, z)),
    );
}
impl Objekt {
    pub fn kurz(&self) -> String {
        match self {
            Self::Achse(id) => format!("Wand {id}"),
            Self::Fenster(_, id) => format!("Öffnung {id}"),
            Self::Geschoss(id) => format!("Geschoss {id}"),
            Self::Teil(n) => format!("Teilgeschoss {}", n.saturating_add(1)),
            Self::Platte(n) => format!("Platte {}", n.saturating_add(1)),
            Self::Dach(n) => format!("Dach {}", n.saturating_add(1)),
            Self::Lauf(n) => format!("Treppe {}", n.saturating_add(1)),
            Self::Detail(n, k) => format!("Detail {}.{}", n.saturating_add(1), k.saturating_add(1)),
        }
    }
    pub fn alle(m: &Modell) -> Vec<(Self, String)> {
        let mut v = vec![];
        let mut push = |o: Self, text: &str| v.push((o.clone(), format!("{} · {text}", o.kurz())));
        for w in &m.waende {
            let ort = format!("{} {}", m.ebenen[w.ebene].name, w.staffel);
            push(Self::Achse(w.id.clone()), &ort);
            for l in &w.oeffnungen {
                push(
                    Self::Fenster(w.id.clone(), l.id.clone()),
                    &format!("{} · {} · {ort}", l.art, w.id),
                );
            }
        }
        for e in &m.ebenen {
            push(Self::Geschoss(e.name.clone()), "Fußboden und Umriss");
        }
        for (i, p) in m.teilgeschosse.iter().enumerate() {
            push(Self::Teil(i), &p.name);
        }
        for (i, p) in m.flaechen.iter().enumerate() {
            push(Self::Platte(i), &p.name);
        }
        for (i, p) in m.daecher.iter().enumerate() {
            push(Self::Dach(i), &format!("{} {}", p.art, p.staffel));
        }
        for (i, p) in m.treppen.iter().enumerate() {
            push(Self::Lauf(i), &m.ebenen[p.ebene].name);
        }
        if let Some(a) = &m.ausbau {
            for (i, d) in a.details.iter().enumerate() {
                if d.verdeckt || d.punkte.is_empty() {
                    continue;
                }
                for j in 0..=d.versatz.len() {
                    push(Self::Detail(i, j), &format!("{} · {}", d.art, d.name));
                }
            }
        }
        v
    }

    pub fn punkte<'a>(&self, m: &'a Modell) -> Option<Bezug<'a>> {
        let mut v = Vec::new();
        let mut name = self.kurz();
        let quelle: &str = match self {
            Self::Achse(id) => {
                let w = m.waende.iter().find(|x| x.id == *id)?;
                let fuss = m.wandfuss(w);

                name.push_str(&format!(" · {} {}", m.ebenen[w.ebene].name, w.staffel));
                for (p, s) in [(w.a, "A"), (w.b, "B")] {
                    v.push(Marke::neu(format!("Achse {s} · Fuß"), p, fuss));
                    v.push(Marke::neu(
                        format!("Achse {s} · Kopf"),
                        p,
                        m.wandabschluss(w, p),
                    ));
                }
                for (n, s) in ["A", "B"].into_iter().enumerate() {
                    let mut e = Marke {
                        name: format!("Vorderkante {s} · Fuß"),
                        xyz: [None, None, fuss],
                    };
                    if let Some(p) = super::vorderkante(w) {
                        e.xyz[0] = Some(p[2 * n]);
                        e.xyz[1] = Some(p[2 * n + 1]);
                    }
                    v.push(e);
                }
                &w.quelle
            }
            Self::Fenster(w, id) => {
                let w = m.waende.iter().find(|x| x.id == *w)?;
                let o = w.oeffnungen.iter().find(|x| x.id == *id)?;
                let uk = m.wandfuss(w).zip(o.bruestung).map(|(a, b)| a + b);
                let ok = uk.zip(o.hoehe).map(|(a, b)| a + b);
                name.push_str(&format!(
                    " · {} · Achse {} · {} {}",
                    o.art, w.id, m.ebenen[w.ebene].name, w.staffel
                ));
                for (x, s) in [(o.ab, "Anfang"), (o.ab + o.breite, "Ende")] {
                    v.push(Marke::neu(format!("{s} · Unterkante"), w.punkt(x), uk));
                    v.push(Marke::neu(format!("{s} · Sturz"), w.punkt(x), ok));
                }
                &o.quelle
            }
            Self::Geschoss(id) => {
                let e = m.ebenen.iter().find(|e| e.name == *id)?;
                v.push(Marke {
                    name: "OK Fertigfußboden".into(),
                    xyz: [None, None, e.z],
                });
                v.push(Marke {
                    name: "Lichter Abschluss".into(),
                    xyz: [None, None, e.z.zip(e.hoehe).map(|(z, h)| z + h)],
                });
                ecken(&mut v, &e.kontur, e.z);
                &e.quelle
            }
            Self::Teil(n) => {
                let t = m.teilgeschosse.get(*n)?;
                name.push_str(&format!(" · {}", t.name));
                ecken(&mut v, &t.kontur, Some(m.teilhoehe(t)));
                &t.quelle
            }
            Self::Platte(n) => {
                let p = m.flaechen.get(*n)?;
                name.push_str(&format!(" · {} {}", p.name, p.staffel));
                ecken(&mut v, &p.kontur, Some(p.z + m.dz(&p.staffel)));
                &p.quelle
            }
            Self::Dach(n) => {
                let d = m.daecher.get(*n)?;
                name.push_str(&format!(" · {} {}", d.art, d.staffel));
                let dz = m.dz(&d.staffel);
                let seiten = d.seiten();
                for (j, s) in seiten.iter().enumerate() {
                    for (k, &p) in s.ring.iter().enumerate() {
                        v.push(Marke::neu(
                            format!("Fläche {} · Ecke {}", j + 1, k + 1),
                            p,
                            Some(s.hoehe(d, p) + dz),
                        ));
                    }
                }
                for (j, o) in d.oeffnungen.iter().enumerate() {
                    let seite = seiten.iter().find(|f| f.enthaelt(o));
                    for (k, p) in super::super::koerper::rechteck(o.a, o.b)
                        .into_iter()
                        .enumerate()
                    {
                        v.push(Marke::neu(
                            format!("Öffnung {} · Ecke {}", j + 1, k + 1),
                            p,
                            seite.map(|s| s.hoehe(d, p) + dz),
                        ));
                    }
                }
                &d.quelle
            }
            Self::Lauf(n) => {
                let l = m.treppen.get(*n)?;
                name.push_str(&format!(" · {} {}", m.ebenen[l.ebene].name, l.staffel));
                for (i, &p) in l.linie.iter().enumerate() {
                    let z = if i == 0 {
                        m.ebenen[l.ebene].z
                    } else if i + 1 == l.linie.len() {
                        m.ebenen.get(l.ebene + 1)?.z
                    } else {
                        None
                    };
                    v.push(Marke::neu(
                        format!("Lauflinie {}", i + 1),
                        p,
                        z.map(|z| z + m.dz(&l.staffel)),
                    ));
                }
                &l.quelle
            }
            Self::Detail(n, k) => {
                let d = m.ausbau.as_ref()?.details.get(*n)?;
                if d.verdeckt {
                    return None;
                }
                let pose = m.detail_lage(d);
                let [x, y, z] = pose.kopien().nth(*k)?;
                name.push_str(&format!(" · {} {} · Darstellungsgeometrie", d.art, d.name));
                for (i, [a, b, h]) in pose.punkte.iter().enumerate() {
                    v.push(Marke::neu(
                        format!("Punkt {}", i + 1),
                        [x + a, y + b],
                        Some(z + h),
                    ));
                }
                &d.quelle
            }
        };
        Some(Bezug {
            name,
            quelle,
            punkte: v,
        })
    }
}
impl Stelle {
    pub fn punkt(&self, m: &Modell) -> Option<(String, Marke, String)> {
        let b = self.objekt.punkte(m)?;
        let p = b.punkte.get(self.nummer)?.clone();
        Some((b.name, p, b.quelle.into()))
    }
    pub fn kurz(&self) -> String {
        format!(
            "{} · P{}",
            self.objekt.kurz(),
            self.nummer.saturating_add(1)
        )
    }
    fn hat(&self, id: &str) -> bool {
        match &self.objekt {
            Objekt::Achse(w) => w == id,
            Objekt::Fenster(w, o) => w == id || o == id,
            _ => false,
        }
    }
}
pub(crate) type Punktpaar = [(String, Marke, String); 2];
impl Strecke {
    pub fn paar(&self, m: &Modell) -> Option<Punktpaar> {
        if self.von == self.bis {
            return None;
        }
        Some([self.von.punkt(m)?, self.bis.punkt(m)?])
    }
    pub fn titel(&self) -> String {
        format!(
            "{} · {} → {}",
            self.art.name(),
            self.von.kurz(),
            self.bis.kurz()
        )
    }
    pub fn hat(&self, id: &str) -> bool {
        self.von.hat(id) || self.bis.hat(id)
    }
    pub fn ergebnis(&self, m: &Modell) -> (Option<f64>, Value) {
        if self.von == self.bis {
            return (None, Value::Null);
        }
        let a = self.von.punkt(m);
        let b = self.bis.punkt(m);
        let wert = a
            .as_ref()
            .zip(b.as_ref())
            .and_then(|(a, b)| self.art.wert(a.1.xyz, b.1.xyz));
        (wert, json!({"von":a,"bis":b,"art":self.art}))
    }
}

#[cfg(test)]
mod tests {
    use super::super::{entwurf, tests::wand, Beleg, Index, Methode, Status, Werte, Ziel};
    use super::*;
    #[test]
    fn diagonale_kontrolle_bleibt_an_beide_punkte_gebunden() {
        let mut m = wand();
        m.ebenen[0].z = Some(0.35);
        let w = Objekt::Achse("W".into());
        let mut s = Strecke {
            von: Stelle {
                objekt: w.clone(),
                nummer: 0,
            },
            bis: Stelle {
                objekt: w,
                nummer: 3,
            },
            art: Art::Raum,
        };
        assert_eq!(s.ergebnis(&m).0, Some(5.));
        s.art = Art::Hoehe;
        std::mem::swap(&mut s.von, &mut s.bis);
        assert_eq!(s.ergebnis(&m).0, Some(-3.));
        let z = Ziel::Strecke(Box::new(s.clone()));
        let b = Beleg {
            methode: Methode::Feld,
            quelle: "Hauptmessung".into(),
            kontrolle: "Unabhängige Höhe".into(),
            genauigkeit_mm: Some(1.),
            kontrollgenauigkeit_mm: Some(1.),
            grenze_mm: Some(6.),
            ..Default::default()
        };
        let mut m = entwurf(
            &m,
            &z,
            b,
            vec![Werte {
                messung: Some(-3.),
                kontrolle: Some(-2.999),
            }],
            &[false],
        )
        .unwrap();
        assert!(Index::neu(&m).ziele().contains(&z));
        assert!(Index::neu(&m).gesichert(&z).is_ok());
        m.waende[0].b[0] += 0.5;
        assert_eq!(
            Index::neu(&m).ergebnis(&z).unwrap().stand(),
            Status::Veraendert
        );
        s.von = Stelle {
            objekt: Objekt::Fenster("W".into(), "F".into()),
            nummer: 0,
        };
        m.waende[0].oeffnungen[0].bruestung = None;
        assert!(s.ergebnis(&m).0.is_none());
        s.art = Art::Grundriss;
        assert_eq!(s.ergebnis(&m).0, Some(1.));
    }
}
