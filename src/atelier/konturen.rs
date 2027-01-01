//! Geschlossene Wandzüge in einer Ebene. Türen und Fenster unterbrechen die
//! Wandachse nicht. Die Flächen sind geometrische Entwurfswerte.
//! Geometriekern aus KIONOV.plan 12652f9, raeume.rs und raeume/index.rs.
//! Lokaler Adapter nur für die Achsen der tatsächlich übergebenen Wände.
use super::{Modell, Punkt};
use serde_json::{json, Value};
use std::ops::{Add, Mul, Sub};
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Pt {
    x: f64,
    y: f64,
}
impl Pt {
    fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
    fn dist(self, b: Pt) -> f64 {
        (self.x - b.x).hypot(self.y - b.y)
    }
}
impl Add for Pt {
    type Output = Self;
    fn add(self, b: Self) -> Self {
        Self::new(self.x + b.x, self.y + b.y)
    }
}
impl Sub for Pt {
    type Output = Self;
    fn sub(self, b: Self) -> Self {
        Self::new(self.x - b.x, self.y - b.y)
    }
}
impl Mul<f64> for Pt {
    type Output = Self;
    fn mul(self, v: f64) -> Self {
        Self::new(self.x * v, self.y * v)
    }
}
impl From<Punkt> for Pt {
    fn from(p: Punkt) -> Self {
        Self::new(p[0], p[1])
    }
}
struct Item {
    id: u32,
    a: Pt,
    b: Pt,
    thick: f64,
}
use std::collections::{BTreeMap, HashMap};

mod index;
mod lichte;
use index::{Bounds, Index};

const EPS: f64 = 1e-6; // Meter. Nur numerisches Rauschen ausgleichen.
                       // Dieselbe Größenordnung wie die maximale Objektzahl einer Zeichnung in kern.rs.
const MAX_WALLS: usize = 20_000;
// Lange Achsen können auch bei kleiner Eingabe quadratisch viele Schnitte erzeugen.
// Grenzen gelten für den gesamten Graphen, nie für einzelne Räume eines Rasters.
const MAX_EDGES: usize = 100_000;
const MAX_CUTS: usize = 4 * MAX_EDGES;
const INDEX_BUDGET: usize = 8_000_000;
const POLYGON_BUDGET: usize = 32_000_000;

#[derive(Clone, Debug)]
struct Raum {
    /// Schnittpunkte der Wandachsen vor dem Versatz zur Innenkante.
    pub mitte: Pt,
    pub flaeche: f64,
    /// true für Innenkanten, false für die Fläche bis zu den Wandachsen.
    pub innen: bool,
    /// Offener Punktspeicher. Die letzte Kante führt zurück zum ersten Punkt.
    pub punkte: Vec<Pt>,
    pub waende: Vec<u32>,
}

fn dot(a: Pt, b: Pt) -> f64 {
    a.x * b.x + a.y * b.y
}
fn cross(a: Pt, b: Pt) -> f64 {
    a.x * b.y - a.y * b.x
}
fn normal(u: Pt) -> Pt {
    Pt::new(-u.y, u.x)
}
fn unit(v: Pt) -> Pt {
    v * dot(v, v).sqrt().recip()
}

fn pairs(poly: &[Pt]) -> impl Iterator<Item = (Pt, Pt)> + '_ {
    poly.iter()
        .copied()
        .zip(poly.iter().copied().cycle().skip(1))
}

// Lokale Koordinaten erhalten die Genauigkeit auch fern vom Nullpunkt.
fn area(poly: &[Pt]) -> f64 {
    let o = poly[0];
    pairs(poly).map(|(a, b)| cross(a - o, b - o)).sum::<f64>() * 0.5
}

fn distance2(p: Pt, a: Pt, b: Pt) -> f64 {
    let e = b - a;
    let t = (dot(p - a, e) / dot(e, e).max(1e-24)).clamp(0., 1.);
    let d = p - a - e * t;
    dot(d, d)
}

// Positives Abstandsquadrat im Inneren, negatives außerhalb.
fn clearance(poly: &[Pt], p: Pt) -> f64 {
    let mut inside = false;
    let mut best = f64::INFINITY;
    for (a, b) in pairs(poly) {
        best = best.min(distance2(p, a, b));
        if (a.y > p.y) != (b.y > p.y) && a.x + (b.x - a.x) * (p.y - a.y) / (b.y - a.y) > p.x {
            inside = !inside;
        }
    }
    if inside {
        best
    } else {
        -best
    }
}

