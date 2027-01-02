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
        ui.label(txt(crate::sprache::satz!(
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
        ui.menu_button(if folgt{crate::sprache::t("Wandkopf · Dachbindung")}else{crate::sprache::t("Wandkopf · Gerade")},|ui|{
            ui.set_max_width(315.);
            if folgt{
                ui.label(crate::sprache::t("Die Eingabehöhe gilt außerhalb der gebundenen Dachflächen. Das vorhandene Profil lässt sich nur vergleichen."));
                if wild{ui.label(txt("Die gemeinsame Bindung im obersten Geschoss wird einzeln an den übrigen Wänden gespeichert.").color(WARNUNG));}
                if ui.button(crate::sprache::t("Diese Wand von der Dachfläche lösen")).clicked(){neu=true;ui.close_menu();}
            }else{
                ui.label(crate::sprache::t("Die Wand folgt den Dachflächen des Gebäudeteils. Bei fehlender Dicke oder mehreren Dachanschlüssen bleibt der genaue Wandkopf offen."));
                if ui.button(crate::sprache::t("An Dachfläche anschließen")).clicked(){neu=true;ui.close_menu();}
            }
        });
    });
    if folgt {
        ui.label(txt(crate::sprache::satz!(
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

fn geometrie(ui: &mut Ui, m: &mut Modell, b: &mut Blatt, k: usize, edit: bool, detail: bool) {
    let einheit = if m.einheit == "m" { "m" } else { "rel." };
    if b.loch.is_none() && k < m.waende.len() {
        dachanschluss(ui, m, k, edit);
    }
    let fugenhoehe = m.waende.get(k).is_some_and(|w| m.wandfuge(w).is_some());
    let hoehe = m.waende.get(k).and_then(|w| m.wandhoehe(w));
    let Some(w) = m.waende.get_mut(k) else { return };
    if edit {
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut w.fixiert, crate::sprache::t("Wand fixieren"))
                .on_hover_text(crate::sprache::t(
                    "Schützt die Wand und alle ihre Öffnungen vor Änderungen.",
                ));
            if ui.small_button(crate::sprache::t("Zum Projekt")).clicked() {
                b.wahl(None, None);
            }
        });
    } else {
        ui.label(txt("Schreibgeschützte Quelle"));
    }
    let mut loeschen = false;
    let feld = |ui: &mut Ui, name: &str, v: &mut Option<f64>| wertfeld(ui, name, v, einheit == "m");
    let zahlfeld = |ui: &mut Ui, name: &str, v: &mut f64| pflichtwert(ui, name, v, einheit == "m");
    ui.add_enabled_ui(edit && !w.fixiert, |ui| {
            let spalte=((ui.available_width()-12.)*0.49).clamp(92.,173.);
            if let Some(j) = b.loch.filter(|j| *j < w.oeffnungen.len()) {
                let laenge=w.laenge();
                let o = &mut w.oeffnungen[j];
                gruppe(ui,&format!("ABMESSUNGEN · {einheit}"));
                Grid::new(("öffnung", &o.id)).min_col_width(spalte).spacing(vec2(10.,3.)).show(ui,|ui|{
                    zahlfeld(ui,"Breite",&mut o.breite);
                    feld(ui,"Höhe",&mut o.hoehe);
                    feld(ui,"Brüstung",&mut o.bruestung);
                    ui.label(txt("Sturz"));
                    ui.label(bold(metrisch(o.bruestung.zip(o.hoehe).map(|(z,h)|z+h)),13.));
                    ui.end_row();
                });
                gruppe(ui,&format!("LAGE · {einheit}"));
                Grid::new(("lage",&o.id)).min_col_width(spalte).spacing(vec2(10.,3.)).show(ui,|ui|{
                    zahlfeld(ui,"Abstand ab A",&mut o.ab);
                    ui.label(txt("Abstand ab B"));
                    let rest=o.masskette(laenge).map(|[_, _, b]| b);
                    ui.label(bold(metrisch(rest),13.));
                    ui.end_row();
                    ui.label(txt("In Wand"));
                    if ui.link(format!("{} · {} {einheit}",w.id,zahl(laenge,2))).on_hover_text(crate::sprache::t("Zugehörige Wand auswählen")).clicked(){b.wahl(Some(k),None);}
                    ui.end_row();
                    if einheit=="m"{
                        if let Some(h)=o.hoehe.filter(|h|*h>0.&&o.breite>0.){
                            ui.label(txt("Öffnungsfläche"));
                            ui.label(bold(format!("{} m²",zahl(h*o.breite,3)),13.)).on_hover_text(crate::sprache::t("Breite × Höhe in der Zeichnung"));
                            ui.end_row();
                        }
                    }
                });
                gruppe(ui,"ÖFFNUNG");
                let vorher=o.art.clone();
                ui.horizontal_wrapped(|ui| {
                    for n in ["Fenster", "Tür", "Tor", "Öffnung"] {
                        ui.selectable_value(&mut o.art, n.to_string(), crate::sprache::t(n));
                    }
                });
                if o.art=="Tor" {
                    ui.checkbox(&mut o.plan_als_tuer,crate::sprache::t("In PLAN vereinfacht als Tür zeichnen"))
                        .on_hover_text(crate::sprache::t("In SURVEY bleibt das Tor erhalten. In einer neuen PLAN-Zeichnung erscheint es als Tür mit symbolischem Anschlag."));
                }else if vorher!=o.art {o.plan_als_tuer=false;}
                if o.art=="Tür" {
                    if let Some(a)=&mut o.anschlag {
                        ui.horizontal_wrapped(|ui|{
                            if ui.button(crate::sprache::t("Band wechseln")).clicked(){
                                a.band_b=!a.band_b;
                                a.umgekehrt=!a.umgekehrt;
                            }
                            if ui.button(crate::sprache::t("Seite wechseln")).clicked(){a.umgekehrt=!a.umgekehrt;}
                        });
                        if ui.button(crate::sprache::t("Anschlag offenlassen")).clicked(){o.anschlag=None;}
                    }else{
                        ui.label(txt("Anschlag offen. PLAN stellt eine Tür immer mit einem Anschlag dar.").color(WARNUNG));
                        if ui.button(crate::sprache::t("Anschlag festlegen")).clicked(){o.anschlag=Some(Default::default());}
                    }
                }else if vorher!=o.art {o.anschlag=None;}
                if detail {
                    let id=o.id.clone();
                    if let Some(n) = super::ansichten::wanddetail(ui,hoehe,w,&id) {
                        b.wahl(Some(k), Some(n));
                    }
                }
                let o=&mut w.oeffnungen[j];
                beleg(ui, &mut o.quelle, &mut o.offen);
                ui.menu_button(crate::sprache::t("Öffnung entfernen …"),|ui|{
                    ui.label(crate::sprache::satz!("{} aus {} entfernen?",o.id,w.id));
                    if ui.button(crate::sprache::t("Entfernen")).clicked(){loeschen=true; ui.close_menu();}
                    if ui.button(crate::sprache::t("Abbrechen")).clicked(){ui.close_menu();}
                });
                if loeschen{
                    w.oeffnungen.remove(j);
                    b.loch=None;loeschen=false;
                }
            } else {
                gruppe(ui, &format!("WAND · {einheit}"));
                Grid::new(("wand", &w.id))
                    .min_col_width(spalte)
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
                        ui.label(txt(crate::sprache::satz!("Aus Geschoss übernommen · {h} {einheit}")));
                    }
                }
                if ui
                    .button(crate::sprache::t("A und B tauschen"))
                    .on_hover_text(crate::sprache::t("Öffnungen bleiben am selben Ort."))
                    .clicked()
                {
                    w.drehen();
                }
                beleg(ui, &mut w.quelle, &mut w.offen);
                ui.menu_button(crate::sprache::t("Wand entfernen …"),|ui|{
                    ui.label(crate::sprache::satz!("{} mit {} Öffnungen entfernen?",w.id,w.oeffnungen.len()));
                    if ui.button(crate::sprache::t("Entfernen")).clicked(){loeschen=true;ui.close_menu();}
                    if ui.button(crate::sprache::t("Abbrechen")).clicked(){ui.close_menu();}
                });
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
                format!(
                    "{} · {} · {} {einheit}",
                    o.id,
                    crate::sprache::t(&o.art),
                    zahl(o.breite, 2)
                ),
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
                    .on_hover_text(crate::sprache::t(
                        "Zwei Laibungspunkte auf der Wand anklicken",
                    ))
                    .clicked()
                {
                    b.werkzeug(w);
                }
            }
        });
    }
}

