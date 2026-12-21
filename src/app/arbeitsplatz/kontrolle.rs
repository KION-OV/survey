//! Direkte Eingabe, Befunde und gezielte Prüfung der aktuellen Auswahl.
use super::*;
use crate::atelier::{
    messbuch::{Index, Status, Ziel},
    raum::{fensterstand::Stand as Sichtbefund, schatten},
};

#[derive(Default)]
pub(super) struct Kontext {
    pub tab: u8,
    zuletzt: Option<(String, Option<String>)>,
}

fn dachanschluss(ui: &mut Ui, m: &mut Modell, k: usize, edit: bool) {
    let w = &m.waende[k];
    if let Some(f) = m.wandfuge(w) {
        ui.label(txt(format!(
            "Anschluss an {} · Höhe aus dem oberen Wandfuß",
            f.oben
        )));
        return;
    }
    let folgt = m.dachbindung(w);
    if !folgt && !m.daecher.iter().any(|d| d.staffel == w.staffel) {
        return;
    }
    let wild = m
        .ausbau
        .as_ref()
        .is_some_and(|s| s.ans_dach.iter().any(|id| id == "*"))
        && w.ebene + 1 == m.ebenen.len();
    let mut neu = false;
    ui.add_enabled_ui(edit&&!w.fixiert,|ui|{
        ui.menu_button(if folgt{"Wandkopf · Dachbindung"}else{"Wandkopf · Gerade"},|ui|{
            ui.set_max_width(315.);
            if folgt{
                ui.label("Die Eingabehöhe gilt außerhalb der gebundenen Dachflächen. Das vorhandene Profil lässt sich nur vergleichen.");
                if wild{ui.label(txt("Die gemeinsame Bindung im obersten Geschoss wird einzeln an den übrigen Wänden gespeichert.").color(WARNUNG));}
                if ui.button("Diese Wand von der Dachfläche lösen").clicked(){neu=true;ui.close_menu();}
            }else{
                ui.label("Die Wand folgt den Dachflächen des Gebäudeteils. Bei fehlender Dicke oder mehreren Dachanschlüssen bleibt der genaue Wandkopf offen.");
                if ui.button("An Dachfläche anschließen").clicked(){neu=true;ui.close_menu();}
            }
        });
    });
    if folgt {
        ui.label(txt(format!(
            "UK Dach · A {} · B {} m",
            metrisch(m.wandabschluss(w, w.a)),
            metrisch(m.wandabschluss(w, w.b))
        )));
    }
    if neu {
        let id = w.id.clone();
        let an = &mut m.ausbau.get_or_insert_with(Default::default).ans_dach;
        if wild {
            an.retain(|v| v != "*");
            for andere in m
                .waende
                .iter()
                .filter(|v| v.ebene + 1 == m.ebenen.len() && v.id != id)
            {
                if !an.contains(&andere.id) {
                    an.push(andere.id.clone());
                }
            }
        }
        an.retain(|v| *v != id);
        if !folgt {
            an.push(id.clone());
        }
        m.hinweise.push(format!(
            "Wand {id} · Dachbindung {}. Wandabschluss vor Ort prüfen.",
            if folgt { "gelöst" } else { "gesetzt" }
        ));
    }
}