struct Wall {
    id: u32,
    a: Pt,
    b: Pt,
    dir: Pt,
    len: f64,
    half: f64,
    cuts: Vec<f64>,
}

impl Wall {
    fn new(i: &Item) -> Self {
        let len = i.a.dist(i.b);
        Self {
            id: i.id,
            a: i.a,
            b: i.b,
            dir: (i.b - i.a) * len.recip(),
            len,
            half: i.thick * 0.5,
            cuts: vec![0., len],
        }
    }
    fn cut(&mut self, t: f64) {
        if t > EPS && t < self.len - EPS {
            self.cuts.push(t);
        }
    }
}

fn separate(a: Pt, b: Pt, c: Pt, d: Pt) -> bool {
    a.x.max(b.x) + EPS < c.x.min(d.x)
        || c.x.max(d.x) + EPS < a.x.min(b.x)
        || a.y.max(b.y) + EPS < c.y.min(d.y)
        || c.y.max(d.y) + EPS < a.y.min(b.y)
}

fn split(a: &mut Wall, b: &mut Wall) {
    if separate(a.a, a.b, b.a, b.b) {
        return;
    }
    let d = b.a - a.a;
    let det = cross(a.dir, b.dir);
    if det.abs() < 1e-12 {
        // Deckungsgleiche Teilstücke erhalten dieselben Endpunkte.
        if cross(d, a.dir).abs() <= EPS {
            for p in [b.a, b.b] {
                a.cut(dot(p - a.a, a.dir));
            }
            for p in [a.a, a.b] {
                b.cut(dot(p - b.a, b.dir));
            }
        }
        return;
    }
    let u = cross(d, b.dir) / det;
    let v = cross(d, a.dir) / det;
    if u >= -EPS && u <= a.len + EPS && v >= -EPS && v <= b.len + EPS {
        a.cut(u);
        b.cut(v);
    }
}

#[derive(Default)]
struct Nodes {
    points: Vec<Pt>,
    cells: HashMap<(i64, i64), Vec<usize>>,
}
impl Nodes {
    fn insert(&mut self, p: Pt) -> usize {
        let x = (p.x / EPS).floor() as i64;
        let y = (p.y / EPS).floor() as i64;
        // Exakt gemeinsame Endpunkte dominieren ein segmentiertes Raster.
        // Hier kann kein anderer, bereits gespeicherter Knoten innerhalb EPS liegen.
        if let Some(&id) = self
            .cells
            .get(&(x, y))
            .and_then(|ids| ids.iter().find(|&&id| self.points[id] == p))
        {
            return id;
        }
        for u in x - 1..=x + 1 {
            for v in y - 1..=y + 1 {
                if let Some(ids) = self.cells.get(&(u, v)) {
                    if let Some(&id) = ids.iter().find(|&&id| self.points[id].dist(p) <= EPS) {
                        return id;
                    }
                }
            }
        }
        let id = self.points.len();
        self.points.push(p);
        self.cells.entry((x, y)).or_default().push(id);
        id
    }
}

struct Edge {
    ends: [usize; 2],
    half: f64,
    ids: Vec<u32>,
}
struct Graph {
    pts: Vec<Pt>,
    edges: Vec<Edge>,
}

