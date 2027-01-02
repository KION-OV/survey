//! Gemeinsamer Sturz, Teilung und Bildbelege auf der gewählten Wand.
use super::*;
use crate::atelier::{
    fenster::{Feld, Vorschlag},
    raum::{fensterstand::Stand as Pruefstand, schatten},
    Oeffnung,
};

pub(super) fn uebersicht(ui: &mut Ui, m: &Modell, b: &mut Blatt, filter: &mut String) {
    gruppe(ui, "FENSTER PRÜFEN");
    let mut felder = Vec::new();
    let mut zahl = std::collections::BTreeMap::new();
    for (i, w) in m.waende.iter().enumerate() {
        for (j, o) in w.oeffnungen.iter().enumerate() {
            if let Some(v) = Pruefstand::fuer(m, w, o) {
                *zahl.entry(v).or_insert(0usize) += 1;
                felder.push((i, j, w, o, v));
            }
        }
    }
    ui.label(txt("Die Farbe zeigt, wie die Öffnung belegt ist. Ein sichtbarer Umriss belegt das Maß noch nicht."));
    ui.horizontal_wrapped(|ui| {
        for (v, n) in zahl {
            let an = filter == v.text();
            if ui
                .selectable_label(
                    an,
                    RichText::new(format!("■ {n} {}", v.text()))
                        .color(v.farbe())
                        .strong(),
                )
                .clicked()
            {
                *filter = if an { String::new() } else { v.text().into() };
            }
        }
    });
    ui.horizontal(|ui| {
        ui.add(
            TextEdit::singleline(filter)
                .desired_width((ui.available_width() - 62.).max(60.))
                .hint_text(crate::sprache::t("Name, Etage, Bild oder Status")),
        );
        if ui.small_button(crate::sprache::t("Alle")).clicked() {
            filter.clear()
        }
    });
    let suche = filter.trim().to_lowercase();
    let luecken = super::sichtluecken::liste(ui, m, b, &suche);
    if !luecken {
        ScrollArea::vertical()
            .id_salt("fensterliste")
            .max_height(if b.loch.is_some() { 110. } else { 280. })
            .show(ui, |ui| {
                for (i, j, w, o, v) in felder {
                    let s = v.beschreibung(m, w, o);
                    if !suche.is_empty()
                        && !format!(
                            "{s} {} {}",
                            w.staffel,
                            m.fensterpruefung(&o.id).map_or("", |v| &v.beleg)
                        )
                        .to_lowercase()
                        .contains(&suche)
                    {
                        continue;
                    }
                    let h = o
                        .bruestung
                        .map_or("offen".into(), |n| format!("{n:.3} {}", m.einheit));
                    if ui
                        .selectable_label(
                            b.wand == Some(i) && b.loch == Some(j),
                            RichText::new(format!("■ {} · {} · UK {h}", o.id, o.art))
                                .color(v.farbe())
                                .strong(),
                        )
                        .on_hover_text(&s)
                        .clicked()
                    {
                        b.wahl(Some(i), Some(j));
                        b.ebene = w.ebene;
                        if let Some(n) = m
                            .platten(w.ebene)
                            .ok()
                            .and_then(|p| schatten::aussen(w, o, &p))
                        {
                            b.drehung = n[0].atan2(n[1]) as f32;
                            b.blick = 0.07;
                            b.fit();
                        }
                    }
                }
            });
    }
    ui.horizontal_wrapped(|ui| {
        b.ausschnitt_taste(ui, m);
        if b.wand.is_some() && ui.button(crate::sprache::t("Wandschnitt")).clicked() {
            b.ansicht(Sicht::Schnitt);
        }
        if ui.button(crate::sprache::t("Zurück zum Modell")).clicked() {
            b.prueffarben_setzen(false)
        }
    });
    if let Some(w) = b.objekt(m) {
        if let Some(o) = b.loch.and_then(|j| w.oeffnungen.get(j)) {
            ui.label(bold(
                format!("{} · {} · {}", o.id, w.id, m.ebenen[w.ebene].name),
                13.,
            ));
            if let (Some(a), Some(h)) = (o.bruestung, o.hoehe) {
                ui.label(txt(crate::sprache::satz!(
                    "Unterkante {a:.3} · Sturz {:.3} {}",
                    a + h,
                    m.einheit
                )));
            }
        }
    }
    ui.separator();
}
#[derive(Default)]
pub(super) struct Editor {
    start: Option<(String, String, Oeffnung)>,
    entwurf: Vorschlag,
    aus_gruppe: bool,
    nummern: String,
    pub vorschau: Option<Modell>,
    fehler: String,
}
fn eintragen(m: &mut Modell, b: &mut Blatt, k: usize, neu: Modell, id: &str) {
    let j = neu.waende[k].oeffnungen.iter().position(|o| o.id == id);
    *m = neu;
    b.wahl(Some(k), j);
}
impl Editor {
    pub fn in_bearbeitung(&self) -> bool {
        self.start.is_some()
    }
    pub fn abbrechen(&mut self) -> bool {
        let aktiv = self.start.is_some();
        *self = Self::default();
        aktiv
    }
    pub fn aktiv(&self, m: &Modell, b: &Blatt) -> bool {
        self.start.as_ref().is_some_and(|(p, wand, o)| {
            p == &m.id
                && b.wand.and_then(|k| m.waende.get(k)).is_some_and(|w| {
                    !w.fixiert
                        && wand == &w.id
                        && b.loch.and_then(|j| w.oeffnungen.get(j)) == Some(o)
                })
        })
    }
    pub fn zeigen(
        &mut self,
        ui: &mut Ui,
        m: &mut Modell,
        b: &mut Blatt,
        k: usize,
        j: usize,
        edit: bool,
        bild: &mut Option<usize>,
    ) -> bool {
        let w = &m.waende[k];
        let Some(o) = w.oeffnungen.get(j) else {
            return false;
        };
        let eintrag = m.fensterpruefung(&o.id);
        let erlaubt = edit && !w.fixiert;
        if self.start.is_some() && !self.aktiv(m, b) {
            self.abbrechen();
        }
        if self.start.is_none() {
            if let Some(e) = eintrag {
                gruppe(ui, &format!("{} · {}", o.id, e.befund));
                if e.feld_veraendert(m, &o.id) {
                    ui.label(txt("Seit diesem Befund geändert").color(WARNUNG));
                }
                ui.label(txt(&e.beleg));
                ui.horizontal_wrapped(|ui| {
                    for &n in &e.bilder {
                        if ui.link(crate::sprache::satz!("Original #{n}")).clicked() {
                            *bild = Some(n)
                        }
                    }
                });
                if let Some(g) = m
                    .fenstergruppen()
                    .into_iter()
                    .find(|f| f.wand == w.id && f.felder.contains(&o.id.as_str()))
                {
                    gruppe(ui, &format!("Teilung {} · A → B", g.ursprung));
                    if !g.aktuell {
                        ui.label(txt("Die Teilung passt nicht mehr vollständig zum Befund. Lage und Zwischenräume prüfen.").color(WARNUNG));
                    }
                    for id in g.felder {
                        if let Some(ix) = w.oeffnungen.iter().position(|x| x.id == id) {
                            let a = &w.oeffnungen[ix];
                            let uk = a.bruestung.map_or("offen".into(), |u| format!("{u:.2}"));
                            if ui
                                .selectable_label(
                                    j == ix,
                                    format!(
                                        "{} · {} · {:.2} {} · UK {uk}",
                                        a.id, a.art, a.breite, m.einheit
                                    ),
                                )
                                .clicked()
                            {
                                b.wahl(Some(k), Some(ix));
                                return true;
                            }
                        } else {
                            ui.label(
                                txt(crate::sprache::satz!("{id} · fehlt auf dieser Wand"))
                                    .color(WARNUNG),
                            );
                        }
                    }
                    if e.nachher.len() == 1 || e.veraendert(m) {
                        ui.label(txt("Einzelne Felder getrennt bearbeiten. Zum Aufheben der Teilung die späteren Feldänderungen zuerst zurücknehmen."));
                    }
                }
                if erlaubt && ui.small_button(if e.aenderung(){crate::sprache::t("Öffnungsänderung zurücknehmen")}else{crate::sprache::t("Befund zurücknehmen")})
                    .on_hover_text(crate::sprache::t("Die vorherige Öffnung samt Darstellung wiederherstellen. Getrennte Änderungen an anderen Details bleiben erhalten.")).clicked(){
                    let id=e.vorher.id.clone();
                    match m.fenster_zurueck(&o.id){
                        Ok(alt)=>{self.fehler.clear();eintragen(m,b,k,alt,&id)},Err(s)=>self.fehler=s
                    }
                    return true
                }
            }
            if !self.fehler.is_empty() {
                ui.label(txt(&self.fehler).color(RED));
            }
            if !erlaubt
                || !matches!(o.art.as_str(), "Fenster" | "Tür" | "Öffnung")
                || !o.weiter_in.is_empty()
                || o.anschlag.is_some()
            {
                return false;
            }
            let Some((uk, h)) = o.bruestung.zip(o.hoehe) else {
                ui.label(txt("Für die Teilung zuerst Unterkante und Höhe eintragen."));
                return false;
            };
            let einzeln = eintrag.is_some_and(|e| e.nachher.len() > 1 && !e.veraendert(m))
                && ui
                    .button(crate::sprache::satz!("Nur {} ändern …", o.id))
                    .clicked();
            if !ui
                .button(crate::sprache::t("Brüstung und Teilung …"))
                .clicked()
                && !einzeln
            {
                return false;
            }
            let mut v = Vorschlag {
                ids: vec![o.id.clone()],
                vorher: o.art.clone(),
                befund: "Annahme".into(),
                ab: Some(o.ab),
                breite: Some(o.breite),
                sturz: Some(uk + h),
                ..Default::default()
            };
            self.aus_gruppe = !einzeln
                && eintrag.is_some_and(|e| e.nachher.len() > 1 && !e.veraendert(m))
                && m.fenster_zurueck(&o.id).is_ok();
            let teile = if let Some(e) = eintrag.filter(|_| self.aus_gruppe) {
                v.ids = vec![e.vorher.id.clone()];
                v.vorher = e.vorher.art.clone();
                v.ab = Some(e.nachher[0].ab);
                v.breite = Some(e.nachher.iter().map(|n| n.breite).sum());
                &e.nachher[..]
            } else {
                std::slice::from_ref(o)
            };
            for f in teile {
                let stil = m
                    .ausbau
                    .as_ref()
                    .map(|a| a.stil(&f.id, &f.art, w.ebene))
                    .unwrap_or_default();
                v.felder.push(Feld {
                    anteil: f.breite / v.breite.unwrap(),
                    bruestung: f.bruestung.unwrap(),
                    art: if f.art == "Tür" { "Tür" } else { "Fenster" }.into(),
                    fluegel: stil.felder,
                    oberlicht: stil.oberlicht,
                    hoehe: f
                        .hoehe
                        .filter(|z| (z + f.bruestung.unwrap() - uk - h).abs() > 1e-6),
                });
            }
            self.start = Some((m.id.clone(), w.id.clone(), o.clone()));
            self.entwurf = v;
            self.fehler.clear();
        }
        let v = &mut self.entwurf;
        gruppe(ui, &format!("{} · A → B · {}", v.ids[0], m.einheit));
        ui.label(txt("Die Außenlaibungen bleiben bei der Teilung stehen. Die Breite des letzten Felds ergibt sich aus dem Rest."));
        if ui.button(crate::sprache::t("Wandansicht")).clicked() {
            b.ansicht(Sicht::Schnitt)
        }
        Grid::new(("zuschnitt", &o.id)).show(ui, |ui| {
            feld(ui, "Abstand ab A", &mut v.ab);
            feld(ui, "Gesamtbreite", &mut v.breite);
            feld(ui, "Sturz ab Fuß", &mut v.sturz);
        });
        let breite = v.breite.unwrap_or(0.);
        let mut rest = 1.;
        let mut entfernen = None;
        let n = v.felder.len();
        for (i, f) in v.felder.iter_mut().enumerate() {
            ui.push_id(i, |ui| {
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    ui.label(txt(format!("{}.", i + 1)));
                    for t in ["Fenster", "Tür"] {
                        ui.selectable_value(&mut f.art, t.into(), t);
                    }
                    if n > 1
                        && ui
                            .small_button("−")
                            .on_hover_text(crate::sprache::t("Teilfeld entfernen"))
                            .clicked()
                    {
                        entfernen = Some(i)
                    }
                });
                Grid::new(("teilfeld", &o.id, i)).show(ui, |ui| {
                    if i + 1 < n {
                        let mut x = f.anteil * breite;
                        zahlfeld(ui, "Breite", &mut x);
                        if breite > 0. {
                            f.anteil = x / breite
                        }
                    } else {
                        f.anteil = rest;
                        ui.label(txt("Breite"));
                        ui.label(format!("{:.3}", rest * breite));
                        ui.end_row();
                    }
                    rest -= f.anteil;
                    zahlfeld(
                        ui,
                        if f.art == "Tür" {
                            "Schwelle"
                        } else {
                            "Brüstung"
                        },
                        &mut f.bruestung,
                    );
                    feld(ui, "Eigene Höhe", &mut f.hoehe);
                    ui.label(txt("Scheiben"));
                    let mut count = f.fluegel.unwrap_or(1);
                    ui.add(DragValue::new(&mut count).range(1..=16));
                    f.fluegel = Some(count);
                    ui.end_row();
                });
            });
        }
        if let Some(i) = entfernen {
            let f = v.felder.remove(i);
            let j = i.min(v.felder.len() - 1);
            v.felder[j].anteil += f.anteil;
        }
        ui.label(txt("Eigene Höhe leer lassen für den gemeinsamen Sturz."));
        ui.horizontal_wrapped(|ui|{
            if v.felder.len()<8 && ui.button(crate::sprache::t("+ Feld")).on_hover_text(crate::sprache::t("Letztes Feld zunächst halbieren. Die Teilung anschließend nach Beleg einstellen.")).clicked(){
                let f=v.felder.last_mut().unwrap();
                f.anteil*=0.5;
                let neu=f.clone();v.felder.push(neu);
            }
            if v.felder.len()>1&&ui.button(crate::sprache::t("Spiegeln")).clicked(){v.felder.reverse()}
        });
        ui.horizontal_wrapped(|ui| {
            for t in ["Annahme", "sichtbar", "Aufmaß"] {
                ui.selectable_value(&mut v.befund, t.into(), t);
            }
        });
        ui.add(
            TextEdit::singleline(&mut self.nummern)
                .hint_text(crate::sprache::t("Bildnummern, durch Komma getrennt"))
                .desired_width(f32::INFINITY),
        );
        ui.add(
            TextEdit::multiline(&mut v.beleg)
                .desired_rows(2)
                .hint_text(crate::sprache::t("Messbeleg oder Herleitung der Teilung"))
                .desired_width(f32::INFINITY),
        );
        let pruefen = || -> Result<Modell, String> {
            let mut t = v.clone();
            t.bilder = self
                .nummern
                .split([',', ' ', ';'])
                .filter(|s| !s.trim().is_empty())
                .map(|s| {
                    s.trim()
                        .trim_start_matches('#')
                        .parse()
                        .map_err(|_| "Bildnummer prüfen.".to_owned())
                })
                .collect::<Result<_, _>>()?;
            if t.ab.is_none() || t.breite.is_none() || t.sturz.is_none() {
                return Err("Abstand, Gesamtbreite und Sturz eintragen.".into());
            }
            if t.beleg.trim().is_empty() {
                return Err("Bitte die Herleitung oder den Messbeleg angeben.".into());
            }
            if self.aus_gruppe {
                m.fenster_zurueck(&o.id)?.fenster_aendern(&[t], true)
            } else {
                m.fenster_aendern(&[t], true)
            }
        };
        match pruefen() {
            Ok(neu) => {
                self.vorschau = Some(neu);
                self.fehler.clear()
            }
            Err(s) => {
                self.vorschau = None;
                self.fehler = s
            }
        }
        if !self.fehler.is_empty() {
            ui.label(txt(&self.fehler).color(WARNUNG));
        }
        let (ja, nein) = ui
            .horizontal_wrapped(|ui| {
                (
                    ui.add_enabled(
                        self.vorschau.is_some(),
                        Button::new(crate::sprache::t("Übernehmen")),
                    )
                    .clicked(),
                    ui.button(crate::sprache::t("Abbrechen")).clicked(),
                )
            })
            .inner;
        if ja {
            let id = v.ids[0].clone();
            eintragen(m, b, k, self.vorschau.take().unwrap(), &id);
        }
        if ja || nein {
            self.abbrechen();
        }
        true
    }
}
