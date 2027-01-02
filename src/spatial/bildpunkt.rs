//! Pass- und Kontrollpunkte aus Originalansichten. Die Rohwolke bleibt unverändert.
use super::*;
use crate::{design::WARNUNG, sprache::t};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(super) struct Marke {
    view: String,
    sha: String,
    pts: Option<i64>,
    time_base: Option<String>,
    xy: [f64; 2],
}

const FALSCH: &str = "Bildmarke doppelt oder einer anderen Aufnahme zugeordnet.";
const FEHLER: &str = "Bildmarken und berechnete Lage stimmen nicht überein.";
const KAMERA: &str = "Kamerakalibrierung fehlt oder ist unplausibel.";

type Punkt = [f64; 3];

fn skalar(a: Punkt, b: Punkt) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn richtung(a: Punkt, b: Punkt) -> Resultat<Punkt> {
    let d = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let len = skalar(d, d).sqrt();
    if len <= 1e-9 || !len.is_finite() {
        return Err(FEHLER.into());
    }
    Ok(d.map(|v| v / len))
}
fn winkel(a: Punkt, b: Punkt) -> f64 {
    skalar(a, b).abs().min(1.).acos().to_degrees()
}

// Unabhängige Vorwärtsprojektion aus den gespeicherten äußeren und inneren
// Orientierungen. Kein Python, kein Zugriff auf den flüchtigen Rechencache.
fn projektion(k: &Value, p: Punkt) -> Resultat<([f64; 2], Punkt)> {
    let pose: [[f64; 4]; 3] =
        serde_json::from_value(k["worldToCamera"].clone()).map_err(|_| KAMERA)?;
    let center: Punkt = serde_json::from_value(k["center"].clone()).map_err(|_| KAMERA)?;
    let params: Vec<f64> = serde_json::from_value(k["parameters"].clone()).map_err(|_| KAMERA)?;
    let (fx, fy, cx, cy, k1, k2) = match (k["camera"].as_str(), params.as_slice()) {
        (Some("SIMPLE_RADIAL"), &[f, x, y, a]) => (f, f, x, y, a, 0.),
        (Some("SIMPLE_PINHOLE"), &[f, x, y]) => (f, f, x, y, 0., 0.),
        (Some("PINHOLE"), &[fx, fy, x, y]) => (fx, fy, x, y, 0., 0.),
        (Some("RADIAL"), &[f, x, y, a, b]) => (f, f, x, y, a, b),
        _ => return Err(KAMERA.into()),
    };
    if fx <= 0. || fy <= 0. || k1.abs() > 1. || k2.abs() > 1. {
        return Err(KAMERA.into());
    }
    let rot = pose.map(|r| [r[0], r[1], r[2]]);
    for (a, row) in rot.iter().enumerate() {
        if (skalar(*row, center) + pose[a][3]).abs() > 1e-5
            || rot
                .iter()
                .enumerate()
                .any(|(b, r)| (skalar(*row, *r) - if a == b { 1. } else { 0. }).abs() > 1.1e-5)
        {
            return Err(KAMERA.into());
        }
    }
    let [a, b, c] = rot;
    let det = skalar(
        a,
        [
            b[1] * c[2] - b[2] * c[1],
            b[2] * c[0] - b[0] * c[2],
            b[0] * c[1] - b[1] * c[0],
        ],
    );
    if det < 0. {
        return Err(KAMERA.into());
    }
    let [x, y, z] = pose.map(|r| skalar([r[0], r[1], r[2]], p) + r[3]);
    if z <= 1e-9 {
        return Err(FEHLER.into());
    }
    let (x, y) = (x / z, y / z);
    let r2 = x * x + y * y;
    let d = if let Some(v) = k.get("rawCorrection") {
        if k["camera"] != "PINHOLE" {
            return Err(KAMERA.into());
        }
        super::kamera::rueckprojektion(v, r2.sqrt())?
    } else {
        1. + r2 * (k1 + k2 * r2)
    };
    let uv = [fx * x * d + cx, fy * y * d + cy];
    if !uv.iter().all(|v| v.is_finite()) || 1. + 3. * k1 * r2 + 5. * k2 * r2 * r2 <= 0. {
        return Err(KAMERA.into());
    }
    Ok((uv, richtung(p, center)?))
}

