//! Aus einem lokalen Geo-Abruf generierte Schattenkörper. Sie sind bewusst
//! keine PLAN-Wände. X Ost, Y Süd und amtliche Rasterhöhe bleiben nachlesbar.
use super::*;
use crate::atelier::sonne::Studie;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

pub(in crate::atelier::raum) const BODEN: usize = 30_000_000;
pub(in crate::atelier::raum) const REST: usize = BODEN + 1;
pub(in crate::atelier::raum) const BAUTEN: usize = BODEN + 2;

#[derive(Default, Deserialize)]
#[serde(default)]
struct Raster {
    dgm_median: Option<f64>,
    dom_median: Option<f64>,
    punkte: usize,
    abdeckung: f64,
}
#[derive(Default, Deserialize)]
#[serde(default)]
struct Bau {
    id: String,
    kontur: Vec<Punkt>,
    loecher: Vec<Vec<Punkt>>,
    terrain_m: Option<f64>,
    dom_m: Option<f64>,
    p10_p90_m: Option<Punkt>,
    dom_dgm_m: Option<[f64; 3]>,
    punkte_cm: Vec<[i32; 3]>,
    n: usize,
    abdeckung: f64,
    distanz_m: f64,
    offen: String,
    raster_m: Option<Raster>,
}
#[derive(Deserialize)]
struct Fern {
    ost_m: f64,
    sued_m: f64,
    schritt_m: f64,
    hoehen_cm: Vec<Vec<Option<i32>>>,
}

