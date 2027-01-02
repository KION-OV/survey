//! Kurzlebige Eingaben liegen ausschließlich im Blatt. An den Arbeitsplatz
//! geht genau beim Loslassen oder Übernehmen ein geprüftes Modell zurück.
use super::geometrie::{eingabe, zahl, Kante, Wert, Ziel};
use super::*;
mod eingabefeld;
mod raum;
#[cfg(test)]
mod tests;

#[derive(Clone, Copy)]
enum Spur {
    Ebene(f32),
    // Bildverschiebung für den Weg s auf einer Geraden im Raum:
    // v * s / (1 - tiefe * s). Im Parallelbild ist tiefe gleich null.
    Linie { v: Vec2, tiefe: f64 },
}

impl Spur {
    fn achse(v: Vec2) -> Self {
        Self::Linie { v, tiefe: 0. }
    }

    fn ziehen(
        self,
        start: Wert,
        delta: Vec2,
        b: &Blatt,
        m: &Modell,
        tasten: Modifiers,
    ) -> Result<Wert, String> {
        match (self, start) {
            (Self::Ebene(sc), Wert::Ort(p)) if sc > 0. => {
                let mut q = [
                    p[0] + f64::from(delta.x) / f64::from(sc),
                    p[1] + f64::from(delta.y) / f64::from(sc),
                ];
                let fest =
                    (b.ortho || tasten.shift).then(|| usize::from(delta.x.abs() > delta.y.abs()));
                if let Some(i) = fest {
                    q[i] = p[i];
                }
                if b.fang && !tasten.alt && delta.length_sq() > 0. {
                    let wand = b.objekt(m).ok_or("Bitte die Wand erneut wählen.")?;
                    let fang = m
                        .waende
                        .iter()
                        .filter(|w| w.ebene == wand.ebene && w.staffel == wand.staffel)
                        .flat_map(|w| [w.a, w.b])
                        .filter(|a| dist(*a, p) > 1e-6 && fest.is_none_or(|i| a[i] == p[i]))
                        .map(|a| (a, dist(a, q) * f64::from(sc)))
                        .filter(|(_, dx)| *dx < 9.)
                        .min_by(|a, b| a.1.total_cmp(&b.1));
                    if let Some((a, _)) = fang {
                        q = a;
                    } else if b.raster > 0. && m.einheit == "m" {
                        for i in 0..2 {
                            if fest != Some(i) && q[i] != p[i] {
                                q[i] = (q[i] / b.raster).round() * b.raster;
                            }
                        }
                    }
                }
                Ok(Wert::Ort(q))
            }
            (Self::Linie { v, tiefe }, Wert::Zahl(z)) if v.length_sq() > 1e-8 => {
                let t = f64::from(delta.dot(v)) / f64::from(v.length_sq());
                let f = 1. + t * tiefe;
                if f <= 1e-6 {
                    return Err("Diese Position liegt außerhalb der Perspektive.".into());
                }
                Ok(Wert::Zahl(z + t / f))
            }
            _ => Err("Bitte die Ansicht drehen oder das Maß eingeben.".into()),
        }
    }
}

#[derive(Clone, Copy)]
struct Griff {
    ziel: Ziel,
    ort: Pos2,
    clip: Rect,
    spur: Spur,
    titel: &'static str,
}

pub(super) struct Griffe {
    pub blatt: Rect,
    pub masskette: Rect,
    pub vorschau: bool,
    pub rahmen: Option<(f64, f64)>,
    aktiv: bool,
    ziele: Vec<Griff>,
    masszahlen: Vec<(Rect, Ziel)>,
    traeger: Vec<(Rect, usize)>,
    felder: Vec<(Rect, usize, usize)>,
}

pub(super) fn schnittmass(w: &Wand, h: f64) -> (f64, f64) {
    let hoch = w
        .oeffnungen
        .iter()
        .filter(|o| !o.weiter_in.is_empty())
        .filter_map(|o| Some(o.bruestung? + o.hoehe?))
        .fold(h, f64::max);
    (w.laenge(), hoch)
}

impl Griffe {
    fn neu(aktiv: bool, vorschau: bool) -> Self {
        Self {
            blatt: Rect::NOTHING,
            masskette: Rect::NOTHING,
            vorschau,
            rahmen: None,
            aktiv,
            ziele: vec![],
            masszahlen: vec![],
            traeger: vec![],
            felder: vec![],
        }
    }

