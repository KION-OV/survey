//! Jede Vorschau rechnet vom unveränderten Ausgangsstand. Ein Griff ändert
//! gezielt ein Maß oder einen Achsknoten, niemals einen Messbeleg.
use super::{dist, Dach, Modell, Punkt, Wand};

mod schutz;
pub(crate) use schutz::massfolgen;
#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Kante {
    Anfang,
    Ende,
    Unterkante,
    Sturz,
    Breite,
    Hoehe,
    Station,
    StationB,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Ziel {
    Ecke(usize, bool), // false = A, true = B
    Laenge(usize),
    Wandhoehe(usize),
    Oeffnung(usize, usize, Kante),
    Fuss(usize),
    Licht(usize),
    Traufe(usize),
    First(usize),
    Neigung(usize),
}

/// Der Wert einer Höhe oder Station ist eindimensional. Bei einem
/// Achsknoten müssen beide Koordinaten zum selben Vorschlag gehören.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Wert {
    Zahl(f64),
    Ort(Punkt),
}

pub(super) fn zahl(v: f64) -> String {
    v.to_string().replace('.', crate::sprache::dezimal())
}

impl Wert {
    pub fn text(self) -> String {
        match self {
            Self::Zahl(v) => zahl(v),
            Self::Ort([x, y]) => format!("X {} · Y {}", zahl(x), zahl(y)),
        }
    }

    // Nur numerische Werte. Die Sprache der Oberfläche verändert weder
    // den gespeicherten Hinweis noch dessen Dezimaltrennzeichen.
    fn protokolltext(self) -> String {
        self.text().replace('.', ",")
    }
    pub fn anzeige(self) -> String {
        match self {
            Self::Zahl(v) => format!("{v:.4}"),
            Self::Ort([x, y]) => format!("X {x:.4} · Y {y:.4}"),
        }
        .replace('.', crate::sprache::dezimal())
    }

    fn scalar(self) -> Result<f64, String> {
        match self {
            Self::Zahl(v) if v.is_finite() => Ok(v),
            _ => Err("Bitte einen endlichen Zahlenwert eingeben.".into()),
        }
    }
}

pub(crate) fn eingabe(text: &str, einheit: &str) -> Result<f64, String> {
    let text = text.trim().to_lowercase();
    let mut teil = text.as_str();
    let mut divisor = 1.;
    if einheit == "m" {
        for (kennung, faktor) in [("mm", 1000.), ("cm", 100.), ("m", 1.)] {
            if let Some(t) = teil.strip_suffix(kennung) {
                teil = t.trim_end();
                divisor = faktor;
                break;
            }
        }
    } else if let Some(t) = teil.strip_suffix(einheit) {
        teil = t.trim_end();
    }
    let v = teil
        .replace(',', ".")
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite());
    v.map(|v| v / divisor).ok_or_else(|| {
        if einheit == "m" {
            "Ein Maß in m, cm oder mm eingeben.".into()
        } else {
            format!("Bitte einen Zahlenwert in {einheit} eingeben.")
        }
    })
}

/// Horizontale Strecke von der Traufe zum First im ungedrehten Dach.
pub(super) fn lauf(d: &Dach) -> Option<f64> {
    let x = (d.b[0] - d.a[0]) * 0.5;
    let y = (d.b[1] - d.a[1]) * 0.5;
    let v = match d.art.as_str() {
        "Sattel X" => y,
        "Sattel Y" => x,
        "Walm" => x.min(y),
        _ => return None,
    };
    (v.is_finite() && v > 0.).then_some(v)
}

impl Ziel {
    pub fn einheit(self, m: &Modell) -> &str {
        if matches!(self, Self::Neigung(_)) {
            "%"
        } else {
            &m.einheit
        }
    }

    pub fn name(self, m: &Modell) -> String {
        self.name_fuer(m, crate::sprache::Sprache::De)
    }

    pub fn beschriftung(self, m: &Modell) -> String {
        self.name_fuer(m, crate::sprache::aktiv())
    }

