use super::*;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::io::{Cursor, Write};
use std::path::Path;

fn schreib(p: &Path, daten: &[u8]) -> Result<(), String> {
    let mut f = std::fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(p)
        .map_err(|e| format!("{} · {e}", p.display()))?;
    f.write_all(daten)
        .and_then(|_| f.sync_all())
        .map_err(|e| e.to_string())
}
pub(crate) fn speichern(
    m: &Modell,
    ausgabe: &Path,
    b: &Blatt,
    objekt: bool,
) -> Result<String, String> {
    m.pruefen()?;
    if m.ebenen.iter().any(|e| e.z.is_none()) {
        return Err("3D-Ausgabe · Geschosshöhen prüfen.".into());
    }
    let extension = if objekt { "glb" } else { "png" };
    if !ausgabe
        .extension()
        .is_some_and(|s| s.eq_ignore_ascii_case(extension))
    {
        return Err(format!("Zieldatei mit der Endung .{extension} wählen."));
    }
    let (sin, cos) = b.drehung.sin_cos();
    let (e, blick) = b.blick.sin_cos();
    let mut s = Szene::kamera(sin, cos, e, blick);
    let mut blatt = Blatt::default();
    blatt.ebene = b.ebene;
    let (einzeln, ohne_dach, schnitt, roh, keller) = b.modusschalter();
    s.keller = keller || b.sonne();
    s.ohne_wandannahmen = b.sonne() && b.studie(m).ohne_wandannahmen;
    s.roh = roh;
    s.geometrie(m, &blatt, einzeln, ohne_dach, schnitt);
    if b.sonne() {
        schatten::vorbereiten(m, &mut s, &b.studie(m), b.freistellen())?;
        if b.ganzes_umfeld() {
            s.umfeld_einpassen();
        }
    } else if !objekt {
        s.perspektive(b.bildwinkel());
    }
    if s.dreiecke.is_empty() {
        return Err("Keine sichtbaren Körper.".into());
    }
    if s.dreiecke.len() > if b.sonne() { 480000 } else { 350000 } {
        return Err("3D-Ausgabe zu komplex. Wiederholungen überprüfen.".into());
    }
    if objekt {
        if m.einheit != "m" {
            return Err(
                "Das GLB-Format erwartet Meter. Eine belegte Referenzstrecke fehlt.".into(),
            );
        }
        schreib(ausgabe, &glb(m, &s)?)?;
    } else {
        // Vier Teilpixel in gedrehter Anordnung glätten gerade die schmalen
        // Stäbe und geneigten Kanten. Kein vierfacher Tiefenpuffer nötig.
        let mut sum = vec![[0u16; 3]; 2200 * 1600];
        for (u, v) in [(-3., -1.), (1., -3.), (3., 1.), (-1., 3.)] {
            let zoom = if b.sonne() { b.zoom } else { 1. };
            let (img, _) = sonnig::zeichnen([2200, 1600], &s, zoom, vec2(u, v) / 16., 2.);
            for (kanal, p) in sum.iter_mut().zip(img.pixels) {
                for (wert, n) in kanal.iter_mut().zip([p.r(), p.g(), p.b()]) {
                    *wert += n as u16;
                }
            }
        }
        let bytes = sum
            .into_iter()
            .flatten()
            .map(|wert| ((wert + 2) / 4) as u8)
            .collect::<Vec<_>>();
        let mut writer = Cursor::new(Vec::new());
        image::write_buffer_with_format(
            &mut writer,
            &bytes,
            2200,
            1600,
            image::ColorType::Rgb8,
            image::ImageFormat::Png,
        )
        .map_err(|e| e.to_string())?;
        schreib(ausgabe, &writer.into_inner())?;
    }
    Ok(format!(
        "{} · {} Dreiecke · {} offene Höhen",
        ausgabe.display(),
        s.dreiecke.len(),
        s.offen
    ))
}

