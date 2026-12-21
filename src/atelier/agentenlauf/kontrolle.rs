//! Lokale Prüfung des tatsächlichen Unterschieds. Weder ein Modellaufruf noch
//! ein Messnachweis. Die Kennungen sind dieselben wie in der Zeichnung.
use super::*;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) enum Art {
    Widerspruch,
    Offen,
    Pruefen,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Mass {
    Dicke,
    Bruestung,
    Oeffnungshoehe,
}
impl Mass {
    pub(crate) fn titel(self, art: &str) -> &'static str {
        match self {
            Self::Dicke => "Wanddicke",
            Self::Bruestung if art == "Fenster" => "Brüstung",
            Self::Bruestung => "Schwelle",
            Self::Oeffnungshoehe => "Öffnungshöhe",
        }
    }

    /// Keine Ersatzwerte: Nur eine neu ergänzte Angabe darf wieder offen
    /// bleiben. Vorher schon vorhandene Maße werden hier nie entfernt.
    pub(crate) fn offen_lassen(self, alt: &Modell, v: &Modell, id: &str) -> Result<Modell, String> {
        let mut neu = v.clone();
        let gesperrt =
            "Nur neue, ungesperrte Maße der aktuellen Vorschau lassen sich hier offen lassen.";
        let titel = if self == Self::Dicke {
            if alt.waende.iter().any(|w| w.id == id && w.dicke.is_some()) {
                return Err(gesperrt.into());
            }
            let w = neu
                .waende
                .iter_mut()
                .find(|w| w.id == id && !w.fixiert)
                .ok_or(gesperrt)?;
            w.dicke.take().ok_or(gesperrt)?;
            self.titel("Wand")
        } else {
            let vorher = alt
                .waende
                .iter()
                .flat_map(|w| &w.oeffnungen)
                .find(|o| o.id == id);
            let o = neu
                .waende
                .iter_mut()
                .filter(|w| !w.fixiert)
                .flat_map(|w| &mut w.oeffnungen)
                .find(|o| o.id == id)
                .ok_or(gesperrt)?;
            if self == Self::Bruestung {
                if vorher.is_some_and(|o| o.bruestung.is_some()) {
                    return Err(gesperrt.into());
                }
                o.bruestung.take().ok_or(gesperrt)?;
            } else {
                if vorher.is_some_and(|o| o.hoehe.is_some()) {
                    return Err(gesperrt.into());
                }
                o.hoehe.take().ok_or(gesperrt)?;
            }
            self.titel(&o.art)
        };
        neu.hinweise.push(format!(
            "{id} · {titel} bei der Prüfung der Vorschau offen gelassen. Unabhängig nachmessen."
        ));
        neu.pruefen()?;
        schutz::bestand(alt, &neu)?;
        Ok(neu)
    }
}

#[derive(Debug)]
pub(crate) struct Befund {
    pub id: String,
    pub art: Art,
    pub grund: String,
    pub schritt: String,
}

impl Befund {
    pub(crate) fn frage(&self) -> String {
        format!("Prüfe nur {} an der aktuellen Vorschau. {} {} Zeige, welche Belege die Korrektur stützen. Fehlt der Nachweis, benenne die nötige Aufnahme oder Messung. Lass unklare Maße offen und ändere keine anderen Bauteile.",
                self.id, self.grund, self.schritt)
    }
}

#[derive(Default)]
pub(crate) struct Pruefung {
    pub teile: usize,
    pub befunde: Vec<Befund>,
    pub sperre: Option<String>,
}

fn achse(alt: &Modell, a: &Wand, neu: &Modell, b: &Wand) -> bool {
    a.a != b.a
        || a.b != b.b
        || a.ebene != b.ebene
        || a.staffel != b.staffel
        || alt.wandfuss(a) != neu.wandfuss(b)
        || alt.wandhoehe(a) != neu.wandhoehe(b)
}

pub(crate) fn wand_offen(m: &Modell, w: &Wand) -> Vec<&'static str> {
    let mut fehlt = Vec::new();
    if m.wandfuss(w).is_none() {
        fehlt.push("Fußpunkt");
    }
    if m.wandhoehe(w).is_none() {
        fehlt.push("Wandhöhe");
    }
    if w.dicke.is_none() {
        fehlt.push("Wanddicke");
    }
    fehlt
}