    fn name_fuer(self, m: &Modell, sprache: crate::sprache::Sprache) -> String {
        use crate::sprache::{durch, satz};
        match self {
            Self::Ecke(k, b) => satz!(
                sprache,
                "{} · Ecke {}",
                m.waende[k].id,
                if b { "B" } else { "A" }
            ),
            Self::Laenge(k) => satz!(sprache, "{} · Länge ab A", m.waende[k].id),
            Self::Wandhoehe(k) => satz!(sprache, "{} · Wandhöhe", m.waende[k].id),
            Self::Oeffnung(k, j, rand) => {
                let o = &m.waende[k].oeffnungen[j];
                let wort = match rand {
                    Kante::Anfang => "Erste Laibung ab A",
                    Kante::Ende => "Zweite Laibung ab A",
                    Kante::Unterkante if matches!(o.art.as_str(), "Tür" | "Tor") => "Schwelle",
                    Kante::Unterkante => "Brüstung",
                    Kante::Sturz => "Sturz",
                    Kante::Breite => "Breite",
                    Kante::Hoehe => "Lichte Öffnungshöhe",
                    Kante::Station => "Öffnung verschieben ab A",
                    Kante::StationB => "Öffnung verschieben ab B",
                };
                format!("{} · {}", o.id, durch(wort, sprache))
            }
            Self::Fuss(k) => satz!(sprache, "{} · OK Fußboden", m.ebenen[k].name),
            Self::Licht(k) => satz!(sprache, "{} · Lichte Höhe", m.ebenen[k].name),
            Self::Traufe(k) | Self::First(k) | Self::Neigung(k) => {
                let d = &m.daecher[k];
                let wort = match self {
                    Self::First(_) => "First",
                    Self::Neigung(_) => "Neigung",
                    _ if d.art == "Flach" => "Dachhöhe",
                    _ => "Traufe",
                };
                let teil = if d.staffel.is_empty() {
                    String::new()
                } else {
                    format!(" · {}", d.staffel)
                };
                let wort = durch(wort, sprache);
                satz!(sprache, "Dach {}{teil} · {wort}", k + 1)
            }
        }
    }

    pub fn hinweis(self, m: &Modell) -> String {
        let hinweis: String = match self {
            Self::Ecke(k, _) | Self::Laenge(k) => {
                let w = &m.waende[k];
                let mut ids = verbund(m, w, !matches!(self, Self::Ecke(_, false)))
                    .map(|(_, v, _)| v.id.as_str()).collect::<Vec<_>>();
                ids.sort();
                return crate::sprache::satz!("Gemeinsamer Knoten von {}. Öffnungen behalten den Abstand zum jeweils festen Ende. Platten bleiben unverändert.", ids.join(", "))
            }
            Self::Oeffnung(k, j, rand) => {
                let o = &m.waende[k].oeffnungen[j];
                match rand {
                    Kante::Anfang => "Die zweite Laibung bleibt stehen.",
                    Kante::Ende | Kante::Breite => "Die erste Laibung bleibt stehen.",
                    Kante::Station => "Die Breite bleibt gleich. Beide Laibungen verschieben sich.",
                    Kante::StationB => "Abstand vom Wandende B bis zur zweiten Laibung. Die Breite bleibt gleich.",
                    Kante::Unterkante if o.hoehe.is_some() && o.bruestung.is_some() =>
                        "Ab Wandfuß. Der Sturz bleibt stehen.",
                    Kante::Unterkante => "Ab Wandfuß. Eine vorhandene lichte Höhe bleibt erhalten.",
                    Kante::Sturz => "Ab Wandfuß. Die Unterkante bleibt stehen.",
                    Kante::Hoehe => "Die Unterkante bleibt unverändert.",
                }.into()
            }
            Self::Wandhoehe(_) => "Eigene Wandhöhe ab Wandfuß. Die Geschosshöhe bleibt erhalten.".into(),
            Self::Licht(_) => "Wände ohne eigene Höhe folgen. Die Fußbodenhöhen bleiben erhalten.".into(),
            Self::Fuss(_) => "Kote der Bezugsebene ab Modellnull. Abhängige Höhenversätze werden neu berechnet. Absolute Koten bleiben erhalten.".into(),
            Self::Traufe(i) if m.daecher[i].art == "Flach" => "Kote ab Modellnull einschließlich Höhenversatz.".into(),
            Self::Traufe(_) => "Kote ab Modellnull einschließlich Höhenversatz. Bei gleicher Neigung bewegt sich der First mit.".into(),
            Self::First(_) => "Kote ab Modellnull einschließlich Höhenversatz. Die Traufe bleibt stehen, die Neigung ändert sich.".into(),
            Self::Neigung(_) => "Neigung in Prozent bei gleicher Traufe und Spannweite.".into(),
        };
        crate::sprache::t(&hinweis).to_owned()
    }

