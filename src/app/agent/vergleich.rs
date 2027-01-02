//! Vorschlagskarte wie in PLAN. Stabile Kennungen verbinden beide Stände.
//! Die Auswahl wechselt auch bei entfallenden Teilen zur richtigen Fassung.
use super::*;
use kontrolle::Mass;
use std::collections::{BTreeMap, BTreeSet};

type Werte = Vec<(&'static str, String)>;
type Position = (usize, usize, Option<usize>);
pub(super) fn sprung(m: &Modell, id: &str, neu: bool) -> Option<Entscheid> {
    m.waende.iter().enumerate().find_map(|(wand, w)| {
        let oeffnung = if w.id == id {
            None
        } else {
            Some(w.oeffnungen.iter().position(|o| o.id == id)?)
        };
        Some(Entscheid::Teil {
            neu,
            ebene: w.ebene,
            wand,
            oeffnung,
        })
    })
}
#[derive(PartialEq)]
struct Daten {
    ort: Position,
    typ: String,
    werte: Werte,
    masse: Vec<Mass>,
    fixiert: bool,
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
                masse: w.dicke.map(|_| Mass::Dicke).into_iter().collect(),
                fixiert: w.fixiert,
            },
        );
        for (j, o) in w.oeffnungen.iter().enumerate() {
            let mut werte = vec![
                ("Art", o.art.clone()),
                ("Wand", w.id.clone()),
                ("Station", wert(Some(o.ab))),
                ("Erste Laibung", punkt(w.punkt(o.ab))),
                ("Zweite Laibung", punkt(w.punkt(o.ab + o.breite))),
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
                ("Fixiert", if w.fixiert { "Ja" } else { "Nein" }.into()),
            ];
            if let Some(f) = m.fensterpruefung(&o.id) {
                werte.push(("Fensterbefund", format!("{} · {}", f.befund, f.beleg)));
                werte.push((
                    "Bildnummern",
                    f.bilder
                        .iter()
                        .map(|n| format!("#{n}"))
                        .collect::<Vec<_>>()
                        .join(", "),
                ));
            }
            if let Some(a) = &m.ausbau {
                let g = a.stil(&o.id, &o.art, w.ebene);
                if !g.art.is_empty() {
                    werte.push(("Darstellung", g.art));
                }
                if let Some(n) = g.felder {
                    werte.push(("Felder", n.to_string()));
                }
                if let Some(b) = g.oberlicht {
                    werte.push(("Oberlicht", if b { "Ja" } else { "Nein" }.into()));
                }
            }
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
                    masse: [
                        o.bruestung.map(|_| Mass::Bruestung),
                        o.hoehe.map(|_| Mass::Oeffnungshoehe),
                    ]
                    .into_iter()
                    .flatten()
                    .collect(),
                    fixiert: w.fixiert,
                },
            );
        }
    }
    res
}
impl Vergleich {
    /// Für die Nachprüfung nur den sichtbaren Geometrieunterschied einsetzen.
    /// Belegtexte, Messbuch und frühere Dialoge gehören nicht in die Vorlage.
    pub(super) fn unterschied(&self, id: &str) -> String {
        let Some(t) = self.teile.iter().find(|t| t.id == id) else {
            return String::new();
        };
        let wert = |d: &Option<Daten>, feld: &str| {
            d.as_ref()
                .and_then(|d| d.werte.iter().find(|(k, _)| *k == feld))
                .map_or_else(|| "fehlt".to_owned(), |(_, s)| s.clone())
        };
        let mut zeilen = Vec::new();
        for feld in [
            "Art",
            "Achse A",
            "Achse B",
            "Station",
            "Breite",
            "Brüstung",
            "Höhe",
            "Dicke",
            "Fußpunkt Z",
            "Sturz Z",
        ] {
            let a = wert(&t.vorher, feld);
            let b = wert(&t.nachher, feld);
            if a != b {
                zeilen.push(format!("{feld} {a} → {b}"));
            }
        }
        if zeilen.is_empty() {
            String::new()
        } else {
            format!("\nVorher → Nachher · {}", zeilen.join(", "))
        }
    }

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
        zaehl!("Fensterbefunde", fensterbuch);
        zaehl!("Nachaufnahmen", sichtluecken);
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
    pub(super) fn zeigen(
        &mut self,
        ui: &mut Ui,
        gueltig: bool,
        nachher: bool,
        wahl: Option<&str>,
        agent: bool,
        edit: bool,
    ) -> Option<Entscheid> {
        let mut aktion = None;
        if !self.projekt.is_empty() {
            CollapsingHeader::new(crate::sprache::t("Projekt und weitere Änderungen"))
                .default_open(self.teile.is_empty())
                .show(ui, |ui| {
                    for (label, a, b) in &self.projekt {
                        vergleich(ui, label, a, b);
                    }
                });
        }
        if self.teile.is_empty() {
            return None;
        }
        const N: usize = 4;
        let seiten = self.teile.len().div_ceil(N);
        self.seite = self.seite.min(seiten - 1);
        let nr = self.seite;
        if let Some(index) = self.teile.iter().position(|t| Some(t.id.as_str()) == wahl) {
            if index / N != nr
                && ui
                    .link(crate::sprache::t("Zur Auswahl in der Liste"))
                    .clicked()
            {
                self.seite = index / N;
            }
        }
        if seiten > 1 {
            ui.horizontal(|ui| {
                if ui.add_enabled(nr > 0, Button::new("‹")).clicked() {
                    self.seite -= 1;
                }
                ui.label(txt(crate::sprache::satz!(
                    "Bauteile · {} / {}",
                    nr + 1,
                    seiten
                )));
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
                    .on_hover_text(crate::sprache::t("In der Zeichnung auswählen"))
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
            ui.horizontal_wrapped(|ui| {
                for (ist_neu, name, stand) in [(false,"Vorher",&t.vorher),(true,"Nachher",&t.nachher)] {
                    if let Some(teil) = stand {
                        let gewaehlt = wahl == Some(t.id.as_str()) && nachher == ist_neu;
                        if ui.add_enabled(gueltig, Button::new(name).selected(gewaehlt))
                            .on_hover_text(crate::sprache::satz!("{} · {name} in der Zeichnung", t.id)).clicked() {
                            let (ebene, wand, oeffnung) = teil.ort;
                            aktion = Some(Entscheid::Teil { neu:ist_neu, ebene, wand, oeffnung });
                        }
                    } else {
                        ui.label(txt(crate::sprache::satz!("{name} · fehlt")));
                    }
                }
                if agent && neu && ui.add_enabled(gueltig, Button::new(txt("Nachprüfung …").color(TEAL)).frame(false)).clicked() {
                    aktion = Some(Entscheid::Nachpruefung(t.id.clone(),
                        format!("Prüfe nur {} {} in der Vorschau. Vergleiche Lage und Maße mit den ausgewählten Belegen. Korrigiere nur nachweisbare Fehler. Was muss ich sonst nachmessen?",d.typ,t.id)));
                }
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
                            if !alt.is_empty() {
                                rest.push(format!("{k} {alt}"));
                            }
                        } else {
                            vergleich(ui, k, alt, neu);
                        }
                    }
                    if !rest.is_empty() {
                        CollapsingHeader::new(crate::sprache::t("Unverändert"))
                            .id_salt(("gleich", &t.id))
                            .show(ui, |ui| {
                                ui.label(txt(crate::ki::anzeigen(&rest.join(" · "))));
                            });
                    }
                }
                _ => {
                    let text = txt(crate::ki::anzeigen(
                        &d.werte
                            .iter()
                            .filter(|(_, x)| !x.is_empty())
                            .map(|(k, x)| format!("{k} {x}"))
                            .collect::<Vec<_>>()
                            .join(" · "),
                    ))
                    .size(12.);
                    ui.label(if neu { text } else { text.strikethrough() });
                }
            }
            if edit && neu && !d.fixiert {
                for &mass in d
                    .masse
                    .iter()
                    .filter(|x| t.vorher.as_ref().is_none_or(|a| !a.masse.contains(*x)))
                {
                    let name = mass.titel(&d.typ);
                    if ui.add_enabled(gueltig, Button::new(txt(crate::sprache::satz!("{name} offen lassen")).color(TEAL)).frame(false))
                        .on_hover_text(crate::sprache::t("Nur das neu vorgeschlagene Maß aus der Vorschau entfernen. Über „Vorige Fassung“ rückgängig machen.")).clicked() {
                        aktion = Some(Entscheid::MassOffen(t.id.clone(),mass));
                    }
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
            ui.label(txt(crate::ki::anzeigen(a)).color(SUB).strikethrough());
        }
        if !b.is_empty() {
            ui.label(txt("→"));
            ui.label(bold(crate::ki::anzeigen(b), 12.5).color(TEAL));
        } else {
            ui.label(txt("→ entfällt").color(WARNUNG));
        }
    });
}
