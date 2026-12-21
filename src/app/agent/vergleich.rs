//! Vorschlagskarte wie in PLAN. Stabile Kennungen verbinden beide Stände.
//! Die Auswahl wechselt auch bei entfallenden Teilen zur richtigen Fassung.
use super::*;
use std::collections::{BTreeMap, BTreeSet};

type Werte = Vec<(&'static str, String)>;
type Position = (usize, usize, Option<usize>);
#[derive(PartialEq)]
struct Daten {
    ort: Position,
    typ: String,
    werte: Werte,
}
struct Teil {
    id: String,
    zurueck: bool,
    vorher: Option<Daten>,
    nachher: Option<Daten>,
}
#[derive(Default)]
pub(super) struct Vergleich {
    teile: Vec<Teil>,
    projekt: Vec<(&'static str, String, String)>,
    pub(super) zaehler: [usize; 3],
    pub(super) seite: usize,
}
fn teile(m: &Modell) -> BTreeMap<String, Daten> {
    let mut res = BTreeMap::new();
    let unit = if m.einheit == "m" { "m" } else { "rel." };
    let wert = |x: Option<f64>| {
        x.map_or_else(
            || "offen".into(),
            |v| format!("{} {unit}", (v * 1e6).round() / 1e6),
        )
    };
    let punkt = |p: [f64; 2]| format!("{} · {}", wert(Some(p[0])), wert(Some(p[1])));
    for (i, w) in m.waende.iter().enumerate() {
        let Some(e) = m.ebenen.get(w.ebene) else {
            continue;
        };
        let basis = |q: &str, h: &[String], mut werte: Werte| {
            werte.push(("Geschoss", e.name.clone()));
            werte.push(("Hauptebene", wert(e.z)));
            if !q.is_empty() {
                werte.push(("Beleg", q.to_owned()));
            }
            if !h.is_empty() {
                werte.push(("Offen", h.join(" · ")));
            }
            werte
        };
        let mut werte = basis(
            &w.quelle,
            &w.offen,
            vec![
                ("Achse A", punkt(w.a)),
                ("Achse B", punkt(w.b)),
                ("Länge", wert(Some(w.laenge()))),
                ("Dicke", wert(w.dicke)),
                ("Eingabehöhe", wert(w.hoehe.or(e.hoehe))),
                ("Höhe", wert(m.wandhoehe(w))),
                (
                    "Kopf an Wandfuß",
                    m.wandfuge(w)
                        .map_or_else(String::new, |f| format!("{} · {}", f.oben, f.beleg)),
                ),
                (
                    "Höhenbezug",
                    if w.hoehe.is_some() {
                        "Wand"
                    } else {
                        "Geschoss"
                    }
                    .to_owned(),
                ),
                ("Fixiert", if w.fixiert { "Ja" } else { "Nein" }.to_owned()),
                ("Gebäudeteil", w.staffel.clone()),
                ("Fußpunkt Z", wert(m.wandfuss(w))),
            ],
        );
        if let Some(v) = m.luecke(&w.id) {
            werte.push(("Sichtprüfung", v.status(m).text().into()));
            werte.push(("Verdeckung", v.beleg.clone()));
            werte.push(("Benötigter Blick", v.blick.clone()));
        }
        res.insert(
            w.id.clone(),
            Daten {
                ort: (w.ebene, i, None),
                typ: "Wand".into(),
                werte,
            },
        );
        for (j, o) in w.oeffnungen.iter().enumerate() {
            let mut werte = vec![
                ("Art", o.art.clone()),
                ("Wand", w.id.clone()),
                ("Station", wert(Some(o.ab))),
                ("Breite", wert(Some(o.breite))),
                ("Höhe", wert(o.hoehe)),
                ("Brüstung", wert(o.bruestung)),
                (
                    "Untere Kante Z",
                    wert(m.wandfuss(w).zip(o.bruestung).map(|(z, s)| z + s)),
                ),
                (
                    "Sturz Z",
                    wert(
                        m.wandfuss(w)
                            .zip(o.bruestung)
                            .zip(o.hoehe)
                            .map(|((z, s), h)| z + s + h),
                    ),
                ),
                ("Weiter in Wand", o.weiter_in.clone()),
            ];
            if let Some(band) = o.anschlag {
                werte.push((
                    "Band",
                    if band.band_b { "Bei B" } else { "Bei A" }.to_owned(),
                ));
                werte.push((
                    "Öffnungssinn",
                    if band.umgekehrt {
                        "Umgekehrt"
                    } else {
                        "Normal"
                    }
                    .to_owned(),
                ));
            }
            res.insert(
                o.id.clone(),
                Daten {
                    ort: (w.ebene, i, Some(j)),
                    typ: o.art.clone(),
                    werte: basis(&o.quelle, &o.offen, werte),
                },
            );
        }
    }
    res
}
impl Vergleich {
    pub(super) fn neu(alt: &Modell, neu: &Modell) -> Self {
        let mut v = Self::default();
        let mut a = teile(alt);
        let mut b = teile(neu);
        for id in a.keys().chain(b.keys()).cloned().collect::<BTreeSet<_>>() {
            let vorher = a.remove(&id);
            let nachher = b.remove(&id);
            if vorher.as_ref().map(|d| (&d.werte, &d.typ))
                == nachher.as_ref().map(|d| (&d.werte, &d.typ))
            {
                continue;
            }
            let n = if vorher.is_none() {
                0
            } else if nachher.is_none() {
                2
            } else {
                1
            };
            v.zaehler[n] += 1;
            v.teile.push(Teil {
                zurueck: neu.reserviert(&id),
                id,
                vorher,
                nachher,
            });
        }
        // Entfallende Teile stehen vorn, damit sie auch in großen Serien auffallen.
        v.teile
            .sort_by_key(|t| (t.nachher.is_some(), t.vorher.is_none()));
        let mut merkmal = |label, a: String, b: String| {
            if a != b {
                v.projekt.push((label, a, b));
            }
        };
        merkmal("Name", alt.name.clone(), neu.name.clone());
        merkmal("Bezugsteil", alt.hauptteil.clone(), neu.hauptteil.clone());
        merkmal("Adresse", alt.adresse.clone(), neu.adresse.clone());
        merkmal("Einheit", alt.einheit.clone(), neu.einheit.clone());
        let karte = |m: &Modell| {
            m.lage.as_ref().map_or_else(
                || "offen".into(),
                |l| {
                    format!(
                        "{} · Ost {} m · Süd {} m · {}° · Faktor {}",
                        l.id, l.ursprung[0], l.ursprung[1], l.winkel, l.faktor
                    )
                },
            )
        };
        merkmal("Kartenbezug", karte(alt), karte(neu));
        if alt.ort != neu.ort {
            v.projekt.push((
                "Öffentliche Geodaten",
                String::new(),
                if neu.ort.is_some() {
                    "Stand aktualisiert"
                } else {
                    "Bezug gelöst"
                }
                .into(),
            ));
        }
        let mut liste = |label, alt: usize, neu: usize| {
            v.projekt.push((
                label,
                alt.to_string(),
                if alt == neu {
                    format!("{neu} · geändert")
                } else {
                    neu.to_string()
                },
            ));
        };
        macro_rules! zaehl {
            ($name:literal,$feld:ident) => {
                if alt.$feld != neu.$feld {
                    liste($name, alt.$feld.len(), neu.$feld.len());
                }
            };
        }
        zaehl!("Geschosse", ebenen);
        zaehl!("Höhenstaffeln", staffeln);
        zaehl!("Gebundene Wandanschlüsse", wandfugen);
        zaehl!("Öffnungszuordnungen", zuordnungen);
        zaehl!("Zurückgestellte Gruppen", alternativen);
        zaehl!("Treppen", treppen);
        zaehl!("Dächer", daecher);
        zaehl!("Teilgeschosse", teilgeschosse);
        zaehl!("Flächen", flaechen);
        zaehl!("Raumstempel", raeume);
        zaehl!("Bildeinpassungen", bildbezuege);
        zaehl!("Kameraprüfungen", kameralaeufe);
        zaehl!("Begehungen", begehungen);
        if alt.ausbau != neu.ausbau {
            let n = |m: &Modell| m.ausbau.as_ref().map_or(0, |a| a.details.len());
            liste("Darstellungsdetails", n(alt), n(neu));
        }
        if alt.decke != neu.decke {
            let schicht = |m: &Modell| {
                m.decke
                    .map_or_else(|| "offen".to_owned(), |s| format!("{s} {}", m.einheit))
            };
            v.projekt
                .push(("Abschlussplatte", schicht(alt), schicht(neu)));
        }
        v
    }
    pub(super) fn zeigen(&mut self, ui: &mut Ui, gueltig: bool) -> Option<Entscheid> {
        let mut aktion = None;
        for (label, a, b) in &self.projekt {
            vergleich(ui, label, a, b);
        }
        if self.teile.is_empty() {
            return None;
        }
        const N: usize = 8;
        let seiten = self.teile.len().div_ceil(N);
        self.seite = self.seite.min(seiten - 1);
        let nr = self.seite;
        if seiten > 1 {
            ui.horizontal(|ui| {
                if ui.add_enabled(nr > 0, Button::new("‹")).clicked() {
                    self.seite -= 1;
                }
                ui.label(txt(format!("{} / {}", nr + 1, seiten)));
                if ui.add_enabled(nr + 1 < seiten, Button::new("›")).clicked() {
                    self.seite += 1;
                }
            });
        }
        for t in self.teile.iter().skip(self.seite * N).take(N) {
            let neu = t.nachher.is_some();
            let d = t.nachher.as_ref().or(t.vorher.as_ref()).unwrap();
            let (zustand, farbe) = if t.zurueck {
                ("zurückgestellt", WARNUNG)
            } else if !neu {
                ("entfällt", RED)
            } else if t.vorher.is_none() {
                ("neu", GUT)
            } else {
                ("geändert", TEAL)
            };
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(
                        gueltig,
                        Button::new(bold(format!("{} · {}", d.typ, t.id), 13.).color(TEAL))
                            .frame(false),
                    )
                    .on_hover_text("In der Zeichnung auswählen")
                    .clicked()
                {
                    let (ebene, wand, oeffnung) = d.ort;
                    aktion = Some(Entscheid::Teil {
                        neu,
                        ebene,
                        wand,
                        oeffnung,
                    });
                }
                ui.label(txt(zustand).color(farbe));
            });
            match (&t.vorher, &t.nachher) {
                (Some(a), Some(b)) => {
                    let mut rest = Vec::new();
                    for k in a
                        .werte
                        .iter()
                        .chain(&b.werte)
                        .map(|p| p.0)
                        .collect::<BTreeSet<_>>()
                    {
                        let alt = a
                            .werte
                            .iter()
                            .find(|p| p.0 == k)
                            .map_or("", |p| p.1.as_str());
                        let neu = b
                            .werte
                            .iter()
                            .find(|p| p.0 == k)
                            .map_or("", |p| p.1.as_str());
                        if alt == neu {
                            rest.push(format!("{k} {alt}"));
                        } else {
                            vergleich(ui, k, alt, neu);
                        }
                    }
                    if !rest.is_empty() {
                        ui.label(txt(rest.join(" · ")).size(11.).color(SUB));
                    }
                }
                _ => {
                    let text = txt(d
                        .werte
                        .iter()
                        .map(|(k, x)| format!("{k} {x}"))
                        .collect::<Vec<_>>()
                        .join(" · "))
                    .size(12.);
                    ui.label(if neu { text } else { text.strikethrough() });
                }
            }
        }
        aktion
    }
}

fn vergleich(ui: &mut Ui, k: &str, a: &str, b: &str) {
    ui.horizontal_wrapped(|ui| {
        ui.label(txt(k));
        if !a.is_empty() {
            ui.label(txt(a).color(SUB).strikethrough());
        }
        if !b.is_empty() {
            ui.label(bold(b, 12.5).color(TEAL));
        }
    });
}
