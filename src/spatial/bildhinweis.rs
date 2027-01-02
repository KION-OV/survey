//! Ein verworfenes Bild bleibt auffindbar, liefert aber keine Geometrie.
//! Die Zeit bezieht sich wie im Originalvergleich auf den ersten Videoframe.
use super::*;
use crate::{
    design::WARNUNG,
    sprache::{aktiv, durch, t, Sprache},
};

pub(super) struct Hinweis<'a> {
    datei: &'a str,
    pub(super) sekunden: Option<f64>,
    pub(super) grund: &'a str,
    pub(super) quelle: usize,
    bild: Option<usize>,
}
impl Hinweis<'_> {
    pub(super) fn text(&self, sprache: Sprache) -> String {
        let text = durch(
            match self.grund {
                "Unscharf" => "Unscharf. Kamera ruhig halten und erneut aufnehmen.",
                "Standbild" => "Standbild. Seitlich versetzt aufnehmen.",
                x => x,
            },
            sprache,
        );
        if let Some(t) = self.sekunden {
            format!("{} · {t:.3} s · {text}", self.datei)
        } else {
            format!("{} · {text}", self.datei)
        }
    }

    fn zeile(&self, ui: &mut Ui, s: &Survey) -> Option<Value> {
        ui.horizontal_wrapped(|ui| {
            ui.colored_label(WARNUNG, self.text(aktiv()));
            let bild = self.bild?;
            ui.button(t("Original ansehen")).clicked().then(||json!({
                "action":"frame","paths":s.paths,"file":s.capture.files[self.quelle],"frame":bild
            }))
        })
        .inner
    }
}

pub(super) fn liste(files: &[Value]) -> impl Iterator<Item = Hinweis<'_>> {
    files.iter().enumerate().flat_map(|(quelle, f)| {
        let datei = f["file"].as_str().unwrap_or("–");
        let leer = f["review"].as_str().map(|grund| Hinweis {
            datei,
            sekunden: None,
            grund,
            quelle,
            bild: None,
        });
        let bilder = f["observations"]
            .as_array()
            .into_iter()
            .flatten()
            .enumerate()
            .filter_map(move |(n, o)| {
                Some(Hinweis {
                    datei,
                    sekunden: o["seconds"].as_f64(),
                    grund: o["reason"].as_str()?,
                    quelle,
                    bild: Some(n),
                })
            });
        leer.into_iter().chain(bilder)
    })
}

pub(super) fn zeigen(ui: &mut Ui, s: &Survey) -> Option<Value> {
    let files = &s.capture.files;
    let mut zeilen = liste(files);
    let erste = zeilen.next()?;
    let n = 1 + zeilen.count();
    let mut req = erste.zeile(ui, s);
    if n == 1 {
        return req;
    }
    let key = ui.id().with(("bildhinweise", n, files[0]["sha"].as_str()));
    CollapsingHeader::new(crate::sprache::satz!("Ohne Bildgeometrie · {n} Hinweise"))
        .id_salt(key)
        .show(ui,|ui|{
            ui.label(t("Diese Bilder liefern keine 3D-Punkte. Andere Gruppen haben eigene Passpunkte und Kontrollen."));
            let page=key.with("seite");
            let mut start=ui.data(|d| d.get_temp::<usize>(page)).unwrap_or(1);
            let stop=(start+12).min(n);
            for h in liste(files).skip(start).take(12){
                if let Some(v)=h.zeile(ui,s){req=Some(v);}
            }
            if n>13{
                ui.horizontal_wrapped(|ui|{
                    ui.label(crate::sprache::satz!("Hinweise bis {} von {}",stop,n));
                    if start>1 && ui.button(t("Erste Hinweise")).clicked(){start=1;}
                    if stop<n && ui.button(t("Weitere Hinweise")).clicked(){start=stop;}
                });
                ui.data_mut(|d|d.insert_temp(page,start));
            }
        });
    req
}

// In einer Aufnahme können mehrere Videobilder dieselbe Dateiprüfsumme haben.
// Erst Projektstand, Kameragruppe, Bild, Zeitpunkt und Linien gemeinsam auflösen.
pub(super) fn kontur(ui: &Ui, kontur: &Value, seite: usize, bild: &Value) {
    let mut ziel = bild.clone();
    ziel["key"] = kontur["key"].clone();
    ziel["side"] = json!(seite);
    ui.data_mut(|d| d.insert_temp(id().with("kante"), ziel));
    ui.ctx().request_repaint();
}

