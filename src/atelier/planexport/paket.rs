//! Gemeinsamer PLAN-Entwurf im selben XYZ-System. Vertikale Querschnitte,
//! Geschossplatten und Schnittwerkzeuge bleiben parametrisch bearbeitbar.
use super::*;
use serde_json::Map;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
mod details;
mod ebenen;
mod teilung;
mod wand;

type R<T> = Result<T, String>;
type Daten = Map<String, Value>;
const EPS: f64 = 1e-6;
fn kurz(text: &str, n: usize) -> String {
    text.trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(n)
        .collect()
}
fn weg(p: &[Punkt], zu: bool) -> R<Value> {
    if p.len() < 2
        || p.len() > 4096
        || p.windows(2).any(|s| dist(s[0], s[1]) < EPS)
        || zu && (p.len() < 3 || !ring_ok(p) || flaeche(p).abs() < EPS * EPS)
    {
        return Err("Kontur ist zu eng, unterbrochen oder überschneidet sich.".into());
    }
    let edges = p[1..]
        .iter()
        .chain(zu.then_some(&p[0]))
        .map(|q| json!({"kind":"line","end":punkt(*q)}))
        .collect::<Vec<_>>();
    Ok(json!({"start":punkt(p[0]),"edges":edges}))
}
#[derive(Default)]
struct Zeichnung {
    profile: Daten,
    koerper: Daten,
    schnitte: Daten,
    koerperliste: Vec<Value>,
    zuordnung: Vec<Value>,
    offen: Vec<String>,
    details: Vec<Value>,
    rahmen: Vec<Value>,
    teile: Daten,
    /// Eine geschossübergreifende Öffnung besitzt genau ein Schneidwerkzeug.
    durchgaenge: BTreeMap<String, Portal>,
    offene_flaechen: Vec<[[f64; 3]; 3]>,
    ansicht: bool,
    tiefe_offen: usize,
}
struct Portal {
    wand: usize,
    oben: usize,
    loch: usize,
    tiefe: f64,
    von: f64,
    bis: f64,
    ziel: Vec<String>,
}
impl Zeichnung {
    fn profil(
        &mut self,
        code: &str,
        name: &str,
        aussen: &[Punkt],
        innen: &[Vec<Punkt>],
        zu: bool,
        z: f64,
    ) -> R<()> {
        if self.profile.len() >= 4096
            || self.profile.contains_key(code)
            || name.trim().is_empty()
            || z.abs() > 10000.
        {
            return Err(format!(
                "{name} · Profilbezug oder Anzahl der Profile für PLAN prüfen."
            ));
        }
        let outside = weg(aussen, zu).map_err(|e| format!("{name} · {e}"))?;
        let holes = innen.iter().map(|q| weg(q, true)).collect::<R<Vec<_>>>()?;
        self.profile.insert(code.into(),json!({"title":kurz(name,80),"floor":"0","z":z,"shape":{"outside":outside,"holes":holes}}));
        Ok(())
    }
    fn koerper(
        &mut self,
        name: &str,
        ring: &[Punkt],
        loecher: &[Vec<Punkt>],
        base: f64,
        motion: Value,
        leitweg: Option<[Punkt; 2]>,
    ) -> R<String> {
        let id = self.koerper.len() + 1;
        if id > 2048 || !base.is_finite() || base.abs() > 10000. {
            return Err(format!(
                "{name} · Grenze der PLAN-Profilkörper oder Höhenlage überschritten."
            ));
        }
        let code = format!("survey-b-{id}");
        let sketch = format!("survey-p-{id}");
        self.profil(&sketch, name, ring, loecher, true, base)?;
        let mut body =
            json!({"name":kurz(name,80),"sketch":sketch,"form":{"base":base,"motion":motion}});
        if let Some(l) = leitweg {
            let guide = format!("survey-g-{id}");
            self.profil(&guide, &format!("Führung · {name}"), &l, &[], false, base)?;
            body["guide"] = json!(guide);
        }
        self.koerper.insert(code.clone(), body);
        Ok(code)
    }
    fn prisma(
        &mut self,
        name: &str,
        r: &[Punkt],
        loecher: &[Vec<Punkt>],
        base: f64,
        h: f64,
        offset: Punkt,
    ) -> R<String> {
        if h < EPS || !h.is_finite() {
            return Err(format!("{name} · Keine positive Körperhöhe."));
        }
        self.koerper(
            name,
            r,
            loecher,
            base,
            json!({"operation":"extrude","height":h,"offset":punkt(offset)}),
            None,
        )
    }
    /// Station s läuft in Richtung der Wand. Die Führungsachse steht normal
    /// dazu, daher folgt PLANs lokales Profil-X exakt der Achse von A nach B.
    fn vertikal(
        &mut self,
        name: &str,
        a: Punkt,
        b: Punkt,
        d: f64,
        z: f64,
        ring: &[Punkt],
        innen: &[Vec<Punkt>],
    ) -> R<String> {
        let l = dist(a, b);
        if d < EPS || l < EPS {
            return Err(format!("{name} · Wandtiefe und Führung prüfen."));
        }
        let n = [(a[1] - b[1]) / l, (b[0] - a[0]) / l];
        let min = ring.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min);
        let max = ring.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max);
        let low = ring.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min);
        let q = mix(a, b, (min + max) * 0.5 / l);
        let leit = [-0.5, 0.5].map(|s| [q[0] + s * n[0] * d, q[1] + s * n[1] * d]);
        let um = |r: &[Punkt]| {
            r.iter()
                .map(|[s, h]| [q[0] + s - (min + max) * 0.5, q[1] - h + low])
                .collect::<Vec<_>>()
        };
        let holes = innen.iter().map(|v| um(v)).collect::<Vec<_>>();
        self.koerper(
            name,
            &um(ring),
            &holes,
            z + low,
            json!({"operation":"sweep","offset":0.}),
            Some(leit),
        )
    }
    fn flaeche(
        &mut self,
        name: &str,
        r: &[Punkt],
        oben: f64,
        d: f64,
        dach: Option<[f64; 3]>,
        loecher: &[Value],
    ) -> R<String> {
        let [pitch, angle, ridge] = dach.unwrap_or([1., 0., 0.]);
        let art = if dach.is_some() { "roof" } else { "slab" };
        if self.koerperliste.len() >= 96
            || r.len() > 128
            || !(0.02..=3.).contains(&d)
            || !(1.0..=80.).contains(&pitch)
            || !(-500.0..=2000.).contains(&oben)
            || !ring_ok(r)
            || flaeche(r).abs() < 0.001
            || loecher.len() > 16
        {
            return Err(format!("{name} · Form, Dicke oder Zahl freier Platten und Dächer überschreitet die PLAN-Grenzen."));
        }
        let id = format!("survey-teil-{}", self.koerperliste.len() + 1);
        // clear und wall sind bei Platten und Dachflächen inaktive Pflichtfelder im PLAN-Schema.
        let v = json!({"id":id,"label":kurz(name,56),"kind":art,"level":null,"z":oben,
            "depth":d,"ring":ring(r),"cuts":loecher,"pitch":pitch,"angle":angle.rem_euclid(180.),
            "ridge":first(angle,ridge),"clear":0.3,"wall":0.05});
        self.koerperliste.push(v);
        Ok(id)
    }
    fn tiefe(&self, m: &Modell, w: &Wand) -> R<f64> {
        let ansatz = || m.ausbau.as_ref()?.stil(&w.id, "Wand", w.ebene).tiefe;
        w.dicke.or_else(||if self.ansicht {ansatz()}else{None})
        .filter(|v|*v>=0.001&&*v<=20.).ok_or_else(||format!("{} · Wanddicke fehlt. Eine belegte Dicke eingeben oder den gesonderten Ansichtsmodus mit vorhandener grafischer Tiefe wählen.",w.id))
    }
    fn platten(&mut self, m: &Modell) -> R<()> {
        for (k, e) in m.ebenen.iter().enumerate() {
            let z =
                e.z.ok_or_else(|| format!("{} · Geschosshöhe fehlt.", e.name))?;
            let schicht = e.aufbau.as_ref().map(|v| v.roh + v.aufbau);
            let d = schicht.or_else(|| {
                if !self.ansicht || k == 0 {
                    return None;
                }
                let unten = &m.ebenen[k - 1];
                let h = unten.hoehe?;
                let decke = z - unten.z? - h;
                (decke > EPS && decke < h * 0.35).then_some(decke)
            });
            for a in m.platten(k)? {
                if a.ring.is_empty() {
                    continue;
                }
                let wer = if a.staffel.is_empty() {
                    &m.hauptteil
                } else {
                    &a.staffel
                };
                let name = format!("{} · {:+.3} m · {}", e.name, a.z, wer);
                let mut info = json!({"ebene":k,"name":e.name,"teil":wer,"z":a.z,"versatz":a.z-z,"kontur":a.ring,"aufbau":e.aufbau,
                        "darstellungAusHoehenkette":if schicht.is_none(){d}else{None}});
                if let Some(t) = m
                    .teilgeschosse
                    .iter()
                    .find(|t| t.ebene == k && m.teilbezug(t).is_some_and(|s| s.name == a.staffel))
                {
                    info["teilgeschoss"] = json!(t.name);
                    info["quelle"] = json!(t.quelle);
                }
                let code = if let Some(h) = d {
                    let treppen = m
                        .treppen
                        .iter()
                        .filter(|t| t.ebene + 1 == k && t.staffel == a.staffel)
                        .map(|t| {
                            let (a, b) = t.loch();
                            rechteck(a, b).to_vec()
                        })
                        .collect::<Vec<_>>();
                    let portale = self
                        .durchgaenge
                        .iter()
                        .filter(|(_, p)| {
                            m.waende[p.oben].ebene == k && m.waende[p.oben].staffel == a.staffel
                        })
                        .map(|(id, _)| id.clone())
                        .collect::<Vec<_>>();
                    let titel = format!(
                        "{} · {name}",
                        if schicht.is_some() {
                            "Decke"
                        } else {
                            "Ansichtsband"
                        }
                    );
                    let ids =
                        self.geschnitten(m, &titel, &a.ring, &treppen, a.z - h, h, &portale)?;
                    if ids.len() == 1 {
                        json!(ids[0])
                    } else {
                        json!(ids)
                    }
                } else {
                    let id = format!("survey-ebene-{}", self.profile.len() + 1);
                    self.profil(&id, &format!("Umriss · {name}"), &a.ring, &[], true, a.z)?;
                    self.offen.push(format!(
                        "{name} · Plattendicke offen. Nur der Umriss liegt auf der Fußbodenhöhe."
                    ));
                    json!(id)
                };
                if k == 0
                    && !a.staffel.is_empty()
                    && (0.05..=6.).contains(&(a.z - z).abs())
                    && z.abs() < EPS
                    && a.z < 0.
                {
                    let nr = self.teile.len() + 1;
                    self.teile.insert(nr.to_string(),json!({"id":nr,"ebene":0,"versatz":a.z,"name":kurz(wer,60),"kontur":ring(&a.ring)}));
                }
                info["plan"] = code;
                self.rahmen.push(info);
            }
        }
        for (i, p) in m.teilgeschosse.iter().enumerate() {
            if m.teilbezug(p).is_some() {
                continue;
            }
            let id = format!("survey-niveau-{}", i + 1);
            self.profil(&id, &p.name, &p.kontur, &[], true, p.z)?;
            self.rahmen
                .push(json!({"name":p.name,"ebene":p.ebene,"z":p.z,"plan":id,"quelle":p.quelle}));
        }
        for (i, p) in m.flaechen.iter().enumerate() {
            let z = p.z + m.dz(&p.staffel);
            let id = if let Some(d) = p.dicke {
                self.flaeche(&p.name, &p.kontur, z, d, None, &[])?
            } else {
                let id = format!("survey-balkon-{}", i + 1);
                self.profil(&id, &p.name, &p.kontur, &[], true, z)?;
                self.offen
                    .push(format!("{} · Nur Plattenkontur, Dicke offen.", p.name));
                id
            };
            self.zuordnung
                .push(json!({"art":"Platte","nr":i,"plan":id,"z":z,"quelle":p}));
        }
        for (i, d) in m.dachlagen().iter().enumerate() {
            let dicke = d.dicke.ok_or_else(|| {
                format!(
                    "Dach {} · Dicke offen. Keine PLAN-Dachstärke vorgeben.",
                    i + 1
                )
            })?;
            let mut ids = Vec::new();
            for (j, s) in d.seiten().into_iter().enumerate() {
                let cuts = d
                    .oeffnungen
                    .iter()
                    .enumerate()
                    .filter(|(_, o)| s.enthaelt(o))
                    .map(|(k, o)| {
                        json!({
                            "id":format!("survey-f-{}-{}",i+1,k+1),"lo":punkt(o.a),"hi":punkt(o.b)
                        })
                    })
                    .collect::<Vec<_>>();
                let neigung = (d.art != "Flach").then_some([
                    (d.prozent / 100.).atan().to_degrees(),
                    s.winkel + d.drehung,
                    s.first,
                ]);
                ids.push(self.flaeche(
                    &format!("Dach {}.{} · {}", i + 1, j + 1, d.art),
                    &s.ring,
                    d.traufe,
                    dicke,
                    neigung,
                    &cuts,
                )?);
            }
            self.zuordnung
                .push(json!({"art":"Dach","nr":i,"plan":ids,"quelle":d}));
        }
        Ok(())
    }
}

