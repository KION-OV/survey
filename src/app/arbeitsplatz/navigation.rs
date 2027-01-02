//! Eine Kennung verbindet Projektbaum, Modellwerte, Zeichnung und Messbuch.
//! Zeilen und Wandindizes sind nur innerhalb des aktuellen Stands gültig.
use super::*;
use crate::atelier::zeichnung::Bestandsteil;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Schluessel {
    Kennung(String),
    Teil(Bestandsteil),
}

use crate::atelier::messbuch::{Index, Status, Ziel};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Objekt {
    pub id: String,
    pub teil: Option<Bestandsteil>,
    pub art: String,
    pub geschoss: usize,
    pub ebene: String,
    pub wand: Option<String>,
    pub breite: Option<f64>,
    pub hoehe: Option<f64>,
    pub dicke: Option<f64>,
    pub bruestung: Option<f64>,
    pub station: Option<f64>,
    pub stand: Option<Status>,
}
impl Objekt {
    pub fn schluessel(&self) -> Schluessel {
        self.teil
            .map_or_else(|| Schluessel::Kennung(self.id.clone()), Schluessel::Teil)
    }
    pub fn ausgewaehlt(&self, id: Option<&Schluessel>) -> bool {
        match (self.teil, id) {
            (Some(t), Some(Schluessel::Teil(b))) => t == *b,
            (None, Some(Schluessel::Kennung(k))) => &self.id == k,
            _ => false,
        }
    }
    /// F9 steht vor F10. Die Kennung bleibt unverändert, auch bei führenden Nullen.
    pub fn sortierung(&self) -> (&str, usize, &str, &str) {
        let vor = self.id.trim_end_matches(|c: char| c.is_ascii_digit());
        let nummer = self.id[vor.len()..].trim_start_matches('0');
        (vor, nummer.len(), nummer, &self.id)
    }
    pub fn oeffnungsflaeche(&self) -> Option<f64> {
        self.wand.as_ref()?;
        let (b, h) = self.breite.zip(self.hoehe)?;
        (b > 0. && h > 0.).then_some(b * h)
    }
    pub fn passt(&self, q: &str) -> bool {
        q.is_empty()
            || crate::sprache::t(&self.art).to_lowercase().contains(q)
            || crate::sprache::t(self.gruppe()).to_lowercase().contains(q)
            || format!(
                "{} {} {} {}",
                self.art,
                self.id,
                self.ebene,
                self.wand.as_deref().unwrap_or_default()
            )
            .to_lowercase()
            .contains(q)
    }
    pub fn titel(&self) -> String {
        if self.id == self.art
            || self
                .id
                .strip_prefix(&self.art)
                .is_some_and(|s| s.starts_with(['-', ' ', '_']))
        {
            self.id.clone()
        } else {
            format!("{} {}", crate::sprache::t(&self.art), self.id)
        }
    }
    fn gruppe(&self) -> &str {
        match self.art.as_str() {
            "Wand" => "Wände",
            "Tür" => "Türen",
            "Öffnung" => "Öffnungen",
            "Decke" => "Decken",
            "Tor" => "Tore",
            "Stütze" => "Stützen",
            "Treppe" => "Treppen",
            "Platte" => "Platten",
            "Raum" => "Räume",
            "Beschriftung" => "Beschriftungen",
            "Teilgeschoss" => "Teilgeschosse",
            "Dach" => "Dächer",
            "Dachaussparung" => "Dachaussparungen",
            "Gaubenaussparung" => "Gaubenaussparungen",
            art => art,
        }
    }
}

#[derive(Default)]
pub(super) struct Navigation {
    pub funktionen: bool,
    pub text: String,
    pub filter: String,
    pub klasse: String,
    pub nur_ebene: bool,
    pub nur_offene: bool,
    pub tabelle_fokus: bool,
    pub alle_spalten: bool,
    pub sprung: bool,
    pub sprung_tabelle: bool,
    pub vergleich: Option<BTreeMap<Schluessel, Objekt>>,
    pub wandansicht: bool,
    pub mobilbaum: bool,
    pub eine_leiste: bool,
    offen: BTreeSet<(usize, String)>,
    zuletzt: Option<Schluessel>,
    ebene: Option<usize>,
    zurueck: Vec<Schluessel>,
}