pub(crate) fn feld_offen(o: &Oeffnung) -> Vec<&'static str> {
    let mut fehlt = Vec::new();
    if o.bruestung.is_none() {
        fehlt.push(if o.art == "Fenster" {
            "Brüstung"
        } else {
            "Schwelle"
        });
    }
    if o.hoehe.is_none() {
        fehlt.push("Öffnungshöhe");
    }
    fehlt
}

fn bildnummern(text: &str) -> impl Iterator<Item = usize> + '_ {
    text.split('#').skip(1).filter_map(|s| {
        let n = s.bytes().take_while(u8::is_ascii_digit).count();
        s[..n].parse().ok()
    })
}

/// Herkunftshinweise helfen bei der Auswahl. Erst die bestehende Medienpipeline
/// prüft Dateihash und Zeitpunkt. Ein Verweis allein bestätigt keine Aufnahme.
pub(crate) fn bilder(m: &Modell, w: &Wand, o: Option<&Oeffnung>) -> Vec<usize> {
    let mut nr = BTreeSet::new();
    let id = o.map_or(w.id.as_str(), |o| o.id.as_str());
    if let Some(o) = o {
        nr.extend(bildnummern(&o.quelle));
        if let Some(f) = m.fensterpruefung(&o.id) {
            nr.extend(f.bilder.iter().copied());
        }
    }
    if let Some(s) = m.kameralaeufe.last() {
        nr.extend(
            s.bilder
                .iter()
                .filter(|b| b.marken.iter().any(|p| p.id == id))
                .map(|b| b.bild),
        );
    }
    if nr.is_empty() || o.is_none() {
        nr.extend(bildnummern(&w.quelle));
        if let Some(v) = m.luecke(&w.id) {
            nr.extend(v.bilder.iter().copied());
        }
    }
    nr.into_iter().collect()
}

fn stil(m: &Modell, w: &Wand, o: &Oeffnung) -> ausbau::Gruppe {
    m.ausbau
        .as_ref()
        .map(|a| a.stil(&o.id, &o.art, w.ebene))
        .unwrap_or_default()
}

impl Pruefung {
    fn meldung(
        &mut self,
        id: &str,
        art: Art,
        grund: impl Into<String>,
        schritt: impl Into<String>,
    ) {
        self.befunde.push(Befund {
            id: id.into(),
            art,
            grund: grund.into(),
            schritt: schritt.into(),
        });
    }

    fn herkunft(&mut self, id: &str, quelle: &str, offen: &[String], n: usize, neu: bool) {
        if let Some(nr) = bildnummern(quelle).find(|&nr| nr == 0 || nr > n) {
            self.meldung(
                id,
                Art::Widerspruch,
                format!("Bild #{nr} fehlt im Quellenverzeichnis."),
                "Vergleiche Bildnummer und Original. Ordne den Beleg neu zu.",
            );
        } else if quelle.trim().is_empty() {
            self.meldung(
                id,
                Art::Offen,
                "Am Bauteil fehlt die Herkunft.",
                "Benenne die passende Aufnahme und die darauf erkennbare Kante.",
            );
        } else if neu {
            self.meldung(
                id,
                Art::Pruefen,
                "Die Geometrie ändert sich ohne neuen Beleg direkt am Bauteil.",
                "Vergleiche die Änderung mit der früheren Angabe und dem Original.",
            );
        }
        if !offen.is_empty() {
            self.meldung(id, Art::Offen, format!("Offene Hinweise am Bauteil · {}", offen.len()),
                "Prüfe die offenen Angaben im Bauteilvergleich. Trenne Bildannahmen von gemessenen Werten.");
        }
    }