struct Bild<'a> {
    datei: &'a Value,
    n: usize,
    obs: &'a Value,
    kamera: &'a Value,
    abmessung: [usize; 2],
}
impl Bild<'_> {
    fn id(&self) -> &str {
        self.obs["view"].as_str().unwrap_or_default()
    }
    fn kennung(&self) -> String {
        let datei = self.datei["file"].as_str().unwrap_or("–");
        if let Some(sec) = self.obs["seconds"].as_f64() {
            format!("{datei} · {sec:.3} s · PTS {}", self.obs["pts"])
        } else {
            datei.to_owned()
        }
    }
    fn marke(&self, xy: [f64; 2]) -> Marke {
        Marke {
            xy,
            view: self.id().into(),
            sha: self.datei["sha"].as_str().unwrap_or_default().into(),
            pts: self.obs["pts"].as_i64(),
            time_base: self.obs["timeBase"].as_str().map(String::from),
        }
    }
    fn laden(&self, pfade: &[PathBuf], key: &str, row: usize) -> Value {
        json!({"action":"frame","file":self.datei,"frame":self.n,"paths":pfade,
          "marking":{"key":key,"row":row,"view":self.id(),"sha":self.datei["sha"],"pts":self.obs["pts"]}})
    }
}
/// Beide Hinweise müssen zu verschiedenen, benutzbaren Originalansichten
/// derselben Bildgruppe gehören. Gleiche Dateinamen reichen nicht aus.
pub(super) fn blickpaar(gruppe: &Value, dateien: &[Value], rand: &Value) -> Option<()> {
    let size = gruppe["size"].as_u64()?;
    if rand["indices"]
        .as_array()?
        .iter()
        .any(|n| n.as_u64().is_none_or(|i| i >= size))
    {
        return None;
    }
    let bilder = ansichten(&gruppe["cameras"], dateien);
    let [a, b] = rand["views"].as_array()?.as_slice() else {
        return None;
    };
    let original = |v: &Value| {
        let mut treffer = bilder.iter().filter(|x| v["view"] == x.id());
        let x = treffer.next()?;
        if treffer.next().is_some() || v["pts"] != x.obs["pts"] || v["seconds"] != x.obs["seconds"]
        {
            return None;
        }
        Some((x.datei["sha"].as_str()?, x.obs["pts"].as_i64()))
    };
    (original(a)? != original(b)?).then_some(())
}

fn ansichten<'a>(cameras: &'a Value, files: &'a [Value]) -> Vec<Bild<'a>> {
    let Some(cams) = cameras.as_object() else {
        return vec![];
    };
    let mut by_name = BTreeMap::new();
    for cam in cams.values() {
        let Some(name) = cam["view"].as_str() else {
            return vec![];
        };
        if by_name.insert(name, cam).is_some() {
            return vec![];
        }
    }
    let mut bilder = Vec::new();
    for datei in files {
        for (n, obs) in datei["observations"]
            .as_array()
            .into_iter()
            .flatten()
            .enumerate()
        {
            let Some(name) = obs["view"].as_str() else {
                continue;
            };
            let Some(&kamera) = by_name.get(name) else {
                continue;
            };
            let Ok(abmessung) = serde_json::from_value::<[usize; 2]>(obs["viewSize"].clone())
            else {
                continue;
            };
            if datei["sha"] == kamera["sha"]
                && datei["sha"].is_string()
                && obs["reason"].is_null()
                && abmessung.iter().all(|v| (1..=2000).contains(v))
            {
                bilder.push(Bild {
                    datei,
                    n,
                    obs,
                    kamera,
                    abmessung,
                });
            }
        }
    }
    bilder
}