impl Graph {
    fn build(mut walls: Vec<Wall>) -> Option<Self> {
        let index = Index::new(walls.iter().map(|w| Bounds::segment(w.a, w.b)));
        let mut work = INDEX_BUDGET;
        let mut cuts = MAX_CUTS;
        for i in 0..walls.len() {
            let (left, right) = walls.split_at_mut(i);
            let wall = &mut right[0];
            let query = Bounds::segment(wall.a, wall.b);
            index.any(
                |b| query.touches(b),
                &mut work,
                |j| {
                    // Gleiche Argumentfolge wie beim früheren Vollvergleich.
                    // Die Positionen werden pro Wand anschließend sortiert.
                    if j < i {
                        let prior = &mut left[j];
                        let old = prior.cuts.len() + wall.cuts.len();
                        split(prior, wall);
                        cuts = cuts.checked_sub(prior.cuts.len() + wall.cuts.len() - old)?;
                    }
                    Some(false)
                },
            )?;
        }
        drop(index);
        let mut nodes = Nodes {
            points: Vec::with_capacity(walls.len()),
            cells: HashMap::with_capacity(walls.len()),
        };
        let mut edges = BTreeMap::new();
        for mut w in walls {
            w.cuts.sort_unstable_by(f64::total_cmp);
            w.cuts.dedup_by(|a, b| (*a - *b).abs() <= EPS);
            let mut u = nodes.insert(w.a);
            for &t in &w.cuts[1..] {
                let v = nodes.insert(if t == w.len { w.b } else { w.a + w.dir * t });
                if u == v {
                    continue;
                }
                let ends = [u.min(v), u.max(v)];
                let e = edges.entry(ends).or_insert_with(|| Edge {
                    ends,
                    half: w.half,
                    ids: Vec::new(),
                });
                e.half = e.half.max(w.half);
                e.ids.push(w.id);
                if edges.len() > MAX_EDGES {
                    return None;
                }
                u = v;
            }
        }
        Some(Self {
            pts: nodes.points,
            edges: edges.into_values().collect(),
        })
    }
    // Jede Kante hat zwei Laufrichtungen. h ^ 1 ist die Gegenrichtung.
    fn start(&self, h: usize) -> usize {
        self.edges[h / 2].ends[h % 2]
    }
    fn point(&self, h: usize) -> Pt {
        self.pts[self.start(h)]
    }
    fn faces(&self) -> Vec<Vec<usize>> {
        let count = self.edges.len() * 2;
        let mut exits = vec![Vec::new(); self.pts.len()];
        let mut angles = Vec::with_capacity(count);
        for h in 0..count {
            exits[self.start(h)].push(h);
            let d = self.point(h ^ 1) - self.point(h);
            angles.push(d.y.atan2(d.x));
        }
        let mut next = vec![0; count];
        for out in &mut exits {
            out.sort_unstable_by(|&a, &b| angles[a].total_cmp(&angles[b]));
            for (i, &h) in out.iter().enumerate() {
                next[h ^ 1] = out[(i + out.len() - 1) % out.len()];
            }
        }
        let mut seen = vec![false; count];
        let mut last_path = vec![usize::MAX; self.pts.len()];
        let mut faces = Vec::new();
        for start in 0..count {
            if seen[start] {
                continue;
            }
            let mut h = start;
            let mut path = Vec::new();
            while !seen[h] {
                seen[h] = true;
                // Sackgassen erzeugen keine zusätzliche Raumgrenze.
                if path.last() == Some(&(h ^ 1)) {
                    path.pop();
                } else {
                    path.push(h);
                }
                h = next[h];
            }
            let mut from = 0;
            while path.len() > from + 1 && path[from] == (path[path.len() - 1] ^ 1) {
                from += 1;
                path.pop();
            }
            let path = &path[from..];
            if path.len() < 3 {
                continue;
            }
            let poly: Vec<_> = path.iter().map(|&h| self.point(h)).collect();
            if area(&poly) <= EPS * EPS {
                continue;
            }
            // Ein Umlauf mit wiederholtem Knoten kann einen Innenhof enthalten.
            if path
                .iter()
                .any(|&h| std::mem::replace(&mut last_path[self.start(h)], start) == start)
            {
                continue;
            }
            faces.push(path.to_vec());
        }
        faces
    }
}

fn intersects(a: Pt, b: Pt, c: Pt, d: Pt) -> bool {
    if separate(a, b, c, d) {
        return false;
    }
    let x = b - a;
    let y = d - c;
    (cross(x, c - a) * cross(x, d - a) < 0. && cross(y, a - c) * cross(y, b - c) < 0.)
        || [
            distance2(a, c, d),
            distance2(b, c, d),
            distance2(c, a, b),
            distance2(d, a, b),
        ]
        .iter()
        .any(|&v| v <= EPS * EPS)
}