fn geometrie(ui: &mut Ui, m: &mut Modell, b: &mut Blatt, k: usize, edit: bool) {
    let einheit = if m.einheit == "m" { "m" } else { "rel." };
    if b.loch.is_none() && k < m.waende.len() {
        dachanschluss(ui, m, k, edit);
    }
    let fugenhoehe = m.waende.get(k).is_some_and(|w| m.wandfuge(w).is_some());
    let Some(w) = m.waende.get_mut(k) else { return };
    ui.horizontal_wrapped(|ui| {
        if ui.button("Projekt").clicked() {
            b.wahl(None, None);
        }
        ui.label(txt("/"));
        if ui
            .selectable_label(b.loch.is_none(), RichText::new(&w.id).color(TEAL))
            .clicked()
        {
            b.wahl(Some(k), None);
        }
        ui.label(txt(&m.ebenen[w.ebene].name));
    });
    if edit {
        ui.checkbox(&mut w.fixiert, "Wand und Öffnungen fixieren");
    } else {
        ui.label(txt("Schreibgeschützte Quelle"));
    }
    let mut loeschen = false;
    ui.add_enabled_ui(edit && !w.fixiert, |ui| {
            if let Some(j) = b.loch.filter(|j| *j < w.oeffnungen.len()) {
                let o = &mut w.oeffnungen[j];
                gruppe(ui, &format!("{} · {einheit}", o.id));
                ui.horizontal_wrapped(|ui| {
                    for n in ["Fenster", "Tür", "Tor", "Öffnung"] {
                        ui.selectable_value(&mut o.art, n.to_string(), n);
                    }
                });
                if o.art=="Tor" {
                    ui.checkbox(&mut o.plan_als_tuer,"In PLAN vereinfacht als Tür zeichnen")
                        .on_hover_text("In SURVEY bleibt das Tor erhalten. In einer neuen PLAN-Zeichnung erscheint es als Tür mit symbolischem Anschlag.");
                }else{o.plan_als_tuer=false;}
                if o.art=="Tür" {
                    if let Some(a)=&mut o.anschlag {
                        ui.horizontal_wrapped(|ui|{
                            if ui.button("Band wechseln").clicked(){
                                a.band_b=!a.band_b;
                                a.umgekehrt=!a.umgekehrt;
                            }
                            if ui.button("Seite wechseln").clicked(){a.umgekehrt=!a.umgekehrt;}
                        });
                        if ui.button("Anschlag offenlassen").clicked(){o.anschlag=None;}
                    }else{
                        ui.label(txt("Anschlag offen. PLAN stellt eine Tür immer mit einem Anschlag dar.").color(WARNUNG));
                        if ui.button("Anschlag festlegen").clicked(){o.anschlag=Some(Default::default());}
                    }
                }else{o.anschlag=None;}
                Grid::new(("öffnung", &o.id))
                    .spacing(vec2(12., 6.))
                    .show(ui, |ui| {
                        zahlfeld(ui, "Abstand ab A", &mut o.ab);
                        zahlfeld(ui, "Breite", &mut o.breite);
                        feld(ui, "Brüstung", &mut o.bruestung);
                        feld(ui, "Höhe", &mut o.hoehe);
                    });
                beleg(ui, &mut o.quelle, &mut o.offen);
                if ui.button("Öffnung entfernen").clicked() {
                    w.oeffnungen.remove(j);
                    b.loch = None;
                }
            } else {
                gruppe(ui, &format!("WAND · {einheit}"));
                Grid::new(("wand", &w.id))
                    .spacing(vec2(12., 6.))
                    .show(ui, |ui| {
                        zahlfeld(ui, "A · X", &mut w.a[0]);
                        zahlfeld(ui, "A · Y", &mut w.a[1]);
                        zahlfeld(ui, "B · X", &mut w.b[0]);
                        zahlfeld(ui, "B · Y", &mut w.b[1]);
                        let l = w.laenge();
                        let mut ziel = l;
                        zahlfeld(ui, "Länge", &mut ziel);
                        if ziel != l && l > 1e-6 && ziel > 0. {
                            w.b = w.punkt(ziel);
                        }
                        feld(ui, "Dicke", &mut w.dicke);
                        if !fugenhoehe{feld(ui, "Höhe", &mut w.hoehe);}
                    });
                if w.hoehe.is_none() && !fugenhoehe {
                    if let Some(h) = m.ebenen[w.ebene].hoehe {
                        ui.label(txt(format!("Aus Geschoss übernommen · {h} {einheit}")));
                    }
                }
                if ui
                    .button("A und B tauschen")
                    .on_hover_text("Öffnungen bleiben am selben Ort.")
                    .clicked()
                {
                    w.drehen();
                }
                beleg(ui, &mut w.quelle, &mut w.offen);
                loeschen = ui
                    .button(format!(
                        "Wand und {} Öffnungen entfernen",
                        w.oeffnungen.len()
                    ))
                    .clicked();
            }
        });
    if loeschen {
        if let Some(a) = &mut m.ausbau {
            a.ans_dach.retain(|id| id != &m.waende[k].id);
        }
        m.waende.remove(k);
        b.wahl(None, None);
        return;
    }
    gruppe(ui, "ÖFFNUNGEN");
    for (j, o) in w.oeffnungen.iter().enumerate() {
        if ui
            .selectable_label(
                b.loch == Some(j),
                format!("{} · {} · {:.2} {}", o.id, o.art, o.breite, einheit),
            )
            .clicked()
        {
            b.loch = Some(j);
        }
    }
    if edit && !w.fixiert {
        ui.horizontal(|ui| {
            for w in [Werkzeug::Fenster, Werkzeug::Tuer] {
                if ui
                    .button(format!("+ {}", w.name()))
                    .on_hover_text("Zwei Laibungspunkte auf der Wand anklicken")
                    .clicked()
                {
                    b.werkzeug(w);
                }
            }
        });
    }
}