pub(super) fn pruefen(bericht: &Value, gruppe: &Value, dateien: &[Value]) -> Resultat<()> {
    let punkte = bericht["errors"].as_array().ok_or(FEHLER)?;
    if punkte.iter().all(|p| {
        p["index"].is_u64() && p.get("marks").is_none() && p.get("triangulation").is_none()
    }) {
        return Ok(());
    }
    let bilder = ansichten(&gruppe["cameras"], dateien);
    let mut belegt = BTreeMap::<String, Vec<[f64; 2]>>::new();
    for p in punkte {
        if p["index"].is_u64() {
            if p.get("marks").is_some() || p.get("triangulation").is_some() {
                return Err(FALSCH.into());
            }
            continue;
        }
        let pt: Punkt = serde_json::from_value(p["source"].clone()).map_err(|_| FEHLER)?;
        let marken: Vec<Marke> = serde_json::from_value(p["marks"].clone()).map_err(|_| FALSCH)?;
        let tri = &p["triangulation"];
        let errors = tri["errorsPx"].as_array().ok_or(FEHLER)?;
        if !p["index"].is_null()
            || gruppe["metric"] != false
            || !(3..=32).contains(&marken.len())
            || errors.len() != marken.len()
            || tri["limitPx"].as_f64() != Some(3.)
        {
            return Err(FALSCH.into());
        }
        let mut blick = BTreeSet::new();
        let mut rays = vec![];
        let mut max = 0_f64;
        for (m, e) in marken.iter().zip(errors) {
            let mut passend = bilder.iter().filter(|b| b.id() == m.view);
            let b = passend.next().ok_or(FALSCH)?;
            let [x, y] = m.xy;
            let belege = belegt.entry(m.view.clone()).or_default();
            if passend.next().is_some()
                || b.marke(m.xy) != *m
                || !blick.insert((&m.sha, m.pts))
                || x < 0.
                || y < 0.
                || x >= b.abmessung[0] as f64
                || y >= b.abmessung[1] as f64
                || belege.iter().any(|q| (x - q[0]).hypot(y - q[1]) <= 1.5)
            {
                return Err(FALSCH.into());
            }
            belege.push(m.xy);
            let (uv, ray) = projektion(b.kamera, pt)?;
            let d = (x - uv[0]).hypot(y - uv[1]);
            if (d - e.as_f64().ok_or(FEHLER)?).abs() > 1e-6 || d > 3. + 1e-9 {
                return Err(FEHLER.into());
            }
            max = max.max(d);
            rays.push(ray);
        }
        let mut best = (0., 0, 0);
        for (i, &a) in rays.iter().enumerate() {
            for (j, &b) in rays.iter().enumerate().skip(i + 1) {
                let angle = winkel(a, b);
                if angle > best.0 {
                    best = (angle, i, j);
                }
            }
        }
        if best.0 < 3. - 1e-9
            || !rays
                .iter()
                .any(|&a| winkel(a, rays[best.1]).min(winkel(a, rays[best.2])) >= 1.5 - 1e-9)
            || (best.0 - tri["angleDeg"].as_f64().ok_or(FEHLER)?).abs() > 1e-6
            || (max - tri["maxPx"].as_f64().ok_or(FEHLER)?).abs() > 1e-6
        {
            return Err(FEHLER.into());
        }
        let matrix: [[f64; 4]; 4] =
            serde_json::from_value(bericht["matrix"].clone()).map_err(|_| FEHLER)?;
        let ziel: Punkt = serde_json::from_value(p["alignedM"].clone()).map_err(|_| FEHLER)?;
        for (m, v) in matrix.iter().zip(ziel) {
            if (skalar([m[0], m[1], m[2]], pt) + m[3] - v).abs() > 1e-7 {
                return Err(FEHLER.into());
            }
        }
    }
    Ok(())
}