pub(super) fn kante_lesen(ui: &Ui, s: &Survey) -> Option<Resultat<Value>> {
    ui.data_mut(|d| d.remove_temp::<Value>(id().with("kante")))
        .map(|ziel| kantenauftrag(s, &ziel))
}

fn kantenauftrag(s: &Survey, ziel: &Value) -> Resultat<Value> {
    let falsch = "Bildkante gehört zu einer anderen Aufnahme.";
    let key = ziel["key"].as_str().ok_or(falsch)?;
    let bauen = |dateien: &[Value],
                 pfade: &[PathBuf],
                 cameras: &Value,
                 lauf: Option<&str>|
     -> Resultat<Value> {
        s.mobil.verify_files(dateien)?;
        let rec = dateien
            .iter()
            .find(|f| f["sha"] == ziel["sha"])
            .ok_or(falsch)?;
        let frame = rec["observations"]
            .as_array()
            .and_then(|list| {
                list.iter()
                    .position(|v| v["view"] == ziel["view"] && v["pts"] == ziel["pts"])
            })
            .ok_or(falsch)?;
        let kamera = cameras
            .as_object()
            .and_then(|obj| {
                obj.values()
                    .find(|c| c["view"] == ziel["view"] && c["sha"] == ziel["sha"])
            })
            .ok_or(falsch)?;
        let mut abschnitte = vec![];
        for n in ziel["lines"]
            .as_array()
            .filter(|v| !v.is_empty() && v.len() <= 48)
            .ok_or(falsch)?
        {
            let i = n.as_u64().filter(|v| *v < 48).ok_or(falsch)? as usize;
            abschnitte.push(kamera["imageEdges"].get(i).ok_or(falsch)?);
        }
        let edge = json!({"side":ziel["side"],"view":ziel["view"],"sha":ziel["sha"],"pts":ziel["pts"],"segments":abschnitte,"key":key,"run":lauf});
        Ok(json!({"action":"frame","paths":pfade,"file":rec,"frame":frame,"edge":edge}))
    };
    if s.consent {
        if let Some(g) = s.capture.groups.iter().find(|g| g.key == key) {
            return bauen(
                &s.capture.files,
                &s.paths,
                g.info.get("cameras").ok_or(falsch)?,
                None,
            );
        }
    }
    for (id, r) in &s.runs {
        if let Some(g) = r.groups.iter().find(|g| g["key"] == key) {
            if r.consent && sha(r) == *id {
                return bauen(&r.files, &r.paths, &g["cameras"], Some(id));
            }
        }
    }
    Err(falsch.into())
}

fn dateien<'a>(s: &'a Survey, data: &Value) -> Option<&'a [Value]> {
    if let Some(id) = data["edgeRun"].as_str() {
        let run = s.runs.get(id)?;
        if run.consent
            && run.groups.iter().any(|g| g["key"] == data["key"])
            && s.mobil.verify_files(&run.files).is_ok()
        {
            return Some(&run.files);
        }
        return None;
    }
    if data["side"].is_number() && !s.capture.groups.iter().any(|g| g.key == data["key"]) {
        return None;
    }
    s.consent.then_some(&s.capture.files)
}

// Höchstens eine Textur im Arbeitsspeicher. Keine Originalbilder im Fachprojekt.
#[derive(Clone)]
struct Ansicht {
    root: Id,
    daten: Arc<Value>,
    bild: Option<TextureHandle>,
}
fn id() -> Id {
    Id::new("lokalermesspunkt.quellbild")
}
pub(super) fn schliessen(ui: &Ui) {
    ui.data_mut(|d| {
        d.remove::<Ansicht>(id());
        d.remove::<bool>(id().with("neu"));
    });
}
pub(super) fn oeffnen(ui: &mut Ui, root: Id, mut daten: Value) -> Resultat<()> {
    if daten["metadataOnly"] == true {
        return Err("Quelle fehlt".into());
    }
    let bild = if let Some(x) = daten.as_object_mut().and_then(|o| o.remove("image")) {
        let jpg = x.as_str().ok_or("Bildvorschau fehlt.")?;
        let tex = Pilot::texture(ui, jpg).ok_or("Bildvorschau fehlt.")?;
        ui.data_mut(|d| d.remove::<TextureHandle>(Id::new(("preview", jpg))));
        Some(tex)
    } else {
        None
    };
    ui.data_mut(|d| {
        d.insert_temp(
            id(),
            Ansicht {
                root,
                daten: Arc::new(daten),
                bild,
            },
        );
        d.insert_temp(id().with("neu"), true);
    });
    Ok(())
}