// Gehrung aus den Schnittpunkten zweier nach innen versetzter Achsen.
// Bei geradem Verlauf und wechselnder Wandstärke entsteht eine Stufe.
fn inset(poly: &[Pt], half: &[f64]) -> Option<Vec<Pt>> {
    let n = poly.len();
    let dirs: Vec<_> = pairs(poly).map(|(a, b)| unit(b - a)).collect();
    let mut corners = Vec::with_capacity(n);
    for i in 0..n {
        let j = (i + n - 1) % n;
        let (u, v) = (dirs[j], dirs[i]);
        let a = poly[i] + normal(u) * half[j];
        let b = poly[i] + normal(v) * half[i];
        let det = cross(u, v);
        if det.abs() < 1e-10 {
            if dot(u, v) < 0. {
                return None;
            }
            corners.push((a, b));
        } else {
            let q = a + u * (cross(b - a, v) / det);
            corners.push((q, q));
        }
    }
    let mut result = Vec::with_capacity(n);
    for (i, &(a, b)) in corners.iter().enumerate() {
        let end = corners[(i + 1) % n].0;
        // Eine umgekehrte Kante weist auf einen kollabierten Raum hin.
        if dot(end - b, dirs[i]) <= EPS {
            return None;
        }
        result.push(a);
        if a.dist(b) > EPS {
            result.push(b);
        }
    }
    let size = area(&result);
    if !size.is_finite() || size <= EPS * EPS || size >= area(poly) {
        return None;
    }
    for (i, (a, b)) in pairs(&result).enumerate() {
        if clearance(poly, a) <= 0. || clearance(poly, (a + b) * 0.5) <= 0. {
            return None;
        }
        for (j, (c, d)) in pairs(&result).enumerate().skip(i + 2) {
            if i == 0 && j + 1 == result.len() {
                continue;
            }
            if intersects(a, b, c, d) {
                return None;
            }
        }
    }
    Some(result)
}

// Den Schwerpunkt bevorzugen. In konkaven Räumen weitere innen liegende
// Kandidaten über horizontale Schnitte suchen und den Randabstand vergrößern.
fn label(poly: &[Pt], obstacles: &[(Pt, Pt)]) -> Option<Pt> {
    let o = poly[0];
    let mut center = Pt::default();
    let mut low = o;
    let mut high = o;
    for (a, b) in pairs(poly) {
        center = center + ((a - o) + (b - o)) * cross(a - o, b - o);
        low.x = low.x.min(a.x);
        low.y = low.y.min(a.y);
        high.x = high.x.max(a.x);
        high.y = high.y.max(a.y);
    }
    center = o + center * (1. / (6. * area(poly)));
    let score = |p| {
        obstacles
            .iter()
            .fold(clearance(poly, p), |s, &(a, b)| s.min(distance2(p, a, b)))
    };
    let mut best = (score(center), center);
    let side = (high.x - low.x).min(high.y - low.y);
    if best.0 > 0.15 * side * side {
        return Some(center);
    }
    let mut ys: Vec<_> = poly.iter().map(|p| p.y).collect();
    ys.sort_unstable_by(f64::total_cmp);
    let gap = ys
        .windows(2)
        .max_by(|a, b| (a[1] - a[0]).total_cmp(&(b[1] - b[0])))?;
    let mut xs = Vec::new();
    for y in std::iter::once((gap[0] + gap[1]) * 0.5)
        .chain((0..7).map(|i| low.y + (high.y - low.y) * (i as f64 + 0.5) / 7.))
    {
        xs.clear();
        for (a, b) in pairs(poly) {
            if (a.y > y) != (b.y > y) {
                xs.push(a.x + (b.x - a.x) * (y - a.y) / (b.y - a.y));
            }
        }
        xs.sort_unstable_by(f64::total_cmp);
        for span in xs.chunks_exact(2) {
            let p = Pt::new((span[0] + span[1]) * 0.5, y);
            let s = score(p);
            if s > best.0 {
                best = (s, p);
            }
        }
    }
    let mut step = side * 0.25;
    for _ in 0..6 {
        let base = best.1;
        for x in [-step, 0., step] {
            for y in [-step, 0., step] {
                let p = base + Pt::new(x, y);
                let s = score(p);
                if s > best.0 {
                    best = (s, p);
                }
            }
        }
        step *= 0.5;
    }
    (best.0 > 0.).then_some(best.1)
}

/// Einfache Räume ohne Löcher. Bei Überschreitung der Komplexitätsgrenzen
/// wird die Erkennung für das Blatt ausgelassen, statt Teilmengen zu summieren.
fn erkennen(doc: &[Item]) -> Vec<Raum> {
    aus_kanten(doc, false)
}

