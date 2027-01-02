use super::raum::relief::Umgebung;
use super::*;
use crate::design::*;
use eframe::egui::*;
mod direkt;
mod geometrie;
pub(crate) use geometrie::{eingabe as mass_eingabe, massfolgen};
mod griffe;
mod masskette;
mod wandfuge;
mod zwischenpodest;

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum Sicht {
    #[default]
    Grundriss,
    Raum,
    Schnitt,
    Hoehen,
}
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum Werkzeug {
    #[default]
    Auswahl,
    Wand,
    Tuer,
    Fenster,
    Mass,
}
impl Werkzeug {
    pub const ALLE: [Self; 5] = [
        Self::Auswahl,
        Self::Wand,
        Self::Tuer,
        Self::Fenster,
        Self::Mass,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Self::Auswahl => "Auswahl",
            Self::Wand => "Wand",
            Self::Tuer => "Tür",
            Self::Fenster => "Fenster",
            Self::Mass => "Messen",
        }
    }
    pub fn key(self) -> Key {
        match self {
            Self::Auswahl => Key::V,
            Self::Wand => Key::W,
            Self::Tuer => Key::T,
            Self::Fenster => Key::F,
            Self::Mass => Key::M,
        }
    }
}

pub struct Unterlage {
    pub tex: TextureHandle,
    pub fit: super::bildbezug::Entzerrung,
    pub staerke: f32,
}
impl Unterlage {
    fn zeichnen(&self, pen: &Painter, at: impl Fn(Punkt) -> Pos2) {
        let mut mesh = Mesh::with_texture(self.tex.id());
        // Dreiecke interpolieren die UV-Koordinaten linear. Die Teilung
        // begrenzt diesen Darstellungsfehler der projektiven Abbildung.
        let n = 48_u32;
        let color = WHITE.gamma_multiply(self.staerke);
        for j in 0..=n {
            for i in 0..=n {
                let uv = [i as f64 / n as f64, j as f64 / n as f64];
                mesh.vertices.push(epaint::Vertex {
                    pos: at(self.fit.ort(uv)),
                    uv: pos2(uv[0] as f32, uv[1] as f32),
                    color,
                });
                if i > 0 && j > 0 {
                    let k = j * (n + 1) + i;
                    mesh.add_triangle(k - n - 2, k - n - 1, k);
                    mesh.add_triangle(k - n - 2, k, k - 1);
                }
            }
        }
        pen.add(Shape::mesh(mesh));
    }
}
/// Lokale Auswahl für Modellteile ohne dauerhafte Objektkennung. Gilt nur
/// für den geladenen Entwurf und wird nie als PLAN-Bezug ausgegeben.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum Bestandsteil {
    Raum(usize),
    Platte(usize),
    Teilgeschoss(usize),
    Treppe(usize),
    Dach(usize),
    Dachfenster(usize, usize),
    Ausbau(usize),
}
impl Bestandsteil {
    pub(crate) fn ebene(self, m: &Modell) -> Option<usize> {
        match self {
            Self::Raum(i) => Some(m.raeume.get(i)?.ebene),
            Self::Platte(i) => Some(m.flaechen.get(i)?.ebene),
            Self::Teilgeschoss(i) => Some(m.teilgeschosse.get(i)?.ebene),
            Self::Treppe(i) => Some(m.treppen.get(i)?.ebene),
            Self::Dach(_) | Self::Dachfenster(..) => None,
            Self::Ausbau(i) => m.ausbau.as_ref()?.details.get(i)?.ebene,
        }
    }
    pub(crate) fn messziel(self) -> Option<super::messbuch::Ziel> {
        use super::messbuch::Ziel;
        Some(match self {
            Self::Platte(i) => Ziel::Platte(i),
            Self::Teilgeschoss(i) => Ziel::Teilgeschoss(i),
            Self::Treppe(i) => Ziel::Treppe(i),
            Self::Dach(i) => Ziel::Dach(i),
            Self::Dachfenster(i, k) => Ziel::Dachfenster(i, k),
            Self::Raum(_) | Self::Ausbau(_) => return None,
        })
    }
    pub(crate) fn aus_messziel(z: &super::messbuch::Ziel) -> Option<Self> {
        use super::messbuch::Ziel;
        Some(match *z {
            Ziel::Platte(i) => Self::Platte(i),
            Ziel::Teilgeschoss(i) => Self::Teilgeschoss(i),
            Ziel::Treppe(i) => Self::Treppe(i),
            Ziel::Dach(i) => Self::Dach(i),
            Ziel::Dachfenster(i, k) => Self::Dachfenster(i, k),
            _ => return None,
        })
    }
}
pub struct Blatt {
    /// Nur die Ansicht einschränken. Objektindizes, Auswahl und Projekt
    /// bleiben beim Freistellen in den ursprünglichen Modellkoordinaten.
    pub teil: Option<String>,
    /// Bildschirmrahmen für georeferenzierte Modellvergleiche, ohne Eingriff in die Koordinaten.
    pub(crate) rahmen: Option<Rect>,
    pub unterlage: Option<Unterlage>,
    pub sicht: Sicht,
    pub werkzeug: Werkzeug,
    pub ebene: usize,
    pub wand: Option<usize>,
    pub loch: Option<usize>,
    pub detail: Option<usize>,
    pub(crate) bestand: Option<Bestandsteil>,
    pub fang: bool,
    pub ortho: bool,
    pub raster: f64,
    pub zoom: f32,
    pub(crate) pruefblick: super::raum::Blick,
    pub pan: Vec2,
    pub drehung: f32,
    pub blick: f32,
    pub anker: Option<Punkt>,
    pub maus: Option<Punkt>,
    pub mass: Option<(Punkt, Punkt)>,
    pub agent: bool,
    pub eigenschaften: bool,
    pub meldung: String,
    pub dicke: Option<f64>,
    pub hoehe: Option<f64>,
    pub fenster: Option<(usize, f64)>,
    pub teilen: bool,
    pub ecken: bool,
    pub(crate) gemeinsam: super::raum::gemeinsam::Aufmass,
    pub(crate) fachansicht: bool,
    fest: Option<(Vec2, f32)>,
    blattgroesse: Vec2,
    bild: super::raum::RaumBild,
    bearbeiten: griffe::Editor,
    direkt: direkt::Eingabe,
    zeichenfeld: Rect,
}
impl Default for Blatt {
    fn default() -> Self {
        Self {
            teil: None,
            rahmen: None,
            unterlage: None,
            sicht: Sicht::Grundriss,
            werkzeug: Werkzeug::Auswahl,
            ebene: 0,
            wand: None,
            loch: None,
            detail: None,
            bestand: None,
            fang: true,
            ortho: false,
            raster: 0.1,
            zoom: 1.,
            pruefblick: Default::default(),
            pan: Vec2::ZERO,
            drehung: 0.62,
            blick: 0.5,
            anker: None,
            maus: None,
            mass: None,
            agent: false,
            eigenschaften: false,
            meldung: String::new(),
            dicke: None,
            hoehe: None,
            fenster: None,
            teilen: false,
            ecken: false,
            gemeinsam: Default::default(),
            fachansicht: false,
            fest: None,
            blattgroesse: Vec2::ZERO,
            bild: Default::default(),
            bearbeiten: Default::default(),
            direkt: Default::default(),
            zeichenfeld: Rect::NOTHING,
        }
    }
}
fn strecke(p: &Painter, a: Pos2, b: Pos2, col: Color32, d: f32) {
    p.line_segment([a, b], Stroke::new(d, col));
}
fn mass(p: &Painter, a: Pos2, b: Pos2, wert: f64, einheit: &str, versatz: f32) -> Rect {
    if a.distance(b) < 12. {
        return Rect::NOTHING;
    }
    let t = (b - a).normalized();
    let n = vec2(t.y, -t.x);
    let l = a + n * versatz;
    let r = b + n * versatz;
    for (pt, end) in [(a, l), (b, r)] {
        strecke(p, pt, end + n * versatz.signum() * 4., EDGE, 1.);
        strecke(p, end - (t + n) * 3., end + (t + n) * 3., SUB, 1.3);
    }
    strecke(p, l, r, SUB, 1.);
    let mid = l.lerp(r, 0.5);
    let text = format!("{wert:.2} {einheit}").replace('.', crate::sprache::dezimal());
    let galley = p.layout_no_wrap(text, sem(12.), TEAL);
    let size = galley.size();
    let r = Rect::from_center_size(mid, size + vec2(9., 4.));
    p.rect_filled(r, 3, WHITE);
    p.galley(mid - size * 0.5, galley, TEAL);
    r
}
fn gitter(p: &Painter, r: Rect) {
    let mut x = r.left() + 10.;
    while x < r.right() {
        let mut y = r.top() + 10.;
        while y < r.bottom() {
            p.circle_filled(pos2(x, y), 0.72, Color32::from_rgb(197, 213, 225));
            y += 12.;
        }
        x += 12.;
    }
}
impl Blatt {
    pub(crate) fn hoehenfilter<'a>(&'a self, m: &Modell) -> Option<&'a str> {
        self.teil.as_deref().filter(|n| {
            self.sicht == Sicht::Hoehen
                && (!m.staffeln.is_empty()
                    && (n.is_empty() || m.staffeln.iter().any(|s| s.name == *n)))
        })
    }

    pub(crate) fn ansicht_kopieren(&mut self, quelle: &Blatt) {
        let b = &quelle.bild;
        self.bild.einzeln = b.einzeln;
        self.bild.dach_aus = b.dach_aus;
        self.bild.schnitt = b.schnitt;
        self.bild.roh = b.roh;
        self.bild.keller = b.keller;
        if quelle.sonne() {
            self.bild.umgebung = Umgebung::Sonne;
            self.bild.studie = b.studie.clone();
            self.bild.freistellen = b.freistellen;
            self.bild.ganzes_umfeld = b.ganzes_umfeld;
        }
    }
    pub(crate) fn modusschalter(&self) -> (bool, bool, bool, bool, bool) {
        let b = &self.bild;
        (b.einzeln, b.dach_aus, b.schnitt, b.roh, b.keller)
    }
    pub fn fit(&mut self) {
        self.gemeinsam.einpassen();
        self.bearbeiten.verwerfen();
        self.pruefblick = Default::default();
        self.zoom = 1.;
        self.pan = Vec2::ZERO;
        self.fest = None;
    }
    pub fn ansicht(&mut self, s: Sicht) {
        self.eingabe_verwerfen();
        if s == Sicht::Raum {
            self.prueffarben_setzen(false);
            return;
        }
        if s != Sicht::Raum {
            self.bild.prueffarben = false;
        }
        if self.sonne() && s != Sicht::Raum {
            self.bild.umgebung = Umgebung::Aus;
        }
        if s != Sicht::Hoehen {
            self.teil = None;
        }
        if s == Sicht::Hoehen && self.sicht != s {
            self.drehung = 0.;
        }
        self.sicht = s;
        self.fit();
    }
    pub fn ebene(&mut self, ix: usize) {
        self.eingabe_verwerfen();
        self.detail = None;
        self.bestand = None;
        self.ebene = ix;
        self.wand = None;
        self.loch = None;
        self.anker = None;
        self.fenster = None;
        self.mass = None;
        self.fit();
    }
    pub fn werkzeug(&mut self, w: Werkzeug) {
        self.eingabe_verwerfen();
        self.bearbeiten.verwerfen();
        self.werkzeug = w;
        self.anker = None;
        self.fenster = None;
        self.meldung.clear();
        if self.sicht != Sicht::Grundriss {
            self.sicht = Sicht::Grundriss;
            self.fit();
        }
    }
    pub fn wahl(&mut self, w: Option<usize>, o: Option<usize>) {
        if (w, o) != (self.wand, self.loch) {
            self.bearbeiten.verwerfen();
        }
        if (w, o) != (self.wand, self.loch) && self.pruefblick != super::raum::Blick::Modell {
            self.fit();
        }
        self.detail = None;
        self.bestand = None;
        self.wand = w;
        self.loch = o;
    }
    pub(crate) fn bestandsteil(&self) -> Option<Bestandsteil> {
        if self.wand.is_some() {
            return None;
        }
        self.detail.map(Bestandsteil::Ausbau).or(self.bestand)
    }
    pub(crate) fn bestand_waehlen(&mut self, teil: Bestandsteil, m: &Modell) {
        if let Some(k) = teil
            .ebene(m)
            .filter(|k| *k != self.ebene && *k < m.ebenen.len())
        {
            self.ebene(k)
        }
        self.wahl(None, None);
        if let Bestandsteil::Ausbau(i) = teil {
            self.detail = Some(i);
        } else {
            self.bestand = Some(teil);
        }
    }
    pub fn objekt<'a>(&self, m: &'a Modell) -> Option<&'a Wand> {
        self.wand.and_then(|k| m.waende.get(k))
    }
    pub(crate) fn geometrie_abbrechen(&mut self, c: &Context) -> bool {
        self.bearbeiten.abbrechen(c)
    }
    pub fn show(&mut self, ui: &mut Ui, m: &mut Modell, edit: bool) {
        if self.ebene >= m.ebenen.len() {
            self.ebene(0);
        }
        if self.wand.is_some_and(|k| k >= m.waende.len()) {
            self.wahl(None, None);
        }
        let mut editor = std::mem::take(&mut self.bearbeiten);
        editor.zeigen(self, ui, m, edit);
        self.bearbeiten = editor;
    }
    fn zeichnen(&mut self, ui: &mut Ui, m: &mut Modell, edit: bool, griffe: &mut griffe::Griffe) {
        let (r, res) = ui.allocate_exact_size(
            ui.available_size().max(vec2(90., 100.)),
            Sense::click_and_drag(),
        );
        griffe.blatt = r;
        self.maus = None;
        let p = ui.painter_at(r);
        p.rect_filled(r, 0, PAPER);
        let mut left = r;
        if self.teilen && r.width() > 340. {
            left.max.x = r.center().x - 1.;
            let right = Rect::from_min_max(pos2(left.right() + 2., r.top()), r.max);
            self.schnitt(&ui.painter_at(right), right, m, griffe);
            strecke(&p, left.right_top(), left.right_bottom(), EDGE, 1.);
        }
        let pen = ui.painter_at(left);
        self.zeichenfeld = if edit
            && self.sicht == Sicht::Grundriss
            && m.einheit == "m"
            && self.rahmen.is_none()
        {
            left.intersect(ui.clip_rect())
        } else {
            Rect::NOTHING
        };
        #[cfg(test)]
        if self.zeichenfeld.is_positive() {
            ui.ctx()
                .data_mut(|d| d.insert_temp(Id::new("Zeichenfeld"), self.zeichenfeld));
        }
        let cursor = res
            .hover_pos()
            .filter(|pos| left.contains(*pos) && !griffe.vorschau);
        if let Some(q) = cursor {
            let scroll = ui.input(|i| i.smooth_scroll_delta.y);
            if scroll != 0. {
                let z = self.zoom;
                self.zoom = (z * (scroll * 0.0035).exp()).clamp(0.1, 120.);
                self.pan += (q - left.center() - self.pan) * (1. - self.zoom / z);
            }
        }
        if res.dragged() && !griffe.vorschau {
            let d = res.drag_delta();
            if self.sicht == Sicht::Hoehen && res.dragged_by(PointerButton::Primary) {
                self.drehung += d.x * 0.009;
            } else if self.sicht == Sicht::Raum && res.dragged_by(PointerButton::Primary) {
                self.drehung += d.x * 0.009;
                self.blick = (self.blick + d.y * 0.007).clamp(0.03, 1.55);
            } else {
                self.pan += d;
            }
        }
        if matches!(self.sicht, Sicht::Raum | Sicht::Hoehen) {
            self.raum(&pen, left, m, &res, griffe.vorschau);
            griffe.raum(self, m, left);
            griffe.auswahl(self, m, &res);
            return;
        }
        if self.sicht == Sicht::Schnitt {
            self.schnitt(&pen, left, m, griffe);
            griffe.auswahl(self, m, &res);
            return;
        }
        gitter(&pen, left);
        let mut bounds = Rect::NOTHING;
        let v = |p: Punkt| vec2(p[0] as f32, p[1] as f32);
        for w in m.waende.iter().filter(|w| w.ebene == self.ebene) {
            bounds.extend_with(v(w.a).to_pos2());
            bounds.extend_with(v(w.b).to_pos2());
        }
        if let Some(e) = m.ebenen.get(self.ebene) {
            for a in &e.kontur {
                bounds.extend_with(v(*a).to_pos2());
            }
        }
        let hauptmass = bounds;
        let hat_raumtexte = m.raeume.iter().any(|r| r.ebene == self.ebene);
        for f in m.flaechen.iter().filter(|f| f.ebene == self.ebene) {
            for a in &f.kontur {
                bounds.extend_with(v(*a).to_pos2());
            }
        }
        for t in m.teilgeschosse.iter().filter(|t| t.ebene == self.ebene) {
            for p in &t.kontur {
                bounds.extend_with(v(*p).to_pos2());
            }
        }
        for t in m
            .treppen
            .iter()
            .filter(|t| t.ebene == self.ebene || t.ebene + 1 == self.ebene)
        {
            for p in &t.linie {
                bounds.extend_with(v(*p).to_pos2());
            }
        }
        for r in m.raeume.iter().filter(|r| r.ebene == self.ebene) {
            bounds.extend_with(v(r.mitte).to_pos2());
        }
        if bounds == Rect::NOTHING {
            bounds = Rect::from_min_max(pos2(0., 0.), pos2(12., 9.));
        }
        let span = if m.einheit == "m" { 1.0 } else { 0.001 };
        // Beim Andocken von Baum, Tabelle oder Eigenschaften bleibt das
        // eingepasste Blatt vollständig sichtbar. Ein eigener Zoom bleibt stehen.
        if self.blattgroesse != left.size() {
            if self.zoom == 1.
                && self.pan == Vec2::ZERO
                && self.anker.is_none()
                && self.fenster.is_none()
            {
                self.fest = None;
            }
            self.blattgroesse = left.size();
        }
        let (centre, base) = *self.fest.get_or_insert_with(|| {
            (
                bounds.center().to_vec2(),
                ((left.width() - 112.).max(40.) / bounds.width().max(span)).min(
                    (left.height() - (left.height() * 0.28).clamp(78., 132.)).max(40.)
                        / bounds.height().max(span),
                ),
            )
        });
        let scale = base * self.zoom;
        let origin = left.center() + self.pan - centre * scale;
        let at = |q: Punkt| origin + v(q) * scale;
        if let Some(b) = &self.unterlage {
            b.zeichnen(&pen, at);
        }
        let mut nearest: Option<(usize, Option<usize>, f64, f32)> = None;
        let mut gap = 13f32;
        let mut massbereich = None;
        let mut snap = None;
        let mut radius = 10.;
        if let Some(e) = m.ebenen.get(self.ebene) {
            if e.kontur.len() > 2 {
                pen.add(Shape::closed_line(
                    e.kontur.iter().copied().map(at).collect(),
                    Stroke::new(1.3_f32, TEAL),
                ));
            }
        }
        let mut konturwahl = None;
        let am_rand = |ring: &[Punkt]| {
            cursor.is_some_and(|p| {
                ring.iter()
                    .zip(ring.iter().cycle().skip(1))
                    .any(|(&a, &b)| {
                        let (a, b) = (at(a), at(b));
                        let t = (p - a).dot(b - a) / (b - a).length_sq().max(1e-8);
                        p.distance(a.lerp(b, t.clamp(0., 1.))) <= 4.
                    })
            })
        };
        for (i, f) in m
            .flaechen
            .iter()
            .enumerate()
            .filter(|(_, f)| f.ebene == self.ebene)
        {
            let aktiv = self.bestand == Some(Bestandsteil::Platte(i));
            if am_rand(&f.kontur) {
                konturwahl = Some(Bestandsteil::Platte(i));
            }
            pen.add(Shape::closed_line(
                f.kontur.iter().copied().map(at).collect(),
                if aktiv {
                    Stroke::new(3_f32, TEAL)
                } else {
                    Stroke::new(1.3_f32, SUB)
                },
            ));
            let mut r = Rect::NOTHING;
            for p in &f.kontur {
                r.extend_with(at(*p));
            }
            if !hat_raumtexte && r.height() > 25. {
                let name = pen.layout_no_wrap(f.name.clone(), sem(10.), SUB);
                if r.width() > name.size().x + 10. {
                    pen.galley(r.center() - name.size() * 0.5, name, SUB);
                }
            }
        }
        for (j, w) in m
            .waende
            .iter()
            .enumerate()
            .filter(|(_, w)| w.ebene == self.ebene)
        {
            let a = at(w.a);
            let b = at(w.b);
            #[cfg(test)]
            ui.ctx()
                .data_mut(|d| d.insert_temp(Id::new(("Wandmitte", &w.id)), a.lerp(b, 0.5)));
            let d = (b - a).normalized();
            let n = d.rot90();
            let wide = w.dicke.map_or(2.6, |v| v as f32 * scale).max(2.);
            let selected = self.wand == Some(j);
            let ink = if selected {
                TEAL
            } else {
                Color32::from_rgb(39, 57, 75)
            };
            strecke(&pen, a, b, ink, wide);
            if wide > 5. {
                strecke(
                    &pen,
                    a - n * wide * 0.25,
                    b - n * wide * 0.25,
                    if selected {
                        AQUA
                    } else {
                        Color32::from_rgb(112, 132, 147)
                    },
                    wide * 0.3,
                );
            }
            if let Some(q) = cursor {
                let mouse = (q - origin) / scale;
                let s = w
                    .station([mouse.x as f64, mouse.y as f64])
                    .clamp(0., w.laenge());
                let k = q.distance(at(w.punkt(s)));
                if k < gap.max(wide * 0.5) && nearest.is_none_or(|(_, _, _, old)| k < old) {
                    let hole = w
                        .oeffnungen
                        .iter()
                        .position(|o| s >= o.ab && s <= o.ab + o.breite);
                    nearest = Some((j, hole, s, k));
                    gap = k;
                }
                for pt in [w.a, w.b] {
                    let g = q.distance(at(pt));
                    if g < radius {
                        radius = g;
                        snap = Some(pt);
                    }
                }
            }
            for (k, o) in w.oeffnungen.iter().enumerate() {
                let l = at(w.punkt(o.ab));
                let h = at(w.punkt(o.ab + o.breite));
                let color = if selected && self.loch == Some(k) {
                    RED
                } else {
                    TEAL
                };
                strecke(&pen, l, h, WHITE, wide + 1.);
                for t in [l, h] {
                    strecke(&pen, t - n * wide * 0.5, t + n * wide * 0.5, color, 1.2);
                }
                if o.art == "Fenster" {
                    for side in [-0.25, 0.25] {
                        strecke(&pen, l + n * wide * side, h + n * wide * side, color, 1.);
                    }
                } else if o.art == "Tor" {
                    for side in [-0.38, 0.38] {
                        strecke(&pen, l + n * wide * side, h - n * wide * side, color, 1.3);
                    }
                } else if o.art == "Tür" {
                    if o.anschlag.is_none() {
                        let anzahl = (l.distance(h) / 7.).max(1.) as usize;
                        for k in 0..anzahl {
                            strecke(
                                &pen,
                                l.lerp(h, k as f32 / anzahl as f32),
                                l.lerp(h, (k as f32 + 0.52) / anzahl as f32),
                                color,
                                1.3,
                            );
                        }
                        continue;
                    }
                    let anschlag = o.anschlag.unwrap();
                    let (l, h) = if anschlag.band_b { (h, l) } else { (l, h) };
                    let d = (h - l).normalized();
                    let n = vec2(-d.y, d.x) * if anschlag.umgekehrt { -1. } else { 1. };
                    let w = l.distance(h);
                    strecke(&pen, l, l + n * w, color, 1.4);
                    pen.add(Shape::line(
                        (0..=20)
                            .map(|k| {
                                let (s, c) =
                                    (k as f32 * std::f32::consts::FRAC_PI_2 / 20.).sin_cos();
                                l + (d * c + n * s) * w
                            })
                            .collect(),
                        Stroke::new(0.9_f32, SUB),
                    ));
                }
            }
            if selected {
                for pt in [a, b] {
                    pen.circle(pt, 4.7, WHITE, Stroke::new(2_f32, TEAL));
                }
                griffe.grundriss(self, j, w, left, a, b, scale);
                let umriss = Rect::from_min_max(
                    origin + bounds.min.to_vec2() * scale,
                    origin + bounds.max.to_vec2() * scale,
                );
                massbereich =
                    masskette::zeichnen(&pen, a, b, umriss, w, (j, self.loch), &m.einheit, griffe);
            }
        }
        // Der Ausschnitt der Tür darunter ist keine zweite Öffnung.
        for (k, stellen) in m.fortsetzungen().unwrap_or_default() {
            let w = &m.waende[k];
            if w.ebene != self.ebene {
                continue;
            }
            for f in stellen {
                let o = &m.waende[f.wand].oeffnungen[f.loch];
                let (l, h) = (at(w.punkt(f.von)), at(w.punkt(f.bis)));
                strecke(&pen, l, h, WARNUNG, 2.4);
                if (l - h).length() > 32. {
                    pen.text(
                        l.lerp(h, 0.5) + vec2(0., 2.),
                        Align2::CENTER_TOP,
                        format!("↓ {}", o.id),
                        sem(11.),
                        WARNUNG,
                    );
                }
            }
        }
        if self.ecken {
            for (i, &q) in m.ebenen[self.ebene].kontur.iter().enumerate() {
                let p = at(q);
                pen.circle_filled(p, 3., WARNUNG);
                pen.text(
                    p + vec2(4., -4.),
                    Align2::LEFT_BOTTOM,
                    i.to_string(),
                    sem(12.),
                    NAVY,
                );
            }
        }
        if !m.staffeln.is_empty() {
            for t in m.platten(self.ebene).unwrap_or_default() {
                if t.staffel.is_empty() {
                    continue;
                }
                pen.add(Shape::closed_line(
                    t.ring.iter().copied().map(at).collect(),
                    Stroke::new(1.7_f32, WARNUNG),
                ));
                let (a, b) = super::rahmen(t.ring.iter());
                if (at(b) - at(a)).x > 84. {
                    pen.text(
                        at(mix(a, b, 0.5)) + vec2(0., 19.),
                        Align2::CENTER_CENTER,
                        format!("{} · {:+.3} {}", t.staffel, t.z, m.einheit),
                        sem(12.),
                        WARNUNG,
                    );
                }
            }
        }
        for (i, t) in m
            .teilgeschosse
            .iter()
            .enumerate()
            .filter(|(_, t)| t.ebene == self.ebene)
        {
            let aktiv = self.bestand == Some(Bestandsteil::Teilgeschoss(i));
            if am_rand(&t.kontur) {
                konturwahl = Some(Bestandsteil::Teilgeschoss(i));
            }
            if !aktiv && m.teilbezug(t).is_some() {
                continue;
            }
            pen.add(Shape::closed_line(
                t.kontur.iter().copied().map(at).collect(),
                Stroke::new(if aktiv { 3_f32 } else { 1_f32 }, TEAL),
            ));
            let (a, b) = super::rahmen(t.kontur.iter());
            if (at(b) - at(a)).x > 74. && (!hat_raumtexte || scale > 90.) {
                pen.text(
                    at(mix(a, b, 0.5)) + vec2(0., 31.),
                    Align2::CENTER_CENTER,
                    format!("{:+.2} {}", m.teilhoehe(t), m.einheit),
                    sem(10.),
                    TEAL,
                );
            }
        }
        let boden = cursor.map(|p| {
            let q = (p - origin) / scale;
            [q.x as f64, q.y as f64]
        });
        for (i, t) in m
            .treppen
            .iter()
            .enumerate()
            .filter(|(_, t)| t.ebene == self.ebene || t.ebene + 1 == self.ebene)
        {
            let aktiv = self.bestand == Some(Bestandsteil::Treppe(i));
            for ring in t.stufen() {
                if boden.is_some_and(|p| super::staffel::enthaelt(&ring, p))
                    && (t.ebene == self.ebene || konturwahl.is_none())
                {
                    konturwahl = Some(Bestandsteil::Treppe(i));
                }
                pen.add(Shape::closed_line(
                    ring.into_iter().map(at).collect(),
                    if aktiv {
                        Stroke::new(1.7_f32, TEAL)
                    } else {
                        Stroke::new(0.75_f32, if t.ebene == self.ebene { INK } else { SUB })
                    },
                ));
            }
            if t.ebene == self.ebene && t.linie.len() >= 2 {
                for w in t.linie.windows(2) {
                    strecke(&pen, at(w[0]), at(w[1]), TEAL, 1.3);
                }
                let ziel = at(*t.linie.last().unwrap());
                let start = at(t.linie[t.linie.len() - 2]);
                pen.arrow(
                    ziel - (ziel - start).normalized() * 12.,
                    (ziel - start).normalized() * 12.,
                    Stroke::new(1.3_f32, TEAL),
                );
            }
        }
        let abstand = (hauptmass.min - bounds.min) * scale;
        let bounds = hauptmass;
        if self.wand.is_none()
            && bounds.width() > 0.
            && m.waende.iter().any(|w| w.ebene == self.ebene)
        {
            mass(
                &pen,
                origin + bounds.min.to_vec2() * scale,
                origin + bounds.right_top().to_vec2() * scale,
                bounds.width() as f64,
                &m.einheit,
                abstand.y + 26.,
            );
            if bounds.height() > 0. {
                mass(
                    &pen,
                    origin + bounds.min.to_vec2() * scale,
                    origin + bounds.left_bottom().to_vec2() * scale,
                    bounds.height() as f64,
                    &m.einheit,
                    -abstand.x - 24.,
                );
            }
        }
        // Ausgewiesene Raumflächen stammen vom Blatt. Bei kleinem Maßstab
        // bekommen sie Vorrang vor Treppen- und Verkehrsbezeichnungen.
        let mut reserviert: Vec<_> = massbereich.into_iter().collect();
        let mut raumwahl = None;
        let mut raeume: Vec<_> = m
            .raeume
            .iter()
            .enumerate()
            .filter(|(_, r)| r.ebene == self.ebene)
            .collect();
        raeume.sort_by_key(|(i, r)| {
            (
                self.bestand != Some(Bestandsteil::Raum(*i)),
                r.flaeche.is_none(),
            )
        });
        for (i, z) in raeume {
            let aktiv = self.bestand == Some(Bestandsteil::Raum(i));
            let pt = at(z.mitte);
            let metrisch = m.einheit == "m";
            if !left.contains(pt)
                || (!aktiv
                    && metrisch
                    && (scale < 13. || !z.raumtext() && z.flaeche.is_none() && scale < 62.))
            {
                continue;
            }
            let size = if scale > 38. || !metrisch { 12. } else { 10. };
            let name = pen.layout_no_wrap(z.name.clone(), sem(size), TEAL);
            let area = z.flaeche.filter(|_| scale > 36. && metrisch).map(|a| {
                pen.layout_no_wrap(
                    format!("{a:.2} m²").replace('.', crate::sprache::dezimal()),
                    sem(11.),
                    INK,
                )
            });
            let mut size = name.size();
            if let Some(v) = &area {
                size.x = size.x.max(v.size().x);
                size.y += v.size().y + 1.;
            }
            let rect = Rect::from_center_size(pt, size).expand2(vec2(4., 2.));
            if (!aktiv && rect.width() > left.width() * 0.38)
                || reserviert.iter().any(|r| r.intersects(rect))
            {
                continue;
            }
            reserviert.push(rect.expand(2.));
            if cursor.is_some_and(|p| rect.contains(p)) {
                raumwahl = Some(i);
            }
            if aktiv {
                pen.rect(
                    rect,
                    4,
                    SOFT,
                    Stroke::new(1.25_f32, TEAL),
                    StrokeKind::Inside,
                );
            } else {
                pen.rect_filled(rect, 4, PAPER.gamma_multiply(0.94));
            }
            pen.galley(pt - vec2(name.size().x, size.y) * 0.5, name, TEAL);
            if let Some(v) = area {
                pen.galley(
                    pt + vec2(-v.size().x * 0.5, size.y * 0.5 - v.size().y),
                    v,
                    INK,
                );
            }
        }
        if let Some((a, b)) = self.mass {
            mass(&pen, at(a), at(b), dist(a, b), &m.einheit, 12.);
        }
        if let Some(q) = cursor {
            let p = (q - origin) / scale;
            let mut pt = [p.x as f64, p.y as f64];
            if self.fang {
                if let Some(x) = snap {
                    pt = x;
                    pen.circle_stroke(at(x), 7., Stroke::new(2_f32, TEAL));
                } else if self.raster > 0. && m.einheit == "m" {
                    pt = pt.map(|n| (n / self.raster).round() * self.raster);
                }
            }
            if let Some(first) = self.anker {
                if self.ortho || ui.input(|i| i.modifiers.shift) {
                    let ix = usize::from((pt[0] - first[0]).abs() > (pt[1] - first[1]).abs());
                    pt[ix] = first[ix];
                }
            }
            self.maus = Some(pt);
            let direkt = self.zeichenfeld.contains(q)
                && self.zeicheneingabe(
                    &pen,
                    m,
                    q,
                    pt,
                    nearest.map(|r| (r.0, r.2)),
                    at,
                    res.clicked(),
                );
            if !direkt {
                if let Some(first) = self.anker {
                    strecke(&pen, at(first), at(pt), TEAL, 2.);
                    mass(&pen, at(first), at(pt), dist(first, pt), &m.einheit, 18.);
                }
            }
            if !direkt && (res.clicked() || res.secondary_clicked()) {
                if res.secondary_clicked() || self.werkzeug == Werkzeug::Auswahl {
                    if let Some(t) = raumwahl
                        .map(Bestandsteil::Raum)
                        .or(konturwahl)
                        .filter(|_| nearest.is_none())
                    {
                        self.bestand_waehlen(t, m);
                    } else {
                        self.wahl(nearest.map(|v| v.0), nearest.and_then(|v| v.1));
                    }
                    if res.double_clicked() {
                        self.eigenschaften = true;
                    }
                } else if self.werkzeug == Werkzeug::Mass || edit {
                    self.klick(m, pt, nearest.map(|r| (r.0, r.2)));
                }
            }
        }
        griffe.auswahl(self, m, &res);
        res.context_menu(|ui| {
            if ui
                .button(crate::sprache::t("Agent fragen …    Strg+J"))
                .clicked()
            {
                self.agent = true;
                ui.close_menu();
            }
            if ui.button(crate::sprache::t("Eigenschaften")).clicked() {
                self.eigenschaften = true;
                ui.close_menu();
            }
            if ui.button(crate::sprache::t("Einpassen")).clicked() {
                self.fit();
                ui.close_menu();
            }
            if ui.button(crate::sprache::t("Messen    M")).clicked() {
                self.werkzeug(Werkzeug::Mass);
                ui.close_menu();
            }
        });
        let label = if self.direkt.aktiv() {
            String::new()
        } else if !self.meldung.is_empty() {
            self.meldung.clone()
        } else if self.zeichenfeld.is_positive() && self.werkzeug == Werkzeug::Wand {
            if self.anker.is_some() {
                "Länge tippen · Tab für Winkel und Höhe · Eingabe setzt den Punkt".into()
            } else {
                "Startpunkt wählen oder X und Y tippen · Tab für Höhe".into()
            }
        } else if self.zeichenfeld.is_positive()
            && matches!(self.werkzeug, Werkzeug::Fenster | Werkzeug::Tuer)
        {
            "Laibungen wählen oder Breite tippen · Tab für Mitte ab A".into()
        } else if m.waende.is_empty() {
            "Mit W eine Wand zeichnen oder Aufnahmen hinzufügen".into()
        } else {
            String::new()
        };
        if !label.is_empty() {
            let g = pen.layout(label, sem(12.), SUB, (left.width() - 24.).max(60.));
            pen.galley(
                left.center_bottom() - vec2(g.size().x * 0.5, 16. + g.size().y),
                g,
                SUB,
            );
        }
    }
    fn klick(&mut self, m: &mut Modell, pt: Punkt, wall: Option<(usize, f64)>) {
        self.meldung.clear();
        match self.werkzeug {
            Werkzeug::Wand | Werkzeug::Mass => {
                let Some(a) = self.anker else {
                    self.anker = Some(pt);
                    return;
                };
                if dist(a, pt) < 1e-4 {
                    return;
                }
                if self.werkzeug == Werkzeug::Mass {
                    self.mass = Some((a, pt));
                    self.anker = None;
                } else {
                    m.waende.push(Wand {
                        id: m.id_frei("W"),
                        a,
                        b: pt,
                        ebene: self.ebene,
                        dicke: self.dicke,
                        hoehe: self.hoehe,
                        quelle: "Manuell gezeichnet".into(),
                        ..Default::default()
                    });
                    self.anker = Some(pt);
                    self.wahl(Some(m.waende.len() - 1), None);
                }
            }
            Werkzeug::Tuer | Werkzeug::Fenster => {
                let Some((k, x)) = wall else {
                    self.meldung = "Beide Laibungen auf derselben Wand wählen.".into();
                    return;
                };
                if m.waende[k].fixiert {
                    self.meldung = "Wand fixiert".into();
                    return;
                }
                let Some((j, first)) = self.fenster else {
                    self.fenster = Some((k, x));
                    self.meldung = "Zweite Laibung anklicken".into();
                    return;
                };
                self.fenster = None;
                if k != j {
                    self.meldung = "Zwei Punkte derselben Wand wählen".into();
                    return;
                }
                let id = m.id_frei(if self.werkzeug == Werkzeug::Tuer {
                    "T"
                } else {
                    "F"
                });
                let w = &mut m.waende[k];
                self.wahl(Some(k), Some(w.oeffnungen.len()));
                w.oeffnungen.push(Oeffnung {
                    id,
                    art: self.werkzeug.name().into(),
                    ab: x.min(first),
                    breite: (x - first).abs(),
                    anschlag: (self.werkzeug == Werkzeug::Tuer).then_some(Anschlag {
                        band_b: x < first,
                        umgekehrt: false,
                    }),
                    quelle: "Manuelle Laibungspunkte".into(),
                    ..Default::default()
                });
                self.eigenschaften = true;
            }
            _ => (),
        }
    }

    fn schnitt(&self, p: &Painter, r: Rect, m: &Modell, griffe: &mut griffe::Griffe) {
        if wandfuge::zeichnen(self, p, r, m) {
            return;
        }
        if zwischenpodest::zeichnen(self, p, r, m, griffe) {
            return;
        }
        let Some(w) = self.objekt(m) else {
            p.text(
                r.center(),
                Align2::CENTER_CENTER,
                crate::sprache::t("Wand im Grundriss wählen"),
                sem(13.),
                SUB,
            );
            return;
        };
        let Some(h) = m.wandhoehe(w) else {
            p.text(
                r.center(),
                Align2::CENTER_CENTER,
                crate::sprache::t("Wandhöhe offen"),
                sem(13.),
                WARNUNG,
            );
            return;
        };
        // Auch beim Ziehen des Wandkopfs bleiben Ursprung und Maßstab
        // bis zum Loslassen auf dem Stand vor dem Eingriff.
        let (breite, sichtbar) = griffe.rahmen.unwrap_or_else(|| griffe::schnittmass(w, h));
        let scale = ((r.width() - 119.).max(40.) / breite as f32)
            .min((r.height() - 120.).max(40.) / sichtbar as f32)
            * if self.teilen { 1. } else { self.zoom };
        let a = r.center()
            + if self.teilen { Vec2::ZERO } else { self.pan }
            + vec2(-breite as f32, sichtbar as f32) * scale * 0.5;
        let at = |s: f64, z: f64| a + vec2(s as f32, -z as f32) * scale;
        let wandfeld = Rect::from_two_pos(a, at(w.laenge(), h));
        if let Some(k) = self.wand {
            griffe.traeger(k, wandfeld.intersect(r));
            griffe.wand(self, m, k, r, wandfeld.center_top(), scale);
        }
        p.rect(
            wandfeld,
            0,
            Color32::from_rgb(215, 228, 231),
            Stroke::new(1.7_f32, INK),
            StrokeKind::Inside,
        );
        let mut open = 0;
        for (n, o) in w.oeffnungen.iter().enumerate() {
            if let Some(k) = self.wand {
                let lage = o.bruestung.zip(o.hoehe);
                let (uk, ok) = lage.map_or((0., 0.), |(u, h)| (u, u + h));
                griffe.schnitt(
                    self,
                    w,
                    (k, n),
                    r,
                    at(o.ab, uk),
                    at(o.ab + o.breite, ok),
                    scale,
                );
            }
            if let Some((b, height)) = o.bruestung.zip(o.hoehe) {
                let hole = Rect::from_two_pos(at(o.ab, b), at(o.ab + o.breite, b + height));
                p.rect(
                    hole,
                    0,
                    WHITE,
                    Stroke::new(
                        if self.loch == Some(n) {
                            2.4_f32
                        } else {
                            1.2_f32
                        },
                        TEAL,
                    ),
                    StrokeKind::Inside,
                );
                if hole.width() > 44. {
                    let text = if hole.height() > 48. && hole.width() > 67. {
                        format!(
                            "{}\n{}",
                            o.id,
                            format!("{:.2} × {:.2}", o.breite, height)
                                .replace('.', crate::sprache::dezimal())
                        )
                    } else {
                        o.id.clone()
                    };
                    p.text(hole.center(), Align2::CENTER_CENTER, text, sem(11.), TEAL);
                    if hole.bottom() + 16. < a.y && hole.width() > 55. {
                        p.text(
                            hole.center_bottom() + vec2(0., 2.),
                            Align2::CENTER_TOP,
                            crate::sprache::satz!("UK {b:.2}")
                                .replace('.', crate::sprache::dezimal()),
                            sem(11.),
                            INK,
                        );
                    }
                    if let Some(g) = m.ausbau.as_ref().map(|d| d.stil(&o.id, &o.art, w.ebene)) {
                        let anzahl = g.felder.unwrap_or(1);
                        for kk in 1..anzahl {
                            let x = hole.left() + hole.width() * kk as f32 / anzahl as f32;
                            for [ya, yb] in [
                                [hole.top(), hole.center().y - 16.],
                                [hole.center().y + 16., hole.bottom()],
                            ] {
                                if yb > ya {
                                    strecke(p, pos2(x, ya), pos2(x, yb), TEAL, 1.);
                                }
                            }
                        }
                    }
                }
                if !o.weiter_in.is_empty() {
                    p.text(
                        hole.center_top() - vec2(0., 3.),
                        Align2::CENTER_BOTTOM,
                        format!("↑ {}", o.weiter_in),
                        sem(11.),
                        WARNUNG,
                    );
                }
            } else {
                open += 1;
                strecke(p, at(o.ab, 0.), at(o.ab + o.breite, 0.), WARNUNG, 4.);
            }
        }
        if let Some(ix) = self.wand {
            for f in m
                .fortsetzungen()
                .unwrap_or_default()
                .get(&ix)
                .into_iter()
                .flatten()
            {
                let o = &m.waende[f.wand].oeffnungen[f.loch];
                let hole = Rect::from_two_pos(at(f.von, 0.), at(f.bis, f.hoehe));
                p.rect(
                    hole,
                    0,
                    WHITE,
                    Stroke::new(1.6_f32, WARNUNG),
                    StrokeKind::Inside,
                );
                if hole.width() > 34. {
                    p.text(
                        hole.center(),
                        Align2::CENTER_CENTER,
                        format!("↓ {}", o.id),
                        sem(11.),
                        WARNUNG,
                    );
                }
            }
        }
        if a.y + 29. < r.bottom() - if open > 0 { 27. } else { 0. } {
            let rect = mass(p, a, at(w.laenge(), 0.), w.laenge(), &m.einheit, -19.);
            if let Some(k) = self.wand.filter(|_| !w.fixiert) {
                griffe.masszahl(rect, geometrie::Ziel::Laenge(k));
            }
        }
        // Die Laufrichtung im Schnitt verläuft nach oben, das Außenmaß liegt links.
        if a.x > r.left() + 56. {
            let rect = mass(p, at(0., 0.), at(0., h), h, &m.einheit, 28.);
            if let Some(k) = self.wand.filter(|_| !w.fixiert && m.wandfuge(w).is_none()) {
                griffe.masszahl(rect, geometrie::Ziel::Wandhoehe(k));
            }
        }
        let kopf = crate::sprache::satz!(
            "{} · Ansicht A → B{}",
            w.id,
            m.wandfuss(w)
                .map_or(String::new(), |z| crate::sprache::satz!(
                    " · Fuß {z:+.3} {}",
                    m.einheit
                )
                .replace('.', crate::sprache::dezimal()))
        );
        let titel = if w.staffel.is_empty() {
            kopf
        } else {
            format!("{kopf} · {}", w.staffel)
        };
        // Oberhalb der Wand ist in der geteilten Ansicht nur eine Zeile frei.
        // Der Platz rechts gehört dem Maßmenü. Die Richtung A → B bleibt
        // auch bei einem verkürzten Titel am Blatt erkennbar.
        let breite = r.width()
            - if griffe.blatt.width() >= 128. {
                120.
            } else {
                24.
            };
        if breite >= 24. {
            let zeile = |wort| {
                let mut job = text::LayoutJob::simple_singleline(wort, sem(12.), INK);
                job.wrap = text::TextWrapping::truncate_at_width(breite);
                p.layout_job(job)
            };
            let mut galley = zeile(titel);
            if galley.elided {
                galley = zeile(format!("{} · A → B", w.id));
                if galley.elided {
                    galley = zeile(format!("A → B · {}", w.id));
                }
            }
            p.with_clip_rect(r).galley(
                r.left_top() + vec2(12., if r.height() < 130. { 6. } else { 10. }),
                galley,
                INK,
            );
        }
        if open > 0 {
            p.text(
                r.center_bottom() - vec2(0., 10.),
                Align2::CENTER_BOTTOM,
                crate::sprache::satz!("{open} Öffnungen ohne Höhenbeleg"),
                sem(12.),
                WARNUNG,
            );
        }
    }
    fn raum(&mut self, p: &Painter, r: Rect, m: &Modell, res: &Response, vorschau: bool) {
        let mut scene = std::mem::take(&mut self.bild);
        scene.zeigen(self, p, r, m, res, vorschau);
        self.bild = scene;
    }
    pub fn mit_relief(&self) -> bool {
        self.bild.umgebung.aktiv()
    }
    pub fn prueffarben(&self) -> bool {
        self.bild.prueffarben && self.sicht == Sicht::Raum && !self.mit_relief()
    }
    pub fn prueffarben_setzen(&mut self, an: bool) {
        self.fachansicht = an;
        self.bild.prueffarben = an;
        self.bild.umgebung = Umgebung::Aus;
        self.bild.roh = false;
        self.bild.einzeln = false;
        self.bild.schnitt = false;
        self.bild.dach_aus = false;
        self.bild.keller = an;
        self.bild.bildwinkel = 0.;
        self.teil = None;
        self.sicht = Sicht::Raum;
        self.werkzeug = Werkzeug::Auswahl;
        self.teilen = false;
        self.fit();
    }
    pub fn bildwinkel(&self) -> f32 {
        self.bild.bildwinkel
    }
    pub fn perspektive(&mut self) {
        self.fachansicht = true;
        self.bild.bildwinkel = 42.;
        self.bild.umgebung = Umgebung::Aus;
        self.sicht = Sicht::Raum;
        self.fit();
    }
    pub(crate) fn kameraoptionen(&mut self, ui: &mut Ui) {
        let aktiv = !self.mit_relief();
        ui.add_enabled_ui(aktiv, |ui| {
            let perspektive = aktiv && self.bild.bildwinkel > 0.;
            ui.horizontal(|ui| {
                if ui
                    .selectable_label(!perspektive, crate::sprache::t("Parallel"))
                    .clicked()
                {
                    self.bild.bildwinkel = 0.;
                    self.fit();
                }
                if ui
                    .selectable_label(perspektive, crate::sprache::t("Perspektive"))
                    .clicked()
                {
                    self.perspektive();
                }
            });
            if perspektive {
                ui.add(Slider::new(&mut self.bild.bildwinkel, 15.0..=72.0).suffix("°"))
                    .on_hover_text(crate::sprache::t(
                        "Bildwinkel um die Modellmitte. Die Maße bleiben unverändert.",
                    ));
            }
        });
        if !aktiv {
            ui.label(txt(
                "Gelände und Oberfläche verwenden eine Parallelprojektion.",
            ));
        }
    }
    pub fn relief(&mut self, oberflaeche: bool) {
        self.fachansicht = true;
        self.bild.prueffarben = false;
        if !self.mit_relief() {
            self.fit();
            self.blick = self.blick.max(0.66);
            self.zoom = 0.82;
        }
        if self.sonne() {
            self.fit();
            self.zoom = 0.82;
        }
        self.bild.umgebung = if oberflaeche {
            Umgebung::Oberflaeche
        } else {
            Umgebung::Gelaende
        };
        self.bild.einzeln = false;
        self.bild.schnitt = false;
        self.bild.roh = false;
        self.bild.keller = false;
        self.sicht = Sicht::Raum;
        self.werkzeug = Werkzeug::Auswahl;
        self.teilen = false;
    }
    pub(crate) fn relieftasten(&mut self, ui: &mut Ui) {
        if ui
            .selectable_label(
                !self.mit_relief() && !self.prueffarben(),
                crate::sprache::t("Modell"),
            )
            .clicked()
        {
            if self.prueffarben() {
                self.prueffarben_setzen(false);
            }
            if self.sonne() {
                self.fit();
            }
            self.bild.umgebung = Umgebung::Aus;
            self.fachansicht = false;
        }
        for (t, o) in [
            ("Gelände", Umgebung::Gelaende),
            ("Oberfläche", Umgebung::Oberflaeche),
        ] {
            if ui.selectable_label(self.bild.umgebung == o, t).clicked() {
                self.relief(o == Umgebung::Oberflaeche);
            }
        }
    }
    pub(crate) fn reliefoptionen(&mut self, ui: &mut Ui, aktiv: bool) {
        ui.separator();
        if ui
            .selectable_label(
                !self.mit_relief(),
                crate::sprache::t("Modell ohne Umgebung"),
            )
            .clicked()
        {
            if self.prueffarben() {
                self.prueffarben_setzen(false);
            }
            self.bild.umgebung = Umgebung::Aus;
            self.fit();
            ui.close_menu();
        }
        ui.add_enabled_ui(aktiv, |ui| {
            for (name, typ) in [
                ("Modell im Gelände", Umgebung::Gelaende),
                ("Oberflächenraster ohne Modell", Umgebung::Oberflaeche),
            ] {
                if ui
                    .selectable_label(self.bild.umgebung == typ, name)
                    .clicked()
                {
                    self.relief(typ == Umgebung::Oberflaeche);
                    ui.close_menu();
                }
            }
        });
        ui.separator();
    }
    pub fn raumoptionen(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            for (name, a) in [
                ("Vorne", 0.),
                ("Rechts", 90.),
                ("Hinten", 180.),
                ("Links", -90.),
            ] {
                if ui.button(name).clicked() {
                    self.drehung = (a as f32).to_radians();
                    self.blick = 0.075;
                    self.fit();
                }
            }
        });
        ui.add_enabled_ui(!self.mit_relief(), |ui| {
            ui.checkbox(
                &mut self.bild.einzeln,
                crate::sprache::t("Nur aktives Geschoss"),
            );
            ui.checkbox(
                &mut self.bild.roh,
                crate::sprache::t("Rohmodell ohne Ausbaudetails"),
            );
            ui.checkbox(
                &mut self.bild.keller,
                crate::sprache::t("Unter Gelände zeigen"),
            );
            ui.checkbox(
                &mut self.bild.dach_aus,
                crate::sprache::t("Dach ausblenden"),
            );
            ui.checkbox(
                &mut self.bild.schnitt,
                crate::sprache::t("Wände halbhoch schneiden"),
            );
        });
        if ui.button(crate::sprache::t("Standardansicht")).clicked() {
            self.bild.umgebung = Umgebung::Aus;
            self.bild.bildwinkel = 0.;
            self.drehung = 0.62;
            self.blick = 0.5;
            self.fit();
            ui.close_menu();
        }
    }
}

