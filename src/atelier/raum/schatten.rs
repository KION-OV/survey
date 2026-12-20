//! Stichproben auf der Öffnungsebene. Die Sichtprüfung arbeitet auf den
//! Weltkoordinaten, unabhängig von Zoom, Betrachter und Auflösung des Bilds.
use super::relief::umgebung::{innen, Umfeld, BODEN, REST};
use super::*;
use crate::atelier::{
    abgleich::darstellung,
    sonne::{Sonnenstand, Studie},
    Oeffnung, Wand,
};
use serde::Serialize;
use std::collections::{BTreeMap, HashMap};
const N: usize = 12;
const ZELLE: f32 = 0.8;

#[derive(Clone, Debug, Serialize, Default)]
pub(crate) struct Fenster {
    #[serde(skip)]
    pub id: usize,
    pub kennung: String,
    pub wand: String,
    pub ebene: String,
    pub teil: String,
    pub art: String,
    pub bruestung: Option<f64>,
    pub breite: f64,
    pub hoehe: Option<f64>,
    pub z: Option<f64>,
    pub beleg: String,
    pub dicke_offen: bool,
    pub wanddicke_m: Option<f64>,
    pub wandtiefe_im_modell_m: Option<f64>,
    pub nordazimut: Option<f64>,
    pub status: String,
    pub direkt: Option<usize>,
    /// Bruttoöffnung in der Wandebene, ohne Abzug für Profile.
    pub brutto_m2: Option<f64>,
    pub direkt_m2: Option<f64>,
    pub selbst: usize,
    pub weitere: BTreeMap<String, usize>,
    pub schattenbild: Vec<String>,
    pub ursachen: Vec<Ursache>,
}
impl Fenster {
    pub fn text(&self) -> String {
        let licht = self.direkt.map_or_else(String::new, |n| {
            format!(" · {:.0} % direkt", 100. * n as f64 / (N * N) as f64)
        });
        format!(
            "{} · {}{} · {}",
            self.kennung, self.status, licht, self.beleg
        )
    }
}
#[derive(Clone, Debug, Serialize)]
pub(crate) struct Auswertung {
    pub sonne: Sonnenstand,
    pub punkte_pro_oeffnung: usize,
    pub fenster: Vec<Fenster>,
}
/// Ein repräsentativer Prüfstrahl je Ursache. Pixel beziehen sich auf die
/// ausgegebene Maske mit dem Wandanfang links. Die Punkte liegen in lokalen
/// Modellkoordinaten, noch vor Blickdrehung und Projektion.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct Ursache {
    pub name: String,
    pub umgebung: bool,
    pub anzahl: usize,
    pub spalte: usize,
    pub zeile: usize,
    pub von: [f64; 3],
    pub bis: [f64; 3],
    pub laenge_m: f64,
}
impl Ursache {
    fn wertung(spalte: usize, zeile: usize) -> usize {
        (2 * spalte).abs_diff(N + 1).pow(2) + (2 * zeile).abs_diff(N + 1).pow(2)
    }
    fn add(&mut self, spalte: usize, zeile: usize, p: V, sonne: [f64; 3], d: f32) {
        self.anzahl += 1;
        if self.anzahl > 1 && Self::wertung(self.spalte, self.zeile) <= Self::wertung(spalte, zeile)
        {
            return;
        }
        self.spalte = spalte;
        self.zeile = zeile;
        self.laenge_m = f64::from(d);
        self.von = p.map(f64::from);
        self.bis = std::array::from_fn(|i| self.von[i] + self.laenge_m * sonne[i]);
    }
    fn neu(m: &Modell, s: &Szene, id: usize, gruppe: u32) -> Self {
        let umgebung = s.umfeld.bezeichnung(id);
        let name = if let Some(n) = umgebung {
            n.into()
        } else if id == DECKE {
            gruppe
                .checked_sub(1)
                .and_then(|i| s.bauteilnamen.get(i as usize))
                .cloned()
                .unwrap_or_else(|| "Platten, Treppen und Dach".into())
        } else if id >= DETAIL {
            format!("Detail {} · {}", id - DETAIL, ausgabe::name(m, id))
        } else {
            ausgabe::name(m, id)
        };
        Self {
            name,
            umgebung: umgebung.is_some(),
            anzahl: 0,
            spalte: 0,
            zeile: 0,
            von: [0.; 3],
            bis: [0.; 3],
            laenge_m: 0.,
        }
    }
}