fn position(m: &Modell, id: &str) -> Option<(usize, Option<usize>)> {
    for (i, w) in m.waende.iter().enumerate() {
        if w.id == id {
            return Some((i, None));
        }
        if let Some(j) = w.oeffnungen.iter().position(|o| o.id == id) {
            return Some((i, Some(j)));
        }
    }
    None
}

impl App {
    pub(super) fn elemente(&self, mit_pruefung: bool) -> Vec<Objekt> {
        let m = self.sichtbar();
        let ebene = |k| {
            m.ebenen
                .get(k)
                .map(|e: &Ebene| e.name.clone())
                .unwrap_or_default()
        };
        if self.stand.modell.is_none() {
            let stationen: BTreeMap<&str, f64> = m
                .waende
                .iter()
                .flat_map(|w| w.oeffnungen.iter().map(|o| (o.id.as_str(), o.ab)))
                .collect();
            return self
                .plan
                .teile
                .iter()
                .map(|t| {
                    let station = stationen.get(t.token.as_str()).copied();
                    Objekt {
                        teil: None,
                        id: t.token.clone(),
                        art: t.art.clone(),
                        geschoss: t.geschoss,
                        ebene: ebene(t.geschoss),
                        wand: t.bezug.clone(),
                        breite: (t.laenge() > 0.).then(|| t.laenge()),
                        hoehe: (t.hoehe > 0.).then_some(t.hoehe),
                        dicke: (t.dicke > 0.).then_some(t.dicke),
                        bruestung: self.plan.laibungen.get(&t.token).and_then(|(_, s)| *s),
                        station,
                        stand: None,
                    }
                })
                .collect();
        }
        let buch = mit_pruefung.then(|| Index::neu(m));
        let stand = |z: Ziel| buch.as_ref()?.ergebnis(&z).map(|s| s.stand());
        let mut zeilen = Vec::new();
        for w in &m.waende {
            zeilen.push(Objekt {
                teil: None,
                id: w.id.clone(),
                art: "Wand".into(),
                geschoss: w.ebene,
                ebene: ebene(w.ebene),
                wand: None,
                breite: Some(w.laenge()),
                hoehe: m.wandhoehe(w),
                dicke: w.dicke,
                bruestung: None,
                station: None,
                stand: buch
                    .as_ref()
                    .and_then(|i| i.wandpruefung(&w.id))
                    .map(|p| p.stand()),
            });
            for o in &w.oeffnungen {
                zeilen.push(Objekt {
                    teil: None,
                    id: o.id.clone(),
                    art: o.art.clone(),
                    geschoss: w.ebene,
                    ebene: ebene(w.ebene),
                    wand: Some(w.id.clone()),
                    breite: Some(o.breite),
                    hoehe: o.hoehe,
                    dicke: None,
                    bruestung: o.bruestung,
                    station: Some(o.ab),
                    stand: stand(Ziel::Oeffnung(w.id.clone(), o.id.clone())),
                });
            }
        }
        zeilen.extend(
            super::bestand::teile(m).filter_map(|t| super::bestand::zeile(m, t, buch.as_ref())),
        );
        zeilen
    }
    pub(super) fn markierung(&self) -> Option<Schluessel> {
        if self.stand.modell.is_some() {
            if let Some(t) = self.platz.blatt.bestandsteil() {
                return Some(Schluessel::Teil(t));
            }
        }
        self.aktuelle_wahl().map(Schluessel::Kennung)
    }
    pub(super) fn aktives_element(&self, z: &Objekt) -> bool {
        if let Some(t) = z.teil {
            self.stand.modell.is_some() && self.platz.blatt.bestandsteil() == Some(t)
        } else {
            Some(z.id.as_str()) == self.aktive_id()
        }
    }
    pub(super) fn markieren(&mut self, id: &Schluessel) -> bool {
        let t = match id {
            Schluessel::Kennung(k) => return self.objekt_zeigen(k),
            Schluessel::Teil(t) => *t,
        };
        if self.stand.modell.is_none() || super::bestand::zeile(self.sichtbar(), t, None).is_none()
        {
            return false;
        }
        if self.seite != Seite::Modell {
            self.weg(Seite::Modell);
        }
        self.platz.karte_schliessen();
        self.platz.neben = None;
        self.platz.rundgang = None;
        self.ansicht.raum = false;
        self.ansicht.liste = false;
        if self.platz.belege.aktiv {
            self.platz.belege.zu(&mut self.platz.blatt);
        }
        let b = &self.platz.blatt;
        let ziel = match t {
            Bestandsteil::Raum(_) => Sicht::Grundriss,
            Bestandsteil::Platte(_) | Bestandsteil::Teilgeschoss(_) | Bestandsteil::Treppe(_)
                if b.sicht == Sicht::Grundriss || b.teilen =>
            {
                Sicht::Grundriss
            }
            _ => Sicht::Raum,
        };
        if b.sicht != ziel && !self.ordnung.drei && !(ziel == Sicht::Grundriss && b.teilen) {
            self.ansicht_waehlen(ziel);
        }
        let m = self.stand.modell.as_ref().unwrap();
        let m = self.platz.agent.vorschau(m).unwrap_or(m);
        let b = &mut self.platz.blatt;
        b.werkzeug = Werkzeug::Auswahl;
        b.anker = None;
        b.fenster = None;
        b.teil = None;
        b.bestand_waehlen(t, m);
        if self.platz.panel != Panel::Agent {
            self.platz.panel = Panel::Eigenschaften;
        }
        self.platz.nav.mobilbaum = false;
        self.auswahl_verfolgen();
        true
    }
    pub(in crate::app) fn bestand_abgleichen(&mut self, vorher: &Stand) {
        self.platz.bilanz = None;
        let geaendert = match (&vorher.modell, &self.stand.modell) {
            (Some(a), Some(b)) => {
                a.id != b.id
                    || a.raeume.len() != b.raeume.len()
                    || a.flaechen.len() != b.flaechen.len()
                    || a.treppen.len() != b.treppen.len()
                    || a.teilgeschosse.len() != b.teilgeschosse.len()
                    || a.daecher
                        .iter()
                        .map(|d| d.oeffnungen.len())
                        .ne(b.daecher.iter().map(|d| d.oeffnungen.len()))
                    || a.ausbau.as_ref().map(|x| x.details.len())
                        != b.ausbau.as_ref().map(|x| x.details.len())
            }
            (None, None) => false,
            _ => true,
        };
        if geaendert {
            let nav = &mut self.platz.nav;
            nav.zurueck.retain(|s| matches!(s, Schluessel::Kennung(_)));
            if matches!(nav.zuletzt, Some(Schluessel::Teil(_))) {
                nav.zuletzt = None;
            }
            nav.vergleich = None;
            if self.platz.blatt.bestandsteil().is_some() {
                self.platz.blatt.wahl(None, None);
            }
        }
    }
    pub(super) fn markierung_pruefen(&mut self) {
        if self.platz.agent.vorschau(self.modell()).is_some() {
            self.melden(
                crate::sprache::t("Zuerst den Vorschlag übernehmen oder verwerfen."),
                true,
            );
            return;
        }
        self.weg(Seite::Pruefung);
    }
    fn blatt_id(&self) -> Option<&str> {
        let b = &self.platz.blatt;
        let w = b.objekt(self.sichtbar())?;
        Some(
            b.loch
                .and_then(|j| w.oeffnungen.get(j))
                .map_or(&w.id, |o| &o.id),
        )
    }
    pub(super) fn aktive_id(&self) -> Option<&str> {
        if self.stand.modell.is_none() {
            self.wahl.as_deref()
        } else {
            self.blatt_id()
        }
    }
    pub(in crate::app) fn aktuelle_wahl(&self) -> Option<String> {
        self.aktive_id().map(String::from)
    }
    pub(in crate::app) fn auswahl_wiederherstellen(&mut self, id: Option<&str>) {
        if self.stand.modell.is_some() {
            let ziel = id.and_then(|id| position(self.modell(), id));
            if let Some((w, o)) = ziel {
                let k = self.modell().waende[w].ebene;
                if self.platz.blatt.ebene != k {
                    self.platz.blatt.ebene(k)
                }
                self.platz.blatt.wahl(Some(w), o);
            } else if self.platz.blatt.bestandsteil().is_none() {
                self.platz.blatt.wahl(None, None);
            }
        }
        self.synchronisieren();
    }
    pub(super) fn planwahl_ins_blatt(&mut self) {
        if self.stand.modell.is_some() {
            return;
        }
        if self
            .auswahl()
            .is_some_and(|t| t.geschoss != self.plan.aktiv)
        {
            self.wahl = None;
        }
        let (w, o) = self
            .wahl
            .as_deref()
            .and_then(|id| position(&self.platz.basis, id))
            .map_or((None, None), |(w, o)| (Some(w), o));
        let b = &mut self.platz.blatt;
        if b.ebene != self.plan.aktiv {
            b.ebene(self.plan.aktiv)
        }
        if (b.wand, b.loch) != (w, o) {
            b.wahl(w, o)
        }
    }
    pub(super) fn blattwahl_in_plan(&mut self) {
        if self.stand.modell.is_none() {
            self.wahl = self.blatt_id().map(String::from);
            self.plan.aktiv = self.platz.blatt.ebene;
        }
    }
    pub(super) fn geschoss_zeigen(&mut self, k: usize) {
        if self.sichtbar().ebenen.get(k).is_none() {
            return;
        }
        self.platz.blatt.ebene(k);
        self.wahl = None;
        self.ansicht.zoom = 1.;
        self.ansicht.verschiebung = Vec2::ZERO;
        self.synchronisieren();
        self.platz.nav.offen.insert((k, String::new()));
    }
    pub(in crate::app) fn objekt_zeigen(&mut self, id: &str) -> bool {
        let ziel = position(self.sichtbar(), id);
        let geschoss = if self.stand.modell.is_none() {
            self.plan.index(id).map(|k| self.plan.teile[k].geschoss)
        } else {
            ziel.map(|(w, _)| self.sichtbar().waende[w].ebene)
        };
        let Some(k) = geschoss else { return false };
        if self.seite != Seite::Modell {
            self.weg(Seite::Modell)
        }
        self.platz.karte_schliessen();
        self.platz.rundgang = None;
        self.platz.neben = None;
        if k != self.platz.blatt.ebene {
            self.geschoss_zeigen(k)
        }
        if self.stand.modell.is_none() {
            self.wahl = Some(id.into());
            self.plan.aktiv = k;
            if ziel.is_none() && !self.ansicht.raum && !self.ansicht.liste {
                self.platz.nav.wandansicht = false;
                self.platz.blatt.ansicht(Sicht::Grundriss);
            }
        }
        let b = &mut self.platz.blatt;
        if b.werkzeug != Werkzeug::Auswahl {
            b.werkzeug(Werkzeug::Auswahl);
        }
        if let Some((w, o)) = ziel {
            b.wahl(Some(w), o)
        } else {
            b.wahl(None, None)
        }
        if self.platz.panel == Panel::Zu {
            self.platz.panel = Panel::Eigenschaften;
        }
        self.platz.nav.mobilbaum = false;
        self.auswahl_verfolgen();
        true
    }
    pub(super) fn auswahl_verfolgen(&mut self) {
        let id = self.markierung();
        let teil = self
            .platz
            .blatt
            .bestandsteil()
            .and_then(|t| super::bestand::zeile(self.sichtbar(), t, None));
        let k = teil.as_ref().map_or(self.platz.blatt.ebene, |z| z.geschoss);
        if self.platz.nav.zuletzt == id && self.platz.nav.ebene == Some(k) {
            return;
        }
        let art = if let Some(teil) = teil {
            Some(teil.art)
        } else if self.stand.modell.is_none() {
            self.auswahl().map(|e| e.art.clone())
        } else {
            let b = &self.platz.blatt;
            b.objekt(self.sichtbar()).map(|w| {
                b.loch
                    .and_then(|j| w.oeffnungen.get(j))
                    .map_or_else(|| "Wand".into(), |o| o.art.clone())
            })
        };
        let nav = &mut self.platz.nav;
        if let Some(alt) = nav.zuletzt.take().filter(|alt| Some(alt) != id.as_ref()) {
            if nav.zurueck.last() != Some(&alt) {
                if nav.zurueck.len() >= 64 {
                    nav.zurueck.remove(0);
                }
                nav.zurueck.push(alt)
            }
        }
        nav.zuletzt = id;
        nav.ebene = Some(k);
        nav.offen.insert((k, String::new()));
        if let Some(art) = art {
            nav.offen.insert((k, art));
        }
        nav.sprung = true;
        nav.sprung_tabelle = true;
    }
    pub(in crate::app) fn vorheriges_objekt(&mut self) {
        while let Some(id) = self.platz.nav.zurueck.pop() {
            if self.markierung().as_ref() != Some(&id) {
                let vorher = self.platz.nav.zuletzt.take();
                if self.markieren(&id) {
                    return;
                }
                self.platz.nav.zuletzt = vorher;
            }
        }
    }
    pub(in crate::app) fn baum_wechseln(&mut self, platz: f32) {
        if platz < 915. {
            self.platz.nav.mobilbaum = !self.platz.nav.mobilbaum;
        } else {
            self.ordnung.baum = Some(!self.ordnung.baum_sichtbar(platz));
            self.platz.nav.sprung = true;
        }
    }
    pub(in crate::app) fn anordnung_anwenden(&mut self, c: &Context) {
        for id in ["projektbaum", "kontext", "modellwerte", "detail"] {
            c.data_mut(|d| d.remove::<containers::panel::PanelState>(Id::new(id)));
        }
        self.platz.nav.mobilbaum = false;
        let (geteilt, drei) = (self.ordnung.geteilt, self.ordnung.drei);
        if geteilt || drei {
            if self.platz.belege.aktiv {
                self.platz.belege.zu(&mut self.platz.blatt);
            }
            self.ansicht_waehlen(Sicht::Grundriss);
        }
        self.ordnung.drei = drei;
        self.platz.blatt.teilen = geteilt && !drei;
        self.platz.panel = if self.ordnung.kontext_zu {
            Panel::Zu
        } else {
            Panel::Eigenschaften
        };
        self.menu = self.ordnung.navigation;
    }
}

