//! Explizite Messreihen in einem lokalen Bezug. Alle Eingaben bleiben editierbar.
use super::*;
type XY = [f64; 2];
type XYZ = [f64; 3];
type Data = [f64; 7];

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub(super) enum Feature {
    Rand,
    Ausschnitt,
    Gaube,
    Stufen,
    Trasse,
    Laibung,
}
impl Feature {
    fn label(self) -> &'static str {
        match self {
            Self::Rand => "Außenkontur",
            Self::Ausschnitt => "Durchbruch",
            Self::Gaube => "Giebelgaube",
            Self::Stufen => "Einzelstufen und Podeste",
            Self::Trasse => "Sichtbarer Abschnitt",
            Self::Laibung => "Fassadenöffnung",
        }
    }
    fn fields(self) -> &'static [&'static str] {
        match self {
            Self::Rand | Self::Ausschnitt => &["Abstand U", "Abstand V"],
            Self::Gaube => &[
                "U vorn", "U hinten", "V links", "V rechts", "Traufe Z", "First V", "First Z",
            ],
            Self::Stufen => &["Station", "Höhe über A"],
            Self::Trasse => &["B Z minus A Z"],
            Self::Laibung => &["Station", "Unterkante", "Breite", "Höhe", "Versatz"],
        }
    }
    fn count(self) -> usize {
        match self {
            Self::Rand | Self::Ausschnitt => 3,
            Self::Stufen => 2,
            _ => 1,
        }
    }
    fn many(self) -> bool {
        self.count() > 1
    }
    pub(super) fn allowed(self, kind: Art) -> bool {
        Self::for_kind(kind).contains(&self)
    }
    fn for_kind(kind: Art) -> &'static [Self] {
        match kind {
            Art::Decke => &[Self::Rand, Self::Ausschnitt],
            Art::Dach => &[Self::Rand, Self::Ausschnitt, Self::Gaube],
            Art::Treppe => &[Self::Stufen],
            Art::Leitung => &[Self::Trasse],
            Art::Fassade => &[Self::Laibung],
            _ => &[],
        }
    }
}