    pub(crate) fn neu(alt: &Modell, neu: &Modell) -> Self {
        let mut p = Self::default();
        if let Err(e) = neu.pruefen().and_then(|_| schutz::bestand(alt, neu)) {
            p.sperre = Some(e);
            return p;
        }
        let waende: BTreeMap<_, _> = alt.waende.iter().map(|w| (w.id.as_str(), w)).collect();
        let mut felder: BTreeMap<_, _> = alt
            .waende
            .iter()
            .flat_map(|w| w.oeffnungen.iter().map(move |o| (o.id.as_str(), (w, o))))
            .collect();
        let befunde: BTreeMap<_, _> = neu
            .fensterbuch
            .iter()
            .flat_map(|e| e.nachher.iter().map(move |o| (o.id.as_str(), e)))
            .collect();
        let neu_geprueft: BTreeSet<_> = neu
            .fensterbuch
            .iter()
            .skip(alt.fensterbuch.len())
            .flat_map(|b| b.nachher.iter().map(|o| o.id.as_str()))
            .collect();
        let mut betroffen = BTreeSet::new();
        let mut aktiv = BTreeSet::new();
        let n = bildbezug::bildfolge(&neu.quellen).len();
        for w in &neu.waende {
            aktiv.insert(w.id.as_str());
            let vorher = waende.get(w.id.as_str()).copied();
            let verschoben = vorher.is_none_or(|a| achse(alt, a, neu, w));
            let geometrie =
                verschoben || vorher.is_some_and(|a| a.dicke != w.dicke || a.hoehe != w.hoehe);
            let sicht = neu.luecke(&w.id);
            let betrifft =
                geometrie || vorher.is_some_and(|a| a != w) || sicht != alt.luecke(&w.id);
            if betrifft {
                p.teile += 1;
                betroffen.insert(w.id.as_str());
                let fehlt = wand_offen(neu, w);
                if !fehlt.is_empty() {
                    let schritt = match (neu.wandhoehe(w).is_none() || neu.wandfuss(w).is_none(), w.dicke.is_none()) {
                        (true,true) => "Miss Fuß und Kopf im selben Höhenbezug und die Dicke an einer freien Stirnseite.",
                        (true,false) => "Miss Fuß und Kopf der Wand im selben Höhenbezug.",
                        _ => "Miss beide Wandseiten an einer freien Laibung oder Stirnseite. Eine Frontansicht reicht dafür nicht.",
                    };
                    p.meldung(
                        &w.id,
                        Art::Offen,
                        format!("Noch offen · {}", fehlt.join(", ")),
                        schritt,
                    );
                }
                if let Some(l) = sicht.filter(|l| l.status(neu) != sichtluecken::Status::Geklaert) {
                    let status = l.status(neu).text();
                    p.meldung(&w.id, Art::Offen, format!("{status} · Ein Teil der Wand war verdeckt."),
                        "Prüfe die hinterlegte Blickrichtung und vergleiche die freie Wandfläche mit der Nachaufnahme.");
                }
                if geometrie || vorher.is_some_and(|a| a.quelle != w.quelle || a.offen != w.offen) {
                    p.herkunft(
                        &w.id,
                        &w.quelle,
                        &w.offen,
                        n,
                        vorher.is_some_and(|a| a.quelle == w.quelle),
                    );
                    if w.dicke.is_some() && vorher.and_then(|a| a.dicke) != w.dicke {
                        p.meldung(&w.id, Art::Pruefen, "Die vorgeschlagene Dicke ist kein bestätigtes Aufmaß.",
                            "Kontrolliere Innen- und Außenseite unabhängig. Ohne Beleg die Wanddicke offen lassen.");
                    }
                }
            }
            for o in &w.oeffnungen {
                let alt_feld = felder.remove(o.id.as_str());
                let lage = verschoben
                    || alt_feld.is_none_or(|(a, b)| {
                        a.id != w.id
                            || b.ab != o.ab
                            || b.breite != o.breite
                            || b.bruestung != o.bruestung
                            || b.hoehe != o.hoehe
                            || b.art != o.art
                            || b.weiter_in != o.weiter_in
                    });
                if !lage
                    && !neu_geprueft.contains(o.id.as_str())
                    && alt_feld.is_some_and(|(a, b)| b == o && stil(alt, a, b) == stil(neu, w, o))
                {
                    continue;
                }
                p.teile += 1;
                if let Some((a, b)) = alt_feld {
                    if a.id != w.id {
                        p.meldung(&o.id, Art::Pruefen, format!("Neue Wandzuordnung · {} → {}", a.id, w.id),
                            "Vergleiche Wandrichtung, Geschoss und die absolute Unterkante in beiden Ständen.");
                    } else if dist(a.a, w.b) < 1e-6
                        && dist(a.b, w.a) < 1e-6
                        && (o.ab - (a.laenge() - b.ab - b.breite)).abs() > 1e-6
                    {
                        p.meldung(&o.id, Art::Widerspruch, "Die Wandachse ist umgedreht und die Laibung liegt an einer anderen Station.",
                            "Vergleiche den Abstand von der gleichen Wandecke mit dem Original.");
                    }
                }
                if let Some(f) = befunde.get(o.id.as_str()) {
                    if f.feld_veraendert(neu, &o.id) {
                        p.meldung(&o.id, Art::Widerspruch, "Das Feld weicht vom letzten Fensterbefund ab.",
                            "Prüfe die Feldgrenzen und die Zuordnung im Original. Nimm bei Verdeckung beide Laibungen schräg auf.");
                    } else if f.befund == "Annahme" || f.befund == "offen" {
                        p.meldung(&o.id, Art::Offen, format!("Letzter Fensterbefund · {}", f.befund),
                            "Prüfe die Unterkante an einem zweiten Standpunkt mit sichtbarem Fußboden.");
                    }
                }
                let fehlt = feld_offen(o);
                if !fehlt.is_empty() {
                    p.meldung(&o.id, Art::Offen, format!("Noch offen · {}", fehlt.join(", ")),
                        "Erfasse Fußboden, Unterkante und Sturz in einer Ansicht. Miss beide Höhen ab demselben Fußpunkt.");
                }
                if lage || alt_feld.is_some_and(|(_, b)| b.quelle != o.quelle || b.offen != o.offen)
                {
                    p.herkunft(
                        &o.id,
                        &o.quelle,
                        &o.offen,
                        n,
                        alt_feld.is_some_and(|(_, b)| b.quelle == o.quelle)
                            && !neu_geprueft.contains(o.id.as_str()),
                    );
                }
            }
        }
        for id in waende
            .keys()
            .copied()
            .filter(|id| !aktiv.contains(id))
            .chain(felder.keys().copied())
        {
            p.teile += 1;
            if !neu.reserviert(id) {
                let zusammen = neu
                    .zuordnungen
                    .iter()
                    .skip(alt.zuordnungen.len())
                    .find(|z| z.zusammengefasst && z.vorher.id == id);
                if let Some(z) = zusammen {
                    p.meldung(
                        id,
                        Art::Pruefen,
                        format!("Mit {} zusammengeführt.", z.nachher),
                        "Vergleiche Wand, Geschoss und Station der beiden Befunde.",
                    );
                } else {
                    p.meldung(id, Art::Widerspruch, "Das Bauteil entfällt.",
                        "Prüfe den Bestand in der Vorher-Ansicht. Eine Verdeckung begründet keine Löschung.");
                }
            }
        }
        p.ueberdeckungen(neu, &betroffen);
        if !neu.messbuch.leer() {
            let vorher = messbuch::Index::neu(alt);
            let nachher = messbuch::Index::neu(neu);
            let ziele: BTreeSet<_> = neu.messbuch.reihen.iter().map(|r| &r.ziel).collect();
            for z in ziele {
                let Some(id) = z.objekt() else { continue };
                let (Some(a), Some(b)) = (vorher.ergebnis(z), nachher.ergebnis(z)) else {
                    continue;
                };
                if a.werte == b.werte && a.bezug == b.bezug {
                    continue;
                }
                for (k, status) in b.status.iter().enumerate() {
                    if b.reihe.is_none_or(|r| r.werte[k].messung.is_none()) {
                        continue;
                    }
                    if matches!(
                        status,
                        messbuch::Status::Veraendert | messbuch::Status::Konflikt
                    ) {
                        p.meldung(id,Art::Widerspruch,format!("{} · Die Zeichnung passt nicht mehr zum bisherigen Messbezug.",z.namen()[k]),
                            "Prüfe den Bezug lokal im Messbuch. Korrigiere nur nach unabhängiger Kontrolle.");
                    }
                }
            }
        }
        for s in neu.kameralaeufe.iter().skip(alt.kameralaeufe.len()) {
            for k in &s.korrekturen {
                let zustand = if k.angewandt {
                    "Bildvorschlag"
                } else {
                    "Nicht angewandt"
                };
                p.meldung(&k.id, Art::Pruefen, format!("{zustand} · {} {:+.3} {} · Unsicherheit {:.3} {}",
                    k.kante, k.abweichung, neu.einheit, k.unsicherheit, neu.einheit),
                    "Vergleiche die Kante in den Überlagerungen beider Blickrichtungen und miss die Lage unabhängig nach.");
            }
            let mut schwach = BTreeSet::new();
            for b in &s.bilder {
                if b.projektion
                    .as_ref()
                    .is_some_and(|p| p.belastbar && p.kontrollen > 0)
                {
                    continue;
                }
                for marke in &b.marken {
                    if marke.rolle == "Ziel" && schwach.insert(&marke.id) {
                        p.meldung(&marke.id, Art::Offen, format!("Bild #{} liefert keine belastbare unabhängige Bildkontrolle.", b.bild),
                            "Ergänze einen seitlichen Blick mit festen Ecken und getrennten Kontrollpunkten.");
                    }
                }
            }
        }
        p.befunde
            .sort_by(|a, b| (a.art, &a.id).cmp(&(b.art, &b.id)));
        p
    }