// Dieselbe Textur für die Übersicht und den vergrößerten Ausschnitt verwenden.
// Im Bild liegen die Pixelzentren bei n + 0,5 wie in den Bildspuren.
fn kreuz(ui: &Ui, p: Pos2, f: Color32) {
    let paint = ui.painter();
    for (w, color) in [(3., crate::design::NAVY), (1.5_f32, f)] {
        let strich = Stroke::new(w, color);
        paint.circle_stroke(p, 7., strich);
        for vec in [vec2(1., 0.), vec2(0., 1.)] {
            for sign in [-1., 1.] {
                paint.line_segment([p + vec * (sign * 3.), p + vec * (sign * 13.)], strich);
            }
        }
    }
}

fn ausschnitt(tex: &TextureHandle, mitte: Option<Pos2>, zoom: f32) -> Rect {
    let ziel = mitte.unwrap_or(pos2(0.5, 0.5));
    let breite = tex.size_vec2();
    let anteil = (Vec2::splat(1. / zoom))
        .max(Vec2::splat(16.) / breite)
        .min(Vec2::splat(1.));
    let start = (ziel - anteil * 0.5)
        .max(Pos2::ZERO)
        .min(pos2(1., 1.) - anteil);
    Rect::from_min_size(start, anteil)
}

#[derive(Clone, Copy)]
struct Lupe {
    zoom: f32,
    mitte: Option<Pos2>,
}
impl Default for Lupe {
    fn default() -> Self {
        Self {
            zoom: 1.,
            mitte: None,
        }
    }
}
fn setzen(marken: &mut Vec<Marke>, neu: Marke) {
    if let Some(m) = marken.iter_mut().find(|m| m.view == neu.view) {
        *m = neu;
    } else if marken.len() < 32 {
        marken.push(neu);
        marken.sort_by(|a, b| a.view.cmp(&b.view));
    }
}
fn markieren(ui: &mut Ui, id: Id, tex: &TextureHandle, bild: &Bild, r: &mut RefPoint) {
    let groesse = tex.size_vec2();
    let marke = r.marks.iter().find(|m| m.view == bild.id());
    let norm = |[x, y]: [f64; 2]| (vec2(x as f32, y as f32) / groesse).to_pos2();
    let mut lupe = ui.data(|d| d.get_temp::<Lupe>(id)).unwrap_or_default();
    let markiert = marke.map(|m| norm(m.xy));
    let mut weg = false;
    ui.horizontal_wrapped(|ui| {
        for zoom in [1., 4., 12., 32.] {
            if ui
                .selectable_label(lupe.zoom == zoom, format!("{zoom:.0}×"))
                .clicked()
            {
                lupe.zoom = zoom;
                if zoom == 1. {
                    lupe.mitte = None;
                } else if markiert.is_some() {
                    lupe.mitte = markiert;
                }
            }
        }
        if let Some(m) = marke {
            ui.monospace(format!("{:.2} / {:.2} px", m.xy[0], m.xy[1]));
            weg = ui.small_button(t("Marke entfernen")).clicked();
        } else if r.marks.len() >= 32 {
            ui.colored_label(WARNUNG, t("Höchstens 32 Ansichten je Punkt."));
        }
    });
    let uv = ausschnitt(tex, lupe.mitte, lupe.zoom);
    let quelle = groesse * uv.size();
    let faktor = (ui.available_width() / quelle.x)
        .min((ui.ctx().screen_rect().height() * 0.52).min(500.) / quelle.y)
        .max(0.001);
    let (rect, res) = ui.allocate_exact_size(quelle * faktor, Sense::click_and_drag());
    #[cfg(test)]
    ui.data_mut(|d| d.insert_temp(id.with("bild"), rect));
    ui.painter().image(tex.id(), rect, uv, Color32::WHITE);
    let ort = |p: Pos2| uv.min + uv.size() * ((p - rect.min) / rect.size());
    if let Some(p) = markiert.filter(|p| uv.contains(*p)) {
        kreuz(
            ui,
            rect.min + rect.size() * ((p - uv.min) / uv.size()),
            crate::design::AQUA,
        );
    }
    if weg {
        r.marks.retain(|m| m.view != bild.id());
    }
    if res.dragged() && lupe.zoom > 1. {
        lupe.mitte = Some(
            (uv.center() - res.drag_delta() / rect.size() * uv.size())
                .max(Pos2::ZERO + uv.size() * 0.5)
                .min(pos2(1., 1.) - uv.size() * 0.5),
        );
    }
    if let Some(p) = res.hover_pos().filter(|p| rect.contains(*p)) {
        let q = ort(p);
        if res.secondary_clicked() {
            lupe.zoom = match lupe.zoom {
                1. => 4.,
                4. => 12.,
                12. => 32.,
                _ => 1.,
            };
            lupe.mitte = Some(q);
        } else if res.clicked() {
            let xy = q.to_vec2() * groesse;
            if xy.x >= 0. && xy.y >= 0. && xy.x < groesse.x && xy.y < groesse.y {
                setzen(&mut r.marks, bild.marke([xy.x as f64, xy.y as f64]));
            }
        }
    }
    res.on_hover_cursor(CursorIcon::Crosshair);
    ui.data_mut(|d| d.insert_temp(id, lupe));
    ui.small(t("Klicken setzt die Marke. Rechtsklick vergrößert den Bildausschnitt. Zum Verschieben ziehen."));
}