    fn griff(&mut self, ziel: Ziel, ort: Pos2, clip: Rect, spur: Spur, titel: &'static str) {
        if self.aktiv && clip.contains(ort) {
            self.ziele.push(Griff {
                ziel,
                ort,
                clip,
                spur,
                titel,
            });
        }
    }

    pub(super) fn masszahl(&mut self, r: Rect, ziel: Ziel) {
        if self.aktiv && !self.vorschau && r.is_positive() && self.blatt.contains_rect(r) {
            self.masszahlen.push((r, ziel));
        }
    }

    pub fn grundriss(
        &mut self,
        b: &Blatt,
        k: usize,
        w: &Wand,
        r: Rect,
        a: Pos2,
        ende: Pos2,
        sc: f32,
    ) {
        if w.fixiert || !self.aktiv {
            return;
        }
        if let Some((j, o)) = b.loch.and_then(|j| Some((j, w.oeffnungen.get(j)?))) {
            let v = (ende - a).normalized() * sc;
            for (kante, s) in [(Kante::Anfang, o.ab), (Kante::Ende, o.ab + o.breite)] {
                self.griff(
                    Ziel::Oeffnung(k, j, kante),
                    a + v * s as f32,
                    r,
                    Spur::achse(v),
                    "",
                );
            }
        }
        for (seite, punkt) in [(false, a), (true, ende)] {
            self.griff(Ziel::Ecke(k, seite), punkt, r, Spur::Ebene(sc), "");
        }
    }

    pub fn traeger(&mut self, k: usize, feld: Rect) {
        self.traeger.push((feld, k));
    }

    pub fn wand(&mut self, b: &Blatt, m: &Modell, k: usize, r: Rect, pos: Pos2, sc: f32) {
        let w = &m.waende[k];
        if b.loch.is_none() && !w.fixiert && m.wandfuge(w).is_none() {
            self.griff(Ziel::Wandhoehe(k), pos, r, Spur::achse(vec2(0., -sc)), "");
        }
    }

    pub fn schnitt(
        &mut self,
        b: &Blatt,
        w: &Wand,
        (k, j): (usize, usize),
        r: Rect,
        anfang: Pos2,
        ende: Pos2,
        sc: f32,
    ) {
        // Anfang und Ende folgen der Achse der Trägerwand, auch wenn sie
        // im Zwischenpodest-Schnitt von rechts nach links verläuft.
        let feld = Rect::from_two_pos(anfang, ende);
        let treffer = if feld.height() < 5. {
            feld.expand2(vec2(0., 5.))
        } else {
            feld
        };
        self.felder.push((treffer.intersect(r), k, j));
        if w.fixiert || !self.aktiv || b.wand != Some(k) || b.loch != Some(j) {
            return;
        }
        let x = Spur::achse(vec2((ende.x - anfang.x).signum() * sc, 0.));
        let z = Spur::achse(vec2(0., -sc));
        let mitte = feld.center();
        for (kante, ort) in [
            (Kante::Anfang, pos2(anfang.x, mitte.y)),
            (Kante::Ende, pos2(ende.x, mitte.y)),
        ] {
            self.griff(Ziel::Oeffnung(k, j, kante), ort, r, x, "");
        }
        if feld.height() > 0. {
            self.griff(
                Ziel::Oeffnung(k, j, Kante::Unterkante),
                feld.center_bottom(),
                r,
                z,
                "",
            );
            self.griff(
                Ziel::Oeffnung(k, j, Kante::Sturz),
                feld.center_top(),
                r,
                z,
                "",
            );
        }
    }

    pub fn auswahl(&self, b: &mut Blatt, m: &Modell, res: &Response) {
        if self.vorschau || b.werkzeug != Werkzeug::Auswahl || !res.clicked() {
            return;
        }
        let Some(p) = res.interact_pointer_pos() else {
            return;
        };
        let mut treffer = self.felder.iter().filter(|(r, _, _)| r.contains(p));
        let (k, loch) = if let Some(&(_, k, j)) = treffer.next() {
            if treffer.next().is_some() {
                return;
            }
            (k, Some(j))
        } else if let Some(&(_, k)) = self.traeger.iter().find(|(r, _)| r.contains(p)) {
            (k, None)
        } else {
            return;
        };
        if b.ebene != m.waende[k].ebene {
            b.ebene(m.waende[k].ebene);
        }
        b.wahl(Some(k), loch);
        b.eigenschaften |= res.double_clicked();
    }

