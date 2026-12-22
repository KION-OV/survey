//! Gemeinsame Bedienlogik von Zeichenfläche, Projektbrowser und Agent.
mod alternativen;
mod ausbau;
mod balkon;
mod begehung;
mod fenster;
mod formen;
pub(super) mod gegenueber;
mod karte;
mod kontrolle;
mod sichtluecken;
mod sonne;
mod staffel;
mod uebergabe;
mod wandfugen;
mod zuordnung;
use super::*;
use crate::atelier::{
    zeichnung::{Blatt, Sicht, Werkzeug},
    Ebene, Modell,
};

#[derive(Clone, Copy, PartialEq, Default)]
pub(super) enum Panel {
    Zu,
    Eigenschaften,
    #[default]
    Agent,
}
pub(super) struct Platz {
    pub(super) blatt: Blatt,
    pub(super) basis: Modell,
    pub(super) panel: Panel,
    pub(super) lokal: bool,
    pub(super) agent: super::agent::Agent,
    pub(super) belege: super::belege::Vergleich,
    karte: karte::Karte,
    staffel: staffel::Editor,
    sonne: sonne::Bedienung,
    fenster: fenster::Editor,
    fensterfilter: String,
    kontext: kontrolle::Kontext,
    luecken: sichtluecken::Editor,
    balkon: balkon::Editor,
    zuordnung: zuordnung::Editor,
    #[cfg(windows)]
    plan_programm: Option<std::path::PathBuf>,
    #[cfg(windows)]
    plan_optik: bool,
    #[cfg(windows)]
    plan_ohne_umgebung: bool,
    neben: Option<gegenueber::Vergleich>,
    rundgang: Option<begehung::Ansicht>,
    letzte_stiege: Option<(String, usize)>,
    zeige_treppe: Option<usize>,
    messwert: Option<f64>,
    beleg: String,
}
impl Platz {
    pub(super) fn laedt_vergleich(&self) -> bool {
        self.neben
            .as_ref()
            .and_then(|v| v.bilder.as_ref())
            .is_some_and(|b| b.wartet())
    }
    pub(super) fn im_vergleich(&self) -> bool {
        self.neben.is_some()
    }
    pub(super) fn karte_schliessen(&mut self) {
        self.karte.offen = false;
    }
    pub(super) fn new(p: &Plan) -> Self {
        let mut blatt = Blatt::default();
        blatt.ebene(p.aktiv);
        blatt.wand = None;
        Self {
            blatt,
            basis: Modell::referenz(p),
            panel: Panel::Agent,
            lokal: false,
            agent: super::agent::Agent::neu(),
            belege: Default::default(),
            karte: Default::default(),
            staffel: Default::default(),
            sonne: Default::default(),
            fenster: Default::default(),
            fensterfilter: String::new(),
            kontext: Default::default(),
            luecken: Default::default(),
            balkon: Default::default(),
            zuordnung: Default::default(),
            #[cfg(windows)]
            plan_optik: false,
            #[cfg(windows)]
            plan_ohne_umgebung: false,
            #[cfg(windows)]
            plan_programm: std::env::var_os("SURVEY_PLAN_EXE")
                .and_then(|v| uebergabe::programm(std::path::Path::new(&v)).ok()),
            neben: None,
            rundgang: None,
            letzte_stiege: None,
            zeige_treppe: None,
            messwert: None,
            beleg: String::new(),
        }
    }
}
fn weiss(pad: i8) -> Frame {
    Frame::new()
        .fill(WHITE)
        .stroke(Stroke::new(1_f32, EDGE))
        .inner_margin(Margin::symmetric(pad, 0))
}
fn kompakt(ui: &mut Ui) {
    ui.spacing_mut().interact_size.y = 26.;
    ui.spacing_mut().item_spacing = vec2(4., 4.);
    ui.spacing_mut().button_padding = vec2(7., 4.);
}
fn feld(ui: &mut Ui, label: &str, v: &mut Option<f64>) {
    let id = ui.id().with(label);
    ui.label(txt(label));
    let orig = v
        .map(|v| {
            format!("{v:.5}")
                .trim_end_matches('0')
                .trim_end_matches('.')
                .replace('.', ",")
        })
        .unwrap_or_default();
    let mut text = ui
        .data_mut(|d| d.get_temp::<String>(id))
        .unwrap_or(orig.clone());
    let falsch = super::pruefung::wert(&text, label).is_err()
        || super::pruefung::wert(&text, label)
            .ok()
            .flatten()
            .is_some_and(|x| x.abs() >= 100000.);
    let r = ui.add(
        TextEdit::singleline(&mut text)
            .id(id)
            .text_color(if falsch { RED } else { INK })
            .hint_text("offen")
            .desired_width(112.)
            .char_limit(16),
    );
    if r.has_focus() {
        ui.data_mut(|d| d.insert_temp(id, text.clone()));
    }
    if r.lost_focus() {
        if text.trim().is_empty() {
            *v = None;
        } else if let Ok(n) = text.trim().replace(',', ".").parse::<f64>() {
            if n.is_finite() && n.abs() < 100000. {
                *v = Some(n);
            }
        }
        if super::pruefung::wert(&text, label)
            .map_or(true, |v| v.is_some_and(|n| n.abs() >= 100000.))
        {
            ui.ctx().data_mut(|d| {
                d.insert_temp(
                    Id::new("falsche_zahl"),
                    format!("{label} · Dezimalzahl prüfen. Der bisherige Wert bleibt erhalten."),
                )
            });
        }
        ui.data_mut(|d| d.remove::<String>(id));
    }
    ui.end_row();
}
fn zahlfeld(ui: &mut Ui, name: &str, v: &mut f64) {
    let mut opt = Some(*v);
    feld(ui, name, &mut opt);
    if let Some(x) = opt {
        *v = x
    }
}
fn gruppe(ui: &mut Ui, t: &str) {
    ui.add_space(6.);
    ui.label(RichText::new(t).font(sem(11.5)).color(SUB));
}
fn funke(p: &Painter, mitte: Pos2, radius: f32, farbe: Color32) {
    let punkte = [
        (0., -1.),
        (0.13, -0.46),
        (0.27, -0.27),
        (0.46, -0.13),
        (1., 0.),
        (0.46, 0.13),
        (0.27, 0.27),
        (0.13, 0.46),
        (0., 1.),
        (-0.13, 0.46),
        (-0.27, 0.27),
        (-0.46, 0.13),
        (-1., 0.),
        (-0.46, -0.13),
        (-0.27, -0.27),
        (-0.13, -0.46),
    ];
    p.add(Shape::closed_line(
        punkte
            .iter()
            .map(|(x, y)| mitte + vec2(*x, *y) * radius)
            .collect(),
        Stroke::new(1.45_f32, farbe),
    ));
    let a = mitte + vec2(0.77, -0.77) * radius;
    for d in [Vec2::X, Vec2::Y] {
        p.line_segment(
            [a - d * radius * 0.25, a + d * radius * 0.25],
            Stroke::new(1.25_f32, farbe),
        );
    }
}
fn verlaufstaste(ui: &mut Ui, redo: bool, aktiv: bool) -> bool {
    let hilfe = if redo {
        "Wiederherstellen · Strg+Y"
    } else {
        "Rückgängig · Strg+Z"
    };
    let r = access(
        ui.add_enabled(aktiv, Button::new("").min_size(vec2(29., 26.))),
        hilfe,
        None,
    )
    .on_hover_text(hilfe);
    let farbe = if aktiv { INK } else { SUB.gamma_multiply(0.45) };
    let at = |x: f32, y: f32| r.rect.center() + vec2(if redo { -x } else { x }, y);
    let st = Stroke::new(1.6_f32, farbe);
    ui.painter().add(Shape::line(
        vec![at(-3., -7.), at(-7., -3.), at(-3., 1.)],
        st,
    ));
    ui.painter().add(Shape::line(
        vec![
            at(-7., -3.),
            at(2., -3.),
            at(4.5, -2.4),
            at(6., -1.),
            at(6.7, 1.),
            at(6., 3.4),
            at(4., 5.),
            at(2., 5.4),
            at(-2., 5.4),
        ],
        st,
    ));
    r.clicked()
}
fn taste(ui: &mut Ui, t: &str, an: bool) -> bool {
    let ink = if an { TEAL } else { INK };
    let text = ui.painter().layout_no_wrap(t.to_owned(), sem(13.), ink);
    let icon = if matches!(t, "Agent" | "3D" | "Grundriss") {
        21.
    } else {
        0.
    };
    let (a, r) = ui.allocate_exact_size(vec2(text.size().x + 18. + icon, 30.), Sense::click());
    let r = access(r, t, Some(an));
    if r.hovered() || an {
        ui.painter()
            .rect_filled(a, 6, if an { SOFT } else { PAPER });
    }
    if icon > 0. {
        let mitte = a.left_center() + vec2(16., 0.);
        let p = ui.painter();
        let st = Stroke::new(1.45_f32, ink);
        if t == "Agent" {
            funke(p, mitte, 7., ink);
        } else if t == "3D" {
            let v = [
                (0., -8.),
                (7., -4.),
                (7., 4.),
                (0., 8.),
                (-7., 4.),
                (-7., -4.),
            ]
            .map(|(x, y)| mitte + vec2(x, y));
            p.add(Shape::closed_line(v.to_vec(), st));
            for i in [1, 3, 5] {
                p.line_segment([mitte, v[i]], st);
            }
        } else {
            p.rect_stroke(
                Rect::from_center_size(mitte, vec2(14., 14.)),
                0.,
                st,
                StrokeKind::Inside,
            );
            p.line_segment([mitte + vec2(-2., -7.), mitte + vec2(-2., 1.)], st);
            p.line_segment([mitte + vec2(-7., 1.), mitte + vec2(2., 1.)], st);
        }
    }
    ui.painter().galley(
        a.left_center() + vec2(9. + icon, -text.size().y * 0.5),
        text,
        ink,
    );
    if an {
        let a = r.rect;
        ui.painter()
            .hline(a.x_range(), a.bottom() + 4., Stroke::new(2_f32, TEAL));
    }
    r.clicked()
}