struct Ausgabe {
    modell: Value,
    nachweis: Value,
    ebenen: Vec<(String, Value, Value)>,
    karte: Option<Value>,
}
fn bauen(m: &Modell, ansicht: bool, umgebung: bool, geo_name: &str) -> R<Ausgabe> {
    m.pruefen()?;
    if m.einheit != "m" || m.waende.is_empty() {
        return Err("Für PLAN ein Modell mit Maßstabsbezug in Metern wählen.".into());
    }
    if m.id.chars().count() > 96 || m.id.chars().any(|c| c.is_control()) {
        return Err("Projektkennung für PLAN prüfen.".into());
    }
    if let Some(hinweis) = bericht::treppen(m).first() {
        return Err(hinweis.clone());
    }
    let mut z = Zeichnung {
        ansicht,
        ..Default::default()
    };
    z.waende(m)?;
    z.platten(m)?;
    z.portale(m)?;
    z.details(m)?;
    let ort = if umgebung {
        Some(raum::relief::plan::uebernehmen(
            m,
            geo_name,
            &z.offene_flaechen,
        )?)
    } else {
        None
    };
    let system = ort.as_ref().map(|o| &o.system);
    let quelle = if m.adresse.trim().is_empty() {
        &m.name
    } else {
        &m.adresse
    };
    let titel = if z.tiefe_offen > 0 {
        "Ansicht · Dicke offen"
    } else {
        "Entwurf"
    };
    let project = kurz(&format!("{titel} · {quelle}"), 54);
    let meta = json!({"project":project,"uid":m.id,"code":"SURVEY","author":"KIONOV.survey","revision":"ENTWURF","date":datum(),"scale":100,"sill_mm":0,"door_mm":0,"format":0,"lang":0});
    let ebenen = ebenen::zeichnungen(m, &z, &meta, system)?;
    let mut book = json!({"meta":meta,"sketches":z.profile,"solids":z.koerper,"cuts":z.schnitte,
        "volumes":{"bodies":z.koerperliste},"teilebenen":{"teile":z.teile,"bereiche":{}}});
    if let Some(ort) = &ort {
        book["coordinates"] = ort.system.clone();
        book["site"] = ort.standort.clone();
    } else if !z.offene_flaechen.is_empty() {
        let s = raum::relief::plan::ohne_lage(&z.offene_flaechen)?;
        if !s.is_null() {
            book["site"] = s;
        }
    }
    // Ein eigener 2D-Achsplan für den Einstieg. Keine Doppelwände oder
    // über die Darstellung erfundene Bauteildicken im Bauteilregister.
    let mut items = Vec::new();
    let mut achsen = Vec::new();
    let aktiv = m
        .ebenen
        .iter()
        .enumerate()
        .min_by(|(_, a), (_, b)| {
            a.z.unwrap_or(f64::MAX)
                .abs()
                .total_cmp(&b.z.unwrap_or(f64::MAX).abs())
        })
        .map_or(0, |(i, _)| i);
    let fortsetzungen = m.fortsetzungen()?;
    for (ix, w) in m
        .waende
        .iter()
        .enumerate()
        .filter(|(_, w)| w.ebene == aktiv)
    {
        let mut ids = Vec::new();
        let oben = fortsetzungen.get(&ix).map_or(&[][..], Vec::as_slice);
        for [ab, bis] in ebenen::achse(w, oben) {
            let id = items.len() + 1;
            items.push(json!({"id":id,"kind":"line","a":punkt(w.punkt(ab)),"b":punkt(w.punkt(bis)),"thick":0.,"height":0.,"sill":0.,"host":0}));
            ids.push(id);
        }
        achsen.push(json!({"id":w.id,"linien":ids,"ebene":w.ebene,"fuss":m.wandfuss(w)}));
    }
    if items.len() > 20000 {
        return Err("Zu viele Achsen für den PLAN-Einstieg.".into());
    }
    let modell = json!({"items":items,"cad_ng":book});
    let bytes = serde_json::to_vec_pretty(&modell).map_err(|e| e.to_string())?;
    let hash = format!("{:x}", Sha256::digest(&bytes));
    let mut nachweis = json!({"format":"kionov.survey/plan-raum-1","projekt":m.id,"name":m.name,"adresse":m.adresse,
    "modellstand":kamerabild::stand(m),"sha256Zeichnung":hash,"herkunft":m.herkunft,"lauf":m.lauf,"belege":m.quellen,"einheit":m.einheit,
    "freigabe":false,"masskontrolle":false,"modus":titel,"wanddickenOffen":z.tiefe_offen,
    "bauteile":z.zuordnung,"teilgeschosse":z.rahmen,"ausbau":z.details,
    "durchgaenge":z.schnitte,"offen":z.offen,"achsen":achsen,
    "staffeln":m.staffeln,"anschluesse":m.wandfugen,"zeichnungseinstieg":aktiv,
    "bildabgleich":kamerabild::bericht(m),"umgebung":ort.as_ref().map(|o|&o.protokoll),
    "geschosse":ebenen.iter().map(|q|&q.2).collect::<Vec<_>>(),
    "umfang":{"waende":m.waende.len(),"oeffnungen":m.waende.iter().map(|w|w.oeffnungen.len()).sum::<usize>(),
        "profilkoerper":z.koerper.len(),"profile":z.profile.len(),"schnittwerkzeuge":z.schnitte.len(),
        "freiePlattenUndDaecher":z.koerperliste.len(),"dreieckeOhneDicke":z.offene_flaechen.len()},
    "bearbeitung":[
        "Im gemeinsamen Modell die Profile und Führungsachsen bearbeiten. Öffnungen liegen als echte Innenringe oder Ausschnitte im senkrechten Profil. Die 2D-Achsen dienen zur Orientierung.",
        "Ein Durchgang ist ein gemeinsames PLAN-Schnittwerkzeug. Station, Breite, Schwelle und Höhe am Werkzeug bearbeiten. Anschluss zum Zwischenpodest am Bau prüfen.",
        "Höhenversetzte Platten behalten ihre eigene Z-Kote. Ohne belegten Aufbau entstehen keine erfundenen Geschossschichten. Ansichtsband bezeichnet nur den vorhandenen Zwischenraum im Modell.",
        "Dachanschlüsse verwenden den im Modell dargestellten Kopf auf der Achse. Nach einer Änderung des Dachs die zugehörigen Profile neu abgleichen.",
        "In den separaten Geschosszeichnungen lassen sich reguläre Wände, Türen und Fenster mit den PLAN-Bauteilwerkzeugen bearbeiten. Bei Sonderöffnungen und Oberlichtern bleiben auch im einzelnen Geschoss die Profile mit den Ausschnitten erhalten. Keine automatische Synchronisation.",
        "Darstellungsdetails sind vereinfachte Profile. Geländer mit Öffnungen, Rohre angenähert. Flächen ohne Dicke bleiben Referenzgeometrie. Sichtstand beim Export, keine Bewegungssteuerung in PLAN.",
        "Grafische Wandtiefen und im Bestand nicht bestätigte Maße bleiben unbestätigt. Keine Ableitung von Mengen oder Freigabe. Die Originalaufnahme bleibt unverändert."
    ]});
    nachweis["begehungen"] = crate::atelier::begehung::bericht(m);
    Ok(Ausgabe {
        modell,
        nachweis,
        ebenen,
        karte: ort.map(|v| v.geojson),
    })
}