pub(super) fn marke_laden(s: &Survey, zeile: usize, view: &str) -> Option<Value> {
    let punkt = s.refs.get(zeile)?;
    let gruppe = s.capture.groups.get(punkt.group)?;
    if gruppe.metric || !s.consent || punkt.index.is_some() {
        return None;
    }
    let marke = punkt.marks.iter().find(|m| m.view == view)?;
    let bilder = ansichten(gruppe.info.get("cameras")?, &s.capture.files);
    let bild = bilder
        .iter()
        .find(|b| b.id() == view && b.marke(marke.xy) == *marke)?;
    Some(bild.laden(&s.paths, &gruppe.key, zeile))
}

pub(super) fn eingabe(ui: &mut Ui, root: Id, group: usize, s: &mut Survey) -> Option<Value> {
    let g = &s.capture.groups[group];
    let bilder = g
        .info
        .get("cameras")
        .filter(|_| !g.metric && s.consent)
        .map(|k| ansichten(k, &s.capture.files))
        .unwrap_or_default();
    let mut launch = None;
    if bilder.len() >= 3 {
        if ui
            .button(t("Punkt in mehreren Bildern markieren"))
            .clicked()
        {
            let row = s.refs.len();
            s.refs.push(RefPoint {
                group,
                ..Default::default()
            });
            launch = Some(bilder[0].laden(&s.paths, &g.key, row));
        }
    } else if !g.metric {
        ui.small(t("Für Bildmarken braucht es drei verknüpfte Originalansichten. Ältere Aufnahmen erneut auswerten."));
    }
    let aktiv = bildhinweis::markierung(ui, root);
    let mut del = None;
    for (j, r) in s
        .refs
        .iter_mut()
        .enumerate()
        .filter(|(_, r)| r.group == group)
    {
        ui.push_id(j,|ui|{
            let zeile=ui.horizontal_wrapped(|ui|{
                field(ui,t("Messpunkt-ID"),&mut r.label);
                if let Some(ix)=&mut r.index{
                    ui.add(DragValue::new(ix).range(0..=g.size.saturating_sub(1)).prefix("#"));
                }
                for (v,label) in r.target.iter_mut().zip(["X","Y","Z"]){messung::optional(ui,label,v);}
                ui.selectable_value(&mut r.check,false,t("Einpassen"));
                ui.selectable_value(&mut r.check,true,t("Unabhängig prüfen"));
                if let Some(index)=r.index{
                    if ui.button(t("Original")).clicked(){
                        launch=Some(json!({"action":"observe","paths":s.paths,"files":s.capture.files,"group":g,"point":index}));
                    }
                }else if !bilder.is_empty(){
                    let n=r.marks.len();
                    if ui.button(crate::sprache::satz!("Bildmarken · {n}")).clicked(){
                        let bild=bilder.iter().find(|b|r.marks.iter().any(|m|m.view==b.id())).unwrap_or(&bilder[0]);
                        launch=Some(bild.laden(&s.paths,&g.key,j));
                    }
                }
                if ui.button(t("Entfernen")).clicked(){del=Some(j)}
            });
            pruefstellen::sprung(ui,root,false,j,&zeile.response);
            if r.index.is_some(){return;}
            if r.marks.len()<3{
                ui.colored_label(WARNUNG,crate::sprache::satz!("Noch {} seitlich versetzte Ansichten markieren.",3-r.marks.len()));
            }
            let Some((daten,tex,neu))=&aktiv else{return};
            let zeiger=&daten["marking"];
            if zeiger["key"]!=g.key||zeiger["row"]!=j{return;}
            let Some(index)=bilder.iter().position(|b|zeiger["view"]==b.id() && daten["source"]==b.datei["sha"]
                && daten["pts"]==b.obs["pts"] && b.abmessung==tex.size()) else{
                bildhinweis::schliessen(ui);
                return;
            };
            let bild=&bilder[index];
            let mut naechstes=index;
            let mut zu=false;
            let kopf=ui.horizontal_wrapped(|ui|{
                ui.strong(crate::sprache::satz!("Ansicht {} von {}",index+1,bilder.len()));
                if ui.add_enabled(index>0,Button::new(t("Vorheriges Bild"))).clicked(){naechstes=index-1;}
                if ui.add_enabled(index+1<bilder.len(),Button::new(t("Nächstes Bild"))).clicked(){naechstes=index+1;}
                zu=ui.button(t("Schließen")).clicked();
            });
            if *neu{kopf.response.scroll_to_me(Some(Align::Min));}
            if zu{bildhinweis::schliessen(ui);return;}
            ComboBox::from_id_salt("passbild")
                .selected_text(bild.kennung())
                .width((ui.available_width()-12.).clamp(110.,500.))
                .truncate()
                .show_ui(ui,|ui|{
                    for (n,b) in bilder.iter().enumerate(){
                        let prefix=if r.marks.iter().any(|m|m.view==b.id()){"● "}else{""};
                        ui.selectable_value(&mut naechstes,n,format!("{prefix}{}",b.kennung()));
                    }
                });
            if index!=naechstes{
                launch=Some(bilder[naechstes].laden(&s.paths,&g.key,j));
            }
            markieren(ui,root.with(("lupe",&g.key,j,bild.id())),tex,bild,r);
        });
    }
    if let Some(j) = del {
        s.refs.remove(j);
        bildhinweis::schliessen(ui);
        launch = None;
    }
    launch
}