struct Projektion {
    x: V,
    y: V,
    z: V,
}
impl Projektion {
    fn neu(v: [f64; 3]) -> Self {
        let z = v.map(|x| x as f32);
        let x = if z[2].abs() > 0.99999 {
            [1., 0., 0.]
        } else {
            [0., 0., 1.]
        };
        let u = kreuz(x, z);
        let x = u.map(|a| a / dot(u, u).sqrt());
        Self {
            x,
            y: kreuz(z, x),
            z,
        }
    }
    fn proj(&self, p: V) -> V {
        [dot(self.x, p), dot(self.y, p), dot(self.z, p)]
    }
}
struct Flaeche {
    a: V,
    b: V,
    c: V,
    inv: f32,
    id: usize,
    gruppe: u32,
}
impl Flaeche {
    fn schnitt(&self, p: V) -> Option<f32> {
        let q = minus(p, self.a);
        let u = (q[0] * self.c[1] - q[1] * self.c[0]) * self.inv;
        let v = (self.b[0] * q[1] - self.b[1] * q[0]) * self.inv;
        if u < -0.00001 || v < -0.00001 || u + v > 1.00001 {
            return None;
        }
        let d = self.b[2] * u + self.c[2] * v - q[2];
        (d > 0.0002).then_some(d)
    }
}
struct Raster {
    projektion: Projektion,
    teile: Vec<Flaeche>,
    felder: HashMap<(i32, i32), Vec<usize>>,
    gross: Vec<usize>,
}
fn zelle(n: f32) -> i32 {
    (n / ZELLE).floor() as i32
}
impl Raster {
    fn neu(s: &Szene, sonne: &Sonnenstand) -> Self {
        let mut r = Self {
            projektion: Projektion::neu(sonne.strahl),
            teile: Vec::new(),
            felder: HashMap::new(),
            gross: vec![],
        };
        if !sonne.direkt() {
            return r;
        }
        for d in &s.dreiecke {
            // Vorgesetzte Glasgeländer beeinflussen hier nicht die Richtung
            // des Direktstrahls. Geschlossene Gebäudehüllen bleiben wirksam.
            if (DETAIL..BODEN).contains(&d.id) && matches!(d.material, Material::Glas) {
                continue;
            }
            let [a, b, c] = d.welt.map(|p| r.projektion.proj(p));
            let (ab, ac) = (minus(b, a), minus(c, a));
            let det = ab[0] * ac[1] - ab[1] * ac[0];
            if det.abs() < 1e-10 {
                continue;
            }
            let i = r.teile.len();
            r.teile.push(Flaeche {
                a,
                b: ab,
                c: ac,
                inv: 1. / det,
                id: d.id,
                gruppe: d.gruppe,
            });
            let x0 = zelle(a[0].min(b[0]).min(c[0]));
            let x1 = zelle(a[0].max(b[0]).max(c[0]));
            let y0 = zelle(a[1].min(b[1]).min(c[1]));
            let y1 = zelle(a[1].max(b[1]).max(c[1]));
            if (x1 as i64 - x0 as i64 + 1).saturating_mul(y1 as i64 - y0 as i64 + 1) > 160 {
                r.gross.push(i);
                continue;
            }
            for y in y0..=y1 {
                for x in x0..=x1 {
                    r.felder.entry((x, y)).or_default().push(i);
                }
            }
        }
        r
    }
    fn treffen(&self, p: V, id: usize) -> Option<(f32, usize, u32)> {
        let p = self.projektion.proj(p);
        let gruppe = self.felder.get(&(zelle(p[0]), zelle(p[1])));
        let mut eigen = None;
        let mut umfeld = None;
        for i in gruppe.into_iter().flatten().chain(&self.gross) {
            let t = &self.teile[*i];
            // Eigenen Rahmen und Pfosten aus der Bruttoöffnung ausklammern.
            if t.id == id {
                continue;
            }
            if let Some(d) = t.schnitt(p) {
                // In jeder Gruppe die erste getroffene Fläche zum Fenster
                // verwenden. Die Dreiecksreihenfolge ist keine Entfernungsangabe.
                let nah = if (BODEN..BODEN + 1024).contains(&t.id) {
                    &mut umfeld
                } else {
                    &mut eigen
                };
                if nah.is_none_or(|(g, _, _)| d < g) {
                    *nah = Some((d, t.id, t.gruppe));
                }
            }
        }
        eigen.or(umfeld)
    }
}
/// An drei Stationen die Seite mit Geschossplatte bestimmen. Keine
/// Entscheidung aus der Zeichenrichtung allein, z. B. bei Innenwänden.
pub(crate) fn aussen(
    w: &Wand,
    o: &Oeffnung,
    platten: &[crate::atelier::staffel::Platte],
) -> Option<Punkt> {
    aussenseite(w, o.ab, o.breite, platten)
}
pub(crate) fn aussenseite(
    w: &Wand,
    ab: f64,
    breite: f64,
    platten: &[crate::atelier::staffel::Platte],
) -> Option<Punkt> {
    let l = w.laenge();
    let n = [(w.a[1] - w.b[1]) / l, (w.b[0] - w.a[0]) / l];
    let mut seiten = Vec::new();
    for t in [0.2, 0.5, 0.8] {
        let mitte = w.punkt(ab + t * breite);
        for r in [0.025, 0.1, 0.25] {
            let drin = |a: f64| {
                platten
                    .iter()
                    .any(|g| innen([mitte[0] + a * n[0], mitte[1] + a * n[1]], &g.ring))
            };
            match (drin(r), drin(-r)) {
                (true, false) => {
                    seiten.push(-1.);
                    break;
                }
                (false, true) => {
                    seiten.push(1.);
                    break;
                }
                (true, true) => break,
                _ => {}
            }
        }
    }
    if seiten.len() < 2 || seiten.iter().any(|v| *v != seiten[0]) {
        return None;
    }
    Some(n.map(|x| x * seiten[0]))
}
fn berechnen(
    m: &Modell,
    s: &Szene,
    umfeld: &Umfeld,
    sonne: Sonnenstand,
    nachverfolgen: bool,
) -> Auswertung {
    let raster = Raster::neu(s, &sonne);
    let platten = (0..m.ebenen.len())
        .map(|k| m.platten(k).unwrap_or_default())
        .collect::<Vec<_>>();
    let mut felder = Vec::new();
    for (ix, w) in m.waende.iter().enumerate() {
        for (j, o) in w.oeffnungen.iter().enumerate() {
            let glas = matches!(darstellung(m, w, o).as_str(), "Glas" | "Fenster");
            if !glas && o.art != "Fenster" {
                continue;
            }
            let id = OEFFNUNG + ix * 1024 + j;
            let basis = m.wandfuss(w).zip(o.bruestung).map(|(z, h)| z + h);
            let nachweis = m.fensterpruefung(&o.id);
            let beleg = nachweis.map_or_else(
                || "Modellstand · ohne Einzelprüfung".to_owned(),
                |v| {
                    if v.feld_veraendert(m, &o.id) {
                        "Nach Prüfung geändert".into()
                    } else if v.befund == "Aufmaß" {
                        v.befund.clone()
                    } else {
                        format!("Form {} · Modellmaß", v.befund)
                    }
                },
            );
            let teil = if !w.staffel.is_empty() {
                w.staffel.clone()
            } else {
                m.hauptteil.clone()
            };
            let mut f = Fenster {
                id,
                kennung: o.id.clone(),
                wand: w.id.clone(),
                art: o.art.clone(),
                dicke_offen: w.dicke.is_none(),
                wanddicke_m: w.dicke,
                wandtiefe_im_modell_m: s.wandtiefen[ix],
                ebene: m.ebenen[w.ebene].name.clone(),
                teil,
                beleg,
                bruestung: o.bruestung,
                breite: o.breite,
                hoehe: o.hoehe,
                z: basis,
                ..Default::default()
            };
            if !glas {
                f.status = "Darstellung ohne Glas".into();
            } else if let (Some(b), Some(h), Some(_), Some(n)) = (
                basis,
                o.hoehe,
                m.wandhoehe(w),
                aussen(w, o, &platten[w.ebene]),
            ) {
                f.nordazimut =
                    Some((n[0].atan2(-n[1]).to_degrees() - sonne.ort.nord_grad).rem_euclid(360.));
                let entgegen = n[0] * sonne.strahl[0] + n[1] * sonne.strahl[1] <= 1e-6;
                f.direkt = Some(0);
                if !sonne.direkt() || entgegen {
                    f.status = if !sonne.direkt() {
                        sonne.status()
                    } else {
                        "Sonnenabgewandt"
                    }
                    .into();
                } else {
                    let mut frei = 0;
                    let mut ursachen = BTreeMap::new();
                    for v in (0..N).rev() {
                        let mut zeile = String::new();
                        for u in 0..N {
                            let x = w.punkt(o.ab + (u as f64 + 0.5) * o.breite / N as f64);
                            let p = punkt(x, b + (v as f64 + 0.5) * h / N as f64);
                            let getroffen = raster.treffen(p, id);
                            if let Some((distanz, t, g)) = getroffen {
                                if nachverfolgen {
                                    let grund = ursachen
                                        .entry((t, g))
                                        .or_insert_with(|| Ursache::neu(m, s, t, g));
                                    grund.add(u + 1, N - v, p, sonne.strahl, distanz);
                                }
                            }
                            match getroffen.map(|(_, t, _)| t) {
                                None => {
                                    frei += 1;
                                    zeile.push('.')
                                }
                                Some(t) if (BODEN..BODEN + 1024).contains(&t) => {
                                    let ursache = umfeld.bezeichnung(t).unwrap_or("Umgebung");
                                    *f.weitere.entry(ursache.into()).or_default() += 1;
                                    zeile.push(match t {
                                        BODEN => 'G',
                                        REST => 'R',
                                        _ => 'N',
                                    });
                                }
                                Some(_) => {
                                    f.selbst += 1;
                                    zeile.push('E')
                                }
                            }
                        }
                        f.schattenbild.push(zeile);
                    }
                    f.ursachen = ursachen.into_values().collect();
                    f.ursachen.sort_by_key(|u| std::cmp::Reverse(u.anzahl));
                    f.direkt = Some(frei);
                    f.status = if frei == N * N {
                        "Sonnenseite"
                    } else if frei == 0 {
                        "Verschattet"
                    } else {
                        "Teilverschattet"
                    }
                    .into();
                }
            } else {
                f.status = if basis.is_none() || o.hoehe.is_none() || m.wandhoehe(w).is_none() {
                    "Höhen offen"
                } else {
                    "Außenseite nicht eindeutig"
                }
                .into();
            }
            f.brutto_m2 = o.hoehe.map(|h| h * o.breite);
            f.direkt_m2 = f
                .brutto_m2
                .zip(f.direkt)
                .map(|(a, n)| a * n as f64 / (N * N) as f64);
            felder.push(f);
        }
    }
    Auswertung {
        sonne,
        punkte_pro_oeffnung: N * N,
        fenster: felder,
    }
}