// Studium des Sonnenstands ist eine Ansicht. Erst "Im Projekt merken"
// übernimmt Zeit, Standort und Ausnahmen explizit in die Projektdaten.
impl Blatt {
    pub(crate) fn ausschnitt_setzen(&mut self, m: &Modell, ziel: super::raum::Blick) {
        self.fachansicht = true;
        use super::raum::{
            schatten::{aussen, aussenseite},
            Blick,
        };
        self.fit();
        self.bild.ganzes_umfeld = false;
        if ziel == Blick::Bauteil {
            if let Some(w) = self.objekt(m) {
                let n = m.platten(w.ebene).ok().and_then(|p| {
                    match self.loch.and_then(|i| w.oeffnungen.get(i)) {
                        Some(o) => aussen(w, o, &p),
                        None => aussenseite(w, 0., w.laenge(), &p),
                    }
                });
                if let Some(n) = n {
                    self.drehung = n[0].atan2(n[1]) as f32;
                    self.blick = 0.07;
                }
            }
            if self.sonne() {
                self.bild.freistellen = true;
            }
        } else if matches!(ziel, Blick::Strahl(_)) {
            self.bild.freistellen = false;
            self.blick = self.blick.max(0.65);
        }
        self.pruefblick = ziel;
    }
    pub(crate) fn ausschnitt_taste(&mut self, ui: &mut Ui, m: &Modell) {
        use super::raum::Blick;
        if self.wand.is_none() {
            return;
        }
        let nah = self.pruefblick == Blick::Bauteil;
        if ui
            .button(if nah {
                crate::sprache::t("Einpassen")
            } else if self.loch.is_some() {
                crate::sprache::t("Fenster im Detail")
            } else {
                crate::sprache::t("Wand im Detail")
            })
            .on_hover_text(crate::sprache::t(
                "Mit Umgebung der Auswahl vergrößern. Nur die Ansicht ändert sich.",
            ))
            .clicked()
        {
            self.ausschnitt_setzen(m, if nah { Blick::Modell } else { Blick::Bauteil })
        }
    }

