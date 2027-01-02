//! Nicht eingepasste, einzelne Station. Diese Vorschau bleibt im Fensterzustand.
//! Es gibt keinen Registrierungsbericht und keinen Weg zum PLAN-Export.
use super::*;
use crate::{
    design::WARNUNG,
    sprache::{satz, t},
};

#[derive(Deserialize)]
struct Vorschau {
    key: String,
    source: String,
    station: usize,
    used: usize,
    size: usize,
    resolution: f64,
    grid: Option<f64>,
    frame: String,
    passed: bool,
    preview: Vec<[f64; 4]>,
    items: Vec<Detection>,
    inclines: usize,
}

struct Ansicht {
    root: Id,
    daten: Vorschau,
    teile: Vec<Item>,
}

fn id() -> Id {
    Id::new("lokale-Station")
}

impl Detection {
    pub(super) fn als_vorschau(&self) -> Item {
        Item {
            kind: self.kind.clone(),
            geom: self.geom,
            source: self.clone(),
            proof: review::Proof {
                unresolved: self.quality["unresolved"]
                    .as_array()
                    .cloned()
                    .unwrap_or_default(),
                ..Default::default()
            },
            holes: self
                .holes
                .iter()
                .map(|rect| Hole {
                    rect: *rect,
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        }
    }
}

fn passt(d: &Vorschau, s: &Survey, g: &Group) -> bool {
    s.consent
        && d.frame == "station"
        && !d.passed
        && g.metric
        && d.key == g.key
        && g.info.get("source").and_then(Value::as_str) == Some(d.source.as_str())
        && g.info.get("station").and_then(Value::as_u64) == Some(d.station as u64)
        && d.size == g.size
        && d.used <= d.size
        && d.used > 0
        && d.resolution == s.resolution
        && (0.001..=0.15).contains(&d.resolution)
}

pub(super) fn ausblenden(ui: &Ui) {
    ui.data_mut(|d| {
        d.remove::<Arc<Ansicht>>(id());
    });
}

pub(super) fn oeffnen(ui: &Ui, root: Id, s: &Survey, data: Value) -> Resultat<()> {
    let daten: Vorschau = serde_json::from_value(data).map_err(|e| e.to_string())?;
    // Identische Messpunkte können in verschiedenen Dateien vorliegen.
    // Trotzdem gilt der Prüfwert genau der ausgewählten Originaldatei.
    let gruppe = ui
        .data(|d| d.get_temp::<usize>(root.with("group")))
        .ok_or("Scan und Quelle passen nicht zusammen.")?;
    if !s
        .capture
        .groups
        .get(gruppe)
        .is_some_and(|g| passt(&daten, s, g))
        || !s.capture.files.iter().any(|r| r["sha"] == daten.source)
        || daten.preview.is_empty()
        || daten
            .preview
            .iter()
            .any(|[row, _, _, _]| *row < 0. || row.fract() != 0. || *row >= daten.size as f64)
        || daten.items.iter().any(|i| {
            !i.holes.is_empty() || i.quality["local"] != true || !i.quality["controlMaxM"].is_null()
        })
    {
        return Err("Scan und Quelle passen nicht zusammen.".into());
    }
    let teile = daten.items.iter().map(Detection::als_vorschau).collect();
    ui.data_mut(|d| d.insert_temp(id(), Arc::new(Ansicht { root, daten, teile })));
    Ok(())
}

pub(super) fn zeigen(
    ui: &mut Ui,
    root: Id,
    s: &Survey,
    g: &Group,
    bilder: &mut Messbilder,
) -> Option<Value> {
    if !s.consent || !g.metric {
        return None;
    }
    if g.info.contains_key("planes") || g.info.contains_key("tracks") {
        return None;
    }
    let quelle = g.info.get("source")?;
    let datei = s.capture.files.iter().find(|f| f["sha"] == *quelle)?;
    g.info.get("station")?.as_u64()?;
    let mut laden = false;
    ui.horizontal_wrapped(|ui| {
        laden = ui
            .add_enabled(
                (0.001..=0.15).contains(&s.resolution),
                Button::new(t("Station vor dem Einpassen ansehen")),
            )
            .clicked();
        ui.small(t(
            "Für die Vorschau die Ebenentoleranz in Metern angeben. Z muss nach oben zeigen.",
        ));
    });
    if laden {
        return Some(
            json!({"action":"local_scan","paths":s.paths,"group":g,"file":datei,"resolution":s.resolution}),
        );
    }
    let a = ui.data(|d| d.get_temp::<Arc<Ansicht>>(id()))?;
    let v = &a.daten;
    if a.root != root || !passt(v, s, g) {
        ausblenden(ui);
        return None;
    }
    let mut zu = false;
    ui.push_id((id(),&v.source,v.station), |ui| ui.group(|ui|{
        ui.colored_label(WARNUNG,t("Lokale Scanvorschau · Lage und Kontrollmaße offen. Übernahme gesperrt."));
        ui.strong(datei["file"].as_str().unwrap_or_default());
        ui.label(satz!("Station {} · {} von {} Originalpunkten · {} Flächen · {} geneigte Bereiche",
            v.station+1,v.used,v.size,v.items.len(),v.inclines));
        if let Some(size)=v.grid{
            ui.small(satz!("Stichprobe mit räumlicher Ergänzung · Raster {:.1} mm. Die Einpassung verwendet die Originale.",size*1000.));
        }
        let key=id().with((&v.key,v.resolution.to_bits()));
        let mut auswahl=ui.data(|d|d.get_temp::<usize>(key)).filter(|n|*n<a.teile.len());
        let mark=bilder.station.lokal(ui,&v.source,&v.key,&v.preview,&a.teile,auswahl);
        let karte=raum::zeige(ui,&a.teile.iter().collect::<Vec<_>>(),v.resolution,v.resolution,None);
        if let Some(n)=mark.or(karte){
            auswahl=Some(n);
            ui.data_mut(|d|d.insert_temp(key,n));
        }
        if let Some((n,i))=auswahl.and_then(|n|v.items.get(n).map(|p|(n,p))){
            ui.strong(bezeichnung(i));
            ui.label(satz!("Fläche {} · {:.3} × {:.3} m · Streuung P95 {:.1} mm",n+1,i.geom[4],i.geom[5],1000.*i.error));
            for gap in i.quality["unresolved"].as_array().into_iter().flatten(){
                if let Some(text)=gap["retake"]["action"].as_str(){ui.label(crate::sprache::meldung(text));}
            }
        }
        ui.small(t("Nur die gemessene Seite ist sichtbar. Passpunkte und unabhängige Kontrollpunkte getrennt bestimmen."));
        zu=ui.button(t("Vorschau schließen")).clicked();
    }));
    if zu {
        ausblenden(ui);
    }
    None
}

// Große Messläufe bleiben als Vorschau erhalten. Nur die ausdrücklich gewählten
// Flächen werden Entwürfe. Der Lauf bindet ihre Kennungen an die Originalbelege.
impl Survey {
    fn ueberlappt(&self, d: &Detection) -> bool {
        let [x, y, z, angle, w, h, _] = d.geom;
        let (sn, cs) = angle.to_radians().sin_cos();
        // Die zweite Seite einer Wand darf eine eigene gemessene Fläche sein.
        // Für dieselbe Seite ist die gezielte Nachmessung der sichere Weg.
        let tol = self.resolution.clamp(0.002, 0.05);
        self.items
            .iter()
            .filter(|i| i.level == self.level && i.kind == d.kind && i.old_base.is_none())
            .any(|i| {
                if i.source == *d {
                    return true;
                }
                let [a, b, c, dir, width, height, _] = i.source.geom;
                let da = (dir - angle).to_radians();
                if da.sin().abs() > 0.035 {
                    return false;
                }
                let u = (a - x) * cs + (b - y) * sn;
                let end = u + width * da.cos();
                let along = end.max(u).min(w) - end.min(u).max(0.);
                if along < 0.7 * width.min(w) {
                    return false;
                }
                let v = (b - y) * cs - (a - x) * sn;
                if d.kind == "Wand" {
                    let mid = (end.max(u).min(w) + end.min(u).max(0.)) * 0.5;
                    (v + (mid - u) * da.tan()).abs() <= tol
                        && (z + h).min(c + height) - z.max(c) >= 0.6 * h.min(height)
                } else {
                    let far = v + height * da.cos();
                    (c - z).abs() <= tol
                        && far.max(v).min(h) - far.min(v).max(0.) >= 0.7 * height.min(h)
                }
            })
    }
    pub(super) fn auswahl_bereit(&self) -> bool {
        if !self.follow.is_empty() {
            return true;
        }
        let Some(wahl) = &self.fit.auswahl else {
            return true;
        };
        !wahl.is_empty()
            && !self.fit.registration.is_empty()
            && wahl
                .iter()
                .all(|n| self.fit.items.get(*n).is_some_and(|d| !self.ueberlappt(d)))
    }
    pub(super) fn teil_laden(&mut self, mut lauf: Run) -> bool {
        if !self.follow.is_empty() {
            return false;
        }
        let Some(wahl) = self.fit.auswahl.as_ref() else {
            return false;
        };
        if !self.auswahl_bereit() {
            return true;
        }
        let (mut geladen, mut offen) = (Vec::new(), Vec::new());
        for (n, item) in std::mem::take(&mut self.fit.items).into_iter().enumerate() {
            if wahl.contains(&n) {
                geladen.push(item);
            } else {
                offen.push(item);
            }
        }
        let hashes = geladen.iter().map(sha).collect::<Vec<_>>();
        lauf.registration[0]["selectedSurfaces"] = json!(hashes);
        self.fit.items = geladen;
        self.commit_run(lauf);
        self.fit.items = offen;
        self.fit.auswahl = Some(BTreeSet::new());
        true
    }
    pub(super) fn auswahl_ui(&mut self, ui: &mut Ui, root: Id) {
        if !self.follow.is_empty() || !self.fit.passed || self.fit.items.is_empty() {
            return;
        }
        if self.fit.auswahl.is_none() {
            if ui.button(t("Flächen einzeln auswählen")).clicked() {
                self.fit.auswahl = Some(BTreeSet::new());
            }
            return;
        }
        let offen = self
            .fit
            .items
            .iter()
            .map(|d| !self.ueberlappt(d))
            .collect::<Vec<_>>();
        let wahl = self.fit.auswahl.as_mut().unwrap();
        let anzahl = self.fit.items.len();
        let ziel = root.with("inspect");
        ui.group(|ui|{
            ui.strong(satz!("{} von {anzahl} Flächen für den Entwurf ausgewählt",wahl.len()));
            ui.small(t("Kleine Teilflächen können zu Möbeln gehören. Sichtbare Seite, Raum und Abmessungen vor der Auswahl prüfen."));
            ui.horizontal_wrapped(|ui|{
                if ui.button(t("Wandflächen ohne kleine Abschnitte")).clicked(){
                    *wahl=self.fit.items.iter().enumerate().filter(|(k,d)|offen[*k]&&d.kind=="Wand"&&d.quality["patch"]["limited"]!=true).map(|(k,_)|k).collect();
                }
                if ui.button(t("Auswahl leeren")).clicked(){wahl.clear();}
                if let Some(n)=ui.data(|d|d.get_temp::<usize>(ziel)).filter(|n|*n<anzahl){
                    let mut checked=wahl.contains(&n);
                    if ui.add_enabled(offen[n]||checked,Checkbox::new(&mut checked,satz!("Markierte Fläche {}",n+1))).changed(){
                        if checked {wahl.insert(n);}else{wahl.remove(&n);}
                    }
                }
            });
            ScrollArea::vertical().id_salt("flächenauswahl").max_height(190.).show_rows(ui,ui.spacing().interact_size.y,anzahl,|ui,range|{
                for n in range{
                    let d=&self.fit.items[n];
                    ui.horizontal(|ui|{
                        let mut checked=wahl.contains(&n);
                        if ui.add_enabled(offen[n]||checked,Checkbox::without_text(&mut checked)).changed(){
                            if checked{wahl.insert(n);}else{wahl.remove(&n);}
                        }
                        let art=bezeichnung(d);
                        let text=format!("{} · {art} · {:.2} × {:.2} m",n+1,d.geom[4],d.geom[5]);
                        let aktiv=ui.data(|d|d.get_temp::<usize>(ziel))==Some(n);
                        if ui.selectable_label(aktiv,text).clicked(){ui.data_mut(|d|d.insert_temp(ziel,n));}
                    });
                }
            });
            if offen.contains(&false){
                ui.colored_label(WARNUNG,t("Eine Messfläche überlagert einen vorhandenen Entwurf. Das Bauteil auswählen und gezielt nachmessen."));
            }
        });
    }
}
pub(super) fn bezeichnung(d: &Detection) -> &str {
    if d.quality["patch"]["limited"] == true {
        t(if d.kind == "Wand" {
            "Senkrechte Teilfläche"
        } else {
            "Waagerechte Teilfläche"
        })
    } else if d.quality["patch"].is_object() {
        t(if d.kind == "Wand" {
            "Wandfläche"
        } else {
            "Waagerechte Fläche"
        })
    } else {
        t(&d.kind)
    }
}

// Dieselben Dateireferenzen können nacheinander zwei verschiedene Entwürfe
// liefern. Eine zweite Auswahl darf den ersten Entwurf nicht zurücksetzen.
#[test]
fn stationsauswahl_ist_getrennt_von_einpassung_und_freigabe() {
    let sensor = Group {
        metric: true,
        key: "K".into(),
        size: 30,
        info: BTreeMap::from([
            ("source".into(), json!("bild")),
            ("station".into(), json!(0)),
        ]),
        ..Default::default()
    };
    let sicht = Vorschau {
        key: "K".into(),
        source: "bild".into(),
        station: 0,
        size: 30,
        used: 30,
        frame: "station".into(),
        grid: None,
        passed: false,
        preview: vec![],
        items: vec![],
        resolution: 0.02,
        inclines: 0,
    };
    let mut s = Survey {
        consent: true,
        witness: "Feldbuch".into(),
        area: "Flur".into(),
        level: "EG".into(),
        resolution: 0.02,
        limit: 0.03,
        ..Default::default()
    };
    s.capture.groups.push(sensor.clone());
    s.capture.files.push(json!({"sha":"bild","file":"a.xyz"}));
    assert!(passt(&sicht, &s, &sensor));
    assert!(!s.ready());
    s.resolution = 0.01;
    assert!(!passt(&sicht, &s, &sensor));
    s.resolution = 0.02;
    let mut erste = Detection {
        kind: "Wand".into(),
        geom: [0., 0., 0., 0., 2., 2.8, 0.],
        quality: json!({"patch":{"limited":false}}),
        ..Default::default()
    };
    let mut zweite = erste.clone();
    zweite.geom[1] = 0.13;
    let mut dritte = erste.clone();
    dritte.geom[0] = 4.;
    let messpunkte = [[0., 0., 0.], [2., 0., 0.], [0., 0., 2.], [1., 0., 1.]];
    let errors = messpunkte
        .iter()
        .enumerate()
        .map(|(i, pt)| {
            json!({
                "group":0,"index":i,"label":format!("M{i}"),"check":i==3,"target":pt,
                "source":pt,"alignedM":pt,"delta":[0.,0.,0.],"residual":0.
            })
        })
        .collect::<Vec<_>>();
    let bericht = json!({"passed":true,"items":[erste,zweite,dritte],"preview":[[0.,0.,0.,0.]],
        "registration":[{"errors":errors,"distances":[],"matrix":[[1.,0.,0.,0.],[0.,1.,0.,0.],[0.,0.,1.,0.],[0.,0.,0.,1.]]}]});
    let mut unvollstaendig = bericht.clone();
    unvollstaendig["registration"][0]["errors"]
        .as_array_mut()
        .unwrap()
        .pop();
    assert!(s
        .receive(json!({"action":"fit","value":unvollstaendig}))
        .is_err());
    assert!(!s.fit.passed);
    s.receive(json!({"action":"fit","value":bericht})).unwrap();
    assert!(!s.ready());
    s.fit.auswahl.as_mut().unwrap().insert(1);
    assert!(s.ready());
    s.apply();
    assert_eq!(s.items.len(), 1);
    assert_eq!(s.fit.items.len(), 2);
    assert_eq!(s.items[0].geom, zweite.geom);
    assert!(!s.ready() && !s.items[0].accepted);
    let id = s.items[0].id.clone();
    s.items[0].note = "Messprotokoll".to_owned();
    let alt = s.items[0].clone();
    let bytes = serde_json::to_vec(&s).unwrap();
    let mut s: Survey = serde_json::from_slice(&bytes).unwrap();
    s.fit.auswahl.as_mut().unwrap().insert(0);
    s.apply();
    assert_eq!(s.items.len(), 2);
    assert_eq!(s.items[0], alt);
    assert_eq!(s.items[1].geom, erste.geom);
    assert_ne!(s.items[1].run, s.items[0].run);
    assert_eq!(
        s.runs[&s.items[1].run].registration[0]["selectedSurfaces"][0],
        sha(&erste)
    );
    s.receive(json!({"action":"fit","value":bericht})).unwrap();
    s.fit.auswahl.as_mut().unwrap().insert(0);
    assert!(!s.ready());
    s.apply();
    assert_eq!(s.items.len(), 2);
    let neu = s.items[1].run.clone();
    s.retract(&neu);
    assert_eq!(s.items.len(), 1);
    assert_eq!(s.items[0].id, id);
    assert_eq!(s.items[0], alt);
    erste.geom[1] = 0.131;
    assert!(s.ueberlappt(&erste));
}