#[derive(Clone, Debug, Serialize, Default)]
pub(crate) struct Koerper {
    pub id: String,
    pub status: String,
    pub modelliert: bool,
    pub abstand_m: f64,
    pub stuetzpunkte: usize,
    pub zellen: usize,
    pub abdeckung: f64,
    pub basis_raster_m: Option<f64>,
    pub dom_median_m: Option<f64>,
    pub dach_p10_p90_m: Option<Punkt>,
    pub ueber_grund_m: Option<[f64; 3]>,
    pub modell_z_spannweite: Option<Punkt>,
}
#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct Umfeld {
    pub aufnahme: String,
    pub bezug: String,
    pub abzug_m: Option<f64>,
    pub protokoll: Vec<String>,
    pub halbweite_m: Option<f64>,
    pub selbst: Vec<String>,
    pub bauten: Vec<Koerper>,
    pub restdreiecke: usize,
}
impl Umfeld {
    pub fn anzahl(&self) -> usize {
        self.bauten.iter().filter(|x| x.modelliert).count()
    }
    pub fn bezeichnung(&self, id: usize) -> Option<&str> {
        match id {
            BODEN => Some("Gelände"),
            REST => Some("Weitere Oberflächen"),
            _ => Some(&self.bauten.get(id.checked_sub(BAUTEN)?)?.id),
        }
    }
    pub fn beschreibung(&self, id: usize) -> Option<String> {
        match id {
            BODEN => Some("Land Südtirol · digitales Geländemodell".into()),
            REST => Some("DOM außerhalb der Umrisse · Art und heutiger Bestand ungeklärt".into()),
            _ => {
                let g = self.bauten.get(id.checked_sub(BAUTEN)?)?;
                let hoehe = g.modell_z_spannweite.map_or_else(String::new, |[a, b]| {
                    format!(" · Dach Z {a:+.1} bis {b:+.1} m")
                });
                Some(format!("{}{} · {}", g.id, hoehe, g.status))
            }
        }
    }
}
/// Schnitt eines Strahls parallel zur X-Achse, mit Innenhöfen.
pub(crate) fn innen(p: Punkt, ring: &[Punkt]) -> bool {
    let mut drinnen = false;
    for (&a, &b) in ring.iter().zip(ring.iter().cycle().skip(1)) {
        if (a[1] > p[1]) != (b[1] > p[1])
            && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0]
        {
            drinnen = !drinnen;
        }
    }
    drinnen
}
fn rand(p: Punkt, ring: &[Punkt], r: f64) -> bool {
    ring.iter()
        .zip(ring.iter().cycle().skip(1))
        .any(|(&a, &b)| {
            let d = [b[0] - a[0], b[1] - a[1]];
            let t = (((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1])
                / (d[0] * d[0] + d[1] * d[1]).max(1e-12))
            .clamp(0., 1.);
            let q = [p[0] - a[0] - t * d[0], p[1] - a[1] - t * d[1]];
            q[0] * q[0] + q[1] * q[1] < r * r
        })
}
/// Umriss und Dach teilen die gleichen Profilpunkte. Interpolation der
/// vier nächsten lokalen DOM-Mediane, nie über eine andere Gebäude-ID.
struct Dachnetz<'a> {
    stuetzen: &'a [[i32; 3]],
    konstant: f64,
    cache: BTreeMap<(i32, i32), f64>,
    min: f64,
    max: f64,
}
impl Dachnetz<'_> {
    fn z(&mut self, p: Punkt) -> f64 {
        let key = ((p[0] * 1000.).round() as i32, (p[1] * 1000.).round() as i32);
        if let Some(z) = self.cache.get(&key) {
            return *z;
        }
        let mut beste = [(f64::INFINITY, 0.); 4];
        for &[x, y, z] in self.stuetzen {
            let d = (p[0] - x as f64 / 100.).powi(2) + (p[1] - y as f64 / 100.).powi(2);
            if d >= beste[3].0 {
                continue;
            }
            let i = beste.partition_point(|(q, _)| *q < d);
            beste.copy_within(i..3, i + 1);
            beste[i] = (d, z as f64 / 100.);
        }
        let mut sum = 0.;
        let mut w = 0.;
        for (d, z) in beste {
            let g = 1. / d.max(0.00001);
            sum += z * g;
            w += g;
        }
        let z = if w > 0. { sum / w } else { self.konstant };
        self.min = self.min.min(z);
        self.max = self.max.max(z);
        self.cache.insert(key, z);
        z
    }
}
/// Vertikale Zerlegung an Gebäudeecken und Rasterlinien. Der zweite
/// Schnitt unterteilt die Trapeze an denselben horizontalen Linien.
fn streifen(
    s: &mut Szene,
    l: &Lage,
    haus: &Bau,
    netz: &mut Dachnetz,
    id: usize,
    abzug: f64,
    fuss: f64,
    verdichtung: f64,
) -> bool {
    let start = s.dreiecke.len();
    let mut kanten = Vec::new();
    let mut spalten = Vec::new();
    let schritt = if netz.stuetzen.is_empty() {
        1000.
    } else if haus.distanz_m < 68. {
        1.5 * verdichtung
    } else {
        3. * verdichtung
    };
    let zwischen = |a: f64, b: f64| {
        (((a / schritt).floor() as i32 + 1)..((b / schritt).ceil() as i32))
            .map(move |k| k as f64 * schritt)
    };
    let oben = Color32::from_rgb(156, 163, 164);
    let wand = Color32::from_rgb(219, 219, 209);
    let mut punkt_z = |x: Punkt| punkt(l.lokal(x), netz.z(x) - abzug);
    for ring in std::iter::once(&haus.kontur).chain(&haus.loecher) {
        for (&a, &b) in ring.iter().zip(ring.iter().cycle().skip(1)) {
            spalten.push(a[0]);
            kanten.push((a, b));
        }
    }
    if spalten.len() < 3 || spalten.len() > 2000 {
        return false;
    }
    let min = spalten.iter().copied().fold(f64::INFINITY, f64::min);
    let max = spalten.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    spalten.extend(zwischen(min, max));
    spalten.sort_by(f64::total_cmp);
    spalten.dedup_by(|a, b| (*a - *b).abs() < 1e-7);
    s.material = Material::Stein;
    for &(a, b) in &kanten {
        let mut t = vec![0., 1.];
        if (b[0] - a[0]).abs() > 1e-8 {
            t.extend(
                spalten
                    .iter()
                    .map(|x| (x - a[0]) / (b[0] - a[0]))
                    .filter(|u| *u > 0. && *u < 1.),
            );
        }
        if (b[1] - a[1]).abs() > 1e-8 {
            t.extend(zwischen(a[1].min(b[1]), a[1].max(b[1])).map(|y| (y - a[1]) / (b[1] - a[1])));
        }
        t.sort_by(f64::total_cmp);
        for ts in t.windows(2) {
            let p = crate::atelier::mix(a, b, ts[0]);
            let q = crate::atelier::mix(a, b, ts[1]);
            s.quad(
                [
                    punkt_z(p),
                    punkt_z(q),
                    punkt(l.lokal(q), fuss),
                    punkt(l.lokal(p), fuss),
                ],
                wand,
                id,
            );
        }
        if s.dreiecke.len() > 470000 || s.dreiecke.len() - start > 50000 {
            return false;
        }
    }
    s.material = Material::Dach;
    for paar in spalten.windows(2) {
        let (x, u) = (paar[0], paar[1]);
        let mitte = (x + u) * 0.5;
        let mut reihen = Vec::new();
        for &(a, b) in &kanten {
            if a[0].min(b[0]) < mitte && a[0].max(b[0]) > mitte {
                let y = |k: f64| a[1] + (b[1] - a[1]) * (k - a[0]) / (b[0] - a[0]);
                reihen.push((y(mitte), y(x), y(u)));
            }
        }
        if reihen.len() % 2 != 0 {
            return false;
        }
        reihen.sort_by(|a, b| a.0.total_cmp(&b.0));
        for grenzen in reihen.chunks_exact(2) {
            let (a, b) = (grenzen[0], grenzen[1]);
            let (unten, oben_y) = (a.1.min(a.2), b.1.max(b.2));
            let trapez = [[x, a.1], [u, a.2], [u, b.2], [x, b.1]];
            let mut y0 = unten;
            for y1 in zwischen(unten, oben_y).chain(std::iter::once(oben_y)) {
                let mut pts = trapez.to_vec();
                for (y, r) in [(y0, 1.), (y1, -1.)] {
                    let mut rest = Vec::new();
                    for (&p, &q) in pts.iter().zip(pts.iter().cycle().skip(1)) {
                        let i = (p[1] - y) * r >= 0.;
                        let j = (q[1] - y) * r >= 0.;
                        if i {
                            rest.push(p);
                        }
                        if i != j {
                            rest.push(crate::atelier::mix(p, q, (y - p[1]) / (q[1] - p[1])))
                        }
                    }
                    pts = rest;
                }
                for k in 2..pts.len() {
                    s.dreieck(
                        [punkt_z(pts[0]), punkt_z(pts[k - 1]), punkt_z(pts[k])],
                        oben,
                        id,
                    );
                }
                y0 = y1;
            }
        }
        if s.dreiecke.len() > 470000 || s.dreiecke.len() - start > 50000 {
            return false;
        }
    }
    s.dreiecke.len() > start
}