#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
pub(super) struct Reading {
    pub(super) measured: [Option<f64>; 7],
    pub(super) control: [Option<f64>; 7],
    #[serde(default)]
    pub(super) landing: bool,
}
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub(super) struct Profile {
    pub(super) kind: Feature,
    pub(super) rows: Vec<Reading>,
}
impl Profile {
    pub(super) fn empty(kind: Feature) -> Self {
        Self {
            kind,
            rows: vec![Reading::default(); kind.count()],
        }
    }
    fn values(&self, limit: f64, control: bool) -> Resultat<Vec<Data>> {
        let n = self.kind.fields().len();
        if self.rows.len() < self.kind.count()
            || !self.kind.many() && self.rows.len() != 1
            || self.rows.len() > 512
        {
            return Err(format!("{} · Anzahl Messpunkte prüfen.", self.kind.label()));
        }
        let mut out = vec![];
        for (i, p) in self.rows.iter().enumerate() {
            let mut row = [0.; 7];
            if (self.kind != Feature::Stufen || i + 1 == self.rows.len()) && p.landing
                || p.measured[n..]
                    .iter()
                    .chain(&p.control[n..])
                    .any(Option::is_some)
            {
                return Err("Angaben passen nicht zum Messprofil.".into());
            }
            for (k, name) in self.kind.fields().iter().enumerate() {
                let valid = |v: &f64| v.is_finite() && v.abs() <= 10_000_000.;
                let (Some(a), Some(b)) = (p.measured[k].filter(valid), p.control[k].filter(valid))
                else {
                    return Err(format!(
                        "{} · Punkt {} · {name} und Kontrolle in mm eintragen.",
                        self.kind.label(),
                        i + 1
                    ));
                };
                if (a - b).abs() > limit + 1e-8 {
                    return Err(format!(
                        "Punkt {} · {name} weicht um {:.1} mm ab.",
                        i + 1,
                        (a - b).abs()
                    ));
                }
                row[k] = (if control { b } else { a }) / 1000.;
            }
            out.push(row);
        }
        Ok(out)
    }
}
pub(super) fn edit(part: &mut Part, ui: &mut Ui) {
    let options = Feature::for_kind(part.kind);
    if options.is_empty() {
        return;
    }
    ui.separator();
    ui.strong(crate::sprache::t("Detailaufmaß"));
    ui.label(match part.kind{
        Art::Dach=>crate::sprache::t("Grundriss in mm ab A. U läuft von der Traufe zum First, V quer dazu. Die Trauf- und Firsthöhen der Gaube zählen ab A. Nur vollständig sichtbare, gerade Giebelgauben mit waagerechtem First erfassen."),
        Art::Decke=>crate::sprache::t("U entlang A–B, V quer dazu. Außenkontur und Durchbrüche in mm ab A umlaufend eingeben. Den Startpunkt nicht wiederholen."),
        Art::Treppe=>crate::sprache::t("Oberkante jeder Setzstufe ab A in mm. Station ab Laufbeginn, Höhe über A. Einen folgenden Absatz als Podest markieren. Für abgewinkelte Läufe weitere Treppen anlegen."),
        Art::Fassade=>crate::sprache::t("Station ab A, Unterkante ab A Z. Positiver Versatz zeigt nach links der Achse. Nur die beobachteten Laibungen modellieren."),
        Art::Leitung=>crate::sprache::t("A und B sind die sichtbaren Achsenenden. Pro geradem Abschnitt Durchmesser, Länge und vorzeichenbehafteten Höhenunterschied messen. Waagerecht bedeutet 0 mm. Verdeckungen unterbrechen die Aufnahme."),
        _=>"",
    });
    ui.small(crate::sprache::t("Alle Detailwerte in mm. Belege und Lageunsicherheit oben gelten für beide vollständigen Messreihen. Bei anderen Quellen einen eigenen Abschnitt anlegen."));
    ui.horizontal_wrapped(|ui| {
        for &kind in options {
            if matches!(kind, Feature::Rand | Feature::Trasse | Feature::Stufen)
                && part.profiles.iter().any(|f| f.kind == kind)
            {
                continue;
            }
            if ui.button(format!("+ {}", kind.label())).clicked() {
                part.profiles.push(Profile::empty(kind))
            }
        }
    });
    let mut remove = None;
    for (j, p) in part.profiles.iter_mut().enumerate() {
        ui.push_id(("detail", j, p.kind as u8), |ui| {
            CollapsingHeader::new(format!("{} · {}", j + 1, p.kind.label()))
                .default_open(true)
                .show(ui, |ui| {
                    let mut del = None;
                    let len = p.rows.len();
                    for (i, r) in p.rows.iter_mut().enumerate() {
                        ui.push_id(i, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                if p.kind.many() {
                                    ui.strong(crate::sprache::satz!("Punkt {}", i + 1));
                                }
                                if p.kind == Feature::Stufen && i + 1 < len {
                                    ui.checkbox(&mut r.landing, crate::sprache::t("Danach Podest"));
                                }
                                if len > p.kind.count()
                                    && ui
                                        .small_button(crate::sprache::t("Punkt entfernen"))
                                        .clicked()
                                {
                                    del = Some(i);
                                }
                            });
                            for (k, label) in p.kind.fields().iter().enumerate() {
                                ui.push_id(k, |ui| {
                                    ui.horizontal_wrapped(|ui| {
                                        messung::optional(ui, label, &mut r.measured[k]);
                                        messung::optional(ui, "Kontrolle", &mut r.control[k]);
                                    })
                                });
                            }
                        });
                    }
                    if let Some(i) = del {
                        p.rows.remove(i);
                        if let Some(row) = p.rows.last_mut() {
                            row.landing = false
                        }
                    }
                    ui.horizontal_wrapped(|ui| {
                        if p.kind.many()
                            && len < 512
                            && ui.button(crate::sprache::t("Punkt ergänzen")).clicked()
                        {
                            p.rows.push(Default::default());
                        }
                        if ui.button(crate::sprache::t("Reihe entfernen")).clicked() {
                            remove = Some(j)
                        }
                    });
                });
        });
    }
    if let Some(j) = remove {
        part.profiles.remove(j);
    }
}