// Eine Messfläche ist bereits die sichtbare Vorderkante. Kein Versatz um eine
// angenommene halbe Wanddicke. Das Modell behält seine eigenen Prüfregeln.
#[derive(Clone, Debug)]
pub(crate) struct Messraum {
    pub rand: Vec<[f64; 2]>,
    pub flaeche: f64,
    pub waende: Vec<usize>,
}
pub(crate) fn messraeume(kanten: &[[[f64; 2]; 2]]) -> Vec<Messraum> {
    if kanten.len() > MAX_WALLS {
        return vec![];
    }
    let item = kanten
        .iter()
        .enumerate()
        .map(|(i, [a, b])| Item {
            id: i as u32 + 1,
            a: Pt::new(a[0], a[1]),
            b: Pt::new(b[0], b[1]),
            thick: 0.,
        })
        .collect::<Vec<_>>();
    aus_kanten(&item, true)
        .into_iter()
        .map(|r| Messraum {
            rand: r.punkte.iter().map(|v| [v.x, v.y]).collect(),
            flaeche: r.flaeche,
            waende: r.waende.into_iter().map(|n| n as usize - 1).collect(),
        })
        .collect()
}
fn aus_kanten(doc: &[Item], messung: bool) -> Vec<Raum> {
    let mut walls = Vec::new();
    for i in doc {
        if walls.len() >= MAX_WALLS
            || !i.a.dist(i.b).is_finite()
            || i.a.dist(i.b) <= EPS
            || !i.thick.is_finite()
            || (!messung && i.thick <= 0.)
            || [i.a.x, i.a.y, i.b.x, i.b.y]
                .iter()
                .any(|v| v.abs() > 100_000.)
        {
            return Vec::new();
        }
        walls.push(Wall::new(i));
    }
    if walls.len() < 3 {
        return Vec::new();
    }
    let Some(graph) = Graph::build(walls) else {
        return Vec::new();
    };
    collect(&graph).unwrap_or_default()
}

fn collect(graph: &Graph) -> Option<Vec<Raum>> {
    let faces = graph.faces();
    if faces.is_empty() {
        return Some(Vec::new());
    }
    // Ein gemeinsamer Index liefert nur Punkte innerhalb des jeweiligen
    // Hüllrechtecks. Die eigentliche Polygonprüfung bleibt unverändert.
    let middle = |e: &Edge| (graph.pts[e.ends[0]] + graph.pts[e.ends[1]]) * 0.5;
    let index = Index::new(
        faces
            .iter()
            .map(|f| Bounds::point(graph.point(f[0])))
            .chain(graph.edges.iter().map(|e| Bounds::point(middle(e)))),
    );
    let mut work = INDEX_BUDGET;
    let mut shape_work = POLYGON_BUDGET;
    let mut rooms = Vec::with_capacity(faces.len());
    for face in &faces {
        let poly: Vec<_> = face.iter().map(|&h| graph.point(h)).collect();
        let mut bounds = Bounds::point(poly[0]);
        for &p in &poly[1..] {
            bounds.extend(p);
        }
        // Ein einzelnes Polygon kann keine Insel abziehen. Nur die inneren
        // geschlossenen Räume ausgeben, niemals die gleiche Fläche doppelt.
        let mut obstacles = Vec::new();
        let nested = index.any(
            |b| bounds.interior(b),
            &mut work,
            |id| {
                shape_work = shape_work.checked_sub(poly.len())?;
                if id < faces.len() {
                    return Some(clearance(&poly, graph.point(faces[id][0])) > EPS * EPS);
                }
                let e = &graph.edges[id - faces.len()];
                if clearance(&poly, middle(e)) > EPS * EPS {
                    obstacles.push((graph.pts[e.ends[0]], graph.pts[e.ends[1]]));
                }
                Some(false)
            },
        )?;
        if nested {
            continue;
        }
        // Versatz und Beschriftung prüfen im ungünstigsten Fall jedes
        // Kantenpaar. Auch dieser Aufwand muss auf einem Blatt endlich bleiben.
        shape_work =
            shape_work.checked_sub(poly.len().checked_mul(poly.len() + obstacles.len())?)?;
        let mut ids = Vec::with_capacity(face.len());
        let mut half = Vec::with_capacity(face.len());
        for &h in face {
            let e = &graph.edges[h / 2];
            ids.extend_from_slice(&e.ids);
            half.push(e.half);
        }
        ids.sort_unstable();
        ids.dedup();
        let inner = if obstacles.is_empty() && half.iter().all(|h| *h > 0.) {
            inset(&poly, &half)
        } else {
            None
        };
        let innen = inner.is_some();
        let punkte = inner.unwrap_or_else(|| poly.clone());
        if let Some(mitte) = label(&punkte, &obstacles) {
            rooms.push(Raum {
                mitte,
                flaeche: area(&punkte),
                innen,
                punkte,
                waende: ids,
            });
        }
    }
    rooms.sort_by(|a, b| {
        a.mitte
            .y
            .total_cmp(&b.mitte.y)
            .then_with(|| a.mitte.x.total_cmp(&b.mitte.x))
    });
    Some(rooms)
}