/// Vorhandenes Nahrelief plus ein grober Saum. Die Grenzen liegen auf
/// denselben Zellmitten. Fehlstellen werden nie überbrückt.
fn gelaende(s: &mut Szene, l: &Lage, f: &Feld, weit: Option<Fern>, abzug: f64) {
    let h = f.dgm_cm.len();
    let w = f.dgm_cm[0].len();
    let farbe = Color32::from_rgb(196, 209, 195);
    s.material = Material::Stein;
    let mut netz = |w: usize,
                    h: usize,
                    xy: &dyn Fn(usize, usize) -> Punkt,
                    z: &dyn Fn(usize, usize) -> Option<f64>,
                    fern: bool| {
        let p = f.kartenpunkt(0, 0);
        let q = f.kartenpunkt(f.dgm_cm[0].len() - 1, f.dgm_cm.len() - 1);
        for j in 0..h - 1 {
            for i in 0..w - 1 {
                let [x, y] = crate::atelier::mix(xy(i, j), xy(i + 1, j + 1), 0.5);
                if fern && x > p[0] && x < q[0] && y > p[1] && y < q[1] {
                    continue;
                }
                let punkte = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)]
                    .map(|(i, j)| Some(punkt(l.lokal(xy(i, j)), z(i, j)? - abzug)));
                for idx in [[0, 1, 2], [0, 2, 3]] {
                    if let [Some(a), Some(b), Some(c)] = idx.map(|k| punkte[k]) {
                        s.dreieck([a, b, c], farbe, BODEN)
                    }
                }
            }
        }
    };
    netz(
        w,
        h,
        &|i, j| f.kartenpunkt(i, j),
        &|i, j| f.z(i, j, false),
        false,
    );
    if let Some(t) = weit {
        let h = t.hoehen_cm.len();
        let w = t.hoehen_cm.first().map_or(0, Vec::len);
        if (2..=128).contains(&h)
            && (2..=128).contains(&w)
            && (1. ..=10.).contains(&t.schritt_m)
            && t.ost_m.abs() < 500.
            && t.sued_m.abs() < 500.
            && t.hoehen_cm
                .iter()
                .all(|r| r.len() == w && r.iter().flatten().all(|z| z.unsigned_abs() < 500000))
        {
            netz(
                w,
                h,
                &|i, j| {
                    [
                        t.ost_m + t.schritt_m * i as f64,
                        t.sued_m + t.schritt_m * j as f64,
                    ]
                },
                &|i, j| Some(t.hoehen_cm[j][i]? as f64 * 0.01),
                true,
            );
        }
    }
}
/// Empfindlichkeitsvergleich für nicht klassifizierte Erhebungen. Nicht
/// entscheiden, ob ein Punkt zu einem Baum, einem Wagen oder einem Dach gehört.
fn rest(
    s: &mut Szene,
    l: &Lage,
    f: &Feld,
    bauten: &[Bau],
    eigene: &BTreeSet<String>,
    abzug: f64,
) -> usize {
    let h = f.dom_cm.len();
    let w = f.dom_cm[0].len();
    let start = s.dreiecke.len();
    let mut a = vec![None; w * h];
    let huellen = bauten
        .iter()
        .map(|g| {
            let p = g
                .kontur
                .iter()
                .fold([f64::INFINITY; 2], |p, q| [p[0].min(q[0]), p[1].min(q[1])]);
            let q = g.kontur.iter().fold([f64::NEG_INFINITY; 2], |p, q| {
                [p[0].max(q[0]), p[1].max(q[1])]
            });
            (g, p, q, if eigene.contains(&g.id) { 2. } else { 0.75 })
        })
        .collect::<Vec<_>>();
    for j in 0..h {
        for i in 0..w {
            let (Some(d), Some(o)) = (f.z(i, j, false), f.z(i, j, true)) else {
                continue;
            };
            if !(1. ..=90.).contains(&(o - d)) {
                continue;
            }
            let p = f.kartenpunkt(i, j);
            if huellen.iter().any(|(g, a, b, r)| {
                p[0] >= a[0] - r
                    && p[0] <= b[0] + r
                    && p[1] >= a[1] - r
                    && p[1] <= b[1] + r
                    && (innen(p, &g.kontur) || rand(p, &g.kontur, *r))
            }) {
                continue;
            }
            a[j * w + i] = Some(punkt(l.lokal(p), o - abzug));
        }
    }
    s.material = Material::Putz;
    for j in 0..h - 1 {
        for i in 0..w - 1 {
            let k = j * w + i;
            for idx in [[k, k + 1, k + w + 1], [k, k + w + 1, k + w]] {
                let [Some(a), Some(b), Some(c)] = idx.map(|n| a[n]) else {
                    continue;
                };
                s.dreieck([a, b, c], Color32::from_rgb(112, 145, 112), REST)
            }
        }
    }
    s.dreiecke.len() - start
}
pub(in crate::atelier::raum) fn bauen(
    m: &Modell,
    studie: &Studie,
    s: &mut Szene,
) -> Result<Umfeld, String> {
    fuer_ausgabe(m, studie, s, 1.)
}
pub(super) fn fuer_ausgabe(
    m: &Modell,
    studie: &Studie,
    s: &mut Szene,
    raster: f64,
) -> Result<Umfeld, String> {
    let mut u = Umfeld::default();
    if !studie.umgebung {
        u.protokoll
            .push("Umgebung ausgeschaltet. Nur Eigenverschattung.".into());
        return Ok(u);
    }
    if studie.manuell.is_some() {
        return Err(
            "Bei manueller Nordrichtung den Kartenbezug ausschalten oder unter Lage abgleichen."
                .into(),
        );
    }
    let l = m
        .lage
        .as_ref()
        .ok_or("Bitte die Lage des Hauses zuordnen.")?;
    if m.einheit != "m" || (l.faktor - 1.).abs() > 1e-8 {
        return Err("Die Umgebung braucht eine Zuordnung in Metern.".into());
    }
    let f = Feld::lesen(m).ok_or(
        "Geländemodell fehlt. Unter Lage die Kartendaten neu abrufen oder Umgebung ausschalten.",
    )?;
    let ort = m.ort.as_ref().ok_or("Ortsbezug fehlt.")?;
    let daten = &ort["hoehen"];
    let neu = &daten["umfeld"];
    u.aufnahme = daten["befliegung"]
        .as_str()
        .or(daten["datensatz"].as_str())
        .unwrap_or("Stand offen")
        .into();
    u.halbweite_m = neu["halbweite_m"].as_f64();
    let abzug = if let Some(h) = l.hoehenbezug.as_ref() {
        u.bezug = format!("Manuell · {}", h.beleg);
        h.raster_z - h.modell_z
    } else {
        u.bezug = "Vorläufiger Dachmedian · kein Nivellement".into();
        dachvergleich::messen(m, l, false)
            .map_err(|_| "Höhenbezug unter Lage und Dachvergleich prüfen.")?
            .versatz_m
    };
    u.abzug_m = Some(abzug);
    let quelle = if neu["gebaeude"].is_array() {
        &neu["gebaeude"]
    } else {
        u.protokoll.push("Älterer Abruf mit begrenzten Umrissen und Medianhöhen. Für das größere Umfeld erneut abrufen.".into());
        &ort["gebaeude"]
    };
    let bauten: Vec<Bau> =
        serde_json::from_value(quelle.clone()).map_err(|_| "Unlesbare Umgebungsgeometrie.")?;
    let eigene: BTreeSet<_> = std::iter::once(l.id.clone())
        .chain(
            m.staffeln
                .iter()
                .filter(|v| !v.gebaeude.is_empty())
                .map(|g| g.gebaeude.clone()),
        )
        .collect();
    if bauten.len() > 512
        || bauten.iter().any(|g| {
            g.id.trim().is_empty()
                || g.kontur.len() < 3
                || g.loecher.iter().any(|h| h.len() < 3)
                || std::iter::once(&g.kontur)
                    .chain(&g.loecher)
                    .flatten()
                    .flatten()
                    .any(|p| p.abs() > 1000.)
                || g.punkte_cm.len() > 8000
                || g.punkte_cm.iter().any(|p| {
                    p[0].unsigned_abs() > 50000
                        || p[1].unsigned_abs() > 50000
                        || p[2].unsigned_abs() > 500000
                })
        })
    {
        return Err("Umrisse, Stützpunkte und Koordinaten des Umfeldes prüfen.".into());
    }
    let ids = bauten.iter().map(|g| &g.id).collect::<BTreeSet<_>>();
    if ids.len() != bauten.len() || eigene.iter().any(|k| !ids.contains(k)) {
        return Err("Mehrdeutige Umrisse oder eigene Gebäude fehlen im Umgebungsmodell.".into());
    }
    if studie
        .korrekturen
        .iter()
        .any(|k| !ids.contains(&k.id) || eigene.contains(&k.id))
    {
        return Err("Umgebung geändert. Zuordnung der eigenen Korrekturen prüfen.".into());
    }
    u.selbst = eigene.iter().cloned().collect();
    if neu["gekuerzt"].as_bool() == Some(true) {
        u.protokoll.push("Umgebungsmodell am Rand gekürzt.".into())
    }
    let basis = s.bounds;
    let mat = s.material;
    let ebene = s.ebene.take();
    gelaende(
        s,
        l,
        &f,
        serde_json::from_value(neu["fern"].clone()).ok(),
        abzug,
    );
    if studie.restflaechen {
        u.restdreiecke = rest(s, l, &f, &bauten, &eigene, abzug);
        u.protokoll.push("Zusätzliche DOM-Flächen ab 1 m über Gelände, ohne Objektklassifikation und nur im Nahbereich. Blick auf den Erfassungszeitpunkt.".into());
    }
    for g in &bauten {
        if eigene.contains(&g.id) {
            continue;
        }
        let alt = g.raster_m.as_ref();
        let terrain = g.terrain_m.or_else(|| alt?.dgm_median);
        let dom = g.dom_m.or_else(|| alt?.dom_median);
        let nr = u.bauten.len();
        u.bauten.push(Koerper {
            id: g.id.clone(),
            abstand_m: g.distanz_m,
            zellen: alt.map_or(g.n, |r| r.punkte),
            dach_p10_p90_m: g.p10_p90_m,
            ueber_grund_m: g.dom_dgm_m,
            dom_median_m: dom,
            basis_raster_m: terrain,
            abdeckung: alt.map_or(g.abdeckung, |r| r.abdeckung),
            ..Default::default()
        });
        let k = u.bauten.last_mut().unwrap();
        let korrektur = studie.korrekturen.iter().find(|x| x.id == g.id);
        if let Some(v) = korrektur.filter(|v| v.ausblenden) {
            k.status = format!("Ausgeschlossen · {}", v.beleg);
            continue;
        }
        let manuell = korrektur.and_then(|v| v.dach_z);
        if !g.offen.is_empty() && manuell.is_none() {
            k.status = g.offen.clone();
            continue;
        }
        let Some(fuss) = terrain.or_else(|| g.kontur.iter().find_map(|p| f.niveau(*p))) else {
            k.status = "Geländehöhe fehlt".into();
            continue;
        };
        let Some(dach) = manuell.map(|z| z + abzug).or(dom) else {
            k.status = "Keine belegte Dachhöhe".into();
            continue;
        };
        if !(0. ..=500.).contains(&(dach - fuss))
            || dach <= fuss
            || fuss.abs() > 5000.
            || manuell.is_none() && k.abdeckung < 0.7
        {
            k.status = "Höhe oder Rasterabdeckung unklar".into();
            continue;
        }
        let stuetzen = if manuell.is_none() {
            g.punkte_cm.as_slice()
        } else {
            &[]
        };
        let mut netz = Dachnetz {
            konstant: dach,
            stuetzen,
            cache: BTreeMap::new(),
            min: f64::INFINITY,
            max: f64::NEG_INFINITY,
        };
        let tief = g
            .kontur
            .iter()
            .filter_map(|p| f.niveau(*p))
            .fold(fuss, f64::min);
        let start = s.dreiecke.len();
        if !streifen(s, l, g, &mut netz, BAUTEN + nr, abzug, tief - abzug, raster)
            || netz.min <= tief
        {
            s.dreiecke.truncate(start);
            k.status = "Dachnetz oder Höhe prüfen · unberücksichtigt".into();
            continue;
        }
        k.modelliert = true;
        k.stuetzpunkte = stuetzen.len();
        k.modell_z_spannweite = Some([netz.min - abzug, netz.max - abzug]);
        k.status = if let Some(c) = korrektur {
            format!("Manuelles Dach · {}", c.beleg)
        } else if stuetzen.is_empty() {
            "Schattenkörper nach DOM-Median".into()
        } else {
            format!("DOM · {} lokale Mediane", stuetzen.len())
        };
    }
    s.bounds = basis;
    s.material = mat;
    s.ebene = ebene;
    s.gelände = Color32::from_rgb(235, 240, 238);
    if u.anzahl() < u.bauten.len() {
        u.protokoll.push(format!(
            "{} weitere Umrisse ohne Beitrag. Gründe bei den Einzelobjekten.",
            u.bauten.len() - u.anzahl()
        ))
    }
    Ok(u)
}