    pub fn wert(self, m: &Modell) -> Option<Wert> {
        Some(Wert::Zahl(match self {
            Self::Ecke(k, b) => {
                let w = m.waende.get(k)?;
                return Some(Wert::Ort(if b { w.b } else { w.a }));
            }
            Self::Laenge(k) => m.waende.get(k)?.laenge(),
            Self::Wandhoehe(k) => m.wandhoehe(m.waende.get(k)?)?,
            Self::Oeffnung(k, j, rand) => {
                let o = m.waende.get(k)?.oeffnungen.get(j)?;
                match rand {
                    Kante::Anfang | Kante::Station => o.ab,
                    Kante::StationB => o.masskette(m.waende[k].laenge())?[2],
                    Kante::Ende => o.ab + o.breite,
                    Kante::Breite => o.breite,
                    Kante::Unterkante => o.bruestung?,
                    Kante::Sturz => o.bruestung? + o.hoehe?,
                    Kante::Hoehe => o.hoehe?,
                }
            }
            Self::Fuss(k) => m.ebenen.get(k)?.z?,
            Self::Licht(k) => m.ebenen.get(k)?.hoehe?,
            Self::Traufe(i) | Self::First(i) | Self::Neigung(i) => {
                let d = m.daecher.get(i)?;
                match self {
                    Self::First(_) => d.traufe + m.dz(&d.staffel) + lauf(d)? * d.prozent / 100.,
                    Self::Neigung(_) => {
                        lauf(d)?;
                        d.prozent
                    }
                    _ => d.traufe + m.dz(&d.staffel),
                }
            }
        }))
    }

