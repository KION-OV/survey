//! Anker liegen an vorhandenen Körpern. Die Darstellung liefert den Ort
//! des Griffs, der Zahlenwert kommt immer aus der Entwurfsgeometrie.
use super::*;

const HOCH: [f64; 3] = [0., 0., 1.];

#[derive(Clone, Copy)]
struct Anker {
    ort: Pos2,
    spur: Spur,
    tiefe: f32,
}

impl Anker {
    fn neu(b: &Blatt, r: Rect, xy: Punkt, z: f64, achse: [f64; 3]) -> Option<Self> {
        let bild = b.bild.griffbild.as_ref()?;
        let (ort, v, tiefe, tiefe_bild) = bild.achse(r, xy, z, achse)?;
        // Bei einer fast axialen Ansicht bliebe der Griff am selben
        // Bildpunkt. Die exakte Eingabe bleibt über „Maße“ erreichbar.
        if !r.shrink(5.).contains(ort) || v.length_sq() < 1e-6 {
            return None;
        }
        Some(Self {
            ort,
            spur: Spur::Linie { v, tiefe },
            tiefe: tiefe_bild,
        })
    }

    fn merken(self, ziel: &mut Option<Self>) {
        if ziel.is_none_or(|a| a.tiefe < self.tiefe) {
            *ziel = Some(self);
        }
    }
}

impl Griffe {
    pub(super) fn daecher_sichtbar(b: &Blatt, m: &Modell) -> bool {
        (b.sicht == Sicht::Hoehen
            || b.sicht == Sicht::Raum && !b.bild.dach_aus && !b.bild.einzeln && !b.bild.schnitt)
            && m.ebenen.iter().all(|e| e.z.is_some())
    }

    pub(in crate::atelier::zeichnung) fn raum(&mut self, b: &Blatt, m: &Modell, r: Rect) {
        if !self.aktiv || b.bild.griffbild.is_none() {
            return;
        }
        if b.sicht == Sicht::Hoehen || !b.bild.schnitt {
            if let Some((k, w)) = b.wand.and_then(|k| Some((k, m.waende.get(k)?))) {
                if !w.fixiert {
                    self.bauteil(b, m, r, k, w);
                }
            }
        }
        if Self::daecher_sichtbar(b, m) {
            for (i, d) in m.dachlagen().iter().enumerate() {
                if b.hoehenfilter(m).is_some_and(|s| s != d.staffel) {
                    continue;
                }
                let mut unten = None;
                let mut oben = None;
                // Auch beim gedrehten Walm die tatsächlichen Kanten und beim
                // Zeltdach den einzelnen gemeinsamen Firstpunkt verwenden.
                for s in d.seiten() {
                    for (&u, &v) in s.ring.iter().zip(s.ring.iter().cycle().skip(1)) {
                        for t in [0.5, 0.25, 0.75, 0.] {
                            let p = mix(u, v, t);
                            let z = s.hoehe(d, p);
                            let Some(a) = Anker::neu(b, r, p, z, HOCH) else {
                                continue;
                            };
                            if !b.bild.dach_am_punkt(r, a.ort, i) {
                                continue;
                            }
                            if (z - d.traufe).abs() <= 1e-8 {
                                a.merken(&mut unten);
                            } else if (z - d.traufe - s.hoch).abs() <= 1e-8 {
                                a.merken(&mut oben);
                            }
                        }
                    }
                }
                if let Some(a) = oben {
                    self.griff(Ziel::First(i), a.ort, r, a.spur, "First");
                }
                if let Some(a) = unten {
                    self.griff(
                        Ziel::Traufe(i),
                        a.ort,
                        r,
                        a.spur,
                        if d.art == "Flach" { "Dach" } else { "Traufe" },
                    );
                }
            }
        }
        self.geschoss(b, m, r);
    }