#[derive(Clone)]
enum Befehl {
    Werkzeug(Werkzeug),
    Agent(String),
    Ki,
    Neu,
    Bild(Sicht),
    Element(usize, Option<usize>),
    Ebene(usize),
    Lage,
    Sonne,
    Begehung(usize, usize),
    Eigenschaften,
}
impl App {
    pub(crate) fn lade_modell(&mut self, m: Modell) {
        self.neuer_stand(m.plan());
        self.stand.modell = Some(m);
        self.gesichert = self.stand.clone();
        self.weg(Seite::Modell);
    }
    pub(super) fn menumodus(&self, c: &Context) -> Menu {
        let b = c.screen_rect().width();
        if self.seite == Seite::Modell && self.menu == Menu::Auto && b >= 960. {
            Menu::Symbole
        } else {
            self.menu.actual(b, false)
        }
    }
    fn umschalten(&mut self, p: Panel) {
        self.platz.panel = if p == self.platz.panel { Panel::Zu } else { p };
    }
    pub(super) fn agent_oeffnen(&mut self) {
        self.platz.neben = None;
        self.platz.rundgang = None;
        if matches!(self.seite, Seite::Pruefung | Seite::Uebergabe) {
            self.weg(Seite::Modell);
            self.platz.panel = Panel::Zu;
        }
        if self.seite == Seite::Modell {
            self.ansicht.liste = false;
            self.umschalten(Panel::Agent);
            self.platz.agent.fokus = true;
        } else {
            self.details = self.schmal;
            self.platz.panel = Panel::Agent;
        }
    }
    pub(super) fn bildablage(&mut self, dateien: &[PathBuf]) -> bool {
        if self.seite != Seite::Modell
            || self.stand.modell.is_none()
            || dateien.iter().any(|p| {
                !crate::atelier::agentenlauf::video(p)
                    && !p.extension().and_then(|v| v.to_str()).is_some_and(|s| {
                        matches!(s.to_ascii_lowercase().as_str(), "jpg" | "jpeg" | "png")
                    })
            })
        {
            return false;
        }
        self.platz.neben = None;
        self.platz.rundgang = None;
        self.platz.panel = Panel::Agent;
        self.platz.lokal = false;
        self.ansicht.liste = false;
        match self.platz.agent.anhaengen(dateien) {
            Ok(n) => self.melden(
                format!(
                    "{n} Anhänge für den KI-Agenten ausgewählt. Erst „Senden“ übermittelt sie an das gewählte Modell."
                ),
                false,
            ),
            Err(e) => self.melden(e, true),
        }
        true
    }
    pub(super) fn abbruch(&mut self, c: &Context) -> bool {
        if self.platz.blatt.geometrie_abbrechen(c) {
            return true;
        }
        if let Some(id) = c.memory(|m| m.focused()) {
            c.memory_mut(|m| m.surrender_focus(id));
            return true;
        }
        if self.platz.fenster.abbrechen() {
            return true;
        }
        if self.platz.rundgang.take().is_some() {
            return true;
        }
        if self.platz.neben.as_mut().is_some_and(|v| v.abbrechen()) {
            return true;
        }
        if self.platz.neben.take().is_some() {
            return true;
        }
        let b = &mut self.platz.blatt;
        if b.sicht == Sicht::Raum
            && !b.fachansicht
            && !b.teilen
            && !self.platz.belege.aktiv
            && !self.platz.karte.offen
            && b.gemeinsam.abbrechen()
        {
            return true;
        }
        if b.werkzeug != Werkzeug::Auswahl || b.mass.is_some() {
            b.werkzeug(Werkzeug::Auswahl);
            b.mass = None;
            return true;
        }
        if self.platz.karte.offen {
            self.platz.karte.offen = false;
            return true;
        }
        if self.platz.belege.aktiv {
            self.platz.belege.zu(b);
            return true;
        }
        if self.platz.panel != Panel::Zu {
            self.platz.panel = Panel::Zu;
            return true;
        }
        if b.wand.is_some() {
            b.wahl(None, None);
            return true;
        }
        false
    }
    fn modell(&self) -> &Modell {
        self.stand.modell.as_ref().unwrap_or(&self.platz.basis)
    }
    fn sichtbar(&self) -> &Modell {
        self.platz
            .agent
            .vorschau(self.modell())
            .unwrap_or(self.modell())
    }
    fn werkzeug(&mut self, w: Werkzeug) {
        self.platz.neben = None;
        self.platz.rundgang = None;
        self.platz.karte.offen = false;
        self.weg(Seite::Modell);
        self.ansicht.liste = false;
        if self.stand.modell.is_none() && !matches!(w, Werkzeug::Auswahl | Werkzeug::Mass) {
            self.melden("PLAN bleibt schreibgeschützt. Für eine eigene Zeichnung unter Datei ein neues Aufmaß anlegen.",true);
            return;
        }
        if !matches!(w, Werkzeug::Auswahl | Werkzeug::Mass)
            && self.platz.agent.vorschau(self.modell()).is_some()
        {
            self.melden("Zuerst den Vorschlag übernehmen oder verwerfen.", true);
            return;
        }
        self.platz.blatt.werkzeug(w);
    }
    fn befehlliste(&self) -> Vec<(String, Befehl)> {
        let q = self.suche.wort.trim().to_lowercase();
        let mut list = vec![
            ("Neues Aufmaß".into(), Befehl::Neu),
            ("Agent fragen · Strg+J".into(), Befehl::Agent(String::new())),
            (
                "KI einrichten · ChatGPT, Login, lokales Modell und Server".into(),
                Befehl::Ki,
            ),
            ("Eigenschaften".into(), Befehl::Eigenschaften),
            (
                "Sonne und Schatten · Verschattung · Umgebung".into(),
                Befehl::Sonne,
            ),
        ];
        for w in Werkzeug::ALLE {
            list.push((format!("{} · {:?}", w.name(), w.key()), Befehl::Werkzeug(w)));
        }
        for (name, b) in [
            ("Grundriss", Sicht::Grundriss),
            ("3D", Sicht::Raum),
            ("Schnitt", Sicht::Schnitt),
            ("Höhen · Geschossversatz", Sicht::Hoehen),
        ] {
            list.push((name.into(), Befehl::Bild(b)));
        }
        list.retain(|(label, _)| label.to_lowercase().contains(&q));
        if self.stand.modell.is_some() {
            let m = self.sichtbar();
            if m.ort.is_some()
                && format!("Lage Karte Höhen {}", m.adresse)
                    .to_lowercase()
                    .contains(&q)
            {
                list.push((format!("Lage · {}", m.adresse), Befehl::Lage));
            }
            if let Some(letzte) = m.begehungen.len().checked_sub(1) {
                let name = "Begehung · Stiegenhäuser · Bild und Ton";
                if name.to_lowercase().contains(&q)
                    || matches!(q.as_str(), "audio" | "treppe" | "video" | "sprache")
                {
                    list.push((name.into(), Befehl::Begehung(letzte, 0)));
                }
            }
            let mut elemente = Vec::new();
            let mut direkt = None;
            let mut test = |id: &str, s: String, op: Befehl| {
                if !q.is_empty() && id.eq_ignore_ascii_case(&q) {
                    direkt = Some((s, op));
                } else if elemente.len() < 10 && s.to_lowercase().contains(&q) {
                    elemente.push((s, op));
                }
            };
            if !q.is_empty() {
                for (i, b) in m.begehungen.iter().enumerate().rev() {
                    for (n, s) in b.ergebnis.stiegen.iter().enumerate() {
                        test(
                            &s.name,
                            format!("Stiegenhaus · {} · Durchgang {}", s.name, i + 1),
                            Befehl::Begehung(i, n),
                        );
                    }
                }
            }
            for (k, e) in m.ebenen.iter().enumerate() {
                test(&e.name, format!("Geschoss · {}", e.name), Befehl::Ebene(k))
            }
            for (k, w) in m.waende.iter().enumerate() {
                let e = &m.ebenen[w.ebene].name;
                test(
                    &w.id,
                    format!("Wand {} · {e}", w.id),
                    Befehl::Element(k, None),
                );
                for (j, o) in w.oeffnungen.iter().enumerate() {
                    test(
                        &o.id,
                        format!("{} {} · {e} · Wand {}", o.art, o.id, w.id),
                        Befehl::Element(k, Some(j)),
                    );
                }
            }
            if let Some(t) = direkt {
                list.insert(0, t);
            }
            list.extend(elemente);
        }
        if !q.is_empty() {
            list.push((
                format!("Agent fragen · {}", self.suche.wort),
                Befehl::Agent(self.suche.wort.clone()),
            ));
        }
        list
    }
    pub(super) fn befehle(&self) -> Vec<String> {
        self.befehlliste().into_iter().map(|v| v.0).collect()
    }
    pub(super) fn suchbefehl(&mut self, ui: &mut Ui, c: &Context, offset: usize) -> bool {
        let mut action = None;
        ScrollArea::vertical()
            .id_salt("befehle")
            .max_height(154.)
            .show(ui, |ui| {
                for (ix, (name, op)) in self.befehlliste().into_iter().enumerate() {
                    let sel = offset + ix == self.suche.treffer;
                    let response =
                        ui.add_sized([ui.available_width(), 30.], SelectableLabel::new(sel, name));
                    if sel {
                        response.scroll_to_me(None);
                    }
                    if response.clicked() || sel && ui.input(|i| i.key_pressed(Key::Enter)) {
                        action = Some(op)
                    }
                }
            });
        let Some(op) = action else { return false };
        if matches!(op, Befehl::Ki) {
            self.ki_oeffnen = true;
            return true;
        }
        self.weg(Seite::Modell);
        self.ansicht.liste = false;
        self.platz.neben = None;
        self.platz.rundgang = None;
        self.platz.karte_schliessen();
        match op {
            Befehl::Werkzeug(w) => self.werkzeug(w),
            Befehl::Neu => self.anfordern(Aktion::Neu, c),
            Befehl::Ki => self.ki_oeffnen = true,
            Befehl::Agent(t) => {
                self.platz.panel = Panel::Agent;
                self.platz.agent.text = t;
                self.platz.agent.fokus = true;
                self.platz.lokal = false;
            }
            Befehl::Eigenschaften => self.platz.panel = Panel::Eigenschaften,
            Befehl::Bild(s) => {
                self.ansicht_waehlen(s);
            }
            Befehl::Lage => self.lage_zeigen(false, false),
            Befehl::Sonne => self.schatten_zeigen(None, false, true),
            Befehl::Begehung(i, n) => self.stiege_zeigen(i, n),
            Befehl::Ebene(ix) => self.platz.blatt.ebene(ix),
            Befehl::Element(ix, loch) => {
                let eb = self.sichtbar().waende[ix].ebene;
                self.platz.blatt.ebene(eb);
                self.platz.blatt.wahl(Some(ix), loch);
                self.platz.panel = Panel::Eigenschaften;
            }
        }
        true
    }
    pub(super) fn blatt_status(&mut self, ui: &mut Ui) {
        kompakt(ui);
        if self.platz.rundgang.is_some() {
            ui.label(txt("Begehung · Esc zum Modell"));
            return;
        }
        if self.platz.neben.is_some() {
            ui.label(txt("Esc beendet den Vergleich"));
            return;
        }
        if self.platz.karte.offen {
            ui.label(txt("Lage · Mausrad zoomt · Esc schließt die Karte"));
            return;
        }
        let b = &mut self.platz.blatt;
        if ui.button("Einpassen").clicked() {
            b.fit();
        }
        let gemeinsam = b.sicht == Sicht::Raum
            && !b.fachansicht
            && !b.teilen
            && !self.platz.belege.aktiv
            && self.stand.modell.as_ref().is_some_and(|m| m.einheit == "m");
        if ui.button("+").clicked() {
            if gemeinsam {
                b.gemeinsam.zoom(1.25)
            } else {
                b.zoom = (b.zoom * 1.25).min(120.)
            }
        }
        if ui.button("−").clicked() {
            if gemeinsam {
                b.gemeinsam.zoom(0.8)
            } else {
                b.zoom = (b.zoom / 1.25).max(0.1)
            }
        }
        if b.sicht == Sicht::Grundriss && ui.available_width() > 195. {
            if self.stand.modell.as_ref().is_none_or(|m| m.einheit == "m") {
                ui.menu_button(format!("Raster {} cm", (b.raster * 100.).round()), |ui| {
                    for x in [0., 0.01, 0.05, 0.1, 0.5, 1.] {
                        if ui
                            .selectable_value(&mut b.raster, x, format!("{} cm", x * 100.))
                            .clicked()
                        {
                            ui.close_menu()
                        }
                    }
                });
            }
            ui.toggle_value(&mut b.ortho, "Orthogonal");
            ui.toggle_value(&mut b.fang, "Fang");
            if let Some(xy) = b.maus {
                if ui.available_width() > 150. {
                    ui.label(txt(format!("X {:.3}   Y {:.3}", xy[0], xy[1])));
                }
            }
        }
    }
    fn palette(&mut self, ui: &mut Ui, wide: bool) {
        kompakt(ui);
        let werkzeug = |ui: &mut Ui, diese: &mut App, w: Werkzeug, wide: bool, breite: f32| {
            let selected = diese.platz.blatt.werkzeug == w;
            let size = vec2(breite, 39.);
            let (r, a) = ui.allocate_exact_size(size, Sense::click());
            let erlaubt = matches!(w, Werkzeug::Auswahl | Werkzeug::Mass)
                || (diese.stand.modell.is_some()
                    && diese.platz.agent.vorschau(diese.modell()).is_none());
            let col = if !erlaubt {
                SUB.gamma_multiply(0.45)
            } else if selected {
                TEAL
            } else {
                INK
            };
            if selected || a.hovered() {
                ui.painter()
                    .rect_filled(r, 6, if selected { SOFT } else { PAPER });
            }
            let icon = if wide {
                r.left_center() + vec2(18., 0.)
            } else {
                r.center() - vec2(0., 5.)
            };
            let lines: &[(i8, i8, i8, i8)] = match w {
                Werkzeug::Auswahl => &[
                    (-7, -8, -4, 7),
                    (-7, -8, 8, 0),
                    (8, 0, 1, 1),
                    (1, 1, 5, 7),
                    (5, 7, 3, 8),
                    (3, 8, -1, 2),
                    (-1, 2, -4, 7),
                ],
                Werkzeug::Wand => &[
                    (-8, 8, -8, -7),
                    (-8, -7, 8, -7),
                    (8, -7, 8, -2),
                    (8, -2, -3, -2),
                    (-3, -2, -3, 8),
                    (-3, 8, -8, 8),
                    (-8, 0, -1, -7),
                    (-8, 6, -3, 1),
                    (0, -2, 5, -7),
                ],
                Werkzeug::Tuer => &[
                    (-9, 6, -9, -8),
                    (-9, -8, -5, -7),
                    (-5, -7, 0, -4),
                    (0, -4, 3, 0),
                    (3, 0, 4, 6),
                    (-10, 6, -6, 6),
                    (2, 6, 9, 6),
                ],
                Werkzeug::Fenster => &[
                    (-9, -5, -9, 5),
                    (9, -5, 9, 5),
                    (-9, -3, 9, -3),
                    (-9, 3, 9, 3),
                    (0, -3, 0, 3),
                ],
                Werkzeug::Mass => &[
                    (-10, 0, 10, 0),
                    (-7, -5, -7, 6),
                    (7, -5, 7, 6),
                    (-10, 3, -4, -3),
                    (4, 3, 10, -3),
                ],
            };
            for &(x, y, u, v) in lines {
                ui.painter().line_segment(
                    [
                        icon + vec2(x as f32, y as f32),
                        icon + vec2(u as f32, v as f32),
                    ],
                    Stroke::new(1.5_f32, col),
                );
            }
            if wide {
                ui.painter().text(
                    icon + vec2(18., 0.),
                    Align2::LEFT_CENTER,
                    w.name(),
                    sem(13.),
                    col,
                );
            }
            ui.painter().text(
                if wide {
                    r.right_center() - vec2(14., 0.)
                } else {
                    r.center_bottom() - vec2(0., 6.)
                },
                Align2::CENTER_CENTER,
                format!("{:?}", w.key()),
                sem(10.),
                SUB,
            );
            let hilfe = if erlaubt {
                format!("{} · {:?}", w.name(), w.key())
            } else {
                "Zum Bearbeiten ein eigenes Aufmaß öffnen und laufende Vorschläge abschließen."
                    .to_owned()
            };
            if access(a, w.name(), Some(selected))
                .on_hover_text(hilfe)
                .clicked()
            {
                if erlaubt {
                    diese.werkzeug(w);
                } else {
                    diese.melden("Zum Bearbeiten ein eigenes Aufmaß öffnen und laufende Vorschläge abschließen.",true);
                }
            }
        };
        let breite = ui.available_width();
        if wide {
            werkzeug(ui, self, Werkzeug::Auswahl, true, breite);
            ui.separator();
            ui.horizontal(|ui| {
                for w in Werkzeug::ALLE.into_iter().skip(1) {
                    werkzeug(ui, self, w, false, ((breite - 12.) / 4.).max(26.));
                }
            });
        } else {
            for w in Werkzeug::ALLE {
                werkzeug(ui, self, w, false, breite.min(43.));
            }
            return;
        }
        let ebene = self.platz.blatt.ebene;
        let geschosse: Vec<_> = self
            .sichtbar()
            .ebenen
            .iter()
            .map(|e| (e.name.clone(), e.z))
            .collect();
        let meter = self.sichtbar().einheit == "m";
        ui.separator();
        CollapsingHeader::new(RichText::new("GESCHOSSE").font(sem(11.5)).color(SUB))
            .default_open(true)
            .show_unindented(ui, |ui| {
                for (i, (name, z)) in geschosse.iter().enumerate() {
                    let (r, a) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 27.), Sense::click());
                    let aktiv = i == ebene;
                    let rechts = if meter {
                        z.map(|x| format!("{x:+.2}"))
                            .unwrap_or_else(|| "offen".into())
                    } else {
                        "rel.".into()
                    };
                    let p = ui.painter();
                    if aktiv || a.hovered() {
                        p.rect_filled(r, 5., if aktiv { SOFT } else { PAPER });
                    }
                    let farbe = if aktiv { TEAL } else { INK };
                    let breite = (r.width()
                        - p.layout_no_wrap(rechts.clone(), FontId::proportional(11.), SUB)
                            .size()
                            .x
                        - 18.)
                        .max(1.);
                    let mut schrift = sem(13.);
                    let mut text = name.clone();
                    if p.layout_no_wrap(text.clone(), schrift.clone(), farbe)
                        .size()
                        .x
                        > breite
                    {
                        schrift = sem(12.);
                        if p.layout_no_wrap(text.clone(), schrift.clone(), farbe)
                            .size()
                            .x
                            > breite
                        {
                            let mut kurz = name.chars().take(24).collect::<String>();
                            while !kurz.is_empty()
                                && p.layout_no_wrap(format!("{kurz}…"), schrift.clone(), farbe)
                                    .size()
                                    .x
                                    > breite
                            {
                                kurz.pop();
                            }
                            text = format!("{}…", kurz.trim_end());
                        }
                    }
                    p.text(
                        r.left_center() + vec2(6., 0.),
                        Align2::LEFT_CENTER,
                        text,
                        schrift,
                        farbe,
                    );
                    p.text(
                        r.right_center() - vec2(5., 0.),
                        Align2::RIGHT_CENTER,
                        &rechts,
                        FontId::proportional(11.),
                        SUB,
                    );
                    if access(a, name, Some(aktiv))
                        .on_hover_text(format!(
                            "{name} · OK Fußboden {rechts} {}",
                            if meter { "m" } else { "" }
                        ))
                        .clicked()
                    {
                        self.platz.blatt.ebene(i);
                    }
                }
                if self.stand.modell.is_some() && ui.small_button("+ Geschoss").clicked() {
                    self.neue_ebene();
                }
            });
        ui.separator();
        CollapsingHeader::new(RichText::new("ANSICHTEN").font(sem(11.5)).color(SUB))
            .default_open(true)
            .show_unindented(ui, |ui| {
                let farben = self.platz.blatt.prueffarben();
                if ui.selectable_label(farben, "Fenster prüfen").clicked() {
                    self.fensterpruefung(!farben);
                }
                if ui
                    .selectable_label(self.platz.blatt.sonne(), "Sonne und Schatten")
                    .clicked()
                {
                    self.schatten_zeigen(None, false, true);
                }
                if ui
                    .selectable_label(self.platz.blatt.teilen, "Wandansicht teilen")
                    .clicked()
                {
                    self.platz.blatt.teilen = !self.platz.blatt.teilen;
                    self.platz.blatt.fit();
                }
                if ui.selectable_label(false, "Gesamtmodell in 3D").clicked() {
                    self.fensterpruefung(false);
                }
            });
        ui.separator();
        CollapsingHeader::new(RichText::new("AUFMASS").font(sem(11.5)).color(SUB))
            .default_open(true)
            .show_unindented(ui, |ui| {
                for (name, z) in [
                    ("Aufnahmen", Seite::Arbeit),
                    ("Maße und Belege", Seite::Pruefung),
                    ("Übergabe an PLAN", Seite::Uebergabe),
                ] {
                    if ui.selectable_label(false, name).clicked() {
                        self.weg(z);
                    }
                }
            });
    }
    fn neue_ebene(&mut self) {
        if self.platz.agent.vorschau(self.modell()).is_some() {
            self.melden("Zuerst den Vorschlag übernehmen oder verwerfen.", true);
            return;
        }
        let before = self.stand.clone();
        if let Some(m) = &mut self.stand.modell {
            let mut n = m.ebenen.len() + 1;
            while m.ebenen.iter().any(|e| e.name == format!("Ebene {n}")) {
                n += 1;
            }
            self.platz.blatt.ebene(m.ebenen.len());
            m.ebenen.push(Ebene {
                name: format!("Ebene {n}"),
                ..Default::default()
            });
            self.platz.panel = Panel::Eigenschaften;
            self.merke(before, "Geschoss anlegen");
        }
    }
    pub(super) fn synchronisieren(&mut self) {
        if let Some(m) = &self.stand.modell {
            self.plan.name = m.name.clone();
            self.plan.ebenen = m.ebenen.iter().map(|e| e.name.clone()).collect();
        }
        let basis = self.stand.modell.as_ref().unwrap_or(&self.platz.basis);
        let angezeigt = self.platz.agent.vorschau(basis).unwrap_or(basis);
        let b = &mut self.platz.blatt;
        if b.ebene >= angezeigt.ebenen.len() {
            b.ebene(0);
        }
        self.plan.aktiv = b.ebene.min(self.plan.ebenen.len().saturating_sub(1));
        {
            let m = angezeigt;
            if b.wand.is_some_and(|k| k >= m.waende.len()) {
                b.wahl(None, None);
            }
            if let Some(w) = b.objekt(m) {
                if b.loch.is_some_and(|k| k >= w.oeffnungen.len()) {
                    b.loch = None;
                }
            }
        }
    }
    fn ansicht_waehlen(&mut self, s: Sicht) {
        if s == Sicht::Raum && self.stand.modell.is_none() && self.plan.raummodell.vorhanden() {
            self.plan_3d();
            return;
        }
        self.platz.karte.offen = false;
        if s == Sicht::Raum && self.platz.belege.aktiv {
            self.platz.belege.zu(&mut self.platz.blatt);
        }
        let b = &mut self.platz.blatt;
        b.ansicht(s);
        b.anker = None;
        b.fenster = None;
        b.werkzeug = Werkzeug::Auswahl;
    }
    fn werkleiste(&mut self, c: &Context, breite_palette: bool) {
        let mini = c.available_rect().width() < 810.;
        let hat_bilder = !self.sichtbar().quellen.is_empty();
        TopBottomPanel::top("ansichten")
            .exact_height(46.)
            .frame(weiss(10))
            .show(c, |ui| {
                kompakt(ui);
                ui.horizontal_centered(|ui| {
                    if self.stand.modell.is_some() && self.plan.raummodell.vorhanden()
                        && taste(ui, if mini { "PLAN" } else { "PLAN 3D" }, false)
                    {
                        self.plan_3d();
                    }
                    for (s, name) in [
                        (Sicht::Grundriss, if mini { "Plan" } else { "Grundriss" }),
                        (Sicht::Raum, "3D"),
                        (Sicht::Schnitt, "Schnitt"),
                        (Sicht::Hoehen,"Höhen"),
                    ] {
                        if taste(
                            ui,
                            name,
                            self.platz.blatt.sicht == s && !self.platz.karte.offen,
                        ) {
                            self.ansicht_waehlen(s);
                        }
                    }
                    if (self.sichtbar().ort.is_some() || self.stand.modell.is_some())
                        && ui
                            .selectable_label(self.platz.karte.offen, "Lage")
                            .on_hover_text("Hausnummer, Gebäudeumrisse und Höhenraster")
                            .clicked()
                    {
                        if self.sichtbar().ort.is_some(){
                            let m = self.sichtbar().clone();
                            self.platz.karte.wechseln(&m);
                            self.platz.belege.zu(&mut self.platz.blatt);
                        }else{
                            self.platz.lokal=false;
                            self.platz.panel=Panel::Agent;
                            self.platz.agent.ort_fokus=true;
                            self.melden("Adresse eingeben und unter „Karten und Höhen“ die öffentlichen Daten abrufen.",false);
                        }
                    }
                    if self.platz.blatt.sicht == Sicht::Hoehen && !self.platz.karte.offen {
                        let gruppen=self.sichtbar().staffeln.iter().map(|s|s.name.clone()).collect::<Vec<_>>();
                        let b=&mut self.platz.blatt;
                        ui.menu_button(if mini{"Blick"}else if b.teil.is_some(){"Teilansicht"}else{"Blickrichtung"},|ui|{
                            if !gruppen.is_empty(){
                                ui.label(bold("Gebäudeteil anzeigen",13.));
                                for (wert,titel) in std::iter::once((None,"Gesamtes Gebäude"))
                                    .chain(std::iter::once((Some(String::new()),"Hauptteil")))
                                    .chain(gruppen.iter().map(|s|(Some(s.clone()),s.as_str()))){
                                    if ui.selectable_label(b.teil==wert,titel).clicked(){
                                        b.teil=wert;b.wahl(None,None);b.fit();ui.close_menu();
                                    }
                                }
                                ui.separator();
                            }
                            for (t,a) in [("Vorne",0.),("Rechts",90.),("Hinten",180.),("Links",270.)]{
                                if ui.button(t).clicked(){b.drehung=f32::to_radians(a);b.fit();ui.close_menu();}
                            }
                            if b.wand.is_some() && ui.button("Flucht der gewählten Wand").clicked(){
                                if let Some(w)=b.objekt(self.stand.modell.as_ref().unwrap_or(&self.platz.basis)){
                                    b.drehung=-((w.b[1]-w.a[1]).atan2(w.b[0]-w.a[0]) as f32);
                                    b.fit();ui.close_menu();
                                }
                            }
                        });
                    }
                    if self.platz.blatt.sicht == Sicht::Raum && !self.platz.karte.offen {
                        ui.menu_button(if mini { "Ansicht" } else { "Darstellung" }, |ui| {
                            let metrisch = self.stand.modell.is_some() && self.sichtbar().einheit=="m";
                            let fach = self.platz.blatt.fachansicht || self.platz.blatt.teilen || self.platz.belege.aktiv;
                            if metrisch {
                                if ui.selectable_label(!fach, "3D-Modell · Schnitte und Messen").clicked() {
                                    self.ansicht_waehlen(Sicht::Raum);
                                    ui.close_menu();
                                }
                                if ui.selectable_label(fach, "Fachansicht · Griffe, Kamera und Export").clicked() {
                                    self.ansicht_waehlen(Sicht::Raum);
                                    self.platz.blatt.fachansicht = true;
                                    ui.close_menu();
                                }
                                ui.separator();
                            }
                            if self.stand.modell.is_some() && ui.selectable_label(self.platz.blatt.prueffarben(),"Fensterbefunde").clicked() {
                                self.fensterpruefung(true);
                                ui.close_menu();
                            }
                            if let Some([a, e]) =
                                self.sichtbar().ausbau.as_ref().and_then(|a| a.blick)
                            {
                                if ui.button("Prüfansicht").clicked() {
                                    self.ansicht_waehlen(Sicht::Raum);
                                    let b = &mut self.platz.blatt;
                                    b.fachansicht = true;
                                    b.drehung = (a as f32).to_radians();
                                    b.blick = (e as f32).to_radians().clamp(0.03, 1.55);
                                    b.fit();
                                    ui.close_menu();
                                }
                            }
                            if ui.selectable_label(self.platz.blatt.sonne(),"Sonne und Schatten …").clicked(){
                                self.schatten_zeigen(None,false,true);
                                ui.close_menu();
                            }
                            let da=crate::atelier::raum::relief::Umgebung::vorhanden(self.sichtbar());
                            if da || self.platz.blatt.mit_relief(){
                                self.platz.blatt.reliefoptionen(ui,da);
                            }
                            if metrisch && !fach {
                                if ui.button("Perspektive").clicked() {
                                    self.perspektive_zeigen();
                                    ui.close_menu();
                                }
                                ui.small("PNG und GLB in der Fachansicht speichern.");
                                return;
                            }
                            self.platz.blatt.kameraoptionen(ui);
                            self.platz.blatt.raumoptionen(ui);
                            ui.separator();
                            #[cfg(windows)]
                            {
                                if ui.add_enabled(!self.platz.blatt.mit_relief() || self.platz.blatt.sonne(),Button::new("Ansicht als PNG speichern …")).on_disabled_hover_text("Geodaten dienen nur der Kontrolle. Zuerst Modell ohne Umgebung auswählen.").clicked() {
                                    self.raumausgabe(false);
                                    ui.close_menu();
                                }
                                if ui
                                    .add_enabled(
                                        self.sichtbar().einheit == "m" && (!self.platz.blatt.mit_relief() || self.platz.blatt.sonne()),
                                        Button::new(if self.platz.blatt.sonne(){"Haus und Umgebung als GLB …"}else{"3D-Modell als GLB speichern …"}),
                                    )
                                    .on_disabled_hover_text("Metrisches Modell ohne Umgebung auswählen")
                                    .clicked()
                                {
                                    self.raumausgabe(true);
                                    ui.close_menu();
                                }
                            }
                        });
                    }
                    if hat_bilder && ui.available_width()>236.
                        && ui
                            .selectable_label(self.platz.belege.aktiv, "Original")
                            .on_hover_text("Bildbeleg zur Auswahl ansehen")
                            .clicked()
                    {
                        self.bildvergleich();
                    }
                    if !mini&&ui.available_width()>365.&&self.platz.agent.vorschau(self.modell()).is_some(){
                        ui.label(txt("Agentenvorschlag").color(TEAL));
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if taste(ui, "Agent", self.platz.panel == Panel::Agent) {
                            self.agent_oeffnen();
                        }
                        if taste(
                            ui,
                            if mini { "Daten" } else { "Eigenschaften" },
                            self.platz.panel == Panel::Eigenschaften,
                        ) {
                            self.umschalten(Panel::Eigenschaften);
                        }
                    });
                });
            });
        let ebene = self.platz.blatt.ebene;
        let names: Vec<_> = self
            .sichtbar()
            .ebenen
            .iter()
            .map(|e| e.name.clone())
            .collect();
        let w = self.platz.blatt.objekt(self.sichtbar());
        let label = w.map(|w| {
            self.platz
                .blatt
                .loch
                .and_then(|k| w.oeffnungen.get(k))
                .map(|o| format!("{} {}", o.art, o.id))
                .unwrap_or_else(|| format!("Wand {}", w.id))
        });
        TopBottomPanel::top("infoleiste")
            .exact_height(42.)
            .frame(weiss(10))
            .show(c, |ui| {
                kompakt(ui);
                ui.horizontal_centered(|ui| {
                    ui.menu_button(
                        if breite_palette {
                            "Werkzeuge"
                        } else {
                            self.platz.blatt.werkzeug.name()
                        },
                        |ui| {
                            for w in Werkzeug::ALLE {
                                if ui
                                    .selectable_label(
                                        w == self.platz.blatt.werkzeug,
                                        format!("{}   {:?}", w.name(), w.key()),
                                    )
                                    .clicked()
                                {
                                    self.werkzeug(w);
                                    ui.close_menu();
                                }
                            }
                            ui.separator();
                            #[cfg(windows)]
                            if self.stand.modell.is_some()
                                && self.platz.agent.vorschau(self.modell()).is_none()
                                && ui.button("Planfoto hinzufügen …").clicked()
                            {
                                let before = self.stand.clone();
                                if let Some(m) = &mut self.stand.modell {
                                    match self.platz.belege.blatt(&mut self.platz.blatt, m) {
                                        Ok(()) => self.merke(before, "Planfoto hinzufügen"),
                                        Err(e) => self.melden(e, true),
                                    }
                                }
                                ui.close_menu();
                            }
                            if ui.button("Einpassen").clicked() {
                                self.platz.blatt.fit();
                                ui.close_menu();
                            }
                            ui.toggle_value(&mut self.platz.blatt.ortho, "Orthogonal");
                            ui.toggle_value(&mut self.platz.blatt.fang, "Fang");
                            if !breite_palette {
                                ui.toggle_value(&mut self.platz.blatt.teilen, "Wandansicht teilen");
                            }
                            if hat_bilder && ui.button("Original ansehen").clicked() {
                                ui.close_menu();
                                self.bildvergleich();
                            }
                            if ui.button("Fenster prüfen").clicked() {
                                ui.close_menu();
                                self.fensterpruefung(true);
                            }
                            if ui.button("Maße und Belege prüfen").clicked() {
                                ui.close_menu();
                                self.weg(Seite::Pruefung);
                            }
                            if ui.button("Übergabe an PLAN").clicked() {
                                ui.close_menu();
                                self.weg(Seite::Uebergabe);
                            }
                            if ui.button("Aufnahmen und Messläufe").clicked() {
                                self.weg(Seite::Arbeit);
                                ui.close_menu();
                            }
                            if self.stand.modell.is_none()
                                && ui.button("PLAN-Bauteilliste").clicked()
                            {
                                self.ansicht.liste = true;
                                ui.close_menu();
                            }
                        },
                    );
                    ui.separator();
                    let titel = names.get(ebene).map_or("Geschoss", |s| s.as_str());
                    let kurz = if titel.chars().count() > 19 {
                        format!("{}…", titel.chars().take(17).collect::<String>())
                    } else {
                        titel.to_owned()
                    };
                    ui.menu_button(kurz, |ui| {
                        for (i, e) in names.iter().enumerate() {
                            if ui.selectable_label(i == ebene, e).clicked() {
                                self.platz.blatt.ebene(i);
                                ui.close_menu();
                            }
                        }
                        if self.stand.modell.is_some() && ui.button("+ Geschoss").clicked() {
                            self.neue_ebene();
                            ui.close_menu();
                        }
                    });
                    if let Some(label) = label {
                        let b = ui.add_sized(
                            [
                                ui.available_width()
                                    .min(160.)
                                    .min((ui.available_width() - 100.).max(60.)),
                                26.,
                            ],
                            Button::new(RichText::new(label).color(TEAL))
                                .truncate()
                                .frame(false),
                        );
                        if b.clicked() {
                            self.platz.panel = Panel::Eigenschaften;
                        }
                    }
                    if self.stand.modell.is_none() {
                        if ui.button("Neues Aufmaß").clicked() {
                            self.anfordern(Aktion::Neu, c);
                        }
                        if !mini && ui.button("Bauteilliste").clicked() {
                            self.ansicht.liste = true;
                        }
                    } else {
                        if self.platz.blatt.sicht == Sicht::Hoehen
                            && ui.available_width() > 200.
                            && ui.button("Höhenversatz").clicked()
                        {
                            self.platz.blatt.wahl(None, None);
                            self.platz.panel = Panel::Eigenschaften;
                        }
                        if !breite_palette && ui.available_width() > 290. {
                            if self.platz.panel != Panel::Eigenschaften
                                && ui
                                    .button("Maße prüfen")
                                    .on_hover_text("Messung und Kontrolle im Messbuch")
                                    .clicked()
                            {
                                self.weg(Seite::Pruefung);
                            }
                            if ui.button("Übergabe").clicked() {
                                self.weg(Seite::Uebergabe);
                            }
                        }
                    }
                    if self.platz.blatt.sicht == Sicht::Raum
                        && !self.platz.karte.offen
                        && crate::atelier::raum::relief::Umgebung::vorhanden(self.sichtbar())
                        && !self.platz.blatt.prueffarben()
                        && ui.available_width() > 383.
                    {
                        ui.separator();
                        self.platz.blatt.relieftasten(ui);
                        if ui.available_width() > 163.
                            && ui
                                .selectable_label(self.platz.blatt.sonne(), "Sonne")
                                .clicked()
                        {
                            self.schatten_zeigen(None, false, true);
                        }
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if verlaufstaste(ui, true, !self.wieder.is_empty()) {
                            self.rueck(true);
                        }
                        if verlaufstaste(ui, false, !self.historie.is_empty()) {
                            self.rueck(false);
                        }
                        if ui.available_width() > 225. {
                            let text = if self.sichtbar().einheit == "relativ" {
                                "Relativ · Maßstab offen"
                            } else if self.plan.bezug.beispiel {
                                "Beispieldaten"
                            } else if self.stand.modell.is_some() {
                                if self.platz.blatt.prueffarben() {
                                    "Fensterprüfung"
                                } else {
                                    "Entwurf"
                                }
                            } else {
                                "PLAN · nur lesen"
                            };
                            ui.label(txt(text).color(WARNUNG));
                        }
                    });
                });
            });
    }
    fn bildvergleich(&mut self) {
        self.platz.karte.offen = false;
        if self.platz.belege.aktiv {
            self.platz.belege.zu(&mut self.platz.blatt);
        } else {
            let modell = self.sichtbar().clone();
            self.platz.belege.anzeigen(&mut self.platz.blatt, &modell);
            if self.platz.panel != Panel::Zu {
                self.platz.panel = Panel::Zu;
            }
        }
    }
    fn eigenschaften(&mut self, ui: &mut Ui, m: &mut Modell, edit: bool, c: &Context) {
        if self.auswahlbereich(ui, m, edit) {
            return;
        }
        let b = &mut self.platz.blatt;
        if b.sonne() {
            self.platz.sonne.zeigen(ui, m, b, edit);
            if b.wand.is_none() {
                return;
            }
        }
        let einheit = if m.einheit == "m" { "m" } else { "rel." };
        let level = b.ebene.min(m.ebenen.len() - 1);
        if (b.wand.is_none() || self.platz.staffel.aktiv())
            && self.platz.staffel.zeigen(ui, m, b, edit)
        {
            return;
        }
        if b.wand.is_none() {
            gruppe(ui, "PROJEKT");
            alternativen::ablage(ui, m, b, edit);
            if b.wand.is_some() {
                return;
            }
            ui.add_enabled_ui(edit, |ui| {
                namefeld(ui, "Projekt", &mut m.name);
                if !m.staffeln.is_empty() || !m.hauptteil.is_empty() {
                    namefeld(ui, "Name des Bezugsteils", &mut m.hauptteil);
                }
                let alt = m.adresse.clone();
                namefeld(ui, "Straße Hausnummer, Ort", &mut m.adresse);
                if !m.adresse.is_empty()
                    && ui.small_button("Adresse und Kartenbezug lösen").clicked()
                {
                    m.adresse.clear();
                }
                if m.adresse != alt {
                    m.ort = None;
                    m.lage = None;
                    m.sonne = None;
                    b.zeit_setzen(None);
                    self.platz.sonne = Default::default();
                    self.platz.agent.adresse_zuruecksetzen();
                }
                ui.label(txt(crate::ki::anzeigen(&m.herkunft)));
                ui.label(txt(format!(
                    "{} · {}",
                    if m.ebenen.len() == 1 {
                        "1 Ebene".into()
                    } else {
                        format!("{} Ebenen", m.ebenen.len())
                    },
                    bauteilzahl(
                        m.waende.len(),
                        m.waende.iter().map(|w| w.oeffnungen.len()).sum()
                    )
                )));
                gruppe(ui, &format!("GESCHOSS · {einheit}"));
                let e = &mut m.ebenen[level];
                let vorher_z = e.z;
                ui.push_id(level, |ui| {
                    namefeld(ui, "Ebene", &mut e.name);
                    Grid::new("ebene")
                        .num_columns(2)
                        .spacing(vec2(12., 6.))
                        .show(ui, |ui| {
                            feld(ui, "OK Fußboden", &mut e.z);
                            feld(ui, "Lichte Höhe", &mut e.hoehe);
                        });
                    if !e.quelle.is_empty() {
                        ui.label(txt(&e.quelle));
                    }
                });
                if vorher_z != e.z {
                    m.teilplatten_nachfuehren();
                }
                formen::eingabe(ui, m, level, self.platz.zeige_treppe.take());
                ausbau::inhalt(ui, m, b);
                if m.ebenen.len() > 1
                    && m.staffeln.is_empty()
                    && !m.waende.iter().any(|w| w.ebene == level)
                    && !m.bildbezuege.iter().any(|t| t.ebene == level)
                    && !m
                        .treppen
                        .iter()
                        .any(|t| t.ebene == level || t.ebene + 1 == level)
                    && !m.teilgeschosse.iter().any(|t| t.ebene == level)
                    && !m
                        .ausbau
                        .as_ref()
                        .is_some_and(|a| a.details.iter().any(|d| d.ebene == Some(level)))
                    && !m.raeume.iter().any(|w| w.ebene == level)
                    && !m.flaechen.iter().any(|w| w.ebene == level)
                    && ui.button("Leeres Geschoss entfernen").clicked()
                {
                    m.ebenen.remove(level);
                    if let Some(a) = &mut m.ausbau {
                        for k in a.details.iter_mut().filter_map(|d| d.ebene.as_mut()) {
                            if *k > level {
                                *k -= 1;
                            }
                        }
                    }
                    for t in &mut m.bildbezuege {
                        if t.ebene > level {
                            t.ebene -= 1;
                        }
                    }
                    for t in &mut m.treppen {
                        if t.ebene > level {
                            t.ebene -= 1;
                        }
                    }
                    for t in &mut m.teilgeschosse {
                        if t.ebene > level {
                            t.ebene -= 1;
                        }
                    }
                    for w in &mut m.raeume {
                        if w.ebene > level {
                            w.ebene -= 1;
                        }
                    }
                    for w in &mut m.flaechen {
                        if w.ebene > level {
                            w.ebene -= 1;
                        }
                    }
                    for w in &mut m.waende {
                        if w.ebene > level {
                            w.ebene -= 1;
                        }
                    }
                    b.ebene(level.saturating_sub(1));
                }
                if b.werkzeug == Werkzeug::Wand {
                    gruppe(ui, "NEUE WÄNDE");
                    Grid::new("folge").show(ui, |ui| {
                        feld(ui, "Dicke", &mut b.dicke);
                        feld(ui, "Höhe", &mut b.hoehe);
                    });
                }
            });
            if edit {
                self.plan_menue(ui);
                self.kalibrieren(ui, m);
            } else if primary(ui, "Neues Aufmaß").clicked() {
                self.anfordern(Aktion::Neu, c);
            }
            if !m.hinweise.is_empty() {
                ui.collapsing(
                    format!("{} Hinweise zu Herkunft und Prüfung", m.hinweise.len()),
                    |ui| {
                        for s in &m.hinweise {
                            ui.label(txt(s));
                        }
                    },
                );
            }
            if !m.quellen.is_empty() {
                ui.collapsing("Quellen", |ui| {
                    for q in &m.quellen {
                        ui.label(txt(q));
                    }
                });
            }
            return;
        }
        let k = b.wand.unwrap();
        if b.loch.is_none() {
            self.platz.balkon.zeigen(ui, m, k, edit);
            match self.platz.luecken.zeigen(ui, m, k, edit, b) {
                sichtluecken::Aktion::Bild(n) => {
                    self.platz.belege.start(b, m, n, false);
                    self.platz.panel = Panel::Zu;
                    return;
                }
                sichtluecken::Aktion::Frage(t) => {
                    self.platz.lokal = false;
                    let a = &mut self.platz.agent;
                    if !a.text.trim().is_empty() {
                        a.text.push_str("\n\n")
                    }
                    a.text.push_str(&t);
                    a.fokus = true;
                    self.platz.panel = Panel::Agent;
                    return;
                }
                sichtluecken::Aktion::Keine => {}
            }
            if b.prueffarben() {
                return;
            }
        }
        wandfugen::zeigen(ui, m, b, edit, Some(k));
        if b.wand != Some(k) {
            return;
        }
        if let Some(felder) = m.fortsetzungen().unwrap_or_default().get(&k) {
            for f in felder {
                let host = &m.waende[f.wand];
                let o = &host.oeffnungen[f.loch];
                if ui
                    .button(format!("↓ {} · {} aus {}", o.id, o.art, host.id))
                    .on_hover_text(
                        "Die durchgehende Öffnung im darunterliegenden Geschoss bearbeiten.",
                    )
                    .clicked()
                {
                    b.ebene(host.ebene);
                    b.wahl(Some(f.wand), Some(f.loch));
                    return;
                }
            }
        }
        if let Some(w) = m.waende.get(k) {
            if let Some(z) = m.wandfuss(w) {
                ui.label(
                    bold(
                        format!(
                            "{} · Fuß {z:+.3} {einheit}",
                            if w.staffel.is_empty() {
                                "Hauptebene"
                            } else {
                                &w.staffel
                            }
                        ),
                        13.,
                    )
                    .color(TEAL),
                );
                if let Some((a, h)) = b
                    .loch
                    .and_then(|i| w.oeffnungen.get(i))
                    .and_then(|o| o.bruestung.zip(o.hoehe))
                {
                    ui.label(txt(format!(
                        "Unterkante {:+.3} · Sturz {:+.3} {einheit}",
                        z + a,
                        z + a + h
                    )));
                }
            }
        }
        if let Some(o) = m.waende.get(k).and_then(|w| w.oeffnungen.get(b.loch?)) {
            use crate::atelier::raum::{dachvergleich, relief};
            if matches!(o.art.as_str(), "Tür" | "Tor" | "Öffnung") && relief::Umgebung::vorhanden(m)
            {
                ui.collapsing("Schwelle und Gelände", |ui| {
                    let h = m
                        .lage
                        .as_ref()
                        .and_then(|l| dachvergleich::berechnen(m, l).ok())
                        .map(|r| r.versatz_m);
                    let Some(v) = relief::zugang::berechnen(m, h, Some(&o.id))
                        .filter(|g| !g.eintraege.is_empty())
                    else {
                        ui.label(txt(
                            "Keine freien Geländepunkte. Schwelle, Höhenbezug und Raster prüfen.",
                        ));
                        return;
                    };
                    ui.label(txt(format!(
                        "{} · Raster {:.2} m",
                        v.stand, v.rasterweite_m
                    )));
                    if !v.fest {
                        ui.label(
                            txt(if v.abzug_m.is_some() {
                                "Bezug über die Dachform. Kein Nivellement."
                            } else {
                                "Bezug zum Modell offen. Lage und Höhenbezug prüfen."
                            })
                            .color(WARNUNG),
                        );
                    }
                    for a in v.eintraege {
                        ui.label(txt(format!("Ab Wandachse · Seite {:+}", a.seite)));
                        Grid::new(("profil", &o.id, a.seite))
                            .spacing(vec2(9., 3.))
                            .show(ui, |ui| {
                                for l in [
                                    "Abstand",
                                    if v.abzug_m.is_some() {
                                        "Gelände Z"
                                    } else {
                                        "DGM"
                                    },
                                    "Schwelle − Z",
                                ] {
                                    ui.label(txt(l));
                                }
                                ui.end_row();
                                for p in a.punkte {
                                    ui.label(txt(format!("{:.0} m", p.abstand_m)));
                                    ui.label(txt(format!(
                                        "{:+.2} m",
                                        p.modell_z.unwrap_or(p.dgm_m)
                                    )));
                                    ui.label(txt(p
                                        .differenz_m
                                        .map_or("offen".into(), |z| format!("{z:+.2} m"))));
                                    ui.end_row();
                                }
                            });
                    }
                    ui.label(txt(
                        "Positiv heißt über dem Gelände. Stufen und Pflaster örtlich prüfen.",
                    ))
                    .on_hover_text(v.hinweis);
                });
            }
        }
        if let Some(j) = b.loch {
            let mut start = None;
            let aktiv = self.platz.fenster.zeigen(ui, m, b, k, j, edit, &mut start);
            if let Some(n) = start {
                self.platz.belege.start(b, m, n, false);
                self.platz.panel = Panel::Zu;
                return;
            }
            if aktiv {
                return;
            }
            if self.platz.zuordnung.zeigen(ui, m, b, k, j, edit) {
                return;
            }
            if edit && alternativen::vorschlag(ui, m, b, k, j) {
                return;
            }
        }
    }
    fn kalibrieren(&mut self, ui: &mut Ui, m: &mut Modell) {
        let b = &mut self.platz.blatt;
        ui.collapsing("Maßstab aus Strecke",|ui|{
        if let Some((a,z))=b.mass{
            let d=crate::atelier::dist(a,z);
            ui.label(txt(format!("Zeichnung · {:.4} {}",d,m.einheit)));
            Grid::new("mass").show(ui,|ui|feld(ui,"Gemessen · m",&mut self.platz.messwert));
            ui.label(txt("Beleg der Messung"));
            ui.text_edit_singleline(&mut self.platz.beleg);
            if let Some(x)=self.platz.messwert.filter(|x|*x>0.){
                ui.label(txt(format!("Alle Achsen, Dicken und Höhen mit {:.5} multiplizieren.",x/d)));
                if ui.add_enabled(!self.platz.beleg.trim().is_empty()&&!m.waende.iter().any(|w|w.fixiert),Button::new("Gesamtmodell skalieren")).clicked(){
                    m.skalieren(x/d,&format!("{} · {:?} bis {:?} auf {:.5} m",self.platz.beleg,a,z,x));
                    b.ebene(b.ebene);self.platz.messwert=None;self.platz.beleg.clear();
                }
            }
        }else{ui.label(txt("Mit M zwei nachweisbare Punkte messen. Fixierte Wände vor einer Skalierung lösen."));}
    });
    }
    #[cfg(windows)]
    fn raumausgabe(&mut self, glb: bool) {
        let ext = if glb { "glb" } else { "png" };
        if let Some(p) = rfd::FileDialog::new()
            .set_title("Darstellung · neue Datei anlegen")
            .add_filter("Modellansicht", &[ext])
            .set_file_name(format!("Studie.{ext}"))
            .save_file()
        {
            match crate::atelier::raum::ausgabe::speichern(
                self.sichtbar(),
                &p,
                &self.platz.blatt,
                glb,
            ) {
                Ok(s) => self.melden(s, false),
                Err(e) => self.melden(e, true),
            }
        }
    }
    pub(crate) fn vergleichen(&mut self, rechts: Modell) {
        if let Some(m) = &self.stand.modell {
            self.platz.rundgang = None;
            self.platz.neben = Some(gegenueber::Vergleich::new(
                m,
                rechts,
                self.platz.blatt.sicht == Sicht::Hoehen,
            ));
            self.ansicht.liste = false;
            self.weg(Seite::Modell);
        }
    }
    pub(crate) fn bildpaar(&mut self, n: usize, kartendetail: bool) -> bool {
        let (Some(v), Some(m)) = (self.platz.neben.as_mut(), self.stand.modell.as_ref()) else {
            return false;
        };
        let Some(b) = &mut v.bilder else {
            return false;
        };
        b.oeffnen(m, n, kartendetail) && (!kartendetail || b.hat_standort(m, &v.rechts))
    }
    pub(super) fn cad(&mut self, c: &Context) {
        self.synchronisieren();
        if self.begehung_flaeche(c) {
            return;
        }
        if let (Some(v), Some(m)) = (&mut self.platz.neben, &self.stand.modell) {
            let mut links = m.clone();
            let zu = CentralPanel::default()
                .frame(Frame::new().fill(WHITE).inner_margin(10))
                .show(c, |ui| {
                    if let Some((t, true)) = &self.hinweis {
                        ui.label(txt(t).color(RED));
                    }
                    v.zeigen(ui, &mut links, self.dateiname.as_deref())
                })
                .inner;
            if &links != m {
                if self.platz.agent.vorschau(m).is_some() || self.messplatz.offen() {
                    self.melden(
                        "Vor der Zuordnung erst die laufende Vorschau oder Messung abschließen.",
                        true,
                    );
                } else if let Err(f) = links
                    .pruefen()
                    .and_then(|_| links.schutz_oben(m))
                    .and_then(|_| crate::atelier::zeichnung::massfolgen(m, &links))
                {
                    self.melden(f, true);
                } else {
                    let alt = self.stand.clone();
                    self.stand.modell = Some(links);
                    self.stand.vorschlag = None;
                    self.merke(alt, "Modellvergleich · Zuordnung und Entscheidung");
                    self.platz.neben = None;
                    self.platz.rundgang = None;
                    self.transfer.aktualisieren();
                    self.melden("Änderung aus dem Vergleich eingetragen. Das Vergleichsmodell bleibt unverändert.",false);
                }
                return;
            }
            if zu {
                self.platz.neben = None;
                self.platz.rundgang = None;
            }
            return;
        }
        if !c.wants_keyboard_input()
            && self.einrichtung.is_none()
            && !self.suche.offen
            && self.bestaetigung.is_none()
            && self.auftrag.is_none()
            && self.pfad.is_none()
        {
            for w in Werkzeug::ALLE {
                if c.input_mut(|i| i.consume_key(Modifiers::NONE, w.key())) {
                    self.werkzeug(w);
                }
            }
            if c.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Home)) {
                self.platz.blatt.fit();
            }
        }
        let breit = c.available_rect().width();
        let palette = breit >= 820.;
        if palette {
            let wide = breit >= 1130.;
            SidePanel::left("palette")
                .resizable(false)
                .exact_width(if wide { 184. } else { 57. })
                .frame(weiss(6))
                .show(c, |ui| {
                    ui.add_space(10.);
                    ScrollArea::vertical()
                        .id_salt("werkzeuge")
                        .show(ui, |ui| self.palette(ui, wide));
                });
        }
        self.werkleiste(c, breit >= 1130.);
        self.synchronisieren();
        let edit =
            self.stand.modell.is_some() && self.platz.agent.vorschau(self.modell()).is_none();
        let mut m = self.modell().clone();
        let before = self.stand.clone();
        if self.platz.panel != Panel::Zu {
            let width = (c.screen_rect().width() * 0.32).clamp(298., 340.);
            SidePanel::right("kontext")
                .exact_width(width)
                .resizable(false)
                .frame(weiss(15))
                .show(c, |ui| {
                    kompakt(ui);
                    let agent = self.platz.panel == Panel::Agent;
                    ui.add_space(12.);
                    ui.horizontal(|ui| {
                        if agent {
                            let (a, _) = ui.allocate_exact_size(vec2(22., 24.), Sense::hover());
                            funke(ui.painter(), a.center(), 9., TEAL);
                        }
                        ui.label(title(if agent { "Agent" } else { "Eigenschaften" }, 18.));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.button("×").on_hover_text("Schließen · Esc").clicked() {
                                self.platz.panel = Panel::Zu;
                            }
                            if agent {
                                ui.menu_button("…", |ui| {
                                    ui.selectable_value(
                                        &mut self.platz.lokal,
                                        false,
                                        self.ki.name(),
                                    );
                                    ui.selectable_value(
                                        &mut self.platz.lokal,
                                        true,
                                        "Lokaler Messassistent",
                                    );
                                    ui.separator();
                                    if ui.button("KI einrichten …").clicked() {
                                        self.ki_oeffnen = true;
                                        ui.close_menu();
                                    }
                                });
                            }
                        });
                    });
                    if agent && !self.platz.lokal {
                        self.agent_panel(ui, &m, c);
                    } else {
                        ScrollArea::vertical()
                            .id_salt((
                                "fachkontext",
                                self.platz.kontext.tab,
                                agent,
                                self.platz.blatt.wand,
                                self.platz.blatt.loch,
                            ))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                if agent {
                                    self.seitenleiste(ui);
                                } else {
                                    if let Some(mut v) = self.platz.agent.vorschau(&m).cloned() {
                                        ui.label(
                                            txt("Vorschau · Änderungen im Agenten bestätigen.")
                                                .color(TEAL),
                                        );
                                        self.eigenschaften(ui, &mut v, false, c);
                                    } else {
                                        self.eigenschaften(ui, &mut m, edit, c);
                                    }
                                }
                            });
                    }
                });
        }
        let mut ansicht = self.platz.agent.vorschau(self.modell()).cloned();
        let hoehenmodus = ansicht.is_none()
            && self.platz.panel == Panel::Eigenschaften
            && self.platz.staffel.ausgang(&m);
        self.platz.blatt.ecken = hoehenmodus;
        if hoehenmodus {
            ansicht = self.platz.staffel.vorschau.clone();
        }
        let fenstermodus = ansicht.is_none()
            && self.platz.panel == Panel::Eigenschaften
            && self.platz.fenster.aktiv(&m, &self.platz.blatt);
        if fenstermodus {
            ansicht = self.platz.fenster.vorschau.clone();
        }
        if self.platz.fenster.in_bearbeitung() && !self.platz.fenster.aktiv(&m, &self.platz.blatt) {
            self.platz.fenster.abbrechen();
        }
        let preview = ansicht.is_some();
        CentralPanel::default()
            .frame(Frame::new().fill(PAPER))
            .show(c, |ui| {
                if let Some((text, err)) = self.hinweis.clone() {
                    ui.horizontal(|ui| {
                        if ui.button("×").clicked() {
                            self.hinweis = None;
                        }
                        ui.add(
                            Label::new(txt(&text).color(if err { RED } else { GUT })).truncate(),
                        )
                        .on_hover_text(text);
                    });
                }
                if preview {
                    ui.label(
                        txt(if fenstermodus{"Öffnung · Vorschau · Teilung und Unterkanten in den Eigenschaften prüfen"}else if hoehenmodus{"Höhenversatz · Vorschau · In den Eigenschaften übernehmen oder abbrechen"}else{"KI-Agent · Vorschau · Änderungen noch nicht übernommen"}).color(TEAL),
                    );
                }
                let b = &mut self.platz.blatt;
                if self.platz.karte.offen {
                    ScrollArea::vertical()
                        .id_salt("kartendienst")
                        .show(ui, |ui| {
                            self.platz.karte.zeigen(
                                ui,
                                ansicht.as_mut().unwrap_or(&mut m),
                                b,
                                edit && !preview,
                            );
                        });
                } else if b.sicht == Sicht::Raum && !b.fachansicht && !b.teilen
                    && !self.platz.belege.aktiv && self.stand.modell.is_some()
                    && ansicht.as_ref().unwrap_or(&m).einheit == "m" {
                    crate::atelier::raum::gemeinsam::Aufmass::zeigen(ui, b, ansicht.as_ref().unwrap_or(&m));
                } else {
                    self.platz.belege.flaeche(
                        ui,
                        b,
                        ansicht.as_mut().unwrap_or(&mut m),
                        edit && !preview && !fenstermodus && !hoehenmodus,
                        self.dateiname.as_deref(),
                    );
                }
                if std::mem::take(&mut b.agent) {
                    self.platz.panel = Panel::Agent;
                    self.platz.lokal = false;
                    self.platz.agent.fokus = true;
                }
                if std::mem::take(&mut b.eigenschaften) {
                    self.platz.panel = Panel::Eigenschaften;
                }
            });
        if edit && self.stand == before && Some(&m) != before.modell.as_ref() {
            if let Err(e) = m
                .pruefen()
                .and_then(|_| m.schutz_oben(self.modell()))
                .and_then(|_| crate::atelier::zeichnung::massfolgen(self.modell(), &m))
            {
                self.melden(e, true);
            } else {
                let neues_bildmass =
                    m.messbuch.bildmasse.len() > self.modell().messbuch.bildmasse.len();
                self.stand.modell = Some(m);
                self.transfer.aktualisieren();
                self.merke(
                    before,
                    if neues_bildmass {
                        "Bildmaß eintragen"
                    } else {
                        "Zeichnung bearbeiten"
                    },
                );
                self.hinweis = None;
            }
        }
        if let Some(z) = self.platz.belege.messziel.take() {
            self.platz.belege.zu(&mut self.platz.blatt);
            self.messen(z);
        }
        if let Some(text) = c.data_mut(|d| d.remove_temp::<String>(Id::new("falsche_zahl"))) {
            self.melden(text, true);
        }
    }
    pub fn original(&mut self, n: usize, transparent: bool) {
        let m = self.sichtbar().clone();
        self.platz
            .belege
            .start(&mut self.platz.blatt, &m, n, transparent);
    }
    pub fn lage_zeigen(&mut self, dach: bool, osm: bool) {
        let m = self.sichtbar().clone();
        if m.ort.is_some() {
            self.platz.karte.wechseln(&m);
            self.platz.karte.raster = !dach;
            self.platz.karte.dach = dach;
            self.platz.karte.osm = osm;
        }
    }
    pub fn fachansicht(&mut self) {
        self.platz.blatt.fachansicht = true;
    }
    pub fn fensterpruefung(&mut self, an: bool) {
        self.platz.karte_schliessen();
        if self.platz.belege.aktiv {
            self.platz.belege.zu(&mut self.platz.blatt);
        }
        self.platz.blatt.prueffarben_setzen(an);
        if an {
            self.platz.panel = Panel::Eigenschaften;
            self.platz.fensterfilter.clear();
        }
    }
    pub fn schatten_zeigen(
        &mut self,
        st: Option<crate::atelier::sonne::Studie>,
        fokus: bool,
        panel: bool,
    ) {
        self.platz.karte_schliessen();
        if self.platz.belege.aktiv {
            self.platz.belege.zu(&mut self.platz.blatt);
        }
        self.platz.blatt.schatten(fokus);
        if st.is_some() {
            self.platz.blatt.zeit_setzen(st);
        }
        if panel {
            self.platz.panel = Panel::Eigenschaften;
        }
    }
    pub fn umfeld_einpassen(&mut self) {
        self.platz.blatt.umfeld_einpassen();
    }
    pub fn relief_zeigen(&mut self, oberflaeche: bool) {
        self.platz.karte.offen = false;
        self.platz.blatt.relief(oberflaeche);
    }
    pub fn perspektive_zeigen(&mut self) {
        self.platz.blatt.perspektive();
    }
    pub fn aufriss_zeigen(&mut self, teil: Option<String>, winkel: Option<f32>) {
        let b = &mut self.platz.blatt;
        b.teil = teil;
        b.drehung = winkel.unwrap_or(0.).to_radians();
        b.fit();
    }
    pub fn pruefblick_zeigen(&mut self, strahl: bool) {
        use crate::atelier::raum::Blick;
        if let Some(m) = &self.stand.modell {
            self.platz.blatt.ausschnitt_setzen(
                m,
                if strahl {
                    Blick::Strahl(None)
                } else {
                    Blick::Bauteil
                },
            );
        }
    }
    pub fn bauteil_zeigen(&mut self, index: usize, loch: Option<usize>, panel: bool) {
        let Some(w) = self.stand.modell.as_ref().and_then(|m| m.waende.get(index)) else {
            return;
        };
        self.platz.blatt.ebene(w.ebene);
        self.platz.blatt.wahl(Some(index), loch);
        if panel {
            self.platz.panel = Panel::Eigenschaften;
        }
        self.synchronisieren();
    }
    pub fn startansicht(
        &mut self,
        stand: Option<Stand>,
        sicht: Sicht,
        ebene: Option<usize>,
        panel: bool,
    ) {
        if let Some(s) = stand {
            self.gesichert = s.clone();
            self.stand = s;
        }
        self.platz.blatt.sicht = sicht;
        if let Some(m) = &self.stand.modell {
            if let Some([a, e]) = m.ausbau.as_ref().and_then(|a| a.blick) {
                self.platz.blatt.drehung = (a as f32).to_radians();
                self.platz.blatt.blick = (e as f32).to_radians().clamp(0.03, 1.55);
            }
        }
        if sicht == Sicht::Hoehen {
            self.platz.blatt.drehung = 0.;
        }
        if let Some(k) = ebene.or_else(|| {
            self.stand
                .modell
                .as_ref()?
                .ebenen
                .iter()
                .position(|e| e.z == Some(0.))
        }) {
            self.platz.blatt.ebene(k);
        }
        if !panel {
            self.platz.panel = Panel::Zu;
        }
        self.synchronisieren();
    }
}
fn namefeld(ui: &mut Ui, t: &str, s: &mut String) {
    ui.label(txt(t));
    let id = ui.id().with(t);
    let mut val = ui
        .data_mut(|d| d.get_temp::<String>(id))
        .unwrap_or_else(|| s.clone());
    let r = ui.add(
        TextEdit::singleline(&mut val)
            .char_limit(180)
            .desired_width(ui.available_width())
            .id(id),
    );
    if r.has_focus() {
        ui.data_mut(|d| d.insert_temp(id, val.clone()));
    }
    if r.lost_focus() {
        if !val.trim().is_empty() {
            *s = val.trim().into();
        }
        ui.data_mut(|d| d.remove::<String>(id));
    }
}
fn beleg(ui: &mut Ui, s: &mut String, offen: &mut Vec<String>) {
    namefeld(ui, "Quelle oder Messbeleg", s);
    if !offen.is_empty() {
        gruppe(ui, "ZU PRÜFEN");
        for a in offen.iter() {
            ui.label(txt(a).color(WARNUNG));
        }
    }
}