#[cfg(test)]
pub(super) fn testgruppe() -> (Value, Vec<Value>, Value) {
    let mut cam = json!({});
    let mut bilder = Vec::new();
    let mut marken = Vec::new();
    for (i, x) in [-1., 0., 1.].into_iter().enumerate() {
        let view = format!("{i}.jpg");
        let summe = sha(&view);
        let point = [320. - 100. * x, 240.];
        cam[i.to_string()] = json!({"view":view,"sha":summe,"center":[x,0.,0.],
            "camera":"SIMPLE_RADIAL","parameters":[500.,320.,240.,0.],
            "worldToCamera":[[1.,0.,0.,-x],[0.,1.,0.,0.],[0.,0.,1.,0.]]});
        bilder.push(
            json!({"file":view,"sha":summe,"observations":[{"view":view,"viewSize":[640,480]}]}),
        );
        marken.push(json!({"view":view,"sha":summe,"xy":point}));
    }
    let g = json!({"key":"punkt","metric":false,"cameras":cam,"size":30,"sample":[]});
    let winkel = 2. * (1.0_f64 / 5.).atan().to_degrees();
    let bericht = json!({"matrix":[[1.,0.,0.,0.],[0.,1.,0.,0.],[0.,0.,1.,0.],[0.,0.,0.,1.]],
        "errors":[{"group":0,"index":null,"label":"T23","marks":marken,"check":true,
        "triangulation":{"angleDeg":winkel,"maxPx":0.,"errorsPx":[0.,0.,0.],"limitPx":3.},
        "source":[0.,0.,5.],"alignedM":[0.,0.,5.],"target":[0.,0.,5.],"delta":[0.,0.,0.],"residual":0.}]});
    (g, bilder, bericht)
}

