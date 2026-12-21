//! Der sichtbare Tiefenpuffer liefert die Treffer für das Zeichenblatt.
//! Eigene Kennungen gibt es nur in dieser Anzeige, nie im Bauteilnetz.
use super::*;

#[derive(Clone, Copy)]
pub(super) enum Objekt {
    Kein,
    Ebene(u16),
    Dach(u16),
}

impl Objekt {
    fn kennung(self) -> Option<usize> {
        match self {
            Self::Kein => None,
            Self::Ebene(i) => Some(DECKE - 1 - usize::from(i)),
            Self::Dach(i) => Some(DECKE - 513 - usize::from(i)),
        }
    }
}

pub(in crate::atelier) struct Abbildung {
    linse: Option<perspektive::Perspektive>,
    bounds: Rect,
    rechts: V,
    runter: V,
    tiefe: V,
    sz: [usize; 2],
    faktor: f32,
    null: Vec2,
}

impl Abbildung {
    pub(super) fn neu(s: &mut Szene, sz: [usize; 2], zoom: f32, pan: Vec2, px: f32) -> Self {
        let (faktor, null) = bildlage(sz, s.bounds, zoom, pan, px);
        for t in &mut s.dreiecke {
            if let Some(id) = t.griff.kennung() {
                t.id = id;
            }
        }
        Self {
            linse: s.linse,
            bounds: s.bounds,
            rechts: [s.cos, -s.sin, 0.],
            runter: [s.e * s.sin, s.e * s.cos, -s.b],
            tiefe: [s.b * s.sin, s.b * s.cos, s.e],
            sz,
            faktor,
            null,
        }
    }

    /// Die Vorschau verändert die Hülle. Bildmaßstab und Fluchtpunkt
    /// dürfen dem gezogenen Griff dabei nicht ausweichen.
    pub(super) fn festhalten(&self, s: &mut Szene) {
        s.bounds = self.bounds;
        let Some(l) = self.linse else { return };
        s.linse = Some(l);
        s.dreiecke.retain_mut(|t| {
            for p in &mut t.p {
                let d = minus(*p, l.mitte);
                if d[2] >= l.abstand * 0.999 {
                    return false;
                }
                let f = l.abstand / (l.abstand - d[2]);
                *p = d.map(|a| a * f);
            }
            true
        });
    }

    /// Bildpunkt, Tangente pro Modelleinheit und Tiefenänderung. Bei einer
    /// perspektivischen Ansicht ist der Weg auf dem Bildschirm nicht linear.
    pub(in crate::atelier) fn achse(
        &self,
        r: Rect,
        xy: Punkt,
        z: f64,
        achse: [f64; 3],
    ) -> Option<(Pos2, Vec2, f64, f32)> {
        let proj = |p| [dot(self.rechts, p), dot(self.runter, p), dot(self.tiefe, p)];
        let xyz = proj(punkt(xy, z));
        let v = proj(achse.map(|x| x as f32));
        let (q, f, tief) = if let Some(l) = self.linse {
            let d = minus(xyz, l.mitte);
            let nenner = l.abstand - d[2];
            if nenner <= l.abstand * 0.001 {
                return None;
            }
            (d, l.abstand / nenner, v[2] / nenner)
        } else {
            (xyz, 1., 0.)
        };
        let pixel = r.size() / vec2(self.sz[0] as f32, self.sz[1] as f32);
        let pos = r.min + (self.null + vec2(q[0], q[1]) * (self.faktor * f)) * pixel;
        let tangente = (vec2(v[0], v[1]) + vec2(q[0], q[1]) * tief) * (self.faktor * f) * pixel;
        (pos.is_finite() && tangente.is_finite()).then_some((
            pos,
            tangente,
            f64::from(tief),
            xyz[2],
        ))
    }

    fn sichtbar(&self, r: Rect, p: Pos2, ids: &[usize], id: usize) -> bool {
        if !r.contains(p) {
            return false;
        }
        let uv = (p - r.min) / r.size();
        let [w, h] = self.sz;
        let x = (uv.x * w as f32) as usize;
        let y = (uv.y * h as f32) as usize;
        let rand = (4. * w as f32 / r.width()).ceil().max(2.) as usize;
        (y.saturating_sub(rand)..(y + rand + 1).min(h)).any(|j| {
            let a = j * w + x.saturating_sub(rand);
            let b = j * w + (x + rand + 1).min(w);
            ids.get(a..b).is_some_and(|zeile| zeile.contains(&id))
        })
    }
}

impl RaumBild {
    pub(in crate::atelier) fn dach_am_punkt(&self, r: Rect, p: Pos2, k: usize) -> bool {
        self.griffbild.as_ref().is_some_and(|bild| {
            Objekt::Dach(k as u16)
                .kennung()
                .is_some_and(|id| bild.sichtbar(r, p, &self.ids, id))
        })
    }

    pub(in crate::atelier) fn ebene_am_punkt(&self, r: Rect, p: Pos2, k: usize) -> bool {
        self.griffbild.as_ref().is_some_and(|bild| {
            Objekt::Ebene(k as u16)
                .kennung()
                .is_some_and(|id| bild.sichtbar(r, p, &self.ids, id))
        })
    }

    pub(in crate::atelier) fn wand_am_punkt(
        &self,
        r: Rect,
        p: Pos2,
        k: usize,
        j: Option<usize>,
    ) -> bool {
        let id = j.map_or(k, |j| OEFFNUNG + k * 1024 + j);
        self.griffbild
            .as_ref()
            .is_some_and(|bild| bild.sichtbar(r, p, &self.ids, id))
    }
}