    /// Nur deckungsgleiche Achsen, kein Toleranzband aus einer angenommenen
    /// Wanddicke. Schnittpunkte, gemeinsame Enden und gestapelte Wände zählen nicht.
    fn ueberdeckungen(&mut self, m: &Modell, betroffen: &BTreeSet<&str>) {
        if betroffen.is_empty() {
            return;
        }
        const EPS: f64 = 1e-6;
        let mut liste: Vec<_> = m
            .waende
            .iter()
            .map(|w| (w.a[0].min(w.b[0]), w.a[0].max(w.b[0]), w))
            .collect();
        liste.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut gemeldet = BTreeSet::new();
        for (i, &(_, ende, a)) in liste.iter().enumerate() {
            for &(start, _, b) in &liste[i + 1..] {
                if start > ende + EPS {
                    break;
                }
                if a.a[1].min(a.b[1]) > b.a[1].max(b.b[1]) + EPS
                    || b.a[1].min(b.b[1]) > a.a[1].max(a.b[1]) + EPS
                {
                    continue;
                }
                let (ziel, anderes) =
                    if betroffen.contains(a.id.as_str()) && !gemeldet.contains(&a.id) {
                        (a, b)
                    } else if betroffen.contains(b.id.as_str()) && !gemeldet.contains(&b.id) {
                        (b, a)
                    } else {
                        continue;
                    };
                let (von, bis) = (a.station(b.a), a.station(b.b));
                let l = a.laenge().min(von.max(bis)) - von.min(bis).max(0.);
                if l <= EPS || dist(a.punkt(von), b.a) > EPS || dist(a.punkt(bis), b.b) > EPS {
                    continue;
                }
                let z = m
                    .wandfuss(a)
                    .zip(m.wandhoehe(a))
                    .zip(m.wandfuss(b).zip(m.wandhoehe(b)));
                let (art, text) = match z {
                    Some(((u, h), (v, k))) if (u + h).min(v + k) > u.max(v) + EPS => (
                        Art::Widerspruch,
                        "Auch die Höhenbereiche überschneiden sich.",
                    ),
                    None if a.ebene == b.ebene && a.staffel == b.staffel => {
                        (Art::Offen, "Der Höhenbereich ist noch offen.")
                    }
                    _ => continue,
                };
                self.meldung(&ziel.id, art,
                    format!("Die Achse deckt sich auf {l:.3} {} mit {}. {text}",m.einheit,anderes.id),
                    "Prüfe Wandenden und Höhen im Schnitt. Kläre, ob dieselbe Wand zweimal erfasst wurde.");
                gemeldet.insert(&ziel.id);
            }
        }
    }
}