pub(super) fn name(m: &Modell, id: usize) -> String {
    if id == DECKE {
        return "Platten, Treppen und Dach".into();
    }
    if id >= DETAIL {
        return m
            .ausbau
            .as_ref()
            .and_then(|a| a.details.get(id - DETAIL))
            .map_or("Ausbau".into(), |d| d.name.clone());
    }
    if id >= OEFFNUNG {
        let o = &m.waende[(id - OEFFNUNG) / 1024].oeffnungen[(id - OEFFNUNG) % 1024];
        return format!("{} · {}", o.id, o.art);
    }
    format!("{} · Wand", m.waende[id].id)
}
fn merkmale(m: &Modell, s: &Szene, id: usize) -> Value {
    if id == DECKE {
        return json!({"klasse":"Platten, Treppen und Dach"});
    }
    if id >= DETAIL {
        let detail = m.ausbau.as_ref().and_then(|a| a.details.get(id - DETAIL));
        return json!({"klasse":"Darstellungsdetail","index":id-DETAIL,
            "beweglicherSonnenschutz":detail.and_then(|d|d.sonnenschutz.as_ref()),
            "staffel":detail.map(|d|&d.staffel),"kopienStaffeln":detail.map(|d|&d.kopien_staffeln)});
    }
    if id >= OEFFNUNG {
        let w = &m.waende[(id - OEFFNUNG) / 1024];
        let o = &w.oeffnungen[(id - OEFFNUNG) % 1024];
        return json!({"kennung":o.id,"klasse":o.art,"wand":w.id,"ebene":w.ebene,"staffel":w.staffel,
            "weiterIn":o.weiter_in,"deckenanschlussOffen":!o.weiter_in.is_empty(),
            "wandfussM":m.wandfuss(w),"bruestungM":o.bruestung,"hoeheM":o.hoehe,"breiteM":o.breite,
            "darstellungsart":super::super::abgleich::darstellung(m,w,o),"offeneHinweise":o.offen.len()});
    }
    let w = &m.waende[id];
    json!({"kennung":w.id,"klasse":"Wand","ebene":w.ebene,"staffel":w.staffel,
        "sichtpruefung":m.luecke(&w.id).map(|v|v.status(m).text()),
        "wandfussM":m.wandfuss(w),"dickeM":w.dicke,"wandtiefeImModell":s.wandtiefen[id],"hoeheM":m.wandhoehe(w),"eingabehoeheM":w.hoehe.or(m.ebenen[w.ebene].hoehe),"wandfuge":m.wandfuge(w),"offeneHinweise":w.offen.len()})
}
fn glb(m: &Modell, s: &Szene) -> Result<Vec<u8>, String> {
    let mut gruppen = BTreeMap::<usize, BTreeMap<(u8, [u8; 3]), Vec<&Dreieck>>>::new();
    for d in &s.dreiecke {
        let c = d.roh;
        gruppen
            .entry(d.id)
            .or_default()
            .entry((d.material as u8, [c.r(), c.g(), c.b()]))
            .or_default()
            .push(d);
    }
    let mut materialien = BTreeMap::new();
    let (mut nodes, mut meshes, mut material, mut views, mut zugriffe) =
        (vec![], vec![], vec![], vec![], vec![]);
    let mut bytes = Vec::new();
    for (id, teile) in gruppen {
        let mut p: Vec<Value> = Vec::new();
        for ((art, farbe), tris) in teile {
            let mat=*materialien.entry((art,farbe)).or_insert_with(||{
                let [r,g,b]=farbe.map(|c|{let v=c as f32/255.; if v<0.04045{v/12.92}else{((v+0.055)/1.055).powf(2.4)}});
                let typ=match art{0=>"Putz",1=>"Glas",2=>"Holz",3=>"Metall",4=>"Dach",_=>"Stein"};
                let f=format!("{typ} #{:02x}{:02x}{:02x}",farbe[0],farbe[1],farbe[2]);
                let rough=match art{1=>0.18,3=>0.37,2=>0.60,_=>0.78};
                let metall=match art{3=>0.45,1=>0.33,_=>0.};
                material.push(json!({"name":f,"doubleSided":true,"pbrMetallicRoughness":{"baseColorFactor":[r,g,b,1.0],"roughnessFactor":rough,"metallicFactor":metall}}));
                material.len()-1
            });
            let mut min = [f32::INFINITY; 3];
            let mut max = [f32::NEG_INFINITY; 3];
            let start = bytes.len();
            for t in &tris {
                for [x, y, z] in t.welt {
                    for (k, v) in [x, z, y].into_iter().enumerate() {
                        min[k] = min[k].min(v);
                        max[k] = max[k].max(v);
                        bytes.extend_from_slice(&v.to_le_bytes());
                    }
                }
            }
            views.push(json!({"buffer":0,"byteOffset":start,"byteLength":bytes.len()-start,"target":34962}));
            zugriffe.push(json!({"bufferView":views.len()-1,"componentType":5126,"count":tris.len()*3,"type":"VEC3","min":min,"max":max}));
            p.push(json!({"attributes":{"POSITION":zugriffe.len()-1},"mode":4,"material":mat}));
        }
        let (n, extras) = if let Some(obj) = s.umfeld.bezeichnung(id) {
            (
                format!("Umgebung · {obj}"),
                json!({"klasse":"Umgebung","kennung":obj,"hinweis":s.umfeld.beschreibung(id),"stand":s.umfeld.aufnahme,"zuPlan":false}),
            )
        } else {
            (name(m, id), merkmale(m, s, id))
        };
        meshes.push(json!({"name":n,"primitives":p}));
        nodes.push(json!({"mesh":meshes.len()-1,"name":n,"extras":extras}));
    }
    let mut head=serde_json::to_vec(&json!({"asset":{"version":"2.0","generator":"KIONOV.survey"},"extras":{"status":"Entwurf","freigabe":false,"einheit":m.einheit,"sonnenstand":s.sonne,"ohneWandannahmen":s.ohne_wandannahmen,"umfeld":s.sonne.as_ref().map(|_|&s.umfeld)},
    "scene":0,"scenes":[{"name":m.name,"nodes":(0..nodes.len()).collect::<Vec<usize>>()}],"nodes":nodes,"meshes":meshes,
    "materials":material,"bufferViews":views,"accessors":zugriffe,"buffers":[{"byteLength":bytes.len()}]})).map_err(|e|e.to_string())?;
    while head.len() % 4 != 0 {
        head.push(b' ');
    }
    let mut out = b"glTF".to_vec();
    let size = 28 + head.len() + bytes.len();
    for i in [2u32, size as u32, head.len() as u32, 0x4e4f534a] {
        out.extend_from_slice(&i.to_le_bytes());
    }
    out.extend(head);
    out.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
    out.extend_from_slice(b"BIN\0");
    out.extend(bytes);
    Ok(out)
}