    fn zeichnen(
        &self,
        ui: &mut Ui,
        b: &Blatt,
        m: &Modell,
        aktion: Option<&Aktion>,
    ) -> Option<Aktion> {
        let mut belegt = Vec::<Rect>::new();
        let mut start = None;
        if aktion.is_none() {
            for &(r, ziel) in &self.masszahlen {
                let id = ui.id().with(("Maßzahl", &m.id, ziel));
                let antwort = ui.interact(r, id, Sense::click());
                #[cfg(test)]
                ui.ctx()
                    .data_mut(|d| d.insert_temp(Id::new(("Maßzahl", ziel)), r));
                if antwort.hovered() || antwort.has_focus() {
                    ui.painter()
                        .rect_stroke(r, 4, Stroke::new(1.25_f32, TEAL), StrokeKind::Inside);
                }
                if antwort.clicked() {
                    start = Some(Aktion::neu(b, m, ziel, None));
                }
                antwort
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .on_hover_ui(|ui| {
                        ui.set_max_width(290.);
                        ui.label(bold(ziel.beschriftung(m), 13.));
                        ui.label(txt(ziel.hinweis(m)));
                        ui.label(txt("Anklicken und Maß eingeben"));
                    });
            }
        }
        for (index, g) in self.ziele.iter().enumerate() {
            let p = ui.painter_at(g.clip);
            let aktiv = aktion.is_some_and(|a| a.ziel == g.ziel);
            let kreis = Rect::from_center_size(g.ort, Vec2::splat(18.));
            if !aktiv && belegt.iter().any(|r| r.contains(g.ort)) {
                continue;
            }
            let mut bereich = kreis;
            let mut label = None;
            if !g.titel.is_empty() {
                let text = p.layout_no_wrap(g.titel.to_owned(), sem(11.), WHITE);
                let groesse = text.size() + vec2(10., 6.);
                for seite in [1., -1.] {
                    let t = Rect::from_center_size(
                        g.ort + vec2(seite * (groesse.x * 0.5 + 9.), 0.),
                        groesse,
                    );
                    if g.clip.contains_rect(t) && !belegt.iter().any(|r| r.intersects(t)) {
                        label = Some((t, text));
                        bereich = bereich.union(t);
                        break;
                    }
                }
            }
            belegt.push(bereich);
            let id = ui
                .id()
                .with(("geometrie", &m.id, index, g.ziel, g.ziel.name(m)));
            let antwort = ui.interact(bereich.intersect(g.clip), id, Sense::click_and_drag());
            let fokus = antwort.hovered() || antwort.has_focus() || aktiv;
            let farbe = if aktiv && aktion.is_some_and(|a| a.fehler.is_some()) {
                RED
            } else if fokus {
                NAVY
            } else {
                TEAL
            };
            if let Some((t, text)) = label {
                p.rect_filled(t, 5., farbe);
                p.galley(t.min + vec2(5., 3.), text, WHITE);
            }
            p.circle(
                g.ort,
                if fokus { 6. } else { 5. },
                WHITE,
                Stroke::new(2_f32, farbe),
            );
            p.circle_filled(g.ort, 2., farbe);
            if aktion.is_some() {
                continue;
            }
            if antwort.drag_started_by(PointerButton::Primary) {
                if let Some(ursprung) = ui.input(|i| i.pointer.press_origin()) {
                    start = Some(Aktion::neu(
                        b,
                        m,
                        g.ziel,
                        Some(Zug {
                            ursprung,
                            id,
                            griff: *g,
                        }),
                    ));
                }
            } else if antwort.clicked() {
                start = Some(Aktion::neu(b, m, g.ziel, None));
            }
            let tipp = if matches!(g.spur, Spur::Ebene(_)) {
                "Ziehen · Alt ohne Fang · Umschalt orthogonal · Klick für X und Y"
            } else {
                "Ziehen oder anklicken und Maß eingeben"
            };
            let cursor = match g.spur {
                Spur::Ebene(_) => CursorIcon::Move,
                Spur::Linie { v, .. } if v.x.abs() > v.y.abs() => CursorIcon::ResizeHorizontal,
                _ => CursorIcon::ResizeVertical,
            };
            antwort.on_hover_cursor(cursor).on_hover_ui(|ui| {
                let wert = g
                    .ziel
                    .wert(m)
                    .map_or_else(|| crate::sprache::t("offen").into(), Wert::anzeige);
                ui.set_max_width(320.);
                ui.label(bold(
                    format!("{} · {wert} {}", g.ziel.beschriftung(m), g.ziel.einheit(m)),
                    13.,
                ));
                ui.label(txt(tipp));
                ui.label(txt(g.ziel.hinweis(m)));
            });
        }
        start
    }
}