fn bezug<'a>(s: &'a Survey, data: &Value) -> Option<Option<(&'a Group, usize)>> {
    if !data["source"].is_string()
        || !dateien(s, data)?.iter().any(|f| {
            f["sha"] == data["source"] && (data["file"].is_null() || f["file"] == data["file"])
        })
    {
        return None;
    }
    if data["index"].is_null() {
        return Some(None);
    }
    let i = usize::try_from(data["index"].as_u64()?).ok()?;
    let g = s
        .refs
        .iter()
        .filter(|r| r.index == Some(i))
        .filter_map(|r| s.capture.groups.get(r.group))
        .find(|g| g.key == data["key"] && i < g.size)?;
    Some(Some((g, i)))
}

pub(super) fn vorschau(ui: &mut Ui, root: Id, s: &Survey) -> Option<Value> {
    let a = ui.data(|d| d.get_temp::<Ansicht>(id()))?;
    let data = &*a.daten;
    if !data["marking"].is_null() {
        let marker = &data["marking"];
        if !s.consent
            || a.root != root
            || !marker["row"]
                .as_u64()
                .and_then(|i| s.refs.get(i as usize))
                .filter(|r| r.index.is_none())
                .and_then(|r| s.capture.groups.get(r.group))
                .is_some_and(|g| g.key == marker["key"])
        {
            schliessen(ui);
        }
        return None;
    }
    let Some(punkt) = bezug(s, data).filter(|_| a.root == root) else {
        schliessen(ui);
        return None;
    };
    let neu = ui
        .data_mut(|d| d.remove_temp::<bool>(id().with("neu")))
        .unwrap_or(false);
    let datei = dateien(s, data)?
        .iter()
        .find(|f| f["sha"] == data["source"])?;
    let mut req = None;
    let mut zu = false;
    let zeile=ui.horizontal_wrapped(|ui|{
        ui.strong(datei["file"].as_str().unwrap_or("–"));
        if let Some(sec)=data["seconds"].as_f64(){
            ui.monospace(format!("{sec:.3} s · PTS {} × {}",data["pts"],data["timeBase"].as_str().unwrap_or("–")));
        }
        if let Some(n)=data["side"].as_u64().filter(|n|*n<4){
            ui.strong(t(fusion::RAND[n as usize]));
            ui.small(t("Bildkante im Original nachgewiesen. Bauteil und Maße vor Ort prüfen."));
        }
        if let Some((g,i))=punkt{
            ui.strong(crate::sprache::satz!("Messpunkt #{i}"));
            if let (Some(k),Some(pixel))=(data["viewIndex"].as_u64(),data["pixels"].as_array()){
                let n=pixel.len();
                let k=k as usize;
                ui.label(crate::sprache::satz!("Ansicht {} von {n}",k+1));
                for (j,text) in [(k.checked_sub(1),"Vorheriges Bild"),((k+1<n).then_some(k+1),"Nächstes Bild")]{
                    if let Some(j)=j{
                        if ui.button(t(text)).clicked(){
                            req=Some(json!({"action":"observe","group":g,"point":i,"files":s.capture.files,"paths":s.paths,"viewIndex":j}));
                        }
                    }
                }
            }
        }
        zu=ui.button(t("Schließen")).clicked();
    });
    if neu {
        zeile.response.scroll_to_me(Some(Align::Min));
    }
    if zu {
        schliessen(ui);
        return None;
    }
    ui.small(t("Original mit Quelle abgeglichen."));
    if let Some(tex) = a.bild {
        if let Some(reason) = data["reason"].as_str() {
            ui.colored_label(WARNUNG, t(reason));
        }
        ui.image((
            tex.id(),
            tex.size_vec2() * (ui.available_width() / tex.size_vec2().x).min(1.),
        ));
    } else if let Some(xyz) = data["original"].as_array() {
        if let Some(i) = data["fileIndex"].as_u64() {
            ui.label(crate::sprache::satz!("Punkt in der Datei #{i}"));
        }
        ui.monospace(
            xyz.iter()
                .zip(["X", "Y", "Z"])
                .map(|(x, a)| format!("{a} {x}"))
                .collect::<Vec<_>>()
                .join("   "),
        );
    }
    req
}

pub(super) fn markierung(ui: &Ui, root: Id) -> Option<(Arc<Value>, TextureHandle, bool)> {
    let ansicht = ui.data(|d| d.get_temp::<Ansicht>(id()))?;
    if ansicht.root != root || !ansicht.daten["marking"].is_object() {
        return None;
    }
    let neu = ui
        .data_mut(|d| d.remove_temp::<bool>(id().with("neu")))
        .unwrap_or_default();
    Some((ansicht.daten, ansicht.bild?, neu))
}
