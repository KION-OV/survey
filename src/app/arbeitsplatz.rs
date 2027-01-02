//! Gemeinsame Bedienlogik von Zeichenfläche, Projektbrowser und Agent.
mod alternativen;
mod ansichten;
mod ausbau;
mod balkon;
mod begehung;
mod bestand;
mod fenster;
mod formen;
pub(super) mod gegenueber;
mod karte;
mod kontrolle;
mod leiste;
mod navigation;
mod pruefstand;
mod sichtluecken;
mod sonne;
mod staffel;
mod tafel;
mod uebergabe;
mod wandfugen;
mod zuordnung;
mod zweitfenster;
use super::*;
use crate::atelier::{
    zeichnung::{Blatt, Sicht, Werkzeug},
    Ebene, Modell,
};

#[derive(Clone, Copy, PartialEq, Default)]
pub(super) enum Panel {
    Zu,
    #[default]
    Eigenschaften,
    Agent,
}
pub(super) struct Platz {
    pub(super) blatt: Blatt,
    nav: navigation::Navigation,
    bilanz: Option<pruefstand::Uebersicht>,
    schnitt: Blatt,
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
    plan_programm: Option<std::path::PathBuf>,
    plan_optik: bool,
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
            panel: Panel::Eigenschaften,
            nav: Default::default(),
            bilanz: None,
            schnitt: Blatt::default(),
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
            plan_optik: false,
            plan_ohne_umgebung: false,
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
pub(super) fn kompakt(ui: &mut Ui) {
    ui.spacing_mut().interact_size.y = 26.;
    ui.spacing_mut().item_spacing = vec2(4., 4.);
    ui.spacing_mut().button_padding = vec2(7., 4.);
}
fn feld(ui: &mut Ui, label: &str, v: &mut Option<f64>) {
    wertfeld(ui, label, v, false);
}
fn wertfeld(ui: &mut Ui, label: &str, v: &mut Option<f64>, metrisch: bool) {
    let id = ui.id().with(label);
    ui.label(txt(label));
    let orig = v
        .map(|v| {
            format!("{v:.5}")
                .trim_end_matches('0')
                .trim_end_matches('.')
                .replace('.', crate::sprache::dezimal())
        })
        .unwrap_or_default();
    let mut text = ui
        .memory(|m| m.had_focus_last_frame(id) || m.has_focus(id))
        .then(|| ui.data_mut(|d| d.get_temp::<String>(id)))
        .flatten()
        .unwrap_or(orig.clone());
    let gueltig = |s: &str| {
        let wert = if metrisch && !s.trim().is_empty() {
            crate::atelier::zeichnung::mass_eingabe(s, "m").map(Some)
        } else {
            super::pruefung::wert(s, label)
        };
        wert.ok().filter(|n| n.is_none_or(|x| x.abs() < 100000.))
    };
    let farbe = if gueltig(&text).is_none() { RED } else { INK };
    let abbruch = ui.input(|i| i.key_pressed(Key::Escape));
    let r = ui
        .add(
            TextEdit::singleline(&mut text)
                .id(id)
                .text_color(farbe)
                .hint_text(crate::sprache::t("offen"))
                .font(sem(13.))
                .horizontal_align(Align::Center)
                .desired_width(113.)
                .char_limit(16),
        )
        .on_hover_text(if metrisch {
            crate::sprache::t("m, cm oder mm · Eingabe übernimmt · Esc verwirft")
        } else {
            crate::sprache::t("Eingabe übernimmt · Esc verwirft die Änderung")
        });
    #[cfg(test)]
    ui.ctx().data_mut(|d| {
        d.insert_temp(
            Id::new(("Zahlfeld", label)),
            r.rect.intersect(ui.clip_rect()),
        )
    });
    if r.has_focus() {
        ui.data_mut(|d| d.insert_temp(id, text.clone()));
    }
    if r.lost_focus() {
        // Fokussieren und Weitergehen darf ein präziseres Bestandsmaß
        // niemals auf die gerundete Bildschirmdarstellung verkürzen.
        if !abbruch && text != orig {
            if let Some(neu) = gueltig(&text) {
                *v = neu;
            } else {
                ui.ctx().data_mut(|d| {
                    d.insert_temp(
                        Id::new("falsche_zahl"),
                        format!(
                            "{label} · Dezimalzahl prüfen. Der bisherige Wert bleibt erhalten."
                        ),
                    )
                });
            }
        }
        ui.data_mut(|d| d.remove::<String>(id));
    }
    ui.end_row();
}
fn zahlfeld(ui: &mut Ui, name: &str, v: &mut f64) {
    pflichtwert(ui, name, v, false);
}
fn pflichtwert(ui: &mut Ui, name: &str, v: &mut f64, metrisch: bool) {
    let mut opt = Some(*v);
    wertfeld(ui, name, &mut opt, metrisch);
    if let Some(x) = opt {
        *v = x
    } else {
        ui.ctx().data_mut(|d| {
            d.insert_temp(
                Id::new("falsche_zahl"),
                format!("{name} · Dieses Maß wird benötigt. Der bisherige Wert bleibt erhalten."),
            )
        });
    }
}
fn gruppe(ui: &mut Ui, t: &str) {
    ui.add_space(6.);
    let label = t
        .split(" · ")
        .map(crate::sprache::t)
        .collect::<Vec<_>>()
        .join(" · ");
    let r = ui.label(RichText::new(label).font(sem(11.5)).color(SUB));
    let x = r.rect.right() + 6.;
    if x < ui.max_rect().right() {
        ui.painter().hline(
            x..=ui.max_rect().right(),
            r.rect.center().y,
            Stroke::new(1_f32, EDGE),
        );
    }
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
    .on_hover_text(crate::sprache::t(hilfe));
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
pub(super) fn taste(ui: &mut Ui, t: &str, an: bool) -> bool {
    let ink = if an { TEAL } else { INK };
    let text = ui
        .painter()
        .layout_no_wrap(crate::sprache::t(t).to_owned(), sem(13.), ink);
    let icon = if matches!(t, "Agent" | "3D" | "Grundriss") {
        21.
    } else {
        0.
    };
    let (a, r) = ui.allocate_exact_size(vec2(text.size().x + 18. + icon, 30.), Sense::click());
    let r = access(r, crate::sprache::t(t), Some(an));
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
    if r.has_focus() {
        ui.painter()
            .rect_stroke(r.rect, 6, Stroke::new(1.5_f32, TEAL), StrokeKind::Inside);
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
    Element(String),
    Bestand(crate::atelier::zeichnung::Bestandsteil),
    Bereich(Seite),
    Baum,
    Tafel(bool),
    Drei,
    Teilen,
    Zurueck,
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
        if self.menu == Menu::Auto && b >= 960. {
            Menu::Symbole
        } else {
            self.menu.actual(b, false)
        }
    }
    fn detail_allein(&self) -> bool {
        self.platz.nav.eine_leiste && self.ordnung.detail && !self.ordnung.frei[1]
    }
    fn panel_zeigen(&mut self, p: Panel) {
        if self.detail_allein() {
            self.ordnung.detail = false;
        }
        self.platz.panel = p;
    }
    fn umschalten(&mut self, p: Panel) {
        let aus = !self.detail_allein() && p == self.platz.panel;
        self.panel_zeigen(if aus { Panel::Zu } else { p });
    }
    pub(super) fn agent_oeffnen(&mut self) {
        if self.seite == Seite::Start {
            self.weg(Seite::Modell);
            self.platz.panel = Panel::Zu;
        }
        self.platz.neben = None;
        self.platz.rundgang = None;
        if self.seite == Seite::Modell {
            self.umschalten(Panel::Agent);
            self.platz.agent.fokus = self.platz.panel == Panel::Agent;
        } else {
            self.fachseite_umschalten(Panel::Agent);
        }
    }
    pub(super) fn bildablage(&mut self, dateien: &[PathBuf]) -> bool {
        if self.seite != Seite::Modell
            || self.stand.modell.is_none()
            || dateien.iter().any(|p| {
                !crate::atelier::agentenlauf::video(p)
                    && !p.extension().and_then(|v| v.to_str()).is_some_and(|s| {
                        matches!(
                            s.to_ascii_lowercase().as_str(),
                            "jpg" | "jpeg" | "png" | "heic" | "heif"
                        )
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
                crate::sprache::satz!(
                    "{n} Anhänge für den KI-Agenten ausgewählt. Erst „Senden“ übermittelt sie an das gewählte Modell."
                ),
                false,
            ),
            Err(e) => self.melden(e, true),
        }
        true
    }
    pub(super) fn abbruch(&mut self, c: &Context) -> bool {
        if self.platz.nav.mobilbaum {
            self.platz.nav.mobilbaum = false;
            return true;
        }
        if self.platz.blatt.eingabe_verwerfen()
            || self.platz.blatt.geometrie_abbrechen(c)
            || self.platz.schnitt.geometrie_abbrechen(c)
        {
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
        let nur_detail = self.detail_allein();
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
        if nur_detail {
            self.ordnung.detail = false;
            return true;
        }
        if self.platz.panel != Panel::Zu {
            self.platz.panel = Panel::Zu;
            return true;
        }
        if b.wand.is_some() || b.bestandsteil().is_some() {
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
    pub(super) fn werkzeug(&mut self, w: Werkzeug) {
        if self.stand.modell.is_none() && !matches!(w, Werkzeug::Auswahl | Werkzeug::Mass) {
            self.melden(crate::sprache::t("PLAN bleibt schreibgeschützt. Für eine eigene Zeichnung unter Datei ein neues Aufmaß anlegen."),true);
            return;
        }
        if !matches!(w, Werkzeug::Auswahl | Werkzeug::Mass)
            && self.platz.agent.vorschau(self.modell()).is_some()
        {
            self.melden(
                crate::sprache::t("Zuerst den Vorschlag übernehmen oder verwerfen."),
                true,
            );
            return;
        }
        self.platz.neben = None;
        self.platz.rundgang = None;
        self.platz.karte.offen = false;
        self.weg(Seite::Modell);
        self.ansicht.liste = false;
        self.ansicht.raum = false;
        self.platz.nav.wandansicht = w == Werkzeug::Mass;
        self.platz.blatt.werkzeug(w);
    }
    fn befehlliste(&self) -> Vec<(String, Befehl)> {
        let q = self.suche.wort.trim().to_lowercase();
        let mut list: Vec<(String, Befehl)> = vec![
            ("Neues Aufmaß".into(), Befehl::Neu),
            ("Agent fragen · Strg+J".into(), Befehl::Agent(String::new())),
            (
                "KI einrichten · ChatGPT, Login, lokales Modell und Server".into(),
                Befehl::Ki,
            ),
            ("Eigenschaften".into(), Befehl::Eigenschaften),
            ("Projektbaum · Baum".into(), Befehl::Baum),
            (
                "Tabelle · Modellwerte · Strg+Alt+T".into(),
                Befehl::Tafel(false),
            ),
            ("Detail · Strg+Alt+D".into(), Befehl::Tafel(true)),
            ("Drei Ansichten".into(), Befehl::Drei),
            ("Teilen · Grundriss und Schnitt".into(), Befehl::Teilen),
            (
                "Zurück zur vorherigen Auswahl · Alt+←".into(),
                Befehl::Zurueck,
            ),
            (
                "Sonne und Schatten · Verschattung · Umgebung".into(),
                Befehl::Sonne,
            ),
        ];
        for w in Werkzeug::ALLE {
            list.push((
                format!("{} · {:?}", crate::sprache::t(w.name()), w.key()),
                Befehl::Werkzeug(w),
            ));
        }
        for (name, b) in [
            ("Grundriss", Sicht::Grundriss),
            ("3D", Sicht::Raum),
            ("Schnitt", Sicht::Schnitt),
            ("Höhen · Geschossversatz", Sicht::Hoehen),
        ] {
            list.push((name.into(), Befehl::Bild(b)));
        }
        list.retain_mut(|(label, _)| {
            let bekannt = label.to_lowercase().contains(&q);
            let name = crate::sprache::t(label);
            if name != label.as_str() {
                *label = name.to_owned();
            }
            bekannt || label.to_lowercase().contains(&q)
        });
        if self.stand.modell.is_some() {
            let m = self.sichtbar();
            if m.ort.is_some()
                && crate::sprache::satz!("Lage Karte Höhen {}", m.adresse)
                    .to_lowercase()
                    .contains(&q)
            {
                list.push((crate::sprache::satz!("Lage · {}", m.adresse), Befehl::Lage));
            }
            if let Some(letzte) = m.begehungen.len().checked_sub(1) {
                let name = crate::sprache::t("Begehung · Stiegenhäuser · Bild und Ton");
                if name.to_lowercase().contains(&q)
                    || matches!(
                        q.as_str(),
                        "audio"
                            | "treppe"
                            | "video"
                            | "sprache"
                            | "stair"
                            | "scala"
                            | "voice"
                            | "voce"
                    )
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
                            crate::sprache::satz!("Stiegenhaus · {} · Durchgang {}", s.name, i + 1),
                            Befehl::Begehung(i, n),
                        );
                    }
                }
            }
            for (k, e) in m.ebenen.iter().enumerate() {
                test(
                    &e.name,
                    crate::sprache::satz!("Geschoss · {}", e.name),
                    Befehl::Ebene(k),
                )
            }
            for w in &m.waende {
                let e = &m.ebenen[w.ebene].name;
                test(
                    &w.id,
                    crate::sprache::satz!("Wand {} · {e}", w.id),
                    Befehl::Element(w.id.clone()),
                );
                for o in &w.oeffnungen {
                    test(
                        &o.id,
                        crate::sprache::satz!(
                            "{} {} · {e} · Wand {}",
                            crate::sprache::t(&o.art),
                            o.id,
                            w.id
                        ),
                        Befehl::Element(o.id.clone()),
                    );
                }
            }
            if !q.is_empty() {
                for t in bestand::teile(m) {
                    if let Some(z) = bestand::zeile(m, t, None) {
                        test(
                            "",
                            format!("{} · {}", z.titel(), z.ebene),
                            Befehl::Bestand(t),
                        )
                    }
                }
            }
            if let Some(t) = direkt {
                list.insert(0, t);
            }
            list.extend(elemente);
        }
        let mut bereiche = Vec::new();
        for (titel, z, index) in self.treffer() {
            if let Some(i) = index {
                let id = &self.plan.teile[i].token;
                let paar = (titel, Befehl::Element(id.clone()));
                if id.eq_ignore_ascii_case(&q) {
                    list.insert(0, paar)
                } else {
                    list.push(paar)
                }
            } else {
                bereiche.push((titel, Befehl::Bereich(z)));
            }
        }
        if q.is_empty() {
            bereiche.extend(list);
            list = bereiche;
        } else {
            list.extend(bereiche);
        }
        if !q.is_empty() {
            list.push((
                format!("Agent fragen · {}", self.suche.wort),
                Befehl::Agent(self.suche.wort.clone()),
            ));
        }
        list
    }
    #[cfg(test)]
    pub(super) fn befehle(&self) -> Vec<String> {
        self.befehlliste().into_iter().map(|v| v.0).collect()
    }
    pub(super) fn suchbefehl(&mut self, ui: &mut Ui, c: &Context, sprung: bool) -> bool {
        let liste = self.befehlliste();
        let n = liste.len().max(1);
        let runter = c.input(|i| i.key_pressed(Key::ArrowDown));
        let hoch = c.input(|i| i.key_pressed(Key::ArrowUp));
        let enter = c.input(|i| i.key_pressed(Key::Enter));
        let ix = &mut self.suche.treffer;
        if runter {
            *ix = (*ix + 1) % n;
        } else if hoch {
            *ix = (*ix + n - 1) % n;
        } else {
            *ix = (*ix).min(n - 1);
        }
        let mut action = None;
        let leer = liste.len() == 1 && matches!(liste[0].1, Befehl::Agent(_));
        if leer {
            ui.label(txt("Kein passender Befehl und kein Bauteil. Eine Frage öffnet einen Entwurf im Agenten."));
        }
        ScrollArea::vertical()
            .id_salt("befehle")
            .max_height((c.screen_rect().height() - 224.).clamp(90., 464.))
            .show(ui, |ui| {
                for (i, (name, op)) in liste.into_iter().enumerate() {
                    let sel = i == *ix;
                    let r = ui
                        .add_sized(
                            [ui.available_width(), 32.],
                            Button::new(&name).selected(sel).frame(sel).truncate(),
                        )
                        .on_hover_text(&name);
                    if sel && (runter || hoch || sprung) {
                        r.scroll_to_me(None);
                    }
                    if r.clicked() || sel && enter {
                        action = Some(op);
                    }
                }
            });
        let Some(op) = action else { return false };
        if let Befehl::Bereich(z) = op {
            self.weg(z);
            return true;
        }
        if let Befehl::Element(id) = &op {
            self.objekt_zeigen(id);
            self.platz.panel = Panel::Eigenschaften;
            return true;
        }
        if matches!(op, Befehl::Ki) {
            self.ki_oeffnen = true;
            return true;
        }
        if matches!(op, Befehl::Neu) {
            self.anfordern(Aktion::Neu, c);
            return true;
        }
        self.weg(Seite::Modell);
        self.ansicht.liste = false;
        self.platz.neben = None;
        self.platz.rundgang = None;
        self.platz.karte_schliessen();
        match op {
            Befehl::Werkzeug(w) => self.werkzeug(w),
            Befehl::Bestand(t) => {
                self.markieren(&navigation::Schluessel::Teil(t));
                self.platz.panel = Panel::Eigenschaften;
            }
            Befehl::Bereich(_) | Befehl::Element(_) | Befehl::Neu | Befehl::Ki => unreachable!(),
            Befehl::Tafel(detail) => self.tafel_wechseln(detail),
            Befehl::Baum => self.baum_wechseln(c.screen_rect().width() - self.menumodus(c).width()),
            Befehl::Drei => self.mehrfachansicht(true),
            Befehl::Teilen => self.mehrfachansicht(false),
            Befehl::Zurueck => self.vorheriges_objekt(),
            Befehl::Agent(t) => {
                self.panel_zeigen(Panel::Agent);
                if !t.is_empty() {
                    self.platz.agent.text = t;
                }
                self.platz.agent.fokus = true;
                self.platz.lokal = false;
            }
            Befehl::Eigenschaften => self.panel_zeigen(Panel::Eigenschaften),
            Befehl::Bild(s) => {
                self.ansicht_waehlen(s);
            }
            Befehl::Lage => self.lage_zeigen(false, false),
            Befehl::Sonne => self.schatten_zeigen(None, false, true),
            Befehl::Begehung(i, n) => self.stiege_zeigen(i, n),
            Befehl::Ebene(ix) => self.geschoss_zeigen(ix),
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
        if self.ansicht.liste {
            ui.label(txt("PLAN-Bauteilliste · nur lesen"));
            return;
        }
        if self.ansicht.raum {
            if ui.button(crate::sprache::t("Einpassen")).clicked() {
                self.ansicht.fenster.verwerfen();
            }
            ui.label(txt("3D · PLAN · nur lesen"));
            return;
        }
        if self.planzeichnung() {
            if ui.button(crate::sprache::t("Einpassen")).clicked() {
                self.ansicht.zoom = 1.;
                self.ansicht.verschiebung = Vec2::ZERO;
            }
            if ui.button("+").clicked() {
                self.ansicht.zoom = (self.ansicht.zoom * 1.2).min(25.);
            }
            if ui.button("−").clicked() {
                self.ansicht.zoom = (self.ansicht.zoom / 1.2).max(0.35);
            }
            if let Some([x, y]) = self.ansicht.maus.filter(|_| ui.available_width() > 176.) {
                ui.label(txt(format!("X {}   Y {} m", zahl(x, 3), zahl(y, 3))));
            }
            return;
        }
        let b = &mut self.platz.blatt;
        if ui.button(crate::sprache::t("Einpassen")).clicked() {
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
                ui.menu_button(
                    crate::sprache::satz!("Raster {} cm", (b.raster * 100.).round()),
                    |ui| {
                        for x in [0., 0.01, 0.05, 0.1, 0.5, 1.] {
                            if ui
                                .selectable_value(&mut b.raster, x, format!("{} cm", x * 100.))
                                .clicked()
                            {
                                ui.close_menu()
                            }
                        }
                    },
                );
            }
            ui.toggle_value(&mut b.ortho, crate::sprache::t("Orthogonal"));
            ui.toggle_value(&mut b.fang, crate::sprache::t("Fang"));
            if let Some(xy) = b.maus {
                if ui.available_width() > 150. {
                    let unit = if self.stand.modell.as_ref().is_none_or(|m| m.einheit == "m") {
                        "m"
                    } else {
                        "rel."
                    };
                    ui.label(txt(format!(
                        "X {}   Y {} {unit}",
                        zahl(xy[0], 3),
                        zahl(xy[1], 3)
                    )));
                }
            }
        }
    }
    fn neue_ebene(&mut self) {
        if self.platz.agent.vorschau(self.modell()).is_some() {
            self.melden(
                crate::sprache::t("Zuerst den Vorschlag übernehmen oder verwerfen."),
                true,
            );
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
            if b.wand.is_some_and(|k| k >= m.waende.len())
                || b.bestandsteil()
                    .is_some_and(|t| bestand::zeile(m, t, None).is_none())
            {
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
        self.ansicht.liste = false;
        self.ansicht.raum = false;
        self.ordnung.drei = false;
        self.platz.blatt.teilen = false;
        self.platz.nav.wandansicht = false;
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
        if let Some(t) = self.platz.blatt.bestandsteil() {
            self.bestand_eigenschaften(ui, m, t, edit);
            return;
        }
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
                namefeld(ui, crate::sprache::t("Projekt"), &mut m.name);
                if !m.staffeln.is_empty() || !m.hauptteil.is_empty() {
                    namefeld(
                        ui,
                        crate::sprache::t("Name des Bezugsteils"),
                        &mut m.hauptteil,
                    );
                }
                let alt = m.adresse.clone();
                namefeld(
                    ui,
                    crate::sprache::t("Straße Hausnummer, Ort"),
                    &mut m.adresse,
                );
                if !m.adresse.is_empty()
                    && ui
                        .small_button(crate::sprache::t("Adresse und Kartenbezug lösen"))
                        .clicked()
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
                    namefeld(ui, crate::sprache::t("Ebene"), &mut e.name);
                    Grid::new("ebene")
                        .num_columns(2)
                        .spacing(vec2(12., 6.))
                        .show(ui, |ui| {
                            wertfeld(ui, "OK Fußboden", &mut e.z, m.einheit == "m");
                            wertfeld(ui, "Lichte Höhe", &mut e.hoehe, m.einheit == "m");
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
                    && ui
                        .button(crate::sprache::t("Leeres Geschoss entfernen"))
                        .clicked()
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
                        wertfeld(ui, "Dicke", &mut b.dicke, m.einheit == "m");
                        wertfeld(ui, "Höhe", &mut b.hoehe, m.einheit == "m");
                    });
                }
            });
            if edit {
                self.plan_menue(ui);
                self.kalibrieren(ui, m);
            } else if primary(ui, crate::sprache::t("Neues Aufmaß")).clicked() {
                self.anfordern(Aktion::Neu, c);
            }
            if !m.hinweise.is_empty() {
                ui.collapsing(
                    crate::sprache::satz!("{} Hinweise zu Herkunft und Prüfung", m.hinweise.len()),
                    |ui| {
                        for s in &m.hinweise {
                            ui.label(txt(s));
                        }
                    },
                );
            }
            if !m.quellen.is_empty() {
                ui.collapsing(crate::sprache::t("Quellen"), |ui| {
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
                    .button(crate::sprache::satz!(
                        "↓ {} · {} aus {}",
                        o.id,
                        crate::sprache::t(&o.art),
                        host.id
                    ))
                    .on_hover_text(crate::sprache::t(
                        "Die durchgehende Öffnung im darunterliegenden Geschoss bearbeiten.",
                    ))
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
                        crate::sprache::satz!(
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
                    ui.label(txt(crate::sprache::satz!(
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
                ui.collapsing(crate::sprache::t("Schwelle und Gelände"), |ui| {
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
                    ui.label(txt(crate::sprache::satz!(
                        "{} · Raster {:.2} m",
                        v.stand,
                        v.rasterweite_m
                    )));
                    if !v.fest {
                        ui.label(
                            txt(if v.abzug_m.is_some() {
                                crate::sprache::t("Bezug über die Dachform. Kein Nivellement.")
                            } else {
                                crate::sprache::t(
                                    "Bezug zum Modell offen. Lage und Höhenbezug prüfen.",
                                )
                            })
                            .color(WARNUNG),
                        );
                    }
                    for a in v.eintraege {
                        ui.label(txt(crate::sprache::satz!(
                            "Ab Wandachse · Seite {:+}",
                            a.seite
                        )));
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
        ui.collapsing(crate::sprache::t("Maßstab aus Strecke"),|ui|{
        if let Some((a,z))=b.mass{
            let d=crate::atelier::dist(a,z);
            ui.label(txt(crate::sprache::satz!("Zeichnung · {:.4} {}",d,m.einheit)));
            Grid::new("mass").show(ui,|ui|wertfeld(ui,"Gemessen · m",&mut self.platz.messwert,true));
            ui.label(txt("Beleg der Messung"));
            ui.text_edit_singleline(&mut self.platz.beleg);
            if let Some(x)=self.platz.messwert.filter(|x|*x>0.){
                ui.label(txt(crate::sprache::satz!("Alle Achsen, Dicken und Höhen mit {:.5} multiplizieren.",x/d)));
                if ui.add_enabled(!self.platz.beleg.trim().is_empty()&&!m.waende.iter().any(|w|w.fixiert),Button::new(crate::sprache::t("Gesamtmodell skalieren"))).clicked(){
                    m.skalieren(x/d,&format!("{} · {:?} bis {:?} auf {:.5} m",self.platz.beleg,a,z,x));
                    b.ebene(b.ebene);self.platz.messwert=None;self.platz.beleg.clear();
                }
            }
        }else{ui.label(txt("Mit M zwei nachweisbare Punkte messen. Fixierte Wände vor einer Skalierung lösen."));}
    });
    }
    fn raumausgabe(&mut self, glb: bool) {
        let ext = if glb { "glb" } else { "png" };
        if let Some(p) = rfd::FileDialog::new()
            .set_title(crate::sprache::t("Darstellung · neue Datei anlegen"))
            .add_filter(crate::sprache::t("Modellansicht"), &[ext])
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
        self.planwahl_ins_blatt();
        self.synchronisieren();
        self.auswahl_verfolgen();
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
                        crate::sprache::t("Vor der Zuordnung erst die laufende Vorschau oder Messung abschließen."),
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
                    self.melden(crate::sprache::t("Änderung aus dem Vergleich eingetragen. Das Vergleichsmodell bleibt unverändert."),false);
                }
                return;
            }
            if zu {
                self.platz.neben = None;
                self.platz.rundgang = None;
            }
            return;
        }
        self.platz.blatt.eingabe_beginnen();
        // Ohne vorherigen Eingabefokus hat egui auf Tab bereits die erste
        // Schaltfläche im Kopf fokussiert. Im Zeichenzug wechselt Tab das Maß.
        let tab = !self.eingabefokus && c.input(|i| i.key_pressed(Key::Tab));
        if (!c.wants_keyboard_input() || tab)
            && self.einrichtung.is_none()
            && !self.suche.offen
            && self.bestaetigung.is_none()
            && self.auftrag.is_none()
            && self.pfad.is_none()
            && !self.platz.nav.mobilbaum
        {
            let direkt = self
                .stand
                .modell
                .as_ref()
                .is_some_and(|m| m.einheit == "m" && self.platz.agent.vorschau(m).is_none())
                && !self.platz.belege.aktiv
                && !self.platz.karte.offen
                && !self.eingabefokus
                && self.platz.blatt.mass_tasten(c);
            if direkt && tab {
                c.memory_mut(|m| {
                    if let Some(id) = m.focused() {
                        m.surrender_focus(id);
                    }
                });
            }
            if !direkt && !c.wants_keyboard_input() {
                for w in Werkzeug::ALLE {
                    if c.input_mut(|i| i.consume_key(Modifiers::NONE, w.key())) {
                        self.werkzeug(w);
                    }
                }
            }
            if c.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Home)) {
                if self.ansicht.raum {
                    self.ansicht.fenster.verwerfen();
                }
                self.ansicht.zoom = 1.;
                self.ansicht.verschiebung = Vec2::ZERO;
                self.platz.blatt.fit();
            }
        }
        let daten = self.elemente(self.ordnung.tabelle || self.ordnung.detail);
        self.baum(c, &daten);
        self.platz.nav.eine_leiste =
            c.available_rect().width() < if self.ordnung.drei { 1080. } else { 920. };
        self.werkleiste(c, &daten);
        self.synchronisieren();
        let edit =
            self.stand.modell.is_some() && self.platz.agent.vorschau(self.modell()).is_none();
        let mut m = self.modell().clone();
        let before = self.stand.clone();
        if self.platz.panel != Panel::Zu && !self.detail_allein() {
            let reserve = if self.ordnung.detail && !self.ordnung.frei[1] {
                571.
            } else {
                312.
            };
            let max = (c.available_rect().width() - reserve)
                .clamp(259., 490.)
                .min((c.screen_rect().width() * 0.43).max(265.));
            let schmal = c.screen_rect().width() < 920.;
            let width = if schmal {
                298.
            } else {
                self.ordnung.kontextbreite
            };
            let panel = if self.ordnung.eigenschaften_links {
                SidePanel::left("kontext")
            } else {
                SidePanel::right("kontext")
            };
            let groesse = panel
                .default_width(width.clamp(250., max))
                .width_range(250.0..=max)
                .resizable(true)
                .frame(weiss(14))
                .show(c, |ui| {
                    kompakt(ui);
                    let agent = self.platz.panel == Panel::Agent;
                    ui.add_space(12.);
                    ui.horizontal(|ui| {
                        if agent {
                            let (a, _) = ui.allocate_exact_size(vec2(22., 24.), Sense::hover());
                            funke(ui.painter(), a.center(), 9., TEAL);
                        }
                        let name = if agent {
                            "Agent".to_owned()
                        } else {
                            daten
                                .iter()
                                .find(|z| self.aktives_element(z))
                                .map(|z| z.titel())
                                .unwrap_or_else(|| crate::sprache::t("Eigenschaften").into())
                        };
                        let platz = (ui.available_width() - if agent { 75. } else { 37. }).max(68.);
                        ui.allocate_ui_with_layout(
                            vec2(platz, 26.),
                            Layout::left_to_right(Align::Center),
                            |ui| {
                                ui.add(Label::new(title(&name, 17.)).truncate())
                                    .on_hover_text(name);
                            },
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui
                                .button("×")
                                .on_hover_text(crate::sprache::t("Schließen · Esc"))
                                .clicked()
                            {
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
                                        crate::sprache::t("Lokaler Messassistent"),
                                    );
                                    ui.separator();
                                    if ui.button(crate::sprache::t("KI einrichten …")).clicked() {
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
                                        if self.stand.modell.is_none() {
                                            self.plan_eigenschaften(ui, &daten);
                                        } else {
                                            self.eigenschaften(ui, &mut m, edit, c);
                                        }
                                    }
                                }
                            });
                    }
                });
            if !schmal {
                self.ordnung.kontextbreite = groesse.response.rect.width();
            }
        }
        self.detailbereich(c, &daten);
        self.pruefstand(c);
        self.tabellenbereich(c, &daten);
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
                        txt(if fenstermodus{crate::sprache::t("Öffnung · Vorschau · Teilung und Unterkanten in den Eigenschaften prüfen")}else if hoehenmodus{crate::sprache::t("Höhenversatz · Vorschau · In den Eigenschaften übernehmen oder abbrechen")}else{crate::sprache::t("KI-Agent · Vorschau · Änderungen noch nicht übernommen")}).color(TEAL),
                    );
                }
                self.modellflaeche(ui,ansicht.as_mut().unwrap_or(&mut m),edit&&!preview&&!fenstermodus&&!hoehenmodus);
                let b=&mut self.platz.blatt;
                if std::mem::take(&mut b.agent) {
                    self.platz.panel = Panel::Agent;
                    self.platz.lokal = false;
                    self.platz.agent.fokus = true;
                }
                if std::mem::take(&mut b.eigenschaften) {
                    self.panel_zeigen(Panel::Eigenschaften);
                }
            });
        if edit && self.stand == before && Some(&m) != before.modell.as_ref() {
            if let Err(e) = m
                .pruefen()
                .and_then(|_| m.schutz_oben(self.modell()))
                .and_then(|_| crate::atelier::zeichnung::massfolgen(self.modell(), &m))
            {
                self.nach_eingabe = None;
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
        self.auswahl_verfolgen();
        if let Some(z) = self.platz.belege.messziel.take() {
            self.platz.belege.zu(&mut self.platz.blatt);
            self.messen(z);
        }
        if let Some(text) = c.data_mut(|d| d.remove_temp::<String>(Id::new("falsche_zahl"))) {
            self.nach_eingabe = None;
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
        self.ordnung.drei = false;
        self.ansicht.raum = false;
        self.ansicht.liste = false;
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
        self.ordnung.drei = false;
        self.ansicht.raum = false;
        self.ansicht.liste = false;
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
            self.platz.bilanz = None;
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
        if !panel || self.ordnung.kontext_zu {
            self.platz.panel = Panel::Zu;
        }
        if sicht == Sicht::Grundriss {
            self.platz.blatt.teilen = self.ordnung.geteilt && !self.ordnung.drei;
        } else {
            self.ordnung.drei = false;
        }
        self.synchronisieren();
    }
}
fn namefeld(ui: &mut Ui, t: &str, s: &mut String) {
    ui.label(txt(t));
    let id = ui.id().with(t);
    let mut val = ui
        .memory(|m| m.had_focus_last_frame(id) || m.has_focus(id))
        .then(|| ui.data_mut(|d| d.get_temp::<String>(id)))
        .flatten()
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
        if !ui.input(|i| i.key_pressed(Key::Escape)) && !val.trim().is_empty() && val != *s {
            *s = val.trim().into();
        }
        ui.data_mut(|d| d.remove::<String>(id));
    }
}
fn beleg(ui: &mut Ui, s: &mut String, offen: &mut Vec<String>) {
    namefeld(ui, crate::sprache::t("Quelle oder Messbeleg"), s);
    if !offen.is_empty() {
        gruppe(ui, "ZU PRÜFEN");
        for a in offen.iter() {
            ui.label(txt(a).color(WARNUNG));
        }
    }
}