struct Zug {
    ursprung: Pos2,
    id: Id,
    griff: Griff,
}

impl Zug {
    // Bei einer ungültigen Lage bleibt das Modell auf dem Ausgangsstand.
    // Die rote Zielmarke macht sichtbar, welche Bewegung abgelehnt wurde.
    fn weg(&self, ui: &Ui, a: &Aktion) {
        let Some(v) = a.letzter_wert else { return };
        let Some(alt) = a.ziel.wert(&a.basis) else {
            return;
        };
        let g = self.griff;
        let delta = match (g.spur, alt, v) {
            (Spur::Ebene(sc), Wert::Ort(p), Wert::Ort(q)) => {
                vec2((q[0] - p[0]) as f32, (q[1] - p[1]) as f32) * sc
            }
            (Spur::Linie { v, tiefe }, Wert::Zahl(z), Wert::Zahl(h)) => {
                v * ((h - z) / (1. - tiefe * (h - z))) as f32
            }
            _ => return,
        };
        let neu = g.ort + delta;
        if !neu.is_finite() || delta.length_sq() < 1. {
            return;
        }
        let p = ui.painter_at(g.clip);
        let farbe = if a.fehler.is_some() { RED } else { TEAL };
        p.line_segment([g.ort, neu], (3.5, WHITE));
        p.line_segment([g.ort, neu], (1.4, farbe));
        p.circle(g.ort, 3.5, WHITE, (1.4, SUB));
        p.circle(neu, 5., farbe, (1.8, WHITE));
    }
}

struct Aktion {
    basis: Modell,
    bezug: (Sicht, usize, Option<usize>, Option<usize>, bool),
    ziel: Ziel,
    zug: Option<Zug>,
    feld: [String; 2],
    fokus: bool,
    letzter_wert: Option<Wert>,
    vorschau: Option<Modell>,
    fehler: Option<String>,
}

impl Aktion {
    fn bezug(b: &Blatt) -> (Sicht, usize, Option<usize>, Option<usize>, bool) {
        (b.sicht, b.ebene, b.wand, b.loch, b.teilen)
    }

    fn neu(b: &Blatt, m: &Modell, ziel: Ziel, zug: Option<Zug>) -> Self {
        let wert = ziel.wert(m);
        let feld = match wert {
            Some(Wert::Ort([x, y])) => [zahl(x), zahl(y)],
            Some(Wert::Zahl(v)) => [zahl(v), String::new()],
            None => Default::default(),
        };
        Self {
            basis: m.clone(),
            bezug: Self::bezug(b),
            ziel,
            zug,
            feld,
            fokus: true,
            letzter_wert: wert,
            vorschau: None,
            fehler: None,
        }
    }

    fn aktualisieren(&mut self, wert: Result<Wert, String>) {
        if let Ok(v) = &wert {
            if Some(*v) == self.letzter_wert {
                return;
            }
        }
        self.vorschau = None;
        self.letzter_wert = wert.as_ref().ok().copied();
        match wert.and_then(|v| self.ziel.vorschau(&self.basis, v)) {
            Ok(m) => {
                self.vorschau = m;
                self.fehler = None;
            }
            Err(e) => self.fehler = Some(e),
        }
    }

    fn schritt(&mut self, c: &Context, b: &Blatt) -> Ende {
        let Some(zug) = &self.zug else {
            return self.dialog(c);
        };
        let (punkt, frei, tasten, fokus) = c.input(|i| {
            (
                i.pointer.interact_pos(),
                i.pointer.primary_released(),
                i.modifiers,
                i.focused,
            )
        });
        let Some(p) = punkt else { return Ende::Abbruch };
        if !fokus
            || (if frei {
                c.drag_stopped_id()
            } else {
                c.dragged_id()
            }) != Some(zug.id)
        {
            return Ende::Abbruch;
        }
        let wert = self
            .ziel
            .wert(&self.basis)
            .ok_or_else(|| "Das Ausgangsmaß fehlt.".to_string())
            .and_then(|w| {
                zug.griff
                    .spur
                    .ziehen(w, p - zug.ursprung, b, &self.basis, tasten)
            });
        self.aktualisieren(wert);
        if frei {
            Ende::Uebernehmen
        } else {
            Ende::Weiter
        }
    }
}

#[derive(PartialEq)]
enum Ende {
    Weiter,
    Abbruch,
    Uebernehmen,
}

#[derive(Default)]
pub(super) struct Editor {
    aktion: Option<Aktion>,
    fehler: Option<(String, f64)>,
}