#[test]
fn bildpunkt_im_messbericht() {
    let (g, bilder, bericht) = testgruppe();
    pruefen(&bericht, &g, &bilder).unwrap();
    let mut b = bericht.clone();
    b["errors"][0]["marks"][0]["xy"][0] = json!(415.);
    assert!(pruefen(&b, &g, &bilder).is_err());
    let mut b = bericht.clone();
    b["errors"][0]["source"][2] = json!(5.2);
    assert!(pruefen(&b, &g, &bilder).is_err());
    b = bericht.clone();
    b["errors"][0]["triangulation"]["angleDeg"] = json!(30.);
    assert!(pruefen(&b, &g, &bilder).is_err());
    b = bericht.clone();
    b["errors"][0]["marks"][0]["pts"] = json!(0);
    assert!(pruefen(&b, &g, &bilder).is_err());
    let r: RefPoint = serde_json::from_value(bericht["errors"][0].clone()).unwrap();
    assert!(r.index.is_none());
    assert_eq!(r.marks.len(), 3);
    let mut alt = bericht["errors"][0].clone();
    alt.as_object_mut().unwrap().remove("marks");
    alt["index"] = json!(12);
    let r: RefPoint = serde_json::from_value(alt).unwrap();
    assert_eq!(r.index, Some(12));
    assert!(serde_json::to_value(r).unwrap().get("marks").is_none());
    assert!(messung::report(&bericht, 0.01).contains("0.00 px / 3 px"));
}

#[test]
fn marke_auf_dem_bild_setzen_und_korrigieren() {
    let (gruppe, bilder, _) = testgruppe();
    let views = ansichten(&gruppe["cameras"], &bilder);
    let ctx = Context::default();
    let id = Id::new("markieren");
    let tex = ctx.load_texture(
        "kontrolle",
        ColorImage::new([640, 480], Color32::DARK_GRAY),
        TextureOptions::default(),
    );
    let mut r = RefPoint::default();
    let frame = |r: &mut RefPoint, events: Vec<Event>| {
        let mut rect = Rect::NOTHING;
        let _ = ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(720., 620.))),
                events,
                ..Default::default()
            },
            |c| {
                CentralPanel::default().show(c, |ui| {
                    markieren(ui, id, &tex, &views[1], r);
                    rect = ui.data(|d| d.get_temp::<Rect>(id.with("bild"))).unwrap();
                });
            },
        );
        rect
    };
    let click = |r: &mut RefPoint, f: f32, button: PointerButton| {
        let rect = frame(r, Vec::new());
        let pos = rect.lerp_inside(vec2(f, 0.5));
        for pressed in [true, false] {
            frame(
                r,
                vec![
                    Event::PointerMoved(pos),
                    Event::PointerButton {
                        pos,
                        button,
                        pressed,
                        modifiers: Modifiers::NONE,
                    },
                ],
            );
        }
    };
    click(&mut r, 0.5, PointerButton::Primary);
    assert_eq!(r.marks.len(), 1);
    assert!((r.marks[0].xy[0] - 320.).abs() < 0.1);
    click(&mut r, 0.5, PointerButton::Secondary);
    assert_eq!(ctx.data(|d| d.get_temp::<Lupe>(id)).unwrap().zoom, 4.);
    click(&mut r, 0.75, PointerButton::Primary);
    assert_eq!(r.marks.len(), 1);
    assert!((r.marks[0].xy[0] - 360.).abs() < 0.1);
    assert!((r.marks[0].xy[1] - 240.).abs() < 0.1);
    assert_eq!(r.marks[0].sha, bilder[1]["sha"].as_str().unwrap());
}