#[derive(Clone, Debug)]
pub struct Zuordnung {
    pub punkt: Punkt,
    pub innen: bool,
    pub flaeche: f64,
    pub waende: Vec<u32>,
    pub stempel: Vec<usize>,
    /// Ergänzung zur Prüfung in SURVEY, ohne Änderung am PLAN-Raumschlüssel.
    pub frei: Option<f64>,
    pub teiltexte: Vec<usize>,
    pub slot: String,
}
pub fn analyse(m: &Modell, ebene: usize) -> Vec<Zuordnung> {
    zuordnen(m, ebene, true)
}
fn zuordnen(m: &Modell, ebene: usize, vergleich: bool) -> Vec<Zuordnung> {
    let mut ids = Vec::new();
    let mut id = 1u32;
    for w in &m.waende {
        if w.ebene == ebene {
            let Some(d) = w.dicke else { return Vec::new() };
            ids.push(Item {
                id,
                a: w.a.into(),
                b: w.b.into(),
                thick: d,
            });
        }
        id += 1 + w.oeffnungen.len() as u32;
    }
    let rooms = erkennen(&ids);
    let mut slots = HashMap::<String, usize>::new();
    let mut ergebnis = Vec::new();
    for r in &rooms {
        let stempel = m
            .raeume
            .iter()
            .enumerate()
            .filter(|(_, l)| {
                l.ebene == ebene
                    && l.raumtext()
                    && clearance(&r.punkte, l.mitte.into()) > EPS * EPS
                    && rooms
                        .iter()
                        .filter(|o| clearance(&o.punkte, l.mitte.into()) > EPS * EPS)
                        .count()
                        == 1
            })
            .map(|(i, _)| i)
            .collect::<Vec<_>>();
        let key = r
            .waende
            .iter()
            .map(u32::to_string)
            .collect::<Vec<_>>()
            .join("-");
        let n = slots.entry(key.clone()).or_default();
        *n += 1;
        let teiltexte = if vergleich {
            m.raeume
                .iter()
                .enumerate()
                .filter(|(_, l)| {
                    l.ebene == ebene
                        && matches!(l.art.as_str(), "Zone" | "Treppe")
                        && clearance(&r.punkte, l.mitte.into()) > EPS * EPS
                })
                .map(|(i, _)| i)
                .collect()
        } else {
            Vec::new()
        };
        let frei = if r.innen {
            Some(r.flaeche)
        } else if vergleich && ids.len().saturating_mul(rooms.len()) <= 200_000 {
            lichte::frei(&r.punkte, &ids)
        } else {
            None
        };
        ergebnis.push(Zuordnung {
            punkt: [r.mitte.x, r.mitte.y],
            innen: r.innen,
            flaeche: r.flaeche,
            waende: r.waende.clone(),
            stempel,
            frei,
            teiltexte,
            slot: format!("room/{ebene}/{key}/{n}"),
        });
    }
    ergebnis
}
pub fn raumbuch(m: &Modell) -> Value {
    let mut records = Vec::new();
    for k in 0..m.ebenen.len() {
        for r in zuordnen(m, k, false) {
            if let [j] = r.stempel.as_slice() {
                let z = &m.raeume[*j];
                let s = z.name.trim();
                if s.is_empty() || s.chars().count() > 48 || s.chars().any(|c| c.is_control()) {
                    continue;
                }
                records.push(json!({"key":r.slot,"slot":r.slot,"ix":k,"state":"linked","last_area":r.flaeche,
                    "info":{"number":format!("S{:02}.{:02}",k+1,*j+1),"name":s,"usage":"","target":z.flaeche.unwrap_or(0.),"offset":0.0,"finish":""}}));
            }
        }
    }
    json!({"records":records})
}