pub(crate) fn dateilauf(op: &str, src: &Path, ziel: &Path) -> Result<(), String> {
    let m = crate::entwurf::eigen(src)?
        .and_then(|(_, s)| s.modell)
        .ok_or("SURVEY-Entwurf wählen.")?;
    let mut b = Blatt::default();
    if op == "--perspektivbild" {
        b.perspektive();
    }
    if let Some([a, e]) = m.ausbau.as_ref().and_then(|a| a.blick) {
        b.drehung = (a as f32).to_radians();
        b.blick = (e as f32).to_radians().clamp(0.03, 1.55);
    }
    println!("{}", speichern(&m, ziel, &b, op == "--glb")?);
    Ok(())
}

pub(crate) fn sonnenbericht(
    m: &Modell,
    st: &crate::atelier::sonne::Studie,
    p: &Path,
    tagesgang: bool,
) -> Result<(), String> {
    let bericht = schatten::bericht(m, st, tagesgang)?;
    let bytes = serde_json::to_vec_pretty(&bericht).map_err(|e| e.to_string())?;
    schreib(p, &bytes)
}
pub(crate) fn sonnenmodell(
    m: &Modell,
    st: &crate::atelier::sonne::Studie,
    p: &Path,
    fokus: bool,
    gesamt: bool,
) -> Result<(), String> {
    let mut b = Blatt::default();
    if let Some([a, e]) = m.ausbau.as_ref().and_then(|a| a.blick) {
        b.drehung = (a as f32).to_radians();
        b.blick = (e as f32).to_radians().clamp(0.03, 1.55);
    }
    b.schatten(fokus);
    if gesamt {
        b.umfeld_einpassen();
    }
    b.zeit_setzen(Some(st.clone()));
    let ext = p.extension().and_then(|s| s.to_str()).unwrap_or_default();
    if !matches!(ext, "glb" | "png") {
        return Err("Schattenmodell als .glb oder Ansicht als .png speichern.".into());
    }
    println!("{}", speichern(m, p, &b, ext == "glb")?);
    Ok(())
}
