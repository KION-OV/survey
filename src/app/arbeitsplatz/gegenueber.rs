//! Zwei getrennte Projekte im synchronisierten Modellfenster.
//! Links können einzelne belegte Vorschläge übernommen werden. Das zweite
//! Aufmaß ist unveränderlich und liefert keine Schreib- oder Freigaberechte.
use super::*;
mod deckung;
mod oeffnungen;
mod pruefung;
pub(crate) mod punkte;
use crate::atelier::abgleich::{bezug, lage};
use crate::atelier::{bildbezug::bildfolge, dist, raum::Huelle, Punkt};

pub(super) struct Vergleich {
    pub(super) rechts: Modell,
    pub(super) bilder: Option<crate::app::belege::Bildvergleich>,
    links: Blatt,
    blick: Blatt,
    gekoppelt: bool,
    rahmen: Option<[Huelle; 2]>,
    massstab: bool,
    bezug_z: Option<[usize; 2]>,
    letzte: bool,
    nuancen: bool,
    auswahl: oeffnungen::Auswahl,
    pruefung: pruefung::Editor,
    punktbezug: bool,
}
/// Für den direkten Bildvergleich dient die Ebene, von der aus die
/// Höhenstaffel in beiden Projekten gerechnet wurde. Das ist keine
/// Koordinatentransformation und ändert weder Bezug noch Modellkoten.
fn bezugsebene(m: &Modell) -> Option<usize> {
    let s = m.staffeln.first()?.bezug?;
    if m.staffeln.iter().any(|f| f.bezug != Some(s)) {
        return None;
    }
    let i = s[0];
    m.ebenen.get(i)?.z?;
    m.waende
        .iter()
        .any(|w| w.ebene == i && w.staffel.is_empty())
        .then_some(i)
}
fn gemeinsam(a: &Modell, b: &Modell) -> Option<[usize; 2]> {
    let (i, j) = (bezugsebene(a)?, bezugsebene(b)?);
    let links = &a.ebenen[i];
    let rechts = &b.ebenen[j];
    (links.name.trim() == rechts.name.trim()).then_some([i, j])
}
fn waehlen(ui: &mut Ui, a: &Modell, b: &Modell, stand: &mut Option<[usize; 2]>) {
    ui.menu_button(crate::sprache::t("Bezugshöhe"),|ui|{
        ui.set_width(268.);
        if ui.selectable_label(stand.is_none(),crate::sprache::t("Jeweiliger Modellnullpunkt")).clicked(){*stand=None;}
        if let Some(v)=gemeinsam(a,b){
            if ui.selectable_label(*stand==Some(v),crate::sprache::satz!("{} · Basis der Staffel",a.ebenen[v[0]].name)).clicked(){*stand=Some(v);}
        }
        ui.separator();
        let erste=|m:&Modell|m.ebenen.iter().position(|e|e.z.is_some());
        let Some((i,j))=erste(a).zip(erste(b))else{return;};
        let mut paar=stand.unwrap_or([i,j]);
        for (ix,m) in [a,b].into_iter().enumerate(){
            ui.label(txt(if ix==0{crate::sprache::t("Links ausrichten an")}else{crate::sprache::t("Rechts ausrichten an")}));
            ComboBox::from_id_salt(("bezugZ",ix)).width(ui.available_width()-12.)
                .selected_text(&m.ebenen[paar[ix]].name).show_ui(ui,|ui|{
                    for(k,e) in m.ebenen.iter().enumerate(){
                        if let Some(z)=e.z{
                            if ui.selectable_value(&mut paar[ix],k,format!("{} · {z:+.3} m",e.name)).clicked(){*stand=Some(paar);}
                        }
                    }
                });
        }
        ui.label(txt("Nur die Ansichten werden ausgerichtet. Die Zahlen bleiben die Koten der jeweiligen Zeichnung. Prüfe, ob die Ebenen einander entsprechen."));
    });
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
    let zahl = m.quellzahl();
    let quelle = format!(
        "{} {} · {} Bilder",
        zahl,
        if zahl == 1 { "Quelle" } else { "Quellen" },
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
                f(m.wandhoehe(w)),
                f(w.dicke)
            );
        }
        if let Some(z) = m.wandfuss(w) {
            s.push_str(&format!(" · Fuß {z:+.3} {}", m.einheit));
            if let Some(o) = b.loch.and_then(|k| w.oeffnungen.get(k)) {
                if let Some(h) = o.bruestung {
                    s.push_str(&format!(" · UK {:+.3}", z + h));
                    if let Some(v) = o.hoehe {
                        s.push_str(&format!(" · Sturz {:+.3}", z + h + v));
                    }
                }
            }
            if !w.staffel.is_empty() {
                s.push_str(&format!(" · {}", w.staffel));
            }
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
    pub(super) fn new(m: &Modell, rechts: Modell, aufriss: bool) -> Self {
        let mut links = neu(m);
        let mut blick = neu(&rechts);
        if aufriss {
            links.ansicht(Sicht::Hoehen);
            blick.ansicht(Sicht::Hoehen);
        }
        let w = bezug(m, &rechts);
        if let Some(w) = w {
            uebertrage(&links, &mut blick, w);
        }
        let rahmen = huellen(m, &rechts);
        let bezug_z = gemeinsam(m, &rechts);
        Self {
            bilder: crate::app::belege::Bildvergleich::neu(m, &rechts, !aufriss),
            bezug_z,
            rahmen,
            massstab: w.is_some(),
            rechts,
            links,
            blick,
            gekoppelt: w.is_some(),
            letzte: false,
            nuancen: true,
            auswahl: Default::default(),
            pruefung: Default::default(),
            punktbezug: false,
        }
    }
    pub(super) fn abbrechen(&mut self) -> bool {
        self.pruefung.abbrechen()
    }

    pub(super) fn zeigen(&mut self, ui: &mut Ui, m: &mut Modell, datei: Option<&Path>) -> bool {
        let rechts = &self.rechts;
        if self.pruefung.offen || self.pruefung.verwerfen {
            return self
                .pruefung
                .zeigen(ui, m, rechts, &mut self.links, &mut self.blick);
        }
        let kartenwinkel = bezug(m, rechts);
        self.punktbezug &= self.pruefung.bezug.is_some();
        let mut zu = false;
        ui.horizontal_wrapped(|ui| {
            ui.label(bold("Vergleich", 16.));
            if ui
                .button(crate::sprache::t("Schließen"))
                .on_hover_text(crate::sprache::t(
                    "Zum bearbeitbaren Projekt links zurückkehren · Esc",
                ))
                .clicked()
            {
                zu = self.pruefung.schliessen();
            }
            if let Some(b) = &mut self.bilder {
                ui.selectable_value(&mut b.aktiv, true, crate::sprache::t("Bildabgleich"));
                ui.selectable_value(&mut b.aktiv, false, crate::sprache::t("Modellvergleich"));
                if b.aktiv {
                    return;
                }
            }
            if ui
                .button(crate::sprache::t("Modelle abgleichen"))
                .on_hover_text(crate::sprache::t(
                    "Punkte einpassen, Abweichungen prüfen und einzelne Fenstermaße vorschlagen",
                ))
                .clicked()
            {
                self.pruefung.oeffnen(m, rechts, &self.links, &self.blick);
                self.nuancen = true;
            }
            let grundriss = self.links.sicht == Sicht::Grundriss;
            if !grundriss
                && self.pruefung.bezug.is_some()
                && ui
                    .checkbox(
                        &mut self.punktbezug,
                        crate::sprache::t("Nach Punkten ausrichten"),
                    )
                    .changed()
            {
                self.letzte = false;
                self.gekoppelt = self.punktbezug || kartenwinkel.is_some();
                self.massstab = self.gekoppelt;
                self.links.fit();
                self.blick.fit();
            }
            if !grundriss
                && ui
                    .checkbox(&mut self.gekoppelt, crate::sprache::t("Gemeinsam drehen"))
                    .changed()
            {
                self.letzte = false;
            }
            if !grundriss && (self.rahmen.is_some() || self.punktbezug) {
                ui.add_enabled(
                    self.gekoppelt,
                    Checkbox::new(&mut self.massstab, "Gleicher Maßstab"),
                )
                .on_hover_text(crate::sprache::t(
                    "Gemeinsamer Bezug über die Karte oder die geprüften Punkte.",
                ));
            }
            let aufriss = self.links.sicht == Sicht::Hoehen;
            if ui
                .selectable_label(grundriss, crate::sprache::t("Grundriss"))
                .clicked()
            {
                let ansicht = if grundriss {
                    Sicht::Raum
                } else {
                    Sicht::Grundriss
                };
                self.links.ansicht(ansicht);
                self.blick.ansicht(ansicht);
                self.letzte = false;
            }
            if ui
                .selectable_label(aufriss, crate::sprache::t("Höhen"))
                .on_hover_text(crate::sprache::t(
                    "Beide Fassaden frontal mit Fußbodenhöhen vergleichen",
                ))
                .clicked()
            {
                let ansicht = if aufriss { Sicht::Raum } else { Sicht::Hoehen };
                self.links.ansicht(ansicht);
                self.blick.ansicht(ansicht);
                self.letzte = false;
            }
            if aufriss && ui.button(crate::sprache::t("Gegenseite")).clicked() {
                self.links.drehung += std::f32::consts::PI;
                self.blick.drehung += std::f32::consts::PI;
            }
            if aufriss
                && !self.punktbezug
                && self.gekoppelt
                && self.massstab
                && self.rahmen.is_some()
            {
                waehlen(ui, m, rechts, &mut self.bezug_z);
            }
            if ui.button(crate::sprache::t("Einpassen")).clicked() {
                self.links.fit();
                self.blick.fit();
            }
            if ui.button(crate::sprache::t("Prüfansicht")).clicked() {
                self.links = neu(m);
                self.blick = neu(rechts);
                self.gekoppelt = false;
            }
            if !aufriss && !grundriss {
                ui.menu_button(crate::sprache::t("Darstellung"), |ui| {
                    self.links.raumoptionen(ui);
                    self.blick.ansicht_kopieren(&self.links);
                    self.letzte = false;
                });
            }
            ui.checkbox(&mut self.nuancen, crate::sprache::t("Auswahl anzeigen"));
            if kartenwinkel.is_some()
                && !self.punktbezug
                && self
                    .auswahl
                    .menue(ui, m, rechts, &mut self.links, &mut self.blick)
            {
                self.nuancen = true;
            }
        });
        if let Some(b) = self.bilder.as_mut().filter(|v| v.aktiv) {
            b.zeigen(ui, m, rechts, datei);
            return zu;
        }
        if !self.nuancen {
            self.links.wahl(None, None);
            self.blick.wahl(None, None);
        }
        let grundriss = self.links.sicht == Sicht::Grundriss;
        let punktlage = self
            .pruefung
            .bezug
            .as_ref()
            .filter(|_| self.punktbezug && !grundriss);
        let winkel = punktlage.map(|s| s.winkel).or(kartenwinkel);
        let mut info = match winkel {
            _ if grundriss => "Grundrisse in lokalen Koordinaten · Ansicht und Maßstab je Modell",
            _ if punktlage.is_some() && self.gekoppelt && self.massstab => {
                "Gleiche Ausrichtung, Maßstab und Höhe nach Punktbezug · Modellkoten unverändert"
            }
            _ if punktlage.is_some() && self.gekoppelt => {
                "Blickrichtung nach Passpunkten · Größe je Ansicht eingepasst"
            }
            _ if punktlage.is_some() => "Punktbezug · freie Blickrichtungen",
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
        let mut bezug = punktlage.map_or([0_f32; 2], |p| p.hoehen);
        if punktlage.is_none()
            && self.gekoppelt
            && self.massstab
            && self.links.sicht == Sicht::Hoehen
            && self.rahmen.is_some()
        {
            if let Some([i, j]) = self.bezug_z {
                if let Some((z, u)) = m.ebenen[i].z.zip(rechts.ebenen[j].z) {
                    bezug = [z as f32, u as f32];
                    info = format!(
                        "Ausrichtung · {} {z:+.3} m ↔ {} {u:+.3} m · Modellkoten unverändert",
                        m.ebenen[i].name, rechts.ebenen[j].name
                    );
                }
            }
        }
        if punktlage.is_none() && kartenwinkel.is_some() {
            if let (Some((a, q)), Some((b, t))) = (pin(m, &self.links), pin(rechts, &self.blick)) {
                if q == t {
                    info = format!(
                        "Gewählte {} · Abstand im Grundriss {:.2} m · {info}",
                        if q { "Öffnungen" } else { "Wände" },
                        dist(a, b)
                    );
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
        let koppeln = self.gekoppelt && !grundriss;
        if koppeln {
            if self.letzte {
                uebertrage(&self.blick, &mut self.links, -delta);
            } else {
                uebertrage(&self.links, &mut self.blick, delta);
            }
        }
        self.links.rahmen = None;
        self.blick.rahmen = None;
        if koppeln && self.massstab {
            if let Some(rahmen) = punktlage.map(|p| &p.huellen).or(self.rahmen.as_ref()) {
                Huelle::abgleichen(rahmen, &mut self.links, &mut self.blick, bezug);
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
                                crate::sprache::t("Bauteil im Modell auswählen")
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
                    if b.sicht == Sicht::Grundriss
                        || b.modusschalter().0 && b.sicht != Sicht::Hoehen
                    {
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
            if koppeln && vorher(&self.links) != a {
                uebertrage(&self.links, &mut self.blick, delta);
            }
            // Blatt::show teilt seine Signatur mit dem Zeicheneditor.
            // Auch dort erhält die rechte Seite nur eine Ansichtskopie.
            zeige(1, &mut rechts.clone(), &mut self.blick);
            if vorher(&self.links) != a {
                self.letzte = false;
                if koppeln {
                    cols[0].ctx().request_repaint();
                }
            } else if vorher(&self.blick) != b {
                self.letzte = true;
                if koppeln {
                    cols[0].ctx().request_repaint();
                }
            } else if !koppeln {
                self.letzte = rechts_aktiv;
            }
        });
        zu
    }
}