impl Editor {
    pub fn verwerfen(&mut self) {
        self.aktion = None;
        self.fehler = None;
    }

    pub fn abbrechen(&mut self, c: &Context) -> bool {
        if let Some(a) = self.aktion.take() {
            if a.zug.is_some() {
                c.stop_dragging();
            } else if let Some(id) = c.memory(|m| m.focused()) {
                c.memory_mut(|m| m.surrender_focus(id));
            }
            c.request_repaint();
            return true;
        }
        self.fehler.take().is_some()
    }

    pub fn zeigen(&mut self, b: &mut Blatt, ui: &mut Ui, m: &mut Modell, edit: bool) {
        let c = ui.ctx().clone();
        let aktiv = edit
            && ui.is_enabled()
            && b.werkzeug == Werkzeug::Auswahl
            && b.rahmen.is_none()
            && !b.prueffarben()
            && !b.mit_relief()
            && !b.ecken;
        let zeit = c.input(|i| i.time);
        if !aktiv || c.input(|i| i.key_pressed(Key::Escape)) {
            self.verwerfen();
        } else if let Some(a) = &mut self.aktion {
            // Ein anderer Schritt, auch Rückgängig oder ein Projektwechsel,
            // darf nie eine noch offene Eingabe auf einen neuen Stand ziehen.
            if a.basis != *m || a.bezug != Aktion::bezug(b) {
                self.verwerfen();
                self.fehler = Some((
                    "Auswahl oder Entwurf geändert. Bitte das Maß erneut wählen.".into(),
                    zeit + 5.,
                ));
            } else {
                let ende = a.schritt(&c, b);
                if ende != Ende::Weiter {
                    if ende == Ende::Uebernehmen {
                        if let Some(text) = a.fehler.take() {
                            self.fehler = Some((text, zeit + 6.));
                        } else if let Some(neu) = a.vorschau.take() {
                            *m = neu;
                        }
                    }
                    self.aktion = None;
                    c.request_repaint();
                }
            }
        }

        let mut g = Griffe::neu(aktiv, self.aktion.is_some());
        g.rahmen = self.aktion.as_ref().and_then(|a| {
            let w = b.objekt(&a.basis)?;
            Some(schnittmass(w, a.basis.wandhoehe(w)?))
        });
        let ansicht = self
            .aktion
            .as_mut()
            .and_then(|a| a.vorschau.as_mut())
            .unwrap_or(&mut *m);
        b.zeichnen(ui, ansicht, edit && !g.vorschau, &mut g);
        if !aktiv {
            return;
        }
        let mut start = g.zeichnen(ui, b, m, self.aktion.as_ref());
        if let Some(a) = &self.aktion {
            if let Some(zug) = &a.zug {
                zug.weg(ui, a);
                let wert = a.letzter_wert.map_or_else(String::new, Wert::anzeige);
                let text = if let Some(e) = &a.fehler {
                    let e = crate::sprache::meldung(e);
                    crate::sprache::satz!("{e} · Esc bricht ab")
                } else {
                    let alt = a.ziel.wert(m).map_or_else(String::new, Wert::anzeige);
                    crate::sprache::satz!(
                        "Vorschau · {} · {alt} → {wert} {} · Esc bricht ab",
                        a.ziel.beschriftung(m),
                        a.ziel.einheit(m)
                    )
                };
                hinweis(ui, g.blatt, &text, a.fehler.is_some());
            }
        } else {
            if let Some(ziel) = g.menue(ui, b, m) {
                start = Some(Aktion::neu(b, m, ziel, None));
            }
            if let Some(a) = start {
                self.aktion = Some(a);
                self.fehler = None;
                c.request_repaint();
            } else if let Some((text, bis)) = &self.fehler {
                if zeit < *bis {
                    hinweis(ui, g.blatt, &crate::sprache::meldung(text), true);
                    c.request_repaint_after(std::time::Duration::from_secs_f64(*bis - zeit));
                } else {
                    self.fehler = None;
                }
            }
        }
    }
}

fn hinweis(ui: &Ui, r: Rect, text: &str, fehler: bool) {
    let p = ui.painter_at(r);
    let farbe = if fehler { RED } else { TEAL };
    let t = p.layout(text.to_owned(), sem(12.), farbe, (r.width() - 34.).max(60.));
    let mitte = r.center_bottom() - vec2(0., 15. + t.size().y * 0.5);
    p.rect_filled(
        Rect::from_center_size(mitte, t.size() + vec2(16., 9.)),
        6.,
        WHITE,
    );
    p.galley(mitte - t.size() * 0.5, t, farbe);
}