fn area(ring: &[XY]) -> f64 {
    edges(ring)
        .map(|(a, b)| a[0] * b[1] - a[1] * b[0])
        .sum::<f64>()
        .abs()
        * 0.5
}
fn edges(v: &[XY]) -> impl Iterator<Item = (XY, XY)> + '_ {
    v.iter().copied().zip(v.iter().copied().cycle().skip(1))
}
fn orient(a: XY, b: XY, c: XY) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}
fn intersects(a: XY, b: XY, c: XY, d: XY) -> bool {
    if (0..2)
        .any(|k| a[k].min(b[k]) > c[k].max(d[k]) + 1e-8 || c[k].min(d[k]) > a[k].max(b[k]) + 1e-8)
    {
        return false;
    }
    let crosses = |a, b, c, d| {
        let p = orient(a, b, c);
        let q = orient(a, b, d);
        p.abs() < 1e-10 || q.abs() < 1e-10 || p.signum() != q.signum()
    };
    crosses(a, b, c, d) && crosses(c, d, a, b)
}
fn inside(r: &[XY], p: XY) -> bool {
    edges(r)
        .filter(|(a, b)| {
            (a[1] > p[1]) != (b[1] > p[1])
                && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0]
        })
        .count()
        % 2
        == 1
}
fn check_rings(rings: &[Vec<XY>]) -> Resultat<f64> {
    if rings.iter().map(Vec::len).sum::<usize>() > 2048 {
        return Err("Kontur in kleinere Abschnitte gliedern.".into());
    }
    let mut net = 0.;
    for (j, r) in rings.iter().enumerate() {
        if r.len() < 3 || area(r) <= 1e-8 {
            return Err("Mindestens drei unterschiedliche Eckpunkte erforderlich.".into());
        }
        for (i, (a, b)) in edges(r).enumerate() {
            let c = r[(i + 2) % r.len()];
            if (a[0] - b[0]).hypot(a[1] - b[1]) < 1e-6
                || (orient(a, b, c).abs() < 1e-10
                    && (a[0] - b[0]) * (c[0] - b[0]) + (a[1] - b[1]) * (c[1] - b[1]) > 0.)
            {
                return Err("Doppelte Punkte und rückläufige Kanten entfernen.".into());
            }
            for (k, (c, d)) in edges(r).enumerate().skip(i + 2) {
                if !(i == 0 && k == r.len() - 1) && intersects(a, b, c, d) {
                    return Err("Kontur schneidet sich.".into());
                }
            }
        }
        for (k, other) in rings[..j].iter().enumerate() {
            if edges(other).any(|(a, b)| edges(r).any(|(c, d)| intersects(a, b, c, d)))
                || (k == 0 && !inside(other, r[0]))
                || k > 0 && (inside(other, r[0]) || inside(r, other[0]))
            {
                return Err(
                    "Ausschnitte müssen getrennt und vollständig innerhalb der Kontur liegen."
                        .into(),
                );
            }
        }
        net += if j == 0 { area(r) } else { -area(r) };
    }
    if net <= 0. {
        return Err("Keine verbleibende Fläche.".into());
    }
    Ok(net)
}
fn fixed(kind: Feature, rows: &[(Feature, Vec<Data>)]) -> Resultat<&[Data]> {
    let mut list = rows.iter().filter(|v| v.0 == kind);
    let r = list
        .next()
        .ok_or_else(|| format!("{} anlegen und messen.", kind.label()))?;
    if list.next().is_some() {
        return Err(format!("{} ist mehrfach erfasst.", kind.label()));
    }
    Ok(&r.1)
}

