//! Orientierung zur Auswahl und zu den Ergebnissen des Strahlentests.
//! Die Markierungen liegen auf der Arbeitsfläche, außerhalb der Berechnung.
use super::*;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum Blick {
    #[default]
    Modell,
    Bauteil,
    Strahl(Option<String>),
}
#[derive(Clone)]
struct Strecke {
    von: Pos2,
    bis: Pos2,
    name: String,
}
pub(super) struct Marke {
    name: String,
    id: usize,
    box2d: Rect,
    ursache: Option<Strecke>,
    verdeckt: bool,
}
impl Marke {
    pub(super) fn neu(
        m: &Modell,
        b: &Blatt,
        s: &mut Szene,
        info: &relief::Hinweis,
    ) -> Option<Self> {
        let i = b.wand?;
        let w = m.waende.get(i)?;
        let (id, kennung) = match b.loch {
            Some(j) => (OEFFNUNG + i * 1024 + j, &w.oeffnungen.get(j)?.id),
            None => (i, &w.id),
        };
        let mut box2d = Rect::NOTHING;
        for t in s.dreiecke.iter().filter(|t| t.id == id) {
            for [x, y, _] in t.p {
                box2d.extend_with(pos2(x, y))
            }
        }
        if !box2d.is_finite() || box2d.is_negative() {
            return None;
        }
        let mut name = kennung.clone();
        let ergebnis = info
            .ergebnis
            .as_ref()
            .and_then(|e| e.fenster.iter().find(|f| f.id == id).map(|f| (e, f)));
        if let Some((e, f)) = ergebnis {
            if let Some(k) = f.direkt {
                name.push_str(&format!(
                    " · {:.0} % Sonne",
                    k as f64 * 100. / e.punkte_pro_oeffnung as f64
                ));
            } else {
                name.push_str(" · offen")
            }
        }
        let ursache = if let (Blick::Strahl(wer), Some((_, f))) = (&b.pruefblick, ergebnis) {
            let h = match wer {
                Some(q) => f.ursachen.iter().find(|a| &a.name == q),
                None => f
                    .ursachen
                    .iter()
                    .find(|a| a.umgebung)
                    .or_else(|| f.ursachen.first()),
            };
            let proj = |v: [f64; 3]| {
                let [x, y, _] = s.proj(v.map(|n| n as f32));
                pos2(x, y)
            };
            h.map(|h| Strecke {
                von: proj(h.von),
                bis: proj(h.bis),
                name: format!("{} · {:.2} m", h.name, h.laenge_m),
            })
        } else {
            None
        };
        if b.rahmen.is_none() && b.pruefblick != Blick::Modell {
            let mut r = box2d;
            if let Some(g) = &ursache {
                r.extend_with(g.von);
                r.extend_with(g.bis);
                s.bounds = r.expand((r.width().max(r.height()) * 0.28).max(1.));
            } else {
                s.bounds = r.expand((r.width().max(r.height()) * 0.95).max(0.65));
            }
        }
        Some(Self {
            name,
            id,
            box2d,
            ursache,
            verdeckt: false,
        })
    }
    pub(super) fn projiziere(
        &mut self,
        s: &Szene,
        sz: [usize; 2],
        b: &Blatt,
        px: f32,
        ids: &[usize],
    ) {
        // Dieselbe Projektion wie für das Modell verwenden, dann nur noch mit
        // normierten Bildkoordinaten zeichnen. Das Blatt kann verschoben sein.
        let (sc, mitte) = bildlage(sz, s.bounds, b.zoom, b.pan, px);
        let full = vec2(sz[0] as f32, sz[1] as f32);
        let ort = |p: Pos2| ((mitte + p.to_vec2() * sc) / full).to_pos2();
        self.box2d = Rect::from_min_max(ort(self.box2d.min), ort(self.box2d.max));
        if let Some(g) = &mut self.ursache {
            g.von = ort(g.von);
            g.bis = ort(g.bis);
        }
        self.verdeckt = !ids.contains(&self.id);
    }
    pub(super) fn zeichne(&self, p: &Painter, r: Rect, oben: f32) {
        if r.width() < 265. || r.height() < 220. {
            return;
        }
        let innen = Rect::from_min_max(r.min + vec2(8., oben + 16.), r.max - vec2(8., 58.));
        if innen.width() < 100. || innen.height() < 84. {
            return;
        }
        let ort = |x: Pos2| r.min + x.to_vec2() * r.size();
        let a = Rect::from_min_max(ort(self.box2d.min), ort(self.box2d.max)).expand(4.);
        let ab = a.intersect(innen);
        if ab.is_negative() && self.ursache.is_none() {
            return;
        }
        let weiss = Color32::WHITE;
        let grund = Color32::from_rgb(15, 35, 54);
        let akzent = Color32::from_rgb(2, 166, 182);
        let linie = |von: Pos2, bis: Pos2, c: Color32| {
            p.line_segment([von, bis], (3.75, weiss));
            p.line_segment([von, bis], (1.75, c));
        };
        let zeiger = |ort: Pos2, label: &str, farbe: Color32, richtung: f32, seite: f32| {
            if !innen.contains(ort) {
                return;
            }
            let kurz = if label.chars().count() > 56 {
                format!("{}…", label.chars().take(55).collect::<String>())
            } else {
                label.to_owned()
            };
            let g = p.layout(kurz, sem(12.), weiss, (innen.width() * 0.48).min(248.));
            let size = g.size() + vec2(18., 10.);
            if size.y > innen.height() || size.x > innen.width() {
                return;
            }
            let v = ort
                + vec2(
                    seite * (38. + size.x * 0.5),
                    richtung * (37. + size.y * 0.5),
                );
            let k = innen.shrink2(size * 0.5);
            let d = Rect::from_center_size(k.clamp(v), size);
            linie(ort, d.clamp(ort), farbe);
            p.circle(ort, 4.4, farbe, (1.6, weiss));
            p.rect_filled(d, 5., grund);
            p.rect_stroke(d, 5., (1.0_f32, weiss), StrokeKind::Outside);
            p.galley(d.min + vec2(9., 5.), g, weiss);
        };
        if !ab.is_negative()
            && (a.width() < innen.width() * 0.9 || a.height() < innen.height() * 0.9)
        {
            let rand = a.intersect(r.shrink(5.));
            let v = rand.width().min(rand.height()).clamp(5., 33.) / 3.;
            for (p0, sx, sy) in [
                (rand.left_top(), 1., 1.),
                (rand.left_bottom(), 1., -1.),
                (rand.right_top(), -1., 1.),
                (rand.right_bottom(), -1., -1.),
            ] {
                linie(p0, p0 + vec2(sx * v, 0.), akzent);
                linie(p0, p0 + vec2(0., sy * v), akzent);
            }
        }
        let mut links = a.center().x > innen.center().x;
        let mut oben = a.center().y > innen.center().y;
        let mut start = ab.center();
        if let Some(g) = &self.ursache {
            let ziel = ort(g.bis);
            let gelb = Color32::from_rgb(231, 137, 19);
            start = ort(g.von);
            links = ziel.x >= start.x;
            oben = ziel.y >= start.y;
            linie(start, ziel, gelb);
            zeiger(
                ziel,
                &g.name,
                gelb,
                if oben { 1. } else { -1. },
                if links { 1. } else { -1. },
            );
        } else if !ab.is_negative() {
            start.x = if links { ab.left() } else { ab.right() };
            start.y = if oben { ab.top() } else { ab.bottom() };
        }
        let t = if self.verdeckt {
            format!("{} · verdeckt", self.name)
        } else {
            self.name.clone()
        };
        zeiger(
            start,
            &t,
            akzent,
            if oben { -1. } else { 1. },
            if links { -1. } else { 1. },
        );
    }
}