/// Lokale Lesehilfe für die Zuordnung zwischen 3D-Profil, Grundriss und Befund.
/// Keine Rohbilder, Bildpunkte, Auftragsverläufe oder lokalen Verzeichnispfade
/// einbetten. Inhalte landen im Dokument ausschließlich als Text.
fn bauteile(p: &Path, nachweis: &Value) -> R<String> {
    fn datei(p: &Path) -> R<&str> {
        p.file_name()
            .and_then(|v| v.to_str())
            .ok_or_else(|| "Dateinamen prüfen.".to_owned())
    }
    let mut daten =
        json!({"datei":datei(p)?,"nachweis":datei(&p.with_extension("Nachweis.json"))?});
    for k in [
        "adresse",
        "name",
        "umfang",
        "wanddickenOffen",
        "modus",
        "sha256Zeichnung",
        "geschosse",
        "bauteile",
        "teilgeschosse",
        "begehungen",
        "ausbau",
        "offen",
        "bearbeitung",
    ] {
        daten[k] = nachweis[k].clone();
    }
    if !nachweis["umgebung"].is_null() {
        let u = &nachweis["umgebung"];
        daten["umgebung"] =
            json!({"hinweis":u["hinweis"],"nachbarn":u["nachbarn"],"bezug":u["bezug"]});
    }
    daten["versatz"] = nachweis["bildabgleich"]
        .as_array()
        .and_then(|a| a.last())
        .filter(|v| v["aktuell"] == true)
        .map_or_else(|| json!([]), |v| v["gemeinsamerVersatz"].clone());
    // Ein Projektname darf auch </script> enthalten. Im eingebetteten
    // JSON niemals ein HTML-Tag oder eine Kommentarsequenz erzeugen.
    let json = serde_json::to_string(&daten)
        .map_err(|e| e.to_string())?
        .replace('<', "\\u003c")
        .replace('>', "\\u003e")
        .replace('&', "\\u0026");
    Ok(include_str!("paket/bauteile.html").replacen("__SURVEY_DATEN__", &json, 1))
}