impl Part {
    // Surface coordinates are defined by the measured AB and its left normal.
    // The control is evaluated separately, never used to complete the measurement.
    pub(super) fn detail(
        &self,
        a: [f64; 5],
        w: f64,
        h: f64,
        limit: f64,
        control: bool,
        g: &mut Shape,
    ) -> Resultat<()> {
        if self.profiles.len() > 256 || self.profiles.iter().any(|f| !f.kind.allowed(self.kind)) {
            return Err(
                "Detailreihen passen nicht zur Bauteilart oder überschreiten den Umfang.".into(),
            );
        }
        let rows = self
            .profiles
            .iter()
            .map(|p| Ok((p.kind, p.values(limit, control)?)))
            .collect::<Resultat<Vec<_>>>()?;
        let [x, y, z, ex, ey] = a;
        let l = (ex - x).hypot(ey - y);
        let (c, s) = if l > 1e-10 {
            ((ex - x) / l, (ey - y) / l)
        } else {
            (1., 0.)
        };
        let at = |u: f64, v: f64, d: f64| [x + u * c - v * s, y + u * s + v * c, z + d];
        let tolerance = limit * 0.001 + 1e-9;
        let rect = |a, b, c, d| vec![[a, b], [c, b], [c, d], [a, d]];
        g.faces.clear();
        g.triangles.clear();
        g.step_m = None;
        match self.kind {
            Art::Leitung => {
                let dz = fixed(Feature::Trasse, &rows)?[0][0];
                let axis = l.hypot(dz);
                if axis < 1e-7 || (axis - h).abs() > tolerance {
                    return Err(format!(
                        "Achsabstand {:.1} mm und sichtbare Länge {:.1} mm prüfen.",
                        axis * 1000.,
                        h * 1000.
                    ));
                }
                let rim = |i: usize, end: bool| {
                    let (sn, cs) = (std::f64::consts::TAU * i as f64 / 32.).sin_cos();
                    let t = if end { 1. } else { 0. };
                    at(
                        t * l - 0.5 * w * sn * dz / axis,
                        0.5 * w * cs,
                        t * dz + 0.5 * w * sn * l / axis,
                    )
                };
                for i in 0..32 {
                    g.faces.push([
                        rim(i, false),
                        rim(i + 1, false),
                        rim(i + 1, true),
                        rim(i, true),
                    ]);
                }
                g.angle_deg = dz.atan2(l).to_degrees();
                g.measured = Some(
                    json!({"axis_m":[[x,y,z],[ex,ey,z+dz]],"diameter_m":w,"observedLength_m":h,"openEnds":true}),
                );
            }
            Art::Treppe => {
                let list = fixed(Feature::Stufen, &rows)?;
                if Some(list.len() as f64) != self.steps || self.steps_check != self.steps {
                    return Err(
                        "Eine Zeile pro gemessener und unabhängig gezählter Steigung erfassen."
                            .into(),
                    );
                }
                if list[0][0].abs() > 1e-9
                    || (list.last().unwrap()[0] - l).abs() > tolerance
                    || (list.last().unwrap()[1] - h).abs() > tolerance
                {
                    return Err("Erste Station muss bei A liegen. Letzte Stufenkante mit B und Gesamthöhe abgleichen.".into());
                }
                let mut prev = 0.;
                let mut stairs = vec![];
                for (n, row) in list.iter().enumerate() {
                    let [u, v, ..] = *row;
                    if v <= prev || n > 0 && u <= list[n - 1][0] {
                        return Err(format!("Station und Höhe bei Steigung {} prüfen.", n + 1));
                    }
                    g.faces
                        .push([at(u, 0., prev), at(u, 0., v), at(u, w, v), at(u, w, prev)]);
                    let next = list.get(n + 1).map(|p| p[0]);
                    if let Some(b) = next {
                        g.faces
                            .push([at(u, 0., v), at(b, 0., v), at(b, w, v), at(u, w, v)])
                    }
                    stairs.push(json!({"station_m":u,"rise_m":v-prev,"going_m":next.map(|b|b-u),"landing":self.profiles[0].rows[n].landing}));
                    prev = v;
                }
                g.measured = Some(json!({"steps":stairs}));
            }
            Art::Fassade | Art::Dach | Art::Decke => {
                let facade = self.kind == Art::Fassade;
                let roof = self.kind == Art::Dach;
                let span = if facade { h } else { w };
                let mut rings = vec![rect(0., 0., l, span)];
                if rows.iter().any(|r| r.0 == Feature::Rand) {
                    rings[0] = fixed(Feature::Rand, &rows)?
                        .iter()
                        .map(|v| [v[0], v[1]])
                        .collect();
                    for (k, extent) in [l, span].into_iter().enumerate() {
                        let lo = rings[0].iter().map(|v| v[k]).fold(f64::INFINITY, f64::min);
                        let hi = rings[0]
                            .iter()
                            .map(|v| v[k])
                            .fold(f64::NEG_INFINITY, f64::max);
                        if lo.abs() > tolerance || (hi - extent).abs() > tolerance {
                            return Err("Außenkontur mit A, B und Gesamtbreite abgleichen.".into());
                        }
                    }
                }
                let mut dormers = vec![];
                for (kind, v) in rows {
                    match kind {
                        Feature::Rand => {}
                        Feature::Ausschnitt => rings.push(v.iter().map(|v| [v[0], v[1]]).collect()),
                        Feature::Laibung => {
                            let [u, b, width, height, d, ..] = v[0];
                            if width <= 0. || height <= 0. || d.abs() > w + tolerance {
                                return Err("Lichte Maße und Versatz gegenüber der gemessenen Fassadentiefe prüfen.".into());
                            }
                            let panel = rect(u, b, u + width, b + height);
                            if d.abs() > 1e-8 {
                                for ([u1, z1], [u2, z2]) in edges(&panel) {
                                    g.faces.push([
                                        at(u1, 0., z1),
                                        at(u2, 0., z2),
                                        at(u2, d, z2),
                                        at(u1, d, z1),
                                    ]);
                                }
                            }
                            rings.push(panel);
                        }
                        Feature::Gaube => {
                            let [u, v, a, b, eave, mid, ridge] = v[0];
                            if !(u < v && a < mid && mid < b && eave > v * h / l && ridge > eave) {
                                return Err("Gaube prüfen. Der First muss zwischen und über den Traufen liegen. Die Traufen müssen über der hinteren Dachkante liegen.".into());
                            }
                            rings.push(rect(u, a, v, b));
                            for (p, q, lo, hi) in [(a, mid, eave, ridge), (mid, b, ridge, eave)] {
                                g.faces.push([
                                    at(u, p, lo),
                                    at(v, p, lo),
                                    at(v, q, hi),
                                    at(u, q, hi),
                                ]);
                                for end in [u, v] {
                                    g.faces.push([
                                        at(end, p, end * h / l),
                                        at(end, q, end * h / l),
                                        at(end, q, hi),
                                        at(end, p, lo),
                                    ]);
                                }
                            }
                            for t in [a, b] {
                                g.faces.push([
                                    at(u, t, u * h / l),
                                    at(v, t, v * h / l),
                                    at(v, t, eave),
                                    at(u, t, eave),
                                ])
                            }
                            dormers.push(json!({"ridge_m":[at(u,mid,ridge),at(v,mid,ridge)],"eaves_m":[[at(u,a,eave),at(v,a,eave)],[at(u,b,eave),at(v,b,eave)]]}));
                        }
                        _ => return Err("Unpassende Messreihe.".into()),
                    }
                }
                let net = check_rings(&rings)?;
                let mut mesh = modellblick::objekt(self.id.clone(), "Aufmaß", "Kontur".into());
                let color = [101, 150, 155];
                if roof || facade {
                    bau::horizontal(&mut mesh, &rings[0], &rings[1..], 0., color)?;
                } else {
                    bau::platte(&mut mesh, &rings[0], &rings[1..], 0., h, color)?;
                }
                let world = |[u, v, d]: XYZ| {
                    if facade {
                        at(u, 0., v)
                    } else if roof {
                        at(u, v, h * u / l)
                    } else {
                        at(u, v, d)
                    }
                };
                for (triangle, _) in mesh.dreiecke {
                    g.triangles.push(triangle.map(world))
                }
                let net_area = if roof { net * l.hypot(h) / l } else { net };
                let zones = rings
                    .iter()
                    .map(|r| {
                        r.iter()
                            .map(|&[u, v]| world([u, v, 0.]))
                            .collect::<Vec<_>>()
                    })
                    .collect::<Vec<_>>();
                let mut info =
                    json!({"boundary_m":zones[0],"cuts_m":zones[1..],"netSurface_m2":net_area});
                if roof {
                    info["dormers"] = json!(dormers);
                    // Only measured segments at the extreme values are eave/ridge candidates.
                    for (label, pos) in [("eaves_m", 0.), ("ridge_m", l)] {
                        let edges = edges(&rings[0])
                            .filter(|(p, q)| {
                                (p[0] - pos).abs() <= tolerance && (q[0] - pos).abs() <= tolerance
                            })
                            .map(|(p, q)| [p, q].map(|[u, v]| world([u, v, 0.])))
                            .collect::<Vec<_>>();
                        info[label] = json!(edges);
                    }
                }
                g.measured = Some(info);
            }
            Art::Anlage | Art::Heizkörper => {
                return Err("Geräte als vollständig sichtbaren Umriss erfassen.".into())
            }
        }
        Ok(())
    }
}