fn metrisch(v: Option<f64>) -> String {
    v.map(|v| format!("{v:.3}").replace('.', ","))
        .unwrap_or_else(|| "offen".into())
}

fn weiter(m: &Modell, b: &mut Blatt, alle: bool) -> bool {
    let index = Index::neu(m);
    let fenster = m
        .waende
        .iter()
        .enumerate()
        .flat_map(|(i, w)| {
            w.oeffnungen
                .iter()
                .enumerate()
                .filter_map(move |(j, o)| Sichtbefund::fuer(m, w, o).map(|s| (i, j, w, o, s)))
        })
        .collect::<Vec<_>>();
    let n = fenster
        .iter()
        .position(|(i, j, ..)| b.wand == Some(*i) && b.loch == Some(*j))
        .map(|k| k + 1)
        .unwrap_or_default();
    for &(k, j, w, o, _) in fenster.iter().cycle().skip(n).take(fenster.len()) {
        if b.wand == Some(k) && b.loch == Some(j) {
            continue;
        }
        if !alle
            && index
                .ergebnis(&Ziel::Oeffnung(w.id.clone(), o.id.clone()))
                .is_some_and(|p| p.stand() == Status::Geprueft)
        {
            continue;
        }
        b.wahl(Some(k), Some(j));
        b.ebene = w.ebene;
        if let Some(n) = m
            .platten(w.ebene)
            .ok()
            .and_then(|p| schatten::aussen(w, o, &p))
        {
            b.drehung = n[0].atan2(n[1]) as f32;
            b.blick = 0.07;
        }
        b.fit();
        return true;
    }
    false
}

