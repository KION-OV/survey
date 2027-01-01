//! Geometrie aus dem bereits geprüften Datenbestand von PLAN Format 2.
//! Der Adapter liest nur die für die Darstellung benötigten Felder. Für die
//! Koordinaten gelten gebaeude/bezug.rs und baukoerper/wandform/koerper.rs.
use super::*;
mod decken;
mod volumen;

#[derive(Clone, Copy, Deserialize)]
struct P {
    x: f64,
    y: f64,
}
impl P {
    fn xy(self) -> XY {
        [self.x, self.y]
    }
    fn ort(self, z: f64) -> Punkt {
        [self.x, self.y, z]
    }
}
#[derive(Deserialize)]
struct Header {
    book: Book,
    #[serde(rename = "modelId")]
    modell: Option<String>,
    #[serde(default)]
    other: Vec<Slot>,
}
#[derive(Deserialize)]
struct Slot {
    slot: String,
    token: String,
}
#[derive(Deserialize)]
struct Book {
    meta: Meta,
    house: Option<Haus>,
    #[serde(default)]
    volumes: Volumen,
}
#[derive(Deserialize)]
struct Meta {
    #[serde(rename = "modelId")]
    modell: Option<String>,
    uid: String,
    revision: String,
}
#[derive(Deserialize, Default)]
struct Volumen {
    #[serde(default)]
    forms: BTreeMap<u32, Profil>,
    #[serde(default)]
    bodies: Vec<volumen::Koerper>,
    #[serde(default)]
    furniture: Vec<serde::de::IgnoredAny>,
}
#[derive(Deserialize, Default)]
struct Profil {
    bow: f64,
    lean: f64,
    end_depth: Option<f64>,
    end_height: Option<f64>,
    head: Option<Kopf>,
    #[serde(default)]
    openings: BTreeMap<u32, Laibung>,
}
#[derive(Deserialize)]
struct Kopf {
    roof: String,
    gap: f64,
}
#[derive(Deserialize)]
struct Laibung {
    start: f64,
    end: f64,
}
#[derive(Deserialize)]
struct Haus {
    #[serde(default)]
    datum: Datum,
    levels: Vec<Ebene>,
    roof: Platte,
    #[serde(default)]
    stairs: Vec<decken::Treppe>,
}
#[derive(Deserialize, Default)]
struct Datum {
    #[serde(default)]
    ground: usize,
    #[serde(default)]
    offset: f64,
}
#[derive(Deserialize)]
struct Ebene {
    clear: f64,
    plate: Platte,
}
#[derive(Deserialize)]
struct Platte {
    outline: Vec<P>,
    slab: f64,
    finish: f64,
}
#[derive(Deserialize)]
struct Teil {
    item: Element,
}
#[derive(Deserialize)]
struct Element {
    id: u32,
    kind: String,
    a: P,
    b: P,
    thick: f64,
    height: f64,
    #[serde(default)]
    sill: f64,
    host: u32,
}
struct Teilstand<'a> {
    token: &'a str,
    ebene: usize,
    e: Element,
}
fn achsen(haus: Option<&Haus>) -> R<Vec<f64>> {
    let Some(h) = haus else { return Ok(vec![0.]) };
    let n = h.levels.len();
    let g = h.datum.ground;
    if n == 0
        || n > 4096
        || g >= n
        || h.levels
            .iter()
            .any(|e| e.clear <= 0. || e.plate.slab <= 0. || e.plate.finish < 0.)
    {
        return Err("Die Geschosshöhen sind unvollständig.".into());
    }
    // Ausgangspunkt ist die Fertigfußbodenhöhe des Bezugsgeschosses.
    // Zwischen zwei Fußböden zählen die lichte Höhe unten und der gesamte
    // Deckenaufbau oben. Für den Keller denselben Schritt rückwärts abziehen.
    let mut z = vec![h.datum.offset; n];
    let schritt =
        |i: usize| h.levels[i - 1].clear + h.levels[i].plate.slab + h.levels[i].plate.finish;
    for i in g + 1..n {
        z[i] = z[i - 1] + schritt(i)
    }
    for i in (0..g).rev() {
        z[i] = z[i + 1] - schritt(i + 1)
    }
    if z.iter().any(|v| !v.is_finite() || v.abs() > 1e8) {
        return Err("Ungültige Höhenlage im PLAN-Modell.".into());
    }
    Ok(z)
}
fn lesen<'a>(zeile: Zeile<'a>, n: usize) -> R<Teilstand<'a>> {
    let token = zeile.token;
    let e = serde_json::from_slice::<Teil>(zeile.daten)
        .map_err(|e| format!("PLAN-Objekt {token} · {e}"))?
        .item;
    let art = match e.kind.as_str() {
        "wall" => "WALL",
        "window" => "WINDOW",
        "door" => "DOOR",
        "dim" => "DIM",
        "line" => "LINE",
        "circle" => "CIRCLE",
        "light" => "LIGHTFIXTURE",
        "air" => "AIRTERMINAL",
        _ => return Err(format!("Unbekanntes PLAN-Objekt · {token}")),
    };
    if e.id != zeile.lokal
        || art != zeile.klasse
        || zeile.geschoss as usize >= n
        || [e.a.x, e.a.y, e.b.x, e.b.y, e.height, e.sill, e.thick]
            .iter()
            .any(|v| !v.is_finite() || v.abs() > 1e8)
    {
        return Err(format!("Unstimmige PLAN-Geometrie · {token}"));
    }
    Ok(Teilstand {
        token,
        ebene: zeile.geschoss as usize,
        e,
    })
}
fn ausrichtung(o: &mut Objekt) {
    // Die CAD-Orientierung wird nur an dieser Grenze umgerechnet. Durch die
    // Spiegelung der Y-Koordinate kehrt sich der Umlaufsinn der Fläche um. dreieck()
    // vertauscht deshalb zwei Ecken und erhält die Richtung der Außennormale.
    let cad = Herkunft::PlanYAbwaerts;
    for (p, _) in &mut o.dreiecke {
        *p = cad.dreieck(*p)
    }
    for (p, _, _) in &mut o.linien {
        *p = p.map(|v| cad.punkt(v))
    }
    for (p, _) in &mut o.punkte {
        *p = cad.punkt(*p)
    }
}
impl Gebaeude {
    fn cad(&mut self, mut o: Objekt, ebene: usize) -> R<()> {
        ausrichtung(&mut o);
        self.push(o, ebene)
    }
}
pub(super) fn erzeugen<'a>(
    kopf: &[u8],
    zeilen: impl IntoIterator<Item = Zeile<'a>>,
    nummer: u64,
    pruefwert: &str,
) -> R<Arc<Gebaeude>> {
    let h: Header =
        serde_json::from_slice(kopf).map_err(|e| format!("Gebäudebezug nicht lesbar · {e}"))?;
    let b = h.book;
    // Eine lokale Einmodelldatei ohne Modell-ID hat als eindeutigen Bezug
    // den Projekt-UID. Dies ist keine Modell-ID für einen PLAN-Auftrag.
    let stand = Stand {
        modell: match (h.modell, b.meta.modell) {
            (Some(a), Some(b)) if a != b => {
                return Err("Die beiden PLAN-Modellkennungen widersprechen sich.".into())
            }
            (a, bis) => a.or(bis).unwrap_or_else(|| b.meta.uid.clone()),
        },
        projekt: b.meta.uid,
        revision: format!("{} · Stand {}", b.meta.revision, nummer),
        pruefwert: pruefwert.into(),
    };
    let mut g = Gebaeude::neu(stand);
    let z = achsen(b.house.as_ref())?;
    let mut slots = BTreeMap::new();
    let mut tokens = BTreeSet::new();
    for x in h.other {
        if x.token.is_empty()
            || !tokens.insert(x.token.clone())
            || slots.insert(x.slot, x.token).is_some()
        {
            return Err("Doppelte Gebäudekennung in PLAN.".into());
        }
    }
    let mut waende = Vec::new();
    let mut andere = Vec::new();
    let mut loecher: BTreeMap<&str, Vec<Teilstand>> = BTreeMap::new();
    let mut decke = vec![0_f64; z.len()];
    let mut ids = BTreeSet::new();
    for (i, r) in zeilen.into_iter().enumerate() {
        if i >= MAX_OBJEKTE
            || !tokens.insert(r.token.to_string())
            || !ids.insert((r.geschoss, r.lokal))
        {
            return Err("Zu viele oder doppelt zugeordnete PLAN-Objekte.".into());
        }
        let host = r.wand;
        let t = lesen(r, z.len())?;
        match t.e.kind.as_str() {
            "wall" => {
                decke[t.ebene] = decke[t.ebene].max(t.e.height);
                waende.push(t)
            }
            "window" | "door" => loecher
                .entry(host.ok_or("Öffnung ohne Wandbezug.")?)
                .or_default()
                .push(t),
            _ => andere.push(t),
        }
    }
    let mut anzahl = 0usize;
    for teil in waende {
        let w = teil.e;
        let cuts = loecher.remove(teil.token).unwrap_or_default();
        let normal = Profil::default();
        let profil = b.volumes.forms.get(&w.id).unwrap_or(&normal);
        let wand = Wand {
            a: w.a.xy(),
            b: w.b.xy(),
            z: z[teil.ebene],
            dicke: [w.thick, profil.end_depth.unwrap_or(w.thick)],
            hoehe: [w.height, profil.end_height.unwrap_or(w.height)],
            bogen: profil.bow,
            neigung: profil.lean,
        };
        let mut fenster = Vec::new();
        for c in cuts {
            let e = c.e;
            if e.host != w.id || c.ebene != teil.ebene {
                return Err(format!("Widersprüchliche Wandzuordnung · {}", c.token));
            }
            let laibung = profil
                .openings
                .get(&e.id)
                .map(|k| [k.start, k.end])
                .unwrap_or_default();
            let a = Ausschnitt {
                mitte: (wand.anteil(e.a.xy()) + wand.anteil(e.b.xy())) / 2.,
                breite: (e.a.x - e.b.x).hypot(e.a.y - e.b.y),
                bruestung: e.sill,
                hoehe: e.height,
                laibung,
            };
            let (art, farbe) = if e.kind == "door" {
                ("Tür", [178, 130, 84])
            } else {
                ("Fenster", [77, 163, 195])
            };
            fenster.push((
                a,
                objekt(c.token, &format!("{art} · {}", e.id), "Öffnungen"),
                farbe,
            ));
        }
        let mut o = objekt(teil.token, &format!("Wand · {}", w.id), "Wände");
        let lage = profil
            .head
            .as_ref()
            .map(|kopf| volumen::wandkopf(kopf, &b.volumes.bodies, &slots, &z, &wand))
            .transpose();
        let r = lage.and_then(|ebene| {
            wand.mit_wandkopf(
                &mut o,
                [196, 200, 197],
                &mut fenster,
                &mut |p, v, neigung| ebene.map(|x| x.hoehe(p, v, neigung)),
            )
        });
        if let Err(e) = r {
            g.hinweise.push(format!("Wand {} · {e}", w.id));
            continue;
        }
        anzahl += o.dreiecke.len()
            + fenster
                .iter()
                .map(|(_, x, _)| x.dreiecke.len())
                .sum::<usize>();
        if anzahl > 4_000_000 {
            return Err("Die Wandgeometrie ist für die interaktive Ansicht zu groß.".into());
        }
        g.cad(o, teil.ebene)?;
        for (_, t, _) in fenster {
            g.cad(t, teil.ebene)?
        }
    }
    if !loecher.is_empty() {
        return Err("Mindestens eine Öffnung hat keinen eindeutigen Wandbezug.".into());
    }
    for t in andere {
        let e = t.e;
        let h = z[t.ebene];
        let mut o = objekt(t.token, &format!("Zeichnung · {}", e.id), "Zeichnung");
        let grau = [71, 91, 111];
        match e.kind.as_str() {
            "circle" => {
                let r = (e.a.x - e.b.x).hypot(e.a.y - e.b.y);
                if r < 1e-8 {
                    continue;
                }
                let at = |i: usize| {
                    let (s, c) = (i as f64 * std::f64::consts::TAU / 96.).sin_cos();
                    [e.a.x + c * r, e.a.y + s * r, h + 0.008]
                };
                for i in 0..96 {
                    o.linien.push(([at(i), at(i + 1)], grau, 1.3))
                }
            }
            "light" | "air" => {
                o.kennung.layer = "Haustechnik".into();
                let (name, farbe) = if e.kind == "light" {
                    ("Leuchte", [193, 116, 29])
                } else {
                    ("Luftauslass", [26, 109, 142])
                };
                o.kennung.titel = format!("{name} · {}", e.id);
                o.punkte
                    .push((e.a.ort(h + (decke[t.ebene] - 0.08).max(0.06)), farbe))
            }
            _ if e.a.xy() != e.b.xy() => {
                o.linien
                    .push(([e.a.ort(h + 0.008), e.b.ort(h + 0.008)], grau, 1.3))
            }
            _ => continue,
        }
        g.cad(o, t.ebene)?;
    }
    if let Some(haus) = b.house {
        decken::einsetzen(&mut g, &haus, &z, &slots)?
    }
    volumen::einsetzen(&mut g, &b.volumes.bodies, &slots, &z)?;
    if !b.volumes.furniture.is_empty() {
        g.hinweise.push(format!(
            "{} Einrichtungsobjekte bleiben in der CAD-Ansicht.",
            b.volumes.furniture.len()
        ))
    }
    g.fertig()
}
