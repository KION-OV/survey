//! Gemeinsame Tiefenprüfung für Wandsegmente, Öffnungen und freie Dachflächen.
//! Die Auswahl liest dieselbe sichtbare Fläche wie das Bild.
use super::ausbau::{rgb, Ausbau, Detail, Gruppe};
use super::{zeichnung::Blatt, Modell, Punkt};
use crate::design::{sem, PAPER, SUB, TEAL, WARNUNG};
use eframe::egui::*;
pub(crate) mod ausgabe;
pub(crate) mod begehung;
pub(crate) mod bildnetz;
pub(crate) mod dachvergleich;
mod durchgang;
pub(crate) mod fassade;
pub(crate) mod fensterstand;
pub(crate) mod gemeinsam;
mod griffbild;
mod hoehen;
mod perspektive;
pub(crate) mod relief;
pub(crate) mod schatten;
mod sonnig;
mod spur;
use fassade::*;
pub(crate) use spur::Blick;

#[derive(Default)]
pub(super) struct RaumBild {
    schluessel: String,
    tex: Option<TextureHandle>,
    ids: Vec<usize>,
    pub dach_aus: bool,
    pub einzeln: bool,
    pub schnitt: bool,
    pub roh: bool,
    pub keller: bool,
    pub umgebung: relief::Umgebung,
    pub bildwinkel: f32,
    pub(super) geodaten: relief::Hinweis,
    pub(super) studie: Option<super::sonne::Studie>,
    pub(super) freistellen: bool,
    pub(super) ganzes_umfeld: bool,
    pub(super) prueffarben: bool,
    offen: usize,
    leer: bool,
    hoehenrahmen: Option<Rect>,
    auswahl: Option<spur::Marke>,
    pub(super) griffbild: Option<griffbild::Abbildung>,
}
type V = [f32; 3];
/// Vermindert den Darstellungsunterschied zwischen zwei Aufnahmen. Beide Bilder
/// erhalten dieselbe projizierte Hülle relativ zur gemeinsamen Hausnummer.
pub(crate) struct Huelle {
    punkte: Vec<V>,
    null: V,
}
impl Huelle {
    pub fn neu(m: &Modell, null: Punkt) -> Self {
        let mut s = Szene::kamera(0., 1., 1., 0.);
        s.keller = true;
        s.geometrie(m, &Blatt::default(), false, false, false);
        let mut punkte = s
            .dreiecke
            .into_iter()
            .flat_map(|t| t.welt)
            .collect::<Vec<_>>();
        punkte.sort_unstable_by(|a, b| {
            a[0].total_cmp(&b[0])
                .then(a[1].total_cmp(&b[1]))
                .then(a[2].total_cmp(&b[2]))
        });
        punkte.dedup();
        Self {
            punkte,
            null: punkt(null, 0.),
        }
    }
    fn ansicht(&self, b: &Blatt, z: f32) -> (Vec2, Rect) {
        let (s, c) = b.drehung.sin_cos();
        let (e, v) = if b.sicht == super::zeichnung::Sicht::Hoehen {
            (0., 1.)
        } else {
            b.blick.sin_cos()
        };
        let sz = Szene::kamera(s, c, e, v);
        let [x, y, _] = sz.proj([self.null[0], self.null[1], z]);
        let mut rahmen = Rect::NOTHING;
        for &p in &self.punkte {
            let [u, w, _] = sz.proj(p);
            rahmen.extend_with(pos2(u - x, w - y));
        }
        (vec2(x, y), rahmen)
    }
    pub fn abgleichen([a, b]: &[Self; 2], l: &mut Blatt, r: &mut Blatt, z: [f32; 2]) {
        let (u, links) = a.ansicht(l, z[0]);
        let (v, rechts) = b.ansicht(r, z[1]);
        let beide = links.union(rechts);
        l.rahmen = beide.is_positive().then(|| beide.translate(u));
        r.rahmen = beide.is_positive().then(|| beide.translate(v));
    }
}
const NICHTS: usize = usize::MAX;
const DECKE: usize = usize::MAX - 1;
const OEFFNUNG: usize = 20000;
const DETAIL: usize = 20_000_000;
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
enum Material {
    Putz,
    Glas,
    Holz,
    Metall,
    Dach,
    Stein,
}
struct Dreieck {
    p: [V; 3],
    farbe: Color32,
    welt: [V; 3],
    roh: Color32,
    material: Material,
    id: usize,
    gruppe: u32,
    griff: griffbild::Objekt,
}
struct Szene {
    linse: Option<perspektive::Perspektive>,
    sonne: Option<super::sonne::Sonnenstand>,
    freistellen: bool,
    umfeld: relief::umgebung::Umfeld,
    sin: f32,
    cos: f32,
    e: f32,
    b: f32,
    licht: [f32; 3],
    dreiecke: Vec<Dreieck>,
    bauteilnamen: Vec<String>,
    /// Semantische Zuordnung der Körper parallel zu den Beschriftungen.
    gruppen: Vec<gemeinsam::Gruppe>,
    /// Keine Ersatzhöhen oder abgeleiteten Plattendicken in der Messansicht.
    messansicht: bool,
    /// Im Körpernetz tragen Geschossplatten und Treppen dieselbe Flächenkennung.
    /// Die Gruppennummer trennt sie auch ohne Auswertung der Beschriftung.
    treppengruppen: Vec<(usize, u32)>,
    bounds: Rect,
    offen: usize,
    material: Material,
    ebene: Option<f32>,
    gelände: Color32,
    roh: bool,
    keller: bool,
    ohne_wandannahmen: bool,
    wandtiefen: Vec<Option<f64>>,
}
fn punkt(a: Punkt, z: f64) -> V {
    [a[0] as f32, a[1] as f32, z as f32]
}
fn minus(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn kreuz(a: V, b: V) -> V {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn dot(a: V, b: V) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn farbe(c: Color32, k: f32) -> Color32 {
    Color32::from_rgb(
        (c.r() as f32 * k) as u8,
        (c.g() as f32 * k) as u8,
        (c.b() as f32 * k) as u8,
    )
}
impl Szene {
    fn platte(
        &mut self,
        umriss: &[Punkt],
        z: impl Fn(Punkt) -> f64,
        d: f64,
        loecher: &[(Punkt, Punkt)],
        oben: Color32,
        seite: Color32,
    ) {
        let to_v = |p: Punkt| punkt(p, z(p));
        if loecher.is_empty() {
            self.koerper(umriss.iter().copied().map(to_v).collect(), d, oben, seite);
            return;
        }
        // Vertikale Streifen an jeder Ecke schneiden. Der Gerade/U-Treppenlauf
        // nutzt den gleichen rechteckigen Deckendurchbruch wie die Übergabe.
        let mut ringe = vec![umriss.to_owned()];
        for &(a, b) in loecher {
            ringe.push(super::rechteck(a, b));
        }
        let mut cuts = ringe.iter().flatten().map(|p| p[0]).collect::<Vec<_>>();
        cuts.sort_by(f64::total_cmp);
        cuts.dedup();
        let mut kanten = Vec::new();
        for ring in &ringe {
            for (&a, &b) in ring.iter().zip(ring.iter().cycle().skip(1)) {
                kanten.push((a, b));
                if d > 0. {
                    self.quad(
                        [to_v(a), to_v(b), punkt(b, z(b) - d), punkt(a, z(a) - d)],
                        seite,
                        DECKE,
                    );
                }
            }
        }
        for xs in cuts.windows(2) {
            let (x, u) = (xs[0], xs[1]);
            let mid = (x + u) * 0.5;
            let mut rows = Vec::new();
            for &(a, b) in &kanten {
                if a[0].min(b[0]) < mid && a[0].max(b[0]) > mid {
                    let y = |x: f64| a[1] + (b[1] - a[1]) * (x - a[0]) / (b[0] - a[0]);
                    rows.push((y(mid), y(x), y(u)));
                }
            }
            rows.sort_by(|a, b| a.0.total_cmp(&b.0));
            for t in rows.chunks_exact(2) {
                self.quad(
                    [
                        to_v([x, t[0].1]),
                        to_v([u, t[0].2]),
                        to_v([u, t[1].2]),
                        to_v([x, t[1].1]),
                    ],
                    oben,
                    DECKE,
                );
            }
        }
    }
    fn proj(&self, [x, y, z]: V) -> V {
        let d = self.sin * x + self.cos * y;
        [
            self.cos * x - self.sin * y,
            self.e * d - self.b * z,
            self.b * d + self.e * z,
        ]
    }
    fn tri(&mut self, pts: [V; 3], c: Color32, id: usize) {
        if self.dreiecke.len() > 360000 {
            return;
        }
        if let Some(z) = self.ebene {
            if pts.iter().all(|p| p[2] < z) {
                return;
            }
            if pts.iter().any(|p| p[2] < z) {
                let mut top = Vec::with_capacity(4);
                for j in 0..3 {
                    let a = pts[j];
                    let b = pts[(j + 1) % 3];
                    if a[2] >= z {
                        top.push(a);
                    }
                    if (a[2] >= z) != (b[2] >= z) {
                        let f = (z - a[2]) / (b[2] - a[2]);
                        top.push([a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f, z]);
                    }
                }
                for j in 2..top.len() {
                    self.dreieck([top[0], top[j - 1], top[j]], c, id);
                }
                return;
            }
        }
        self.dreieck(pts, c, id);
    }
    fn dreieck(&mut self, pts: [V; 3], c: Color32, id: usize) {
        let n = kreuz(minus(pts[1], pts[0]), minus(pts[2], pts[0]));
        let d = dot(n, n).sqrt();
        if d < 1e-12 {
            return;
        }
        let mut bright = dot(n, self.licht) / d;
        let v = [self.b * self.sin, self.b * self.cos, self.e];
        if dot(n, v) < 0. {
            bright = -bright;
        }
        let light = 0.81 + 0.22 * bright;
        let p = pts.map(|a| self.proj(a));
        for [x, y, _] in p {
            self.bounds.extend_with(pos2(x, y));
        }
        self.dreiecke.push(Dreieck {
            p,
            farbe: farbe(c, light),
            roh: c,
            welt: pts,
            material: self.material,
            griff: griffbild::Objekt::Kein,
            gruppe: if id == DECKE {
                self.bauteilnamen.len() as u32
            } else {
                0
            },
            id,
        });
    }
    fn quad(&mut self, [a, b, c, d]: [V; 4], farbe: Color32, id: usize) {
        self.tri([a, b, c], farbe, id);
        self.tri([a, c, d], farbe, id);
    }
    fn koerper(&mut self, pts: Vec<V>, tiefe: f64, oben: Color32, seite: Color32) {
        let n = pts.len();
        if n < 3 {
            return;
        }
        for (i, p) in pts.iter().enumerate() {
            let q = pts[(i + 1) % n];
            let unten = |a: V| [a[0], a[1], a[2] - tiefe as f32];
            if tiefe > 0. {
                self.quad([*p, q, unten(q), unten(*p)], seite, DECKE);
            }
        }
        // Ohren der Grundkontur abtrennen. Auch konkave Geschossumrisse bleiben ausgespart.
        let mut ids = (0..n).collect::<Vec<_>>();
        let mut area = 0.;
        let orient =
            |a: V, b: V, p: V| (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]);
        for i in 0..n {
            area += orient([0.; 3], pts[i], pts[(i + 1) % n]);
        }
        if area < 0. {
            ids.reverse();
        }
        while ids.len() > 2 {
            let k = ids.len();
            let mut found = false;
            for i in 0..k {
                let [a, b, c] = [ids[(i + k - 1) % k], ids[i], ids[(i + 1) % k]];
                let [x, y, z] = [pts[a], pts[b], pts[c]];
                let d = orient(x, y, z);
                if d.abs() < 1e-10 {
                    ids.remove(i);
                    found = true;
                    break;
                }
                if d < 0.
                    || ids.iter().copied().any(|j| {
                        let p = pts[j];
                        ![a, b, c].contains(&j)
                            && orient(x, y, p) >= 0.
                            && orient(y, z, p) >= 0.
                            && orient(z, x, p) >= 0.
                    })
                {
                    continue;
                }
                self.tri([x, y, z], oben, DECKE);
                if tiefe > 0. {
                    self.tri(
                        [x, z, y].map(|p| [p[0], p[1], p[2] - tiefe as f32]),
                        seite,
                        DECKE,
                    );
                }
                ids.remove(i);
                found = true;
                break;
            }
            if !found {
                break;
            }
        }
    }
    fn geometrie(&mut self, m: &Modell, b: &Blatt, einzeln: bool, dach_aus: bool, schnitt: bool) {
        let sichtbar = |k: usize| !einzeln || k == b.ebene;
        let ziel = b.hoehenfilter(m);
        let passt = |teil: &str| ziel.is_none_or(|s| s == teil);
        let standard = Ausbau::default();
        let stil = if self.roh {
            &standard
        } else {
            m.ausbau.as_ref().unwrap_or(&standard)
        };
        // Die Geometrie, die Strahlprüfung und die 3D-Ausgabe verwenden
        // dieselbe Tiefe. Die Vergleichsoption entfernt nur grafische Ansätze.
        self.wandtiefen = m
            .waende
            .iter()
            .map(|w| {
                w.dicke.or_else(|| {
                    if self.ohne_wandannahmen {
                        None
                    } else {
                        stil.stil(&w.id, "Wand", w.ebene).tiefe
                    }
                })
            })
            .collect();
        let stein = ton(&stil.putz, [233, 228, 215]);
        let unter = ton(&stil.decke, [208, 206, 198]);
        let weiter = m.fortsetzungen().unwrap_or_default();
        self.gelände = ton(&stil.boden, [231, 233, 229]);
        if !self.keller && !einzeln && !schnitt {
            self.ebene = stil.horizont.map(|z| z as f32);
        }
        self.material = Material::Stein;
        for (k, e) in m.ebenen.iter().enumerate() {
            if !sichtbar(k) {
                continue;
            }
            if self.messansicht && e.z.is_none() {
                self.offen += usize::from(!e.kontur.is_empty());
                continue;
            }
            let Ok(platten) = m.platten(k) else {
                self.offen += 1;
                continue;
            };
            for platte in platten {
                if !passt(&platte.staffel) {
                    continue;
                }
                let z = platte.z;
                let holes = m
                    .treppen
                    .iter()
                    .filter(|t| t.ebene + 1 == k && t.staffel == platte.staffel)
                    .map(|t| t.loch())
                    .collect::<Vec<_>>();
                let beginn = self.dreiecke.len();
                let teil = if platte.staffel.is_empty() {
                    &m.hauptteil
                } else {
                    &platte.staffel
                };
                self.gruppen
                    .push(gemeinsam::Gruppe::Geschoss(k, platte.staffel.clone()));
                self.bauteilnamen.push(format!(
                    "Geschossplatte · {}{}",
                    e.name,
                    if teil.is_empty() {
                        String::new()
                    } else {
                        format!(" · {teil}")
                    }
                ));
                self.platte(
                    &platte.ring,
                    |_| z,
                    e.aufbau.as_ref().map_or_else(
                        || {
                            if self.roh || self.messansicht || k == 0 {
                                return 0.;
                            }
                            let e0 = &m.ebenen[k - 1];
                            e0.z.zip(e0.hoehe).map_or(0., |(base, h)| {
                                let d = e.z.unwrap_or(0.) - base - h;
                                if d > 0. && d < h * 0.35 {
                                    d
                                } else {
                                    0.
                                }
                            })
                        },
                        |a| a.roh + a.aufbau,
                    ),
                    &holes,
                    Color32::from_rgb(240, 237, 221),
                    unter,
                );
                for (&oben, stellen) in &weiter {
                    let w = &m.waende[oben];
                    if w.ebene != k || w.staffel != platte.staffel {
                        continue;
                    }
                    let t = self.wandtiefen[oben].unwrap_or(0.) * 0.5;
                    for f in stellen {
                        let unten = &m.waende[f.wand];
                        let o = &unten.oeffnungen[f.loch];
                        let u = self.wandtiefen[f.wand].unwrap_or(0.) * 0.5;
                        let rand = o.breite.min(o.hoehe.unwrap_or(0.)) * 0.051;
                        self.laibung_freistellen(beginn, w, f.von, f.bis, t.max(u).max(rand));
                    }
                }
                if platte.staffel.is_empty() {
                    for t in &mut self.dreiecke[beginn..] {
                        t.griff = griffbild::Objekt::Ebene(k as u16);
                    }
                }
            }
        }
        for (i, t) in m
            .teilgeschosse
            .iter()
            .enumerate()
            .filter(|(_, t)| sichtbar(t.ebene) && passt("") && m.teilbezug(t).is_none())
        {
            self.gruppen.push(gemeinsam::Gruppe::Teil(i));
            self.bauteilnamen.push(format!("Teilgeschoss · {}", t.name));
            self.koerper(
                t.kontur.iter().map(|p| punkt(*p, t.z)).collect(),
                0.,
                Color32::from_rgb(205, 226, 223),
                unter,
            );
        }
        for (i, t) in m.treppen.iter().enumerate() {
            if !sichtbar(t.ebene) || !passt(&t.staffel) {
                continue;
            }
            let Some((a, z)) = m.ebenen[t.ebene].z.zip(m.ebenen[t.ebene + 1].z) else {
                self.offen += 1;
                continue;
            };
            self.gruppen.push(gemeinsam::Gruppe::Treppe(i));
            self.bauteilnamen
                .push(format!("Treppe {} · {}", i + 1, m.ebenen[t.ebene].name));
            self.treppengruppen
                .push((i, self.bauteilnamen.len() as u32));
            let st = (z - a) / t.steigungen as f64;
            let a = a + m.dz(&t.staffel);
            for (j, p) in t.stufen().into_iter().enumerate() {
                self.koerper(
                    p.into_iter()
                        .map(|q| punkt(q, a + st * (j + 1) as f64))
                        .collect(),
                    st,
                    Color32::from_rgb(227, 201, 156),
                    Color32::from_rgb(158, 140, 126),
                );
            }
        }
        for (i, f) in m.flaechen.iter().enumerate() {
            if !sichtbar(f.ebene) || !passt(&f.staffel) {
                continue;
            }
            self.gruppen.push(gemeinsam::Gruppe::Platte(i));
            self.bauteilnamen.push(format!("Platte {i} · {}", f.name));
            self.koerper(
                f.kontur
                    .iter()
                    .map(|p| punkt(*p, f.z + m.dz(&f.staffel)))
                    .collect(),
                f.dicke.unwrap_or(0.),
                Color32::from_rgb(238, 232, 218),
                unter,
            );
        }
        self.material = Material::Putz;
        let daecher = m.dachlagen();
        for (ix, w) in m.waende.iter().enumerate() {
            if !sichtbar(w.ebene) || !passt(&w.staffel) {
                continue;
            }
            let fuss = m.wandfuss(w);
            if self.messansicht && fuss.is_none() {
                self.offen += 1;
                continue;
            }
            let z = fuss.unwrap_or(0.);
            let Some(h) = m.wandhoehe(w) else {
                self.offen += 1;
                continue;
            };
            let h = if schnitt { h * 0.52 } else { h };
            let l = w.laenge();
            let opt = stil.stil(&w.id, "Wand", w.ebene);
            let t = self.wandtiefen[ix].unwrap_or(0.) / 2.;
            let n = [-(w.b[1] - w.a[1]) / l, (w.b[0] - w.a[0]) / l];
            let pt = |x: f64, y: f64, v: f64| {
                let a = w.punkt(x);
                punkt([a[0] + n[0] * y, a[1] + n[1] * y], z + v)
            };
            let col = if Some(ix) == b.wand && b.loch.is_none() {
                TEAL
            } else if t == 0. && self.roh {
                Color32::from_rgb(240, 221, 184)
            } else {
                rgb(&opt.farbe).map_or_else(
                    || {
                        if z < 0. && !stil.sockel.is_empty() {
                            ton(&stil.sockel, [199, 196, 186])
                        } else {
                            stein
                        }
                    },
                    |[r, g, b]| Color32::from_rgb(r, g, b),
                )
            };
            let mut cuts = vec![0., l];
            let an_dach = !schnitt
                && m.wandfuge(w).is_none()
                && !dach_aus
                && !einzeln
                && stil
                    .ans_dach
                    .iter()
                    .any(|s| s == &w.id || (s == "*" && w.ebene + 1 == m.ebenen.len()));
            let seiten: Vec<_> = daecher
                .iter()
                .filter(|d| an_dach && d.traufe > z && d.staffel == w.staffel)
                .flat_map(|d| d.seiten().into_iter().map(move |s| (d, s)))
                .collect();
            if !seiten.is_empty() {
                for (_, s) in &seiten {
                    for (&a, &b) in s.ring.iter().zip(s.ring.iter().cycle().skip(1)) {
                        if let Some(st) = schnittstation(w, a, b) {
                            cuts.push(st);
                        }
                    }
                }
            }
            for o in &w.oeffnungen {
                if o.hoehe.zip(o.bruestung).is_some() {
                    cuts.extend([o.ab, o.ab + o.breite]);
                } else {
                    self.offen += 1;
                }
            }
            let fortsetzungen = weiter.get(&ix).map(Vec::as_slice).unwrap_or(&[]);
            for f in fortsetzungen {
                cuts.extend([f.von, f.bis]);
            }
            cuts.sort_by(f64::total_cmp);
            let mut blocks = Vec::new();
            for interval in cuts.windows(2) {
                let (x, u) = (interval[0], interval[1]);
                let pos = 0.5 * (x + u);
                if u - x < 1e-7 {
                    continue;
                }
                let mut holes = w
                    .oeffnungen
                    .iter()
                    .filter(|o| o.ab < pos && pos < o.ab + o.breite)
                    .filter_map(|o| Some((o.bruestung?, o.hoehe?)))
                    .chain(
                        fortsetzungen
                            .iter()
                            .filter(|f| f.von < pos && pos < f.bis)
                            .map(|f| (0., f.hoehe)),
                    )
                    .collect::<Vec<_>>();
                holes.sort_by(|a, b| a.0.total_cmp(&b.0));
                let mut low = 0.;
                for (s, g) in holes {
                    if s > low {
                        blocks.push((x, u, low, s.min(h)));
                    }
                    low = s + g;
                }
                if h > low {
                    blocks.push((x, u, low, h));
                }
            }
            for (j, o) in w.oeffnungen.iter().enumerate() {
                if self.messansicht && self.roh {
                    continue;
                }
                if let Some((s, g)) = o.bruestung.zip(o.hoehe) {
                    let top = if !o.weiter_in.is_empty() && !schnitt && !einzeln {
                        s + g
                    } else {
                        (s + g).min(h)
                    };
                    if top <= s {
                        continue;
                    }
                    let k = stil.stil(&o.id, &o.art, w.ebene);
                    let id = OEFFNUNG + ix * 1024 + j;
                    self.oeffnung(
                        &pt,
                        o.ab,
                        o.ab + o.breite,
                        s,
                        top,
                        t,
                        &o.art,
                        &k,
                        stil,
                        id,
                        Some(ix) == b.wand && b.loch == Some(j),
                    );
                }
            }
            if einzeln && !schnitt && !(self.messansicht && self.roh) {
                for f in fortsetzungen {
                    let unten = &m.waende[f.wand];
                    let o = &unten.oeffnungen[f.loch];
                    let opt = stil.stil(&o.id, &o.art, unten.ebene);
                    self.oeffnung(
                        &pt,
                        f.von,
                        f.bis,
                        0.,
                        f.hoehe,
                        t,
                        &o.art,
                        &opt,
                        stil,
                        OEFFNUNG + f.wand * 1024 + f.loch,
                        Some(f.wand) == b.wand && b.loch == Some(f.loch),
                    );
                }
            }
            self.material = Material::Putz;
            let ecke = |p: Punkt| {
                m.waende
                    .iter()
                    .filter(|v| v.ebene == w.ebene && v.id != w.id)
                    .filter(|v| super::dist(v.a, p) < 1e-4 || super::dist(v.b, p) < 1e-4)
                    .filter(|v| {
                        ((v.b[0] - v.a[0]) * n[0] + (v.b[1] - v.a[1]) * n[1]).abs()
                            > v.laenge() * 0.95
                    })
                    .map(|v| {
                        v.dicke
                            .map_or(if self.ohne_wandannahmen { 0. } else { t }, |d| 0.5 * d)
                    })
                    .fold(0., f64::max)
            };
            let (anfang, ende) = (ecke(w.a), ecke(w.b));
            for (mut x, mut u, f, g) in blocks {
                if x < 1e-7 {
                    x -= anfang;
                }
                if u > l - 1e-7 {
                    u += ende;
                }
                if g <= f {
                    continue;
                }
                let p = [
                    pt(x, -t, f),
                    pt(u, -t, f),
                    pt(u, t, f),
                    pt(x, t, f),
                    deckpunkt(pt(x, -t, g), &seiten, z + h),
                    deckpunkt(pt(u, -t, g), &seiten, z + h),
                    deckpunkt(pt(u, t, g), &seiten, z + h),
                    deckpunkt(pt(x, t, g), &seiten, z + h),
                ];
                for (j, face) in [
                    [0, 1, 5, 4],
                    [1, 2, 6, 5],
                    [2, 3, 7, 6],
                    [3, 0, 4, 7],
                    [4, 5, 6, 7],
                    [3, 2, 1, 0],
                ]
                .into_iter()
                .enumerate()
                {
                    if t == 0. && j != 0 {
                        continue;
                    }
                    self.quad(
                        face.map(|k| p[k]),
                        if j == 4 && schnitt {
                            Color32::from_rgb(42, 65, 84)
                        } else {
                            col
                        },
                        ix,
                    );
                }
            }
        }
        if !einzeln && !dach_aus && !schnitt {
            self.material = Material::Dach;
            for (i, d) in daecher.iter().enumerate() {
                if !passt(&d.staffel) {
                    continue;
                }
                let beginn = self.dreiecke.len();
                self.gruppen.push(gemeinsam::Gruppe::Dach(i));
                self.bauteilnamen
                    .push(format!("Dach {} · {}", i + 1, d.art));
                // Erst nach allen Seiten die Glasflächen für die gemeinsame
                // Ansicht zuordnen. Das Netz und die Dachgriffe bleiben gleich.
                let mut glaeser = Vec::new();
                for (j, s) in d.seiten().into_iter().enumerate() {
                    let z = |p: Punkt| s.hoehe(d, p);
                    let holes = d
                        .oeffnungen
                        .iter()
                        .filter(|o| s.enthaelt(o))
                        .map(|o| (o.a, o.b))
                        .collect::<Vec<_>>();
                    let k = [1., 0.9, 0.82, 1.08][j % 4];
                    self.platte(
                        &s.ring,
                        z,
                        d.dicke.unwrap_or(0.),
                        &holes,
                        farbe(ton(&stil.dach, [147, 94, 75]), k),
                        farbe(ton(&stil.dach, [147, 94, 75]), 0.75),
                    );
                    self.material = Material::Glas;
                    for (nr, o) in d.oeffnungen.iter().enumerate().filter(|(_, o)| {
                        s.enthaelt(o) && matches!(o.art.as_str(), "" | "Dachfenster")
                    }) {
                        let glas = self.dreiecke.len();
                        self.koerper(
                            super::rechteck(o.a, o.b)
                                .iter()
                                .map(|p| punkt(*p, z(*p) - 0.02 * d.dicke.unwrap_or(0.)))
                                .collect(),
                            0.,
                            Color32::from_rgb(53, 103, 135),
                            unter,
                        );
                        if self.messansicht {
                            glaeser.push((nr, glas..self.dreiecke.len()));
                        }
                    }
                    self.material = Material::Dach;
                }
                for (nr, bereich) in glaeser {
                    self.gruppen.push(gemeinsam::Gruppe::Dachfenster(i, nr));
                    self.bauteilnamen
                        .push(format!("Dachfenster {} · Dach {}", nr + 1, i + 1));
                    for t in &mut self.dreiecke[bereich] {
                        t.gruppe = self.bauteilnamen.len() as u32;
                    }
                }
                for t in &mut self.dreiecke[beginn..] {
                    t.griff = griffbild::Objekt::Dach(i as u16);
                }
            }
        }
        if !self.roh {
            for (k, d) in stil.details.iter().enumerate() {
                if d.verdeckt
                    || d.dach && (dach_aus || schnitt || einzeln)
                    || d.ebene.is_some_and(|e| !sichtbar(e))
                    || d.ebene.is_none() && einzeln
                {
                    continue;
                }
                let start = self.dreiecke.len();
                let lage = m.detail_lage(d);
                if ziel.is_some() && !d.kopien_staffeln.is_empty() {
                    for (i, p) in lage.kopien().enumerate() {
                        if !passt(d.kopien_staffeln.get(&i).unwrap_or(&d.staffel)) {
                            continue;
                        }
                        let mut kopie = lage.clone().into_owned();
                        kopie.versatz.clear();
                        kopie.verschiebe(p);
                        self.detail(&kopie, stil, DETAIL + k);
                    }
                } else if passt(&d.staffel) {
                    self.detail(&lage, stil, DETAIL + k);
                }
                if b.detail == Some(k) {
                    for t in &mut self.dreiecke[start..] {
                        t.roh = TEAL;
                        t.farbe = TEAL;
                    }
                }
            }
        }
    }
}
fn bildlage([w, h]: [usize; 2], bounds: Rect, zoom: f32, pan: Vec2, px: f32) -> (f32, Vec2) {
    let full = vec2(w as f32, h as f32);
    let span = bounds.size().max(vec2(0.001, 0.001));
    let sc =
        ((full.x - 76. * px).max(10.) / span.x).min((full.y - 108. * px).max(10.) / span.y) * zoom;
    let offset = full * 0.5 + pan * px - bounds.center().to_vec2() * sc - vec2(0., 6. * px);
    (sc, offset)
}
fn raster(
    sz: [usize; 2],
    szene: &Szene,
    zoom: f32,
    pan: Vec2,
    px: f32,
    schnell: bool,
) -> (ColorImage, Vec<usize>) {
    let [w, h] = sz;
    if !schnell && !szene.roh && w.max(h) >= 250 && !szene.dreiecke.is_empty() {
        return sonnig::zeichnen(sz, szene, zoom, pan, px);
    }
    let mut bild = ColorImage::new(sz, PAPER);
    let mut ids = vec![NICHTS; w * h];
    let mut tiefe = vec![f32::NEG_INFINITY; w * h];
    let (scale, offset) = bildlage(sz, szene.bounds, zoom, pan, px);
    let proj = |p: V| {
        [
            offset.x + p[0] * scale,
            offset.y + p[1] * scale,
            p[2] * scale,
        ]
    };
    for obj in &szene.dreiecke {
        if szene.freistellen
            && (relief::umgebung::REST..relief::umgebung::REST + 1024).contains(&obj.id)
        {
            continue;
        }
        let [a, b, c] = obj.p.map(proj);
        let d = minus(b, a);
        let e = minus(c, a);
        let det = d[0] * e[1] - e[0] * d[1];
        if det.abs() < 1e-5 {
            continue;
        }
        let min = |k: usize| a[k].min(b[k]).min(c[k]).floor().max(0.) as usize;
        let max = |k: usize| a[k].max(b[k]).max(c[k]).ceil().max(0.) as usize;
        let left = min(0);
        let right = max(0).min(w);
        for iy in min(1)..max(1).min(h) {
            let py = iy as f32 + 0.5 - a[1];
            for ix in left..right {
                let x = ix as f32 + 0.5 - a[0];
                let u = (x * e[1] - py * e[0]) / det;
                if !(-0.00001..=1.00001).contains(&u) {
                    continue;
                }
                let v = (py * d[0] - x * d[1]) / det;
                if v < -0.00001 || v + u > 1.00001 {
                    continue;
                }
                let z = a[2] + d[2] * u + e[2] * v;
                let k = iy * w + ix;
                if z > tiefe[k] {
                    tiefe[k] = z;
                    ids[k] = obj.id;
                    bild.pixels[k] = obj.farbe;
                }
            }
        }
    }
    for y in 1..h - 1 {
        for x in 1..w - 1 {
            let k = y * w + x;
            if ids[k] == NICHTS {
                continue;
            }
            let a = [k - 1, k + 1, k - w, k + w];
            if a.iter()
                .any(|j| tiefe[k] > tiefe[*j] + 5. * px && ids[*j] != ids[k])
            {
                bild.pixels[k] = farbe(bild.pixels[k], 0.7);
            }
        }
    }
    (bild, ids)
}
/// Kontrollansichten für die Rückkopplung an den KI-Agenten. Die Geometrie kommt
/// direkt aus dem selben Modell wie die interaktive Auswahl.
pub(super) fn kontrollbilder(
    m: &Modell,
    dir: &std::path::Path,
    stop: &std::sync::atomic::AtomicBool,
) -> Result<Vec<std::path::PathBuf>, String> {
    let b = Blatt::default();
    let [a, e] = m
        .ausbau
        .as_ref()
        .and_then(|a| a.blick)
        .unwrap_or([36., 23.]);
    let mut bilder = Vec::new();
    let mut winkel = vec![(a, e, false), (a + 180., 20., false), (a + 90., 65., true)];
    if !m.staffeln.is_empty() {
        winkel.extend([(0., 0., false), (180., 0., false)]);
    }
    if m.staffeln
        .iter()
        .any(|s| s.eigenstaendig() || s.platten.iter().any(|p| p.teilgeschoss.is_some()))
    {
        winkel.extend([(90., 0., false), (270., 0., false)]);
    }
    for (j, (az, el, offen)) in winkel.into_iter().enumerate() {
        if stop.load(std::sync::atomic::Ordering::Relaxed) {
            return Err("Abgebrochen.".into());
        }
        let (sin, cos) = (az as f32).to_radians().sin_cos();
        let (e, blick) = (el as f32).to_radians().sin_cos();
        let mut s = Szene::kamera(sin, cos, e, blick);
        s.keller = el == 0.;
        s.geometrie(m, &b, false, offen, false);
        if s.dreiecke.is_empty() {
            continue;
        }
        let (img, _) = raster([1100, 820], &s, 1., Vec2::ZERO, 1., false);
        let bytes: Vec<_> = img
            .pixels
            .into_iter()
            .flat_map(|p| [p.r(), p.g(), p.b()])
            .collect();
        let path = dir.join(format!("modell-{}.png", j + 1));
        image::save_buffer(&path, &bytes, 1100, 820, image::ColorType::Rgb8)
            .map_err(|e| e.to_string())?;
        bilder.push(path);
    }
    Ok(bilder)
}
impl RaumBild {
    pub fn zeigen(
        &mut self,
        b: &mut Blatt,
        p: &Painter,
        r: Rect,
        m: &Modell,
        res: &Response,
        vorschau: bool,
    ) {
        let hoehen = b.sicht == super::zeichnung::Sicht::Hoehen;
        let solo = self.einzeln && !hoehen || m.ebenen.iter().any(|e| e.z.is_none());
        let umfeld = self.umgebung.aktiv() && !hoehen;
        let pruefen = self.prueffarben && !umfeld && !hoehen;
        let moving = res.dragged()
            || res.ctx.input(|i| {
                i.pointer.is_decidedly_dragging() || i.smooth_scroll_delta.y.abs() > 0.2
            });
        let px = if moving {
            res.ctx
                .request_repaint_after(std::time::Duration::from_millis(100));
            (1000. / r.width().max(r.height())).min(0.65)
        } else {
            (1850. / r.width().max(r.height())).min(1.95)
        };
        let sz = [
            (r.width() * px).max(4.) as usize,
            (r.height() * px).max(4.) as usize,
        ];
        let k = format!(
            "{sz:?} {} {} {} {} {:?} {:?} {} {} {} {} {:?} {} {} {:?}",
            b.drehung,
            b.blick,
            b.zoom,
            b.ebene,
            b.pan,
            b.wand,
            solo,
            self.dach_aus,
            self.schnitt,
            serde_json::to_string(m).unwrap_or_default(),
            b.loch,
            self.roh,
            self.keller,
            (
                (b.detail, hoehen, b.hoehenfilter(m), vorschau),
                (
                    self.umgebung,
                    &self.studie,
                    self.freistellen,
                    self.ganzes_umfeld,
                    pruefen,
                    &b.pruefblick
                ),
                self.bildwinkel,
                b.rahmen.map(|r| [r.left(), r.top(), r.right(), r.bottom()])
            )
        );
        if self.schluessel != k {
            self.schluessel = k;
            let (sin, cos) = b.drehung.sin_cos();
            let (e, blick) = if hoehen { (0., 1.) } else { b.blick.sin_cos() };
            let mut s = Szene::kamera(sin, cos, e, blick);
            s.roh = self.roh && !hoehen;
            s.keller = self.keller || umfeld || hoehen;
            s.ohne_wandannahmen = umfeld
                && self.umgebung == relief::Umgebung::Sonne
                && self
                    .studie
                    .as_ref()
                    .or(m.sonne.as_ref())
                    .is_some_and(|s| s.ohne_wandannahmen);
            s.geometrie(
                m,
                b,
                solo,
                self.dach_aus && !hoehen,
                self.schnitt && !hoehen,
            );
            self.geodaten = relief::Hinweis::default();
            if umfeld && self.umgebung == relief::Umgebung::Sonne {
                let st = self
                    .studie
                    .as_ref()
                    .or(m.sonne.as_ref())
                    .cloned()
                    .unwrap_or_default();
                match schatten::ansicht(m, &mut s, &st, self.freistellen, moving) {
                    Ok(anzeige) => {
                        if !moving {
                            res.ctx.request_repaint();
                        }
                        self.geodaten = anzeige;
                        if self.ganzes_umfeld {
                            s.umfeld_einpassen()
                        }
                    }
                    Err(e) => {
                        self.geodaten.fehler = true;
                        self.geodaten.text = format!("Schattenstudie offen · {e}");
                        s.roh = true;
                    }
                }
            } else if umfeld {
                match relief::zeichnen(m, &mut s, self.umgebung) {
                    Ok(d) => self.geodaten = d,
                    Err(e) => {
                        self.geodaten.fehler = true;
                        self.geodaten.text = e.into();
                    }
                }
            } else if !hoehen {
                if pruefen {
                    fensterstand::sichtbar(m, &mut s, &mut self.geodaten, b);
                }
                if b.rahmen.is_none() && !(vorschau && self.griffbild.is_some()) {
                    s.perspektive(self.bildwinkel);
                }
            }
            self.auswahl = if !hoehen
                && (pruefen || self.umgebung == relief::Umgebung::Sonne)
                && !self.geodaten.fehler
            {
                spur::Marke::neu(m, b, &mut s, &self.geodaten)
            } else {
                None
            };
            self.leer = s.dreiecke.is_empty();
            self.offen = s.offen;
            if self.leer && !vorschau {
                self.griffbild = None;
            }
            if !self.leer {
                if let Some(rahmen) = b.rahmen {
                    s.bounds = rahmen;
                }
                if !umfeld && !pruefen && b.rahmen.is_none() {
                    if let Some(alt) = self.griffbild.as_ref().filter(|_| vorschau) {
                        alt.festhalten(&mut s);
                    }
                    self.griffbild = Some(griffbild::Abbildung::neu(
                        &mut s,
                        sz,
                        if hoehen {
                            b.zoom * hoehen::FAKTOR
                        } else {
                            b.zoom
                        },
                        b.pan,
                        px,
                    ));
                } else {
                    self.griffbild = None;
                }
                self.hoehenrahmen = hoehen.then_some(s.bounds);
                let (bild, ids) = raster(
                    sz,
                    &s,
                    if hoehen {
                        b.zoom * hoehen::FAKTOR
                    } else {
                        b.zoom
                    },
                    b.pan,
                    px,
                    moving,
                );
                if let Some(h) = &mut self.auswahl {
                    h.projiziere(&s, sz, b, px, &ids);
                }
                self.ids = ids;
                self.tex = Some(
                    res.ctx
                        .load_texture("survey-raum", bild, TextureOptions::LINEAR),
                );
            }
        }
        if self.leer {
            p.text(
                r.center(),
                Align2::CENTER_CENTER,
                "Wandhöhe ergänzen",
                sem(14.),
                SUB,
            );
            return;
        }
        if let Some(tex) = &self.tex {
            p.image(
                tex.id(),
                r,
                Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                Color32::WHITE,
            );
            if let Some(q) = res
                .interact_pointer_pos()
                .filter(|q| !vorschau && res.clicked() && r.contains(*q))
            {
                let a = (q - r.min) / r.size();
                let [x, y] = [(a.x * sz[0] as f32) as usize, (a.y * sz[1] as f32) as usize];
                let ix = self.ids.get(y * sz[0] + x).copied().unwrap_or(NICHTS);
                let (ix, loch) = if (OEFFNUNG..DETAIL).contains(&ix) {
                    ((ix - OEFFNUNG) / 1024, Some((ix - OEFFNUNG) % 1024))
                } else {
                    (ix, None)
                };
                if let Some(w) = m.waende.get(ix) {
                    b.wahl(Some(ix), loch);
                    b.ebene = w.ebene;
                    if res.double_clicked() {
                        b.eigenschaften = true;
                    }
                } else {
                    b.wahl(None, None);
                    if ix >= DETAIL
                        && m.ausbau
                            .as_ref()
                            .and_then(|a| a.details.get(ix - DETAIL))
                            .is_some()
                    {
                        b.detail = Some(ix - DETAIL);
                        if res.double_clicked() {
                            b.eigenschaften = true;
                        }
                    }
                }
            }
        }
        if let Some(rahmen) = self.hoehenrahmen.filter(|_| hoehen) {
            hoehen::koten(p, r, m, b, rahmen, moving, solo);
            return;
        }
        if umfeld || pruefen {
            let meldung = &self.geodaten;
            let clip = p.with_clip_rect(r.shrink(5.));
            let at = r.left_top() + vec2(13., 10.);
            let kompakt = r.width() < 390.;
            let zur_maus = res.hover_pos().filter(|q| r.contains(*q)).and_then(|q| {
                let uv = (q - r.min) / r.size();
                let x = (uv.x * sz[0] as f32) as usize;
                let y = (uv.y * sz[1] as f32) as usize;
                let id = *self.ids.get(y * sz[0] + x)?;
                meldung.an(id)
            });
            let label = |at: Pos2, text: &str, c: Color32| {
                let zeile = clip.layout(
                    text.to_owned(),
                    sem(if kompakt { 10.5 } else { 12. }),
                    c,
                    (r.width() - 36.).max(60.),
                );
                let k = Rect::from_min_size(at, zeile.size());
                clip.rect_filled(k.expand(5.), 5., Color32::from_white_alpha(232));
                clip.galley(at, zeile, c);
                k.height()
            };
            let mut y = label(
                at,
                &meldung.text,
                if meldung.fehler { WARNUNG } else { TEAL },
            );
            if let Some(t) = zur_maus {
                y += label(at + vec2(0., y + 13.), &t, SUB) + 13.;
            }
            if let Some(zeichen) = self.auswahl.as_ref().filter(|_| !moving) {
                zeichen.zeichne(&clip, r, y)
            }
            if !meldung.zusatz.is_empty() && y < r.height() - 94. {
                let h = clip
                    .layout(
                        meldung.zusatz.clone(),
                        sem(if kompakt { 10.5 } else { 12. }),
                        SUB,
                        (r.width() - 36.).max(60.),
                    )
                    .size()
                    .y;
                label(r.left_bottom() + vec2(13., -h - 13.), &meldung.zusatz, SUB);
            }
            return;
        }
        p.text(
            r.left_top() + vec2(12., 10.),
            Align2::LEFT_TOP,
            if solo {
                "Einzelgeschoss"
            } else if self.bildwinkel > 0. && b.rahmen.is_none() {
                "Perspektive · Ziehen dreht · Mausrad zoomt"
            } else {
                "Ziehen dreht · Mausrad zoomt"
            },
            sem(12.),
            SUB,
        );
        if self.offen > 0 {
            p.text(
                r.center_bottom() - vec2(0., 15.),
                Align2::CENTER_BOTTOM,
                format!("{} Höhen offen", self.offen),
                sem(12.),
                WARNUNG,
            );
        }
    }
}