impl App {
    /// true, wenn die angeforderte Ansicht vollständig gezeichnet wurde.
    pub(super) fn auswahlbereich(&mut self, ui: &mut Ui, m: &mut Modell, edit: bool) -> bool {
        let b = &self.platz.blatt;
        let pruefen = b.prueffarben();
        let Some((k, w)) = b.wand.and_then(|k| Some((k, m.waende.get(k)?))) else {
            self.platz.kontext.zuletzt = None;
            if pruefen {
                fenster::uebersicht(ui, m, &mut self.platz.blatt, &mut self.platz.fensterfilter);
                return true;
            }
            if !m.quellen.is_empty() && ui.button("Original ansehen").clicked() {
                self.platz.belege.anzeigen(&mut self.platz.blatt, m);
                self.platz.panel = Panel::Zu;
                return true;
            }
            if edit {
                if let Some(e) = m.ebenen.get(self.platz.blatt.ebene) {
                    if e.aufbau.is_some() && ui.button("Deckenaufbau prüfen").clicked() {
                        self.messen(Ziel::Aufbau(e.name.clone()));
                        return true;
                    }
                    if ui.button("Geschossmaße prüfen").clicked() {
                        self.messen(Ziel::Ebene(e.name.clone()));
                        return true;
                    }
                }
            }
            return false;
        };
        let o = b.loch.and_then(|j| w.oeffnungen.get(j));
        let z = o
            .map(|o| Ziel::Oeffnung(w.id.clone(), o.id.clone()))
            .unwrap_or_else(|| Ziel::Wand(w.id.clone()));
        let key = (w.id.clone(), o.map(|o| o.id.clone()));
        let kontext = &mut self.platz.kontext;
        if kontext.zuletzt.as_ref() != Some(&key) {
            kontext.zuletzt = Some(key);
            kontext.tab = if pruefen && o.is_none() { 1 } else { 0 };
        }
        if !pruefen && kontext.tab == 2 {
            kontext.tab = 0;
        }
        let aktiv = self.platz.fenster.aktiv(m, b) || self.platz.staffel.ausgang(m);
        if aktiv {
            return false;
        }
        let quelle = o.and_then(|o| m.fensterpruefung(&o.id));
        let bild = quelle.and_then(|t| t.bilder.first()).copied();
        let sicht = o.and_then(|o| Sichtbefund::fuer(m, w, o));
        let name = o
            .map(|o| format!("{} {}", o.art, o.id))
            .unwrap_or_else(|| format!("Wand {}", w.id));
        ui.horizontal_wrapped(|ui| {
            ui.label(title(&name, 17.));
            if let Some(s) = sicht {
                ui.label(bold(format!("■ {}", s.text()), 12.).color(s.farbe()))
                    .on_hover_text("Sichtbefund am Bild. Die Maßkontrolle ist davon unabhängig.");
            }
        });
        if let Some(o) = o {
            ui.label(txt(format!(
                "{} · {} · {}",
                w.id,
                m.ebenen[w.ebene].name,
                if w.staffel.is_empty() {
                    "Hauptebene"
                } else {
                    &w.staffel
                }
            )));
            ui.label(
                bold(
                    format!(
                        "Brüstung {}  ·  Sturz {} {}",
                        metrisch(o.bruestung),
                        metrisch(o.bruestung.zip(o.hoehe).map(|(z, h)| z + h)),
                        m.einheit
                    ),
                    13.,
                )
                .color(INK),
            );
            ui.label(txt(format!(
                "Breite {}  ·  Höhe {} {}",
                metrisch(Some(o.breite)),
                metrisch(o.hoehe),
                m.einheit
            )));
        } else {
            ui.label(txt(format!(
                "{} · Länge {} {} · Dicke {}",
                m.ebenen[w.ebene].name,
                metrisch(Some(w.laenge())),
                m.einheit,
                metrisch(w.dicke)
            )));
        }
        let status = Index::neu(m).ergebnis(&z);
        if let Some(p) = status.as_ref().filter(|_| edit) {
            let t = if let Some(v) = p.fehler() {
                if let Some(o) = o {
                    if o.bruestung.is_none() {
                        "Brüstung vor Ort messen".to_string()
                    } else if p.stand() == Status::Annahme {
                        "Bildannahme · Brüstung und Kanten nachmessen".to_string()
                    } else if matches!(p.stand(), Status::Unbelegt) {
                        "Unabhängige Maßkontrolle fehlt".to_string()
                    } else {
                        v.trim_start_matches(&p.ziel.titel())
                            .trim_start_matches(" · ")
                            .to_owned()
                    }
                } else {
                    v.trim_start_matches(&p.ziel.titel())
                        .trim_start_matches(" · ")
                        .to_owned()
                }
            } else {
                format!("Alle {} Maße geprüft", p.erledigt())
            };
            ui.label(txt(t).color(super::super::pruefung::farbe(p.stand())))
                .on_hover_text(p.stand().schritt());
        }
        let mut messen = None;
        let mut original = false;
        let mut weitergehen = false;
        ui.horizontal_wrapped(|ui| {
            if edit && primary(ui, "Maße prüfen").clicked() {
                messen = Some(z);
            }
            if !m.quellen.is_empty()
                && ui
                    .button(
                        bild.map(|n| format!("Bild #{n}"))
                            .unwrap_or_else(|| "Original".into()),
                    )
                    .clicked()
            {
                original = true;
            }
            if pruefen
                && ui
                    .button("Weiter ›")
                    .on_hover_text("Nächstes Fenster mit offener Messung")
                    .clicked()
            {
                weitergehen = true;
            }
        });
        if let Some(z) = messen {
            self.messen(z);
            return true;
        }
        if original {
            if let Some(n) = bild {
                self.platz.belege.start(&mut self.platz.blatt, m, n, false);
            } else {
                self.platz.belege.anzeigen(&mut self.platz.blatt, m);
            }
            self.platz.panel = Panel::Zu;
            return true;
        }
        if weitergehen {
            if !weiter(m, &mut self.platz.blatt, false) {
                self.melden(
                    "Es gibt kein weiteres Fenster mit offener Maßkontrolle.",
                    false,
                );
            }
            return true;
        }
        if pruefen {
            ui.horizontal_wrapped(|ui| {
                self.platz.blatt.ausschnitt_taste(ui, m);
                if ui.button("Schnitt").clicked() {
                    self.platz.blatt.ansicht(Sicht::Schnitt);
                }
                if ui.button("Gesamtmodell").clicked() {
                    self.platz.blatt.prueffarben_setzen(false);
                }
            });
        }
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut kontext.tab, 0, "Bearbeiten");
            ui.selectable_value(
                &mut kontext.tab,
                1,
                if o.is_some() { "Belege" } else { "Anschlüsse" },
            );
            if pruefen {
                ui.selectable_value(&mut kontext.tab, 2, "Liste");
            }
        });
        match kontext.tab {
            0 => {
                if edit && o.is_none() {
                    ui.horizontal_wrapped(|ui| {
                        if ui.link("Dicke prüfen").clicked() {
                            self.messen(Ziel::Dicke(w.id.clone()));
                        }
                        if ui.link("Vorderkante prüfen").clicked() {
                            self.messen(Ziel::Lage(w.id.clone()));
                        }
                    });
                }
                geometrie(ui, m, &mut self.platz.blatt, k, edit);
                true
            }
            2 => {
                fenster::uebersicht(ui, m, &mut self.platz.blatt, &mut self.platz.fensterfilter);
                true
            }
            _ => false,
        }
    }
}