impl Szene {
    pub(super) fn umfeld_einpassen(&mut self) {
        for t in &self.dreiecke {
            if (BODEN..BODEN + 1024).contains(&t.id) {
                for [x, y, _] in t.p {
                    self.bounds.extend_with(pos2(x, y));
                }
            }
        }
    }
}
pub(super) fn vorbereiten(
    m: &Modell,
    s: &mut Szene,
    st: &Studie,
    fokus: bool,
) -> Result<(), String> {
    let sonne = st.stand(m)?;
    if m.ebenen.iter().any(|e| e.z.is_none()) || m.einheit != "m" {
        return Err("Für den Schattenwurf den Maßstab und die Geschosshöhen prüfen.".into());
    }
    // Die Erzeugung sehr großer Ausbaudetails kann an der
    // Darstellungsgrenze abbrechen. Auch bei entferntem Sonnenschutz
    // darf eine abgeschnittene Kulisse keinen Prüfbericht erhalten.
    if s.dreiecke.len() > 350000 {
        return Err("Zu viele Dreiecke für eine vollständige Schattenprüfung. Die Wiederholungen im Ausbau prüfen.".into());
    }
    if !st.aufnahmezustand {
        if let Some(a) = &m.ausbau {
            s.dreiecke.retain(|d| {
                !(DETAIL..BODEN).contains(&d.id)
                    || a.details
                        .get(d.id - DETAIL)
                        .is_none_or(|d| d.sonnenschutz.is_none())
            });
        }
    }
    let umfeld = relief::umgebung::bauen(m, st, s)?;
    s.umfeld = umfeld;
    s.sonne = Some(sonne);
    s.freistellen = fokus;
    Ok(())
}
pub(super) fn ansicht(
    m: &Modell,
    s: &mut Szene,
    st: &Studie,
    fokus: bool,
    bewegt: bool,
) -> Result<relief::Hinweis, String> {
    vorbereiten(m, s, st, fokus)?;
    let stand = s.sonne.as_ref().unwrap();
    let mut info = relief::Hinweis::default();
    let u = &s.umfeld;
    let sicht = if !st.umgebung {
        "Eigenverschattung".into()
    } else if fokus {
        format!("Haus · {} Nachbarn wirken mit", u.anzahl())
    } else {
        format!("Haus und {} Nachbarn", u.anzahl())
    };
    info.text = format!(
        "{} {} · {} · Azimut {:.1}° · Höhe {:.1}°",
        stand.ortszeit.replace('T', " "),
        stand.zone(),
        sicht,
        stand.azimut_grad,
        stand.hoehe_grad
    );
    let status = stand.status();
    let fern = stand
        .fernhorizont_grad
        .filter(|_| stand.ferne_aktiv)
        .map_or_else(String::new, |v| format!(" {v:.1}°"));
    info.zusatz = if st.umgebung {
        format!(
            "{status}{fern} · {} · {} · Fenster mit der Maus prüfen",
            u.aufnahme, u.bezug
        )
    } else {
        format!("{status}{fern} · Nur Eigenverschattung · keine Nachbargebäude")
    };
    if !bewegt {
        let v = berechnen(m, s, u, stand.clone(), true);
        for f in &v.fenster {
            info.fenster.insert(f.id, f.text());
        }
        info.ergebnis = Some(v);
    }
    info.umfeld = u.clone();
    Ok(info)
}
pub(crate) fn bericht(
    m: &Modell,
    st: &Studie,
    tagesgang: bool,
) -> Result<serde_json::Value, String> {
    use serde_json::json;
    m.pruefen()?;
    let mut szene = Szene::kamera(0., 1., 0., 1.);
    szene.keller = true;
    szene.ohne_wandannahmen = st.ohne_wandannahmen;
    szene.geometrie(m, &Blatt::default(), false, false, false);
    vorbereiten(m, &mut szene, st, false)?;
    let ort = szene.sonne.as_ref().unwrap();
    let moment = berechnen(m, &szene, &szene.umfeld, ort.clone(), true);
    let mut stunden = Vec::new();
    if tagesgang {
        for stunde in 0..24 {
            for zweite in [false, true] {
                let mut t = st.clone();
                t.zeit = format!("{}T{stunde:02}:00", &st.zeit[..10]);
                t.zweite_stunde = zweite;
                let Ok(zeit) = t.stand(m) else { continue };
                if zweite {
                    t.zweite_stunde = false;
                    if t.stand(m)?.utc_minuten == zeit.utc_minuten {
                        continue;
                    }
                }
                let v = berechnen(m, &szene, &szene.umfeld, zeit.clone(), false);
                let proben = v
                    .fenster
                    .iter()
                    .map(|f| {
                        (
                            &f.kennung,
                            json!([f.direkt, f.selbst, f.weitere.values().sum::<usize>()]),
                        )
                    })
                    .collect::<BTreeMap<_, _>>();
                stunden.push(json!({"sonne":zeit,"proben":proben}));
            }
        }
    }
    let quellen = m.ort.as_ref().and_then(|o| o.get("quellen"));
    Ok(json!({
        "format":"kionov.survey/sonne-1","freigabe":false,"projekt":m.name,"id":m.id,"letzterLauf":m.lauf,
        "adresse":m.adresse,"lage":m.lage,"einstellungen":st,"zeitpunkt":moment,"umfeld":szene.umfeld,
        "quellen":quellen,"fernhorizont":m.ort.as_ref().and_then(|o|o.get("fernhorizont")),
        "tagesgang":stunden,"legendeStunden":"Je Kennung [direkt, eigenverschattet, zusätzlich im Umfeld verschattet]. Nullwert bei offenem Bezug. Punktwerte zur vollen Stunde, keine aufsummierte Dauer. Bei Nacht, verschattendem Fernhorizont oder abgewandter Fassade keine direkte Sonne.",
        "offeneGeometrie":szene.offen,"beweglicherSonnenschutz":m.schutzbericht(),
        "sichtluecken":m.sichtbericht(),
        "ausladungen":m.ausladungen.iter().map(|x|json!({"auftrag":x.auftrag,"waende":x.waende,"manuell":x.manuell})).collect::<Vec<_>>(),
        "waendeZurNachaufnahme":m.sichtauftraege(),
        "zustand":if st.aufnahmezustand {"Mit den gekennzeichneten beweglichen Teilen in Modellstellung."}else{"Gekennzeichnete bewegliche Teile ausgeblendet. Feste Teile und unklare Zuordnungen bleiben."},
        "wandansatz":if st.ohne_wandannahmen {"Wände ohne Dickenmaß sind Flächen auf der Achse. Vorhandene Wandmaße und feste Details bleiben wirksam."} else {"Wände ohne Dickenmaß verwenden die grafische Tiefe des Modells, soweit vorhanden. Der Abstand zur Außenfläche beträgt im Rechenmodell die halbe Darstellungstiefe. Kein Messwert für die Laibung."},
        "fenstergruppen":m.fenstergruppen(),
        "pruefstrahlen":"Je Schattenursache Zahl der getroffenen Punkte und ein möglichst mittiger ihrer Prüfstrahlen. Zeile und Spalte ab 1, Spalte 1 an A, Zeile 1 am Sturz. Von und bis in lokalen Modellmetern. Nächste Fläche am eigenen Gebäude, sonst nächstes Umfeld. Gruppen umfassen auch wiederholte Details.",
        "verfahren":"Sonnenmitte nach NOAA, geometrischer Sonnenstand ohne Refraktion. Klarer Himmel. 12 × 12 Strahlen je Bruttoöffnung ab Wandachse. direkt_m2 ist der besonnte Anteil in der Wandebene, ohne Abzug für Rahmen und Pfosten. . = direkt, E = eigene Geometrie, N = Nachbar, G = Gelände, R = weitere Oberfläche. Oben nach unten, Wandanfang links. Eigenverschattung hat Vorrang. Nachbarbeitrag zusätzlich gegenüber demselben Haus ohne Umgebung.",
        "einschraenkungen":"Geometrische Studie im Modellstand. Kein Energienachweis, keine Messung. Öffnungsmaße, Tiefe der Laibungen, Detailgeometrie und Schließzustände prüfen. Grafische Tiefen bei fehlendem Wandmaß bleiben Annahmen. Begrenztes Gelände- und Gebäudeumfeld. Fernprofil gegebenenfalls für alle Felder identisch. Keine diffuse Strahlung, Reflexion oder jahreszeitliche Vegetation.",
        "grundlage":"https://www.gml.noaa.gov/grad/solcalc/solareqns.PDF"
    }))
}