fn verzeichnis_schreiben(p: &Path, text: &str) -> R<()> {
    use std::{fs, io::Write};
    let mut f = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(p)
        .map_err(|e| e.to_string())?;
    f.write_all(text.as_bytes())
        .and_then(|_| f.sync_all())
        .map_err(|e| e.to_string())?;
    drop(f);
    if fs::read(p).map_err(|e| e.to_string())? != text.as_bytes() {
        return Err("Bauteilverzeichnis konnte nicht vollständig zurückgelesen werden.".into());
    }
    Ok(())
}

pub fn paket_speichern(p: &Path, m: &Modell, ansicht: bool, umgebung: bool) -> R<String> {
    if !p
        .extension()
        .is_some_and(|s| s.eq_ignore_ascii_case("json"))
        || p.exists()
    {
        return Err("Eine neue PLAN-Zeichnung mit Endung .json wählen.".into());
    }
    let verzeichnis = p.with_extension("Bauteile.html");
    let nachweis = p.with_extension("Nachweis.json");
    let karte = p.with_extension("Umgebung.geojson");
    let ebenen = p.with_extension("Ebenen");
    let name = karte
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or("Dateinamen prüfen.")?;
    if nachweis.exists() || umgebung && karte.exists() || ebenen.exists() || verzeichnis.exists() {
        return Err(
            "Nachweis, Verzeichnis, Umgebung oder Ebenen existieren bereits. Einen neuen Namen wählen.".into(),
        );
    }
    let paket = bauen(m, ansicht, umgebung, name)?;
    let html = bauteile(p, &paket.nachweis)?;
    // Zuerst alle Daten herstellen, das Hauptdokument als letztes anlegen.
    // create_new schützt auch gegen zwischenzeitlich entstandene Dateien.
    std::fs::create_dir(&ebenen).map_err(|e| e.to_string())?;
    for (name, doc, _) in &paket.ebenen {
        agentenlauf::schreiben(&ebenen.join(PathBuf::from(name)), doc)?;
    }
    if let Some(geo) = &paket.karte {
        agentenlauf::schreiben(&karte, geo)?;
    }
    verzeichnis_schreiben(&verzeichnis, &html)?;
    agentenlauf::schreiben(&nachweis, &paket.nachweis)?;
    agentenlauf::schreiben(p, &paket.modell)?;
    Ok(format!("PLAN-Entwurf und Bauteilverzeichnis mit {} Wänden, {} Geschosszeichnungen und {} Nachbargebäuden gespeichert. {} Dicken offen. Keine Freigabe.",m.waende.len(),paket.ebenen.len(),
        paket.nachweis["umgebung"]["nachbarn"].as_u64().unwrap_or_default(),paket.nachweis["wanddickenOffen"]))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn oberlicht_ueber_einer_tuer_bleibt_auch_im_geschoss_erhalten() {
        let mut m = Modell::neu();
        m.ebenen[0].hoehe = Some(3.2);
        let mut w = Wand {
            id: "W".into(),
            a: [0., 0.],
            b: [7., 0.],
            dicke: Some(0.31),
            ..Default::default()
        };
        for (art, ab, breite, s, h) in [("Tür", 2., 1.4, 0., 2.2), ("Fenster", 2.3, 1., 2.56, 0.44)]
        {
            w.oeffnungen.push(Oeffnung {
                id: art.into(),
                art: art.into(),
                ab,
                breite,
                bruestung: Some(s),
                hoehe: Some(h),
                ..Default::default()
            });
        }
        m.waende.push(w);
        assert_eq!(ebenen::achse(&m.waende[0], &[]), vec![[0., 2.], [3.4, 7.]]);
        let s = bauen(&m, false, false, "Umgebung.geojson").unwrap();
        for doc in [&s.modell, &s.ebenen[0].1] {
            assert_eq!(doc["items"].as_array().unwrap().len(), 2);
            assert_eq!(doc["items"][1]["a"]["x"], 3.4);
            let shape = &doc["cad_ng"]["sketches"]["survey-p-1"]["shape"];
            assert_eq!(shape["holes"].as_array().unwrap().len(), 1);
            assert_eq!(shape["outside"]["edges"].as_array().unwrap().len(), 8);
        }
    }
    #[test]
    fn ein_werkzeug_fuer_zwei_waende_und_eine_decke() {
        let mut m = Modell::neu();
        m.ebenen[0].hoehe = Some(2.75);
        m.ebenen[0].kontur = vec![[0., 0.], [8., 0.], [8., 4.], [0., 4.]];
        m.ebenen.push(Ebene {
            name: "OG".into(),
            z: Some(3.),
            ..m.ebenen[0].clone()
        });
        for k in 0..2 {
            m.waende.push(Wand {
                id: format!("W{k}"),
                ebene: k,
                a: [0., 0.],
                b: [8., 0.],
                dicke: Some(0.25),
                ..Default::default()
            });
        }
        m.waende[0].oeffnungen.push(Oeffnung {
            id: "Durchgang".into(),
            art: "Tür".into(),
            ab: 2.,
            breite: 1.5,
            bruestung: Some(1.4),
            hoehe: Some(2.1),
            weiter_in: "W1".into(),
            quelle: "Synthetischer Vergleich".into(),
            ..Default::default()
        });
        m.waende[1].drehen();
        let vorher = m.clone();
        let stand = bauen(&m, true, false, "Umgebung.geojson").unwrap();
        let book = &stand.modell["cad_ng"];
        assert_eq!(
            book["cuts"]["survey-schnitt-1"]["targets"]
                .as_array()
                .unwrap()
                .len(),
            3
        );
        assert_eq!(stand.nachweis["umfang"]["oeffnungen"], 1);
        let mut pruefung = stand.nachweis.clone();
        pruefung["name"] = json!("</script><img src=x>");
        pruefung["belege"] = json!(["Ausgeschlossener Pfad"]);
        let html = bauteile(Path::new("Eigenes Haus.json"), &pruefung).unwrap();
        assert!(!html.contains("</script><img") && !html.contains("Ausgeschlossener Pfad"));
        assert!(html.contains("survey-schnitt-1") && html.contains("Eigenes Haus.Nachweis.json"));
        assert!(stand.ebenen.iter().all(|(_, d, _)| d["cad_ng"]["solids"]
            .as_object()
            .is_some_and(|s| s.len() == 1)));
        assert_eq!(m, vorher);
        assert_eq!(first(353., 0.), 1.);
        let mut mehrfach = m.clone();
        let mut zweiter = m.waende[0].oeffnungen[0].clone();
        zweiter.id = "Zweiter".into();
        zweiter.ab = 5.;
        mehrfach.waende[0].oeffnungen.push(zweiter);
        let paket = bauen(&mehrfach, true, false, "Umgebung.geojson").unwrap();
        let schnitte = paket.modell["cad_ng"]["cuts"].as_object().unwrap();
        assert_eq!(schnitte.len(), 2);
        let ziele = schnitte
            .values()
            .flat_map(|v| v["targets"].as_array().unwrap())
            .map(|v| v.as_str().unwrap())
            .collect::<BTreeSet<_>>();
        assert_eq!(ziele.len(), 6);
        assert!(schnitte
            .values()
            .all(|v| v["targets"].as_array().unwrap().len() == 3));
        m.waende[0].dicke = None;
        assert!(bauen(&m, false, false, "Umgebung.geojson").is_err());
        assert!(bauen(&m, true, false, "Umgebung.geojson").is_err());
        assert!(zeichnung(&m).is_err());
    }
}