    pub(crate) fn sonne(&self) -> bool {
        self.bild.umgebung == Umgebung::Sonne && self.sicht == Sicht::Raum
    }
    pub(crate) fn studie(&self, m: &Modell) -> super::sonne::Studie {
        self.bild
            .studie
            .as_ref()
            .or(m.sonne.as_ref())
            .cloned()
            .unwrap_or_default()
    }
    pub(crate) fn zeit_setzen(&mut self, studie: Option<super::sonne::Studie>) {
        self.bild.studie = studie;
    }
    pub(crate) fn freistellen(&self) -> bool {
        self.bild.freistellen
    }
    pub(crate) fn umfeld_einpassen(&mut self) {
        self.fit();
        self.bild.ganzes_umfeld = true;
    }
    pub(crate) fn ganzes_umfeld(&self) -> bool {
        self.bild.ganzes_umfeld
    }
    pub(crate) fn befund(&self) -> &super::raum::relief::Hinweis {
        &self.bild.geodaten
    }
    pub(crate) fn schatten(&mut self, fokus: bool) {
        if !self.sonne() {
            self.relief(false);
            self.bild.dach_aus = false;
            self.bild.umgebung = Umgebung::Sonne;
            self.bild.bildwinkel = 0.;
            self.teil = None;
            self.blick = self.blick.max(0.69);
            self.fit();
            self.zoom = if fokus { 1. } else { 0.51 };
        } else if self.bild.freistellen != fokus {
            self.fit();
            self.zoom = if fokus { 1. } else { 0.51 };
        }
        self.bild.freistellen = fokus;
        self.bild.ganzes_umfeld = false;
    }
}