fn baumzeile(ui: &mut Ui, name: &str, tiefe: f32, aktiv: bool, offen: Option<bool>) -> Response {
    let (r, a) = ui.allocate_exact_size(vec2(ui.available_width(), 27.), Sense::click());
    let pen = ui.painter();
    let x = r.left() + tiefe;
    if tiefe > 0. {
        pen.vline(x - 6., r.y_range().expand(2.), Stroke::new(1_f32, LINE));
    }
    let auf = Rect::from_min_max(pos2(x, r.top()), r.max);
    if aktiv && offen.is_none() {
        pen.rect_filled(auf, 8, Color32::from_rgb(15, 76, 94));
    } else if a.hovered() || a.has_focus() {
        pen.rect_filled(auf, 6, ACTIVE);
    }
    if a.has_focus() {
        pen.rect_stroke(auf, 6, Stroke::new(1.5_f32, AQUA), StrokeKind::Inside);
    }
    let farbe = if aktiv {
        AQUA
    } else if tiefe == 0. {
        WHITE
    } else {
        ON_DARK
    };
    if let Some(an) = offen {
        let d = if an { vec2(0., 3.3) } else { vec2(3.3, 0.) };
        let m = auf.left_center() + vec2(6., 0.);
        pen.add(Shape::convex_polygon(
            vec![m + d, m - d + d.rot90(), m - d - d.rot90()],
            farbe,
            Stroke::NONE,
        ));
    }
    let g = pen.layout_no_wrap(name.into(), sem(13.), farbe);
    let pos = auf.left_center() + vec2(if offen.is_some() { 13. } else { 7. }, -g.size().y * 0.5);
    let gekuerzt = pos.x + g.size().x > r.right() - 3.;
    pen.with_clip_rect(auf).galley(pos, g, farbe);
    if gekuerzt {
        let ende = Rect::from_min_max(pos2(auf.right() - 16., auf.top()), auf.max);
        pen.rect_filled(ende, 2, NAVY);
        pen.text(ende.center(), Align2::CENTER_CENTER, "…", sem(12.), WHITE);
    }
    #[cfg(test)]
    ui.ctx()
        .data_mut(|d| d.insert_temp(Id::new(("Baum", name)), r.intersect(ui.clip_rect())));
    let a = access(a, name, Some(aktiv));
    if gekuerzt {
        a.on_hover_text(name)
    } else {
        a
    }
}
fn baumstil(ui: &mut Ui) {
    kompakt(ui);
    let v = ui.visuals_mut();
    v.override_text_color = Some(ON_DARK);
    v.selection.bg_fill = Color32::from_rgb(15, 76, 94);
    v.selection.stroke = Stroke::new(1_f32, WHITE);
    v.extreme_bg_color = Color32::from_rgb(30, 48, 69);
    v.widgets.noninteractive.bg_stroke = Stroke::new(1_f32, LINE);
    for w in [
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        w.fg_stroke = Stroke::new(1_f32, ON_DARK);
        w.bg_stroke = Stroke::NONE;
        w.weak_bg_fill = LINE;
        w.bg_fill = LINE;
    }
    v.widgets.hovered.weak_bg_fill = ACTIVE;
    v.widgets.hovered.bg_stroke = Stroke::new(1_f32, AQUA);
    ui.spacing_mut().item_spacing = vec2(4., 3.);
}
impl App {
    pub(super) fn baum(&mut self, c: &Context, zeilen: &[Objekt]) {
        let platz = c.available_rect().width();
        if self.platz.nav.mobilbaum && platz < 915. {
            let modal = Modal::new(Id::new("baumdialog"))
                .frame(Frame::new().fill(NAVY).inner_margin(10))
                .show(c, |ui| {
                    ui.set_width((platz - 90.).clamp(195., 345.));
                    ui.set_height((c.screen_rect().height() - 110.).clamp(215., 620.));
                    self.bauminhalt(ui, zeilen, true);
                });
            if modal.should_close() {
                self.platz.nav.mobilbaum = false;
            }
            return;
        }
        self.platz.nav.mobilbaum = false;
        if !self.ordnung.baum_sichtbar(platz) {
            return;
        }
        let oben = (platz * 0.24).clamp(202., 410.);
        let r = SidePanel::left("projektbaum")
            .default_width(self.ordnung.baumbreite.clamp(184., oben))
            .width_range(184.0..=oben)
            .frame(Frame::new().fill(NAVY).inner_margin(8))
            .show(c, |ui| {
                ui.painter().vline(
                    ui.max_rect().left() - 8.,
                    ui.max_rect().y_range().expand(8.),
                    Stroke::new(1_f32, LINE),
                );
                self.bauminhalt(ui, zeilen, false);
            });
        self.ordnung.baumbreite = r.response.rect.width();
    }
    fn bauminhalt(&mut self, ui: &mut Ui, zeilen: &[Objekt], mobil: bool) {
        baumstil(ui);
        ui.horizontal(|ui| {
            ui.selectable_value(
                &mut self.platz.nav.funktionen,
                false,
                crate::sprache::t("Modell"),
            );
            ui.selectable_value(
                &mut self.platz.nav.funktionen,
                true,
                crate::sprache::t("Funktionen"),
            );
        });
        if ui
            .add(
                Label::new(bold(&self.plan.name, 13.).color(WHITE))
                    .truncate()
                    .sense(Sense::click()),
            )
            .on_hover_text(crate::sprache::satz!("{} · Projektstand", self.plan.name))
            .clicked()
        {
            self.platz.nav.mobilbaum = false;
            self.weg(Seite::Projekt)
        }
        ui.separator();
        ui.horizontal(|ui| {
            ui.label(bold("Projekt", 13.).color(WHITE));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .small_button("×")
                    .on_hover_text(crate::sprache::t("Projektbaum schließen"))
                    .clicked()
                {
                    if mobil {
                        self.platz.nav.mobilbaum = false
                    } else {
                        self.ordnung.baum = Some(false)
                    }
                }
                if ui
                    .add_enabled(
                        !self.platz.nav.zurueck.is_empty(),
                        Button::new(crate::sprache::t("Zurück")).small(),
                    )
                    .on_hover_text(crate::sprache::t("Vorherige Auswahl · Alt+←"))
                    .clicked()
                {
                    self.vorheriges_objekt();
                }
            });
        });
        if self.platz.nav.funktionen {
            ScrollArea::vertical()
                .id_salt("funktionen")
                .show(ui, |ui| self.baumfunktionen(ui));
            return;
        }
        let nav = &mut self.platz.nav;
        ui.horizontal(|ui| {
            let frei = ui.available_width() - if nav.text.is_empty() { 0. } else { 26. };
            let antwort = ui.add(
                TextEdit::singleline(&mut nav.text)
                    .hint_text(
                        RichText::new(crate::sprache::t("Geschoss oder Bauteil")).color(ON_DARK),
                    )
                    .desired_width((frei - 8.).max(60.))
                    .text_color(WHITE),
            );
            if !nav.text.is_empty()
                && ui
                    .small_button("×")
                    .on_hover_text(crate::sprache::t("Filter leeren"))
                    .clicked()
            {
                nav.text.clear();
                nav.sprung = true;
            }
            if antwort.lost_focus() && ui.input(|i| i.key_pressed(Key::Escape)) {
                nav.text.clear();
                nav.sprung = true;
            }
        });
        let q = nav.text.trim().to_lowercase();
        let ebenen = self
            .sichtbar()
            .ebenen
            .iter()
            .enumerate()
            .map(|(i, e)| (i, e.name.clone(), e.z))
            .collect::<Vec<_>>();
        let mut ebenen = ebenen;
        ebenen.sort_by(|a, b| {
            b.2.partial_cmp(&a.2)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(b.0.cmp(&a.0))
        });
        let haus = ebenen.len();
        if zeilen.iter().any(|z| z.geschoss == haus) {
            ebenen.push((haus, "Gebäude".into(), None));
        }
        let meter = self.sichtbar().einheit == "m";
        let aktiv = self.markierung();
        let geschoss = self.platz.blatt.ebene;
        let nav = &mut self.platz.nav;
        let sprung = std::mem::take(&mut nav.sprung);
        let mut wahl = None;
        let mut wechsel = None;
        let mut baum: BTreeMap<usize, BTreeMap<&str, Vec<&Objekt>>> = BTreeMap::new();
        for z in zeilen.iter().filter(|z| z.passt(&q)) {
            baum.entry(z.geschoss)
                .or_default()
                .entry(&z.art)
                .or_default()
                .push(z);
        }
        for gruppe in baum.values_mut().flat_map(|gruppen| gruppen.values_mut()) {
            gruppe.sort_by(|a, b| a.sortierung().cmp(&b.sortierung()));
        }
        ScrollArea::vertical()
            .id_salt("Modellbaum")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let mut leer = true;
                for (k, name, z) in ebenen {
                    if !baum.contains_key(&k) && !name.to_lowercase().contains(&q) {
                        continue;
                    }
                    leer = false;
                    let key = (k, String::new());
                    let offen = nav.offen.contains(&key) || !q.is_empty();
                    let label = if k == haus {
                        name
                    } else if meter {
                        z.map_or_else(
                            || crate::sprache::satz!("{name} · Höhe offen"),
                            |h| {
                                format!(
                                    "{name} · {} m",
                                    format!("{h:+.3}").replace('.', crate::sprache::dezimal())
                                )
                            },
                        )
                    } else {
                        crate::sprache::satz!("{name} · relativ")
                    };
                    let r = baumzeile(ui, &label, 0., geschoss == k, Some(offen));
                    if sprung && geschoss == k && aktiv.is_none() {
                        r.scroll_to_me(None);
                    }
                    if r.clicked() {
                        if (geschoss != k && k != haus) || !offen {
                            nav.offen.insert(key);
                            if k != haus {
                                wechsel = Some(k);
                            }
                        } else {
                            nav.offen.remove(&key);
                        }
                    }
                    if !offen {
                        continue;
                    }
                    let Some(gruppen) = baum.get(&k) else {
                        ui.label(
                            RichText::new(crate::sprache::t("Keine Bauteile"))
                                .size(12.)
                                .color(QUIET),
                        );
                        continue;
                    };
                    for (&art, gruppe) in gruppen {
                        let key = (k, art.to_owned());
                        let auf = nav.offen.contains(&key) || !q.is_empty();
                        let titel = format!(
                            "{}  ·  {}",
                            if gruppe[0].art == "Fenster"
                                && crate::sprache::aktiv() != crate::sprache::Sprache::De
                            {
                                crate::sprache::t("Fenster (Gruppe)")
                            } else {
                                crate::sprache::t(gruppe[0].gruppe())
                            },
                            gruppe.len()
                        );
                        let r = baumzeile(ui, &titel, 12., false, Some(auf));
                        if r.clicked() {
                            if auf {
                                nav.offen.remove(&key);
                            } else {
                                nav.offen.insert(key);
                            }
                        }
                        if !auf {
                            continue;
                        }
                        for z in gruppe {
                            let text = z
                                .wand
                                .as_ref()
                                .map_or_else(|| z.id.clone(), |w| format!("{}  ·  {w}", z.id));
                            let an = z.ausgewaehlt(aktiv.as_ref());
                            let a = baumzeile(ui, &text, 26., an, None);
                            if an && sprung {
                                a.scroll_to_me(Some(Align::Center));
                            }
                            if a.clicked() {
                                wahl = Some(z.schluessel());
                            }
                        }
                    }
                }
                if leer {
                    ui.label(
                        RichText::new(crate::sprache::t(
                            "Kein Treffer. Geschoss oder Kennung prüfen.",
                        ))
                        .size(13.)
                        .color(ON_DARK),
                    );
                }
            });
        if let Some(k) = wechsel {
            self.geschoss_zeigen(k)
        }
        if let Some(id) = wahl {
            self.markieren(&id);
        }
    }
}