    fn geschoss(&mut self, b: &Blatt, m: &Modell, r: Rect) {
        let k = b.ebene;
        let Some(e) = m.ebenen.get(k) else { return };
        let Some(z) = e.z else { return };
        // Ein Plattenversatz bleibt an seinen eigenen Bezug gebunden.
        if b.hoehenfilter(m).is_some_and(|s| !s.is_empty()) {
            return;
        }
        let mut fuss = None;
        let mut licht = None;
        for pl in m
            .platten(k)
            .unwrap_or_default()
            .iter()
            .filter(|p| p.staffel.is_empty())
        {
            for (&u, &v) in pl.ring.iter().zip(pl.ring.iter().cycle().skip(1)) {
                for xy in [u, mix(u, v, 0.5)] {
                    if let Some(a) = Anker::neu(b, r, xy, z, HOCH) {
                        if b.bild.ebene_am_punkt(r, a.ort, k) {
                            a.merken(&mut fuss);
                        }
                    }
                }
            }
        }
        for (i, w) in m
            .waende
            .iter()
            .enumerate()
            .filter(|(_, w)| w.ebene == k && w.staffel.is_empty())
        {
            for p in [mix(w.a, w.b, 0.5), w.a, w.b] {
                if let Some(a) = Anker::neu(b, r, p, z, HOCH) {
                    if b.bild.wand_am_punkt(r, a.ort, i, None) {
                        a.merken(&mut fuss);
                    }
                }
                if w.hoehe.is_none() && m.wandfuge(w).is_none() {
                    if let Some(a) = e.hoehe.and_then(|h| Anker::neu(b, r, p, z + h, HOCH)) {
                        if b.bild.wand_am_punkt(r, a.ort, i, None) {
                            a.merken(&mut licht);
                        }
                    }
                }
            }
        }
        if let Some(a) = fuss {
            self.griff(Ziel::Fuss(k), a.ort, r, a.spur, "Fußboden");
        }
        if let Some(a) = licht {
            self.griff(Ziel::Licht(k), a.ort, r, a.spur, "Lichte Höhe");
        }
    }

    fn bauteil(&mut self, b: &Blatt, m: &Modell, r: Rect, k: usize, w: &Wand) {
        let Some(z) = m.wandfuss(w) else { return };
        let l = w.laenge();
        let achse = [(w.b[0] - w.a[0]) / l, (w.b[1] - w.a[1]) / l, 0.];
        let anker = |s: f64, h: f64, richtung, loch| {
            let p = w.punkt(s);
            let mut bester = None;
            let mut pruefe = |xy| {
                if let Some(a) = Anker::neu(b, r, xy, z + h, richtung) {
                    if b.bild.wand_am_punkt(r, a.ort, k, loch) {
                        a.merken(&mut bester);
                    }
                }
            };
            pruefe(p);
            if let Some(t) = w.dicke {
                for d in [t * 0.5, -t * 0.5] {
                    pruefe([p[0] - achse[1] * d, p[1] + achse[0] * d]);
                }
            }
            bester
        };
        if let Some((j, o)) = b.loch.and_then(|j| Some((j, w.oeffnungen.get(j)?))) {
            let Some((u, h)) = o.bruestung.zip(o.hoehe) else {
                return;
            };
            let x = o.ab + o.breite * 0.5;
            for (rand, s, hoehe, v) in [
                (Kante::Anfang, o.ab, u + h * 0.5, achse),
                (Kante::Ende, o.ab + o.breite, u + h * 0.5, achse),
                (Kante::Unterkante, x, u, HOCH),
                (Kante::Sturz, x, u + h, HOCH),
            ] {
                if let Some(a) = anker(s, hoehe, v, Some(j)) {
                    self.griff(Ziel::Oeffnung(k, j, rand), a.ort, r, a.spur, "");
                }
            }
        } else if m.wandfuge(w).is_none()
            && !m.ausbau.as_ref().is_some_and(|stil| {
                stil.ans_dach
                    .iter()
                    .any(|id| id == &w.id || id == "*" && w.ebene + 1 == m.ebenen.len())
            })
        {
            if let Some(a) = m.wandhoehe(w).and_then(|h| anker(0.5 * l, h, HOCH, None)) {
                self.griff(Ziel::Wandhoehe(k), a.ort, r, a.spur, "Wand");
            }
        }
    }
}