fn metrisch(v: Option<f64>) -> String {
    v.map(|v| format!("{v:.3}").replace('.', crate::sprache::dezimal()))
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
            if !m.quellen.is_empty() && ui.button(crate::sprache::t("Original ansehen")).clicked() {
                self.platz.belege.anzeigen(&mut self.platz.blatt, m);
                self.platz.panel = Panel::Zu;
                return true;
            }
            if edit {
                if let Some(e) = m.ebenen.get(self.platz.blatt.ebene) {
                    if e.aufbau.is_some()
                        && ui
                            .button(crate::sprache::t("Deckenaufbau prüfen"))
                            .clicked()
                    {
                        self.messen(Ziel::Aufbau(e.name.clone()));
                        return true;
                    }
                    if ui
                        .button(crate::sprache::t("Geschossmaße prüfen"))
                        .clicked()
                    {
                        self.messen(Ziel::Ebene(e.name.clone()));
                        return true;
                    }
                }
            }
            return false;
        };
        let o = b.loch.and_then(|j| w.oeffnungen.get(j));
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
        ui.horizontal_wrapped(|ui| {
            ui.label(txt(&m.ebenen[w.ebene].name));
            if let Some(o) = o {
                ui.label(txt(format!("· {} · {}", w.id, crate::sprache::t(&o.art))));
            }
            if !w.staffel.is_empty() {
                ui.label(txt(&w.staffel));
            }
            if let Some(s) = sicht {
                let bildbefund = if s == Sichtbefund::Ungeprueft {
                    "Kein Sichtbefund"
                } else {
                    s.text()
                };
                let bildbefund = crate::sprache::t(bildbefund);
                ui.label(bold(format!("■ {bildbefund}"), 12.).color(s.farbe()))
                    .on_hover_text(crate::sprache::t(
                        "Sichtbefund am Bild. Die Maßkontrolle ist davon unabhängig.",
                    ));
            }
        });
        let index = Index::neu(m);
        let status = match o {
            Some(o) => index.ergebnis(&Ziel::Oeffnung(w.id.clone(), o.id.clone())),
            None => index.wandpruefung(&w.id),
        };
        if let Some(p) = status.as_ref().filter(|_| edit) {
            let stand = p.stand();
            let text = if stand == Status::Geprueft {
                if o.is_some() {
                    crate::sprache::satz!("Alle {} Öffnungsmaße geprüft", p.erledigt())
                } else {
                    "Wandmaße, Dicke und Lage geprüft".into()
                }
            } else if stand == Status::Fehlt && o.is_some_and(|o| o.bruestung.is_none()) {
                "Brüstung vor Ort messen".into()
            } else if p.status.iter().all(|s| *s == stand) && o.is_some() {
                crate::sprache::satz!(
                    "{} · alle {} Maße",
                    crate::sprache::t(stand.text()),
                    p.status.len()
                )
            } else {
                let name = p
                    .status
                    .iter()
                    .position(|s| *s == stand)
                    .and_then(|i| p.ziel.namen().get(i))
                    .copied()
                    .unwrap_or("Maß");
                format!(
                    "{} · {}",
                    crate::sprache::t(name),
                    crate::sprache::t(stand.text())
                )
            };
            ui.label(txt(text).color(super::super::pruefung::farbe(stand)))
                .on_hover_text(crate::sprache::t(stand.schritt()));
        }
        let mut messen = None;
        let mut original = false;
        let mut weitergehen = false;
        ui.horizontal_wrapped(|ui| {
            if let Some(p) = status.filter(|_| edit) {
                if ui
                    .add(aktionstaste(crate::sprache::t("Maße prüfen")))
                    .on_hover_text(p.ziel.anzeige())
                    .clicked()
                {
                    messen = Some(p.ziel);
                }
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
                    .button(crate::sprache::t("Weiter ›"))
                    .on_hover_text(crate::sprache::t("Nächstes Fenster mit offener Messung"))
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
                    crate::sprache::t("Es gibt kein weiteres Fenster mit offener Maßkontrolle."),
                    false,
                );
            }
            return true;
        }
        if pruefen {
            ui.horizontal_wrapped(|ui| {
                self.platz.blatt.ausschnitt_taste(ui, m);
                if ui.button(crate::sprache::t("Schnitt")).clicked() {
                    self.platz.blatt.ansicht(Sicht::Schnitt);
                }
                if ui.button(crate::sprache::t("Gesamtmodell")).clicked() {
                    self.platz.blatt.prueffarben_setzen(false);
                }
            });
        }
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut kontext.tab, 0, crate::sprache::t("Bearbeiten"));
            ui.selectable_value(
                &mut kontext.tab,
                1,
                if o.is_some() {
                    crate::sprache::t("Belege")
                } else {
                    crate::sprache::t("Anschlüsse")
                },
            );
            if pruefen {
                ui.selectable_value(&mut kontext.tab, 2, crate::sprache::t("Liste"));
            }
        });
        match kontext.tab {
            0 => {
                if edit && o.is_none() {
                    ui.horizontal_wrapped(|ui| {
                        if ui.link(crate::sprache::t("Dicke prüfen")).clicked() {
                            self.messen(Ziel::Dicke(w.id.clone()));
                        }
                        if ui.link(crate::sprache::t("Vorderkante prüfen")).clicked() {
                            self.messen(Ziel::Lage(w.id.clone()));
                        }
                    });
                }
                geometrie(ui, m, &mut self.platz.blatt, k, edit, !self.ordnung.detail);
                if !self.ordnung.detail && self.platz.blatt.loch.is_none() {
                    let b = &self.platz.blatt;
                    if let Some(w) = b.objekt(m) {
                        let id = b
                            .loch
                            .and_then(|i| w.oeffnungen.get(i))
                            .map_or(&w.id, |o| &o.id);
                        gruppe(ui, "WANDANSICHT · A NACH B");
                        if let Some(n) = super::ansichten::wanddetail(ui, m.wandhoehe(w), w, id) {
                            self.platz.blatt.wahl(Some(k), Some(n));
                        }
                    }
                }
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
