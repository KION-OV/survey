//! Zwei getrennte Projekte im synchronisierten Modellfenster.
//! Kein Zusammenführen von Ständen, Quellen, Dialogen oder Auftragshistorien.
use super::*;
mod oeffnungen;
use crate::atelier::abgleich::{bezug, lage};
use crate::atelier::{bildbezug::bildfolge, dist, raum::Huelle, Punkt};

pub(super) struct Vergleich {
    rechts: Modell,
    links: Blatt,
    blick: Blatt,
    gekoppelt: bool,
    rahmen: Option<[Huelle; 2]>,
    massstab: bool,
    letzte: bool,
    nuancen: bool,
    auswahl: oeffnungen::Auswahl,
}
fn huellen(a: &Modell, b: &Modell) -> Option<[Huelle; 2]> {
    bezug(a, b)?;
    let (_, _, p, _) = lage(a)?;
    let (_, _, q, _) = lage(b)?;
    Some([
        Huelle::neu(a, a.lage.as_ref()?.lokal([0., 0.])),
        Huelle::neu(b, b.lage.as_ref()?.lokal([p[0] - q[0], p[1] - q[1]])),
    ])
}
fn titel(ui: &mut Ui, m: &Modell) {
    ui.add(Label::new(bold(&m.name, 14.5).color(TEAL)).truncate())
        .on_hover_text(&m.name);
    let quelle = format!(
        "{} {} · {} Bilder",
        m.quellen.len(),
        if m.quellen.len() == 1 {
            "Quelle"
        } else {
            "Quellen"
        },
        bildfolge(&m.quellen).len()
    );
    let t = format!(
        "{quelle} · {} Wände · {} Öffnungen",
        m.waende.len(),
        m.waende.iter().map(|w| w.oeffnungen.len()).sum::<usize>()
    );
    ui.add(Label::new(txt(&t)).truncate()).on_hover_text(t);
}
fn neu(m: &Modell) -> Blatt {
    let mut b = Blatt::default();
    b.sicht = Sicht::Raum;
    b.ebene(
        m.ebenen
            .iter()
            .position(|e| e.z == Some(0.))
            .unwrap_or_default(),
    );
    if let Some([a, e]) = m.ausbau.as_ref().and_then(|a| a.blick) {
        b.drehung = (a as f32).to_radians();
        b.blick = (e as f32).to_radians().clamp(0.03, 1.55);
    }
    b
}
fn uebertrage(a: &Blatt, b: &mut Blatt, winkel: f32) {
    b.drehung = a.drehung + winkel;
    b.blick = a.blick;
    b.zoom = a.zoom;
    b.pan = a.pan;
    b.ansicht_kopieren(a);
}
fn wahl(m: &Modell, b: &Blatt) -> String {
    let mut s = String::new();
    if let Some(w) = b.objekt(m) {
        let e = &m.ebenen[w.ebene];
        let f = |v: Option<f64>| v.map_or("offen".into(), |x| format!("{x:.2} {}", m.einheit));
        if let Some(o) = b.loch.and_then(|k| w.oeffnungen.get(k)) {
            s = format!(
                "{} · {} {} · {} × {} · Brüstung {}",
                e.name,
                o.art,
                o.id,
                f(Some(o.breite)),
                f(o.hoehe),
                f(o.bruestung)
            );
        } else {
            s = format!(
                "{} · Wand {} · {} × {} · Dicke {}",
                e.name,
                w.id,
                f(Some(w.laenge())),
                f(w.hoehe.or(e.hoehe)),
                f(w.dicke)
            );
        }
    } else if let Some(d) = b.detail.and_then(|j| m.ausbau.as_ref()?.details.get(j)) {
        s = format!("Darstellung · {}", d.name);
    }
    s
}
fn pin(m: &Modell, b: &Blatt) -> Option<(Punkt, bool)> {
    let (_, _, p, _) = lage(m)?;
    let l = m.lage.as_ref()?;
    let w = b.objekt(m)?;
    let station = b
        .loch
        .and_then(|ix| w.oeffnungen.get(ix))
        .map_or(w.laenge() * 0.5, |o| o.ab + o.breite * 0.5);
    let [x, y] = l.punkt(w.punkt(station));
    Some(([p[0] + x, p[1] + y], b.loch.is_some()))
}
impl Vergleich {
    pub(super) fn new(m: &Modell, rechts: Modell) -> Self {
        let links = neu(m);
        let mut blick = neu(&rechts);
        let w = bezug(m, &rechts);
        if let Some(w) = w {
            uebertrage(&links, &mut blick, w);
        }
        let rahmen = huellen(m, &rechts);
        Self {
            rahmen,
            massstab: w.is_some(),
            rechts,
            links,
            blick,
            gekoppelt: w.is_some(),
            letzte: false,
            nuancen: true,
            auswahl: Default::default(),
        }
    }
    pub(super) fn zeigen(&mut self, ui: &mut Ui, m: &mut Modell) -> bool {
        let rechts = &mut self.rechts;
        let winkel = bezug(m, rechts);
        let mut zu = false;
        ui.horizontal_wrapped(|ui| {
            ui.label(bold("3D-Vergleich", 16.));
            if ui
                .button("Schließen")
                .on_hover_text("Zum bearbeitbaren Projekt links zurückkehren · Esc")
                .clicked()
            {
                zu = true;
            }
            if ui
                .checkbox(&mut self.gekoppelt, "Gemeinsam drehen")
                .changed()
            {
                self.letzte = false;
            }
            if self.rahmen.is_some(){
                ui.add_enabled(self.gekoppelt,Checkbox::new(&mut self.massstab,"Gleicher Maßstab"))
                    .on_hover_text("Gemeinsamer Bezug in der Karte. Die Höhe beginnt bei jedem Modell an seinem eigenen Nullpunkt.");
            }
            if ui.button("Einpassen").clicked() {
                self.links.fit();
                self.blick.fit();
            }
            if ui.button("Blick von Astra").clicked() {
                self.links = neu(m);
                self.blick = neu(rechts);
                self.gekoppelt = false;
            }
            ui.menu_button("Darstellung", |ui| {
                self.links.raumoptionen(ui);
                self.blick.ansicht_kopieren(&self.links);
                self.letzte = false;
            });
            ui.checkbox(&mut self.nuancen, "Auswahl anzeigen");
            if winkel.is_some() && self.auswahl.menue(ui,m,rechts,&mut self.links,&mut self.blick){
                self.nuancen=true;
            }
        });
        if !self.nuancen {
            self.links.wahl(None, None);
            self.blick.wahl(None, None);
        }
        let mut info = match winkel {
            Some(_) if self.gekoppelt && self.massstab => {
                "Gleiche Karte, Blickrichtung und Größe je Meter · Z ab jeweiligem Modellnullpunkt"
            }
            Some(_) if self.gekoppelt => {
                "Gleiche Blickrichtung nach Karte · Größe je Ansicht eingepasst"
            }
            Some(_) => "Gleicher Kartenumriss · freie Blickrichtungen",
            _ => "Kein gemeinsamer bestätigter Kartenbezug · getrennte Modellkoordinaten",
        }
        .to_owned();
        if winkel.is_some() {
            if let (Some((a, q)), Some((b, t))) = (pin(m, &self.links), pin(rechts, &self.blick)) {
                if q == t {
                    info=format!("Gewählte {} · horizontaler Abstand ihrer Mittelpunkte {:.2} m · Zuordnung von Hand, kein Messbeleg",if q{"Öffnungen"}else{"Wände"},dist(a,b));
                }
            }
        }
        ui.add(Label::new(txt(&info).color(SUB)).truncate())
            .on_hover_text(info);
        ui.separator();
        let delta = winkel.unwrap_or_default();
        let rechts_aktiv = ui
            .input(|s| s.pointer.interact_pos())
            .map_or(self.letzte, |p| {
                p.x > ui.available_rect_before_wrap().center().x
            });
        if self.gekoppelt {
            if self.letzte {
                uebertrage(&self.blick, &mut self.links, -delta);
            } else {
                uebertrage(&self.links, &mut self.blick, delta);
            }
        }
        self.links.rahmen = None;
        self.blick.rahmen = None;
        if self.gekoppelt && self.massstab {
            if let Some(rahmen) = &self.rahmen {
                Huelle::abgleichen(rahmen, &mut self.links, &mut self.blick);
            }
        }
        ui.columns(2, |cols| {
            let mut zeige = |ix: usize, m: &mut Modell, b: &mut Blatt| {
                let ui = &mut cols[ix];
                ui.push_id(ix, |ui| {
                    titel(ui, m);
                    let text = wahl(m, b);
                    ui.add(
                        Label::new(
                            txt(if text.is_empty() {
                                "Bauteil im Modell auswählen"
                            } else {
                                &text
                            })
                            .color(if text.is_empty() {
                                SUB
                            } else {
                                TEAL
                            }),
                        )
                        .truncate(),
                    )
                    .on_hover_text(text);
                    if b.modusschalter().0 {
                        ComboBox::from_id_salt("geschoss")
                            .selected_text(
                                m.ebenen
                                    .get(b.ebene)
                                    .map_or("Geschoss", |e| e.name.as_str()),
                            )
                            .show_ui(ui, |ui| {
                                for (i, e) in m.ebenen.iter().enumerate() {
                                    if ui.selectable_label(i == b.ebene, &e.name).clicked() {
                                        b.ebene(i);
                                    }
                                }
                            });
                    }
                    b.show(ui, m, false);
                });
            };
            let vorher = |b: &Blatt| (b.drehung, b.blick, b.zoom, b.pan);
            let a = vorher(&self.links);
            let b = vorher(&self.blick);
            zeige(0, m, &mut self.links);
            if self.gekoppelt && vorher(&self.links) != a {
                uebertrage(&self.links, &mut self.blick, delta);
            }
            zeige(1, rechts, &mut self.blick);
            if vorher(&self.links) != a {
                self.letzte = false;
                if self.gekoppelt {
                    cols[0].ctx().request_repaint();
                }
            } else if vorher(&self.blick) != b {
                self.letzte = true;
                if self.gekoppelt {
                    cols[0].ctx().request_repaint();
                }
            } else if !self.gekoppelt {
                self.letzte = rechts_aktiv;
            }
        });
        zu
    }
}