    pub fn vorschau(self, alt: &Modell, wert: Wert) -> Result<Option<Modell>, String> {
        if Some(wert) == self.wert(alt) {
            return Ok(None);
        }
        let mut neu = alt.clone();
        let fehlt = "Das Bauteil ist nicht mehr vorhanden. Bitte erneut auswählen.";
        match self {
            Self::Ecke(k, b) => {
                let Wert::Ort(p) = wert else {
                    return Err("X und Y eingeben.".into());
                };
                ecke(alt, &mut neu, k, b, p)?;
            }
            Self::Laenge(k) => {
                let w = alt.waende.get(k).ok_or(fehlt)?;
                ecke(alt, &mut neu, k, true, w.punkt(wert.scalar()?))?;
            }
            Self::Wandhoehe(k) => {
                let w = alt.waende.get(k).ok_or(fehlt)?;
                if alt.wandfuge(w).is_some() {
                    return Err(format!(
                        "{} endet an einer gebundenen Fuge. Zuerst den Anschluss prüfen.",
                        w.id
                    ));
                }
                neu.waende[k].hoehe = Some(wert.scalar()?);
            }
            Self::Oeffnung(k, j, rand) => {
                let v = wert.scalar()?;
                let w = neu.waende.get_mut(k).ok_or(fehlt)?;
                let laenge = w.laenge();
                let o = w.oeffnungen.get_mut(j).ok_or(fehlt)?;
                match rand {
                    Kante::Anfang => {
                        o.breite = o.ab + o.breite - v;
                        o.ab = v;
                    }
                    Kante::Ende => o.breite = v - o.ab,
                    Kante::Station => o.ab = v,
                    Kante::StationB => {
                        let ab = laenge - o.breite - v;
                        if v < 0. || ab < -1e-8 {
                            return Err("Diese Öffnung läge außerhalb der Wand.".into());
                        }
                        o.ab = ab.max(0.);
                    }
                    Kante::Breite => o.breite = v,
                    Kante::Unterkante => {
                        if let Some((b, h)) = o.bruestung.zip(o.hoehe) {
                            o.hoehe = Some((b + h) - v);
                        }
                        o.bruestung = Some(v);
                    }
                    Kante::Sturz => {
                        let b = o
                            .bruestung
                            .ok_or("Zuerst die Unterkante ab Wandfuß angeben.")?;
                        o.hoehe = Some(v - b);
                    }
                    Kante::Hoehe => o.hoehe = Some(v),
                }
                let text = "Öffnung von Hand bearbeitet. Lage und Maße am Bau prüfen.";
                if !o.offen.iter().any(|t| t == text) {
                    o.offen.push(text.into());
                }
            }
            Self::Fuss(k) => {
                neu.ebenen.get_mut(k).ok_or(fehlt)?.z = Some(wert.scalar()?);
                neu.teilplatten_nachfuehren();
            }
            Self::Licht(k) => neu.ebenen.get_mut(k).ok_or(fehlt)?.hoehe = Some(wert.scalar()?),
            Self::Traufe(i) | Self::First(i) | Self::Neigung(i) => {
                let v = wert.scalar()?;
                let d = neu.daecher.get_mut(i).ok_or(fehlt)?;
                let dz = alt.dz(&d.staffel);
                let flach = "Ein Flachdach hat keinen First. Die Dachhöhe bearbeiten.";
                match self {
                    Self::Traufe(_) => d.traufe = v - dz,
                    Self::First(_) => {
                        d.prozent = (v - dz - d.traufe) * 100. / lauf(d).ok_or(flach)?
                    }
                    _ => {
                        lauf(d).ok_or(flach)?;
                        d.prozent = v;
                    }
                }
            }
        }
        neu.pruefen()?;
        neu.schutz_oben(alt)?;
        massfolgen(alt, &neu)?;
        if neu == *alt {
            return Ok(None);
        }
        let vorher = self
            .wert(alt)
            .map_or_else(|| "offen".into(), Wert::protokolltext);
        neu.hinweise.push(format!(
            "Manueller Entwurf · {} · {} → {} {} · Am Bau prüfen.",
            self.name(alt),
            vorher,
            wert.protokolltext(),
            self.einheit(alt)
        ));
        Ok(Some(neu))
    }
}

const EPS: f64 = 1e-6;

fn verbund<'a>(
    m: &'a Modell,
    w: &'a Wand,
    b: bool,
) -> impl Iterator<Item = (usize, &'a Wand, bool)> {
    let p = if b { w.b } else { w.a };
    m.waende.iter().enumerate().filter_map(move |(k, v)| {
        if w.ebene != v.ebene || w.staffel != v.staffel {
            return None;
        }
        let ende = dist(p, v.b) <= EPS;
        (ende || dist(p, v.a) <= EPS).then_some((k, v, ende))
    })
}

fn ecke(alt: &Modell, neu: &mut Modell, k: usize, b: bool, p: Punkt) -> Result<(), String> {
    let w = alt
        .waende
        .get(k)
        .ok_or("Bitte die Wand erneut auswählen.")?;
    for (i, v, ende) in verbund(alt, w, b) {
        if v.fixiert {
            return Err(format!(
                "{} ist fixiert. Die gemeinsame Ecke bleibt stehen.",
                v.id
            ));
        }
        let u = &mut neu.waende[i];
        if ende {
            u.b = p;
        } else {
            u.a = p;
            // Die Station zählt ab A. Bei beweglichem A den Abstand zu B
            // und die tatsächliche Spannweite jeder Öffnung erhalten.
            let delta = u.laenge() - v.laenge();
            for o in &mut u.oeffnungen {
                o.ab += delta;
                if o.ab < 0. && o.ab > -1e-12 {
                    o.ab = 0.;
                }
            }
        }
        let richtung =
            (v.b[0] - v.a[0]) * (u.b[0] - u.a[0]) + (v.b[1] - v.a[1]) * (u.b[1] - u.a[1]);
        if richtung <= 0. {
            return Err(format!(
                "{} · Die neue Ecke würde die Achse umkehren oder zusammenziehen.",
                v.id
            ));
        }
    }
    Ok(())
}
